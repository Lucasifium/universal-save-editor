//! Dead Cells saves (`user_0.dat` and friends): a 59-byte header with a SHA-1 of the whole
//! file (taken with the hash field zeroed), then one zlib stream holding the save's chunks.
//!
//! Layout from the Dead Cells Community Modding Docs ("Save Files"). Each chunk starts with its
//! size. The first is the player's progress as hxbit data, which opens as named values; the run
//! in progress and the few numbers after it are kept as they are. Saving packs the chunks again
//! and writes a fresh SHA-1.

use super::hxbit::{Block, Type};
use crate::tree::{Backend, TreeDoc};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;

pub const KIND: &str = "Dead Cells save";

pub const HEADER: usize = 59;
/// Real saves unpack to 1 or 2 MB.
const LARGEST: u64 = 256 << 20;
const SUM: std::ops::Range<usize> = 5..25;

fn sum(file: &[u8]) -> [u8; 20] {
    let mut h = Sha1::new();
    h.update(&file[..SUM.start]);
    h.update([0u8; 20]);
    h.update(&file[SUM.end..]);
    h.finalize().into()
}

pub fn looks(d: &[u8]) -> bool {
    const MAGICS: [[u8; 4]; 4] = [[0xDE, 0xAD, 0xCE, 0x11], [0x11, 0xCE, 0xAD, 0xDE], [0x20, 0xDE, 0xAD, 0x19], [0x19, 0xAD, 0xDE, 0x20]];
    d.len() > HEADER + 2 && MAGICS.iter().any(|m| d.starts_with(m))
}

/// The header (with its checksum checked) and the unpacked chunks.
pub fn open(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if !looks(d) || d[SUM] != sum(d) {
        return None;
    }
    let mut out = vec![];
    let mut z = flate2::bufread::ZlibDecoder::new(&d[HEADER..]);
    z.by_ref().take(LARGEST + 1).read_to_end(&mut out).ok()?;
    // Anything after the packed data would be lost on saving.
    if out.len() as u64 > LARGEST || z.total_in() != (d.len() - HEADER) as u64 {
        return None;
    }
    Some((d[..HEADER].to_vec(), out))
}

/// The save file for `header` and the (edited) chunks: packed at the game's level 9, with a
/// new checksum.
pub fn close(header: &[u8], chunks: &[u8]) -> Result<Vec<u8>, String> {
    let mut e = flate2::write::ZlibEncoder::new(header.to_vec(), flate2::Compression::best());
    e.write_all(chunks).map_err(|e| e.to_string())?;
    let mut file = e.finish().map_err(|e| e.to_string())?;
    let s = sum(&file);
    file[SUM].copy_from_slice(&s);
    Ok(file)
}

/// The hxbit text "HXS" and the version after it, which follow the first chunk's size.
const PROGRESS: &[u8] = b"\x04HXS\x01";

/// Whether these are a save's chunks, with the player's progress first.
pub fn looks_chunks(d: &[u8]) -> bool {
    d.len() > 16 && d[4..].starts_with(PROGRESS)
}

#[derive(Clone, Debug)]
struct Progress {
    raw: Arc<Vec<u8>>,
    block: Arc<Block>,
    /// Where the chunks after the progress start.
    rest: usize,
    types: Arc<Vec<(String, Type)>>,
}

/// The progress chunk by name.
pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !looks_chunks(d) {
        return None;
    }
    let size = u32::from_le_bytes(d[..4].try_into().ok()?) as usize;
    let rest = size.checked_add(4)?;
    let block = Block::parse(d.get(4..rest)?, "User")?;
    let view = block.view();
    let types = block.editable("");
    let editable: HashMap<String, usize> = types.iter().enumerate().map(|(i, t)| (t.0.clone(), i)).collect();
    let backend = Progress { raw: Arc::new(d.to_vec()), block: Arc::new(block), rest, types: Arc::new(types) };
    Some(TreeDoc::new(view, editable, KIND, Box::new(backend)))
}

