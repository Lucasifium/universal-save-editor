//! Civilization III `.sav` files (Conquests and Play the World).
//!
//! The file is packed as a whole with PKWARE's "implode". It starts with the rules the game was
//! set up with, and the game itself follows in named sections. Each of the 32 players has a `LEAD`
//! section and each unit a `UNIT` section. Gold is kept as two numbers that add up to the amount.
//!
//! Section layouts as described by OpenCiv3's QueryCiv3 (MIT) and c3sat (MIT).

use super::fields::{Builder, Checksum, Kind, unique, OPEN};
use super::implode::{explode, implode};
use super::pharaoh::{i32_at, u32_at};
use crate::tree::TreeDoc;

pub const KIND: &str = "Civilization III save";
/// Saves of the largest maps unpack to about 10 MB.
const MOST: usize = 64 << 20;
const PLAYERS: usize = 32;

/// Places in a `LEAD` section, counted from its name.
const LEAD: Lead = Lead { player: 8, civ: 12, gold: 48, science: 228, units: 376, cities: 384 };
struct Lead {
    player: usize,
    civ: usize,
    gold: usize,
    science: usize,
    units: usize,
    cities: usize,
}

/// The size a `LEAD` and a `UNIT` section state in Conquests and in Play the World.
const CONQUESTS: (i32, i32) = (5532, 472);
const PLAY_THE_WORLD: (i32, i32) = (5524, 461);

const CIVS: [&str; PLAYERS] = [
    "Barbarians", "Rome", "Egypt", "Greece", "Babylon", "Germany", "Russia", "China", "America", "Japan", "France", "India", "Persia", "Aztecs", "Zululand",
    "Iroquois", "England", "Mongols", "Spain", "Scandinavia", "Ottomans", "Celts", "Arabia", "Carthage", "Korea", "Sumeria", "Hittites", "Netherlands",
    "Portugal", "Byzantines", "Inca", "Maya",
];
const EXPERIENCE: [&str; 4] = ["Conscript", "Regular", "Veteran", "Elite"];

pub fn looks(d: &[u8]) -> bool {
    if d.starts_with(b"CIV3") {
        return true;
    }
    // Packed, the first four letters are 9 bits each: a 0 and the letter.
    d.len() > 10 && d[0] == 0 && (4..=6).contains(&d[1]) && {
        let bits = u64::from_le_bytes(d[2..10].try_into().unwrap());
        b"CIV3".iter().enumerate().all(|(i, &c)| bits >> (9 * i) & 0x1FF == u64::from(c) << 1)
    }
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if d.starts_with(b"CIV3") { Some(d.to_vec()) } else { explode(d, MOST) }
}

fn find(d: &[u8], from: usize, name: &[u8; 4]) -> Option<usize> {
    memchr::memmem::find(d.get(from..)?, name).map(|i| from + i)
}

struct Game {
    /// Where the game starts, behind the rules.
    at: usize,
    leads: Vec<usize>,
    conquests: bool,
}

/// Far more than a game can have; a damaged file could claim any number.
const MOST_UNITS: i32 = 8192;

fn game(save: &[u8]) -> Option<Game> {
    let rules = 38usize.checked_add(u32_at(save, 34)? as usize)?;
    let at = rules.checked_add(u32_at(save, 38)? as usize)?;
    if save.get(30..34)? != b"BIC " || save.get(at..at + 4)? != b"GAME" {
        return None;
    }
    let mut leads = vec![];
    let (mut from, mut size) = (at, 0);
    while leads.len() < PLAYERS {
        let lead = find(save, from, b"LEAD")?;
        from = lead + 4;
        let stated = i32_at(save, lead + 4);
        if i32_at(save, lead + LEAD.player) != leads.len() as i32 || (leads.is_empty() && ![CONQUESTS.0, PLAY_THE_WORLD.0].contains(&stated)) || (!leads.is_empty() && stated != size) {
            continue;
        }
        if lead + LEAD.cities + 4 > save.len() {
            return None;
        }
        size = stated;
        leads.push(lead);
    }
    Some(Game { at, leads, conquests: size == CONQUESTS.0 })
}

