//! Don't Starve and Don't Starve Together: the slots of the inventory, the backpack and every
//! chest, repairs, recipes and the season. Shown below the survivor's values.
//!
//! The game leaves out what is at its default: an item with no use count, fuel or freshness in the
//! save is a new one, and a stack with no size is a single item. So repairing takes values out.

use super::{cell_grid, columns, note_edited, panel, quick_action, select, selection, Cell, GameCtx};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::tree::esc;
use crate::widgets::{choice_editor_named, value_editor_ex, EditOpts, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

const ACCENT: Color32 = Color32::from_rgb(200, 150, 70);
/// Slots of the inventory itself.
const POCKETS: usize = 15;
/// A day in seconds, for how long food keeps.
const DAY: f64 = 480.0;

const ABOUT: &str = "Raises the twigs, grass, logs, rocks, flint, gold, reeds, silk, gems, feathers and other plain crafting materials you carry, and those in the chests of a world file, to the game's stack sizes. Boss drops, food and gear are left alone.";

/// Plain materials, for "Max crafting materials": no boss drops, nothing a world has few of.
const MATERIALS: &[&str] = &[
    "ash", "beardhair", "beefalowool", "beeswax", "bluegem", "boards", "boneshard", "charcoal", "cookiecuttershell", "coontail", "cutgrass", "cutlichen", "cutreeds", "cutstone", "driftwood_log", "feather_crow", "feather_robin",
    "feather_robin_winter", "flint", "foliage", "goldnugget", "greengem", "honeycomb", "houndstooth", "lightbulb", "livinglog", "log", "manrabbit_tail", "marble", "moonglass", "moonrocknugget", "mosquitosack", "nightmarefuel", "nitre", "orangegem",
    "papyrus", "petals", "petals_evil", "pigskin", "pinecone", "purplegem", "redgem", "refined_dust", "rocks", "rope", "saltrock", "silk", "slurper_pelt", "slurtle_shellpieces", "slurtleslime", "spidergland", "steelwool", "stinger", "tentaclespots",
    "thulecite", "thulecite_pieces", "transistor", "twigs", "wagpunk_bits", "waxpaper", "yellowgem",
];

/// Health, hunger and sanity at their fullest. A survivor whose own depend on how they are doing
/// (Wolfgang's strength, WX-78's gears) has the highest: the game cuts them to what applies.
const FULL: &[(&str, i64, i64, i64)] = &[
    ("wilson", 150, 150, 200),
    ("willow", 150, 150, 120),
    ("wolfgang", 300, 300, 200),
    ("wendy", 150, 150, 200),
    ("wx78", 400, 200, 300),
    ("wickerbottom", 150, 150, 250),
    ("woodie", 150, 150, 200),
    ("wes", 113, 113, 150),
    ("waxwell", 75, 150, 200),
    ("wathgrithr", 200, 120, 120),
    ("webber", 175, 175, 100),
    ("walani", 120, 200, 200),
    ("warly", 150, 250, 200),
    ("wilbur", 125, 175, 150),
    ("woodlegs", 150, 150, 120),
    ("wormwood", 150, 150, 200),
    ("winona", 150, 150, 200),
    ("wortox", 200, 175, 150),
    ("wurt", 250, 250, 200),
    ("walter", 130, 110, 200),
    ("wanda", 60, 175, 200),
    ("wonkey", 125, 175, 100),
    ("wilba", 350, 200, 100),
    ("wagstaff", 150, 225, 150),
    ("wheeler", 100, 150, 200),
];

struct Item {
    id: &'static str,
    name: &'static str,
    /// The stack size in Don't Starve, with Reign of Giants, and in Don't Starve Together; 0
    /// where the item isn't offered.
    stack: [i64; 3],
    /// The same three, as letters: the recipe is learned at a science or magic station there.
    learned: &'static str,
}

fn items() -> &'static HashMap<&'static str, Item> {
    static ALL: OnceLock<HashMap<&'static str, Item>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |l: &'static str| {
            let mut c = l.split('\t');
            let (id, name) = (c.next()?, c.next()?);
            let mut size = || c.next().map(|n| n.parse().unwrap_or(0));
            let stack = [size()?, size()?, size()?];
            Some((id, Item { id, name, stack, learned: c.next()? }))
        };
        crate::packed_text!("fmt/data/dont_starve.tsv").lines().filter_map(row).collect()
    })
}

fn name_of(id: &str) -> String {
    items().get(id).map_or_else(|| super::words(id), |i| tr_any(i.name).to_string())
}

/// Which game the save is from.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Base,
    Giants,
    Together,
}

impl Kind {
    fn stack(self, id: &str) -> i64 {
        items().get(id).map_or(0, |i| i.stack[self as usize])
    }

