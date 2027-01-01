//! Need for Speed: Carbon profiles on PC: a file of 286,764 bytes that starts with `20CM`. The
//! money and the career are lines of text, in three packed (JDLZ) pieces at the end of the file.
//!
//! The header holds three CRC-32s, a signature of everything from 0x3C on and the MD5 of the
//! block that starts with `Game`. Their places, the constants of the signature and the line that
//! holds the money are as published by nfsc-save-editor (Starladdey, MIT).

use super::bytes::{le32, put32, size_at};
use super::nfsmw::crc;
use crate::tree::{Backend, TreeDoc};
use md5::{Digest, Md5};
use num_bigint::BigUint;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Need for Speed: Carbon save";
const SIZE: usize = 0x4602C;
const SIGNATURE: usize = 0x2C;
const SIGNED: usize = 0x3C;
const GAME: usize = 0x7C;
const GAME_SIZE: usize = 0xFFF0;
/// The packed pieces, and how long the text is when they are put together.
const PIECES: usize = 0x34B74;
const TEXT: usize = SIZE - PIECES;
const PIECE: usize = 0x8000;
const MARK: [u8; 4] = [0x22, 0x11, 0x44, 0x55];
const PIECE_HEAD: usize = 24;
/// The career line, and the place of the money in it.
const LINE: &[u8] = b"\n2287685084:\t";
const MONEY: usize = 6;
/// The game's own limit isn't known.
const MOST: i64 = i32::MAX as i64;

const MODULUS: &[u8] = b"ef620ebb3403d099478fe08aaa365e57fc98e72983fe82cf691328bc47c81de807f34ea0a0a20e969b8ddf94c6dec0b987284be4d4406b7e4a50abe5860b960d";
const EXPONENT: &[u8] = b"2829285589e575f2b149d71f0c6d70a88c4d4ec2ed4d1ebf135ece7fbfff37dce999a2ae905ce2a0aa219daa065152b845208a6e676f4f8bd129d25360bdd0e1";

fn number(hex: &[u8]) -> BigUint {
    BigUint::parse_bytes(hex, 16).unwrap_or_default()
}

fn signature(d: &[u8]) -> [u8; 16] {
    static KEY: OnceLock<(BigUint, BigUint)> = OnceLock::new();
    let (exponent, modulus) = KEY.get_or_init(|| (number(EXPONENT), number(MODULUS)));
    let mut sums = vec![];
    let mut last = Md5::digest(&d[SIGNED..]);
    for _ in 0..4 {
        sums.extend_from_slice(&last);
        last = Md5::digest(last);
    }
    let mut out = BigUint::from_bytes_le(&sums).modpow(exponent, modulus).to_bytes_le();
    out.resize(16, 0);
    let mut first = [0; 16];
    first.copy_from_slice(&out[..16]);
    first
}

fn game_sum(d: &[u8]) -> [u8; 16] {
    Md5::digest(&d[GAME..GAME + GAME_SIZE]).into()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"20CM") && le32(d, 4) as usize == SIZE && d[GAME..].starts_with(b"Game") && d[PIECES..].starts_with(&MARK)
}

/// JDLZ, an LZ77 packer by EA: two streams of flags, taken a byte at a time, say whether a byte or
/// a copy follows and which of the two kinds of copy it is.
fn unpack(z: &[u8]) -> Option<Vec<u8>> {
    if !z.starts_with(b"JDLZ\x02") {
        return None;
    }
    let size = size_at(z, 8).filter(|n| *n <= PIECE)?;
    let mut out = Vec::with_capacity(size);
    let (mut at, mut copies, mut kinds) = (16, 1u16, 1u16);
    while out.len() < size {
        if copies == 1 {
            copies = u16::from(*z.get(at)?) | 0x100;
            at += 1;
        }
        if kinds == 1 {
            kinds = u16::from(*z.get(at)?) | 0x100;
            at += 1;
        }
        if copies & 1 == 0 {
            out.push(*z.get(at)?);
            at += 1;
        } else {
            let (a, b) = (usize::from(*z.get(at)?), usize::from(*z.get(at + 1)?));
            at += 2;
            let (len, back) = if kinds & 1 == 1 { ((b | (a & 0xF0) << 4) + 3, (a & 0x0F) + 1) } else { ((a & 0x1F) + 3, (b | (a & 0xE0) << 3) + 17) };
            let from = out.len().checked_sub(back)?;
            if out.len() + len > size {
                return None;
            }
            for i in from..from + len {
                out.push(out[i]);
            }
            kinds >>= 1;
        }
        copies >>= 1;
    }
    Some(out)
}

