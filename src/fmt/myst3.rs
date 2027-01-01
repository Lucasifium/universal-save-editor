//! Myst III: Exile (`<name>.M3S`, bare from the game itself or in a gzip stream from ScummVM):
//! the version of the layout, the clock and the camera, 2,048 numbered values, then the list of
//! what is carried, each by the number of the value that says so. The layout is ScummVM's
//! (`engines/myst3`, GPL-3.0, see THIRD_PARTY_NOTICES.md).

use super::bytes::{put32, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Myst III save";
/// The game's own layout and ScummVM's, which keeps the camera in another kind of number.
const VERSIONS: [u32; 2] = [148, 149];
const SECONDS: usize = 16;
const VALUES: usize = 100;
const LIST: usize = VALUES + 2048 * 4;
/// The list has room for seven things; the places seen, the date and the name follow.
const SLOTS: usize = 7;
const SHORTEST: usize = LIST + 4 + SLOTS * 4 + 64 * 4;
const ZIP_MODE: usize = 1322;
/// The book that takes you onward (one or the other), the journals, and the page with the symbol
/// each age ends on.
const ITEMS: [(u32, &str); SLOTS] = [
    (277, "Atrus's journal"),
    (279, "Saavedro's journal"),
    (398, "Edanna symbol"),
    (447, "Amateria symbol"),
    (345, "Voltaic symbol"),
    (480, "Tomahna book"),
    (481, "Releeshahn book"),
];

/// What is carried, in the order of the list.
fn carried(d: &[u8]) -> Option<Vec<u32>> {
    let n = u32_at(d, LIST)? as usize;
    let mut list: Vec<u32> = (1..=SLOTS).filter_map(|i| u32_at(d, LIST + i * 4)).collect();
    let rest = list.get(n..)?;
    if rest.iter().any(|v| *v != 0) {
        return None;
    }
    list.truncate(n);
    Some(list)
}

pub fn looks(d: &[u8]) -> bool {
    let known = |v: &u32| ITEMS.iter().any(|i| i.0 == *v) && u32_at(d, VALUES + *v as usize * 4) == Some(1);
    d.len() >= SHORTEST
        && u32_at(d, 0).is_some_and(|v| VERSIONS.contains(&v))
        && u32_at(d, VALUES + ZIP_MODE * 4).is_some_and(|v| v < 2)
        && carried(d).is_some_and(|c| c.iter().all(known))
}

/// Puts the ticked things in the list, those already there first, and their values with them.
fn carry(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut list = carried(d).ok_or(problem!(Damaged, "the list of what is carried is damaged"))?;
    for (tag, on) in changes {
        let value: u32 = tag.parse().map_err(|_| problem!(NotInGame))?;
        list.retain(|v| *v != value);
        if on == "true" {
            list.push(value);
        }
        put32(d, VALUES + value as usize * 4, u32::from(on == "true"));
    }
    put32(d, LIST, list.len() as u32);
    for i in 0..SLOTS {
        put32(d, LIST + 4 + i * 4, list.get(i).copied().unwrap_or(0));
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let list = carried(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a Myst III save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Game", "Play time (seconds)"], SECONDS, Kind::U32, 0, 35_999_999);
    b.field(&["Game", "Zip mode"], VALUES + ZIP_MODE * 4, Kind::B32);
    for (value, name) in ITEMS {
        b.choose_at(&["Items", name, "Carried"], list.contains(&value), value.to_string());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample(version: u32) -> Vec<u8> {
        let mut d = vec![0; SHORTEST + 200];
        put32(&mut d, 0, version);
        put32(&mut d, SECONDS, 2190);
        put32(&mut d, LIST, 2);
        for (i, v) in [277, 279].into_iter().enumerate() {
            put32(&mut d, LIST + 4 + i * 4, v);
            put32(&mut d, VALUES + v as usize * 4, 1);
        }
        d
    }

    #[test]
    fn items_move_in_and_out_of_the_list() {
        for version in VERSIONS {
            let d = sample(version);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Items/Atrus's journal/Carried", false.into()).unwrap();
            doc.set("/Items/Voltaic symbol/Carried", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(carried(&out).unwrap(), [279, 345]);
            assert_eq!((u32_at(&out, VALUES + 277 * 4), u32_at(&out, VALUES + 345 * 4)), (Some(0), Some(1)));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("1 TOWER.M3S", &sample(149), 30);
    }
}
