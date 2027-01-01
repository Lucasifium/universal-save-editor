//! GuJian (Ancient Sword of Qitan) saves: the place of an index at the end of the file, then values
//! behind four-letter tags, among them the bag (every item the game has, with how many are held)
//! and the heroes. No checksum.

use super::bytes::{size_at, u32_at};
use super::fields::{open_to, unique, Builder, Checksum, Kind};
use super::find_bytes;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "GuJian save";
const FIRST: &[u8] = b"44RP";
const END: &[u8] = b"$EOF";
const BAG: &[u8] = b"KitBag";
/// The money, the first value behind the bag.
const MONEY: &[u8] = b"60RP";
/// The same money for the list of saves.
const MONEY_SHOWN: &[u8] = b"I0CS";
const HEROES: &[u8] = b"10RP";
const HERO: &[u8] = b"35OR";
const HERO_END: &[u8] = b"12OR";

fn find(d: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    Some(from + find_bytes(d.get(from..)?, what)?)
}

/// The value behind a tag, looked for from `from` up to `to`.
fn tagged(d: &[u8], from: usize, to: usize, tag: &[u8]) -> Option<usize> {
    find(d.get(..to)?, from, tag).map(|at| at + tag.len())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x1000 && d[4..].starts_with(FIRST) && d.ends_with(END) && size_at(d, 0).is_some_and(|at| at > 0x100 && at < d.len()) && find_bytes(d, BAG).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a GuJian save").into());
    }
    let mut b = Builder::new(d);
    let bag = find(d, 0, BAG).ok_or(problem!(Missing, "This save has no bag"))?;
    let money = tagged(d, bag, d.len(), MONEY).ok_or(problem!(Missing, "This save has no money"))?;
    b.ranged(&["Party", "Money"], money, Kind::U32, 0, 9_999_999);
    if let Some(shown) = tagged(d, 0, bag, MONEY_SHOWN).filter(|&at| u32_at(d, at) == u32_at(d, money)) {
        b.mirror(&["Party", "Money"], shown);
    }
    heroes(&mut b, d, money);
    let names: HashMap<&str, &str> = crate::packed_text!("fmt/data/gujian_items.tsv").lines().filter_map(|l| l.split_once('\t')).collect();
    let end = money - MONEY.len();
    const COUNT: &[u8] = b"_Item20BK";
    for at in memchr::memmem::find_iter(&d[bag..end], COUNT).map(|p| bag + p) {
        // Four digits behind the length of the whole name.
        if size_at(d, at - 8) != Some(9) {
            continue;
        }
        if let Some(name) = std::str::from_utf8(&d[at - 4..at]).ok().and_then(|id| names.get(id)) {
            b.ranged(&["Items", name], at + COUNT.len(), Kind::U32, 0, 99);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

fn heroes(b: &mut Builder, d: &[u8], money: usize) {
    let Some(list) = tagged(d, money, d.len(), HEROES) else { return };
    let mut seen = Vec::new();
    for tag in memchr::memmem::find_iter(&d[list..], HERO).map(|p| list + p).take(64) {
        // The name lies before the tag, behind its length.
        let Some(n) = (3..=12).find(|&n| tag >= n + 4 && size_at(d, tag - n - 4) == Some(n) && d[tag - n..tag].iter().all(u8::is_ascii_alphabetic)) else { continue };
        let Some(end) = find(d, tag, HERO_END) else { continue };
        let name = unique(&mut seen, &String::from_utf8_lossy(&d[tag - n..tag]));
        for (label, key, lo, hi) in [
            ("Level", &b"02OR"[..], 1, 99),
            ("Experience", b"36OR", 0, open_to(99_999_999)),
            ("HP", b"10OR", 0, open_to(99_999_999)),
            (tx("Max HP"), b"122A", 1, open_to(99_999_999)),
            ("MP", b"20OR", 0, open_to(99_999_999)),
            (tx("Max MP"), b"222A", 1, open_to(99_999_999)),
        ] {
            if let Some(at) = tagged(d, tag, end, key).filter(|&at| u32_at(d, at).is_some_and(|v| (lo..=99_999_999).contains(&i64::from(v)))) {
                b.ranged(&["Heroes", &name, label], at, Kind::U32, lo, hi);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::bytes::put32;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, tag: &[u8], v: u32) {
        d.extend(tag);
        d.extend(v.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 4];
        put(&mut d, FIRST, 1);
        put(&mut d, MONEY_SHOWN, 3245);
        put(&mut d, b"30RP", 6);
        d.extend(BAG);
        for (id, n) in [("1406", 1), ("1702", 3), ("9999", 5), ("21702", 7)] {
            d.extend((id.len() as u32 + 5).to_le_bytes());
            d.extend(id.as_bytes());
            put(&mut d, b"_Item20BK", n);
            put(&mut d, b"000A", 1406);
            d.extend(b"~$#@");
        }
        put(&mut d, MONEY, 3245);
        put(&mut d, HEROES, 2);
        for name in ["Tusu", "Yunxi"] {
            d.extend((name.len() as u32).to_le_bytes());
            d.extend(name.as_bytes());
            for (tag, v) in [(HERO, 25), (b"122A", 3935), (b"10OR", 3000), (b"222A", 631), (b"20OR", 600), (b"02OR", 98), (b"36OR", 52), (HERO_END, 2)] {
                put(&mut d, tag, v);
            }
        }
        d.resize(0x1200, b' ');
        let end = d.len() as u32;
        put32(&mut d, 0, end);
        d.extend(b"index$EOF");
        d
    }

    #[test]
    fn money_heroes_and_items_open() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Party"]["Money"], json!(3245));
        assert_eq!(doc.view["Heroes"]["Yunxi"], json!({"Level": 98, "Experience": 52, "HP": 3000, "Max HP": 3935, "MP": 600, "Max MP": 631}));
        assert_eq!(doc.view["Items"], json!({"木梅针": 1, "水引": 3}));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Party/Money", json!(9_999_999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&raw).filter(|(a, b)| a != b).count(), 6);
        assert!(doc.set("/Items/水引", json!(100)).is_err());
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        d.push(0);
        assert!(!looks(&d));
        assert!(!looks(&vec![0; 0x2000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("00.SAV", &sample(), 20);
    }
}
