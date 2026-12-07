use super::*;
use eframe::egui::{pos2, vec2, Align, Align2, Layout, Rect, RichText, Sense, Ui, Vec2};
use std::net::Ipv4Addr;
use voicenest::PORT;

impl App {
    pub(super) fn sidebar(&mut self, ui: &mut Ui, s: &Status) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click_and_drag());
        window_handle(ui.ctx(), &ui.interact(r, ui.id().with("marca"), Sense::click_and_drag()));
        bird::mark(ui.painter(), Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(34.0)));
        text(ui.painter(), r, pos2(r.left() + 46.0, r.center().y), Align2::LEFT_CENTER, "VoiceNest", 17.0, INK);
        ui.add_space(14.0);

        if self.session.is_some() {
            let (r, resp) = row(ui, 34.0, self.page == Page::Room, true);
            bars(ui.painter(), pos2(r.left() + 18.0, r.center().y), 15.0, EGG);
            let title = if s.room.is_empty() { "Conectando…" } else { &s.room };
            text(ui.painter(), r, pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, title, 14.0, INK);
            if self.unread > 0 {
                let c = pos2(r.right() - 16.0, r.center().y);
                ui.painter().circle_filled(c, 9.0, STRAW);
                text(ui.painter(), r, c, Align2::CENTER_CENTER, &self.unread.min(99).to_string(), 11.0, FLOOR);
            }
            if resp.clicked() { self.go(Page::Room); }
            for (seat, name) in &s.names {
                let (r, _) = row(ui, 28.0, false, false);
                let glow = self.glow[*seat as usize];
                let photo = self.photo(&s.faces[*seat as usize]);
                avatar(ui.painter(), pos2(r.left() + 46.0, r.center().y), 9.0, name, *seat as usize, glow, photo.as_ref());
                let color = if glow > 0.5 { INK } else { SOFT };
                text(ui.painter(), r, pos2(r.left() + 64.0, r.center().y), Align2::LEFT_CENTER, name, 13.0, color);
            }
        } else {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                section(ui, "EN TU RED");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let color = if self.searching.is_some() { LINE } else { SOFT };
                    if icon_button(ui, 26.0, Icon::Refresh, "Buscar salas", color, None) { self.search(); }
                });
            });
            let mut join = None;
            for (addr, title, locked) in &self.rooms {
                let (r, resp) = row(ui, 34.0, false, true);
                bars(ui.painter(), pos2(r.left() + 18.0, r.center().y), 15.0, SOFT);
                text(ui.painter(), r.with_max_x(r.right() - if *locked { 28.0 } else { 6.0 }), pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, title, 14.0, INK);
                if *locked { style::icon(ui.painter(), pos2(r.right() - 16.0, r.center().y), 13.0, Icon::Lock, SOFT); }
                let hint = if *locked { "Entrar con clave" } else { "Entrar" };
                if resp.on_hover_text(format!("{hint} · {}", addr.ip())).clicked() { join = Some(*addr); }
            }
            if self.rooms.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    note(ui, if self.searching.is_some() { "Buscando…" } else { "Ninguna sala abierta" });
                });
            }
            // Las salas guardadas se recuerdan por su IP; se entra con un clic aunque no salgan en la búsqueda.
            if !self.saved.is_empty() {
                ui.add_space(10.0);
                ui.horizontal(|ui| { ui.add_space(8.0); section(ui, "GUARDADAS"); });
            }
            let mut forget = None;
            for (index, (ip, title)) in self.saved.iter().enumerate() {
                let (r, resp) = row(ui, 34.0, false, true);
                style::icon(ui.painter(), pos2(r.left() + 18.0, r.center().y), 15.0, Icon::Star, tint(STRAW, 0.8));
                text(ui.painter(), r.with_max_x(r.right() - 30.0), pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, title, 14.0, INK);
                let cross = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), Vec2::splat(24.0));
                let remove = ui.interact(cross, ui.id().with(("olvidar", index)), Sense::click());
                if ui.rect_contains_pointer(r) { style::icon(ui.painter(), cross.center(), 15.0, Icon::Close, if remove.hovered() { BERRY } else { SOFT }); }
                if remove.on_hover_text("Quitar de guardadas").clicked() { forget = Some(index); }
                else if resp.on_hover_text(format!("Entrar · {ip}")).clicked() { join = Some((*ip, PORT).into()); }
            }
            if let Some(index) = forget { self.saved.remove(index); self.write_saved(); }
            if let Some(addr) = join { self.join(addr); }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                // Tu avatar: al pulsarlo se elige o se quita la foto de perfil.
                let (r, me) = ui.allocate_exact_size(vec2(34.0, 40.0), Sense::click());
                let face = self.face.clone();
                let photo = self.photo(&face);
                avatar(ui.painter(), r.center(), 15.0, &self.name, s.seat.unwrap_or(0) as usize, 0.0, photo.as_ref());
                let popup = me.id.with("emergente");
                if me.clicked() { ui.memory_mut(|m| m.toggle_popup(popup)); }
                let me = me.on_hover_text("Foto de perfil");
                egui::popup_above_or_below_widget(ui, popup, &me, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(150.0);
                    let item = |ui: &mut Ui, label: &str, color: C| ui.add(egui::Button::new(RichText::new(label).size(13.0).color(color)).frame(false)).clicked();
                    if item(ui, if face.is_some() { "Cambiar foto…" } else { "Elegir foto…" }, INK) { self.pick_photo(); }
                    if face.is_some() && item(ui, "Quitar foto", SOFT) { self.set_photo(None); }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let selected = self.page == Page::Settings;
                    if icon_button(ui, 30.0, Icon::Sliders, "Ajustes de audio", if selected { STRAW } else { SOFT }, None) {
                        self.go(if selected { self.home() } else { Page::Settings });
                    }
                    if self.session.is_some() && self.page != Page::Room { self.mic_button(ui, 30.0, None); }
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                    let status = match (self.session.is_some(), s.seat, self.muted) {
                        (false, _, _) => "Fuera de sala", (true, None, _) => "Conectando…",
                        (_, _, true) => "Silenciado", _ => "En voz",
                    };
                    text(ui.painter(), r, r.left_center() - vec2(0.0, 8.0), Align2::LEFT_CENTER, &self.name, 13.5, INK);
                    text(ui.painter(), r, r.left_center() + vec2(0.0, 9.0), Align2::LEFT_CENTER, status, 11.5, SOFT);
                });
            });
            // Aviso de versión nueva: un clic la descarga, la instala y vuelve a abrir la app.
            let (label, color, tag) = match self.updater.state() {
                update::State::None => return,
                update::State::Ready(tag) => (format!("Actualizar a {tag}"), STRAW, Some(tag)),
                update::State::Downloading(tag) => (format!("Descargando {tag}…"), SOFT, None),
                update::State::Failed(tag) => ("No se pudo descargar · reintentar".to_owned(), BERRY, Some(tag)),
            };
            let (r, resp) = row(ui, 30.0, false, tag.is_some());
            text(ui.painter(), r, pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, &label, 12.5, color);
            let resp = resp.on_hover_text(format!("Tienes la {}. Se cerrará y volverá a abrirse sola.", voicenest::update::version()));
            if let (true, Some(tag)) = (resp.clicked(), tag) { self.updater.install(tag); }
        });
    }

    fn mic_button(&mut self, ui: &mut Ui, size: f32, fill: Option<C>) {
        let (kind, hint, color) = if self.muted { (Icon::MicOff, "Activar micrófono (Ctrl+M)", BERRY) }
            else { (Icon::Mic, "Silenciar micrófono (Ctrl+M)", if fill.is_some() { INK } else { SOFT }) };
        if icon_button(ui, size, kind, hint, color, fill) { self.toggle_mute(); }
    }

    pub(super) fn lobby(&mut self, ui: &mut Ui) {
        ui.add_space((ui.available_height() * 0.5 - 150.0).max(16.0));
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(88.0), Sense::hover());
            bird::mark(ui.painter(), r);
            ui.add_space(10.0);
            heading(ui, "Voz para tu red local");
            note(ui, "Abre una sala o entra en una de la lista.");
            ui.add_space(18.0);
            if button(ui, "Crear sala", true) { self.go(Page::Create); }
            if button(ui, "Unirse por IP", false) { self.go(Page::Join); }
        });
    }

    pub(super) fn form(&mut self, ui: &mut Ui) {
        if ui.add(egui::Button::new(RichText::new("‹  Volver").color(SOFT)).frame(false)).clicked() {
            self.go(Page::Lobby); return;
        }
        ui.add_space(10.0);
        let create = self.page == Page::Create;
        heading(ui, if create { "Crear sala" } else { "Unirse por IP" });
        field(ui, "Tu nombre");
        input(ui, &mut self.name, "", 40);
        if create {
            field(ui, "Nombre de la sala");
            input(ui, &mut self.title, "", 40);
        } else {
            field(ui, "IPv4 del anfitrión");
            input(ui, &mut self.ip, "192.168.1.20", 15);
        }
        field(ui, if create { "Clave (opcional)" } else { "Clave, si la sala tiene" });
        let key = ui.add(egui::TextEdit::singleline(&mut self.key).password(true).desired_width(288.0).char_limit(40).margin(egui::Margin::symmetric(10, 8)));
        let enter = key.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(14.0);
        if button(ui, if create { "Abrir sala" } else { "Conectar" }, true) || enter {
            let password = self.key.clone();
            if create { self.open(Role::Host { room: self.title.trim().to_owned(), port: PORT, password }); }
            else if let Ok(ip) = self.ip.trim().parse::<Ipv4Addr>() { self.open(Role::Guest { host: (ip, PORT).into(), password }); }
            else { self.error = "Introduce una IPv4 válida, por ejemplo 192.168.1.20.".into(); }
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        heading(ui, "Ajustes de audio");
        if self.session.is_some() { note(ui, "Sal de la sala para cambiar el dispositivo o el búfer."); }
        ui.add_enabled_ui(self.session.is_none(), |ui| {
            field(ui, "Tu nombre");
            input(ui, &mut self.name, "", 40);
            picker(ui, "Micrófono", &mut self.input, &self.inputs);
            picker(ui, "Salida", &mut self.output, &self.outputs);
            field(ui, "Búfer de reproducción");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.delay, 1, "Mínimo · 5 ms");
                ui.selectable_value(&mut self.delay, 2, "Ethernet · 10 ms");
                ui.selectable_value(&mut self.delay, 4, "Wi-Fi · 20 ms");
            });
            note(ui, "Es el punto de partida: si la red empeora, el búfer se alarga solo y vuelve a acortarse después.");
        });
    }

    pub(super) fn room(&mut self, ui: &mut Ui, s: &Status) {
        ui.horizontal(|ui| {
            heading(ui, if s.room.is_empty() { "Conectando…" } else { &s.room });
            note(ui, &format!("{} / {}", s.names.len(), SEATS));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(room) = &self.session {
                    let m = &room.audio.meters;
                    let rtt = s.rtt_ms.map(|r| format!("RTT {r:.1} ms  ·  ")).unwrap_or_default();
                    let cushion = m.cushion_ms.load(Relaxed);
                    let buffer = self.delay as u32 * 5 + cushion;
                    ui.add(egui::Label::new(RichText::new(format!("{rtt}búfer {buffer} ms")).size(11.5).color(tint(SOFT, 0.6)))
                        .sense(Sense::hover()))
                        .on_hover_text(format!(
                            "Búfer elegido {} ms + {cushion} ms añadidos por la red\nBloques de audio: entrada {:.1} ms · salida {:.1} ms\nTramas ausentes: {}\nDescartes locales: {}",
                            self.delay * 5,
                            m.capture_block_us.load(Relaxed) as f32 / 1000.0, m.playback_block_us.load(Relaxed) as f32 / 1000.0,
                            m.gaps.load(Relaxed), m.drops.load(Relaxed)));
                }
                if s.seat != Some(0) {
                    // Quien entra como invitado puede guardar la sala para volver con un clic.
                    if s.seat.is_none() { return; }
                    let saved = self.is_saved();
                    let (kind, hint, color) = if saved { (Icon::Star, "Quitar de guardadas", STRAW) } else { (Icon::StarOff, "Guardar esta sala", SOFT) };
                    if icon_button(ui, 28.0, kind, hint, color, None) { self.toggle_saved(&s.room); }
                    return;
                }
                for ip in self.ips.iter().rev() {
                    let copied = self.copied.as_ref().is_some_and(|(v, at)| v == ip && at.elapsed() < Duration::from_millis(1400));
                    let label = RichText::new(if copied { "Copiada" } else { ip }).size(12.5).color(if copied { EGG } else { SOFT });
                    if ui.add(egui::Button::new(label).frame(false)).on_hover_text("Copiar IP para invitar").clicked() {
                        ui.ctx().copy_text(ip.clone());
                        self.copied = Some((ip.clone(), Instant::now()));
                    }
                }
            });
        });

        // Quién está: una franja de avatares, con anillo para quien habla.
        let (cell, n) = (vec2(92.0, 96.0), s.names.len());
        let per_row = ((ui.available_width() / cell.x) as usize).clamp(1, SEATS);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), n.div_ceil(per_row).max(1) as f32 * cell.y + 8.0), Sense::hover());
        for (i, (seat, name)) in s.names.iter().enumerate() {
            let (line, col) = (i / per_row, i % per_row);
            let c = area.left_top() + vec2(col as f32 * cell.x + 30.0, line as f32 * cell.y + 38.0);
            let clip = Rect::from_min_size(c - vec2(34.0, 30.0), cell - vec2(6.0, 0.0));
            let photo = self.photo(&s.faces[*seat as usize]);
            avatar(ui.painter(), c, 24.0, name, *seat as usize, self.glow[*seat as usize], photo.as_ref());
            if Some(*seat) == s.seat {
                text(ui.painter(), clip, c + vec2(0.0, 40.0), Align2::CENTER_CENTER, "tú", 12.5, SOFT);
                continue;
            }
            text(ui.painter(), clip, c + vec2(0.0, 40.0), Align2::CENTER_CENTER, name, 12.5, SOFT);
            // Pulsar a alguien abre su volumen; solo cambia cómo lo oyes tú.
            let Some(room) = &self.session else { continue };
            let mut volume = room.audio.meters.volume(*seat);
            if volume != 100 {
                let note = if volume == 0 { "silenciado".to_owned() } else { format!("{volume} %") };
                text(ui.painter(), clip, c + vec2(0.0, 55.0), Align2::CENTER_CENTER, &note, 11.0, STRAW);
            }
            let id = ui.id().with(("volumen", *seat));
            let who = ui.interact(Rect::from_center_size(c, Vec2::splat(52.0)), id, Sense::click());
            let popup = id.with("emergente");
            if who.clicked() { ui.memory_mut(|m| m.toggle_popup(popup)); }
            let hosting = s.seat == Some(0);
            let who = who.on_hover_text(if hosting { "Volumen y expulsar" } else { "Ajustar volumen" });
            egui::popup_below_widget(ui, popup, &who, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                ui.set_min_width(210.0);
                ui.spacing_mut().slider_width = 150.0;
                let v = ui.visuals_mut();
                v.widgets.inactive.bg_fill = LINE;
                v.selection.bg_fill = STRAW;
                ui.label(RichText::new(format!("Volumen de {name}")).size(12.5).color(SOFT));
                if ui.add(egui::Slider::new(&mut volume, 0..=voicenest::mixer::MAX_VOLUME).suffix(" %").trailing_fill(true)).changed() {
                    room.audio.meters.set_volume(*seat, volume);
                }
                // Solo quien abrió la sala puede sacar a alguien.
                if hosting {
                    ui.separator();
                    let out = ui.add(egui::Button::new(RichText::new("Expulsar de la sala").size(13.0).color(BERRY)).frame(false))
                        .on_hover_text("No podrá volver hasta que abras la sala de nuevo");
                    if out.clicked() { room.kick(*seat); ui.memory_mut(|m| m.close_popup()); }
                }
            });
        }

        // Lo que se dice por escrito: el historial de la sala y una sola línea para escribir.
        let height = (ui.available_height() - 58.0).max(60.0);
        egui::ScrollArea::vertical().max_height(height).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            if self.chat.is_empty() {
                ui.add_space(height * 0.5 - 16.0);
                ui.vertical_centered(|ui| note(ui, "Nadie ha escrito todavía."));
            }
            let mut last = None;
            for line in &self.chat {
                let author = (line.seat, line.name.as_str());
                if last != Some(author) {
                    ui.add_space(9.0);
                    ui.label(RichText::new(&line.name).size(12.5).color(plumage(line.seat as usize)));
                    last = Some(author);
                }
                ui.label(RichText::new(&line.text).size(14.0).color(INK));
            }
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let edit = ui.add(egui::TextEdit::singleline(&mut self.draft).hint_text("Escribe a la sala…")
                .desired_width(ui.available_width() - 120.0).char_limit(400).margin(egui::Margin::symmetric(12, 10)));
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.send_chat();
                edit.request_focus();
            }
            self.mic_button(ui, 40.0, Some(CARD));
            let hint = if s.seat == Some(0) { "Cerrar sala" } else { "Salir de la sala" };
            if icon_button(ui, 40.0, Icon::Leave, hint, BERRY, Some(CARD)) { self.leave(); }
        });
    }
}

fn input(ui: &mut Ui, value: &mut String, hint: &str, limit: usize) {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(288.0).char_limit(limit)
        .margin(egui::Margin::symmetric(10, 8)));
}

fn picker(ui: &mut Ui, label: &str, current: &mut String, devices: &[String]) {
    field(ui, label);
    egui::ComboBox::from_id_salt(label).width(308.0)
        .selected_text(if current.is_empty() { "Predeterminado de Windows" } else { current.as_str() })
        .show_ui(ui, |ui| {
            ui.selectable_value(current, String::new(), "Predeterminado de Windows");
            for d in devices { ui.selectable_value(current, d.clone(), d); }
        });
}
