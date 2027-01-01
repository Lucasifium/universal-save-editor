//! Warcraft II: Tides of Darkness and Beyond the Dark Portal (DOS) saves (`SAVE1.SAV`): a title,
//! "FWar2" or "GWar2", the game's version, then its memory. Gold, lumber and oil are lists of sixteen players; the cheat that hands out 10,000
//! gold with 5,000 of the others shows which list is which. No checksum.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::unreal_package::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Warcraft II DOS save";
const SIZE: usize = 383_294;
const PORTAL: &str = "Warcraft II: Beyond the Dark Portal save";
const MARK: &[u8] = b"War2";
/// The letter in front of it depends on the campaign.
const MARK_AT: usize = 0x28;
const VERSION: usize = 0x2C;
/// Who plays each side: 0 for the person at the keyboard.
const PLAYS: usize = 0x2F4;
const SIDE: usize = 0x358;
const ORCS: usize = 0x35B;
const STOCK: [(&str, usize); 3] = [(tx("Gold"), 0x1F4), (tx("Lumber"), 0x1B4), (tx("Oil"), 0x234)];

fn kind(d: &[u8]) -> Option<&'static str> {
    match d.get(VERSION)? {
        0x9F => Some(KIND),
        0xA1 => Some(PORTAL),
        _ => None,
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && matches!(d[MARK_AT - 1], b'F' | b'G') && d[MARK_AT..].starts_with(MARK) && kind(d).is_some() && d[SIDE] < 8 && d[PLAYS + usize::from(d[SIDE])] == 0 && d[ORCS] < 2
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Warcraft II save of the DOS version").into());
    }
    let mut b = Builder::new(d);
    let name: String = d[..0x20].iter().take_while(|c| **c >= b' ').map(|c| if c.is_ascii() { char::from(*c) } else { '?' }).collect();
    b.info(&["Save", "Name"], name.trim_end());
    b.info(&["Save", "Race"], if d[ORCS] == 1 { "Orcs" } else { "Humans" });
    for (name, at) in STOCK {
        let at = at + 4 * usize::from(d[SIDE]);
        let now = u32_at(d, at).map_or(0, i64::from);
        b.ranged(&["Resources", name], at, Kind::U32, 0, now.max(OPEN));
    }
    Ok(b.finish(kind(d).unwrap_or(KIND), Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..17].copy_from_slice(b"Orc Campaign: 13\x1a");
        d[MARK_AT - 1..][..6].copy_from_slice(b"FWar2\x9f");
        d[PLAYS] = 1;
        (d[SIDE], d[ORCS]) = (5, 1);
        for (i, (_, at)) in STOCK.into_iter().enumerate() {
            d[at + 20..][..4].copy_from_slice(&(1000 * (i as u32 + 1)).to_le_bytes());
        }
        d
    }

    #[test]
    fn the_players_own_stock_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Name").unwrap(), "Orc Campaign: 13");
        assert_eq!(doc.view.pointer("/Resources/Lumber").unwrap(), 2000);
        assert!(doc.set("/Resources/Gold", 5_000_000_000i64.into()).is_err());
        doc.set("/Resources/Gold", 50_000.into()).unwrap();
        doc.set("/Resources/Oil", 0.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((u32_at(&new, 0x1F4 + 20), u32_at(&new, 0x234 + 20)), (Some(50_000), Some(0)));
        assert!(d.iter().zip(&new).filter(|(a, b)| a != b).count() <= 5);
        let mut other = d;
        (other[MARK_AT - 1], other[VERSION]) = (b'G', 0xA1);
        assert_eq!(parse(&other).unwrap().kind_name, PORTAL);
        other[PLAYS + 5] = 1;
        assert!(parse(&other).is_err());
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE1.SAV", &sample(), 6);
    }
}
