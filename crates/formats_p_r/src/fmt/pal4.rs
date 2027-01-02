//! Sword and Fairy 4 saves (`<n>.dat`): a header with the saved place, then the engine's objects,
//! each a list of values with a type, a name and the value. The four heroes follow one another in
//! a fixed order. No checksum.

use super::bytes::{le32_or_0, size_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::find_bytes;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Sword and Fairy 4 save";
const HERO: &[u8] = b"\x11\0\0\0PR_SERIALIZE_FLAG";
const HEROES: [&str; 4] = ["Yun Tianhe", "Han Lingsha", "Liu Mengli", "Murong Ziying"];
/// The list of values that change in play, after the hero's own.
const PLAYER: &[u8] = b"\x06\0\0\0Player";

/// Where the whole number called `name` is, looked for from `from`.
fn number(d: &[u8], from: usize, name: &str) -> Option<usize> {
    let mut needle = vec![1, 0, 0, 0];
    needle.extend((name.len() as u32).to_le_bytes());
    needle.extend(name.as_bytes());
    Some(from + find_bytes(d.get(from..)?, &needle)? + needle.len())
}

/// Where each hero's object starts.
fn heroes(d: &[u8]) -> Vec<usize> {
    memchr::memmem::find_iter(d, HERO).collect()
}

pub fn looks(d: &[u8]) -> bool {
    (0x1000..0x40_0000).contains(&d.len()) && size_at(d, 0).is_some_and(|n| n < 0x100) && find_bytes(d, b"GA_SERIALIZE_FLAG").is_some() && heroes(d).len() == HEROES.len()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Sword and Fairy 4 save").into());
    }
    let mut b = Builder::new(d);
    if let Some(at) = find_bytes(d, b"\x05\0\0\0money").map(|at| at + 9) {
        b.ranged(&["Party", "Money"], at, Kind::I32, 0, OPEN);
    }
    let starts = heroes(d);
    for (i, name) in HEROES.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(d.len());
        let part = &d[..end];
        for (label, key, lo, hi) in [
            ("Level", "CA_LEVEL", 1, Some(99)),
            ("Experience", "CA_EXPERIENCE", 0, None),
            (tx("Max HP"), "CA_MAX_HP", 1, None),
            (tx("Max MP"), "CA_MAX_MP", 0, None),
            ("Attack", "CA_PHYSICAL", 0, None),
            ("Defense", "CA_TOUGHNESS", 0, None),
            ("Speed", "CA_SPEED", 0, None),
            (tx("Spirit"), "CA_WILL", 0, None),
            ("Luck", "CA_LUCKY", 0, None),
        ] {
            if let Some(at) = number(part, starts[i], key) {
                b.limited(&["Heroes", name, label], at, Kind::I32, lo, hi);
            }
        }
        let Some(now) = find_bytes(&part[starts[i]..], PLAYER).map(|p| starts[i] + p) else { continue };
        for (label, key, lo, hi) in [("HP", "CA_HP", 0, None), ("MP", "CA_MP", 0, None), (tx("Rage"), "CA_RAGE", 0, Some(100))] {
            if let Some(at) = number(part, now, key).filter(|&at| hi.is_none_or(|hi| i64::from(le32_or_0(d, at)) <= hi)) {
                b.limited(&["Heroes", name, label], at, Kind::I32, lo, hi);
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "No heroes in this save").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as u32).to_le_bytes());
        d.extend(s.as_bytes());
    }

    fn node(d: &mut Vec<u8>, name: &str, v: i32) {
        d.extend(1u32.to_le_bytes());
        text(d, name);
        d.extend(v.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        text(&mut d, "Harbour");
        text(&mut d, "GA_SERIALIZE_FLAG");
        text(&mut d, "money");
        d.extend(6782i32.to_le_bytes());
        for i in 0..4 {
            text(&mut d, "PR_SERIALIZE_FLAG");
            d.extend(1u32.to_le_bytes());
            text(&mut d, "BASIC");
            for (k, v) in [("CA_LEVEL", 51 + i), ("CA_EXPERIENCE", 617_301), ("CA_HP", 0), ("CA_MAX_HP", 5010), ("CA_MAX_MP", 244), ("CA_PHYSICAL", 602), ("CA_TOUGHNESS", 446), ("CA_SPEED", 450), ("CA_WILL", 396), ("CA_LUCKY", 526)] {
                node(&mut d, k, v);
            }
            text(&mut d, "Player");
            for (k, v) in [("CA_HP", 4000), ("CA_MP", 200), ("CA_RAGE", 100)] {
                node(&mut d, k, v);
            }
        }
        d.resize(0x2000, 0);
        d
    }

    #[test]
    fn heroes_open_and_change() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Party"]["Money"], json!(6782));
        assert_eq!(doc.view["Heroes"]["Liu Mengli"], json!({"Level": 53, "Experience": 617_301, "Max HP": 5010, "Max MP": 244, "Attack": 602, "Defense": 446, "Speed": 450, "Spirit": 396, "Luck": 526, "HP": 4000, "MP": 200, "Rage": 100}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Heroes/Murong Ziying/HP", json!(5010)).unwrap();
        let again = reader::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Heroes"]["Murong Ziying"]["HP"], &again.view["Heroes"]["Yun Tianhe"]["HP"]), (&json!(5010), &json!(4000)));
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&vec![0; 0x2000]));
        assert!(!looks(&sample()[..0x300]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("01.dat", &sample(), 20);
    }
}
