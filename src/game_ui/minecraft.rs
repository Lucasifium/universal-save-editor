//! Minecraft Java Edition: `level.dat` (world settings plus the single-player character)
//! and the per-player `.dat` files of a world (`playerdata/<uuid>.dat`, or
//! `players/data/<uuid>.dat` in the newest versions). Items are read in both layouts:
//! before 1.20.5 (`Count` byte, `tag` with `Damage` and `Enchantments`) and since then
//! (`count` int, `components` with `minecraft:damage` and `minecraft:enchantments`, which
//! lost its `levels` wrapper in 1.21.5). Armour and the off hand are the `Inventory` slots
//! 100–103 and −106 up to 1.21.4 and the `equipment` compound after that. The slots are drawn
//! from the tree's "Item slots" section (`fmt::nbt::slots`), which has one shape for all of
//! these and for Bedrock players. Everything else in the file is left exactly as it was.

use super::{cell_grid, hero, meter, panel, select, selection, words, Cell, GameCtx};
use crate::fmt::nbt::slots::{self, Edition, Slots};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::json_view::pointer_escape;
use crate::widgets;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;
use std::sync::Arc;

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

/// A player file: the player's own tags at the top, not inside `Data/Player`.
pub fn is_player_file(root: &Value) -> bool {
    root.get("Inventory").is_some_and(Value::is_array)
        && root.get("foodLevel").is_some()
        && (root.get("XpLevel").is_some() || root.get("abilities").is_some() || root.get("playerGameType").is_some())
}

/// A `level.dat` without the single-player character (worlds that keep every player in a file).
pub fn is_world_only(root: &Value) -> bool {
    let d = root.pointer("/Data");
    // 26.1 and later keep the spawn point as a `spawn` compound instead of SpawnX/Y/Z.
    d.is_some_and(|d| d.get("LevelName").is_some() && (d.get("SpawnX").is_some() || d.get("spawn").is_some_and(Value::is_object)) && d.get("Player").is_none())
}

/// A Bedrock Edition `level.dat`: the world's settings at the top (no `Data` compound), with
/// the storage version Bedrock writes.
pub fn is_bedrock_world(root: &Value) -> bool {
    root.pointer("/Data").is_none()
        && root.get("LevelName").is_some_and(Value::is_string)
        && root.get("StorageVersion").is_some()
        && root.get("SpawnX").is_some()
        && (root.get("GameType").is_some() || root.get("commandsEnabled").is_some())
}

/// The rules of a 26.1 or later world, which are in a file of their own
/// (`data/minecraft/game_rules.dat`).
pub fn is_game_rules(root: &Value) -> bool {
    root.get("DataVersion").is_some_and(Value::is_number) && root.get("data").and_then(Value::as_object).is_some_and(|d| d.contains_key("minecraft:keep_inventory"))
}

/// On/off game rules: the name shown, then the key in Bedrock, in Java up to 1.21.10 (text) and
/// in Java since (with `minecraft:` in front). Empty where an edition has no such rule.
#[rustfmt::skip]
const RULES: &[(&str, &str, &str, &str)] = &[
    (tx("Advancement messages"), "", "announceAdvancements", "show_advancement_messages"),
    (tx("Angry mobs calm down when you die"), "", "forgiveDeadPlayers", "forgive_dead_players"),
    (tx("Block drops"), "dotiledrops", "doTileDrops", "block_drops"),
    (tx("Command block output"), "commandblockoutput", "commandBlockOutput", "command_block_output"),
    (tx("Command blocks"), "commandblocksenabled", "commandBlocksEnabled", "command_blocks_work"),
    (tx("Command feedback"), "sendcommandfeedback", "sendCommandFeedback", "send_command_feedback"),
    (tx("Daylight cycle"), "dodaylightcycle", "doDaylightCycle", "advance_time"),
    (tx("Death messages"), "showdeathmessages", "showDeathMessages", "show_death_messages"),
    (tx("Drowning damage"), "drowningdamage", "drowningDamage", "drowning_damage"),
    (tx("Ender pearls vanish on death"), "", "enderPearlsVanishOnDeath", "ender_pearls_vanish_on_death"),
    (tx("Entity drops"), "doentitydrops", "doEntityDrops", "entity_drops"),
    (tx("Fall damage"), "falldamage", "fallDamage", "fall_damage"),
    (tx("Fire damage"), "firedamage", "fireDamage", "fire_damage"),
    (tx("Fire spreads"), "dofiretick", "doFireTick", ""),
    (tx("Freeze damage"), "freezedamage", "freezeDamage", "freeze_damage"),
    (tx("Immediate respawn"), "doimmediaterespawn", "doImmediateRespawn", "immediate_respawn"),
    (tx("Insomnia (phantoms)"), "doinsomnia", "doInsomnia", "spawn_phantoms"),
    (tx("Keep inventory"), "keepinventory", "keepInventory", "keep_inventory"),
    (tx("Lava sources form"), "", "lavaSourceConversion", "lava_source_conversion"),
    (tx("Limited crafting"), "dolimitedcrafting", "doLimitedCrafting", "limited_crafting"),
    (tx("Locator bar"), "locatorbar", "locatorBar", "locator_bar"),
    (tx("Mob griefing"), "mobgriefing", "mobGriefing", "mob_griefing"),
    (tx("Mob loot"), "domobloot", "doMobLoot", "mob_drops"),
    (tx("Mob spawning"), "domobspawning", "doMobSpawning", "spawn_mobs"),
    (tx("Monster spawning"), "", "spawnMonsters", "spawn_monsters"),
    (tx("Natural regeneration"), "naturalregeneration", "naturalRegeneration", "natural_health_regeneration"),
    (tx("Nether portals work"), "", "allowEnteringNetherUsingPortals", "allow_entering_nether_using_portals"),
    (tx("Patrols"), "", "doPatrolSpawning", "spawn_patrols"),
    (tx("Player vs player"), "pvp", "pvp", "pvp"),
    (tx("Projectiles break blocks"), "projectilescanbreakblocks", "projectilesCanBreakBlocks", "projectiles_can_break_blocks"),
    (tx("Raids"), "", "", "raids"),
    (tx("Raids turned off"), "", "disableRaids", ""),
    (tx("Recipes unlock"), "recipesunlock", "", ""),
    (tx("Respawn blocks explode"), "respawnblocksexplode", "", ""),
    (tx("Show coordinates"), "showcoordinates", "", ""),
    (tx("Show days played"), "showdaysplayed", "", ""),
    (tx("Show item tags"), "showtags", "", ""),
    (tx("Spawner blocks work"), "", "spawnerBlocksEnabled", "spawner_blocks_work"),
    (tx("TNT explodes"), "tntexplodes", "tntExplodes", "tnt_explodes"),
    (tx("Vines spread"), "", "doVinesSpread", "spread_vines"),
    (tx("Wandering traders"), "", "doTraderSpawning", "spawn_wandering_traders"),
    (tx("Wardens"), "", "doWardenSpawning", "spawn_wardens"),
    (tx("Water sources form"), "", "waterSourceConversion", "water_source_conversion"),
    (tx("Weather cycle"), "doweathercycle", "doWeatherCycle", "advance_weather"),
];

