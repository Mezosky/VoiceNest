//! Historial de chat en disco: una línea por mensaje, `hora<TAB>asiento<TAB>nombre<TAB>texto`.
//! Los nombres y los textos nunca contienen caracteres de control, así que el tabulador separa sin escapes.
use crate::room::{ChatLine, HISTORY};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Archivo de una sala dentro de `dir`. Dos salas con el mismo nombre comparten historial.
pub fn file(dir: &Path, room: &str) -> PathBuf {
    let safe: String = room.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    dir.join(format!("{safe}.txt"))
}

/// Últimos mensajes guardados; un archivo ausente o una línea dañada no son un error.
pub fn load(path: &Path) -> Vec<ChatLine> {
    let Ok(data) = fs::read_to_string(path) else { return Vec::new() };
    let mut lines: Vec<ChatLine> = data.lines().filter_map(|row| {
        let mut parts = row.splitn(4, '\t');
        Some(ChatLine {
            at: parts.next()?.parse().ok()?, seat: parts.next()?.parse().ok()?,
            name: parts.next()?.to_owned(), text: parts.next()?.to_owned(),
        })
    }).collect();
    lines.drain(..lines.len().saturating_sub(HISTORY));
    lines
}

pub fn append(path: &Path, line: &ChatLine) -> io::Result<()> {
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
    let mut out = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(out, "{}\t{}\t{}\t{}", line.at, line.seat, line.name, line.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_the_latest_lines_and_skips_damaged_rows() {
        let dir = std::env::temp_dir().join(format!("voicenest-historial-{}", rand::random::<u64>()));
        let path = file(&dir, " Sala del Salón ");
        assert!(path.ends_with("sala_del_salón.txt"));
        assert!(load(&path).is_empty());
        for at in 0..HISTORY as u64 + 5 {
            append(&path, &ChatLine { at, seat: 1, name: "Bea".into(), text: format!("hola {at}") }).unwrap();
        }
        fs::write(&path, format!("{}basura\n", fs::read_to_string(&path).unwrap())).unwrap();
        let lines = load(&path);
        assert_eq!(lines.len(), HISTORY);
        assert_eq!(lines[0].at, 5);
        assert_eq!(lines.last().unwrap().text, format!("hola {}", HISTORY + 4));
        fs::remove_dir_all(dir).unwrap();
    }
}
