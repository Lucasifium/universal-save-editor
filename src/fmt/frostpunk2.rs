//! Frostpunk 2: an Unreal save head, then the world as packed pieces. Every object of the world
//! writes its values with the names spelled out, so the stockpiles and the communities are
//! looked up by name.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_pieces;
use crate::tree::TreeDoc;
use memchr::memmem;
use std::collections::HashMap;
use std::ops::Range;

pub const KIND: &str = "Frostpunk 2 save";

const CLASS: &[u8] = b"/Script/SaveSystem.ElbSaveGame\0";
/// The mark each packed piece begins with.
const PIECE: &[u8] = b"\xC1\x83\x2A\x9E\x22\x22\x22\x22";
/// The world of a long game is about 60 MB.
const MOST: usize = 400 << 20;

/// The names the game shows, by the ends of the resource paths.
const RESOURCES: &[(&str, &str)] = &[
    ("Core_Heatnotes", "Heatstamps"),
    ("Core_FoodResource", "Food"),
    ("Core_MaterialsResource", "Materials"),
    ("Core_PrefabsResource", "Prefabs"),
    ("Core_GoodsResource", "Goods"),
    ("CoalResource", "Coal"),
    ("OilResource", "Oil"),
    ("SteamResource", "Steam"),
    ("CoresResource", "Steam cores"),
    ("Core_Relics", "Relics"),
];

pub fn looks(d: &[u8]) -> bool {
    memmem::find(&d[..d.len().min(200)], CLASS).is_some()
}

/// Where the pieces begin; the four bytes before them hold their size.
fn pieces(d: &[u8]) -> Option<usize> {
    let at = memmem::find(d, PIECE)?;
    (u32_at(d, at.checked_sub(4)?)? as usize == d.len() - at).then_some(at)
}

fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let Some(at) = pieces(file) else { return file.to_vec() };
    let packed = ue_pieces::pack(new).unwrap_or_default();
    [&file[..at - 4], &(packed.len() as u32).to_le_bytes(), &packed].concat()
}

/// A text with its length in front, and the place after it.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = u32_at(d, at)? as i32;
    let from = at + 4;
    let size = if n < 0 { n.unsigned_abs() as usize * 2 } else { n as usize };
    let end = from.checked_add(size)?;
    let s = d.get(from..end)?;
    let read = if n < 0 {
        let units: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(s).into_owned()
    };
    Some((read.trim_end_matches('\0').to_string(), end))
}

/// After a name: it is spelled out the first time an object uses it, and one byte after that.
fn past_name(d: &[u8], at: usize) -> Option<usize> {
    if *d.get(at)? == 0 {
        text(d, at + 1).map(|(_, end)| end)
    } else {
        Some(at + 1)
    }
}

/// After the type of a value whose name ends at `at`: where the value is.
fn value(d: &[u8], at: usize) -> Option<Range<usize>> {
    let mut at = past_name(d, at)?;
    let inner = u32_at(d, at)?;
    at += 4;
    for _ in 0..inner.min(2) {
        at = past_name(d, at)? + 4;
    }
    let size = u32_at(d, at)? as usize;
    // One byte of flags after the size; none of them is set for these values.
    let from = at + 5;
    (inner <= 2 && *d.get(at + 4)? == 0 && from + size <= d.len()).then_some(from..from + size)
}

/// A list of resources: how many entries to drop, how many there are, then each path and number.
fn resources(d: &[u8], v: Range<usize>) -> Option<Vec<(String, usize)>> {
    if u32_at(d, v.start)? != 0 {
        return None;
    }
    let mut at = v.start + 8;
    let mut out = vec![];
    for _ in 0..u32_at(d, v.start + 4)?.min(1000) {
        if u32_at(d, at)? != 0 {
            return None;
        }
        let (path, end) = text(d, at + 4)?;
        out.push((resource(&path), end));
        at = end + 4;
    }
    (at == v.end).then_some(out)
}

fn resource(path: &str) -> String {
    let id = path.rsplit('.').next().unwrap_or(path).trim_start_matches("DA_");
    let known = RESOURCES.iter().find(|r| r.0 == id).map(|r| r.1.to_string());
    known.unwrap_or_else(|| crate::game_ui::words(id.trim_start_matches("Core_").trim_end_matches("Resource").trim_end_matches('_')))
}

/// The English text of a name.
fn called(d: &[u8], at: usize) -> Option<String> {
    let v = value(d, at)?;
    // Flags, the kind of text (0: a translated one), its group, its key and the text.
    if *d.get(v.start + 4)? != 0 {
        return None;
    }
    let (_, at) = text(d, v.start + 5)?;
    let (_, at) = text(d, at)?;
    text(d, at).map(|t| t.0)
}

