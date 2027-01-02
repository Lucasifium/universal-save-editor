//! Sid Meier's Pirates! saves (`*.pirates_savegame`): a title line, five numbers and 128 place names,
//! then fixed tables (the player, 128 ships, places, the log, maps). There is no checksum.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Sid Meier's Pirates! save";
const PLACES: usize = 128;
const SHIP: usize = 1116;
const SHIPS: usize = 57 * 4;
/// The place records come after the ships and a second table of the same size.
const PLACE: usize = SHIPS + 2 * PLACES * SHIP;
/// The year the career began, near the end of the tables, and where the ship names follow.
const START_YEAR: usize = 887_276;
const TABLES: usize = 1_024_994;
const MOST_GOLD: i64 = OPEN;
/// Only the first 44 places are cities with a governor.
const CITIES: usize = 44;

const NATIONS: [&str; 4] = ["Spain", "England", "France", "Netherlands"];
const FLAGS: [&str; 8] = ["Spain", "England", "France", "Netherlands", "Pirates", "Indians", "Jesuits", "Settlers"];
const DIFFICULTIES: [&str; 5] = ["Apprentice", "Journeyman", "Adventurer", "Rogue", "Swashbuckler"];
#[rustfmt::skip]
const RANKS: [&str; 10] = ["No rank", "Letter of Marque", "Captain", "Major", "Colonel", "Admiral", "Baron", "Count", "Marquis", "Duke"];
#[rustfmt::skip]
const SPECIALISTS: [&str; 8] = ["Carpenter", "Sailmaker", "Cooper", "Gunner", "Surgeon", "Navigator", "Quartermaster", "Cook"];
#[rustfmt::skip]
const UPGRADES: [&str; 8] = ["Copper plating", "Cotton sails", "Triple hammocks", "Iron scantlings", "Chain shot", "Grape shot", "Fine grain powder", "Bronze cannon"];
#[rustfmt::skip]
const SHIP_TYPES: [&str; 27] = [
    "War Canoe", "Sloop", "Brigantine", "Coastal Barque", "Fluyt", "Merchantman", "Frigate", "Fast Galleon", "Trade Galleon",
    "Pinnace", "Sloop of War", "Brig", "Barque", "Large Fluyt", "Large Merchantman", "Large Frigate", "War Galleon", "Royal Galleon",
    "Mail Runner", "Royal Sloop", "Brig of War", "Ocean Barque", "West Indiaman", "East Indiaman", "Ship of the Line", "Flag Galleon", "Treasure Galleon",
];

fn int(d: &[u8], at: usize) -> i64 {
    d.get(at..at + 4).map_or(-1, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]).into())
}

fn short(d: &[u8], at: usize) -> i64 {
    d.get(at..at + 2).map_or(-1, |b| i16::from_le_bytes([b[0], b[1]]).into())
}

/// The text at `at` and where the next value starts.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = usize::try_from(int(d, at)).ok().filter(|n| *n < 256)?;
    let s = d.get(at + 4..at + 4 + n)?;
    Some((s.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect(), at + 4 + n))
}

struct Layout {
    title: String,
    difficulty: usize,
    places: Vec<String>,
    /// Start of the player's record; every table is counted from here.
    base: usize,
}

