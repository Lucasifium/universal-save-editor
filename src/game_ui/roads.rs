//! SnowRunner: every map's garage, watchtowers and upgrades. BeamNG.drive: the career's skills
//! and what each business thinks of you.

use super::{grid_head, note_edited, panel, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

const SR: &str = "/CompleteSave/SslValue";

/// Region and map names by id: `us_01`, `us_01_01`.
fn names() -> &'static [Vec<&'static str>] {
    static ALL: std::sync::OnceLock<Vec<Vec<&'static str>>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| super::catalog::table(include_str!("ids/snowrunner.tsv")))
}

/// "Michigan" and "Black River" of `level_us_01_01`; nothing for the game's test maps.
fn map_name(level: &str) -> Option<(usize, String)> {
    let id = level.strip_prefix("level_")?;
    let region = names().iter().position(|n| n[0].len() == 5 && id.starts_with(n[0]))?;
    let name = names().iter().find(|n| n[0] == id).map(|n| n[1].to_string());
    let number = id.split('_').nth(2).and_then(|n| n.parse::<u32>().ok())?;
    Some((region, name.unwrap_or_else(|| format!("{} {number}", names()[region][1]))))
}

struct Map {
    level: String,
    region: usize,
    name: String,
    /// Watchtowers still to find.
    dark: Vec<String>,
    towers: usize,
    /// Upgrades still to collect.
    left: Vec<String>,
    upgrades: usize,
}

fn maps(cx: &GameCtx) -> Vec<Map> {
    // Not every map is in both lists.
    let all: std::collections::BTreeSet<&String> =
        ["levelGarageStatuses", "watchPointsData/data"].iter().filter_map(|k| cx.get(&format!("{SR}/{k}"))?.as_object()).flat_map(|m| m.keys()).collect();
    let of = |base: &str, level: &str, done: &dyn Fn(&Value) -> bool| -> (Vec<String>, usize) {
        let p = format!("{SR}/{base}/{level}");
        let Some(m) = cx.get(&p).and_then(Value::as_object) else { return (vec![], 0) };
        (m.iter().filter(|(_, v)| !done(v)).map(|(k, _)| format!("{p}/{}", k.replace('~', "~0").replace('/', "~1"))).collect(), m.len())
    };
    let mut out: Vec<Map> = all
        .into_iter()
        .filter_map(|level| {
            let (region, name) = map_name(level)?;
            let (dark, towers) = of("watchPointsData/data", level, &|v| v != &Value::Bool(false));
            // 0: not found yet, 1: marked on the map, 2: collected.
            let (left, upgrades) = of("upgradesGiverData", level, &|v| !matches!(v.as_i64(), Some(0 | 1)));
            Some(Map { level: level.clone(), region, name, dark, towers, left, upgrades })
        })
        .collect();
    out.sort_by(|a, b| (a.region, &a.level).cmp(&(b.region, &b.level)));
    out
}

fn reveal(cx: &mut GameCtx, m: &Map) {
    for p in &m.dark {
        cx.set(p, true.into());
    }
}

/// Marks a map's upgrades as collected, and keeps the profile's own tally of them right.
fn collect(cx: &mut GameCtx, m: &Map) {
    for p in &m.left {
        cx.set(p, 2.into());
    }
    let tally = format!("{SR}/persistentProfileData/discoveredUpgrades/{}/current", m.level);
    if !m.left.is_empty() && cx.int(&tally).is_some() {
        cx.set(&tally, m.upgrades.into());
    }
}

