//! Kenshi: the faction's cats, relations and research (`quick.save`), and one squad's members
//! with their stats, health and bags (a `.platoon` file). See `fmt::kenshi`.

use super::crafting::Stack;
use super::{columns, fact, hero, panel, Game, GameCtx};
use crate::fmt::kenshi::{left_over, subjects, Subject};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(170, 130, 80);

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises the building materials, plates, ores, fabrics, components, crops and other crafting materials this squad carries to a full stack each. Many of them stack only in trader's, wooden and animal backpacks. Food, medicine, books and gear are left alone.");

/// The subjects' groups, as the research bench lists them.
const GROUPS: &[&str] = &[tx("Core"), tx("Industry"), tx("Farming"), tx("Crafting"), tx("Smithing"), tx("Electrics"), tx("Defence"), tx("Training")];

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, ACCENT, "Kenshi", "Your faction", |ui| {
        cx.tile(ui, "Cats", "/Player/Money (cats)", ACCENT);
    });
    ui.weak(tr("Each squad's characters (attributes, skills, health) are in the save's platoon folder: open the file named after your faction, such as platoon\\Nameless_0.platoon, for its Squad screen."));
    relations(ui, cx);
    research(ui, cx);
}

fn relations(ui: &mut Ui, cx: &mut GameCtx) {
    let groups: Vec<(&str, Vec<String>)> = [tx("Met"), tx("Not met yet")].into_iter().map(|g| (g, keys(cx, &join("/Relations", g)))).filter(|g| !g.1.is_empty()).collect();
    if groups.is_empty() {
        return;
    }
    let low: Vec<String> = keys(cx, "/Relations/Met").iter().map(|k| join("/Relations/Met", k)).filter(|p| cx.num(p).is_some_and(|v| v < 100.0)).collect();
    if super::quick_action(ui, tr("Make friends with everyone you've met"), tr("Sets the relation with every faction you have met to 100, bandits included."), !low.is_empty(), tr("Already done.")) {
        low.iter().for_each(|p| cx.set(p, 100.0.into()));
    }
    panel(ui, "Relations", |ui| {
        ui.weak(tr("How each faction feels about yours, from \u{2212}100 (at war) to 100 (allies)."));
        for (group, names) in &groups {
            ui.add_space(6.0);
            ui.label(RichText::new(tr_any(group)).strong());
            let base = join("/Relations", group);
            let rows: Vec<(&str, String, f32)> = names.iter().map(|n| (tr_any(n), join(&base, n), 90.0)).collect();
            cx.value_grid(ui, ("kenshi_relations", *group), &rows);
        }
    });
}

fn research(ui: &mut Ui, cx: &mut GameCtx) {
    let path = |s: &Subject| format!("/Research/{}/{}", pointer_escape(s.group), pointer_escape(s.name));
    let all: Vec<(&Subject, String)> = subjects().iter().map(|s| (s, path(s))).filter(|(_, p)| cx.get(p).is_some()).collect();
    if all.is_empty() {
        return;
    }
    let left: Vec<&String> = all.iter().map(|(_, p)| p).filter(|p| !cx.flag(p)).collect();
    if super::quick_action(ui, tr("Learn all research"), tr("Learns everything the research bench can teach. Weapon and armour blueprints are still bought or found."), !left.is_empty(), tr("Already done.")) {
        left.iter().for_each(|p| cx.set(p, true.into()));
    }
    panel(ui, "Research", |ui| {
        ui.weak(tr("Tick what to learn. What a subject builds on is learned with it, and nothing is used up."));
        for g in GROUPS {
            let list: Vec<&(&Subject, String)> = all.iter().filter(|(s, _)| s.group == *g).collect();
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr_any(g)).strong());
                let known = list.iter().filter(|(_, p)| cx.flag(p)).count();
                ui.weak(trf("{0} of {1}", &[&known, &list.len()]));
            });
            columns(ui, 250.0, list.len(), |ui, i| {
                let (s, p) = list[i];
                let mut on = cx.flag(p);
                let r = ui.add_enabled(cx.can_edit(p), egui::Checkbox::new(&mut on, tr_any(s.name)));
                if r.on_hover_text(trf("Tech level {0}", &[&s.level])).changed() {
                    cx.set(p, on.into());
                    if on {
                        s.before().into_iter().map(path).filter(|p| cx.can_edit(p)).collect::<Vec<String>>().iter().for_each(|p| cx.set(p, true.into()));
                    } else {
                        // What builds on it can't stay learned without it.
                        let after = all.iter().filter(|(a, _)| a.before().iter().any(|b| b.name == s.name)).map(|a| &a.1);
                        after.for_each(|p| {
                            if cx.can_edit(p) {
                                cx.set(p, false.into());
                            }
                        });
                    }
                }
            });
        }
    });
}

