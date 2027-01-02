//! Hotline Miami 2 saves (`savedata.vfs`): small files one after the other, each as a name with
//! its length and the data with its length, then the bytes `EF BE AD DE`. Most of them are text
//! with one value per line: 27 lines for the scenes, a 1 for each one that is open, and one
//! high score each. The Vita's `vfs.bin` has zeros behind that up to 8 MiB.

use super::spans::{finish, finish_padded, read, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use serde_json::{json, Value};
use std::ops::Range;

pub const KIND: &str = "Hotline Miami 2 save";
const END: [u8; 4] = [0xEF, 0xBE, 0xAD, 0xDE];

/// The scenes in the order the game lists them.
const SCENES: [&str; 27] = [
    "Midnight Animal",
    "Down Under",
    "Homicide",
    "Hard News",
    "Final Cut",
    "First Trial",
    "Moving Up",
    "No Mercy",
    "Execution",
    "Ambush",
    "Into the Pit",
    "Dead Ahead",
    "Death Wish",
    "Subway",
    "Stronghold",
    "Withdrawal",
    "Casualties",
    "First Blood",
    "Demolition",
    "House Call",
    "Release",
    "Seizure",
    "Blood Money",
    "Caught",
    "Take Over",
    "Apocalypse",
    "The Abyss",
];

const COLUMNS: [(&str, &str, Kind); 4] = [
    ("levels.dat", "Unlocked", Kind::Tick),
    ("hardlevels.dat", "Unlocked on hard", Kind::Tick),
    ("highscore", "High score", Kind::Number(0, i32::MAX as i64)),
    ("hardscore", "High score on hard", Kind::Number(0, i32::MAX as i64)),
];

struct File<'a> {
    name: &'a [u8],
    /// Where the length of the data is.
    size: usize,
    data: Range<usize>,
}

fn files(d: &[u8]) -> Option<Vec<File<'_>>> {
    let mut out = vec![];
    let mut p = 0;
    while d.get(p..)? != END {
        let n = u32_at(d, p)? as usize;
        if n == 0 || n > 260 || out.len() > 10_000 {
            return None;
        }
        let size = p + 4 + n;
        let name = d.get(p + 4..size)?;
        let end = (size + 4).checked_add(u32_at(d, size)? as usize).filter(|e| *e <= d.len())?;
        out.push(File { name, size, data: size + 4..end });
        p = end;
    }
    Some(out)
}

/// The save without the zeros a Vita file has behind it.
fn used(d: &[u8]) -> &[u8] {
    &d[..d.iter().rposition(|b| *b != 0).map_or(0, |n| n + 1)]
}

/// Every line of a file, which ends with a line break.
fn lines(d: &[u8], f: &File) -> Vec<Range<usize>> {
    let mut at = f.data.start;
    let mut out = vec![];
    for l in d[f.data.clone()].split_inclusive(|c| *c == b'\n') {
        out.push(at..at + l.len() - usize::from(l.ends_with(b"\n")));
        at += l.len();
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    let d = used(d);
    d.ends_with(&END) && files(d).is_some_and(|f| f.iter().any(|f| f.name == b"hardlevels.dat"))
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = used(file);
    let files = files(d).ok_or(problem!(OtherFile, "not a Hotline Miami 2 save"))?;
    let mut rows: Vec<Value> = SCENES.iter().map(|s| json!({ "Scene": s })).collect();
    let mut spans = vec![];
    for (name, label, kind) in COLUMNS {
        let Some(f) = files.iter().find(|f| f.name == name.as_bytes()) else { continue };
        let all = lines(d, f);
        if all.len() != SCENES.len() {
            continue;
        }
        for (i, r) in all.into_iter().enumerate() {
            let Some(v) = read(&d[r.clone()], kind) else { continue };
            rows[i][label] = v;
            spans.push((format!("/Scenes/{i}/{label}"), Span { at: vec![r], lengths: vec![f.size], kind }));
        }
    }
    if spans.is_empty() {
        return Err(problem!(Missing, "no scenes in this save").into());
    }
    let done = if d.len() == file.len() { finish } else { finish_padded };
    Ok(done(file, json!({ "Scenes": rows }), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let file = |name: &str, s: &str| [&(name.len() as u32).to_le_bytes()[..], name.as_bytes(), &(s.len() as u32).to_le_bytes(), s.as_bytes()].concat();
        [
            file("/volume.dat", "\u{1}\0\0\0\u{2}\0\0\0"),
            file("hardlevels.dat", &"0\n".repeat(27)),
            file("highscore", &"7200\n".repeat(27)),
            file("levels.dat", &format!("011\n{}", "1\n".repeat(26))),
            file("money.dat", "0"),
            END.to_vec(),
        ]
        .concat()
    }

    #[test]
    fn edits_scenes() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Scenes/11/Scene").unwrap(), "Dead Ahead");
        // A damaged line is left alone.
        assert!(doc.view.pointer("/Scenes/0/Unlocked").is_none());
        doc.set("/Scenes/26/Unlocked on hard", true.into()).unwrap();
        doc.set("/Scenes/0/High score", 1_234_567.into()).unwrap();
        doc.set("/Scenes/26/High score", 0.into()).unwrap();
        assert!(doc.set("/Scenes/1/High score", json!(-1)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let mut again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Scenes/0/High score").unwrap(), 1_234_567);
        assert_eq!(again.view.pointer("/Scenes/1/High score").unwrap(), 7200);
        assert_eq!(again.view.pointer("/Scenes/26/Unlocked on hard").unwrap(), true);
        again.set("/Scenes/0/High score", 7200.into()).unwrap();
        again.set("/Scenes/26/High score", 7200.into()).unwrap();
        again.set("/Scenes/26/Unlocked on hard", false.into()).unwrap();
        assert_eq!(again.to_bytes().unwrap(), d);
    }

    #[test]
    fn a_vita_file_keeps_its_size() {
        let mut d = made();
        d.resize(4096, 0);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        doc.set("/Scenes/0/High score", 1_234_567.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), 4096);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        crate::edit_fuzz::edits_hold("vfs.bin", &d, 30);
    }

    #[test]
    fn damage_is_refused() {
        let d = made();
        for i in 0..d.len() {
            assert!(!looks(&d[..i]));
            let mut bad = d.clone();
            bad[i] = 0xFF;
            let _ = parse(&bad);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
