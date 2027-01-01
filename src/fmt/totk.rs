//! The Legend of Zelda: Tears of the Kingdom `progress.sav` (Switch or emulator, decrypted;
//! about 2.3 MB, little-endian): the magic 0x01020304, then from 0x28 pairs of a 32-bit value
//! hash and its 32-bit value up to the hash 0xa3db7114. Arrays (the pouches) are kept after
//! that table and the table's value is the array's position: a count, then the elements
//! (names are 64-byte strings, amounts are 32-bit numbers).
//!
//! Hashes (MurmurHash3 of the variable's name), item ids, English names and limits after
//! marcrobledo/savegame-editors (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::totk_armour;
use super::totk_names::name as item_label;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Tears of the Kingdom save";
const MAGIC: u32 = 0x0102_0304;
const TABLE: usize = 0x28;
const TABLE_END_HASH: u32 = 0xa3db_7114;

const MAX_LIFE: u32 = 0xfbe0_1da1;
const RUPEES: u32 = 0xa779_21d7;
const MAX_STAMINA: u32 = 0xf921_2c74;
const MAX_ENERGY: u32 = 0xafd0_1d68;
const PONY_POINTS: u32 = 0x15ec_5858;
const MATERIAL_NAMES: u32 = 0xd96e_bf12;
const MATERIAL_STOCK: u32 = 0xde2d_8500;
const ARROW_NAMES: u32 = 0x24dd_3262;
const ARROW_STOCK: u32 = 0x53b2_7d94;

// Equipment pouches: the arrays of names, durabilities, bonus kinds (the hash of the kind's
// name), bonus values and, for weapons and shields, the fused item's name.
struct Gear {
    group: &'static str,
    name: u32,
    life: u32,
    kind: u32,
    value: u32,
    fused: Option<u32>,
    bonuses: &'static [(&'static str, u32)],
}

const NO_BONUS: (&str, u32) = (tx("No bonus"), 0xb6ee_de09);
const DURABILITY_UP: (&str, u32) = (tx("Durability up"), 0xd5ca_d39b);
const DURABILITY_UP_PLUS: (&str, u32) = (tx("Durability up plus"), 0xb2c9_43ee);
const ATTACK_UP: (&str, u32) = (tx("Attack up"), 0xa938_4c6c);
const ATTACK_UP_PLUS: (&str, u32) = (tx("Attack up plus"), 0xdad1_0617);

const GEAR: [Gear; 3] = [
    Gear {
        group: "Weapons",
        name: 0x65ef_d0be,
        life: 0x8b12_d062,
        kind: 0xdd84_6288,
        value: 0xfda1_d214,
        fused: Some(0x8070_7cad),
        bonuses: &[NO_BONUS, DURABILITY_UP, DURABILITY_UP_PLUS, ATTACK_UP, ATTACK_UP_PLUS, (tx("Critical hit up"), 0xd0ef_ac53), (tx("Throw distance up"), 0x9659_c804)],
    },
    Gear {
        group: "Bows",
        name: 0x791c_4a0b,
        life: 0x6058_9200,
        kind: 0xd59a_eed5,
        value: 0xdfd2_16f2,
        fused: None,
        bonuses: &[NO_BONUS, DURABILITY_UP, DURABILITY_UP_PLUS, ATTACK_UP, ATTACK_UP_PLUS, (tx("Quick shot"), 0x7d50_5bc4), (tx("Five arrows"), 0x9340_69cd)],
    },
    Gear {
        group: "Shields",
        name: 0x2731_90f4,
        life: 0xc341_6d19,
        kind: 0x464b_410c,
        value: 0xa6a3_8304,
        fused: Some(0xc958_33d9),
        bonuses: &[NO_BONUS, DURABILITY_UP, DURABILITY_UP_PLUS, (tx("Block up"), 0x37ea_e30f), (tx("Block up plus"), 0x0b3c_94e5)],
    },
];

