//! Warhammer 40,000: Rogue Trader: each companion's characteristics and skills, and the medikits,
//! grenades and other stacks the party carries.

use super::{fit_rows, name_tabs, panel, panel_on_view, selection, sort_by_name, GameCtx};
use crate::fmt::rogue_trader_names::{COMPANIONS, ITEMS};
use crate::i18n::{tr, trf, tx};
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::Value;

const UNITS: &str = "/party/m_EntityData";
/// The game's own limit isn't known, so this is the highest number the save keeps.
const STACK_MAX: i64 = i32::MAX as i64;

const CHARACTERISTICS: [(&str, &str); 9] = [
    ("WarhammerWeaponSkill", tx("Weapon skill")),
    ("WarhammerBallisticSkill", tx("Ballistic skill")),
    ("WarhammerStrength", "Strength"),
    ("WarhammerToughness", "Toughness"),
    ("WarhammerAgility", "Agility"),
    ("WarhammerIntelligence", "Intelligence"),
    ("WarhammerPerception", "Perception"),
    ("WarhammerWillpower", "Willpower"),
    ("WarhammerFellowship", tx("Fellowship")),
];

const SKILLS: [(&str, &str); 13] = [
    ("SkillAthletics", "Athletics"),
    ("SkillAwareness", "Awareness"),
    ("SkillCarouse", tx("Carouse")),
    ("SkillCoercion", tx("Coercion")),
    ("SkillCommerce", tx("Commerce")),
    ("SkillDemolition", tx("Demolition")),
    ("SkillLogic", tx("Logic")),
    ("SkillLoreImperium", tx("Lore (Imperium)")),
    ("SkillLoreWarp", tx("Lore (Warp)")),
    ("SkillLoreXenos", tx("Lore (Xenos)")),
    ("SkillMedicae", tx("Medicae")),
    ("SkillPersuasion", "Persuasion"),
    ("SkillTechUse", tx("Tech-use")),
];

const TURN: [(&str, &str); 3] = [("WarhammerInitialAPYellow", tx("Action points")), ("WarhammerInitialAPBlue", tx("Movement points")), ("PsyRating", tx("Psy rating"))];

struct Member {
    name: String,
    unit: String,
}

fn named(list: &[(&'static str, &'static str)], id: &str) -> Option<&'static str> {
    list.iter().find(|(g, _)| *g == id).map(|n| n.1)
}

/// The part of a unit with this class name, such as `PartUnitProgression`.
fn part(root: &Value, unit: &str, class: &str) -> Option<String> {
    let all = root.pointer(&format!("{unit}/Parts/Container"))?.as_array()?;
    let i = all.iter().position(|p| p.get("$type").and_then(Value::as_str).and_then(|t| t.split(',').next()?.rsplit('.').next()) == Some(class))?;
    Some(format!("{unit}/Parts/Container/{i}"))
}

/// The Rogue Trader, then everyone else who has skills. The ship has none.
fn members(root: &Value) -> Vec<Member> {
    let mut out = vec![];
    for (i, u) in root.pointer(UNITS).and_then(Value::as_array).into_iter().flatten().enumerate() {
        if !u.get("$type").and_then(Value::as_str).is_some_and(|t| t.contains(".UnitEntity,")) {
            continue;
        }
        let unit = format!("{UNITS}/{i}");
        let custom = part(root, &unit, "PartUnitDescription").and_then(|p| root.pointer(&format!("{p}/CustomName"))?.as_str().map(str::to_string)).filter(|n| !n.is_empty());
        let known = u.pointer("/Blueprint").and_then(Value::as_str).and_then(|b| named(COMPANIONS, b)).map(str::to_string);
        let lead = part(root, &unit, "UnitPartMainCharacter").is_some();
        let name = custom.or(known).unwrap_or_else(|| if lead { tr("Rogue Trader").to_string() } else { trf("Companion {0}", &[&(out.len() + 1)]) });
        let at = if lead { 0 } else { out.len() };
        out.insert(at, Member { name, unit });
    }
    out
}

