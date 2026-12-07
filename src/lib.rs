pub mod history;
pub mod mixer;
pub mod room;
pub mod update;
mod wire;

pub const RATE: usize = 48_000;
pub const SAMPLES: usize = 240;
pub const SEATS: usize = 8;
pub const PORT: u16 = 51084;
pub type Frame = [i16; SAMPLES];
