//! Castlevania: Lords of Shadow 2 (`Profile.LordsOfShadow2`): a game save header, then two
//! blocks of 512 KiB, one for each save. A block is a title, a version, a name, a count and
//! that many variables (a letter for the type, then the name and the value as texts with their
//! length in front). What comes after them is left over from older saves.

use super::spans::u32_at;
use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Lords of Shadow 2 save";

const TITLE: &[u8] = b"Castlevania Lords Of Shadow 2 savegame";
const FIRST: usize = 0x2028;
const BLOCK: usize = 0x8_0000;
const SAVES: usize = 2;
const MOST_POINTS: i64 = i32::MAX as i64;
/// The most of each kind the game lets you carry once every upgrade is bought.
const MOST_ITEMS: i64 = 5;

const VALUES: [(&str, &str, i64); 6] = [
    ("Player@$ExperiencePoints", "Experience points", MOST_POINTS),
    ("Player@!LifePotions", "Life potions", MOST_ITEMS),
    ("Player@!FocusPotions", "Focus potions", MOST_ITEMS),
    ("Player@!EnergyPotions", "Energy potions", MOST_ITEMS),
    ("Player@!SpeedPotions", "Speed potions", MOST_ITEMS),
    ("Player@!DodoEggs", "Dodo eggs", MOST_ITEMS),
];

#[derive(Clone, Debug)]
struct Place {
    text: Range<usize>,
    most: i64,
    /// Where the variables of this save end, and where its block does.
    used: usize,
    block: usize,
}

#[derive(Clone, Debug)]
struct Saves {
    data: Arc<Vec<u8>>,
    places: Vec<Place>,
}

