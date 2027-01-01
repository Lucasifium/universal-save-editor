//! Saints Row (2022) `.sf_pc` saves: "evas", two numbers, then sections one after another up to
//! one with the id 0 (id, size, the type's hash, 11, the size of the records, how many of
//! something). Every record is its size, a type tag, a hash, three numbers, a name with its
//! length in front, then the fields: four bytes each, and behind each a tag that has the field's
//! number and its type in the last byte. There is no checksum. `SR_PROFILE.sf_pc` has the same
//! layout but nothing about the player.

use super::bytes::size_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Saints Row (2022) save";

/// Everything the player has, each with what is used up and what is left.
const INVENTORY: u32 = 0xAD18_2D1A;
const HEAD: usize = 12;
/// The types of fields.
const TICK: u32 = 2;
const WHOLE: u32 = 8;
const MOST_CASH: i64 = OPEN;
/// What it takes to get to the highest level, 20.
const MOST_XP: i64 = 1_450_000;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"evas\x01\0\0\0")
}

/// Where the records of the section with this id are.
fn section(d: &[u8], id: u32) -> Option<Range<usize>> {
    let mut at = HEAD;
    loop {
        let now = u32_at(d, at)?;
        let next = (at + 8).checked_add(size_at(d, at + 4)?)?;
        if now == id {
            let from = at + 24;
            let end = (at + 20).checked_add(size_at(d, at + 16)?)?;
            return (from <= end && end <= next && end <= d.len()).then_some(from..end);
        }
        if now == 0 {
            return None;
        }
        at = Some(next).filter(|next| *next < d.len())?;
    }
}

struct Record<'a> {
    name: &'a str,
    /// Where each field is, and its type.
    fields: Vec<(usize, u32)>,
}

fn record(d: &[u8], at: usize, end: usize) -> Option<(Record<'_>, usize)> {
    let next = at.checked_add(size_at(d, at)?).filter(|next| *next <= end)?;
    (u32_at(d, at + 4)? & 0xFF00_0FFF == 0x0100_0000).then_some(())?;
    let text = at + 28;
    let after = text.checked_add(size_at(d, at + 24)?).filter(|after| *after <= next)?;
    let name = std::str::from_utf8(d[text..after].strip_suffix(b"\0").unwrap_or_default()).ok()?;
    // The fields end with the record, and what does not fill eight bytes is left out in front.
    let first = after + (next - after) % 8;
    let fields = (first..next).step_by(8).map(|f| Some((f, u32_at(d, f + 4)? >> 24))).collect::<Option<Vec<_>>>()?;
    Some((Record { name, fields }, next))
}

/// A code of the game as words: `pistol_marshall_idols` is "Pistol marshall idols".
fn words(code: &str) -> String {
    let s = code.replace('_', " ");
    let mut c = s.chars();
    c.next().map_or_else(String::new, |first| first.to_uppercase().chain(c).collect())
}

