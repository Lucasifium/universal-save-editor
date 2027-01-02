//! Darkest Dungeon (the estate and the roster of a profile, binary DSON read by
//! `fmt::darkest`) and Darkest Dungeon II (plain JSON: the profile, a run and its heroes).
//! One file at a time, as the games keep them: the screen shows what the open file holds.

use super::{columns, fact, fmt_num, hero, join, note_edited, panel, quick_button, words, GameCtx};
use crate::fmt::darkest_names::{Kind, QUIRKS, TRINKETS};
use crate::i18n::{tr, trf};
use crate::widgets::{self, choice_editor_named, ListBox};
use crate::theme;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Map, Value};

/// Old blood and candle light.
const BLOOD: Color32 = Color32::from_rgb(140, 28, 24);
const TORCH: Color32 = Color32::from_rgb(196, 120, 40);

/// A thin rule with a diamond in the middle, between sections.
fn rule(ui: &mut Ui, accent: Color32) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 14.0), egui::Sense::hover());
    let p = ui.painter();
    let y = r.center().y;
    let stroke = egui::Stroke::new(1.0_f32, accent.gamma_multiply(0.7));
    p.line_segment([egui::pos2(r.left() + 8.0, y), egui::pos2(r.center().x - 9.0, y)], stroke);
    p.line_segment([egui::pos2(r.center().x + 9.0, y), egui::pos2(r.right() - 8.0, y)], stroke);
    let c = r.center();
    let d = 5.0;
    p.add(egui::Shape::convex_polygon(vec![egui::pos2(c.x, c.y - d), egui::pos2(c.x + d, c.y), egui::pos2(c.x, c.y + d), egui::pos2(c.x - d, c.y)], accent, egui::Stroke::NONE));
}


fn object_keys(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

// ------------------------------------------------------------------ Darkest Dungeon

pub fn is_dd1(kind: &str) -> bool {
    kind == "Darkest Dungeon estate" || kind == "Darkest Dungeon roster"
}

pub fn show_dd1(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get("/base_root/wallet").is_some() {
        estate(ui, cx);
    } else {
        roster(ui, cx);
    }
}

/// What the wallet's `type` names are called in the game.
fn currency(t: &str) -> String {
    match t {
        "gold" => "Gold".into(),
        "bust" => "Busts".into(),
        "portrait" => "Portraits".into(),
        "deed" => "Deeds".into(),
        "crest" => "Crests".into(),
        "blueprint" => "Blueprints".into(),
        "shard" => "Shards".into(),
        "memory" => "Memories".into(),
        t => words(t),
    }
}

fn estate(ui: &mut Ui, cx: &mut GameCtx) {
    let wallet: Vec<(String, String)> = object_keys(cx.get("/base_root/wallet"))
        .into_iter()
        .filter_map(|k| {
            let base = join("/base_root/wallet", &k);
            let t = cx.text(&join(&base, "type"))?;
            Some((currency(&t), join(&base, "amount")))
        })
        .collect();
    hero(ui, BLOOD, "Darkest Dungeon", "The Estate: its coffers and heirlooms", |ui| {
        for (label, p) in &wallet {
            if label == "Gold" {
                cx.tile(ui, label, p, BLOOD);
            }
        }
    });
    if wallet.iter().any(|w| w.0 != "Gold") {
        panel(ui, "Heirlooms", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, p) in wallet.iter().filter(|w| w.0 != "Gold") {
                    cx.tile(ui, label, p, BLOOD);
                }
            });
            ui.weak(tr("Busts, portraits, deeds and crests pay for the Hamlet's buildings; spend them in the game."));
        });
    }
    trinket_store(ui, cx);
    let base = "/base_root/estate_items/items";
    let items = object_keys(cx.get(base));
    if !items.is_empty() {
        panel(ui, "Estate items", |ui| {
            columns(ui, 300.0, items.len(), |ui, i| {
                let at = join(base, &items[i]);
                let id = cx.text(&join(&at, "id")).unwrap_or_default();
                cx.row_fixed(ui, &words(&id), &join(&at, "amount"), 180.0, 70.0);
            });
        });
    }
    if cx.flag("/base_root/tampering/tampering_manager/foundLocalTamperedFile") || cx.flag("/base_root/tampering/tampering_manager/foundGlobalTamperedFile") {
        ui.colored_label(theme::fg(ui, theme::ERR), crate::i18n::tr("The game has marked this profile as tampered with."));
    }
}

