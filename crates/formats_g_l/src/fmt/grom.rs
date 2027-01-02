//! Grom (`saves\saveN.bin`): the running game as named values, each with the length of its name
//! and of its data before it.
//!
//! Every thing in the game starts with its number and name. A character has health, and what they
//! have in their hands comes right after them, then the table of their weapon skills. An item knows
//! the address of its owner, how many of it are there and how many fit in one stack. Only the things
//! of the travelling heroes are shown.

use super::bytes::{le32, u32_at};
use super::fields::{read, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::ops::Range;

pub const KIND: &str = "Grom save";

const HEAD: &[u8] = b"\x07\0\0\0version\x04\0\0\0";
/// How many values the head has, how many bytes they take, then the first one.
const HEAD_AT: usize = 8;
/// Every thing starts with this value.
const START: &[u8] = b"\x08\0\0\0objectId\x04\0\0\0";

const HEROES: [(&str, &str); 5] = [("grom", "Grom"), ("petr", "Petr"), ("hans", "Hans"), ("margaret", "Margaret"), ("dakpa", "Dakpa")];

/// Weapons by the short name the skills table has.
const SKILLS: [(&str, &str); 12] = [
    ("rif", "Rifle"), ("par", "Mauser pistol"), ("mp4", "MP40"), ("blu", "Blunderbuss"), ("cut", "Sawn-off shotgun"), ("swd", "Sword"), ("knf", "Knife"), ("grn", "Grenade"), ("grs", "Small grenade"), ("pfs", "Panzerfaust"),
    ("mde", "Mine detector"), ("drd", "Dorje"),
];

const ITEMS: [(&str, &str); 15] = [
    ("ammoblun", "Blunderbuss charges"), ("ammocut", "Sawn-off shotgun shells"), ("ammorifl", "Rifle clips"), ("ammomp40", "MP40 magazines"), ("ammomaus", "Mauser clips"), ("healthst", "Stone of Life"), ("medkits", "Medical pack"),
    ("medkitm", "First-aid kit"), ("knife", "Knives"), ("grennor", "Grenades"), ("grensml", "Small grenades"), ("pfausmis", "Panzerfausts"), ("can", "Canned food"), ("bread", "Bread"), ("alkohol", "Whisky"),
];

fn named<'a>(list: &[(&str, &'a str)], code: &str) -> Option<&'a str> {
    list.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

struct Thing<'a> {
    name: &'a str,
    /// All of its values.
    at: Range<usize>,
}

/// Where the data of the value `name` starts, when it is `size` bytes long.
fn value(d: &[u8], within: Range<usize>, name: &str, size: Option<usize>) -> Option<Range<usize>> {
    let key = [&(name.len() as u32).to_le_bytes(), name.as_bytes()].concat();
    let at = within.start + memmem::find(&d[within.clone()], &key)? + key.len();
    let long = u32_at(d, at)? as usize;
    let end = (at + 4).checked_add(long).filter(|e| *e <= within.end)?;
    size.is_none_or(|s| s == long).then_some(at + 4..end)
}

fn things(d: &[u8]) -> Vec<Thing<'_>> {
    let starts: Vec<usize> = memmem::find_iter(d, START).collect();
    let ends = starts.iter().copied().skip(1).chain([d.len()]);
    let thing = |(at, end): (usize, usize)| {
        // The name has its own length before it, inside the value.
        let name = value(d, at..end, "objectName", None)?;
        let name = std::str::from_utf8(d.get(name.start + 4..name.end)?).ok()?;
        Some(Thing { name, at: at..end })
    };
    starts.iter().copied().zip(ends).filter_map(thing).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.get(HEAD_AT..HEAD_AT + HEAD.len()) == Some(HEAD) && memmem::find(d, START).is_some()
}

/// A health of one hero, up to the most this hero has. The game keeps the amount that rest brings
/// back beside it; both are the same outside of a fight.
fn health(b: &mut Builder, d: &[u8], hero: &Thing, name: &str) -> Option<()> {
    let float = |at: usize| read(d, at, Kind::F32, false)?.as_f64();
    let [now, back, most] = ["hp", "hpMaxAct", "hpMax"].map(|n| value(d, hero.at.clone(), n, Some(4)).map(|r| r.start));
    let (now, most) = (now?, float(most?)?);
    if !(1.0..=100_000.0).contains(&most) || !(0.0..=most).contains(&float(now)?) {
        return None;
    }
    let path = ["Heroes", name, "Health"];
    b.ranged(&path, now, Kind::F32, 1, most as i64)?;
    if let Some(back) = back.filter(|at| le32(d, *at) == le32(d, now)) {
        b.mirror(&path, back);
    }
    b.info(&["Heroes", name, "Most health"], most as i64);
    Some(())
}

/// A row of the skills table: 32 bytes of name, the level, the most for now and the most ever.
const ROW: usize = 60;

fn skills(b: &mut Builder, d: &[u8], held: &Thing, name: &str) -> Option<()> {
    let table = value(d, held.at.clone(), "weaponStatistics", None)?;
    let rows = u32_at(d, table.start)? as usize;
    if table.len() != 4 + rows.checked_mul(ROW)? {
        return None;
    }
    for row in (0..rows).map(|i| table.start + 4 + i * ROW) {
        let code = std::str::from_utf8(&d[row..row + 3]).unwrap_or_default();
        let (level, most) = (le32(d, row + 32), le32(d, row + 36));
        if let Some(skill) = named(&SKILLS, code).filter(|_| (1..=100).contains(&most) && level <= most) {
            b.ranged(&["Weapon skills", name, skill], row + 32, Kind::I32, 0, most.into());
        }
    }
    Some(())
}

