//! Palworld world (`Level.sav`): every player's level and stat points, and every Pal's level,
//! rank, talents (IVs), souls and passive skills, and the item stacks in every storage. Fields the save leaves out (a Pal at level 1,
//! a stat at 0) show their default and are added to the save when changed; see
//! `fmt::gvas_pal`.

use super::screens2::filter_box;
use super::{fact, hero, panel, GameCtx};
use crate::fmt::gvas_pal as pal;
use crate::i18n::{tr, tr_any, trf, tx};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(70, 170, 210);
const MAP: &str = "/worldSaveData/CharacterSaveParameterMap";
// cap: palworld-save-pal's MAX_LEVEL (the game's current level cap).
const MAX_LEVEL: f64 = 80.0;
// cap: talents (IVs) run 0 to 100 in PalEdit and palworld-save-pal.
const MAX_TALENT: f64 = 100.0;
// cap: condenser rank 1 (no stars) to 5 (four stars).
const MAX_RANK: f64 = 5.0;
// cap: souls (statue of power) per stat, palworld-save-pal's limit.
const MAX_SOULS: f64 = 20.0;
const ITEMS: &str = "/worldSaveData/ItemContainerSaveData";
/// Storages listed at once; the filter narrows a big world down.
const STORAGE_MAX: usize = 100;

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises the ores, ingots, wood, seeds, Pal drops and crafted parts already in this world's inventories and storage to 9,999 each, the most the game keeps in one stack. Every player and base is included. Gold, eggs, key items, food and gear are left alone.");

/// Pals listed at once; the filter narrows a big world down.
const LIST_MAX: usize = 300;

/// The stat names the game keeps in Japanese, with what the game calls them in English.
const STATS: &[(&str, &str)] = &[
    ("最大HP", tx("Health")),
    ("最大SP", tx("Stamina")),
    ("攻撃力", tx("Attack")),
    ("所持重量", tx("Weight")),
    ("捕獲率", tx("Capture rate")),
    ("作業速度", tx("Work speed")),
    ("空腹率低減", tx("Hunger reduction")),
    ("泳ぎ速度", tx("Swim speed")),
    ("食料腐敗低減", tx("Food decay reduction")),
    ("ジャンプ力", tx("Jump power")),
    ("滑空速度", tx("Glide speed")),
    ("崖登り速度", tx("Climb speed")),
    ("状態異常耐性", tx("Status resistance")),
    ("経験値ボーナス", tx("EXP bonus")),
    ("虹パッシブ率", tx("Rainbow passive chance")),
    ("移動速度アップ", tx("Movement speed")),
    ("パルスフィアホーミング", tx("Sphere homing")),
    ("スタミナ消費軽減", tx("Stamina use reduction")),
];

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

pub fn is_world(root: &Value) -> bool {
    root.pointer(MAP).is_some_and(|m| m.is_string() || m.as_object().is_some_and(|m| m.values().any(|c| c.pointer("/RawData/SaveParameter").is_some())))
}

/// The world's characters were kept as bytes: reading them would take more memory than the
/// computer has free.
const TOO_BIG: &str = tx("This world is too big to read its players and Pals with the memory this computer has free. Close other programs and open it again to edit them. Nothing in the file is changed.");

/// Every character's parameters, as (pointer, is a player).
fn characters(cx: &GameCtx) -> Vec<(String, bool)> {
    let Some(Value::Object(m)) = cx.get(MAP) else { return vec![] };
    m.iter()
        .filter_map(|(k, v)| {
            let sp = v.pointer("/RawData/SaveParameter")?;
            sp.is_object().then(|| (format!("{}/RawData/SaveParameter", join(MAP, k)), sp.get("IsPlayer") == Some(&Value::Bool(true))))
        })
        .collect()
}

