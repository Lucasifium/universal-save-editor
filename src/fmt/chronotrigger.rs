//! Chrono Trigger (SNES) battery saves (`.srm` / `.sav`, 8 KiB): three slots of 0xa00 bytes.
//! Gold, play time and the formation are at 0x5e0-0x5e7, seven 0x50-byte character records start
//! at 0x200. Each slot's 16-bit sum (words added from the end, folded at 0xffff) is kept at
//! 0x1ff0 + 2 * slot; 1b e4 marks the file's tail at 0x1ff8.
//!
//! Layout and item names follow the MIT-licensed save editor in
//! RyudoSynbios/game-tools-collection (see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::sync::OnceLock;

pub const KIND: &str = "Chrono Trigger (SNES) save";
pub(crate) const SLOT: usize = 0xa00;
const CHARS: [&str; 7] = ["Crono", "Marle", "Lucca", "Robo", "Frog", "Ayla", "Magus"];

fn items() -> &'static Vec<(u64, u64, String)> {
    static N: OnceLock<Vec<(u64, u64, String)>> = OnceLock::new();
    N.get_or_init(|| {
        include_str!("data/ct_snes.txt")
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, ':');
                Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.to_string()))
            })
            .collect()
    })
}

pub(crate) fn sum(d: &[u8], s: usize) -> u16 {
    let mut c: u32 = 0;
    for i in (s..s + SLOT).step_by(2).rev() {
        c %= 0xffff;
        c += u16::from_le_bytes([d[i], d[i + 1]]) as u32;
    }
    c as u16
}

fn stored(d: &[u8], n: usize) -> u16 {
    u16::from_le_bytes([d[0x1ff0 + 2 * n], d[0x1ff1 + 2 * n]])
}

pub(crate) fn valid(d: &[u8], n: usize) -> bool {
    stored(d, n) != 0 && sum(d, n * SLOT) == stored(d, n)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == 0x2000 && [0x1ff8, 0x1ffa, 0x1ffc].iter().any(|&o| d[o] == 0x1b && d[o + 1] == 0xe4) && (0..3).any(|n| valid(d, n))
}

/// Every item of the bag, and an empty place.
pub(crate) fn item_choices() -> Vec<(String, u64)> {
    std::iter::once(("(empty)".to_string(), 0)).chain(items().iter().map(|(i, _, n)| (n.clone(), *i))).collect()
}

