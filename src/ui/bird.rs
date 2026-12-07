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

/// El pajarito de perfil, mirando a la derecha, en un cuadro de lado `k` con esquina en `corner`.
/// `lift` levanta el ala (0 plegada, 1 arriba) y `blink` cierra el ojo.
fn songbird(c: &Canvas, corner: (f32, f32), k: f32, lift: f32, blink: f32, legs: bool) {
    let to = |(x, y): (f32, f32)| (corner.0 + x * k, corner.1 + y * k);
    let path = |start: (f32, f32), curves: &[[(f32, f32); 3]]| {
        let mut out = vec![to(start)];
        for [c1, c2, end] in curves { cubic(&mut out, to(*c1), to(*c2), to(*end)); }
        out
    };
    // El ala nace en el hombro y gira sobre él.
    let wing = |angle: f32, color: C| {
        let pivot = (0.63, 0.40);
        let place = |v: (f32, f32)| { let (x, y) = turn((v.0 - pivot.0, v.1 - pivot.1), angle); (pivot.0 + x, pivot.1 + y) };
        c.shape(&path(place((0.66, 0.37)), &[
            [place((0.50, 0.30)), place((0.30, 0.42)), place((0.13, 0.66))],
            [place((0.30, 0.66)), place((0.52, 0.62)), place((0.66, 0.37))],
        ]), color);
    };
    if lift > 0.02 { wing(lift * 1.9 - 0.25, tint(STRAW_DEEP, 0.72)); }
    if legs {
        for x in [0.50, 0.60] {
            c.p.line_segment([c.at(to((x, 0.80))), c.at(to((x + 0.02, 0.97)))], Stroke::new(0.035 * k * c.size, c.ink(STRAW_DEEP)));
        }
    }
    // Cuerpo: coronilla, lomo, cola larga, vientre redondo y pecho hasta la garganta.
    c.shape(&path((0.875, 0.255), &[
        [(0.84, 0.13), (0.66, 0.08), (0.56, 0.17)],
        [(0.46, 0.25), (0.35, 0.40), (0.25, 0.50)],
        [(0.17, 0.58), (0.08, 0.67), (0.0, 0.77)],
        [(0.01, 0.79), (0.03, 0.81), (0.05, 0.82)],
        [(0.14, 0.76), (0.24, 0.72), (0.33, 0.71)],
        [(0.42, 0.86), (0.66, 0.90), (0.78, 0.71)],
        [(0.88, 0.57), (0.91, 0.45), (0.875, 0.345)],
    ]), STRAW);
    // Pecho claro, como el de un petirrojo visto a contraluz.
    c.shape(&path((0.872, 0.36), &[
        [(0.90, 0.50), (0.86, 0.62), (0.76, 0.72)],
        [(0.68, 0.80), (0.56, 0.84), (0.47, 0.81)],
        [(0.62, 0.76), (0.76, 0.62), (0.872, 0.36)],
    ]), tint(INK, 0.92));
    c.fill([to((0.868, 0.247)), to((1.0, 0.305)), to((0.868, 0.352))], BERRY);
    wing(lift * 1.9, STRAW_DEEP);
    c.oval(to((0.79, 0.222)), (0.024 * k, 0.026 * k * (1.0 - 0.9 * blink)), 0.0, FLOOR);
}

/// El emblema: el nido y un pajarito posado en el borde.
pub fn mark(p: &Painter, r: Rect) {
    let size = r.width().min(r.height());
    let c = Canvas { p, origin: r.center() - vec2(0.5, 0.60) * size, size, alpha: 1.0 };
    songbird(&c, (0.10, 0.235), 0.34, 0.0, 0.0, true);
    c.nest([1.0; 3], INK);
}

/// La apertura: el nido se traza, el pajarito asoma, aletea y saluda por el megáfono.
/// `t` son los segundos desde que se abrió la ventana.
pub fn splash(p: &Painter, r: Rect, t: f32) {
    let size = r.width().min(r.height()) * 0.46;
    let c = Canvas { p, origin: r.center() - vec2(0.5, 0.62) * size, size, alpha: 1.0 };

    // El pajarito sube desde dentro del nido y se mece con cada aleteo.
    let flap = span(t, 0.75, 1.85);
    let beat = if flap > 0.0 && flap < 1.0 { (0.5 - 0.5 * (flap * TAU * 4.0).cos()) * (1.0 - flap).powf(0.35) } else { 0.0 };
    let rise = (1.0 - overshoot(span(t, 0.3, 0.78))) * 0.36 - beat * 0.03;
    let bird = Canvas { alpha: span(t, 0.3, 0.42), ..c };
    let (corner, k) = ((0.20, 0.135 + rise), 0.56);
    let blink = 1.0 - (span(t, 1.5, 1.66) * 2.0 - 1.0).abs();
    songbird(&bird, corner, k, beat, blink, false);

    let megaphone = overshoot(span(t, 1.8, 2.15));
    if megaphone > 0.0 {
        // Lo sujeta con el pico, apuntando hacia arriba.
        let (mouth, dir) = ((corner.0 + 0.985 * k, corner.1 + 0.3 * k), turn((1.0, 0.0), -0.5));
        let side = (-dir.1, dir.0);
        let reach = 0.2 * megaphone;
        let point = |along: f32, across: f32| (mouth.0 + dir.0 * along + side.0 * across, mouth.1 + dir.1 * along + side.1 * across);
        bird.fill([point(0.0, -0.02), point(reach, -0.085 * megaphone), point(reach, 0.085 * megaphone), point(0.0, 0.02)], EGG);
        bird.oval(point(reach, 0.0), (0.022 * megaphone, 0.091 * megaphone), -0.5, INK);
        // Tres ondas salen del megáfono, una tras otra.
        for wave in 0..3 {
            let life = span(t, 2.1 + 0.13 * wave as f32, 2.8 + 0.13 * wave as f32);
            if life <= 0.0 || life >= 1.0 { continue; }
            let radius = 0.07 + 0.075 * wave as f32 + 0.07 * ease(life);
            let center = point(reach, 0.0);
            let arc = (0..=14).map(|i| {
                let (x, y) = turn((radius, 0.0), -0.5 + (i as f32 / 14.0 - 0.5) * 1.15);
                c.at((center.0 + x, center.1 + y))
            }).collect();
            p.add(Shape::line(arc, Stroke::new(0.02 * size, tint(EGG, (life * PI).sin()))));
        }
    }

    c.nest([ease(span(t, 0.0, 0.42)), ease(span(t, 0.1, 0.52)), ease(span(t, 0.2, 0.6))], INK);
}
