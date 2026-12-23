//! A row of packed Unreal pieces, each with the newer head of a 64-bit mark, and a zlib stream.

use super::spans::u32_at;
use std::io::{Read, Write};

/// The Unreal package mark, the mark of the newer head, the most a piece unpacks to, and zlib.
const MARK: &[u8] = b"\xC1\x83\x2A\x9E\x22\x22\x22\x22\0\0\x02\0\0\0\0\0\x03";
pub const PIECE: usize = 1 << 17;
/// The mark, and the two sizes twice: of all of the piece, and of its only part.
pub const HEAD: usize = MARK.len() + 32;

fn size(d: &[u8], at: usize) -> Option<usize> {
    Some(u32_at(d, at)? as usize).filter(|_| u32_at(d, at + 4) == Some(0))
}

/// Unpacks pieces that fill all of `d`; None when they hold more than `most` bytes.
pub fn unpack(d: &[u8], most: usize) -> Option<Vec<u8>> {
    let (mut at, mut raw) = (0, vec![]);
    while at < d.len() {
        d[at..].strip_prefix(MARK)?;
        let (packed, unpacked) = (size(d, at + MARK.len())?, size(d, at + MARK.len() + 8)?);
        let from = at + HEAD;
        at = from.checked_add(packed)?;
        let before = raw.len();
        flate2::read::ZlibDecoder::new(d.get(from..at)?).take(PIECE as u64 + 1).read_to_end(&mut raw).ok()?;
        if raw.len() - before != unpacked || unpacked == 0 || raw.len() > most {
            return None;
        }
    }
    Some(raw)
}

pub fn pack(raw: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = vec![];
    for piece in raw.chunks(PIECE) {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        z.write_all(piece)?;
        let z = z.finish()?;
        let sizes = [(z.len() as u64).to_le_bytes(), (piece.len() as u64).to_le_bytes()].concat();
        out.extend([MARK, &sizes, &sizes, &z].concat());
    }
    Ok(out)
}
