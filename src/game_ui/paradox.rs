//! The newer Paradox games: Crusader Kings III (the ruler you play, their family and their
//! dynasty), Europa Universalis V, Victoria 3 and Imperator: Rome (the country you play).
//! `fmt::pdx_player` picks out these parts when the save is opened, so the screens read them
//! the same way from text and ironman saves.

use super::screens2::value_rows;
use super::{hero, note_edited, pages, panel, row_columns, tabs, words, GameCtx};
use crate::fmt::ck3_traits::{self, Group};
use crate::i18n::{tr, tr_any, trf};
use crate::widgets;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(150, 50, 60);

/// The character the player is.
fn player(cx: &GameCtx) -> Option<i64> {
    cx.int("/currently_played_characters/0").or_else(|| cx.int("/played_character/character"))
}

/// Gold is a plain number in early versions and a small block later.
fn gold(cx: &GameCtx, ch: &str) -> String {
    let p = format!("{ch}/alive_data/gold");
    if cx.get(&p).is_some_and(Value::is_object) {
        format!("{p}/value")
    } else {
        p
    }
}

fn year(date: &str) -> Option<i64> {
    date.split('.').next()?.parse().ok()
}

fn trait_name(key: &str) -> String {
    if let Some(n) = ck3_traits::label(key) {
        return n.into();
    }
    // The save numbers steps ("Education martial 3", "Wounded 1"); the genetic kind of a
    // condition reads as the condition.
    let key = key.trim_end_matches("_genetic");
    match key.strip_suffix("_1").filter(|_| !key.starts_with("education") && !key.starts_with("wounded") && !key.starts_with("kinslayer")) {
        Some(k) => words(k),
        None => words(key),
    }
}

pub fn ck3(ui: &mut Ui, cx: &mut GameCtx) {
    let id = player(cx);
    let me = format!("/living/{}", id.unwrap_or(-1));
    let date = cx.text("/date").or_else(|| cx.text("/meta_data/meta_date")).unwrap_or_default();
    let name = cx.text("/meta_data/meta_player_name").or_else(|| cx.text(&format!("{me}/first_name"))).unwrap_or_else(|| "Crusader Kings III".into());
    let mut sub: Vec<String> = [Some(date.clone()), cx.text("/meta_data/meta_title_name")].into_iter().flatten().filter(|s| !s.is_empty()).collect();
    sub.push("Crusader Kings III".into()); // i18n-ok: the name of the game
    let dynasty = cx.int(&format!("{me}/dynasty_house")).and_then(|h| cx.int(&format!("/dynasties/dynasty_house/{h}/dynasty"))).map(|d| format!("/dynasties/dynasties/{d}")).unwrap_or_default();
    let gold = gold(cx, &me);
    hero(ui, ACCENT, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gold", &gold, ACCENT);
        cx.tile(ui, "Prestige", &format!("{me}/alive_data/prestige/currency"), ACCENT);
        cx.tile(ui, "Piety", &format!("{me}/alive_data/piety/currency"), ACCENT);
        cx.tile(ui, "Influence", &format!("{me}/alive_data/influence/currency"), ACCENT);
        cx.tile(ui, "Renown", &format!("{dynasty}/prestige/currency"), ACCENT);
        cx.tile(ui, "Stress", &format!("{me}/alive_data/stress"), ACCENT);
    });
    if cx.get(&me).is_none() {
        panel(ui, "Ruler", |ui| {
            ui.weak(tr("The player's character isn't in this save."));
        });
        return;
    }
    let family = family(cx, &me);
    let mut names = vec!["Ruler".to_string(), "Traits".to_string()];
    if !family.is_empty() {
        names.push("Family".into());
    }
    match pages(ui, "ck3_tab", &names) {
        1 => traits(ui, cx, &me),
        2 => {
            let shown: Vec<String> = family.iter().map(|(id, rel)| member_name(cx, *id, rel, &date)).collect();
            let i = tabs(ui, "ck3_family", &shown);
            let ch = format!("/living/{}", family[i].0);
            skills(ui, cx, &ch);
            body(ui, cx, &ch);
            traits(ui, cx, &ch);
        }
        _ => {
            skills(ui, cx, &me);
            body(ui, cx, &me);
            realm(ui, cx, &me, &dynasty);
            lifestyles(ui, cx, &me);
        }
    }
}

