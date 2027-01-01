//! Tropico 3 saves: a `BPUL` archive whose first file is the packed game state, in the same
//! blocks as a whole Tropico 4 save (see `tropico4`). The archive's list of files has an offset
//! and a size for each, so the files after the state move when its size changes.
//!
//! The treasury is the number under `money` in the table that also holds the score, the report
//! points and the edicts issued. It is below zero for an island in debt.

use super::tropico4::{blocks, numbers, repack, text_ids, u32_at, unpack_all, MOST};
use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Tropico 3 save";
const HEAD: usize = 92;
/// Where the head keeps the place and the size of the list of files.
const LIST: usize = 28;

struct Files {
    /// Where the list is.
    list: Range<usize>,
    /// Where the packed state is.
    state: Range<usize>,
}

fn files(d: &[u8]) -> Option<Files> {
    let u = |at: usize| Some(u32_at(d, at)? as usize);
    if !d.starts_with(b"BPUL") || u(4)? != HEAD || !d.get(HEAD..)?.starts_with(b"ZLIB") {
        return None;
    }
    let from = u(LIST)?;
    let list = from..from.checked_add(u(LIST + 4)?).filter(|e| *e <= d.len())?;
    if list.len() % 8 != 0 || list.len() > 0x1_0000 {
        return None;
    }
    let mut state = None;
    for at in list.clone().step_by(8) {
        let (start, size) = (u(at)?, u(at + 4)?);
        let end = start.checked_add(size).filter(|e| *e <= d.len())?;
        if start == HEAD && size > 0 && state.replace(start..end).is_some() {
            return None;
        }
    }
    let state = state?;
    // Everything else has to come after the state, or it could not move.
    (state.end <= list.start).then_some(Files { list, state })
}

#[derive(Clone, Debug)]
struct Tropico {
    file: Arc<Vec<u8>>,
    data: Arc<Vec<u8>>,
    at: Vec<usize>,
}

