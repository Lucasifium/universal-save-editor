//! Yakuza 0 (PC) `SaveData00NN.sav`: "YZFH", no checksum. Field positions from the
//! y0-save-editor layout (etra0, after Capitán Retraso's reversing) and the Nexus Mods offsets
//! list.
//!
//! Things carried and stored are 16-byte entries: id, wear left (weapons) or 1 (materials and
//! parts), shots, count, and eight zero bytes. Positions and names from apocalyptech's
//! y0-cli-save (BSD-3-Clause).

use super::bytes::le16;
use super::fields::{Builder, Checksum, Kind};
use super::yakuza0_items::{GEAR, HOSTESSES, ITEMS, MATERIALS, PARTS, WEAPONS};
use crate::tree::TreeDoc;
use std::collections::HashSet;
use std::sync::Arc;

pub fn looks(d: &[u8]) -> bool {
    d.len() >= 0x11160 && d.starts_with(b"YZFH")
}

/// Where one man's belongings are: the start of each list.
struct Bags {
    who: &'static str,
    weapons: usize,
    gear: usize,
    valuables: usize,
    item_box: usize,
    weapon_box: usize,
    gear_box: usize,
    /// Fishing rods for the water near him: (place among the valuables, id, name).
    rods: &'static [(usize, u16, &'static str)],
}

const BAGS: [Bags; 2] = [
    Bags {
        who: "Kiryu",
        weapons: 0xCE6C,
        gear: 0xD04C,
        valuables: 0x7D3C,
        item_box: 0x836C,
        weapon_box: 0x9C6C,
        gear_box: 0xB56C,
        rods: &[(21, 1142, "Sea Classic"), (22, 1143, "Seamaster"), (23, 1144, "Peerless Pole")],
    },
    Bags {
        who: "Majima",
        weapons: 0xCF5C,
        gear: 0xD13C,
        valuables: 0x805C,
        item_box: 0x8FEC,
        weapon_box: 0xA8EC,
        gear_box: 0xC1EC,
        rods: &[(18, 1139, "Easy Starter"), (19, 1140, "River Classic"), (20, 1141, "Rivermaster"), (23, 1144, "Peerless Pole")],
    },
];
/// Darts, kept the same way as the rods.
const DARTS: [(usize, u16, &str); 4] = [(14, 170, "Standard Darts"), (15, 171, "Custom Darts"), (16, 172, "Sniper Darts"), (17, 173, "Battle-Tested Darts")];
const CARRIED: usize = 15;
const BOX: usize = 200;
/// Kiryu's pocket circuit parts and Majima's materials: one fixed place for each.
const PARTS_AT: usize = 0xD86C;
const MATERIALS_AT: usize = 0xD22C;
/// The most of one material Majima keeps.
pub const MATERIAL_CAP: i64 = 999;
/// The experience of the first hostess, and the step to the next.
const HOSTESS: (usize, usize) = (0x277E8, 0x30);

/// The item box, weapons, gear, rods and darts of one man.
fn belongings(b: &mut Builder, d: &[u8], g: &Bags) {
    let ids = |at: usize, n: usize| (0..n).map(|i| le16(d, at + 16 * i)).collect::<Vec<u16>>();
    let free = |at: usize| ids(at, BOX).into_iter().filter(|id| *id == 0).count();

    let stored = ids(g.item_box, BOX);
    let missing = ITEMS.iter().filter(|i| !stored.contains(&i.0)).count();
    for (id, cap, name) in ITEMS {
        let (path, cap) = (["Items", g.who, name], i64::from(cap));
        if let Some(i) = stored.iter().position(|s| *s == id) {
            b.ranged(&path, g.item_box + 16 * i + 6, Kind::U16, 1, cap);
        } else if free(g.item_box) >= missing {
            b.count(&path, 0, 0, cap, format!("{}|{id}|0|0", g.item_box));
        }
    }
    let kinds: [(&str, usize, usize, Vec<(u16, i16, i16, &str)>); 2] =
        [("Weapons", g.weapons, g.weapon_box, WEAPONS.to_vec()), ("Gear", g.gear, g.gear_box, GEAR.iter().map(|(id, name)| (*id, 0, 0, *name)).collect())];
    for (key, carried, stored, all) in kinds {
        let held: HashSet<u16> = ids(carried, CARRIED).into_iter().chain(ids(stored, BOX)).collect();
        let room = free(stored) >= all.iter().filter(|w| !held.contains(&w.0)).count();
        for (id, wear, shots, name) in all {
            if held.contains(&id) {
                b.info(&[key, g.who, name], true);
            } else if room {
                b.choose(&[key, g.who, name], format!("{stored}|{id}|{wear}|{shots}"));
            }
        }
    }
    for (i, id, name) in g.rods.iter().chain(&DARTS) {
        place(b, d, &["Fishing rods and darts", g.who, name], g.valuables + 16 * i, *id, 0);
    }
}

