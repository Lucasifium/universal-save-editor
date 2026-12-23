//! The Legend of Zelda: Breath of the Wild `game_data.sav` (Wii U, big-endian, or Switch,
//! little-endian; about 0.9 to 1 MB): a 12-byte header, then pairs of a 32-bit value hash and
//! its 32-bit value. Values are found by hash; the inventory is 420 names of 16 four-letter
//! pieces (one per pair), with the counts in a second run of pairs.
//!
//! Hashes, item ids, English names and limits after marcrobledo/savegame-editors (MIT; names
//! datamined by MrCheeze, see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Breath of the Wild save";
const HEADERS: [u32; 16] = [
    0x24e2, 0x24ee, 0x2588, 0x29c0, 0x2a46, 0x2f8e, 0x3ef8, 0x3ef9, 0x471a, 0x471b, 0x471b, 0x471e, 0x0f423d, 0x0f423e, 0x0f423f, 0x4730,
];
static ITEMS_DATA: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/botw_items.txt"));
const MAX_ITEMS: usize = 420;

fn u32_at(d: &[u8], at: usize, be: bool) -> Option<u32> {
    let b: [u8; 4] = d.get(at..at + 4)?.try_into().ok()?;
    Some(if be { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) })
}

/// Which byte order the file is in, if it is a Breath of the Wild save.
fn order(d: &[u8]) -> Option<bool> {
    if !(896_976..=1_500_000).contains(&d.len()) {
        return None;
    }
    [true, false].into_iter().find(|&be| u32_at(d, 4, be) == Some(0xffff_ffff) && u32_at(d, 0, be).is_some_and(|h| HEADERS.contains(&h)))
}

pub fn looks(d: &[u8]) -> bool {
    order(d).is_some()
}

/// Position of the value that follows `hash`, searching on from `from`.
fn find(d: &[u8], be: bool, hash: u32, from: usize) -> Option<usize> {
    let mut i = from;
    while i + 8 <= d.len() {
        if u32_at(d, i, be) == Some(hash) {
            return Some(i + 4);
        }
        i += 8;
    }
    None
}

/// The hash in front of entry `i` of the list whose first value is at `first`.
fn at_hash(d: &[u8], be: bool, first: usize, i: usize) -> Option<u32> {
    u32_at(d, (first + i * 8).checked_sub(4)?, be)
}

fn name_at(d: &[u8], _be: bool, at: usize) -> String {
    let bytes: Vec<u8> = (0..16).filter_map(|k| d.get(at + k * 8..at + k * 8 + 4)).flatten().copied().take_while(|&c| c != 0).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// One kind of equipment: how its ids start, the lists that hold the bonus of the first,
/// second… piece, and the bonuses the game gives it.
struct Gear {
    group: &'static str,
    prefix: &'static str,
    kind: u32,
    value: u32,
    bonuses: &'static [(&'static str, u32)],
}

/// Set for the stronger form of a bonus.
const PLUS: u32 = 0x8000_0000;

const GEAR: [Gear; 3] = [
    Gear {
        group: "Bows",
        prefix: "Weapon_Bow_",
        kind: 0x0cbf_052a,
        value: 0x1e3f_d294,
        bonuses: &[(tx("Attack up"), 1), (tx("Attack up plus"), 1 | PLUS), (tx("Durability up"), 2), (tx("Durability up plus"), 2 | PLUS), (tx("Critical hit up"), 4), (tx("Critical hit up plus"), 4 | PLUS), (tx("Five-shot burst"), 0x10), (tx("Five-shot burst plus"), 0x10 | PLUS), (tx("Quick shot"), 0x40), (tx("Quick shot plus"), 0x40 | PLUS)],
    },
    Gear {
        group: "Shields",
        prefix: "Weapon_Shield_",
        kind: 0xc523_8d2b,
        value: 0x69f1_7e8a,
        bonuses: &[(tx("Durability up"), 2), (tx("Durability up plus"), 2 | PLUS), (tx("Shield surf up"), 0x80), (tx("Shield surf up plus"), 0x80 | PLUS), (tx("Shield guard up"), 0x100), (tx("Shield guard up plus"), 0x100 | PLUS)],
    },
    // Last: its prefix fits every weapon.
    Gear {
        group: "Weapons",
        prefix: "Weapon_",
        kind: 0x57ee_221d,
        value: 0xa6d9_26bc,
        bonuses: &[(tx("Attack up"), 1), (tx("Attack up plus"), 1 | PLUS), (tx("Durability up"), 2), (tx("Durability up plus"), 2 | PLUS), (tx("Critical hit up"), 4), (tx("Critical hit up plus"), 4 | PLUS), (tx("Long throw"), 8), (tx("Long throw plus"), 8 | PLUS)],
    },
];