    fn letter(self) -> char {
        ['d', 'r', 't'][self as usize]
    }
}

fn kind(cx: &GameCtx) -> Kind {
    match () {
        _ if cx.get("/playerinfo").is_none() || is_world(cx) => Kind::Together,
        // Only the expansions have four seasons.
        _ if cx.get("/map/persistdata/seasonmanager/autumnenabled").is_some() => Kind::Giants,
        _ => Kind::Base,
    }
}

/// A Don't Starve Together world: its survivors are in files of their own.
fn is_world(cx: &GameCtx) -> bool {
    cx.get("/world_network").is_some()
}

fn survivor(cx: &GameCtx) -> &'static str {
    if cx.get("/playerinfo").is_some() {
        "/playerinfo"
    } else {
        ""
    }
}

/// The table at `path` with something changed.
fn change(cx: &mut GameCtx, path: &str, how: impl FnOnce(&mut Map<String, Value>)) {
    let Some(old) = cx.get(path).and_then(Value::as_object).cloned() else { return };
    let mut new = old.clone();
    how(&mut new);
    if new != old {
        cx.set(path, new.into());
    }
}

/// A group of slots: the table that is written, and where its slots are inside it.
#[derive(Clone)]
struct Slots {
    table: String,
    inner: &'static str,
    room: usize,
    /// Set where the game only keeps some items, such as food in an icebox, and drops others.
    picky: bool,
}

impl Slots {
    fn new(table: String, room: usize) -> Slots {
        Slots { table, inner: "", room, picky: false }
    }

    fn all<'a>(&self, cx: &'a GameCtx) -> Option<&'a Map<String, Value>> {
        cx.get(&format!("{}{}", self.table, self.inner))?.as_object()
    }

    fn held<'a>(&self, cx: &'a GameCtx, slot: usize) -> Option<&'a Value> {
        self.all(cx)?.get(&slot.to_string())
    }

    fn change(&self, cx: &mut GameCtx, how: impl FnOnce(&mut Map<String, Value>)) {
        let inner = self.inner;
        change(cx, &self.table, |t| match inner {
            "" => how(t),
            _ => {
                let mut v = Value::Object(std::mem::take(t));
                if let Some(m) = v.pointer_mut(inner).and_then(Value::as_object_mut) {
                    how(m);
                }
                if let Value::Object(m) = v {
                    *t = m;
                }
            }
        });
    }
}

fn prefab(item: &Value) -> &str {
    item.get("prefab").and_then(Value::as_str).unwrap_or("")
}

fn count(item: &Value) -> i64 {
    item.pointer("/data/stackable/stack").and_then(Value::as_i64).unwrap_or(1)
}

/// How many a slot can hold: the game's stack size, or what is there already.
fn most(kind: Kind, item: &Value) -> i64 {
    kind.stack(prefab(item)).max(count(item)).max(1)
}

fn set_count(item: &mut Value, n: i64) {
    let Some(m) = item.as_object_mut() else { return };
    if !m.get("data").is_some_and(Value::is_object) {
        m.insert("data".into(), json!({}));
    }
    let Some(data) = m.get_mut("data").and_then(Value::as_object_mut) else { return };
    if n > 1 {
        data.insert("stackable".into(), json!({ "stack": n }));
    } else {
        data.remove("stackable");
    }
}

/// What wears down: the part of the item it is kept in, the value, and its label.
const WEAR: [(&str, &str, &str); 3] = [("finiteuses", "uses", tx("Uses left: {0}")), ("armor", "condition", tx("Armor left: {0}")), ("fueled", "fuel", tx("Seconds of use left: {0}"))];

fn worn(item: &Value) -> bool {
    // The fire pen starts out empty.
    prefab(item) != "firepen" && WEAR.iter().any(|w| item.pointer(&format!("/data/{}/{}", w.0, w.1)).is_some())
}

fn aged(item: &Value) -> bool {
    item.pointer("/data/perishable/time").is_some_and(Value::is_number)
}

fn repair(item: &mut Value) {
    if worn(item) {
        take_out(item, &WEAR.map(|w| w.0));
    }
}

fn freshen(item: &mut Value) {
    if aged(item) {
        take_out(item, &["perishable"]);
    }
}

fn take_out(item: &mut Value, parts: &[&str]) {
    if let Some(m) = item.get_mut("data").and_then(Value::as_object_mut) {
        parts.iter().for_each(|p| {
            m.shift_remove(*p);
        });
    }
}

