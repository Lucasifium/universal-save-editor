//! Dragon Ball Xenoverse 2: the skills the account has learned.

use super::tick_groups::list;
use super::GameCtx;
use crate::i18n::{tr, tx};
use eframe::egui::Ui;
use serde_json::Value;

const KINDS: [(&str, &str, &str); 4] = [
    (tx("Super Attacks"), "/Skills/Super", tx("Learn every Super Attack")),
    (tx("Ultimate Attacks"), "/Skills/Ultimate", tx("Learn every Ultimate Attack")),
    (tx("Evasive Skills"), "/Skills/Evasive", tx("Learn every Evasive Skill")),
    (tx("Awoken Skills"), "/Skills/Awoken", tx("Learn every Awoken Skill")),
];

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let root = cx.root;
    for (title, at, all) in KINDS {
        let Some(Value::Object(skills)) = root.pointer(at) else { continue };
        let mut names: Vec<&str> = skills.keys().map(String::as_str).collect();
        names.sort_unstable();
        list(ui, cx, tr(title), at, Some((tr(all), tr("Gives your account every skill in this list."))), &names);
    }
}