/// Game rules that are numbers, in the same shape.
#[rustfmt::skip]
const RULE_NUMBERS: &[(&str, &str, &str, &str)] = &[
    (tx("Fire spread distance"), "", "", "fire_spread_radius_around_player"),
    (tx("Mob crowding limit"), "", "maxEntityCramming", "max_entity_cramming"),
    (tx("Players sleeping (%)"), "playerssleepingpercentage", "playersSleepingPercentage", "players_sleeping_percentage"),
    (tx("Random tick speed"), "randomtickspeed", "randomTickSpeed", "random_tick_speed"),
    (tx("Respawn radius"), "spawnradius", "spawnRadius", "respawn_radius"),
    (tx("Snow layers"), "", "snowAccumulationHeight", "max_snow_accumulation_height"),
];

/// The game rules panel, wherever this file keeps the rules; nothing when it has none.
fn rules_panel(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    let at = |(_, bedrock, old, new): &(&'static str, &str, &str, &str)| {
        [("", "", *bedrock), ("/Data/GameRules", "", *old), ("/Data/game_rules", "minecraft:", *new), ("/data", "minecraft:", *new)]
            .into_iter()
            .filter(|(_, _, key)| !key.is_empty())
            .map(|(base, space, key)| join(base, &format!("{space}{key}")))
            .find(|p| cx.get(p).is_some_and(|v| !v.is_object() && !v.is_array()))
    };
    let mut chips: Vec<(&str, String)> = RULES.iter().filter_map(|r| Some((r.0, at(r)?))).collect();
    let numbers: Vec<(&str, String, f32)> = RULE_NUMBERS.iter().filter_map(|r| Some((r.0, at(r)?, 90.0))).collect();
    if chips.is_empty() && numbers.is_empty() {
        return;
    }
    chips.sort_by_key(|(l, _)| tr_any(l).to_lowercase());
    panel(ui, "Game rules", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (l, p) in &chips {
                cx.chip(ui, l, p, accent);
            }
        });
        if !numbers.is_empty() {
            ui.add_space(6.0);
            cx.value_grid(ui, "mc_rules", &numbers);
        }
    });
}

/// The local player of a Bedrock world (`~local_player` in the world's database).
pub fn is_bedrock_player(root: &Value) -> bool {
    root.get("identifier").and_then(Value::as_str) == Some("minecraft:player")
        && root.get("Inventory").is_some_and(Value::is_array)
        && root.get("PlayerGameMode").is_some()
}

/// Pointer to the `Current` value of the Bedrock attribute `name` (health, hunger, level).
fn bedrock_attribute(cx: &GameCtx, name: &str) -> String {
    let i = match cx.get("/Attributes") {
        Some(Value::Array(list)) => list.iter().position(|a| a.get("Name").and_then(Value::as_str).is_some_and(|n| n == name)),
        _ => None,
    };
    i.map_or_else(String::new, |i| format!("/Attributes/{i}/Current"))
}

