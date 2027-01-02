//! Spider-Man: Friend or Foe saves (`SavedGame1.SFOFSaveGame`): a Windows game save header
//! (`RGMH`) with the slot's name and a description, a PNG picture, then 512 bytes with what was
//! done. No checksum.
//!
//! Each sidekick has eleven bytes for upgrades, the first of which is always set. The sidekicks
//! named here are the ones a public save has picked: the upgrades bought with each of them stand
//! at the place its number gives.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Spider-Man: Friend or Foe save";
const HEADER: usize = 0x2028;
const PICTURE_SIZE: usize = 0x14;
const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const NAME: usize = 0x28;
const LEN: usize = 512;
const UPGRADES: usize = 0x1E;
const SIDEKICK: usize = 11;
const TOKENS: usize = 0xC4;
/// Levels finished in each of the five places, five levels each.
const LEVELS: usize = 0xC8;
/// A finished game has earned a few thousand and the game's own code gives 5,000.
const MOST: i64 = OPEN;

/// Where the 512 bytes start.
fn body(d: &[u8]) -> Option<usize> {
    let title: Vec<u8> = "Spider-Man FoF\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    (d.starts_with(b"RGMH\x01\0\0\0") && u32_at(d, 8)? == HEADER && d.get(NAME..)?.starts_with(&title) && d.get(HEADER..)?.starts_with(PICTURE)).then_some(())?;
    let at = u32_at(d, PICTURE_SIZE)?.checked_add(HEADER)?;
    (at.checked_add(LEN)? == d.len() && (0..5).all(|i| u32_at(d, at + LEVELS + i * 4).is_some_and(|n| n <= 5))).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    body(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = body(d).ok_or(problem!(OtherFile, "Not a Spider-Man: Friend or Foe save, or it is damaged"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Progress", tx("Tech tokens")], at + TOKENS, Kind::U32, 0, MOST);
    for (i, place) in [tx("Tokyo"), tx("Tangaroa"), tx("Egypt"), tx("Transylvania"), tx("Nepal")].into_iter().enumerate() {
        b.info(&["Progress", "Levels", place], format!("{} / 5", u32_at(d, at + LEVELS + i * 4).unwrap_or(0)));
    }
    for (i, name) in [(0, tx("Silver Sable")), (1, tx("Prowler")), (2, tx("Black Cat")), (3, tx("Doctor Octopus")), (10, tx("Blade")), (11, tx("Venom"))] {
        for n in 1..SIDEKICK {
            b.tick(&["Sidekicks", name, &n.to_string()], at + UPGRADES + i * SIDEKICK + n, Kind::U8, 0);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PICTURE_LEN: usize = 40;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; HEADER + PICTURE_LEN + LEN];
        d[..8].copy_from_slice(b"RGMH\x01\0\0\0");
        d[8..12].copy_from_slice(&(HEADER as u32).to_le_bytes());
        d[PICTURE_SIZE..PICTURE_SIZE + 4].copy_from_slice(&(PICTURE_LEN as u32).to_le_bytes());
        for (i, c) in "Spider-Man FoF".encode_utf16().enumerate() {
            d[NAME + i * 2..NAME + i * 2 + 2].copy_from_slice(&c.to_le_bytes());
        }
        d[HEADER..HEADER + PICTURE.len()].copy_from_slice(PICTURE);
        let at = HEADER + PICTURE_LEN;
        d[at + TOKENS..at + TOKENS + 4].copy_from_slice(&1048u32.to_le_bytes());
        d[at + LEVELS] = 3;
        for i in 0..13 {
            d[at + UPGRADES + i * SIDEKICK] = 1;
        }
        d[at + UPGRADES + 3 * SIDEKICK + 1] = 1;
        d
    }

    #[test]
    fn tokens_and_upgrades_change() {
        let raw = sample();
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Progress"]["Tech tokens"], json!(1048));
        assert_eq!(doc.view["Progress"]["Levels"]["Tokyo"], json!("3 / 5"));
        assert_eq!(doc.view["Sidekicks"]["Doctor Octopus"]["1"], json!(true));
        assert_eq!(doc.view["Sidekicks"]["Blade"]["1"], json!(false));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Progress/Tech tokens", json!(5000)).unwrap();
        doc.set("/Sidekicks/Venom/10", json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        let at = HEADER + PICTURE_LEN;
        let changed: Vec<usize> = (0..raw.len()).filter(|&i| raw[i] != out[i]).map(|i| i - at).collect();
        assert_eq!(changed, [UPGRADES + 11 * SIDEKICK + 10, TOKENS, TOKENS + 1]);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn broken_files_are_refused() {
        let raw = sample();
        for n in [0, 8, HEADER, raw.len() - 1] {
            assert!(parse(&raw[..n]).is_err());
        }
        let mut huge = raw;
        huge[PICTURE_SIZE..PICTURE_SIZE + 4].fill(0xFF);
        assert!(parse(&huge).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SavedGame1.SFOFSaveGame", &sample(), 20);
    }
}
