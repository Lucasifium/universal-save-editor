//! Minecraft Dungeons II: the hero's numbers, what they wear, and every item with its rarity,
//! power, effects and enchantment. New items are laid out the way the game saves them.

use super::simple::minecraft_dungeons_2_ids::*;
use super::{panel, row_columns, tabs, GameCtx};
use crate::i18n::{tr, trf};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const ROOT: &str = "/CharacterSaveV1";
const BAG: &str = "/CharacterSaveV1/Inventory/Entries";
const RARITIES: [&str; 4] = ["Common", "Rare", "Special", "Unique"];
/// The most effects an item has, its own included.
const MOST_EFFECTS: usize = 4;
/// The game's own limit isn't known, so this is the highest number the save keeps.
const MOST_POWER: i64 = i32::MAX as i64;
/// The enchantment points in an enchantment at each tier, by rarity.
const POINTS: [[i64; 3]; 4] = [[1, 3, 6], [1, 4, 9], [2, 6, 12], [3, 8, 15]];
/// An item id as the list knows it, and whether it is the Unique version.
#[derive(Clone, Copy)]
struct Known {
    item: &'static Item,
    unique: Option<&'static Unique>,
}

impl Known {
    fn name(&self) -> &'static str {
        self.unique.map_or(self.item.name, |u| u.name)
    }
    fn archetypes(&self) -> u8 {
        self.unique.map_or(self.item.archetypes, |u| u.archetypes)
    }
}

fn known(id: &str) -> Option<Known> {
    ITEMS.iter().find_map(|item| match &item.unique {
        _ if item.id == id => Some(Known { item, unique: None }),
        Some(u) if u.id == id => Some(Known { item, unique: Some(u) }),
        _ => None,
    })
}

fn batch_of<'a>(data: &'a Value, kind: &str) -> Option<&'a Vec<Value>> {
    data["Effects"].as_array()?.iter().find(|b| b["TypeTag"] == kind)?["EffectsInThisBatch"].as_array()
}

/// The item's effects with one batch replaced, in the order the game keeps them.
fn with_batch(data: &Value, kind: &str, effects: Vec<Value>) -> Value {
    let mut all = data["Effects"].as_array().cloned().unwrap_or_default();
    let place = |k: &Value| [STATIC, ROLLED, ENCHANTED].iter().position(|o| k == o).unwrap_or(3);
    let at = all.iter().position(|b| b["TypeTag"] == kind);
    match (at, effects.is_empty()) {
        (Some(n), true) => drop(all.remove(n)),
        (Some(n), false) => all[n]["EffectsInThisBatch"] = Value::Array(effects),
        (None, true) => {}
        (None, false) => {
            let new = json!(kind);
            let n = all.iter().position(|b| place(&b["TypeTag"]) > place(&new)).unwrap_or(all.len());
            all.insert(n, batch(kind, effects));
        }
    }
    Value::Array(all)
}

/// A rolled effect or enchantment's place in its list, and its tier (0 to 2).
fn tier_of(e: &Value, templates: impl Iterator<Item = &'static str>) -> Option<(usize, usize)> {
    let (base, tier) = e["GeneratorData"]["GeneratorParentTemplate"].as_str()?.rsplit_once('.')?;
    Some((templates.into_iter().position(|t| t == base)?, TIERS.iter().position(|t| *t == tier)?))
}

fn rolled(e: &Value) -> Option<(usize, usize)> {
    tier_of(e, EFFECTS.iter().map(|e| e.1))
}

fn enchantment(e: &Value) -> Option<(usize, usize)> {
    tier_of(e, ENCHANTMENTS.iter().map(|e| e.1))
}

fn effect_name(e: &Value) -> String {
    match (rolled(e), enchantment(e)) {
        (Some((n, t)), _) => format!("{} {}", EFFECTS[n].2, TIERS[t]),
        (_, Some((n, t))) => format!("{} {}", ENCHANTMENTS[n].2, TIERS[t]),
        // An effect an item always has comes without a tier.
        _ => {
            let id = e["TypeTag"].as_str().unwrap_or("");
            EFFECTS.iter().find(|f| f.0 == id).map_or_else(|| id.rsplit('.').next().unwrap_or(id).to_string(), |f| f.2.to_string())
        }
    }
}

