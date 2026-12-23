//! Screen for Persona 5 Royal.

use super::*;

pub fn p5r(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(220, 30, 40);
    hero(ui, accent, "Persona 5 Royal", "Joker", |ui| {
        cx.tile(ui, "Money", "/Joker/Money", accent);
        cx.tile(ui, "Level", "/Joker/Level", accent);
        cx.tile(ui, "Experience", "/Joker/Experience", accent);
        cx.tile(ui, "HP", "/Joker/HP", accent);
        cx.tile(ui, "SP", "/Joker/SP", accent);
    });
    let pages = ["Phantom Thieves".to_string(), "Compendium".into(), "Confidants and social stats".into(), "Items".into()];
    match crate::game_ui::pages(ui, "p5r_tab", &pages) {
        0 => p5r_party(ui, cx),
        1 => persona_compendium(ui, cx, "", accent),
        2 => p5r_bonds(ui, cx),
        _ => p5r_items(ui, cx),
    }
}

/// A Persona game's compendium (in `base`): a chip per Persona, on when it's registered.
pub(super) fn persona_compendium(ui: &mut Ui, cx: &mut GameCtx, base: &str, accent: Color32) {
    let list = join(base, "Compendium");
    let mut all = keys(cx, &list);
    all.sort_by_key(|k| k.to_lowercase());
    if all.is_empty() {
        return;
    }
    let left: Vec<String> = all.iter().map(|k| join(&list, k)).filter(|p| !cx.flag(p) && cx.can_edit(p)).collect();
    if crate::game_ui::quick_action(ui, tr("Register every Persona"), tr("Fills the compendium. Personas you already have there keep their level and skills."), !left.is_empty(), tr("Every Persona is already registered.")) {
        for p in &left {
            cx.set(p, Value::Bool(true));
        }
    }
    let on = all.iter().filter(|k| cx.flag(&join(&list, k))).count();
    panel(ui, &trf("Compendium ({0} of {1})", &[&on, &all.len()]), |ui| {
        let q = filter_box(ui, "persona_compendium_q", tr("e.g. Jack Frost"));
        let shown: Vec<&String> = all.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).collect();
        if shown.is_empty() {
            ui.weak(tr("None match."));
        }
        egui::ScrollArea::vertical().show_list(ui, "persona_compendium", 420.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                for k in shown {
                    cx.chip_as_is(ui, k, &join(&list, k), accent);
                }
            });
        });
        ui.weak(tr("Click a Persona to register it as it starts out, ready to summon from the compendium. The ones already registered stay as they are."));
    });
}

