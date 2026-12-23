//! Monster Hunter Wilds: the item and ammo pouches and the decorations of each hunter, drawn below
//! the item boxes of the screen in `data/games/monster-hunter-wilds.toml`, plus the pick that adds
//! an item to a box.

use super::mhrise::{add_row, entries, pouch_panel};
use super::screens2::{filter_box, value_rows};
use super::simple::List;
use super::{panel, GameCtx};
use crate::fmt::mhwilds_names::{decorations, item, items};
use crate::i18n::{tr, trf};
use crate::widgets::ListBox;
use eframe::egui::{self, Ui};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// `app.EquipDef.ACCESSORY_ID.INVALID`, in every unused decoration slot.
const NO_DECORATION: i64 = -1;

/// A slot nothing was ever put in: marked as unused, or still all zeros as in a new hunter's box
/// (0 is also the first decoration's id, so a count set to 0 here stays on screen).
fn unused(cx: &GameCtx, id_p: &str, num_p: &str) -> bool {
    match cx.int(id_p) {
        Some(NO_DECORATION) => true,
        Some(0) => cx.int(num_p) == Some(0) && !cx.modified(num_p),
        _ => false,
    }
}

/// Item ids 0 and 1 (`INVALID`, `NONE`) mark a slot with nothing in it.
fn is_item(id: i64) -> bool {
    id > 1
}

fn slot_ptrs(p: &str) -> (String, String) {
    (format!("{p}/ItemIdFixed"), format!("{p}/Num"))
}

fn item_name(l: &List, id: i64) -> String {
    // The three item boxes share one name list.
    static NAMES: OnceLock<HashMap<i64, &'static str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| l.names.iter().filter_map(|(id, n)| Some((id.parse().ok()?, *n))).collect());
    names.get(&id).map_or_else(|| trf("Item {0}", &[&id]), |n| n.to_string())
}

/// Above an item box: a pick that puts an item the box doesn't have yet in its first free slot.
pub fn add_item(ui: &mut Ui, cx: &mut GameCtx, l: &List) {
    let slots = entries(cx, l.path);
    let held: HashSet<i64> = slots.iter().filter_map(|p| cx.int(&slot_ptrs(p).0)).collect();
    let Some((id_p, num_p)) = slots.iter().map(|p| slot_ptrs(p)).find(|(i, n)| cx.int(i).is_some_and(|id| !is_item(id)) && cx.int(n) == Some(0)) else {
        ui.weak(tr("The item box has no free slot left."));
        return;
    };
    if !(cx.can_edit(&id_p) && cx.can_edit(&num_p)) {
        return;
    }
    let missing: Vec<(String, i64)> = items().iter().map(|i| (i.addable, i64::from(i.id))).filter(|(ok, id)| *ok && !held.contains(id)).map(|(_, id)| (item_name(l, id), id)).collect();
    if missing.is_empty() {
        return;
    }
    if let Some(id) = add_row(ui, &format!("mhwilds_add{}", l.path), missing, tr("Item to add")) {
        cx.set(&id_p, Value::from(id));
        cx.set(&num_p, Value::from(1));
    }
}

/// The pouches and decorations of each hunter in use. `lists` are the three item boxes.
pub fn show(ui: &mut Ui, cx: &mut GameCtx, lists: &[List]) {
    let many = lists.iter().enumerate().filter(|(n, _)| in_use(cx, *n)).count() > 1;
    for (n, l) in lists.iter().enumerate() {
        if in_use(cx, n) {
            pouch(ui, cx, n, l, many);
            decoration_box(ui, cx, n, many);
        }
    }
}

/// A slot no hunter was made in has nothing in its item box.
fn in_use(cx: &GameCtx, hunter: usize) -> bool {
    entries(cx, &format!("/**/_Data/{hunter}/_Item/_BoxItem")).iter().any(|p| cx.int(&slot_ptrs(p).0).is_some_and(is_item))
}