/// `perk_major_weapons_master_entry` is "Weapons master (major)".
fn perk(code: &str) -> Option<String> {
    let name = code.strip_prefix("perk_")?.strip_suffix("_entry")?;
    Some(match ["minor", "major", "elite"].iter().find_map(|kind| Some((kind, name.strip_prefix(kind)?.strip_prefix('_')?))) {
        Some((kind, name)) => format!("{} ({kind})", words(name)),
        None => words(name),
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = section(d, INVENTORY).ok_or(problem!(Missing, "the player's things were not found"))?;
    let mut b = Builder::new(d);
    let (mut perks, mut skins) = (vec![], vec![]);
    // PS4 saves can have an empty word in front of the first record.
    let mut at = if u32_at(d, all.start) == Some(0) { all.start + 4 } else { all.start };
    // The last four bytes are the end mark.
    while at + 4 < all.end {
        let Some((r, next)) = record(d, at, all.end) else { break };
        at = next.max(at + 28);
        // What is used up, what is left, and whether the player has seen it come first.
        let types: Vec<u32> = r.fields.iter().map(|f| f.1).collect();
        if !types.starts_with(&[WHOLE, WHOLE, TICK]) {
            continue;
        }
        let left = r.fields[1].0;
        if r.name == "cash" {
            b.ranged(&["Player", "Cash"], left, Kind::U32, 0, MOST_CASH);
        } else if r.name == "xp" {
            b.ranged(&["Player", "Experience"], left, Kind::U32, 0, MOST_XP);
        } else if let Some(name) = perk(r.name) {
            // The next field says that the perk is in one of the five places.
            let used = r.fields.get(3).is_some_and(|f| size_at(d, f.0) != Some(0));
            perks.push((name, left, used));
        } else if let Some(name) = r.name.strip_prefix("ws_") {
            skins.push((words(name), left, false));
        }
    }
    for (group, mut rows) in [("Perks", perks), ("Weapon skins", skins)] {
        rows.sort();
        rows.dedup_by(|a, b| a.0 == b.0);
        for (name, at, used) in rows {
            let count = size_at(d, at).unwrap_or(0);
            if used || count > 1 {
                b.info(&[group, &name, "Unlocked"], count > 0);
            } else {
                b.tick(&[group, &name, "Unlocked"], at, Kind::U32, 0);
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "there is nothing to change in this file").into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one(name: &str, fields: &[(u32, u32)]) -> Vec<u8> {
        let mut text = [name.as_bytes(), b"\0"].concat();
        let len = text.len() as u32;
        while (28 + text.len()) % 8 != 0 {
            text.push(0);
        }
        let size = (28 + text.len() + 8 * fields.len()) as u32;
        let head = [size, 0x0100_0000 | 5 << 12, 77, 0, 0, 0, len].map(u32::to_le_bytes).concat();
        let fields = fields.iter().enumerate().flat_map(|(i, (v, kind))| [*v, kind << 24 | (i as u32) << 12].map(u32::to_le_bytes).concat());
        [head, text].concat().into_iter().chain(fields).collect()
    }

    fn part(id: u32, records: &[Vec<u8>]) -> Vec<u8> {
        let body = [records.concat(), vec![9; 4]].concat();
        let len = body.len() as u32;
        [&[id, len + 16 + 40, 0xE4C7_BBD7, 11, len + 4, 1].map(u32::to_le_bytes).concat()[..], &body, &[0; 40]].concat()
    }

    fn save() -> Vec<u8> {
        let things = [
            one("cash", &[(500, WHOLE), (1200, WHOLE), (1, TICK)]),
            one("xp", &[(0, WHOLE), (40, WHOLE), (1, TICK)]),
            one("perk_minor_flanking_entry", &[(0, WHOLE), (0, WHOLE), (0, TICK), (0, TICK)]),
            one("perk_major_horror_entry", &[(0, WHOLE), (1, WHOLE), (0, TICK), (1, TICK)]),
            one("ws_bone_club", &[(0, WHOLE), (0, WHOLE), (0, TICK)]),
            one("ally_taco", &[(0, WHOLE), (3, WHOLE), (0, TICK)]),
        ];
        [b"evas\x01\0\0\0\x02\0\0\0".to_vec(), part(5, &[one("other", &[(1, TICK)])]), part(INVENTORY, &things), vec![0; 64]].concat()
    }

    #[test]
    fn an_empty_word_in_front_of_the_records_is_skipped() {
        let mut things = part(INVENTORY, &[one("cash", &[(500, WHOLE), (1200, WHOLE), (1, TICK)])]);
        things.splice(24..24, [0; 4]);
        for at in [4, 16] {
            let more = u32_at(&things, at).unwrap() + 4;
            things[at..at + 4].copy_from_slice(&more.to_le_bytes());
        }
        let d = [b"evas\x01\0\0\0\x26\0\0\0".to_vec(), things, vec![0; 64]].concat();
        assert_eq!(parse(&d).unwrap().view, json!({"Player": {"Cash": 1200}}));
    }

    #[test]
    fn reads_and_edits() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        let perks = json!({"Flanking (minor)": {"Unlocked": false}, "Horror (major)": {"Unlocked": true}});
        assert_eq!(t.view, json!({"Player": {"Cash": 1200, "Experience": 40}, "Perks": perks, "Weapon skins": {"Bone club": {"Unlocked": false}}}));
        t.set("/Player/Cash", json!(5_000_000)).unwrap();
        t.set("/Perks/Flanking (minor)/Unlocked", json!(true)).unwrap();
        t.set("/Weapon skins/Bone club/Unlocked", json!(true)).unwrap();
        // A perk in use stays.
        assert!(t.editable.get("/Perks/Horror (major)/Unlocked").is_none());
        assert!(t.set("/Player/Cash", json!(MOST_CASH + 1)).is_err());
        let new = t.to_bytes().unwrap();
        assert_eq!(new.len(), d.len());
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 5);
        let again = parse(&new).unwrap();
        assert_eq!(again.view["Player"]["Cash"], 5_000_000);
        assert_eq!(again.view["Perks"]["Flanking (minor)"]["Unlocked"], true);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save();
        for end in 0..d.len() {
            let _ = parse(&d[..end]);
        }
        for at in 0..d.len() {
            let mut bad = d.clone();
            bad[at] = 0xFF;
            let _ = parse(&bad);
        }
        assert!(parse(b"evas\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0").is_err());
    }
}
