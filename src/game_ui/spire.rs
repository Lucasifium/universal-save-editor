//! Slay the Spire: the run in progress (`IRONCLAD.autosave` and the other characters').

use crate::fmt::spire_ids::{can_upgrade, CARDS, EMPTY_POTION, POTIONS, RELICS};
use super::{columns, hero, meter, panel, words, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, Ui};
use serde_json::{json, Value};

/// A relic without a counter keeps -1.
const NO_COUNTER: i64 = -1;

fn name_of(names: &[(&str, &str)], id: &str) -> String {
    names.iter().find(|n| n.0 == id).map_or_else(|| id.to_string(), |n| n.1.to_string())
}

/// A drop-down of names showing what `current` is; the id picked.
fn pick(ui: &mut Ui, id: &str, names: &[(&str, &str)], current: &str, width: f32, spoken: &str) -> Option<String> {
    let list: Vec<String> = names.iter().map(|n| n.1.to_string()).collect();
    let v = widgets::choice_editor_named(ui, id, current, &list, width, spoken)?;
    names.iter().find(|n| Some(n.1) == v.as_str()).map(|n| n.0.to_string())
}

/// The relic list and its counters after a relic is taken out, swapped or added.
fn relics_changed(cx: &mut GameCtx, relics: Vec<Value>, counters: impl FnOnce(&mut Vec<Value>)) {
    if let Some(Value::Array(mut c)) = cx.get("/relic_counters").cloned() {
        counters(&mut c);
        cx.set("/relic_counters", Value::Array(c));
    }
    cx.set("/relics", Value::Array(relics));
}

fn deck(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Array(cards)) = cx.get("/cards").cloned() else { return };
    panel(ui, "Deck", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("Cards: {0}", &[&cards.len()]));
            if let Some(id) = pick(ui, "sts_add_card", CARDS, tr("Add a card\u{2026}"), 200.0, tr("Add a card")) {
                let mut more = cards.clone();
                more.push(json!({"id": id, "misc": 0, "upgrades": 0}));
                cx.set("/cards", Value::Array(more));
            }
            let plain = |c: &Value| c.get("upgrades").and_then(Value::as_i64) == Some(0) && c.get("id").and_then(Value::as_str).is_some_and(can_upgrade);
            let n = cards.iter().filter(|c| plain(c)).count();
            if super::quick_action(ui, tr("Upgrade the whole deck"), tr("Upgrades every card that isn't upgraded yet. Curses and statuses stay as they are."), n > 0, tr("Every card is already upgraded.")) {
                let mut all = cards.clone();
                for c in all.iter_mut().filter(|c| plain(c)) {
                    c["upgrades"] = json!(1);
                }
                cx.set("/cards", Value::Array(all));
            }
        });
        let out = egui::ScrollArea::both().show_list(ui, "sts_deck", 420.0, |ui| {
            egui::Grid::new("sts_deck_grid").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, "sts_deck", [tr("Card"), tr("Upgrades"), ""]);
                for (n, c) in cards.iter().enumerate() {
                    let id = c.get("id").and_then(Value::as_str).unwrap_or_default();
                    let name = name_of(CARDS, id);
                    if let Some(new) = pick(ui, &format!("sts_card{n}"), CARDS, &name, 200.0, tr("Card")) {
                        let mut all = cards.clone();
                        // Another card starts from its own values.
                        all[n] = json!({"id": new, "misc": 0, "upgrades": i64::from(can_upgrade(&new) && c.get("upgrades").and_then(Value::as_i64) > Some(0))});
                        cx.set("/cards", Value::Array(all));
                    }
                    let up = format!("/cards/{n}/upgrades");
                    if can_upgrade(id) || cx.int(&up) != Some(0) {
                        ui.horizontal(|ui| cx.editor_named(ui, &up, 44.0, &format!("{name}, {}", tr("Upgrades"))));
                    } else {
                        ui.weak("\u{2013}");
                    }
                    if widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[&name]), tr("Remove")).clicked() {
                        let mut left = cards.clone();
                        left.remove(n);
                        cx.set("/cards", Value::Array(left));
                    }
                    ui.end_row();
                }
            });
        });
        widgets::sticky_headers(ui, "sts_deck", out.inner_rect);
        ui.weak(tr("Most cards take one upgrade. Searing Blow can be upgraded any number of times."));
    });
}

fn relics(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Array(owned)) = cx.get("/relics").cloned() else { return };
    let has = |id: &str| owned.iter().any(|r| r.as_str() == Some(id));
    let free: Vec<(&str, &str)> = RELICS.iter().copied().filter(|r| !has(r.0)).collect();
    panel(ui, "Relics", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("Relics: {0}", &[&owned.len()]));
            if let Some(id) = pick(ui, "sts_add_relic", &free, tr("Add a relic\u{2026}"), 200.0, tr("Add a relic")) {
                let mut more = owned.clone();
                more.push(json!(id));
                relics_changed(cx, more, |c| c.push(json!(NO_COUNTER)));
            }
        });
        let out = egui::ScrollArea::both().show_list(ui, "sts_relics", 420.0, |ui| {
            egui::Grid::new("sts_relic_grid").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, "sts_relics", [tr("Relic"), tr("Counter"), ""]);
                for (n, r) in owned.iter().enumerate() {
                    let name = name_of(RELICS, r.as_str().unwrap_or_default());
                    if let Some(new) = pick(ui, &format!("sts_relic{n}"), &free, &name, 200.0, tr("Relic")) {
                        let mut all = owned.clone();
                        all[n] = json!(new);
                        relics_changed(cx, all, |c| {
                            if let Some(c) = c.get_mut(n) {
                                *c = json!(NO_COUNTER);
                            }
                        });
                    }
                    let counter = format!("/relic_counters/{n}");
                    if cx.int(&counter).is_some_and(|c| c >= 0) {
                        ui.horizontal(|ui| cx.editor_named(ui, &counter, 56.0, &format!("{name}, {}", tr("Counter"))));
                    } else {
                        ui.weak("\u{2013}");
                    }
                    if widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[&name]), tr("Remove")).clicked() {
                        let mut left = owned.clone();
                        left.remove(n);
                        relics_changed(cx, left, |c| {
                            if n < c.len() {
                                c.remove(n);
                            }
                        });
                    }
                    ui.end_row();
                }
            });
        });
        widgets::sticky_headers(ui, "sts_relics", out.inner_rect);
        ui.weak(tr("What a relic gives when you pick it up (max HP, gold, extra energy) isn't added with it. Set those yourself on the other tabs."));
    });
}

