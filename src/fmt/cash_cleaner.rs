//! Cash Cleaner Simulator: an Unreal save packed twice. The outer stream holds what the load
//! screen shows (level, coins) and a second stream with every object of the game, among them the
//! player's own coins and reputation. Both streams are opened here and written again on saving.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::io::{Read, Write};
use std::sync::Arc;

pub const KIND: &str = "Cash Cleaner Simulator save";
const CLASS: &[u8] = b"\x26\0\0\0/Script/CashCleanerSim.CustomSaveData\0";
/// In front of either stream: 1, the size unpacked and the size packed.
const HEAD: usize = 12;
/// The objects' list of bytes: its size, a zero, how many bytes it holds, then the head above.
const LIST: usize = 9 + HEAD;
const GROUPS: &[u8] = b"\x1a\0\0\0SerializedSaveStateGroups\0\x0e\0\0\0ArrayProperty\0\x01\0\0\0\x0d\0\0\0ByteProperty\0\0\0\0\0";
const PLAYER: &[u8] = b"\x0e\0\0\0&player-state\0";
const MOST: usize = 1 << 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    was: u32,
    len: usize,
    /// Where the objects start, and how much of the outer stream follows them.
    at: usize,
    tail: usize,
}

fn crc(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    memchr::memmem::find(d, what)
}

/// A head and its stream, which must be as long as the head says; the bytes read come along.
fn unpack(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    let (size, packed) = (u32_at(d, 4)? as usize, u32_at(d, 8)? as usize);
    if u32_at(d, 0)? != 1 || size > MOST {
        return None;
    }
    let end = HEAD.checked_add(packed)?;
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(d.get(HEAD..end)?).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some((out, end))
}

fn pack(d: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    z.write_all(d).map_err(|e| e.to_string())?;
    let z = z.finish().map_err(|e| e.to_string())?;
    let size = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| "the save is too large".to_string());
    Ok([&1u32.to_le_bytes(), &size(d.len())?, &size(z.len())?, &z[..]].concat())
}

/// The outer stream with the objects unpacked in their place.
pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if d.get(HEAD) != Some(&0x78) || u32_at(d, 0)? != 1 || u32_at(d, 8)? as usize != d.len() - HEAD {
        return None;
    }
    let mut start = vec![];
    flate2::read::ZlibDecoder::new(&d[HEAD..]).take(CLASS.len() as u64).read_to_end(&mut start).ok()?;
    if start != CLASS {
        return None;
    }
    let (outer, _) = unpack(d)?;
    let list = find(&outer, GROUPS)? + GROUPS.len();
    let (size, count) = (u32_at(&outer, list)? as usize, u32_at(&outer, list + 5)? as usize);
    let (inner, packed) = unpack(outer.get(list + 9..)?)?;
    if size != count + 4 || count != packed {
        return None;
    }
    let (at, rest) = (list + LIST, &outer[list + 9 + packed..]);
    let body = [&outer[..at], &inner, rest].concat();
    Some((Packed { file: Arc::new(d.to_vec()), was: crc(&body), len: body.len(), at, tail: rest.len() }, body))
}

pub fn close(p: &Packed, body: &[u8]) -> Result<Vec<u8>, String> {
    if body.len() == p.len && crc(body) == p.was {
        return Ok((*p.file).clone());
    }
    let end = body.len().checked_sub(p.tail).filter(|&e| e >= p.at).ok_or("the save changed while it was open")?;
    let inner = pack(&body[p.at..end])?;
    let n = inner.len() as u32;
    let list = p.at - LIST;
    pack(&[&body[..list], &(n + 4).to_le_bytes(), &body[list + 4..list + 5], &n.to_le_bytes(), &inner, &body[end..]].concat())
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(CLASS)
}

/// Where the whole number `name` is kept, in the part of the save from `from` to `to`.
fn number(d: &[u8], name: &str, from: usize, to: usize) -> Option<usize> {
    let tag = [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0\x0c\0\0\0IntProperty\0\0\0\0\0\x04\0\0\0\0"].concat();
    Some(from + find(d.get(from..to)?, &tag)? + tag.len())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "not a Cash Cleaner Simulator save".to_string();
    if !looks(d) {
        return Err(bad());
    }
    let objects = find(d, GROUPS).ok_or_else(bad)?;
    let player = objects + find(&d[objects..], PLAYER).ok_or("the player's part is missing")?;
    // The player's own numbers come first in their part, which is a few kilobytes long.
    let part = (player + 4096).min(d.len());
    let mut b = Builder::new(d);
    for (label, name) in [("Crypto", "CryptoCurrency"), ("Reputation level", "ReputationLevel"), ("Reputation points", "ReputationPoints")] {
        let at = number(d, name, player, part).ok_or("the player's part is missing")?;
        b.ranged(&["Player", label], at, Kind::I32, 0, i32::MAX.into());
        // The load screen shows a copy.
        if let Some(copy) = number(d, name, 0, objects) {
            b.mirror(&["Player", label], copy);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::Value;

    fn int(name: &str, v: i32) -> Vec<u8> {
        [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0\x0c\0\0\0IntProperty\0\0\0\0\0\x04\0\0\0\0", &v.to_le_bytes()].concat()
    }

    pub fn sample() -> Vec<u8> {
        let inner = [&[0; 500][..], PLAYER, &int("CryptoCurrency", 11_565), &int("ReputationLevel", 12), &int("ReputationPoints", 4), &[7; 300], &int("CryptoCurrency", 100)].concat();
        let inner = pack(&inner).unwrap();
        let n = inner.len() as u32;
        let outer = [CLASS, &[0], &int("ReputationLevel", 12), &int("CryptoCurrency", 11_565), GROUPS, &(n + 4).to_le_bytes(), &[0], &n.to_le_bytes(), &inner, b"\x05\0\0\0None\0\0\0\0\0"].concat();
        pack(&outer).unwrap()
    }

    #[test]
    fn edits_both_copies() {
        let d = sample();
        let (layer, body) = open(&d).unwrap();
        assert_eq!(close(&layer, &body).unwrap(), d);
        let mut doc = parse(&body).unwrap();
        assert_eq!(doc.view["Player"], serde_json::json!({"Crypto": 11_565, "Reputation level": 12, "Reputation points": 4}));
        doc.set("/Player/Crypto", Value::from(50_000)).unwrap();
        let out = close(&layer, &doc.to_bytes().unwrap()).unwrap();
        let (_, now) = open(&out).unwrap();
        let count = |d: &[u8], v: i32| {
            let t = int("CryptoCurrency", v);
            d.windows(t.len()).filter(|w| *w == t).count()
        };
        assert_eq!((count(&body, 11_565), count(&now, 11_565), count(&now, 50_000), count(&now, 100)), (2, 0, 2, 1));
        assert_eq!(body.len(), now.len());
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = sample();
        for end in 0..d.len() {
            assert!(open(&d[..end]).is_none());
        }
        let (_, body) = open(&d).unwrap();
        for end in 0..body.len() {
            let _ = parse(&body[..end]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
