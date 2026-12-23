//! Larian saves: Divinity: Original Sin 2 (the party, editable) and Baldur's Gate 3 (the
//! save's party summary, ability scores, hit points, gold and stack sizes of what each companion carries, and the story's
//! global flags with the risky ones marked). See `fmt/larian.rs` and `fmt/bg3_flags.rs`.

use crate::i18n::{tr, trf};
use crate::widgets::{ListBox, ScrollLock};
use super::{columns, fact, fit_rows as item_rows, fmt_num, hero, panel, tabs, GameCtx};
use crate::fmt::larian::{ATTRIBUTES, DOS1_ATTRIBUTES};
use crate::tree::esc;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

fn keys(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(p) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    }
}

fn gold_of(cx: &GameCtx, base: &str) -> i64 {
    keys(cx, &format!("{base}/Gold")).iter().filter_map(|k| cx.int(&format!("{base}/Gold/{}", esc(k)))).sum()
}

pub fn dos2(ui: &mut Ui, cx: &mut GameCtx) {
    // Teal and gold, like the game's menus.
    let teal = Color32::from_rgb(38, 150, 145);
    let gold = Color32::from_rgb(205, 165, 70);
    let members = keys(cx, "/Party");
    let mut sub = vec![];
    for k in ["Region", "Game version"] {
        if let Some(s) = cx.text(&format!("/Save/{k}")) {
            sub.push(s);
        }
    }
    let total: i64 = members.iter().map(|m| gold_of(cx, &format!("/Party/{}", esc(m)))).sum();
    // The first game's saves open on this screen too.
    let title = cx.text("/Save/Game").unwrap_or_else(|| crate::i18n::tx("Divinity: Original Sin 2").into());
    hero(ui, teal, &title, &sub.join("  \u{00B7}  "), |ui| {
        fact(ui, "Party", &members.len().to_string(), teal);
        fact(ui, "Gold carried", &fmt_num(total as f64), gold);
    });
    if members.is_empty() {
        ui.weak(tr("No player characters found in this save."));
        return;
    }
    let t = tabs(ui, "dos2_party", &members);
    let base = format!("/Party/{}", esc(&members[t]));
    let at = |k: &str| format!("{base}/{k}");
    let mut line = vec![];
    for k in ["Race", "Origin"] {
        if let Some(s) = cx.text(&at(k)).filter(|s| !s.is_empty() && s != "Generic" && !s.starts_with("Generic")) {
            line.push(s);
        }
    }
    line.push(if cx.flag(&at("In party")) { tr("In the party").into() } else { tr("Not in the party").into() });
    ui.label(RichText::new(line.join("  \u{00B7}  ")).color(theme_fg(ui, teal)));
    ui.add_space(6.0);
    columns(ui, 360.0, 2, |ui, col| {
        if col == 0 {
            panel(ui, "Attributes", |ui| {
                let first = cx.get(&format!("{base}/Attributes/Dexterity")).is_some();
                let names = if first { DOS1_ATTRIBUTES } else { ATTRIBUTES };
                if !names.iter().any(|a| cx.num(&format!("{base}/Attributes/{a}")).is_some()) {
                    // Without this the panel showed only the note about base points, over nothing.
                    ui.weak(tr("This save doesn't list this character's attributes."));
                    return;
                }
                let rows: Vec<(&str, String)> = names.iter().map(|a| (*a, format!("{base}/Attributes/{a}"))).collect();
                cx.open_attributes(ui, &rows);
                if first {
                    ui.weak(tr("Base values before items and skills."));
                } else {
                    ui.weak(tr("Base points (10 is the starting value), before items and talents."));
                }
            });
        } else {
            panel(ui, "Character", |ui| {
                super::row_grid(ui, ("dos2_char", t), [14.0, 6.0], 120.0).show(ui, |ui| {
                    cx.grid_row(ui, "Experience", &at("Experience"), 120.0);
                    cx.grid_row(ui, "Vitality", &at("Vitality"), 100.0);
                    for k in ["Attribute points", "Ability points", "Combat ability points", "Civil ability points", "Talent points"] {
                        cx.grid_row(ui, k, &format!("{base}/Points/{k}"), 80.0);
                    }
                });
                ui.weak(tr("The level follows from experience; points not yet spent can be spent in the game. Vitality is the current value."));
            });
        }
    });
    abilities_and_talents(ui, cx, &base, t);
    let piles = keys(cx, &at("Gold"));
    panel(ui, "Gold", |ui| {
        if piles.is_empty() {
            ui.weak(tr("This character carries no gold."));
            return;
        }
        super::row_columns(ui, 380.0, piles.len(), |ui, range, col| {
            super::row_grid(ui, ("dos2_gold", t, col), [14.0, 6.0], 120.0).show(ui, |ui| {
                for k in &piles[range] {
                    cx.grid_row(ui, k, &format!("{base}/Gold/{}", esc(k)), 120.0);
                }
            });
        });
        ui.label(RichText::new(trf("{0} gold on {1}", &[&fmt_num(gold_of(cx, &base) as f64), &members[t]])).color(theme_fg(ui, gold)));
        ui.weak(tr("Each line is a stack of coins in this character's inventory (named by its stats entry)."));
    });
    let things = keys(cx, &at("Inventory"));
    if !things.is_empty() {
        panel(ui, &trf("Inventory ({0} stacks)", &[&things.len()]), |ui| {
            let rows: Vec<(String, String)> = things.iter().map(|k| (item_label(k), format!("{base}/Inventory/{}", esc(k)))).collect();
            egui::ScrollArea::vertical().show_list(ui, ("dos2_inv", t), 320.0, |ui| {
                item_rows(ui, cx, ("dos2_inv_rows", t), &rows, 60.0, 84.0);
            });
            ui.weak(
                tr("How many of each item this character carries directly (items inside bags aren't listed), named by the game's item entry. Change a stack size, or add items below; the game may trim a stack to what the item allows."),
            );
        });
    }
    add_items(ui, cx, tr("Every kind of item found in an inventory in this save can be added, as a copy of one the game made. Items go into the chosen character's bag when you save; where they already carry a stack of the same item, that stack grows instead. Keys, containers and story items aren't offered."));
}


