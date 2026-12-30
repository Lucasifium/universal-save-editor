//! CyberMage: Darklight Awakening (`SAVE00?.DAT`): seven numbers, then 23 places for carried
//! things, 40 bytes each: the name in the language of the game, a number, a picture, the kind of
//! ammunition, how much there is, and what sort of thing it is. Behind them are the ammunition of
//! each kind and the most the player can carry of it. The rest is the level.

use super::super::bytes::{le16, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "CyberMage save";
const ITEMS: usize = 0x1C;
const ITEM: usize = 40;
const PLACES: usize = 23;
const NAME: usize = 20;
const COUNT: usize = 28;
const SORT: usize = 32;
/// The ammunition of the kinds from `FIRST_KIND` on, and the most of each.
const AMMUNITION: usize = 0x698;
const MOST: usize = 0x6B0;
const KINDS: usize = 9;
const FIRST_KIND: usize = 4;
const WEAPON: u8 = 6;
/// Weapons with their ammunition, medicine and armor plates are counted.
const COUNTED: [u8; 3] = [6, 9, 11];

/// The letters are those of DOS, with the umlauts of the German game where control codes were.
fn name(d: &[u8]) -> Option<String> {
    let end = d.iter().position(|b| *b == 0)?;
    d[..end]
        .iter()
        .map(|b| match b {
            0x10 => Some('Ä'),
            0x11 => Some('Ö'),
            0x12 => Some('Ü'),
            b' '..=b'~' => Some(char::from(*b)),
            _ => None,
        })
        .collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 100_000
        && (0..7).all(|i| le32(d, 4 * i) < 100)
        && d[ITEMS] != 0
        && d[ITEMS..ITEMS + PLACES * ITEM].chunks_exact(ITEM).all(|item| {
            let named = name(&item[..NAME]);
            named.is_some_and(|n| n.is_empty() == (item[NAME + 2] == 0)) && le16(item, NAME) < 1000 && le16(item, NAME + 2) < 1000 && le32(item, NAME + 4) < 100 && le32(item, COUNT) < 100_000 && item[SORT] < 32
        })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let mut seen: Vec<String> = vec![];
    for at in (0..PLACES).map(|i| ITEMS + i * ITEM) {
        let item = &d[at..at + ITEM];
        // A thing that was used up keeps its place without a number.
        if le16(item, NAME) == 0 || le32(item, COUNT) == 0 || !COUNTED.contains(&item[SORT]) {
            continue;
        }
        let Some(name) = name(&item[..NAME]).filter(|n| !seen.contains(n)) else { continue };
        b.shown(&["Items", &name], at + COUNT, Kind::U32);
        let kind = (le32(item, NAME + 4) as usize).checked_sub(FIRST_KIND).filter(|k| item[SORT] == WEAPON && *k < KINDS);
        if let Some(at) = kind.map(|k| AMMUNITION + 2 * k) {
            let most = le16(d, at + MOST - AMMUNITION);
            if (1..1000).contains(&most) && le16(d, at) <= most {
                b.ranged(&["Ammunition", &name], at, Kind::U16, 0, most.into());
            }
        }
        seen.push(name);
    }
    if b.is_empty() {
        return Err(ODD.into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::super::super::bytes::{put16, put32};
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 100_100];
        d[0] = 1;
        for (i, (name, number, count, sort)) in [(&b"REKORDER"[..], 120, 0, 0), (b"MEDIZIN", 6, 3, 9), (b"BLASTER", 21, 250, 6), (b"E-SCHL\x12SSEL", 53, 0, 14), (b"PANZER-PLUS", 0, 0, 11)].into_iter().enumerate() {
            let at = ITEMS + i * ITEM;
            d[at..at + name.len()].copy_from_slice(name);
            put16(&mut d, at + NAME, number);
            put16(&mut d, at + NAME + 2, 20);
            put32(&mut d, at + COUNT, count);
            d[at + SORT] = sort;
        }
        put32(&mut d, ITEMS + 2 * ITEM + NAME + 4, 9);
        put16(&mut d, AMMUNITION + 10, 38);
        put16(&mut d, MOST + 10, 500);
        d
    }

    #[test]
    fn counts_of_carried_things() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"], serde_json::json!({ "MEDIZIN": 3, "BLASTER": 250 }));
        assert_eq!(doc.view["Ammunition"], serde_json::json!({ "BLASTER": 38 }));
        doc.set("/Ammunition/BLASTER", 500.into()).unwrap();
        assert!(doc.set("/Ammunition/BLASTER", 501.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(le16(&out, AMMUNITION + 10), 500);
        assert!(!looks(&d[..5000]) && !looks(&vec![0; 100_100]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE000.DAT", &sample(), 30);
    }
}
