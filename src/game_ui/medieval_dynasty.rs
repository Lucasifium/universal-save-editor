//! Medieval Dynasty: the bag and storages by item name, your villagers, recipes and world rules.
//! Saves from before co-op keep an item as a record; later ones write it as a line of text
//! ("Coin 6890 0 1 …") and keep every player in one list.

use super::catalog::table;
use super::{grid_head, note_edited, panel, quick_action, GameCtx};
use crate::i18n::{tr, tx};
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::Value;
use std::collections::HashMap;

/// The skills and the letter their fields begin with.
static SKILLS: [(&str, &str); 6] = [("E", tx("Extraction")), ("H", tx("Hunting")), ("F", tx("Farming")), ("D", tx("Diplomacy")), ("S", tx("Survival")), ("C", tx("Crafting"))];
/// Fields read by name: who a villager belongs to, and the recipes.
static OWNER: &str = "Ownership";
static SCHEMES: &str = "Schemes";
/// The highest level of a skill.
const LEVEL: f64 = 10.0;
/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST: i64 = i32::MAX as i64;

/// The switches and numbers of a custom game, and how far each number goes (0 for a switch).
static RULES: [(&str, &str, f64); 21] = [
    ("UnlimitedHP", tx("Unlimited health"), 0.0),
    ("UnlimitedStamina", tx("Unlimited stamina"), 0.0),
    ("UnlimitedFood", tx("Unlimited food"), 0.0),
    ("UnlimitedWater", tx("Unlimited water"), 0.0),
    ("UnlimitedWeight", tx("Unlimited carry weight"), 0.0),
    ("FastCrafting", tx("Fast crafting"), 0.0),
    ("FastBuilding", tx("Fast building"), 0.0),
    ("StopSpoilForDroppedItems", tx("Dropped items don't spoil"), 0.0),
    ("DaysPerSeason", tx("Days per season"), 30.0),
    ("XPGainMultiplier", tx("Skill experience (times)"), 10.0),
    ("TechnologyGainMultiplier", tx("Technology gain (times)"), 10.0),
    ("DynastyReputationGainMultiplier", tx("Reputation gain (times)"), 10.0),
    ("NPCNeeds_FoodMultiplier", tx("Food villagers need (times)"), 10.0),
    ("NPCNeeds_WaterMultiplier", tx("Water villagers need (times)"), 10.0),
    ("NPCNeeds_WoodMultiplier", tx("Wood villagers need (times)"), 10.0),
    ("BanditsDamageMultiplier", tx("Bandit damage (times)"), 10.0),
    ("AnimalsHPMultiplier", tx("Animal health (times)"), 10.0),
    ("AnimalsDamageMultiplier", tx("Animal damage (times)"), 10.0),
    ("WeaponDurabilityMultiplier", tx("Weapon wear (times)"), 10.0),
    ("ArmorDurabilityMultiplier", tx("Armor wear (times)"), 10.0),
    ("BuildingsLimitMultiplier", tx("Building limit (times)"), 20.0),
];

/// The key of the field `name`: blueprint fields carry a number and an identifier behind it
/// ("Age_17_95D4C25B404796B039F50EAB60304D82").
fn key<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    v.as_object()?.keys().map(String::as_str).find(|k| {
        let Some(rest) = k.strip_prefix(name) else { return false };
        rest.is_empty()
            || rest.strip_prefix('_').and_then(|r| r.split_once('_')).is_some_and(|(n, id)| {
                !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
            })
    })
}

/// The field `names` below `v`, one inside the other, with its pointer.
fn field<'a>(v: &'a Value, at: &str, names: &[&str]) -> Option<(String, &'a Value)> {
    let (mut v, mut p) = (v, at.to_string());
    for n in names {
        let k = key(v, n)?;
        p = format!("{p}/{k}");
        v = v.get(k)?;
    }
    Some((p, v))
}

fn item_name(id: &str) -> String {
    static NAMES: std::sync::OnceLock<HashMap<&'static str, &'static str>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| table(include_str!("ids/medieval_dynasty_items.txt")).into_iter().filter_map(|f| Some((*f.first()?, *f.get(1)?))).collect());
    names.get(id).map_or_else(|| super::words(id), |n| n.to_string())
}

/// One stack: its name, where its count is and what it is now.
#[derive(Debug, PartialEq)]
struct Stack {
    name: String,
    ptr: String,
    count: i64,
}

