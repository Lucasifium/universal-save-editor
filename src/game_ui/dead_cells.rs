//! Dead Cells: runes, Boss Stem Cells, blueprints, the Legendary Forge and the Statistics page.

use super::unlocks::{ticks, Thing, Ticks};
use super::{hero, note_edited, panel, quick_button, row_columns, row_grid, tabs, GameCtx};
use crate::fmt::deadcells_names::{BLUEPRINTS, RUNES};
use crate::i18n::{tr, trf};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Map, Value};

const ACCENT: Color32 = Color32::from_rgb(90, 190, 170);

const PROGRESS: &str = "/itemMeta/itemProgress";
const FORGE: &str = "/itemMeta/forgeInvestedCells";

/// The forge's three qualities by their key in the save, with the cells each takes.
/// cap: a finished forge holds exactly these.
const FORGE_STEPS: [(&str, &str, i64); 3] = [("1", "+", 500), ("2", "++", 3000), ("3", "S", 10_000)];

/// The number a paid-off blueprint holds in current saves, instead of the cells put into it.
const PAID: i64 = -2;

fn progress<'a>(cx: &'a GameCtx) -> &'a [Value] {
    cx.get(PROGRESS).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn entry<'a>(list: &'a [Value], id: &str) -> Option<&'a Value> {
    list.iter().find(|e| e["itemId"] == id)
}

fn unlocked(e: Option<&Value>) -> bool {
    e.is_some_and(|e| e["unlocked"] == true)
}

/// `now` with `id` unlocked or locked again. `before` is the list the file came with: what was
/// locked there goes back to exactly how it was.
fn with_blueprint(mut now: Vec<Value>, before: &[Value], id: &str, on: bool) -> Vec<Value> {
    let was = entry(before, id);
    let at = now.iter().position(|e| e["itemId"] == id);
    // Saves from before 2019 leave a paid-off blueprint at 0.
    let paid = now.iter().chain(before).find(|e| unlocked(Some(e))).map_or(Value::from(PAID), |e| e["investedCells"].clone());
    let next = match was {
        Some(e) if unlocked(was) == on => Some(e.clone()),
        None if !on => None,
        _ => Some(json!({"itemId": id, "investedCells": if on { paid } else { Value::from(0) }, "isNew": false, "unlocked": on})),
    };
    match (at, next) {
        (Some(i), Some(e)) => now[i] = e,
        (Some(i), None) => {
            now.remove(i);
        }
        (None, Some(e)) => now.push(e),
        (None, None) => {}
    }
    now
}

fn set_blueprints(cx: &mut GameCtx, ids: &[String], on: bool) {
    let before = cx.baseline.pointer(PROGRESS).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut now = progress(cx).to_vec();
    for id in ids {
        if unlocked(entry(&now, id)) != on {
            now = with_blueprint(now, &before, id, on);
        }
    }
    if now != progress(cx) {
        cx.set(PROGRESS, Value::Array(now));
    }
}

