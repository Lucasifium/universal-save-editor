//! Chris Sawyer's Locomotion saved games (`.SV5`). Packed like RollerCoaster Tycoon 2 parks (see
//! `sv6`): a row of chunks and a plain sum of every byte before it. Five chunks: the header,
//! the options, the object list, the game state and the map. Only the game state is packed again.
//!
//! The state starts with the date. 15 companies follow at 0xB96C, 0x8FA8 bytes each: name and
//! owner (text numbers), flags, the money in 48 bits, the loan and the performance index in
//! tenths of a percent. Texts the player typed are 2,048 places of 32 bytes. The places follow
//! OpenLoco (MIT); see THIRD_PARTY_NOTICES.md.

use super::fields::{Builder, Checksum, Kind};
use super::sv6::{decode_chunk, rle_encode, sum};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::collections::HashSet;

pub const KIND: &str = "Locomotion save";

const VERSION: [u32; 2] = [0x0006_2262, 0x0006_2277];
const STATE: usize = 4_851_268;
const COMPANIES: usize = 0xB96C;
const COMPANY: usize = 0x8FA8;
const TEXTS: usize = 0x43_2A44;
const MONTHS: [&str; 12] = ["01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12"];
const MOST: i64 = 1_000_000_000;

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

/// Where the packed game state is in the file (its chunk head included), and the state itself.
fn state(d: &[u8]) -> Option<(std::ops::Range<usize>, Vec<u8>)> {
    if d.len() < 10_000 || d[0] != 3 || u32_at(d, 1) != Some(0x20) {
        return None;
    }
    let body = d.len() - 4;
    if sum(&d[..body]) != u32_at(d, body)? {
        return None;
    }
    let mut chunks = vec![];
    let mut at = 0;
    while at < body {
        let end = (at + 5).checked_add(u32_at(d, at + 1)? as usize).filter(|e| *e <= body)?;
        chunks.push(at..end);
        at = end;
    }
    let open = |i: usize| decode_chunk(d[chunks[i].start], &d[chunks[i].start + 5..chunks[i].end]);
    if chunks.len() != 5 {
        return None;
    }
    let head = open(0)?;
    // Type 0 is a saved game, 1 a landscape and 2 a scenario.
    if head.len() != 0x20 || head[0] != 0 || [u32_at(&head, 4)?, u32_at(&head, 8)?] != VERSION {
        return None;
    }
    let inner = open(3).filter(|s| s.len() == STATE)?;
    Some((chunks[3].clone(), inner))
}

/// The state put back into the file it came from.
fn put(file: &[u8], state_now: &[u8]) -> Vec<u8> {
    let Some((at, before)) = state(file) else { return vec![] };
    let mut inner = state_now.to_vec();
    for c in 0..15 {
        let money = COMPANIES + c * COMPANY + 8;
        // Only the low 32 bits are edited; the upper 16 repeat the sign.
        if inner[money..money + 4] != before[money..money + 4] {
            let sign = if inner[money + 3] & 0x80 == 0 { 0 } else { 0xFF };
            inner[money + 4..money + 6].fill(sign);
        }
    }
    let packed = rle_encode(&inner);
    let mut out = file[..at.start].to_vec();
    out.push(1);
    out.extend((packed.len() as u32).to_le_bytes());
    out.extend(packed);
    out.extend(&file[at.end..file.len() - 4]);
    let s = sum(&out);
    out.extend(s.to_le_bytes());
    out
}

/// A text the player or the game wrote into the save; other numbers are texts of the game.
fn text(d: &[u8], id: u16) -> Option<String> {
    let n = usize::from(id.checked_sub(0x8000)?);
    let b = d.get(TEXTS + n * 32..TEXTS + n * 32 + 32).filter(|_| n < 2048)?;
    let b = &b[..memchr::memchr(0, b)?];
    (!b.is_empty()).then(|| b.iter().map(|c| char::from(*c)).filter(|c| !c.is_control()).collect())
}

