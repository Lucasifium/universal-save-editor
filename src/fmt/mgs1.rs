//! Metal Gear Solid for the PlayStation: one 8 KiB block per save, which holds the same 0xA40 bytes
//! three times from 0x100 on. Each copy starts with its length and the CRC-32 of the rest.
//!
//! The places follow from the memory addresses in the cheat lists on almarsguides.com, checked
//! against public saves of the American, European and Integral releases. The first Japanese release
//! and the VR training data are laid out differently and are left alone.

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Metal Gear Solid (PlayStation) save";

const COPY: usize = 0xA40;
const COPIES: [usize; 3] = [0x100, 0x100 + COPY, 0x100 + 2 * COPY];
const HEALTH: usize = 0x156;
const HEALTH_MAX: usize = 0x158;
/// The life bar at its longest is 768; cheat devices go up to this.
const MAX_LIFE: i64 = 1024;
const AMMO: usize = 0x162;
const AMMO_MAX: usize = 0x176;
const WEAPONS: [&str; 10] = ["SOCOM", "FA-MAS", "Grenade", "Nikita", "Stinger", "Claymore", "C4", "Stun Grenade", "Chaff Grenade", "PSG1"];
const SUPPLIES: [(&str, usize, usize); 3] = [("Ration", 0x1A4, 0x1BA), ("Medicine", 0x1A6, 0x1BC), ("Diazepam", 0x1A8, 0x1BE)];
/// The gear that no door or scene of the story waits for.
const GEAR: [(&str, usize); 13] = [
    ("Scope", 0x18C),
    ("Cardboard Box A", 0x18E),
    ("Cardboard Box B", 0x190),
    ("Cardboard Box C", 0x192),
    ("Night Vision Goggles", 0x194),
    ("Thermal Goggles", 0x196),
    ("Gas Mask", 0x198),
    ("Body Armor", 0x19A),
    ("Ketchup", 0x19C),
    ("Stealth", 0x19E),
    ("Bandana", 0x1A0),
    ("Camera", 0x1A2),
    ("Mine Detector", 0x1B0),
];

fn crc(d: &[u8]) -> [u8; 4] {
    (!super::crc32_raw(!0, &d[COPIES[0] + 8..COPIES[1]])).to_le_bytes()
}

pub fn looks_like(d: &[u8]) -> bool {
    let first = COPIES[0]..COPIES[1];
    is_save(d, 1) && title(d).starts_with("MGS") && d[first.start..first.start + 4] == (COPY as u32).to_le_bytes() && d[first.start + 4..first.start + 8] == crc(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err("not a Metal Gear Solid save".into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Health"], HEALTH, Kind::I16, 1, MAX_LIFE);
    b.ranged(&["General", "Maximum health"], HEALTH_MAX, Kind::I16, 1, MAX_LIFE);
    let rows = WEAPONS.iter().enumerate().map(|(i, n)| ("Weapons", *n, AMMO + 2 * i, AMMO_MAX + 2 * i));
    for (group, name, now, most) in rows.chain(SUPPLIES.iter().map(|&(n, now, most)| ("Supplies", n, now, most))) {
        b.ranged(&[group, name, "Quantity"], now, Kind::I16, -1, 999);
        b.ranged(&[group, name, "Maximum"], most, Kind::I16, 0, 999);
    }
    for (name, at) in GEAR {
        b.pick(&["Gear", name], at, Kind::U16, &[("No".to_string(), 0xFFFF), ("Yes".to_string(), 1)]);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first. A quantity of -1 means that Snake doesn't have the item.")))
}

fn fix(d: &mut Vec<u8>) {
    let sum = crc(d);
    d[COPIES[0] + 4..COPIES[0] + 8].copy_from_slice(&sum);
    for at in &COPIES[1..] {
        d.copy_within(COPIES[0]..COPIES[1], *at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_reach_all_copies() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        d[4..7].copy_from_slice(b"MGS");
        d[0x100..0x102].copy_from_slice(&[0x40, 0x0A]);
        d[HEALTH] = 200;
        d[HEALTH_MAX + 1] = 1;
        d[AMMO..AMMO + 2].fill(0xFF);
        d[GEAR[9].1..GEAR[9].1 + 2].fill(0xFF);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Weapons/SOCOM/Quantity").unwrap(), -1);
        doc.set("/Weapons/SOCOM/Quantity", 50.into()).unwrap();
        doc.set("/Gear/Stealth", "Yes".into()).unwrap();
        assert!(doc.set("/Supplies/Ration/Quantity", 1000.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!(out[AMMO + 2 * COPY..AMMO + 2 * COPY + 2], [50, 0]);
        assert_eq!(out[COPIES[0]..COPIES[1]], out[COPIES[2]..COPIES[2] + COPY]);
        assert_eq!(parse(&out).unwrap().view.pointer("/Gear/Stealth").unwrap(), "Yes");
    }
}
