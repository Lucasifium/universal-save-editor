//! Slay the Spire 2: the deck, relics and potions of the run in progress (`current_run.save`).

use super::simple::sts2_ids::{CARDS, CARDS_IDS, POTIONS, POTIONS_IDS, RELICS, RELICS_IDS};
use super::{panel, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};
use std::sync::OnceLock;

/// Curses, statuses and quest cards, which have no upgraded form.
static PLAIN: &str = include_str!("ids/spire2_plain.txt");

fn can_upgrade(id: &str) -> bool {
    CARDS_IDS.contains(&id) && !PLAIN.split_whitespace().any(|p| id.split_once('.').is_some_and(|i| i.1 == p))
}

fn name_of(names: &[(&str, &str)], id: &str) -> String {
    names.iter().find(|n| n.0 == id).map_or_else(|| id.to_string(), |n| n.1.to_string())
}

/// Ids to pick from, with the name shown for each.
#[derive(Default)]
struct Names {
    ids: Vec<&'static str>,
    shown: Vec<String>,
}

impl Names {
    /// The names of `ids`, A to Z.
    fn new(names: &'static [(&str, &str)], ids: &[&str]) -> Names {
        let mut out = Names::default();
        for n in names.iter().filter(|n| ids.contains(&n.0)) {
            out.push(n.0, n.1);
        }
        out
    }

    fn push(&mut self, id: &'static str, name: &str) {
        self.ids.push(id);
        self.shown.push(name.to_string());
    }
}

fn cards_known() -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| Names::new(CARDS, CARDS_IDS))
}

fn relics_known() -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| Names::new(RELICS, RELICS_IDS))
}

fn potions_known() -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| Names::new(POTIONS, POTIONS_IDS))
}

/// A drop-down of names showing `current`; the id picked.
fn pick(ui: &mut Ui, id: &str, names: &Names, current: &str, spoken: &str) -> Option<String> {
    let v = widgets::choice_editor_named(ui, id, current, &names.shown, 200.0, spoken)?;
    names.shown.iter().position(|n| Some(n.as_str()) == v.as_str()).map(|n| names.ids[n].to_string())
}

fn id_of(v: &Value) -> &str {
    v.get("id").and_then(Value::as_str).unwrap_or_default()
}

fn upgraded(card: &Value) -> bool {
    card.get("current_upgrade_level").and_then(Value::as_i64).unwrap_or(0) > 0
}

/// The card with or without its upgrade. The game leaves the key out at 0.
fn with_upgrade(card: &Value, on: bool) -> Value {
    let mut c = card.clone();
    if let Some(m) = c.as_object_mut() {
        m.shift_remove("current_upgrade_level");
        if on {
            let rest = std::mem::take(m);
            m.insert("current_upgrade_level".into(), json!(1));
            m.extend(rest);
        }
    }
    c
}

fn list(cx: &GameCtx, p: &str) -> Option<Vec<Value>> {
    cx.get(p).and_then(Value::as_array).cloned()
}

/// Marks the open tab as changed when the list at `p` was.
fn mark(ui: &Ui, cx: &GameCtx, p: &str) {
    if cx.modified(p) {
        super::note_edited(ui);
    }
}

