//! The Binding of Isaac: Rebirth and its expansions: what a save file has unlocked.

use super::{columns, fact, hero, panel, quick_button, row_grid, tabs, GameCtx};
use crate::fmt::isaac::{GREED, MARKS};
use crate::fmt::isaac_names::{ACHIEVEMENTS, CHALLENGES, CHARACTERS, ITEMS};
use crate::i18n::{tr, trf};
use crate::tree::esc;
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(200, 60, 60);

/// The save's counters in the order they are shown.
const COUNTERS: [&str; 17] = [
    "Mom's Heart kills", "Deaths", "Rocks broken", "Tinted rocks broken", "Poop destroyed", "Pills eaten", "Arcades entered", "Shell game plays", "Slots destroyed",
    "Shopkeepers destroyed", "Blood donations", "Angel deals taken", "Devil deals taken", "Best win streak", "Loss streak", "Coins in the donation machine", "Coins in the greed donation machine",
];

/// The numbers a list of the save holds, in its own order.
fn entries(cx: &GameCtx, base: &str) -> Vec<String> {
    cx.get(base).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

fn on(cx: &GameCtx, base: &str, keys: &[String]) -> usize {
    keys.iter().filter(|k| cx.int(&format!("{base}/{k}")) == Some(1)).count()
}

fn achievement(n: usize) -> Option<(&'static str, &'static str)> {
    ACHIEVEMENTS.get(n.checked_sub(1)?).copied()
}

fn item(n: usize) -> Option<(&'static str, &'static str)> {
    ITEMS.iter().find(|i| i.0 as usize == n).map(|i| (i.1, ""))
}

fn challenge(n: usize) -> Option<(&'static str, &'static str)> {
    CHALLENGES.get(n.checked_sub(1)?).map(|c| (*c, ""))
}

/// One of the save's lists as ticks by name, with a button that ticks everything in it.
fn ticks(ui: &mut Ui, cx: &mut GameCtx, title: &str, base: &str, name: fn(usize) -> Option<(&'static str, &'static str)>, all: (&str, &str)) {
    let keys = entries(cx, base);
    if keys.is_empty() {
        return;
    }
    let done = on(cx, base, &keys);
    panel(ui, title, |ui| {
        if quick_button(ui, all.0, all.1) {
            for k in &keys {
                cx.set(&format!("{base}/{k}"), Value::from(1));
            }
        }
        ui.label(trf("{0} of {1}", &[&done, &keys.len()]));
        egui::ScrollArea::vertical().show_list(ui, ("isaac", base), 460.0, |ui| super::row_columns(ui, 260.0, keys.len(), |ui, range, _| {
            for k in &keys[range] {
                let p = format!("{base}/{k}");
                let mut b = cx.int(&p) == Some(1);
                let n = k.parse().unwrap_or(0);
                let (text, gives) = name(n).unwrap_or(("", ""));
                let text = if text.is_empty() { format!("{title} {n}") } else { format!("{n}. {text}") };
                let shown = RichText::new(&text); // i18n-ok: the game's own name
                let shown = if cx.modified(&p) { shown.color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { shown };
                ui.horizontal(|ui| {
                    if widgets::checkbox(ui, &mut b, shown).changed() {
                        cx.set(&p, Value::from(i64::from(b)));
                    }
                    if !gives.is_empty() {
                        ui.weak(gives); // i18n-ok: the game's own name
                    }
                });
            }
        }));
    });
}

/// 0 for a mark that is missing, 1 for one won on normal, 2 on hard. A save keeps each as a bit,
/// and Repentance+ has two more for wins online.
fn done(v: i64) -> usize {
    match v {
        _ if v & 0b1010 != 0 => 2,
        _ if v & 0b0101 != 0 => 1,
        _ => 0,
    }
}

/// Wins a mark on hard, keeping what it already holds.
fn with_hard(cx: &mut GameCtx, p: &str) {
    if let Some(v) = cx.int(p).filter(|v| done(*v) != 2) {
        cx.set(p, Value::from(v | 2));
    }
}

fn marks(ui: &mut Ui, cx: &mut GameCtx) {
    let who: Vec<&str> = CHARACTERS.iter().copied().filter(|c| cx.get(&format!("/Marks/{}", esc(c))).is_some()).collect();
    if who.is_empty() {
        return;
    }
    let path = |c: &str, m: &str| format!("/Marks/{}/{}", esc(c), esc(m));
    panel(ui, "Completion marks", |ui| {
        if quick_button(ui, tr("Get every completion mark"), tr("Gives every character every mark on hard, and Greedier for Greed mode. What the marks unlock is on the Achievements tab.")) {
            for c in &who {
                for m in MARKS {
                    if cx.get(&path(c, m)).is_some() {
                        with_hard(cx, &path(c, m));
                    }
                }
            }
        }
        let names: Vec<String> = who.iter().map(|c| c.to_string()).collect();
        let t = tabs(ui, "isaac_marks", &names);
        let c = who[t.min(who.len() - 1)];
        let has: Vec<usize> = (0..MARKS.len()).filter(|&m| cx.get(&path(c, MARKS[m])).is_some()).collect();
        let mut half = has.chunks(has.len().div_ceil(2).max(1));
        let parts = [half.next().unwrap_or_default(), half.next().unwrap_or_default()];
        columns(ui, 300.0, 2, |ui, i| {
            row_grid(ui, ("isaac_marks_grid", i), [14.0, 4.0], 80.0).show(ui, |ui| {
                for &m in parts[i] {
                    let p = path(c, MARKS[m]);
                    let states = if m == GREED { [tr("Not done"), "Greed", "Greedier"] } else { [tr("Not done"), tr("Normal"), tr("Hard")] };
                    let list: Vec<String> = states.iter().map(|s| s.to_string()).collect();
                    let v = cx.int(&p).unwrap_or(0);
                    let now = &list[done(v)];
                    ui.label(MARKS[m]); // i18n-ok: the game's own name
                    if let Some(to) = widgets::choice_editor_named(ui, &p, now, &list, 130.0, MARKS[m]).and_then(|to| list.iter().position(|s| Some(s.as_str()) == to.as_str())) {
                        if to == 2 {
                            with_hard(cx, &p);
                        } else {
                            cx.set(&p, Value::from(to));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, ACCENT, "The Binding of Isaac", "", |ui| {
        cx.tile(ui, "Eden tokens", "/Counters/Eden tokens", ACCENT);
        cx.tile(ui, "Win streak", "/Counters/Win streak", ACCENT);
        for (label, base) in [("Achievements", "/Achievements"), ("Collectibles seen", "/Items seen")] {
            let keys = entries(cx, base);
            fact(ui, crate::i18n::tr_any(label), &trf("{0} of {1}", &[&on(cx, base, &keys), &keys.len()]), ACCENT);
        }
    });
    let counters: Vec<&str> = COUNTERS.into_iter().filter(|k| cx.get(&format!("/Counters/{}", esc(k))).is_some()).collect();
    panel(ui, "Counters", |ui| {
        let half = counters.len().div_ceil(2);
        columns(ui, 320.0, 2, |ui, i| {
            row_grid(ui, ("isaac_counters", i), [14.0, 4.0], 90.0).show(ui, |ui| {
                for k in counters.iter().skip(i * half).take(half) {
                    cx.grid_row(ui, k, &format!("/Counters/{}", esc(k)), 90.0);
                }
            });
        });
    });
    marks(ui, cx);
    ticks(ui, cx, "Achievements", "/Achievements", achievement, (tr("Unlock every achievement"), tr("Ticks every achievement in the save, so every character, item and floor they unlock is available.")));
    ticks(ui, cx, "Collectibles seen", "/Items seen", item, (tr("Mark every collectible as seen"), tr("Fills the Collection page of the stats menu.")));
    ticks(ui, cx, "Challenges", "/Challenges", challenge, (tr("Complete every challenge"), tr("Ticks every challenge as done.")));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_reads_as_the_best_win_it_holds() {
        assert_eq!([0, 1, 2, 3, 4, 8, 12, 15].map(done), [0, 1, 2, 2, 1, 2, 2, 2]);
    }

    #[test]
    fn names_follow_the_numbers() {
        assert_eq!(achievement(1).unwrap().0, "Magdalene");
        assert_eq!(achievement(637).unwrap().0, "Dead God");
        assert_eq!((achievement(0), achievement(641)), (None, None));
        assert_eq!((item(1).unwrap().0, item(43), challenge(1).unwrap().0), ("The Sad Onion", None, "Pitch Black"));
    }
}
