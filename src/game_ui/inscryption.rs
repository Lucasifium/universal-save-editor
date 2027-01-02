//! Inscryption: the decks of every act, act 1's items, and the cards collected in act 2.

use super::unlocks::Thing;
use super::{hero, note_edited, panel, quick_button, row_columns, row_grid, GameCtx};
use crate::fmt::inscryption::{blank_mod, change, deck, deck_in, is_list, items, with_deck, with_items, Card};
use crate::fmt::inscryption_names::{ACT1_SIGILS, ACT3_SIGILS, CARDS, ITEMS, SIGILS};
use crate::i18n::{tr, trf};
use crate::widgets::{self, choice_editor_named, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(170, 130, 60);

const ATTACK: &str = "attackAdjustment";
const HEALTH: &str = "healthAdjustment";

/// The item that comes with the story and goes with it.
const STORY_ITEM: &str = "SpecialDagger";

const COLLECTION: &str = "/gbcData/collection/cardIds";
const COLLECTED: &str = "/gbcCardsCollected";

/// An Inscryption save.
pub fn looks(v: &Value) -> bool {
    v.pointer("/currentRun/currency").is_some() && v.pointer("/gbcData/currency").is_some()
}

fn card_name(id: &str) -> &str {
    CARDS.iter().find(|c| c.0 == id).map_or(id, |c| c.1)
}

/// A drop-down over `(id, name)` pairs; the id picked.
fn pick<'a>(ui: &mut Ui, id: &str, now: &str, list: &[(&'a str, &str)], width: f32, spoken: &str) -> Option<&'a str> {
    let names: Vec<String> = list.iter().map(|c| c.1.to_string()).collect();
    let to = choice_editor_named(ui, id, now, &names, width, spoken)?;
    list.iter().find(|c| Some(c.1) == to.as_str()).map(|c| c.0)
}

/// Sets `p` along with whatever that changes elsewhere in the file.
fn set(cx: &mut GameCtx, p: &str, to: Value) {
    for (at, v) in change(cx.root, p, to) {
        cx.set(&at, v);
    }
}

/// One deck. `sigils` are the ones its cards can be given; a deck without any only swaps cards.
struct Deck {
    title: &'static str,
    at: &'static str,
    act: usize,
    sigils: &'static [usize],
    note: &'static str,
}

fn offered(act: usize) -> Vec<(&'static str, &'static str)> {
    CARDS.iter().filter(|c| [c.2, c.3, c.4][act - 1]).map(|c| (c.0, c.1)).collect()
}

