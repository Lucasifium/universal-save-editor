//! Screen for Final Fantasy X.

use super::*;

pub fn ffx(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 140, 220);
    hero(ui, accent, "Final Fantasy X", "Party", |ui| {
        cx.tile(ui, "Gil", "/Party/Gil", accent);
    });
    const COLS: [&str; 12] = ["HP", "Max HP", "MP", "Max MP", "Strength", "Defense", "Magic", "Magic defense", "Agility", "Luck", "Evasion", "Accuracy"];
    const BASE: [&str; 10] = [
        "Base max HP", "Base max MP", "Base strength", "Base defense", "Base magic", "Base magic defense", "Base agility", "Base luck",
        "Base evasion", "Base accuracy",
    ];
    const GROW: [&str; 4] = ["AP", "Sphere levels", "Overdrive gauge", "Overdrive mode"];
    let pages = ["Party".to_string(), "Abilities".into(), "Overdrives".into(), "Items".into(), "Equipment".into(), "Monster Arena".into()];
    match crate::game_ui::pages(ui, "ffx_tab", &pages) {
        0 => {
            for group in ["Characters", "Aeons"] {
                let who = keys(cx, &join("", group));
                if who.is_empty() {
                    continue;
                }
                for (title, cols) in [(group.to_string(), &COLS[..]), (if group == "Aeons" { trf("{0}: bonuses", &[&crate::i18n::tr_any(group)]) } else { trf("{0}: starting values", &[&crate::i18n::tr_any(group)]) }, &BASE[..]), (trf("{0}: growth", &[&crate::i18n::tr_any(group)]), &GROW[..])] {
                    panel(ui, &title, |ui| {
                        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt(("ffx_s", &title)).show_wide(ui, |ui| {
                            egui::Grid::new(("ffx_g", &title)).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                                ui.label("");
                                for h in cols {
                                    ui.strong(tr_any(COLS.iter().find(|c| c.eq_ignore_ascii_case(h.trim_start_matches("Base "))).unwrap_or(h)));
                                }
                                ui.end_row();
                                for w in &who {
                                    let p = join(&join("", group), w);
                                    ui.label(w); // i18n-ok: a name or value from the save, or already translated
                                    for k in cols {
                                        let w = if k.contains("mode") { 110.0 } else if k.contains("HP") || *k == "AP" { 72.0 } else { 46.0 };
                                        if cx.get(&join(&p, k)).is_some() {
                                            cx.compact(ui, &join(&p, k), w);
                                        } else {
                                            ui.label("");
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                        });
                    });
                }
            }
            ui.weak(tr("Stats are as the Sphere Grid has raised them (255 is the most). HP above 9999 needs Break HP Limit. The game works the totals out again from a character's starting values or an aeon's bonuses, so raise both by the same amount. Sphere levels are the moves left to spend on the Sphere Grid."));
        }
        1 => ffx_flags(ui, cx, "/Abilities", tr("ability"), accent, true),
        2 => {
            ffx_flags(ui, cx, "/Overdrives", tr("overdrive"), accent, false);
            ffx_flags(ui, cx, "/Overdrive modes", tr("overdrive mode"), accent, false);
        }
        3 => {
            panel(ui, "Items", |ui| {
                let slots = keys(cx, "/Items");
                if crate::game_ui::quick_button(ui, tr("Set every stack to 99"), tr("Raises the count of each item you already hold to 99.")) {
                    for s in &slots {
                        let p = join("/Items", s);
                        if cx.text(&join(&p, "Item")).is_some_and(|t| t != "(empty)") {
                            cx.set(&join(&p, "Count"), Value::from(99));
                        }
                    }
                }
                let cols = ((ui.available_width() / 330.0).floor() as usize).clamp(1, 3);
                let per = slots.len().div_ceil(cols).max(1);
                ui.columns(cols, |cs| {
                    for (c, chunk) in slots.chunks(per).enumerate() {
                        let ui = &mut cs[c];
                        egui::Grid::new(("ffx_items", c)).striped(true).spacing([8.0, 3.0]).show(ui, |ui| {
                            for s in chunk {
                                let p = join("/Items", s);
                                ui.weak(s.trim_start_matches("Slot "));
                                cx.compact(ui, &join(&p, "Item"), 190.0);
                                cx.compact(ui, &join(&p, "Count"), 46.0);
                                ui.end_row();
                            }
                        });
                    }
                });
                ui.weak(tr("Pick an item for an empty slot and give it a count to add it. Keep each item in one slot only."));
            });
            let keys = keys(cx, "/Key items");
            if !keys.is_empty() {
                panel(ui, "Key items", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for k in &keys {
                            cx.chip(ui, k, &join("/Key items", k), accent);
                        }
                    });
                    ui.weak(tr("Story items: holding one early doesn't play the scene that normally gives it. The Al Bhed primers aren't listed."));
                });
            }
        }
        4 => ffx_gear(ui, cx),
        _ => {
            panel(ui, "Monster Arena", |ui| {
                let regions = keys(cx, "/Monster Arena");
                if crate::game_ui::quick_button(ui, tr("Capture 10 of every fiend"), tr("Sets every area's fiends to 10 captured. The arena's own creations are left alone.")) {
                    for r in &regions {
                        if r.contains("Conquest") || r == "Original" {
                            continue;
                        }
                        for m in keys(cx, &join("/Monster Arena", r)) {
                            cx.set(&join(&join("/Monster Arena", r), &m), Value::from(10));
                        }
                    }
                }
                for r in &regions {
                    let base = join("/Monster Arena", r);
                    let rows: Vec<(String, String)> = keys(cx, &base).into_iter().map(|m| (m.clone(), join(&base, &m))).collect();
                    egui::CollapsingHeader::new(r).id_salt(("ffx_arena", r)).show(ui, |ui| value_rows(ui, cx, &format!("ffx_arena_{r}"), &rows));
                }
                ui.weak(tr("How many of each fiend the Monster Arena holds (10 at most). The conquest and original entries are the arena's creations: 1 means unlocked."));
            });
        }
    }
}

