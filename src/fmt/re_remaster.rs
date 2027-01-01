//! Resident Evil HD Remaster (`biodata.bin`) and Resident Evil 0 HD Remaster (`data0.bin`), on PC
//! and Switch.
//!
//! The whole file is Blowfish in little-endian words, each 8-byte block on its own. Inside: a
//! 0x40-byte head with the size of the table at 8 and, at 0xC, the SHA-1 of everything from
//! 0x40 on (each word turned around), then a table of where each part starts. A part begins with
//! the inverted CRC-32 of its name (`GAMEDATA0` is the first save), 12, the size of its data and 0.
//!
//! The Switch files are not encrypted and have no hash: a 0x10-byte head with the size of the
//! table at 8, then the table (64-bit places) and the same parts.
//!
//! Key and hash place from save-decrypters (GPL-3.0); Resident Evil items and the pairs they are
//! kept in from BhdTool (GPL-3.0); Resident Evil 0 values, in the order the GameCube version has
//! them, from game-tools-collection (MIT); their health from apollo-patches (GPL-3.0).

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::{Rules, TreeDoc};
use blowfish::cipher::{Block, BlockDecrypt, BlockEncrypt, KeyInit};
use blowfish::BlowfishLE;
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::sync::Arc;

pub const KIND_RE1: &str = "Resident Evil HD Remaster save";
pub const KIND_RE0: &str = "Resident Evil 0 HD Remaster save";
const KEY: &[u8] = b"SBmdYgEamc=#sA0)Mhs9#>/4iiXbMPxW";
const HEAD: usize = 0x40;
const HASH: usize = 0xC;

fn cipher() -> BlowfishLE {
    BlowfishLE::new_from_slice(KEY).expect("the key fits")
}

fn sha(p: &[u8]) -> [u8; 20] {
    let mut h: [u8; 20] = Sha1::digest(&p[HEAD..]).into();
    h.chunks_exact_mut(4).for_each(<[u8]>::reverse);
    h
}

fn decrypt(d: &[u8]) -> Vec<u8> {
    let c = cipher();
    let mut p = d.to_vec();
    p.chunks_exact_mut(8).for_each(|b| c.decrypt_block(Block::<BlowfishLE>::from_mut_slice(b)));
    p
}

/// The plain file, if it is one of these and its hash is right.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 0x1000 || d.len() % 8 != 0 || d.len() > 16 << 20 {
        return None;
    }
    let head = decrypt(&d[..16]);
    let table = u32_at(&head, 8)?;
    if u32_at(&head, 0) != Some(1) || !(4..=0x100).contains(&table) || table % 4 != 0 {
        return None;
    }
    let p = decrypt(d);
    (p[HASH..HASH + 20] == sha(&p)).then_some(p)
}

/// Is this a plain Switch file: 0, 1, the size of the table, and a table that leads to saves?
fn switch(d: &[u8]) -> bool {
    let table = u32_at(d, 8).unwrap_or(0) as usize;
    d.len() >= 0x1000
        && d.len() <= 16 << 20
        && u32_at(d, 0) == Some(0)
        && u32_at(d, 4).is_some_and(|v| v <= 1)
        && (8..=0x200).contains(&table)
        && table % 8 == 0
        && u32_at(d, 0xC) == Some(0)
        && (!saves(d, RE1_SIZE, true).is_empty() || !saves(d, RE0_SIZE, true).is_empty())
}

fn close(p: &mut Vec<u8>) {
    let h = sha(p);
    p[HASH..HASH + 20].copy_from_slice(&h);
    let c = cipher();
    p.chunks_exact_mut(8).for_each(|b| c.encrypt_block(Block::<BlowfishLE>::from_mut_slice(b)));
}

