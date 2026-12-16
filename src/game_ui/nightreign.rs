//! Elden Ring Nightreign: each character's relics, with their effects and curses.

use super::{inset_fill, panel, select, selection, tabs, GameCtx};
use crate::fmt::nightreign::{COLOURS, FX_KEYS};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

/// The slot names, as the screen shows them (in `FX_KEYS` order).
const SLOT_LABELS: [&str; 6] = [tx("Effect 1"), tx("Effect 2"), tx("Effect 3"), tx("Curse 1"), tx("Curse 2"), tx("Curse 3")];
/// The colour names, as the screen shows them (in `COLOURS` order).
const COLOUR_LABELS: [&str; 5] = [tx("Red"), tx("Blue"), tx("Yellow"), tx("Green"), tx("White")];

/// What the game's relic colours look like.
fn swatch(colour: &str) -> Color32 {
    match colour {
        "Red" => Color32::from_rgb(196, 64, 52),
        "Blue" => Color32::from_rgb(66, 116, 204),
        "Yellow" => Color32::from_rgb(214, 172, 48),
        "Green" => Color32::from_rgb(78, 160, 86),
        _ => Color32::from_rgb(200, 200, 200),
    }
}

/// The relics of every character, with a search; a picked relic's effects and curses can be
/// changed to ones the game makes on it.
pub fn relics(ui: &mut Ui, cx: &mut GameCtx) {
    let chars: Vec<(usize, String, usize)> = match cx.get("/Characters") {
        Some(Value::Array(a)) => a
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let n = c.get("Relic list").and_then(Value::as_array).map_or(0, Vec::len);
                (n > 0).then(|| (i, c.get("Name").and_then(Value::as_str).unwrap_or_default().to_string(), n))
            })
            .collect(),
        _ => vec![],
    };
    if chars.is_empty() {
        return;
    }
    let accent = Color32::from_rgb(120, 110, 200);
    panel(ui, "Relics", |ui| {
        let names: Vec<String> = chars.iter().map(|(_, n, k)| format!("{n} ({k})")).collect();
        let t = if chars.len() > 1 { tabs(ui, "nr_relic_char", &names) } else { 0 };
        let (ci, _, _) = chars[t];
        let base = format!("/Characters/{ci}/Relic list");
        let sid = egui::Id::new("nr_relic_search");
        let mut query: String = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(tr("Search relics and effects:"));
            ui.add(egui::TextEdit::singleline(&mut query).hint_text(tr("e.g. Improved Sorceries")).desired_width(240.0));
            if !query.is_empty() && crate::widgets::small_button(ui, tr("Clear")).clicked() {
                query.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(sid, query.clone()));
        let q = query.trim().to_lowercase();
        let list: Vec<Value> = cx.get(&base).and_then(Value::as_array).cloned().unwrap_or_default();
        let text = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let shown: Vec<usize> = (0..list.len())
            .filter(|&n| q.is_empty() || std::iter::once("Relic").chain(FX_KEYS).any(|k| text(&list[n], k).to_lowercase().contains(&q)))
            .collect();
        let id = format!("nr_relic_{ci}");
        let sel = selection(ui, &id);
        let row_h = ui.spacing().interact_size.y + 4.0;
        egui::ScrollArea::vertical().show_list(ui, ("nr_relics", ci), 320.0, |ui| {
            ui.set_width(ui.available_width());
            for &n in &shown {
                let r = &list[n];
                let p = format!("{base}/{n}");
                let colour = text(r, "Colour");
                let effects: Vec<String> = FX_KEYS[..3].iter().map(|k| text(r, k)).filter(|e| !e.is_empty()).collect();
                let changed = FX_KEYS.iter().any(|k| cx.modified(&format!("{p}/{k}")));
                let resp = ui
                    .horizontal(|ui| {
                        ui.set_min_height(row_h);
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 5.0, swatch(&colour));
                        let mut name = RichText::new(text(r, "Relic")).strong();
                        if changed {
                            name = name.color(crate::theme::fg(ui, crate::theme::MODIFIED));
                        }
                        let picked = ui.selectable_label(sel == Some(n), name);
                        // Most deep relics say so in their name already.
                        if r.get("Deep").and_then(Value::as_bool) == Some(true) && !text(r, "Relic").starts_with("Deep") {
                            ui.weak(tr("Deep"));
                        }
                        ui.add(egui::Label::new(RichText::new(effects.join("  \u{00B7}  ")).weak()).truncate());
                        picked
                    })
                    .inner;
                if resp.clicked() {
                    select(ui, &id, if sel == Some(n) { None } else { Some(n) });
                }
            }
            if shown.is_empty() {
                ui.weak(tr("No relic matches."));
            }
        });
        let Some(n) = selection(ui, &id).filter(|&n| n < list.len()) else {
            ui.weak(tr("Click a relic to change its effects."));
            return;
        };
        let p = format!("{base}/{n}");
        let r = &list[n];
        egui::Frame::none().fill(inset_fill(ui, accent)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(text(r, "Relic")).strong());
                let colour = text(r, "Colour");
                if let Some(c) = COLOURS.iter().position(|&c| c == colour) {
                    ui.weak(tr_any(COLOUR_LABELS[c]));
                }
                if crate::widgets::small_button(ui, tr("Close")).clicked() {
                    select(ui, &id, None);
                }
            });
            egui::Grid::new(("nr_relic_fx", ci, n)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (k, label) in FX_KEYS.iter().zip(SLOT_LABELS) {
                    cx.grid_row(ui, label, &format!("{p}/{k}"), 380.0);
                }
            });
            let editable = FX_KEYS.iter().any(|k| cx.can_edit(&format!("{p}/{k}")));
            ui.weak(if editable {
                tr("Each list offers only effects the game rolls on this relic alongside the others it has; effects that clash, or a deep effect without its curse, aren't offered. When saved, the effects are put in the game's order, each with its curse.")
            } else {
                tr("This relic isn't in the game's tables this editor has, so it is shown only.")
            });
        });
        ui.weak(trf("{0} relics. Not yet tried in the game; edit only saves you play offline.", &[&list.len()]));
    });
}
