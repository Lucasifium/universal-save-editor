//! Oxygen Not Included: the duplicants (health and needs, attributes, traits, interests and
//! skills) and the geysers. The map is in `oni_map`.

use super::{columns, hero, name_tabs, panel, quick_action, words, GameCtx};
use crate::fmt::oni::GEYSER_ROLLS;
use crate::i18n::{tr, tr_any, trf, tx};
use crate::tree::{esc, f32_value};
use crate::widgets::{choice_editor_named, value_editor_ex, EditOpts, ScrollLock};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Value};
use std::ops::RangeInclusive;
use std::sync::OnceLock;

const ACCENT: Color32 = Color32::from_rgb(110, 180, 90);
const SPACED_OUT: &str = "EXPANSION1_ID";

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", esc(key))
}

/// Values with a fixed range: id, name, lowest, highest, and the best one.
const NEEDS: &[(&str, &str, f64, f64, f64)] = &[
    ("HitPoints", tx("Health"), 0.0, 100.0, 100.0),
    ("Stress", tx("Stress (%)"), 0.0, 100.0, 0.0),
    ("Calories", tx("Calories"), 0.0, 4_000_000.0, 4_000_000.0),
    ("Stamina", tx("Stamina"), 0.0, 100.0, 100.0),
    ("Breath", tx("Breath"), 0.0, 100.0, 100.0),
    ("Bladder", tx("Bladder"), 0.0, 100.0, 0.0),
    ("ImmuneLevel", tx("Immunity"), 0.0, 100.0, 100.0),
    ("RadiationBalance", tx("Radiation dose"), 0.0, 10_000.0, 0.0),
    ("BionicOil", tx("Gear oil"), 0.0, 200.0, 200.0),
    ("BionicInternalBattery", tx("Battery charge"), 0.0, 480_000.0, 480_000.0),
];

/// The highest level an attribute gains on its own.
const TOP_LEVEL: i64 = 20;

/// The groups a skill or an interest belongs to: the game's id and what its interest is called.
const GROUPS: &[(&str, &str)] = &[
    ("Mining", tx("Digging")),
    ("Building", tx("Building")),
    ("Farming", tx("Farming")),
    ("Ranching", tx("Ranching")),
    ("Cooking", tx("Cooking")),
    ("Art", tx("Decorating")),
    ("Research", tx("Researching")),
    ("Rocketry", tx("Rocketry")),
    ("Suits", tx("Suit Wearing")),
    ("Hauling", tx("Supplying")),
    ("Technicals", tx("Operating")),
    ("MedicalAid", tx("Doctoring")),
    ("Basekeeping", tx("Tidying")),
];

#[derive(Clone, Copy, PartialEq)]
enum With {
    All,
    /// Only without Spaced Out, or only with it.
    Base,
    SpacedOut,
    /// Bionic duplicants, who learn nothing else.
    Bionic,
}

struct Skill {
    id: &'static str,
    name: &'static str,
    /// The skills needed first.
    needs: Vec<&'static str>,
    with: With,
}

fn all_skills() -> &'static [Skill] {
    static ALL: OnceLock<Vec<Skill>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |l: &'static str| {
            let [id, name, needs, with] = l.split('\t').collect::<Vec<_>>().try_into().ok()?;
            let with = match with {
                "base" => With::Base,
                "spaced" => With::SpacedOut,
                "bionic" => With::Bionic,
                _ => With::All,
            };
            Some(Skill { id, name, needs: listed(needs), with })
        };
        include_str!("../fmt/data/oni_skills.tsv").lines().filter_map(row).collect()
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Group {
    Good,
    Bad,
    Stress,
    Joy,
}

struct Trait {
    id: &'static str,
    name: &'static str,
    group: Group,
    /// The content pack it needs.
    pack: &'static str,
    /// What it can't go with: traits, and interests after a `+`.
    clashes: Vec<&'static str>,
}

