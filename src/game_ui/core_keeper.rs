//! Core Keeper characters (`saves/<slot>.json`): skills, talents, the items carried and worn.
//!
//! The inventory is one list of slots: ten on the hotbar, the bag's, three sets of worn gear, and
//! the pouches. An item is a number, an amount (a tool's or armor's durability) and a variation
//! (its upgrade level, or what a dish was cooked from). The world a character was last in keeps
//! its own copy of the inventory for as long as `lastActiveSession` matches, so an edit clears it.
//! Item list and layout from core-keeper-save-editor (GPL-3.0), level curve from
//! Core-Keeper-Save-Editor (MIT).

use super::{cell_grid, fact, fmt_num, hero, panel, select, selection, Cell, GameCtx};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::widgets::{choice_editor_named, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

const ACCENT: Color32 = Color32::from_rgb(200, 140, 70);
/// The most of one item in a slot, for everything that stacks.
const STACK: i64 = 9_999;
const TALENT_MAX: i64 = 5;
/// Slots with no bag on; hotbar included.
const BASE_SLOTS: usize = 30;
/// Every slot the largest bag opens.
const MOST_SLOTS: usize = 50;
const BAG: usize = 58;

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises every stack of ore, bars, wood, gemstones and other plain materials you carry to 9,999, the most one slot holds. Boss drops and key items are left alone.");

/// Name and the experience of level 100, by skill number.
const SKILLS: &[(&str, i64)] = &[
    ("Mining", 59_978),
    ("Running", 498_768),
    ("Melee", 18_007),
    ("Vitality", 4_999_038),
    ("Crafting", 29_995),
    ("Range", 18_007),
    ("Gardening", 5_990),
    ("Fishing", 1_494),
    ("Cooking", 5_000),
    ("Magic", 18_007),
    ("Summoning", 59_662),
    ("Explosives", 2_006),
];

/// The eight talents of each skill, one skill to a line.
const TALENTS: &str = include_str!("core_keeper_talents.tsv");

/// How each skill's levels grow: the first level's experience and the factor to the next.
const CURVE: [(f64, f64); 12] = [
    (50.0, 1.039572), (200.0, 1.0494), (30.0, 1.02983), (2000.0, 1.04943), (30.0, 1.03706), (30.0, 1.02983), (8.0, 1.033), (5.0, 1.0193), (5.0, 1.03706), (30.0, 1.02983),
    (30.0, 1.0464), (10.0, 1.0128),
];

fn level(skill: usize, xp: i64) -> i64 {
    let (Some((first, by)), Some(s)) = (CURVE.get(skill), SKILLS.get(skill)) else { return 0 };
    if xp >= s.1 {
        return 100;
    }
    // The game works this out in single precision, which matters right at a level's first point.
    let by = *by as f32;
    let inner = 1.0 - xp.max(0) as f32 * (1.0 - by) / *first as f32;
    (f64::from(inner).ln() as f32 / f64::from(by).ln() as f32).min(100.0) as i64
}

/// Talent points a skill has given by a level.
fn talent_points(level: i64) -> i64 {
    level / 5 + if level >= 100 { 5 } else { 0 }
}

struct Item {
    id: i64,
    /// `m` a material, `a` anything else that can be added, `x` only named.
    sort: u8,
    kind: u16,
    /// A new one's durability; 1 for what has none.
    fresh: i64,
    stacks: bool,
    name: &'static str,
}

impl Item {
    fn durable(&self) -> bool {
        !self.stacks && self.fresh > 1 && self.kind != 802
    }

    /// The most the game puts in a slot: a full stack, or durability reinforced to twice its own.
    fn most(&self) -> i64 {
        match () {
            _ if self.stacks => STACK,
            _ if self.durable() => self.fresh * 2,
            _ => 1,
        }
    }
}

fn items() -> &'static HashMap<i64, Item> {
    static ALL: OnceLock<HashMap<i64, Item>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |l: &'static str| {
            let mut c = l.split('\t');
            let id = c.next()?.parse().ok()?;
            let sort = *c.next()?.as_bytes().first()?;
            Some((id, Item { id, sort, kind: c.next()?.parse().ok()?, fresh: c.next()?.parse().ok()?, stacks: c.next()? == "1", name: c.next()? }))
        };
        crate::packed_text!("game_ui/core_keeper_items.tsv").lines().filter_map(row).collect()
    })
}

