//! Into the Breach: the run in progress (grid, reputation, pilots, stored weapons) and the
//! squads and pilots a profile has found.

use super::simple::into_the_breach_ids::{is_pilot, pilot, stored, weapon_slot, MECHS, PILOTS, SQUADS, WEAPONS};
use super::{panel, quick_button, row_columns, GameCtx};
use crate::i18n::tr;
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Map, Value};
use crate::widgets::ScrollLock;

const SQUAD: &str = "/SquadData";
const FOUND: &str = "/pilots";
const DIFFICULTY: &str = "/GameData/difficulty";
/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST: i64 = i32::MAX as i64;
/// Storage follows the three mechs, and the game itself was seen making three places in it.
const STORAGE: std::ops::Range<usize> = 3..6;
/// What a pilot needs to reach the next level; at the last one it stays there.
const XP: [i64; 3] = [25, 50, 50];

fn drag(ui: &mut Ui, cx: &mut GameCtx, p: &str, most: i64, name: &str) {
    let Some(was) = cx.int(p) else { return };
    let mut v = was;
    let r = ui.add_enabled_ui(cx.can_edit(p), |ui| {
        crate::number_input::drag_sized(ui, [70.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(0..=most).clamp_existing_to_range(false))
    });
    r.inner.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if v != was && !super::only_left(&r.inner, was as f64, v as f64, most as f64, 0) {
        cx.set(p, json!(v));
    }
}

fn numbers(ui: &mut Ui, cx: &mut GameCtx) {
    let grid = cx.int("/GameData/networkMax").unwrap_or(7);
    panel(ui, tr("Run"), |ui| {
        let rows = [
            (tr("Power Grid"), "/GameData/network", grid),
            (tr("Reputation"), "/SquadData/money", MOST),
            (tr("Reactor Cores to install"), "/SquadData/cores", MOST),
        ];
        row_columns(ui, 300.0, rows.len(), |ui, range, col| {
            super::row_grid(ui, ("breach_run", col), [18.0, 4.0], 70.0).striped(true).show(ui, |ui| {
                for (name, p, most) in &rows[range] {
                    cx.label(ui, name, p);
                    drag(ui, cx, p, *most, name);
                    ui.end_row();
                }
            });
        });
        ui.add_space(6.0);
        difficulty(ui, cx);
    });
}

/// The save holds the difficulty twice, so a pick goes to both places.
fn difficulty(ui: &mut Ui, cx: &mut GameCtx) {
    let before = cx.edits.len();
    cx.difficulty(ui, "Difficulty", DIFFICULTY, &[("Easy", json!(0)), ("Normal", json!(1)), ("Hard", json!(2))]);
    if let Some((_, picked)) = cx.edits.get(before).cloned() {
        cx.set("/GameData/current/difficulty", picked);
    }
}

/// Every pilot of the run: the three in the mechs, then those in storage.
fn pilots(ui: &mut Ui, cx: &mut GameCtx) {
    let mut rows = vec![];
    for mech in 0..3 {
        let p = pilot(mech);
        if cx.get(&p).is_some() {
            let id = cx.text(&format!("{SQUAD}/pawn{mech}/type")).unwrap_or_default();
            let name = MECHS.iter().find(|m| m.0 == id).map_or_else(|| id.strip_suffix("Mech").map_or(id.clone(), |n| format!("{n} Mech")), |m| m.1.to_string());
            rows.push((name, p));
        }
    }
    let places = cx.get(SQUAD).and_then(Value::as_object).into_iter().flatten();
    rows.extend(places.filter(|(_, v)| is_pilot(v)).map(|(k, _)| (tr("Storage").to_string(), format!("{SQUAD}/{k}"))));
    panel(ui, tr("Pilots"), |ui| {
        if rows.is_empty() {
            ui.weak(tr("Pilots can be changed between battles. Finish the battle first."));
            return;
        }
        let skills = [tr("+2 Mech HP"), tr("+1 Mech Move"), tr("+3 Grid DEF"), tr("+1 Mech Reactor")].map(str::to_string);
        egui::ScrollArea::horizontal().id_salt("breach_pilots").show_wide(ui, |ui| {
            egui::Grid::new("breach_pilots").num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for head in [tr("Mech"), tr("Pilot"), tr("Level"), tr("XP"), tr("First skill"), tr("Second skill")] {
                    ui.strong(head); // i18n-ok: translated above
                }
                ui.end_row();
                for (mech, p) in &rows {
                    let who = cx.text(&format!("{p}/name")).unwrap_or_default();
                    ui.label(mech); // i18n-ok: a name of the game
                    cx.label_as_is(ui, &who, &format!("{p}/name"));
                    let before = cx.edits.len();
                    level(ui, cx, p, &who);
                    for (key, title) in [("skill1", tr("First skill")), ("skill2", tr("Second skill"))] {
                        let at = format!("{p}/{key}");
                        let Some(now) = cx.int(&at) else {
                            ui.label("");
                            continue;
                        };
                        let shown = usize::try_from(now).ok().and_then(|n| skills.get(n)).cloned().unwrap_or_else(|| now.to_string());
                        if let Some(to) = choice_editor_named(ui, &at, &shown, &skills, 170.0, &format!("{who}, {title}")) {
                            if let Some(n) = skills.iter().position(|s| *s == to) {
                                cx.set(&at, json!(n));
                            }
                        }
                    }
                    to_run_record(cx, p, before);
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("The first skill works from level 1 and the second from level 2. A skill shown as a number is one of the advanced ones and can only be replaced."));
    });
}

/// The run's own record (`GameData.current`) holds the squad's pilots again. What was changed for
/// the pilot at `p`, from edit `from` on, goes to the record of the same pilot, where the two
/// agreed before.
fn to_run_record(cx: &mut GameCtx, p: &str, from: usize) {
    let who = |cx: &GameCtx, at: &str| (cx.text(&format!("{at}/id")), cx.text(&format!("{at}/name")));
    let pilot = who(cx, p);
    let Some(record) = (0..3).map(|n| format!("/GameData/current/pilot{n}")).find(|r| who(cx, r) == pilot) else { return };
    for (at, v) in cx.edits[from..].to_vec() {
        let Some(key) = at.strip_prefix(p) else { continue };
        let copy = format!("{record}{key}");
        if cx.get(&copy).is_some() && cx.get(&copy) == cx.get(&at) {
            cx.set(&copy, v);
        }
    }
}

/// The level and the experience toward the next one, kept in step.
fn level(ui: &mut Ui, cx: &mut GameCtx, p: &str, who: &str) {
    let (at, xp) = (format!("{p}/level"), format!("{p}/exp"));
    let now = cx.int(&at).unwrap_or(0);
    let levels: Vec<String> = (0..XP.len()).map(|n| n.to_string()).collect();
    if let Some(n) = choice_editor_named(ui, &at, &now.to_string(), &levels, 60.0, &format!("{who}, {}", tr("Level"))).and_then(|t| t.as_str()?.parse::<usize>().ok()) {
        cx.set(&at, json!(n));
        let have = cx.int(&xp).unwrap_or(0);
        cx.set(&xp, json!(if n == 2 { XP[2] } else { have.min(XP[n] - 1) }));
    }
    match usize::try_from(cx.int(&at).unwrap_or(0)).ok().filter(|&n| n < 2) {
        Some(n) => drag(ui, cx, &xp, XP[n] - 1, &format!("{who}, {}", tr("XP"))),
        None => _ = ui.weak(cx.int(&xp).unwrap_or(0).to_string()),
    }
}

/// `squad` with a weapon put in a storage place, or taken out of it.
fn with_weapon(squad: &Map<String, Value>, slot: usize, weapon: Option<&str>) -> Map<String, Value> {
    let mut squad = squad.clone();
    let size = squad.get("storage_size").and_then(Value::as_u64).unwrap_or(0) as usize;
    for n in size..=slot {
        squad.insert(stored(n), json!({}));
    }
    squad.insert(stored(slot), weapon.map_or(json!({}), weapon_slot));
    squad.insert("storage_size".into(), json!(size.max(slot + 1)));
    squad
}

fn storage(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(squad) = cx.get(SQUAD).and_then(Value::as_object).cloned() else { return };
    let Some(size) = squad.get("storage_size").and_then(Value::as_u64) else { return };
    let names: Vec<String> = WEAPONS.iter().map(|w| w.1.to_string()).collect();
    panel(ui, tr("Storage"), |ui| {
        let mut next = None;
        let last = STORAGE.end.max((size as usize).min(100));
        row_columns(ui, 420.0, last - STORAGE.start, |ui, range, col| {
            egui::Grid::new(("breach_storage", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for slot in range.map(|n| n + STORAGE.start) {
                    let key = stored(slot);
                    let at = format!("{SQUAD}/{key}");
                    ui.label((slot - 2).to_string());
                    let held = squad.get(&key);
                    if held.is_some_and(is_pilot) {
                        ui.label(cx.text(&format!("{at}/name")).unwrap_or_default()); // i18n-ok: a pilot's name
                        ui.label("");
                        ui.end_row();
                        continue;
                    }
                    let id = cx.text(&format!("{at}/weapon"));
                    let shown = id.as_deref().map_or(tr("Empty"), |id| WEAPONS.iter().find(|w| w.0 == id).map_or(id, |w| w.1));
                    if let Some(to) = choice_editor_named(ui, &at, shown, &names, 240.0, tr("Weapon")) {
                        if let Some(w) = WEAPONS.iter().find(|w| w.1 == to) {
                            next = Some(with_weapon(&squad, slot, Some(w.0)));
                        }
                    }
                    if ui.add_enabled(id.is_some(), egui::Button::new(tr("Remove"))).clicked() {
                        next = Some(with_weapon(&squad, slot, None));
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(squad) = next {
            cx.set(SQUAD, Value::Object(squad));
        }
        ui.weak(tr("Weapons in storage can be given to a mech between battles."));
    });
}

pub fn run(ui: &mut Ui, cx: &mut GameCtx) {
    numbers(ui, cx);
    pilots(ui, cx);
    storage(ui, cx);
}

fn squads(ui: &mut Ui, cx: &mut GameCtx) {
    let rows: Vec<(&str, String)> = SQUADS.iter().enumerate().filter(|s| !s.1.is_empty()).map(|(i, s)| (*s, format!("/squads/{}", i + 1))).filter(|s| cx.can_edit(&s.1)).collect();
    panel(ui, tr("Squads"), |ui| {
        if quick_button(ui, tr("Unlock all squads"), tr("Ticks everything in this list.")) {
            for (_, p) in &rows {
                if !cx.flag(p) {
                    cx.set(p, json!(true));
                }
            }
        }
        row_columns(ui, 260.0, rows.len(), |ui, range, col| {
            egui::Grid::new(("breach_squads", col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (name, p) in &rows[range] {
                    cx.label_as_is(ui, name, p);
                    cx.editor_named(ui, p, 60.0, name);
                    ui.end_row();
                }
            });
        });
    });
}

fn found(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(list) = cx.get(FOUND).and_then(Value::as_object) else { return };
    let mut have: Vec<Value> = list.values().cloned().collect();
    if !cx.can_edit(FOUND) || !have.iter().all(Value::is_string) {
        return;
    }
    let was = have.len();
    let mut changed = false;
    panel(ui, tr("Pilots"), |ui| {
        if quick_button(ui, tr("Unlock all pilots"), tr("Ticks everything in this list.")) {
            for (id, _) in PILOTS {
                if !have.iter().any(|h| h == id) {
                    have.push(json!(id));
                    changed = true;
                }
            }
        }
        egui::ScrollArea::vertical().show_list(ui, "breach_found", 480.0, |ui| {
            row_columns(ui, 260.0, PILOTS.len(), |ui, range, col| {
                egui::Grid::new(("breach_found", col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (id, name) in &PILOTS[range] {
                        cx.label_as_is(ui, name, FOUND);
                        let on = have.iter().any(|h| h == id);
                        let mut now = on;
                        let r = ui.checkbox(&mut now, "");
                        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, now, *name));
                        if now != on && (now || have.len() > 1) {
                            have.retain(|h| h != id);
                            if now {
                                have.push(json!(id));
                            }
                            changed = true;
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("The pilots a new run can start with."));
    });
    if changed {
        // The pilot last picked is kept by its place in the list.
        if have.len() < was && cx.can_edit("/last_pilot") {
            cx.set("/last_pilot", json!(0));
        }
        cx.set(FOUND, Value::Object(have.into_iter().enumerate().map(|(i, v)| ((i + 1).to_string(), v)).collect()));
    }
}

pub fn profile(ui: &mut Ui, cx: &mut GameCtx) {
    squads(ui, cx);
    found(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::pilot as pilot_at;

    #[test]
    fn weapons_go_into_storage_and_out() {
        let squad = json!({ "money": 1, "storage_size": 3 });
        let squad = squad.as_object().unwrap();
        let one = with_weapon(squad, 4, Some(WEAPONS[0].0));
        assert_eq!(Value::Object(one.clone()), json!({ "money": 1, "storage_size": 5, "storage_3": {}, "storage_4": { "weapon": WEAPONS[0].0 } }));
        let none = with_weapon(&one, 4, None);
        assert_eq!(Value::Object(none), json!({ "money": 1, "storage_size": 5, "storage_3": {}, "storage_4": {} }));
    }

    #[test]
    fn names_are_told_apart() {
        for list in [&WEAPONS[..], &PILOTS[..], &MECHS[..]] {
            let mut ids: Vec<&str> = list.iter().map(|w| w.0).collect();
            let mut names: Vec<&str> = list.iter().map(|w| w.1).collect();
            ids.sort_unstable();
            names.sort_unstable();
            assert!(ids.windows(2).all(|w| w[0] < w[1]) && names.windows(2).all(|w| w[0] < w[1]));
        }
    }

    #[test]
    fn a_pilots_change_reaches_the_runs_record() {
        let pilot = |id: &str, exp: i64| json!({ "id": id, "name": "A", "exp": exp });
        let root = json!({ "SquadData": { "pawn0": { "pilot": pilot("Pilot_Rust", 17) } },
            "GameData": { "current": { "pilot0": pilot("Pilot_Miner", 17), "pilot1": pilot("Pilot_Rust", 17) } } });
        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        cx.set("/SquadData/pawn0/pilot/exp", json!(20));
        to_run_record(&mut cx, &pilot_at(0), 0);
        assert_eq!(cx.edits.last(), Some(&("/GameData/current/pilot1/exp".to_string(), json!(20))));
        assert_eq!(cx.edits.len(), 2);
    }

    #[test]
    fn a_picked_difficulty_goes_to_both_places() {
        let root = json!({ "GameData": { "difficulty": 1, "current": { "difficulty": 1 } } });
        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        let ctx = egui::Context::default();
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 200.0)));
        let mut frame = |events| {
            let _ = ctx.run(egui::RawInput { screen_rect, events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| difficulty(ui, &mut cx));
            });
            std::mem::take(&mut cx.edits)
        };
        frame(vec![]);
        // Clicks along the row until one lands on a level that isn't the current one.
        let edits = (0..60).map(|x| egui::pos2(x as f32 * 10.0, 18.0)).find_map(|pos| {
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let edits = [vec![egui::Event::PointerMoved(pos)], vec![button(true)], vec![button(false)]].map(&mut frame).concat();
            (!edits.is_empty()).then_some(edits)
        });
        assert_eq!(edits, Some(vec![(DIFFICULTY.to_string(), json!(0)), ("/GameData/current/difficulty".to_string(), json!(0))]));
    }
}
