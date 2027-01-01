//! Gothic 3 and Forsaken Gods (`*.g3sav*dat`): "GENOMFLE", both lengths, then zlib. Inside, names
//! and types are numbers into a list of texts at the end, and a property is its name, its type,
//! 0x1E, a length and the value.

use super::bytes::{u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::ops::Range;

const MAGIC: &[u8] = b"GENOMFLE";
const MOST: u64 = 256 << 20;
/// The template of the gold in a bag, `{aa968670-912b-40a6-9241-715851931dd2}`.
const GOLD: [u8; 16] = [0x70, 0x86, 0x96, 0xAA, 0x2B, 0x91, 0xA6, 0x40, 0x92, 0x41, 0x71, 0x58, 0x51, 0x93, 0x1D, 0xD2];
/// Shortly before the hero's first attribute, and in every save. Experience and learning points
/// stand this far before it. Forsaken Gods has three more bytes in between.
const NEAR: [u8; 3] = [0xFC, 0x70, 0];
const EXPERIENCE: usize = 55;
/// The hero has twelve attributes and three stats.
const OWN: u32 = 15;
/// An attribute takes a few hundred bytes. Nothing longer is one.
const LONGEST: usize = 4096;

const ATTRIBUTES: [(&str, &str); 6] = [
    ("STR", "Strength"),
    ("DEX", "Hunting skill"),
    ("INT", "Ancient knowledge"),
    ("SMT", "Smithing"),
    ("ALC", "Alchemy"),
    ("THF", "Thieving"),
];
/// `Value` is what the hero has without armour and rings; the game adds those as `Modifier`.
const PROTECTIONS: [(&str, &str); 6] = [
    ("PROT_BLADE", "Against blades"),
    ("PROT_IMPACT", "Against blunt weapons"),
    ("PROT_MISSILE", "Against arrows"),
    ("PROT_FIRE", "Against fire"),
    ("PROT_ICE", "Against ice"),
    ("PROT_LIGHTNING", "Against lightning"),
];
/// `BaseMaximum` is the hero's own maximum; the game keeps what it adds on top as `MaximumModifier`.
const STATS: [(&str, &str, &str, &str); 3] = [
    ("HP", "Life energy", "Max life energy (base)", "Max life energy"),
    ("SP", "Endurance", "Max endurance (base)", "Max endurance"),
    ("MP", "Mana", "Max mana (base)", "Max mana"),
];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let len = u64::from(u32_at(d, 8)?);
    if len > MOST {
        return None;
    }
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(d.get(16..)?).take(len + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 == len).then_some(out)
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    // Writing to memory can't fail.
    let _ = e.write_all(inner);
    let Ok(packed) = e.finish() else { return outer.to_vec() };
    [MAGIC, &(inner.len() as u32).to_le_bytes(), &(packed.len() as u32).to_le_bytes(), &packed].concat()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && u32_at(d, 12).is_some_and(|n| n as usize == d.len() - 16)
}

/// The save, with its list of texts.
struct Genome<'a> {
    d: &'a [u8],
    texts: Vec<&'a [u8]>,
    numbers: HashMap<&'a [u8], u16>,
}

impl<'a> Genome<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        let end = u32_at(d, 2)? as usize;
        let count = u32_at(d, end.checked_add(1)?)?;
        let mut at = end + 5;
        let mut texts = vec![];
        for _ in 0..count.min(0x1_0000) {
            let len = usize::from(u16_at(d, at)?);
            texts.push(d.get(at + 2..at + 2 + len)?);
            at += 2 + len;
        }
        let numbers = texts.iter().enumerate().map(|(i, &t)| (t, i as u16)).collect();
        Some(Genome { d: &d[..end], texts, numbers })
    }

    fn number(&self, text: &str) -> Option<[u8; 2]> {
        self.numbers.get(text.as_bytes()).map(|n| n.to_le_bytes())
    }

    /// The bytes before the value of a property.
    fn property(&self, name: &str, kind: &str, len: u32) -> Option<Vec<u8>> {
        Some([&self.number(name)?[..], &self.number(kind)?, &[0x1E, 0], &len.to_le_bytes()].concat())
    }

    /// The hero's attributes or stats, by class: the short name of each, and where it stands.
    fn own(&self, class: &str) -> Option<Vec<(&'a [u8], Range<usize>)>> {
        let start = [&[1], &self.number(class)?[..], &[1, 0, 0, 0x53, 0, 0x53, 0]].concat();
        let tag = self.property("Tag", "bCString", 2)?;
        let one = |at: usize| {
            let from = at + start.len();
            let len = u32_at(self.d, from)? as usize;
            if len > LONGEST {
                return None;
            }
            let part = from..from + len + 4;
            let name = memmem::find(self.d.get(part.clone())?, &tag)? + from + tag.len();
            Some((*self.texts.get(usize::from(u16_at(self.d, name)?))?, at..part.end))
        };
        Some(memmem::find_iter(self.d, &start).filter_map(one).take(OWN as usize + 1).collect())
    }

    /// Where the value of a whole-number property is, inside `part`.
    fn whole(&self, part: &Range<usize>, name: &str, kind: &str) -> Option<usize> {
        let key = self.property(name, kind, 4)?;
        memmem::find(&self.d[part.clone()], &key).map(|i| part.start + i + key.len())
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = unpack(d).ok_or(problem!(OtherFile, "not a Gothic 3 save"))?;
    let mut b = Builder::new(&raw);
    fill(&mut b, &raw).ok_or(problem!(NoPlayer, "no hero in this Gothic 3 save"))?;
    b.inside(d, put);
    Ok(b.finish("Gothic 3 save", Checksum::None))
}

