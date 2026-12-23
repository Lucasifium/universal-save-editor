//! Serious Sam: The First and The Second Encounter saves (`SaveGame0000.sav` and on), the classic
//! editions: the running game as Serious Engine writes it. Every entity lists its properties as a
//! packed key (class, number and type) with the value behind it; the health of a living entity
//! follows its last property.

use crate::i18n::tx;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Serious Sam save";

const PLAYER: u32 = 401;
const WEAPONS: u32 = 402;

const INDEX: u32 = 9;
const FLOAT: u32 = 3;
const STRING: u32 = 5;
const POINTER: u32 = 7;

/// Health and armour from the big pickups stop here.
const MOST: i64 = 200;

/// The count, and the most the player can carry behind it.
const AMMO: [(&str, u32); 8] =
    [("Bullets", 40), ("Shells", 42), ("Rockets", 44), ("Grenades", 46), (tx("Napalm"), 48), ("Electricity", 50), (tx("Cannonballs"), 52), (tx("Sniper bullets"), 54)];

const FIRST: [(&str, u32); 11] = [
    (tx("Knife"), 0),
    ("Colt", 1),
    (tx("Double Colts"), 2),
    (tx("Single-barrel shotgun"), 3),
    (tx("Double-barrel shotgun"), 4),
    (tx("Tommy gun"), 5),
    (tx("Minigun"), 6),
    ("Rocket launcher", 7),
    ("Grenade launcher", 8),
    (tx("Laser gun"), 13),
    ("Cannon", 15),
];
const SECOND: [(&str, u32); 14] = [
    (tx("Knife"), 0),
    ("Colt", 1),
    (tx("Double Colts"), 2),
    (tx("Single-barrel shotgun"), 3),
    (tx("Double-barrel shotgun"), 4),
    (tx("Tommy gun"), 5),
    (tx("Minigun"), 6),
    ("Rocket launcher", 7),
    ("Grenade launcher", 8),
    (tx("Chainsaw"), 9),
    (tx("Flamethrower"), 10),
    (tx("Laser gun"), 11),
    ("Sniper rifle", 12),
    ("Cannon", 13),
];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn key(class: u32, number: u32, kind: u32) -> u32 {
    class << 16 | number << 8 | kind
}

/// Where the model at `at` ends: its animation, colours, four textures and then the models that are
/// attached to it, each after its number and placement.
fn model(d: &[u8], at: usize, depth: usize) -> Option<usize> {
    const ANIMATION: usize = 24;
    let is = |at: usize, tag: &[u8]| d.get(at..at + 4) == Some(tag);
    if depth > 8 || !is(at + 4, b"ANOB") || !is(at + ANIMATION, b"MODT") || !is(at + ANIMATION + 28, b"MTEX") {
        return None;
    }
    let mut at = at + ANIMATION + 32 + 4 * ANIMATION;
    if is(at, b"ATCH") {
        let count = u32_at(d, at + 4)?;
        at += 8;
        for _ in 0..count {
            at = model(d, at + 28, depth + 1)?;
        }
    }
    Some(at)
}

/// How many bytes the value of a property takes.
fn size(d: &[u8], at: usize, kind: u32) -> Option<usize> {
    Some(match kind {
        1..=4 | 6 | 7 | 9..=11 | 13 | 25 => 4,
        5 | 20 => (u32_at(d, at)? as usize).checked_add(4)?,
        12 | 18 | 19 => 24,
        14 | 15 => 12,
        16 | 23 => 16,
        17 => model(d, at, 0)? - at,
        21 => 84,
        24 => 36,
        _ => return None,
    })
}

struct Entity {
    /// The key of each property and where its value is.
    properties: Vec<(u32, usize)>,
    end: usize,
}