fn blueprints(ui: &mut Ui, cx: &mut GameCtx) {
    if !cx.can_edit(PROGRESS) {
        return;
    }
    let held = progress(cx).to_vec();
    let before = cx.baseline.pointer(PROGRESS).and_then(Value::as_array).cloned().unwrap_or_default();
    let found: Vec<String> = held.iter().filter(|e| !unlocked(Some(e))).filter_map(|e| e["itemId"].as_str().map(str::to_string)).collect();
    if !found.is_empty() && quick_button(ui, tr("Unlock all blueprints found"), tr("Pays off the blueprints already handed to the Collector, and adds no others.")) {
        set_blueprints(cx, &found, true);
    }
    if quick_button(ui, tr("Unlock all blueprints"), tr("Every weapon, skill, mutation, aspect, outfit, head and upgrade. Those from an expansion need that expansion installed.")) {
        set_blueprints(cx, &BLUEPRINTS.map(|b| b.0.to_string()), true);
    }
    panel(ui, "Blueprints", |ui| {
        let kinds = [tr("Weapons and skills"), tr("Mutations"), tr("Aspects"), tr("Outfits"), tr("Heads"), tr("Upgrades")].map(str::to_string);
        let kind = tabs(ui, "dead_cells_kind", &kinds);
        let of_kind: Vec<&(&str, &str, u8)> = BLUEPRINTS.iter().filter(|b| b.2 as usize == kind).collect();
        let have = of_kind.iter().filter(|b| unlocked(entry(&held, b.0))).count();
        ui.label(trf("{0} of {1}", &[&have, &of_kind.len()]));
        if cx.modified(PROGRESS) {
            note_edited(ui);
        }
        let q = super::simple::filter(ui, "dead_cells_blueprints", of_kind.len());
        let shown: Vec<&(&str, &str, u8)> = of_kind.into_iter().filter(|b| q.is_empty() || b.1.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, ("dead_cells_blueprints", kind), 460.0, |ui| {
            row_columns(ui, 240.0, shown.len(), |ui, range, _| {
                for (id, name, _) in shown[range].iter().copied() {
                    let e = entry(&held, id);
                    let mut on = unlocked(e);
                    let text = RichText::new(*name); // i18n-ok: the game's own name
                    let text = if on != unlocked(entry(&before, id)) { text.color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { text };
                    let r = widgets::checkbox(ui, &mut on, text);
                    let changed = r.changed();
                    if let Some(cells) = e.filter(|_| !on).and_then(|e| e["investedCells"].as_i64()) {
                        r.on_hover_text(trf("Handed in. Cells put in so far: {0}", &[&cells]));
                    }
                    if changed {
                        set_blueprints(cx, &[id.to_string()], on);
                    }
                }
            });
        });
        ui.weak(tr("A ticked blueprint is paid off, so the item turns up in runs. Outfits and heads can be worn at the Tailor."));
    });
}

fn forge(ui: &mut Ui, cx: &mut GameCtx) {
    if !cx.can_edit(FORGE) {
        return;
    }
    let held = cx.get(FORGE).and_then(Value::as_object).cloned().unwrap_or_default();
    let cells = |m: &Map<String, Value>, k: &str| m.get(k).and_then(Value::as_i64).unwrap_or(0);
    let mut next = held.clone();
    if FORGE_STEPS.iter().any(|s| cells(&held, s.0) < s.2) && quick_button(ui, tr("Finish the Legendary Forge"), tr("Puts in the cells for all three qualities: 500, 3,000 and 10,000.")) {
        for (k, _, full) in FORGE_STEPS {
            next.insert(k.to_string(), Value::from(full));
        }
    }
    panel(ui, "Legendary Forge", |ui| {
        if cx.modified(FORGE) {
            note_edited(ui);
        }
        row_columns(ui, 300.0, FORGE_STEPS.len(), |ui, range, col| {
            row_grid(ui, ("dead_cells_forge", col), [14.0, 4.0], 90.0).show(ui, |ui| {
                for &(k, name, full) in &FORGE_STEPS[range] {
                    let was = cells(&held, k);
                    let mut n = was;
                    let label = trf("Cells for quality {0}", &[&name]);
                    ui.label(&label); // i18n-ok: translated above
                    ui.horizontal(|ui| {
                        let r = crate::number_input::drag(ui, crate::number_input::drag_value(&mut n).range(0..=full).clamp_existing_to_range(false).speed(5.0));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, &label));
                        ui.weak(format!("/ {full}")); // i18n-ok: a number
                    });
                    ui.end_row();
                    if n != was {
                        next.insert(k.to_string(), Value::from(n));
                    }
                }
            });
        });
        ui.weak(tr("Each quality has to be full before the next one can be raised."));
    });
    if next != held {
        cx.set(FORGE, Value::Object(next));
    }
}