pub fn is_character(root: &Value) -> bool {
    root.get("characterGuid").is_some() && root.get("skills").is_some_and(Value::is_array) && root.pointer("/inventory/0/objectID").is_some()
}

fn slot_count(cx: &GameCtx) -> usize {
    cx.get("/inventory").and_then(Value::as_array).map_or(0, |a| a.len())
}

fn held(cx: &GameCtx, slot: usize) -> Option<(i64, i64)> {
    let i = cx.get("/inventory")?.get(slot)?;
    let id = i.get("objectID")?.as_i64()?;
    (id != 0).then(|| (id, i.get("amount").and_then(Value::as_i64).unwrap_or(0)))
}

/// How many slots the bag worn opens on top of the first 30.
fn open_slots(cx: &GameCtx) -> usize {
    let bag = match held(cx, BAG).map(|b| b.0) {
        Some(8400 | 8403 | 8406) => 10,
        Some(8401) => 12,
        Some(8402) => 15,
        Some(8404 | 8405 | 8407) => 20,
        _ => 0,
    };
    (BASE_SLOTS + bag).min(slot_count(cx))
}

fn name_of(id: i64) -> String {
    items().get(&id).map_or_else(|| trf("Item {0}", &[&id]), |i| tr_any(i.name).to_string())
}

/// Puts an item in a slot (`None` empties it).
fn put(cx: &mut GameCtx, slot: usize, item: Option<&Item>) {
    let p = format!("/inventory/{slot}");
    let amount = item.map_or(0, |i| match () {
        _ if i.sort == b'm' => STACK,
        _ => i.fresh,
    });
    // The game counts how often a slot's variation changed.
    let count = format!("{p}/variationUpdateCount");
    if cx.int(&format!("{p}/variation")).is_some_and(|v| v != 0) {
        if let Some(n) = cx.int(&count).filter(|n| *n < i64::from(i32::MAX)) {
            cx.set(&count, (n + 1).into());
        }
        cx.set(&format!("{p}/variation"), 0.into());
    }
    cx.set(&format!("{p}/objectID"), item.map_or(0, |i| i.id).into());
    cx.set(&format!("{p}/amount"), amount.into());
    // The item's own name and what is kept with it (a pet's talents, a given name) go with it.
    for side in [format!("/inventoryObjectNames/{slot}"), format!("/inventoryAuxData/{slot}/data")] {
        if cx.get(&side).is_some_and(|v| v.as_str().is_some_and(|s| !s.is_empty())) {
            cx.set(&side, "".into());
        }
    }
}

/// Every material stack carried, in the pouches too.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let one = |n: usize| {
        let (id, have) = held(cx, n)?;
        let i = items().get(&id).filter(|i| i.sort == b'm')?;
        Some(super::crafting::Stack { name: i.name.to_string(), have, cap: STACK, paths: vec![format!("/inventory/{n}/amount")], create: vec![] })
    };
    (0..slot_count(cx)).filter_map(one).collect()
}

