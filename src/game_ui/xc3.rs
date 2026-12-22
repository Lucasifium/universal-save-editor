//! Xenoblade Chronicles 2 and 3: one list for each character (weapon points and class ranks),
//! and the lists of each NieR Replicant slot,
//! drawn below the screens in `simple/specs.rs`.

use super::screens2::value_rows;
use super::{name_tabs, panel, tabs, GameCtx};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use eframe::egui::Ui;
use serde_json::Value;

pub fn class_ranks(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Set a class at 0 to 1 to unlock it. Ranks stop at 10 until the class is ascended in the game, then at 20. Classes nobody has yet come with their hero.");
    per_character(ui, cx, "/Class ranks", &tr("Class ranks"), &about);
}

pub fn weapon_points(ui: &mut Ui, cx: &mut GameCtx) {
    per_character(ui, cx, "/Weapon points", &tr("Weapon points"), &tr("The points left to spend on arts. Only the weapons a driver has used are listed."));
}

/// A panel with a tab for each character in the group at `path`, and that character's values.
fn per_character(ui: &mut Ui, cx: &mut GameCtx, path: &str, title: &str, about: &str) {
    let Some(Value::Object(m)) = cx.get(path) else { return };
    let groups: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{path}/{}", pointer_escape(k)))).collect();
    grouped(ui, cx, path, title, about, &groups);
}

/// A panel with a tab for each `(name, pointer)` group, and that group's values A to Z.
pub(super) fn grouped(ui: &mut Ui, cx: &mut GameCtx, id: &str, title: &str, about: &str, groups: &[(String, String)]) {
    if groups.is_empty() {
        return;
    }
    let names: Vec<String> = groups.iter().map(|g| g.0.clone()).collect();
    panel(ui, title, |ui| {
        let base = &groups[tabs(ui, id, &names).min(names.len() - 1)].1;
        group(ui, cx, id, base, about);
    });
}

/// The values of the group at `base`, A to Z, and a line about them.
fn group(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, about: &str) {
    let Some(Value::Object(m)) = cx.get(base) else { return };
    let mut rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{base}/{}", pointer_escape(k)))).collect();
    rows.sort();
    value_rows(ui, cx, id, &rows);
    if !about.is_empty() {
        ui.weak(about); // i18n-ok: translated by the callers
    }
}

/// Kingdom Hearts Birth by Sleep: the commands, with a tab for each kind.
pub fn birth_by_sleep(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Pick a level for a command you don't have to add it to the command list, ready for a deck. A command that carries an ability can't be raised here, because reaching its top level in the game is what teaches the ability. If you have several of one command, the best one is shown.");
    per_character(ui, cx, "/Commands", tr("Commands"), about);
}

/// Final Fantasy XIII: weapons and abilities with a tab for each party member, and accessories.
pub fn ff13(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Pick a level for one you don't have to add it. If you have several of the same kind, the best one is shown.");
    let names = |cx: &GameCtx, path: &str| match cx.get(path) {
        Some(Value::Object(m)) => m.keys().cloned().collect::<Vec<String>>(),
        _ => vec![],
    };
    let owners = names(cx, "/Weapons");
    if !owners.is_empty() {
        panel(ui, tr("Weapons"), |ui| {
            let who = &owners[name_tabs(ui, "ff13_weapons", &owners).min(owners.len() - 1)];
            group(ui, cx, "ff13_weapons", &format!("/Weapons/{who}"), about);
        });
    }
    if !names(cx, "/Accessories").is_empty() {
        panel(ui, tr("Accessories"), |ui| group(ui, cx, "ff13_accessories", "/Accessories", about));
    }
    let learners = names(cx, "/Abilities");
    if !learners.is_empty() {
        panel(ui, tr("Abilities"), |ui| {
            let who = &learners[name_tabs(ui, "ff13_abilities", &learners).min(learners.len() - 1)];
            super::ff12::ticks(ui, cx, &format!("/Abilities/{who}"), tr("Learn all abilities"));
            ui.weak(tr("Abilities of roles this character doesn't have yet are left out."));
        });
    }
}

/// Yakuza 0: what each man owns, the pocket circuit parts, the weapon materials and the hostesses.
pub fn yakuza0(ui: &mut Ui, cx: &mut GameCtx) {
    const MEN: [&str; 2] = ["Kiryu", "Majima"];
    if cx.get("/Items").is_none() {
        return;
    }
    let men = MEN.map(String::from);
    panel(ui, tr("Items"), |ui| {
        let who = MEN[name_tabs(ui, "y0_items", &men).min(1)];
        let about = tr("How many are in the item box, which you can open at a phone booth. Set a number for something you don't have to add it.");
        group(ui, cx, "y0_items", &format!("/Items/{who}"), about);
    });
    for (key, title, all) in [
        ("Weapons", tr("Weapons"), tr("Get all weapons")),
        ("Gear", tr("Gear"), tr("Get all gear")),
        ("Fishing rods and darts", tr("Fishing rods and darts"), tr("Get all rods and darts")),
    ] {
        panel(ui, title, |ui| {
            let who = MEN[name_tabs(ui, &format!("y0_{key}"), &men).min(1)];
            super::ff12::ticks(ui, cx, &format!("/{key}/{who}"), all);
            if key != "Fishing rods and darts" {
                ui.weak(tr("What you add goes into the item box. The ones you already have can't be taken away here."));
            }
        });
    }
    panel(ui, tr("Pocket circuit"), |ui| super::ff12::ticks(ui, cx, "/Pocket circuit", tr("Get all parts")));
    if cx.get("/Crafting materials").is_some() {
        panel(ui, tr("Crafting materials"), |ui| {
            super::crafting::offer(super::Game::Yakuza0, ui, cx);
            group(ui, cx, "y0_materials", "/Crafting materials", tr("Majima's materials for the weapon workshop."));
        });
    }
    if cx.get("/Hostesses").is_some() {
        panel(ui, tr("Hostesses"), |ui| {
            let about = tr("Experience of the hostesses at Majima's cabaret club. The platinum hostesses reach level 40 at 1,800,000, the others level 30 at 800,000. Only the ones you have hired are listed.");
            group(ui, cx, "y0_hostesses", "/Hostesses", about);
        });
    }
}

/// NieR Replicant: a panel for each kind of thing carried, with a tab for each used slot.
pub fn replicant(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("") else { return };
    let slots: Vec<String> = m.iter().filter(|(_, v)| v.get("Weapons").is_some()).map(|(k, _)| k.clone()).collect();
    for (key, title, about) in [
        ("Weapons", tr("Weapons"), tr("Pick a level for a weapon you don't have to add it. Weapons you own can't be taken away.")),
        ("Recovery items", tr("Recovery items"), ""),
        ("Seeds and crops", tr("Seeds and crops"), ""),
        ("Bait and fish", tr("Bait and fish"), ""),
    ] {
        let groups: Vec<(String, String)> = slots.iter().map(|s| (s.clone(), format!("/{s}/{key}"))).collect();
        grouped(ui, cx, &format!("replicant_{key}"), title, about, &groups);
    }
}
