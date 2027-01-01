//! Red Faction (2001, `<name>.svl`): a header with the level names, the save's title and the play
//! time, then four equal blocks, one for each of the last levels. A block lists the characters in
//! its level, and the player is the one with the number -999. Records past the count of a list
//! are left over from an older save.

use super::bytes::{le16_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Red Faction save";
const HEAD: usize = 0x14658;
const LEVEL: usize = 0x18720;
const LEVELS: usize = 4;
const LEVEL_NAMES: usize = 0x0C;
const TITLE: usize = 0x8C;
/// Within a level: how many characters it holds, and the first of them.
const COUNT: usize = 0x18710;
const CHARACTERS: usize = 0x8E0;
const CHARACTER: usize = 0x218;
const PLAYER: i32 = -999;
/// Within a character. Health and armor count in eighths.
const HEALTH: usize = 8;
const ARMOR: usize = 10;
const AMMO: usize = 0x40;
/// The kind of ammunition, its place in the list and the most of it.
const AMMUNITION: [(&str, usize, i64); 13] = [
    ("Pistols", 0, 200),
    ("Assault rifle", 1, 200),
    ("Heavy machine gun", 2, 240),
    ("Shotgun", 3, 48),
    ("Sniper rifle", 4, 36),
    (tx("Control baton"), 5, 900),
    (tx("Precision rifle"), 6, 80),
    ("Rocket launcher", 7, 18),
    ("Grenades", 9, 8),
    (tx("Remote charges"), 10, 20),
    ("Flamethrower", 11, 1000),
    (tx("Rail driver"), 12, 10),
    (tx("Fusion rockets"), 13, 5),
];

pub fn looks(d: &[u8]) -> bool {
    d.len() == HEAD + LEVELS * LEVEL && d[..8] == [0x58, 0x46, 1, 0, 9, 0, 1, 0] && (1..=LEVELS as u32).contains(&le32_or_0(d, 8))
}

fn text(d: &[u8], at: usize, room: usize) -> String {
    super::bethesda::legacy_text(d[at..at + room].split(|&c| c == 0).next().unwrap_or_default())
}

/// The level the player is in, and where the player's record starts.
fn player(d: &[u8]) -> Option<(usize, usize)> {
    (0..LEVELS).find_map(|level| {
        let block = HEAD + level * LEVEL;
        let count = usize::from(d[block + COUNT]).min((COUNT - CHARACTERS) / CHARACTER);
        (0..count).map(|i| block + CHARACTERS + i * CHARACTER).find(|&at| le32_or_0(d, at) as i32 == PLAYER).map(|at| (level, at))
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Red Faction save").into());
    }
    let (level, at) = player(d).ok_or(problem!(NoPlayer, "the player is missing from this save"))?;
    let mut b = Builder::new(d);
    b.info(&["Save", "Title"], text(d, TITLE, 0x30));
    b.info(&["Save", "Level"], text(d, LEVEL_NAMES + level * 0x20, 0x20));
    b.ranged(&["Player", "Health"], at + HEALTH, Kind::PartsU16(8), 1, 100);
    b.ranged(&["Player", "Armor"], at + ARMOR, Kind::PartsU16(8), 0, 100);
    for (label, i, most) in AMMUNITION {
        let place = at + AMMO + 2 * i;
        // A kind this copy of the game lets the player carry more of keeps its amount.
        b.ranged(&["Ammunition", label], place, Kind::U16, 0, most.max(le16_or_0(d, place).into()));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::put16;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; HEAD + LEVELS * LEVEL];
        d[..12].copy_from_slice(&[0x58, 0x46, 1, 0, 9, 0, 1, 0, 2, 0, 0, 0]);
        d[LEVEL_NAMES + 0x20..][..8].copy_from_slice(b"L1S2.rfl");
        d[TITLE..TITLE + 10].copy_from_slice(b"Live Mines");
        // A record left over in the first level, the player as the second character of the next.
        for (level, i, health) in [(0, 0, 800), (1, 1, 412)] {
            let at = HEAD + level * LEVEL + CHARACTERS + i * CHARACTER;
            d[at..at + 4].copy_from_slice(&PLAYER.to_le_bytes());
            put16(&mut d, at + HEALTH, health);
            put16(&mut d, at + AMMO, 34);
        }
        d[HEAD + LEVEL + COUNT] = 2;
        d
    }

    #[test]
    fn the_living_player_is_changed() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Player/Health").and_then(serde_json::Value::as_f64), Some(51.5));
        assert_eq!(doc.view.pointer("/Save/Level"), Some(&"L1S2.rfl".into()));
        doc.set("/Player/Health", 100.into()).unwrap();
        doc.set("/Ammunition/Pistols", 200.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let at = HEAD + LEVEL + CHARACTERS + CHARACTER;
        assert_eq!((le16_or_0(&out, at + HEALTH), le16_or_0(&out, at + AMMO)), (800, 200));
        assert_eq!(out[HEAD..HEAD + LEVEL], d[HEAD..HEAD + LEVEL]);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
