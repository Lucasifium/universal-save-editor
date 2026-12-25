//! Pathfinder: Kingmaker and Wrath of the Righteous (Owlcat `.zks`, shown as one JSON
//! document with `header`, `player` and `party`). The JSON keeps .NET references: any
//! object can be `{"$ref": "N"}` pointing at the object whose `$id` is N in the same file,
//! so values are found through those links.

use crate::i18n::{tr};
use crate::widgets::ListBox;
use super::{columns, fact, hero, panel, tabs, GameCtx};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

const ABILITIES: [(&str, &str); 6] = [
    ("Strength", "STR"),
    ("Dexterity", "DEX"),
    ("Constitution", "CON"),
    ("Intelligence", "INT"),
    ("Wisdom", "WIS"),
    ("Charisma", "CHA"),
];

pub fn is_pathfinder(root: &Value) -> bool {
    // Rogue Trader is built on the same engine and keeps an unused Money too.
    root.pointer("/party/m_EntityData").is_some() && root.pointer("/player/Money").is_some() && root.pointer("/player/ProfitFactor").is_none()
}

thread_local! {
    /// `$id` → pointer under `/party`, for the document last indexed (by address and size).
    static IDS: RefCell<(usize, usize, HashMap<String, String>)> = RefCell::new((0, 0, HashMap::new()));
}

fn index(v: &Value, p: &mut String, out: &mut HashMap<String, String>) {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(id)) = m.get("$id") {
                out.insert(id.clone(), p.clone());
            }
            for (k, x) in m {
                if matches!(x, Value::Object(_) | Value::Array(_)) {
                    let n = p.len();
                    p.push('/');
                    p.push_str(&pointer_escape(k));
                    index(x, p, out);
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
                    index(x, p, out);
                    p.truncate(n);
                }
            }
        }
        _ => {}
    }
}

/// The pointer of the object at `p` under `/party`, following a `$ref` if it is one.
fn resolve(root: &Value, p: &str) -> Option<String> {
    let v = root.pointer(p)?;
    let Some(Value::String(r)) = v.get("$ref") else { return Some(p.to_string()) };
    let party = root.get("party")?;
    IDS.with(|c| {
        let mut c = c.borrow_mut();
        let key = (party as *const Value as usize, party.get("m_EntityData").and_then(Value::as_array).map_or(0, Vec::len));
        let stale = (c.0, c.1) != key || c.2.get(r).and_then(|q| root.pointer(&format!("/party{q}"))).and_then(|o| o.get("$id")).and_then(Value::as_str) != Some(r);
        if stale {
            let mut m = HashMap::new();
            index(party, &mut String::new(), &mut m);
            *c = (key.0, key.1, m);
        }
        c.2.get(r).map(|q| format!("/party{q}"))
    })
}

fn child(root: &Value, base: &str, key: &str) -> Option<String> {
    resolve(root, &format!("{base}/{}", pointer_escape(key)))
}

fn unit_id(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Object(m) => m.get("m_UniqueId").and_then(Value::as_str).map(str::to_string),
        _ => None,
    }
}

