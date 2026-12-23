//! theHunter: Call of the Wild: the animals of a reserve, by species.

use super::{panel, quick_action, tabs, GameCtx};
use crate::fmt::adf_pop::{best_medal, medal, medals as medals_of, species, trophy, MEDALS, PRESSURE};
use crate::fmt::cotw_species::Species;
use crate::i18n::{tr, tr_any, trf};
use crate::json_view::pointer_escape;
use crate::widgets::{choice_editor_named, ScrollLock as _};
use eframe::egui::{self, ScrollArea, Ui};
use serde_json::Value;

struct Animal {
    at: String,
    number: usize,
    male: bool,
    score: f32,
    great: bool,
}

fn animals(cx: &GameCtx, base: &str) -> Vec<Animal> {
    let read = |root: &Value| -> Vec<f64> {
        let list = root.pointer(base).and_then(Value::as_array);
        list.into_iter().flatten().map(|a| a["Trophy score"].as_f64().unwrap_or(0.0)).collect()
    };
    let Some(Value::Array(list)) = cx.get(base) else { return vec![] };
    let mut all: Vec<Animal> = list
        .iter()
        .enumerate()
        .map(|(i, a)| Animal {
            at: format!("{base}/{i}"),
            number: i,
            male: a["Sex"] == "Male",
            score: a["Trophy score"].as_f64().unwrap_or(0.0) as f32,
            great: a["Great One"] == true,
        })
        .collect();
    // The best first, by the scores the file came with, so a row stays where it is while editing.
    let was = read(cx.baseline);
    let score = |a: &Animal| was.get(a.number).copied().unwrap_or(0.0);
    all.sort_by(|a, b| score(b).total_cmp(&score(a)));
    all
}

fn give(cx: &mut GameCtx, s: &Species, a: &Animal, medal: usize) {
    let Some((weight, score)) = trophy(s, a.male, medal, a.number) else { return };
    if a.great != (medal == 5) {
        cx.set(&format!("{}/Great One", a.at), (medal == 5).into());
    }
    cx.set(&format!("{}/Weight", a.at), weight.into());
    cx.set(&format!("{}/Trophy score", a.at), score.into());
}

pub(super) fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let names: Vec<String> = match cx.get("/Animals") {
        Some(Value::Object(m)) => m.iter().filter(|a| a.1.as_array().is_some_and(|l| !l.is_empty())).map(|a| a.0.clone()).collect(),
        _ => vec![],
    };
    if cx.get(PRESSURE).is_none() {
        return;
    }
    let hunted = cx.int(PRESSURE).unwrap_or(0) > 0;
    if quick_action(ui, tr("Clear hunting pressure"), tr("Kills in one place make animals leave it. This clears the marks on the whole map."), hunted, tr("There is no hunting pressure in this reserve.")) {
        cx.set(PRESSURE, 0.into());
    }
    if names.is_empty() {
        return;
    }
    panel(ui, "Animals", |ui| {
        let name = &names[tabs(ui, "cotw_species", &names)];
        let all = animals(cx, &format!("/Animals/{}", pointer_escape(name)));
        let Some(s) = species(name, None) else {
            ui.label(trf("{0} animals", &[&all.len()]));
            ui.weak(tr("The weights and scores of this species are not known yet, so it is only counted."));
            return;
        };
        let medals: Vec<usize> = all.iter().map(|a| medal(s, a.score, a.great)).collect();
        let count = |m: usize| medals.iter().filter(|x| **x == m).count();
        ui.label(trf("Animals: {0}, diamonds: {1}, Great Ones: {2}", &[&all.len(), &count(4), &count(5)]));
        let can: Vec<&Animal> = all.iter().zip(&medals).filter(|(a, m)| **m < 4 && best_medal(s, a.male) >= 4).map(|x| x.0).collect();
        if quick_action(ui, tr("Make them all diamonds"), tr("Raises the weight and trophy score of every animal of this species that can be one. Great Ones stay as they are."), !can.is_empty(), tr("Every animal that can be a diamond is one already.")) {
            can.iter().for_each(|a| give(cx, s, a, 4));
        }
        table(ui, cx, s, &all, &medals);
        ui.weak(tr("Picking a medal sets a weight and a score that earn it. Females without a trophy can't have one."));
        if s.great_one.is_some() {
            ui.weak(tr("Only males can be Great Ones."));
        }
    });
}

fn table(ui: &mut Ui, cx: &mut GameCtx, s: &Species, all: &[Animal], medals: &[usize]) {
    const ROW: f32 = 28.0;
    const WIDTHS: [f32; 5] = [48.0, 96.0, 130.0, 130.0, 170.0];
    let cell = |ui: &mut Ui, w: f32, add: &mut dyn FnMut(&mut Ui)| {
        ui.allocate_ui_with_layout(egui::vec2(w, ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(w);
            add(ui);
        });
    };
    // Older saves have no mark for a Great One.
    let great = all.first().is_some_and(|a| cx.get(&format!("{}/Great One", a.at)).is_some());
    let choices = |male: bool| -> Vec<String> { medals_of(s, male).filter(|m| great || *m != MEDALS[5]).map(str::to_string).collect() };
    let (males, females) = (choices(true), choices(false));
    ScrollArea::horizontal().auto_shrink([false, true]).id_salt("cotw_h").show_locked(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (w, h) in WIDTHS.iter().zip(["#", tr("Sex"), tr("Weight (kg)"), tr("Trophy score"), tr("Medal")]) {
                cell(ui, *w, &mut |ui| {
                    ui.strong(h); // i18n-ok: translated in the list above
                });
            }
        });
        let cap = crate::widgets::list_height(ui, 420.0);
        let height = (all.len() as f32 * ROW + 6.0).clamp(ROW * 3.0, cap.max(ROW * 3.0));
        ScrollArea::vertical().auto_shrink([false, false]).max_height(height).min_scrolled_height(height).id_salt("cotw_animals").show_rows_locked(ui, ROW, all.len(), |ui, range| {
            for i in range {
                let a = &all[i];
                ui.push_id(a.number, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        cell(ui, WIDTHS[0], &mut |ui| {
                            ui.weak((a.number + 1).to_string());
                        });
                        cell(ui, WIDTHS[1], &mut |ui| {
                            ui.label(if a.male { tr("Male") } else { tr("Female") });
                        });
                        for (w, key) in [(WIDTHS[2], "Weight"), (WIDTHS[3], "Trophy score")] {
                            let p = format!("{}/{key}", a.at);
                            cell(ui, w, &mut |ui| match cx.can_edit(&p) {
                                true => crate::widgets::compact(|| cx.editor_named(ui, &p, w - 30.0, &format!("{}, {}", a.number + 1, tr_any(key)))),
                                false => {
                                    ui.weak(cx.num(&p).map(super::fmt_num).unwrap_or_default());
                                }
                            });
                        }
                        cell(ui, WIDTHS[4], &mut |ui| {
                            let now = MEDALS[medals[i]];
                            if best_medal(s, a.male) == 0 || !cx.can_edit(&format!("{}/Weight", a.at)) {
                                ui.weak(tr_any(now));
                                return;
                            }
                            let list = if a.male { &males } else { &females };
                            let picked = choice_editor_named(ui, &format!("cotw_medal_{}", a.number), now, list, WIDTHS[4] - 10.0, tr("Medal"));
                            if let Some(m) = picked.and_then(|v| MEDALS.iter().position(|m| Some(*m) == v.as_str())) {
                                give(cx, s, a, m);
                            }
                        });
                    });
                });
            }
        });
    });
}
