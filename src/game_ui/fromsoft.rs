//! Elden Ring, Dark Souls III, II and I, and Sekiro: a character sheet and the inventory.

use crate::i18n::{tr, trf};
use crate::widgets::ListBox;
use super::{cell_grid, fact, materials_button, fmt_num, hero, inset_fill, meter, panel, select, selection, tabs, Cell, GameCtx, Game};
use crate::json_view::pointer_escape;
use eframe::egui::{self, Color32, RichText, Ui};

struct Look {
    accent: Color32,
    /// What the game calls its currency and level.
    currency: &'static str,
    level: &'static str,
    memory: &'static str,
    attrs: &'static [&'static str],
    default_name: &'static str,
}

fn look(g: Game) -> Look {
    match g {
        Game::EldenRing => Look {
            accent: Color32::from_rgb(201, 168, 92),
            currency: "Runes",
            level: "Level",
            memory: "Rune memory",
            attrs: &["Vigor", "Mind", "Endurance", "Strength", "Dexterity", "Intelligence", "Faith", "Arcane"],
            default_name: "Tarnished",
        },
        Game::DarkSouls3 => Look {
            accent: Color32::from_rgb(222, 120, 60),
            currency: "Souls",
            level: "Soul level",
            memory: "Soul memory",
            attrs: &["Vigor", "Attunement", "Endurance", "Vitality", "Strength", "Dexterity", "Intelligence", "Faith", "Luck"],
            default_name: "Ashen One",
        },
        Game::DarkSouls2 => Look {
            accent: Color32::from_rgb(110, 150, 210),
            currency: "Souls",
            level: "Soul level",
            memory: "Soul memory",
            attrs: &["Vigor", "Endurance", "Vitality", "Attunement", "Strength", "Dexterity", "Adaptability", "Intelligence", "Faith"],
            default_name: "Bearer of the Curse",
        },
        Game::DarkSouls1 => Look {
            accent: Color32::from_rgb(190, 150, 90),
            currency: "Souls",
            level: "Soul level",
            memory: "",
            attrs: &["Vitality", "Attunement", "Endurance", "Strength", "Dexterity", "Resistance", "Intelligence", "Faith"],
            default_name: "Chosen Undead",
        },
        _ => Look {
            accent: Color32::from_rgb(200, 60, 60),
            currency: "Sen",
            level: "",
            memory: "",
            attrs: &[],
            default_name: "Wolf",
        },
    }
}

/// Dark Souls and Dark Souls III: souls needed to go from `level` to the next one (a table
/// up to 12, then the game's formula, rounded down).
/// A name such as "Runes" inside a sentence, in the language in use: lower case, except in
/// German, where nouns keep their capital.
fn in_sentence(name: &str) -> String {
    let t = crate::i18n::tr_any(name);
    if crate::i18n::current().code == "de" { t.to_string() } else { t.to_lowercase() }
}

fn ds_soul_cost(level: i64) -> i64 {
    const LOW: [i64; 11] = [673, 689, 706, 723, 740, 757, 775, 793, 811, 829, 847];
    match level {
        1..=11 => LOW[level as usize - 1],
        _ => {
            let x = (level + 1) as f64;
            (0.02 * x * x * x + 3.06 * x * x + 105.6 * x - 895.0).floor() as i64
        }
    }
}

/// Elden Ring: runes needed to go from `level` to the next one.
fn er_rune_cost(level: i64) -> i64 {
    let l = (level + 81) as f64;
    let x = ((l - 92.0) * 0.02).max(0.0);
    ((x + 0.1) * l * l).floor() as i64 + 1
}