/// The parts that are saves: their number (from 1) and where each starts.
fn saves(p: &[u8], size: u32, switch: bool) -> Vec<(usize, usize)> {
    let width = if switch { 8 } else { 4 };
    let table = if switch { 0x10 } else { HEAD };
    let count = u32_at(p, 8).unwrap_or(0) as usize / width;
    let mut out: Vec<(usize, usize)> = (0..count.min(64))
        .filter_map(|i| {
            if switch && u32_at(p, table + width * i + 4)? != 0 {
                return None;
            }
            let at = u32_at(p, table + width * i)? as usize;
            if u32_at(p, at + 4)? != 12 || u32_at(p, at + 8)? != size || p.len().saturating_sub(at) < size as usize {
                return None;
            }
            let name = u32_at(p, at)?;
            let n = (0..32).find(|n| super::sums::crc32_raw(!0, format!("GAMEDATA{n}").as_bytes()) == name)?;
            Some((n + 1, at))
        })
        .collect();
    out.sort_unstable();
    out
}

const EMPTY: &str = "(empty)";
/// The most of any item.
const MOST: i64 = 250;

/// One kind of item: its number, name, and the most a slot is given here. 0: the count is only
/// shown. Things with `swap` take one slot and can stand in for each other.
#[derive(Debug)]
struct Item {
    id: u32,
    name: &'static str,
    most: i64,
    swap: bool,
}

const fn item(id: u32, name: &'static str) -> Item {
    Item { id, name, most: 0, swap: false }
}
const fn arm(id: u32, name: &'static str) -> Item {
    Item { id, name, most: 99, swap: false }
}
const fn use_up(id: u32, name: &'static str) -> Item {
    Item { id, name, most: 99, swap: true }
}
const fn ammo(id: u32, name: &'static str) -> Item {
    Item { id, name, most: MOST, swap: true }
}