/// Spouses, concubines and living children the save lists for a character, with how they are
/// related.
fn family(cx: &GameCtx, me: &str) -> Vec<(i64, &'static str)> {
    let mut out: Vec<(i64, &'static str)> = vec![];
    let Some(Value::Object(m)) = cx.get(&format!("{me}/family_data")) else { return out };
    for (k, v) in m {
        let rel = match k.split(" (").next().unwrap_or(k) {
            "primary_spouse" | "spouse" => "Spouse",
            "concubine" => "Concubine",
            "betrothed" => "Betrothed",
            "child" => "Child",
            _ => continue,
        };
        let ids: Vec<i64> = match v {
            Value::Array(a) => a.iter().filter_map(Value::as_i64).collect(),
            v => v.as_i64().into_iter().collect(),
        };
        for id in ids {
            // A child who has died is still listed; only the living are in this part of the save.
            if !out.iter().any(|o| o.0 == id) && cx.get(&format!("/living/{id}/skill")).is_some() {
                out.push((id, rel));
            }
        }
    }
    out
}

fn member_name(cx: &GameCtx, id: i64, rel: &str, date: &str) -> String {
    let name = cx.text(&format!("/living/{id}/first_name")).filter(|n| !n.is_empty()).unwrap_or_else(|| trf("Character {0}", &[&id]));
    let born = cx.text(&format!("/living/{id}/birth")).and_then(|b| year(&b));
    match (born, year(date)) {
        (Some(b), Some(now)) if (0..150).contains(&(now - b)) => format!("{name} ({}, {})", tr_any(rel), now - b),
        _ => format!("{name} ({})", tr_any(rel)),
    }
}

fn skills(ui: &mut Ui, cx: &mut GameCtx, ch: &str) {
    panel(ui, "Skills", |ui| {
        let rows: Vec<(&str, String)> = ["Diplomacy", "Martial", "Stewardship", "Intrigue", "Learning", "Prowess"].into_iter().enumerate().map(|(i, n)| (n, format!("{ch}/skill/{i}"))).collect();
        cx.open_attributes(ui, &rows);
        ui.weak(tr("These are the character's own points. Traits, perks, artifacts and the spouse add to them in the game."));
    });
}

fn body(ui: &mut Ui, cx: &mut GameCtx, ch: &str) {
    panel(ui, "Health and stress", |ui| {
        let rows = [("Health", format!("{ch}/alive_data/health")), ("Fertility", format!("{ch}/alive_data/fertility")), ("Stress", format!("{ch}/alive_data/stress"))];
        cx.open_attributes(ui, &rows);
        ui.weak(tr("Every 100 stress is one stress level, up to level 3 at 300. A value that is 0 isn't in the save and isn't listed. Health and fertility go on changing with age and traits."));
    });
}

fn realm(ui: &mut Ui, cx: &mut GameCtx, me: &str, dynasty: &str) {
    panel(ui, "Realm and dynasty", |ui| {
        let rows: Vec<(String, String)> = [
            ("Dread", format!("{me}/landed_data/dread")),
            ("Legitimacy", format!("{me}/playable_data/legitimacy")),
            ("Treasury", format!("{me}/alive_data/treasury")),
            ("Herd", format!("{me}/alive_data/herd")),
            ("Merit", format!("{me}/alive_data/merit/currency")),
            ("Court grandeur", format!("{me}/landed_data/royal_court/court_grandeur/current")),
            ("Prestige earned in total", format!("{me}/alive_data/prestige/accumulated")),
            ("Piety earned in total", format!("{me}/alive_data/piety/accumulated")),
            ("Influence earned in total", format!("{me}/alive_data/influence/accumulated")),
            ("Renown earned in total", format!("{dynasty}/prestige/accumulated")),
        ]
        .into_iter()
        .filter(|(_, p)| cx.get(p).is_some())
        .map(|(l, p)| (l.to_string(), p))
        .collect();
        if rows.is_empty() {
            ui.weak(tr("Nothing here yet in this save."));
            return;
        }
        value_rows(ui, cx, "ck3_realm", &rows);
        ui.weak(tr("The totals decide your levels of fame, devotion and dynasty splendor. Dread and court grandeur go up to 100."));
    });
}

fn lifestyles(ui: &mut Ui, cx: &mut GameCtx, me: &str) {
    let base = format!("{me}/alive_data/lifestyle_xp");
    let rows: Vec<(String, String)> = match cx.get(&base) {
        Some(Value::Object(m)) => m.keys().map(|k| (words(k.trim_end_matches("_lifestyle")), format!("{base}/{k}"))).collect(),
        _ => return,
    };
    let perks = cx.get(&format!("{me}/alive_data/perk")).and_then(Value::as_array).map_or(0, Vec::len);
    panel(ui, "Lifestyle experience", |ui| {
        value_rows(ui, cx, "ck3_lifestyle", &rows);
        ui.weak(tr("Every 1,000 points give one perk point in that lifestyle."));
        if perks > 0 {
            ui.weak(trf("Perks taken: {0}", &[&perks]));
        }
    });
}

/// What to write when `add` is ticked (or `None`) and `take` unticked: a trait that can't be
/// held with the new one gives way to it.
fn next(held: &[String], add: Option<&str>, take: Option<&str>) -> String {
    let set = add.and_then(ck3_traits::get).map(|x| x.1);
    let mut out: Vec<&str> = held.iter().map(String::as_str).filter(|h| Some(*h) != take && (set.is_none() || ck3_traits::get(h).map(|x| x.1) != set)).collect();
    out.extend(add);
    out.join(" ")
}

fn group_title(g: Group) -> &'static str {
    match g {
        Group::Personality => "Personality",
        Group::Education => "Education",
        Group::Inborn => "Inborn traits",
        Group::Lifestyle => "Lifestyle traits",
        Group::Stress => "Coping with stress",
        Group::Health => "Illnesses and wounds",
        Group::Fame => "Reputation",
    }
}