/// How the item is doing, in words.
fn state(item: &Value) -> Vec<String> {
    let number = |p: &str| item.pointer(p).and_then(Value::as_f64);
    let mut out: Vec<String> = WEAR.iter().filter_map(|w| Some(trf(w.2, &[&number(&format!("/data/{}/{}", w.0, w.1))?.ceil()]))).collect();
    if let Some(t) = number("/data/perishable/time") {
        out.push(trf("Goes off in {0} days", &[&format!("{:.1}", (t / DAY).max(0.0))]));
    }
    out
}

/// How many slots something with a container has.
fn room(prefab: &str) -> usize {
    match prefab {
        "backpack" | "icepack" => 8,
        "piggyback" | "dragonflychest" | "minotaurchest" => 12,
        "krampus_sack" => 14,
        "beargerfur_sack" => 6,
        "treasurechest" | "icebox" | "chester" | "skullchest" | "pandoraschest" => 9,
        _ => 0,
    }
}

/// Whether something with a container turns some items away.
fn picky(prefab: &str) -> bool {
    room(prefab) == 0 || matches!(prefab, "icebox" | "beargerfur_sack")
}

fn worn_pack(cx: &GameCtx, me: &str) -> Option<(String, Slots)> {
    let body = cx.get(&format!("{me}/data/inventory/equip/body"))?;
    body.pointer("/data/container/items")?.as_object()?;
    let id = prefab(body).to_string();
    let (room, picky) = (room(&id), picky(&id));
    Some((id, Slots { table: format!("{me}/data/inventory/equip"), inner: "/body/data/container/items", room, picky }))
}

/// Every chest and icebox of the world that has something in it or room for it.
fn chests(cx: &GameCtx) -> Vec<(String, Slots)> {
    let mut out = vec![];
    for (kind, all) in cx.get("/ents").and_then(Value::as_object).into_iter().flatten() {
        let mut n = 0;
        for (at, one) in all.as_object().into_iter().flatten() {
            let Some(inside) = one.pointer("/data/container/items").and_then(Value::as_object) else { continue };
            let room = room(kind);
            // The Wooden Thing holds the parts that end the world.
            if kind == "teleportato_base" || (room == 0 && inside.is_empty()) {
                continue;
            }
            n += 1;
            let slots = Slots { picky: picky(kind), ..Slots::new(format!("/ents/{}/{}/data/container/items", esc(kind), esc(at)), room) };
            out.push((format!("{} #{n}", name_of(kind)), slots));
        }
    }
    out
}

/// Everything carried or worn, for the buttons: the tables it is in.
fn carried(cx: &GameCtx, me: &str) -> [String; 2] {
    let _ = cx;
    ["items", "equip"].map(|t| format!("{me}/data/inventory/{t}"))
}

fn inside(item: &Value) -> impl Iterator<Item = &Value> {
    item.pointer("/data/container/items").and_then(Value::as_object).into_iter().flat_map(|m| m.values())
}

fn any(cx: &GameCtx, tables: &[String], what: fn(&Value) -> bool) -> bool {
    tables.iter().filter_map(|t| cx.get(t)?.as_object()).flat_map(|m| m.values()).any(|i| what(i) || inside(i).any(what))
}

/// Does something to every item of the tables, and to what is in the packs among them.
fn each(cx: &mut GameCtx, tables: &[String], how: impl Fn(&mut Value)) {
    for t in tables {
        change(cx, t, |m| {
            for i in m.values_mut() {
                how(i);
                if let Some(m) = i.pointer_mut("/data/container/items").and_then(Value::as_object_mut) {
                    m.values_mut().for_each(&how);
                }
            }
        });
    }
}

fn is_low(kind: Kind, item: &Value) -> bool {
    MATERIALS.contains(&prefab(item)) && count(item) < kind.stack(prefab(item))
}

fn materials(ui: &mut Ui, cx: &mut GameCtx, bags: &[String], kind: Kind) {
    let mut everywhere = bags.to_vec();
    everywhere.extend(chests(cx).into_iter().map(|c| c.1.table));
    let low = everywhere.iter().filter_map(|t| cx.get(t)?.as_object()).flat_map(|m| m.values()).any(|i| is_low(kind, i) || inside(i).any(|i| is_low(kind, i)));
    if quick_action(ui, tr("Max crafting materials"), tr(ABOUT), low, tr("Every material here is at its maximum.")) {
        each(cx, &everywhere, |i| {
            if is_low(kind, i) {
                let n = kind.stack(prefab(i));
                set_count(i, n);
            }
        });
    }
}

