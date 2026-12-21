//! No Man's Sky: the inventories of the Exosuit, starships, multi-tools, freighter and storage
//! containers, shown below the currencies of the No Man's Sky screen. Each inventory lists its
//! items and installed technology; raw materials can be put in empty slots, raised to their
//! stack limit, and technology can be repaired and recharged.
//!
//! An inventory is `{Slots, ValidSlotIndices, Width, Height, …}`. A slot is
//! `{Type: {InventoryType}, Id, Amount, MaxAmount, DamageFactor, FullyInstalled, Index: {X, Y}}`;
//! `ValidSlotIndices` lists the unlocked cells. Technology that holds no charge stores
//! `Amount: -1`.

use super::{panel, tabs, GameCtx};
use crate::i18n::{tr, trf};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

/// Raw materials' item ids and names. Names as the game shows them; ids as stored in a slot.
pub static NAMES: &[(&str, &str)] = &[("^FUEL1", "Carbon"),("^FUEL2", "Condensed Carbon"),("^OXYGEN", "Oxygen"),("^LAUNCHSUB", "Di-hydrogen"),("^LAUNCHSUB2", "Deuterium"),("^ROCKETSUB", "Tritium"),("^LAND1", "Ferrite Dust"),("^LAND2", "Pure Ferrite"),("^LAND3", "Magnetised Ferrite"),("^SAND1", "Silicate Powder"),("^CATALYST1", "Sodium"),("^CATALYST2", "Sodium Nitrate"),("^CAVE1", "Cobalt"),("^CAVE2", "Ionised Cobalt"),("^WATER1", "Salt"),("^WATER2", "Chlorine"),("^WATERPLANT", "Cyto-phosphate"),("^YELLOW2", "Copper"),("^RED2", "Cadmium"),("^GREEN2", "Emeril"),("^BLUE2", "Indium"),("^PURPLE2", "Quartzite"),("^STELLAR2", "Chromatic Metal"),("^LUSH1", "Paraffinium"),("^DUSTY1", "Pyrite"),("^TOXIC1", "Ammonia"),("^RADIO1", "Uranium"),("^COLD1", "Dioxite"),("^HOT1", "Phosphorus"),("^LAVA1", "Basalt"),("^WATERWORLD1", "Lithium"),("^GASGIANT1", "Crystallised Helium"),("^CREATURE1", "Mordite"),("^ASTEROID1", "Silver"),("^ASTEROID2", "Gold"),("^ASTEROID3", "Platinum"),("^EX_YELLOW", "Activated Copper"),("^EX_RED", "Activated Cadmium"),("^EX_GREEN", "Activated Emeril"),("^EX_BLUE", "Activated Indium"),("^EX_PURPLE", "Activated Quartzite"),("^PLANT_TOXIC", "Fungal Mould"),("^PLANT_SNOW", "Frost Crystal"),("^PLANT_RADIO", "Gamma Root"),("^PLANT_DUST", "Cactus Flesh"),("^PLANT_HOT", "Solanium"),("^PLANT_LUSH", "Star Bulb"),("^PLANT_CAVE", "Marrow Bulb"),("^PLANT_WATER", "Kelp Sac"),("^PLANT_POOP", "Faecium"),("^RUINSUB", "Polished Stone"),("^ROBOT2", "Atlantideum"),("^SPACEGUNK1", "Residual Goop"),("^SPACEGUNK2", "Runaway Mould"),("^SPACEGUNK3", "Rusted Metal"),("^SPACEGUNK4", "Living Slime"),("^SPACEGUNK5", "Viscous Fluids"),("^AF_METAL", "Tainted Metal"),("^BUI_SCRAP", "Void Mote"),("^SPECIAL_POOP", "Hexite"),("^SUNGOLD", "Liquid Sun"),("^SOULFRAG", "Fragmented Qualia"),("^SQUIDFRAG", "Shattered Qualia"),("^WORMDUST", "Cursed Dust"),("^TIMEDUST", "Somnal Dust"),("^TIMEMILK", "Ancestral Memories"),("^SWARMDUST", "Corrupted Ichor"),("^ASTBELT1", "Comet Dust"),("^HULK1", "Isotopic Dust"),("^SLIMEPOST1", "Gelatinous Fibres")];