fn keys(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

/// Every attribute and skill of one member to 100 (the game's own cap).
fn max_stats(cx: &mut GameCtx, base: &str) -> usize {
    let mut n = 0;
    for group in ["Attributes", "Skills"] {
        let g = join(base, group);
        for k in keys(cx, &g) {
            let p = join(&g, &k);
            if cx.can_edit(&p) && cx.num(&p).is_some_and(|v| v < 100.0) {
                cx.set(&p, Value::from(100.0));
                n += 1;
            }
        }
    }
    n
}

pub fn squad(ui: &mut Ui, cx: &mut GameCtx) {
    let members = keys(cx, "/Members");
    let player = cx.flag("/Squad/Player's squad");
    let sub = if player { "Your squad" } else { "A squad of another faction" };
    hero(ui, ACCENT, "Kenshi", sub, |ui| {
        fact(ui, "Members", &members.len().to_string(), ACCENT);
        if super::quick_button(ui, tr("Max everyone's stats"), tr("Every attribute and skill of every member in this file to 100, the most the game allows.")) {
            for m in &members {
                max_stats(cx, &join("/Members", m));
            }
        }
    });
    if members.is_empty() {
        return;
    }
    super::crafting::button(Game::KenshiSquad, ui, cx);
    let t = super::name_tabs(ui, "kenshi_squad", &members);
    let base = join("/Members", &members[t]);
    let mut line = vec![];
    if cx.flag(&join(&base, "Squad leader")) {
        line.push(tr("Squad leader"));
    }
    if !cx.flag(&join(&base, "Player's")) {
        line.push(tr("Not in your faction"));
    }
    if !line.is_empty() {
        ui.weak(line.join("  \u{00B7}  "));
    }
    let attrs = join(&base, "Attributes");
    let skills = join(&base, "Skills");
    columns(ui, 360.0, 2, |ui, i| {
        if i == 0 {
            panel(ui, "Attributes", |ui| {
                for k in keys(cx, &attrs) {
                    // cap: Kenshi stats stop at 100
                    cx.capped_attribute(ui, &k, &join(&attrs, &k), 100.0, ACCENT);
                }
                if ui.button(tr("Max this character")).on_hover_text(tr("Every attribute and skill to 100.")).clicked() {
                    max_stats(cx, &base);
                }
            });
            health(ui, cx, &base);
        } else {
            panel(ui, "Skills", |ui| {
                for k in keys(cx, &skills) {
                    // cap: Kenshi stats stop at 100
                    cx.capped_attribute(ui, &k, &join(&skills, &k), 100.0, ACCENT);
                }
                ui.weak(tr("0\u{2013}100. Skills never trained sit a little below zero; the game levels them up from there."));
            });
        }
    });
    bags(ui, cx, &base);
}

/// The rows of a member's bags in order.
fn carried(cx: &GameCtx, base: &str) -> Vec<String> {
    let bag = join(base, "Bag");
    let mut all = keys(cx, &bag);
    all.sort_by_key(|k| k.parse::<u32>().unwrap_or(0));
    all.iter().map(|k| join(&bag, k)).collect()
}

/// The material stacks "Max crafting materials" raises, for the whole squad.
pub fn material_stacks(cx: &GameCtx) -> Vec<Stack> {
    let rows = keys(cx, "/Members").into_iter().flat_map(|m| carried(cx, &join("/Members", &m)));
    let stack = |p: String| {
        let (have, cap) = (cx.int(&join(&p, "Amount"))?, cx.int(&join(&p, "Stack"))?);
        Some(Stack { paths: vec![join(&p, "Amount")], name: cx.text(&join(&p, "Item"))?, have, cap, create: vec![] })
    };
    rows.filter(|p| cx.flag(&join(p, "Material"))).filter_map(stack).collect()
}

fn bags(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let all = carried(cx, base);
    let pack = join(base, "Backpack");
    if all.is_empty() && cx.get(&pack).is_none() {
        return;
    }
    panel(ui, "Items", |ui| {
        for place in [tx("Worn"), tx("Inventory"), tx("Backpack")] {
            let mut here: Vec<&String> = all.iter().filter(|p| cx.text(&join(p, "Place")).is_some_and(|t| t == place)).collect();
            if place == "Worn" {
                // The backpack has its own heading below.
                here.retain(|p| cx.get(&pack).is_none() || cx.get(&join(p, "Item")) != cx.get(&join(&pack, "Name")));
            }
            let packed = place == "Backpack" && cx.get(&pack).is_some();
            if here.is_empty() && !packed {
                continue;
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr_any(place)).strong());
                if let Some(name) = cx.text(&join(&pack, "Name")).filter(|_| packed) {
                    ui.weak(tr_any(&name));
                }
            });
            columns(ui, 300.0, here.len(), |ui, i| item(ui, cx, here[i]));
            if packed {
                add(ui, cx, base);
            }
        }
        if cx.get(&join(base, "New items")).is_some() {
            ui.weak(tr("New gear comes in the best grade a smith can make. Put it on in the game."));
        } else if cx.get(&pack).is_none() {
            ui.weak(tr("New items go into a backpack. This character isn't wearing one."));
        }
    });
}

