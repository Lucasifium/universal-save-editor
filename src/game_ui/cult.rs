//! Cult of the Lamb: the inventory with items to add, each follower with their traits, the
//! doctrines declared, and the cards, relics, weapons, curses, fleeces, outfits and follower
//! forms found so far. Drawn below the values of the spec in `simple/specs/part_01.rs`.
//!
//! The lists are arrays of ids, changed as one edit of the whole array, which both kinds of
//! save take (`fmt::cotl` for the packed one). Names and what may be added come from
//! `cotl_names.tsv`: things tied to the story, a boss or an event are shown but never added,
//! and an expansion's things are only offered when the save says the expansion is there.

use super::screens2::filter_box;
use super::simple::natural_cmp;
use super::{note_edited, panel, quick_button, row_columns, tabs, GameCtx};
use crate::fmt::cotl::MAX_ITEMS;
use crate::i18n::{tr, trf};
use crate::theme;
use crate::widgets::{self, choice_editor_named, ListBox};
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::OnceLock;

struct Thing {
    kind: &'static str,
    id: &'static str,
    rule: &'static str,
    name: &'static str,
    more: Vec<&'static str>,
}

fn table() -> &'static [Thing] {
    static T: OnceLock<Vec<Thing>> = OnceLock::new();
    T.get_or_init(|| {
        crate::packed_text!("fmt/data/cotl_names.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut p = l.split('\t');
                Some(Thing { kind: p.next()?, id: p.next()?, rule: p.next()?, name: p.next()?, more: p.collect() })
            })
            .collect()
    })
}

fn things(kind: &str) -> impl Iterator<Item = &'static Thing> + '_ {
    table().iter().filter(move |t| t.kind == kind)
}

fn thing(kind: &str, id: &str) -> Option<&'static Thing> {
    things(kind).find(|t| t.id == id)
}

fn name_of(kind: &str, id: &str) -> String {
    match thing(kind, id) {
        Some(t) => t.name.to_string(),
        None if id.parse::<i64>().is_ok() => trf("Unknown ({0})", &[&id]),
        None => id.to_string(),
    }
}

/// May the screen add this to the save, or take it out?
fn free(cx: &GameCtx, t: &Thing) -> bool {
    match t.rule {
        "" => true,
        "d" => cx.flag("/MAJOR_DLC"),
        "s" => cx.flag("/DLC_Sinful_Pack"),
        "h" => cx.flag("/DLC_Heretic_Pack"),
        "p" => cx.flag("/DLC_Pilgrim_Pack"),
        "c" => cx.flag("/DLC_Cultist_Pack"),
        _ => false,
    }
}

/// An array of ids as text, or `None` when it holds anything else.
fn ids(v: Option<&Value>) -> Option<Vec<String>> {
    v?.as_array()?
        .iter()
        .map(|e| match e {
            Value::String(s) => Some(s.clone()),
            v => v.as_i64().map(|n| n.to_string()),
        })
        .collect()
}

fn id_value(id: &str) -> Value {
    id.parse::<i64>().map_or_else(|_| Value::from(id), Value::from)
}

/// Sets a list of ids, with the save's own order back when it holds the same things again.
fn set_ids(cx: &mut GameCtx, path: &str, new: Vec<Value>) {
    let set = |v: &[Value]| ids(Some(&Value::from(v.to_vec()))).unwrap_or_default().into_iter().collect::<HashSet<_>>();
    let new = match cx.baseline.pointer(path) {
        Some(Value::Array(b)) if b.len() == new.len() && set(b) == set(&new) => b.clone(),
        _ => new,
    };
    if cx.get(path) != Some(&Value::Array(new.clone())) {
        cx.set(path, Value::Array(new));
    }
}

/// The list at `path` without `out` and with `add` at its end.
fn changed(cx: &GameCtx, path: &str, out: &[&str], add: &[&str]) -> Vec<Value> {
    let mut list: Vec<Value> = cx.get(path).and_then(Value::as_array).cloned().unwrap_or_default();
    list.retain(|v| !out.iter().any(|o| id_value(o) == *v));
    for a in add {
        let v = id_value(a);
        if !list.contains(&v) {
            list.push(v);
        }
    }
    list
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    inventory(ui, cx);
    followers(ui, cx);
    doctrines(ui, cx);
    unlocks(ui, cx);
}