/// Resolve XP at which each resolve level starts, 0 to 6.
const LEVELS: [i64; 7] = [0, 2, 8, 14, 24, 36, 48];

fn level(xp: i64) -> usize {
    LEVELS.iter().rposition(|&l| xp >= l).unwrap_or(0)
}

fn trinket_name(id: &str) -> String {
    TRINKETS.iter().find(|t| t.0 == id).map_or_else(|| words(id), |t| t.1.to_string())
}

/// The trinkets on offer: those of an expansion only where the save already has one of its own.
fn trinkets_for(held: &[String]) -> Vec<&'static (&'static str, &'static str)> {
    let set = |id: &str| ["cc_", "flag_", "sb_", "com_"].into_iter().find(|s| id.starts_with(s));
    TRINKETS.iter().filter(|t| set(t.0).is_none_or(|s| held.iter().any(|h| h.starts_with(s)))).collect()
}

/// The ids in a trinket list.
fn ids_in(list: Option<&Value>) -> Vec<String> {
    let entries = list.and_then(Value::as_object);
    entries.into_iter().flat_map(Map::values).filter_map(|t| t.get("id")?.as_str().map(str::to_string)).collect()
}

/// `list` without the entry `key`; the ones after it move up, as the game keeps them.
fn without(list: &Map<String, Value>, key: &str) -> Value {
    Value::Object(list.iter().filter(|(k, _)| *k != key).enumerate().map(|(i, (_, v))| (i.to_string(), v.clone())).collect())
}

/// `list` with one more trinket at its end.
fn with_trinket(list: &Map<String, Value>, id: &str) -> Value {
    let mut out = list.clone();
    let next = (list.len()..).find(|n| !list.contains_key(&n.to_string())).unwrap_or_default();
    out.insert(next.to_string(), json!({"id": id, "type": "trinket", "amount": 1}));
    Value::Object(out)
}

/// A drop-down that adds one of `list` (id and name).
fn adder(ui: &mut Ui, id: &str, label: &str, list: &[(&'static str, &'static str)]) -> Option<&'static str> {
    let names: Vec<String> = list.iter().map(|t| t.1.to_string()).collect();
    let picked = choice_editor_named(ui, id, label, &names, 220.0, label)?;
    list.iter().find(|t| Some(t.1) == picked.as_str()).map(|t| t.0)
}

/// The trinkets in the estate's keeping.
fn trinket_store(ui: &mut Ui, cx: &mut GameCtx) {
    let base = "/base_root/trinkets/items";
    let Some(list) = cx.get(base).and_then(Value::as_object).cloned() else { return };
    let change = cx.can_edit(base);
    let mut next = None;
    panel(ui, "Trinkets", |ui| {
        ui.horizontal_wrapped(|ui| {
            if cx.modified(base) {
                note_edited(ui);
            }
            ui.label(trf("{0} in the estate's keeping", &[&list.len()]));
        });
        if change {
            let held = ids_in(cx.get(base));
            let offer: Vec<_> = trinkets_for(&held).into_iter().copied().collect();
            if let Some(id) = adder(ui, "dd_add_trinket", tr("Add a trinket"), &offer) {
                next = Some(with_trinket(&list, id));
            }
        }
        let mut rows: Vec<(String, &String)> = list.iter().map(|(k, v)| (trinket_name(v["id"].as_str().unwrap_or_default()), k)).collect();
        rows.sort();
        egui::ScrollArea::vertical().show_list(ui, base, 420.0, |ui| {
            columns(ui, 260.0, rows.len(), |ui, i| {
                let (name, k) = &rows[i];
                ui.horizontal(|ui| {
                    if change && widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[name]), &trf("Remove {0}", &[name])).clicked() {
                        next = Some(without(&list, k));
                    }
                    ui.label(name); // i18n-ok: the game's own name
                });
            });
        });
        ui.weak(tr("Trinkets worn by heroes are kept with the heroes, in the roster file. Some can only be worn by one class."));
    });
    if let Some(v) = next {
        cx.set(base, v);
    }
}

struct Hero {
    /// Where the hero's own data is.
    at: String,
    name: String,
    class: String,
}

fn heroes(cx: &GameCtx) -> Vec<Hero> {
    let one = |id: String| {
        let at = format!("{}/hero_file_data/raw_data/base_root", join("/base_root/heroes", &id));
        cx.get(&at)?;
        let name = cx.text(&format!("{at}/actor/name")).unwrap_or_else(|| trf("Hero {0}", &[&id]));
        let class = cx.text(&format!("{at}/heroClass")).map(|c| words(&c)).unwrap_or_default();
        Some(Hero { at, name, class })
    };
    object_keys(cx.get("/base_root/heroes")).into_iter().filter_map(one).collect()
}