/// The object the values at `at` belong to: its path follows them.
fn owner(d: &[u8], at: usize) -> Option<&[u8]> {
    const LEVEL: &[u8] = b"PersistentLevel.";
    let near = &d[at..d.len().min(at + 20_000)];
    let path = &near[memmem::find(near, LEVEL)? + LEVEL.len()..];
    Some(&path[..path.iter().position(|&c| c == b'.' || c == 0)?])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = pieces(d).and_then(|at| ue_pieces::unpack(&d[at..], MOST)).ok_or(problem!(Missing, "The city was not found in this save"))?;
    let mut b = Builder::new(&raw);
    let mut places = 0;
    for at in memmem::find_iter(&raw, b"\x06\0\0\0Stock\0") {
        let Some(stock) = value(&raw, at + 10).and_then(|v| resources(&raw, v)) else { continue };
        // New London, or the city of the scenario, comes first.
        let colony = format!("Colony {places}");
        for (name, at) in stock {
            if places == 0 {
                b.ranged(&["Stockpile", &name], at, Kind::I32, 0, i32::MAX as i64);
            } else {
                b.ranged(&["Colonies", &colony, &name], at, Kind::I32, 0, i32::MAX as i64);
            }
        }
        places += 1;
    }
    let named: HashMap<_, _> = memmem::find_iter(&raw, b"\x0B\0\0\0IngameName\0")
        .filter_map(|at| Some((owner(&raw, at)?, called(&raw, at + 15)?)))
        .collect();
    for at in memmem::find_iter(&raw, b"\x05\0\0\0Size\0") {
        let Some(v) = value(&raw, at + 9).filter(|v| v.len() == 4) else { continue };
        if memmem::find(&raw[at.saturating_sub(80)..at], b"MaxSize\0").is_none() {
            continue;
        }
        if let Some(name) = owner(&raw, at).and_then(|o| named.get(o)) {
            b.info(&["Communities", name], u32_at(&raw, v.start).unwrap_or(0));
        }
    }
    if places == 0 {
        return Err(problem!(Missing, "The stockpile was not found in this save").into());
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn name(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn new_name(s: &str) -> Vec<u8> {
        [vec![0], name(s)].concat()
    }

    fn save() -> Vec<u8> {
        let stock = |list: &[(&str, i32)]| {
            let mut v = [0u32.to_le_bytes(), (list.len() as u32).to_le_bytes()].concat();
            for (id, n) in list {
                v.extend([&[0; 4][..], &name(&format!("/Game/{id}.{id}")), &n.to_le_bytes()].concat());
            }
            [new_name("Stock"), new_name("MapProperty"), b"\x02\0\0\0\x02\0\0\0\0".to_vec(), new_name("IntProperty"), vec![0; 4], (v.len() as u32).to_le_bytes().to_vec(), vec![0], v].concat()
        };
        let number = |n: i32| [&b"\x04\0\0\0\0\x04\0\0\0\0"[..], &n.to_le_bytes()].concat();
        let called = [vec![0; 5], name(""), name("KEY"), name("New Londoners")].concat();
        let world = [
            b"object".to_vec(),
            stock(&[("DA_Core_Heatnotes", 500), ("DA_CoalResource", 20)]),
            stock(&[("DA_OilResource", 7)]),
            new_name("IngameName"),
            new_name("TextProperty"),
            vec![0; 4],
            (called.len() as u32).to_le_bytes().to_vec(),
            vec![0],
            called,
            name("/Game/Level:PersistentLevel.CommunityActor_1.PXElement_1"),
            new_name("MaxSize"),
            number(900),
            new_name("Size"),
            number(850),
            name("/Game/Level:PersistentLevel.CommunityActor_1.PXSize_1"),
        ]
        .concat();
        let packed = ue_pieces::pack(&world).unwrap();
        [&name("ChapterSave_1")[..], &[4, 0, 0, 0, 1, 0, 0, 0], &name("/Script/SaveSystem.ElbSaveGame"), b"head", &(packed.len() as u32).to_le_bytes(), &packed].concat()
    }

    #[test]
    fn stockpiles_change_and_the_size_follows() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(
            *t.view,
            json!({"Stockpile": {"Heatstamps": 500, "Coal": 20}, "Colonies": {"Colony 1": {"Oil": 7}}, "Communities": {"New Londoners": 850}})
        );
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Stockpile/Heatstamps", json!(123_456)).unwrap();
        t.set("/Colonies/Colony 1/Oil", json!(8)).unwrap();
        assert!(t.set("/Stockpile/Coal", json!(-1)).is_err());
        let new = t.to_bytes().unwrap();
        assert_eq!(*parse(&new).unwrap().view, *t.view);
        assert!(parse(&d[..d.len() - 1]).is_err());
    }
}