/// The units of the players in `whose` (a bit for each), if all units in the file are found.
fn units(save: &[u8], game: &Game, whose: u32) -> Vec<usize> {
    let count = i32_at(save, game.at + 32);
    let stated = if game.conquests { CONQUESTS.1 } else { PLAY_THE_WORLD.1 };
    let (mut from, mut found, mut out) = (game.leads[PLAYERS - 1], 0, vec![]);
    while let Some(unit) = find(save, from, b"UNIT") {
        from = unit + 4;
        let (owner, level) = (i32_at(save, unit + 28), i32_at(save, unit + 44));
        if i32_at(save, unit + 4) != stated || !(0..PLAYERS as i32).contains(&owner) || !(0..4).contains(&level) || unit + stated as usize > save.len() {
            continue;
        }
        found += 1;
        if whose >> owner & 1 == 1 {
            out.push(unit);
        }
    }
    if found == count && found <= MOST_UNITS { out } else { vec![] }
}

fn unit_name(kind: i32, conquests: bool) -> Option<&'static str> {
    let names: Vec<&str> = include_str!("data/civ3_units.txt").lines().collect();
    let kind = usize::try_from(kind).ok()?;
    match kind {
        5 if !conquests => Some("Paratrooper"),
        // Conquests put its own units in between.
        101.. if !conquests => names.get(kind + 23).copied(),
        _ => names.get(kind).copied(),
    }
}