fn pal_name(cx: &GameCtx, p: &str) -> String {
    let id = cx.text(&join(p, "CharacterID")).unwrap_or_default();
    let species = pal::species_name(&id).map(str::to_string).unwrap_or(id);
    match cx.text(&join(p, "NickName")).filter(|n| !n.is_empty()) {
        Some(nick) => format!("{nick} ({species})"),
        None => species,
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get(MAP).is_some_and(Value::is_string) {
        hero(ui, ACCENT, "Palworld", "World", |_| {});
        panel(ui, "Players", |ui| {
            ui.label(tr_any(TOO_BIG));
        });
        return;
    }
    let all = characters(cx);
    let players: Vec<&String> = all.iter().filter(|c| c.1).map(|c| &c.0).collect();
    let pals: Vec<&String> = all.iter().filter(|c| !c.1).map(|c| &c.0).collect();
    hero(ui, ACCENT, "Palworld", "World", |ui| {
        fact(ui, "Players", &players.len().to_string(), ACCENT);
        fact(ui, "Pals", &pals.len().to_string(), ACCENT);
    });
    panel(ui, "Players", |ui| {
        if players.is_empty() {
            ui.weak(tr("No players in this world yet."));
        }
        for (i, p) in players.iter().enumerate() {
            player_card(ui, cx, p, i);
        }
        ui.weak(tr("Raising the level doesn't give the stat points the game hands out on level-up: add them to Unused stat points."));
    });
    if cx.get(ITEMS).and_then(Value::as_object).is_some_and(|m| !m.is_empty()) {
        super::crafting::button_later(super::Game::PalworldWorld, low_stacks(cx), ui, cx);
        panel(ui, "Items", |ui| items(ui, cx));
    }
    panel(ui, "Pals", |ui| {
        if pals.is_empty() {
            ui.weak(tr("No Pals in this world yet."));
            return;
        }
        pal_list(ui, cx, &pals);
    });
}

/// One stack: its slot, item and count.
type Stack<'a> = (&'a str, &'static pal::Item, i64);

/// Every storage's id and stacks. Called each frame, so nothing is copied.
fn storages<'a>(cx: &GameCtx<'a>) -> impl Iterator<Item = (&'a str, impl Iterator<Item = Stack<'a>>)> {
    cx.root.pointer(ITEMS).and_then(Value::as_object).into_iter().flatten().map(|(id, slots)| {
        let slots = slots.as_object().into_iter().flatten();
        (id.as_str(), slots.filter_map(|(k, s)| Some((k.as_str(), pal::item(s.get("Item")?.as_str()?)?, s.get("Count")?.as_i64()?))))
    })
}

fn count_ptr(id: &str, slot: &str) -> String {
    format!("{}/Count", join(&join(ITEMS, id), slot))
}

/// The material stacks "Max crafting materials" raises.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let all = storages(cx).flat_map(|(id, s)| s.map(move |s| (count_ptr(id, s.0), s.1, s.2)));
    all.filter(|(p, item, _)| item.material && cx.can_edit(p))
        .map(|(p, item, have)| super::crafting::Stack { paths: vec![p], name: item.name.to_string(), have, cap: item.cap as i64, create: vec![] })
        .collect()
}

/// How many material stacks aren't full; `None` with no materials at all.
fn low_stacks(cx: &GameCtx) -> Option<usize> {
    let materials = storages(cx).flat_map(|(_, s)| s).filter(|s| s.1.material);
    materials.map(|s| usize::from(s.2 < s.1.cap as i64)).reduce(|a, b| a + b)
}

fn items(ui: &mut Ui, cx: &mut GameCtx) {
    let q = filter_box(ui, "pal_world_items", &tr("item name"));
    let mut list: Vec<(usize, &str, Vec<Stack>)> = storages(cx)
        .enumerate()
        .map(|(i, (id, s))| (i, id, s.filter(|r| q.is_empty() || r.1.name.to_lowercase().contains(&q)).collect::<Vec<_>>()))
        .filter(|(_, _, s)| !s.is_empty())
        .collect();
    // The fullest first: a player's own inventory and the big chests.
    list.sort_by_key(|(_, _, s)| std::cmp::Reverse(s.len()));
    if list.is_empty() {
        ui.weak(tr("No stacks match the filter."));
        return;
    }
    if list.len() > STORAGE_MAX {
        ui.weak(trf("Showing {0} of {1}; type in the filter to find the rest.", &[&STORAGE_MAX, &list.len()]));
    }
    egui::ScrollArea::vertical().show_list(ui, "pal_world_storages", 420.0, |ui| {
        ui.set_width(ui.available_width());
        for (n, (i, id, stacks)) in list.iter().take(STORAGE_MAX).enumerate() {
            let mut names: Vec<&str> = stacks.iter().map(|r| r.1.name).collect();
            names.dedup();
            let more = if names.len() > 3 { ", \u{2026}" } else { "" };
            names.truncate(3);
            let title = format!("{}  \u{00B7}  {}{more}", trf("Storage {0}", &[&(i + 1)]), names.join(", "));
            egui::CollapsingHeader::new(title).id_salt(("pal_world_storage", i)).default_open(n == 0 || !q.is_empty()).show(ui, |ui| {
                let rows: Vec<(&str, String, f32)> = stacks.iter().map(|(slot, item, _)| (item.name, count_ptr(id, slot), 90.0)).collect();
                cx.value_grid(ui, ("pal_world_stacks", i), &rows);
            });
        }
    });
    ui.weak(tr("The save doesn't say whose storage is whose: filter by an item you hold to find yours. Eggs, key items and gear aren't listed."));
}

