//! Final Fantasy Pixel Remaster (I-VI): each character's equipment and learned magic and
//! abilities by name, drawn below the screen in `simple/specs.rs`. The game is told from what the
//! characters wear (`fmt::ffpr_names::which_game`); when that is unclear, nothing here is shown.

use super::screens2::filter_box;
use super::{panel, tabs, GameCtx};
use crate::fmt::{ffpr_magic as magic, ffpr_names as names};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

const CHARS: &str = "/userData/ownedCharacterList/target";

/// `(pointer, name)` of every character in the save.
fn characters(cx: &GameCtx) -> Vec<(String, String)> {
    let n = match cx.get(CHARS) {
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    (0..n)
        .map(|i| {
            let p = format!("{CHARS}/{i}");
            let name = cx.text(&format!("{p}/name")).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("#{}", i + 1));
            (p, name)
        })
        .collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(game) = names::which_game(cx.root) else { return };
    let chars = characters(cx);
    if chars.is_empty() {
        return;
    }
    let labels: Vec<String> = chars.iter().map(|c| c.1.clone()).collect();
    panel(ui, &tr("Equipment"), |ui| {
        let who = &chars[tabs(ui, "ffpr_gear_who", &labels).min(chars.len() - 1)];
        equipment(ui, cx, game, &who.0);
    });
    panel(ui, &tr("Magic and abilities"), |ui| {
        let who = &chars[tabs(ui, "ffpr_magic_who", &labels).min(chars.len() - 1)];
        abilities(ui, cx, game, &who.0);
    });
}

fn slot_label(slot: usize, slots: usize) -> String {
    match slot {
        0 => tr("Right hand").to_string(),
        1 => tr("Left hand").to_string(),
        2 => tr("Body").to_string(),
        3 => tr("Head").to_string(),
        // FF VI has two relic slots where the others have one for the arms.
        n if slots > 5 => trf("Relic {0}", &[&(n - 3).to_string()]),
        _ => tr("Arms").to_string(),
    }
}

