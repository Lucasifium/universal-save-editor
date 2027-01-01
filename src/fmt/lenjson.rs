//! A JSON document written by .NET's `BinaryWriter.Write(string)`: a 7-bit encoded length
//! (one to five bytes) followed by exactly that many bytes of UTF-8 text.

/// The JSON text when `data` is a length prefix followed by a JSON object of exactly that length.
pub fn open(data: &[u8]) -> Option<(Vec<u8>, usize)> {
    let (n, i) = length(data)?;
    // The prefix is the file's first bytes; a plain text file starts with `{` (0x7b) or white space
    // and would otherwise be taken for a one-byte prefix.
    if i == 1 || n == 0 || data.len() != i + n || data.get(i) != Some(&b'{') {
        return None;
    }
    let body = &data[i..];
    serde_json::from_slice::<serde_json::Value>(body).ok()?;
    Some((body.to_vec(), i))
}

/// The length at the start, and how many bytes it takes.
fn length(data: &[u8]) -> Option<(usize, usize)> {
    let (mut n, mut shift, mut i) = (0usize, 0u32, 0usize);
    loop {
        let b = *data.get(i)?;
        i += 1;
        n |= ((b & 0x7f) as usize).checked_shl(shift)?;
        if b < 0x80 {
            break;
        }
        shift += 7;
        if i >= 5 {
            return None;
        }
    }
    Some((n, i))
}

/// Lost Castle's `game_save.sav`: always this long, with texts behind each other and zeros after
/// them. The first text is the JSON with the save slots.
pub const LOST_CASTLE: usize = 5 << 20;

fn first(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (n, i) = length(data)?;
    let json = data.get(i..i.checked_add(n)?)?;
    let rest = &data[i + n..];
    let used = rest.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1);
    Some((json, &rest[..used]))
}

pub fn open_first(data: &[u8]) -> Option<Vec<u8>> {
    let (json, _) = first(data)?;
    if !json.starts_with(br#"{"record":[{"gameRound":"#) {
        return None;
    }
    serde_json::from_slice::<serde_json::Value>(json).ok()?;
    Some(json.to_vec())
}

pub fn pack_first(old: &[u8], json: &[u8]) -> Result<Vec<u8>, String> {
    let (_, rest) = first(old).ok_or(problem!(CutOff))?;
    let mut out = [pack(json), rest.to_vec()].concat();
    if out.len() > old.len() {
        return Err(problem!(NoRoom, "the save has no room for this").into());
    }
    out.resize(old.len(), 0);
    Ok(out)
}

pub fn pack(json: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(json.len() + 5);
    let mut n = json.len();
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            break;
        }
        out.push(b | 0x80);
    }
    out.extend_from_slice(json);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_of_many_texts() {
        let json = br#"{"record":[{"gameRound":4,"genius":{"soul":9}}]}"#;
        let mut d = [pack(json), pack(b"next"), vec![0, 0, 7]].concat();
        d.resize(LOST_CASTLE, 0);
        assert_eq!(open_first(&d).unwrap(), json);
        assert_eq!(pack_first(&d, json).unwrap(), d);
        let more = [&json[..json.len() - 5], b"99999}}]}"].concat();
        let out = pack_first(&d, &more).unwrap();
        assert_eq!((out.len(), open_first(&out).unwrap()), (d.len(), more.clone()));
        assert!(out[more.len() + 1..].starts_with(b"\x04next\0\0\x07\0"));
        assert!(pack_first(&d, &vec![b' '; LOST_CASTLE]).is_err());
    }

    #[test]
    fn round_trip() {
        let json = format!("{{\"a\": \"{}\"}}", "x".repeat(300)).into_bytes();
        let packed = pack(&json);
        assert_eq!(packed[0] & 0x80, 0x80);
        let (back, _) = open(&packed).unwrap();
        assert_eq!(back, json);
        assert_eq!(pack(&back), packed);
        assert!(open(&json).is_none());
    }
}