fn quirk(id: &str) -> Option<&'static (&'static str, &'static str, Kind, bool)> {
    QUIRKS.iter().find(|q| q.0 == id)
}

/// How many quirks of a kind a hero can have.
/// cap: the game replaces an old quirk with the new one from here on.
fn most(kind: Kind) -> usize {
    match kind {
        Kind::Positive | Kind::Negative => 5,
        Kind::Disease => 3,
    }
}

fn new_quirk() -> Value {
    json!({"is_new": false, "is_locked": false, "mission_count": 0, "replaces_quirk": 0, "replaces_quirk_viewed": false, "evolution_duration_remaining": 0})
}

/// Quick actions over the whole roster.
fn roster_actions(ui: &mut Ui, cx: &mut GameCtx, heroes: &[Hero]) {
    let stressed: Vec<String> = heroes.iter().map(|h| format!("{}/m_Stress", h.at)).filter(|p| cx.num(p).is_some_and(|n| n > 0.0) && cx.can_edit(p)).collect();
    if !stressed.is_empty() && quick_button(ui, tr("Clear all stress"), tr("Sets the stress of every hero in the roster to 0.")) {
        for p in &stressed {
            cx.set(p, json!(0.0));
        }
    }
    let kinds = [
        (Kind::Disease, tr("Cure all diseases"), tr("Removes every disease from every hero, bar the Crimson Curse.")),
        (Kind::Negative, tr("Remove all negative quirks"), tr("Removes every negative quirk from every hero, locked in or not.")),
    ];
    for (kind, label, tip) in kinds {
        // The Crimson Curse is followed by its own story, so it stays.
        let goes = |id: &String| quirk(id).is_some_and(|q| q.2 == kind && !q.0.starts_with("disease_vampire"));
        let mut changes = vec![];
        for p in heroes.iter().map(|h| format!("{}/quirks", h.at)).filter(|p| cx.can_edit(p)) {
            let Some(all) = cx.get(&p).and_then(Value::as_object) else { continue };
            if all.keys().any(goes) {
                let left: Map<String, Value> = all.iter().filter(|(k, _)| !goes(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
                changes.push((p, Value::Object(left)));
            }
        }
        if !changes.is_empty() && quick_button(ui, label, tip) {
            for (p, v) in changes {
                cx.set(&p, v);
            }
        }
    }
}

fn roster(ui: &mut Ui, cx: &mut GameCtx) {
    let heroes = heroes(cx);
    hero(ui, BLOOD, "Darkest Dungeon", "The Roster: heroes of the Hamlet", |ui| {
        fact(ui, "Heroes", &heroes.len().to_string(), BLOOD);
        if let Some(x) = cx.int("/base_root/highest_resolve_xp") {
            fact(ui, "Highest resolve XP", &fmt_num(x as f64), BLOOD);
        }
    });
    if heroes.is_empty() {
        ui.weak(tr("No heroes in this roster."));
        return;
    }
    roster_actions(ui, cx, &heroes);
    panel(ui, "Heroes", |ui| {
        let out = egui::ScrollArea::both().show_list(ui, "dd_roster", 420.0, |ui| {
            egui::Grid::new("dd_roster_grid").num_columns(8).spacing([12.0, 5.0]).striped(true).show(ui, |ui| {
                widgets::header_row(ui, "dd_roster", [tr("Name"), tr("Class"), tr("Level"), tr("Resolve XP"), tr("Stress"), tr("HP"), tr("Weapon"), tr("Armour")]);
                for h in &heroes {
                    cx.compact(ui, &format!("{}/actor/name", h.at), 120.0);
                    ui.label(&h.class); // i18n-ok: a name from the save
                    level_pick(ui, cx, h);
                    for (k, w) in [("resolveXp", 56.0), ("m_Stress", 64.0), ("actor/current_hp", 64.0), ("weapon_rank", 40.0), ("armour_rank", 40.0)] {
                        cx.compact(ui, &format!("{}/{k}", h.at), w);
                    }
                    ui.end_row();
                }
            });
        });
        widgets::sticky_headers(ui, "dd_roster", out.inner_rect);
        ui.weak(tr("Stress 0\u{2013}200 (100 brings an affliction or virtue). Weapon and armour ranks count from 0 (a recruit's gear) to 4 (fully upgraded). The game also keeps each rank as purchases in persist.upgrades.json, which are not changed here, so it can set a rank back from them. HP counts for a hero on an expedition; for one in town it is a leftover, often 1. The level follows resolve XP."));
    });
    panel(ui, "Hero details", |ui| {
        let id = egui::Id::new("dd_hero_pick");
        let mut sel = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(heroes.len() - 1);
        let titles: Vec<String> = heroes.iter().map(|h| format!("{} ({})", h.name, h.class)).collect();
        ui.horizontal(|ui| {
            ui.label(tr("Hero"));
            let r = egui::ComboBox::from_id_salt("dd_hero_combo").width(240.0).selected_text(&titles[sel]).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
                for (i, t) in titles.iter().enumerate() {
                    ui.selectable_value(&mut sel, i, t);
                }
            });
            widgets::named(r.response, egui::WidgetType::ComboBox, &format!("{}: {}", tr("Hero"), titles[sel]));
        });
        ui.data_mut(|d| d.insert_temp(id, sel));
        let b = &heroes[sel].at;
        let held: Vec<String> = heroes.iter().flat_map(|h| ids_in(cx.get(&format!("{}/trinkets/items", h.at)))).collect();
        columns(ui, 340.0, 2, |ui, col| {
            if col == 0 {
                quirks(ui, cx, b);
            } else {
                worn(ui, cx, b, &held);
                skills(ui, cx, b);
            }
        });
    });
}

