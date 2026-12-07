use crate::{Frame, SAMPLES, SEATS};

const WINDOW: usize = 16;

#[derive(Clone, Copy)]
pub struct Voice {
    pub seat: u8,
    pub sequence: u32,
    pub pcm: Frame,
}

struct Track {
    slots: [Option<(u32, Frame)>; WINDOW],
    next: Option<u32>,
    prefill: usize,
    misses: usize,
}

impl Track {
    fn new() -> Self {
        Self { slots: [None; WINDOW], next: None, prefill: 0, misses: 0 }
    }

    fn restart(&mut self, seq: u32, delay: usize) {
        self.slots.fill(None);
        self.next = Some(seq);
        self.prefill = delay;
        self.misses = 0;
    }

    fn push(&mut self, v: Voice, delay: usize) {
        if let Some(next) = self.next {
            let offset = v.sequence.wrapping_sub(next) as i32;
            if offset < 0 {
                // Accept an earlier frame only while initially priming the track.
                if self.prefill == 0 || offset < -(delay as i32) { return; }
                self.next = Some(v.sequence);
            } else if offset as usize >= WINDOW {
                self.restart(v.sequence, delay);
            }
        } else {
            self.restart(v.sequence, delay);
        }
        self.slots[v.sequence as usize % WINDOW] = Some((v.sequence, v.pcm));
    }

    fn take(&mut self) -> (Option<Frame>, bool) {
        let Some(next) = self.next else { return (None, false) };
        if self.prefill != 0 { self.prefill -= 1; return (None, false); }
        self.next = Some(next.wrapping_add(1));
        if let Some((seq, frame)) = self.slots[next as usize % WINDOW].take() {
            if seq == next { self.misses = 0; return (Some(frame), false); }
        }
        self.misses += 1;
        // A stopped stream is primed anew when the talker returns.
        if self.misses >= WINDOW { self.next = None; }
        (None, true)
    }
}

pub struct Mixer {
    tracks: Vec<Track>,
    delay: usize,
}

impl Mixer {
    pub fn new(delay: usize) -> Self {
        Self { tracks: (0..SEATS).map(|_| Track::new()).collect(), delay: delay.clamp(1, WINDOW / 2) }
    }
    pub fn push(&mut self, voice: Voice) {
        if let Some(track) = self.tracks.get_mut(voice.seat as usize) { track.push(voice, self.delay); }
    }
    pub fn render(&mut self, out: &mut Frame) -> u64 {
        let mut sum = [0_i32; SAMPLES];
        let mut missing = 0;
        for track in &mut self.tracks {
            let (frame, gap) = track.take();
            missing += u64::from(gap);
            if let Some(frame) = frame {
                for (s, v) in sum.iter_mut().zip(frame) { *s += i32::from(v); }
            }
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
    fn mixes_reordered_frames_across_wrap_and_recovers_after_loss() {
        let mut m = Mixer::new(1);
        let mut out = [0; SAMPLES];
        m.push(frame(0, 0, 20));
        m.push(frame(0, u32::MAX, 10));
        m.push(frame(1, 10, 32765));
        m.render(&mut out); assert_eq!(out[0], 0);
        m.render(&mut out); assert_eq!(out[0], 32767);
        m.render(&mut out); assert_eq!(out[0], 20);
        m.push(frame(0, 2, 33));
        m.render(&mut out); assert_eq!(out[0], 0);
        m.render(&mut out); assert_eq!(out[0], 33);
    }
}
