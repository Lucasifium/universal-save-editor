//! Saves of Doom 3 (with Resurrection of Evil), Quake 4 and Prey (2006). They open with the game's
//! name, the map and the player's things as text, as they were when the level began. What counts
//! when the save is loaded is the inventory further on, plain numbers in a fixed order; its place
//! differs in every save, so it is looked for by what has to be true of it.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const DOOM3: &str = "Doom 3 save";
pub const QUAKE4: &str = "Quake 4 save";
pub const PREY: &str = "Prey (2006) save";

/// The ammunition's place in the inventory, its name and the most the game lets you carry.
pub(super) type Ammo = &'static [(usize, &'static str, i64)];
type Weapons = &'static [(u32, &'static str)];

pub(super) const DOOM3_AMMO: Ammo = &[
    (2, "Pistol rounds", 360),
    (1, "Shells", 320),
    (8, "Machine gun rounds", 600),
    (9, "Chaingun rounds", 600),
    (6, "Grenades", 50),
    (5, "Plasma cells", 500),
    (3, "Rockets", 96),
    (7, "BFG cells", 32),
];
const DOOM3_WEAPONS: Weapons = &[
    (1, "Pistol"),
    (2, "Shotgun"),
    (3, "Machine gun"),
    (4, "Chaingun"),
    (5, "Grenades"),
    (6, "Plasma gun"),
    (7, "Rocket launcher"),
    (8, "BFG 9000"),
];
const EVIL_WEAPONS: Weapons = &[
    (3, "Pistol"),
    (4, "Shotgun"),
    (5, "Double-barrelled shotgun"),
    (6, "Machine gun"),
    (7, "Chaingun"),
    (8, "Grenades"),
    (9, "Plasma gun"),
    (10, "Rocket launcher"),
    (11, "BFG 9000"),
];
const QUAKE4_AMMO: Ammo = &[
    (2, "Bullets", 300),
    (5, "Shells", 50),
    (6, "Hyperblaster cells", 400),
    (8, "Grenades", 50),
    (3, "Nails", 300),
    (7, "Rockets", 40),
    (4, "Slugs", 50),
    (9, "Lightning coils", 400),
    (10, "Dark matter cores", 25),
];
const QUAKE4_WEAPONS: Weapons = &[
    (1, "Machine gun"),
    (2, "Shotgun"),
    (3, "Hyperblaster"),
    (4, "Grenade launcher"),
    (5, "Nailgun"),
    (6, "Rocket launcher"),
    (7, "Railgun"),
    (8, "Lightning gun"),
    (9, "Dark matter gun"),
];
const PREY_AMMO: Ammo = &[
    (5, "Rifle rounds", 150),
    (3, "Autocannon rounds", 400),
    (4, "Autocannon grenades", 12),
    (7, "Crawler grenades", 12),
    (9, "Leech gun energy", 600),
    (1, "Spirit power", 100),
];
const SLOTS: usize = 16;

struct Game {
    kind: &'static str,
    ammo: Ammo,
    weapons: Weapons,
}

fn le(d: &[u8], at: usize) -> Option<i64> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?).into())
}

/// The game, and the map's name.
fn game(d: &[u8]) -> Option<(Game, String)> {
    let head = &d[..d.len().min(4096)];
    let text = |at: usize| {
        let n = usize::try_from(le(head, at)?).ok()?;
        Some((std::str::from_utf8(head.get(at + 4..(at + 4).checked_add(n)?)?).ok()?, at + 4 + n))
    };
    let (name, end) = text(0)?;
    let (map, _) = text(end + 4)?;
    let game = match name {
        "DOOM 3" if memchr::memmem::find(head, b"\0ammo_bloodstone\0").is_some() => Game { kind: DOOM3, ammo: DOOM3_AMMO, weapons: EVIL_WEAPONS },
        "DOOM 3" => Game { kind: DOOM3, ammo: DOOM3_AMMO, weapons: DOOM3_WEAPONS },
        "Quake4" => Game { kind: QUAKE4, ammo: QUAKE4_AMMO, weapons: QUAKE4_WEAPONS },
        "Prey" => Game { kind: PREY, ammo: PREY_AMMO, weapons: &[] },
        _ => return None,
    };
    Some((game, map.trim_start_matches("game/").to_string()))
}

/// Where the armour, the weapons and the ammunition stand.
#[derive(Clone, Copy, PartialEq)]
struct Inventory {
    armor: Option<usize>,
    weapons: usize,
    ammo: usize,
}

