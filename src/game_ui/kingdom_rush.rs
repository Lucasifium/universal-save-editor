//! Kingdom Rush: the skills of each hero, and the upgrades of the two later games.

use super::simple::new_specs::{KR1_HEROES, KRA_HEROES, KRO_HEROES};
use super::tick_groups::{self, Group, Tick};
use super::{panel, quick_action, row_columns, words, GameCtx};
use crate::fmt::kingdom_rush_names::UPGRADES;
use crate::i18n::{tr, tx};
use crate::widgets::{drag_sized, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Map, Value};

/// cap: a skill has three ranks.
const RANKS: i64 = 3;
/// cap: in Alliance a hero starts with the first rank of the ultimate and can add three.
const ULTIMATE: i64 = 4;
/// Experience at which a hero reaches the last level, ten.
const LAST_LEVEL_XP: i64 = 115_300;
const LAST_LEVEL_XP_VENGEANCE: i64 = 400_200;
const LAST_LEVEL: i64 = 10;

struct Skill {
    name: String,
    at: String,
    most: i64,
}

struct Hero {
    name: String,
    /// Where its experience is.
    xp: String,
    /// Where its level is, in the one game that keeps it.
    level: Option<String>,
    skills: Vec<Skill>,
}

fn title(id: &str) -> String {
    let known = [KR1_HEROES, KRO_HEROES, KRA_HEROES].iter().flat_map(|l| l.iter()).find(|(i, _)| *i == id);
    known.map_or_else(|| words(id.trim_start_matches("hero_").trim_start_matches("KR4_HERO_").to_lowercase().as_str()), |k| k.1.to_string())
}

