//! Resident Evil 2 and Resident Evil 3: Nemesis for the PlayStation (Biohazard 2 and Last Escape in
//! Japan): one 8 KiB block per save, without a checksum.
//!
//! The GameCube versions keep the same block, without its picture and title, at the end of a .gci
//! file, with its numbers big-endian and a sum of the bytes behind it.
//!
//! The Nintendo 64 version keeps up to fifteen saves in the cartridge's SRAM, big-endian too. Each
//! has a checksum in front and the block without its first 0x24 bytes (`n64_slots`).
//!
//! Every item is four bytes: what it is, how many (255 never runs out), how it is drawn, and zero.
//! Resident Evil 2 draws its big weapons over two inventory slots, marked 1 and 2, or 3 in the item
//! box. Resident Evil 3 keeps the colour of the number there.
//!
//! Item numbers after the lists on almarsguides.com.

use super::bytes::{be16_or_0 as be16, be32, le16};
use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use super::sums::bytes_sum;
use serde_json::Value;
use crate::tree::{ItemFirst, TreeDoc};
use std::sync::Arc;

pub const RE2: &str = "Resident Evil 2 (PlayStation and GameCube) save";
pub const RE3: &str = "Resident Evil 3: Nemesis (PlayStation and GameCube) save";
const BOX: usize = 64;

/// A .gci file, its header included: the title, the block and the sum of everything before it.
const GCI: usize = 0x2040;
const GC_TITLE: usize = 0x40;
const GC_BLOCK: usize = 0x1640;
const GC_SUM: usize = GCI - 4;

/// The block in a GameCube save.
fn gamecube<'a>(d: &'a [u8], id: &[u8]) -> Option<&'a [u8]> {
    (d.len() == GCI && d.starts_with(id) && d[GC_BLOCK..].starts_with(b"SC") && bytes_sum(&d[GC_TITLE..GC_SUM]) == be32(d, GC_SUM)).then(|| &d[GC_BLOCK..GC_SUM])
}

fn into_gamecube(file: &[u8], block: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    out[GC_BLOCK..GC_SUM].copy_from_slice(block);
    let sum = bytes_sum(&out[GC_TITLE..GC_SUM]);
    out[GC_SUM..].copy_from_slice(&sum.to_be_bytes());
    out
}

/// One save of the Nintendo 64 version, and where the block of the other versions is in it.
const N64_SLOT: usize = 0x824;
const N64_BLOCK: usize = 0x24;
const N64_SRAM: usize = 0x8000;

/// All words added up, with every carry added back in.
fn n64_sum(d: &[u8]) -> u32 {
    let sum = d[4..N64_SLOT].chunks_exact(4).map(|w| u64::from(be32(w, 0))).sum::<u64>();
    // That is the rest of a division, with 0 only for no bits set.
    if sum == 0 { 0 } else { ((sum - 1) % 0xFFFF_FFFF + 1) as u32 }
}

/// The block in one save of the Nintendo 64 version.
fn n64(d: &[u8]) -> Option<&[u8]> {
    (d.len() == N64_SLOT && d[8..12] == [0xDE, 0xAD, 0xBE, 0xEF] && be32(d, 0) == n64_sum(d)).then(|| &d[N64_BLOCK..])
}

fn into_n64(file: &[u8], block: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    out[N64_BLOCK..].copy_from_slice(block);
    let sum = n64_sum(&out);
    out[..4].copy_from_slice(&sum.to_be_bytes());
    out
}

/// Where the SRAM is in an emulator's file, and whether the bytes of each word are turned round.
fn n64_sram(d: &[u8]) -> Option<(usize, bool)> {
    let at = match d.len() {
        N64_SRAM => 0,
        // RetroArch puts every kind of memory in one file.
        0x4_8800 => 0x2_0800,
        _ => return None,
    };
    match &d[at..at + 4] {
        b"BIO2" => Some((at, false)),
        b"2OIB" => Some((at, true)),
        _ => None,
    }
}

