//! Treasure Planet: Battle at Procyon saves (`SavedGames\*.twt`): the whole world as text, one
//! `Name Type Value` a line. The campaign's victory points are on a line of their own.

use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use memchr::memmem;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Treasure Planet: Battle at Procyon save";
const START: &[u8] = b"# (c) BaRkiNg DOG studios 2002";
const POINTS: &[u8] = b"\tSinglePlayerVictoryPoints Int ";

/// Where the digits are, and the number.
fn points(d: &[u8]) -> Option<(Range<usize>, i32)> {
    let at = memmem::find(d, POINTS)? + POINTS.len();
    let len = d[at..].iter().take(12).position(|b| !b.is_ascii_digit())?;
    Some((at..at + len, std::str::from_utf8(&d[at..at + len]).ok()?.parse().ok()?))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && points(d).is_some()
}

fn write(d: &mut Vec<u8>, changed: &[(Arc<str>, String)]) -> Result<(), String> {
    for (_, n) in changed {
        let (at, _) = points(d).ok_or("the save has no victory points")?;
        d.splice(at, n.bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, n) = points(d).ok_or("not a Treasure Planet save")?;
    let mut b = Builder::new(d);
    // The highest in public saves.
    b.count(&["Victory points"], n.into(), 0, i64::from(n).max(401), "points".into());
    Ok(b.finish_with(KIND, Checksum::None, Some(write)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn victory_points_change() {
        let text = |n: &str| [START, b"\r\n00000003 Game\r\n{\r\n", POINTS, n.as_bytes(), b"\r\n\tSinglePlayerCrewList - Size Int 0\r\n}\r\n"].concat();
        let d = text("269");
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view, json!({"Victory points": 269}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Victory points", json!(40)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), text("40"));
        assert!(!looks(&text("")) && !looks(&text("99999999999")));
        crate::edit_fuzz::edits_hold("Mission 05.twt", &d, 20);
    }
}
