//! Sanguo Lizhi Zhuan 2 (三国立志传2) `tks<slot>.sav`: the numbers of the officers in the
//! party, a record for every officer of the game and the money. The game keeps money, health
//! and mana as negative numbers. Names are in Big5, padded with spaces.

use super::super::bytes::{i32_at, le32, put32};
use super::super::fields::{unique, Builder, Checksum};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

const KIND: &str = "Sanguo Lizhi Zhuan 2 save";
/// The officers in the party, by their place in the list; -1 is nobody.
const PARTY: std::ops::Range<usize> = 0x10..0x40;
const MONEY: usize = 0x2DC;
/// The highest in public saves.
const MOST_MONEY: i64 = 9_979_999;
/// The officers: where the first one is and how long each is.
const OFFICERS: usize = 0x3C28;
const LONG: usize = 0x208;
const HP: usize = 4;
const MP: usize = 8;
const NAME: std::ops::Range<usize> = 0x0C..0x1C;
const MOST_HP: usize = 0x24;
const MOST_MP: usize = 0x28;
const LEVEL: usize = 0x2C;
/// The named officers the smallest save holds.
const NAMED: usize = 100;
/// A name fills eight bytes, and the game never writes the rest of its room.
const AFTER_NAME: &[u8] = b"\0\xCD\xCD\xCD\xCD\xCD\xCD\xCD";

pub fn looks(d: &[u8]) -> bool {
    d.len() >= OFFICERS + NAMED * LONG
        && le32(d, PARTY.start) == 0
        && d[OFFICERS..][..NAMED * LONG].chunks(LONG).all(|o| o[2..4] == [0xCD; 2] && o[NAME.start + 8..NAME.end] == *AFTER_NAME)
}

/// A number the game keeps below zero.
fn turned(d: &[u8], at: usize) -> Option<i64> {
    i32_at(d, at).map(|n| -i64::from(n)).filter(|n| *n >= 0)
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (at, now) in changes {
        let (at, now) = (at.parse::<usize>().map_err(|_| ODD)?, now.parse::<i32>().map_err(|_| ODD)?);
        put32(d, at, now.wrapping_neg() as u32);
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let money = turned(d, MONEY).ok_or(ODD)?;
    b.count(&["Story", tx("Money")], money, 0, MOST_MONEY.max(money), MONEY.to_string());
    let mut seen = vec![];
    for place in PARTY.step_by(4) {
        let Some(at) = usize::try_from(le32(d, place) as i32).ok().and_then(|n| n.checked_mul(LONG)).map(|n| OFFICERS + n) else { continue };
        let Some(officer) = d.get(at..at + LONG) else { continue };
        let raw = officer[NAME].split(|c| *c == 0).next().unwrap_or_default();
        let name = encoding_rs::BIG5.decode(raw).0.replace(' ', "");
        if name.is_empty() {
            continue;
        }
        let name = unique(&mut seen, &name);
        b.info(&["Party", &name, tx("Level")], le32(officer, LEVEL));
        for (now, most, label, most_label) in [(HP, MOST_HP, tx("HP"), tx("Max HP")), (MP, MOST_MP, tx("MP"), tx("Max MP"))] {
            if let (Some(now_n), Some(most)) = (turned(officer, now), turned(officer, most)) {
                b.count(&["Party", &name, label], now_n, 0, most.max(now_n), (at + now).to_string());
                b.info(&["Party", &name, most_label], most);
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; OFFICERS + NAMED * LONG];
        for at in PARTY.skip(8).step_by(4) {
            put32(&mut d, at, u32::MAX);
        }
        put32(&mut d, PARTY.start + 4, 1);
        put32(&mut d, MONEY, -24_951i32 as u32);
        for i in 0..NAMED {
            let at = OFFICERS + i * LONG;
            d[at + 2..at + 4].fill(0xCD);
            d[at + NAME.start + 8..at + NAME.end].copy_from_slice(AFTER_NAME);
            let name = if i == 0 { b"\xBC\x42    \xB3\xC6" } else { b"\xC3\xF6    \xA6\xD0" };
            d[at + NAME.start..][..name.len()].copy_from_slice(name);
            for (place, n) in [(HP, -100i32), (MOST_HP, -250), (MP, -30), (MOST_MP, -40), (LEVEL, 12)] {
                put32(&mut d, at + place, n as u32);
            }
        }
        d
    }

    #[test]
    fn money_and_party() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Story"]["Money"], &doc.view["Party"]["關羽"]["HP"], &doc.view["Party"]["關羽"]["Max HP"]), (&24_951.into(), &100.into(), &250.into()));
        doc.set("/Story/Money", 30_000.into()).unwrap();
        doc.set("/Party/關羽/HP", 250.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let mut want = d.clone();
        put32(&mut want, MONEY, -30_000i32 as u32);
        put32(&mut want, OFFICERS + LONG + HP, -250i32 as u32);
        assert_eq!(out, want);
        assert!(parse(&d[..d.len() - 1]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("tks1.sav", &sample(), 30);
    }
}