// ---------------------------------------------------------------- inventory

const ITEMS: &str = "/items";

/// The inventory with item `at` holding `n`. A JSON save also keeps how many aren't reserved.
fn with_amount(items: &[Value], at: usize, n: i64) -> Vec<Value> {
    let mut items = items.to_vec();
    if let Some(Value::Object(m)) = items.get_mut(at) {
        let reserved = m.get("QuantityReserved").and_then(Value::as_i64).unwrap_or(0);
        m.insert("quantity".into(), n.into());
        if m.contains_key("UnreservedQuantity") {
            m.insert("UnreservedQuantity".into(), (n - reserved).into());
        }
    }
    items
}

/// The inventory with one of a new item at its end, in the form this kind of save keeps.
fn with_item(items: &[Value], id: i64, json_save: bool) -> Vec<Value> {
    let mut items = items.to_vec();
    let mut new = json!({"type": id, "quantity": 1, "QuantityReserved": 0});
    if json_save && items.first().is_none_or(|e| e.get("UnreservedQuantity").is_some()) {
        new["UnreservedQuantity"] = 1.into();
    }
    items.push(new);
    items
}

fn inventory(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Array(items)) = cx.get(ITEMS).cloned() else { return };
    // (place in the list, id, name, amount)
    let mut rows: Vec<(usize, i64, String, i64)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let id = e.get("type")?.as_i64()?;
            Some((i, id, name_of("item", &id.to_string()), e.get("quantity")?.as_i64()?))
        })
        .collect();
    rows.sort_by(|a, b| natural_cmp(&a.2, &b.2));
    panel(ui, &format!("{} ({})", tr("Inventory and storage"), rows.len()), |ui| {
        if cx.modified(ITEMS) {
            note_edited(ui);
        }
        let held: HashSet<String> = rows.iter().map(|r| r.1.to_string()).collect();
        let mut more: Vec<&Thing> = things("item").filter(|t| free(cx, t) && !held.contains(t.id)).collect();
        more.sort_by(|a, b| natural_cmp(a.name, b.name));
        if !more.is_empty() {
            let names: Vec<String> = more.iter().map(|t| t.name.to_string()).collect();
            if let Some(Value::String(pick)) = choice_editor_named(ui, "cult_add_item", tr("Add an item\u{2026}"), &names, 240.0, "") {
                if let Some(id) = more.iter().find(|t| t.name == pick).and_then(|t| t.id.parse().ok()) {
                    cx.set(ITEMS, Value::Array(with_item(&items, id, cx.tree.is_none())));
                }
            }
        }
        let q = if rows.len() >= super::simple::FILTER_FROM { filter_box(ui, "cult_items_q", tr("e.g. bone")) } else { String::new() };
        let shown: Vec<&(usize, i64, String, i64)> = rows.iter().filter(|r| q.is_empty() || r.2.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, "cult_items", 420.0, |ui| {
            row_columns(ui, 380.0, shown.len(), |ui, range, col| {
                let grid = egui::Grid::new(("cult_items_grid", col)).num_columns(2).spacing([14.0, 4.0]).max_col_width((ui.available_width() - 110.0 - 14.0 - crate::widgets::beside_box(ui)).max(90.0));
                grid.show(ui, |ui| {
                    for (at, id, name, n) in shown[range].iter().copied() {
                        let before = amount_of(cx.baseline, *id);
                        let text = RichText::new(name);
                        ui.label(if before == Some(*n) { text } else { text.color(theme::fg(ui, theme::MODIFIED)) }); // i18n-ok: an item name from the game
                        let opts = widgets::EditOpts { spoken: Some(name), name: Some(name), ..Default::default() };
                        let out = ui.horizontal(|ui| widgets::value_editor_ex(ui, &format!("cult_item_{id}_{at}"), &Value::from(*n), true, 110.0, &opts).edit).inner;
                        if let Some(v) = out.and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))) {
                            cx.set(ITEMS, Value::Array(with_amount(&items, *at, v.clamp(1, MAX_ITEMS))));
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("An added item starts at 1: type the amount you want. Story items, meals and the weapons of quests are only shown when the save already has them."));
    });
}

fn amount_of(root: &Value, id: i64) -> Option<i64> {
    root.pointer(ITEMS)?.as_array()?.iter().find(|e| e.get("type").and_then(Value::as_i64) == Some(id))?.get("quantity")?.as_i64()
}

// ---------------------------------------------------------------- followers

const FOLLOWERS: &str = "/Followers";

/// The highest number the save keeps, for values the game sets no known limit on.
const MOST: f64 = i32::MAX as f64;

/// A follower's values: label, where the field is (packed save, JSON save), and
/// its lowest and highest value.
fn fields() -> [(&'static str, [&'static str; 2], f64, f64); 11] {
    [
        (tr("Level"), ["/XPLevel", "/XPLevel"], 1.0, MOST),
        (tr("Loyalty"), ["/Adoration", "/Adoration"], 0.0, 100.0),
        (tr("Age"), ["/Age", "/Age"], 0.0, MOST),
        (tr("Life expectancy"), ["/LifeExpectancy", "/LifeExpectancy"], 1.0, MOST),
        (tr("Happiness"), ["/_happiness", "/Happiness"], 0.0, 100.0),
        (tr("Food"), ["/_satiation", "/Satiation"], 0.0, 100.0),
        (tr("Rest"), ["/_rest", "/Rest"], 0.0, 100.0),
        (tr("Illness"), ["/_illness", "/Illness"], 0.0, 100.0),
        (tr("Exhaustion"), ["/_exhaustion", "/Exhaustion"], 0.0, 100.0),
        (tr("Starvation"), ["/_starvation", "/Starvation"], 0.0, 100.0),
        (tr("Dissent"), ["/_dissent", "/Dissent"], 0.0, 100.0),
    ]
}

/// The field's pointer under whichever name this save has it.
fn field(cx: &GameCtx, who: &str, names: [&str; 2]) -> Option<String> {
    names.iter().map(|n| format!("{who}{n}")).find(|p| cx.get(p).is_some_and(|v| !v.is_null()))
}

/// Raises or empties one value of every follower; true when there was something to change.
fn set_all(cx: &mut GameCtx, values: &[([&str; 2], f64)], act: bool) -> bool {
    let n = cx.get(FOLLOWERS).and_then(Value::as_array).map_or(0, Vec::len);
    let mut any = false;
    for i in 0..n {
        for (names, want) in values {
            let Some(p) = field(cx, &format!("{FOLLOWERS}/{i}"), *names) else { continue };
            if cx.num(&p) != Some(*want) && cx.can_edit(&p) {
                any = true;
                if act {
                    let v = widgets::same_kind(cx.get(&p).unwrap_or(&Value::Null), Value::from(*want));
                    cx.set(&p, v);
                }
            }
        }
    }
    any
}

const CARED_FOR: [([&str; 2], f64); 5] =
    [(["/_satiation", "/Satiation"], 100.0), (["/_rest", "/Rest"], 100.0), (["/_illness", "/Illness"], 0.0), (["/_exhaustion", "/Exhaustion"], 0.0), (["/_starvation", "/Starvation"], 0.0)];
const LOYAL: [([&str; 2], f64); 1] = [(["/Adoration", "/Adoration"], 100.0)];

fn followers(ui: &mut Ui, cx: &mut GameCtx) {
    let n = cx.get(FOLLOWERS).and_then(Value::as_array).map_or(0, Vec::len);
    if n == 0 {
        return;
    }
    let names: Vec<String> = (0..n)
        .map(|i| {
            let p = field(cx, &format!("{FOLLOWERS}/{i}"), ["/_name", "/Name"]);
            p.and_then(|p| cx.text(&p)).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| format!("#{}", i + 1))
        })
        .collect();
    panel(ui, &format!("{} ({n})", tr("Followers")), |ui| {
        if set_all(cx, &CARED_FOR, false) && quick_button(ui, tr("Feed, rest and heal everyone"), tr("Fills every follower's food and rest and clears illness, exhaustion and starvation.")) {
            set_all(cx, &CARED_FOR, true);
        }
        if set_all(cx, &LOYAL, false) && quick_button(ui, tr("Fill everyone's loyalty"), tr("Fills every follower's loyalty bar, so each can level up at the next talk.")) {
            set_all(cx, &LOYAL, true);
        }
        let i = tabs(ui, "cult_follower", &names).min(n - 1);
        let who = format!("{FOLLOWERS}/{i}");
        if cx.modified(&who) {
            note_edited(ui);
        }
        let name = field(cx, &who, ["/_name", "/Name"]);
        let rows: Vec<(&str, String, f64, f64)> = fields().into_iter().filter_map(|(l, names, lo, hi)| Some((l, field(cx, &who, names)?, lo, hi))).collect();
        row_columns(ui, 340.0, rows.len() + usize::from(name.is_some()), |ui, range, col| {
            egui::Grid::new(("cult_follower_grid", col)).num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                for r in range {
                    let at = if name.is_some() { r.checked_sub(1) } else { Some(r) };
                    match (at, &name) {
                        (None, Some(p)) => cx.grid_row(ui, tr("Name"), p, 160.0),
                        (Some(at), _) => {
                            let (label, p, lo, hi) = &rows[at];
                            let edits = cx.edits.len();
                            cx.grid_row(ui, label, p, 110.0);
                            let read = cx.baseline.pointer(p);
                            for (_, v) in cx.edits[edits..].iter_mut().filter(|(_, v)| Some(v) != read) {
                                *v = widgets::clamp_to(Some((Value::from(*lo as i64), Value::from(*hi as i64))), v.take());
                            }
                        }
                        _ => {}
                    }
                }
            });
        });
        traits(ui, cx, &format!("{who}/Traits"));
        ui.weak(tr("Loyalty fills from 0 to 100, then the follower is ready to level up. A follower past their life expectancy can die of old age."));
    });
}

