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
        None => {
            let id = id.trim_start_matches('^').split('#').next().unwrap_or(id);
            // An id without a name reads better in words: `PROC_LOOT` is "Proc loot".
            item(id).map_or_else(|| super::words(&id.to_lowercase()), |i| i.name.to_string())
        }
    }
}

/// An item that isn't a raw material. `stack` is its stack size before the inventory's
/// multiplier, for the crafted products and trade goods that can be added.
struct Item {
    id: &'static str,
    name: &'static str,
    stack: Option<i64>,
}

/// Products, trade goods, technology, upgrades, food and curiosities, sorted by id.
fn items() -> &'static [Item] {
    static T: std::sync::OnceLock<Vec<Item>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let rows = crate::packed_text!("fmt/data/nms_items.tsv").lines().filter(|l| !l.starts_with('#'));
        rows.filter_map(|l| {
            let mut c = l.split('\t');
            Some(Item { id: c.next()?, name: c.next()?, stack: c.next().and_then(|n| n.parse().ok()) })
        })
        .collect()
    })
}

fn item(id: &str) -> Option<&'static Item> {
    items().binary_search_by(|i| i.id.cmp(id)).ok().map(|i| &items()[i])
}

/// Kinds of slot and the key of a slot's cell, as the save stores them.
static SUBSTANCE: &str = "Substance";
static PRODUCT: &str = "Product";
static TECHNOLOGY: &str = "Technology";
static INDEX: &str = "Index";
static SIDES: (&str, &str) = ("Width", "Height");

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
        .filter(|m| (1..=i32::MAX as i64).contains(m))
        .max()
        .unwrap_or(SUBSTANCE_CAP)
}

/// The stack limit a product gets in this inventory. The game multiplies each item's own stack
/// size by a number that depends on the inventory and the difficulty; it is read off the
/// products already there, and is 1 when there are none.
fn product_cap(inv: &Value, stack: i64) -> i64 {
    let slots = inv.get("Slots").and_then(Value::as_array);
    let times = slots.into_iter().flatten().filter(|s| kind(s) == PRODUCT).filter_map(|s| {
        let own = item(s.get("Id")?.as_str()?.trim_start_matches('^'))?.stack?;
        let max = s.get("MaxAmount")?.as_i64()?;
        (max > 0 && max % own == 0).then_some(max / own)
    });
    stack.saturating_mul(times.min().unwrap_or(1)).clamp(1, i32::MAX as i64)
}

/// What can be added to an inventory: `(name, id, whether it is a product, stack limit there)`, A to Z.
fn addable(inv: &Value) -> Vec<(&'static str, &'static str, bool, i64)> {
    let raw = substance_cap(inv);
    let mut list: Vec<_> = NAMES.iter().filter(|(i, _)| RAW.contains(i)).map(|(i, n)| (*n, *i, false, raw)).collect();
    list.extend(items().iter().filter_map(|i| Some((i.name, i.id, true, product_cap(inv, i.stack?)))));
    list.sort();
    list
}

/// Cells of the inventory's grid that aren't unlocked, added after the unlocked ones; `None` when
/// all are.
fn all_cells(inv: &Value) -> Option<Value> {
    let side = |k: &str| inv.get(k).and_then(Value::as_i64).filter(|n| (1..=20).contains(n));
    let (w, h) = (side(SIDES.0)?, side(SIDES.1)?);
    let mut cells = inv.get("ValidSlotIndices")?.as_array()?.clone();
    let have: Vec<(i64, i64)> = cells.iter().filter_map(cell).collect();
    let more: Vec<Value> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|c| !have.contains(c)).map(|(x, y)| json!({"X": x, "Y": y})).collect();
    if more.is_empty() || have.is_empty() {
        return None;
    }
    cells.extend(more);
    Some(Value::Array(cells))
}