fn n64_plain(d: &[u8], (at, turned): (usize, bool)) -> Vec<u8> {
    let mut out = d[at..at + N64_SRAM].to_vec();
    if turned {
        out.chunks_exact_mut(4).for_each(<[u8]>::reverse);
    }
    out
}

/// The saves in the SRAM of the Nintendo 64 version: the number of each and its bytes.
pub fn n64_slots(d: &[u8]) -> Vec<(usize, Vec<u8>)> {
    let Some(place) = n64_sram(d) else { return vec![] };
    let slots = n64_plain(d, place);
    slots[8..].chunks_exact(N64_SLOT).enumerate().filter(|(_, s)| looks_2(s)).map(|(i, s)| (i + 1, s.to_vec())).collect()
}

/// Puts one of them back.
pub fn put_n64_slot(d: &[u8], number: usize, slot: &[u8]) -> Result<Vec<u8>, String> {
    let place = n64_sram(d).filter(|_| slot.len() == N64_SLOT).ok_or(problem!(SameSize, "the save has to keep its size"))?;
    let mut sram = n64_plain(d, place);
    sram[8..].chunks_exact_mut(N64_SLOT).nth(number - 1).ok_or("there is no such save")?.copy_from_slice(slot);
    let mut out = d.to_vec();
    out[place.0..place.0 + N64_SRAM].copy_from_slice(&n64_plain(&sram, (0, place.1)));
    Ok(out)
}

fn gamecube_title(d: &[u8]) -> String {
    let t = String::from_utf8_lossy(&d[GC_TITLE..GC_TITLE + 0x20]);
    t.trim_end_matches('\0').split_whitespace().collect::<Vec<_>>().join(" ")
}

fn starts(d: &[u8], names: [&str; 2]) -> bool {
    is_save(d, 1) && names.iter().any(|n| title(d).starts_with(n))
}

fn name_of(items: &[(u8, &str)], id: u8) -> Option<String> {
    items.iter().find(|(i, _)| *i == id).map(|(_, n)| n.to_string())
}

fn picks(items: &[(u8, &str)], leave: &[u8]) -> Vec<(String, u64)> {
    items.iter().filter(|(i, _)| !leave.contains(i)).map(|(i, n)| (n.to_string(), u64::from(*i))).collect()
}

const HEALTH_2: usize = 0x21A;
const BAG_2: usize = 0x598;
const BOX_2: usize = 0x5C4;
/// Weapons that take two slots.
const BIG: [u8; 5] = [0x0E, 0x0F, 0x10, 0x11, 0x12];

pub fn looks_2(d: &[u8]) -> bool {
    match gamecube(d, b"GHA").or_else(|| n64(d)) {
        Some(d) => like_2(d, be16(d, HEALTH_2)),
        None => starts(d, ["RE2", "BIO2"]) && like_2(d, le16(d, HEALTH_2)),
    }
}

fn like_2(d: &[u8], health: u16) -> bool {
    (1..=400).contains(&health) && d[BAG_2..BOX_2 + 4 * BOX].chunks(4).all(|x| x[0] <= 0x66 && x[2] <= 3 && x[3] == 0)
}

