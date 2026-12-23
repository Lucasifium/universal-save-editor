//! Screen for Mass Effect 2 / 3.

use super::*;

pub fn mass_effect(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 60, 50);
    let first = cx.text("/Shepard/First name").filter(|s| !s.is_empty()).unwrap_or_else(|| "Shepard".into());
    let class = cx.text("/Shepard/Class").unwrap_or_default();
    let game = cx.text("/Save/Game").unwrap_or_default();
    let played = cx.num("/Save/Seconds played").unwrap_or(0.0);
    let mut sub = vec![];
    if !class.is_empty() {
        sub.push(words(class.trim_end_matches("NonCombat")));
    }
    if let Some(o) = cx.text("/Shepard/Origin") {
        sub.push(o);
    }
    if let Some(r) = cx.text("/Shepard/Reputation") {
        sub.push(r);
    }
    sub.push(trf("{0} hours", &[&format!("{:.1}", played / 3600.0)]));
    sub.push(game);
    hero(ui, accent, &format!("{first} Shepard"), &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Level", "/Shepard/Level", accent);
        cx.tile(ui, "Experience", "/Shepard/Experience", accent);
        cx.tile(ui, "Talent points", "/Shepard/Talent points", accent);
        cx.tile(ui, "Difficulty", "/Save/Difficulty", accent);
        cx.tile(ui, "Origin", "/Shepard/Origin", accent);
        cx.tile(ui, "Reputation", "/Shepard/Reputation", accent);
        cx.tile(ui, "Paragon", "/Shepard/Paragon", accent);
        cx.tile(ui, "Renegade", "/Shepard/Renegade", accent);
        cx.tile(ui, "Reputation points", "/Shepard/Reputation points", accent);
    });
    panel(ui, "Resources", |ui| {
        let rows: Vec<(String, String)> = match cx.get("/Resources") {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join("/Resources", k))).collect(),
            _ => vec![],
        };
        value_rows(ui, cx, "me_res", &rows);
        if cx.get("/Resources/Omni-gel").is_none() {
            ui.weak(tr("Element zero, iridium, palladium and platinum are Mass Effect 2's minerals; Mass Effect 3 keeps them at 0."));
        }
    });
    power_list(ui, cx, "/Powers", "me_pow", accent);
    power_upgrades(ui, cx, "", "me_upg");
    let weapons: Vec<String> = match cx.get("/Weapons") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !weapons.is_empty() {
        panel(ui, "Weapons", |ui| {
            let rows: Vec<(String, String)> = weapons.iter().map(|w| (words(w), format!("{}/Spare ammo", join("/Weapons", w)))).collect();
            value_rows(ui, cx, "me_w", &rows);
            ui.weak(tr("Spare ammo for each weapon Shepard carries."));
        });
    }
    let parts: Vec<String> = match cx.get("/Items") {
        Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.as_object().is_some_and(|o| !o.is_empty())).map(|(k, _)| k.clone()).collect(),
        _ => vec![],
    };
    if !parts.is_empty() {
        panel(ui, "Inventory", |ui| {
            let t = tabs(ui, "me_items", &parts);
            let base = join("/Items", &parts[t]);
            let q = filter_box(ui, "me_items_q", tr("Type to filter…"));
            let rows: Vec<(String, String)> = match cx.get(&base) {
                Some(Value::Object(m)) => m.keys().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&base, k))).collect(),
                _ => vec![],
            };
            egui::ScrollArea::vertical().show_list(ui, "me_items_s", 380.0, |ui| value_rows(ui, cx, &format!("me_it{t}"), &rows));
            ui.weak(tr("Each item's level (I\u{2013}X). Items without a name are upgrades and ammo, shown by the game's item number."));
        });
    }
    let squad: Vec<String> = match cx.get("/Squad") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !squad.is_empty() {
        panel(ui, "Squad", |ui| {
            let t = tabs(ui, "me_squad", &squad);
            let base = join("/Squad", &squad[t]);
            ui.horizontal_wrapped(|ui| {
                for (label, k) in [("Level", "Level"), ("Talent points", "Talent points"), ("Grenades", "Grenades")] {
                    let p = join(&base, k);
                    if cx.get(&p).is_some() {
                        cx.label(ui, label, &p);
                        cx.editor(ui, &p, 70.0);
                        ui.add_space(10.0);
                    }
                }
            });
            power_list(ui, cx, &format!("{base}/Powers"), &format!("me_sq{t}"), accent);
            power_upgrades(ui, cx, &base, &format!("me_squ{t}"));
            power_list(ui, cx, &format!("{base}/Talents"), &format!("me_sqt{t}"), accent);
        });
    }
    ui.weak(tr("Power ranks run 0\u{2013}4 in Mass Effect 2 and 0\u{2013}6 in Mass Effect 3 and up to 12 in Mass Effect 1; an evolved power shows up as its own entry."));
    story(ui, cx, accent);
}

