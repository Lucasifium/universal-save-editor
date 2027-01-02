//! Monster Hunter Rise: the item pouch, the armour's upgrade levels, the decoration box and the
//! charms in the equipment box, drawn below the item box of the screen in
//! `data/games/monster-hunter-rise.toml`, plus the pick that adds an item to that box.

use super::screens2::{filter_box, value_rows};
use super::simple::List;
use super::{panel, GameCtx};
use crate::fmt::mhrise_names::{armor, item, items, layered, level_points, Layered, BUDDY_LAYERED, DECORATIONS, SKILLS};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const DECO_BOX: &str = "/**/_PlDecoBoxInventoryDataList";
const EQUIP_BOX: &str = "/**/_EquipBox/_WeaponArmorInventoryList";
/// `snow.data.EquipmentInventoryData.IdTypes`: an empty slot, a weapon, an armour piece, a charm.
const EMPTY: i64 = 0;
const WEAPON: i64 = 1;
const ARMOR: i64 = 2;
const CHARM: i64 = 3;
/// `snow.data.DataDef.PlTalismanId` of a rarity 7 charm, the best a save without Sunbreak can hold.
const CHARM_R7: i64 = 0x1010_0006;
/// The id the game keeps in an unused item slot.
const NO_ITEM: i64 = 0x0400_0000;
/// The id the game keeps in an unused slot of the buddies' layered armour.
const NO_BUDDY_LAYERED: i64 = 0x2000_0000;
/// Items from here on came with Sunbreak.
const SUNBREAK_ITEMS: u32 = 68_159_441;
const MASTER_RANK: &str = "/**/?_MasterRankPoint/_MasterRank";

fn deco_name(id: i64) -> String {
    DECORATIONS.iter().find(|d| i64::from(d.0) == id).map_or_else(|| trf("Decoration {0}", &[&id]), |d| d.1.to_string())
}

fn skill(id: i64) -> Option<&'static (u32, &'static str, u8)> {
    SKILLS.iter().find(|s| i64::from(s.0) == id)
}

/// Entries of an array, as pointers.
pub(super) fn entries(cx: &GameCtx, path: &str) -> Vec<String> {
    let p = super::simple::resolve(cx.root, path);
    match cx.get(&p) {
        Some(Value::Array(a)) => (0..a.len()).map(|i| format!("{p}/{i}")).collect(),
        _ => Vec::new(),
    }
}

/// The item's name from the item box list, which has them all.
fn item_name(l: &List, id: i64) -> String {
    static NAMES: OnceLock<HashMap<i64, &'static str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| l.names.iter().filter_map(|(id, n)| Some((id.parse().ok()?, *n))).collect());
    names.get(&id).map_or_else(|| trf("Item {0}", &[&id]), |n| n.to_string())
}

/// The id and count pointers of an item slot.
fn slot_ptrs(p: &str) -> (String, String) {
    (format!("{p}/_ItemCount/_Id"), format!("{p}/_ItemCount/_Num"))
}

/// Above the item box: a pick that puts an item the box doesn't have yet in its first free slot.
pub fn add_item(ui: &mut Ui, cx: &mut GameCtx, l: &List) {
    let slots = entries(cx, l.path);
    let held: HashSet<i64> = slots.iter().filter_map(|p| cx.int(&slot_ptrs(p).0)).collect();
    let Some((id_p, num_p)) = slots.iter().map(|p| slot_ptrs(p)).find(|(i, n)| cx.int(i) == Some(NO_ITEM) && cx.int(n) == Some(0)) else {
        ui.weak(tr("The item box has no free slot left."));
        return;
    };
    if !(cx.can_edit(&id_p) && cx.can_edit(&num_p)) {
        return;
    }
    let master = cx.int(&super::simple::resolve(cx.root, MASTER_RANK)).is_some_and(|r| r > 0);
    let missing: Vec<(String, i64)> =
        items().iter().filter(|i| i.addable && (master || i.id < SUNBREAK_ITEMS) && !held.contains(&i64::from(i.id))).map(|i| (item_name(l, i64::from(i.id)), i64::from(i.id))).collect();
    if missing.is_empty() {
        return;
    }
    if let Some(id) = add_row(ui, "mhr_item_add", missing, tr("Item to add")) {
        cx.set(&id_p, Value::from(id));
        cx.set(&num_p, Value::from(1));
    }
    if !master {
        ui.weak(tr("Sunbreak items can be added once the save has a Master Rank."));
    }
}