pub fn show(g: Game, ui: &mut Ui, cx: &mut GameCtx) {
    let lk = look(g);
    let name = cx.text("/Character/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| lk.default_name.to_string());
    let mut sub = Vec::new();
    if let Some(class) = cx.text("/Character/Starting class") {
        sub.push(class);
    }
    if !lk.level.is_empty() {
        if let Some(l) = cx.int(&format!("/Character/{}", lk.level)) {
            sub.push(format!("{} {l}", crate::i18n::tr_any(lk.level)));
        }
    }
    let game_name = match g {
        Game::EldenRing => "Elden Ring",
        Game::DarkSouls3 => "Dark Souls III",
        Game::DarkSouls2 => "Dark Souls II",
        Game::DarkSouls1 => "Dark Souls",
        _ => "Sekiro: Shadows Die Twice",
    };
    sub.push(game_name.to_string());

    // Dark Souls II keeps a character's bonfires in an entry of their own.
    if cx.get("/Character").is_none() {
        hero(ui, lk.accent, tr("Bonfires"), game_name, |_| {});
        super::souls::other_entry(ui, cx, tr("Back to the character"), -10);
        ui.add_space(8.0);
        super::souls::progress(g, ui, cx);
        return;
    }
    hero(ui, lk.accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, lk.currency, &format!("/Character/{}", lk.currency), lk.accent);
        if g == Game::Sekiro {
            cx.tile(ui, "Attack Power", "/Character/Attack Power", lk.accent);
            if let Some(p) = slot_of(cx, "/Items", "Spirit Emblem") {
                cx.tile(ui, "Spirit Emblems", &format!("{p}/Quantity"), lk.accent);
            }
            match slot_of(cx, "/Items", "Skill Point") {
                Some(p) => cx.tile(ui, "Skill points", &format!("{p}/Quantity"), lk.accent),
                None => fact(ui, "Skill points", "0", lk.accent),
            }
        } else {
            if let Some(l) = cx.int(&format!("/Character/{}", lk.level)) {
                fact(ui, lk.level, &l.to_string(), lk.accent);
                match g {
                    Game::EldenRing => fact(ui, "Runes to next level", &fmt_num(er_rune_cost(l) as f64), lk.accent),
                    Game::DarkSouls3 | Game::DarkSouls1 => fact(ui, "Souls to next level", &fmt_num(ds_soul_cost(l) as f64), lk.accent),
                    _ => {}
                }
            }
            if let Some(m) = cx.num(&format!("/Character/{}", lk.memory)) {
                fact(ui, lk.memory, &fmt_num(m), lk.accent);
            }
            cx.tile(ui, "Humanity", "/Character/Humanity", lk.accent);
        }
    });

    let attributes = |ui: &mut Ui, cx: &mut GameCtx| {
        if lk.attrs.is_empty() {
            return;
        }
        panel(ui, "Attributes", |ui| {
            for a in lk.attrs {
                // cap: attribute levels stop at 99
                cx.capped_attribute(ui, a, &format!("/Attributes/{a}"), 99.0, lk.accent);
            }
            ui.add_space(4.0);
            ui.weak(trf("{0} follows these: each point is one level.", &[&crate::i18n::tr_any(lk.level)]));
        });
    };
    let status = |ui: &mut Ui, cx: &mut GameCtx| {
        panel(ui, "Status", |ui| match g {
            Game::Sekiro => {
                ui.weak(tr("The size of each bar. Prayer Beads and Gourd Seeds raise them in the game."));
                egui_grid(ui, cx, &[("Vitality", "/Status/Vitality"), ("Posture", "/Status/Posture"), ("Spirit Emblem capacity", "/Character/Spirit Emblem capacity")]);
                if cx.get("/Character/New Game+ cycle").is_some() {
                    egui_grid(ui, cx, &[(tr("New Game+ cycle"), "/Character/New Game+ cycle")]);
                    ui.weak(tr("The New Game+ cycle sets how strong enemies are the next time you load the game; 0 is the first playthrough. Your story progress isn't changed."));
                }
                if cx.get("/Skills").is_some() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr("Skills")).strong());
                    egui_grid(ui, cx, &[("Skill experience", "/Skills/Skill experience")]);
                    ui.horizontal_wrapped(|ui| {
                        for k in ["Skill points earned", "Total experience"] {
                            if let Some(n) = cx.num(&format!("/Skills/{k}")) {
                                fact(ui, k, &fmt_num(n), lk.accent);
                            }
                        }
                    });
                    ui.weak(if slot_of(cx, "/Items", "Skill Point").is_some() {
                        tr("Skill points to spend are the tile above. Skill experience fills toward the next point; the game hands it out once it's full.")
                    } else {
                        tr("No skill points to spend right now: add a Skill Point in Items below to give some. Skill experience fills toward the next point; the game hands it out once it's full.")
                    });
                }
            }
            _ => {
                for (pool, color) in [("HP", Color32::from_rgb(190, 60, 60)), ("FP", Color32::from_rgb(70, 110, 210)), ("Stamina", Color32::from_rgb(80, 160, 80))] {
                    let cur = cx.num(&format!("/Status/{pool}"));
                    let max = cx.num(&format!("/Status/Max {pool}")).or(cur);
                    if let (Some(c), Some(m)) = (cur, max) {
                        meter(ui, pool, c, m, color);
                    }
                }
                ui.add_space(4.0);
                ui.weak(if matches!(g, Game::EldenRing | Game::DarkSouls2) { tr("Worked out by the game from your attributes when it loads.") } else { tr("Worked out from your attributes.") });
                if matches!(g, Game::EldenRing | Game::DarkSouls3 | Game::DarkSouls2 | Game::DarkSouls1) && cx.get("/Character/Name").is_some() {
                    ui.add_space(8.0);
                    let rows: Vec<(&str, &str)> = [("Name", "/Character/Name"), (tr("New Game+ cycle"), "/Character/New Game+ cycle"), (tr("Scadutree Blessing"), "/Character/Scadutree Blessing"), (tr("Revered Spirit Ash Blessing"), "/Character/Revered Spirit Ash Blessing")].into_iter().filter(|(_, p)| cx.get(p).is_some()).collect();
                    egui_grid(ui, cx, &rows);
                    ui.weak(if g == Game::DarkSouls1 {
                        tr("A new name shows in the game once you load and save the character; the character list can keep the old one until then. Up to 13 characters.")
                    } else if g == Game::DarkSouls2 {
                        tr("A new name shows in the game once you load and save the character; the character list can keep the old one until then. Up to 14 characters.")
                    } else if g == Game::EldenRing {
                        tr("The load screen shows the new name too. Up to 16 characters.")
                    } else {
                        tr("A new name shows in the game once you load and save the character; the character list can keep the old one until then. Up to 16 characters.")
                    });
                    if cx.get("/Character/Scadutree Blessing").is_some() {
                        ui.weak(tr("Blessing levels from Shadow of the Erdtree: Scadutree Blessing up to 20 and Revered Spirit Ash Blessing up to 10. They only matter if you own the DLC."));
                    }
                    if g == Game::EldenRing && cx.get("/Character/New Game+ cycle").is_some() {
                        ui.weak(tr("The New Game+ cycle is only shown here; 0 is the first playthrough."));
                    } else if cx.get("/Character/New Game+ cycle").is_some() {
                        ui.weak(tr("The New Game+ cycle sets how strong enemies are the next time you load the game; 0 is the first playthrough. Your story progress isn't changed."));
                    }
                }
            }
        });
    };
    // The shared columns draw the two panels one under the other when they are tabs, each full width.
    if !lk.attrs.is_empty() {
        super::columns(ui, 360.0, 2, |ui, k| if k == 0 { attributes(ui, cx) } else { status(ui, cx) });
    } else {
        attributes(ui, cx);
        status(ui, cx);
    }
    if g == Game::EldenRing {
        progress(ui, cx);
        equipment(ui, cx);
        spells(ui, cx);
        flasks(ui, cx);
    } else {
        super::souls::show(g, ui, cx);
    }
    item_lists(g, ui, cx, lk.accent);
    if g != Game::Sekiro && super::panel_on_view(ui, "Attributes") {
        ui.label(RichText::new(trf("Raise attributes here and your {0} follows; change your {1} in the tile above.", &[&in_sentence(lk.level), &in_sentence(lk.currency)])).weak());
    }
}

