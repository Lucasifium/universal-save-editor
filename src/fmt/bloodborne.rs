//! Bloodborne (a decrypted PS4 save or a shadPS4 save, about 1.25 MB). The file is plain binary and has no
//! checksum once it is decrypted. Everything is found relative to the character name, whose place follows from the
//! appearance block (`FACE`): the inventory starts 34028 + 4 bytes before the block's data and the name 469 bytes
//! before the inventory. Stats sit at fixed distances from the name, the item slots are 16 bytes (a slot number,
//! the item's two id words, the count at +12), the play time (milliseconds) is the word at 0x08.
//!
//! Each box (carried, storage) is a count, 1984 entries of 16 bytes and, after the key items, the last order number
//! given out. An entry holds a handle, the item, the count, and a word with the item's sort number above its order
//! number (12 bits). An item's handle is its own id under 0xB0; a weapon's points at its record in the table that
//! starts at 84: 4096 records of 60 bytes (weapon, armour), 40 (blood gem, rune) or 8 (free). A weapon's id carries
//! its level, and its gem slots open at +1, +3 and +6 in the shapes of `bloodborne_weapons.tsv`.
//!
//! The offsets and the item list follow Bloodborne-save-editor by Noxde (GPL-3.0), ported here with its credit.
//! Health and stamina are shown but not edited: the game keeps current, maximum and base values that include
//! rune bonuses, and the base would have to be written together with the other two.

use super::bytes::le32_or_0;
use super::fields::{open_to, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Bloodborne save";

const NAME_TO_INV: usize = 469;
/// The two boxes, from the name: the count, and the last order number given out.
const BOXES: [(usize, usize); 2] = [(453, 34257), (34737, 68541)];
const SLOTS: usize = 1984;
const RECORDS: usize = 84;
const CLOSED: u32 = 0x8000_0000;
const NAME_TO_AOB: usize = 68545;
const NG: usize = 68831;
const ITEMS: &str = include_str!("data/bloodborne_items.tsv");
/// Items the screen can add: id, sort number, most carried, most in storage, "m" for a material.
const ADD: &str = include_str!("data/bloodborne_add.tsv");
/// Weapons: id, name, gem slot shapes.
const WEAPONS: &str = include_str!("data/bloodborne_weapons.tsv");

/// Where the character name starts (one byte before its first letter), found from the `FACE` appearance block.
fn name_at(d: &[u8]) -> Option<usize> {
    if d.len() < 0x20000 || d.len() > 0x400000 {
        return None;
    }
    let face = d.get(0xF000..d.len() - 4)?.windows(4).position(|w| w == b"FACE")? + 0xF000;
    let inv = (face + 4).checked_sub(4 + 34028)?;
    let name = inv.checked_sub(NAME_TO_INV)?;
    // The storage, the flags and the last stat must lie inside the file.
    (name + NAME_TO_AOB + 364 <= d.len() && name + BOXES[1].1 + 4 <= d.len() && name >= 160).then_some(name)
}

fn text(d: &[u8], name: usize) -> Option<String> {
    let mut s = String::new();
    for i in 0..16 {
        let c = *d.get(name + 1 + 2 * i)?;
        if c == 0 {
            break;
        }
        if !(0x20..0x7f).contains(&c) {
            return None;
        }
        s.push(c as char);
    }
    (!s.is_empty()).then_some(s)
}

/// The six attributes (vitality to arcane) must each be 1 to 99 and the level at least as large as the
/// lowest possible one; the name must read as text.
fn stats_ok(d: &[u8], name: usize) -> bool {
    let at = |rel: isize| le32_or_0(d, (name as isize + rel) as usize);
    [-103, -95, -79, -71, -63, -55].iter().all(|&r| (1..=99).contains(&at(r))) && (1..=9999).contains(&at(-23)) && text(d, name).is_some()
}

pub fn looks(d: &[u8]) -> bool {
    name_at(d).is_some_and(|n| stats_ok(d, n))
}

pub(super) fn put(d: &mut [u8], at: usize, v: u32) {
    if let Some(b) = d.get_mut(at..at + 4) {
        b.copy_from_slice(&v.to_le_bytes());
    }
}

/// Where the entries in use of a box start.
fn entries(d: &[u8], name: usize, place: usize) -> impl Iterator<Item = usize> + '_ {
    let first = name + BOXES[place].0 + 4;
    (0..SLOTS).map(move |i| first + i * 16).filter(|&at| le32_or_0(d, at) != 0)
}

