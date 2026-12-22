//! X4: Foundations (`.xml.gz` saves, opened as XML): the player's credits. The game keeps
//! them in three places (the save's info line, the player faction's account and the
//! `money_player` statistic); the box below writes all three.

use crate::i18n::{tr, trf};
use super::{fact, hero, panel, GameCtx};
use eframe::egui::{Color32, Ui};
use serde_json::{json, Value};

const ACCENT: Color32 = Color32::from_rgb(80, 190, 230);

pub fn is_x4(root: &Value) -> bool {
    // X Rebirth's saves have the same layout but no game id; X4 writes id="X4".
    let id = root.pointer("/savegame/info/game/@id").and_then(Value::as_str);
    id.is_some_and(|i| i.eq_ignore_ascii_case("X4")) && root.pointer("/savegame/info/player/@money").is_some() && root.pointer("/savegame/info/game/@build").is_some() && (root.pointer("/savegame/factions").is_some() || root.pointer("/savegame/universe/factions").is_some())
}

/// Pointers of every place that holds the player's credits.
fn money_paths(cx: &GameCtx) -> Vec<String> {
    let mut v = vec!["/savegame/info/player/@money".to_string()];
    // Real saves keep the factions under `universe` and the statistics under `stats`.
    for base in ["/savegame/factions/faction", "/savegame/universe/factions/faction"] {
        match cx.get(base) {
            Some(Value::Array(a)) => {
                for (i, f) in a.iter().enumerate() {
                    if f.pointer("/@id").and_then(Value::as_str) == Some("player") {
                        v.push(format!("{base}/{i}/account/@amount"));
                    }
                }
            }
            Some(f) if f.pointer("/@id").and_then(Value::as_str) == Some("player") => v.push(format!("{base}/account/@amount")),
            _ => {}
        }
    }
    for base in ["/savegame/statistics/stat", "/savegame/stats/stat"] {
        match cx.get(base) {
            Some(Value::Array(a)) => {
                for (i, s) in a.iter().enumerate() {
                    if s.pointer("/@id").and_then(Value::as_str) == Some("money_player") {
                        v.push(format!("{base}/{i}/@value"));
                    }
                }
            }
            Some(s) if s.pointer("/@id").and_then(Value::as_str) == Some("money_player") => v.push(format!("{base}/@value")),
            _ => {}
        }
    }
    v.retain(|p| cx.get(p).is_some());
    v
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let name = cx.text("/savegame/info/player/@name").unwrap_or_default();
    let sub = cx.text("/savegame/info/save/@name").unwrap_or_default();
    hero(ui, ACCENT, if name.is_empty() { "X4: Foundations" } else { &name }, &sub, |ui| {
        cx.tile(ui, "Credits", "/savegame/info/player/@money", ACCENT);
        if let Some(b) = cx.text("/savegame/info/game/@version") {
            fact(ui, "Game version", &b, ACCENT);
        }
    });
    let paths = money_paths(cx);
    if paths.is_empty() {
        return;
    }
    panel(ui, "Credits", |ui| {
        let now = cx.int(&paths[0]).unwrap_or(0);
        ui.label(trf("The save keeps the player's credits in {0} places; these are the values as the game stores them.", &[&(paths.len())]));
        let mut buf = ui.memory_mut(|m| *m.data.get_temp_mut_or_insert_with(ui.id().with("x4money"), || now));
        ui.horizontal(|ui| {
            crate::widgets::drag(ui, eframe::egui::DragValue::new(&mut buf).speed(1000.0).range(0..=i64::MAX / 4));
            if super::quick_button(ui, tr("Set credits everywhere"), "") {
                for p in &paths {
                    cx.set(p, json!(buf));
                }
            }
        });
        ui.memory_mut(|m| m.data.insert_temp(ui.id().with("x4money"), buf));
        for p in paths.iter().skip(1) {
            ui.horizontal(|ui| {
                let of = if p.contains("/faction") { tr("Your faction's account") } else { tr("Statistics") };
                ui.label(of); // i18n-ok: translated above
                cx.editor_named(ui, p, 120.0, of);
            });
        }
        ui.weak(tr("Ships, stations and wares are in the Advanced tab."));
    });
}
