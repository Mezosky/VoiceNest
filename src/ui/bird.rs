//! El emblema y la animación de apertura, dibujados con vectores en cada fotograma:
//! un nido de trazos curvos y un pajarito. No hay imágenes ni GIF que decodificar.
use super::style::*;
use eframe::egui::{vec2, Mesh, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::{PI, TAU};

/// Duración de la apertura en segundos.
pub const SPLASH: f32 = 3.0;

/// Lienzo en coordenadas de 0 a 1 sobre un cuadrado de la pantalla.
struct Canvas<'a> { p: &'a Painter, origin: Pos2, size: f32, alpha: f32 }

fn ease(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); 1.0 - (1.0 - t).powi(3) }
fn overshoot(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}
/// Avance de 0 a 1 entre dos instantes.
fn span(t: f32, from: f32, to: f32) -> f32 { ((t - from) / (to - from)).clamp(0.0, 1.0) }
fn bezier(a: (f32, f32), c: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1)
}
fn cubic(out: &mut Vec<(f32, f32)>, c1: (f32, f32), c2: (f32, f32), to: (f32, f32)) {
    let from = *out.last().unwrap();
    for i in 1..=10 {
        let (t, u) = (i as f32 / 10.0, 1.0 - i as f32 / 10.0);
        let blend = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        out.push((blend(from.0, c1.0, c2.0, to.0), blend(from.1, c1.1, c2.1, to.1)));
    }
}
fn turn((x, y): (f32, f32), angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

impl Canvas<'_> {
    fn at(&self, (x, y): (f32, f32)) -> Pos2 { self.origin + vec2(x, y) * self.size }
    fn ink(&self, color: C) -> C { tint(color, self.alpha) }

    /// Polígono convexo con borde suavizado.
    fn fill(&self, points: impl IntoIterator<Item = (f32, f32)>, color: C) {
        let points = points.into_iter().map(|v| self.at(v)).collect();
        self.p.add(Shape::convex_polygon(points, self.ink(color), Stroke::NONE));
    }

    fn oval(&self, center: (f32, f32), radius: (f32, f32), angle: f32, color: C) {
        self.fill((0..40).map(|i| {
            let (sin, cos) = (TAU * i as f32 / 40.0).sin_cos();
            let (x, y) = turn((radius.0 * cos, radius.1 * sin), angle);
            (center.0 + x, center.1 + y)
        }), color);
    }

    /// Trazo curvo que se afina en las puntas: el área entre dos curvas con los mismos extremos.
    /// `reveal` lo dibuja solo hasta esa fracción, de izquierda a derecha.
    fn swoosh(&self, from: (f32, f32), to: (f32, f32), upper: (f32, f32), lower: (f32, f32), reveal: f32, color: C) {
        const STEPS: usize = 36;
        let count = (reveal.clamp(0.0, 1.0) * STEPS as f32).round() as usize;
        if count == 0 { return; }
        let color = self.ink(color);
        let mut mesh = Mesh::default();
        let mut outline = Vec::with_capacity(2 * count + 2);
        for i in 0..=count {
            let t = i as f32 / STEPS as f32;
            let (a, b) = (self.at(bezier(from, upper, to, t)), self.at(bezier(from, lower, to, t)));
            mesh.colored_vertex(a, color);
            mesh.colored_vertex(b, color);
            outline.push(a);
            if i > 0 {
                let n = 2 * i as u32;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n + 1, n);
            }
        }
        for i in (0..=count).rev() { outline.push(mesh.vertices[2 * i + 1].pos); }
        self.p.add(Shape::mesh(mesh));
        // El relleno de la malla no se suaviza; un contorno fino del mismo color sí.
        self.p.add(Shape::closed_line(outline, Stroke::new(1.0_f32, color)));
    }

    /// Silueta cerrada cualquiera, también cóncava: se triangula recortando orejas.
    fn shape(&self, outline: &[(f32, f32)], color: C) {
        let color = self.ink(color);
        let points: Vec<Pos2> = outline.iter().map(|v| self.at(*v)).collect();
        let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let area: f32 = (0..points.len()).map(|i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            a.x * b.y - b.x * a.y
        }).sum();
        let sign = area.signum();
        let mut left: Vec<u32> = (0..points.len() as u32).collect();
        let mut mesh = Mesh::default();
        for v in &points { mesh.colored_vertex(*v, color); }
        let mut guard = 0;
        while left.len() > 3 && guard < 4096 {
            guard += 1;
            let n = left.len();
            let ear = (0..n).find(|&i| {
                let (ia, ib, ic) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
                let (a, b, c) = (points[ia as usize], points[ib as usize], points[ic as usize]);
                cross(a, b, c) * sign > 0.0 && left.iter().all(|&k| {
                    let q = points[k as usize];
                    k == ia || k == ib || k == ic
                        || cross(a, b, q) * sign < 0.0 || cross(b, c, q) * sign < 0.0 || cross(c, a, q) * sign < 0.0
                })
            }).unwrap_or(0);
            mesh.add_triangle(left[(ear + n - 1) % n], left[ear], left[(ear + 1) % n]);
            left.remove(ear);
        }
        if left.len() == 3 { mesh.add_triangle(left[0], left[1], left[2]); }
        self.p.add(Shape::mesh(mesh));
        self.p.add(Shape::closed_line(points, Stroke::new(1.0_f32, color)));
    }

    fn nest(&self, reveal: [f32; 3], color: C) {
        self.swoosh((0.05, 0.50), (0.96, 0.39), (0.44, 0.71), (0.50, 0.92), reveal[0], color);
        self.swoosh((0.12, 0.63), (0.89, 0.53), (0.47, 0.90), (0.52, 1.07), reveal[1], color);
        self.swoosh((0.25, 0.775), (0.76, 0.70), (0.50, 0.97), (0.52, 1.09), reveal[2], color);
    }
}

