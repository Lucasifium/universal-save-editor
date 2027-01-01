//! Fenimore Fillmore: 3 Skulls of the Toltecs, `*.sg1`: the game's memory as it is. The bag is a
//! list of item numbers, and the five items on show are kept a second time.

use super::bytes::{size16_at, u16_at};
use super::carried;
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "3 Skulls of the Toltecs save";
/// A table the game never changes, right before the bag.
const SIGN: &[u8] = b"\x24\x25\x2E\x2F\xB8\x03\xBA\x12\xBB\x12\xBC\x12\xBD\x12\xBE\x12\xA8\x03\xA9\x03\xAA\x03\xAB\x03\xAC\x03\xAD\x03\xFF\xFF";
const SIGN_AT: usize = 0x1CC8;
const BAG: usize = SIGN_AT + SIGN.len();
/// The number of the first item on show, and the items.
const FIRST: usize = 0x23A0;
const SHOWN: usize = 0x3F0B;
const SLOTS: usize = 5;
/// The words behind the bag that are always free.
const MOST: usize = 40;

const ITEMS: &[(u16, &str)] = &[
    (0, "Dynamite"), (3, "Pick handle"), (4, "Fishing rod"), (5, "Flag"), (6, "Matches"), (7, "Light tobacco"), (8, "Peace pipe"),
    (9, "Pick head"), (10, "Pick"), (11, "Chewing gum"), (12, "Balloon"), (13, "Coffee pot"), (15, "Dart"), (18, "Hat"), (19, "Gun belt"),
    (20, "Medallion"), (21, "Carrots"), (22, "Cookies"), (23, "Coffee"), (24, "Whisky"), (26, "Sugar"), (27, "Barley"), (29, "Pillow"),
    (31, "Parrot"), (32, "Knife"), (34, "Empty bottle"), (35, "Candle"), (36, "Fake money"), (38, "Aces"), (39, "Seeds"), (40, "Parking sign"),
    (41, "Screw"), (42, "Bucket"), (43, "Sponge"), (44, "Logs"), (45, "Tabasco"), (46, "Rice"), (48, "French uniform with key"),
    (49, "Dirty French uniform"), (50, "Stethoscope"), (55, "Leconte's key"), (56, "Prison cell key"), (57, "Oracle key"), (60, "Ball"),
    (61, "Rope"), (64, "Corkscrew"), (65, "Medal and corkscrew"),
];

pub fn looks(d: &[u8]) -> bool {
    d.len() > SHOWN + 2 * SLOTS && d[SIGN_AT..].starts_with(SIGN)
}

fn bag(d: &[u8]) -> Option<Vec<u16>> {
    let count = size16_at(d, BAG).filter(|n| *n <= MOST)?;
    (0..count).map(|i| u16_at(d, BAG + 2 + 2 * i)).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bag = bag(d).filter(|_| looks(d)).ok_or(problem!(Missing, "the inventory was not found in this save"))?;
    let mut b = Builder::new(d);
    for (id, name) in ITEMS {
        carried::offer(&mut b, name, bag.contains(id), id.to_string());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

fn carry(d: &mut Vec<u8>, picks: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut bag = bag(d).ok_or(problem!(Lost, "the inventory is missing"))?;
    let old = bag.len();
    carried::apply(&mut bag, picks, |tag| tag.parse().ok())?;
    if bag.len() > MOST {
        return Err(problem!(NoRoom).into());
    }
    let mut put = |at: usize, v: u16| super::bytes::put16(d, at, v);
    put(BAG, bag.len() as u16);
    for i in 0..old.max(bag.len()) {
        put(BAG + 2 + 2 * i, bag.get(i).copied().unwrap_or(0));
    }
    for i in 0..SLOTS {
        put(SHOWN + 2 * i, bag.get(i).copied().unwrap_or(u16::MAX));
    }
    d[FIRST] = 0;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x4000];
        d[SIGN_AT..BAG].copy_from_slice(SIGN);
        for (at, v) in [(BAG, 2), (BAG + 2, 7), (BAG + 4, 3), (SHOWN, 7), (SHOWN + 2, 3), (SHOWN + 4, u16::MAX), (SHOWN + 6, u16::MAX), (SHOWN + 8, u16::MAX)] {
            crate::fmt::bytes::put16(&mut d, at, v);
        }
        d
    }

    #[test]
    fn items_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Inventory/Light tobacco/Where", carried::AWAY.into()).unwrap();
        doc.set("/Inventory/Dynamite/Where", carried::CARRIED.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(bag(&out).unwrap(), [3, 0]);
        assert_eq!(u16_at(&out, SHOWN + 4), Some(u16::MAX));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
