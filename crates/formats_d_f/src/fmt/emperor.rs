//! Emperor: Rise of the Middle Kingdom `.sav` files.
//!
//! Four bytes, then the save in pieces of 32,768 bytes, each packed with zlib behind a marker and
//! its two sizes. How long the unpacked save is depends on the map and the buildings, but the
//! city's records at the end always take the same room, so they are found from the end.

use super::fields::{Builder, Checksum, Kind};
use super::pharaoh::{i32_at, u32_at};
use crate::tree::TreeDoc;
use std::io::{Read, Write};
use std::ops::Range;

pub const KIND: &str = "Emperor save";
const MAGIC: [u8; 4] = [0xAA, 0xBA, 0xDC, 0xFE];
const MARKER: [u8; 4] = [0xFF, 0xEF, 0xCD, 0xAB];
const PIECE: usize = 32_768;
/// Saves of late cities unpack to about 5 MB.
const MOST: usize = 32 << 20;

/// Where the city's values are, counted from the end of the unpacked save.
const TREASURY: usize = 2_436_379;
/// The balance the finance overseer has for this year.
const BALANCE: usize = 2_425_819;
const HEALTH: usize = 2_436_367;
const POPULATION: usize = 2_436_355;

pub fn looks(d: &[u8]) -> bool {
    d.len() > 16 && d[..4] == MAGIC && d[4..8] == MARKER
}

/// Where each packed piece is in the file, and the unpacked save.
fn unpack(d: &[u8]) -> Option<(Vec<Range<usize>>, Vec<u8>)> {
    let (mut at, mut pieces, mut out) = (4, vec![], vec![]);
    while at < d.len() {
        let (packed, size) = (u32_at(d, at + 4)? as usize, u32_at(d, at + 8)? as usize);
        let end = (at + 12).checked_add(packed)?;
        // Every piece is full but the last.
        if d[at..at + 4] != MARKER || !(1..=PIECE).contains(&size) || out.len() % PIECE != 0 || out.len() > MOST {
            return None;
        }
        let was = out.len();
        flate2::read::ZlibDecoder::new(d.get(at + 12..end)?).take(PIECE as u64 + 1).read_to_end(&mut out).ok()?;
        if out.len() - was != size {
            return None;
        }
        pieces.push(at..end);
        at = end;
    }
    Some((pieces, out))
}

/// The file with the pieces that changed packed again.
fn put_back(d: &[u8], new: &[u8]) -> Vec<u8> {
    let Some((pieces, old)) = unpack(d) else { return vec![] };
    let mut out = MAGIC.to_vec();
    for (piece, (new, old)) in pieces.into_iter().zip(new.chunks(PIECE).zip(old.chunks(PIECE))) {
        if new == old {
            out.extend(&d[piece]);
            continue;
        }
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        let Ok(packed) = z.write_all(new).and_then(|()| z.finish()) else { return vec![] };
        out.extend(MARKER);
        out.extend((packed.len() as u32).to_le_bytes());
        out.extend((new.len() as u32).to_le_bytes());
        out.extend(packed);
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, save) = unpack(d).ok_or(problem!(Damaged, "This Emperor save is damaged"))?;
    let place = |from_end: usize| save.len().checked_sub(from_end).ok_or(problem!(CutOff, "This Emperor save is too short"));
    let (treasury, balance) = (place(TREASURY)?, place(BALANCE)?);
    let (health, people) = (i32_at(&save, place(HEALTH)?), i32_at(&save, place(POPULATION)?));
    if i32_at(&save, treasury) != i32_at(&save, balance) || !(0..=100).contains(&health) || !(0..1_000_000).contains(&people) {
        return Err(problem!(Layout, "This Emperor save is laid out in a way this program doesn't know").into());
    }
    let mut b = Builder::new(&save);
    b.inside(d, put_back);
    b.field(&["City", "Treasury"], treasury, Kind::I32);
    b.mirror(&["City", "Treasury"], balance);
    b.info(&["City", "Population"], people);
    b.info(&["City", "City health"], health);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample() -> Vec<u8> {
        let mut save = vec![7u8; TREASURY + 9000];
        for (from_end, v) in [(TREASURY, 4600), (BALANCE, 4600), (HEALTH, 88), (POPULATION, 2643)] {
            let at = save.len() - from_end;
            save[at..at + 4].copy_from_slice(&i32::to_le_bytes(v));
        }
        let mut out = MAGIC.to_vec();
        for piece in save.chunks(PIECE) {
            let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
            z.write_all(piece).unwrap();
            let packed = z.finish().unwrap();
            out.extend(MARKER);
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend((piece.len() as u32).to_le_bytes());
            out.extend(packed);
        }
        out
    }

    #[test]
    fn the_treasury_reads_and_writes_back() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/City/Population"), Some(&Value::from(2643)));
        t.set("/City/Treasury", Value::from(250_000)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view.pointer("/City/Treasury"), Some(&Value::from(250_000)));
        let (old, new) = (unpack(&d).unwrap().1, unpack(&out).unwrap().1);
        assert_eq!(old.len(), new.len());
        assert_eq!(old.iter().zip(&new).filter(|(a, b)| a != b).count(), 6, "only the treasury and the balance change");
        assert!(parse(&d[..d.len() - 3]).is_err() && parse(&d[..40]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 6);
    }
}