/// The plain elements, refined metals and harvested plants (not story, salvage or junk items):
/// the materials "Max crafting materials" raises and "Add material" offers.
pub static RAW: &[&str] = &["^FUEL1", "^FUEL2", "^OXYGEN", "^LAUNCHSUB", "^LAUNCHSUB2", "^ROCKETSUB", "^LAND1", "^LAND2", "^LAND3", "^SAND1", "^CATALYST1", "^CATALYST2", "^CAVE1", "^CAVE2", "^WATER1", "^WATER2", "^WATERPLANT", "^YELLOW2", "^RED2", "^GREEN2", "^BLUE2", "^PURPLE2", "^STELLAR2", "^LUSH1", "^DUSTY1", "^TOXIC1", "^RADIO1", "^COLD1", "^HOT1", "^LAVA1", "^WATERWORLD1", "^GASGIANT1", "^CREATURE1", "^ASTEROID1", "^ASTEROID2", "^ASTEROID3", "^EX_YELLOW", "^EX_RED", "^EX_GREEN", "^EX_BLUE", "^EX_PURPLE", "^PLANT_TOXIC", "^PLANT_SNOW", "^PLANT_RADIO", "^PLANT_DUST", "^PLANT_HOT", "^PLANT_LUSH", "^PLANT_CAVE", "^PLANT_WATER", "^PLANT_POOP"];

/// The stack limit of raw materials since the NEXT update, used when the inventory holds no
/// material stack to read it from.
const SUBSTANCE_CAP: i64 = 9999;

/// Display name of a slot's item: the material's name, or its id without the `^` and the
/// procedural seed (`^UP_HAZX#36993` → `UP_HAZX`).
pub fn item_name(id: &str) -> String {
    match NAMES.iter().find(|(i, _)| *i == id) {
        Some((_, n)) => (*n).to_string(),
        None => id.trim_start_matches('^').split('#').next().unwrap_or(id).to_string(),
    }
}

/// Kinds of slot and the key of a slot's cell, as the save stores them.
static SUBSTANCE: &str = "Substance";
static TECHNOLOGY: &str = "Technology";
static INDEX: &str = "Index";

fn kind(slot: &Value) -> &str {
    slot.pointer("/Type/InventoryType").and_then(Value::as_str).unwrap_or("")
}

fn cell(v: &Value) -> Option<(i64, i64)> {
    Some((v.get("X")?.as_i64()?, v.get("Y")?.as_i64()?))
}

/// Unlocked cells of the inventory at `inv` that hold nothing, top row first.
pub fn free_cells(inv: &Value) -> Vec<(i64, i64)> {
    let used: Vec<(i64, i64)> = inv.get("Slots").and_then(Value::as_array).into_iter().flatten().filter_map(|s| cell(s.get(INDEX)?)).collect();
    let mut free: Vec<(i64, i64)> = inv.get("ValidSlotIndices").and_then(Value::as_array).into_iter().flatten().filter_map(cell).filter(|c| !used.contains(c)).collect();
    free.sort_by_key(|&(x, y)| (y, x));
    free.dedup();
    free
}

/// The stack limit a raw material gets in this inventory: the one stored with the material
/// stacks already in it.
pub fn substance_cap(inv: &Value) -> i64 {
    inv.get("Slots")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|s| kind(s) == SUBSTANCE)
        .filter_map(|s| s.get("MaxAmount")?.as_i64())
        .filter(|&m| m > 0)
        .max()
        .unwrap_or(SUBSTANCE_CAP)
}