/// A box to tick for something that has its own place, unless that place holds something else.
fn place(b: &mut Builder, d: &[u8], path: &[&str], at: usize, id: u16, wear: i16) {
    if le16(d, at) == id && le16(d, at + 6) > 0 {
        b.info(path, true);
    } else if [0, id].contains(&le16(d, at)) {
        b.choose(path, format!("={at}|{id}|{wear}|0"));
    }
}

/// Writes each new thing: into its own place, or the first empty place of its box.
fn add(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in chosen {
        let n: u16 = match value.as_str() {
            "true" => 1,
            "false" => 0,
            v => v.parse().map_err(|_| problem!(Number))?,
        };
        if n == 0 {
            continue;
        }
        let (own, tag) = tag.strip_prefix('=').map_or((false, &**tag), |t| (true, t));
        let v: Vec<i64> = tag.split('|').filter_map(|x| x.parse().ok()).collect();
        let [at, id, wear, shots] = v[..] else { return Err(problem!(NotInGame).into()) };
        let at = if own { at as usize } else { (0..BOX).map(|i| at as usize + 16 * i).find(|at| le16(d, *at) == 0).ok_or(problem!(NoRoom, "The item box is full"))? };
        let entry = [(id as u16).to_le_bytes(), (wear as i16).to_le_bytes(), (shots as i16).to_le_bytes(), n.to_le_bytes()].concat();
        d[at..at + 8].copy_from_slice(&entry);
        d[at + 8..at + 16].fill(0);
    }
    Ok(())
}