/// One carried item: its name, then what can be changed about it.
fn item(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    let name = cx.text(&join(p, "Item")).unwrap_or_default();
    let name = tr_any(&name);
    let (amount, out) = (join(p, "Amount"), join(p, "Take out"));
    let fixed = cx.int(&amount).filter(|n| *n > 1 && !cx.can_edit(&amount));
    ui.add(egui::Label::new(fixed.map_or_else(|| name.to_string(), |n| format!("{name} \u{00D7}{n}"))).truncate());
    ui.horizontal(|ui| {
        // Rows line up even beside something that can't be changed.
        ui.set_min_height(ui.spacing().interact_size.y);
        for (key, width) in [("Amount", 60.0), ("Grade", 150.0), ("Uses", 60.0)] {
            let at = join(p, key);
            if cx.can_edit(&at) {
                if key == "Uses" {
                    ui.weak(tr("Uses"));
                }
                cx.editor_named(ui, &at, width, name);
            } else if key == "Grade" {
                if let Some(grade) = cx.text(&at) {
                    ui.weak(tr_any(&grade));
                }
            }
        }
        if cx.can_edit(&out) {
            let mut on = cx.flag(&out);
            if ui.checkbox(&mut on, tr("Take out")).changed() {
                cx.set(&out, on.into());
            }
        }
    });
    ui.add_space(4.0);
}