/// The consumables and materials of a box: (entry start, item id).
fn slots(d: &[u8], name: usize, place: usize) -> Vec<(usize, u32)> {
    entries(d, name, place).filter(|&at| le32_or_0(d, at) >> 24 == 0xB0 && le32_or_0(d, at + 4) >> 24 == 0x40).map(|at| (at, le32_or_0(d, at + 4) & 0xFF_FFFF)).collect()
}

struct Addable {
    id: u32,
    sort: u32,
    /// The most of it carried and in storage; 0 where the screen doesn't add it.
    most: [u32; 2],
    material: bool,
}

fn addable() -> impl Iterator<Item = Addable> {
    ADD.lines().filter_map(|l| {
        let mut c = l.split('\t');
        let mut n = || c.next()?.parse::<u32>().ok();
        Some(Addable { id: n()?, sort: n()?, most: [n()?, n()?], material: c.next() == Some("m") })
    })
}

/// The weapon records by handle, or none if the table doesn't read as one.
fn weapon_records(d: &[u8]) -> std::collections::HashMap<u32, usize> {
    let mut out = std::collections::HashMap::new();
    let mut at = RECORDS;
    for _ in 0..4096 {
        let handle = le32_or_0(d, at);
        at += match handle >> 24 {
            0x80 => {
                out.insert(handle, at);
                60
            }
            0x90 => 60,
            0xC0 => 40,
            0 => 8,
            _ => return Default::default(),
        };
    }
    out
}

/// A weapon's name and the shapes of its three gem slots.
fn weapon(id: u32) -> Option<(&'static str, [u32; 3])> {
    let base = id / 10_000 * 10_000;
    WEAPONS.lines().find_map(|l| {
        let mut c = l.split('\t');
        if c.next()?.parse::<u32>().ok()? != base {
            return None;
        }
        let name = c.next()?;
        let mut s = c.next()?.chars().map(|c| c.to_digit(10).unwrap_or(CLOSED));
        Some((name, [s.next()?, s.next()?, s.next()?]))
    })
}

fn add_item(out: &mut [u8], name: usize, place: usize, id: u32, count: u32) -> Result<(), String> {
    let (counter, last) = (name + BOXES[place].0, name + BOXES[place].1);
    let first = counter + 4;
    let order = le32_or_0(out, last).saturating_add(1);
    let sort = addable().find(|a| a.id == id).ok_or(problem!(CantAdd))?.sort;
    let at = (0..SLOTS).map(|i| first + i * 16).find(|&at| le32_or_0(out, at) == 0 && le32_or_0(out, at + 4) == u32::MAX);
    let Some(at) = at.filter(|_| order < 0x1000) else { return Err(problem!(NoRoom, "There's no room for another item").into()) };
    for (i, v) in [0xB000_0000 | id, 0x4000_0000 | id, count, sort << 12 | order].into_iter().enumerate() {
        put(out, at + 4 * i, v);
    }
    let held = le32_or_0(out, counter).saturating_add(1);
    put(out, counter, held);
    put(out, last, order);
    Ok(())
}

fn set_level(out: &mut [u8], at: usize, level: u32) -> Result<(), String> {
    let wrong = "This weapon can't be changed.";
    let record = *weapon_records(out).get(&le32_or_0(out, at)).ok_or(wrong)?;
    let id = le32_or_0(out, at + 4);
    let (_, shapes) = weapon(id).ok_or(wrong)?;
    let id = id / 10_000 * 10_000 + level * 100;
    put(out, at + 4, id);
    put(out, record + 4, id);
    // A slot that is open stays open: it may hold a gem.
    for (i, (shape, from)) in shapes.into_iter().zip([1, 3, 6]).enumerate() {
        let slot = record + 20 + 8 * i;
        if level >= from && le32_or_0(out, slot) == CLOSED {
            put(out, slot, shape);
        }
    }
    Ok(())
}

