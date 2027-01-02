//! Hellpoint: what the character carries and wears, by name. `items` is a list whose places the
//! equipment slots point at, so entries are only ever added at its end.

use super::simple::hellpoint_ids::{Kind, ITEMS};
use super::{panel, row_columns, GameCtx};
use crate::i18n::tr;
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const BAG: &str = "/player/items";
/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST: i64 = i32::MAX as i64;

type Known = (Kind, &'static str, &'static str, bool);

fn known(id: &str) -> Option<&'static Known> {
    ITEMS.iter().find(|i| i.1 == id)
}

/// The carried items this list knows, with their places.
fn carried(cx: &GameCtx) -> Vec<(usize, &'static Known)> {
    let Some(bag) = cx.get(BAG).and_then(Value::as_array) else { return vec![] };
    bag.iter().enumerate().filter_map(|(n, e)| Some((n, known(e["id"].as_str()?)?))).collect()
}

/// The bag with one more item at its end, laid out like the game's own new entries.
fn added(bag: &Value, id: &str) -> Option<Value> {
    let mut bag = bag.as_array()?.clone();
    bag.push(json!({ "id": id, "count": 1, "selection": 0, "values": vec![0; 8], "sockets": vec![-1; 8] }));
    Some(Value::Array(bag))
}

/// The places in `slots`, with what fits in each.
fn slots() -> [(&'static str, usize, &'static [Kind]); 9] {
    [
        (tr("Main hand"), 1, &[Kind::Melee, Kind::Ranged]),
        (tr("Off hand"), 0, &[Kind::Ranged, Kind::Shield]),
        (tr("Head"), 2, &[Kind::Head]),
        (tr("Chest"), 3, &[Kind::Chest]),
        (tr("Arms"), 4, &[Kind::Arms]),
        (tr("Legs"), 5, &[Kind::Legs]),
        (tr("Body module"), 10, &[Kind::Body]),
        (tr("Mind module"), 11, &[Kind::Mind]),
        (tr("Healing method"), 9, &[Kind::Healing]),
    ]
}

