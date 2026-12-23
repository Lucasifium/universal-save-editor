//! Wreckfest profile files (`career.cres`, `cars5.ccrs`, ...): a 12-byte header (the number 7,
//! a reversed four-letter tag, a version) followed by blocks of (compressed size, CRC-32C of the
//! decompressed data, an LZ4 block). Each block holds up to 64 KB and may refer back into the
//! earlier blocks. Two files are opened on a screen: the career (tag `serc`) with the driver name,
//! credits, experience and tournament fame, and the garage (tag `srcc`) with the paint of each car.
//!
//! The container, the career and the paint of the cars follow RSWreckGarage (RootSwitch, Unlicense).
//!
//! Older files start with the number 4 instead of 7: their blocks have no checksum. They are read
//! and written back in that form.
//!
//! The opened data is the header followed by the decompressed stream.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Wreckfest career";
pub const KIND_GARAGE: &str = "Wreckfest garage";
const BLOCK: usize = 65536;
const CAREER_TAG: &[u8; 4] = b"serc";
const GARAGE_TAG: &[u8; 4] = b"srcc";
/// The start of a car, and of its paint further on.
const CAR: &[u8] = b"nart\x02\0\0\0\x01\0\0\0";
const PAINT: &[u8] = b"sccv\x01\0\0\0\x01\0\0\0";
/// The empty tournament-events chunk that ends the 'leot' block, right before the fame counter.
const NEOT_EMPTY: &[u8] = b"neot\x06\x00\x00\x00\x00\x00\x00\x00";

pub fn crc32c(d: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in d {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0x82F6_3B78 } else { crc >> 1 };
        }
    }
    !crc
}

/// Appends the content of one LZ4 block to `out`; matches may reach back into earlier blocks.
fn lz4_into(out: &mut Vec<u8>, src: &[u8]) -> Option<()> {
    let (mut i, n) = (0usize, src.len());
    while i < n {
        let token = *src.get(i)?;
        i += 1;
        let mut lit = (token >> 4) as usize;
        if lit == 15 {
            loop {
                let b = *src.get(i)? as usize;
                i += 1;
                lit += b;
                if b != 255 {
                    break;
                }
            }
        }
        out.extend_from_slice(src.get(i..i + lit)?);
        i += lit;
        if i >= n {
            break;
        }
        let off = *src.get(i)? as usize | (*src.get(i + 1)? as usize) << 8;
        i += 2;
        let mut ml = (token & 15) as usize;
        if ml == 15 {
            loop {
                let b = *src.get(i)? as usize;
                i += 1;
                ml += b;
                if b != 255 {
                    break;
                }
            }
        }
        ml += 4;
        if off == 0 || off > out.len() || out.len() + ml > 1 << 28 {
            return None;
        }
        let s = out.len() - off;
        for k in 0..ml {
            out.push(out[s + k]);
        }
    }
    Some(())
}

fn u32at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// The header and the decompressed stream of a career file, checked block by block.
pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 12 || !matches!(u32at(data, 0)?, 4 | 7) || ![CAREER_TAG, GARAGE_TAG].iter().any(|t| data[4..8] == t[..]) {
        return None;
    }
    let mut out = data[..12].to_vec();
    let checked = u32at(data, 0)? == 7;
    let mut stream = Vec::new();
    let mut p = 12;
    while p < data.len() {
        let csize = u32at(data, p)? as usize;
        let crc = if checked { Some(u32at(data, p + 4)?) } else { None };
        p += if checked { 8 } else { 4 };
        let before = stream.len();
        lz4_into(&mut stream, data.get(p..p + csize)?)?;
        p += csize;
        if stream.len() - before > BLOCK || crc.is_some_and(|c| c != crc32c(&stream[before..])) {
            return None;
        }
    }
    out.extend_from_slice(&stream);
    Some(out)
}

