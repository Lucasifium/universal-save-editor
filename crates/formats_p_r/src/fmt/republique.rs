//! République player saves (`UserSlot<n>_Player.save`): an Easy Save file with one Base64 text, a
//! UnitySerializer stream: "SerV10", the class names, the member names, then the objects. A plain
//! member is its number in the list of names, `FF FF` and the value. The number is changed in
//! place, so the text keeps its length.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::ops::Range;

pub const KIND: &str = "République save";
/// `\x06SerV10\0` as Base64, up to the last whole letter.
const START: &[u8] = b"BlNlclYxMA";
const MOST: i64 = OPEN;

fn text(d: &[u8]) -> Option<Range<usize>> {
    let from = super::find_bytes(d.get(..64.min(d.len()))?, START)?;
    let len = d[from..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=')).count();
    Some(from..from + len)
}

/// A list of texts, each with its length in front.
fn names<'a>(d: &'a [u8], at: &mut usize) -> Option<Vec<&'a str>> {
    let n = u32_at(d, *at)? as usize;
    *at += 4;
    let mut out = vec![];
    for _ in 0..n {
        let len = usize::from(*d.get(*at)?);
        // Longer names would take a second byte for the length.
        let name = d.get(*at + 1..*at + 1 + len).filter(|_| len < 0x80)?;
        out.push(std::str::from_utf8(name).ok()?);
        *at += 1 + len;
    }
    Some(out)
}

fn put(file: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(at) = text(file) else { return vec![] };
    [&file[..at.start], STANDARD.encode(inner).as_bytes(), &file[at.end..]].concat()
}

pub fn parse(file: &[u8]) -> Option<TreeDoc> {
    if file.first() != Some(&b'~') {
        return None;
    }
    let d = STANDARD.decode(&file[text(file)?]).ok()?;
    let mut at = 8;
    if !names(&d, &mut at)?.contains(&"PlayerSaveData") {
        return None;
    }
    let members = names(&d, &mut at)?;
    let number = |name: &str| {
        let i = u16::try_from(members.iter().position(|m| *m == name)?).ok()?.to_le_bytes();
        Some([i[0], i[1], 0xFF, 0xFF])
    };
    // The three members are written one after the other.
    let (level, money, battery) = (number("_hackerLevel")?, number("_currency")?, number("_batteryPower")?);
    let mut places = memchr::memmem::find_iter(&d[at..], &level).map(|i| at + i).filter(|i| d.get(i + 8..i + 12) == Some(&money[..]) && d.get(i + 16..i + 20) == Some(&battery[..]));
    let place = places.next()?;
    if places.next().is_some() {
        return None;
    }
    let mut b = Builder::new(&d);
    b.ranged(&["Currency"], place + 12, Kind::I32, 0, MOST)?;
    b.info(&["Hacker level"], u32_at(&d, place + 4)?);
    b.inside(file, put);
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let list = |names: &[&str]| {
            let mut d = (names.len() as u32).to_le_bytes().to_vec();
            for n in names {
                d.push(n.len() as u8);
                d.extend(n.as_bytes());
            }
            d
        };
        let mut s = b"\x06SerV10\0".to_vec();
        s.extend(list(&["PlayerSaveData", "WeaponItem"]));
        s.extend(list(&["_items", "_hackerLevel", "_currency", "_batteryPower"]));
        s.extend([0, 0, 0xFF, 0xFF, 1, 0, 0xFF, 0xFF, 9, 0, 0, 0]);
        s.extend([1, 0, 0xFF, 0xFF, 4, 0, 0, 0, 2, 0, 0xFF, 0xFF, 100, 0, 0, 0, 3, 0, 0xFF, 0xFF, 0, 0, 0x80, 0x3F]);
        [&b"~\0\x10\0\0\0\xFF\xEE\xF1\xE9\xFD\xE8\x01"[..], STANDARD.encode(s).as_bytes(), b"{"].concat()
    }

    #[test]
    fn changes_the_currency() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view, json!({"Currency": 100, "Hacker level": 4}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Currency", json!(25_000)).unwrap();
        assert!(doc.set("/Currency", json!(5_000_000_000i64)).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.len(), d.len());
        assert_eq!(parse(&new).unwrap().view["Currency"], json!(25_000));
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save();
        assert!(parse(&d[1..]).is_none());
        assert!(parse(&d[..80]).is_none());
    }
}
