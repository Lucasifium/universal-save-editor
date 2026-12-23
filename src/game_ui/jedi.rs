//! Star Wars Jedi: Fallen Order and Survivor: abilities, skills, perks and cosmetics.

use super::{panel, quick_action, tabs, GameCtx};
use crate::json_view::pointer_escape;
use crate::i18n::{tr, tr_any, trf, tx};
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::Value;

/// The kinds of cosmetics, in the order the tabs show them.
static KINDS: [&str; 17] = [
    tx("Hair"),
    tx("Facial hair"),
    tx("Jackets"),
    tx("Shirts"),
    tx("Pants"),
    tx("Outfits"),
    tx("Ponchos"),
    tx("Lightsaber"),
    tx("Lightsaber emitters"),
    tx("Lightsaber switches"),
    tx("Lightsaber sleeves"),
    tx("Lightsaber metals"),
    tx("Blaster"),
    tx("BD-1"),
    tx("BD-1 colors"),
    tx("Mantis paints"),
    tx("Paints and materials"),
];

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

pub(super) fn show(ui: &mut Ui, cx: &mut GameCtx) {
    list(ui, cx, "/Skills", "Skills", tr("Unlock every skill"));
    list(ui, cx, "/Perks", "Perks", tr("Unlock every perk"));
    list(ui, cx, "/Abilities", "Story abilities", "");
    cosmetics(ui, cx);
}

/// What is in one list: name, whether the save has it, whether that was changed.
fn rows(cx: &GameCtx, base: &str) -> Vec<(String, bool, bool)> {
    let Some(Value::Object(m)) = cx.get(base) else { return vec![] };
    let mut rows: Vec<_> = m.iter().map(|(k, v)| (k.clone(), v == &Value::Bool(true), cx.modified(&join(base, k)))).collect();
    rows.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
    rows
}

fn list(ui: &mut Ui, cx: &mut GameCtx, base: &str, title: &'static str, all: &str) {
    let rows = rows(cx, base);
    if rows.is_empty() {
        return;
    }
    if !all.is_empty() && quick_action(ui, all, tr("Skill points stay as they are."), rows.iter().any(|r| !r.1), tr("Everything is unlocked already.")) {
        unlock(cx, base, &rows);
    }
    panel(ui, title, |ui| {
        let q = head(ui, base, &rows);
        boxes(ui, cx, base, "", &rows, &q);
        if all.is_empty() {
            ui.weak(tr("The story hands these out one by one. Getting one early can let you reach places before the game expects you there."));
        }
    });
}

fn cosmetics(ui: &mut Ui, cx: &mut GameCtx) {
    const AT: &str = "/Cosmetics";
    let kinds: Vec<(&str, Vec<(String, bool, bool)>)> =
        KINDS.iter().map(|&k| (k, rows(cx, &join(AT, k)))).filter(|k| !k.1.is_empty()).collect();
    if kinds.is_empty() {
        return;
    }
    let left = kinds.iter().any(|k| k.1.iter().any(|r| !r.1));
    if quick_action(ui, tr("Unlock every cosmetic"), tr("Adds every outfit, paint and part to choose from. What Cal is wearing stays the same."), left, tr("Everything is unlocked already.")) {
        for (kind, rows) in &kinds {
            unlock(cx, &join(AT, kind), rows);
        }
    }
    panel(ui, "Cosmetics", |ui| {
        let names: Vec<String> = kinds.iter().map(|k| k.0.to_string()).collect();
        let (kind, rows) = &kinds[tabs(ui, "jedi_cosmetics", &names)];
        let base = join(AT, kind);
        let q = head(ui, &base, rows);
        boxes(ui, cx, &base, kind, rows, &q);
    });
}

fn unlock(cx: &mut GameCtx, base: &str, rows: &[(String, bool, bool)]) {
    for (name, ..) in rows.iter().filter(|r| !r.1) {
        cx.set(&join(base, name), true.into());
    }
}

/// The count and the filter above a list.
fn head(ui: &mut Ui, base: &str, rows: &[(String, bool, bool)]) -> String {
    ui.label(trf("{0} of {1}", &[&rows.iter().filter(|r| r.1).count(), &rows.len()]));
    super::simple::filter(ui, base, rows.len())
}

fn boxes(ui: &mut Ui, cx: &mut GameCtx, base: &str, kind: &str, rows: &[(String, bool, bool)], q: &str) {
    // Fallen Order's cosmetics only have a number, so their names are the kind and that number.
    let shown = |name: &str| match name.strip_prefix(kind) {
        Some(n) if !kind.is_empty() => format!("{}{n}", tr_any(kind)),
        _ => name.to_string(),
    };
    let found: Vec<(&str, (String, bool, bool))> = rows
        .iter()
        .map(|r| (r.0.as_str(), (shown(&r.0), r.1, r.2)))
        .filter(|r| q.is_empty() || r.1 .0.to_lowercase().contains(q))
        .collect();
    let ticks: Vec<(String, bool, bool)> = found.iter().map(|r| r.1.clone()).collect();
    egui::ScrollArea::vertical().show_list(ui, ("jedi_list", base), 420.0, |ui| {
        if let Some(i) = super::worldbox::ticks(ui, base, &ticks) {
            cx.set(&join(base, found[i].0), (!ticks[i].1).into());
        }
    });
}