/// Blocks of independent LZ4 data (valid for a linked reader as well).
pub fn pack(plain: &[u8]) -> Result<Vec<u8>, String> {
    let (head, stream) = plain.split_at(12.min(plain.len()));
    let mut out = head.to_vec();
    let checked = u32at(head, 0) != Some(4);
    for chunk in stream.chunks(BLOCK) {
        let comp = lz4_flex::block::compress(chunk);
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        if checked {
            out.extend_from_slice(&crc32c(chunk).to_le_bytes());
        }
        out.extend_from_slice(&comp);
    }
    Ok(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 20 && matches!(u32at(d, 0), Some(4 | 7)) && (d.get(4..8) == Some(CAREER_TAG) || d.get(4..8) == Some(GARAGE_TAG))
}

fn fame_at(d: &[u8]) -> Option<usize> {
    let mut end = d.len();
    while let Some(pos) = d[..end].windows(NEOT_EMPTY.len()).rposition(|w| w == NEOT_EMPTY) {
        let off = pos + NEOT_EMPTY.len();
        if d.get(off + 5..off + 9) == Some(b"nrpu") && crate::fmt::find_bytes(&d[..pos], b"leot").is_some() {
            return Some(off);
        }
        end = pos + NEOT_EMPTY.len() - 1;
    }
    None
}

/// Every car's paint: whether it has one, and four colors in hue, saturation and brightness.
fn garage(d: &[u8]) -> Result<TreeDoc, String> {
    let find = |what: &[u8], from: usize, to: usize| d.get(from..to)?.windows(what.len()).position(|w| w == what).map(|i| from + i);
    let text = |at: usize| {
        let n = u32at(d, at)? as usize;
        Some((String::from_utf8_lossy(d.get(at + 4..(at + 4).checked_add(n)?)?).to_string(), at + 4 + n))
    };
    let mut b = Builder::new(d);
    let mut names = std::collections::HashSet::new();
    let mut next = find(CAR, 12, d.len());
    while let Some(at) = next {
        let from = at + CAR.len();
        next = find(CAR, from, d.len());
        let Some((name, _)) = text(from).and_then(|(_, p)| text(p)) else { continue };
        let Some(paint) = find(PAINT, from, next.unwrap_or(d.len())).map(|p| p + PAINT.len()) else { continue };
        // Two cars of one model are told apart by a number.
        let mut key = name.clone();
        let mut n = 2;
        while !names.insert(key.clone()) {
            key = format!("{name} ({n})");
            n += 1;
        }
        b.tick(&["Cars", &key, "Painted"], paint, Kind::U32, 0);
        for slot in 0..4 {
            let at = paint + 4 + slot * 12;
            let color = format!("Color {}", slot + 1);
            for (i, (part, most)) in [("Hue", 360), ("Saturation", 1), ("Brightness", 1)].into_iter().enumerate() {
                b.ranged(&["Cars", &key, &color, part], at + i * 4, Kind::F32, 0, most);
            }
        }
    }
    if names.is_empty() {
        return Err("no cars in this Wreckfest garage".into());
    }
    Ok(b.finish(KIND_GARAGE, Checksum::None).with_note(crate::i18n::tr("Close the game first. The file is written again in its block format with fresh checksums.")))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Wreckfest career".into());
    }
    if d.get(4..8) == Some(GARAGE_TAG) {
        return garage(d);
    }
    let bad = || "unexpected Wreckfest career layout".to_string();
    let n = u32at(d, 12).ok_or_else(bad)? as usize;
    let name = String::from_utf8_lossy(d.get(16..16 + n).ok_or_else(bad)?).to_string();
    let p = 16 + n;
    let mut b = Builder::new(d);
    b.info(&["Driver", "Name"], name);
    b.ranged(&["Driver", "Credits"], p, Kind::U32, 0, 2_000_000_000).ok_or_else(bad)?;
    b.ranged(&["Driver", "Experience"], p + 4, Kind::U32, 0, 2_000_000_000).ok_or_else(bad)?;
    if let Some(at) = fame_at(d) {
        b.ranged(&["Driver", "Fame"], at, Kind::U32, 0, 2_000_000_000);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tr("Close the game first. The file is written again in its block format with fresh checksums.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn career() -> Vec<u8> {
        let mut s = vec![];
        s.extend_from_slice(&6u32.to_le_bytes());
        s.extend_from_slice(b"Driver");
        s.extend_from_slice(&10_000u32.to_le_bytes());
        s.extend_from_slice(&77u32.to_le_bytes());
        s.extend_from_slice(b"leot");
        s.extend_from_slice(NEOT_EMPTY);
        s.extend_from_slice(&5u32.to_le_bytes());
        s.push(0xff);
        s.extend_from_slice(b"nrpu");
        let mut plain = vec![7, 0, 0, 0];
        plain.extend_from_slice(b"serc");
        plain.extend_from_slice(&40u32.to_le_bytes());
        plain.extend_from_slice(&s);
        pack(&plain).unwrap()
    }

    #[test]
    fn credits_and_fame_edit_and_pack_again() {
        let file = career();
        let plain = open(&file).unwrap();
        assert!(looks(&plain));
        let mut t = parse(&plain).unwrap();
        assert_eq!(t.view.pointer("/Driver/Credits"), Some(&serde_json::Value::from(10_000)));
        assert_eq!(t.view.pointer("/Driver/Fame"), Some(&serde_json::Value::from(5)));
        t.set("/Driver/Credits", serde_json::Value::from(99_999_999)).unwrap();
        let out = pack(&t.to_bytes().unwrap()).unwrap();
        let again = open(&out).unwrap();
        assert_eq!(u32at(&again, 16 + 6), Some(99_999_999));
    }

    #[test]
    fn an_older_file_with_one_block_reads_and_writes_back_the_same_way() {
        let file = career();
        let mut plain = open(&file).unwrap();
        plain[0] = 4;
        let old = pack(&plain).unwrap();
        assert_eq!(u32at(&old, 12).unwrap() as usize, old.len() - 16, "one block, no checksum");
        assert_eq!(open(&old).unwrap(), plain);
        let mut t = parse(&plain).unwrap();
        t.set("/Driver/Credits", serde_json::Value::from(1_234_567)).unwrap();
        let again = open(&pack(&t.to_bytes().unwrap()).unwrap()).unwrap();
        assert_eq!(u32at(&again, 16 + 6), Some(1_234_567));
        let mut cut = old.clone();
        cut.pop();
        assert!(open(&cut).is_none());
        let mut big = plain.clone();
        big.extend(vec![0; BLOCK]);
        assert_eq!(open(&pack(&big).unwrap()).unwrap(), big, "two blocks");
    }

    #[test]
    fn cars_are_painted() {
        let mut s = vec![];
        for (model, set) in [("Rocket", 0u32), ("Rocket", 1)] {
            s.extend_from_slice(CAR);
            for t in ["VEHICLE_NAME_1", model, "18_american:default"] {
                s.extend_from_slice(&(t.len() as u32).to_le_bytes());
                s.extend_from_slice(t.as_bytes());
            }
            s.extend_from_slice(b"parts and more");
            s.extend_from_slice(PAINT);
            s.extend_from_slice(&set.to_le_bytes());
            for k in 0..12 {
                s.extend_from_slice(&if set == 1 && k < 3 { [240f32, 1.0, 0.5][k] } else { 0.0 }.to_le_bytes());
            }
        }
        for version in [4u8, 7] {
            let mut plain = vec![version, 0, 0, 0];
            plain.extend_from_slice(GARAGE_TAG);
            plain.extend_from_slice(&3u32.to_le_bytes());
            plain.extend_from_slice(&s);
            assert_eq!(open(&pack(&plain).unwrap()).unwrap(), plain);
            let mut t = parse(&plain).unwrap();
            assert_eq!(t.view.pointer("/Cars/Rocket (2)/Color 1/Hue"), Some(&serde_json::json!(240.0)));
            t.set("/Cars/Rocket/Painted", true.into()).unwrap();
            t.set("/Cars/Rocket/Color 1/Hue", 120.0.into()).unwrap();
            let out = t.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert_eq!(again.view.pointer("/Cars/Rocket/Painted"), Some(&true.into()));
            assert_eq!(again.view.pointer("/Cars/Rocket (2)"), t.view.pointer("/Cars/Rocket (2)"));
            assert_eq!(out.iter().zip(&plain).filter(|(a, b)| a != b).count(), 3, "the tick and two bytes of the hue");
            assert!(t.set("/Cars/Rocket/Color 1/Saturation", 2.0.into()).is_err());
        }
    }

    #[test]
    fn a_wrong_checksum_is_refused() {
        let mut file = career();
        file[16] ^= 1;
        assert!(open(&file).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("career", &career(), 30);
    }
}