pub fn parse_2(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_2(d) {
        return Err(problem!(OtherFile, "not a Resident Evil 2 save").into());
    }
    let file = d;
    let block = gamecube(d, b"GHA").or_else(|| n64(d));
    let d = block.unwrap_or(d);
    let mut b = Builder::new(d);
    let health = if file.len() == N64_SLOT {
        b.big_endian = true;
        b.inside(file, into_n64);
        be16(d, HEALTH_2)
    } else if block.is_some() {
        b.big_endian = true;
        b.inside(file, into_gamecube);
        b.info(&["Info", "Save title"], gamecube_title(file));
        be16(d, HEALTH_2)
    } else {
        b.info(&["Info", "Save title"], title(d));
        le16(d, HEALTH_2)
    };
    b.ranged(&["General", "Health"], HEALTH_2, Kind::U16, 1, i64::from(health.max(200)));
    let items = picks(ITEMS_2, &BIG);
    // The side pack and the personal item keep an item, so that their slots stay.
    let kept: Vec<_> = items.iter().filter(|(_, id)| *id != 0).cloned().collect();
    let mut were = vec![];
    for (list, at, n) in [("Inventory", BAG_2, 11), ("Item box", BOX_2, BOX)] {
        for i in 0..n {
            let (o, x) = (at + 4 * i, &d[at + 4 * i..at + 4 * i + 4]);
            // The second half of a big weapon follows the first, and the slots of the side pack may
            // not be there yet.
            let extra = list == "Inventory" && i >= 8;
            if x[2] == 2 || extra && x[0] == 0 {
                continue;
            }
            let slot = if list == "Inventory" && i == 10 { "Personal item".to_string() } else { format!("Slot {}", i + 1) };
            if x[2] == 0 {
                b.pick(&[list, &slot, "Item"], o, Kind::U8, if extra { &kept } else { &items });
                were.push((format!("/{list}/{slot}"), name_of(ITEMS_2, x[0]), x[1]));
            } else {
                b.info(&[list, &slot, "Item"], name_of(ITEMS_2, x[0]).unwrap_or_else(|| x[0].to_string()));
            }
            if slot != "Personal item" {
                b.ranged(&[list, &slot, "Quantity"], o + 1, Kind::U8, 0, 255);
            }
        }
    }
    b.becomes(move |view| settled(view, &were));
    let mut doc = b.finish(RE2, Checksum::Touched(fix_2));
    doc.rule(slots());
    Ok(doc.with_note(crate::i18n::tx("Close the emulator first. A quantity of 255 never runs out.")))
}

fn fix_2(d: &mut Vec<u8>, touched: &[usize]) {
    for o in (BAG_2..BOX_2 + 4 * BOX).step_by(4) {
        settle(d, o, touched);
        if d[o + 2] == 1 && d[o + 4] == d[o] && d[o + 6] == 2 && touched.contains(&(o + 1)) {
            d[o + 5] = d[o + 1];
        }
    }
}

fn slots() -> Arc<ItemFirst> {
    Arc::new(ItemFirst { item: |p| Some(format!("{}Item", p.strip_suffix("Quantity")?)), empty: "-" })
}

/// A slot whose item was changed: nothing is left of an emptied one, and a new item is there once.
fn settle(d: &mut [u8], o: usize, touched: &[usize]) -> bool {
    let changed = touched.contains(&o);
    if (changed || touched.contains(&(o + 1))) && d[o] == 0 {
        d[o..o + 4].fill(0);
    } else if changed && d[o + 1] == 0 {
        d[o + 1] = 1;
    }
    changed
}

/// What the slots read back as after `settle`; `were` holds each slot with its item
/// and quantity before.
fn settled(view: &Value, were: &[(String, Option<String>, u8)]) -> Value {
    let mut out = view.clone();
    for (slot, was, count) in were {
        let Some(slot) = out.pointer_mut(slot) else { continue };
        let Some(item) = slot["Item"].as_str() else { continue };
        let changed = Some(item) != was.as_deref();
        if item == "-" && (changed || slot["Quantity"] != *count) {
            slot["Quantity"] = 0.into();
        } else if item != "-" && changed && slot["Quantity"] == 0 {
            slot["Quantity"] = 1.into();
        }
    }
    out
}

const HEALTH_3: usize = 0x214;
/// The inventory of Jill and of Carlos; each item box comes behind the ten slots.
const BAGS_3: [(&str, usize); 2] = [("Jill", 0x40C), ("Carlos", 0x54C)];
const SLOTS_3: usize = 10;
/// How many inventory slots there are, counted from the inventory.
const COUNT_3: usize = 0x12A;