/// The inventory's slot list with a new stack of `id` in its first empty cell, or `None` when
/// every unlocked cell is taken. The new slot copies the fields of a stack already there, so it
/// has whatever extra fields this game version stores.
pub fn with_material(inv: &Value, id: &str, amount: i64) -> Option<Value> {
    let (x, y) = *free_cells(inv).first()?;
    let cap = substance_cap(inv);
    let mut slots = inv.get("Slots").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut slot = slots.iter().find(|s| kind(s) == SUBSTANCE).or_else(|| slots.first()).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let o = slot.as_object_mut()?;
    o.insert("Type".into(), json!({"InventoryType": SUBSTANCE}));
    o.insert("Id".into(), json!(id));
    o.insert("Amount".into(), json!(amount.clamp(1, cap)));
    o.insert("MaxAmount".into(), json!(cap));
    o.insert("DamageFactor".into(), json!(0.0));
    o.insert("FullyInstalled".into(), json!(true));
    if o.contains_key("AddedAutomatically") {
        o.insert("AddedAutomatically".into(), json!(false));
    }
    o.insert(INDEX.into(), json!({"X": x, "Y": y}));
    slots.push(slot);
    Some(Value::Array(slots))
}

/// The edits "Max crafting materials" makes in the inventory at `p`.
pub fn max_edits(root: &Value, p: &str) -> Vec<(String, Value)> {
    let Some(Value::Array(slots)) = root.pointer(&format!("{p}/Slots")) else { return vec![] };
    slots
        .iter()
        .enumerate()
        .filter(|(_, s)| kind(s) == SUBSTANCE && s.get("Id").and_then(Value::as_str).is_some_and(|id| RAW.contains(&id)))
        .filter_map(|(i, s)| {
            let max = s.get("MaxAmount")?.as_i64()?;
            (max > 0 && s.get("Amount")?.as_i64()? < max).then(|| (format!("{p}/Slots/{i}/Amount"), Value::from(max)))
        })
        .collect()
}

/// The edits "Repair and recharge technology" makes in the inventory at `p`: damage cleared,
/// unfinished technology marked installed, and charge (where the technology holds one, that is
/// `Amount` is not -1) filled to `MaxAmount`.
pub fn repair_edits(root: &Value, p: &str) -> Vec<(String, Value)> {
    let Some(Value::Array(slots)) = root.pointer(&format!("{p}/Slots")) else { return vec![] };
    let mut out = vec![];
    for (i, s) in slots.iter().enumerate().filter(|(_, s)| kind(s) == TECHNOLOGY) {
        let at = |k: &str| format!("{p}/Slots/{i}/{k}");
        if s.get("DamageFactor").and_then(Value::as_f64).is_some_and(|d| d != 0.0) {
            out.push((at("DamageFactor"), json!(0.0)));
        }
        if s.get("FullyInstalled") == Some(&Value::Bool(false)) {
            out.push((at("FullyInstalled"), Value::Bool(true)));
        }
        if let (Some(a), Some(m)) = (s.get("Amount").and_then(Value::as_i64), s.get("MaxAmount").and_then(Value::as_i64)) {
            if a >= 0 && a < m {
                out.push((at("Amount"), Value::from(m)));
            }
        }
    }
    out
}

/// Where the player's state is: the save's root, or `/BaseContext` in saves made since the
/// game keeps expedition and normal play apart.
pub fn player(root: &Value) -> String {
    if root.pointer("/BaseContext/PlayerStateData").is_some() {
        "/BaseContext/PlayerStateData".into()
    } else {
        "/PlayerStateData".into()
    }
}

/// An inventory that exists in this save (it has unlocked cells or holds something).
fn present(root: &Value, p: &str) -> bool {
    root.pointer(p).is_some_and(|v| {
        let n = |k: &str| v.get(k).and_then(Value::as_array).map_or(0, Vec::len);
        n("ValidSlotIndices") + n("Slots") > 0
    })
}