/// Resident Evil HD Remaster. Key items only show their number.
#[rustfmt::skip]
const RE1_ITEMS: &[Item] = &[
    item(1, "Knife (Jill)"), item(2, "Knife (Chris)"), item(3, "Handgun"), item(4, "Self-Defense Gun"), item(5, "Samurai Edge"),
    item(6, "Shotgun"), item(7, "Grenade Launcher (grenades)"), item(8, "Grenade Launcher (acid)"), item(9, "Grenade Launcher (incendiary)"),
    item(10, "Rocket Launcher"), item(11, "Magnum Revolver"), item(12, "Flamethrower"), item(13, "Assault Shotgun"),
    item(14, "Infinite Rocket Launcher"), item(15, "Barry's Magnum"),
    ammo(16, "Grenade Shells"), ammo(17, "Handgun Magazine"), ammo(18, "Shotgun Shells"), ammo(19, "Acid Rounds"), ammo(20, "Incendiary Shells"),
    item(21, "Golden Arrow"), item(22, "Book of Curses"), item(23, "Coin"), item(24, "Collar"), ammo(25, "Magnum Rounds"), item(26, "Brooch"),
    item(27, "Fuel Canteen"), item(28, "Arrowhead"), item(29, "Imitation of a Key"), item(30, "Gallery Key"), item(31, "Fuel Capsule (armed)"),
    item(32, "Musical Score"), use_up(33, "First Aid Spray"), use_up(34, "Green Herb"), use_up(35, "Red Herb"), use_up(36, "Blue Herb"),
    use_up(37, "Mixed Herbs (2 green)"), use_up(38, "Mixed Herbs (3 green)"), use_up(39, "Mixed Herbs (green, red)"),
    use_up(40, "Mixed Herbs (green, red, blue)"), use_up(41, "Mixed Herbs (green, blue)"), use_up(42, "Mixed Herbs (2 green, blue)"),
    item(43, "Lockpick"), item(44, "Small Key"), item(45, "Sword Key"), item(46, "Armor Key"), item(47, "Shield Key"), item(48, "Helmet Key"),
    item(49, "Key to 001"), item(50, "Key to 003"), item(51, "Medal of Eagle"), item(52, "Medal of Wolf"), item(53, "Stone and Metal Object"),
    item(54, "Power Area Key"), item(55, "Master Key"), item(56, "Star Crest"), item(57, "Wind Crest"), item(58, "Sun Crest"), item(59, "Moon Crest"),
    item(60, "Square Crank"), item(61, "Hex Crank"), item(62, "Closet Key"), item(63, "Emblem Key"), item(64, "Stone Ring"), item(65, "Metal Object"),
    item(66, "Survival Knife"), item(67, "Battery"), use_up(68, "Ink Ribbon"), item(69, "Wooden Emblem"), item(70, "Golden Emblem"),
    item(71, "Sheet Music"), item(72, "Red Jewel"), item(73, "Blue Jewel"), item(74, "Yellow Jewel"), item(75, "Broken Shotgun"), item(76, "Chemical"),
    item(77, "Lighter"), item(78, "Serum"), item(79, "Radio"), item(80, "Empty Bottle"), item(81, "Water"), item(82, "UMB No. 3"), item(83, "NP-004"),
    item(84, "Yellow-6"), item(85, "UMB No. 7"), item(86, "UMB No. 10"), item(87, "VP-017"), item(88, "V-JOLT"), item(90, "Red Book"),
    item(91, "Last Book, Vol. 1"), item(92, "Last Book, Vol. 2"), item(93, "MO Disk 1"), item(94, "MO Disk 2"), item(95, "MO Disk 3"),
    item(96, "Dog Whistle"), item(97, "Fuse Unit"), item(98, "Capsule"), item(99, "Jewelry Box (stone ring)"), item(100, "Insecticide Spray"),
    item(101, "First Aid Box (spray)"), item(102, "Jewelry Box (brooch)"), item(103, "Jewelry Box (mask)"), item(104, "First Aid Box (green herb)"),
    item(105, "First Aid Box (blue herb)"), item(106, "Signal Rockets"), item(107, "Broken Flamethrower"), item(108, "Wooden Mount"),
    item(109, "Slide Filter"), item(110, "Control Room Key"), item(111, "Fuel Capsule (empty)"), use_up(112, "Dagger"), use_up(113, "Flash Grenade"),
    item(114, "Stun Gun"), item(115, "Bee Specimen"), item(116, "Lure of a Bee"), item(117, "Fishhook"), item(118, "Lure of a Bee (fishhook)"),
    item(119, "X-ray 1"), item(120, "X-ray 2"), use_up(121, "Battery Pack"), item(122, "Shaft"), item(123, "Cylinder"), item(124, "Cylinder Shaft"),
    item(125, "Death Mask (no eyes, nose or mouth)"), item(126, "Death Mask (no eyes)"), item(127, "Death Mask (no nose)"),
];
const RE1_SIZE: u32 = 0xDF20;
/// What is carried, then the item box: pairs of item and count.
const RE1_CARRIED: usize = 0x84A0;
const RE1_BOX: usize = 0x84E0;
const RE1_BOX_END: usize = 0x8CE0;

