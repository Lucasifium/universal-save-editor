//! 7 Days to Die players: needs, level, attributes, perks, crafting skills, books and, with the
//! world's item list beside the file, what is carried. See `fmt::sdtd`.

use super::{columns, hero, panel, GameCtx};
use crate::fmt::sdtd::MAX_LEVEL;
use crate::i18n::{tr, tr_any, trf, tx};
use crate::json_view::pointer_escape;
use eframe::egui::{Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(196, 78, 52);

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises the iron, wood, stone, cloth, parts and other crafting materials you carry to a full stack each. Food, medicine, ammo, coins and gear are left alone.");

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

fn keys(cx: &GameCtx, base: &str) -> Vec<String> {
    cx.get(base).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

/// The used slots in order.
fn carried(cx: &GameCtx) -> Vec<String> {
    let mut all = keys(cx, "/Inventory");
    all.sort_by_key(|k| k.parse::<u32>().unwrap_or(0));
    all.iter().map(|k| join("/Inventory", k)).collect()
}

/// The material stacks "Max crafting materials" raises.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let stack = |p: String| {
        let (have, cap) = (cx.int(&join(&p, "Amount"))?, cx.int(&join(&p, "Stack"))?);
        Some(super::crafting::Stack { paths: vec![join(&p, "Amount")], name: cx.text(&join(&p, "Item"))?, have, cap, create: vec![] })
    };
    carried(cx).into_iter().filter(|p| cx.flag(&join(p, "Material"))).filter_map(stack).collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, ACCENT, "7 Days to Die", "", |ui| {
        cx.tile(ui, "Level", "/Progression/Level", ACCENT);
        cx.tile(ui, "Skill points", "/Progression/Skill points", ACCENT);
    });
    panel(ui, "Survivor", |ui| {
        for name in [tx("Health"), tx("Stamina"), tx("Food"), tx("Water")] {
            if let Some(most) = cx.num(&join("/Most needs", name)) {
                // cap: 100 plus the level and food bonuses, which the save adds up itself.
                cx.capped_attribute(ui, name, &join("/Needs", name), most, ACCENT);
            }
        }
        ui.weak(trf("The highest level is {0}.", &[&MAX_LEVEL]));
    });
    let needs = short(cx, "/Needs", "/Most needs");
    if act(ui, tr("Fill every need"), tr("Sets health, stamina, food and water to the most they can be right now."), &needs) {
        set_all(cx, needs);
    }
    skills(ui, cx);
    books(ui, cx);
    if cx.get("/Slots").is_some() {
        super::crafting::button(super::Game::SevenDays, ui, cx);
        bags(ui, cx);
    } else {
        panel(ui, "Inventory", |ui| {
            ui.weak(tr("To edit what you carry, open the file from its own Player folder. The names come from itemmappings.nim in the folder above it. Works with versions 1.0 to 2.6."));
        });
    }
}

/// A quick action that does nothing once `list` is empty.
fn act(ui: &Ui, label: &str, tip: &str, list: &[(String, Value)]) -> bool {
    super::quick_action(ui, label, tip, !list.is_empty(), tr("Already done."))
}

fn set_all(cx: &mut GameCtx, list: Vec<(String, Value)>) {
    list.into_iter().for_each(|(p, v)| cx.set(&p, v));
}

/// What is below its highest value under `base`, whose limits are under `most` by the same names.
fn short(cx: &GameCtx, base: &str, most: &str) -> Vec<(String, Value)> {
    keys(cx, base).iter().filter_map(|k| Some((join(base, k), cx.num(&join(base, k))?, cx.num(&join(most, k))?))).filter(|(_, now, most)| now < most).map(|(p, _, most)| (p, (most as i64).into())).collect()
}

