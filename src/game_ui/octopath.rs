//! Octopath Traveler and Octopath Traveler II (Unreal GVAS; names found by `fmt::octopath`):
//! money, the eight travellers' level, EXP, job points, current HP/SP, equipment, equipped support
//! skills and learned job skills, and the bag.

use crate::i18n::{tr, tr_any, trf};
use crate::widgets::{ListBox, ScrollLock};
use super::screens2::{filter_box, value_rows};
use super::{fact, hero, panel, tabs, GameCtx};
use crate::widgets::choice_editor_named;
use serde_json::Value;
use crate::fmt::octopath::{self as ot, OT1};
use eframe::egui::{self, Color32, RichText, Ui};

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let kind = cx.tree.map_or_else(String::new, |t| t.kind_name.clone());
    let first = kind == OT1;
    let accent = if first { Color32::from_rgb(176, 140, 64) } else { Color32::from_rgb(70, 120, 170) };
    let root = cx.root;
    let money = ot::ptr(root, "", "PlayerBackpack").and_then(|b| ot::ptr(root, &b, "Money"));
    let secs = ot::ptr(root, "", "GamePlaySecond").and_then(|p| cx.int(&p));
    let sub = secs.map_or_else(String::new, |s| trf("{0} played", &[&format!("{}:{:02}", s / 3600, s / 60 % 60)]));
    // Octopath Traveler II's first traveller is a fact of the save, so it sits in the header card
    // with the money (it was drawn under the panels, so it showed on every tab).
    let started = ot::ptr(root, "", "FirstSelectCharacterID").and_then(|p| cx.int(&p)).filter(|_| !first).and_then(|n| ot::character(&kind, n));
    hero(ui, accent, if first { "Octopath Traveler" } else { "Octopath Traveler II" }, &sub, |ui| {
        if let Some(p) = &money {
            cx.tile(ui, "Money (leaves)", p, accent);
        }
        if let Some(name) = started {
            fact(ui, "Started with", name, accent);
        }
    });
    // Slots of the front row, as indexes into the member list.
    let party: Vec<i64> = ot::ptr(root, "", "PlayerParty").map(|p| ot::ints(root, &p, "MainMemberID")).unwrap_or_default();
    let members: Vec<(usize, String, i64)> = ot::members(root).into_iter().enumerate().filter(|(_, m)| (1..=8).contains(&m.1)).map(|(i, (p, id))| (i, p, id)).collect();
    panel(ui, "Travellers", |ui| {
        if members.is_empty() {
            ui.weak(tr("No travellers in this save."));
            return;
        }
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ot_party").show_locked(ui, |ui| {
            egui::Grid::new("ot_party_grid").num_columns(7).spacing([12.0, 5.0]).striped(true).show(ui, |ui| {
                for h in ["Traveller", "Job", "Level", "EXP", "JP", "HP", "SP"] {
                    ui.label(RichText::new(tr_any(h)).strong());
                }
                ui.end_row();
                for (slot, p, id) in &members {
                    let name = ot::character(&kind, *id).unwrap_or("?");
                    let mark = if party.contains(&(*slot as i64)) { "  \u{2605}" } else { "" };
                    ui.label(RichText::new(format!("{name}{mark}")).color(ui.visuals().strong_text_color())); // i18n-ok
                    let job = ot::ptr(root, p, "FirstJobID").and_then(|q| cx.int(&q)).map(|j| ot::job(&kind, j)).unwrap_or_default();
                    ui.label(job); // i18n-ok: a name or value from the save, or already translated
                    for (k, w) in [("Level", 44.0), ("Exp", 84.0), ("JobPoint", 70.0), ("RawHP", 60.0), ("RawMP", 52.0)] {
                        match ot::ptr(root, p, k) {
                            Some(q) => cx.compact(ui, &q, w),
                            None => {
                                ui.label("");
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("\u{2605} marks the front row. Level goes from 1 to 99; EXP isn't worked out from the level, so set both. HP and SP are current values (the maximum comes from level, job and gear)."));
        if first {
            ui.weak(tr("Octopath Traveler (2018): these values are read from the save as it is."));
        }
    });
    if !members.is_empty() {
        let names: Vec<String> = members.iter().map(|m| ot::character(&kind, m.2).unwrap_or("?").to_string()).collect();
        panel(ui, "Equipment", |ui| {
            let who = &members[tabs(ui, "ot_gear_who", &names).min(members.len() - 1)];
            equipment(ui, cx, &kind, &who.1);
        });
        panel(ui, "Job skills", |ui| {
            let who = &members[tabs(ui, "ot_skill_who", &names).min(members.len() - 1)];
            skills(ui, cx, &kind, &who.1, accent);
        });
    }
    let held = ot::held(root, &kind);
    let free = ot::free_place(root).filter(|(id, n)| cx.can_edit(id) && cx.can_edit(n));
    if !held.is_empty() || free.is_some() {
        panel(ui, "Items", |ui| {
            if let Some((at, count)) = free {
                let more = ot::addable(root, &kind);
                let names: Vec<String> = more.iter().map(|m| m.1.to_string()).collect();
                if let Some(Value::String(pick)) = choice_editor_named(ui, "ot_add_item", tr("Add an item\u{2026}"), &names, 240.0, "") {
                    if let Some((id, _)) = more.iter().find(|m| m.1 == pick) {
                        cx.set(&at, Value::from(*id));
                        cx.set(&count, Value::from(1));
                    }
                }
            }
            let q = filter_box(ui, "ot_items_q", tr("e.g. grape"));
            let mut seen = std::collections::HashMap::new();
            let rows: Vec<(String, String)> = held
                .into_iter()
                .map(|h| {
                    // A few different items share a name.
                    let n: &mut u32 = seen.entry(h.name).or_default();
                    *n += 1;
                    let label = if *n > 1 { format!("{} ({n})", h.name) } else { h.name.to_string() };
                    (label, h.count)
                })
                .filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q))
                .collect();
            egui::ScrollArea::vertical().show_list(ui, "ot_items", 320.0, |ui| value_rows(ui, cx, "ot_items_grid", &rows));
            ui.weak(tr("Up to 99 of each. Valuables, knowledge and things a side story may ask for can't be added."));
        });
    }
}

/// The traveller's gear, one drop-down per slot (only items of the slot's kind), then the four
/// equipped support skills (only ones the traveller has learned).
fn equipment(ui: &mut Ui, cx: &mut GameCtx, kind: &str, member: &str) {
    let none = tr("None");
    let slots = ot::slots(cx.root, member);
    if slots.is_empty() {
        ui.weak(tr("This save has no equipment for this traveller."));
        return;
    }
    egui::Grid::new(("ot_gear", member)).num_columns(2).spacing([14.0, 5.0]).striped(true).show(ui, |ui| {
        for s in &slots {
            ui.label(tr_any(s.label));
            let id = cx.int(&s.item).unwrap_or(-1);
            let gear = ot::gear(kind, s.kind);
            // A few pieces share a name: the later ones get a number.
            let mut seen = std::collections::HashMap::new();
            let labels: Vec<String> = gear
                .iter()
                .map(|g| {
                    let n: &mut u32 = seen.entry(g.1).or_default();
                    *n += 1;
                    if *n > 1 { format!("{} ({n})", g.1) } else { g.1.to_string() }
                })
                .collect();
            let current = match gear.iter().position(|g| g.0 == id) {
                Some(i) => labels[i].clone(),
                None => match ot::item_name(kind, id) {
                    Some((_, n)) => n.to_string(),
                    None if id <= 0 => none.to_string(),
                    None => trf("Item {0}", &[&id.to_string()]),
                },
            };
            if s.fixed || !cx.can_edit(&s.item) {
                // The story holds this piece in place.
                ui.label(format!("{current}  \u{1F512}")).on_hover_text(tr("The game keeps this piece equipped for the story.")); // i18n-ok: an item name from the game
            } else {
                let mut list = vec![none.to_string()];
                list.extend(labels.iter().cloned());
                if cx.modified(&s.item) {
                    super::note_edited(ui);
                }
                if let Some(Value::String(pick)) = choice_editor_named(ui, &format!("{member}{}", s.label), &current, &list, 240.0, tr_any(s.label)) {
                    let v = if pick == none { -1 } else { labels.iter().position(|l| *l == pick).map_or(id, |i| gear[i].0) };
                    if v != id {
                        cx.set(&s.item, Value::from(v));
                    }
                }
            }
            ui.end_row();
        }
        // Equipped support skills: any learned one, each at most once.
        let learned = ot::learned(cx.root, member);
        let mut have: Vec<(i64, &'static str)> = vec![];
        let (_, names) = ot::skill_names(kind);
        for (j, flags) in learned.iter().enumerate() {
            for i in 0..4 {
                if flags[8 + i].as_deref().is_some_and(|q| cx.flag(q)) {
                    if let Some(id) = ot::support_id(kind, j, i) {
                        have.push((id, names[j][8 + i]));
                    }
                }
            }
        }
        let slots = ot::support_slots(cx.root, member);
        let taken: Vec<i64> = slots.iter().filter_map(|q| cx.int(q)).collect();
        for (n, q) in slots.iter().enumerate() {
            ui.label(trf("Support skill {0}", &[&(n + 1).to_string()]));
            let id = cx.int(q).unwrap_or(0);
            let current = if id <= 0 { none.to_string() } else { have.iter().find(|h| h.0 == id).map_or_else(|| ot::support_name(kind, id).map_or_else(|| id.to_string(), str::to_string), |h| h.1.to_string()) };
            if !cx.can_edit(q) {
                ui.label(current); // i18n-ok: a skill name from the game, or already translated
            } else {
                let mut list = vec![none.to_string()];
                list.extend(have.iter().filter(|h| h.0 == id || !taken.contains(&h.0)).map(|h| h.1.to_string()));
                if cx.modified(q) {
                    super::note_edited(ui);
                }
                if let Some(Value::String(pick)) = choice_editor_named(ui, &format!("{member}sup{n}"), &current, &list, 240.0, &trf("Support skill {0}", &[&(n + 1).to_string()])) {
                    let v = if pick == none { 0 } else { have.iter().find(|h| h.1 == pick).map_or(id, |h| h.0) };
                    if v != id {
                        cx.set(q, Value::from(v));
                    }
                }
            }
            ui.end_row();
        }
    });
    ui.weak(tr("A piece picked here is added; the one it replaces is not put back in the bag. Support skills can be equipped once each, from the ones this traveller has learned."));
}

/// Learned job and support skills of every job, as on/off chips, eight job skills then four
/// support skills per job.
fn skills(ui: &mut Ui, cx: &mut GameCtx, kind: &str, member: &str, accent: Color32) {
    let learned = ot::learned(cx.root, member);
    let (jobs, names) = ot::skill_names(kind);
    let all: Vec<String> = learned.iter().flatten().flatten().cloned().collect();
    if all.is_empty() {
        ui.weak(tr("This save has no job skills for this traveller."));
        return;
    }
    let missing = all.iter().filter(|q| !cx.flag(q) && cx.can_edit(q)).count();
    if ui.add_enabled(missing > 0, egui::Button::new(tr("Learn all skills"))).clicked() {
        for q in &all {
            if !cx.flag(q) && cx.can_edit(q) {
                cx.set(q, Value::Bool(true));
            }
        }
    }
    let narrow = ui.available_width() < 640.0;
    egui::ScrollArea::vertical().show_list(ui, ("ot_skills", member), 360.0, |ui| {
        egui::Grid::new(("ot_skill_grid", member)).num_columns(if narrow { 1 } else { 2 }).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for (j, flags) in learned.iter().enumerate() {
                if flags.iter().all(Option::is_none) {
                    continue;
                }
                ui.label(RichText::new(jobs[j]).strong()); // i18n-ok: a job name from the game
                if narrow {
                    ui.end_row();
                }
                ui.vertical(|ui| {
                    for part in [0..8, 8..12] {
                        ui.horizontal_wrapped(|ui| {
                            for i in part {
                                if let Some(q) = &flags[i] {
                                    let queued = cx.edits.len();
                                    let was = cx.flag(q);
                                    cx.chip(ui, names[j][i], q, accent);
                                    // A support skill that is unlearned is taken off too.
                                    if i >= 8 && was && cx.edits.len() > queued {
                                        if let Some(id) = ot::support_id(kind, j, i - 8) {
                                            for s in ot::support_slots(cx.root, member) {
                                                if cx.int(&s) == Some(id) && cx.can_edit(&s) {
                                                    cx.set(&s, Value::from(0));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        });
                    }
                });
                ui.end_row();
            }
        });
    });
    ui.weak(tr("Each job lists its eight job skills, then its four support skills. Ticking a skill learns it without spending JP; a skill only works while the traveller has that job."));
}