fn buttons(ui: &mut Ui, cx: &mut GameCtx, me: &str, kind: Kind) {
    let bags = carried(cx, me);
    materials(ui, cx, &bags, kind);
    let who = cx.get(&format!("{me}/prefab")).and_then(Value::as_str).unwrap_or("");
    if let Some(full) = FULL.iter().find(|f| f.0 == who) {
        let want = [("health/health", full.1), ("hunger/hunger", full.2), ("sanity/current", full.3)].map(|(p, n)| (format!("{me}/data/{p}"), n));
        let hurt = want.iter().any(|(p, n)| cx.num(p).is_some_and(|have| have < *n as f64));
        if quick_action(ui, tr("Heal fully"), tr("Fills health, hunger and sanity."), hurt, tr("Already done.")) {
            for (p, n) in want {
                if cx.num(&p).is_some_and(|have| have < n as f64) {
                    cx.set(&p, n.into());
                }
            }
        }
    }
    if quick_action(ui, tr("Repair everything"), tr("Makes the tools, weapons, armor and clothes you carry or wear as good as new."), any(cx, &bags, worn), tr("Nothing is damaged.")) {
        each(cx, &bags, repair);
    }
    if quick_action(ui, tr("Freshen all food"), tr("Makes the food you carry as fresh as when it was made."), any(cx, &bags, aged), tr("Already done.")) {
        each(cx, &bags, freshen);
    }
}

fn slots(ui: &mut Ui, cx: &mut GameCtx, id: &str, s: &Slots, me: &str, kind: Kind) {
    let last = s.all(cx).into_iter().flatten().filter_map(|(k, _)| k.parse::<usize>().ok()).filter(|n| *n < 100).max().unwrap_or(0);
    let n = s.room.max(last);
    let was = s.all(cx).zip(cx.baseline.pointer(&format!("{}{}", s.table, s.inner)));
    let cells: Vec<Cell> = (1..=n)
        .map(|at| {
            let item = s.held(cx, at);
            Cell {
                title: item.map(|i| name_of(prefab(i))).unwrap_or_default(),
                count: item.filter(|i| kind.stack(prefab(i)) > 1 || count(i) > 1).map(count),
                empty: item.is_none(),
                modified: was.is_some_and(|(now, old)| now.get(&at.to_string()) != old.get(at.to_string())),
                tint: None,
            }
        })
        .collect();
    let mut at = selection(ui, id).filter(|i| *i < n);
    if let Some(i) = cell_grid(ui, &cells, 10, at, ACCENT) {
        at = (at != Some(i)).then_some(i);
        select(ui, id, at);
    }
    if let Some(i) = at {
        ui.add_space(6.0);
        details(ui, cx, id, s, i + 1, me, kind);
    }
}

/// A new full stack, kept as carried things are: with the place their carrier (or chest) stands on.
fn fresh(cx: &GameCtx, me: &str, kind: Kind, new: &Item) -> Value {
    let mut item = json!({ "prefab": new.id });
    for axis in ["x", "z"] {
        if let (Some(v), Some(m)) = (cx.get(&format!("{me}/{axis}")).filter(|v| v.is_number()), item.as_object_mut()) {
            m.insert(axis.into(), v.clone());
        }
    }
    let n = new.stack[kind as usize];
    if n > 1 {
        set_count(&mut item, n);
    }
    item
}

fn details(ui: &mut Ui, cx: &mut GameCtx, id: &str, s: &Slots, slot: usize, me: &str, kind: Kind) {
    let now = s.held(cx, slot).cloned();
    let mut names: Vec<(String, &Item)> = items().values().filter(|i| i.stack[kind as usize] > 0).map(|i| (tr_any(i.name).to_string(), i)).collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    let list: Vec<String> = names.iter().map(|n| n.0.clone()).collect();
    let current = now.as_ref().map_or_else(|| tr("(empty)").to_string(), |i| name_of(prefab(i)));
    let key = slot.to_string();
    ui.horizontal_wrapped(|ui| {
        if s.picky {
            ui.label(&current); // i18n-ok: already translated
        } else if let Some(Value::String(v)) = choice_editor_named(ui, &format!("{id}/{slot}"), &current, &list, 260.0, tr("Item")) {
            if let Some((_, new)) = names.iter().find(|n| n.0 == v && Some(n.1.id) != now.as_ref().map(prefab)) {
                let item = fresh(cx, me, kind, new);
                s.change(cx, |m| {
                    m.insert(key.clone(), item);
                });
            }
        }
        if now.is_some() && ui.button(tr("Remove")).clicked() {
            s.change(cx, |m| {
                m.shift_remove(&key);
            });
        }
        let Some(item) = &now else { return };
        // What the file had in this slot counts too, so typing a new amount doesn't lower the limit.
        let had = cx.baseline.pointer(&format!("{}{}/{slot}", s.table, s.inner)).filter(|i| prefab(i) == prefab(item)).map_or(1, count);
        let top = most(kind, item).max(had);
        if top > 1 {
            ui.label(tr("Amount"));
            let have = Value::from(count(item));
            let opts = EditOpts { spoken: Some(tr("Amount")), ..Default::default() };
            if let Some(n) = value_editor_ex(ui, &format!("{id}/{slot}/amount"), &have, true, 90.0, &opts).edit.and_then(|v| v.as_i64()) {
                s.change(cx, |m| {
                    if let Some(i) = m.get_mut(&key) {
                        set_count(i, n.clamp(1, top));
                    }
                });
            }
            ui.weak(trf("Up to {0} in one slot.", &[&top]));
        }
        if worn(item) && ui.button(tr("Repair")).clicked() {
            s.change(cx, |m| m.get_mut(&key).into_iter().for_each(repair));
        }
        if aged(item) && ui.button(tr("Freshen")).clicked() {
            s.change(cx, |m| m.get_mut(&key).into_iter().for_each(freshen));
        }
    });
    if s.picky && now.is_none() {
        ui.weak(tr("Only some items fit in here, so new ones can't be added."));
    }
    if let Some(item) = &now {
        state(item).into_iter().for_each(|t| {
            ui.weak(t); // i18n-ok: already translated
        });
    }
}

