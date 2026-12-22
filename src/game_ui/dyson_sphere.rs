//! Dyson Sphere Program: the soil pile, the inventory and every depot. See `fmt::dyson_sphere`.

use super::screens2::filter_box;
use super::{columns, fact, hero, panel, GameCtx};
use crate::fmt::dyson_sphere::EMPTY;
use crate::i18n::{tr, tr_any, trf, tx};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(76, 156, 222);
/// Depots listed at once; the filter narrows a big save down.
const DEPOTS_MAX: usize = 100;

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises the ores, ingots and components already in your inventory and in every depot to a full stack each, 100 or 200 for most. Buildings, fuel rods, ammo, matrices and Dark Fog drops are left alone.");

/// One stack: its slot, name, amount and stack size.
struct Stack<'a> {
    slot: &'a str,
    name: &'a str,
    have: i64,
    cap: i64,
    material: bool,
}

fn stacks(slots: &Value) -> impl Iterator<Item = Stack<'_>> {
    slots.as_object().into_iter().flatten().filter_map(|(slot, s)| {
        let material = s.get("Material").is_some();
        Some(Stack { slot, name: s.get("Item")?.as_str()?, have: s.get("Amount")?.as_i64()?, cap: s.get("Stack")?.as_i64()?, material })
    })
}

/// Every storage's pointer and stacks: the inventory, then the depots. Called each frame, so
/// nothing else is copied.
fn storages<'a>(cx: &GameCtx<'a>) -> impl Iterator<Item = (String, &'a Value)> {
    let depots = cx.root.get("Depots").and_then(Value::as_object).into_iter().flatten();
    cx.root.get("Inventory").map(|v| ("/Inventory".to_string(), v)).into_iter().chain(depots.map(|(k, v)| (format!("/Depots/{k}"), v)))
}

/// The material stacks "Max crafting materials" raises.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let all = storages(cx).flat_map(|(base, v)| stacks(v).filter(|s| s.material).map(move |s| (format!("{base}/{}/Amount", s.slot), s)).collect::<Vec<_>>());
    all.map(|(p, s)| super::crafting::Stack { paths: vec![p], name: s.name.to_string(), have: s.have, cap: s.cap, create: vec![] }).collect()
}

/// How many material stacks aren't full; `None` with no materials at all.
fn low_stacks(cx: &GameCtx) -> Option<usize> {
    storages(cx).flat_map(|(_, v)| stacks(v)).filter(|s| s.material).map(|s| usize::from(s.have < s.cap)).reduce(|a, b| a + b)
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let depots = cx.get("/Depots").and_then(Value::as_object).map_or(0, |m| m.len());
    let version = cx.text("/Version").map(|v| trf("version {0}", &[&v])).unwrap_or_default();
    hero(ui, ACCENT, "Dyson Sphere Program", &version, |ui| {
        cx.tile(ui, "Soil pile", "/Player/Soil pile", ACCENT);
        fact(ui, "Depots in use", &depots.to_string(), ACCENT);
    });
    super::crafting::button_later(super::Game::DysonSphere, low_stacks(cx), ui, cx);
    panel(ui, "Inventory", |ui| inventory(ui, cx));
    if depots > 0 {
        panel(ui, "Depots", |ui| depot_list(ui, cx));
    }
}

fn number(p: &str) -> Option<u32> {
    p.rsplit('/').next()?.parse().ok()
}

fn rows(mut list: Vec<(String, String, f32)>) -> Vec<(String, String, f32)> {
    list.sort_by_key(|r| r.1.split('/').rev().nth(1).and_then(number));
    list
}

fn inventory(ui: &mut Ui, cx: &mut GameCtx) {
    let slots: Vec<String> = cx.get("/New items").and_then(Value::as_object).map(|m| m.keys().map(|k| format!("/New items/{k}")).collect()).unwrap_or_default();
    let (used, mut open): (Vec<String>, Vec<String>) = slots.into_iter().partition(|p| cx.text(p).is_some_and(|t| t != EMPTY));
    open.sort_by_key(|p| number(p));
    ui.label(trf("{0} free slots", &[&open.len()]));
    if let Some(first) = open.first().or(used.first()) {
        let names = cx.tree.and_then(|t| t.choices(first)).unwrap_or_default();
        let id = ui.id().with("dsp_add");
        let picked = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| "Iron Ingot".into());
        ui.horizontal_wrapped(|ui| {
            if let Some(Value::String(v)) = crate::widgets::choice_editor_named(ui, "dsp_add", &picked, names.get(1..).unwrap_or_default(), 240.0, tr("Item")) {
                ui.data_mut(|d| d.insert_temp(id, v));
            }
            ui.add_enabled_ui(!open.is_empty(), |ui| {
                if ui.button(tr("Add a full stack")).clicked() {
                    cx.set(&open[0], picked.clone().into());
                }
            });
        });
    }
    if !used.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Added")).strong());
        columns(ui, 280.0, used.len(), |ui, i| cx.editor_named(ui, &used[i], 240.0, tr("Item")));
    }
    let held: Vec<(String, String, f32)> = cx.root.get("Inventory").map(|v| stacks(v).map(|s| (tr_any(s.name).to_string(), format!("/Inventory/{}/Amount", s.slot), 80.0)).collect()).unwrap_or_default();
    if !held.is_empty() {
        ui.add_space(6.0);
        cx.value_grid(ui, "dsp_bag", &rows(held));
    }
}

fn depot_list(ui: &mut Ui, cx: &mut GameCtx) {
    let q = filter_box(ui, "dsp_depots", &tr("item name"));
    let mut list: Vec<(u32, Vec<Stack>)> = cx.root.get("Depots").and_then(Value::as_object).into_iter().flatten()
        .map(|(k, v)| (k.parse().unwrap_or(0), stacks(v).filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q)).collect::<Vec<_>>()))
        .filter(|(_, s)| !s.is_empty())
        .collect();
    list.sort_by_key(|(n, _)| *n);
    if list.is_empty() {
        ui.weak(tr("No stacks match the filter."));
        return;
    }
    if list.len() > DEPOTS_MAX {
        ui.weak(trf("Showing {0} of {1}; type in the filter to find the rest.", &[&DEPOTS_MAX, &list.len()]));
    }
    egui::ScrollArea::vertical().show_list(ui, "dsp_depot_list", 480.0, |ui| {
        ui.set_width(ui.available_width());
        for (i, (n, held)) in list.iter().take(DEPOTS_MAX).enumerate() {
            let mut names: Vec<&str> = held.iter().map(|s| s.name).collect();
            names.sort_unstable();
            names.dedup();
            let more = if names.len() > 3 { ", \u{2026}" } else { "" };
            names.truncate(3);
            let title = format!("{}  \u{00B7}  {}{more}", trf("Depot {0}", &[n]), names.join(", "));
            egui::CollapsingHeader::new(title).id_salt(("dsp_depot", n)).default_open(i == 0 || !q.is_empty()).show(ui, |ui| {
                let list: Vec<(String, String, f32)> = held.iter().map(|s| (tr_any(s.name).to_string(), format!("/Depots/{n}/{}/Amount", s.slot), 80.0)).collect();
                cx.value_grid(ui, ("dsp_depot_rows", n), &rows(list));
            });
        }
    });
    ui.weak(tr("Depots are in the order they were built, planet by planet. Empty depots and logistics stations aren't listed."));
}