/// Upgrade materials that stack, and the most of each the game lets you carry.
fn materials(g: Game) -> (Vec<String>, i64, &'static str) {
    match g {
        Game::Sekiro => (
            [
                "Scrap Iron",
                "Scrap Magnetite",
                "Adamantite Scrap",
                "Black Gunpowder",
                "Yellow Gunpowder",
                "Fulminated Mercury",
                "Lump of Fat Wax",
                "Lump of Grave Wax",
                "Lapis Lazuli",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            99,
            tr("Scrap Iron, Black and Yellow Gunpowder, Scrap Magnetite, Adamantite Scrap, Fulminated Mercury, Fat and Grave Wax and Lapis Lazuli, each to the 99 you can hold."),
        ),
        Game::DarkSouls3 => (
            ["Titanite Shard", "Large Titanite Shard", "Titanite Chunk", "Titanite Slab", "Twinkling Titanite", "Titanite Scale"].iter().map(|s| s.to_string()).collect(),
            99,
            tr("Titanite Shards, Large Shards, Chunks and Slabs, Twinkling Titanite and Titanite Scales, each to the 99 you can carry."),
        ),
        Game::DarkSouls2 => (
            ["Titanite Shard", "Large Titanite Shard", "Titanite Chunk", "Titanite Slab", "Twinkling Titanite", "Petrified Dragon Bone"].iter().map(|s| s.to_string()).collect(),
            99,
            tr("Titanite Shards, Large Shards, Chunks and Slabs, Twinkling Titanite and Petrified Dragon Bones, each to the 99 you can carry."),
        ),
        Game::DarkSouls1 => (
            [
                "Titanite Shard", "Large Titanite Shard", "Green Titanite Shard", "Titanite Chunk", "Blue Titanite Chunk", "White Titanite Chunk", "Red Titanite Chunk",
                "Titanite Slab", "Blue Titanite Slab", "White Titanite Slab", "Red Titanite Slab", "Dragon Scale", "Demon Titanite", "Twinkling Titanite",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            99,
            tr("Every kind of titanite, Dragon Scales and Demon Titanite, each to the 99 you can carry."),
        ),
        _ => {
            let mut m: Vec<String> = (1..=8).map(|i| format!("Smithing Stone [{i}]")).collect();
            m.push("Ancient Dragon Smithing Stone".into());
            m.extend((1..=9).map(|i| format!("Somber Smithing Stone [{i}]")));
            m.push("Somber Ancient Dragon Smithing Stone".into());
            m.extend((1..=9).map(|i| format!("Grave Glovewort [{i}]")));
            m.push("Great Grave Glovewort".into());
            m.extend((1..=9).map(|i| format!("Ghost Glovewort [{i}]")));
            m.push("Great Ghost Glovewort".into());
            (
                m,
                999,
                tr("Every Smithing Stone and Somber Smithing Stone (Ancient Dragon ones too) for weapons, and every Grave and Ghost Glovewort for Spirit Ashes, each to the 999 you can hold."),
            )
        }
    }
}

/// Brings every upgrade material up to the most you can carry: raises the ones carried and
/// puts the missing ones in empty slots.
pub(super) fn give_materials(g: Game, cx: &mut GameCtx) {
    let (list, max, _) = materials(g);
    let Some(serde_json::Value::Object(items)) = cx.get("/Items").cloned() else { return };
    let empty = crate::fmt::sekiro_inv::EMPTY;
    let mut free = items.iter().filter(|(_, v)| v.get("Item").and_then(|x| x.as_str()) == Some(empty)).map(|(k, _)| k.clone());
    for m in &list {
        let p = match slot_of(cx, "/Items", m) {
            Some(p) => p,
            None => {
                let Some(k) = free.next() else { return };
                let p = format!("/Items/{}", pointer_escape(&k));
                cx.set(&format!("{p}/Item"), serde_json::Value::from(m.as_str()));
                p
            }
        };
        let q = format!("{p}/Quantity");
        if cx.int(&q).unwrap_or(0) < max {
            cx.set(&q, serde_json::Value::from(max));
        }
    }
}

/// The slot under `base` holding `item`, as a pointer.
fn slot_of(cx: &GameCtx, base: &str, item: &str) -> Option<String> {
    let Some(serde_json::Value::Object(m)) = cx.get(base) else { return None };
    m.iter().find(|(_, v)| v.get("Item").and_then(|x| x.as_str()) == Some(item)).map(|(k, _)| format!("{base}/{}", pointer_escape(k)))
}

const LISTS: [&str; 9] = ["Items", "Key items", "Item box", "Storage", "Weapons", "Armor", "Talismans", "Ashes of War", "Rings"];

/// Carried items, key items and storage as grids (and Sekiro's learned skills).
fn item_lists(g: Game, ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    if cx.get("/Items").is_none() {
        return;
    }
    panel(ui, "Inventory", |ui| {
        let mut names: Vec<String> = LISTS.iter().filter(|s| cx.get(&format!("/{s}")).is_some()).map(|s| s.to_string()).collect();
        let skills = g == Game::Sekiro;
        if skills {
            names.push("Skills & tools".into());
        }
        let sid = egui::Id::new("fs_inv_search");
        let mut query: String = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(tr("Search every list:"));
            let r = ui.add(crate::widgets::line_edit(&mut query).hint_text(tr("e.g. Smithing")).desired_width(200.0));
            if !query.is_empty() && crate::widgets::small_button(ui, tr("Clear")).clicked() {
                query.clear();
            }
            if r.changed() || query.is_empty() {
                select(ui, "fs_inv_found", None);
            }
        });
        ui.data_mut(|d| d.insert_temp(sid, query.clone()));
        let query = query.trim().to_lowercase();
        let t = if query.is_empty() { tabs(ui, "fs_inv_tab", &names) } else { usize::MAX };
        ui.add_space(4.0);
        let (_, max, tip) = materials(g);
        if materials_button(ui, &trf("{0} of each", &[&max]), &format!("{} {}", tip, tr("Ones you already have that many of are left alone."))) {
            give_materials(g, cx);
        }
        if g == Game::EldenRing {
            super::crafting::offer(g, ui, cx);
        }
        ui.add_space(4.0);
        if skills && t == names.len() - 1 && query.is_empty() {
            if let Some(serde_json::Value::Array(a)) = cx.get("/Learned/Skills & prosthetic tools").cloned() {
                ui.horizontal_wrapped(|ui| {
                    for n in a.iter().filter_map(|v| v.as_str()) {
                        egui::Frame::none().fill(inset_fill(ui, accent)).inner_margin(egui::Margin::symmetric(8.0, 3.0)).show(ui, |ui| {
                            ui.label(RichText::new(n).size(crate::theme::size::CAPTION));
                        });
                    }
                });
                ui.weak(tr("Skills, combat arts and prosthetic tools are listed here; learn them in the game."));
            }
            return;
        }
        // The slots shown, as (list, slot name). Searching: every matching item in every list.
        let found: Vec<(String, String)> = names
            .iter()
            .filter(|n| !query.is_empty() && cx.get(&format!("/{}", pointer_escape(n))).is_some_and(|v| v.is_object()))
            .flat_map(|n| {
                let Some(serde_json::Value::Object(m)) = cx.get(&format!("/{}", pointer_escape(n))) else { return vec![] };
                m.iter()
                    .filter(|(_, v)| {
                        let item = v.get("Item").and_then(|x| x.as_str()).unwrap_or_default();
                        item != crate::fmt::sekiro_inv::EMPTY && item.to_lowercase().contains(&query)
                    })
                    .map(|(k, _)| (n.clone(), k.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();
        if !query.is_empty() && found.is_empty() {
            ui.weak(tr("Nothing you have matches. To add it, clear the search and click an empty slot."));
            return;
        }
        let list = if query.is_empty() { names[t].clone() } else { String::new() };
        let base = format!("/{}", pointer_escape(&list));
        // Filled slots, then a few empty ones (the save lists more). Measured against the file
        // as read, so the grid holds still while editing.
        let keys: Vec<String> = match (cx.get(&base), cx.baseline.pointer(&base)) {
            _ if !query.is_empty() => vec![],
            (Some(serde_json::Value::Object(m)), Some(serde_json::Value::Object(orig))) => {
                let is_empty = |v: &serde_json::Value| v.get("Item").and_then(|x| x.as_str()) == Some(crate::fmt::sekiro_inv::EMPTY);
                let last = orig.iter().rposition(|(_, v)| !is_empty(v)).map_or(0, |i| i + 1);
                let mut free = 0;
                m.keys()
                    .zip(orig.values())
                    .enumerate()
                    .filter(|(i, (_, v))| {
                        let e = is_empty(v);
                        free += (e && *i >= last) as usize;
                        !e || *i < last || free <= 8
                    })
                    .map(|(_, (k, _))| k.clone())
                    .collect()
            }
            _ => vec![],
        };
        if g == Game::EldenRing {
            if let Some(serde_json::Value::Object(eq)) = cx.get("/Equipment (carried and stored)") {
                let parts: Vec<String> = eq.iter().filter_map(|(k, v)| v.as_u64().filter(|&n| n > 0).map(|n| format!("{n} {}", k.to_lowercase()))).collect();
                if !parts.is_empty() {
                    ui.weak(trf("Also in these lists (not edited here): {0}.", &[&(parts.join(", "))]));
                }
            }
        }
        let slots: Vec<(String, String)> = if query.is_empty() { keys.into_iter().map(|k| (list.clone(), k)).collect() } else { found };
        let id = if query.is_empty() { format!("fs_inv_{t}") } else { "fs_inv_found".to_string() };
        let cells: Vec<Cell> = slots
            .iter()
            .map(|(l, k)| {
                let p = format!("/{}/{}", pointer_escape(l), pointer_escape(k));
                let item = cx.text(&format!("{p}/Item")).unwrap_or_default();
                let empty = item == crate::fmt::sekiro_inv::EMPTY;
                // Weapons: "Heavy Dagger +25".
                let affinity = cx.text(&format!("{p}/Affinity")).or_else(|| cx.text(&format!("{p}/Infusion")));
                let title = match (cx.int(&format!("{p}/Level")), affinity) {
                    (Some(l), Some(a)) => {
                        let a = if ["Standard", "Normal", crate::fmt::er_inv::NO_AFFINITY].contains(&a.as_str()) { String::new() } else { format!("{a} ") };
                        format!("{a}{item}{}", if l > 0 { format!(" +{l}") } else { String::new() })
                    }
                    _ => item,
                };
                Cell {
                    title: if empty { String::new() } else { title },
                    count: cx.int(&format!("{p}/Quantity")),
                    empty,
                    modified: ["Item", "Quantity", "Level", "Affinity", "Ash of War", "Infusion"].iter().any(|f| cx.modified(&format!("{p}/{f}"))),
                    tint: None,
                }
            })
            .collect();
        let sel = selection(ui, &id);
        if let Some(i) = cell_grid(ui, &cells, 10, sel, accent) {
            select(ui, &id, if sel == Some(i) { None } else { Some(i) });
        }
        let Some(i) = selection(ui, &id).filter(|&i| i < slots.len()) else {
            ui.weak(if query.is_empty() {
                tr("Click an item to change it or its quantity, or an empty slot to add one.")
            } else {
                tr("Everything you have that matches, from every list. Click one to change it.")
            });
            return;
        };
        let (l, k) = &slots[i];
        let p = format!("/{}/{}", pointer_escape(l), pointer_escape(k));
        egui::Frame::none().fill(inset_fill(ui, accent)).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(if query.is_empty() { k.clone() } else { format!("{l} \u{203A} {k}") }).strong());
                if crate::widgets::small_button(ui, tr("Close")).clicked() {
                    select(ui, &id, None);
                }
            });
            egui::Grid::new((id.as_str(), "slot")).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                cx.grid_row(ui, "Item", &format!("{p}/Item"), 260.0);
                cx.grid_row(ui, "Quantity", &format!("{p}/Quantity"), 100.0);
                cx.grid_row(ui, "Level", &format!("{p}/Level"), 100.0);
                cx.grid_row(ui, "Affinity", &format!("{p}/Affinity"), 160.0);
                cx.grid_row(ui, "Ash of War", &format!("{p}/Ash of War"), 260.0);
                cx.grid_row(ui, "Infusion", &format!("{p}/Infusion"), 160.0);
            });
            ui.weak(match g {
                Game::EldenRing => tr("Pick (empty) to remove an item. What's in a quick slot stays put, equipped gear can go once its equipment slot holds something else, key items can't be removed, and a weapon's level stays within what it can have."),
                Game::Sekiro => tr("Pick (empty) to remove an item. Items set in a quick-item slot can't be swapped here."),
                _ => {
                    tr("Pick (empty) to remove something you added here. What's equipped or in a quick slot can't be swapped, and a weapon's level stays within what it can have.")
                }
            });
        });
    });
}