/// Resident Evil 0 HD Remaster.
#[rustfmt::skip]
const RE0_ITEMS: &[Item] = &[
    item(0x02, "Knife"), arm(0x03, "Handgun (Billy)"), arm(0x04, "Handgun (Rebecca)"), arm(0x05, "Hunting Gun"), arm(0x06, "Shotgun"),
    arm(0x07, "Grenade Launcher (grenades)"), arm(0x08, "Grenade Launcher (napalm)"), arm(0x09, "Grenade Launcher (acid)"), arm(0x0A, "Magnum"),
    arm(0x0B, "Sub-Machinegun"), use_up(0x0E, "Molotov Cocktail"), arm(0x11, "Custom Handgun (Billy)"), arm(0x13, "Custom Handgun (Rebecca)"),
    arm(0x16, "Magnum Revolver"), item(0x17, "Rocket Launcher"), item(0x1A, "Handgun Parts"),
    ammo(0x20, "Handgun Ammo"), ammo(0x21, "Shotgun Ammo"), ammo(0x22, "Magnum Ammo"), ammo(0x23, "Grenades"), ammo(0x24, "Acid Grenades"),
    ammo(0x25, "Napalm Grenades"), item(0x26, "Empty Bottle"), item(0x27, "Gas Tank"), ammo(0x28, "Machinegun Ammo"),
    use_up(0x2B, "Green Herb"), use_up(0x2C, "Blue Herb"), use_up(0x2D, "Red Herb"), use_up(0x2E, "Mixed Herbs (2 green)"),
    use_up(0x2F, "Mixed Herbs (3 green)"), use_up(0x30, "Mixed Herbs (green, red)"), use_up(0x31, "Mixed Herbs (green, blue)"),
    use_up(0x32, "Mixed Herbs (2 green, blue)"), use_up(0x33, "Mixed Herbs (green, red, blue)"), use_up(0x35, "First Aid Spray"), use_up(0x37, "Ink Ribbon"),
    item(0x39, "Gold Ring"), item(0x3A, "Silver Ring"), item(0x3B, "Briefcase"), item(0x3C, "Briefcase (gold ring)"), item(0x3D, "Briefcase (silver ring)"),
    item(0x3E, "Briefcase (both rings)"), item(0x3F, "Lighter Fluid"), item(0x41, "Train Key (Conductor's Key)"), item(0x42, "Breeding Room Key"),
    item(0x43, "Elevator Key"), item(0x44, "Facility Key (Fire Key)"), item(0x46, "Facility Key (Water Key)"), item(0x47, "Blue Leech Charm"),
    item(0x48, "Green Leech Charm"), item(0x49, "Factory Key (Up Key)"), item(0x4A, "Factory Key (Down Key)"), item(0x4B, "Blue Keycard"),
    item(0x4C, "Keycard"), item(0x4D, "Magnetic Card"), item(0x4E, "Locker Key"), item(0x4F, "Unity Tablet"), item(0x50, "Obedience Tablet"),
    item(0x51, "Discipline Tablet"), item(0x52, "Panel Opener"), item(0x53, "Vise Handle"), item(0x56, "Crank Handle"), item(0x57, "Handle"),
    item(0x58, "Book of Good"), item(0x59, "Book of Evil"), item(0x5C, "Input Regulator Coil"), item(0x5D, "Output Regulator Coil"), item(0x5E, "Battery"),
    item(0x5F, "Hi-Power Battery"), item(0x60, "Sterilizing Agent"), item(0x61, "Motherboard"), item(0x63, "Microfilm A"), item(0x64, "Microfilm B"),
    item(0x66, "Shaft Key (left)"), item(0x67, "Train Key (Dining Car Key)"), item(0x68, "Hookshot"), item(0x69, "Lighter (empty)"),
    item(0x6A, "Lighter (filled)"), item(0x6B, "Conductor's Key"), item(0x6C, "Fire Key"), item(0x6E, "Water Key"), item(0x6F, "Up Key"),
    item(0x70, "Down Key"), item(0x71, "Dining Car Key"), item(0x75, "Leech Capsule"), item(0x76, "Dial"), item(0x77, "Duralumin Case"),
    item(0x78, "Statue of Evil"), item(0x79, "Statue of Good"), item(0x7A, "Jewelry Box"), item(0x7B, "Mixing Set"), item(0x7C, "MO Disk"),
    item(0x7D, "Ice Pick"), item(0x7E, "Iron Needle"), item(0x7F, "Shaft Key (right)"), item(0x80, "Industrial Water"), item(0x81, "Empty Battery"),
    item(0x82, "Angel Wings"), item(0x83, "Black Wing"), item(0x84, "White Statue"), item(0x85, "Black Statue"), item(0x86, "Red Chemical"),
    item(0x87, "Blue Chemical"), item(0x88, "Green Chemical"), item(0x89, "Stripping Agent"), item(0x8B, "Sulfuric Acid"), item(0x8C, "Battery Fluid"),
    item(0x8D, "Closet Key"),
];
/// The second slot of something that takes two.
const RE0_SECOND: u32 = 0xB4;
const RE0_SIZE: u32 = 0x1C850;
const RE0_UNLOCKS: usize = 0x20;
const RE0_DIFFICULTY: usize = 0x24;
const RE0_COUNT: usize = 0x28;
const RE0_TIME: usize = 0x2C;
/// Rebecca's and Billy's entries among the characters of the story; the difficulty the game was
/// begun on moves them. An entry begins with the most health they have.
const RE0_HEALTH: [[usize; 2]; 3] = [[0x1268, 0x137C], [0x10F8, 0x120C], [0x1040, 0x1154]];
const RE0_MOST_HEALTH: [u32; 2] = [150, 250];
/// Where an entry keeps the health they have now.
const RE0_NOW: usize = 0x24;
/// Six pairs of item and count, the personal item's pair and the slot in hand.
const RE0_PARTNERS: [(&str, usize); 2] = [("Rebecca", 0x1C79C), ("Billy", 0x1C7D8)];
#[rustfmt::skip]
const RE0_REWARDS: [&str; 9] = [
    "Leech Hunter", "Closet Key", "Sub-Machinegun", "Rocket Launcher", "Infinite ammo", "Magnum Revolver", "Infinite Hunting Gun ammo",
    "Infinite Handgun ammo", "Sub-Machinegun ammo",
];

