use super::*;
use eframe::egui::{Align, Layout, RichText, Ui};
use std::net::Ipv4Addr;
use voicenest::PORT;

impl App {
    pub(super) fn sidebar(&mut self, ui: &mut Ui, s: &Status) {
        ui.horizontal(|ui| {
            wave(ui,38.0,BASE,VIOLET);
            ui.label(RichText::new("VoiceNest").size(22.0).strong());
        });
        ui.add_space(28.0); section(ui,"ESPACIO LOCAL");
        if self.session.is_some() {
            if nav(ui,"Sala de voz",self.page == Page::Room) { self.go(Page::Room); }
        } else if nav(ui,"Salas de voz",self.page != Page::Settings) { self.go(Page::Lobby); }
        if nav(ui,"Ajustes de audio",self.page == Page::Settings) { self.go(Page::Settings); }
        if !s.room.is_empty() || (self.session.is_none() && !self.rooms.is_empty()) {
            ui.add_space(18.0);
            section(ui,"CANALES DE VOZ");
            if self.session.is_some() {
                if nav(ui,&s.room,self.page == Page::Room) { self.go(Page::Room); }
            } else {
                let mut selected = None;
                for (addr, title) in self.rooms.iter().take(3) {
                    if nav(ui,title,false) { selected = Some(*addr); }
                }
                if let Some(addr) = selected { self.open(Role::Guest(addr)); }
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if let Some(room) = &self.session {
                let label = if self.muted { "Activar micrófono" } else { "Silenciar micrófono" };
                if button(ui,label,false) {
                    self.muted = !self.muted; room.audio.meters.muted.store(self.muted,Relaxed);
                }
            }
            ui.horizontal(|ui| {
                avatar(ui,&self.name,s.seat.unwrap_or(0) as usize,false);
                ui.vertical(|ui| {
                    ui.strong(&self.name);
                    let label = match (self.session.is_some(),s.seat,self.muted) {
                        (false,_,_) => "Fuera de sala", (true,None,_) => "Conectando…",
                        (_,_,true) => "Micrófono apagado", _ => "En voz",
                    };
                    ui.label(RichText::new(label).size(12.0).color(if s.seat.is_some() && !self.muted { GREEN } else { SOFT }));
                });
            });
            ui.separator();
        });
    }

