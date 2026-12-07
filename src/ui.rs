mod bird;
mod style;
mod tray;
mod views;
use style::*;
use crate::audio::{self, Audio};
use crossbeam_channel::{bounded, Receiver};
use eframe::egui::{self, Frame};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use voicenest::history;
use voicenest::room::{self, ChatLine, Role, Session, Status};
use voicenest::SEATS;

const ICON: &[u8] = include_bytes!("../assets/icon.rgba");
pub fn icon() -> egui::IconData { egui::IconData { rgba: ICON.to_vec(), width: 64, height: 64 } }

#[derive(Clone, Copy, PartialEq)]
enum Page { Lobby, Create, Join, Settings, Room }
type Found = Result<Vec<(SocketAddr, String)>, String>;

pub struct App {
    page: Page, name: String, title: String, ip: String, rooms: Vec<(SocketAddr,String)>,
    searching: Option<Receiver<Found>>, error: String, input: String, output: String,
    inputs: Vec<String>, outputs: Vec<String>, delay: usize, muted: bool,
    audio: Option<Audio>, session: Option<Session>, audio_errors: Option<Receiver<String>>,
    ips: Vec<String>, counts: [u64; SEATS], spoke: [Option<Instant>; SEATS],
    glow: [f32; SEATS], copied: Option<(String, Instant)>, ctx: egui::Context,
    chat: Vec<ChatLine>, draft: String, unread: usize, titled: usize,
    /// Archivo del historial de la sala actual y hora del último mensaje ya guardado.
    log: Option<(PathBuf, u64)>,
    _tray: Option<tray::Tray>,
    /// Segundos de la entrada de egui en que empezó la apertura; `None` cuando ya terminó.
    splash: Option<f64>,
}

fn history_file(room: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("VoiceNest").join("historial");
    Some(history::file(&dir, room))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply(&cc.egui_ctx);
        let mut app = Self {
            page: Page::Lobby, name: std::env::var("USERNAME").unwrap_or_else(|_| "Invitado".into()),
            title: "General".into(), ip: String::new(), rooms: Vec::new(), searching: None,
            input: String::new(), output: String::new(), inputs: Vec::new(), outputs: Vec::new(),
            delay: 2, muted: false, error: String::new(), audio: None, session: None, audio_errors: None,
            ips: Vec::new(), counts: [0; SEATS], spoke: [None; SEATS],
            glow: [0.0; SEATS], copied: None, ctx: cc.egui_ctx.clone(),
            chat: Vec::new(), draft: String::new(), unread: 0, titled: 0, log: None,
            _tray: tray::Tray::new(cc, ICON.to_vec()),
            splash: Some(f64::NAN),
        };
        app.search(); app
    }

    fn search(&mut self) {
        if self.searching.is_some() { return; }
        let (tx, rx) = bounded(1); self.searching = Some(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(room::discover().map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
    }

    fn open(&mut self, role: Role) {
        self.error.clear();
        let hosting = matches!(&role, Role::Host { .. });
        // Quien abre la sala aporta el historial que guardó de las veces anteriores.
        self.log = match &role { Role::Host { room, .. } => history_file(room).map(|path| (path, 0)), _ => None };
        self.chat = self.log.as_ref().map(|(path, _)| history::load(path)).unwrap_or_default();
        if let (Some((_, saved)), Some(last)) = (&mut self.log, self.chat.last()) { *saved = last.at; }
        let result = (|| -> anyhow::Result<_> {
            let s = Session::open_with_history(role, self.name.trim(), self.chat.clone(), Some(Box::new(tray::alert)))?;
            s.audio.meters.muted.store(self.muted, Relaxed);
            let (tx, rx) = bounded(2);
            let audio = Audio::start(s.audio.clone(), &self.input, &self.output, self.delay, tx)?;
            Ok((s, audio, rx))
        })();
        match result {
            Ok((s, audio, rx)) => {
                self.session = Some(s); self.audio = Some(audio); self.audio_errors = Some(rx);
                self.counts.fill(0); self.spoke.fill(None); self.glow.fill(0.0); self.ips.clear();
                if hosting {
                    if let Ok(addrs) = if_addrs::get_if_addrs() {
                        self.ips = addrs.iter().filter(|a| !a.is_loopback()).filter_map(|a| match a.ip() {
                            IpAddr::V4(ip) => Some(ip.to_string()), _ => None,
                        }).collect();
                        self.ips.sort(); self.ips.dedup();
                    }
                }
                self.page = Page::Room;
            }
            Err(e) => self.error = format!("{e:#}"),
        }
    }

    fn leave(&mut self) {
        self.audio.take(); self.session.take(); self.audio_errors = None;
        self.chat.clear(); self.draft.clear(); self.unread = 0; self.log = None;
        self.page = Page::Lobby; self.search();
    }

    fn home(&self) -> Page { if self.session.is_some() { Page::Room } else { Page::Lobby } }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        if let Some(room) = &self.session { room.audio.meters.muted.store(self.muted, Relaxed); }
    }

    /// Recoge los mensajes nuevos, los guarda en el historial y cuenta los que nadie ha visto.
    fn read_chat(&mut self, ctx: &egui::Context, s: &Status) {
        let Some(room) = &self.session else { return };
        if s.room.is_empty() { return; }
        if self.log.is_none() {
            self.log = history_file(&s.room).map(|path| {
                let saved = history::load(&path).last().map_or(0, |line| line.at);
                (path, saved)
            });
        }
        let watching = self.page == Page::Room && ctx.input(|i| i.focused);
        for line in room.chat.try_iter() {
            if let Some((path, saved)) = &mut self.log {
                if line.at > *saved && history::append(path, &line).is_ok() { *saved = line.at; }
            }
            if !watching && Some(line.seat) != s.seat { self.unread += 1; }
            self.chat.push(line);
        }
        if watching { self.unread = 0; }
    }

    fn send_chat(&mut self) {
        if self.draft.trim().is_empty() { return; }
        if self.session.as_ref().is_some_and(|room| room.say(&self.draft)) { self.draft.clear(); self.error.clear(); }
        else { self.error = "El mensaje es demasiado largo. Acórtalo y vuelve a enviarlo.".into(); }
    }

    fn go(&mut self, page: Page) {
        self.error.clear();
        if page == Page::Settings {
            self.inputs = audio::devices(true); self.outputs = audio::devices(false);
        }
        self.page = page;
    }
}

