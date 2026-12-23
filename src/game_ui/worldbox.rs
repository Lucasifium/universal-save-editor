//! WorldBox: world laws, what each village has stored, and the traits of every creature.

use super::{note_edited, panel, words, GameCtx};
use crate::i18n::{tr, trf, tx};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

/// The laws and ages by the names the game's menus give them.
static LAWS: [(&str, &str); 33] = [
    ("world_law_diplomacy", tx("Diplomacy")),
    ("world_law_peaceful_monsters", tx("Peaceful monsters")),
    ("world_law_hunger", tx("Hunger")),
    ("world_law_vegetation_random_seeds", tx("Random seeds")),
    ("world_law_vegetation_seeds", tx("Vegetation spreads")),
    ("world_law_grow_minerals", tx("Minerals grow")),
    ("world_law_grow_grass", tx("Grass grows")),
    ("world_law_biome_overgrowth", tx("Biome overgrowth")),
    ("world_law_kingdom_expansion", tx("Kingdom expansion")),
    ("world_law_old_age", tx("Old age")),
    ("world_law_animals_spawn", tx("Animals spawn")),
    ("world_law_animals_babies", tx("Animals have babies")),
    ("world_law_rebellions", tx("Rebellions")),
    ("world_law_border_stealing", tx("Border stealing")),
    ("world_law_erosion", tx("Erosion")),
    ("world_law_forever_lava", tx("Lava never cools")),
    ("world_law_disasters_nature", tx("Natural disasters")),
    ("world_law_disasters_other", tx("Other disasters")),
    ("world_law_angry_civilians", tx("Angry villagers")),
    ("world_law_civ_babies", tx("Villagers have babies")),
    ("world_law_forever_tumor_creep", tx("Tumor creep never stops")),
    ("world_law_civ_army", tx("Villages raise armies")),
    ("world_law_civ_limit_population_100", tx("At most 100 villagers per village")),
    ("age_hope", tx("Age of Hope")),
    ("age_sun", tx("Age of Sun")),
    ("age_dark", tx("Age of Dark")),
    ("age_tears", tx("Age of Tears")),
    ("age_moon", tx("Age of Moon")),
    ("age_chaos", tx("Age of Chaos")),
    ("age_wonders", tx("Age of Wonders")),
    ("age_ice", tx("Age of Ice")),
    ("age_ash", tx("Age of Ash")),
    ("age_despair", tx("Age of Despair")),
];

/// Traits the game's trait editor gives, in versions that save as 13 or older.
static TRAITS: &str = include_str!("ids/worldbox_traits.txt");
/// The last save version those trait ids belong to.
const TRAITS_UP_TO: i64 = 13;

/// The game writes a law only when it is off.
fn law_on(law: &Value) -> bool {
    law.get("boolVal").and_then(Value::as_bool).unwrap_or(true)
}

fn with_law(law: &Value, on: bool) -> Value {
    let mut law = law.clone();
    if let Some(m) = law.as_object_mut() {
        if on {
            m.shift_remove("boolVal");
        } else {
            m.insert("boolVal".into(), false.into());
        }
    }
    law
}

/// Checkboxes in columns; the one that was clicked. Each is its name, whether it is ticked and
/// whether that was changed.
pub(super) fn ticks(ui: &mut Ui, id: &str, rows: &[(String, bool, bool)]) -> Option<usize> {
    let mut hit = None;
    super::columns(ui, 260.0, rows.len(), |ui, i| {
        let (name, mut on, changed) = (&rows[i].0, rows[i].1, rows[i].2);
        let mut text = egui::RichText::new(name);
        if changed {
            note_edited(ui);
            text = text.color(crate::theme::fg(ui, crate::theme::MODIFIED));
        }
        if ui.push_id((id, i), |ui| ui.checkbox(&mut on, text)).inner.changed() {
            hit = Some(i);
        }
    });
    hit
}

