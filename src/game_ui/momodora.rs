//! Momodora: Reverie Under the Moonlight: the items Kaho wears and carries. An equipped item is
//! not in the bag's list, so each item is in one place only.

use super::simple::momodora_ids::{ACTIVE, PASSIVE};
use super::{panel, quick_button, row_columns, GameCtx};
use crate::i18n::tr;
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const BAG: &str = "/inventory";
const SIZE: &str = "/inventory_size";

fn number(v: &Value) -> Option<i64> {
    v.as_f64().map(|n| n as i64)
}

fn bag(cx: &GameCtx) -> Option<Vec<i64>> {
    cx.get(BAG)?.as_array()?.iter().map(number).collect()
}

/// Writes the bag and how many things it holds; the game keeps both as decimal numbers.
fn set_bag(cx: &mut GameCtx, bag: &[i64]) {
    cx.set(BAG, bag.iter().map(|&n| json!(n as f64)).collect());
    cx.set(SIZE, json!(bag.len() as f64));
}

/// The five slots: three for active items, then two for passive ones. What comes off goes to the
/// bag and what goes on leaves it.
fn worn(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(bag) = bag(cx) else { return };
    if cx.get("/equip").and_then(Value::as_array).is_none_or(|a| a.len() != 5) {
        return;
    }
    panel(ui, tr("Equipment"), |ui| {
        row_columns(ui, 420.0, 5, |ui, range, col| {
            egui::Grid::new(("momodora_worn", col)).num_columns(2).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
                for i in range {
                    let at = format!("/equip/{i}");
                    let Some(now) = cx.get(&at).and_then(number) else { continue };
                    let (items, label): (&[(i64, &str)], _) = if i < 3 { (&ACTIVE, tr("Active item")) } else { (&PASSIVE, tr("Passive item")) };
                    let label = format!("{label} {}", if i < 3 { i + 1 } else { i - 2 });
                    cx.label_as_is(ui, &label, &at);
                    let name = |id: i64| items.iter().find(|x| x.0 == id).map(|x| x.1.to_string());
                    // An item this list doesn't know stays where it is.
                    if now > 0 && name(now).is_none() {
                        ui.weak(now.to_string());
                        ui.end_row();
                        continue;
                    }
                    let was = name(now).unwrap_or_else(|| tr("Empty").to_string());
                    let mut list: Vec<String> = items.iter().filter(|x| x.0 == now || bag.contains(&x.0)).map(|x| x.1.to_string()).collect();
                    if name(now).is_none() {
                        list.insert(0, was.clone());
                    }
                    if let Some(to) = choice_editor_named(ui, &at, &was, &list, 240.0, &label) {
                        if let Some(&(id, _)) = items.iter().find(|x| x.1 == to && x.0 != now) {
                            cx.set(&at, json!(id as f64));
                            let mut bag = bag.clone();
                            match (bag.iter().position(|&b| b == id), name(now)) {
                                (Some(p), Some(_)) => bag[p] = now,
                                (Some(p), None) => drop(bag.remove(p)),
                                _ => {}
                            }
                            set_bag(cx, &bag);
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Only items you have are listed. What you take off goes back to your items."));
    });
}

fn carried(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(mut have) = bag(cx) else { return };
    let worn: Vec<i64> = cx.get("/equip").and_then(Value::as_array).map_or(vec![], |a| a.iter().filter_map(number).collect());
    panel(ui, tr("Items"), |ui| {
        let missing: Vec<i64> = ACTIVE.iter().chain(&PASSIVE).map(|x| x.0).filter(|id| !have.contains(id) && !worn.contains(id)).collect();
        if !missing.is_empty() && cx.can_edit(SIZE) && quick_button(ui, tr("Tick all"), tr("Ticks everything in this list.")) {
            have.extend(&missing);
            set_bag(cx, &have);
        }
        let q = super::screens2::filter_box(ui, "momodora_items", tr("Find an item"));
        for (title, items) in [(tr("Active items"), &ACTIVE[..]), (tr("Passive items"), &PASSIVE[..])] {
            let rows: Vec<&(i64, &str)> = items.iter().filter(|x| q.is_empty() || x.1.to_lowercase().contains(&q)).collect();
            if rows.is_empty() {
                continue;
            }
            ui.strong(title); // i18n-ok: translated above
            egui::ScrollArea::vertical().show_list(ui, title, 480.0, |ui| {
                row_columns(ui, 300.0, rows.len(), |ui, range, col| {
                    egui::Grid::new((title, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for &&(id, name) in &rows[range] {
                            let on = worn.contains(&id);
                            cx.label_as_is(ui, name, BAG);
                            let was = on || have.contains(&id);
                            let mut now = was;
                            let r = ui.add_enabled(!on && cx.can_edit(SIZE), egui::Checkbox::without_text(&mut now)).on_disabled_hover_text(tr("Equipped"));
                            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, !on, now, name));
                            if now != was {
                                have.retain(|&b| b != id);
                                if now {
                                    have.push(id);
                                }
                                set_bag(cx, &have);
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
        ui.weak(tr("Key items are left out. An equipped item can't be unticked here."));
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    worn(ui, cx);
    carried(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_item_is_listed_once() {
        let mut ids: Vec<i64> = ACTIVE.iter().chain(&PASSIVE).map(|x| x.0).collect();
        ids.sort_unstable();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
        for list in [&ACTIVE[..], &PASSIVE[..]] {
            assert!(list.windows(2).all(|w| w[0].1 < w[1].1));
        }
    }
}
