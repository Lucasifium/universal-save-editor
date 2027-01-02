//! WWF No Mercy (Nintendo 64): the note on a Controller Pak with the wrestlers made in the game.
//! 18 records of four outfits each, with the sum of AKI's other wrestling games after it. An outfit
//! starts with the full name and the ring name, seven bits to a letter from the lowest bit up.

use super::aki_wrestling::sum;
use super::bytes::be32;
use super::mpk;
use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "WWF No Mercy save";

const NOTE: usize = 35 * 0x100;
const COUNT: usize = 18;
const OUTFITS: usize = 4;
const OUTFIT: usize = 0x44;
const RECORD: usize = OUTFITS * OUTFIT;
const STRIDE: usize = RECORD + 4;

/// Where each name is in an outfit, how many bytes it takes and how many letters fit.
const NAMES: [(&str, usize, usize, usize); 2] = [("Name", 0, 18, 19), ("Ring name", 18, 9, 10)];

fn is_mercy(code: &[u8; 4]) -> bool {
    code.starts_with(b"NW4")
}

/// The game's note, when at least one wrestler in it is whole.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    let note = mpk::take(d, is_mercy, false)?.1;
    (note.len() == NOTE && !wrestlers(&note).is_empty()).then_some(note)
}

/// The wrestlers whose sum is right, by number and place.
fn wrestlers(note: &[u8]) -> Vec<(usize, usize)> {
    let whole = |at: usize| {
        let r = &note[at..at + RECORD];
        r.iter().any(|b| *b != 0) && be32(note, at + RECORD) == sum(r)
    };
    (0..COUNT).map(|i| (i + 1, i * STRIDE)).filter(|(_, at)| whole(*at)).collect()
}

/// The name in some bytes, unless it holds something no name can.
fn text(b: &[u8]) -> Option<String> {
    let letter = |i: usize| (0..7).fold(0, |c, k| c | (b[(i * 7 + k) / 8] >> ((i * 7 + k) % 8) & 1) << k);
    let letters: Vec<u8> = (0..b.len() * 8 / 7).map(letter).take_while(|c| *c != 0).collect();
    (!letters.is_empty() && letters.iter().all(|c| (0x20..0x7f).contains(c))).then(|| letters.into_iter().map(char::from).collect())
}

/// The bits past the last letter are always clear.
fn pack(name: &str, b: &mut [u8]) {
    b.fill(0);
    for (i, c) in name.bytes().enumerate() {
        for k in (0..7).filter(|k| c >> k & 1 == 1) {
            b[(i * 7 + k) / 8] |= 1 << ((i * 7 + k) % 8);
        }
    }
}

/// A name in the note: its place, the bytes and letters it can take, and its wrestler's record.
#[derive(Debug, Clone, Copy)]
struct Name {
    at: usize,
    bytes: usize,
    letters: usize,
    record: usize,
}

#[derive(Debug, Clone)]
struct Names {
    save: Vec<u8>,
    names: Vec<Name>,
}

impl Backend for Names {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.save.clone());
        }
        let mut note = open(&self.save).ok_or(problem!(OtherFile, "not a WWF No Mercy save"))?;
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let n = self.names[*leaf];
            pack(v.as_str().unwrap_or_default(), &mut note[n.at..n.at + n.bytes]);
            let end = n.record + RECORD;
            let new = sum(&note[n.record..end]);
            note[end..end + 4].copy_from_slice(&new.to_be_bytes());
        }
        Ok(mpk::put(&self.save, &note, is_mercy, false))
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let room = self.names[leaf].letters;
        let s = v.as_str().ok_or(problem!(Text))?;
        if s.is_empty() || s.len() > room || !s.bytes().all(|c| (0x20..0x7f).contains(&c)) {
            return Err(problem!(Letters, fmt "expected 1 to {room} plain letters, digits or signs"));
        }
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    let note = open(save).ok_or(problem!(OtherFile, "not a WWF No Mercy save"))?;
    let (mut names, mut editable, mut outfits) = (vec![], std::collections::HashMap::new(), Map::new());
    for outfit in 0..OUTFITS {
        let mut rows = Map::new();
        for (number, record) in wrestlers(&note) {
            let mut row = Map::new();
            for (what, from, bytes, letters) in NAMES {
                let at = record + outfit * OUTFIT + from;
                let Some(name) = text(&note[at..at + bytes]) else { continue };
                editable.insert(format!("/Outfit {}/{number:02}/{what}", outfit + 1), names.len());
                names.push(Name { at, bytes, letters, record });
                row.insert(what.into(), name.into());
            }
            rows.insert(format!("{number:02}"), row.into());
        }
        outfits.insert(format!("Outfit {}", outfit + 1), rows.into());
    }
    let doc = TreeDoc::new(outfits.into(), editable, KIND, Box::new(Names { save: save.to_vec(), names }));
    Ok(doc)
}

/// A made up pak with two wrestlers and another game's note.
#[cfg(any(test, feature = "testing"))]
pub fn sample() -> Vec<u8> {
    let mut note = vec![0; NOTE];
    for (i, name) in ["Player One", "Player Two"].iter().enumerate() {
        let r = &mut note[i * STRIDE..(i + 1) * STRIDE];
        for o in r[..RECORD].chunks_mut(OUTFIT) {
            pack(name, &mut o[..18]);
            pack("Player", &mut o[18..27]);
            o[OUTFIT - 1] = 0x54;
        }
        let new = sum(&r[..RECORD]);
        r[RECORD..].copy_from_slice(&new.to_be_bytes());
    }
    mpk::build(&[(*b"NSFE", vec![7; 256]), (*b"NW4E", note)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrestlers_are_renamed_and_the_other_note_stays() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!((doc.kind_name.as_str(), &doc.to_bytes().unwrap()), (KIND, &d));
        assert_eq!(doc.view["Outfit 4"], serde_json::json!({ "01": { "Name": "Player One", "Ring name": "Player" }, "02": { "Name": "Player Two", "Ring name": "Player" } }));
        doc.set("/Outfit 2/02/Name", "NINETEEN LETTERS OK".into()).unwrap();
        doc.set("/Outfit 2/02/Ring name", "TEN LETTER".into()).unwrap();
        assert!(doc.set("/Outfit 2/02/Name", "TWENTY LETTERS NO GO".into()).is_err());
        assert!(doc.set("/Outfit 2/02/Ring name", "ELEVEN LETT".into()).is_err());
        assert!(doc.set("/Outfit 2/02/Name", "".into()).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view, doc.view);
        assert_eq!(mpk::take(&new, |c| c == b"NSFE", false), mpk::take(&d, |c| c == b"NSFE", false));
        assert_eq!(open(&new).unwrap()[..STRIDE], open(&d).unwrap()[..STRIDE]);
    }

    #[test]
    fn a_wrestler_with_a_wrong_sum_is_left_out() {
        let d = sample();
        let mut note = open(&d).unwrap();
        note[40] ^= 1;
        let d = mpk::put(&d, &note, is_mercy, false);
        assert!(parse(&d).unwrap().view["Outfit 1"].get("01").is_none());
        note[STRIDE + 40] ^= 1;
        assert!(!looks(&mpk::put(&d, &note, is_mercy, false)) && !looks(&d[1..]) && !looks(&[]) && !looks(&vec![0; 0x8000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        // Of the sizes a cartridge save can have, the reader picks the one that opens on an editor.
        base::screens::install(|kind, _| kind == KIND);
        crate::edit_fuzz::edits_hold("wrestling", &sample(), 30);
    }
}