/// Where each hash's value sits, for every pair of the table; None if the file is not a
/// Tears of the Kingdom save.
fn table(d: &[u8]) -> Option<HashMap<u32, usize>> {
    if !(2_000_000..4_194_304).contains(&d.len()) || u32_at(d, 0)? != MAGIC {
        return None;
    }
    let mut map = HashMap::new();
    let mut i = TABLE;
    loop {
        let h = u32_at(d, i)?;
        map.insert(h, i + 4);
        if h == TABLE_END_HASH {
            break;
        }
        i += 8;
    }
    [MAX_LIFE, RUPEES, MAX_STAMINA, MAX_ENERGY, MATERIAL_NAMES, MATERIAL_STOCK].iter().all(|h| map.contains_key(h)).then_some(map)
}

pub fn looks(d: &[u8]) -> bool {
    table(d).is_some()
}

/// Position of an array's first element and its count.
fn array(d: &[u8], map: &HashMap<u32, usize>, hash: u32) -> Option<(usize, usize)> {
    let at = u32_at(d, *map.get(&hash)?)? as usize;
    let n = u32_at(d, at)? as usize;
    (at + 4 + n.min(100_000) * 4 <= d.len() && n <= 4096).then_some((at + 4, n))
}

fn item_name(d: &[u8], at: usize) -> Option<String> {
    let raw = d.get(at..at + 0x40)?;
    let end = raw.iter().position(|&b| b == 0).unwrap_or(0x40);
    let s = std::str::from_utf8(&raw[..end]).ok()?;
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).then(|| s.to_string())
}

/// Highest amount the game keeps of a pouch item.
fn cap(id: &str) -> i64 {
    match id {
        "Item_Ore_L" | "Item_Ore_M" | "Energy_Material_01" => 999_999,
        _ => 999,
    }
}

fn pouch(b: &mut Builder, d: &[u8], map: &HashMap<u32, usize>, group: &str, names: u32, stock: u32) {
    let (Some((n_at, n)), Some((s_at, s))) = (array(d, map, names), array(d, map, stock)) else { return };
    let mut seen = std::collections::HashSet::new();
    for i in 0..n.min(s) {
        let Some(id) = item_name(d, n_at + i * 0x40) else { continue };
        if seen.insert(id.clone()) {
            b.ranged(&[group, &id, "Quantity"], s_at + i * 4, Kind::U32, 0, cap(&id));
        }
    }
}

/// The words of a part's id without the kind before them and the letter and number after:
/// "DgnObj_Small_SpikeDynamic_A_01" is "Small Spike Dynamic".
fn part_words(id: &str) -> String {
    let short = |w: &&str| w.len() == 1 || w.len() == 2 && w.bytes().all(|c| c.is_ascii_digit());
    let words: Vec<&str> = id.split('_').filter(|w| !w.is_empty() && !w.ends_with("Obj")).filter(|w| !short(w)).collect();
    let mut out = String::new();
    for c in words.join(" ").chars() {
        if c.is_uppercase() && out.ends_with(char::is_lowercase) {
            out.push(' ');
        }
        out.push(c);
    }
    if out.is_empty() { id.to_string() } else { out }
}

