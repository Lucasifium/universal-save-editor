//! Egypt II: The Heliopolis Prophecy, `<number>.sav`: chunks with a number written as four digits
//! and a length, up to chunk 9999. One chunk lists what is carried and another where it lies in
//! the bag of 32 places, both by the names the game's scripts use.

use super::bytes::size_at;
use super::carried;
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Egypt II save";
const HEAD: &[u8] = b"0000\x04\0\0\0";
const LAST: &[u8] = b"9999";
const LIST: &[u8] = b"0004";
const PLACES: &[u8] = b"0007";
const ROOM: usize = 32;

const ITEMS: &[(&str, &str)] = &[
    ("LivreDeMedecine", "Medicine book"), ("Map", "Map"), ("Encre", "Ink"), ("Graines", "Seeds"), ("PapyrusVierge", "Blank papyrus"),
    ("lettreMarque", "Letter"), ("BijouGP", "Jewel"), ("Prophetie", "Prophecy"), ("PapyrusLegende2", "Legend papyrus"),
    ("SceauHetep", "Hetep's seal"), ("PapyrusRemede", "Remedy papyrus"), ("HuileOlive", "Olive oil"), ("FeuillesSaule", "Willow leaves"),
    ("Mandragore", "Mandrake"), ("Ail", "Garlic"), ("Biere", "Beer"), ("PetiteFiolle", "Small vial"), ("Remede", "Remedy"), ("RapportHetep", "Hetep's report"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && chunk(d, LIST).is_some() && chunk(d, PLACES).is_some()
}

/// Where the contents of a chunk start and end.
fn chunk(d: &[u8], tag: &[u8]) -> Option<(usize, usize)> {
    let mut at = 0;
    loop {
        let (now, end) = (d.get(at..at + 4)?, (at + 8).checked_add(size_at(d, at + 4)?)?);
        if now == tag {
            return (end <= d.len()).then_some((at + 8, end));
        }
        if now == LAST {
            return None;
        }
        at = end;
    }
}

/// The items carried, and the 32 places of the bag.
fn bag(d: &[u8]) -> Option<(Vec<Vec<u8>>, Vec<Vec<u8>>)> {
    let names = |tag, skip| {
        let (start, end) = chunk(d, tag)?;
        let text = d.get(start + skip..end)?;
        Some(text.strip_suffix(&[0]).map_or(vec![], |t| t.split(|c| *c == 0).map(<[u8]>::to_vec).collect::<Vec<_>>()))
    };
    let (list, places) = (names(LIST, 1)?, names(PLACES, 2)?);
    let count = usize::from(*d.get(chunk(d, PLACES)?.0)?);
    (places.len() == ROOM && list.len() == count).then_some((list, places))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (list, _) = bag(d).filter(|_| looks(d)).ok_or(problem!(Missing, "the inventory was not found in this save"))?;
    let mut b = Builder::new(d);
    for (name, shown) in ITEMS {
        carried::offer(&mut b, shown, list.iter().any(|n| n == name.as_bytes()), name.to_string());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

fn carry(d: &mut Vec<u8>, picks: &[(Arc<str>, String)]) -> Result<(), String> {
    let (mut list, mut places) = bag(d).ok_or(problem!(Lost, "the inventory is missing"))?;
    carried::apply(&mut list, picks, |tag| Some(tag.as_bytes().to_vec()))?;
    for place in &mut places {
        if !list.contains(place) {
            place.clear();
        }
    }
    for name in &list {
        if !places.contains(name) {
            *places.iter_mut().find(|p| p.is_empty()).ok_or(problem!(NoRoom))? = name.clone();
        }
    }
    for (tag, keep, names) in [(LIST, 1, &list), (PLACES, 2, &places)] {
        let (start, end) = chunk(d, tag).ok_or(problem!(Lost, "the inventory is missing"))?;
        let mut new = d[start..start + keep].to_vec();
        new[0] = list.len() as u8;
        for name in names {
            new.extend(name);
            new.push(0);
        }
        super::bytes::put32(d, start - 4, new.len() as u32);
        d.splice(start..end, new);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![];
        let places = [b"\x02\xFF\0\0Encre\0Map\0".to_vec(), vec![0; 28]].concat();
        for (tag, data) in [(&b"0000"[..], &[5, 0, 1, 0][..]), (b"0015", b"07/10/21 18:41:04 - \0"), (LIST, b"\x02Map\0Encre\0"), (PLACES, &places), (LAST, b"")] {
            d.extend([tag, &(data.len() as u32).to_le_bytes(), data].concat());
        }
        d
    }

    #[test]
    fn items_change() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Inventory/Ink/Where", carried::AWAY.into()).unwrap();
        doc.set("/Inventory/Garlic/Where", carried::CARRIED.into()).unwrap();
        doc.set("/Inventory/Beer/Where", carried::CARRIED.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let (list, places) = bag(&out).unwrap();
        assert_eq!(list, [&b"Map"[..], b"Ail", b"Biere"]);
        assert_eq!(places[..4], [&b"Ail"[..], b"Biere", b"", b"Map"]);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
