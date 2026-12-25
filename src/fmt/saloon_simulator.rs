//! Saloon Simulator, an Unreal Engine 5.4 save. The game keeps each of its parts as one row of
//! bytes, and the row holds properties again: the wallet in `PlayerData`, the bar's bottles in
//! `BarmanAssistData`, the kitchen's spices in `CookingAssistData`, and in `StorageData` how much
//! the storage room takes and what was bought for the saloon. The last two lists stand again in the
//! data of the `BPC_Storage` component, and both places are written.

use super::fields::{Builder, Checksum, Kind};
use super::ue5_tags::{find, map, one, part, row, tags};
use crate::tree::TreeDoc;
use std::collections::HashSet;
use std::ops::Range;

pub const KIND: &str = "Saloon Simulator save";

const CLASS: &[u8] = b"SaloonSimulator.SaloonSaveGame\0";
const FIRST: &[u8] = b"\x0b\0\0\0PlayerData\0\x0f\0\0\0StructProperty\0";

/// The name the storage component's data is kept under.
const STORE: &[u8] = b"BPC_Storage.BPC_Storage_C\0";

const MONEY: &[u8] = b"\x06\0\0\0Money\0\x0e\0\0\0Int64Property\0";

/// The wallet stands in a second list, behind bytes the player's class writes on its own.
fn wallet(d: &[u8], me: Range<usize>) -> Option<usize> {
    let at = memchr::memmem::find(&d[me.clone()], MONEY)? + me.start;
    tags(&d[..me.end], at).next().filter(|t| t.value.len() == 8).map(|t| t.value.start)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memchr::memmem::find(&d[..d.len().min(0x2000)], CLASS).is_some()
}

/// `WhiskeyOnRock` is "Whiskey on rock", `Armchair_05b` is "Armchair 05b".
fn spoken(id: &str) -> String {
    let id = id.strip_prefix("BP_").unwrap_or(id);
    let mut out = String::new();
    let mut before = ' ';
    for c in id.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(if c == '_' { ' ' } else { c });
        }
        before = c;
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The saloon's money was not found in this save";
    let root = memchr::memmem::find(d, FIRST).ok_or(bad)?;
    let mut b = Builder::new(d);
    let me = find(d, root, "PlayerData", "StructProperty").and_then(|t| row(d, t.value.start, "PropertiesData")).ok_or(bad)?;
    let money = wallet(d, me).ok_or(bad)?;
    b.field(&["Saloon", "Money"], money, Kind::I64);
    if let Some(bar) = part(d, root, "BarmanAssistData") {
        if let Some(ice) = one(&bar, "GeneratedIceCount", "IntProperty") {
            b.field(&["Saloon", "Ice made"], ice.value.start, Kind::I32);
        }
        for (id, at) in map(d, &bar, "DrinkItemsVolume") {
            b.field(&["Bottles", &spoken(&id)], at, Kind::F32);
        }
    }
    let places = [("CookingAssistData", "SpicesSubcount", "Spices"), ("StorageData", "ItemStorageCapacity", "Storage room"), ("StorageData", "BoughtItems", "Bought for the saloon")];
    let mut seen = HashSet::new();
    let again = memchr::memmem::find(d, STORE).and_then(|at| part(d, at + STORE.len(), "Data")).unwrap_or_default();
    for (name, list, group) in places {
        let copies = if name == "StorageData" { map(d, &again, list) } else { vec![] };
        for (id, at) in part(d, root, name).map(|p| map(d, &p, list)).unwrap_or_default() {
            let shown = spoken(&id);
            if seen.insert((group, shown.clone())) {
                b.field(&[group, &shown], at, Kind::I32);
                if let Some((_, copy)) = copies.iter().find(|c| c.0 == id && d.get(c.1..c.1 + 4) == d.get(at..at + 4)) {
                    b.mirror(&[group, &shown], *copy);
                }
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::ue5_tags::written::{property, s};
    use serde_json::json;

    fn row(name: &str, inner: &[Vec<u8>]) -> Vec<u8> {
        let inner = [&[0][..], &inner.concat(), &s("None"), &[0; 4]].concat();
        property(name, "ArrayProperty", &["ByteProperty"], &[&(inner.len() as u32).to_le_bytes()[..], &inner].concat())
    }

    fn list(name: &str, kind: &str, all: &[(&str, [u8; 4])]) -> Vec<u8> {
        let mut v = [0u32.to_le_bytes(), (all.len() as u32).to_le_bytes()].concat();
        for (id, n) in all {
            v.extend(s(id));
            v.extend(n);
        }
        property(name, "MapProperty", &["NameProperty", kind], &v)
    }

    #[test]
    fn money_bottles_and_goods_are_edited_in_place() {
        let mut d = b"GVAS\x03\0\0\0".to_vec();
        d.extend(s("/Script/SaloonSimulator.SaloonSaveGame"));
        let me = [row("PropertiesData", &[property("First", "BoolProperty", &[], &[]), s("None"), vec![0; 6], property("Money", "Int64Property", &[], &1234i64.to_le_bytes())]), s("None")].concat();
        d.extend(property("PlayerData", "StructProperty", &["PlayerSaveData"], &me));
        d.extend(row("BarmanAssistData", &[list("DrinkItemsVolume", "FloatProperty", &[("SugarSyrup", 350f32.to_le_bytes())]), property("GeneratedIceCount", "IntProperty", &[], &3i32.to_le_bytes())]));
        d.extend(row("StorageData", &[list("BoughtItems", "IntProperty", &[("BP_Vase", 2i32.to_le_bytes()), ("Armchair_05b", 1i32.to_le_bytes())])]));
        d.extend(s("None"));
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Saloon": {"Money": 1234, "Ice made": 3}, "Bottles": {"Sugar syrup": 350.0}, "Bought for the saloon": {"Vase": 2, "Armchair 05b": 1}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Saloon/Money", json!(99_999)).unwrap();
        t.set("/Bought for the saloon/Vase", json!(5)).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(*parse(&new).unwrap().view, *t.view);
        assert!(parse(&d[..d.len() / 4]).is_err());
        // The storage component's own list gets the same number.
        let again = [s("/Game/Blueprints/Components/BPC_Storage.BPC_Storage_C"), row("Data", &[list("BoughtItems", "IntProperty", &[("BP_Vase", 2i32.to_le_bytes())])])].concat();
        let d = [d, again].concat();
        let mut t = parse(&d).unwrap();
        t.set("/Bought for the saloon/Vase", json!(7)).unwrap();
        let out = t.to_bytes().unwrap();
        let key = [s("BP_Vase"), 7i32.to_le_bytes().to_vec()].concat();
        assert_eq!(memchr::memmem::find_iter(&out, &key).count(), 2);
    }
}
