//! Warcraft II: Battle.net Edition saves (`.sav`). The name of the save, the time at 0x24,
//! "War2" and a version. Then lumber, gold and oil, each a list of 16 numbers for the 16 players,
//! at 0x1B4, 0x1F4 and 0x234. What everyone has mined, for the score at the end, is kept in the
//! same way at 0x426 (gold), 0x466 (lumber) and 0x4A6 (oil). The file has no checksum.

use super::fields::{Builder, Checksum, Kind, open_to};
use super::spans::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Warcraft II save";
/// The colours of the eight players, in the order the game keeps them.
const COLOURS: [&str; 8] = ["Red", "Blue", "Green", "Purple", "Orange", "Black", "White", "Yellow"];
const NOW: [(&str, usize); 3] = [("Gold", 0x1F4), ("Lumber", 0x1B4), ("Oil", 0x234)];
const MINED: [(&str, usize); 3] = [("Gold mined", 0x426), ("Lumber cut", 0x466), ("Oil pumped", 0x4A6)];
/// More than this is not taken for a save.
const MOST: u32 = 100_000_000;

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() < 0x8_0000 || &d[0x28..0x2C] != b"War2" || u32_at(d, 0x2C)? != 169 {
        return None;
    }
    let mut b = Builder::new(d);
    let name: String = d[..0x20].iter().take_while(|c| !c.is_ascii_control()).map(|c| char::from(*c)).collect();
    b.info(&["Name"], name);
    for (i, colour) in COLOURS.iter().enumerate() {
        for (label, at) in NOW {
            if u32_at(d, at + 4 * i)? > MOST {
                return None;
            }
            b.ranged(&["Players", colour, label], at + 4 * i, Kind::U32, 0, open_to(MOST.into()))?;
        }
        for (label, at) in MINED {
            b.info(&["Players", colour, label], u32_at(d, at + 4 * i)?);
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![0; 0x8_0000];
        d[..14].copy_from_slice(b"Mission 1 Hill");
        d[14] = 0x1A;
        d[0x28..0x30].copy_from_slice(b"War2\xA9\0\0\0");
        d[0x1F8..0x1FC].copy_from_slice(&1600u32.to_le_bytes());
        d[0x1B8..0x1BC].copy_from_slice(&300u32.to_le_bytes());
        d[0x42A..0x42E].copy_from_slice(&2600u32.to_le_bytes());
        d
    }

    #[test]
    fn changes_what_a_player_has() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Name"], "Mission 1 Hill");
        assert_eq!(doc.view["Players"]["Blue"], json!({"Gold": 1600, "Lumber": 300, "Oil": 0, "Gold mined": 2600, "Lumber cut": 0, "Oil pumped": 0}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Players/Blue/Gold", json!(50_000)).unwrap();
        doc.set("/Players/Blue/Oil", json!(7)).unwrap();
        assert!(doc.set("/Players/Blue/Oil", json!(MOST + 1)).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!((u32_at(&new, 0x1F8), u32_at(&new, 0x238), new.len()), (Some(50_000), Some(7), d.len()));
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        assert!(parse(&d[..0x7_0000]).is_none());
        d[0x2C] = 1;
        assert!(parse(&d).is_none());
    }
}
