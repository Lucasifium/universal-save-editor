//! Heroes of Might and Magic II, the original game and its expansion (`.GM1`, `.GMC`, `.GX1`,
//! `.GXC`).
//!
//! The game writes its memory out piece by piece, everything little-endian and without a checksum:
//! the map's size and header, the names of the players, the campaign when there is one, then 6
//! players, 54 heroes and 72 castles of fixed size. A save of the expansion starts with four bytes
//! of 0xFF, and its heroes are 14 bytes longer. After the castles come the mines, boats and events,
//! and then a list of map records that starts and goes on with the number 1234.

use super::bytes::{i32_at, size_at, u16_at};
use super::fields::{unique, Builder, Checksum, Choices, Kind};
use super::heroes2::{COLORS, EXPERIENCE_MOST, LEVELS, RESOURCES, RESOURCES_MOST, SKILLS, SKILL_MOST, SPELL_POINTS_MOST};
use crate::tree::TreeDoc;

pub const KIND: &str = "Heroes of Might and Magic II save";
const PLAYER: usize = 207;
const CASTLE: usize = 100;
/// The number between the parts at the end of the file.
const SEPARATOR: usize = 1234;
/// Artifacts from here on came with the expansion.
const EXPANSION_ARTIFACTS: u64 = 87;

struct Places {
    header: usize,
    date: usize,
    players: usize,
    heroes: usize,
    hero_size: usize,
    castles: usize,
}

fn places(d: &[u8]) -> Option<Places> {
    let expansion = d.starts_with(&[0xFF; 4]);
    let start = if expansion { 4 } else { 0 };
    let side = size_at(d, start)?;
    if ![36, 72, 108, 144].contains(&side) || size_at(d, start + 4)? != side || size_at(d, start + 8)? != 0x5C {
        return None;
    }
    let header = start + 8;
    // The map's header, places and colors, month and week, six names, a part that stays empty.
    let campaign = header + 420 + 65 + 7 + 6 * 21 + 36;
    let after = match size_at(d, campaign)? {
        0 => 0,
        1 => 327,
        2 => 79,
        _ => return None,
    };
    // Counters, the file's name, who plays and who is out.
    let date = campaign + 4 + after + usize::from(expansion) + 4 + 14 + 3 + 12;
    let players = date + 6;
    let heroes = players + 6 * PLAYER + 1;
    let hero_size = if expansion { 250 } else { 236 };
    let castles = heroes + 54 * hero_size + 54;
    // Mines, artifacts of the map, boats, obelisks and the rumor of the week.
    let mut at = castles + 72 * CASTLE + 72 + 9 + 1008 + 144 + if expansion { 103 } else { 82 } + 384 + 48 + 48 + 3 + 301 + 24;
    // Rumors, events of the kingdoms and events of the map.
    for _ in 0..3 {
        at += 4 + 2 * usize::from(u16_at(d, at)?);
    }
    (size_at(d, at)? == SEPARATOR && size_at(d, at + 8)? == SEPARATOR).then_some(Places { header, date, players, heroes, hero_size, castles })
}

pub fn looks(d: &[u8]) -> bool {
    places(d).is_some()
}