/// A drop-down of the outfits or heads the save has unlocked.
fn wear(ui: &mut Ui, cx: &mut GameCtx, label: &str, p: &str, kind: u8) {
    let Some(now) = cx.text(p) else { return };
    if !cx.can_edit(p) {
        return;
    }
    let held = progress(cx).to_vec();
    let mut all: Vec<(&str, &str)> = BLUEPRINTS.iter().filter(|b| b.2 == kind && (b.0 == now || unlocked(entry(&held, b.0)))).map(|b| (b.0, b.1)).collect();
    if !all.iter().any(|b| b.0 == now) {
        all.insert(0, (&now, &now));
    }
    ui.label(label); // i18n-ok: translated by the caller
    let mut pick = all.iter().position(|b| b.0 == now).unwrap_or(0);
    let was = pick;
    let r = egui::ComboBox::from_id_salt(p).width(220.0).selected_text(all[pick].1).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
        for (i, b) in all.iter().enumerate() {
            ui.selectable_value(&mut pick, i, b.1); // i18n-ok: the game's own name
        }
    });
    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, label));
    ui.end_row();
    if pick != was {
        cx.set(p, Value::from(all[pick].0));
    }
}

/// Boss Rush: which of its stages, and which parts of the statue, are unlocked.
fn boss_rush(ui: &mut Ui, cx: &mut GameCtx) {
    let base = "/userStats/bossRushData";
    let Some(all) = cx.get(base).and_then(Value::as_object) else { return };
    let mut stages = vec![];
    let mut parts = vec![];
    for (k, v) in all {
        let to = if k == "unlockedGameMode" { &mut stages } else { &mut parts };
        for i in 0..v.as_array().map_or(0, Vec::len) {
            let p = format!("{base}/{k}/{i}/unlock");
            if let Some(on) = cx.get(&p).and_then(Value::as_bool).filter(|_| cx.can_edit(&p)) {
                to.push((p, on));
            }
        }
    }
    if stages.is_empty() {
        return;
    }
    let locked: Vec<String> = stages.iter().chain(&parts).filter(|x| !x.1).map(|x| x.0.clone()).collect();
    if !locked.is_empty() && quick_button(ui, tr("Unlock all of Boss Rush"), tr("Opens every Boss Rush stage and every part of its statue.")) {
        for p in &locked {
            cx.set(p, Value::from(true));
        }
    }
    panel(ui, "Boss Rush", |ui| {
        let count = |l: &[(String, bool)]| l.iter().filter(|x| x.1).count();
        ui.label(trf("Stages unlocked: {0} of {1}", &[&count(&stages), &stages.len()]));
        ui.label(trf("Statue parts unlocked: {0} of {1}", &[&count(&parts), &parts.len()]));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (n, (p, was)) in stages.iter().enumerate() {
                let mut on = *was;
                if widgets::checkbox(ui, &mut on, trf("Stage {0}", &[&(n + 1)])).changed() {
                    cx.set(p, Value::from(on));
                }
            }
        });
    });
}