/// The list the file had with more recipes at its end: the game wants it without a gap.
fn learned(before: &Value, picked: &[&str]) -> Option<Value> {
    let mut all = before.as_object()?.clone();
    let mut next = all.keys().filter_map(|k| k.parse::<u32>().ok()).max().unwrap_or(0);
    for id in picked {
        next += 1;
        all.insert(next.to_string(), (*id).into());
    }
    Some(all.into())
}

fn recipes(ui: &mut Ui, cx: &mut GameCtx, me: &str, kind: Kind) {
    let path = format!("{me}/data/builder/recipes");
    let list = |v: Option<&Value>| -> Vec<String> { v.and_then(Value::as_object).into_iter().flatten().filter_map(|(_, v)| Some(v.as_str()?.to_string())).collect() };
    if !cx.can_edit(&path) {
        return;
    }
    let (before, now) = (list(cx.baseline.pointer(&path)), list(cx.get(&path)));
    let mut open: Vec<(String, &str)> = items().values().filter(|i| i.learned.contains(kind.letter()) && !before.iter().any(|b| b == i.id)).map(|i| (tr_any(i.name).to_string(), i.id)).collect();
    if open.is_empty() {
        return;
    }
    open.sort();
    let learn = |cx: &mut GameCtx, picked: Vec<&str>| {
        if let Some(all) = cx.baseline.pointer(&path).and_then(|v| learned(v, &picked)) {
            cx.set(&path, all);
        }
    };
    let known = |id: &str| now.iter().any(|n| n == id);
    let all = open.iter().all(|r| known(r.1));
    if quick_action(ui, tr("Learn every recipe"), tr("Learns every recipe the science and magic stations can teach. Character recipes and those from blueprints or ruins are left out."), !all, tr("Already done.")) {
        learn(cx, open.iter().map(|r| r.1).collect());
        return;
    }
    panel(ui, "Recipes to learn", |ui| {
        ui.weak(tr("Tick the ones to learn. No materials are used up."));
        let mut flip = None;
        columns(ui, 220.0, open.len(), |ui, i| {
            let mut on = known(open[i].1);
            if ui.checkbox(&mut on, &open[i].0).changed() {
                flip = Some(i);
            }
        });
        if let Some(i) = flip {
            learn(cx, open.iter().enumerate().filter(|(n, r)| known(r.1) != (*n == i)).map(|(_, r)| r.1).collect());
        }
    });
}

fn storage(ui: &mut Ui, cx: &mut GameCtx, me: &str, kind: Kind) {
    let boxes = chests(cx);
    if !boxes.is_empty() {
        panel(ui, &format!("{} ({})", tr("Storage"), boxes.len()), |ui| {
            egui::ScrollArea::vertical().show_list(ui, "dont_starve_storage", 480.0, |ui| {
                ui.set_width(ui.available_width());
                for (title, s) in &boxes {
                    let used = s.all(cx).map_or(0, |m| m.len());
                    let title = if s.room > 0 { format!("{title} ({used}/{})", s.room) } else { format!("{title} ({used})") };
                    egui::CollapsingHeader::new(title).id_salt(&s.table).show(ui, |ui| {
                        let at = if is_world(cx) { s.table.trim_end_matches("/data/container/items") } else { me };
                        slots(ui, cx, &s.table, s, at, kind);
                    });
                }
            });
        });
    }
}