/// Puts new items into the worn backpack, as long as there is room for them.
fn add(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let rows = join(base, "New items");
    let mut slots: Vec<String> = keys(cx, &rows);
    slots.sort_by_key(|k| k.parse::<u32>().unwrap_or(0));
    let (open, used): (Vec<String>, Vec<String>) = slots.into_iter().partition(|k| cx.text(&join(&rows, k)).is_some_and(|t| t == "Empty"));
    let Some(first) = open.first().or(used.first()) else { return };
    let names = cx.tree.and_then(|t| t.choices(&join(&rows, first))).unwrap_or_default();
    let key = egui::Id::new("kenshi_add");
    let picked = ui.data(|d| d.get_temp::<String>(key)).or_else(|| names.iter().find(|n| *n == "Building Material").cloned()).unwrap_or_default();
    // Whether it still fits with everything picked so far.
    let mut then = cx.get(base).cloned().unwrap_or_default();
    if let Some(row) = then.get_mut("New items").and_then(|m| m.get_mut(first.as_str())) {
        *row = picked.clone().into();
    }
    let room = left_over(&then).is_empty();
    ui.horizontal_wrapped(|ui| {
        if let Some(Value::String(v)) = crate::widgets::choice_editor_named(ui, "kenshi_add", &picked, names.get(1..).unwrap_or_default(), 240.0, tr("Item")) {
            ui.data_mut(|d| d.insert_temp(key, v));
        }
        let why = if open.is_empty() { tr("Save first, then add more.") } else { tr("There is no room for it in the backpack.") };
        if ui.add_enabled(room && !open.is_empty(), egui::Button::new(tr("Put in backpack"))).on_disabled_hover_text(why).clicked() {
            cx.set(&join(&rows, first), picked.clone().into());
        }
    });
    if used.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Added")).strong());
    for k in &used {
        let p = join(&rows, k);
        ui.horizontal(|ui| {
            if ui.small_button("\u{00D7}").on_hover_text(tr("Remove")).clicked() {
                cx.set(&p, "Empty".into());
            }
            ui.label(tr_any(&cx.text(&p).unwrap_or_default()));
        });
    }
    if let Some(name) = cx.get(base).map(left_over).and_then(|l| l.first().copied()) {
        ui.colored_label(ui.visuals().warn_fg_color, trf("There is no room left for {0} in the backpack.", &[&tr_any(name)]));
    }
}

fn health(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let hp = join(base, "Health");
    let parts = keys(cx, &hp);
    if parts.is_empty() {
        return;
    }
    let limbs = join(base, "Limbs");
    panel(ui, "Health", |ui| {
        egui::Grid::new(("kenshi_hp", base)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            for p in &parts {
                cx.grid_row(ui, p, &join(&hp, p), 90.0);
            }
            let cond = join(base, "Condition");
            for k in keys(cx, &cond) {
                cx.grid_row(ui, &k, &join(&cond, &k), 90.0);
            }
        });
        ui.horizontal_wrapped(|ui| {
            let status = join(base, "Status");
            for k in keys(cx, &status) {
                cx.chip(ui, &k, &join(&status, &k), Color32::from_rgb(190, 70, 60));
            }
        });
        // A part's most health comes from the race in the game's data, not from the save, so
        // there is no "full health" to fill up to here: parts are typed in.
        let tip = tr("Clears dead, unconscious, coma and incapacitated and ends bleeding. Raise any part below zero above it too, or the character falls again.");
        if ui.button(tr("Revive")).on_hover_text(tip).clicked() {
            let bleed = join(&join(base, "Condition"), "Bleeding");
            if cx.num(&bleed).is_some_and(|v| v > 0.0) {
                cx.set(&bleed, Value::from(0.0));
            }
            let status = join(base, "Status");
            for k in keys(cx, &status) {
                if cx.flag(&join(&status, &k)) {
                    cx.set(&join(&status, &k), Value::Bool(false));
                }
            }
        }
        ui.weak(tr("Each part's health. The game keeps the most a part can have in its race data, not in the save, so it isn't shown here; healthy humans have the same value on every part."));
        let limb_names = keys(cx, &limbs);
        if !limb_names.is_empty() {
            ui.add_space(6.0);
            egui::Grid::new(("kenshi_limbs", base)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for l in &limb_names {
                    cx.grid_row(ui, l, &join(&limbs, l), 110.0);
                }
            });
            ui.weak(tr("A lost limb also needs its health above zero to come back. Robotic limbs are read from very few saves."));
        }
    });
}