/// The inventory's slot list with a new stack of `id` in its first empty cell, or `None` when
/// every unlocked cell is taken. The new slot copies the fields of a stack already there, so it
/// has whatever extra fields this game version stores.
fn with_item(inv: &Value, id: &str, product: bool, cap: i64, amount: i64) -> Option<Value> {
    let (x, y) = *free_cells(inv).first()?;
    let of = if product { PRODUCT } else { SUBSTANCE };
    let mut slots = inv.get("Slots").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut slot = slots.iter().find(|s| kind(s) == of).or_else(|| slots.first()).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let o = slot.as_object_mut()?;
    o.insert("Type".into(), json!({"InventoryType": of}));
    o.insert("Id".into(), json!(format!("^{}", id.trim_start_matches('^'))));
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

/// Where the player's state is: the save's root, or in saves made since the game keeps
/// expedition and normal play apart, `/BaseContext` or, while `ActiveContext` says an
/// expedition is being played, `/ExpeditionContext`.
pub fn player(root: &Value) -> String {
    let expedition = root.get("ActiveContext").and_then(Value::as_str) == Some("Season");
    if expedition && root.pointer("/ExpeditionContext/PlayerStateData").is_some() {
        "/ExpeditionContext/PlayerStateData".into()
    } else if root.pointer("/BaseContext/PlayerStateData").is_some() {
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

/// The multi-tool in hand is kept a second time as `WeaponInventory`: the same edits for it,
/// from `from` on in the edits, where the two hold the same.
fn keep_tool_in_hand(cx: &mut GameCtx, p: &str, from: usize) {
    let Some(active) = cx.int(&format!("{p}/ActiveMultioolIndex")) else { return };
    let tool = format!("{p}/Multitools/{active}/Store/");
    let more: Vec<(String, Value)> = cx.edits[from..]
        .iter()
        .filter_map(|(ptr, v)| {
            let there = format!("{p}/WeaponInventory/{}", ptr.strip_prefix(&tool)?);
            (cx.root.pointer(&there)? == cx.root.pointer(ptr)?).then(|| (there, v.clone()))
        })
        .collect();
    cx.edits.extend(more);
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let p = player(cx.root);
    let before = cx.edits.len();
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
            let invs = ship_group(cx.root, &p, owned[k].1);
            class_pick(ui, cx, &format!("nms_ship_class_{k}"), &invs.iter().map(|i| i.1.as_str()).collect::<Vec<_>>());
            group(ui, cx, &format!("nms_ship_{k}"), &invs);
        });
    }
    let tools = multitools(cx.root, &p);
    if !tools.is_empty() {
        panel(ui, "Multi-tools", |ui| {
            let names: Vec<String> = tools.iter().map(|(n, _)| n.clone()).collect();
            let k = pick(ui, "nms_tool", &names, 0);
            ui.add_space(4.0);
            class_pick(ui, cx, &format!("nms_tool_class_{k}"), &[tools[k].1.as_str()]);
            inventory(ui, cx, &format!("nms_tool_{k}"), &tools[k].1, false);
        });
    }
    let fr = freighter(cx.root, &p);
    if !fr.is_empty() {
        panel(ui, "Freighter", |ui| {
            class_pick(ui, cx, "nms_freighter_class", &fr.iter().map(|i| i.1.as_str()).collect::<Vec<_>>());
            group(ui, cx, "nms_freighter", &fr);
        });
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
    keep_tool_in_hand(cx, &p, before);
}

/// A drop-down to choose one of several ships, tools or containers; returns the one chosen.
fn pick(ui: &mut Ui, id: &str, names: &[String], default: usize) -> usize {
    let key = ui.make_persistent_id(id);
    let mut k = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(default).min(names.len().saturating_sub(1));
    if names.len() > 1 {
        egui::ComboBox::from_id_salt(id).selected_text(names[k].as_str()).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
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
        if let Some(cells) = all_cells(&inv) {
            if ui.button(tr("Unlock all slots")).on_hover_text(tr("Unlocks the slots still missing from this inventory's grid.")).clicked() {
                cx.set(&format!("{p}/ValidSlotIndices"), cells);
            }
        }
    });
    if items {
        add_item(ui, cx, id, p, &inv, !free.is_empty());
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
    let edits = cx.edits.len();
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
    keep_amounts(cx, edits, &slots, p);
    if stacks.is_empty() && tech.is_empty() {
        ui.weak(tr("This inventory is empty."));
    }
}

/// Keeps the amounts typed since edit number `from` between 0 and the slot's own limit (or what
/// the slot held, when that was more).
fn keep_amounts(cx: &mut GameCtx, from: usize, slots: &[Value], p: &str) {
    for i in from..cx.edits.len() {
        let slot = cx.edits[i].0.strip_prefix(&format!("{p}/Slots/")).and_then(|t| t.strip_suffix("/Amount")?.parse::<usize>().ok());
        let Some(slot) = slot.and_then(|n| slots.get(n)) else { continue };
        let num = |k: &str| slot.get(k).and_then(Value::as_i64).unwrap_or(0);
        let was = cx.baseline.pointer(&cx.edits[i].0).and_then(Value::as_i64).unwrap_or(0);
        if let Some(n) = cx.edits[i].1.as_i64() {
            let kept = if n == was { n } else { n.clamp(0, num("MaxAmount").max(num("Amount")).max(0)) };
            cx.edits[i].1 = Value::from(kept);
        }
    }
}

/// "Add item": puts a new stack of a raw material, crafted product or trade good in the first
/// empty slot.
fn add_item(ui: &mut Ui, cx: &mut GameCtx, id: &str, p: &str, inv: &Value, room: bool) {
    let list = addable(inv);
    let names: Vec<String> = list.iter().map(|i| i.0.to_string()).collect();
    let key = ui.make_persistent_id((id, "add"));
    let (mut k, mut count) = ui.data(|d| d.get_temp::<(usize, i64)>(key)).unwrap_or((0, i64::MAX));
    k = k.min(list.len() - 1);
    count = count.min(list[k].3);
    let mut add = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Add item:"));
        if let Some(Value::String(n)) = crate::widgets::choice_editor_named(ui, &format!("{id}_add_pick"), &names[k], &names, 220.0, tr("Item to add")) {
            k = names.iter().position(|x| *x == n).unwrap_or(k);
            count = list[k].3;
        }
        crate::number_input::drag(ui, crate::number_input::drag_value(&mut count).range(1..=list[k].3));
        add = ui
            .add_enabled(room, egui::Button::new(tr("Add")))
            .on_hover_text(tr("Puts a new stack in the first empty slot of this inventory."))
            .on_disabled_hover_text(tr("Every unlocked slot of this inventory is in use."))
            .clicked();
    });
    ui.data_mut(|d| d.insert_temp(key, (k, count)));
    if add {
        let (_, item, product, cap) = list[k];
        if let Some(slots) = with_item(inv, item, product, cap, count) {
            cx.set(&format!("{p}/Slots"), slots);
        }
    }
}