fn laws(ui: &mut Ui, cx: &mut GameCtx) {
    const AT: &str = "/worldLaws/list";
    let Some(list) = cx.get(AT).and_then(Value::as_array) else { return };
    let old = |i: usize| cx.baseline.pointer(&format!("{AT}/{i}")).is_none_or(law_on);
    let found: Vec<(usize, &(&str, &str), bool, bool)> = list
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let id = l.get("name")?.as_str()?;
            let known = LAWS.iter().find(|n| n.0 == id)?;
            Some((i, known, law_on(l), law_on(l) != old(i)))
        })
        .collect();
    if found.is_empty() {
        return;
    }
    let mut change = None;
    panel(ui, tr("World laws"), |ui| {
        for (title, ages) in [("", false), (tr("Ages the world goes through"), true)] {
            let part: Vec<_> = found.iter().filter(|f| f.1 .0.starts_with("age_") == ages).collect();
            if part.is_empty() {
                continue;
            }
            if !title.is_empty() {
                ui.add_space(6.0);
                ui.strong(title); // i18n-ok: translated above
            }
            let rows: Vec<(String, bool, bool)> = part.iter().map(|f| (tr(f.1 .1).to_string(), f.2, f.3)).collect();
            if let Some(n) = ticks(ui, if ages { "wb_ages" } else { "wb_laws" }, &rows) {
                change = Some((part[n].0, !part[n].2));
            }
        }
    });
    if let Some((i, on)) = change {
        let p = format!("{AT}/{i}");
        if let Some(law) = cx.get(&p) {
            cx.set(&p, with_law(law, on));
        }
    }
}

fn villages(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(cities) = cx.get("/cities").and_then(Value::as_array) else { return };
    let with: Vec<(usize, String)> = cities
        .iter()
        .enumerate()
        .filter(|(_, c)| c.pointer("/storage/savedResources").and_then(Value::as_array).is_some_and(|r| !r.is_empty()))
        .map(|(i, c)| (i, c.get("name").and_then(Value::as_str).unwrap_or_default().to_string()))
        .collect();
    if with.is_empty() {
        return;
    }
    panel(ui, tr("Village storage"), |ui| {
        let at = if with.len() > 1 { super::name_tabs(ui, "wb_villages", &with.iter().map(|w| w.1.clone()).collect::<Vec<_>>()) } else { 0 };
        ui.strong(&with[at].1); // i18n-ok: a village's name
        let base = format!("/cities/{}/storage/savedResources", with[at].0);
        let goods: Vec<(String, String)> = cx
            .get(&base)
            .and_then(Value::as_array)
            .map(|l| l.iter().enumerate().filter_map(|(i, r)| Some((words(r.get("id")?.as_str()?), format!("{base}/{i}/amount")))).collect())
            .unwrap_or_default();
        super::row_columns(ui, 260.0, goods.len(), |ui, range, col| {
            egui::Grid::new(("wb_goods", at, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (name, p) in &goods[range] {
                    cx.label(ui, name, p);
                    cx.editor_named(ui, p, 90.0, name);
                    ui.end_row();
                }
            });
        });
    });
}

/// What to call the creature: its name, or its kind, with its number to tell namesakes apart.
fn creature(c: &Value) -> String {
    let text = |k: &str| c.get(k).and_then(Value::as_str).filter(|t| !t.is_empty());
    let name = text("name").map_or_else(|| words(text("asset_id").unwrap_or_default().trim_start_matches("unit_")), String::from);
    match c.get("id") {
        Some(Value::String(id)) => format!("{name} ({id})"),
        Some(Value::Number(id)) => format!("{name} ({id})"),
        _ => name,
    }
}

/// Every creature A to Z: what it is called and where it stands in the save.
#[derive(Default)]
struct Creatures {
    shown: Vec<String>,
    at: Vec<usize>,
}

impl Creatures {
    fn new(all: &[Value]) -> Creatures {
        let mut names: Vec<(String, usize)> = all.iter().enumerate().map(|(i, c)| (creature(c), i)).collect();
        names.sort_by_cached_key(|n| n.0.to_lowercase());
        let (shown, at) = names.into_iter().unzip();
        Creatures { shown, at }
    }
}

/// The creatures, listed again only when the save has changed: a map can hold thousands.
fn creatures(ui: &Ui, all: &[Value]) -> std::sync::Arc<Creatures> {
    type Kept = (u64, std::sync::Arc<Creatures>);
    let key = egui::Id::new("wb_creatures");
    let version: Option<u64> = ui.data(|d| d.get_temp(egui::Id::new(super::DATA_VERSION)));
    if let Some(k) = ui.data(|d| d.get_temp::<Kept>(key)).filter(|k| Some(k.0) == version) {
        return k.1;
    }
    let list = std::sync::Arc::new(Creatures::new(all));
    if let Some(v) = version {
        ui.data_mut(|d| d.insert_temp::<Kept>(key, (v, list.clone())));
    }
    list
}