impl Entity {
    /// The one entity whose first property has this key.
    fn find(d: &[u8], first: u32) -> Option<Self> {
        let first = first.to_le_bytes();
        let mut found = memchr::memmem::find_iter(d, b"PRPS").filter(|at| d.get(at + 8..at + 12) == Some(&first[..]));
        let at = found.next()?;
        if found.next().is_some() {
            return None;
        }
        let count = u32_at(d, at + 4).filter(|n| *n < 1000)?;
        let mut at = at + 8;
        let mut properties = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let key = u32_at(d, at)?;
            properties.push((key, at + 4));
            at = (at + 4).checked_add(size(d, at + 4, key & 0xff)?)?;
        }
        (at <= d.len()).then_some(Self { properties, end: at })
    }

    fn at(&self, key: u32) -> Option<usize> {
        self.properties.iter().find(|p| p.0 == key).map(|p| p.1)
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GAMESESV")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let refused = "This is not a Serious Sam save with a single player.";
    let player = Entity::find(d, key(PLAYER, 1, STRING)).filter(|_| looks(d)).ok_or(refused)?;
    let weapons = Entity::find(d, key(WEAPONS, 1, POINTER)).ok_or(refused)?;
    let mut b = Builder::new(d);
    let level = memchr::memmem::find(&d[..d.len().min(4096)], b"Levels\\").filter(|at| *at >= 4);
    let level = level.and_then(|at| d.get(at..at.checked_add(u32_at(d, at - 4)? as usize)?)).unwrap_or(b"-");
    // `Levels\01_Hatshepsut.wld` is shown as "01 Hatshepsut".
    let level = String::from_utf8_lossy(level);
    let level = level.rsplit('\\').next().unwrap_or_default().replace(".wld", "").replace('_', " ");
    b.info(&["Save", "Level"], level);
    // The dead stay dead.
    let health = player.end;
    if u32_at(d, health).map(f32::from_bits).is_some_and(|h| h > 0.0 && h.is_finite()) {
        b.ranged(&["Player", "Health"], health, Kind::F32, 1, MOST);
    }
    if let Some(at) = player.at(key(PLAYER, 3, FLOAT)) {
        b.ranged(&["Player", "Armor"], at, Kind::F32, 0, MOST);
    }
    for (name, number) in AMMO {
        let place = |number| weapons.at(key(WEAPONS, number, INDEX));
        let (Some(at), Some(most)) = (place(number), place(number + 1).and_then(|at| u32_at(d, at))) else { continue };
        if (1..=100_000).contains(&most) {
            b.ranged(&["Ammo", name], at, Kind::I32, 0, most.into());
        }
    }
    if let Some(at) = weapons.at(key(WEAPONS, 11, INDEX)) {
        // Only the second game has the sniper rifle, and its weapons are in another order.
        let second = weapons.at(key(WEAPONS, 55, INDEX)).is_some();
        for (name, bit) in if second { &SECOND[..] } else { &FIRST[..] } {
            b.tick(&["Weapons", name, "Owned"], at, Kind::U32, *bit);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(d: &mut Vec<u8>, properties: &[(u32, &[u8])]) {
        d.extend(b"PRPS");
        d.extend((properties.len() as u32).to_le_bytes());
        for (key, value) in properties {
            d.extend(key.to_le_bytes());
            d.extend(*value);
        }
    }

    fn model(attached: &[Vec<u8>]) -> Vec<u8> {
        let animation = [&[1, 0, 0, 0][..], b"ANOB", &[0; 16]].concat();
        let mut d = [&animation[..], b"MODT", &[0; 24], b"MTEX", &animation.repeat(4)].concat();
        if !attached.is_empty() {
            d.extend(b"ATCH");
            d.extend((attached.len() as u32).to_le_bytes());
            for m in attached {
                d.extend([0; 28]);
                d.extend(m);
            }
        }
        d
    }

    fn save() -> Vec<u8> {
        let mut d = b"GAMESESV".to_vec();
        let level = b"Levels\\01_Hatshepsut.wld";
        d.extend((level.len() as u32).to_le_bytes());
        d.extend(level);
        entity(&mut d, &[(key(PLAYER, 1, STRING), b"\x03\0\0\0Sam"), (key(PLAYER, 3, FLOAT), &25f32.to_le_bytes()), (key(4, 1, 24), &[0; 36])]);
        d.extend(100f32.to_le_bytes());
        entity(
            &mut d,
            &[
                (key(WEAPONS, 1, POINTER), &[0; 4]),
                (key(WEAPONS, 25, 17), &model(&[model(&[]), model(&[model(&[])])])),
                (key(WEAPONS, 11, INDEX), &3u32.to_le_bytes()),
                (key(WEAPONS, 40, INDEX), &50u32.to_le_bytes()),
                (key(WEAPONS, 41, INDEX), &500u32.to_le_bytes()),
            ],
        );
        d
    }

    #[test]
    fn health_ammo_and_weapons_change() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Level").unwrap(), "01 Hatshepsut");
        assert_eq!(doc.view.pointer("/Weapons/Colt/Owned").unwrap(), true);
        assert!(doc.set("/Ammo/Bullets", 501.into()).is_err());
        doc.set("/Player/Health", 200.into()).unwrap();
        doc.set("/Ammo/Bullets", 500.into()).unwrap();
        doc.set("/Weapons/Cannon/Owned", true.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Player/Health").unwrap().as_f64(), Some(200.0));
        assert_eq!(again.view.pointer("/Ammo/Bullets").unwrap(), 500);
        assert_eq!(again.view.pointer("/Weapons/Cannon/Owned").unwrap(), true);
        assert_eq!(doc.to_bytes().unwrap().len(), d.len());
    }

    #[test]
    fn two_players_and_cut_files_are_refused() {
        let mut d = save();
        assert!(parse(&d[..d.len() - 6]).is_err());
        entity(&mut d, &[(key(PLAYER, 1, STRING), b"\0\0\0\0")]);
        assert!(parse(&d).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