/// The most uses a weapon can have left: 65,535, kept in hundredths.
const MAX_DURABILITY: i64 = 6_553_500;

fn label(id: &str) -> Option<&'static str> {
    ITEMS_DATA.lines().filter_map(|l| l.split_once('\t')).filter_map(|(_, l)| l.split_once('\t')).find(|(i, _)| *i == id).map(|(_, n)| n)
}

fn gear(b: &mut Builder, d: &[u8], be: bool, g: &Gear, nth: usize, id: &str, durability: usize) {
    let row = format!("{:02}", nth + 1);
    b.info(&[g.group, &row, "Item"], label(id).unwrap_or(id));
    b.ranged(&[g.group, &row, "Durability"], durability, Kind::U32, 1, MAX_DURABILITY);
    let (Some(kind), Some(value)) = (find(d, be, g.kind, 0x0c), find(d, be, g.value, 0x0c)) else { return };
    // Past the end of the list the next value's hash follows.
    if at_hash(d, be, kind, nth) != Some(g.kind) || at_hash(d, be, value, nth) != Some(g.value) {
        return;
    }
    let options: Vec<(String, u64)> = [(tx("No bonus"), 0)].iter().chain(g.bonuses).map(|(n, v)| (n.to_string(), u64::from(*v))).collect();
    let now = u32_at(d, kind + nth * 8, be).unwrap_or(0);
    let choices = Choices::new(&options);
    if choices.has(u64::from(now)) {
        b.pick_from(&[g.group, &row, "Bonus"], kind + nth * 8, Kind::U32, &choices);
    }
    b.ranged(&[g.group, &row, "Bonus value"], value + nth * 8, Kind::U32, 0, i64::from(i32::MAX));
}

/// The name of a piece of armour without its stars and the version that brought it, and its
/// number of stars.
fn base_and_level(name: &str) -> (&str, usize) {
    let name = name.split(" (v1.").next().unwrap_or(name);
    let base = name.trim_end_matches('\u{2605}');
    (base.trim_end(), name[base.len()..].chars().count())
}