fn worn(ui: &mut Ui, cx: &mut GameCtx) {
    let have = carried(cx);
    let used: Vec<i64> = cx.get("/player/slots").and_then(Value::as_array).map_or(vec![], |s| s.iter().filter_map(|s| s["items"].as_array()).flatten().filter_map(Value::as_i64).collect());
    panel(ui, tr("Equipment"), |ui| {
        let rows: Vec<_> = slots()
            .into_iter()
            .flat_map(|(label, slot, kinds)| {
                let places = cx.get(&format!("/player/slots/{slot}/items")).and_then(Value::as_array).map_or(0, Vec::len);
                (0..places).map(move |i| (label, slot, kinds, places, i))
            })
            .collect();
        row_columns(ui, 440.0, rows.len(), |ui, range, col| {
            egui::Grid::new(("hellpoint_worn", col)).num_columns(2).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
                for &(label, slot, kinds, places, i) in &rows[range] {
                    let at = format!("/player/slots/{slot}/items/{i}");
                    let Some(now) = cx.int(&at) else { continue };
                    let label = if places > 1 { format!("{label} {}", i + 1) } else { label.to_string() };
                    cx.label_as_is(ui, &label, &at);
                    // Two of a kind are told apart by their place in the bag.
                    let named = |n: usize, k: &Known| {
                        let twins: Vec<usize> = have.iter().filter(|h| h.1 .1 == k.1).map(|h| h.0).collect();
                        match twins.iter().position(|&t| t == n) {
                            Some(p) if twins.len() > 1 => format!("{} ({})", k.2, p + 1),
                            _ => k.2.to_string(),
                        }
                    };
                    let nothing = tr("Nothing").to_string();
                    let mut list = vec![(-1, nothing.clone())];
                    list.extend(have.iter().filter(|(n, k)| kinds.contains(&k.0) && (*n as i64 == now || !used.contains(&(*n as i64)))).map(|&(n, k)| (n as i64, named(n, k))));
                    list[1..].sort_by(|a, b| a.1.cmp(&b.1));
                    let was = list.iter().find(|l| l.0 == now).map_or_else(|| now.to_string(), |l| l.1.clone());
                    let names: Vec<String> = list.iter().map(|l| l.1.clone()).collect();
                    if let Some(to) = choice_editor_named(ui, &at, &was, &names, 260.0, &label) {
                        if let Some(&(n, _)) = list.iter().find(|l| to == l.1.as_str() && l.0 != now) {
                            cx.set(&at, json!(n));
                            let others = (0..places).any(|o| o != i && cx.int(&format!("/player/slots/{slot}/items/{o}")).is_some_and(|v| v >= 0));
                            cx.set(&format!("/player/slots/{slot}/used"), json!(n >= 0 || others));
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Only items you carry are listed."));
    });
}

fn bag(ui: &mut Ui, cx: &mut GameCtx) {
    let have = carried(cx);
    let groups: [(&str, &[Kind]); 8] = [
        (tr("Weapons"), &[Kind::Melee, Kind::Ranged]),
        (tr("Shields"), &[Kind::Shield]),
        (tr("Armor"), &[Kind::Head, Kind::Chest, Kind::Arms, Kind::Legs]),
        (tr("Modules"), &[Kind::Body, Kind::Mind, Kind::Healing]),
        (tr("Conductors"), &[Kind::Conductor]),
        (tr("Materials"), &[Kind::Material]),
        (tr("Consumables"), &[Kind::Item]),
        (tr("Other"), &[Kind::Other]),
    ];
    panel(ui, tr("Items"), |ui| {
        let sid = egui::Id::new("hellpoint_group");
        let mut at = ui.data(|d| d.get_temp::<usize>(sid)).unwrap_or(0).min(groups.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (n, g) in groups.iter().enumerate() {
                if ui.selectable_label(at == n, g.0).clicked() {
                    at = n;
                    ui.data_mut(|d| d.insert_temp(sid, n));
                }
            }
        });
        let q = super::screens2::filter_box(ui, "hellpoint_items", tr("Find an item"));
        let fits = |k: &Known| groups[at].1.contains(&k.0) && (q.is_empty() || k.2.to_lowercase().contains(&q));
        // What is carried (with its place), then what can be added.
        let mut rows: Vec<(Option<usize>, &Known)> = have.iter().filter(|h| fits(h.1)).map(|&(n, k)| (Some(n), k)).collect();
        rows.extend(ITEMS.iter().filter(|k| k.3 && fits(k) && !have.iter().any(|h| h.1 .1 == k.1)).map(|k| (None, k)));
        rows.sort_by(|a, b| a.1 .2.cmp(b.1 .2));
        if rows.is_empty() {
            ui.weak(tr("Nothing here."));
            return;
        }
        // A weapon levels up with use; its experience is kept where other items have their count.
        let counted = if at == 0 { tr("Experience") } else { tr("Count") };
        egui::ScrollArea::both().show_list(ui, ("hellpoint_list", at), 480.0, |ui| {
            row_columns(ui, 330.0, rows.len(), |ui, range, col| {
                egui::Grid::new(("hellpoint_items", at, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Item"));
                    ui.strong(counted); // i18n-ok: translated above
                    ui.end_row();
                    for &(place, k) in &rows[range] {
                        let size = [70.0, ui.spacing().interact_size.y];
                        if let Some(n) = place {
                            let p = format!("{BAG}/{n}/count");
                            cx.label_as_is(ui, k.2, &p);
                            let was = cx.int(&p).unwrap_or(0);
                            let mut now = was;
                            let r = ui.push_id(n, |ui| crate::number_input::drag_sized(ui, size, crate::number_input::drag_value(&mut now).range(1..=MOST).clamp_existing_to_range(false).speed(0.2))).inner;
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{}, {counted}", k.2)));
                            if now != was && !super::only_left(&r, was as f64, now as f64, MOST as f64, 0) {
                                cx.set(&p, json!(now));
                            }
                        } else {
                            ui.weak(k.2);
                            let r = ui.push_id(k.1, |ui| ui.add_enabled(cx.can_edit("/player/currency"), egui::Button::new(tr("Add")).min_size(size.into()))).inner;
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} {}", tr("Add"), k.2)));
                            if r.clicked() {
                                if let Some(all) = cx.get(BAG).and_then(|b| added(b, k.1)) {
                                    cx.set(BAG, all);
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("Items you don't have yet are greyed out and can be added. Keys, blueprints and story items are listed only once you have them."));
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get(BAG).and_then(Value::as_array).is_none() {
        return;
    }
    worn(ui, cx);
    bag(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_item_is_listed_once_and_new_ones_go_last() {
        let ids: std::collections::HashSet<_> = ITEMS.iter().map(|i| i.1).collect();
        assert_eq!(ids.len(), ITEMS.len());
        let mut names: Vec<_> = ITEMS.iter().filter(|i| i.3).map(|i| i.2).collect();
        names.sort_unstable();
        assert!(names.windows(2).all(|w| w[0] != w[1]));
        let pipe = "88ca6a94-47aa-464e-9ffc-1b13f82e24de";
        assert_eq!(known(pipe).map(|k| k.2), Some("Pipe"));
        let bag = added(&json!([{ "id": "x", "count": 3 }]), pipe).unwrap();
        assert_eq!((bag[0]["count"].as_i64(), bag[1]["id"].as_str(), bag[1]["count"].as_i64()), (Some(3), Some(pipe), Some(1)));
    }
}
