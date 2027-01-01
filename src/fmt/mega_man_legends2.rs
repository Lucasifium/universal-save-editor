//! Mega Man Legends 2 for the PlayStation, one 8 KiB block per save. Zenny is at 0x200, the gear Mega
//! Man wears from 0x2A4, his buster parts from 0x2BC and the upgrade levels of his weapons from
//! 0x2F0. The 32-bit word at 0x27C is the sum of the words from 0x200 up to it.
//!
//! The numbers of the gear, weapons and buster parts come from the cheat lists at almarsguides.com;
//! the places were worked out from public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Mega Man Legends 2 save";

const DATA: usize = 0x200;
const SUM: usize = 0x27C;
const EQUIPPED_WEAPON: usize = 0x2A4;
const HELMET: usize = 0x2B4;
const EQUIPPED_PARTS: usize = 0x2B8;
const PARTS: usize = 0x2BC;
const BUSTER: usize = 0x2F0;
const WEAPON_LEVELS: usize = 0x2F8;
const HELMETS: [&str; 3] = ["(empty)", "Normal Helmet", "Padded Helmet"];
const SHOES: [&str; 6] = ["(empty)", "Jet Skates", "Hydrojets", "Asbestos Shoes", "Cleated Shoes", "Hover Shoes"];
const ARMOR: [&str; 8] = ["(empty)", "Normal Armor", "Padded Armor", "Padded Armor Omega", "Link Armor", "Link Armor Omega", "Kevlar Armor", "Kevlar Armor Omega"];
const WEAPONS: [&str; 18] = [
    "Lifter", "Kick", "Mega Buster", "Crusher", "Buster Cannon", "Hyper Shell", "Homing Missile", "Ground Crawler", "Vacuum Arm", "Reflector Arm", "Shield Arm", "Blade Arm", "Shining Laser", "Machinegun Arm",
    "Spread Buster", "Aqua Blaster", "Hunter Seeker", "Drill Arm",
];
/// The first weapon with a record of its own at `WEAPON_LEVELS`.
const FIRST_WEAPON: usize = 3;
#[rustfmt::skip]
const PART_NAMES: [&str; 32] = [
    "(empty)", "Power Raiser", "Power Raiser Alpha", "Power Raiser Omega", "Turbo Charger", "Turbo Charger Alpha", "Turbo Charger Omega", "Range Booster", "Range Booster Alpha", "Range Booster Omega",
    "Rapid Fire", "Rapid Fire Alpha", "Rapid Fire Omega", "Blaster Unit", "Buster Unit", "Power Blaster", "Sniper Unit", "Autofire Unit", "Blaster Unit Omega", "Buster Unit Omega", "Power Blaster Omega",
    "Sniper Unit Omega", "Autofire Unit Omega", "Upgrade Pack", "Booster Pack", "Energizer Pack", "Upgrade Pack Omega", "Booster Pack Omega", "Energizer Pack Omega", "Accessory Pack", "Accessory Pack Alpha",
    "Accessory Pack Omega",
];

fn sum(d: &[u8]) -> u32 {
    d[DATA..SUM].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])))
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).contains("LEGENDS2") && d[SUM..SUM + 4] == sum(d).to_le_bytes()
}

fn choices(names: &[&str], first: usize) -> Choices {
    Choices::new(&names.iter().enumerate().skip(first).map(|(i, n)| ((*n).to_string(), i as u64)).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Mega Man Legends 2 save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Zenny"], DATA, Kind::U32, 0, 9_999_999);
    for (k, (part, names)) in [("Helmet", &HELMETS[..]), ("Shoes", &SHOES[..]), ("Armor", &ARMOR[..])].into_iter().enumerate() {
        b.pick_from(&["Equipment", part], HELMET + k, Kind::U8, &choices(names, 0));
    }
    b.pick_from(&["Equipment", "Special weapon"], EQUIPPED_WEAPON, Kind::U8, &choices(&WEAPONS, 0));
    let parts = choices(&PART_NAMES, 0);
    for k in 0..3 {
        b.pick_from(&["Equipment", &format!("Buster part {}", k + 1)], EQUIPPED_PARTS + k, Kind::U8, &parts);
    }
    for (k, name) in ["Attack", "Energy", "Range", "Rapid"].iter().enumerate() {
        b.ranged(&["Mega Buster", name], BUSTER + k, Kind::U8, 0, 7);
    }
    for (i, weapon) in WEAPONS.iter().enumerate().skip(FIRST_WEAPON) {
        for (k, name) in ["Attack", "Energy", "Range", "Rapid", "Special"].iter().enumerate() {
            b.ranged(&["Weapon upgrades", weapon, name], WEAPON_LEVELS + (i - FIRST_WEAPON) * 8 + k, Kind::U8, 0, 3);
        }
    }
    for i in 0..PART_NAMES.len() - 1 {
        b.pick_from(&["Buster parts", &format!("Item slot {}", i + 1), "Part"], PARTS + i, Kind::U8, &parts);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    let v = sum(d);
    d[SUM..SUM + 4].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, c) in b"LEGENDS2".iter().enumerate() {
            let w: u16 = if *c == b'2' { 0x8251 } else { 0x8260 + u16::from(c - b'A') };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        d[DATA..DATA + 4].copy_from_slice(&70u32.to_le_bytes());
        d[HELMET] = 2;
        d[WEAPON_LEVELS + 9 * 8] = 1;
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Equipment/Helmet").unwrap(), "Padded Helmet");
        assert_eq!(doc.view.pointer("/Weapon upgrades/Shining Laser/Attack").unwrap(), 1);
        doc.set("/General/Zenny", 500_000.into()).unwrap();
        doc.set("/Buster parts/Item slot 31/Part", "Accessory Pack Omega".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((out[PARTS + 30], &out[DATA..DATA + 4]), (31, &500_000u32.to_le_bytes()[..]));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
