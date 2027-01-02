//! Army of Two: The 40th Day on the PlayStation 3 (`SAVEGAME` in the folder BLUS30408): the money
//! and the last checkpoint. All numbers have the highest byte first.
//!
//! After the checkpoints come the settings of the two players, each a u32 with the unpacked size
//! and LZO1X data in an area of 0x1000 bytes. The file ends with how much of each area is used
//! (u32 and u16) and the money of the first player, which is also setting 35 of theirs.

use super::bytes::be32;
use super::fields::{Builder, Checksum, Kind};
use super::lzo1x;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Army of Two: The 40th Day save";
const LEN: usize = 14_352;
const AREA: usize = 0x1806;
const AREA_LEN: usize = 0x1000;
const USED: usize = LEN - 12;
const MONEY: usize = LEN - 4;
/// The setting that holds the money.
const MONEY_ID: u32 = 35;
/// The game stops counting there.
const MOST_MONEY: i64 = 9_999_999;

/// Text after its length, with a zero at the end that counts.
fn text(d: &[u8], at: &mut usize) -> Option<String> {
    let n = be32(d.get(..*at + 4)?, *at) as usize;
    let raw = d.get(*at + 4..(*at + 4).checked_add(n)?)?.strip_suffix(&[0])?;
    *at += 4 + n;
    (n <= 64 && raw.iter().all(u8::is_ascii_graphic)).then(|| String::from_utf8_lossy(raw).into_owned())
}

/// Where the value of the money is in the settings: each is an owner byte, a u32 id, the type,
/// the value and one byte more.
fn money(p: &[u8]) -> Option<usize> {
    let mut at = 4;
    for _ in 0..be32(p.get(..4)?, 0).min(1_000) {
        let head = p.get(at..at + 6)?;
        let (id, kind) = (be32(head, 1), head[5]);
        at += 6;
        if (id, kind) == (MONEY_ID, 1) {
            return (at + 4 < p.len()).then_some(at);
        }
        let value = match kind {
            0 => 0,
            1 | 5 => 4,
            2 | 3 | 7 => 8,
            4 | 6 => 4usize.checked_add(be32(p.get(..at + 4)?, at) as usize)?,
            _ => return None,
        };
        at = at.checked_add(value)?.checked_add(1).filter(|a| *a < p.len())?;
    }
    None
}

fn settings(d: &[u8]) -> Option<Vec<u8>> {
    let size = be32(d, AREA) as usize;
    let used = be32(d, USED) as usize;
    if !(4..=0x10000).contains(&size) || !(5..=AREA_LEN).contains(&used) {
        return None;
    }
    lzo1x::decompress(&d[AREA + 4..AREA + used], size)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && matches!(d[..8], [0, 0, 0, 0x10..=0x1F, 0, 0, 0, 1]) && settings(d).is_some_and(|p| money(&p).is_some())
}

/// Packs the settings again (what an older save left behind them stays) and writes the money at the
/// end of the file. Settings that no longer
/// fit leave the file as it is, which the check after saving reports.
fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    if settings(outer).as_deref() == Some(inner) {
        return out;
    }
    let (Some(at), Ok(packed)) = (money(inner), lzokay_native::compress(inner)) else { return out };
    if packed.len() + 4 > AREA_LEN {
        return out;
    }
    let area = &mut out[AREA..AREA + AREA_LEN];
    area[..4].copy_from_slice(&(inner.len() as u32).to_be_bytes());
    area[4..4 + packed.len()].copy_from_slice(&packed);
    out[USED..USED + 4].copy_from_slice(&(packed.len() as u32 + 4).to_be_bytes());
    out[MONEY..].copy_from_slice(&inner[at..at + 4]);
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = Some(d).filter(|d| looks(d)).and_then(settings);
    let (p, at) = inner.and_then(|p| money(&p).map(|at| (p, at))).ok_or(problem!(OtherFile, "This is not an Army of Two: The 40th Day save the editor knows"))?;
    let mut b = Builder::new(&p);
    b.big_endian = true;
    b.inside(d, put);
    b.ranged(&["Save", tx("Money")], at, Kind::I32, 0, MOST_MONEY);
    let mut from = 12;
    text(d, &mut from);
    if let Some(checkpoint) = text(d, &mut from).filter(|t| !t.is_empty()) {
        b.info(&["Save", tx("Last checkpoint")], checkpoint);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut p = 3u32.to_be_bytes().to_vec();
        for (id, kind, value) in [(12u32, 2u8, &7u64.to_be_bytes()[..]), (MONEY_ID, 1, &77_733u32.to_be_bytes()), (36, 1, &[0, 0, 0, 1])] {
            p.push(2);
            p.extend(id.to_be_bytes());
            p.push(kind);
            p.extend(value);
            p.push(0);
        }
        let mut d = vec![0u8; LEN];
        d[..12].copy_from_slice(&[0, 0, 0, 0x15, 0, 0, 0, 1, 1, 2, 3, 4]);
        d[12..38].copy_from_slice(b"\0\0\0\x0b06_map_all\0\0\0\0\x0606_02\0\0");
        let packed = lzokay_native::compress(&p).unwrap();
        d[AREA + 3] = p.len() as u8;
        d[AREA + 4..AREA + 4 + packed.len()].copy_from_slice(&packed);
        d[USED + 3] = packed.len() as u8 + 4;
        d[MONEY..].copy_from_slice(&77_733u32.to_be_bytes());
        d
    }

    #[test]
    fn money_is_written_in_both_places() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Save"], serde_json::json!({"Money": 77_733, "Last checkpoint": "06_02"}));
        assert!(doc.set("/Save/Money", 10_000_000.into()).is_err());
        doc.set("/Save/Money", 9_999_999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((out.len(), be32(&out, MONEY)), (LEN, 9_999_999));
        assert_eq!(parse(&out).unwrap().view["Save"]["Money"], 9_999_999);
        assert_eq!(out[..AREA], d[..AREA]);
        assert!(!looks(&[0; LEN]) && !looks(&d[..LEN - 1]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVEGAME", &sample(), 30);
    }
}