/// The fields of the slot that starts at `s`, under `at`.
pub(crate) fn slot_fields(b: &mut Builder, d: &[u8], s: usize, at: &[&str]) {
    let it = items();
    let pick_of = |kinds: &[u64]| -> Vec<(String, u64)> {
        std::iter::once(("(none)".to_string(), 0u64)).chain(it.iter().filter(|(_, k, _)| kinds.contains(k)).map(|(i, _, n)| (n.clone(), *i))).collect()
    };
    let weapons = pick_of(&[0, 1, 2, 3, 4, 5, 6]);
    let armors = pick_of(&[7]);
    let helmets = pick_of(&[8]);
    let accessories = pick_of(&[9]);
    b.bits(&[at, &["Game", "Gold"]].concat(), s + 0x5e0, Kind::U32, 0, 24, 0, 0, 9_999_999);
    b.ranged(&[at, &["Game", "Silver points"]].concat(), s + 0x655, Kind::U8, 0, 200);
    for c in 0..7 {
        let r = s + 0x200 + c * 0x50;
        let who = d[r] as usize;
        let mut key = CHARS.get(who).map_or(format!("Character {}", c + 1), |s| s.to_string());
        if (0..c).any(|e| d[s + 0x200 + e * 0x50] as usize == who) {
            key = format!("{key} #{}", c + 1);
        }
        let p = |col| [at, &["Party", &key, col]].concat();
        b.bits(&p("Experience"), r + 0x13, Kind::U32, 0, 24, 0, 0, 9_999_999);
        b.bits(&p("Tech points"), r + 0x16, Kind::U32, 0, 24, 0, 0, 9_999_999);
        // The game counts these two down and gives the level or the tech when one runs out; the totals above are only shown.
        for (col, off) in [("Experience to next level", 0x2b), ("Tech points to next tech", 0x2d)] {
            let now = i64::from(u16::from_le_bytes([d[r + off], d[r + off + 1]]));
            b.ranged(&p(col), r + off, Kind::U16, now.min(1), 0xffff);
        }
        b.ranged(&p("HP"), r + 0x3, Kind::U16, 0, 999);
        // The figure at 0x3f is the base at 0x05 plus what the accessory adds, so both move together.
        let bonus = i64::from(u16::from_le_bytes([d[r + 0x3f], d[r + 0x40]])) - i64::from(u16::from_le_bytes([d[r + 0x5], d[r + 0x6]]));
        b.ranged(&p("Max HP"), r + 0x3f, Kind::U16, (bonus + 1).max(1), (bonus + 999).min(999));
        b.mirror_less(&p("Max HP"), r + 0x5, bonus);
        b.ranged(&p("MP"), r + 0x7, Kind::U16, 0, 99);
        b.ranged(&p("Max MP"), r + 0x9, Kind::U16, 0, 99);
        // Each figure is kept three times: the part that tabs added (0x2f on), the figure itself, and the
        // figure with what the equipment adds (0x36 on). All three move by the same amount.
        for (n, (col, off, tabs)) in [("Power", 0xb, 0x2f), ("Stamina", 0xc, 0x30), ("Speed", 0xd, 0x31), ("Magic", 0xe, 0x34), ("Hit", 0xf, 0x32), ("Evade", 0x10, 0x33), ("Magic defense", 0x11, 0x35)].into_iter().enumerate() {
            let now = i64::from(d[r + off]);
            let (grown, worn) = (now - i64::from(d[r + tabs]), now - i64::from(d[r + 0x36 + n]));
            let (lo, hi) = (grown.max(worn).max(0), (99 + grown.min(worn)).min(99));
            if (lo..=hi).contains(&now) {
                b.ranged(&p(col), r + off, Kind::U8, lo, hi);
                b.mirror_less(&p(col), r + tabs, grown);
                b.mirror_less(&p(col), r + 0x36 + n, worn);
            } else {
                b.ranged(&p(col), r + off, Kind::U8, 0, 99);
            }
        }
        for (col, off, names) in [("Weapon", 0x29, &weapons), ("Helmet", 0x27, &helmets), ("Armor", 0x28, &armors), ("Accessory", 0x2a, &accessories)] {
            b.pick(&[at, &["Equipment", &key, col]].concat(), r + off, Kind::U8, names);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Chrono Trigger (SNES) save").into());
    }
    let mut b = Builder::new(d);
    let mut found = 0;
    for (n, slot) in ["Slot 1", "Slot 2", "Slot 3"].into_iter().enumerate() {
        if valid(d, n) {
            found += 1;
            slot_fields(&mut b, d, n * SLOT, &[slot]);
        }
    }
    b.info(&["Info", "Slots in use"], found);
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first. A level comes when Experience to next level runs out, not from the experience total; each slot's sum is rewritten on save.")))
}

fn fix(d: &mut Vec<u8>) {
    for n in 0..3 {
        if stored(d, n) != 0 {
            let v = sum(d, n * SLOT);
            d[0x1ff0 + 2 * n..0x1ff2 + 2 * n].copy_from_slice(&v.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_hp_keeps_the_accessory_bonus() {
        let mut d = vec![0u8; 0x2000];
        d[0x1ffa] = 0x1b;
        d[0x1ffb] = 0xe4;
        for c in 0..7 {
            d[0x200 + c * 0x50] = c as u8;
        }
        d[0x205..0x207].copy_from_slice(&646u16.to_le_bytes());
        d[0x23f..0x241].copy_from_slice(&969u16.to_le_bytes());
        d[0x1ff0] = 1;
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 1/Party/Crono/Max HP", 323.into()).unwrap_err();
        doc.set("/Slot 1/Party/Crono/Max HP", 500.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((&out[0x23f..0x241], &out[0x205..0x207]), (&500u16.to_le_bytes()[..], &177u16.to_le_bytes()[..]));
    }

    #[test]
    fn edits_gold_and_character() {
        let mut d = vec![0u8; 0x2000];
        d[0x1ffa] = 0x1b;
        d[0x1ffb] = 0xe4;
        d[0x5e0] = 100;
        for c in 0..7 {
            d[0x200 + c * 0x50] = c as u8;
        }
        let robo = 0x200 + 3 * 0x50;
        (d[robo + 0xb], d[robo + 0x2f], d[robo + 0x36]) = (20, 3, 22);
        d[0x2a0 + 0x2b] = 200;
        d[0x1ff0] = 1;
        fix(&mut d);
        assert!(valid(&d, 0));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 1/Game/Gold", 99_999.into()).unwrap();
        doc.set("/Slot 1/Party/Crono/Tech points", 1234.into()).unwrap();
        doc.set("/Slot 1/Party/Marle/Max HP", 500.into()).unwrap();
        doc.set("/Slot 1/Party/Lucca/Experience to next level", 1.into()).unwrap();
        // Power 20, of which tabs gave 3, and 22 with the glove on: below 17 the tabs would go under nothing.
        doc.set("/Slot 1/Party/Robo/Power", 16.into()).unwrap_err();
        doc.set("/Slot 1/Party/Robo/Power", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let robo = 0x200 + 3 * 0x50;
        assert_eq!((out[robo + 0xb], out[robo + 0x2f], out[robo + 0x36]), (50, 33, 52));
        assert_eq!(&out[0x2a0 + 0x2b..0x2a0 + 0x2d], &[1, 0]);
        assert_eq!(&out[0x5e0..0x5e3], &[0x9f, 0x86, 0x01]);
        assert_eq!(&out[0x216..0x219], &[0xd2, 0x04, 0x00]);
        // Max HP and the base under it.
        assert_eq!((&out[0x28f..0x291], &out[0x255..0x257]), (&[0xf4, 0x01][..], &[0xf4, 0x01][..]));
        assert!(valid(&out, 0));
    }
}