fn all_traits() -> &'static [Trait] {
    static ALL: OnceLock<Vec<Trait>> = OnceLock::new();
    ALL.get_or_init(|| {
        let row = |l: &'static str| {
            let [id, name, group, pack, clashes] = l.split('\t').collect::<Vec<_>>().try_into().ok()?;
            let group = match group {
                "good" => Group::Good,
                "bad" => Group::Bad,
                "stress" => Group::Stress,
                _ => Group::Joy,
            };
            Some(Trait { id, name, group, pack, clashes: listed(clashes) })
        };
        include_str!("../fmt/data/oni_traits.tsv").lines().filter_map(row).collect()
    })
}

fn listed(s: &'static str) -> Vec<&'static str> {
    s.split(',').filter(|x| !x.is_empty()).collect()
}

fn trait_of(id: &str) -> Option<&'static Trait> {
    all_traits().iter().find(|t| t.id == id)
}

fn trait_name(id: &str) -> String {
    match (trait_of(id), id.strip_prefix("GrantSkill_")) {
        (Some(t), _) => tr_any(t.name).to_string(),
        (_, Some(s)) => trf("Born with {0}", &[&skill_name(s)]),
        _ => words(id),
    }
}

fn skill_name(id: &str) -> String {
    all_skills().iter().find(|s| s.id == id).map_or_else(|| words(id), |s| tr_any(s.name).to_string())
}

/// The number the game keeps for a name.
fn hash(name: &str) -> i32 {
    crate::fmt::oni_map::hash(name) as i32
}

/// Skill points earned with this much experience, and the experience `points` of them take.
fn points(experience: f64) -> i64 {
    ((experience.max(0.0) / 150_000.0).powf(1.0 / 1.44) * 15.0).floor() as i64
}

fn experience(points: i64) -> f64 {
    let bar = |n: i64| (n as f64 / 15.0).powf(1.44) * 150_000.0;
    bar(points) + (bar(points + 1) - bar(points)) * 0.01
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(|t| t.as_str().map(str::to_string)).collect()
}

fn has_pack(cx: &GameCtx, id: &str) -> bool {
    id.is_empty() || cx.text("/Colony/Expansion").as_deref() == Some(id) || strings(cx.get("/Colony/Content")).iter().any(|c| c == id)
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let colony = cx.text("/Colony/Colony").unwrap_or_else(|| "Colony".into());
    let cycles = cx.int("/Colony/Cycles").unwrap_or(0);
    let n = cx.int("/Colony/Duplicants").unwrap_or(0);
    hero(ui, ACCENT, &colony, &trf("Cycle {0}  \u{00B7}  {1} duplicants  \u{00B7}  Oxygen Not Included", &[&cycles, &n]), |_| {});
    let names: Vec<String> = cx.get("/Duplicants").and_then(Value::as_object).into_iter().flat_map(|m| m.keys().cloned()).collect();
    care(ui, cx, &names);
    let has = |cx: &GameCtx, p: &str| cx.get(p).is_some();
    let mut pages = vec!["Duplicants"];
    if has(cx, "/Geysers") {
        geyser_button(ui, cx);
        pages.push("Geysers");
    }
    if has(cx, "/Worlds") {
        pages.extend(["Map", "Worlds & rockets"]);
    }
    if pages.len() > 1 {
        let list: Vec<String> = pages.iter().map(|s| s.to_string()).collect();
        match pages[super::pages(ui, "oni_tab", &list).min(pages.len() - 1)] {
            "Geysers" => return geysers(ui, cx),
            "Map" => return super::oni_map::map_tab(ui, cx),
            "Worlds & rockets" => return super::oni_map::worlds_tab(ui, cx, ACCENT),
            _ => {}
        }
    }
    panel(ui, "Duplicants", |ui| {
        if names.is_empty() {
            ui.weak(tr("No duplicants found in this save."));
            return;
        }
        let t = name_tabs(ui, "oni_dupe", &names);
        let base = join("/Duplicants", &names[t]);
        needs(ui, cx, &base);
        attributes(ui, cx, &base);
        traits(ui, cx, &base);
        interests(ui, cx, &base);
        skills(ui, cx, &base);
        ui.add_space(6.0);
        ui.weak(tr("Attribute levels top out at 20 without mods."));
    });
}