/// Can `a` be held by someone who has `b`?
fn clash(a: &Thing, b: &str) -> bool {
    a.more.first() == Some(&b) || thing("trait", b).is_some_and(|t| t.more.first() == Some(&a.id))
}

fn traits(ui: &mut Ui, cx: &mut GameCtx, path: &str) {
    let Some(have) = ids(cx.get(path)) else { return };
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Traits")).strong());
    ui.horizontal_wrapped(|ui| {
        for id in &have {
            let name = name_of("trait", id);
            let ok = thing("trait", id).is_some_and(|t| free(cx, t)) && editable(cx, path);
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(&name); // i18n-ok: a trait name from the game
                    if ok && widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[&name]), &trf("Remove {0}", &[&name])).clicked() {
                        let new = changed(cx, path, &[id], &[]);
                        set_ids(cx, path, new);
                    }
                });
            });
        }
        if have.is_empty() {
            ui.weak(tr("No traits."));
        }
    });
    if !editable(cx, path) {
        return;
    }
    let mut more: Vec<&Thing> = things("trait").filter(|t| free(cx, t) && !have.iter().any(|h| h == t.id || clash(t, h))).collect();
    more.sort_by(|a, b| natural_cmp(a.name, b.name));
    let names: Vec<String> = more.iter().map(|t| t.name.to_string()).collect();
    if let Some(Value::String(pick)) = choice_editor_named(ui, &format!("{path}add"), tr("Add a trait\u{2026}"), &names, 240.0, "") { // i18n-ok: a widget id
        if let Some(t) = more.iter().find(|t| t.name == pick) {
            let new = changed(cx, path, &[], &[t.id]);
            set_ids(cx, path, new);
        }
    }
}

