//! Lists of what a save has unlocked, kept as ids in the order they were earned: one tick per
//! thing, by name, grouped by the expansion it comes from. The whole list is one edit.

use super::{note_edited, panel, quick_button, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

/// One thing a save can hold: its id there, its name and which of the sets it comes from.
pub type Thing = (Value, String, usize);

pub fn list<'a>(cx: &'a GameCtx, key: &str) -> &'a [Value] {
    cx.get(&format!("/{key}")).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Whether the list can be replaced: plain JSON takes any list, other formats name theirs.
fn replaceable(cx: &GameCtx, p: &str) -> bool {
    cx.get(p).is_some_and(Value::is_array) && cx.tree.is_none_or(|t| t.editable.contains_key(p))
}

/// The first set, and each later one that `lists` already hold something from.
pub fn sets_in_use(cx: &GameCtx, sets: usize, lists: &[(&str, &[Thing])]) -> Vec<bool> {
    let mut used = vec![false; sets];
    used[0] = true;
    for (key, things) in lists {
        let held = list(cx, key);
        for t in things.iter().filter(|t| held.contains(&t.0)) {
            used[t.2] = true;
        }
    }
    used
}

/// `ids` with every one of `add` it lacks put at the end, or with every copy of `add` taken out.
fn with_ids(ids: &[Value], add: &[Value], on: bool) -> Vec<Value> {
    let mut out: Vec<Value> = ids.iter().filter(|v| on || !add.contains(v)).cloned().collect();
    if on {
        for id in add {
            if !out.contains(id) {
                out.push(id.clone());
            }
        }
    }
    out
}

/// Puts ids in a list or takes them out; back to what the file held also gets its order back.
fn set_ids(cx: &mut GameCtx, key: &str, ids: &[Value], on: bool) {
    let p = format!("/{key}");
    let next = with_ids(list(cx, key), ids, on);
    let next = match cx.baseline.pointer(&p).and_then(Value::as_array) {
        Some(b) if b.len() == next.len() && b.iter().all(|v| next.contains(v)) && next.iter().all(|v| b.contains(v)) => b.clone(),
        _ => next,
    };
    if next != list(cx, key) {
        cx.set(&p, Value::Array(next));
    }
}

#[derive(Clone, Copy)]
pub struct Ticks<'a> {
    pub title: &'a str,
    /// The list a tick stands for.
    pub key: &'a str,
    /// A list that must hold the id as well for it to count (a character has to be unlocked to be bought).
    pub also: Option<&'a str>,
    pub things: &'a [Thing],
    /// The sets' names, the base game first.
    pub sets: &'a [&'a str],
    /// The one the game can't do without.
    pub fixed: &'a str,
    pub note: &'a str,
}

/// One of the save's lists as ticks by name, grouped by expansion.
pub fn ticks(ui: &mut Ui, cx: &mut GameCtx, t: &Ticks, used: &[bool], all: Option<(&str, &str)>) {
    let p = format!("/{}", t.key);
    if !replaceable(cx, &p) || t.also.is_some_and(|k| !replaceable(cx, &format!("/{k}"))) {
        return;
    }
    let held = list(cx, t.key).to_vec();
    let before = cx.baseline.pointer(&p).and_then(Value::as_array).cloned().unwrap_or_default();
    let have = t.things.iter().filter(|x| held.contains(&x.0)).count();
    if let Some((label, tip)) = all {
        if quick_button(ui, label, tip) {
            let ids: Vec<Value> = t.things.iter().filter(|x| used[x.2]).map(|x| x.0.clone()).collect();
            set_ids(cx, t.key, &ids, true);
            if let Some(k) = t.also {
                set_ids(cx, k, &ids, true);
            }
        }
    }
    panel(ui, t.title, |ui| {
        ui.label(trf("{0} of {1}", &[&have, &t.things.len()]));
        if cx.modified(&p) {
            note_edited(ui);
        }
        let q = super::simple::filter(ui, t.key, t.things.len());
        egui::ScrollArea::vertical().show_list(ui, ("unlocks", t.key), 460.0, |ui| {
            for (set, title) in t.sets.iter().enumerate() {
                let shown: Vec<&Thing> = t.things.iter().filter(|x| x.2 == set && (q.is_empty() || x.1.to_lowercase().contains(&q))).collect();
                if shown.is_empty() {
                    continue;
                }
                if t.things.iter().any(|x| x.2 != 0) {
                    ui.add_space(6.0);
                    ui.strong(crate::i18n::tr_any(title)); // i18n-ok: translated above, or an expansion's own name
                }
                row_columns(ui, 240.0, shown.len(), |ui, range, _| {
                    for (id, name, _) in shown[range].iter().copied() {
                        let mut on = held.contains(id);
                        let text = RichText::new(name); // i18n-ok: the game's own name
                        let text = if on != before.contains(id) { text.color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { text };
                        let free = !(on && id.as_str() == Some(t.fixed));
                        let r = ui.add_enabled_ui(free, |ui| widgets::checkbox(ui, &mut on, text)).inner;
                        if r.on_disabled_hover_text(tr("Every save starts with this one.")).changed() {
                            set_ids(cx, t.key, std::slice::from_ref(id), on);
                            if let Some(k) = t.also.filter(|_| on) {
                                set_ids(cx, k, std::slice::from_ref(id), true);
                            }
                        }
                    }
                });
            }
        });
        ui.weak(t.note);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_are_added_once_and_taken_out_everywhere() {
        let v = [json!("WHIP"), json!("AXE"), json!("WHIP")];
        assert_eq!(with_ids(&v, &[json!("AXE"), json!("BONE")], true), [json!("WHIP"), json!("AXE"), json!("WHIP"), json!("BONE")]);
        assert_eq!(with_ids(&v, &[json!("WHIP")], false), [json!("AXE")]);
    }
}
