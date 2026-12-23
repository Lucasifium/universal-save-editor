//! Workshop and shop games: Car Mechanic Simulator (cars, parts, upgrades), PC Building
//! Simulator (the PCs' parts), Tavern Master (staff points, barrels and crates).

use super::{grid_head, panel, GameCtx};
use crate::i18n::{tr, trf, tx};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::Value;

/// Calls `f` with every value under `v` that isn't a list or an object, and where it is.
fn walk(v: &Value, p: &mut String, f: &mut impl FnMut(&str, &Value)) {
    let len = p.len();
    let mut step = |k: &str, v: &Value, p: &mut String| {
        p.push('/');
        p.push_str(&k.replace('~', "~0").replace('/', "~1"));
        walk(v, p, f);
        p.truncate(len);
    };
    match v {
        Value::Object(m) => m.iter().for_each(|(k, v)| step(k, v, p)),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| step(&i.to_string(), v, p)),
        _ => f(p, v),
    }
}

/// Sets what `new` returns for the values under `base`; `new` gets the path after `base`.
fn change(cx: &mut GameCtx, base: &str, new: impl Fn(&str, &Value) -> Option<Value>) {
    let Some(at) = cx.get(base) else { return };
    let mut todo = vec![];
    walk(at, &mut base.to_string(), &mut |p, v| {
        if let Some(n) = new(&p[base.len()..], v) {
            todo.push((p.to_string(), n));
        }
    });
    for (p, v) in todo {
        if cx.can_edit(&p) {
            cx.set(&p, v);
        }
    }
}

/// The value a mended car part has, for the fields that wear.
fn mended(p: &str, v: &Value) -> Option<Value> {
    let below = v.as_f64().is_some_and(|n| n < 1.0);
    let path: Vec<&str> = p.split('/').collect();
    let has = |k: &str| path.contains(&k);
    match path.last()?.trim_start_matches(|c: char| c.is_ascii_digit()) {
        // A mounted part has a list of conditions, one for each bolt; so are its stuck bolts.
        "Condition" if below => Some(1.0.into()),
        "" if has("MountObjectData") && has("Condition") && below => Some(1.0.into()),
        "" if has("IsStuck") && v == &Value::Bool(true) => Some(false.into()),
        // An electric car has no oil at all.
        "Level" if has("FluidsData") && below && v.as_f64() != Some(0.0) => Some(1.0.into()),
        "Dust" if v.as_f64().is_some_and(|n| n > 0.0) => Some(0.0.into()),
        _ => None,
    }
}

/// "car_emdenjager" → "Emdenjager".
fn car_name(id: &str) -> String {
    super::words(id.strip_prefix("car_").unwrap_or(id))
}

