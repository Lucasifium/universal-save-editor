//! Garfield Kart: Furious Racing (Switch, `progession`): how many pairs there are, then each
//! name and its value with their lengths in front, and zeros up to 16 KiB.

use super::spans::{finish_padded, read, u32_at, Kind, Span};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::{Map, Value};
use std::ops::Range;

pub const KIND: &str = "Garfield Kart: Furious Racing save";
const PIECES: [&str; 3] = [tx("Puzzle piece 1"), tx("Puzzle piece 2"), tx("Puzzle piece 3")];

struct Pair<'a> {
    name: &'a [u8],
    value: Range<usize>,
}

fn pairs(d: &[u8]) -> Option<Vec<Pair<'_>>> {
    let count = u32_at(d, 0).filter(|n| (1..=2000).contains(n))?;
    let mut at = 4usize;
    let mut text = || {
        let start = at + 4;
        let end = start.checked_add(u32_at(d, at)? as usize).filter(|e| *e <= d.len())?;
        at = end;
        Some(start..end)
    };
    let all = (0..count).map(|_| Some(Pair { name: &d[text()?], value: text()? })).collect::<Option<Vec<_>>>()?;
    d[at..].iter().all(|b| *b == 0).then_some(all)
}

fn value<'a>(all: &'a [Pair], name: &str) -> Option<&'a Range<usize>> {
    all.iter().find(|p| p.name == name.as_bytes()).map(|p| &p.value)
}

pub fn looks(d: &[u8]) -> bool {
    pairs(d).is_some_and(|all| value(&all, "coins").is_some() && value(&all, "pp_E1C1_0").is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = pairs(d).ok_or(problem!(OtherFile, "not a Garfield Kart save"))?;
    let mut view = Map::new();
    if let Some(n) = value(&all, "coins").and_then(|r| read(&d[r.clone()], Kind::Number(0, 0))) {
        view.insert("Garage".into(), serde_json::json!({ "Coins": n }));
    }
    let mut spans = vec![];
    let mut tracks = Map::new();
    for (cup, track) in (1..=4).flat_map(|c| (1..=4).map(move |t| (c, t))) {
        let mut row = Map::new();
        let name = format!("Cup {cup}, track {track}");
        for (i, piece) in PIECES.into_iter().enumerate() {
            let Some(r) = value(&all, &format!("pp_E{cup}C{track}_{i}")) else { continue };
            let Some(v) = read(&d[r.clone()], Kind::Capital) else { continue };
            row.insert(piece.into(), v);
            spans.push((format!("/Tracks/{name}/{piece}"), Span { at: vec![r.clone()], lengths: vec![r.start - 4], kind: Kind::Capital }));
        }
        tracks.insert(name, Value::Object(row));
    }
    if spans.is_empty() {
        return Err(problem!(Missing, "no tracks in this save").into());
    }
    view.insert("Tracks".into(), tracks.into());
    Ok(finish_padded(d, view.into(), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn made() -> Vec<u8> {
        let mut all = vec![("PSEUDO".to_string(), ""), ("coins".into(), "400")];
        for i in 0..48 {
            all.push((format!("pp_E{}C{}_{}", i / 12 + 1, i / 3 % 4 + 1, i % 3), if i % 5 == 0 { "True" } else { "False" }));
        }
        let mut d = (all.len() as u32).to_le_bytes().to_vec();
        for text in all.iter().flat_map(|(name, value)| [name.as_str(), value]) {
            d.extend((text.len() as u32).to_le_bytes());
            d.extend(text.bytes());
        }
        d.resize(2048, 0);
        d
    }

    #[test]
    fn pieces_are_found_and_the_size_stays() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Garage"], json!({"Coins": 400}));
        assert_eq!(doc.view["Tracks"]["Cup 1, track 2"], json!({"Puzzle piece 1": false, "Puzzle piece 2": false, "Puzzle piece 3": true}));
        doc.set("/Tracks/Cup 4, track 4/Puzzle piece 3", true.into()).unwrap();
        doc.set("/Tracks/Cup 1, track 1/Puzzle piece 1", false.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn damage_is_refused() {
        let d = made();
        let end = d.iter().rposition(|b| *b != 0).unwrap();
        for i in 0..end {
            assert!(!looks(&d[..i]));
            let mut bad = d.clone();
            bad[i] = 0xFF;
            let _ = parse(&bad);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("progession", &made(), 30);
    }
}