/// The longest earlier copy of what starts at `at`: how long it is and how far back.
fn earlier(d: &[u8], at: usize, last: &[usize], before: &[usize]) -> Option<(usize, usize)> {
    let same = |from: usize, most: usize| d[from..].iter().zip(&d[at..]).take(most).take_while(|(a, b)| a == b).count();
    // A repeat of the last few bytes can be long, one from further back holds 34 bytes.
    let near = (1..=16.min(at)).map(|back| (same(at - back, 4098), back)).max_by_key(|(len, back)| (*len, usize::MAX - back));
    let mut best = near.unwrap_or((0, 0));
    let mut from = last.get(key(d, at)?).copied()?;
    for _ in 0..64 {
        if from == usize::MAX || at - from > 2064 {
            break;
        }
        if at - from > 16 {
            let len = same(from, 34);
            if len > best.0 {
                best = (len, at - from);
            }
        }
        from = before[from];
    }
    Some(best).filter(|b| b.0 >= 3)
}

fn key(d: &[u8], at: usize) -> Option<usize> {
    let b = d.get(at..at + 3)?;
    Some((usize::from(b[0]) << 8 ^ usize::from(b[1]) << 4 ^ usize::from(b[2])) & 0xFFFF)
}

fn pack(d: &[u8]) -> Vec<u8> {
    let mut out = b"JDLZ\x02\x10\0\0".to_vec();
    out.extend((d.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    let (mut last, mut before) = (vec![usize::MAX; 0x1_0000], vec![usize::MAX; d.len()]);
    // Where the current byte of each stream of flags is, and how many of its bits are used.
    let (mut copies, mut kinds) = ((0, 8), (0, 8));
    let mut at = 0;
    while at < d.len() {
        for flags in [&mut copies, &mut kinds] {
            if flags.1 == 8 {
                *flags = (out.len(), 0);
                out.push(0);
            }
        }
        let len = match earlier(d, at, &last, &before) {
            Some((len, back)) => {
                out[copies.0] |= 1 << copies.1;
                if back <= 16 {
                    out[kinds.0] |= 1 << kinds.1;
                    out.extend([((len - 3) >> 4 & 0xF0 | (back - 1)) as u8, (len - 3) as u8]);
                } else {
                    out.extend([((back - 17) >> 3 & 0xE0 | (len - 3)) as u8, (back - 17) as u8]);
                }
                kinds.1 += 1;
                len
            }
            None => {
                out.push(d[at]);
                1
            }
        };
        copies.1 += 1;
        for i in at..at + len {
            if let Some(k) = key(d, i) {
                before[i] = std::mem::replace(&mut last[k], i);
            }
        }
        at += len;
    }
    let size = out.len() as u32;
    put32(&mut out, 12, size);
    out
}

/// The text of the career, and where the pieces end.
fn text(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut out = vec![0; TEXT];
    let (mut at, mut left) = (PIECES, TEXT);
    while left > 0 {
        let head = d.get(at..at + PIECE_HEAD).filter(|h| h.starts_with(&MARK))?;
        let (packed, to) = (size_at(head, 8)?, size_at(head, 12)?);
        let piece = unpack(d.get(at + PIECE_HEAD..at.checked_add(packed)?)?)?;
        if piece.is_empty() || Some(piece.len()) != size_at(head, 4) || size_at(head, 16)? != at - PIECES {
            return None;
        }
        out.get_mut(to..to.checked_add(piece.len())?)?.copy_from_slice(&piece);
        left = left.checked_sub(piece.len())?;
        at += packed;
    }
    Some((out, at))
}

/// Where the money is written in the text.
fn money(text: &[u8]) -> Option<std::ops::Range<usize>> {
    let start = memchr::memmem::find(text, LINE)? + LINE.len();
    let line = &text[start..start + memchr::memchr(b'\n', &text[start..])?];
    let mut from = start;
    for (i, part) in line.split(|c| *c == b'\t').enumerate() {
        if i == MONEY {
            return Some(from..from + part.len()).filter(|_| !part.is_empty() && part.iter().all(u8::is_ascii_digit));
        }
        from += part.len() + 1;
    }
    None
}

/// The file with this text in it, the pieces in the order the game writes them.
fn put(file: &[u8], text: &[u8], end: usize) -> Result<Vec<u8>, String> {
    let mut out = file[..PIECES].to_vec();
    for range in [PIECE..2 * PIECE, 2 * PIECE..TEXT, 0..PIECE] {
        let at = out.len() - PIECES;
        let mut packed = pack(&text[range.clone()]);
        packed.resize(packed.len().next_multiple_of(4), 0);
        out.extend(MARK);
        for n in [range.len(), packed.len() + PIECE_HEAD, range.start, at, 0] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(packed);
    }
    if out.len() > SIZE {
        return Err(problem!(WontFit, "the career does not fit in the save any more").into());
    }
    out.resize(out.len().max(end), 0);
    out.extend_from_slice(&file[out.len()..]);
    Ok(out)
}

fn fix(d: &mut [u8]) {
    let sum = game_sum(d);
    d[GAME - 16..GAME].copy_from_slice(&sum);
    let sum = signature(d);
    d[SIGNATURE..SIGNATURE + 16].copy_from_slice(&sum);
    for (at, from, to) in [(16, 0x1C, 0x2C), (20, 0x2C, SIZE), (24, 0, 24)] {
        let sum = crc(&d[from..to]);
        put32(d, at, sum);
    }
}

#[derive(Clone, Debug)]
struct Carbon {
    file: Arc<Vec<u8>>,
}

impl Backend for Carbon {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let Some((_, v)) = changes.last() else { return Ok((*self.file).clone()) };
        let (mut text, end) = text(&self.file).ok_or(problem!(Damaged, "the career can't be read"))?;
        let at = money(&text).ok_or(problem!(Lost, "the money was not found"))?;
        text.splice(at, v.as_i64().ok_or(problem!(Whole))?.to_string().into_bytes());
        // Zeros fill the text up to its fixed length.
        if text.len() > TEXT && text[TEXT..].iter().any(|b| *b != 0) {
            return Err(problem!(OutOfRange).into());
        }
        text.resize(TEXT, 0);
        let mut out = put(&self.file, &text, end)?;
        fix(&mut out);
        Ok(out)
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        match v.as_i64() {
            Some(n) if (0..=MOST).contains(&n) => Ok(()),
            _ => Err(format!("this must be a whole number from 0 to {MOST}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Need for Speed: Carbon save").into());
    }
    if game_sum(d) != d[GAME - 16..GAME] {
        return Err(problem!(Checksum, "the checksum does not match").into());
    }
    let (text, _) = text(d).ok_or(problem!(Damaged, "the career can't be read"))?;
    let at = money(&text).ok_or(problem!(Missing, "the money was not found"))?;
    let now: i64 = std::str::from_utf8(&text[at]).ok().and_then(|t| t.parse().ok()).ok_or(problem!(Damaged, "the money can't be read"))?;
    let editable = std::collections::HashMap::from([("/Career/Cash".to_string(), 0)]);
    let backend = Carbon { file: Arc::new(d.to_vec()) };
    Ok(TreeDoc::new(json!({"Career": {"Cash": now}}), editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(b"20CM");
        put32(&mut d, 4, SIZE as u32);
        d[GAME..GAME + 4].copy_from_slice(b"Game");
        let mut text = b"\n224118897:\t0.000\t5\n".to_vec();
        for i in 0..3000 {
            text.extend(format!("{}:\t{}\t0\n", 300_000 + i * 7, i % 91).bytes());
        }
        text.extend(b"2287685084:\t140\t0\t3\t0\t3\t33\t1051300\t120\t32767\n9:\t1\n");
        text.resize(TEXT, 0);
        let mut d = put(&d, &text, 0).unwrap();
        fix(&mut d);
        d
    }

    #[test]
    fn the_money_changes_and_the_sums_follow() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Career"]["Cash"], 1_051_300);
        assert!(doc.set("/Career/Cash", (MOST + 1).into()).is_err());
        for n in [MOST, 0, 77] {
            doc.set("/Career/Cash", n.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), SIZE);
            assert_eq!(out[SIGNATURE..SIGNED], signature(&out));
            assert_eq!(parse(&out).unwrap().view, doc.view);
            let (a, b) = (text(&d).unwrap().0, text(&out).unwrap().0);
            assert!(b.ends_with(&[0; 8]) && a.starts_with(&b[..30_000]));
        }
    }

    #[test]
    fn packing_goes_both_ways() {
        let mut noise = 1u32;
        let mixed: Vec<u8> = (0..PIECE)
            .map(|i| {
                noise = noise.wrapping_mul(0x9E37_79B1).wrapping_add(7);
                if i / 3000 % 2 == 0 { (noise >> 28) as u8 } else { (i / 700) as u8 }
            })
            .collect();
        for d in [&mixed[..], &[0; PIECE], b"abc", b"abcabcabcabcabcabcabcabcabcabc"] {
            assert!(unpack(&pack(d)).unwrap() == d);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in (0..SIZE).step_by(997).chain(PIECES..PIECES + 200) {
            let _ = parse(&d[..at]);
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            let _ = parse(&bad);
            let _ = text(&bad);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