fn guid_name(g: &str, wotr: bool) -> Option<String> {
    crate::fmt::owlcat::name(g, wotr)
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(190, 150, 70);
    let root = cx.root;
    let wotr = root.pointer("/player/Corruption").is_some() || root.pointer("/player/m_LeadersManager").is_some();
    let title = if wotr { "Pathfinder: Wrath of the Righteous" } else { "Pathfinder: Kingmaker" };
    let save = cx.text("/header/Name").unwrap_or_default();
    let main = root.pointer("/player/m_MainCharacter").and_then(unit_id);
    let party: Vec<String> = root.pointer("/player/PartyCharacters").and_then(Value::as_array).map(|a| a.iter().filter_map(unit_id).collect()).unwrap_or_default();
    // Party members: (label, pointer of the unit's Descriptor, pointer of the unit).
    let mut members: Vec<(String, String, String)> = vec![];
    if let Some(units) = root.pointer("/party/m_EntityData").and_then(Value::as_array) {
        for (i, u) in units.iter().enumerate() {
            let Some(id) = u.get("UniqueId").and_then(Value::as_str) else { continue };
            if !party.iter().any(|p| p == id) && main.as_deref() != Some(id) {
                continue;
            }
            let Some(desc) = child(root, &format!("/party/m_EntityData/{i}"), "Descriptor") else { continue };
            let custom = root.pointer(&format!("{desc}/CustomName")).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
            let bp = root.pointer(&format!("{desc}/Blueprint")).and_then(Value::as_str).and_then(|g| guid_name(g, wotr)).filter(|n| n != "Player" && n != "Custom");
            let name = custom.or(bp).unwrap_or_else(|| crate::i18n::trf("Companion {0}", &[&(members.len() + 1)]));
            let unit = format!("/party/m_EntityData/{i}");
            if main.as_deref() == Some(id) {
                members.insert(0, (name, desc, unit));
            } else {
                members.push((name, desc, unit));
            }
        }
    }
    hero(ui, accent, title, &save, |ui| {
        cx.tile(ui, "Money", "/player/Money", accent);
        if let Some(c) = cx.int("/player/Chapter") {
            fact(ui, "Chapter", &c.to_string(), accent);
        }
        fact(ui, "Party", &members.len().to_string(), accent);
    });
    if members.is_empty() {
        ui.weak(tr("No party members found in this save."));
        return;
    }
    let names: Vec<String> = members.iter().map(|m| m.0.clone()).collect();
    // The party picker is for one member's panels: it is left off the party's inventory and the
    // save's story flags (a count in a title doesn't matter, so 0 stands for any).
    let story = crate::i18n::trf("Story flags ({0})", &[&0]);
    let t = if super::open_tab_is_none_of(ui, &["Inventory", &story]) { tabs(ui, "pf_party", &names) } else { super::selection(ui, "pf_party").unwrap_or(0).min(names.len() - 1) };
    let desc = members[t].1.clone();
    let unit = members[t].2.clone();
    let stats = child(root, &desc, "Stats");
    let prog = child(root, &desc, "Progression");
    columns(ui, 360.0, 2, |ui, col| {
        if col == 0 {
            panel(ui, "Ability scores", |ui| {
                let rows: Vec<(String, String)> = ABILITIES
                    .iter()
                    .filter_map(|(k, short)| {
                        let s = stats.as_deref().and_then(|s| child(cx.root, s, k))?;
                        let p = format!("{s}/m_BaseValue");
                        cx.get(&p).is_some().then(|| (format!("{k} ({short})"), p))
                    })
                    .collect();
cx.open_attributes(ui, &rows);
                ui.weak(tr("Base scores, before race, items and buffs."));
            });
        } else {
            panel(ui, "Progression", |ui| {
                // One row style for the editable values: name on the left, the box on the right.
                let mut rows: Vec<(&str, String, f32)> = vec![];
                if let Some(p) = &prog {
                    rows.push(("Experience", format!("{p}/Experience"), 120.0));
                    rows.push(("Mythic rank", format!("{p}/MythicExperience"), 120.0));
                }
                if let Some(hp) = stats.as_deref().and_then(|s| child(cx.root, s, "HitPoints")) {
                    rows.push(("Hit points (base)", format!("{hp}/m_BaseValue"), 80.0));
                }
                let rows: Vec<(&str, String, f32)> = rows.into_iter().filter(|r| cx.get(&r.1).is_some()).collect();
                super::row_columns(ui, 300.0, rows.len(), |ui, range, _| {
                    for (label, q, w) in &rows[range] {
                        cx.row_fixed(ui, label, q, 110.0, *w);
                    }
                });
                let classes = prog.as_ref().and_then(|p| cx.get(&format!("{p}/Classes"))).and_then(Value::as_array).cloned().unwrap_or_default();
                if !classes.is_empty() {
                    ui.add_space(6.0);
                    let names: Vec<String> = classes
                        .iter()
                        .map(|c| {
                            let g = c.get("CharacterClass").and_then(Value::as_str).unwrap_or_default();
                            let name = guid_name(g, wotr).unwrap_or_else(|| crate::i18n::tr("Class").into());
                            let lv = c.get("Level").and_then(Value::as_i64).unwrap_or(0);
                            format!("{name} {lv}")
                        })
                        .collect();
                    ui.label(names.join("  \u{00B7}  ")); // i18n-ok: class names and their levels
                }
                ui.weak(tr("Each character has their own experience; raising it gives level-ups to pick in the game."));
            });
        }
    });
    feats(ui, cx, &unit, &desc, t);
    spells(ui, cx, &desc, t);
    // The party carries one inventory, kept on the main character.
    inventory(ui, cx, &members[0].1);
    story_flags(ui, cx, wotr);
}

