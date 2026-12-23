//! Star Wars: Knights of the Old Republic 1 and 2. `SAVEGAME.sav` (and an auto-save's
//! `pifo.ifo`) shows the player and the party members; `PARTYTABLE.res` shows credits, party
//! XP and KOTOR II's influence, components and chemicals. Values come from `fmt::kotor`.

use crate::i18n::{tr, trf};
use crate::fmt::kotor::{item_name, for_any_jedi};
use crate::widgets::ListBox;
use super::{columns, hero, panel, tabs, GameCtx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

/// Lightsaber gold on the hero band, a cool blue for the bars.
const GOLD: Color32 = Color32::from_rgb(230, 190, 40);
const BLUE: Color32 = Color32::from_rgb(70, 150, 230);
const RED: Color32 = Color32::from_rgb(200, 60, 50);

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

fn keys(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

fn list(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        _ => vec![],
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get("/Story flags").is_some() || cx.get("/Story numbers").is_some() {
        hero(ui, GOLD, &short_game_or(cx), "Story variables", |_| {});
        super::screens2::story(ui, cx, GOLD);
        return;
    }
    if cx.get("/Party/Credits").is_some() {
        party_table(ui, cx);
    } else {
        save(ui, cx);
    }
}

fn short_game_or(cx: &GameCtx) -> String {
    let g = short_game(cx);
    if g.is_empty() { "Knights of the Old Republic".into() } else { g }
}

fn short_game(cx: &GameCtx) -> String {
    let g = cx.text("/Save/Game").unwrap_or_default();
    g.trim_start_matches("Star Wars: ").to_string()
}

fn is_second(cx: &GameCtx) -> bool {
    cx.text("/Save/Game").is_some_and(|g| g.ends_with("II"))
}

fn party_table(ui: &mut Ui, cx: &mut GameCtx) {
    let mut sub = vec![];
    if let Some(p) = cx.text("/Save/Player") {
        sub.push(p);
    }
    if let Some(h) = cx.num("/Save/Hours played") {
        sub.push(trf("{0} hours", &[&format!("{:.1}", h)]));
    }
    sub.push(tr("Party table").into());
    hero(ui, GOLD, &short_game(cx), &sub.join("  \u{00B7}  "), |ui| {
        for (label, p) in [("Credits", "/Party/Credits"), ("Party XP", "/Party/Party XP"), ("Components", "/Party/Components"), ("Chemicals", "/Party/Chemicals")] {
            cx.tile(ui, label, p, GOLD);
        }
    });
    let names = keys(cx, "/Influence");
    if !names.is_empty() {
        panel(ui, "Influence", |ui| {
            columns(ui, 320.0, names.len(), |ui, i| {
                let p = join("/Influence", &names[i]);
                if cx.get(&p).is_some_and(Value::is_number) {
                    // cap: influence runs 0 to 100
                    cx.capped_attribute(ui, &names[i], &p, 100.0, BLUE);
                } else {
                    ui.horizontal(|ui| {
                        ui.add_sized([110.0, 22.0], egui::Label::new(RichText::new(&names[i]).weak()).truncate());
                        ui.weak(tr("not met yet"));
                    });
                }
            });
            ui.weak(tr("0\u{2013}100. High influence opens a companion's conversations and can turn them towards your side of the Force."));
        });
    }
    let members = list(cx, "/Party/In the party");
    let avail = list(cx, "/Party/Available");
    panel(ui, "Party", |ui| {
        ui.label(trf("With you: {0}", &[&(if members.is_empty() { tr("nobody").to_string() } else { members.join(", ") })]));
        if !avail.is_empty() {
            ui.label(trf("Can join: {0}", &[&(avail.join(", "))]));
        }
    });
    ui.weak(tr("Stats of the player and the party members are in SAVEGAME.sav in the same save folder."));
}

fn save(ui: &mut Ui, cx: &mut GameCtx) {
    let mut people: Vec<(String, String)> = vec![];
    if cx.get("/Player").is_some() {
        let n = cx.text("/Player/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Player".into());
        people.push((n, "/Player".into()));
    }
    for k in keys(cx, "/Party") {
        people.push((k.clone(), join("/Party", &k)));
    }
    let mut sub = vec![short_game(cx)];
    for p in ["/Save/Area", "/Save/Module"] {
        if let Some(t) = cx.text(p).filter(|t| !t.is_empty()) {
            sub.push(t);
            break;
        }
    }
    let title = cx.text("/Player/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Your party".into());
    hero(ui, GOLD, &title, &sub.join("  \u{00B7}  "), |ui| {
        for (label, p) in [("Experience", "/Player/Experience"), ("Skill points", "/Player/Skill points"), ("Level", "/Player/Level")] {
            if cx.can_edit(p) {
                cx.tile(ui, label, p, GOLD);
            } else if let Some(v) = cx.text(p) {
                super::fact(ui, label, &v, GOLD);
            }
        }
    });
    if cx.get("/Player").is_none() && cx.text("/Save/Player file").is_some() {
        panel(ui, "Player", |ui| {
            ui.label(tr("This auto-save keeps the player in pifo.ifo, which the game loads instead of the copies in SAVEGAME.sav. Open pifo.ifo from the same folder to edit the player."));
        });
    }
    if people.is_empty() {
        return;
    }
    let names: Vec<String> = people.iter().map(|p| p.0.clone()).collect();
    let t = tabs(ui, "kotor_who", &names);
    let base = people[t].1.clone();
    sheet(ui, cx, &base, t);
    let items = list(cx, "/Inventory");
    if !items.is_empty() {
        panel(ui, tr("Party inventory"), |ui| {
            let second = is_second(cx);
            let named = |tag: &str| {
                let (code, copy) = tag.split_once(" (").unwrap_or((tag, ""));
                let name = item_name(code, second).unwrap_or(code);
                if copy.is_empty() { name.to_string() } else { format!("{name} ({copy}") }
            };
            let mut stacks: Vec<(String, String)> = keys(cx, "/Items").into_iter().map(|k| (named(&k), join("/Items", &k))).collect();
            stacks.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
            if stacks.is_empty() {
                let mut all: Vec<String> = items.iter().map(|i| named(i)).collect();
                all.sort();
                ui.label(all.join(", "));
                return;
            }
            let q = super::simple::filter(ui, "kotor_inv_filter", stacks.len());
            stacks.retain(|s| q.is_empty() || s.0.to_lowercase().contains(&q));
            egui::ScrollArea::vertical().show_list(ui, "kotor_inv_s", 360.0, |ui| {
                super::columns(ui, 340.0, stacks.len(), |ui, i| {
                    cx.row_fixed(ui, &stacks[i].0, &stacks[i].1, 240.0, 56.0);
                });
            });
            ui.weak(tr("How many of each item is in the stack. The game may cut a stack back to what the item allows; items can't be added or removed here."));
        });
    }
    ui.add_space(6.0);
    ui.weak(tr("Credits, party XP, influence, components and chemicals are in PARTYTABLE.res in the same save folder."));
}

fn sheet(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: usize) {
    ui.push_id(("kotor_sheet", id), |ui| {
        let classes = cx.text(&join(base, "Classes")).unwrap_or_default();
        let level = cx.int(&join(base, "Level"));
        ui.horizontal_wrapped(|ui| {
            if !classes.is_empty() {
                ui.label(RichText::new(&classes).strong().color(crate::theme::fg(ui, GOLD)));
            }
            if let Some(l) = level {
                ui.label(trf("Level {0}", &[&l]));
            }
        });
        ui.add_space(4.0);
        if base != "/Player" {
            ui.horizontal_wrapped(|ui| {
                cx.tile(ui, "Experience", &join(base, "Experience"), GOLD);
                cx.tile(ui, "Skill points", &join(base, "Skill points"), GOLD);
            });
            ui.add_space(6.0);
        }
        columns(ui, 360.0, 2, |ui, i| {
            if i == 0 {
                panel(ui, "Attributes", |ui| {
                    for k in ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"] {
                        cx.attribute_open(ui, k, &join(&join(base, "Attributes"), k));
                    }
                    ui.add_space(4.0);
                    // cap: alignment runs 0 to 100
                    cx.capped_attribute(ui, "Alignment", &join(base, "Alignment"), 100.0, BLUE);
                    ui.weak(tr("Alignment: 0 is the dark side, 100 the light side."));
                });
            } else {
                panel(ui, "Vitality and the Force", |ui| {
                    let h = join(base, "Health");
                    egui::Grid::new("kotor_hp").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label("");
                        for h in ["Current", "Max", "Base"] {
                            ui.weak(crate::i18n::tr_any(h));
                        }
                        ui.end_row();
                        for (a, b, c) in [("Current HP", "Max HP", "Base HP"), ("Current FP", "Max FP", "Base FP")] {
                            ui.label(RichText::new(&a[8..]).strong().color(if a.ends_with("HP") { RED } else { BLUE }));
                            for k in [a, b, c] {
                                cx.compact(ui, &join(&h, k), 70.0);
                            }
                            ui.end_row();
                        }
                    });
                    ui.weak(tr("Hit points and Force points; max includes bonuses, base is before them."));
                });
            }
        });
        let sk = join(base, "Skills");
        let names = keys(cx, &sk);
        if !names.is_empty() {
            panel(ui, "Skills", |ui| {
                columns(ui, 300.0, names.len(), |ui, i| {
                    cx.attribute_open(ui, &names[i], &join(&sk, &names[i]));
                });
                ui.weak(tr("Ranks put into each skill (attribute bonuses and items add to them in the game)."));
            });
        }
        for (group, title, every) in [("Feats", tr("Feats"), false), ("Force powers", tr("Force powers"), true)] {
            abilities(ui, cx, &join(base, group), title, every);
        }
    });
}

