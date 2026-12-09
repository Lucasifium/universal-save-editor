//! Fallout 3 and Fallout: New Vegas (`.fos`): the character's bottle caps, experience,
//! karma, S.P.E.C.I.A.L., the points added to each skill and the carried items. Values the save doesn't have (some saves lack a readable
//! inventory or base form) are left out.

use crate::i18n::{tr, trf};
use super::{columns, fact, hero, panel, GameCtx};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, Ui};

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(120, 160, 90);
    let game = cx.text("/Character/Game").unwrap_or_else(|| "Fallout".into());
    // Name and place in the code page the player picked (shown only, never written).
    let header = super::dashboards::HeaderTexts::of(ui, cx);
    let text = |k: &str| header.get(k).or_else(|| cx.text(&format!("/Character/{k}")));
    let mut sub = vec![game];
    for k in ["Place", "Play time"] {
        if let Some(v) = text(k).filter(|v| !v.is_empty()) {
            sub.push(if k == "Place" { v } else { trf("{0} played", &[&v]) });
        }
    }
    let name = text("Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Character".into());
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Bottle caps", "/Character/Bottle caps", accent);
        cx.tile(ui, "Experience", "/Character/Experience", accent);
        cx.tile(ui, "Karma", "/Character/Karma", accent);
        if let Some(l) = cx.int("/Character/Level") {
            fact(ui, "Level", &l.to_string(), accent);
        }
    });
    header.picker(ui);
    columns(ui, 340.0, 2, |ui, i| {
        if i == 0 {
            panel(ui, "S.P.E.C.I.A.L.", |ui| {
                const SPECIAL: [&str; 7] = ["Strength", "Perception", "Endurance", "Charisma", "Intelligence", "Agility", "Luck"];
                super::row_columns(ui, 300.0, SPECIAL.len(), |ui, range, col| {
                    egui::Grid::new(("fo_special", col)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        for n in &SPECIAL[range] {
                            cx.grid_row(ui, n, &format!("/S.P.E.C.I.A.L./{n}"), 70.0);
                        }
                    });
                });
                ui.weak(tr("The perk and trait bonuses on top come from the game."));
            });
        } else {
            panel(ui, "Skills: points added", |ui| {
                let names: Vec<String> = match cx.get("/Skills") {
                    Some(serde_json::Value::Object(m)) => m.keys().cloned().collect(),
                    _ => vec![],
                };
                if names.is_empty() {
                    ui.weak(tr("This save's skills couldn't be read."));
                    return;
                }
                super::row_columns(ui, 300.0, names.len(), |ui, range, col| {
                    egui::Grid::new(("fo_skills", col)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        for n in &names[range] {
                            cx.grid_row(ui, n, &format!("/Skills/{n}"), 70.0);
                        }
                    });
                });
                ui.weak(tr("Points spent at level-up plus books, bobbleheads and perks. The game adds them to each skill's base (from S.P.E.C.I.A.L., +15 when tagged) and stops counting at 100."));
            });
        }
    });
    const TABS: [&str; 8] = ["Weapons", "Apparel", "Aid", "Ammo", "Weapon mods", "Keys", "Misc", "Other"];
    let has = |t: &str| matches!(cx.get(&format!("/Items/{t}")), Some(serde_json::Value::Object(m)) if !m.is_empty());
    let parts: Vec<&str> = TABS.into_iter().filter(|t| has(t)).collect();
    if !parts.is_empty() {
        panel(ui, "Inventory", |ui| {
            let shown: Vec<String> = parts
                .iter()
                .map(|p| match *p {
                    "Weapons" => tr("Weapons"),
                    "Apparel" => tr("Apparel"),
                    "Aid" => tr("Aid"),
                    "Ammo" => tr("Ammo"),
                    "Weapon mods" => tr("Weapon mods"),
                    "Keys" => tr("Keys"),
                    "Misc" => tr("Misc"),
                    _ => tr("Other"),
                })
                .map(str::to_string)
                .collect();
            let t = super::tabs(ui, "fo_items", &shown);
            let base = format!("/Items/{}", parts[t]);
            let q = super::screens2::filter_box(ui, "fo_items_q", tr("item name"));
            let names: Vec<String> = match cx.get(&base) {
                Some(serde_json::Value::Object(m)) => m.keys().cloned().collect(),
                _ => vec![],
            };
            let mut rows: Vec<(String, String)> = names
                .into_iter()
                .filter(|k| q.is_empty() || k.to_lowercase().contains(&q))
                .map(|k| {
                    let at = format!("{base}/{}", crate::json_view::pointer_escape(&k));
                    (k, at)
                })
                .collect();
            super::sort_by_name(&mut rows);
            egui::ScrollArea::vertical().show_list(ui, ("fo_items_s", t), 380.0, |ui| super::fit_rows(ui, cx, ("fo_it", t), &rows, 90.0, 84.0));
            ui.weak(tr("How many of each item the character carries. A stack with condition or other details on it (most weapons and armour) is shown but can't be changed, and neither can keys. Items without a name are shown by the game's item number."));
        });
    }
    let names_at = |cx: &GameCtx, base: &str| -> Vec<(String, String)> {
        match cx.get(base) {
            Some(serde_json::Value::Object(m)) => m.keys().map(|k| (k.clone(), format!("{base}/{}", crate::json_view::pointer_escape(k)))).collect(),
            _ => vec![],
        }
    };
    let (mut owned, mut addable) = (names_at(cx, "/Perks"), names_at(cx, "/Add perks"));
    if !owned.is_empty() {
        owned.sort();
        addable.sort();
        panel(ui, "Perks", |ui| {
            let mut shown = vec![tr("Perks").to_string()];
            if !addable.is_empty() {
                shown.push(tr("Add perks").to_string());
            }
            let t = super::tabs(ui, "fo_perks", &shown);
            let q = super::screens2::filter_box(ui, "fo_perks_q", tr("perk name"));
            let rows: Vec<(String, String)> = [&owned, &addable][t].iter().filter(|(k, _)| q.is_empty() || k.to_lowercase().contains(&q)).cloned().collect();
            egui::ScrollArea::vertical().show_list(ui, ("fo_perks_s", t), 320.0, |ui| super::fit_rows(ui, cx, ("fo_pk", t), &rows, 90.0, 84.0));
            ui.weak(if t == 0 {
                tr("The rank of each perk the character has. A perk with several ranks can be raised to its top rank.")
            } else {
                tr("Regular perks the character doesn't have yet. Choose Add and save; the perk joins the character at rank 1. Level and S.P.E.C.I.A.L. requirements aren't checked. Not yet tried in the game, so keep the backup the editor makes.")
            });
        });
    }
    panel(ui, "About the numbers", |ui| {
        ui.weak(tr("Experience sets the level the game works out; the level shown is from the save's header and catches up when you next gain experience. Karma runs from \u{2212}1000 to 1000."));
    });
    super::screens2::story(ui, cx, accent);
}