/// Original Sin 2's combat and civil abilities, talents and learned skills of one character
/// (the first game's saves have none of these).
fn abilities_and_talents(ui: &mut Ui, cx: &mut GameCtx, base: &str, t: usize) {
    use crate::fmt::larian::{CIVIL_ABILITIES, COMBAT_ABILITIES, TALENTS};
    let group = |g: &str| format!("{base}/{g}");
    if cx.get(&group("Combat abilities")).is_some() || cx.get(&group("Civil abilities")).is_some() {
        panel(ui, "Abilities", |ui| {
            columns(ui, 300.0, 2, |ui, col| {
                let (title, list): (&str, &[(usize, &str)]) = if col == 0 { ("Combat abilities", &COMBAT_ABILITIES) } else { ("Civil abilities", &CIVIL_ABILITIES) };
                ui.label(RichText::new(if col == 0 { tr("Combat abilities") } else { tr("Civil abilities") }).strong());
                super::row_grid(ui, ("dos2_abilities", t, col), [14.0, 6.0], 120.0).show(ui, |ui| {
                    for (_, name) in list {
                        cx.grid_row(ui, name, &format!("{}/{}", group(title), esc(name)), 80.0);
                    }
                });
            });
            ui.weak(tr("Points spent on each ability, before items and talents: combat abilities go to 10, civil abilities to 5. Ability points not yet spent are under Character."));
        });
    }
    let talents: Vec<&str> = TALENTS.iter().map(|(_, n)| *n).filter(|n| cx.get(&format!("{}/{}", group("Talents"), esc(n))).is_some()).collect();
    if !talents.is_empty() {
        let on = talents.iter().filter(|n| cx.flag(&format!("{}/{}", group("Talents"), esc(n)))).count();
        panel(ui, &trf("Talents ({0} of {1})", &[&on, &talents.len()]), |ui| {
            let rows: Vec<(String, String)> = talents.iter().map(|n| (n.to_string(), format!("{}/{}", group("Talents"), esc(n)))).collect();
            ticks(ui, cx, &rows, |v| Value::from(i64::from(v)));
            ui.weak(tr("Tick a talent to give it, untick it to take it away; talent points aren't changed. Racial, quest and Gift Bag talents aren't listed and stay as they are."));
        });
    }
    if let Some(Value::Array(skills)) = cx.get(&group("Skills")) {
        let names: Vec<String> = skills.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
        panel(ui, &trf("Skills learned ({0})", &[&names.len()]), |ui| {
            ui.add(egui::Label::new(names.join("  \u{00B7}  ")).wrap());
        });
    }
    learn_skills(ui, cx, &group("Learn skills"), t);
}

