//! Satisfactory: the items in your inventory and in every storage building (counts editable up
//! to the item's stack size), the Dimensional Depot, what the HUB, MAM and AWESOME Shop have
//! unlocked, and the power slugs picked up. Read by `fmt::satisfactory`.

use super::screens2::filter_box;
use super::{fact, hero, panel, GameCtx};
use crate::fmt::satisfactory::EMPTY;
use crate::i18n::{tr, trf, tx};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;
use std::collections::BTreeMap;

const ACCENT: Color32 = Color32::from_rgb(232, 150, 52);
/// Inventories listed at once; the filter narrows a big factory down.
const LIST_MAX: usize = 200;

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises the ores, ingots and parts already in your inventory and storage containers to their stack size (100 for ores and ingots, 200 or 500 for most parts). Fluids, radioactive items, Space Elevator parts, creature remains, ammunition, equipment, power slugs and artifacts are left alone, as is the Dimensional Depot.");

const UNLOCKS: &[&str] = &[tx("Milestones"), tx("MAM research"), tx("Alternate recipes"), tx("AWESOME Shop"), tx("Other unlocks")];
const SLUGS: &[(&str, &str)] = &[
    ("/Collectibles/Blue power slugs picked up", tx("Blue power slugs")),
    ("/Collectibles/Yellow power slugs picked up", tx("Yellow power slugs")),
    ("/Collectibles/Purple power slugs picked up", tx("Purple power slugs")),
];

pub fn is_save(root: &Value) -> bool {
    root.get("Inventories").is_some_and(Value::is_array) && root.pointer("/Session/Save version").is_some()
}

/// One stack: its pointer, item name, count, and whether the button may raise it (to `cap`).
struct Row {
    ptr: String,
    item: String,
    count: i64,
    cap: Option<i64>,
}

fn rows(cx: &GameCtx, i: usize) -> Vec<Row> {
    let Some(Value::Array(stacks)) = cx.get(&format!("/Inventories/{i}/Stacks")) else { return vec![] };
    stacks
        .iter()
        .enumerate()
        .map(|(j, s)| Row {
            ptr: format!("/Inventories/{i}/Stacks/{j}/Count"),
            item: s.get("Item").and_then(Value::as_str).unwrap_or_default().to_string(),
            count: s.get("Count").and_then(Value::as_i64).unwrap_or(0),
            cap: (s.get("Material") == Some(&Value::Bool(true))).then(|| s.get("Stack size").and_then(Value::as_i64)).flatten(),
        })
        .collect()
}

fn inventory_count(cx: &GameCtx) -> usize {
    cx.get("/Inventories").and_then(Value::as_array).map_or(0, Vec::len)
}

/// The material stacks "Max crafting materials" raises: those that may be edited.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let mut out = vec![];
    for i in 0..inventory_count(cx) {
        for r in rows(cx, i) {
            if let Some(cap) = r.cap.filter(|_| cx.can_edit(&r.ptr)) {
                out.push(super::crafting::Stack { paths: vec![r.ptr], name: r.item, have: r.count, cap, create: vec![] });
            }
        }
    }
    out
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let session = cx.text("/Session/Session name").unwrap_or_default();
    let unlocked: usize = UNLOCKS.iter().map(|k| cx.get(&format!("/Unlocks/{k}")).and_then(Value::as_array).map_or(0, Vec::len)).sum();
    hero(ui, ACCENT, "Satisfactory", &session, |ui| {
        if let Some(v) = cx.text("/Session/Game version") {
            fact(ui, "Game version", &v, ACCENT);
        }
        if let Some(h) = cx.get("/Session/Play time (hours)").and_then(Value::as_f64) {
            fact(ui, "Play time", &crate::play_time::text(h * 3600.0), ACCENT);
        }
        if let Some(p) = cx.int("/Session/Space Elevator phase") {
            fact(ui, "Space Elevator phase", &p.to_string(), ACCENT);
        }
        fact(ui, "Unlocks", &unlocked.to_string(), ACCENT);
    });
    super::crafting::button(super::Game::Satisfactory, ui, cx);
    panel(ui, "Inventories", |ui| inventories(ui, cx));
    if cx.get("/Dimensional Depot").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        panel(ui, "Dimensional Depot", |ui| depot(ui, cx));
    }
    panel(ui, "Unlocks", |ui| unlocks(ui, cx));
    panel(ui, "Collectibles", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (key, caption) in SLUGS {
                if let Some(n) = cx.int(key) {
                    fact(ui, caption, &n.to_string(), ACCENT);
                }
            }
        });
        ui.weak(tr("Power slugs picked up in this world, counted from the save's list of collected objects. Shown only."));
    });
}