/// A pick of the items `missing` from a box and an Add button; the id to add once it is pressed.
pub(super) fn add_row(ui: &mut Ui, id_src: &str, missing: Vec<(String, i64)>, label: &str) -> Option<i64> {
    pick_row(ui, id_src, missing, label, tr("Adds one of this item. Set the count in the list afterwards."))
}

fn pick_row(ui: &mut Ui, id_src: &str, mut missing: Vec<(String, i64)>, label: &str, tip: &str) -> Option<i64> {
    missing.sort();
    let names: Vec<String> = missing.iter().map(|m| m.0.clone()).collect();
    let add = ui.horizontal_wrapped(|ui| {
        let pick = remembered_pick(ui, id_src, &names, label);
        ui.button(tr("Add")).on_hover_text(tip).clicked().then_some(pick)
    });
    let pick = add.inner?;
    missing.iter().find(|m| m.0 == pick).map(|m| m.1)
}

/// A drop-down whose pick is kept between frames, falling back to the first name.
fn remembered_pick(ui: &mut Ui, id_src: &str, names: &[String], label: &str) -> String {
    let id = egui::Id::new(id_src);
    let mut pick = ui.data(|d| d.get_temp::<String>(id)).filter(|p| names.contains(p)).unwrap_or_else(|| names[0].clone());
    if let Some(Value::String(v)) = choice_editor_named(ui, id_src, &pick, names, 240.0, label) {
        pick = v;
    }
    ui.data_mut(|d| d.insert_temp(id, pick.clone()));
    pick
}

/// The item pouch and the ammo and coating pouch: a count per filled slot, up to what the
/// game lets a hunter carry of that item.
fn pouch(ui: &mut Ui, cx: &mut GameCtx, l: &List) {
    let mut rows: Vec<(String, String, i64)> = vec![];
    for list in ["/**/_ItemPouch/_NormalInventoryList", "/**/_ItemPouch/_BulletBottleInventoryList"] {
        for p in entries(cx, list) {
            let (id_p, num_p) = slot_ptrs(&p);
            let Some(id) = cx.int(&id_p).filter(|&id| id != NO_ITEM && id != 0) else { continue };
            // A slot whose carry limit isn't known is shown with its own count as the limit.
            let cap = item(id).map_or_else(|| cx.int(&num_p).unwrap_or(1), |i| i64::from(i.carry));
            rows.push((item_name(l, id), num_p, cap));
        }
    }
    pouch_panel(ui, cx, 0, &trf("Item pouch ({0})", &[&rows.len()]), tr("Fill the pouch"), &rows);
}

