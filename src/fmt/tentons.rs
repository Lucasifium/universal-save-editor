//! 10tons games (Crimsonland): XML behind a header that names itself, `10TONS_SECRET`.
//!
//! The header text, a zero byte, the length of what follows and a checksum of it take up 22
//! bytes. Each byte after that has a letter of the header text and its own position taken off.

const HEAD: &[u8; 14] = b"10TONS_SECRET\0";
const BODY: usize = 22;

/// What was taken off the byte at `i`.
fn shift(i: usize) -> u8 {
    HEAD[i % 13].wrapping_add(i as u8)
}

/// Every stored byte (signed) times its position, added up.
fn sum(body: &[u8]) -> i32 {
    body.iter().enumerate().fold(0i32, |s, (i, b)| s.wrapping_add((i as i32).wrapping_mul(i32::from(*b as i8))))
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let body = d.strip_prefix(HEAD).and_then(|_| d.get(BODY..))?;
    let word = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    if word(14) as usize != body.len() || word(18) as i32 != sum(body) {
        return None;
    }
    Some(body.iter().enumerate().map(|(i, b)| b.wrapping_add(shift(i))).collect())
}

pub fn pack(plain: &[u8]) -> Result<Vec<u8>, String> {
    let body: Vec<u8> = plain.iter().enumerate().map(|(i, b)| b.wrapping_sub(shift(i))).collect();
    let len = u32::try_from(body.len()).map_err(|e| e.to_string())?;
    Ok([&HEAD[..], &len.to_le_bytes(), &sum(&body).to_le_bytes(), &body].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_and_opens() {
        let xml = b"<?xml version=\"1.0\"?>\n<root>\n\t<array id=\"STATS\">\n\t\t<node id=\"KILLS\" int=\"5\" />\n\t</array>\n</root>\n".repeat(5);
        let d = pack(&xml).unwrap();
        assert_eq!(open(&d).unwrap(), xml);
        let mut bad = d.clone();
        bad[40] ^= 1;
        assert!(open(&bad).is_none());
        assert!(open(&d[..20]).is_none() && open(b"").is_none());
    }
}
