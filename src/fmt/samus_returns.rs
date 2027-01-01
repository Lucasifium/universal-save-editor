//! Metroid: Samus Returns (3DS): `common.bmssv` in a `profile` folder.
//!
//! The older form of the container in `mirror_of_fate`: a count of sections, each a count of
//! values, each value a name, a letter for its type and what it holds. The names are 32-bit
//! hashes here. There are no sizes or checks, so a value can be added at the end of a section.
//! The hashes are listed in mercury-engine-data-structures (randovania).

use super::bytes::{le32_or_0, put32, u32_at};
use super::fields::{Builder, Checksum};
use crate::i18n::tx;
use crate::tree::{TreeDoc, Within};
use std::sync::Arc;

pub const KIND: &str = "Metroid: Samus Returns save";
/// The hashes of `ID`, the first value of a section, and of `PLAYER_INVENTORY`.
const ID: u32 = 0xEE2C9CC5;
const ITEMS: u32 = 0xD551BCFE;

/// What's carried now, the most of it, their names, and the start and the end of the game's own range.
const SUPPLIES: [(u32, u32, &str, &str, i64, i64); 5] = [
    (0xCE153C73, 0x90388370, "Energy", "Maximum energy", 99, 1099),
    (0x375F80B9, 0x5A2CD19B, "Aeion", "Maximum Aeion", 1000, 2200),
    (0x2AD4CE42, 0xB6D6F155, "Missiles", "Maximum missiles", 24, 264),
    (0x6A1D5A45, 0xDFFFA0CB, "Super Missiles", "Maximum Super Missiles", 0, 35),
    (0xEEA174B0, 0x357787E9, "Power Bombs", "Maximum Power Bombs", 0, 20),
];

const ABILITIES: [(u32, &str); 19] = [
    (0xD92344A3, "Charge Beam"),
    (0x391E5677, "Ice Beam"),
    (0xBA72728E, "Wave Beam"),
    (0x190579CB, "Spazer Beam"),
    (0x14975BD5, "Plasma Beam"),
    (0xC972B3CB, "Grapple Beam"),
    (0x2B389EEA, "Morph Ball"),
    (0x8AA5FD03, "Bomb"),
    (0x9C8BF506, "Spider Ball"),
    (0x7807FBA9, "Spring Ball"),
    (0x41C54D63, "High Jump Boots"),
    (0xAA3B4F19, "Space Jump"),
    (0x96620420, "Screw Attack"),
    (0x746CE0F7, "Varia Suit"),
    (0xADAC9D99, "Gravity Suit"),
    (0x03486E57, "Scan Pulse"),
    (0x1058147D, "Lightning Armor"),
    (0x2B3ABD5C, "Beam Burst"),
    (0xB7DB7148, "Phase Drift"),
];

/// The list of what Samus carries.
struct Items {
    /// Where the number of values is, and where the last one ends.
    count: usize,
    end: usize,
    /// Each value's name and where its number is.
    values: Vec<(u32, usize)>,
}

/// Walks the whole file, so that nothing else passes for this save.
fn items(d: &[u8]) -> Option<Items> {
    let sections = u32_at(d, 0)?;
    if !(1..=256).contains(&sections) || u32_at(d, 8)? != ID {
        return None;
    }
    let mut at = 4;
    let mut found = None;
    for _ in 0..sections {
        let count = at;
        at += 4;
        let mut name = 0;
        let mut values = vec![];
        for i in 0..u32_at(d, count)? {
            let (key, kind) = (u32_at(d, at)?, *d.get(at + 4)?);
            at += 5;
            if i == 0 {
                if key != ID || kind != b'u' {
                    return None;
                }
                name = u32_at(d, at)?;
            }
            if kind == b'f' {
                values.push((key, at));
            }
            let size = match kind {
                b'b' => 1,
                b'i' | b'f' | b'u' => 4,
                b's' => memchr::memchr(0, d.get(at..)?)? + 1,
                b'c' => (u32_at(d, at)? as usize).checked_add(4)?,
                _ => return None,
            };
            at = at.checked_add(size).filter(|&end| end <= d.len())?;
        }
        if name == ITEMS {
            found = Some(Items { count, end: at, values });
        }
    }
    // A few zeros can follow.
    found.filter(|_| d.len() - at < 16 && d[at..].iter().all(|b| *b == 0))
}

