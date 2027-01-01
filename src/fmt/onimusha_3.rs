//! Onimusha 3: Demon Siege for the PlayStation 2: a header of 0x250 bytes, ten slots of 0x3430
//! bytes and a list of what the slots hold. The header and every slot end in two u32s: the sum of
//! the bytes before them, then all u32s before them combined (XOR). An empty slot is all zeros.
//!
//! In a slot the souls earned so far are a u32 at 0x3b0, the souls to spend one at 0x3b4. The
//! things carried are records of 8 bytes, each at the place of its id: the id (u16), who has it
//! (0x8801 and up, one bit for each hero) and one byte for the count of each hero. The first hero
//! is Samanosuke. A record is all zeros until the item is found.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Onimusha 3 save";

const SIZE: usize = 0x20E30;
const HEAD: usize = 0x250;
const SLOT: usize = 0x3430;
const SLOTS: usize = 10;
const SOULS: usize = 0x3B4;
const SWORD: usize = 0x29A0;
const FIRST: u16 = 0xF0;

const ITEMS: [(u16, &str); 23] = [
    (0xFA, "Normal arrows"),
    (0xFB, "Flame arrows"),
    (0xFC, "Ice arrows"),
    (0xFD, "Electric arrows"),
    (0xFE, "Soul arrows"),
    (0x160, "Herb"),
    (0x161, "Salve"),
    (0x162, "Medicine"),
    (0x163, "First-aid kit"),
    (0x164, "Secret medicine"),
    (0x165, "Oni medicine level 1"),
    (0x166, "Oni medicine level 2"),
    (0x167, "Oni medicine level 3"),
    (0x168, "Ultra medicine"),
    (0x169, "Wood charm"),
    (0x16A, "Statue charm"),
    (0x16B, "Power jewel"),
    (0x16C, "Oni jewel"),
    (0x170, "Red orb"),
    (0x171, "Blue orb"),
    (0x172, "Green orb"),
    (0x173, "Purple orb"),
    (0x177, "Anti-dark charm"),
];

/// The two u32s that end a block.
fn sums(block: &[u8]) -> [u8; 8] {
    let data = &block[..block.len() - 8];
    let sum = data.iter().fold(0u32, |s, b| s.wrapping_add(u32::from(*b)));
    let mix = data.chunks_exact(4).fold(0, |x, w| x ^ u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    let mut out = [0; 8];
    out[..4].copy_from_slice(&sum.to_le_bytes());
    out[4..].copy_from_slice(&mix.to_le_bytes());
    out
}

fn good(block: &[u8]) -> bool {
    block.ends_with(&sums(block))
}

/// The slots in use, by number.
fn slots(d: &[u8]) -> Vec<usize> {
    if d.len() != SIZE || !good(&d[..HEAD]) {
        return vec![];
    }
    let used = |s: &usize| {
        let b = &d[HEAD + s * SLOT..][..SLOT];
        b[SWORD..SWORD + 2] == FIRST.to_le_bytes() && good(b)
    };
    (0..SLOTS).filter(used).collect()
}

pub fn looks_like(d: &[u8]) -> bool {
    !slots(d).is_empty()
}

/// Only the slots that were good before the edit are made good again.
fn fix(d: &mut Vec<u8>, old: &[u8]) {
    for s in slots(old) {
        if let Some(b) = d.get_mut(HEAD + s * SLOT..HEAD + (s + 1) * SLOT) {
            let new = sums(b);
            b[SLOT - 8..].copy_from_slice(&new);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let used = slots(d);
    if used.is_empty() {
        return Err(problem!(OtherFile, "not an Onimusha 3 save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Slots in use"], used.len());
    for s in used {
        let slot = format!("Slot {}", s + 1);
        let at = HEAD + s * SLOT;
        // 99,999 is the most seen in a real save.
        b.ranged(&[&slot, "Souls"], at + SOULS, Kind::U32, 0, 99_999);
        for (id, name) in &ITEMS {
            let rec = at + SWORD + usize::from(id - FIRST) * 8;
            // Only what Samanosuke has found: his bit is the lowest.
            if d[rec..rec + 2] == id.to_le_bytes() && d[rec + 2] & 1 == 1 {
                b.ranged(&[&slot, "Items", name], rec + 4, Kind::U8, 0, 99);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)).with_note(crate::i18n::tx("Close the emulator first. Each slot's sum is rewritten on save.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[0x20] = 7;
        let head = sums(&d[..HEAD]);
        d[HEAD - 8..HEAD].copy_from_slice(&head);
        for s in [0, 3] {
            let b = &mut d[HEAD + s * SLOT..][..SLOT];
            b[SOULS] = 200;
            for (id, flags, count) in [(0xF0u16, 1, 255), (0xFA, 1, 12), (0x160, 7, 5), (0x161, 2, 0)] {
                let r = &mut b[SWORD + usize::from(id - FIRST) * 8..];
                r[..2].copy_from_slice(&id.to_le_bytes());
                r[2..6].copy_from_slice(&[flags, 0x88, count, 3]);
            }
            let sum = sums(b);
            b[SLOT - 8..].copy_from_slice(&sum);
        }
        d
    }

    #[test]
    fn edits_one_slot() {
        let d = made();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/Slot 4/Souls").unwrap(), 200);
        // The salve belongs to another hero.
        assert!(t.view.pointer("/Slot 4/Items/Salve").is_none());
        t.set("/Slot 4/Items/Herb", 99.into()).unwrap();
        t.set("/Slot 4/Souls", 99_999.into()).unwrap();
        assert!(t.set("/Slot 4/Items/Normal arrows", 100.into()).is_err());
        let new = t.to_bytes().unwrap();
        assert_eq!(new[..HEAD + SLOT], d[..HEAD + SLOT]);
        let again = parse(&new).unwrap();
        assert_eq!(again.view.pointer("/Slot 4/Items/Herb").unwrap(), 99);
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = made();
        d[0x20] ^= 1;
        assert!(!looks_like(&d) && !looks_like(&vec![0; SIZE]) && !looks_like(&[]));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("game.dat", &made(), 10);
    }
}