pub fn looks_3(d: &[u8]) -> bool {
    match gamecube(d, b"GLE") {
        Some(d) => like_3(d, be16(d, HEALTH_3)),
        None => starts(d, ["RE3", "BIO3"]) && like_3(d, le16(d, HEALTH_3)),
    }
}

fn like_3(d: &[u8], health: u16) -> bool {
    (1..=200).contains(&health)
        && BAGS_3.iter().all(|(_, at)| [8, 10].contains(&d[at + COUNT_3]) && d[*at..at + 4 * (SLOTS_3 + BOX)].chunks(4).all(|x| x[0] <= 0x85))
}

pub fn parse_3(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_3(d) {
        return Err(problem!(OtherFile, "not a Resident Evil 3 save").into());
    }
    let file = d;
    let block = gamecube(d, b"GLE");
    let d = block.unwrap_or(d);
    let mut b = Builder::new(d);
    if block.is_some() {
        b.big_endian = true;
        b.inside(file, into_gamecube);
        b.info(&["Info", "Save title"], gamecube_title(file));
    } else {
        b.info(&["Info", "Save title"], title(d));
    }
    b.ranged(&["General", "Health"], HEALTH_3, Kind::U16, 1, 200);
    let items = picks(ITEMS_3, &[]);
    let mut were = vec![];
    for (who, bag) in BAGS_3 {
        let count = usize::from(d[bag + COUNT_3]);
        for (list, at, n) in [("Inventory", bag, count), ("Item box", bag + 4 * SLOTS_3, BOX)] {
            for i in 0..n {
                let slot = format!("Slot {}", i + 1);
                b.pick(&[who, list, &slot, "Item"], at + 4 * i, Kind::U8, &items);
                were.push((format!("/{who}/{list}/{slot}"), name_of(ITEMS_3, d[at + 4 * i]), d[at + 4 * i + 1]));
                b.ranged(&[who, list, &slot, "Quantity"], at + 4 * i + 1, Kind::U8, 0, 255);
            }
        }
    }
    b.becomes(move |view| settled(view, &were));
    let mut doc = b.finish(RE3, Checksum::Touched(if block.is_some() { fix_3::<3> } else { fix_3::<2> }));
    doc.rule(slots());
    Ok(doc.with_note(crate::i18n::tx("Close the emulator first. A quantity of 255 never runs out.")))
}

/// `COLOUR` is where an item keeps how its number is drawn: the GameCube has those two bytes the
/// other way around.
fn fix_3<const COLOUR: usize>(d: &mut Vec<u8>, touched: &[usize]) {
    for (_, bag) in BAGS_3 {
        for o in (bag..bag + 4 * (SLOTS_3 + BOX)).step_by(4) {
            if settle(d, o, touched) {
                d[o + 2..o + 4].fill(0);
                d[o + COLOUR] = number_colour(d[o]);
            }
        }
    }
}

/// How Resident Evil 3 draws the number of an item (0 = no number).
fn number_colour(id: u8) -> u8 {
    match id {
        0x02..=0x06 | 0x0A..=0x0D | 0x10 | 0x18 | 0x2A => 1,
        0x07 | 0x19 | 0x1E | 0x1F => 5,
        0x08 | 0x1A => 9,
        0x09 | 0x15..=0x17 | 0x1B | 0x1C | 0x81 => 13,
        0x11..=0x14 => 7,
        0x1D => 14,
        0x0E | 0x0F => 22,
        _ => 0,
    }
}