/// Can this list be changed as a whole?
fn editable(cx: &GameCtx, path: &str) -> bool {
    cx.tree.is_none_or(|t| t.editable.contains_key(path))
}

// ---------------------------------------------------------------- doctrines

const DECLARED: &str = "/DoctrineUnlockedUpgrades";
const UPGRADES: &str = "/UnlockedUpgrades";
const CULT_TRAITS: &str = "/CultTraits";

/// Declares `on` and takes back `off`, with the ritual, building or trait each brings.
fn declare(cx: &mut GameCtx, on: &[&Thing], off: &[&Thing]) {
    let of = |list: &[&Thing], c: char| -> Vec<&'static str> { list.iter().filter_map(|t| t.more.get(2)?.strip_prefix(c)).collect() };
    let id = |list: &[&Thing]| -> Vec<&'static str> { list.iter().map(|t| t.id).collect() };
    for (path, out, add) in [(DECLARED, id(off), id(on)), (UPGRADES, of(off, 'u'), of(on, 'u')), (CULT_TRAITS, of(off, 't'), of(on, 't'))] {
        let new = changed(cx, path, &out, &add);
        set_ids(cx, path, new);
    }
}

static STEPS: [&str; 4] = ["I", "II", "III", "IV"];

fn doctrines(ui: &mut Ui, cx: &mut GameCtx) {
    let (Some(have), Some(_), Some(_)) = (ids(cx.get(DECLARED)), ids(cx.get(UPGRADES)), ids(cx.get(CULT_TRAITS))) else { return };
    let groups = [
        ("/WorkAndWorship", tr("Work and Worship")),
        ("/Possession", tr("Possessions")),
        ("/Food", tr("Sustenance")),
        ("/Afterlife", tr("Afterlife")),
        ("/LawAndOrder", tr("Law and Order")),
        ("/Pleasure", tr("Sins")),
    ];
    let both = tr("Both");
    panel(ui, tr("Declared doctrines"), |ui| {
        if [DECLARED, UPGRADES, CULT_TRAITS].iter().any(|p| cx.modified(p)) {
            note_edited(ui);
        }
        let can = [DECLARED, UPGRADES, CULT_TRAITS].iter().all(|p| editable(cx, p));
        row_columns(ui, 400.0, groups.len(), |ui, range, col| {
            egui::Grid::new(("cult_doctrines", col)).num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                for (key, title) in &groups[range] {
                    ui.label(RichText::new(*title).strong()); // i18n-ok: already translated
                    ui.end_row();
                    for (label, step) in STEPS.iter().zip(["1", "2", "3", "4"]) {
                        let pair: Vec<&Thing> = things("doctrine").filter(|t| t.more[0] == &key[1..] && t.more[1] == step).collect();
                        let [a, b] = pair[..] else { continue };
                        let on = |t: &Thing| have.iter().any(|h| h == t.id);
                        ui.label(*label); // i18n-ok: a Roman numeral, as the game numbers them
                        let current = match (on(a), on(b)) {
                            (true, true) => both,
                            (true, false) => a.name,
                            (false, true) => b.name,
                            _ => {
                                ui.weak(tr("Not declared yet"));
                                ui.end_row();
                                continue;
                            }
                        };
                        if can {
                            let mut list = vec![a.name.to_string(), b.name.to_string()];
                            // Two of a pair is what the game itself allows after the ending.
                            if cx.flag("/DeathCatBeaten") || current == both {
                                list.push(both.to_string());
                            }
                            if let Some(Value::String(pick)) = choice_editor_named(ui, &format!("cult_doctrine_{key}{step}"), current, &list, 240.0, &format!("{title} {label}")) { // i18n-ok: a widget id
                                match pick.as_str() {
                                    p if p == both => declare(cx, &[a, b], &[]),
                                    p if p == a.name => declare(cx, &[a], &[b]),
                                    _ => declare(cx, &[b], &[a]),
                                }
                            }
                        } else {
                            ui.label(current); // i18n-ok: a doctrine name from the game
                        }
                        ui.end_row();
                    }
                }
            });
        });
        ui.weak(tr("Swap a doctrine you have declared for the other one of its pair. The ritual, building or trait it brings is swapped with it."));
    });
}

