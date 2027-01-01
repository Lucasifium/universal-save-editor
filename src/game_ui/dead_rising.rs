//! Dead Rising (2016 PC), Dead Rising 2 and Off the Record: the survivor's level, PP and
//! level-up stats.

use crate::i18n::{tr, trf};
use super::{hero, panel, GameCtx};
use crate::fmt::dead_rising::{DR1_ALL_SKILLS, DR2_CARDS, DR2_STAT_NAMES, KIND_OTR};
use eframe::egui::{Color32, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(200, 45, 40);

pub fn dead_rising(ui: &mut Ui, cx: &mut GameCtx) {
    let sub = cx.text("/Save/Area").map(|a| trf("Saved in area {0}", &[&a])).unwrap_or_default();
    hero(ui, ACCENT, "Dead Rising", &sub, |ui| {
        cx.tile(ui, "Level", "/Frank/Level", ACCENT);
        cx.tile(ui, "PP", "/Frank/PP", ACCENT);
    });
    panel(ui, "Frank", |ui| {
        if super::quick_button(ui, tr("Level 50 with full health"), "") {
            cx.set("/Frank/Level", Value::from(50));
            cx.set("/Frank/Max health", Value::from(12_000));
            cx.set("/Frank/Skills", Value::from(DR1_ALL_SKILLS));
        }
        // Health on the left, skills on the right where there is room.
        super::columns(ui, 340.0, 2, |ui, col| {
            if col == 0 {
                cx.row_fixed(ui, "Max health", "/Frank/Max health", 120.0, 90.0);
                ui.weak(tr("1000 per health block: 4000 at level 1, 12000 at level 50."));
            } else {
                let skills = cx.int("/Frank/Skills").unwrap_or(0);
                ui.label(trf("Skills learned: {0} of 21", &[&(skills.count_ones())]));
                if ui.add_enabled(skills != DR1_ALL_SKILLS && cx.can_edit("/Frank/Skills"), eframe::egui::Button::new(tr("Unlock all skills"))).clicked() {
                    cx.set("/Frank/Skills", Value::from(DR1_ALL_SKILLS));
                }
            }
        });
        ui.weak(tr("Level and PP are kept separately in the save, so change them together."));
    });
}

pub fn dead_rising2(ui: &mut Ui, cx: &mut GameCtx) {
    let otr = cx.tree.is_some_and(|t| t.kind_name == KIND_OTR);
    let (title, who) = if otr {
        ("Dead Rising 2: Off the Record", "/Frank".to_string())
    } else {
        // Dead Rising 2 keeps three save slots in one file.
        let slots: Vec<usize> = (1..=3).filter(|n| cx.get(&format!("/Slot {n}")).is_some()).collect();
        let names: Vec<String> = slots.iter().map(|n| trf("Slot {0}", &[n])).collect();
        let Some(&n) = slots.get(super::tabs(ui, "dr2_slot", &names)) else { return };
        ("Dead Rising 2", format!("/Slot {n}"))
    };
    let p = |k: &str| format!("{who}/{k}");
    hero(ui, ACCENT, title, "", |ui| {
        for k in ["Level", "PP", "Money"] {
            cx.tile(ui, k, &p(k), ACCENT);
        }
    });
    if cx.get("/Locked to an account").is_some() {
        ui.weak(tr(crate::fmt::LOCKED_TO_ACCOUNT));
    }
    panel(ui, "Level-up stats", |ui| {
        for (k, _, _) in DR2_STAT_NAMES.iter().skip(3) {
            cx.attribute_open(ui, k, &p(k));
        }
        if cx.can_edit(&p("Level")) && super::quick_button(ui, tr("Max level and stats"), "") {
            for (k, _, hi) in DR2_STAT_NAMES {
                if k != "PP" && k != "Money" {
                    cx.set(&p(k), Value::from(hi));
                }
            }
        }
        let cards: Vec<String> = (1..=DR2_CARDS).map(|i| p(&format!("Combo card flags/{i}"))).collect();
        if cx.can_edit(&cards[0]) {
            let missing: Vec<&String> = cards.iter().filter(|c| cx.int(c) == Some(0)).collect();
            if ui.add_enabled(!missing.is_empty(), eframe::egui::Button::new(tr("Unlock all combo cards"))).clicked() {
                for c in missing {
                    cx.set(c, Value::from(1));
                }
            }
        }
        ui.weak(tr("Health and item slots count blocks and slots; attack, speed and throwing count upgrades."));
    });
}
