//! Hollow Knight and Silksong: the parts of their screens drawn from tables of the games' own
//! ids. Hollow Knight: maps and pins, the Hunter's Journal and the Hall of Gods. Silksong: every
//! tool, fast travel, maps, the journal and the items that can be added.

use super::simple::team_cherry_ids::{saved_entry, HK_JOURNAL, HK_MAPS, HK_STATUES, SS_ADDABLE, SS_BELLWAYS, SS_FLEA_PINS, SS_ITEMS, SS_JOURNAL, SS_MAPS, SS_MARKERS, SS_REPLACED, SS_SILKSHOTS, SS_STEEL_SOUL, SS_TOOLS, SS_VENTRICAS};
use super::{panel, row_columns, tabs, GameCtx};
use crate::i18n::{tr, trf, tx};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Value};

const PD: &str = "/playerData";

fn at(key: &str) -> String {
    format!("{PD}/{key}")
}

/// Ticks every flag of `keys` that is in the save.
fn tick_all<'a>(cx: &mut GameCtx, keys: impl Iterator<Item = &'a str>) {
    for k in keys {
        let p = at(k);
        if cx.get(&p) == Some(&Value::Bool(false)) {
            cx.set(&p, Value::Bool(true));
        }
    }
}

fn chips(ui: &mut Ui, cx: &mut GameCtx, title: &str, list: &[(&str, &str)], color: Color32) {
    if !list.iter().any(|(k, _)| cx.get(&at(k)).is_some()) {
        return;
    }
    ui.label(RichText::new(title).strong()); // i18n-ok: translated by the caller
    ui.horizontal_wrapped(|ui| {
        for (k, name) in list {
            cx.chip(ui, name, &at(k), color);
        }
    });
    ui.add_space(6.0);
}

// ------------------------------------------------------------------ Hollow Knight

const HK_PINS: [(&str, &str); 15] = [
    ("hasPinBench", tx("Benches")),
    ("hasPinShop", tx("Vendors")),
    ("hasPinStag", tx("Stag stations")),
    ("hasPinTram", tx("Trams")),
    ("hasPinSpa", tx("Hot springs")),
    ("hasPinCocoon", tx("Lifeblood cocoons")),
    ("hasPinDreamPlant", tx("Whispering roots")),
    ("hasPinGhost", tx("Warriors' graves")),
    ("hasPinGuardian", tx("Dreamers")),
    ("hasPinBlackEgg", tx("Black Egg Temple")),
    ("hasPinGrub", tx("Grubs (Collector's Map)")),
    ("hasMarker_r", tx("Scarab markers")),
    ("hasMarker_b", tx("Shell markers")),
    ("hasMarker_y", tx("Gleaming markers")),
    ("hasMarker_w", tx("Token markers")),
];

/// Journal entries that are rewards in themselves rather than creatures to beat.
const HK_AWARDS: [&str; 4] = ["HunterMark", "VoidIdol_1", "VoidIdol_2", "VoidIdol_3"];