/// The address of who has an item: 1, the address, then the length and the mark of a reference.
fn owner(d: &[u8], item: &Thing) -> Option<u32> {
    let at = value(d, item.at.clone(), "owner", Some(17))?.start;
    u32_at(d, at + 1).filter(|_| d[at] == 1 && &d[at + 9..at + 13] == b"*ref")
}

fn item(b: &mut Builder, d: &[u8], item: &Thing, heroes: &[(u32, &str)], seen: &mut Vec<String>) -> Option<()> {
    let who = owner(d, item)?;
    let hero = heroes.iter().find(|h| h.0 == who)?.1;
    let [have, most] = ["quantity", "maxQuantity"].map(|n| value(d, item.at.clone(), n, Some(4)).map(|r| r.start));
    let (have, most) = (have?, le32(d, most?));
    let count = le32(d, have);
    if item.name == "money" {
        b.info(&["Heroes", hero, "Gold"], count);
        return Some(());
    }
    if (1..=1000).contains(&most) && (1..=most).contains(&count) {
        let name = named(&ITEMS, item.name).unwrap_or(item.name);
        let path = format!("{hero}: {name}");
        let nth = seen.iter().filter(|s| **s == path).count() + 1;
        seen.push(path.clone());
        let path = if nth == 1 { path } else { format!("{path} ({nth})") };
        b.ranged(&["Items", &path], have, Kind::I32, 1, most.into());
    }
    Some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Grom save").into());
    }
    let things = things(d);
    let mut b = Builder::new(d);
    let mut heroes = vec![];
    for (i, t) in things.iter().enumerate() {
        let Some(name) = named(&HEROES, t.name).filter(|n| !heroes.iter().any(|(_, h)| h == n)) else { continue };
        if health(&mut b, d, t, name).is_none() {
            continue;
        }
        if let Some((held, who)) = things.get(i + 1).and_then(|held| Some((held, owner(d, held)?))) {
            heroes.push((who, name));
            skills(&mut b, d, held, name);
        }
    }
    let mut seen = vec![];
    for t in &things {
        item(&mut b, d, t, &heroes, &mut seen);
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "no hero in this save").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn val(name: &str, data: &[u8]) -> Vec<u8> {
        [&(name.len() as u32).to_le_bytes(), name.as_bytes(), &(data.len() as u32).to_le_bytes(), data].concat()
    }

    fn thing(id: u32, name: &str, rest: &[Vec<u8>]) -> Vec<u8> {
        let name = [&(name.len() as u32).to_le_bytes(), name.as_bytes()].concat();
        [val("objectId", &id.to_le_bytes()), val("objectName", &name), rest.concat()].concat()
    }

    fn sample() -> Vec<u8> {
        let row = |code: &str, level: i32, most: u32| {
            let mut r = vec![0; ROW];
            r[..3].copy_from_slice(code.as_bytes());
            r[32..36].copy_from_slice(&level.to_le_bytes());
            r[36..40].copy_from_slice(&most.to_le_bytes());
            r
        };
        let table = [2u32.to_le_bytes().to_vec(), row("rif", 4, 10), row("mde", -1, 0)].concat();
        let hp = |n: f32| n.to_le_bytes();
        let hero = thing(7, "grom", &[val("hp", &hp(179.5)), val("hpMax", &hp(250.0)), val("hpMaxAct", &hp(179.5))]);
        let owned = |by: u32, name: &str, n: u32, most: u32| {
            let owner = [&[1][..], &by.to_le_bytes(), &[4, 0, 0, 0], b"*ref", &[0; 4]].concat();
            thing(50 + n, name, &[val("owner", &owner), val("quantity", &n.to_le_bytes()), val("maxQuantity", &most.to_le_bytes())])
        };
        let held = [owned(7, "rifle", 0, 0), val("weaponStatistics", &table)].concat();
        let first = val("version", &10u32.to_le_bytes());
        let head = [1u32.to_le_bytes(), (first.len() as u32).to_le_bytes()].concat();
        [head, first, hero, held, owned(7, "medkits", 2, 10), owned(7, "medkits", 10, 10), owned(8, "bread", 3, 10), owned(7, "money", 297, 0)].concat()
    }

    #[test]
    fn health_skills_and_items_change_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Heroes"]["Grom"]["Gold"], 297);
        assert_eq!(doc.view["Weapon skills"]["Grom"]["Rifle"], 4);
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 2);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Heroes/Grom/Health", 250.into()).unwrap();
        doc.set("/Weapon skills/Grom/Rifle", 10.into()).unwrap();
        doc.set("/Items/Grom: Medical pack", 10.into()).unwrap();
        assert!(doc.set("/Items/Grom: Medical pack (2)", 11.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let full = 250f32.to_le_bytes();
        assert_eq!(memmem::find_iter(&out, &full).count(), 3);
        assert_eq!(parse(&out).unwrap().view["Items"]["Grom: Medical pack"], 10);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0x55;
            let _ = parse(&x);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save1.bin", &sample(), 30);
    }
}
