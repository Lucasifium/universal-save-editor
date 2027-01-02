//! WUCHANG: Fallen Feathers saves: the time of saving in ten bytes, a row of packed Unreal
//! pieces (each with the newer head of a 64-bit mark, and a zlib stream) and the same ten bytes
//! again. Unpacked they are their own size and an Unreal text in the wide form, which is JSON.

use super::spans::u32_at;
use super::ue_pieces;
use std::sync::Arc;

const STAMP: usize = 10;
/// Finished games unpack to about 200 KB.
const MOST: usize = 1 << 26;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    text: Arc<Vec<u8>>,
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let end = d.len().checked_sub(STAMP)?;
    let raw = ue_pieces::unpack(d.get(STAMP..end)?, MOST)?;
    let whole = raw.len();
    let letters = (u32_at(&raw, 4)? as i32).checked_neg().filter(|n| *n > 1)? as usize;
    if d[end..] != d[..STAMP] || u32_at(&raw, 0)? as usize != whole - 4 || raw.len() - 8 != letters.checked_mul(2)? {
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
    Ok([stamp, &ue_pieces::pack(&raw)?, stamp].concat())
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
        let json = format!("{{\"playerstatu\":{{\"player_number_prop\":{{\"playerintprop.coin_soul\":573}}}},\"mark\":{{\"boss\":\"玄阳子{}\"}}}}", "a".repeat(ue_pieces::PIECE));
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
        huge[STAMP + ue_pieces::HEAD - 32..][..4].fill(255);
        assert!(open(&huge).is_none());
    }
}
