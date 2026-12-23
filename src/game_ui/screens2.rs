//! Screens for Green Hell, RE Engine game slots, Hogwarts Legacy, Ren'Py, Europa
//! Universalis IV and Crusader Kings II. As elsewhere, values are found by name and
//! simply left out when a save doesn't have them.

use crate::i18n::{tr, tr_any, trf};
use crate::widgets::{ListBox, ScrollLock};
use super::{columns, crafting, fact, fmt_num, hero, panel, quick_action, tabs, words, Game, GameCtx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

/// Pointers (at most `limit`, depth-first, in file order) of objects that have `key`.
pub fn objects_with(root: &Value, key: &str, limit: usize) -> Vec<String> {
    fn walk(v: &Value, p: &mut String, key: &str, out: &mut Vec<String>, limit: usize, depth: usize) {
        if out.len() >= limit || depth > 24 {
            return;
        }
        match v {
            Value::Object(m) => {
                if m.contains_key(key) {
                    out.push(p.clone());
                }
                for (k, x) in m {
                    if matches!(x, Value::Object(_) | Value::Array(_)) {
                        let n = p.len();
                        p.push('/');
                        p.push_str(&pointer_escape(k));
                        walk(x, p, key, out, limit, depth + 1);
                        p.truncate(n);
                    }
                }
            }
            Value::Array(a) => {
                for (i, x) in a.iter().enumerate() {
                    if matches!(x, Value::Object(_) | Value::Array(_)) {
                        let n = p.len();
                        p.push('/');
                        p.push_str(&i.to_string());
                        walk(x, p, key, out, limit, depth + 1);
                        p.truncate(n);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(root, &mut String::new(), key, &mut out, limit, 0);
    out
}

/// A filter box remembered under `id`; returns the lowercase query.
pub(super) fn filter_box(ui: &mut Ui, id: &str, hint: &str) -> String {
    let sid = egui::Id::new(("screen_filter", id));
    let mut q = ui.data(|d| d.get_temp::<String>(sid)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(tr("Filter:"));
        ui.add(egui::TextEdit::singleline(&mut q).hint_text(hint).desired_width(220.0));
    });
    ui.data_mut(|d| d.insert_temp(sid, q.clone()));
    q.to_lowercase()
}

/// Label + editor rows for the given (label, pointer) pairs, spread over columns.
pub(super) fn value_rows(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)]) {
    super::fit_rows(ui, cx, id, rows, 90.0, 84.0);
}

/// Every scalar (non-object) value of an object as (label, pointer) rows.
fn scalar_rows(cx: &GameCtx, base: &str, keep: impl Fn(&str, &Value) -> bool) -> Vec<(String, String)> {
    match cx.get(base) {
        Some(Value::Object(m)) => m
            .iter()
            .filter(|(k, v)| !matches!(v, Value::Object(_) | Value::Array(_)) && keep(k, v))
            .map(|(k, _)| (words(k), join(base, k)))
            .collect(),
        _ => vec![],
    }
}

// ------------------------------------------------------------------ Green Hell

/// The message of a Green Hell save that holds `key` (the save is a run of messages).
fn gh_part(root: &Value, key: &str) -> Option<String> {
    root.as_array()?.iter().position(|m| m.get(key).is_some()).map(|i| format!("/{i}"))
}

pub fn is_green_hell(root: &Value) -> bool {
    gh_part(root, "PCM_HP").is_some()
}

pub fn green_hell(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 150, 70);
    let Some(body) = gh_part(cx.root, "PCM_HP") else { return };
    let world = gh_part(cx.root, "Day").unwrap_or_else(|| body.clone());
    let day = cx.int(&format!("{world}/Day")).unwrap_or(0);
    let month = cx.int(&format!("{world}/Month")).unwrap_or(0);
    let year = cx.int(&format!("{world}/Year")).unwrap_or(0);
    let hour = cx.int(&format!("{body}/Hour"));
    let played = cx.num(&format!("{body}/StatPlayTime")).unwrap_or(0.0);
    let mut sub = vec![];
    if year > 0 {
        sub.push(format!("{day}/{month}/{year}{}", hour.map(|h| format!(", {h}:00")).unwrap_or_default())); // i18n-ok
    }
    if played > 0.0 {
        sub.push(trf("{0} hours played", &[&format!("{:.1}", played / 3600.0)]));
    }
    hero(ui, accent, "Green Hell", &sub.join("  \u{00B7}  "), |ui| {
        if let Some(d) = cx.int(&format!("{world}/StatDaysSurvived")) {
            fact(ui, "Days survived", &d.to_string(), accent);
        }
        cx.tile(ui, "Sanity", &format!("{world}/Sanity"), accent);
    });
    panel(ui, "Condition", |ui| {
        let rows = [
            ("Health", "PCM_HP", Color32::from_rgb(200, 60, 60)),
            ("Energy", "PCM_Energy", Color32::from_rgb(220, 180, 50)),
            ("Hydration", "PCM_Hydration", Color32::from_rgb(60, 140, 220)),
            ("Carbohydrates", "PCM_NutritionCarbo", Color32::from_rgb(120, 190, 80)),
            ("Fat", "PCM_NutritionFat", Color32::from_rgb(230, 200, 90)),
            ("Proteins", "PCM_NutritionProteins", Color32::from_rgb(200, 110, 80)),
            ("Dirtiness", "PCM_Dirtiness", Color32::from_rgb(140, 110, 80)),
        ];
        for (name, key, color) in rows {
            // cap: the game keeps these 0 to 100 (note below the list)
            cx.capped_attribute(ui, name, &format!("{body}/{key}"), 100.0, color);
        }
        ui.weak(tr("Each runs 0\u{2013}100 on normal settings. Low nutrition shrinks the most health you can have."));
    });
    let skills: Vec<(String, String)> = match cx.get(&body) {
        Some(Value::Object(m)) => m
            .keys()
            .filter_map(|k| k.strip_prefix("Skill").and_then(|s| s.strip_suffix("Skill")).map(|s| (words(s), join(&body, k))))
            .collect(),
        _ => vec![],
    };
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            columns(ui, 300.0, skills.len(), |ui, i| {
                let (name, p) = &skills[i];
                // cap: skills run 0 to 100 (note below the list)
                cx.capped_attribute(ui, name, p, 100.0, accent);
            });
            ui.weak(tr("Skills run 0\u{2013}100."));
        });
    }
    panel(ui, "Statistics", |ui| {
        let mut rows = scalar_rows(cx, &world, |k, _| k.starts_with("Stat"));
        rows.extend(scalar_rows(cx, &body, |k, _| k.starts_with("Stat")));
        for r in &mut rows {
            r.0 = r.0.trim_start_matches("Stat ").to_string();
        }
        value_rows(ui, cx, "gh_stats", &rows);
    });
    ui.weak(tr("Items, constructions and quests are in the Values tab."));
}

// ------------------------------------------------------------------ RE Engine game slots

/// An RE Engine save with a player inventory or character health (Resident Evil
/// Requiem and other recent RE Engine games).
pub fn is_re_slot(root: &Value) -> bool {
    !objects_with(root, "_InventoryData", 1).is_empty() || !objects_with(root, "_CurrentMaxHP", 1).is_empty()
}

pub fn re_slot(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(160, 40, 40);
    let info = objects_with(cx.root, "_SaveCount", 1).pop();
    let mut sub = vec![];
    if let Some(i) = &info {
        if let Some(n) = cx.int(&format!("{i}/_SaveCount")) {
            sub.push(trf("saved {0} times", &[&n]));
        }
        if cx.flag(&format!("{i}/_IsNewGamePlus")) {
            sub.push(tr("New Game+").into());
        }
    }
    hero(ui, accent, "Game slot", &sub.join("  \u{00B7}  "), |ui| {
        if let Some(i) = &info {
            cx.tile(ui, "Save count", &format!("{i}/_SaveCount"), accent);
        }
    });
    // Characters with health: the first is normally the player.
    let hp: Vec<String> = objects_with(cx.root, "_CurrentMaxHP", 12);
    if !hp.is_empty() {
        panel(ui, "Health", |ui| {
            // In columns where the window is wide, each with its own heading.
            super::row_columns(ui, 420.0, hp.len(), |ui, range, col| {
                egui::Grid::new(("re_hp", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Character"));
                    ui.strong(tr("Health"));
                    ui.strong(tr("Most health"));
                    ui.end_row();
                    for n in range {
                        let p = &hp[n];
                        ui.label(if n == 0 { tr("Player").to_string() } else { trf("Character {0}", &[&(n + 1)]) });
                        cx.cell(ui, &format!("{p}/_CurrentHP"), 100.0);
                        cx.cell(ui, &format!("{p}/_CurrentMaxHP"), 100.0);
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("Enemies kept in the save show here too; the player is usually first."));
        });
    }
    for inv_base in objects_with(cx.root, "_InventoryData", 4) {
        let p = format!("{inv_base}/_InventoryData");
        let boards = cx.get(&p).and_then(Value::as_array).map_or(0, Vec::len);
        if boards == 0 {
            continue;
        }
        let names: Vec<String> = (0..boards)
            .map(|i| cx.text(&format!("{p}/{i}/_BoardTypeName")).or_else(|| cx.text(&format!("{p}/{i}/_UserName"))).map(|s| words(&s)).unwrap_or_else(|| trf("Board {0}", &[&(i + 1)])))
            .collect();
        panel(ui, "Inventory", |ui| {
            let t = tabs(ui, &format!("re_inv{inv_base}"), &names);
            let b = format!("{p}/{t}");
            ui.horizontal(|ui| {
                if cx.get(&format!("{b}/_Moneys")).is_some_and(|m| m.as_i64() != Some(-1)) {
                    cx.label(ui, "Money", &format!("{b}/_Moneys"));
                    cx.editor(ui, &format!("{b}/_Moneys"), 110.0);
                }
            });
            for list in ["_PanelItems", "_Items", "_ArchiveItems"] {
                let lp = format!("{b}/{list}");
                let n = cx.get(&lp).and_then(Value::as_array).map_or(0, Vec::len);
                if n == 0 {
                    continue;
                }
                ui.label(RichText::new(match list {
                    "_ArchiveItems" => tr("Files and key items"),
                    _ => tr("Items"),
                }).strong());
                egui::Grid::new(("re_items", &lp)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Item"));
                    ui.strong(tr("Count"));
                    ui.strong(tr("Held inside"));
                    ui.end_row();
                    for i in 0..n {
                        let ip = format!("{lp}/{i}");
                        let id = cx.int(&format!("{ip}/_ItemIDHash")).unwrap_or(0);
                        if id == 0 {
                            continue;
                        }
                        ui.label(crate::fmt::re_requiem::name(id as u32).map_or_else(|| format!("#{id:08x}"), str::to_string));
                        cx.cell(ui, &format!("{ip}/_Stock"), 80.0);
                        // Ammunition in a weapon, or a pouch's contents.
                        let inner = format!("{ip}/_StorageItems/0/_AmountSaveData/_Stock");
                        if cx.get(&inner).is_some() {
                            cx.cell(ui, &inner, 80.0);
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            }
        });
    }
    ui.weak(tr("Everything else is in the Values tab."));
}

// ------------------------------------------------------------------ Hogwarts Legacy

pub fn is_hogwarts(root: &Value) -> bool {
    root.pointer("/CharacterSaveGameInfo/CharacterHouse").is_some()
}

pub fn hogwarts(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = match cx.text("/CharacterSaveGameInfo/CharacterHouse").as_deref() {
        Some("Gryffindor") => Color32::from_rgb(170, 40, 40),
        Some("Slytherin") => Color32::from_rgb(40, 120, 70),
        Some("Ravenclaw") => Color32::from_rgb(50, 80, 170),
        Some("Hufflepuff") => Color32::from_rgb(210, 170, 40),
        _ => Color32::from_rgb(120, 90, 160),
    };
    let c = "/CharacterSaveGameInfo";
    let name = cx.text(&format!("{c}/CharacterName")).unwrap_or_else(|| tr("Student").into());
    let mut sub = vec![];
    if let Some(h) = cx.text(&format!("{c}/CharacterHouse")) {
        sub.push(h);
    }
    if let Some(m) = cx.text("/DirectoryEntry/CurrentMap") {
        sub.push(words(m.trim_start_matches("RegionName")));
    }
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Level (load screen)", &format!("{c}/CharacterLevel"), accent);
        cx.tile(ui, "Difficulty", &format!("{c}/CharacterGameDifficulty"), accent);
    });
    if let Some(q) = cx.text("/DirectoryEntry/CurrentAction") {
        ui.label(RichText::new(trf("Current quest: {0}", &[&words(q.trim_end_matches("_QuestTitle"))])).weak());
    }
    panel(ui, "Character", |ui| {
        value_rows(ui, cx, "hl_c", &[
            ("Name".into(), format!("{c}/CharacterName")),
            ("House".into(), format!("{c}/CharacterHouse")),
            ("Voice".into(), format!("{c}/CharacterVoice")),
            ("Pronouns".into(), format!("{c}/CharacterPronoun")),
            ("Intro finished".into(), "/bCompletedIntro".into()),
        ]);
        ui.weak(tr("Level and difficulty here are what the load screen shows. Gold, experience, talent points and the inventory are kept in the game's compressed database inside this save, which can't be edited yet."));
    });
}

// ------------------------------------------------------------------ Ren'Py

const RENPY_PERSISTENT: &str = "Ren'Py persistent data";

pub fn is_renpy(kind: &str, root: &Value) -> bool {
    (kind == "Ren'Py save" || kind == RENPY_PERSISTENT) && root.get("Variables").is_some_and(Value::is_object)
}

/// The plain values of a story game's variables, as (label, pointer).
#[derive(Default)]
pub(super) struct StoryVars {
    pub numbers: Vec<(String, String)>,
    pub flags: Vec<(String, String)>,
    texts: Vec<(String, String)>,
    /// Lists that hold plain values, each with its own rows.
    pub lists: Vec<(String, Vec<(String, String)>)>,
    seen: usize,
}

impl StoryVars {
    /// Values inside objects (`mc.money`) count as variables; lists keep their entries together.
    pub fn collect(&mut self, label: String, ptr: String, v: &Value, depth: usize) {
        if self.seen > 5000 {
            return;
        }
        self.seen += 1;
        match v {
            Value::Object(m) if depth < 3 => {
                for (k, c) in m.iter().filter(|(k, _)| !k.starts_with("__")) {
                    self.collect(format!("{label}.{k}"), join(&ptr, k), c, depth + 1);
                }
            }
            Value::Array(a) if depth < 3 => {
                self.list(label, |inner| {
                    for (i, c) in a.iter().enumerate() {
                        inner.collect(format!("{}", i + 1), format!("{ptr}/{i}"), c, depth + 1);
                    }
                });
            }
            Value::Number(_) => self.numbers.push((label, ptr)),
            Value::Bool(_) => self.flags.push((label, ptr)),
            Value::String(s) if !s.starts_with('<') => self.texts.push((label, ptr)),
            _ => {}
        }
    }

    /// A list called `label`, with the entries `add` puts in, labelled by their place.
    pub fn list(&mut self, label: String, add: impl FnOnce(&mut StoryVars)) {
        let mut inner = StoryVars { seen: self.seen, ..StoryVars::default() };
        add(&mut inner);
        self.seen = inner.seen;
        let mut rows: Vec<(String, String)> = [inner.numbers, inner.flags, inner.texts].concat();
        rows.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
        if !rows.is_empty() {
            self.lists.push((label.clone(), rows));
        }
        self.lists.extend(inner.lists.into_iter().map(|(l, r)| (format!("{label}[{l}]"), r)));
    }
}

/// Whether a flag's name says it opens something in the game's extras.
fn is_unlock(name: &str) -> bool {
    let n = name.to_lowercase();
    // "gallery_locked" and the like mean the opposite.
    if n.contains("lock") && !n.contains("unlock") {
        return false;
    }
    // Whole words: "pending" and "friend" aren't endings.
    n.contains("unlock") || n.split(['_', '.', ' ']).any(|w| matches!(w, "cg" | "end") || ["gallery", "ending", "achiev", "trophy"].iter().any(|s| w.starts_with(s)))
}

pub fn renpy(ui: &mut Ui, cx: &mut GameCtx) {
    let shared = cx.tree.is_some_and(|t| t.kind_name == RENPY_PERSISTENT);
    let version = cx.text("/Ren'Py internals/_version").unwrap_or_default();
    let mut all = StoryVars::default();
    if let Some(Value::Object(m)) = cx.get("/Variables") {
        for (k, v) in m {
            all.collect(k.clone(), join("/Variables", k), v, 0);
        }
    }
    let mut sub = vec![];
    if shared {
        let seen = |k: &str| cx.get(&format!("/Ren'Py internals/{k}")).map_or(0, |v| v.as_object().map_or_else(|| v.as_array().map_or(0, Vec::len), |m| m.len()));
        let lines = seen("_seen_ever");
        if lines > 0 {
            sub.push(trf("{0} lines and scenes seen", &[&fmt_num(lines as f64)]));
        }
    } else if !version.is_empty() {
        sub.push(trf("saved with game version {0}", &[&version]));
    }
    story_panels(ui, cx, &all, if shared { tr("Unlocks and settings") } else { tr("Story variables") }, sub, shared.then(Vec::new));
}

/// A story game's variables: money and the like up front, then a list for each kind of value.
/// `unlocks` are the flags that open extras, for the file every save shares; those named after
/// an ending or the gallery count too.
pub(super) fn story_panels(ui: &mut Ui, cx: &mut GameCtx, all: &StoryVars, title: &str, more: Vec<String>, unlocks: Option<Vec<String>>) {
    let accent = Color32::from_rgb(200, 90, 140);
    let sub = [vec![trf("{0} numbers", &[&all.numbers.len()]), trf("{0} flags", &[&all.flags.len()])], more].concat();
    hero(ui, accent, title, &sub.join("  \u{00B7}  "), |ui| {
        // Money and the like, if the game calls them something common.
        for (k, p) in &all.numbers {
            let l = k.to_lowercase();
            if ["money", "gold", "cash", "coins", "credits", "affection", "love", "points"].iter().any(|w| l == *w || l.ends_with(&format!("_{w}")) || l.ends_with(&format!(".{w}"))) {
                cx.tile(ui, &words(k), p, accent);
            }
        }
    });
    let shared = unlocks.is_some();
    if let Some(known) = unlocks {
        let opens = |k: &str, p: &String| is_unlock(k) || known.contains(p);
        let off: Vec<&String> = all.flags.iter().filter(|(k, p)| opens(k, p) && !cx.flag(p) && cx.can_edit(p)).map(|(_, p)| p).collect();
        let tip = tr("Turns on every flag here that is named after an ending, a gallery picture or an achievement.");
        if all.flags.iter().any(|(k, p)| opens(k, p)) && quick_action(ui, tr("Unlock gallery and endings"), tip, !off.is_empty(), tr("They are all on already.")) {
            for p in off {
                cx.set(p, Value::Bool(true));
            }
        }
    }
    let mut body = |ui: &mut Ui| {
        let q = filter_box(ui, "renpy", tr("e.g. money, love, day"));
        let keep = |k: &str| q.is_empty() || k.to_lowercase().contains(&q);
        panel(ui, "Numbers", |ui| {
            let rows: Vec<(String, String)> = all.numbers.iter().filter(|r| keep(&r.0)).cloned().collect();
            if rows.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_num", 360.0, |ui| value_rows(ui, cx, "renpy_n", &rows));
        });
        panel(ui, "Flags", |ui| {
            let shown: Vec<&(String, String)> = all.flags.iter().filter(|r| keep(&r.0)).collect();
            if shown.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_flags", 260.0, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (k, p) in shown {
                        cx.chip(ui, k, p, accent);
                    }
                });
            });
        });
        panel(ui, "Text", |ui| {
            let rows: Vec<(String, String)> = all.texts.iter().filter(|r| keep(&r.0)).cloned().collect();
            if rows.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_txt", 220.0, |ui| value_rows(ui, cx, "renpy_t", &rows));
        });
        if all.lists.is_empty() {
            return;
        }
        panel(ui, "Lists", |ui| {
            let shown: Vec<_> = all.lists.iter().filter(|l| keep(&l.0)).collect();
            if shown.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, "story_lists", 420.0, |ui| {
                for (name, rows) in shown {
                    egui::CollapsingHeader::new(format!("{name} ({})", rows.len())).id_salt(("renpy_list", name)).show(ui, |ui| { // i18n-ok: the game's own name
                        value_rows(ui, cx, name, rows);
                    });
                }
            });
        });
    };
    if shared {
        body(ui);
        ui.weak(tr("This file is shared by every save of the game."));
    } else {
        story_guard(ui, body);
        ui.weak(tr("These are the game's own variable names; values inside characters or other objects are shown as name.value. Each save keeps its own copy."));
    }
}

// ------------------------------------------------------------------ EU4 / CK2

const EU4_TILES: [(&str, &str); 10] = [
    ("Treasury", "treasury"),
    ("Manpower", "manpower"),
    ("Sailors", "sailors"),
    ("Prestige", "prestige"),
    ("Stability", "stability"),
    ("Legitimacy", "legitimacy"),
    ("Army tradition", "army_tradition"),
    ("Navy tradition", "navy_tradition"),
    ("Corruption", "corruption"),
    ("Inflation", "inflation"),
];

pub fn eu4(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(150, 110, 60);
    let tag = cx.text("/player").unwrap_or_default();
    let c = join("/countries", &tag);
    let date = cx.text("/date").unwrap_or_default();
    let name = cx.text(&format!("{c}/name")).or_else(|| cx.text("/displayed_country_name")).filter(|n| !n.is_empty()).unwrap_or_else(|| tag.clone());
    let tag = if name == tag { String::new() } else { format!("{tag}  \u{00B7}  ") };
    hero(ui, accent, &name, &format!("{date}  \u{00B7}  {tag}Europa Universalis IV"), |ui| {
        for (label, k) in EU4_TILES {
            cx.tile(ui, label, &join(&c, k), accent);
        }
    });
    // Monarch power: "powers = { adm dip mil }".
    let pw = format!("{c}/powers");
    if cx.get(&pw).and_then(Value::as_array).is_some_and(|a| a.len() >= 3) {
        panel(ui, "Monarch power", |ui| {
            // Side by side where there is room, one under the other on a phone.
            let names = ["Administrative", "Diplomatic", "Military"];
            columns(ui, 260.0, names.len(), |ui, i| {
                cx.row_fixed(ui, names[i], &format!("{pw}/{i}"), 110.0, 80.0);
            });
        });
    }
    super::paradox::eu4_realm(ui, cx, &c);
    panel(ui, "Country", |ui| {
        if cx.get(&c).is_none() {
            ui.weak(tr("The player's country isn't in this save."));
            return;
        }
        let q = filter_box(ui, "eu4", tr("e.g. mercantilism"));
        // Codes without a known name (compressed ironman saves) stay in Advanced.
        let rows = scalar_rows(cx, &c, |k, v| v.is_number() && !k.starts_with("0x") && (q.is_empty() || k.contains(&q)));
        egui::ScrollArea::vertical().show_list(ui, "eu4_c", 360.0, |ui| value_rows(ui, cx, "eu4_rows", &rows));
    });
    ui.weak(tr("Stability runs \u{2212}3 to 3; prestige and legitimacy up to 100. Ironman saves are edited in place and stay ironman; the game may stop awarding achievements for an edited campaign."));
}

