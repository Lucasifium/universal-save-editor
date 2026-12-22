//! Evil West: the money, one of the things in the item list, in the save as it is now and as it
//! was when the mission began.

use super::simple::evil_west_ids::{COPIES, MONEY};
use super::{panel, GameCtx};
use crate::i18n::tr;
use eframe::egui::Ui;
use serde_json::Value;

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let mut rows = vec![];
    for (name, list) in [tr("Current save"), tr("Start of the mission")].into_iter().zip(COPIES) {
        let items = cx.get(list).and_then(Value::as_array).map_or(0, Vec::len);
        let money = (0..items).map(|i| format!("{list}/{i}")).find(|at| cx.text(&format!("{at}/ItemData")).is_some_and(|a| a.ends_with(MONEY)));
        rows.extend(money.map(|at| (name, format!("{at}/Amount"), 120.0)));
    }
    if !rows.is_empty() {
        panel(ui, tr("Money"), |ui| cx.value_grid(ui, "evil_west_money", &rows));
    }
}
