//! Overlord and Overlord II saves (`slotN.osg.tzf`, `slotN.osg`). The first game packs the file:
//! its unpacked size, then one zlib stream, then 0xDEADBEEF, 0xFEEDDEAF, the CRC-32 of everything
//! before them without its final complement, and a zero. Inside is a big-endian 1, `OSG` and a tree of
//! numbered values. Each group starts with a list of its values: a byte with the count of short
//! entries (a one-byte number and offset), with the top bit set when a 32-bit count of long
//! entries follows. Offsets count from the end of the list. The gold is value 0x1D of group
//! 0x14, and the most minions the player may lead is value 0x1C. The layout was worked out
//! from public saves.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Overlord save";
pub const KIND2: &str = "Overlord II save";
const HEAD: &[u8] = &[0, 0, 0, 1, b'O', b'S', b'G', 0, 0, 0x46, 0, 0x37];
/// What follows the packed part starts with these two numbers.
const MARK: &[u8] = &[0xEF, 0xBE, 0xAD, 0xDE, 0xAF, 0xDE, 0xED, 0xFE];
const MAX_INNER: usize = 64 << 20;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, 0)? as usize;
    if d.get(4) != Some(&0x78) || size > MAX_INNER {
        return None;
    }
    let mut out = vec![];
    ZlibDecoder::new(&d[4..]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size && out.starts_with(HEAD)).then_some(out)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new((inner.len() as u32).to_le_bytes().to_vec(), Compression::default());
    // Writing into a list in memory does not fail.
    let _ = z.write_all(inner);
    let mut out = z.finish().unwrap_or_default();
    let mut tail = tail(outer).to_vec();
    if tail.starts_with(MARK) && tail.len() >= 12 {
        tail[8..12].copy_from_slice(&crate::fmt::crc32_raw(!0, &out).to_le_bytes());
    }
    out.extend(tail);
    out
}

/// What follows the packed part.
fn tail(outer: &[u8]) -> &[u8] {
    let Some(packed) = outer.get(4..) else { return &[] };
    let mut z = ZlibDecoder::new(packed);
    match std::io::copy(&mut z, &mut std::io::sink()) {
        Ok(_) => packed.get(z.total_in() as usize..).unwrap_or(&[]),
        Err(_) => &[],
    }
}

/// The value `id` of the group in `at`.
fn value(d: &[u8], at: Range<usize>, id: u32) -> Option<Range<usize>> {
    let count = *d.get(at.start)?;
    let mut p = at.start + 1;
    let long = if count & 0x80 != 0 {
        p += 4;
        u32_at(d, p - 4)? as usize
    } else {
        0
    };
    let short = usize::from(count & 0x7F);
    let from = p.checked_add(short * 2)?.checked_add(long.checked_mul(8)?)?;
    if from > at.end {
        return None;
    }
    let mut entries: Vec<(u32, usize)> = d[p..p + short * 2].chunks_exact(2).map(|e| (e[0].into(), e[1].into())).collect();
    for i in 0..long {
        let e = p + short * 2 + i * 8;
        entries.push((u32_at(d, e)?, u32_at(d, e + 4)? as usize));
    }
    let i = entries.iter().position(|e| e.0 == id)?;
    let start = from.checked_add(entries[i].1)?;
    let end = entries.get(i + 1).map_or(Some(at.end), |e| from.checked_add(e.1))?;
    (start <= end && end <= at.end).then_some(start..end)
}

fn number(d: &[u8], id: u32) -> Option<usize> {
    let group = value(d, HEAD.len()..d.len(), 0x14)?;
    value(d, group, id).filter(|r| r.len() == 4).map(|r| r.start)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) || unpack(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack(d);
    let first = inner.is_some();
    let data = inner.as_deref().unwrap_or(d);
    let gold = number(data, 0x1D).ok_or("no gold in this save yet")?;
    let mut b = Builder::new(data);
    if first {
        b.inside(d, pack);
    }
    b.ranged(&["Gold"], gold, Kind::I32, 0, 9_999_999);
    if first {
        if let Some(at) = number(data, 0x1C) {
            b.ranged(&["Most minions"], at, Kind::I32, 1, 99_999);
        }
    }
    Ok(b.finish(if first { KIND } else { KIND2 }, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let mut group = vec![0x81, 2, 0, 0, 0, 0x14, 0];
        for (id, at) in [(0x1Cu32, 3u32), (0x1D, 7)] {
            group.extend([id.to_le_bytes(), at.to_le_bytes()].concat());
        }
        group.extend([9, 9, 9, 35, 0, 0, 0]);
        group.extend(4500i32.to_le_bytes());
        [HEAD, &[2, 0x14, 0, 0x19, group.len() as u8], &group, &[1, 2, 3, 4]].concat()
    }

    #[test]
    fn edits_both_games() {
        let second = made();
        let first = pack(&[], &second);
        for (d, kind) in [(&first, KIND), (&second, KIND2)] {
            assert!(looks(d));
            let mut doc = parse(d).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(&doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Gold"], 4500);
            doc.set("/Gold", 1_000_000.into()).unwrap();
            assert!(doc.set("/Gold", serde_json::json!(-1)).is_err());
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Gold"], 1_000_000);
        }
        assert_eq!(parse(&first).unwrap().view["Most minions"], 35);
    }

    #[test]
    fn the_checksum_at_the_end_follows() {
        let mut first = pack(&[], &made());
        let sum = crate::fmt::crc32_raw(!0, &first).to_le_bytes();
        first.extend([MARK, &sum, &[0; 4]].concat());
        let mut doc = parse(&first).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), first);
        doc.set("/Gold", 77.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let (body, end) = out.split_at(out.len() - 16);
        assert_eq!(end, [MARK, &crate::fmt::crc32_raw(!0, body).to_le_bytes(), &[0; 4]].concat());
        assert_eq!(parse(&out).unwrap().view["Gold"], 77);
    }

    #[test]
    fn damage_is_refused() {
        let d = made();
        for i in 0..d.len() {
            let _ = parse(&d[..i]);
            for b in [0, 0x7F, 0xFF] {
                let mut bad = d.clone();
                bad[i] = b;
                let _ = parse(&bad);
            }
        }
        let first = pack(&[], &d);
        assert!(!looks(&first[..first.len() - 8]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