fn deck(ui: &mut Ui, cx: &mut GameCtx, me: &str) {
    let at = format!("{me}/deck");
    let Some(cards) = list(cx, &at) else { return };
    let all = cards_known();
    let mut next = None;
    panel(ui, "Deck", |ui| {
        mark(ui, cx, &at);
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("Cards: {0}", &[&cards.len()]));
            if let Some(id) = pick(ui, "sts2_add_card", all, tr("Add a card\u{2026}"), tr("Add a card")) {
                let mut more = cards.clone();
                more.push(json!({"floor_added_to_deck": 1, "id": id}));
                next = Some(more);
            }
            let plain = |c: &Value| !upgraded(c) && can_upgrade(id_of(c));
            if super::quick_action(ui, tr("Upgrade the whole deck"), tr("Upgrades every card that isn't upgraded yet. Curses and statuses stay as they are."), cards.iter().any(plain), tr("Every card is already upgraded.")) {
                next = Some(cards.iter().map(|c| if plain(c) { with_upgrade(c, true) } else { c.clone() }).collect());
            }
        });
        let out = egui::ScrollArea::both().show_list(ui, "sts2_deck", 420.0, |ui| {
            egui::Grid::new("sts2_deck_grid").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, "sts2_deck", [tr("Card"), tr("Upgraded"), ""]);
                for (n, c) in cards.iter().enumerate() {
                    let name = name_of(CARDS, id_of(c));
                    if let Some(new) = pick(ui, &format!("sts2_card{n}"), all, &name, tr("Card")) {
                        let mut l = cards.clone();
                        // Another card starts from its own values.
                        let fresh = json!({"floor_added_to_deck": c.get("floor_added_to_deck").cloned().unwrap_or(json!(1)), "id": new});
                        l[n] = with_upgrade(&fresh, upgraded(c) && can_upgrade(&new));
                        next = Some(l);
                    }
                    if can_upgrade(id_of(c)) || upgraded(c) {
                        let mut on = upgraded(c);
                        let r = ui.push_id(("sts2_up", n), |ui| ui.checkbox(&mut on, "")).inner;
                        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, format!("{name}, {}", tr("Upgraded"))));
                        if r.changed() {
                            let mut l = cards.clone();
                            l[n] = with_upgrade(c, on);
                            next = Some(l);
                        }
                    } else {
                        ui.weak("\u{2013}");
                    }
                    if widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[&name]), tr("Remove")).clicked() {
                        let mut l = cards.clone();
                        l.remove(n);
                        next = Some(l);
                    }
                    ui.end_row();
                }
            });
        });
        widgets::sticky_headers(ui, "sts2_deck", out.inner_rect);
    });
    if let Some(l) = next {
        cx.set(&at, Value::Array(l));
    }
}

fn relics(ui: &mut Ui, cx: &mut GameCtx, me: &str) {
    let at = format!("{me}/relics");
    let Some(owned) = list(cx, &at) else { return };
    let mut next = None;
    panel(ui, "Relics", |ui| {
        mark(ui, cx, &at);
        let mut free = Names::default();
        let known = relics_known();
        for (id, name) in known.ids.iter().zip(&known.shown).filter(|(id, _)| !owned.iter().any(|r| id_of(r) == **id)) {
            free.push(id, name);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("Relics: {0}", &[&owned.len()]));
            if let Some(id) = pick(ui, "sts2_add_relic", &free, tr("Add a relic\u{2026}"), tr("Add a relic")) {
                let mut more = owned.clone();
                more.push(json!({"floor_added_to_deck": 1, "id": id}));
                next = Some(more);
            }
        });
        let out = egui::ScrollArea::both().show_list(ui, "sts2_relics", 420.0, |ui| {
            egui::Grid::new("sts2_relic_grid").num_columns(2).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, "sts2_relics", [tr("Relic"), ""]);
                for (n, r) in owned.iter().enumerate() {
                    let name = name_of(RELICS, id_of(r));
                    if let Some(new) = pick(ui, &format!("sts2_relic{n}"), &free, &name, tr("Relic")) {
                        let mut l = owned.clone();
                        l[n] = json!({"floor_added_to_deck": r.get("floor_added_to_deck").cloned().unwrap_or(json!(1)), "id": new});
                        next = Some(l);
                    }
                    if widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[&name]), tr("Remove")).clicked() {
                        let mut l = owned.clone();
                        l.remove(n);
                        next = Some(l);
                    }
                    ui.end_row();
                }
            });
        });
        widgets::sticky_headers(ui, "sts2_relics", out.inner_rect);
        ui.weak(tr("What a relic gives when you pick it up (max HP, gold, extra energy) isn't added with it. Set those yourself on the other tabs."));
    });
    if let Some(l) = next {
        for bag in [format!("{me}/relic_grab_bag/relic_id_lists"), "/shared_relic_grab_bag/relic_id_lists".to_string()] {
            let kinds: Vec<String> = cx.get(&bag).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default();
            for k in kinds {
                let p = format!("{bag}/{k}");
                let Some(ids) = list(cx, &p) else { continue };
                let before = cx.baseline.pointer(&p).and_then(Value::as_array).cloned().unwrap_or_default();
                let next = with_bag(&ids, &before, &owned, &l);
                if next != ids {
                    cx.set(&p, Value::Array(next));
                }
            }
        }
        cx.set(&at, Value::Array(l));
    }
}

/// `bag` once the relics held went from `owned` to `held`: what was picked up can't turn up
/// again, and what was put down goes back to where the file (`before`) had it.
fn with_bag(bag: &[Value], before: &[Value], owned: &[Value], held: &[Value]) -> Vec<Value> {
    let has = |l: &[Value], id: &Value| l.iter().any(|r| Some(id_of(r)) == id.as_str());
    let mut out: Vec<Value> = bag.iter().filter(|i| has(owned, i) || !has(held, i)).cloned().collect();
    for (n, id) in before.iter().enumerate() {
        if has(owned, id) && !has(held, id) && !out.contains(id) {
            // Behind the nearest one that stood before it in the file.
            let at = before[..n].iter().rev().find_map(|p| out.iter().position(|o| o == p)).map_or(0, |p| p + 1);
            out.insert(at, id.clone());
        }
    }
    out
}

