//! Bloons TD 5 profiles (`Profile.save`): `DGDATA`, a checksum as eight hex digits, then JSON
//! text with 21 to 26 added to its bytes in turn. The checksum is a CRC-32 whose shifts keep the
//! sign, taken over the plain text. The steps follow the MIT-licensed save tools in
//! reallootfury/bloons-td-5-vita (see THIRD_PARTY_NOTICES.md).

const MAGIC: &[u8] = b"DGDATA";
const HEAD: usize = 14;

fn checksum(d: &[u8]) -> u32 {
    const POLY: i32 = 0xDB71_0641_u32 as i32;
    let mut sum = 0i32;
    for b in d {
        let mut t = (sum ^ i32::from(*b)) & 0xFF;
        for _ in 0..8 {
            t = if t & 1 == 1 { (t ^ POLY) >> 1 } else { t >> 1 };
        }
        sum = t ^ ((sum >> 8) & 0xFF_FFFF);
    }
    sum as u32
}

fn shift(i: usize) -> u8 {
    21 + (i % 6) as u8
}

/// The JSON text, if the file is one of these and its checksum is right.
pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let digits = d.strip_prefix(MAGIC)?.get(..8)?;
    if !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let want = u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
    let text: Vec<u8> = d[HEAD..].iter().enumerate().map(|(i, b)| b.wrapping_sub(shift(i))).collect();
    (checksum(&text) == want).then_some(text)
}

pub fn close(text: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(format!("{:08x}", checksum(text)).bytes());
    out.extend(text.iter().enumerate().map(|(i, b)| b.wrapping_add(shift(i))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_what_it_closes() {
        let text = br#"{"Items":{"MonkeyMoney":2500}}"#;
        let d = close(text);
        assert_eq!(&d[..6], MAGIC);
        assert_eq!(open(&d).unwrap(), text);
        let mut bad = d.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(open(&bad).is_none());
        assert!(open(&d[..10]).is_none());
    }
}
