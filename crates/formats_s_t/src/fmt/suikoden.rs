//! Suikoden I & II HD Remaster slots (`Data0` … `Data16`), after their encryption is taken off:
//! JSON, a layout for each game. The fields were worked out by faospark's suisaveeditor (MIT)
//! and asilverthorn's notes.
//!
//! Suikoden I: `player_base` holds a record per recruited fighter; `shiro_data.azukari_kantei`
//! holds `[appraised, unappraised]` for every item number in the warehouse.
//!
//! Suikoden II: `chara_data.c_varia_dat` holds the fighters by number and `c_kotei_dat` beside it
//! what never changes: the level each rune slot opens at (`mon_kosu_type`, 100 for never), what the
//! fighter can wear (`soubi_kanou`: 1 heavy and 2 light headgear, then the armor class in three
//! bits, 32 shields) and what can't be taken off (`soubi_henkou`: 1 head, 2 body, 4 shield, and the
//! number of fixed accessories in the top two bits). An item's `use_cnt` has the amount in the low
//! four bits, the kind in the next three and 0x80 while it isn't appraised.

use super::jsondoc::{Builder, Field};
use super::suikoden_items::*;
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

pub const KIND_1: &str = "Suikoden I HD Remaster save";
pub const KIND_2: &str = "Suikoden II HD Remaster save";

const REST: &str = "Other values";
const EMPTY: &str = "Empty";
const NONE: &str = "None";
/// The bags of Suikoden II: the group on the screen, where it is in the file, and its places.
const BAGS: [(&str, &str, usize); 2] = [("Bag", "/party_data/party_item", 30), ("Warehouse", "/game_data/base_item", 60)];
const CARRIED: &str = "Carried items";
/// What one place of an item can hold.
const STACK: i64 = 9;

type List = (Arc<Vec<String>>, Arc<Vec<i64>>);

fn list<'a>(rows: impl Iterator<Item = (i64, &'a str)>) -> List {
    let (v, n): (Vec<i64>, Vec<String>) = rows.map(|(v, n)| (v, n.to_string())).unzip();
    (Arc::new(n), Arc::new(v))
}

/// A slot is about 90 KB; anything far bigger is not one.
const LARGEST: usize = 8 << 20;

pub fn looks(text: &str) -> bool {
    text.len() <= LARGEST && text.trim_start_matches('\u{feff}').starts_with("{\"version\":") && ((text.contains("\"mochi_kin\"") && text.contains("\"player_base\"")) || (text.contains("\"party_cha_no\"") && text.contains("\"c_varia_dat\"")))
}

pub fn parse(text: &str) -> Option<TreeDoc> {
    let b = Builder::new(text)?;
    if b.num("/party_data/mochi_kin").is_some() {
        first(b)
    } else {
        second(b)
    }
}

// ------------------------------------------------------------------ Suikoden I

const STATS_1: [&str; 6] = ["Power", "Skill", "Defense", "Speed", "Magic", "Luck"];

