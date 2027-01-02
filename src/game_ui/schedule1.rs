//! Schedule I: what a player carries, what stands in storage, people and products. Item
//! slots, racks and people are JSON inside text values in these files, opened by `fmt::nested`.

use super::join;
use super::simple::schedule1_ids::{Item, Sort, FRIEND, INVENTORY, ITEMS, PACKAGES, PEOPLE, PRODUCTS, PROPERTY, QUALITIES, RACK_CASH, RECRUITED, STORAGE, TOP_PRICE};
use super::simple::Spec;
use super::{note_edited, panel, quick_action, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

fn text_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn is_slot(v: &Value) -> bool {
    v.get("ID").is_some_and(Value::is_string) && v.get("Quantity").is_some_and(Value::is_number) && v.get("DataType").is_some()
}

/// Item slots that belong together.
struct Slots {
    title: String,
    /// Where each slot is, and what it holds.
    slots: Vec<(String, Value)>,
}

/// The slots of the list at `at`.
fn slots(root: &Value, title: String, at: &str) -> Option<Slots> {
    let slots: Vec<_> = root.pointer(at)?.as_array()?.iter().enumerate().filter(|(_, v)| is_slot(v)).map(|(i, v)| (format!("{at}/{i}"), v.clone())).collect();
    (!slots.is_empty()).then_some(Slots { title, slots })
}

fn item(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.0 == id)
}

/// Tools the game names in one word.
const TOOLS: [(&str, &str); 2] = [("wateringcan", "Watering Can"), ("trashgrabber", "Trash Grabber")];

fn item_name(id: &str) -> String {
    if id.is_empty() {
        return tr("Empty").to_string();
    }
    if let Some((_, name)) = TOOLS.iter().find(|t| t.0 == id) {
        return name.to_string();
    }
    item(id).map_or_else(|| crate::names::humanize(id), |i| i.1.to_string())
}

/// The most of the item in `v` that fits a slot; `None` when the game's stack size isn't known.
fn stack(v: &Value) -> Option<i64> {
    let packed = !text_of(v, "PackagingID").is_empty() || v.get("PackagingID").is_some();
    item(text_of(v, "ID")).map(|i| i.3).or(packed.then_some(20))
}

/// A fresh entry for item `i`, written by the same game version as the slot's old one.
fn entry(i: &Item, old: &Value) -> Value {
    let kind = match i.2 {
        Sort::Plain => "ItemData",
        Sort::Graded => "QualityItemData",
        Sort::Weed => "WeedData",
        Sort::Meth => "MethData",
        Sort::Cocaine => "CocaineData",
        Sort::Shroom => "ShroomData",
    };
    let mut v = json!({"DataType": kind, "DataVersion": 0, "GameVersion": text_of(old, "GameVersion"), "ID": i.0, "Quantity": i.3});
    if i.2 != Sort::Plain {
        v["Quality"] = json!(QUALITIES[4]);
    }
    if !matches!(i.2, Sort::Plain | Sort::Graded) {
        v["PackagingID"] = json!("");
    }
    v
}

fn empty(old: &Value) -> Value {
    json!({"DataType": "ItemData", "DataVersion": 0, "GameVersion": text_of(old, "GameVersion"), "ID": "", "Quantity": 0})
}

