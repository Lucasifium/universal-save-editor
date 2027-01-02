//! Dark Souls: what lies beyond the shared character sheet and inventory (`fromsoft`):
//! the flasks, attuned spells, covenants, bonfires, bosses and gestures.

use super::{panel, quick_button, tabs, Game, GameCtx};
use crate::i18n::{tr, trf};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox;
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

pub(super) fn show(g: Game, ui: &mut Ui, cx: &mut GameCtx) {
    flasks(ui, cx);
    spells(g, ui, cx);
    covenants(ui, cx);
    kindling(ui, cx);
    progress(g, ui, cx);
    if g == Game::DarkSouls2 {
        panel(ui, "Bonfires", |ui| {
            other_entry(ui, cx, tr("Show this character's bonfires"), 10);
            ui.weak(tr("The save keeps them apart from the character, so save or revert your changes first."));
        });
    }
}

/// Dark Souls II: a button for the entry `ahead` places after this one.
pub(super) fn other_entry(ui: &mut Ui, cx: &mut GameCtx, label: &str, ahead: i32) {
    let other = cx.archive.and_then(|(now, all, _)| {
        let n: i32 = now.strip_prefix("USER_DATA")?.parse().ok()?;
        all.iter().find(|e| **e == format!("USER_DATA{:03}", n + ahead))
    });
    if ui.add_enabled(other.is_some(), egui::Button::new(label)).clicked() {
        cx.open_entry = other.cloned();
    }
}

/// Labels and values, one per row; a long label wraps instead of pushing the value off a phone.
pub(super) fn grid(ui: &mut Ui, cx: &mut GameCtx, id: &str, value_w: f32, rows: &[(String, String)]) {
    let label_w = (ui.available_width() - value_w - crate::widgets::beside_box(ui) - 16.0).max(90.0);
    egui::Grid::new(("souls_grid", id)).num_columns(2).spacing([16.0, 8.0]).max_col_width(label_w.max(value_w)).show(ui, |ui| {
        for (label, p) in rows {
            cx.grid_row(ui, label, p, value_w);
        }
    });
}

fn flasks(ui: &mut Ui, cx: &mut GameCtx) {
    let all = [("Estus Flask uses", "/Flasks/Estus Flask uses"), ("Ashen Estus Flask uses", "/Flasks/Ashen Estus Flask uses"), ("Flask level", "/Flasks/Flask level")];
    let rows: Vec<(String, String)> = all.iter().filter(|r| cx.get(r.1).is_some()).map(|r| (r.0.to_string(), r.1.to_string())).collect();
    if rows.is_empty() {
        return;
    }
    panel(ui, "Estus Flasks", |ui| {
        grid(ui, cx, "flasks", 100.0, &rows);
        if rows.len() == 1 {
            ui.weak(tr("The Estus Flask goes up to +7. A higher level restores more HP."));
            return;
        }
        ui.weak(tr("The two flasks share up to 15 uses. A new number counts from your next rest at a bonfire. Both flasks have the same level, up to +10."));
    });
}

/// Attunement slots the character has, and any that hold a spell.
fn spells(g: Game, ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("/Attuned spells").cloned() else { return };
    let slots = if g == Game::DarkSouls1 { crate::fmt::ds1_more::attunement_slots } else { crate::fmt::ds3_more::attunement_slots };
    let open = cx.int("/Attributes/Attunement").map_or(0, |a| slots(a.max(0) as u64));
    let used = m.values().rposition(|v| v.as_str() != Some(crate::fmt::sekiro_inv::EMPTY)).map_or(0, |i| i + 1);
    panel(ui, "Attuned spells", |ui| {
        let rows: Vec<(String, String)> =
            m.keys().take(open.max(used)).enumerate().map(|(i, k)| (trf("Attunement slot {0}", &[&(i + 1)]), format!("/Attuned spells/{}", pointer_escape(k)))).collect();
        if rows.is_empty() {
            ui.weak(tr("Your Attunement is too low to attune a spell. Raise it to get the first slot."));
            return;
        }
        grid(ui, cx, "spells", 260.0, &rows);
        ui.weak(tr("Pick from the spells you carry. Your Attunement decides how many slots you have. A spell stays in your items while it is attuned."));
        if g == Game::DarkSouls1 {
            ui.weak(tr("A newly attuned spell has no uses until you rest at a bonfire. Spells that fill two slots have to be attuned in the game."));
        }
    });
}

/// The covenant and what was offered to each.
fn covenants(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("/Covenants").cloned() else { return };
    panel(ui, "Covenants", |ui| {
        grid(ui, cx, "covenant", 200.0, &[("Covenant".into(), "/Covenants/Covenant".into())]);
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Offerings")).strong());
        let rows: Vec<(String, String)> = m.keys().filter(|k| *k != "Covenant").map(|k| (k.clone(), format!("/Covenants/{}", pointer_escape(k)))).collect();
        super::fit_rows(ui, cx, "offerings", &rows, 100.0, 84.0);
        ui.weak(tr("What you have offered to each covenant decides your rank in it. Rewards for a rank are still given by the covenant in the game."));
    });
}