/// Colores de un pájaro: lomo, coronilla, mejilla, vientre, tres capas del ala y cola.
struct Plumage { back: C, cap: C, cheek: C, belly: C, wing: [C; 3], tail: [C; 2] }

/// Lomo verde azulado y mejilla melocotón.
const TEAL: Plumage = Plumage {
    back: C::from_rgb(40, 116, 112), cap: C::from_rgb(64, 156, 148), cheek: C::from_rgb(242, 172, 130),
    belly: C::from_rgb(240, 234, 218), wing: [C::from_rgb(30, 92, 92), C::from_rgb(128, 214, 205), C::from_rgb(240, 234, 218)],
    tail: [C::from_rgb(30, 92, 92), C::from_rgb(22, 68, 70)],
};
/// Coronilla anaranjada, lomo pizarra y una franja pajiza en el ala.
const RUSSET: Plumage = Plumage {
    back: C::from_rgb(98, 110, 128), cap: C::from_rgb(238, 146, 72), cheek: C::from_rgb(250, 244, 226),
    belly: C::from_rgb(248, 240, 216), wing: [C::from_rgb(70, 80, 98), C::from_rgb(228, 180, 94), C::from_rgb(248, 240, 216)],
    tail: [C::from_rgb(70, 80, 98), C::from_rgb(235, 118, 102)],
};
const BEAK: [C; 2] = [C::from_rgb(58, 62, 70), C::from_rgb(96, 100, 108)];
const LEG: C = C::from_rgb(168, 122, 88);

/// Un pájaro de perfil en un cuadro de lado `k` con esquina en `corner`. Mira a la derecha,
/// o a la izquierda con `mirror`. `lift` levanta el ala (0 plegada, 1 arriba) y `blink` cierra el ojo.
struct Bird<'a> { c: &'a Canvas<'a>, look: &'a Plumage, corner: (f32, f32), k: f32, mirror: bool }

