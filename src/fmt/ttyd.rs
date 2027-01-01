//! Paper Mario: The Thousand-Year Door (GameCube) `.gci` saves (139,328 bytes): a 0x2040-byte
//! header and four slots of 0x4000 bytes. A slot holds big-endian values; two 32-bit checks sit
//! at 0x16038 (sum of the bytes 0x12040..0x146a0) and 0x1603c (its complement), plus the slot's
//! own offset. A slot that was never used has an empty file name.
//!
//! Offsets follow the MIT-licensed save editor in RyudoSynbios/game-tools-collection (see
//! THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Paper Mario: The Thousand-Year Door save";
const SLOT: usize = 0x4000;
const LEN: usize = 0x22040;
const FROM: usize = 0x12040;
const TO: usize = 0x146a0;
const SUM_AT: usize = 0x16038;

fn sum(d: &[u8], n: usize) -> u32 {
    d[FROM + n * SLOT..TO + n * SLOT].iter().fold(0u32, |a, &b| a.wrapping_add(u32::from(b)))
}

fn used(d: &[u8], n: usize) -> bool {
    let s = n * SLOT;
    let at = SUM_AT + s;
    let (a, b) = (u32::from_be_bytes(d[at..at + 4].try_into().unwrap_or([0; 4])), u32::from_be_bytes(d[at + 4..at + 8].try_into().unwrap_or([0; 4])));
    a == sum(d, n) && b == !a && d[0x13204 + s] != 0
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && d.starts_with(b"G8M") && (0..4).any(|n| used(d, n))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Paper Mario: The Thousand-Year Door save").into());
    }
    let mut b = Builder::new(d);
    b.big_endian = true;
    let mut found = 0;
    for n in 0..4 {
        if !used(d, n) {
            continue;
        }
        found += 1;
        let s = n * SLOT;
        let slot = ["Slot 1", "Slot 2", "Slot 3", "Slot 4"][n];
        let name: String = d[0x13204 + s..0x13204 + s + 8].iter().take_while(|&&c| c != 0).map(|&c| if (0x20..0x7f).contains(&c) { c as char } else { '?' }).collect();
        b.info(&[slot, "Name"], name);
        for (key, at, hi) in [
            ("Coins", 0x13498, 999),
            ("Shine Sprites", 0x134bc, 42),
            ("Star Pieces", 0x134ba, 100),
            ("Level", 0x134aa, 99),
            ("Star Points", 0x134b6, 99),
            ("HP", 0x13490, 200),
            ("FP", 0x13494, 200),
            ("BP", 0x134b2, 99),
            ("Max BP", 0x134b4, 99),
            ("Star Power", 0x1349a, 800),
            ("Star Power (max)", 0x1349c, 800),
        ] {
            // Free BP is a signed count: it goes below zero when badges cost more than Max BP.
            let kind = if key == "BP" { Kind::I16 } else { Kind::U16 };
            b.ranged(&[slot, "Mario", key], s + at, kind, 0, hi);
        }
        // The game adds the badges' bonus to a base figure kept further on, so the base moves
        // with the maximum and the bonus stays as it is.
        let word = |at: usize| i64::from(u16::from_be_bytes([d[s + at], d[s + at + 1]]));
        for (key, at, base, least) in [("Max HP", 0x13492, 0x134ae, 1), ("Max FP", 0x13496, 0x134b0, 0)] {
            let bonus = word(at) - word(base);
            b.ranged(&[slot, "Mario", key], s + at, Kind::U16, bonus.max(least), 200.max(word(at)));
            b.mirror_less(&[slot, "Mario", key], s + base, bonus);
        }
    }
    b.info(&["Info", "Slots in use"], found);
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tx("Close the emulator first. Any sum or check the game keeps is made again when you save; whatever this screen does not show is left as it is.")))
}

fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    let mut done = [false; 4];
    for &at in touched {
        let n = at.saturating_sub(FROM) / SLOT;
        if n < 4 && !done[n] {
            done[n] = true;
            let s = sum(d, n);
            let at = SUM_AT + n * SLOT;
            d[at..at + 4].copy_from_slice(&s.to_be_bytes());
            d[at + 4..at + 8].copy_from_slice(&(!s).to_be_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[..6].copy_from_slice(b"G8ME01");
        for n in [0, 2] {
            let s = n * SLOT;
            d[0x13204 + s..0x13204 + s + 4].copy_from_slice(b"PASS");
            d[0x13498 + s..0x1349a + s].copy_from_slice(&100u16.to_be_bytes());
            // Max HP 15 with an HP Plus on: base 10.
            d[0x13493 + s] = 15;
            d[0x134af + s] = 10;
        }
        let f = |d: &mut Vec<u8>| {
            let all: Vec<usize> = (0..4).map(|n| FROM + n * SLOT).collect();
            fix(d, &all);
        };
        f(&mut d);
        d
    }

    #[test]
    fn edits_coins_and_remakes_the_sums() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Slot 2").is_none());
        assert_eq!(doc.view.pointer("/Slot 3/Mario/Coins").unwrap(), 100);
        assert!(doc.set("/Slot 3/Mario/Coins", 1000.into()).is_err());
        doc.set("/Slot 3/Mario/Coins", 999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u16::from_be_bytes([out[0x13498 + 2 * SLOT], out[0x13499 + 2 * SLOT]]), 999);
        assert!(used(&out, 2));
        assert!(doc.set("/Slot 3/Mario/Max HP", 4.into()).is_err());
        doc.set("/Slot 3/Mario/Max HP", 50.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[0x13493 + 2 * SLOT], out[0x134af + 2 * SLOT]), (50, 45));
        assert_eq!(&out[..2 * SLOT], &d[..2 * SLOT]);
    }

    #[test]
    fn free_bp_below_zero_reads_as_such() {
        let mut d = sample();
        d[0x134b2..0x134b4].copy_from_slice(&(-101i16).to_be_bytes());
        fix(&mut d, &[FROM]);
        assert_eq!(parse(&d).unwrap().view.pointer("/Slot 1/Mario/BP").unwrap(), -101);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
