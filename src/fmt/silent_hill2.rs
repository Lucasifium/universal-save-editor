//! Silent Hill 2 (2024) saves (`SaveGameData_*.sav`): `VASb`, the size of a short description, the description
//! (level, place, time), then `YDBx`, the packed and unpacked sizes and a zlib stream. Unpacked it is an Unreal
//! save whose objects keep their own property lists, so the few that hold James's things are looked up by name.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use super::ue_tags::{items, tag, text};
use super::zlib::{unzlib_up_to, zlib};
use crate::tree::TreeDoc;

pub const KIND: &str = "Silent Hill 2 save";

const MAX: usize = 128 << 20;
/// What can be carried more than once. Everything else in the list is a weapon, a map, a note or a key.
const SUPPLIES: [(&str, &str); 5] = [
    ("HealthDrink", "Health drinks"),
    ("Syringe", "Syringes"),
    ("HandgunAmmo", "Handgun ammo"),
    ("ShotgunAmmo", "Shotgun shells"),
    ("RifleAmmo", "Rifle ammo"),
];
/// The guns and how many shots each holds.
const GUNS: [(&str, i64); 3] = [("Pistol", 10), ("Shotgun", 6), ("Rifle", 4)];

/// Where the packed sizes are.
fn packed_at(d: &[u8]) -> Option<usize> {
    let at = (u32_at(d, 4)? as usize).checked_add(16)?;
    (d.starts_with(b"VASb") && d.get(at - 4..at)? == b"YDBx").then_some(at)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let at = packed_at(d)?;
    let (packed, size) = (u32_at(d, at)? as usize, u32_at(d, at + 4)? as usize);
    let stream = d.get(at + 8..)?;
    if packed != stream.len() || size > MAX {
        return None;
    }
    unzlib_up_to(stream, MAX).filter(|raw| raw.len() == size && raw.starts_with(b"GVAS"))
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some(at) = packed_at(outer) else { return outer.to_vec() };
    let packed = zlib(inner, 6);
    let mut out = outer[..at].to_vec();
    out.extend((packed.len() as u32).to_le_bytes());
    out.extend((inner.len() as u32).to_le_bytes());
    out.extend(packed);
    out
}

/// Where the property called `name` of this type starts, when there is only one.
fn find(raw: &[u8], name: &str, kind: &str) -> Option<usize> {
    let mut key = vec![];
    for t in [name, kind] {
        key.extend((t.len() as u32 + 1).to_le_bytes());
        key.extend(t.bytes());
        key.push(0);
    }
    let mut hits = memchr::memmem::find_iter(raw, &key);
    hits.next().filter(|_| hits.next().is_none())
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let raw = unpack(d)?;
    let health = tag(&raw, find(&raw, "HealthValue", "FloatProperty")?)?;
    let things = tag(&raw, find(&raw, "CollectedItems", "ArrayProperty")?)?;
    let mut b = Builder::new(&raw);
    b.inside(d, put);
    b.ranged(&["James", "Health"], health.at, Kind::F32, 1, 100);
    for item in items(&raw, &things)? {
        let Some(name) = item.iter().find(|t| t.name == "ItemRowName").and_then(|t| text(&raw, t.at)) else { continue };
        let Some(at) = item.iter().find(|t| t.name == "Quantity").and_then(|t| t.whole()) else { continue };
        if let Some((_, shown)) = SUPPLIES.iter().find(|s| s.0 == name.0) {
            b.ranged(&["Supplies", shown], at, Kind::I32, 0, 999);
        }
    }
    // A map of names to numbers: how many entries go, how many stay, then the entries.
    if let Some(guns) = find(&raw, "WeaponsAmmoCounts", "MapProperty").and_then(|at| tag(&raw, at)) {
        let mut at = guns.at + 8;
        for _ in 0..u32_at(&raw, guns.at + 4)?.min(16) {
            let (name, value) = text(&raw, at)?;
            if let Some((name, most)) = GUNS.iter().find(|g| g.0 == name) {
                b.ranged(&["Loaded", name], value, Kind::I32, 0, *most);
            }
            at = value + 4;
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(t: &str) -> Vec<u8> {
        let mut out = (t.len() as u32 + 1).to_le_bytes().to_vec();
        out.extend(t.bytes());
        out.push(0);
        out
    }

    fn property(name: &str, kind: &str, about: &[u8], value: &[u8]) -> Vec<u8> {
        let mut out = [string(name), string(kind)].concat();
        out.extend((value.len() as u32).to_le_bytes());
        out.extend([0; 4]);
        out.extend(about);
        out.push(0);
        out.extend(value);
        out
    }

    fn sample() -> Vec<u8> {
        let mut rows = vec![];
        for (name, n) in [("HealthDrink", 5u32), ("PhotoOfMary", 1), ("HandgunAmmo", 40)] {
            rows.extend(property("ItemRowName", "NameProperty", &[], &string(name)));
            rows.extend(property("Quantity", "IntProperty", &[], &n.to_le_bytes()));
            rows.extend(string("None"));
        }
        let inner = property("CollectedItems", "StructProperty", &[string("SHCollectedItemData"), vec![0; 16]].concat(), &rows);
        let list = [3u32.to_le_bytes().to_vec(), inner].concat();
        let guns = [vec![0; 4], 1u32.to_le_bytes().to_vec(), string("Pistol"), 7u32.to_le_bytes().to_vec()].concat();
        let raw = [
            b"GVAS".to_vec(),
            property("WeaponsAmmoCounts", "MapProperty", &[string("NameProperty"), string("IntProperty")].concat(), &guns),
            string("None"),
            property("HealthValue", "FloatProperty", &[], &90f32.to_le_bytes()),
            string("None"),
            property("CollectedItems", "ArrayProperty", &string("StructProperty"), &list),
            string("None"),
        ]
        .concat();
        let mut head = b"VASb".to_vec();
        head.extend(20u32.to_le_bytes());
        head.extend([7; 24]);
        head.extend(b"YDBx");
        put(&head, &raw)
    }

    #[test]
    fn a_save_opens_and_changes() {
        let d = sample();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/Supplies/Health drinks").unwrap(), 5);
        assert_eq!(t.view.pointer("/Loaded/Pistol").unwrap(), 7);
        t.set("/Supplies/Handgun ammo", 200.into()).unwrap();
        t.set("/James/Health", 100.into()).unwrap();
        let again = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Supplies/Handgun ammo").unwrap(), 200);
        assert_eq!(again.view.pointer("/James/Health").unwrap().as_f64(), Some(100.0));
        assert!(again.view.pointer("/Supplies/PhotoOfMary").is_none());
        assert!(parse(&d[..d.len() - 1]).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