/// One group of slots as a table: item, count, quality and packaging, or the cash in it.
fn slot_table(ui: &mut Ui, cx: &mut GameCtx, id: &str, group: &Slots, most_cash: f64) {
    let old = |v: &Value| text_of(v, "GameVersion").starts_with("0.3.");
    row_columns(ui, 530.0, group.slots.len(), |ui, range, col| {
        egui::Grid::new((id, col)).num_columns(5).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
            for t in ["#", tr("Item"), tr("Count"), tr("Quality"), tr("Packaging")] {
                ui.strong(t); // i18n-ok: translated above
            }
            ui.end_row();
            for (n, (place, v)) in range.map(|n| (n, &group.slots[n])) {
                let name = |what: &str| trf("Slot {0}: {1}", &[&(n + 1), &what]);
                ui.weak((n + 1).to_string());
                let key = format!("{id}_{n}");
                if let Some(cash) = v.get("CashBalance").and_then(Value::as_f64) {
                    ui.label(tr("Cash"));
                    let mut c = cash;
                    let r = crate::number_input::drag_sized(ui, [110.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut c).range(0.0..=most_cash).clamp_existing_to_range(false).max_decimals(2).speed(10.0));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name(tr("Cash"))));
                    if c != cash && !super::only_left(&r, cash, c, most_cash, 2) {
                        let mut new = v.clone();
                        // The game keeps it as a 32-bit number.
                        new["CashBalance"] = json!(f64::from(c as f32));
                        cx.set(place, new);
                    }
                    ui.label("");
                    ui.label("");
                    ui.end_row();
                    continue;
                }
                let id_now = text_of(v, "ID");
                let known = id_now.is_empty() || item(id_now).is_some() || v.get("PackagingID").is_some();
                let now = item_name(id_now);
                let none = tr("Empty").to_string();
                let offered: Vec<&Item> = ITEMS.iter().filter(|i| !(i.4 && old(v))).collect();
                let list: Vec<String> = std::iter::once(none.clone()).chain(offered.iter().map(|i| i.1.to_string())).collect();
                if known {
                    if let Some(to) = choice_editor_named(ui, &key, &now, &list, 210.0, &name(tr("Item"))) {
                        let to = to.as_str().unwrap_or_default();
                        match offered.iter().find(|i| i.1 == to) {
                            Some(i) => cx.set(place, entry(i, v)),
                            None => cx.set(place, empty(v)),
                        }
                    }
                } else {
                    ui.label(&now); // i18n-ok: the game's own name
                }
                let count = v.get("Quantity").and_then(Value::as_i64).unwrap_or(0);
                match stack(v).filter(|m| *m > 1) {
                    Some(most) => {
                        let mut c = count;
                        let r = crate::number_input::drag_sized(ui, [60.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut c).range(1..=most).clamp_existing_to_range(false).speed(0.1));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name(tr("Count"))));
                        if c != count {
                            let mut new = v.clone();
                            new["Quantity"] = json!(c);
                            cx.set(place, new);
                        }
                    }
                    None if count > 0 => drop(ui.label(count.to_string())),
                    None => drop(ui.label("")),
                }
                match v.get("Quality").and_then(Value::as_str) {
                    Some(q) => {
                        let list: Vec<String> = QUALITIES.iter().map(|q| q.to_string()).collect();
                        if let Some(to) = choice_editor_named(ui, &format!("{key}_q"), q, &list, 110.0, &name(tr("Quality"))) {
                            let mut new = v.clone();
                            new["Quality"] = to;
                            cx.set(place, new);
                        }
                    }
                    None => drop(ui.label("")),
                }
                match v.get("PackagingID").and_then(Value::as_str) {
                    Some(p) => {
                        let bare = tr("Not packaged").to_string();
                        let shown = |p: &str| if p.is_empty() { bare.clone() } else { PACKAGES.iter().find(|x| x.0 == p).map_or(p, |x| x.1).to_string() };
                        let list: Vec<String> = std::iter::once(bare.clone()).chain(PACKAGES.iter().map(|p| p.1.to_string())).collect();
                        if let Some(to) = choice_editor_named(ui, &format!("{key}_p"), &shown(p), &list, 130.0, &name(tr("Packaging"))) {
                            let mut new = v.clone();
                            new["PackagingID"] = json!(PACKAGES.iter().find(|p| Some(p.1) == to.as_str()).map_or("", |p| p.0));
                            cx.set(place, new);
                        }
                    }
                    None => drop(ui.label("")),
                }
                ui.end_row();
            }
        });
    });
}

/// Things that go into products: ingredients, grow and lab supplies, packaging.
fn is_material(id: &str) -> bool {
    item(id).is_some_and(|i| i.3 > 1 && matches!(i.2, Sort::Plain | Sort::Graded) && !["goldbar", "trashbag"].contains(&i.0))
}

/// Slots of `groups` that aren't full, with their full stack.
fn low(groups: &[Slots], wanted: impl Fn(&str) -> bool) -> Vec<(String, Value)> {
    let mut out = vec![];
    for (place, v) in groups.iter().flat_map(|g| &g.slots) {
        let (n, most) = (v.get("Quantity").and_then(Value::as_i64).unwrap_or(0), stack(v).unwrap_or(0));
        if n > 0 && n < most && wanted(text_of(v, "ID")) {
            let mut new = v.clone();
            new["Quantity"] = json!(most);
            out.push((place.clone(), new));
        }
    }
    out
}

fn fill_buttons(ui: &Ui, cx: &mut GameCtx, groups: &[Slots]) {
    let mut fill = |low: Vec<(String, Value)>, label: &str, tip: &str| {
        if quick_action(ui, label, tip, !low.is_empty(), tr("Every stack is full already.")) {
            for (place, v) in low {
                cx.set(&place, v);
            }
        }
    };
    let (label, tip) = (tr("Max crafting materials"), tr("Raises the ingredients, supplies and packaging you already have to a full stack."));
    fill(low(groups, is_material), label, tip);
    let (label, tip) = (tr("Max all stacks"), tr("Raises every stack you already have to the most that fits one slot."));
    fill(low(groups, |_| true), label, tip);
}