/// Elden Ring: Sites of Grace, bosses, cookbooks, whetblades, map fragments, summoning pools and colosseums, as ticks.
fn progress(ui: &mut Ui, cx: &mut GameCtx) {
    let mut lists: Vec<&str> = vec!["Sites of Grace", "Bosses defeated", "Cookbooks", "Whetblades", "Map fragments", "Summoning pools", "Colosseums", "Bell bearings"];
    // Last, so the other tabs keep their places when a save has no gesture list.
    if cx.get("/Gestures").is_some() {
        lists.push("Gestures");
    }
    if cx.get(lists[0]).is_none() && cx.get(&format!("/{}", lists[0])).is_none() {
        return;
    }
    panel(ui, "Progress", |ui| {
        let names: Vec<String> = lists.iter().map(|s| s.to_string()).collect();
        let t = tabs(ui, "er_progress_tab", &names);
        let base = format!("/{}", lists[t]);
        let Some(serde_json::Value::Object(m)) = cx.get(&base).cloned() else { return };
        let on = m.values().filter(|v| v.as_bool() == Some(true)).count();
        ui.horizontal_wrapped(|ui| {
            ui.label(trf("{0} of {1}", &[&on, &m.len()]));
            let dlc: std::collections::HashSet<&str> = crate::fmt::er_inv::dlc_graces().collect();
            let tick = |cx: &mut GameCtx, pick: &dyn Fn(&str) -> bool| {
                for k in m.keys().filter(|k| pick(k)) {
                    cx.set(&format!("{base}/{}", pointer_escape(k)), serde_json::Value::Bool(true));
                }
            };
            let dlc_extra: std::collections::HashSet<&str> = crate::fmt::er_inv::dlc_extras().collect();
            let dlc_pools: std::collections::HashSet<&str> = crate::fmt::er_inv::dlc_pools().collect();
            let dlc_bells: std::collections::HashSet<&str> = crate::fmt::er_inv::dlc_bells().collect();
            let dlc_gestures: std::collections::HashSet<&str> = crate::fmt::er_inv::dlc_gestures().collect();
            match lists[t] {
                "Sites of Grace" => {
                    if super::quick_button(ui, tr("Unlock base game graces"), "") {
                        tick(cx, &|k| !dlc.contains(k));
                    }
                    if super::quick_button(ui, tr("Unlock Shadow of the Erdtree graces"), tr("Only useful if you own the DLC")) {
                        tick(cx, &|k| dlc.contains(k));
                    }
                }
                "Bosses defeated" => {
                    if super::quick_button(ui, tr("Complete all bosses"), tr("Bosses marked defeated stay gone; their rewards aren't given.")) {
                        tick(cx, &|_| true);
                    }
                }
                "Cookbooks" => {
                    if super::quick_button(ui, tr("Unlock base game cookbooks"), "") {
                        tick(cx, &|k| !dlc_extra.contains(k));
                    }
                    if super::quick_button(ui, tr("Unlock Shadow of the Erdtree cookbooks"), tr("Only useful if you own the DLC")) {
                        tick(cx, &|k| dlc_extra.contains(k));
                    }
                }
                "Whetblades" => {
                    if super::quick_button(ui, tr("Unlock all whetblades"), "") {
                        tick(cx, &|_| true);
                    }
                }
                "Summoning pools" => {
                    if super::quick_button(ui, tr("Unlock base game summoning pools"), "") {
                        tick(cx, &|k| !dlc_pools.contains(k));
                    }
                    if super::quick_button(ui, tr("Unlock Land of Shadow summoning pools"), tr("Only useful if you own the DLC")) {
                        tick(cx, &|k| dlc_pools.contains(k));
                    }
                }
                "Bell bearings" => {
                    if super::quick_button(ui, tr("Hand in base game bell bearings"), "") {
                        tick(cx, &|k| !dlc_bells.contains(k));
                    }
                    if super::quick_button(ui, tr("Hand in Shadow of the Erdtree bell bearings"), tr("Only useful if you own the DLC")) {
                        tick(cx, &|k| dlc_bells.contains(k));
                    }
                }
                "Colosseums" => {
                    if super::quick_button(ui, tr("Unlock all colosseums"), "") {
                        tick(cx, &|_| true);
                    }
                }
                "Gestures" => {
                    if super::quick_button(ui, tr("Unlock base game gestures"), "") {
                        tick(cx, &|k| !dlc_gestures.contains(k));
                    }
                    if m.keys().any(|k| dlc_gestures.contains(k.as_str())) && super::quick_button(ui, tr("Unlock Shadow of the Erdtree gestures"), tr("Only useful if you own the DLC")) {
                        tick(cx, &|k| dlc_gestures.contains(k));
                    }
                }
                _ => {
                    if super::quick_button(ui, tr("Reveal base game map"), "") {
                        tick(cx, &|k| !dlc_extra.contains(k));
                    }
                    if super::quick_button(ui, tr("Reveal Land of Shadow map"), tr("Only useful if you own the DLC")) {
                        tick(cx, &|k| dlc_extra.contains(k));
                    }
                }
            }
        });
        egui::ScrollArea::vertical().show_list(ui, ("er_progress", t), 320.0, |ui| {
            let rows: Vec<(&String, &serde_json::Value)> = m.iter().collect();
            super::row_columns(ui, 300.0, rows.len(), |ui, range, _| {
                for (k, v) in &rows[range] {
                    let p = format!("{base}/{}", pointer_escape(k));
                    let mut b = v.as_bool().unwrap_or(false);
                    let text = if cx.modified(&p) { RichText::new(k.to_string()).color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { RichText::new(k.to_string()) };
                    if crate::widgets::checkbox(ui, &mut b, text).changed() {
                        cx.set(&p, serde_json::Value::Bool(b));
                    }
                }
            });
        });
        ui.weak(match lists[t] {
            "Sites of Grace" => tr("Graces you unlock show up on the map for fast travel. Shadow of the Erdtree graces need the DLC."),
            "Bosses defeated" => tr("Only the boss flag is changed, so the encounter is gone and its rewards and story steps don't happen. Quests that wait for a boss can get stuck."),
            "Cookbooks" => tr("A ticked cookbook counts as read, so its recipes are known. The book itself isn't added to your items."),
            "Whetblades" => tr("A ticked whetblade can be chosen at a Site of Grace once you carry the Whetstone Knife."),
            "Summoning pools" => tr("A ticked summoning pool is activated, so you can summon helpers there. Pools are named by their area; the game gives them no names."),
            "Colosseums" => tr("A ticked colosseum is unlocked for player-versus-player battles."),
            "Bell bearings" => tr("A ticked bell bearing counts as handed to the Twin Maiden Husks at Roundtable Hold, so they sell its goods. One you still carry stays in your items."),
            "Gestures" => tr("A ticked gesture is unlocked, so you can put it on your gesture wheel in the game. Gestures on your wheel stay ticked; pre-order and unused gestures aren't listed."),
            _ => tr("Ticked map pieces are shown on your map."),
        });
    });
}

/// Elden Ring: what the character holds and wears.
fn equipment(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(serde_json::Value::Object(m)) = cx.get("/Equipment").cloned() else { return };
    panel(ui, "Equipment", |ui| {
        let rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("/Equipment/{k}"))).collect();
        let (hands, body) = rows.split_at(rows.iter().position(|r| r.0 == "Head").unwrap_or(rows.len()));
        super::columns(ui, 360.0, 2, |ui, k| {
            let part = if k == 0 { hands } else { body };
            egui::Grid::new(("er_equipment", k)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (l, p) in part {
                    // "Right hand 2": the place and its number.
                    let name = match l.rsplit_once(' ') {
                        Some((place, n)) if n.bytes().all(|b| b.is_ascii_digit()) => format!("{} {n}", crate::i18n::tr_any(place)),
                        _ => l.clone(),
                    };
                    cx.grid_row(ui, &name, p, 260.0);
                }
            });
        });
        ui.weak(tr("Pick from what the character carries. Something you just added can be equipped after you save, and gear in storage has to be taken out in the game first."));
    });
}

