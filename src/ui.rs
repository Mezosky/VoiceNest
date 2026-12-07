mod bird;
mod photo;
mod style;
mod toast;
mod tray;
mod update;
mod views;
use style::*;
use crate::audio::{self, Audio};
use crossbeam_channel::{bounded, Receiver};
use eframe::egui::{self, Frame};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use voicenest::history;
use voicenest::room::{self, ChatLine, Face, Role, Session, Status};
use voicenest::SEATS;

const ICON: &[u8] = include_bytes!("../assets/icon.rgba");
pub fn icon() -> egui::IconData { egui::IconData { rgba: ICON.to_vec(), width: 64, height: 64 } }

#[derive(Clone, Copy, PartialEq)]
enum Page { Lobby, Create, Join, Settings, Room }
type Found = Result<Vec<(SocketAddr, String, bool)>, String>;

pub struct App {
    page: Page, name: String, title: String, ip: String, rooms: Vec<(SocketAddr, String, bool)>,
    searching: Option<Receiver<Found>>, error: String, input: String, output: String,
    inputs: Vec<String>, outputs: Vec<String>, delay: usize, muted: bool,
    audio: Option<Audio>, session: Option<Session>, audio_errors: Option<Receiver<String>>,
    ips: Vec<String>, counts: [u64; SEATS], spoke: [Option<Instant>; SEATS],
    glow: [f32; SEATS], copied: Option<(String, Instant)>, ctx: egui::Context,
    chat: Vec<ChatLine>, draft: String, unread: usize, titled: usize,
    /// Quién ocupa cada asiento, para devolver el volumen al 100 % cuando cambia la persona.
    heard: [String; SEATS],
    /// Archivo del historial de la sala actual y hora del último mensaje ya guardado.
    log: Option<(PathBuf, u64)>,
    /// La clave escrita en el formulario; vacía si la sala no lleva.
    key: String,
    /// A qué sala se intentó entrar por última vez, para volver a pedir la clave si hizo falta.
    target: Option<SocketAddr>,
    /// Salas guardadas: IP y nombre, tal como están en `salas.txt`.
    saved: Vec<(Ipv4Addr, String)>,
    /// La foto de perfil propia, la elección en curso y las texturas de las fotos ya vistas.
    face: Option<Face>,
    picking: Option<Receiver<Result<Vec<u8>, String>>>,
    photos: HashMap<u32, egui::TextureHandle>,
    _tray: Option<tray::Tray>,
    updater: update::Updater,
    /// Segundos de la entrada de egui en que empezó la apertura; `None` cuando ya terminó.
    splash: Option<f64>,
}

fn data_dir() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("APPDATA")?).join("VoiceNest")) }
fn history_file(room: &str) -> Option<PathBuf> { Some(history::file(&data_dir()?.join("historial"), room)) }

/// El nombre con el que se entró la última vez; la primera vez, un pájaro al azar.
fn first_name() -> String {
    const BIRDS: [&str; 12] = ["Gorrión", "Petirrojo", "Jilguero", "Colibrí", "Mirlo", "Golondrina",
        "Zorzal", "Chincol", "Tordo", "Carpintero", "Loica", "Diuca"];
    data_dir().and_then(|dir| std::fs::read_to_string(dir.join("nombre.txt")).ok())
        .map(|name| name.trim().to_owned()).filter(|name| !name.is_empty() && name.len() <= 40)
        .unwrap_or_else(|| BIRDS[rand::random::<usize>() % BIRDS.len()].to_owned())
}

fn load_saved() -> Vec<(Ipv4Addr, String)> {
    let text = data_dir().and_then(|dir| std::fs::read_to_string(dir.join("salas.txt")).ok()).unwrap_or_default();
    text.lines().filter_map(|line| { let (ip, name) = line.split_once('\t')?; Some((ip.parse().ok()?, name.to_owned())) }).take(12).collect()
}

