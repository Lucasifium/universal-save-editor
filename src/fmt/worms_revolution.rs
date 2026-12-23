//! Worms Revolution's `MainData.dat`: a text of names, values and braces, filled up with zeros to
//! 5 MB, and the length of the text in the last four bytes.

use super::spans::{finish, read, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};

pub const KIND: &str = "Worms Revolution save";
const START: &[u8] = b"MainFile =\r\n{";
const TEAM: &str = "/MainFile/MainData/SiblingList/Sibling";
/// What a worm has done, as the save and the program call it.
const WORM: [(&str, &str); 9] = [
    ("Kills", "Kills"),
    ("TeamKills", "Team kills"),
    ("Deaths", "Deaths"),
    ("EnemiesDrowned", "Enemies drowned"),
    ("DamageDealtToEnemies", "Damage to enemies"),
    ("Wins", "Wins"),
    ("Losses", "Losses"),
    ("ShotsFired", "Shots fired"),
    ("CratesCollected", "Crates collected"),
];

/// The text, when the length at the end agrees.
pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let end = d.len().checked_sub(4)?;
    let n = u32_at(d, end)? as usize;
    (d.starts_with(START) && n <= end && d[n..end].iter().all(|b| *b == 0)).then(|| d[..n].to_vec())
}

/// The text in a file as long as the one it came from.
pub fn pack(old: &[u8], text: &[u8]) -> Result<Vec<u8>, String> {
    if text.len() + 4 > old.len() {
        return Err("the save has no room for this much".into());
    }
    let mut out = text.to_vec();
    out.resize(old.len() - 4, 0);
    out.extend((text.len() as u32).to_le_bytes());
    Ok(out)
}

/// One more value under `path`.
fn put(view: &mut Map<String, Value>, spans: &mut Vec<(String, Span)>, path: &[&str], v: Value, span: Span) {
    let (Some(name), mut of) = (path.last(), view) else { return };
    for part in &path[..path.len() - 1] {
        let Some(next) = of.entry(*part).or_insert_with(|| Map::new().into()).as_object_mut() else { return };
        of = next;
    }
    // A second one of the same name cannot be told apart, so the first stays.
    if !of.contains_key(*name) {
        of.insert(name.to_string(), v);
        spans.push((path.iter().map(|p| format!("/{}", crate::tree::esc(p))).collect(), span));
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(START) {
        return None;
    }
    let (mut view, mut spans) = (Map::new(), vec![]);
    let mut path = String::new();
    let (mut last, mut worm, mut title) = ("", 0, String::new());
    let mut at = 0;
    for line in d.split_inclusive(|b| *b == b'\n') {
        let from = at;
        at += line.len();
        let raw = std::str::from_utf8(line).ok()?;
        let l = raw.trim();
        if l == "{" {
            path = format!("{path}/{last}");
            if path.len() > 400 {
                return None;
            }
            if last == "Worm" {
                worm += 1;
                title.clear();
            }
        } else if l == "}" {
            path.truncate(path.rfind('/')?);
        } else if let Some((key, v)) = l.strip_suffix(';').and_then(|l| l.split_once(" = ")) {
            let start = from + (raw.len() - raw.trim_start().len()) + key.len() + 3;
            let kind = Kind::Number(0, 999_999);
            let span = || Span { at: vec![start..start + v.len()], lengths: vec![], kind };
            if path == TEAM {
                let name = match key {
                    "CreditsEarned" => "Coins earned",
                    "CreditsSpent" => "Coins spent",
                    _ => continue,
                };
                if let Some(n) = read(v.as_bytes(), kind) {
                    put(&mut view, &mut spans, &["Team", name], n, span());
                }
            } else if path.strip_prefix(TEAM) == Some("/WormList/Worm") {
                if key == "WormTitle" {
                    title = v.trim_matches('"').to_string();
                } else if let (Some((_, name)), Some(n)) = (WORM.iter().find(|w| w.0 == key), read(v.as_bytes(), kind)) {
                    put(&mut view, &mut spans, &["Worms", &format!("{worm:02} {title}"), name], n, span());
                }
            }
        } else if let Some(name) = l.strip_suffix(" =") {
            last = name;
        }
    }
    view.contains_key("Team").then(|| finish(d, view.into(), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn made() -> Vec<u8> {
        let worm = |name: &str, kills: u32| format!("Worm =\r\n{{\r\nWormTitle = \"{name}\";\r\nTweakRef = \"Soldier01\";\r\nKills = {kills};\r\n}}\r\n");
        let team = format!("Sibling =\r\n{{\r\n    CreditsEarned = 1920;\r\n    CreditsSpent = 0;\r\nWormList =\r\n{{\r\n{}{}}}\r\n}}\r\n", worm("Al", 5), worm("Bo", 12));
        let text = format!("MainFile =\r\n{{\r\nMainData =\r\n{{\r\nSiblingList =\r\n{{\r\n{team}}}\r\n}}\r\nSlotList;\r\n}}\r\n");
        pack(&[0; 2000], text.as_bytes()).unwrap()
    }

    #[test]
    fn coins_and_worms_change() {
        let d = made();
        let text = open(&d).unwrap();
        assert_eq!(pack(&d, &text).unwrap(), d);
        let mut t = parse(&text).unwrap();
        assert_eq!(t.view, json!({"Team": {"Coins earned": 1920, "Coins spent": 0}, "Worms": {"01 Al": {"Kills": 5}, "02 Bo": {"Kills": 12}}}));
        t.set("/Team/Coins earned", 50_000.into()).unwrap();
        t.set("/Worms/02 Bo/Kills", 7.into()).unwrap();
        let out = pack(&d, &t.to_bytes().unwrap()).unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&open(&out).unwrap()).unwrap();
        assert_eq!((&again.view["Team"]["Coins earned"], &again.view["Worms"]["02 Bo"]["Kills"]), (&50_000.into(), &7.into()));
        assert!(pack(&[0; 10], &text).is_err());
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let text = open(&made()).unwrap();
        for n in 0..text.len() {
            let _ = parse(&text[..n]);
            let mut x = text.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
        assert!(open(&made()[1..]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