/// The equipment pouches, one row per slot with an item. The durability and the bonus can be
/// changed; the item and what is fused to it are shown as they are.
fn gear(b: &mut Builder, d: &[u8], map: &HashMap<u32, usize>, g: &Gear) {
    let (Some((n_at, n)), Some((l_at, l)), Some((k_at, k)), Some((v_at, v))) = (array(d, map, g.name), array(d, map, g.life), array(d, map, g.kind), array(d, map, g.value)) else { return };
    let fused = g.fused.and_then(|h| array(d, map, h));
    for i in 0..n.min(l).min(k).min(v) {
        let Some(id) = item_name(d, n_at + i * 0x40) else { continue };
        let row = format!("{:02}", i + 1);
        let shown = item_label(&id).unwrap_or(&id).to_string();
        b.info(&[g.group, &row, "Item"], shown);
        if let Some((f_at, _)) = fused.filter(|(_, f)| i < *f) {
            let text = item_name(d, f_at + i * 0x40).map(|f| item_label(&f).map_or_else(|| part_words(&f), str::to_string)).unwrap_or_default();
            b.info(&[g.group, &row, "Fused with"], text);
        }
        b.ranged(&[g.group, &row, "Durability"], l_at + i * 4, Kind::I32, 1, i64::from(i32::MAX));
        let options: Vec<(String, u64)> = g.bonuses.iter().map(|(label, h)| (label.to_string(), *h as u64)).collect();
        b.pick(&[g.group, &row, "Bonus"], k_at + i * 4, Kind::U32, &options);
        b.ranged(&[g.group, &row, "Bonus value"], v_at + i * 4, Kind::I32, -1, OPEN);
    }
}

const ARMOUR_NAMES: u32 = 0x754e_8549;
const ARMOUR_DYE: u32 = 0x183e_2a32;
/// Dye colours in the order Breath of the Wild numbers them, with the hash this game keeps.
pub(super) const DYES: [(&str, u32); 16] = [
    (tx("Default colour"), 0xb6ee_de09),
    (tx("Blue"), 0xe291_1aba),
    (tx("Red"), 0x6e1a_9181),
    (tx("Yellow"), 0xc03f_6678),
    (tx("White"), 0x4402_060c),
    (tx("Black"), 0x6cbc_3cb4),
    (tx("Purple"), 0x7f0a_e256),
    (tx("Green"), 0x7c9b_6ddb),
    (tx("Light blue"), 0x0166_6931),
    (tx("Navy"), 0x0adf_d3a1),
    (tx("Orange"), 0x619e_c353),
    (tx("Pink"), 0xeaf2_6a09),
    (tx("Crimson"), 0xf8bd_f528),
    (tx("Light yellow"), 0xdf26_c6da),
    (tx("Brown"), 0xb364_bb2c),
    (tx("Grey"), 0x7622_66bf),
];

/// The armour pouch, one row per piece owned. Pieces that can be dyed get their colour as a
/// drop-down, and pieces the Great Fairies can upgrade their level (0 to 4). Each level is a
/// piece of its own in the save, so a new level changes the piece's id (see `upgrade`).
fn armour(b: &mut Builder, d: &[u8], map: &HashMap<u32, usize>) {
    let (Some((n_at, n)), Some((c_at, c))) = (array(d, map, ARMOUR_NAMES), array(d, map, ARMOUR_DYE)) else { return };
    let options: Vec<(String, u64)> = DYES.iter().map(|(label, h)| (label.to_string(), u64::from(*h))).collect();
    for i in 0..n.min(c) {
        let Some(id) = item_name(d, n_at + i * 0x40) else { continue };
        let row = format!("{:03}", i + 1);
        b.info(&["Armour", &row, "Item"], totk_armour::name(&id).unwrap_or(&id));
        if let Some(level) = totk_armour::level(&id).filter(|_| (0..=4).all(|l| totk_armour::at_level(&id, l).is_some())) {
            b.count(&["Armour", &row, "Upgrade"], level as i64, 0, 4, (n_at + i * 0x40).to_string());
        }
        if totk_armour::dyeable(&id) {
            b.pick(&["Armour", &row, "Dye colour"], c_at + i * 4, Kind::U32, &options);
        }
    }
}

