use crate::{Frame, SEATS, SAMPLES};

pub const MAX: usize = 512;
const MAGIC: &[u8; 4] = b"VN01";
pub const DISCOVER: u8 = 1;
pub const OFFER: u8 = 2;
pub const JOIN: u8 = 3;
pub const WELCOME: u8 = 4;
pub const VOICE: u8 = 5;
pub const PING: u8 = 6;
pub const PONG: u8 = 7;
pub const LEAVE: u8 = 8;
pub const ROSTER: u8 = 9;
pub const FULL: u8 = 10;
pub const CLOSED: u8 = 11;
/// Chat: SAY (invitado → anfitrión), TEXT (anfitrión → invitado, numerado),
/// HEAD (cuántos mensajes hay) y SYNC (pedir desde un número).
pub const SAY: u8 = 12;
pub const TEXT: u8 = 13;
pub const HEAD: u8 = 14;
pub const SYNC: u8 = 15;
pub const TEXT_LIMIT: usize = 400;
const HEADER: usize = 18;

#[derive(Clone, Copy)]
pub struct Message<'a> {
    pub kind: u8,
    pub key: u64,
    pub seat: u8,
    pub sequence: u32,
    pub body: &'a [u8],
}

pub fn encode(out: &mut [u8; MAX], m: Message<'_>) -> usize {
    let len = HEADER + m.body.len();
    out[..4].copy_from_slice(MAGIC);
    out[4] = m.kind;
    out[5..13].copy_from_slice(&m.key.to_le_bytes());
    out[13] = m.seat;
    out[14..18].copy_from_slice(&m.sequence.to_le_bytes());
    out[HEADER..len].copy_from_slice(m.body);
    len
}

pub fn decode(data: &[u8]) -> Option<Message<'_>> {
    if !(HEADER..=MAX).contains(&data.len()) || &data[..4] != MAGIC { return None; }
    let body = &data[HEADER..];
    let seat = data[13];
    if seat as usize >= SEATS { return None; }
    let valid = match data[4] {
        VOICE => body.len() == SAMPLES * 2,
        OFFER | JOIN => name(body).is_some(),
        WELCOME => body.len() >= 9 && name(&body[8..]).is_some(),
        ROSTER => parse_roster(body).is_some(),
        DISCOVER | PING | PONG | LEAVE | FULL | CLOSED | SYNC => body.is_empty(),
        SAY => text(body).is_some(),
        TEXT => read_text(body).is_some(),
        HEAD => body.len() == 4,
        _ => false,
    };
    valid.then(|| Message {
        kind: data[4], key: u64::from_le_bytes(data[5..13].try_into().unwrap()),
        seat, sequence: u32::from_le_bytes(data[14..18].try_into().unwrap()), body,
    })
}

pub fn name(bytes: &[u8]) -> Option<&str> {
    let value = std::str::from_utf8(bytes).ok()?;
    (!value.trim().is_empty() && bytes.len() <= 40 && !value.chars().any(char::is_control)).then_some(value)
}

pub fn text(bytes: &[u8]) -> Option<&str> {
    let value = std::str::from_utf8(bytes).ok()?;
    (!value.trim().is_empty() && bytes.len() <= TEXT_LIMIT && !value.chars().any(char::is_control)).then_some(value)
}

/// Cuerpo de TEXT: hora (ms Unix), id del emisor, nombre con longitud y texto.
pub fn text_body(at: u64, id: u32, author: &str, text: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(13 + author.len() + text.len());
    body.extend_from_slice(&at.to_le_bytes());
    body.extend_from_slice(&id.to_le_bytes());
    body.push(author.len() as u8);
    body.extend_from_slice(author.as_bytes());
    body.extend_from_slice(text.as_bytes());
    body
}

pub fn read_text(body: &[u8]) -> Option<(u64, u32, &str, &str)> {
    let len = *body.get(12)? as usize;
    let author = name(body.get(13..13 + len)?)?;
    let at = u64::from_le_bytes(body[..8].try_into().unwrap());
    let id = u32::from_le_bytes(body[8..12].try_into().unwrap());
    Some((at, id, author, text(&body[13 + len..])?))
}

pub fn parse_roster(mut data: &[u8]) -> Option<Vec<(u8, String)>> {
    let mut names = Vec::new();
    let mut seen = [false; SEATS];
    while !data.is_empty() {
        let (&seat, rest) = data.split_first()?;
        let (&len, rest) = rest.split_first()?;
        let index = seat as usize;
        if index >= SEATS || seen[index] { return None; }
        seen[index] = true;
        names.push((seat, name(rest.get(..len as usize)?)?.to_owned()));
        data = &rest[len as usize..];
    }
    seen[0].then_some(names)
}

pub fn pcm_bytes(frame: &Frame) -> [u8; SAMPLES * 2] {
    let mut out = [0; SAMPLES * 2];
    for (dst, sample) in out.chunks_exact_mut(2).zip(frame) { dst.copy_from_slice(&sample.to_le_bytes()); }
    out
}

pub fn read_pcm(bytes: &[u8]) -> Frame {
    let mut frame = [0; SAMPLES];
    for (sample, pair) in frame.iter_mut().zip(bytes.chunks_exact(2)) {
        *sample = i16::from_le_bytes([pair[0], pair[1]]);
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_short_voice_and_unknown_version() {
        let mut out = [0; MAX];
        let n = encode(&mut out, Message { kind: VOICE, key: 1, seat: 1, sequence: 0, body: &[0] });
        assert!(decode(&out[..n]).is_none());
        out[..4].copy_from_slice(b"VN02");
        assert!(decode(&out[..n]).is_none());
        for len in 0..HEADER { assert!(decode(&out[..len]).is_none()); }
    }
    #[test]
    fn chat_text_round_trips_and_rejects_control_characters() {
        let mut out = [0; MAX];
        let body = text_body(1_700_000_000_123, 7, "Bea", "¿Jugamos? 🪺");
        let n = encode(&mut out, Message { kind: TEXT, key: 1, seat: 2, sequence: 5, body: &body });
        let m = decode(&out[..n]).unwrap();
        assert_eq!(read_text(m.body), Some((1_700_000_000_123, 7, "Bea", "¿Jugamos? 🪺")));
        let longest = "a".repeat(TEXT_LIMIT);
        let body = text_body(0, 0, &"n".repeat(40), &longest);
        let n = encode(&mut out, Message { kind: TEXT, key: 1, seat: 0, sequence: 0, body: &body });
        assert!(decode(&out[..n]).is_some());
        for bad in ["", "   ", "a\nb"] {
            let n = encode(&mut out, Message { kind: SAY, key: 1, seat: 1, sequence: 0, body: bad.as_bytes() });
            assert!(decode(&out[..n]).is_none());
        }
    }
}
