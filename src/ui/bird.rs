//! El emblema y la animación de apertura, dibujados con vectores en cada fotograma:
//! un nido de trazos curvos y un pajarito. No hay imágenes ni GIF que decodificar.
use super::style::*;
use eframe::egui::{vec2, Mesh, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::{PI, TAU};

/// Duración de la apertura en segundos.
pub const SPLASH: f32 = 2.9;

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

    fn nest(&self, reveal: [f32; 3], color: C) {
        self.swoosh((0.05, 0.50), (0.96, 0.39), (0.44, 0.71), (0.50, 0.92), reveal[0], color);
        self.swoosh((0.12, 0.63), (0.89, 0.53), (0.47, 0.90), (0.52, 1.07), reveal[1], color);
        self.swoosh((0.25, 0.775), (0.76, 0.70), (0.50, 0.97), (0.52, 1.09), reveal[2], color);
    }
}

/// El emblema: el nido y un pajarito posado en el borde.
pub fn mark(p: &Painter, r: Rect) {
    let size = r.width().min(r.height());
    let c = Canvas { p, origin: r.center() - vec2(0.5, 0.63) * size, size, alpha: 1.0 };
    c.fill([(0.21, 0.455), (0.075, 0.385), (0.10, 0.47), (0.22, 0.505)], STRAW_DEEP);
    c.oval((0.285, 0.455), (0.105, 0.078), -0.3, STRAW);
    c.oval((0.365, 0.375), (0.058, 0.058), 0.0, STRAW);
    c.fill([(0.412, 0.352), (0.475, 0.378), (0.412, 0.400)], BERRY);
    c.oval((0.265, 0.462), (0.068, 0.04), -0.2, STRAW_DEEP);
    c.oval((0.378, 0.365), (0.013, 0.013), 0.0, FLOOR);
    c.nest([1.0; 3], INK);
}

/// La apertura: el nido se traza, el pajarito asoma, aletea y saluda por el megáfono.
/// `t` son los segundos desde que se abrió la ventana.
pub fn splash(p: &Painter, r: Rect, t: f32) {
    let size = r.width().min(r.height()) * 0.46;
    let c = Canvas { p, origin: r.center() - vec2(0.5, 0.62) * size, size, alpha: 1.0 };

    // El pajarito sube desde dentro del nido y se mece con cada aleteo.
    let flap = span(t, 0.7, 1.75);
    let beat = (flap * TAU * 4.0).sin() * (1.0 - flap).powf(0.6) * f32::from(flap > 0.0 && flap < 1.0);
    let rise = (1.0 - overshoot(span(t, 0.3, 0.75))) * 0.34 - beat.max(0.0) * 0.022;
    let y = |v: f32| v + rise;
    let bird = Canvas { alpha: span(t, 0.3, 0.42), ..c };

    // Alas: plegadas hacia abajo en reposo, abiertas hacia arriba en el batido.
    let megaphone = overshoot(span(t, 1.7, 2.05));
    let wing = |side: f32, angle: f32| {
        let (x, y_) = turn((0.115, 0.0), angle);
        bird.oval((0.5 + side * (0.1 + x), y(0.385) + y_), (0.135, 0.062), angle * side, STRAW_DEEP);
    };
    let rest = 1.15;
    let open = rest - (1.55 + 0.75 * beat) * ease(span(t, 0.7, 0.8)) * (1.0 - ease(span(t, 1.6, 1.8)));
    wing(-1.0, open);
    // El ala derecha termina sujetando el megáfono.
    wing(1.0, open + (-0.95 - rest) * span(t, 1.65, 1.9) * f32::from(megaphone > 0.0));

    for (dx, lean) in [(-0.035, -0.5), (0.0, 0.0), (0.035, 0.5)] {
        bird.fill([(0.5 + dx - 0.014, y(0.165)), (0.5 + dx + lean * 0.05, y(0.105)), (0.5 + dx + 0.014, y(0.165))], STRAW_DEEP);
    }
    bird.oval((0.5, y(0.43)), (0.15, 0.165), 0.0, STRAW);
    bird.oval((0.5, y(0.25)), (0.105, 0.1), 0.0, STRAW);
    bird.oval((0.5, y(0.47)), (0.092, 0.105), 0.0, tint(INK, 0.9));
    // Parpadea una vez antes de hablar.
    let blink = 1.0 - (1.0 - (span(t, 1.45, 1.6) * 2.0 - 1.0).abs()) * 0.9;
    for x in [0.455, 0.545] { bird.oval((x, y(0.243)), (0.017, 0.019 * blink), 0.0, FLOOR); }
    bird.fill([(0.472, y(0.272)), (0.528, y(0.272)), (0.5, y(0.318))], BERRY);

    if megaphone > 0.0 {
        let (mouth, dir) = ((0.565, y(0.305)), turn((1.0, 0.0), -0.42));
        let side = (-dir.1, dir.0);
        let reach = 0.215 * megaphone;
        let point = |along: f32, across: f32| (mouth.0 + dir.0 * along + side.0 * across, mouth.1 + dir.1 * along + side.1 * across);
        bird.fill([point(0.0, -0.022), point(reach, -0.092 * megaphone), point(reach, 0.092 * megaphone), point(0.0, 0.022)], EGG);
        bird.oval(point(reach, 0.0), (0.024 * megaphone, 0.098 * megaphone), -0.42, INK);
        bird.fill([point(0.045, 0.02), point(0.085, 0.03), point(0.075, 0.085), point(0.04, 0.075)], STRAW_DEEP);
        // Tres ondas salen del megáfono, una tras otra.
        for k in 0..3 {
            let life = span(t, 2.0 + 0.13 * k as f32, 2.75 + 0.13 * k as f32);
            if life <= 0.0 || life >= 1.0 { continue; }
            let radius = 0.07 + 0.075 * k as f32 + 0.07 * ease(life);
            let center = point(reach, 0.0);
            let arc = (0..=14).map(|i| {
                let (x, y_) = turn((radius, 0.0), -0.42 + (i as f32 / 14.0 - 0.5) * 1.15);
                c.at((center.0 + x, center.1 + y_))
            }).collect();
            let fade = (life * PI).sin();
            p.add(Shape::line(arc, Stroke::new(0.02 * size, tint(EGG, fade))));
        }
    }

    c.nest([ease(span(t, 0.0, 0.42)), ease(span(t, 0.1, 0.52)), ease(span(t, 0.2, 0.6))], INK);
}