fn storages(ui: &mut Ui, cx: &mut GameCtx, title: &str, groups: &[Slots]) {
    if groups.is_empty() {
        return;
    }
    fill_buttons(ui, cx, groups);
    panel(ui, title, |ui| {
        let names: Vec<String> = groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let used = g.slots.iter().filter(|(_, v)| !text_of(v, "ID").is_empty()).count();
                format!("{}. {} ({used}/{})", i + 1, g.title, g.slots.len())
            })
            .collect();
        let sid = egui::Id::new("schedule1_storage");
        let mut at = ui.data(|d| d.get_temp::<usize>(sid)).unwrap_or(0).min(groups.len() - 1);
        if let Some(to) = choice_editor_named(ui, "schedule1_storage", &names[at], &names, 260.0, tr("Storage")) {
            at = names.iter().position(|n| Some(n.as_str()) == to.as_str()).unwrap_or(at);
            ui.data_mut(|d| d.insert_temp(sid, at));
        }
        ui.add_space(6.0);
        if groups[at].slots.iter().any(|s| cx.modified(&s.0)) {
            note_edited(ui);
        }
        slot_table(ui, cx, &format!("schedule1_{at}"), &groups[at], RACK_CASH); // i18n-ok: a widget id
    });
}

/// The storage racks and closets standing in a property.
fn racks(root: &Value) -> Vec<Slots> {
    let objects = root.get("Objects").and_then(Value::as_array).into_iter().flatten().enumerate();
    objects
        .filter(|(_, o)| text_of(o, "DataType") == "PlaceableStorageData")
        .filter_map(|(i, o)| slots(root, item_name(o.pointer("/BaseData/ItemString/ID")?.as_str()?), &format!("/Objects/{i}/BaseData/Contents/Items")))
        .collect()
}

/// Someone the player can know. Cartel people have nothing to edit.
struct Person {
    name: String,
    /// Where the relationship is, and what it holds.
    bond: Option<(String, Value)>,
    customer: bool,
    /// Where a dealer's cash is, and how much.
    cash: Option<(String, f64)>,
}

