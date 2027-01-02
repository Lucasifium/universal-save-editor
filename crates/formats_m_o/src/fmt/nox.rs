//! Nox characters (`Player.plr` in each folder of `Save`): sections with a number and a length,
//! each starting on a multiple of eight bytes. The game packs the file with Blowfish; plain copies
//! are read too. Sections and the key as described by the OpenNox project.

use super::bytes::u32_at;
use blowfish::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use blowfish::Blowfish;

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Nox save";
const KEY: [u8; 56] = [
    0xCA, 0x9F, 0xC6, 0x52, 0x7A, 0x07, 0xF7, 0xD1, 0xF9, 0x77, 0xD3, 0x87, 0xF7, 0x69, 0x87, 0x7C, 0x64, 0x12, 0x66, 0xC0, 0xE2, 0xD1, 0xC5, 0x6B, 0x9F, 0x9E, 0x1A, 0x10,
    0xE0, 0x79, 0x65, 0xDB, 0xC5, 0x6B, 0x10, 0x00, 0xF9, 0xBC, 0xBC, 0xC0, 0x4C, 0xC7, 0xC7, 0x2F, 0x14, 0xEE, 0x7A, 0xEF, 0x8E, 0x41, 0x20, 0xD5, 0x82, 0x32, 0x17, 0x96,
];
/// Sections by number.
const ATTRIBUTES: u32 = 2;
const STATUS: u32 = 3;
const INVENTORY: u32 = 4;
const SPELLBOOK: u32 = 5;
const LAST_SECTION: u32 = 12;

const GOLD_MOST: i64 = OPEN;
const POINTS_MOST: i64 = OPEN;
const SPELL_MOST: i64 = 5;
/// The first bytes after an item's name: the version of its record, then 64.
const VERSIONS: std::ops::RangeInclusive<u8> = 0x3C..=0x40;
/// From the end of an item's name to what makes it better.
const HEAD: usize = 21;

fn short(d: &[u8], at: usize) -> i64 {
    u16::from_le_bytes([d[at], d[at + 1]]).into()
}

/// Every section's number and place, to the end of the file.
fn sections(d: &[u8]) -> Option<Vec<(u32, std::ops::Range<usize>)>> {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(id @ 1..=LAST_SECTION) = u32_at(d, at) {
        let head = (at + 4).next_multiple_of(8);
        let start = head + 8;
        let end = start.checked_add(u32_at(d, head)? as usize)?;
        if end > d.len() || out.iter().any(|(other, _)| *other == id) {
            return None;
        }
        out.push((id, start..end));
        at = end;
    }
    // The end is a zero where the next number would be, filled up to eight bytes.
    (d.len() == (at + 4).next_multiple_of(8)).then_some(out)
}

fn packed(d: &[u8]) -> bool {
    u32_at(d, 0) != Some(ATTRIBUTES)
}

fn unpack(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    if packed(d) {
        if let Ok(cipher) = <Blowfish>::new_from_slice(&KEY) {
            out.chunks_exact_mut(8).for_each(|c| cipher.decrypt_block(c.into()));
        }
    }
    out
}

fn put(file: &[u8], edited: &[u8]) -> Vec<u8> {
    let mut out = edited.to_vec();
    if packed(file) {
        if let Ok(cipher) = <Blowfish>::new_from_slice(&KEY) {
            out.chunks_exact_mut(8).for_each(|c| cipher.encrypt_block(c.into()));
        }
    }
    out
}

/// The places of the attributes, the status and the inventory, checked for size.
fn layout(d: &[u8]) -> Option<Vec<(u32, std::ops::Range<usize>)>> {
    let all = sections(d)?;
    let long_enough = |id: u32, least: usize| all.iter().any(|(i, r)| *i == id && r.len() >= least);
    (long_enough(ATTRIBUTES, 30) && long_enough(STATUS, 11) && long_enough(INVENTORY, 11)).then_some(all)
}

pub fn looks(d: &[u8]) -> bool {
    if d.len() < 64 || d.len() > 1 << 20 || !d.len().is_multiple_of(8) {
        return false;
    }
    // The first section is always the attributes, a little over 40 bytes.
    let head = unpack(&d[..16]);
    u32_at(&head, 0) == Some(ATTRIBUTES) && u32_at(&head, 8).is_some_and(|n| (30..128).contains(&n)) && layout(&unpack(d)).is_some()
}

