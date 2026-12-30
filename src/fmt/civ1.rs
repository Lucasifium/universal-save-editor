//! Sid Meier's Civilization (1991) saved games (`CIVIL0.SVE` to `CIVIL9.SVE`), always 37,856 bytes
//! and without a checksum. The DOS game writes numbers low byte first and the Amiga game high byte
//! first; the places are the same. The layout follows CivOne (CC0, see THIRD_PARTY_NOTICES.md).
//!
//! 0 turn, 2 the player's civilization, 8 year, 0xa difficulty, 0x10 leaders (8 of 14 bytes), 0x80
//! civilizations (8 of 12), 0x138 gold, 0x148 research so far, 0x4e8 advances as bits of five
//! words for each civilization, 0x538 government, 0x738 tax rate, 0x1508 cities (128 of 28 bytes:
//! buildings as bits, 6 status, 7 size, 11 owner, 12 food, 14 shields, 22 name), 0x6970 city names
//! (256 of 13), 0x8bb0 science rate.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Sid Meier's Civilization save";
const DOS_KIND: &str = "Civilization save";
const LEN: usize = 37_856;
const CIVS: usize = 8;
const GOLD: usize = 0x138;
const RESEARCH: usize = 0x148;
/// How many advances each civilization has.
const ADVANCE_COUNT: usize = 0x4d8;
const ADVANCES: usize = 0x4e8;
const GOVERNMENT: usize = 0x538;
const TAXES: usize = 0x738;
const CITIES: usize = 0x1508;
const CITY: usize = 28;
const CITY_COUNT: usize = 128;
const CITY_NAMES: usize = 0x6970;
const SCIENCE: usize = 0x8bb0;
/// The most gold the treasury holds.
const MOST_GOLD: i64 = 30_000;
/// The status of a city's record that isn't used.
const NO_CITY: u8 = 0xff;
const DIFFICULTY: [&str; 5] = ["Chieftain", "Warlord", "Prince", "King", "Emperor"];
const GOVERNMENTS: [&str; 6] = ["Anarchy", "Despotism", "Monarchy", "Communism", "The Republic", "Democracy"];
/// Space ship parts are left out: they are built, not owned.
const BUILDINGS: [&str; 21] = [
    "Palace", "Barracks", "Granary", "Temple", "Marketplace", "Library", "Courthouse", "City Walls",
    "Aqueduct", "Bank", "Cathedral", "University", "Mass Transit", "Colosseum", "Factory", "Mfg. Plant",
    "SDI Defense", "Recycling Center", "Power Plant", "Hydro Plant", "Nuclear Plant",
];
const ADVANCE_NAMES: [&str; 67] = [
    "Alphabet", "Code of Laws", "Currency", "Atomic Theory", "Democracy", "Monarchy", "Astronomy",
    "Map Making", "Navigation", "Mathematics", "Medicine", "Physics", "Engineering", "University",
    "Magnetism", "Electronics", "Masonry", "Bronze Working", "Iron Working", "Bridge Building", "Invention",
    "Computers", "Writing", "Steam Engine", "Trade", "Ceremonial Burial", "Mysticism", "Nuclear Fission",
    "Philosophy", "Religion", "Literacy", "Horseback Riding", "Feudalism", "The Wheel", "Gunpowder",
    "Industrialization", "Chemistry", "Combustion", "Flight", "Advanced Flight", "Space Flight",
    "Mass Production", "Pottery", "Communism", "The Republic", "Construction", "Rocketry", "The Corporation",
    "Metallurgy", "Railroad", "Nuclear Power", "Theory of Gravity", "Steel", "Banking", "Electricity",
    "Refining", "Explosives", "Superconductor", "Automobile", "Genetic Engineering", "Plastics", "Recycling",
    "Chivalry", "Robotics", "Conscription", "Labor Union", "Fusion Power",
];

fn word(d: &[u8], at: usize, big: bool) -> u16 {
    let b = [d[at], d[at + 1]];
    if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }
}

fn text(d: &[u8], at: usize, len: usize) -> String {
    let t = &d[at..at + len];
    let end = t.iter().position(|c| *c == 0).unwrap_or(len);
    t[..end].iter().map(|c| match *c {
        // The German game keeps these two letters in place of signs its font has no use for.
        b'[' => 'ä',
        b'`' => 'ö',
        c if c.is_ascii_graphic() || c == b' ' => c as char,
        _ => '?',
    }).collect::<String>().trim().to_string()
}

/// Whether the numbers are high byte first, when this is a saved game.
fn order(d: &[u8]) -> Option<bool> {
    if d.len() != LEN {
        return None;
    }
    [false, true].into_iter().find(|&big| {
        let w = |at| word(d, at, big);
        let player = usize::from(w(2));
        (1..CIVS).contains(&player)
            && w(4) == 1 << player
            && w(0) < 2000
            && usize::from(w(10)) < DIFFICULTY.len()
            && (0..CIVS).all(|i| usize::from(w(GOVERNMENT + 2 * i)) < GOVERNMENTS.len())
            && (0..CIVS).all(|i| d[0x10 + 14 * i + 13] == 0)
    })
}