impl Backend for Tropico {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok((*self.file).clone());
        }
        let mut data = (*self.data).clone();
        for (i, v) in changes {
            let n = v.as_i64().and_then(|n| i32::try_from(n).ok()).ok_or(problem!(Whole))?;
            data[self.at[*i]..self.at[*i] + 4].copy_from_slice(&n.to_le_bytes());
        }
        let f = files(&self.file).ok_or(problem!(OtherFile, "not a Tropico 3 save"))?;
        let packed = repack(&self.file[f.state.clone()], &self.data, &data)?;
        let mut out = [&self.file[..f.state.start], &packed, &self.file[f.state.end..]].concat();
        let moved = |n: usize| u32::try_from(n - f.state.end + f.state.start + packed.len()).map_err(|e| e.to_string());
        out[LIST..LIST + 4].copy_from_slice(&moved(f.list.start)?.to_le_bytes());
        for old in f.list.clone().step_by(8) {
            let here = old - f.state.end + f.state.start + packed.len();
            let start = u32_at(&self.file, old).ok_or(problem!(CutOff, "the list of files is cut off"))? as usize;
            if start == HEAD {
                out[here + 4..here + 8].copy_from_slice(&(packed.len() as u32).to_le_bytes());
            } else if start >= f.state.end {
                out[here..here + 4].copy_from_slice(&moved(start)?.to_le_bytes());
            }
        }
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let least = if leaf == 0 { -MOST } else { 0 };
        match v.as_i64() {
            Some(n) if (least..=MOST).contains(&n) => Ok(()),
            _ => Err(format!("this must be a whole number from {least} to {MOST}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let f = files(d)?;
    let packed = &d[f.state];
    blocks(packed)?;
    let data = unpack_all(packed)?;
    // The names of the table's other values, as the ids their texts have.
    let near: Vec<Vec<[u8; 4]>> = ["score", "report_points", "edicts_issued"].iter().map(|k| text_ids(&data, k)).collect();
    // A made-up file could hold any number of these.
    if near.iter().any(|ids| ids.len() > 64) {
        return None;
    }
    let counts = |at: &usize| {
        let around = &data[at.saturating_sub(0x80)..data.len().min(*at + 0x80)];
        near.iter().all(|ids| ids.iter().any(|id| super::find_bytes(around, id).is_some()))
    };
    let here: Vec<usize> = numbers(&data, "money", 0, data.len()).into_iter().filter(counts).collect();
    let [money] = here[..] else { return None };
    let read = |at: usize| u32_at(&data, at).map(|n| i64::from(n as i32));
    let mut at = vec![money];
    let mut view = Map::new();
    let mut editable = HashMap::new();
    view.insert("Treasury".into(), read(money).filter(|n| (-MOST..=MOST).contains(n))?.into());
    editable.insert("/Treasury".to_string(), 0);
    // The account comes a little earlier in the same table.
    if let [swiss] = numbers(&data, "swiss_account", money.saturating_sub(0x1000), money)[..] {
        if let Some(n) = read(swiss).filter(|n| (0..=MOST).contains(n)) {
            view.insert("Swiss bank account".into(), n.into());
            editable.insert("/Swiss bank account".to_string(), at.len());
            at.push(swiss);
        }
    }
    let backend = Tropico { file: Arc::new(d.to_vec()), data: Arc::new(data), at };
    Some(TreeDoc::new(Value::Object(view), editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::super::tropico4::tests::{number, pack, text};
    use super::*;

    fn inner() -> Vec<u8> {
        let again = |id: u32| [&0u32.to_le_bytes()[..], &id.to_le_bytes()].concat();
        let mut d = vec![7; 0x1_0000 - 60];
        // Another table with money of its own, then the player's.
        d.extend([text(9, "money"), number(10, 55), vec![0; 300]].concat());
        d.extend([text(12, "swiss_account"), number(13, 77), text(14, "score"), again(10), text(15, "report_points"), again(10)].concat());
        d.extend([again(9), number(16, -2100), text(17, "edicts_issued"), vec![0; 40_000]].concat());
        d
    }

    fn save() -> Vec<u8> {
        let state = pack(&inner());
        let mut d = b"BPUL".to_vec();
        for n in [92, 8, 0xFFFF_FFFF, 0, 0, 1, (HEAD + state.len() + 6) as u32, 32] {
            d.extend(n.to_le_bytes());
        }
        d.resize(HEAD, 0);
        d.extend(&state);
        d.extend(b"[Info]");
        let end = (HEAD + state.len()) as u32;
        for n in [HEAD as u32, state.len() as u32, end, 6, 0, 0, end + 38, 7] {
            d.extend(n.to_le_bytes());
        }
        d.extend(b"picture");
        d
    }

    #[test]
    fn the_files_after_the_state_move_along() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view, serde_json::json!({"Treasury": -2100, "Swiss bank account": 77}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Treasury", 1_234_567.into()).unwrap();
        doc.set("/Swiss bank account", 900.into()).unwrap();
        assert!(doc.set("/Swiss bank account", (-1).into()).is_err());
        let new = doc.to_bytes().unwrap();
        assert_ne!(new.len(), d.len());
        assert_eq!(parse(&new).unwrap().view, serde_json::json!({"Treasury": 1_234_567, "Swiss bank account": 900}));
        let list = files(&new).unwrap().list;
        let file = |i: usize| {
            let at = |k: usize| u32_at(&new, list.start + 8 * i + k).unwrap() as usize;
            &new[at(0)..at(0) + at(4)]
        };
        assert_eq!((file(1), file(3)), (&b"[Info]"[..], &b"picture"[..]));
    }

    #[test]
    fn other_files_are_not_taken() {
        let d = save();
        assert!(parse(&d[..d.len() - 1]).is_none());
        assert!(parse(&d[HEAD..]).is_none());
    }
}