pub fn hollow_knight(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    if HK_MAPS.iter().any(|m| cx.get(&at(m.0)).is_some()) {
        panel(ui, tr("Maps and pins"), |ui| {
            if ui.button(tr("Give every map and pin")).clicked() {
                tick_all(cx, HK_MAPS.iter().chain(&HK_PINS).map(|m| m.0).chain(["hasMap", "hasQuill", "hasPin", "hasMarker"]));
            }
            ui.add_space(4.0);
            chips(ui, cx, tr("Maps"), &HK_MAPS, accent);
            chips(ui, cx, tr("Pins and markers"), &HK_PINS, accent);
            ui.weak(tr("A map shows the rooms you have walked through; the rest fills in at a bench once you have the quill."));
        });
    }
    let entries: Vec<(&str, &str)> = HK_JOURNAL.iter().copied().filter(|(id, _)| cx.get(&at(&format!("killed{id}"))).is_some()).collect(); // i18n-ok: field names
    if !entries.is_empty() {
        let found = entries.iter().filter(|(id, _)| cx.flag(&at(&format!("killed{id}")))).count(); // i18n-ok: field names
        panel(ui, &trf("Hunter's Journal ({0} of {1})", &[&found, &entries.len()]), |ui| {
            if ui.button(tr("Complete the journal")).on_hover_text(tr("Marks every creature as beaten, with its hunter's notes. The Hunter's Mark and the void idols are left to the game.")).clicked() {
                for (id, _) in entries.iter().filter(|(id, _)| !HK_AWARDS.contains(id)) {
                    tick_all(cx, [format!("killed{id}")].iter().map(String::as_str)); // i18n-ok: field names
                    let left = at(&format!("kills{id}")); // i18n-ok: field names
                    if cx.int(&left).is_some_and(|n| n > 0) {
                        cx.set(&left, Value::from(0));
                    }
                }
            }
            let q = super::screens2::filter_box(ui, "hk_journal", tr("Type to filter…"));
            let shown: Vec<&(&str, &str)> = entries.iter().filter(|(_, n)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, "hk_journal", 420.0, |ui| {
                row_columns(ui, 380.0, shown.len(), |ui, range, col| {
                    egui::Grid::new(("hk_journal", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        ui.strong(tr("Creature"));
                        ui.strong(tr("Beaten"));
                        ui.strong(tr("Kills left"));
                        ui.end_row();
                        for (id, name) in &shown[range] {
                            ui.label(*name); // i18n-ok: the game's own name
                            cx.cell(ui, &at(&format!("killed{id}")), 60.0); // i18n-ok: field names
                            cx.cell(ui, &at(&format!("kills{id}")), 70.0); // i18n-ok: field names
                            ui.end_row();
                        }
                    });
                });
            });
            ui.weak(tr("Kills left counts down to 0, when the hunter's notes on a creature appear."));
        });
    }
    let statues: Vec<(String, &str)> = HK_STATUES.iter().map(|(id, n)| (at(&format!("statueState{id}")), *n)).filter(|(p, _)| cx.get(p).is_some()).collect();
    if statues.is_empty() {
        return;
    }
    panel(ui, tr("Hall of Gods"), |ui| {
        if ui.button(tr("Unlock every statue")).on_hover_text(tr("Every boss can be fought in the Hall of Gods. Your wins there stay as they are.")).clicked() {
            for (p, _) in &statues {
                for f in ["isUnlocked", "hasBeenSeen"] {
                    let p = format!("{p}/{f}");
                    if cx.get(&p) == Some(&Value::Bool(false)) {
                        cx.set(&p, Value::Bool(true));
                    }
                }
            }
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show_list(ui, "hk_statues", 420.0, |ui| {
            row_columns(ui, 520.0, statues.len(), |ui, range, col| {
                egui::Grid::new(("hk_statues", col)).num_columns(5).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Statue"));
                    for h in [tr("Unlocked"), tr("Attuned"), tr("Ascended"), tr("Radiant")] {
                        ui.strong(h); // i18n-ok: translated above
                    }
                    ui.end_row();
                    for (p, name) in &statues[range] {
                        ui.label(*name); // i18n-ok: the game's own name
                        for f in ["isUnlocked", "completedTier1", "completedTier2", "completedTier3"] {
                            cx.cell(ui, &format!("{p}/{f}"), 60.0);
                        }
                        ui.end_row();
                    }
                });
            });
        });
    });
}

// ------------------------------------------------------------------ Silksong

const SS_PINS: [(&str, &str); 4] = [
    ("hasPinBench", tx("Benches")),
    ("hasPinStag", tx("Bellways")),
    ("hasPinTube", tx("Ventricas")),
    ("hasPinShop", tx("Vendors")),
];

const TOOL_KINDS: [(&str, &str); 4] = [("Skill", tx("Silk skills")), ("Red", tx("Red tools")), ("Blue", tx("Blue tools")), ("Yellow", tx("Yellow tools"))];

