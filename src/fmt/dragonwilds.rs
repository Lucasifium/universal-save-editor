//! RuneScape: Dragonwilds worlds (`*.sav` in `SaveGames`): `SAVE` chunks, each a four-letter name, its length and
//! its data. `INFO` holds the world's settings by name (`CINF`: names, offsets, values), `GLOB` keeps them again
//! as engine properties, and what lies in chests is JSON text inside the objects under `LVLS`.
//!
//! The JSON is written with a tab for every level, so a longer number takes the place of white space and no
//! length in the file moves.

use super::bytes::u32_at;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "RuneScape: Dragonwilds world";

/// The most a slot takes here. The game sets a lower limit for most things and keeps what is over it.
const MOST: i64 = 9_999;

/// The settings that are on or off, kept as 1 or 0 in a float.
const SWITCHES: [&str; 5] =
    ["AI.DisableAggressiveAI", "Environment.FriendlyFire", "Player.NoBuildingStability", "Progression.AllBuildingPiecesUnlocked", "Progression.AllCraftingRecipesUnlocked"];

fn item_name(id: &str) -> Option<&'static str> {
    static NAMES: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| crate::packed_text!("fmt/data/dragonwilds_items.tsv").lines().filter_map(|l| l.split_once('\t')).collect()).get(id).copied()
}

/// The data of the chunk `name` among the chunks in `within`.
fn chunk(d: &[u8], within: Range<usize>, name: &[u8; 4]) -> Option<Range<usize>> {
    let mut at = within.start;
    while at + 8 <= within.end {
        let data = at + 8..(at + 8).checked_add(u32_at(d, at + 4)? as usize)?;
        if data.end > within.end {
            return None;
        }
        if &d[at..at + 4] == name {
            return Some(data);
        }
        at = data.end;
    }
    None
}

/// A text with its length in front, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = (at + 4).checked_add(u32_at(d, at)? as usize)?;
    let s = d.get(at + 4..end)?.strip_suffix(&[0])?;
    Some((std::str::from_utf8(s).ok()?, end))
}

/// The world's settings: the name and where the value starts.
fn info(d: &[u8]) -> Option<Vec<(&str, usize)>> {
    let all = chunk(d, 8..d.len(), b"INFO")?;
    let cinf = all.start + memchr::memmem::find(&d[all.clone()], b"CINF")?;
    // The length of this chunk counts itself.
    let n = u32_at(d, cinf + 8)? as usize;
    if n > 200 {
        return None;
    }
    let mut at = cinf + 12;
    let mut names = Vec::with_capacity(n);
    for _ in 0..n {
        let (name, end) = text(d, at)?;
        names.push(name);
        at = end;
    }
    // Every list has its length in front.
    if u32_at(d, at)? as usize != n {
        return None;
    }
    let values = at + 4 + 4 * n + 4;
    names.into_iter().enumerate().map(|(i, name)| Some((name, values.checked_add(u32_at(d, at + 4 + 4 * i)? as usize)?))).collect()
}

/// The difficulty settings and every place each one is kept in.
fn settings(d: &[u8]) -> Option<Vec<(String, Vec<usize>)>> {
    let glob = chunk(d, 8..d.len(), b"GLOB")?;
    let mut out = vec![];
    for (name, at) in info(d)? {
        let Some(short) = name.strip_prefix("Difficulty.") else { continue };
        let mut places = vec![at];
        let key = [name.as_bytes(), b"\0\x05\0\0\0None\0"].concat();
        places.extend(memchr::memmem::find_iter(&d[glob.clone()], &key).map(|i| glob.start + i + key.len()));
        if places.iter().all(|&p| u32_at(d, p).is_some()) {
            out.push((short.to_string(), places));
        }
    }
    Some(out)
}

