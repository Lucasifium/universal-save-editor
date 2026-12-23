//! Screen for Civilization VI.

use super::*;

pub fn civ6(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 160, 60);
    let turn = cx.int("/Game/Turn").map(|t| trf("Turn {0}", &[&t])).unwrap_or_default();
    let mut sub = vec![turn];
    for k in ["Speed", "Map size", "Map"] {
        if let Some(v) = cx.text(&format!("/Game/{k}")) {
            sub.push(crate::i18n::labelled(crate::i18n::tr_any(k), &v));
        }
    }
    let civs: Vec<String> = match cx.get("/Civilizations") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Civilizations", k)).collect(),
        _ => vec![],
    };
    hero(ui, accent, "Civilization VI", &sub.join("  \u{00B7}  "), |ui| {
        let humans = civs.iter().filter(|c| cx.text(&format!("{c}/Played by")).as_deref() == Some("Human")).count();
        fact(ui, "Civilizations", &civs.len().to_string(), accent);
        fact(ui, "Human players", &humans.to_string(), accent);
    });
    panel(ui, "Civilizations", |ui| {
        // Wider than a phone: the table scrolls sideways instead of pushing the panel off the screen.
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("civ6_scroll").show_wide(ui, |ui| {
            let gold = civs.iter().any(|c| cx.get(&format!("{c}/Gold")).is_some());
            egui::Grid::new("civ6_grid").num_columns(if gold { 7 } else { 6 }).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Civilization", "Leader", "Player", "Played by", "Their turn", "Alive", "Gold"] {
                    if h != "Gold" || gold {
                        ui.strong(crate::i18n::tr_any(h));
                    }
                }
                ui.end_row();
                for c in &civs {
                    ui.label(cx.text(&format!("{c}/Civilization")).unwrap_or_default());
                    ui.label(cx.text(&format!("{c}/Leader")).unwrap_or_default());
                    ui.label(cx.text(&format!("{c}/Player")).unwrap_or_default());
                    cx.compact(ui, &format!("{c}/Played by"), 90.0);
                    let t = format!("{c}/Current turn");
                    if cx.get(&t).is_some() {
                        cx.compact(ui, &t, 40.0);
                    } else {
                        ui.label("");
                    }
                    let alive = cx.get(&format!("{c}/Alive")).and_then(Value::as_bool);
                    ui.label(match alive {
                        Some(true) => tr("Yes"),
                        Some(false) => tr("Defeated"),
                        None => "",
                    });
                    if gold {
                        let g = format!("{c}/Gold");
                        if cx.get(&g).is_some() {
                            cx.compact(ui, &g, 80.0);
                        } else {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if civs.iter().any(|c| cx.get(&format!("{c}/Gold")).is_some()) {
            ui.weak(tr("Hand a civilisation to a human or the AI, change whose turn it is (for hotseat or play-by-cloud games when someone drops out), or set its gold. Faith, cities and units are in the packed part of the save, which isn't mapped yet."));
        } else {
            ui.weak(tr("Hand a civilisation to a human or the AI, or change whose turn it is, for hotseat or play-by-cloud games when someone drops out. Gold, faith, cities and units are in the packed part of the save, which isn't mapped yet."));
        }
    });
    let mods: Vec<String> = match cx.get("/Mods") {
        Some(Value::Object(m)) => m.values().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        _ => vec![],
    };
    if !mods.is_empty() {
        panel(ui, "Mods and DLC", |ui| {
            crate::game_ui::row_columns(ui, 300.0, mods.len(), |ui, range, _| {
                for m in &mods[range] {
                    ui.label(without_tags(m)); // i18n-ok: a name or value from the save, or already translated
                }
            });
        });
    }
}

/// A mod's name without the game's colour and icon codes: "[COLOR_GREEN]Marks[ENDCOLOR]" is "Marks".
fn without_tags(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        rest = match after.split_once(']') {
            Some((tag, after)) if tag.starts_with("COLOR") || tag.starts_with("ICON") || tag == "ENDCOLOR" => after,
            _ => {
                out.push('[');
                after
            }
        };
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn civ7(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 125, 70);
    let mut sub = vec![cx.int("/Game/Turn").map(|t| trf("Turn {0}", &[&t])).unwrap_or_default()];
    for k in ["Era", "Speed", "Map size", "Difficulty"] {
        if let Some(v) = cx.text(&format!("/Game/{k}")) {
            sub.push(crate::i18n::labelled(crate::i18n::tr_any(k), &v));
        }
    }
    let civs: Vec<String> = match cx.get("/Civilizations") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Civilizations", k)).collect(),
        _ => vec![],
    };
    hero(ui, accent, "Civilization VII", &sub.join("  \u{00B7}  "), |ui| {
        let humans = civs.iter().filter(|c| cx.text(&format!("{c}/Played by")).as_deref() == Some("Human")).count();
        fact(ui, "Civilizations", &civs.len().to_string(), accent);
        fact(ui, "Human players", &humans.to_string(), accent);
    });
    panel(ui, "Civilizations", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("civ7_scroll").show_wide(ui, |ui| {
            egui::Grid::new("civ7_grid").num_columns(6).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Civilization", "Leader", "Played by", "Alive", "Gold", "Influence"] {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for c in &civs {
                    ui.label(cx.text(&format!("{c}/Civilization")).unwrap_or_default());
                    ui.label(cx.text(&format!("{c}/Leader")).unwrap_or_default());
                    ui.label(crate::i18n::tr_any(&cx.text(&format!("{c}/Played by")).unwrap_or_default()));
                    ui.label(match cx.get(&format!("{c}/Alive")).and_then(Value::as_bool) {
                        Some(true) => tr("Yes"),
                        Some(false) => tr("Defeated"),
                        None => "",
                    });
                    for k in ["Gold", "Influence"] {
                        let p = format!("{c}/{k}");
                        if cx.get(&p).is_some() {
                            cx.compact(ui, &p, 100.0);
                        } else {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Gold and influence are whole numbers up to 8,000,000. Civilizations you haven't met yet are listed too."));
    });
}