pub fn cars_2021(ui: &mut Ui, cx: &mut GameCtx) {
    let mut cars = vec![];
    for (list, place) in [("/carsInGarage", tr("Garage")), ("/carsOnParking", tr("Parking"))] {
        for (i, c) in cx.get(list).and_then(Value::as_array).into_iter().flatten().enumerate() {
            if let Some(id) = c["carToLoad"].as_str().filter(|id| !id.is_empty()) {
                cars.push((format!("{list}/{i}"), car_name(id), place, c["customerCar"] == true));
            }
        }
    }
    if !cars.is_empty() {
        panel(ui, tr("Cars"), |ui| {
            egui::ScrollArea::both().show_list(ui, "cms_cars", 420.0, |ui| {
                egui::Grid::new("cms_cars_grid").num_columns(6).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                    for head in [tr("Car"), tr("Place"), tr("Mileage"), tr("Number plate (front)"), tr("Number plate (rear)"), ""] {
                        grid_head(ui, head);
                    }
                    ui.end_row();
                    for (p, name, place, customer) in &cars {
                        let text = if *customer { trf("{0} (customer's)", &[name]) } else { name.clone() };
                        ui.label(text); // i18n-ok: built from translated text above
                        ui.label(*place); // i18n-ok: translated where the list is made
                        cx.editor_named(ui, &format!("{p}/CarInfoData/Mileage"), 100.0, name);
                        cx.editor_named(ui, &format!("{p}/LicensePlatesData/LicensePlateNumberFront"), 110.0, name);
                        cx.editor_named(ui, &format!("{p}/LicensePlatesData/LicensePlateNumberRear"), 110.0, name);
                        let r = ui.push_id(p, |ui| ui.button(tr("Repair")).on_hover_text(tr("Every part and panel goes to 100%, stuck bolts come loose and the fluids are fresh and full."))).inner;
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}, {name}", tr("Repair"))));
                        if r.clicked() {
                            change(cx, p, mended);
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
    if cx.get("/inventoryData/items").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) && super::quick_button(ui, tr("Repair everything"), tr("Every part in your inventory goes to 100%.")) {
        change(cx, "/inventoryData/items", mended);
    }
    let points = |cx: &GameCtx| levels(cx, "/upgradeForPointsData", "/element");
    let money = |cx: &GameCtx| levels(cx, "/upgradeForMoneyData", "/element");
    upgrades(ui, cx, tr("Skills"), points(cx));
    upgrades(ui, cx, tr("Garage upgrades"), money(cx));
}

/// Plain names for the upgrades whose id says too little.
const UPGRADES: [(&str, &str); 13] = [
    ("fix", tx("Better repair chance")),
    ("fast_partremove", tx("Faster part removal")),
    ("fast_mount", tx("Faster bolts")),
    ("fast_movement", tx("Faster walking")),
    ("fast_examine", tx("Faster examining")),
    ("path_test", tx("Test path")),
    ("unlock_obd", tx("OBD scanner")),
    ("unlock_fuel", tx("Fuel pressure tester")),
    ("unlock_electronic", tx("Electronic multimeter")),
    ("unlock_cylinder", tx("Compression tester")),
    ("unlock_tires", tx("Tyre tread gauge")),
    ("unlock_tablet", tx("Tablet")),
    ("lifter", tx("Car lifts")),
];

/// Each upgrade of a set with where its steps are, one after the other.
fn levels(cx: &GameCtx, base: &str, inner: &str) -> Vec<(String, Vec<String>)> {
    let ids = cx.get(&format!("{base}/id")).and_then(Value::as_array).cloned().unwrap_or_default();
    ids.iter()
        .enumerate()
        .filter_map(|(i, id)| {
            let id = id.as_str()?;
            let p = format!("{base}/unlocked/{i}{inner}");
            let n = cx.get(&p)?.as_array().filter(|a| a.iter().all(Value::is_boolean))?.len();
            let name = UPGRADES.iter().find(|(k, _)| *k == id).map_or_else(|| super::words(id), |(_, n)| tr(n).to_string());
            (n > 0).then(|| (name, (0..n).map(|k| format!("{p}/{k}")).collect()))
        })
        .collect()
}

fn upgrades(ui: &mut Ui, cx: &mut GameCtx, title: &str, mut list: Vec<(String, Vec<String>)>) {
    if list.is_empty() {
        return;
    }
    list.sort();
    panel(ui, title, |ui| {
        super::row_columns(ui, 340.0, list.len(), |ui, range, col| {
            egui::Grid::new((title, "upgrades", col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (name, steps) in &list[range] {
                    let on = steps.iter().filter(|p| cx.flag(p)).count();
                    ui.label(name); // i18n-ok: translated where the list is made
                    let set = |cx: &mut GameCtx, n: usize| {
                        for (i, p) in steps.iter().enumerate() {
                            if cx.flag(p) != (i < n) {
                                cx.set(p, (i < n).into());
                            }
                        }
                    };
                    if steps.len() == 1 {
                        let mut b = on == 1;
                        let r = ui.push_id(&steps[0], |ui| ui.checkbox(&mut b, tr("Unlocked"))).inner;
                        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on == 1, name));
                        if r.changed() {
                            set(cx, usize::from(b));
                        }
                    } else {
                        let all: Vec<String> = (0..=steps.len()).map(|n| trf("{0} of {1}", &[&n, &steps.len()])).collect();
                        if let Some(Value::String(pick)) = choice_editor_named(ui, &steps[0], &all[on], &all, 110.0, name) {
                            set(cx, all.iter().position(|a| *a == pick).unwrap_or(on));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
}

/// upgrades.dat of Car Mechanic Simulator 2018.
pub fn cars_2018(ui: &mut Ui, cx: &mut GameCtx) {
    let list = levels(cx, "", "");
    upgrades(ui, cx, tr("Upgrades"), list);
}

pub fn pc_building(ui: &mut Ui, cx: &mut GameCtx) {
    // A customer's PC names its job; what is broken there is the job itself.
    let mut parts = vec![];
    for own in ["/1/computersInStorage", "/1/computersOnBenches", "/2/m_inventory"] {
        if let Some(at) = cx.get(own) {
            find_parts(at, &mut own.to_string(), &mut parts);
        }
    }
    let worn = |p: &String| cx.flag(&format!("{p}/m_broken")) || cx.num(&format!("{p}/m_filth")).is_some_and(|n| n > 0.0);
    parts.retain(worn);
    if super::quick_action(ui, tr("Clean and fix every part"), tr("Every part in your PCs and your inventory works again and is free of dust. Customers' broken parts are left for the job."), !parts.is_empty(), tr("There is nothing left to change.")) {
        for p in parts {
            for (key, mended) in [("m_broken", Value::Bool(false)), ("m_filth", 0.0.into())] {
                let p = format!("{p}/{key}");
                if cx.can_edit(&p) && cx.get(&p).is_some_and(|v| *v != mended) {
                    cx.set(&p, mended);
                }
            }
        }
    }
}

/// Every part that belongs to no job.
fn find_parts(v: &Value, p: &mut String, out: &mut Vec<String>) {
    let len = p.len();
    match v {
        Value::Object(m) if m.contains_key("m_partId") => {
            if m.get("m_jobId").and_then(Value::as_i64).unwrap_or(0) == 0 {
                out.push(p.clone());
            }
        }
        Value::Object(m) if m.get("m_status").and_then(|s| s["jobID"].as_i64()).unwrap_or(0) != 0 => {}
        Value::Object(m) => {
            for (k, v) in m {
                p.push('/');
                p.push_str(&k.replace('~', "~0").replace('/', "~1"));
                find_parts(v, p, out);
                p.truncate(len);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                p.push_str(&format!("/{i}"));
                find_parts(v, p, out);
                p.truncate(len);
            }
        }
        _ => {}
    }
}

/// House Flipper's skills with their perks, each of which has three steps.
const PERKS: [(&str, &str, [(&str, &str); 3]); 8] = [
    (tx("Cleaning"), "cleaning", [(tx("Mother-in-law's eye"), "eyeOfTheMotherInLaw"), (tx("Fast hands"), "fastHands"), (tx("Long reach"), "longDistance")]),
    (tx("Demolition"), "demolition", [(tx("Tempo"), "tempo"), (tx("Muscle"), "muscle"), (tx("Bigger hammer"), "biggerHammer")]),
    (tx("Painting"), "painting", [(tx("Painting base"), "paintingBase"), (tx("Fast hands"), "fastHands"), (tx("Paint more"), "paintMore")]),
    (tx("Building"), "building", [(tx("Bricklayer"), "bricklayer"), (tx("Mason"), "mason"), (tx("Fixer"), "fixer")]),
    (tx("Design"), "design", [(tx("Designer"), "designer"), (tx("Strong back"), "strongMan"), (tx("Shop"), "shop")]),
    (tx("Negotiation"), "negotiation", [(tx("Haggling"), "negotiatePrice"), (tx("Faster orders"), "fasterOrder"), (tx("Higher payment"), "higherPayment")]),
    (tx("Handyman"), "handyman", [(tx("Fitter"), "fitter"), (tx("Plasterer"), "plasterer"), (tx("Tiler"), "tiler")]),
    (tx("Gardening"), "gardener", [(tx("Quick"), "quick"), (tx("Equipped"), "equipped"), (tx("Good sense"), "sense")]),
];

pub fn house_flipper(ui: &mut Ui, cx: &mut GameCtx) {
    let skills: Vec<_> = PERKS.iter().filter(|(_, k, _)| cx.get(&format!("/skills/{k}")).is_some()).collect();
    if skills.is_empty() {
        return;
    }
    panel(ui, tr("Perks"), |ui| {
        super::columns(ui, 300.0, skills.len(), |ui, i| {
            let (title, key, perks) = skills[i];
            ui.label(egui::RichText::new(tr(title)).strong());
            egui::Grid::new(("hf_perks", key)).num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                for (name, perk) in perks {
                    let p = format!("/skills/{key}/{perk}");
                    let Some(now) = cx.int(&p) else { continue };
                    cx.label(ui, tr(name), &p);
                    let all: Vec<String> = (0..=3).map(|n| trf("{0} of {1}", &[&n, &3])).collect();
                    let shown = all.get(now as usize).cloned().unwrap_or_else(|| now.to_string());
                    if let Some(Value::String(pick)) = choice_editor_named(ui, &p, &shown, &all, 110.0, tr(name)) {
                        if let Some(n) = all.iter().position(|a| *a == pick) {
                            cx.set(&p, n.into());
                        }
                    }
                    ui.end_row();
                }
                cx.grid_row(ui, tr("Unused perk points"), &format!("/skills/{key}/numberOfPerksAvailable"), 90.0);
            });
            ui.add_space(8.0);
        });
        let low: Vec<String> = skills.iter().flat_map(|(_, k, perks)| perks.iter().map(move |(_, p)| format!("/skills/{k}/{p}"))).filter(|p| cx.int(p).is_some_and(|n| n < 3)).collect();
        if super::quick_action(ui, tr("Max every perk"), tr("Raises every perk to its third and last step."), !low.is_empty(), tr("There is nothing left to change.")) {
            for p in low {
                cx.set(&p, 3.into());
            }
        }
    });
}

/// The base game's tavern and the two seasonal ones each have their own staff and stores.
static TAVERNS: [&str; 3] = ["Base", "Winter", "Beach"];

pub fn tavern_master(ui: &mut Ui, cx: &mut GameCtx) {
    let mut stores = vec![];
    let mut points = vec![];
    for t in TAVERNS {
        for (list, inner, now, most) in [("DrinksModel", "DrinkInfos", "Amount", "Capacity"), ("FoodsModel", "Ingredients", "Amount", "Max")] {
            let base = format!("/{list}{t}/{}", if inner == "DrinkInfos" { "BarInfos" } else { "CrateInfos" });
            for (i, b) in cx.get(&base).and_then(Value::as_array).into_iter().flatten().enumerate() {
                for (k, d) in b[inner].as_array().into_iter().flatten().enumerate() {
                    if let (Some(n), Some(m)) = (d[now].as_i64(), d[most].as_i64()) {
                        if n < m {
                            stores.push((format!("{base}/{i}/{inner}/{k}/{now}"), m));
                        }
                    }
                }
            }
        }
        let base = format!("/StaffModel{t}/StaffInfos");
        for (i, s) in cx.get(&base).and_then(Value::as_array).into_iter().flatten().enumerate() {
            for (k, d) in s["Stats"].as_array().into_iter().flatten().enumerate() {
                if let (Some(n), Some(m)) = (d["Points"].as_i64(), d["MaxPoints"].as_i64()) {
                    if n < m {
                        points.push((format!("{base}/{i}/Stats/{k}/Points"), m));
                    }
                }
            }
            if s["Mood"].as_i64().is_some_and(|m| m < 100) {
                points.push((format!("{base}/{i}/Mood"), 100));
            }
        }
    }
    if super::quick_action(ui, tr("Fill every barrel and crate"), tr("Fills each barrel and crate you own to what it holds."), !stores.is_empty(), tr("There is nothing left to change.")) {
        for (p, m) in stores {
            cx.set(&p, m.into());
        }
    }
    if super::quick_action(ui, tr("Train the whole staff"), tr("Raises every skill to that person's own limit, and their mood to 100."), !points.is_empty(), tr("There is nothing left to change.")) {
        for (p, m) in points {
            cx.set(&p, m.into());
        }
    }
}

/// Thief Simulator: skills in levels, and what is known about the houses.
pub fn thief_simulator(ui: &mut Ui, cx: &mut GameCtx) {
    let mut skills: Vec<(String, Vec<String>)> = vec![];
    for (i, s) in cx.get("/savedSkills").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let (Some(id), true) = (s["id"].as_str(), s["isBought"].is_boolean()) else { continue };
        let name = super::words(id.split(" lvl").next().unwrap_or(id));
        let p = format!("/savedSkills/{i}/isBought");
        match skills.iter_mut().find(|s| s.0 == name) {
            Some(s) => s.1.push(p),
            None => skills.push((name, vec![p])),
        }
    }
    let left: Vec<String> = skills.iter().flat_map(|s| &s.1).filter(|p| !cx.flag(p)).cloned().collect();
    if super::quick_action(ui, tr("Learn every skill"), tr("Unlocks every level of every skill without spending skill points."), !left.is_empty(), tr("There is nothing left to change.")) {
        for p in left {
            cx.set(&p, true.into());
        }
    }
    upgrades(ui, cx, tr("Skills"), skills);
    let mut secrets = vec![];
    for (i, h) in cx.get("/savedHouseHints").and_then(Value::as_array).into_iter().flatten().enumerate() {
        if h["isKnown"] == Value::Bool(false) {
            secrets.push(format!("/savedHouseHints/{i}/isKnown"));
        }
    }
    for (i, h) in cx.get("/savedHouses").and_then(Value::as_array).into_iter().flatten().enumerate() {
        for k in ["firstRoutineSectionKnown", "secondRoutineSectionKnown", "thirdRoutineSectionKnown", "fourthRoutineSectionKnown"] {
            if h[k] == Value::Bool(false) {
                secrets.push(format!("/savedHouses/{i}/{k}"));
            }
        }
    }
    if super::quick_action(ui, tr("Learn everything about the houses"), tr("Fills in the tips and the daily routines of every house, as if you had bought or watched them all."), !secrets.is_empty(), tr("There is nothing left to change.")) {
        for p in secrets {
            cx.set(&p, true.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_repair_leaves_nothing_worn() {
        for (p, v, want) in [
            ("/PartData/3/Condition", json!(0.4), Some(json!(1.0))),
            ("/PartData/3/Condition", json!(1.0), None),
            ("/PartData/3/MountObjectData/Condition/0", json!(0.1), Some(json!(1.0))),
            ("/PartData/3/MountObjectData/IsStuck/0", json!(true), Some(json!(false))),
            ("/FluidsData/Brake/0/Level", json!(0.8), Some(json!(1.0))),
            ("/FluidsData/Oil/Level", json!(0.0), None),
            ("/PartData/3/PaintData/metal", json!(0.0), None),
            ("/BodyPartsData/2/Dent", json!(0.0), None),
        ] {
            assert_eq!(mended(p, &v), want, "{p}");
        }
    }

    #[test]
    fn a_customers_parts_are_left_alone() {
        let v = json!({"m_cash": 1, "a": [{"m_status": {"jobID": 7}, "cpuID": {"m_partId": "CPU", "m_jobId": 0}}, {"m_status": {"jobID": 0}, "cpuID": {"m_partId": "CPU", "m_jobId": 0}, "ram": [{"m_partId": "RAM", "m_jobId": 4}, null]}]});
        let mut out = vec![];
        find_parts(&v, &mut "/0".into(), &mut out);
        assert_eq!(out, ["/0/a/1/cpuID"]);
    }
}
