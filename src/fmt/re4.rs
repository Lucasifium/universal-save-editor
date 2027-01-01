//! Resident Evil 4 (2005) on the GameCube and the PlayStation 2.
//!
//! Both keep the same tables, little-endian on the PlayStation 2 and big-endian on the GameCube:
//! money and health, 384 items of twelve bytes, and at the end what the merchant sells, with the
//! highest level he tunes each weapon to. A CRC-32 (MSB first, from 0) of the whole file follows.
//!
//! An item is its number, a count (or, for a weapon, its four levels in four bits each, from
//! 0), the loaded rounds, and its place in the attaché case; the last byte is 1 while it is in
//! there. Item numbers after nipkownix/re4_tweaks (facts only).

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Resident Evil 4 (GameCube and PlayStation 2) save";

const ITEMS: usize = 384;
const LEVELS: usize = 32;

/// Where the tables of one version are.
struct Places {
    big_endian: bool,
    /// The bytes the checksum covers; it follows them.
    data: std::ops::Range<usize>,
    money: usize,
    /// Health and most health of Leon, then of Ashley.
    health: usize,
    items: usize,
    levels: usize,
}

const PS2: Places = Places { big_endian: false, data: 0..0xA55C, money: 0x2C, health: 0x36, items: 0x3524, levels: 0xA458 };
/// A .gci file: the 64-byte header of the card comes first.
const GCI: Places = Places { big_endian: true, data: 0x40..0xEB38, money: 0x208C, health: 0x2098, items: 0x5770, levels: 0xEA14 };

impl Places {
    fn u16(&self, d: &[u8], at: usize) -> u16 {
        let b = [d[at], d[at + 1]];
        if self.big_endian { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }
    }

    fn check(&self, crc: u32) -> [u8; 4] {
        if self.big_endian { crc.to_be_bytes() } else { crc.to_le_bytes() }
    }
}

fn crc(d: &[u8]) -> u32 {
    super::crc32_msb(0, d)
}

fn places(d: &[u8]) -> Option<&'static Places> {
    let p = if d.len() == 42_336 {
        &PS2
    } else if d.len() == 0x10040 && d.starts_with(b"G4B") {
        &GCI
    } else {
        return None;
    };
    let ids = (0..ITEMS).map(|i| p.u16(d, p.items + 12 * i));
    (ids.into_iter().all(|id| id == 0xFFFF || id & 0x7FFF <= 0x110) && d[p.data.end..p.data.end + 4] == p.check(crc(&d[p.data.clone()]))).then_some(p)
}