/// An item's name in the game, from its id.
pub fn item_name(id: &str) -> String {
    SS_ITEMS.iter().find(|i| i.0 == id).map_or_else(|| spelled_item(id), |i| i.1.to_string())
}

/// An item id without its underscores and the endings the game files it under.
fn spelled_item(id: &str) -> String {
    let id = id.replace('_', " ").replace('&', " & ");
    id.strip_suffix(" Item").or_else(|| id.strip_suffix(" Inv")).unwrap_or(&id).to_string()
}

/// A tool's name in the game, from its id.
pub fn tool_name(id: &str) -> &str {
    SS_TOOLS.iter().find(|t| t.0 == id).map_or(id, |t| t.1)
}

/// The entries of one of the save's `{savedData: [{Name, Data}]}` lists.
fn list<'a>(root: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    root.pointer(&format!("{PD}/{key}/savedData"))?.as_array()
}

fn named(list: &[Value], id: &str) -> Option<usize> {
    list.iter().position(|e| e.get("Name").and_then(Value::as_str) == Some(id))
}

/// `list` with a new entry at the end.
fn with(list: &[Value], id: &str, data: Value) -> Value {
    let mut new = list.to_vec();
    new.push(saved_entry(id, data));
    Value::Array(new)
}

fn a_tool() -> Value {
    json!({"AmountLeft": 0, "HasBeenSeen": false, "HasBeenSelected": false, "IsHidden": false, "IsUnlocked": true})
}

/// The tool list with every tool of `kind` owned, as the game would have it: the better version
/// hides the first one, and there is one Silkshot.
fn with_tools(have: &[Value], kind: &str) -> Vec<Value> {
    let mut new = have.to_vec();
    let owned = |list: &[Value], id: &str| named(list, id).is_some_and(|i| list[i].pointer("/Data/IsUnlocked") == Some(&Value::Bool(true)));
    let silkshot = SS_SILKSHOTS.iter().find(|s| owned(have, s)).unwrap_or(&SS_SILKSHOTS[0]);
    for (id, ..) in SS_TOOLS.iter().filter(|t| t.2 == kind) {
        let first_version = SS_REPLACED.iter().any(|r| r.0 == *id);
        if (SS_SILKSHOTS.contains(id) && id != silkshot) || (first_version && !owned(have, id)) {
            continue;
        }
        let at = named(&new, id).unwrap_or_else(|| {
            new.push(saved_entry(id, a_tool()));
            new.len() - 1
        });
        for (key, on) in [("IsUnlocked", true), ("IsHidden", first_version)] {
            if let Some(v) = new[at].pointer_mut(&format!("/Data/{key}")).filter(|_| on) {
                *v = Value::Bool(true);
            }
        }
    }
    new
}

