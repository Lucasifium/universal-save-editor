//! Enshrouded characters: the level, the upgrades and durability of gear, and what is in the
//! bags. See `fmt::enshrouded`.

use super::{columns, fact, hero, panel, GameCtx};
use crate::fmt::enshrouded::{EMPTY, TOP_LEVEL};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(214, 132, 48);

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises the ores, bars, wood, stone, plants, fabrics and other crafting materials you carry to a full stack each: 250 for most, 1,000 for stone and soil. Keys, trophies, food, potions and gear are left alone.");

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

/// The rows under `base` ("1", "2"…) in number order.
fn rows(cx: &GameCtx, base: &str) -> Vec<String> {
    let n = cx.get(base).and_then(Value::as_object).map_or(0, |m| m.len());
    (1..=n).map(|i| format!("{base}/{i}")).collect()
}

/// The material stacks "Max crafting materials" raises.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let material = |p: &String| cx.flag(&join(p, "Material")) && cx.can_edit(&join(p, "Amount"));
    let stack = |p: String| {
        let (have, cap) = (cx.int(&join(&p, "Amount"))?, cx.int(&join(&p, "Stack"))?);
        Some(super::crafting::Stack { paths: vec![join(&p, "Amount")], name: cx.text(&join(&p, "Item"))?, have, cap, create: vec![] })
    };
    rows(cx, "/Inventory").into_iter().filter(material).filter_map(stack).collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let name = cx.text("/Character/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Enshrouded".into());
    hero(ui, ACCENT, &name, "Enshrouded", |ui| {
        fact(ui, "Level", &cx.int("/Character/Level").unwrap_or(0).to_string(), ACCENT);
        fact(ui, "Experience", &super::fmt_num(cx.num("/Character/Experience").unwrap_or(0.0)), ACCENT);
    });
    panel(ui, "Character", |ui| {
        // cap: level 50 is the highest since version 1.0.
        cx.capped_attribute(ui, "Level", "/Character/Level", TOP_LEVEL as f64, ACCENT);
        ui.weak(tr("Experience counts from the start of the current level."));
        skills(ui, cx);
    });
    let carried = rows(cx, "/Inventory");
    let has_values = |p: &String| ["Upgrades", "Durability", "Water"].iter().any(|k| cx.get(&join(p, k)).is_some());
    let gear: Vec<String> = rows(cx, "/Equipment").into_iter().chain(carried.iter().cloned()).filter(has_values).collect();
    if !gear.is_empty() {
        panel(ui, "Gear", |ui| {
            columns(ui, 330.0, gear.len(), |ui, i| piece(ui, cx, &gear[i]));
            ui.weak(tr("Each upgrade raises the item's level by 1."));
        });
        let below = |k: &str, most: &str| -> Vec<(String, i64)> {
            let short = |p: &String| Some((join(p, k), cx.int(&join(p, most))?)).filter(|(p, full)| cx.can_edit(p) && cx.int(p).is_some_and(|n| n < *full));
            gear.iter().filter_map(short).collect()
        };
        let (upgrades, worn) = (below("Upgrades", "Most upgrades"), below("Durability", "Full durability"));
        for (label, tip, off, list) in [
            (tr("Upgrade all gear"), tr("Gives every weapon, tool and armour piece you wear or carry all its upgrades."), tr("All gear has every upgrade."), upgrades),
            (tr("Repair all gear"), tr("Sets every weapon, tool and shield you carry to full durability."), tr("Nothing is damaged."), worn),
        ] {
            if super::quick_action(ui, label, tip, !list.is_empty(), off) {
                list.into_iter().for_each(|(p, most)| cx.set(&p, most.into()));
            }
        }
    }
    if cx.get("/Bag").is_some() {
        super::crafting::button(super::Game::Enshrouded, ui, cx);
        bags(ui, cx, &carried);
    } else {
        panel(ui, "Inventory", |ui| drop(ui.weak(tr("This character hasn't been played yet, so it has no inventory."))));
    }
}

fn skills(ui: &mut Ui, cx: &mut GameCtx) {
    // The same skill can sit on several nodes of the tree.
    let mut list: Vec<String> = rows(cx, "/Skills").iter().filter_map(|p| cx.text(p)).collect();
    list.sort();
    list.dedup();
    if list.is_empty() {
        return;
    }
    ui.add_space(4.0);
    egui::CollapsingHeader::new(trf("Skills ({0})", &[&list.len()])).id_salt("ens_skills").show(ui, |ui| {
        columns(ui, 220.0, list.len(), |ui, i| {
            ui.label(tr_any(&list[i]));
        });
        ui.weak(tr("Skills can be reset at a Flame Altar in the game."));
    });
}

/// One piece of gear: its name, level, upgrades and durability.
fn piece(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    egui::Frame::none().fill(super::inset_fill(ui, ACCENT)).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let at = |k: &str| join(p, k);
        let level = cx.int(&at("Base level")).map(|l| l + cx.int(&at("Upgrades")).unwrap_or(0));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr_any(&cx.text(&at("Item")).unwrap_or_default())).strong());
            if let Some(level) = level {
                ui.weak(trf("Level {0}", &[&level]));
            }
        });
        for (name, most) in [(tx("Upgrades"), "Most upgrades"), (tx("Durability"), "Full durability"), (tx("Water"), "Full water")] {
            let Some(top) = cx.int(&at(most)).filter(|_| cx.get(&at(name)).is_some()) else { continue };
            // cap: the save holds the most this piece can have next to each value.
            cx.capped_attribute(ui, name, &at(name), top as f64, ACCENT);
        }
    });
    ui.add_space(6.0);
}

fn bags(ui: &mut Ui, cx: &mut GameCtx, carried: &[String]) {
    let slots: Vec<String> = cx.get("/New items").and_then(Value::as_object).map(|m| m.keys().map(|k| join("/New items", k)).collect()).unwrap_or_default();
    let (used, mut open): (Vec<String>, Vec<String>) = slots.into_iter().partition(|p| cx.text(p).is_some_and(|t| t != EMPTY));
    open.sort_by_key(|p| p.rsplit('/').next().and_then(|n| n.parse::<u32>().ok()));
    panel(ui, "Inventory", |ui| {
        ui.label(trf("{0} free slots", &[&open.len()]));
        if let Some(first) = open.first().or(used.first()) {
            let names = cx.tree.and_then(|t| t.choices(first)).unwrap_or_default();
            let id = ui.id().with("ens_add");
            let picked = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| "Iron Bars".into());
            ui.horizontal_wrapped(|ui| {
                if let Some(Value::String(v)) = crate::widgets::choice_editor_named(ui, "ens_add", &picked, names.get(1..).unwrap_or_default(), 220.0, tr("Item")) {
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
            columns(ui, 260.0, used.len(), |ui, i| cx.editor_named(ui, &used[i], 220.0, tr("Item")));
        }
        for place in [tx("Action bar"), tx("Bag"), tx("Backpack")] {
            let held: Vec<(String, String, f32)> = carried
                .iter()
                .filter(|p| cx.text(&join(p, "Place")).is_some_and(|t| t == place) && cx.get(&join(p, "Amount")).is_some())
                .map(|p| (tr_any(&cx.text(&join(p, "Item")).unwrap_or_default()).to_string(), join(p, "Amount"), 80.0))
                .collect();
            if held.is_empty() {
                continue;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(tr_any(place)).strong());
            cx.value_grid(ui, ("ens_bag", place), &held);
        }
        ui.weak(tr("Materials, food, potions, spells and ammo can be added. Gear and key items can't."));
    });
}
