//! Crime Boss: Rockay City saves: an Unreal save whose one value of note is a list of bytes, the
//! size unpacked and a zlib stream. Unpacked it is an Unreal text in the wide form, and that is
//! JSON, which is what the editor shows.

use super::spans::u32_at;
use super::ue_tags::{tag, Tag};
use std::io::{Read, Write};
use std::sync::Arc;

const NAME: &[u8] = b"\x19\0\0\0SaveDataCompressedBuffer\0";
/// Real careers unpack to well under a megabyte.
const MOST: u32 = 1 << 26;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    text: Arc<Vec<u8>>,
    /// Where the property starts.
    at: usize,
}

fn buffer(d: &[u8], at: usize) -> Option<Tag<'_>> {
    tag(d, at).filter(|t| t.kind == "ArrayProperty" && u32_at(d, t.at).is_some_and(|n| n as usize + 4 == t.end - t.at))
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let at = d.windows(NAME.len()).take(1 << 16).position(|w| w == NAME)?;
    let t = buffer(d, at)?;
    let size = u32_at(d, t.at + 4).filter(|n| *n <= MOST)?;
    let mut raw = vec![];
    flate2::read::ZlibDecoder::new(d.get(t.at + 8..t.end)?).take(u64::from(size) + 1).read_to_end(&mut raw).ok()?;
    let letters = (u32_at(&raw, 0)? as i32).checked_neg().filter(|n| *n > 1)? as usize;
    if raw.len() != size as usize || raw.len() - 4 != letters * 2 {
        return None;
    }
    let units: Vec<u16> = raw[4..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let text = String::from_utf16(&units).ok()?.strip_suffix('\0')?.to_string().into_bytes();
    if !text.starts_with(b"{") {
        return None;
    }
    Some((Packed { file: Arc::new(d.to_vec()), text: Arc::new(text.clone()), at }, text))
}

pub fn close(p: &Packed, text: &[u8]) -> Result<Vec<u8>, String> {
    if text == p.text.as_slice() {
        return Ok((*p.file).clone());
    }
    let d = &p.file[..];
    let t = buffer(d, p.at).ok_or("the save changed while it was open")?;
    let text = std::str::from_utf8(text).map_err(|e| e.to_string())?;
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let raw = [&(-(units.len() as i32)).to_le_bytes()[..], &units.iter().flat_map(|u| u.to_le_bytes()).collect::<Vec<_>>()].concat();
    let mut z = flate2::write::ZlibEncoder::new((raw.len() as u32).to_le_bytes().to_vec(), flate2::Compression::default());
    let packed = z.write_all(&raw).and_then(|()| z.finish()).map_err(|e| e.to_string())?;
    // The size of the property comes after its name and type, before what the list holds.
    let size_at = p.at + NAME.len() + 4 + "ArrayProperty\0".len();
    let count = packed.len() as u32;
    Ok([&d[..size_at], &(count + 4).to_le_bytes(), &d[size_at + 4..t.at], &count.to_le_bytes(), &packed, &d[t.end..]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn save(json: &str) -> Vec<u8> {
        let empty = [b"GVAS".to_vec(), vec![1; 30], NAME.to_vec(), s("ArrayProperty"), 4u32.to_le_bytes().to_vec(), vec![0; 4], s("ByteProperty"), vec![0; 5], s("None"), vec![0; 4]].concat();
        let p = Packed { file: Arc::new(empty), text: Arc::default(), at: 34 };
        close(&p, json.as_bytes()).unwrap()
    }

    #[test]
    fn opens_and_packs_again() {
        let json = r#"{"financeManagerData":{"balance":293780},"name":"Бейкер"}"#;
        let d = save(json);
        let (p, text) = open(&d).unwrap();
        assert_eq!(text, json.as_bytes());
        assert_eq!(close(&p, &text).unwrap(), d);
        let more = json.replace("293780", "1000000");
        let new = close(&p, more.as_bytes()).unwrap();
        assert_eq!(open(&new).unwrap().1, more.as_bytes());
        assert!(new.ends_with(b"\x05\0\0\0None\0\0\0\0\0"));
        assert_eq!(crate::formats::decode(&d).layers.len(), 1);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save(r#"{"a":1}"#);
        for end in 0..d.len() - 13 {
            assert!(open(&d[..end]).is_none());
        }
    }
}