/// One group of inventories (a tab of the screen): `(label, pointer, holds items)`.
type Group = Vec<(String, String, bool)>;

fn exosuit(root: &Value, p: &str) -> Group {
    [(tr("General"), "Inventory", true), (tr("Cargo"), "Inventory_Cargo", true), (tr("Technology"), "Inventory_TechOnly", false)]
        .into_iter()
        .map(|(l, k, items)| (l.to_string(), format!("{p}/{k}"), items))
        .filter(|(_, ptr, _)| present(root, ptr))
        .collect()
}

/// Owned starships `(name, index)`: the slots with a name or something in them.
fn ships(root: &Value, p: &str) -> Vec<(String, usize)> {
    let Some(Value::Array(a)) = root.pointer(&format!("{p}/ShipOwnership")) else { return vec![] };
    a.iter()
        .enumerate()
        .filter(|(i, s)| {
            let named = s.get("Name").and_then(Value::as_str).is_some_and(|n| !n.trim().is_empty());
            named || ["Inventory", "Inventory_Cargo", "Inventory_TechOnly"].iter().any(|k| present(root, &format!("{p}/ShipOwnership/{i}/{k}")))
        })
        .map(|(i, s)| {
            let name = s.get("Name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty());
            (name.map_or_else(|| trf("Starship {0}", &[&(i + 1)]), str::to_string), i)
        })
        .collect()
}

fn ship_group(root: &Value, p: &str, i: usize) -> Group {
    [(tr("General"), "Inventory", true), (tr("Cargo"), "Inventory_Cargo", true), (tr("Technology"), "Inventory_TechOnly", false)]
        .into_iter()
        .map(|(l, k, items)| (l.to_string(), format!("{p}/ShipOwnership/{i}/{k}"), items))
        .filter(|(_, ptr, _)| present(root, ptr))
        .collect()
}

/// Owned multi-tools `(name, pointer of its technology)`.
fn multitools(root: &Value, p: &str) -> Vec<(String, String)> {
    let out: Vec<(String, String)> = match root.pointer(&format!("{p}/Multitools")) {
        Some(Value::Array(a)) => (0..a.len())
            .map(|i| format!("{p}/Multitools/{i}"))
            .filter(|m| present(root, &format!("{m}/Store")))
            .enumerate()
            .map(|(n, m)| {
                let name = root.pointer(&format!("{m}/Name")).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                (name.map_or_else(|| trf("Multi-tool {0}", &[&(n + 1)]), str::to_string), format!("{m}/Store"))
            })
            .collect(),
        _ => vec![],
    };
    if out.is_empty() && present(root, &format!("{p}/WeaponInventory")) {
        return vec![(tr("Multi-tool").to_string(), format!("{p}/WeaponInventory"))];
    }
    out
}

fn freighter(root: &Value, p: &str) -> Group {
    [(tr("General"), "FreighterInventory", true), (tr("Technology"), "FreighterInventory_TechOnly", false)]
        .into_iter()
        .map(|(l, k, items)| (l.to_string(), format!("{p}/{k}"), items))
        .filter(|(_, ptr, _)| present(root, ptr))
        .collect()
}

fn storage(root: &Value, p: &str) -> Group {
    let mut out: Group = (1..=10).map(|n| (trf("Storage container {0}", &[&n]), format!("{p}/Chest{n}Inventory"), true)).collect();
    out.push((tr("Ingredient storage").to_string(), format!("{p}/CookingIngredientsInventory"), true));
    out.retain(|(_, ptr, _)| present(root, ptr));
    out
}

/// Every inventory of the save: the Exosuit's, every ship's, every multi-tool's, the
/// freighter's and every storage container's.
pub fn all_inventories(root: &Value) -> Vec<String> {
    let p = player(root);
    let mut out: Vec<String> = exosuit(root, &p).into_iter().map(|(_, ptr, _)| ptr).collect();
    for (_, i) in ships(root, &p) {
        out.extend(ship_group(root, &p, i).into_iter().map(|(_, ptr, _)| ptr));
    }
    out.extend(multitools(root, &p).into_iter().map(|(_, ptr)| ptr));
    out.extend(freighter(root, &p).into_iter().map(|(_, ptr, _)| ptr));
    out.extend(storage(root, &p).into_iter().map(|(_, ptr, _)| ptr));
    out
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let p = player(cx.root);
    // The quick actions act on the whole save; each inventory also has its own buttons.
    let invs = all_inventories(cx.root);
    let max: Vec<(String, Value)> = invs.iter().flat_map(|i| max_edits(cx.root, i)).collect();
    let repair: Vec<(String, Value)> = invs.iter().flat_map(|i| repair_edits(cx.root, i)).collect();
    if !max.is_empty() && super::quick_button(ui, tr("Max crafting materials"), tr("Raises every raw material you hold in every inventory of the save (elements, refined metals, plants) to the stack limit stored with that stack. Story items, salvage and junk are left alone.")) {
        for (ptr, v) in max {
            cx.set(&ptr, v);
        }
    }
    if !repair.is_empty() && super::quick_button(ui, tr("Repair and recharge technology"), tr("Repairs every damaged or unfinished technology in every inventory of the save and fills the charge of those that hold one.")) {
        for (ptr, v) in repair {
            cx.set(&ptr, v);
        }
    }
    let exo = exosuit(cx.root, &p);
    if !exo.is_empty() {
        panel(ui, "Exosuit", |ui| group(ui, cx, "nms_exo", &exo));
    }
    let owned = ships(cx.root, &p);
    if !owned.is_empty() {
        panel(ui, "Starships", |ui| {
            let names: Vec<String> = owned.iter().map(|(n, _)| n.clone()).collect();
            let primary = cx.int(&format!("{p}/PrimaryShip")).and_then(|i| owned.iter().position(|(_, s)| *s as i64 == i)).unwrap_or(0);
            let k = pick(ui, "nms_ship", &names, primary);
            ui.add_space(4.0);
            group(ui, cx, &format!("nms_ship_{k}"), &ship_group(cx.root, &p, owned[k].1));
        });
    }
    let tools = multitools(cx.root, &p);
    if !tools.is_empty() {
        panel(ui, "Multi-tools", |ui| {
            let names: Vec<String> = tools.iter().map(|(n, _)| n.clone()).collect();
            let k = pick(ui, "nms_tool", &names, 0);
            ui.add_space(4.0);
            inventory(ui, cx, &format!("nms_tool_{k}"), &tools[k].1, false);
        });
    }
    let fr = freighter(cx.root, &p);
    if !fr.is_empty() {
        panel(ui, "Freighter", |ui| group(ui, cx, "nms_freighter", &fr));
    }
    let st = storage(cx.root, &p);
    if !st.is_empty() {
        panel(ui, "Storage", |ui| {
            let names: Vec<String> = st.iter().map(|(n, _, _)| n.clone()).collect();
            let k = pick(ui, "nms_chest", &names, 0);
            ui.add_space(4.0);
            inventory(ui, cx, &format!("nms_chest_{k}"), &st[k].1, true);
        });
    }
}

/// A drop-down to choose one of several ships, tools or containers; returns the one chosen.
fn pick(ui: &mut Ui, id: &str, names: &[String], default: usize) -> usize {
    let key = ui.make_persistent_id(id);
    let mut k = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(default).min(names.len().saturating_sub(1));
    if names.len() > 1 {
        egui::ComboBox::from_id_salt(id).selected_text(names[k].as_str()).show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(&mut k, i, n.as_str());
            }
        });
    }
    ui.data_mut(|d| d.insert_temp(key, k));
    k
}

