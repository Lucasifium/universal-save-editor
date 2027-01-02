//! Headlander `progress.sav` (`GSFD`, the Double Fine container `brutal_legend` reads too): the
//! tag, a version, the length of the text, then text such as `Name{key=value;list=[1,2];}`.

use super::spans::{finish, read, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use memchr::memmem::{find, find_iter};
use serde_json::Map;
use std::ops::Range;

pub const KIND: &str = "Headlander save";
const HEAD: usize = 12;
const PLAYER: &[u8] = b"SeedSaveGameData{";

fn text(d: &[u8]) -> Option<Range<usize>> {
    let end = HEAD.checked_add(u32_at(d, 8)? as usize)?;
    (d.starts_with(b"GSFD") && end <= d.len() && d[HEAD..end].starts_with(b"0|SaveGameData{")).then_some(HEAD..end)
}

pub fn looks(d: &[u8]) -> bool {
    text(d).is_some_and(|t| find(&d[t], PLAYER).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let t = text(d).ok_or(problem!(OtherFile, "not a Headlander save"))?;
    // Two of these would leave open which one the game reads.
    let mut players = find_iter(&d[t.clone()], PLAYER);
    let (Some(at), None) = (players.next(), players.next()) else { return Err(problem!(Missing, "no single player in this save").into()) };
    let start = t.start + at + PLAYER.len();
    // The values come before the first list and the texts, which may hold any character.
    let plain = start..start + d[start..t.end].iter().position(|c| matches!(c, b'[' | b'"' | b'{')).unwrap_or(t.end - start);
    let (mut view, mut spans) = (Map::new(), vec![]);
    let mut from = plain.start;
    for part in d[plain.clone()].split(|c| *c == b';') {
        let label = [("Experience", &b"Xp="[..]), ("Upgrade points", b"UpgradePoints=")].into_iter().find(|(_, k)| part.starts_with(k));
        if let Some((label, key)) = label {
            let (at, kind) = (from + key.len()..from + part.len(), Kind::Number(0, 999_999));
            if let Some(v) = read(&d[at.clone()], kind) {
                view.insert(label.into(), v);
                spans.push((format!("/{label}"), Span { at: vec![at], lengths: vec![8], kind }));
            }
        }
        from += part.len() + 1;
    }
    if spans.is_empty() {
        return Err(problem!(Missing, "no progress in this save yet").into());
    }
    Ok(finish(d, view.into(), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_experience_and_upgrade_points() {
        let text = b"0|SaveGameData{LevelName=A;GameState=;}SeedSaveGameData{Xp=620;TotalTime=31481.967;UpgradePoints=51;Done=[A,B];LuaData=\"UpgradePoints=3;\";}||| ";
        let d = [b"GSFD\x0B\0\0\0", &(text.len() as u32).to_le_bytes()[..], text].concat();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, serde_json::json!({"Experience": 620, "Upgrade points": 51}));
        doc.set("/Upgrade points", 1000.into()).unwrap();
        doc.set("/Experience", 7.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new[8..12], (text.len() as u32).to_le_bytes());
        assert_eq!(parse(&new).unwrap().view, serde_json::json!({"Experience": 7, "Upgrade points": 1000}));
        assert!(String::from_utf8_lossy(&new).contains("\"UpgradePoints=3;\""));
        for end in 0..d.len() {
            let _ = looks(&d[..end]) && parse(&d[..end]).is_ok();
        }
    }
}
