//! Euro Truck Simulator 2 and American Truck Simulator (`game.sii`): money, experience,
//! skills, the trucks' fuel and wear, garages and visited cities.

use crate::i18n::{tr, trf};
use super::{columns, hero, panel, GameCtx};
use crate::fmt::trucks::{CITIES, GARAGES};
use eframe::egui::{Checkbox, Color32, TextEdit, Ui};
use serde_json::{json, Value};

const ACCENT: Color32 = Color32::from_rgb(232, 142, 36);

const SKILLS: [(&str, &str, f64); 5] =
    [("Long distance", "long_dist", 6.0), ("Heavy cargo", "heavy", 6.0), ("Fragile cargo", "fragile", 6.0), ("Urgent delivery", "urgent", 6.0), ("Mechanical", "mechanical", 6.0)];

/// Every wear field of a truck or trailer; the wheels' are lists.
const WEAR: [&str; 7] = ["engine_wear", "transmission_wear", "cabin_wear", "chassis_wear", "wheels_wear", "trailer_body_wear", "body_wear"];

fn esc(k: &str) -> String {
    k.replace('~', "~0").replace('/', "~1")
}

/// Units whose type is `ty` ("vehicle : _nameless.…").
fn units(cx: &GameCtx, ty: &str) -> Vec<String> {
    let Some(Value::Object(m)) = cx.get("") else { return vec![] };
    m.keys().filter(|k| k.as_str() == ty || k.starts_with(&format!("{ty} : "))).map(|k| format!("/{}", esc(k))).collect()
}

/// Where the unit called `id` is, whether its type is there once or many times.
fn unit(cx: &GameCtx, ty: &str, id: &str) -> Option<String> {
    let many = format!("/{} : {}", esc(ty), esc(id));
    let one = format!("/{ty}");
    [many, one].into_iter().find(|p| cx.get(p).is_some())
}

/// The player's own trucks (or trailers), in the game's order. A save also holds the ones
/// dealers have on offer, so every unit of the type only counts when there is no such list.
fn owned(cx: &GameCtx, list: &str, ty: &str) -> Vec<String> {
    match cx.get(&format!("/player/{list}")) {
        Some(Value::Array(ids)) => ids.iter().filter_map(Value::as_str).filter_map(|id| unit(cx, ty, id)).collect(),
        // An empty list in a text save is only its count, 0.
        Some(_) => vec![],
        None => units(cx, ty),
    }
}

/// "Scania S 2016" from the game files the truck is built of (`/def/vehicle/truck/scania.s_2016/…`).
fn model(cx: &GameCtx, truck: &str) -> Option<String> {
    let parts = cx.get(&format!("{truck}/accessories"))?.as_array()?;
    parts.iter().filter_map(Value::as_str).find_map(|id| {
        let path = cx.text(&format!("{}/data_path", unit(cx, "vehicle_accessory", id)?))?;
        let name = path.strip_prefix("/def/vehicle/truck/")?.split('/').next()?;
        Some(truck_name(name))
    })
}

/// A truck's make and model, with the ones that are written in capitals kept so ("DAF XF Euro6").
fn truck_name(id: &str) -> String {
    let word = |w: &str| match w.to_lowercase().as_str() {
        "daf" | "man" | "xf" | "xd" | "xg" | "cf" | "tgx" | "tgs" | "fh" | "fh16" | "lt" | "hx" | "vnl" | "vnr" => w.to_uppercase(),
        _ => w.to_string(),
    };
    model_name(id).split(' ').map(word).collect::<Vec<_>>().join(" ").replace("Etech", "E-Tech")
}

fn model_name(id: &str) -> String {
    let words = id.split(['.', '_']).filter(|w| !w.is_empty());
    let capital = |w: &str| {
        let mut letters = w.chars();
        letters.next().map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect::<String>())
    };
    words.map(capital).collect::<Vec<_>>().join(" ")
}

