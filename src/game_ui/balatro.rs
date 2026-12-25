//! Balatro: the playing cards and jokers of the run in `save.jkr`.
//!
//! A card's rank, suit, enhancement, edition and seal each live in several places of its table,
//! so a change here rewrites the card as a whole. Cards a mod has given its own values stay as
//! they are.

use super::{panel, GameCtx};
use crate::fmt::balatro_cards::{EDITIONS, ENHANCEMENTS, NO_EDITION, NO_SEAL, PLAIN, RANKS, SEALS, SUITS};
use crate::i18n::{tr, trf};
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Ui};
use serde_json::{json, Map, Value};
use crate::widgets::ScrollLock;

const AREAS: [(&str, &str); 4] = [("deck", "Draw pile"), ("hand", "Hand"), ("discard", "Discard pile"), ("play", "In play")];

fn num(f: f64) -> Value {
    if f.fract() == 0.0 {
        Value::from(f as i64)
    } else {
        Value::from(f)
    }
}

fn text<'a>(v: &'a Value, p: &str) -> Option<&'a str> {
    v.pointer(p).and_then(Value::as_str)
}

/// The card's place in `RANKS` and `SUITS`, when it is one of the game's own 52.
fn face(card: &Value) -> Option<(usize, usize)> {
    let suit = SUITS.iter().position(|s| Some(s.0) == text(card, "/base/suit"))?;
    let rank = RANKS.iter().position(|r| Some(r.0) == text(card, "/base/value"))?;
    let id = format!("{}_{}", SUITS[suit].1, RANKS[rank].1);
    (text(card, "/save_fields/card") == Some(id.as_str())).then_some((rank, suit))
}

/// The card as another rank and suit. `colour` is what the save's cards of that suit are drawn in.
fn with_face(card: &Value, rank: usize, suit: usize, colour: Option<&Value>) -> Option<Value> {
    let (_, old_suit) = face(card)?;
    let mut c = card.clone();
    let (r, s) = (&RANKS[rank], &SUITS[suit]);
    c["save_fields"]["card"] = json!(format!("{}_{}", s.1, r.1));
    let base = c.get_mut("base")?.as_object_mut()?;
    for (k, v) in [
        ("suit", json!(s.0)),
        ("value", json!(r.0)),
        ("name", json!(format!("{} of {}", r.0, s.0))),
        ("id", json!(rank + 2)),
        ("nominal", json!(r.2)),
        ("face_nominal", num(r.3)),
        ("suit_nominal", json!(s.2)),
        ("suit_nominal_original", json!(s.2)),
    ] {
        if base.contains_key(k) {
            base.insert(k.into(), v);
        }
    }
    if let (true, Some(colour)) = (suit != old_suit && base.contains_key("colour"), colour) {
        base.insert("colour".into(), colour.clone());
    }
    Some(c)
}

fn enhancement(card: &Value) -> Option<usize> {
    ENHANCEMENTS.iter().position(|e| text(card, "/save_fields/center") == Some(e.center) && text(card, "/ability/name") == Some(e.name))
}

fn with_enhancement(card: &Value, to: usize) -> Option<Value> {
    enhancement(card)?;
    let e = &ENHANCEMENTS[to];
    let mut c = card.clone();
    c["save_fields"]["center"] = json!(e.center);
    if c.get("label").is_some() {
        c["label"] = json!(e.label);
    }
    let a = c.get_mut("ability")?.as_object_mut()?;
    a.insert("name".into(), json!(e.name));
    a.insert("effect".into(), json!(e.effect));
    a.insert("set".into(), json!(e.set()));
    a.remove("order");
    a.remove("extra");
    if let Some(n) = e.order {
        a.insert("order".into(), json!(n));
    }
    for (k, v) in PLAIN {
        a.insert(k.into(), num(v));
    }
    for &(k, v) in e.values {
        a.insert(k.into(), num(v));
    }
    Some(c)
}