/// Check boxes in columns: (label, the value's place), with `value` making what is stored.
fn ticks(ui: &mut Ui, cx: &mut GameCtx, rows: &[(String, String)], value: impl Fn(bool) -> Value) {
    super::row_columns(ui, 200.0, rows.len(), |ui, range, _| {
        for r in &rows[range] {
            tick(ui, cx, r, &value);
        }
    });
}

fn tick(ui: &mut Ui, cx: &mut GameCtx, (n, p): &(String, String), value: &dyn Fn(bool) -> Value) {
    let mut v = cx.flag(p);
    let mut text = RichText::new(n);
    if cx.modified(p) {
        text = text.color(theme_fg(ui, crate::theme::MODIFIED));
    }
    let r = crate::widgets::square(ui, |ui| ui.add_enabled(cx.can_edit(p), egui::Checkbox::new(&mut v, text)));
    super::find_mark(ui, r.rect, n);
    if r.changed() {
        cx.set(p, value(v));
    }
}

/// The skill books' skills this character hasn't learned, by school, with boxes to tick.
fn learn_skills(ui: &mut Ui, cx: &mut GameCtx, at: &str, t: usize) {
    let schools: Vec<(String, Vec<(String, String)>)> = keys(cx, at)
        .into_iter()
        .map(|s| {
            let p = format!("{at}/{}", esc(&s));
            let rows = keys(cx, &p).into_iter().map(|n| (n.clone(), format!("{p}/{}", esc(&n)))).collect();
            (s, rows)
        })
        .collect();
    if schools.is_empty() {
        return;
    }
    let chosen = schools.iter().flat_map(|s| &s.1).filter(|r| cx.flag(&r.1)).count();
    panel(ui, "Learn skills", |ui| {
        let q = super::screens2::filter_box(ui, "dos2_learn", tr("skill…"));
        if chosen > 0 {
            ui.label(RichText::new(trf("{0} to learn", &[&chosen])).strong());
        }
        egui::ScrollArea::vertical().show_list(ui, ("dos2_learn_list", t), 600.0, |ui| {
            for (school, rows) in &schools {
                let rows: Vec<(String, String)> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).cloned().collect();
                if rows.is_empty() {
                    continue;
                }
                ui.label(RichText::new(crate::i18n::tr_any(school)).strong());
                // The same number of columns for every school, so the boxes line up.
                let n = ((ui.available_width() / 210.0) as usize).max(1);
                egui::Grid::new(("dos2_learn_grid", t, school)).num_columns(n).min_col_width(ui.available_width() / n as f32 - 12.0).spacing([12.0, 6.0]).show(ui, |ui| {
                    for line in rows.chunks(n) {
                        for r in line {
                            tick(ui, cx, r, &Value::from);
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
            }
        });
        ui.weak(tr("The skills taught by skill books that this character doesn't know. A ticked skill is learned when you save. In the game it shows up in the skill list, and can be memorised once the character has the ability levels it needs."));
    });
}

/// "OBJ_Kit_ThievesTools" → "Kit Thieves Tools": an item's id without the letters for its kind.
fn item_label(id: &str) -> String {
    let id = ["OBJ_", "WPN_", "ARM_"].iter().find_map(|kind| id.strip_prefix(kind)).unwrap_or(id);
    let mut out = String::new();
    let mut after = ' ';
    for c in id.chars().map(|c| if c == '_' { ' ' } else { c }) {
        if c.is_uppercase() && after.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        after = c;
    }
    out
}

/// "Add items": who gets them, and an amount per item kind (see `fmt::larian_add` and
/// `fmt::bg3_add`), with `hint` under the list.
fn add_items(ui: &mut Ui, cx: &mut GameCtx, hint: &str) {
    let kinds: Vec<String> = keys(cx, "/Add items").into_iter().filter(|k| k != "Add to").collect();
    if kinds.is_empty() {
        return;
    }
    panel(ui, "Add items", |ui| {
        cx.row_fixed(ui, "Add to", "/Add items/Add to", 120.0, 200.0);
        ui.add_space(4.0);
        let q = super::screens2::filter_box(ui, "dos2_add", tr("potion, arrow, scroll…"));
        let shown: Vec<(String, String)> = kinds
            .iter()
            .filter(|k| q.is_empty() || k.to_lowercase().contains(&q) || item_label(k).to_lowercase().contains(&q))
            .map(|k| (item_label(k), format!("/Add items/{}", esc(k))))
            .collect();
        let chosen = kinds.iter().filter(|k| cx.text(&format!("/Add items/{}", esc(k))).is_some_and(|v| v != "Don't add")).count();
        if chosen > 0 {
            ui.label(RichText::new(trf("{0} kinds of item to add", &[&chosen])).strong());
        }
        if shown.len() > 300 {
            ui.weak(trf("{0} items match; type to narrow the list.", &[&shown.len()]));
        }
        egui::ScrollArea::vertical().show_list(ui, "dos2_add_list", 360.0, |ui| {
            item_rows(ui, cx, "dos2_add_rows", &shown[..shown.len().min(300)], 90.0, 84.0);
        });
        ui.weak(hint); // i18n-ok: a name or value from the save, or already translated
    });
}

fn theme_fg(ui: &Ui, c: Color32) -> Color32 {
    crate::theme::fg(ui, c)
}

pub fn bg3(ui: &mut Ui, cx: &mut GameCtx) {
    let gold = Color32::from_rgb(200, 160, 80);
    let mut sub = vec![];
    for k in ["Save name", "Difficulty"] {
        if let Some(s) = cx.text(&format!("/Save/{k}")).filter(|s| !s.is_empty()) {
            sub.push(s);
        }
    }
    hero(ui, gold, "Baldur's Gate 3", &sub.join("  \u{00B7}  "), |ui| {
        for k in ["Leader", "Region", "Game version"] {
            if let Some(s) = cx.text(&format!("/Save/{k}")) {
                fact(ui, k, &s, gold);
            }
        }
    });
    let party = cx.get("/Party").and_then(Value::as_array).cloned().unwrap_or_default();
    panel(ui, "Party (read-only)", |ui| {
        if party.is_empty() {
            ui.weak(tr("The save's summary lists no party."));
            return;
        }
        let s = |c: &Value, k: &str| match c.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(v) => v.to_string(),
        };
        egui::ScrollArea::horizontal().auto_shrink([false, true]).show_locked(ui, |ui| {
            egui::Grid::new("bg3_party").num_columns(5).striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                for h in ["Origin", "Race", "Class", "Level", "Experience"] {
                    ui.label(RichText::new(crate::i18n::tr_any(h)).strong().color(theme_fg(ui, gold)));
                }
                ui.end_row();
                for c in &party {
                    for k in ["Origin", "Race", "Class", "Level", "Experience"] {
                        // "HighElf" in the save.
                        let text = s(c, k);
                        ui.label(if k == "Race" { item_label(&text) } else { text });
                    }
                    ui.end_row();
                }
            });
        });
        ui.add_space(6.0);
        ui.weak(tr("From the save's own summary."));
    });
    bg3_carried(ui, cx, gold);
    add_items(ui, cx, tr("Every kind of item in your party's bags can be added, as a copy of one the game made. The copies go into the chosen character's bag when you save. Items kept in a stack, worn gear, containers, keys and story items aren't offered; a stack's size can be changed under Stacked items."));
    bg3_story(ui, cx, gold);
}

