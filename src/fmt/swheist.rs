//! SteamWorld Heist `savegame_<slot>.dat`: 1, the CRC-32 of the rest, 3, two play times, then
//! plain fields and lists (counts and text lengths as LEB128 numbers). Layout from CJ Kucera's
//! swh_savegame (BSD licence). Reading stops after the inventory, the last part with a use here.

use crate::tree::{int_in, Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "SteamWorld Heist save";
/// The tenth and last level. A character gets the abilities of a level on reaching it after a
/// mission, so an edit stops one point short of it.
const TOP_EXPERIENCE: u32 = 20_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Limit {
    Open,
    Most(u32),
    /// The inventory can't be smaller than what is in it.
    AtLeast(u32),
}

#[derive(Clone, Debug)]
struct Heist {
    raw: Vec<u8>,
    spots: Vec<(usize, Limit)>,
}

fn written(limit: Limit, v: &Value) -> Result<[u8; 4], String> {
    let n = match limit {
        Limit::Open => int_in(v, 0, i32::MAX as i128, "this number")?,
        Limit::Most(m) => int_in(v, 0, m as i128, "this number")?,
        Limit::AtLeast(m) => match v.as_i64() {
            Some(n) if n < m as i64 => return Err(format!("Must be at least {m}: that many items are in it")),
            Some(n) if n > 9999 => return Err("That is too large".into()),
            Some(n) => n as i128,
            None => return Err("Must be a whole number".into()),
        },
    };
    Ok((n as u32).to_le_bytes())
}

impl Backend for Heist {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let mut patches = Patches::default();
        for (leaf, v) in changes {
            let (at, limit) = *self.spots.get(*leaf).ok_or("couldn't locate an edited value")?;
            patches.add(at, at + 4, written(limit, v)?.to_vec());
        }
        let mut out = patches.apply(&self.raw)?;
        let sum = super::borderlands::crc32(&out[5..]);
        out[1..5].copy_from_slice(&sum.to_le_bytes());
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        written(self.spots.get(leaf).ok_or("missing value")?.1, v).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn skip(&mut self, n: usize) -> Option<()> {
        self.at = self.at.checked_add(n).filter(|e| *e <= self.d.len())?;
        Some(())
    }

    /// A number and where it is.
    fn u32(&mut self) -> Option<(usize, u32)> {
        let at = self.at;
        let b = self.d.get(at..at + 4)?.try_into().ok()?;
        self.at += 4;
        Some((at, u32::from_le_bytes(b)))
    }

    fn count(&mut self) -> Option<usize> {
        let (mut n, mut shift) = (0usize, 0);
        loop {
            let b = *self.d.get(self.at)?;
            self.at += 1;
            n |= ((b & 0x7F) as usize) << shift;
            shift += 7;
            if b < 0x80 {
                return Some(n);
            }
            (shift < 28).then_some(())?;
        }
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.count()?;
        let at = self.at;
        self.skip(n)?;
        self.d.get(at..at + n)
    }

    fn each(&mut self, mut one: impl FnMut(&mut Self) -> Option<()>) -> Option<usize> {
        let n = self.count()?;
        for _ in 0..n {
            one(self)?;
        }
        Some(n)
    }

    fn texts(&mut self) -> Option<Vec<&'a [u8]>> {
        let mut out = vec![];
        self.each(|r| r.text().map(|t| out.push(t)))?;
        Some(out)
    }

    fn numbers(&mut self) -> Option<usize> {
        self.each(|r| r.skip(4))
    }

    /// Hats and inventory: an id and a name each.
    fn items(&mut self) -> Option<usize> {
        self.each(|r| {
            r.skip(4)?;
            r.text().map(|_| ())
        })
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && d[0] == 1 && d[5] == 3 && matches!(&d[22..26], [4..=12, rest @ ..] if rest.is_ascii()) && d[1..5] == super::borderlands::crc32(&d[5..]).to_le_bytes()
}

/// `sally_bolt` as "Sally Bolt".
fn name(id: &[u8]) -> String {
    let words = String::from_utf8_lossy(id).split('_').map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    }).collect::<Vec<_>>();
    words.join(" ")
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let mut r = Reader { d, at: 22 };
    let difficulty = r.text()?;
    r.skip(12)?; // area, difficulty number, one unknown
    let stars = r.u32()?.1;
    let turns = r.u32()?.1;
    r.skip(6)?; // new game plus, version
    r.texts()?;
    r.texts()?;
    r.skip(2)?;
    let mut experience: Vec<(&[u8], usize, u32)> = vec![];
    r.each(|r| {
        let who = r.text()?;
        r.skip(1)?;
        r.each(|r| {
            let (what, (at, n)) = (r.text()?, r.u32()?);
            if what == b"upgrades" {
                experience.push((who, at, n));
            }
            Some(())
        })?;
        r.text().map(|_| ())
    })?;
    r.skip(1)?;
    r.each(|r| {
        // A mission: its name, bytes, name again and objectives.
        r.text()?;
        let n = r.count()?;
        r.skip(n)?;
        r.text()?;
        r.skip(2)?;
        r.each(|r| {
            r.skip(1)?;
            r.text()?;
            r.skip(20)?;
            r.numbers()?;
            r.skip(9)
        })
        .map(|_| ())
    })?;
    r.skip(5)?;
    r.each(|r| {
        r.text()?;
        r.skip(1)?;
        r.numbers()?;
        r.skip(10)
    })?;
    r.skip(1)?;
    let (water_at, water) = r.u32()?;
    r.texts()?;
    r.skip(5)?; // an empty list, the last item id
    r.each(|r| r.skip(21))?; // what each character carries
    r.numbers()?;
    r.numbers()?;
    r.skip(1)?;
    r.items()?;
    let crew = r.texts()?;
    r.skip(4)?;
    r.numbers()?;
    r.skip(1)?;
    let hats = r.items()?;
    r.texts()?;
    r.skip(4)?;
    r.numbers()?;
    r.skip(1)?;
    let held = r.items()?;
    r.texts()?;
    let (room_at, room) = r.u32()?;
    // The lists line up: the room is there for what is held.
    (room as usize >= held && room < 10_000 && !crew.is_empty()).then_some(())?;

    let mut spots = vec![(water_at, Limit::Open), (room_at, Limit::AtLeast(held as u32))];
    let mut editable = HashMap::from([("/Ship/Water".to_string(), 0), ("/Ship/Inventory size".to_string(), 1)]);
    let mut rows = vec![];
    for who in crew {
        let mut row = Map::from_iter([("Name".to_string(), name(who).into())]);
        // A character who has not earned any yet has no such number.
        if let Some(&(_, at, n)) = experience.iter().find(|e| e.0 == who) {
            editable.insert(format!("/Crew/{}/Experience", rows.len()), spots.len());
            spots.push((at, Limit::Most(n.max(TOP_EXPERIENCE - 1))));
            row.insert("Experience".into(), n.into());
        }
        rows.push(Value::Object(row));
    }
    let view = json!({
        "Ship": {
            "Water": water,
            "Inventory size": room,
            "Items held": held,
            "Hats": hats,
            "Stars": stars,
            "Turns taken": turns,
            "Difficulty": String::from_utf8_lossy(difficulty),
        },
        "Crew": rows,
    });
    Some(TreeDoc::new(view, editable, KIND, Box::new(Heist { raw: d.to_vec(), spots })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(water: u32, experience: u32, room: u32) -> Vec<u8> {
        let t = |s: &str| [&[s.len() as u8], s.as_bytes()].concat();
        let mut d = vec![1, 0, 0, 0, 0, 3];
        d.extend([0; 16]);
        d.extend(t("Elite"));
        d.extend([0; 12]);
        d.extend(142u32.to_le_bytes());
        d.extend(2471u32.to_le_bytes());
        d.extend([0; 10]);
        d.extend([2]);
        for (who, more) in [("sally_bolt", true), ("ghost", false)] {
            d.extend(t(who));
            d.extend([0, more as u8]);
            if more {
                d.extend(t("upgrades"));
                d.extend(experience.to_le_bytes());
            }
            d.extend(t(who));
        }
        d.extend([0; 1 + 1 + 5 + 1 + 1]);
        d.extend(water.to_le_bytes());
        d.extend([0; 1 + 5 + 1 + 1 + 1 + 1 + 1]);
        d.push(2);
        d.extend(t("sally_bolt"));
        d.extend(t("ghost"));
        d.extend([0; 4 + 1 + 1]);
        d.extend([1, 9, 0, 0, 0]);
        d.extend(t("captain"));
        d.extend([0; 1 + 4 + 1 + 1]);
        // A count over 127 takes two bytes.
        d.extend([0x82, 1]);
        for i in 0..130u32 {
            d.extend(i.to_le_bytes());
            d.extend(t("gun"));
        }
        d.push(0);
        d.extend(room.to_le_bytes());
        d.extend(b"the rest");
        let sum = crate::fmt::borderlands::crc32(&d[5..]);
        d[1..5].copy_from_slice(&sum.to_le_bytes());
        d
    }

    #[test]
    fn water_experience_and_room_change_with_the_sum() {
        let d = file(500, 1200, 140);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Crew"], json!([{ "Name": "Sally Bolt", "Experience": 1200 }, { "Name": "Ghost" }]));
        assert_eq!((&t.view["Ship"]["Hats"], &t.view["Ship"]["Items held"]), (&json!(1), &json!(130)));
        t.set("/Ship/Water", 90_000.into()).unwrap();
        t.set("/Crew/0/Experience", 19_999.into()).unwrap();
        t.set("/Ship/Inventory size", 200.into()).unwrap();
        assert!(t.set("/Crew/0/Experience", 20_000.into()).is_err());
        assert!(t.set("/Ship/Inventory size", 129.into()).is_err());
        assert_eq!(t.to_bytes().unwrap(), file(90_000, 19_999, 200));
        assert!(parse(&d[..200]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("file", &file(500, 1200, 140), 30);
    }
}