/// Label and row for each coordinate of the position list at `p`.
fn position_rows(p: &str) -> Vec<(&'static str, String, f32)> {
    ["X", "Y", "Z"].iter().enumerate().map(|(i, l)| (*l, format!("{p}/{i}"), 120.0)).collect()
}

/// A Bedrock player: level, health and hunger, game mode, position, and every slot of the
/// inventory, armour and ender chest.
fn show_bedrock_player(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(100, 160, 70);
    let at = |cx: &GameCtx, n: &str| bedrock_attribute(cx, n);
    let (level, health, food) = (at(cx, "minecraft:player.level"), at(cx, "minecraft:health"), at(cx, "minecraft:player.hunger"));
    hero(ui, accent, tr("Minecraft player"), tr("Bedrock Edition"), |ui| {
        for (caption, p) in [("XP level", &level), ("Health", &health), ("Food", &food)] {
            if !p.is_empty() {
                cx.tile(ui, caption, p, accent);
            }
        }
    });
    let rows = [("XP progress", at(cx, "minecraft:player.experience"), 120.0), ("Saturation", at(cx, "minecraft:player.saturation"), 120.0)];
    let rows: Vec<_> = rows.into_iter().filter(|r| !r.1.is_empty()).collect();
    panel(ui, "Player", |ui| {
        cx.difficulty(ui, "Game mode", "/PlayerGameMode", &[("World's game mode", 5.into()), ("Survival", 0.into()), ("Creative", 1.into()), ("Adventure", 2.into()), ("Spectator", 6.into())]);
        cx.value_grid(ui, "mc_bedrock_player", &rows);
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Position")).strong());
        cx.difficulty(ui, "Dimension", "/DimensionId", &[("Overworld", 0.into()), ("Nether", 1.into()), ("The End", 2.into())]);
        cx.value_grid(ui, "mc_bedrock_pos", &position_rows("/Pos"));
        ui.weak(tr("Pick a spot with room to stand. A player inside a block takes damage."));
    });
    slot_panels(ui, cx, accent);
    ui.weak(tr("If you opened an exported .mcworld, import it into the game after saving. Building blocks can't be added on Bedrock, but tools, armour, food, materials and other items can."));
}

/// A Bedrock world's `level.dat`: game mode, difficulty, cheats, time, spawn and game rules.
/// The player's inventory is kept in the world's database, not here.
pub fn show_bedrock(ui: &mut Ui, cx: &mut GameCtx) {
    if is_bedrock_player(cx.root) {
        return show_bedrock_player(ui, cx);
    }
    let accent = Color32::from_rgb(100, 160, 70);
    let world = cx.text("/LevelName").filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Minecraft world").to_string());
    let mut sub = vec![tr("Bedrock Edition").to_string()];
    if let Some(Value::Array(v)) = cx.get("/lastOpenedWithVersion") {
        let v: Vec<String> = v.iter().take(4).map(|x| x.to_string()).collect();
        sub.push(v.join("."));
    }
    hero(ui, accent, &world, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Time", "/Time", accent);
    });
    let left = |ui: &mut Ui, cx: &mut GameCtx| {
        panel(ui, "World", |ui| {
            cx.difficulty(ui, "Game mode", "/GameType", &[("Survival", 0.into()), ("Creative", 1.into()), ("Adventure", 2.into())]);
            cx.difficulty(ui, "Difficulty", "/Difficulty", &[("Peaceful", 0.into()), ("Easy", 1.into()), ("Normal", 2.into()), ("Hard", 3.into())]);
            ui.horizontal_wrapped(|ui| cx.chip(ui, "Cheats", "/commandsEnabled", accent));
            let rows = [("Spawn X", "/SpawnX", 120.0), ("Spawn Y", "/SpawnY", 120.0), ("Spawn Z", "/SpawnZ", 120.0)];
            cx.value_grid(ui, "mc_bedrock_world", &rows);
            ui.weak(tr("Time counts game ticks: 24,000 make one day, and 0 is sunrise. Turning cheats on stops achievements in this world for good."));
        });
    };
    super::columns(ui, 360.0, 2, |ui, k| if k == 0 { left(ui, cx) } else { rules_panel(ui, cx, accent) });
    ui.weak(tr("A Bedrock world keeps its players and their inventories in the world's database (the db folder). To change them, close the world in the game and open the newest .log file in that folder, or export the world as a .mcworld and open that."));
}

/// Where the player's tags are: inside `level.dat`, or at the top of a player file.
fn player_base(cx: &GameCtx) -> Option<&'static str> {
    if cx.get("/Data/Player/Inventory").is_some() {
        Some("/Data/Player")
    } else if is_player_file(cx.root) {
        Some("")
    } else {
        None
    }
}

/// An item or enchantment id as a name: `minecraft:iron_ingot` is "Iron ingot".
fn name_of(id: &str) -> String {
    match id.strip_prefix('#') {
        Some(n) => trf("Enchantment {0}", &[&n]),
        // A modded id can be a path: `tfc:metal/helmet/blue_steel`.
        None => words(&id.rsplit_once(':').map_or(id, |(_, s)| s).replace('/', " ")),
    }
}

