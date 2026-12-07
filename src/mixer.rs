use crate::{Frame, SAMPLES, SEATS};

const WINDOW: usize = 16;
/// Tope del volumen por persona, en tanto por ciento.
pub const MAX_VOLUME: u32 = 200;

#[derive(Clone, Copy)]
pub struct Voice {
    pub seat: u8,
    pub sequence: u32,
    pub pcm: Frame,
}

/// Tramas seguidas sin incidencias antes de devolver margen (15 s).
const CALM: u32 = 3000;
/// Tramas seguidas con el búfer más lleno de lo necesario antes de recortar una (0,5 s).
const CROWDED: u32 = 100;
/// Cuánto suena la última trama buena al repetirla una, dos y tres veces, en tanto por ciento.
const FADE: [i32; 3] = [60, 35, 15];

/// La cola de una persona. Reordena sus tramas y adapta el margen a la red:
/// si una trama llega tarde, espera un poco más; si la red se calma, vuelve a acortar la espera.
struct Track {
    slots: [Option<(u32, Frame)>; WINDOW],
    next: Option<u32>,
    prefill: usize,
    misses: usize,
    /// La trama más reciente recibida, para saber cuántas esperan.
    newest: u32,
    /// Tramas de margen añadidas al búfer elegido, y hasta cuántas se permiten ahora.
    extra: usize,
    allowed: usize,
    /// Si la trama que falta ya tuvo su turno de espera.
    held: bool,
    calm: u32,
    crowded: u32,
    /// La última trama buena y cuántas veces se ha repetido para tapar un hueco.
    last: Frame,
    repeats: usize,
}

impl Track {
    fn new() -> Self {
        Self {
            slots: [None; WINDOW], next: None, prefill: 0, misses: 0, newest: 0, extra: 0, allowed: 1,
            held: false, calm: 0, crowded: 0, last: [0; SAMPLES], repeats: FADE.len(),
        }
    }

    fn restart(&mut self, seq: u32, delay: usize) {
        self.slots.fill(None);
        self.next = Some(seq);
        self.newest = seq;
        self.prefill = delay;
        self.misses = 0;
        self.held = false;
        self.crowded = 0;
    }

    fn push(&mut self, v: Voice, delay: usize) {
        if let Some(next) = self.next {
            let offset = v.sequence.wrapping_sub(next) as i32;
            if offset < 0 {
                // Accept an earlier frame only while initially priming the track.
                if self.prefill == 0 || offset < -(delay as i32) {
                    // Llegó cuando su turno ya había pasado: la red varía más de lo que cubre el margen.
                    if self.prefill == 0 { self.allowed = (self.allowed + 1).min(WINDOW - 4 - delay); self.calm = 0; }
                    return;
                }
                self.next = Some(v.sequence);
            } else if offset as usize >= WINDOW {
                self.restart(v.sequence, delay);
            }
        } else {
            self.restart(v.sequence, delay);
        }
        // Llegó justo a tiempo gracias al margen añadido: sigue haciendo falta, así que no se devuelve.
        if self.prefill == 0 && self.extra > 0 && self.next == Some(v.sequence) { self.calm = 0; }
        if (v.sequence.wrapping_sub(self.newest) as i32) > 0 { self.newest = v.sequence; }
        self.slots[v.sequence as usize % WINDOW] = Some((v.sequence, v.pcm));
    }

    /// Tapa un hueco con la última trama buena, cada vez más baja, en lugar de un corte seco.
    fn conceal(&mut self) -> Option<Frame> {
        let level = *FADE.get(self.repeats)?;
        self.repeats += 1;
        Some(self.last.map(|sample| (i32::from(sample) * level / 100) as i16))
    }

