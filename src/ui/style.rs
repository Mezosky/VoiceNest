//! Identidad visual de VoiceNest: pinar al anochecer, paja y huevo de petirrojo.
//! El emblema y la animación de apertura están en `bird.rs`.
use eframe::egui::{
    self, pos2, vec2, Align2, CornerRadius, FontId, Painter, Pos2, Rect, Response, RichText,
    Sense, Shape, Stroke, Ui, Vec2,
};
pub use eframe::egui::Color32 as C;

pub const FLOOR: C = C::from_rgb(11, 16, 15);
pub const SIDE: C = C::from_rgb(16, 23, 21);
pub const BASE: C = C::from_rgb(22, 30, 28);
pub const CARD: C = C::from_rgb(31, 42, 39);
pub const CARD_HI: C = C::from_rgb(41, 55, 51);
pub const LINE: C = C::from_rgb(54, 70, 65);
pub const SOFT: C = C::from_rgb(146, 162, 154);
pub const INK: C = C::from_rgb(237, 233, 221);
pub const STRAW: C = C::from_rgb(228, 180, 94);
pub const EGG: C = C::from_rgb(128, 214, 205);
pub const BERRY: C = C::from_rgb(235, 118, 102);
const PLUMAGE: [C; 6] = [
    STRAW, EGG, C::from_rgb(232, 150, 122), C::from_rgb(166, 196, 124),
    C::from_rgb(178, 168, 232), C::from_rgb(132, 178, 226),
];

pub fn tint(c: C, alpha: f32) -> C { c.gamma_multiply(alpha) }

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(INK);
    v.panel_fill = BASE;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.extreme_bg_color = FLOOR;
    v.selection.bg_fill = tint(STRAW, 0.3);
    v.selection.stroke = Stroke::new(1.0_f32, STRAW);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    for (w, fill) in [(&mut v.widgets.inactive, CARD), (&mut v.widgets.hovered, CARD_HI),
        (&mut v.widgets.active, CARD_HI), (&mut v.widgets.open, CARD_HI)] {
        w.bg_fill = fill; w.weak_bg_fill = fill; w.corner_radius = CornerRadius::same(8);
        w.bg_stroke = Stroke::NONE;
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 8.0);
        s.spacing.interact_size.y = 32.0;
    });
}

pub fn section(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).size(10.5).color(SOFT).extra_letter_spacing(1.4));
}
pub fn note(ui: &mut Ui, label: &str) { ui.label(RichText::new(label).size(13.0).color(SOFT)); }
pub fn heading(ui: &mut Ui, label: &str) { ui.label(RichText::new(label).size(24.0).color(INK)); }
pub fn field(ui: &mut Ui, label: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(label).size(12.0).color(SOFT));
}

pub fn button(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let (bg, fg) = if primary { (STRAW, FLOOR) } else { (CARD, INK) };
    ui.add(egui::Button::new(RichText::new(label).color(fg)).fill(bg)
        .stroke(Stroke::NONE).corner_radius(8).min_size(vec2(148.0, 36.0))).clicked()
}

/// Tres barras de nivel: el glifo de las salas.
pub fn bars(p: &Painter, c: Pos2, size: f32, color: C) {
    for (i, h) in [0.42, 0.8, 0.56].into_iter().enumerate() {
        let x = c.x + (i as f32 - 1.0) * size * 0.3;
        p.rect_filled(Rect::from_center_size(pos2(x, c.y), vec2(size * 0.17, size * h)), size * 0.09, color);
    }
}

pub fn plumage(seat: usize) -> C { PLUMAGE[seat % PLUMAGE.len()] }