pub fn ck2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(140, 50, 60);
    let id = cx.int("/player/id").unwrap_or(0);
    let ch = format!("/character/{id}");
    let date = cx.text("/date").unwrap_or_default();
    let name = cx.text(&format!("{ch}/bn")).or_else(|| cx.text(&format!("{ch}/birth_name"))).unwrap_or_else(|| trf("Character {0}", &[&id]));
    hero(ui, accent, &name, &format!("{date}  \u{00B7}  Crusader Kings II"), |ui| {
        for (label, ks) in [("Wealth", ["wealth", "wea"]), ("Prestige", ["prestige", "prs"]), ("Piety", ["piety", "piety"])] {
            if let Some(k) = ks.iter().find(|k| cx.get(&join(&ch, k)).is_some()) {
                cx.tile(ui, label, &join(&ch, k), accent);
            }
        }
    });
    panel(ui, "Ruler", |ui| {
        if cx.get(&ch).is_none() {
            ui.weak(tr("The player's character isn't in this save."));
            return;
        }
        let rows = scalar_rows(cx, &ch, |_, v| v.is_number() || v.is_string());
        value_rows(ui, cx, "ck2_rows", &rows);
        if let Some(Value::Array(a)) = cx.get(&format!("{ch}/att")) {
            let n = a.len().min(5);
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Attributes")).strong());
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Diplomacy", "Martial", "Stewardship", "Intrigue", "Learning"].iter().take(n).enumerate() {
                    cx.label(ui, label, &format!("{ch}/att/{i}"));
                    cx.editor(ui, &format!("{ch}/att/{i}"), 60.0);
                    ui.add_space(8.0);
                }
            });
        }
    });
}

// ------------------------------------------------------------------ Mass Effect 2 / 3

pub fn mass_effect(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 60, 50);
    let first = cx.text("/Shepard/First name").filter(|s| !s.is_empty()).unwrap_or_else(|| "Shepard".into());
    let class = cx.text("/Shepard/Class").unwrap_or_default();
    let game = cx.text("/Save/Game").unwrap_or_default();
    let played = cx.num("/Save/Seconds played").unwrap_or(0.0);
    let mut sub = vec![];
    if !class.is_empty() {
        sub.push(words(class.trim_end_matches("NonCombat")));
    }
    if let Some(o) = cx.text("/Shepard/Origin") {
        sub.push(o);
    }
    if let Some(r) = cx.text("/Shepard/Reputation") {
        sub.push(r);
    }
    sub.push(trf("{0} hours", &[&format!("{:.1}", played / 3600.0)]));
    sub.push(game);
    hero(ui, accent, &format!("{first} Shepard"), &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Level", "/Shepard/Level", accent);
        cx.tile(ui, "Experience", "/Shepard/Experience", accent);
        cx.tile(ui, "Talent points", "/Shepard/Talent points", accent);
        cx.tile(ui, "Difficulty", "/Save/Difficulty", accent);
        cx.tile(ui, "Origin", "/Shepard/Origin", accent);
        cx.tile(ui, "Reputation", "/Shepard/Reputation", accent);
        cx.tile(ui, "Paragon", "/Shepard/Paragon", accent);
        cx.tile(ui, "Renegade", "/Shepard/Renegade", accent);
        cx.tile(ui, "Reputation points", "/Shepard/Reputation points", accent);
    });
    panel(ui, "Resources", |ui| {
        let rows: Vec<(String, String)> = match cx.get("/Resources") {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join("/Resources", k))).collect(),
            _ => vec![],
        };
        value_rows(ui, cx, "me_res", &rows);
        if cx.get("/Resources/Omni-gel").is_none() {
            ui.weak(tr("Element zero, iridium, palladium and platinum are Mass Effect 2's minerals; Mass Effect 3 keeps them at 0."));
        }
    });
    power_list(ui, cx, "/Powers", "me_pow", accent);
    power_upgrades(ui, cx, "", "me_upg");
    let weapons: Vec<String> = match cx.get("/Weapons") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !weapons.is_empty() {
        panel(ui, "Weapons", |ui| {
            let rows: Vec<(String, String)> = weapons.iter().map(|w| (words(w), format!("{}/Spare ammo", join("/Weapons", w)))).collect();
            value_rows(ui, cx, "me_w", &rows);
            ui.weak(tr("Spare ammo for each weapon Shepard carries."));
        });
    }
    let parts: Vec<String> = match cx.get("/Items") {
        Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.as_object().is_some_and(|o| !o.is_empty())).map(|(k, _)| k.clone()).collect(),
        _ => vec![],
    };
    if !parts.is_empty() {
        panel(ui, "Inventory", |ui| {
            let t = tabs(ui, "me_items", &parts);
            let base = join("/Items", &parts[t]);
            let q = filter_box(ui, "me_items_q", tr("Type to filter…"));
            let rows: Vec<(String, String)> = match cx.get(&base) {
                Some(Value::Object(m)) => m.keys().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&base, k))).collect(),
                _ => vec![],
            };
            egui::ScrollArea::vertical().show_list(ui, "me_items_s", 380.0, |ui| value_rows(ui, cx, &format!("me_it{t}"), &rows));
            ui.weak(tr("Each item's level (I\u{2013}X). Items without a name are upgrades and ammo, shown by the game's item number."));
        });
    }
    let squad: Vec<String> = match cx.get("/Squad") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !squad.is_empty() {
        panel(ui, "Squad", |ui| {
            let t = tabs(ui, "me_squad", &squad);
            let base = join("/Squad", &squad[t]);
            ui.horizontal_wrapped(|ui| {
                for (label, k) in [("Level", "Level"), ("Talent points", "Talent points"), ("Grenades", "Grenades")] {
                    let p = join(&base, k);
                    if cx.get(&p).is_some() {
                        cx.label(ui, label, &p);
                        cx.editor(ui, &p, 70.0);
                        ui.add_space(10.0);
                    }
                }
            });
            power_list(ui, cx, &format!("{base}/Powers"), &format!("me_sq{t}"), accent);
            power_upgrades(ui, cx, &base, &format!("me_squ{t}"));
            power_list(ui, cx, &format!("{base}/Talents"), &format!("me_sqt{t}"), accent);
        });
    }
    ui.weak(tr("Power ranks run 0\u{2013}4 in Mass Effect 2 and 0\u{2013}6 in Mass Effect 3 and up to 12 in Mass Effect 1; an evolved power shows up as its own entry."));
    story(ui, cx, accent);
}

/// Mass Effect 2 and 3 story flags (loyalty, romance, who lived, imported choices) and the
/// numbers beside them, by section.
pub(super) fn story(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    let flags = keys_of(cx, "/Story flags");
    let numbers = keys_of(cx, "/Story numbers");
    if flags.is_empty() && numbers.is_empty() {
        return;
    }
    panel(ui, "Story", |ui| story_guard(ui, |ui| {
        let q = filter_box(ui, "me_story", tr("loyal, romance, dead\u{2026}"));
        let mut sections = flags.clone();
        for n in &numbers {
            if !sections.contains(n) {
                sections.push(n.clone());
            }
        }
        for sec in &sections {
            let fb = join("/Story flags", sec);
            let nb = join("/Story numbers", sec);
            let hit = |k: &String| q.is_empty() || k.to_lowercase().contains(&q) || sec.to_lowercase().contains(&q);
            let f: Vec<String> = keys_of(cx, &fb).into_iter().filter(hit).collect();
            let n: Vec<String> = keys_of(cx, &nb).into_iter().filter(hit).collect();
            if f.is_empty() && n.is_empty() {
                continue;
            }
            let on = f.iter().filter(|k| cx.flag(&join(&fb, k))).count();
            let title = if f.is_empty() { sec.clone() } else { trf("{0}  ({1} of {2} on)", &[&sec, &on, &f.len()]) };
            egui::CollapsingHeader::new(title).id_salt(("me_story", sec)).open(if q.is_empty() { None } else { Some(true) }).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for k in &f {
                        cx.chip(ui, k, &join(&fb, k), accent);
                    }
                });
                if !n.is_empty() {
                    let rows: Vec<(String, String)> = n.iter().map(|k| (k.clone(), join(&nb, k))).collect();
                    value_rows(ui, cx, &format!("me_story_{sec}"), &rows);
                }
            });
        }
        ui.weak(tr("Click a flag to turn it on or off. These are the game's own story records: changing one doesn't replay the scene behind it, and flags that contradict each other (alive and dead, two romances) can confuse later scenes, so change few at a time and keep the backup."));
    }));
}