/// The player's slots as the reader found them; `None` without a player.
fn slots_of(cx: &GameCtx) -> Option<Arc<Slots>> {
    cx.tree.and_then(|t| t.attachment()).and_then(|a| a.downcast::<Slots>().ok())
}

fn slot_row(name: &str) -> String {
    format!("/{}/{name}", slots::SECTION)
}

/// The item of a slot by name, with its kind where another value says it: "Potion, Healing II".
fn item_name(cx: &GameCtx, edition: Edition, row: &str) -> String {
    let item = cx.text(&join(row, "Item")).unwrap_or_default();
    if let Some(kind) = edition.legacy_kind(&item, cx.int(&join(row, "Damage")).unwrap_or(0)).filter(|_| !edition.holds_potion(&item)) {
        return kind.name.to_string();
    }
    match cx.text(&join(row, "Potion")).filter(|p| !p.is_empty()) {
        Some(p) => format!("{}, {}", name_of(&item), potion_name(&p)),
        None => name_of(&item),
    }
}

/// A potion by name: `minecraft:strong_healing` is "Healing II".
fn potion_name(id: &str) -> String {
    let short = id.rsplit_once(':').map_or(id, |(_, s)| s);
    if let Some(n) = id.strip_prefix('#') {
        return trf("Potion {0}", &[&n]);
    }
    match (short.strip_prefix("strong_"), short.strip_prefix("long_")) {
        // The strong potion of slowness skips to level IV.
        (Some(p @ "slowness"), _) => format!("{} IV", words(p)),
        (Some(p), _) => format!("{} II", words(p)),
        (_, Some(p)) => trf("{0} (longer)", &[&words(p)]),
        _ => words(short),
    }
}

fn item_cell(cx: &GameCtx, edition: Edition, row: &str) -> Cell {
    let item = cx.text(&join(row, "Item")).unwrap_or_default();
    Cell { title: item_name(cx, edition, row), count: cx.int(&join(row, "Count")), empty: item.is_empty(), modified: cx.modified(row), tint: None }
}

/// The armour rows named the same in the tree and on screen.
const ARMOUR: [&str; 4] = [tx("Head"), tx("Legs"), tx("Feet"), tx("Off hand")];

/// The inventory (with armour and the off hand) and the ender chest, each with the details of
/// the slot clicked last, and the buttons that work on all of them.
fn slot_panels(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    let Some(slots) = slots_of(cx) else { return };
    let rows = |list: &str| -> Vec<String> { slots.slots.iter().filter(|s| s.row.split('/').next() == Some(list)).map(|s| slot_row(&s.row)).collect() };
    let (inventory, armour, ender) = (rows("Inventory"), rows("Armour"), rows("Ender chest"));
    let all: Vec<String> = [&inventory[..], &armour, &ender].concat();
    for (title, id, main, more) in [("Inventory", "mc_inv", inventory, armour), ("Ender chest", "mc_ender", ender, vec![])] {
        if main.is_empty() && more.is_empty() {
            continue;
        }
        panel(ui, title, |ui| {
            let mut sel = selection(ui, id);
            let n = main.len();
            let mut grid = |ui: &mut Ui, cx: &GameCtx, rows: &[String], from: usize| {
                let cells: Vec<Cell> = rows.iter().map(|r| item_cell(cx, slots.edition, r)).collect();
                if let Some(i) = cell_grid(ui, &cells, 9, sel.and_then(|s| s.checked_sub(from)), accent) {
                    sel = if sel == Some(from + i) { None } else { Some(from + i) };
                    select(ui, id, sel);
                }
            };
            grid(ui, cx, &main, 0);
            if !more.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Armour and off hand")).strong());
                grid(ui, cx, &more, n);
            }
            ui.add_space(4.0);
            match sel.and_then(|i| main.iter().chain(&more).nth(i)) {
                Some(row) => slot_details(ui, cx, &slots, id, row),
                None => {
                    ui.weak(tr("Click a slot to change it. An empty slot can be given an item."));
                }
            }
        });
    }
    super::crafting::button(super::Game::Minecraft, ui, cx);
    let worn: Vec<&String> = all.iter().filter(|r| cx.int(&join(r, "Damage")).is_some_and(|d| d > 0) && wears(cx, r)).collect();
    if super::quick_action(ui, tr("Repair all items"), tr("Sets the damage of every tool, weapon and armour piece in the inventory, armour slots and ender chest to 0."), !worn.is_empty(), tr("Nothing is damaged.")) {
        worn.iter().for_each(|r| cx.set(&join(r, "Damage"), 0.into()));
    }
    let raised: Vec<(&String, String)> = all.iter().filter_map(|r| Some((r, raised_enchantments(&cx.text(&join(r, "Enchantments"))?)?))).collect();
    if super::quick_action(
        ui,
        tr("Max enchantment levels"),
        tr("Raises every enchantment already on an item to the highest level the game gives it, such as Sharpness 5. Higher levels stay as they are."),
        !raised.is_empty(),
        tr("No enchantment is below its highest level."),
    ) {
        raised.into_iter().for_each(|(r, t)| cx.set(&join(r, "Enchantments"), t.into()));
    }
}