/// A blueprint's name, or `None` when the editor has none for it.
fn bp_name(g: &str) -> Option<&'static str> {
    crate::fmt::owlcat::blueprint(g).map(|b| b.1)
}

/// The objects of the array at `arr` (each may be a `$ref`), as pointers.
fn entries(root: &Value, arr: &str) -> Vec<String> {
    let n = root.pointer(arr).and_then(Value::as_array).map_or(0, Vec::len);
    (0..n).filter_map(|i| resolve(root, &format!("{arr}/{i}"))).collect()
}

/// The character's features (feats, class and race features): blueprint GUID and rank.
/// Kingmaker keeps them under `Progression.Features`, Wrath in the unit's own `Facts`
/// next to its buffs and abilities.
fn feature_list(root: &Value, unit: &str, desc: &str) -> Vec<(String, i64)> {
    let km = child(root, desc, "Progression").and_then(|p| resolve(root, &format!("{p}/Features")));
    let (facts, only_features) = match km {
        Some(f) => (f, false),
        None => match resolve(root, &format!("{unit}/Facts")) {
            Some(f) => (f, true),
            None => return vec![],
        },
    };
    entries(root, &format!("{facts}/m_Facts"))
        .iter()
        .filter_map(|p| root.pointer(p))
        .filter(|f| !only_features || f.get("$type").and_then(Value::as_str).is_some_and(|t| t.starts_with("Kingmaker.UnitLogic.Feature,")))
        .filter_map(|f| Some((f.pointer("/Blueprint")?.as_str()?.to_string(), f.get("Rank").and_then(Value::as_i64).unwrap_or(1))))
        .collect()
}

/// The feats picked at level-up (`Progression.m_Selections`): level, what was picked, and
/// where it was picked (the selection, such as a bonus feat).
fn picked(root: &Value, desc: &str) -> Vec<(i64, String, String)> {
    let Some(prog) = child(root, desc, "Progression") else { return vec![] };
    let mut out = vec![];
    for sel in root.pointer(&format!("{prog}/m_Selections")).and_then(Value::as_array).into_iter().flatten() {
        let Some(key) = sel.get("Key").and_then(Value::as_str) else { continue };
        let by_level = sel.get("Value").and_then(|v| v.get("m_SelectionsByLevel")).and_then(Value::as_array);
        for lv in by_level.into_iter().flatten() {
            let level = lv.get("Key").and_then(Value::as_i64).unwrap_or(0);
            for g in lv.get("Value").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                out.push((level, g.to_string(), key.to_string()));
            }
        }
    }
    out
}

