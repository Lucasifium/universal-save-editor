//! Screen for Civilization V.

use super::*;

pub fn civ5(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 130, 180);
    let mut sub = vec![cx.int("/Game/Turn").map(|t| trf("Turn {0}", &[&t])).unwrap_or_default()];
    for k in ["Difficulty", "Speed", "Map size", "Map"] {
        if let Some(v) = cx.text(&format!("/Game/{k}")) {
            sub.push(crate::i18n::labelled(crate::i18n::tr_any(k), &v));
        }
    }
    let name = cx.text("/Game/Civilization").unwrap_or_default();
    let civs: Vec<String> = match cx.get("/Civilizations") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Civilizations", k)).collect(),
        _ => vec![],
    };
    let gold = civs.iter().any(|c| cx.get(&format!("{c}/Gold")).is_some());
    hero(ui, accent, &name, &format!("{}  \u{00B7}  Civilization V", sub.join("  \u{00B7}  ")), |ui| {
        if let Some(e) = cx.text("/Game/Current era") {
            fact(ui, "Era", &e, accent);
        }
        if let Some(m) = cx.text("/Game/Mode") {
            fact(ui, "Mode", crate::i18n::tr_any(&m), accent);
        }
        cx.tile(ui, "Last turn", "/Game/Last turn", accent);
    });
    if !civs.is_empty() {
        panel(ui, "Civilizations", |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("civ5_scroll").show_wide(ui, |ui| {
                egui::Grid::new("civ5_grid").num_columns(if gold { 3 } else { 2 }).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                    ui.strong(tr("Civilization"));
                    ui.strong(tr("Played by"));
                    if gold {
                        ui.strong(tr("Gold"));
                    }
                    ui.end_row();
                    for c in &civs {
                        ui.label(cx.text(&format!("{c}/Civilization")).unwrap_or_default());
                        ui.label(crate::i18n::tr_any(&cx.text(&format!("{c}/Played by")).unwrap_or_default()));
                        if gold {
                            let g = format!("{c}/Gold");
                            if cx.get(&g).is_some() {
                                cx.compact(ui, &g, 100.0);
                            } else {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            if !gold {
                ui.weak(tr("Gold shows from the fourth turn on, for games where every civilization's treasury can be told apart."));
            }
        });
    }
    let switches = |cx: &GameCtx, base: &str| -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = match cx.get(base) {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(base, k))).collect(),
            _ => vec![],
        };
        crate::game_ui::sort_by_name(&mut v);
        v
    };
    let wins = switches(cx, "/Victory conditions");
    if !wins.is_empty() {
        panel(ui, "Victory conditions", |ui| {
            crate::game_ui::row_columns(ui, 240.0, wins.len(), |ui, range, _| {
                for (label, p) in &wins[range] {
                    cx.row_fixed(ui, label, p, 130.0, 60.0);
                }
            });
            ui.weak(tr("The game ends on its last turn only while the time victory is on. A last turn of 0 means there is no limit."));
        });
    }
    let options = switches(cx, "/Game options");
    if !options.is_empty() {
        panel(ui, "Game options", |ui| {
            crate::game_ui::row_columns(ui, 300.0, options.len(), |ui, range, _| {
                for (label, p) in &options[range] {
                    cx.row_fixed(ui, label, p, 190.0, 70.0);
                }
            });
            ui.weak(tr("What already happened in the game stays when an option changes."));
        });
    }
}