impl Backend for Saves {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = (*self.data).clone();
        let mut todo = vec![];
        for (i, v) in changes {
            todo.push((&self.places[*i], format!("{}.000000", v.as_i64().ok_or(problem!(Whole))?)));
        }
        // From the back, so the places in front stay where they are.
        todo.sort_by_key(|(p, _)| std::cmp::Reverse(p.text.start));
        let mut grown: HashMap<usize, i64> = HashMap::new();
        for (p, text) in todo {
            let more = text.len() as i64 - p.text.len() as i64;
            let total = grown.entry(p.block).or_default();
            *total += more;
            if p.used as i64 + *total > p.block as i64 {
                return Err(problem!(NoRoom, "there is no room left in this save").into());
            }
            let len = u32::try_from(text.len()).map_err(|e| e.to_string())?;
            out[p.text.start - 4..p.text.start].copy_from_slice(&len.to_le_bytes());
            out.splice(p.text.clone(), text.into_bytes());
            // The block keeps its size: the leftovers at its end give way or are filled up.
            if more > 0 {
                out.drain(p.block..p.block + more as usize);
            } else {
                let end = p.block - more.unsigned_abs() as usize;
                out.splice(end..end, std::iter::repeat_n(0, more.unsigned_abs() as usize));
            }
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let most = self.places[leaf].most;
        match v.as_i64() {
            Some(n) if (0..=most).contains(&n) => Ok(()),
            _ => Err(format!("this must be a whole number from 0 to {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The text at `at` (its length first) and where it ends.
fn text(d: &[u8], at: usize) -> Option<Range<usize>> {
    let from = at.checked_add(4)?;
    let to = from.checked_add(usize::try_from(u32_at(d, at)?).ok()?)?;
    (to <= d.len()).then_some(from..to)
}

/// The variables of one save by name, and where they end.
fn variables(d: &[u8]) -> Option<(HashMap<&[u8], Range<usize>>, usize)> {
    let title = text(d, 0)?;
    if &d[title.clone()] != TITLE {
        return None;
    }
    let name = text(d, title.end + 4)?;
    let count = u32_at(d, name.end)?;
    let mut at = name.end + 4;
    let mut all = HashMap::new();
    for _ in 0..count {
        matches!(d.get(at)?, b'B' | b'N' | b'S').then_some(())?;
        let name = text(d, at + 1)?;
        let value = text(d, name.end)?;
        at = value.end;
        // A name given twice would leave it open which one counts.
        if all.insert(&d[name], value).is_some() {
            return None;
        }
    }
    Some((all, at))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(b"RGMH") || u32_at(d, 8)? as usize != FIRST || d.len() < FIRST + SAVES * BLOCK {
        return None;
    }
    let mut saves = vec![];
    let mut places = vec![];
    let mut editable = HashMap::new();
    for start in (0..SAVES).map(|i| FIRST + i * BLOCK) {
        let Some((all, used)) = variables(&d[start..start + BLOCK]) else { continue };
        let mut row = Map::new();
        for (name, label, most) in VALUES {
            let Some(r) = all.get(name.as_bytes()) else { continue };
            let text = start + r.start..start + r.end;
            let n = std::str::from_utf8(&d[text.clone()]).ok().and_then(|s| s.strip_suffix(".000000")?.parse::<i64>().ok());
            let Some(n) = n else { continue };
            row.insert(label.into(), n.into());
            editable.insert(format!("/Saves/{}/{label}", saves.len()), places.len());
            places.push(Place { text, most, used: start + used, block: start + BLOCK });
        }
        if !row.is_empty() {
            row.insert("Save".into(), format!("Save {}", (start - FIRST) / BLOCK + 1).into());
            saves.push(Value::Object(row));
        }
    }
    if saves.is_empty() {
        return None;
    }
    let view = Map::from_iter([("Saves".to_string(), Value::Array(saves))]);
    let backend = Saves { data: Arc::new(d.to_vec()), places };
    Some(TreeDoc::new(view.into(), editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as u32).to_le_bytes());
        d.extend(s.as_bytes());
    }

    fn block(points: &str) -> Vec<u8> {
        let mut d = vec![];
        put(&mut d, std::str::from_utf8(TITLE).unwrap());
        d.extend(0.11f32.to_le_bytes());
        put(&mut d, "AutoSave");
        d.extend(3u32.to_le_bytes());
        for (t, k, v) in [(b'B', "#DOOR:Hall", "true"), (b'N', "Player@$ExperiencePoints", points), (b'N', "Player@!LifePotions", "3.000000")] {
            d.push(t);
            put(&mut d, k);
            put(&mut d, v);
        }
        d.resize(BLOCK, 7);
        d
    }

    fn save() -> Vec<u8> {
        let mut d = b"RGMH\x01\0\0\0\x28\x20\0\0".to_vec();
        d.resize(FIRST, 0);
        d.extend(block("950.000000"));
        d.extend(block("155167.000000"));
        d.extend([9; 40]);
        d
    }

    #[test]
    fn changes_both_saves_and_keeps_the_size() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Saves"][1], json!({"Save": "Save 2", "Experience points": 155_167, "Life potions": 3}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Saves/0/Experience points", json!(1_000_000)).unwrap();
        doc.set("/Saves/1/Experience points", json!(0)).unwrap();
        doc.set("/Saves/1/Life potions", json!(5)).unwrap();
        assert!(doc.set("/Saves/1/Life potions", json!(6)).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.len(), d.len());
        assert_eq!(new[FIRST + 2 * BLOCK..], [9; 40]);
        let again = parse(&new).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn a_full_save_does_not_run_over() {
        let mut d = save();
        // The variables fill the whole block.
        let name = "#".repeat(BLOCK - variables(&d[FIRST..FIRST + BLOCK]).unwrap().1 - 13);
        let at = FIRST + variables(&d[FIRST..FIRST + BLOCK]).unwrap().1;
        let mut more = vec![b'S'];
        put(&mut more, &name);
        put(&mut more, "true");
        d.splice(at..FIRST + BLOCK, more);
        let count = FIRST + 4 + TITLE.len() + 4 + 4 + 8;
        d[count] = 4;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Saves/0/Experience points", json!(1_000)).unwrap();
        assert!(doc.to_bytes().is_err());
        doc.set("/Saves/0/Experience points", json!(7)).unwrap();
        assert_eq!(doc.to_bytes().unwrap().len(), d.len());
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save();
        assert!(parse(&d[..FIRST + BLOCK]).is_none());
        assert!(parse(&d[4..]).is_none());
        let mut empty = d.clone();
        empty[FIRST..FIRST + 2 * BLOCK].fill(0);
        assert!(parse(&empty).is_none());
    }
}