fn first(mut b: Builder) -> Option<TreeDoc> {
    let fighters = b.file.pointer("/player_base")?.as_array()?.len();
    let store = b.file.pointer("/shiro_data/azukari_kantei")?.as_array()?.clone();
    if fighters == 0 || store.len() != 256 {
        return None;
    }
    b.int(&["Party", "Potch"], "/party_data/mochi_kin", 0, 999_999);
    b.text(&["Party", "Hero"], "/playerName", 8);
    b.text(&["Party", "Headquarters"], "/playerCName", 8);
    if let Some(s) = b.num("/playTime") {
        b.info(&["Party", "Play time"], format!("{}:{:02}", s / 3600, s / 60 % 60));
    }
    for i in 0..fighters {
        let at = format!("/player_base/{i}");
        let Some(name) = b.num(&format!("{at}/chara_no")).and_then(|n| CHARACTERS_1.get(usize::try_from(n).ok()?)) else { continue };
        let row = |k| ["Characters", name, k];
        b.int(&row("Level"), &format!("{at}/level"), 1, 99);
        b.int(&row("EXP"), &format!("{at}/exp"), 0, 999);
        b.int(&row("HP"), &format!("{at}/hp"), 0, 9999);
        b.int(&row("Max HP"), &format!("{at}/max_hp"), 1, 9999);
        for (s, stat) in STATS_1.iter().enumerate() {
            b.int(&row(stat), &format!("{at}/noryoku/{s}"), 0, 255);
        }
        b.int(&row("Weapon level"), &format!("{at}/buki_data/level"), 1, 16);
        // A rune with a level of its own is part of the fighter and can't be taken off.
        let rune = format!("{at}/monsyo_data/monsyo_id");
        let now = b.num(&rune)?;
        let fixed = b.num(&format!("{at}/monsyo_data/monsyo_level")) != Some(0) || !RUNES_1.iter().any(|r| r.0 == now && r.2);
        if fixed {
            let name = RUNES_1.iter().find(|r| r.0 == now).map_or_else(|| now.to_string(), |r| r.1.to_string());
            b.info(&row("Rune"), name);
        } else {
            b.pick(&row("Rune"), &rune, &list(RUNES_1.iter().filter(|r| r.2).map(|r| (r.0, r.1))));
        }
    }
    for (id, name) in ITEMS_1 {
        b.int(&["Warehouse", name], &format!("/shiro_data/azukari_kantei/{id}/0"), 0, 99);
    }
    b.rest(REST, |_| false);
    Some(b.finish(KIND_1, None, Some(Arc::new(Links))).with_advanced(vec![REST.into()]))
}

// ------------------------------------------------------------------ Suikoden II

const STATS_2: [&str; 7] = ["Strength", "Magic", "Protection", "Magic Defense", "Dexterity", "Speed", "Luck"];
const RUNE_SLOTS: [&str; 3] = ["Head rune", "Right hand rune", "Left hand rune"];

type Item = &'static (u8, u16, &'static str, u8, bool);

fn item(kind: i64, id: i64) -> Option<Item> {
    ITEMS_2.iter().find(|i| i64::from(i.0) == kind && i64::from(i.1) == id)
}

fn item_named(name: &str) -> Option<Item> {
    ITEMS_2.iter().find(|i| i.2 == name)
}

/// The names a place can be set to: everything for a bag, only gear, medicine and food for what a
/// fighter carries.
fn names(carried: bool) -> List {
    static ALL: OnceLock<[List; 2]> = OnceLock::new();
    let make = |carried: bool| {
        let fits = |i: &&(u8, u16, &str, u8, bool)| i.4 && (!carried || i.0 == 6 || (i.0 == 0 && i.3 == 9) || (i.0 == 1 && (45..85).contains(&i.1)));
        list(std::iter::once((0, EMPTY)).chain(ITEMS_2.iter().filter(fits).map(|i| (0, i.2))))
    };
    ALL.get_or_init(|| [make(false), make(true)])[usize::from(carried)].clone()
}

/// One place of a bag: an item and how many. Story items and ones not appraised yet are shown only.
fn place(b: &mut Builder, path: [&str; 2], keys: [&str; 2], at: &str, carried: bool, fixed: bool) {
    let (Some(id), Some(use_cnt)) = (b.num(&format!("{at}/item_no")), b.num(&format!("{at}/use_cnt"))) else { return };
    let names = names(carried);
    let it = item(use_cnt >> 4 & 7, id);
    let name = match it {
        _ if id == 0 => EMPTY.to_string(),
        Some(i) if use_cnt & 0x80 != 0 => format!("{} (?)", i.2),
        Some(i) => i.2.to_string(),
        None => format!("#{id}"),
    };
    let count = if id == 0 { 0 } else { (use_cnt & 15).max(1) };
    let [item_key, count_key] = keys;
    if fixed || !(0..256).contains(&use_cnt) || !names.0.contains(&name) {
        b.info(&[path[0], path[1], item_key], name);
        b.info(&[path[0], path[1], count_key], count);
        return;
    }
    b.made(&[path[0], path[1], item_key], name, Field::Pick(names.0, names.1), at);
    b.made(&[path[0], path[1], count_key], count, Field::Int(0, STACK.max(count)), at);
}

