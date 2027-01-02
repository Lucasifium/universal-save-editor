//! Abuse (`SAVE*.SPE`): a list of named parts, of which a saved level has one for every value of
//! its objects and of the player. Names and order as in the game's released source (public domain).

use super::super::bytes::{size16_at, size_at, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Abuse save";
/// The status bar's order. A weapon the player doesn't have is at -1.
const WEAPONS: [&str; 7] = ["Laser rifle", "Grenades", "Rockets", "Fire bombs", "Plasma rifle", "Light saber", "Death ray"];
/// The game stops at both.
const MOST_AMMO: i64 = 999;
const MOST_HEALTH: i64 = 200;
/// Each part starts with a byte that says how wide its numbers are.
const WORDS: u8 = 1;
const LONGS: u8 = 2;

/// Where the part with this name starts, and how long it is.
fn part(d: &[u8], name: &str) -> Option<(usize, usize)> {
    let mut at = 10;
    for _ in 0..size16_at(d, 8)? {
        let long = usize::from(*d.get(at + 1)?);
        let own = d.get(at + 2..at + 2 + long)?;
        at += 2 + long;
        if own.strip_suffix(&[0]) == Some(name.as_bytes()) {
            return Some((size_at(d, at + 5)?, size_at(d, at + 1)?));
        }
        at += 9;
    }
    None
}

struct Spots {
    health: usize,
    weapons: usize,
}

fn spots(d: &[u8]) -> Option<Spots> {
    if !d.starts_with(b"SPEC1.0\0") {
        return None;
    }
    let (weapons, long) = part(d, "weapon_array")?;
    if long != 5 + 4 * WEAPONS.len() || *d.get(weapons)? != LONGS || size_at(d, weapons + 1)? != WEAPONS.len() {
        return None;
    }
    // One player, and which of the objects it is, counted from one.
    let (info, _) = part(d, "player_info")?;
    let own = size_at(d, info.checked_add(4)?).filter(|_| u32_at(d, info) == Some(1))?.checked_sub(1)?;
    let (health, long) = part(d, "hp")?;
    let place = health.checked_add(own.checked_mul(2)?)?.checked_add(1)?;
    (*d.get(health)? == WORDS && 2 * own + 3 <= long && size16_at(d, place)? <= MOST_HEALTH as usize && d.len() >= weapons + 5 + 4 * WEAPONS.len()).then_some(Spots { health: place, weapons: weapons + 5 })
}

pub fn looks(d: &[u8]) -> bool {
    spots(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let spots = spots(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    if let Some(name) = part(d, "player_names").and_then(|(at, long)| dos_text(d.get(at + 1..at + long)?)) {
        b.info(&["Player", tx("Name")], name);
    }
    b.ranged(&["Player", tx("Health")], spots.health, Kind::U16, 1, MOST_HEALTH);
    for (i, name) in WEAPONS.into_iter().enumerate() {
        let at = spots.weapons + 4 * i;
        if u32_at(d, at).is_some_and(|n| n <= MOST_AMMO as u32) {
            b.ranged(&["Ammo", name], at, Kind::I32, 0, MOST_AMMO);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let longs = |n: &[i32]| n.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
        let parts: [(&str, Vec<u8>); 4] = [
            ("hp", vec![WORDS, 6, 0, 80, 0, 6, 0]),
            ("player_info", longs(&[1, 2])),
            ("weapon_array", [vec![LONGS], longs(&[7, 56, 20, 0, 0, 2, -1, -1])].concat()),
            ("player_names", b"\x07Player\0".to_vec()),
        ];
        let mut d = b"SPEC1.0\0".to_vec();
        d.extend(4u16.to_le_bytes());
        let mut at = 10 + parts.iter().map(|p| 12 + p.0.len()).sum::<usize>();
        for (name, data) in &parts {
            d.extend([20, name.len() as u8 + 1]);
            d.extend(name.as_bytes());
            d.extend([0, 0]);
            d.extend((data.len() as u32).to_le_bytes());
            d.extend((at as u32).to_le_bytes());
            at += data.len();
        }
        parts.iter().for_each(|p| d.extend(&p.1));
        d
    }

    #[test]
    fn ammo_and_health_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"], serde_json::json!({"Name": "Player", "Health": 80}));
        assert_eq!(doc.view["Ammo"].as_object().unwrap().len(), 5);
        doc.set("/Ammo/Rockets", 50.into()).unwrap();
        doc.set("/Player/Health", 100.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&again.view["Ammo"]["Rockets"], &again.view["Player"]["Health"]), (&50.into(), &100.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
