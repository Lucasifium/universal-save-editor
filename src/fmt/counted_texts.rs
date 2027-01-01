//! Console saves that are one text with its length in front.
//! - Fight of Gods (Switch, `DictStr`): the length seven bits to a byte, then `name*JSON*` pairs,
//!   and zeros up to 16 KiB.
//! - Just Shapes & Beats (Switch, `SaveData`): two JSON texts, each with its length the same way.
//! - Kantai Collection Kai (Vita, `data<n>.bin`): "SVGM", the length in four bytes and XML. What
//!   an older, longer save left behind it stays.
//! - PictoQuest (Switch, `saveData`): the length seven bits to a byte, one JSON text, and zeros,
//!   some of which the length can take in too.

use super::bytes::{le32_or_0, put32};
use super::text_values::{between, TextValues};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const GODS: &str = "Fight of Gods save";
pub const SHAPES: &str = "Just Shapes & Beats save";
pub const KANTAI: &str = "Kantai Collection Kai save";
pub const PICTO: &str = "PictoQuest save";

/// The text behind a length written seven bits to a byte.
pub(super) fn counted(d: &[u8]) -> Option<Range<usize>> {
    let mut n = 0;
    for (i, b) in d.iter().take(4).enumerate() {
        n |= usize::from(b & 0x7F) << (7 * i);
        if b & 0x80 == 0 {
            return (i + 1 + n <= d.len()).then_some(i + 1..i + 1 + n);
        }
    }
    None
}

