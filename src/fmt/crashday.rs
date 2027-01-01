//! Crashday profiles (`savegame\<name>.sav`): chat texts, `RACELIST` with every car part, then
//! `PLAYER`, four zeros, the player's name, a zero byte, the cash and the respect points.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use memchr::memmem;

pub const KIND: &str = "Crashday profile";
/// The most a public profile holds.
const CASH_MOST: i64 = 99_999_999;
const RESPECT_MOST: i64 = 999_999;

/// Where the cash is.
fn player(d: &[u8]) -> Option<usize> {
    let list = memmem::find(d.get(..d.len().min(4096))?, b"RACELIST")?;
    let name = list + memmem::find(&d[list..], b"\0PLAYER\0\0\0\0")? + 11;
    let end = name + d[name..].iter().take(64).position(|&b| b == 0)?;
    // The cars and parts bought so far follow the two numbers.
    let bought = d.get(end + 9..)?;
    (end > name && bought.first()?.is_ascii_lowercase() && u32_at(d, end + 1)? <= CASH_MOST as u32 && u32_at(d, end + 5)? <= RESPECT_MOST as u32).then_some(end + 1)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[0; 6]) && player(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let cash = player(d).ok_or(problem!(OtherFile, "not a Crashday profile"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Cash"], cash, Kind::U32, 0, CASH_MOST);
    b.ranged(&["Respect"], cash + 4, Kind::U32, 0, RESPECT_MOST);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cash_and_respect_change() {
        let d = [&[0; 6][..], b"\x01\x01\0Good race!\0RACELIST\x01\0\0\0hunter buster.whl\0PLAYER\0\0\0\0Player\0", &1500u32.to_le_bytes(), &40u32.to_le_bytes(), b"police police.fb1\0"].concat();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view, json!({"Cash": 1500, "Respect": 40}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Cash", json!(99_999_999)).unwrap();
        doc.set("/Respect", json!(999_999)).unwrap();
        assert!(doc.set("/Respect", json!(1_000_000)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        for n in 0..d.len() {
            looks(&d[..n]);
        }
        crate::edit_fuzz::edits_hold("Player.sav", &d, 20);
    }
}
