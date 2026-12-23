//! Coral Island saves: an Unreal save whose one large value is a list of bytes holding packed
//! Unreal pieces. Unpacked, they are a size and a whole Unreal save, which is what the editor shows.

use super::spans::u32_at;
use super::ue_tags::{tag, Tag};
use super::uepack::{sat_open, sat_pack, SatInfo};
use std::sync::Arc;

const NAME: &[u8] = b"\x13\0\0\0compressedSaveData\0";
const KIND: &str = "ArrayProperty\0";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    /// A checksum of the unpacked save, to tell an unchanged one.
    was: u32,
    len: usize,
    /// Where the property starts.
    at: usize,
}

fn crc(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

fn buffer(d: &[u8], at: usize) -> Option<Tag<'_>> {
    tag(d, at).filter(|t| t.kind == "ArrayProperty" && u32_at(d, t.at).is_some_and(|n| n as usize + 4 == t.end - t.at))
}

/// The pieces, unpacked, with their size in front.
fn unpack(d: &[u8], t: &Tag<'_>) -> Option<(SatInfo, Vec<u8>)> {
    let (info, body) = sat_open(d.get(t.at + 4..t.end)?)?;
    (info.header.is_empty() && u32_at(&body, 0)? as usize == body.len() - 4 && body[4..].starts_with(b"GVAS")).then_some((info, body))
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let at = d.windows(NAME.len()).take(1 << 16).position(|w| w == NAME)?;
    let (_, mut body) = unpack(d, &buffer(d, at)?)?;
    body.drain(..4);
    Some((Packed { file: Arc::new(d.to_vec()), was: crc(&body), len: body.len(), at }, body))
}

pub fn close(p: &Packed, save: &[u8]) -> Result<Vec<u8>, String> {
    if save.len() == p.len && crc(save) == p.was {
        return Ok((*p.file).clone());
    }
    let d = &p.file[..];
    let gone = "the save changed while it was open";
    let t = buffer(d, p.at).ok_or(gone)?;
    let (info, _) = unpack(d, &t).ok_or(gone)?;
    let packed = sat_pack(&info, &[&(save.len() as u32).to_le_bytes(), save].concat())?;
    // The size of the property comes after its name and type, before what the list holds.
    let size_at = p.at + NAME.len() + 4 + KIND.len();
    let count = packed.len() as u32;
    Ok([&d[..size_at], &(count + 4).to_le_bytes(), &d[size_at + 4..t.at], &count.to_le_bytes(), &packed, &d[t.end..]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn save(inner: &[u8]) -> Vec<u8> {
        let body = [&(inner.len() as u32).to_le_bytes(), inner].concat();
        let packed = sat_pack(&SatInfo { header: vec![], r2: false, version: 0, max: 1 << 17 }, &body).unwrap();
        let n = packed.len() as u32;
        let head = [b"GVAS".to_vec(), vec![1; 30], NAME.to_vec(), s("ArrayProperty"), (n + 4).to_le_bytes().to_vec(), vec![0; 4], s("ByteProperty"), vec![0]].concat();
        [head, n.to_le_bytes().to_vec(), packed, s("None"), vec![0; 4]].concat()
    }

    #[test]
    fn opens_and_packs_again() {
        let inner = [&b"GVAS"[..], &[7; 300_000]].concat();
        let d = save(&inner);
        let (p, got) = open(&d).unwrap();
        assert_eq!(got, inner);
        assert_eq!(close(&p, &got).unwrap(), d);
        let mut more = inner;
        more.extend([9; 50]);
        let new = close(&p, &more).unwrap();
        assert_eq!(open(&new).unwrap().1, more);
        assert!(new.ends_with(b"\x05\0\0\0None\0\0\0\0\0"));
        assert_eq!(crate::formats::decode(&d).layers.len(), 1);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save(b"GVAS and some more");
        for end in 0..d.len() - 13 {
            assert!(open(&d[..end]).is_none());
        }
    }
}
