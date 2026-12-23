//! My Summer Car: the Satsuma's fluids, wear, tuning and bolts, the other vehicles and the keys.

use super::tick_groups::{self, Group, Tick};
use super::{panel, quick_action, row_columns, GameCtx};
use crate::fmt::es2::TIGHT;
use crate::fmt::my_summer_car_names::{BOLTED, CORNER, INSTALLED, KEYS, VEHICLES};
use crate::i18n::{tr, trf, tx};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox as _;
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;

const FLUID: Color32 = Color32::from_rgb(70, 140, 210);
const WEAR: Color32 = Color32::from_rgb(110, 170, 90);

/// cap: what each tank holds when full, in the game's own units.
const FLUIDS: [(&str, &str, f64); 7] = [
    (tx("Fuel tank"), "/fuel tank(Clone)FuelLevel", 36.0),
    (tx("Engine oil"), "/oilpan(Clone)OilLevel", 3.0),
    (tx("Coolant, stock radiator"), "/radiator(xxxxx)Water", 5.4),
    (tx("Coolant, racing radiator"), "/racing radiator(Clone)Water", 7.0),
    (tx("Brake fluid, front"), "/brake master cylinder(xxxxx)FluidLevelF", 1.0),
    (tx("Brake fluid, rear"), "/brake master cylinder(xxxxx)FluidLevelR", 1.0),
    (tx("Clutch fluid"), "/clutch master cylinder(xxxxx)FluidLevel", 0.5),
];
const DIRTY_OIL: &str = "/oilpan(Clone)OilContamination";