fn pouch(ui: &mut Ui, cx: &mut GameCtx, hunter: usize, l: &List, many: bool) {
    let mut rows: Vec<(String, String, i64)> = vec![];
    for list in ["_PouchItem", "_PouchShell"] {
        for p in entries(cx, &format!("/**/_Data/{hunter}/_Item/{list}")) {
            let (id_p, num_p) = slot_ptrs(&p);
            let Some(id) = cx.int(&id_p).filter(|&id| is_item(id)) else { continue };
            // A slot whose carry limit isn't known is shown with its own count as the limit.
            let cap = item(id).map_or_else(|| cx.int(&num_p).unwrap_or(1), |i| i64::from(i.carry));
            rows.push((item_name(l, id), num_p, cap));
        }
    }
    let title = if many { trf("Item pouch of hunter {0} ({1})", &[&(hunter + 1), &rows.len()]) } else { trf("Item pouch ({0})", &[&rows.len()]) };
    let fill = if many { trf("Fill the pouch of hunter {0}", &[&(hunter + 1)]) } else { tr("Fill the pouch").to_string() };
    pouch_panel(ui, cx, hunter, &title, &fill, &rows);
}

/// The decorations a hunter owns: a count for each, and a pick to put a new one in a free slot.
fn decoration_box(ui: &mut Ui, cx: &mut GameCtx, hunter: usize, many: bool) {
    let slots: Vec<(String, String)> = entries(cx, &format!("/**/_Data/{hunter}/_Equip/_AccessoryBox")).iter().map(|p| (format!("{p}/ID"), format!("{p}/Num"))).collect();
    if slots.is_empty() {
        return;
    }
    let held: Vec<(i64, &String)> = slots.iter().filter(|(i, n)| !unused(cx, i, n)).filter_map(|(i, n)| Some((cx.int(i)?, n))).collect();
    let name = |id: i64| decorations().iter().find(|d| d.0 == id).map_or_else(|| trf("Decoration {0}", &[&id]), |d| d.1.to_string());
    let title = if many { trf("Decorations of hunter {0} ({1})", &[&(hunter + 1), &held.len()]) } else { trf("Decorations ({0})", &[&held.len()]) };
    panel(ui, &title, |ui| {
        let missing: Vec<(String, i64)> = decorations().iter().filter(|d| !held.iter().any(|h| h.0 == d.0)).map(|d| (d.1.to_string(), d.0)).collect();
        let free = slots.iter().find(|(i, n)| unused(cx, i, n) && cx.int(n) == Some(0) && cx.can_edit(i) && cx.can_edit(n));
        if let Some((id_p, num_p)) = free.filter(|_| !missing.is_empty()) {
            if let Some(id) = add_row(ui, &format!("mhwilds_deco_add{hunter}"), missing, tr("Decoration to add")) {
                cx.set(id_p, Value::from(id));
                cx.set(num_p, Value::from(1));
            }
        }
        let q = filter_box(ui, &format!("mhwilds_deco_q{hunter}"), tr("e.g. attack"));
        let mut rows: Vec<(String, String)> = held.iter().map(|(id, n)| (name(*id), n.to_string())).filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
        rows.sort();
        if !rows.is_empty() {
            egui::ScrollArea::vertical().show_list(ui, ("mhwilds_deco", hunter), 320.0, |ui| value_rows(ui, cx, &format!("mhwilds_deco_grid{hunter}"), &rows));
        }
        ui.weak(tr("Set how many of each decoration the hunter owns, or add one that isn't there yet."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_in_id_order_and_name_every_item_offered() {
        assert!(items().windows(2).all(|w| w[0].id < w[1].id));
        assert!(decorations().windows(2).all(|w| w[0].0 < w[1].0));
        let l = &crate::game_ui::simple::all().iter().find(|s| s.name == "Monster Hunter Wilds").unwrap().lists;
        assert_eq!(l.len(), 3);
        for i in items().iter().filter(|i| i.addable) {
            assert!(i.carry > 0 && !item_name(&l[0], i64::from(i.id)).ends_with(&format!(" {}", i.id)), "{}", i.id);
        }
        assert_eq!(item_name(&l[0], 2), "Potion");
        assert_eq!(item(2).map(|i| i.carry), Some(10));
        assert_eq!(decorations().first(), Some(&(0, "Attack Jewel [1]")));
    }
}
