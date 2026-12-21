//! Pokémon fan games made with Pokémon Essentials before v19: trainer, badges, party, PC boxes
//! and bag. It shares its panels with the Infinite Fusion screen.

use super::infinite_fusion::{badges_panel, bag_panel, boxes_panel, len, nature_label, nickname_row, stats_table, ACCENT};
use super::{columns, fact, hero, meter, panel, quick_button, GameCtx};
use crate::fmt::essentials::{MAX_NICKNAME, NATURES};
use crate::fmt::essentials_classic::{self as classic, Info, Parts, Species};
use crate::i18n::{tr, trf, tx};
use crate::widgets;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;
use std::sync::Arc;

/// Label and stored stat, by place in the IV and EV lists; Speed is fourth there and last here.
const STATS: [(usize, &str, &str); 6] = [(0, tx("HP"), "@totalhp"), (1, tx("Atk"), "@attack"), (2, tx("Def"), "@defense"), (4, tx("Sp. Atk"), "@spatk"), (5, tx("Sp. Def"), "@spdef"), (3, tx("Speed"), "@speed")];

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(at) = classic::parts(cx.root) else { return };
    let info: Option<Arc<Info>> = cx.tree.and_then(|t| t.attachment()).and_then(|a| a.downcast().ok());
    let info = info.as_deref();
    let Parts { trainer, bag, storage, global } = &at;
    let name = cx.text(&format!("{trainer}/@name")).unwrap_or_else(|| "Trainer".into());
    let mut sub = vec![];
    if let Some(id) = cx.int(&format!("{trainer}/@id")) {
        sub.push(trf("ID No. {0}", &[&format!("{:05}", id & 0xFFFF)]));
    }
    let badges = format!("{trainer}/@badges");
    let won = (0..len(cx, &badges)).filter(|i| cx.flag(&format!("{badges}/{i}"))).count();
    sub.push(trf("{0} badges", &[&won]));
    let money = format!("{trainer}/@money");
    let coins = global.as_ref().map(|g| format!("{g}/@coins"));
    let party = format!("{trainer}/@party");
    hero(ui, ACCENT, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Money", &money, ACCENT);
        if let Some(c) = &coins {
            cx.tile(ui, "Coins", c, ACCENT);
        }
        fact(ui, "Party", &format!("{} / 6", len(cx, &party)), ACCENT);
    });
    let party: Vec<String> = (0..len(cx, &party)).map(|i| format!("{party}/{i}")).collect();
    if quick_button(ui, tr("Max IVs (party)"), tr("Sets every IV of the Pokémon in the party to 31; their stats are worked out again")) {
        for p in party.iter().flat_map(|m| (0..6).map(move |i| format!("{m}/@iv/{i}"))) {
            if cx.can_edit(&p) {
                cx.set(&p, Value::from(31));
            }
        }
    }
    panel(ui, "Trainer", |ui| {
        let mut rows = vec![("Name", format!("{trainer}/@name"), 160.0), ("Money", money, 120.0)];
        rows.extend(coins.map(|c| ("Coins", c, 120.0)));
        cx.value_grid(ui, "ess_trainer", &rows);
    });
    badges_panel(ui, cx, &badges, &[]);
    panel(ui, "Party", |ui| {
        if party.is_empty() {
            ui.weak(tr("No Pokémon in the party."));
        }
        columns(ui, 340.0, party.len(), |ui, i| mon_card(ui, cx, info, &party[i], &format!("ess_party{i}")));
    });
    let title = |cx: &GameCtx, m: &str| {
        cx.int(&format!("{m}/@species"))?;
        let lv = known(cx, info, m).map_or_else(String::new, |(_, l)| format!("\nLv {l}"));
        Some((format!("{}{lv}", species(cx, info, m)), cx.flag(&format!("{m}/@shinyflag"))))
    };
    boxes_panel(ui, cx, &format!("{storage}/@boxes"), title, |ui, cx, m, id| mon_card(ui, cx, info, m, id));
    let pockets = format!("{bag}/@pockets");
    bag_panel(ui, cx, &pockets, |ui, cx, t| {
        let p = format!("{pockets}/{t}");
        let n = len(cx, &p);
        if n == 0 {
            ui.weak(tr("Nothing in this pocket."));
            return;
        }
        egui::Grid::new(("ess_bag", t)).num_columns(2).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            for i in 0..n {
                let item = cx.int(&format!("{p}/{i}/0")).unwrap_or(0);
                cx.label(ui, &trf("Item {0}", &[&item]), &format!("{p}/{i}/1"));
                cx.editor_named(ui, &format!("{p}/{i}/1"), 60.0, &trf("Item {0}", &[&item]));
                ui.end_row();
            }
        });
        ui.weak(tr("The save only keeps the number of each item. The names are in the game's own files."));
    });
}

