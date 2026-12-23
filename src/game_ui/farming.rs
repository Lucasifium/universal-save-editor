//! The other files of a Farming Simulator savegame folder: `vehicles.xml`, `farmland.xml`,
//! `placeables.xml` and `items.xml`. Money is in `farms.xml` (see `simple`).

use super::{columns, fmt_num, grid_head, hero, panel, quick_action, row_columns, words, GameCtx};
use crate::i18n::{tr, trf, tx};
use crate::widgets::ListBox;
use crate::tree::esc;
use eframe::egui::{Checkbox, Color32, Grid, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(110, 160, 60);

/// The files with a screen here: (root element, its entries).
const FILES: [(&str, &str); 5] = [("vehicles", "vehicle"), ("careerVehicles", "vehicle"), ("farmlands", "farmland"), ("placeables", "placeable"), ("items", "item")];

/// The first farm; a game played alone has no other.
const MINE: u64 = 1;

pub fn is_save(root: &Value) -> bool {
    file(root).is_some()
}

fn file(root: &Value) -> Option<(&'static str, &'static str)> {
    FILES.into_iter().find(|(top, entry)| {
        let Some(e) = root.get(top).and_then(|t| t.get(entry)) else { return false };
        let has = |k: &str| e.get(0).unwrap_or(e).get(k).is_some();
        match *top {
            "vehicles" => has("@filename") && has("@propertyState"),
            "careerVehicles" => has("@filename") && has("@dirtAmount"),
            "farmlands" => has("@id") && has("@farmId"),
            "placeables" => has("@age") && has("@price") && has("@farmId"),
            _ => has("@className") && has("@filename") && has("@position"),
        }
    })
}

/// The pointers of the elements called `name` in the element at `at`: one on its own, or a list.
fn each(cx: &GameCtx, at: &str, name: &str) -> Vec<String> {
    let p = format!("{at}/{}", esc(name));
    match cx.get(&p) {
        Some(Value::Array(a)) => (0..a.len()).map(|i| format!("{p}/{i}")).collect(),
        Some(_) => vec![p],
        None => vec![],
    }
}

fn farm(cx: &GameCtx, p: &str) -> Option<u64> {
    cx.num(&format!("{p}/@farmId")).map(|n| n as u64)
}

/// "axialFlow250" → "Axial Flow 250".
fn spaced(s: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    for c in s.chars() {
        if matches!(c, '_' | '-') {
            out.push(' ');
        } else {
            let turn = (c.is_uppercase() && last.is_lowercase()) || (c.is_ascii_digit() && last.is_lowercase());
            if turn {
                out.push(' ');
            }
            if out.is_empty() || out.ends_with(' ') { out.extend(c.to_uppercase()) } else { out.push(c) }
        }
        last = c;
    }
    out
}

/// "Fendt Vario 900" from `data/vehicles/fendt/vario900/vario900.xml`; for a building the map
/// placed itself, from `preplaced_bakeryUS_8d09…`.
fn name(cx: &GameCtx, p: &str) -> String {
    let Some(path) = cx.text(&format!("{p}/@filename")) else {
        let id = cx.text(&format!("{p}/@uniqueId")).unwrap_or_default();
        let id = id.strip_prefix("preplaced_").unwrap_or(&id);
        return spaced(id.rsplit_once('_').map_or(id, |x| x.0));
    };
    let parts: Vec<&str> = path.split('/').collect();
    let model = parts.last().map_or("", |m| m.strip_suffix(".xml").unwrap_or(m));
    let maker = parts.iter().position(|x| *x == "vehicles").and_then(|i| parts.get(i + 1)).filter(|m| !m.ends_with(".xml") && **m != "train");
    match maker {
        Some(m) if !model.to_lowercase().starts_with(&m.to_lowercase()) => format!("{} {}", spaced(m), spaced(model)),
        _ => spaced(model),
    }
}

/// "DRYGRASS_WINDROW" → "Drygrass windrow".
fn goods(cx: &GameCtx, p: &str) -> String {
    let id = ["@fillType", "@name", "@subType"].iter().find_map(|k| cx.text(&format!("{p}/{k}"))).unwrap_or_default();
    words(&id.to_lowercase())
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let Some((top, entry)) = file(cx.root) else { return };
    let all = each(cx, &format!("/{top}"), entry);
    // Farm 0 is the map itself. Before farms existed everything was the player's.
    let mine: Vec<String> = all.iter().filter(|p| farm(cx, p).is_none_or(|f| f == MINE)).cloned().collect();
    let (sub, count) = match top {
        "farmlands" => (tr("farmland.xml from a savegame folder: which land your farm owns. Money is in farms.xml. Close the game first."), trf("Land ({0})", &[&all.len()])),
        "placeables" => (tr("placeables.xml from a savegame folder: animals, and what is stored in your buildings. Money is in farms.xml. Close the game first."), String::new()),
        "items" => (tr("items.xml from a savegame folder: what is stored in your buildings, bales and pallets. Money is in farms.xml. Close the game first."), String::new()),
        _ => (tr("vehicles.xml from a savegame folder: wear, dirt, age and fuel of your machines. Money is in farms.xml. Close the game first."), trf("Vehicles ({0})", &[&mine.len()])),
    };
    hero(ui, ACCENT, "Farming Simulator", sub, |_| {});
    match top {
        "farmlands" => land(ui, cx, &all, &count),
        "vehicles" | "careerVehicles" => vehicles(ui, cx, &mine, &count),
        _ => buildings(ui, cx, &all),
    }
}

/// The numbers that make up a machine's wear or dirt.
fn marks(cx: &GameCtx, p: &str, fields: [(&str, &str, &str); 2]) -> Vec<String> {
    let mut out = vec![];
    for (group, node, key) in fields {
        let group = if group.is_empty() { p.to_string() } else { format!("{p}/{group}") };
        let nodes = if node.is_empty() { vec![group] } else { each(cx, &group, node) };
        out.extend(nodes.iter().map(|n| format!("{n}/{key}")).filter(|k| cx.num(k).is_some()));
    }
    out
}

fn wear(cx: &GameCtx, p: &str) -> Vec<String> {
    marks(cx, p, [("wearable", "", "@damage"), ("wearable", "wearNode", "@amount")])
}

fn dirt(cx: &GameCtx, p: &str) -> Vec<String> {
    marks(cx, p, [("washable", "dirtNode", "@amount"), ("", "", "@dirtAmount")])
}

/// The worst of several 0 to 1 values, as a share.
fn share(cx: &GameCtx, at: &[String]) -> String {
    let worst = at.iter().filter_map(|p| cx.num(p)).reduce(f64::max);
    worst.map_or("\u{2013}".into(), |w| format!("{:.0}%", w * 100.0))
}

fn zero(cx: &mut GameCtx, at: &[String]) {
    for p in at {
        if cx.num(p).is_some_and(|n| n != 0.0) {
            cx.set(p, 0.into());
        }
    }
}

fn vehicles(ui: &mut Ui, cx: &mut GameCtx, all: &[String], title: &str) {
    if all.is_empty() {
        panel(ui, title, |ui| {
            ui.weak(tr("Your farm has no machines yet."));
        });
        return;
    }
    let field = |k: &str| all.iter().map(|p| format!("{p}/{k}")).collect::<Vec<_>>();
    let any = |cx: &GameCtx, at: &[String]| at.iter().any(|p| cx.num(p).is_some_and(|n| n != 0.0));
    let (worn, dirty): (Vec<String>, Vec<String>) = (all.iter().flat_map(|p| wear(cx, p)).collect(), all.iter().flat_map(|p| dirt(cx, p)).collect());
    let used: Vec<String> = [field("@age"), field("@operatingTime")].concat();
    if !worn.is_empty() && quick_action(ui, tr("Repair and repaint all"), tr("Takes the damage and paint wear off every machine you own."), any(cx, &worn), tr("Already done.")) {
        zero(cx, &worn);
    }
    if !dirty.is_empty() && quick_action(ui, tr("Wash all"), tr("Cleans every machine you own."), any(cx, &dirty), tr("Already done.")) {
        zero(cx, &dirty);
    }
    if quick_action(ui, tr("Make all as good as new"), tr("Sets the age and hours of every machine to 0, so it sells for more and needs less upkeep."), any(cx, &used), tr("Already done.")) {
        zero(cx, &used);
    }
    panel(ui, title, |ui| {
        let with = |cx: &GameCtx, k: &str| all.iter().any(|p| cx.num(&format!("{p}/{k}")).is_some());
        let (price, age, worn) = (with(cx, "@price"), with(cx, "@age"), !worn.is_empty());
        // The older games count the hours in another unit. A phone has no room for hours and dirt.
        let roomy = ui.available_width() >= 500.0;
        let hours = roomy && all.iter().any(|p| farm(cx, p).is_some());
        let soiled = roomy || !worn;
        let cols = 1 + [price, age, hours, worn, soiled].iter().filter(|x| **x).count();
        row_columns(ui, 530.0, all.len(), |ui, range, col| {
            // The number columns are narrow, so the names can have what is left.
            let name_w = (ui.available_width() - if roomy { 330.0 } else { 225.0 }).clamp(80.0, 230.0);
            Grid::new(("farm_vehicles", col)).num_columns(cols).spacing([12.0, 6.0]).max_col_width(name_w).show(ui, |ui| {
                grid_head(ui, tr("Machine"));
                for (on, head) in [(price, tr("Price")), (age, tr("Age")), (hours, tr("Hours")), (worn, tr("Damage")), (soiled, tr("Dirt"))] {
                    if on {
                        grid_head(ui, head);
                    }
                }
                ui.end_row();
                for p in &all[range] {
                    let n = name(cx, p);
                    ui.label(&n); // i18n-ok: already translated
                    for (on, key, w) in [(price, "@price", 72.0), (age, "@age", 40.0)] {
                        let v = format!("{p}/{key}");
                        if on {
                            cx.name_value(ui, &v, &n);
                            cx.compact(ui, &v, w);
                        }
                    }
                    if hours {
                        ui.label(cx.num(&format!("{p}/@operatingTime")).map_or(String::new(), |s| fmt_num((s / 360.0).round() / 10.0))); // i18n-ok: a number
                    }
                    for (on, at) in [(worn, wear(cx, p)), (soiled, dirt(cx, p))] {
                        if on {
                            ui.label(share(cx, &at)); // i18n-ok: a number
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
    let mut loads = vec![];
    for p in all {
        for u in each(cx, &format!("{p}/fillUnit"), "unit") {
            let level = format!("{u}/@fillLevel");
            if cx.text(&format!("{u}/@fillType")).is_some_and(|t| t != "UNKNOWN") && cx.num(&level).is_some() {
                loads.push((format!("{}: {}", name(cx, p), goods(cx, &u)), level));
            }
        }
        let fuel = format!("{p}/@fuelFillLevel");
        if cx.num(&fuel).is_some() {
            loads.push((trf("{0}: fuel", &[&name(cx, p)]), fuel));
        }
    }
    amounts(ui, cx, tr("Tanks and loads"), &loads, tr("In litres. Keep to what the tank or trailer can hold."));
}

/// Named amounts, each with its box, in columns.
fn amounts(ui: &mut Ui, cx: &mut GameCtx, title: &str, rows: &[(String, String)], note: &str) {
    if rows.is_empty() {
        return;
    }
    panel(ui, title, |ui| {
        ui.weak(note); // i18n-ok: already translated
        ui.add_space(4.0);
        let q = super::simple::filter(ui, title, rows.len());
        let rows: Vec<(String, String)> = rows.iter().filter(|r| q.is_empty() || r.0.to_lowercase().contains(&q)).cloned().collect();
        let width = cx.box_width(ui, rows.iter().map(|r| r.1.as_str())).max(90.0);
        eframe::egui::ScrollArea::vertical().show_list(ui, ("farm_amounts", title), 520.0, |ui| {
            super::fit_rows(ui, cx, title, &rows, width, 0.0);
        });
    });
}

fn land(ui: &mut Ui, cx: &mut GameCtx, all: &[String], title: &str) {
    let of = |p: &str| format!("{p}/@farmId");
    let free: Vec<String> = all.iter().filter(|p| farm(cx, p).is_none_or(|f| f == 0)).map(|p| of(p)).collect();
    if quick_action(ui, tr("Own all land"), tr("Gives your farm every piece of land nobody owns yet, for free."), !free.is_empty(), tr("Already done.")) {
        free.iter().for_each(|p| cx.set(p, MINE.into()));
    }
    panel(ui, title, |ui| {
        ui.weak(tr("Ticked land belongs to your farm. In a multiplayer game that is the first farm; land of the other farms is greyed out."));
        ui.add_space(4.0);
        columns(ui, 130.0, all.len(), |ui, i| {
            let p = of(&all[i]);
            let owner = farm(cx, &all[i]).unwrap_or(0);
            let mut on = owner != 0;
            let label = trf("Land {0}", &[&cx.text(&format!("{}/@id", all[i])).unwrap_or_default()]);
            if ui.add_enabled(cx.can_edit(&p) && owner <= MINE, Checkbox::new(&mut on, label)).changed() {
                cx.set(&p, if on { MINE } else { 0 }.into());
            }
        });
    });
}

/// Every element in `p` that names goods of the player's farm and how much there is of them. A
/// store can belong to a farm while the building around it is the map's.
fn stock(cx: &GameCtx, p: &str, mine: bool, into: &mut Vec<String>) {
    let Some(Value::Object(m)) = cx.get(p) else { return };
    let mine = farm(cx, p).map_or(mine, |f| f == MINE);
    let named = m.contains_key("@fillType") || (m.contains_key("@name") && m.contains_key("@capacity"));
    if mine && named && m.contains_key("@fillLevel") {
        into.push(p.into());
    }
    let inside: Vec<String> = m.iter().filter(|(_, v)| v.is_object() || v.is_array()).map(|(k, _)| k.clone()).collect();
    for k in inside {
        for e in each(cx, p, &k) {
            stock(cx, &e, mine, into);
        }
    }
}

fn buildings(ui: &mut Ui, cx: &mut GameCtx, all: &[String]) {
    let mut animals = vec![];
    let mut goods_in = vec![];
    for p in all {
        if farm(cx, p).is_none_or(|f| f == MINE) {
            animals.extend(each(cx, &format!("{p}/husbandryAnimals/clusters"), "animal").into_iter().map(|a| (p.clone(), a)));
        }
        let mut found = vec![];
        stock(cx, p, true, &mut found);
        goods_in.extend(found.into_iter().map(|s| (format!("{}: {}", name(cx, p), goods(cx, &s)), format!("{s}/@fillLevel"))));
    }
    if animals.is_empty() && goods_in.is_empty() {
        panel(ui, "Storage", |ui| {
            ui.weak(tr("Nothing is stored in your buildings yet."));
        });
        return;
    }
    if !animals.is_empty() {
        let health: Vec<String> = animals.iter().map(|(_, a)| format!("{a}/@health")).filter(|p| cx.num(p).is_some()).collect();
        let low: Vec<&String> = health.iter().filter(|p| cx.num(p) != Some(100.0)).collect();
        if quick_action(ui, tr("Heal all animals"), tr("Sets every animal's health to 100."), !low.is_empty(), tr("Already done.")) {
            low.iter().for_each(|p| cx.set(p, 100.into()));
        }
        panel(ui, "Animals", |ui| {
            let roomy = ui.available_width() >= 500.0;
            let mut heads = vec![(tx("Number"), "@numAnimals"), (tx("Age"), "@age"), (tx("Health"), "@health")];
            if roomy {
                heads.push((tx("Reproduction"), "@reproduction"));
            }
            row_columns(ui, 530.0, animals.len(), |ui, range, col| {
                let name_w = if roomy { 130.0 } else { 100.0 };
                Grid::new(("farm_animals", col)).num_columns(heads.len() + 1 + usize::from(roomy)).spacing([12.0, 6.0]).max_col_width(name_w).show(ui, |ui| {
                    grid_head(ui, tr("Animal"));
                    for (h, _) in &heads {
                        grid_head(ui, crate::i18n::tr_any(h));
                    }
                    if roomy {
                        grid_head(ui, tr("Building"));
                    }
                    ui.end_row();
                    for (p, a) in &animals[range] {
                        let n = goods(cx, a);
                        ui.label(&n); // i18n-ok: already translated
                        for (_, key) in &heads {
                            let v = format!("{a}/{key}");
                            cx.name_value(ui, &v, &n);
                            cx.compact(ui, &v, 44.0);
                        }
                        if roomy {
                            ui.label(name(cx, p)); // i18n-ok: a building's name
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("Animals of the same kind and age share a row. Health and reproduction go from 0 to 100, and age is in months."));
        });
    }
    amounts(ui, cx, tr("Storage"), &goods_in, tr("In litres. Keep to what the building can hold."));
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::game_ui::{detect, Game};

    /// A small `placeables.xml` and `vehicles.xml`, laid out as the game writes them.
    pub fn samples() -> [(&'static str, &'static str); 3] {
        [
            ("vehicles.xml", r#"<?xml version="1.0" encoding="utf-8" standalone="no"?>
<vehicles>
    <vehicle filename="data/vehicles/train/locomotive04/locomotive04.xml" age="0.000000" price="1.000000" farmId="0" propertyState="NONE" operatingTime="10.000000"/>
    <vehicle filename="data/vehicles/fendt/vario900/vario900.xml" age="7.000000" price="310000.000000" farmId="1" propertyState="OWNED" operatingTime="7200.500000">
        <washable>
            <dirtNode amount="0.694899" wetness="0.479938"/>
            <dirtNode amount="0.100000" wetness="0.000000"/>
        </washable>
        <wearable damage="0.250000">
            <wearNode amount="0.017180"/>
        </wearable>
        <fillUnit>
            <unit index="1" fillType="DIESEL" fillLevel="310.500000"/>
            <unit index="2" fillType="UNKNOWN" fillLevel="0.000000"/>
        </fillUnit>
    </vehicle>
    <vehicle filename="$moddir$FS25_claasAxion900/axion900.xml" age="1.000000" price="280000.000000" farmId="1" propertyState="LEASED" operatingTime="60.000000"/>
</vehicles>
"#),
            ("farmland.xml", "<farmlands>\n    <farmland id=\"1\" farmId=\"1\"/>\n    <farmland id=\"2\" farmId=\"0\"/>\n    <farmland id=\"3\" farmId=\"2\"/>\n</farmlands>\n"),
            ("placeables.xml", r#"<placeables>
    <placeable filename="data/placeables/barn/cowBarn.xml" age="2.000000" price="90000.000000" farmId="1">
        <husbandryAnimals>
            <clusters>
                <animal subType="COW_ANGUS" numAnimals="3" age="51" health="40" reproduction="0"/>
                <animal subType="COW_ANGUS" numAnimals="12" age="7" health="90" reproduction="10"/>
            </clusters>
        </husbandryAnimals>
        <husbandryFood>
            <fillLevel fillType="DRYGRASS_WINDROW" fillLevel="11250.000000"/>
        </husbandryFood>
    </placeable>
    <placeable isPreplaced="true" uniqueId="preplaced_bakeryUS_8d094eed" age="59.000000" price="50000.000000" farmId="1">
        <productionPoint>
            <storage farmId="1">
                <node fillType="FLOUR" fillLevel="424.319763"/>
                <node fillType="BREAD" fillLevel="490.366638"/>
            </storage>
        </productionPoint>
    </placeable>
    <placeable filename="data/placeables/silo/railSilo.xml" age="0.000000" price="1.000000" farmId="0">
        <silo>
            <storage index="1" farmId="1">
                <node fillType="WHEAT" fillLevel="3274.029053"/>
            </storage>
            <storage index="2" farmId="2">
                <node fillType="OAT" fillLevel="10.000000"/>
            </storage>
        </silo>
    </placeable>
</placeables>
"#),
        ]
    }

    #[test]
    fn finds_machines_land_and_stock() {
        for (file_name, text) in samples() {
            let mut doc = crate::fmt::xml::parse(text).unwrap();
            assert_eq!(detect("XML", &doc.view), Some(Game::Farming), "{file_name}");
            let view = (*doc.view).clone();
            let cx = &GameCtx { root: &view, baseline: &view, tree: Some(&doc), edits: vec![], archive: None, open_entry: None };
            let changes = {
                match file_name {
                    "vehicles.xml" => {
                        let all = each(cx, "/vehicles", "vehicle");
                        assert_eq!(name(cx, &all[1]), "Fendt Vario 900");
                        assert_eq!(name(cx, &all[2]), "Axion 900");
                        assert_eq!((share(cx, &wear(cx, &all[1])), share(cx, &dirt(cx, &all[1]))), ("25%".into(), "69%".into()));
                        [wear(cx, &all[1]), dirt(cx, &all[1])].concat()
                    }
                    "farmland.xml" => vec!["/farmlands/farmland/1/@farmId".to_string()],
                    _ => {
                        let mut found = vec![];
                        for p in each(cx, "/placeables", "placeable") {
                            stock(cx, &p, true, &mut found);
                        }
                        assert_eq!(found.iter().map(|p| goods(cx, p)).collect::<Vec<_>>(), ["Drygrass windrow", "Flour", "Bread", "Wheat"]);
                        assert_eq!(name(cx, "/placeables/placeable/1"), "Bakery US");
                        found.iter().map(|p| format!("{p}/@fillLevel")).collect()
                    }
                }
            };
            assert!(!changes.is_empty());
            for p in &changes {
                doc.set(p, 1.into()).unwrap();
            }
            let back = crate::fmt::xml::parse(std::str::from_utf8(&doc.to_bytes().unwrap()).unwrap()).unwrap();
            assert!(changes.iter().all(|p| back.view.pointer(p) == Some(&1.into())), "{file_name}");
        }
    }

    /// Every file named in `FARM_FILES`, with the quick actions' changes, written to `FARM_OUT`.
    #[test]
    #[ignore = "needs downloaded saves"]
    fn real_farm_files() {
        let out = std::env::var("FARM_OUT").unwrap();
        for (i, path) in std::env::var("FARM_FILES").unwrap().split('|').enumerate() {
            let raw = std::fs::read(path).unwrap();
            let mut d = crate::formats::decode_with(&raw, &crate::formats::Options::for_path(std::path::Path::new(path)));
            let crate::formats::Content::Tree(doc) = &mut d.content else { panic!("{path}") };
            assert_eq!(detect(&doc.kind_name, &doc.view), Some(Game::Farming), "{path}");
            let view = (*doc.view).clone();
            let cx = &GameCtx { root: &view, baseline: &view, tree: None, edits: vec![], archive: None, open_entry: None };
            let (top, entry) = file(&view).unwrap();
            let mut changes: Vec<(String, u64)> = vec![];
            for p in each(cx, &format!("/{top}"), entry) {
                if top == "farmlands" {
                    changes.push((format!("{p}/@farmId"), MINE));
                }
                changes.extend([wear(cx, &p), dirt(cx, &p)].concat().into_iter().map(|p| (p, 0)));
                let mut found = vec![];
                stock(cx, &p, true, &mut found);
                changes.extend(found.into_iter().map(|p| (format!("{p}/@fillLevel"), 77)));
                changes.extend(each(cx, &format!("{p}/husbandryAnimals/clusters"), "animal").into_iter().map(|p| (format!("{p}/@health"), 100)));
            }
            println!("{path}: {} changes", changes.len());
            for (p, v) in &changes {
                doc.set(p, (*v).into()).unwrap_or_else(|e| panic!("{p}: {e}"));
            }
            std::fs::write(format!("{out}/{i}.xml"), doc.to_bytes().unwrap()).unwrap();
        }
    }
}