/// Writes the ids of upgraded pieces: the tag is where the id is, the choice its new level.
fn upgrade(out: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    for (tag, level) in chosen {
        let bad = || "this armour piece could not be found in the save again".to_string();
        let (at, level): (usize, usize) = (tag.parse().map_err(|_| bad())?, level.parse().map_err(|_| bad())?);
        let id = item_name(out, at).ok_or_else(bad)?;
        if totk_armour::level(&id) == Some(level) {
            continue;
        }
        let new = totk_armour::at_level(&id, level).ok_or_else(bad)?;
        let field = out.get_mut(at..at + 0x40).ok_or_else(bad)?;
        field.fill(0);
        field[..new.len()].copy_from_slice(new.as_bytes());
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let map = table(d).ok_or(problem!(OtherFile, "not a Tears of the Kingdom save"))?;
    let mut b = Builder::new(d);
    let at = |h: u32| map.get(&h).copied();
    if let Some(p) = at(RUPEES) {
        b.ranged(&["Player", "Rupees"], p, Kind::U32, 0, 999_999);
    }
    if let Some(p) = at(MAX_LIFE) {
        b.ranged(&["Player", "Max hearts (4 per heart)"], p, Kind::U32, 4, 160);
    }
    if let Some(p) = at(MAX_STAMINA) {
        b.ranged(&["Player", "Max stamina (1000 per wheel)"], p, Kind::F32Int, 1000, 3000);
    }
    if let Some(p) = at(MAX_ENERGY) {
        b.ranged(&["Player", "Battery size"], p, Kind::F32Int, 3000, 48_000);
    }
    if let Some(p) = at(PONY_POINTS) {
        b.ranged(&["Player", "Pony points"], p, Kind::U32, 0, OPEN);
    }
    pouch(&mut b, d, &map, "Materials", MATERIAL_NAMES, MATERIAL_STOCK);
    pouch(&mut b, d, &map, "Arrows", ARROW_NAMES, ARROW_STOCK);
    for g in &GEAR {
        gear(&mut b, d, &map, g);
    }
    armour(&mut b, d, &map);
    Ok(b.finish_with(KIND, Checksum::None, Some(upgrade)).with_note(crate::i18n::tx("Close the game or emulator first. Food, key items and the map are not edited. Item names show in English.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 2_307_656];
        d[..4].copy_from_slice(&MAGIC.to_le_bytes());
        let pairs = [(MAX_LIFE, 40u32), (RUPEES, 500), (MAX_STAMINA, 1000f32.to_bits()), (MAX_ENERGY, 3000f32.to_bits()), (PONY_POINTS, 7), (MATERIAL_NAMES, 0x40000), (MATERIAL_STOCK, 0x50000), (TABLE_END_HASH, 0)];
        for (k, (h, v)) in pairs.iter().enumerate() {
            d[TABLE + k * 8..TABLE + k * 8 + 4].copy_from_slice(&h.to_le_bytes());
            d[TABLE + k * 8 + 4..TABLE + k * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        d[0x40000..0x40004].copy_from_slice(&2u32.to_le_bytes());
        d[0x40004..0x4000e].copy_from_slice(b"Item_Ore_L");
        d[0x40044..0x4004e].copy_from_slice(b"BombFruit\0");
        d[0x50000..0x50004].copy_from_slice(&2u32.to_le_bytes());
        d[0x50004..0x50008].copy_from_slice(&3427u32.to_le_bytes());
        d[0x50008..0x5000c].copy_from_slice(&105u32.to_le_bytes());
        d
    }

    #[test]
    fn edits_by_hash_and_pouch() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Rupees", 999.into()).unwrap();
        doc.set("/Materials/BombFruit/Quantity", 999.into()).unwrap();
        doc.set("/Player/Max stamina (1000 per wheel)", 3000.into()).unwrap();
        assert!(doc.set("/Materials/BombFruit/Quantity", 1000.into()).is_err());
        doc.set("/Materials/Item_Ore_L/Quantity", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32_at(&out, TABLE + 12), Some(999));
        assert_eq!(u32_at(&out, 0x50008), Some(999));
        assert_eq!(u32_at(&out, 0x50004), Some(5000));
        assert_eq!(f32::from_bits(u32_at(&out, TABLE + 20).unwrap()), 3000.0);
        assert_eq!(out.len(), d.len());
    }

    /// One weapon slot: a Master Sword fused with a material, and one empty slot.
    fn with_weapon() -> Vec<u8> {
        let mut d = sample();
        let pairs = [(MAX_LIFE, 40u32), (RUPEES, 500), (MAX_STAMINA, 1000f32.to_bits()), (MAX_ENERGY, 3000f32.to_bits()), (GEAR[0].name, 0x60000), (GEAR[0].life, 0x61000), (GEAR[0].kind, 0x62000), (GEAR[0].value, 0x63000), (GEAR[0].fused.unwrap(), 0x64000), (MATERIAL_NAMES, 0x40000), (MATERIAL_STOCK, 0x50000), (TABLE_END_HASH, 0)];
        for (k, (h, v)) in pairs.iter().enumerate() {
            d[TABLE + k * 8..TABLE + k * 8 + 4].copy_from_slice(&h.to_le_bytes());
            d[TABLE + k * 8 + 4..TABLE + k * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        for at in [0x60000, 0x61000, 0x62000, 0x63000, 0x64000] {
            d[at..at + 4].copy_from_slice(&2u32.to_le_bytes());
        }
        d[0x60004..0x60004 + 16].copy_from_slice(b"Weapon_Sword_070");
        d[0x64004..0x64004 + 14].copy_from_slice(b"Item_Enemy_999");
        d[0x61004..0x61008].copy_from_slice(&40u32.to_le_bytes());
        d[0x62004..0x62008].copy_from_slice(&GEAR[0].bonuses[0].1.to_le_bytes());
        d[0x63004..0x63008].copy_from_slice(&u32::MAX.to_le_bytes());
        d
    }

    #[test]
    fn weapons_edit_durability_and_bonus() {
        let d = with_weapon();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = &doc.view;
        assert_eq!(v.pointer("/Weapons/01/Item").unwrap(), "Master Sword");
        assert_eq!(v.pointer("/Weapons/01/Fused with").unwrap(), "Item Enemy 999");
        assert_eq!(v.pointer("/Weapons/01/Bonus").unwrap(), tx("No bonus"));
        assert!(v.pointer("/Weapons/02").is_none(), "an empty slot has no row");
        doc.set("/Weapons/01/Durability", 99.into()).unwrap();
        doc.set("/Weapons/01/Bonus", tx("Attack up plus").into()).unwrap();
        doc.set("/Weapons/01/Bonus value", 10.into()).unwrap();
        assert!(doc.set("/Weapons/01/Durability", 0.into()).is_err());
        assert!(doc.set("/Weapons/01/Bonus", tx("Block up").into()).is_err());
        assert!(!doc.read_only_reason("/Weapons/01/Fused with").is_empty());
        assert!(doc.read_only_reason("/Weapons/01/Durability").is_empty());
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32_at(&out, 0x61004), Some(99));
        assert_eq!(u32_at(&out, 0x62004), Some(GEAR[0].bonuses[4].1));
        assert_eq!(u32_at(&out, 0x63004), Some(10));
        let diff = d.iter().zip(&out).filter(|(a, b)| a != b).count();
        assert!(diff <= 9, "only the three values change, not {diff} bytes");
    }

    /// Research aid: a real save (TOTK_SAMPLE=path) reads, round-trips and keeps every other byte.
    #[test]
    #[ignore]
    fn real_save_edits_equipment() {
        let d = std::fs::read(std::env::var("TOTK_SAMPLE").expect("TOTK_SAMPLE")).unwrap();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for group in ["Weapons", "Bows", "Shields"] {
            let rows = doc.view.get(group).and_then(|v| v.as_object()).map(|o| o.len()).unwrap_or(0);
            println!("{group}: {rows} rows");
            assert!(rows > 0);
        }
        println!("{}", doc.view.pointer("/Weapons/01").unwrap());
        let armour = doc.view.get("Armour").and_then(|v| v.as_object()).expect("armour rows");
        let dyed = armour.values().filter(|r| r.get("Dye colour").is_some()).count();
        println!("Armour: {} rows, {dyed} dyeable; first {}", armour.len(), armour.values().next().unwrap());
        assert!(!armour.is_empty());
        let rows: Vec<String> = armour.iter().filter(|(_, r)| r.get("Upgrade").is_some()).map(|(k, _)| format!("/Armour/{k}/Upgrade")).collect();
        println!("{} pieces have levels", rows.len());
        let mut all = doc.clone();
        for p in &rows {
            all.set(p, 4.into()).unwrap();
        }
        let full = parse(&all.to_bytes().unwrap()).unwrap();
        assert!(rows.iter().all(|p| full.view.pointer(p).unwrap() == 4));
        doc.set("/Weapons/03/Durability", 77.into()).unwrap();
        doc.set("/Bows/01/Bonus", tx("Quick shot").into()).unwrap();
        doc.set("/Shields/02/Bonus value", 3.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let diff = d.iter().zip(&out).filter(|(a, b)| a != b).count();
        println!("{diff} bytes changed");
        assert!(diff <= 12);
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Weapons/03/Durability").unwrap(), 77);
        assert_eq!(again.view.pointer("/Bows/01/Bonus").unwrap(), tx("Quick shot"));
        assert_eq!(again.view.pointer("/Shields/02/Bonus value").unwrap(), 3);
        assert_eq!(again.to_bytes().unwrap(), out);
    }

    #[test]
    fn armour_upgrades_change_the_piece() {
        let mut d = with_weapon();
        for (k, h, v) in [(4, ARMOUR_NAMES, 0x70000u32), (5, ARMOUR_DYE, 0x71000)] {
            d[TABLE + k * 8..TABLE + k * 8 + 4].copy_from_slice(&h.to_le_bytes());
            d[TABLE + k * 8 + 4..TABLE + k * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        for at in [0x70000, 0x71000] {
            d[at..at + 4].copy_from_slice(&3u32.to_le_bytes());
        }
        // A piece whose last level has a longer id, one with none, and an empty slot.
        d[0x70004..0x70004 + 14].copy_from_slice(b"Armor_179_Head");
        d[0x70044..0x70044 + 14].copy_from_slice(b"Armor_022_Head");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Armour/001/Upgrade").unwrap(), 0);
        doc.set("/Armour/001/Upgrade", 4.into()).unwrap();
        assert!(doc.set("/Armour/001/Upgrade", 5.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(item_name(&out, 0x70004).unwrap(), "Armor_1149_Head");
        assert_eq!(item_name(&out, 0x70044).unwrap(), "Armor_022_Head");
        let mut back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Armour/001/Upgrade").unwrap(), 4);
        back.set("/Armour/001/Upgrade", 0.into()).unwrap();
        assert_eq!(back.to_bytes().unwrap(), d);
    }

    #[test]
    fn armour_names_levels_and_dye() {
        use super::totk_armour as a;
        assert!(a::NAMES.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(a::level("Armor_003_Head"), Some(2));
        assert_eq!(a::level("Armor_001_Head"), Some(0));
        assert!(a::dyeable("Armor_003_Head"), "an upgraded Hylian Hood still dyes like its base");
        assert!(!a::dyeable("Armor_1043_Upper") || a::DYEABLE.contains(&"1043"));
        assert!(!a::dyeable("Armor_999_Head"));
        // the colour hashes are the editor's names hashed: no two alike
        let mut h: Vec<u32> = DYES.iter().map(|d| d.1).collect();
        h.sort();
        h.dedup();
        assert_eq!(h.len(), DYES.len());
    }

    #[test]
    fn names_are_sorted() {
        assert!(super::super::totk_names::NAMES.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(item_label("Weapon_Sword_070"), Some("Master Sword"));
    }

    #[test]
    fn rejects_other_files() {
        assert!(!looks(&[0u8; 2_307_656]));
        assert!(!looks(b"short"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("with_weapon", &with_weapon(), 30);
    }
}