// ---------------------------------------------------------------- unlocks

/// What can't be taken out because it is worn or in use.
fn in_use(cx: &GameCtx, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    match kind {
        "fleece" => out.extend(["/PlayerFleece", "/PlayerVisualFleece"].iter().filter_map(|p| cx.int(p)).map(|n| n.to_string())),
        "outfit" => {
            out.extend(ids(cx.get("/ClothingAssigned")).unwrap_or_default());
            for f in cx.get(FOLLOWERS).and_then(Value::as_array).into_iter().flatten() {
                out.extend(f.pointer("/Clothing").and_then(Value::as_i64).map(|n| n.to_string()));
            }
        }
        _ => {}
    }
    out
}

fn unlocks(ui: &mut Ui, cx: &mut GameCtx) {
    let kinds = [
        ("tarot", tr("Tarot cards"), "/PlayerFoundTrinkets"),
        ("relic", tr("Relics"), "/PlayerFoundRelics"),
        ("weapon", tr("Weapons"), "/WeaponPool"),
        ("curse", tr("Curses"), "/CursePool"),
        ("fleece", tr("Fleeces"), "/UnlockedFleeces"),
        ("outfit", tr("Outfits"), "/UnlockedClothing"),
        ("form", tr("Follower forms"), "/FollowerSkinsUnlocked"),
    ];
    let kinds: Vec<(&str, &str, &str, Vec<String>)> = kinds.into_iter().filter_map(|(k, title, p)| Some((k, title, p, ids(cx.get(p))?))).collect();
    if kinds.is_empty() {
        return;
    }
    panel(ui, tr("Collection"), |ui| {
        if kinds.iter().any(|k| cx.modified(k.2)) {
            note_edited(ui);
        }
        let labels: Vec<String> = kinds.iter().map(|k| format!("{} ({})", k.1, k.3.len())).collect();
        let (kind, title, path, have) = &kinds[tabs(ui, "cult_unlocks", &labels).min(kinds.len() - 1)];
        let can = editable(cx, path);
        let used = in_use(cx, kind);
        let before: HashSet<String> = ids(cx.baseline.pointer(path)).unwrap_or_default().into_iter().collect();
        // (id, name, owned, why it can't change)
        let mut rows: Vec<(String, String, bool, &str)> = Vec::new();
        for id in have {
            if rows.iter().any(|r| r.0 == *id) {
                continue;
            }
            let why = if !can || !thing(kind, id).is_some_and(|t| free(cx, t)) {
                tr("Comes from the story, a boss, an event or an expansion: shown only.")
            } else if used.contains(id) {
                tr("Being worn: take it off in the game first.")
            } else if have.len() == 1 {
                tr("The only one left: the game needs at least one.")
            } else {
                ""
            };
            rows.push((id.clone(), name_of(kind, id), true, why));
        }
        if can {
            rows.extend(things(kind).filter(|t| free(cx, t) && !have.iter().any(|h| h == t.id)).map(|t| (t.id.to_string(), t.name.to_string(), false, "")));
        }
        rows.sort_by(|a, b| natural_cmp(&a.1, &b.1));
        let missing: Vec<&str> = rows.iter().filter(|r| !r.2).map(|r| r.0.as_str()).collect();
        if !missing.is_empty() && quick_button(ui, crate::i18n::labelled(tr("Add all missing"), title), tr("Adds the ones you don't have yet. What comes from the story, a boss, an event or an expansion you don't have is left out.")) {
            let new = changed(cx, path, &[], &missing);
            set_ids(cx, path, new);
        }
        let q = filter_box(ui, &format!("cult_{kind}_q"), tr("Type to filter…"));
        let shown: Vec<&(String, String, bool, &str)> = rows.iter().filter(|r| q.is_empty() || r.1.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, ("cult_unlocks", *kind), 360.0, |ui| {
            row_columns(ui, 280.0, shown.len(), |ui, range, _| {
                for (id, name, owned, why) in shown[range].iter().copied() {
                    let mut on = *owned;
                    let text = if on == before.contains(id) { RichText::new(name) } else { RichText::new(name).color(theme::fg(ui, theme::MODIFIED)) };
                    let r = ui.add_enabled_ui(why.is_empty(), |ui| widgets::checkbox(ui, &mut on, text)).inner;
                    let r = if why.is_empty() { r } else { r.on_disabled_hover_text(*why) };
                    if r.changed() {
                        let new = if on { changed(cx, path, &[], &[id]) } else { changed(cx, path, &[id], &[]) };
                        set_ids(cx, path, new);
                    }
                }
            });
        });
        ui.weak(tr("A ticked entry is unlocked. Unticking a weapon or a curse keeps it from turning up on a crusade."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::cotl;
    use crate::tree::TreeDoc;

    fn save() -> Value {
        json!({
            "items": [{"type": 9, "quantity": 5, "QuantityReserved": 2}, {"type": 203, "quantity": 1, "QuantityReserved": 0}],
            "Followers": [
                {"ID": 1, "_name": "Player", "XPLevel": 2, "Adoration": 10.0, "Traits": [9, 16, 32], "_satiation": 20.0, "_illness": 5.0, "Age": 20, "LifeExpectancy": 40, "Clothing": 28},
                {"ID": 2, "_name": "Goat", "XPLevel": 1, "Adoration": 100.0, "Traits": [], "_satiation": 100.0, "_illness": 0.0, "Age": 20, "LifeExpectancy": 40, "Clothing": 0},
            ],
            "DoctrineUnlockedUpgrades": [50, 30, 32], "UnlockedUpgrades": [1, 110], "CultTraits": [9],
            "PlayerFoundTrinkets": [0, 59], "WeaponPool": [100], "UnlockedFleeces": [0, 1, 2], "PlayerFleece": 1, "PlayerVisualFleece": 2,
            "UnlockedClothing": [0, 27, 28], "FollowerSkinsUnlocked": ["Cat", "Boss Spiker"], "MAJOR_DLC": false, "DeathCatBeaten": false,
        })
    }

    fn doc(v: &Value) -> TreeDoc {
        cotl::parse(&cotl::tests::slot(v)).unwrap()
    }

    fn cx(t: &TreeDoc) -> GameCtx<'_> {
        GameCtx { root: &t.view, baseline: &t.view, tree: Some(t), edits: vec![], archive: None, open_entry: None }
    }

    /// Runs `f` on the packed save, writes what it asked for and reads the file back.
    fn after(f: impl FnOnce(&mut GameCtx)) -> Value {
        let mut t = doc(&save());
        let mut c = cx(&t);
        f(&mut c);
        let edits = c.edits;
        assert!(!edits.is_empty());
        for (p, v) in edits {
            t.set(&p, v).unwrap();
        }
        let back = cotl::parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view, t.view);
        (*back.view).clone()
    }

    #[test]
    fn every_row_of_the_table_is_sound() {
        for kind in ["item", "trait", "tarot", "relic", "weapon", "curse", "fleece", "outfit", "form", "doctrine"] {
            let mut seen = HashSet::new();
            assert!(things(kind).count() > 20, "{kind}");
            for t in things(kind) {
                assert!(seen.insert(t.id), "{kind} {} twice", t.id);
                assert!(!t.name.is_empty() && ["", "-", "d", "s", "h", "p", "c"].contains(&t.rule), "{kind} {}", t.id);
                assert!(kind == "form" || t.id.parse::<i32>().is_ok(), "{kind} {}", t.id);
            }
        }
        for t in things("trait") {
            assert!(t.more.first().is_none_or(|o| *o != t.id && thing("trait", o).is_some()), "{}", t.id);
        }
        assert_eq!(things("doctrine").count(), 48);
        for t in things("doctrine") {
            assert_eq!(things("doctrine").filter(|o| o.more[..2] == t.more[..2]).count(), 2, "{} has one other to swap with", t.id);
            let brings = t.more[2];
            assert!(brings == "none" || brings[1..].parse::<i32>().is_ok() && matches!(brings.as_bytes()[0], b'u' | b't'));
        }
    }

    #[test]
    fn items_are_added_and_counted() {
        let v = after(|cx| {
            let items = cx.get(ITEMS).and_then(Value::as_array).cloned().unwrap();
            cx.set(ITEMS, Value::Array(with_amount(&with_item(&items, 20, false), 0, 700)));
        });
        assert_eq!(v["items"], json!([{"type": 9, "quantity": 700, "QuantityReserved": 2}, {"type": 203, "quantity": 1, "QuantityReserved": 0}, {"type": 20, "quantity": 1, "QuantityReserved": 0}]));
        // A JSON save's copy of the amount follows.
        let old = json!([{"type": 9, "quantity": 5, "QuantityReserved": 2, "UnreservedQuantity": 3}]);
        let new = with_amount(&with_item(old.as_array().unwrap(), 20, true), 0, 12);
        assert_eq!(new, [json!({"type": 9, "quantity": 12, "QuantityReserved": 2, "UnreservedQuantity": 10}), json!({"type": 20, "quantity": 1, "QuantityReserved": 0, "UnreservedQuantity": 1})]);
    }

    #[test]
    fn everyone_is_fed_and_loyal() {
        let v = after(|cx| {
            assert!(set_all(cx, &CARED_FOR, true) && set_all(cx, &LOYAL, true));
        });
        assert_eq!((v["Followers"][0]["_satiation"].as_f64(), v["Followers"][0]["_illness"].as_f64(), v["Followers"][0]["Adoration"].as_f64()), (Some(100.0), Some(0.0), Some(100.0)));
        assert_eq!(v["Followers"][1], after(|cx| cx.set("/CultName", "x".into())).pointer("/Followers/1").cloned().unwrap());
    }

    #[test]
    fn doctrines_swap_with_what_they_bring() {
        let get = |id| thing("doctrine", id).unwrap();
        let v = after(|cx| declare(cx, &[get("31")], &[get("30")]));
        assert_eq!((&v["DoctrineUnlockedUpgrades"], &v["CultTraits"], &v["UnlockedUpgrades"]), (&json!([50, 32, 31]), &json!([3]), &json!([1, 110])));
        let v = after(|cx| declare(cx, &[get("33")], &[get("32")]));
        assert_eq!((&v["DoctrineUnlockedUpgrades"], &v["CultTraits"], &v["UnlockedUpgrades"]), (&json!([50, 30, 33]), &json!([9]), &json!([1, 111])));
    }

    #[test]
    fn traits_that_clash_and_story_things_are_not_offered() {
        let t = doc(&save());
        let c = cx(&t);
        let get = |k, id| thing(k, id).unwrap();
        assert!(clash(get("trait", "10"), "9") && clash(get("trait", "15"), "16") && !clash(get("trait", "17"), "9"));
        // One-sided entries of the table clash both ways.
        assert!(clash(get("trait", "25"), "24") && clash(get("trait", "68"), "24") && clash(get("trait", "24"), "68"));
        for (k, id) in [("trait", "32"), ("item", "203"), ("tarot", "59"), ("weapon", "7"), ("form", "Boss Spiker"), ("trait", "82"), ("fleece", "999")] {
            assert!(!free(&c, get(k, id)), "{k} {id}");
        }
        assert!(free(&c, get("item", "20")) && free(&c, get("fleece", "5")));
        let mut owned = save();
        owned["MAJOR_DLC"] = true.into();
        assert!(free(&cx(&doc(&owned)), get("trait", "82")));
        assert_eq!(in_use(&c, "fleece"), ["1", "2"]);
        assert!(in_use(&c, "outfit").contains(&"28".to_string()));
    }

    #[test]
    fn ticking_back_leaves_the_save_as_it_was() {
        let t = doc(&save());
        let mut c = cx(&t);
        let list = changed(&c, "/UnlockedClothing", &["27"], &["27"]);
        assert_eq!(list, [json!(0), json!(28), json!(27)]);
        set_ids(&mut c, "/UnlockedClothing", list);
        assert!(c.edits.is_empty(), "the same outfits in the save's own order: nothing to change");
    }

    #[test]
    fn draws_both_kinds_of_save() {
        let t = doc(&save());
        let mut old = save();
        for i in 0..2 {
            let f = old["Followers"][i].as_object_mut().unwrap();
            let name = f.remove("_name").unwrap();
            f.insert("Name".into(), name);
        }
        for (root, tree) in [(&*t.view, Some(&t)), (&old, None)] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            for w in [360.0, 1200.0] {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 1400.0))), ..Default::default() };
                let mut edits = vec![];
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let mut c = GameCtx { root, baseline: root, tree, edits: vec![], archive: None, open_entry: None };
                        show(ui, &mut c);
                        edits = c.edits;
                    });
                });
                assert!(edits.is_empty());
            }
        }
    }
}
