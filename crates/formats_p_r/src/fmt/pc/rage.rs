//! RAGE saves (`inventory.rage` in the folder of each save): dollars, race certificates, ammunition
//! and ingredients. The file starts with the MD5 of everything after it, its four words XORed into
//! one, big-endian. What the player has is a list of names, each with its length before it
//! (little-endian) and the amount and the place in the weapon wheel behind it (big-endian).

use md5::{Digest, Md5};

use super::super::bytes::{be32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "RAGE save";
/// The first thing on the list.
const FIRST: &[u8] = b"weapon/fists";
const NO_PLACE: u32 = u32::MAX;
/// The game takes everything above this away when a shop closes.
const MOST_DOLLARS: i64 = 9_999;
/// What the game carries of one kind of ammunition.
const MOST_AMMO: i64 = 999;

fn sum(d: &[u8]) -> [u8; 4] {
    let h = Md5::digest(&d[4..]);
    // The words are little-endian, the sum is big-endian.
    std::array::from_fn(|i| h[3 - i] ^ h[7 - i] ^ h[11 - i] ^ h[15 - i])
}

fn fix(d: &mut Vec<u8>) {
    let sum = sum(d);
    d[..4].copy_from_slice(&sum);
}

fn start(d: &[u8]) -> Option<usize> {
    let at = d.windows(FIRST.len()).position(|w| w == FIRST)?;
    (at >= 8 && u32_at(d, at - 4) == Some(FIRST.len() as u32)).then(|| at - 4)
}

pub fn looks(d: &[u8]) -> bool {
    // "1.1700.…", the version of the game, comes first.
    let version = u32_at(d, 4).is_some_and(|n| n < 32) && d.get(8..10) == Some(b"1.");
    version && d[..4] == sum(d) && start(d).is_some()
}

/// The name that starts with its length at `at`.
fn name(d: &[u8], at: usize) -> Option<&str> {
    let n = u32_at(d, at)? as usize;
    let text = std::str::from_utf8(d.get(at + 4..at + 4 + n.min(200))?).ok()?;
    let id = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'/');
    (n <= 200 && text.contains('/') && text.bytes().all(id)).then_some(text)
}

/// What the game calls a weapon or a load, by the name in the file.
const WORDS: [(&str, &str); 22] = [
    ("settlermachinegun", "Settler machine gun"),
    ("regimemachinegun", "Authority machine gun"),
    ("regimerocketlauncher", "Rocket launcher"),
    ("plasmarifle", "Plasma rifle"),
    ("nailgun", "Nail gun"),
    ("fatmamma", "fat mammas"),
    ("buckshot_standard", "buckshot"),
    ("poprocket", "pop rockets"),
    ("doubletippedap", "double-tipped"),
    ("steeltip", "steel-tipped"),
    ("slowbigburst", "slow big burst"),
    ("clothrags", "Cloth rags"),
    ("electricalwirekit", "Electrical wire kit"),
    ("explosive_pack", "Explosive pack"),
    ("hardwarepacket", "Hardware packet"),
    ("mutantpheromones", "Mutant pheromones"),
    ("nanotriteconduit", "Nanotrite conduit"),
    ("rc_carkit", "RC car kit"),
    ("smallgears", "Small gears"),
    ("vial_blueshine", "Vial of blueshine"),
    ("feltrite_coupler", "Feltrite coupler"),
    ("feltrite_power_pack", "Feltrite power pack"),
];

fn word(id: &str, start: bool) -> String {
    if let Some((_, w)) = WORDS.iter().find(|w| w.0 == id) {
        return w.to_string();
    }
    let text = id.replace('_', " ");
    if start { text[..1].to_uppercase() + &text[1..] } else { text }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut at = Some(d).filter(|d| looks(d)).and_then(start).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    let mut seen: Vec<&str> = vec![];
    while at + 12 < d.len() {
        let Some(id) = name(d, at) else {
            at += 1;
            continue;
        };
        at += 4 + id.len();
        if at + 8 > d.len() || seen.contains(&id) {
            continue;
        }
        let (amount, place) = (be32(d, at), be32(d, at + 4));
        let parts: Vec<&str> = id.split('/').filter(|p| !p.is_empty()).collect();
        // What is loaded in a weapon has no place behind it.
        match parts[..] {
            ["ammo", weapon, load] if place == NO_PLACE && weapon != "vehicle" => {
                let name = format!("{}, {}", word(weapon, true), word(load, false));
                b.ranged(&["Ammo", &name], at, Kind::U32, 0, MOST_AMMO.max(amount.into()));
            }
            ["inventory", "currency", "currency_unit"] => {
                b.ranged(&["Money", "Dollars"], at, Kind::U32, 0, MOST_DOLLARS.max(amount.into()));
            }
            ["inventory", "currency", "race_certificates"] => b.info(&["Money", "Race certificates"], amount),
            ["inventory", "ingredients", what] => b.info(&["Ingredients", &word(what, true)], amount),
            _ => continue,
        }
        seen.push(id);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = [&[0; 4][..], &13u32.to_le_bytes(), b"1.1700.342015", &[7; 9]].concat();
        for (id, tail) in [
            ("weapon/fists", vec![1u32, NO_PLACE]),
            ("inventory/currency/currency_unit", vec![3_791, NO_PLACE]),
            ("ammo/pistol/standard", vec![400, NO_PLACE]),
            ("weapon/pistol", vec![1, 0]),
            ("ammo/pistol/fatboys", vec![6, 0x0100_0000]),
            ("ammo/regimemachinegun/doubletippedap", vec![12, NO_PLACE]),
            ("inventory/ingredients/clothrags", vec![999, NO_PLACE]),
        ] {
            d.extend((id.len() as u32).to_le_bytes());
            d.extend(id.bytes());
            d.extend(tail.iter().flat_map(|n| n.to_be_bytes()));
        }
        d.extend([0; 16]);
        fix(&mut d);
        d
    }

    #[test]
    fn dollars_and_ammo() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!((&doc.view["Ammo"]["Pistol, standard"], doc.view["Ammo"].get("Pistol, fatboys"), &doc.view["Ingredients"]["Cloth rags"]), (&400.into(), None, &999.into()));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Money/Dollars", 9_999.into()).unwrap();
        doc.set("/Ammo/Authority machine gun, double-tipped", 999.into()).unwrap();
        assert!(doc.set("/Ammo/Pistol, standard", 1_000.into()).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Money"]["Dollars"], &back.view["Ammo"]["Authority machine gun, double-tipped"]), (&9_999.into(), &999.into()));
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("inventory.rage", &sample(), 30);
    }
}