fn group(ui: &mut Ui, cx: &mut GameCtx, id: &str, invs: &[(String, String, bool)]) {
    if invs.is_empty() {
        return;
    }
    let names: Vec<String> = invs.iter().map(|(n, _, _)| n.clone()).collect();
    let k = if names.len() > 1 { tabs(ui, id, &names) } else { 0 };
    let (_, ptr, items) = &invs[k];
    inventory(ui, cx, &format!("{id}_{k}"), ptr, *items);
}

/// One inventory: its stacks and technology, with the buttons that act on it.
fn inventory(ui: &mut Ui, cx: &mut GameCtx, id: &str, p: &str, items: bool) {
    let Some(inv) = cx.get(p).cloned() else { return };
    let slots = inv.get("Slots").and_then(Value::as_array).cloned().unwrap_or_default();
    let cells = inv.get("ValidSlotIndices").and_then(Value::as_array).map_or(0, Vec::len);
    let free = free_cells(&inv);
    ui.weak(trf("{0} of {1} slots used", &[&(cells.saturating_sub(free.len())), &cells]));
    let max = max_edits(cx.root, p);
    let repair = repair_edits(cx.root, p);
    ui.horizontal_wrapped(|ui| {
        if !max.is_empty() && ui.button(tr("Max crafting materials")).on_hover_text(tr("Raises every raw material in this inventory that you already hold (elements, refined metals, plants) to the stack limit stored with that stack. Story items, salvage and junk are left alone.")).clicked() {
            for (ptr, v) in max_edits(cx.root, p) {
                cx.set(&ptr, v);
            }
        }
        if !repair.is_empty() && ui.button(tr("Repair and recharge technology")).on_hover_text(tr("Repairs every damaged or unfinished technology in this inventory and fills the charge of those that hold one.")).clicked() {
            for (ptr, v) in repair_edits(cx.root, p) {
                cx.set(&ptr, v);
            }
        }
    });
    if items {
        add_material(ui, cx, id, p, &inv, !free.is_empty());
    }
    let mut stacks: Vec<(String, String)> = vec![];
    let mut tech: Vec<(String, String, bool)> = vec![];
    for (i, s) in slots.iter().enumerate() {
        let name = item_name(s.get("Id").and_then(Value::as_str).unwrap_or(""));
        let amount = format!("{p}/Slots/{i}/Amount");
        if kind(s) == TECHNOLOGY {
            let damaged = s.get("DamageFactor").and_then(Value::as_f64).is_some_and(|d| d != 0.0) || s.get("FullyInstalled") == Some(&Value::Bool(false));
            let charged = s.get("Amount").and_then(Value::as_i64).is_some_and(|a| a >= 0) && s.get("MaxAmount").and_then(Value::as_i64).is_some_and(|m| m > 0);
            tech.push((name, if charged { amount } else { String::new() }, damaged));
        } else {
            stacks.push((name, amount));
        }
    }
    stacks.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    tech.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    if !stacks.is_empty() {
        ui.add_space(6.0);
        ui.strong(tr("Items"));
        // In columns where the window is wide, as the other inventory lists are.
        super::row_columns(ui, 380.0, stacks.len(), |ui, range, col| {
            egui::Grid::new((id, "items_grid", col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (name, ptr) in &stacks[range] {
                    cx.label(ui, name, ptr);
                    ui.horizontal(|ui| cx.editor(ui, ptr, 110.0));
                    ui.end_row();
                }
            });
        });
    }
    if !tech.is_empty() {
        ui.add_space(6.0);
        ui.strong(tr("Technology"));
        super::row_columns(ui, 380.0, tech.len(), |ui, range, col| {
            egui::Grid::new((id, "tech_grid", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (name, ptr, damaged) in &tech[range] {
                    ui.label(name.as_str()); // i18n-ok: a name or value from the save, or already translated
                    if ptr.is_empty() {
                        ui.label("");
                    } else {
                        ui.horizontal(|ui| cx.editor_named(ui, ptr, 80.0, name));
                    }
                    if *damaged {
                        ui.weak(tr("Damaged"));
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("The number beside a technology is its charge; the ones without a number hold none."));
    }
    if stacks.is_empty() && tech.is_empty() {
        ui.weak(tr("This inventory is empty."));
    }
}

/// "Add material": puts a new stack of a raw material in the first empty slot.
fn add_material(ui: &mut Ui, cx: &mut GameCtx, id: &str, p: &str, inv: &Value, room: bool) {
    let cap = substance_cap(inv);
    let mut list: Vec<(&str, &str)> = NAMES.iter().copied().filter(|(i, _)| RAW.contains(i)).collect();
    list.sort_by_key(|(_, n)| *n);
    let key = ui.make_persistent_id((id, "add"));
    let (mut k, mut count) = ui.data(|d| d.get_temp::<(usize, i64)>(key)).unwrap_or((0, cap));
    k = k.min(list.len() - 1);
    let mut add = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Add material:"));
        egui::ComboBox::from_id_salt((id, "add_pick")).selected_text(list[k].1).show_ui(ui, |ui| {
            for (i, (_, n)) in list.iter().enumerate() {
                ui.selectable_value(&mut k, i, *n);
            }
        });
        ui.add(egui::DragValue::new(&mut count).range(1..=cap));
        add = ui
            .add_enabled(room, egui::Button::new(tr("Add")))
            .on_hover_text(tr("Puts a new stack in the first empty slot of this inventory."))
            .on_disabled_hover_text(tr("Every unlocked slot of this inventory is in use."))
            .clicked();
    });
    ui.data_mut(|d| d.insert_temp(key, (k, count)));
    if add {
        if let Some(slots) = with_material(inv, list[k].0, count) {
            cx.set(&format!("{p}/Slots"), slots);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv() -> Value {
        json!({
            "Slots": [
                {"Type": {"InventoryType": "Substance"}, "Id": "^FUEL1", "Amount": 10, "MaxAmount": 9999, "DamageFactor": 0.0, "FullyInstalled": true, "Index": {"X": 0, "Y": 0}},
                {"Type": {"InventoryType": "Substance"}, "Id": "^TIMEMILK", "Amount": 3, "MaxAmount": 9999, "DamageFactor": 0.0, "FullyInstalled": true, "Index": {"X": 1, "Y": 0}},
                {"Type": {"InventoryType": "Technology"}, "Id": "^ENERGY", "Amount": 40, "MaxAmount": 100, "DamageFactor": 0.5, "FullyInstalled": false, "Index": {"X": 2, "Y": 0}},
                {"Type": {"InventoryType": "Technology"}, "Id": "^SHIPGUN1", "Amount": -1, "MaxAmount": 100, "DamageFactor": 0.0, "FullyInstalled": true, "Index": {"X": 0, "Y": 1}}
            ],
            "ValidSlotIndices": [{"X": 0, "Y": 0}, {"X": 1, "Y": 0}, {"X": 2, "Y": 0}, {"X": 1, "Y": 1}, {"X": 0, "Y": 1}, {"X": 0, "Y": 2}],
            "Width": 3, "Height": 3
        })
    }

    #[test]
    fn free_cells_are_the_unlocked_empty_ones_top_row_first() {
        assert_eq!(free_cells(&inv()), vec![(1, 1), (0, 2)]);
    }

    #[test]
    fn a_material_goes_in_the_first_empty_slot_with_the_inventory_stack_limit() {
        let slots = with_material(&inv(), "^LAND1", 50_000).unwrap();
        let a = slots.as_array().unwrap();
        assert_eq!(a.len(), 5);
        assert_eq!(a[4], json!({"Type": {"InventoryType": "Substance"}, "Id": "^LAND1", "Amount": 9999, "MaxAmount": 9999, "DamageFactor": 0.0, "FullyInstalled": true, "Index": {"X": 1, "Y": 1}}));
        // The stacks already there are untouched.
        assert_eq!(a[..4], inv()["Slots"].as_array().unwrap()[..]);
    }

    #[test]
    fn a_full_inventory_takes_no_new_material() {
        let mut v = inv();
        v["ValidSlotIndices"] = json!([{"X": 0, "Y": 0}, {"X": 1, "Y": 0}]);
        assert!(with_material(&v, "^LAND1", 5).is_none());
    }

    #[test]
    fn max_raises_only_raw_materials() {
        let root = json!({"I": inv()});
        assert_eq!(max_edits(&root, "/I"), vec![("/I/Slots/0/Amount".to_string(), json!(9999))]);
    }

    #[test]
    fn repair_clears_damage_and_fills_charge_but_leaves_chargeless_technology() {
        let root = json!({"I": inv()});
        assert_eq!(
            repair_edits(&root, "/I"),
            vec![
                ("/I/Slots/2/DamageFactor".to_string(), json!(0.0)),
                ("/I/Slots/2/FullyInstalled".to_string(), json!(true)),
                ("/I/Slots/2/Amount".to_string(), json!(100)),
            ]
        );
    }

    #[test]
    fn names_drop_the_caret_and_seed() {
        assert_eq!(item_name("^FUEL1"), "Carbon");
        assert_eq!(item_name("^UP_HAZX#36993"), "UP_HAZX");
    }

    /// Public sample saves (not in the repository): `NMS_SAMPLES=<folder with save*.hg>`.
    /// A material added to an empty slot and technology repaired survive a save and reopen, and
    /// nothing else in the save changes.
    #[test]
    #[ignore]
    fn public_samples_take_new_materials_and_repairs() {
        let Ok(dir) = std::env::var("NMS_SAMPLES") else { return };
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("save") && name.ends_with(".hg")) {
                continue;
            }
            let raw = std::fs::read(e.path()).unwrap();
            let mut d = crate::formats::decode(&raw);
            let crate::formats::Content::Json { value, .. } = &mut d.content else { panic!("{name} is not JSON") };
            let p = player(value);
            // The first inventory with room for a material.
            let mut groups = exosuit(value, &p);
            groups.extend(freighter(value, &p));
            groups.extend(storage(value, &p));
            let Some((_, inv_p, _)) = groups.into_iter().find(|(_, ip, items)| *items && !free_cells(value.pointer(ip).unwrap()).is_empty()) else { continue };
            let before = value.clone();
            let slots = with_material(value.pointer(&inv_p).unwrap(), "^LAND1", 123).unwrap();
            *value.pointer_mut(&format!("{inv_p}/Slots")).unwrap() = slots.clone();
            let ships = ships(value, &p);
            let mut repairs = vec![];
            for (_, i) in &ships {
                for (_, ip, _) in ship_group(value, &p, *i) {
                    repairs.extend(repair_edits(value, &ip));
                }
            }
            for (ptr, v) in &repairs {
                *value.pointer_mut(ptr).unwrap() = v.clone();
            }
            let edited = value.clone();
            let out = crate::formats::encode(&d.layers, &d.content).unwrap();
            let back = crate::formats::decode(&out);
            let crate::formats::Content::Json { value: v2, .. } = &back.content else { panic!() };
            assert_eq!(v2, &edited, "{name}");
            assert_eq!(v2.pointer(&format!("{inv_p}/Slots")).unwrap(), &slots, "{name}");
            // Only the slot list and the repaired values differ from the original.
            let mut undo = v2.clone();
            *undo.pointer_mut(&format!("{inv_p}/Slots")).unwrap() = before.pointer(&format!("{inv_p}/Slots")).unwrap().clone();
            for (ptr, _) in &repairs {
                *undo.pointer_mut(ptr).unwrap() = before.pointer(ptr).unwrap().clone();
            }
            assert_eq!(undo, before, "{name}");
            n += 1;
        }
        assert!(n > 0);
    }
}