/// A hero's level, which is resolve XP under another name.
fn level_pick(ui: &mut Ui, cx: &mut GameCtx, h: &Hero) {
    let p = format!("{}/resolveXp", h.at);
    let now = level(cx.int(&p).unwrap_or(0));
    let mut pick = now;
    ui.add_enabled_ui(cx.can_edit(&p), |ui| {
        let r = egui::ComboBox::from_id_salt(&p).width(50.0).selected_text(now.to_string()).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
            for i in 0..LEVELS.len() {
                ui.selectable_value(&mut pick, i, i.to_string());
            }
        });
        widgets::named(r.response, egui::WidgetType::ComboBox, &format!("{}, {}: {now}", h.name, tr("Level")));
    });
    if pick != now {
        cx.set(&p, Value::from(LEVELS[pick]));
    }
}

fn quirks(ui: &mut Ui, cx: &mut GameCtx, b: &str) {
    let base = format!("{b}/quirks");
    let Some(all) = cx.get(&base).and_then(Value::as_object).cloned() else { return };
    let change = cx.can_edit(&base);
    let mut next = None;
    panel(ui, "Quirks", |ui| {
        if cx.modified(&base) {
            note_edited(ui);
        }
        let groups = [(Some(Kind::Positive), tr("Positive"), tr("Add a positive quirk")), (Some(Kind::Negative), tr("Negative"), tr("Add a negative quirk")), (Some(Kind::Disease), tr("Diseases"), tr("Add a disease")), (None, tr("Others"), "")];
        for (kind, name, add) in groups {
            let of: Vec<&String> = all.keys().filter(|k| quirk(k).map(|q| q.2) == kind).collect();
            let Some(kind) = kind else {
                if !of.is_empty() {
                    ui.strong(name); // i18n-ok: translated above
                    for k in of {
                        quirk_row(ui, k, &all, change, &mut next);
                    }
                }
                continue;
            };
            ui.horizontal(|ui| {
                ui.strong(trf("{0} ({1}/{2})", &[&name, &of.len(), &most(kind)]));
                if change && of.len() < most(kind) {
                    let offer: Vec<_> = QUIRKS.iter().filter(|q| q.2 == kind && !q.3 && !all.contains_key(q.0)).map(|q| (q.0, q.1)).collect();
                    if let Some(id) = adder(ui, add, add, &offer) {
                        let mut v = all.clone();
                        v.insert(id.to_string(), new_quirk());
                        next = Some(Value::Object(v));
                    }
                }
            });
            for k in of {
                quirk_row(ui, k, &all, change, &mut next);
            }
            ui.add_space(6.0);
        }
    });
    if let Some(v) = next {
        cx.set(&base, v);
    }
}