fn edition(card: &Value) -> Option<usize> {
    match card.get("edition") {
        None | Some(Value::Bool(false)) => Some(0),
        Some(Value::Object(m)) if m.is_empty() => Some(0),
        Some(Value::Object(m)) => {
            let on: Vec<usize> = (1..EDITIONS.len()).filter(|&i| m.get(EDITIONS[i].1) == Some(&Value::Bool(true))).collect();
            let [i] = on[..] else { return None };
            m.get("type").is_none_or(|t| t.as_str() == Some(EDITIONS[i].1)).then_some(i)
        }
        _ => None,
    }
}

/// Saves made with the mod loader name an edition's id too, and count joker slots per card.
fn modded(card: &Value) -> bool {
    card.pointer("/ability/card_limit").is_some() || card.pointer("/ability/extra_slots_used").is_some()
}

fn with_edition(card: &Value, to: usize) -> Option<Value> {
    edition(card)?;
    let mut c = card.clone();
    let m = c.as_object_mut()?;
    let (_, id, bonus) = EDITIONS[to];
    if id.is_empty() {
        m.remove("edition");
        return Some(c);
    }
    let mut e = Map::new();
    e.insert(id.into(), json!(true));
    e.insert("type".into(), json!(id));
    if let Some((k, v)) = bonus {
        e.insert(k.into(), num(v));
    }
    if modded(card) {
        e.insert("key".into(), json!(format!("e_{id}")));
    }
    m.insert("edition".into(), Value::Object(e));
    Some(c)
}

fn seal(card: &Value) -> Option<usize> {
    match card.get("seal") {
        None | Some(Value::Bool(false)) => Some(0),
        Some(Value::String(s)) => SEALS.iter().skip(1).position(|n| n == s).map(|i| i + 1),
        _ => None,
    }
}

fn with_seal(card: &Value, to: usize) -> Option<Value> {
    seal(card)?;
    let mut c = card.clone();
    let m = c.as_object_mut()?;
    if to == 0 {
        m.remove("seal");
    } else {
        m.insert("seal".into(), json!(SEALS[to]));
    }
    Some(c)
}

/// One of the five things a card can be given, with its number in the lists above.
#[derive(Clone, Copy)]
enum Give {
    Rank(usize),
    Suit(usize),
    Enhancement(usize),
    Edition(usize),
    Seal(usize),
}

fn give(card: &Value, g: Give, colours: &[Option<Value>; 4]) -> Option<Value> {
    match g {
        Give::Rank(r) => with_face(card, r, face(card)?.1, None),
        Give::Suit(s) => with_face(card, face(card)?.0, s, colours[s].as_ref()),
        Give::Enhancement(e) => with_enhancement(card, e),
        Give::Edition(e) => with_edition(card, e),
        Give::Seal(s) => with_seal(card, s),
    }
}

/// A list entry as shown: only the "no edition" and "no seal" lines aren't the game's own words.
fn shown(name: &str) -> &str {
    match name {
        NO_EDITION => tr("No edition"),
        NO_SEAL => tr("No seal"),
        n => n,
    }
}

fn strings<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    names.into_iter().map(|n| shown(n).to_string()).collect()
}

/// A drop-down over `list`; the number picked.
fn pick(ui: &mut Ui, id: &str, current: &str, list: &[String], width: f32, name: &str) -> Option<usize> {
    let v = widgets::choice_editor_named(ui, id, current, list, width, name)?;
    list.iter().position(|n| Some(n.as_str()) == v.as_str())
}