fn feats(ui: &mut Ui, cx: &mut GameCtx, unit: &str, desc: &str, member: usize) {
    let all = feature_list(cx.root, unit, desc);
    let chosen = picked(cx.root, desc);
    if all.is_empty() && chosen.is_empty() {
        return;
    }
    panel(ui, "Feats", |ui| {
        let names = [tr("Picked at level-up").to_string(), tr("All features").to_string()];
        let t = tabs(ui, "pf_feats", &names);
        let q = super::screens2::filter_box(ui, "pf_feats_q", tr("e.g. Weapon Focus"));
        let hit = |n: &str| q.is_empty() || n.to_lowercase().contains(&q);
        let mut unnamed = 0;
        if t == 0 {
            let mut rows: Vec<(i64, &str, Option<&str>)> = vec![];
            for (lv, g, sel) in &chosen {
                match bp_name(g) {
                    Some(n) if hit(n) => rows.push((*lv, n, bp_name(sel))),
                    Some(_) => {}
                    None => unnamed += 1,
                }
            }
            rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| super::simple::natural_cmp(a.1, b.1)));
            egui::ScrollArea::vertical().show_list(ui, ("pf_feats_s", member, t), 320.0, |ui| {
                egui::Grid::new(("pf_feats_g", member)).num_columns(3).striped(true).show(ui, |ui| {
                    for (lv, n, sel) in &rows {
                        ui.label(crate::i18n::trf("Level {0}", &[lv]));
                        ui.label(*n); // i18n-ok: the game's own feat name
                        ui.weak(sel.unwrap_or_default()); // i18n-ok: the game's own name for the pick
                        ui.end_row();
                    }
                });
            });
        } else {
            let mut rows: Vec<String> = vec![];
            for (g, rank) in &all {
                match bp_name(g) {
                    Some(n) if hit(n) => rows.push(if *rank > 1 { crate::i18n::trf("{0} (rank {1})", &[&n, rank]) } else { n.to_string() }),
                    Some(_) => {}
                    None => unnamed += 1,
                }
            }
            rows.sort_by(|a, b| super::simple::natural_cmp(a, b));
            rows.dedup();
            egui::ScrollArea::vertical().show_list(ui, ("pf_feats_s", member, t), 320.0, |ui| {
                for n in &rows {
                    ui.label(n); // i18n-ok: the game's own feature name
                }
            });
        }
        if unnamed > 0 {
            ui.weak(crate::i18n::trf("{0} more without a name in the editor's list.", &[&unnamed]));
        }
        ui.weak(tr("Feats and features are shown, not changed: they hang together with class levels and the choices made at each level-up."));
    });
}

/// A spell's name without the " Cast" or " Base" some of the game's internal names end in.
fn spell_name(n: &str) -> &str {
    n.strip_suffix(" Cast").or_else(|| n.strip_suffix(" Base")).unwrap_or(n)
}

fn spells(ui: &mut Ui, cx: &mut GameCtx, desc: &str, member: usize) {
    let at = format!("{desc}/m_Spellbooks");
    let books: Vec<(String, String)> = cx
        .get(&at)
        .and_then(Value::as_array)
        .map(|a| (0..a.len()).filter_map(|i| Some((a[i].get("Key")?.as_str()?.to_string(), resolve(cx.root, &format!("{at}/{i}/Value"))?))).collect())
        .unwrap_or_default();
    if books.is_empty() {
        return;
    }
    panel(ui, "Spells", |ui| {
        let names: Vec<String> = books.iter().enumerate().map(|(i, (g, _))| bp_name(g).map(str::to_string).unwrap_or_else(|| crate::i18n::trf("Spellbook {0}", &[&(i + 1)]))).collect();
        let t = tabs(ui, "pf_books", &names);
        let book = books[t].1.clone();
        if let Some(lv) = cx.int(&format!("{book}/m_BaseLevelInternal")) {
            ui.label(crate::i18n::trf("Caster level {0}", &[&lv]));
        }
        let levels = cx.get(&format!("{book}/m_KnownSpells")).and_then(Value::as_array).map_or(0, Vec::len);
        let mut unnamed = 0;
        let mut any = false;
        egui::ScrollArea::vertical().show_list(ui, ("pf_spells_s", member, t), 320.0, |ui| {
            for l in 0..levels {
                let mut list: Vec<&str> = vec![];
                for p in entries(cx.root, &format!("{book}/m_KnownSpells/{l}")) {
                    match cx.root.pointer(&format!("{p}/Blueprint")).and_then(Value::as_str).and_then(bp_name) {
                        Some(n) => list.push(spell_name(n)),
                        None => unnamed += 1,
                    }
                }
                if list.is_empty() {
                    continue;
                }
                any = true;
                list.sort_by(|a, b| super::simple::natural_cmp(a, b));
                list.dedup();
                ui.strong(crate::i18n::trf("Level {0} ({1})", &[&l, &list.len()]));
                ui.add(egui::Label::new(list.join("  \u{00B7}  ")).wrap()); // i18n-ok: the game's own spell names
                ui.add_space(4.0);
            }
            if !any {
                ui.weak(tr("No known spells in this book."));
            }
        });
        if unnamed > 0 {
            ui.weak(crate::i18n::trf("{0} more without a name in the editor's list.", &[&unnamed]));
        }
        ui.weak(tr("The spells each spellbook knows, by spell level. They are shown, not changed."));
    });
}