/// Gold and stack sizes of what each companion carries (see `fmt::larian::bg3_carried`).
fn bg3_carried(ui: &mut Ui, cx: &mut GameCtx, gold: Color32) {
    let people = keys(cx, "/Characters");
    if people.is_empty() {
        ui.weak(tr("Gold and items aren't readable in this save, so nothing here can be changed."));
        return;
    }
    // The character picker is shared by the panels below, so it is left off the tabs that are
    // the whole party's or the save's (a count in a title doesn't matter, so 0 stands for any).
    let cur = super::selection(ui, "bg3_who").unwrap_or(0).min(people.len() - 1);
    let story = trf("Story flags ({0})", &[&0]);
    let t = if super::open_tab_is_none_of(ui, &["Party (read-only)", "Add items", &story]) { tabs(ui, "bg3_who", &people) } else { cur };
    let base = format!("/Characters/{}", esc(&people[t]));
    bg3_sheet(ui, cx, &base, t);
    let piles = keys(cx, &format!("{base}/Gold"));
    let sum: i64 = piles.iter().filter_map(|k| cx.int(&format!("{base}/Gold/{}", esc(k)))).sum();
    panel(ui, "Gold", |ui| {
        ui.label(RichText::new(trf("{0} gold on {1}", &[&fmt_num(sum as f64), &people[t]])).strong().color(theme_fg(ui, gold)));
        if piles.is_empty() {
            ui.weak(tr("No coins on this character."));
            return;
        }
        super::row_columns(ui, 380.0, piles.len(), |ui, range, col| {
            egui::Grid::new(("bg3_gold", t, col)).num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                for k in &piles[range] {
                    cx.grid_row(ui, k, &format!("{base}/Gold/{}", esc(k)), 120.0);
                }
            });
        });
        ui.weak(tr("Each line is one stack of coins in this character's inventory."));
    });
    let things = keys(cx, &format!("{base}/Items"));
    if !things.is_empty() {
        panel(ui, &trf("Stacked items ({0})", &[&things.len()]), |ui| {
            let q = super::screens2::filter_box(ui, &format!("bg3_items{t}"), tr("potion, arrow, scroll…"));
            let shown: Vec<&String> = things.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q) || item_label(k).to_lowercase().contains(&q)).collect();
            let rows: Vec<(String, String)> = shown.iter().map(|k| (item_label(k), format!("{base}/Items/{}", esc(k)))).collect();
            egui::ScrollArea::vertical().show_list(ui, ("bg3_inv", t), 360.0, |ui| {
                item_rows(ui, cx, ("bg3_inv_rows", t), &rows, 60.0, 84.0);
            });
            ui.weak(
                tr("Stack sizes of what this character carries, by the game's item name. Items can't be removed here; Add items adds new ones. A stack the game split just before saving shows as read-only."),
            );
        });
    }
}