/// Elden Ring: the spells in each memory slot.
fn spells(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(serde_json::Value::Object(m)) = cx.get("/Memorised spells").cloned() else { return };
    panel(ui, "Memorised spells", |ui| {
        let labels: Vec<(String, String)> = m.keys().enumerate().map(|(i, k)| (trf("Memory slot {0}", &[&(i + 1)]), format!("/Memorised spells/{}", pointer_escape(k)))).collect();
        egui::Grid::new("er_spells").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            for (l, p) in &labels {
                cx.grid_row(ui, l, p, 260.0);
            }
        });
        ui.weak(tr("Pick a spell you carry for each memory slot you have; each Memory Stone adds a slot. A spell can be in one slot only, and one that is memorised stays in your items."));
    });
}

/// Elden Ring: flask charges and level, the physick's tears, the Great Rune and talisman pouches.
fn flasks(ui: &mut Ui, cx: &mut GameCtx) {
    let rows: Vec<(&str, &str, f32)> = [
        (tr("Flask of Crimson Tears charges"), "/Flasks/Crimson Tears charges", 100.0),
        (tr("Flask of Cerulean Tears charges"), "/Flasks/Cerulean Tears charges", 100.0),
        (tr("Flask upgrade level"), "/Flasks/Flask level", 100.0),
        (tr("Wondrous Physick, first tear"), "/Flasks/Physick tear 1", 200.0),
        (tr("Wondrous Physick, second tear"), "/Flasks/Physick tear 2", 200.0),
        (tr("Great Rune"), "/Great Rune/Equipped", 200.0),
        (tr("Talisman Pouches"), "/Character/Talisman pouches", 100.0),
    ]
    .into_iter()
    .filter(|(_, p, _)| cx.get(p).is_some())
    .collect();
    if rows.is_empty() {
        return;
    }
    let has = |p: &str| rows.iter().any(|r| r.1.starts_with(p));
    panel(ui, "Flasks and Great Rune", |ui| {
        cx.value_grid(ui, "er_flasks", &rows);
        if has("/Flasks/C") {
            ui.weak(tr("The two flasks share up to 14 charges and go up to +12."));
        }
        if has("/Flasks/P") || has("/Great Rune") {
            ui.weak(tr("Crystal Tears and Great Runes are picked from the ones you carry. A Great Rune shows here once it's restored at its Divine Tower, and its effect starts when you use a Rune Arc in the game."));
        }
        if has("/Character") {
            ui.weak(tr("Each Talisman Pouch opens one more talisman slot, up to three."));
        }
    });
}

