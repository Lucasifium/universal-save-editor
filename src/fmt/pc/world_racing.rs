//! Mercedes-Benz World Racing and World Racing 2 careers (`Career.wrc`): tables with named
//! columns. A cell is a number or a text with its kind in front, and the first cell of a column
//! is what an empty one holds. The player's score is the total of the scores by character.

use super::super::bytes::i32_at;
use super::super::fields::{Builder, Checksum, Kind};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const FIRST: &str = "World Racing career";
const SECOND: &str = "World Racing 2 career";
/// The highest score in a public save.
const MOST_SCORE: i64 = 2_517_484;
/// The table of what can be unlocked, the list on the screen and one entry of it.
const UNLOCKS: [(&str, &str, &str); 4] =
    [("CarsDB", "Cars", "Car"), ("TracksDB", "Tracks", "Race track"), ("ChampShipsDB", "Championships", "Championship"), ("MissionsDB", "Missions", "Mission")];

struct Column<'a> {
    table: &'a str,
    name: &'a str,
    /// The kind of each cell and where its value stands, without the first.
    cells: Vec<(u8, usize)>,
}

const NUMBER: u8 = 1;
const TEXT: u8 = 16;

fn text<'a>(w: &mut Walk<'a>) -> Option<&'a [u8]> {
    let n = w.u32()? as usize;
    let text = w.take(n)?;
    // A text that isn't empty has a zero behind it.
    (n == 0 || w.u8()? == 0).then_some(text)
}

fn name<'a>(w: &mut Walk<'a>) -> Option<&'a str> {
    std::str::from_utf8(text(w)?).ok()
}