/// Does the item in this slot wear out? (Before 1.13 the damage of other items is their colour
/// or kind.)
fn wears(cx: &GameCtx, row: &str) -> bool {
    cx.text(&join(row, "Item")).and_then(|id| slots::item(&id)).is_some_and(|i| i.durability > 0)
}

/// The list with each known enchantment raised to its usual highest level; `None` when all are.
fn raised_enchantments(text: &str) -> Option<String> {
    let mut list = slots::from_text(text).ok()?;
    let mut any = false;
    for (n, l) in &mut list {
        if let Some(e) = slots::enchantments().iter().find(|e| e.id == n).filter(|e| e.max > *l) {
            *l = e.max;
            any = true;
        }
    }
    any.then(|| slots::text(&list))
}

/// What the slot is called: "Hotbar 3", "Item slot 12", "Head".
fn slot_name(id: &str, row: &str) -> String {
    let last = row.rsplit('/').next().unwrap_or_default();
    match last.parse::<usize>() {
        Ok(n) if id == "mc_inv" && n < 9 => trf("Hotbar {0}", &[&(n + 1)]),
        Ok(n) => trf("Item slot {0}", &[&(n + 1)]),
        // Not "Chest", which on a Minecraft screen reads as the container.
        Err(_) if last.ends_with("Chest") => tr("Torso").to_string(),
        Err(_) => ARMOUR.iter().find(|a| **a == last).map_or(last, |a| tr_any(a)).to_string(),
    }
}

fn slot_details(ui: &mut Ui, cx: &mut GameCtx, slots: &Slots, id: &str, row: &str) {
    let edition = slots.edition;
    let at = |k: &str| join(row, k);
    let item = cx.text(&at("Item")).unwrap_or_default();
    ui.label(RichText::new(slot_name(id, row)).strong());
    if item.is_empty() && !edition.adds() {
        ui.weak(tr("Items can only be added to saves from Java 1.8 or later. An old save with nothing in its inventory doesn't say which version it is from."));
        return;
    }
    let mut pick = None;
    let boxes = 160.0;
    egui::Grid::new((id, "slot")).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        cx.label(ui, "Item", &at("Item"));
        if edition.adds() {
            // Before 1.13 the damage picks one of several items with the same id.
            let mut known: Vec<(String, &str, i64)> = slots::items().iter().filter(|i| edition.offers(i)).map(|i| (name_of(i.id), i.id, 0)).collect();
            known.extend(edition.legacy().map(|i| (i.name.to_string(), i.id, i.damage)));
            let mut names: Vec<String> = known.iter().map(|(n, ..)| n.clone()).collect();
            names.sort();
            let shown = if item.is_empty() { tr("(empty)").to_string() } else if edition.holds_potion(&item) { name_of(&item) } else { item_name(cx, edition, row) };
            if let Some(Value::String(n)) = widgets::choice_editor_named(ui, &format!("mc_item_{id}"), &shown, &names, 220.0, tr("Item")) {
                pick = known.iter().find(|(k, ..)| *k == n).map(|(_, i, d)| (format!("minecraft:{i}"), *d)); // i18n-ok: an item id
            }
        } else {
            cx.editor_named(ui, &at("Item"), 220.0, tr("Item"));
        }
        ui.end_row();
        if edition.holds_potion(&item) {
            let potion = cx.text(&at("Potion")).unwrap_or_default();
            let known: Vec<(String, String)> = edition.potions().map(|p| (potion_name(&p), p)).collect();
            let mut names: Vec<String> = known.iter().map(|(n, _)| n.clone()).collect();
            names.sort();
            cx.label(ui, "Potion", &at("Potion"));
            let shown = if potion.is_empty() { tr("(none)").to_string() } else { potion_name(&potion) };
            if let Some(Value::String(n)) = widgets::choice_editor_named(ui, &format!("mc_potion_{id}"), &shown, &names, 220.0, tr("Potion")) {
                if let Some((_, p)) = known.into_iter().find(|(k, _)| *k == n) {
                    cx.set(&at("Potion"), p.into());
                }
            }
            ui.end_row();
        }
        if !item.is_empty() {
            cx.grid_row(ui, "Count", &at("Count"), boxes);
            if wears(cx, row) || (edition.flat() && cx.int(&at("Damage")).is_some_and(|d| d > 0)) {
                cx.grid_row(ui, "Damage taken", &at("Damage"), boxes);
            }
        }
    });
    if let Some((i, damage)) = pick {
        cx.set(&at("Item"), i.into());
        // Another item starts with no damage, which is also its first kind.
        if cx.int(&at("Damage")) != Some(damage) && !wears(cx, row) {
            cx.set(&at("Damage"), damage.into());
        }
    }
    if item.is_empty() {
        return;
    }
    enchantment_rows(ui, cx, slots, id, row, &item);
    contents(ui, cx, slots, id, row);
    ui.add_space(4.0);
    if ui.button(tr("Remove item")).clicked() {
        cx.set(&at("Item"), "".into());
    }
}

