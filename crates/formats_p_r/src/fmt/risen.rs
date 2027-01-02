//! Risen saves (`*.save`): a short header, then one zlib stream. Inside are the objects of the
//! world; the hero is the one built from the player template. The bag is a list of named
//! properties, the skills are a fixed row of numbers behind it. Nothing changes its length.
//!
//! The order of the skills and the kinds of stacks are from GenomeSDK-R, read as facts
//! (see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::io::{Read, Write};

pub const KIND: &str = "Risen save";
const HEAD: usize = 28;
/// A long game unpacks to about 20 MB.
const LIMIT: u64 = 128 << 20;
/// The template the hero is made from.
const HERO: [u8; 16] = [0x96, 0x45, 0x5C, 0x87, 0xCF, 0xD2, 0x0D, 0x4B, 0xB8, 0x2E, 0x2F, 0x64, 0x17, 0x34, 0x43, 0x42];
const GOLD: [u8; 16] = [0x4D, 0x6C, 0xAD, 0xF3, 0x50, 0x5A, 0x88, 0x40, 0xA8, 0xA3, 0x3F, 0x2F, 0xB6, 0x38, 0x17, 0xDF];
/// The hero's skills close the record: this many bytes, starting with these.
const SKILLS: usize = 300;
const SKILLS_HEAD: [u8; 28] = [0x4C, 1, 0, 0, 0, 1, 1, 0, 0x52, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0x56, 0x12, 1, 0, 0, 4, 0];
const ITEMS: &str = include_str!("data/risen_items.txt");

/// (place in the row, group, name, least, most); nothing to write where the most is 0.
#[rustfmt::skip]
const ROW: [(usize, &str, &str, i64, i64); 26] = [
    (2, "Hero", "Level", 0, 0), (3, "Hero", "Experience", 0, 0), (4, "Hero", "Learning points", 0, 999),
    (5, "Hero", "Maximum health", 1, 999), (6, "Hero", "Maximum mana", 0, 999),
    (7, "Hero", "Strength", 1, 200), (8, "Hero", "Dexterity", 1, 200), (9, "Hero", "Wisdom", 1, 200),
    (16, "Skills", "Sword", 0, 10), (17, "Skills", "Axe", 0, 10), (18, "Skills", "Staff", 0, 10), (19, "Skills", "Bow", 0, 10), (20, "Skills", "Crossbow", 0, 10),
    (21, "Skills", "Seal magic", 0, 4), (22, "Skills", "Fireball", 0, 10), (23, "Skills", "Frost", 0, 10), (24, "Skills", "Magic bullet", 0, 10),
    (25, "Skills", "Smithing", 0, 3), (26, "Skills", "Prospecting", 0, 1), (27, "Skills", "Open locks", 0, 3), (28, "Skills", "Pickpocketing", 0, 3),
    (29, "Skills", "Sneaking", 0, 1), (30, "Skills", "Acrobatics", 0, 1), (31, "Skills", "Alchemy", 0, 3), (32, "Skills", "Scribing", 0, 1), (33, "Skills", "Gut animals", 0, 1),
];

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn word(&mut self) -> Option<usize> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]).into())
    }

    fn int(&mut self) -> Option<usize> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }

    /// The properties of one object: name, and where the value starts and ends.
    fn properties(&mut self) -> Option<Vec<(&'a [u8], usize, usize)>> {
        (self.word()? == 0xC9).then_some(())?;
        let size = self.int()?;
        let end = self.at.checked_add(size)?;
        (self.word()? == 0xC9).then_some(())?;
        let count = self.int()?;
        let mut out = vec![];
        for _ in 0..count.min(64) {
            let n = self.word()?;
            let name = self.take(n)?;
            let n = self.word()?;
            self.take(n)?;
            self.word()?;
            let n = self.int()?;
            let start = self.at;
            self.take(n)?;
            out.push((name, start, self.at));
        }
        self.word()?;
        (self.at == end).then_some(out)
    }
}

fn inflate(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(d.get(HEAD..)?).take(LIMIT + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= LIMIT).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > HEAD + 64 && d.starts_with(b"RISNSG01\x02\0\0\0") && d[16] as usize == HEAD && d[HEAD] == 0x78
}