/// The most one place holds of `name`.
fn most(name: &str) -> i64 {
    match item_named(name) {
        None => 0,
        Some(i) => i64::from(i.3).max(1),
    }
}

fn second(mut b: Builder) -> Option<TreeDoc> {
    let fighters = b.file.pointer("/chara_data/c_varia_dat")?.as_array()?.len();
    if fighters != 85 || b.file.pointer("/chara_data/c_kotei_dat")?.as_array()?.len() != 85 {
        return None;
    }
    b.int(&["Party", "Potch"], "/party_data/gold", 0, 999_999);
    b.made(&["Party", "Hero"], b.file.pointer("/game_data/bozu_name")?.as_str()?.to_string(), Field::Text(8), "name");
    b.text(&["Party", "Headquarters"], "/game_data/base_name", 8);
    b.text(&["Party", "Army"], "/game_data/team_name", 8);
    if let (Some(h), Some(m)) = (b.num("/game_data/play_time/0"), b.num("/game_data/play_time/1")) {
        b.info(&["Party", "Play time"], format!("{h}:{m:02}"));
    }
    for &(id, name) in CHARACTERS_2 {
        let (at, own) = (format!("/chara_data/c_varia_dat/{id}"), format!("/chara_data/c_kotei_dat/{id}"));
        let Some(level) = b.num(&format!("{at}/level")).filter(|l| *l > 0) else { continue };
        let (Some(wears), Some(locked)) = (b.num(&format!("{own}/soubi_kanou")), b.num(&format!("{own}/soubi_henkou"))) else { continue };
        let row = |k| ["Characters", name, k];
        b.int(&row("Level"), &format!("{at}/level"), 1, 99);
        b.int(&row("EXP"), &format!("{at}/exp"), 0, 999);
        b.int(&row("HP"), &format!("{at}/now_hp"), 0, 9999);
        b.int(&row("Max HP"), &format!("{at}/max_hp"), 1, 9999);
        for (s, stat) in STATS_2.iter().enumerate() {
            b.int(&row(stat), &format!("{at}/para/{s}"), 0, 255);
        }
        if wears != 0 {
            b.int(&row("Weapon level"), &format!("{at}/buki_lv"), 1, 16);
        }

        // Gear the fighter can wear, unless it is fixed to them.
        let armor = match wears >> 2 & 7 {
            0 => 0u8,
            n => 1 << (n - 1),
        };
        let gear: [List; 3] = [
            list(std::iter::once((0, NONE)).chain(HELMETS_2.iter().filter(|h| i64::from(h.2) & wears & 3 != 0).map(|h| (h.0, h.1)))),
            list(std::iter::once((0, NONE)).chain(ARMORS_2.iter().filter(|a| a.2 & armor != 0).map(|a| (a.0, a.1)))),
            list(std::iter::once((0, NONE)).chain(SHIELDS_2.iter().filter(|_| wears & 32 != 0).map(|s| (s.0, s.1)))),
        ];
        for (s, (key, gear)) in ["Helmet", "Armor", "Shield"].iter().zip(&gear).enumerate() {
            let p = format!("{at}/bogu_eqp/{s}");
            let Some(now) = b.num(&p) else { continue };
            if gear.0.len() < 2 && now == 0 {
                continue;
            }
            if locked >> s & 1 != 0 || !gear.1.contains(&now) {
                b.info(&["Equipment", name, key], item(1, now).map_or_else(|| now.to_string(), |i| i.2.to_string()));
            } else {
                b.pick(&["Equipment", name, key], &p, gear);
            }
        }

        // A weapon's own rune stays; one a blacksmith put on can be changed for another.
        let p = format!("{at}/buki_mon");
        match b.num(&p) {
            Some(n @ 1..=10) if wears != 0 => {
                debug_assert!(RUNES_2.iter().any(|r| r.0 == n));
                b.pick(&["Equipment", name, "Weapon rune"], &p, &list(RUNES_2.iter().filter(|r| r.0 <= 10).map(|r| (r.0, r.1))));
            }
            Some(n) if n > 10 => b.info(&["Equipment", name, "Weapon rune"], WEAPON_RUNES_2.iter().find(|r| r.0 == n).map_or_else(|| n.to_string(), |r| r.1.to_string())),
            _ => {}
        }
        for (s, key) in RUNE_SLOTS.iter().enumerate() {
            let p = format!("{at}/mon_eqp/{s}");
            let (Some(now), Some(opens)) = (b.num(&p), b.num(&format!("{own}/mon_kosu_type/{s}"))) else { continue };
            let fits = |r: &&(i64, &str, u8, &[u8])| r.2 >> s & 1 != 0 && (r.3.is_empty() || r.3.contains(&(id as u8)));
            let runes = list(std::iter::once((0, NONE)).chain(RUNES_2.iter().filter(fits).map(|r| (r.0, r.1))));
            if runes.1.contains(&now) && level >= opens {
                b.pick(&["Equipment", name, key], &p, &runes);
            } else if now == 0 && opens <= 99 {
                b.info(&["Equipment", name, key], NONE);
            } else if now != 0 {
                b.info(&["Equipment", name, key], RUNES_2.iter().find(|r| r.0 == now).map_or_else(|| now.to_string(), |r| r.1.to_string()));
            }
        }
        if wears != 0 {
            for (s, keys) in [["Item 1", "Count 1"], ["Item 2", "Count 2"], ["Item 3", "Count 3"]].into_iter().enumerate() {
                place(&mut b, [CARRIED, name], keys, &format!("{at}/item_eqp/{s}"), true, (s as i64) < locked >> 6);
            }
        }
    }
    for (group, at, n) in BAGS {
        for i in 0..n {
            place(&mut b, [group, &format!("{:02}", i + 1)], ["Item", "Count"], &format!("{at}/{i}"), false, false);
        }
    }
    // What the game fixes for each fighter decides which places are shown, so it stays as it is.
    b.rest(REST, |p| p.starts_with("/chara_data/c_kotei_dat/") || p.contains("/item_no") || p.contains("/use_cnt") || p.starts_with("/game_data/bozu_name"));
    Some(b.finish(KIND_2, Some(write_places), Some(Arc::new(Links))).with_advanced(vec![REST.into()]))
}