/// The enchantments of a slot's item, each with its level and a button to take it off, and a
/// list to add another from.
fn enchantment_rows(ui: &mut Ui, cx: &mut GameCtx, slots: &Slots, id: &str, row: &str, item: &str) {
    let p = join(row, "Enchantments");
    if !cx.can_edit(&p) {
        // The same enchantment twice: shown as it is.
        cx.value_grid(ui, (id, "fixed"), &[("Enchantments", &p, 220.0)]);
        return;
    }
    let list = slots::from_text(&cx.text(&p).unwrap_or_default()).unwrap_or_default();
    let more: Vec<&slots::Enchantment> = slots.edition.suitable(item).into_iter().filter(|e| !list.iter().any(|(n, _)| n == e.id)).collect();
    if list.is_empty() && more.is_empty() {
        return;
    }
    ui.add_space(4.0);
    cx.label(ui, "Enchantments", &p);
    let mut now = list.clone();
    let mut gone = None;
    // An empty grid would leave a gap.
    if !list.is_empty() {
        egui::Grid::new((id, "enchantments")).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
            for (i, (n, level)) in list.iter().enumerate() {
                let name = name_of(n);
                ui.label(&name); // i18n-ok: an enchantment's name
                let opts = widgets::EditOpts { spoken: Some(&name), ..Default::default() };
                // One group, so the box and its −/+ stay in one cell of the grid.
                let edit = ui.horizontal(|ui| widgets::value_editor_ex(ui, &format!("mc_level_{id}_{n}"), &(*level).into(), true, 70.0, &opts).edit).inner;
                if let Some(v) = edit {
                    now[i].1 = v.as_i64().unwrap_or(*level).clamp(1, slots::MAX_LEVEL);
                }
                if widgets::small_button(ui, tr("Remove")).clicked() {
                    gone = Some(i);
                }
                ui.end_row();
            }
        });
    }
    if !more.is_empty() {
        let mut names: Vec<String> = more.iter().map(|e| name_of(e.id)).collect();
        names.sort();
        if let Some(Value::String(n)) = widgets::choice_editor_named(ui, &format!("mc_enchant_{id}"), tr("Add an enchantment"), &names, 220.0, "") {
            if let Some(e) = more.iter().find(|e| name_of(e.id) == n) {
                now.push((e.id.to_string(), e.max));
            }
        }
    }
    if let Some(i) = gone {
        now.remove(i);
    }
    if now != list {
        cx.set(&p, slots::text(&now).into());
    }
    if !list.is_empty() {
        ui.weak(tr("Levels go up to 255. The game keeps levels above its usual limit."));
    }
}

/// The stacks inside the slot's own item (a shulker box or a bundle), with their counts.
fn contents(ui: &mut Ui, cx: &mut GameCtx, slots: &Slots, id: &str, row: &str) {
    if cx.modified(&join(row, "Item")) {
        return;
    }
    let Some(ip) = slots.slots.iter().find(|s| slot_row(&s.row) == row).and_then(|s| s.pointer.clone()) else { return };
    let mut rows: Vec<(String, String, f32)> = vec![];
    for list in ["components/minecraft:container", "components/minecraft:bundle_contents", "tag/BlockEntityTag/Items", "tag/Items", "tag/storage_item_component_content"] {
        let list = format!("{ip}/{list}");
        let Some(Value::Array(items)) = cx.get(&list) else { continue };
        for (i, it) in items.iter().enumerate() {
            // A container component keeps each stack in `item`, beside its slot.
            let (it, at) = it.get("item").map_or((it, format!("{list}/{i}")), |x| (x, format!("{list}/{i}/item")));
            let name = it.get("id").or(it.get("Name")).and_then(Value::as_str).unwrap_or_default();
            if let (false, Some(k)) = (name.is_empty(), ["count", "Count"].into_iter().find(|k| it.get(*k).is_some_and(Value::is_number))) {
                rows.push((name_of(name), format!("{at}/{k}"), 90.0));
            }
        }
    }
    if rows.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Inside it")).strong());
    cx.value_grid(ui, (id, "contents"), &rows);
}

/// The dimension selector: names since 1.16, numbers before.
fn dimension(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    let named = cx.get(p).is_some_and(Value::is_string);
    let v = |name: &str, n: i64| if named { Value::from(format!("minecraft:{name}")) } else { n.into() }; // i18n-ok: a dimension id
    cx.difficulty(ui, "Dimension", p, &[("Overworld", v("overworld", 0)), ("Nether", v("the_nether", -1)), ("The End", v("the_end", 1))]);
}

const GAME_MODES: [(&str, i64); 4] = [("Survival", 0), ("Creative", 1), ("Adventure", 2), ("Spectator", 3)];