impl Backend for Progress {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.to_vec());
        }
        let progress = self.block.with(view)?.write();
        // Read back before anything is saved: an object can be mentioned from more than one place.
        if Block::parse(&progress, "User").is_none_or(|b| b.view() != *view) {
            return Err(problem!(Reread, "the progress no longer reads the same after this change").into());
        }
        let mut out = (progress.len() as u32).to_le_bytes().to_vec();
        out.extend(progress);
        out.extend(&self.raw[self.rest..]);
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match (self.types.get(leaf), v.as_f64()) {
            (Some((_, Type::Float)), Some(f)) => (f as f32).to_string().parse::<f64>().map_or(v, Value::from),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Some((p, t)) = self.types.get(leaf) else { return Ok(()) };
        // cap: the game has five Boss Stem Cells
        if p == "/bossRuneActivated" && !v.as_i64().is_some_and(|n| (0..=5).contains(&n)) {
            return Err("0 to 5".into());
        }
        self.block.fits(v, t)
    }

    fn reshapes(&self, leaf: usize) -> bool {
        self.types.get(leaf).is_some_and(|t| matches!(t.1, Type::List(_) | Type::Map(..)))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_checksum() {
        let mut header = vec![0xDE, 0xAD, 0xCE, 0x11, 1];
        header.extend([0u8; 20]);
        header.extend([0xAB; 20]);
        header.extend(b"2025-01-01");
        header.extend(0x1C7u32.to_le_bytes());
        assert_eq!(header.len(), HEADER);
        let chunks = b"\x05\0\0\0hello\x08\0\0\0\0\0\0\0\0\0\xf0\x3f".to_vec();
        let file = close(&header, &chunks).unwrap();
        let (h, c) = open(&file).expect("opens");
        assert_eq!(c, chunks);
        assert_eq!(close(&h, &c).unwrap(), file);
        let mut bad = file.clone();
        bad[HEADER + 3] ^= 1;
        assert!(open(&bad).is_none());
    }

    /// A made-up save: the progress chunk and one more after it.
    fn chunks() -> Vec<u8> {
        use crate::fmt::hxbit::sample::{block, text};
        let user: [(&str, &[u8]); 4] = [("deathMoney", &[1]), ("bossRuneActivated", &[1]), ("itemMeta", &[6, 5, b'M', b'e', b't', b'a']), ("heroSkin", &[4])];
        let meta: [(&str, &[u8]); 2] = [("itemProgress", &[9, 6, 5, b'I', b't', b'e', b'm']), ("permanentItems", &[9, 4])];
        let item: [(&str, &[u8]); 4] = [("itemId", &[4]), ("investedCells", &[1]), ("isNew", &[3]), ("unlocked", &[3])];
        let mut o = vec![1, 50, 0, 2, 2, 3];
        text(&mut o, "Bleeder");
        o.extend([10, 0, 0, 2]);
        text(&mut o, "LadderKey");
        text(&mut o, "PrisonerDefault");
        let b = block(&[("User", &user), ("Meta", &meta), ("Item", &item)], &o);
        let mut d = (b.len() as u32).to_le_bytes().to_vec();
        d.extend(b);
        d.extend([4, 0, 0, 0, 1, 2, 3, 4]);
        d
    }

    #[test]
    fn progress_edits_leave_the_other_chunks_alone() {
        let d = chunks();
        let mut t = parse(&d).expect("reads");
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["itemMeta"]["itemProgress"][0]["investedCells"], 10);
        t.set("/deathMoney", Value::from(5000)).unwrap();
        assert!(t.set("/bossRuneActivated", Value::from(6)).is_err());
        let list = serde_json::json!([{"itemId": "Bleeder", "investedCells": -2, "isNew": false, "unlocked": true}, {"itemId": "Rapier", "investedCells": -2, "isNew": false, "unlocked": true}]);
        t.set("/itemMeta/itemProgress", list.clone()).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(out.ends_with(&d[d.len() - 8..]));
        let back = parse(&out).expect("reads again");
        assert_eq!(back.view["deathMoney"], 5000);
        assert_eq!(back.view["itemMeta"]["itemProgress"], list);
        assert_eq!(back.view["itemMeta"]["permanentItems"], t.view["itemMeta"]["permanentItems"]);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("chunks", &chunks(), 30);
    }
}