    fn take(&mut self, delay: usize) -> (Option<Frame>, bool) {
        let Some(next) = self.next else { return (None, false) };
        if self.prefill != 0 { self.prefill -= 1; return (None, false); }
        let slot = &mut self.slots[next as usize % WINDOW];
        if let Some((_, frame)) = slot.take_if(|(seq, _)| *seq == next) {
            self.next = Some(next.wrapping_add(1));
            (self.misses, self.held, self.repeats, self.last) = (0, false, 0, frame);
            // Tras un rato sin incidencias, el margen añadido se devuelve poco a poco.
            self.calm += 1;
            if self.calm >= CALM {
                self.calm = 0;
                self.extra = self.extra.saturating_sub(1);
                self.allowed = self.allowed.saturating_sub(1).max(1);
            }
            // Si esperan más tramas de las necesarias, se salta una para no acumular retraso.
            let waiting = self.newest.wrapping_sub(next) as i32;
            self.crowded = if waiting > (delay + self.extra) as i32 + 1 { self.crowded + 1 } else { 0 };
            if self.crowded >= CROWDED {
                self.crowded = 0;
                self.slots[next.wrapping_add(1) as usize % WINDOW] = None;
                self.next = Some(next.wrapping_add(2));
            }
            return (Some(frame), false);
        }
        *slot = None;
        self.calm = 0;
        // La primera vez que falta una trama se la espera un turno: si solo venía tarde, no se pierde
        // y el búfer queda una trama más largo.
        if !self.held && self.extra < self.allowed {
            self.held = true;
            self.extra += 1;
            return (self.conceal(), true);
        }
        self.held = false;
        self.next = Some(next.wrapping_add(1));
        self.misses += 1;
        // A stopped stream is primed anew when the talker returns.
        if self.misses >= WINDOW { self.next = None; self.extra = 0; self.allowed = 1; }
        (self.conceal(), true)
    }
}

pub struct Mixer {
    tracks: Vec<Track>,
    delay: usize,
    /// Volumen de cada asiento en tanto por ciento; 100 deja la voz como llega.
    volume: [i32; SEATS],
}

impl Mixer {
    pub fn new(delay: usize) -> Self {
        Self { tracks: (0..SEATS).map(|_| Track::new()).collect(), delay: delay.clamp(1, WINDOW / 2), volume: [100; SEATS] }
    }
    pub fn push(&mut self, voice: Voice) {
        if let Some(track) = self.tracks.get_mut(voice.seat as usize) { track.push(voice, self.delay); }
    }
    pub fn set_volume(&mut self, seat: usize, percent: u32) {
        if let Some(volume) = self.volume.get_mut(seat) { *volume = percent.min(MAX_VOLUME) as i32; }
    }
    /// Milisegundos de margen que la mezcla ha añadido por su cuenta al búfer elegido.
    pub fn cushion_ms(&self) -> u32 {
        self.tracks.iter().filter(|track| track.next.is_some()).map(|track| track.extra).max().unwrap_or(0) as u32 * 5
    }
    pub fn render(&mut self, out: &mut Frame) -> u64 {
        let mut sum = [0_i32; SAMPLES];
        let mut missing = 0;
        for (track, &volume) in self.tracks.iter_mut().zip(&self.volume) {
            let (frame, gap) = track.take(self.delay);
            missing += u64::from(gap);
            let Some(frame) = frame else { continue };
            if volume == 100 { for (s, v) in sum.iter_mut().zip(frame) { *s += i32::from(v); } }
            else if volume != 0 { for (s, v) in sum.iter_mut().zip(frame) { *s += i32::from(v) * volume / 100; } }
        }
        for (dst, s) in out.iter_mut().zip(sum) { *dst = s.clamp(-32768, 32767) as i16; }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(seat: u8, sequence: u32, sample: i16) -> Voice { Voice { seat, sequence, pcm: [sample; SAMPLES] } }
    #[test]
    fn each_seat_is_mixed_at_its_own_volume() {
        let mut m = Mixer::new(1);
        let mut out = [0; SAMPLES];
        m.set_volume(1, 50);
        m.set_volume(2, 0);
        m.set_volume(3, 900);
        for (seat, sample) in [(0, 1000), (1, 1000), (2, 1000), (3, 100)] { m.push(frame(seat, 0, sample)); }
        m.render(&mut out);
        m.render(&mut out);
        // 1000 tal cual, 1000 a la mitad, 1000 en silencio y 100 al tope del 200 %.
        assert_eq!(out[0], 1000 + 500 + 200);
    }
    fn heard(m: &mut Mixer) -> i16 { let mut out = [0; SAMPLES]; m.render(&mut out); out[0] }

    #[test]
    fn mixes_reordered_frames_across_wrap_and_clamps() {
        let mut m = Mixer::new(1);
        m.push(frame(0, 0, 20));
        m.push(frame(0, u32::MAX, 10));
        m.push(frame(1, 10, 32765));
        m.push(frame(1, 11, 5));
        assert_eq!(heard(&mut m), 0);
        assert_eq!(heard(&mut m), 32767);
        assert_eq!(heard(&mut m), 25);
    }

    #[test]
    fn a_late_frame_is_waited_for_and_the_buffer_grows() {
        let mut m = Mixer::new(1);
        let say = |m: &mut Mixer, seq: u32| m.push(frame(0, seq, 1000 + seq as i16));
        // Cada turno llega una trama y se reproduce la anterior.
        for seq in 0..10 {
            say(&mut m, seq);
            assert_eq!(heard(&mut m), if seq == 0 { 0 } else { 999 + seq as i16 });
        }
        // La red se retrasa un turno: el margen de una trama lo absorbe y queda agotado.
        assert_eq!(heard(&mut m), 1009);
        for seq in 10..12 { say(&mut m, seq); assert_eq!(heard(&mut m), 1000 + seq as i16); }
        assert_eq!(m.cushion_ms(), 0);
        // Otro retraso: suena la trama anterior, atenuada, mientras se espera a la que falta.
        assert_eq!(heard(&mut m), 606);
        // Llega, se reproduce sin perder nada y el búfer queda una trama más largo.
        say(&mut m, 12);
        say(&mut m, 13);
        assert_eq!(heard(&mut m), 1012);
        assert_eq!(m.cushion_ms(), 5);
        // Con ese margen, el mismo retraso ya no se oye.
        let mut out = [0; SAMPLES];
        assert_eq!((m.render(&mut out), out[0]), (0, 1013));
    }

    #[test]
    fn jitter_beyond_the_chosen_buffer_stops_causing_gaps() {
        let mut m = Mixer::new(2);
        let mut out = [0; SAMPLES];
        let (mut gaps, mut pending, mut noise) = (0, Vec::new(), 12345_u32);
        for tick in 0..4000_u32 {
            // Una de cada veinte tramas llega tres turnos tarde, uno más de lo que cubre el búfer de 10 ms.
            noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12345);
            pending.push((tick + if (noise >> 16) % 20 == 0 { 3 } else { 0 }, tick));
            pending.retain(|&(due, seq)| { if due <= tick { m.push(frame(0, seq, 100)); } due > tick });
            gaps += m.render(&mut out);
        }
        // Solo el primer retraso se nota; después el búfer ya es 5 ms más largo.
        assert_eq!((gaps, m.cushion_ms()), (1, 5));
        // Cuando la red se calma, el margen se devuelve sin que se oiga.
        for tick in 4000..8000 { m.push(frame(0, tick, 100)); gaps += m.render(&mut out); }
        assert_eq!((gaps, m.cushion_ms()), (1, 0));
    }