/// Mass Effect 3: which of the two upgrades a power has at ranks 4, 5 and 6, for the powers
/// that have reached rank 4.
fn power_upgrades(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str) {
    let all = format!("{base}/Power upgrades");
    let powers: Vec<(String, f64)> = keys_of(cx, &all)
        .into_iter()
        .filter_map(|k| {
            let rank = cx.get(&join(&format!("{base}/Powers"), &k))?.as_f64()?;
            (rank >= 4.0).then_some((k, rank))
        })
        .collect();
    if powers.is_empty() {
        return;
    }
    ui.push_id(id, |ui| {
        panel(ui, "Power upgrades", |ui| {
            egui::ScrollArea::horizontal().id_salt("table").show_wide(ui, |ui| {
                egui::Grid::new("upgrades").striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Power"));
                    for n in 4..=6 {
                        ui.strong(trf("Rank {0}", &[&n]));
                    }
                    ui.end_row();
                    for (k, rank) in &powers {
                        ui.label(words(k));
                        for n in 4..=6 {
                            let p = format!("{}/Rank {n}", join(&all, k));
                            if *rank >= f64::from(n) && cx.get(&p).is_some() {
                                cx.compact(ui, &p, 150.0);
                            } else {
                                ui.weak("\u{2013}");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("A power gains one of two upgrades at ranks 4, 5 and 6. Pick one for every rank it has reached. The save only numbers them, so look at the power in the game to see which is which."));
        });
    });
}

fn power_list(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str, accent: Color32) {
    let names: Vec<String> = match cx.get(base) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => return,
    };
    if names.is_empty() {
        return;
    }
    let game = cx.text("/Save/Game").unwrap_or_default();
    let max = if game.contains("ME1") || game.contains("2008") {
        Some(12.0)
    } else if game.contains('3') {
        Some(6.0)
    } else if game.contains('2') {
        Some(4.0)
    } else {
        None
    };
    ui.push_id(id, |ui| {
        panel(ui, "Powers", |ui| {
            columns(ui, 320.0, names.len(), |ui, i| {
                match max {
                    // cap: power ranks: 12 in ME1, 4 in ME2, 6 in ME3
                    Some(m) => cx.capped_attribute(ui, &words(&names[i]), &join(base, &names[i]), m, accent),
                    None => cx.attribute_open(ui, &words(&names[i]), &join(base, &names[i])),
                }
            });
        });
    });
}

// ------------------------------------------------------------------ XCOM: Enemy Unknown / Within

pub fn xcom(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 120, 200);
    let hq = objects_with(cx.root, "m_iCash", 1).pop();
    let mut soldiers: Vec<(String, &'static str, &'static str)> = vec![];
    // A soldier can be stored twice (the barracks and the last squad): list each one once.
    let mut seen = std::collections::HashSet::new();
    for (s, c) in [("m_kSoldier", "m_kChar"), ("kSoldier", "kChar")] {
        for p in objects_with(cx.root, s, 400) {
            let sp = format!("{p}/{s}");
            let who: Vec<String> = ["strFirstName", "strLastName", "strNickName", "iXP", "iRank"]
                .iter()
                .map(|f| cx.get(&format!("{sp}/{f}")).map(|v| v.to_string()).unwrap_or_default())
                .collect();
            if who.iter().all(String::is_empty) || seen.insert(who) {
                soldiers.push((p, s, c));
            }
        }
    }
    let n = soldiers.len();
    hero(ui, accent, "XCOM", &if n == 1 { tr("1 soldier record").to_string() } else { trf("{0} soldier records", &[&n]) }, |ui| {
        if let Some(h) = &hq {
            cx.tile(ui, "Money (\u{00A7})", &format!("{h}/m_iCash"), accent);
        }
    });
    if !soldiers.is_empty() {
        panel(ui, "Soldiers", |ui| {
            let q = filter_box(ui, "xcom_sold", tr("name or class"));
            let stat = |base: &str, c: &str, i: usize| format!("{base}/{c}/aStats[{i}]");
            let area = egui::ScrollArea::both().show_list(ui, "xcom_s", 420.0, |ui| {
                egui::Grid::new("xcom_grid").num_columns(9).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    crate::widgets::header_row(ui, "xcom_s", ["Soldier", "Class", "Rank", "XP", "Kills", "HP", "Aim", "Mobility", "Willpower"].map(crate::i18n::tr_any));
                    // The living first, then the fallen.
                    let mut order: Vec<(bool, &(String, &str, &str))> =
                        soldiers.iter().map(|x| (cx.text(&format!("{}/m_strKIAReport", x.0)).is_some_and(|r| !r.is_empty()), x)).collect();
                    order.sort_by_key(|(kia, _)| *kia);
                    for (kia, (base, s, c)) in order {
                        let sp = format!("{base}/{s}");
                        let first = cx.text(&format!("{sp}/strFirstName")).unwrap_or_default();
                        let last = cx.text(&format!("{sp}/strLastName")).unwrap_or_default();
                        let nick = cx.text(&format!("{sp}/strNickName")).filter(|n| !n.is_empty()).map(|n| format!(" \u{201C}{n}\u{201D}")).unwrap_or_default();
                        let class = cx.text(&format!("{sp}/kClass/strName")).unwrap_or_default();
                        let name = format!("{first}{nick} {last}");
                        if !q.is_empty() && !name.to_lowercase().contains(&q) && !class.to_lowercase().contains(&q) {
                            continue;
                        }
                        ui.label(if kia { RichText::new(trf("{0} (KIA)", &[&name])).weak() } else { RichText::new(name) });
                        ui.label(class); // i18n-ok: a name or value from the save, or already translated
                        cx.compact(ui, &format!("{sp}/iRank"), 36.0);
                        cx.compact(ui, &format!("{sp}/iXP"), 64.0);
                        cx.compact(ui, &format!("{sp}/iNumKills"), 52.0);
                        for i in [0, 1, 3, 7] {
                            if cx.get(&stat(base, c, i)).is_some() {
                                cx.compact(ui, &stat(base, c, i), 56.0);
                            } else {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            crate::widgets::sticky_headers(ui, "xcom_s", area.inner_rect);
            ui.weak(tr("Rank 0 is Squaddie\u{2026} 7 is Colonel. Stats are the soldier's own, before armour and items."));
        });
    }
    xcom_base(ui, cx);
    let store = objects_with(cx.root, "m_arrItems", 1).pop();
    if let Some(sp) = store {
        let base = format!("{sp}/m_arrItems");
        let rows: Vec<(String, String)> = match cx.get(&base) {
            Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.as_i64().is_some_and(|n| n > 0)).map(|(k, _)| (k.clone(), join(&base, k))).collect(),
            _ => vec![],
        };
        panel(ui, "Storage", |ui| {
            value_rows(ui, cx, "xcom_store", &rows);
            ui.weak(tr("Items HQ holds, by the game's item number (only ones you have are listed). Elerium, alloys and Meld are among them; change one and check it in the game."));
        });
    }
}

/// Enemy Unknown's strategy side: the staff at HQ, the lab's current project and how much panic
/// each council country is in.
fn xcom_base(ui: &mut Ui, cx: &mut GameCtx) {
    let mut staff: Vec<(String, String)> = vec![];
    for (label, field) in [("Scientists", "m_iNumScientists"), ("Engineers", "m_iNumEngineers")] {
        staff.extend(objects_with(cx.root, field, 1).pop().map(|p| (label.to_string(), format!("{p}/{field}"))));
    }
    if !staff.is_empty() {
        panel(ui, "Staff", |ui| value_rows(ui, cx, "xcom_staff", &staff));
    }
    let mut countries: Vec<(String, String)> = objects_with(cx.root, "m_kTCountry", 200)
        .into_iter()
        .filter(|p| cx.get(&format!("{p}/m_kTCountry/bCouncilMember")) == Some(&Value::Bool(true)) && cx.int(&format!("{p}/m_iPanic")).is_some())
        .map(|p| (cx.text(&format!("{p}/m_kTCountry/strName")).unwrap_or_default(), format!("{p}/m_iPanic")))
        .collect();
    if countries.is_empty() {
        return;
    }
    super::sort_by_name(&mut countries);
    panel(ui, "Panic", |ui| {
        let worried = countries.iter().any(|(_, p)| cx.int(p).is_some_and(|n| n > 0));
        if ui.add_enabled(worried, egui::Button::new(tr("Calm every country"))).clicked() {
            for (_, p) in &countries {
                if cx.int(p).is_some_and(|n| n > 0) {
                    cx.set(p, Value::from(0));
                }
            }
        }
        value_rows(ui, cx, "xcom_panic", &countries);
        ui.weak(tr("0 is calm. A country that has left the council shows \u{2212}1 and stays out."));
    });
}

// ------------------------------------------------------------------ XCOM 2 / War of the Chosen

const XCOM2_RANKS: [&str; 9] = [crate::i18n::tx("Rookie"), crate::i18n::tx("Squaddie"), crate::i18n::tx("Corporal"), crate::i18n::tx("Sergeant"), crate::i18n::tx("Lieutenant"), crate::i18n::tx("Captain"), crate::i18n::tx("Major"), crate::i18n::tx("Colonel"), crate::i18n::tx("Brigadier")];

pub fn xcom2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 150, 210);
    let soldiers: Vec<String> = match cx.get("/Soldiers") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Soldiers", k)).collect(),
        _ => vec![],
    };
    let n = soldiers.len();
    let chimera = cx.get("/Edition").is_some();
    let (title, count) = if chimera {
        ("XCOM: Chimera Squad", if n == 1 { tr("1 agent").to_string() } else { trf("{0} agents", &[&n]) })
    } else {
        ("XCOM 2", if n == 1 { tr("1 soldier").to_string() } else { trf("{0} soldiers", &[&n]) })
    };
    hero(ui, accent, title, &count, |ui| {
        if chimera {
            return;
        }
        for (_, label) in crate::fmt::xcom2::RESOURCES {
            cx.tile(ui, label, &join("/Resources", label), accent);
        }
    });
    if !soldiers.is_empty() {
        let stats = ["HP", "Aim", "Mobility", "Will", "Hacking", "Defense", "Dodge", "Psi", "Armor", "Shield", "Sight"];
        let shown: Vec<&str> = stats.iter().copied().filter(|s| soldiers.iter().any(|b| cx.get(&format!("{b}/Stats/{s}")).is_some())).collect();
        panel(ui, if chimera { "Agents" } else { "Soldiers" }, |ui| {
            let q = filter_box(ui, "xcom2_sold", tr("name or class"));
            let area = egui::ScrollArea::both().show_list(ui, "xcom2_s", 460.0, |ui| {
                egui::Grid::new("xcom2_grid").num_columns(6 + shown.len()).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    crate::widgets::header_row(ui, "xcom2_s", [if chimera { "Agent" } else { "Soldier" }, "Class", "Rank", "Kills", "Missions", "Ability points"].into_iter().chain(shown.iter().map(|s| if *s == "Will" { "Willpower" } else { s })).map(crate::i18n::tr_any));
                    for b in &soldiers {
                        let first = cx.text(&format!("{b}/First name")).unwrap_or_default();
                        let last = cx.text(&format!("{b}/Last name")).unwrap_or_default();
                        let nick = cx.text(&format!("{b}/Nickname")).filter(|n| !n.is_empty()).map(|n| format!(" \u{201C}{n}\u{201D}")).unwrap_or_default();
                        let class = cx.text(&format!("{b}/Class")).unwrap_or_default();
                        let name = format!("{first}{nick} {last}");
                        if !q.is_empty() && !name.to_lowercase().contains(&q) && !class.to_lowercase().contains(&q) {
                            continue;
                        }
                        ui.label(name); // i18n-ok: a name or value from the save, or already translated
                        ui.label(words(&class));
                        let rank = format!("{b}/Rank");
                        ui.horizontal(|ui| {
                            cx.compact(ui, &rank, 36.0);
                            if let Some(r) = cx.int(&rank).filter(|_| !chimera).and_then(|r| XCOM2_RANKS.get(r as usize)) {
                                ui.weak(crate::i18n::tr_any(r));
                            }
                        });
                        for f in ["Kills", "Missions", "Ability points"] {
                            let p = format!("{b}/{f}");
                            if cx.get(&p).is_some() {
                                cx.compact(ui, &p, 44.0);
                            } else {
                                ui.label("");
                            }
                        }
                        for s in &shown {
                            let p = format!("{b}/Stats/{s}");
                            if cx.get(&p).is_some() {
                                cx.compact(ui, &p, 44.0);
                            } else {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            crate::widgets::sticky_headers(ui, "xcom2_s", area.inner_rect);
            ui.weak(tr("Rank 0 is Rookie \u{2026} 7 is Colonel (8 Brigadier with some classes). A stat sets the soldier's current, maximum and base value together, so a wounded soldier is healed to it. A blank cell is a value the game left at its default."));
        });
        xcom2_details(ui, cx, &soldiers, chimera);
    }
    let doom: Vec<(String, String)> = match cx.get("/Avatar Project") {
        Some(Value::Object(m)) => m.keys().map(|k| (if k == "Fortress" { tr("Fortress").to_string() } else { trf("Facility: {0}", &[&template_words(k.trim_start_matches("Facility "))]) }, join("/Avatar Project", k))).collect(),
        _ => vec![],
    };
    if !doom.is_empty() {
        panel(ui, "Avatar Project", |ui| {
            value_rows(ui, cx, "xcom2_doom", &doom);
            ui.weak(tr("The progress bar is the sum of these. Set them to 0 to push the project back."));
        });
    }
    let rows: Vec<(String, String)> = match cx.get("/Storage") {
        Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.as_i64().is_some_and(|n| n > 0)).map(|(k, _)| (template_words(k).replace("Advent", "ADVENT"), join("/Storage", k))).collect(),
        _ => vec![],
    };
    if !rows.is_empty() {
        panel(ui, "Storage", |ui| {
            value_rows(ui, cx, "xcom2_store", &rows);
            ui.weak(tr("What the Avenger has in storage."));
        });
    }
}

/// A game template name spaced out with its capitals kept: "SniperRifle_BM" is "Sniper Rifle BM",
/// "EpicPCSConditioning" is "Epic PCS Conditioning".
fn template_words(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &ch) in c.iter().enumerate() {
        if ch == '_' {
            out.push(' ');
            continue;
        }
        if i > 0 && ch.is_uppercase() {
            let prev = c[i - 1];
            let next_lower = c.get(i + 1).is_some_and(|n| n.is_lowercase());
            if prev.is_lowercase() || prev.is_ascii_digit() || (prev.is_uppercase() && next_lower) {
                out.push(' ');
            }
        }
        out.push(ch);
    }
    out
}

/// An inventory slot (`eInvSlot_` name) as the armory calls it.
fn xcom2_slot(slot: &str) -> String {
    let label = match slot {
        "PrimaryWeapon" => crate::i18n::tx("Primary weapon"),
        "SecondaryWeapon" => crate::i18n::tx("Secondary weapon"),
        "HeavyWeapon" => crate::i18n::tx("Heavy weapon"),
        "Armor" => crate::i18n::tx("Armor"),
        "Utility" => crate::i18n::tx("Utility"),
        "GrenadePocket" => crate::i18n::tx("Grenade pocket"),
        "AmmoPocket" => crate::i18n::tx("Ammo pocket"),
        "CombatSim" => crate::i18n::tx("Combat sim"),
        "Backpack" => crate::i18n::tx("Backpack"),
        other => return template_words(other),
    };
    crate::i18n::tr_any(label).to_string()
}

/// One soldier's ability tree (learned ones ticked) and what they carry. Both are read-only.
fn xcom2_details(ui: &mut Ui, cx: &mut GameCtx, soldiers: &[String], chimera: bool) {
    let names: Vec<String> = soldiers
        .iter()
        .map(|b| {
            let first = cx.text(&format!("{b}/First name")).unwrap_or_default();
            let last = cx.text(&format!("{b}/Last name")).unwrap_or_default();
            let class = cx.text(&format!("{b}/Class")).map(|c| words(&c)).unwrap_or_default();
            format!("{first} {last} \u{00B7} {class}")
        })
        .collect();
    // Two soldiers with the same name and class get their number, so each can be picked.
    let names: Vec<String> = names
        .iter()
        .zip(soldiers)
        .map(|(n, b)| if names.iter().filter(|m| *m == n).count() > 1 { format!("{n}  #{}", b.rsplit('/').next().unwrap_or_default().split(' ').next().unwrap_or_default()) } else { n.clone() })
        .collect();
    let sid = egui::Id::new("xcom2_detail_pick");
    // Start on the first soldier with an ability tree (rookies have none yet).
    let first = soldiers.iter().position(|b| cx.get(&format!("{b}/Abilities")).is_some()).unwrap_or(0);
    let mut pick = ui.data(|d| d.get_temp::<usize>(sid)).unwrap_or(first).min(soldiers.len() - 1);
    panel(ui, if chimera { "Agent details" } else { "Soldier details" }, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(if chimera { tr("Agent:") } else { tr("Soldier:") });
            if let Some(Value::String(n)) = crate::widgets::choice_editor_named(ui, "xcom2_detail", &names[pick], &names, 260.0, if chimera { tr("Agent") } else { tr("Soldier") }) {
                if let Some(i) = names.iter().position(|s| *s == n) {
                    pick = i;
                }
            }
        });
        let b = &soldiers[pick];
        if let Some(Value::Array(tree)) = cx.get(&format!("{b}/Abilities")).cloned() {
            ui.add_space(4.0);
            ui.strong(tr("Abilities"));
            egui::ScrollArea::horizontal().id_salt("xcom2_tree_s").show_wide(ui, |ui| egui::Grid::new("xcom2_tree").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (r, rank) in tree.iter().enumerate() {
                    // Tree row 0 is what a Squaddie learns.
                    // Row names as other screens' grids have them; the boxes greyed out are what says read-only.
                    ui.label(XCOM2_RANKS.get(r + 1).map(|n| crate::i18n::tr_any(n)).unwrap_or_default());
                    for a in rank.as_array().map(Vec::as_slice).unwrap_or_default() {
                        let mut learned = a["Learned"] == true;
                        let words = template_words(a["Ability"].as_str().unwrap_or_default());
                        match a["option"].as_str() {
                            // Abilities of the ranks the soldier has reached: tick to learn, untick to forget.
                            Some(label) => {
                                let key = crate::tree::esc(label);
                                let (group, on, off) = if learned { ("Forget ability", "Keep", "Forget") } else { ("Learn ability", "Learn", "Don't learn") };
                                let path = format!("{b}/{group}/{key}");
                                let now = cx.text(&path).unwrap_or_default();
                                let mut ticked = if learned { now != off } else { now == on };
                                if ui.checkbox(&mut ticked, words).changed() {
                                    let v = if ticked { on } else { off };
                                    cx.set(&path, Value::from(v));
                                }
                            }
                            // Ranks the soldier hasn't reached yet: shown, not changed.
                            None => {
                                ui.add_enabled(false, egui::Checkbox::new(&mut learned, words));
                            }
                        }
                    }
                    ui.end_row();
                }
            }));
            ui.weak(tr("Ticked abilities are learned. Tick one to teach it, untick to forget it (ranks the soldier has reached). Ranks above are shown only."));
        }
        if let Some(Value::Array(gear)) = cx.get(&format!("{b}/Equipment")).cloned() {
            ui.add_space(4.0);
            ui.strong(tr("Equipment"));
            egui::ScrollArea::horizontal().id_salt("xcom2_gear_s").show_wide(ui, |ui| egui::Grid::new("xcom2_gear").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for g in &gear {
                    ui.label(xcom2_slot(g["Slot"].as_str().unwrap_or_default()));
                    ui.label(template_words(g["Item"].as_str().unwrap_or_default())); // i18n-ok: a name from the save
                    match g["tier"].as_str() {
                        Some(label) => cx.cell(ui, &format!("{b}/Item tier/{}", crate::tree::esc(label)), 130.0),
                        None => {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            }));
        }
        if !chimera {
            ui.weak(tr("Weapons and armour with a drop-down can move to another tier. Change them in a save made at base, not during a mission. The soldier's class is shown only."));
        }
    });
    ui.data_mut(|d| d.insert_temp(sid, pick));
}

#[test]
fn template_words_keep_capitals() {
    assert_eq!(template_words("SniperRifle_BM"), "Sniper Rifle BM");
    assert_eq!(template_words("EpicPCSConditioning"), "Epic PCS Conditioning");
    assert_eq!(template_words("XPad"), "X Pad");
    assert_eq!(template_words("DeadEye"), "Dead Eye");
}

// ------------------------------------------------------------------ Civilization V

pub fn civ5(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 130, 180);
    let mut sub = vec![cx.int("/Game/Turn").map(|t| trf("Turn {0}", &[&t])).unwrap_or_default()];
    for k in ["Difficulty", "Speed", "Map size", "Map"] {
        if let Some(v) = cx.text(&format!("/Game/{k}")) {
            sub.push(crate::i18n::labelled(crate::i18n::tr_any(k), &v));
        }
    }
    let name = cx.text("/Game/Civilization").unwrap_or_default();
    let civs: Vec<String> = match cx.get("/Civilizations") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Civilizations", k)).collect(),
        _ => vec![],
    };
    let gold = civs.iter().any(|c| cx.get(&format!("{c}/Gold")).is_some());
    hero(ui, accent, &name, &format!("{}  \u{00B7}  Civilization V", sub.join("  \u{00B7}  ")), |ui| {
        if let Some(e) = cx.text("/Game/Current era") {
            fact(ui, "Era", &e, accent);
        }
        if let Some(m) = cx.text("/Game/Mode") {
            fact(ui, "Mode", crate::i18n::tr_any(&m), accent);
        }
        cx.tile(ui, "Last turn", "/Game/Last turn", accent);
    });
    if !civs.is_empty() {
        panel(ui, "Civilizations", |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("civ5_scroll").show_wide(ui, |ui| {
                egui::Grid::new("civ5_grid").num_columns(if gold { 3 } else { 2 }).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                    ui.strong(tr("Civilization"));
                    ui.strong(tr("Played by"));
                    if gold {
                        ui.strong(tr("Gold"));
                    }
                    ui.end_row();
                    for c in &civs {
                        ui.label(cx.text(&format!("{c}/Civilization")).unwrap_or_default());
                        ui.label(crate::i18n::tr_any(&cx.text(&format!("{c}/Played by")).unwrap_or_default()));
                        if gold {
                            let g = format!("{c}/Gold");
                            if cx.get(&g).is_some() {
                                cx.compact(ui, &g, 100.0);
                            } else {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            if !gold {
                ui.weak(tr("Gold shows from the fourth turn on, for games where every civilization's treasury can be told apart."));
            }
        });
    }
    let switches = |cx: &GameCtx, base: &str| -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = match cx.get(base) {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(base, k))).collect(),
            _ => vec![],
        };
        super::sort_by_name(&mut v);
        v
    };
    let wins = switches(cx, "/Victory conditions");
    if !wins.is_empty() {
        panel(ui, "Victory conditions", |ui| {
            super::row_columns(ui, 240.0, wins.len(), |ui, range, _| {
                for (label, p) in &wins[range] {
                    cx.row_fixed(ui, label, p, 130.0, 60.0);
                }
            });
            ui.weak(tr("The game ends on its last turn only while the time victory is on. A last turn of 0 means there is no limit."));
        });
    }
    let options = switches(cx, "/Game options");
    if !options.is_empty() {
        panel(ui, "Game options", |ui| {
            super::row_columns(ui, 300.0, options.len(), |ui, range, _| {
                for (label, p) in &options[range] {
                    cx.row_fixed(ui, label, p, 190.0, 70.0);
                }
            });
            ui.weak(tr("What already happened in the game stays when an option changes."));
        });
    }
}

// ------------------------------------------------------------------ Civilization VI

pub fn civ6(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 160, 60);
    let turn = cx.int("/Game/Turn").map(|t| trf("Turn {0}", &[&t])).unwrap_or_default();
    let mut sub = vec![turn];
    for k in ["Speed", "Map size", "Map"] {
        if let Some(v) = cx.text(&format!("/Game/{k}")) {
            sub.push(crate::i18n::labelled(crate::i18n::tr_any(k), &v));
        }
    }
    let civs: Vec<String> = match cx.get("/Civilizations") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Civilizations", k)).collect(),
        _ => vec![],
    };
    hero(ui, accent, "Civilization VI", &sub.join("  \u{00B7}  "), |ui| {
        let humans = civs.iter().filter(|c| cx.text(&format!("{c}/Played by")).as_deref() == Some("Human")).count();
        fact(ui, "Civilizations", &civs.len().to_string(), accent);
        fact(ui, "Human players", &humans.to_string(), accent);
    });
    panel(ui, "Civilizations", |ui| {
        // Wider than a phone: the table scrolls sideways instead of pushing the panel off the screen.
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("civ6_scroll").show_wide(ui, |ui| {
            let gold = civs.iter().any(|c| cx.get(&format!("{c}/Gold")).is_some());
            egui::Grid::new("civ6_grid").num_columns(if gold { 7 } else { 6 }).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Civilization", "Leader", "Player", "Played by", "Their turn", "Alive", "Gold"] {
                    if h != "Gold" || gold {
                        ui.strong(crate::i18n::tr_any(h));
                    }
                }
                ui.end_row();
                for c in &civs {
                    ui.label(cx.text(&format!("{c}/Civilization")).unwrap_or_default());
                    ui.label(cx.text(&format!("{c}/Leader")).unwrap_or_default());
                    ui.label(cx.text(&format!("{c}/Player")).unwrap_or_default());
                    cx.compact(ui, &format!("{c}/Played by"), 90.0);
                    let t = format!("{c}/Current turn");
                    if cx.get(&t).is_some() {
                        cx.compact(ui, &t, 40.0);
                    } else {
                        ui.label("");
                    }
                    let alive = cx.get(&format!("{c}/Alive")).and_then(Value::as_bool);
                    ui.label(match alive {
                        Some(true) => tr("Yes"),
                        Some(false) => tr("Defeated"),
                        None => "",
                    });
                    if gold {
                        let g = format!("{c}/Gold");
                        if cx.get(&g).is_some() {
                            cx.compact(ui, &g, 80.0);
                        } else {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if civs.iter().any(|c| cx.get(&format!("{c}/Gold")).is_some()) {
            ui.weak(tr("Hand a civilisation to a human or the AI, change whose turn it is (for hotseat or play-by-cloud games when someone drops out), or set its gold. Faith, cities and units are in the packed part of the save, which isn't mapped yet."));
        } else {
            ui.weak(tr("Hand a civilisation to a human or the AI, or change whose turn it is, for hotseat or play-by-cloud games when someone drops out. Gold, faith, cities and units are in the packed part of the save, which isn't mapped yet."));
        }
    });
    let mods: Vec<String> = match cx.get("/Mods") {
        Some(Value::Object(m)) => m.values().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        _ => vec![],
    };
    if !mods.is_empty() {
        panel(ui, "Mods and DLC", |ui| {
            super::row_columns(ui, 300.0, mods.len(), |ui, range, _| {
                for m in &mods[range] {
                    ui.label(without_tags(m)); // i18n-ok: a name or value from the save, or already translated
                }
            });
        });
    }
}

/// A mod's name without the game's colour and icon codes: "[COLOR_GREEN]Marks[ENDCOLOR]" is "Marks".
fn without_tags(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        rest = match after.split_once(']') {
            Some((tag, after)) if tag.starts_with("COLOR") || tag.starts_with("ICON") || tag == "ENDCOLOR" => after,
            _ => {
                out.push('[');
                after
            }
        };
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn civ7(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 125, 70);
    let mut sub = vec![cx.int("/Game/Turn").map(|t| trf("Turn {0}", &[&t])).unwrap_or_default()];
    for k in ["Era", "Speed", "Map size", "Difficulty"] {
        if let Some(v) = cx.text(&format!("/Game/{k}")) {
            sub.push(crate::i18n::labelled(crate::i18n::tr_any(k), &v));
        }
    }
    let civs: Vec<String> = match cx.get("/Civilizations") {
        Some(Value::Object(m)) => m.keys().map(|k| join("/Civilizations", k)).collect(),
        _ => vec![],
    };
    hero(ui, accent, "Civilization VII", &sub.join("  \u{00B7}  "), |ui| {
        let humans = civs.iter().filter(|c| cx.text(&format!("{c}/Played by")).as_deref() == Some("Human")).count();
        fact(ui, "Civilizations", &civs.len().to_string(), accent);
        fact(ui, "Human players", &humans.to_string(), accent);
    });
    panel(ui, "Civilizations", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("civ7_scroll").show_wide(ui, |ui| {
            egui::Grid::new("civ7_grid").num_columns(6).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Civilization", "Leader", "Played by", "Alive", "Gold", "Influence"] {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for c in &civs {
                    ui.label(cx.text(&format!("{c}/Civilization")).unwrap_or_default());
                    ui.label(cx.text(&format!("{c}/Leader")).unwrap_or_default());
                    ui.label(crate::i18n::tr_any(&cx.text(&format!("{c}/Played by")).unwrap_or_default()));
                    ui.label(match cx.get(&format!("{c}/Alive")).and_then(Value::as_bool) {
                        Some(true) => tr("Yes"),
                        Some(false) => tr("Defeated"),
                        None => "",
                    });
                    for k in ["Gold", "Influence"] {
                        let p = format!("{c}/{k}");
                        if cx.get(&p).is_some() {
                            cx.compact(ui, &p, 100.0);
                        } else {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Gold and influence are whole numbers up to 8,000,000. Civilizations you haven't met yet are listed too."));
    });
}

// ------------------------------------------------------------------ Diablo II

pub fn diablo2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 40, 30);
    let name = cx.text("/Character/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Hero".into());
    let class = cx.text("/Character/Class").unwrap_or_default();
    let mut sub = vec![class];
    if cx.flag("/Character/Hardcore") {
        sub.push(tr("Hardcore").into());
    }
    sub.push(if cx.flag("/Character/Expansion") { tr("Lord of Destruction").into() } else { tr("Classic").into() });
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        for (label, p) in [("Level", "/Progress/Level"), ("Experience", "/Progress/Experience"), ("Gold", "/Progress/Gold"), ("Stash gold", "/Progress/Stash gold")] {
            cx.tile(ui, label, p, accent);
        }
    });
    columns(ui, 360.0, 2, |ui, i| {
        if i == 0 {
            panel(ui, "Attributes", |ui| {
                // One row style for all six: name on the left, the value with −/+ on the right.
                let names = ["Strength", "Dexterity", "Vitality", "Energy", "Stat points", "Skill points"];
                let rows: Vec<(&str, String)> = names.into_iter().map(|k| (k, join("/Attributes", k))).collect();
                cx.open_attributes(ui, &rows);
            });
        } else {
            panel(ui, "Life and mana", |ui| {
                // One line each, "Life  [current] / [base max]", side by side where there is room.
                let rows = [(crate::i18n::tx("Life"), crate::i18n::tx("Max life")), (crate::i18n::tx("Mana"), crate::i18n::tx("Max mana")), (crate::i18n::tx("Stamina"), crate::i18n::tx("Max stamina"))];
                columns(ui, 300.0, rows.len(), |ui, i| {
                    let (a, b) = rows[i];
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(70.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_width(70.0);
                            ui.label(crate::i18n::tr_any(a));
                        });
                        cx.compact(ui, &join("/Life and mana", a), 84.0);
                        ui.label("/").on_hover_text(tr("The maximum before items and bonuses; the game adds those on top"));
                        cx.compact(ui, &join("/Life and mana", b), 84.0);
                    });
                });
                ui.weak(tr("Max life and mana here are the base values, before items."));
            });
        }
    });
    let skills: Vec<String> = match cx.get("/Skills") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            columns(ui, 300.0, skills.len(), |ui, i| {
                cx.attribute_open(ui, &skills[i], &join("/Skills", &skills[i]));
            });
            ui.weak(tr("Hard points put into each skill (20 is the most the game allows from points; items add more on top)."));
        });
    }
    let ways: Vec<String> = ["Normal", "Nightmare", "Hell"].iter().map(|d| format!("/Waypoints: {d}")).filter(|p| cx.get(p).is_some()).collect();
    if !ways.is_empty() {
        panel(ui, "Waypoints", |ui| {
            for base in &ways {
                let keys = keys_of(cx, base);
                let on = keys.iter().filter(|k| cx.flag(&join(base, k))).count();
                egui::CollapsingHeader::new(trf("{0}  ({1} of {2})", &[&crate::i18n::tr_any(base.trim_start_matches("/Waypoints: ")), &on, &keys.len()])).id_salt(("d2_wp", base)).show(ui, |ui| {
                    if super::quick_button(ui, tr("Open every waypoint"), "") {
                        for k in &keys {
                            cx.set(&join(base, k), Value::from(1));
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for k in &keys {
                            cx.chip(ui, k, &join(base, k), accent);
                        }
                    });
                });
            }
            ui.weak(tr("A waypoint you can use in that difficulty. The character still has to be able to reach the act."));
        });
    }
    if cx.get("/Progress/Difficulty unlocked").is_some() || cx.get("/Quests: Normal").is_some() {
        panel(ui, "Quests", |ui| {
            cx.difficulty(ui, crate::i18n::tx("Difficulty unlocked"), "/Progress/Difficulty unlocked", &[("Normal", Value::from(0)), ("Nightmare", Value::from(1)), ("Hell", Value::from(2))]);
            ui.weak(tr("Opens Nightmare or Hell on the character select screen, as if the acts before were done. It can only be raised here."));
            for diff in ["Normal", "Nightmare", "Hell"] {
                let base = format!("/Quests: {diff}");
                let keys = keys_of(cx, &base);
                if keys.is_empty() {
                    continue;
                }
                let on = keys.iter().filter(|k| cx.flag(&join(&base, k))).count();
                egui::CollapsingHeader::new(trf("{0}  ({1} of {2})", &[&d2_label(diff), &on, &keys.len()])).id_salt(("d2_q", diff)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for k in &keys {
                            cx.chip(ui, k, &join(&base, k), accent);
                        }
                    });
                });
            }
            ui.weak(tr("A quest marked done here doesn't give its reward (skill points, stat points, resistances); clearing one lets you do it again."));
        });
    }
    if let Some(Value::Array(items)) = cx.get("/Items").cloned() {
        panel(ui, &trf("Items ({0})", &[&items.len()]), |ui| {
            d2_items(ui, cx, "d2_items", "/Items", &items, true);
        });
    } else if let Some(n) = cx.text("/Items note") {
        ui.weak(crate::i18n::tr_any(&n));
    }
    ui.weak(tr("Changing the level doesn't change experience: set both. Gold on the character can be at most 10,000 per level."));
}

/// The words the item reader writes (places, slots, qualities), translated.
fn d2_label(s: &str) -> &str {
    match s {
        "All" => tr("All"),
        "Equipped" => tr("Equipped"),
        "Belt" => tr("Belt"),
        "Inventory" => tr("Inventory"),
        "Stash" => tr("Stash"),
        "Horadric Cube" => tr("Horadric Cube"),
        "Mercenary" => tr("Mercenary"),
        "Corpse" => tr("Corpse"),
        "Iron Golem" => tr("Iron Golem"),
        "Other" => tr("Other"),
        "Low quality" => tr("Low quality"),
        "Normal" => tr("Normal"),
        "Superior" => tr("Superior"),
        "Magic" => tr("Magic"),
        "Set" => tr("Set"),
        "Rare" => tr("Rare"),
        "Unique" => tr("Unique"),
        "Crafted" => tr("Crafted"),
        "Tempered" => tr("Tempered"),
        "Runeword" => tr("Runeword"),
        "Head" => tr("Head"),
        "Amulet" => tr("Amulet"),
        "Body armor" => tr("Body armor"),
        "Right hand" => tr("Right hand"),
        "Left hand" => tr("Left hand"),
        "Right ring" => tr("Right ring"),
        "Left ring" => tr("Left ring"),
        "Boots" => tr("Boots"),
        "Gloves" => tr("Gloves"),
        "Right hand (switch)" => tr("Right hand (switch)"),
        "Left hand (switch)" => tr("Left hand (switch)"),
        "Nightmare" => tr("Nightmare"),
        "Hell" => tr("Hell"),
        other => other,
    }
}

/// Item colours by quality, as the game draws names.
fn d2_quality_color(ui: &Ui, q: &str) -> Color32 {
    let dark = ui.visuals().dark_mode;
    let c = match q {
        "Unique" | "Runeword" => if dark { Color32::from_rgb(199, 179, 119) } else { Color32::from_rgb(130, 105, 40) },
        "Set" => if dark { Color32::from_rgb(80, 200, 80) } else { Color32::from_rgb(20, 120, 20) },
        "Rare" => if dark { Color32::from_rgb(230, 220, 90) } else { Color32::from_rgb(140, 120, 0) },
        "Magic" => if dark { Color32::from_rgb(120, 130, 255) } else { Color32::from_rgb(40, 50, 200) },
        "Crafted" | "Tempered" => if dark { Color32::from_rgb(230, 150, 60) } else { Color32::from_rgb(170, 90, 0) },
        _ => ui.visuals().text_color(),
    };
    c
}