/// The class (C, B, A or S) of a ship, multi-tool or freighter, set in each of its inventories.
fn class_pick(ui: &mut Ui, cx: &mut GameCtx, id: &str, invs: &[&str]) {
    let paths: Vec<String> = invs.iter().map(|p| format!("{p}/Class/InventoryClass")).filter(|p| cx.get(p).is_some_and(Value::is_string)).collect();
    let Some(now) = paths.first().and_then(|p| cx.text(p)) else { return };
    let list = ["C", "B", "A", "S"].map(String::from);
    if !list.contains(&now) {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(tr("Class"));
        if let Some(v) = crate::widgets::choice_editor_named(ui, id, &now, &list, 70.0, tr("Class")) {
            for p in &paths {
                cx.set(p, v.clone());
            }
        }
        if paths.iter().any(|p| cx.modified(p)) {
            super::note_edited(ui);
        }
    });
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
    fn an_expedition_in_progress_is_the_one_edited() {
        let mut root = json!({"ActiveContext": "Season", "BaseContext": {"PlayerStateData": {"Units": 1}}, "ExpeditionContext": {"PlayerStateData": {"Units": 2}}});
        assert_eq!(player(&root), "/ExpeditionContext/PlayerStateData");
        let i = crate::game_ui::simple::detect("JSON", &root).expect("a screen");
        assert_eq!(crate::game_ui::simple::game_name(i), "No Man's Sky");
        root["ActiveContext"] = json!("Main");
        assert_eq!(player(&root), "/BaseContext/PlayerStateData");
    }

    #[test]
    fn edits_of_the_multi_tool_in_hand_reach_its_second_copy() {
        let root = json!({"ActiveMultioolIndex": 1, "Multitools": [{"Store": inv()}, {"Store": inv()}], "WeaponInventory": inv()});
        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        cx.set("/Multitools/0/Store/Slots/0/Amount", json!(1));
        cx.set("/Multitools/1/Store/Slots/0/Amount", json!(2));
        keep_tool_in_hand(&mut cx, "", 0);
        assert_eq!(cx.edits[2..], [("/WeaponInventory/Slots/0/Amount".to_string(), json!(2))]);
    }

    #[test]
    fn a_damaged_stack_limit_stays_in_range() {
        for max in [i64::MAX - 7, i64::MAX, 0, -5] {
            let slot = |of: &str, id: &str| json!({"Type": {"InventoryType": of}, "Id": id, "Amount": 1, "MaxAmount": max});
            let inv = json!({"Slots": [slot(PRODUCT, "^CASING"), slot(SUBSTANCE, "^FUEL1")], "ValidSlotIndices": [{"X": 0, "Y": 0}]});
            assert!(addable(&inv).iter().all(|a| (1..=i32::MAX as i64).contains(&a.3)), "{max}");
        }
    }

    #[test]
    fn free_cells_are_the_unlocked_empty_ones_top_row_first() {
        assert_eq!(free_cells(&inv()), vec![(1, 1), (0, 2)]);
    }

    #[test]
    fn a_material_goes_in_the_first_empty_slot_with_the_inventory_stack_limit() {
        let slots = with_item(&inv(), "^LAND1", false, 9999, 50_000).unwrap();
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
        assert!(with_item(&v, "^LAND1", false, 9999, 5).is_none());
    }

    #[test]
    fn a_product_gets_the_inventory_multiplier() {
        assert!(items().windows(2).all(|w| w[0].id < w[1].id));
        let mut v = inv();
        assert_eq!(product_cap(&v, 2), 2);
        v["Slots"][1] = json!({"Type": {"InventoryType": "Product"}, "Id": "^CASING", "Amount": 1, "MaxAmount": 20, "Index": {"X": 1, "Y": 0}});
        assert_eq!(product_cap(&v, 1), 10);
        let slots = with_item(&v, "ULTRAPROD2", true, 10, 99).unwrap();
        assert_eq!((&slots[4]["Id"], &slots[4]["Amount"], &slots[4]["Type"]["InventoryType"]), (&json!("^ULTRAPROD2"), &json!(10), &json!("Product")));
        assert_eq!(item_name("^ULTRAPROD2"), "Stasis Device");
        assert_eq!(item_name("^UP_SMG1#12345"), "Pulse Spitter C-Class Upgrade");
    }

    #[test]
    fn unlocking_adds_the_missing_cells_after_the_unlocked_ones() {
        let cells = all_cells(&inv()).unwrap();
        let c = cells.as_array().unwrap();
        assert_eq!(c.len(), 9);
        assert_eq!(c[..6], inv()["ValidSlotIndices"].as_array().unwrap()[..]);
        assert_eq!(all_cells(&json!({"Width": 3, "Height": 3, "ValidSlotIndices": cells})), None);
        assert_eq!(all_cells(&json!({"Width": 9999, "Height": 3, "ValidSlotIndices": [{"X": 0, "Y": 0}]})), None);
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
        assert_eq!(item_name("^NOT_KNOWN#36993"), "Not known");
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
            // The first inventory with room for a material and a product.
            let mut groups = exosuit(value, &p);
            groups.extend(freighter(value, &p));
            groups.extend(storage(value, &p));
            let Some((_, inv_p, _)) = groups.into_iter().find(|(_, ip, items)| *items && free_cells(value.pointer(ip).unwrap()).len() > 1) else { continue };
            let before = value.clone();
            let mut inv = value.pointer(&inv_p).unwrap().clone();
            inv["Slots"] = with_item(&inv, "^LAND1", false, substance_cap(&inv), 123).unwrap();
            let cap = product_cap(&inv, 1);
            let slots = with_item(&inv, "ULTRAPROD2", true, cap, 1).unwrap();
            *value.pointer_mut(&format!("{inv_p}/Slots")).unwrap() = slots.clone();
            let ships = ships(value, &p);
            let mut repairs = vec![];
            for (_, i) in &ships {
                for (_, ip, _) in ship_group(value, &p, *i) {
                    repairs.extend(repair_edits(value, &ip));
                }
            }
            repairs.extend(ships.first().map(|(_, i)| (format!("{p}/ShipOwnership/{i}/Inventory/Class/InventoryClass"), json!("A"))));
            for (ptr, v) in &repairs {
                *value.pointer_mut(ptr).unwrap() = v.clone();
            }
            let edited = value.clone();
            let out = crate::formats::encode(&d.layers, &d.content).unwrap();
            if let Ok(to) = std::env::var("NMS_OUT") {
                std::fs::write(format!("{to}/{name}"), &out).unwrap();
            }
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
