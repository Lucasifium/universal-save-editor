//! The Legend of Zelda: The Wind Waker (GameCube) `.gci` saves: three slots of 0x770 bytes from
//! 0x2040, each ending in a 64-bit sum (the sum of the bytes and the sum of their complements).
//! The three sit in a card block of 0x2000 bytes that ends in a sum of its own and is followed
//! by a second copy of itself.
//!
//! Layout after RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum};
use super::n64data::{add, ww};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Wind Waker save";
const SLOT: usize = 0x770;
const SIZE: usize = 98_368;
const BLOCK: usize = 0x2040;
const BLOCK_LEN: usize = 0x2000;

/// A card block's sum, kept in its last four bytes: its halfwords added up, then their complements.
fn block_sum(block: &[u8]) -> [u8; 4] {
    let words = block[..block.len() - 4].chunks_exact(2).map(|w| u16::from_be_bytes([w[0], w[1]]));
    let (a, b) = words.fold((0u16, 0u16), |(a, b), w| (a.wrapping_add(w), b.wrapping_add(!w)));
    let [a0, a1] = a.to_be_bytes();
    let [b0, b1] = b.to_be_bytes();
    [a0, a1, b0, b1]
}

/// After slots of the block at `at` changed: its sum is made again, and the same slots (the byte
/// ranges `slots`) are written into the copy that follows it, when that copy's own sum holds.
pub(super) fn seal_block(d: &mut [u8], at: usize, slots: &[std::ops::Range<usize>]) {
    let end = at + BLOCK_LEN;
    let copy = d[end - 4 + BLOCK_LEN..end + BLOCK_LEN] == block_sum(&d[end..end + BLOCK_LEN]);
    let v = block_sum(&d[at..end]);
    d[end - 4..end].copy_from_slice(&v);
    if copy {
        for r in slots {
            d.copy_within(r.clone(), r.start + BLOCK_LEN);
        }
        let v = block_sum(&d[end..end + BLOCK_LEN]);
        d[end + BLOCK_LEN - 4..end + BLOCK_LEN].copy_from_slice(&v);
    }
}

fn sum(d: &[u8], k: usize) -> [u8; 8] {
    let seg = &d[0x2048 + k * SLOT..0x27b0 + k * SLOT];
    let high = seg.iter().fold(0u32, |a, &b| a.wrapping_add(u32::from(b)));
    let low = seg.iter().fold(0u32, |a, &b| a.wrapping_add(!u32::from(b)));
    let mut o = [0u8; 8];
    o[..4].copy_from_slice(&high.to_be_bytes());
    o[4..].copy_from_slice(&low.to_be_bytes());
    o
}

fn good(d: &[u8], k: usize) -> bool {
    d[0x27b0 + k * SLOT..0x27b8 + k * SLOT] == sum(d, k)
}

fn used(d: &[u8], k: usize) -> bool {
    d[0x219f + k * SLOT] != 0
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && matches!(&d[..4], b"GZLE" | b"GZLP" | b"GZLJ") && (0..3).any(|k| used(d, k) && good(d, k))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Wind Waker save").into());
    }
    let mut b = Builder::new(d);
    for k in (0..3).filter(|&k| used(d, k) && good(d, k)) {
        add(&mut b, &[&format!("Slot {}", k + 1)], k * SLOT, ww::SLOT);
    }
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tx("Close the emulator first. Health is in quarter hearts, so 12 is three hearts. Changing the sword, shield or bracelets also sets the matching equipped flag. Each edited slot's sum is made again.")))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let mut changed = Vec::new();
    for k in 0..3 {
        let (lo, hi) = (0x2048 + k * SLOT, 0x27b0 + k * SLOT);
        if !touched.iter().any(|&t| t >= lo && t < hi) {
            continue;
        }
        let at = |o: usize| o + k * SLOT;
        if touched.iter().any(|&t| t == at(0x2056)) {
            d[at(0x20fa)] = match d[at(0x2056)] {
                0x38 => 1,
                0x39 => 3,
                0x3a => 7,
                0x3e => 0xf,
                _ => 0,
            };
        }
        if touched.iter().any(|&t| t == at(0x2057)) {
            d[at(0x20fb)] = match d[at(0x2057)] {
                0x3b => 1,
                0x3c => 3,
                _ => 0,
            };
        }
        if touched.iter().any(|&t| t == at(0x2058)) {
            d[at(0x20fc)] = u8::from(d[at(0x2058)] == 0x28);
        }
        let v = sum(d, k);
        d[hi..hi + 8].copy_from_slice(&v);
        changed.push(lo..hi + 8);
    }
    if !changed.is_empty() {
        seal_block(d, BLOCK, &changed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_a_slot_and_its_sum() {
        let mut d = vec![0u8; SIZE];
        d[..6].copy_from_slice(b"GZLE01");
        d[0x219f + SLOT] = 1;
        d[0x2056 + SLOT] = 0xff;
        let v = sum(&d, 1);
        d[0x27b0 + SLOT..0x27b8 + SLOT].copy_from_slice(&v);
        let v = block_sum(&d[BLOCK..BLOCK + BLOCK_LEN]);
        d[BLOCK + BLOCK_LEN - 4..BLOCK + BLOCK_LEN].copy_from_slice(&v);
        d.copy_within(BLOCK..BLOCK + BLOCK_LEN, BLOCK + BLOCK_LEN);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slot 2/Inventory/Equipment/Sword", "Master Sword".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x2056 + SLOT], 0x39);
        assert_eq!(out[0x20fa + SLOT], 3);
        assert!(good(&out, 1));
        let (block, copy) = out[BLOCK..BLOCK + 2 * BLOCK_LEN].split_at(BLOCK_LEN);
        assert_eq!(block, copy);
        assert_eq!(block[BLOCK_LEN - 4..], block_sum(block));
    }
}
