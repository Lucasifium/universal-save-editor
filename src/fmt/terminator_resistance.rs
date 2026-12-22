//! Terminator: Resistance saves: one zlib stream with its unpacked size after it. Inside are the
//! actors of every place visited, each with its own list of Unreal 4 properties. What the player
//! carries is written twice, once before the money and once after it.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, int_at, props4, structs4, text, u32_at};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};

pub const KIND: &str = "Terminator: Resistance save";
/// A finished game unpacks to 18 MB.
const MAX_SIZE: usize = 256 << 20;
/// The game's id for an item, the part of the screen it is on, and its name.
const ITEMS: [(&str, &str, &str); 24] = [
    ("B_AmmoSmall_C", "Ammunition", tx("Small-calibre rounds")),
    ("B_AmmoMedium_C", "Ammunition", tx("Medium-calibre rounds")),
    ("B_AmmoShotgunShell_C", "Ammunition", tx("Shotgun shells")),
    ("B_AmmoPlasmaCellRed_C", "Ammunition", tx("Red plasma cells")),
    ("B_AmmoPlasmaCellViolet_C", "Ammunition", tx("Violet plasma cells")),
    ("B_AmmoRocketLaserGuided_C", "Ammunition", tx("Laser-guided rockets")),
    ("B_AmmoRocketHeatHoming_C", "Ammunition", tx("Heat-seeking rockets")),
    ("B_AccGrenadePipe_C", "Equipment", tx("Pipe bombs")),
    ("B_AccGrenadeCan_C", "Equipment", tx("Can grenades")),
    ("B_AccBombSticky_C", "Equipment", tx("Sticky bombs")),
    ("B_AccBombLaser_C", "Equipment", tx("Laser mines")),
    ("B_AccDecoySound_C", "Equipment", tx("Sound decoys")),
    ("B_AccMedkitI_C", "Equipment", tx("Small medkits")),
    ("B_AccMedkitII_C", "Equipment", tx("Large medkits")),
    ("B_AccPainkillerEnduro_C", "Equipment", tx("Painkillers")),
    ("B_AccAdrenalineSlomo_C", "Equipment", tx("Adrenaline shots")),
    ("B_AccAburnerSpeed_C", "Equipment", tx("Speed boosters")),
    ("B_AccLockpick_C", "Equipment", tx("Lockpicks")),
    ("B_ResourceFabric_C", "Resources", tx("Fabric")),
    ("B_ResourceMetalScrap_C", "Resources", tx("Metal scrap")),
    ("B_ResourceChemical_C", "Resources", tx("Chemicals")),
    ("B_ResourceElectricPart_C", "Resources", tx("Electrical parts")),
    ("B_ResourceEnergyCell_C", "Resources", tx("Energy cells")),
    ("B_ResourceExplosive_C", "Resources", tx("Explosives")),
];

pub fn looks(d: &[u8]) -> bool {
    if d.len() < 64 || d[0] != 0x78 {
        return false;
    }
    let mut head = vec![];
    // The start is enough: the version, then the first level's name.
    let _ = ZlibDecoder::new(d).take(4096).read_to_end(&mut head);
    super::find_bytes(&head, b"/Game/Maps/Pasadena/").is_some()
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, d.len().checked_sub(4)?).filter(|&n| n <= MAX_SIZE)?;
    let mut out = vec![];
    ZlibDecoder::new(&d[..d.len() - 4]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

/// The file with its data replaced: the original bytes when it is what they already hold.
fn put_back(original: &[u8], data: &[u8]) -> Vec<u8> {
    if unpack(original).as_deref() == Some(data) {
        return original.to_vec();
    }
    let mut z = ZlibEncoder::new(vec![], Compression::default());
    // Writing to memory cannot fail.
    let _ = z.write_all(data);
    let mut out = z.finish().unwrap_or_default();
    out.extend((data.len() as u32).to_le_bytes());
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a save of Terminator: Resistance".into());
    }
    let data = unpack(d).ok_or("the save is damaged or cut short")?;
    read(d, &data).ok_or_else(|| "Terminator: Resistance's player could not be read".into())
}

fn all(d: &[u8], what: &[u8]) -> Vec<usize> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = d.get(at..).and_then(|rest| super::find_bytes(rest, what)) {
        out.push(at + i);
        at += i + 1;
    }
    out
}

