//! Risen 2: Dark Waters saves (`*.save`): plain sections of typed values, where every name is
//! kept only as its hash. The hero's bag and talents are two sections of the same object, joined
//! by the one that names the "Player" party. Only whole numbers are changed.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Risen 2 save";
const GOLD: [u8; 16] = [0x0B, 0x59, 0x55, 0xB4, 0x88, 0xD3, 0x7C, 0x48, 0xBA, 0xF5, 0xBE, 0xA5, 0x0A, 0x14, 0x92, 0xC9];
const BAG: u32 = 0x6AFE_E755;
const TALENTS: u32 = 0x4254_3946;
const STACK: u32 = 0x2590_F0E9;
/// Bytes from one stack in a bag to the next.
const STACK_SIZE: usize = 154;
const PARTY: &[u8] = b"\x06\0Player\x01";

/// The engine's hash of a name.
const fn hash(name: &str) -> u32 {
    let (b, mut h, mut i) = (name.as_bytes(), 5381u32, 0);
    while i < b.len() {
        h = h.wrapping_mul(33).wrapping_add(b[i] as u32);
        i += 1;
    }
    h
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?).into())
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// How a section starts: its name, `GEC0` and its name again.
fn heading(name: u32) -> [u8; 12] {
    let n = name.to_le_bytes();
    let mut h = *b"\0\0\0\0GEC0\0\0\0\0";
    h[..4].copy_from_slice(&n);
    h[8..].copy_from_slice(&n);
    h
}

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    memchr::memmem::find(d, what)
}