fn open(d: &[u8]) -> Option<Vec<Column<'_>>> {
    let mut w = Walk::new(d);
    (w.take(4)? == b"NDDS").then_some(())?;
    let mut out: Vec<Column> = vec![];
    let (mut table, mut rows, mut in_column, mut label) = ("", 0, false, "");
    while w.at < d.len() {
        match w.take(4)? {
            b"NDTB" => in_column = false,
            b"NDCO" => in_column = true,
            b"VAEn" => rows = w.u32()?,
            b"VAId" => drop(w.take(4)?),
            b"VAst" => drop(w.take(12)?),
            b"VAau" | b"VAiC" | b"VAiU" => drop(w.take(1)?),
            b"VALb" if in_column => label = name(&mut w)?,
            b"VALb" => table = name(&mut w)?,
            b"VASM" | b"VAST" | b"VAIC" => drop(text(&mut w)?),
            b"VASC" => {
                text(&mut w)?;
                w.u32()?;
                let mut cells = vec![];
                for row in 0..rows {
                    let kind = w.u8()?;
                    if row > 0 {
                        cells.push((kind, w.at));
                    }
                    match kind {
                        0 => {}
                        NUMBER | 2 => drop(w.take(4)?),
                        TEXT => drop(text(&mut w)?),
                        _ => return None,
                    }
                }
                out.push(Column { table, name: label, cells });
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The player's score, and the scores it is made of.
fn scores(all: &[Column]) -> Option<(usize, Vec<usize>)> {
    let find = |table, name| all.iter().find(|c| c.table == table && c.name == name).map(|c| &c.cells[..]);
    let &(NUMBER, total) = find("GameplayDrivers", "Score")?.first()? else { return None };
    Some((total, find("PlayerCharacter", "CharacterScores")?.iter().filter(|c| c.0 == NUMBER).map(|c| c.1).collect()))
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some_and(|all| scores(&all).is_some())
}

/// Puts what the score gained or lost into the largest of the scores behind it.
fn settle(d: &mut Vec<u8>, before: &[u8]) {
    let Some((main, at)) = open(d).and_then(|all| {
        let (total, parts) = scores(&all)?;
        (i32_at(d, total) != i32_at(before, total)).then_some(())?;
        let value = |at: &usize| i64::from(i32_at(d, *at).unwrap_or_default());
        let main = *parts.iter().max_by_key(|at| value(at))?;
        let rest: i64 = parts.iter().filter(|at| **at != main).map(value).sum();
        Some((i32::try_from(value(&total) - rest).ok()?, main))
    }) else {
        return;
    };
    d[at..at + 4].copy_from_slice(&main.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = open(d).ok_or(ODD)?;
    let (score, _) = scores(&all).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Player", tx("Score")], score, Kind::I32, 0, MOST_SCORE);
    if let Some((TEXT, at)) = all.iter().find(|c| c.table == "GameplayDrivers" && c.name == "Name").and_then(|c| c.cells.first()) {
        let mut w = Walk { d, at: *at };
        b.info(&["Player", "Name"], text(&mut w).map(|t| String::from_utf8_lossy(t).into_owned()).unwrap_or_default());
    }
    for (table, list, one) in UNLOCKS {
        let Some(flags) = all.iter().find(|c| c.table == table && c.name == "FlagRelease") else { continue };
        for (i, (kind, at)) in flags.cells.iter().enumerate() {
            if *kind == NUMBER && matches!(i32_at(d, *at), Some(0 | 1)) {
                b.tick(&[list, &format!("{one} {}", i + 1), tx("Unlocked")], *at, Kind::U32, 0);
            }
        }
    }
    let first = all.iter().any(|c| c.table == "ChampShipsDB");
    Ok(b.finish(if first { FIRST } else { SECOND }, Checksum::Against(settle)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(first: bool) -> Vec<u8> {
        let text = |s: &str| [&(s.len() as u32).to_le_bytes()[..], s.as_bytes(), if s.is_empty() { b"" } else { b"\0" }].concat();
        let num = |n: i32| [&[1][..], &n.to_le_bytes()].concat();
        let column = |label: &str, rows: &[Vec<u8>]| {
            let mut c = [b"NDCOVAEn", &(rows.len() as u32 + 1).to_le_bytes()[..], b"VAId\x01\0\0\0VALb", &text(label), b"VAiU\x01"].concat();
            for (tag, path) in [(b"VASM", "C:\\base"), (b"VAST", ""), (b"VAIC", ""), (b"VASC", "")] {
                c.extend([&tag[..], &text(path)].concat());
            }
            c.extend([1, 0, 0, 0, 0]);
            c.extend(rows.concat());
            c
        };
        let table = |label: &str, columns: &[Vec<u8>]| [&b"NDTBVAEn\x01\0\0\0VAId\x05\0\0\0VAiC\0VALb"[..], &text(label), &columns.concat()].concat();
        let mut d = b"NDDSVAEn\x16\0\0\0VAst\0\0\0\0\x03\0\0\0\x01\0\0\0VAau\0".to_vec();
        let named = |s: &str| [&[16][..], &text(s)].concat();
        d.extend(table("GameplayDrivers", &[column("Name", &[named("Player"), named("Steve")]), column("Score", &[num(700), num(50)])]));
        d.extend(table("PlayerCharacter", &[column("CharacterScores", &[num(300), num(500), num(-100)])]));
        d.extend(table("CarsDB", &[column("FlagRelease", &[num(1), num(0), vec![0], num(1)]), column("kmDistance", &[[&[2][..], &1f32.to_le_bytes()].concat()])]));
        if first {
            d.extend(table("ChampShipsDB", &[column("FlagRelease", &[num(0)])]));
        }
        d
    }

    #[test]
    fn score_and_unlocks_change() {
        for first in [true, false] {
            let d = sample(first);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (if first { FIRST } else { SECOND }, d.clone()));
            assert_eq!(doc.view["Player"], serde_json::json!({ "Score": 700, "Name": "Player" }));
            assert!(doc.view.pointer("/Cars/Car 3").is_none() && doc.view.pointer("/Cars/Car 4").is_some());
            doc.set("/Player/Score", 5_000.into()).unwrap();
            doc.set("/Cars/Car 2/Unlocked", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            let all = open(&out).unwrap();
            let parts: Vec<_> = scores(&all).unwrap().1.iter().map(|at| i32_at(&out, *at).unwrap()).collect();
            assert_eq!(parts, [300, 4_800, -100]);
            for n in 0..d.len() {
                looks(&d[..n]);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Career.wrc", &sample(true), 30);
    }
}