fn skills(ui: &mut Ui, cx: &mut GameCtx) {
    let attributes = keys(cx, "/Attributes");
    panel(ui, "Attributes", |ui| {
        columns(ui, 330.0, attributes.len(), |ui, i| {
            // cap: 10 is the highest attribute level.
            cx.capped_attribute(ui, &attributes[i], &join("/Attributes", &attributes[i]), 10.0, ACCENT);
        });
    });
    let groups = keys(cx, "/Perks");
    panel(ui, "Perks", |ui| {
        ui.weak(tr("In the game a perk only works as far as its attribute allows, so raise the attribute too."));
        for g in &groups {
            let (base, most) = (join("/Perks", g), join("/Most perks", g));
            let names = keys(cx, &base);
            ui.add_space(6.0);
            ui.label(RichText::new(tr_any(g)).strong());
            columns(ui, 330.0, names.len(), |ui, i| {
                let top = cx.num(&join(&most, &names[i])).unwrap_or(1.0);
                // cap: 1 to 5, each perk's own (fmt/data/sdtd_skills.tsv).
                cx.capped_attribute(ui, &names[i], &join(&base, &names[i]), top, ACCENT);
            });
        }
    });
    let craft = keys(cx, "/Crafting skills");
    if craft.is_empty() {
        return;
    }
    panel(ui, "Crafting skills", |ui| {
        ui.weak(tr("These go up by 1 for each magazine you read."));
        columns(ui, 330.0, craft.len(), |ui, i| {
            let top = cx.num(&join("/Most crafting skills", &craft[i])).unwrap_or(1.0);
            // cap: 20 to 100, each skill's own (fmt/data/sdtd_skills.tsv).
            cx.capped_attribute(ui, &craft[i], &join("/Crafting skills", &craft[i]), top, ACCENT);
        });
    });
    let low = short(cx, "/Crafting skills", "/Most crafting skills");
    if act(ui, tr("Max every crafting skill"), tr("Sets every crafting skill to its highest level, as if you had read all its magazines."), &low) {
        set_all(cx, low);
    }
}

fn books(ui: &mut Ui, cx: &mut GameCtx) {
    let series = keys(cx, "/Books");
    if series.is_empty() {
        return;
    }
    let volumes = series.iter().map(|s| join("/Books", s)).flat_map(|b| keys(cx, &b).into_iter().map(move |v| join(&b, &v)));
    let unread: Vec<(String, Value)> = volumes.filter(|p| !cx.flag(p) && cx.can_edit(p)).map(|p| (p, Value::Bool(true))).collect();
    panel(ui, "Books", |ui| {
        columns(ui, 330.0, series.len(), |ui, i| {
            let base = join("/Books", &series[i]);
            let volumes = keys(cx, &base);
            let read = volumes.iter().filter(|v| cx.flag(&join(&base, v))).count();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr_any(&series[i])).strong());
                ui.weak(trf("{0} of {1}", &[&read, &volumes.len()]));
            });
            ui.horizontal_wrapped(|ui| {
                for v in &volumes {
                    let p = join(&base, v);
                    let mut on = cx.flag(&p);
                    if ui.add_enabled(cx.can_edit(&p), eframe::egui::Checkbox::new(&mut on, v.as_str())).changed() {
                        cx.set(&p, on.into());
                    }
                }
            });
            ui.add_space(6.0);
        });
        ui.weak(tr("The numbers are the volumes you have read. A series' bonus comes with all seven."));
    });
    if act(ui, tr("Read every book"), tr("Ticks every volume of every book series, which also gives each series' bonus."), &unread) {
        set_all(cx, unread);
    }
}

fn bags(ui: &mut Ui, cx: &mut GameCtx) {
    let all = carried(cx);
    let worn: Vec<(String, Value)> = all.iter().map(|p| join(p, "Wear")).filter(|p| cx.num(p).is_some_and(|w| w > 0.0)).map(|p| (p, 0.into())).collect();
    if act(ui, tr("Repair all gear"), tr("Sets every weapon, tool and armour piece in your toolbelt and backpack to full durability."), &worn) {
        set_all(cx, worn);
    }
    panel(ui, "Inventory", |ui| {
        super::add_to_slots(ui, cx, "sdtd_add");
        for place in [tx("Toolbelt"), tx("Backpack")] {
            let here: Vec<&String> = all.iter().filter(|p| cx.text(&join(p, "Place")).is_some_and(|t| t == place)).collect();
            if here.is_empty() {
                continue;
            }
            let name = |cx: &GameCtx, p: &str| tr_any(&cx.text(&join(p, "Item")).unwrap_or_default()).to_string();
            ui.add_space(6.0);
            ui.label(RichText::new(tr_any(place)).strong());
            let gear: Vec<&&String> = here.iter().filter(|p| cx.get(&join(p, "Quality")).is_some()).collect();
            let rows: Vec<(String, String, f32)> = here.iter().filter(|p| cx.can_edit(&join(p, "Amount"))).map(|p| (name(cx, p), join(p, "Amount"), 80.0)).collect();
            if !gear.is_empty() {
                columns(ui, 330.0, gear.len(), |ui, i| {
                    let label = name(cx, gear[i]);
                    // cap: quality goes from 1 to 6.
                    cx.capped_attribute(ui, &label, &join(gear[i], "Quality"), 6.0, ACCENT);
                });
                ui.weak(tr("The number beside a weapon, tool or armour piece is its quality."));
            }
            if !rows.is_empty() {
                cx.value_grid(ui, ("sdtd_bag", place), &rows);
            }
        }
        ui.weak(tr("Materials, food, medicine and ammo can be added. Gear, mods, schematics and building blocks can't."));
    });
}