/// Item kinds whose count is a plain stack (potions, scrolls, gems, ingredients). Weapons,
/// armour and shields carry their own enchantments and stay at their count.
fn stackable(item: &Value) -> bool {
    let kind = item.get("$type").and_then(Value::as_str).unwrap_or_default();
    (kind.starts_with("Kingmaker.Items.ItemEntitySimple,") || kind.starts_with("Kingmaker.Items.ItemEntityUsable,")) && item.get("m_Count").and_then(Value::as_i64).is_some_and(|n| n >= 2)
}

/// Highest stack the editor writes; the game itself sets none.
const STACK_MAX: i64 = 99_999;

fn inventory(ui: &mut Ui, cx: &mut GameCtx, desc: &str) {
    let Some(inv) = child(cx.root, desc, "m_Inventory") else { return };
    let items = entries(cx.root, &format!("{inv}/m_Items"));
    if items.is_empty() {
        return;
    }
    let mut stacks: Vec<(String, String)> = vec![];
    let mut other: Vec<(String, i64)> = vec![];
    let mut unnamed = 0;
    for p in &items {
        let Some(it) = cx.root.pointer(p) else { continue };
        let Some(name) = it.get("m_Blueprint").and_then(Value::as_str).and_then(bp_name) else {
            unnamed += 1;
            continue;
        };
        // A stack lowered to 1 here stays in the list (judged by the count as opened).
        if stackable(it) || cx.baseline.pointer(p).is_some_and(stackable) {
            stacks.push((name.to_string(), format!("{p}/m_Count")));
        } else {
            other.push((name.to_string(), it.get("m_Count").and_then(Value::as_i64).unwrap_or(1)));
        }
    }
    panel(ui, "Inventory", |ui| {
        let names = [tr("Stacks").to_string(), tr("Gear and other items").to_string()];
        let t = tabs(ui, "pf_inv", &names);
        let q = super::screens2::filter_box(ui, "pf_inv_q", tr("e.g. scroll, potion"));
        if t == 0 {
            let mut rows: Vec<(String, String)> = stacks.iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).cloned().collect();
            super::sort_by_name(&mut rows);
            let before = cx.edits.len();
            egui::ScrollArea::vertical().show_list(ui, "pf_inv_s", 360.0, |ui| super::fit_rows(ui, cx, "pf_inv", &rows, 90.0, 84.0));
            for e in &mut cx.edits[before..] {
                if rows.iter().any(|r| r.1 == e.0) {
                    e.1 = Value::from(e.1.as_i64().unwrap_or(1).clamp(1, STACK_MAX));
                }
            }
            ui.weak(tr("How many are in each stack the party carries (potions, scrolls, gems, ingredients), from 1 to 99,999."));
        } else {
            let mut rows: Vec<&(String, i64)> = other.iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            rows.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
            egui::ScrollArea::vertical().show_list(ui, "pf_inv_o", 360.0, |ui| {
                for (n, c) in rows {
                    if *c > 1 {
                        ui.label(format!("{n} \u{00D7}{c}")); // i18n-ok: the game's own item name and its count
                    } else {
                        ui.label(n); // i18n-ok: the game's own item name
                    }
                }
            });
            ui.weak(tr("Weapons, armour, single items and anything enchanted are shown, not changed."));
        }
        if unnamed > 0 {
            ui.weak(crate::i18n::trf("{0} more without a name in the editor's list.", &[&unnamed]));
        }
    });
}