fn p5r_bonds(ui: &mut Ui, cx: &mut GameCtx) {
    let social: Vec<(String, String)> = ["Knowledge", "Charm", "Proficiency", "Guts", "Kindness"]
        .iter()
        .filter(|k| cx.get(&join("/Social stats", k)).is_some())
        .map(|k| (crate::i18n::tr_any(k).to_string(), join("/Social stats", k)))
        .collect();
    if !social.is_empty() {
        panel(ui, "Social stats", |ui| {
            value_rows(ui, cx, "p5r_social", &social);
            ui.weak(tr("Points in each social stat; the game works out the rank from them (0 to 999)."));
        });
    }
    let who = keys(cx, "/Confidants");
    if !who.is_empty() {
        panel(ui, "Confidants", |ui| {
            egui::ScrollArea::vertical().show_list(ui, "p5r_conf_s", 360.0, |ui| {
                egui::Grid::new("p5r_conf").striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    ui.strong(tr("Rank"));
                    ui.strong(tr("Points"));
                    ui.end_row();
                    for w in &who {
                        let base = join("/Confidants", w);
                        ui.label(w); // i18n-ok: a name from the game
                        cx.compact(ui, &join(&base, "Rank"), 52.0);
                        cx.compact(ui, &join(&base, "Points"), 60.0);
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("Only Confidants already met are listed. Ranks go to 10; ranks the story raises (Igor, Morgana, Caroline and Justine, Mishima, Yoshida and Sae) are shown, not changed. Raising a rank skips its scenes and the abilities they give may not unlock."));
        });
    }
}

fn p5r_items(ui: &mut Ui, cx: &mut GameCtx) {
    const ORDER: [&str; 9] = ["Consumables", "Materials and treasures", "Skill cards", "Melee weapons", "Guns", "Armour", "Accessories", "Outfits", "Key items"];
    crafting::offer(Game::P5r, ui, cx);
    persona_items(ui, cx, "", "p5r_items", &ORDER, tr("How many of each item you carry (up to 99; outfits 0 or 1). Key items are shown, not changed. Items the name list doesn't know show by their item number."));
}

/// The bag in `base`: a tab per kind of item in `order`, a filter and a count for each item.
pub(super) fn persona_items(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str, order: &[&str], note: &str) {
    let bag = join(base, "Items");
    let mut parts: Vec<String> = keys(cx, &bag).into_iter().filter(|k| !keys(cx, &join(&bag, k)).is_empty()).collect();
    if parts.is_empty() {
        return;
    }
    // Keep the game's order of the lists rather than A-Z.
    parts.sort_by_key(|p| order.iter().position(|o| o == p).unwrap_or(order.len()));
    panel(ui, "Items", |ui| {
        let names: Vec<String> = parts
            .iter()
            .map(|p| match p.strip_suffix(" weapons") {
                Some("Protagonist") => trf("{0} weapons", &[&tr("Protagonist")]),
                Some(who) if cx.get(&join("/Party", who)).is_some() => trf("{0} weapons", &[&who]),
                _ => crate::i18n::tr_any(p).to_string(),
            })
            .collect();
        let t = tabs(ui, id, &names);
        let base = join(&bag, &parts[t]);
        let q = filter_box(ui, &format!("{id}_q"), tr("Type to filter…"));
        let held = egui::Id::new((id, "held"));
        let mut only = ui.data(|d| d.get_temp::<bool>(held)).unwrap_or(false);
        if ui.checkbox(&mut only, tr("Only items you have")).changed() {
            ui.data_mut(|d| d.insert_temp(held, only));
        }
        let rows: Vec<(String, String)> = match cx.get(&base) {
            Some(Value::Object(m)) => m
                .iter()
                .filter(|(k, v)| (q.is_empty() || k.to_lowercase().contains(&q)) && (!only || v.as_u64() != Some(0)))
                .map(|(k, _)| (k.clone(), join(&base, k)))
                .collect(),
            _ => vec![],
        };
        egui::ScrollArea::vertical().show_list(ui, (id, "s", t), 380.0, |ui| value_rows(ui, cx, &format!("{id}_{t}"), &rows));
        ui.weak(note); // i18n-ok: translated by the caller
    });
}

/// Whether a Persona slot holds nothing.
fn persona_empty(cx: &GameCtx, base: &str) -> bool {
    cx.text(&join(base, "Persona")).is_some_and(|t| t == "None")
}

/// Level, experience and stats of Personas, one per row; with `hp` those of the member the
/// record at `base` belongs to as well (`base` itself, or what holds its `/Persona`).
pub(super) fn persona_numbers(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)], hp: bool) {
    const STATS: [&str; 7] = ["Level", "Experience", "Strength", "Magic", "Endurance", "Agility", "Luck"];
    egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt((id, "s")).show_locked(ui, |ui| {
        egui::Grid::new(id).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
            ui.label("");
            if hp {
                ui.strong(tr("HP"));
                ui.strong(tr("SP"));
            }
            for h in STATS {
                ui.strong(crate::i18n::tr_any(h));
            }
            ui.end_row();
            for (label, base) in rows {
                ui.label(label); // i18n-ok: a name or value from the save, or already translated
                if hp {
                    let who = base.trim_end_matches("/Persona");
                    for k in ["HP", "SP"] {
                        if cx.get(&join(who, k)).is_some() {
                            cx.compact(ui, &join(who, k), 52.0);
                        } else {
                            ui.label("");
                        }
                    }
                }
                for k in STATS {
                    if cx.get(&join(base, k)).is_some() {
                        cx.compact(ui, &join(base, k), if k == "Experience" { 90.0 } else { 44.0 });
                    } else {
                        ui.label("");
                    }
                }
                ui.end_row();
            }
        });
    });
}

