//! Mortal Shell II: unlocked equipment, weapon levels and tarstone levels by the game's names.

use super::{join, keys};
use super::simple::mortal_shell_2_ids::{EQUIPMENT, TARSTONES};
use super::{panel, quick_action, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const PLAYER: &str = "/SaveObjects/BP_SpartaPlayerSaveObject_C";
const STONES: &str = "/SaveObjects/TarstoneSaveData/TarstoneLevels";
const ACCENT: Color32 = Color32::from_rgb(176, 120, 96);
/// cap: the game's tables hold damage figures for level 0 to 20, and three levels of each tarstone.
const WEAPON_MAX: i64 = 20;
const STONE_MAX: i64 = 3;

fn equipment_name(tag: &str) -> &str {
    EQUIPMENT.iter().flat_map(|g| g.iter()).find(|e| e.0 == tag).map_or(tag, |e| e.1)
}

fn group_title(g: usize) -> &'static str {
    match g {
        0 => tr("Weapon: combat"),
        1 => tr("Weapon: infusion"),
        2 => tr("Weapon: ability"),
        3 => tr("Sidearm: combat"),
        4 => tr("Sidearm: infusion"),
        5 => tr("Sidearm: ability"),
        6 => tr("Support"),
        7 => tr("Fragile"),
        _ => tr("Others"),
    }
}

/// A level box: the save's number plus `from`, held to `from..=max`; a value already past the
/// top stays until it is changed.
fn level(ui: &mut Ui, cx: &mut GameCtx, p: &str, name: &str, from: i64, max: i64) {
    let Some(have) = cx.int(p) else { return };
    let mut v = have + from;
    if cx.modified(p) {
        super::note_edited(ui);
    }
    let r = ui.add_enabled_ui(cx.can_edit(p), |ui| crate::number_input::drag_sized(ui, [60.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(from..=max).clamp_existing_to_range(false).speed(0.1))).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if v != have + from && !super::only_left(&r, (have + from) as f64, v as f64, max as f64, 0) {
        cx.set(p, Value::from(v - from));
    }
}

/// Names and levels in as many columns as fit.
fn levels(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)], from: i64, max: i64) {
    row_columns(ui, 330.0, rows.len(), |ui, range, col| {
        egui::Grid::new((id, col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for (name, p) in &rows[range] {
                cx.label_as_is(ui, name, p);
                level(ui, cx, p, name, from, max);
                ui.weak(format!("/ {max}")); // i18n-ok: a number
                ui.end_row();
            }
        });
    });
}

fn raise(cx: &mut GameCtx, rows: &[&(String, String)], to: i64) {
    for (_, p) in rows {
        cx.set(p, Value::from(to));
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let owned = format!("{PLAYER}/EquipmentUnlockState");
    let have = keys(cx, &owned);
    if !have.is_empty() {
        panel(ui, tr("Unlocked shells, weapons and seals"), |ui| {
            for (title, group) in [tr("Weapons"), tr("Sidearms"), tr("Playable shells"), tr("Seals")].into_iter().zip(EQUIPMENT) {
                let here: Vec<&(&str, &str)> = group.iter().filter(|e| have.iter().any(|h| h == e.0)).collect();
                if here.is_empty() {
                    continue;
                }
                ui.label(RichText::new(title).strong()); // i18n-ok: translated above
                ui.horizontal_wrapped(|ui| {
                    for (tag, name) in here {
                        cx.chip(ui, name, &join(&owned, tag), ACCENT);
                    }
                });
                ui.add_space(6.0);
            }
        });
    }
    let stats = format!("{PLAYER}/WeaponStats");
    let mut weapons: Vec<(String, String)> = keys(cx, &stats)
        .into_iter()
        .map(|k| (equipment_name(&k).to_string(), format!("{}/PermanentStats/UpgradeStat.Weapon.Level", join(&stats, &k))))
        .filter(|(_, p)| cx.int(p).is_some())
        .collect();
    weapons.sort();
    if !weapons.is_empty() {
        let low: Vec<_> = weapons.iter().filter(|(_, p)| cx.can_edit(p) && cx.int(p).is_some_and(|n| n < WEAPON_MAX)).collect();
        let tip = tr("Raises every weapon listed here to its highest level. No ore is spent.");
        if quick_action(ui, tr("Max weapon levels"), tip, !low.is_empty(), tr("Every weapon is at its highest level already.")) {
            raise(cx, &low, WEAPON_MAX);
        }
        panel(ui, tr("Weapon levels"), |ui| {
            levels(ui, cx, "ms2_weapons", &weapons, 0, WEAPON_MAX);
            ui.weak(tr("Only weapons the save already keeps a level for are listed."));
        });
    }
    let mut groups: Vec<Vec<(String, String)>> = vec![vec![]; 9];
    for k in keys(cx, STONES) {
        let class = k.rsplit('.').next().unwrap_or(&k);
        let class = class.strip_prefix("ID_").unwrap_or(class);
        let class = class.strip_suffix("_C").unwrap_or(class);
        let (name, g) = TARSTONES.iter().find(|s| s.0 == class).map_or((class, 8), |s| (s.1, s.2));
        groups[g].push((name.to_string(), format!("{}/Level", join(STONES, &k))));
    }
    let n: usize = groups.iter().map(Vec::len).sum();
    if n == 0 {
        return;
    }
    let low: Vec<_> = groups.iter().flatten().filter(|(_, p)| cx.can_edit(p) && cx.int(p).is_some_and(|n| n < STONE_MAX - 1)).collect();
    let tip = tr("Raises every tarstone you own to level 3.");
    if quick_action(ui, tr("Max tarstone levels"), tip, !low.is_empty(), tr("Every tarstone is at its highest level already.")) {
        raise(cx, &low, STONE_MAX - 1);
    }
    panel(ui, &trf("Tarstones ({0})", &[&n]), |ui| {
        for (g, rows) in groups.iter_mut().enumerate().filter(|(_, r)| !r.is_empty()) {
            rows.sort();
            ui.label(RichText::new(group_title(g)).strong());
            levels(ui, cx, &format!("ms2_stones_{g}"), rows, 1, STONE_MAX); // i18n-ok: a widget id
            ui.add_space(8.0);
        }
    });
}
