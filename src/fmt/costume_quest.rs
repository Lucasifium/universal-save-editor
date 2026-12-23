//! Costume Quest (`CQ_save_0`) and Costume Quest 2 (`auto.sav`) saves, in the Double Fine
//! container `brutal_legend` reads too: `GSFD`, a version, in the second game the length of the
//! text, then text such as `Name{key=value;list=[1,2];}`. The bytes after the text are left over
//! from a longer save. Candy and experience stand once in the game's own part, the inventory in a
//! quoted text inside it. The layout was worked out from public saves.

use super::spans::{finish, read, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use memchr::memmem::{find, find_iter};
use serde_json::{json, Map, Value};
use std::ops::Range;

pub const KIND: &str = "Costume Quest save";
pub const KIND_2: &str = "Costume Quest 2 save";
const LAST: &[u8] = b"Checkpoint{SerializedCheckpoint=";
/// The kinds of things that are owned or not, and what they are called here. Quest items, maps
/// and numbered cards are left alone.
const THINGS: [(&[u8], &str); 4] =
    [(b"kIIT_BattleItem", "Battle stamps"), (b"kIIT_CostumePiece", "Costume pieces"), (b"kIIT_CostumeUpgradePiece", "Costume upgrades"), (b"kIIT_CostumePattern", "Costume patterns")];

/// Where the game's own part of the text is, and whether it is the second game.
fn part(d: &[u8]) -> Option<(Range<usize>, bool)> {
    let second = !d.get(8..)?.starts_with(b"{Level=");
    let (from, name) = if second { (12, &b"SeedSaveGameData{"[..]) } else { (8, &b"CQSaveGameData{"[..]) };
    if !d.starts_with(b"GSFD") || !d.get(from..)?.starts_with(b"{Level=") {
        return None;
    }
    let end = if second { from.checked_add(u32_at(d, 8)? as usize)? } else { from + find(&d[from..], LAST)? };
    let mut own = find_iter(d.get(from..end)?, name);
    match (own.next(), own.next()) {
        (Some(at), None) => Some((from + at..end, second)),
        _ => None,
    }
}

pub fn looks(d: &[u8]) -> bool {
    part(d).is_some()
}

/// `FangOfTheWolf` as `Fang Of The Wolf`.
fn words(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_uppercase() && out.ends_with(|b: char| b.is_ascii_lowercase()) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (own, second) = part(d).ok_or("not a Costume Quest save")?;
    let lengths = if second { vec![8] } else { vec![] };
    let (mut view, mut spans) = (Map::new(), vec![]);
    for (label, key, most) in [("Candy", &b";CandyAmount="[..], 999_999), ("Experience", b";ExperiencePoints=", 99_999_999)] {
        let mut found = find_iter(&d[own.clone()], key);
        let (Some(at), None) = (found.next(), found.next()) else { continue };
        let start = own.start + at + key.len();
        let Some(n) = d[start..own.end].iter().position(|c| *c == b';') else { continue };
        let kind = Kind::Number(0, most);
        if let Some(v) = read(&d[start..start + n], kind) {
            view.insert(label.into(), v);
            spans.push((format!("/{label}"), Span { at: vec![start..start + n], lengths: lengths.clone(), kind }));
        }
    }
    if spans.is_empty() {
        return Err("no candy or experience in this save yet".into());
    }
    const ITEM: &[u8] = b"=InventoryItem{";
    let mut groups: Vec<Map<String, Value>> = vec![Map::new(); THINGS.len()];
    for i in find_iter(&d[own.clone()], ITEM) {
        let from = own.start + i;
        let id = from - d[own.start..from].iter().rev().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
        let start = from + ITEM.len();
        let Some(n) = d[start..own.end].iter().position(|c| *c == b'}') else { break };
        let (mut group, mut amount, mut at) = (None, None, start);
        for field in d[start..start + n].split(|c| *c == b';') {
            if let Some(v) = field.strip_prefix(b"ItemType=") {
                group = THINGS.iter().position(|(t, _)| *t == v);
            } else if field.starts_with(b"CurrentAmount=") {
                amount = Some(at + 14..at + field.len());
            }
            at += field.len() + 1;
        }
        let (Some(g), Some(at), Ok(id)) = (group, amount, std::str::from_utf8(&d[id..from])) else { continue };
        let Some(owned) = read(&d[at.clone()], Kind::Tick) else { continue };
        let name = words(id.split_once('_').map_or(id, |p| p.1));
        if name.is_empty() || groups[g].contains_key(&name) {
            continue;
        }
        spans.push((format!("/{}/{}/Owned", THINGS[g].1, crate::tree::esc(&name)), Span { at: vec![at], lengths: lengths.clone(), kind: Kind::Tick }));
        groups[g].insert(name, json!({ "Owned": owned }));
    }
    for ((_, title), g) in THINGS.iter().zip(groups) {
        if !g.is_empty() {
            view.insert((*title).into(), g.into());
        }
    }
    Ok(finish(d, view.into(), spans, if second { KIND_2 } else { KIND }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(second: bool, candy: &str, stamp: u8) -> Vec<u8> {
        let name = if second { "SeedSaveGameData" } else { "CQSaveGameData" };
        let text = format!(
            "{{Level=a/b;}}SaveGameData{{GameState=;}}{name}{{TotalCandyAmount=70;InventoryString=\"{{{{BattleItem_FangOfTheWolf=InventoryItem{{MaxCandyAmount=0;CurrentAmount={stamp};ItemType=kIIT_BattleItem;Cost=5;}};Map_A=InventoryItem{{CurrentAmount=1;ItemType=kIIT_Map;}};}};[];}}\";CandyAmount={candy};ExperiencePoints=900;}}Mission{{A=;}}Checkpoint{{SerializedCheckpoint=;}}"
        );
        let len = (text.len() as u32).to_le_bytes();
        [&b"GSFD\x0b\0\0\0"[..], if second { &len } else { &[] }, text.as_bytes(), b"Checkpoint{SerializedCheckpoint=;};CandyAmount=1;"].concat()
    }

    #[test]
    fn candy_and_things_change() {
        for second in [false, true] {
            let d = made(second, "200", 0);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view, json!({"Candy": 200, "Experience": 900, "Battle stamps": {"Fang Of The Wolf": {"Owned": false}}}));
            assert!(doc.set("/Candy", (-1).into()).is_err());
            doc.set("/Candy", 54_321.into()).unwrap();
            doc.set("/Battle stamps/Fang Of The Wolf/Owned", true.into()).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), made(second, "54321", 1));
        }
    }

    #[test]
    fn damage_is_refused() {
        for d in [made(false, "1", 1), made(true, "1", 1)] {
            for i in 0..d.len() {
                let _ = parse(&d[..i]);
                let mut bad = d.clone();
                bad[i] = b';';
                let _ = parse(&bad);
            }
        }
        assert!(!looks(&made(true, "1", 1)[..60]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(true, "15", 1), 30);
    }
}
