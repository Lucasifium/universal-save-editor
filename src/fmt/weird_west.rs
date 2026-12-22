//! Weird West saves (`WeirdWest*.sav`): Unreal properties without the usual header, packed with
//! zlib behind twelve bytes: the unpacked size, the size of the file and a version. The posse
//! stands in `PlayerSaveData`, the journey's hero first.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, int, int_at, props4, spaced, structs4, text_of, u32_at};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "Weird West save";
const HEAD: usize = 12;
const VERSION: usize = 9_999;
const BIGGEST: usize = 512 << 20;
/// The game keeps a stack of this many and starts another.
const STACK: i64 = 5;
const MOST_MONEY: i64 = 999_999;
const MOST_AMMO: i64 = 999;
const MOST_TOKENS: i64 = 99;
/// The counts follow the game's list of ammunition, which starts with "none".
const AMMO: [&str; 4] = [tx("Pistol rounds"), tx("Shotgun shells"), tx("Rifle rounds"), tx("Arrows")];

pub fn looks(d: &[u8]) -> bool {
    if d.len() < HEAD + 2 || u32_at(d, 4) != Some(d.len()) || u32_at(d, 8) != Some(VERSION) {
        return false;
    }
    let mut start = [0; 18];
    flate2::read::ZlibDecoder::new(&d[HEAD..]).read_exact(&mut start).is_ok() && start == *b"\x0e\0\0\0WorldSaveData\0"
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, 0).filter(|n| *n <= BIGGEST)?;
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(d.get(HEAD..)?).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

fn pack(_: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(vec![0; HEAD], flate2::Compression::default());
    let _ = z.write_all(inner);
    let mut out = z.finish().unwrap_or_default();
    for (at, v) in [(0, inner.len()), (4, out.len()), (8, VERSION)] {
        out[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = looks(d).then(|| unpack(d)).flatten().ok_or("This is not a Weird West save.")?;
    read(d, &inner).ok_or_else(|| "The posse in this Weird West save could not be read.".into())
}

fn read(file: &[u8], d: &[u8]) -> Option<TreeDoc> {
    let (all, _) = props4(d, 0)?;
    let (player, _) = props4(d, get(&all, "PlayerSaveData")?.at)?;
    let (count, mut at) = structs4(d, get(&player, "Data")?)?;
    let mut b = Builder::new(d);
    b.inside(file, pack);
    for n in 0..count {
        let (who, next) = props4(d, at)?;
        at = next;
        let (bag, _) = props4(d, get(&who, "Inventory")?.at)?;
        let name = text_of(d, &who, "FirstName").unwrap_or_default();
        if n > 0 {
            b.info(&["Posse", &n.to_string(), "Name"], name);
            continue;
        }
        b.info(&["Hero", "Name"], name);
        for (label, field, most) in [("Money", "MoneyAmount", MOST_MONEY), ("Nimp relics", "AbilityTokens", MOST_TOKENS), ("Golden aces of spades", "PerkTokens", MOST_TOKENS)] {
            if let Some(at) = int_at(&bag, field) {
                b.ranged(&["Hero", label], at, Kind::I32, 0, most);
            }
        }
        if let Some(ammo) = get(&bag, "AmmoAmounts").filter(|p| u32_at(d, p.at) == Some(AMMO.len() + 1) && p.end - p.at == 24) {
            for (i, label) in AMMO.iter().enumerate() {
                b.ranged(&["Ammunition", label], ammo.at + 8 + 4 * i, Kind::I32, 0, MOST_AMMO);
            }
        }
        let (items, mut at) = structs4(d, get(&bag, "Items")?)?;
        let mut piles = vec![];
        for _ in 0..items {
            let (item, next) = props4(d, at)?;
            at = next;
            if let (Some(id), Some(n), Some(at)) = (text_of(d, &item, "PickupName"), int(d, &item, "Count"), int_at(&item, "Count")) {
                piles.push((id, i64::from(n), at));
            }
        }
        // What never comes in twos may not stack at all, so only things that do are counted.
        let mut seen: Vec<String> = vec![];
        for (id, n, at) in piles.iter().filter(|p| piles.iter().any(|q| q.0 == p.0 && q.1 > 1)) {
            let name = spaced(id).replace("Elixer", "Elixir");
            // "Cutlet Raw" reads "Raw Cutlet".
            let name = name.strip_suffix(" Raw").map_or(name.clone(), |food| format!("Raw {food}"));
            let before = seen.iter().filter(|s| **s == name).count();
            seen.push(name.clone());
            let name = if before > 0 { format!("{name} ({})", before + 1) } else { name };
            b.ranged(&["Supplies", &name], *at, Kind::I32, (*n).clamp(1, 2), STACK.max(*n));
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, ty: &str, of: &[u8], value: &[u8]) -> Vec<u8> {
        [words(name), words(ty), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], of.to_vec(), vec![0], value.to_vec()].concat()
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        [parts.concat(), words("None")].concat()
    }

    fn group(name: &str, inner: &[u8]) -> Vec<u8> {
        prop(name, "StructProperty", &[words("Any"), vec![0; 16]].concat(), inner)
    }

    fn many(name: &str, of: &[Vec<u8>]) -> Vec<u8> {
        let tag = prop(name, "StructProperty", &[words("Any"), vec![0; 16]].concat(), &of.concat());
        prop(name, "ArrayProperty", &words("StructProperty"), &[(of.len() as u32).to_le_bytes().to_vec(), tag].concat())
    }

    fn number(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn save() -> Vec<u8> {
        let item = |id: &str, n: i32| list(&[prop("PickupName", "NameProperty", &[], &words(id)), number("Count", n)]);
        let ammo: Vec<u8> = [5i32, 0, 72, 90, 94, 36].iter().flat_map(|n| n.to_le_bytes()).collect();
        let bag = list(&[
            many("Items", &[item("Bandage", 5), item("Rifle02", 1), item("Bandage", 1)]),
            number("MoneyAmount", 712),
            prop("AmmoAmounts", "ArrayProperty", &words("IntProperty"), &ammo),
            number("AbilityTokens", 10),
            number("PerkTokens", 5),
        ]);
        let member = |name: &str| list(&[prop("FirstName", "StrProperty", &[], &words(name)), group("Inventory", &bag)]);
        let all = list(&[group("WorldSaveData", &list(&[])), group("PlayerSaveData", &list(&[many("Data", &[member("Jane"), member("Monte")])]))]);
        pack(&[], &all)
    }

    #[test]
    fn the_hero_changes_and_the_companion_stays() {
        let d = save();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Hero"]["Money"], 712);
        assert_eq!(t.view["Posse"]["1"]["Name"], "Monte");
        assert_eq!(t.view["Ammunition"]["Rifle rounds"], 94);
        assert!(t.view["Supplies"].get("Rifle 02").is_none());
        t.set("/Hero/Money", 9_000.into()).unwrap();
        t.set("/Supplies/Bandage (2)", 5.into()).unwrap();
        assert!(t.set("/Supplies/Bandage", 6.into()).is_err());
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        let t = parse(&out).unwrap();
        assert_eq!((&t.view["Hero"]["Money"], &t.view["Supplies"]["Bandage (2)"]), (&9_000.into(), &5.into()));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