fn grid(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(&str, &str)]) {
    let rows: Vec<&(&str, &str)> = rows.iter().filter(|r| cx.get(r.1).is_some_and(Value::is_number)).collect();
    row_columns(ui, 300.0, rows.len(), |ui, range, col| {
        row_grid(ui, (id, col), [14.0, 4.0], 90.0).show(ui, |ui| {
            for (label, p) in &rows[range] {
                cx.grid_row(ui, label, p, 90.0);
            }
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, ACCENT, "Dead Cells", "", |ui| {
        cx.tile(ui, "Gold for the next run", "/deathMoney", ACCENT);
        cx.tile(ui, "Boss Stem Cells active", "/bossRuneActivated", ACCENT);
        cx.tile(ui, "Runs", "/userStats/runs", ACCENT);
        cx.tile(ui, "Runs won", "/userStats/runsCompleted", ACCENT);
    });
    panel(ui, "Next run", |ui| {
        grid(ui, cx, "dead_cells_next", &[("Gold for the next run", "/deathMoney"), ("Boss Stem Cells active", "/bossRuneActivated"), ("Runs won in a row", "/consecutiveCompletedRuns")]);
        row_grid(ui, "dead_cells_wear", [14.0, 4.0], 90.0).show(ui, |ui| {
            wear(ui, cx, tr("Outfit"), "/heroSkin", 3);
            wear(ui, cx, tr("Head"), "/heroHeadSkin", 4);
        });
        ui.weak(tr("Gold is what the Gold Reserves upgrade carried over from the last run. Boss Stem Cells set the difficulty, so activate only as many as you own."));
    });
    let runes: Vec<Thing> = RUNES.iter().map(|&(id, name, set)| (Value::from(id), name.to_string(), set as usize)).collect();
    let t = Ticks {
        title: "Runes and Boss Stem Cells",
        key: "itemMeta/permanentItems",
        also: None,
        things: &runes,
        sets: &[tr("Runes"), tr("Boss Stem Cells")],
        fixed: "",
        note: tr("Runes open new paths between biomes. Each Boss Stem Cell makes one more difficulty available."),
    };
    ticks(ui, cx, &t, &[true, false], Some((tr("Unlock all runes"), tr("All the runes and the Training Room key. Boss Stem Cells are left as they are."))));
    blueprints(ui, cx);
    forge(ui, cx);
    boss_rush(ui, cx);
    panel(ui, "Statistics", |ui| {
        grid(
            ui,
            cx,
            "dead_cells_stats",
            &[
                ("Runs", "/userStats/runs"),
                ("Runs won", "/userStats/runsCompleted"),
                ("Most gold in a run", "/userStats/greaterQuantityGold"),
                ("Most cells in a run", "/userStats/greaterQuantityCell"),
                ("Gold earned", "/userStats/goldEarned"),
                ("Gold spent", "/userStats/goldSpent"),
                ("Cells earned", "/userStats/cellsEarned"),
                ("Cells spent", "/userStats/cellsSpent"),
                ("Cells lost", "/userStats/cellsLost"),
                ("Flasks used", "/userStats/healUsed"),
                ("Curses survived", "/userStats/curseSurvived"),
                ("Teleports used", "/userStats/teleportation"),
                ("Chests opened", "/userStats/normalChestOpened"),
                ("Cursed chests opened", "/userStats/cursedChestOpened"),
                ("Daily runs won", "/userStats/dailyRunWon"),
                ("Timed doors reached", "/userStats/timedDoorChallSucceeded"),
                ("No-hit doors reached", "/userStats/perfectKillsChallSucceeded"),
            ],
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(id: &str, cells: i64, on: bool) -> Value {
        json!({"itemId": id, "investedCells": cells, "isNew": false, "unlocked": on})
    }

    #[test]
    fn locking_again_restores_what_the_file_held() {
        let before = vec![at("Bleeder", -2, true), at("Dash", 74, false)];
        let on = with_blueprint(before.clone(), &before, "Dash", true);
        assert_eq!(on[1], at("Dash", -2, true));
        assert_eq!(with_blueprint(on, &before, "Dash", false), before);
        let new = with_blueprint(before.clone(), &before, "Rapier", true);
        assert_eq!(new[2], at("Rapier", -2, true));
        assert_eq!(with_blueprint(new, &before, "Rapier", false), before);
        let off = with_blueprint(before.clone(), &before, "Bleeder", false);
        assert_eq!(off[0], at("Bleeder", 0, false));
        assert_eq!(with_blueprint(off, &before, "Bleeder", true), before);
        let old = vec![at("Bleeder", 0, true)];
        assert_eq!(with_blueprint(old.clone(), &old, "Dash", true)[1], at("Dash", 0, true), "an old save's own way");
    }

    #[test]
    fn names_are_listed_once() {
        for t in [&BLUEPRINTS[..], &RUNES] {
            for (i, a) in t.iter().enumerate() {
                assert!(t[..i].iter().all(|b| b.0 != a.0), "{}", a.0);
            }
        }
    }
}
