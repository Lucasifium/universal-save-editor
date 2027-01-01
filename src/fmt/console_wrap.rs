//! Console copies of saves the editor already knows from the PC: the part the console wraps
//! around them is taken off when one is opened and put back when it is saved, so the same
//! screen reads both.

use std::sync::Arc;

use super::{bugfables, dai, deusex_ps2, mea};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// Bug Fables on the Switch: the text behind a .NET length, zeros up to a fixed size.
    BugFablesSwitch { size: usize },
    /// Bug Fables on Xbox: the settings and the three save slots in one file of 16 KB blocks.
    BugFablesXbox { original: Arc<Vec<u8>>, slot: usize },
    /// Dragon Age: Inquisition on PlayStation: the data block of the PC file on its own
    /// (the header block is kept in a separate file).
    InquisitionBody,
    /// Deus Ex on the PlayStation 2: every map visited, each packed; this is the map JC is on.
    DeusExMap(deusex_ps2::Map),
}

pub struct Opened {
    pub wrap: Wrap,
    pub inner: Vec<u8>,
    /// The saves the file holds, when it holds several.
    pub entries: Vec<String>,
}

const XBOX_BLOCK: usize = 0x4000;
const INQUISITION_HEADER: &[u8; 14] = b"FBHEADER\x00\x01\x00\x00\x00\x00";

/// A .NET 7-bit length at `at`: the number and where the bytes after it start.
fn length(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut n = 0usize;
    for i in 0..4 {
        let b = *d.get(at + i)?;
        n |= usize::from(b & 0x7F) << (7 * i);
        if b < 0x80 {
            return Some((n, at + i + 1));
        }
    }
    None
}

fn put_length(out: &mut Vec<u8>, mut n: usize) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// Bug Fables keeps the same text on every platform; only the PC scrambles it.
fn scramble(text: &[u8]) -> Option<Vec<u8>> {
    let pc = bugfables::xor(std::str::from_utf8(text).ok()?)?.into_bytes();
    bugfables::looks(&pc).then_some(pc)
}

fn unscramble(pc: &[u8]) -> Result<Vec<u8>, String> {
    let bad = "not a Bug Fables save";
    Ok(bugfables::xor(std::str::from_utf8(pc).map_err(|_| bad)?).ok_or(bad)?.into_bytes())
}

fn bug_switch(d: &[u8]) -> Option<Opened> {
    let (n, at) = length(d, 0)?;
    let end = at.checked_add(n)?;
    if n == 0 || d.len() % 1024 != 0 || d.get(end..)?.iter().any(|&b| b != 0) {
        return None;
    }
    let inner = scramble(d.get(at..end)?)?;
    Some(Opened { wrap: Wrap::BugFablesSwitch { size: d.len() }, inner, entries: vec![] })
}

/// The settings and the three slots (an empty one has no bytes).
fn xbox_parts(d: &[u8]) -> Option<Vec<&[u8]>> {
    if d.is_empty() || d.len() % XBOX_BLOCK != 0 || d.get(..4)? != [4, 0, 0, 0] {
        return None;
    }
    let mut at = 4;
    let mut parts = vec![];
    for _ in 0..4 {
        let (n, from) = length(d, at)?;
        at = from.checked_add(n)?;
        parts.push(d.get(from..at)?);
    }
    d[at..].iter().all(|&b| b == 0).then_some(parts)
}

fn slot_name(slot: usize) -> String {
    format!("Slot {slot}")
}

fn bug_xbox(d: &[u8], pick: Option<&str>) -> Option<Opened> {
    let parts = xbox_parts(d)?;
    let saves: Vec<(usize, Vec<u8>)> = (1..4).filter_map(|i| Some((i, scramble(parts[i])?))).collect();
    let chosen = saves.iter().find(|(i, _)| pick == Some(slot_name(*i).as_str())).or(saves.first())?.clone();
    let entries = saves.iter().map(|(i, _)| slot_name(*i)).collect();
    Some(Opened { wrap: Wrap::BugFablesXbox { original: Arc::new(d.to_vec()), slot: chosen.0 }, inner: chosen.1, entries })
}

fn inquisition(d: &[u8]) -> Option<Opened> {
    if d.get(4..12)? != b"FB\0SAVE\n" || u32::from_le_bytes(d[..4].try_into().ok()?) != mea::crc32(&d[4..], mea::CRC_SEED) {
        return None;
    }
    let mut head = vec![0; 4];
    head.extend_from_slice(INQUISITION_HEADER);
    let crc = mea::crc32(&head[4..], mea::CRC_SEED);
    head[..4].copy_from_slice(&crc.to_le_bytes());
    let mut inner = b"FBCHUNKS\x01\x00".to_vec();
    inner.extend((head.len() as u32).to_le_bytes());
    inner.extend((d.len() as u32).to_le_bytes());
    inner.extend(head);
    inner.extend_from_slice(d);
    dai::parse(&inner).is_ok().then_some(Opened { wrap: Wrap::InquisitionBody, inner, entries: vec![] })
}

fn deus_ex(d: &[u8]) -> Option<Opened> {
    let (map, inner) = deusex_ps2::unpack(d)?;
    Some(Opened { wrap: Wrap::DeusExMap(map), inner, entries: vec![] })
}

pub fn open(d: &[u8], pick: Option<&str>) -> Option<Opened> {
    deus_ex(d).or_else(|| inquisition(d)).or_else(|| bug_xbox(d, pick)).or_else(|| bug_switch(d))
}

