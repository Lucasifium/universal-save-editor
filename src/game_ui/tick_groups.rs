//! A list of things with a tick each, in groups with a heading, and a filter when it is long.

use super::row_columns;
use crate::i18n::{tr, tr_any};
use crate::widgets::{self, ListBox as _};
use eframe::egui::{self, RichText, Ui};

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