/// One character's ability scores, hit points and level (see `fmt::larian::bg3_sheet`).
fn bg3_sheet(ui: &mut Ui, cx: &mut GameCtx, base: &str, t: usize) {
    use crate::fmt::larian::BG3_ABILITIES;
    let at = |k: &str| format!("{base}/{k}");
    let scores: Vec<(&str, String)> = BG3_ABILITIES.iter().map(|a| (*a, format!("{base}/Ability scores/{a}"))).collect();
    if scores.iter().any(|(_, p)| cx.num(p).is_some()) {
        panel(ui, "Ability scores", |ui| {
            cx.open_attributes(ui, &scores);
            ui.weak(tr("The scores the character sheet shows. A change moves the score bought at character creation by the same amount (8 to 20 there), so what race, level-ups and items add stays on top. Companions not yet recruited show theirs read-only."));
        });
    }
    if ["Hit points", "Level", "Experience"].iter().any(|k| cx.get(&at(k)).is_some()) {
        panel(ui, "Character", |ui| {
            super::row_grid(ui, ("bg3_char", t), [14.0, 6.0], 120.0).show(ui, |ui| {
                cx.grid_row(ui, "Hit points", &at("Hit points"), 100.0);
                cx.grid_row(ui, "Max HP", &at("Max HP"), 100.0);
                cx.grid_row(ui, "Level", &at("Level"), 80.0);
                cx.grid_row(ui, "Experience", &at("Experience"), 120.0);
            });
            if cx.get(&at("Level-up waiting")) == Some(&Value::Bool(true)) {
                ui.label(RichText::new(tr("A level-up is waiting in the game.")).strong());
            }
            ui.weak(tr("Hit points can be set from 1 to the maximum, which follows from class, level and Constitution. Level and experience are shown only: level up in the game."));
        });
    }
}

/// A story section's name in the chosen language (see `fmt::bg3_flags::section`). Place and
/// companion names stay as the game spells them.
fn section_label(sec: &str) -> String {
    // The section names `fmt::bg3_flags::section` builds around a companion or an unknown prefix.
    let companion = sec.starts_with("Companion: ").then(|| &sec[11..]);
    let other = (sec.starts_with("Other (") && sec.ends_with(')')).then(|| &sec[7..sec.len() - 1]);
    if let Some(c) = companion {
        return trf("Companion: {0}", &[&c]);
    }
    if let Some(o) = other {
        return trf("Other ({0})", &[&o]);
    }
    match sec {
        "General" => tr("General"),
        "Camp" => tr("Camp"),
        "Camp nights" => tr("Camp nights"),
        "Companions" => tr("Companions"),
        "Regions" => tr("Regions"),
        "Hirelings" => tr("Hirelings"),
        "Debug switches" => tr("Debug switches"),
        "Nautiloid crash site" => tr("Nautiloid crash site"),
        "Chapel ruins" => tr("Chapel ruins"),
        "Forest and Blighted Village" => tr("Forest and Blighted Village"),
        "Wilderness" => tr("Wilderness"),
        "Goblin camp" => tr("Goblin camp"),
        "Githyanki creche" => tr("Githyanki creche"),
        _ => return sec.to_string(),
    }
    .to_string()
}

