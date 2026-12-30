//! Rise of the Triad (`ROTTGAM?.ROT`): "ROTT", the name of the save, then tagged blocks of
//! changing length. The last four bytes are a CRC-16 of all bytes before them. Blocks and the
//! order of their values follow the game's released source (GPL-2.0-or-later).

use memchr::memmem::find;

use super::super::bytes::{i32_at, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Rise of the Triad save";
/// The game leaves a player at 100 health; some items in multiplayer games go over it.
const MOST_HEALTH: i64 = 100;
const DIFFICULTIES: [&str; 4] = ["Easy", "Medium", "Hard", "Crazy"];
/// A player's record after its tag.
const PLAYER: usize = 0xD8;

fn crc16(d: &[u8]) -> u32 {
    d.iter().fold(0u16, |crc, b| (0..8).fold(crc ^ u16::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xA001 } else { c >> 1 })).into()
}

/// Where the state of the game and the player's record start.
fn blocks(d: &[u8]) -> Option<(usize, usize)> {
    if !d.starts_with(b"ROTT") || d.len() < 0x1000 {
        return None;
    }
    let game = find(d, b"GAMESTATE")? + 9;
    let player = game + find(&d[game..], b"PLAYERSTATES")? + 12;
    let fine = player + PLAYER < d.len() - 4 && i32_at(d, game + 21 * 4).is_some_and(|n| (0..4).contains(&n)) && [player, player + 4].iter().all(|at| i32_at(d, *at).is_some_and(|n| (0..=999).contains(&n)));
    fine.then_some((game, player))
}

pub fn looks(d: &[u8]) -> bool {
    blocks(d).is_some() && crc16(&d[..d.len() - 4]) == le32(d, d.len() - 4)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (game, player) = blocks(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let name = d[4..34].split(|b| *b == 0).next().unwrap_or_default();
    b.info(&["Game", tx("Save name")], String::from_utf8_lossy(name));
    b.named(&["Game", tx("Difficulty")], game + 21 * 4, Kind::U32, &DIFFICULTIES);
    // The highest in public saves.
    b.ranged(&["Game", tx("Score")], game + 24 * 4, Kind::I32, 0, 354_825);
    b.ranged(&["Player", tx("Lives")], player, Kind::I32, 0, 99);
    b.ranged(&["Player", tx("Health")], player + 4, Kind::I32, 1, MOST_HEALTH);
    b.ranged(&["Player", "Ankhs"], player + 8, Kind::I32, 0, 99);
    Ok(b.finish(KIND, Checksum::Custom(|d| {
        let end = d.len() - 4;
        let sum = crc16(&d[..end]).to_le_bytes();
        d[end..].copy_from_slice(&sum);
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"ROTT".to_vec();
        d.extend(b"Halls");
        d.resize(0x1000, 0);
        d.extend(b"GAMESTATE");
        for i in 0..40 {
            d.extend([3, 0, 2, 4500, 1].get(i - i.min(21)).filter(|_| i >= 21).copied().unwrap_or(0i32).to_le_bytes());
        }
        d.extend(b"PLAYERSTATES");
        for v in [5i32, 80, 12] {
            d.extend(v.to_le_bytes());
        }
        d.resize(d.len() + 0x200, 0);
        let sum = crc16(&d).to_le_bytes();
        d.extend(sum);
        d
    }

    #[test]
    fn player_changes() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Difficulty"], "Crazy");
        assert_eq!(doc.view["Game"]["Score"], 4500);
        doc.set("/Player/Health", 100.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(parse(&out).unwrap().view["Player"]["Health"], 100);
        let mut broken = d;
        broken[0x800] ^= 1;
        assert!(!looks(&broken));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
