//! Silent Hill 3 saves of the PlayStation 2.
//!
//! The file has the settings first and then 40 slots of 0x1800 bytes from 0x800. A slot opens with
//! 0x40 bytes of its own: where the data starts at 8, how long it is at 12 and a checksum at 16.
//! The data is scrambled word by word: each is combined (XOR) with the scrambled word before it,
//! turned left by 5 bits, plus a fixed number. The first one goes by the last word, which is
//! always 0. The checksum is the sum of every word of the slot with the data plain and the
//! checksum itself 0, doubled, plus 1.
//!
//! The scrambling, the checksum and what the parts of the data are follow silent-hill-3-decomp
//! (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::{le16, le32, put32};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Silent Hill 3 (PlayStation 2) save";

const LEN: usize = 0x3C800;
const FIRST: usize = 0x800;
const SLOT: usize = 0x1800;
const SLOTS: usize = 40;
const HEAD: usize = 0x40;
const DATA: usize = 0x1520;
const SUM: usize = 0x10;
const MIX: u32 = 0xA493_C5D6;

/// Which items are carried, one bit each; how many of items 9 to 21 there are.
const OWNED: usize = HEAD + 0x14A0;
const COUNTS: usize = HEAD + 0x14C0;
const HEALTH: usize = HEAD + 0xEEC;

/// Weapons that hold ammunition: item number and what they take at most.
const LOADED: [(&str, usize, i64); 4] = [("Stun gun battery loaded", 9, 4), ("Handgun bullets loaded", 10, 10), ("Shotgun shells loaded", 11, 6), ("Submachine gun bullets loaded", 12, 32)];
/// The game stops counting these at 999.
const SUPPLIES: [(&str, usize); 8] = [
    ("Stun gun batteries", 14),
    ("Handgun bullets", 15),
    ("Shotgun shells", 16),
    ("Submachine gun bullets", 17),
    ("Health drinks", 18),
    ("First aid kits", 19),
    ("Ampoules", 20),
    ("Beef jerky", 21),
];

fn count_at(item: usize) -> usize {
    COUNTS + 2 * (item - 9)
}

fn key(before: u32) -> u32 {
    before.rotate_left(5).wrapping_add(MIX)
}

fn unscramble(data: &mut [u8]) {
    let mut before = 0;
    for w in data.chunks_exact_mut(4) {
        let kept = le32(w, 0);
        put32(w, 0, kept ^ key(before));
        before = kept;
    }
}

fn scramble(data: &mut [u8]) {
    let mut before = 0;
    for w in data.chunks_exact_mut(4) {
        before = le32(w, 0) ^ key(before);
        put32(w, 0, before);
    }
}

/// The checksum of a slot with its data plain.
fn sum(slot: &[u8]) -> u32 {
    let all = slot[..HEAD + DATA].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(le32(w, 0)));
    all.wrapping_sub(le32(slot, SUM)) << 1 | 1
}

/// The slots in use, each with where it starts and its bytes with the data plain.
fn slots(d: &[u8]) -> Vec<(usize, usize, Vec<u8>)> {
    if d.len() != LEN {
        return vec![];
    }
    let read = |i: usize| {
        let at = FIRST + i * SLOT;
        let mut s = d[at..at + SLOT].to_vec();
        if le32(&s, 8) != HEAD as u32 || le32(&s, 12) != DATA as u32 {
            return None;
        }
        unscramble(&mut s[HEAD..HEAD + DATA]);
        let good = le32(&s, SUM) == sum(&s) && le32(&s, HEAD + DATA - 4) == 0 && s[HEAD..HEAD + 4] == [4, 1, 7, 1];
        good.then_some((i, at, s))
    };
    (0..SLOTS).filter_map(read).collect()
}

fn plain(d: &[u8]) -> (Vec<usize>, Vec<u8>) {
    let mut out = d.to_vec();
    let slots = slots(d);
    for (_, at, s) in &slots {
        out[*at..at + SLOT].copy_from_slice(s);
    }
    (slots.iter().map(|s| s.1).collect(), out)
}

fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let (starts, old) = plain(file);
    let mut out = new.to_vec();
    for at in starts {
        let s = &mut out[at..at + SLOT];
        // What there is some of is carried, and what ran out is not.
        let mut owned = le32(s, OWNED);
        for (_, item) in SUPPLIES {
            let n = le16(s, count_at(item));
            if n != le16(&old[at..], count_at(item)) {
                owned = if n > 0 { owned | 1 << item } else { owned & !(1 << item) };
            }
        }
        put32(s, OWNED, owned);
        let new = sum(s);
        put32(s, SUM, new);
        scramble(&mut s[HEAD..HEAD + DATA]);
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    !slots(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let used = slots(d);
    if used.is_empty() {
        return Err("no slot in use".into());
    }
    let whole = plain(d).1;
    let mut b = Builder::new(&whole);
    b.inside(d, put);
    b.info(&["Info", "Slots in use"], used.len());
    for (i, at, s) in &used {
        let slot = format!("Slot {}", i + 1);
        let most = f32::from_le_bytes([s[HEALTH + 4], s[HEALTH + 5], s[HEALTH + 6], s[HEALTH + 7]]);
        if (1.0..=1000.0).contains(&most) {
            b.ranged(&["Health and weapons", &slot, "Health"], at + HEALTH, Kind::F32, 1, most as i64);
        }
        for (name, item, most) in LOADED {
            if le32(s, OWNED) >> item & 1 == 1 {
                b.ranged(&["Health and weapons", &slot, name], at + count_at(item), Kind::U16, 0, most);
            }
        }
        for (name, item) in SUPPLIES {
            b.ranged(&["Supplies", &slot, name], at + count_at(item), Kind::U16, 0, 999);
        }
        for (name, off) in [("Times saved", 0x14), ("Times continued", 0x16), ("Items picked up", 0x18), ("Enemies defeated by shooting", 0x1A), ("Enemies defeated by fighting", 0x1C)] {
            b.ranged(&["Record", &slot, name], at + HEAD + off, Kind::U16, 0, 9999);
        }
        // The highest in public saves.
        for (name, off, most) in [("Play time (seconds)", 0x24, 23_264), ("Total damage", 0x30, 2594)] {
            b.ranged(&["Record", &slot, name], at + HEAD + off, Kind::F32, 0, most);
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up save with one slot in use.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; LEN];
    let s = &mut d[FIRST..FIRST + SLOT];
    for (at, v) in [(4, 0x34), (8, HEAD as u32), (12, DATA as u32), (OWNED, 1 << 10 | 1 << 15)] {
        put32(s, at, v);
    }
    s[HEAD..HEAD + 4].copy_from_slice(&[4, 1, 7, 1]);
    put32(s, HEALTH, 79f32.to_bits());
    put32(s, HEALTH + 4, 100f32.to_bits());
    (s[count_at(10)], s[count_at(15)]) = (7, 40);
    let new = sum(s);
    put32(s, SUM, new);
    scramble(&mut s[HEAD..HEAD + DATA]);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_edits_a_slot() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let loaded = &doc.view["Health and weapons"]["Slot 1"];
        assert_eq!((&loaded["Handgun bullets loaded"], &doc.view["Supplies"]["Slot 1"]["Handgun bullets"]), (&7.into(), &40.into()));
        assert!(loaded.get("Shotgun shells loaded").is_none() && doc.view["Supplies"].get("Slot 2").is_none());
        doc.set("/Supplies/Slot 1/Ampoules", 9.into()).unwrap();
        doc.set("/Supplies/Slot 1/Handgun bullets", 0.into()).unwrap();
        assert!(doc.set("/Supplies/Slot 1/Ampoules", 1000.into()).is_err());
        let new = doc.to_bytes().unwrap();
        let (_, _, s) = slots(&new).remove(0);
        // The ampoules are carried now and the bullets are gone.
        assert_eq!((le32(&s, OWNED), le16(&s, count_at(20)), le16(&s, count_at(15))), (1 << 10 | 1 << 20, 9, 0));
        let mut bad = new;
        bad[FIRST + 0x100] ^= 1;
        assert!(!looks(&bad));
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("Silent Hill 3", &sample(), 40);
    }
}