/// The item table (one row per item, filtered by place and name) and the chosen item's details.
fn d2_items(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, items: &[Value], by_place: bool) {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut places: Vec<String> = vec![];
    if by_place {
        for it in items {
            let p = text(it, "Where");
            if !places.contains(&p) {
                places.push(p);
            }
        }
        places.insert(0, "All".to_string());
    }
    let shown_places: Vec<String> = places.iter().map(|p| d2_label(p).to_string()).collect();
    let place = if places.len() > 2 { places[tabs(ui, &format!("{id}_place"), &shown_places)].clone() } else { "All".to_string() };
    let q = filter_box(ui, id, &tr("Type to filter…"));
    let shown: Vec<usize> = (0..items.len())
        .filter(|&i| place == "All" || text(&items[i], "Where") == place)
        .filter(|&i| q.is_empty() || text(&items[i], "Name").to_lowercase().contains(&q) || text(&items[i], "Base").to_lowercase().contains(&q))
        .collect();
    let mut chosen = super::selection(ui, id).filter(|i| shown.contains(i));
    egui::ScrollArea::vertical().show_list(ui, &format!("{id}_list"), 320.0, |ui| {
        egui::Grid::new(format!("{id}_grid")).num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            // Plain grid (columns follow their content), so headings take their full width
            // rather than truncating to the narrow number fields below them.
            for h in [tr("Item"), tr("Quality"), tr("Where"), tr("Item level"), tr("Quantity"), tr("Sockets")] {
                ui.add(egui::Label::new(RichText::new(h).strong()).extend());
            }
            ui.end_row();
            for &i in &shown {
                let it = &items[i];
                let p = format!("{base}/{i}");
                let quality = text(it, "Quality");
                let name = text(it, "Name");
                let label = RichText::new(&name).color(d2_quality_color(ui, &quality));
                if ui.selectable_label(chosen == Some(i), label).clicked() {
                    chosen = if chosen == Some(i) { None } else { Some(i) };
                }
                ui.label(d2_label(&quality)); // i18n-ok: translated by d2_label
                let mut wh = d2_label(&text(it, "Where")).to_string();
                if let Some(slot) = it.get("Slot").and_then(Value::as_str) {
                    wh = format!("{wh} \u{00B7} {}", d2_label(slot));
                }
                ui.label(wh); // i18n-ok: a name or value from the save, or already translated
                for k in ["Item level", "Quantity", "Sockets"] {
                    if it.get(k).is_some() {
                        cx.compact(ui, &join(&p, k), 56.0);
                    } else {
                        ui.label("");
                    }
                }
                ui.end_row();
            }
        });
    });
    super::select(ui, id, chosen);
    match chosen.and_then(|i| items.get(i)) {
        Some(it) => {
            ui.add_space(6.0);
            ui.label(RichText::new(text(it, "Name")).strong().color(d2_quality_color(ui, &text(it, "Quality"))));
            let mut facts = vec![text(it, "Base")];
            if let Some(d) = it.get("Defense").and_then(Value::as_i64) {
                facts.push(trf("Defense {0}", &[&d]));
            }
            if let Some(d) = it.get("Durability").and_then(Value::as_str) {
                facts.push(trf("Durability {0}", &[&d]));
            }
            if let Some(n) = it.get("Stack").and_then(Value::as_i64) {
                facts.push(trf("Stack of {0}", &[&n]));
            }
            if it.get("Ethereal").and_then(Value::as_bool) == Some(true) {
                facts.push(tr("Ethereal").into());
            }
            ui.weak(facts.join("  \u{00B7}  "));
            if let Some(Value::Array(s)) = it.get("Socketed") {
                let names: Vec<&str> = s.iter().filter_map(Value::as_str).collect();
                ui.label(trf("Socketed: {0}", &[&names.join(", ")]));
            }
            for line in it.get("Properties").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                ui.label(line); // i18n-ok: a name or value from the save, or already translated
            }
        }
        None => {
            ui.weak(tr("Click an item to see its properties."));
        }
    }
    ui.weak(tr("Item level, stack size and empty sockets can be changed; names and properties are as the game shows them, in English. Sockets can't go below what's socketed, or past what the base item allows."));
}

// ------------------------------------------------------------------ Diablo II: Resurrected shared stash

pub fn diablo2_stash(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 40, 30);
    let n = cx.int("/Stash/Tabs").unwrap_or(0);
    hero(ui, accent, &tr("Shared stash"), &trf("{0} tabs", &[&n]), |ui| {
        cx.tile(ui, "Gold", "/Tabs/0/Gold", accent);
    });
    let tabs_v: Vec<Value> = match cx.get("/Tabs") {
        Some(Value::Array(t)) => t.clone(),
        _ => vec![],
    };
    if tabs_v.is_empty() {
        return;
    }
    let names: Vec<String> = tabs_v
        .iter()
        .enumerate()
        .map(|(i, t)| match t.get("Kind").and_then(Value::as_str) {
            Some("Materials") => tr("Materials").to_string(),
            Some("Chronicle") => tr("Chronicle").to_string(),
            _ => trf("Tab {0}", &[&(i + 1)]),
        })
        .collect();
    panel(ui, "Items", |ui| {
        let t = tabs(ui, "d2_stash_tab", &names);
        let items: Vec<Value> = tabs_v[t].get("Items").and_then(Value::as_array).cloned().unwrap_or_default();
        if items.is_empty() {
            ui.weak(tr("This tab is empty."));
            return;
        }
        d2_items(ui, cx, &format!("d2_stash_items{t}"), &format!("/Tabs/{t}/Items"), &items, false);
    });
    ui.weak(tr("The shared gold is kept on the first tab; the game allows at most 2,500,000."));
}

// ------------------------------------------------------------------ Final Fantasy VII (PC and PlayStation)

pub fn ff7(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 110, 180);
    let slots: Vec<String> = match cx.root {
        Value::Object(m) => m.keys().filter(|k| k.starts_with("Slot ")).cloned().collect(),
        _ => vec![],
    };
    if slots.is_empty() {
        return;
    }
    let names: Vec<String> = slots
        .iter()
        .map(|s| match cx.text(&format!("{}/Location", join("", s))) {
            Some(l) if !l.is_empty() => format!("{s}: {l}"),
            _ => s.clone(),
        })
        .collect();
    let t = tabs(ui, "ff7_slot", &names);
    let base = join("", &slots[t]);
    let secs = cx.int(&format!("{base}/Play time (seconds)")).unwrap_or(0);
    let loc = cx.text(&format!("{base}/Location")).unwrap_or_default();
    hero(ui, accent, "Final Fantasy VII", &format!("{loc}  \u{00B7}  {}", trf("{0} played", &[&format!("{}:{:02}", secs / 3600, secs / 60 % 60)])), |ui| {
        cx.tile(ui, "Gil", &format!("{base}/Gil"), accent);
        cx.tile(ui, "GP", &format!("{base}/GP"), accent);
        cx.tile(ui, "Play time (seconds)", &format!("{base}/Play time (seconds)"), accent);
    });
    let party = format!("{base}/Party");
    let members: Vec<String> = match cx.get(&party) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    panel(ui, "Characters", |ui| {
        let c = tabs(ui, &format!("ff7_char{t}"), &members);
        let Some(who) = members.get(c) else { return };
        let p = join(&party, who);
        let at = |k: &str| join(&p, k);
        super::row_grid(ui, ("ff7_top", t, c), [14.0, 4.0], 100.0).show(ui, |ui| {
            for k in ["Level", "Experience", "Kills", "Limit level", "Limit gauge"] {
                cx.grid_row(ui, k, &at(k), if k == "Experience" { 100.0 } else { 56.0 });
            }
        });
        ui.add_space(6.0);
        super::fit_grid(ui, ("ff7_hp", t, c), 4, [14.0, 4.0]).show(ui, |ui| {
            ui.label("");
            super::grid_head(ui, &tr("Now"));
            super::grid_head(ui, &tr("Max"));
            super::grid_head(ui, &tr("Base max"));
            ui.end_row();
            for (n, cur, max, base) in [("HP", "HP", "Max HP", "Base max HP"), ("MP", "MP", "Max MP", "Base max MP")] {
                ui.label(crate::i18n::tr_any(n));
                cx.cell(ui, &at(cur), 70.0);
                cx.cell(ui, &at(max), 70.0);
                if cx.get(&at(base)).is_some() {
                    cx.cell(ui, &at(base), 70.0);
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Stats")).strong());
        for k in ["Strength", "Vitality", "Magic", "Spirit", "Dexterity", "Luck"] {
            // cap: FF7 stats stop at 255
            cx.capped_attribute(ui, k, &at(k), 255.0, accent);
        }
        ui.weak(tr("Stats go up to 255. The game works out max HP/MP again from the base max and equipment, so raise the base max to make a higher maximum stick."));
        if cx.get(&at("Weapon")).is_some() {
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Equipment")).strong());
            super::row_grid(ui, ("ff7_equip", t, c), [14.0, 4.0], 100.0).show(ui, |ui| {
                for k in ["Weapon", "Armor", "Accessory"] {
                    cx.grid_row(ui, k, &at(k), 170.0);
                }
            });
            ui.weak(tr("Each character can hold only their own weapons."));
        }
        let limits: Vec<String> = match cx.get(&at("Limit breaks")) {
            Some(Value::Object(m)) => m.keys().cloned().collect(),
            _ => vec![],
        };
        if !limits.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Limit breaks")).strong());
            super::fit_grid(ui, ("ff7_limits", t, c), 4, [14.0, 4.0]).show(ui, |ui| {
                for pair in limits.chunks(2) {
                    for n in pair {
                        ui.label(n.as_str());
                        cx.cell(ui, &join(&at("Limit breaks"), n), 56.0);
                    }
                    ui.end_row();
                }
            });
        }
        for list in [crate::i18n::tx("Weapon materia"), crate::i18n::tx("Armor materia")] {
            let slots: Vec<String> = match cx.get(&at(list)) {
                Some(Value::Object(m)) => m.keys().cloned().collect(),
                _ => vec![],
            };
            if slots.is_empty() {
                continue;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(crate::i18n::tr_any(list)).strong());
            super::fit_grid(ui, (list, t, c), 3, [14.0, 4.0]).show(ui, |ui| {
                for n in &slots {
                    // The slot's number only: "Slot 1" is a save slot in some languages.
                    ui.label(n.strip_prefix("Slot ").unwrap_or(n));
                    cx.cell(ui, &format!("{}/{n}/Type", at(list)), 150.0);
                    cx.cell(ui, &format!("{}/{n}/AP", at(list)), 100.0);
                    ui.end_row();
                }
            });
        }
    });
    let rows = |cx: &GameCtx, path: &str| -> Vec<(String, String)> {
        match cx.get(path) {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(path, k))).collect(),
            _ => vec![],
        }
    };
    let items = rows(cx, &format!("{base}/Items"));
    if !items.is_empty() {
        panel(ui, "Items", |ui| {
            let q = filter_box(ui, "ff7_items_q", tr("e.g. potion"));
            let shown: Vec<(String, String)> = items.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, ("ff7_items", t), 320.0, |ui| value_rows(ui, cx, "ff7_items_grid", &shown));
            ui.weak(tr("Up to 99 of each. Give something a count to put it in the bag."));
        });
    }
    let chocobos = rows(cx, &format!("{base}/Chocobos"));
    if !chocobos.is_empty() {
        panel(ui, "Chocobos", |ui| {
            let names: Vec<String> = chocobos.iter().map(|(n, _)| trf("Stable {0}", &[&n.rsplit(' ').next().unwrap_or(n)])).collect();
            let c = tabs(ui, &format!("ff7_chocobo{t}"), &names);
            let Some((_, p)) = chocobos.get(c) else { return };
            super::row_grid(ui, ("ff7_chocobos", t, c), [14.0, 4.0], 100.0).show(ui, |ui| {
                for k in ["Color", "Gender", "Rating", "Speed", "Max speed", "Sprint speed", "Max sprint speed", "Stamina", "Intelligence", "Races won"] {
                    cx.grid_row(ui, k, &join(p, k), 130.0);
                }
            });
        });
    }
    let list = rows(cx, &format!("{base}/Materia"));
    if !list.is_empty() {
        panel(ui, "Materia", |ui| {
            let q = filter_box(ui, "ff7_materia_q", tr("e.g. fire"));
            let shown: Vec<(String, String)> = list
                .into_iter()
                .filter(|(_, p)| q.is_empty() || cx.text(&format!("{p}/Type")).is_some_and(|n| n.to_lowercase().contains(&q)))
                .collect();
            egui::ScrollArea::vertical().show_list(ui, ("ff7_materia", t), 320.0, |ui| {
                super::fit_grid(ui, ("ff7_materia_grid", t), 3, [14.0, 4.0]).show(ui, |ui| {
                    super::grid_head(ui, "#");
                    super::grid_head(ui, &tr("Materia"));
                    super::grid_head(ui, &tr("AP"));
                    ui.end_row();
                    for (n, p) in &shown {
                        ui.label(n.as_str());
                        cx.cell(ui, &format!("{p}/Type"), 150.0);
                        // An empty place keeps the AP of what was there; it means nothing until a type is picked.
                        if cx.text(&format!("{p}/Type")).as_deref() == Some("Empty") {
                            ui.label("");
                        } else {
                            cx.cell(ui, &format!("{p}/AP"), 100.0);
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("The materia you carry and their AP; 16,777,215 marks one as mastered. Pick a type on an empty place to add a materia (it starts mastered; lower the AP if you like)."));
        });
    }
}

// ------------------------------------------------------------------ FF7 Remake / Rebirth

pub fn ff7_remake(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 150, 120);
    let game = cx.text("/Game").unwrap_or_else(|| "Final Fantasy VII Remake".into());
    let members: Vec<String> = match cx.get("/Party") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    hero(ui, accent, &game, &trf("{0} party members in this slot", &[&members.len()]), |ui| {
        for k in ["Gil", "Moogle Medals", "Gold Saucer Points"] {
            cx.tile(ui, k, &format!("/{k}"), accent);
        }
    });
    panel(ui, "Party", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ff7r_scroll").show_wide(ui, |ui| {
        egui::Grid::new("ff7r_party").num_columns(7).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            for h in ["", "Level", "HP", "Max HP", "MP", "Max MP", "Experience"] {
                ui.strong(crate::i18n::tr_any(h));
            }
            ui.end_row();
            for m in &members {
                let p = join("/Party", m);
                ui.label(m); // i18n-ok: a name or value from the save, or already translated
                cx.compact(ui, &join(&p, "Level"), 40.0);
                for k in ["HP", "Max HP", "MP", "Max MP"] {
                    cx.compact(ui, &join(&p, k), 60.0);
                }
                cx.compact(ui, &join(&p, "Experience"), 90.0);
                ui.end_row();
            }
        });
        });
        if game.contains("Rebirth") {
            ui.weak(tr("Characters are numbered in the order the save keeps them (Cloud is usually first). The game can recalculate max HP and MP from level and equipment, so raise the level and experience together for lasting changes."));
        } else {
            ui.weak(tr("The game can recalculate max HP and MP from level and equipment, so raise the level and experience together for lasting changes."));
        }
    });
    ff7r_weapons(ui, cx);
    ff7r_inventory(ui, cx);
}

/// FF7 Remake: which weapons the party has, and the missing ones to add.
fn ff7r_weapons(ui: &mut Ui, cx: &mut GameCtx) {
    let all: Vec<(String, String, String)> = keys_of(cx, "/Weapons")
        .into_iter()
        .flat_map(|who| {
            let p = join("/Weapons", &who);
            keys_of(cx, &p).into_iter().map(|w| (who.clone(), join(&p, &w), w)).collect::<Vec<_>>()
        })
        .collect();
    if all.is_empty() {
        return;
    }
    panel(ui, "Weapons", |ui| {
        egui::Grid::new("ff7r_weapons").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            crate::widgets::header_row(ui, "ff7r_weapons", ["Character", "Weapon", ""].map(crate::i18n::tr_any));
            for (who, p, name) in &all {
                ui.label(who); // i18n-ok: a name from the save
                ui.label(name); // i18n-ok: a name from the save
                if cx.text(p).as_deref() == Some("Owned") {
                    ui.label(tr("Owned"));
                } else {
                    cx.compact(ui, p, 100.0);
                }
                ui.end_row();
            }
        });
        ui.weak(tr("An added weapon has no upgrades and empty materia slots, like one you just found."));
    });
}

/// FF7 Remake / Rebirth: owned materia (level, AP, remove) and materia to add.
fn ff7r_materia(ui: &mut Ui, cx: &mut GameCtx) {
    let all = keys_of(cx, "/Materia");
    if all.is_empty() {
        return;
    }
    panel(ui, &trf("Materia ({0})", &[&all.len()]), |ui| {
        let q = filter_box(ui, "ff7r_materia", tr("e.g. Fire, Magnify"));
        let shown: Vec<&String> = all.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).collect();
        let area = egui::ScrollArea::vertical().show_list(ui, "ff7r_materia_scroll", 360.0, |ui| {
            egui::Grid::new("ff7r_materia_grid").num_columns(5).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                crate::widgets::header_row(ui, "ff7r_materia", ["", "Level", "AP", "Equipped", ""].map(crate::i18n::tr_any));
                for m in shown {
                    let p = join("/Materia", m);
                    ui.label(m.as_str());
                    cx.compact(ui, &join(&p, "Level"), 40.0);
                    cx.compact(ui, &join(&p, "AP"), 70.0);
                    ui.label(if cx.text(&join(&p, "Equipped")).as_deref() == Some("Yes") { tr("Yes") } else { "" });
                    let rm = join("/Remove materia", m);
                    if cx.get(&rm).is_some() {
                        cx.compact(ui, &rm, 100.0);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
        crate::widgets::sticky_headers(ui, "ff7r_materia", area.inner_rect);
        ui.weak(tr("Each materia is listed with its slot number, since a save often has several of one kind. Materia someone has equipped can't be removed. Level and AP go up to the materia's top level. In Remake, AP counts from the last level, so it stays below what the next level takes."));
    });
    let add = "/Add materia";
    let kinds = keys_of(cx, add);
    if kinds.is_empty() {
        return;
    }
    panel(ui, "Add materia", |ui| {
        let q = filter_box(ui, "ff7r_add_materia", tr("e.g. Fire, Ifrit"));
        for c in &kinds {
            let p = join(add, c);
            let rows: Vec<(String, String)> = keys_of(cx, &p).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&p, &k))).collect();
            if rows.is_empty() {
                continue;
            }
            let chosen = rows.iter().filter(|(_, p)| cx.text(p).is_some_and(|v| v != "Don't add")).count();
            let title = if chosen > 0 { trf("{0} materia ({1}, {2} to add)", &[c, &rows.len(), &chosen]) } else { trf("{0} materia ({1})", &[c, &rows.len()]) };
            egui::CollapsingHeader::new(title).id_salt(("ff7r_add_materia", c.as_str())).default_open(!q.is_empty()).show(ui, |ui| {
                value_rows(ui, cx, &format!("ff7r_add_materia_{c}"), &rows);
            });
        }
        ui.weak(tr("New materia start at level 1 with no AP and go into free materia slots when you save. Summons you already own aren't listed."));
    });
}

/// The name of an inventory category in the language in use.
fn ff7r_group(name: &str) -> &str {
    match name {
        "Items" => tr("Items"),
        "Key items" => tr("Key items"),
        "Armor" => tr("Armor"),
        "Accessories" => tr("Accessories"),
        "Music" => tr("Music"),
        "Materials" => tr("Materials"),
        "Currencies" => tr("Currencies"),
        "Outfits" => tr("Outfits"),
        "Transmuter chips" => tr("Transmuter chips"),
        "Folios and manuscripts" => tr("Folios and manuscripts"),
        "Chocobo gear" => tr("Chocobo gear"),
        "Queen's Blood cards" => tr("Queen's Blood cards"),
        "Treasure Trove" => tr("Treasure Trove"),
        "Other" => tr("Other"),
        _ => name,
    }
}

/// FF7 Remake / Rebirth: the inventory by category (amounts, remove) and items to add.
fn ff7r_inventory(ui: &mut Ui, cx: &mut GameCtx) {
    let groups = keys_of(cx, "/Inventory");
    if groups.is_empty() {
        return;
    }
    panel(ui, "Inventory", |ui| {
        let labels: Vec<String> = groups.iter().map(|g| format!("{} ({})", ff7r_group(g), keys_of(cx, &join("/Inventory", g)).len())).collect();
        let t = tabs(ui, "ff7r_inv_tab", &labels);
        let g = &groups[t.min(groups.len() - 1)];
        let q = filter_box(ui, "ff7r_inv", tr("e.g. Potion, Bangle"));
        let base = join("/Inventory", g);
        let names: Vec<String> = keys_of(cx, &base).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, "ff7r_inv_scroll", 360.0, |ui| {
            egui::Grid::new(("ff7r_inv_grid", g.as_str())).num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                for n in &names {
                    ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&base, n), 70.0);
                    let rm = join(&join("/Remove items", g), n);
                    if cx.get(&rm).is_some() {
                        cx.compact(ui, &rm, 100.0);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
        crafting::offer(Game::Ff7Remake, ui, cx);
        ui.weak(tr("Items and materials go up to 99. Removing frees the slot when you save. Key items, currencies, outfits, folios and trophies are shown but can't be removed. Armor and accessories someone is wearing can't be removed (in Rebirth they can't be removed at all, only changed in number)."));
    });
    ff7r_materia(ui, cx);
    let add = "/Add items";
    let cats = keys_of(cx, add);
    if cats.is_empty() {
        return;
    }
    panel(ui, "Add items", |ui| {
        let q = filter_box(ui, "ff7r_add", tr("e.g. Elixir, Ring"));
        for c in &cats {
            let p = join(add, c);
            let rows: Vec<(String, String)> = keys_of(cx, &p).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&p, &k))).collect();
            if rows.is_empty() {
                continue;
            }
            let chosen = rows.iter().filter(|(_, p)| cx.text(p).is_some_and(|v| v != "Don't add")).count();
            let name = ff7r_group(c);
            let title = if chosen > 0 { trf("{0} ({1}, {2} to add)", &[&name, &rows.len(), &chosen]) } else { format!("{name} ({})", rows.len()) };
            egui::CollapsingHeader::new(title).id_salt(("ff7r_add", c.as_str())).default_open(!q.is_empty()).show(ui, |ui| {
                value_rows(ui, cx, &format!("ff7r_add_{c}"), &rows);
            });
        }
        ui.weak(tr("Only items this save doesn't have yet are listed. Each goes into a free inventory slot when you save; reopen the file to change its amount afterwards."));
    });
}

// ------------------------------------------------------------------ Hogwarts Legacy (database)

/// Hogwarts Legacy's game database (unpacked from the save).
pub fn is_hogwarts_db(root: &Value) -> bool {
    root.get("MiscDataDynamic").is_some() && root.get("InventoryDynamic").is_some() && root.get("PerkDynamic").is_some()
}

/// The four houses, as the database stores them.
const HL_HOUSES: [&str; 4] = ["Gryffindor", "Hufflepuff", "Ravenclaw", "Slytherin"];

/// Index of the first row of `table` whose columns equal the given values.
fn row_where(root: &Value, table: &str, cols: &[(&str, &str)]) -> Option<usize> {
    root.get(table)?.as_array()?.iter().position(|r| cols.iter().all(|(k, v)| r.get(*k).and_then(Value::as_str) == Some(*v)))
}