impl Bird<'_> {
    fn to(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.corner.0 + if self.mirror { 1.0 - x } else { x } * self.k, self.corner.1 + y * self.k)
    }
    fn path(&self, start: (f32, f32), curves: &[[(f32, f32); 3]], color: C) {
        let mut out = vec![self.to(start)];
        for [c1, c2, end] in curves { cubic(&mut out, self.to(*c1), self.to(*c2), self.to(*end)); }
        self.c.shape(&out, color);
    }
    fn oval(&self, center: (f32, f32), radius: (f32, f32), angle: f32, color: C) {
        let angle = if self.mirror { -angle } else { angle };
        self.c.oval(self.to(center), (radius.0 * self.k, radius.1 * self.k), angle, color);
    }
    fn line(&self, from: (f32, f32), to: (f32, f32), width: f32, color: C) {
        let c = self.c;
        c.p.line_segment([c.at(self.to(from)), c.at(self.to(to))], Stroke::new((width * self.k * c.size).max(1.0), c.ink(color)));
    }

    /// El ala gira sobre el hombro: primarias en abanico, cobertoras encima y un brillo en el hombro.
    fn wing(&self, angle: f32, shade: f32) {
        let (pivot, axis) = ((0.65, 0.39), 2.655);
        let along = |reach: f32, off: f32, spin: f32| {
            let (x, y) = turn((reach, off), axis + angle + spin);
            (pivot.0 + x, pivot.1 + y)
        };
        let tone = |color: C| if shade < 1.0 { tint(color, shade) } else { color };
        let w = &self.look.wing;
        for (i, spin) in [0.30, 0.17, 0.04, -0.09].into_iter().enumerate() {
            self.oval(along(0.37, 0.0, spin), (0.20, 0.04), axis + angle + spin, tone(if i % 2 == 0 { w[0] } else { w[2] }));
        }
        for (i, spin) in [0.26, 0.10, -0.06].into_iter().enumerate() {
            self.oval(along(0.25, 0.0, spin), (0.15, 0.05), axis + angle + spin, tone(if i == 1 { w[1] } else { w[0] }));
        }
        self.oval(along(0.15, 0.0, 0.06), (0.16, 0.085), axis + angle + 0.06, tone(w[0]));
        self.oval(along(0.10, -0.012, 0.0), (0.085, 0.042), axis + angle, tone(w[1]));
    }

    fn draw(&self, lift: f32, blink: f32, legs: bool) {
        let look = self.look;
        if lift > 0.02 { self.wing(-lift * 1.75 + 0.3, 0.7); }
        // Cola: dos plumas largas.
        for (i, (from, to, upper, lower)) in [
            ((0.32, 0.56), (0.03, 0.92), (0.14, 0.66), (0.24, 0.82)),
            ((0.30, 0.50), (-0.05, 0.82), (0.09, 0.56), (0.17, 0.74)),
        ].into_iter().enumerate() {
            self.c.swoosh(self.to(from), self.to(to), self.to(upper), self.to(lower), 1.0, look.tail[1 - i]);
        }
        if legs {
            for x in [0.48, 0.60] {
                self.line((x, 0.80), (x + 0.02, 0.965), 0.026, LEG);
                self.line((x - 0.045, 0.975), (x + 0.085, 0.975), 0.024, LEG);
            }
        }
        // Cuerpo: coronilla, lomo, vientre redondo y pecho hasta la garganta.
        let crown = [(0.84, 0.13), (0.66, 0.08), (0.56, 0.17)];
        let back = [(0.46, 0.25), (0.35, 0.40), (0.25, 0.50)];
        self.path((0.875, 0.255), &[
            crown, back,
            [(0.26, 0.60), (0.30, 0.68), (0.36, 0.73)],
            [(0.46, 0.86), (0.66, 0.90), (0.78, 0.71)],
            [(0.88, 0.57), (0.91, 0.45), (0.875, 0.345)],
        ], look.belly);
        // Sombra suave bajo el vientre para dar volumen.
        self.path((0.36, 0.73), &[
            [(0.46, 0.86), (0.66, 0.90), (0.78, 0.71)],
            [(0.66, 0.82), (0.50, 0.82), (0.36, 0.73)],
        ], tint(look.back, 0.22));
        self.oval((0.80, 0.315), (0.068, 0.05), -0.25, look.cheek);
        // Manto: del pico a la rabadilla, por encima del ojo.
        self.path((0.875, 0.255), &[
            crown, back,
            [(0.36, 0.57), (0.50, 0.57), (0.60, 0.47)],
            [(0.68, 0.40), (0.70, 0.33), (0.75, 0.295)],
            [(0.79, 0.27), (0.83, 0.262), (0.875, 0.255)],
        ], look.back);
        self.path((0.875, 0.255), &[
            crown,
            [(0.64, 0.20), (0.72, 0.215), (0.77, 0.2)],
            [(0.81, 0.19), (0.85, 0.22), (0.875, 0.255)],
        ], look.cap);
        self.c.fill([self.to((0.866, 0.246)), self.to((1.0, 0.298)), self.to((0.866, 0.302))], BEAK[0]);
        self.c.fill([self.to((0.866, 0.302)), self.to((0.972, 0.304)), self.to((0.866, 0.348))], BEAK[1]);
        self.wing(-lift * 1.75, 1.0);
        // Ojo con un punto de luz.
        self.oval((0.79, 0.238), (0.027, 0.029 * (1.0 - 0.9 * blink)), 0.0, FLOOR);
        if blink < 0.5 { self.oval((0.798, 0.229), (0.009, 0.009), 0.0, INK); }
    }
}