fn people(root: &Value) -> Vec<Person> {
    let mut out = vec![];
    for (i, n) in root.get("NPCs").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let Some(base) = n.get("BaseData") else { continue };
        let id = text_of(base, "ID");
        if id.is_empty() || id.starts_with("cartel") {
            continue;
        }
        let more = n.get("AdditionalDatas").and_then(Value::as_array).map_or(&[][..], |a| a);
        let named = |name: &str| more.iter().position(|m| text_of(m, "Name") == name);
        let bond = named("Relationship").and_then(|k| Some((format!("/NPCs/{i}/AdditionalDatas/{k}/Contents"), more[k].get("Contents")?.clone())));
        let dealer = base.get(RECRUITED) == Some(&Value::Bool(true));
        let cash = base.get("Cash").and_then(Value::as_f64).filter(|_| dealer).map(|c| (format!("/NPCs/{i}/BaseData/Cash"), c));
        out.push(Person { name: crate::names::humanize(id), bond, customer: named("CustomerData").is_some(), cash });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn show_people(ui: &mut Ui, cx: &mut GameCtx) {
    let all = people(cx.root);
    let friend = |p: &Person| p.bond.as_ref().and_then(|b| b.1.get("RelationDelta")?.as_f64());
    let low: Vec<String> = all
        .iter()
        .filter(|p| friend(p).is_some_and(|f| f < FRIEND) && p.bond.as_ref().is_some_and(|b| b.1.get("Unlocked") == Some(&Value::Bool(true))))
        .filter_map(|p| Some(format!("{}/RelationDelta", p.bond.as_ref()?.0)))
        .collect();
    let tip = tr("Sets the relationship with everyone you have unlocked to 5, the highest.");
    if quick_action(ui, tr("Max relationships"), tip, !low.is_empty(), tr("Everyone you have unlocked likes you as much as they can.")) {
        for p in low {
            cx.set(&p, json!(FRIEND));
        }
    }
    panel(ui, &trf("People ({0})", &[&all.len()]), |ui| {
        let q = super::screens2::filter_box(ui, "schedule1_people", tr("e.g. beth"));
        let shown: Vec<&Person> = all.iter().filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::both().show_list(ui, "schedule1_people", 520.0, |ui| {
            row_columns(ui, 420.0, shown.len(), |ui, range, col| {
                egui::Grid::new(("schedule1_people", col)).num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for t in [tr("Name"), tr("Relationship"), tr("Unlocked"), tr("Cash")] {
                        ui.strong(t); // i18n-ok: translated above
                    }
                    ui.end_row();
                    for p in &shown[range] {
                        person(ui, cx, p);
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("Relationships go from 0 to 5. Only customers can be unlocked here; suppliers and dealers come with the story."));
    });
}

fn person(ui: &mut Ui, cx: &mut GameCtx, p: &Person) {
    ui.label(&p.name); // i18n-ok: a person's name
    let Some((place, bond)) = &p.bond else {
        for _ in 0..3 {
            ui.label("");
        }
        return;
    };
    let have = bond.get("RelationDelta").and_then(Value::as_f64).unwrap_or(0.0);
    let mut v = have;
    let r = crate::number_input::drag_sized(ui, [60.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(0.0..=FRIEND).clamp_existing_to_range(false).max_decimals(2).speed(0.02));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{}, {}", p.name, tr("Relationship"))));
    if v != have && !super::only_left(&r, have, v, FRIEND, 2) {
        cx.set(&format!("{place}/RelationDelta"), json!(f64::from(v as f32)));
    }
    let on = bond.get("Unlocked") == Some(&Value::Bool(true));
    let mut now = on;
    let r = ui.add_enabled(p.customer && !on, egui::Checkbox::without_text(&mut now));
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, now, format!("{}, {}", p.name, tr("Unlocked"))));
    if now != on {
        cx.set(&format!("{place}/Unlocked"), json!(true));
        // Met directly rather than through a friend.
        cx.set(&format!("{place}/UnlockType"), json!(1));
    }
    if let Some((place, cash)) = &p.cash {
        let mut c = *cash;
        let r = crate::number_input::drag_sized(ui, [90.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut c).range(0.0..=1e9).clamp_existing_to_range(false).max_decimals(2).speed(10.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{}, {}", p.name, tr("Cash"))));
        if c != *cash && !super::only_left(&r, *cash, c, 1e9, 2) {
            cx.set(place, json!(f64::from(c as f32)));
        }
    } else {
        ui.label("");
    }
}

fn show_products(ui: &mut Ui, cx: &mut GameCtx) {
    let list = |cx: &GameCtx, key: &str| -> Vec<String> { cx.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect() };
    let (known, sale) = (list(cx, "/DiscoveredProducts"), list(cx, "/ListedProducts"));
    // Mixes carry the name the player gave them.
    let mut names: Vec<(String, String)> = vec![];
    for made in ["CreatedWeed", "CreatedMeth", "CreatedCocaine", "CreatedShrooms"] {
        for m in cx.root.get(made).and_then(Value::as_array).into_iter().flatten() {
            names.push((text_of(m, "ID").to_string(), text_of(m, "Name").to_string()));
        }
    }
    let mut rows: Vec<(String, String, String)> = vec![];
    for (i, p) in cx.root.get("ProductPrices").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let id = text_of(p, "String");
        let name = names.iter().find(|n| n.0 == id && !n.1.is_empty()).map_or_else(|| item_name(id), |n| n.1.clone());
        rows.push((name, id.to_string(), format!("{}/Int", join("/ProductPrices", &i.to_string()))));
    }
    rows.sort();
    panel(ui, &trf("Products ({0})", &[&rows.len()]), |ui| {
        egui::ScrollArea::both().show_list(ui, "schedule1_products", 520.0, |ui| {
            egui::Grid::new("schedule1_products").num_columns(4).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                for t in [tr("Product"), tr("Asking price"), tr("Discovered"), tr("Listed for sale")] {
                    ui.strong(t); // i18n-ok: translated above
                }
                ui.end_row();
                for (name, id, price) in &rows {
                    cx.label_as_is(ui, name, price);
                    let have = cx.int(price).unwrap_or(0);
                    let mut v = have;
                    let r = crate::number_input::drag_sized(ui, [70.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut v).range(1..=TOP_PRICE).clamp_existing_to_range(false).speed(0.5));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{name}, {}", tr("Asking price"))));
                    if v != have {
                        cx.set(price, json!(v));
                    }
                    let found = known.contains(id);
                    let tick = |ui: &mut Ui, cx: &mut GameCtx, key: &str, have: &[String], enabled: bool, what: &str| {
                        let on = have.contains(id);
                        let mut now = on;
                        let r = ui.add_enabled(enabled, egui::Checkbox::without_text(&mut now));
                        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, now, format!("{name}, {what}")));
                        if now != on {
                            let mut new: Vec<String> = have.iter().filter(|h| *h != id).cloned().collect();
                            if now {
                                new.push(id.clone());
                            }
                            cx.set(key, json!(new));
                        }
                    };
                    tick(ui, cx, "/DiscoveredProducts", &known, !found, tr("Discovered"));
                    tick(ui, cx, "/ListedProducts", &sale, found, tr("Listed for sale"));
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Prices go from $1 to $999. Buyers still turn down a price they find too high."));
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx, s: &Spec) {
    match s.name {
        INVENTORY => {
            let Some(group) = slots(cx.root, String::new(), "/Items") else { return };
            fill_buttons(ui, cx, std::slice::from_ref(&group));
            panel(ui, tr("Inventory"), |ui| {
                ui.weak(tr("Pick an item to fill an empty slot. The last slot holds the cash you carry."));
                ui.add_space(4.0);
                slot_table(ui, cx, "schedule1_inventory", &group, 1e9);
            });
        }
        STORAGE => {
            let n = cx.get("/Entities").and_then(Value::as_array).map_or(0, Vec::len);
            let groups: Vec<Slots> = (0..n).filter_map(|i| slots(cx.root, tr("Storage").into(), &format!("/Entities/{i}/Contents/Items"))).collect();
            storages(ui, cx, tr("Storage"), &groups);
        }
        PROPERTY => {
            let groups = racks(cx.root);
            storages(ui, cx, tr("Storage racks"), &groups);
        }
        PEOPLE => show_people(ui, cx),
        PRODUCTS => show_products(ui, cx),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(text: &str) -> Value {
        let open = crate::fmt::nested::open(text.as_bytes()).unwrap();
        serde_json::from_slice(&open.bytes).unwrap()
    }

    const EMPTY: &str = r#"{"DataType":"ItemData","DataVersion":0,"GameVersion":"0.4.7f12","ID":"","Quantity":0}"#;
    const CASH: &str = r#"{"DataType":"CashData","DataVersion":0,"GameVersion":"0.4.7f12","ID":"cash","Quantity":1,"CashBalance":12.5}"#;

    #[test]
    fn a_new_item_is_written_as_the_game_does() {
        let old = serde_json::from_str(EMPTY).unwrap();
        let new = |id: &str| entry(item(id).unwrap(), &old).to_string();
        assert_eq!(new("cuke"), r#"{"DataType":"ItemData","DataVersion":0,"GameVersion":"0.4.7f12","ID":"cuke","Quantity":20}"#);
        assert_eq!(new("acid"), r#"{"DataType":"ItemData","DataVersion":0,"GameVersion":"0.4.7f12","ID":"acid","Quantity":10}"#);
        assert_eq!(new("cocaleaf"), r#"{"DataType":"QualityItemData","DataVersion":0,"GameVersion":"0.4.7f12","ID":"cocaleaf","Quantity":20,"Quality":"Heavenly"}"#);
        assert_eq!(new("meth"), r#"{"DataType":"MethData","DataVersion":0,"GameVersion":"0.4.7f12","ID":"meth","Quantity":20,"Quality":"Heavenly","PackagingID":""}"#);
        assert_eq!(empty(&old).to_string(), EMPTY);
    }

    #[test]
    fn finds_racks_and_people() {
        let base = json!({"ItemString": "{\"ID\":\"largestoragerack\"}", "Contents": json!({"Items": [EMPTY, CASH]}).to_string()}).to_string();
        let racks = racks(&save(&json!({"Objects": [{"DataType": "PotData", "BaseData": "{\"a\":1}"}, {"DataType": "PlaceableStorageData", "BaseData": base}]}).to_string()));
        assert_eq!((racks.len(), racks[0].title.as_str(), racks[0].slots.len()), (1, "Large Storage Rack", 2));
        assert_eq!(racks[0].slots[1].0, "/Objects/1/BaseData/Contents/Items/1");
        let npc = |id: &str| json!({"BaseData": json!({"ID": id}).to_string(), "AdditionalDatas": [{"Name": "Relationship", "Contents": "{\"RelationDelta\":2.0,\"Unlocked\":false,\"UnlockType\":0}"}]});
        let all = people(&save(&json!({"NPCs": [npc("ming"), npc("cartelgoon"), npc("beth_penn")]}).to_string()));
        assert_eq!(all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Beth Penn", "Ming"]);
    }
}
