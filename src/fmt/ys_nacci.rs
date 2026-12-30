//! Ys VI: The Ark of Napishtim (`ys6_NN.nacci`) and Ys Origin (`yso_NN.bin`): the same two hidden
//! blocks as in The Oath in Felghana (see `ysf`), at other places. The places of the blocks, seeds
//! and checksums are from Luigi Auriemma's `ysnacci` (GPL-2.0-or-later).

use super::bytes::{le32, put32};
use super::crc32;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::ysf::{nacci, text};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND_VI: &str = "Ys VI save";
pub const KIND_ORIGIN: &str = "Ys Origin save";

/// Where a game keeps the parts of its cipher.
struct Places {
    /// The file's first letters, and the length it writes at 8.
    magic: &'static [u8; 4],
    size: usize,
    /// The first block's seed and checksum (over its first 0x30 bytes).
    seed: usize,
    crc: usize,
    /// The second block's start; its seed and checksum lie 16 and 12 bytes before it.
    second: usize,
}

const FIRST: usize = 0x30;
const VI: Places = Places { magic: b"Ys6\0", size: 2388, seed: 0xC, crc: 0x10, second: 0xB4 };
/// The Switch version adds four zeros after this many bytes.
const ORIGIN: Places = Places { magic: b"YsO\0", size: 8136, seed: 0x10, crc: 0xC, second: 0xD0 };

impl Places {
    fn unpack(&self, d: &[u8]) -> Option<Vec<u8>> {
        let tail = d.get(self.size..)?;
        if !d.starts_with(self.magic) || le32(d, 8) as usize != self.size || tail.len() > 4 || tail.iter().any(|&b| b != 0) {
            return None;
        }
        if crc32(&d[FIRST..FIRST + 0x30]) != le32(d, self.crc) {
            return None;
        }
        let mut p = d.to_vec();
        nacci(&mut p[FIRST..self.second], le32(d, self.seed), false);
        if crc32(&d[self.second..self.size]) != le32(&p, self.second - 12) {
            return None;
        }
        let seed = le32(&p, self.second - 16);
        nacci(&mut p[self.second..self.size], seed, false);
        Some(p)
    }

    fn pack(&self, p: &mut [u8]) {
        let seed = le32(p, self.second - 16);
        nacci(&mut p[self.second..self.size], seed, true);
        let crc = crc32(&p[self.second..self.size]);
        put32(p, self.second - 12, crc);
        let seed = le32(p, self.seed);
        nacci(&mut p[FIRST..self.second], seed, true);
        let crc = crc32(&p[FIRST..FIRST + 0x30]);
        put32(p, self.crc, crc);
    }
}

/// Ys VI keeps the most HP twice in the second block: a base at 0x284, and at 0x254 the one in use, which is the
/// base times what the equipment gives (0x1B8: 1.0, 1.1 or 1.6). After a change the base is set to match, so the
/// game arrives at the same number when it works the product out again.
fn settle_base(p: &mut [u8]) {
    let at = |p: &[u8], at: usize| f32::from_bits(le32(p, at));
    let (times, most, base) = (at(p, 0x1B8), at(p, 0x254), at(p, 0x284));
    if !(times.is_finite() && times > 0.0 && base > 0.0 && most > 0.0) || (base * times - most).abs() < 0.05 {
        return;
    }
    // The smallest base that doesn't fall short once multiplied.
    let mut base = most / times;
    while base * times < most {
        base = f32::from_bits(base.to_bits() + 1);
    }
    put32(p, 0x284, base.to_bits());
}

