//! WUCHANG: Fallen Feathers saves: the time of saving in ten bytes, a row of packed Unreal
//! pieces (each with the newer head of a 64-bit mark, and a zlib stream) and the same ten bytes
//! again. Unpacked they are their own size and an Unreal text in the wide form, which is JSON.

use super::spans::u32_at;
use std::io::{Read, Write};
use std::sync::Arc;

const STAMP: usize = 10;
/// The Unreal package mark, the mark of the newer head, the most a piece unpacks to, and zlib.
const MARK: &[u8] = b"\xC1\x83\x2A\x9E\x22\x22\x22\x22\0\0\x02\0\0\0\0\0\x03";
const PIECE: usize = 1 << 17;
/// The mark, and the two sizes twice: of all of the piece, and of its only part.
const HEAD: usize = MARK.len() + 32;
/// Finished games unpack to about 200 KB.
const MOST: usize = 1 << 26;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    text: Arc<Vec<u8>>,
}

fn size(d: &[u8], at: usize) -> Option<usize> {
    Some(u32_at(d, at)? as usize).filter(|_| u32_at(d, at + 4) == Some(0))
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let end = d.len().checked_sub(STAMP)?;
    let (mut at, mut raw) = (STAMP, vec![]);
    while at < end {
        d.get(at..)?.strip_prefix(MARK)?;
        let (packed, unpacked) = (size(d, at + MARK.len())?, size(d, at + MARK.len() + 8)?);
        let from = at + HEAD;
        at = from.checked_add(packed)?;
        let before = raw.len();
        flate2::read::ZlibDecoder::new(d.get(from..at)?).take(PIECE as u64 + 1).read_to_end(&mut raw).ok()?;
        if raw.len() - before != unpacked || unpacked == 0 || raw.len() > MOST {
            return None;
        }
    }
    let whole = raw.len();
    let letters = (u32_at(&raw, 4)? as i32).checked_neg().filter(|n| *n > 1)? as usize;
    if d.get(at..)? != &d[..STAMP] || u32_at(&raw, 0)? as usize != whole - 4 || raw.len() - 8 != letters.checked_mul(2)? {
        return None;
    }
    let units: Vec<u16> = raw[8..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let text = String::from_utf16(&units).ok()?.strip_suffix('\0')?.to_string().into_bytes();
    text.starts_with(b"{").then(|| (Packed { file: Arc::new(d.to_vec()), text: Arc::new(text.clone()) }, text))
}

fn pack(stamp: &[u8], text: &str) -> std::io::Result<Vec<u8>> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let mut raw = [((units.len() * 2 + 4) as u32).to_le_bytes(), (-(units.len() as i32)).to_le_bytes()].concat();
    raw.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    let mut out = stamp.to_vec();
    for piece in raw.chunks(PIECE) {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        z.write_all(piece)?;
        let z = z.finish()?;
        let sizes = [(z.len() as u64).to_le_bytes(), (piece.len() as u64).to_le_bytes()].concat();
        out.extend([MARK, &sizes, &sizes, &z].concat());
    }
    out.extend_from_slice(stamp);
    Ok(out)
}

pub fn close(p: &Packed, text: &[u8]) -> Result<Vec<u8>, String> {
    if text == p.text.as_slice() {
        return Ok((*p.file).clone());
    }
    pack(&p.file[..STAMP], std::str::from_utf8(text).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: &[u8] = &[20, 25, 9, 2, 19, 50, 7, 35, 191, 171];

    #[test]
    fn opens_and_packs_again() {
        // Long enough for a second piece.
        let json = format!("{{\"playerstatu\":{{\"player_number_prop\":{{\"playerintprop.coin_soul\":573}}}},\"mark\":{{\"boss\":\"玄阳子{}\"}}}}", "a".repeat(PIECE));
        let d = pack(TIME, &json).unwrap();
        let (p, text) = open(&d).unwrap();
        assert_eq!(text, json.as_bytes());
        assert_eq!(close(&p, &text).unwrap(), d);
        let more = json.replace("573", "1000000");
        assert_eq!(open(&close(&p, more.as_bytes()).unwrap()).unwrap().1, more.as_bytes());
        assert_eq!(crate::formats::decode(&d).layers.len(), 1);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = pack(TIME, r#"{"a":1}"#).unwrap();
        for end in 0..d.len() {
            assert!(open(&d[..end]).is_none());
        }
        let mut huge = d.clone();
        huge[STAMP + MARK.len()..][..4].fill(255);
        assert!(open(&huge).is_none());
    }
}