/// Health, food and experience, game mode, where the player stands and where they respawn.
fn player_panel(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    let modes = GAME_MODES.map(|(l, n)| (l, Value::from(n)));
    let max_health = match cx.get(&join(p, "attributes")) {
        Some(Value::Array(a)) => a.iter().position(|a| a.get("id").and_then(Value::as_str).is_some_and(|i| matches!(i, "minecraft:max_health" | "minecraft:generic.max_health"))).map(|i| format!("{p}/attributes/{i}/base")),
        _ => None,
    };
    panel(ui, "Player", |ui| {
        let most = max_health.as_ref().and_then(|m| cx.num(m)).unwrap_or(20.0);
        if let Some(h) = cx.num(&join(p, "Health")) {
            meter(ui, "Health", h, most.max(h), Color32::from_rgb(200, 60, 60));
        }
        if let Some(f) = cx.num(&join(p, "foodLevel")) {
            meter(ui, "Food", f, 20.0, Color32::from_rgb(190, 130, 60));
        }
        cx.difficulty(ui, "Game mode", &join(p, "playerGameType"), &modes);
        let mut rows = vec![
            ("XP progress", join(p, "XpP"), 160.0),
            ("Total XP", join(p, "XpTotal"), 160.0),
            ("Score", join(p, "Score"), 160.0),
            ("Saturation", join(p, "foodSaturationLevel"), 160.0),
        ];
        rows.extend(max_health.map(|m| ("Max health", m, 160.0)));
        cx.value_grid(ui, "mc_player", &rows);
        ui.weak(tr("Food goes up to 20. XP progress runs from 0 to 1, the next level."));
        if cx.get(&join(p, "Pos")).is_some() {
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Position")).strong());
            dimension(ui, cx, &join(p, "Dimension"));
            cx.value_grid(ui, "mc_pos", &position_rows(&join(p, "Pos")));
            ui.weak(tr("Pick a spot with room to stand. A player inside a block takes damage."));
        }
        // Since 1.21.5 in a compound of its own; a player who never slept has none.
        let mut respawn = position_rows(&join(p, "respawn/pos"));
        if cx.get(&respawn[0].1).is_none() {
            respawn = [("X", "SpawnX"), ("Y", "SpawnY"), ("Z", "SpawnZ")].map(|(l, k)| (l, join(p, k), 120.0)).to_vec();
        }
        if cx.get(&respawn[0].1).is_some() {
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Respawn point")).strong());
            cx.value_grid(ui, "mc_respawn", &respawn);
            ui.weak(tr("The bed or respawn anchor the player used last. Without one there, they return to the world's spawn point."));
        }
    });
}