pub fn deck(ui: &mut Ui, cx: &mut GameCtx) {
    // (pointer, area, rank, suit) as the file has them, so a card keeps its row when it changes.
    let mut cards: Vec<(String, usize, (usize, usize))> = vec![];
    for (a, (area, _)) in AREAS.iter().enumerate() {
        let base = format!("/cardAreas/{area}/cards");
        for (n, c) in cx.get(&base).and_then(Value::as_object).into_iter().flatten() {
            let p = format!("{base}/{n}");
            if c.get("playing_card").is_some() && cx.can_edit(&p) {
                let was = cx.baseline.pointer(&p).and_then(face).map_or((9, 0), |(r, s)| (s, 12 - r));
                cards.push((p, a, was));
            }
        }
    }
    if cards.is_empty() {
        return;
    }
    cards.sort_by(|x, y| (x.2, x.1, x.0.len(), &x.0).cmp(&(y.2, y.1, y.0.len(), &y.0)));
    let mut colours: [Option<Value>; 4] = Default::default();
    for (p, _, _) in &cards {
        if let Some((_, s)) = cx.get(p).and_then(face) {
            if colours[s].is_none() {
                colours[s] = cx.get(p).and_then(|c| c.pointer("/base/colour")).cloned();
            }
        }
    }
    let suits: Vec<String> = SUITS.iter().map(|s| format!("{} {}", s.3, s.0)).collect();
    let ranks = strings(RANKS.iter().map(|r| r.0));
    let enhancements = strings(ENHANCEMENTS.iter().map(|e| e.label));
    // A playing card can't be Negative: that edition is for jokers and consumables.
    let editions = strings(EDITIONS[..4].iter().map(|e| e.0));
    let seals = strings(SEALS);
    panel(ui, "Deck", |ui| {
        let id = egui::Id::new("bal_deck_suit");
        let mut only: usize = ui.data(|d| d.get_temp(id)).unwrap_or(0);
        let mut all: Option<Give> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Show"));
            let mut shown = vec![tr("All suits").to_string()];
            shown.extend(suits.iter().cloned());
            if let Some(i) = pick(ui, "bal_show", &shown[only.min(4)], &shown, 120.0, tr("Show")) {
                only = i;
            }
        });
        ui.data_mut(|d| d.insert_temp(id, only));
        cards.retain(|(p, _, _)| only == 0 || cx.get(p).and_then(face).is_some_and(|(_, s)| s + 1 == only));
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("Set all {0} cards shown to", &[&cards.len()]));
            let choose = tr("Choose\u{2026}");
            if let Some(i) = pick(ui, "bal_all_enh", choose, &enhancements, 120.0, tr("Enhancement")) {
                all = Some(Give::Enhancement(i));
            }
            if let Some(i) = pick(ui, "bal_all_ed", choose, &editions, 120.0, tr("Edition")) {
                all = Some(Give::Edition(i));
            }
            if let Some(i) = pick(ui, "bal_all_seal", choose, &seals, 100.0, tr("Seal")) {
                all = Some(Give::Seal(i));
            }
        });
        if let Some(g) = all {
            for (p, _, _) in &cards {
                if let Some(c) = cx.get(p).and_then(|c| give(c, g, &colours)) {
                    cx.set(p, c);
                }
            }
        }
        ui.add_space(4.0);
        let out = egui::ScrollArea::both().show_list(ui, "bal_deck", 420.0, |ui| {
            egui::Grid::new("bal_deck_grid").num_columns(6).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, "bal_deck", [tr("Rank"), tr("Card suit"), tr("Enhancement"), tr("Edition"), tr("Seal"), tr("Where")]);
                for (p, area, _) in &cards {
                    let Some(card) = cx.get(p).cloned() else { continue };
                    let mut change = None;
                    match face(&card) {
                        Some((r, s)) => {
                            let who = format!("{} \u{00B7} {}", ranks[r], suits[s]);
                            change = change.or(pick(ui, &format!("{p}r"), &ranks[r], &ranks, 84.0, &format!("{}, {who}", tr("Rank"))).map(Give::Rank));
                            change = change.or(pick(ui, &format!("{p}s"), &suits[s], &suits, 116.0, &format!("{}, {who}", tr("Card suit"))).map(Give::Suit));
                        }
                        None => {
                            ui.weak(text(&card, "/base/name").unwrap_or("?"));
                            ui.label("");
                        }
                    }
                    match enhancement(&card) {
                        Some(e) => change = change.or(pick(ui, &format!("{p}e"), &enhancements[e], &enhancements, 112.0, tr("Enhancement")).map(Give::Enhancement)),
                        None => _ = ui.weak(text(&card, "/label").unwrap_or("?")),
                    }
                    match edition(&card).filter(|&e| e < editions.len()) {
                        Some(e) => change = change.or(pick(ui, &format!("{p}d"), &editions[e], &editions, 112.0, tr("Edition")).map(Give::Edition)),
                        None => _ = ui.weak(text(&card, "/edition/type").unwrap_or("?")),
                    }
                    match seal(&card) {
                        Some(s) => change = change.or(pick(ui, &format!("{p}l"), &seals[s], &seals, 86.0, tr("Seal")).map(Give::Seal)),
                        None => _ = ui.weak(text(&card, "/seal").unwrap_or("?")),
                    }
                    ui.weak(crate::i18n::tr_any(AREAS[*area].1));
                    ui.end_row();
                    if let Some(c) = change.and_then(|g| give(&card, g, &colours)) {
                        cx.set(p, c);
                    }
                }
            });
        });
        widgets::sticky_headers(ui, "bal_deck", out.inner_rect);
    });
}