/// Yakuza 0's money goes up to ¥10 trillion.
const MAX_YEN: i64 = 9_999_999_999_999;

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Yakuza 0 save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Kiryu", "Money"], 0xF2C0, Kind::U64, 0, MAX_YEN);
    b.ranged(&["Kiryu", "CP"], 0xF3E0, Kind::U32, 0, 9_999);
    b.ranged(&["Kiryu", "Real estate takings (Kamurocho)"], 0x11120, Kind::U64, 0, MAX_YEN);
    b.ranged(&["Majima", "Money"], 0xF2C8, Kind::U64, 0, MAX_YEN);
    b.ranged(&["Majima", "CP"], 0xF3E8, Kind::U32, 0, 9_999);
    b.ranged(&["Majima", "Cabaret takings (Sotenbori)"], 0x11150, Kind::U64, 0, MAX_YEN);
    b.named(&["Game", "Difficulty"], 0x445, Kind::U8, &["Easy", "Normal", "Hard", "Legend"]);
    // A Windows SYSTEMTIME: year, month, day of the week, day, hour, minute, second.
    let t = |i: usize| le16(d, 0x28 + 2 * i);
    b.info(&["Game", "Saved"], format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t(0), t(1), t(3), t(4), t(5), t(6)));
    b.info(&["Game", "Playing as"], if d[0x4CC] == 2 { "Majima" } else { "Kiryu" });
    if d.len() >= HOSTESS.0 + HOSTESS.1 * HOSTESSES.len() {
        for bags in &BAGS {
            belongings(&mut b, d, bags);
        }
        for (i, (id, name)) in PARTS.iter().enumerate() {
            place(&mut b, d, &["Pocket circuit", name], PARTS_AT + 16 * i, *id, 1);
        }
        for (i, (id, name)) in MATERIALS.iter().enumerate() {
            let at = MATERIALS_AT + 16 * i;
            if le16(d, at) != *id {
                continue;
            }
            if le16(d, at + 6) > 0 {
                b.ranged(&["Crafting materials", name], at + 6, Kind::U16, 1, MATERIAL_CAP);
            } else {
                b.count(&["Crafting materials", name], 0, 0, MATERIAL_CAP, format!("={at}|{id}|1|0"));
            }
        }
        for (i, name) in HOSTESSES.iter().enumerate() {
            let at = HOSTESS.0 + HOSTESS.1 * i;
            let xp = i64::from(u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]));
            // Only the ones hired. The first six go to level 40, the rest to 30.
            if xp > 0 {
                b.ranged(&["Hostesses", name], at, Kind::U32, 1, xp.max(if i < 6 { 1_800_000 } else { 800_000 }));
            }
        }
    }
    Ok(b.finish_with("Yakuza 0 save", Checksum::None, Some(add)).with_note(
        crate::i18n::tx("Kiryu's and Majima's money, CP, items, weapons and gear, pocket circuit parts, crafting materials, hostesses, business takings and the difficulty."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; 167_720];
        d[..4].copy_from_slice(b"YZFH");
        let mut put = |at: usize, v: [u16; 4]| (0..4).for_each(|i| d[at + 2 * i..at + 2 * i + 2].copy_from_slice(&v[i].to_le_bytes()));
        put(BAGS[0].item_box, [ITEMS[0].0, 0, 0, 5]);
        put(BAGS[0].weapons, [222, 120, 65534, 1]);
        put(BAGS[0].valuables + 16 * 21, [1142, 0, 0, 1]);
        for (i, (id, _)) in MATERIALS.iter().enumerate() {
            put(MATERIALS_AT + 16 * i, [*id, 0, 0, 0]);
        }
        d[HOSTESS.0..HOSTESS.0 + 4].copy_from_slice(&5500u32.to_le_bytes());
        d
    }

    #[test]
    fn adds_things() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"]["Kiryu"]["Toughness Light"], 5);
        assert_eq!(doc.view["Weapons"]["Kiryu"]["Lumber"], true);
        assert_eq!(doc.view["Fishing rods and darts"]["Kiryu"]["Sea Classic"], true);
        assert_eq!(doc.view["Hostesses"], json!({ "Yuki": 5500 }));
        assert!(doc.set("/Items/Kiryu/Toughness Light", json!(0)).is_err());
        assert!(doc.set("/Crafting materials/Iron", json!(1000)).is_err());
        for (p, v) in [
            ("/Items/Kiryu/Toughness Z", json!(7)),
            ("/Weapons/Majima/Golden Rifle", json!(true)),
            ("/Gear/Kiryu/Binding", json!(true)),
            ("/Fishing rods and darts/Majima/Custom Darts", json!(true)),
            ("/Pocket circuit/Blue Bolt", json!(true)),
            ("/Crafting materials/Iron", json!(999)),
            ("/Hostesses/Yuki", json!(1_800_000)),
        ] {
            doc.set(p, v).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
        let entry = |at: usize| -> [i16; 4] { std::array::from_fn(|i| le16(&out, at + 2 * i) as i16) };
        assert_eq!(entry(BAGS[0].item_box + 16), [3, 0, 0, 7]);
        assert_eq!(entry(BAGS[1].weapon_box), [295, -1, 12, 1]);
        assert_eq!(entry(BAGS[0].gear_box), [362, 0, 0, 1]);
        assert_eq!(entry(BAGS[1].valuables + 16 * 15), [171, 0, 0, 1]);
        assert_eq!(entry(PARTS_AT + 16), [1126, 1, 0, 1]);
        assert_eq!(entry(MATERIALS_AT), [454, 1, 0, 999]);
    }

    #[test]
    fn saved_time_skips_the_day_of_the_week() {
        let mut d = sample();
        for (i, v) in [2021u16, 6, 3, 16, 0, 38, 13].iter().enumerate() {
            d[0x28 + 2 * i..0x2A + 2 * i].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(parse(&d).unwrap().view["Game"]["Saved"], json!("2021-06-16 00:38:13"));
    }

    /// Research aid: SAVE_EDITOR_Y0 = a folder of saves; fills each one. Copies go to USE_Y0_OUT.
    #[test]
    #[ignore]
    fn real_files() {
        for f in std::fs::read_dir(std::env::var("SAVE_EDITOR_Y0").unwrap()).unwrap() {
            let f = f.unwrap();
            let d = std::fs::read(f.path()).unwrap();
            let Ok(mut doc) = parse(&d) else { continue };
            assert_eq!(doc.to_bytes().unwrap(), d);
            let paths: Vec<String> = doc.editable.iter().map(|(p, _)| p.to_string()).collect();
            let mut n = 0;
            for p in paths {
                let now = doc.view.pointer(&p).unwrap().clone();
                let new = if now == Value::Bool(false) { json!(true) } else if now.is_number() { doc.range(&p).map_or(now.clone(), |r| r.1) } else { continue };
                n += usize::from(new != now);
                doc.set(&p, new).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert_eq!(*parse(&out).unwrap().view, *doc.view);
            println!("{:?}: {n} changes", f.file_name());
            if let Ok(to) = std::env::var("USE_Y0_OUT") {
                std::fs::write(std::path::Path::new(&to).join(f.file_name()), out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
