//! Auryn Quest's `savegame.aqs`: a list of names and values, all as text, and the player's place.

use super::super::fields::{Builder, Checksum};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Auryn Quest save";
/// What a finished level holds.
const MOST_POINTS: i64 = 10;

struct Entry<'a> {
    name: &'a str,
    value: &'a str,
    /// From the length of the value to its end.
    span: Range<usize>,
}

fn open(d: &[u8]) -> Option<Vec<Entry<'_>>> {
    let mut w = Walk::new(d);
    (w.u32()? == 1).then_some(())?;
    let count = w.u32()?;
    let mut out = vec![];
    for _ in 0..count {
        (w.u32()? == 1).then_some(())?;
        let name = w.long_text()?.strip_suffix('\0')?;
        let from = w.at;
        let value = w.long_text()?.strip_suffix('\0')?;
        out.push(Entry { name, value, span: from..w.at });
    }
    out.iter().any(|e| e.name == "Level02Free").then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (name, now) in changes {
        let span = open(d).ok_or(ODD)?.into_iter().find(|e| *e.name == **name).ok_or(ODD)?.span;
        let value = [&(now.len() as u32 + 1).to_le_bytes(), now.as_bytes(), b"\0"].concat();
        d.splice(span, value);
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = open(d).ok_or(ODD)?;
    let find = |name: &str| all.iter().find(|e| e.name == name).map(|e| e.value);
    let mut b = Builder::new(d);
    for level in 1..=4 {
        let row = format!("Level {level}");
        let (open, points) = (format!("Level0{level}Free"), format!("Points0{level}"));
        // The first level is always open and holds a number.
        if let Some(now @ ("true" | "false")) = find(&open) {
            b.choose_at(&["Levels", &row, tx("Unlocked")], now == "true", open);
        }
        if let Some(n) = find(&points).and_then(|n| n.parse().ok()) {
            b.count(&["Levels", &row, tx("Points")], n, 0, MOST_POINTS.max(n), points);
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let text = |s: &str| [&(s.len() as u32 + 1).to_le_bytes(), s.as_bytes(), b"\0"].concat();
        let all = [("Level01Free", "1"), ("PressESC", "true"), ("Level02Free", "true"), ("Level03Free", "false"), ("Points01", "10"), ("", "")];
        let mut d = [1u32.to_le_bytes(), (all.len() as u32).to_le_bytes()].concat();
        for (name, value) in all {
            d.extend([&1u32.to_le_bytes()[..], &text(name), &text(value)].concat());
        }
        d.extend([1, 0, 0, 0, 1, 0, 0, 0, 1, 0x42, 0xD4]);
        d
    }

    #[test]
    fn levels_open() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Levels"]["Level 1"], serde_json::json!({ "Points": 10 }));
        doc.set("/Levels/Level 3/Unlocked", true.into()).unwrap();
        doc.set("/Levels/Level 1/Points", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out.len(), &out[out.len() - 11..]), (d.len() - 2, &d[d.len() - 11..]));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savegame.aqs", &sample(), 30);
    }
}
