//! CrossCode: every item by name and the gear Lea wears, for the auto save and each save slot.
//! `items` is a list of counts whose place is the item's number; `equip` holds item numbers.

use super::simple::crosscode_ids::{Kind, ITEMS};
use super::{panel, quick_action, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};

/// cap: the game stops counting an item at 99.
const MOST: i64 = 99;
/// Nothing worn.
const NONE: i64 = -1;

fn item(id: i64) -> Option<&'static (u16, &'static str, Kind)> {
    ITEMS.binary_search_by_key(&id, |i| i64::from(i.0)).ok().map(|i| &ITEMS[i])
}

fn name(id: i64) -> String {
    match item(id) {
        Some(i) => i.1.to_string(),
        None if id < 0 => tr("Nothing").to_string(),
        None => trf("Item {0}", &[&id]),
    }
}

/// The saves in the file that hold a player: what to call each one, and where its player is.
fn saves(cx: &GameCtx) -> Vec<(String, String)> {
    let mut at = vec![(tr("Auto save").to_string(), "/autoSlot".to_string())];
    let n = cx.get("/slots").and_then(Value::as_array).map_or(0, Vec::len);
    at.extend((0..n).map(|i| (trf("Slot {0}", &[&(i + 1)]), format!("/slots/{i}"))));
    let place = |p: &str| [format!("{p}/area/en_US"), format!("{p}/map")].iter().find_map(|a| cx.get(a)?.as_str().map(str::to_string)).unwrap_or_default();
    at.into_iter()
        .filter(|(_, p)| cx.get(&format!("{p}/player/items")).is_some_and(Value::is_array))
        .map(|(n, p)| (format!("{n}: {}", place(&p)), format!("{p}/player")))
        .collect()
}

/// The save picked above the lists; every tab shows the same one.
fn pick(ui: &mut Ui, saves: &[(String, String)]) -> String {
    let sid = egui::Id::new("crosscode_save");
    let mut at = ui.data(|d| d.get_temp::<usize>(sid)).unwrap_or(0).min(saves.len() - 1);
    if saves.len() > 1 {
        ui.horizontal(|ui| {
            ui.label(tr("Save slot"));
            let names: Vec<String> = saves.iter().map(|s| s.0.clone()).collect();
            if let Some(to) = choice_editor_named(ui, "crosscode_save", &names[at], &names, 320.0, tr("Save slot")) {
                at = names.iter().position(|n| Some(n.as_str()) == to.as_str()).unwrap_or(at);
                ui.data_mut(|d| d.insert_temp(sid, at));
            }
        });
        ui.add_space(6.0);
    }
    saves[at].1.clone()
}

fn count(cx: &GameCtx, player: &str, id: u16) -> i64 {
    cx.int(&format!("{player}/items/{id}")).unwrap_or(0)
}

fn set_count(cx: &mut GameCtx, player: &str, id: u16, n: i64) {
    let list = format!("{player}/items");
    let Some(all) = cx.get(&list).and_then(Value::as_array) else { return };
    if usize::from(id) < all.len() {
        return cx.set(&format!("{list}/{id}"), json!(n));
    }
    let mut all = all.clone();
    all.resize(usize::from(id) + 1, Value::Null);
    all[usize::from(id)] = json!(n);
    cx.set(&list, Value::from(all));
}

/// The items of one kind with their counts. Add-on items are listed once owned: the game
/// without the add-on doesn't know them.
fn counts(ui: &mut Ui, cx: &mut GameCtx, player: &str, id: &str, kinds: &[Kind], hint: &str) {
    let q = super::screens2::filter_box(ui, id, hint);
    let sid = egui::Id::new((id, "owned"));
    let mut owned = ui.data(|d| d.get_temp::<bool>(sid)).unwrap_or(false);
    if ui.checkbox(&mut owned, tr("Only what you have")).changed() {
        ui.data_mut(|d| d.insert_temp(sid, owned));
    }
    let mut rows: Vec<_> = ITEMS
        .iter()
        .filter(|i| kinds.contains(&i.2) && (q.is_empty() || i.1.to_lowercase().contains(&q)))
        .map(|i| (i, count(cx, player, i.0)))
        // A count taken down to 0 keeps its row, so the box being dragged stays where it is.
        .filter(|(i, n)| *n > 0 || !(owned || i.2 == Kind::Extra) || cx.modified(&format!("{player}/items/{}", i.0)))
        .collect();
    rows.sort_by_key(|(i, _)| i.1.to_lowercase());
    if rows.is_empty() {
        ui.weak(tr("Nothing here."));
        return;
    }
    egui::ScrollArea::both().show_list(ui, id, 480.0, |ui| {
        row_columns(ui, 260.0, rows.len(), |ui, range, col| {
            egui::Grid::new((id, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Item"));
                ui.strong(tr("Count"));
                ui.end_row();
                for (i, have) in &rows[range] {
                    cx.label_as_is(ui, i.1, &format!("{player}/items/{}", i.0));
                    let mut n = *have;
                    let r = ui.push_id(i.0, |ui| crate::number_input::drag_sized(ui, [60.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut n).range(0..=MOST).clamp_existing_to_range(false).speed(0.2))).inner;
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{}, {}", i.1, tr("Count"))));
                    if n != *have && !super::only_left(&r, *have as f64, n as f64, MOST as f64, 0) {
                        set_count(cx, player, i.0, n);
                    }
                    ui.end_row();
                }
            });
        });
    });
}

