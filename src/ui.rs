mod style;
mod views;
use style::*;
use crate::audio::{self, Audio};
use crossbeam_channel::{bounded, Receiver};
use eframe::egui::{self, Frame, Vec2};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use voicenest::room::{self, Role, Session, Status};
use voicenest::SEATS;

pub fn icon() -> egui::IconData {
    egui::IconData { rgba: include_bytes!("../assets/icon.rgba").to_vec(), width: 64, height: 64 }
}

#[derive(Clone, Copy, PartialEq)]
enum Page { Lobby, Create, Join, Settings, Room }
type Found = Result<Vec<(SocketAddr, String)>, String>;

pub struct App {
    page: Page, name: String, title: String, ip: String, rooms: Vec<(SocketAddr,String)>,
    searching: Option<Receiver<Found>>, error: String, input: String, output: String,
    inputs: Vec<String>, outputs: Vec<String>, delay: usize, muted: bool,
    audio: Option<Audio>, session: Option<Session>, audio_errors: Option<Receiver<String>>,
    ips: Vec<String>, counts: [u64; SEATS], spoke: [Option<Instant>; SEATS],
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(INK);
        visuals.panel_fill = BASE;
        visuals.widgets.inactive.bg_fill = CARD;
        visuals.selection.bg_fill = C::from_rgb(79,70,129);
        visuals.extreme_bg_color = SIDE;
        cc.egui_ctx.set_visuals(visuals);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = Vec2::new(10.0,8.0);
            s.spacing.button_padding = Vec2::new(12.0,7.0);
        });
        let mut app = Self {
            page: Page::Lobby, name: std::env::var("USERNAME").unwrap_or_else(|_| "Invitado".into()),
            title: "General".into(), ip: String::new(), rooms: Vec::new(), searching: None,
            input: String::new(), output: String::new(), inputs: Vec::new(), outputs: Vec::new(),
            delay: 2, muted: false, error: String::new(), audio: None, session: None, audio_errors: None,
            ips: Vec::new(), counts: [0; SEATS], spoke: [None; SEATS],
        };
        app.search(); app
    }

    fn search(&mut self) {
        if self.searching.is_some() { return; }
        let (tx, rx) = bounded(1); self.searching = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(room::discover().map_err(|e| e.to_string())); });
    }

    fn open(&mut self, role: Role) {
        self.error.clear();
        let hosting = matches!(&role, Role::Host { .. });
        let result = (|| -> anyhow::Result<_> {
            let s = Session::open(role, self.name.trim())?;
            s.audio.meters.muted.store(self.muted, Relaxed);
            let (tx, rx) = bounded(2);
            let audio = Audio::start(s.audio.clone(), &self.input, &self.output, self.delay, tx)?;
            Ok((s, audio, rx))
        })();
        match result {
            Ok((s, audio, rx)) => {
                self.session = Some(s); self.audio = Some(audio); self.audio_errors = Some(rx);
                self.counts.fill(0); self.spoke.fill(None); self.ips.clear();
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
        self.page = Page::Lobby; self.search();
    }

    fn go(&mut self, page: Page) {
        self.error.clear();
        if page == Page::Settings {
            self.inputs = audio::devices(true); self.outputs = audio::devices(false);
        }
        self.page = page;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(if self.session.is_some() { 100 } else { 250 }));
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
            }
        }
        egui::SidePanel::left("navigation").exact_width(198.0).resizable(false)
            .frame(Frame::new().fill(SIDE).inner_margin(16)).show(ctx, |ui| self.sidebar(ui, &s));
        egui::CentralPanel::default().frame(Frame::new().fill(BASE).inner_margin(28)).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if !self.error.is_empty() { ui.colored_label(RED, &self.error); ui.add_space(8.0); }
                match self.page {
                    Page::Lobby => self.lobby(ui), Page::Create | Page::Join => self.form(ui),
                    Page::Settings => self.settings(ui), Page::Room => self.room(ui, &s),
                }
            });
        });
    }
}