/// Where the base of each stat in `list` is.
fn stats(root: &Value, unit: &str, list: &[(&'static str, &'static str)]) -> Vec<(&'static str, String)> {
    let Some(at) = part(root, unit, "PartStatsContainer").map(|p| format!("{p}/Container/ContainerConverter")) else { return vec![] };
    let Some(all) = root.pointer(&at).and_then(Value::as_array) else { return vec![] };
    list.iter()
        .filter_map(|(key, name)| {
            let i = all.iter().position(|s| s.get("Key").and_then(Value::as_str) == Some(key))?;
            let p = format!("{at}/{i}/Value/m_BaseValue");
            root.pointer(&p).is_some_and(Value::is_number).then_some((*name, p))
        })
        .collect()
}

/// The stacks the party carries, by name.
fn stacks(root: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    for (i, _) in root.pointer(UNITS).and_then(Value::as_array).into_iter().flatten().enumerate() {
        let Some(at) = part(root, &format!("{UNITS}/{i}"), "PartInventory").map(|p| format!("{p}/CollectionConverter/m_Items")) else { continue };
        for (n, item) in root.pointer(&at).and_then(Value::as_array).into_iter().flatten().enumerate() {
            let name = item.pointer("/Blueprint").or_else(|| item.pointer("/m_Blueprint")).and_then(Value::as_str).and_then(|b| named(ITEMS, b));
            if let (Some(name), Some(_)) = (name, item.get("m_Count").and_then(Value::as_i64).filter(|c| *c > 0)) {
                out.push((name.to_string(), format!("{at}/{n}/m_Count")));
            }
        }
    }
    sort_by_name(&mut out);
    out
}

fn party(ui: &mut Ui, cx: &mut GameCtx) {
    let members = members(cx.root);
    if members.is_empty() {
        return;
    }
    let names: Vec<String> = members.iter().map(|m| m.name.clone()).collect();
    // The picker is left off the tabs that are about the whole save.
    let t = if ["Characteristics", "Skills", "Experience and turns"].iter().any(|t| panel_on_view(ui, t)) { name_tabs(ui, "rt_party", &names) } else { selection(ui, "rt_party").unwrap_or(0) };
    let unit = &members[t.min(members.len() - 1)].unit;
    let rows = stats(cx.root, unit, &CHARACTERISTICS);
    if !rows.is_empty() {
        panel(ui, tr("Characteristics"), |ui| {
            cx.open_attributes(ui, &rows);
            ui.weak(tr("Base values, before level-ups, talents and gear."));
        });
    }
    let rows = stats(cx.root, unit, &SKILLS);
    if !rows.is_empty() {
        panel(ui, tr("Skills"), |ui| {
            cx.open_attributes(ui, &rows);
            ui.weak(tr("What is added here comes on top of the characteristic behind the skill."));
        });
    }
    let mut rows = stats(cx.root, unit, &TURN);
    if let Some(p) = part(cx.root, unit, "PartUnitProgression").map(|p| format!("{p}/Experience")).filter(|p| cx.get(p).is_some_and(Value::is_number)) {
        rows.insert(0, ("Experience", p));
    }
    if !rows.is_empty() {
        panel(ui, tr("Experience and turns"), |ui| {
            cx.open_attributes(ui, &rows);
            ui.weak(tr("More experience gives level-ups to pick in the game."));
        });
    }
}

fn inventory(ui: &mut Ui, cx: &mut GameCtx) {
    let rows = stacks(cx.root);
    if rows.is_empty() {
        return;
    }
    panel(ui, tr("Medikits, grenades and drugs"), |ui| {
        let before = cx.edits.len();
        egui::ScrollArea::vertical().show_list(ui, "rt_stacks", 420.0, |ui| fit_rows(ui, cx, "rt_stacks", &rows, 90.0, 84.0));
        for e in &mut cx.edits[before..] {
            e.1 = Value::from(e.1.as_i64().unwrap_or(1).clamp(1, STACK_MAX));
        }
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    party(ui, cx);
    inventory(ui, cx);
}
