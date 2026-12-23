//! The Sinking City saves: an Unreal save where every manager of the game keeps its own packed list
//! of properties. The bag is a list of piles, and the ammunition of a weapon is counted there and
//! again in the weapon itself, split between the magazine and the rest.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, int, int_at, props4, structs4, text, u32_at, Props};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "The Sinking City save";
/// What one resource can pile up to before any skill raises it.
const PILE: i64 = 20;
const MOST_POINTS: i64 = 99;
/// Ammunition and packs; the game keeps more than this without trouble.
const MOST: i64 = 50;
/// The game's id for an item, the part of the screen it is on, and its name.
const ITEMS: [(&str, &str, &str); 16] = [
    ("RES_CoilSpring", "Resources", tx("Coil springs")),
    ("RES_AmmoShell", "Resources", tx("Casings")),
    ("RES_GunPowder", "Resources", tx("Gunpowder")),
    ("RES_MetalScrap", "Resources", tx("Metal scrap")),
    ("RES_Alcohol", "Resources", tx("Alcohol")),
    ("RES_Cordite", "Resources", tx("Cordite")),
    ("RES_Rag", "Resources", tx("Rags")),
    ("AID_ColtM", "Supplies", tx("Pistol rounds")),
    ("AID_Colt", "Supplies", tx("Revolver rounds")),
    ("AID_Rifle", "Supplies", tx("Rifle rounds")),
    ("AID_Shotgun", "Supplies", tx("Shotgun shells")),
    ("AID_Thompson", "Supplies", tx("Submachine gun rounds")),
    ("CID_HealthPack", "Supplies", tx("First aid kits")),
    ("CID_InsanityPack", "Supplies", tx("Antipsychotics")),
    ("CID_Brick", "Supplies", tx("Bricks")),
    ("CID_Molotov", "Supplies", tx("Molotov cocktails")),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(d, b"/Script/TSCGame.InventoryTabManager\0").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a save of The Sinking City".into());
    }
    read(d).ok_or_else(|| "The Sinking City's bag could not be read".into())
}

/// The properties one of the game's managers packed into the save, and where what follows them starts and ends.
fn manager(d: &[u8], name: &str) -> Option<(Props, usize, usize)> {
    let id = format!("/Script/TSCGame.{name}\0");
    let at = super::find_bytes(d, id.as_bytes())? + id.len();
    let (outer, _) = props4(d, at)?;
    let raw = get(&outer, "RawData").filter(|p| p.ty == "ArrayProperty" && u32_at(d, p.at).is_some_and(|n| n + 4 == p.end - p.at))?;
    let (list, next) = props4(d, raw.at + 4)?;
    (next <= raw.end).then_some((list, next, raw.end))
}

/// The piles of the bag: each item's asset and where its count is.
fn piles(d: &[u8]) -> Option<Vec<(String, usize)>> {
    let (_, at, end) = manager(d, "InventoryTabManager")?;
    let mut at = at + 4;
    let mut out = vec![];
    while at < end {
        let n = u32_at(d, at)?;
        at += 4;
        for _ in 0..n {
            let (asset, next) = text(d, at + 4)?;
            out.push((asset, at));
            at = next + 4;
        }
    }
    (at == end).then_some(out)
}