const ITEMS_2: &[(u8, &str)] = &[
    (0x00, "-"),
    (0x01, "Knife"),
    (0x02, "Handgun (Leon)"),
    (0x03, "Handgun (Claire)"),
    (0x04, "Custom Handgun"),
    (0x05, "Magnum"),
    (0x06, "Custom Magnum"),
    (0x07, "Shotgun"),
    (0x08, "Custom Shotgun"),
    (0x09, "Grenade Launcher (Grenade Rounds)"),
    (0x0A, "Grenade Launcher (Flame Rounds)"),
    (0x0B, "Grenade Launcher (Acid Rounds)"),
    (0x0C, "Bowgun"),
    (0x0D, "Colt S.A.A."),
    (0x0E, "Spark Shot"),
    (0x0F, "Sub Machine Gun"),
    (0x10, "Flamethrower"),
    (0x11, "Rocket Launcher"),
    (0x12, "Gatling Gun"),
    (0x14, "Handgun Bullets"),
    (0x15, "Shotgun Shells"),
    (0x16, "Magnum Bullets"),
    (0x17, "Flamethrower Fuel"),
    (0x18, "Grenade Rounds"),
    (0x19, "Flame Rounds"),
    (0x1A, "Acid Rounds"),
    (0x1B, "Machine Gun Bullets"),
    (0x1C, "Spark Shot Bullets"),
    (0x1D, "Bowgun Bolts"),
    (0x1E, "Ink Ribbon"),
    (0x1F, "Small Key"),
    (0x20, "Handgun Parts"),
    (0x21, "Magnum Parts"),
    (0x22, "Shotgun Parts"),
    (0x23, "First Aid Spray"),
    (0x24, "Chemical FR-W09"),
    (0x25, "Chemical AC-W24"),
    (0x26, "Green Herb"),
    (0x27, "Red Herb"),
    (0x28, "Blue Herb"),
    (0x29, "Mixed Herbs (G+G)"),
    (0x2A, "Mixed Herbs (R+G)"),
    (0x2B, "Mixed Herbs (B+G)"),
    (0x2C, "Mixed Herbs (G+G+G)"),
    (0x2D, "Mixed Herbs (G+G+B)"),
    (0x2E, "Mixed Herbs (R+G+B)"),
    (0x2F, "Lighter"),
    (0x30, "Lockpick"),
    (0x31, "Picture (Sherry)"),
    (0x32, "Valve Handle"),
    (0x33, "Red Jewel"),
    (0x34, "Red Card Key"),
    (0x35, "Blue Card Key"),
    (0x36, "Serpent Stone"),
    (0x37, "Jaguar Stone"),
    (0x38, "Blue Stone (left half)"),
    (0x39, "Blue Stone (right half)"),
    (0x3A, "Eagle Stone"),
    (0x3B, "Bishop Plug"),
    (0x3C, "Rook Plug"),
    (0x3D, "Knight Plug"),
    (0x3E, "King Plug"),
    (0x3F, "Weapon Box Key"),
    (0x40, "Detonator"),
    (0x41, "Plastic Bomb"),
    (0x42, "Bomb and Detonator"),
    (0x43, "Crank"),
    (0x44, "Film A"),
    (0x45, "Film B"),
    (0x46, "Film C"),
    (0x47, "Unicorn Medal"),
    (0x48, "Eagle Medal"),
    (0x49, "Wolf Medal"),
    (0x4A, "Cogwheel"),
    (0x4B, "Manhole Opener"),
    (0x4C, "Main Fuse"),
    (0x4D, "Fuse Case"),
    (0x4E, "Vaccine"),
    (0x4F, "Vaccine Cartridge"),
    (0x50, "Film D"),
    (0x51, "Base Vaccine"),
    (0x52, "G-Virus"),
    (0x53, "Special Key"),
    (0x54, "Joint S Plug"),
    (0x55, "Joint N Plug"),
    (0x56, "Cord"),
    (0x57, "Film"),
    (0x58, "Cabin Key"),
    (0x59, "Precinct Key (blue)"),
    (0x5A, "Precinct Key (red)"),
    (0x5B, "Precinct Key"),
    (0x5C, "Precinct Key (green)"),
    (0x5D, "Control Panel Key (red)"),
    (0x5E, "Control Panel Key (yellow)"),
    (0x5F, "Power Room Key"),
    (0x60, "MO Disk"),
    (0x61, "Lab Card Key"),
    (0x62, "Master Key"),
    (0x63, "Platform Key"),
];