fn traits(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(all) = cx.get("/actors_data").and_then(Value::as_array).filter(|a| !a.is_empty()) else { return };
    let known = cx.int("/saveVersion").is_some_and(|v| v <= TRAITS_UP_TO);
    let mut change = None;
    panel(ui, tr("Traits"), |ui| {
        let names = creatures(ui, all);
        let key = ui.make_persistent_id("wb_creature");
        let mut now = ui.data(|d| d.get_temp::<usize>(key)).filter(|&n| n < all.len()).unwrap_or(names.at[0]);
        ui.horizontal(|ui| {
            ui.label(tr("Creature"));
            if let Some(Value::String(pick)) = crate::widgets::choice_editor_named(ui, "wb_creature", &creature(&all[now]), &names.shown, 240f32.min(ui.available_width()), tr("Creature")) {
                if let Some(n) = names.shown.iter().position(|n| *n == pick) {
                    now = names.at[n];
                    ui.data_mut(|d| d.insert_temp(key, now));
                }
            }
        });
        let base = format!("/actors_data/{now}");
        let list = |v: Option<&Value>| -> Vec<String> { v.and_then(|v| v.get("traits")).and_then(Value::as_array).map(|t| t.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default() };
        let (has, had) = (list(Some(&all[now])), list(cx.baseline.pointer(&base)));
        // Newer versions know other traits: those of this creature can go, and come back.
        let mut ids: Vec<&str> = if known { TRAITS.split_whitespace().collect() } else { vec![] };
        for t in has.iter().chain(&had) {
            if !ids.contains(&t.as_str()) {
                ids.push(t);
            }
        }
        if ids.is_empty() {
            ui.weak(tr("This creature has no traits."));
            return;
        }
        let mut rows: Vec<(String, &str)> = ids.into_iter().map(|t| (words(t), t)).collect();
        rows.sort();
        let on = |l: &[String], t: &str| l.iter().any(|x| x == t);
        let shown: Vec<(String, bool, bool)> = rows.iter().map(|(n, t)| (n.clone(), on(&has, t), on(&has, t) != on(&had, t))).collect();
        ui.label(trf("Traits: {0}", &[&has.len()]));
        if let Some(n) = ticks(ui, "wb_traits", &shown) {
            let id = rows[n].1;
            let mut next = has.clone();
            if on(&has, id) {
                next.retain(|t| t != id);
            } else {
                next.push(id.to_string());
            }
            // Put back in the file's order when it is the same set again.
            if next.len() == had.len() && next.iter().all(|t| had.contains(t)) {
                next = had.clone();
            }
            let before = cx.baseline.pointer(&base);
            change = Some(if next.is_empty() && before.is_some_and(|b| b.get("traits").is_none()) {
                // As it was: no list at all.
                let mut c = all[now].clone();
                if let Some(m) = c.as_object_mut() {
                    m.shift_remove("traits");
                }
                (base, c)
            } else if all[now].get("traits").is_some() {
                (format!("{base}/traits"), json!(next))
            } else {
                let mut c = all[now].clone();
                if let Some(m) = c.as_object_mut() {
                    m.insert("traits".into(), json!(next));
                }
                (base, c)
            });
        }
    });
    if let Some((p, v)) = change {
        cx.set(&p, v);
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    laws(ui, cx);
    traits(ui, cx);
    villages(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_law_is_only_written_when_off() {
        let on = json!({"name": "world_law_erosion"});
        let off = with_law(&on, false);
        assert_eq!(off, json!({"name": "world_law_erosion", "boolVal": false}));
        assert!(law_on(&on) && !law_on(&off));
        assert_eq!(with_law(&off, true), on);
    }

    #[test]
    fn creatures_can_be_told_apart() {
        assert_eq!(creature(&json!({"name": "Eba", "id": "u_1"})), "Eba (u_1)");
        assert_eq!(creature(&json!({"asset_id": "sheep", "id": 7})), "Sheep (7)");
        let two = Creatures::new(&[json!({"name": "Eba", "id": "u_2"}), json!({"name": "Eba", "id": "u_1"})]);
        assert_eq!((two.shown, two.at), (vec!["Eba (u_1)".to_string(), "Eba (u_2)".to_string()], vec![1, 0]));
        assert_eq!(creature(&json!({"asset_id": "unit_human", "id": "u_1"})), "Human (u_1)");
    }
}
