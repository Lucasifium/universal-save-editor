//! Heroes of Might and Magic III: one hero's skills, spells and backpack at a time.

use super::tick_groups::{self, Group, Tick};
use super::{panel, quick_action, row_columns, GameCtx};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use crate::widgets::choice_editor_named;
use eframe::egui::{self, Ui};
use serde_json::Value;

/// The game's hero screen has room for eight.
const MOST_SKILLS: usize = 8;

fn keys(cx: &GameCtx, at: &str) -> Vec<String> {
    cx.get(at).and_then(Value::as_object).map_or(vec![], |m| m.keys().cloned().collect())
}

/// The chosen hero, kept while the save is open.
fn chosen(ui: &Ui, heroes: &[String]) -> String {
    ui.data(|d| d.get_temp::<String>(egui::Id::new("heroes3_hero"))).filter(|h| heroes.contains(h)).unwrap_or_else(|| heroes[0].clone())
}

/// The drop-down at the top of each of the hero's sections.
fn choose(ui: &mut Ui, section: &str, heroes: &[String]) {
    let now = chosen(ui, heroes);
    ui.horizontal(|ui| {
        ui.label(tr("Hero"));
        if let Some(to) = choice_editor_named(ui, section, &now, heroes, 260.0, tr("Hero")) {
            ui.data_mut(|d| d.insert_temp(egui::Id::new("heroes3_hero"), to.to_string()));
        }
    });
    ui.add_space(4.0);
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let heroes = keys(cx, "/Skills");
    if heroes.is_empty() {
        return;
    }
    let hero = pointer_escape(&chosen(ui, &heroes));
    skills(ui, cx, &heroes, &format!("/Skills/{hero}"));
    spells(ui, cx, &heroes, &format!("/Spells/{hero}"));
    backpack(ui, cx, &heroes, &format!("/Backpack/{hero}"));
}

fn spells(ui: &mut Ui, cx: &mut GameCtx, heroes: &[String], at: &str) {
    let mut names = keys(cx, at);
    names.sort_unstable();
    let paths: Vec<String> = names.iter().map(|n| format!("{at}/{n}")).collect();
    panel(ui, tr("Spells in the book"), |ui| {
        choose(ui, "heroes3_spells", heroes);
        let off: Vec<&String> = paths.iter().filter(|p| !cx.flag(p)).collect();
        let label = format!("{} ({})", tr("Learn every spell"), chosen(ui, heroes));
        if quick_action(ui, &label, tr("Writes every spell into this hero's spell book."), !off.is_empty(), tr("There is nothing left to change.")) {
            for p in off {
                cx.set(p, Value::Bool(true));
            }
        }
        let ticks = names.iter().zip(&paths).map(|(n, p)| Tick { name: n.clone(), on: cx.flag(p), changed: cx.modified(p), can_edit: cx.can_edit(p) }).collect();
        if let Some((_, i)) = tick_groups::show(ui, at, &[Group { title: String::new(), ticks }]) {
            let on = !cx.flag(&paths[i]);
            cx.set(&paths[i], Value::Bool(on));
        }
    });
}

fn skills(ui: &mut Ui, cx: &mut GameCtx, heroes: &[String], at: &str) {
    let mut names = keys(cx, at);
    names.sort_unstable();
    let level = |cx: &GameCtx, name: &str| cx.text(&format!("{at}/{name}")).unwrap_or_default();
    let known = names.iter().filter(|n| level(cx, n) != "None").count();
    panel(ui, &format!("{} ({known} / {MOST_SKILLS})", tr("Secondary skills")), |ui| {
        choose(ui, "heroes3_skills", heroes);
        row_columns(ui, 300.0, names.len(), |ui, range, col| {
            egui::Grid::new(("heroes3_skills", col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for name in &names[range] {
                    let p = format!("{at}/{name}");
                    cx.label(ui, name, &p);
                    let open = known < MOST_SKILLS || level(cx, name) != "None";
                    ui.add_enabled_ui(open, |ui| cx.editor(ui, &p, 130.0)).response.on_disabled_hover_text(tr("A hero can have eight secondary skills."));
                    ui.end_row();
                }
            });
        });
    });
}

fn backpack(ui: &mut Ui, cx: &mut GameCtx, heroes: &[String], at: &str) {
    let slots: Vec<String> = (1..=keys(cx, at).len()).map(|n| format!("{at}/{n}")).collect();
    let used: Vec<&String> = slots.iter().filter(|p| cx.text(p).is_some_and(|t| t != "Nothing")).collect();
    // The filled places and a few free ones behind them.
    let last = used.last().and_then(|l| slots.iter().position(|p| p == *l)).map_or(0, |i| i + 1);
    let shown = &slots[..(last + 6).min(slots.len())];
    panel(ui, &format!("{} ({} / {})", tr("Backpack"), used.len(), slots.len()), |ui| {
        choose(ui, "heroes3_backpack", heroes);
        row_columns(ui, 300.0, shown.len(), |ui, range, col| {
            egui::Grid::new(("heroes3_backpack", col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for i in range {
                    cx.label_as_is(ui, &(i + 1).to_string(), &shown[i]);
                    cx.editor(ui, &shown[i], 240.0);
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Artifacts go into the backpack. Put them on in the game, which then adds their bonuses."));
    });
}
