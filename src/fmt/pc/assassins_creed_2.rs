//! Assassin's Creed II saves (`1.save`): the account header that every game of the series has,
//! then the same stream of properties as in the later games, neither scrambled nor packed.
//! What Ezio carries is a list of items, each with its category and a count.

use super::super::anvil::{leaves, CATEGORIES, K_CATEGORY, K_COUNT, K_LIST, K_OWNER, T_ENUM, T_LIST, T_U32};
use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "Assassin's Creed II save";
const HEADER: u32 = 0x204;
const BODY: usize = 0x208;
const VERSION: [u8; 9] = [0x11, 0, 0, 0, 0xAC, 0xDB, 0xFE, 0, 1];
/// Whose list it is: Ezio's.
const EZIO: u32 = 0x070E_3663;
const MONEY: &str = "Money";

/// The lists that are Ezio's, from the first item to the end: the one in use, then its copy.
fn lists(d: &[u8]) -> Vec<(usize, usize)> {
    let owners = leaves(d, K_OWNER, T_ENUM);
    leaves(d, K_LIST, T_LIST)
        .into_iter()
        .filter(|at| owners.iter().rev().find(|o| **o < *at && at - **o < 240).and_then(|o| d.get(o + 4..o + 8)) == Some(&EZIO.to_le_bytes()[..]))
        .filter_map(|at| Some((at, (at - 13).checked_add(le32(d, at.checked_sub(17)?) as usize).filter(|end| *end <= d.len())?)))
        .collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > BODY + 64 && le32(d, 0) == HEADER && le32(d, 4) == 0 && d[BODY..].starts_with(&VERSION)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let lists = lists(d);
    let counts = leaves(d, K_COUNT, T_U32);
    let items: Vec<(u32, usize)> = leaves(d, K_CATEGORY, T_ENUM)
        .into_iter()
        .filter(|at| lists.iter().any(|(from, to)| (from..to).contains(&at)) && at + 8 <= d.len())
        .filter_map(|at| Some((le32(d, at + 4), *counts.iter().find(|c| **c > at && **c - at < 80 && **c + 4 <= d.len())?)))
        .collect();
    for (id, name, _) in CATEGORIES {
        let group = if *name == MONEY { MONEY } else { "Tools and ammunition" };
        let mut places = items.iter().filter(|i| i.0 == *id).map(|i| i.1);
        let Some(at) = places.next() else { continue };
        if group != MONEY {
            b.shown(&[group, name], at, Kind::U32);
            continue;
        }
        // The highest in public saves.
        b.ranged(&[group, name], at, Kind::U32, 0, i64::from(le32(d, at)).max(435_468));
        places.for_each(|copy| b.mirror(&[group, name], copy));
    }
    // A file with the settings has the same start and no items.
    (!b.is_empty()).then_some(()).ok_or(ODD)?;
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(key: u32, ty: u16, value: &[u8]) -> Vec<u8> {
        let mut p = ((value.len() + 13) as u32).to_le_bytes().to_vec();
        p.extend(key.to_le_bytes());
        p.extend([0; 6]);
        p.extend(ty.to_le_bytes());
        p.push(0x0B);
        p.extend(value);
        p
    }

    fn list(owner: u32, items: &[(&str, u32)]) -> Vec<u8> {
        let mut all = vec![1];
        all.extend((items.len() as u32).to_le_bytes());
        for (name, count) in items {
            let id = CATEGORIES.iter().find(|c| c.1 == *name).unwrap().0;
            all.extend(property(K_CATEGORY, T_ENUM, &[&1u32.to_le_bytes()[..], &id.to_le_bytes()].concat()));
            all.extend(property(K_COUNT, T_U32, &count.to_le_bytes()));
        }
        let mut out = property(K_OWNER, T_ENUM, &[&0u32.to_le_bytes()[..], &owner.to_le_bytes()].concat());
        out.extend(property(K_LIST, T_LIST, &all));
        out
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; BODY];
        d[..4].copy_from_slice(&HEADER.to_le_bytes());
        d.extend(VERSION);
        d.extend(list(EZIO, &[("Money", 36_096), ("Smoke bombs", 3), ("Poison", 15)]));
        d.extend(list(0xFDF0_8339, &[("Money", 7)]));
        d.extend(list(EZIO, &[("Money", 36_096), ("Smoke bombs", 3), ("Poison", 5)]));
        d.extend([0; 64]);
        d
    }

    #[test]
    fn what_ezio_carries() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Money"]["Money"], &doc.view["Tools and ammunition"]["Poison"]), (&36_096.into(), &15.into()));
        doc.set("/Money/Money", 400_000.into()).unwrap();
        assert!(!doc.editable.contains_key("/Tools and ammunition/Poison"));
        let out = doc.to_bytes().unwrap();
        let money: Vec<u32> = leaves(&out, K_COUNT, T_U32).into_iter().map(|at| le32(&out, at)).collect();
        assert_eq!(money, [400_000, 3, 15, 7, 400_000, 3, 5]);
        assert!(parse(&d[..BODY + 9]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("1.save", &sample(), 30);
    }
}