/// The world's own settings.
fn world_panel(ui: &mut Ui, cx: &mut GameCtx, accent: Color32) {
    let d = "/Data";
    let named = "/Data/difficulty_settings/difficulty";
    if cx.get(&join(d, "Difficulty")).is_none() && cx.get(named).is_none() && cx.get(&join(d, "DayTime")).is_none() {
        return;
    }
    panel(ui, "World", |ui| {
        // 26.1 and later store the difficulty by name inside `difficulty_settings`.
        if cx.get(named).is_some() {
            cx.difficulty(ui, "Difficulty", named, &[("Peaceful", "peaceful".into()), ("Easy", "easy".into()), ("Normal", "normal".into()), ("Hard", "hard".into())]);
        } else {
            cx.difficulty(ui, "Difficulty", &join(d, "Difficulty"), &[("Peaceful", 0.into()), ("Easy", 1.into()), ("Normal", 2.into()), ("Hard", 3.into())]);
        }
        cx.difficulty(ui, "Game mode for new players", &join(d, "GameType"), &GAME_MODES.map(|(l, n)| (l, Value::from(n))));
        ui.horizontal_wrapped(|ui| {
            for (l, p) in [
                ("Cheats", "/Data/allowCommands"),
                ("Hardcore", "/Data/hardcore"),
                ("Hardcore", "/Data/difficulty_settings/hardcore"),
                ("Raining", "/Data/raining"),
                ("Thundering", "/Data/thundering"),
            ] {
                cx.chip(ui, l, p, accent);
            }
        });
        cx.value_grid(ui, "mc_time", &[("Day time", "/Data/DayTime", 120.0)]);
        if cx.get("/Data/DayTime").is_some() {
            ui.weak(tr("Day time 0 is sunrise, 6000 noon, 13000 night."));
        }
        let mut rows = vec![];
        let spawn = position_rows("/Data/spawn/pos");
        let keys = ["SpawnX", "SpawnY", "SpawnZ"];
        for (i, l) in ["Spawn X", "Spawn Y", "Spawn Z"].into_iter().enumerate() {
            let p = if cx.get(&spawn[i].1).is_some() { spawn[i].1.clone() } else { join(d, keys[i]) };
            rows.push((l, p, 120.0));
        }
        cx.value_grid(ui, "mc_world", &rows);
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(100, 160, 70);
    if is_game_rules(cx.root) {
        hero(ui, accent, tr("Minecraft world"), tr("Game rules"), |_| {});
        return rules_panel(ui, cx, accent);
    }
    let player = player_base(cx);
    let d = "/Data";
    let world = if player == Some("") {
        tr("Minecraft player").to_string()
    } else {
        cx.text(&join(d, "LevelName")).unwrap_or_else(|| tr("Minecraft world").into())
    };
    let mut sub = vec![];
    if let Some(v) = cx.text("/Data/Version/Name") {
        sub.push(trf("Java {0}", &[&v]));
    }
    if cx.flag(&join(d, "hardcore")) || cx.flag("/Data/difficulty_settings/hardcore") {
        sub.push(tr("Hardcore").into());
    }
    hero(ui, accent, &world, &sub.join("  \u{00B7}  "), |ui| {
        if let Some(p) = player {
            cx.tile(ui, "XP level", &join(p, "XpLevel"), accent);
            cx.tile(ui, "Health", &join(p, "Health"), accent);
            cx.tile(ui, "Food", &join(p, "foodLevel"), accent);
        }
    });
    if let Some(p) = player {
        player_panel(ui, cx, p);
        slot_panels(ui, cx, accent);
    }
    world_panel(ui, cx, accent);
    rules_panel(ui, cx, accent);
    if player.is_none() {
        ui.weak(tr("This world keeps its players in separate files. Open one from the world's playerdata folder (players/data in the newest versions) to edit a player."));
        if cx.get("/Data/spawn").is_some() && cx.get("/Data/game_rules").is_none() {
            ui.weak(tr("The game rules are in data/minecraft/game_rules.dat in the world's folder. Open that file to change them."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_player_files_and_worlds_without_a_player() {
        let player = json!({"Inventory": [], "foodLevel": 20, "XpLevel": 3, "DataVersion": 4325});
        assert!(is_player_file(&player));
        assert!(!is_player_file(&json!({"Inventory": [], "Health": 3})));
        assert!(is_world_only(&json!({"Data": {"LevelName": "W", "SpawnX": 0}})));
        assert!(!is_world_only(&json!({"Data": {"LevelName": "W", "SpawnX": 0, "Player": {}}})));
        assert!(!is_world_only(&json!({"LevelName": "Bedrock", "SpawnX": 0})));
        assert!(is_bedrock_world(&json!({"LevelName": "Bedrock", "SpawnX": 0, "StorageVersion": 8, "GameType": 0})));
        assert!(!is_bedrock_world(&json!({"Data": {"LevelName": "W", "SpawnX": 0}})));
        assert!(!is_bedrock_world(&json!({"LevelName": "W", "SpawnX": 0})));
        assert!(is_bedrock_player(&json!({"identifier": "minecraft:player", "Inventory": [], "PlayerGameMode": 5})));
        assert!(!is_bedrock_player(&json!({"Inventory": [], "foodLevel": 20, "XpLevel": 3})));
        // 26.1 and later: a spawn compound instead of SpawnX.
        assert!(is_world_only(&json!({"Data": {"LevelName": "W", "spawn": {"pos": [0, 64, 0]}}})));
        assert!(!is_world_only(&json!({"Data": {"LevelName": "W", "spawn": {"pos": [0, 64, 0]}, "Player": {}}})));
    }

    #[test]
    fn detects_a_game_rules_file() {
        assert!(is_game_rules(&json!({"DataVersion": 4790, "data": {"minecraft:keep_inventory": 0}})));
        assert!(!is_game_rules(&json!({"DataVersion": 4790, "data": {}})));
        assert!(!is_game_rules(&json!({"data": {"minecraft:keep_inventory": 0}})));
    }

    #[test]
    fn enchantments_go_up_to_the_usual_level() {
        assert_eq!(raised_enchantments("sharpness 3, mending 1").as_deref(), Some("sharpness 5, mending 1"));
        assert_eq!(raised_enchantments("sharpness 200, somemod:zap 1"), None);
        assert_eq!(raised_enchantments(""), None);
    }

    /// The list of items is picked from by name, so no two may share one.
    #[test]
    fn item_and_enchantment_names_are_unique() {
        let old = |v| Edition::Java(v).legacy().map(|i| i.name.to_string()).collect::<Vec<_>>();
        let potions = Edition::Bedrock.potions().chain(Edition::Java(4325).potions().filter(|p| p.ends_with("luck"))).map(|p| potion_name(&p)).collect();
        for names in [slots::items().iter().map(|i| name_of(i.id)).collect(), slots::enchantments().iter().map(|e| name_of(e.id)).collect(), old(1), old(1139), potions] {
            let mut n = names.clone();
            n.sort();
            n.dedup();
            assert_eq!(n.len(), names.len());
        }
    }

    #[test]
    fn potions_have_names() {
        let _lock = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::i18n::set(Some("en"));
        assert_eq!(potion_name("minecraft:strong_healing"), "Healing II");
        assert_eq!(potion_name("minecraft:long_night_vision"), "Night vision (longer)");
        assert_eq!(potion_name("#99"), "Potion 99");
    }

    #[test]
    fn slots_have_names() {
        let _lock = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::i18n::set(Some("en"));
        assert_eq!(slot_name("mc_inv", "/Item slots/Inventory/2"), "Hotbar 3");
        assert_eq!(slot_name("mc_inv", "/Item slots/Inventory/11"), "Item slot 12");
        assert_eq!(slot_name("mc_ender", "/Item slots/Ender chest/2"), "Item slot 3");
        assert_eq!(slot_name("mc_inv", "/Item slots/Armour/Off hand"), "Off hand");
    }
}