/// Whether the game rolls this effect on such an item.
fn rolls_on(k: &Known, e: &Effect) -> bool {
    let kind = match k.item.kind {
        Kind::Melee | Kind::Ranged => WEAPONS,
        Kind::Artifact => ARTIFACTS,
        _ => 0,
    };
    e.3 & (kind | ANY) != 0 || e.4 & k.archetypes() != 0
}

fn goes_on(kind: Kind, places: u8) -> bool {
    let here = match kind {
        Kind::Melee => ON_MELEE,
        Kind::Ranged => ON_RANGED,
        Kind::Chest => ON_ARMOR | ON_CHEST,
        Kind::Helmet | Kind::Leggings | Kind::Boots => ON_ARMOR,
        _ => 0,
    };
    places & here != 0
}

fn rarity(data: &Value) -> Option<usize> {
    let r = data["RarityTag"].as_str()?.strip_prefix(RARITY)?;
    RARITIES.iter().position(|x| *x == r)
}

fn power(data: &Value) -> i64 {
    data["GeneratorData"]["PowerGeneratorValues"]["ItemPower"].as_f64().unwrap_or(-1.0) as i64
}

/// The item's data at another rarity. A Unique has an id and an effect of its own, so those
/// change with it, and so do the points its enchantment counts for.
fn at_rarity(data: &Value, k: &Known, to: usize) -> Value {
    let mut d = data.clone();
    d["RarityTag"] = json!(format!("{RARITY}{}", RARITIES[to]));
    let own = (to == 3).then_some(k.item.unique.as_ref()).flatten();
    d["TypeTag"] = json!(own.map_or(k.item.id, |u| u.id));
    let effects = own.and_then(|u| u.own).map(|(id, s, t)| effect(id, s, t, 0));
    d["Effects"] = with_batch(&d, STATIC, effects.into_iter().collect());
    if let Some(mut e) = batch_of(&d, ENCHANTED).cloned() {
        for e in &mut e {
            if let Some((_, t)) = enchantment(e) {
                e["EnchantmentPointsInvested"] = json!(POINTS[to][t]);
            }
        }
        d["Effects"] = with_batch(&d, ENCHANTED, e);
    }
    d
}

/// Whether the save's own items have the parts ours do; a later version of the game may not.
fn same_layout(a: &Value, b: &Value) -> bool {
    let keys = |v: &Value| v.as_object().map(|o| o.keys().cloned().collect::<std::collections::BTreeSet<_>>());
    ["", "/ItemData", "/ItemData/ItemProgression", "/ItemData/GeneratorData", "/ItemData/GeneratorData/PowerGeneratorValues"].iter().all(|p| match (a.pointer(p), b.pointer(p)) {
        (Some(a), Some(b)) => keys(a) == keys(b),
        _ => false,
    })
}

/// The items this list knows with their places in the bag, without what the merchant sells.
fn carried(cx: &GameCtx) -> Vec<(usize, Known)> {
    let Some(bag) = cx.get(BAG).and_then(Value::as_array) else { return vec![] };
    let own = |e: &Value| e["ItemData"]["TargetSlotOverride"].as_str().is_none_or(|s| s == "None");
    bag.iter().enumerate().filter(|(_, e)| own(e)).filter_map(|(n, e)| Some((n, known(e["ItemData"]["TypeTag"].as_str()?)?))).collect()
}

fn attribute(cx: &GameCtx, name: &str) -> Option<String> {
    let list = format!("{ROOT}/Ability/Attributes");
    let n = cx.get(&list)?.as_array()?.iter().position(|a| a["AttributeName"] == name)?;
    Some(format!("{list}/{n}/CurrentValue"))
}

