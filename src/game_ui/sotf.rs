//! Sons of the Forest: the companions in `SaveData.json`, and adding items to the inventory in
//! `PlayerInventorySaveData.json`.
//!
//! The game leaves out every number that is 0, so a companion's stats are written as one object.

use super::{panel, quick_action, GameCtx};
use crate::i18n::{tr, trf};
use eframe::egui::Ui;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const ACTORS: &str = "/Data/VailWorldSim/Actors";
const MEMORY: &str = "/Data/VailWorldSim/InfluenceMemory";
const KILLS: &str = "/Data/VailWorldSim/KillStatsList";
pub(super) const ITEMS: &str = "/Data/PlayerInventory/ItemInstanceManagerData/ItemBlocks";

const COMPANIONS: &[(i64, &str)] = &[(9, "Kelvin"), (10, "Virginia")];
const ALIVE: i64 = 2;
const DEAD: i64 = 6;
/// The stats of a companion, each 0 to 100 but for Virginia's health.
const STATS: &[(&str, &str)] = &[("Health", "Health"), ("Energy", "Energy"), ("Hydration", "Hydration"), ("Affection", "Affection"), ("Fear", "Fear"), ("Anger", "Anger")];

/// Virginia's health goes further than the other stats.
fn full_health(kind: i64) -> f64 {
    if kind == 10 {
        120.0
    } else {
        100.0
    }
}

/// Items that can be added: things kept as a plain count.
/// Key cards, blueprints, notes, story items and weapons are left out.
#[rustfmt::skip]
const ADDABLE: &[i64] = &[
    346, 362, 363, 364, 368, 369, 373, 374, 375, 376, 378, 382, 383, 387, 388, 390, 392, 393, 397, 398, 399, 401, 403, 405, 414, 415, 416, 418, 419,
    421, 434, 437, 438, 440, 445, 446, 447, 448, 449, 450, 451, 452, 453, 454, 455, 456, 461, 462, 464, 465, 469, 476, 479, 484, 494, 496, 502, 504,
    506, 507, 508, 518, 519, 523, 524, 553, 554, 569, 570, 571, 593, 594, 595, 596, 597, 598, 599, 600, 601, 602, 603, 604, 605, 606, 618,
];

/// Where a companion is in the list of everyone in the world. The first one counts, as in the game.
fn find(root: &Value, kind: i64) -> Option<usize> {
    root.pointer(ACTORS)?.as_array()?.iter().position(|a| a["TypeId"].as_i64() == Some(kind))
}

fn stats_with(have: Option<&Value>, set: &[(&str, f64)], drop: &[&str]) -> Value {
    let mut o = have.and_then(Value::as_object).cloned().unwrap_or_else(Map::new);
    drop.iter().for_each(|k| {
        o.shift_remove(*k);
    });
    for (k, v) in set {
        o.insert((*k).to_string(), json!(v));
    }
    Value::Object(o)
}

/// Puts back a companion's stats; the save may have none yet, so then the whole companion is set.
fn set_stats(cx: &mut GameCtx, at: &str, stats: Value) {
    let p = format!("{at}/Stats");
    if cx.get(&p).is_some() {
        cx.set(&p, stats);
    } else if let Some(mut whole) = cx.get(at).cloned() {
        whole["Stats"] = stats;
        cx.set(at, whole);
    }
}

/// Alive again with full health, as if never killed.
fn bring_back(cx: &mut GameCtx, kind: i64, at: &str) {
    let stats = stats_with(cx.get(&format!("{at}/Stats")), &[("Health", full_health(kind)), ("Energy", 100.0), ("Hydration", 100.0)], &["Fear", "Anger"]);
    set_stats(cx, at, stats);
    cx.set(&format!("{at}/State"), Value::from(ALIVE));
    let killed = cx.get(KILLS).and_then(Value::as_array).and_then(|l| l.iter().position(|k| k["TypeId"].as_i64() == Some(kind)));
    if let Some(i) = killed {
        cx.set(&format!("{KILLS}/{i}"), json!({ "TypeId": kind }));
    }
}

/// Where the companion's opinion of the player is kept.
fn feelings(cx: &GameCtx, at: &str) -> Option<String> {
    let id = cx.int(&format!("{at}/UniqueId"))?;
    let i = cx.get(MEMORY)?.as_array()?.iter().position(|m| m["UniqueId"].as_i64() == Some(id))?;
    let j = cx.get(&format!("{MEMORY}/{i}/Influences"))?.as_array()?.iter().position(|f| f["TypeId"] == "Player")?;
    Some(format!("{MEMORY}/{i}/Influences/{j}"))
}

