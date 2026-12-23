//! Prince of Persia: The Lost Crown: a head of 0x41A bytes that is mostly empty, then one record
//! with the sizes of a gzip stream. The stream holds the name of what was saved, its length and
//! a JSON text.

use super::spans::u32_at;
use flate2::{read::GzDecoder, Compression, GzBuilder};
use std::io::{Read, Write};
use std::sync::Arc;

const HEAD: usize = 0x432;
/// Where the head has the size of the data and of the stream.
const UNPACKED: usize = 0x422;
const PACKED: usize = 0x42A;
const MOST: u64 = 256 << 20;

/// What stands around the JSON text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrap {
    original: Arc<Vec<u8>>,
    name: Arc<Vec<u8>>,
}

pub fn unpack(d: &[u8]) -> Option<(Wrap, Vec<u8>)> {
    let size_at = |at| usize::try_from(u64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?)).ok();
    if !d.starts_with(b"wv\x19\x50") || d.get(HEAD..HEAD + 3)? != b"\x1f\x8b\x08" || size_at(PACKED)? != d.len() - HEAD {
        return None;
    }
    let mut data = vec![];
    GzDecoder::new(&d[HEAD..]).take(MOST).read_to_end(&mut data).ok()?;
    // The name with its length in front, a mark, the length of the text.
    let text = 1 + usize::from(*data.first()?) + 5;
    if size_at(UNPACKED)? != data.len() || u32_at(&data, text - 4)? as usize != data.len() - text {
        return None;
    }
    let json = data.split_off(text);
    data.truncate(text - 4);
    Some((Wrap { original: Arc::new(d.to_vec()), name: Arc::new(data) }, json))
}

pub fn pack(w: &Wrap, json: &[u8]) -> Result<Vec<u8>, String> {
    // Packed again only when something changed: another packer gives other bytes.
    if unpack(&w.original).is_some_and(|(_, same)| same == json) {
        return Ok(w.original.to_vec());
    }
    let size = u32::try_from(json.len()).map_err(|_| "This save is too large")?;
    // The game's own streams name system 10 in their head.
    let mut z = GzBuilder::new().operating_system(10).write(w.original[..HEAD].to_vec(), Compression::default());
    let data = [&w.name[..], &size.to_le_bytes(), json].concat();
    z.write_all(&data).map_err(|e| e.to_string())?;
    let mut out = z.finish().map_err(|e| e.to_string())?;
    let packed = out.len() - HEAD;
    out[UNPACKED..UNPACKED + 8].copy_from_slice(&(data.len() as u64).to_le_bytes());
    out[PACKED..PACKED + 8].copy_from_slice(&(packed as u64).to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_follow_the_text() {
        let mut head = vec![0; HEAD];
        head[..4].copy_from_slice(b"wv\x19\x50");
        head[0x41A] = 1;
        let w = Wrap { original: Arc::new(head), name: Arc::new(b"\x0fLoadSaveManager\x01".to_vec()) };
        let d = pack(&w, br#"{"m_list":[]}"#).unwrap();
        let (again, json) = unpack(&d).unwrap();
        assert_eq!(json, br#"{"m_list":[]}"#);
        assert_eq!(again.name, w.name);
        assert_eq!(pack(&again, &json).unwrap(), d);
        assert!(unpack(&d[..d.len() - 1]).is_none());
        let longer = pack(&again, br#"{"m_list":[],"m_version":12}"#).unwrap();
        assert_eq!(unpack(&longer).unwrap().1, br#"{"m_list":[],"m_version":12}"#);
    }
}