/// El emblema: el nido y dos pájaros posados en el borde, uno frente al otro.
pub fn mark(p: &Painter, r: Rect) {
    let size = r.width().min(r.height());
    let c = Canvas { p, origin: r.center() - vec2(0.5, 0.60) * size, size, alpha: 1.0 };
    Bird { c: &c, look: &TEAL, corner: (0.065, 0.214), k: 0.37, mirror: false }.draw(0.0, 0.0, true);
    Bird { c: &c, look: &RUSSET, corner: (0.60, 0.20), k: 0.325, mirror: true }.draw(0.0, 0.0, true);
    c.nest([1.0; 3], INK);
}

/// Batido de alas entre dos instantes: sube y baja `beats` veces y se apaga.
fn flutter(t: f32, from: f32, to: f32, beats: f32) -> f32 {
    let f = span(t, from, to);
    if f <= 0.0 || f >= 1.0 { 0.0 } else { (0.5 - 0.5 * (f * TAU * beats).cos()) * (1.0 - f).powf(0.35) }
}

/// La apertura: el nido se traza, asoman dos pájaros y uno saluda al otro por un megáfono.
/// `t` son los segundos desde que se abrió la ventana.
pub fn splash(p: &Painter, r: Rect, t: f32) {
    let size = r.width().min(r.height()) * 0.46;
    let c = Canvas { p, origin: r.center() - vec2(0.5, 0.62) * size, size, alpha: 1.0 };

    // El segundo pájaro asoma después y da un respingo cuando suena el megáfono.
    let startle = flutter(t, 2.12, 2.75, 3.0);
    let beat = flutter(t, 1.25, 1.75, 2.0).max(startle);
    let rise = (1.0 - overshoot(span(t, 0.85, 1.3))) * 0.34 - beat * 0.025 - startle * 0.03;
    let friend = Canvas { alpha: span(t, 0.85, 0.97), ..c };
    Bird { c: &friend, look: &RUSSET, corner: (0.565, 0.215 + rise), k: 0.43, mirror: true }
        .draw(beat, 1.0 - (span(t, 2.2, 2.36) * 2.0 - 1.0).abs(), false);

    // El primero sube desde dentro del nido y se mece con cada aleteo.
    let beat = flutter(t, 0.75, 1.7, 4.0);
    let rise = (1.0 - overshoot(span(t, 0.3, 0.78))) * 0.36 - beat * 0.03;
    let first = Canvas { alpha: span(t, 0.3, 0.42), ..c };
    let (corner, k) = ((0.03, 0.135 + rise), 0.5);
    Bird { c: &first, look: &TEAL, corner, k, mirror: false }.draw(beat, 1.0 - (span(t, 1.5, 1.66) * 2.0 - 1.0).abs(), false);

    let megaphone = overshoot(span(t, 1.8, 2.15));
    if megaphone > 0.0 {
        // Lo sujeta con el pico, apuntando hacia arriba.
        let (mouth, dir) = ((corner.0 + 0.985 * k, corner.1 + 0.3 * k), turn((1.0, 0.0), -0.95));
        let side = (-dir.1, dir.0);
        let reach = 0.17 * megaphone;
        let point = |along: f32, across: f32| (mouth.0 + dir.0 * along + side.0 * across, mouth.1 + dir.1 * along + side.1 * across);
        first.fill([point(0.0, -0.018), point(reach, -0.075 * megaphone), point(reach, 0.075 * megaphone), point(0.0, 0.018)], STRAW);
        first.oval(point(reach, 0.0), (0.02 * megaphone, 0.08 * megaphone), -0.95, INK);
        // Tres ondas salen del megáfono, una tras otra.
        for wave in 0..3 {
            let life = span(t, 2.1 + 0.13 * wave as f32, 2.8 + 0.13 * wave as f32);
            if life <= 0.0 || life >= 1.0 { continue; }
            let radius = 0.06 + 0.065 * wave as f32 + 0.06 * ease(life);
            let center = point(reach, 0.0);
            let arc = (0..=14).map(|i| {
                let (x, y) = turn((radius, 0.0), -0.95 + (i as f32 / 14.0 - 0.5) * 1.15);
                c.at((center.0 + x, center.1 + y))
            }).collect();
            p.add(Shape::line(arc, Stroke::new(0.018 * size, tint(EGG, (life * PI).sin()))));
        }
    }

    c.nest([ease(span(t, 0.0, 0.42)), ease(span(t, 0.1, 0.52)), ease(span(t, 0.2, 0.6))], INK);
}