/// The ids of the same piece with 0 to 4 stars, when the game has all of them.
fn levels(id: &str) -> Option<(usize, [&'static str; 5])> {
    let (base, level) = base_and_level(label(id)?);
    let part = id.rsplit('_').next()?;
    let mut out = [""; 5];
    for l in ITEMS_DATA.lines() {
        let mut c = l.split('\t');
        let (Some("clothes"), Some(i), Some(n)) = (c.next(), c.next(), c.next()) else { continue };
        let (b, n) = base_and_level(n);
        if b == base && i.ends_with(part) && n < 5 {
            // Two ids for one level: no telling which one the game would use.
            if !std::mem::replace(&mut out[n], i).is_empty() {
                return None;
            }
        }
    }
    (out.iter().all(|i| !i.is_empty()) && out[level] == id).then_some((level, out))
}

/// Dye colours in the order the game numbers them.
const DYES: [&str; 16] = [
    tx("Default colour"), tx("Blue"), tx("Red"), tx("Yellow"), tx("White"), tx("Black"), tx("Purple"), tx("Green"), tx("Light blue"), tx("Navy"), tx("Orange"), tx("Pink"),
    tx("Crimson"), tx("Light yellow"), tx("Brown"), tx("Grey"),
];

fn armour(b: &mut Builder, d: &[u8], be: bool, row: usize, id: &str, name_at: usize, dye: usize) {
    let row = format!("{row:03}");
    let name = label(id).unwrap_or(id);
    b.info(&["Armour", &row, "Item"], if levels(id).is_some() { base_and_level(name).0 } else { name });
    if let Some((level, _)) = levels(id) {
        b.count(&["Armour", &row, "Upgrade"], level as i64, 0, 4, format!("{}{name_at}", if be { 'b' } else { 'l' }));
    }
    // Pieces that can't be dyed hold -1.
    if u32_at(d, dye, be).is_some_and(|c| c < 16) {
        let options: Vec<(String, u64)> = DYES.iter().enumerate().map(|(i, n)| (n.to_string(), i as u64)).collect();
        b.pick(&["Armour", &row, "Dye colour"], dye, Kind::U32, &options);
    }
}

/// Writes the ids of upgraded pieces: each level is an item of its own in the save.
fn upgrade(out: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    for (tag, level) in chosen {
        let bad = || "this armour piece could not be found in the save again".to_string();
        let (at, level): (usize, usize) = (tag[1..].parse().map_err(|_| bad())?, level.parse().map_err(|_| bad())?);
        let (_, ids) = levels(&name_at(out, tag.starts_with('b'), at)).ok_or_else(bad)?;
        let mut new = ids.get(level).ok_or_else(bad)?.as_bytes().to_vec();
        new.resize(64, 0);
        for (k, piece) in new.chunks(4).enumerate() {
            out.get_mut(at + k * 8..at + k * 8 + 4).ok_or_else(bad)?.copy_from_slice(piece);
        }
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let be = order(d).ok_or("not a Breath of the Wild save")?;
    let mut b = Builder::new(d);
    b.big_endian = be;
    let mut from = 0x0c;
    let at = |hash: u32, from: &mut usize| -> Option<usize> {
        let p = find(d, be, hash, *from)?;
        *from = p + 4;
        Some(p)
    };
    // The hashes are in ascending order, so each search carries on from the last.
    let mut ent: std::collections::HashMap<u32, usize> = Default::default();
    for h in [
        0x0bee9e46u32, 0x0cbf052a, 0x1e3fd294, 0x23149bf8, 0x2906f327, 0x333aa6e5, 0x3adff047, 0x441b7231, 0x54679940, 0x57ee221d, 0x5f283289,
        0x6150c6be, 0x698266be, 0x69f17e8a, 0x6a09fc59, 0x73c29681, 0x7b74e117, 0x8a94e07a, 0x9383490e, 0x97f925c3, 0x982ba201, 0x9c6cfd3f,
        0xa40ba103, 0xa6d926bc, 0xc247b696, 0xc5238d2b, 0xc9328299, 0xce7afed3, 0xd913b769, 0xe1a0ca54, 0xea9def3f, 0xf1cf4807, 0xfda0cde4,
    ] {
        if let Some(p) = at(h, &mut from) {
            ent.insert(h, p);
        }
    }
    if let Some(&p) = ent.get(&0x23149bf8) {
        b.ranged(&["Player", "Rupees"], p, Kind::U32, 0, 999_999);
    }
    if let Some(&p) = ent.get(&0xce7afed3) {
        b.ranged(&["Player", "Monster parts (Mons)"], p, Kind::U32, 0, 999_999);
    }
    if let Some(&p) = ent.get(&0x2906f327) {
        b.ranged(&["Player", "Max hearts (4 per heart)"], p, Kind::U32, 4, 120);
    }
    if let Some(&p) = ent.get(&0x3adff047) {
        b.ranged(&["Player", "Max stamina (1000 per wheel)"], p, Kind::F32Int, 1000, 3000);
    }
    if let Some(&p) = ent.get(&0x8a94e07a) {
        b.ranged(&["Player", "Korok seeds found"], p, Kind::U32, 0, 900);
    }
    if let Some(&p) = ent.get(&0x54679940) {
        b.ranged(&["Player", "Hinox defeated"], p, Kind::U32, 0, 99_999);
    }
    if let Some(&p) = ent.get(&0x698266be) {
        b.ranged(&["Player", "Talus defeated"], p, Kind::U32, 0, 99_999);
    }
    if let Some(&p) = ent.get(&0x441b7231) {
        b.ranged(&["Player", "Molduga defeated"], p, Kind::U32, 0, 99_999);
    }
    if let Some(&p) = ent.get(&0x73c29681) {
        b.ranged(&["Player", "Play time (seconds)"], p, Kind::U32, 0, 4_000_000_000);
    }
    if let (Some(&names), Some(&qty)) = (ent.get(&0x5f283289), ent.get(&0x6a09fc59)) {
        let cat = |id: &str| -> Option<(&'static str, i64)> {
            let line = ITEMS_DATA.lines().find(|l| l.split('\t').nth(1) == Some(id))?;
            let c = line.split('\t').next()?;
            match c {
                "materials" => Some(("Materials", 999)),
                "food" => Some(("Food", 999)),
                "bows" if id.ends_with("Arrow") || id.ends_with("Arrow_A") => Some(("Arrows", 999)),
                _ if id == "Obj_KorokNuts" => Some(("Other", 900)),
                _ if id == "Obj_DungeonClearSeal" => Some(("Other", 120)),
                _ => None,
            }
        };
        let mut nth = [0usize; 3];
        let mut row = 0;
        for i in 0..MAX_ITEMS {
            let n_at = names + i * 0x80;
            let id = name_at(d, be, n_at);
            let q = qty + i * 8;
            if id.is_empty() || q + 4 > d.len() {
                continue;
            }
            if let Some((group, max)) = cat(&id) {
                b.ranged(&[group, &id, "Quantity"], q, Kind::U32, 0, max);
            } else if let Some(g) = GEAR.iter().position(|g| id.starts_with(g.prefix)) {
                gear(&mut b, d, be, &GEAR[g], nth[g], &id, q);
                nth[g] += 1;
            } else if id.starts_with("Armor_") {
                row += 1;
                armour(&mut b, d, be, row, &id, n_at, q);
            }
        }
    }
    for (name, hash) in [("Gerudo", 0x97f925c3u32), ("Goron", 0xf1cf4807), ("Rito", 0xfda0cde4)] {
        if let Some(&p) = ent.get(&hash) {
            b.ranged(&["Relics", name, "Handed in"], p, Kind::U32, 0, 99);
        }
    }
    if let (Some(&names), Some(&bond)) = (ent.get(&0x7b74e117), ent.get(&0xe1a0ca54)) {
        for i in 0..5 {
            let name = name_at(d, be, names + i * 0x80);
            if !name.is_empty() && at_hash(d, be, bond, i) == Some(0xe1a0ca54) {
                let row = format!("{}", i + 1);
                b.info(&["Horses", &row, "Name"], name);
                b.ranged(&["Horses", &row, "Bond (%)"], bond + i * 8, Kind::PercentF32, 0, 100);
            }
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(upgrade)).with_note(crate::i18n::tx("Close the game or emulator first. Key items and the map are not edited. Item names show in English.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_by_hash() {
        let be = true;
        let mut d = vec![0u8; 900_000];
        d[..4].copy_from_slice(&0x24eeu32.to_be_bytes());
        d[4..8].copy_from_slice(&0xffff_ffffu32.to_be_bytes());
        d[0x0c..0x10].copy_from_slice(&0x23149bf8u32.to_be_bytes());
        d[0x10..0x14].copy_from_slice(&500u32.to_be_bytes());
        assert_eq!(order(&d), Some(be));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Rupees", 999.into()).unwrap();
        assert_eq!(u32::from_be_bytes([doc.to_bytes().unwrap()[0x10], doc.to_bytes().unwrap()[0x11], doc.to_bytes().unwrap()[0x12], doc.to_bytes().unwrap()[0x13]]), 999);
    }

    /// Real saves in the folder `BOTW_SAVES`: they read, stay the same, and every kind of edit
    /// reads back.
    #[test]
    #[ignore]
    fn real_saves() {
        let mut seen = 0;
        for e in std::fs::read_dir(std::env::var("BOTW_SAVES").expect("BOTW_SAVES")).unwrap().flatten() {
            let p = if e.path().is_dir() { e.path().join("game_data.sav") } else { e.path() };
            let Ok(d) = std::fs::read(&p) else { continue };
            if !looks(&d) {
                continue;
            }
            seen += 1;
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let mut want = vec![];
            for (ptr, _) in parse(&d).unwrap().editable.iter() {
                let part = ptr.rsplit('/').next().unwrap();
                let new: serde_json::Value = match part {
                    "Durability" => 1234.into(),
                    "Bonus" => "Durability up plus".into(),
                    "Bonus value" => 7.into(),
                    "Upgrade" => 3.into(),
                    "Dye colour" => "Navy".into(),
                    "Bond (%)" => 50.0.into(),
                    "Handed in" => 9.into(),
                    _ => continue,
                };
                doc.set(&ptr, new.clone()).unwrap();
                want.push((ptr.to_string(), new));
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.view == again.view || doc.reshaped() && doc.agrees_with(&again));
            for (ptr, v) in &want {
                assert_eq!(again.view.pointer(ptr), Some(v), "{ptr}");
            }
            println!("{p:?}: {} set, {} bytes differ", want.len(), out.iter().zip(&d).filter(|(a, b)| a != b).count());
            for k in ["Weapons", "Bows", "Shields", "Armour", "Horses", "Relics"] {
                println!("  {k}: {}", parse(&d).unwrap().view.get(k).map(|v| v.to_string()).unwrap_or_default().chars().take(700).collect::<String>());
            }
        }
        assert!(seen > 0);
    }
}