fn potions(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Array(held)) = cx.get("/potions").cloned() else { return };
    let mut list = vec![EMPTY_POTION];
    list.extend(POTIONS);
    panel(ui, "Potions", |ui| {
        cx.row_fixed(ui, "Potion slots", "/potion_slots", 130.0, 60.0);
        // The game keeps one entry per slot; a save with more slots than entries gets the rest here.
        let slots = cx.int("/potion_slots").unwrap_or(0).clamp(0, 20) as usize;
        super::row_columns(ui, 360.0, held.len().max(slots), |ui, range, _| {
            for n in range {
                let id = held.get(n).and_then(Value::as_str).unwrap_or(EMPTY_POTION.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(130.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_width(130.0);
                        ui.label(trf("Inventory slot {0}", &[&(n + 1)]));
                    });
                    if let Some(new) = pick(ui, &format!("sts_potion{n}"), &list, &(if id == EMPTY_POTION.0 { tr("Empty slot").to_string() } else { name_of(&list, id) }), 200.0, &trf("Inventory slot {0}", &[&(n + 1)])) {
                        let mut all = held.clone();
                        all.resize(all.len().max(n + 1), json!(EMPTY_POTION.0));
                        all[n] = json!(new);
                        cx.set("/potions", Value::Array(all));
                    }
                });
            }
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 90, 60);
    let who = cx.text("/name").map(|n| words(&n.to_lowercase())).unwrap_or_else(|| "Run".into());
    let mut sub = vec![];
    if let Some(a) = cx.int("/act_num") {
        sub.push(trf("Act {0}", &[&a]));
    }
    if let Some(f) = cx.int("/floor_num") {
        sub.push(trf("Floor {0}", &[&f]));
    }
    if let Some(a) = cx.int("/ascension_level").filter(|&a| a > 0) {
        sub.push(trf("Ascension {0}", &[&a]));
    }
    hero(ui, accent, &who, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gold", "/gold", accent);
        cx.tile(ui, "HP", "/current_health", accent);
        cx.tile(ui, "Max HP", "/max_health", accent);
    });
    if let (Some(h), Some(m)) = (cx.num("/current_health"), cx.num("/max_health")) {
        meter(ui, "HP", h, m, Color32::from_rgb(200, 60, 60));
        ui.add_space(8.0);
    }
    deck(ui, cx);
    relics(ui, cx);
    potions(ui, cx);
    let mut flags = vec![("Emerald key", "/has_emerald_key"), ("Ruby key", "/has_ruby_key"), ("Sapphire key", "/has_sapphire_key"), ("Ascension mode", "/is_ascension_mode"), ("Final act", "/is_final_act_on")];
    flags.retain(|f| cx.get(f.1).is_some());
    if flags.is_empty() && cx.get("/ascension_level").is_none() {
        return;
    }
    panel(ui, "Run settings", |ui| {
        let groups: [&[(&str, &str)]; 2] = [
            &[("Ascension level", "ascension_level"), ("Floor", "floor_num"), ("Act", "act_num"), ("Shop card removal cost", "purgeCost")],
            &[("Energy each turn", "red"), ("Cards drawn each turn", "hand_size"), ("Orb slots", "max_orbs")],
        ];
        columns(ui, 300.0, groups.len(), |ui, i| {
            super::row_grid(ui, ("sts_run", i), [14.0, 4.0], 80.0).show(ui, |ui| {
                for (label, k) in groups[i] {
                    if cx.get(&format!("/{k}")).is_some() {
                        cx.grid_row(ui, label, &format!("/{k}"), 80.0);
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (label, p) in &flags {
                cx.chip(ui, label, p, accent);
            }
        });
        ui.weak(tr("The three keys unlock the Heart; Final act lets the run go on to Act 4."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_and_name_is_listed_once() {
        for list in [CARDS, RELICS, POTIONS] {
            let mut ids: Vec<_> = list.iter().map(|n| n.0).collect();
            let mut names: Vec<_> = list.iter().map(|n| n.1).collect();
            ids.sort_unstable();
            names.sort_unstable();
            assert!(ids.windows(2).all(|w| w[0] != w[1]) && names.windows(2).all(|w| w[0] != w[1]));
        }
        assert_eq!(name_of(CARDS, "Venomology"), "Alchemize");
        assert!(CARDS.iter().any(|c| c.0 == "Burn") && !can_upgrade("Burn") && can_upgrade("Bash"));
    }
}