/// A risk mark's short name.
fn risk_tag(r: crate::fmt::bg3_flags::Risk) -> &'static str {
    use crate::fmt::bg3_flags::Risk;
    match r {
        Risk::Debug => tr("testing switch"),
        Risk::Scene => tr("scene in progress"),
        Risk::Mode => tr("game mode"),
        Risk::Life => tr("life or death"),
        Risk::Party => tr("party"),
        Risk::Romance => tr("romance"),
        Risk::Progress => tr("story progress"),
        Risk::Tadpole => tr("tadpole"),
    }
}

/// What a risk mark says (see `fmt::bg3_flags::Risk`).
fn risk_text(r: crate::fmt::bg3_flags::Risk) -> &'static str {
    use crate::fmt::bg3_flags::Risk;
    match r {
        Risk::Debug => tr("A developer's testing switch. Leave it as it is."),
        Risk::Scene => tr("A script sets and clears this while a scene runs; changing it can leave the scene stuck."),
        Risk::Mode => tr("The game mode (difficulty and the like) is also kept elsewhere in the save; this flag alone doesn't change it."),
        Risk::Life => tr("Someone lives or dies by this flag. The character itself isn't brought back or killed, so scenes can contradict what you see."),
        Risk::Party => tr("Who is in the party or at camp is also kept elsewhere in the save; changing only the flag can leave a companion half in, half out."),
        Risk::Romance => tr("Romance state: later scenes check it, and contradicting flags can confuse them."),
        Risk::Progress => tr("Marks story progress; setting it early can skip scenes or lock quests."),
        Risk::Tadpole => tr("The tadpole and mind flayer story; key scenes depend on it."),
    }
}