/// Where the whole number of that name is, if the save has exactly one.
fn only(d: &[u8], name: &str) -> Option<usize> {
    let tag = [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0\x0c\0\0\0IntProperty\0\x04\0\0\0\0\0\0\0\0"].concat();
    match all(d, &tag)[..] {
        [at] if at + tag.len() + 4 <= d.len() => Some(at + tag.len()),
        _ => None,
    }
}

/// The things in the backpack whose slots start at `at`: each one's class and where its count is.
fn slots(d: &[u8], at: usize) -> Option<Vec<(String, usize)>> {
    let list = props4(d, at)?.0;
    let (n, mut at) = structs4(d, get(&list, "Slots")?)?;
    let mut out = vec![];
    for _ in 0..n {
        let (slot, next) = props4(d, at)?;
        at = next;
        let class = get(&slot, "ItemClass").filter(|p| p.end - p.at > 8);
        let class = class.and_then(|p| text(d, p.at + 4)).map(|t| t.0).unwrap_or_default();
        out.push((class, int_at(&slot, "Amount")?));
    }
    Some(out)
}

/// The player's backpack, and its second copy.
fn backpack(d: &[u8], money: usize) -> Option<(Vec<(String, usize)>, Vec<(String, usize)>)> {
    // Enemies and traders have backpacks as well, but no weapon of the player's in them.
    let bags = all(d, b"\x06\0\0\0Slots\0\x0e\0\0\0ArrayProperty\0");
    let bag = |at: &usize| slots(d, *at).filter(|b| b.iter().any(|s| s.0.starts_with("/Game/Blueprints/Weapons/WP_")));
    let split = bags.partition_point(|&at| at < money);
    let first = bags[..split].iter().rev().find_map(bag)?;
    let same = |b: &Vec<(String, usize)>| b.len() == first.len() && b.iter().zip(&first).all(|(x, y)| x.0 == y.0 && d[x.1..x.1 + 4] == d[y.1..y.1 + 4]);
    let mut twins = bags[split..].iter().filter_map(bag).filter(same);
    let twin = twins.next()?;
    twins.next().is_none().then_some((first, twin))
}

fn read(original: &[u8], d: &[u8]) -> Option<TreeDoc> {
    let money = only(d, "Money")?;
    let mut b = Builder::new(d);
    if let Some(at) = only(d, "ExpLevel") {
        b.info(&["Rivers", "Level"], super::fields::read(d, at, Kind::I32, false)?);
    }
    b.ranged(&["Rivers", "Scrip"], money, Kind::I32, 0, 999_999);
    if let Some(at) = only(d, "FreeSkillPoints") {
        // One for each level up to the last, 28.
        b.ranged(&["Rivers", "Free skill points"], at, Kind::I32, 0, 28);
    }
    if let Some((bag, twin)) = backpack(d, money) {
        for (id, part, name) in ITEMS {
            let of = |(class, _): &&(String, usize)| class.rsplit('.').next() == Some(id);
            // A thing in two piles is left alone.
            let mut piles = bag.iter().zip(&twin).filter(|(x, _)| of(x));
            if let (Some((pile, copy)), None) = (piles.next(), piles.next()) {
                let most = if part == "Ammunition" { 9999 } else { 999 };
                b.ranged(&[part, name], pile.1, Kind::I32, 1, most);
                b.mirror(&[part, name], copy.1);
            }
        }
    }
    b.inside(original, put_back);
    Some(b.finish(KIND, Checksum::None))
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

    fn number(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn bag(items: &[(&str, i32)]) -> Vec<u8> {
        let slot = |(id, n): &(&str, i32)| {
            let class = if id.is_empty() { 0u32.to_le_bytes().to_vec() } else { [1u32.to_le_bytes().to_vec(), words(&format!("/Game/Blueprints/{id}"))].concat() };
            [prop("ItemClass", "ObjectProperty", &[], &class), number("Amount", *n), words("None")].concat()
        };
        let tag = prop("Slots", "StructProperty", &[words("BackpackSlot"), vec![0; 16]].concat(), &[]);
        let rows: Vec<u8> = items.iter().flat_map(slot).collect();
        let list = prop("Slots", "ArrayProperty", &words("StructProperty"), &[(items.len() as u32).to_le_bytes().to_vec(), tag, rows].concat());
        [list, words("None")].concat()
    }

    fn synthetic() -> Vec<u8> {
        let own = bag(&[("Weapons/WP_Pistol.WP_Pistol_C", 1), ("I/B_AmmoSmall.B_AmmoSmall_C", 300), ("", 0), ("I/B_ResourceFabric.B_ResourceFabric_C", 8)]);
        let enemy = bag(&[("I/B_AmmoSmall.B_AmmoSmall_C", 20)]);
        let data = [words("4.21"), words("/Game/Maps/Pasadena/L01.L01"), own.clone(), enemy.clone(), number("Money", 613), number("ExpLevel", 6), number("FreeSkillPoints", 2), words("None"), enemy, own].concat();
        put_back(&[], &data)
    }

    #[test]
    fn both_copies_of_the_backpack_change() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Rivers"]["Scrip"], &t.view["Ammunition"]["Small-calibre rounds"], &t.view["Resources"]["Fabric"]), (&613.into(), &300.into(), &8.into()));
        t.set("/Resources/Fabric", Value::from(200)).unwrap();
        t.set("/Rivers/Scrip", Value::from(5000)).unwrap();
        let out = t.to_bytes().unwrap();
        let data = unpack(&out).unwrap();
        let (one, two) = backpack(&data, only(&data, "Money").unwrap()).unwrap();
        assert_eq!((u32_at(&data, one[3].1), u32_at(&data, two[3].1)), (Some(200), Some(200)));
        assert_eq!(parse(&out).unwrap().view["Rivers"]["Scrip"], 5000);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        let data = unpack(&d).unwrap();
        for n in 0..data.len() {
            let mut x = data.clone();
            x[n] ^= 0xFF;
            let _ = parse(&put_back(&[], &x));
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
