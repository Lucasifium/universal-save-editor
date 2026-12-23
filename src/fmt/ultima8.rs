//! Ultima VIII: Pagan (`SAVEGAME/U8SAVE.000`): a small archive with the Avatar and everybody else in it.
//! Layout as described by the ScummVM project.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ultima VIII: Pagan save";
const MAGIC: &[u8] = b"Ultima 8 SaveGame File.\0";
/// The people, one record each; the Avatar is the second.
const PEOPLE: &[u8] = b"NPCDATA.DAT\0";
const RECORD: usize = 0x31;
/// Inside that file: a table of parts, with the only part's place and size first.
const PARTS: usize = 0x80;
const MANA: usize = 0x2D;
/// The most the game trains an attribute to.
const TRAINED_MOST: i64 = 25;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Where the Avatar's record starts.
fn avatar(d: &[u8]) -> Option<usize> {
    if !d.starts_with(MAGIC) {
        return None;
    }
    let count = u16::from_le_bytes(d.get(MAGIC.len()..MAGIC.len() + 2)?.try_into().ok()?);
    let mut at = MAGIC.len() + 2;
    for _ in 0..count.min(64) {
        let name = at + 4..(at + 4).checked_add(u32_at(d, at)?)?;
        let from = name.end + 4;
        let end = from.checked_add(u32_at(d, name.end)?)?;
        if d.get(name)? == PEOPLE {
            let part = from.checked_add(u32_at(d, from + PARTS)?)?;
            let size = u32_at(d, from + PARTS + 4)?;
            let fits = size >= 2 * RECORD && part.checked_add(size).is_some_and(|e| e <= end) && end <= d.len() && d[part + RECORD..part + RECORD + 3].iter().all(|v| (1..=100).contains(v));
            return fits.then_some(part + RECORD);
        }
        at = end;
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    avatar(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = avatar(d).ok_or("This is not an Ultima VIII save.")?;
    let mut b = Builder::new(d);
    // Hit points and mana go up to twice the strength and the intelligence.
    let most = |from: usize| 2 * i64::from(d[at + from]).max(TRAINED_MOST);
    b.ranged(&["Avatar", "Hit points"], at + 3, Kind::U8, 1, most(0));
    b.ranged(&["Avatar", "Mana"], at + MANA, Kind::U16, 0, most(2));
    for (i, name) in ["Strength", "Dexterity", "Intelligence"].iter().enumerate() {
        b.ranged(&["Avatar", name], at + i, Kind::U8, 1, i64::from(d[at + i]).max(TRAINED_MOST));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut people = vec![0; PARTS];
        people.extend(136u32.to_le_bytes());
        people.extend((3 * RECORD as u32).to_le_bytes());
        people.resize(136 + 3 * RECORD, 0);
        people[136 + RECORD..136 + RECORD + 4].copy_from_slice(&[15, 14, 13, 30]);
        people[136 + RECORD + MANA] = 26;
        let mut d = [MAGIC, &[2, 0]].concat();
        for (name, data) in [(&b"NONFIXED.DAT\0"[..], &[7; 90][..]), (PEOPLE, &people[..])] {
            d.extend((name.len() as u32).to_le_bytes());
            d.extend(name);
            d.extend((data.len() as u32).to_le_bytes());
            d.extend(data);
        }
        d
    }

    #[test]
    fn the_avatar_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Avatar"]["Dexterity"], 14);
        assert_eq!(doc.view["Avatar"]["Mana"], 26);
        doc.set("/Avatar/Strength", 25.into()).unwrap();
        doc.set("/Avatar/Hit points", 50.into()).unwrap();
        assert!(doc.set("/Avatar/Strength", 26.into()).is_err());
        let at = avatar(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[at..at + 4], [25, 14, 13, 50]);
    }

    #[test]
    fn a_short_file_is_left_alone() {
        let d = sample();
        assert!(!looks(&d[..200]) && !looks(MAGIC));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ultima viii", &sample(), 30);
    }
}
