//! Bookworm Adventures saves (`<world>__<name>.bwa`): a list of named values, each a u16 length
//! and the name, a u32 for the type (0 a number, 2 yes or no, others text and lists) and the
//! value. The names of the player's own values appear once.

use super::bytes::{le16_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Bookworm Adventures save";

const NUMBER: u32 = 0;
const YES_NO: u32 = 2;

/// Where the value called `name` of this type is.
fn place(d: &[u8], name: &str, kind: u32) -> Option<usize> {
    let mut want = (name.len() as u16).to_le_bytes().to_vec();
    want.extend(name.as_bytes());
    want.extend(kind.to_le_bytes());
    let at = d.windows(want.len()).position(|w| w == want)? + want.len();
    (at + if kind == NUMBER { 4 } else { 1 } <= d.len()).then_some(at)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() > 4 << 20 || !d.starts_with(b"\x09\0AllowGems\x02\0\0\0") || le16_or_0(d, 16) != 12 {
        return None;
    }
    let mut b = Builder::new(d);
    let most = le32_or_0(d, place(d, "MaxHealth", NUMBER)?);
    if !(1..=99).contains(&most) {
        return None;
    }
    b.ranged(&["Health"], place(d, "Health", NUMBER)?, Kind::I32, 1, i64::from(most))?;
    b.info(&["Most health"], most);
    for (label, name) in [("Level", "XPLevel"), ("Book", "CurrentBook"), ("Chapter", "CurrentChapter"), ("Stage", "CurrentStage")] {
        if let Some(at) = place(d, name, NUMBER) {
            b.info(&[label], le32_or_0(d, at) as i32);
        }
    }
    for (label, name) in [("Enemies defeated", "TotalKills"), ("Times defeated", "TotalDeaths"), ("Words spelled", "TotalWordsSpelled"), ("Letters used", "TotalLettersSpelled")] {
        if let Some(at) = place(d, name, NUMBER) {
            // The highest in public saves.
            b.ranged(&["Totals", label], at, Kind::I32, 0, 2574)?;
        }
    }
    for (label, name) in [("Arena", "UnlockedArena"), ("Bestiary", "UnlockedBestiary"), ("Mini-games", "UnlockedMiniGames")] {
        if let Some(at) = place(d, name, YES_NO).filter(|at| d[*at] < 2) {
            b.field(&["Unlocked", label], at, Kind::B8)?;
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![];
        let mut put = |name: &str, kind: u32, v: i32| {
            d.extend((name.len() as u16).to_le_bytes());
            d.extend(name.as_bytes());
            d.extend(kind.to_le_bytes());
            d.extend(if kind == YES_NO { vec![v as u8] } else { v.to_le_bytes().to_vec() });
        };
        put("AllowGems", YES_NO, 1);
        put("AllowGoldBar", YES_NO, 0);
        for (n, v) in [("CurrentBook", 2), ("Health", 4), ("MaxHealth", 6), ("TotalDeaths", 2), ("TotalKills", 61)] {
            put(n, NUMBER, v);
        }
        put("UnlockedBestiary", YES_NO, 0);
        put("XPLevel", NUMBER, 9);
        d
    }

    #[test]
    fn changes_health_and_totals() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Health"], &doc.view["Level"], &doc.view["Totals"]["Enemies defeated"]), (&json!(4), &json!(9), &json!(61)));
        assert!(doc.set("/Health", json!(7)).is_err());
        doc.set("/Health", json!(6)).unwrap();
        doc.set("/Unlocked/Bestiary", json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&out).unwrap().view["Unlocked"]["Bestiary"], json!(true));
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&save()[..60]).is_none());
        assert!(parse(&save()[1..]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