fn text(d: &[u8], at: usize, len: usize) -> String {
    let raw = &d[at..at + len];
    super::bethesda::legacy_text(raw.split(|&b| b == 0).next().unwrap_or_default()).trim().to_string()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| problem!(OtherFile, "This is not a Heroes of Might and Magic II save").into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let p = places(d)?;
    let expansion = p.hero_size == 250;
    let creatures: Vec<(String, u64)> = include_str!("data/heroes2_creatures.txt").lines().zip(0..).map(|(n, i)| (n.to_string(), i)).collect();
    let creatures = Choices::new(&creatures);
    let mut artifacts = vec![("(empty)".to_string(), 0xFF)];
    // The last one of the list is only in fheroes2, which counts from 1.
    artifacts.extend(include_str!("data/heroes2_artifacts.txt").lines().filter_map(|l| {
        let (i, n) = l.split_once('\t')?;
        let i = i.parse::<u64>().ok()? - 1;
        (i < EXPANSION_ARTIFACTS || expansion && i < 103).then(|| (n.to_string(), i))
    }));
    let artifacts = Choices::new(&artifacts);
    let levels = Choices::new(&LEVELS.map(|(n, v)| (n.to_string(), v)));

    let mut b = Builder::new(d);
    b.info(&["Game", "Map"], text(d, p.header + 58, 16));
    let [day, week, month] = [0, 2, 4].map(|i| u16_at(d, p.date + i).unwrap_or_default());
    b.info(&["Game", "Date"], format!("Month {month}, week {week}, day {day}"));

    // The troops of a hero or castle: five kinds of creature, then five counts.
    let troops = |b: &mut Builder, list: &str, who: &str, at: usize| {
        for i in 0..5 {
            let count = at + 5 + i * 2;
            if creatures.has(u64::from(d[at + i])) && u16_at(d, count).is_some_and(|n| (1..0x8000).contains(&n)) {
                let slot = format!("{who}, troop {}", i + 1);
                b.pick_from(&[list, &slot, "Creature"], at + i, Kind::U8, &creatures);
                b.ranged(&[list, &slot, "Count"], count, Kind::I16, 1, i64::from(i16::MAX));
            }
        }
    };
    let (mut hero_names, mut castle_names) = (vec![], vec![]);
    for player in 0..6 {
        let at = p.players + player * PLAYER;
        let Some((color, _)) = COLORS.get(usize::from(d[at])) else { continue };
        for (i, name) in RESOURCES.iter().enumerate() {
            b.ranged(&["Kingdoms", color, name], at + 143 + i * 4, Kind::I32, 0, RESOURCES_MOST);
        }
        for &hero in d[at + 4..at + 12].iter().take(usize::from(d[at + 1])).filter(|&&h| h < 54) {
            let h = p.heroes + usize::from(hero) * p.hero_size;
            let who = unique(&mut hero_names, &format!("{} ({color})", text(d, h + 10, 13)));
            b.ranged(&["Heroes", &who, "Experience"], h + 57, Kind::I32, 0, EXPERIENCE_MOST);
            for (i, name, lo) in [(0, "Attack", 0), (1, "Defense", 0), (2, "Spell power", 1), (3, "Knowledge", 1)] {
                b.ranged(&["Heroes", &who, name], h + 63 + i, Kind::I8, lo, SKILL_MOST);
            }
            b.ranged(&["Heroes", &who, "Spell points"], h, Kind::I16, 0, SPELL_POINTS_MOST);
            for (i, name) in SKILLS.iter().enumerate() {
                // A skill that wasn't learned is 0 and has no line.
                b.pick_from(&["Skills", &format!("{who}, {name}"), "Level"], h + 116 + i, Kind::U8, &levels);
            }
            troops(&mut b, "Armies", &who, h + 101);
            for i in 0..14 {
                // The magic book and spell scrolls stay as they are.
                b.pick_from(&["Artifacts", &format!("{who}, place {}", i + 1), "Artifact"], h + 213 + i, Kind::U8, &artifacts);
            }
        }
        for &castle in d[at + 71..at + 143].iter().take(usize::from(d[at + 68])).filter(|&&c| c < 72) {
            let c = p.castles + usize::from(castle) * CASTLE;
            let who = unique(&mut castle_names, &format!("{} ({color})", text(d, c + 87, 12)));
            let built = i32_at(d, c + 24)? as u32 >> 19;
            for i in 0..6 {
                // Of a dwelling and its upgrades only the newest one has creatures for hire. The
                // upgrades of the second to the sixth follow the six; the sixth has two.
                let stages: &[usize] = [&[0][..], &[6, 1], &[7, 2], &[8, 3], &[9, 4], &[11, 10, 5]][i];
                let Some(newest) = stages.iter().find(|&&s| built >> s & 1 == 1) else { continue };
                b.ranged(&["Castles", &format!("{who}, dwelling {}", i + 1), "Creatures for hire"], c + 30 + newest * 2, Kind::I16, 0, i64::from(i16::MAX));
            }
            troops(&mut b, "Garrisons", &who, c + 8);
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A small map with one player, one hero and one castle.
    fn sample(expansion: bool, campaign: u32) -> Vec<u8> {
        let mut d = if expansion { vec![0xFF; 4] } else { vec![] };
        for v in [36u32, 36, 0x5C] {
            d.extend(v.to_le_bytes());
        }
        d.resize(d.len() + 416 + 65 + 7 + 126 + 36, 0);
        d.extend(campaign.to_le_bytes());
        d.resize(d.len() + [0, 327, 79][campaign as usize] + usize::from(expansion) + 4 + 14 + 15, 0);
        d.extend([3, 0, 2, 0, 1, 0]);
        let players = d.len();
        let size = if expansion { 250 } else { 236 };
        d.resize(players + 6 * PLAYER + 1 + 54 * size + 54 + 72 * CASTLE + 72 + 9 + 1008 + 144 + if expansion { 103 } else { 82 } + 384 + 96 + 3 + 301 + 24, 0);
        (0..6).for_each(|i| d[players + i * PLAYER] = 0xFF);
        d[players..players + 5].copy_from_slice(&[2, 1, 0, 0, 7]);
        d[players + 68] = 1;
        d[players + 71] = 4;
        d[players + 143 + 24..players + 143 + 28].copy_from_slice(&7500u32.to_le_bytes());
        let hero = players + 6 * PLAYER + 1 + 7 * size;
        d[hero] = 20;
        d[hero + 10..hero + 16].copy_from_slice(b"Jaclyn");
        d[hero + 57..hero + 59].copy_from_slice(&3550u16.to_le_bytes());
        d[hero + 63..hero + 67].copy_from_slice(&[7, 2, 1, 2]);
        d[hero + 101..hero + 106].copy_from_slice(&[0xFF, 8, 0xFF, 0xFF, 0xFF]);
        d[hero + 108] = 6;
        d[hero + 118] = 2;
        d[hero + 213..hero + 227].fill(0xFF);
        d[hero + 213..hero + 215].copy_from_slice(&[81, 51]);
        let castle = players + 6 * PLAYER + 1 + 54 * size + 54 + 4 * CASTLE;
        d[castle + 8..castle + 13].fill(0xFF);
        d[castle + 24..castle + 28].copy_from_slice(&(0b100_0100_0011u32 << 19).to_le_bytes());
        d[castle + 30 + 12] = 9;
        d[castle + 87..castle + 93].copy_from_slice(b"Alamar");
        d.extend([0, 0, 19, 0, 1, 0, 42, 0, 42, 0, 0, 0, 0, 0]);
        for v in [1234u32, 2, 1234, 1234] {
            d.extend(v.to_le_bytes());
        }
        d
    }

    #[test]
    fn values_change_in_both_kinds_of_save() {
        for (expansion, campaign) in [(false, 0), (false, 1), (true, 0), (true, 2)] {
            let d = sample(expansion, campaign);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Game"]["Date"], "Month 1, week 2, day 3");
            assert_eq!(doc.view["Kingdoms"]["Red"]["Gold"], 7500);
            let hero = &doc.view["Heroes"]["Jaclyn (Red)"];
            assert_eq!((&hero["Experience"], &hero["Attack"], &hero["Knowledge"], &hero["Spell points"]), (&json!(3550), &json!(7), &json!(2), &json!(20)));
            assert_eq!(doc.view["Skills"]["Jaclyn (Red), Logistics"]["Level"], "Advanced");
            assert_eq!(doc.view["Armies"]["Jaclyn (Red), troop 2"]["Creature"], "Champions");
            assert_eq!(doc.view["Artifacts"]["Jaclyn (Red), place 2"]["Artifact"], "Snake-Ring");
            assert!(doc.view["Artifacts"].get("Jaclyn (Red), place 1").is_none());
            assert_eq!(doc.view["Castles"]["Alamar (Red), dwelling 2"]["Creatures for hire"], 9);
            assert!(doc.view["Castles"].get("Alamar (Red), dwelling 3").is_none());
            let changes = [
                ("/Kingdoms/Red/Gold", json!(999_999)),
                ("/Heroes/Jaclyn (Red)/Spell power", json!(12)),
                ("/Skills/Jaclyn (Red), Logistics/Level", json!("Expert")),
                ("/Armies/Jaclyn (Red), troop 2/Count", json!(300)),
                ("/Artifacts/Jaclyn (Red), place 3/Artifact", json!("Golden Bow")),
                ("/Castles/Alamar (Red), dwelling 1/Creatures for hire", json!(50)),
            ];
            for (path, value) in &changes {
                doc.set(path, value.clone()).unwrap();
            }
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            for (path, value) in &changes {
                assert_eq!(again.view.pointer(path), Some(value), "{path}");
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold(KIND, &sample(false, 1), 40);
        crate::edit_fuzz::edits_hold(KIND, &sample(true, 2), 40);
    }

    #[test]
    fn cut_files_are_refused() {
        let d = sample(false, 1);
        for n in (0..d.len()).step_by(997).chain([d.len() - 5]) {
            assert!(!looks(&d[..n]));
        }
    }
}