fn egui_grid(ui: &mut Ui, cx: &mut GameCtx, rows: &[(&str, &str)]) {
    // A long (translated) label wraps instead of pushing the box and its −/+ past a phone's edge.
    let label_w = (ui.available_width() - 120.0 - crate::widgets::beside_box(ui) - 16.0).max(90.0);
    eframe::egui::Grid::new(("fs_grid", rows.first().map(|r| r.1), rows.len())).num_columns(2).spacing([16.0, 8.0]).max_col_width(label_w).show(ui, |ui| {
        for (label, p) in rows {
            cx.grid_row(ui, label, p, 120.0);
        }
    });
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn sekiro_materials_fill_to_max() {
        let mut items = serde_json::Map::new();
        items.insert("Slot 1".into(), json!({"Item": "Scrap Iron", "Quantity": 99}));
        items.insert("Slot 2".into(), json!({"Item": "Black Gunpowder", "Quantity": 3}));
        for i in 3..=12 {
            items.insert(format!("Slot {i}"), json!({"Item": "(empty)", "Quantity": 0}));
        }
        let root = json!({ "Items": items });
        let mut cx = super::GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        super::give_materials(super::Game::Sekiro, &mut cx);
        let e: std::collections::HashMap<String, serde_json::Value> = cx.edits.iter().cloned().collect();
        assert!(!e.contains_key("/Items/Slot 1/Quantity"), "already at the maximum");
        assert_eq!(e["/Items/Slot 2/Quantity"], 99);
        assert_eq!(e["/Items/Slot 3/Item"], "Scrap Magnetite");
        assert_eq!(e["/Items/Slot 3/Quantity"], 99);
        assert_eq!(e["/Items/Slot 9/Item"], "Lapis Lazuli");
        assert!(!e.contains_key("/Items/Slot 10/Item"));
    }

    #[test]
    fn dark_souls_materials_are_real_items() {
        for (g, name) in [(super::Game::DarkSouls3, "Dark Souls III"), (super::Game::DarkSouls2, "Dark Souls II"), (super::Game::DarkSouls1, "Dark Souls")] {
            let known = crate::fmt::known_goods(name);
            let (list, max, _) = super::materials(g);
            assert_eq!(max, 99);
            for m in &list {
                assert!(known.contains(m.as_str()), "{name}: {m}");
            }
        }
    }

    #[test]
    fn dark_souls_level_costs() {
        assert_eq!(super::ds_soul_cost(1), 673);
        assert_eq!(super::ds_soul_cost(11), 847);
        assert_eq!(super::ds_soul_cost(12), 1038);
        assert_eq!(super::ds_soul_cost(100), 61_591);
    }

    #[test]
    fn elden_ring_materials_are_real_items() {
        let (list, max, _) = super::materials(super::Game::EldenRing);
        assert_eq!((list.len(), max), (39, 999));
        for m in &list {
            assert!(crate::fmt::er_inv::good_id(m).is_some(), "{m}");
            assert_eq!(crate::fmt::er_inv::most_carried(m), Some(999), "{m}");
        }
    }

    #[test]
    fn elden_ring_level_costs() {
        // The game's table: 1 → 2 costs 673 runes, 2 → 3 costs 689.
        assert_eq!(super::er_rune_cost(1), 673);
        assert_eq!(super::er_rune_cost(2), 689);
    }
}
