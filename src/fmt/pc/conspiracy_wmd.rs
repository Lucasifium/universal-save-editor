//! Conspiracy: Weapons of Mass Destruction saves (`CWMD.sav`): the weapons carried and their
//! ammunition.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Conspiracy: Weapons of Mass Destruction save";
const LEN: usize = 916;
const MISSION: usize = 0x38;
/// The table of best scores starts with this one.
const BEST: usize = 0x4C;
const WEAPONS: usize = 0x1BC;
const WEAPON: usize = 24;
const NAME: usize = 20;
/// The most ammunition in public saves.
const MOST_AMMO: i64 = 220;

fn weapon(d: &[u8], slot: usize) -> Option<String> {
    let name = &d[WEAPONS + WEAPON * slot..][..NAME];
    let name = name.split(|b| *b == 0).next()?;
    let plain = !name.is_empty() && name.len() < NAME && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    plain.then(|| {
        let name = String::from_utf8_lossy(name);
        name.trim_start_matches("Weapon_").trim_end_matches("_Player").replace('_', " ")
    })
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && le32(d, 0) == 0 && d[BEST..BEST + 8] == *b"\x40\x0D\x03\x00HDD\x00" && le32(d, MISSION) <= 20 && weapon(d, 0).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for slot in 0..4 {
        let Some(name) = weapon(d, slot) else { continue };
        let row = (slot + 1).to_string();
        let at = WEAPONS + WEAPON * slot + NAME;
        b.info(&["Weapons", &row, tx("Weapon")], name);
        b.ranged(&["Weapons", &row, tx("Ammo")], at, Kind::U32, 0, MOST_AMMO.max(le32(d, at).into()));
    }
    b.info(&["Save", tx("Missions finished")], le32(d, MISSION));
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        d[MISSION] = 2;
        d[BEST..BEST + 8].copy_from_slice(b"\x40\x0D\x03\x00HDD\x00");
        d[WEAPONS..WEAPONS + 13].copy_from_slice(b"Pistol_Player");
        d[WEAPONS + NAME] = 53;
        d[WEAPONS + WEAPON..WEAPONS + WEAPON + 14].copy_from_slice(b"Weapon_Autogun");
        d[WEAPONS + WEAPON + NAME] = 207;
        d
    }

    #[test]
    fn ammo() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Weapons"]["2"], serde_json::json!({"Weapon": "Autogun", "Ammo": 207}));
        doc.set("/Weapons/1/Ammo", 220.into()).unwrap();
        assert!(doc.set("/Weapons/1/Ammo", 221.into()).is_err());
        assert_eq!(le32(&doc.to_bytes().unwrap(), WEAPONS + NAME), 220);
        assert!(!looks(&vec![0; LEN]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CWMD.sav", &sample(), 30);
    }
}