/// The place of the value `name` of type `kind` in `d[at..]`, `count` values long.
fn value(d: &[u8], mut at: usize, count: usize, kind: &str, name: &str) -> Option<(usize, usize)> {
    for _ in 0..count {
        let (k, n, size) = (u32_at(d, at)?, u32_at(d, at + 4)?, u32_at(d, at + 8)? as usize);
        let start = at + 12;
        at = start.checked_add(size).filter(|&e| e <= d.len())?;
        if n == hash(name) {
            return (kind.is_empty() || k == hash(kind)).then_some((start, size));
        }
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 256 && d.starts_with(b"GAR3") && d[8..16] == *b"GSG3GEC0"
}

/// Where the hero's gold is counted, if there is exactly one stack of it.
fn gold(d: &[u8], bag: usize) -> Option<usize> {
    // Two sections in one: the switches of the bag, then its stacks.
    let inner = (bag + 26).checked_add(u32_at(d, bag + 22)? as usize)?;
    (u32_at(d, inner)? == BAG).then_some(())?;
    let count = u32_at(d, inner + 10)? as usize;
    (count <= 4096 && u32_at(d, inner + 6)? as usize == count * STACK_SIZE + 4).then_some(())?;
    let mut found = None;
    for i in 0..count {
        let at = inner + 14 + i * STACK_SIZE;
        (d.get(at..at + 4)? == b"GEC0" && u32_at(d, at + 4)? == STACK).then_some(())?;
        let (values, body) = (u16_at(d, at + 22)?, at + 24);
        let (amount, _) = value(d, body, values, "int", "Amount")?;
        let (item, size) = value(d, body, values, "", "Template")?;
        if size == 16 && d.get(item..item + 16)? == GOLD && found.replace(amount).is_some() {
            return None;
        }
    }
    found
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "This Risen 2 save is laid out in a way this editor does not know.".to_string();
    let party = find(d, PARTY).filter(|&p| find(&d[p + 1..], PARTY).is_none()).ok_or_else(bad)?;
    let bag = memchr::memmem::rfind(&d[..party], &heading(BAG)).ok_or_else(bad)?;
    let talents = party + find(&d[party..], &heading(TALENTS)).ok_or_else(bad)?;
    // The party section stands between the two, a few hundred bytes from either.
    if talents - party > 4096 {
        return Err(bad());
    }
    let count = u16_at(d, talents + 26).ok_or_else(bad)?;
    let place = |name: &str| value(d, talents + 28, count, "int", name).filter(|&(_, size)| size == 4).map(|(at, _)| at);

    let mut b = Builder::new(d);
    if let Some(at) = gold(d, bag) {
        b.ranged(&["Hero", "Gold"], at, Kind::I32, 1, 999_999);
    }
    b.ranged(&["Hero", "Glory"], place("Glory").ok_or_else(bad)?, Kind::I32, 0, 999_999);
    for name in ["Blades", "Firearms", "Toughness", "Cunning", "Voodoo"] {
        b.ranged(&["Talents", name], place(name).ok_or_else(bad)?, Kind::I32, 0, 10);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(kind: &str, name: &str, v: &[u8]) -> Vec<u8> {
        [&hash(kind).to_le_bytes()[..], &hash(name).to_le_bytes(), &(v.len() as u32).to_le_bytes(), v].concat()
    }

    fn stack(count: i32, item: &[u8; 16]) -> Vec<u8> {
        let p = [
            property("int", "Amount", &count.to_le_bytes()),
            property("int", "QuickSlot", &(-1i32).to_le_bytes()),
            property("gEStackType", "Type", &[0; 8]),
            property("gEEquipSlot", "EquipSlot", &[0; 8]),
            property("eCTemplateEntityProxy", "Template", item),
        ]
        .concat();
        let mut s = [b"GEC0", &STACK.to_le_bytes()[..], &[1, 0], &[0; 12], &[5, 0], &p].concat();
        s.resize(STACK_SIZE, 0);
        s
    }

    fn sample() -> Vec<u8> {
        let mut d = b"GAR3\0\0\0\0GSG3GEC0".to_vec();
        d.resize(100, 0);
        d.extend(heading(BAG));
        d.extend([3, 0]);
        d.extend([38u32, 0, 34].map(u32::to_le_bytes).concat());
        d.extend([2, 0]);
        d.extend(property("bool", "A", &[0; 4]));
        d.extend(property("bool", "B", &[0; 4]));
        d.extend(BAG.to_le_bytes());
        d.extend([3, 0]);
        d.extend([2 * STACK_SIZE as u32 + 4, 2].map(u32::to_le_bytes).concat());
        d.extend(stack(1, &[7; 16]));
        d.extend(stack(500, &GOLD));
        d.extend([0; 40]);
        d.extend(PARTY);
        d.extend([0; 40]);
        d.extend(heading(TALENTS));
        d.extend([3, 0]);
        d.extend([0; 12]);
        d.extend([6, 0]);
        for (name, v) in [("Glory", 350i32), ("Blades", 1), ("Firearms", 2), ("Toughness", 3), ("Cunning", 4), ("Voodoo", 5)] {
            d.extend(property("int", name, &v.to_le_bytes()));
        }
        d
    }

    #[test]
    fn reads_and_writes_gold_glory_and_talents() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Hero"]["Gold"], 500);
        assert_eq!(doc.view["Hero"]["Glory"], 350);
        assert_eq!(doc.view["Talents"]["Voodoo"], 5);
        for (ptr, v) in [("/Hero/Gold", 12_000), ("/Hero/Glory", 9_000), ("/Talents/Blades", 10)] {
            doc.set(ptr, v.into()).unwrap();
        }
        assert!(doc.set("/Talents/Cunning", 11.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for cut in 0..d.len() {
            if looks(&d[..cut]) {
                let _ = parse(&d[..cut]);
            }
        }
        for at in 0..d.len() {
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            let _ = parse(&bad);
        }
    }

    #[test]
    #[ignore = "reads public saves named in RISEN2_SAVES"]
    fn real_saves() {
        for p in std::env::var("RISEN2_SAVES").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let d = std::fs::read(p).unwrap();
            let doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            println!("{}", doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