/// `FanChakram` as `Fan Chakram`.
fn spaced(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// `SPELL_MAGIC_MISSILE` as `Magic Missile`.
fn spell_name(id: &str) -> String {
    let words = id.trim_start_matches("SPELL_").split('_');
    words.map(|w| w[..1.min(w.len())].to_uppercase() + &w[1.min(w.len())..].to_lowercase()).collect::<Vec<_>>().join(" ")
}

/// A short text with its length before it, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = at + 1 + usize::from(*d.get(at)?);
    let s = d.get(at + 1..end)?;
    s.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_').then(|| (std::str::from_utf8(s).unwrap_or_default(), end))
}

/// The items carried: name and where its record goes on.
fn items(d: &[u8]) -> Vec<(&str, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < d.len() {
        match text(d, at) {
            Some((name, end)) if name.len() > 2 && d.get(end).is_some_and(|v| VERSIONS.contains(v)) && d.get(end + 1..end + 4) == Some(&[0, 0x40, 0]) => {
                out.push((name, end));
                at = end + 4;
            }
            _ => at += 1,
        }
    }
    out
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    const WRONG: &str = "This is not a Nox save.";
    if !looks(file) {
        return Err(WRONG.into());
    }
    let d = &unpack(file)[..];
    let all = layout(d).ok_or(WRONG)?;
    let place = |id: u32| all.iter().find(|(i, _)| *i == id).map(|(_, r)| r.clone());
    let mut b = Builder::new(d);
    b.inside(file, put);

    let who = place(ATTRIBUTES).ok_or(WRONG)?.start;
    // Version 5 has the kind of game before the name.
    let name = who + if d[who] >= 5 { 6 } else { 2 };
    let letters = d.get(name + 1..name + 1 + 2 * usize::from(d[name])).ok_or(WRONG)?;
    b.info(&["Character", "Name"], String::from_utf16_lossy(&letters.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()));
    let status = place(STATUS).ok_or(WRONG)?;
    if d[status.start + 2] != 0 {
        for (i, name) in ["Health", "Mana"].into_iter().enumerate() {
            let at = status.start + 3 + 2 * i;
            // A warrior has no mana.
            if short(d, at) > 0 {
                b.ranged(&["Character", name], at, Kind::U16, 1, POINTS_MOST.max(short(d, at)));
                // The pair comes twice, the most and what is left; a full bar is raised whole.
                if status.len() >= 11 && short(d, at + 4) == short(d, at) {
                    b.mirror(&["Character", name], at + 4);
                }
            }
        }
    }
    let bag = place(INVENTORY).ok_or(WRONG)?;
    if d[bag.start + 2] != 0 {
        let gold = i64::from(u32_at(d, bag.start + 3).unwrap_or_default());
        b.ranged(&["Character", "Gold"], bag.start + 3, Kind::U32, 0, GOLD_MOST.max(gold));
        let start = bag.start + 11;
        let digits = |n: u64| -> Vec<(String, u64)> { (1..=n).map(|i| (i.to_string(), u64::from(b'0') + i)).collect() };
        let (qualities, materials) = (digits(6), digits(7));
        let mut seen = std::collections::HashMap::new();
        for (item, end) in items(&d[start..bag.end]) {
            let nth = seen.entry(item).or_insert(0usize);
            *nth += 1;
            let label = if *nth == 1 { spaced(item) } else { format!("{} {nth}", spaced(item)) };
            let mut at = start + end + HEAD;
            // A thing with a script of its own has more before its qualities.
            if at >= bag.end || d[at - 1] != 0 {
                continue;
            }
            let mut read = 0;
            while let Some((what, next)) = text(&d[..bag.end], at).filter(|_| read < 4) {
                let digit = next - 1;
                if ["ArmorQuality", "WeaponPower"].iter().any(|q| what.trim_end_matches(char::is_numeric) == *q) {
                    b.pick(&["Equipment", &label, "Quality"], digit, Kind::U8, &qualities);
                } else if what.trim_end_matches(char::is_numeric) == "Material" {
                    b.pick(&["Equipment", &label, "Material"], digit, Kind::U8, &materials);
                }
                (at, read) = (next, read + 1);
            }
            if read == 4 && (item.ends_with("Chakram") || item == "Quiver") && at + 2 <= bag.end && d[at] <= d[at + 1] {
                b.ranged(&["Ammunition", &label], at, Kind::U8, 0, d[at + 1].into());
            }
        }
    }
    if let Some(book) = place(SPELLBOOK).filter(|r| r.len() > 4 && d[r.start + 2] != 0 && d[r.start] >= 2) {
        let mut at = book.start + 4;
        for _ in 0..d[book.start + 3] {
            let Some((id, end)) = text(&d[..book.end], at).filter(|(_, end)| end + 4 <= book.end) else { break };
            if id.starts_with("SPELL_") {
                let level = i64::from(u32_at(d, end).unwrap_or_default());
                b.ranged(&["Spells", &spell_name(id)], end, Kind::U32, 1.min(level), SPELL_MOST.max(level));
            }
            at = end + 4;
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let word = |s: &str| [&[s.len() as u8], s.as_bytes()].concat();
        let item = |name: &str, more: &[&str], end: &[u8]| {
            let mut v = word(name);
            v.extend([0x3C, 0, 0x40, 0]);
            v.extend([0; 17]);
            more.iter().for_each(|m| v.extend(word(m)));
            v.extend(end);
            v
        };
        let mut hero = vec![4, 0, 6];
        hero.extend("Player".encode_utf16().flat_map(u16::to_le_bytes));
        hero.resize(50, 0);
        let status = [&[2u8, 0, 1, 20, 0, 60, 0, 20, 0, 60, 0][..], &[0; 10]].concat();
        let mut bag = vec![3, 0, 1];
        bag.extend(470u32.to_le_bytes());
        bag.extend(4u32.to_le_bytes());
        bag.extend(item("RedApple", &[], &[]));
        bag.extend(item("PlateArms", &["ArmorQuality4", "Material6", "", ""], &[0xEF, 0]));
        bag.extend(item("PlateArms", &["ArmorQuality1", "", "", ""], &[0xEF, 0]));
        bag.extend(item("FanChakram", &["", "", "Confuse2", ""], &[7, 20]));
        let book = [&[3u8, 0, 1, 1][..], &word("SPELL_MAGIC_MISSILE"), &[2, 0, 0, 0]].concat();
        let mut d = Vec::new();
        for (id, body) in [(2u32, hero), (3, status), (4, bag), (5, book)] {
            d.extend(id.to_le_bytes());
            d.resize(d.len().next_multiple_of(8), 0);
            d.extend((body.len() as u32).to_le_bytes());
            d.extend([0; 4]);
            d.extend(body);
        }
        d.resize((d.len() + 4).next_multiple_of(8), 0);
        d
    }

    #[test]
    fn gold_equipment_and_spells_change() {
        let plain = sample();
        let file = put(&[0; 8], &plain);
        for d in [plain.clone(), file] {
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Character/Name").unwrap(), "Player");
            doc.set("/Character/Gold", 5000.into()).unwrap();
            doc.set("/Character/Health", 300.into()).unwrap();
            doc.set("/Equipment/Plate Arms/Quality", "6".into()).unwrap();
            doc.set("/Equipment/Plate Arms 2/Quality", "3".into()).unwrap();
            doc.set("/Ammunition/Fan Chakram", 20.into()).unwrap();
            assert!(doc.set("/Ammunition/Fan Chakram", 21.into()).is_err());
            doc.set("/Spells/Magic Missile", 5.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let back = unpack(&out);
            assert!(back.windows(13).any(|w| w == b"ArmorQuality6") && back.windows(13).any(|w| w == b"ArmorQuality3"));
            assert!(back.windows(8).any(|w| w == [44, 1, 60, 0, 44, 1, 60, 0]));
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn the_key_opens_what_the_game_packs() {
        // The first block of every packed file: section 2.
        assert_eq!(unpack(&put(&[0; 8], &[2, 0, 0, 0, 0, 0, 0, 0])), [2, 0, 0, 0, 0, 0, 0, 0]);
        assert!(!looks(&[0; 64]));
        assert!(!looks(&sample()[..64]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
