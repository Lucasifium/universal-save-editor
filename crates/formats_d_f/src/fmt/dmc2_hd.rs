//! Devil May Cry 2 as part of the HD Collection (`dmc2.sav`): 0x108 bytes of settings, then
//! twenty saved games of 0x200 bytes that start with the date. No checksum.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Devil May Cry 2 save";
const FIRST: usize = 0x108;
const SLOT: usize = 0x200;
const SLOTS: usize = 20;
const SIZE: usize = FIRST + SLOTS * SLOT;

/// Year, month, day, hour, minute and second.
fn dated(s: &[u8]) -> bool {
    (2012..2100).contains(&u16::from_le_bytes([s[0], s[1]])) && (1..=12).contains(&s[2]) && (1..=31).contains(&s[3]) && s[4] < 24 && s[5] < 60 && s[6] < 60 && s[7] == 0
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() != SIZE || d[..8] != [0; 8] || !dated(&d[8..]) {
        return false;
    }
    let slots: Vec<_> = d[FIRST..].chunks_exact(SLOT).filter(|s| s.iter().any(|&b| b != 0)).collect();
    !slots.is_empty() && slots.iter().all(|s| dated(s) && u32_at(s, 20).is_some_and(|orbs| orbs <= 999_999))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Devil May Cry 2 save").into());
    }
    let mut b = Builder::new(d);
    for (i, s) in d[FIRST..].chunks_exact(SLOT).enumerate() {
        if dated(s) {
            let name = format!("Save {}", i + 1);
            b.ranged(&["Saves", &name, tx("Red orbs")], FIRST + i * SLOT + 20, Kind::U32, 0, 999_999);
            let minutes = u32_at(s, 16).unwrap_or(0) / 3600;
            b.info(&["Saves", &name, tx("Play time")], format!("{}:{:02}", minutes / 60, minutes % 60));
            b.info(&["Saves", &name, tx("Saved on")], format!("{}-{:02}-{:02}", u16::from_le_bytes([s[0], s[1]]), s[2], s[3]));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[8..15].copy_from_slice(&[226, 7, 3, 19, 1, 52, 40]);
        for i in [0, 10] {
            let at = FIRST + i * SLOT;
            d[at..at + 7].copy_from_slice(&[226, 7, 3, 18, 4, 4, 40]);
            d[at + 16..at + 20].copy_from_slice(&1_684_346u32.to_le_bytes());
            d[at + 20..at + 24].copy_from_slice(&818_957u32.to_le_bytes());
        }
        d
    }

    #[test]
    fn both_saved_games_open() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Saves"]["Save 1"], json!({"Red orbs": 818_957, "Play time": "7:47", "Saved on": "2018-03-18"}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Saves/Save 11/Red orbs", json!(999_999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32_at(&out, FIRST + 10 * SLOT + 20), Some(999_999));
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&vec![0; SIZE]));
        assert!(!looks(&vec![0xFF; SIZE]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("dmc2.sav", &sample(), 20);
    }
}
