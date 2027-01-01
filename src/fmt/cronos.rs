//! Cronos: The New Dawn: a head that ends in the two sizes, then one zlib stream with an Unreal
//! Engine 5.4 save. The Traveler's inventory counts what is carried twice, slot by slot and as a
//! total for each kind; Energy and what goes into the fabricator have only the total.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue5_tags::{items, map, one, tags, Tag};
use super::ue_tags::text;
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use memchr::memmem;
use std::collections::HashMap;
use std::io::{Read, Write};

pub const KIND: &str = "Cronos: The New Dawn save";

const CLASS: &[u8] = b"/Script/Cronos.SHSaveGame\0";
const PACKED: &[u8] = b"YDBx";
const FIRST: &[u8] = b"\x0f\0\0\0CollectedItems\0\x0c\0\0\0MapProperty\0";
const MOST: usize = 512 << 20;

/// What the game calls things, and what they are called on the screen.
const NAMES: &[(&str, &str)] = &[
    ("HandgunAmmo", "Handgun ammo"),
    ("ShotgunAmmo", "Shotgun ammo"),
    ("MachinegunAmmo", "Machine gun ammo"),
    ("ArbalestAmmo", "Arbalest ammo"),
    ("FlamethrowerAmmo", "Torch fuel"),
    ("MineAmmo", "Pyre"),
    ("HealingItem01", "Healing item, small"),
    ("HealingItem02", "Healing item, medium"),
    ("HealingItem03", "Healing item, large"),
    ("Handgun01Mode", "Sword"),
    ("Handgun02Mode", "Dagger"),
    ("Shotgun01Mode", "Hammer"),
    ("Shotgun02Mode", "Mace"),
    ("Machinegun01Mode", "Machine gun 1"),
    ("Machinegun02Mode", "Machine gun 2"),
    ("ArbalestMode", "Arbalest"),
];

fn shown(id: &str) -> String {
    match NAMES.iter().find(|n| n.0 == id) {
        Some((_, name)) => name.to_string(),
        None => {
            // `HZ_SculptorsKey` is "HZ Sculptors Key".
            let mut out = String::new();
            for c in id.replace("Valuable0", "Valuable ").replace('_', " ").chars() {
                if c.is_uppercase() && out.ends_with(char::is_lowercase) {
                    out.push(' ');
                }
                out.push(c);
            }
            out
        }
    }
}

/// Where the zlib stream starts, with the sizes right before it.
fn stream(d: &[u8]) -> Option<usize> {
    let at = (u32_at(d, 4)? as usize).checked_add(24)?;
    (d.get(at - 12..at - 8)? == PACKED && d.len().checked_sub(at) == Some(u32_at(d, at - 8)? as usize)).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"VASb") && memmem::find(&d[..d.len().min(64)], CLASS).is_some() && stream(d).is_some()
}

fn pack(file: &[u8], data: &[u8]) -> Vec<u8> {
    let Some(at) = stream(file) else { return vec![] };
    let mut z = ZlibEncoder::new(file[..at].to_vec(), Compression::default());
    let _ = z.write_all(data);
    let mut out = z.finish().unwrap_or_default();
    let sizes = [out.len() - at, data.len()].map(|n| (n as u32).to_le_bytes());
    out[at - 8..at].copy_from_slice(sizes.as_flattened());
    out
}

fn inventory(d: &[u8]) -> Vec<Tag<'_>> {
    memmem::find(d, FIRST).map_or(vec![], |at| tags(d, at).collect())
}

/// What a list of slots holds, and where each number is.
fn slots<'a>(d: &'a [u8], all: &[Tag], name: &str) -> Vec<(&'a str, usize)> {
    let Some(list) = one(all, name, "ArrayProperty") else { return vec![] };
    let slot = |slot: Vec<Tag>| Some((text(d, one(&slot, "ItemRowName", "NameProperty")?.value.start)?.0, one(&slot, "StackQuantity", "IntProperty")?.value.start));
    items(d, list).into_iter().filter_map(slot).collect()
}