fn quirk_row(ui: &mut Ui, id: &str, all: &Map<String, Value>, change: bool, next: &mut Option<Value>) {
    let name = quirk(id).map_or_else(|| words(id), |q| q.1.to_string());
    ui.horizontal(|ui| {
        if change && widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[&name]), &trf("Remove {0}", &[&name])).clicked() {
            let mut v = all.clone();
            v.remove(id);
            *next = Some(Value::Object(v));
        }
        ui.label(&name); // i18n-ok: the game's own name
        // Set through the whole group: an entry that was just added has no place of its own yet.
        if let Some(was) = all[id].get("is_locked").and_then(Value::as_bool) {
            let mut on = was;
            if ui.add_enabled_ui(change, |ui| widgets::checkbox(ui, &mut on, tr("Locked in"))).inner.changed() {
                let mut v = all.clone();
                v[id]["is_locked"] = Value::from(on);
                *next = Some(Value::Object(v));
            }
        }
    });
}

/// The two trinkets a hero wears. `held` is every trinket worn in this roster.
fn worn(ui: &mut Ui, cx: &mut GameCtx, b: &str, held: &[String]) {
    let base = format!("{b}/trinkets/items");
    let Some(list) = cx.get(&base).and_then(Value::as_object).cloned() else { return };
    let change = cx.can_edit(&base);
    let mut next = None;
    panel(ui, "Trinkets", |ui| {
        if cx.modified(&base) {
            note_edited(ui);
        }
        let offer: Vec<_> = trinkets_for(held).into_iter().copied().collect();
        let names: Vec<String> = offer.iter().map(|t| t.1.to_string()).collect();
        for (k, v) in &list {
            let name = trinket_name(v["id"].as_str().unwrap_or_default());
            ui.horizontal(|ui| {
                if !change {
                    ui.label(&name); // i18n-ok: the game's own name
                    return;
                }
                if widgets::symbol_button(ui, "\u{00D7}", &trf("Remove {0}", &[&name]), &trf("Remove {0}", &[&name])).clicked() {
                    next = Some(without(&list, k));
                }
                let picked = choice_editor_named(ui, &join(&base, k), &name, &names, 220.0, tr("Trinket"));
                if let Some(t) = picked.and_then(|n| offer.iter().find(|t| Some(t.1) == n.as_str())) {
                    let mut to = list.clone();
                    if let Some(entry) = to.get_mut(k).and_then(Value::as_object_mut) {
                        entry.insert("id".into(), Value::from(t.0));
                        next = Some(Value::Object(to));
                    }
                }
            });
        }
        // cap: a hero has two trinket slots.
        if change && list.len() < 2 {
            if let Some(id) = adder(ui, &base, tr("Add a trinket"), &offer) {
                next = Some(with_trinket(&list, id));
            }
        }
        ui.weak(tr("A trinket added here is a new one; the estate keeps its own. Some can only be worn by one class."));
    });
    if let Some(v) = next {
        cx.set(&base, v);
    }
}

/// The skills chosen for the next expedition. How far each is upgraded is in another file.
fn skills(ui: &mut Ui, cx: &GameCtx, b: &str) {
    panel(ui, "Skills", |ui| {
        for (label, k) in [(tr("Combat"), "selected_combat_skills"), (tr("Camping"), "selected_camping_skills")] {
            let names: Vec<String> = object_keys(cx.get(&format!("{b}/skills/{k}"))).iter().map(|s| words(s)).collect();
            if !names.is_empty() {
                ui.strong(label); // i18n-ok: translated above
                ui.label(names.join(", "));
                ui.add_space(4.0);
            }
        }
    });
}

// ------------------------------------------------------------------ Darkest Dungeon II

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dd2 {
    Profile,
    Run,
    Heroes,
}

fn actor_keys(root: &Value) -> Vec<String> {
    match root {
        Value::Object(m) => m.iter().filter(|(k, v)| k.starts_with("ActorGUID") && v.get("m_ActorDataIds").is_some()).map(|(k, _)| k.clone()).collect(),
        _ => vec![],
    }
}

/// Which Darkest Dungeon II file this is, if it is one.
pub fn dd2_file(root: &Value) -> Option<Dd2> {
    let has = |p: &str| root.pointer(p).is_some();
    if has("/m_ProfileValues/m_Values") && has("/m_UnlockContainer") {
        Some(Dd2::Profile)
    } else if has("/run_values/values") && has("/inventory/m_items") {
        Some(Dd2::Run)
    } else if !actor_keys(root).is_empty() {
        Some(Dd2::Heroes)
    } else {
        None
    }
}

