//! JSON whose every character is XORed with one number from 0x80 to 0xFF (0x81 in The Messenger's
//! `SaveGame.txt`, 0x9F in Haven Park's `game.save`): the file is UTF-8 text, and each character's
//! code point is the JSON character's code point XOR that number.

fn xor(text: &str, key: u32) -> Option<String> {
    text.chars().map(|c| char::from_u32(c as u32 ^ key)).collect()
}

/// The decoded JSON text, the number and the line break bytes the file ends in, kept as they are (a plain
/// "\n", or "\r\n" in a Windows save: line breaks are not XORed), when the file is such a save.
pub fn open(data: &[u8]) -> Option<(Vec<u8>, u32, Vec<u8>)> {
    // `{` stays below 0x80, so its code point tells the number.
    let &[a @ (0xC2 | 0xC3), b @ 0x80..=0xBF, ..] = data else { return None };
    let key = (u32::from(a & 3) << 6 | u32::from(b & 0x3F)) ^ u32::from(b'{');
    let mut end = data.len();
    loop {
        if data[..end].ends_with(b"\n") || data[..end].ends_with(b"\r") {
            end -= 1;
        } else {
            break;
        }
    }
    let plain = xor(std::str::from_utf8(&data[..end]).ok()?, key)?;
    serde_json::from_str::<serde_json::Value>(&plain).ok()?;
    Some((plain.into_bytes(), key, data[end..].to_vec()))
}

pub fn pack(json: &[u8], key: u32, tail: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(json).map_err(|e| e.to_string())?;
    let mut out = xor(text, key).map(String::into_bytes).ok_or_else(|| problem!(Repack, "a character can't be written back").to_string())?;
    out.extend_from_slice(tail);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let json = "{\"a\": [1, 2], \"b\": \"é\"}".as_bytes();
        for key in [0x81, 0x9F] {
            let packed = pack(json, key, b"\n").unwrap();
            assert_eq!(open(&packed).unwrap(), (json.to_vec(), key, b"\n".to_vec()));
        }
        assert!(open(json).is_none());
        // Windows saves end in "\r\n".
        let packed = pack(json, 0x81, b"\r\n").unwrap();
        assert_eq!(open(&packed).unwrap(), (json.to_vec(), 0x81, b"\r\n".to_vec()));
    }
}
