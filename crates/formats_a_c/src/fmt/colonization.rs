//! Sid Meier's Colonization saves (`COLONY00.SAV` to `COLONY09.SAV`): the header, the four
//! European nations, then a record for each colony, each unit and each nation's treasury and
//! trade. Places as described by the smcol_saves_utility project.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Colonization save";
const PLAYERS: usize = 0x9E;
const PLAYER: usize = 52;
const COLONIES: usize = PLAYERS + 4 * PLAYER + 24;
const COLONY: usize = 202;
const UNIT: usize = 28;
const NATION: usize = 316;

const DIFFICULTIES: [&str; 5] = ["Discoverer", "Explorer", "Conquistador", "Governor", "Viceroy"];
const GOODS: [&str; 16] = [
    "Food", "Sugar", "Tobacco", "Cotton", "Furs", "Lumber", "Ore", "Silver", "Horses", "Rum", "Cigars", "Cloth", "Coats", "Trade goods", "Tools", "Muskets",
];
const GOLD_MOST: i64 = OPEN;
/// The steps of a building with up to three: each keeps the ones before it.
const STEPS: [u64; 4] = [0, 1, 3, 7];
/// Buildings, from which bit their steps start, how many bits, and what the steps are called.
const BUILDINGS: [(&str, usize, u32, u32, &[&str]); 10] = [
    ("Armory", 0x84, 3, 3, &["None", "Armory", "Magazine", "Arsenal"]),
    ("Docks", 0x84, 6, 3, &["None", "Docks", "Drydock", "Shipyard"]),
    ("School", 0x84, 12, 3, &["None", "Schoolhouse", "College", "University"]),
    ("Press", 0x84, 19, 2, &["None", "Printing Press", "Newspaper"]),
    ("Cloth", 0x84, 21, 3, &["None", "Weaver's House", "Weaver's Shop", "Textile Mill"]),
    ("Cigars", 0x84, 24, 3, &["None", "Tobacconist's House", "Tobacconist's Shop", "Cigar Factory"]),
    ("Rum", 0x84, 27, 3, &["None", "Rum Distiller's House", "Rum Distillery", "Rum Factory"]),
    ("Coats", 0x88, 0, 3, &["None", "Fur Trader's House", "Fur Trading Post", "Fur Factory"]),
    ("Church", 0x88, 5, 2, &["None", "Church", "Cathedral"]),
    ("Tools", 0x88, 7, 3, &["None", "Blacksmith's House", "Blacksmith's Shop", "Iron Works"]),
];

fn word(d: &[u8], at: usize) -> usize {
    u16::from_le_bytes([d[at], d[at + 1]]).into()
}

fn text(d: &[u8]) -> String {
    d.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect()
}

/// How many colonies, and where the player's treasury record starts.
fn layout(d: &[u8]) -> Option<(usize, usize, usize)> {
    if d.len() < COLONIES || !d.starts_with(b"COLONIZE\0") {
        return None;
    }
    let (player, units, colonies) = (word(d, 0x28), word(d, 0x2C), word(d, 0x2E));
    let nations = COLONIES + COLONY * colonies + UNIT * units;
    (player < 4 && colonies < 256 && d[0x36] < 5 && d.len() > nations + 4 * NATION).then_some((player, colonies, nations + NATION * player))
}