/// The one place where an inventory can be, or none if there is no such place or more than one.
fn inventory(d: &[u8], game: &Game) -> Option<Inventory> {
    let fits = |ammo: usize| game.ammo.iter().all(|(i, _, most)| le(d, ammo + 4 * i).is_some_and(|n| (0..=*most).contains(&n)));
    let empty = |ammo: usize, from: usize| (from..SLOTS).all(|i| le(d, ammo + 4 * i) == Some(0));
    let back = |ammo: usize, words: usize| ammo.checked_sub(4 * words).and_then(|at| le(d, at));
    let within = |v: Option<i64>, low: i64, high: i64| v.is_some_and(|n| (low..=high).contains(&n));
    let mut found: Vec<Inventory> = vec![];
    match game.kind {
        // Health and armour limits, then how fast armour wears off: nothing, 2.0, 1.
        DOOM3 => {
            for at in memchr::memmem::find_iter(d, &[0, 0, 0, 0, 0, 0, 0, 0x40, 1, 0, 0, 0]) {
                let ammo = at + 16;
                if back(ammo, 10) == Some(100) && within(back(ammo, 7), 0, 125) && back(ammo, 6) == Some(125) && fits(ammo) && empty(ammo, 11) {
                    found.push(Inventory { armor: Some(ammo - 28), weapons: ammo - 36, ammo });
                }
            }
        }
        // Two weapons without ammunition come first; armour has the same limit as health.
        QUAKE4 => {
            for ammo in memchr::memmem::find_iter(d, &[0xff; 8]) {
                let most = back(ammo, 1).unwrap_or_default();
                let limits = matches!(most, 100 | 125) && back(ammo, 5) == Some(most);
                if limits && back(ammo, 4).is_some_and(|w| w & 1 == 1 && (0..1024).contains(&w)) && within(back(ammo, 2), 0, most) && fits(ammo) && empty(ammo, 11) {
                    found.push(Inventory { armor: Some(ammo - 8), weapons: ammo - 16, ammo });
                }
            }
        }
        _ => {
            // Six places without a name end the ammunition, and the next number is -1.
            let mut end = [0; 28];
            end[24..].fill(0xff);
            for at in memchr::memmem::find_iter(d, &end) {
                let Some(ammo) = at.checked_sub(40) else { continue };
                let ends = le(d, ammo) == Some(0);
                if ends && within(back(ammo, 3), 100, 300) && within(back(ammo, 2), 1, 0xffff) && fits(ammo) {
                    found.push(Inventory { armor: None, weapons: ammo - 8, ammo });
                }
            }
        }
    }
    (found.len() == 1).then(|| found[0])
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some_and(|(g, _)| inventory(d, &g).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The player's inventory was not found in this save.";
    let (game, map) = game(d).ok_or(bad)?;
    let at = inventory(d, &game).ok_or(bad)?;
    let mut b = Builder::new(d);
    b.info(&["Save", "Map"], map);
    if let Some(armor) = at.armor {
        let most = if game.kind == DOOM3 { 125 } else { le(d, armor + 4).unwrap_or_default() };
        b.ranged(&["Player", "Armor"], armor, Kind::U32, 0, most);
    }
    for (i, name, most) in game.ammo {
        b.ranged(&["Ammo", name], at.ammo + 4 * i, Kind::U32, 0, *most);
    }
    for (bit, name) in game.weapons {
        b.tick(&["Weapons", name, "Owned"], at.weapons, Kind::U32, *bit);
    }
    Ok(b.finish(game.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: usize = 4200;

    fn sample(name: &str, before: &[i32], ammo: &[i32]) -> Vec<u8> {
        let mut d = vec![];
        for (text, after) in [(name, &[16u8, 0, 0, 0][..]), ("game/mars", b"armor\x0012\0")] {
            d.extend((text.len() as u32).to_le_bytes());
            d.extend(text.as_bytes());
            d.extend(after);
        }
        d.resize(START, 7);
        d.extend(before.iter().flat_map(|n| n.to_le_bytes()));
        d.extend(ammo.iter().chain(&[0; SLOTS]).take(SLOTS).flat_map(|n| n.to_le_bytes()));
        d.extend([0xff; 64]);
        d
    }

    fn change(d: &[u8], kind: &str, over: (&str, i64), set: &[(&str, serde_json::Value)]) -> Vec<(usize, u8)> {
        assert!(looks(d), "{kind}");
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.kind_name, kind);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set(over.0, over.1.into()).is_err());
        for (path, v) in set {
            doc.set(path, v.clone()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert!(!looks(&[d, d].concat()), "two of them");
        (0..d.len()).filter(|&i| out[i] != d[i]).map(|i| (i - START, out[i])).collect()
    }

    #[test]
    fn the_inventory_changes_and_nothing_else() {
        let doom = sample("DOOM 3", &[100, 6703, 0, 40, 125, 0, 0, 0x4000_0000, 1, 0], &[0, 88, 189, 0, 0, 5, 5, 0, 200]);
        let set = [("/Player/Armor", 125.into()), ("/Ammo/Shells", 200.into()), ("/Weapons/BFG 9000/Owned", true.into())];
        assert_eq!(change(&doom, DOOM3, ("/Ammo/Shells", 321), &set), [(5, 0x1b), (12, 125), (44, 200)]);

        let quake = sample("Quake4", &[100, 7, 0, 60, 100], &[-1, -1, 75, 0, 0, 33]);
        let set = [("/Ammo/Shells", 50.into()), ("/Weapons/Nailgun/Owned", true.into())];
        assert_eq!(change(&quake, QUAKE4, ("/Player/Armor", 101), &set), [(4, 39), (40, 50)]);

        let prey = sample("Prey", &[150, 4862, 1000], &[0, 40, 6, 400, 12, 100, 6, 12, 12, 200]);
        assert_eq!(change(&prey, PREY, ("/Ammo/Rifle rounds", 151), &[("/Ammo/Rifle rounds", 150.into())]), [(32, 150)]);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample("Quake4", &[100, 7, 0, 60, 100], &[-1, -1, 75, 0, 0, 33]), 30);
        crate::edit_fuzz::edits_hold("sample", &sample("Prey", &[150, 4862, 1000], &[0, 40, 6, 400, 12, 100, 6, 12, 12, 200]), 30);
    }
}
