//! Disney Infinity 1.0, 2.0 and 3.0 saves (`P0`, `SCA0`, `SRR0`…).
//!
//! A 64-byte head: 0x207, the used size of the file, 1, the size of the text and the size of the
//! block that follows. The block is `CMP1`, the unpacked and the packed size, Bob Jenkins'
//! lookup2 hash of the text and the one of the zlib stream, then that stream, filled up with
//! zeros to 64 bytes. A shorter save leaves the end of the older file behind it.
//!
//! The text is a list of named groups:
//!
//! ```text
//! HannahStats =
//! {
//!     INV_SPARKS = 437.0
//! }
//! ```
//!
//! `$` lines hold bytes as hex digits and `[` … `]` lists of numbers. Both are left as they are.

use super::spans::{self, u32_at, Kind, Span};
use crate::tree::TreeDoc;
use flate2::{bufread::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{Map, Value};
use std::io::{Read, Write};

pub const KIND: &str = "Disney Infinity save";

const HEAD: usize = 64;
/// Where the zlib stream starts.
const PACKED: usize = HEAD + 20;
const MAX_TEXT: u32 = 1 << 26;
/// The game keeps its counters as 32-bit floats, which count exactly up to here.
const MOST: f64 = 16_777_216.0;

/// `lookup2` by Bob Jenkins (public domain), started from 0.
fn hash(d: &[u8]) -> u32 {
    fn mix(v: &mut [u32; 3]) {
        for [x, y, z] in [[13, 8, 13], [12, 16, 5], [3, 10, 15]] {
            let [a, b, c] = v;
            *a = a.wrapping_sub(*b).wrapping_sub(*c) ^ (*c >> x);
            *b = b.wrapping_sub(*c).wrapping_sub(*a) ^ (*a << y);
            *c = c.wrapping_sub(*a).wrapping_sub(*b) ^ (*b >> z);
        }
    }
    let word = |p: &[u8]| p.iter().rev().fold(0u32, |n, b| n << 8 | u32::from(*b));
    let mut v = [0x9E37_79B9u32, 0x9E37_79B9, 0];
    let parts = d.chunks_exact(12);
    let rest = parts.remainder();
    for p in parts {
        for (n, w) in v.iter_mut().zip(p.chunks(4)) {
            *n = n.wrapping_add(word(w));
        }
        mix(&mut v);
    }
    v[2] = v[2].wrapping_add(d.len() as u32);
    for (i, w) in rest.chunks(4).enumerate() {
        // The lowest byte of the last number is taken by the length.
        v[i] = v[i].wrapping_add(if i == 2 { word(w) << 8 } else { word(w) });
    }
    mix(&mut v);
    v[2]
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.get(HEAD..HEAD + 4)? != b"CMP1" {
        return None;
    }
    let (size, packed) = (u32_at(d, HEAD + 4)?, u32_at(d, HEAD + 8)? as usize);
    let z = d.get(PACKED..PACKED.checked_add(packed)?)?;
    if size > MAX_TEXT || u32_at(d, HEAD + 16)? != hash(z) {
        return None;
    }
    let mut text = vec![];
    ZlibDecoder::new(z).take(u64::from(size) + 1).read_to_end(&mut text).ok()?;
    (text.len() == size as usize && u32_at(d, HEAD + 12)? == hash(&text)).then_some(text)
}

pub fn pack(old: &[u8], text: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = ZlibEncoder::new(vec![], Compression::default());
    z.write_all(text).map_err(|e| e.to_string())?;
    let z = z.finish().map_err(|e| e.to_string())?;
    let size = u32::try_from(text.len()).ok().filter(|n| *n <= MAX_TEXT).ok_or("The save is too big")?;
    let mut out = old.get(..HEAD).ok_or("the save is cut off")?.to_vec();
    out.extend(b"CMP1");
    for n in [size, z.len() as u32, hash(text), hash(&z)] {
        out.extend(n.to_le_bytes());
    }
    out.extend(z);
    out.resize(out.len().next_multiple_of(64), 0);
    let used = out.len() as u32;
    out[4..8].copy_from_slice(&used.to_le_bytes());
    out[12..16].copy_from_slice(&size.to_le_bytes());
    out[16..20].copy_from_slice(&(used - HEAD as u32).to_le_bytes());
    out.extend_from_slice(old.get(out.len()..).unwrap_or_default());
    Ok(out)
}

fn kind_of(v: &str) -> Option<Kind> {
    if v.contains('.') {
        return v.parse::<f64>().is_ok_and(|n| n.abs() <= MOST).then_some(Kind::Point(-MOST, MOST));
    }
    v.parse::<i32>().ok().map(|_| Kind::Number(i32::MIN.into(), i32::MAX.into()))
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let body = d.strip_suffix(b"}\r\n\0")?;
    let first = body.split(|b| *b == b'\n').next()?;
    if !first.ends_with(b" =\r") || !body[first.len()..].starts_with(b"\n{\r\n") {
        return None;
    }
    let (mut open, mut found): (Vec<(String, Map<String, Value>)>, _) = (vec![(String::new(), Map::new())], vec![]);
    let (mut name, mut skip, mut at) = (String::new(), None, 0);
    for line in d[..d.len() - 1].split_inclusive(|b| *b == b'\n') {
        let start = at;
        at += line.len();
        let text = line.strip_suffix(b"\r\n")?;
        let tabs = text.iter().take_while(|b| **b == b'\t').count();
        let s = &text[tabs..];
        if let Some(end) = skip {
            if s == end {
                skip = None;
            }
            continue;
        }
        match s {
            b"$" => skip = Some(b"$".as_slice()),
            b"[" => skip = Some(b"]".as_slice()),
            b"{" => {
                if open.len() > 16 || name.is_empty() {
                    return None;
                }
                open.push((std::mem::take(&mut name), Map::new()));
            }
            b"}" => {
                let (key, group) = open.pop()?;
                open.last_mut()?.1.insert(key, group.into());
            }
            _ => {
                let eq = s.windows(2).position(|w| w == b" =")?;
                // No name of the game is near this long.
                if eq > 256 {
                    return None;
                }
                let key = String::from_utf8_lossy(&s[..eq]).into_owned();
                let Some(value) = s[eq + 2..].strip_prefix(b" ").filter(|v| !v.is_empty()) else {
                    name = key;
                    continue;
                };
                let from = start + tabs + eq + 3;
                let word = std::str::from_utf8(value).ok();
                let kind = word.and_then(kind_of);
                let shown = kind.and_then(|k| spans::read(value, k));
                let group = &mut open.last_mut()?.1;
                // A name that comes twice in one group is shown once.
                if group.contains_key(&key) {
                    continue;
                }
                match (shown, kind) {
                    (Some(v), Some(kind)) => {
                        group.insert(key.clone(), v);
                        let path = open.iter().skip(1).map(|(k, _)| k).chain([&key]);
                        let path = path.map(|k| format!("/{}", k.replace('~', "~0").replace('/', "~1"))).collect();
                        found.push((path, Span { at: vec![from..from + value.len()], lengths: vec![], kind }));
                    }
                    _ => {
                        let text = String::from_utf8_lossy(value);
                        let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(&text).to_string();
                        group.insert(key, text.into());
                    }
                }
            }
        }
    }
    let (_, top) = open.pop().filter(|_| open.is_empty())?;
    Some(spans::finish(d, top.into(), found, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &[u8] = b"CGameSettings =\r\n{\r\n\tVERSION = 3\r\n\tSETTINGS = \r\n\t$\r\n\t\t0101\r\n\t$\r\n}\r\nHannahStats =\r\n{\r\n\tINV_SPARKS = 437.0\r\n\tBEST = 437.081726\r\n\tODD = 338999991291337980000000000000000000000.0\r\n\tNAME = \"A \"b\"\"\r\n\tIDS = \r\n\t[\r\n\t\t1 2\r\n\t]\r\n\tAV_Buzz =\r\n\t{\r\n\t\tAVATAR_LEVEL = 10.0\r\n\t}\r\n}\r\n\0";

    fn save(text: &[u8], left: &[u8]) -> Vec<u8> {
        let mut head = vec![0; HEAD];
        (head[0], head[1], head[8]) = (7, 2, 1);
        [pack(&head, text).unwrap(), left.to_vec()].concat()
    }

    #[test]
    fn hashes_like_the_game() {
        assert_eq!(hash(b""), 0xBD49_D10D);
        assert_eq!(hash(b"CSaveGameSlot"), 0x9607_D650);
        assert_eq!(hash(b"INV_SPARKS = 437.0\r\n12345"), 0x57EE_9EFD);
    }

    #[test]
    fn opens_edits_and_packs() {
        let file = save(TEXT, b"old");
        assert_eq!(open(&file).unwrap(), TEXT);
        assert_eq!(pack(&file, TEXT).unwrap(), file, "the leftover of an older save stays");
        let mut t = parse(TEXT).unwrap();
        assert_eq!(t.view["HannahStats"]["AV_Buzz"]["AVATAR_LEVEL"], json!(10));
        assert_eq!(t.view["HannahStats"]["NAME"], "A \"b\"");
        t.set("/HannahStats/INV_SPARKS", json!(5000)).unwrap();
        assert!(t.set("/HannahStats/INV_SPARKS", json!(20_000_000)).is_err());
        assert!(t.view_and_editable().1.get("/HannahStats/ODD").is_none());
        let text = String::from_utf8(TEXT.to_vec()).unwrap().replace("437.0\r", "5000.0\r");
        assert_eq!(t.to_bytes().unwrap(), text.as_bytes());
    }

    #[test]
    fn damaged_files_are_refused() {
        let file = save(TEXT, b"");
        for i in 0..file.len() {
            let _ = open(&file[..i]);
            let mut bad = file.clone();
            bad[i] ^= 0x55;
            let _ = open(&bad);
        }
        let mut bad = file.clone();
        bad[HEAD + 12] ^= 1;
        assert!(open(&bad).is_none());
        for i in 0..TEXT.len() {
            let _ = parse(&TEXT[..i]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(TEXT, b"old"), 30);
        crate::edit_fuzz::edits_hold("save", &save(TEXT, b""), 30);
    }
}
