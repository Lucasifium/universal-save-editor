//! Hades and Hades II: what the save has unlocked and can still be given (`/Unlocks`).

use super::dashboards::{join, keys};
use super::{panel, row_columns, GameCtx};
use crate::i18n::{tr, tr_any};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ROOT: &str = "/Unlocks";

/// Every leaf under `path`: ticks turned on, ranks set to their highest.
fn give_all(cx: &mut GameCtx, path: &str) {
    for k in keys(cx, path) {
        let p = join(path, &k);
        match cx.get(&p) {
            Some(Value::Object(_)) => give_all(cx, &p),
            Some(Value::Bool(false)) => cx.set(&p, Value::Bool(true)),
            Some(Value::Number(_)) => {
                if let Some((_, max)) = cx.tree.and_then(|t| t.range(&p)) {
                    cx.set(&p, max);
                }
            }
            _ => {}
        }
    }
}

/// Weapons or familiars side by side: whether each is owned, and its ranks.
fn ranked(ui: &mut Ui, cx: &mut GameCtx, path: &str, color: Color32) {
    let all = keys(cx, path);
    row_columns(ui, 330.0, all.len(), |ui, range, _| {
        for name in &all[range] {
            let base = join(path, name);
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).strong()); // i18n-ok: the game's own name
                cx.chip(ui, "Unlocked", &join(&base, "Unlocked"), color);
            });
            let names_w = (ui.available_width() - 130.0).max(110.0);
            egui::Grid::new(&base).num_columns(2).striped(true).spacing([14.0, 4.0]).max_col_width(names_w).show(ui, |ui| {
                for rank in keys(cx, &base).iter().filter(|k| *k != "Unlocked") {
                    let p = join(&base, rank);
                    cx.label(ui, rank, &p);
                    cx.compact(ui, &p, 56.0);
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
        }
    });
}

fn chips(ui: &mut Ui, cx: &mut GameCtx, path: &str, color: Color32) {
    ui.horizontal_wrapped(|ui| {
        for k in keys(cx, path) {
            cx.chip(ui, &k, &join(path, &k), color);
        }
    });
}

/// The keepsakes this save didn't have when it was opened.
pub(super) fn missing_keepsakes(ui: &mut Ui, cx: &mut GameCtx, color: Color32) {
    let path = join(ROOT, "Keepsakes");
    let missing: Vec<String> = keys(cx, &path).into_iter().filter(|k| cx.can_edit(&join(&path, k))).collect();
    if missing.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Keepsakes you don't have yet")).strong());
    ui.horizontal_wrapped(|ui| {
        for k in missing {
            cx.chip(ui, &k, &join(&path, &k), color);
        }
    });
}

pub(super) fn unlocks(ui: &mut Ui, cx: &mut GameCtx, two: bool, color: Color32) {
    let weapons = join(ROOT, "Weapons");
    if cx.get(&weapons).is_none() {
        return;
    }
    panel(ui, tr("Weapons and aspects"), |ui| {
        if ui.button(tr("Give every weapon and max every aspect")).clicked() {
            give_all(cx, &weapons);
        }
        ui.add_space(6.0);
        ranked(ui, cx, &weapons, color);
        ui.weak(if two {
            tr("Aspects go up to rank 5. What you own can be lowered to rank 1 but not taken away. The fourth aspect of each weapon is a hidden one; its reveal counts as seen.")
        } else {
            tr("Aspects go up to rank 5, and 0 means the aspect is locked. The fourth aspect of each weapon is a hidden one; its reveal counts as seen.")
        });
    });
    let familiars = join(ROOT, "Familiars");
    if cx.get(&familiars).is_some() {
        panel(ui, tr("Familiars and tools"), |ui| {
            if ui.button(tr("Give and max all of these")).clicked() {
                give_all(cx, &familiars);
                give_all(cx, &join(ROOT, "Tools"));
            }
            ui.add_space(6.0);
            ranked(ui, cx, &familiars, color);
            let tools = join(ROOT, "Tools");
            ui.label(RichText::new(tr("Gathering tools")).strong());
            let rows: Vec<(String, String)> = keys(cx, &tools).into_iter().map(|k| (k.clone(), join(&tools, &k))).collect();
            super::fit_rows(ui, cx, "hades_tools", &rows, 56.0, 84.0);
            ui.weak(tr("Bonds go up to rank 3. A tool is 1 when you have it and 2 when it is upgraded."));
        });
    }
    let incantations = join(ROOT, "Incantations");
    if cx.get(&incantations).is_some() {
        panel(ui, tr("Incantations"), |ui| {
            if ui.button(tr("Give all of these")).clicked() {
                give_all(cx, &incantations);
            }
            ui.add_space(4.0);
            egui::ScrollArea::vertical().show_list(ui, "hades_incantations", 560.0, |ui| {
                for group in keys(cx, &incantations) {
                    ui.label(RichText::new(tr_any(&group)).strong());
                    chips(ui, cx, &join(&incantations, &group), color);
                    ui.add_space(6.0);
                }
            });
            ui.weak(tr("Lit incantations are done. The ones that move the story along are left to the Cauldron."));
        });
    }
    let contractor = join(ROOT, "Contractor");
    if cx.get(&contractor).is_some() {
        panel(ui, tr("House Contractor"), |ui| {
            if ui.button(tr("Give all of these")).clicked() {
                give_all(cx, &contractor);
            }
            ui.add_space(4.0);
            chips(ui, cx, &contractor, color);
            ui.weak(tr("Work that changes your escape attempts. A later step brings the ones before it. Decorations and story work are left to the game."));
        });
    }
    let resources = join(ROOT, "Resources");
    if cx.get(&resources).is_some() {
        panel(ui, tr("Add resources"), |ui| {
            let q = super::screens2::filter_box(ui, "hades_add", tr("Type to filter…"));
            let mut rows: Vec<(String, String)> = keys(cx, &resources).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&resources, &k))).collect();
            super::sort_by_name(&mut rows);
            egui::ScrollArea::vertical().show_list(ui, "hades_add_list", 380.0, |ui| super::fit_rows(ui, cx, "hades_add_rows", &rows, 80.0, 84.0));
            ui.weak(tr("Resources you haven't found yet. Set a count and save; they join the others."));
        });
    }
}
