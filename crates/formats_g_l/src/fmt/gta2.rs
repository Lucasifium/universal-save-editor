//! Grand Theft Auto 2 saves (`plyslot<n>.svg` in the player folder): the names of the level's three
//! files in 24 bytes and a line feed each, then the player at fixed places. No checksum.
//!
//! The places are the ones listed for the game's saves in the GTA2 community's notes, with lives and
//! multiplier told apart by the public decompilation of the game.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Grand Theft Auto 2 save";
const NAME: usize = 25;
/// Up to the wanted level.
const PLAYER_END: usize = 0xE2;
/// The game's own score table is full of this number.
const MOST_CASH: i64 = 999_999_999;

const AMMO: [&str; 11] = [
    tx("Pistol"),
    tx("Machine gun"),
    tx("Rocket launcher"),
    tx("Electro gun"),
    tx("Molotov cocktails"),
    tx("Grenades"),
    tx("Shotgun"),
    tx("Electro baton"),
    tx("Flamethrower"),
    tx("Silenced machine gun"),
    tx("Dual pistols"),
];

/// One of the level's files, such as `data\bil.gmp`.
fn is_level(d: &[u8], slot: usize, ending: &[u8]) -> bool {
    let Some((b'\n', field)) = d[slot * NAME..][..NAME].split_last() else { return false };
    let name = field.split(|&b| b == 0).next().unwrap_or(field).to_ascii_lowercase();
    name.starts_with(b"data\\") && name.ends_with(ending) && name.iter().all(u8::is_ascii_graphic)
}

pub fn looks(d: &[u8]) -> bool {
    (0x400..0x10000).contains(&d.len()) && is_level(d, 0, b".gmp") && is_level(d, 1, b".sty") && is_level(d, 2, b".scr")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) || d.len() < PLAYER_END {
        return Err(problem!(OtherFile, "Not a Grand Theft Auto 2 save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Cash"], 0x64, Kind::I32, 0, MOST_CASH);
    b.ranged(&["Player", "Lives"], 0xD4, Kind::U8, 1, 99);
    b.ranged(&["Player", "Health"], 0x6C, Kind::U8, 1, 100);
    b.ranged(&["Player", tx("Multiplier")], 0x68, Kind::U8, 1, 99);
    for (i, weapon) in AMMO.into_iter().enumerate() {
        b.ranged(&["Ammo", weapon], 0xBA + i, Kind::U8, 0, 99);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 5360];
        for (at, name) in [(0, "data\\bil.gmp"), (NAME, "data\\bil.sty"), (2 * NAME, "data\\bil.scr")] {
            d[at..at + name.len()].copy_from_slice(name.as_bytes());
            d[at + NAME - 1] = b'\n';
        }
        d[0x64..0x68].copy_from_slice(&1_655_884i32.to_le_bytes());
        d[0x68] = 5;
        d[0x6C] = 100;
        d[0xBA] = 99;
        d[0xBE] = 12;
        d[0xD4] = 7;
        d
    }

    #[test]
    fn the_player_opens_and_changes() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Player"], json!({"Cash": 1_655_884, "Lives": 7, "Health": 100, "Multiplier": 5}));
        assert_eq!((&doc.view["Ammo"]["Pistol"], &doc.view["Ammo"]["Molotov cocktails"]), (&json!(99), &json!(12)));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Ammo/Shotgun", json!(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&raw).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect::<Vec<_>>(), [0xC0]);
        assert!(doc.set("/Player/Lives", json!(100)).is_err());
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample();
        assert!(!looks(&d[..200]));
        d[NAME + 1] = b'x';
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("plyslot0.svg", &sample(), 20);
    }
}