fn heroes(cx: &GameCtx) -> Vec<Hero> {
    let vengeance = cx.get("/veznan").is_some();
    let base = if vengeance { "/heroes" } else { "/heroes/status" };
    let alliance = cx.get("/upgrades/alliance").is_some();
    let Some(all) = cx.get(base).and_then(Value::as_object) else { return vec![] };
    let mut out: Vec<Hero> = all
        .iter()
        .filter_map(|(id, h)| {
            let skills: Vec<Skill> = match h.get("skills")? {
                Value::Object(m) => m
                    .iter()
                    .filter(|(_, v)| v.is_i64())
                    .map(|(k, _)| Skill { name: words(k), at: format!("{base}/{id}/skills/{k}"), most: if alliance && k == "ultimate" { ULTIMATE } else { RANKS } })
                    .collect(),
                Value::Array(a) => a
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| Some(Skill { name: words(s.get("key")?.as_str()?.trim_start_matches("hero_")), at: format!("{base}/{id}/skills/{i}/level"), most: RANKS }))
                    .collect(),
                _ => return None,
            };
            let level = h.get("level").map(|_| format!("{base}/{id}/level"));
            (!skills.is_empty()).then(|| Hero { name: title(id), xp: format!("{base}/{id}/xp"), level, skills })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn number(ui: &mut Ui, cx: &mut GameCtx, at: &str, name: &str, most: i64) {
    let Some(have) = cx.int(at) else { return };
    let mut n = have;
    let drag = crate::number_input::drag_value(&mut n).range(0..=most).clamp_existing_to_range(false).speed(0.05);
    let r = ui.add_enabled_ui(cx.can_edit(at), |ui| drag_sized(ui, [44.0, ui.spacing().interact_size.y], drag)).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if n != have && !super::only_left(&r, have as f64, n as f64, most as f64, 0) {
        cx.set(at, json!(n));
    }
}

/// What is still short of every skill at its last rank, with the experience and level that go with them.
fn missing(cx: &GameCtx, heroes: &[Hero]) -> Vec<(String, i64)> {
    let full = |h: &Hero| if h.level.is_some() { LAST_LEVEL_XP_VENGEANCE } else { LAST_LEVEL_XP };
    let all = heroes.iter().flat_map(|h| h.skills.iter().map(|s| (&s.at, s.most)).chain([(&h.xp, full(h))]).chain(h.level.iter().map(|l| (l, LAST_LEVEL))));
    all.filter(|(at, to)| cx.int(at).is_some_and(|n| n < *to)).map(|(at, to)| (at.clone(), to)).collect()
}

fn master(cx: &mut GameCtx, heroes: &[Hero]) {
    for (at, to) in missing(cx, heroes) {
        cx.set(&at, json!(to));
    }
}

fn skills(ui: &mut Ui, cx: &mut GameCtx) {
    let heroes = heroes(cx);
    if heroes.is_empty() {
        return;
    }
    panel(ui, tr("Hero skills"), |ui| {
        let open = !missing(cx, &heroes).is_empty();
        if quick_action(ui, tr("Max all heroes"), tr("Gives every hero the experience of level 10 and every rank of its skills."), open, tr("There is nothing left to change.")) {
            master(cx, &heroes);
        }
        ui.weak(tr("Ranks are bought with the points a hero earns by leveling up, so raise the experience as well."));
        egui::ScrollArea::vertical().show_list(ui, "kingdom_rush_skills", 520.0, |ui| {
            row_columns(ui, 280.0, heroes.len(), |ui, range, _| {
                for h in &heroes[range] {
                    ui.strong(&h.name); // i18n-ok: a name of the game
                    egui::Grid::new(&h.xp).num_columns(2).striped(true).spacing([14.0, 4.0]).min_col_width(170.0).show(ui, |ui| {
                        if let Some(level) = &h.level {
                            cx.label(ui, tr("Level"), level);
                            number(ui, cx, level, &format!("{}, {}", h.name, tr("Level")), LAST_LEVEL);
                            ui.end_row();
                            cx.label(ui, tr("Experience"), &h.xp);
                            cx.editor(ui, &h.xp, 90.0);
                            ui.end_row();
                        }
                        for s in &h.skills {
                            cx.label_as_is(ui, &s.name, &s.at);
                            ui.horizontal(|ui| {
                                number(ui, cx, &s.at, &format!("{}, {}", h.name, s.name), s.most);
                                ui.weak(format!("/ {}", s.most)); // i18n-ok: a number
                            });
                            ui.end_row();
                        }
                    });
                    ui.add_space(10.0);
                }
            });
        });
    });
}

fn tree_name(tree: &str) -> &'static str {
    match tree {
        "towers" => tx("Towers"),
        "heroes" => tx("Heroes"),
        "reinforcements" => tx("Reinforcements"),
        _ => tx("Alliance"),
    }
}

/// The numbers a list of Alliance holds, in the order they were bought.
fn bought(v: Option<&Value>) -> Vec<i64> {
    let Some(m) = v.and_then(Value::as_object) else { return vec![] };
    (1..=m.len()).filter_map(|i| m.get(&i.to_string())?.as_i64()).collect()
}

fn set_bought(cx: &mut GameCtx, tree: &str, ids: Vec<i64>) {
    let at = format!("/upgrades/{tree}");
    let was = bought(cx.baseline.pointer(&at));
    let ids = if was.len() == ids.len() && ids.iter().all(|i| was.contains(i)) { was } else { ids };
    let list: Map<String, Value> = ids.into_iter().enumerate().map(|(i, id)| ((i + 1).to_string(), json!(id))).collect();
    cx.set(&at, Value::Object(list));
}

fn alliance_upgrades(ui: &mut Ui, cx: &mut GameCtx) {
    let trees: Vec<_> = UPGRADES.iter().filter(|(t, _)| cx.get(&format!("/upgrades/{t}")).is_some_and(Value::is_object)).collect();
    let groups: Vec<Group> = trees
        .iter()
        .map(|(tree, list)| {
            let at = format!("/upgrades/{tree}");
            let (now, was) = (bought(cx.get(&at)), bought(cx.baseline.pointer(&at)));
            let ticks = list.iter().map(|(id, name)| Tick { name: name.to_string(), on: now.contains(id), changed: now.contains(id) != was.contains(id), can_edit: cx.can_edit(&at) }).collect();
            Group { title: tree_name(tree).to_string(), ticks }
        })
        .collect();
    upgrades(ui, cx, &groups, |cx, g, clicked| {
        let (tree, list) = trees[g];
        let mut ids = bought(cx.get(&format!("/upgrades/{tree}")));
        match clicked {
            Some(i) if ids.contains(&list[i].0) => ids.retain(|x| *x != list[i].0),
            Some(i) => ids.push(list[i].0),
            None => {
                let missing: Vec<i64> = list.iter().map(|u| u.0).filter(|id| !ids.contains(id)).collect();
                ids.extend(missing);
            }
        }
        set_bought(cx, tree, ids);
    });
}

fn vengeance_upgrades(ui: &mut Ui, cx: &mut GameCtx) {
    let trees = [("TACTICIAN_", tx("Tactics")), ("HEROES_", tx("Heroes")), ("REINFORCEMENT_ATTK_", tx("Reinforcements")), ("POWER_", tx("Powers"))];
    let ids: Vec<String> = cx.get("/upgrades").and_then(Value::as_object).map(|m| m.iter().filter(|(_, u)| u.get("active").is_some()).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
    let mut at: Vec<Vec<String>> = vec![];
    let mut groups = vec![];
    for (start, name) in trees {
        let mine: Vec<(String, String)> = ids.iter().filter_map(|id| Some((format!("/upgrades/{id}/active"), words(&id.strip_prefix("KR4_UPGRADE_")?.strip_prefix(start)?.to_lowercase())))).collect();
        if mine.is_empty() {
            continue;
        }
        let ticks = mine.iter().map(|(p, name)| Tick { name: name.clone(), on: cx.flag(p), changed: cx.modified(p), can_edit: cx.can_edit(p) }).collect();
        groups.push(Group { title: name.to_string(), ticks });
        at.push(mine.into_iter().map(|m| m.0).collect());
    }
    upgrades(ui, cx, &groups, |cx, g, clicked| match clicked {
        Some(i) => {
            let on = cx.flag(&at[g][i]);
            cx.set(&at[g][i], json!(!on));
        }
        None => {
            for p in &at[g] {
                if !cx.flag(p) {
                    cx.set(p, json!(true));
                }
            }
        }
    });
}

/// Draws the ticks; `change` gets a tree and the upgrade clicked in it, or `None` for all of them.
fn upgrades(ui: &mut Ui, cx: &mut GameCtx, groups: &[Group], change: impl Fn(&mut GameCtx, usize, Option<usize>)) {
    if groups.is_empty() {
        return;
    }
    panel(ui, tr("Upgrades"), |ui| {
        let open = groups.iter().any(|g| g.ticks.iter().any(|t| !t.on));
        if quick_action(ui, tr("Unlock all upgrades"), tr("Ticks every upgrade below, also those your stars would not pay for yet."), open, tr("There is nothing left to change.")) {
            for (g, group) in groups.iter().enumerate() {
                if group.ticks.iter().any(|t| !t.on) {
                    change(cx, g, None);
                }
            }
        }
        if let Some((g, i)) = tick_groups::show(ui, "kingdom_rush_upgrades", groups) {
            change(cx, g, Some(i));
        }
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    skills(ui, cx);
    if cx.get("/veznan").is_some() {
        vengeance_upgrades(ui, cx);
    } else if cx.get("/upgrades/alliance").is_some() {
        alliance_upgrades(ui, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{decode_with, encode, Content, Options};
    use std::path::Path;

    const ALLIANCE: &str = r#"return {
    gems = 100,
    heroes = { selected = "hero_vesper", status = { hero_vesper = { skills = { arrow_storm = 1, ultimate = 1 }, xp = 500 } } },
    upgrades = { alliance = {}, heroes = { 3 }, reinforcements = {}, towers = { 2, 1 } }
}
"#;

    /// Runs `change` on the save, writes it and reads it again.
    fn edited(text: &str, change: impl FnOnce(&mut GameCtx)) -> Value {
        let opts = Options::for_path(Path::new("slot_1.lua"));
        let mut d = decode_with(text.as_bytes(), &opts);
        let Content::Tree(t) = &mut d.content else { panic!("not a tree") };
        let root = (*t.view).clone();
        let mut cx = GameCtx { root: &root, baseline: &root, tree: Some(t), edits: vec![], archive: None, open_entry: None };
        change(&mut cx);
        let edits = std::mem::take(&mut cx.edits);
        for (p, v) in edits {
            t.set(&p, v).unwrap();
        }
        let again = decode_with(&encode(&d.layers, &d.content).unwrap(), &opts);
        let Content::Tree(t) = &again.content else { panic!("not a tree") };
        (*t.view).clone()
    }

    #[test]
    fn alliance_upgrades_can_be_added_and_taken_away() {
        let root = edited(ALLIANCE, |cx| {
            set_bought(cx, "towers", vec![1, 2, 3]);
            set_bought(cx, "alliance", vec![4]);
            set_bought(cx, "heroes", vec![]);
        });
        assert_eq!(bought(root.pointer("/upgrades/towers")), [1, 2, 3]);
        assert_eq!(bought(root.pointer("/upgrades/alliance")), [4]);
        assert!(bought(root.pointer("/upgrades/heroes")).is_empty());
        assert_eq!(root["gems"], 100);
    }

    #[test]
    fn mastering_a_hero_fills_its_skills() {
        let root = edited(ALLIANCE, |cx| {
            let all = heroes(cx);
            assert_eq!(all.len(), 1);
            master(cx, &all);
        });
        let hero = &root["heroes"]["status"]["hero_vesper"];
        assert_eq!((&hero["skills"]["arrow_storm"], &hero["skills"]["ultimate"], &hero["xp"]), (&json!(RANKS), &json!(ULTIMATE), &json!(LAST_LEVEL_XP)));
    }

    #[test]
    fn upgrades_have_their_own_numbers() {
        for (tree, list) in UPGRADES {
            let mut ids: Vec<i64> = list.iter().map(|u| u.0).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), list.len(), "{tree}");
        }
    }
}
