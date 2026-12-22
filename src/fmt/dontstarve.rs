//! Don't Starve save: `KLEI     1D`, then base64 of a 16-byte header (version, header size,
//! text size, packed size) and a zlib stream of Lua text. Layout facts only; the code is new.

use base64::{engine::general_purpose::STANDARD, Engine};
use std::io::{Read, Write};

const MAGIC: &[u8] = b"KLEI     1D";

pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    let body = data.strip_prefix(MAGIC)?;
    let raw = STANDARD.decode(body.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect::<Vec<u8>>()).ok()?;
    let packed = raw.get(16..)?;
    let mut text = Vec::new();
    flate2::read::ZlibDecoder::new(packed).read_to_end(&mut text).ok()?;
    Some(readable(text))
}

/// Worlds can hold packed functions and mod names that aren't UTF-8. Each such byte becomes a
/// private character (U+F700 + byte), which `raw` turns back.
fn readable(text: Vec<u8>) -> Vec<u8> {
    if std::str::from_utf8(&text).is_ok_and(|t| !t.contains(stand_in)) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let hide = |bytes: &[u8], out: &mut String| out.extend(bytes.iter().filter_map(|&b| char::from_u32(STAND_IN + b as u32)));
    for chunk in text.utf8_chunks() {
        for c in chunk.valid().chars() {
            // The same characters in the save itself are hidden too, so they aren't mistaken.
            if stand_in(c) {
                hide(c.encode_utf8(&mut [0; 4]).as_bytes(), &mut out);
            } else {
                out.push(c);
            }
        }
        hide(chunk.invalid(), &mut out);
    }
    out.into_bytes()
}

const STAND_IN: u32 = 0xf700;

fn stand_in(c: char) -> bool {
    (STAND_IN + 0x80..STAND_IN + 0x100).contains(&(c as u32))
}

fn raw(text: &[u8]) -> Vec<u8> {
    let Ok(t) = std::str::from_utf8(text) else { return text.to_vec() };
    let mut out = Vec::with_capacity(text.len());
    for c in t.chars() {
        if stand_in(c) {
            out.push((c as u32 - STAND_IN) as u8);
        } else {
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    out
}

pub fn pack(text: &[u8]) -> Vec<u8> {
    let text = &raw(text);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = z.write_all(text);
    let packed = z.finish().unwrap_or_default();
    let mut raw = Vec::with_capacity(16 + packed.len());
    raw.extend_from_slice(&1u32.to_le_bytes());
    raw.extend_from_slice(&16u32.to_le_bytes());
    raw.extend_from_slice(&(text.len() as u32).to_le_bytes());
    raw.extend_from_slice(&(packed.len() as u32).to_le_bytes());
    raw.extend_from_slice(&packed);
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(STANDARD.encode(&raw).as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let file = pack(b"return {a=1}");
        assert_eq!(open(&file).unwrap(), b"return {a=1}");
    }

    #[test]
    fn bytes_that_are_not_text_come_back() {
        let text = b"return {a=loadstring(\"\x1bLua\x80\xff\"),b=\"\xb5\xc4\xe4\xbd\xa0\xef\x9f\xbf\"}";
        let shown = open(&pack(text)).unwrap();
        assert!(std::str::from_utf8(&shown).unwrap().contains('你'));
        assert_eq!(raw(&shown), text);
        assert_eq!(open(&pack(&shown)).unwrap(), shown);
    }
}