/// A JSON text that holds the slots of a chest, and the name of the object it belongs to.
fn boxes(d: &[u8]) -> Vec<(Range<usize>, &'static str)> {
    let mut out: Vec<(Range<usize>, &'static str)> = vec![];
    for hit in memchr::memmem::find_iter(d, b"\"MaxSlotIndex\"") {
        let head = b"{\r\n\t\"Version\"";
        let Some(start) = memchr::memmem::rfind(&d[..hit], head).filter(|&s| s >= 4) else { continue };
        let Some(len) = u32_at(d, start - 4).map(|n| n as usize) else { continue };
        let end = start.saturating_add(len).saturating_sub(1);
        if end <= hit || d.get(end) != Some(&0) || d[end - 1] != b'}' || out.last().is_some_and(|(r, _)| r.end > start) {
            continue;
        }
        let owner = memchr::memmem::rfind(&d[..start], b"NOBJ").and_then(|o| text(d, o + 12)).map_or("", |(name, _)| name);
        out.push((start..end, if owner.contains("Treasure_Chest") { "Treasure chest" } else { "Storage" }));
    }
    out
}

/// The things in a chest that are kept by number: the item and where the digits are.
fn counts(json: &[u8]) -> Vec<(&str, Range<usize>)> {
    let mut out = vec![];
    let (id_key, count_key) = (&b"\"ItemData\": \""[..], &b"\"Count\": "[..]);
    for hit in memchr::memmem::find_iter(json, id_key) {
        let from = hit + id_key.len();
        let rest = &json[from..];
        let (Some(quote), Some(close)) = (memchr::memchr(b'"', rest), memchr::memchr(b'}', rest)) else { continue };
        let (Ok(id), Some(count)) = (std::str::from_utf8(&rest[..quote.min(close)]), memchr::memmem::find(&rest[..close], count_key)) else { continue };
        let digits = from + count + count_key.len();
        let n = json[digits..].iter().take_while(|c| c.is_ascii_digit()).count();
        if (1..10).contains(&n) {
            out.push((id, digits..digits + n));
        }
    }
    out
}

/// `json` with other digits at `at`, as long as it was: tabs give way to a longer number, and spaces after the
/// last bracket's line fill in for a shorter one.
fn with_number(json: &[u8], at: Range<usize>, digits: &str) -> Option<Vec<u8>> {
    let mut out = json.to_vec();
    out.splice(at, digits.bytes());
    while out.len() > json.len() {
        let tab = out.windows(2).rposition(|w| w == b"\t\t").or_else(|| out.iter().rposition(|&c| c == b'\t'))?;
        out.remove(tab);
    }
    let last = out.len() - 1;
    let fill = json.len() - out.len();
    out.splice(last..last, std::iter::repeat_n(b'\t', fill));
    Some(out)
}

fn apply(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let odd = || "The world could not be read back.".to_string();
    for (tag, value) in changes {
        if let Some(name) = tag.strip_prefix("switch ") {
            let on: f32 = if value == "On" { 1.0 } else { 0.0 };
            let all = settings(d).ok_or_else(odd)?;
            let (_, places) = all.iter().find(|(n, _)| n == name).ok_or_else(odd)?;
            for &p in places {
                d[p..p + 4].copy_from_slice(&on.to_le_bytes());
            }
        } else if let Some((b, slot)) = tag.strip_prefix("count ").and_then(|t| t.split_once(' ')) {
            let (b, slot): (usize, usize) = (b.parse().map_err(|_| odd())?, slot.parse().map_err(|_| odd())?);
            let (place, _) = boxes(d).get(b).cloned().ok_or_else(odd)?;
            let json = &d[place.clone()];
            let digits = counts(json).get(slot).map(|(_, r)| r.clone()).ok_or_else(odd)?;
            let new = with_number(json, digits, value).ok_or_else(odd)?;
            d[place].copy_from_slice(&new);
        }
    }
    Ok(())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"SAVE") && d.get(8..12) == Some(b"INFO") && u32_at(d, 4).is_some_and(|n| n as usize + 8 == d.len()) && memchr::memmem::find(&d[..d.len().min(0x4000)], b"/Script/Dominion.").is_some()
}