/// The potions with `id` (none: empty) in `slot`, in the order of the slots.
fn with_potion(held: &[Value], slot: i64, id: Option<&str>) -> Vec<Value> {
    let slot_of = |v: &Value| v.get("slot_index").and_then(Value::as_i64).unwrap_or(0);
    let mut out: Vec<Value> = held.iter().filter(|v| slot_of(v) != slot).cloned().collect();
    if let Some(id) = id {
        out.push(json!({"id": id, "slot_index": slot}));
    }
    out.sort_by_key(slot_of);
    out
}

fn potions(ui: &mut Ui, cx: &mut GameCtx, me: &str) {
    let at = format!("{me}/potions");
    let Some(held) = list(cx, &at) else { return };
    const EMPTY: &str = "";
    let known = potions_known();
    let slots = cx.int(&format!("{me}/max_potion_slot_count")).unwrap_or(0).clamp(0, 20);
    panel(ui, "Potions", |ui| {
        mark(ui, cx, &at);
        let mut all = Names::default();
        all.push(EMPTY, tr("Empty slot"));
        for (id, name) in known.ids.iter().zip(&known.shown) {
            all.push(id, name);
        }
        super::row_columns(ui, 340.0, slots as usize, |ui, range, col| {
            egui::Grid::new(("sts2_potions", col)).num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                for n in range.start as i64..range.end as i64 {
                    let slot = trf("Inventory slot {0}", &[&(n + 1)]);
                    let id = held.iter().find(|p| p.get("slot_index").and_then(Value::as_i64) == Some(n)).map_or(EMPTY, id_of);
                    let name = if id.is_empty() { tr("Empty slot").to_string() } else { name_of(POTIONS, id) };
                    ui.label(&slot); // i18n-ok: translated above
                    if let Some(new) = pick(ui, &format!("sts2_potion{n}"), &all, &name, &slot) {
                        cx.set(&at, Value::Array(with_potion(&held, n, Some(new.as_str()).filter(|n| !n.is_empty()))));
                    }
                    ui.end_row();
                }
            });
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let me = "/players/0";
    deck(ui, cx, me);
    relics(ui, cx, me);
    potions(ui, cx, me);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relics_leave_the_bags_and_come_back() {
        let ids = |l: &[&str]| l.iter().map(|i| json!(i)).collect::<Vec<_>>();
        let held = |l: &[&str]| l.iter().map(|i| json!({"id": i})).collect::<Vec<_>>();
        let file = ids(&["a", "b", "c"]);
        let less = with_bag(&file, &file, &held(&["x"]), &held(&["x", "b"]));
        assert_eq!(less, ids(&["a", "c"]));
        assert_eq!(with_bag(&less, &file, &held(&["x", "b"]), &held(&["x"])), file);
        // One relic for another.
        assert_eq!(with_bag(&less, &file, &held(&["x", "b"]), &held(&["x", "a"])), ids(&["b", "c"]));
    }

    #[test]
    fn upgrades_come_and_go_and_leave_the_card_as_it_was() {
        let c = json!({"floor_added_to_deck": 3, "id": "CARD.BASH"});
        let up = with_upgrade(&c, true);
        assert_eq!(up.to_string(), r#"{"current_upgrade_level":1,"floor_added_to_deck":3,"id":"CARD.BASH"}"#);
        assert_eq!(with_upgrade(&up, false).to_string(), c.to_string());
        assert!(can_upgrade("CARD.BASH") && !can_upgrade("CARD.GREED") && !can_upgrade("CARD.DEPRECATED_CARD"));
        for p in PLAIN.split_whitespace() {
            assert!(CARDS_IDS.contains(&format!("CARD.{p}").as_str()), "{p}");
        }
    }

    #[test]
    fn potions_stay_in_slot_order() {
        let held = [json!({"id": "A", "slot_index": 0}), json!({"id": "B", "slot_index": 2})];
        assert_eq!(with_potion(&held, 1, Some("C"))[1], json!({"id": "C", "slot_index": 1}));
        assert_eq!(with_potion(&held, 0, None), held[1..]);
    }
}