pub fn hogwarts_db(ui: &mut Ui, cx: &mut GameCtx) {
    let misc = |cx: &GameCtx, owner: &str, name: &str| row_where(cx.root, "MiscDataDynamic", &[("DataOwner", owner), ("DataName", name)]).map(|i| format!("/MiscDataDynamic/{i}/DataValue"));
    let text = |cx: &GameCtx, owner: &str, name: &str| misc(cx, owner, name).and_then(|p| cx.text(&p)).unwrap_or_default();
    let house = text(cx, "Player", "HouseID");
    let accent = match house.as_str() {
        "Gryffindor" => Color32::from_rgb(170, 40, 40),
        "Slytherin" => Color32::from_rgb(40, 120, 70),
        "Ravenclaw" => Color32::from_rgb(50, 80, 170),
        "Hufflepuff" => Color32::from_rgb(210, 170, 40),
        _ => Color32::from_rgb(120, 90, 160),
    };
    let name = format!("{} {}", text(cx, "Player", "PlayerFirstName"), text(cx, "Player", "PlayerLastName")).trim().to_string();
    let year = text(cx, "Player", "Year");
    let sub = [house.clone(), if year.is_empty() { String::new() } else { trf("Year {0}", &[&year]) }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  \u{00B7}  ");
    let gold = row_where(cx.root, "InventoryDynamic", &[("CharacterID", "Player0"), ("HolderID", "ResourceInventory"), ("ItemID", "Knuts")]).map(|i| format!("/InventoryDynamic/{i}/Count"));
    hero(ui, accent, if name.is_empty() { "Hogwarts Legacy" } else { &name }, &sub, |ui| {
        if let Some(g) = &gold {
            cx.tile(ui, "Gold", g, accent);
        }
        if let Some(x) = misc(cx, "ExperienceManager", "ExperiencePoints") {
            cx.tile(ui, "Experience", &x, accent);
        }
        if let Some(t) = misc(cx, "Player0", "PerkPoints") {
            cx.tile(ui, "Talent points", &t, accent);
        }
    });
    let first = misc(cx, "Player", "PlayerFirstName");
    let last = misc(cx, "Player", "PlayerLastName");
    let house_p = misc(cx, "Player", "HouseID");
    if first.is_some() || last.is_some() || house_p.is_some() {
        panel(ui, "Character", |ui| {
            let rows: Vec<(String, String)> = [(tr("First name"), first), (tr("Last name"), last)].into_iter().filter_map(|(l, p)| Some((l.to_string(), p?))).collect();
            value_rows(ui, cx, "hl_db_name", &rows);
            if let Some(h) = &house_p {
                let levels: Vec<(&str, Value)> = HL_HOUSES.iter().map(|n| (*n, Value::from(*n))).collect();
                cx.difficulty(ui, "House", h, &levels);
            }
            ui.weak(tr("The name and house the game uses. The game's save list shows a separate copy of them."));
        });
    }
    // Everything the player holds in their resource bag (ingredients, Moonstone…), and gear storage.
    let rows: Vec<(String, String)> = cx
        .get("/InventoryDynamic")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .enumerate()
                .filter(|(_, r)| r.get("CharacterID").and_then(Value::as_str) == Some("Player0") && r.get("HolderID").and_then(Value::as_str) == Some("ResourceInventory") && r.get("ItemID").and_then(Value::as_str) != Some("Knuts"))
                .map(|(i, r)| (words(r.get("ItemID").and_then(Value::as_str).unwrap_or("").trim_end_matches("_Byproduct")), format!("/InventoryDynamic/{i}/Count")))
                .collect()
        })
        .unwrap_or_default();
    panel(ui, "Resources", |ui| {
        if rows.is_empty() {
            ui.weak(tr("No resources in the bag."));
        }
        value_rows(ui, cx, "hl_res", &rows);
        ui.weak(tr("How many of each ingredient and material you carry. The game caps most stacks at its own limits."));
    });
    let perks: Vec<(String, String)> = cx
        .get("/PerkDynamic")
        .and_then(Value::as_array)
        .map(|a| a.iter().enumerate().map(|(i, r)| (words(r.get("PerkID").and_then(Value::as_str).unwrap_or("").trim_start_matches("Talent_")), format!("/PerkDynamic/{i}/Level"))).collect())
        .unwrap_or_default();
    if !perks.is_empty() {
        panel(ui, "Talents", |ui| {
            value_rows(ui, cx, "hl_perks", &perks);
            ui.weak(tr("Talents you've unlocked and their level. Give yourself talent points above to unlock more in the game."));
        });
    }
    ui.weak(tr("Experience decides your level when the game loads. The whole database (quests, collections, gear) is in the Values tab."));
}

// ------------------------------------------------------------------ Final Fantasy IX

pub fn ff9(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(110, 90, 170);
    let slots: Vec<String> = match cx.root {
        Value::Object(m) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if slots.is_empty() {
        return;
    }
    let t = tabs(ui, "ff9_slot", &slots);
    let base = join("", &slots[t]);
    hero(ui, accent, "Final Fantasy IX", &slots[t], |ui| {
        cx.tile(ui, "Gil", &format!("{base}/Gil"), accent);
    });
    let party = format!("{base}/Party");
    let members: Vec<String> = match cx.get(&party) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    const COLS: [&str; 10] = ["Level", "Experience", "HP", "Max HP", "MP", "Max MP", "Strength", "Magic", "Spirit", "Speed"];
    panel(ui, "Party", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ff9_scroll").show_wide(ui, |ui| {
            egui::Grid::new(("ff9_party", t)).num_columns(COLS.len() + 1).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                for h in COLS {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for m in &members {
                    let p = join(&party, m);
                    ui.label(m); // i18n-ok: a name or value from the save, or already translated
                    for k in COLS {
                        cx.compact(ui, &join(&p, k), if k == "Experience" { 80.0 } else { 48.0 });
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Strength, Magic, Spirit and Speed are the base values before equipment and abilities. Level 99, HP 9999 and MP 999 are the game's limits."));
    });
    let learners = keys_of(cx, &join(&base, "Abilities"));
    if !learners.is_empty() {
        panel(ui, tr("Abilities"), |ui| {
            let who = &learners[super::name_tabs(ui, "ff9_ap_who", &learners).min(learners.len() - 1)];
            ap_rows(ui, cx, "ff9_ap", &join(&join(&base, "Abilities"), who));
        });
    }
    let rows = |path: &str, cx: &GameCtx| -> Vec<(String, String)> {
        match cx.get(path) {
            Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(path, k))).collect(),
            _ => vec![],
        }
    };
    let items = rows(&format!("{base}/Items"), cx);
    if !items.is_empty() {
        panel(ui, "Items", |ui| {
            let q = filter_box(ui, "ff9_items_q", tr("e.g. potion"));
            let shown: Vec<(String, String)> = items.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, ("ff9_items", t), 320.0, |ui| value_rows(ui, cx, "ff9_items_grid", &shown));
            ui.weak(tr("Up to 99 of each, including ones you don't have yet. Key items and cards are left alone."));
        });
    }
    let records: Vec<(String, String)> = [
        ("Frogs caught", tr("Frogs caught")),
        ("Dragons defeated", tr("Dragons defeated")),
        ("Escapes", tr("Escapes")),
        ("Card games won", tr("Card games won")),
        ("Card games lost", tr("Card games lost")),
        ("Card games drawn", tr("Card games drawn")),
    ]
    .iter()
    .map(|(key, shown)| (shown.to_string(), join(&format!("{base}/Records"), key)))
    .filter(|(_, p)| cx.get(p).is_some())
    .collect();
    if !records.is_empty() {
        panel(ui, "Records", |ui| {
            value_rows(ui, cx, "ff9_records", &records);
            ui.weak(tr("Some abilities grow stronger with these totals, such as Frog Drop with frogs caught."));
        });
    }
}

// ------------------------------------------------------------------ Dying Light 2

pub fn dying_light2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 120, 40);
    let difficulty = cx.text("/State/#5/Current").unwrap_or_default();
    hero(ui, accent, "Dying Light 2", &if difficulty.is_empty() { String::new() } else { trf("{0} difficulty", &[&difficulty]) }, |ui| {
        cx.tile(ui, "Money", "/Group/Main/Cash", accent);
        cx.tile(ui, "Health", "/HealthState/#1/Health", accent);
    });
    let buckets: Vec<String> = match cx.get("/Bucket") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !buckets.is_empty() {
        panel(ui, "Progression", |ui| {
            egui::Grid::new("dl2_prog").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.label("");
                ui.strong(tr("Level"));
                ui.strong(tr("Points"));
                ui.end_row();
                for b in &buckets {
                    let p = join("/Bucket", b);
                    ui.label(words(b));
                    cx.cell(ui, &join(&p, "Level"), 70.0);
                    cx.cell(ui, &join(&p, "Points"), 100.0);
                    ui.end_row();
                }
            });
            ui.weak(tr("Traversal and Combat are the two skill trees; their points fill the bar to the next level. Inhibitors raise health and stamina."));
        });
    }
    for list in ["Weapons", "Crafting parts", "Items", "Stash weapons", "Stash"] {
        dying_light_items(ui, cx, list);
    }
    let skills: Vec<(String, String)> = match cx.get("/SkillInstance") {
        Some(Value::Object(m)) => m.keys().map(|k| (words(k), format!("{}/SkillLevel", join("/SkillInstance", k)))).collect(),
        _ => vec![],
    };
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            let q = filter_box(ui, "dl2_sk", tr("e.g. dash"));
            let rows: Vec<(String, String)> = skills.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, "dl2_sk_s", 320.0, |ui| value_rows(ui, cx, "dl2_skills", &rows));
            ui.weak(tr("1 means learned."));
        });
    }
}

// ------------------------------------------------------------------ Dying Light (2015)

pub fn dying_light(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(190, 100, 40);
    let trees = keys_of(cx, "/Skill trees");
    hero(ui, accent, "Dying Light", "", |ui| {
        cx.tile(ui, "Money", "/Player/Money", accent);
        for k in &trees {
            cx.tile(ui, k, &join("/Skill trees", k), accent);
        }
    });
    let bags = [("Weapons", "Stash weapons"), ("Backpack", "Stash"), ("Ammo", "Stash ammo")];
    for list in bags.iter().map(|b| b.0).chain(bags.iter().map(|b| b.1)) {
        dying_light_items(ui, cx, list);
    }
    panel(ui, "Skill trees", |ui| {
        super::columns(ui, 420.0, trees.len(), |ui, i| {
            let side = if ui.available_width() < 400.0 { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), side, |ui| {
                cx.row_fixed(ui, &trees[i], &join("/Skill trees", &trees[i]), 100.0, 60.0);
                cx.row_fixed(ui, "Experience", &join("/Experience", &trees[i]), 100.0, 100.0);
            });
        });
        ui.weak(tr("Agility, Power and Survivor go up to 24\u{2013}25 (Legend higher). The game may work a level out again from the experience, so raise both."));
    });
}

/// One list of a Dying Light or Dying Light 2 save: each item's count, and the condition of weapons that wear out.
fn dying_light_items(ui: &mut Ui, cx: &mut GameCtx, title: &'static str) {
    let base = format!("/{title}");
    let mut names = keys_of(cx, &base);
    if names.is_empty() {
        return;
    }
    names.sort_by(|a, b| super::simple::natural_cmp(a, b));
    panel(ui, title, |ui| {
        if title == "Crafting parts" {
            super::crafting::button(super::Game::DyingLight2, ui, cx);
        }
        let q = super::simple::filter(ui, &base, names.len());
        names.retain(|n| q.is_empty() || n.to_lowercase().contains(&q));
        egui::ScrollArea::vertical().show_list(ui, ("dying_light", title), 420.0, |ui| {
            super::columns(ui, 400.0, names.len(), |ui, i| {
                let p = join(&base, &names[i]);
                // Ammo is only a number.
                if !matches!(cx.get(&p), Some(Value::Object(_))) {
                    cx.row_fixed_as_is(ui, &names[i], &p, 200.0, 80.0);
                    return;
                }
                ui.horizontal(|ui| {
                    for (part, tip) in [("Condition", tr("Condition")), ("Rounds loaded", tr("Rounds loaded")), ("Count", "")] {
                        let p = join(&p, part);
                        if cx.get(&p).is_some() {
                            cx.row_fixed_as_is(ui, &names[i], &p, if part == "Count" { 200.0 } else { 260.0 }, 80.0);
                            ui.weak(tip); // i18n-ok: translated in the list above
                            break;
                        }
                    }
                });
            });
        });
    });
}

// ------------------------------------------------------------------ The Witcher 3

pub fn witcher3(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 30, 30);
    let level = cx.int("/Geralt/Level").map(|l| trf("Level {0}", &[&l])).unwrap_or_default();
    hero(ui, accent, "Geralt of Rivia", &level, |ui| {
        cx.tile(ui, "Crowns", "/Geralt/Crowns", accent);
        cx.tile(ui, "Level", "/Geralt/Level", accent);
        cx.tile(ui, "Unspent skill points", "/Geralt/Skill points/Unspent", accent);
    });
    panel(ui, "Progress", |ui| {
        value_rows(ui, cx, "w3_prog", &[
            ("Skill points spent".into(), "/Geralt/Skill points/Spent".into()),
            ("Experience toward next level".into(), "/Geralt/Experience/Toward next level".into()),
            ("Total experience".into(), "/Geralt/Experience/Total".into()),
        ]);
        if cx.get("/Geralt/Skill points/Unspent").is_none() {
            ui.weak(tr("This save has no unspent skill points: the game doesn't store a 0, so there's nothing here to raise; earn one in the game first."));
        }
        ui.weak(tr("The game decides the level from the total experience when it loads, so change both together."));
    });
    witcher3_gear(ui, cx);
    witcher3_items(ui, cx);
    witcher3_gwent(ui, cx);
    story(ui, cx, accent);
}

/// A tab per group under `base`, a filter, and the group's values in a scrolling list.
fn grouped_rows(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, hint: &str) {
    let groups = keys_of(cx, base);
    let t = tabs(ui, id, &groups);
    let Some(group) = groups.get(t) else { return };
    let q = filter_box(ui, id, hint);
    let group = join(base, group);
    let rows: Vec<(String, String)> = keys_of(cx, &group).into_iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&group, &k))).collect();
    egui::ScrollArea::vertical().show_list(ui, (id, t), 380.0, |ui| value_rows(ui, cx, &format!("{id}_{t}"), &rows));
}

/// Every value two levels under `base` that can be changed.
fn witcher3_leaves(cx: &GameCtx, base: &str) -> Vec<String> {
    let groups = keys_of(cx, base).into_iter().map(|g| join(base, &g));
    groups.flat_map(|g| keys_of(cx, &g).into_iter().map(|k| join(&g, &k)).collect::<Vec<_>>()).filter(|p| cx.can_edit(p)).collect()
}

fn witcher3_gear(ui: &mut Ui, cx: &mut GameCtx) {
    if keys_of(cx, "/Gear").is_empty() {
        return;
    }
    panel(ui, "Gear", |ui| {
        grouped_rows(ui, cx, "w3_gear", "/Gear", tr("Type to filter…"));
        ui.weak(tr("Each piece's condition, up to 100. A * marks what Geralt has equipped."));
    });
    let worn: Vec<String> = witcher3_leaves(cx, "/Gear").into_iter().filter(|p| cx.num(p).is_some_and(|v| v < 100.0)).collect();
    if super::quick_action(ui, tr("Repair all items"), tr("Sets every weapon and armour piece Geralt carries to full condition."), !worn.is_empty(), tr("Nothing is damaged.")) {
        worn.iter().for_each(|p| cx.set(p, Value::from(100.0)));
    }
}

fn witcher3_items(ui: &mut Ui, cx: &mut GameCtx) {
    if !keys_of(cx, "/Inventory").is_empty() {
        panel(ui, "Inventory", |ui| {
            grouped_rows(ui, cx, "w3_items", "/Inventory", tr("Type to filter…"));
            crafting::offer(Game::Witcher3, ui, cx);
            ui.weak(tr("Counts stop at the most one stack holds. Quest items and things that don't stack are shown only."));
        });
    }
    if !keys_of(cx, "/Add items").is_empty() {
        panel(ui, "Add items", |ui| {
            grouped_rows(ui, cx, "w3_add", "/Add items", tr("Type to filter…"));
            ui.weak(tr("Things Geralt isn't carrying. Set how many to put in his bag when you save."));
        });
    }
}

fn witcher3_gwent(ui: &mut Ui, cx: &mut GameCtx) {
    if keys_of(cx, "/Gwent").is_empty() {
        return;
    }
    panel(ui, "Gwent cards", |ui| {
        grouped_rows(ui, cx, "w3_gwent", "/Gwent", tr("Type to filter…"));
        ui.weak(tr("A number is how many copies you own. Cards you don't have yet can be added, one copy each."));
    });
    let missing: Vec<String> = witcher3_leaves(cx, "/Gwent").into_iter().filter(|p| cx.text(p).as_deref() == Some("Don't add")).collect();
    if super::quick_action(ui, tr("Add missing Gwent cards"), tr("Adds one copy of every card and leader you don't own yet."), !missing.is_empty(), tr("No card is missing.")) {
        missing.iter().for_each(|p| cx.set(p, Value::from("Add")));
    }
}

// ------------------------------------------------------------------ Cyberpunk 2077

pub fn cyberpunk(ui: &mut Ui, cx: &mut GameCtx) {
    use crate::fmt::cyberpunk::{AMMO, CHARACTER, COMPONENTS, CONSUMABLES, MILESTONES, MILESTONE_NAMES, OTHER, PERKS, QUEST, SKILLS};
    let accent = Color32::from_rgb(230, 210, 40);
    let ch = join("", CHARACTER);
    let level = cx.int(&join(&ch, "Level")).map(|l| trf("Level {0}", &[&l])).unwrap_or_else(|| "V".to_string());
    hero(ui, accent, "Cyberpunk 2077", &level, |ui| {
        cx.tile(ui, "Eurodollars", "/V/Eurodollars", accent);
        if cx.get("/Stash/Eurodollars").is_some() {
            cx.tile(ui, "Eurodollars in the stash", "/Stash/Eurodollars", accent);
        }
        for (caption, key) in [("Level", "Level"), ("Street Cred", "Street Cred")] {
            if cx.get(&join(&ch, key)).is_some() {
                cx.tile(ui, caption, &join(&ch, key), accent);
            }
        }
    });
    if let Some(Value::Object(m)) = cx.get(&ch) {
        let keys: Vec<String> = m.keys().cloned().collect();
        let order = ["Body", "Reflexes", "Technical Ability", "Intelligence", "Cool", "Unspent attribute points", "Unspent perk points", "Unspent relic points"];
        let rows: Vec<(String, String)> = order.iter().filter(|k| keys.iter().any(|x| x == *k)).map(|k| (k.to_string(), join(&ch, k))).collect();
        let read_only_points = order[5..].iter().any(|k| cx.get(&join(&ch, k)).is_some() && !cx.can_edit(&join(&ch, k)));
        let read_only_stats = ["Level", "Street Cred"].iter().chain(&order[..5]).any(|k| cx.get(&join(&ch, k)).is_some() && !cx.can_edit(&join(&ch, k)));
        panel(ui, "Character", |ui| {
            value_rows(ui, cx, "cp_char", &rows);
            ui.weak(tr("Attributes go from 3 to 20, the level to 60 and street cred to 50. A level-up gives one attribute point and one perk point; changing the level here doesn't, so raise the unspent points as well."));
            if read_only_stats {
                ui.weak(tr("Saves from patch 2.0 and older keep the level, street cred and attributes in a way that hasn't been checked, so they are shown only."));
            }
            if read_only_points {
                ui.weak(tr("A pool with no points left isn't stored in the save, so it can't be raised here: earn one point in the game first."));
            }
        });
    }
    let sk = join("", SKILLS);
    if let Some(Value::Object(m)) = cx.get(&sk) {
        let order = ["Solo", "Shinobi", "Engineer", "Netrunner", "Headhunter"];
        let rows: Vec<(String, String)> = order.iter().filter(|k| m.contains_key(**k)).map(|k| (k.to_string(), join(&sk, k))).collect();
        let read_only = rows.iter().any(|(_, p)| !cx.can_edit(p));
        panel(ui, "Skills", |ui| {
            value_rows(ui, cx, "cp_skills", &rows);
            ui.weak(tr("Skills go from 1 to 60. The game gives a skill's rewards (perk points and bonuses) as it levels up; changing the level here doesn't, and lowering it doesn't take them back."));
            if read_only {
                ui.weak(tr("A skill whose copy in the save doesn't match is shown only."));
            }
        });
    }
    let pk = join("", PERKS);
    if let Some(Value::Object(m)) = cx.get(&pk) {
        let order = ["Body", "Reflexes", "Technical Ability", "Intelligence", "Cool", "Relic"];
        let rows: Vec<(String, String)> = order.iter().filter(|k| m.contains_key(**k)).map(|k| (k.to_string(), join(&pk, k))).collect();
        panel(ui, "Perks", |ui| {
            value_rows(ui, cx, "cp_perks", &rows);
            ui.weak(tr("Perk levels bought in each attribute's tree. Shown only: buy perks in the game, which also applies their effects; raise the unspent perk points above to have more to spend."));
        });
    }
    let ms = join("", MILESTONES);
    if let Some(Value::Object(m)) = cx.get(&ms) {
        let rows: Vec<(String, String)> = MILESTONE_NAMES.iter().filter(|(_, k)| m.contains_key(*k)).map(|(_, k)| (k.to_string(), join(&ms, k))).collect();
        panel(ui, "Milestone perks", |ui| {
            value_rows(ui, cx, "cp_milestones", &rows);
            ui.weak(tr("Levels bought of the milestone perks the save holds; 0 means the perk is opened but not bought. Shown only, like the totals above."));
        });
    }
    let groups = [COMPONENTS, AMMO, CONSUMABLES, OTHER, QUEST];
    let owners: Vec<String> = ["V", "Stash"]
        .into_iter()
        .filter(|o| groups.iter().any(|g| matches!(cx.get(&join(&join("", o), g)), Some(Value::Object(m)) if !m.is_empty())))
        .map(String::from)
        .collect();
    if owners.is_empty() {
        ui.weak(tr("V's inventory has no stackable items in this save. Other values: use Value search with a number you know."));
        return;
    }
    panel(ui, "Inventory", |ui| {
        let labels: Vec<String> = owners.iter().map(|o| if o == "V" { tr("V's inventory").to_string() } else { tr("Stash").to_string() }).collect();
        let o = if owners.len() > 1 { tabs(ui, "cp_owner", &labels) } else { 0 };
        let base = join("", &owners[o]);
        let present: Vec<String> = groups
            .iter()
            .filter(|g| matches!(cx.get(&join(&base, g)), Some(Value::Object(m)) if !m.is_empty()))
            .map(|g| g.to_string())
            .collect();
        if present.is_empty() {
            ui.weak(tr("No stackable items here."));
            return;
        }
        let t = tabs(ui, &format!("cp_group{o}"), &present);
        let list = join(&base, &present[t]);
        let q = filter_box(ui, "cp_items_q", tr("Type to filter…"));
        let mut rows: Vec<(String, String)> = match cx.get(&list) {
            Some(Value::Object(m)) => m.keys().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(|k| (k.clone(), join(&list, k))).collect(),
            _ => vec![],
        };
        rows.sort_by_key(|(k, _)| k.to_lowercase());
        egui::ScrollArea::vertical().show_list(ui, ("cp_items_s", o, t), 380.0, |ui| value_rows(ui, cx, &format!("cp_it{o}_{t}"), &rows));
        match present[t].as_str() {
            AMMO => {
                ui.weak(tr("V carries at most 1,000 handgun and heavy ammo, 200 shotgun and 100 sniper ammo."));
            }
            QUEST => {
                ui.weak(tr("Shown only: the story checks for these, so their counts aren't changed."));
            }
            _ => {}
        }
        ui.weak(tr("Each item's count. Only items V already has are listed; crafting specs and items without a known name are left out."));
    });
}

// ------------------------------------------------------------------ Palworld (player file)