/// Coins are written in tenths in a line of text.
fn unit(line: &str) -> i64 {
    if line.starts_with("Coin ") { 10 } else { 1 }
}

fn stacks(list: &Value, at: &str) -> Vec<Stack> {
    let one = |(i, v): (usize, &Value)| {
        let p = format!("{at}/{i}");
        if let Some(line) = v.as_str() {
            let mut t = line.split(' ');
            let id = t.next()?;
            let n: i64 = t.next()?.parse().ok()?;
            return Some(Stack { name: item_name(id), ptr: p, count: n / unit(line) });
        }
        let id = field(v, &p, &["ID"])?.1.as_str()?.to_string();
        let (ptr, n) = field(v, &p, &["Count"])?;
        (id != "None").then(|| Stack { name: item_name(&id), ptr, count: n.as_i64().unwrap_or(0) })
    };
    list.as_array().into_iter().flatten().enumerate().filter_map(one).collect()
}

/// What the value at a stack's place becomes with another count.
fn with_count(now: &Value, n: i64) -> Value {
    let Some(line) = now.as_str() else { return n.into() };
    let mut t: Vec<&str> = line.split(' ').collect();
    let text = (n * unit(line)).to_string();
    if t.len() > 1 {
        t[1] = &text;
    }
    t.join(" ").into()
}

/// A number box of one width, so the columns line up.
fn drag_box(ui: &mut Ui, on: bool, p: &str, drag: egui::DragValue) -> egui::Response {
    let size = egui::vec2(78.0, ui.spacing().interact_size.y);
    ui.push_id(p, |ui| ui.add_enabled_ui(on, |ui| crate::number_input::drag_sized(ui, size, drag)).inner).inner
}

fn number(ui: &mut Ui, cx: &mut GameCtx, p: &str, name: &str, range: std::ops::RangeInclusive<f64>) {
    // An empty pointer is a field this save does not have, not the whole save.
    let Some(now) = cx.get(p).filter(|_| !p.is_empty()) else {
        ui.label("");
        return;
    };
    let whole = now.is_i64() || now.is_u64();
    let was = now.as_f64().unwrap_or(0.0);
    if cx.modified(p) {
        note_edited(ui);
    }
    let mut v = was;
    let drag = crate::number_input::drag_value(&mut v).range(range).clamp_existing_to_range(false).speed(if whole { 0.1 } else { 0.05 }).max_decimals(if whole { 0 } else { 2 });
    let r = drag_box(ui, cx.can_edit(p), p, drag);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if r.changed() && v != was {
        cx.set(p, if whole { (v.round() as i64).into() } else { v.into() });
    }
}