/// Each weapon's ammunition: its asset, what is in the magazine and where the rest is counted.
fn weapons(d: &[u8]) -> Option<Vec<(String, i64, usize)>> {
    let (list, _, end) = manager(d, "WeaponsManager")?;
    let (n, mut at) = structs4(d, get(&list, "Weapons")?)?;
    let mut out = vec![];
    for _ in 0..n {
        let (weapon, next) = props4(d, at).filter(|w| w.1 <= end)?;
        at = next;
        out.push((text(d, get(&weapon, "AmmoItemData")?.at)?.0, i64::from(int(d, &weapon, "AmmoInMag")?), int_at(&weapon, "AmmoInStock")?));
    }
    Some(out)
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let bag = piles(d)?;
    let weapons = weapons(d)?;
    let mut b = Builder::new(d);
    let (skills, ..) = manager(d, "SkillsManager")?;
    if let Some(at) = int_at(&skills, "FreeSkillPoints") {
        b.ranged(&["Reed", "Free skill points"], at, Kind::I32, 0, MOST_POINTS);
    }
    if let Some(xp) = get(&skills, "TotalExperience").filter(|p| p.ty == "FloatProperty") {
        b.info(&["Reed", "Experience"], super::fields::read(d, xp.at, Kind::F32, false)?);
    }
    for (asset, at) in &bag {
        let id = asset.rsplit('.').next().unwrap_or_default();
        let Some((_, part, name)) = ITEMS.iter().find(|x| x.0 == id) else { continue };
        let now = i64::from(u32_at(d, *at)? as u32 as i32);
        let path = [*part, *name];
        if *part == "Resources" {
            b.ranged(&path, *at, Kind::I32, 0, PILE.max(now));
            continue;
        }
        let guns: Vec<_> = weapons.iter().filter(|w| w.0 == *asset).collect();
        let loaded = guns.iter().map(|w| w.1).sum::<i64>();
        match guns[..] {
            [] => _ = b.ranged(&path, *at, Kind::I32, 0, MOST.max(now)),
            [gun] if u32_at(d, gun.2).is_some_and(|rest| rest as i64 + loaded == now) => {
                b.ranged(&path, *at, Kind::I32, loaded, MOST.max(now));
                b.mirror_less(&path, gun.2, loaded);
            }
            // The two counts do not agree, so neither is changed.
            _ => b.info(&path, now),
        }
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn words(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    /// `of` is what the tag of a struct or an array adds after the size.
    fn prop(name: &str, ty: &str, of: &[u8], value: &[u8]) -> Vec<u8> {
        [words(name), words(ty), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], of.to_vec(), vec![0], value.to_vec()].concat()
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        [parts.concat(), words("None")].concat()
    }

    fn manager(name: &str, parts: &[Vec<u8>], rest: &[u8]) -> Vec<u8> {
        let data = [list(parts), vec![0; 4], rest.to_vec()].concat();
        let data = [(data.len() as u32).to_le_bytes().to_vec(), data].concat();
        [words(&format!("/Script/TSCGame.{name}")), list(&[prop("RawData", "ArrayProperty", &words("ByteProperty"), &data)])].concat()
    }

    fn number(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn synthetic() -> Vec<u8> {
        let asset = |id: &str| words(&format!("/Game/{id}.{id}"));
        let group = |items: &[(&str, i32)]| {
            let rows = items.iter().map(|(id, n)| [n.to_le_bytes().to_vec(), asset(id), vec![0; 4]].concat());
            [(items.len() as u32).to_le_bytes().to_vec(), rows.collect::<Vec<_>>().concat()].concat()
        };
        let bag = [group(&[("AID_Colt", 9), ("AID_Rifle", 4), ("AID_ColtM", 5)]), group(&[("RES_Rag", 3), ("RES_Alcohol", 21)])].concat();
        let gun = |id: &str, mag: i32, rest: i32| list(&[prop("AmmoItemData", "ObjectProperty", &[], &asset(id)), number("AmmoInMag", mag), number("AmmoInStock", rest)]);
        let guns = [gun("AID_Colt", 6, 3), gun("AID_ColtM", 1, 1)];
        let tag = prop("Weapons", "StructProperty", &[words("WeaponData"), vec![0; 16]].concat(), &[]);
        let weapons = prop("Weapons", "ArrayProperty", &words("StructProperty"), &[2u32.to_le_bytes().to_vec(), tag, guns.concat()].concat());
        let skills = [prop("TotalExperience", "FloatProperty", &[], &250f32.to_le_bytes()), number("FreeSkillPoints", 2)];
        [b"GVAS\x02\0\0\0".to_vec(), manager("InventoryTabManager", &[], &bag), manager("SkillsManager", &skills, &[]), manager("WeaponsManager", &[weapons], &[])].concat()
    }

    #[test]
    fn the_bag_and_the_weapon_stay_in_step() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Reed"]["Free skill points"], &t.view["Resources"]["Rags"], &t.view["Supplies"]["Pistol rounds"]), (&2.into(), &3.into(), &5.into()));
        assert!(t.set("/Resources/Rags", Value::from(21)).is_err());
        assert!(t.set("/Supplies/Revolver rounds", Value::from(5)).is_err(), "six are in the magazine");
        assert!(!t.editable.contains_key("/Supplies/Pistol rounds"), "its two counts do not agree");
        t.set("/Supplies/Revolver rounds", Value::from(40)).unwrap();
        t.set("/Resources/Rags", Value::from(20)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(super::weapons(&out).unwrap()[0].1, 6);
        assert_eq!(u32_at(&out, super::weapons(&out).unwrap()[0].2), Some(34));
        assert_eq!(parse(&out).unwrap().view["Supplies"]["Revolver rounds"], 40);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
