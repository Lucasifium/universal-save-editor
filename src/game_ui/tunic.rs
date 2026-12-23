//! TUNIC: gear, cards, relics, trophies and the pages of the manual, each with a tick.

use super::{panel, row_columns, GameCtx};
use crate::fmt::tunic_names::{carried, sheet, CARDS, GEAR, LEVELS, RELICS, SHEETS, SLOTS, TROPHIES};
use crate::i18n::{tr, trf};
use eframe::egui::{self, RichText, Ui};
use serde_json::json;

/// cap: the well gives four more places for cards.
const PLACES: i64 = 4;

/// What each upgrade raises, in the order of `LEVELS` and `RELICS`.
fn stats() -> [&'static str; 6] {
    [tr("Attack"), tr("Defence"), tr("Potions"), tr("Health"), tr("Stamina"), tr("Magic")]
}

fn tick(ui: &mut Ui, cx: &mut GameCtx, line: &str, name: &str) {
    let p = format!("/{line}");
    let Some(have) = cx.int(&p) else {
        ui.label("");
        return;
    };
    let was = have > 0;
    let mut on = was;
    let r = ui.add_enabled(cx.can_edit(&p), egui::Checkbox::without_text(&mut on));
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
    if on != was {
        cx.set(&p, json!(i64::from(on)));
    }
}

fn number(ui: &mut Ui, cx: &mut GameCtx, line: &str, name: &str, most: Option<i64>) {
    let p = format!("/{line}");
    let Some(have) = cx.int(&p) else {
        ui.label("");
        return;
    };
    let mut v = have;
    let drag = egui::DragValue::new(&mut v).range(0..=most.unwrap_or(i64::from(i32::MAX))).clamp_existing_to_range(false).speed(0.1);
    let r = ui.add_enabled_ui(cx.can_edit(&p), |ui| crate::widgets::drag_sized(ui, [60.0, ui.spacing().interact_size.y], drag)).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if v != have && !super::only_left(&r, have as f64, v as f64, most.unwrap_or(i64::MAX) as f64, 0) {
        cx.set(&p, json!(v));
    }
}

/// A tick for each `(line, name)`, in as many columns as fit.
fn ticks(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)]) {
    row_columns(ui, 210.0, rows.len(), |ui, range, col| {
        egui::Grid::new((id, col)).num_columns(2).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            for (line, name) in &rows[range] {
                tick(ui, cx, line, name);
                ui.label(name.as_str()); // i18n-ok: a name of the game
                ui.end_row();
            }
        });
    });
}

fn named(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(word, name)| (carried(word), name.to_string())).collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, tr("Gear"), |ui| {
        ticks(ui, cx, "tunic_gear", &named(&GEAR));
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Upgrades")).strong());
        ui.weak(tr("A level is what you get for an offering and money at a shrine. The hero relics come late in the story."));
        egui::Grid::new("tunic_stats").num_columns(3).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
            ui.label("");
            ui.strong(tr("Level"));
            ui.strong(tr("Hero relic"));
            ui.end_row();
            for (i, stat) in stats().into_iter().enumerate() {
                ui.label(stat); // i18n-ok: translated above
                number(ui, cx, &carried(LEVELS[i]), &format!("{stat}, {}", tr("Level")), None);
                tick(ui, cx, &carried(RELICS[i]), &format!("{stat}, {}", tr("Hero relic")));
                ui.end_row();
            }
        });
    });
    panel(ui, tr("Cards"), |ui| {
        ui.horizontal(|ui| {
            cx.label(ui, tr("Extra card slots"), &format!("/{}", carried(SLOTS)));
            number(ui, cx, &carried(SLOTS), tr("Extra card slots"), Some(PLACES));
            ui.weak(format!("/ {PLACES}")); // i18n-ok: a number
        });
        ui.add_space(6.0);
        ticks(ui, cx, "tunic_cards", &named(&CARDS));
    });
    panel(ui, tr("Collection"), |ui| {
        ui.label(RichText::new(tr("Manual pages")).strong());
        let sheets: Vec<(String, String)> = (0..SHEETS).map(|n| (sheet(n), trf("Pages {0} and {1}", &[&(2 * n), &(2 * n + 1)]))).collect();
        ticks(ui, cx, "tunic_pages", &sheets);
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Golden trophies")).strong());
        ticks(ui, cx, "tunic_trophies", &named(&TROPHIES));
    });
}