fn goods(ui: &mut Ui, cx: &mut GameCtx, title: &str, id: &str, list: Vec<Stack>) {
    if list.is_empty() {
        return;
    }
    panel(ui, title, |ui| {
        if list.iter().any(|s| cx.modified(&s.ptr)) {
            note_edited(ui);
        }
        let q = super::simple::filter(ui, id, list.len());
        let mut rows: Vec<&Stack> = list.iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q)).collect();
        rows.sort_by(|a, b| super::simple::natural_cmp(&a.name, &b.name));
        egui::ScrollArea::both().show_list(ui, (id, "list"), 420.0, |ui| {
            super::row_columns(ui, 320.0, rows.len(), |ui, range, col| {
                egui::Grid::new((id, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for s in &rows[range] {
                        cx.label_as_is(ui, &s.name, &s.ptr);
                        let mut n = s.count;
                        let r = drag_box(ui, cx.can_edit(&s.ptr), &s.ptr, crate::number_input::drag_value(&mut n).range(1..=MOST).clamp_existing_to_range(false).speed(0.5));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{}, {}", s.name, tr("Count"))));
                        if n != s.count {
                            if let Some(v) = cx.get(&s.ptr).map(|v| with_count(v, n)) {
                                cx.set(&s.ptr, v);
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
    });
}

/// Your own villagers: the name and where each is.
fn villagers(root: &Value) -> Vec<(String, String)> {
    let all = root.get("NPCs").and_then(Value::as_array);
    all.into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, v)| field(v, "", &[OWNER]).is_some_and(|o| o.1.as_i64() == Some(0)))
        .map(|(i, v)| (field(v, "", &["Name"]).and_then(|n| n.1.as_str().map(String::from)).unwrap_or_default(), format!("/NPCs/{i}")))
        .collect()
}

fn village(ui: &mut Ui, cx: &mut GameCtx) {
    let mut people = villagers(cx.root);
    if people.is_empty() {
        return;
    }
    people.sort_by(|a, b| a.0.cmp(&b.0));
    let at = |cx: &GameCtx, p: &str, names: &[&str]| cx.get(p).and_then(|v| field(v, p, names)).map(|f| f.0);
    let mut low: Vec<(String, Value)> = vec![];
    for (_, p) in &people {
        for k in ["Affection", "Mood"] {
            let Some(q) = at(cx, p, &[k]) else { continue };
            let Some(v) = cx.get(&q) else { continue };
            if v.as_f64().is_some_and(|n| n < 100.0) {
                low.push((q, if v.is_f64() { 100.0.into() } else { 100.into() }));
            }
        }
    }
    if quick_action(ui, tr("Please every villager"), tr("Sets the affection and mood of everyone in your village to 100."), !low.is_empty(), tr("There is nothing left to change.")) {
        for (p, v) in low {
            cx.set(&p, v);
        }
    }
    let skilled = at(cx, &people[0].1, &["Skills"]).is_some();
    panel(ui, tr("Villagers"), |ui| {
        egui::ScrollArea::both().show_list(ui, "md_people", 460.0, |ui| {
            egui::Grid::new("md_people_grid").num_columns(9).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in [tr("Name"), tr("Affection"), tr("Mood")] {
                    grid_head(ui, h);
                }
                for (_, h) in SKILLS.iter().filter(|_| skilled) {
                    grid_head(ui, tr(h));
                }
                ui.end_row();
                for (name, p) in &people {
                    ui.label(name); // i18n-ok: a name from the save
                    for (k, h) in [("Affection", tr("Affection")), ("Mood", tr("Mood"))] {
                        let q = at(cx, p, &[k]).unwrap_or_default();
                        number(ui, cx, &q, &format!("{name}, {h}"), 0.0..=100.0);
                    }
                    for (k, h) in SKILLS.iter().filter(|_| skilled) {
                        let q = at(cx, p, &["Skills", &format!("{k}_L")]).unwrap_or_default();
                        number(ui, cx, &q, &format!("{name}, {}", tr(h)), 1.0..=LEVEL);
                    }
                    ui.end_row();
                }
            });
        });
    });
}

/// Recipes the save still keeps locked.
fn recipes(ui: &mut Ui, cx: &mut GameCtx) {
    let Some((at, list)) = field(cx.root, "", &["TechnologyPoints", SCHEMES]) else { return };
    let n = list.as_array().map_or(0, Vec::len);
    let locked: Vec<String> = (0..n).filter_map(|i| field(list.get(i)?, &format!("{at}/{i}"), &["Locked"])).filter(|(_, v)| *v == &Value::Bool(true)).map(|(p, _)| p).collect();
    if quick_action(ui, tr("Unlock all recipes"), tr("Opens every building and crafting recipe, whatever technology you have."), !locked.is_empty(), tr("There is nothing left to change.")) {
        for p in locked {
            cx.set(&p, false.into());
        }
    }
}

fn rules(ui: &mut Ui, cx: &mut GameCtx) {
    let found: Vec<_> = RULES.iter().filter(|r| cx.get(&format!("/{}", r.0)).is_some()).collect();
    if found.is_empty() {
        return;
    }
    panel(ui, tr("World rules"), |ui| {
        super::row_columns(ui, 340.0, found.len(), |ui, range, col| {
            egui::Grid::new(("md_rules", col)).num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                for (k, name, most) in &found[range] {
                    let p = format!("/{k}");
                    let old = cx.get(&p).cloned();
                    cx.label(ui, tr(name), &p);
                    if *most == 0.0 {
                        cx.compact(ui, &p, 60.0);
                    } else {
                        number(ui, cx, &p, tr(name), if *k == "DaysPerSeason" { 1.0..=*most } else { 0.0..=*most });
                    }
                    ui.end_row();
                    // What the world changes to at the next season has to say the same.
                    let twin = format!("/{k}_OnSeasonChange");
                    let new = cx.edits.iter().rev().find(|e| e.0 == p).map(|e| e.1.clone());
                    if let Some(v) = new.filter(|v| Some(v) != old.as_ref() && cx.get(&twin).is_some()) {
                        cx.set(&twin, v);
                    }
                }
            });
        });
    });
}

/// The players of a save with co-op, each with needs, skills and bag.
fn players(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(list) = cx.get("/Multi_PlayersData").and_then(Value::as_array) else { return };
    let names: Vec<String> = list.iter().map(|p| field(p, "", &["Name"]).and_then(|n| n.1.as_str().map(String::from)).unwrap_or_default()).collect();
    if names.is_empty() {
        return;
    }
    let mut who = 0;
    panel(ui, tr("Player"), |ui| {
        who = if names.len() > 1 { super::name_tabs(ui, "md_players", &names) } else { 0 };
        let base = format!("/Multi_PlayersData/{who}");
        ui.strong(&names[who]); // i18n-ok: a player's name
        let at = |cx: &GameCtx, names: &[&str]| cx.get(&base).and_then(|v| field(v, &base, names)).map(|f| f.0).unwrap_or_default();
        super::columns(ui, 420.0, 2, |ui, side| {
            if side == 0 {
                egui::Grid::new("md_needs").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                    for (k, h) in [("Health", tr("Health")), ("Stamina", tr("Stamina")), ("Food", tr("Food")), ("Water", tr("Water"))] {
                        let p = at(cx, &["Stats", k]);
                        if p.is_empty() {
                            continue;
                        }
                        cx.label(ui, h, &p);
                        number(ui, cx, &p, h, 0.0..=1.0);
                        ui.end_row();
                    }
                });
            } else {
                egui::Grid::new("md_skills").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Skill"), tr("Level"), tr("Unspent points")] {
                        grid_head(ui, h);
                    }
                    ui.end_row();
                    for (k, h) in &SKILLS {
                        ui.label(tr(h));
                        for (tail, what, most) in [("L", tr("Level"), LEVEL), ("Pt", tr("Unspent points"), 99.0)] {
                            let p = at(cx, &["Skills", &format!("{k}_{tail}")]);
                            number(ui, cx, &p, &format!("{}, {what}", tr(h)), 0.0..=most);
                        }
                        ui.end_row();
                    }
                });
            }
        });
    });
    let base = format!("/Multi_PlayersData/{who}");
    let bag = cx.get(&base).and_then(|v| field(v, &base, &["EQ_Data"])).map(|(p, v)| stacks(v, &p)).unwrap_or_default();
    goods(ui, cx, tr("Bag"), "md_bag", bag);
}