/// The species, where its stats show the game uses the National Dex for it, and its level.
fn known(cx: &GameCtx, info: Option<&Info>, m: &str) -> Option<(Species, i64)> {
    let s = info?.species(m, cx.get(m)?)?;
    Some((s, s.level(cx.int(&format!("{m}/@exp"))?)))
}

fn species(cx: &GameCtx, info: Option<&Info>, m: &str) -> String {
    known(cx, info, m).map_or_else(|| cx.text(&format!("{m}/@name")).unwrap_or_default(), |(s, _)| s.name().to_string())
}

fn mon_card(ui: &mut Ui, cx: &mut GameCtx, info: Option<&Info>, m: &str, id: &str) {
    let f = |k: &str| format!("{m}/{k}");
    let known = known(cx, info, m);
    egui::Frame::none().fill(super::inset_fill(ui, ACCENT)).rounding(10.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let (sp, nick) = (species(cx, info, m), cx.text(&f("@name")).unwrap_or_default());
            ui.label(RichText::new(&nick).size(crate::theme::size::PANEL).strong());
            if sp != nick {
                ui.weak(sp); // i18n-ok: a name or value from the save, or already translated
            }
        });
        let number = cx.int(&f("@species")).unwrap_or(0);
        ui.label(RichText::new(trf("Pokémon number {0}", &[&number])).size(crate::theme::size::CAPTION).color(ui.visuals().weak_text_color()));
        if let (Some(c), Some(t)) = (cx.num(&f("@hp")), cx.num(&f("@totalhp")).filter(|&t| t > 0.0)) {
            meter(ui, "HP", c, t, Color32::from_rgb(80, 180, 90));
        }
        egui::Grid::new((id, "main")).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            nickname_row(ui, cx, m, MAX_NICKNAME.1, false);
            if let Some((s, level)) = known {
                level_row(ui, cx, &f("@exp"), s, level);
            }
            cx.grid_row(ui, "Exp. Points", &f("@exp"), 110.0);
            if let Some(n) = cx.get(m).and_then(classic::nature) {
                ui.label(tr("Nature"));
                ui.label(nature_label(NATURES[n]));
                ui.end_row();
            }
            cx.grid_row(ui, "Happiness", &f("@happiness"), 60.0);
            if cx.can_edit(&f("@shinyflag")) {
                cx.grid_row(ui, "Shiny", &f("@shinyflag"), 60.0);
            }
        });
        if known.is_none() {
            ui.weak(tr("This Pokémon isn't one of the main games', or this game changed it, so its level isn't shown and its stats change when it next levels up."));
        }
        ui.add_space(4.0);
        stats_table(ui, cx, m, id, STATS.map(|(i, label, stat)| (i.to_string(), label, stat)));
        let moves: Vec<(i64, String)> = (0..4).map(|i| f(&format!("@moves/{i}"))).filter_map(|p| Some((cx.int(&format!("{p}/@id")).filter(|n| *n > 0)?, p))).collect();
        if !moves.is_empty() {
            ui.add_space(4.0);
            super::fit_grid(ui, (id, "moves"), 3, [10.0, 3.0]).show(ui, |ui| {
                super::grid_head(ui, &tr("Move"));
                super::grid_head(ui, &tr("PP"));
                super::grid_head(ui, &tr("PP Ups"));
                ui.end_row();
                for (n, p) in moves {
                    ui.label(trf("Move {0}", &[&n]));
                    cx.compact(ui, &format!("{p}/@pp"), 40.0);
                    cx.compact(ui, &format!("{p}/@ppup"), 32.0);
                    ui.end_row();
                }
            });
        }
    });
    ui.add_space(6.0);
}

/// The level, which these games work out from the Exp. Points each time they need it.
fn level_row(ui: &mut Ui, cx: &mut GameCtx, exp: &str, s: Species, level: i64) {
    let c = if cx.modified(exp) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
    ui.label(RichText::new(tr("Level")).color(c));
    let opts = widgets::EditOpts { spoken: Some("Level"), ..Default::default() };
    let v = Value::from(level);
    let edit = ui.horizontal(|ui| widgets::value_editor_ex(ui, &format!("{exp}#level"), &v, cx.can_edit(exp), 60.0, &opts)).inner.edit;
    ui.end_row();
    if let Some(n) = edit.and_then(|v| v.as_i64()).map(|n| n.clamp(1, 100)).filter(|n| *n != level) {
        cx.set(exp, Value::from(s.exp(n)));
    }
}
