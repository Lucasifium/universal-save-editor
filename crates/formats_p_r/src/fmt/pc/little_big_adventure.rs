//! Little Big Adventure saves (`*.LBA`), also sold as Relentless: Twinsen's Adventure: a name, the
//! game's 255 flags, then Twinsen's health, money and magic, and what he carries.

use super::super::bytes::le16;
use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Little Big Adventure save";
const VERSION: u8 = 3;
const FLAGS: u8 = 255;
const HOLOMAP: u8 = 150;
const ITEMS: u8 = 28;
const MOST_HEALTH: u8 = 50;
const MOST_KASHES: u16 = 999;
const MOST_MAGIC: u8 = 4;
/// Magic points for each magic level.
const LEVEL_POINTS: u8 = 20;
const MOST_BOXES: u8 = 10;

/// Where the values are; the name before them has any length.
struct Places {
    health: usize,
    kashes: usize,
    magic: usize,
    points: usize,
    boxes: usize,
    clovers: usize,
}

fn places(d: &[u8]) -> Option<Places> {
    let mut w = Walk::new(d);
    (w.u8()? == VERSION).then_some(())?;
    while w.u8()? != 0 {}
    (w.u8()? == FLAGS).then_some(())?;
    w.take(usize::from(FLAGS))?;
    // The place, the chapter and how Twinsen behaves.
    w.take(2)?;
    (w.u8()? <= 4).then_some(())?;
    let health = w.at;
    let (kashes, magic, points, boxes) = (health + 1, health + 3, health + 4, health + 5);
    // Those, where he stands (8 bytes) and his costume.
    w.take(1 + 2 + 3 + 8 + 1)?;
    (w.u8()? == HOLOMAP).then_some(())?;
    w.take(usize::from(HOLOMAP))?;
    // The gas left.
    w.u8()?;
    (w.u8()? == ITEMS).then_some(())?;
    w.take(usize::from(ITEMS))?;
    let clovers = w.at;
    w.take(3)?;
    let sound = d[health] <= MOST_HEALTH
        && le16(d, kashes) <= MOST_KASHES
        && d[magic] <= MOST_MAGIC
        && d[points] <= d[magic] * LEVEL_POINTS
        && d[boxes] <= MOST_BOXES
        && d[clovers] <= d[boxes];
    (sound && w.at == d.len()).then_some(Places { health, kashes, magic, points, boxes, clovers })
}

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&VERSION) && d.len() < 1_000 && places(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = places(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Twinsen", tx("Kashes")], p.kashes, Kind::U16, 0, MOST_KASHES.into());
    b.ranged(&["Twinsen", tx("Health")], p.health, Kind::U8, 1, MOST_HEALTH.into());
    b.info(&["Twinsen", tx("Magic level")], d[p.magic]);
    b.ranged(&["Twinsen", tx("Magic points")], p.points, Kind::U8, 0, (d[p.magic] * LEVEL_POINTS).into());
    b.ranged(&["Twinsen", tx("Clovers")], p.clovers, Kind::U8, 0, d[p.boxes].into());
    b.ranged(&["Twinsen", tx("Clover boxes")], p.boxes, Kind::U8, d[p.boxes].into(), MOST_BOXES.into());
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"\x03Harbour\0\xFF".to_vec();
        d.extend([0; 255]);
        // Place, chapter, behaviour, health, kashes, magic level and points, boxes.
        d.extend([24, 13, 0, 41, 0x1F, 1, 2, 30, 4]);
        d.extend([0; 9]);
        d.push(HOLOMAP);
        d.extend([0; 150]);
        d.extend([99, ITEMS]);
        d.extend([1; 28]);
        d.extend([3, 0, 0]);
        d
    }

    #[test]
    fn twinsen() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let of = |doc: &TreeDoc, k: &str| doc.view["Twinsen"][k].as_i64().unwrap();
        assert_eq!(["Kashes", "Health", "Magic points", "Clovers", "Clover boxes"].map(|k| of(&doc, k)), [287, 41, 30, 3, 4]);
        assert!(doc.set("/Twinsen/Magic points", 41.into()).is_err());
        doc.set("/Twinsen/Kashes", 999.into()).unwrap();
        doc.set("/Twinsen/Clover boxes", 10.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((of(&again, "Kashes"), of(&again, "Clover boxes")), (999, 10));
        assert!(!looks(&d[..d.len() - 1]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("HARBOUR.LBA", &sample(), 30);
    }
}