/// Keeps typed numbers inside what the game allows, and has the world take the new inventory.
fn settle(cx: &mut GameCtx) {
    let mut carried = false;
    for n in 0..cx.edits.len() {
        let path = cx.edits[n].0.clone();
        let mut parts = path.split('/').skip(1);
        let (Some(list), Some(at), what) = (parts.next(), parts.next(), parts.next().unwrap_or_default()) else { continue };
        carried |= list.starts_with("inventory");
        let Some(now) = cx.edits[n].1.as_i64() else { continue };
        let top = match (list, what) {
            ("skills", "value") => cx.int(&format!("/skills/{at}/skillID")).and_then(|s| SKILLS.get(usize::try_from(s).ok()?)).map(|s| (0, s.1)),
            ("inventory", "amount") if !cx.edits.iter().any(|e| e.0 == format!("/inventory/{at}/objectID")) => {
                at.parse().ok().and_then(|s| held(cx, s)).and_then(|(id, _)| items().get(&id)).map(|i| (1, i.most()))
            }
            _ => None,
        };
        // What the save already had there may stay, as long as it is the same item.
        let id = format!("/inventory/{at}/objectID");
        let same = list != "inventory" || cx.baseline.pointer(&id) == cx.get(&id);
        let before = cx.baseline.pointer(&path).and_then(Value::as_i64).filter(|_| same);
        if let Some((low, most)) = top {
            cx.edits[n].1 = now.clamp(low.min(before.unwrap_or(low)), most.max(before.unwrap_or(most))).into();
        }
    }
    if carried {
        for k in ["x", "y", "z", "w"] {
            let p = format!("/lastActiveSession/Value/{k}");
            if cx.num(&p).is_some_and(|n| n != 0.0) {
                cx.set(&p, 0.into());
            }
        }
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let name = ["/characterCustomizationNew", "/characterCustomization"].iter().find_map(|p| character_name(cx.get(p)?));
    let title = name.unwrap_or_else(|| "Core Keeper".into());
    hero(ui, ACCENT, &title, "Core Keeper", |ui| {
        cx.tile(ui, "Ancient coins", "/coinAmount", ACCENT);
        if let Some(n) = cx.num("/maxHealth") {
            fact(ui, "Max health", &fmt_num(n), ACCENT);
        }
        if let Some(Value::Array(a)) = cx.get("/collectedSouls") {
            fact(ui, "Souls collected", &a.len().to_string(), ACCENT);
        }
    });
    super::crafting::button(super::Game::CoreKeeper, ui, cx);
    let worn = |cx: &GameCtx, n: usize| {
        let (id, have) = held(cx, n)?;
        let i = items().get(&id).filter(|i| i.durable() && have < i.fresh)?;
        Some((n, i.fresh))
    };
    let worn: Vec<(usize, i64)> = (0..slot_count(cx)).filter_map(|n| worn(cx, n)).collect();
    if super::quick_action(ui, tr("Repair everything"), tr("Sets the durability of everything you carry or wear back to full."), !worn.is_empty(), tr("Nothing is damaged.")) {
        worn.iter().for_each(|(n, full)| cx.set(&format!("/inventory/{n}/amount"), (*full).into()));
    }
    let low = (0..SKILLS.len()).any(|s| skill_at(cx, s).is_none_or(|(_, xp)| xp < SKILLS[s].1));
    if super::quick_action(ui, tr("Every skill to level 100"), tr("Raises all skills to the top level. Each one then has 25 talent points."), low, tr("Every skill is at level 100.")) {
        cx.set("/skills", every_skill_done(cx.get("/skills")));
    }
    panel(ui, "Inventory", |ui| inventory(ui, cx));
    if slot_count(cx) > BAG {
        panel(ui, "Equipment", |ui| equipment(ui, cx));
    }
    panel(ui, "Skills", |ui| skills(ui, cx));
    if cx.get("/skillTalentTreeDatas").is_some_and(Value::is_array) {
        panel(ui, "Talents", |ui| talents(ui, cx));
    }
    settle(cx);
}

/// The name is kept as single bytes, sixteen to a block.
fn character_name(look: &Value) -> Option<String> {
    let name = look.get("name")?;
    let len = usize::try_from(name.get("utf8LengthInBytes")?.as_i64()?).ok()?;
    let mut all: Vec<(&String, u8)> = vec![];
    let mut blocks: Vec<(&String, &Value)> = name.get("bytes")?.as_object()?.iter().collect();
    blocks.sort_by_key(|b| b.0);
    for (_, b) in blocks {
        let mut one: Vec<(&String, u8)> = b.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k, u8::try_from(v.as_i64()?).ok()?))).collect();
        one.sort_by_key(|b| b.0);
        all.extend(one);
    }
    let text: Vec<u8> = all.into_iter().take(len).map(|b| b.1).collect();
    String::from_utf8(text).ok().filter(|t| !t.trim().is_empty())
}