const ITEMS_3: &[(u8, &str)] = &[
    (0x00, "-"),
    (0x01, "Combat Knife"),
    (0x02, "Merc's Handgun"),
    (0x03, "Handgun"),
    (0x04, "Shotgun"),
    (0x05, "Magnum"),
    (0x06, "Grenade Launcher (Grenade Rounds)"),
    (0x07, "Grenade Launcher (Flame Rounds)"),
    (0x08, "Grenade Launcher (Acid Rounds)"),
    (0x09, "Grenade Launcher (Freeze Rounds)"),
    (0x0A, "Rocket Launcher"),
    (0x0B, "Gatling Gun"),
    (0x0C, "Mine Thrower"),
    (0x0D, "Eagle 6.0"),
    (0x0E, "Assault Rifle (manual)"),
    (0x0F, "Assault Rifle"),
    (0x10, "Western Custom"),
    (0x11, "Sigpro E"),
    (0x12, "M92F E"),
    (0x13, "Benelli M3S E"),
    (0x14, "Mine Thrower E"),
    (0x15, "Handgun Bullets"),
    (0x16, "Magnum Bullets"),
    (0x17, "Shotgun Shells"),
    (0x18, "Grenade Rounds"),
    (0x19, "Flame Rounds"),
    (0x1A, "Acid Rounds"),
    (0x1B, "Freeze Rounds"),
    (0x1C, "Mine Thrower Rounds"),
    (0x1D, "Assault Rifle Bullets"),
    (0x1E, "Enhanced Handgun Bullets"),
    (0x1F, "Enhanced Shotgun Shells"),
    (0x20, "First Aid Spray"),
    (0x21, "Green Herb"),
    (0x22, "Blue Herb"),
    (0x23, "Red Herb"),
    (0x24, "Mixed Herbs (G+G)"),
    (0x25, "Mixed Herbs (G+B)"),
    (0x26, "Mixed Herbs (G+R)"),
    (0x27, "Mixed Herbs (G+G+G)"),
    (0x28, "Mixed Herbs (G+G+B)"),
    (0x29, "Mixed Herbs (G+R+B)"),
    (0x2A, "First Aid Spray Box"),
    (0x2B, "Square Crank"),
    (0x2F, "S.T.A.R.S. Card (Jill)"),
    (0x31, "Battery"),
    (0x32, "Fire Hook"),
    (0x33, "Power Cable"),
    (0x34, "Fuse"),
    (0x36, "Oil Additive"),
    (0x37, "Card Case"),
    (0x38, "S.T.A.R.S. Card (Brad)"),
    (0x39, "Machine Oil"),
    (0x3A, "Mixed Oil"),
    (0x3C, "Wrench"),
    (0x3D, "Iron Pipe"),
    (0x3F, "Fire Hose"),
    (0x40, "Tape Recorder"),
    (0x41, "Lighter Oil"),
    (0x42, "Lighter (empty)"),
    (0x43, "Lighter"),
    (0x44, "Green Gem"),
    (0x45, "Blue Gem"),
    (0x46, "Amber Ball"),
    (0x47, "Obsidian Ball"),
    (0x48, "Crystal Ball"),
    (0x4C, "Gold Gear"),
    (0x4D, "Silver Gear"),
    (0x4E, "Chronos Gear"),
    (0x4F, "Bronze Book"),
    (0x50, "Bronze Compass"),
    (0x51, "Vaccine Medium"),
    (0x52, "Vaccine Base"),
    (0x55, "Vaccine"),
    (0x58, "Medium Base"),
    (0x59, "Eagle Parts A"),
    (0x5A, "Eagle Parts B"),
    (0x5B, "M37 Parts A"),
    (0x5C, "M37 Parts B"),
    (0x5E, "Chronos Chain"),
    (0x5F, "Rusted Crank"),
    (0x60, "Card Key"),
    (0x61, "Gun Powder A"),
    (0x62, "Gun Powder B"),
    (0x63, "Gun Powder C"),
    (0x64, "Gun Powder AA"),
    (0x65, "Gun Powder BB"),
    (0x66, "Gun Powder AC"),
    (0x67, "Gun Powder BC"),
    (0x68, "Gun Powder CC"),
    (0x69, "Gun Powder AAA"),
    (0x6A, "Gun Powder AAB"),
    (0x6B, "Gun Powder BBA"),
    (0x6C, "Gun Powder BBB"),
    (0x6D, "Gun Powder CCC"),
    (0x6E, "Infinite Bullets"),
    (0x6F, "Water Sample"),
    (0x70, "System Disk"),
    (0x72, "Lockpick"),
    (0x73, "Warehouse Key"),
    (0x74, "Sickroom Key"),
    (0x75, "Emblem Key"),
    (0x77, "Clock Tower Key (bezel)"),
    (0x78, "Clock Tower Key (winder)"),
    (0x79, "Chronos Key"),
    (0x7B, "Park Key (main gate)"),
    (0x7C, "Park Key (graveyard)"),
    (0x7D, "Park Key (rear gate)"),
    (0x7E, "Facility Key"),
    (0x7F, "Facility Key (with barcode)"),
    (0x80, "Boutique Key"),
    (0x81, "Ink Ribbon"),
    (0x82, "Reloading Tool"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(name: &str) -> Vec<u8> {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        d[4..4 + name.len()].copy_from_slice(name.as_bytes());
        d
    }

    /// The written file, which has to read back as the screen says.
    fn saved(doc: &TreeDoc, parse: fn(&[u8]) -> Result<TreeDoc, String>) -> Vec<u8> {
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        out
    }

    #[test]
    fn resident_evil_2() {
        let mut d = blank("RE2   1.LeonB");
        d[HEALTH_2] = 129;
        d[BAG_2..BAG_2 + 12].copy_from_slice(&[0x0F, 100, 1, 0, 0x0F, 100, 2, 0, 0x14, 30, 0, 0]);
        assert!(looks_2(&d) && !looks_3(&d));
        let mut doc = parse_2(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Inventory/Slot 1/Item").and_then(|v| v.as_str()), Some("Sub Machine Gun"));
        assert!(doc.view.pointer("/Inventory/Slot 2").is_none() && doc.view.pointer("/Inventory/Slot 9").is_none());
        doc.set("/Inventory/Slot 1/Quantity", 255.into()).unwrap();
        doc.set("/Inventory/Slot 3/Item", "-".into()).unwrap();
        doc.set("/Item box/Slot 5/Item", "First Aid Spray".into()).unwrap();
        assert!(doc.set("/Item box/Slot 5/Item", "Gatling Gun".into()).is_err());
        let out = saved(&doc, parse_2);
        assert_eq!(out[BAG_2..BAG_2 + 12], [0x0F, 255, 1, 0, 0x0F, 255, 2, 0, 0, 0, 0, 0]);
        assert_eq!(out[BOX_2 + 16..BOX_2 + 20], [0x23, 1, 0, 0]);
    }

    /// The block of a PlayStation save as the GameCube keeps it.
    fn gci(id: &[u8], block: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; GCI];
        d[..3].copy_from_slice(id);
        d[GC_TITLE..GC_TITLE + 14].copy_from_slice(b"RESIDENT EVIL ");
        into_gamecube(&d, &block[..GC_SUM - GC_BLOCK])
    }

    #[test]
    fn nintendo_64_saves() {
        let mut slot = vec![0u8; N64_SLOT];
        slot[8..12].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        slot[N64_BLOCK + HEALTH_2 + 1] = 129;
        let slot = into_n64(&slot, &slot[N64_BLOCK..]);
        assert!(looks_2(&slot) && !looks_3(&slot));
        let mut sram = vec![0u8; N64_SRAM];
        sram[..4].copy_from_slice(b"BIO2");
        sram[8 + N64_SLOT..8 + 2 * N64_SLOT].copy_from_slice(&slot);
        let mut turned = vec![0u8; 0x4_8800];
        turned[0x2_0800..0x2_0800 + N64_SRAM].copy_from_slice(&n64_plain(&sram, (0, true)));
        for file in [sram, turned] {
            assert_eq!(n64_slots(&file), [(2, slot.clone())]);
            assert_eq!(put_n64_slot(&file, 2, &slot).unwrap(), file);
            let mut doc = parse_2(&slot).unwrap();
            doc.set("/General/Health", 200.into()).unwrap();
            let out = saved(&doc, parse_2);
            assert_eq!(out[N64_BLOCK + HEALTH_2..][..2], [0, 200]);
            assert_eq!(n64_slots(&put_n64_slot(&file, 2, &out).unwrap()), [(2, out)]);
        }
        assert!(put_n64_slot(&slot, 1, &slot).is_err());
    }

    #[test]
    fn gamecube_saves() {
        let mut d = blank("");
        d[HEALTH_2 + 1] = 129;
        let d = gci(b"GHA", &d);
        assert!(looks_2(&d) && !looks_3(&d));
        let mut doc = parse_2(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/General/Health", 200.into()).unwrap();
        doc.set("/Item box/Slot 5/Item", "First Aid Spray".into()).unwrap();
        let out = saved(&doc, parse_2);
        assert_eq!(out[GC_BLOCK + HEALTH_2..][..2], [0, 200]);
        assert_eq!(out[GC_BLOCK + BOX_2 + 16..][..4], [0x23, 1, 0, 0]);
        assert_eq!(be32(&out, GC_SUM), bytes_sum(&out[GC_TITLE..GC_SUM]));

        let mut d = blank("");
        d[HEALTH_3 + 1] = 200;
        for (_, bag) in BAGS_3 {
            d[bag + COUNT_3] = 8;
        }
        let d = gci(b"GLE", &d);
        assert!(looks_3(&d) && !looks_2(&d));
        let mut doc = parse_3(&d).unwrap();
        doc.set("/Carlos/Inventory/Slot 2/Item", "Freeze Rounds".into()).unwrap();
        let out = saved(&doc, parse_3);
        assert_eq!(out[GC_BLOCK + BAGS_3[1].1 + 4..][..4], [0x1B, 1, 0, 13]);
        let mut bad = out.clone();
        bad[GC_BLOCK + 0x100] ^= 1;
        assert!(!looks_3(&bad));
    }

    #[test]
    fn resident_evil_3() {
        let mut d = blank("RE3  1.");
        d[HEALTH_3] = 200;
        for (_, bag) in BAGS_3 {
            d[bag + COUNT_3] = 8;
        }
        assert!(looks_3(&d) && !looks_2(&d));
        let mut doc = parse_3(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.view.pointer("/Jill/Inventory/Slot 9").is_none());
        doc.set("/Carlos/Inventory/Slot 2/Item", "Freeze Rounds".into()).unwrap();
        doc.set("/Carlos/Inventory/Slot 2/Quantity", 60.into()).unwrap();
        let at = BAGS_3[1].1 + 4;
        assert_eq!(saved(&doc, parse_3)[at..at + 4], [0x1B, 60, 13, 0]);
        doc.set("/Carlos/Inventory/Slot 2/Item", "-".into()).unwrap();
        doc.set("/Jill/Item box/Slot 1/Item", "Freeze Rounds".into()).unwrap();
        let out = saved(&doc, parse_3);
        assert_eq!(out[at..at + 4], [0; 4]);
        assert_eq!(out[BAGS_3[0].1 + 40..][..4], [0x1B, 1, 13, 0]);
        let mut doc = parse_3(&out).unwrap();
        doc.set("/Jill/Item box/Slot 1/Item", "-".into()).unwrap();
        saved(&doc, parse_3);
    }
}