pub fn palworld(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 170, 210);
    hero(ui, accent, "Palworld", "Player", |ui| {
        cx.tile(ui, "Technology points", "/SaveData/TechnologyPoint", accent);
        cx.tile(ui, "Ancient technology points", "/SaveData/bossTechnologyPoint", accent);
        cx.tile(ui, "Lifmunk effigies", "/SaveData/RecordData/RelicPossessNum", accent);
    });
    let rows: Vec<(String, String)> = match cx.get("/SaveData/RecordData") {
        Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.is_number()).map(|(k, _)| (words(k), join("/SaveData/RecordData", k))).collect(),
        _ => vec![],
    };
    if !rows.is_empty() {
        panel(ui, "Records", |ui| {
            value_rows(ui, cx, "pal_rec", &rows);
            ui.weak(tr("Counters the game keeps for this player (captures, dungeons, effigies). Level and Pals are in Level.sav in the world folder."));
        });
    }
}

// ------------------------------------------------------------------ Persona 3 Reload

pub fn p3r(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(40, 150, 230);
    // Episode Aigis is hers from the start; The Journey is the protagonist's.
    let leader = if cx.get("/Aigis/Yen").is_some() { "Aigis" } else { "Protagonist" };
    let own = join("/Party", leader);
    hero(ui, accent, "Persona 3 Reload", leader, |ui| {
        cx.tile(ui, "Yen", &format!("/{leader}/Yen"), accent);
        cx.tile(ui, "Level", &join(&own, "Level"), accent);
        cx.tile(ui, "Experience", &join(&own, "Experience"), accent);
        cx.tile(ui, "HP", &join(&own, "HP"), accent);
        cx.tile(ui, "SP", &join(&own, "SP"), accent);
    });
    let bonds = cx.get("/Social stats").is_some();
    let mut pages = vec!["Party".to_string(), "Personas".into(), "Compendium".into()];
    if bonds {
        pages.push("Social Links and stats".into());
    }
    pages.push("Items".into());
    match super::pages(ui, "p3r_tab", &pages) {
        0 => p3r_party(ui, cx, leader),
        1 => persona_stock(ui, cx, "p3r", tr("Pick a Persona for any slot, empty ones included, and it arrives as it starts out, with its own level, stats and skills. DLC Personas are listed once the save has them.")),
        2 => persona_compendium(ui, cx, "", accent),
        3 if bonds => p3r_bonds(ui, cx),
        _ => p3r_items(ui, cx),
    }
}

fn p3r_party(ui: &mut Ui, cx: &mut GameCtx, leader: &str) {
    if cx.get("/Difficulty").is_some() {
        panel(ui, "Difficulty", |ui| {
            let levels = ["Peaceful", "Easy", "Normal", "Hard", "Merciless"].map(|n| (n, Value::from(n)));
            cx.difficulty(ui, "Difficulty", "/Difficulty", &levels);
        });
    }
    let party: Vec<(String, String)> = keys_of(cx, "/Party").into_iter().filter(|k| k != leader).map(|k| (k.clone(), join("/Party", &k))).collect();
    if party.is_empty() {
        return;
    }
    panel(ui, "Party", |ui| {
        persona_numbers(ui, cx, "p3r_party", &party, true);
        ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
    });
    panel(ui, "Skills", |ui| persona_names(ui, cx, "p3r_party_skills", &party, false));
}

/// The carried Personas under `/Personas`: level and stats, then who they are and their skills.
fn persona_stock(ui: &mut Ui, cx: &mut GameCtx, id: &str, note: &str) {
    let (slots, filled) = persona_slots(cx, "/Personas");
    if !filled.is_empty() {
        panel(ui, "Level and stats", |ui| {
            persona_numbers(ui, cx, &format!("{id}_personas"), &filled, false);
            ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
        });
    }
    panel(ui, "Personas and skills", |ui| {
        persona_names(ui, cx, &format!("{id}_names"), &slots, false);
        ui.weak(note); // i18n-ok: translated by the caller
    });
}

fn social_links(ui: &mut Ui, cx: &mut GameCtx, id: &str, note: &str) {
    let rows: Vec<(String, String)> = keys_of(cx, "/Social links").into_iter().map(|k| (k.clone(), join("/Social links", &k))).collect();
    if !rows.is_empty() {
        panel(ui, "Social Links", |ui| {
            value_rows(ui, cx, id, &rows);
            ui.weak(note); // i18n-ok: translated by the caller
        });
    }
}

fn p3r_bonds(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, "Social stats", |ui| {
        let rows: Vec<(String, String)> = ["Academics", "Charm", "Courage"].iter().map(|s| (s.to_string(), join("/Social stats", s))).collect();
        value_rows(ui, cx, "p3r_soc", &rows);
        ui.weak(tr("Points in each stat. The top rank needs 230 in Academics, 100 in Charm and 80 in Courage."));
    });
    social_links(ui, cx, "p3r_links", tr("Only the links you have started are listed. Raising a rank skips its scenes."));
}

fn p3r_items(ui: &mut Ui, cx: &mut GameCtx) {
    const ORDER: [&str; 9] = ["Consumables", "Materials", "Skill cards", "Weapons", "Armour", "Footwear", "Accessories", "Costumes", "Event items"];
    persona_items(ui, cx, "", "p3r_items", &ORDER, tr("How many of each item you carry, up to 99. Costumes are 0 or 1. Event items are shown, not changed."));
}

// ------------------------------------------------------------------ Persona 4 Golden

/// The item categories of the Persona 4 Golden save, listed so their names are translated.
#[allow(dead_code)] // read by the translation test
const P4G_CATEGORIES: [&str; 5] = [crate::i18n::tx("Skill cards"), crate::i18n::tx("Books"), crate::i18n::tx("Bugs"), crate::i18n::tx("Costumes"), crate::i18n::tx("Shelf items")];

pub fn p4g(ui: &mut Ui, cx: &mut GameCtx) {
    // The PlayStation 2 original has no skill cards.
    let title = if cx.get("/Items/Skill cards").is_some() { "Persona 4 Golden" } else { "Persona 4" };
    let accent = Color32::from_rgb(230, 190, 30);
    hero(ui, accent, title, "Protagonist", |ui| {
        cx.tile(ui, "Yen", "/Protagonist/Yen", accent);
        cx.tile(ui, "Level", "/Protagonist/Level", accent);
        cx.tile(ui, "Experience", "/Protagonist/Experience", accent);
        cx.tile(ui, "HP", "/Protagonist/HP", accent);
        cx.tile(ui, "SP", "/Protagonist/SP", accent);
    });
    let pages = ["Party".to_string(), "Personas".into(), "Compendium".into(), "Social Links and stats".into(), "Items".into()];
    match super::pages(ui, "p4g_tab", &pages) {
        0 => p4g_party(ui, cx),
        1 => persona_stock(ui, cx, "p4g", tr("Pick a Persona for any slot, empty ones included, and it arrives as it starts out, with its own level, stats and skills.")),
        2 => persona_compendium(ui, cx, "", accent),
        3 => p4g_bonds(ui, cx),
        _ => {
            const ORDER: [&str; 11] = ["Consumables", "Materials", "Skill cards", "Books", "Vegetables", "Fish", "Bugs", "Minerals", "Armor", "Accessories", "Costumes"];
            persona_items(ui, cx, "", "p4g_items", &ORDER, tr("The count of each item you can carry, from 0 to 99. Key items are left out."));
        }
    }
}

fn p4g_party(ui: &mut Ui, cx: &mut GameCtx) {
    let party: Vec<(String, String)> = keys_of(cx, "/Party").into_iter().map(|k| (k.clone(), join("/Party", &k))).collect();
    if party.is_empty() {
        return;
    }
    panel(ui, "Party", |ui| {
        persona_numbers(ui, cx, "p4g_party", &party, true);
        ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
        ui.weak(tr("Friends who haven't joined yet are listed too. The game may set them again when they join."));
    });
    panel(ui, "Skills", |ui| persona_names(ui, cx, "p4g_party_skills", &party, false));
}

fn p4g_bonds(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, "Social stats", |ui| {
        let rows: Vec<(String, String)> = ["Knowledge", "Courage", "Diligence", "Understanding", "Expression"].iter().map(|s| (s.to_string(), join("/Social stats", s))).collect();
        value_rows(ui, cx, "p4g_soc", &rows);
        ui.weak(tr("Points in each social stat; the game works out the rank from them (0 to 999)."));
    });
    social_links(ui, cx, "p4g_links", tr("Only the links you have started are listed. The ranks the story raises are shown, not changed. Raising a rank skips its scenes."));
}

// ------------------------------------------------------------------ Persona 5 Strikers

pub fn p5s(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(220, 30, 40);
    let slots: Vec<String> = keys_of(cx, "").into_iter().filter(|k| cx.get(&join(&join("", k), "Money")).is_some()).collect();
    if slots.is_empty() {
        return;
    }
    let names: Vec<String> = slots.iter().map(|s| trf("Save slot {0}", &[&s.trim_start_matches(|c: char| !c.is_ascii_digit())])).collect();
    let t = tabs(ui, "p5s_slot", &names);
    let base = join("", &slots[t]);
    hero(ui, accent, "Persona 5 Strikers", &names[t], |ui| {
        cx.tile(ui, "Money", &join(&base, "Money"), accent);
        cx.tile(ui, "Persona points", &join(&base, "Persona points"), accent);
        cx.tile(ui, "Unspent BOND points", &join(&base, "Unspent BOND points"), accent);
    });
    // Without its party and Personas a slot still has its items.
    let mut pages = vec!["Items".to_string()];
    if cx.get(&join(&base, "Personas")).is_some() {
        pages.splice(0..0, ["Party".to_string(), "Personas".into(), "Compendium".into()]);
    }
    match pages[super::pages(ui, "p5s_tab", &pages)].as_str() {
        "Party" => p5s_party(ui, cx, &base),
        "Personas" => p5s_personas(ui, cx, &base),
        "Compendium" => persona_compendium(ui, cx, &base, accent),
        _ => {
            const ORDER: [&str; 9] = ["Consumables", "Ailment remedies", "Incenses", "Cooking ingredients", "Skill cards", "Weapons", "Armour", "Accessories", "Treasures"];
            persona_items(ui, cx, &base, "p5s_items", &ORDER, tr("How many of each item you carry, up to 99. Equipped gear isn't counted."));
        }
    }
}

/// The item categories of the Persona 5 Strikers save, listed so their names are translated.
#[allow(dead_code)] // read by the translation test
const P5S_CATEGORIES: [&str; 2] = [crate::i18n::tx("Cooking ingredients"), crate::i18n::tx("Ailment remedies")];

fn p5s_party(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let list = join(base, "Party");
    let party: Vec<(String, String)> = keys_of(cx, &list).into_iter().map(|k| (crate::i18n::tr_any(&k).to_string(), join(&list, &k))).collect();
    panel(ui, "Party", |ui| {
        p5s_levels(ui, cx, "p5s_party", &party);
        ui.weak(tr("Setting a level also sets the experience it starts at. Futaba always has the protagonist's level."));
    });
    let others: Vec<(String, String)> = party.into_iter().filter(|(_, p)| cx.get(&join(p, "Skill 1")).is_some()).collect();
    panel(ui, "Skills", |ui| persona_names(ui, cx, "p5s_party_skills", &others, false));
}

fn p5s_personas(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let list = join(base, "Carried");
    let slots: Vec<(String, String)> = keys_of(cx, &list).into_iter().map(|k| (cx.text(&join(&list, &k)).unwrap_or_default(), join(&list, &k))).collect();
    let all = join(base, "Personas");
    let mut held: Vec<(String, String)> = slots.iter().filter(|(n, _)| n != "None").map(|(n, _)| (n.clone(), join(&all, n))).collect();
    if slots.is_empty() {
        // The list couldn't be read: every Persona's level and skills instead.
        held = keys_of(cx, &all).into_iter().map(|n| (n.clone(), join(&all, &n))).collect();
    }
    let carried = |ui: &mut Ui, cx: &mut GameCtx| {
        ui.horizontal_wrapped(|ui| {
            // The filled places and the next empty one.
            for (_, p) in slots.iter().take(held.len() + 1) {
                cx.compact(ui, p, 150.0);
            }
        });
        ui.weak(tr("Pick a Persona in the empty place to add it, or None to let the last one go. The one in use has to stay."));
    };
    if !slots.is_empty() {
        panel(ui, "Personas you carry", |ui| carried(ui, cx));
    }
    panel(ui, "Level and skills", |ui| {
        let skills = skill_widths(ui, cx, held.iter().map(|(_, p)| p.as_str()));
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("p5s_personas_s").show_wide(ui, |ui| {
            egui::Grid::new("p5s_personas").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Persona"));
                ui.strong(tr("Level"));
                ui.strong(tr("Experience"));
                for i in 1..=8 {
                    ui.strong(trf("Skill {0}", &[&i]));
                }
                ui.end_row();
                for (name, p) in &held {
                    ui.label(name); // i18n-ok: a name from the game
                    cx.compact(ui, &join(p, "Level"), 44.0);
                    cx.compact(ui, &join(p, "Experience"), 90.0);
                    for i in 1..=8 {
                        cx.compact(ui, &join(p, &format!("Skill {i}")), skills[i - 1]);
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Setting a level also sets the experience it starts at. Skills fill up from the first slot, and only the last one can be removed."));
    });
}

fn p5s_levels(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)]) {
    egui::Grid::new(id).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
        ui.label("");
        ui.strong(tr("Persona"));
        ui.strong(tr("Level"));
        ui.strong(tr("Experience"));
        ui.end_row();
        for (label, p) in rows {
            ui.label(label); // i18n-ok: a name from the save, or already translated
            ui.label(cx.text(&join(p, "Persona")).unwrap_or_default()); // i18n-ok: a name from the game
            cx.compact(ui, &join(p, "Level"), 44.0);
            cx.compact(ui, &join(p, "Experience"), 90.0);
            ui.end_row();
        }
    });
}

// ------------------------------------------------------------------ Final Fantasy X-2

/// The AP rows of one ability list, with a button that fills them all.
fn ap_rows(ui: &mut Ui, cx: &mut GameCtx, id: &str, all: &str) {
    // The most a row accepts is what the ability costs.
    let costs: Vec<(String, String, i64)> = keys_of(cx, all)
        .into_iter()
        .map(|k| {
            let p = join(all, &k);
            let cost = cx.tree.and_then(|t| t.range(&p)).and_then(|(_, hi)| hi.as_f64()).unwrap_or(0.0) as i64;
            (k, p, cost)
        })
        .collect();
    let left: Vec<&(String, String, i64)> = costs.iter().filter(|(_, p, cost)| cx.int(p).is_some_and(|v| v < *cost)).collect();
    if !left.is_empty() && super::quick_button(ui, tr("Learn all abilities"), "") {
        for (_, p, cost) in left {
            cx.set(p, Value::from(*cost));
        }
    }
    let rows: Vec<(String, String)> = costs.into_iter().map(|(k, p, _)| (k, p)).collect();
    value_rows(ui, cx, id, &rows);
    ui.weak(tr("AP earned toward each ability. It is learned once the number is full."));
}

pub fn ffx2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(220, 80, 140);
    hero(ui, accent, "Final Fantasy X-2", "Gullwings", |ui| {
        cx.tile(ui, "Gil", "/Gullwings/Gil", accent);
    });
    const COLS: [&str; 14] = ["Level", "Experience", "HP", "Max HP", "MP", "Max MP", "Strength", "Defense", "Magic", "Magic defense", "Agility", "Accuracy", "Evasion", "Luck"];
    // Saves of the American PlayStation 2 release keep no level.
    let cols: Vec<&str> = COLS.into_iter().filter(|k| cx.get(&format!("/Party/Yuna/{k}")).is_some()).collect();
    panel(ui, "Party", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ffx2_scroll").show_wide(ui, |ui| {
            egui::Grid::new("ffx2_party").num_columns(cols.len() + 1).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                for h in &cols {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for m in ["Yuna", "Rikku", "Paine"] {
                    let p = join("/Party", m);
                    ui.label(m); // i18n-ok: a name or value from the save, or already translated
                    for &k in &cols {
                        cx.compact(ui, &join(&p, k), if k == "Experience" { 80.0 } else { 52.0 });
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Stats are the base values before the dressphere and accessories."));
    });
    panel(ui, tr("Abilities"), |ui| {
        let members: Vec<String> = ["Yuna", "Rikku", "Paine"].map(String::from).to_vec();
        let base = join("/Abilities", &members[super::name_tabs(ui, "ffx2_ap_who", &members)]);
        let dresses = keys_of(cx, &base);
        if dresses.is_empty() {
            return;
        }
        let all = join(&base, &dresses[super::name_tabs(ui, "ffx2_ap_dress", &dresses)]);
        ap_rows(ui, cx, "ffx2_ap", &all);
    });
    for (group, title, id, hint) in [("/Items", tr("Items"), "ffx2_items", tr("e.g. potion")), ("/Accessories", tr("Accessories"), "ffx2_accessories", tr("e.g. ribbon"))] {
        let rows: Vec<(String, String)> = keys_of(cx, group).into_iter().map(|k| (k.clone(), join(group, &k))).collect();
        if rows.is_empty() {
            continue;
        }
        panel(ui, title, |ui| {
            let q = filter_box(ui, id, hint);
            let shown: Vec<(String, String)> = rows.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, id, 320.0, |ui| value_rows(ui, cx, id, &shown));
            ui.weak(tr("Only what you already have is listed, up to 99 of each."));
        });
    }
    let dresspheres: Vec<(String, String)> = keys_of(cx, "/Dresspheres").into_iter().map(|k| (k.clone(), join("/Dresspheres", &k))).collect();
    if !dresspheres.is_empty() {
        panel(ui, tr("Dresspheres"), |ui| {
            value_rows(ui, cx, "ffx2_dresspheres", &dresspheres);
            ui.weak(tr("How many of each dressphere you hold. At 0 you don't have it."));
        });
    }
    let grids = keys_of(cx, "/Garment grids");
    if !grids.is_empty() {
        panel(ui, tr("Garment grids"), |ui| {
            let q = filter_box(ui, "ffx2_grids", tr("e.g. First Steps"));
            ui.horizontal_wrapped(|ui| {
                for k in grids.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)) {
                    cx.chip(ui, k, &join("/Garment grids", k), accent);
                }
            });
            ui.weak(tr("A garment grid that is switched on is yours. Leave on any that someone is wearing."));
        });
    }
}

// ------------------------------------------------------------------ Persona 5 Royal

pub fn p5r(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(220, 30, 40);
    hero(ui, accent, "Persona 5 Royal", "Joker", |ui| {
        cx.tile(ui, "Money", "/Joker/Money", accent);
        cx.tile(ui, "Level", "/Joker/Level", accent);
        cx.tile(ui, "Experience", "/Joker/Experience", accent);
        cx.tile(ui, "HP", "/Joker/HP", accent);
        cx.tile(ui, "SP", "/Joker/SP", accent);
    });
    let pages = ["Phantom Thieves".to_string(), "Compendium".into(), "Confidants and social stats".into(), "Items".into()];
    match super::pages(ui, "p5r_tab", &pages) {
        0 => p5r_party(ui, cx),
        1 => persona_compendium(ui, cx, "", accent),
        2 => p5r_bonds(ui, cx),
        _ => p5r_items(ui, cx),
    }
}

/// A Persona game's compendium (in `base`): a chip per Persona, on when it's registered.
fn persona_compendium(ui: &mut Ui, cx: &mut GameCtx, base: &str, accent: Color32) {
    let list = join(base, "Compendium");
    let mut all = keys_of(cx, &list);
    all.sort_by_key(|k| k.to_lowercase());
    if all.is_empty() {
        return;
    }
    let left: Vec<String> = all.iter().map(|k| join(&list, k)).filter(|p| !cx.flag(p) && cx.can_edit(p)).collect();
    if super::quick_action(ui, tr("Register every Persona"), tr("Fills the compendium. Personas you already have there keep their level and skills."), !left.is_empty(), tr("Every Persona is already registered.")) {
        for p in &left {
            cx.set(p, Value::Bool(true));
        }
    }
    let on = all.iter().filter(|k| cx.flag(&join(&list, k))).count();
    panel(ui, &trf("Compendium ({0} of {1})", &[&on, &all.len()]), |ui| {
        let q = filter_box(ui, "persona_compendium_q", tr("e.g. Jack Frost"));
        let shown: Vec<&String> = all.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).collect();
        if shown.is_empty() {
            ui.weak(tr("None match."));
        }
        egui::ScrollArea::vertical().show_list(ui, "persona_compendium", 420.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                for k in shown {
                    cx.chip_as_is(ui, k, &join(&list, k), accent);
                }
            });
        });
        ui.weak(tr("Click a Persona to register it as it starts out, ready to summon from the compendium. The ones already registered stay as they are."));
    });
}

fn p5r_bonds(ui: &mut Ui, cx: &mut GameCtx) {
    let social: Vec<(String, String)> = ["Knowledge", "Charm", "Proficiency", "Guts", "Kindness"]
        .iter()
        .filter(|k| cx.get(&join("/Social stats", k)).is_some())
        .map(|k| (crate::i18n::tr_any(k).to_string(), join("/Social stats", k)))
        .collect();
    if !social.is_empty() {
        panel(ui, "Social stats", |ui| {
            value_rows(ui, cx, "p5r_social", &social);
            ui.weak(tr("Points in each social stat; the game works out the rank from them (0 to 999)."));
        });
    }
    let who = keys_of(cx, "/Confidants");
    if !who.is_empty() {
        panel(ui, "Confidants", |ui| {
            egui::ScrollArea::vertical().show_list(ui, "p5r_conf_s", 360.0, |ui| {
                egui::Grid::new("p5r_conf").striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    ui.strong(tr("Rank"));
                    ui.strong(tr("Points"));
                    ui.end_row();
                    for w in &who {
                        let base = join("/Confidants", w);
                        ui.label(w); // i18n-ok: a name from the game
                        cx.compact(ui, &join(&base, "Rank"), 52.0);
                        cx.compact(ui, &join(&base, "Points"), 60.0);
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("Only Confidants already met are listed. Ranks go to 10; ranks the story raises (Igor, Morgana, Caroline and Justine, Mishima, Yoshida and Sae) are shown, not changed. Raising a rank skips its scenes and the abilities they give may not unlock."));
        });
    }
}

fn p5r_items(ui: &mut Ui, cx: &mut GameCtx) {
    const ORDER: [&str; 9] = ["Consumables", "Materials and treasures", "Skill cards", "Melee weapons", "Guns", "Armour", "Accessories", "Outfits", "Key items"];
    crafting::offer(Game::P5r, ui, cx);
    persona_items(ui, cx, "", "p5r_items", &ORDER, tr("How many of each item you carry (up to 99; outfits 0 or 1). Key items are shown, not changed. Items the name list doesn't know show by their item number."));
}

/// The bag in `base`: a tab per kind of item in `order`, a filter and a count for each item.
fn persona_items(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str, order: &[&str], note: &str) {
    let bag = join(base, "Items");
    let mut parts: Vec<String> = keys_of(cx, &bag).into_iter().filter(|k| !keys_of(cx, &join(&bag, k)).is_empty()).collect();
    if parts.is_empty() {
        return;
    }
    // Keep the game's order of the lists rather than A-Z.
    parts.sort_by_key(|p| order.iter().position(|o| o == p).unwrap_or(order.len()));
    panel(ui, "Items", |ui| {
        let names: Vec<String> = parts
            .iter()
            .map(|p| match p.strip_suffix(" weapons") {
                Some("Protagonist") => trf("{0} weapons", &[&tr("Protagonist")]),
                Some(who) if cx.get(&join("/Party", who)).is_some() => trf("{0} weapons", &[&who]),
                _ => crate::i18n::tr_any(p).to_string(),
            })
            .collect();
        let t = tabs(ui, id, &names);
        let base = join(&bag, &parts[t]);
        let q = filter_box(ui, &format!("{id}_q"), tr("Type to filter…"));
        let held = egui::Id::new((id, "held"));
        let mut only = ui.data(|d| d.get_temp::<bool>(held)).unwrap_or(false);
        if ui.checkbox(&mut only, tr("Only items you have")).changed() {
            ui.data_mut(|d| d.insert_temp(held, only));
        }
        let rows: Vec<(String, String)> = match cx.get(&base) {
            Some(Value::Object(m)) => m
                .iter()
                .filter(|(k, v)| (q.is_empty() || k.to_lowercase().contains(&q)) && (!only || v.as_u64() != Some(0)))
                .map(|(k, _)| (k.clone(), join(&base, k)))
                .collect(),
            _ => vec![],
        };
        egui::ScrollArea::vertical().show_list(ui, (id, "s", t), 380.0, |ui| value_rows(ui, cx, &format!("{id}_{t}"), &rows));
        ui.weak(note); // i18n-ok: translated by the caller
    });
}

/// Whether a Persona slot holds nothing.
fn persona_empty(cx: &GameCtx, base: &str) -> bool {
    cx.text(&join(base, "Persona")).is_some_and(|t| t == "None")
}

/// Level, experience and stats of Personas, one per row; with `hp` those of the member the
/// record at `base` belongs to as well (`base` itself, or what holds its `/Persona`).
fn persona_numbers(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)], hp: bool) {
    const STATS: [&str; 7] = ["Level", "Experience", "Strength", "Magic", "Endurance", "Agility", "Luck"];
    egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt((id, "s")).show_wide(ui, |ui| {
        egui::Grid::new(id).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
            ui.label("");
            if hp {
                ui.strong(tr("HP"));
                ui.strong(tr("SP"));
            }
            for h in STATS {
                ui.strong(crate::i18n::tr_any(h));
            }
            ui.end_row();
            for (label, base) in rows {
                ui.label(label); // i18n-ok: a name or value from the save, or already translated
                if hp {
                    let who = base.trim_end_matches("/Persona");
                    for k in ["HP", "SP"] {
                        if cx.get(&join(who, k)).is_some() {
                            cx.compact(ui, &join(who, k), 52.0);
                        } else {
                            ui.label("");
                        }
                    }
                }
                for k in STATS {
                    if cx.get(&join(base, k)).is_some() {
                        cx.compact(ui, &join(base, k), if k == "Experience" { 90.0 } else { 44.0 });
                    } else {
                        ui.label("");
                    }
                }
                ui.end_row();
            }
        });
    });
}