/// Avatar con la foto de perfil o, si no hay, la inicial. `glow` va de 0 a 1 y dibuja el anillo de quien habla.
pub fn avatar(p: &Painter, c: Pos2, radius: f32, name: &str, seat: usize, glow: f32, photo: Option<&egui::TextureHandle>) {
    let color = plumage(seat);
    if glow > 0.01 {
        p.circle_stroke(c, radius + 3.0, Stroke::new((radius * 0.08).max(1.5), tint(EGG, glow)));
    }
    if let Some(photo) = photo {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.add(egui::epaint::RectShape::filled(Rect::from_center_size(c, Vec2::splat(radius * 2.0)), radius, C::WHITE)
            .with_texture(photo.id(), whole));
        return;
    }
    p.circle_filled(c, radius, tint(color, 0.22));
    let mut initial = [0; 4];
    let letter = name.chars().next().and_then(|ch| ch.to_uppercase().next()).unwrap_or('?');
    p.text(c, Align2::CENTER_CENTER, letter.encode_utf8(&mut initial), FontId::proportional(radius), color);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon { Mic, MicOff, Sliders, Leave, Refresh, Lock, Star, StarOff, Close }

pub fn icon(p: &Painter, c: Pos2, s: f32, kind: Icon, color: C) {
    let w = Stroke::new((s * 0.09).max(1.5), color);
    let at = |x: f32, y: f32| c + vec2(x, y) * s;
    let arc = |center: Pos2, r: f32, from: f32, to: f32| -> Vec<Pos2> {
        (0..=16).map(|i| {
            let a = (from + (to - from) * i as f32 / 16.0).to_radians();
            center + vec2(a.cos(), a.sin()) * r * s
        }).collect()
    };
    match kind {
        Icon::Mic | Icon::MicOff => {
            p.rect_filled(Rect::from_center_size(at(0.0, -0.12), vec2(0.26, 0.5) * s), s * 0.13, color);
            p.add(Shape::line(arc(at(0.0, -0.06), 0.27, 0.0, 180.0), w));
            p.line_segment([at(0.0, 0.21), at(0.0, 0.38)], w);
            if kind == Icon::MicOff {
                p.line_segment([at(-0.36, -0.36), at(0.36, 0.36)], Stroke::new(w.width + 0.5, color));
            }
        }
        Icon::Sliders => for (y, knob) in [(-0.26, 0.14), (0.0, -0.16), (0.26, 0.04)] {
            p.line_segment([at(-0.36, y), at(0.36, y)], w);
            p.circle_filled(at(knob, y), s * 0.1, color);
        },
        Icon::Leave => {
            p.add(Shape::line(vec![at(-0.02, -0.34), at(-0.34, -0.34), at(-0.34, 0.34), at(-0.02, 0.34)], w));
            p.line_segment([at(-0.1, 0.0), at(0.38, 0.0)], w);
            p.add(Shape::line(vec![at(0.2, -0.18), at(0.38, 0.0), at(0.2, 0.18)], w));
        }
        Icon::Lock => {
            p.rect_filled(Rect::from_center_size(at(0.0, 0.14), vec2(0.58, 0.44) * s), s * 0.08, color);
            p.add(Shape::line(arc(at(0.0, -0.1), 0.19, 180.0, 360.0), w));
            p.line_segment([at(-0.19, -0.1), at(-0.19, 0.0)], w);
            p.line_segment([at(0.19, -0.1), at(0.19, 0.0)], w);
        }
        Icon::Star | Icon::StarOff => {
            let points: Vec<Pos2> = (0..10).map(|i| {
                let a = (-90.0 + 36.0 * i as f32).to_radians();
                c + vec2(a.cos(), a.sin()) * s * if i % 2 == 0 { 0.42 } else { 0.18 }
            }).collect();
            if kind == Icon::Star {
                // Una estrella no es convexa: se rellena como abanico desde el centro.
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(c, color);
                for point in &points { mesh.colored_vertex(*point, color); }
                for i in 0..10 { mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 10); }
                p.add(mesh);
            }
            p.add(Shape::closed_line(points, Stroke::new(w.width * 0.8, color)));
        }
        Icon::Close => {
            p.line_segment([at(-0.24, -0.24), at(0.24, 0.24)], w);
            p.line_segment([at(-0.24, 0.24), at(0.24, -0.24)], w);
        }
        Icon::Refresh => {
            p.add(Shape::line(arc(c, 0.32, -50.0, 230.0), w));
            p.add(Shape::line(vec![at(0.02, -0.4), at(0.24, -0.26), at(0.06, -0.08)], w));
        }
    }
}

/// Botón de icono. `fill` lo convierte en un botón redondo con fondo propio.
pub fn icon_button(ui: &mut Ui, size: f32, kind: Icon, hint: &str, color: C, fill: Option<C>) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hover = resp.hovered();
    match fill {
        Some(bg) => { ui.painter().circle_filled(r.center(), size / 2.0, if hover { CARD_HI } else { bg }); }
        None if hover => { ui.painter().rect_filled(r, 8, CARD); }
        None => {}
    }
    icon(ui.painter(), r.center(), size * 0.5, kind, color);
    resp.on_hover_text(hint).clicked()
}

/// Fila de la barra lateral. Quien llama pinta el contenido sobre el rectángulo.
pub fn row(ui: &mut Ui, height: f32, selected: bool, clickable: bool) -> (Rect, Response) {
    let sense = if clickable { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
    if selected || (clickable && resp.hovered()) { ui.painter().rect_filled(r, 8, CARD); }
    (r, resp)
}

pub fn text(p: &Painter, clip: Rect, pos: Pos2, anchor: Align2, label: &str, size: f32, color: C) {
    p.with_clip_rect(clip).text(pos, anchor, label, FontId::proportional(size), color);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Caption { Minimize, Maximize, Restore, Close }

/// Botón de la barra de título: minimizar, maximizar o cerrar.
pub fn caption(ui: &mut Ui, kind: Caption) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(44.0, 32.0), Sense::click());
    let danger = kind == Caption::Close && resp.hovered();
    if resp.hovered() { ui.painter().rect_filled(r, 0, if danger { BERRY } else { CARD }); }
    let line = Stroke::new(1.2_f32, if danger { FLOOR } else if resp.hovered() { INK } else { SOFT });
    let (p, c, h) = (ui.painter(), r.center(), 4.5);
    match kind {
        Caption::Minimize => { p.line_segment([c + vec2(-h, 0.5), c + vec2(h, 0.5)], line); }
        Caption::Maximize => { p.rect_stroke(Rect::from_center_size(c, Vec2::splat(2.0 * h)), 1, line, egui::StrokeKind::Middle); }
        Caption::Restore => {
            p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), Vec2::splat(2.0 * h - 2.0)), 1, line, egui::StrokeKind::Middle);
            p.line_segment([c + vec2(-h + 2.5, -h), c + vec2(h, -h)], line);
            p.line_segment([c + vec2(h, -h), c + vec2(h, h - 2.5)], line);
        }
        Caption::Close => {
            p.line_segment([c + vec2(-h, -h), c + vec2(h, h)], line);
            p.line_segment([c + vec2(-h, h), c + vec2(h, -h)], line);
        }
    }
    resp.clicked()
}