/// "Look after everyone": every need of every duplicant at its best.
fn care(ui: &mut Ui, cx: &mut GameCtx, names: &[String]) {
    let mut todo = vec![];
    for n in names {
        let base = format!("{}/Amounts", join("/Duplicants", n));
        for (id, _, _, _, best) in NEEDS {
            let p = format!("{base}/{id}");
            // A trait can lift the top: more than that is left as it is.
            if cx.can_edit(&p) && cx.num(&p).is_some_and(|v| if *best > 0.0 { v < *best } else { v > *best }) {
                todo.push((p, *best));
            }
        }
    }
    if names.is_empty() {
        return;
    }
    let tip = tr("Every duplicant is healthy, fed and rested, with no stress or radiation.");
    if quick_action(ui, tr("Look after everyone"), tip, !todo.is_empty(), tr("Already done.")) {
        for (p, v) in todo {
            cx.set(&p, f32_value(v as f32));
        }
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(tr_any(text)).strong());
}

/// A number kept within what the game allows.
fn bounded(ui: &mut Ui, id: &str, name: &str, now: f64, range: RangeInclusive<f64>, width: f32) -> Option<f64> {
    let shown = f32_value((now * 100.0).round() as f32 / 100.0);
    let opts = EditOpts { spoken: Some(name), ..Default::default() };
    let typed = value_editor_ex(ui, id, &shown, true, width, &opts).edit.and_then(|v| v.as_f64())?;
    Some(typed.clamp(*range.start(), *range.end()))
}

fn needs(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let rows: Vec<_> = NEEDS.iter().filter(|n| cx.can_edit(&format!("{base}/Amounts/{}", n.0))).collect();
    if rows.is_empty() {
        return;
    }
    heading(ui, "Condition");
    columns(ui, 260.0, rows.len(), |ui, i| {
        let (id, name, low, high, _) = rows[i];
        let p = format!("{base}/Amounts/{id}");
        let now = cx.num(&p).unwrap_or(0.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(130.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(130.0);
                ui.add(egui::Label::new(tr_any(name)).truncate());
            });
            if let Some(v) = bounded(ui, &p, tr_any(name), now, *low..=high.max(now), 100.0) {
                cx.set(&p, f32_value(v as f32));
            }
        });
    });
}

fn attributes(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let levels = format!("{base}/Klei.AI.AttributeLevels/saveLoadLevels");
    let count = cx.get(&levels).and_then(Value::as_array).map_or(0, Vec::len);
    let rows: Vec<(String, String)> = (0..count)
        .map(|i| (format!("{levels}/{i}"), cx.text(&format!("{levels}/{i}/attributeId")).unwrap_or_default()))
        // These are kept in the save, but no duplicant ever gains a level in them.
        .filter(|(_, id)| !matches!(id.as_str(), "PowerTinker" | "FarmTinker" | "Immunity" | "LifeSupport" | "Toggle"))
        .collect();
    if rows.is_empty() {
        return;
    }
    heading(ui, "Attributes");
    super::row_columns(ui, 420.0, rows.len(), |ui, range, col| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt(("oni_attr_scroll", col)).show_locked(ui, |ui| {
            egui::Grid::new(("oni_attr", base, col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Attribute"));
                ui.strong(tr("Level"));
                ui.strong(tr("Experience"));
                ui.end_row();
                for (p, id) in &rows[range] {
                    ui.label(tr_any(&words(id)));
                    cx.cell(ui, &format!("{p}/level"), 70.0);
                    cx.cell(ui, &format!("{p}/experience"), 110.0);
                    ui.end_row();
                }
            });
        });
    });
    let low: Vec<String> = rows.iter().map(|(p, _)| format!("{p}/level")).filter(|p| cx.can_edit(p) && cx.int(p).is_some_and(|v| v < TOP_LEVEL)).collect();
    if ui.add_enabled(!low.is_empty(), egui::Button::new(trf("Raise every attribute to {0}", &[&TOP_LEVEL]))).clicked() {
        for p in low {
            cx.set(&p, TOP_LEVEL.into());
        }
    }
}

