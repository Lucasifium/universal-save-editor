//! Psychonauts (2005) saves (`SavedGame0` and up): eight zero bytes, then plain text, one value on
//! each line. The first lines name the place and the level; the rest are the game's own variables,
//! `saved.Global.arrowheads|701`. Only the text after the bar of a changed value is rewritten.
//! The player object's table keeps the same numbers again (`player.stats.arrowheads|701`); that
//! line is written with the variable.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Psychonauts save";

/// The label, the variable, the lowest value, and the highest one or the variable that caps it.
const FIELDS: [(&str, &str, i64, Cap); 11] = [
    ("Mental health", "psiHealth", 1, Cap::Of("maxHealth")),
    ("Maximum mental health", "maxHealth", 1, Cap::At(9_999)),
    ("Lives", "dartLives", 0, Cap::At(9_999)),
    ("Arrowheads", "arrowheads", 0, Cap::At(OPEN)),
    ("Psi Blast ammo", "psiBlastAmmo", 0, Cap::Of("psiBlastMaxAmmo")),
    ("Maximum Psi Blast ammo", "psiBlastMaxAmmo", 1, Cap::At(55)),
    ("Confusion ammo", "confusionAmmo", 0, Cap::Of("confusionMaxAmmo")),
    ("PSI Cards", "cardsInInv", 0, Cap::At(OPEN)),
    ("PSI Challenge Cores", "coresInInv", 0, Cap::At(OPEN)),
    ("Mental cobwebs", "websInInv", 0, Cap::At(OPEN)),
    ("Brains carried", "totalBrainsHeld", 0, Cap::Shown),
];

const SHOWN: [(&str, &str); 4] =
    [("Rank", "rank"), ("Vaults opened", "totalVaults"), ("Emotional baggage sorted", "baggageMatched"), ("Brains returned", "totalBrainsRedeemed")];

enum Cap {
    At(i64),
    Of(&'static str),
    Shown,
}

/// Where the text of a global variable's value stands. Names are on one line each.
fn value(d: &[u8], name: &str) -> Option<std::ops::Range<usize>> {
    line(d, &format!("saved.Global.{name}"))
}

/// Where the text after the bar of the line named `name` stands.
fn line(d: &[u8], name: &str) -> Option<std::ops::Range<usize>> {
    let key = format!("\n{name}|");
    let start = memchr::memmem::find(d, key.as_bytes())? + key.len();
    let end = start + memchr::memchr(b'\n', &d[start..])?;
    Some(start..end)
}

fn number(d: &[u8], name: &str) -> Option<i64> {
    std::str::from_utf8(&d[value(d, name)?]).ok()?.parse().ok()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[0; 8]) && d.get(8).is_some_and(|b| *b >= b' ') && ["rank", "arrowheads", "psiHealth", "maxHealth"].iter().all(|n| number(d, n).is_some())
}

/// The values the screen shows, in a row. A value the save lacks reads as -1.
fn gather(d: &[u8]) -> Vec<u8> {
    FIELDS.iter().flat_map(|f| (number(d, f.1).unwrap_or(-1) as i32).to_le_bytes()).collect()
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let (old, mut out) = (gather(outer), outer.to_vec());
    for ((field, a), b) in FIELDS.iter().zip(old.chunks(4)).zip(inner.chunks(4)) {
        if a != b {
            if let Some(range) = value(&out, field.1) {
                let new = i32::from_le_bytes(b.try_into().unwrap()).to_string().into_bytes();
                let stats = line(&out, &format!("player.stats.{}", field.1)).filter(|r| out[r.clone()] == out[range.clone()]);
                out.splice(range, new.clone());
                if let Some(stats) = stats {
                    // Found again: the variable's new text may have moved it.
                    let stats = line(&out, &format!("player.stats.{}", field.1)).unwrap_or(stats);
                    out.splice(stats, new);
                }
            }
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Psychonauts save").into());
    }
    let inner = gather(d);
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    let first = d[8..].split(|&c| c == b'\n').next().unwrap_or_default();
    b.info(&["Save", "Place and time"], String::from_utf8_lossy(first).into_owned());
    for (label, name) in SHOWN {
        if let Some(n) = number(d, name) {
            b.info(&["Raz", label], n);
        }
    }
    for (i, (label, name, low, cap)) in FIELDS.iter().enumerate() {
        let Some(now) = number(d, name) else { continue };
        let high = match cap {
            Cap::At(n) => Some(*n),
            Cap::Of(other) => number(d, other),
            Cap::Shown => None,
        };
        match high {
            Some(high) if now >= 0 => _ = b.ranged(&["Raz", label], 4 * i, Kind::I32, *low, high.max(now)),
            _ => b.info(&["Raz", label], now),
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "\0\0\0\0\0\0\0\0Whispering Rock - Main Lodge 01:50:24\ncagp\n-1\n-1\n-1\nscrap\n8\nTable|saved.Global\nsaved.Global.LastLevel|CAMA\n\
        saved.Global.psiHealth|14\nsaved.Global.maxHealth|16\nsaved.Global.rank|10\nsaved.Global.dartLives|5\nsaved.Global.arrowheads|70\n\
        saved.Global.arrowheadsSeen|3\nsaved.CA.MegaArrowhead2CAMA|1523.4\nsaved.Global.cardsInInv|29\n";

    #[test]
    fn values_are_text_of_any_length() {
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        assert_eq!(doc.view.pointer("/Raz/Rank").unwrap(), 10);
        assert!(doc.view.pointer("/Raz/Mental cobwebs").is_none());
        doc.set("/Raz/Arrowheads", 999.into()).unwrap();
        doc.set("/Raz/PSI Cards", 9.into()).unwrap();
        assert!(doc.set("/Raz/Mental health", 17.into()).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, SAVE.replace("arrowheads|70", "arrowheads|999").replace("cardsInInv|29", "cardsInInv|9"));
        assert!(!looks(&SAVE.as_bytes()[8..]) && !looks(&[0; 20]));
    }

    #[test]
    fn the_player_table_is_written_too() {
        let save = SAVE.replace("Table|saved.Global\n", "Table|player.stats\nplayer.stats.arrowheads|70\nTable|saved.Global\n");
        let mut doc = parse(save.as_bytes()).unwrap();
        doc.set("/Raz/Arrowheads", 999.into()).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, save.replace("arrowheads|70\n", "arrowheads|999\n"));
    }

    /// Checks real saves: `PSYCHONAUTS_SAVES` is a folder of them.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("PSYCHONAUTS_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_none()) {
            let d = std::fs::read(f.path()).unwrap();
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Raz/Arrowheads", 5.into()).unwrap();
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(again.view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