/// How wide each of the eight skill columns is, so that its drop-downs line up.
pub(super) fn skill_widths<'p>(ui: &Ui, cx: &GameCtx, bases: impl Iterator<Item = &'p str> + Clone) -> [f32; 8] {
    std::array::from_fn(|i| {
        let paths: Vec<String> = bases.clone().map(|b| join(b, &format!("Skill {}", i + 1))).collect();
        cx.choice_width(ui, paths.iter().map(String::as_str)).unwrap_or(0.0).max(90.0)
    })
}

/// Who each Persona is, its trait (Persona 5 Royal) and its eight skills.
pub(super) fn persona_names(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)], traits: bool) {
    let skills = skill_widths(ui, cx, rows.iter().map(|(_, p)| p.as_str()));
    let [persona_w, trait_w] = ["Persona", "Trait"].map(|k| {
        let paths: Vec<String> = rows.iter().map(|(_, p)| join(p, k)).collect();
        cx.choice_width(ui, paths.iter().map(String::as_str)).unwrap_or(0.0).max(150.0)
    });
    egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt((id, "s")).show_locked(ui, |ui| {
        egui::Grid::new(id).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label("");
            ui.strong(tr("Persona"));
            if traits {
                ui.strong(tr("Trait"));
            }
            for i in 1..=8 {
                ui.strong(trf("Skill {0}", &[&i]));
            }
            ui.end_row();
            for (label, base) in rows {
                ui.label(label); // i18n-ok: a name or value from the save, or already translated
                cx.compact(ui, &join(base, "Persona"), persona_w);
                if !persona_empty(cx, base) {
                    if traits {
                        cx.compact(ui, &join(base, "Trait"), trait_w);
                    }
                    for i in 1..=8 {
                        cx.compact(ui, &join(base, &format!("Skill {i}")), skills[i - 1]);
                    }
                }
                ui.end_row();
            }
        });
    });
}

/// The carried Personas under `base` as rows: every slot, and the filled ones labelled with
/// the Persona in them ("01 Arsene").
pub(super) fn persona_slots(cx: &GameCtx, base: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let slots: Vec<(String, String)> = keys(cx, base).into_iter().filter(|k| k.starts_with("Persona ")).map(|k| (k.clone(), join(base, &k))).collect();
    let filled = slots
        .iter()
        .filter(|(_, p)| !persona_empty(cx, p))
        .map(|(k, p)| (format!("{} {}", k.trim_start_matches("Persona "), cx.text(&join(p, "Persona")).unwrap_or_default()), p.clone()))
        .collect();
    (slots, filled)
}

fn p5r_party(ui: &mut Ui, cx: &mut GameCtx) {
    let party: Vec<(String, String)> = ["Ryuji", "Morgana", "Ann", "Yusuke", "Makoto", "Haru", "Futaba", "Akechi", "Kasumi"]
        .iter()
        .filter(|w| cx.get(&format!("/{w}/Persona")).is_some())
        .map(|w| (w.to_string(), format!("/{w}/Persona")))
        .collect();
    panel(ui, "Party", |ui| {
        persona_numbers(ui, cx, "p5r_party", &party, true);
        ui.weak(tr("A party member's level and stats are their Persona's."));
    });
    let (slots, filled) = persona_slots(cx, "/Joker");
    if !filled.is_empty() {
        panel(ui, "Joker's Personas", |ui| {
            persona_numbers(ui, cx, "p5r_personas", &filled, false);
            ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
        });
    }
    let named = [party, slots].concat();
    if !named.is_empty() {
        panel(ui, "Personas, traits and skills", |ui| {
            persona_names(ui, cx, "p5r_names", &named, true);
            ui.weak(tr("Pick a Persona for one of Joker's slots, empty ones included, and it arrives as it starts out: level, stats, trait and skills. For the others only the name changes."));
        });
    }
}