fn traits(ui: &mut Ui, cx: &mut GameCtx, ch: &str) {
    let p = format!("{ch}/trait_names");
    let split = |v: Option<&Value>| -> Vec<String> { v.and_then(Value::as_str).unwrap_or("").split_whitespace().map(String::from).collect() };
    let held = split(cx.get(&p));
    if held.is_empty() || !cx.can_edit(&p) {
        panel(ui, "Traits", |ui| {
            ui.weak(tr("This save doesn't name its traits, so they can't be edited."));
        });
        return;
    }
    let was = split(cx.baseline.pointer(&p));
    let known = |t: &str| cx.get("/traits_lookup").and_then(Value::as_array).is_some_and(|a| a.iter().any(|k| k == t));
    let locked = split(cx.get("/traits_locked"));
    let mut change: Option<String> = None;
    for g in Group::ALL {
        let mut list: Vec<(String, &'static str)> = ck3_traits::of_group(g).filter(|t| known(t) && (g.can_add() || held.iter().chain(&was).any(|h| h == t))).map(|t| (trait_name(t), t)).collect();
        if list.is_empty() {
            continue;
        }
        // Ladders (education, looks, mind, body) keep their order; the rest go A to Z.
        let ladder = |t: &str| t.starts_with("education_") || ["beauty_", "intellect_", "physique_"].iter().any(|k| t.starts_with(k));
        let ladders: Vec<(String, &'static str)> = list.iter().filter(|(_, t)| ladder(t)).cloned().collect();
        list.retain(|(_, t)| !ladder(t));
        list.sort();
        panel(ui, group_title(g), |ui| {
            if g == Group::Personality {
                ui.weak(tr("A character has three as a rule. Ticking one takes out its opposite."));
            }
            let mut sets: Vec<usize> = ladders.iter().filter_map(|(_, t)| ck3_traits::get(t).map(|x| x.1)).collect();
            sets.dedup();
            for set in sets {
                let of_set: Vec<&(String, &str)> = ladders.iter().filter(|(_, t)| ck3_traits::get(t).is_some_and(|x| x.1 == set)).collect();
                let cur = of_set.iter().find(|(_, t)| held.iter().any(|h| h == t));
                let before = of_set.iter().find(|(_, t)| was.iter().any(|h| h == t));
                let changed = cur.map(|c| c.1) != before.map(|c| c.1);
                let title = match of_set[0].1 {
                    t if t.starts_with("education_martial_prowess") => "Combat training",
                    t if t.starts_with("education") => "Education",
                    t if t.starts_with("beauty") => "Looks",
                    t if t.starts_with("intellect") => "Mind",
                    _ => "Body",
                };
                ui.horizontal(|ui| {
                    let c = if changed { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
                    if changed {
                        note_edited(ui);
                    }
                    ui.allocate_ui_with_layout(egui::vec2(150.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_width(150.0);
                        ui.add(egui::Label::new(RichText::new(tr_any(title)).color(c)).truncate());
                    });
                    let shown = cur.map_or(tr("(none)").to_string(), |x| x.0.clone());
                    let width = 240.0f32.min(ui.available_width() - 8.0);
                    egui::ComboBox::from_id_salt(("ck3_ladder", ch, set)).width(width).selected_text(RichText::new(shown).color(c)).show_ui(ui, |ui| {
                        if ui.selectable_label(cur.is_none(), tr("(none)")).clicked() {
                            change = cur.map(|c| next(&held, None, Some(c.1)));
                        }
                        for (n, t) in &of_set {
                            let on = cur.is_some_and(|c| c.1 == *t);
                            if ui.selectable_label(on, n).clicked() && !on { // i18n-ok: a trait's name in the game
                                change = Some(next(&held, Some(t), None));
                            }
                        }
                    });
                });
            }
            row_columns(ui, 240.0, list.len(), |ui, range, _| {
                for (n, t) in &list[range] {
                    let mut on = held.iter().any(|h| h == t);
                    let text = if on != was.iter().any(|h| h == t) { RichText::new(n).color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { RichText::new(n) };
                    let free = !locked.iter().any(|l| l == t);
                    if ui.add_enabled_ui(free, |ui| widgets::checkbox(ui, &mut on, text)).inner.changed() {
                        change = Some(if on { next(&held, Some(t), None) } else { next(&held, None, Some(t)) });
                    }
                }
            });
        });
    }
    let others: Vec<String> = held.iter().filter(|h| ck3_traits::get(h).is_none()).map(|h| trait_name(h.trim_start_matches("lifestyle_"))).collect();
    if !others.is_empty() {
        panel(ui, "Other traits", |ui| {
            ui.label(others.join(", ")); // i18n-ok: traits' names in the game
            ui.weak(tr("These earn experience or belong to the story, so they are shown and not edited."));
        });
    }
    if let Some(new) = change {
        // Back to what the save held: in the save's own order, so it reads unchanged.
        let mut a: Vec<&str> = new.split_whitespace().collect();
        let mut b: Vec<&str> = was.iter().map(String::as_str).collect();
        a.sort_unstable();
        b.sort_unstable();
        cx.set(&p, Value::from(if a == b { was.join(" ") } else { new }));
    }
}

/// Rows for the fields of `base` the save has, in the order given.
fn known_rows(cx: &GameCtx, base: &str, fields: &[(&str, &str)]) -> Vec<(String, String)> {
    fields.iter().map(|(l, k)| (l.to_string(), format!("{base}/{k}"))).filter(|(_, p)| cx.get(p).is_some_and(Value::is_number)).collect()
}

/// Every number directly inside `base`, named from its key.
fn number_rows(cx: &GameCtx, base: &str, name: impl Fn(&str) -> String) -> Vec<(String, String)> {
    match cx.get(base) {
        Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.is_number()).map(|(k, _)| (name(k), format!("{base}/{}", crate::json_view::pointer_escape(k)))).collect(),
        _ => vec![],
    }
}

fn missing_country(ui: &mut Ui) {
    panel(ui, "Country", |ui| {
        ui.weak(tr("The player's country isn't in this save."));
    });
}

pub fn eu5(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(160, 120, 60);
    let id = cx.int("/played_country/country").or_else(|| cx.int("/previous_played/0/idtype")).unwrap_or(-1);
    let c = format!("/countries/database/{id}");
    let date = cx.text("/metadata/date").or_else(|| cx.text("/date")).unwrap_or_default();
    let tag = cx.text(&format!("{c}/country_name")).or_else(|| cx.text(&format!("/countries/tags/{id}"))).unwrap_or_default();
    let name = cx.text("/metadata/player_country_name").filter(|n| !n.is_empty()).unwrap_or(tag);
    let money = format!("{c}/currency_data");
    let sub: Vec<&str> = [date.as_str(), "Europa Universalis V"].into_iter().filter(|s| !s.is_empty()).collect();
    hero(ui, accent, if name.is_empty() { "Europa Universalis V" } else { &name }, &sub.join("  \u{00B7}  "), |ui| {
        for (label, k) in [("Gold", "gold"), ("Stability", "stability"), ("Prestige", "prestige"), ("Government power", "government_power"), ("Manpower", "manpower"), ("Sailors", "sailors")] {
            cx.tile(ui, label, &format!("{money}/{k}"), accent);
        }
    });
    if cx.get(&money).is_none() {
        return missing_country(ui);
    }
    panel(ui, "Country", |ui| {
        let rows = known_rows(cx, &money, &[
            ("Gold", "gold"),
            ("Stability", "stability"),
            ("Prestige", "prestige"),
            ("Government power", "government_power"),
            ("Manpower", "manpower"),
            ("Sailors", "sailors"),
            ("Army tradition", "army_tradition"),
            ("Navy tradition", "navy_tradition"),
            ("Inflation", "inflation"),
            ("War exhaustion", "war_exhaustion"),
            ("Religious influence", "religious_influence"),
            ("Karma", "karma"),
            ("Purity", "purity"),
            ("Righteousness", "righteousness"),
        ]);
        value_rows(ui, cx, "eu5_country", &rows);
        ui.weak(tr("Manpower and sailors count thousands: 0.3 is 300 men. Values the country doesn't have yet aren't in the save."));
    });
    let estates: Vec<(String, String)> = number_rows(cx, &format!("{c}/government/estates"), |k| words(k.trim_end_matches("_estate")))
        .into_iter()
        .filter_map(|(n, p)| cx.int(&p).map(|e| (n, format!("/estate_manager/database/{e}/satisfaction"))))
        .filter(|(_, p)| cx.get(p).is_some())
        .collect();
    if !estates.is_empty() {
        panel(ui, "Estate satisfaction", |ui| {
            value_rows(ui, cx, "eu5_estates", &estates);
            ui.weak(tr("From 0 to 1: 0.5 is 50%."));
        });
    }
    let people: Vec<(&str, String)> = [("Ruler", "ruler"), ("Heir", "heir"), ("Consort", "consort")]
        .into_iter()
        .filter_map(|(l, k)| cx.int(&format!("{c}/government/{k}")).map(|p| (l, format!("/character_db/database/{p}"))))
        .filter(|(_, p)| cx.get(&format!("{p}/adm")).is_some())
        .collect();
    if !people.is_empty() {
        panel(ui, "Ruler and family", |ui| {
            row_columns(ui, 300.0, people.len(), |ui, range, _| {
                for (label, p) in &people[range] {
                    let name = cx.text(&format!("{p}/first_name")).map(|n| words(n.trim_start_matches("name_"))).unwrap_or_default();
                    ui.label(RichText::new(format!("{}: {name}", tr_any(label))).strong()); // i18n-ok: a translated label and a name from the save
                    cx.open_attributes(ui, &[("Administrative", format!("{p}/adm")), ("Diplomatic", format!("{p}/dip")), ("Military", format!("{p}/mil"))]);
                    ui.add_space(6.0);
                }
            });
            ui.weak(tr("Abilities run from 0 to 100."));
        });
    }
    // -999 marks a pair of values this country can't have yet.
    let values: Vec<(String, String)> = number_rows(cx, &format!("{c}/government/societal_values"), |k| words(&k.replace("_vs_", " \u{2194} "))).into_iter().filter(|(_, p)| cx.num(p).is_some_and(|v| v > -900.0)).collect();
    if !values.is_empty() {
        panel(ui, "Societal values", |ui| {
            value_rows(ui, cx, "eu5_values", &values);
            ui.weak(tr("From \u{2212}100 (fully the first of the two) to 100 (fully the second)."));
        });
    }
}

pub fn vic3(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(120, 80, 130);
    let id = cx.int("/previous_played/0/idtype").unwrap_or(-1);
    let c = format!("/country_manager/database/{id}");
    let date = cx.text("/meta_data/game_date").or_else(|| cx.text("/date")).unwrap_or_default();
    let tag = cx.text(&format!("{c}/definition")).unwrap_or_default();
    let name = cx.text("/meta_data/name").filter(|n| !n.is_empty()).unwrap_or_else(|| if tag.is_empty() { "Victoria 3".into() } else { tag.clone() });
    let sub: Vec<&str> = [date.as_str(), tag.as_str(), "Victoria 3"].into_iter().filter(|s| !s.is_empty()).collect();
    let budget = format!("{c}/budget");
    // The game leaves infamy out while it is 0.
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Treasury", &format!("{budget}/money"), accent);
        cx.tile(ui, "Investment pool", &format!("{budget}/investment_pool"), accent);
        cx.tile(ui, "Infamy", &format!("{c}/infamy"), accent);
    });
    if cx.get(&budget).is_none() {
        return missing_country(ui);
    }
    panel(ui, "Economy", |ui| {
        let mut rows = known_rows(cx, &budget, &[("Treasury", "money"), ("Investment pool", "investment_pool")]);
        rows.extend(known_rows(cx, &c, &[("Infamy", "infamy")]));
        value_rows(ui, cx, "v3_economy", &rows);
        if let Some(credit) = cx.num(&format!("{budget}/credit")) {
            ui.weak(trf("Credit limit: {0}. A treasury below 0 is debt.", &[&super::fmt_num(credit.round())]));
        }
    });
    let tech = match cx.get("/technology/database") {
        Some(Value::Object(m)) => m.iter().find(|(_, t)| t.get("country").and_then(Value::as_i64) == Some(id)).map(|(k, _)| format!("/technology/database/{k}")),
        _ => None,
    };
    let Some(tech) = tech else { return };
    let mut progress: Vec<(String, String)> = match cx.get(&format!("{tech}/progressed_technologies")) {
        Some(Value::Array(a)) => a.iter().enumerate().filter_map(|(i, t)| Some((words(t.get("technology")?.as_str()?), format!("{tech}/progressed_technologies/{i}/progress")))).collect(),
        _ => vec![],
    };
    super::sort_by_name(&mut progress);
    let known: Vec<String> = match cx.get(&format!("{tech}/acquired_technologies")) {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(words).collect(),
        _ => vec![],
    };
    panel(ui, "Research", |ui| {
        if let Some(now) = cx.text(&format!("{tech}/research_technology")) {
            ui.label(trf("Researching: {0}", &[&words(&now)]));
        }
        if progress.is_empty() {
            ui.weak(tr("No technology has progress in this save yet."));
        } else {
            value_rows(ui, cx, "v3_research", &progress);
            ui.weak(tr("Innovation already put into each technology."));
        }
        if !known.is_empty() {
            egui::CollapsingHeader::new(trf("Researched technologies: {0}", &[&known.len()])).id_salt("v3_known").show(ui, |ui| {
                let mut known = known;
                known.sort();
                ui.label(known.join(", ")); // i18n-ok: technology ids from the save, made readable
            });
        }
    });
}

pub fn imperator(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(150, 60, 70);
    let c = format!("/country/country_database/{}", cx.int("/played_country/country").unwrap_or(-1));
    let date = cx.text("/date").unwrap_or_default();
    let name = cx.text(&format!("{c}/country_name/name")).or_else(|| cx.text(&format!("{c}/tag"))).unwrap_or_else(|| "Imperator: Rome".into());
    let sub: Vec<&str> = [date.as_str(), "Imperator: Rome"].into_iter().filter(|s| !s.is_empty()).collect();
    let money = format!("{c}/currency_data");
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        for (label, k) in [("Gold", "gold"), ("Manpower", "manpower"), ("Political influence", "political_influence"), ("Stability", "stability"), ("Military experience", "military_experience")] {
            cx.tile(ui, label, &format!("{money}/{k}"), accent);
        }
    });
    if cx.get(&money).is_none() {
        return missing_country(ui);
    }
    panel(ui, "Country", |ui| {
        let mut rows = known_rows(cx, &money, &[
            ("Gold", "gold"),
            ("Manpower", "manpower"),
            ("Political influence", "political_influence"),
            ("Military experience", "military_experience"),
            ("Stability", "stability"),
            ("Tyranny", "tyranny"),
            ("War exhaustion", "war_exhaustion"),
            ("Aggressive expansion", "aggressive_expansion"),
        ]);
        rows.extend(known_rows(cx, &c, &[("Legitimacy", "legitimacy"), ("Centralization", "centralization")]));
        value_rows(ui, cx, "imp_country", &rows);
        ui.weak(tr("Manpower counts thousands. Stability runs from 0 to 100."));
    });
    let mut techs: Vec<(String, String)> = vec![];
    for (level, progress, k) in [("Martial level", "Martial progress", "military_tech"), ("Civic level", "Civic progress", "civic_tech"), ("Oratory level", "Oratory progress", "oratory_tech"), ("Religious level", "Religious progress", "religious_tech")] {
        techs.extend(known_rows(cx, &format!("{c}/technology/{k}"), &[(level, "level"), (progress, "progress")]));
    }
    if !techs.is_empty() {
        panel(ui, "Technology", |ui| {
            value_rows(ui, cx, "imp_tech", &techs);
        });
    }
    let ruler = format!("/character/character_database/{}", cx.int(&format!("{c}/monarch")).unwrap_or(-1));
    if cx.get(&format!("{ruler}/attributes")).is_some() {
        panel(ui, "Ruler", |ui| {
            if let Some(n) = cx.text(&format!("{ruler}/first_name_loc/name")) {
                ui.label(RichText::new(n).strong()); // i18n-ok: a name from the save
            }
            let mut rows = known_rows(cx, &format!("{ruler}/attributes"), &[("Martial", "martial"), ("Finesse", "finesse"), ("Charisma", "charisma"), ("Zeal", "zeal")]);
            rows.extend(known_rows(cx, &ruler, &[("Popularity", "popularity"), ("Prominence", "prominence"), ("Health", "health"), ("Corruption", "corruption"), ("Wealth", "wealth")]));
            value_rows(ui, cx, "imp_ruler", &rows);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_trait_takes_the_place_of_its_opposite() {
        let held: Vec<String> = ["brave", "calm", "education_martial_2", "lifestyle_hunter"].map(String::from).to_vec();
        assert_eq!(next(&held, Some("craven"), None), "calm education_martial_2 lifestyle_hunter craven");
        assert_eq!(next(&held, Some("education_learning_5"), None), "brave calm lifestyle_hunter education_learning_5");
        assert_eq!(next(&held, None, Some("calm")), "brave education_martial_2 lifestyle_hunter");
        assert_eq!(next(&held, Some("just"), None), "brave calm education_martial_2 lifestyle_hunter just");
    }

    /// Checking aid: opens each save of CK3_SAVES (separated by `|`) as the app does, edits the
    /// ruler, a child and their traits, and checks the written file reads back with them.
    #[test]
    #[ignore]
    fn real_saves() {
        use crate::formats::{decode_with, encode, Content, Options};
        for path in std::env::var("CK3_SAVES").expect("CK3_SAVES").split('|').map(std::path::PathBuf::from) {
            let raw = std::fs::read(&path).unwrap();
            let opts = Options::for_path(&path);
            let t = std::time::Instant::now();
            let mut d = decode_with(&raw, &opts);
            let took = t.elapsed();
            let Content::Tree(doc) = &mut d.content else { panic!("{path:?}: not a tree") };
            let view = (*doc.view).clone();
            let me = view.pointer("/currently_played_characters/0").or_else(|| view.pointer("/played_character/character")).unwrap().as_i64().unwrap();
            let p = |s: &str| format!("/living/{me}/{s}");
            let get = |s: &str| view.pointer(&p(s)).cloned().unwrap_or_default();
            println!("{path:?} {} {took:?}: {me} {} skill {} gold {} traits {} locked {:?} family {}", doc.kind_name, get("first_name"), get("skill"), get("alive_data/gold"), get("trait_names"), view.get("traits_locked"), get("family_data"));
            let gold = if get("alive_data/gold").is_object() { "alive_data/gold/value" } else { "alive_data/gold" };
            let mut want = vec![(p("skill/0"), Value::from(37))];
            if !get(gold).is_null() {
                want.push((p(gold), Value::from(4321)));
            }
            if let Some(t) = get("trait_names").as_str() {
                let held: Vec<String> = t.split_whitespace().map(String::from).collect();
                let a = next(&held, Some("zealous"), None);
                let held: Vec<String> = a.split_whitespace().map(String::from).collect();
                want.push((p("trait_names"), Value::from(next(&held, Some("intellect_good_3"), None))));
            }
            for (p, v) in &want {
                doc.set(p, v.clone()).unwrap_or_else(|e| panic!("{path:?} {p}: {e}"));
            }
            let out = encode(&d.layers, &Content::Tree(doc.clone())).unwrap();
            let back = decode_with(&out, &opts);
            let Content::Tree(back) = &back.content else { panic!("not a tree") };
            for (p, v) in &want {
                let have = back.view.pointer(p).cloned().unwrap_or_default();
                assert!(have == *v || have.as_f64().is_some() && have.as_f64() == v.as_f64(), "{path:?} {p}: {have} not {v}");
            }
            // Nothing else changed.
            let (mut a, mut b) = (view, (*back.view).clone());
            for v in [&mut a, &mut b] {
                for p in want.iter().map(|w| w.0.clone()).chain([p("traits")]) {
                    if let Some(x) = v.pointer_mut(&p) {
                        *x = Value::Null;
                    }
                }
            }
            assert!(a == b, "{path:?}: something else changed");
        }
    }

    /// The same for Europa Universalis V, Victoria 3 and Imperator: Rome, from PDX_SAVES: each
    /// number under the player's country that a screen shows is changed, one save at a time.
    #[test]
    #[ignore]
    fn real_countries() {
        use crate::formats::{decode_with, encode, Content, Options};
        for path in std::env::var("PDX_SAVES").expect("PDX_SAVES").split('|').map(std::path::PathBuf::from) {
            let raw = std::fs::read(&path).unwrap();
            let opts = Options::for_path(&path);
            let t = std::time::Instant::now();
            let mut d = decode_with(&raw, &opts);
            let took = t.elapsed();
            let Content::Tree(doc) = &mut d.content else { panic!("{path:?}: not a tree") };
            let view = (*doc.view).clone();
            let int = |p: &str| view.pointer(p).and_then(Value::as_i64);
            let (base, extra) = match (int("/played_country/country"), int("/previous_played/0/idtype")) {
                (Some(c), _) if view.get("country").is_some() => (format!("/country/country_database/{c}"), "/character/character_database/"),
                (c, p) if view.get("countries").is_some() => (format!("/countries/database/{}", c.or(p).unwrap()), "/character_db/database/"),
                (_, p) => (format!("/country_manager/database/{}", p.unwrap()), "/technology/database/"),
            };
            println!("{path:?} {} {took:?}: {base}", doc.kind_name);
            let mut done = vec![];
            for p in doc.editable.iter().map(|(p, _)| p).collect::<Vec<_>>() {
                let shown = p.starts_with(&format!("{base}/currency_data/")) || p.starts_with(&format!("{base}/government/societal_values/")) || p == format!("{base}/budget/money") || p == format!("{base}/infamy") || p.starts_with("/estate_manager/database/") && p.ends_with("/satisfaction") || p.starts_with(extra) && (p.contains("/attributes/") || p.ends_with("/progress"));
                let Some(old) = view.pointer(&p).and_then(Value::as_f64).filter(|_| shown) else { continue };
                if done.len() < 60 && doc.set(&p, Value::from(old + 2.0)).is_ok() || doc.set(&p, Value::from(old as i64 + 2)).is_ok() {
                    done.push((p, old));
                }
            }
            println!("  {}", done.iter().map(|(p, v)| format!("{}={v}", p.trim_start_matches(&base))).collect::<Vec<_>>().join(" "));
            assert!(done.len() > 1 || view.get("country_manager").is_some());
            let want = doc.view.clone();
            let out = encode(&d.layers, &d.content).unwrap();
            let back = decode_with(&out, &opts);
            let Content::Tree(back) = &back.content else { panic!("not a tree") };
            assert!(*back.view == *want, "{path:?}: something else changed");
        }
    }

    #[test]
    fn trait_names_read_like_the_game() {
        assert_eq!(trait_name("beauty_good_1"), "Comely");
        assert_eq!(trait_name("education_martial_3"), "Education martial 3");
        assert_eq!(trait_name("depressed_1"), "Depressed");
        assert_eq!(trait_name("lunatic_genetic"), "Lunatic");
        assert_eq!(trait_name("wounded_2"), "Wounded 2");
    }
}
