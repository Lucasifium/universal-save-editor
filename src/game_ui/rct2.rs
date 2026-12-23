//! RollerCoaster Tycoon 2: one button for all guests and one for all rides.

use super::GameCtx;
use crate::i18n::tr;
use eframe::egui::Ui;

/// Gives every row the wanted numbers where it can take them.
fn fill(ui: &Ui, cx: &mut GameCtx, rows: &[String], wanted: &[(&str, i64)], label: &str, tip: &str) {
    let off: Vec<(String, i64)> = rows
        .iter()
        .flat_map(|r| wanted.iter().map(move |(field, n)| (format!("{r}/{field}"), *n)))
        .filter(|(p, n)| cx.can_edit(p) && cx.num(p) != Some(*n as f64))
        .collect();
    if super::quick_action(ui, label, tip, !off.is_empty(), tr("There is nothing left to change.")) {
        for (p, n) in off {
            cx.set(&p, n.into());
        }
    }
}

pub fn buttons(ui: &Ui, cx: &mut GameCtx, table: &str, keys: &[String]) {
    let rows: Vec<String> = keys.iter().map(|k| format!("{table}/{k}")).collect();
    match table {
        "/Guests" => {
            let wanted = [("Happiness", 100), ("Fullness", 100), ("Thirst quenched", 100), ("Nausea", 0), ("Need for a toilet", 0)];
            fill(ui, cx, &rows, &wanted, tr("Make every guest happy"), tr("Everyone in the park is happy, fed, not thirsty, not sick and needs no toilet."));
        }
        "/Rides" => fill(ui, cx, &rows, &[("Reliability", 100)], tr("Make every ride reliable"), tr("Sets the reliability of every ride and stall to 100.")),
        _ => {}
    }
}