fn store(file: &str, bytes: Option<&[u8]>) {
    let Some(dir) = data_dir() else { return };
    let _ = match bytes {
        Some(bytes) => std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(file), bytes)),
        None => std::fs::remove_file(dir.join(file)),
    };
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply(&cc.egui_ctx);
        toast::start();
        let mut app = Self {
            page: Page::Lobby, name: first_name(),
            title: "General".into(), ip: String::new(), rooms: Vec::new(), searching: None,
            input: String::new(), output: String::new(), inputs: Vec::new(), outputs: Vec::new(),
            delay: 2, muted: false, error: String::new(), audio: None, session: None, audio_errors: None,
            ips: Vec::new(), counts: [0; SEATS], spoke: [None; SEATS],
            glow: [0.0; SEATS], copied: None, ctx: cc.egui_ctx.clone(),
            chat: Vec::new(), draft: String::new(), unread: 0, titled: 0, log: None, heard: Default::default(),
            key: String::new(), target: None, saved: load_saved(), picking: None, photos: HashMap::new(),
            face: data_dir().and_then(|dir| std::fs::read(dir.join("foto.rgb")).ok()).and_then(room::face),
            _tray: tray::Tray::new(cc, ICON.to_vec()),
            updater: update::Updater::start(&cc.egui_ctx),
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
        self.target = match &role { Role::Guest { host, .. } => Some(*host), _ => None };
        self.chat = self.log.as_ref().map(|(path, _)| history::load(path)).unwrap_or_default();
        if let (Some((_, saved)), Some(last)) = (&mut self.log, self.chat.last()) { *saved = last.at; }
        let result = (|| -> anyhow::Result<_> {
            let s = Session::open_with_history(role, self.name.trim(), self.chat.clone(), Some(Box::new(|line| {
                // Solo avisa si VoiceNest no es la ventana que se está usando.
                if tray::in_front() { return; }
                toast::show(&line.name, &line.text);
                tray::alert();
            })))?;
            s.audio.meters.muted.store(self.muted, Relaxed);
            s.set_face(self.face.clone());
            let (tx, rx) = bounded(2);
            let audio = Audio::start(s.audio.clone(), &self.input, &self.output, self.delay, tx)?;
            Ok((s, audio, rx))
        })();
        match result {
            Ok((s, audio, rx)) => {
                self.session = Some(s); self.audio = Some(audio); self.audio_errors = Some(rx);
                if let Some(dir) = data_dir() {
                    let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("nombre.txt"), self.name.trim()));
                }
                self.counts.fill(0); self.spoke.fill(None); self.glow.fill(0.0); self.ips.clear();
                self.heard = Default::default();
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

    /// Entra a una sala de la lista. Si pide clave, el formulario se abre solo al saberlo.
    fn join(&mut self, host: SocketAddr) {
        self.key.clear();
        self.open(Role::guest(host));
    }

    /// Guarda la sala en la que se está como invitado, o la quita si ya estaba.
    fn toggle_saved(&mut self, name: &str) {
        let Some(IpAddr::V4(ip)) = self.target.map(|host| host.ip()) else { return };
        match self.saved.iter().position(|(saved, _)| *saved == ip) {
            Some(index) => { self.saved.remove(index); }
            None => { self.saved.truncate(11); self.saved.insert(0, (ip, name.to_owned())); }
        }
        self.write_saved();
    }

    fn write_saved(&self) {
        let text: String = self.saved.iter().map(|(ip, name)| format!("{ip}\t{name}\n")).collect();
        store("salas.txt", Some(text.as_bytes()));
    }

    fn is_saved(&self) -> bool { self.target.is_some_and(|host| self.saved.iter().any(|(ip, _)| IpAddr::V4(*ip) == host.ip())) }

    /// Abre el selector de archivos en otro hilo para no congelar la ventana ni la voz.
    fn pick_photo(&mut self) {
        if self.picking.is_some() { return; }
        let (tx, rx) = bounded(1); self.picking = Some(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            if let Some(result) = photo::pick() { let _ = tx.send(result); }
            ctx.request_repaint();
        });
    }

    fn set_photo(&mut self, face: Option<Face>) {
        store("foto.rgb", face.as_ref().map(|face| face.1.as_slice()));
        if let Some(room) = &self.session { room.set_face(face.clone()); }
        self.face = face;
    }

    /// La textura de una foto; se crea la primera vez que se ve.
    fn photo(&mut self, face: &Option<Face>) -> Option<egui::TextureHandle> {
        let (id, pixels) = face.as_ref()?;
        let side = voicenest::FACE_SIDE;
        Some(self.photos.entry(*id).or_insert_with(|| self.ctx.load_texture(format!("foto {id}"),
            egui::ColorImage::from_rgb([side, side], pixels), egui::TextureOptions::LINEAR)).clone())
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

/// Arrastra la ventana desde una zona de la aplicación; el doble clic la maximiza.
fn window_handle(ctx: &egui::Context, area: &egui::Response) {
    if area.double_clicked() {
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if area.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// Sin marco de Windows, los bordes de la ventana se redimensionan desde aquí.
fn window_edges(ctx: &egui::Context) {
    use egui::{viewport::ResizeDirection as D, CursorIcon as I};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { return; }
    let rect = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("marco")))
        .rect_stroke(rect, 0, egui::Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    let Some(at) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let grip = 5.0;
    let (west, east) = (at.x < rect.left() + grip, at.x > rect.right() - grip);
    let (north, south) = (at.y < rect.top() + grip, at.y > rect.bottom() - grip);
    let (direction, cursor) = match (west, east, north, south) {
        (true, _, true, _) => (D::NorthWest, I::ResizeNwSe), (_, true, _, true) => (D::SouthEast, I::ResizeNwSe),
        (_, true, true, _) => (D::NorthEast, I::ResizeNeSw), (true, _, _, true) => (D::SouthWest, I::ResizeNeSw),
        (true, ..) => (D::West, I::ResizeHorizontal), (_, true, ..) => (D::East, I::ResizeHorizontal),
        (_, _, true, _) => (D::North, I::ResizeVertical), (_, _, _, true) => (D::South, I::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction)); }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Fuera de una sala la ventana solo se repinta con la entrada o al terminar una búsqueda.
        if self.session.is_some() { ctx.request_repaint_after(Duration::from_millis(100)); }
        if let Some(Ok(found)) = self.searching.as_ref().map(|r| r.try_recv()) {
            self.searching = None;
            match found { Ok(rooms) => self.rooms = rooms, Err(err) => self.error = err }
        }
        match self.picking.as_ref().map(|r| r.try_recv()) {
            Some(Ok(Ok(pixels))) => { self.picking = None; self.set_photo(room::face(pixels)); }
            Some(Ok(Err(err))) => { self.picking = None; self.error = err; }
            Some(Err(crossbeam_channel::TryRecvError::Disconnected)) => self.picking = None,
            _ => {}
        }
        let mut s = self.session.as_ref().map(|v| v.status.lock().unwrap().clone()).unwrap_or_default();
        let audio_error = self.audio_errors.as_ref().and_then(|r| r.try_recv().ok());
        if let Some(err) = audio_error.or_else(|| s.error.clone()) {
            self.leave(); s = Status::default();
            // Si la sala pide clave o la que se dio no vale, el formulario se abre con su IP ya puesta.
            if let (true, Some(host)) = (err == room::NEEDS_KEY || err == room::WRONG_KEY, self.target) {
                self.ip = host.ip().to_string();
                self.page = Page::Join;
            }
            self.error = err;
        }
        if let Some(room) = &self.session {
            for (i, counter) in self.counts.iter_mut().enumerate() {
                let count = room.audio.meters.activity(i as u8);
                if *counter != count { *counter = count; self.spoke[i] = Some(Instant::now()); }
                let active = self.spoke[i].is_some_and(|x| x.elapsed() < Duration::from_millis(320));
                self.glow[i] = ctx.animate_bool_with_time(egui::Id::new(("voz", i)), active, 0.15);
            }
            for (seat, name) in &s.names {
                let known = &mut self.heard[*seat as usize];
                if known != name { known.clone_from(name); room.audio.meters.set_volume(*seat, 100); }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::M)) { self.toggle_mute(); }
        }
        self.read_chat(ctx, &s);
        if self.titled != self.unread {
            self.titled = self.unread;
            let title = if self.unread == 0 { "VoiceNest".to_owned() } else { format!("({}) VoiceNest", self.unread) };
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        if self.splash(ctx) { window_edges(ctx); return; }
        egui::SidePanel::left("navigation").exact_width(216.0).resizable(false).show_separator_line(false)
            .frame(Frame::new().fill(SIDE).inner_margin(12)).show(ctx, |ui| self.sidebar(ui, &s));
        // Barra de título propia: se arrastra desde ella y lleva los tres botones de la ventana.
        egui::TopBottomPanel::top("titulo").exact_height(32.0).show_separator_line(false)
            .frame(Frame::new().fill(BASE)).show(ctx, |ui| {
                let handle = ui.interact(ui.max_rect(), ui.id().with("arrastre"), egui::Sense::click_and_drag());
                window_handle(ctx, &handle);
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    if caption(ui, Caption::Close) { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                    if caption(ui, if maximized { Caption::Restore } else { Caption::Maximize }) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                    }
                    if caption(ui, Caption::Minimize) { ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
                });
            });
        let margin = egui::Margin { left: 28, right: 28, top: 2, bottom: 24 };
        egui::CentralPanel::default().frame(Frame::new().fill(BASE).inner_margin(margin)).show(ctx, |ui| {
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
        window_edges(ctx);
    }
}
