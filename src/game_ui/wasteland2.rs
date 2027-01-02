//! Wasteland 2: each ranger's skills as levels, and the stacks in their pack. The original
//! release and the Director's Cut write the same things under other names.

use super::simple::wasteland2_ids::{item_name, pack_stack, ranger_name, Layout, LEVELS, SKILLS};
use super::{panel, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST: i64 = i32::MAX as i64;

/// What is at `at`: one entry per element, also when there is only one and it stands alone.
fn each(cx: &GameCtx, at: &str) -> Vec<String> {
    match cx.get(at) {
        Some(Value::Array(a)) => (0..a.len()).map(|i| format!("{at}/{i}")).collect(),
        Some(Value::Object(_)) => vec![at.to_string()],
        _ => vec![],
    }
}

/// The level a skill's points make: a value between two levels counts as the lower.
fn level(points: i64) -> usize {
    LEVELS.iter().rposition(|&p| p <= points).unwrap_or(0)
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx, layout: &Layout) {
    let rangers = each(cx, layout.rangers);
    if rangers.is_empty() {
        return;
    }
    let names: Vec<String> = (1..)
        .zip(&rangers)
        .map(|(n, r)| match ranger_name(&cx.text(&format!("{r}/displayName")).unwrap_or_default()) {
            name if name.trim().is_empty() => trf("Character {0}", &[&n]),
            name => name,
        })
        .collect();
    panel(ui, tr("Skills"), |ui| {
        let n = super::name_tabs(ui, "wasteland2_skills", &names).min(rangers.len() - 1);
        skills(ui, cx, layout, &rangers[n]);
    });
    panel(ui, tr("Items"), |ui| {
        let n = super::name_tabs(ui, "wasteland2_items", &names).min(rangers.len() - 1);
        items(ui, cx, layout, &rangers[n]);
    });
}

fn skills(ui: &mut Ui, cx: &mut GameCtx, layout: &Layout, ranger: &str) {
    let have = each(cx, &format!("{ranger}/{}", layout.skills));
    let mut rows: Vec<(&str, String)> = have
        .iter()
        .filter_map(|at| {
            let id = cx.text(&format!("{at}/{}", layout.key))?;
            Some((SKILLS.iter().find(|s| s.0 == id)?.1, format!("{at}/{}", layout.value)))
        })
        .collect();
    rows.sort_unstable();
    let levels: Vec<String> = (0..LEVELS.len()).map(|n| n.to_string()).collect();
    row_columns(ui, 300.0, rows.len(), |ui, range, col| {
        super::row_grid(ui, ("wasteland2_skills", col), [14.0, 4.0], 70.0).striped(true).show(ui, |ui| {
            for (name, at) in &rows[range] {
                let Some(points) = cx.int(at) else { continue };
                cx.label_as_is(ui, name, at);
                let now = levels[level(points)].clone();
                if let Some(n) = choice_editor_named(ui, at, &now, &levels, 70.0, name).and_then(|t| t.as_str()?.parse::<usize>().ok()) {
                    cx.set(at, json!(LEVELS[n]));
                }
                ui.end_row();
            }
        });
    });
    ui.weak(tr("The skill points a level costs are written with it. Your unspent skill points stay as they are."));
}

fn items(ui: &mut Ui, cx: &mut GameCtx, layout: &Layout, ranger: &str) {
    let mut rows: Vec<(String, String, bool)> = each(cx, &format!("{ranger}/{}", layout.pack))
        .iter()
        .filter_map(|at| {
            let id = cx.text(&format!("{at}/resourceName")).filter(|id| !id.is_empty())?;
            let count = format!("{at}/quantity");
            let stack = pack_stack(&id) || cx.int(&count).is_some_and(|n| n > 1);
            Some((item_name(&id), count, stack))
        })
        .collect();
    if rows.is_empty() {
        ui.weak(tr("Nothing here."));
        return;
    }
    rows.sort_unstable();
    egui::ScrollArea::vertical().show_list(ui, "wasteland2_items", 480.0, |ui| {
        row_columns(ui, 320.0, rows.len(), |ui, range, col| {
            super::row_grid(ui, ("wasteland2_items", col), [14.0, 4.0], 70.0).striped(true).show(ui, |ui| {
                for (name, at, stack) in &rows[range] {
                    cx.label_as_is(ui, name, at);
                    let was = cx.int(at).unwrap_or(1);
                    let mut now = was;
                    let r = ui.add_enabled_ui(*stack && cx.can_edit(at), |ui| {
                        crate::number_input::drag_sized(ui, [70.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut now).range(1..=MOST).clamp_existing_to_range(false))
                    });
                    r.inner.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
                    if now != was && !super::only_left(&r.inner, was as f64, now as f64, MOST as f64, 0) {
                        cx.set(at, json!(now));
                    }
                    ui.end_row();
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_make_levels_and_names_read_plainly() {
        assert_eq!([0, 2, 5, 10, 43, 44, 99].map(level), [0, 1, 2, 4, 9, 10, 10]);
        assert_eq!(ranger_name("[@]Max{M}"), "Max");
        assert_eq!(ranger_name("<@>Player One{F}"), "Player One");
        assert_eq!(item_name("Ammo_5.56mm_S"), "Ammo 5.56mm");
        assert_eq!(item_name("Usable_PainRelievers_1"), "Pain Relievers");
        assert_eq!(item_name("Usable_BloodPack_2"), "Blood Pack 2");
        assert!(SKILLS.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
