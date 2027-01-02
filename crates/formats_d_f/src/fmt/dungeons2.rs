//! Dungeons 2 saves (`.d2z`): gzip around a text of nested blocks, `Name`, `{`, `Key = value`,
//! `}`. The player's gold isn't kept as one number: `TreasureManager` lists every tile with gold
//! on it and how much lies there.
//!
//! Dungeons 4 saves (`.d4`) are the same kind of text. The gold, evilness and mana beyond what
//! lies on the tiles are one number each, with how much there is room for.

use super::spans::{finish, read, Kind, Span};
use crate::i18n::tx;
use crate::tree::{child, TreeDoc};
use memchr::memmem::find;
use serde_json::{Map, Value};

pub const KIND: &str = "Dungeons 2 save";
const BLOCK: &[u8] = b"\n  TreasureManager\n  {\n    Storage\n    {\n";
const GOLD: &str = tx("Gold by tile");
/// A tile of a treasury takes this much, and one in the throne room five times as much.
const TILE: i64 = 100;
const THRONE: i64 = 500;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"Header\n{\n  SceneName = ") && find(&d[..d.len().min(8192)], b"CurrentDirectory = ").is_some() && find(d, BLOCK).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let from = find(d, BLOCK).ok_or(problem!(Missing, "no treasury in this save"))? + BLOCK.len();
    let end = from + find(&d[from..], b"\n    }").ok_or(problem!(Missing, "the treasury has no end"))?;
    let (mut gold, mut spans, mut tile) = (Map::new(), vec![], None);
    let mut at = from;
    for line in d[from..end].split(|b| *b == b'\n') {
        let start = at;
        at += line.len() + 1;
        let text = std::str::from_utf8(line).map_err(|_| problem!(Encoding, "this save isn't UTF-8 text"))?;
        let Some((name, value)) = text.split_once(" = ") else { continue };
        match name.trim() {
            "Key" => tile = Some(value.replace(' ', ", ")),
            "Value" => {
                // A tile being dug or paid from holds a part of a coin.
                let whole = read(value.as_bytes(), Kind::Number(0, 0));
                let part = whole.is_none();
                let v = whole.or_else(|| read(value.as_bytes(), Kind::Real(0.0, 0.0)));
                let (Some(tile), Some(v)) = (tile.take(), v) else { return Err("gold on no tile".into()) };
                let n = v.as_f64().unwrap_or(0.0).ceil() as i64;
                let most = if n <= TILE { TILE } else { THRONE.max(n) };
                let kind = if part { Kind::Real(0.0, most as f64) } else { Kind::Number(0, most) };
                let value = start + name.len() + 3..start + line.len();
                spans.push((child(&child("", GOLD), &tile), Span { at: vec![value], lengths: vec![], kind }));
                gold.insert(tile, v);
            }
            _ => {}
        }
    }
    if spans.is_empty() || spans.len() != gold.len() {
        return Err(problem!(Missing, "no gold in this save").into());
    }
    let mut view = Map::new();
    for (key, label) in [("LocaTitle", "Mission"), ("SaveName", "Name"), ("Campaign", "Campaign")] {
        let line = d[..d.len().min(4096)].split(|b| *b == b'\n').find_map(|l| std::str::from_utf8(l).ok()?.trim().strip_prefix(key)?.strip_prefix(" = "));
        if let Some(v) = line {
            view.insert(label.into(), v.into());
        }
    }
    view.insert(GOLD.into(), Value::Object(gold));
    Ok(finish(d, Value::Object(view), spans, KIND))
}

pub const KIND_4: &str = "Dungeons 4 save";
const STORES: [(&str, &[u8]); 3] = [(tx("Gold"), b"\n  GoldManager\n  {\n"), (tx("Evilness"), b"\n  EvilnessManager\n  {\n"), (tx("Mana"), b"\n  ManaManager\n  {\n")];

pub fn looks_4(d: &[u8]) -> bool {
    d.starts_with(b"Header\n{\n  SceneName = ") && find(d, STORES[1].1).is_some() && find(d, b"\n    GlobalCapacity = ").is_some()
}