/// Where the hero's record starts and ends.
fn hero(d: &[u8], layers: usize) -> Option<(usize, usize)> {
    let mut r = Reader { d, at: layers.checked_sub(HEAD)? };
    r.int()?;
    r.int()?;
    let end = r.int()?;
    r.int()?;
    let end = r.at.checked_add(end)?;
    r.take(1)?;
    let ids = r.int()?;
    r.take(ids.checked_mul(20)?)?;
    let mut found = None;
    while r.at < end {
        r.int()?;
        for _ in 0..r.int()? {
            let made_from = r.take(60)?.get(40..56)?;
            r.take(1)?;
            let size = r.int()?;
            let start = r.at;
            r.take(size)?;
            if made_from == HERO && found.replace((start, r.at)).is_some() {
                return None;
            }
        }
    }
    found.filter(|_| r.at == end)
}

struct Stack {
    count: usize,
    item: [u8; 16],
    /// Traded or hidden stacks are not part of what the bag shows.
    shown: bool,
    worn: bool,
}

/// The stacks in the hero's bag.
fn bag(d: &[u8], start: usize, end: usize) -> Option<Vec<Stack>> {
    const NAME: &[u8] = b"\x0E\0gCInventory_PS\x01\0\0\xD4\0";
    let hero = d.get(start..end)?;
    let at = start + crate::fmt::find_bytes(hero, NAME)? + NAME.len();
    let mut r = Reader { d: &d[..end], at };
    // The size here covers the stacks as well.
    r.take(12)?;
    for _ in 0..2 {
        let n = r.word()?;
        r.take(n)?;
        let n = r.word()?;
        r.take(n)?;
        r.take(2)?;
        let n = r.int()?;
        r.take(n)?;
    }
    (r.take(5)? == [0xD4, 0, 2, 0, 1]).then_some(())?;
    let mut out = vec![];
    for _ in 0..r.int()? {
        let p = r.properties()?;
        let get = |name: &[u8]| p.iter().find(|(n, ..)| *n == name).map(|&(_, a, b)| (a, &d[a..b]));
        let (count, amount) = get(b"Amount")?;
        let (_, kind) = get(b"Type")?;
        let (_, slot) = get(b"EquipSlot")?;
        let (_, made_from) = get(b"Template")?;
        (amount.len() == 4 && kind.len() == 6 && slot.len() == 6).then_some(())?;
        let Some(item) = made_from.get(3..19) else { continue };
        out.push(Stack { count, item: item.try_into().ok()?, shown: kind[2..] == [0; 4], worn: slot[2..] != [0; 4] });
    }
    Some(out)
}

