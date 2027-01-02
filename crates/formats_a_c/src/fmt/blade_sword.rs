//! Blade & Sword and Blade & Sword 2 saves (`<name>.000`): the number 5, the hero's name, the
//! list of the figure's parts, then experience, level, money, life and mana. No checksum. The
//! two games share the layout; the parts of the second are named with a third number.

use super::bytes::{le32_or_0, size_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND_1: &str = "Blade & Sword save";
pub const KIND_2: &str = "Blade & Sword 2 save";

struct Hero {
    kind: &'static str,
    at: usize,
}

fn hero(d: &[u8]) -> Option<Hero> {
    if d.len() > 0x10_0000 || d.get(..4)? != [5, 0, 0, 0] {
        return None;
    }
    let mut at = 4 + d.get(4..40)?.iter().position(|&b| b == 0).filter(|&n| n > 0)? + 1;
    if size_at(d, at)? != 8 || d.get(at + 4..at + 12)? != b"Default\0" {
        return None;
    }
    at += 12;
    let n = size_at(d, at).filter(|n| (8..0x400).contains(n))?;
    let (end, parts) = d.get(at + 4..at + 4 + n)?.split_last()?;
    if *end != 0 || !parts.iter().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let numbers = parts.split(|&b| b == b'*').find(|p| p.len() > 4)?.iter().filter(|&&b| b == b'_').count();
    let at = at + 4 + n;
    let fits = d.len() >= at + 0x18 && (1..=255).contains(&le32_or_0(d, at + 8)) && le32_or_0(d, at) <= le32_or_0(d, at + 4);
    fits.then_some(Hero { kind: if numbers >= 3 { KIND_2 } else { KIND_1 }, at })
}

pub fn looks(d: &[u8]) -> bool {
    hero(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Hero { kind, at } = hero(d).ok_or(problem!(OtherFile, "Not a Blade & Sword save"))?;
    let mut b = Builder::new(d);
    let name = d[4..].split(|&b| b == 0).next().unwrap_or_default();
    b.info(&["Hero", "Name"], encoding_rs::GBK.decode(name).0.to_string());
    b.info(&["Hero", "Level"], le32_or_0(d, at + 8));
    let next = i64::from(le32_or_0(d, at + 4));
    b.ranged(&["Hero", "Experience"], at, Kind::U32, 0, next);
    b.info(&["Hero", tx("Next level")], next);
    b.ranged(&["Hero", "Money"], at + 0xC, Kind::U32, 0, OPEN);
    b.ranged(&["Hero", "Life"], at + 0x10, Kind::U32, 1, OPEN);
    b.open(&["Hero", "Mana"], at + 0x14, Kind::U32);
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(parts: &[u8]) -> Vec<u8> {
        let mut d = vec![5, 0, 0, 0, 0xBD, 0xA3, 0xBF, 0xCD, 0];
        for text in [&b"Default\0"[..], parts] {
            d.extend((text.len() as u32).to_le_bytes());
            d.extend(text);
        }
        for v in [150u32, 600, 2, 5000, 800, 36] {
            d.extend(v.to_le_bytes());
        }
        d.resize(4000, 0);
        d
    }

    #[test]
    fn both_games_open_and_change() {
        for (parts, kind) in [(&b"001*CA_004_001*HD_004_001\0"[..], KIND_1), (b"CA_001_001_031*HD_001_001_031\0", KIND_2)] {
            let raw = sample(parts);
            let mut doc = reader::fmt::parse_binary(&raw).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.view["Hero"], json!({"Name": "剑客", "Level": 2, "Experience": 150, "Next level": 600, "Money": 5000, "Life": 800, "Mana": 36}));
            assert_eq!(doc.to_bytes().unwrap(), raw);
            doc.set("/Hero/Money", json!(1_000_000)).unwrap();
            assert_eq!(reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap().view["Hero"]["Money"], json!(1_000_000));
        }
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&sample(b"CA_001\0")[..40]));
        assert!(!looks(&[0; 400]));
        assert!(!looks(b"\x05\0\0\0"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("hero.000", &sample(b"CA_001_001_031*HD_001_001_031\0"), 20);
    }
}