/// Kingmaker's story flags (`player.m_UnlockableFlags`): each a blueprint GUID and a number,
/// named from the game's blueprint list. Wrath's flag names aren't known, so it has none.
fn story_flags(ui: &mut Ui, cx: &mut GameCtx, wotr: bool) {
    const AT: &str = "/player/m_UnlockableFlags/m_UnlockedFlags";
    let Some(Value::Array(list)) = cx.get(AT) else { return };
    let mut rows: Vec<(String, String)> = list
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let name = if wotr { None } else { e.get("Key").and_then(Value::as_str).and_then(crate::fmt::owlcat::kingmaker_flag) }?;
            e.get("Value").filter(|v| v.is_i64() || v.is_u64())?;
            Some((name.to_string(), format!("{AT}/{i}/Value")))
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    rows.sort_by_key(|r| r.0.to_lowercase());
    panel(ui, &crate::i18n::trf("Story flags ({0})", &[&rows.len()]), |ui| {
        super::screens2::story_guard(ui, |ui| {
            let q = super::screens2::filter_box(ui, "pf_flags", "e.g. Romance, Amiri, Unlock");
            egui::ScrollArea::vertical().show_list(ui, "pf_flags_scroll", 340.0, |ui| {
                for (n, p) in rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).take(400) {
                    cx.row_fixed(ui, n, p, 320.0, 90.0);
                }
            });
            ui.weak(tr("The game's own story and unlock flags: most are 0 or 1, some count up. Shows 400 at a time: use the filter."));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Rogue Trader keeps its party the same way but has its own screen.
    #[test]
    fn rogue_trader_is_not_pathfinder() {
        let party = json!({"m_EntityData": []});
        assert!(is_pathfinder(&json!({"party": party, "player": {"Money": 10}})));
        assert!(!is_pathfinder(&json!({"party": party, "player": {"Money": 10, "ProfitFactor": {"InitialValue": 5}}})));
    }

    #[test]
    fn features_picks_and_stacks() {
        // Kingmaker: features under Progression.Features; Wrath: in the unit's Facts, by $ref.
        let km = json!({"party": {"m_EntityData": [{"Descriptor": {"$id": "1", "Progression": {"$id": "2",
            "Features": {"$id": "3", "m_Facts": [{"$id": "4", "Blueprint": "aa", "Rank": 2}]},
            "m_Selections": [{"Key": "sel", "Value": {"m_SelectionsByLevel": [{"Key": 3, "Value": ["bb", "cc"]}]}}]}}}]}});
        assert_eq!(feature_list(&km, "/party/m_EntityData/0", "/party/m_EntityData/0/Descriptor"), vec![("aa".to_string(), 2)]);
        assert_eq!(picked(&km, "/party/m_EntityData/0/Descriptor").len(), 2);
        let wotr = json!({"party": {"m_EntityData": [{"$id": "1", "Facts": {"$id": "2", "m_Facts": [
            {"$ref": "9"},
            {"$id": "5", "$type": "Kingmaker.UnitLogic.Buffs.Buff, Assembly-CSharp", "Blueprint": "buff"}]},
            "Descriptor": {"$id": "6", "Progression": {"$id": "7"}},
            "Other": {"$id": "9", "$type": "Kingmaker.UnitLogic.Feature, Assembly-CSharp", "Blueprint": "feat", "Rank": 1}}]}});
        assert_eq!(feature_list(&wotr, "/party/m_EntityData/0", "/party/m_EntityData/0/Descriptor"), vec![("feat".to_string(), 1)]);
        let scroll = json!({"$type": "Kingmaker.Items.ItemEntityUsable, Assembly-CSharp", "m_Count": 5});
        let sword = json!({"$type": "Kingmaker.Items.ItemEntityWeapon, Assembly-CSharp", "m_Count": 5});
        let cloak = json!({"$type": "Kingmaker.Items.ItemEntitySimple, Assembly-CSharp", "m_Count": 1});
        assert!(stackable(&scroll) && !stackable(&sword) && !stackable(&cloak));
    }

    /// Public saves (`SAVE_EDITOR_PF_SAMPLES`, a folder of `.zks`): names are found, and a stack
    /// edited and saved reads back with only that count changed.
    #[test]
    #[ignore]
    fn public_samples() {
        let Ok(dir) = std::env::var("SAVE_EDITOR_PF_SAMPLES") else { return };
        let mut files = vec![];
        let mut stack = vec![std::path::PathBuf::from(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "zks") {
                    files.push(p);
                }
            }
        }
        assert!(!files.is_empty());
        for f in files {
            let data = std::fs::read(&f).unwrap();
            let root: Value = serde_json::from_slice(&crate::fmt::owlcat::open(&data).unwrap()).unwrap();
            let main = root.pointer("/player/m_MainCharacter").and_then(unit_id).unwrap();
            let units = root.pointer("/party/m_EntityData").and_then(Value::as_array).unwrap();
            let i = units.iter().position(|u| u.get("UniqueId").and_then(Value::as_str) == Some(main.as_str())).unwrap();
            let unit = format!("/party/m_EntityData/{i}");
            let desc = child(&root, &unit, "Descriptor").unwrap();
            let feats = feature_list(&root, &unit, &desc);
            let named = feats.iter().filter(|(g, _)| bp_name(g).is_some()).count();
            let picks = picked(&root, &desc);
            let books = root.pointer(&format!("{desc}/m_Spellbooks")).and_then(Value::as_array).map_or(0, Vec::len);
            let inv = child(&root, &desc, "m_Inventory").unwrap();
            let items = entries(&root, &format!("{inv}/m_Items"));
            let stacks: Vec<&String> = items.iter().filter(|p| stackable(root.pointer(p).unwrap())).collect();
            let item_names = items.iter().filter(|p| root.pointer(&format!("{p}/m_Blueprint")).and_then(Value::as_str).and_then(bp_name).is_some()).count();
            eprintln!("{}: features {named}/{} named, {} picks, {books} books, items {item_names}/{} named, {} stacks", f.display(), feats.len(), picks.len(), items.len(), stacks.len());
            assert!(named > 0 && !picks.is_empty() && !stacks.is_empty());
            // Unchanged: byte-identical. One stack changed: only that count differs on reopening.
            let text = serde_json::to_vec(&root).unwrap();
            assert_eq!(crate::fmt::owlcat::save(&data, &text).unwrap(), data);
            let at = format!("{}/m_Count", stacks[0]);
            let mut edited = root.clone();
            *edited.pointer_mut(&at).unwrap() = Value::from(777);
            let out = crate::fmt::owlcat::save(&data, &serde_json::to_vec(&edited).unwrap()).unwrap();
            let back: Value = serde_json::from_slice(&crate::fmt::owlcat::open(&out).unwrap()).unwrap();
            assert_eq!(back, edited);
            assert_eq!(back.pointer(&at), Some(&Value::from(777)));
        }
    }
}
