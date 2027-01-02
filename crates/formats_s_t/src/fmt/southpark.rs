//! South Park: The Stick of Truth saves (`Checkpoint N.sav`, `Save Slot NNN.sav`): "SAVE", version
//! 5, the time, and the line the load screen shows ("LV 15, 10:00:06, place"). Everything after
//! that is plain, with no checksum. The backpack is a count and then one 416-byte record per item:
//! an "item<number>" name, the item's icon, and a block with its kind, grade and count. The hero's
//! experience, points and money stand around a fixed mark, as in the PlayStation 3 codes of
//! apollo-patches (GPL-3.0).

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::u32_at;
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "South Park: The Stick of Truth save";

const LABEL: usize = 0x14;
const RECORD: usize = 416;
const ICON: usize = 0x2c;
const GRADE: usize = 0x5c;
const COUNT: usize = 0x64;
const SLOT: usize = 0x90;
/// A slot number shared by weapons and by everything used up in a fight.
const HAND: usize = 4;
/// The most of one consumable the backpack holds.
const MOST: i64 = 10;

/// Stands behind the hero's level, experience and points; the money follows it.
const HERO: &[u8] = &0x53CB_55CFu32.to_le_bytes();
const TOP_LEVEL: usize = 15;
/// Name, place counted from the mark, and the most a published code sets.
const VALUES: [(&str, isize, i64); 5] = [
    ("Experience", -24, OPEN),
    ("Upgrade points", -16, OPEN),
    ("Perk points", -12, OPEN),
    ("Money (in cents)", 1660, OPEN),
    ("Canadian money (in cents)", 1708, OPEN),
];

/// Icons whose own name says too little.
const NAMES: [(&str, &str); 12] = [
    ("ic_item_ptn01_revive", "Revive potion"),
    ("ic_item_ptn_coffee", "Coffee"),
    ("ic_item_ptn_ultra_speed", "Speed potion"),
    ("ic_item_wg01_weightgain4000", "Weight Gain 4000"),
    ("ic_item_chip_burrito", "Burrito"),
    ("ic_item_snacky_smores", "Snacky S'mores"),
    ("ic_item_city_wok", "City Wok takeout"),
    ("ic_item_apple_juice_btl", "Apple juice"),
    ("ic_item_redballs", "Red balls"),
    ("ic_item_tsao", "General Tsao"),
    ("ic_wpn_thrown_w_balloon", "Water balloon"),
    ("ic_weapon_thrown_pos", "Thrown dung"),
];

fn text(d: &[u8], at: usize, most: usize) -> Option<&str> {
    let s = d.get(at..at + most)?;
    std::str::from_utf8(s.split(|&b| b == 0).next()?).ok()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"SAVE\x05\0\0\0") && d.get(LABEL..LABEL + 3) == Some(&b"LV "[..]) && d.windows(4).take(0x200).any(|w| w == b"OPF_")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a South Park: The Stick of Truth save").into());
    }
    read(d).ok_or_else(|| problem!(Damaged, "this South Park: The Stick of Truth save could not be read").into())
}

/// The first item record and how many there are: the count sits twelve bytes ahead of them, and
/// every record has to be one.
fn backpack(d: &[u8]) -> Option<(usize, usize)> {
    let fits = |at: usize| (d.get(at..at + 4)? == b"item" && text(d, at + ICON, 32)?.starts_with("ic")).then_some(());
    // No backpack comes near this many; the cap keeps a damaged file from being walked for minutes.
    let start = |at: usize| {
        fits(at)?;
        let n = u32_at(d, at - 12)?;
        ((1..=4096).contains(&n) && at + n * RECORD <= d.len()).then_some((at, n))
    };
    (12..d.len().saturating_sub(RECORD)).filter_map(start).take(64).find(|&(at, n)| (0..n).all(|i| fits(at + i * RECORD).is_some()))
}

/// Where the mark is. The level stands twice in front of it.
fn hero(d: &[u8]) -> Option<usize> {
    let fits = |&at: &usize| at >= 48 && at + 1712 <= d.len() && u32_at(d, at - 28) == u32_at(d, at - 36) && u32_at(d, at - 28).is_some_and(|n| (1..=TOP_LEVEL).contains(&n));
    let mut all = memchr::memmem::find_iter(d, HERO).filter(fits);
    all.next().filter(|_| all.next().is_none())
}