impl Wrap {
    pub fn name(&self) -> String {
        match self {
            Wrap::BugFablesSwitch { .. } => "Bug Fables save (Switch)".into(),
            Wrap::BugFablesXbox { slot, .. } => format!("Bug Fables save (Xbox, {})", slot_name(*slot)),
            Wrap::InquisitionBody => "Dragon Age: Inquisition save data (PlayStation)".into(),
            Wrap::DeusExMap(map) => format!("Deus Ex: The Conspiracy map ({})", map.name),
        }
    }

    /// The console's file again, around the save `inner`.
    pub fn close(&self, inner: &[u8]) -> Result<Vec<u8>, String> {
        match self {
            Wrap::BugFablesSwitch { size } => {
                let text = unscramble(inner)?;
                let mut out = vec![];
                put_length(&mut out, text.len());
                out.extend(text);
                if out.len() > *size {
                    return Err(problem!(WontFit, "the save no longer fits its file").into());
                }
                out.resize(*size, 0);
                Ok(out)
            }
            Wrap::BugFablesXbox { original, slot } => {
                let parts = xbox_parts(original).ok_or(problem!(OtherFile, "not a Bug Fables save"))?;
                let text = unscramble(inner)?;
                let mut out = vec![4, 0, 0, 0];
                for (i, part) in parts.iter().enumerate() {
                    let part = if i == *slot { &text[..] } else { part };
                    put_length(&mut out, part.len());
                    out.extend_from_slice(part);
                }
                out.resize(original.len().max(out.len().next_multiple_of(XBOX_BLOCK)), 0);
                Ok(out)
            }
            Wrap::InquisitionBody => {
                let (_, (at, len)) = mea::blocks(inner).ok_or(problem!(OtherFile, "not a Dragon Age: Inquisition save"))?;
                Ok(inner[at..at + len].to_vec())
            }
            Wrap::DeusExMap(map) => map.pack(inner),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> Vec<u8> {
        let book = "True,False,False";
        format!("-7,0,3.17,False,True,False,False,False,False,Test\n0,17,17,17,9,4,0,2\n27,140,140,39,39,367,0,1,2,32,5,4,99,2,46,6\n@\n@\n0@61\n0,1,27@27,41@\n0,-2\n@\n0,10,-1\n{book}@{book}@{book}@{book}@{book}\n0\n\n0\n0\n0\n0\n0,0@0,0").into_bytes()
    }

    fn switch() -> Vec<u8> {
        let mut d = vec![];
        put_length(&mut d, text().len());
        d.extend(text());
        d.resize(4096, 0);
        d
    }

    fn xbox() -> Vec<u8> {
        let mut d = vec![4, 0, 0, 0];
        for part in [&b"UpArrow\nDownArrow"[..], &text(), b"", &text()] {
            put_length(&mut d, part.len());
            d.extend_from_slice(part);
        }
        d.resize(XBOX_BLOCK, 0);
        d
    }

    #[test]
    fn switch_saves_read_as_the_pc_ones() {
        let d = switch();
        let o = open(&d, None).unwrap();
        assert!(bugfables::looks(&o.inner));
        assert_eq!(o.wrap.close(&o.inner).unwrap(), d);
        let mut t = bugfables::parse(&o.inner).unwrap();
        t.set("/Bug Fables/Berries", serde_json::json!(999)).unwrap();
        let out = o.wrap.close(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(bugfables::parse(&open(&out, None).unwrap().inner).unwrap().view["Bug Fables"]["Berries"], 999);
    }

    #[test]
    fn an_xbox_slot_is_edited_and_the_others_kept() {
        let d = xbox();
        let o = open(&d, Some("Slot 3")).unwrap();
        assert_eq!(o.entries, ["Slot 1", "Slot 3"]);
        assert_eq!(o.wrap.close(&o.inner).unwrap(), d);
        let mut t = bugfables::parse(&o.inner).unwrap();
        t.set("/Bug Fables/Berries", serde_json::json!(5)).unwrap();
        let out = o.wrap.close(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(out.len(), XBOX_BLOCK);
        let first = |d: &[u8], slot| bugfables::parse(&open(d, Some(slot)).unwrap().inner).unwrap().view["Bug Fables"]["Berries"].clone();
        assert_eq!(first(&out, "Slot 3"), 5);
        assert_eq!(first(&out, "Slot 1"), 367);
    }

    #[test]
    fn a_playstation_inquisition_body_keeps_its_bytes() {
        let whole = crate::fmt::dai::tests::synthetic();
        let (_, (at, len)) = crate::fmt::mea::blocks(&whole).unwrap();
        let body = &whole[at..at + len];
        let o = open(body, None).unwrap();
        assert!(matches!(o.wrap, Wrap::InquisitionBody));
        assert!(crate::fmt::dai::parse(&o.inner).is_ok());
        assert_eq!(o.wrap.close(&o.inner).unwrap(), body);
    }

    #[test]
    fn other_files_are_left_alone() {
        for d in [vec![0u8; XBOX_BLOCK], b"\x04\0\0\0hello".to_vec(), vec![3, b'a', b'b', b'c', 0]] {
            assert!(open(&d, None).is_none());
        }
        let mut d = switch();
        d[4000] = 1;
        assert!(open(&d, None).is_none());
    }
}
