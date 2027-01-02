//! Runs of Monster Train and Monster Train 2: gold, the Pyre and the deck. The games hide a few
//! numbers by splitting each into two doubles that add up to it, kept as sixteen bytes.

use super::simple::monster_train_ids::{CARDS, CARDS_2};
use super::{panel, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const DECK: &str = "/deckState";
/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST: i64 = i32::MAX as i64;

/// The two halves of a hidden number.
fn halves(v: &Value) -> Option<[f64; 2]> {
    let bytes: Vec<u8> = v.as_array()?.iter().map(|b| u8::try_from(b.as_u64()?).ok()).collect::<Option<_>>()?;
    let half = |at: usize| Some(f64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?));
    (bytes.len() == 16).then_some([half(0)?, half(8)?]).filter(|h| (h[0] + h[1]).is_finite())
}

/// `n` split the way the game does, keeping the first half when the two still add up exactly.
fn hidden(n: f64, first: f64) -> Value {
    let (a, b) = if first + (n - first) == n { (first, n - first) } else { (n / 2.0, n / 2.0) };
    a.to_le_bytes().into_iter().chain(b.to_le_bytes()).collect()
}

fn drag(ui: &mut Ui, was: i64, range: std::ops::RangeInclusive<i64>, name: &str) -> Option<i64> {
    let mut v = was;
    let most = *range.end();
    let r = crate::number_input::drag_sized(ui, [80.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(range).clamp_existing_to_range(false));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    (v != was && !super::only_left(&r, was as f64, v as f64, most as f64, 0)).then_some(v)
}

fn number(cx: &GameCtx, key: &str) -> Option<i64> {
    halves(cx.get(&format!("/{key}/_values"))?).map(|h| (h[0] + h[1]).round() as i64)
}

fn numbers(ui: &mut Ui, cx: &mut GameCtx) {
    let pyre = number(cx, "maxTowerHP").unwrap_or(MOST);
    let hoard = number(cx, "dragonsHoardCap").unwrap_or(MOST);
    let rows = [
        (tr("Gold"), "gold", 0, MOST),
        (tr("Pyre health"), "towerHP", 1, pyre),
        (tr("Most Pyre health"), "maxTowerHP", 1, MOST),
        (tr("Dragon's hoard"), "dragonsHoard", 0, hoard),
        (tr("Most in the dragon's hoard"), "dragonsHoardCap", 0, MOST),
        (tr("Pact shards"), "hellforgedSaveData/crystals", 0, MOST),
    ];
    panel(ui, tr("Run"), |ui| {
        row_columns(ui, 300.0, rows.len(), |ui, range, col| {
            egui::Grid::new(("monster_train_run", col)).num_columns(2).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                for &(name, key, least, most) in &rows[range] {
                    let p = format!("/{key}/_values");
                    let Some(have) = number(cx, key) else { continue };
                    cx.label(ui, name, &p);
                    if let Some(v) = drag(ui, have, least..=most.max(least), name) {
                        let first = cx.get(&p).and_then(halves).map_or(0.0, |h| h[0]);
                        cx.set(&p, hidden(v as f64, first));
                        // What it holds can't stay above a lowered maximum.
                        let holds = match key {
                            "maxTowerHP" => "towerHP",
                            "dragonsHoardCap" => "dragonsHoard",
                            _ => "",
                        };
                        if number(cx, holds).is_some_and(|now| now > v) {
                            let p = format!("/{holds}/_values");
                            let first = cx.get(&p).and_then(halves).map_or(0.0, |h| h[0]);
                            cx.set(&p, hidden(v as f64, first));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
}

fn deck(ui: &mut Ui, cx: &mut GameCtx, cards: &'static [(&'static str, &'static str, bool)]) {
    let Some(deck) = cx.get(DECK).and_then(Value::as_array).cloned() else { return };
    if deck.is_empty() || deck.iter().any(|c| c.get("cardDataID").and_then(Value::as_str).is_none()) {
        return;
    }
    let find = |id: &str| cards.iter().find(|c| c.0 == id);
    let pick: Vec<String> = cards.iter().filter(|c| c.2).map(|c| c.1.to_string()).collect();
    panel(ui, &trf("Deck ({0})", &[&deck.len()]), |ui| {
        let mut next = None;
        egui::ScrollArea::both().show_list(ui, "monster_train_deck", 520.0, |ui| {
            egui::Grid::new("monster_train_deck").num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for head in [tr("Card"), tr("Extra attack"), tr("Extra health"), tr("Extra cost"), "", ""] {
                    ui.strong(head); // i18n-ok: translated above
                }
                ui.end_row();
                for (i, card) in deck.iter().enumerate() {
                    let at = format!("{DECK}/{i}");
                    let id = card["cardDataID"].as_str().unwrap_or("");
                    let name = find(id).map_or(id, |c| c.1);
                    // A champion and the odd card enemies hand you stay what they are.
                    let free = find(id).is_some_and(|c| c.2);
                    if free {
                        if let Some(to) = choice_editor_named(ui, &at, name, &pick, 230.0, tr("Card")) {
                            if let Some(c) = cards.iter().find(|c| c.2 && Some(c.1) == to.as_str()) {
                                cx.set(&format!("{at}/cardDataID"), json!(c.0));
                            }
                        }
                    } else {
                        ui.label(name); // i18n-ok: a name of the game
                    }
                    for (head, key, least) in [(tr("Extra attack"), "additionalDamage", 0), (tr("Extra health"), "additionalMaxHP", 0), (tr("Extra cost"), "additionalCost", -9)] {
                        let p = format!("{at}/cardModifiers/{key}");
                        match cx.int(&p) {
                            Some(have) => {
                                if let Some(v) = drag(ui, have, least..=MOST, &format!("{name}, {head}")) {
                                    cx.set(&p, json!(v));
                                }
                            }
                            None => _ = ui.label(""),
                        }
                    }
                    if ui.add_enabled(free, egui::Button::new(tr("Add a copy"))).clicked() {
                        let mut d = deck.clone();
                        d.insert(i + 1, card.clone());
                        next = Some(d);
                    }
                    if ui.add_enabled(free && deck.len() > 1, egui::Button::new(tr("Remove"))).clicked() {
                        let mut d = deck.clone();
                        d.remove(i);
                        next = Some(d);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(d) = next {
            cx.set(DECK, Value::Array(d));
        }
        ui.weak(tr("A card you change keeps the upgrades of the one it replaces."));
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx, second: bool) {
    numbers(ui, cx);
    deck(ui, cx, if second { &CARDS_2 } else { &CARDS });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_numbers_read_and_write() {
        let gold = json!([23, 198, 70, 25, 11, 99, 57, 64, 233, 57, 185, 230, 244, 156, 56, 64]);
        let h = halves(&gold).unwrap();
        assert_eq!(h[0] + h[1], 50.0);
        assert_eq!(hidden(50.0, h[0]), gold);
        for n in [0.0, 1.0, 777.0, 99_999.0] {
            let h = halves(&hidden(n, h[0])).unwrap();
            assert_eq!(h[0] + h[1], n);
        }
        assert!(halves(&json!([1, 2, 3])).is_none());
        assert!(halves(&json!([0, 0, 0, 0, 0, 0, 240, 127, 0, 0, 0, 0, 0, 0, 0, 0])).is_none());
    }
}
