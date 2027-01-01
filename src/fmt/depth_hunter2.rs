//! Depth Hunter 2 profiles (`default`, `default_0`...): `ENP2VN02`, 16 bytes, then records of
//! 76 bytes: a name in 64 bytes, 0 for a decimal or 1 for a whole number, the value and the
//! value a new profile starts with. The last four bytes are a CRC-32 of everything before them.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

const MAGIC: &[u8] = b"ENP2VN02";
const RECORD: usize = 76;

/// Where the whole number with this name is.
fn number(d: &[u8], name: &str) -> Option<usize> {
    let start = MAGIC.len() + 16;
    let i = d.get(start..)?.chunks_exact(RECORD).take_while(|r| r[0] != 0).position(|r| {
        r.strip_prefix(name.as_bytes()).is_some_and(|rest| rest[0] == 0) && r[64..68] == [1, 0, 0, 0]
    })?;
    Some(start + i * RECORD + 68)
}

/// The checksum of a profile, and where it is.
fn sum(d: &[u8]) -> Option<(usize, [u8; 4])> {
    let at = d.len().checked_sub(4)?;
    Some((at, super::crc32(&d[..at]).to_le_bytes()))
}

fn put_sum(d: &mut Vec<u8>) {
    if let Some((at, sum)) = sum(d) {
        d[at..].copy_from_slice(&sum);
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && number(d, "player_Coins").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    for (label, name) in [
        ("Coins", "player_Coins"),
        ("Gold coins", "player_GoldCoins"),
        ("Experience", "player_CurrentXP"),
        ("Fish caught", "player_NKilledFish"),
        ("Dives", "player_NDives"),
        ("Treasures found", "player_NOfTreasures"),
    ] {
        if let Some(at) = number(d, name) {
            b.ranged(&[label], at, Kind::I32, 0, OPEN);
        }
    }
    if b.is_empty() {
        return Err(problem!(Missing, "no coins in this profile").into());
    }
    let checksum = if sum(d).is_some_and(|(at, sum)| d[at..] == sum) { Checksum::Custom(put_sum) } else { Checksum::None };
    Ok(b.finish("Depth Hunter 2 profile", checksum).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_is_written_again() {
        let mut d = [MAGIC, &[0; 16]].concat();
        let mut r = b"player_Coins".to_vec();
        r.resize(64, 0);
        d.extend([&r[..], &1u32.to_le_bytes(), &7u32.to_le_bytes(), &[0; 4]].concat());
        d.extend([0; 300]);
        put_sum(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Coins", 500.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_ne!(out[out.len() - 4..], d[d.len() - 4..]);
        assert!(sum(&out).is_some_and(|(at, sum)| out[at..] == sum));
        crate::edit_fuzz::edits_hold("d", &d, 30);
    }

    #[test]
    fn edits_named_records() {
        let mut d = [MAGIC, &[0; 16]].concat();
        // Bytes of an older name stay behind a shorter one.
        for (name, kind, value) in [("Sfx\0Volume", 0u32, 1f32.to_bits()), ("player_Coins\0hreshold", 1, 153_549), ("player_CoinsX", 1, 7), ("player_CurrentXP", 1, 5)] {
            let mut r = name.as_bytes().to_vec();
            r.resize(64, 0);
            d.extend([&r[..], &kind.to_le_bytes(), &value.to_le_bytes(), &[0; 4]].concat());
        }
        d.extend([0; 300]);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, serde_json::json!({"Coins": 153_549, "Experience": 5}));
        doc.set("/Coins", 999_999.into()).unwrap();
        assert!(doc.set("/Coins", serde_json::json!(-1)).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Coins"], 999_999);
        for end in 0..d.len() {
            let _ = looks(&d[..end]) && parse(&d[..end]).is_ok();
        }
    }
}