/// Full affection, and no anger or fear toward the player.
fn befriend(cx: &mut GameCtx, at: &str) {
    let stats = stats_with(cx.get(&format!("{at}/Stats")), &[("Affection", 100.0)], &["Fear", "Anger"]);
    set_stats(cx, at, stats);
    if let Some(p) = feelings(cx, at) {
        let v = stats_with(cx.get(&p), &[("Sentiment", 100.0)], &["Fear", "Anger"]);
        cx.set(&p, v);
    }
}

pub fn companions(ui: &mut Ui, cx: &mut GameCtx) {
    let here: Vec<(i64, &str, String)> = COMPANIONS.iter().filter_map(|(k, n)| Some((*k, *n, format!("{ACTORS}/{}", find(cx.root, *k)?)))).collect();
    if here.is_empty() {
        ui.weak(tr("Kelvin and Virginia aren't in this save yet."));
        return;
    }
    super::columns(ui, 360.0, here.len(), |ui, i| {
        let (kind, name, at) = &here[i];
        panel(ui, name, |ui| {
            let state = cx.int(&format!("{at}/State"));
            if state == Some(DEAD) {
                ui.label(tr("Dead"));
                if quick_action(ui, &trf("Bring back {0}", &[&tr(name)]), tr("Alive again with full health, energy and water."), true, "") {
                    bring_back(cx, *kind, at);
                }
                ui.weak(tr("Also untick the death in GameStateSaveData.json, in the same folder. The game reads both files."));
                return;
            }
            let stats = format!("{at}/Stats");
            let of = |cx: &GameCtx, k: &str| cx.num(&format!("{stats}/{k}")).unwrap_or(0.0);
            let full = full_health(*kind);
            let fit = of(cx, "Health") >= full && ["Energy", "Hydration"].iter().all(|k| of(cx, k) >= 100.0);
            let friend = of(cx, "Affection") >= 100.0 && of(cx, "Fear") <= 0.0 && of(cx, "Anger") <= 0.0;
            ui.horizontal_wrapped(|ui| {
                if quick_action(ui, &trf("Heal {0}", &[&tr(name)]), tr("Health, energy and hydration filled up."), !fit, tr("Already full.")) {
                    let health = of(cx, "Health").max(full);
                    let v = stats_with(cx.get(&stats), &[("Health", health), ("Energy", 100.0), ("Hydration", 100.0)], &[]);
                    set_stats(cx, at, v);
                }
                if quick_action(ui, &trf("Befriend {0}", &[&tr(name)]), tr("Affection to 100, with no fear or anger left."), !friend, tr("Already full.")) {
                    befriend(cx, at);
                }
            });
            let rows: Vec<(&str, String, f32)> = STATS.iter().map(|(k, n)| (tr(n), format!("{stats}/{k}"), 110.0)).filter(|(_, p, _)| cx.get(p).is_some()).collect();
            cx.value_grid(ui, ("sotf_companion", *kind), &rows);
            ui.weak(tr("Each goes from 0 to 100, and Virginia's health to 120. The save leaves out the ones that are 0."));
        });
    });
}

/// Above the list of items: a pick of the ones not carried yet.
pub fn add_item(ui: &mut Ui, cx: &mut GameCtx, names: &[(&str, &str)]) {
    let Some(have) = cx.get(ITEMS).and_then(Value::as_array) else { return };
    let held: HashSet<i64> = have.iter().filter_map(|b| b["ItemId"].as_i64()).collect();
    let missing: Vec<(String, i64)> = ADDABLE
        .iter()
        .filter(|id| !held.contains(id))
        .filter_map(|id| Some((names.iter().find(|(i, _)| i.parse() == Ok(*id))?.1.to_string(), *id)))
        .collect();
    if missing.is_empty() {
        return;
    }
    if let Some(id) = super::mhrise::add_row(ui, "sotf_item_add", missing, tr("Item to add")) {
        let next = with_item(have, id);
        cx.set(ITEMS, Value::Array(next));
    }
}

