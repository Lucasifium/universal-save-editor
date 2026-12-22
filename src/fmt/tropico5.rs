//! Tropico 5 dynasty files (`.dyn.sav`): a `BPUL` archive of two Lua texts, the load menu's and
//! the dynasty's. The Swiss bank account is a plain number in the second one.
//!
//! The archive's directory comes last: the names, then for each file (the names are the first)
//! up to eight pieces as place and length. Where it starts and its size are in the header. A
//! number of another length moves everything after it, so those places are written again.

use crate::tree::{Backend, TreeDoc};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Tropico 5 dynasty";
const LIST_AT: usize = 0x1C;
const ROW: usize = 64;
/// A dynasty has a handful of files.
const MOST_FILES: usize = 64;
const KEY: &[u8] = b"\n\tswiss_account = ";
const MOST: i64 = 999_999_999;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The files of the archive: where the row of each is and its bytes. The names come first.
fn files(d: &[u8]) -> Option<Vec<(usize, Range<usize>)>> {
    let (list, size) = (u32_at(d, LIST_AT)?, u32_at(d, LIST_AT + 4)?);
    if !d.starts_with(b"BPUL") || size % ROW != 0 || size > MOST_FILES * ROW || list.checked_add(size)? != d.len() {
        return None;
    }
    (list..d.len())
        .step_by(ROW)
        .map(|row| {
            let (at, len) = (u32_at(d, row)?, u32_at(d, row + 4)?);
            let end = at.checked_add(len).filter(|end| *end <= list)?;
            // Only files in one piece.
            d[row + 8..row + ROW].iter().all(|b| *b == 0).then_some((row, at..end))
        })
        .collect()
}

/// The whole number after `key`, which has to be there once.
fn number(d: &[u8], within: &Range<usize>, key: &[u8]) -> Option<(Range<usize>, i64)> {
    let text = &d[within.clone()];
    let at = super::find_bytes(text, key)? + key.len();
    if super::find_bytes(&text[at..], key).is_some() {
        return None;
    }
    let len = text[at..].iter().position(|b| !b.is_ascii_digit())?;
    let n = std::str::from_utf8(&text[at..at + len]).ok()?.parse().ok()?;
    let start = within.start + at;
    (text[at + len] == b',').then_some((start..start + len, n))
}

#[derive(Clone, Debug)]
struct Dynasty {
    data: Arc<Vec<u8>>,
    at: Range<usize>,
    /// Which file the number is in.
    file: usize,
}

impl Backend for Dynasty {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = (*self.data).clone();
        let Some((_, v)) = changes.last() else { return Ok(out) };
        let text = v.as_i64().ok_or("expected a whole number")?.to_string();
        let grown = text.len() as i64 - self.at.len() as i64;
        let moved = |n: usize| u32::try_from(n as i64 + grown).map(u32::to_le_bytes).map_err(|e| e.to_string());
        for (i, (row, bytes)) in files(&self.data).ok_or("the archive can't be read")?.into_iter().enumerate() {
            if i == self.file {
                out[row + 4..row + 8].copy_from_slice(&moved(bytes.len())?);
            } else if bytes.start >= self.at.end {
                out[row..row + 4].copy_from_slice(&moved(bytes.start)?);
            }
        }
        out[LIST_AT..LIST_AT + 4].copy_from_slice(&moved(u32_at(&self.data, LIST_AT).unwrap_or(0))?);
        out.splice(self.at.clone(), text.into_bytes());
        Ok(out)
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        match v.as_i64() {
            Some(n) if (0..=MOST).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between 0 and {MOST}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let files = files(d)?;
    let (file, (at, swiss)) = files.iter().enumerate().skip(1).find_map(|(i, (_, r))| Some((i, number(d, r, KEY)?)))?;
    let menu = &files.get(1)?.1;
    let mut view = json!({ "Swiss bank account": swiss });
    for key in ["Treasury", "Population", "Year"] {
        if let Some((_, n)) = number(d, menu, format!("\n\t{key} = ").as_bytes()) {
            view[key] = json!(n);
        }
    }
    let backend = Dynasty { data: Arc::new(d.to_vec()), at, file };
    let editable = HashMap::from([("/Swiss bank account".to_string(), 0)]);
    Some(TreeDoc::new(view, editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let parts: [&[u8]; 4] = [
            b"return {\n\tTreasury = 622725,\n\tYear = 1994,\n}",
            b"{\n\tfilename = \"a\",\n\tswiss_account = 950,\n\tx = 1,\n}",
            b"last file",
            b"\x02\0\0\0\0\0\0\0\x0c\0metadata.lua",
        ];
        let mut d = b"BPUL".to_vec();
        d.resize(0x5C, 0);
        let rows: Vec<[usize; 2]> = parts
            .iter()
            .map(|p| {
                d.extend_from_slice(p);
                [d.len() - p.len(), p.len()]
            })
            .collect();
        let list = d.len() as u32;
        for i in [3, 0, 1, 2] {
            let row: Vec<u8> = rows[i].iter().flat_map(|n| (*n as u32).to_le_bytes()).collect();
            d.extend(row);
            d.resize(d.len() + ROW - 8, 0);
        }
        d[LIST_AT..LIST_AT + 4].copy_from_slice(&list.to_le_bytes());
        d[LIST_AT + 4..LIST_AT + 8].copy_from_slice(&(4 * ROW as u32).to_le_bytes());
        d
    }

    #[test]
    fn a_longer_number_moves_the_rest() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(*doc.view, json!({ "Swiss bank account": 950, "Treasury": 622725, "Year": 1994 }));
        assert!(doc.set("/Swiss bank account", json!(MOST + 1)).is_err());
        doc.set("/Swiss bank account", json!(25_000_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        let last = files(&out).unwrap()[3].1.clone();
        assert_eq!(&out[last], b"last file");
        let mut back = parse(&out).unwrap();
        back.set("/Swiss bank account", json!(950)).unwrap();
        assert_eq!(back.to_bytes().unwrap(), d);
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_none());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
