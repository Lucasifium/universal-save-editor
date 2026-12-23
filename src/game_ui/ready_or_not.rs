//! Ready or Not's profile: missions and grades to add.

use super::{quick_action, GameCtx};
use crate::i18n::tr;
use eframe::egui::Ui;
use serde_json::Value;

const ADD: &str = "/Add items";

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let missing: Vec<String> = cx
        .get(ADD)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .flat_map(|(g, m)| m.as_object().into_iter().flatten().filter(|(_, v)| **v == Value::Bool(false)).map(move |(k, _)| format!("{ADD}/{g}/{}", k.replace('~', "~0").replace('/', "~1"))))
        .collect();
    if quick_action(ui, tr("Unlock every reward"), tr("Counts every mission as completed with the best grade, which opens the gear and clothing it gives."), !missing.is_empty(), tr("There is nothing left to change.")) {
        for p in missing {
            cx.set(&p, true.into());
        }
    }
    super::dashboards::grouped(ui, cx, tr("Add missions and grades"), ADD, tr("Tick a mission or a grade and save. Only what you don't have yet is listed, and the missions of the add-ons are left out."));
}