pub fn parse(file: &[u8]) -> Option<TreeDoc> {
    let (_, d) = state(file)?;
    let mut b = Builder::new(&d);
    let (year, month, day) = (u16_at(&d, 0x1A)?, d[0x1C], d[0x1D]);
    let month = MONTHS.get(usize::from(month))?;
    if !(1800..=2200).contains(&year) || day > 30 {
        return None;
    }
    b.info(&["Date"], format!("{year}-{month}-{:02}", day + 1));
    let mut names = HashSet::new();
    for c in 0..15 {
        let at = COMPANIES + c * COMPANY;
        let Some(name) = text(&d, u16_at(&d, at)?) else { continue };
        // Two companies can have one name.
        let mut row = name;
        while !names.insert(row.clone()) {
            row = format!("{row} ({})", c + 1);
        }
        let row = row.as_str();
        let high = u16_at(&d, at + 12)?;
        let low = u32_at(&d, at + 8)?;
        // More than fits in the low 32 bits can only be looked at.
        if high == if low >> 31 == 1 { 0xFFFF } else { 0 } {
            b.ranged(&["Companies", row, "Money"], at + 8, Kind::I32, -MOST, MOST)?;
        } else {
            b.info(&["Companies", row, "Money"], (i64::from(high as i16) << 32) + i64::from(low));
        }
        b.ranged(&["Companies", row, "Loan"], at + 14, Kind::I32, 0, MOST)?;
        b.info(&["Companies", row, "Performance"], f64::from(u16_at(&d, at + 0x16)? as i16) / 10.0);
    }
    if names.is_empty() {
        return None;
    }
    b.inside(file, put);
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chunk(out: &mut Vec<u8>, kind: u8, b: &[u8]) {
        out.push(kind);
        out.extend((b.len() as u32).to_le_bytes());
        out.extend(b);
    }

    fn save() -> Vec<u8> {
        let mut head = vec![0u8; 32];
        head[4..8].copy_from_slice(&VERSION[0].to_le_bytes());
        head[8..12].copy_from_slice(&VERSION[1].to_le_bytes());
        // The header is kept with its bytes turned by 1, 3, 5 and 7 places.
        for (i, b) in head.iter_mut().enumerate() {
            *b = b.rotate_left((1 + 2 * i as u32) % 8);
        }
        let mut s = vec![0u8; STATE];
        s[0x1A..0x1E].copy_from_slice(&[0x8B, 7, 1, 12]);
        for c in 0..15 {
            s[COMPANIES + c * COMPANY..][..2].copy_from_slice(&[0xFF, 0xFF]);
        }
        s[COMPANIES + COMPANY..][..2].copy_from_slice(&(0x8000u16 + 2042).to_le_bytes());
        s[COMPANIES + COMPANY + 8..][..6].copy_from_slice(&(-4826i64).to_le_bytes()[..6]);
        s[COMPANIES + COMPANY + 14..][..4].copy_from_slice(&73_900i32.to_le_bytes());
        s[COMPANIES + COMPANY + 22..][..2].copy_from_slice(&538i16.to_le_bytes());
        s[TEXTS + 2042 * 32..][..14].copy_from_slice(b"Hill Railways\0");
        let mut d = vec![];
        chunk(&mut d, 3, &head);
        chunk(&mut d, 0, b"options");
        chunk(&mut d, 0, b"objects");
        chunk(&mut d, 1, &rle_encode(&s));
        chunk(&mut d, 0, b"map");
        let n = sum(&d);
        d.extend(n.to_le_bytes());
        d
    }

    #[test]
    fn changes_money_and_loan() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view, json!({"Date": "1931-02-13", "Companies": {"Hill Railways": {"Money": -4826, "Loan": 73_900, "Performance": 53.8}}}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Companies/Hill Railways/Money", json!(2_000_000)).unwrap();
        doc.set("/Companies/Hill Railways/Loan", json!(0)).unwrap();
        assert!(doc.set("/Companies/Hill Railways/Loan", json!(-1)).is_err());
        let new = doc.to_bytes().unwrap();
        let state_now = state(&new).unwrap().1;
        assert_eq!(state_now[COMPANIES + COMPANY + 8..][..6], 2_000_000i64.to_le_bytes()[..6]);
        let back = parse(&new).unwrap();
        assert_eq!((&back.view["Companies"]["Hill Railways"]["Money"], &back.view["Companies"]["Hill Railways"]["Loan"]), (&json!(2_000_000), &json!(0)));
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        assert!(parse(&d[..d.len() - 1]).is_none());
        d[60] ^= 1;
        assert!(parse(&d).is_none());
    }
}
