//! Heroes of Jin Yong with the Jinshu Hongyan Lu mod, version 2.20 (`R1.grp` to `R3.grp`): the bag, then everyone in the
//! world, then the items with their names. Every two bytes are kept turned by seven bits and
//! crossed with 0x718D; names are Big5.

use super::bytes::u16_at;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Heroes of Jin Yong: Jinshu Hongyan Lu save";
const MARK: (usize, &[u8]) = (0x22, b"tprNOGNINNURSAVE");
/// Who travels together, as places in the list of people.
const PARTY: usize = 0x18;
const BAG: std::ops::Range<usize> = 0x3C..0xF5C;
const PERSON: usize = 322;
const ITEMS: usize = 0x92DDA;
const ITEM: usize = 190;
const SILVER: u16 = 174;

fn turned(d: &[u8], f: fn(u16) -> u16) -> Vec<u8> {
    let mut out = d.to_vec();
    for pair in out.chunks_exact_mut(2) {
        pair.copy_from_slice(&f(u16::from_le_bytes([pair[0], pair[1]])).to_le_bytes());
    }
    out
}

fn clear(d: &[u8]) -> Vec<u8> {
    turned(d, |v| (v ^ 0x718D).rotate_right(7))
}

fn coded(_: &[u8], d: &[u8]) -> Vec<u8> {
    turned(d, |v| v.rotate_left(7) ^ 0x718D)
}

fn name(d: &[u8], at: usize, n: usize) -> Option<String> {
    let text = d.get(at..at + n)?;
    let (text, _, broken) = encoding_rs::BIG5.decode(text.split(|&b| b == 0).next()?);
    (!broken && !text.is_empty()).then(|| text.into_owned())
}

fn number(d: &[u8], at: usize) -> Option<usize> {
    u16_at(d, at).map(usize::from).filter(|&n| n < 0x8000)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() % 2 == 0 && d.len() > ITEMS + ITEM * (SILVER as usize + 1) && clear(&d[..0x40])[MARK.0..].starts_with(MARK.1)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Heroes of Jin Yong save.".into());
    }
    let raw = clear(d);
    let mut b = Builder::new(&raw);
    let mut names = vec![];
    for person in (0..5).filter_map(|i| number(&raw, PARTY + 2 * i)) {
        let at = BAG.end + person * PERSON;
        if at + PERSON > ITEMS {
            continue;
        }
        let Some(name) = name(&raw, at + 8, 10) else { continue };
        let name = unique(&mut names, &name);
        for (label, field, least, most) in [
            ("Level", 15, 1, Some(99)),
            ("Experience", 16, 0, Some(60_000)),
            ("HP", 17, 1, None),
            ("Max HP", 18, 1, None),
            (tx("Inner force"), 41, 0, None),
            (tx("Max inner force"), 42, 0, None),
            ("Stamina", 21, 0, Some(100)),
            ("Attack", 43, 0, None),
            ("Speed", 44, 0, None),
            ("Defense", 45, 0, None),
            (tx("Medicine"), 46, 0, None),
            (tx("Poison"), 47, 0, None),
            (tx("Curing poison"), 48, 0, None),
            (tx("Fists"), 50, 0, None),
            (tx("Swords"), 51, 0, None),
            (tx("Blades"), 52, 0, None),
            (tx("Rare weapons"), 53, 0, None),
            (tx("Hidden weapons"), 54, 0, None),
        ] {
            b.limited(&["Party", &name, label], at + 2 * field, Kind::U16, least, most);
        }
    }
    let mut names = vec![];
    for at in BAG.step_by(4) {
        let Some(item) = number(&raw, at) else { continue };
        let Some(name) = name(&raw, ITEMS + item * ITEM + 2, 20) else { continue };
        if item == SILVER as usize {
            b.ranged(&["Bag", tx("Silver")], at + 2, Kind::U16, 1, 30_000);
        } else {
            b.shown(&["Items", &unique(&mut names, &name)], at + 2, Kind::U16);
        }
    }
    b.inside(d, coded);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put16;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; ITEMS + 400 * ITEM];
        d[MARK.0..MARK.0 + MARK.1.len()].copy_from_slice(MARK.1);
        d[PARTY..PARTY + 10].fill(0xFF);
        d[BAG].fill(0xFF);
        for (i, person) in [0u16, 2].into_iter().enumerate() {
            put16(&mut d, PARTY + 2 * i, person);
            let at = BAG.end + person as usize * PERSON;
            d[at + 8..at + 12].copy_from_slice(if i == 0 { b"\xA4\x70\xAA\xEA" } else { b"\xB5\x7B\xC6\x46" });
            for (field, v) in [(15, 7), (16, 800), (17, 300), (18, 350), (21, 100), (41, 60), (42, 90), (43, 45)] {
                put16(&mut d, at + 2 * field, v);
            }
        }
        for (i, (item, count)) in [(SILVER, 250), (100, 20)].into_iter().enumerate() {
            put16(&mut d, BAG.start + 4 * i, item);
            put16(&mut d, BAG.start + 4 * i + 2, count);
            let at = ITEMS + item as usize * ITEM + 2;
            d[at..at + 4].copy_from_slice(if i == 0 { b"\xBB\xC8\xA8\xE2" } else { b"\xAA\xF7\xB3\xD0" });
        }
        coded(&[], &d)
    }

    #[test]
    fn party_and_bag_change() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        assert_eq!(doc.view["Bag"]["Silver"], 250);
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 1);
        let who = doc.view["Party"].as_object().unwrap().keys().last().unwrap().clone();
        doc.set("/Bag/Silver", json!(30000)).unwrap();
        doc.set(&format!("/Party/{who}/Level"), json!(99)).unwrap();
        assert!(!doc.editable.contains_key(&format!("/Party/{who}/Attack")));
        let out = doc.to_bytes().unwrap();
        assert!(out.iter().zip(&raw).filter(|(a, b)| a != b).count() <= 4);
        assert_eq!(crate::fmt::parse_binary(&out).unwrap().view, doc.view);
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample();
        assert!(!looks(&clear(&d)));
        assert!(!looks(&d[..0x1000]));
        assert!(!looks(&vec![0; d.len()]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("R1.grp", &sample(), 30);
    }
}