fn count(text: &[u8]) -> Vec<u8> {
    let (mut n, mut out) = (text.len(), vec![]);
    while n > 0x7F {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend(text);
    out
}

/// `true` or `false` behind `before`.
fn truth(d: &[u8], from: usize, before: &str) -> Option<Range<usize>> {
    let at = from + memchr::memmem::find(d.get(from..)?, before.as_bytes())? + before.len();
    let n = [&b"true"[..], b"false"].into_iter().find(|t| d[at..].starts_with(t))?.len();
    Some(at..at + n)
}

// ---------------------------------------------------------------- Fight of Gods

const SKINS: &[u8] = b"SkinValueKey_";

fn gods(d: &[u8]) -> Option<&[u8]> {
    let text = counted(d)?;
    (d[text.clone()].starts_with(SKINS) && d[text.end..].iter().all(|b| *b == 0)).then(|| &d[text])
}

pub fn looks_gods(d: &[u8]) -> bool {
    gods(d).is_some()
}

pub fn parse_gods(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = gods(d).ok_or(problem!(OtherFile, "not a Fight of Gods save"))?;
    let mut t = TextValues::new(raw);
    t.inside(d, |file, text| {
        let mut out = count(text);
        if out.len() > file.len() {
            return vec![];
        }
        out.resize(file.len(), 0);
        out
    });
    let end = memchr::memmem::find(raw, b"}*").unwrap_or(raw.len());
    for at in memchr::memmem::find_iter(&raw[..end], b"{\"Name\":\"") {
        let Some(name) = between(raw, at, "{\"Name\":\"", b'"') else { continue };
        let Ok(who) = std::str::from_utf8(&raw[name.clone()]) else { continue };
        let Some(list) = raw.get(name.end..).and_then(|r| r.strip_prefix(b"\",\"UnlockSkins\":[")) else { continue };
        let mut from = raw.len() - list.len();
        for skin in [tx("Skin 1"), tx("Skin 2"), tx("Skin 3"), tx("Skin 4")] {
            let Some(r) = truth(raw, from, "").filter(|r| r.start == from) else { break };
            from = r.end + 1;
            t.flag(&["Skins", who, skin], Some(r.clone()));
            if raw.get(r.end) != Some(&b',') {
                break;
            }
        }
    }
    Ok(t.finish(GODS))
}

// ---------------------------------------------------------------- Just Shapes & Beats

const PROFILE: &[u8] = b"\"metaPlayerProfile\":{";
const PLAYERS: &[u8] = b"{\"player";

/// The progress, when the players follow it and nothing else.
fn shapes(d: &[u8]) -> Option<&[u8]> {
    let text = counted(d)?;
    let rest = &d[text.end..];
    let players = counted(rest)?;
    let known = d[text.clone()].starts_with(b"{\"meta") && rest[players.clone()].starts_with(PLAYERS) && players.end == rest.len();
    (known && memchr::memmem::find(&d[text.clone()], PROFILE).is_some()).then(|| &d[text])
}

pub fn looks_shapes(d: &[u8]) -> bool {
    shapes(d).is_some()
}

pub fn parse_shapes(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = shapes(d).ok_or(problem!(OtherFile, "not a Just Shapes & Beats save"))?;
    let mut t = TextValues::new(raw);
    t.inside(d, |file, text| match counted(file) {
        Some(old) => [&count(text)[..], &file[old.end..]].concat(),
        None => vec![],
    });
    for (name, key) in [
        (tx("Story mode completed"), "\"hasCompletedStoryMode\":"),
        (tx("Lost Chapter completed"), "\"hasCompletedLostChapter\":"),
        (tx("Party mode unlocked"), "\"hasUnlockedPartyMainMenu\":"),
    ] {
        t.flag(&["Progress", name], truth(raw, 0, key));
    }
    let points = between(raw, 0, "\"bp\":", b',').and_then(|r| std::str::from_utf8(&raw[r]).ok()?.parse::<i64>().ok());
    if let Some(n) = points {
        t.show(&["Progress", tx("Beat Points")], n);
    }
    Ok(t.finish(SHAPES))
}

// ---------------------------------------------------------------- Kantai Collection Kai

const XML: &[u8] = b"\xEF\xBB\xBF<?xml version=\"1.0\" encoding=\"utf-8\"?><member_datas>";

fn kantai(d: &[u8]) -> Option<&[u8]> {
    let text = d.strip_prefix(b"SVGM")?.get(4..)?.get(..le32_or_0(d, 4) as usize)?;
    (text.starts_with(XML) && text.ends_with(b"</member_datas>")).then_some(text)
}

pub fn looks_kantai(d: &[u8]) -> bool {
    kantai(d).is_some()
}

pub fn parse_kantai(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = kantai(d).ok_or(problem!(OtherFile, "not a Kantai Collection Kai save"))?;
    let mut t = TextValues::new(raw);
    t.inside(d, |file, text| {
        let mut out = file.to_vec();
        out.resize(file.len().max(8 + text.len()), 0);
        put32(&mut out, 4, text.len() as u32);
        out[8..8 + text.len()].copy_from_slice(text);
        out
    });
    // The game keeps at most 300,000 of each supply and 3,000 of each tool.
    for (name, id, most) in [
        (tx("Fuel"), "Fuel", 300_000),
        (tx("Ammunition"), "Bull", 300_000),
        (tx("Steel"), "Steel", 300_000),
        (tx("Bauxite"), "Bauxite", 300_000),
        (tx("Instant construction"), "Build_Kit", 3_000),
        (tx("Instant repair"), "Repair_Kit", 3_000),
        (tx("Development material"), "Dev_Kit", 3_000),
        (tx("Improvement material"), "Revamp_Kit", 3_000),
    ] {
        t.whole(&["Supplies", name], between(raw, 0, &format!("<mem_material><_rid>{id}</_rid><_value>"), b'<'), 0, most);
    }
    let basic = memchr::memmem::find(raw, b"<mem_basic").unwrap_or(raw.len());
    for (name, key) in [(tx("Furniture coins"), "<_fcoin>"), (tx("Strategy points"), "<_strategy_point>")] {
        if let Some(n) = between(raw, basic, key, b'<').and_then(|r| std::str::from_utf8(&raw[r]).ok()?.parse::<i64>().ok()) {
            t.show(&["Fleet", name], n);
        }
    }
    Ok(t.finish(KANTAI))
}

// ---------------------------------------------------------------- PictoQuest

const PUZZLE: &str = "{\"id\":\"";

/// The JSON text, and how many bytes the length in front of it counts.
fn picto(d: &[u8]) -> Option<(&[u8], usize)> {
    let whole = counted(d)?;
    let text = &d[whole.clone()];
    let text = &text[..text.iter().rposition(|b| *b != 0)? + 1];
    let known = text.starts_with(b"{\"numMaxLifeItems\":") && text.ends_with(b"}") && memchr::memmem::find(text, b"\"currentWaypointIndex\":").is_some();
    (known && d[whole.end..].iter().all(|b| *b == 0)).then_some((text, whole.len()))
}

pub fn looks_picto(d: &[u8]) -> bool {
    picto(d).is_some()
}

/// "10x10_chicken_leg" as "Chicken leg (10x10)", and "quest_01" as "Quest 1".
fn puzzle(id: &str) -> Option<String> {
    let (first, rest) = id.split_once('_')?;
    if first == "quest" {
        return Some(format!("Quest {}", rest.parse::<u8>().ok()?));
    }
    let rest = rest.replace('_', " ");
    let start = rest.chars().next()?;
    Some(format!("{}{} ({first})", start.to_uppercase(), &rest[start.len_utf8()..]))
}

pub fn parse_picto(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = picto(d).ok_or(problem!(OtherFile, "not a PictoQuest save"))?.0;
    let mut t = TextValues::new(raw);
    t.inside(d, |file, text| {
        let Some((was, counted)) = picto(file) else { return vec![] };
        let mut text = text.to_vec();
        if counted > was.len() {
            text.resize(counted.max(text.len()), 0);
        }
        let mut out = count(&text);
        out.resize(file.len().max(out.len()), 0);
        out
    });
    for (name, key) in [(tx("Gold"), "\"gold\":"), (tx("Extra hearts"), "\"numMaxLifeItems\":"), (tx("Mistakes"), "\"numMistakes\":")] {
        let number = memchr::memmem::find(raw, key.as_bytes()).map(|at| &raw[at + key.len()..]).map(|r| r.iter().take_while(|b| b.is_ascii_digit()).fold(0i64, |n, b| n.saturating_mul(10).saturating_add(i64::from(b - b'0'))));
        if let Some(n) = number {
            t.show(&["Player", name], n);
        }
    }
    let mut seen = vec![];
    for at in memchr::memmem::find_iter(raw, PUZZLE.as_bytes()) {
        let Some(id) = between(raw, at, PUZZLE, b'"') else { continue };
        let Some(name) = std::str::from_utf8(&raw[id.clone()]).ok().and_then(puzzle) else { continue };
        // The settings are lists of the same form without this.
        if !raw[id.end..].starts_with(b"\",\"done\":") {
            continue;
        }
        let name = super::fields::unique(&mut seen, &name);
        t.flag(&["Puzzles", &name, tx("Solved")], truth(raw, id.end, "\",\"done\":"));
    }
    Ok(t.finish(PICTO))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn gods_save() -> Vec<u8> {
        let one = |name: &str| format!("{{\"Name\":\"{name}\",\"UnlockSkins\":[true,false,false,true],\"ArcadeNum\":[0,0,0,0]}}");
        let mut d = count(format!("SkinValueKey_0_0_3*{{\"Datas\":[{},{}]}}*Read*{{\"Datas\":[{{\"Name\":\"Zeus\",\"Isreaded\":false}}]}}*", one("Zeus"), one("Sif")).as_bytes());
        d.resize(1024, 0);
        d
    }

    fn shapes_save() -> Vec<u8> {
        let mut d = count(br#"{"metaStoryProgress":{"hasCompletedStoryMode":false,"x":[1]},"metaMainMenuProgress":{"hasUnlockedPartyMainMenu":true},"metaPlayerProfile":{"bp":25000,"bpInBank":0}}"#);
        d.extend(count(br#"{"player1":{},"player2":{}}"#));
        d
    }

    fn kantai_save() -> Vec<u8> {
        let mut text = XML.to_vec();
        text.extend(b"<mem_materials><mem_material><_rid>Fuel</_rid><_value>99</_value></mem_material><mem_material><_rid>Dev_Kit</_rid><_value>64</_value></mem_material></mem_materials><mem_basic><_fcoin>4300</_fcoin></mem_basic></member_datas>");
        let mut d = b"SVGM".to_vec();
        d.extend((text.len() as u32).to_le_bytes());
        d.extend(text);
        d.extend(b"er_datas>");
        d
    }

    #[test]
    fn skins_unlock_and_the_file_keeps_its_size() {
        let d = gods_save();
        let mut t = parse_gods(&d).unwrap();
        assert_eq!(t.view["Skins"]["Sif"], json!({"Skin 1": true, "Skin 2": false, "Skin 3": false, "Skin 4": true}));
        for skin in ["Skin 2", "Skin 3"] {
            t.set(&format!("/Skins/Zeus/{skin}"), true.into()).unwrap();
        }
        let out = t.to_bytes().unwrap();
        assert_eq!((out.len(), counted(&out).unwrap().len()), (d.len(), counted(&d).unwrap().len() - 2));
        assert_eq!(parse_gods(&out).unwrap().view, t.view);
    }

    #[test]
    fn the_length_of_the_progress_follows() {
        let d = shapes_save();
        let mut t = parse_shapes(&d).unwrap();
        assert_eq!(t.view["Progress"], json!({"Story mode completed": false, "Party mode unlocked": true, "Beat Points": 25000}));
        t.set("/Progress/Story mode completed", true.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() - 1);
        assert_eq!(parse_shapes(&out).unwrap().view, t.view);
    }

    #[test]
    fn supplies_change_and_what_is_behind_stays() {
        let d = kantai_save();
        let mut t = parse_kantai(&d).unwrap();
        assert_eq!(t.view, json!({"Supplies": {"Fuel": 99, "Development material": 64}, "Fleet": {"Furniture coins": 4300}}));
        assert!(t.set("/Supplies/Fuel", 300_001.into()).is_err());
        t.set("/Supplies/Fuel", 100.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse_kantai(&out).unwrap().view, t.view);
        t.set("/Supplies/Fuel", 300_000.into()).unwrap();
        assert_eq!(parse_kantai(&t.to_bytes().unwrap()).unwrap().view, t.view);
    }

    #[test]
    fn cut_or_broken_saves_never_panic() {
        for (d, looks, parse) in [
            (gods_save(), looks_gods as fn(&[u8]) -> bool, parse_gods as fn(&[u8]) -> Result<TreeDoc, String>),
            (shapes_save(), looks_shapes, parse_shapes),
            (kantai_save(), looks_kantai, parse_kantai),
        ] {
            assert!(looks(&d));
            for i in 0..d.len() {
                let _ = parse(&d[..i]);
                let mut bad = d.clone();
                bad[i] = 0xFF;
                let _ = parse(&bad);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("DictStr", &gods_save(), 40);
        crate::edit_fuzz::edits_hold("SaveData", &shapes_save(), 40);
        crate::edit_fuzz::edits_hold("data0000.bin", &kantai_save(), 40);
    }

    #[test]
    fn a_puzzle_of_pictoquest_gets_solved() {
        let text = br#"{"numMaxLifeItems":2,"map":{"currentWaypointIndex":2},"levels":[{"id":"5x5_coin","done":true,"rank":0},{"id":"","done":true,"rank":0},{"id":"10x10_chicken_leg","done":false,"rank":0},{"id":"quest_01","done":false,"rank":0}],"gold":120,"numMistakes":0}"#;
        for spare in [0, 9] {
            let mut d = count(&[&text[..], &vec![0; spare]].concat());
            d.resize(2000, 0);
            assert!(crate::fmt::framed::open(&d).is_none());
            let mut doc = parse_picto(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view, json!({"Player": {"Gold": 120, "Extra hearts": 2, "Mistakes": 0}, "Puzzles": {"Coin (5x5)": {"Solved": true}, "Chicken leg (10x10)": {"Solved": false}, "Quest 1": {"Solved": false}}}));
            doc.set("/Puzzles/Quest 1/Solved", true.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            assert_eq!(new.len(), d.len());
            assert_eq!(parse_picto(&new).unwrap().view, doc.view);
            crate::edit_fuzz::edits_hold("pictoquest", &d, 20);
        }
        assert!(!looks_picto(&[0; 2000]) && !looks_picto(&count(b"{}")));
    }
}