fn choices(items: &[Item], empty: bool) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = items.iter().filter(|i| i.swap).map(|i| (i.name.to_string(), u64::from(i.id))).collect();
    out.sort();
    if empty {
        out.insert(0, (EMPTY.into(), 0));
    }
    out
}

/// A slot at `at`. One that holds supplies (or nothing, where a pick is `(empty)`) gets a list to pick from.
fn slot(b: &mut Builder, p: &[u8], items: &[Item], pick: &[(String, u64)], row: &str, at: usize) {
    let (Some(id), Some(count)) = (u32_at(p, at), u32_at(p, at + 4)) else { return };
    let known = items.iter().find(|i| i.id == id);
    let swap = pick.iter().any(|(_, v)| *v == u64::from(id));
    let fits = |most: i64| i64::from(count) <= most;
    if swap && fits(known.map_or(0, |i| i.most)) {
        b.pick(&["Items", row, "Item"], at, Kind::U32, pick);
        // An empty slot takes what its new item allows (see `Slots`).
        b.ranged(&["Items", row, "Count"], at + 4, Kind::U32, 0, known.map_or(MOST, |i| i.most));
        return;
    }
    b.info(&["Items", row, "Item"], known.map_or_else(|| format!("Item {id}"), |i| i.name.to_string()));
    if let Some(i) = known.filter(|i| !swap && i.most > 0 && fits(i.most)) {
        b.ranged(&["Items", row, "Count"], at + 4, Kind::U32, 0, i.most);
    } else {
        b.info(&["Items", row, "Count"], count);
    }
}