/// Mass Effect 2 and 3 story flags (loyalty, romance, who lived, imported choices) and the
/// numbers beside them, by section.
pub(crate) fn story(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    let flags = keys(cx, "/Story flags");
    let numbers = keys(cx, "/Story numbers");
    if flags.is_empty() && numbers.is_empty() {
        return;
    }
    panel(ui, "Story", |ui| story_guard(ui, |ui| {
        let q = filter_box(ui, "me_story", tr("loyal, romance, dead\u{2026}"));
        let mut sections = flags.clone();
        for n in &numbers {
            if !sections.contains(n) {
                sections.push(n.clone());
            }
        }
        for sec in &sections {
            let fb = join("/Story flags", sec);
            let nb = join("/Story numbers", sec);
            let hit = |k: &String| q.is_empty() || k.to_lowercase().contains(&q) || sec.to_lowercase().contains(&q);
            let f: Vec<String> = keys(cx, &fb).into_iter().filter(hit).collect();
            let n: Vec<String> = keys(cx, &nb).into_iter().filter(hit).collect();
            if f.is_empty() && n.is_empty() {
                continue;
            }
            let on = f.iter().filter(|k| cx.flag(&join(&fb, k))).count();
            let title = if f.is_empty() { sec.clone() } else { trf("{0}  ({1} of {2} on)", &[&sec, &on, &f.len()]) };
            egui::CollapsingHeader::new(title).id_salt(("me_story", sec)).open(if q.is_empty() { None } else { Some(true) }).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for k in &f {
                        cx.chip(ui, k, &join(&fb, k), accent);
                    }
                });
                if !n.is_empty() {
                    let rows: Vec<(String, String)> = n.iter().map(|k| (k.clone(), join(&nb, k))).collect();
                    value_rows(ui, cx, &format!("me_story_{sec}"), &rows);
                }
            });
        }
        ui.weak(tr("Click a flag to turn it on or off. These are the game's own story records: changing one doesn't replay the scene behind it, and flags that contradict each other (alive and dead, two romances) can confuse later scenes, so change few at a time and keep the backup."));
    }));
}

/// Mass Effect 3: which of the two upgrades a power has at ranks 4, 5 and 6, for the powers
/// that have reached rank 4.
fn power_upgrades(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str) {
    let all = format!("{base}/Power upgrades");
    let powers: Vec<(String, f64)> = keys(cx, &all)
        .into_iter()
        .filter_map(|k| {
            let rank = cx.get(&join(&format!("{base}/Powers"), &k))?.as_f64()?;
            (rank >= 4.0).then_some((k, rank))
        })
        .collect();
    if powers.is_empty() {
        return;
    }
    ui.push_id(id, |ui| {
        panel(ui, "Power upgrades", |ui| {
            egui::ScrollArea::horizontal().id_salt("table").show_wide(ui, |ui| {
                egui::Grid::new("upgrades").striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Power"));
                    for n in 4..=6 {
                        ui.strong(trf("Rank {0}", &[&n]));
                    }
                    ui.end_row();
                    for (k, rank) in &powers {
                        ui.label(words(k));
                        for n in 4..=6 {
                            let p = format!("{}/Rank {n}", join(&all, k));
                            if *rank >= f64::from(n) && cx.get(&p).is_some() {
                                cx.compact(ui, &p, 150.0);
                            } else {
                                ui.weak("\u{2013}");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("A power gains one of two upgrades at ranks 4, 5 and 6. Pick one for every rank it has reached. The save only numbers them, so look at the power in the game to see which is which."));
        });
    });
}

fn power_list(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str, accent: Color32) {
    let names: Vec<String> = match cx.get(base) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => return,
    };
    if names.is_empty() {
        return;
    }
    let game = cx.text("/Save/Game").unwrap_or_default();
    let max = if game.contains("ME1") || game.contains("2008") {
        Some(12.0)
    } else if game.contains('3') {
        Some(6.0)
    } else if game.contains('2') {
        Some(4.0)
    } else {
        None
    };
    ui.push_id(id, |ui| {
        panel(ui, "Powers", |ui| {
            columns(ui, 320.0, names.len(), |ui, i| {
                match max {
                    // cap: power ranks: 12 in ME1, 4 in ME2, 6 in ME3
                    Some(m) => cx.capped_attribute(ui, &words(&names[i]), &join(base, &names[i]), m, accent),
                    None => cx.attribute_open(ui, &words(&names[i]), &join(base, &names[i])),
                }
            });
        });
    });
}