    pub(super) fn lobby(&mut self, ui: &mut Ui) {
        heading(ui,"Salas de voz"); note(ui,"Conversa con quienes estén en tu red local.");
        ui.add_space(13.0);
        ui.horizontal(|ui| {
            if button(ui,"+  Crear sala",true) { self.go(Page::Create); }
            if button(ui,"Unirse por IP",false) { self.go(Page::Join); }
        });
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            section(ui,"EN TU RED");
            ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                if ui.add_enabled(self.searching.is_none(),egui::Button::new("Actualizar").frame(false)).clicked() { self.search(); }
            });
        });
        if self.rooms.is_empty() {
            tile().show(ui,|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    wave(ui,40.0,VIOLET,SIDE);
                    ui.vertical(|ui| {
                        ui.strong(if self.searching.is_some() { "Buscando salas…" } else { "No se encontraron salas" });
                        note(ui,"Crea una sala o introduce la IP del anfitrión.");
                    });
                });
            });
        }
        let mut join = None;
        for (addr,title) in &self.rooms {
            tile().show(ui,|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    wave(ui,34.0,GREEN,SIDE);
                    ui.vertical(|ui| { ui.strong(title); note(ui,&addr.ip().to_string()); });
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                        if button(ui,"Entrar",false) { join = Some(*addr); }
                    });
                });
            });
        }
        if let Some(addr) = join { self.open(Role::Guest(addr)); }
    }

    pub(super) fn form(&mut self, ui: &mut Ui) {
        if ui.small_button("‹  Salas de voz").clicked() { self.go(Page::Lobby); return; }
        ui.add_space(14.0);
        let create = self.page == Page::Create;
        heading(ui,if create { "Crear sala" } else { "Unirse por IP" });
        ui.add_space(12.0); ui.label("Tu nombre");
        ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(300.0).char_limit(40));
        if create {
            ui.label("Nombre de la sala");
            ui.add(egui::TextEdit::singleline(&mut self.title).desired_width(300.0).char_limit(40));
        } else {
            ui.label("IPv4 del anfitrión");
            ui.add(egui::TextEdit::singleline(&mut self.ip).hint_text("192.168.1.20").desired_width(300.0));
        }
        ui.add_space(8.0);
        if button(ui,if create { "Abrir sala" } else { "Conectar" },true) {
            if create { self.open(Role::Host { room: self.title.trim().to_owned(), port: PORT }); }
            else if let Ok(ip) = self.ip.trim().parse::<Ipv4Addr>() { self.open(Role::Guest((ip,PORT).into())); }
            else { self.error = "Introduce una IPv4 válida, por ejemplo 192.168.1.20.".into(); }
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        heading(ui,"Ajustes de audio"); ui.add_space(12.0);
        if self.session.is_some() { note(ui,"Sal de la sala para cambiar el dispositivo o el búfer."); }
        ui.add_enabled_ui(self.session.is_none(),|ui| {
            ui.label("Tu nombre"); ui.text_edit_singleline(&mut self.name);
            picker(ui,"Micrófono",&mut self.input,&self.inputs);
            picker(ui,"Salida",&mut self.output,&self.outputs);
            ui.add_space(14.0); section(ui,"BÚFER DE REPRODUCCIÓN");
            ui.radio_value(&mut self.delay,1,"Ethernet mínimo · 5 ms");
            ui.radio_value(&mut self.delay,2,"Ethernet · 10 ms");
            ui.radio_value(&mut self.delay,4,"Wi-Fi · 20 ms");
            note(ui,"El búfer más largo tolera mejor las variaciones de llegada.");
        });
    }

    pub(super) fn room(&mut self, ui: &mut Ui, s: &Status) {
        heading(ui,if s.room.is_empty() { "Conectando…" } else { &s.room });
        if s.seat == Some(0) && !self.ips.is_empty() {
            ui.horizontal_wrapped(|ui| {
                note(ui,"Invitar por IP");
                for ip in &self.ips {
                    if ui.small_button(ip).on_hover_text("Copiar IP").clicked() { ui.ctx().copy_text(ip.clone()); }
                }
            });
        }
        ui.add_space(18.0);
        section(ui,&format!("PARTICIPANTES   {} / {}",s.names.len(),SEATS));
        for (seat,name) in &s.names {
            let active = self.spoke[*seat as usize].is_some_and(|x| x.elapsed() < Duration::from_millis(320));
            tile().show(ui,|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    avatar(ui,name,*seat as usize,active); ui.strong(name);
                    if Some(*seat) == s.seat { note(ui,"Tú"); }
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                        if active { ui.colored_label(GREEN,"Hablando"); }
                        else if *seat == 0 { note(ui,"Anfitrión"); }
                    });
                });
            });
        }
        ui.add_space(10.0);
        let rtt = s.rtt_ms.map(|r| format!("   ·   RTT {r:.1} ms")).unwrap_or_default();
        note(ui,&format!("Búfer {} ms{rtt}",self.delay*5));
        if let Some(room) = &self.session {
            let meters = &room.audio.meters;
            note(ui,&format!("Bloques de audio: entrada {:.1} ms · salida {:.1} ms",
                meters.capture_block_us.load(Relaxed) as f32 / 1000.0,
                meters.playback_block_us.load(Relaxed) as f32 / 1000.0));
            note(ui,&format!("Tramas ausentes: {}   ·   Descartes locales: {}",
                room.audio.meters.gaps.load(Relaxed),room.audio.meters.drops.load(Relaxed)));
        }
        ui.add_space(8.0);
        if button(ui,if s.seat == Some(0) { "Cerrar sala" } else { "Salir de la sala" },false) { self.leave(); }
    }
}

fn picker(ui: &mut Ui, label: &str, current: &mut String, devices: &[String]) {
    ui.label(label);
    egui::ComboBox::from_id_salt(label).width(305.0)
        .selected_text(if current.is_empty() { "Predeterminado de Windows" } else { current.as_str() })
        .show_ui(ui,|ui| {
            ui.selectable_value(current,String::new(),"Predeterminado de Windows");
            for d in devices { ui.selectable_value(current,d.clone(),d); }
        });
}