/// The four technologies, in the order the line of text keeps them.
static TECHNOLOGY: [&str; 4] = [tx("Building"), tx("Survival"), tx("Farming"), tx("Crafting")];

/// The numbers of a line like "141656 79896 24221 10469".
fn numbers(line: &str) -> Option<Vec<i64>> {
    line.split(' ').map(|n| n.parse().ok()).collect::<Option<Vec<i64>>>().filter(|n| n.len() == TECHNOLOGY.len())
}

/// The season and year, and the technology points where they are one line of text.
fn world(ui: &mut Ui, cx: &mut GameCtx) {
    const SEASONS: [&str; 4] = [tx("Spring"), tx("Summer"), tx("Autumn"), tx("Winter")];
    let time = |cx: &GameCtx, k: &str| field(cx.root, "", &["Time", k]).map(|f| f.0).unwrap_or_default();
    let (season, year) = (time(cx, "Season"), time(cx, "Year"));
    let points = field(cx.root, "", &["Technology", "Points"]).and_then(|(p, v)| Some((p, numbers(v.as_str()?)?)));
    if season.is_empty() && year.is_empty() && points.is_none() {
        return;
    }
    panel(ui, tr("Season and technology"), |ui| {
        egui::Grid::new("md_world").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
            // The first season is left out of the file like every other zero.
            if let Some(now) = cx.int(&season).filter(|n| (0..4).contains(n) && !season.is_empty()) {
                cx.label(ui, tr("Season"), &season);
                let mut to = now;
                egui::ComboBox::from_id_salt("md_season").selected_text(tr(SEASONS[now as usize])).show_ui(ui, |ui| {
                    for (i, s) in SEASONS.iter().enumerate() {
                        ui.selectable_value(&mut to, i as i64, tr(s));
                    }
                });
                if to != now {
                    cx.set(&season, to.into());
                }
                ui.end_row();
            }
            if !year.is_empty() {
                cx.label(ui, tr("Year"), &year);
                number(ui, cx, &year, tr("Year"), 1.0..=MOST as f64);
                ui.end_row();
            }
        });
        let Some((p, now)) = points else { return };
        ui.add_space(6.0);
        super::row_columns(ui, 300.0, TECHNOLOGY.len(), |ui, range, col| {
            egui::Grid::new(("md_tech", col)).num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                for i in range {
                    let name = TECHNOLOGY[i];
                    cx.label(ui, tr(name), &p);
                    let mut n = now[i];
                    let r = drag_box(ui, cx.can_edit(&p), &format!("{p}/{i}"), crate::number_input::drag_value(&mut n).range(0..=MOST).clamp_existing_to_range(false).speed(10.0));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, tr(name)));
                    if n != now[i] {
                        let mut all = now.clone();
                        all[i] = n;
                        cx.set(&p, all.iter().map(i64::to_string).collect::<Vec<_>>().join(" ").into());
                    }
                    ui.end_row();
                }
            });
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    recipes(ui, cx);
    world(ui, cx);
    players(ui, cx);
    let bag = field(cx.root, "", &["PlayerData", "EQ"]).map(|(p, v)| stacks(v, &p)).unwrap_or_default();
    goods(ui, cx, tr("Bag"), "md_bag", bag);
    for (keys, title, id) in [(["ResourceStorage", "ResourceStorage_Data"], tr("Resource storage"), "md_store"), (["FoodStorage", "FoodStorage_Data"], tr("Food storage"), "md_food")] {
        for k in keys {
            let list = cx.get(&format!("/{k}")).map(|v| stacks(v, &format!("/{k}"))).unwrap_or_default();
            goods(ui, cx, title, id, list);
        }
    }
    village(ui, cx);
    rules(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fields_are_found_by_their_plain_name() {
        let v = json!({"Skills_27_BC25071441646825BA0361A6C186A2B6": {"E_L_62_87035C8C4554FD207A64F392A82F8C80": 2, "E_Pt_64_6F840D5D41BFBBFF5E49CB8F78BC2346": 12}, "HP": 1});
        assert_eq!(field(&v, "/a", &["Skills", "E_Pt"]).unwrap().1, &json!(12));
        assert_eq!(field(&v, "", &["Skills", "E_L"]).unwrap().1, &json!(2));
        assert!(field(&v, "", &["Skill"]).is_none() && field(&v, "", &["Skills", "E"]).is_none());
        assert_eq!(key(&v, "HP"), Some("HP"));
    }

    #[test]
    fn both_kinds_of_stacks_read_and_change() {
        let old = json!([{"ID_8_4F27866A4A6D5E95B59001A7FC0A0EB3": "Rock", "Count_5_C53A69004BB01EEBBA02CD86D4CBA6C6": 7}, {"ID_8_4F27866A4A6D5E95B59001A7FC0A0EB3": "None", "Count_5_C53A69004BB01EEBBA02CD86D4CBA6C6": 0}]);
        let s = stacks(&old, "/x");
        assert_eq!(s, [Stack { name: "Stone".into(), ptr: "/x/0/Count_5_C53A69004BB01EEBBA02CD86D4CBA6C6".into(), count: 7 }]);
        assert_eq!(with_count(&json!(7), 9), json!(9));
        let new = json!(["Coin 6890 0 1 0 0 0 0 0 1000 0", "Log 12 0 1 0 0 1000 0", "broken"]);
        let s = stacks(&new, "/y");
        assert_eq!(s.iter().map(|s| (s.name.as_str(), s.count)).collect::<Vec<_>>(), [("Coin", 689), ("Log", 12)]);
        assert_eq!(with_count(&new[0], 1000), json!("Coin 10000 0 1 0 0 0 0 0 1000 0"));
        assert_eq!(with_count(&new[1], 0), json!("Log 0 0 1 0 0 1000 0"));
    }

    #[test]
    fn technology_points_are_four_numbers() {
        assert_eq!(numbers("141656 79896 24221 10469"), Some(vec![141_656, 79_896, 24_221, 10_469]));
        assert_eq!(numbers("1 2 3"), None);
        assert_eq!(numbers("a b c d"), None);
    }

    #[test]
    fn only_your_own_people_are_listed() {
        let id = "EEFEBD7744D0F6A22748D4A7ACB0A79D";
        let root = json!({"NPCs": [{format!("Ownership_105_{id}"): 3, format!("Name_8_{id}"): "A"}, {format!("Ownership_105_{id}"): 0, format!("Name_8_{id}"): "B"}]});
        assert_eq!(villagers(&root), [("B".to_string(), "/NPCs/1".to_string())]);
    }
}