fn player_card(ui: &mut Ui, cx: &mut GameCtx, p: &str, i: usize) {
    let name = cx.text(&join(p, "NickName")).filter(|n| !n.is_empty()).unwrap_or_else(|| trf("Player {0}", &[&(i + 1)]));
    egui::Frame::none().fill(super::inset_fill(ui, ACCENT)).rounding(10.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(name).strong().size(crate::theme::size::PANEL)); // i18n-ok: a name from the save
        level_line(ui, cx, p, false);
        cx.attribute_open(ui, "Experience", &join(p, "Exp"));
        cx.attribute_open(ui, "Unused stat points", &join(p, "UnusedStatusPoint"));
        for (list, title) in [("GotStatusPointList", tx("Stat points spent")), ("GotExStatusPointList", tx("Extra stat points"))] {
            let rows = stat_rows(cx, &join(p, list));
            if rows.is_empty() {
                continue;
            }
            ui.add_space(4.0);
            ui.label(RichText::new(tr_any(title)).strong());
            cx.open_attributes(ui, &rows);
        }
    });
    ui.add_space(6.0);
}

/// (label, pointer) for each entry of a stat point list.
fn stat_rows(cx: &GameCtx, list: &str) -> Vec<(String, String)> {
    let Some(Value::Array(a)) = cx.get(list) else { return vec![] };
    a.iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let jp = e.get("StatusName")?.as_str()?;
            e.get("StatusPoint")?;
            let label = STATS.iter().find(|s| s.0 == jp).map_or_else(|| jp.to_string(), |s| tr_any(s.1).to_string());
            Some((label, format!("{list}/{i}/StatusPoint")))
        })
        .collect()
}

/// Level with a bar to the cap. Changing it also moves the experience to the start of the new
/// level when it was outside it, so the game doesn't take the level back down.
fn level_line(ui: &mut Ui, cx: &mut GameCtx, p: &str, is_pal: bool) {
    let lp = join(p, "Level");
    let before = cx.edits.len();
    // cap: table: MAX_LEVEL (level 1 to 80).
    cx.capped_attribute(ui, "Level", &lp, MAX_LEVEL, ACCENT);
    let Some(level) = cx.edits[before..].iter().rev().find(|e| e.0 == lp).and_then(|e| e.1.as_i64()) else { return };
    let level = level.clamp(1, MAX_LEVEL as i64);
    clamp_edit(cx, &lp, 1, MAX_LEVEL as i64);
    let table = pal::exp_table();
    let total = |lv: i64| table.get((lv - 1) as usize).map(|t| if is_pal { t.1 } else { t.0 });
    let ep = join(p, "Exp");
    let (Some(lo), exp) = (total(level), cx.int(&ep).unwrap_or(0)) else { return };
    let hi = total(level + 1).unwrap_or(u64::MAX);
    if exp < lo as i64 || exp >= hi as i64 {
        cx.set(&ep, Value::from(lo));
    }
}

/// Keeps the last edit of `p` this frame within `lo..=hi`.
fn clamp_edit(cx: &mut GameCtx, p: &str, lo: i64, hi: i64) {
    if let Some(e) = cx.edits.iter_mut().rev().find(|e| e.0 == p) {
        if let Some(n) = e.1.as_i64() {
            e.1 = Value::from(n.clamp(lo, hi));
        }
    }
}

fn pal_list(ui: &mut Ui, cx: &mut GameCtx, pals: &[&String]) {
    let q = filter_box(ui, "pal_world_filter", &tr("name or passive"));
    let mut rows: Vec<(String, &String)> = pals
        .iter()
        .map(|p| (pal_name(cx, p), *p))
        .filter(|(name, p)| q.is_empty() || name.to_lowercase().contains(&q) || passives_of(cx, p).iter().any(|s| s.to_lowercase().contains(&q)))
        .collect();
    rows.sort_by_cached_key(|r| r.0.to_lowercase());
    let shown = rows.len().min(LIST_MAX);
    if rows.len() > LIST_MAX {
        ui.weak(trf("Showing {0} of {1}; type in the filter to find the rest.", &[&shown, &rows.len()]));
    }
    let sel_id = egui::Id::new("pal_world_sel");
    let mut sel: Option<String> = ui.data(|d| d.get_temp(sel_id));
    egui::ScrollArea::vertical().show_list(ui, "pal_world_list", 260.0, |ui| {
        ui.set_width(ui.available_width());
        for (name, p) in &rows[..shown] {
            let lv = cx.int(&join(p, "Level")).unwrap_or(1);
            let rank = cx.int(&join(p, "Rank")).unwrap_or(1).max(1);
            let stars = if rank > 1 { format!("  {}", "\u{2605}".repeat((rank - 1).min(4) as usize)) } else { String::new() };
            let text = format!("{name}  \u{00B7}  {}{stars}", trf("Lv {0}", &[&lv]));
            if ui.selectable_label(sel.as_deref() == Some(p.as_str()), text).clicked() {
                sel = Some(p.to_string());
            }
        }
    });
    ui.data_mut(|d| match &sel {
        Some(s) => d.insert_temp(sel_id, s.clone()),
        None => d.remove::<String>(sel_id),
    });
    ui.add_space(6.0);
    match sel.filter(|s| pals.iter().any(|p| *p == s)) {
        Some(p) => pal_card(ui, cx, &p),
        None => {
            ui.weak(tr("Pick a Pal to edit it."));
        }
    }
}

