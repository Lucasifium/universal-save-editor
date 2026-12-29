//! Aliens: Fireteam Elite saves: a JSON text with its bytes scrambled. One PC build stores every
//! byte one less than the real character; another XORs each byte with 0x42 and leaves the closing
//! brace as it is.

const XOR: u8 = 0x42;

/// The plain text, and whether the file uses the XOR form.
pub fn open(data: &[u8]) -> Option<(Vec<u8>, bool)> {
    if data.len() < 16 {
        return None;
    }
    // `{` is 0x7B, so the file starts with 0x7A, or with 0x39 in the XOR form.
    let xor = match data[0] {
        0x7A => false,
        b if b == b'{' ^ XOR && data.ends_with(b"}") => true,
        _ => return None,
    };
    let plain = if xor {
        let mut p: Vec<u8> = data.iter().map(|b| b ^ XOR).collect();
        *p.last_mut()? = b'}';
        p
    } else {
        data.iter().map(|b| b.wrapping_add(1)).collect()
    };
    let head = std::str::from_utf8(&plain[..16]).ok()?;
    if !head.trim_start_matches('{').trim_start().starts_with('"') {
        return None;
    }
    serde_json::from_slice::<serde_json::Value>(&plain).ok()?;
    Some((plain, xor))
}

pub fn pack(plain: &[u8], xor: bool) -> Vec<u8> {
    if !xor {
        return plain.iter().map(|b| b.wrapping_sub(1)).collect();
    }
    let mut out: Vec<u8> = plain.iter().map(|b| b ^ XOR).collect();
    if let (Some(last), Some(b'}')) = (out.last_mut(), plain.last()) {
        *last = b'}';
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let text: &[u8] = b"{\r\n\t\"Name\": \"character\"\r\n}";
        for xor in [false, true] {
            assert_eq!(open(&pack(text, xor)).unwrap(), (text.to_vec(), xor));
        }
    }
}