fn hex(id: &[u8]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

fn pack(outer: &[u8], new: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(outer[..HEAD].to_vec(), flate2::Compression::default());
    // Writing to memory cannot fail.
    let _ = z.write_all(new);
    z.finish().unwrap_or_default()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "This Risen save is laid out in a way this editor does not know.".to_string();
    let all = inflate(d).ok_or(problem!(Unpack, "This Risen save is damaged: its data does not unpack"))?;
    let layers = u32::from_le_bytes([d[20], d[21], d[22], d[23]]) as usize;
    let (start, end) = hero(&all, layers).ok_or_else(bad)?;
    let skills = end.checked_sub(SKILLS).filter(|&s| s > start && all[s..].starts_with(&SKILLS_HEAD)).ok_or_else(bad)? + SKILLS_HEAD.len();
    let stacks = bag(&all, start, end).ok_or_else(bad)?;

    let mut b = Builder::new(&all);
    let mut gold = stacks.iter().filter(|s| s.shown && s.item == GOLD);
    if let (Some(s), None) = (gold.next(), gold.next()) {
        b.ranged(&["Hero", "Gold"], s.count, Kind::I32, 1, 999_999);
    }
    for (i, group, name, lo, hi) in ROW {
        let at = skills + i * 4;
        if hi == 0 {
            b.info(&[group, name], i32::from_le_bytes(all[at..at + 4].try_into().unwrap_or_default()));
        } else {
            b.ranged(&[group, name], at, Kind::I32, lo, hi);
        }
    }
    let names: HashMap<&str, &str> = ITEMS.lines().filter_map(|l| l.split_once('\t')).collect();
    let mut found: Vec<(&str, usize)> = stacks.iter().filter(|s| s.shown && !s.worn).filter_map(|s| Some((*names.get(hex(&s.item).as_str())?, s.count))).collect();
    found.sort_unstable();
    // The same thing in two stacks would leave it open which one is meant.
    let twice: Vec<&str> = found.windows(2).filter(|w| w[0].0 == w[1].0).map(|w| w[0].0).collect();
    for (name, at) in found.iter().filter(|(n, _)| !twice.contains(n)) {
        b.ranged(&["Items", name, "Count"], *at, Kind::I32, 1, 999);
    }
    b.inside(d, pack);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u16).to_le_bytes()[..], s.as_bytes()].concat()
    }

    fn property(name: &str, kind: &str, v: &[u8]) -> Vec<u8> {
        [&text(name)[..], &text(kind), &[0x1E, 0], &(v.len() as u32).to_le_bytes(), v].concat()
    }

    fn stack(count: i32, item: &[u8; 16], kind: u8) -> Vec<u8> {
        let mut made_from = vec![2, 0, 1];
        made_from.extend(item);
        made_from.extend([0; 4]);
        let p = [
            property("Amount", "int", &count.to_le_bytes()),
            property("Type", "gEStackType", &[0xC9, 0, kind, 0, 0, 0]),
            property("EquipSlot", "gEEquipSlot", &[0xC9, 0, 0, 0, 0, 0]),
            property("Template", "eCTemplateEntityProxy", &made_from),
        ]
        .concat();
        [&[0xC9, 0][..], &(p.len() as u32 + 8).to_le_bytes(), &[0xC9, 0, 4, 0, 0, 0], &p, &[1, 0]].concat()
    }

    fn apple() -> [u8; 16] {
        let line = ITEMS.lines().find(|l| l.ends_with("\tApple")).unwrap();
        std::array::from_fn(|i| u8::from_str_radix(&line[i * 2..i * 2 + 2], 16).unwrap())
    }

    fn sample() -> Vec<u8> {
        let mut hero = vec![7; 40];
        hero.extend(text("gCInventory_PS"));
        hero.extend([1, 0, 0, 0xD4, 0, 0xC9, 0, 0, 0, 0, 0, 0xC9, 0, 2, 0, 0, 0]);
        hero.extend(property("GeneratedPlunder", "bool", &[0]));
        hero.extend(property("GeneratedTrade", "bool", &[0]));
        hero.extend([0xD4, 0, 2, 0, 1, 4, 0, 0, 0]);
        for s in [stack(150, &GOLD, 0), stack(4, &apple(), 0), stack(9, &apple(), 2), stack(1, &[9; 16], 0)] {
            hero.extend(s);
        }
        let mut skills = SKILLS_HEAD.to_vec();
        for i in 0..34 {
            skills.extend([376, 40, 5, 9000, 12, 376, 40, 30, 20, 10].get(i).copied().unwrap_or(0i32).to_le_bytes());
        }
        skills.resize(SKILLS, 0);
        hero.extend(skills);

        let mut layer = [8u32, 1].map(u32::to_le_bytes).concat();
        layer.extend([1; 40]);
        layer.extend(HERO);
        layer.extend([0, 0, 0, 0, 1]);
        layer.extend((hero.len() as u32).to_le_bytes());
        layer.extend(hero);
        let mut all = vec![0u8; 50];
        all.extend([1, 0, layer.len() as u32 + 5, 0].map(u32::to_le_bytes).concat());
        all.extend([1, 0, 0, 0, 0]);
        all.extend(&layer);
        all.extend([3; 30]);
        let mut head = b"RISNSG01\x02\0\0\0\0\0\0\0\x1C\0\0\0".to_vec();
        head.extend([HEAD as u32 + 50, all.len() as u32].map(u32::to_le_bytes).concat());
        pack(&head, &all)
    }

    #[test]
    fn reads_and_writes_the_hero() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Hero"]["Gold"], 150);
        assert_eq!(doc.view["Hero"]["Level"], 5);
        assert_eq!(doc.view["Items"]["Apple"]["Count"], 4);
        for (ptr, v) in [("/Hero/Gold", 9000), ("/Hero/Learning points", 50), ("/Hero/Strength", 80), ("/Skills/Sword", 10), ("/Items/Apple/Count", 30)] {
            doc.set(ptr, v.into()).unwrap();
        }
        assert!(doc.set("/Skills/Smithing", 4.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(inflate(&out).unwrap().len(), inflate(&d).unwrap().len());
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for cut in 0..d.len() {
            if looks(&d[..cut]) {
                let _ = parse(&d[..cut]);
            }
        }
        let all = inflate(&d).unwrap();
        for at in 0..all.len() {
            let mut bad = all.clone();
            bad[at] ^= 0xFF;
            let _ = parse(&pack(&d, &bad));
        }
    }

    #[test]
    #[ignore = "reads public saves named in RISEN_SAVES"]
    fn real_saves() {
        for p in std::env::var("RISEN_SAVES").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let d = std::fs::read(p).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            println!("{}", doc.view);
            doc.set("/Hero/Gold", 4321.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view["Hero"]["Gold"], 4321);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