    #[test]
    fn a_lost_frame_fades_out_instead_of_cutting_and_talk_resumes() {
        let mut m = Mixer::new(1);
        for seq in [0, 1, 3, 4] { m.push(frame(0, seq, 1000)); }
        assert_eq!([heard(&mut m), heard(&mut m), heard(&mut m)], [0, 1000, 1000]);
        // Falta la 2: un turno de espera y, como no llega, se da por perdida. Dos repeticiones cada vez más bajas.
        assert_eq!([heard(&mut m), heard(&mut m)], [600, 350]);
        assert_eq!([heard(&mut m), heard(&mut m)], [1000, 1000]);
        // Un silencio largo se apaga del todo y no se repite sin fin.
        assert_eq!([heard(&mut m), heard(&mut m), heard(&mut m), heard(&mut m)], [600, 350, 150, 0]);
    }

    #[test]
    fn a_sender_with_a_faster_clock_is_trimmed_without_a_restart() {
        let mut m = Mixer::new(2);
        let (mut seq, mut gaps, mut last, mut jumps) = (0_u32, 0, 0_i32, 0);
        let mut out = [0; SAMPLES];
        for tick in 0..6000 {
            // Llegan 101 tramas por cada 100 que se reproducen.
            for _ in 0..if tick % 100 == 0 { 2 } else { 1 } { m.push(frame(0, seq, (seq % 30000) as i16)); seq += 1; }
            gaps += m.render(&mut out);
            if tick > 10 {
                let step = i32::from(out[0]) - last;
                assert!((1..=2).contains(&step), "salto de {step} tramas en la reproducción");
                jumps += step - 1;
            }
            last = i32::from(out[0]);
        }
        // Se recorta una trama de vez en cuando; nunca hay huecos ni se reinicia la cola.
        assert_eq!(gaps, 0);
        assert!((50..=60).contains(&jumps), "recortes: {jumps}");
    }
}