/// Every tool and silk skill as ticks, the ones the save doesn't list yet included.
pub fn tools(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(have) = list(cx.root, "Tools").cloned() else { return };
    let owned = |id: &str| named(&have, id).is_some_and(|i| have[i].pointer("/Data/IsUnlocked") == Some(&Value::Bool(true)));
    let count = SS_TOOLS.iter().filter(|t| owned(t.0)).count();
    panel(ui, &trf("Tools ({0} of {1})", &[&count, &SS_TOOLS.len()]), |ui| {
        let names: Vec<String> = TOOL_KINDS.iter().map(|k| k.1.to_string()).collect();
        let kind = TOOL_KINDS[tabs(ui, "ss_tool_kind", &names)].0;
        let base = at("Tools/savedData");
        if ui.button(tr("Give all of these")).clicked() {
            let new = with_tools(&have, kind);
            for (_, _, _, flag) in SS_TOOLS.iter().filter(|t| t.2 == kind && !t.3.is_empty()) {
                tick_all(cx, std::iter::once(*flag));
            }
            if new != have {
                cx.set(&base, Value::Array(new));
            }
        }
        ui.add_space(4.0);
        let rows: Vec<_> = SS_TOOLS.iter().filter(|t| t.2 == kind).collect();
        super::columns(ui, 300.0, rows.len(), |ui, i| {
            let (id, name, _, flag) = rows[i];
            let entry = named(&have, id);
            let mut on = owned(id);
            ui.horizontal(|ui| {
                if widgets::checkbox(ui, &mut on, *name).changed() {
                    match entry {
                        Some(i) => cx.set(&format!("{base}/{i}/Data/IsUnlocked"), Value::Bool(on)),
                        None => cx.set(&base, with(&have, id, a_tool())),
                    }
                    if !flag.is_empty() && cx.get(&at(flag)).is_some() {
                        cx.set(&at(flag), Value::Bool(on));
                    }
                }
                if let Some(left) = entry.map(|i| format!("{base}/{i}/Data/AmountLeft")).filter(|p| cx.int(p).is_some_and(|n| n > 0) || (cx.baseline.pointer(p).is_some() && cx.modified(p))) {
                    ui.weak("\u{00D7}");
                    cx.compact(ui, &left, 48.0);
                }
            });
        });
        ui.weak(tr("A ticked tool is yours. The number is how many uses it has left; a bench refills it."));
    });
}

/// Buttons that add the money, shards and parts the save doesn't list yet.
pub fn add_items(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(have) = list(cx.root, "Collectables").cloned() else { return };
    let missing: Vec<&str> = SS_ADDABLE.iter().copied().filter(|id| named(&have, id).is_none()).collect();
    if missing.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(tr("Add one of:"));
    ui.horizontal_wrapped(|ui| {
        for id in missing {
            if ui.button(item_name(id)).clicked() {
                cx.set(&at("Collectables/savedData"), with(&have, id, json!({"Amount": 1, "AmountWhileHidden": 0, "IsSeenMask": 1})));
            }
        }
    });
}

pub fn silksong(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    if SS_BELLWAYS.iter().chain(SS_MAPS).any(|m| cx.get(&at(m.0)).is_some()) {
        panel(ui, tr("Maps and travel"), |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Give every map and pin")).clicked() {
                    tick_all(cx, SS_MAPS.iter().chain(&SS_PINS).chain(SS_FLEA_PINS).chain(&SS_MARKERS).map(|m| m.0).chain(["hasQuill", "hasPin", "hasMarker"]));
                }
                if ui.button(tr("Open every station")).clicked() {
                    tick_all(cx, SS_BELLWAYS.iter().chain(SS_VENTRICAS).map(|m| m.0));
                }
            });
            ui.add_space(4.0);
            chips(ui, cx, tr("Maps"), SS_MAPS, accent);
            let pins: Vec<_> = SS_PINS.iter().chain(SS_FLEA_PINS).copied().collect();
            chips(ui, cx, tr("Pins"), &pins, accent);
            chips(ui, cx, tr("Markers"), &SS_MARKERS, accent);
            chips(ui, cx, tr("Bellway stations"), SS_BELLWAYS, accent);
            chips(ui, cx, tr("Ventrica stations"), SS_VENTRICAS, accent);
        });
    }
    journal(ui, cx);
}

