//! Dragon Quest VI on the Nintendo DS (`.sav` with 64 KB, or DeSmuME's `.dsv`): three slots with
//! the gold, the bank and the characters. Each slot has the sum of its bytes at +0x0C.

use super::bytes::{le16, le32};
use super::fields::{unique, Builder, Checksum, Kind};
use super::memcard::dsv_split;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Dragon Quest VI save";
const RAW: usize = 0x1_0000;
const SLOTS: [usize; 3] = [0x400, 0x4000, 0x7C00];
const SUM: usize = 0x0C;
const SUMMED: usize = 0x3BF8;
const GOLD: usize = 0x24;
const BANK: usize = 0x28;
const PEOPLE: usize = 0x414;
const PERSON: usize = 0xF4;
const COUNT: usize = 30;
const NAME: usize = 0x2C;
/// What the game writes over records nobody uses.
const UNUSED: u32 = 0xD5D5_D5D5;

fn sum(slot: &[u8]) -> u32 {
    let all: u32 = slot[..SUMMED].iter().map(|b| u32::from(*b)).sum();
    all - slot[SUM..SUM + 4].iter().map(|b| u32::from(*b)).sum::<u32>()
}

fn used(d: &[u8], at: usize) -> bool {
    d[at..at + 4] == *b"arte" && le32(d, at + SUM) == sum(&d[at..])
}

fn raw(d: &[u8]) -> bool {
    d.len() == RAW || dsv_split(d) == Some(RAW)
}

pub fn looks(d: &[u8]) -> bool {
    raw(d) && d.starts_with(b"DQ6/ARTE") && d[0x200..].starts_with(b"DQ6/save") && SLOTS.iter().any(|at| used(d, *at))
}

fn name(d: &[u8], at: usize) -> Option<String> {
    let text = &d[at + NAME..at + NAME + 12];
    let text = &text[..text.iter().position(|b| *b == 0)?];
    (!text.is_empty() && text.iter().all(|b| (b' '..0x7F).contains(b))).then(|| String::from_utf8_lossy(text).into_owned())
}

fn sums(d: &mut Vec<u8>, places: &[usize]) {
    for at in SLOTS {
        if places.iter().any(|p| (at..at + SUMMED).contains(p)) {
            let s = sum(&d[at..]);
            d[at + SUM..at + SUM + 4].copy_from_slice(&s.to_le_bytes());
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(problem!(OtherFile, "This is not a Dragon Quest VI save the editor knows"))?;
    let mut b = Builder::new(d);
    for (i, at) in SLOTS.into_iter().enumerate().filter(|(_, at)| used(d, *at)) {
        let slot = format!("Slot {}", i + 1);
        for (label, place) in [(tx("Gold coins"), at + GOLD), (tx("Gold coins in the bank"), at + BANK)] {
            b.ranged(&[&slot, "Party", label], place, Kind::U32, 0, 999_999.max(le32(d, place).into()));
        }
        let mut seen = Vec::new();
        for at in (0..COUNT).map(|n| at + PEOPLE + PERSON * n) {
            let (true, Some(who)) = (le32(d, at) != UNUSED, name(d, at)) else { continue };
            let who = unique(&mut seen, &who);
            b.ranged(&[&slot, "Characters", &who, tx("Experience")], at, Kind::U32, 0, 9_999_999.max(le32(d, at).into()));
            for (label, most, place) in [(tx("HP"), tx("Highest HP"), at + 4), (tx("MP"), tx("Highest MP"), at + 0xA)] {
                let top = le16(d, place + 2);
                if le16(d, place) <= top && top <= 999 {
                    b.ranged(&[&slot, "Characters", &who, label], place, Kind::U16, 0, top.into());
                    b.info(&[&slot, "Characters", &who, most], top);
                }
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Touched(sums)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; RAW];
        d[..8].copy_from_slice(b"DQ6/ARTE");
        d[0x200..0x208].copy_from_slice(b"DQ6/save");
        for (i, at) in SLOTS.into_iter().enumerate().take(2) {
            d[at..at + 4].copy_from_slice(b"arte");
            d[at + PEOPLE..at + PEOPLE + PERSON * COUNT].fill(0xD5);
            d[at + GOLD..at + GOLD + 4].copy_from_slice(&(1_234 + i as u32).to_le_bytes());
            for (n, who) in ["Botsu", "Carver"].into_iter().enumerate() {
                let p = at + PEOPLE + PERSON * n;
                d[p..p + PERSON].fill(0);
                for (o, v) in [(0, 900u16), (4, 80), (6, 95), (8, 95), (0xA, 10), (0xC, 20), (0xE, 20)] {
                    d[p + o..p + o + 2].copy_from_slice(&v.to_le_bytes());
                }
                d[p + NAME..p + NAME + who.len()].copy_from_slice(who.as_bytes());
            }
            sums(&mut d, &[at]);
        }
        d
    }

    #[test]
    fn slots_with_their_sums() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.get("Slot 3").is_none());
        doc.set("/Slot 2/Party/Gold coins", 999_999.into()).unwrap();
        doc.set("/Slot 2/Characters/Carver/HP", 95.into()).unwrap();
        assert!(doc.set("/Slot 2/Characters/Carver/HP", 96.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(SLOTS[..2].iter().all(|at| used(&out, *at)));
        assert_eq!(out[..SLOTS[1]], d[..SLOTS[1]]);
        assert_eq!(parse(&out).unwrap().view["Slot 2"]["Characters"]["Carver"]["HP"], 95);
        assert!(!looks(&vec![0; RAW]) && !looks(&d[..RAW - 1]) && !looks(&[]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Dragon Quest VI.sav", &sample(), 30);
    }
}