fn inventories(ui: &mut Ui, cx: &mut GameCtx) {
    let total = inventory_count(cx);
    if total == 0 {
        ui.weak(tr("No inventories in this save."));
        return;
    }
    let q = filter_box(ui, "satisfactory_filter", &tr("item or building"));
    // Rows are built only for the inventories shown, so a big factory stays smooth.
    let name = |i: usize| cx.text(&format!("/Inventories/{i}/Name")).unwrap_or_default();
    // An empty container is listed too when something can be put in it.
    let listed = |i: usize| ["Stacks", "New items"].iter().any(|k| cx.get(&format!("/Inventories/{i}/{k}")).and_then(Value::as_array).is_some_and(|a| !a.is_empty()));
    let mut total_matching = 0;
    let mut matching: Vec<(usize, String, Vec<Row>)> = vec![];
    let mut order: Vec<usize> = (0..total).collect();
    order.sort_by_key(|&i| cx.get(&format!("/Inventories/{i}/Stacks/0")).is_none());
    for i in order {
        if q.is_empty() {
            if !listed(i) {
                continue;
            }
            total_matching += 1;
            if matching.len() < LIST_MAX {
                matching.push((i, name(i), rows(cx, i)));
            }
            continue;
        }
        let n = name(i);
        let all = rows(cx, i);
        let named = n.to_lowercase().contains(&q);
        let shown: Vec<Row> = if named { all } else { all.into_iter().filter(|r| r.item.to_lowercase().contains(&q)).collect() };
        if shown.is_empty() && !(named && listed(i)) {
            continue;
        }
        total_matching += 1;
        if matching.len() < LIST_MAX {
            matching.push((i, n, shown));
        }
    }
    if matching.is_empty() {
        ui.weak(tr("No stacks match the filter."));
        return;
    }
    if total_matching > LIST_MAX {
        ui.weak(trf("Showing {0} of {1}; type in the filter to find the rest.", &[&matching.len(), &total_matching]));
    }
    egui::ScrollArea::vertical().show_list(ui, "satisfactory_inventories", 420.0, |ui| {
        ui.set_width(ui.available_width());
        for (n, (i, inv_name, list)) in matching.iter().enumerate() {
            let title = format!("{}  \u{00B7}  {}", inv_name, trf("{0} stacks", &[&list.len()]));
            egui::CollapsingHeader::new(title).id_salt(("satisfactory_inv", i)).default_open(n == 0 || !q.is_empty()).show(ui, |ui| {
                new_items(ui, cx, *i);
                egui::Grid::new(("satisfactory_grid", i)).num_columns(2).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                    for r in list {
                        cx.label(ui, &r.item, &r.ptr);
                        ui.horizontal(|ui| cx.editor(ui, &r.ptr, 90.0));
                        ui.end_row();
                    }
                });
            });
        }
    });
    ui.weak(tr("Counts go up to the item's stack size. Fluids and items the editor doesn't know are shown only."));
    ui.weak(tr("Materials your world already holds somewhere can be added to an empty slot of your own inventory or a storage container."));
}

/// The items being put in an inventory's empty slots, and a row to add one more.
fn new_items(ui: &mut Ui, cx: &mut GameCtx, i: usize) {
    let slots = cx.get(&format!("/Inventories/{i}/New items")).and_then(Value::as_array).map_or(0, Vec::len);
    let ptr = |k: usize, key: &str| format!("/Inventories/{i}/New items/{k}/{key}");
    let picked: Vec<bool> = (0..slots).map(|k| cx.text(&ptr(k, "Item")).is_some_and(|t| t != EMPTY)).collect();
    let next = picked.iter().position(|p| !p);
    for k in (0..slots).filter(|k| picked[*k] || Some(*k) == next) {
        ui.horizontal(|ui| {
            ui.label(tr("Add item:"));
            cx.editor_named(ui, &ptr(k, "Item"), 200.0, tr("Item to add"));
            if picked[k] {
                cx.editor(ui, &ptr(k, "Count"), 90.0);
            }
        });
    }
}

fn depot(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Array(a)) = cx.get("/Dimensional Depot") else { return };
    let list: Vec<(String, i64)> = a.iter().filter_map(|e| Some((e.get("Item")?.as_str()?.to_string(), e.get("Count")?.as_i64()?))).collect();
    egui::ScrollArea::vertical().show_list(ui, "satisfactory_depot", 260.0, |ui| {
        egui::Grid::new("satisfactory_depot_grid").num_columns(2).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
            for (item, n) in &list {
                ui.label(item.as_str()); // i18n-ok: an item name from the game's data
                ui.label(n.to_string());
                ui.end_row();
            }
        });
    });
    ui.weak(tr("The depot's limit depends on your upgrades, so its counts are shown only."));
}

fn unlocks(ui: &mut Ui, cx: &mut GameCtx) {
    let lists: BTreeMap<usize, Vec<String>> = UNLOCKS
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let v = cx.get(&format!("/Unlocks/{k}")).and_then(Value::as_array).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default();
            (i, v)
        })
        .collect();
    ui.horizontal_wrapped(|ui| {
        for (i, k) in UNLOCKS.iter().enumerate() {
            fact(ui, k, &lists[&i].len().to_string(), ACCENT);
        }
    });
    for (i, k) in UNLOCKS.iter().enumerate() {
        let mut list = lists[&i].clone();
        if list.is_empty() {
            continue;
        }
        list.sort_by_key(|s| s.to_lowercase());
        egui::CollapsingHeader::new(trf("{0} ({1})", &[&tr(k), &list.len()])).id_salt(("satisfactory_unlocks", i)).default_open(false).show(ui, |ui| {
            egui::ScrollArea::vertical().show_list(ui, ("satisfactory_unlock_list", i), 200.0, |ui| {
                ui.set_width(ui.available_width());
                for s in &list {
                    ui.label(s.as_str()); // i18n-ok: an unlock's name from the save
                }
            });
        });
    }
    ui.weak(tr("What the save has unlocked, shown only: unlocking more is done in the game."));
}
