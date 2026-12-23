//! Screen for Dragon Age: Inquisition.

use super::*;

pub fn inquisition(ui: &mut Ui, cx: &mut GameCtx) {
    use crate::fmt::dai::{ADD, INQUISITION, INVENTORY, PARTY};
    let accent = Color32::from_rgb(90, 160, 90);
    let title = cx.text("/Save/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Inquisitor").to_string());
    let mut sub = vec![];
    if let Some(l) = cx.int("/Save/Level (load screen)") {
        sub.push(trf("Level {0}", &[&l]));
    }
    sub.push(tr("Dragon Age: Inquisition").to_string());
    hero(ui, accent, &title, &sub.join("  \u{00B7}  "), |ui| {
        for k in ["Gold", "Power", "Influence"] {
            let p = join(&join("", INQUISITION), k);
            if cx.get(&p).is_some() {
                cx.tile(ui, k, &p, accent);
            }
        }
    });
    let base = join("", INQUISITION);
    let rows: Vec<(String, String)> = keys(cx, &base).into_iter().map(|k| (tr_any(&k).to_string(), join(&base, &k))).collect();
    if !rows.is_empty() {
        panel(ui, "Inquisition", |ui| {
            value_rows(ui, cx, "dai_inq", &rows);
            ui.weak(tr("Influence sets the Inquisition's rank. Perk points come with each rank, so add them here if you raise influence yourself."));
        });
    }
    let base = join("", PARTY);
    let party = keys(cx, &base);
    if !party.is_empty() {
        panel(ui, "Party", |ui| {
            // Two tables side by side where they fit.
            let tables = if ui.available_width() >= 760.0 { 2 } else { 1 };
            ui.horizontal_top(|ui| {
                for (i, part) in party.chunks(party.len().div_ceil(tables)).enumerate() {
                    if i > 0 {
                        ui.add_space(32.0);
                    }
                    egui::Grid::new(("dai_party", i)).striped(true).spacing([if tables == 2 { 16.0 } else { 10.0 }, 4.0]).show(ui, |ui| {
                        ui.strong("");
                        ui.strong(tr("Experience"));
                        ui.strong(tr("Ability points"));
                        ui.end_row();
                        for n in part {
                            let p = join(&base, n);
                            ui.label(tr_any(n));
                            cx.compact(ui, &join(&p, "Experience"), if tables == 2 { 100.0 } else { 72.0 });
                            cx.compact(ui, &join(&p, "Ability points"), if tables == 2 { 80.0 } else { 60.0 });
                            ui.end_row();
                        }
                    });
                }
            });
            ui.weak(tr("Ability points are the ones not spent yet."));
        });
    }
    let base = join("", INVENTORY);
    if !keys(cx, &base).is_empty() {
        panel(ui, "Inventory", |ui| {
            grouped_rows(ui, cx, "dai_items", &base, tr("Type to filter…"));
            crafting::offer(Game::Inquisition, ui, cx);
        });
    }
    let base = join("", ADD);
    if !keys(cx, &base).is_empty() {
        panel(ui, "Add materials", |ui| {
            grouped_rows(ui, cx, "dai_add", &base, tr("Type to filter…"));
            ui.weak(tr("Materials you aren't carrying. Set how many to put in the inventory when you save."));
        });
    }
}