/// Adds the items that were at 0 and sets the weapon levels.
fn apply(out: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    let name = name_at(out).ok_or(problem!(OtherFile, "not a Bloodborne save"))?;
    for (tag, value) in chosen {
        let mut t = tag.split(':');
        let kind = t.next().unwrap_or_default();
        let mut n = || t.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or_default();
        let (a, b) = (n(), n());
        let value: u32 = value.parse().map_err(|_| problem!(Whole))?;
        match kind {
            "add" if value > 0 => add_item(out, name, a, b as u32, value)?,
            "level" => set_level(out, a, value)?,
            _ => {}
        }
    }
    Ok(())
}

fn item_name(id: u32) -> Option<&'static str> {
    ITEMS.lines().find_map(|l| {
        let (i, n) = l.split_once('\t')?;
        (i.parse::<u32>().ok()? == id).then_some(n)
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let name = name_at(d).filter(|&n| stats_ok(d, n)).ok_or(problem!(OtherFile, "not a Bloodborne save"))?;
    let at = |rel: isize| (name as isize + rel) as usize;
    let mut b = Builder::new(d);
    b.info(&["Hunter", "Name"], text(d, name).unwrap_or_default());
    b.ranged(&["Hunter", "Level"], at(-23), Kind::U32, 1, open_to(9_999));
    b.ranged(&["Hunter", "Blood Echoes"], at(-19), Kind::U32, 0, 4_000_000_000);
    b.ranged(&["Hunter", "Insight"], at(-35), Kind::U32, 0, OPEN);
    // Current, maximum and base values: the base one is the character's own.
    b.info(&["Hunter", "Health"], le32_or_0(d, at(-139)));
    b.info(&["Hunter", "Stamina"], le32_or_0(d, at(-111)));
    for (n, rel) in [("Vitality", -103), ("Endurance", -95), ("Strength", -79), ("Skill", -71), ("Bloodtinge", -63), ("Arcane", -55)] {
        b.ranged(&["Attributes", n], at(rel), Kind::U32, 1, 99);
    }
    b.info(&["Hunter", "Play time (hours)"], (le32_or_0(d, 8) as f64 / 3_600_000.0 * 100.0).round() / 100.0);
    b.info(&["Hunter", "Deaths"], le32_or_0(d, name + NAME_TO_AOB + 360));
    if d.get(name + NG).is_some_and(|&v| v <= 7) {
        b.ranged(&["Hunter", "New Game cycle"], name + NG, Kind::U8, 0, 7);
    }
    let titles = [["Items", "Materials"], ["Stored items", "Stored materials"]];
    for (place, titles) in titles.into_iter().enumerate() {
        let mut seen = std::collections::HashSet::new();
        for (at, id) in slots(d, name, place) {
            let Some(label) = item_name(id) else { continue };
            let known = addable().find(|a| a.id == id);
            let title = titles[usize::from(known.as_ref().is_some_and(|a| a.material))];
            let most = match (known, place) {
                (Some(a), 0) if a.most[0] <= 3 => a.most[0],
                (Some(a), 1) if a.most[1] > 0 => a.most[1],
                (Some(_), _) => 99,
                // Bells, a notebook and the like: one is all there is.
                (None, _) => 1,
            };
            // One entry per item id: a second slot of the same item is left alone.
            if seen.insert(id) {
                b.ranged(&[title, label], at + 8, Kind::U32, 0, i64::from(most.max(le32_or_0(d, at + 8))));
            }
        }
        for a in addable().filter(|a| a.most[place] > 0 && !seen.contains(&a.id)) {
            let most = if place == 0 && a.most[0] > 3 { 99 } else { a.most[place] };
            if let Some(label) = item_name(a.id) {
                b.count(&[titles[usize::from(a.material)], label], 0, 0, i64::from(most), format!("add:{place}:{}", a.id));
            }
        }
    }
    let records = weapon_records(d);
    let mut names = std::collections::HashMap::new();
    for (place, kept) in ["Carried", "Storage"].into_iter().enumerate() {
        for at in entries(d, name, place) {
            let id = le32_or_0(d, at + 4);
            if !records.get(&le32_or_0(d, at)).is_some_and(|&r| le32_or_0(d, r + 4) == id) {
                continue;
            }
            let Some((label, _)) = weapon(id).filter(|_| id % 100 == 0 && id % 10_000 <= 1000) else { continue };
            let n = names.entry(label).and_modify(|n| *n += 1).or_insert(1);
            let row = if *n == 1 { label.to_string() } else { format!("{label} ({n})") };
            b.count(&["Weapons", &row, "Level"], i64::from(id % 10_000 / 100), 0, 10, format!("level:{at}"));
            b.info(&["Weapons", &row, "Kept in"], crate::i18n::tx(kept));
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(apply)).with_note(crate::i18n::tx("Close the game first. This is a decrypted save: the PS4 file must be decrypted first, or it is a shadPS4 save. Changing a real PlayStation Network profile and going online can get the account banned.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(level: u32, vit: u32, echoes: u32, vials: u32) -> Vec<u8> {
        let name = 0x8777;
        let inv = name + NAME_TO_INV;
        let face = inv + 34028 + 4 - 4;
        let mut d = vec![0u8; 0x130000];
        d[8..12].copy_from_slice(&3_600_000u32.to_le_bytes());
        for (i, c) in b"Player".iter().enumerate() {
            d[name + 1 + 2 * i] = *c;
        }
        let put = |d: &mut Vec<u8>, rel: isize, v: u32| {
            let at = (name as isize + rel) as usize;
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        };
        put(&mut d, -23, level);
        put(&mut d, -19, echoes);
        put(&mut d, -35, 40);
        put(&mut d, -139, 500);
        for r in [-103, -95, -79, -71, -63, -55] {
            put(&mut d, r, vit);
        }
        d[face..face + 4].copy_from_slice(b"FACE");
        // Slot 72: item 1000 (Blood Vial), as a consumable.
        for i in 0..SLOTS {
            for (count, _) in BOXES {
                put(&mut d, count as isize + 4 + 16 * i as isize + 4, u32::MAX);
            }
        }
        put(&mut d, 453, 2);
        put(&mut d, 34257, 65);
        // A Hunter Axe at +2: its record and its entry.
        let (axe, id) = (0x8080_0001u32, 5_000_200u32);
        for (at, v) in [(84, axe), (88, id), (104, 1), (112, CLOSED), (120, CLOSED)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in [axe, id, 1, 0x14050 << 12 | 64].into_iter().enumerate() {
            put(&mut d, 457 + 4 * i as isize, v);
        }
        let s = inv + 0x80;
        d[s] = 72;
        d[s + 4..s + 8].copy_from_slice(&[0, 0, 0, 0xB0]);
        d[s + 8..s + 12].copy_from_slice(&[0xE8, 0x03, 0, 0x40]);
        d[s + 12..s + 16].copy_from_slice(&vials.to_le_bytes());
        d
    }

    #[test]
    fn opens_edits_and_leaves_the_rest() {
        let d = made(100, 20, 5000, 7);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Hunter/Name").unwrap(), "Player");
        assert_eq!(doc.view.pointer("/Hunter/Blood Echoes").unwrap(), 5000);
        assert_eq!(doc.view.pointer("/Hunter/Health").unwrap(), 500);
        assert_eq!(doc.view.pointer("/Items/Blood Vial").unwrap(), 7);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Items/Blood Vial", serde_json::Value::from(20)).unwrap();
        doc.set("/Hunter/Blood Echoes", serde_json::Value::from(999_999)).unwrap();
        doc.set("/Attributes/Arcane", serde_json::Value::from(50)).unwrap();
        assert!(doc.set("/Attributes/Arcane", serde_json::Value::from(100)).is_err());
        let out = doc.to_bytes().unwrap();
        let mut want = made(100, 20, 999_999, 20);
        let name = 0x8777;
        want[name - 55..name - 51].copy_from_slice(&50u32.to_le_bytes());
        assert_eq!(out, want);
    }

    #[test]
    fn items_are_added_and_weapons_raised() {
        let d = made(100, 20, 5000, 7);
        let name = 0x8777;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Weapons/Hunter Axe/Level").unwrap(), 2);
        assert_eq!(doc.view.pointer("/Materials/Blood Rock").unwrap(), 0);
        doc.set("/Materials/Blood Rock", serde_json::Value::from(9)).unwrap();
        doc.set("/Stored items/Blood Vial", serde_json::Value::from(600)).unwrap();
        assert!(doc.set("/Stored items/Blood Vial", serde_json::Value::from(601)).is_err());
        doc.set("/Weapons/Hunter Axe/Level", serde_json::Value::from(6)).unwrap();
        let out = doc.to_bytes().unwrap();
        // The second entry was free.
        let entry = |at: usize| [0, 4, 8, 12].map(|i| le32_or_0(&out, name + at + i));
        assert_eq!(entry(473), [0xB000_0BD6, 0x4000_0BD6, 9, 0x138A8 << 12 | 66]);
        assert_eq!([le32_or_0(&out, name + 453), le32_or_0(&out, name + 34257)], [3, 66]);
        assert_eq!(entry(34741), [0xB000_03E8, 0x4000_03E8, 600, 0x2710 << 12 | 1]);
        assert_eq!([le32_or_0(&out, name + 34737), le32_or_0(&out, name + 68541)], [1, 1]);
        // The axe gains its two missing slots, in both places its id is kept.
        assert_eq!([le32_or_0(&out, 88), le32_or_0(&out, name + 461)], [5_000_600, 5_000_600]);
        assert_eq!([le32_or_0(&out, 104), le32_or_0(&out, 112), le32_or_0(&out, 120)], [1, 1, 2]);
        let again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        assert_eq!(out.len(), d.len());
    }

    #[test]
    fn other_files_are_not_opened() {
        assert!(!looks(&vec![0u8; 0x130000]));
        let mut d = made(100, 20, 1, 1);
        d[0x8777 - 103] = 0;
        d[0x8777 - 102] = 0;
        assert!(!looks(&d));
        assert!(parse(&d).is_err());
    }

    #[test]
    fn sample_saves_round_trip_and_edit() {
        let Ok(dir) = std::env::var("BLOODBORNE_SAMPLES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let d = std::fs::read(f.path()).unwrap();
            if !looks(&d) {
                continue;
            }
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Hunter/Blood Echoes", serde_json::Value::from(123_456)).unwrap();
            let mut n = 1;
            for title in ["Items", "Materials", "Stored items", "Stored materials", "Weapons"] {
                let names: Vec<String> = doc.view[title].as_object().map_or(vec![], |m| m.keys().cloned().collect());
                for name in names {
                    let name = name.replace('~', "~0").replace('/', "~1");
                    let (path, v) = if title == "Weapons" { (format!("/{title}/{name}/Level"), 10) } else { (format!("/{title}/{name}"), 1) };
                    doc.set(&path, serde_json::Value::from(v)).unwrap();
                    n += 1;
                }
            }
            let out = doc.to_bytes().unwrap();
            eprintln!("{:?}: {n} values set", f.path());
            assert_eq!(out.len(), d.len());
            assert_eq!(parse(&out).unwrap().view, doc.view);
            if let Ok(dir) = std::env::var("SAVE_OUT") {
                std::fs::write(std::path::Path::new(&dir).join(f.file_name()), &out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(20, 15, 1000, 5), 30);
    }
}