pub fn show_dd2(ui: &mut Ui, cx: &mut GameCtx) {
    match dd2_file(cx.root) {
        Some(Dd2::Profile) => dd2_profile(ui, cx),
        Some(Dd2::Run) => dd2_run(ui, cx),
        Some(Dd2::Heroes) => dd2_heroes(ui, cx),
        None => {}
    }
    ui.weak(tr("Read from saves made before the Kingdoms update; Kingdoms keeps its own files, which aren't covered."));
}

/// Pointer of a `[name, value]` pair's value in a list of pairs.
fn pair(cx: &GameCtx, list: &str, name: &str) -> Option<String> {
    let a = cx.get(list)?.as_array()?;
    let i = a.iter().position(|e| e.get(0).and_then(Value::as_str) == Some(name))?;
    Some(format!("{list}/{i}/1"))
}

fn dd2_profile(ui: &mut Ui, cx: &mut GameCtx) {
    let name = cx.text("/m_Name").unwrap_or_default();
    let candles = pair(cx, "/m_ProfileValues/m_Values", "candles");
    hero(ui, TORCH, "Darkest Dungeon II", &crate::i18n::trf("Profile: {0}", &[&name]), |ui| {
        if let Some(p) = &candles {
            cx.tile(ui, "Candles of Hope", p, TORCH);
        }
        if let Some(n) = cx.int("/m_HopeCollected") {
            fact(ui, "Hope collected", &fmt_num(n as f64), TORCH);
        }
        if let Some(n) = cx.num("/m_TotalDistanceDriven") {
            fact(ui, "Distance driven", &fmt_num(n.round()), TORCH);
        }
    });
    if candles.is_none() {
        ui.weak(tr("This profile has no candles yet."));
    }
    rule(ui, super::accent_of(ui, TORCH));
    columns(ui, 340.0, 2, |ui, col| {
        if col == 0 {
            let unlocks: Vec<String> = cx.get("/m_UnlockContainer/m_Unlocks").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(words).collect()).unwrap_or_default();
            panel(ui, &crate::i18n::trf("Unlocked at the Altar of Hope ({0})", &[&unlocks.len()]), |ui| {
                egui::ScrollArea::vertical().show_list(ui, "dd2_unlocks", 300.0, |ui| {
                    for u in &unlocks {
                        ui.label(u); // i18n-ok: a name or value from the save, or already translated
                    }
                });
            });
        } else {
            panel(ui, "Confessions", |ui| {
                let won: Vec<Value> = cx.get("/m_BossVictoryCounts").and_then(Value::as_array).cloned().unwrap_or_default();
                let chosen: Vec<Value> = cx.get("/m_BossSelectCounts").and_then(Value::as_array).cloned().unwrap_or_default();
                if chosen.is_empty() {
                    ui.weak(tr("Nothing here."));
                }
                super::row_columns(ui, 260.0, chosen.len(), |ui, range, col| {
                    egui::Grid::new(("dd2_bosses", col)).num_columns(3).spacing([14.0, 4.0]).show(ui, |ui| {
                        ui.label(RichText::new(tr("Chapter")).strong());
                        ui.label(RichText::new(tr("Chosen")).strong());
                        ui.label(RichText::new(tr("Won")).strong());
                        ui.end_row();
                        for e in &chosen[range] {
                            let boss = e.get(0).and_then(Value::as_str).unwrap_or_default().to_string();
                            let n = e.get(1).map(crate::widgets::display).unwrap_or_default();
                            let w = won.iter().find(|x| x.get(0).and_then(Value::as_str) == Some(&boss)).and_then(|x| x.get(1)).map(crate::widgets::display).unwrap_or_else(|| "0".into());
                            ui.label(words(&boss));
                            ui.label(n); // i18n-ok: a name or value from the save, or already translated
                            ui.label(w); // i18n-ok: a name or value from the save, or already translated
                            ui.end_row();
                        }
                    });
                });
            });
        }
    });
}