fn layout(d: &[u8]) -> Option<Layout> {
    let (title, at) = text(d, 0)?;
    if title.matches('|').count() != 3 {
        return None;
    }
    let mut p = at + 20;
    let mut places = Vec::with_capacity(PLACES);
    for _ in 0..PLACES {
        let (name, next) = text(d, p)?;
        places.push(name);
        p = next + 8;
    }
    let fits = d.len() >= p + TABLES && (1500..1800).contains(&int(d, p + START_YEAR));
    fits.then_some(Layout { title, difficulty: at + 12, places, base: p })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > TABLES && layout(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Layout { title, difficulty, places, base } = layout(d).ok_or(problem!(OtherFile, "not a Sid Meier's Pirates! save"))?;
    let mut b = Builder::new(d);
    let personal = |i: usize| base + 4 * i;

    let parts: Vec<&str> = title.split('|').collect();
    for (shown, part) in [("Name", parts[0]), ("Place", parts[2]), ("Date", parts[3])] {
        b.info(&["Captain", shown], part);
    }
    b.named(&["Captain", "Difficulty"], difficulty, Kind::I32, &DIFFICULTIES);
    let gold = personal(20);
    b.ranged(&["Captain", "Gold"], gold, Kind::I32, 0, MOST_GOLD.max(int(d, gold)));
    // Mutiny grows with the months at sea, so they only go down.
    let months = personal(45) + 2;
    b.ranged(&["Captain", "Months at sea"], months, Kind::I16, 0, short(d, months).max(0));
    b.info(&["Captain", "Crew"], int(d, personal(19)));
    b.info(&["Captain", "Relatives found"], short(d, personal(46)));
    b.info(&["Captain", "Lost cities found"], short(d, personal(46) + 2));
    for (i, shown) in ["Food", "Luxuries", "Goods", "Spice", "Sugar", "Cannon"].iter().enumerate() {
        b.info(&["Cargo", shown], int(d, personal(21 + i)));
    }
    for (i, nation) in NATIONS.iter().enumerate() {
        b.named(&["Nations", nation, "Rank"], personal(9) + 2 * i, Kind::I16, &RANKS);
    }
    for (bit, name) in SPECIALISTS.iter().enumerate() {
        b.tick(&["Specialists", name, "On board"], personal(52), Kind::U8, bit as u32);
    }

    let fleet = usize::try_from(int(d, personal(27))).unwrap_or(0).min(8);
    for i in 0..fleet {
        let at = base + SHIPS + i * SHIP;
        let Some(kind) = usize::try_from(short(d, at)).ok().and_then(|t| SHIP_TYPES.get(t)) else { continue };
        let row = format!("{}. {kind}", i + 1);
        for (shown, off) in [("Sail damage", 32), ("Hull damage", 34)] {
            b.ranged(&["Fleet", &row, shown], at + off, Kind::I16, 0, 100);
        }
        b.info(&["Fleet", &row, "Crew"], short(d, at + 38));
        b.info(&["Fleet", &row, "Cannon"], short(d, at + 40));
        for (bit, name) in UPGRADES.iter().enumerate() {
            b.tick(&["Upgrades", &row, name], at + 44, Kind::U8, bit as u32);
        }
    }

    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (i, place) in places.iter().enumerate().take(CITIES).filter(|(_, p)| !p.is_empty()) {
        let n = seen.entry(place).or_insert(0);
        *n += 1;
        let row = if *n > 1 { format!("{place} {n}") } else { place.clone() };
        let at = base + PLACE + 32 * i;
        b.info(&["Cities", &row, "Nation"], FLAGS.get(usize::from(d[at + 12])).copied().unwrap_or("-"));
        b.info(&["Cities", &row, "Population"], i64::from(d[at + 13]) * 200);
        b.info(&["Cities", &row, "Soldiers"], i64::from(d[at + 14]) * 20);
        b.info(&["Cities", &row, "Wealth"], int(d, at + 20));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let text = |out: &mut Vec<u8>, s: &str| {
            out.extend((s.len() as u32).to_le_bytes());
            out.extend(s.as_bytes());
        };
        let mut d = vec![];
        text(&mut d, "Player|(Rogue)|near Port Royale|8 June, 1679");
        for v in [259i32, 124, 100, 3, 26] {
            d.extend(v.to_le_bytes());
        }
        for i in 0..PLACES {
            text(&mut d, if i == 0 { "Antigua" } else { "" });
            d.extend([0; 8]);
        }
        let base = d.len();
        d.resize(base + TABLES + 32, 0);
        let mut put = |at: usize, v: i32| d[base + at..base + at + 4].copy_from_slice(&v.to_le_bytes());
        put(4 * 9, 4 << 16 | 5);
        put(4 * 20, 9753);
        put(4 * 27, 2);
        put(4 * 45, 5 << 16 | 1);
        put(4 * 52, 0b1111_1001);
        put(SHIPS, 16);
        put(SHIPS + 32, 24 << 16 | 52);
        put(SHIPS + 44, 0xF7);
        put(SHIPS + SHIP, 26);
        put(PLACE + 12, 0x000A_0C01);
        put(PLACE + 20, 100);
        put(START_YEAR, 1660);
        d
    }

    #[test]
    fn reads_and_writes_a_career() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Captain"]["Gold"], 9753);
        assert_eq!(doc.view["Captain"]["Months at sea"], 5);
        assert_eq!(doc.view["Captain"]["Difficulty"], "Rogue");
        assert_eq!(doc.view["Nations"]["Spain"]["Rank"], "Admiral");
        assert_eq!(doc.view["Nations"]["England"]["Rank"], "Colonel");
        assert_eq!(doc.view["Fleet"]["1. War Galleon"]["Hull damage"], 24);
        assert_eq!(doc.view["Upgrades"]["1. War Galleon"]["Iron scantlings"], false);
        assert_eq!(doc.view["Cities"]["Antigua"]["Population"], 2400);
        doc.set("/Captain/Gold", 50_000.into()).unwrap();
        doc.set("/Fleet/1. War Galleon/Hull damage", 0.into()).unwrap();
        doc.set("/Upgrades/1. War Galleon/Iron scantlings", true.into()).unwrap();
        doc.set("/Specialists/Sailmaker/On board", true.into()).unwrap();
        doc.set("/Nations/Spain/Rank", "Duke".into()).unwrap();
        assert!(doc.set("/Captain/Months at sea", 9.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let base = layout(&out).unwrap().base;
        assert_eq!(int(&out, base + 80), 50_000);
        assert_eq!(out[base + SHIPS + 44], 0xFF);
        assert_eq!(out[base + 208], 0b1111_1011);
        assert_eq!(out[base + 36], 9);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 6);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for cut in [0, 3, 40, 60, 700, d.len() / 2, d.len() - 40] {
            assert!(!looks(&d[..cut]));
            assert!(parse(&d[..cut]).is_err());
        }
        for at in (0..4000).step_by(7) {
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            if looks(&bad) {
                let _ = parse(&bad);
            }
        }
    }

    #[test]
    #[ignore = "reads public saves named in PIRATES_SAVES"]
    fn real_saves() {
        for p in std::env::var("PIRATES_SAVES").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let d = std::fs::read(p).unwrap();
            let doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            println!("{} {} {}", doc.view["Captain"], doc.view["Nations"], doc.view["Fleet"]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