fn title(icon: &str) -> String {
    if let Some((_, name)) = NAMES.iter().find(|(i, _)| *i == icon) {
        return name.to_string();
    }
    let body = ["ic_item_", "ic_wpn_thrown_", "ic_weapon_thrown_"].iter().find_map(|p| icon.strip_prefix(p)).unwrap_or(icon).replace('_', " ");
    let mut c = body.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    // The label is written over the previous one, so it ends at its first zero.
    let label = d.get(LABEL..)?.split(|&c| c == 0).next()?;
    let label = String::from_utf8_lossy(&label[..label.len().min(200)]).into_owned();
    let mut parts = label.splitn(3, ", ");
    if let Some(n) = parts.next().and_then(|l| l.strip_prefix("LV ")?.trim().parse::<i64>().ok()) {
        b.info(&["Save", "Level"], n);
    }
    for name in ["Play time", "Place"] {
        if let Some(v) = parts.next() {
            b.info(&["Save", name], v);
        }
    }
    if let Some(at) = hero(d) {
        for (name, from, most) in VALUES {
            b.ranged(&["Hero", name], at.checked_add_signed(from)?, Kind::U32, 0, most);
        }
    }
    let (first, n) = backpack(d)?;
    let mut used: Map<String, Value> = Map::new();
    let (mut weapons, mut costumes, mut patches) = (0, 0, 0);
    for r in (0..n).map(|i| first + i * RECORD) {
        let icon = text(d, r + ICON, 32)?;
        let used_up = icon.starts_with("ic_item_") || icon.contains("_thrown_");
        if used_up && u32_at(d, r + SLOT)? == HAND && u32_at(d, r + GRADE)? == 1 && u32_at(d, r + COUNT)? & 0xffff > 0 {
            let key = unique_key(&used, &title(icon));
            used.insert(key.clone(), Value::Null);
            b.ranged(&["Consumables", &key], r + COUNT, Kind::U16, 1, MOST);
        } else if icon.starts_with("ic_wpn_") {
            weapons += 1;
        } else if icon.starts_with("ic_cstm_") {
            costumes += 1;
        } else if icon.starts_with("icon_strap-on_") {
            patches += 1;
        }
    }
    b.info(&["Save", "Weapons"], weapons);
    b.info(&["Save", "Costume pieces"], costumes);
    b.info(&["Save", "Patches and strap-ons"], patches);
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(icon: &str, slot: u32, grade: u32, count: u16) -> Vec<u8> {
        let mut r = vec![0; RECORD];
        r[..16].copy_from_slice(b"item201778194852");
        r[ICON..ICON + icon.len()].copy_from_slice(icon.as_bytes());
        r[GRADE] = grade as u8;
        r[COUNT..COUNT + 2].copy_from_slice(&count.to_le_bytes());
        r[COUNT + 2] = 100;
        r[SLOT..SLOT + 4].copy_from_slice(&slot.to_le_bytes());
        r
    }

    fn sample() -> Vec<u8> {
        let mut d = b"SAVE\x05\0\0\0\0\0\0\0\0\0\0\0\x01\0\0\0LV 7, 02:03:04, Home\0old".to_vec();
        d.resize(0x98, 0);
        d.extend_from_slice(b"OPF_");
        // The hero: the level twice, experience, points, the mark, and the money further on.
        d.extend([1u32, 0, 1, 7, 0, 7, 900, 50, 2, 3, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
        let mark = d.len();
        d.extend_from_slice(HERO);
        d.resize(mark + 1720, 0);
        d[mark + 1660..mark + 1664].copy_from_slice(&30_959u32.to_le_bytes());
        d[mark + 1708..mark + 1712].copy_from_slice(&11_691u32.to_le_bytes());
        let items = [
            record("ic_temp", u32::MAX, 1, 1),
            record("ic_wpn_hammer", 4, 5, 1),
            record("ic_item_cheesy_poofs", 4, 1, 3),
            record("ic_item_ptn_coffee", 4, 1, 1),
            record("ic_item_ptn_coffee", 4, 1, 10),
            record("ic_item_fang", u32::MAX, 1, 2),
        ];
        d.extend_from_slice(&(items.len() as u32).to_le_bytes());
        d.extend_from_slice(&[0; 8]);
        d.extend(items.concat());
        d.extend_from_slice(b"rest");
        d
    }

    #[test]
    fn counts_edit_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Level").and_then(Value::as_i64), Some(7));
        assert_eq!(doc.view.pointer("/Save/Place").and_then(Value::as_str), Some("Home"));
        assert_eq!(doc.view.pointer("/Consumables").and_then(Value::as_object).map(|o| o.len()), Some(3));
        assert_eq!(doc.view["Hero"], serde_json::json!({"Experience": 900, "Upgrade points": 2, "Perk points": 3, "Money (in cents)": 30_959, "Canadian money (in cents)": 11_691}));
        doc.set("/Consumables/Cheesy poofs", Value::from(10)).unwrap();
        assert!(doc.set("/Consumables/Cheesy poofs", Value::from(11)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(parse(&out).unwrap().view.pointer("/Consumables/Cheesy poofs").and_then(Value::as_i64), Some(10));
    }

    #[test]
    fn broken_files_are_refused() {
        let d = sample();
        for n in 0..d.len() - 4 {
            assert!(parse(&d[..n]).is_err(), "{n}");
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