fn with_item(have: &[Value], id: i64) -> Vec<Value> {
    let mut v = have.to_vec();
    v.push(json!({ "ItemId": id, "TotalCount": 1, "UniqueItems": [] }));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> Value {
        json!({"Data": {"VailWorldSim": {
            "Actors": [
                {"UniqueId": 3, "TypeId": 21, "State": 2},
                {"UniqueId": 8, "TypeId": 9, "State": 6, "Stats": {"Anger": 38.5, "Fear": 100.0, "Energy": 89.5}},
                {"UniqueId": 9, "TypeId": 10, "State": 2, "Stats": {"Health": 35.0, "Affection": 60.0}}
            ],
            "InfluenceMemory": [{"UniqueId": 9, "Influences": [{"TypeId": "Cannibal", "Sentiment": -5.0}, {"TypeId": "Player", "Sentiment": 6.0, "Fear": 3.0}]}],
            "KillStatsList": [{"TypeId": 9, "PlayerKilled": 1, "KilledOnDay": {"5": 1}}]
        }}})
    }

    fn after(root: &Value, f: impl FnOnce(&mut GameCtx)) -> Value {
        let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
        f(&mut cx);
        let mut out = root.clone();
        for (p, v) in cx.edits {
            *out.pointer_mut(&p).unwrap() = v;
        }
        out
    }

    #[test]
    fn a_dead_companion_comes_back() {
        let w = world();
        assert_eq!(find(&w, 9), Some(1));
        let mut want = w.clone();
        let sim = &mut want["Data"]["VailWorldSim"];
        sim["Actors"][1]["State"] = json!(2);
        sim["Actors"][1]["Stats"] = json!({"Energy": 100.0, "Health": 100.0, "Hydration": 100.0});
        sim["KillStatsList"][0] = json!({"TypeId": 9});
        assert_eq!(after(&w, |cx| bring_back(cx, 9, &format!("{ACTORS}/1"))), want);
    }

    #[test]
    fn virginia_comes_back_with_more_health() {
        let back = after(&world(), |cx| bring_back(cx, 10, &format!("{ACTORS}/2")));
        assert_eq!(back.pointer(&format!("{ACTORS}/2/Stats/Health")), Some(&json!(120.0)));
    }

    #[test]
    fn a_companion_without_stats_gets_them() {
        let mut w = world();
        w["Data"]["VailWorldSim"]["Actors"][1].as_object_mut().unwrap().remove("Stats");
        let back = after(&w, |cx| bring_back(cx, 9, &format!("{ACTORS}/1")));
        assert_eq!(back.pointer(&format!("{ACTORS}/1/Stats/Health")), Some(&json!(100.0)));
        assert_eq!(back.pointer(&format!("{ACTORS}/1/State")), Some(&json!(2)));
    }

    #[test]
    fn affection_changes_only_what_the_companion_thinks_of_the_player() {
        let w = world();
        let mut want = w.clone();
        let sim = &mut want["Data"]["VailWorldSim"];
        sim["Actors"][2]["Stats"]["Affection"] = json!(100.0);
        sim["InfluenceMemory"][0]["Influences"][1] = json!({"TypeId": "Player", "Sentiment": 100.0});
        assert_eq!(after(&w, |cx| befriend(cx, &format!("{ACTORS}/2"))), want);
    }

    #[test]
    fn items_are_added_as_the_game_writes_them() {
        assert!(ADDABLE.windows(2).all(|w| w[0] < w[1]));
        let have = [json!({"ItemId": 392, "TotalCount": 4, "UniqueItems": []})];
        assert_eq!(with_item(&have, 393), [have[0].clone(), json!({"ItemId": 393, "TotalCount": 1, "UniqueItems": []})]);
    }

    /// `SOTF_SAVE` is a real SaveData.json or PlayerInventorySaveData.json; the edited file is
    /// written beside it as `<file>.out`.
    #[test]
    #[ignore = "needs a save"]
    fn real_save() {
        use crate::formats::{decode_with, encode, Content, Options};
        let f = std::env::var("SOTF_SAVE").expect("SOTF_SAVE");
        let raw = std::fs::read(&f).unwrap();
        let mut d = decode_with(&raw, &Options::for_path(std::path::Path::new(&f)));
        std::fs::write(format!("{f}.same"), encode(&d.layers, &d.content).unwrap()).unwrap();
        let Content::Json { value, .. } = &mut d.content else { panic!("not JSON") };
        *value = after(value, |cx: &mut GameCtx| match cx.get(ITEMS).and_then(Value::as_array).cloned() {
            Some(have) => cx.set(ITEMS, Value::Array(with_item(&have, 553))),
            None => {
                let at = |k| format!("{ACTORS}/{}", find(cx.root, k).unwrap());
                let (kelvin, virginia) = (at(9), at(10));
                bring_back(cx, 9, &kelvin);
                befriend(cx, &virginia);
            }
        })
        .into();
        std::fs::write(f + ".out", encode(&d.layers, &d.content).unwrap()).unwrap();
    }
}