/// The five worn pieces. As in the game, what comes off goes back to the bag and what goes on
/// leaves it.
fn worn(ui: &mut Ui, cx: &mut GameCtx, player: &str) {
    ui.label(RichText::new(tr("Worn")).strong());
    egui::Grid::new("crosscode_worn").num_columns(2).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
        let slots = [(tr("Head"), "head", Kind::Head), (tr("Left arm"), "leftArm", Kind::Arm), (tr("Right arm"), "rightArm", Kind::Arm), (tr("Torso"), "torso", Kind::Torso), (tr("Feet"), "feet", Kind::Feet)];
        for (label, key, kind) in slots {
            let at = format!("{player}/equip/{key}");
            let Some(now) = cx.int(&at) else { continue };
            cx.label(ui, label, &at); // i18n-ok: translated above
            // Only what lies in the bag can be put on.
            let mut bag: Vec<(i64, String)> = ITEMS.iter().filter(|i| i.2 == kind && count(cx, player, i.0) > 0).map(|i| (i64::from(i.0), i.1.to_string())).collect();
            bag.sort_by(|a, b| a.1.cmp(&b.1));
            bag.insert(0, (NONE, name(NONE)));
            let list: Vec<String> = bag.iter().map(|b| b.1.clone()).collect();
            if let Some(to) = choice_editor_named(ui, &format!("crosscode_{key}"), &name(now), &list, 240.0, label) {
                if let Some((id, _)) = bag.iter().find(|b| Some(b.1.as_str()) == to.as_str()).filter(|b| b.0 != now) {
                    cx.set(&at, json!(id));
                    // The old piece first: its count may lie past the end of the list, which then grows.
                    for (id, by) in [(now, 1), (*id, -1)] {
                        if let Ok(id) = u16::try_from(id) {
                            let n = count(cx, player, id) + by;
                            set_count(cx, player, id, n.clamp(0, MOST));
                        }
                    }
                }
            }
            ui.end_row();
        }
    });
    ui.add_space(8.0);
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let saves = saves(cx);
    if saves.is_empty() {
        return;
    }
    let at = ui.data(|d| d.get_temp::<usize>(egui::Id::new("crosscode_save"))).unwrap_or(0).min(saves.len() - 1);
    let player = &saves[at].1;
    let low: Vec<u16> = ITEMS.iter().filter(|i| i.2 == Kind::Trade && (1..MOST).contains(&count(cx, player, i.0))).map(|i| i.0).collect();
    let tip = tr("Raises every trade item you already have to 99, in the save slot picked below.");
    if quick_action(ui, tr("Max crafting materials"), tip, !low.is_empty(), tr("Every trade item you have is at 99 already.")) {
        for id in low {
            set_count(cx, player, id, MOST);
        }
    }
    panel(ui, tr("Items"), |ui| {
        let player = pick(ui, &saves);
        counts(ui, cx, &player, "crosscode_items", &[Kind::Consumable], tr("e.g. sandwich"));
    });
    panel(ui, tr("Trade items"), |ui| {
        let player = pick(ui, &saves);
        counts(ui, cx, &player, "crosscode_trade", &[Kind::Trade], tr("e.g. leaf"));
    });
    panel(ui, tr("Gear"), |ui| {
        let player = pick(ui, &saves);
        worn(ui, cx, &player);
        counts(ui, cx, &player, "crosscode_gear", &[Kind::Arm, Kind::Head, Kind::Torso, Kind::Feet], tr("e.g. visor"));
    });
    if ITEMS.iter().any(|i| i.2 == Kind::Extra && count(cx, player, i.0) > 0) {
        panel(ui, tr("Add-on items"), |ui| {
            let player = pick(ui, &saves);
            counts(ui, cx, &player, "crosscode_extra", &[Kind::Extra], tr("e.g. skates"));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_in_order_and_found_by_number() {
        assert!(ITEMS.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!((name(1), name(-1), name(9999)), ("Sandwich".into(), "Nothing".into(), "Item 9999".into()));
        assert_eq!(item(146).map(|i| i.2), Some(Kind::Key));
        assert!(ITEMS.iter().all(|i| !i.1.starts_with('-') && !i.1.is_empty()));
    }
}
