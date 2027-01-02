//! Space games: Space Haven's storage, and the Space Center and crew of Kerbal Space Program.

use super::catalog::table;
use super::{grid_head, panel, GameCtx};
use crate::i18n::{tr, trf, tx};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::Value;
use std::collections::HashMap;

/// Space Haven's item names and how much each kind of storage holds.
#[derive(Default)]
struct Haven {
    items: HashMap<&'static str, &'static str>,
    boxes: HashMap<&'static str, i64>,
    /// (room module, place in the room) and the storage module standing there.
    rooms: HashMap<(&'static str, &'static str), &'static str>,
}

fn haven() -> &'static Haven {
    static H: std::sync::OnceLock<Haven> = std::sync::OnceLock::new();
    H.get_or_init(|| {
        let mut h = Haven::default();
        for f in table(include_str!("ids/space_haven.tsv")) {
            match f[..] {
                ["item", id, name] => drop(h.items.insert(id, name)),
                ["box", id, n] => drop(h.boxes.insert(id, n.parse().unwrap_or(0))),
                ["room", id, at, inner] => drop(h.rooms.insert((id, at), inner)),
                _ => {}
            }
        }
        h
    })
}

/// One storage of a ship.
#[derive(Debug, PartialEq)]
struct Store {
    path: String,
    /// What it holds at most, where that is known.
    most: Option<i64>,
}

/// An XML attribute as text.
fn attr(v: &Value, k: &str) -> Option<String> {
    match v.get(k)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The storages below `v`. `room` is the module they stand in and `spot` the place in it.
fn stores(v: &Value, p: &mut String, room: &str, spot: &str, out: &mut Vec<Store>) {
    let len = p.len();
    match v {
        Value::Object(m) => {
            let module = attr(v, "@m");
            let ind = attr(v, "@ind");
            // A place in a room has no module of its own: the room says what stands there.
            let room = module.as_deref().unwrap_or(room);
            let spot = if module.is_some() { "" } else { ind.as_deref().unwrap_or(spot) };
            for (k, v) in m {
                if k.starts_with('@') || !(v.is_object() || v.is_array()) {
                    continue;
                }
                p.push('/');
                p.push_str(k);
                if k == "feat" && v.get("@eatAllowed").is_some() && v.pointer("/inv/s").is_some() {
                    let h = haven();
                    let kind = h.rooms.get(&(room, spot)).copied().unwrap_or(if spot.is_empty() { room } else { "" });
                    out.push(Store { path: format!("{p}/inv/s"), most: h.boxes.get(kind).copied() });
                } else {
                    stores(v, p, room, spot, out);
                }
                p.truncate(len);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                p.push_str(&format!("/{i}"));
                stores(v, p, room, spot, out);
                p.truncate(len);
            }
        }
        _ => {}
    }
}

/// One record or a list of them, with where each is.
fn each<'a>(v: &'a Value, p: &str) -> Vec<(String, &'a Value)> {
    match v {
        Value::Array(a) => a.iter().enumerate().map(|(i, v)| (format!("{p}/{i}"), v)).collect(),
        v => vec![(p.to_string(), v)],
    }
}

/// Each ship's name and storages.
fn ships(cx: &GameCtx) -> Vec<(String, Vec<Store>)> {
    let mut found: Vec<(String, Vec<Store>)> = vec![];
    if let Some(ships) = cx.get("/game/ships/ship") {
        for (p, ship) in each(ships, "/game/ships/ship") {
            let mut list = vec![];
            stores(ship, &mut p.clone(), "", "", &mut list);
            if !list.is_empty() {
                found.push((attr(ship, "@sname").unwrap_or_default(), list));
            }
        }
    }
    found
}

