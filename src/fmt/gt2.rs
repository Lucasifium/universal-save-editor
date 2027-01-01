//! Gran Turismo 2 for the PlayStation: four 8 KiB blocks. The sixty licence tests are records
//! of 0xA4 bytes from 0x1618 on, ten for each class, with the medal in the second byte. The
//! classes come in the order S, IA, IB, IC, A, B. The credits are at 0x7E88, and the word at 0x7E9C is the CRC-32 of everything before it.
//!
//! The places come from the published cheat list (almarsguides.com) and were worked out from
//! public saves.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::ps1::{is_save, opts, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Gran Turismo 2 save";

const BLOCKS: usize = 4;
const TESTS: usize = 0x1618;
const TEST: usize = 0xA4;
const CREDITS: usize = 0x7E88;
const CRC: usize = 0x7E9C;
/// In the order shown; the save keeps them the other way round.
const CLASSES: [&str; 6] = ["B", "A", "IC", "IB", "IA", "S"];

fn sum(d: &[u8]) -> [u8; 4] {
    super::crc32(&d[..CRC]).to_le_bytes()
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, BLOCKS) && title(d).starts_with("GT2") && d[CRC..CRC + 4] == sum(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Gran Turismo 2 save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Credits"], CREDITS, Kind::U32, 0, OPEN);
    let medals = opts(&[("-", 0), (crate::i18n::tx("Below bronze"), 1), ("Bronze", 2), ("Silver", 3), ("Gold", 4)]);
    for test in 0..10 {
        for (i, class) in CLASSES.iter().enumerate() {
            b.pick(&["Licenses", &format!("Test {}", test + 1), class], TESTS + ((CLASSES.len() - 1 - i) * 10 + test) * TEST + 1, Kind::U8, &medals);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    let v = sum(d);
    d[CRC..CRC + 4].copy_from_slice(&v);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_checksum() {
        let mut d = vec![0u8; 0x8000];
        d[..4].copy_from_slice(b"SC\x13\x04");
        for (i, c) in [0x8266u16, 0x8273, 0x8251].iter().enumerate() {
            d[4 + i * 2..6 + i * 2].copy_from_slice(&c.to_be_bytes());
        }
        d[TESTS + 1] = 4;
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Licenses/Test 1/S").unwrap(), "Gold");
        doc.set("/General/Credits", 5_000_000.into()).unwrap();
        doc.set("/Licenses/Test 10/S", "Silver".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        // The S class comes first in the save, so its tenth test is the tenth record.
        assert_eq!(out[TESTS + 9 * TEST + 1], 3);
        let mut bad = out;
        bad[0x700] ^= 1;
        assert!(!looks_like(&bad));
    }
}