/// cap: a new part is at 100.
const NEW: f64 = 100.0;
const PARTS: [(&'static str, u8, &str); 13] = [
    (tx("Alternator"), 0, "/WearAlternator"),
    (tx("Clutch"), 0, "/WearClutch"),
    (tx("Crankshaft"), 0, "/WearCrankshaftStock"),
    (tx("Fuel pump"), 0, "/WearFuelpump"),
    (tx("Gearbox"), 0, "/WearGearbox"),
    (tx("Head gasket"), 0, "/WearHeadgasket"),
    (tx("Piston {0}"), 1, "/WearPiston1Stock"),
    (tx("Piston {0}"), 2, "/WearPiston2Stock"),
    (tx("Piston {0}"), 3, "/WearPiston3Stock"),
    (tx("Piston {0}"), 4, "/WearPiston4Stock"),
    (tx("Rocker shaft"), 0, "/WearRockershaft"),
    (tx("Starter"), 0, "/WearStarter"),
    (tx("Water pump"), 0, "/WearWaterpump"),
];

const CORNERS: [(&str, &str); 4] = [("FL", tx("Tire, front left")), ("FR", tx("Tire, front right")), ("RL", tx("Tire, rear left")), ("RR", tx("Tire, rear right"))];

/// Name, the number in it when there are several, and the pointer.
const TUNING: [(&'static str, u8, &str); 20] = [
    (tx("Spark timing"), 0, "/distributor(Clone)SparkAngle"),
    (tx("Fan belt tightness"), 0, "/AlternatorRotation"),
    (tx("Camshaft gear angle"), 0, "/camshaft gear(Clone)Angle"),
    (tx("Stock carburetor"), 0, "/carburator(Clone)IdleAdjust"),
    (tx("Twin carburetors"), 0, "/twin carburators(Clone)IdleAdjust"),
    (tx("Racing carburetor {0}"), 1, "/racing carburators(Clone)Adjust1"),
    (tx("Racing carburetor {0}"), 2, "/racing carburators(Clone)Adjust2"),
    (tx("Racing carburetor {0}"), 3, "/racing carburators(Clone)Adjust3"),
    (tx("Racing carburetor {0}"), 4, "/racing carburators(Clone)Adjust4"),
    (tx("Intake valve {0}"), 1, "/rocker shaft(Clone)Cyl1Intake"),
    (tx("Intake valve {0}"), 2, "/rocker shaft(Clone)Cyl2Intake"),
    (tx("Intake valve {0}"), 3, "/rocker shaft(Clone)Cyl3Intake"),
    (tx("Intake valve {0}"), 4, "/rocker shaft(Clone)Cyl4Intake"),
    (tx("Exhaust valve {0}"), 1, "/rocker shaft(Clone)Cyl1Exhaust"),
    (tx("Exhaust valve {0}"), 2, "/rocker shaft(Clone)Cyl2Exhaust"),
    (tx("Exhaust valve {0}"), 3, "/rocker shaft(Clone)Cyl3Exhaust"),
    (tx("Exhaust valve {0}"), 4, "/rocker shaft(Clone)Cyl4Exhaust"),
    (tx("Wheel alignment, left"), 0, "/steering rod fl(xxxxx)Alignment"),
    (tx("Wheel alignment, right"), 0, "/steering rod fr(xxxxx)Alignment"),
    (tx("Final gear ratio"), 0, "/GearboxFinalGearRatio"),
];

/// Settings a well tuned engine has; the twin and racing ones only matter when fitted.
const TUNED: [(&str, f64); 19] = [
    ("/distributor(Clone)SparkAngle", 14.5),
    ("/AlternatorRotation", 7.0),
    ("/camshaft gear(Clone)Angle", 0.0),
    ("/carburator(Clone)IdleAdjust", 14.7),
    ("/twin carburators(Clone)IdleAdjust", 14.7),
    ("/racing carburators(Clone)Adjust1", 14.9),
    ("/racing carburators(Clone)Adjust2", 14.9),
    ("/racing carburators(Clone)Adjust3", 14.9),
    ("/racing carburators(Clone)Adjust4", 14.9),
    ("/rocker shaft(Clone)Cyl1Intake", 8.0),
    ("/rocker shaft(Clone)Cyl2Intake", 8.0),
    ("/rocker shaft(Clone)Cyl3Intake", 8.0),
    ("/rocker shaft(Clone)Cyl4Intake", 8.0),
    ("/rocker shaft(Clone)Cyl1Exhaust", 7.0),
    ("/rocker shaft(Clone)Cyl2Exhaust", 7.0),
    ("/rocker shaft(Clone)Cyl3Exhaust", 7.0),
    ("/rocker shaft(Clone)Cyl4Exhaust", 7.0),
    ("/steering rod fl(xxxxx)Alignment", 0.0),
    ("/steering rod fr(xxxxx)Alignment", 0.0),
];

/// These hang on pins or are not part of the car; their bolts are left alone.
const NOT_BOLTED: [&str; 2] = ["fiberglasshood", "motorhoist"];
/// One bolt of these isn't counted in the part's tightness (the drain plug, the belt adjuster).
const ONE_UNCOUNTED: [&str; 2] = ["oilpan", "alternator"];

/// A name with its number, when it has one.
fn numbered(name: &'static str, n: u8) -> String {
    if n == 0 {
        tr(name).to_string()
    } else {
        trf(name, &[&n])
    }
}

struct Part {
    /// The part's name in the file, such as `Fender_Left`.
    key: String,
    tight: usize,
    bolts: usize,
}

fn plain(name: &str) -> String {
    let name = name.split('(').next().unwrap_or(name);
    name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase()
}

/// The parts on the car that aren't fully tightened. A part that lies in the garage has all its
/// bolts at 0 and is left out.
fn loose(root: &Value) -> Vec<Part> {
    let Some(all) = root.as_object() else { return vec![] };
    let fitted: std::collections::HashMap<String, bool> = all.iter().filter_map(|(k, v)| Some((plain(k.strip_suffix(INSTALLED)?), v.as_bool()?))).collect();
    let mut out: Vec<Part> = all
        .iter()
        .filter_map(|(k, v)| {
            let key = k.strip_suffix("Bolts")?;
            let bolts = v.as_array()?;
            let name = plain(key);
            let tight = bolts.iter().filter(|b| b.as_i64() == Some(TIGHT)).count();
            let started = bolts.iter().any(|b| b.as_i64() != Some(0));
            let on_car = fitted.get(&name).copied().unwrap_or(started);
            (on_car && tight < bolts.len() && !NOT_BOLTED.contains(&name.as_str()) && root.get(format!("{key}Tightness")).is_some_and(Value::is_number)).then(|| Part {
                key: key.to_string(),
                tight,
                bolts: bolts.len(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

fn tighten(cx: &mut GameCtx, parts: &[Part]) {
    for p in parts {
        let key = pointer_escape(&p.key);
        for i in 0..p.bolts {
            cx.set(&format!("/{key}Bolts/{i}"), Value::from(TIGHT));
        }
        let counted = p.bolts - usize::from(ONE_UNCOUNTED.contains(&plain(&p.key).as_str()));
        cx.set(&format!("/{key}Tightness"), Value::from(counted as i64 * TIGHT));
        // The switch the game keeps beside the part itself.
        let bolted = cx.root.as_object().and_then(|r| r.keys().find(|k| k.strip_suffix(BOLTED).is_some_and(|b| plain(b) == plain(&p.key))).cloned());
        if let Some(k) = bolted {
            cx.set(&format!("/{}", pointer_escape(&k)), Value::Bool(true));
        }
    }
}

/// The wear of the tires on the car: name and pointer.
fn tires(root: &Value) -> Vec<(&'static str, String)> {
    let Some(all) = root.as_object() else { return vec![] };
    CORNERS
        .iter()
        .filter_map(|(at, name)| {
            let wheel = all.iter().find_map(|(k, v)| (v.as_str() == Some(at)).then(|| k.strip_suffix(CORNER)).flatten())?;
            root.get(format!("{wheel}TireWear")).map(|_| (*name, format!("/{}TireWear", pointer_escape(wheel))))
        })
        .collect()
}

/// Sets each value that the save has and that isn't there yet; says whether there is one.
fn button(ui: &Ui, cx: &mut GameCtx, label: &str, tip: &str, to: &[(&str, f64)]) {
    let open: Vec<(&str, f64)> = to.iter().copied().filter(|(p, n)| cx.num(p).is_some_and(|v| (v - n).abs() > 1e-4)).collect();
    if quick_action(ui, label, tip, !open.is_empty(), tr("There is nothing left to change.")) {
        for (p, n) in open {
            cx.set(p, Value::from(n));
        }
    }
}

fn bars(ui: &mut Ui, cx: &mut GameCtx, rows: &[(&str, &str, f64)], color: Color32) {
    let rows: Vec<_> = rows.iter().filter(|r| cx.num(r.1).is_some()).collect();
    row_columns(ui, 400.0, rows.len(), |ui, range, _| {
        for (name, p, max) in &rows[range] {
            // cap: table: FLUIDS (the parts' caps are in NEW)
            cx.capped_attribute(ui, name, p, *max, color);
        }
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let root = cx.root;
    panel(ui, tr("Fluids"), |ui| {
        let mut full: Vec<(&str, f64)> = FLUIDS.iter().map(|f| (f.1, f.2)).collect();
        full.push((DIRTY_OIL, 0.0));
        button(ui, cx, tr("Fill the Satsuma's fluids"), tr("Fills the fuel, coolant, brake and clutch fluid, and the oil with fresh oil."), &full);
        bars(ui, cx, &FLUIDS, FLUID);
        cx.open_attributes(ui, &[(tx("Dirt in the oil"), DIRTY_OIL)]);
    });
    panel(ui, tr("Wear"), |ui| {
        let tires = tires(root);
        let parts: Vec<String> = PARTS.iter().map(|p| numbered(p.0, p.1)).collect();
        let rows: Vec<(&str, &str, f64)> = PARTS.iter().zip(&parts).map(|(p, name)| (name.as_str(), p.2, NEW)).chain(tires.iter().map(|t| (t.0, t.1.as_str(), NEW))).collect();
        let new: Vec<(&str, f64)> = rows.iter().map(|r| (r.1, r.2)).collect();
        button(ui, cx, tr("Renew worn parts"), tr("Sets the engine parts and the tires on the car back to 100."), &new);
        ui.weak(tr("A new part is at 100."));
        bars(ui, cx, &rows, WEAR);
    });
    panel(ui, tr("Tuning"), |ui| {
        button(ui, cx, tr("Tune the engine"), tr("Sets the valves, carburetors, timing, belt and wheel alignment to good values. The gear ratio stays."), &TUNED);
        let rows: Vec<(String, &str)> = TUNING.iter().map(|t| (numbered(t.0, t.1), t.2)).collect();
        cx.open_attributes(ui, &rows);
    });
    let parts = loose(root);
    if quick_action(ui, tr("Tighten every bolt"), tr("Tightens the bolts of every part that is on the car."), !parts.is_empty(), tr("There is nothing left to change.")) {
        tighten(cx, &parts);
    }
    if !parts.is_empty() {
        panel(ui, tr("Loose bolts"), |ui| {
            egui::ScrollArea::vertical().show_list(ui, "msc_bolts", 420.0, |ui| {
                row_columns(ui, 300.0, parts.len(), |ui, range, _| {
                    for p in &parts[range] {
                        ui.horizontal(|ui| {
                            ui.label(p.key.replace('_', " ")); // i18n-ok: the game's own name
                            ui.weak(trf("{0} of {1} tight", &[&p.tight, &p.bolts]));
                        });
                    }
                });
            });
        });
    }
    panel(ui, tr("Fuel and distance"), |ui| {
        let mut rows: Vec<(String, &str)> = vec![];
        for (name, fuel, distance) in VEHICLES {
            rows.push((trf("{0}: fuel", &[&name]), fuel));
            rows.push((trf("{0}: distance", &[&name]), distance));
        }
        rows.push((tr("Boat").to_string(), "/BoatFuelLevel"));
        rows.push((tr("Diesel can").to_string(), "/JerryCanDieselLevel"));
        rows.retain(|r| !r.1.is_empty());
        cx.open_attributes(ui, &rows);
    });
    let keys: Vec<_> = KEYS.iter().filter(|k| cx.int(k.1).is_some()).collect();
    if !keys.is_empty() {
        panel(ui, tr("Keys"), |ui| {
            let ticks = keys.iter().map(|(name, p)| Tick { name: tr(name).to_string(), on: cx.int(p) != Some(0), changed: cx.modified(p), can_edit: cx.can_edit(p) }).collect();
            if let Some((_, i)) = tick_groups::show(ui, "msc_keys", &[Group { title: String::new(), ticks }]) {
                let p = keys[i].1;
                cx.set(p, Value::from(i64::from(cx.int(p) == Some(0))));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_fitted_parts_count_as_loose() {
        let root = json!({
            "Fender_LeftBolts": [8, 0], "Fender_LeftTightness": 8.0, "fender left(Clone)Installed": true,
            "GrilleBolts": [0, 0], "GrilleTightness": 0.0, "grille(Clone)Installed": false,
            "OilpanBolts": [8, 8], "OilpanTightness": 8.0, "oilpan(Clone)Installed": true,
            "Fiberglass HoodBolts": [1, 1], "Fiberglass HoodTightness": 2.0,
            "Shock_FLBolts": [3], "Shock_FLTightness": 3.0,
            "wheel_gt1Bolts": [0], "wheel_gt1Tightness": 0.0,
        });
        let names: Vec<String> = loose(&root).into_iter().map(|p| p.key).collect();
        assert_eq!(names, ["Fender_Left", "Shock_FL"]);
    }

    #[test]
    fn tires_come_from_the_wheels_on_the_car() {
        let root = json!({ "wheel_gt1Corner": "FR", "wheel_gt1TireWear": 50.0, "wheel_gt2Corner": "", "wheel_gt2TireWear": 1.0 });
        assert_eq!(tires(&root), [("Tire, front right", "/wheel_gt1TireWear".to_string())]);
    }
}