/// `inner` is the gold of the 32 players followed by the unpacked save.
fn put_back(d: &[u8], inner: &[u8]) -> Vec<u8> {
    let (gold, save) = inner.split_at(PLAYERS * 4);
    let Some(game) = game(save) else { return vec![] };
    let mut save = save.to_vec();
    for (i, lead) in game.leads.iter().enumerate() {
        let at = lead + LEAD.gold;
        let first = i32_at(gold, i * 4).wrapping_sub(i32_at(&save, at + 4));
        save[at..at + 4].copy_from_slice(&first.to_le_bytes());
    }
    if d.starts_with(b"CIV3") { save } else { implode(&save) }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = unpack(d).ok_or(problem!(Damaged, "This Civilization III save is damaged"))?;
    let game = game(&save).ok_or(problem!(Layout, "This Civilization III save is laid out in a way this program doesn't know"))?;
    let mut inner: Vec<u8> = game.leads.iter().flat_map(|l| i32_at(&save, l + LEAD.gold).wrapping_add(i32_at(&save, l + LEAD.gold + 4)).to_le_bytes()).collect();
    inner.extend(&save);
    let from = PLAYERS * 4;

    let mut b = Builder::new(&inner);
    b.inside(d, put_back);
    let (humans, alive) = (i32_at(&save, game.at + 80) as u32, i32_at(&save, game.at + 84) as u32);
    b.info(&["Game", "Version"], if game.conquests { "Conquests" } else { "Play the World" });
    b.info(&["Game", "Turn"], i32_at(&save, game.at + 64));
    b.info(&["Game", "Units in the world"], i32_at(&save, game.at + 32));
    b.info(&["Game", "Cities in the world"], i32_at(&save, game.at + 36));
    let mut seen = vec![];
    for (i, &lead) in game.leads.iter().enumerate().skip(1) {
        let Some(civ) = usize::try_from(i32_at(&save, lead + LEAD.civ)).ok().filter(|_| alive >> i & 1 == 1).and_then(|c| CIVS.get(c)) else { continue };
        let name = unique(&mut seen, civ);
        b.info(&["Civilizations", &name, "Played by"], if humans >> i & 1 == 1 { "You" } else { "The computer" });
        let gold = i64::from(i32_at(&inner, i * 4));
        b.ranged(&["Civilizations", &name, "Gold"], i * 4, Kind::I32, gold.min(0), gold.max(OPEN));
        let science = i64::from(i32_at(&save, lead + LEAD.science));
        b.ranged(&["Civilizations", &name, "Research done"], from + lead + LEAD.science, Kind::I32, science.min(0), science.max(OPEN));
        b.info(&["Civilizations", &name, "Cities"], i32_at(&save, lead + LEAD.cities));
        b.info(&["Civilizations", &name, "Units"], i32_at(&save, lead + LEAD.units));
    }
    let mut seen = vec![];
    for unit in units(&save, &game, humans) {
        let Some(kind) = unit_name(i32_at(&save, unit + 40), game.conquests) else { continue };
        let name = unique(&mut seen, kind);
        b.info(&["Your units", &name, "Place"], format!("{}, {}", i32_at(&save, unit + 12), i32_at(&save, unit + 16)));
        b.named(&["Your units", &name, "Experience"], from + unit + 44, Kind::I32, &EXPERIENCE);
        match i32_at(&save, unit + 52) {
            damage @ 1.. => b.ranged(&["Your units", &name, "Damage"], from + unit + 52, Kind::I32, 0, damage.into()),
            damage => {
                b.info(&["Your units", &name, "Damage"], damage);
                None
            }
        };
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample((lead, unit): (i32, i32)) -> Vec<u8> {
        let mut out = vec![0u8; 42];
        out[..4].copy_from_slice(b"CIV3");
        out[30..34].copy_from_slice(b"BIC ");
        out[34..38].copy_from_slice(&40i32.to_le_bytes());
        out[38..42].copy_from_slice(&20i32.to_le_bytes());
        out.resize(38 + 40 + 20, 0);
        let mut section = |name: &[u8], size: usize, values: &[(usize, i32)]| {
            let at = out.len();
            out.resize(at + size, 0);
            out[at..at + 4].copy_from_slice(name);
            for &(o, v) in values {
                out[at + o..at + o + 4].copy_from_slice(&v.to_le_bytes());
            }
        };
        section(b"GAME", 900, &[(4, 848), (32, 2), (36, 0), (64, 7), (80, 2), (84, 7)]);
        for i in 0..32 {
            let civ = [0, 6, 3].get(i as usize).copied().unwrap_or(-1);
            section(b"LEAD", 5540, &[(4, lead), (8, i), (12, civ), (48, -12_340 - i), (52, 12_350 + i), (228, 30), (376, 1), (384, 0)]);
        }
        for (id, owner) in [(0, 1), (1, 2)] {
            section(b"UNIT", unit as usize + 8, &[(4, unit), (8, id), (12, 34), (16, 12), (28, owner), (40, 107), (44, 1), (52, 2)]);
        }
        implode(&out)
    }

    #[test]
    fn gold_and_units_read_and_write_back() {
        for (layout, unit) in [(CONQUESTS, "Swiss Mercenary"), (PLAY_THE_WORLD, "Musketeer")] {
            let d = sample(layout);
            assert!(looks(&d) && looks(b"CIV3") && !looks(&d[1..]));
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            let level = format!("/Your units/{unit}/Experience");
            let edits = [("/Civilizations/Russia/Gold", Value::from(5000)), ("/Civilizations/Greece/Gold", Value::from(0)), (&level, Value::from("Elite"))];
            assert_eq!(t.view.pointer("/Civilizations/Russia/Gold"), Some(&Value::from(10)));
            for (path, v) in &edits {
                t.set(path, v.clone()).unwrap();
            }
            let back = parse(&t.to_bytes().unwrap()).unwrap();
            for (path, v) in &edits {
                assert_eq!(back.view.pointer(path), Some(v), "{path}");
            }
            assert_eq!(back.view["Your units"].as_object().unwrap().len(), 1);
            assert!(parse(&d[..d.len() / 2]).is_err());
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(CONQUESTS), 10);
    }
}
