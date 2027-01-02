//! Constantine saves: `Profile_<name>_PlayerState.dpt` and `Profile_<name>_GroupState.dat` in the
//! folder of a saved game. Both hold the hero's health and the weapons with their ammunition.

use super::super::bytes::{f32_at, i32_at, le32};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Constantine save";
/// The length of each file and where the health stands in it.
const FILES: [(usize, usize); 2] = [(1_224, 0x168), (2_052, 0x2C)];
/// After the health: the weapons, twelve bytes each (number, ammunition, a mode), empty ones -1.
const WEAPONS: usize = 20;
const SLOTS: usize = 15;
const MOST_AMMO: i64 = 99;

fn place(d: &[u8]) -> Option<usize> {
    let at = FILES.iter().find(|f| f.0 == d.len())?.1;
    let f = |i: usize| f32_at(d, at + 4 * i);
    let health = f(0)? > 0.0 && f(0)? <= 100.0 && f(1)? == 1.0 && (0.0..=100.0).contains(&f(2)?) && f(3)? == 1.0;
    let number = |i: usize| i32_at(d, at + WEAPONS + 12 * i);
    let weapons = number(0) == Some(7) && (0..SLOTS).all(|i| number(i).is_some_and(|n| (-1..64).contains(&n)));
    (health && weapons).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    place(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = place(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Constantine", tx("Health")], at, Kind::F32, 1, 100);
    for i in 0..SLOTS {
        let slot = at + WEAPONS + 12 * i;
        let number = le32(d, slot);
        let ammo = i32_at(d, slot + 4).unwrap_or(-1);
        if number < 64 && (0..=1_000).contains(&ammo) {
            b.ranged(&["Ammo", &format!("{} {number}", tx("Weapon"))], slot + 4, Kind::U32, 0, MOST_AMMO.max(ammo.into()));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample((len, at): (usize, usize)) -> Vec<u8> {
        let mut d = vec![0; len];
        for (i, v) in [98.2f32, 1.0, 100.0, 1.0, 0.875].into_iter().enumerate() {
            d[at + 4 * i..at + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        for i in 0..SLOTS {
            let (number, ammo) = [(7, 99), (10, 35), (14, 65_529)].get(i).copied().unwrap_or((-1i32, 0i32));
            let slot = at + WEAPONS + 12 * i;
            d[slot..slot + 4].copy_from_slice(&number.to_le_bytes());
            d[slot + 4..slot + 8].copy_from_slice(&ammo.to_le_bytes());
        }
        d
    }

    #[test]
    fn health_and_ammo() {
        for file in FILES {
            let d = sample(file);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Ammo"], serde_json::json!({"Weapon 7": 99, "Weapon 10": 35}));
            doc.set("/Constantine/Health", 100.into()).unwrap();
            doc.set("/Ammo/Weapon 10", 99.into()).unwrap();
            assert!(doc.set("/Ammo/Weapon 10", 100.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!((f32_at(&out, file.1), le32(&out, file.1 + WEAPONS + 16)), (Some(100.0), 99));
            assert!(!looks(&vec![0; file.0]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Profile_A_PlayerState.dpt", &sample(FILES[0]), 30);
    }
}
