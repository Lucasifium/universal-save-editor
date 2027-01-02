//! Vampire Survivors: what is unlocked, by name, and each character's golden eggs.

use super::unlocks::{list, sets_in_use, ticks, Thing, Ticks};
use super::{note_edited, panel, row_columns, GameCtx};
use crate::fmt::vampire_names::{ARCANAS, CHARACTERS, RELICS, SETS, STAGES, WEAPONS};
use crate::i18n::{tr, trf};
use eframe::egui::{self, Ui};
use serde_json::{Map, Value};

fn named(table: &[(&str, &str, u8)]) -> Vec<Thing> {
    table.iter().map(|&(id, name, set)| (Value::from(id), name.to_string(), set as usize)).collect()
}

/// What a golden egg can raise: the save's key, the game's name for it, and how much one egg gives.
const EGG_STATS: [(&str, &str, f64); 19] = [
    ("maxHp", "Max Health", 1.0),
    ("regen", "Recovery", 0.1),
    ("armor", "Armor", 0.1),
    ("moveSpeed", "MoveSpeed", 0.01),
    ("power", "Might", 0.01),
    ("area", "Area", 0.01),
    ("speed", "Speed", 0.01),
    ("duration", "Duration", 0.01),
    ("amount", "Amount", 0.1),
    ("cooldown", "Cooldown", -0.005),
    ("luck", "Luck", 0.01),
    ("growth", "Growth", 0.01),
    ("greed", "Greed", 0.01),
    ("curse", "Curse", 0.01),
    ("magnet", "Magnet", 0.3),
    ("revivals", "Revival", 0.1),
    ("rerolls", "Reroll", 0.1),
    ("skips", "Skip", 0.2),
    ("banish", "Banish", 0.2),
];

/// More eggs than this on one stat is past anything the numbers are good for.
const MANY_EGGS: i64 = 99_999;

/// How many eggs a stat's bonus stands for.
fn eggs(value: f64, step: f64) -> i64 {
    (value / step).round() as i64
}

/// The egg data with `n` eggs on one stat of a character, and both totals moved by the difference.
fn with_eggs(data: &Map<String, Value>, who: &str, key: &str, step: f64, n: i64) -> Map<String, Value> {
    let mut data = data.clone();
    let mut mine = data.get(who).and_then(Value::as_object).cloned().unwrap_or_default();
    let more = n.saturating_sub(eggs(mine.get(key).and_then(Value::as_f64).unwrap_or(0.0), step));
    let grown = |v: Option<&Value>| Value::from((v.and_then(Value::as_f64).unwrap_or(0.0) as i64).saturating_add(more).max(0));
    if n == 0 {
        mine.remove(key);
    } else {
        // Whole thousandths, so 3 eggs of 0.1 read 0.3.
        mine.insert(key.to_string(), Value::from((n as f64 * step * 1000.0).round() / 1000.0));
    }
    let total = grown(mine.get("total"));
    mine.insert("total".to_string(), total);
    let all = grown(data.get("total"));
    data.insert(who.to_string(), Value::Object(mine));
    data.insert("total".to_string(), all);
    data
}

