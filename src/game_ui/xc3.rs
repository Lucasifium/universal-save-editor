//! Xenoblade Chronicles 2 and 3: one list for each character (weapon points and class ranks),
//! and the lists of each NieR Replicant slot,
//! drawn below the screens in `simple/specs.rs`.

use super::screens2::value_rows;
use super::{panel, tabs, GameCtx};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use eframe::egui::Ui;
use serde_json::Value;

pub fn class_ranks(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Set a class at 0 to 1 to unlock it. Ranks stop at 10 until the class is ascended in the game, then at 20. Classes nobody has yet come with their hero.");
    per_character(ui, cx, "/Class ranks", &tr("Class ranks"), &about);
}

pub fn weapon_points(ui: &mut Ui, cx: &mut GameCtx) {
    per_character(ui, cx, "/Weapon points", &tr("Weapon points"), &tr("The points left to spend on arts. Only the weapons a driver has used are listed."));
}

/// A panel with a tab for each character in the group at `path`, and that character's values.
fn per_character(ui: &mut Ui, cx: &mut GameCtx, path: &str, title: &str, about: &str) {
    let Some(Value::Object(m)) = cx.get(path) else { return };
    let groups: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{path}/{}", pointer_escape(k)))).collect();
    grouped(ui, cx, path, title, about, &groups);
}

/// A panel with a tab for each `(name, pointer)` group, and that group's values A to Z.
pub(super) fn grouped(ui: &mut Ui, cx: &mut GameCtx, id: &str, title: &str, about: &str, groups: &[(String, String)]) {
    if groups.is_empty() {
        return;
    }
    let names: Vec<String> = groups.iter().map(|g| g.0.clone()).collect();
    panel(ui, title, |ui| {
        let base = &groups[tabs(ui, id, &names).min(names.len() - 1)].1;
        let Some(Value::Object(m)) = cx.get(base) else { return };
        let mut rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{base}/{}", pointer_escape(k)))).collect();
        rows.sort();
        value_rows(ui, cx, id, &rows);
        if !about.is_empty() {
            ui.weak(about); // i18n-ok: translated by the callers
        }
    });
}

/// Kingdom Hearts Birth by Sleep: the commands, with a tab for each kind.
pub fn birth_by_sleep(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Pick a level for a command you don't have to add it to the command list, ready for a deck. A command that carries an ability can't be raised here, because reaching its top level in the game is what teaches the ability. If you have several of one command, the best one is shown.");
    per_character(ui, cx, "/Commands", tr("Commands"), about);
}

/// NieR Replicant: a panel for each kind of thing carried, with a tab for each used slot.
pub fn replicant(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("") else { return };
    let slots: Vec<String> = m.iter().filter(|(_, v)| v.get("Weapons").is_some()).map(|(k, _)| k.clone()).collect();
    for (key, title, about) in [
        ("Weapons", tr("Weapons"), tr("Pick a level for a weapon you don't have to add it. Weapons you own can't be taken away.")),
        ("Recovery items", tr("Recovery items"), ""),
        ("Seeds and crops", tr("Seeds and crops"), ""),
        ("Bait and fish", tr("Bait and fish"), ""),
    ] {
        let groups: Vec<(String, String)> = slots.iter().map(|s| (s.clone(), format!("/{s}/{key}"))).collect();
        grouped(ui, cx, &format!("replicant_{key}"), title, about, &groups);
    }
}