impl App {
    /// Dibuja la apertura mientras dura. Un clic o una tecla la saltan.
    fn splash(&mut self, ctx: &egui::Context) -> bool {
        let Some(start) = &mut self.splash else { return false };
        let (now, skip) = ctx.input(|i| (i.time, i.pointer.any_click() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))));
        if start.is_nan() { *start = now; }
        let t = (now - *start) as f32;
        if t >= bird::SPLASH || skip { self.splash = None; return false; }
        egui::CentralPanel::default().frame(Frame::new().fill(SIDE)).show(ctx, |ui| {
            let r = ui.max_rect();
            bird::splash(ui.painter(), r, t);
            let size = r.width().min(r.height());
            let shown = ((t - 1.0) / 0.45).clamp(0.0, 1.0);
            ui.painter().text(r.center() + egui::vec2(0.0, size * 0.23 + (1.0 - shown) * 8.0), egui::Align2::CENTER_CENTER,
                "VoiceNest", egui::FontId::proportional(size * 0.062), tint(INK, shown));
            // Fundido final hacia la aplicación.
            let out = ((t - (bird::SPLASH - 0.3)) / 0.3).clamp(0.0, 1.0);
            ui.painter().rect_filled(r, 0, tint(BASE, out));
        });
        ctx.request_repaint();
        true
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Fuera de una sala la ventana solo se repinta con la entrada o al terminar una búsqueda.
        if self.session.is_some() { ctx.request_repaint_after(Duration::from_millis(100)); }
        if let Some(Ok(found)) = self.searching.as_ref().map(|r| r.try_recv()) {
            self.searching = None;
            match found { Ok(rooms) => self.rooms = rooms, Err(err) => self.error = err }
        }
        let mut s = self.session.as_ref().map(|v| v.status.lock().unwrap().clone()).unwrap_or_default();
        let audio_error = self.audio_errors.as_ref().and_then(|r| r.try_recv().ok());
        if let Some(err) = audio_error.or_else(|| s.error.clone()) {
            self.leave(); self.error = err; s = Status::default();
        }
        if let Some(room) = &self.session {
            for (i, counter) in self.counts.iter_mut().enumerate() {
                let count = room.audio.meters.activity(i as u8);
                if *counter != count { *counter = count; self.spoke[i] = Some(Instant::now()); }
                let active = self.spoke[i].is_some_and(|x| x.elapsed() < Duration::from_millis(320));
                self.glow[i] = ctx.animate_bool_with_time(egui::Id::new(("voz", i)), active, 0.15);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::M)) { self.toggle_mute(); }
        }
        self.read_chat(ctx, &s);
        if self.titled != self.unread {
            self.titled = self.unread;
            let title = if self.unread == 0 { "VoiceNest".to_owned() } else { format!("({}) VoiceNest", self.unread) };
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        if self.splash(ctx) { return; }
        egui::SidePanel::left("navigation").exact_width(216.0).resizable(false).show_separator_line(false)
            .frame(Frame::new().fill(SIDE).inner_margin(12)).show(ctx, |ui| self.sidebar(ui, &s));
        egui::CentralPanel::default().frame(Frame::new().fill(BASE).inner_margin(28)).show(ctx, |ui| {
            if !self.error.is_empty() {
                ui.colored_label(BERRY, &self.error); ui.add_space(8.0);
            }
            match self.page {
                Page::Lobby => self.lobby(ui), Page::Room => self.room(ui, &s),
                Page::Create | Page::Join | Page::Settings => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.page == Page::Settings { self.settings(ui) } else { self.form(ui) }
                    });
                }
            }
        });
    }
}
