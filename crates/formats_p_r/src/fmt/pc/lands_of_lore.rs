//! Lands of Lore: The Throne of Chaos, the DOS game's own saves (`_SAVE*.DAT`): a name, then up
//! to four characters of 130 bytes. No checksum. The order of the values is the one ScummVM uses.

use super::super::bytes::{i32_at, le16};
use super::super::fields::{open_to, unique, Builder, Checksum, Kind, OPEN};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Lands of Lore save";
const LEN: usize = 82_542;
const PEOPLE: usize = 0x41;
const PERSON: usize = 130;
const SKILLS: [[&str; 2]; 3] = [["Fighter level", "Fighter experience"], ["Rogue level", "Rogue experience"], ["Mage level", "Mage experience"]];
const HEALTH: usize = 0x39;
const LEVELS: usize = 0x66;
const EXPERIENCE: usize = 0x6C;

fn people(d: &[u8]) -> Option<Vec<(usize, String)>> {
    let mut out = vec![];
    if d.len() != LEN || d[0] < 0x20 {
        return None;
    }
    for i in 0..4 {
        let at = PEOPLE + i * PERSON;
        if d[at] & 1 == 0 {
            continue;
        }
        let r = &d[at..at + PERSON];
        let fine = r[LEVELS..LEVELS + 3].iter().all(|n| (1..=30).contains(n)) && (0..3).all(|s| i32_at(r, EXPERIENCE + 4 * s).is_some_and(|n| n >= 0)) && le16(r, HEALTH + 2) <= 9_999;
        out.push((at, dos_text(&r[2..13]).filter(|_| fine)?));
    }
    (!out.is_empty()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    people(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    b.info(&["Game", tx("Save name")], dos_text(&d[..PEOPLE.min(d.len())]).unwrap_or_default());
    let mut seen = vec![];
    for (at, own) in people(d).ok_or(ODD)? {
        let who = unique(&mut seen, &own);
        for (i, (name, least)) in [(tx("Hit points"), 1), (tx("Max hit points"), 1), ("Magic", 0), ("Max magic", 0)].into_iter().enumerate() {
            b.ranged(&["Characters", &who, name], at + HEALTH + 2 * i, Kind::I16, least, open_to(9_999));
        }
        for (i, [level, experience]) in SKILLS.into_iter().enumerate() {
            b.ranged(&["Skills", &who, level], at + LEVELS + i, Kind::U8, 1, 10);
            b.ranged(&["Skills", &who, experience], at + EXPERIENCE + 4 * i, Kind::I32, 0, OPEN);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[..4].copy_from_slice(b"Keep");
        for (i, name) in [(0, "Alda"), (2, "Bran")] {
            let r = &mut d[PEOPLE + i * PERSON..][..PERSON];
            r[0] = 1;
            r[2..6].copy_from_slice(name.as_bytes());
            (r[HEALTH], r[HEALTH + 2], r[HEALTH + 6]) = (20, 25, 10);
            r[LEVELS..LEVELS + 3].copy_from_slice(&[3, 1, 2]);
            r[EXPERIENCE + 1] = 4;
        }
        d
    }

    #[test]
    fn characters_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Skills"]["Bran"]["Fighter experience"], 1024);
        doc.set("/Characters/Bran/Max magic", 40.into()).unwrap();
        doc.set("/Skills/Alda/Mage level", 5.into()).unwrap();
        d[PEOPLE + 2 * PERSON + HEALTH + 6] = 40;
        d[PEOPLE + LEVELS + 2] = 5;
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