/// A pouch as a table of `(name, count pointer, carry limit)` rows, with a button that fills it.
/// `hunter` tells the tables of a save with several hunters apart.
pub(super) fn pouch_panel(ui: &mut Ui, cx: &mut GameCtx, hunter: usize, title: &str, fill: &str, rows: &[(String, String, i64)]) {
    if rows.is_empty() {
        return;
    }
    panel(ui, title, |ui| {
        let low: Vec<(String, i64)> = rows.iter().filter(|(_, p, cap)| cx.can_edit(p) && cx.int(p).is_some_and(|n| n < *cap)).map(|(_, p, cap)| (p.clone(), *cap)).collect();
        let tip = tr("Fills every stack in the pouch to the most a hunter can carry of that item.");
        if super::quick_action(ui, fill, tip, !low.is_empty(), tr("Every stack is already full.")) {
            for (p, cap) in low {
                cx.set(&p, Value::from(cap));
            }
        }
        egui::ScrollArea::vertical().show_list(ui, ("mhr_pouch", hunter), 320.0, |ui| {
            egui::Grid::new(("mhr_pouch_grid", hunter)).num_columns(3).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                ui.label("");
                super::grid_head(ui, tr("Count"));
                super::grid_head(ui, tr("Carry limit"));
                ui.end_row();
                for (name, p, cap) in rows {
                    cx.label(ui, name, p);
                    number_cell(ui, cx, p, *cap, name);
                    ui.label(cap.to_string());
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("The normal pouch and the ammo and coating pouch. Change what is in them in the game."));
    });
}

/// A number box held to 1..=`max`; a value already above it stays until it is changed.
fn number_cell(ui: &mut Ui, cx: &mut GameCtx, p: &str, max: i64, name: &str) {
    let Some(have) = cx.int(p) else {
        ui.label("");
        return;
    };
    if !cx.can_edit(p) {
        ui.label(have.to_string());
        return;
    }
    if cx.modified(p) {
        super::note_edited(ui);
    }
    let mut v = have;
    let r = crate::number_input::drag_sized(ui, [60.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(1..=max).clamp_existing_to_range(false).speed(0.1));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if v != have {
        cx.set(p, Value::from(v));
    }
}

/// Every armour piece in the equipment box with its upgrade level, up to the level the game
/// lets that piece reach.
fn armour(ui: &mut Ui, cx: &mut GameCtx) {
    let mut rows: Vec<(&'static str, String, &'static [i64])> = entries(cx, EQUIP_BOX)
        .into_iter()
        .filter(|p| cx.int(&format!("{p}/_IdType")) == Some(ARMOR))
        .filter_map(|p| {
            let a = armor(cx.int(&format!("{p}/_IdVal"))?)?;
            Some((a.name, format!("{p}/_BuildupPoint"), level_points(a.table)?))
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    rows.sort_by_key(|r| r.0);
    panel(ui, &trf("Armour ({0})", &[&rows.len()]), |ui| {
        let low: Vec<(String, i64)> =
            rows.iter().filter_map(|(_, p, pts)| pts.last().map(|top| (p.clone(), *top))).filter(|(p, top)| cx.can_edit(p) && cx.int(p).is_some_and(|n| n < *top)).collect();
        let tip = tr("Raises every armour piece in the equipment box to its highest level. No zenny or armour spheres are spent.");
        if super::quick_action(ui, tr("Upgrade all armour"), tip, !low.is_empty(), tr("Every piece is already fully upgraded.")) {
            for (p, top) in low {
                cx.set(&p, Value::from(top));
            }
        }
        let q = filter_box(ui, "mhr_armour_q", tr("e.g. helm"));
        let shown: Vec<_> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, "mhr_armour", 360.0, |ui| {
            egui::Grid::new("mhr_armour_grid").num_columns(3).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                ui.label("");
                super::grid_head(ui, tr("Level"));
                super::grid_head(ui, tr("Highest level"));
                ui.end_row();
                for (name, p, pts) in shown {
                    cx.label(ui, name, p);
                    armour_level(ui, cx, name, p, pts);
                    ui.label(pts.len().to_string());
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("In the game the highest levels open up with your rank."));
    });
}

/// The level a piece has with `have` upgrade points; `points[n]` is what level n + 1 takes.
fn level_of(points: &[i64], have: i64) -> i64 {
    points.iter().rposition(|&p| p <= have).map_or(1, |i| i as i64 + 1)
}

fn armour_level(ui: &mut Ui, cx: &mut GameCtx, name: &str, p: &str, points: &[i64]) {
    let Some(have) = cx.int(p) else {
        ui.label("");
        return;
    };
    let level = level_of(points, have);
    if !cx.can_edit(p) || points.len() < 2 {
        ui.label(level.to_string());
        return;
    }
    if cx.modified(p) {
        super::note_edited(ui);
    }
    let mut v = level;
    let r = crate::number_input::drag_sized(ui, [60.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(1..=points.len() as i64).speed(0.05));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if v != level {
        if let Some(pts) = usize::try_from(v - 1).ok().and_then(|i| points.get(i)) {
            cx.set(p, Value::from(*pts));
        }
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx, l: &List) {
    pouch(ui, cx, l);
    item_sets(ui, cx, l);
    armour(ui, cx);
    layered_armour(ui, cx);
    decorations(ui, cx);
    charms(ui, cx);
}

/// The layered armour the hunter and the buddies own, and a pick to add one the smithy makes.
fn layered_armour(ui: &mut Ui, cx: &mut GameCtx) {
    let master = cx.int(&super::simple::resolve(cx.root, MASTER_RANK)).is_some_and(|r| r > 0);
    let (buddies, hunters): (Vec<&Layered>, Vec<&Layered>) = layered().iter().partition(|l| l.id >= BUDDY_LAYERED);
    let boxes = [
        ("/**/_PlOverWearBoxInventoryDataList", -1, hunters, "mhr_layered", tr("Layered armour"), tr("Add all layered armour")),
        ("/**/_OtEquipBox/_OverwearInventoryList", NO_BUDDY_LAYERED, buddies, "mhr_buddy_layered", tr("Buddy layered armour"), tr("Add all buddy layered armour")),
    ];
    for (list, none, known, id_src, title, all) in boxes {
        let slots: Vec<String> = entries(cx, list).into_iter().map(|p| format!("{p}/_Id")).collect();
        if slots.is_empty() {
            continue;
        }
        let held: HashSet<i64> = slots.iter().filter_map(|p| cx.int(p)).filter(|&id| id != none).collect();
        let free: Vec<&String> = slots.iter().filter(|p| cx.int(p) == Some(none) && cx.can_edit(p)).collect();
        let missing: Vec<(String, i64)> =
            known.iter().filter(|l| (l.made == 1 || master && l.made == 2) && !held.contains(&i64::from(l.id))).map(|l| (l.name.to_string(), i64::from(l.id))).collect();
        panel(ui, &format!("{title} ({})", held.len()), |ui| {
            let tip = tr("Adds every piece the smithy can make, without spending zenny or materials.");
            if super::quick_action(ui, all, tip, !missing.is_empty() && !free.is_empty(), tr("Every piece is already there.")) {
                for (p, (_, id)) in free.iter().zip(&missing) {
                    cx.set(p, Value::from(*id));
                }
            }
            if let (Some(p), false) = (free.first(), missing.is_empty()) {
                if let Some(id) = pick_row(ui, id_src, missing, tr("Piece to add"), tr("Adds this piece to the ones you own.")) {
                    cx.set(p, Value::from(id));
                }
            }
            let q = filter_box(ui, &format!("{id_src}_q"), tr("e.g. helm"));
            let mut rows: Vec<(String, &String)> = slots
                .iter()
                .filter_map(|p| Some((cx.int(p).filter(|&id| id != none)?, p)))
                .map(|(id, p)| (known.iter().find(|l| i64::from(l.id) == id).map_or_else(|| trf("Item {0}", &[&id]), |l| l.name.to_string()), p))
                .filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q))
                .collect();
            rows.sort();
            if !rows.is_empty() {
                egui::ScrollArea::vertical().show_list(ui, id_src, 240.0, |ui| {
                    for (name, p) in rows {
                        cx.label(ui, &name, p);
                    }
                });
            }
            ui.weak(tr("Only pieces the smithy can make are offered, not paid extras or event rewards. Sunbreak pieces need a Master Rank."));
        });
    }
}

/// The items and counts of the item sets kept at the item box.
fn item_sets(ui: &mut Ui, cx: &mut GameCtx, l: &List) {
    let lists = |p: &str| [format!("{p}/_NormalCountList"), format!("{p}/_BulletBottleCountList")];
    // Sets with something in them, under the name the player gave them.
    let sets: Vec<(String, String)> = entries(cx, "/**/_ItemMySet/_MySetList")
        .into_iter()
        .enumerate()
        .filter(|(_, p)| lists(p).iter().any(|c| entries(cx, c).iter().any(|e| cx.int(&format!("{e}/_Num")).is_some_and(|n| n > 0))))
        .map(|(i, p)| {
            let name = cx.get(&format!("{p}/_Name")).and_then(Value::as_str).unwrap_or("").to_string();
            (format!("{}. {name}", i + 1), p)
        })
        .collect();
    if sets.is_empty() {
        return;
    }
    panel(ui, &trf("Item sets ({0})", &[&sets.len()]), |ui| {
        let names: Vec<String> = sets.iter().map(|s| s.0.clone()).collect();
        let pick = ui.horizontal(|ui| remembered_pick(ui, "mhr_set", &names, tr("Item set"))).inner;
        let Some((_, set)) = sets.iter().find(|s| s.0 == pick) else { return };
        let mut rows = vec![];
        for e in lists(set).iter().flat_map(|c| entries(cx, c)) {
            let num_p = format!("{e}/_Num");
            let (Some(id), Some(n)) = (cx.int(&format!("{e}/_Id")).filter(|&id| id != NO_ITEM && id != 0), cx.int(&num_p)) else { continue };
            rows.push((item_name(l, id), num_p, item(id).map_or(n, |i| i64::from(i.carry))));
        }
        egui::Grid::new("mhr_set_grid").num_columns(3).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
            ui.label("");
            super::grid_head(ui, tr("Count"));
            super::grid_head(ui, tr("Carry limit"));
            ui.end_row();
            for (name, p, cap) in &rows {
                cx.label(ui, name, p);
                number_cell(ui, cx, p, *cap, name);
                ui.label(cap.to_string());
                ui.end_row();
            }
        });
        ui.weak(tr("What the set puts in your pouch when you pick it at the item box."));
    });
}

/// The decoration box: a count per decoration held, and a pick to put a new one in a free slot.
fn decorations(ui: &mut Ui, cx: &mut GameCtx) {
    let slots = entries(cx, DECO_BOX);
    if slots.is_empty() {
        return;
    }
    let held: Vec<(i64, String)> = slots.iter().filter_map(|p| cx.int(&format!("{p}/_Id")).filter(|&id| id != 0).map(|id| (id, p.clone()))).collect();
    let free = slots.iter().find(|p| cx.int(&format!("{p}/_Id")) == Some(0) && cx.int(&format!("{p}/_Num")) == Some(0) && cx.can_edit(&format!("{p}/_Id")) && cx.can_edit(&format!("{p}/_Num")));
    panel(ui, &trf("Decoration box ({0})", &[&held.len()]), |ui| {
        let missing: Vec<String> = DECORATIONS.iter().filter(|d| !held.iter().any(|h| h.0 == i64::from(d.0))).map(|d| d.1.to_string()).collect();
        if let Some(p) = free.filter(|_| !missing.is_empty()) {
            ui.horizontal_wrapped(|ui| {
                let pick = remembered_pick(ui, "mhr_deco_add", &missing, tr("Decoration to add"));
                if ui.button(tr("Add")).on_hover_text(tr("Puts one of this decoration in the box; set the count in the list afterwards.")).clicked() {
                    if let Some(d) = DECORATIONS.iter().find(|d| d.1 == pick) {
                        add_decoration(cx, &slots, p, i64::from(d.0));
                    }
                }
            });
        }
        let q = filter_box(ui, "mhr_deco_q", tr("e.g. attack"));
        let mut rows: Vec<(String, String)> = held.iter().map(|(id, p)| (deco_name(*id), format!("{p}/_Num"))).filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        if !rows.is_empty() {
            egui::ScrollArea::vertical().show_list(ui, "mhr_deco", 320.0, |ui| value_rows(ui, cx, "mhr_deco_grid", &rows));
        }
        ui.weak(tr("Set how many of each decoration the box holds, or add one it doesn't have yet. Sunbreak decorations are listed too: use them only in a save with the expansion."));
    });
}

/// Puts one of decoration `id` in the box. The game keeps the box in id order with the free slots
/// at the end, so the decorations after it move down one slot, into the first free one.
fn add_decoration(cx: &mut GameCtx, slots: &[String], free: &str, id: i64) {
    let Some(end) = slots.iter().position(|p| p == free) else { return };
    let ptrs = |p: &String| (format!("{p}/_Id"), format!("{p}/_Num"));
    if !slots[..=end].iter().all(|p| cx.can_edit(&ptrs(p).0) && cx.can_edit(&ptrs(p).1)) {
        return;
    }
    // Every count moves with its decoration, so one the box can't take leaves it all as it is.
    if slots[..end].iter().any(|p| !cx.int(&ptrs(p).1).is_some_and(|n| (1..=99).contains(&n))) {
        return;
    }
    let before: Vec<(i64, i64)> = slots[..end].iter().map(|p| (cx.int(&ptrs(p).0).unwrap_or(0), cx.int(&ptrs(p).1).unwrap_or(0))).collect();
    let after = insert_sorted(&before, id);
    for (k, p) in slots[..=end].iter().enumerate() {
        let (old, new) = (before.get(k).copied().unwrap_or((0, 0)), after[k]);
        let (id_p, num_p) = ptrs(p);
        if old.0 != new.0 {
            cx.set(&id_p, Value::from(new.0));
        }
        if old.1 != new.1 {
            cx.set(&num_p, Value::from(new.1));
        }
    }
}

/// The used slots `(id, count)` with one of `id` put in before the first larger id.
fn insert_sorted(used: &[(i64, i64)], id: i64) -> Vec<(i64, i64)> {
    let at = used.iter().position(|u| u.0 > id).unwrap_or(used.len());
    let mut v = used.to_vec();
    v.insert(at, (id, 1));
    v
}

/// Every charm in the equipment box: its two skills with their levels, and its slots.
fn charms(ui: &mut Ui, cx: &mut GameCtx) {
    let all = entries(cx, EQUIP_BOX);
    if all.is_empty() {
        return;
    }
    let kind = |cx: &GameCtx, p: &str| cx.int(&format!("{p}/_IdType")).unwrap_or(-1);
    let count = |k: i64| all.iter().filter(|p| kind(cx, p) == k).count();
    let (weapons, armor, free) = (count(WEAPON), count(ARMOR), count(EMPTY));
    let charms: Vec<String> = all.iter().filter(|p| kind(cx, p) == CHARM).cloned().collect();
    panel(ui, &trf("Charms ({0})", &[&charms.len()]), |ui| {
        ui.weak(trf("Equipment box: {0} weapons, {1} armour pieces, {2} charms, {3} free slots.", &[&weapons, &armor, &charms.len(), &free]));
        add_charm(ui, cx, &all);
        if charms.is_empty() {
            ui.weak(tr("This save has no charms."));
            return;
        }
        let none = tr("None").to_string();
        let mut names: Vec<String> = SKILLS.iter().map(|s| s.1.to_string()).collect();
        names.sort();
        names.insert(0, none.clone());
        let q = filter_box(ui, "mhr_charm_q", tr("e.g. weakness"));
        let shown: Vec<(usize, &String)> = charms
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                q.is_empty()
                    || (0..2).any(|k| cx.int(&format!("{p}/_TalismanSkillIdList/{k}")).and_then(skill).is_some_and(|s| s.1.to_lowercase().contains(&q)))
            })
            .collect();
        egui::ScrollArea::vertical().show_list(ui, "mhr_charms", 360.0, |ui| {
            egui::Grid::new("mhr_charm_grid").num_columns(6).spacing([10.0, 4.0]).striped(true).show(ui, |ui| {
                ui.label("");
                for h in [trf("Skill {0}", &[&1]), tr("Level").to_string(), trf("Skill {0}", &[&2]), tr("Level").to_string(), tr("Slots").to_string()] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (n, p) in shown {
                    ui.label(format!("#{}", n + 1));
                    for k in 0..2 {
                        skill_cells(ui, cx, p, k, &names, &none);
                    }
                    slot_cell(ui, cx, p);
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("A skill's level goes from 1 to that skill's highest level. Slots read largest first (3-2-1 is one level 3, one level 2 and one level 1 slot) and can be changed only while no decoration is set in the charm."));
    });
}

/// Puts a rarity 7 charm with one skill in the first free slot of the equipment box.
fn add_charm(ui: &mut Ui, cx: &mut GameCtx, all: &[String]) {
    let first = &SKILLS[0];
    let new = |p: &str| -> [(String, i64); 4] {
        [
            (format!("{p}/_IdType"), CHARM),
            (format!("{p}/_IdVal"), CHARM_R7),
            (format!("{p}/_TalismanSkillIdList/0"), i64::from(first.0)),
            (format!("{p}/_TalismanSkillLvList/0"), 1),
        ]
    };
    let free = all.iter().find(|p| cx.int(&format!("{p}/_IdType")) == Some(EMPTY) && new(p).iter().all(|(q, _)| cx.int(q) == Some(0) && cx.can_edit(q)));
    let tip = tr("Puts a rarity 7 charm with one skill in a free slot. Set its skills, levels and slots in the list.");
    if super::quick_action(ui, tr("Add a charm"), tip, free.is_some(), tr("The equipment box has no free slot left.")) {
        for (q, v) in free.iter().flat_map(|p| new(p)) {
            cx.set(&q, Value::from(v));
        }
    }
}

/// A charm's skill `k` (a drop-down) and its level.
fn skill_cells(ui: &mut Ui, cx: &mut GameCtx, p: &str, k: usize, names: &[String], none: &str) {
    let id_p = format!("{p}/_TalismanSkillIdList/{k}");
    let lv_p = format!("{p}/_TalismanSkillLvList/{k}");
    let (Some(id), Some(lv)) = (cx.int(&id_p), cx.int(&lv_p)) else {
        ui.label("");
        ui.label("");
        return;
    };
    let current = match skill(id) {
        Some(s) => s.1.to_string(),
        None if id == 0 => none.to_string(),
        None => trf("Skill {0}", &[&id]),
    };
    if !(cx.can_edit(&id_p) && cx.can_edit(&lv_p)) {
        ui.label(current); // i18n-ok: a skill name from the game
        ui.label(lv.to_string());
        return;
    }
    if cx.modified(&id_p) {
        super::note_edited(ui);
    }
    let label = trf("Skill {0}", &[&(k + 1)]);
    // The charm's other skill can't be picked twice.
    let other = cx.int(&format!("{p}/_TalismanSkillIdList/{}", 1 - k)).and_then(skill).map(|s| s.1);
    let names: Vec<String> = names.iter().filter(|n| Some(n.as_str()) != other).cloned().collect();
    if let Some(Value::String(pick)) = choice_editor_named(ui, &format!("{p}sk{k}"), &current, &names, 200.0, &label) {
        match SKILLS.iter().find(|s| s.1 == pick) {
            Some(s) if i64::from(s.0) != id => {
                cx.set(&id_p, Value::from(s.0));
                cx.set(&lv_p, Value::from(lv.clamp(1, i64::from(s.2))));
            }
            None if pick == none && id != 0 => {
                cx.set(&id_p, Value::from(0));
                cx.set(&lv_p, Value::from(0));
            }
            _ => {}
        }
    }
    match skill(id) {
        Some(s) => {
            let mut v = lv;
            if cx.modified(&lv_p) {
                super::note_edited(ui);
            }
            let r = crate::number_input::drag(ui, crate::number_input::drag_value(&mut v).range(1..=i64::from(s.2)).clamp_existing_to_range(false).speed(0.05));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, trf("Skill {0} level", &[&(k + 1)])));
            if v != lv {
                cx.set(&lv_p, Value::from(v));
            }
        }
        None => {
            ui.label(lv.to_string());
        }
    }
}

/// Slot layouts a charm can have, as counts of level 1, 2, 3 (and 4) slots: up to three slots.
fn layouts(levels: usize) -> Vec<Vec<i64>> {
    let mut out = vec![vec![0; levels]];
    for a in 1..=levels {
        out.push(one(levels, &[a]));
        for b in 1..=a {
            out.push(one(levels, &[a, b]));
            for c in 1..=b {
                out.push(one(levels, &[a, b, c]));
            }
        }
    }
    out
}

fn one(levels: usize, sizes: &[usize]) -> Vec<i64> {
    let mut v = vec![0; levels];
    for &s in sizes {
        v[s - 1] += 1;
    }
    v
}

/// "3-2-1" for one slot of each level, "-" for none.
fn layout_text(counts: &[i64]) -> String {
    let mut parts = vec![];
    for (i, &n) in counts.iter().enumerate().rev() {
        for _ in 0..n.max(0) {
            parts.push((i + 1).to_string());
        }
    }
    if parts.is_empty() { "-".to_string() } else { parts.join("-") }
}

fn slot_cell(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    // `_TalismanDecoSlotNumList[i]` is the number of level-i slots; index 0 is unused.
    let base = format!("{p}/_TalismanDecoSlotNumList");
    let n = match cx.get(&base) {
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    if n < 2 {
        ui.label("");
        return;
    }
    let ptrs: Vec<String> = (1..n).map(|i| format!("{base}/{i}")).collect();
    let counts: Vec<i64> = ptrs.iter().map(|q| cx.int(q).unwrap_or(0)).collect();
    let current = layout_text(&counts);
    let set_in = (0..3).any(|k| cx.int(&format!("{p}/_DecoIdList/{k}")).is_some_and(|d| d != 0));
    if set_in || cx.int(&format!("{base}/0")).is_some_and(|z| z != 0) || !ptrs.iter().all(|q| cx.can_edit(q)) {
        ui.label(current); // i18n-ok: slot sizes
        return;
    }
    if ptrs.iter().any(|q| cx.modified(q)) {
        super::note_edited(ui);
    }
    let options = layouts(n - 1);
    let texts: Vec<String> = options.iter().map(|o| layout_text(o)).collect();
    if let Some(Value::String(pick)) = choice_editor_named(ui, &format!("{p}slots"), &current, &texts, 90.0, &tr("Slots")) {
        if let Some(o) = texts.iter().position(|t| *t == pick).map(|i| &options[i]) {
            for (q, (&new, &old)) in ptrs.iter().zip(o.iter().zip(&counts)) {
                if new != old {
                    cx.set(q, Value::from(new));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_layouts_read_largest_first() {
        assert_eq!(layout_text(&[1, 1, 1]), "3-2-1");
        assert_eq!(layout_text(&[0, 0, 0]), "-");
        assert_eq!(layout_text(&[2, 0, 1]), "3-1-1");
        let l = layouts(3);
        // None, then every way to pick one to three sizes from 1..=3 with repeats, largest first.
        assert_eq!(l.len(), 1 + 3 + 6 + 10);
        assert!(l.iter().all(|c| c.iter().sum::<i64>() <= 3));
        assert_eq!(layouts(4).len(), 1 + 4 + 10 + 20);
    }

    #[test]
    fn a_new_decoration_keeps_the_box_in_id_order() {
        assert_eq!(insert_sorted(&[(1, 90), (6, 3), (10, 2)], 2), [(1, 90), (2, 1), (6, 3), (10, 2)]);
        assert_eq!(insert_sorted(&[(1, 90)], 200), [(1, 90), (200, 1)]);
        assert_eq!(insert_sorted(&[], 5), [(5, 1)]);
    }

    #[test]
    fn armour_levels_follow_the_upgrade_points() {
        let a = armor(202_375_168).unwrap();
        assert_eq!((a.name, a.table), ("Kamura Head Scarf", 0));
        let p = level_points(a.table).unwrap();
        assert_eq!((p.len(), p[1], p[2], p[3]), (34, 1, 2, 4));
        for (i, pts) in p.iter().enumerate() {
            assert_eq!(level_of(p, *pts), i as i64 + 1);
        }
        assert_eq!(level_of(p, 3), 3, "between two levels");
        assert_eq!(level_of(p, 1 << 40), 34);
        // A fully upgraded rarity 10 piece.
        assert_eq!(level_points(29).unwrap().last(), Some(&31_600));
        assert!(level_points(30).is_none());
    }

    #[test]
    fn layered_armour_has_names() {
        let name = |id: u32| layered().iter().find(|l| l.id == id).map(|l| (l.name, l.made));
        assert_eq!(name(4 << 12 | 1), Some(("Kamura Leggings", 1)));
        assert_eq!(name(200), Some(("Damascus Helm X", 2)));
        // Paid sets are named but not offered.
        assert_eq!(name(88), Some(("Sinister Seal Mask", 0)));
        assert_eq!(name(BUDDY_LAYERED + 110), Some(("F Sinister Seal Mask", 0)));
        assert!(layered().windows(2).all(|w| w[0].id < w[1].id));
    }

    #[test]
    fn items_have_names_and_carry_limits() {
        let spec = crate::game_ui::simple::all().iter().find(|s| s.name == "Monster Hunter Rise").unwrap();
        let l = &spec.lists[0];
        assert!(items().len() > 1700);
        assert!(items().iter().all(|i| i.carry > 0 && !item_name(l, i64::from(i.id)).starts_with("Item ")));
        let potion = item(68_157_446).unwrap();
        assert!(potion.addable && potion.carry == 10 && item_name(l, 68_157_446) == "Potion");
        // Supply items only exist inside a quest.
        let first_aid = items().iter().find(|i| item_name(l, i64::from(i.id)) == "First-aid Med").unwrap();
        assert!(!first_aid.addable);
        let max = l.max.as_ref().unwrap();
        assert_eq!(max.cap, 9999);
        assert!(!max.ids.contains(&"68157446"), "a potion isn't a material");
    }

    #[test]
    fn names_are_unique_and_levels_sensible() {
        let mut ids: Vec<u32> = SKILLS.iter().map(|s| s.0).collect();
        ids.dedup();
        assert_eq!(ids.len(), SKILLS.len());
        assert!(SKILLS.iter().all(|s| (1..=7).contains(&s.2)));
        let mut d: Vec<&str> = DECORATIONS.iter().map(|d| d.1).collect();
        d.sort();
        d.dedup();
        assert_eq!(d.len(), DECORATIONS.len());
        assert_eq!(skill(1).map(|s| s.1), Some("Attack Boost"));
        assert_eq!(deco_name(1), "Attack Jewel 2");
    }
}