/// What goes along with the value at `ptr` (just changed from `before`), as (pointer, value).
/// A hand's chips and mult are its starting figures plus what each level adds, and scoring reads
/// them, not the level. A card sells for half its cost and the extra value kept with it, and the
/// game works the price out again from those. Only a save that holds to the rule is touched.
pub fn follows(root: &Value, ptr: &str, before: &Value, v: &Value) -> Vec<(String, Value)> {
    let n = |p: &str| root.pointer(p).and_then(Value::as_f64);
    let (Some(was), Some(now)) = (before.as_f64(), v.as_f64()) else { return vec![] };
    if let Some(hand) = ptr.strip_prefix("/GAME/hands/").and_then(|h| h.strip_suffix("/level")) {
        let at = |k: &str| format!("/GAME/hands/{hand}/{k}");
        // A level under 1 counts as the first, so nothing goes below the starting figures.
        let worked = |k: &str, level: f64| Some(n(&at(&format!("s_{k}")))? + n(&at(&format!("l_{k}")))? * (level.max(1.0) - 1.0));
        let mut out = vec![];
        for k in ["chips", "mult"] {
            if let (Some(has), Some(to)) = (n(&at(k)), worked(k, now)) {
                if Some(has) == worked(k, was) {
                    out.push((at(k), num(to)));
                }
            }
        }
        return out;
    }
    if let Some(card) = ptr.strip_suffix("/sell_cost").filter(|c| c.starts_with("/cardAreas/")) {
        let extra = format!("{card}/ability/extra_value");
        if let (Some(cost), Some(more)) = (n(&format!("{card}/cost")), n(&extra)) {
            let half = (cost / 2.0).floor().max(1.0);
            if was == half + more {
                return vec![(extra, num(now - half))];
            }
        }
    }
    vec![]
}

const JOKERS: &str = "/cardAreas/jokers/cards";
const JOKER_SLOTS: &str = "/cardAreas/jokers/config/card_limit";

