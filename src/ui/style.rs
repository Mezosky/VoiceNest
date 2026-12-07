use eframe::egui::{self, Color32, FontId, Frame, Margin, RichText, Stroke, Ui, Vec2};
pub use eframe::egui::Color32 as C;
pub const BASE: C = C::from_rgb(25,26,32);
pub const SIDE: C = C::from_rgb(30,31,39);
pub const CARD: C = C::from_rgb(41,42,53);
pub const SOFT: C = C::from_rgb(170,170,190);
pub const INK: C = C::from_rgb(242,241,250);
pub const VIOLET: C = C::from_rgb(168,155,255);
pub const GREEN: C = C::from_rgb(112,220,171);
pub const RED: C = C::from_rgb(251,155,157);

pub fn section(ui: &mut Ui, label: &str) { ui.label(RichText::new(label).size(11.0).strong().color(SOFT)); }
pub fn note(ui: &mut Ui, label: &str) { ui.label(RichText::new(label).size(14.0).color(SOFT)); }
pub fn heading(ui: &mut Ui, label: &str) { ui.label(RichText::new(label).size(32.0).strong().color(INK)); }
pub fn button(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let (bg, fg) = if primary { (VIOLET, BASE) } else { (CARD, INK) };
    ui.add(egui::Button::new(RichText::new(label).strong().color(fg)).fill(bg)
        .stroke(Stroke::NONE).corner_radius(7).min_size(Vec2::new(96.0,35.0))).clicked()
}
pub fn tile() -> Frame {
    Frame::new().fill(CARD).corner_radius(10).inner_margin(Margin::symmetric(15,12))
}
pub fn wave(ui: &mut Ui, size: f32, fg: C, bg: C) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter(); p.rect_filled(r, 9, bg);
    for (i, h) in [0.22,0.48,0.64,0.39,0.2].into_iter().enumerate() {
        let pos = r.center() + egui::vec2((i as f32 - 2.0)*size*0.135, 0.0);
        p.rect_filled(egui::Rect::from_center_size(pos,egui::vec2(size*0.083,h*size)), 2, fg);
    }
}
pub fn avatar(ui: &mut Ui, name: &str, seat: usize, active: bool) {
    let colors = [VIOLET,C::from_rgb(137,194,229),C::from_rgb(242,174,139),C::from_rgb(182,205,152)];
    let (r,_) = ui.allocate_exact_size(Vec2::splat(36.0),egui::Sense::hover());
    let c = colors[seat % colors.len()];
    let p = ui.painter(); p.circle_filled(r.center(),16.0,c.gamma_multiply(0.28));
    if active { p.circle_stroke(r.center(),17.0,Stroke::new(2.0,GREEN)); }
    p.text(r.center(),egui::Align2::CENTER_CENTER,name.chars().next().unwrap_or('?').to_uppercase().to_string(),FontId::proportional(18.0),c);
}
pub fn nav(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let bg = if selected { Color32::from_rgb(54,50,75) } else { SIDE };
    ui.add_sized([ui.available_width(),37.0],egui::Button::new(RichText::new(label).size(15.0)
        .color(if selected { INK } else { SOFT })).fill(bg).stroke(Stroke::NONE).corner_radius(7)).clicked()
}