/// The plate as it is painted: the game stores layout tags and the country with it.
fn plate(raw: &str) -> String {
    let text = raw.split('|').next().unwrap_or(raw);
    let mut out = String::new();
    let mut tag = false;
    for c in text.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// Puts `to` at `p` when another number is there. A number that is right already stays as it is
/// written: in a text save, the 0 of `wheels_wear: 0` can also be the count of an empty list.
fn put(cx: &mut GameCtx, p: &str, to: f64) {
    if cx.num(p).is_some_and(|n| n != to) {
        cx.set(p, json!(to));
    }
}

fn repair(cx: &mut GameCtx, vehicle: &str) {
    for w in WEAR {
        for key in [w.to_string(), format!("{w}_unfixable")] {
            let p = format!("{vehicle}/{key}");
            match cx.get(&p) {
                Some(Value::Array(a)) => {
                    for i in 0..a.len() {
                        put(cx, &format!("{p}/{i}"), 0.0);
                    }
                }
                _ => put(cx, &p, 0.0),
            }
        }
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    // The company holds the driver's experience and skills.
    let driver = if cx.get("/economy/experience_points").is_some() { "/economy" } else { "/driver_player" };
    let xp = format!("{driver}/experience_points");
    let sub = cx.text(&xp).map_or_else(String::new, |x| trf("{0} XP", &[&x]));
    hero(ui, ACCENT, tr("Truck simulator profile"), &sub, |ui| {
        cx.tile(ui, "Money", "/bank/money_account", ACCENT);
        cx.tile(ui, "Experience", &xp, ACCENT);
        // German Truck Simulator.
        cx.tile(ui, "Reputation points", "/player/reputation_points", ACCENT);
        cx.tile(ui, "Loan limit", "/bank/loan_limit", ACCENT);
    });
    let sections: Vec<&str> = [GARAGES, CITIES].into_iter().filter(|s| cx.get(&format!("/{s}")).is_some()).collect();
    if !sections.is_empty() {
        let mut names = vec![tr("Driver and trucks").to_string()];
        names.extend(sections.iter().map(|&s| if s == GARAGES { tr("Garages").to_string() } else { tr("Cities").to_string() }));
        match super::pages(ui, "truck_tab", &names) {
            0 => {}
            n if sections[n - 1] == GARAGES => return garages(ui, cx),
            _ => return cities(ui, cx),
        }
    }
    if cx.get(&format!("{driver}/long_dist")).is_some() {
        panel(ui, "Skills", |ui| {
            for (name, key, max) in SKILLS {
                // cap: table: SKILLS (each skill's level count)
                cx.capped_attribute(ui, name, &format!("{driver}/{key}"), max, ACCENT);
            }
            let adr = format!("{driver}/adr");
            ui.horizontal(|ui| {
                cx.label(ui, "ADR classes (bitmask 0\u{2013}63)", &adr);
                cx.editor(ui, &adr, 60.0);
            });
            if super::quick_button(ui, tr("Max all skills"), "") {
                for (_, key, max) in SKILLS {
                    cx.set(&format!("{driver}/{key}"), json!(max as i64));
                }
                cx.set(&adr, json!(63));
            }
            ui.weak(tr("Skills go from 0 to 6; ADR is the six hazardous-goods classes as bits (63 = all). Experience sets the driver level; the game works it out on load."));
        });
    }
    let trucks = owned(cx, "trucks", "vehicle");
    if !trucks.is_empty() {
        panel(ui, &trf("Vehicles ({0})", &[&trucks.len()]), |ui| {
            let names: Vec<[String; 2]> = trucks.iter().map(|t| [model(cx, t).unwrap_or_default(), plate(&cx.text(&format!("{t}/license_plate")).unwrap_or_default())]).collect();
            // German Truck Simulator saves neither the model nor the plate.
            let named = names.iter().flatten().any(|n| !n.is_empty());
            super::fit_grid(ui, "truck_list", if named { 4 } else { 2 }, [14.0, 6.0]).show(ui, |ui| {
                let heads = [tr("Truck"), tr("License plate"), tr("Odometer (km)"), tr("Fuel (0\u{2013}1)")];
                for head in &heads[if named { 0 } else { 2 }..] {
                    super::grid_head(ui, head);
                }
                ui.end_row();
                for (t, names) in trucks.iter().zip(&names) {
                    if named {
                        for name in names {
                            ui.label(name); // i18n-ok: from the save
                        }
                    }
                    for key in ["odometer", "fuel_relative"] {
                        let p = format!("{t}/{key}");
                        if cx.get(&p).is_some() {
                            cx.compact(ui, &p, 80.0);
                        } else {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if super::quick_button(ui, tr("Fill every tank"), "") {
                    for t in &trucks {
                        put(cx, &format!("{t}/fuel_relative"), 1.0);
                    }
                }
                let all: Vec<String> = trucks.iter().cloned().chain(owned(cx, "trailers", "trailer")).collect();
                let wears = all.iter().any(|t| WEAR.iter().any(|w| cx.get(&format!("{t}/{w}")).is_some()));
                if wears && super::quick_button(ui, tr("Repair every vehicle"), "") {
                    all.iter().for_each(|t| repair(cx, t));
                }
            });
            ui.weak(tr("Vehicle units are named by their id in the Tree. Wear and fuel are fractions (0 = new, 1 = worn out; fuel 1 = full)."));
        });
    }
    ui.weak(tr("A packed save is written as plain text, which the game opens just the same."));
}

/// The cities of a section by name, and the ones the filter box keeps.
fn listed(ui: &mut Ui, cx: &GameCtx, section: &str) -> (Vec<(String, String)>, String) {
    let mut all: Vec<(String, String)> = cx.get(&format!("/{section}")).and_then(Value::as_object).map(|m| m.keys().map(|k| (model_name(k), format!("/{}/{}", esc(section), esc(k)))).collect()).unwrap_or_default();
    all.sort();
    let id = ui.id().with((section, "filter"));
    let mut q = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(tr("Filter:"));
        ui.add(TextEdit::singleline(&mut q).hint_text(tr("Type to filter\u{2026}")).desired_width(220.0));
    });
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    (all, q.to_lowercase())
}

fn garages(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, "Garages", |ui| {
        let (all, q) = listed(ui, cx, GARAGES);
        let small: Vec<&String> = all.iter().map(|(_, p)| p).filter(|p| cx.text(p).is_some_and(|s| s != "Large")).collect();
        if super::quick_action(ui, tr("Own every garage"), tr("Buys every garage on the map and makes each one large, for free."), !small.is_empty(), tr("Already done.")) {
            small.iter().for_each(|p| cx.set(p, "Large".into()));
        }
        ui.weak(tr("A tiny garage has room for one truck and driver, a small one for three and a large one for five. A garage can only be sold or made smaller when the places it loses are empty."));
        ui.add_space(4.0);
        let shown: Vec<&(String, String)> = all.iter().filter(|(n, _)| n.to_lowercase().contains(&q)).collect();
        if shown.is_empty() {
            ui.weak(tr("No city matches."));
        }
        columns(ui, 300.0, shown.len(), |ui, i| {
            let (name, p) = shown[i];
            ui.horizontal(|ui| {
                cx.editor_named(ui, p, 160.0, name);
                ui.label(name); // i18n-ok: already translated
            });
        });
    });
}

fn cities(ui: &mut Ui, cx: &mut GameCtx) {
    panel(ui, "Cities", |ui| {
        let (all, q) = listed(ui, cx, CITIES);
        let left: Vec<&String> = all.iter().map(|(_, p)| p).filter(|p| !cx.flag(p)).collect();
        if super::quick_action(ui, tr("Visit every city"), tr("Marks every city with a company or garage as visited, as if you had driven there."), !left.is_empty(), tr("Already done.")) {
            left.iter().for_each(|p| cx.set(p, true.into()));
        }
        ui.weak(trf("{0} of {1} visited. Cities the save already lists as visited are greyed out and stay visited, so there is nothing to untick there.", &[&(all.len() - left.len()), &all.len()]));
        ui.add_space(4.0);
        let shown: Vec<&(String, String)> = all.iter().filter(|(n, _)| n.to_lowercase().contains(&q)).collect();
        if shown.is_empty() {
            ui.weak(tr("No city matches."));
        }
        columns(ui, 200.0, shown.len(), |ui, i| {
            let (name, p) = shown[i];
            let mut on = cx.flag(p);
            if ui.add_enabled(cx.can_edit(p), Checkbox::new(&mut on, name)).changed() {
                cx.set(p, on.into());
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plates_and_models_read_as_the_game_shows_them() {
        assert_eq!(plate("F<offset hshift=4 vshift=-5><img src=/x.mat color=FFFFFFFF>TN 757|germany"), "FTN 757");
        assert_eq!(plate("HP11302|california"), "HP11302");
        assert_eq!(model_name("scania.s_2016"), "Scania S 2016");
        assert_eq!(truck_name("daf.xf_euro6"), "DAF XF Euro6");
        assert_eq!(truck_name("volvo.fh16_2012"), "Volvo FH16 2012");
    }
}