impl Items {
    fn number(&self, d: &[u8], key: u32) -> Option<i64> {
        let at = self.values.iter().find(|v| v.0 == key)?.1;
        Some(f32::from_bits(le32_or_0(d, at)) as i64)
    }
}

fn put(d: &mut Vec<u8>, key: u32, n: f32) -> Result<(), String> {
    let items = items(d).ok_or(problem!(Reread, "the save can't be read back"))?;
    if let Some((_, at)) = items.values.iter().find(|v| v.0 == key) {
        put32(d, *at, n.to_bits());
    } else {
        let count = le32_or_0(d, items.count) + 1;
        d.splice(items.end..items.end, [&key.to_le_bytes()[..], b"f", &n.to_le_bytes()].concat());
        put32(d, items.count, count);
    }
    Ok(())
}

/// Each tag is the hash of a value's name.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut keys = vec![];
    for (tag, v) in chosen {
        let n = match v.as_str() {
            "true" => 1,
            "false" => 0,
            v => v.parse::<u16>().map_err(|_| problem!(Whole))?,
        };
        let key = tag.parse().map_err(|_| problem!(Lost, "this place is unknown"))?;
        put(d, key, n.into())?;
        keys.push(key);
    }
    // Nobody carries more than the most they can.
    let new = items(d).ok_or(problem!(Reread, "the save can't be read back"))?;
    for (now, most, ..) in SUPPLIES.into_iter().filter(|s| keys.contains(&s.0) || keys.contains(&s.1)) {
        let most = new.number(d, most).unwrap_or(0);
        if new.number(d, now).unwrap_or(0) > most {
            put(d, now, most as f32)?;
        }
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let items = items(d)?;
    items.number(d, SUPPLIES[0].1)?;
    let mut b = Builder::new(d);
    for (now, most, name, most_name, low, high) in SUPPLIES {
        let (n, m) = (items.number(d, now).unwrap_or(0), items.number(d, most).unwrap_or(0));
        b.count(&["Samus", name], n, low.min(1).min(n), high.max(n), now.to_string());
        b.count(&["Samus", most_name], m, low.min(m), high.max(m), most.to_string());
    }
    for (key, name) in ABILITIES {
        b.choose_at(&["Abilities", name, "Owned"], items.number(d, key).unwrap_or(0) != 0, key.to_string());
    }
    let mut doc = b.finish_with(KIND, Checksum::None, Some(apply));
    doc.rule(Arc::new(Within(SUPPLIES.iter().map(|s| (format!("/Samus/{}", s.2), format!("/Samus/{}", s.3))).collect())));
    Some(doc.with_note(tx("Close the game or emulator first. Abilities you add early can open areas out of order, so keep a copy of the save.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Vec<u8> {
        let mut d = 2u32.to_le_bytes().to_vec();
        let mut open = |name: u32, values: &[(u32, u8, &[u8])]| {
            d.extend((values.len() as u32 + 1).to_le_bytes());
            d.extend([&ID.to_le_bytes()[..], b"u", &name.to_le_bytes()].concat());
            for (key, kind, v) in values {
                d.extend([&key.to_le_bytes()[..], &[*kind], v].concat());
            }
        };
        let f = |n: f32| n.to_le_bytes();
        open(ITEMS, &[(SUPPLIES[0].0, b'f', &f(150.5)), (SUPPLIES[0].1, b'f', &f(199.0)), (ABILITIES[6].0, b'f', &f(1.0))]);
        open(7, &[(1, b's', b"samus\0"), (2, b'b', &[1]), (3, b'c', &[2, 0, 0, 0, 9, 9]), (4, b'i', &[1, 0, 0, 0])]);
        d.extend([0, 0]);
        d
    }

    #[test]
    fn values_change_and_join() {
        let d = small();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Samus/Energy", 1099.into()).is_err());
        doc.set("/Samus/Maximum energy", 299.into()).unwrap();
        doc.set("/Samus/Energy", 299.into()).unwrap();
        doc.set("/Abilities/Morph Ball/Owned", false.into()).unwrap();
        doc.set("/Abilities/Ice Beam/Owned", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(out.len(), d.len() + 9);
        assert_eq!(again.view["Samus"]["Energy"], 299);
        assert_eq!(again.view["Abilities"]["Morph Ball"]["Owned"], false);
        assert_eq!(again.view["Abilities"]["Ice Beam"]["Owned"], true);
        for n in 0..d.len() - 2 {
            assert!(parse(&d[..n]).is_none());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("small", &small(), 30);
    }
}