fn fill(b: &mut Builder, raw: &[u8]) -> Option<()> {
    let g = Genome::new(raw)?;
    let (attributes, stats) = (g.own("gCAttribute")?, g.own("gCStat")?);
    // Only the hero has them. A second set would leave no way to tell whose is whose.
    if attributes.len() + stats.len() != OWN as usize {
        return None;
    }
    let first = attributes.iter().chain(&stats).map(|(_, at)| at.start).min()?;
    if u32_at(raw, first.checked_sub(11)?)? != OWN {
        return None;
    }

    // The hero's voice is the only one called Player. The bag follows, up to the attributes.
    let voice = [g.property("Voice", "bCString", 2)?, g.number("Player")?.to_vec()].concat();
    let hero = memmem::rfind(&raw[..first], &voice)?..first;
    let near = first.checked_sub(32)?;
    let experience = (near + memmem::find(&raw[near..first], &NEAR)?).checked_sub(EXPERIENCE)?;
    b.ranged(&["Hero", "Level"], g.whole(&hero, "Level", "long")?, Kind::I32, 0, OPEN)?;
    b.ranged(&["Hero", "Experience"], experience, Kind::I32, 0, OPEN)?;
    b.ranged(&["Hero", "Learning points"], experience + 4, Kind::I32, 0, OPEN)?;
    if let Some(gold) = memmem::find(&raw[hero.clone()], &GOLD).map(|i| hero.start + i) {
        let amount = g.property("Amount", "int", 4)?;
        // One thing in the bag is about 200 bytes long.
        let near = gold.saturating_sub(200).max(hero.start);
        if let Some(i) = memmem::rfind(&raw[near..gold], &amount) {
            b.ranged(&["Hero", "Gold"], near + i + amount.len(), Kind::I32, 0, OPEN);
        }
    }
    let find = |list: &[(&[u8], Range<usize>)], tag: &str| list.iter().find(|(t, _)| *t == tag.as_bytes()).map(|(_, at)| at.clone());
    let shown = |i: usize| u32_at(raw, i).map(|v| (v as i32).to_string());
    for (tag, now, most, bonus) in STATS {
        let Some(at) = find(&stats, tag) else { continue };
        if let Some(i) = g.whole(&at, "Value", "int") {
            b.ranged(&["Stats", now], i, Kind::I32, 0, OPEN);
        }
        if let Some(i) = g.whole(&at, "BaseMaximum", "int") {
            b.ranged(&["Stats", most], i, Kind::I32, 0, OPEN);
        }
        if let Some(v) = g.whole(&at, "MaximumModifier", "int").and_then(shown) {
            b.info(&["Stats (bonus)", bonus], v);
        }
    }
    for (tag, name) in ATTRIBUTES {
        let Some(at) = find(&attributes, tag) else { continue };
        if let Some(i) = g.whole(&at, "Value", "int") {
            b.ranged(&["Attributes", name], i, Kind::I32, 0, OPEN);
        }
    }
    for (tag, name) in PROTECTIONS {
        let Some(at) = find(&attributes, tag) else { continue };
        if let Some(i) = g.whole(&at, "Value", "int") {
            b.ranged(&["Protection (base)", name], i, Kind::I32, 0, OPEN);
        }
        if let Some(v) = g.whole(&at, "Modifier", "int").and_then(shown) {
            b.info(&["Protection (bonus)", name], v);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXTS: [&str; 18] = [
        "", "gCAttribute", "gCStat", "Tag", "Value", "BaseMaximum", "bCString", "long", "int", "Amount", "Voice", "Player", "Level", "HP", "STR",
        "DEX", "MP", "PROT_FIRE",
    ];

    fn n(text: &str) -> [u8; 2] {
        (TEXTS.iter().position(|t| *t == text).unwrap() as u16).to_le_bytes()
    }

    fn property(name: &str, kind: &str, v: &[u8]) -> Vec<u8> {
        [&n(name)[..], &n(kind), &[0x1E, 0], &(v.len() as u32).to_le_bytes(), v].concat()
    }

    fn own(class: &str, tag: &str, v: i32) -> Vec<u8> {
        let mut p = property("BaseMaximum", "int", &(v + 1).to_le_bytes());
        p.extend(property("Tag", "bCString", &n(tag)));
        p.extend(property("Value", "int", &v.to_le_bytes()));
        [&[1], &n(class)[..], &[1, 0, 0, 0x53, 0, 0x53, 0], &(p.len() as u32 + 6).to_le_bytes(), &[0x1E, 0, 3, 0, 0, 0], &p].concat()
    }

    fn made(attributes: usize) -> Vec<u8> {
        let mut d = vec![1, 0, 0, 0, 0, 0];
        d.extend(property("Level", "long", &70i32.to_le_bytes()));
        d.extend(property("Voice", "bCString", &n("Player")));
        d.extend(property("Level", "long", &7i32.to_le_bytes()));
        d.extend(property("Amount", "int", &3i32.to_le_bytes()));
        d.extend([9; 80]);
        d.extend(property("Amount", "int", &1442i32.to_le_bytes()));
        d.extend([0; 40]);
        d.extend(GOLD);
        d.extend([0; 60]);
        let mut own_part = vec![0; EXPERIENCE + 22];
        own_part[..4].copy_from_slice(&14865i32.to_le_bytes());
        own_part[4] = 77;
        own_part[EXPERIENCE..EXPERIENCE + 3].copy_from_slice(&NEAR);
        own_part[EXPERIENCE + 11] = OWN as u8;
        d.extend(own_part);
        d.extend(own("gCAttribute", "STR", 667));
        d.extend(own("gCStat", "HP", 660));
        d.extend(own("gCStat", "MP", 20));
        d.extend(own("gCStat", "HP", 1));
        d.extend(own("gCAttribute", "DEX", 302));
        for _ in 2..attributes {
            d.extend(own("gCAttribute", "PROT_FIRE", 0));
        }
        let end = d.len() as u32;
        d[2..6].copy_from_slice(&end.to_le_bytes());
        d.push(1);
        d.extend((TEXTS.len() as u32).to_le_bytes());
        for t in TEXTS {
            d.extend((t.len() as u16).to_le_bytes());
            d.extend(t.as_bytes());
        }
        put(&[], &d)
    }

    #[test]
    fn the_hero_can_be_changed() {
        let d = made(12);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        for (at, v) in [
            ("/Hero/Level", 7),
            ("/Hero/Experience", 14865),
            ("/Hero/Learning points", 77),
            ("/Hero/Gold", 1442),
            ("/Stats/Life energy", 660),
            ("/Stats/Max life energy (base)", 661),
            ("/Attributes/Strength", 667),
            ("/Attributes/Hunting skill", 302),
        ] {
            assert_eq!(doc.view.pointer(at).unwrap(), v, "{at}");
            doc.set(at, (v + 1).into()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let (was, now) = (unpack(&d).unwrap(), unpack(&out).unwrap());
        assert_eq!(was.len(), now.len());
        assert_eq!(was.iter().zip(&now).filter(|(a, b)| a != b).count(), 8);
        assert_eq!(parse(&out).unwrap().view.pointer("/Hero/Gold").unwrap(), 1443);
    }

    #[test]
    fn other_files_are_left_alone() {
        assert!(parse(&made(13)).is_err());
        let d = made(12);
        assert!(!looks(&d[..d.len() - 1]));
        let raw = unpack(&d).unwrap();
        for end in 0..raw.len() {
            let _ = parse(&put(&[], &raw[..end]));
        }
    }
}