/// How wide each of the eight skill columns is, so that its drop-downs line up.
fn skill_widths<'p>(ui: &Ui, cx: &GameCtx, bases: impl Iterator<Item = &'p str> + Clone) -> [f32; 8] {
    std::array::from_fn(|i| {
        let paths: Vec<String> = bases.clone().map(|b| join(b, &format!("Skill {}", i + 1))).collect();
        cx.choice_width(ui, paths.iter().map(String::as_str)).unwrap_or(0.0).max(90.0)
    })
}

/// Who each Persona is, its trait (Persona 5 Royal) and its eight skills.
fn persona_names(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(String, String)], traits: bool) {
    let skills = skill_widths(ui, cx, rows.iter().map(|(_, p)| p.as_str()));
    let [persona_w, trait_w] = ["Persona", "Trait"].map(|k| {
        let paths: Vec<String> = rows.iter().map(|(_, p)| join(p, k)).collect();
        cx.choice_width(ui, paths.iter().map(String::as_str)).unwrap_or(0.0).max(150.0)
    });
    egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt((id, "s")).show_wide(ui, |ui| {
        egui::Grid::new(id).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label("");
            ui.strong(tr("Persona"));
            if traits {
                ui.strong(tr("Trait"));
            }
            for i in 1..=8 {
                ui.strong(trf("Skill {0}", &[&i]));
            }
            ui.end_row();
            for (label, base) in rows {
                ui.label(label); // i18n-ok: a name or value from the save, or already translated
                cx.compact(ui, &join(base, "Persona"), persona_w);
                if !persona_empty(cx, base) {
                    if traits {
                        cx.compact(ui, &join(base, "Trait"), trait_w);
                    }
                    for i in 1..=8 {
                        cx.compact(ui, &join(base, &format!("Skill {i}")), skills[i - 1]);
                    }
                }
                ui.end_row();
            }
        });
    });
}

/// The carried Personas under `base` as rows: every slot, and the filled ones labelled with
/// the Persona in them ("01 Arsene").
fn persona_slots(cx: &GameCtx, base: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let slots: Vec<(String, String)> = keys_of(cx, base).into_iter().filter(|k| k.starts_with("Persona ")).map(|k| (k.clone(), join(base, &k))).collect();
    let filled = slots
        .iter()
        .filter(|(_, p)| !persona_empty(cx, p))
        .map(|(k, p)| (format!("{} {}", k.trim_start_matches("Persona "), cx.text(&join(p, "Persona")).unwrap_or_default()), p.clone()))
        .collect();
    (slots, filled)
}

fn p5r_party(ui: &mut Ui, cx: &mut GameCtx) {
    let party: Vec<(String, String)> = ["Ryuji", "Morgana", "Ann", "Yusuke", "Makoto", "Haru", "Futaba", "Akechi", "Kasumi"]
        .iter()
        .filter(|w| cx.get(&format!("/{w}/Persona")).is_some())
        .map(|w| (w.to_string(), format!("/{w}/Persona")))
        .collect();
    panel(ui, "Party", |ui| {
        persona_numbers(ui, cx, "p5r_party", &party, true);
        ui.weak(tr("A party member's level and stats are their Persona's."));
    });
    let (slots, filled) = persona_slots(cx, "/Joker");
    if !filled.is_empty() {
        panel(ui, "Joker's Personas", |ui| {
            persona_numbers(ui, cx, "p5r_personas", &filled, false);
            ui.weak(tr("Setting a level also sets the experience it starts at. Stats stay as they are."));
        });
    }
    let named = [party, slots].concat();
    if !named.is_empty() {
        panel(ui, "Personas, traits and skills", |ui| {
            persona_names(ui, cx, "p5r_names", &named, true);
            ui.weak(tr("Pick a Persona for one of Joker's slots, empty ones included, and it arrives as it starts out: level, stats, trait and skills. For the others only the name changes."));
        });
    }
}

// ------------------------------------------------------------------ Final Fantasy X

pub fn ffx(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 140, 220);
    hero(ui, accent, "Final Fantasy X", "Party", |ui| {
        cx.tile(ui, "Gil", "/Party/Gil", accent);
    });
    const COLS: [&str; 12] = ["HP", "Max HP", "MP", "Max MP", "Strength", "Defense", "Magic", "Magic defense", "Agility", "Luck", "Evasion", "Accuracy"];
    const BASE: [&str; 10] = [
        "Base max HP", "Base max MP", "Base strength", "Base defense", "Base magic", "Base magic defense", "Base agility", "Base luck",
        "Base evasion", "Base accuracy",
    ];
    const GROW: [&str; 4] = ["AP", "Sphere levels", "Overdrive gauge", "Overdrive mode"];
    let pages = ["Party".to_string(), "Abilities".into(), "Overdrives".into(), "Items".into(), "Equipment".into(), "Monster Arena".into()];
    match super::pages(ui, "ffx_tab", &pages) {
        0 => {
            for group in ["Characters", "Aeons"] {
                let who = keys_of(cx, &join("", group));
                if who.is_empty() {
                    continue;
                }
                for (title, cols) in [(group.to_string(), &COLS[..]), (trf("{0}: without equipment", &[&crate::i18n::tr_any(group)]), &BASE[..]), (trf("{0}: growth", &[&crate::i18n::tr_any(group)]), &GROW[..])] {
                    panel(ui, &title, |ui| {
                        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt(("ffx_s", &title)).show_wide(ui, |ui| {
                            egui::Grid::new(("ffx_g", &title)).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                                ui.label("");
                                for h in cols {
                                    ui.strong(tr_any(COLS.iter().find(|c| c.eq_ignore_ascii_case(h.trim_start_matches("Base "))).unwrap_or(h)));
                                }
                                ui.end_row();
                                for w in &who {
                                    let p = join(&join("", group), w);
                                    ui.label(w); // i18n-ok: a name or value from the save, or already translated
                                    for k in cols {
                                        let w = if k.contains("mode") { 110.0 } else if k.contains("HP") || *k == "AP" { 72.0 } else { 46.0 };
                                        if cx.get(&join(&p, k)).is_some() {
                                            cx.compact(ui, &join(&p, k), w);
                                        } else {
                                            ui.label("");
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                        });
                    });
                }
            }
            ui.weak(tr("Stats are as the Sphere Grid has raised them (255 is the most). HP above 9999 needs Break HP Limit. The game works the totals out again from the \"without equipment\" numbers, so change both. Sphere levels are the moves left to spend on the Sphere Grid."));
        }
        1 => ffx_flags(ui, cx, "/Abilities", tr("ability"), accent, true),
        2 => {
            ffx_flags(ui, cx, "/Overdrives", tr("overdrive"), accent, false);
            ffx_flags(ui, cx, "/Overdrive modes", tr("overdrive mode"), accent, false);
        }
        3 => {
            panel(ui, "Items", |ui| {
                let slots = keys_of(cx, "/Items");
                if super::quick_button(ui, tr("Set every stack to 99"), tr("Raises the count of each item you already hold to 99.")) {
                    for s in &slots {
                        let p = join("/Items", s);
                        if cx.text(&join(&p, "Item")).is_some_and(|t| t != "(empty)") {
                            cx.set(&join(&p, "Count"), Value::from(99));
                        }
                    }
                }
                let cols = ((ui.available_width() / 330.0).floor() as usize).clamp(1, 3);
                let per = slots.len().div_ceil(cols).max(1);
                ui.columns(cols, |cs| {
                    for (c, chunk) in slots.chunks(per).enumerate() {
                        let ui = &mut cs[c];
                        egui::Grid::new(("ffx_items", c)).striped(true).spacing([8.0, 3.0]).show(ui, |ui| {
                            for s in chunk {
                                let p = join("/Items", s);
                                ui.weak(s.trim_start_matches("Slot "));
                                cx.compact(ui, &join(&p, "Item"), 190.0);
                                cx.compact(ui, &join(&p, "Count"), 46.0);
                                ui.end_row();
                            }
                        });
                    }
                });
                ui.weak(tr("Pick an item for an empty slot and give it a count to add it. Keep each item in one slot only."));
            });
            let keys = keys_of(cx, "/Key items");
            if !keys.is_empty() {
                panel(ui, "Key items", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for k in &keys {
                            cx.chip(ui, k, &join("/Key items", k), accent);
                        }
                    });
                    ui.weak(tr("Story items: holding one early doesn't play the scene that normally gives it. The Al Bhed primers aren't listed."));
                });
            }
        }
        4 => ffx_gear(ui, cx),
        _ => {
            panel(ui, "Monster Arena", |ui| {
                let regions = keys_of(cx, "/Monster Arena");
                if super::quick_button(ui, tr("Capture 10 of every fiend"), tr("Sets every area's fiends to 10 captured. The arena's own creations are left alone.")) {
                    for r in &regions {
                        if r.contains("Conquest") || r == "Original" {
                            continue;
                        }
                        for m in keys_of(cx, &join("/Monster Arena", r)) {
                            cx.set(&join(&join("/Monster Arena", r), &m), Value::from(10));
                        }
                    }
                }
                for r in &regions {
                    let base = join("/Monster Arena", r);
                    let rows: Vec<(String, String)> = keys_of(cx, &base).into_iter().map(|m| (m.clone(), join(&base, &m))).collect();
                    egui::CollapsingHeader::new(r).id_salt(("ffx_arena", r)).show(ui, |ui| value_rows(ui, cx, &format!("ffx_arena_{r}"), &rows));
                }
                ui.weak(tr("How many of each fiend the Monster Arena holds (10 at most). The conquest and original entries are the arena's creations: 1 means unlocked."));
            });
        }
    }
}

/// Final Fantasy X: one party member's weapons and armor, with their slots and abilities.
fn ffx_gear(ui: &mut Ui, cx: &mut GameCtx) {
    let who = keys_of(cx, "/Add equipment");
    let who = if who.is_empty() { keys_of(cx, "/Equipment") } else { who };
    if who.is_empty() {
        return;
    }
    panel(ui, "Equipment", |ui| {
        let who = &who[super::name_tabs(ui, "ffx_gear_who", &who).min(who.len() - 1)];
        for kind in ["Weapons", "Armor"] {
            ui.add_space(6.0);
            ui.strong(crate::i18n::tr_any(kind));
            let base = format!("/Equipment/{who}/{kind}");
            let pieces = keys_of(cx, &base);
            egui::ScrollArea::horizontal().id_salt(("ffx_gear_s", kind)).show_wide(ui, |ui| {
                egui::Grid::new(("ffx_gear", who, kind)).num_columns(6).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    ui.strong(tr("Slots"));
                    for n in 1..5 {
                        ui.strong(trf("Ability {0}", &[&n]));
                    }
                    ui.end_row();
                    for piece in &pieces {
                        let p = join(&base, piece);
                        ui.horizontal(|ui| {
                            let (slot, name) = piece.split_once(' ').unwrap_or(("", piece));
                            ui.weak(slot); // i18n-ok: a number
                            ui.label(name); // i18n-ok: a name or value from the save, or already translated
                            if cx.flag(&join(&p, "Worn")) {
                                ui.weak(tr("Equipped"));
                            }
                        });
                        cx.compact(ui, &join(&p, "Slots"), 40.0);
                        for n in 1..5 {
                            cx.compact(ui, &join(&p, &format!("Ability {n}")), 180.0);
                        }
                        // A piece needs a slot for each ability it carries.
                        let used = (1..5).filter(|n| cx.text(&join(&p, &format!("Ability {n}"))).is_some_and(|t| t != "Empty")).count();
                        if cx.modified(&p) && cx.num(&join(&p, "Slots")).is_some_and(|s| s < used as f64) {
                            cx.set(&join(&p, "Slots"), Value::from(used));
                        }
                        ui.end_row();
                    }
                });
            });
            let add = format!("/Add equipment/{who}/{}", kind.trim_end_matches('s'));
            if cx.get(&add).is_some() {
                ui.horizontal(|ui| {
                    ui.label(tr("Add a plain one with four empty slots"));
                    cx.compact(ui, &add, 130.0);
                });
            }
        }
        ui.weak(tr("Save after adding a piece and it joins the list, ready for abilities. The gear of Seymour and the aeons isn't listed."));
    });
}

/// Chips for on/off records grouped as `base/<who>/<name>` or `base/<who>/<group>/<name>`.
fn ffx_flags(ui: &mut Ui, cx: &mut GameCtx, base: &str, what: &str, accent: Color32, nested: bool) {
    let who = keys_of(cx, base);
    if who.is_empty() {
        return;
    }
    panel(ui, base.trim_start_matches('/'), |ui| {
        for w in &who {
            let wb = join(base, w);
            let groups: Vec<(String, String)> =
                if nested { keys_of(cx, &wb).into_iter().map(|g| (g.clone(), join(&wb, &g))).collect() } else { vec![(String::new(), wb.clone())] };
            let all: Vec<String> = groups.iter().flat_map(|(_, gb)| keys_of(cx, gb).into_iter().map(|k| join(gb, &k)).collect::<Vec<_>>()).collect();
            let on = all.iter().filter(|p| cx.flag(p)).count();
            egui::CollapsingHeader::new(trf("{0}  ({1} of {2})", &[w, &on, &all.len()])).id_salt((base, w)).show(ui, |ui| {
                if ui.button(trf("Learn every {0}", &[&what])).clicked() {
                    for p in &all {
                        cx.set(p, Value::from(1));
                    }
                }
                for (g, gb) in &groups {
                    if !g.is_empty() {
                        ui.strong(crate::i18n::tr_any(g));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for k in keys_of(cx, gb) {
                            cx.chip(ui, &k, &join(gb, &k), accent);
                        }
                    });
                }
            });
        }
    });
}

// ------------------------------------------------------------------ Metro

pub fn metro(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 160, 60);
    const MONEY: &str = "/Inventory/Military-grade rounds (money)";
    // The game's own name when the save says which one it is.
    let title = match cx.get("/Game") {
        Some(Value::String(g)) => g.clone(),
        _ => crate::i18n::tx("Metro Redux / Metro Exodus").to_string(),
    };
    hero(ui, accent, &title, "Artyom", |ui| {
        cx.tile(ui, "Military-grade rounds", MONEY, accent);
    });
    let rows: Vec<(String, String)> = match cx.get("/Inventory") {
        Some(Value::Object(m)) => m.keys().filter(|k| !k.starts_with("Military")).map(|k| (k.clone(), join("/Inventory", k))).collect(),
        _ => vec![],
    };
    panel(ui, "Ammunition", |ui| {
        value_rows(ui, cx, "metro_ammo", &rows);
        if rows.iter().any(|(k, _)| k.contains("(crafting)")) {
            super::crafting::offer(super::Game::Metro, ui, cx);
        }
        ui.weak(tr("What Artyom carries at the start of this level (chapter select loads it). The game may cap a count at what Artyom can carry."));
    });
}

// ------------------------------------------------------------------ Yakuza 0

pub fn yakuza0(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 40, 50);
    let sub = [cx.text("/Game/Saved").map(|t| trf("Saved {0}", &[&t])), cx.text("/Game/Playing as").map(|w| trf("playing as {0}", &[&w]))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  \u{00B7}  ");
    hero(ui, accent, "Yakuza 0", &sub, |ui| {
        cx.tile(ui, "Kiryu's money (\u{00A5})", "/Kiryu/Money", accent);
        cx.tile(ui, "Majima's money (\u{00A5})", "/Majima/Money", accent);
    });
    panel(ui, "Kiryu", |ui| {
        let rows = vec![
            ("CP".to_string(), "/Kiryu/CP".to_string()),
            ("Real estate takings (Kamurocho)".to_string(), "/Kiryu/Real estate takings (Kamurocho)".to_string()),
        ];
        value_rows(ui, cx, "y0_kiryu", &rows);
    });
    panel(ui, "Majima", |ui| {
        let rows = vec![
            ("CP".to_string(), "/Majima/CP".to_string()),
            ("Cabaret takings (Sotenbori)".to_string(), "/Majima/Cabaret takings (Sotenbori)".to_string()),
        ];
        value_rows(ui, cx, "y0_majima", &rows);
    });
    super::xc3::yakuza0(ui, cx);
    panel(ui, "Game", |ui| {
        value_rows(ui, cx, "y0_game", &[("Difficulty".to_string(), "/Game/Difficulty".to_string())]);
        ui.weak(tr("Takings are what the businesses have earned and you haven't collected yet. Money tops out at \u{00A5}9,999,999,999,999."));
    });
}

// ------------------------------------------------------------------ Yakuza (Dragon Engine: Kiwami 2, Like a Dragon, …)

