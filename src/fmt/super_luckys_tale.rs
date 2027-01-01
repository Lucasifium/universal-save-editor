//! Super Lucky's Tale and New Super Lucky's Tale `SaveFile`: a tree of named .NET values. The totals of the whole game sit
//! in the first list: 0x0C, the name with its length, 0x0A and the number as a 32-bit decimal.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const HEAD: &[u8] = b"\x07Profile\x01\0\0\0\x0CProfileStats";

/// Where the first number with this name is.
fn number(d: &[u8], name: &str) -> Option<usize> {
    let key = [&[0x0C, name.len() as u8], name.as_bytes(), &[0x0A]].concat();
    let at = memchr::memmem::find(d, &key)? + key.len();
    d.get(at..at + 4)?;
    Some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.get(8..).is_some_and(|r| r.starts_with(HEAD)) && number(d, "TotalCoins").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    for (label, name) in [("Coins", "TotalCoins"), ("Lives", "TotalLives"), ("Points", "TotalPoints"), ("Coins ever found", "LifetimeCoins")] {
        if let Some(at) = number(d, name) {
            // Larger whole numbers have no exact decimal of this size.
            b.ranged(&[label], at, Kind::F32Int, 0, 9_999_999);
        }
    }
    if b.is_empty() {
        return Err(problem!(Missing, "no coins in this save yet").into());
    }
    // Only the second game has outfits in two pieces.
    let new = memchr::memmem::find(d, b"\x0EAdventure_Head").is_some();
    let kind = if new { "New Super Lucky's Tale save" } else { "Super Lucky's Tale save" };
    Ok(b.finish(kind, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_the_first_totals() {
        let mut d = [&[1, 0, 0, 0, 0x6F, 0, 0, 0], HEAD, b"\x05\0\0\0"].concat();
        for (name, v) in [("PendingCoins", 0f32), ("TotalLives", 5.0), ("TotalCoins", 1957.0), ("TotalLives", 1.0)] {
            d.extend([&[0x0C, name.len() as u8], name.as_bytes(), &[0x0A], &v.to_le_bytes()].concat());
        }
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, serde_json::json!({"Coins": 1957, "Lives": 5}));
        doc.set("/Coins", 50_000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view, serde_json::json!({"Coins": 50_000, "Lives": 5}));
        assert_eq!(new[new.len() - 4..], 1f32.to_le_bytes());
        d.extend(b"\x0C\x0EAdventure_Head");
        assert_eq!(parse(&d).unwrap().kind_name, "New Super Lucky's Tale save");
        for end in 0..d.len() {
            let _ = looks(&d[..end]) && parse(&d[..end]).is_ok();
        }
    }
}