fn journal(ui: &mut Ui, cx: &mut GameCtx) {
    let path = at("EnemyJournalKillData/list");
    let Some(have) = cx.get(&path).and_then(Value::as_array).cloned() else { return };
    let kills = |i: usize| have[i].pointer("/Record/Kills").and_then(Value::as_i64).unwrap_or(0);
    // One creature only appears in Steel Soul games.
    let steel_soul = cx.int(&at("permadeathMode")).is_some_and(|n| n > 0);
    let all: Vec<_> = SS_JOURNAL.iter().filter(|c| c.0 != SS_STEEL_SOUL || steel_soul || named(&have, c.0).is_some()).collect();
    let done = all.iter().filter(|(id, _, need)| named(&have, id).is_some_and(|i| kills(i) >= *need)).count();
    panel(ui, &trf("Hunter's Journal ({0} of {1} complete)", &[&done, &all.len()]), |ui| {
        if ui.button(tr("Complete the journal")).on_hover_text(tr("Gives every creature the kills its notes need. Higher counts stay.")).clicked() {
            let mut new = have.clone();
            for (id, _, need) in &all {
                match named(&new, id) {
                    Some(i) if kills(i) >= *need => {}
                    Some(i) => new[i]["Record"]["Kills"] = Value::from(*need),
                    None => new.push(json!({"Name": id, "Record": {"HasBeenSeen": false, "Kills": need}})),
                }
            }
            if new != have {
                cx.set(&path, Value::Array(new));
            }
        }
        let q = super::screens2::filter_box(ui, "ss_journal", tr("Type to filter…"));
        let shown: Vec<_> = all.iter().filter(|(_, n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, "ss_journal", 420.0, |ui| {
            row_columns(ui, 380.0, shown.len(), |ui, range, col| {
                egui::Grid::new(("ss_journal", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Creature"));
                    ui.strong(tr("Kills"));
                    ui.strong(tr("Needed"));
                    ui.end_row();
                    for (id, name, need) in &shown[range] {
                        ui.label(*name); // i18n-ok: the game's own name
                        match named(&have, id) {
                            Some(i) => cx.cell(ui, &format!("{path}/{i}/Record/Kills"), 80.0),
                            None => drop(ui.weak(tr("not met"))),
                        }
                        ui.weak(need.to_string());
                        ui.end_row();
                    }
                });
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_listed_once() {
        let once = |ids: Vec<&str>| {
            let set: std::collections::HashSet<&&str> = ids.iter().collect();
            assert_eq!(set.len(), ids.len());
        };
        once(HK_JOURNAL.iter().map(|e| e.0).collect());
        once(HK_STATUES.iter().map(|e| e.0).collect());
        once(SS_TOOLS.iter().map(|e| e.0).collect());
        once(SS_JOURNAL.iter().map(|e| e.0).collect());
        assert!(HK_AWARDS.iter().all(|a| HK_JOURNAL.iter().any(|e| e.0 == *a)));
        assert!(SS_TOOLS.iter().all(|t| TOOL_KINDS.iter().any(|k| k.0 == t.2)));
    }

    #[test]
    fn a_new_entry_goes_last() {
        let have = [json!({"Data": {"Amount": 2}, "Name": "Mossberry"})];
        let new = with(&have, "Silk Grub", json!({"Amount": 1}));
        assert_eq!(new, json!([{"Data": {"Amount": 2}, "Name": "Mossberry"}, {"Data": {"Amount": 1}, "Name": "Silk Grub"}]));
        assert_eq!(item_name("Silk Grub"), "Silkeater");
        assert_eq!(item_name("Rock_Roller Item"), "Rock Roller");
        assert_eq!(item_name("Tool Pouch&Kit Inv"), "Tool Pouch & Kit");
    }

    #[test]
    fn all_tools_are_given_the_way_the_game_keeps_them() {
        let have = [saved_entry("Curve Claws", a_tool()), saved_entry("WebShot Forge", a_tool())];
        let new = with_tools(&have, "Red");
        let get = |id: &str, key: &str| named(&new, id).map(|i| new[i]["Data"][key].clone());
        assert_eq!(get("Curve Claws", "IsHidden"), Some(json!(true)));
        assert_eq!(get("Curve Claws Upgraded", "IsUnlocked"), Some(json!(true)));
        assert_eq!((get("WebShot Forge", "IsUnlocked"), get("WebShot Weaver", "IsUnlocked")), (Some(json!(true)), None));
        assert_eq!(get("Compass", "IsUnlocked"), None);
        assert!(named(&with_tools(&[], "Blue"), "Dazzle Bind").is_none());
    }
}