/// The seasons of a Don't Starve Together world, with how many days each lasts there.
fn seasons(cx: &GameCtx) -> Vec<(&'static str, &'static str, i64)> {
    let all = [("autumn", tx("Autumn")), ("winter", tx("Winter")), ("spring", tx("Spring")), ("summer", tx("Summer"))];
    all.into_iter().filter_map(|(id, name)| Some((id, name, cx.int(&format!("{SEASONS}/lengths/{id}"))?))).filter(|s| s.2 > 0).collect()
}

const SEASONS: &str = "/world_network/persistdata/seasons";

/// Starts a season on its first day, with all its days ahead.
fn start_season(cx: &mut GameCtx, id: &str, days: i64) {
    let set = |cx: &mut GameCtx, k: &str, v: Value| {
        let p = format!("{SEASONS}/{k}");
        if cx.can_edit(&p) {
            cx.set(&p, v);
        }
    };
    set(cx, "season", id.into());
    set(cx, "premode", false.into());
    // The days left can't pass the season's length, so the length goes first.
    set(cx, "totaldaysinseason", days.into());
    set(cx, "remainingdaysinseason", days.into());
    set(cx, "elapseddaysinseason", 0.into());
}

/// The world file of Don't Starve Together: its season and what its chests hold.
pub fn world(ui: &mut Ui, cx: &mut GameCtx) {
    materials(ui, cx, &[], Kind::Together);
    let now = format!("{SEASONS}/season");
    let all = seasons(cx);
    if all.len() > 1 && cx.can_edit(&now) {
        panel(ui, "Season", |ui| {
            let cur = cx.get(&now).and_then(Value::as_str).unwrap_or("").to_string();
            if cx.modified(&now) {
                note_edited(ui);
            }
            let mut pick = None;
            ui.horizontal_wrapped(|ui| {
                for (id, name, days) in &all {
                    if ui.selectable_label(cur == *id, tr_any(name)).clicked() && cur != *id {
                        pick = Some((*id, *days));
                    }
                }
            });
            if let Some((id, days)) = pick {
                start_season(cx, id, days);
            }
            ui.weak(tr("A season you pick starts on its first day."));
        });
    }
    storage(ui, cx, "", Kind::Together);
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let (me, kind) = (survivor(cx), kind(cx));
    let pockets = Slots::new(format!("{me}/data/inventory/items"), POCKETS);
    if !cx.can_edit(&pockets.table) {
        return;
    }
    buttons(ui, cx, me, kind);
    panel(ui, "Inventory", |ui| {
        slots(ui, cx, "dont_starve_pockets", &pockets, me, kind);
        ui.weak(tr("Click a slot to add, swap or remove an item."));
        if let Some((id, pack)) = worn_pack(cx, me) {
            ui.add_space(8.0);
            ui.label(RichText::new(name_of(&id)).strong());
            slots(ui, cx, "dont_starve_pack", &pack, me, kind);
        }
        let worn: Vec<Value> = cx.get(&format!("{me}/data/inventory/equip")).and_then(Value::as_object).into_iter().flatten().map(|(_, i)| i.clone()).collect();
        if !worn.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(tr("Equipped")).strong());
            for i in &worn {
                ui.horizontal_wrapped(|ui| {
                    ui.label(name_of(prefab(i)));
                    state(i).into_iter().for_each(|t| {
                        ui.weak(t); // i18n-ok: already translated
                    });
                });
            }
        }
    });
    storage(ui, cx, me, kind);
    recipes(ui, cx, me, kind);
    let season = "/map/persistdata/seasonmanager/current_season";
    if cx.can_edit(season) {
        panel(ui, "Season", |ui| {
            let four = [(tx("Autumn"), json!("autumn")), (tx("Winter"), json!("winter")), (tx("Spring"), json!("spring")), (tx("Summer"), json!("summer"))];
            let two = [(tx("Summer"), json!("summer")), (tx("Winter"), json!("winter"))];
            cx.difficulty(ui, "Season", season, if kind == Kind::Giants { &four } else { &two });
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::formats::{decode_with, encode, Content, Options};

    fn cx(root: &Value) -> GameCtx<'_> {
        GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None }
    }

    /// A made-up world with a chest, an icebox and a worn backpack.
    pub(crate) fn sample() -> Vec<u8> {
        let item = |id: &str, data: &str| format!("{{prefab=\"{id}\",x=1,z=2,data={{{data}}}}}");
        let axe = item("axe", "finiteuses={uses=40}");
        let axe = axe.replace("finiteuses", "act=loadstring(\"\\027Lua\"),finiteuses");
        let berries = item("berries", "stackable={stack=7},perishable={time=1200}");
        let pack = item("backpack", &format!("container={{items={{{},[5]={berries}}}}}", item("log", "stackable={stack=3}")));
        let holding = |i: &str| format!("{{{{x=1,z=2,data={{container={{items={{{i}}}}}}}}}}}");
        let text = format!(
            "return {{playerinfo={{prefab=\"wilson\",x=1,z=2,data={{health={{health=90}},hunger={{hunger=70}},sanity={{sanity=120}},temperature={{current=30}},age={{age=900}},\
             inventory={{items={{{axe},{berries},[4]={}}},equip={{body={pack}}}}},builder={{recipes={{\"spear\"}}}}}}}},\
             ents={{treasurechest={},icebox={}}},map={{persistdata={{seasonmanager={{current_season=\"summer\"}},clock={{numcycles=4}}}}}}}}",
            item("cutgrass", ""),
            holding(&item("rocks", "stackable={stack=12}")),
            holding(&berries),
        );
        crate::fmt::dontstarve::pack(text.as_bytes())
    }

    #[test]
    fn the_sample_opens_and_takes_edits() {
        let mut d = decode_with(&sample(), &Options::for_path(std::path::Path::new("survival_1")));
        let Content::Tree(t) = &mut d.content else { panic!() };
        let root = (*t.view).clone();
        let mut c = cx(&root);
        assert_eq!(survivor(&c), "/playerinfo");
        let all = chests(&c);
        assert_eq!(all.iter().map(|s| s.1.picky).collect::<Vec<_>>(), [false, true]);
        let rope = fresh(&c, "/playerinfo", Kind::Base, &items()["rope"]);
        all[0].1.change(&mut c, |m| {
            m.insert("9".into(), rope);
        });
        let pockets = Slots::new("/playerinfo/data/inventory/items".into(), POCKETS);
        pockets.change(&mut c, |m| {
            m.shift_remove("2");
        });
        for (path, v) in std::mem::take(&mut c.edits) {
            t.set(&path, v).unwrap();
        }
        // The packed function beside the change is still there.
        let text = String::from_utf8(t.to_bytes().unwrap()).unwrap();
        assert!(text.contains("act=loadstring(\"\\027Lua\")"));
        assert_eq!(t.view.pointer("/ents/treasurechest/1/data/container/items/9/data/stackable/stack"), Some(&json!(20)));
    }

    /// A made-up Don't Starve Together world with one chest, in the game's old and its new layout.
    pub(crate) fn worlds() -> [String; 2] {
        let network = "{persistdata={seasons={season=\"autumn\",premode=false,totaldaysinseason=40,remainingdaysinseason=2,elapseddaysinseason=18,lengths={summer=15,autumn=20,spring=20,winter=15}},clock={cycles=18}}}";
        let chests = "{{x=5,z=6,data={container={items={{data={stackable={stack=3}},x=5,prefab=\"twigs\",z=6},[3]={x=5,prefab=\"axe\",z=6}}}}}}";
        let meta = "{session_identifier=\"5A\"}";
        [
            format!("return {{world_network={network},ents={{treasurechest={chests}}},meta={meta}}}\0"),
            format!(
                "local savedata = {{}}\nlocal tablefunctions = {{}}\ntablefunctions[\"n\"] = function()\nreturn {network}\nend\nsavedata[\"world_network\"] = tablefunctions[\"n\"]()\nsavedata[\"ents\"] = {{}}\n\
                 tablefunctions[\"c\"] = function()\nreturn {chests}\nend\nsavedata[\"ents\"][\"treasurechest\"] = tablefunctions[\"c\"]()\nsavedata[\"meta\"] = {meta}\nreturn savedata\n\0"
            ),
        ]
    }

    #[test]
    fn both_kinds_of_world_take_a_new_season_and_new_items() {
        for text in worlds() {
            let mut d = decode_with(text.as_bytes(), &Options::for_path(std::path::Path::new("0000000021")));
            assert_eq!(encode(&d.layers, &d.content).unwrap(), text.as_bytes());
            let Content::Tree(t) = &mut d.content else { panic!("{text}") };
            assert_eq!(t.kind_name, "Don't Starve Together session");
            let root = (*t.view).clone();
            let mut c = cx(&root);
            assert!(is_world(&c) && kind(&c) == Kind::Together && seasons(&c).len() == 4);
            let chest = chests(&c).remove(0).1;
            let rope = fresh(&c, "/ents/treasurechest/1", Kind::Together, &items()["rope"]);
            assert_eq!(rope.get("x"), Some(&json!(5)));
            chest.change(&mut c, |m| {
                m.shift_remove("1");
                m.insert("9".into(), rope);
            });
            for (path, v) in std::mem::take(&mut c.edits) {
                t.set(&path, v).unwrap();
            }
            for (k, v) in [("season", json!("winter")), ("totaldaysinseason", json!(15)), ("remainingdaysinseason", json!(15)), ("elapseddaysinseason", json!(0))] {
                t.set(&format!("{SEASONS}/{k}"), v).unwrap();
            }
            let out = encode(&d.layers, &d.content).unwrap();
            let back = decode_with(&out, &Options::for_path(std::path::Path::new("0000000021")));
            let (Content::Tree(a), Content::Tree(b)) = (&d.content, &back.content) else { panic!() };
            assert!(a.agrees_with(b));
            assert_eq!(b.view.pointer("/ents/treasurechest/1/data/container/items/3/prefab"), Some(&json!("axe")));
            assert!(b.view.pointer("/ents/treasurechest/1/data/container/items/1").is_none());
            crate::edit_fuzz::edits_hold("0000000021", text.as_bytes(), 30);
        }
    }

    #[test]
    fn the_item_list_is_sound() {
        assert!(MATERIALS.iter().all(|m| items().get(m).is_some_and(|i| i.stack[2] > 1)));
        for k in 0..3 {
            let mut seen = std::collections::HashSet::new();
            assert!(items().values().filter(|i| i.stack[k] > 0).all(|i| seen.insert(i.name)), "{k}");
            assert!(seen.len() > 200);
        }
        assert!(items().values().filter(|i| !i.learned.is_empty()).count() > 150);
    }

    #[test]
    fn repairs_take_out_what_wears_down() {
        let mut axe = json!({ "prefab": "axe", "data": { "finiteuses": { "uses": 3 }, "moisturelistener": { "moisture": 0 } } });
        assert!(worn(&axe));
        repair(&mut axe);
        assert_eq!(axe, json!({ "prefab": "axe", "data": { "moisturelistener": { "moisture": 0 } } }));
        let mut log = json!({ "prefab": "log" });
        assert_eq!((count(&log), most(Kind::Base, &log)), (1, 20));
        set_count(&mut log, 20);
        assert_eq!(log, json!({ "prefab": "log", "data": { "stackable": { "stack": 20 } } }));
    }

    /// Set `DONT_STARVE_SAVES` to a folder of saves to try the edits on them, and
    /// `DONT_STARVE_OUT` to keep the results.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("DONT_STARVE_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
            let raw = std::fs::read(&f).unwrap();
            let mut d = decode_with(&raw, &Options::for_path(&f));
            let Content::Tree(t) = &mut d.content else { panic!("{f:?}") };
            let root = (*t.view).clone();
            let mut c = cx(&root);
            let (me, kind) = (survivor(&c), kind(&c));
            let pockets = Slots::new(format!("{me}/data/inventory/items"), POCKETS);
            let bags = carried(&c, me);
            each(&mut c, &bags, |i| {
                repair(i);
                freshen(i);
            });
            for (p, v) in std::mem::take(&mut c.edits) {
                t.set(&p, v).unwrap();
            }
            let root = (*t.view).clone();
            let mut c = cx(&root);
            let empty = (1..=POCKETS).rev().find(|n| pockets.held(&c, *n).is_none()).unwrap_or(POCKETS);
            let (rope, axe) = (fresh(&c, me, kind, &items()["rope"]), fresh(&c, me, kind, &items()["goldenaxe"]));
            pockets.change(&mut c, |m| {
                m.shift_remove("1");
                m.insert("3".into(), axe);
                m.insert(empty.to_string(), rope.clone());
            });
            if let Some((_, s)) = chests(&c).into_iter().find(|s| !s.1.picky) {
                s.change(&mut c, |m| {
                    m.shift_remove("1");
                    m.insert("9".into(), rope);
                });
            }
            let path = format!("{me}/data/builder/recipes");
            if let Some(v) = c.get(&path) {
                c.edits.push((path.clone(), learned(v, &["icebox", "cookpot"]).unwrap()));
            }
            for (p, v) in std::mem::take(&mut c.edits) {
                t.set(&p, v).unwrap();
            }
            let out = encode(&d.layers, &d.content).unwrap();
            let back = decode_with(&out, &Options::for_path(&f));
            let (Content::Tree(a), Content::Tree(b)) = (&d.content, &back.content) else { panic!("{f:?}") };
            assert!(a.agrees_with(b), "{f:?}");
            println!("{f:?} {} -> {}", raw.len(), out.len());
            if let Ok(o) = std::env::var("DONT_STARVE_OUT") {
                std::fs::write(std::path::Path::new(&o).join(f.file_name().unwrap()), out).unwrap();
            }
        }
    }
}
