//! A list of everything a game has of one kind (what you hold with its count, what you don't
//! greyed out with an Add button), in groups and with a filter. The screen works out the rows
//! from its save and writes the change the player makes; this only draws them.

use super::{row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::ListBox as _;
use eframe::egui::{self, RichText, Ui};

/// One thing of the list.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub name: String,
    /// Which of the groups it belongs to.
    pub group: usize,
    pub count: i64,
    /// The count in the file as it was opened.
    pub was: i64,
    /// Whether it may be added when there is none.
    pub free: bool,
    /// The most the box takes.
    pub most: i64,
}

pub struct Catalog<'a> {
    pub id: &'a str,
    pub groups: &'a [&'static str],
    pub rows: &'a [Row],
    /// Shown under the list.
    pub note: &'a str,
}

/// `kind<TAB>id<TAB>name...` lines of an item table, split into fields.
pub fn table(text: &'static str) -> Vec<Vec<&'static str>> {
    text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split('\t').collect()).collect()
}

/// Draws the list; returns the row whose count the player changed, and the new count.
pub fn show(ui: &mut Ui, c: &Catalog) -> Option<(usize, i64)> {
    let mut out = None;
    // Only groups with something to show get a tab.
    let used: Vec<usize> = (0..c.groups.len()).filter(|&g| c.rows.iter().any(|r| r.group == g && (r.free || r.count > 0 || r.was > 0))).collect();
    if used.is_empty() {
        ui.weak(tr("Nothing here."));
        return None;
    }
    let group = if used.len() > 1 { used[super::tabs(ui, c.id, &used.iter().map(|&g| c.groups[g].to_string()).collect::<Vec<_>>())] } else { used[0] };
    let in_group: Vec<usize> = (0..c.rows.len()).filter(|&i| c.rows[i].group == group && (c.rows[i].free || c.rows[i].count > 0 || c.rows[i].was > 0)).collect();
    let held: i64 = in_group.iter().map(|&i| c.rows[i].count).sum();
    ui.label(trf("{0} held", &[&held]));
    let q = super::simple::filter(ui, c.id, in_group.len());
    let mut rows: Vec<usize> = in_group.into_iter().filter(|&i| q.is_empty() || c.rows[i].name.to_lowercase().contains(&q)).collect();
    rows.sort_by(|&a, &b| super::simple::natural_cmp(&c.rows[a].name, &c.rows[b].name).then_with(|| a.cmp(&b)));
    if rows.is_empty() {
        ui.weak(tr("Nothing here."));
        return None;
    }
    egui::ScrollArea::vertical().show_list(ui, ("catalog", c.id, group), 460.0, |ui| {
        row_columns(ui, 330.0, rows.len(), |ui, range, col| {
            let size = [84.0, ui.spacing().interact_size.y];
            let name_w = (ui.available_width() - size[0] - 30.0).max(90.0);
            egui::Grid::new(("catalog_grid", c.id, group, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).max_col_width(name_w).show(ui, |ui| {
                for &i in &rows[range] {
                    let r = &c.rows[i];
                    let text = RichText::new(&r.name); // i18n-ok: the game's own name
                    let text = if r.count != r.was {
                        super::note_edited(ui);
                        text.color(crate::theme::fg(ui, crate::theme::MODIFIED))
                    } else if r.count == 0 {
                        text.weak()
                    } else {
                        text
                    };
                    ui.add(egui::Label::new(text).wrap());
                    if r.count > 0 {
                        let mut now = r.count;
                        let resp = ui.push_id(("n", i), |ui| crate::number_input::drag_sized(ui, size, crate::number_input::drag_value(&mut now).range(0..=r.most.max(r.count)).clamp_existing_to_range(false).speed(0.2))).inner;
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{}, {}", r.name, tr("Count"))));
                        if now != r.count {
                            out = Some((i, now));
                        }
                    } else {
                        let resp = ui.push_id(("a", i), |ui| ui.add_enabled(r.most > 0, egui::Button::new(tr("Add")).min_size(size.into()))).inner;
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, r.most > 0, format!("{} {}", tr("Add"), r.name)));
                        if resp.clicked() {
                            out = Some((i, r.was.clamp(1, r.most.max(1))));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
    if !c.note.is_empty() {
        ui.weak(c.note);
    }
    out
}

/// Puts a list back as the file had it when an edit leaves the same entries in another order.
pub fn settled(cx: &GameCtx, p: &str, next: Vec<serde_json::Value>) -> serde_json::Value {
    let sorted = |v: &[serde_json::Value]| {
        let mut s: Vec<String> = v.iter().map(ToString::to_string).collect();
        s.sort_unstable();
        s
    };
    match cx.baseline.pointer(p).and_then(serde_json::Value::as_array) {
        Some(b) if b.len() == next.len() && sorted(b) == sorted(&next) => serde_json::Value::Array(b.clone()),
        _ => serde_json::Value::Array(next),
    }
}
