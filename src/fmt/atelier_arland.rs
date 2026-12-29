//! The Atelier Arland games and Atelier Ayesha on the PS Vita (Plus) and the PlayStation 4 (DX):
//! `USR-DATA0000`... and `USR-DATA.dat`. Behind 32 bytes (the first four name the series) lie blocks
//! of a number, a length and their data. Block 3 is the Cole and block 4 the characters, one record
//! of a fixed length each. Nothing is checksummed. The order of the characters, what the values
//! mean and their limits are those of the save codes published for the PlayStation 3 games at
//! save-editor.com; the records only moved.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const TOTORI: &str = "Atelier Totori save";
pub const MERURU: &str = "Atelier Meruru save";
pub const RORONA: &str = "Atelier Rorona save";
pub const AYESHA: &str = "Atelier Ayesha save";

const ARLAND: [u8; 4] = [0x33, 0xB5, 0x32, 0x01];
const DUSK: [u8; 4] = [0x57, 0xDC, 0x32, 0x01];
const MAX_COLE: i64 = 9_999_999;

struct Game {
    kind: &'static str,
    series: [u8; 4],
    /// The length of block 4, which no two games share, and of one record.
    party: usize,
    record: usize,
    who: &'static [&'static str],
    level: usize,
    /// The most experience a save holds or a published code sets.
    experience: i64,
    stats: &'static [(&'static str, usize)],
    /// A decimal from 0 to 100; the main character has none.
    friendship: Option<usize>,
}

const GAMES: &[Game] = &[
    Game {
        kind: TOTORI,
        series: ARLAND,
        party: 0xF84,
        record: 0x18C,
        who: &["Totori", "Gino", "Mimi", "Melvia", "Marc", "Rorona", "Sterk", "Ceci", "Iksel", "Cordelia"],
        level: 4,
        experience: 9_999_999,
        stats: &[("HP", 0x18), ("MP", 0x1C), ("LP", 0x20), ("Attack", 0x24), ("Defense", 0x28), ("Speed", 0x2C)],
        friendship: Some(0x180),
    },
    Game {
        kind: MERURU,
        series: ARLAND,
        party: 0x15FC,
        record: 0x1B0,
        who: &["Meruru", "Keina", "Lias", "Totori", "Rorona", "Gio", "Esty", "Sterk", "Gino", "Mimi", "Rufus", "Hanna", "Pamela"],
        level: 4,
        experience: 999_999,
        stats: &[("HP", 0x18), ("MP", 0x1C), ("LP", 0x20), ("Attack", 0x24), ("Defense", 0x28), ("Speed", 0x2C)],
        friendship: Some(0x1A4),
    },
    Game {
        kind: RORONA,
        series: ARLAND,
        party: 0x17E0,
        record: 0x1F4,
        who: &["Rorona", "Sterk", "Cordelia", "Iksel", "Gio", "Tantris", "Lionela"],
        level: 4,
        experience: 281_636,
        stats: &[("HP", 0x18), ("MP", 0x1C), ("Attack", 0x24), ("Defense", 0x28), ("Speed", 0x2C)],
        friendship: None,
    },
    Game {
        kind: AYESHA,
        series: DUSK,
        party: 0x2910,
        record: 0x288,
        who: &["Ayesha", "Wilbell", "Regina", "Linca", "Juris", "Keithgriff", "Nio"],
        level: 8,
        experience: 999_999,
        stats: &[("HP", 0x18), ("MP", 0x1C), ("Attack", 0x20), ("Speed", 0x24), ("Defense", 0x28)],
        friendship: Some(0x280),
    },
];

/// The game, and where its Cole and its characters are.
fn locate(d: &[u8]) -> Option<(&'static Game, usize, usize)> {
    let series = d.get(..4)?;
    if !GAMES.iter().any(|g| g.series == series) {
        return None;
    }
    let mut at = 0x20;
    let mut cole = None;
    for block in 1..=4 {
        let len = u32_at(d, at + 4)? as usize;
        if u32_at(d, at)? != block || len > d.len() - at - 8 {
            return None;
        }
        let data = at + 8;
        if block == 3 {
            cole = (len == 4).then_some(data);
        }
        if block == 4 {
            let game = GAMES.iter().find(|g| g.series == series && g.party == len)?;
            return Some((game, cole?, data));
        }
        at = data + len;
    }
    None
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (game, cole, party) = locate(d)?;
    let mut b = Builder::new(d);
    b.ranged(&["Resources", "Cole"], cole, Kind::U32, 0, MAX_COLE);
    for (i, who) in game.who.iter().enumerate() {
        let at = party + i * game.record;
        b.info(&["Characters", who, "Level"], u32_at(d, at + game.level)?);
        b.ranged(&["Characters", who, "Experience"], at + game.level + 4, Kind::U32, 0, game.experience);
        for (stat, on) in game.stats {
            b.ranged(&["Characters", who, stat], at + on, Kind::U32, 0, 999);
        }
        if let Some(on) = game.friendship.filter(|_| i > 0) {
            b.ranged(&["Characters", who, "Friendship"], at + on, Kind::F32, 0, 100);
        }
    }
    Some(b.finish(game.kind, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(game: &Game) -> Vec<u8> {
        let mut d = vec![0u8; 0x20];
        d[..4].copy_from_slice(&game.series);
        for (block, len) in [(1u32, 0x40), (2, 0x10), (3, 4), (4, game.party), (5, 0x20)] {
            d.extend(block.to_le_bytes());
            d.extend((len as u32).to_le_bytes());
            d.extend(vec![0; len]);
        }
        d.extend([0; 0x40]);
        d
    }

    #[test]
    fn every_game_opens_edits_and_saves() {
        for game in GAMES {
            let d = save(game);
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (game.kind, d.clone()));
            doc.set("/Resources/Cole", MAX_COLE.into()).unwrap();
            assert!(doc.set("/Resources/Cole", (MAX_COLE + 1).into()).is_err());
            let last = format!("/Characters/{}/Defense", game.who.last().unwrap());
            doc.set(&last, 999.into()).unwrap();
            let new = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!((new.view["Resources"]["Cole"].as_i64(), new.view.pointer(&last).unwrap().as_i64()), (Some(MAX_COLE), Some(999)));
            assert!(new.view["Characters"][game.who[0]].get("Friendship").is_none());
            crate::edit_fuzz::edits_hold(game.kind, &d, 30);
        }
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save(&GAMES[0]);
        assert!(parse(&d[..0x90]).is_none());
        // One game's characters under the other series' name.
        assert!(parse(&[&DUSK[..], &d[4..]].concat()).is_none());
        assert!(parse(&[&d[..0x20], &[9], &d[0x21..]].concat()).is_none());
    }
}
