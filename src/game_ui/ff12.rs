//! Final Fantasy XII The Zodiac Age: each character's licenses and gambits, and the magicks,
//! technicks and gambits the party owns, drawn below the screen in `simple/specs.rs`.

use super::screens2::filter_box;
use super::{panel, quick_button, row_columns, tabs, GameCtx};
use crate::fmt::ff12::PARTY;
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use crate::theme;
use crate::widgets::{checkbox, ListBox};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;
use crate::widgets::ScrollLock;

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let names: Vec<String> = PARTY.iter().map(|n| n.to_string()).collect();
    panel(ui, &tr("Licenses"), |ui| {
        let who = PARTY[tabs(ui, "ff12_license_who", &names).min(PARTY.len() - 1)];
        ticks(ui, cx, &format!("/Characters/{who}/Licenses"), &crate::i18n::labelled(tr("Unlock all licenses"), who));
        if cx.get("/Characters/Vaan/Second job").is_some() {
            ui.weak(tr("Quickenings, Espers and the second license board are shown only. Pick a second job under Jobs and gear to open the second board."));
        } else {
            ui.weak(tr("Quickenings and Espers are shown only."));
        }
    });
    panel(ui, &tr("Gambit setup"), |ui| {
        let who = PARTY[tabs(ui, "ff12_gambit_who", &names).min(PARTY.len() - 1)];
        setup(ui, cx, &format!("/Characters/{who}/Gambits"));
        ui.weak(tr("The party gets any gambit, magick or technick you pick here. The character still needs the license to use it."));
    });
    for (title, all) in [("Magicks", tr("Unlock all magicks")), ("Technicks", tr("Unlock all technicks")), ("Gambits", tr("Unlock all gambits"))] {
        panel(ui, crate::i18n::tr_any(title), |ui| {
            ticks(ui, cx, &format!("/{title}"), all);
        });
    }
}

/// A box per entry of a map of true/false values, A to Z, and a button that ticks them all.
pub(super) fn ticks(ui: &mut Ui, cx: &mut GameCtx, base: &str, all: &str) {
    let Some(Value::Object(m)) = cx.get(base) else { return };
    let mut rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{base}/{}", pointer_escape(k)))).collect();
    rows.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
    let missing: Vec<&String> = rows.iter().map(|r| &r.1).filter(|p| !cx.flag(p) && cx.can_edit(p)).collect();
    if !missing.is_empty() && quick_button(ui, all, "") {
        for p in missing {
            cx.set(p, Value::Bool(true));
        }
    }
    let q = filter_box(ui, &format!("ff12_q{base}"), tr("Type to filter…"));
    rows.retain(|r| q.is_empty() || r.0.to_lowercase().contains(&q));
    egui::ScrollArea::vertical().show_list(ui, ("ff12_ticks", base), 420.0, |ui| {
        row_columns(ui, 260.0, rows.len(), |ui, range, _| {
            for (name, p) in &rows[range] {
                let mut on = cx.flag(p);
                let text = if cx.modified(p) { RichText::new(name).color(theme::fg(ui, theme::MODIFIED)) } else { RichText::new(name) };
                if ui.add_enabled_ui(cx.can_edit(p), |ui| checkbox(ui, &mut on, text)).inner.changed() {
                    cx.set(p, Value::Bool(on));
                }
            }
        });
    });
}

/// The twelve gambit rows of one character, in the order the game tries them.
fn setup(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let Some(Value::Object(m)) = cx.get(base) else { return };
    let rows: Vec<String> = m.keys().cloned().collect();
    egui::ScrollArea::horizontal().id_salt(("ff12_gambits", base)).show_wide(ui, |ui| {
        egui::Grid::new(("ff12_gambit_grid", base)).num_columns(4).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
            for h in ["", tr("On"), tr("Condition"), tr("Action")] {
                ui.strong(h); // i18n-ok: translated above
            }
            ui.end_row();
            for r in &rows {
                ui.label(r.trim_start_matches('0')); // i18n-ok: a number
                let p = format!("{base}/{r}/On");
                let mut on = cx.flag(&p);
                if ui.add_enabled_ui(cx.can_edit(&p), |ui| crate::widgets::named(checkbox(ui, &mut on, ""), egui::WidgetType::Checkbox, tr("On"))).inner.changed() {
                    cx.set(&p, Value::Bool(on));
                }
                cx.compact(ui, &format!("{base}/{r}/Condition"), 260.0);
                cx.compact(ui, &format!("{base}/{r}/Action"), 200.0);
                ui.end_row();
            }
        });
    });
}
