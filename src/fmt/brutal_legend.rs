//! Brütal Legend campaign saves (`GSFD`): the tag, a version, the length of the text, then text
//! such as `Name{key=value;list=[1,2];}`. The bytes after the text are left over from a longer
//! save. The part `BuddhaSaveGameData` holds the campaign. A second copy of it from the last
//! checkpoint comes first, inside a quoted text, and is kept in step. Fire tributes are the
//! second number of `Cash`, the one for the player's own side. The layout was worked out from
//! public saves.

use super::find_bytes;
use super::spans::{finish, read, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};
use std::ops::Range;

pub const KIND: &str = "Brütal Legend save";
const HEAD: usize = 12;

fn text(d: &[u8]) -> Option<Range<usize>> {
    let end = HEAD.checked_add(u32_at(d, 8)? as usize)?;
    (d.starts_with(b"GSFD") && end <= d.len() && d[HEAD..end].starts_with(b"SaveGameData{")).then_some(HEAD..end)
}

pub fn looks(d: &[u8]) -> bool {
    text(d).is_some_and(|t| find_bytes(&d[t], b"BuddhaSaveGameData{").is_some())
}

/// What follows `key` up to the next `end`, in every copy.
fn all(d: &[u8], within: &Range<usize>, key: &[u8], end: u8) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut from = within.start;
    while let Some(i) = find_bytes(&d[from..within.end], key) {
        from += i + key.len();
        let Some(n) = d[from..within.end].iter().position(|c| *c == end) else { break };
        out.push(from..from + n);
        from += n;
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let t = text(d).ok_or("not a Brütal Legend save")?;
    let mut view = Map::new();
    let mut spans = vec![];
    // The second of the 13 numbers.
    let cash: Vec<_> = all(d, &t, b";Cash=[", b']')
        .into_iter()
        .filter_map(|r| {
            let parts: Vec<&[u8]> = d[r.clone()].split(|c| *c == b',').collect();
            let at = r.start + parts[0].len() + 1;
            (parts.len() == 13).then(|| at..at + parts[1].len())
        })
        .collect();
    let level = all(d, &t, b";DifficultyLevel=", b';');
    let kinds = [("Fire tributes", cash, Kind::Number(0, 999_999)), ("Difficulty", level, Kind::Word(&["Easy", "Normal", "Hard"]))];
    for (label, at, kind) in kinds {
        // The last copy is the one the game goes on from.
        let Some(v) = at.last().and_then(|r| read(&d[r.clone()], kind)) else { continue };
        if at.iter().all(|r| read(&d[r.clone()], kind).is_some()) {
            view.insert(label.into(), v);
            spans.push((format!("/{label}"), Span { at, lengths: vec![8], kind }));
        }
    }
    if spans.is_empty() {
        return Err("no campaign values in this save".into());
    }
    Ok(finish(d, Value::Object(view), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(first: &str, last: &str) -> Vec<u8> {
        let part = |cash: &str| format!("BuddhaSaveGameData{{TotalTime=5.5;DifficultyLevel=Hard;Cash=[0,{cash},0,0,0,0,0,0,0,0,0,0,0];}}");
        let s = format!("SaveGameData{{Checkpoint{{SerializedCheckpoint=\"SaveGameData{{}}{}\";}}}}{}", part(first), part(last));
        [&b"GSFD\x0b\0\0\0"[..], &(s.len() as u32).to_le_bytes(), s.as_bytes(), b"rest;Cash=[0,1,"].concat()
    }

    #[test]
    fn both_copies_change() {
        let d = made("15", "9999");
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Fire tributes"], 9999);
        assert!(doc.set("/Difficulty", "Brutal".into()).is_err());
        assert!(doc.set("/Fire tributes", serde_json::json!(-5)).is_err());
        doc.set("/Fire tributes", 120_000.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), made("120000", "120000"));
        doc.set("/Difficulty", "Normal".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view["Difficulty"], "Normal");
        assert!(out.ends_with(b"rest;Cash=[0,1,"));
    }

    #[test]
    fn a_list_in_a_list_is_taken_once() {
        let d = b";Cash=[x;Cash=[0,15,0]".to_vec();
        assert_eq!(all(&d, &(0..d.len()), b";Cash=[", b']').len(), 1);
    }

    #[test]
    fn damage_is_refused() {
        let d = made("1", "2");
        for i in 0..d.len() {
            let _ = parse(&d[..i]);
            let mut bad = d.clone();
            bad[i] = b',';
            let _ = parse(&bad);
        }
        assert!(!looks(&d[..60]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made("15", "9999"), 30);
    }
}