/// The jokers or consumables held, left to right, with a joker's edition and stickers.
pub fn held(ui: &mut Ui, cx: &mut GameCtx, title: &str, area: &str) {
    let mut cards: Vec<(u32, String)> = cx.get(area).and_then(Value::as_object).into_iter().flatten().map(|(k, _)| (k.parse().unwrap_or(u32::MAX), format!("{area}/{k}"))).collect();
    cards.sort();
    let jokers = area == JOKERS;
    panel(ui, title, |ui| {
        if cards.is_empty() {
            ui.weak(tr("None right now."));
            return;
        }
        let stickers = ["eternal", "perishable", "rental"].iter().any(|k| cards.iter().any(|(_, p)| cx.get(&format!("{p}/ability/{k}")).is_some_and(Value::is_boolean)));
        egui::ScrollArea::horizontal().id_salt(("bal_held", title)).show_wide(ui, |ui| {
            egui::Grid::new(("bal_cards", title)).num_columns(4).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, title, [tr("Name"), tr("Sells for"), tr("Edition"), if jokers && stickers { tr("Stickers") } else { "" }]);
                for (_, p) in &cards {
                    let Some(card) = cx.get(p).cloned() else { continue };
                    let name = text(&card, "/label").or(text(&card, "/ability/name")).unwrap_or("?").to_string();
                    ui.strong(&name); // i18n-ok: the game's own name
                    ui.horizontal(|ui| cx.editor_named(ui, &format!("{p}/sell_cost"), 50.0, &format!("{name}, {}", tr("Sells for"))));
                    // A Negative joker brings a slot of its own; with the mod loader each card counts its slots.
                    let known = edition(&card).filter(|&e| jokers && cx.can_edit(p) && !(modded(&card) && e == 4) && (modded(&card) || cx.int(JOKER_SLOTS).is_some()));
                    match known {
                        Some(e) => {
                            let list = strings(EDITIONS[..if modded(&card) { 4 } else { 5 }].iter().map(|e| e.0));
                            if let Some(to) = pick(ui, &format!("{p}d"), &list[e], &list, 120.0, &format!("{name}, {}", tr("Edition"))) {
                                if let Some(c) = with_edition(&card, to) {
                                    let slots = cx.int(JOKER_SLOTS).unwrap_or(5) + i64::from(to == 4) - i64::from(e == 4);
                                    cx.set(p, c);
                                    if (to == 4) != (e == 4) {
                                        cx.set(JOKER_SLOTS, Value::from(slots));
                                    }
                                }
                            }
                        }
                        None => _ = ui.weak(edition(&card).map_or("?", |e| shown(EDITIONS[e].0))),
                    }
                    ui.horizontal(|ui| {
                        for (key, label) in [("eternal", "Eternal"), ("perishable", "Perishable"), ("rental", "Rental")] {
                            let sp = format!("{p}/ability/{key}");
                            if jokers && cx.get(&sp).is_some_and(Value::is_boolean) {
                                cx.chip(ui, label, &sp, egui::Color32::from_rgb(230, 70, 90));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, value: &str, suit: &str) -> String {
        format!(
            r#"{{["save_fields"]={{["center"]="c_base",["card"]="{id}",}},["base"]={{["suit"]="{suit}",["value"]="{value}",["name"]="{value} of {suit}",["id"]=8,["nominal"]=8,["face_nominal"]=0,["suit_nominal"]=0.02,["suit_nominal_original"]=0.02,["colour"]={{[4]=1,[1]=0.5,}},}},["label"]="Base Card",["playing_card"]=1,["ability"]={{["name"]="Default Base",["effect"]="Base",["set"]="Default",["bonus"]=0,["mult"]=0,["x_mult"]=1,["h_x_mult"]=0,["h_dollars"]=0,["p_dollars"]=0,["perma_bonus"]=5,}},}}"#
        )
    }

    fn run() -> String {
        format!(
            r#"return {{["GAME"]={{["dollars"]=4,}},["cardAreas"]={{["deck"]={{["cards"]={{[2]={},[1]={},}},["config"]={{["type"]="deck",}},}},}},}}"#,
            card("C_8", "8", "Clubs"),
            card("H_K", "King", "Hearts")
        )
    }

    const CARD: &str = "/cardAreas/deck/cards/2";

    #[test]
    fn a_hand_level_and_a_sell_value_take_what_the_game_works_out_from_them() {
        let root = json!({
            "GAME": {"hands": {"Pair": {"level": 3, "chips": 25, "mult": 3, "s_chips": 10, "l_chips": 15, "s_mult": 2, "l_mult": 1},
                               "Flush": {"level": 3, "chips": 500, "mult": 4, "s_chips": 35, "l_chips": 15, "s_mult": 4, "l_mult": 2}}},
            "cardAreas": {"jokers": {"cards": {"1": {"sell_cost": 9, "cost": 5, "ability": {"extra_value": 0}}, "2": {"sell_cost": 9, "cost": 5, "ability": {"extra_value": 3}}}}},
        });
        let got = |p: &str, before: i64, v: i64| follows(&root, p, &json!(before), &json!(v));
        assert_eq!(got("/GAME/hands/Pair/level", 2, 3), [("/GAME/hands/Pair/chips".to_string(), json!(40)), ("/GAME/hands/Pair/mult".to_string(), json!(4))]);
        // Chips that were not on the rule stay; the mult that was follows.
        assert_eq!(got("/GAME/hands/Flush/level", 1, 3), [("/GAME/hands/Flush/mult".to_string(), json!(8))]);
        assert_eq!(got("/cardAreas/jokers/cards/1/sell_cost", 2, 9), [("/cardAreas/jokers/cards/1/ability/extra_value".to_string(), json!(7))]);
        assert!(got("/cardAreas/jokers/cards/2/sell_cost", 4, 9).is_empty());
        assert!(got("/GAME/dollars", 4, 9).is_empty());
    }

    #[test]
    fn a_card_becomes_a_glass_ace_of_hearts_with_a_red_seal_and_back() {
        let raw = run();
        let mut doc = crate::fmt::lua::parse(&raw).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw.as_bytes());
        let plain = doc.view.pointer(CARD).unwrap().clone();
        assert_eq!(face(&plain), Some((6, 2)));
        let none: [Option<Value>; 4] = Default::default();
        let mut c = plain.clone();
        for g in [Give::Rank(12), Give::Suit(1), Give::Enhancement(4), Give::Edition(3), Give::Seal(2)] {
            c = give(&c, g, &none).unwrap();
        }
        doc.set(CARD, c.clone()).unwrap();
        assert!(doc.reshaped());
        let out = doc.to_bytes().unwrap();
        let back = crate::fmt::lua::parse(std::str::from_utf8(&out).unwrap()).unwrap();
        assert!(doc.agrees_with(&back));
        let b = back.view.pointer(CARD).unwrap();
        assert_eq!(text(b, "/save_fields/card"), Some("H_A"));
        assert_eq!(text(b, "/base/name"), Some("Ace of Hearts"));
        assert_eq!((b["base"]["id"].as_i64(), b["base"]["nominal"].as_i64()), (Some(14), Some(11)));
        assert_eq!((b["ability"]["x_mult"].as_i64(), b["ability"]["extra"].as_i64()), (Some(2), Some(4)));
        assert_eq!(b["edition"], json!({"type": "polychrome", "polychrome": true, "x_mult": 1.5}));
        assert_eq!(text(b, "/seal"), Some("Red"));
        assert_eq!(b["ability"]["perma_bonus"], 5);
        // The other card is untouched, and giving everything back restores the file.
        assert_eq!(back.view.pointer("/cardAreas/deck/cards/1"), doc.view.pointer("/cardAreas/deck/cards/1"));
        for g in [Give::Rank(6), Give::Suit(2), Give::Enhancement(0), Give::Edition(0), Give::Seal(0)] {
            c = give(&c, g, &none).unwrap();
        }
        assert_eq!(c, plain);
        doc.set(CARD, c).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), raw.as_bytes());
    }

    #[test]
    fn an_edition_that_opens_its_table_can_be_swapped() {
        let raw = run().replacen(r#"["label"]"#, r#"["edition"]={["foil"]=true,["type"]="foil",["chips"]=50,},["label"]"#, 1);
        for to in [0, 2, 3, 4] {
            let mut doc = crate::fmt::lua::parse(&raw).unwrap();
            let c = with_edition(doc.view.pointer(CARD).unwrap(), to).unwrap();
            doc.set(CARD, c.clone()).unwrap();
            let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
            assert_eq!(crate::fmt::lua::parse(&out).unwrap().view.pointer(CARD), Some(&c));
        }
    }

    #[test]
    fn cards_a_mod_changed_are_left_alone() {
        let none: [Option<Value>; 4] = Default::default();
        let odd = json!({"save_fields": {"center": "m_mod", "card": "X_1"}, "base": {"suit": "Moons", "value": "1"}, "ability": {"name": "Mod"}, "edition": {"mod_shiny": true}, "seal": "Mod"});
        for g in [Give::Rank(1), Give::Suit(1), Give::Enhancement(1), Give::Edition(1), Give::Seal(1)] {
            assert!(give(&odd, g, &none).is_none());
        }
    }
}