pub fn looks(d: &[u8]) -> bool {
    places(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = places(d).ok_or(problem!(OtherFile, "not a Resident Evil 4 save"))?;
    let mut b = Builder::new(d);
    b.big_endian = p.big_endian;
    b.ranged(&["General", "Pesetas"], p.money, Kind::U32, 0, 99_999_999);
    for (i, (who, most)) in [("Leon", 2400), ("Ashley", 1200)].into_iter().enumerate() {
        let (now, full) = (p.u16(d, p.health + 4 * i), p.u16(d, p.health + 4 * i + 2));
        b.ranged(&["General", &format!("{who}: health")], p.health + 4 * i, Kind::U16, 1, i64::from(full.max(now)));
        b.ranged(&["General", &format!("{who}: maximum health")], p.health + 4 * i + 2, Kind::U16, most / 2, i64::from(full).max(most));
    }
    carried(&mut b, d, p, 0, |name| name.to_string(), true);
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first. A weapon can be tuned as far as the merchant offers in this save.")))
}

/// What the hero carries, in a save whose tables start `base` bytes in; `named` words the row of an
/// item. Without `case`, only the weapons and treasures.
fn carried(b: &mut Builder, d: &[u8], p: &Places, base: usize, named: impl Fn(&str) -> String, case: bool) {
    let tuned = |id: u16| (0..LEVELS).map(|i| base + p.levels + 8 * i).find(|&at| p.u16(d, at) == id).map(|at| [d[at + 2], d[at + 3], d[at + 4], d[at + 5]]);
    let mut seen = std::collections::HashMap::new();
    for i in 0..ITEMS {
        let at = base + p.items + 12 * i;
        let (id, count) = (p.u16(d, at), p.u16(d, at + 2));
        let Some((_, name, what)) = NAMES.iter().find(|n| n.0 == id) else { continue };
        let list = match what {
            What::Weapon => "Weapons",
            What::Treasure => "Treasures",
            _ if !case => continue,
            _ => "Attaché case",
        };
        let n = seen.entry(id).and_modify(|n| *n += 1).or_insert(1);
        let name = named(&if *n == 1 { name.to_string() } else { format!("{name} ({n})") });
        match what {
            What::Weapon => {
                let levels = tuned(id);
                for (k, part) in ["Firepower", "Firing speed", "Reload speed", "Capacity"].into_iter().enumerate() {
                    let now = i64::from(count >> (4 * k) & 0xF) + 1;
                    match levels {
                        Some(top) => _ = b.bits(&[list, &name, part], at + 2, Kind::U16, 4 * k as u32, 4, 1, 1, i64::from(top[k]).clamp(1, 16).max(now)),
                        None => b.info(&[list, &name, part], now),
                    }
                }
            }
            What::Ammo(most) => _ = b.ranged(&[list, &name, "Quantity"], at + 2, Kind::U16, 1, i64::from(*most.max(&count))),
            What::Treasure => _ = b.ranged(&[list, &name, "Quantity"], at + 2, Kind::U16, 1, OPEN),
            What::One => b.info(&[list, &name, "Quantity"], count),
        }
    }
}

/// The weapons and treasures of a slot of the 2007 PC version, which is a whole PlayStation 2 save.
pub(super) fn weapons_and_treasures(b: &mut Builder, d: &[u8], base: usize, slot: &str) {
    carried(b, d, &PS2, base, |name| format!("{name} ({slot})"), false);
}

fn fix(d: &mut Vec<u8>) {
    let p = if d.len() == 42_336 { &PS2 } else { &GCI };
    let sum = p.check(crc(&d[p.data.clone()]));
    d[p.data.end..p.data.end + 4].copy_from_slice(&sum);
}

#[derive(Clone, Copy)]
enum What {
    Weapon,
    /// Rounds, with how many go in one stack.
    Ammo(u16),
    /// Sold to the merchant.
    Treasure,
    /// Takes one place each: healing items, grenades, scopes and stocks.
    One,
}

use What::{Ammo, One, Treasure, Weapon};

/// Everything the screen shows; key items, files, maps and bottle caps are left out.
const NAMES: &[(u16, &str, What)] = &[
    (0, "Magnum Ammo", Ammo(10)),
    (1, "Hand Grenade", One),
    (2, "Incendiary Grenade", One),
    (3, "Matilda", Weapon),
    (4, "Handgun Ammo", Ammo(50)),
    (5, "First Aid Spray", One),
    (6, "Green Herb", One),
    (7, "Rifle Ammo", Ammo(10)),
    (8, "Chicken Egg", One),
    (9, "Brown Chicken Egg", One),
    (10, "Gold Chicken Egg", One),
    (14, "Flash Grenade", One),
    (16, "Bowgun", Weapon),
    (17, "Bowgun Bolts", Ammo(20)),
    (18, "Mixed Herbs (G+G)", One),
    (19, "Mixed Herbs (G+G+G)", One),
    (20, "Mixed Herbs (G+R)", One),
    (21, "Mixed Herbs (G+R+Y)", One),
    (22, "Mixed Herbs (G+Y)", One),
    (23, "Rocket Launcher (Special)", One),
    (24, "Shotgun Shells", Ammo(15)),
    (25, "Red Herb", One),
    (26, "Handcannon Ammo", Ammo(10)),
    (28, "Yellow Herb", One),
    (32, "TMP Ammo", Ammo(100)),
    (33, "Punisher", Weapon),
    (35, "Handgun", Weapon),
    (37, "Red9", Weapon),
    (39, "Blacktail", Weapon),
    (41, "Broken Butterfly", Weapon),
    (42, "Killer7", Weapon),
    (44, "Shotgun", Weapon),
    (45, "Striker", Weapon),
    (46, "Rifle", Weapon),
    (47, "Rifle (semi-auto)", Weapon),
    (48, "TMP", Weapon),
    (52, "Chicago Typewriter", Weapon),
    (53, "Rocket Launcher", One),
    (54, "Mine Thrower", Weapon),
    (55, "Handcannon", Weapon),
    (65, "P.R.L. 412", Weapon),
    (66, "Stock (Red9)", One),
    (67, "Stock (TMP)", One),
    (68, "Scope (Rifle)", One),
    (69, "Scope (semi-auto rifle)", One),
    (70, "Mine-Darts", Ammo(5)),
    (71, "Shotgun (Ada)", Weapon),
    (83, "Chicago Typewriter (Ada)", Weapon),
    (86, "Velvet Blue", Treasure),
    (87, "Spinel", Treasure),
    (88, "Pearl Pendant", Treasure),
    (89, "Brass Pocket Watch", Treasure),
    (90, "Elegant Headdress", Treasure),
    (91, "Antique Pipe", Treasure),
    (92, "Gold Bangle with Pearls", Treasure),
    (93, "Amber Ring", Treasure),
    (94, "Beerstein", Treasure),
    (95, "Green Catseye", Treasure),
    (96, "Red Catseye", Treasure),
    (97, "Yellow Catseye", Treasure),
    (98, "Beerstein (Green)", Treasure),
    (99, "Beerstein (Red)", Treasure),
    (100, "Beerstein (Yellow)", Treasure),
    (101, "Beerstein (Green+Red)", Treasure),
    (102, "Beerstein (Green+Yellow)", Treasure),
    (103, "Beerstein (Red+Yellow)", Treasure),
    (104, "Beerstein (Green+Red+Yellow)", Treasure),
    (109, "Infinite Launcher", One),
    (112, "Staff of Royalty", Treasure),
    (119, "Ruby", Treasure),
    (137, "Dirty Pearl Pendant", Treasure),
    (138, "Dirty Brass Pocket Watch", Treasure),
    (143, "Gold Bangle", Treasure),
    (144, "Elegant Perfume Bottle", Treasure),
    (145, "Mirror with Pearls and Rubies", Treasure),
    (147, "Elegant Chessboard", Treasure),
    (148, "Riot Gun", Weapon),
    (149, "Black Bass", One),
    (150, "Hourglass with Gold Decor", Treasure),
    (151, "Black Bass (L)", One),
    (152, "Illuminados Pendant", Treasure),
    (154, "Crown", Treasure),
    (155, "Crown Jewel", Treasure),
    (156, "Royal Insignia", Treasure),
    (157, "Crown with Jewel", Treasure),
    (158, "Crown with Insignia", Treasure),
    (159, "Salazar Family Crown", Treasure),
    (161, "Emerald", Treasure),
    (168, "Mixed Herbs (R+Y)", One),
    (170, "Scope (Mine Thrower)", One),
    (184, "Butterfly Lamp", Treasure),
    (185, "Green Eye", Treasure),
    (186, "Red Eye", Treasure),
    (187, "Blue Eye", Treasure),
    (188, "Butterfly Lamp (Green)", Treasure),
    (189, "Butterfly Lamp (Red)", Treasure),
    (190, "Butterfly Lamp (Blue)", Treasure),
    (191, "Butterfly Lamp (Green+Red)", Treasure),
    (192, "Butterfly Lamp (Green+Blue)", Treasure),
    (193, "Butterfly Lamp (Red+Blue)", Treasure),
    (194, "Butterfly Lamp (Green+Red+Blue)", Treasure),
    (197, "Infrared Scope", One),
    (198, "Elegant Mask", Treasure),
    (199, "Green Gem", Treasure),
    (200, "Red Gem", Treasure),
    (201, "Purple Gem", Treasure),
    (202, "Elegant Mask (Green)", Treasure),
    (203, "Elegant Mask (Red)", Treasure),
    (204, "Elegant Mask (Purple)", Treasure),
    (205, "Elegant Mask (Green+Red)", Treasure),
    (206, "Elegant Mask (Green+Purple)", Treasure),
    (207, "Elegant Mask (Red+Purple)", Treasure),
    (208, "Elegant Mask (Green+Red+Purple)", Treasure),
    (209, "Golden Lynx", Treasure),
    (210, "Green Stone of Judgement", Treasure),
    (211, "Red Stone of Faith", Treasure),
    (212, "Blue Stone of Treason", Treasure),
    (213, "Golden Lynx (Green)", Treasure),
    (214, "Golden Lynx (Red)", Treasure),
    (215, "Golden Lynx (Blue)", Treasure),
    (216, "Golden Lynx (Green+Red)", Treasure),
    (217, "Golden Lynx (Green+Blue)", Treasure),
    (218, "Golden Lynx (Red+Blue)", Treasure),
    (219, "Golden Lynx (Green+Red+Blue)", Treasure),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(p: &Places, len: usize) -> Vec<u8> {
        let mut d = vec![0; len];
        if p.big_endian {
            d[..4].copy_from_slice(b"G4BE");
        }
        let put = |d: &mut Vec<u8>, at: usize, v: u16| d[at..at + 2].copy_from_slice(&if p.big_endian { v.to_be_bytes() } else { v.to_le_bytes() });
        for (i, v) in [1200, 2400, 600, 600].into_iter().enumerate() {
            put(&mut d, p.health + 2 * i, v);
        }
        for i in 0..ITEMS {
            put(&mut d, p.items + 12 * i, 0xFFFF);
        }
        for (i, (id, n)) in [(35, 0x0000), (4, 43), (87, 6), (5, 1), (55, 0x6206)].into_iter().enumerate() {
            put(&mut d, p.items + 12 * i, id);
            put(&mut d, p.items + 12 * i + 2, n);
        }
        put(&mut d, p.levels, 35);
        d[p.levels + 2..p.levels + 6].copy_from_slice(&[7, 3, 3, 6]);
        fix(&mut d);
        d
    }

    #[test]
    fn both_versions() {
        for (p, len) in [(&PS2, 42_336), (&GCI, 0x10040)] {
            let d = blank(p, len);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/General/Pesetas", 1_000_000.into()).unwrap();
            doc.set("/Weapons/Handgun/Firepower", 7.into()).unwrap();
            doc.set("/Weapons/Handgun/Capacity", 6.into()).unwrap();
            assert!(doc.set("/Weapons/Handgun/Firing speed", 4.into()).is_err());
            assert!(doc.set("/Attaché case/Handgun Ammo/Quantity", 51.into()).is_err());
            doc.set("/Treasures/Spinel/Quantity", 99.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            assert_eq!(p.u16(&out, p.items + 2), 0x5006);
            assert_eq!(parse(&out).unwrap().view.pointer("/Weapons/Handcannon/Firepower"), Some(&7.into()));
            let mut bad = out.clone();
            bad[p.money] ^= 1;
            assert!(!looks(&bad));
        }
    }
}
