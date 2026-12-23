//! A list of things with a tick each, in groups with a heading, and a filter when it is long.

use super::{panel, quick_action, row_columns, GameCtx};
use crate::i18n::{tr, tr_any};
use crate::json_view::pointer_escape;
use crate::widgets::{self, ListBox as _};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

pub struct Tick {
    pub name: String,
    pub on: bool,
    /// Differs from what the file held.
    pub changed: bool,
    pub can_edit: bool,
}

pub struct Group {
    pub title: String,
    pub ticks: Vec<Tick>,
}

impl Group {
    fn have(&self) -> usize {
        self.ticks.iter().filter(|t| t.on).count()
    }
}

/// Draws the groups; gives back the group and place of each tick that was clicked.
pub fn show(ui: &mut Ui, id: &str, groups: &[Group]) -> Option<(usize, usize)> {
    let mut clicked = None;
    let q = super::simple::filter(ui, id, groups.iter().map(|g| g.ticks.len()).sum());
    egui::ScrollArea::vertical().show_list(ui, ("tick_groups", id), 460.0, |ui| {
        for (gi, g) in groups.iter().enumerate() {
            let shown: Vec<usize> = (0..g.ticks.len()).filter(|&i| q.is_empty() || g.ticks[i].name.to_lowercase().contains(&q)).collect();
            if shown.is_empty() {
                continue;
            }
            if !g.title.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.strong(tr_any(&g.title));
                    ui.weak(format!("{} / {}", g.have(), g.ticks.len())); // i18n-ok: numbers
                });
            }
            row_columns(ui, 260.0, shown.len(), |ui, range, _| {
                for &i in &shown[range] {
                    let t = &g.ticks[i];
                    let mut on = t.on;
                    let text = RichText::new(&t.name); // i18n-ok: the game's own name
                    let text = if t.changed { text.color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { text };
                    let r = ui.push_id((gi, i), |ui| ui.add_enabled_ui(t.can_edit, |ui| widgets::checkbox(ui, &mut on, text)).inner).inner;
                    if r.on_disabled_hover_text(tr("This save can't add or remove entries here.")).changed() {
                        clicked = Some((gi, i));
                    }
                }
            });
        }
    });
    clicked
}

/// A panel with a tick for each of `names`, yes or no values under the pointer `at`, and a button
/// (label, hover text) that ticks them all. Names the save doesn't have are left out.
pub fn list(ui: &mut Ui, cx: &mut GameCtx, title: &str, at: &str, all: Option<(&str, &str)>, names: &[&str]) {
    let (names, paths): (Vec<&str>, Vec<String>) = names.iter().map(|n| (*n, format!("{at}/{}", pointer_escape(n)))).filter(|(_, p)| cx.get(p).is_some()).unzip();
    if names.is_empty() {
        return;
    }
    panel(ui, title, |ui| {
        if let Some((label, tip)) = all {
            let off: Vec<&String> = paths.iter().filter(|p| !cx.flag(p)).collect();
            if quick_action(ui, label, tip, !off.is_empty(), tr("There is nothing left to change.")) {
                for p in off {
                    cx.set(p, Value::Bool(true));
                }
            }
        }
        let ticks = names.iter().zip(&paths).map(|(n, p)| Tick { name: n.to_string(), on: cx.flag(p), changed: cx.modified(p), can_edit: cx.can_edit(p) }).collect();
        if let Some((_, i)) = show(ui, at, &[Group { title: String::new(), ticks }]) {
            let on = cx.flag(&paths[i]);
            cx.set(&paths[i], Value::Bool(!on));
        }
    });
}