pub fn looks(d: &[u8]) -> bool {
    layout(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (player, colonies, nation) = layout(d).ok_or(problem!(OtherFile, "This is not a Colonization save"))?;
    let int = |at: usize| i64::from(i32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")));
    let mut b = Builder::new(d);
    let who = PLAYERS + PLAYER * player;
    b.info(&["Nation", "Leader"], text(&d[who..who + 24]));
    b.info(&["Nation", "Country"], text(&d[who + 24..who + 48]));
    b.info(&["Nation", "Year"], word(d, 0x1A));
    b.named(&["Nation", "Difficulty"], 0x36, Kind::U8, &DIFFICULTIES);
    let gold = nation + 0x2A;
    b.ranged(&["Nation", "Gold"], gold, Kind::I32, int(gold).min(0), GOLD_MOST.max(int(gold)));
    b.ranged(&["Nation", "Tax rate"], nation + 1, Kind::U8, 0, 75);
    let next = word(d, nation + 0x30) as i64;
    b.ranged(&["Nation", "Crosses"], nation + 0x2E, Kind::U16, 0, next.max(word(d, nation + 0x2E) as i64));
    b.info(&["Nation", "Crosses for the next immigrant"], next);
    for (name, at) in [("Regulars", 0x6A), ("Cavalry", 0x6C), ("Men-O-War", 0x6E), ("Artillery", 0x70)] {
        b.ranged(&["King's army", name], at, Kind::U16, 0, OPEN);
    }
    for (i, good) in GOODS.iter().enumerate() {
        b.tick(&["Boycotts", good, "Boycotted"], nation + 0x20, Kind::U16, i as u32);
    }
    let mut names: Vec<String> = Vec::new();
    for c in 0..colonies {
        let at = COLONIES + COLONY * c;
        if usize::from(d[at + 0x1A]) != player {
            continue;
        }
        let mut name = text(&d[at + 2..at + 26]);
        if name.is_empty() || names.contains(&name) {
            name = format!("{name} {}", c + 1).trim_start().into();
        }
        b.info(&["Colonies", &name, "Population"], d[at + 0x1F]);
        // A colony holds 100 of each good, and 100 more for each step of its warehouse. A new
        // colonist is born at 200 food.
        let room = 100 * (i64::from(d[at + 0x95].min(2)) + 1);
        for (i, good) in GOODS.iter().enumerate() {
            let at = at + 0x9A + 2 * i;
            let now = i64::from(word(d, at) as i16);
            b.ranged(&["Colonies", &name, good], at, Kind::I16, now.min(0), now.max(if i == 0 { 200 } else { room }));
        }
        for (building, from, bit, width, steps) in BUILDINGS {
            let mut steps: Vec<(String, u64)> = steps.iter().map(|s| s.to_string()).zip(STEPS).collect();
            if building == "Docks" {
                // Only a colony by the sea can have docks, so this is for those that do.
                steps.remove(0);
            }
            let kind = if from == 0x88 { Kind::U16 } else { Kind::U32 };
            b.pick_bits(&["Buildings", &name, building], at + from, kind, bit, width, &steps);
        }
        for (building, bit) in [("Stables", 17), ("Custom House", 18)] {
            b.tick(&["Buildings", &name, building], at + 0x84, Kind::U32, bit);
        }
        names.push(name);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; COLONIES + 2 * COLONY + UNIT + 4 * NATION + 100];
        d[..9].copy_from_slice(b"COLONIZE\0");
        d[0x1A..0x1C].copy_from_slice(&1496u16.to_le_bytes());
        d[0x28] = 1;
        d[0x2C] = 1;
        d[0x2E] = 2;
        d[0x6A] = 15;
        d[PLAYERS + PLAYER..PLAYERS + PLAYER + 6].copy_from_slice(b"Leader");
        for (c, nation) in [3u8, 1].into_iter().enumerate() {
            let at = COLONIES + COLONY * c;
            d[at + 2..at + 8].copy_from_slice(b"Quebec");
            d[at + 0x1A] = nation;
            d[at + 0x1F] = 3;
            d[at + 0x84..at + 0x8A].copy_from_slice(&[0x40, 0x02, 0x20, 0x09, 0x89, 0]);
            d[at + 0x95] = 1;
            d[at + 0x9A] = 60;
        }
        let nation = COLONIES + 2 * COLONY + UNIT + NATION;
        d[nation + 0x21] = 0xC0;
        d[nation + 0x2A..nation + 0x2E].copy_from_slice(&1000u32.to_le_bytes());
        d[nation + 0x30] = 8;
        d
    }

    #[test]
    fn gold_goods_and_buildings_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Colonies").unwrap().as_object().unwrap().len(), 1);
        assert_eq!(doc.view.pointer("/Buildings/Quebec/Docks").unwrap(), "Docks");
        assert_eq!(doc.view.pointer("/Buildings/Quebec/Tools").unwrap(), "Blacksmith's House");
        assert_eq!(doc.view.pointer("/Boycotts/Muskets/Boycotted").unwrap(), true);
        assert!(doc.set("/Colonies/Quebec/Muskets", 201.into()).is_err());
        doc.set("/Nation/Gold", 50_000.into()).unwrap();
        doc.set("/Colonies/Quebec/Muskets", 200.into()).unwrap();
        doc.set("/Buildings/Quebec/Docks", "Shipyard".into()).unwrap();
        doc.set("/Buildings/Quebec/Tools", "Iron Works".into()).unwrap();
        doc.set("/Boycotts/Muskets/Boycotted", false.into()).unwrap();
        let nation = COLONIES + 2 * COLONY + UNIT + NATION;
        let colony = COLONIES + COLONY;
        d[nation + 0x2A..nation + 0x2E].copy_from_slice(&50_000u32.to_le_bytes());
        d[nation + 0x21] = 0x40;
        d[colony + 0x9A + 30] = 200;
        d[colony + 0x84..colony + 0x8A].copy_from_slice(&[0xC0, 0x03, 0x20, 0x09, 0x89, 0x03]);
        assert_eq!(doc.to_bytes().unwrap(), d);
        d[0x28] = 4;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
