//! The Elder Scrolls II: Daggerfall (1996), `SAVETREE.DAT`: a tree of records, each with its size,
//! its kind, its number and the number of the record it belongs to.
//!
//! Record layouts are from the save import code of Daggerfall Unity (MIT).

use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "The Elder Scrolls II: Daggerfall save";

/// Every record starts with this much about itself.
const ROOT: usize = 71;
const CHARACTER: u8 = 3;
const ITEM: u8 = 2;
const LIGHT: u8 = 7;
const BANK: u8 = 0x19;
const CONTAINER: u8 = 0x34;

const STATS: [&str; 8] = ["Strength", "Intelligence", "Willpower", "Agility", "Endurance", "Personality", "Speed", "Luck"];
const SKILLS: [&str; 35] = [
    "Medical", "Etiquette", "Streetwise", "Jumping", "Orcish", "Harpy", "Giantish", "Dragonish", "Nymph", "Daedric", "Spriggan", "Centaurian",
    "Impish", "Lockpicking", "Mercantile", "Pickpocket", "Stealth", "Swimming", "Climbing", "Backstabbing", "Dodging", "Running", "Destruction",
    "Restoration", "Illusion", "Alteration", "Thaumaturgy", "Mysticism", "Short Blade", "Long Blade", "Hand-to-Hand", "Axe", "Blunt Weapon",
    "Archery", "Critical Strike",
];
const REPUTATIONS: [&str; 5] = ["Commoners", "Merchants", "Scholars", "Nobility", "Underworld"];
const RACES: [&str; 11] =
    ["Breton", "Redguard", "Nord", "Dark Elf", "High Elf", "Wood Elf", "Khajiit", "Argonian", "Vampire", "Werewolf", "Wereboar"];
const MATERIALS: [&str; 10] = ["Iron", "Steel", "Silver", "Elven", "Dwarven", "Mithril", "Adamantium", "Ebony", "Orcish", "Daedric"];
const PLACES: [&str; 5] = ["Weapons and armor", "Magic items", "Clothing and misc.", "Ingredients", "Wagon"];
const REGIONS: [&str; 62] = [
    "Alik'r Desert", "Dragontail Mountains", "Glenpoint Foothills", "Daggerfall Bluffs", "Yeorth Burrowland", "Dwynnen", "Ravennian Forest",
    "Devilrock", "Malekna Forest", "Isle of Balfiera", "Bantha", "Dak'fron", "Islands in the Western Iliac Bay", "Tamarilyn Point",
    "Lainlyn Cliffs", "Bjoulsae River", "Wrothgarian Mountains", "Daggerfall", "Glenpoint", "Betony", "Sentinel", "Anticlere", "Lainlyn",
    "Wayrest", "Gen Tem High Rock village", "Gen Rai Hammerfell village", "Orsinium Area", "Skeffington Wood", "Hammerfell bay coast",
    "Hammerfell sea coast", "High Rock bay coast", "High Rock sea coast", "Northmoor", "Menevia", "Alcaire", "Koegria", "Bhoriane", "Kambria",
    "Phrygias", "Urvaius", "Ykalon", "Daenia", "Shalgora", "Abibon-Gora", "Kairou", "Pothago", "Myrkwasa", "Ayasofya", "Tigonus", "Kozanset",
    "Satakalaam", "Totambu", "Mournoth", "Ephesus", "Santaki", "Antiphyllos", "Bergama", "Gavaudon", "Tulune", "Glenumbra Moors",
    "Ilessan Hills", "Cybiades",
];

const ARMOR: u16 = 2;
const WEAPONS: u16 = 3;
/// What `%it` in the name of a magic item stands for, by group.
const ARMOR_NAMES: [&str; 11] = [
    "Cuirass", "Gauntlets", "Greaves", "Left pauldron", "Right pauldron", "Helm", "Boots", "Buckler", "Round shield", "Kite shield", "Tower shield",
];
const WEAPON_NAMES: [&str; 19] = [
    "Dagger", "Tanto", "Staff", "Shortsword", "Wakazashi", "Broadsword", "Saber", "Longsword", "Katana", "Claymore", "Dai-katana", "Mace",
    "Flail", "Warhammer", "Battle axe", "War axe", "Short bow", "Long bow", "Arrow",
];
const JEWELLERY: [&str; 8] = ["Amulet", "Bracer", "Ring", "Bracelet", "Mark", "Torc", "Cloth amulet", "Wand"];
const GEMS: [&str; 8] = ["Ruby", "Emerald", "Sapphire", "Diamond", "Jade", "Turquoise", "Malachite", "Amber"];