pub fn parse_4(d: &[u8]) -> Result<TreeDoc, String> {
    let (mut stores, mut spans) = (Map::new(), vec![]);
    for (label, block) in STORES {
        let Some(from) = find(d, block).map(|p| p + block.len()) else { continue };
        let end = from + find(&d[from..], b"\n  }").ok_or(problem!(Missing, "a store has no end"))?;
        let place = |name: &str| {
            let at = from + find(&d[from..end], format!("    {name} = ").as_bytes())? + name.len() + 7;
            Some(at..at + d[at..=end].iter().position(|b| *b == b'\n')?)
        };
        // One the player hasn't got yet has no numbers.
        let Some((now, most)) = place("GlobalCurrent").zip(place("GlobalCapacity")) else { continue };
        let number = |r: &std::ops::Range<usize>| read(&d[r.clone()], Kind::Number(0, 0)).and_then(|v| v.as_i64()).filter(|n| *n >= 0);
        let (Some(v), Some(most)) = (number(&now), number(&most)) else { continue };
        spans.push((child(&child("", "Stores"), label), Span { at: vec![now], lengths: vec![], kind: Kind::Number(0, most.max(v)) }));
        stores.insert(label.into(), v.into());
    }
    if spans.is_empty() {
        return Err(problem!(Missing, "no stores in this save").into());
    }
    Ok(finish(d, serde_json::json!({ "Stores": stores }), spans, KIND_4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = "Header\n{\n  SceneName = awake\n  SaveName = A New Hope\n  CurrentDirectory = C:/Games/Dungeons2\n  Campaign = Horde\n}\n~2~\n{\n  TreasureManager\n  {\n    Storage\n    {\n      Item\n      {\n        Key = 146 150\n        Value = 30\n      }\n      Item\n      {\n        Key = 42 43\n        Value = 320\n      }\n    }\n    UnusableStorage\n    {\n    }\n  }\n}\n";

    #[test]
    fn gold_changes_on_its_tile() {
        let part = parse(SAVE.replace("= 320\n", "= 86.25\n").as_bytes()).unwrap();
        assert_eq!(part.view[GOLD], json!({"146, 150": 30, "42, 43": 86.25}));
        let mut t = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(t.view[GOLD], json!({"146, 150": 30, "42, 43": 320}));
        assert!(t.set("/Gold by tile/146, 150", 101.into()).is_err());
        t.set("/Gold by tile/146, 150", 100.into()).unwrap();
        t.set("/Gold by tile/42, 43", 500.into()).unwrap();
        let want = SAVE.replace("= 30\n", "= 100\n").replace("= 320\n", "= 500\n");
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), want);
    }

    const FOUR: &str = "Header\n{\n  SceneName = tales04sheep\n  SaveName = quicksave\n}\n~100002~\n{\n  EvilnessManager\n  {\n    TotalEvilness = 930\n    Tile2currency = \"12058805=46\"\n    GlobalCurrent = 7492\n    GlobalCapacity = 50000\n  }\n  GoldManager\n  {\n    GlobalCurrent = 204\n    GlobalCapacity = 1000\n  }\n  ManaManager\n  {\n    DefaultTransferVisuals = ~100664~\n  }\n}\n";

    #[test]
    fn a_store_fills_up_to_its_room() {
        assert!(looks_4(FOUR.as_bytes()) && !looks_4(SAVE.as_bytes()) && !looks(FOUR.as_bytes()));
        let mut t = parse_4(FOUR.as_bytes()).unwrap();
        assert_eq!(t.view, json!({"Stores": {"Gold": 204, "Evilness": 7492}}));
        assert!(t.set("/Stores/Gold", 1001.into()).is_err());
        t.set("/Stores/Gold", 1000.into()).unwrap();
        let want = FOUR.replace("GlobalCurrent = 204\n", "GlobalCurrent = 1000\n");
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), want);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("autosave.d4", &super::super::zlib::gzip(FOUR.as_bytes(), 6), 100);
        crate::edit_fuzz::edits_hold("A_New_Hope.d2z", &super::super::zlib::gzip(SAVE.as_bytes(), 6), 200);
    }
}