pub fn yakuza_de(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(210, 160, 40);
    let y6 = cx.get("/base/m_title").is_none() && cx.get("/mg_spearfishing").is_some();
    let title = cx.text("/base/m_title").unwrap_or_else(|| if y6 { "Yakuza 6: The Song of Life".into() } else { "Yakuza".into() });
    let sub = cx.text("/base/m_subtitle").unwrap_or_default();
    let party = cx.get("/party/m_chara").and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0);
    // Kiwami 3 keeps its points in lists (the first is Kiryu's) and its HP per character.
    let money = if cx.get("/player/point/m_point/1").is_some() { "/player/point/m_point/1" } else { "/player/m_points/m_list/0/m_point/1" };
    let chars = cx.get("/player/m_chara").and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0);
    hero(ui, accent, &title, &sub, |ui| {
        cx.tile(ui, "Money (\u{00A5})", money, accent);
        if cx.get("/player/hp/m_max").is_some() {
            cx.tile(ui, "Max HP", "/player/hp/m_max", accent);
            cx.tile(ui, "HP", "/player/hp/m_now", accent);
        } else if chars > 0 {
            cx.tile(ui, "Kiryu's max HP", "/player/m_chara/0/hp/m_max", accent);
            cx.tile(ui, "Kiryu's HP", "/player/m_chara/0/hp/m_now", accent);
        }
    });
    if party == 0 && chars > 0 {
        panel(ui, "Characters", |ui| {
            egui::Grid::new("yde_chara").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                for h in ["", "HP", "Max HP", "Heat", "Max heat"] {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for i in 0..chars {
                    let base = format!("/player/m_chara/{i}");
                    if cx.get(&format!("{base}/hp/m_max")).and_then(|v| v.as_i64()).unwrap_or(0) == 0 {
                        continue;
                    }
                    ui.label(if i == 0 { "Kiryu".to_string() } else { trf("Character {0}", &[&(i + 1)]) });
                    for k in ["hp/m_now", "hp/m_max", "heat/m_now", "heat/m_max"] {
                        cx.compact(ui, &format!("{base}/{k}"), 70.0);
                    }
                    ui.end_row();
                }
            });
            ui.weak(tr("Every character the save keeps stats for, in the save's order; the first is Kiryu."));
        });
    }
    // Kiwami 2 and Yakuza 6 keep Kiryu's five experience pools next to the money.
    if party == 0 && !title.starts_with("Judgment") && cx.get("/player/point/m_point/6").is_some() {
        panel(ui, "Experience", |ui| {
            let rows: Vec<(String, String)> = (2..=6).map(|i| (trf("Experience pool {0}", &[&(i - 1)]), format!("/player/point/m_point/{i}"))).collect();
            value_rows(ui, cx, "yde_exp", &rows);
            ui.weak(tr("The five kinds of experience you spend in the Growth menu, in the order the save keeps them."));
        });
    }
    let like_a_dragon = super::yakuza7::is(cx.root);
    if party > 0 {
        const COLS: [(&str, &str); 6] = [
            ("Level", "exp/m_level"),
            ("Experience", "exp/m_exp"),
            ("HP", "hp/m_now"),
            ("Max HP", "hp/m_max"),
            ("MP", "heat/m_now"),
            ("Max MP", "heat/m_max"),
        ];
        panel(ui, "Party", |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("yde_party_s").show_wide(ui, |ui| {
                egui::Grid::new("yde_party").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    for (h, _) in COLS {
                        ui.strong(crate::i18n::tr_any(h));
                    }
                    ui.end_row();
                    for i in 0..party {
                        let base = format!("/party/m_chara/{i}");
                        // Yakuza: Like a Dragon has five places nobody ever takes.
                        if like_a_dragon && cx.int(&format!("{base}/hp/m_max")).unwrap_or(0) == 0 {
                            continue;
                        }
                        ui.label(match crate::fmt::yakuza7_items::PARTY.get(i) {
                            Some(name) if like_a_dragon || i == 0 => name.to_string(),
                            _ => trf("Member {0}", &[&(i + 1)]),
                        });
                        for (h, k) in COLS {
                            cx.compact(ui, &format!("{base}/{k}"), if h == "Experience" { 120.0 } else { 56.0 });
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("Every party character the save knows about, in the save's order; the first is Ichiban."));
        });
    }
    if like_a_dragon {
        super::yakuza7::show(ui, cx);
    }
    ui.weak(tr("The save's checksum is updated when you save."));
}

// ------------------------------------------------------------------ Yakuza Kiwami

pub fn kiwami(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(190, 40, 60);
    let sub = cx.text("/Game/Saved").map(|t| trf("Saved {0}", &[&t])).unwrap_or_default();
    hero(ui, accent, "Yakuza Kiwami", &sub, |ui| {
        cx.tile(ui, "Money (\u{00A5})", "/Kiryu/Money", accent);
        cx.tile(ui, "Experience to spend", "/Kiryu/Experience to spend", accent);
    });
    ui.weak(tr("Experience is what Kiryu has earned and not yet spent in the Abilities menu (99,999,999 at most). Money tops out at \u{00A5}9,999,999,999."));
}

// ------------------------------------------------------------------ Final Fantasy XV

pub fn ffxv(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 110, 190);
    let mut sub = vec![];
    if let Some(c) = cx.int("/Save/Chapter") {
        sub.push(trf("Chapter {0}", &[&c]));
    }
    if let Some(l) = cx.int("/Save/Level shown") {
        sub.push(trf("Level {0}", &[&l]));
    }
    if let Some(t) = cx.text("/Save/Play time") {
        sub.push(trf("{0} played", &[&t]));
    }
    hero(ui, accent, "Final Fantasy XV", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gil", "/Party/Gil", accent);
        cx.tile(ui, "Ability points", "/Party/Ability points", accent);
        cx.tile(ui, "Medals", "/Party/Medals", accent);
    });
    const COLS: [&str; 12] = ["Level", "Experience", "Total experience", "HP", "Max HP", "MP", "Max MP", "Strength", "Vitality", "Magic", "Spirit", "Kills"];
    for group in ["Party", "Others"] {
        let base = format!("/Characters/{group}");
        let who: Vec<String> = match cx.get(&base) {
            Some(Value::Object(m)) => m.keys().cloned().collect(),
            _ => continue,
        };
        let title = if group == "Party" { "Party" } else { "Guests and other characters" };
        panel(ui, title, |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt(("ffxv_s", group)).show_wide(ui, |ui| {
                egui::Grid::new(("ffxv_g", group)).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    for h in COLS {
                        ui.strong(crate::i18n::tr_any(h));
                    }
                    ui.end_row();
                    for w in &who {
                        let p = join(&base, w);
                        ui.label(w); // i18n-ok: a name or value from the save, or already translated
                        for k in COLS {
                            cx.compact(ui, &join(&p, k), if k.contains("xperience") { 90.0 } else { 52.0 });
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
    ui.weak(tr("Experience is what a character has earned since the last rest; the game banks it, and raises the level, when the party rests at a camp or hotel. Levels, HP, MP and stats are shown as saved."));
    let lists: Vec<String> = match cx.get("/Items") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !lists.is_empty() {
        panel(ui, "Items", |ui| {
            let i = tabs(ui, "ffxv_items", &lists);
            let p = join("/Items", &lists[i]);
            let rows: Vec<(String, String)> = match cx.get(&p) {
                Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(&p, k))).collect(),
                _ => vec![],
            };
            value_rows(ui, cx, &format!("ffxv_{i}"), &rows);
            if cx.get("/Items/Treasures").is_some() {
                super::crafting::offer(super::Game::Ffxv, ui, cx);
            }
            ui.weak(tr("Item names come from the game's data; an item the editor doesn't know yet shows as Item and its number. 999 is the most the editor lets you set."));
        });
    }
}

// ------------------------------------------------------------------ Death Stranding 2

pub fn death_stranding2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 150, 60);
    let mut sub = vec![];
    if let Some(d) = cx.int("/Save/Day") {
        sub.push(format!("{}{}", trf("Day {0}", &[&d]), cx.text("/Save/Time of day").map(|t| format!(", {}", crate::i18n::tr_any(&t))).unwrap_or_default()));
    }
    if let Some(t) = cx.text("/Save/Play time") {
        sub.push(trf("{0} played", &[&t]));
    }
    hero(ui, accent, "Death Stranding 2", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Likes from NPCs", "/Likes/From NPCs", accent);
        cx.tile(ui, "Likes from other porters", "/Likes/From other porters", accent);
        cx.tile(ui, "Likes given", "/Likes/Given", accent);
    });
    let names: Vec<String> = match cx.get("/Facilities") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if names.is_empty() {
        return;
    }
    let stocks: Vec<String> = names.iter().flat_map(|n| crate::fmt::ds2::MATERIALS.map(|m| join(&join("/Facilities", n), m))).collect();
    let width = cx.box_width(ui, stocks.iter().map(String::as_str)).max(72.0);
    panel(ui, "Facility material stocks", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ds2_s").show_wide(ui, |ui| {
            egui::Grid::new("ds2_g").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Facility"));
                ui.strong(tr("Connection"));
                for m in crate::fmt::ds2::MATERIALS {
                    ui.strong(crate::i18n::tr_any(m));
                }
                ui.end_row();
                for n in &names {
                    let p = join("/Facilities", n);
                    ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&p, "Connection level"), 40.0);
                    for m in crate::fmt::ds2::MATERIALS {
                        cx.compact(ui, &join(&p, m), width);
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Facilities you have found or connected, with the materials stored at each. Connection level runs 0\u{2013}5."));
        super::crafting::offer(super::Game::DeathStranding2, ui, cx);
    });
}

// ------------------------------------------------------------------ Death Stranding

pub fn death_stranding1(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 150, 60);
    let sub = cx.int("/Save/Connected facilities").map(|n| trf("{0} facilities connected", &[&n])).unwrap_or_default();
    hero(ui, accent, "Death Stranding", &sub, |ui| {
        cx.tile(ui, "Likes received", "/Likes/Likes received", accent);
    });
    let names: Vec<String> = match cx.get("/Facilities") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if names.is_empty() {
        return;
    }
    panel(ui, "Facility material stocks", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ds1_s").show_wide(ui, |ui| {
            egui::Grid::new("ds1_g").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Facility"));
                ui.strong(tr("Connection"));
                for m in crate::fmt::ds1::MATERIALS {
                    ui.strong(crate::i18n::tr_any(m));
                }
                ui.end_row();
                for n in &names {
                    let p = join("/Facilities", n);
                    ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&p, "Connection level"), 40.0);
                    for m in crate::fmt::ds1::MATERIALS {
                        cx.compact(ui, &join(&p, m), 72.0);
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Facilities you have found or connected, with the materials stored at each. Connection level runs 0\u{2013}5."));
    });
    ui.weak(tr("Needs the compression library that many games install (found automatically)."));
}

// ------------------------------------------------------------------ Mass Effect: Andromeda

pub fn andromeda(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 170, 200);
    let mut sub = vec![];
    if let Some(l) = cx.text("/Save/Location") {
        sub.push(l);
    }
    if let Some(c) = cx.num("/Save/Completion %") {
        sub.push(trf("{0}% complete", &[&c]));
    }
    if let Some(h) = cx.num("/Save/Play time (hours)") {
        sub.push(trf("{0} hours played", &[&format!("{:.1}", h)]));
    }
    hero(ui, accent, "Mass Effect: Andromeda", &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Credits", "/Ryder/Credits", accent);
        cx.tile(ui, "Ryder's level", "/Ryder/Level", accent);
        cx.tile(ui, "Skill points", "/Ryder/Skill points", accent);
    });
    let squad: Vec<String> = match cx.get("/Squad") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !squad.is_empty() {
        panel(ui, "Squad", |ui| {
            egui::Grid::new("mea_squad").striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.strong("");
                ui.strong(tr("Level"));
                ui.strong(tr("Skill points"));
                ui.end_row();
                for n in &squad {
                    let p = join("/Squad", n);
                    ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&p, "Level"), 52.0);
                    cx.compact(ui, &join(&p, "Skill points"), 60.0);
                    ui.end_row();
                }
            });
        });
    }
    let groups: Vec<String> = match cx.get("/Resources") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !groups.is_empty() {
        panel(ui, "Resources", |ui| {
            let i = tabs(ui, "mea_res", &groups);
            let p = join("/Resources", &groups[i]);
            let rows: Vec<(String, String)> = match cx.get(&p) {
                Some(Value::Object(m)) => m.keys().map(|k| (k.clone(), join(&p, k))).collect(),
                _ => vec![],
            };
            value_rows(ui, cx, &format!("mea_{i}"), &rows);
            super::crafting::offer(super::Game::Andromeda, ui, cx);
            ui.weak(tr("Research data, minerals, salvage and the other stacks in Ryder's inventory, named from the save itself."));
        });
    }
    ui.weak(tr("A level change is copied to the character's progression too; the load screen keeps showing the old level until the game saves again."));
}

// ------------------------------------------------------------------ Dragon Age: Inquisition

pub fn inquisition(ui: &mut Ui, cx: &mut GameCtx) {
    use crate::fmt::dai::{ADD, INQUISITION, INVENTORY, PARTY};
    let accent = Color32::from_rgb(90, 160, 90);
    let title = cx.text("/Save/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Inquisitor").to_string());
    let mut sub = vec![];
    if let Some(l) = cx.int("/Save/Level (load screen)") {
        sub.push(trf("Level {0}", &[&l]));
    }
    sub.push(tr("Dragon Age: Inquisition").to_string());
    hero(ui, accent, &title, &sub.join("  \u{00B7}  "), |ui| {
        for k in ["Gold", "Power", "Influence"] {
            let p = join(&join("", INQUISITION), k);
            if cx.get(&p).is_some() {
                cx.tile(ui, k, &p, accent);
            }
        }
    });
    let base = join("", INQUISITION);
    let rows: Vec<(String, String)> = keys_of(cx, &base).into_iter().map(|k| (tr_any(&k).to_string(), join(&base, &k))).collect();
    if !rows.is_empty() {
        panel(ui, "Inquisition", |ui| {
            value_rows(ui, cx, "dai_inq", &rows);
            ui.weak(tr("Influence sets the Inquisition's rank. Perk points come with each rank, so add them here if you raise influence yourself."));
        });
    }
    let base = join("", PARTY);
    let party = keys_of(cx, &base);
    if !party.is_empty() {
        panel(ui, "Party", |ui| {
            // Two tables side by side where they fit.
            let tables = if ui.available_width() >= 760.0 { 2 } else { 1 };
            ui.horizontal_top(|ui| {
                for (i, part) in party.chunks(party.len().div_ceil(tables)).enumerate() {
                    if i > 0 {
                        ui.add_space(32.0);
                    }
                    egui::Grid::new(("dai_party", i)).striped(true).spacing([if tables == 2 { 16.0 } else { 10.0 }, 4.0]).show(ui, |ui| {
                        ui.strong("");
                        ui.strong(tr("Experience"));
                        ui.strong(tr("Ability points"));
                        ui.end_row();
                        for n in part {
                            let p = join(&base, n);
                            ui.label(tr_any(n));
                            cx.compact(ui, &join(&p, "Experience"), if tables == 2 { 100.0 } else { 72.0 });
                            cx.compact(ui, &join(&p, "Ability points"), if tables == 2 { 80.0 } else { 60.0 });
                            ui.end_row();
                        }
                    });
                }
            });
            ui.weak(tr("Ability points are the ones not spent yet."));
        });
    }
    let base = join("", INVENTORY);
    if !keys_of(cx, &base).is_empty() {
        panel(ui, "Inventory", |ui| {
            grouped_rows(ui, cx, "dai_items", &base, tr("Type to filter…"));
            crafting::offer(Game::Inquisition, ui, cx);
        });
    }
    let base = join("", ADD);
    if !keys_of(cx, &base).is_empty() {
        panel(ui, "Add materials", |ui| {
            grouped_rows(ui, cx, "dai_add", &base, tr("Type to filter…"));
            ui.weak(tr("Materials you aren't carrying. Set how many to put in the inventory when you save."));
        });
    }
}

// ------------------------------------------------------------------ God of War (2018)

/// "Add equipment": a drop-down per piece the save doesn't have, grouped by type.
fn gow_add_panel(ui: &mut Ui, cx: &mut GameCtx, base: &str, id: &str, note: &str) {
    let add = join(base, "Add equipment");
    let cats = keys_of(cx, &add);
    if cats.is_empty() {
        return;
    }
    panel(ui, "Add equipment", |ui| {
        for c in &cats {
            let p = join(&add, c);
            let rows: Vec<(String, String)> = keys_of(cx, &p).into_iter().map(|k| (k.clone(), join(&p, &k))).collect();
            let chosen = rows.iter().filter(|(_, p)| cx.text(p).is_some_and(|v| v != "Don't add")).count();
            let title = if chosen > 0 { trf("{0} ({1}, {2} to add)", &[c, &rows.len(), &chosen]) } else { format!("{c} ({})", rows.len()) };
            egui::CollapsingHeader::new(title).id_salt((id, c.as_str())).show(ui, |ui| {
                value_rows(ui, cx, &format!("{id}_{c}"), &rows);
            });
        }
        ui.weak(note); // i18n-ok: a name or value from the save, or already translated
    });
}

/// Asked of the app: open the "Back up this save" dialog (set by [`story_guard`]).
pub const STORY_BACKUP_REQUEST: &str = "story_backup_request";

/// The warning shown above every story and choice editor, and its lock: the controls inside
/// stay disabled until the person keeps a named backup or says they accept the risk (once per
/// run of the editor).
pub(crate) fn story_guard(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    let ack = egui::Id::new("story_edits_acknowledged");
    let ok = ui.ctx().data(|d| d.get_temp::<bool>(ack)).unwrap_or(false);
    let warn = crate::theme::fg(ui, crate::theme::WARN);
    egui::Frame::group(ui.style()).stroke(egui::Stroke::new(1.0_f32, warn)).show(ui, |ui| {
        ui.label(RichText::new(tr("Experimental: editing story decisions")).strong().color(warn));
        ui.label(tr("Changing story flags and choices can break quests, soft-lock the game or stop it from being completed. Treat it as experimental, with no guarantee the save can still be finished, and use it only if you know what you're doing. Keep a backup first so you can go back (Backups \u{203A} Open save manager restores it). The file as it was is also backed up automatically when you save."));
        if !ok {
            ui.horizontal_wrapped(|ui| {
                if !cfg!(target_arch = "wasm32") && ui.button(tr("Back up this save first\u{2026}")).clicked() {
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(egui::Id::new(STORY_BACKUP_REQUEST), true);
                        d.insert_temp(ack, true);
                    });
                }
                if ui.button(tr("I understand, let me edit")).clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(ack, true));
                }
            });
        }
    });
    ui.add_enabled_ui(ok, body);
}

/// The keys of the object at `p`, in order.
/// A filterable list of an Infinity Engine save's global variables.
pub(super) fn panel_globals(ui: &mut Ui, cx: &mut GameCtx, names: &[String]) {
    panel(ui, &trf("Global variables ({0})", &[&names.len()]), |ui| story_guard(ui, |ui| {
        let q = filter_box(ui, "ie_globals", tr("e.g. CHAPTER, JOINED, QUEST"));
        let rows: Vec<(String, String)> = names.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).take(400).map(|k| (k.clone(), join("/Global variables", k))).collect();
        egui::ScrollArea::vertical().show_list(ui, "ie_globals_scroll", 320.0, |ui| value_rows(ui, cx, "ie_g", &rows));
        ui.weak(tr("The game's own story counters: quest stages, who has joined or died, what was said. Most are 0 or 1, some count up. Changing one can skip or repeat a scene, so change few and keep the backup. Shows 400 at a time: use the filter."));
    }));
}

fn keys_of(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

pub fn gow2018(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(170, 40, 30);
    let slots = keys_of(cx, "");
    if slots.is_empty() {
        return;
    }
    let labels: Vec<String> = slots.iter().map(|s| format!("{s}: {}", cx.text(&join(&join("", s), "Saved")).unwrap_or_default())).collect();
    let t = tabs(ui, "gow_slot", &labels);
    let base = join("", &slots[t]);
    let title = cx.text(&join(&base, "Title")).unwrap_or_default();
    hero(ui, accent, "God of War", &title, |ui| {
        cx.tile(ui, "Hacksilver", &join(&base, "Hacksilver"), accent);
        cx.tile(ui, "Experience", &join(&base, "Experience"), accent);
    });
    let res = join(&base, "Resources");
    let rows: Vec<(String, String)> = keys_of(cx, &res).into_iter().map(|k| (k.clone(), join(&res, &k))).collect();
    if !rows.is_empty() {
        panel(ui, "Resources", |ui| {
            value_rows(ui, cx, "gow_res", &rows);
            ui.weak(tr("Includes Yggdrasil's dew (the stat boosts). Resources this save hasn't found yet aren't listed."));
        });
    }
    let eq = join(&base, "Equipment owned");
    let cats = keys_of(cx, &eq);
    if !cats.is_empty() {
        panel(ui, "Equipment owned", |ui| {
            for c in &cats {
                let list: Vec<String> = cx
                    .get(&join(&eq, c))
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                egui::CollapsingHeader::new(format!("{c} ({})", list.len())).id_salt(("gow_eq", c)).show(ui, |ui| {
                    for n in list {
                        ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    }
                });
            }
            ui.weak(tr("Each upgrade level is its own entry."));
        });
    }
    gow_add_panel(
        ui,
        cx,
        &base,
        &format!("gow_add_{t}"),
        tr("Pieces this save doesn't have at any level. They're added at their base level when you save; upgrade them at a shop in the game. Up to 32 at a time. Keep a copy of game.sav until you've loaded the save in the game."),
    );
}

// ------------------------------------------------------------------ God of War Ragnarök

pub fn gow_ragnarok(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 120, 190);
    let title = cx.text("/Save/Title").unwrap_or_default();
    let mode = cx.text("/Save/Mode").unwrap_or_default();
    hero(ui, accent, "God of War Ragnar\u{00F6}k", &format!("{title}  \u{00B7}  {mode}"), |ui| {
        cx.tile(ui, "Hacksilver", "/Currency/Hacksilver", accent);
        cx.tile(ui, "Health", "/Kratos/Health", accent);
        cx.tile(ui, "Rage", "/Kratos/Rage", accent);
    });
    for (group, id, note) in [
        ("Experience", "gowr_xp", ""),
        ("Currency", "gowr_cur", ""),
        ("Yggdrasil's Dew", "gowr_dew", tr("Each dew adds to one of Kratos's stats.")),
        ("Resources", "gowr_res", tr("Resources this save hasn't found yet aren't listed.")),
    ] {
        let p = join("", group);
        let rows: Vec<(String, String)> = keys_of(cx, &p).into_iter().map(|k| (k.clone(), join(&p, &k))).collect();
        if rows.is_empty() {
            continue;
        }
        panel(ui, group, |ui| {
            value_rows(ui, cx, id, &rows);
            if !note.is_empty() {
                ui.weak(note); // i18n-ok: a name or value from the save, or already translated
            }
        });
    }
    let cats = keys_of(cx, "/Equipment");
    if cats.is_empty() {
        if mode == "Valhalla" {
            ui.weak(tr("Equipment levels are edited in campaign saves."));
        }
        return;
    }
    panel(ui, "Equipment levels", |ui| {
        for c in &cats {
            let p = join("/Equipment", c);
            let rows: Vec<(String, String)> = keys_of(cx, &p).into_iter().map(|k| (k.clone(), join(&p, &k))).collect();
            egui::CollapsingHeader::new(format!("{c} ({})", rows.len())).id_salt(("gowr_eq", c)).show(ui, |ui| {
                value_rows(ui, cx, &format!("gowr_eq_{c}"), &rows);
            });
        }
        ui.weak(tr("Each piece keeps its place, its links and what it's equipped to; only its level changes. Levels another piece of yours already has aren't offered."));
    });
    gow_add_panel(
        ui,
        cx,
        "",
        "gowr_add",
        tr("Pieces you don't have yet, at the level you pick, for each type you already own a piece of (that piece's record is the model; it stays as it is). Added when you save, up to 32 at a time. Keep a copy of the save until you've loaded it in the game."),
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// Lists keep their own rows, values inside objects are named after them, and only whole
    /// words mark a flag as an unlock.
    #[test]
    fn renpy_variables_are_sorted_by_kind() {
        let mut all = super::StoryVars::default();
        all.collect("mc".into(), "/Variables/mc".into(), &json!({"money": 5, "__class__": "Hero", "bag": ["rope", 3, [true]], "met": false, "none": null, "empty": []}), 0);
        let row = |a: &str, b: &str| (a.to_string(), format!("/Variables/mc/{b}"));
        assert_eq!(all.numbers, [row("mc.money", "money")]);
        assert_eq!(all.flags, [row("mc.met", "met")]);
        assert!(all.texts.is_empty());
        assert_eq!(all.lists, [("mc.bag".to_string(), vec![row("1", "bag/0"), row("2", "bag/1")]), ("mc.bag[3]".to_string(), vec![row("1", "bag/2/0")])]);
        for (name, yes) in [("ending_good", true), ("cg_01", true), ("unlocked_beach", true), ("Gallery.beach", true), ("friend", false), ("spending", false), ("gallery_locked", false)] {
            assert_eq!(super::is_unlock(name), yes, "{name}");
        }
    }

    /// A made-up Hogwarts Legacy database with the tables and rows the screen reads (no public
    /// save's database can be unpacked without the game's own Oodle library). The name and house
    /// the Character panel edits are written to the database and read back.
    #[test]
    fn hogwarts_database_name_and_house_are_saved() {
        let dir = std::env::temp_dir().join(format!("hl_db_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        {
            let c = rusqlite::Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE MiscDataDynamic (DataOwner TEXT, DataName TEXT, DataValue TEXT, PRIMARY KEY (DataOwner, DataName));
                 CREATE TABLE InventoryDynamic (CharacterID TEXT, HolderID TEXT, ItemID TEXT, Count INTEGER, PRIMARY KEY (CharacterID, HolderID, ItemID));
                 CREATE TABLE PerkDynamic (PerkID TEXT PRIMARY KEY, Level INTEGER);
                 INSERT INTO MiscDataDynamic VALUES ('Player', 'PlayerFirstName', 'Ada'), ('Player', 'PlayerLastName', 'Moss'), ('Player', 'HouseID', 'Hufflepuff'), ('Player', 'Year', '5');
                 INSERT INTO InventoryDynamic VALUES ('Player0', 'ResourceInventory', 'Knuts', 100);
                 INSERT INTO PerkDynamic VALUES ('Talent_Example', 1);",
            )
            .unwrap();
        }
        let raw = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let mut doc = crate::fmt::sqlite::parse(&raw).unwrap();
        assert!(super::is_hogwarts_db(&doc.view));
        let row = |doc: &crate::tree::TreeDoc, name: &str| super::row_where(&doc.view, "MiscDataDynamic", &[("DataOwner", "Player"), ("DataName", name)]).map(|i| format!("/MiscDataDynamic/{i}/DataValue")).unwrap();
        for (name, v) in [("PlayerFirstName", "Player"), ("PlayerLastName", "One"), ("HouseID", "Ravenclaw")] {
            let p = row(&doc, name);
            doc.set(&p, json!(v)).unwrap().expect("editable");
        }
        let back = crate::fmt::sqlite::parse(&doc.to_bytes().unwrap()).unwrap();
        for (name, v) in [("PlayerFirstName", "Player"), ("PlayerLastName", "One"), ("HouseID", "Ravenclaw"), ("Year", "5")] {
            assert_eq!(back.view.pointer(&row(&back, name)), Some(&json!(v)), "{name}");
        }
    }
}