fn golden_eggs(ui: &mut Ui, cx: &mut GameCtx) {
    let p = "/EggData";
    // The two totals show how this save writes a count, so one is needed to go by.
    let Some(data) = cx.get(p).and_then(Value::as_object).filter(|d| d.get("total").is_some_and(Value::is_number)).cloned() else { return };
    if !cx.can_edit(p) {
        return;
    }
    let owned = list(cx, "BoughtCharacters");
    let who: Vec<(&str, &str)> = CHARACTERS.iter().filter(|c| data.contains_key(c.0) || owned.iter().any(|v| v == c.0)).map(|c| (c.0, c.1)).collect();
    if who.is_empty() {
        return;
    }
    panel(ui, "Golden eggs", |ui| {
        let names: Vec<String> = who.iter().map(|w| w.1.to_string()).collect();
        let (id, name) = who[super::tabs(ui, "vampire_eggs", &names).min(who.len() - 1)];
        let mine = data.get(id).and_then(Value::as_object).cloned().unwrap_or_default();
        let total = mine.get("total").and_then(Value::as_f64).unwrap_or(0.0) as i64;
        ui.label(trf("{0}: {1} golden eggs", &[&name, &total]));
        if cx.modified(p) {
            note_edited(ui);
        }
        let mut new = None;
        row_columns(ui, 260.0, EGG_STATS.len(), |ui, range, col| {
            super::row_grid(ui, ("vampire_eggs", col), [14.0, 4.0], 90.0).show(ui, |ui| {
                for &(key, stat, step) in &EGG_STATS[range] {
                    let bonus = mine.get(key).and_then(Value::as_f64).unwrap_or(0.0);
                    let was = eggs(bonus, step);
                    let mut n = was;
                    ui.label(stat); // i18n-ok: the game's own name
                    let r = crate::number_input::drag(ui, crate::number_input::drag_value(&mut n).range(0..=MANY_EGGS).clamp_existing_to_range(false).speed(0.2));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, stat));
                    if n != was {
                        new = Some(with_eggs(&data, id, key, step, n));
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Each number is how many eggs went into that stat. The character's total and the save's total follow."));
        if let Some(d) = new {
            cx.set(p, Value::Object(d));
        }
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let (characters, weapons, stages, relics) = (named(&CHARACTERS), named(&WEAPONS), named(&STAGES), named(&RELICS));
    let arcanas: Vec<Thing> = ARCANAS.iter().map(|&(n, name)| (Value::from(n), name.to_string(), 0)).collect();
    let lists: [(&str, &[Thing]); 4] = [("UnlockedCharacters", &characters), ("BoughtCharacters", &characters), ("UnlockedStages", &stages), ("UnlockedWeapons", &weapons)];
    let used = sets_in_use(cx, SETS.len(), &lists);
    let all_tip = tr("Covers the base game and every expansion this save already has something from.");
    let plain = Ticks { title: "", key: "", also: None, things: &[], sets: &SETS, fixed: "", note: "" };
    let t = Ticks {
        title: "Characters",
        key: "BoughtCharacters",
        also: Some("UnlockedCharacters"),
        things: &characters,
        fixed: CHARACTERS[0].0,
        note: tr("A ticked character can be played. Characters from an expansion need that expansion installed."),
        ..plain
    };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all characters"), all_tip)));
    golden_eggs(ui, cx);
    let t = Ticks { title: "Stages", key: "UnlockedStages", things: &stages, fixed: STAGES[0].0, note: tr("Stages from an expansion need that expansion installed."), ..plain };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all stages"), all_tip)));
    let t = Ticks { title: "Hyper modes", key: "UnlockedHypers", things: &stages, note: tr("Hyper mode can be turned on for a ticked stage."), ..plain };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all Hyper modes"), all_tip)));
    let t = Ticks {
        title: "Weapons and passive items",
        key: "UnlockedWeapons",
        things: &weapons,
        note: tr("A ticked one can be offered when you level up. Evolutions need no unlocking, so they aren't listed."),
        ..plain
    };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all weapons"), all_tip)));
    let t = Ticks { title: "Arcanas", key: "UnlockedArcanas", things: &arcanas, note: tr("Arcanas also need the Randomazzo relic, and Darkanas the Darkasso."), ..plain };
    ticks(ui, cx, &t, &used, Some((tr("Unlock all Arcanas"), all_tip)));
    let t = Ticks {
        title: "Relics",
        key: "CollectedItems",
        things: &relics,
        note: tr("Relics open up parts of the game such as Arcanas, Limit Break and new stages, so tick only what you want to skip ahead to."),
        ..plain
    };
    ticks(ui, cx, &t, &used, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn eggs_move_the_stat_and_both_totals() {
        let d = json!({"ANTONIO": {"luck": 0.02, "maxHp": 2, "total": 4}, "total": 10});
        let d = with_eggs(d.as_object().unwrap(), "ANTONIO", "luck", 0.01, 5);
        assert_eq!(Value::Object(d.clone()), json!({"ANTONIO": {"luck": 0.05, "maxHp": 2, "total": 7}, "total": 13}));
        let d = with_eggs(&d, "ANTONIO", "maxHp", 1.0, 0);
        assert_eq!(Value::Object(d.clone()), json!({"ANTONIO": {"luck": 0.05, "total": 5}, "total": 11}));
        let d = with_eggs(&d, "LAMA", "cooldown", -0.005, 3);
        assert_eq!(d["LAMA"], json!({"cooldown": -0.015, "total": 3}));
        assert_eq!(d["total"], 14);
    }

    #[test]
    fn ids_are_listed_once() {
        for t in [&CHARACTERS[..], &WEAPONS, &STAGES, &RELICS] {
            for (i, a) in t.iter().enumerate() {
                assert!(t[..i].iter().all(|b| b.0 != a.0), "{}", a.0);
                assert!((a.2 as usize) < SETS.len());
            }
        }
    }
}