fn u16_at(d: &[u8], at: usize) -> u16 {
    d.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn i16_at(d: &[u8], at: usize) -> i16 {
    u16_at(d, at) as i16
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

struct Record {
    kind: u8,
    at: usize,
    id: u32,
    parent: u32,
    len: usize,
}

/// Every record up to the first that doesn't fit: the game leaves scraps of older saves at the end.
fn records(d: &[u8]) -> Option<Vec<Record>> {
    // 0x125 up to version 1.07, 0x126 since.
    if !matches!(u32_at(d, 0), 0x125 | 0x126) || d.len() < 200 {
        return None;
    }
    let step = |n: u32| usize::try_from(n as i32).unwrap_or(0);
    let mut at = 23usize.checked_add(step(u32_at(d, 19)))?;
    let mut out = vec![];
    while at + 4 < d.len() {
        let n = step(u32_at(d, at));
        at += 4;
        if n == 0 {
            continue;
        }
        let kind = d[at];
        let n = if kind == LIGHT { n.saturating_mul(39) } else { n };
        if n < ROOT || n > d.len() - at {
            break;
        }
        out.push(Record { kind, at, id: u32_at(d, at + 31), parent: u32_at(d, at + 39), len: n });
        at += n;
    }
    Some(out)
}

/// The one record of the player.
fn character(d: &[u8], all: &[Record]) -> Option<(usize, u32)> {
    let mut people = all.iter().filter(|r| r.kind == CHARACTER);
    let r = people.next().filter(|r| r.len >= ROOT + 0x230)?;
    let b = &d[r.at + ROOT..];
    let named = b[0] >= b' ' && b[..32].contains(&0);
    let sane = (0..8).all(|i| (0..=400).contains(&i16_at(b, 0x20 + i * 2))) && b[0x81] > 0;
    (people.next().is_none() && named && sane).then_some((r.at + ROOT, r.id))
}

pub fn looks(d: &[u8]) -> bool {
    records(d).is_some_and(|all| character(d, &all).is_some())
}

fn text(d: &[u8]) -> String {
    d.iter().take_while(|&&b| b != 0).map(|&b| super::bethesda::cp1252(b)).collect()
}

fn item_name(d: &[u8], group: u16, index: u16) -> String {
    let names: &[&str] = match group {
        ARMOR => &ARMOR_NAMES,
        WEAPONS => &WEAPON_NAMES,
        25 => &JEWELLERY,
        14 => &GEMS,
        _ => &[],
    };
    let what = names.get(usize::from(index)).copied().unwrap_or(match group {
        6 | 12 => "Clothing",
        7 => "Book",
        10 => "Religious item",
        _ => "Item",
    });
    text(&d[..32]).replace("%it", what).trim().to_string()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = records(d).ok_or(problem!(OtherFile, "This is not a Daggerfall save"))?;
    let (at, player) = character(d, &all).ok_or(problem!(NoPlayer, "This Daggerfall save has no character"))?;
    let mut b = Builder::new(d);
    let hero = &d[at..];

    b.info(&["Character", "Name"], text(&hero[..32]));
    // Vampires and werewolves keep the race they were born with further on.
    if let Some(race) = RACES.get(usize::from(hero[0x43])) {
        b.info(&["Character", "Race"], *race);
    }
    b.ranged(&["Character", "Level"], at + 0x81, Kind::U8, 1, 127);
    b.ranged(&["Character", "Gold carried"], at + 0x85, Kind::U32, 0, i32::MAX.into());
    b.ranged(&["Character", "Health"], at + 0x7C, Kind::I16, 1, i16::MAX.into());
    b.ranged(&["Character", "Maximum health"], at + 0x7E, Kind::I16, 1, i16::MAX.into());
    if i16_at(hero, 0x5C) == i16_at(hero, 0x7E) {
        b.mirror(&["Character", "Maximum health"], at + 0x5C);
    }
    b.ranged(&["Character", "Spell points"], at + 0x8D, Kind::I16, 0, i16::MAX.into());
    b.info(&["Character", "Maximum spell points"], i16_at(hero, 0x8F));

    for (i, name) in STATS.iter().enumerate() {
        // The lasting value. The one in use has the effect of spells and disease in it.
        let (lasting, now) = (0x30 + i * 2, 0x20 + i * 2);
        let drained = i64::from(i16_at(hero, lasting)) - i64::from(i16_at(hero, now));
        // The one in use must stay above 0.
        b.ranged(&["Attributes", name], at + lasting, Kind::I16, (1 + drained).clamp(1, 100), 100);
        b.mirror_less(&["Attributes", name], at + now, drained);
    }
    for (i, name) in SKILLS.iter().enumerate() {
        b.ranged(&["Skills", name], at + 0x9D + i * 6, Kind::I16, 1, 100);
    }
    for (i, name) in REPUTATIONS.iter().enumerate() {
        b.ranged(&["Reputation", name], at + 0x91 + i * 2, Kind::I16, -100, 100);
    }

    if let Some(bank) = all.iter().find(|r| r.kind == BANK && r.len >= ROOT + REGIONS.len() * 13) {
        for (i, region) in REGIONS.iter().enumerate() {
            let row = bank.at + ROOT + i * 13;
            b.ranged(&["Bank", region, "Account"], row, Kind::I32, 0, i32::MAX.into());
            let loan = u32_at(d, row + 4) as i32;
            if loan > 0 {
                b.ranged(&["Bank", region, "Loan"], row + 4, Kind::I32, 0, loan.into());
            }
        }
    }

    let places: HashMap<u32, &str> = all
        .iter()
        .filter(|r| r.kind == CONTAINER && r.parent == player)
        .filter_map(|r| Some((r.id, *PLACES.get(usize::from(u16_at(d, r.at + 27)))?)))
        .collect();
    let mut seen = vec![];
    for r in all.iter().filter(|r| r.kind == ITEM && r.len >= ROOT + 67) {
        let Some(place) = places.get(&r.parent) else { continue };
        let i = r.at + ROOT;
        let (group, index) = (u16_at(d, i + 32), u16_at(d, i + 34));
        let name = item_name(&d[i..], group, index);
        if name.is_empty() {
            continue;
        }
        let row = unique(&mut seen, &name);
        b.info(&["Items", &row, "Place"], *place);
        let material = u16_at(d, i + 54);
        let arrows = (group, index) == (WEAPONS, 18);
        let made_of = match (group, material) {
            (WEAPONS, 0..=9) if !arrows => MATERIALS.get(usize::from(material)).copied(),
            (ARMOR, 0) => Some("Leather"),
            (ARMOR, 0x100..=0x1FF) => Some("Chain"),
            (ARMOR, 0x200..=0x209) => MATERIALS.get(usize::from(material) - 0x200).copied(),
            _ => None,
        };
        if let Some(made_of) = made_of {
            b.info(&["Items", &row, "Material"], made_of);
        }
        if arrows {
            b.ranged(&["Items", &row, "Count"], i + 49, Kind::U8, 1, 255);
        }
        // A letter of credit is worth this much gold.
        if (group, index) == (27, 2) {
            b.ranged(&["Items", &row, "Gold value"], i + 36, Kind::U32, 0, i32::MAX.into());
        }
        // Books, gems and ingredients don't wear out.
        let wears = !matches!(group, 1 | 7 | 9 | 14..=22);
        let (condition, most) = (u16_at(d, i + 44), u16_at(d, i + 46));
        if wears && most > 1 && condition <= most {
            b.ranged(&["Items", &row, "Condition"], i + 44, Kind::U16, 0, most.into());
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn record(kind: u8, id: u32, parent: u32, place: u16, body: &[u8]) -> Vec<u8> {
        let mut d = vec![0; ROOT];
        d[0] = kind;
        d[27..29].copy_from_slice(&place.to_le_bytes());
        d[31..35].copy_from_slice(&id.to_le_bytes());
        d[39..43].copy_from_slice(&parent.to_le_bytes());
        d.extend(body);
        [(d.len() as u32).to_le_bytes().to_vec(), d].concat()
    }

    fn item(name: &str, group: u16, index: u16, value: u32, condition: [u16; 2], count: u8, material: u16) -> Vec<u8> {
        let mut d = vec![0; 107];
        d[..name.len()].copy_from_slice(name.as_bytes());
        for (at, v) in [(32, group), (34, index), (44, condition[0]), (46, condition[1]), (54, material)] {
            d[at..at + 2].copy_from_slice(&v.to_le_bytes());
        }
        d[36..40].copy_from_slice(&value.to_le_bytes());
        d[49] = count;
        d
    }

    /// A character with three items and a bank account, some scraps behind them.
    fn sample() -> Vec<u8> {
        let mut hero = vec![0; 706];
        hero[..6].copy_from_slice(b"Player");
        let mut put = |at: usize, v: i16| hero[at..at + 2].copy_from_slice(&v.to_le_bytes());
        for i in 0..8 {
            put(0x20 + i * 2, if i == 1 { 80 } else { 50 });
            put(0x30 + i * 2, 50);
        }
        for i in 0..35 {
            put(0x9D + i * 6, 20 + i as i16);
        }
        for (at, v) in [(0x43, 2), (0x5C, 40), (0x7C, 30), (0x7E, 40), (0x81, 3), (0x85, 250), (0x8D, 20), (0x8F, 25), (0x91, -5)] {
            put(at, v);
        }
        let mut bank = vec![0; 62 * 13];
        bank[17 * 13..17 * 13 + 8].copy_from_slice(&[0xE8, 3, 0, 0, 0x64, 0, 0, 0]);
        let mut d = 0x126u32.to_le_bytes().to_vec();
        d.extend([0; 15]);
        d.extend(6u32.to_le_bytes());
        d.extend([1; 6]);
        d.extend(record(CHARACTER, 0x1000, 0, 0, &hero));
        d.extend([0; 4]);
        d.extend(record(CONTAINER, 0x1001, 0x1000, 0, &[]));
        d.extend(record(CONTAINER, 0x1002, 0x1000, 4, &[]));
        d.extend(record(CONTAINER, 0x1003, 0x9999, 0, &[]));
        d.extend(record(ITEM, 0x1004, 0x1001, 0, &item("%it of Lightning", 3, 7, 90, [700, 800], 0, 3)));
        d.extend(record(ITEM, 0x1005, 0x1001, 0, &item("Arrow", 3, 18, 2, [0, 1], 60, 0)));
        d.extend(record(ITEM, 0x1006, 0x1002, 0, &item("Letter of Credit", 27, 2, 5000, [1, 1], 0, 0)));
        d.extend(record(ITEM, 0x1007, 0x1003, 0, &item("Ruby", 14, 0, 5, [1, 1], 0, 0)));
        d.extend(record(BANK, 0x1008, 0x1000, 0, &bank));
        d.extend([0xFF, 0xFF, 0xFF, 0x7F, 1, 2, 3, 4]);
        d
    }

    #[test]
    fn values_read_and_write_back() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/Character/Race").and_then(Value::as_str), Some("Nord"));
        assert_eq!(t.view.pointer("/Items/Longsword of Lightning/Material").and_then(Value::as_str), Some("Elven"));
        assert_eq!(t.view.pointer("/Items/Letter of Credit/Place").and_then(Value::as_str), Some("Wagon"));
        assert!(t.view.pointer("/Items/Ruby").is_none(), "a chest somewhere else");
        let edits = [
            ("/Character/Gold carried", 250, 90_000),
            ("/Character/Maximum health", 40, 120),
            ("/Attributes/Intelligence", 50, 65),
            ("/Skills/Critical Strike", 54, 100),
            ("/Reputation/Commoners", -5, 100),
            ("/Bank/Daggerfall/Account", 1000, 2_000_000),
            ("/Bank/Daggerfall/Loan", 100, 0),
            ("/Items/Longsword of Lightning/Condition", 700, 800),
            ("/Items/Arrow/Count", 60, 200),
            ("/Items/Letter of Credit/Gold value", 5000, 10_000),
        ];
        for (path, was, new) in edits {
            assert_eq!(t.view.pointer(path), Some(&Value::from(was)), "{path}");
            t.set(path, Value::from(new)).unwrap();
        }
        assert!(t.set("/Attributes/Luck", Value::from(101)).is_err());
        let out = t.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        for (path, _, new) in edits {
            // A loan paid back is no longer listed.
            let want = (!path.ends_with("Loan")).then(|| Value::from(new));
            assert_eq!(back.view.pointer(path), want.as_ref(), "{path}");
        }
        let (at, _) = character(&out, &records(&out).unwrap()).unwrap();
        assert_eq!(i16_at(&out, at + 0x22), 95, "the spell's 30 stay on top");
        assert_eq!(i16_at(&out, at + 0x5C), 120);
    }

    #[test]
    fn other_files_stay_closed() {
        let d = sample();
        assert!(!looks(&d[..150]));
        assert!(!looks(&[0; 4000]));
        let mut other = d.clone();
        other[0] = 0x24;
        assert!(!looks(&other));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 20);
    }
}