pub fn looks(d: &[u8]) -> bool {
    order(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let big = order(d).ok_or("not a Civilization save")?;
    let w = |at| word(d, at, big);
    let player = usize::from(w(2));
    let mut b = Builder::new(d);
    b.big_endian = big;
    b.info(&["Game", "Leader"], text(d, 0x10 + 14 * player, 14));
    b.info(&["Game", "Civilization"], text(d, 0x80 + 12 * player, 12));
    b.info(&["Game", "Turn"], w(0));
    b.info(&["Game", "Year"], w(8) as i16);
    b.named(&["Game", "Difficulty"], 10, Kind::U16, &DIFFICULTY);
    b.ranged(&["Game", "Gold"], GOLD + 2 * player, Kind::I16, 0, MOST_GOLD);
    // The highest in public saves.
    b.ranged(&["Game", "Research so far"], RESEARCH + 2 * player, Kind::I16, 0, 1365);
    b.named(&["Game", "Government"], GOVERNMENT + 2 * player, Kind::U16, &GOVERNMENTS);
    b.info(&["Game", "Taxes"], w(TAXES + 2 * player));
    b.info(&["Game", "Science"], w(SCIENCE + 2 * player));
    for (i, name) in ADVANCE_NAMES.iter().enumerate() {
        let at = ADVANCES + 10 * player + 2 * (i / 16);
        b.tick(&["Advances", name, "Known"], at, Kind::U16, (i % 16) as u32);
    }
    for civ in (1..CIVS).filter(|c| *c != player && w(12) >> c & 1 == 1) {
        let name = text(d, 0x80 + 12 * civ, 12);
        b.ranged(&["Rivals", &name, "Gold"], GOLD + 2 * civ, Kind::I16, 0, MOST_GOLD);
        b.named(&["Rivals", &name, "Government"], GOVERNMENT + 2 * civ, Kind::U16, &GOVERNMENTS);
    }
    let mut seen = vec![];
    for at in (0..CITY_COUNT).map(|i| CITIES + CITY * i) {
        let c = &d[at..at + CITY];
        if c[6] == NO_CITY || usize::from(c[11]) != player || c[7] == 0 {
            continue;
        }
        let name = text(d, CITY_NAMES + 13 * usize::from(c[22]), 13);
        let name = super::fields::unique(&mut seen, if name.is_empty() { "City" } else { &name });
        b.info(&["Cities", &name, "Size"], c[7]);
        b.shown(&["Cities", &name, "Food"], at + 12, Kind::U16);
        b.shown(&["Cities", &name, "Shields"], at + 14, Kind::U16);
        for (i, building) in BUILDINGS.iter().enumerate() {
            b.tick(&["Buildings", &name, building], at, Kind::U32, i as u32);
        }
    }
    Ok(b.finish(if big { KIND } else { DOS_KIND }, Checksum::Against(count_advances)))
}

/// Moves the number of advances along with the ones that were ticked or taken out.
fn count_advances(d: &mut Vec<u8>, before: &[u8]) {
    let Some(big) = order(d) else { return };
    for civ in 0..CIVS {
        let at = ADVANCES + 10 * civ;
        let bits = |d: &[u8]| d[at..at + 10].iter().map(|x| x.count_ones() as u16).sum::<u16>();
        let count = ADVANCE_COUNT + 2 * civ;
        let new = (word(d, count, big) + bits(d)).saturating_sub(bits(before));
        let new = if big { new.to_be_bytes() } else { new.to_le_bytes() };
        d[count..count + 2].copy_from_slice(&new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(big: bool) -> Vec<u8> {
        let mut d = vec![0; LEN];
        let mut put = |at: usize, v: u16| d[at..at + 2].copy_from_slice(&if big { v.to_be_bytes() } else { v.to_le_bytes() });
        for (at, v) in [(0, 150), (2, 1), (4, 2), (8, -1000i16 as u16), (12, 7), (GOLD + 2, 625), (GOVERNMENT + 2, 2), (ADVANCE_COUNT + 2, 2), (ADVANCES + 10, 0x21), (CITIES + 12, 14)] {
            put(at, v);
        }
        d[0x80 + 12..0x80 + 18].copy_from_slice(b"Romans");
        d[0x80 + 24..0x80 + 28].copy_from_slice(b"Zulu");
        d[CITIES + 6..CITIES + 12].copy_from_slice(&[2, 8, 0, 3, 1, 1]);
        for i in 1..CITY_COUNT {
            d[CITIES + CITY * i + 6] = NO_CITY;
        }
        d[CITY_NAMES..CITY_NAMES + 4].copy_from_slice(b"Rome");
        d
    }

    #[test]
    fn both_byte_orders_are_edited() {
        for big in [false, true] {
            let d = sample(big);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Game/Year").unwrap(), -1000);
            assert_eq!(doc.view.pointer("/Game/Civilization").unwrap(), "Romans");
            assert_eq!(doc.view.pointer("/Advances/Monarchy/Known").unwrap(), true);
            doc.set("/Game/Gold", 30_000.into()).unwrap();
            assert!(doc.set("/Game/Gold", 30_001.into()).is_err());
            doc.set("/Advances/Writing/Known", true.into()).unwrap();
            doc.set("/Buildings/Rome/Courthouse", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(word(&out, GOLD + 2, big), 30_000);
            assert_eq!(word(&out, ADVANCES + 12, big), 1 << 6);
            assert_eq!(word(&out, ADVANCE_COUNT + 2, big), 3);
            let again = parse(&out).unwrap();
            assert_eq!(again.view.pointer("/Buildings/Rome/Courthouse").unwrap(), true);
            crate::edit_fuzz::edits_hold("civilization", &d, 20);
        }
        assert!(!looks(&vec![0; LEN]));
    }
}