pub fn space_haven(ui: &mut Ui, cx: &mut GameCtx) {
    // A ship is thousands of tiles: they are searched again only when the save has changed.
    type Found = (u64, std::sync::Arc<Vec<(String, Vec<Store>)>>);
    let key = egui::Id::new("sh_found");
    let version: Option<u64> = ui.data(|d| d.get_temp(egui::Id::new(super::DATA_VERSION)));
    let known = ui.data(|d| d.get_temp::<Found>(key)).filter(|f| Some(f.0) == version);
    let found = known.map_or_else(|| std::sync::Arc::new(ships(cx)), |f| f.1);
    if let Some(v) = version {
        ui.data_mut(|d| d.insert_temp::<Found>(key, (v, found.clone())));
    }
    if found.is_empty() {
        return;
    }
    panel(ui, tr("Storage"), |ui| {
        let ship = if found.len() > 1 { super::name_tabs(ui, "sh_ships", &found.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()) } else { 0 };
        // What stands in each storage: where the count is, the name, the count and how far it may go.
        let mut rows = vec![];
        for (n, s) in found[ship].1.iter().enumerate() {
            let Some(v) = cx.get(&s.path) else { continue };
            let goods = each(v, &s.path);
            let held = |v: &Value| attr(v, "@inStorage").and_then(|n| n.parse::<i64>().ok());
            // What is on its way in needs its room as well.
            let coming = |v: &Value| attr(v, "@onTheWayIn").and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
            let sum: i64 = goods.iter().map(|(_, v)| held(v).unwrap_or(0) + coming(v)).sum();
            for (p, v) in goods {
                let (Some(now), Some(id)) = (held(v), attr(v, "@elementaryId")) else { continue };
                let name = haven().items.get(id.as_str()).map_or_else(|| trf("Item {0}", &[&id]), |n| n.to_string());
                // Without a known size it can still be emptied, or put back.
                let was = cx.baseline.pointer(&format!("{p}/@inStorage")).and_then(|v| v.as_str().map_or_else(|| v.as_i64(), |s| s.parse().ok())).unwrap_or(now);
                let most = s.most.map_or(now.max(was), |m| (now + (m - sum).max(0)).max(now));
                rows.push((n, format!("{p}/@inStorage"), name, now, most));
            }
        }
        if rows.iter().any(|r| cx.modified(&r.1)) {
            super::note_edited(ui);
        }
        let q = super::simple::filter(ui, "sh_goods", rows.len());
        rows.retain(|r| q.is_empty() || r.2.to_lowercase().contains(&q));
        rows.sort_by(|a, b| super::simple::natural_cmp(&a.2, &b.2).then(a.0.cmp(&b.0)));
        egui::ScrollArea::both().show_list(ui, ("sh_goods_list", ship), 460.0, |ui| {
            super::row_columns(ui, 380.0, rows.len(), |ui, range, col| {
                egui::Grid::new(("sh_goods_grid", ship, col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Item"), tr("Count"), tr("Storage")] {
                        grid_head(ui, h);
                    }
                    ui.end_row();
                    for (n, p, name, now, most) in &rows[range] {
                        cx.label_as_is(ui, name, p);
                        let mut v = *now;
                        let r = ui.push_id(p, |ui| ui.add_enabled_ui(cx.can_edit(p), |ui| crate::number_input::drag(ui, crate::number_input::drag_value(&mut v).range(0..=*most).clamp_existing_to_range(false).speed(0.5))).inner).inner;
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{name}, {}", tr("Count"))));
                        if v != *now {
                            // Attributes keep the kind of value they had.
                            let text = cx.get(p).is_some_and(Value::is_string);
                            cx.set(p, if text { v.to_string().into() } else { v.into() });
                        }
                        ui.weak(format!("{}", n + 1)); // i18n-ok: a number
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("A count stops at the room left in that storage: 50 in a small one, 250 in a large one."));
    });
}

const CENTRE: &str = "/GAME/SCENARIO: ScenarioUpgradeableFacilities";
const ROSTER: &str = "/GAME/ROSTER";

/// The space centre's buildings, each with three levels the save writes as 0, 0.5 and 1.
static BUILDINGS: [(&str, &str); 9] = [
    ("Administration", tx("Administration building")),
    ("AstronautComplex", tx("Astronaut complex")),
    ("LaunchPad", tx("Launch pad")),
    ("MissionControl", tx("Mission control")),
    ("ResearchAndDevelopment", tx("Research and development")),
    ("Runway", tx("Runway")),
    ("SpaceplaneHangar", tx("Spaceplane hangar")),
    ("TrackingStation", tx("Tracking station")),
    ("VehicleAssemblyBuilding", tx("Vehicle assembly building")),
];

/// The experience each star takes.
const STARS: [i64; 5] = [2, 8, 16, 32, 64];

pub fn kerbal(ui: &mut Ui, cx: &mut GameCtx) {
    let level = |cx: &GameCtx, k: &str| {
        let p = format!("{CENTRE}/SpaceCenter~1{k}/lvl");
        let n = [0.0, 0.5, 1.0].iter().position(|l| cx.num(&p) == Some(*l))?;
        cx.can_edit(&p).then_some((p, n))
    };
    let set = |cx: &mut GameCtx, p: &str, n: usize| cx.set(p, [Value::from(0), Value::from(0.5), Value::from(1)][n.min(2)].clone());
    let found: Vec<(&str, String, usize)> = BUILDINGS.iter().filter_map(|(k, name)| level(cx, k).map(|(p, n)| (*name, p, n))).collect();
    if !found.is_empty() {
        panel(ui, tr("Space Center"), |ui| {
            let low = found.iter().any(|f| f.2 < 2);
            if super::quick_action(ui, tr("Upgrade all buildings"), tr("Raises every building to its third and last level."), low, tr("There is nothing left to change.")) {
                for (_, p, _) in found.iter().filter(|f| f.2 < 2) {
                    set(cx, p, 2);
                }
            }
            let broken: Vec<String> = cx
                .get("/GAME/SCENARIO: ScenarioDestructibles")
                .and_then(Value::as_object)
                .map(|m| m.iter().filter(|(_, v)| v["intact"] == Value::Bool(false)).map(|(k, _)| format!("/GAME/SCENARIO: ScenarioDestructibles/{}/intact", k.replace('~', "~0").replace('/', "~1"))).collect())
                .unwrap_or_default();
            if super::quick_action(ui, tr("Repair all buildings"), tr("Puts back up everything that was knocked down at the Space Center."), !broken.is_empty(), tr("There is nothing left to change.")) {
                for p in &broken {
                    cx.set(p, true.into());
                }
            }
            super::row_columns(ui, 360.0, found.len(), |ui, range, col| {
                egui::Grid::new(("ksp_centre", col)).num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (name, p, n) in &found[range] {
                        cx.label(ui, tr(name), p);
                        let all: Vec<String> = (1..=3).map(|n| trf("Level {0}", &[&n])).collect();
                        if let Some(Value::String(pick)) = choice_editor_named(ui, p, &all[*n], &all, 110.0, tr(name)) {
                            set(cx, p, all.iter().position(|a| *a == pick).unwrap_or(*n));
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
    let crew: Vec<(String, String)> = cx
        .get(ROSTER)
        .and_then(Value::as_object)
        .map(|m| m.iter().filter(|(_, v)| v["type"] == "Crew").map(|(k, v)| (format!("{ROSTER}/{}", k.replace('~', "~0").replace('/', "~1")), v["name"].as_str().unwrap_or(k).to_string())).collect())
        .unwrap_or_default();
    if crew.is_empty() {
        return;
    }
    panel(ui, tr("Crew"), |ui| {
        let rookies: Vec<String> = crew.iter().map(|(p, _)| format!("{p}/extraXP")).filter(|p| cx.can_edit(p) && cx.num(p).is_some_and(|n| n < STARS[4] as f64)).collect();
        if super::quick_action(ui, tr("Max crew skills"), tr("Gives every kerbal enough experience for five stars."), !rookies.is_empty(), tr("There is nothing left to change.")) {
            for p in &rookies {
                cx.set(p, STARS[4].into());
            }
        }
        let lost: Vec<String> = crew.iter().map(|(p, _)| p.clone()).filter(|p| cx.text(&format!("{p}/state")).is_some_and(|s| s == "Dead" || s == "Missing")).collect();
        if super::quick_action(ui, tr("Bring back lost kerbals"), tr("Kerbals who died or went missing wait at the astronaut complex again."), !lost.is_empty(), tr("There is nothing left to change.")) {
            for p in &lost {
                cx.set(&format!("{p}/state"), "Available".into());
                if cx.can_edit(&format!("{p}/ToD")) {
                    cx.set(&format!("{p}/ToD"), 0.into());
                }
            }
        }
        let q = super::simple::filter(ui, "ksp_crew", crew.len());
        egui::ScrollArea::both().show_list(ui, "ksp_crew_list", 420.0, |ui| {
            egui::Grid::new("ksp_crew_grid").num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in [tr("Name"), tr("Job"), tr("Extra experience"), tr("Courage (0 to 1)"), tr("Stupidity (0 to 1)"), tr("Badass")] {
                    grid_head(ui, h);
                }
                ui.end_row();
                for (p, name) in crew.iter().filter(|c| q.is_empty() || c.1.to_lowercase().contains(&q)) {
                    ui.label(name); // i18n-ok: a kerbal's name
                    let at = format!("{p}/trait");
                    let jobs = [("Pilot", tr("Pilot")), ("Engineer", tr("Engineer")), ("Scientist", tr("Scientist"))];
                    let now = cx.text(&at).unwrap_or_default();
                    let shown = jobs.iter().find(|j| j.0 == now).map_or(now.as_str(), |j| j.1);
                    let all: Vec<String> = jobs.iter().map(|j| j.1.to_string()).collect();
                    if let Some(Value::String(pick)) = choice_editor_named(ui, &at, shown, &all, 120.0, name) {
                        if let Some(j) = jobs.iter().find(|j| j.1 == pick) {
                            cx.set(&at, j.0.into());
                        }
                    }
                    for (k, w) in [("extraXP", 80.0), ("brave", 80.0), ("dumb", 80.0), ("badS", 60.0)] {
                        let p = format!("{p}/{k}");
                        if cx.get(&p).is_some() {
                            cx.editor_named(ui, &p, w, name);
                        } else {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Stars come at 2, 8, 16, 32 and 64 experience. Extra experience counts on top of what a kerbal earned in flight."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn storages_know_their_size() {
        let h = haven();
        assert!(h.items.len() > 100 && h.boxes["789"] == 250 && !h.rooms.is_empty());
        let ship = json!({"e": [
            {"@m": 632, "l": [{"@ind": 1}, {"@ind": 3, "feat": {"@eatAllowed": 1, "inv": {"s": []}}}]},
            {"@m": 5, "wm": {"upMi": {"@m": "82", "feat": {"@eatAllowed": 1, "inv": {"s": []}}}}},
            {"@m": 82, "l": {"@ind": 2, "feat": {"@eatAllowed": 1, "inv": {"s": []}}}},
            {"@m": 82, "feat": {"inv": {"s": []}}}
        ]});
        let mut out = vec![];
        stores(&ship, &mut String::new(), "", "", &mut out);
        assert_eq!(out.iter().map(|s| (s.path.as_str(), s.most)).collect::<Vec<_>>(), [("/e/0/l/1/feat/inv/s", Some(250)), ("/e/1/wm/upMi/feat/inv/s", Some(50)), ("/e/2/l/feat/inv/s", None)]);
    }
}