/// Whether a duplicant can have this trait beside what they have.
fn fits(t: &Trait, have: &[String], interests: &[i32]) -> bool {
    let clash = |a: &Trait, id: &str| a.clashes.contains(&id);
    !have.iter().any(|h| h == t.id || clash(t, h) || trait_of(h).is_some_and(|o| clash(o, t.id))) && !t.clashes.iter().filter_map(|x| x.strip_prefix('+')).any(|g| interests.contains(&hash(g)))
}

fn traits(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let path = format!("{base}/Klei.AI.Traits/TraitIds");
    if !cx.can_edit(&path) {
        return;
    }
    let bionic = cx.flag(&format!("{base}/Bionic"));
    let have = strings(cx.get(&path));
    let liked: Vec<i32> = cx.get(&format!("{base}/MinionResume/AptitudeBySkillGroup")).and_then(Value::as_object).into_iter().flatten().filter_map(|(k, _)| k.parse().ok()).collect();
    let mut new: Option<Vec<String>> = None;
    heading(ui, "Traits");
    let group = |id: &str| trait_of(id).map(|t| t.group);
    // The two reactions are swapped, never missing: a duplicant has one of each.
    let swaps: Vec<_> = [(Group::Stress, tr("Stress reaction")), (Group::Joy, tr("Overjoyed response"))].into_iter().filter_map(|(g, title)| Some((g, title, have.iter().position(|h| group(h) == Some(g))?))).collect();
    columns(ui, 240.0, swaps.len(), |ui, i| {
        let (g, title, at) = swaps[i];
        let list: Vec<&Trait> = all_traits().iter().filter(|t| t.group == g && has_pack(cx, t.pack)).collect();
        let names: Vec<String> = list.iter().map(|t| tr_any(t.name).to_string()).collect();
        ui.vertical(|ui| {
            ui.label(title); // i18n-ok: already translated
            if let Some(Value::String(v)) = choice_editor_named(ui, &format!("{path}/{title}"), &trait_name(&have[at]), &names, 200.0, title) {
                if let Some(t) = names.iter().position(|n| *n == v) {
                    let mut all = have.clone();
                    all[at] = list[t].id.to_string();
                    new = Some(all);
                }
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        for (i, id) in have.iter().enumerate().filter(|(_, h)| !matches!(group(h), Some(Group::Stress | Group::Joy))) {
            // Skills and flaws a duplicant arrived with are tied to other parts of the save.
            if group(id).is_none() {
                ui.weak(trait_name(id));
                continue;
            }
            let name = trait_name(id);
            let text = format!("{name}  \u{00D7}");
            if ui.button(text).on_hover_text(trf("Remove {0}", &[&name])).clicked() { // i18n-ok: already translated
                let mut all = have.clone();
                all.remove(i);
                new = Some(all);
            }
        }
    });
    if !bionic {
        let kinds = [(Group::Good, tr("Add a good trait")), (Group::Bad, tr("Add a bad trait"))];
        columns(ui, 240.0, kinds.len(), |ui, i| {
            let (g, title) = kinds[i];
            let mut list: Vec<(String, &str)> = all_traits().iter().filter(|t| t.group == g && has_pack(cx, t.pack) && fits(t, &have, &liked)).map(|t| (tr_any(t.name).to_string(), t.id)).collect();
            list.sort();
            let names: Vec<String> = list.iter().map(|t| t.0.clone()).collect();
            if let Some(Value::String(v)) = choice_editor_named(ui, &format!("{path}/{title}"), title, &names, 200.0, title) {
                if let Some(t) = list.iter().find(|t| t.0 == v) {
                    let mut all = have.clone();
                    all.push(t.1.to_string());
                    new = Some(all);
                }
            }
        });
        ui.weak(tr("Traits that rule each other out, or an interest this duplicant has, aren't offered."));
    }
    if let Some(all) = new {
        cx.set(&path, json!(all));
    }
}

fn interests(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let path = format!("{base}/MinionResume/AptitudeBySkillGroup");
    if !cx.can_edit(&path) || cx.flag(&format!("{base}/Bionic")) {
        return;
    }
    let Some(have) = cx.get(&path).and_then(Value::as_object).cloned() else { return };
    let mine = strings(cx.get(&format!("{base}/Klei.AI.Traits/TraitIds")));
    let spaced = has_pack(cx, SPACED_OUT);
    let list: Vec<_> = GROUPS.iter().filter(|g| spaced || g.0 != "Rocketry").collect();
    heading(ui, "Interests");
    let mut flip = None;
    columns(ui, 170.0, list.len(), |ui, i| {
        let (id, name) = list[i];
        let mut on = have.get(&hash(id).to_string()).and_then(Value::as_f64).is_some_and(|v| v > 0.0);
        let barred = !on && mine.iter().filter_map(|t| trait_of(t)).any(|t| t.clashes.iter().any(|x| x.strip_prefix('+') == Some(*id)));
        let r = ui.add_enabled(!barred, egui::Checkbox::new(&mut on, tr_any(name)));
        if r.on_disabled_hover_text(tr("One of this duplicant's traits rules it out.")).changed() {
            flip = Some((*id, on));
        }
    });
    if let Some((id, on)) = flip {
        let mut all = have;
        let key = hash(id).to_string();
        if on {
            all.insert(key, f32_value(1.0));
        } else {
            all.shift_remove(&key);
        }
        cx.set(&path, Value::Object(all));
    }
}

/// Adds a skill with those it needs first, or takes it away with those that need it.
fn learn(known: &mut serde_json::Map<String, Value>, list: &[&'static Skill], id: &str, on: bool) {
    let mut open = vec![id.to_string()];
    while let Some(id) = open.pop() {
        if on {
            known.insert(id.clone(), true.into());
            let first = list.iter().filter(|s| s.id == id).flat_map(|s| &s.needs);
            open.extend(first.filter(|s| known.get(**s) != Some(&Value::Bool(true))).map(|s| s.to_string()));
        } else {
            known.shift_remove(&id);
            open.extend(list.iter().filter(|s| s.needs.contains(&id.as_str()) && known.contains_key(s.id)).map(|s| s.id.to_string()));
        }
    }
}

fn skills(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let resume = format!("{base}/MinionResume");
    let (path, total) = (format!("{resume}/MasteryBySkillID"), format!("{resume}/totalExperienceGained"));
    let Some(known) = cx.get(&path).and_then(Value::as_object).cloned().filter(|_| cx.can_edit(&path)) else { return };
    let granted = strings(cx.get(&format!("{resume}/GrantedSkillIDs")));
    let (bionic, spaced) = (cx.flag(&format!("{base}/Bionic")), has_pack(cx, SPACED_OUT));
    let list: Vec<_> = all_skills().iter().filter(|s| if bionic { s.with == With::Bionic } else { s.with == With::All || s.with == if spaced { With::SpacedOut } else { With::Base } }).collect();
    let earned = points(cx.num(&total).unwrap_or(0.0));
    let spent = |k: &serde_json::Map<String, Value>| k.iter().filter(|(id, v)| **v == Value::Bool(true) && !granted.contains(id)).count() as i64;
    heading(ui, "Skills");
    ui.label(tr("Total experience (skill points come from this):"));
    ui.horizontal_wrapped(|ui| {
        cx.editor(ui, &total, 130.0);
        ui.weak(trf("{0} skill points earned, {1} used.", &[&earned, &spent(&known)]));
    });
    let mut flip = None;
    columns(ui, 250.0, list.len(), |ui, i| {
        let Skill { id, name, .. } = list[i];
        let mut on = known.get(*id) == Some(&Value::Bool(true));
        let r = ui.add_enabled(!granted.iter().any(|g| g == id), egui::Checkbox::new(&mut on, tr_any(name)));
        if r.on_disabled_hover_text(tr("This duplicant was born with it.")).changed() {
            flip = Some((*id, on));
        }
    });
    let mut new = None;
    if let Some((id, on)) = flip {
        let mut all = known.clone();
        learn(&mut all, &list, id, on);
        for g in &granted {
            all.insert(g.clone(), true.into());
        }
        new = Some(all);
    }
    let every = list.iter().all(|s| known.get(s.id) == Some(&Value::Bool(true)));
    if ui.add_enabled(!every, egui::Button::new(tr("Learn every skill"))).clicked() {
        let mut all = known;
        list.iter().for_each(|s| {
            all.insert(s.id.into(), true.into());
        });
        new = Some(all);
    }
    ui.weak(tr("Every skill raises the morale a duplicant needs. Experience goes up with them when there aren't enough skill points."));
    if let Some(all) = new {
        let need = spent(&all);
        cx.set(&path, Value::Object(all));
        if need > earned && cx.can_edit(&total) {
            cx.set(&total, f32_value(experience(need) as f32));
        }
    }
}

/// What a kind of geyser can be: kilograms per cycle, seconds between eruptions, how much of
/// that it erupts, seconds between its active times, and how much of that it is active.
struct Range([(f64, f64); 5]);

fn range_of(kind: &str) -> Option<Range> {
    let rate = match kind {
        "steam" | "slush_water" | "slush_salt_water" | "liquid_sulfur" => (1000.0, 2000.0),
        "hot_steam" => (500.0, 1000.0),
        "hot_water" | "filthy_water" | "salt_water" | "murky_brine" => (2000.0, 4000.0),
        "small_volcano" => (400.0, 800.0),
        "big_volcano" | "molten_niobium" => (800.0, 1600.0),
        "liquid_co2" => (100.0, 200.0),
        "hot_co2" | "hot_hydrogen" | "hot_po2" | "slimy_po2" | "chlorine_gas" | "chlorine_gas_cool" | "methane" => (70.0, 140.0),
        "molten_copper" | "molten_iron" | "molten_gold" | "molten_aluminum" | "molten_tungsten" | "molten_cobalt" => (200.0, 400.0),
        "oil_drip" => (1.0, 250.0),
        _ => return None,
    };
    let (wait, share) = match kind {
        "small_volcano" | "big_volcano" | "molten_niobium" => ((6000.0, 12000.0), (0.005, 0.01)),
        "oil_drip" => ((600.0, 600.0), (1.0, 1.0)),
        k if k.starts_with("molten_") => ((480.0, 1080.0), (1.0 / 60.0, 0.1)),
        _ => ((60.0, 1140.0), (0.1, 0.9)),
    };
    let year = if kind == "oil_drip" { (100.0, 500.0) } else { (15_000.0, 135_000.0) };
    Some(Range([rate, wait, share, year, (0.4, 0.8)]))
}

/// The game bends a roll so that most geysers are near the middle of their range.
const EDGE: f64 = 0.002472623;

fn from_roll(roll: f64, (low, high): (f64, f64)) -> f64 {
    let t = roll * (1.0 - EDGE * 2.0) + EDGE;
    (6.0 - (1.0 / t - 1.0).ln()) / 12.0 * (high - low) + low
}

fn to_roll(v: f64, (low, high): (f64, f64)) -> f64 {
    if high <= low {
        return 0.5;
    }
    if v <= low || v >= high {
        return if v <= low { 0.0 } else { 1.0 };
    }
    let share = (v - low) / (high - low);
    ((1.0 / (1.0 + (6.0 - 12.0 * share).exp()) - EDGE) / (1.0 - EDGE * 2.0)).clamp(0.0, 1.0)
}

fn geyser_list(cx: &GameCtx) -> Vec<(String, Range)> {
    let all = cx.get("/Geysers").and_then(Value::as_object).into_iter().flatten();
    all.filter_map(|(k, v)| Some((k.clone(), range_of(v.get("Type")?.as_str()?)?))).collect()
}

/// The two rolls behind the average output, where they aren't at the top.
fn below_best(cx: &GameCtx, base: &str) -> Vec<String> {
    [GEYSER_ROLLS[0], GEYSER_ROLLS[4]].iter().map(|r| format!("{base}/{r}")).filter(|p| cx.can_edit(p) && cx.num(p).is_some_and(|v| v < 1.0)).collect()
}

fn geyser_button(ui: &mut Ui, cx: &mut GameCtx) {
    let low: Vec<String> = geyser_list(cx).iter().flat_map(|(k, _)| below_best(cx, &join("/Geysers", k))).collect();
    let tip = tr("Every geyser, vent and volcano gives as much as its kind ever can, and stays active as long as it can.");
    if quick_action(ui, tr("Best geysers"), tip, !low.is_empty(), tr("Already done.")) {
        for p in low {
            cx.set(&p, f32_value(1.0));
        }
    }
}

fn geysers(ui: &mut Ui, cx: &mut GameCtx) {
    let map = super::oni_map::map_of(cx);
    let world = |cx: &GameCtx, base: &str| -> Option<String> {
        let at = |i: usize| cx.int(&format!("{base}/Position/{i}")).and_then(|n| usize::try_from(n).ok());
        let (x, y) = (at(0)?, at(1)?);
        map.as_ref().filter(|m| m.worlds.len() > 1)?.worlds.iter().find(|w| (w.x..w.x + w.w).contains(&x) && (w.y..w.y + w.h).contains(&y)).map(|w| w.name.clone())
    };
    panel(ui, "Geysers", |ui| {
        ui.weak(tr("The limits are what the game can roll for that kind of geyser. The average is over a whole active time."));
        for (key, range) in geyser_list(cx) {
            let base = join("/Geysers", &key);
            let value = |cx: &GameCtx, i: usize| cx.num(&format!("{base}/{}", GEYSER_ROLLS[i])).map_or(0.0, |r| from_roll(r, range.0[i]));
            let name = tr_any(key.split(" (").next().unwrap_or(&key)).to_string();
            let mut title = trf("{0}: {1} kg per cycle", &[&name, &value(cx, 0).round()]);
            if let Some(w) = world(cx, &base) {
                title = format!("{title}  \u{00B7}  {w}");
            }
            egui::CollapsingHeader::new(title).id_salt(&base).show(ui, |ui| {
                let rows = [
                    (tr("Output (kg per cycle)"), 1.0),
                    (tr("Time between eruptions (seconds)"), 1.0),
                    (tr("Erupting (% of that time)"), 100.0),
                    (tr("Active and dormant time (cycles)"), 1.0 / 600.0),
                    (tr("Active (% of that time)"), 100.0),
                ];
                egui::Grid::new(&base).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (i, (label, unit)) in rows.into_iter().enumerate() {
                        let (low, high) = (range.0[i].0 * unit, range.0[i].1 * unit);
                        if high <= low {
                            continue;
                        }
                        let p = format!("{base}/{}", GEYSER_ROLLS[i]);
                        ui.label(label); // i18n-ok: already translated
                        if let Some(v) = bounded(ui, &p, label, value(cx, i) * unit, low..=high, 90.0) {
                            cx.set(&p, f32_value(to_roll(v / unit, range.0[i]) as f32));
                        }
                        ui.weak(trf("{0} to {1}", &[&round(low), &round(high)]));
                        ui.end_row();
                    }
                });
                let low = below_best(cx, &base);
                if ui.add_enabled(!low.is_empty(), egui::Button::new(tr("Best output"))).clicked() {
                    for p in low {
                        cx.set(&p, f32_value(1.0));
                    }
                }
            });
        }
    });
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{decode_with, encode, Content, Options};

    #[test]
    fn skill_points_match_the_experience_they_take() {
        for n in 0..60 {
            assert_eq!(points(experience(n)), n);
        }
        assert_eq!(points(5661.435546875), 1);
    }

    #[test]
    fn rolls_and_amounts_go_both_ways() {
        let water = range_of("hot_water").unwrap().0;
        // As kept in a save: the roll, and the output the game worked out from it.
        assert!((from_roll(0.1353263258934021, water[0]) - 2693.44384765625).abs() < 0.01);
        for v in [2000.0, 2500.0, 3999.0, 4000.0] {
            assert!((from_roll(to_roll(v, water[0]), water[0]) - v).abs() < 0.01);
        }
        assert_eq!((to_roll(2000.0, water[0]), to_roll(9e9, water[0])), (0.0, 1.0));
    }

    #[test]
    fn a_skill_comes_with_those_before_it() {
        let list: Vec<_> = all_skills().iter().filter(|s| matches!(s.with, With::All | With::SpacedOut)).collect();
        let mut known = serde_json::Map::new();
        learn(&mut known, &list, "RocketPiloting2", true);
        assert_eq!(known.len(), 4);
        learn(&mut known, &list, "Researching1", false);
        assert_eq!(known.keys().collect::<Vec<_>>(), ["RocketPiloting1"]);
    }

    #[test]
    fn traits_that_clash_are_not_offered() {
        let have = ["NightOwl".to_string()];
        assert!(!fits(trait_of("EarlyBird").unwrap(), &have, &[]));
        assert!(!fits(trait_of("CantDig").unwrap(), &have, &[hash("Mining")]));
        assert!(fits(trait_of("CantDig").unwrap(), &have, &[hash("Art")]));
        assert!(all_traits().iter().all(|t| t.clashes.iter().all(|x| x.strip_prefix('+').map_or(trait_of(x).is_some(), |g| GROUPS.iter().any(|o| o.0 == g)))));
    }

    /// Set `ONI_SAVES` to a folder of saves to try the edits on them, and `ONI_OUT` to keep the
    /// results.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("ONI_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
            let raw = std::fs::read(&f).unwrap();
            let mut d = decode_with(&raw, &Options::for_path(&f));
            let Content::Tree(t) = &mut d.content else {
                println!("{f:?} doesn't open");
                continue;
            };
            let root = (*t.view).clone();
            let mut edits: Vec<(String, Value)> = vec![];
            for (k, v) in root["Duplicants"].as_object().unwrap() {
                let base = join("/Duplicants", k);
                let bionic = v["Bionic"] == true;
                for (id, _, _, _, best) in NEEDS {
                    if v.pointer(&format!("/Amounts/{id}")).is_some() {
                        edits.push((format!("{base}/Amounts/{id}"), f32_value(*best as f32)));
                    }
                }
                let mut traits = strings(v.pointer("/Klei.AI.Traits/TraitIds"));
                if !bionic {
                    traits.retain(|t| t != "NightOwl" && t != "Anemic");
                    traits.extend(["Twinkletoes", "EarlyBird"].map(String::from));
                }
                edits.push((format!("{base}/Klei.AI.Traits/TraitIds"), json!(traits)));
                let mut all = v.pointer("/MinionResume/MasteryBySkillID").unwrap().as_object().unwrap().clone();
                for s in all_skills().iter().filter(|s| (s.with == With::Bionic) == bionic && s.with != With::SpacedOut) {
                    all.insert(s.id.into(), true.into());
                }
                edits.push((format!("{base}/MinionResume/totalExperienceGained"), f32_value(experience(all.len() as i64) as f32)));
                edits.push((format!("{base}/MinionResume/MasteryBySkillID"), Value::Object(all)));
                if !bionic {
                    let mut liked = v.pointer("/MinionResume/AptitudeBySkillGroup").unwrap().as_object().unwrap().clone();
                    liked.insert(hash("Art").to_string(), f32_value(1.0));
                    liked.shift_remove(&hash("Mining").to_string());
                    edits.push((format!("{base}/MinionResume/AptitudeBySkillGroup"), Value::Object(liked)));
                }
            }
            for (k, _) in root["Geysers"].as_object().unwrap() {
                edits.extend([0, 4].map(|i| (format!("{}/{}", join("/Geysers", k), GEYSER_ROLLS[i]), f32_value(1.0))));
            }
            for (p, v) in edits {
                t.set(&p, v).unwrap_or_else(|e| panic!("{f:?} {p}: {e}"));
            }
            let out = encode(&d.layers, &d.content).unwrap();
            let back = decode_with(&out, &Options::for_path(&f));
            let (Content::Tree(a), Content::Tree(b)) = (&d.content, &back.content) else { panic!("{f:?}") };
            assert!(a.agrees_with(b), "{f:?}");
            println!("{f:?} {} -> {}", raw.len(), out.len());
            if let Ok(o) = std::env::var("ONI_OUT") {
                std::fs::write(std::path::Path::new(&o).join(f.file_name().unwrap()), out).unwrap();
            }
        }
    }
}
