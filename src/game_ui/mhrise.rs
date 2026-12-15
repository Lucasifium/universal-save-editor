//! Monster Hunter Rise: the decoration box and the charms in the equipment box, drawn below the
//! item box of the screen in `data/games/monster-hunter-rise.toml`.

use super::screens2::{filter_box, value_rows};
use super::{panel, quick_button, GameCtx};
use crate::fmt::mhrise_names::{DECORATIONS, SKILLS};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

const DECO_BOX: &str = "/**/_PlDecoBoxInventoryDataList";
const EQUIP_BOX: &str = "/**/_EquipBox/_WeaponArmorInventoryList";
/// `snow.data.EquipmentInventoryData.IdTypes`: an empty slot, a weapon, an armour piece, a charm.
const EMPTY: i64 = 0;
const WEAPON: i64 = 1;
const ARMOR: i64 = 2;
const CHARM: i64 = 3;

fn deco_name(id: i64) -> String {
    DECORATIONS.iter().find(|d| i64::from(d.0) == id).map_or_else(|| trf("Decoration {0}", &[&id]), |d| d.1.to_string())
}

fn skill(id: i64) -> Option<&'static (u32, &'static str, u8)> {
    SKILLS.iter().find(|s| i64::from(s.0) == id)
}

/// Entries of an array, as pointers.
fn entries(cx: &GameCtx, path: &str) -> Vec<String> {
    let p = super::simple::resolve(cx.root, path);
    match cx.get(&p) {
        Some(Value::Array(a)) => (0..a.len()).map(|i| format!("{p}/{i}")).collect(),
        _ => Vec::new(),
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    decorations(ui, cx);
    charms(ui, cx);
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
        let q = filter_box(ui, "mhr_deco_q", tr("e.g. attack"));
        let mut rows: Vec<(String, String)> = held.iter().map(|(id, p)| (deco_name(*id), format!("{p}/_Num"))).filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        if !rows.is_empty() {
            egui::ScrollArea::vertical().show_list(ui, "mhr_deco", 320.0, |ui| value_rows(ui, cx, "mhr_deco_grid", &rows));
        }
        let missing: Vec<String> = DECORATIONS.iter().filter(|d| !held.iter().any(|h| h.0 == i64::from(d.0))).map(|d| d.1.to_string()).collect();
        if let Some(p) = free.filter(|_| !missing.is_empty()) {
            ui.horizontal_wrapped(|ui| {
                let id = egui::Id::new("mhr_deco_add");
                let mut pick = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| missing[0].clone());
                if !missing.contains(&pick) {
                    pick = missing[0].clone();
                }
                if let Some(Value::String(v)) = choice_editor_named(ui, "mhr_deco_add_pick", &pick, &missing, 240.0, &tr("Decoration to add")) {
                    pick = v;
                }
                ui.data_mut(|d| d.insert_temp(id, pick.clone()));
                if quick_button(ui, tr("Add decoration"), tr("Puts one of this decoration in the box; set the count in the list afterwards.")) {
                    if let Some(d) = DECORATIONS.iter().find(|d| d.1 == pick) {
                        add_decoration(cx, &slots, p, i64::from(d.0));
                    }
                }
            });
        }
        ui.weak(tr("Set how many of each decoration the box holds, or add one it doesn't have yet. Sunbreak decorations are listed too: use them only in a save with the expansion. Not yet tried in the game."));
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
        ui.weak(tr("A skill's level goes from 1 to that skill's highest level. Slots read largest first (3-2-1 is one level 3, one level 2 and one level 1 slot) and can be changed only while no decoration is set in the charm. Not yet tried in the game."));
    });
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
            let r = ui.add(egui::DragValue::new(&mut v).range(1..=i64::from(s.2)).speed(0.05));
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