/// Counts the slots again and writes the total of each kind.
fn total(d: &mut Vec<u8>) {
    let mut totals = vec![];
    {
        let all = inventory(d);
        let slots = slots(d, &all, "InventorySlots");
        let mut sums = HashMap::new();
        for (id, at) in slots {
            let sum = sums.entry(id).or_insert(0u32);
            *sum = sum.wrapping_add(u32_at(d, at).unwrap_or(0));
        }
        for (id, at) in map(d, &all, "CollectedItems") {
            if let Some(sum) = sums.get(id.as_str()) {
                totals.push((at, *sum));
            }
        }
    }
    for (at, n) in totals {
        d[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let at = stream(file).ok_or(problem!(OtherFile, "Not a Cronos save"))?;
    let mut d = vec![];
    ZlibDecoder::new(&file[at..]).take(MOST as u64 + 1).read_to_end(&mut d).map_err(|e| e.to_string())?;
    if d.len() > MOST {
        return Err(problem!(TooBig).into());
    }
    let all = inventory(&d);
    let have = map(&d, &all, "CollectedItems");
    let owned = |id: &str| have.iter().find(|h| h.0 == id).map(|h| h.1);
    let mut b = Builder::new(&d);
    // The save doesn't tell which of the two is which.
    for (id, name) in [("Energy", "Energy"), ("Resource01", "Chemicals or metal scraps (1)"), ("Resource02", "Chemicals or metal scraps (2)")] {
        if let Some(at) = owned(id) {
            b.ranged(&["Traveler", name], at, Kind::I32, 0, i32::MAX.into());
        }
    }
    for (id, at) in map(&d, &all, "WeaponsAmmoCounts") {
        // The game writes a count for weapons that were not found yet too.
        if owned(&id).is_some() && NAMES.iter().any(|n| n.0 == id) {
            b.ranged(&["Loaded ammo", &shown(&id)], at, Kind::I32, 0, i32::MAX.into());
        }
    }
    for (list, group) in [("InventorySlots", "Inventory"), ("StashedItems", "Storage")] {
        for (i, (id, at)) in slots(&d, &all, list).into_iter().enumerate() {
            let row = (i + 1).to_string();
            b.info(&[group, &row, "Item"], shown(id));
            // There is one of each weapon, key and tool.
            if id.contains("Ammo") || id.starts_with("HealingItem") || id.starts_with("Valuable") {
                b.ranged(&[group, &row, "Amount"], at, Kind::I32, 1, i32::MAX.into());
            } else {
                b.info(&[group, &row, "Amount"], u32_at(&d, at));
            }
        }
    }
    if b.is_empty() {
        return Err(problem!(Missing, "The Traveler's inventory was not found in this save").into());
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::Custom(total)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::ue5_tags::written::{property as tag, s};
    use serde_json::json;

    fn counts(all: &[(&str, u32)]) -> Vec<u8> {
        let rows = all.iter().flat_map(|(id, n)| [s(id), n.to_le_bytes().to_vec()].concat());
        [vec![0; 4], (all.len() as u32).to_le_bytes().to_vec(), rows.collect()].concat()
    }

    fn list(all: &[(&str, u32)]) -> Vec<u8> {
        let rows = all.iter().flat_map(|(id, n)| [tag("StackQuantity", "IntProperty", &[], &n.to_le_bytes()), tag("ItemRowName", "NameProperty", &[], &s(id)), s("None")].concat());
        [(all.len() as u32).to_le_bytes().to_vec(), rows.collect()].concat()
    }

    #[test]
    fn a_stack_and_its_total_change_together() {
        let of = ["NameProperty", "IntProperty"];
        let data = [
            b"GVAS".to_vec(),
            tag("CollectedItems", "MapProperty", &of, &counts(&[("Energy", 387), ("HandgunAmmo", 18), ("Handgun01Mode", 1)])),
            tag("StashedItems", "ArrayProperty", &["StructProperty"], &list(&[("HealingItem02", 2)])),
            tag("InventorySlots", "ArrayProperty", &["StructProperty"], &list(&[("HandgunAmmo", 15), ("HandgunAmmo", 3), ("Boltcutter", 1)])),
            tag("WeaponsAmmoCounts", "MapProperty", &of, &counts(&[("Handgun01Mode", 6), ("ArbalestMode", 1)])),
            s("None"),
        ]
        .concat();
        let mut head = [b"VASb\0\0\0\0", &[0; 8][..], CLASS, PACKED, &[0; 8]].concat();
        let size = head.len() as u32 - 24;
        head[4..8].copy_from_slice(&size.to_le_bytes());
        let d = pack(&head, &data);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Traveler"], json!({"Energy": 387}));
        assert_eq!(t.view["Loaded ammo"], json!({"Sword": 6}));
        assert_eq!(t.view["Inventory"]["2"], json!({"Item": "Handgun ammo", "Amount": 3}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Inventory/2/Amount", json!(15)).unwrap();
        t.set("/Traveler/Energy", json!(5000)).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        let mut back = vec![];
        ZlibDecoder::new(&out[stream(&out).unwrap()..]).read_to_end(&mut back).unwrap();
        let have = map(&back, &inventory(&back), "CollectedItems");
        assert_eq!(have.iter().map(|h| u32_at(&back, h.1).unwrap()).collect::<Vec<_>>(), [5000, 30, 1]);
    }
}