fn number_box(ui: &mut Ui, id: &str, name: &str, now: i64, range: std::ops::RangeInclusive<i64>) -> Option<i64> {
    let most = *range.end();
    let mut to = now;
    let size = [100.0, ui.spacing().interact_size.y];
    let r = ui.push_id(id, |ui| crate::number_input::drag_sized(ui, size, crate::number_input::drag_value(&mut to).range(range).clamp_existing_to_range(false).speed(0.2))).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    (to != now && !super::only_left(&r, now as f64, to as f64, most as f64, 0)).then_some(to)
}

fn hero(ui: &mut Ui, cx: &mut GameCtx) {
    // The caps are the game's own.
    let rows = [
        (tr("Emeralds"), "Emeralds", 0, 999_999),
        (tr("Echo Shards"), "SpringStone", 0, 999),
        (tr("Enchantment points"), "EnchantmentPoints", 0, 99),
        (tr("Level"), "Level", 1, 100),
        (tr("XP"), "XP", 0, i64::from(i32::MAX)),
        (tr("Village Merchant level"), "VillageMerchantUpgradeLevel", 1, 3),
        (tr("Blacksmith level"), "OldBlacksmithUpgradeLevel", 1, 3),
        (tr("Enchantsmith level"), "EnchantsmithUpgradeLevel", 1, 3),
    ];
    panel(ui, tr("Hero"), |ui| {
        egui::Grid::new("mcd2_hero").num_columns(2).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
            for (label, name, least, most) in rows {
                let Some(p) = attribute(cx, name) else { continue };
                cx.label_as_is(ui, label, &p);
                let now = cx.num(&p).unwrap_or(0.0) as i64;
                if let Some(to) = number_box(ui, &p, label, now, least..=most) {
                    cx.set(&p, json!(to));
                    let shown = format!("{ROOT}/MetaData/Level");
                    if name == "Level" && cx.get(&shown).is_some() {
                        cx.set(&shown, json!(to));
                    }
                }
                ui.end_row();
            }
        });
    });
}

fn slot_name(slot: usize) -> String {
    match slot {
        0 => tr("Melee weapon").into(),
        1 => tr("Ranged weapon").into(),
        2 => tr("Helmet").into(),
        3 => tr("Chestplate").into(),
        4 => tr("Leggings").into(),
        5 => tr("Boots").into(),
        6..=8 => format!("{} {}", tr("Artifact"), slot - 5),
        _ => format!("{} {}", tr("Talisman"), slot - 8),
    }
}

/// "Sword, Rare, 32", so two of a kind can be told apart.
fn described(cx: &GameCtx, n: usize, k: &Known) -> String {
    match cx.get(&format!("{BAG}/{n}/ItemData")).and_then(|d| Some((rarity(d)?, power(d)))) {
        Some((r, p)) => format!("{}, {}, {p}", k.name(), tr_rarity(r)),
        None => k.name().to_string(),
    }
}

fn tr_rarity(r: usize) -> &'static str {
    match r {
        0 => tr("Common"),
        1 => tr("Rare"),
        2 => tr("Special"),
        _ => tr("Unique"),
    }
}