fn skill_at(cx: &GameCtx, skill: usize) -> Option<(usize, i64)> {
    let all = cx.get("/skills")?.as_array()?;
    let n = all.iter().position(|s| s.get("skillID").and_then(Value::as_i64) == Some(skill as i64))?;
    Some((n, all[n].get("value")?.as_i64()?))
}

fn every_skill_done(now: Option<&Value>) -> Value {
    let mut all = now.and_then(Value::as_array).cloned().unwrap_or_default();
    for (id, s) in SKILLS.iter().enumerate() {
        match all.iter_mut().find(|e| e.get("skillID").and_then(Value::as_i64) == Some(id as i64)) {
            Some(e) => {
                if let Some(v) = e.get_mut("value").filter(|v| v.as_i64().is_some_and(|n| n < s.1)) {
                    *v = s.1.into();
                }
            }
            None => all.push(json!({ "skillID": id, "value": s.1 })),
        }
    }
    all.into()
}

fn skills(ui: &mut Ui, cx: &mut GameCtx) {
    let rows: Vec<(String, String, f32)> = SKILLS
        .iter()
        .enumerate()
        .filter_map(|(id, s)| {
            let (n, xp) = skill_at(cx, id)?;
            Some((trf("{0} (level {1})", &[&tr_any(s.0), &level(id, xp)]), format!("/skills/{n}/value"), 100.0))
        })
        .collect();
    cx.value_grid(ui, "core_keeper_skills", &rows);
    ui.weak(tr("Experience in each skill. It stops at level 100. A skill you haven't used yet isn't in the save."));
    ui.add_space(8.0);
    cx.difficulty(ui, "Character type", "/characterType", &[(tx("Standard"), json!(0)), (tx("Hardcore"), json!(1)), (tx("Casual"), json!(2))]);
}

/// The items a slot can take: by kind, and whether pets and the like are worn there.
fn slot_kind(slot: usize) -> Option<u16> {
    let gear = [100, 103, 101, 102, 104, 104, 105];
    match slot {
        51..=57 => gear.get(slot - 51).copied(),
        58 => Some(106),
        69..=75 => gear.get(slot - 69).copied(),
        76..=82 => gear.get(slot - 76).copied(),
        84 => Some(107),
        _ => None,
    }
}

fn cell(cx: &GameCtx, slot: usize) -> Cell {
    let now = held(cx, slot);
    let stacks = now.and_then(|n| items().get(&n.0)).is_some_and(|i| i.stacks);
    Cell {
        title: now.map(|n| name_of(n.0)).unwrap_or_default(),
        count: now.map(|n| n.1).filter(|_| stacks),
        empty: now.is_none(),
        modified: cx.modified(&format!("/inventory/{slot}")),
        tint: None,
    }
}

/// A grid of the slots given and, under it, the one picked.
fn slots(ui: &mut Ui, cx: &mut GameCtx, id: &str, list: &[usize], cols: usize) {
    let cells: Vec<Cell> = list.iter().map(|n| cell(cx, *n)).collect();
    let mut at = selection(ui, id).filter(|n| *n < list.len());
    if let Some(n) = cell_grid(ui, &cells, cols, at, ACCENT) {
        at = (at != Some(n)).then_some(n);
        select(ui, id, at);
    }
    if let Some(n) = at {
        ui.add_space(6.0);
        details(ui, cx, id, list[n]);
    }
}

