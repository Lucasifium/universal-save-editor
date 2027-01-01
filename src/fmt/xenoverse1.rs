//! Dragon Ball Xenoverse (the first game, `dbxv.sav`): a `#SAV` file of 210,816 bytes. The
//! eight custom-character slots are 880 bytes each from offset 199,404.
//!
//! The layout follows the Xenoverse 2 tools' reader of this file (LazyBone152, MIT).

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dragon Ball Xenoverse save";
const SIZE: usize = 210_816;
const CAC: usize = 199_404;
const CAC_SIZE: usize = 880;

/// The bond with each master and whether there is one yet, 4 bytes each. The PlayStation 3 cheat codes in
/// apollo-patches have them 0x18 bytes later, as the characters are.
const BONDS: usize = 0x32684;
const MASTERS: [&str; 12] = ["Goku", "Piccolo", "Krillin", "Vegeta", "Gohan and Videl", "Ginyu", "Frieza", "Android 18", "Cell", "Mr. Satan", "Gotenks", "Beerus"];

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"#SAV")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Dragon Ball Xenoverse save").into());
    }
    let mut b = Builder::new(d);
    for i in 0..8 {
        let at = CAC + i * CAC_SIZE;
        let raw = &d[at + 36..at + 100];
        let end = raw.iter().position(|c| *c == 0).unwrap_or(raw.len());
        let name = String::from_utf8_lossy(&raw[..end]).into_owned();
        if name.is_empty() {
            continue;
        }
        let slot = format!("Slot {} - {}", i + 1, name);
        b.ranged(&["Characters", &slot, "Level"], at + 140, Kind::I32, 1, OPEN);
        b.ranged(&["Characters", &slot, "Experience"], at + 144, Kind::I32, 0, OPEN);
        b.ranged(&["Characters", &slot, "Attribute points"], at + 148, Kind::I32, 0, OPEN);
        for (k, s) in ["Health", "Ki", "Basic attack", "Strike supers", "Ki blast supers", "Stamina"].iter().enumerate() {
            b.ranged(&["Characters", &slot, s], at + 152 + 4 * k, Kind::I32, 0, 100);
        }
    }
    for (name, at) in MASTERS.iter().zip((BONDS..).step_by(8)) {
        if d[at + 4..at + 8] == [1, 0, 0, 0] {
            b.ranged(&["Masters", name, "Bond"], at, Kind::I32, 0, OPEN);
        }
    }
    if b.is_empty() {
        return Err(problem!(Missing, "no custom character").into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tr("Each custom character's level, experience, attribute points and the six attributes (up to 100). The save has no checksum we know of.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_a_character() {
        let mut d = vec![0u8; SIZE];
        d[..4].copy_from_slice(b"#SAV");
        d[CAC + 36..CAC + 40].copy_from_slice(b"Goku");
        d[CAC + 140..CAC + 144].copy_from_slice(&50i32.to_le_bytes());
        d[BONDS + 8..BONDS + 16].copy_from_slice(&[44, 1, 0, 0, 1, 0, 0, 0]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Masters"], serde_json::json!({"Piccolo": {"Bond": 300}}));
        t.set("/Characters/Slot 1 - Goku/Level", serde_json::json!(99)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(i32::from_le_bytes(out[CAC + 140..CAC + 144].try_into().unwrap()), 99);
    }
}