fn note() -> String {
    tx("Close the game and turn off Steam cloud saves first. The game's two checksums are rewritten.").to_string()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if let Some(p) = VI.unpack(d) {
        let mut b = Builder::new(&p);
        b.info(&["Adol", "Level"], le32(&p, 0x34));
        // The load menu shows whole numbers; the game itself plays on with decimals.
        b.ranged(&["Adol", "HP"], 0x38, Kind::U32, 1, OPEN);
        b.mirror_as(&["Adol", "HP"], 0x250, Kind::F32Int);
        b.ranged(&["Adol", "Max HP"], 0x3C, Kind::U32, 1, OPEN);
        b.mirror_as(&["Adol", "Max HP"], 0x254, Kind::F32Int);
        b.info(&["Adol", "Experience"], le32(&p, 0x40));
        b.ranged(&["Adol", "Gold"], 0x44, Kind::U32, 0, OPEN);
        b.mirror(&["Adol", "Gold"], 0x278);
        b.info(&["Save", "Date"], text(&p, 0x60, 11));
        b.info(&["Save", "Time"], text(&p, 0x6B, 9));
        b.info(&["Save", "Place"], text(&p, 0x74, 0x30));
        return Some(b.finish(KIND_VI, Checksum::Repack(|p| {
            if p.len() >= VI.size {
                settle_base(p);
            }
            VI.pack(p)
        })).with_note(note()));
    }
    let p = ORIGIN.unpack(d)?;
    let mut b = Builder::new(&p);
    b.ranged(&["Save", "SP"], 0x4C, Kind::U32, 0, OPEN);
    b.mirror(&["Save", "SP"], 0x48C);
    let s = le32(&p, 0x64) / 60;
    b.info(&["Save", "Time played"], format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60));
    b.info(&["Save", "Date"], text(&p, 0x7C, 11));
    b.info(&["Save", "Time"], text(&p, 0x87, 9));
    b.info(&["Save", "Place"], text(&p, 0x90, 0x30));
    Some(b.finish(KIND_ORIGIN, Checksum::Repack(|p| ORIGIN.pack(p))).with_note(note()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn blank(g: &Places) -> Vec<u8> {
        let mut p = vec![0u8; g.size];
        p[..4].copy_from_slice(g.magic);
        put32(&mut p, 8, g.size as u32);
        put32(&mut p, g.seed, 0x1234_5678);
        put32(&mut p, g.second - 16, 0x0BAD_F00D);
        p
    }

    #[test]
    fn ys_6_gold_and_hp() {
        let mut p = blank(&VI);
        for (at, v) in [(0x34, 49), (0x38, 300), (0x3C, 554), (0x44, 63387), (0x278, 63387)] {
            put32(&mut p, at, v);
        }
        p[0x250..0x254].copy_from_slice(&300.4f32.to_le_bytes());
        p[0x254..0x258].copy_from_slice(&553.6f32.to_le_bytes());
        VI.pack(&mut p);
        let mut doc = parse(&p).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), p);
        doc.set("/Adol/HP", 554.into()).unwrap();
        doc.set("/Adol/Gold", 100_000.into()).unwrap();
        assert!(doc.set("/Adol/Gold", 5_000_000_000i64.into()).is_err());
        let q = VI.unpack(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((le32(&q, 0x44), le32(&q, 0x278), le32(&q, 0x38)), (100_000, 100_000, 554));
        assert_eq!(f32::from_bits(le32(&q, 0x250)), 554.0);
        assert_eq!(f32::from_bits(le32(&q, 0x254)), 553.6, "an unchanged value keeps its decimals");
        crate::edit_fuzz::edits_hold("sample", &p, 30);
    }

    #[test]
    fn ys_6_most_hp_takes_its_base_along() {
        let mut p = blank(&VI);
        for (at, v) in [(0x34, 49), (0x38, 554), (0x3C, 554)] {
            put32(&mut p, at, v);
        }
        for (at, v) in [(0x1B8, 1.6f32), (0x250, 553.6), (0x254, 553.6), (0x284, 346.0)] {
            p[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        VI.pack(&mut p);
        let mut doc = parse(&p).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), p, "an unchanged save keeps its base");
        doc.set("/Adol/Max HP", 900.into()).unwrap();
        let q = VI.unpack(&doc.to_bytes().unwrap()).unwrap();
        let base = f32::from_bits(le32(&q, 0x284));
        assert_eq!((le32(&q, 0x3C), f32::from_bits(le32(&q, 0x254))), (900, 900.0));
        assert!((562.5..562.51).contains(&base) && base * 1.6 >= 900.0, "{base}");
    }

    #[test]
    fn ys_origin_sp_on_pc_and_switch() {
        let mut p = blank(&ORIGIN);
        put32(&mut p, 0x4C, 33308);
        put32(&mut p, 0x48C, 33308);
        put32(&mut p, 0x64, 60 * 3725);
        ORIGIN.pack(&mut p);
        for tail in [0, 4] {
            let mut d = p.clone();
            d.resize(ORIGIN.size + tail, 0);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Save"]["Time played"], json!("1:02:05"));
            doc.set("/Save/SP", 500_000.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let q = ORIGIN.unpack(&out).unwrap();
            assert_eq!((le32(&q, 0x4C), le32(&q, 0x48C)), (500_000, 500_000));
        }
        p[0x200] ^= 1;
        assert!(parse(&p).is_none(), "the second checksum is wrong");
        assert!(parse(&p[..100]).is_none());
    }
}
