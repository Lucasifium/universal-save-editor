//! Caveblazers saves (`savegame.sav`, `gamestats.sav`): the hexadecimal text of a GameMaker map in
//! Base64, with one more digit at the start, after the eleventh letter and at the end. The text
//! itself ends in an extra digit too.

use base64::{engine::general_purpose::STANDARD, Engine as _};

const FRONT: usize = 11;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"0OTIwMTAwMD") && d.len() > 32
}

/// The text, and the four digits around it: at the start, inside, at the end and after the text.
fn split(d: &[u8]) -> Option<(Vec<u8>, [u8; 4])> {
    if !looks(d) {
        return None;
    }
    let (inside, last) = (d[1 + FRONT], *d.last()?);
    let mut text = STANDARD.decode([&d[1..1 + FRONT], &d[2 + FRONT..d.len() - 1]].concat()).ok()?;
    let after = text.pop()?;
    let digits = [d[0], inside, last, after];
    (text.len() % 2 == 0 && text.iter().all(u8::is_ascii_hexdigit) && digits.iter().all(u8::is_ascii_hexdigit)).then_some((text, digits))
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    split(d).map(|(text, _)| text)
}

pub fn pack(old: &[u8], text: &[u8]) -> Result<Vec<u8>, String> {
    let (_, [first, inside, last, after]) = split(old).ok_or("the save is cut off")?;
    let new = STANDARD.encode([text, &[after]].concat()).into_bytes();
    if new.len() < FRONT {
        return Err("the save is cut off".into());
    }
    Ok([&[first], &new[..FRONT], &[inside], &new[FRONT..], &[last]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_writes_back() {
        let text = b"9201000001000000010000000500000067656D73310000000000000000000840";
        let new = STANDARD.encode([&text[..], b"0"].concat()).into_bytes();
        let d = [b"0", &new[..11], b"0", &new[11..], b"0"].concat();
        assert_eq!(open(&d).unwrap(), text);
        assert_eq!(pack(&d, text).unwrap(), d);
        assert!(open(&d[..d.len() - 2]).is_none());
        for i in 0..d.len() {
            open(&d[..i]);
        }
    }
}
