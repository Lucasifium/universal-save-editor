//! NieR:Automata (`SlotData_N.dat`): money, experience, item and material counts, weapon
//! levels and plug-in chips, with a "Max crafting materials" button for the Materials list.

use crate::i18n::{tr, trf};
use super::screens2::value_rows;
use super::screens2::filter_box;
use super::{fact, fmt_num, hero, panel, quick_button, GameCtx};
use crate::fmt::nier::{chip_key, CHIP_SLOTS, LOWEST_COST, NO_CHIP, SETS};
use crate::json_view::pointer_escape;
use crate::widgets::{header_row, sticky_headers, ListBox};
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;

fn rows(cx: &GameCtx, base: &str) -> Vec<(String, String)> {
    match cx.get(base) {
        Some(Value::Object(m)) => {
            let mut v: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{base}/{}", pointer_escape(k)))).collect();
            v.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
            v
        }
        _ => vec![],
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 190, 160);
    let name = cx.text("/Save/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "NieR:Automata".into());
    let mut sub = vec!["NieR:Automata".to_string()];
    if let Some(c) = cx.int("/Save/Chapter") {
        sub.push(trf("chapter {0}", &[&c]));
    }
    if let Some(t) = cx.text("/Save/Play time") {
        sub.push(trf("{0} played", &[&crate::play_time::rewrite(&t)]));
    }
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Money (G)", "/Player/Money", accent);
        cx.tile(ui, "Experience", "/Player/Experience", accent);
        if let Some(xp) = cx.int("/Player/Experience") {
            fact(ui, "Level", &crate::fmt::nier::level_for(xp).to_string(), accent);
        }
    });
    let lists = ["Items", "Materials", "Weapons", "Plug-in chips"];
    let t = super::pages(ui, "nier_tabs", &lists.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    if lists[t] == "Plug-in chips" {
        panel(ui, lists[t], |ui| chips(ui, cx));
        return;
    }
    let base = format!("/{}", lists[t]);
    let r = rows(cx, &base);
    panel(ui, lists[t], |ui| {
        if lists[t] == "Materials" {
            super::crafting::button(super::Game::Nier, ui, cx);
            ui.add_space(4.0);
        }
        if r.is_empty() {
            ui.weak(tr("None in this save."));
            return;
        }
        egui::ScrollArea::vertical().show_list(ui, ("nier", t), 560.0, |ui| value_rows(ui, cx, &format!("nier_{t}"), &r));
        ui.weak(match lists[t] {
            "Weapons" => tr("Set a weapon you don't have to 1 to get it. The highest level is 4. Weapons the story hands out are listed once you have them."),
            "Materials" => tr("Upgrade and selling materials; 99 is the most of one the game holds."),
            _ => tr("Recovery items and boosts go from 0 to 99. Key items and cosmetics show once you have them."),
        });
    });
    ui.weak(trf("Level comes from experience ({0} for level 99).", &[&fmt_num(crate::fmt::nier::LEVEL_XP[98] as f64)]));
}

/// Every chip the save holds, installed ones first in the order of set A, then A to Z, with a
/// button that puts a new chip in the first empty slot.
fn chips(ui: &mut Ui, cx: &mut GameCtx) {
    let at = |n: usize, k: &str| format!("/Chips/{}/{k}", chip_key(n));
    let (mut used, mut free) = (vec![], None);
    for n in 0..CHIP_SLOTS {
        let Some(name) = cx.text(&at(n, "Chip")) else { continue };
        if name == NO_CHIP {
            free = free.or(Some(n));
        } else {
            used.push((n, name));
        }
    }
    let cheaper: Vec<(String, i64)> = used
        .iter()
        .filter_map(|(n, _)| {
            let low = LOWEST_COST[usize::try_from(cx.int(&at(*n, "Level"))?).ok()?.min(8)];
            let p = at(*n, "Storage cost");
            (cx.can_edit(&p) && cx.int(&p)? > low).then_some((p, low))
        })
        .collect();
    if !cheaper.is_empty() && quick_button(ui, tr("Lowest storage cost for all chips"), tr("Gives every chip the smallest storage cost its level can have, so more of them fit.")) {
        for (p, low) in cheaper {
            cx.set(&p, Value::from(low));
        }
    }
    ui.horizontal(|ui| {
        ui.label(trf("{0} of {1} chips", &[&used.len(), &CHIP_SLOTS]));
        if let Some(n) = free {
            if ui.button(tr("Add a chip")).clicked() {
                cx.set(&at(n, "Chip"), Value::from("Weapon Attack Up"));
            }
        }
    });
    let q = filter_box(ui, "nier_chips_q", tr("Type to filter…"));
    let sets = [tr("Set A"), tr("Set B"), tr("Set C")];
    let installed = |cx: &GameCtx, n: usize| SETS.iter().zip(sets).filter(|(s, _)| cx.flag(&at(n, s))).map(|(_, shown)| shown).collect::<Vec<_>>().join(", ");
    // New chips stay on top, where the button that adds them is.
    used.retain(|(_, name)| q.is_empty() || name.to_lowercase().contains(&q));
    let is_new = |cx: &GameCtx, n: usize| cx.baseline.pointer(&at(n, "Chip")).and_then(Value::as_str) == Some(NO_CHIP);
    used.sort_by_key(|(n, _)| (!is_new(cx, *n), *n));
    let area = egui::ScrollArea::both().show_list(ui, "nier_chips", 420.0, |ui| {
        egui::Grid::new("nier_chip_grid").num_columns(4).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
            header_row(ui, "nier_chips", [tr("Chip"), tr("Level"), tr("Storage cost"), tr("Installed in")]);
            for (n, _) in used {
                for (k, w) in [("Chip", 200.0), ("Level", 60.0), ("Storage cost", 60.0)] {
                    let p = at(n, k);
                    if cx.get(&p).is_some() {
                        cx.compact(ui, &p, w);
                    } else {
                        ui.label("");
                    }
                }
                ui.weak(installed(cx, n)); // i18n-ok: translated above
                ui.end_row();
            }
        });
    });
    sticky_headers(ui, "nier_chips", area.inner_rect);
    ui.weak(tr("Levels go from 0 to 8. An installed chip can only grow into room the set already uses, so take it out in the game first."));
}
