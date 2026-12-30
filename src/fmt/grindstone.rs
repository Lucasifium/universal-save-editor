//! Grindstone saves (`gamesave.dat`, and `grindstone.save` on Switch).
//!
//! `gamesave.dat`: the version (2) and a zero byte, then everything else XORed with seven bytes:
//! the unpacked and the packed size and one LZ4 block. Unpacked it is 16 hexadecimal digits, the
//! XXH32 of the JSON that follows. The Switch file is JSON with the game's files in Base64.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::borrow::Cow;

const KEY: [u8; 7] = [0xAE, 0xEC, 0x61, 0x20, 0x15, 0x05, 0x10];
const FRONT: [u8; 5] = [2, 0, 0, 0, 0];
/// The digits in front of the JSON.
const SUM: usize = 16;
const MOST: usize = 1 << 26;

fn xor(d: &[u8]) -> Vec<u8> {
    d.iter().zip(KEY.iter().cycle()).map(|(b, k)| b ^ k).collect()
}

fn xxh32(d: &[u8]) -> u32 {
    const P: [u32; 5] = [0x9E37_79B1, 0x85EB_CA77, 0xC2B2_AE3D, 0x27D4_EB2F, 0x1656_67B1];
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let blocks = d.chunks_exact(16);
    let rest = blocks.remainder();
    let mut h = if d.len() < 16 {
        P[4]
    } else {
        let mut v = [P[0].wrapping_add(P[1]), P[1], 0, 0u32.wrapping_sub(P[0])];
        for b in blocks {
            for (v, b) in v.iter_mut().zip(b.chunks_exact(4)) {
                *v = v.wrapping_add(word(b).wrapping_mul(P[1])).rotate_left(13).wrapping_mul(P[0]);
            }
        }
        v.iter().zip([1, 7, 12, 18]).fold(0, |h: u32, (v, by)| h.wrapping_add(v.rotate_left(by)))
    };
    h = h.wrapping_add(d.len() as u32);
    let words = rest.chunks_exact(4);
    let last = words.remainder();
    for b in words {
        h = h.wrapping_add(word(b).wrapping_mul(P[2])).rotate_left(17).wrapping_mul(P[3]);
    }
    for b in last {
        h = h.wrapping_add(u32::from(*b).wrapping_mul(P[4])).rotate_left(11).wrapping_mul(P[0]);
    }
    h = (h ^ (h >> 15)).wrapping_mul(P[1]);
    h = (h ^ (h >> 13)).wrapping_mul(P[2]);
    h ^ (h >> 16)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let d = xor(d.strip_prefix(&FRONT)?);
    let size = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize);
    let (plain, packed) = (size(0)?, size(4)?);
    if packed != d.len() - 8 || !(SUM + 2..MOST).contains(&plain) {
        return None;
    }
    let out = lz4_flex::block::decompress(&d[8..], plain).ok().filter(|x| x.len() == plain)?;
    let sum = std::str::from_utf8(out.get(..SUM)?).ok()?;
    let json = &out[SUM..];
    (u64::from_str_radix(sum, 16).ok()? == u64::from(xxh32(json)) && json.starts_with(b"{")).then(|| json.to_vec())
}

fn repack(json: &[u8]) -> Vec<u8> {
    let plain = [format!("{:016X}", xxh32(json)).as_bytes(), json].concat();
    let packed = lz4_flex::block::compress(&plain);
    let body = [&(plain.len() as u32).to_le_bytes(), &(packed.len() as u32).to_le_bytes(), &packed[..]].concat();
    [&FRONT[..], &xor(&body)].concat()
}

/// Where the size and the Base64 text of `gamesave.dat` are in the Switch file.
struct Inside {
    size: std::ops::Range<usize>,
    data: std::ops::Range<usize>,
}

fn inside(d: &[u8]) -> Option<Inside> {
    let after = |mark: &[u8], from: usize| Some(from + memchr::memmem::find(&d[from..], mark)? + mark.len());
    let name = after(b"\"Filename\": \"gamesave.dat\"", 0)?;
    let size = after(b"\"Size\": ", name)?;
    let size = size..size + d[size..].iter().position(|b| !b.is_ascii_digit())?;
    let data = after(b"\"Data\": \"", size.end)?;
    // Both have to belong to the same entry.
    if d[name..data].contains(&b'}') {
        return None;
    }
    Some(Inside { size, data: data..data + memchr::memchr(b'"', &d[data..])? })
}

fn game_save(d: &[u8]) -> Option<Cow<'_, [u8]>> {
    if d.starts_with(&FRONT) {
        return Some(Cow::Borrowed(d));
    }
    let at = inside(d)?;
    let data = STANDARD.decode(&d[at.data]).ok()?;
    let size: usize = std::str::from_utf8(&d[at.size]).ok()?.parse().ok()?;
    (size == data.len()).then_some(Cow::Owned(data))
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    unpack(&game_save(d)?)
}

pub fn pack(old: &[u8], json: &[u8]) -> Result<Vec<u8>, String> {
    // A save that was not changed stays as the game packed it.
    if open(old).is_some_and(|x| x == json) {
        return Ok(old.to_vec());
    }
    let new = repack(json);
    if old.starts_with(&FRONT) {
        return Ok(new);
    }
    let at = inside(old).ok_or("the save is cut off")?;
    let (size, data) = (new.len().to_string(), STANDARD.encode(&new));
    Ok([&old[..at.size.start], size.as_bytes(), &old[at.size.end..at.data.start], data.as_bytes(), &old[at.data.end..]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &[u8] = br#"{"SaveVersion":39,"ResourceSaves":{"GEM":{"Bank":12,"State":1}},"dirtyCount":4}"#;

    fn switch() -> Vec<u8> {
        let save = repack(JSON);
        format!(
            "{{\n  \"Files\": [\n    {{\n      \"Filename\": \"PlayerPrefs\",\n      \"Size\": 2,\n      \"Data\": \"e30=\"\n    }},\n    {{\n      \"Filename\": \"gamesave.dat\",\n      \"Folder\": \"saves/1\",\n      \"Size\": {},\n      \"Data\": \"{}\"\n    }}\n  ]\n}}",
            save.len(),
            STANDARD.encode(&save)
        )
        .into_bytes()
    }

    #[test]
    fn xxh32_values() {
        assert_eq!(xxh32(b""), 0x02CC_5D05);
        assert_eq!(xxh32(b"abc"), 0x32D1_53FF);
        assert_eq!(xxh32(b"Nobody inspects the spammish repetition"), 0xE229_3B2F);
    }

    #[test]
    fn both_files_open_and_save() {
        for d in [switch(), repack(JSON)] {
            assert_eq!(open(&d).unwrap(), JSON);
            assert_eq!(pack(&d, JSON).unwrap(), d);
            let text = String::from_utf8(JSON.to_vec()).unwrap().replace("12", "3456");
            let out = pack(&d, text.as_bytes()).unwrap();
            assert_eq!(open(&out).unwrap(), text.as_bytes());
            let back = pack(&out, JSON).unwrap();
            assert_eq!(open(&back).unwrap(), JSON);
        }
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = repack(JSON);
        for i in 0..d.len() {
            assert!(open(&d[..i]).is_none());
            let mut bad = d.clone();
            bad[i] ^= 0x40;
            assert_ne!(open(&bad).as_deref(), Some(JSON), "{i}");
        }
        let s = switch();
        for i in 0..s.len() {
            open(&s[..i]);
        }
    }
}
