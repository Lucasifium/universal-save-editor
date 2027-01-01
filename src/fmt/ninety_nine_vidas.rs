//! 99Vidas `saveGame.dat` (16,384 bytes): four bytes the game always writes, the length of the text
//! (u32), and JSON as base64 with 44 taken off every character. What an earlier, longer save left
//! behind the text stays there.

use base64::{engine::general_purpose::STANDARD, Engine};

const SIZE: usize = 0x4000;
const START: [u8; 4] = [9, 9, 0x2B, 0x20];
const SHIFT: u8 = 44;

/// Where the text ends.
fn end(data: &[u8]) -> Option<usize> {
    if data.len() != SIZE || !data.starts_with(&START) {
        return None;
    }
    super::bytes::size_at(data, 4)?.checked_add(8).filter(|end| *end <= SIZE)
}

pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    let text: Vec<u8> = data[8..end(data)?].iter().map(|b| b.wrapping_add(SHIFT)).collect();
    STANDARD.decode(text).ok().filter(|json| json.starts_with(b"{"))
}

/// The save with this JSON in it. The spacing of what wasn't edited stays.
pub fn pack(original: &[u8], json: &[u8]) -> Result<Vec<u8>, String> {
    let was = open(original).ok_or(problem!(OtherFile, "this is not a 99Vidas save"))?;
    let read = |b: &[u8]| serde_json::from_slice::<serde_json::Value>(b).ok();
    let new = read(json).ok_or("this is not JSON")?;
    if read(&was).as_ref() == Some(&new) {
        return Ok(original.to_vec());
    }
    let kept = std::str::from_utf8(&was).ok().and_then(|t| crate::json_text::rewrite(t, &new));
    let text = STANDARD.encode(kept.map_or_else(|| json.to_vec(), String::into_bytes));
    let mut out = original.to_vec();
    let room = out.get_mut(8..8 + text.len()).ok_or(problem!(NoRoom, "The save has no room for this much"))?;
    room.iter_mut().zip(text.bytes()).for_each(|(o, b)| *o = b.wrapping_sub(SHIFT));
    out[4..8].copy_from_slice(&(text.len() as u32).to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_packs() {
        let text = STANDARD.encode("{\n    \"amountXP\": 99,\n    \"gallery1\": 0\n}");
        let mut d = START.to_vec();
        d.extend((text.len() as u32).to_le_bytes());
        d.extend(text.bytes().map(|b| b - SHIFT));
        d.resize(SIZE, 7);
        let json = open(&d).unwrap();
        assert_eq!(pack(&d, &json).unwrap(), d);
        let new = pack(&d, br#"{"amountXP":1234567,"gallery1":0}"#).unwrap();
        assert_eq!((new.len(), new[SIZE - 1]), (SIZE, 7));
        assert_eq!(open(&new).unwrap(), b"{\n    \"amountXP\": 1234567,\n    \"gallery1\": 0\n}");
        assert!(pack(&d, format!("{{\"a\":\"{}\"}}", "x".repeat(SIZE)).as_bytes()).is_err());
        assert!(open(&d[1..]).is_none() && open(&vec![9; SIZE]).is_none());
    }
}