/// The story's global flags by area and companion, each a check box, with risky ones marked
/// (see `fmt::bg3_flags`).
fn bg3_story(ui: &mut Ui, cx: &mut GameCtx, _accent: Color32) {
    let sections = keys(cx, "/Story flags");
    if sections.is_empty() {
        return;
    }
    let flags: Vec<(String, Vec<String>)> = sections.iter().map(|s| (s.clone(), keys(cx, &format!("/Story flags/{}", esc(s))))).collect();
    let path = |s: &str, k: &str| format!("/Story flags/{}/{}", esc(s), esc(k));
    let total: usize = flags.iter().map(|f| f.1.len()).sum();
    let on: usize = flags.iter().map(|(s, ks)| ks.iter().filter(|k| cx.flag(&path(s, k))).count()).sum();
    let changed: usize = flags.iter().map(|(s, ks)| ks.iter().filter(|k| cx.modified(&path(s, k))).count()).sum();
    let unnamed = cx.int("/Story flags in all").map_or(0, |n| n.saturating_sub(total as i64));
    let warn = theme_fg(ui, crate::theme::WARN);
    panel(ui, &trf("Story flags ({0})", &[&total]), |ui| super::screens2::story_guard(ui, |ui| {
        ui.label(trf("{0} named flags, {1} of them on.", &[&total, &on]));
        if unnamed > 0 {
            ui.weak(trf("{0} more flags have no name in this save and aren't listed.", &[&unnamed]));
        }
        if changed > 0 {
            ui.label(RichText::new(trf("{0} flags changed", &[&changed])).strong().color(theme_fg(ui, crate::theme::MODIFIED)));
        }
        let q = super::screens2::filter_box(ui, "bg3_story", tr("grove, Astarion, dead\u{2026}"));
        let sid = egui::Id::new("bg3_story_show");
        let mut show = ui.data(|d| d.get_temp::<u8>(sid)).unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Show:"));
            ui.selectable_value(&mut show, 0, tr("All"));
            ui.selectable_value(&mut show, 1, tr("On"));
            ui.selectable_value(&mut show, 2, tr("Off"));
            ui.selectable_value(&mut show, 3, tr("Changed"));
            ui.selectable_value(&mut show, 4, RichText::new(tr("Risky")).color(warn));
            ui.selectable_value(&mut show, 5, tr("Not risky"));
        });
        ui.data_mut(|d| d.insert_temp(sid, show));
        let mut any = false;
        egui::ScrollArea::vertical().show_list(ui, "bg3_story_list", 520.0, |ui| {
            for (sec, ks) in &flags {
                let label = section_label(sec);
                let shown: Vec<&String> = ks
                    .iter()
                    .filter(|k| {
                        let p = path(sec, k);
                        let risky = crate::fmt::bg3_flags::risk(k).is_some();
                        let keep = match show {
                            1 => cx.flag(&p),
                            2 => !cx.flag(&p),
                            3 => cx.modified(&p),
                            4 => risky,
                            5 => !risky,
                            _ => true,
                        };
                        keep && (q.is_empty() || k.to_lowercase().contains(&q) || label.to_lowercase().contains(&q) || sec.to_lowercase().contains(&q))
                    })
                    .collect();
                if shown.is_empty() {
                    continue;
                }
                any = true;
                let n_on = ks.iter().filter(|k| cx.flag(&path(sec, k))).count();
                let title = trf("{0}  ({1} of {2} on)", &[&label, &n_on, &ks.len()]);
                let open = if q.is_empty() && show == 0 { None } else { Some(true) };
                egui::CollapsingHeader::new(title).id_salt(("bg3_story", sec.as_str())).open(open).show(ui, |ui| {
                    for k in shown {
                        let p = path(sec, k);
                        let mut v = cx.flag(&p);
                        let modified = cx.modified(&p);
                        ui.horizontal(|ui| {
                            let mut text = RichText::new(k.as_str());
                            if modified {
                                text = text.color(theme_fg(ui, crate::theme::MODIFIED));
                            }
                            let r = crate::widgets::square(ui, |ui| ui.add_enabled(cx.can_edit(&p), egui::Checkbox::new(&mut v, text)));
                            super::find_mark(ui, r.rect, k);
                            if r.changed() {
                                cx.set(&p, Value::from(i64::from(v)));
                            }
                            if let Some(risk) = crate::fmt::bg3_flags::risk(k) {
                                ui.label(RichText::new(format!("\u{26A0} {}", risk_tag(risk))).small().color(warn)).on_hover_text(risk_text(risk)); // i18n-ok
                            }
                        });
                    }
                });
            }
        });
        if !any {
            ui.weak(tr("No flag matches."));
        }
        ui.add_space(4.0);
        ui.weak(tr("Tick a flag to set it, untick it to clear it. These are the story's global flags, named as the game's scripts name them; the story script's own list of set flags is kept in step when you save. Changing a flag doesn't replay the scene behind it. Flags marked \u{26A0} are riskier than most, so change few at a time and keep the backup."));
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Every shown text that was shortened with "…".
    fn texts(out: &egui::FullOutput) -> Vec<String> {
        let mut all = vec![];
        for cs in &out.shapes {
            let mut stack = vec![&cs.shape];
            while let Some(sh) = stack.pop() {
                match sh {
                    egui::epaint::Shape::Vec(v) => stack.extend(v.iter()),
                    egui::epaint::Shape::Text(t) if t.galley.elided => all.push(t.galley.text().to_string()),
                    _ => {}
                }
            }
        }
        all
    }

    /// Long item names (DOS2 ones run past 40 characters) are shown whole in the item lists
    /// wherever they can fit: the list uses fewer, wider columns instead of cutting names short.
    #[test]
    fn item_names_are_not_cut_short() {
        let names = ["ARM_Vendor_Leather_Gloves_Light_A_Unique", "FOR_Village_Blacksmith_FineSword_Of_Dawn", "OBJ_Scroll_Blindness"];
        let mut items = serde_json::Map::new();
        for n in names {
            items.insert(n.to_string(), json!(1));
        }
        let root = json!({ "Items": items });
        let rows: Vec<(String, String)> = names.iter().map(|n| (item_label(n), format!("/Items/{n}"))).collect();
        for w in [1000.0, 700.0, 520.0] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let mut shown = vec![];
            for frame in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 600.0))), ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
                        item_rows(ui, &mut cx, "t", &rows, 90.0, 84.0);
                    });
                });
                if frame == 2 {
                    shown = texts(&out);
                }
            }
            assert!(shown.is_empty(), "names cut short at width {w}: {shown:?}");
        }
    }
}
