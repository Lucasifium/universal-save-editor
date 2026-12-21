//! Nioh 2: the gear panel under the simple screen. Each piece of gear with its level,
//! familiarity and effects (read by `fmt::nioh2`), one tab per kind of gear.

use super::screens2::filter_box;
use super::{panel, tabs, GameCtx};
use crate::i18n::{tr, tr_any, trf};
use crate::tree::esc;
use crate::widgets::ListBox;
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

const GROUPS: [&str; 5] = ["Weapons", "Armour", "Soul cores", "Accessories", "Other gear"];

pub fn gear(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(all)) = cx.get("/Gear").cloned() else { return };
    let groups: Vec<(&str, &serde_json::Map<String, Value>)> =
        GROUPS.iter().filter_map(|g| all.get(*g).and_then(Value::as_object).filter(|m| !m.is_empty()).map(|m| (*g, m))).collect();
    if groups.is_empty() {
        return;
    }
    let n: usize = groups.iter().map(|(_, m)| m.len()).sum();
    panel(ui, &trf("Gear ({0})", &[&n]), |ui| {
        let names: Vec<String> = groups.iter().map(|(g, m)| format!("{} ({})", tr_any(g), m.len())).collect();
        let (group, pieces) = groups[tabs(ui, "nioh2_gear", &names).min(groups.len() - 1)];
        let q = filter_box(ui, "nioh2_gear_q", tr("a name or an effect"));
        let mut rows: Vec<(&String, &Value)> = pieces
            .iter()
            .filter(|(name, p)| {
                q.is_empty()
                    || name.to_lowercase().contains(&q)
                    || p["Effects"].as_object().is_some_and(|e| e.keys().any(|e| e.to_lowercase().contains(&q)))
            })
            .collect();
        rows.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        if rows.is_empty() {
            ui.weak(tr("Nothing here."));
        } else {
            egui::ScrollArea::both().show_list(ui, "nioh2_gear_list", 360.0, |ui| {
                egui::Grid::new("nioh2_gear_grid").num_columns(4).spacing([16.0, 4.0]).striped(true).show(ui, |ui| {
                    for h in [tr("Name"), tr("Level"), tr("Familiarity"), tr("Effects")] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (name, p) in rows {
                        let at = format!("/Gear/{}/{}", esc(group), esc(name));
                        // Each cell starts at the top, level with the piece's first effect.
                        ui.vertical(|ui| ui.add(egui::Label::new(name.as_str()).extend())); // i18n-ok: a name from the game
                        ui.vertical(|ui| ui.horizontal(|ui| cx.cell(ui, &format!("{at}/Level"), 60.0)));
                        ui.vertical(|ui| {
                            if p.get("Familiarity").is_some() {
                                ui.horizontal(|ui| cx.cell(ui, &format!("{at}/Familiarity"), 60.0));
                            }
                        });
                        ui.vertical(|ui| {
                            for (effect, value) in p["Effects"].as_object().into_iter().flatten() {
                                ui.horizontal(|ui| {
                                    let p = format!("{at}/Effects/{}", esc(effect));
                                    if cx.can_edit(&p) {
                                        cx.cell(ui, &p, 60.0);
                                        ui.label(effect.as_str()); // i18n-ok: a name from the game
                                    } else if value.as_u64().is_some_and(|v| (1..100_000).contains(&v)) {
                                        ui.label(format!("{effect} ({value})")); // i18n-ok: a name from the game
                                    } else {
                                        ui.label(effect.as_str()); // i18n-ok: a name from the game
                                    }
                                });
                            }
                        });
                        ui.end_row();
                    }
                });
            });
        }
        ui.weak(tr("How much familiarity a piece can reach depends on its rarity. An effect's number is the value the save keeps, which isn't always the number the game shows. Effects without a number box can't be changed."));
    });
}