fn dd2_run(ui: &mut Ui, cx: &mut GameCtx) {
    let items: Vec<(usize, String, String)> = cx
        .get("/inventory/m_items")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .enumerate()
                .filter_map(|(i, it)| {
                    let def = it.get("def")?.as_str()?.to_string();
                    let name = it.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| words(&def));
                    Some((i, def, name))
                })
                .collect()
        })
        .unwrap_or_default();
    let relics = items.iter().find(|i| i.1 == "gold").map(|i| format!("/inventory/m_items/{}/qty", i.0));
    hero(ui, TORCH, "Darkest Dungeon II", "The Expedition: this run", |ui| {
        if let Some(p) = &relics {
            cx.tile(ui, "Relics", p, TORCH);
        }
        cx.tile(ui, "Torch", "/run_values/values/torch", TORCH);
        for (label, k) in [("Stagecoach armour", "stage_coach_armor"), ("Stagecoach wheels", "stage_coach_wheels")] {
            if let Some(n) = cx.num(&format!("/run_values/values/{k}")) {
                fact(ui, label, &fmt_num(n), TORCH);
            }
        }
    });
    rule(ui, super::accent_of(ui, TORCH));
    panel(ui, &crate::i18n::trf("Inventory ({0}/{1})", &[&items.len(), &cx.get("/inventory/m_items").and_then(Value::as_array).map_or(0, Vec::len)]), |ui| {
        if items.is_empty() {
            ui.weak(tr("Empty."));
        }
        columns(ui, 300.0, items.len(), |ui, n| {
            let (i, _, name) = &items[n];
            cx.row_fixed(ui, name, &format!("/inventory/m_items/{i}/qty"), 150.0, 70.0);
        });
        ui.weak(tr("Relics are the run's money. Torch goes up to 100."));
    });
}

