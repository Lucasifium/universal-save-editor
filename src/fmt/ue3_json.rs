//! Unreal Engine 3 games that keep their progress as JSON text inside one text property:
//! Contrast (`GameScopeData`) and Q.U.B.E: Director's Cut (`JSONData`, three objects with `|`
//! between them). Only the numbers that change are written again.

use super::fields::OPEN;
use std::ops::Range;

use super::bytes::u32_at;
use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;

pub const CONTRAST: &str = "Contrast save";
pub const QUBE: &str = "Q.U.B.E: Director's Cut save";
const TYPE: &[u8] = b"\x0c\0\0\0StrProperty\0";

/// Where the text of the property is. Its size, a zero and its length stand in front of it.
fn text(d: &[u8], name: &str) -> Option<Range<usize>> {
    let head = [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0", TYPE].concat();
    let at = memchr::memmem::find(d, &head)? + head.len() + 12;
    let n = u32_at(d, at - 4)? as usize;
    let ok = u32_at(d, at - 12)? as usize == n.checked_add(4)? && d.get(at..)?.starts_with(b"{") && d.get(at..at.checked_add(n)?)?.ends_with(b"}\0");
    ok.then(|| at..at + n - 1)
}

/// The property a file holds, when it is a save of one of the two games.
fn find(d: &[u8]) -> Option<(&'static str, Range<usize>)> {
    if !d.starts_with(&[1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]) {
        return None;
    }
    let has = |at: &Range<usize>, what: &str| memchr::memmem::find(&d[at.clone()], what.as_bytes()).is_some();
    if let Some(at) = text(d, "GameScopeData").filter(|at| has(at, "\"nLuminariesGrabbed\":")) {
        return Some((CONTRAST, at));
    }
    text(d, "JSONData").filter(|at| has(at, "{\"ExtraSectorBestTimes\":") && has(at, "{\"LevelUnlocked\":")).map(|at| (QUBE, at))
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((_, at)) = find(outer) else { return vec![] };
    let n = inner.len() as u32 + 1;
    let mut out = outer[..at.start - 12].to_vec();
    out.extend((n + 4).to_le_bytes());
    out.extend(&outer[at.start - 8..at.start - 4]);
    out.extend(n.to_le_bytes());
    out.extend(inner);
    out.extend(&outer[at.end..]);
    out
}

pub fn looks(d: &[u8]) -> bool {
    find(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (kind, at) = find(d).ok_or(problem!(OtherFile, "not a save of this game"))?;
    let raw = &d[at];
    let mut t = TextValues::new(raw);
    t.inside(d, put);
    // The value of a name, up to the comma or the bracket behind it.
    let value_in = |raw: &[u8], from: usize, name: &str| {
        let at = between(raw, from, &format!("\"{name}\":"), b',');
        let last = between(raw, from, &format!("\"{name}\":"), b'}');
        match (at, last) {
            (Some(a), Some(b)) => Some(if a.end < b.end { a } else { b }),
            (a, b) => a.or(b),
        }
    };
    let value = |from: usize, name: &str| value_in(raw, from, name);
    if kind == CONTRAST {
        t.whole(&["Luminaries", "Held"], value(0, "nLuminariesGrabbed"), 0, OPEN);
        t.tick(&["Abilities", "Smash dash"], value(0, "bSmashDashAcquired"));
        t.tick(&["Abilities", "Ghost dash"], value(0, "bGhostDashAcquired"));
    } else {
        let part = |name: &str| memchr::memmem::find(raw, format!("{{\"{name}\":").as_bytes()).unwrap_or(raw.len());
        let (times, open) = (part("ExtraSectorBestTimes"), part("LevelUnlocked"));
        // A list that leaves a sector out must not take it from the list behind it.
        let end = |from: usize| raw[from..].iter().position(|b| *b == b'}').map_or(raw.len(), |n| from + n + 1);
        let (times_end, open_end) = (end(times), end(open));
        for i in 0..10 {
            let sector = format!("Extra sector {}", i + 1);
            t.tick(&["Extra sectors", &sector, "Unlocked"], value_in(&raw[..open_end], open, &i.to_string()));
            t.decimal(&["Extra sectors", &sector, "Best time"], value_in(&raw[..times_end], times, &i.to_string()), 0.0, 9999.0, 4);
        }
        for (label, name) in [("Moves", "TotalMovesTaken"), ("Pickups", "TotalPickups"), ("Times played", "TotalTimesPlayed")] {
            t.whole(&["Statistics", label], value(0, name), 0, 999_999);
        }
    }
    Ok(t.finish(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> [Vec<u8>; 2] {
        let save = |name: &str, json: &str| {
            let n = json.len() as u32 + 1;
            [&[1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF], &(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0", TYPE, &(n + 4).to_le_bytes(), &[0; 4], &n.to_le_bytes(), json.as_bytes(), b"\0\x05\0\0\0None\0"].concat()
        };
        [
            save("GameScopeData", r#"{"ResumeSpawnPoint":"PathNode_15","nLuminariesGrabbed":1,"bSmashDashAcquired":1,"bGhostDashAcquired":0,"nTotalLuminariesGrabbed":3}"#),
            save("JSONData", r#"{"ExtraSectorBestTimes":10,"0":16.5534,"1":31.6918}|{"LevelUnlocked":10,"0":1,"1":0}|{"TotalDistance":16979.0000,"TotalMovesTaken":98,"TotalPickups":9,"TotalTimesPlayed":4}"#),
        ]
    }

    #[test]
    fn numbers_change_inside_the_text() {
        let [a, b] = samples();
        let mut doc = parse(&a).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), a);
        assert_eq!(doc.view, serde_json::json!({"Luminaries": {"Held": 1}, "Abilities": {"Smash dash": true, "Ghost dash": false}}));
        doc.set("/Luminaries/Held", 25.into()).unwrap();
        doc.set("/Abilities/Ghost dash", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), a.len() + 1);
        assert_eq!(parse(&out).unwrap().view, doc.view);

        let mut doc = parse(&b).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), b);
        assert_eq!(doc.view.pointer("/Extra sectors/Extra sector 1/Best time"), Some(&crate::tree::num(16.5534)));
        doc.set("/Extra sectors/Extra sector 2/Unlocked", true.into()).unwrap();
        doc.set("/Statistics/Times played", 500.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        for d in samples() {
            for at in 0..d.len() {
                let _ = parse(&d[..at]);
                let mut d = d.clone();
                d[at] ^= 0xFF;
                let _ = parse(&d);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for d in samples() {
            crate::edit_fuzz::edits_hold("sample", &d, 20);
        }
    }
}