/// Puts the changed bag places back, each from its item and count on the screen.
fn write_places(file: &mut Value, view: &Value, changed: &HashSet<&str>) -> Result<(), String> {
    let mut set = |p: String, v: Value| file.pointer_mut(&p).map(|x| *x = v).ok_or(problem!(Lost, "This value isn't in the save any more").to_string());
    for &at in changed {
        if at == "name" {
            // The hero's name is kept twice.
            let name = view.pointer("/Party/Hero").cloned().unwrap_or_default();
            set("/game_data/bozu_name".into(), name.clone())?;
            set("/game_data/bozu_name2".into(), name)?;
            continue;
        }
        let place: Vec<&str> = at.split('/').collect();
        let n: usize = place.last().and_then(|n| n.parse().ok()).ok_or(problem!(Lost, "bad place"))?;
        let (item_at, count_at) = match BAGS.iter().find(|b| at.starts_with(b.1)) {
            Some((group, _, _)) => (format!("/{group}/{:02}/Item", n + 1), format!("/{group}/{:02}/Count", n + 1)),
            None => {
                let id: usize = place.get(3).and_then(|n| n.parse().ok()).ok_or(problem!(Lost, "bad place"))?;
                let who = CHARACTERS_2.iter().find(|c| c.0 == id).ok_or(problem!(Lost, "bad place"))?.1;
                (format!("/{CARRIED}/{who}/Item {}", n + 1), format!("/{CARRIED}/{who}/Count {}", n + 1))
            }
        };
        let name = view.pointer(&item_at).and_then(Value::as_str).ok_or(problem!(Lost, "bad place"))?;
        let (id, use_cnt) = match item_named(name) {
            None => (0, 0),
            Some(i) => {
                let count = view.pointer(&count_at).and_then(Value::as_i64).unwrap_or(1).clamp(1, most(name));
                (i64::from(i.1), i64::from(i.0) << 4 | if i.3 == 0 { 0 } else { count })
            }
        };
        set(format!("{at}/item_no"), id.into())?;
        set(format!("{at}/use_cnt"), use_cnt.into())?;
    }
    Ok(())
}