/// An empty slot holds none, and one with supplies from one up to what is allowed of them.
#[derive(Debug)]
struct Slots(&'static [Item]);

impl Slots {
    fn range(&self, slot: &str, view: &Value) -> Option<(i64, i64)> {
        let name = view.pointer(&format!("{slot}/Item"))?.as_str()?;
        if name == EMPTY {
            return Some((0, 0));
        }
        self.0.iter().find(|i| i.swap && i.name == name).map(|i| (1, i.most))
    }
}

impl Rules for Slots {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let change = || {
            let slot = ptr.strip_suffix("/Item")?;
            let (lo, hi) = self.range(slot, view)?;
            let at = format!("{slot}/Count");
            let n = view.pointer(&at)?.as_i64()?;
            (n < lo || n > hi).then(|| (at, n.clamp(lo, hi).into()))
        };
        change().into_iter().collect()
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some((slot, n)) = ptr.strip_suffix("/Count").zip(v.as_i64()) else { return Ok(()) };
        match self.range(slot, view) {
            Some((_, 0)) if n > 0 => Err(tx("Choose an item for this slot before its count").into()),
            Some((lo, hi)) if n < lo || n > hi => Err(format!("this must be a number from {lo} to {hi}")),
            _ => Ok(()),
        }
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let switch = switch(d);
    let p = if switch { d.to_vec() } else { open(d)? };
    let mut b = Builder::new(&p);
    let re0 = saves(&p, RE0_SIZE, switch);
    let kind = if re0.is_empty() {
        let pick = choices(RE1_ITEMS, false);
        for (n, at) in saves(&p, RE1_SIZE, switch) {
            let held = |s: usize| u32_at(&p, at + s).filter(|&id| RE1_ITEMS.iter().any(|i| i.id == id)).is_some();
            for (place, from, to) in [("carried", RE1_CARRIED, RE1_BOX), ("item box", RE1_BOX, RE1_BOX_END)] {
                for (i, s) in (from..to).step_by(8).filter(|s| held(*s)).enumerate() {
                    slot(&mut b, &p, RE1_ITEMS, &pick, &format!("Save {n}, {place} {}", i + 1), at + s);
                }
            }
        }
        KIND_RE1
    } else {
        let pick = choices(RE0_ITEMS, true);
        for (n, at) in re0 {
            let frames = f32::from_bits(u32_at(&p, at + RE0_TIME)?);
            if frames == 0.0 {
                continue;
            }
            let save = format!("Save {n}");
            let s = (frames / 60.0).clamp(0.0, 3.6e6) as u32;
            b.info(&["Saves", &save, "Time played"], format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60));
            b.info(&["Saves", &save, "Times saved"], u32_at(&p, at + RE0_COUNT)?.saturating_add(1));
            b.named(&["Saves", &save, "Difficulty"], at + RE0_DIFFICULTY, Kind::U32, &["Easy", "Normal", "Hard"]);
            let whole = |entries: &&[usize; 2]| entries.iter().zip(RE0_MOST_HEALTH).all(|(e, most)| u32_at(&p, at + e) == Some(most));
            let entries = RE0_HEALTH.iter().find(whole);
            for ((who, entry), most) in ["Rebecca's health", "Billy's health"].iter().zip(entries.into_iter().flatten()).zip(RE0_MOST_HEALTH) {
                let now = u32_at(&p, at + entry + RE0_NOW).unwrap_or(0);
                if (1..=9999).contains(&now) {
                    b.ranged(&["Saves", &save, who], at + entry + RE0_NOW, Kind::U32, 1, i64::from(most.max(now)));
                }
            }
            for (bit, name) in (0..).zip(RE0_REWARDS) {
                b.tick(&["Rewards", &save, name], at + RE0_UNLOCKS, Kind::U32, bit);
            }
            for (who, s) in RE0_PARTNERS {
                for i in 0..6 {
                    let row = format!("Save {n}, {who} {}", i + 1);
                    if u32_at(&p, at + s + 8 * i) == Some(RE0_SECOND) {
                        continue;
                    }
                    slot(&mut b, &p, RE0_ITEMS, &pick, &row, at + s + 8 * i);
                }
            }
        }
        KIND_RE0
    };
    if b.is_empty() {
        return None;
    }
    let mut doc = b.finish(kind, if switch { Checksum::None } else { Checksum::Repack(close) });
    doc.rule(Arc::new(Slots(if kind == KIND_RE0 { RE0_ITEMS } else { RE1_ITEMS })));
    let note = if switch { tx("Close the game first.") } else { tx("Close the game and turn off Steam cloud saves first. The save's encryption and checksum are handled.") };
    Some(doc.with_note(note))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(p: &mut [u8], at: usize, v: u32) {
        p[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A plain file with two saves of `size`, the second listed first, as the game orders them by name.
    fn plain(size: u32) -> (Vec<u8>, [usize; 2]) {
        let step = size as usize + 0x10;
        let mut p = vec![0u8; (HEAD + 8 + 2 * step).next_multiple_of(8)];
        put(&mut p, 0, 1);
        put(&mut p, 8, 8);
        let at = [HEAD + 8 + step, HEAD + 8];
        for (n, a) in at.iter().enumerate() {
            put(&mut p, HEAD + 4 * (1 - n), *a as u32);
            put(&mut p, *a, crate::fmt::sums::crc32_raw(!0, format!("GAMEDATA{n}").as_bytes()));
            put(&mut p, a + 4, 12);
            put(&mut p, a + 8, size);
        }
        (p, at)
    }

    fn sealed(mut p: Vec<u8>) -> Vec<u8> {
        close(&mut p);
        p
    }

    #[test]
    fn resident_evil_0_items_unlocks_and_difficulty() {
        let (mut p, [first, second]) = plain(RE0_SIZE);
        put(&mut p, first + RE0_TIME, (7200.0f32 * 60.0).to_bits());
        put(&mut p, first + RE0_COUNT, 3);
        put(&mut p, first + RE0_DIFFICULTY, 1);
        put(&mut p, first + RE0_UNLOCKS, 0x1F0);
        for (at, v) in [(0x10F8, 150), (0x111C, 40), (0x120C, 250), (0x1230, 1000)] {
            put(&mut p, first + at, v);
        }
        for (i, (id, n)) in [(8, 98), (RE0_SECOND, 1), (0x37, 3), (0x46, 1)].into_iter().enumerate() {
            put(&mut p, first + 0x1C79C + 8 * i, id);
            put(&mut p, first + 0x1C7A0 + 8 * i, n);
        }
        let d = sealed(p);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Saves"], json!({"Save 1": {"Time played": "2:00:00", "Times saved": 4, "Difficulty": "Normal", "Rebecca's health": 40, "Billy's health": 1000}}), "save 2 is not used");
        assert_eq!(doc.view["Items"]["Save 1, Rebecca 1"], json!({"Item": "Grenade Launcher (napalm)", "Count": 98}));
        assert_eq!(doc.view["Items"]["Save 1, Rebecca 4"], json!({"Item": "Facility Key (Water Key)", "Count": 1}));
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 11, "the second half of a launcher is no slot");
        assert_eq!(doc.view["Rewards"]["Save 1"]["Leech Hunter"], false);
        doc.set("/Saves/Save 1/Rebecca's health", 150.into()).unwrap();
        assert!(doc.set("/Saves/Save 1/Rebecca's health", 151.into()).is_err());
        doc.set("/Saves/Save 1/Difficulty", "Easy".into()).unwrap();
        doc.set("/Rewards/Save 1/Leech Hunter", true.into()).unwrap();
        doc.set("/Items/Save 1, Rebecca 3/Count", 50.into()).unwrap();
        doc.set("/Items/Save 1, Rebecca 5/Item", "First Aid Spray".into()).unwrap();
        doc.set("/Items/Save 1, Billy 1/Item", "Shotgun Ammo".into()).unwrap();
        doc.set("/Items/Save 1, Billy 1/Count", 60.into()).unwrap();
        assert!(!doc.editable.contains_key("/Items/Save 1, Rebecca 4/Count"), "a key item");
        assert!(doc.set("/Items/Save 1, Billy 2/Count", 5.into()).is_err(), "nothing in it");
        assert!(doc.set("/Items/Save 1, Billy 1/Count", 0.into()).is_err());
        doc.set("/Items/Save 1, Billy 3/Item", "Shotgun Ammo".into()).unwrap();
        doc.set("/Items/Save 1, Billy 3/Count", 200.into()).unwrap();
        doc.set("/Items/Save 1, Billy 3/Item", "Green Herb".into()).unwrap();
        doc.set("/Items/Save 1, Billy 4/Item", "Green Herb".into()).unwrap();
        doc.set("/Items/Save 1, Billy 4/Item", "(empty)".into()).unwrap();
        assert!(doc.set("/Items/Save 1, Rebecca 1/Count", 100.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view["Items"]["Save 1, Rebecca 3"]["Count"], 50);
        assert_eq!(back.view["Items"]["Save 1, Rebecca 5"], json!({"Item": "First Aid Spray", "Count": 1}));
        assert_eq!(back.view["Items"]["Save 1, Billy 1"], json!({"Item": "Shotgun Ammo", "Count": 60}));
        assert_eq!(back.view["Items"]["Save 1, Billy 3"], json!({"Item": "Green Herb", "Count": 99}));
        assert_eq!(back.view["Items"], doc.view["Items"]);
        let mut emptied = parse(&out).unwrap();
        emptied.set("/Items/Save 1, Rebecca 3/Item", "(empty)".into()).unwrap();
        let emptied = parse(&emptied.to_bytes().unwrap()).unwrap();
        assert_eq!(emptied.view["Items"]["Save 1, Rebecca 3"], json!({"Item": "(empty)", "Count": 0}));
        let (q, old) = (open(&out).unwrap(), open(&d).unwrap());
        assert_eq!(u32_at(&q, first + RE0_UNLOCKS), Some(0x1F1));
        assert_eq!(u32_at(&q, first + RE0_DIFFICULTY), Some(0));
        assert_eq!(u32_at(&q, first + 0x111C), Some(150));
        assert_eq!(q[second..first], old[second..first], "the other save stays");
        crate::edit_fuzz::edits_hold("sample", &d, 30);
    }

    #[test]
    fn resident_evil_supplies() {
        let (mut p, [first, _]) = plain(RE1_SIZE);
        for (at, id, n) in [(RE1_CARRIED + 8, 68, 3), (RE1_CARRIED + 16, 33, 1), (RE1_BOX_END - 16, 62, 1), (RE1_BOX_END - 8, 19, 6)] {
            put(&mut p, first + at, id);
            put(&mut p, first + at + 4, n);
        }
        let d = sealed(p);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"].as_object().unwrap().len(), 4);
        assert_eq!(doc.view["Items"]["Save 1, carried 1"], json!({"Item": "Ink Ribbon", "Count": 3}));
        doc.set("/Items/Save 1, item box 2/Count", 200.into()).unwrap();
        doc.set("/Items/Save 1, item box 2/Item", "Shotgun Shells".into()).unwrap();
        assert!(!doc.editable.contains_key("/Items/Save 1, item box 1/Count"));
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Items"]["Save 1, item box 2"], json!({"Item": "Shotgun Shells", "Count": 200}));
        crate::edit_fuzz::edits_hold("sample", &d, 30);
    }

    #[test]
    fn other_files_are_left_alone() {
        let (p, _) = plain(RE0_SIZE);
        assert!(parse(&p).is_none(), "not encrypted");
        let mut d = sealed(p);
        assert!(parse(&d).is_none(), "no save in it");
        d[0x2000] ^= 1;
        assert!(open(&d).is_none(), "the hash is wrong");
        assert!(parse(&d[..0x1004]).is_none());
    }

    #[test]
    fn switch_files_are_plain() {
        let step = RE1_SIZE as usize + 0x10;
        let mut d = vec![0u8; 0x20 + step];
        put(&mut d, 4, 1);
        put(&mut d, 8, 0x10);
        put(&mut d, 0x10, 0x20);
        put(&mut d, 0x20, crate::fmt::sums::crc32_raw(!0, b"GAMEDATA0"));
        put(&mut d, 0x24, 12);
        put(&mut d, 0x28, RE1_SIZE);
        put(&mut d, 0x20 + RE1_CARRIED, 17);
        put(&mut d, 0x20 + RE1_CARRIED + 4, 15);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Items/Save 1, carried 1/Count", json!(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x20 + RE1_CARRIED + 4], 99);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        crate::edit_fuzz::edits_hold("switch", &d, 30);
    }

}