fn details(ui: &mut Ui, cx: &mut GameCtx, id: &str, slot: usize) {
    let now = held(cx, slot);
    let item = now.and_then(|n| items().get(&n.0));
    let kind = slot_kind(slot);
    static BAG_ITEMS: OnceLock<Vec<&'static Item>> = OnceLock::new();
    let all = BAG_ITEMS.get_or_init(|| {
        let mut all: Vec<&Item> = items().values().filter(|i| i.sort != b'x').collect();
        all.sort_by_key(|i| i.name);
        all
    });
    let names: Vec<(String, &Item)> = all.iter().filter(|i| kind.is_none_or(|k| k == i.kind)).map(|i| (tr_any(i.name).to_string(), *i)).collect();
    let list: Vec<String> = names.iter().map(|n| n.0.clone()).collect();
    let current = now.map_or_else(|| tr("(empty)").to_string(), |n| name_of(n.0));
    ui.horizontal_wrapped(|ui| {
        if let Some(Value::String(v)) = choice_editor_named(ui, &format!("{id}/{slot}"), &current, &list, 260.0, tr("Item")) {
            if let Some((_, i)) = names.iter().find(|n| n.0 == v && Some(n.1.id) != now.map(|n| n.0)) {
                put(cx, slot, Some(i));
            }
        }
        if now.is_some() && ui.button(tr("Remove")).clicked() {
            put(cx, slot, None);
        }
    });
    let amount = format!("/inventory/{slot}/amount");
    if let Some(i) = item.filter(|i| i.stacks || i.durable()) {
        let label = if i.stacks { tx("Amount") } else { tx("Durability") };
        cx.value_grid(ui, ("core_keeper_slot", slot), &[(label, amount, 90.0)]);
        ui.weak(match i.stacks {
            true => tr("Up to 9,999 in one slot.").to_string(),
            false => trf("New: {0}. Reinforced: up to {1}.", &[&i.fresh, &i.most()]),
        });
    }
}

fn inventory(ui: &mut Ui, cx: &mut GameCtx) {
    let open = open_slots(cx);
    // Something past the last open slot (the bag was taken off) still shows.
    let list: Vec<usize> = (0..open.max(MOST_SLOTS.min(slot_count(cx)))).filter(|n| *n < open || held(cx, *n).is_some()).collect();
    slots(ui, cx, "core_keeper_bag", &list, 10);
    ui.weak(tr("Click a slot to put an item in it or change it. The first ten are the hotbar. Leave the world before you edit, or the game writes over it."));
    for (n, pouch) in [86usize, 97, 108, 119].into_iter().enumerate() {
        let inside: Vec<usize> = (pouch + 1..=pouch + 10).filter(|s| held(cx, *s).is_some()).collect();
        let Some((id, _)) = held(cx, pouch).filter(|_| !inside.is_empty()) else { continue };
        ui.add_space(8.0);
        ui.label(RichText::new(name_of(id)).strong());
        let rows: Vec<(String, String, f32)> = inside.iter().filter_map(|s| Some((name_of(held(cx, *s)?.0), format!("/inventory/{s}/amount"), 90.0))).collect();
        cx.value_grid(ui, ("core_keeper_pouch", n), &rows);
    }
}

fn equipment(ui: &mut Ui, cx: &mut GameCtx) {
    for (n, from) in [51usize, 69, 76].into_iter().enumerate() {
        if from + 6 < slot_count(cx) {
            ui.label(RichText::new(trf("Set {0}", &[&(n + 1)])).strong());
            slots(ui, cx, &format!("core_keeper_set{n}"), &(from..from + 7).collect::<Vec<_>>(), 7);
            ui.add_space(8.0);
        }
    }
    let shared: Vec<usize> = [BAG, 84].into_iter().filter(|n| *n < slot_count(cx)).collect();
    ui.label(RichText::new(tr("Bag and lantern")).strong());
    slots(ui, cx, "core_keeper_shared", &shared, 7);
    if let Some((id, _)) = held(cx, 83) {
        ui.add_space(6.0);
        ui.label(trf("Pet: {0}", &[&name_of(id)]));
    }
}