/// A new item comes with a full stack, and HP stays within its maximum.
#[derive(Debug)]
struct Links;

/// The item beside a count, and the other way round.
fn beside(ptr: &str, from: &str, to: &str) -> Option<String> {
    let (row, key) = ptr.rsplit_once('/')?;
    let n = key.strip_prefix(from)?;
    ["/Bag/", "/Warehouse/", "/Carried items/"].iter().any(|g| ptr.starts_with(g)).then(|| format!("{row}/{to}{n}"))
}

impl Rules for Links {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        if let Some(count) = beside(ptr, "Item", "Count").filter(|p| view.pointer(p).is_some()) {
            let name = view.pointer(ptr).and_then(Value::as_str).unwrap_or(EMPTY);
            return vec![(count, most(name).into())];
        }
        if let Some(row) = ptr.strip_suffix("/Max HP") {
            let hp = format!("{row}/HP");
            let of = |p: &str| view.pointer(p).and_then(Value::as_i64);
            if let (Some(max), Some(now)) = (of(ptr), of(&hp)) {
                if now > max {
                    return vec![(hp, max.into())];
                }
            }
        }
        vec![]
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some(n) = v.as_i64() else { return Ok(()) };
        if let Some(name) = beside(ptr, "Count", "Item").and_then(|p| view.pointer(&p)?.as_str()) {
            let (lo, hi) = (most(name).min(1), most(name));
            if !(lo..=hi).contains(&n) {
                return Err(format!("this must be a number from {lo} to {hi}"));
            }
        }
        if let Some(row) = ptr.strip_suffix("/HP") {
            if let Some(max) = view.pointer(&format!("{row}/Max HP")).and_then(Value::as_i64) {
                if n > max && view.pointer(ptr).and_then(Value::as_i64) != Some(n) {
                    return Err(format!("this must be a number from 0 to {max}"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn two() -> String {
        let empty = json!({"item_no": 0, "use_cnt": 0});
        let mut varia = vec![json!({"level": 0}); 85];
        let mut own = vec![json!({}); 85];
        // Riou, with the right-hand rune that is his alone, and Pesmerga, whose gear is fixed.
        varia[1] = json!({"level": 30, "exp": 5, "now_hp": 90, "max_hp": 100, "mp": [0, 0, 0, 0], "para": [1, 2, 3, 4, 5, 6, 7], "buki_lv": 3, "buki_mon": 100, "mon_eqp": [0, 13, 2], "bogu_eqp": [10, 34, 0],
            "item_eqp": [{"item_no": 54, "use_cnt": 16}, {"item_no": 1, "use_cnt": 3}, empty]});
        own[1] = json!({"soubi_henkou": 0, "soubi_kanou": 10, "mon_kosu_type": [40, 1, 25]});
        varia[13] = json!({"level": 58, "exp": 5, "now_hp": 90, "max_hp": 100, "mp": [0, 0, 0, 0], "para": [1, 2, 3, 4, 5, 6, 7], "buki_lv": 3, "buki_mon": 2, "mon_eqp": [0, 0, 0], "bogu_eqp": [12, 35, 43],
            "item_eqp": [{"item_no": 79, "use_cnt": 16}, {"item_no": 49, "use_cnt": 16}, empty]});
        own[13] = json!({"soubi_henkou": 175, "soubi_kanou": 37, "mon_kosu_type": [100, 1, 100]});
        let mut bag = vec![empty.clone(); 30];
        bag[0] = json!({"item_no": 2, "use_cnt": 7});
        bag[1] = json!({"item_no": 35, "use_cnt": 0});
        bag[2] = json!({"item_no": 10, "use_cnt": 192});
        let v = json!({"game_data": {"bozu_name": "Riou", "bozu_name2": "Riou", "base_name": "Dunan", "team_name": "Dunan", "play_time": [34, 4, 5], "base_item": vec![empty; 60]},
            "chara_data": {"c_kotei_dat": own, "c_varia_dat": varia}, "party_data": {"party_cha_no": [1], "party_item": bag, "gold": 50}});
        format!("{{\"version\":100,{}", &v.to_string()[1..])
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("two()", two().as_bytes(), 60);
    }

    /// Items are written back by name, so no two may share one.
    #[test]
    fn item_names_are_unique() {
        let mut names: Vec<&str> = ITEMS_2.iter().map(|i| i.2).collect();
        names.sort_unstable();
        let twice: Vec<_> = names.windows(2).filter(|w| w[0] == w[1]).collect();
        assert!(twice.is_empty(), "{twice:?}");
    }

    #[test]
    fn suikoden_2_places_gear_and_runes() {
        let text = two();
        assert!(looks(&text));
        let mut t = parse(&text).unwrap();
        assert_eq!(t.kind_name, KIND_2);
        assert_eq!(t.to_bytes().unwrap(), text.as_bytes());
        // Riou: medium armor and light headgear, no shield, the head rune slot opens at 40.
        assert_eq!(t.view.pointer("/Equipment/Riou/Helmet"), Some(&json!("Wind Hat")));
        assert!(t.view.pointer("/Equipment/Riou/Shield").is_none() && !t.editable.contains_key("/Equipment/Riou/Head rune"));
        assert!(!t.editable.contains_key("/Equipment/Riou/Right hand rune"));
        assert!(t.set("/Equipment/Riou/Helmet", "Horned Helmet".into()).is_err());
        t.set("/Equipment/Riou/Left hand rune", "Fire Rune".into()).unwrap();
        // Pesmerga's helmet and accessories are his, the third place is free.
        for p in ["/Equipment/Pesmerga/Helmet", "/Equipment/Pesmerga/Shield", "/Carried items/Pesmerga/Item 1", "/Carried items/Pesmerga/Item 2"] {
            assert!(t.view.pointer(p).is_some() && !t.editable.contains_key(p), "{p}");
        }
        assert!(t.editable.contains_key("/Carried items/Pesmerga/Item 3"));
        // Story items and unappraised ones are shown only.
        assert!(!t.editable.contains_key("/Bag/02/Item") && !t.editable.contains_key("/Bag/03/Item"));
        // A new item comes with a full stack; gear counts as one.
        t.set("/Bag/04/Item", "Mega Medicine".into()).unwrap();
        assert_eq!(t.view.pointer("/Bag/04/Count"), Some(&json!(9)));
        t.set("/Bag/05/Item", "Speed Ring".into()).unwrap();
        assert!(t.set("/Bag/05/Count", 2.into()).is_err());
        t.set("/Bag/01/Count", 9.into()).unwrap();
        t.set("/Bag/06/Item", "Fire Orb".into()).unwrap();
        t.set("/Party/Hero", "Player".into()).unwrap();
        assert!(t.set("/Characters/Riou/HP", 101.into()).is_err());
        t.set("/Characters/Riou/Max HP", 80.into()).unwrap();
        let out = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        let at = |i: usize| (v["party_data"]["party_item"][i]["item_no"].clone(), v["party_data"]["party_item"][i]["use_cnt"].clone());
        assert_eq!([at(0), at(3), at(4), at(5)], [(json!(2), json!(9)), (json!(2), json!(9)), (json!(81), json!(16)), (json!(1), json!(32))]);
        assert_eq!((v["game_data"]["bozu_name"].clone(), v["game_data"]["bozu_name2"].clone()), (json!("Player"), json!("Player")));
        assert_eq!(v["chara_data"]["c_varia_dat"][1]["now_hp"], json!(80));
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Bag"), t.view.pointer("/Bag"));
    }

    #[test]
    fn suikoden_1_warehouse_and_runes() {
        let who = |id: i64, rune: i64, own: i64| json!({"chara_no": id, "max_hp": 100, "hp": 90, "level": 9, "exp": 3, "noryoku": [1, 2, 3, 4, 5, 6], "buki_data": {"level": 2}, "monsyo_data": {"monsyo_id": rune, "monsyo_level": own}});
        let v = json!({"party_data": {"mochi_kin": 5}, "shiro_data": {"azukari_kantei": vec![[0, 0]; 256]}, "player_base": [who(8, 1, 0), who(6, 8, 1), who(1, 28, 0)], "playerName": "Tir", "playerCName": "Toran", "playTime": 3700});
        let text = format!("{{\"version\":8,{}", &v.to_string()[1..]);
        assert!(looks(&text));
        let mut t = parse(&text).unwrap();
        assert_eq!((t.kind_name.as_str(), t.to_bytes().unwrap()), (KIND_1, text.as_bytes().to_vec()));
        assert!(!t.editable.contains_key("/Characters/Tir McDohl/Rune") && !t.editable.contains_key("/Characters/Pahn/Rune"));
        t.set("/Characters/Cleo/Rune", "Rage Rune".into()).unwrap();
        t.set("/Warehouse/Medicine", 20.into()).unwrap();
        assert!(t.set("/Warehouse/Medicine", 100.into()).is_err());
        assert!(t.view.pointer("/Warehouse/Fire Spear").is_none(), "a story item");
        let v: Value = serde_json::from_slice(&t.to_bytes().unwrap()).unwrap();
        assert_eq!((v["shiro_data"]["azukari_kantei"][25].clone(), v["player_base"][2]["monsyo_data"]["monsyo_id"].clone()), (json!([20, 0]), json!(27)));
    }

    /// `SAVE_EDITOR_SUIKODEN` (a folder of public slots) and `_OUT` (where the edited copies go).
    #[test]
    #[ignore]
    fn real_files() {
        let (dir, out) = (std::env::var("SAVE_EDITOR_SUIKODEN").unwrap(), std::env::var("SAVE_EDITOR_SUIKODEN_OUT").unwrap());
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("gsd")) {
            let d = std::fs::read(f.path()).unwrap();
            let mut dec = crate::formats::decode(&d);
            assert_eq!(crate::formats::encode(&dec.layers, &dec.content).unwrap(), d);
            let crate::formats::Content::Tree(t) = &mut dec.content else { panic!("{:?}: {:?}", f.path(), dec.layers) };
            t.set("/Party/Potch", 123_456.into()).unwrap();
            if t.kind_name == KIND_1 {
                t.set("/Warehouse/Mega Medicine", 50.into()).unwrap();
                t.set("/Characters/Cleo/Level", 80.into()).unwrap();
                t.set("/Characters/Cleo/Rune", "Cyclone Rune".into()).unwrap();
            } else {
                let free = (1..=60).find(|n| t.view.pointer(&format!("/Warehouse/{n:02}/Item")) == Some(&json!(EMPTY)));
                println!("free warehouse place {free:?}");
                let n = free.unwrap_or(1);
                t.set(&format!("/Warehouse/{n:02}/Item"), "Mega Medicine".into()).unwrap();
                t.set("/Equipment/Flik/Helmet", "Silver Hat".into()).unwrap();
                t.set("/Equipment/Flik/Right hand rune", "Killer Rune".into()).unwrap();
                t.set("/Carried items/Viktor/Item 1", "Power Ring".into()).unwrap();
                t.set("/Characters/Viktor/Level", 70.into()).unwrap();
            }
            let bytes = crate::formats::encode(&dec.layers, &dec.content).unwrap();
            std::fs::write(std::path::Path::new(&out).join(f.file_name()), &bytes).unwrap();
            assert!(matches!(crate::formats::decode(&bytes).content, crate::formats::Content::Tree(_)));
        }
    }
}
