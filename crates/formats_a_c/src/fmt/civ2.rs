//! Civilization II `.sav` and `.scn` files, from the first release to Test of Time.
//!
//! Nothing is packed. A header says which release wrote the file, and that sets how large each
//! record is. The game's settings come first, then the eight civilizations (the barbarians are
//! the first), the map, the units and the cities.
//!
//! Layout as described by Civ2-clone (GPL-3.0) and the community's hex editing guide.

use super::fields::{unique, Builder, Checksum, Kind};
use super::pharaoh::{i16_at, i32_at};
use crate::tree::TreeDoc;

pub const KIND: &str = "Civilization II save";

const TRIBES: [&str; 21] = [
    "Romans", "Babylonians", "Germans", "Egyptians", "Americans", "Greeks", "Indians", "Russians", "Zulus", "French", "Aztecs", "Chinese", "English",
    "Mongols", "Celts", "Japanese", "Vikings", "Spanish", "Persians", "Carthaginians", "Sioux",
];
const UNITS: [&str; 51] = [
    "Settlers", "Engineers", "Warriors", "Phalanx", "Archers", "Legion", "Pikemen", "Musketeers", "Fanatics", "Partisans", "Alpine Troops", "Riflemen",
    "Marines", "Paratroopers", "Mech. Inf.", "Horsemen", "Chariot", "Elephant", "Crusaders", "Knights", "Dragoons", "Cavalry", "Armor", "Catapult",
    "Cannon", "Artillery", "Howitzer", "Fighter", "Bomber", "Helicopter", "Stealth Fighter", "Stealth Bomber", "Trireme", "Caravel", "Galleon", "Frigate",
    "Ironclad", "Destroyer", "Cruiser", "AEGIS Cruiser", "Battleship", "Submarine", "Carrier", "Transport", "Cruise Missile", "Nuclear Missile", "Diplomat",
    "Spy", "Caravan", "Freight", "Explorer",
];
/// The first of these has bit 2. Bit 0 is nothing and bit 1 the palace, which a civilization has once.
const IMPROVEMENTS: [&str; 33] = [
    "Barracks", "Granary", "Temple", "Marketplace", "Library", "Courthouse", "City Walls", "Aqueduct", "Bank", "Cathedral", "University", "Mass Transit",
    "Colosseum", "Factory", "Manufacturing Plant", "SDI Defense", "Recycling Center", "Power Plant", "Hydro Plant", "Nuclear Plant", "Stock Exchange",
    "Sewer System", "Supermarket", "Superhighways", "Research Lab", "SAM Missile Battery", "Coastal Fortress", "Solar Plant", "Harbor", "Offshore Platform",
    "Airport", "Police Station", "Port Facility",
];
/// The game sets anything above 32,000 back to this.
const MOST_GOLD: i64 = 30_000;

/// Where the parts of a file are, by the release that wrote it.
struct Layout {
    release: &'static str,
    settings: usize,
    names: usize,
    civs: usize,
    civ: usize,
    map: usize,
    unit: usize,
    city: usize,
    /// Test of Time put the number of the map behind each place.
    wide: usize,
}

fn u16_at(d: &[u8], at: usize) -> usize {
    usize::from(i16_at(d, at) as u16)
}