fn worn(ui: &mut Ui, cx: &mut GameCtx) {
    let have = carried(cx);
    let level = attribute(cx, "Level").and_then(|p| cx.int(&p)).unwrap_or(1);
    let in_slot = |cx: &GameCtx, n: usize| cx.text(&format!("{BAG}/{n}/EquippedSlot")).unwrap_or_default();
    panel(ui, tr("Equipment"), |ui| {
        row_columns(ui, 420.0, SLOTS.len(), |ui, range, col| {
            let wide = (ui.available_width() * 0.55).min(260.0);
            super::row_grid(ui, ("mcd2_worn", col), [14.0, 5.0], wide).striped(true).show(ui, |ui| {
                for (i, (slot, kind, opens)) in SLOTS.into_iter().enumerate().skip(range.start).take(range.len()) {
                    let label = slot_name(i);
                    let holder = cx.get(BAG).and_then(Value::as_array).and_then(|b| b.iter().position(|e| e["EquippedSlot"] == slot));
                    let now = have.iter().find(|(n, _)| Some(*n) == holder).copied();
                    if let (Some(n), None) = (holder, now) {
                        // An item this list doesn't know stays where it is.
                        cx.label_as_is(ui, &label, &format!("{BAG}/{n}/EquippedSlot"));
                        let id = cx.text(&format!("{BAG}/{n}/ItemData/TypeTag")).unwrap_or_default();
                        ui.weak(id); // i18n-ok: an id from the save
                        ui.end_row();
                        continue;
                    }
                    match &now {
                        Some((n, _)) => cx.label_as_is(ui, &label, &format!("{BAG}/{n}/EquippedSlot")),
                        None => drop(ui.label(&label)), // i18n-ok: translated above
                    }
                    if level < opens && now.is_none() {
                        ui.weak(trf("Opens at level {0}", &[&opens]));
                        ui.end_row();
                        continue;
                    }
                    let mut list = vec![(None, tr("Nothing").to_string())];
                    for (n, k) in have.iter().filter(|(n, k)| k.item.kind == kind && (now.is_some_and(|w| w.0 == *n) || in_slot(cx, *n) == "None")) {
                        let mut name = described(cx, *n, k);
                        let twins = list.iter().filter(|l| l.1 == name || l.1.starts_with(&format!("{name} ("))).count();
                        if twins > 0 {
                            name = format!("{name} ({})", twins + 1);
                        }
                        list.push((Some(*n), name));
                    }
                    list[1..].sort_by(|a, b| a.1.cmp(&b.1));
                    let was = list.iter().find(|l| l.0 == now.map(|w| w.0)).map_or(String::new(), |l| l.1.clone());
                    let names: Vec<String> = list.iter().map(|l| l.1.clone()).collect();
                    if let Some(to) = choice_editor_named(ui, slot, &was, &names, wide, &label) {
                        if let Some(l) = list.iter().find(|l| to == l.1.as_str() && l.1 != was) {
                            if let Some((n, _)) = now {
                                cx.set(&format!("{BAG}/{n}/EquippedSlot"), json!("None"));
                            }
                            if let Some(n) = l.0 {
                                cx.set(&format!("{BAG}/{n}/EquippedSlot"), json!(slot));
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Only items you carry are listed."));
    });
}

const GROUPS: [&[Kind]; 5] = [&[Kind::Melee, Kind::Ranged], &[Kind::Helmet, Kind::Chest, Kind::Leggings, Kind::Boots], &[Kind::Artifact], &[Kind::Talisman], &[Kind::Book]];

fn group_names() -> [String; 5] {
    [tr("Weapons"), tr("Armor"), tr("Artifacts"), tr("Talismans"), tr("Enchantment books")].map(String::from)
}

/// The item picked in the list: its rarity, power, effects, enchantment or level.
fn details(ui: &mut Ui, cx: &mut GameCtx, n: usize, k: &Known) {
    let at = format!("{BAG}/{n}/ItemData");
    let Some(data) = cx.get(&at).cloned() else { return };
    let none = tr("None").to_string();
    ui.strong(k.name());
    if k.item.kind == Kind::Book {
        ui.weak(tr("A book has nothing to change: owning it lets the Enchantsmith use its enchantment."));
        return;
    }
    egui::Grid::new("mcd2_item").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
        if k.item.kind == Kind::Talisman {
            talisman(ui, cx, &at, &data);
            return;
        }
        let rolled_now = batch_of(&data, ROLLED).cloned().unwrap_or_default();
        let own = batch_of(&data, STATIC).cloned().unwrap_or_default();
        if let Some(r) = rarity(&data) {
            cx.label_as_is(ui, tr("Rarity"), &format!("{at}/RarityTag"));
            // A Unique needs its own effect, and room for it.
            let can = k.item.unique.as_ref().is_some_and(|u| u.own.is_some()) && rolled_now.len() < MOST_EFFECTS;
            let list: Vec<usize> = (0..4).filter(|&x| x < 3 || r == 3 || can).collect();
            let names: Vec<String> = list.iter().map(|&x| tr_rarity(x).to_string()).collect();
            if let Some(to) = choice_editor_named(ui, "mcd2_rarity", tr_rarity(r), &names, 160.0, tr("Rarity")) {
                if let Some(i) = names.iter().position(|x| to == x.as_str()).filter(|&i| list[i] != r) {
                    let d = at_rarity(&data, k, list[i]);
                    for part in ["RarityTag", "TypeTag", "Effects"] {
                        if d[part] != data[part] {
                            cx.set(&format!("{at}/{part}"), d[part].clone());
                        }
                    }
                }
            }
            ui.end_row();
        }
        let values = format!("{at}/GeneratorData/PowerGeneratorValues");
        cx.label_as_is(ui, tr("Power"), &format!("{values}/ItemPower"));
        if let Some(to) = number_box(ui, "mcd2_power", tr("Power"), power(&data), 1..=MOST_POWER) {
            // The range it was rolled from goes with it, so the game can't roll it back.
            for key in ["ItemPower", "ItemPowerOriginal", "ItemPowerMin", "ItemPowerMax"] {
                cx.set(&format!("{values}/{key}"), json!(to));
            }
        }
        ui.end_row();
        for e in &own {
            ui.label(tr("Own effect"));
            ui.label(effect_name(e));
            ui.end_row();
        }
        let effects = format!("{at}/Effects");
        for i in 0..MOST_EFFECTS.saturating_sub(own.len()).min(rolled_now.len() + 1) {
            let label = format!("{} {}", tr("Effect"), i + 1);
            cx.label_as_is(ui, &label, &effects);
            let now = rolled_now.get(i);
            let was = now.map_or(none.clone(), effect_name);
            let taken: Vec<&Value> = rolled_now.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, e)| &e["TypeTag"]).collect();
            let mut list = vec![(none.clone(), None)];
            for (n, e) in EFFECTS.iter().enumerate().filter(|(_, e)| rolls_on(k, e) && !taken.iter().any(|t| *t == e.0)) {
                list.extend((0..3).map(|t| (format!("{} {}", e.2, TIERS[t]), Some((n, t)))));
            }
            let names: Vec<String> = list.iter().map(|l| l.0.clone()).collect();
            if let Some(to) = choice_editor_named(ui, &format!("mcd2_effect{i}"), &was, &names, 260.0, &label) {
                if let Some(l) = list.iter().find(|l| to == l.0.as_str() && l.0 != was) {
                    let mut all = rolled_now.clone();
                    match l.1.map(|(n, t)| effect(EFFECTS[n].0, EFFECTS[n].5[t], &format!("{}.{}", EFFECTS[n].1, TIERS[t]), 0)) {
                        Some(e) if i < all.len() => all[i] = e,
                        Some(e) => all.push(e),
                        None if i < all.len() => drop(all.remove(i)),
                        None => {}
                    }
                    cx.set(&effects, with_batch(&data, ROLLED, all));
                }
            }
            ui.end_row();
        }
        if goes_on(k.item.kind, ON_MELEE | ON_RANGED | ON_ARMOR) {
            cx.label_as_is(ui, tr("Enchantment"), &effects);
            let now = batch_of(&data, ENCHANTED).and_then(|e| e.first());
            let was = now.map_or(none.clone(), effect_name);
            let mut list = vec![(none.clone(), None)];
            for e in ENCHANTMENTS.iter().filter(|e| goes_on(k.item.kind, e.3)) {
                list.extend(e.4.iter().map(|&(t, s)| (format!("{} {}", e.2, TIERS[t as usize - 1]), Some((e, t as usize - 1, s)))));
            }
            let names: Vec<String> = list.iter().map(|l| l.0.clone()).collect();
            if let Some(to) = choice_editor_named(ui, "mcd2_enchantment", &was, &names, 260.0, tr("Enchantment")) {
                if let Some(l) = list.iter().find(|l| to == l.0.as_str() && l.0 != was) {
                    let made = l.1.map(|(e, t, s)| effect(e.0, s, &format!("{}.{}", e.1, TIERS[t]), POINTS[rarity(&data).unwrap_or(0)][t]));
                    cx.set(&effects, with_batch(&data, ENCHANTED, made.into_iter().collect()));
                }
            }
            ui.end_row();
        }
    });
}

/// The XP a talisman has at least at each level, and the most before the next one.
const TALISMAN_XP: [(i64, i64); 3] = [(0, 18_479), (18_480, 73_919), (92_400, i64::MAX)];

/// A talisman's data at another level (0 to 2): the effect of that level, and XP that fits it.
fn at_level(data: &Value, to: usize) -> Option<Value> {
    let mut d = data.clone();
    let e = data["ItemProgression"]["ItemLevels"][to]["LevelEffects"].as_array().filter(|e| !e.is_empty())?.clone();
    d["Effects"] = with_batch(data, LEVELED, e);
    let xp = data["ItemProgression"]["CurrentXP"].as_f64()?;
    let (least, most) = TALISMAN_XP[to];
    d["ItemProgression"]["CurrentLevel"] = json!(to);
    if xp < least as f64 || xp > most as f64 {
        d["ItemProgression"]["CurrentXP"] = json!((xp as i64).clamp(least, most));
    }
    Some(d)
}

fn talisman(ui: &mut Ui, cx: &mut GameCtx, at: &str, data: &Value) {
    let p = format!("{at}/ItemProgression/CurrentLevel");
    let Some(now) = data["ItemProgression"]["CurrentLevel"].as_u64() else { return };
    cx.label_as_is(ui, tr("Level"), &p);
    if at_level(data, 0).is_none() {
        // A companion's talisman: how the game saves its next level isn't known.
        ui.label((now + 1).to_string());
        ui.end_row();
        return;
    }
    let names: Vec<String> = (1..=3).map(|n: u64| n.to_string()).collect();
    if let Some(to) = choice_editor_named(ui, "mcd2_level", &(now + 1).to_string(), &names, 100.0, tr("Level")) {
        if let Some(d) = names.iter().position(|n| to == n.as_str()).filter(|&n| n as u64 != now).and_then(|n| at_level(data, n)) {
            cx.set(&p, d["ItemProgression"]["CurrentLevel"].clone());
            if d["ItemProgression"]["CurrentXP"] != data["ItemProgression"]["CurrentXP"] {
                cx.set(&format!("{at}/ItemProgression/CurrentXP"), d["ItemProgression"]["CurrentXP"].clone());
            }
            cx.set(&format!("{at}/Effects"), d["Effects"].clone());
        }
    }
    ui.end_row();
}

fn items(ui: &mut Ui, cx: &mut GameCtx) {
    let have = carried(cx);
    panel(ui, tr("Items"), |ui| {
        let g = tabs(ui, "mcd2_group", &group_names());
        let mut rows: Vec<&(usize, Known)> = have.iter().filter(|(_, k)| GROUPS[g].contains(&k.item.kind)).collect();
        if rows.is_empty() {
            ui.weak(tr("Nothing here."));
            return;
        }
        rows.sort_by_key(|(n, k)| (k.name(), *n));
        let sid = egui::Id::new(("mcd2_item_picked", g));
        let mut picked = ui.data(|d| d.get_temp::<usize>(sid)).filter(|p| rows.iter().any(|r| r.0 == *p)).unwrap_or(rows[0].0);
        egui::ScrollArea::both().show_list(ui, ("mcd2_items", g), 300.0, |ui| {
            egui::Grid::new(("mcd2_items", g)).num_columns(5).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for head in [tr("Item"), tr("Rarity"), tr("Power"), tr("Worn"), tr("Effects")] {
                    ui.strong(head); // i18n-ok: translated above
                }
                ui.end_row();
                for (n, k) in &rows {
                    let e = cx.get(&format!("{BAG}/{n}")).cloned().unwrap_or_default();
                    let d = &e["ItemData"];
                    if ui.push_id(n, |ui| ui.selectable_label(picked == *n, k.name())).inner.clicked() {
                        picked = *n;
                    }
                    ui.label(rarity(d).map_or("", tr_rarity));
                    ui.label(if power(d) > 0 { power(d).to_string() } else { String::new() });
                    ui.label(if e["EquippedSlot"].as_str().is_some_and(|s| s != "None") { tr("Yes") } else { "" });
                    let effects: Vec<String> = [STATIC, ROLLED, LEVELED, ENCHANTED].iter().filter_map(|b| batch_of(d, b)).flatten().map(effect_name).collect();
                    ui.label(effects.join(", "));
                    ui.end_row();
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(sid, picked));
        ui.add_space(6.0);
        if let Some((n, k)) = rows.iter().find(|r| r.0 == picked) {
            details(ui, cx, *n, k);
        }
    });
}

fn add(ui: &mut Ui, cx: &mut GameCtx) {
    let have = carried(cx);
    let level = attribute(cx, "Level").and_then(|p| cx.int(&p)).unwrap_or(1);
    let bag = cx.get(BAG).and_then(Value::as_array).cloned().unwrap_or_default();
    // New gear is as strong as the best the hero carries.
    let best = have.iter().map(|(n, _)| power(&bag[*n]["ItemData"])).max().unwrap_or(1).max(1);
    let pattern = new_item(&ITEMS[0], None, 1, 1, 0);
    if !bag.first().is_some_and(|e| same_layout(e, &pattern)) {
        return;
    }
    panel(ui, tr("Add items"), |ui| {
        let g = tabs(ui, "mcd2_add_group", &group_names());
        let q = super::screens2::filter_box(ui, "mcd2_add", tr("Find an item"));
        let mut rows: Vec<Known> = vec![];
        for item in ITEMS.iter().filter(|i| GROUPS[g].contains(&i.kind)) {
            // One of each talisman and book.
            if matches!(item.kind, Kind::Talisman | Kind::Book) && have.iter().any(|h| h.1.item.id == item.id) {
                continue;
            }
            rows.push(Known { item, unique: None });
            rows.extend(item.unique.as_ref().filter(|u| u.own.is_some()).map(|u| Known { item, unique: Some(u) }));
        }
        rows.retain(|k| q.is_empty() || k.name().to_lowercase().contains(&q));
        rows.sort_by_key(|k| k.name());
        if rows.is_empty() {
            ui.weak(tr("Nothing here."));
            return;
        }
        let can = attribute(cx, "Level").is_some_and(|p| cx.can_edit(&p));
        egui::ScrollArea::both().show_list(ui, ("mcd2_add_list", g), 480.0, |ui| {
            row_columns(ui, 330.0, rows.len(), |ui, range, col| {
                egui::Grid::new(("mcd2_add", g, col)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Item"));
                    ui.strong("");
                    ui.end_row();
                    for k in &rows[range] {
                        if k.unique.is_some() {
                            ui.label(format!("{} ({})", k.name(), tr("Unique")));
                        } else {
                            ui.label(k.name());
                        }
                        let r = ui.push_id(k.name(), |ui| ui.add_enabled(can, egui::Button::new(tr("Add")))).inner;
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} {}", tr("Add"), k.name())));
                        if r.clicked() {
                            let new = new_item(k.item, k.unique, best, level, crate::platform::unix_nanos());
                            let id = new["ItemData"]["TypeTag"].clone();
                            let mut all = bag.clone();
                            all.push(new);
                            cx.set(BAG, Value::Array(all));
                            let seen = format!("{ROOT}/LootProgression/DiscoveredLoot");
                            if let Some(mut list) = cx.get(&seen).and_then(Value::as_array).cloned() {
                                if !list.contains(&id) {
                                    list.push(id);
                                    cx.set(&seen, Value::Array(list));
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.weak(tr("New gear is as strong as the best item you carry. Set its rarity, power and effects under Items."));
    });
}

fn stations(ui: &mut Ui, cx: &mut GameCtx) {
    let at = format!("{ROOT}/WorldExploration/DiscoveredMinecartStationTags");
    let Some(found) = cx.get(&at).and_then(Value::as_array).cloned() else { return };
    panel(ui, tr("Minecart stations"), |ui| {
        row_columns(ui, 300.0, STATIONS.len(), |ui, range, _| {
            for (mark, name) in &STATIONS[range] {
                let mut on = found.iter().any(|f| f == mark);
                if ui.checkbox(&mut on, *name).changed() {
                    let mut all = found.clone();
                    all.retain(|f| f != mark);
                    if on {
                        all.push(json!(mark));
                    }
                    cx.set(&at, Value::Array(all));
                }
            }
        });
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    hero(ui, cx);
    worn(ui, cx);
    items(ui, cx);
    add(ui, cx);
    stations(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str) -> Known {
        known(id).unwrap()
    }

    fn made(id: &str, power: i64, level: i64, nanos: u128) -> Value {
        let k = named(id);
        new_item(k.item, k.unique, power, level, nanos)
    }

    #[test]
    fn each_id_is_listed_once() {
        let mut ids: Vec<&str> = ITEMS.iter().flat_map(|i| [Some(i.id), i.unique.as_ref().map(|u| u.id)]).flatten().collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!((ids.len(), ITEMS.len()), (all, 212));
        assert_eq!(named("SW.Item.Sword_Unique1").item.name, "Sword");
    }

    #[test]
    fn an_item_can_become_unique_and_back() {
        let k = named("SW.Item.CaveCrawlerChest");
        let mut d = made("SW.Item.CaveCrawlerChest", 20, 22, 7)["ItemData"].clone();
        d["Effects"] = with_batch(&d, ENCHANTED, vec![effect("SW.Enchantment.PotionSharing", 6.0, "SW.Enchantment.PotionSharing.III", 6)]);
        d["Effects"] = with_batch(&d, ROLLED, vec![effect("SW.Effect.Constitution", 0.1, "SW.EffectTemplate.Constitution.I", 0)]);
        let up = at_rarity(&d, &k, 3);
        assert_eq!(up["TypeTag"], "SW.Item.CaveCrawlerChest_Unique");
        // The order and values a real save has.
        let kinds: Vec<&str> = up["Effects"].as_array().unwrap().iter().filter_map(|b| b["TypeTag"].as_str()).collect();
        assert_eq!(kinds, [STATIC, ROLLED, ENCHANTED]);
        assert_eq!(up["Effects"][0]["EffectsInThisBatch"][0]["Intensity"], json!(0.2));
        assert_eq!(up["Effects"][2]["EffectsInThisBatch"][0]["EnchantmentPointsInvested"], json!(15));
        assert_eq!(at_rarity(&up, &named("SW.Item.CaveCrawlerChest_Unique"), 0), d);
    }

    #[test]
    fn a_talisman_changes_its_effect_with_its_level() {
        let d = made("SW.Item.Talisman.HealthBoost", 1, 22, 7)["ItemData"].clone();
        assert_eq!((power(&d), rarity(&d)), (-1, None));
        let up = at_level(&d, 1).unwrap();
        assert_eq!(up["Effects"][0]["EffectsInThisBatch"][0]["Intensity"], json!(1.25));
        assert_eq!(up["ItemProgression"]["CurrentXP"], json!(18_480));
        assert_eq!(at_level(&up, 0).unwrap()["ItemProgression"]["CurrentXP"], json!(18_479));
        let wolf = made("SW.Item.Talisman.Wolf", 1, 22, 7)["ItemData"].clone();
        assert!(at_level(&wolf, 1).is_none());
        assert_eq!(wolf["ItemProgression"]["ItemLevels"][2]["LevelTags"][0], "SW.Talisman.Wolf.Level.3");
    }

    #[test]
    fn effects_are_offered_only_where_the_game_rolls_them() {
        let on = |id: &str, name: &str| rolls_on(&named(id), EFFECTS.iter().find(|e| e.2 == name).unwrap());
        assert!(on("SW.Item.Sword", "Bounty Hunter") && on("SW.Item.Sword", "Sharpness") && on("SW.Item.Sword", "Luck"));
        assert!(!on("SW.Item.Sword", "Pyromancer") && !on("SW.Item.CaveCrawlerChest", "Sharpness"));
        assert!(on("SW.Item.Artifact.FireworkQuiver", "Pyromancer"));
        assert!(goes_on(Kind::Chest, ON_CHEST) && !goes_on(Kind::Boots, ON_CHEST) && !goes_on(Kind::Artifact, ON_ARMOR));
    }
}