/// One drop-down per slot, with the pieces of the slot's kind.
fn equipment(ui: &mut Ui, cx: &mut GameCtx, game: u8, who: &str) {
    let base = format!("{who}/equipmentList/values");
    let n = match cx.get(&base) {
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    let empty = tr("Empty").to_string();
    egui::Grid::new(("ffpr_gear", who)).num_columns(2).spacing([14.0, 5.0]).striped(true).show(ui, |ui| {
        for slot in 0..n {
            let p = format!("{base}/{slot}/contentId");
            let Some(id) = cx.int(&p) else { continue };
            let label = slot_label(slot, n);
            ui.label(&label); // i18n-ok: a slot name, already translated
            let pieces = names::pieces(game, slot);
            // A few pieces share a name: the later ones get a number.
            let mut seen = std::collections::HashMap::new();
            let shown: Vec<String> = pieces
                .iter()
                .map(|x| {
                    let n: &mut u32 = seen.entry(x.1).or_default();
                    *n += 1;
                    if *n > 1 { format!("{} ({n})", x.1) } else { x.1.to_string() }
                })
                .collect();
            let current = match (names::gear_name(game, id), pieces.iter().position(|x| i64::from(x.0) == id)) {
                (Some((_, nm)), _) if names::is_empty_piece(nm) => empty.clone(),
                (_, Some(i)) => shown[i].clone(),
                (Some((_, nm)), None) => nm.to_string(),
                (None, None) => trf("Item {0}", &[&id.to_string()]),
            };
            if !cx.can_edit(&p) || pieces.is_empty() {
                ui.label(current); // i18n-ok: a piece name from the game, or already translated
            } else {
                let none = names::empty_piece(game, slot);
                let mut list: Vec<String> = none.iter().map(|_| empty.clone()).collect();
                list.extend(shown.iter().cloned());
                if cx.modified(&p) {
                    super::note_edited(ui);
                }
                if let Some(Value::String(pick)) = choice_editor_named(ui, &format!("{p}ffpr"), &current, &list, 240.0, &label) { // i18n-ok: a widget id
                    let v = if pick == empty { none.map(i64::from) } else { shown.iter().position(|l| *l == pick).map(|i| i64::from(pieces[i].0)) };
                    if let Some(v) = v.filter(|v| *v != id) {
                        cx.set(&p, Value::from(v));
                    }
                }
            }
            ui.end_row();
        }
    });
    ui.weak(tr("A piece picked here is worn at once; the bag is left as it is, so the piece taken off isn't put back."));
}

/// The character's learned magic and abilities by name. FF VI keeps every spell with how much
/// of it is learned (100 = learned); FF II keeps each spell's level. The other games only list
/// what is learned: in FF I, III and IV spells can be ticked on and off there.
fn abilities(ui: &mut Ui, cx: &mut GameCtx, game: u8, who: &str) {
    let base = format!("{who}/abilityList/target");
    let n = match cx.get(&base) {
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    let rows: Vec<(i64, String, String)> = (0..n)
        .filter_map(|i| {
            let id = cx.int(&format!("{base}/{i}/abilityId"))?;
            let name = names::ability_name(game, id).unwrap_or_else(|| trf("Ability {0}", &[&id.to_string()]));
            Some((id, name, format!("{base}/{i}/skillLevel")))
        })
        .collect();
    if rows.is_empty() {
        ui.weak(tr("This character has no magic or abilities in this save."));
        return;
    }
    let levels = matches!(game, 2 | 6);
    // Spells this character can learn and forget here.
    let spells = if cx.tree.is_none() { cx.get(who).map(|c| magic::spells(c, game)).unwrap_or_default() } else { vec![] };
    if game == 6 {
        let magic: Vec<String> = (0..n)
            .filter(|i| cx.int(&format!("{base}/{i}/abilityId")).is_some_and(names::is_ff6_magic))
            .map(|i| format!("{base}/{i}/skillLevel"))
            .filter(|p| cx.int(p).is_some_and(|v| v < 100) && cx.can_edit(p))
            .collect();
        if ui.add_enabled(!magic.is_empty(), egui::Button::new(tr("Unlock all magic"))).clicked() {
            for p in &magic {
                cx.set(p, Value::from(100));
            }
        }
    }
    let q = filter_box(ui, &format!("ffpr_magic_q{who}"), &tr("e.g. cure"));
    if !spells.is_empty() {
        spell_ticks(ui, cx, game, who, &spells, &q);
    }
    let mut shown: Vec<&(i64, String, String)> = rows.iter().filter(|(id, nm, _)| !spells.contains(id) && (q.is_empty() || nm.to_lowercase().contains(&q))).collect();
    shown.sort_by(|a, b| a.1.cmp(&b.1));
    if !shown.is_empty() {
        egui::ScrollArea::vertical().show_list(ui, ("ffpr_magic", who), 320.0, |ui| {
            egui::Grid::new(("ffpr_magic_grid", who)).num_columns(2).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                if levels {
                    ui.label("");
                    ui.label(RichText::new(if game == 6 { tr("Learned (%)") } else { tr("Skill level") }).strong());
                    ui.end_row();
                }
                for (_, name, p) in shown {
                    ui.label(name); // i18n-ok: an ability name from the game
                    if levels {
                        cx.compact(ui, p, 90.0);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
    }
    ui.weak(match game {
        6 => tr("A spell at 100 % is learned. Learn all magic sets every spell this character has to 100 %."),
        2 => tr("Skill level is each spell's experience as the game keeps it."),
        1 | 3 if !spells.is_empty() => tr("Tick a spell to learn it. A character can know three spells of each level, so untick one first when a level is full."),
        4 if !spells.is_empty() => tr("Tick a spell to learn it. Only the kinds of magic this character already uses are listed."),
        _ => tr("Learned magic and abilities, shown only."),
    });
}

/// One tick per spell, by level where the game has spell levels, then A to Z.
fn spell_ticks(ui: &mut Ui, cx: &mut GameCtx, game: u8, who: &str, spells: &[i64], q: &str) {
    let Some(now) = cx.get(who).cloned() else { return };
    let before = cx.baseline.pointer(who).cloned();
    let mut rows: Vec<(i64, i64, String)> = spells
        .iter()
        .map(|id| (magic::level(game, *id), *id, names::ability_name(game, *id).unwrap_or_else(|| trf("Ability {0}", &[&id.to_string()]))))
        .filter(|r| q.is_empty() || r.2.to_lowercase().contains(q))
        .collect();
    rows.sort_by(|a, b| (a.0, &a.2).cmp(&(b.0, &b.2)));
    let mut change = None;
    egui::ScrollArea::vertical().show_list(ui, ("ffpr_spells", who), 320.0, |ui| {
        crate::game_ui::row_columns(ui, 260.0, rows.len(), |ui, range, _| {
            for (level, id, name) in &rows[range] {
                let known = magic::knows(&now, *id);
                let mut on = known;
                let label = if *level > 0 { trf("{0} (level {1})", &[name, &level.to_string()]) } else { name.clone() };
                let moved = before.as_ref().is_some_and(|b| magic::knows(b, *id) != known);
                let text = if moved { RichText::new(label).color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { RichText::new(label) };
                let locked = if magic::is_last(&now, game, *id) {
                    Some(tr("The only spell of its kind this character knows. Learn another one first."))
                } else if !known && !magic::has_room(&now, game, *id) {
                    Some(tr("This character already knows three spells of this level."))
                } else {
                    None
                };
                let mut r = ui.add_enabled_ui(locked.is_none(), |ui| crate::widgets::checkbox(ui, &mut on, text)).inner;
                if let Some(why) = locked {
                    r = r.on_disabled_hover_text(why);
                }
                if r.changed() {
                    change = Some((*id, on));
                }
            }
        });
    });
    let Some(edits) = change.and_then(|(id, on)| magic::set_spell(&now, game, id, on)) else { return };
    let mut next = now.clone();
    for (p, v) in &edits {
        if let Some(slot) = next.pointer_mut(p) {
            *slot = v.clone();
        }
    }
    // Back to what the save held: its own order too, so the save reads unchanged.
    match before.filter(|b| magic::same_spells(b, &next)) {
        Some(b) => {
            for p in magic::PARTS {
                if let Some(v) = b.pointer(p) {
                    cx.set(&format!("{who}{p}"), v.clone());
                }
            }
        }
        None => {
            for (p, v) in edits {
                cx.set(&format!("{who}{p}"), v);
            }
        }
    }
}