fn layout(d: &[u8]) -> Option<Layout> {
    let old = |release, names, civs, civ, map, unit, city| Layout { release, settings: 24, names, civs, civ, map, unit, city, wide: 0 };
    Some(match d.get(10)? {
        39 => old("Civilization II", 570, 2264, 1396, 13_432, 26, 84),
        40 => old("Fantastic Worlds", 584, 2278, 1428, 13_702, 26, 84),
        44 => old("Multiplayer Gold Edition", 584, 2278, 1428, 13_702, 32, 88),
        49 | 50 => {
            let map = 29_900 + 14 * u16_at(d, 29_896);
            Layout { release: "Test of Time", settings: 664, names: 1250, civs: 2952, civ: 3348, map, unit: 40, city: 92, wide: 2 }
        }
        _ => return None,
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"CIVILIZE\0\x1A") && layout(d).is_some()
}

/// A name in a field of `size` bytes, which ends at the first zero.
fn text(d: &[u8], at: usize, size: usize) -> String {
    d.get(at..at + size).unwrap_or_default().iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    view(d).ok_or_else(|| problem!(Layout, "This Civilization II save is damaged or from a release this program doesn't know").into())
}

fn view(d: &[u8]) -> Option<TreeDoc> {
    let l = layout(d)?;
    let (turn, humans) = (u16_at(d, l.settings + 4), d.get(l.settings + 23)?);
    let (unit_count, city_count) = (u16_at(d, l.settings + 34), u16_at(d, l.settings + 36));

    // Behind the map come a small one and a block of the computer players' plans.
    let (area, small) = (u16_at(d, l.map + 4), u16_at(d, l.map + 10) * u16_at(d, l.map + 12));
    let more_maps = if l.wide > 0 { u16_at(d, l.map + 14) } else { 0 };
    if small > d.len() || more_maps > 3 || unit_count > 4096 || city_count > 1024 {
        return None;
    }
    let units = if l.wide > 0 {
        l.map + 16 + (more_maps + 1) * (13 * area + 2) + 2 * small + 10_240
    } else {
        l.map + 14 + 13 * area + 2 * small + 1024
    };
    let cities = units + unit_count * l.unit;
    let place = |at: usize| format!("{}, {}", i16_at(d, at), i16_at(d, at + 2));
    let owner = |city: usize| d[city + 8 + l.wide];
    let all_cities: Vec<usize> = (0..city_count).map(|i| cities + i * l.city).collect();
    if cities + city_count * l.city > d.len() || area == 0 || area != u16_at(d, l.map) * u16_at(d, l.map + 2) / 2 || all_cities.iter().any(|&c| owner(c) > 7) {
        return None;
    }

    let mut b = Builder::new(d);
    b.info(&["Game", "Release"], l.release);
    b.info(&["Game", "Turn"], turn as u64);
    b.info(&["Game", "Cities in the world"], city_count as u64);
    b.info(&["Game", "Units in the world"], unit_count as u64);
    let mut seen = vec![];
    for civ in 1..8 {
        let at = l.civs + civ * l.civ;
        if d[l.settings + 22] >> civ & 1 == 0 {
            continue;
        }
        let mut name = text(d, l.names + (civ - 1) * 242 + 26, 24);
        if name.trim().is_empty() {
            name = TRIBES.get(usize::from(d[at + 6])).map_or_else(|| format!("Civilization {civ}"), |n| n.to_string());
        }
        let name = unique(&mut seen, &name.replace('/', "-"));
        b.info(&["Civilizations", &name, "Played by"], if humans >> civ & 1 == 1 { "You" } else { "The computer" });
        let gold = i64::from(i32_at(d, at + 2));
        b.ranged(&["Civilizations", &name, "Gold"], at + 2, Kind::I32, gold.min(0), gold.max(MOST_GOLD));
        let science = i64::from(i16_at(d, at + 8));
        b.ranged(&["Civilizations", &name, "Research done"], at + 8, Kind::I16, science.min(0), science.max(MOST_GOLD));
        b.info(&["Civilizations", &name, "Cities"], all_cities.iter().filter(|&&c| usize::from(owner(c)) == civ).count() as u64);
    }

    let mut seen = vec![];
    for &city in all_cities.iter().filter(|&&c| humans >> owner(c) & 1 == 1) {
        let at = city + l.wide;
        let name = text(d, at + 32, 16);
        let name = unique(&mut seen, &if name.trim().is_empty() { "City".into() } else { name.replace('/', "-") });
        b.info(&["Your cities", &name, "Size"], u64::from(d[at + 9]));
        for (label, o) in [("Food in store", 26), ("Shields in store", 28)] {
            let now = i64::from(i16_at(d, at + o));
            b.ranged(&["Your cities", &name, label], at + o, Kind::I16, now.min(0), now.max(999));
        }
        b.info(&["Your cities", &name, "Place"], place(city));
        for (improvement, bit) in IMPROVEMENTS.iter().zip(2..) {
            b.tick(&["City improvements", &name, improvement], at + 52 + bit / 8, Kind::U8, bit as u32 % 8);
        }
    }

    let mut seen = vec![];
    for unit in (0..unit_count).map(|i| units + i * l.unit) {
        let at = unit + l.wide;
        // The dead stay in the list with a place off the map.
        if i16_at(d, unit) < 0 || d[at + 7] > 7 || humans >> d[at + 7] & 1 == 0 {
            continue;
        }
        let kind = usize::from(d[at + 6]);
        let name = unique(&mut seen, &UNITS.get(kind).map_or_else(|| format!("Unit type {}", kind + 1), |n| n.to_string()));
        b.tick(&["Your units", &name, "Veteran"], at + 5, Kind::U8, 5);
        for (label, o) in [("Damage", 10), ("Movement used", 8)] {
            let now = d[at + o];
            if now > 0 {
                b.ranged(&["Your units", &name, label], at + o, Kind::U8, 0, now.into());
            } else {
                b.info(&["Your units", &name, label], 0);
            }
        }
        b.info(&["Your units", &name, "Place"], place(unit));
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// Two civilizations, a map of 8 by 4, two units and a city.
    fn sample(release: u8) -> Vec<u8> {
        let mut d = vec![0u8; 45_000];
        d[..11].copy_from_slice(&[b"CIVILIZE\0\x1A".as_slice(), &[release]].concat());
        let l = layout(&d).unwrap();
        let mut put = |at: usize, v: &[u8]| d[at..at + v.len()].copy_from_slice(v);
        put(l.settings + 4, &[25]);
        put(l.settings + 22, &[0b111, 0b10]);
        put(l.settings + 34, &[2, 0, 1, 0]);
        put(l.names + 242 + 26, b"Yuros");
        for (civ, tribe) in [(1, 4), (2, 0)] {
            let at = l.civs + civ * l.civ;
            put(at + 2, &1239i32.to_le_bytes());
            put(at + 6, &[tribe]);
            put(at + 8, &289i16.to_le_bytes());
        }
        put(l.map, &[8, 0, 4, 0, 16, 0, 0, 0, 0, 0, 2, 0, 1, 0]);
        let units = l.map + if l.wide > 0 { 16 + 13 * 16 + 2 + 4 + 10_240 } else { 14 + 13 * 16 + 4 + 1024 };
        for (i, civ) in [1u8, 2].into_iter().enumerate() {
            let at = units + i * l.unit;
            put(at, &[3, 0, 1, 0]);
            put(at + l.wide + 5, &[0, 22, civ, 3, 0, 10]);
        }
        let city = units + 2 * l.unit;
        put(city, &[5, 0, 1, 0]);
        put(city + l.wide + 8, &[1, 10]);
        put(city + l.wide + 26, &[4, 0, 20, 0]);
        put(city + l.wide + 32, b"Bruxelles");
        put(city + l.wide + 52, &[0x22, 0x82]);
        d
    }

    #[test]
    fn every_release_reads_and_writes_back() {
        for release in [39, 40, 44, 49, 50] {
            let d = sample(release);
            assert!(looks(&d));
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view.pointer("/Civilizations/Yuros/Played by"), Some(&Value::from("The computer")));
            assert_eq!(t.view.pointer("/City improvements/Bruxelles/Factory"), Some(&Value::from(true)));
            assert_eq!(t.view.pointer("/City improvements/Bruxelles/Temple"), Some(&Value::from(false)));
            let edits = [
                ("/Civilizations/Americans/Gold", Value::from(30_000)),
                ("/Your cities/Bruxelles/Shields in store", Value::from(400)),
                ("/City improvements/Bruxelles/Temple", Value::from(true)),
                ("/Your units/Armor/Veteran", Value::from(true)),
                ("/Your units/Armor/Damage", Value::from(0)),
            ];
            for (path, v) in &edits {
                t.set(path, v.clone()).unwrap();
            }
            assert!(t.set("/Civilizations/Yuros/Gold", Value::from(40_000)).is_err());
            let back = parse(&t.to_bytes().unwrap()).unwrap();
            for (path, v) in &edits {
                assert_eq!(back.view.pointer(path), Some(v), "{path}");
            }
            assert_eq!(back.view["Your units"].as_object().unwrap().len(), 1);
        }
        let mut d = sample(44);
        d[10] = 60;
        assert!(!looks(&d));
        assert!(parse(&sample(39)[..14_000]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(44), 10);
        crate::edit_fuzz::edits_hold("sample", &sample(50), 5);
    }
}
