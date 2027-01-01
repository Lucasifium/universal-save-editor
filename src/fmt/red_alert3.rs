//! Command & Conquer: Red Alert 3 campaign saves (`.RA3Campaign`): a title and a picture, then
//! chunks with their names. The one for the players holds everyone's credits, and a count above
//! zero earlier in the same record marks the person playing.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Command & Conquer: Red Alert 3 save";
const MAGIC: &[u8] = b"RGMH";
const TITLE: &str = "Command & Conquer Red Alert 3";
const TITLE_AT: usize = 0x28;
const HEADER: usize = 0x2028;
const BODY: &[u8] = b"ALAE2STR";
const PLAYERS: &[u8] = b"\x0DCHUNK_PlayersKOLB";
/// What stands before a side's credits, and what follows them.
const BEFORE: &[u8] = b"\x88\x13\0\0\0\x01";
const AFTER: &[u8] = b"\0\0\0\0\x3F\x42\x0F\0";
/// How far before `BEFORE` the count stands that tells the player from the other sides.
const OWN: usize = 24;
const MOST: i64 = OPEN;

pub fn looks(d: &[u8]) -> bool {
    let title: Vec<u8> = TITLE.encode_utf16().flat_map(u16::to_le_bytes).collect();
    d.starts_with(MAGIC) && d.get(TITLE_AT..TITLE_AT + title.len()) == Some(&title) && body(d).is_some()
}

/// Where the chunks start, after the picture.
fn body(d: &[u8]) -> Option<usize> {
    let at = HEADER.checked_add(u32_at(d, 0x14)? as usize)?;
    (d.get(at..at.checked_add(BODY.len())?)? == BODY).then_some(at)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let from = body(d).ok_or(problem!(Missing, "no game state"))?;
    let chunk = from + memchr::memmem::find(&d[from..], PLAYERS).ok_or(problem!(NoPlayer, "no players"))? + PLAYERS.len();
    let end = u32_at(d, chunk).map(|n| n as usize).filter(|n| (chunk..=d.len()).contains(n)).ok_or(problem!(CutOff))?;
    let mut sides: Vec<(bool, usize)> = vec![];
    for at in memchr::memmem::find_iter(&d[chunk..end], BEFORE).map(|at| at + chunk) {
        let credits = at + BEFORE.len();
        if d.get(credits + 4..credits + 4 + AFTER.len()) == Some(AFTER) && at >= chunk + OWN {
            sides.push((u32_at(d, at - OWN).is_some_and(|n| (n as i32) > 0), credits));
        }
    }
    if sides.iter().filter(|s| s.0).count() != 1 {
        return Err(problem!(Missing, "no sides").into());
    }
    let mut b = Builder::new(d);
    sides.sort_by_key(|s| !s.0);
    for (i, (own, at)) in sides.into_iter().enumerate() {
        let row = if own { "You".to_owned() } else { format!("Side {}", i + 1) };
        b.ranged(&["Sides", &row, "Credits"], at, Kind::U32, 0, MOST);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn side(own: i32, credits: u32) -> Vec<u8> {
        let mut d = vec![4, 0, 1, 0x32, 0, 0, 0];
        d.extend(own.to_le_bytes());
        d.resize(31, 0);
        d.extend(BEFORE);
        d.extend(credits.to_le_bytes());
        d.extend(AFTER);
        d.extend([6; 100]);
        d
    }

    fn save(sides: &[Vec<u8>]) -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.resize(HEADER, 0);
        d[0x14] = 20;
        for (i, c) in TITLE.encode_utf16().enumerate() {
            d[TITLE_AT + 2 * i..TITLE_AT + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
        }
        d.extend([1; 20]);
        d.extend(BODY);
        d.extend(PLAYERS);
        let sides = sides.concat();
        d.extend((d.len() as u32 + 4 + sides.len() as u32).to_le_bytes());
        d.extend(sides);
        d.extend(b"\x06SG_EOF");
        d
    }

    #[test]
    fn changes_credits() {
        let d = save(&[side(0, 10_000), side(13, 15_433), side(-4, 0)]);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
        assert_eq!(doc.view["Sides"], json!({"You": {"Credits": 15_433}, "Side 2": {"Credits": 10_000}, "Side 3": {"Credits": 0}}));
        doc.set("/Sides/You/Credits", json!(500_000)).unwrap();
        assert!(doc.set("/Sides/You/Credits", json!(5_000_000_000i64)).is_err());
        assert_eq!(doc.to_bytes().unwrap(), save(&[side(0, 10_000), side(13, 500_000), side(-4, 0)]));
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(parse(&save(&[side(0, 10_000)])).is_err());
        let d = save(&[side(3, 10_000)]);
        for n in 0..d.len() - 10 {
            assert!(!looks(&d[..n]) || parse(&d[..n]).is_err(), "{n}");
        }
    }
}