/// The passive skill names of a Pal, in English where known.
fn passives_of(cx: &GameCtx, p: &str) -> Vec<String> {
    match cx.get(&join(p, "PassiveSkillList")) {
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| pal::passive_name(s).unwrap_or(s).to_string()).collect(),
        _ => vec![],
    }
}

fn pal_card(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    let name = pal_name(cx, p);
    egui::Frame::none().fill(super::inset_fill(ui, ACCENT)).rounding(10.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(name).strong().size(crate::theme::size::PANEL)); // i18n-ok: a name from the save
        level_line(ui, cx, p, true);
        cx.attribute_open(ui, "Experience", &join(p, "Exp"));
        let rp = join(p, "Rank");
        // cap: table: MAX_RANK (rank 1 to 5).
        cx.capped_attribute(ui, "Rank", &rp, MAX_RANK, ACCENT);
        clamp_edit(cx, &rp, 1, MAX_RANK as i64);
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Talents (IVs)")).strong());
        for (label, key) in [(tx("Health"), "Talent_HP"), (tx("Attack"), "Talent_Shot"), (tx("Defense"), "Talent_Defense")] {
            let tp = join(p, key);
            // cap: table: MAX_TALENT (0 to 100).
            cx.capped_attribute(ui, label, &tp, MAX_TALENT, Color32::from_rgb(90, 180, 110));
            clamp_edit(cx, &tp, 0, MAX_TALENT as i64);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Souls")).strong());
        for (label, key) in [(tx("Health"), "Rank_HP"), (tx("Attack"), "Rank_Attack"), (tx("Defense"), "Rank_Defence"), (tx("Work speed"), "Rank_CraftSpeed")] {
            let sp = join(p, key);
            // cap: table: MAX_SOULS (0 to 20).
            cx.capped_attribute(ui, label, &sp, MAX_SOULS, Color32::from_rgb(200, 150, 60));
            clamp_edit(cx, &sp, 0, MAX_SOULS as i64);
        }
        passives(ui, cx, p);
    });
}

/// Up to four passive skills, each picked from the game's list by name.
fn passives(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    let lp = join(p, "PassiveSkillList");
    let Some(Value::Array(slots)) = cx.get(&lp).cloned() else {
        ui.add_space(4.0);
        ui.weak(tr("This Pal has no passive skills, and the save has no list to add them to."));
        return;
    };
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Passive skills")).strong());
    let taken: Vec<String> = slots.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
    let first_empty = slots.iter().position(|v| v.as_str() == Some(""));
    for (i, v) in slots.iter().enumerate() {
        let cur = v.as_str().unwrap_or_default().to_string();
        // Only the first empty slot is offered: the game keeps passives packed.
        if cur.is_empty() && Some(i) != first_empty {
            continue;
        }
        let sp = format!("{lp}/{i}");
        let editable = cx.can_edit(&sp);
        let shown = if cur.is_empty() { tr("(none)").to_string() } else { pal::passive_name(&cur).unwrap_or(&cur).to_string() };
        let c = if cx.modified(&sp) { crate::theme::fg(ui, crate::theme::MODIFIED) } else { ui.visuals().text_color() };
        if cx.modified(&sp) {
            super::note_edited(ui);
        }
        let mut pick: Option<String> = None;
        ui.add_enabled_ui(editable, |ui| {
            egui::ComboBox::from_id_salt(("pal_passive", &sp)).width(240.0).selected_text(RichText::new(shown).color(c)).show_ui(ui, |ui| {
                if !cur.is_empty() && ui.selectable_label(false, tr("(none)")).clicked() {
                    pick = Some(String::new());
                }
                for (id, name) in pal::passives() {
                    if *id != cur && taken.iter().any(|t| t == id) {
                        continue;
                    }
                    if ui.selectable_label(*id == cur, *name).clicked() { // i18n-ok: game data name
                        pick = Some(id.to_string());
                    }
                }
            });
        });
        if let Some(new) = pick.filter(|n| *n != cur) {
            cx.set(&sp, Value::String(new));
        }
    }
}