/// A tick box for every feat, or for every Force power, of one character.
fn abilities(ui: &mut Ui, cx: &mut GameCtx, base: &str, title: &'static str, every: bool) {
    let all: Vec<(String, bool)> = match cx.get(base) {
        Some(Value::Object(m)) => m.iter().map(|(k, v)| (k.clone(), v == &Value::Bool(true))).collect(),
        _ => return,
    };
    panel(ui, title, |ui| {
        ui.horizontal(|ui| {
            ui.label(trf("{0} of {1}", &[&all.iter().filter(|a| a.1).count(), &all.len()]));
            let left: Vec<&String> = all.iter().filter(|a| !a.1 && for_any_jedi(&a.0)).map(|a| &a.0).collect();
            if every && ui.add_enabled(!left.is_empty(), egui::Button::new(tr("Learn every Force power"))).on_hover_text(tr("Lightsaber forms and powers that belong to certain characters stay as they are.")).clicked() {
                for n in left {
                    cx.set(&join(base, n), true.into());
                }
            }
        });
        let q = super::simple::filter(ui, base, all.len());
        let rows: Vec<&(String, bool)> = all.iter().filter(|a| q.is_empty() || a.0.to_lowercase().contains(&q)).collect();
        let shown: Vec<(String, bool, bool)> = rows.iter().map(|a| (a.0.clone(), a.1, cx.modified(&join(base, &a.0)))).collect();
        egui::ScrollArea::vertical().show_list(ui, ("kotor_abilities", title), 320.0, |ui| {
            if let Some(n) = super::worldbox::ticks(ui, title, &shown) {
                cx.set(&join(base, &rows[n].0), (!rows[n].1).into());
            }
        });
        if !every {
            ui.weak(tr("Feats meant for another class or for droids can be ticked too, but may do nothing."));
        }
    });
}
