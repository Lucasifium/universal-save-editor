//! Devil May Cry 3 for the PlayStation 2, and its Special Edition: ten save slots in one file.
//!
//! Each slot ends with a 16-bit ones' complement sum (as in network packets) and is marked 1 before
//! it. The Special Edition put four more bytes before the weapons, so everything behind them moved.
//! The order of the values follows serpentiem/ddmk (facts only), checked against public saves.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Devil May Cry 3 (PlayStation 2) save";
const SLOTS: usize = 10;

/// Where the first slot starts, how long a slot is, and where the weapons are in it.
fn shape(d: &[u8]) -> Option<(usize, usize, usize)> {
    match d.len() {
        18_112 => Some((0x340, 0x6C0, 0x5C)),
        18_068 => Some((0x33C, 0x6BC, 0x58)),
        _ => None,
    }
}

fn sum(slot: &[u8]) -> u16 {
    let mut s = slot.chunks_exact(2).map(|c| u32::from(u16::from_le_bytes([c[0], c[1]]))).sum::<u32>();
    while s > 0xFFFF {
        s = (s & 0xFFFF) + (s >> 16);
    }
    s as u16
}

/// The slots with a save in them: `(number, start)`.
fn slots(d: &[u8]) -> Vec<(usize, usize)> {
    let Some((first, len, _)) = shape(d) else { return vec![] };
    let slot = |n: usize| &d[first + n * len..first + (n + 1) * len];
    (0..SLOTS).filter(|&n| slot(n)[len - 4..len - 2] == [1, 0] && sum(slot(n)) == 0xFFFF).map(|n| (n + 1, first + n * len)).collect()
}

pub fn looks(d: &[u8]) -> bool {
    !slots(d).is_empty()
}

/// What can be carried, where its count is in a slot, and the most of it.
const ITEMS: [(&str, usize, i64); 9] = [
    ("Gold orbs", 0xD, 3),
    ("Yellow orbs", 0xE, 99),
    ("Blue orbs", 0xF, 6),
    ("Purple orbs", 0x10, 7),
    ("Blue orb fragments", 0x11, 3),
    ("Large vital stars", 0x18, 30),
    ("Small vital stars", 0x19, 30),
    ("Devil stars", 0x1A, 10),
    ("Holy water", 0x1B, 30),
];
const STYLES: [&str; 6] = ["Swordmaster", "Gunslinger", "Trickster", "Royalguard", "Quicksilver", "Doppelganger"];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, _, weapons) = shape(d).filter(|_| looks(d)).ok_or("not a Devil May Cry 3 save")?;
    let mut b = Builder::new(d);
    for (n, at) in slots(d) {
        let slot = format!("Slot {n}");
        let vergil = d[at + weapons] >= 0x0B;
        b.info(&["Slots", &slot, "Character"], if vergil { "Vergil" } else { "Dante" });
        b.ranged(&["Slots", &slot, "Red orbs"], at + 4, Kind::U32, 0, 999_999_999);
        b.ranged(&["Slots", &slot, "Health"], at + weapons + 0x18, Kind::F32Int, 1, 20_000);
        for (item, o, most) in ITEMS {
            b.ranged(&["Slots", &slot, "Items", item], at + o, Kind::U8, 0, most);
        }
        if vergil {
            continue;
        }
        for (i, style) in STYLES.into_iter().enumerate() {
            b.bits(&["Slots", &slot, "Style levels", style], at + weapons + 0x21 + i, Kind::U8, 0, 8, 1, 1, 3);
            b.ranged(&["Slots", &slot, "Style experience", style], at + weapons + 0x28 + 4 * i, Kind::F32Int, 0, 99_999);
        }
    }
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let Some((first, len, _)) = shape(d) else { return };
    for at in (0..SLOTS).map(|n| first + n * len) {
        let end = at + len;
        if touched.iter().any(|t| (at..end).contains(t)) {
            let s = !sum(&d[at..end - 2]);
            d[end - 2..end].copy_from_slice(&s.to_le_bytes());
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_editions() {
        for len in [18_112, 18_068] {
            let mut d = vec![0; len];
            let (first, slot, weapons) = shape(&d).unwrap();
            assert!(!looks(&d));
            for (n, weapon) in [(0, 0x00), (2, 0x0B)] {
                let at = first + n * slot;
                d[at + 0x1B] = 5;
                d[at + weapons] = weapon;
                d[at + slot - 4] = 1;
                fix(&mut d, &[at]);
            }
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Slots/Slot 3/Character").and_then(|v| v.as_str()), Some("Vergil"));
            assert!(doc.view.pointer("/Slots/Slot 2").is_none() && doc.view.pointer("/Slots/Slot 3/Style levels").is_none());
            doc.set("/Slots/Slot 1/Red orbs", 50_000.into()).unwrap();
            doc.set("/Slots/Slot 1/Style levels/Royalguard", 3.into()).unwrap();
            doc.set("/Slots/Slot 1/Style experience/Royalguard", 99_999.into()).unwrap();
            assert!(doc.set("/Slots/Slot 1/Items/Gold orbs", 4.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(slots(&out).len(), 2);
            assert_eq!((out[first + weapons + 0x24], out[first + 2 * slot..] == d[first + 2 * slot..]), (2, true));
        }
    }
}