fn talents(ui: &mut Ui, cx: &mut GameCtx) {
    ui.weak(tr("Up to 5 points in each talent. With more points than the skill's level gives, the game takes them all back."));
    let trees: Vec<Value> = cx.get("/skillTalentTreeDatas").and_then(Value::as_array).cloned().unwrap_or_default();
    let choices: Vec<String> = (0..=TALENT_MAX).map(|n| n.to_string()).collect();
    egui::ScrollArea::vertical().show_list(ui, "core_keeper_talents", 560.0, |ui| {
        ui.set_width(ui.available_width());
        for (id, ((skill, _), names)) in SKILLS.iter().zip(TALENTS.lines()).enumerate() {
            let names: Vec<&str> = names.split('\t').collect();
            let Some((_, xp)) = skill_at(cx, id) else { continue };
            let at = trees.iter().position(|t| t.get("skillTreeID").and_then(Value::as_i64) == Some(id as i64));
            let points: Vec<i64> = at.and_then(|n| trees[n].get("points")?.as_array()).into_iter().flatten().map(|p| p.as_i64().unwrap_or(0).clamp(0, TALENT_MAX)).collect();
            let (spent, given) = (points.iter().sum::<i64>(), talent_points(level(id, xp)));
            let title = trf("{0}: {1} of {2} points used", &[&tr_any(skill), &spent, &given]);
            let title = if spent > given { RichText::new(title).color(crate::theme::fg(ui, crate::theme::WARN)) } else { RichText::new(title) };
            egui::CollapsingHeader::new(title).id_salt(("core_keeper_tree", id)).default_open(id == 0).show(ui, |ui| {
                super::columns(ui, 330.0, names.len(), |ui, n| {
                    ui.horizontal(|ui| {
                        let now = points.get(n).copied().unwrap_or(0);
                        let picked = choice_editor_named(ui, &format!("talent/{id}/{n}"), &now.to_string(), &choices, 56.0, tr_any(names[n]));
                        ui.label(tr_any(names[n]));
                        let Some(to) = picked.and_then(|v| v.as_str()?.parse::<i64>().ok()).filter(|t| *t != now) else { return };
                        let mut next = points.clone();
                        next.resize(next.len().max(n + 1), 0);
                        next[n] = to;
                        match at {
                            Some(t) => cx.set(&format!("/skillTalentTreeDatas/{t}/points"), next.into()),
                            None => {
                                let mut all = trees.clone();
                                all.push(json!({ "skillTreeID": id, "points": next }));
                                cx.set("/skillTalentTreeDatas", all.into());
                            }
                        }
                    });
                });
            });
        }
    });
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample_file() -> Vec<u8> {
        serde_json::to_vec(&sample()).unwrap()
    }

    fn sample() -> Value {
        let mut slots = vec![json!({ "objectID": 0, "amount": 0, "variation": 0, "variationUpdateCount": 0 }); 130];
        slots[0] = json!({ "objectID": 1610, "amount": 12, "variation": 0, "variationUpdateCount": 0 });
        slots[1] = json!({ "objectID": 9500, "amount": 4, "variation": 360453500, "variationUpdateCount": 2 });
        slots[51] = json!({ "objectID": 8503, "amount": 30, "variation": 0, "variationUpdateCount": 0 });
        slots[86] = json!({ "objectID": 8460, "amount": 1, "variation": 0, "variationUpdateCount": 0 });
        slots[87] = json!({ "objectID": 5010, "amount": 3, "variation": 0, "variationUpdateCount": 0 });
        slots[BAG] = json!({ "objectID": 8402, "amount": 1, "variation": 0, "variationUpdateCount": 0 });
        json!({
            "characterGuid": "0", "skills": [{ "skillID": 1, "value": 200 }], "inventory": slots,
            "coinAmount": 40, "maxHealth": 228, "characterType": 0,
            "characterCustomization": { "name": { "utf8LengthInBytes": 2, "bytes": { "offset0000": { "byte0000": 75, "byte0001": 101, "byte0002": 0 } } } },
            "skillTalentTreeDatas": [{ "skillTreeID": 1, "points": [1] }],
            "inventoryObjectNames": vec!["Wood"; 130], "lastActiveSession": { "Value": { "x": 5, "y": 6, "z": 7, "w": 8 } }
        })
    }

    fn cx(root: &Value) -> GameCtx<'_> {
        GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None }
    }

    #[test]
    fn an_edit_keeps_to_the_games_limits_and_clears_the_session() {
        let root = sample();
        assert!(is_character(&root));
        let mut c = cx(&root);
        assert_eq!(open_slots(&c), 45);
        c.set("/inventory/0/amount", 20_000.into());
        c.set("/inventory/51/amount", 5_000.into());
        c.set("/skills/0/value", 900_000.into());
        settle(&mut c);
        let of = |p: &str| c.edits.iter().find(|e| e.0 == p).map(|e| e.1.clone());
        assert_eq!((of("/inventory/0/amount"), of("/inventory/51/amount"), of("/skills/0/value")), (Some(json!(9_999)), Some(json!(180)), Some(json!(498_768))));
        assert_eq!(of("/lastActiveSession/Value/w"), Some(json!(0)));
    }

    #[test]
    fn a_new_item_leaves_nothing_of_the_old_one() {
        let root = sample();
        let mut c = cx(&root);
        put(&mut c, 1, items().get(&1500));
        settle(&mut c);
        for (p, v) in [("/inventory/1/objectID", json!(1500)), ("/inventory/1/amount", json!(9_999)), ("/inventory/1/variation", json!(0)), ("/inventory/1/variationUpdateCount", json!(3)), ("/inventoryObjectNames/1", json!(""))] {
            assert_eq!(c.edits.iter().find(|e| e.0 == p).map(|e| &e.1), Some(&v), "{p}");
        }
    }

    #[test]
    fn levels_follow_the_games_curve() {
        for (id, s) in SKILLS.iter().enumerate() {
            assert_eq!((level(id, 0), level(id, s.1), level(id, s.1 - 10)), (0, 100, 99), "{}", s.0);
        }
        assert_eq!((level(1, 200), talent_points(99), talent_points(100)), (1, 19, 25));
        assert_eq!((level(1, 69_025), level(1, 69_026), level(3, 507_220)), (59, 60, 54));
        let all = every_skill_done(sample().get("skills"));
        assert_eq!((all.as_array().unwrap().len(), &all[0]["value"]), (12, &json!(498_768)));
    }

    #[test]
    fn names_that_can_be_added_are_unique() {
        let mut seen = std::collections::HashSet::new();
        assert!(items().values().filter(|i| i.sort != b'x').all(|i| seen.insert(i.name)));
        assert!(items().len() > 1_800);
        assert_eq!(TALENTS.lines().map(|l| l.split('\t').count()).collect::<Vec<_>>(), [8; 12]);
    }

    /// Set `CORE_KEEPER_SAVES` to a folder of characters to try the edits on them.
    #[test]
    #[ignore]
    fn real_saves() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(dir) = std::env::var("CORE_KEEPER_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "json")) {
            let raw = std::fs::read(&f).unwrap();
            let opts = Options::for_path(&f);
            let mut d = decode_with(&raw, &opts);
            let Content::Json { value, .. } = &mut d.content else { panic!("{f:?}") };
            let root = value.clone();
            assert!(is_character(&root), "{f:?}");
            let mut c = cx(&root);
            let empty = (0..open_slots(&c)).find(|n| held(&c, *n).is_none()).unwrap();
            put(&mut c, empty, items().get(&1500));
            put(&mut c, 0, items().get(&9400));
            c.set("/skills", every_skill_done(root.get("skills")));
            settle(&mut c);
            println!("{f:?}: slot {empty}, {} edits", c.edits.len());
            for (p, v) in c.edits {
                *value.pointer_mut(&p).unwrap() = v;
            }
            let want = value.clone();
            let out = encode(&d.layers, &d.content).unwrap();
            let Content::Json { value: back, .. } = decode_with(&out, &opts).content else { panic!("{f:?}") };
            assert_eq!(back, want);
            std::fs::write(f.with_extension("edited"), out).unwrap();
        }
    }
}