pub fn snowrunner(ui: &mut Ui, cx: &mut GameCtx) {
    let maps = maps(cx);
    if maps.is_empty() {
        return;
    }
    let garage = |level: &str| format!("{SR}/levelGarageStatuses/{level}");
    panel(ui, tr("Maps"), |ui| {
        let shut: Vec<&Map> = maps.iter().filter(|m| cx.int(&garage(&m.level)) == Some(1)).collect();
        if super::quick_action(ui, tr("Open every garage"), tr("Opens the garage of every map that has one."), !shut.is_empty(), tr("There is nothing left to change.")) {
            for m in shut {
                cx.set(&garage(&m.level), 2.into());
            }
        }
        if super::quick_action(ui, tr("Reveal every watchtower"), tr("Marks every watchtower as found, which uncovers the map around it."), maps.iter().any(|m| !m.dark.is_empty()), tr("There is nothing left to change.")) {
            for m in &maps {
                reveal(cx, m);
            }
        }
        if super::quick_action(ui, tr("Collect every upgrade"), tr("Marks every upgrade hidden on the maps as collected."), maps.iter().any(|m| !m.left.is_empty()), tr("There is nothing left to change.")) {
            for m in &maps {
                collect(cx, m);
            }
        }
        egui::ScrollArea::both().show_list(ui, "sr_maps", 560.0, |ui| {
            egui::Grid::new("sr_maps_grid").num_columns(5).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                for head in [tr("Region"), tr("Map"), tr("Garage"), tr("Watchtowers"), tr("Upgrades")] {
                    grid_head(ui, head);
                }
                ui.end_row();
                for m in &maps {
                    ui.label(names()[m.region][1]); // i18n-ok: the game's own name
                    ui.label(&m.name); // i18n-ok: the game's own name
                    let p = garage(&m.level);
                    let state = [tr("Closed"), tr("Unlocked")];
                    match cx.int(&p) {
                        Some(n @ (1 | 2)) => {
                            let choices: Vec<String> = state.iter().map(|s| (*s).to_string()).collect();
                            if let Some(Value::String(pick)) = choice_editor_named(ui, &p, state[n as usize - 1], &choices, 100.0, &m.name) {
                                cx.set(&p, (if pick == state[1] { 2 } else { 1 }).into());
                            }
                        }
                        _ => {
                            ui.weak("-");
                        }
                    }
                    for (left, all, base, label) in [(&m.dark, m.towers, "watchPointsData/data", tr("Reveal")), (&m.left, m.upgrades, "upgradesGiverData", tr("Collect"))] {
                        ui.horizontal(|ui| {
                            if all == 0 {
                                ui.weak("-");
                                return;
                            }
                            let text = RichText::new(trf("{0} of {1}", &[&(all - left.len()), &all]));
                            let changed = cx.modified(&format!("{SR}/{base}/{}", m.level));
                            if changed {
                                note_edited(ui);
                            }
                            ui.add_sized([64.0, ui.spacing().interact_size.y], egui::Label::new(if changed { text.color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { text }));
                            let r = ui.push_id((base, &m.level), |ui| ui.add_enabled(!left.is_empty(), egui::Button::new(label))).inner;
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !left.is_empty(), format!("{label}, {}", m.name)));
                            if r.clicked() {
                                if base == "upgradesGiverData" {
                                    collect(cx, m);
                                } else {
                                    reveal(cx, m);
                                }
                            }
                        });
                    }
                    ui.end_row();
                }
            });
        });
    });
}

/// "apm-motorsport-dragracing" → "APM, motorsport, dragracing".
fn skill_name(key: &str) -> String {
    let part = |(i, w): (usize, &str)| match (w, i) {
        ("apm" | "bmra" | "fre", _) => w.to_uppercase(),
        ("aiRacing", _) => "AI racing".into(),
        (_, 0) => super::words(w),
        _ => super::words(w).to_lowercase(),
    };
    key.split('-').enumerate().map(part).collect::<Vec<_>>().join(", ")
}

pub fn beamng(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(all) = cx.root.as_object() else { return };
    // What a business thinks of you is held between two limits; a skill only grows.
    let (mut skills, mut standing) = (vec![], vec![]);
    for (k, v) in all.iter().filter(|(k, v)| v["value"].is_number() && !["money", "beamXP"].contains(&k.as_str())) {
        let p = format!("/{}/value", k.replace('~', "~0").replace('/', "~1"));
        match (k.strip_suffix("Reputation"), v["min"].as_f64(), v["max"].as_f64()) {
            (Some(name), Some(lo), Some(hi)) => standing.push((super::words(name), p, Some((lo, hi)))),
            _ => skills.push((skill_name(k), p, None)),
        }
    }
    for (title, mut rows) in [(tr("Skills"), skills), (tr("Reputation"), standing)] {
        if rows.is_empty() {
            continue;
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        panel(ui, title, |ui| {
            let q = super::simple::filter(ui, title, rows.len());
            let rows: Vec<_> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).collect();
            super::row_columns(ui, 380.0, rows.len(), |ui, range, col| {
                egui::Grid::new((title, col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (name, p, limits) in &rows[range] {
                        cx.label_as_is(ui, name, p);
                        cx.editor_named(ui, p, 110.0, name);
                        if let Some((lo, hi)) = limits {
                            ui.weak(trf("{0} to {1}", &[&super::fmt_num(*lo), &super::fmt_num(*hi)]));
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_have_their_names() {
        assert_eq!(map_name("level_us_01_01"), Some((0, "Black River".into())));
        assert_eq!(map_name("level_us_02_03_new"), Some((1, "White Valley".into())));
        assert_eq!(map_name("level_us_15_02"), Some((17, "Quebec 2".into())));
        assert_eq!(map_name("test_zone_color_winter"), None);
        assert_eq!(map_name("level_trial_04_01"), None);
    }

    #[test]
    fn skills_read_as_words() {
        assert_eq!(skill_name("apm-motorsport-timeTrial"), "APM, motorsport, time trial");
    }
}
