//! 30-in-1 Game Collection: Vol. 2 on the Nintendo Switch (`PlayerManager.bs`): every value has its
//! name in front, both texts with their length in one byte. Each minigame is a `key` with the
//! game's name, then its values up to the next key.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use super::find_bytes;
use crate::tree::TreeDoc;

pub const KIND: &str = "30-in-1 Game Collection save";
const START: &[u8] = b"AP\0\0\0\x07manager\x0DPlayerManager";
const KEY: &[u8] = b"\x03key";

/// Where the value called `name` starts.
fn value(part: &[u8], name: &str) -> Option<usize> {
    let mut text = vec![name.len() as u8];
    text.extend(name.bytes());
    Some(find_bytes(part, &text)? + text.len())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(START) {
        return None;
    }
    let mut b = Builder::new(d);
    let mut at = value(d, "minigamesData")?;
    let end = value(d, "islandsData")?.max(at);
    while let Some(key) = find_bytes(&d[at..end], KEY).map(|i| at + i + KEY.len()) {
        let name_end = key + 1 + usize::from(*d.get(key)?);
        let name = std::str::from_utf8(d.get(key + 1..name_end)?).ok()?;
        let next = d.get(name_end..end).and_then(|rest| find_bytes(rest, KEY)).map_or(end, |i| name_end + i);
        let part = d.get(name_end..next)?;
        if let (Some(stars), Some(played), Some(favourite)) = (value(part, "totalStars"), value(part, "timesPlayed"), value(part, "favourite")) {
            b.ranged(&["Minigames", name, "Stars"], name_end + stars, Kind::U32, 0, 3)?;
            b.field(&["Minigames", name, "Favorite"], name_end + favourite, Kind::B8)?;
            b.info(&["Minigames", name, "Times played"], u32_at(d, name_end + played)?);
        }
        at = next;
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = START.to_vec();
        d.extend(b"\x01\0\x0DminigamesData\x06");
        for name in ["plumber", "racer"] {
            d.extend(b"\x02\0\x03key");
            d.push(name.len() as u8);
            d.extend(name.bytes());
            d.extend(b"\x01\0\x05value\0\x0BtimesPlayed\x04\0\0\0\x01\0\x0AtotalStars\x01\0\0\0\x01\0\x09favourite\0\x01");
        }
        d.extend(b"\0\x0BislandsData\x06\x02\0\x03key\x05dwarf\x01\0\x05value\0\x0BwasUnlocked\0");
        d
    }

    #[test]
    fn changes_stars_and_favorites() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        let game = |stars: u32, favorite: bool| json!({"Stars": stars, "Favorite": favorite, "Times played": 4});
        assert_eq!(doc.view["Minigames"], json!({"plumber": game(1, false), "racer": game(1, false)}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Minigames/racer/Stars", json!(3)).unwrap();
        doc.set("/Minigames/racer/Favorite", json!(true)).unwrap();
        assert!(doc.set("/Minigames/racer/Stars", json!(4)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Minigames"], json!({"plumber": game(1, false), "racer": game(3, true)}));
    }

    #[test]
    fn a_cut_file_is_no_save() {
        let d = save();
        assert!(parse(&d[1..]).is_none());
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }
}