fn deck_panel(ui: &mut Ui, cx: &mut GameCtx, d: &Deck) {
    let Some(cards) = deck_in(cx.root, d.at) else { return };
    let grows = !d.sigils.is_empty();
    if cards.is_empty() && !grows {
        return;
    }
    let offer = offered(d.act);
    let mut next: Option<Vec<Card>> = None;
    // Changes that need the save's own shape of a card change.
    let mut edit: Option<Box<dyn FnOnce(&mut Vec<Card>, &Value)>> = None;
    panel(ui, d.title, |ui| {
        ui.horizontal(|ui| {
            if cx.modified(d.at) {
                note_edited(ui);
            }
            ui.label(trf("{0} cards", &[&cards.len()]));
            if grows {
                if let Some(id) = pick(ui, &format!("{}add", d.at), tr("Add a card"), &offer, 200.0, tr("Add a card")) {
                    let mut to = cards.clone();
                    to.push(Card::new(id));
                    next = Some(to);
                }
            }
        });
        if !grows {
            row_columns(ui, 260.0, cards.len(), |ui, range, col| {
                row_grid(ui, (d.at, col), [14.0, 4.0], 30.0).show(ui, |ui| {
                    for i in range {
                        ui.label((i + 1).to_string());
                        if let Some(id) = pick(ui, &format!("{}{i}", d.at), card_name(&cards[i].id), &offer, 200.0, tr("Card")) {
                            let mut to = cards.clone();
                            to[i].id = id.to_string();
                            next = Some(to);
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(d.note); // i18n-ok: translated where the deck is described
            return;
        }
        let out = egui::ScrollArea::both().show_list(ui, d.at, 420.0, |ui| {
            egui::Grid::new((d.at, "grid")).num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, d.at, ["#", tr("Card"), tr("Added power"), tr("Added health"), tr("Added sigils"), ""]);
                for (i, c) in cards.iter().enumerate() {
                    ui.label((i + 1).to_string());
                    let name = card_name(&c.id);
                    if let Some(id) = pick(ui, &format!("{}{i}", d.at), name, &offer, 200.0, tr("Card")) {
                        let mut to = cards.clone();
                        to[i].id = id.to_string();
                        next = Some(to);
                    }
                    for what in [ATTACK, HEALTH] {
                        let was = c.total(what);
                        let mut n = was;
                        let spoken = format!("{name}, {}", if what == ATTACK { tr("Added power") } else { tr("Added health") });
                        let r = ui.add_enabled_ui(c.can_change(), |ui| crate::number_input::drag(ui, crate::number_input::drag_value(&mut n).range(-99..=99).clamp_existing_to_range(false).speed(0.1))).inner;
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, &spoken));
                        if n != was {
                            edit = Some(Box::new(move |to, blank| to[i].set_total(what, n, blank)));
                        }
                    }
                    ui.horizontal(|ui| {
                        for n in c.sigils() {
                            let sigil = SIGILS.get(n.wrapping_sub(1)).map_or_else(|| n.to_string(), |s| s.to_string());
                            if !c.owns_sigil(n) {
                                ui.label(sigil); // i18n-ok: the game's own name
                                continue;
                            }
                            if widgets::small_button(ui, format!("{sigil} \u{00D7}")).on_hover_text(trf("Remove {0}", &[&sigil])).clicked() { // i18n-ok: the game's own name
                                let mut to = cards.clone();
                                to[i].remove_sigil(n);
                                next = Some(to);
                            }
                        }
                        if c.can_change() {
                            let list: Vec<(usize, &str)> = d.sigils.iter().filter(|n| !c.sigils().contains(n)).map(|&n| (n, SIGILS[n - 1])).collect();
                            let names: Vec<String> = list.iter().map(|s| s.1.to_string()).collect();
                            let picked = choice_editor_named(ui, &format!("{}{i}sigil", d.at), tr("Add a sigil"), &names, 150.0, tr("Add a sigil"));
                            if let Some(&(n, _)) = picked.and_then(|p| list.iter().find(|s| Some(s.1) == p.as_str())) {
                                edit = Some(Box::new(move |to, blank| to[i].add_sigil(n, blank)));
                            }
                        }
                    });
                    let remove = trf("Remove {0}", &[&name]);
                    if widgets::symbol_button(ui, "\u{00D7}", &remove, &remove).clicked() {
                        let mut to = cards.clone();
                        to.remove(i);
                        next = Some(to);
                    }
                    ui.end_row();
                }
            });
        });
        widgets::sticky_headers(ui, d.at, out.inner_rect);
        if !d.note.is_empty() {
            ui.weak(d.note); // i18n-ok: translated where the deck is described
        }
    });
    if let Some(edit) = edit {
        let mut to = cards;
        edit(&mut to, &blank_mod(cx.root));
        next = Some(to);
    }
    let Some(to) = next else { return };
    let Some(v) = cx.get(d.at).map(|v| with_deck(v, &to)) else { return };
    set(cx, d.at, v);
    if d.act == 2 && cx.get(COLLECTION).is_some_and(is_list) {
        // The deck is built from the collection, so that holds at least as many of each card.
        let held = items(cx.get(COLLECTION));
        let mut all = held.to_vec();
        for c in &to {
            let want = to.iter().filter(|x| x.id == c.id).count();
            for _ in all.iter().filter(|x| **x == c.id.as_str()).count()..want {
                all.push(Value::from(c.id.as_str()));
            }
        }
        if all.len() != held.len() {
            let v = with_items(&cx.root.pointer(COLLECTION).cloned().unwrap_or_default(), all);
            cx.set(COLLECTION, v);
        }
    }
}

/// Up to three items beside the table.
fn item_panel(ui: &mut Ui, cx: &mut GameCtx, title: &str, at: &str) {
    let Some(list) = cx.get(at).filter(|l| is_list(l)).cloned() else { return };
    let held = items(Some(&list)).to_vec();
    let mut next = None;
    panel(ui, title, |ui| {
        if cx.modified(at) {
            note_edited(ui);
        }
        ui.horizontal_wrapped(|ui| {
            for (i, now) in held.iter().enumerate() {
                let id = now.as_str().unwrap_or_default();
                if id == STORY_ITEM {
                    ui.label(tr("Special Dagger"));
                    continue;
                }
                let name = ITEMS.iter().find(|c| c.0 == id).map_or(id, |c| c.1);
                ui.horizontal(|ui| {
                    if let Some(to) = pick(ui, &format!("{at}{i}"), name, ITEMS, 200.0, tr("Item")) {
                        let mut all = held.clone();
                        all[i] = Value::from(to);
                        next = Some(all);
                    }
                    let remove = trf("Remove {0}", &[&name]);
                    if widgets::symbol_button(ui, "\u{00D7}", &remove, &remove).clicked() {
                        let mut all = held.clone();
                        all.remove(i);
                        next = Some(all);
                    }
                });
            }
            // cap: there is room for three.
            if held.len() < 3 {
                if let Some(id) = pick(ui, &format!("{at}add"), tr("Add an item"), ITEMS, 200.0, tr("Add an item")) {
                    let mut all = held.clone();
                    all.push(Value::from(id));
                    next = Some(all);
                }
            }
        });
    });
    if let Some(all) = next {
        cx.set(at, with_items(&list, all));
    }
}

/// Act 2's cards: which ones are in the collection.
fn collection(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(list) = cx.get(COLLECTION).filter(|l| is_list(l)).cloned() else { return };
    let held = items(Some(&list)).to_vec();
    let in_deck: Vec<String> = cx.get("/gbcData/deck").and_then(deck).unwrap_or_default().into_iter().map(|c| c.id).collect();
    let cards: Vec<Thing> = offered(2).into_iter().map(|(id, name)| (Value::from(id), name.to_string(), 0)).collect();
    let missing: Vec<Value> = cards.iter().filter(|c| !held.contains(&c.0)).map(|c| c.0.clone()).collect();
    let mut add = vec![];
    let mut take = None;
    if !missing.is_empty() && quick_button(ui, tr("Unlock all act 2 cards"), tr("Adds one of each card you don't have yet to the act 2 collection.")) {
        add = missing.clone();
    }
    panel(ui, "Act 2 collection", |ui| {
        ui.label(trf("{0} of {1}", &[&(cards.len() - missing.len()), &cards.len()]));
        if cx.modified(COLLECTION) {
            note_edited(ui);
        }
        let q = super::simple::filter(ui, COLLECTION, cards.len());
        egui::ScrollArea::vertical().show_list(ui, COLLECTION, 420.0, |ui| {
            let shown: Vec<&Thing> = cards.iter().filter(|c| q.is_empty() || c.1.to_lowercase().contains(&q)).collect();
            row_columns(ui, 240.0, shown.len(), |ui, range, _| {
                for (id, name, _) in shown[range].iter().copied() {
                    let n = held.iter().filter(|h| *h == id).count();
                    let mut on = n > 0;
                    let text = if n > 1 { RichText::new(format!("{name} \u{00D7}{n}")) } else { RichText::new(name) }; // i18n-ok: the game's own name
                    let free = !(on && in_deck.iter().any(|d| id == d.as_str()));
                    let r = ui.add_enabled_ui(free, |ui| widgets::checkbox(ui, &mut on, text)).inner;
                    if r.on_disabled_hover_text(tr("This card is in the act 2 deck.")).changed() {
                        if on {
                            // Taken out and put back, it has as many copies as it came with.
                            let came = cx.baseline.pointer(COLLECTION).map_or(0, |l| items(Some(l)).iter().filter(|h| *h == id).count());
                            add.extend(std::iter::repeat_n(id.clone(), came.max(1)));
                        } else {
                            take = Some(id.clone());
                        }
                    }
                }
            });
        });
    });
    if let Some(id) = take {
        cx.set(COLLECTION, with_items(&list, held.iter().filter(|h| **h != id).cloned().collect()));
    } else if !add.is_empty() {
        // The list the "every card" achievement counts goes along.
        if let Some(seen) = cx.get(COLLECTED).filter(|l| is_list(l)).cloned() {
            let mut all = items(Some(&seen)).to_vec();
            for a in &add {
                if !all.contains(a) {
                    all.push(a.clone());
                }
            }
            if all.len() != items(Some(&seen)).len() {
                cx.set(COLLECTED, with_items(&seen, all));
            }
        }
        cx.set(COLLECTION, with_items(&list, held.into_iter().chain(add).collect()));
    }
}

fn values(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(&str, &str)]) {
    let rows: Vec<&(&str, &str)> = rows.iter().filter(|r| cx.get(r.1).is_some_and(Value::is_number)).collect();
    if rows.is_empty() {
        return;
    }
    row_columns(ui, 280.0, rows.len(), |ui, range, col| {
        row_grid(ui, ("inscryption", id, col), [14.0, 4.0], 90.0).show(ui, |ui| {
            for (label, p) in &rows[range] {
                cx.grid_row(ui, label, p, 90.0);
            }
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, ACCENT, "Inscryption", "", |ui| {
        cx.tile(ui, "Act 1 currency", "/currentRun/currency", ACCENT);
        cx.tile(ui, "Act 2 gold", "/gbcData/currency", ACCENT);
        cx.tile(ui, "Act 3 currency", "/part3Data/currency", ACCENT);
        cx.tile(ui, "Play time (seconds)", "/playTime", ACCENT);
    });
    let gained = tr("Added power, health and sigils are what a card gained at campfires, sacrifice stones and the like.");
    let runs = [
        ("Act 1", "Act 1 deck", "/currentRun/playerDeck", "/currentRun/consumables", [("Currency", "/currentRun/currency"), ("Lives", "/currentRun/playerLives"), ("Most lives", "/currentRun/maxPlayerLives"), ("Skull teeth", "/currentRun/skullTeeth")]),
        (
            "Kaycee's Mod",
            "Kaycee's Mod deck",
            "/ascensionData/currentRun/playerDeck",
            "/ascensionData/currentRun/consumables",
            [("Currency", "/ascensionData/currentRun/currency"), ("Lives", "/ascensionData/currentRun/playerLives"), ("Most lives", "/ascensionData/currentRun/maxPlayerLives"), ("Skull teeth", "/ascensionData/currentRun/skullTeeth")],
        ),
    ];
    for (act, title, at, bag, rows) in runs {
        if !cx.get(at).is_some_and(Value::is_object) {
            continue;
        }
        panel(ui, act, |ui| {
            values(ui, cx, act, &rows);
            deck_panel(ui, cx, &Deck { title, at, act: 1, sigils: ACT1_SIGILS, note: gained });
            item_panel(ui, cx, "Items", bag);
        });
    }
    panel(ui, "Act 2", |ui| {
        values(ui, cx, "Act 2", &[("Gold", "/gbcData/currency"), ("Packs opened", "/gbcData/packsOpened")]);
        deck_panel(ui, cx, &Deck { title: "Act 2 deck", at: "/gbcData/deck", act: 2, sigils: &[], note: tr("The deck keeps its 20 cards. A card you swap in is added to the collection too.") });
        collection(ui, cx);
    });
    if cx.get("/part3Data").is_some_and(Value::is_object) {
        panel(ui, "Act 3", |ui| {
            values(ui, cx, "Act 3", &[("Currency", "/part3Data/currency"), ("Bounty", "/part3Data/bounty"), ("Lives", "/part3Data/playerLives"), ("Most lives", "/part3Data/playerMaxLives"), ("Pelts", "/part3Data/pelts")]);
            deck_panel(ui, cx, &Deck { title: "Act 3 deck", at: "/part3Data/deck", act: 3, sigils: ACT3_SIGILS, note: "" });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_listed_once() {
        for (i, c) in CARDS.iter().enumerate() {
            assert!(CARDS[..i].iter().all(|d| d.0 != c.0 && d.1 != c.1), "{}", c.0);
        }
        for n in ACT1_SIGILS.iter().chain(ACT3_SIGILS) {
            assert_eq!(SIGILS.iter().filter(|s| **s == SIGILS[n - 1]).count(), 1);
        }
        // "Hostage File" and "Dead Byte" reach for files on the player's own disk.
        assert!(![59, 60].iter().any(|n| ACT1_SIGILS.contains(n) || ACT3_SIGILS.contains(n)));
        assert_eq!((SIGILS[58], SIGILS[59]), ("Dead Byte", "Hostage File"));
    }
}