/// Bonfires that are lit, and how far each is kindled.
fn kindling(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("/Bonfires kindled").cloned() else { return };
    panel(ui, "Bonfires", |ui| {
        let rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("/Bonfires kindled/{}", pointer_escape(k)))).collect();
        if quick_button(ui, tr("Kindle every lit bonfire"), tr("Each one gives 20 Estus.")) {
            for (_, p) in &rows {
                cx.set(p, Value::from(3));
            }
        }
        egui::ScrollArea::vertical().show_list(ui, "souls_kindling", 320.0, |ui| super::fit_rows(ui, cx, "kindling", &rows, 100.0, 84.0));
        ui.weak(tr("The bonfires you have lit in the maps you have been to. 0 is lit (5 Estus) and 3 is kindled as far as it goes (20 Estus)."));
    });
}

/// What a list's ticks mean, and its buttons: (label, hover text, which entries).
struct List {
    key: &'static str,
    note: &'static str,
    buttons: Vec<(&'static str, &'static str, fn(&str) -> bool)>,
}

fn bosses() -> List {
    List {
        key: "Bosses defeated",
        note: tr("A ticked boss is marked defeated: the fight is gone and its rewards and story steps don't happen, so quests that wait for a boss can get stuck. Unticking brings the boss back to fight again."),
        buttons: vec![(tr("Complete all bosses"), tr("Bosses marked defeated stay gone; their rewards aren't given."), |_| true)],
    }
}

fn lists(g: Game) -> Vec<List> {
    let dlc: fn(&str) -> bool = |k| k.contains("(DLC)");
    let base: fn(&str) -> bool = |k| !k.contains("(DLC)");
    match g {
        Game::DarkSouls3 => vec![
            List {
                key: "Bonfires",
                note: tr("A ticked bonfire is lit, so you can warp to it. Areas marked (DLC) need the DLC."),
                buttons: vec![(tr("Unlock base game bonfires"), "", base), (tr("Unlock DLC bonfires"), tr("Only useful if you own the DLC"), dlc)],
            },
            bosses(),
            List { key: "Gestures", note: tr("A ticked gesture is unlocked, so you can pick it in the gesture menu."), buttons: vec![(tr("Unlock all gestures"), "", |_| true)] },
        ],
        Game::DarkSouls2 => vec![List {
            key: "Bonfires",
            note: tr("A ticked bonfire is lit, so you can warp to it. The one last rested at stays lit. Areas marked (DLC) need the DLC."),
            buttons: vec![(tr("Unlock base game bonfires"), "", base), (tr("Unlock DLC bonfires"), tr("Only useful if you own the DLC"), dlc)],
        }],
        Game::DarkSouls1 => vec![
            List {
                key: "Bonfire warps",
                note: tr("A ticked bonfire is in the list you can warp to. Warping itself starts once you have the Lordvessel. Areas marked (DLC) need the DLC."),
                buttons: vec![(tr("Unlock base game bonfires"), "", base), (tr("Unlock DLC bonfires"), tr("Only useful if you own the DLC"), dlc)],
            },
            bosses(),
        ],
        _ => vec![],
    }
}

pub(super) fn progress(g: Game, ui: &mut Ui, cx: &mut GameCtx) {
    let lists: Vec<List> = lists(g).into_iter().filter(|l| cx.get(&format!("/{}", pointer_escape(l.key))).is_some()).collect();
    if lists.is_empty() {
        return;
    }
    panel(ui, "Progress", |ui| {
        let names: Vec<String> = lists.iter().map(|l| l.key.to_string()).collect();
        let l = &lists[tabs(ui, "souls_progress_tab", &names)];
        let base = format!("/{}", pointer_escape(l.key));
        let Some(Value::Object(m)) = cx.get(&base).cloned() else { return };
        let on = m.values().filter(|v| v.as_bool() == Some(true)).count();
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("{0} of {1}", &[&on, &m.len()]));
            for (label, tip, pick) in &l.buttons {
                if quick_button(ui, label, tip) {
                    for p in m.keys().filter(|k| pick(k)).map(|k| format!("{base}/{}", pointer_escape(k))) {
                        if cx.can_edit(&p) {
                            cx.set(&p, Value::Bool(true));
                        }
                    }
                }
            }
        });
        egui::ScrollArea::vertical().show_list(ui, ("souls_progress", l.key), 320.0, |ui| {
            let rows: Vec<(&String, &Value)> = m.iter().collect();
            super::row_columns(ui, 300.0, rows.len(), |ui, range, _| {
                for (k, v) in &rows[range] {
                    let p = format!("{base}/{}", pointer_escape(k));
                    let mut b = v.as_bool().unwrap_or(false);
                    let text = if cx.modified(&p) { RichText::new(k.as_str()).color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { RichText::new(k.as_str()) };
                    let edit = cx.can_edit(&p);
                    if ui.add_enabled_ui(edit, |ui| crate::widgets::checkbox(ui, &mut b, text)).inner.changed() {
                        cx.set(&p, Value::Bool(b));
                    }
                }
            });
        });
        ui.weak(l.note);
    });
}