pub fn decode(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let mut b = Builder::new(d);
    for (name, at) in info(d)? {
        if name == "WorldName" {
            if let Some((world, _)) = text(d, at) {
                b.info(&["World"], world);
            }
        }
    }
    for (name, places) in settings(d)? {
        let label = name.replace('.', " ");
        if SWITCHES.contains(&name.as_str()) {
            let on = d[places[0]..places[0] + 4] != [0; 4];
            b.option_at(&["Settings", &label], vec!["Off".into(), "On".into()], usize::from(on), format!("switch {name}"));
        } else if b.ranged(&["Settings", &label], places[0], Kind::F32, 0, 10).is_some() {
            for &p in &places[1..] {
                b.mirror(&["Settings", &label], p);
            }
        }
    }
    let mut seen = vec![];
    for (i, (place, what)) in boxes(d).into_iter().enumerate() {
        let json = &d[place];
        let slots = counts(json);
        if slots.is_empty() {
            continue;
        }
        let title = unique(&mut seen, what);
        for (slot, (id, digits)) in slots.into_iter().enumerate() {
            let n: i64 = std::str::from_utf8(&json[digits]).ok()?.parse().ok()?;
            let key = format!("{i:04} {slot:03}");
            b.info(&["Chests", &key, "Chest"], title.as_str());
            b.info(&["Chests", &key, "Item"], item_name(id).unwrap_or(id));
            b.count(&["Chests", &key, "Count"], n, 1, MOST.max(n), format!("count {i} {slot}"));
        }
    }
    Some(b.finish_with(KIND, Checksum::None, Some(apply)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }
    fn part(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
        [&name[..], &(data.len() as u32).to_le_bytes(), data].concat()
    }

    fn sample() -> Vec<u8> {
        let names = ["WorldName", "Difficulty.Player.NoBuildingStability", "Difficulty.Progression.CraftingCostScale"];
        let mut cinf = (names.len() as u32).to_le_bytes().to_vec();
        names.iter().for_each(|n| cinf.extend(text_of(n)));
        let world = text_of("Test");
        let n = world.len() as u32;
        for v in [3, 0, n, n + 4, n + 8] {
            cinf.extend(v.to_le_bytes());
        }
        cinf.extend(world);
        cinf.extend([1f32.to_le_bytes(), 0.5f32.to_le_bytes()].concat());
        let info = [&[7, 0, 1, 2][..], &part(b"CINF", &cinf)].concat();
        let mut glob = text_of("/Script/Dominion.PersistenceSubsystem");
        for (name, v) in names[1..].iter().zip([1f32, 0.5]) {
            glob.extend([text_of(name), text_of("None"), v.to_le_bytes().to_vec()].concat());
        }
        let slot = |i: u32, id: &str, n: &str| format!("\t\"{i}\":\r\n\t{{\r\n\t\t\"GUID\": \"a\",\r\n\t\t\"ItemData\": \"{id}\"{n}\r\n\t}},\r\n");
        let json = format!("{{\r\n\t\"Version\": 67,\r\n{}{}{}\t\"MaxSlotIndex\": 2\r\n}}", slot(0, "qOY004ZJaEaR8DmcDqB2KA", ",\r\n\t\t\"Count\": 9"), slot(1, "x", ""), slot(2, "y", ",\r\n\t\t\"Count\": 120"));
        let object = [vec![1, 0, 0, 0], text_of("BP_Dungeon_Treasure_Chest_C_1"), text_of(&json)].concat();
        let all = [part(b"INFO", &info), part(b"GLOB", &glob), part(b"LVLS", &part(b"NOBJ", &object))].concat();
        part(b"SAVE", &all)
    }

    #[test]
    fn a_world_opens_and_changes() {
        let d = sample();
        let mut doc = decode(&d).expect("the world");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["World"], &doc.view["Settings"]["Player NoBuildingStability"]), (&"Test".into(), &"On".into()));
        assert_eq!(doc.view["Chests"]["0000 000"]["Count"], 9);
        doc.set("/Chests/0000 000/Count", 9999.into()).unwrap();
        doc.set("/Chests/0000 001/Count", 1.into()).unwrap();
        doc.set("/Settings/Player NoBuildingStability", "Off".into()).unwrap();
        doc.set("/Settings/Progression CraftingCostScale", 2.5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = decode(&out).expect("the changed world");
        assert_eq!(again.view, doc.view);
        for (_, places) in settings(&out).unwrap() {
            assert_eq!(places.len(), 2);
            assert_eq!(out[places[0]..places[0] + 4], out[places[1]..places[1] + 4]);
        }
        let (place, _) = boxes(&out)[0].clone();
        let json: serde_json::Value = serde_json::from_slice(&out[place]).unwrap();
        assert_eq!((&json["0"]["Count"], &json["2"]["Count"]), (&9999.into(), &1.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
