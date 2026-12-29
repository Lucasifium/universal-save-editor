//! Xin Shenqi Chuanshuo 3 (新神奇传说3) `fs<slot>.sav`: a fixed layout with the place in the
//! story, up to seven people of the party, the bag and the money. Names are in Big5.

use super::super::bytes::{le16, le32};
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Xin Shenqi Chuanshuo 3 save";
const SIZE: usize = 12_368;
const FIRST: &[u8] = b"start.scr\0";
/// The party: where the first record is, how long one is and how many there is room for.
const PARTY: (usize, usize, usize) = (0x1C00, 0xA8, 7);
const NAME: usize = 0x18;
const LEVEL: usize = 0x38;
const HEALTH: usize = 0x3C;
/// How far the person is to the next level, out of 100.
const XP: usize = 0x6E;
/// The bag: a count and a number for each kind of thing.
const BAG: (usize, usize) = (0x2150, 0x294C);
const STACK: i64 = 15;
const MONEY: usize = 0x294C;
const CHAPTER: usize = 0x2950;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && le32(d, 8) == 1 && d[12..].starts_with(FIRST) && d[0x24..].starts_with(&[1, 0, 3, 0, 4, 0, 0, 0]) && le32(d, CHAPTER) < 100
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Story", tx("Chapter")], le32(d, CHAPTER));
    b.ranged(&["Story", tx("Money")], MONEY, Kind::U32, 0, 999_999.max(le32(d, MONEY).into()));
    let mut seen = vec![];
    for i in 0..PARTY.2 {
        let at = PARTY.0 + i * PARTY.1;
        let raw = d[at + NAME..at + LEVEL].split(|c| *c == 0).next().unwrap_or_default();
        if raw.is_empty() {
            continue;
        }
        let (name, _, _) = encoding_rs::BIG5.decode(raw);
        let name = unique(&mut seen, &name);
        b.info(&["Party", &name, tx("Level")], le16(d, at + LEVEL));
        b.info(&["Party", &name, tx("Max HP")], le16(d, at + HEALTH));
        b.ranged(&["Party", &name, tx("Experience")], at + XP, Kind::U16, 0, 99.max(le16(d, at + XP).into()));
    }
    let mut items = vec![];
    for at in (BAG.0..BAG.1).step_by(4) {
        let (count, id) = (le16(d, at), le16(d, at + 2));
        if count > 0 && id > 0 {
            b.ranged(&["Items", &unique(&mut items, &format!("Item {id}")), tx("Count")], at, Kind::U16, 1, STACK.max(count.into()));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[8] = 1;
        d[12..22].copy_from_slice(FIRST);
        d[0x24..0x2A].copy_from_slice(&[1, 0, 3, 0, 4, 0]);
        d[MONEY..MONEY + 4].copy_from_slice(&64_349u32.to_le_bytes());
        d[CHAPTER] = 17;
        for (i, name) in [&b"\xc1\xc9\xb6\xae"[..], b"\xa9\xd4\xa4\xf1"].iter().enumerate() {
            let at = PARTY.0 + i * PARTY.1;
            d[at + NAME..][..name.len()].copy_from_slice(name);
            d[at + LEVEL] = 22;
            d[at + HEALTH] = 156;
            d[at + XP] = 76;
        }
        d[BAG.0..BAG.0 + 12].copy_from_slice(&[1, 0, 0x60, 0, 15, 0, 20, 0, 7, 0, 0x14, 1]);
        d
    }

    #[test]
    fn money_party_and_bag() {
        let d = sample();
        assert!(looks(&d) && !looks(&d[1..]));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"]["Item 276"]["Count"], 7);
        let first = doc.view["Party"].as_object().unwrap().values().next().unwrap().clone();
        assert_eq!((&first["Level"], &first["Experience"]), (&22.into(), &76.into()));
        doc.set("/Story/Money", 99_999.into()).unwrap();
        doc.set("/Items/Item 96/Count", 15.into()).unwrap();
        assert!(doc.set("/Items/Item 96/Count", 16.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!((le32(&out, MONEY), out[BAG.0]), (99_999, 15));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("fs01.sav", &sample(), 30);
    }
}