fn dd2_heroes(ui: &mut Ui, cx: &mut GameCtx) {
    let actors = actor_keys(cx.root);
    hero(ui, TORCH, "Darkest Dungeon II", "The Heroes of this run", |ui| {
        fact(ui, "Heroes", &actors.len().to_string(), TORCH);
    });
    columns(ui, 330.0, actors.len(), |ui, n| {
        let b = join("", &actors[n]);
        let name = cx.text(&format!("{b}/m_ActorName")).unwrap_or_else(|| actors[n].clone());
        let class = cx.get(&format!("{b}/m_ActorDataIds")).and_then(|v| v.get(0)).and_then(Value::as_str).map(words).unwrap_or_default();
        let mut tags = vec![class];
        if cx.flag(&format!("{b}/m_IsInParty")) {
            tags.push(crate::i18n::tr("In the party").into());
        }
        if cx.get(&format!("{b}/m_IsLiving")).is_some() && !cx.flag(&format!("{b}/m_IsLiving")) {
            tags.push(crate::i18n::tr("Dead").into());
        }
        panel(ui, &name, |ui| {
            ui.label(RichText::new(tags.join("  \u{00B7}  ")).color(theme::fg(ui, super::accent_of(ui, TORCH))));
            cx.row_fixed(ui, "HP", &format!("{b}/m_Hp"), 70.0, 80.0);
            cx.row_fixed(ui, "Stress", &format!("{b}/m_Stress"), 70.0, 80.0);
            let quirks: Vec<String> = cx.get(&format!("{b}/QuirkContainer")).and_then(Value::as_array).map(|a| a.iter().filter_map(|q| q.get("m_Definition")?.as_str()).map(|q| words(q.trim_start_matches("quirk_"))).collect()).unwrap_or_default();
            if !quirks.is_empty() {
                ui.label(RichText::new(tr("Quirks")).strong());
                ui.label(quirks.join(", "));
            }
            let skills: Vec<String> = cx
                .get(&format!("{b}/m_CombatSkills"))
                .and_then(Value::as_array)
                .map(|a| a.iter().filter(|s| s.get("m_IsEquipped").and_then(Value::as_bool) == Some(true)).filter_map(|s| s.get("m_SkillId")?.as_str()).map(words).collect())
                .unwrap_or_default();
            if !skills.is_empty() {
                ui.label(RichText::new(tr("Equipped skills")).strong());
                ui.label(skills.join(", "));
            }
        });
    });
    ui.weak(tr("HP and stress as they are now (stress goes up to 10). Max HP comes from the hero's path and level."));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn trinket_lists_stay_numbered_from_0() {
        let list = |ids: &[&str]| ids.iter().enumerate().map(|(i, id)| (i.to_string(), json!({"id": id, "type": "trinket", "amount": 1}))).collect::<Map<_, _>>();
        let l = list(&["a", "b", "c"]);
        assert_eq!(without(&l, "1"), Value::Object(list(&["a", "c"])));
        assert_eq!(with_trinket(&l, "d"), Value::Object(list(&["a", "b", "c", "d"])));
        let all = |held: &[&str]| trinkets_for(&held.iter().map(|h| h.to_string()).collect::<Vec<_>>()).iter().any(|t| t.0.starts_with("sb_"));
        assert!(!all(&["focus_ring"]) && all(&["sb_1"]), "an expansion's trinkets only where it is owned");
    }

    #[test]
    fn levels_and_names() {
        assert_eq!([0, 1, 2, 13, 14, 48, 999].map(level), [0, 0, 1, 2, 3, 6, 6]);
        let one = |ids: Vec<&str>| (1..ids.len()).all(|i| !ids[..i].contains(&ids[i]));
        assert!(one(QUIRKS.iter().map(|q| q.0).collect()) && one(QUIRKS.iter().map(|q| q.1).collect()));
        assert!(one(TRINKETS.iter().map(|t| t.0).collect()) && one(TRINKETS.iter().map(|t| t.1).collect()));
    }

    #[test]
    fn tells_darkest_dungeon_2_files_apart() {
        assert_eq!(dd2_file(&json!({"m_ProfileValues": {"m_Values": [["candles", 5.0]]}, "m_UnlockContainer": {}})), Some(Dd2::Profile));
        assert_eq!(dd2_file(&json!({"run_values": {"values": {"torch": 50.0}}, "inventory": {"m_items": [null]}})), Some(Dd2::Run));
        assert_eq!(dd2_file(&json!({"ActorGUID3": {"m_ActorDataIds": ["x"], "m_Hp": 20.0}})), Some(Dd2::Heroes));
        assert_eq!(dd2_file(&json!({"ActorGUID3": 1})), None);
        assert_eq!(currency("crest"), "Crests");
    }

    /// Research aid: every .json under SAVE_EDITOR_DD2 (a profiles folder) that is a profile,
    /// run or heroes file opens as JSON on this screen, is written back the same (bar line
    /// endings), and takes an edit with nothing else changing.
    #[test]
    #[ignore]
    fn real_dd2_files() {
        use crate::formats::{decode_with, Content, Options};
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "json") {
                    out.push(p);
                }
            }
        }
        let mut files = vec![];
        walk(std::path::Path::new(&std::env::var("SAVE_EDITOR_DD2").unwrap()), &mut files);
        let mut seen = [0; 3];
        for path in files {
            let raw = std::fs::read(&path).unwrap();
            let d = decode_with(&raw, &Options::for_path(&path));
            let Content::Json { value, layout } = &d.content else { continue };
            let Some(kind) = dd2_file(value) else { continue };
            assert_eq!(crate::game_ui::detect("JSON", value), Some(crate::game_ui::Game::DarkestDungeon2));
            let plain: Vec<u8> = raw.iter().copied().filter(|&b| b != b'\r').collect();
            assert_eq!(String::from_utf8(d.content.to_bytes().unwrap()).unwrap().trim_end(), String::from_utf8(plain).unwrap().trim_end(), "{}", path.display());
            let p = match kind {
                Dd2::Profile => {
                    seen[0] += 1;
                    let cx = GameCtx { root: value, baseline: value, tree: None, edits: vec![], archive: None, open_entry: None };
                    pair(&cx, "/m_ProfileValues/m_Values", "candles")
                }
                Dd2::Run => {
                    seen[1] += 1;
                    let items = value.pointer("/inventory/m_items").and_then(Value::as_array).unwrap();
                    items.iter().position(|i| i.get("def").and_then(Value::as_str) == Some("gold")).map(|i| format!("/inventory/m_items/{i}/qty"))
                }
                Dd2::Heroes => {
                    seen[2] += 1;
                    Some(format!("/{}/m_Stress", actor_keys(value)[0]))
                }
            };
            let Some(p) = p else { continue };
            let n = value.pointer(&p).and_then(Value::as_f64).unwrap();
            let mut edited = value.clone();
            *edited.pointer_mut(&p).unwrap() = serde_json::json!(n + 1.0);
            let bytes = Content::Json { value: edited, layout: layout.clone() }.to_bytes().unwrap();
            let mut again: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(again.pointer(&p).and_then(Value::as_f64), Some(n + 1.0));
            *again.pointer_mut(&p).unwrap() = value.pointer(&p).unwrap().clone();
            assert_eq!(*value, again);
            println!("{}: {kind:?}, {p} {n} -> {}", path.display(), n + 1.0);
        }
        println!("profiles {}, runs {}, heroes {}", seen[0], seen[1], seen[2]);
        assert!(seen.iter().all(|&n| n > 0));
    }
}