/// Final Fantasy X: one party member's weapons and armor, with their slots and abilities.
fn ffx_gear(ui: &mut Ui, cx: &mut GameCtx) {
    let who = keys(cx, "/Add equipment");
    let who = if who.is_empty() { keys(cx, "/Equipment") } else { who };
    if who.is_empty() {
        return;
    }
    panel(ui, "Equipment", |ui| {
        let who = &who[crate::game_ui::name_tabs(ui, "ffx_gear_who", &who).min(who.len() - 1)];
        ui.add_space(4.0);
        ui.weak(tr("Save after adding a piece and it joins the list, ready for abilities. The gear of Seymour and the aeons isn't listed."));
        for kind in ["Weapons", "Armor"] {
            ui.add_space(6.0);
            ui.strong(crate::i18n::tr_any(kind));
            let base = format!("/Equipment/{who}/{kind}");
            let pieces = keys(cx, &base);
            egui::ScrollArea::horizontal().id_salt(("ffx_gear_s", kind)).show_wide(ui, |ui| {
                egui::Grid::new(("ffx_gear", who, kind)).num_columns(6).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    ui.strong(tr("Slots"));
                    for n in 1..5 {
                        ui.strong(trf("Ability {0}", &[&n]));
                    }
                    ui.end_row();
                    for piece in &pieces {
                        let p = join(&base, piece);
                        ui.horizontal(|ui| {
                            let (slot, name) = piece.split_once(' ').unwrap_or(("", piece));
                            ui.weak(slot); // i18n-ok: a number
                            ui.label(name); // i18n-ok: a name or value from the save, or already translated
                            if cx.flag(&join(&p, "Worn")) {
                                ui.weak(tr("Equipped"));
                            }
                        });
                        cx.compact(ui, &join(&p, "Slots"), 40.0);
                        for n in 1..5 {
                            cx.compact(ui, &join(&p, &format!("Ability {n}")), 180.0);
                        }
                        // A piece needs a slot for each ability it carries.
                        let used = (1..5).filter(|n| cx.text(&join(&p, &format!("Ability {n}"))).is_some_and(|t| t != "Empty")).count();
                        if cx.modified(&p) && cx.num(&join(&p, "Slots")).is_some_and(|s| s < used as f64) {
                            cx.set(&join(&p, "Slots"), Value::from(used));
                        }
                        ui.end_row();
                    }
                });
            });
            let add = format!("/Add equipment/{who}/{}", kind.trim_end_matches('s'));
            if cx.get(&add).is_some() {
                ui.horizontal(|ui| {
                    ui.label(tr("Add a plain one with four empty slots"));
                    cx.compact(ui, &add, 130.0);
                });
            }
        }
    });
}

/// Chips for on/off records grouped as `base/<who>/<name>` or `base/<who>/<group>/<name>`.
fn ffx_flags(ui: &mut Ui, cx: &mut GameCtx, base: &str, what: &str, accent: Color32, nested: bool) {
    let who = keys(cx, base);
    if who.is_empty() {
        return;
    }
    panel(ui, base.trim_start_matches('/'), |ui| {
        for w in &who {
            let wb = join(base, w);
            let groups: Vec<(String, String)> =
                if nested { keys(cx, &wb).into_iter().map(|g| (g.clone(), join(&wb, &g))).collect() } else { vec![(String::new(), wb.clone())] };
            let all: Vec<String> = groups.iter().flat_map(|(_, gb)| keys(cx, gb).into_iter().map(|k| join(gb, &k)).collect::<Vec<_>>()).collect();
            let on = all.iter().filter(|p| cx.flag(p)).count();
            egui::CollapsingHeader::new(trf("{0}  ({1} of {2})", &[w, &on, &all.len()])).id_salt((base, w)).show(ui, |ui| {
                if ui.button(trf("Learn every {0}", &[&what])).clicked() {
                    for p in &all {
                        cx.set(p, Value::from(1));
                    }
                }
                for (g, gb) in &groups {
                    if !g.is_empty() {
                        ui.strong(crate::i18n::tr_any(g));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for k in keys(cx, gb) {
                            cx.chip(ui, &k, &join(gb, &k), accent);
                        }
                    });
                }
            });
        }
    });
}
