//! Astroneer: research bytes, the backpack, and part-used stacks and canisters in the world.
//! See `fmt::astroneer`.

use super::screens2::filter_box;
use super::{columns, fact, fmt_num, hero, panel, GameCtx};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;
use std::collections::BTreeMap;

const ACCENT: Color32 = Color32::from_rgb(64, 178, 186);
/// Rows drawn at once; the filter narrows a big world down.
const ROWS_MAX: usize = 300;

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Fills every part-used resource you carry or left in the world, and every canister that already holds one. Empty canisters stay empty.");

/// One stack or canister: where it is, what it is, how much is in it and how much fits.
struct Stack {
    path: String,
    name: String,
    have: f64,
    most: i64,
    material: bool,
}

fn stacks(cx: &GameCtx, place: &str) -> Vec<Stack> {
    let all = cx.root.get(place).and_then(Value::as_object).into_iter().flatten();
    let mut list: Vec<(u32, Stack)> = all
        .filter_map(|(k, i)| {
            let item = tr_any(i.get("Item")?.as_str()?).to_string();
            let name = i.get("Holds").and_then(Value::as_str).map_or_else(|| item.clone(), |h| format!("{item}: {}", tr_any(h)));
            Some((k.parse().ok()?, Stack { path: format!("/{place}/{k}/Amount"), name, have: i.get("Amount")?.as_f64()?, most: i.get("Stack")?.as_i64()?, material: i.get("Material").is_some() }))
        })
        .collect();
    list.sort_by_key(|s| s.0);
    list.into_iter().map(|s| s.1).collect()
}

/// The stacks "Max crafting materials" fills.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let all = ["Backpack", "World"].iter().flat_map(|p| stacks(cx, p)).filter(|s| s.material);
    // A part-used one counts as what is whole, so it is raised too.
    all.map(|s| super::crafting::Stack { paths: vec![s.path], name: s.name, have: s.have.floor() as i64, cap: s.most, create: vec![] }).collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, ACCENT, "Astroneer", "", |ui| {
        cx.tile(ui, "Research bytes", "/Research/Bytes", ACCENT);
        for (label, path) in [(tx("Schematics unlocked"), "/Research/Schematics unlocked"), (tx("Missions completed"), "/Missions/Completed")] {
            if let Some(n) = cx.int(path) {
                fact(ui, label, &fmt_num(n as f64), ACCENT);
            }
        }
    });
    super::crafting::button(super::Game::Astroneer, ui, cx);
    let (bag, world) = (stacks(cx, "Backpack"), stacks(cx, "World"));
    let low: Vec<(String, i64)> = bag.iter().chain(&world).filter(|s| !s.material && s.have < s.most as f64).map(|s| (s.path.clone(), s.most)).collect();
    if super::quick_action(ui, tr("Refill tethers and packs"), tr("Fills every part-used pack of tethers, extenders, oxygen filters, power cells and glowsticks."), !low.is_empty(), tr("Already done.")) {
        low.into_iter().for_each(|(p, n)| cx.set(&p, n.into()));
    }
    if !bag.is_empty() {
        panel(ui, "Backpack", |ui| cx.value_grid(ui, "astro_bag", &rows(bag)));
    }
    panel(ui, "World", |ui| {
        ui.weak(tr("Part-used resources and packs, and every big canister that holds something."));
        let q = filter_box(ui, "astro_world", &tr("item name"));
        let mut list: Vec<Stack> = world.into_iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q)).collect();
        list.sort_by(|a, b| b.most.cmp(&a.most).then_with(|| a.name.cmp(&b.name)));
        if list.is_empty() {
            ui.weak(tr("No stacks match the filter."));
            return;
        }
        if list.len() > ROWS_MAX {
            ui.weak(trf("Showing {0} of {1}; type in the filter to find the rest.", &[&ROWS_MAX, &list.len()]));
            list.truncate(ROWS_MAX);
        }
        egui::ScrollArea::vertical().show_list(ui, "astro_world_list", 480.0, |ui| {
            ui.set_width(ui.available_width());
            cx.value_grid(ui, "astro_world_rows", &rows(list));
        });
    });
    let have = totals(cx);
    if !have.is_empty() {
        panel(ui, "Resources", |ui| {
            ui.weak(tr("Everything lying in the world, in storage and in canisters."));
            columns(ui, 260.0, have.len(), |ui, i| {
                ui.horizontal(|ui| {
                    ui.label(&have[i].0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.weak(fmt_num(have[i].1)));
                });
            });
        });
    }
}

/// Every material in the world: the full stacks, and the listed ones as they are now.
fn totals(cx: &GameCtx) -> Vec<(String, f64)> {
    let mut all: BTreeMap<&str, f64> = BTreeMap::new();
    let part = |k: &str| cx.root.get(k).and_then(Value::as_object).into_iter().flatten();
    for (name, n) in part("Full stacks") {
        *all.entry(name).or_default() += n.as_f64().unwrap_or(0.0);
    }
    for (_, i) in part("World").filter(|(_, i)| i.get("Material").is_some()) {
        if let (Some(name), Some(n)) = (i.get("Holds").or(i.get("Item")).and_then(Value::as_str), i.get("Amount").and_then(Value::as_f64)) {
            *all.entry(name).or_default() += n;
        }
    }
    all.into_iter().map(|(name, n)| (tr_any(name).to_string(), (n * 100.0).round() / 100.0)).collect()
}

fn rows(list: Vec<Stack>) -> Vec<(String, String, f32)> {
    list.into_iter().map(|s| (s.name, s.path, 80.0)).collect()
}
