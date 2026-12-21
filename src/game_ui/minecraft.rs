//! Minecraft Java Edition: `level.dat` (world settings plus the single-player character)
//! and the per-player `.dat` files of a world (`playerdata/<uuid>.dat`, or
//! `players/data/<uuid>.dat` in the newest versions). Items are read in both layouts:
//! before 1.20.5 (`Count` byte, `tag` with `Damage` and `Enchantments`) and since then
//! (`count` int, `components` with `minecraft:damage` and `minecraft:enchantments`, which
//! lost its `levels` wrapper in 1.21.5). Armour and the off hand are the `Inventory` slots
//! 100–103 and −106 up to 1.21.4 and the `equipment` compound after that. Everything else
//! in the file is left exactly as it was.

use super::{cell_grid, fact, hero, meter, panel, select, selection, words, Cell, GameCtx};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::json_view::pointer_escape;
use eframe::egui::{Color32, RichText, Ui};
use serde_json::Value;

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

/// Bedrock game rules stored as on/off bytes: the key and the name shown.
const BEDROCK_RULES: &[(&str, &str)] = &[
    ("commandblockoutput", tx("Command block output")),
    ("commandblocksenabled", tx("Command blocks")),
    ("dodaylightcycle", tx("Daylight cycle")),
    ("doentitydrops", tx("Entity drops")),
    ("dofiretick", tx("Fire spreads")),
    ("doimmediaterespawn", tx("Immediate respawn")),
    ("doinsomnia", tx("Insomnia (phantoms)")),
    ("dolimitedcrafting", tx("Limited crafting")),
    ("domobloot", tx("Mob loot")),
    ("domobspawning", tx("Mob spawning")),
    ("dotiledrops", tx("Block drops")),
    ("doweathercycle", tx("Weather cycle")),
    ("drowningdamage", tx("Drowning damage")),
    ("falldamage", tx("Fall damage")),
    ("firedamage", tx("Fire damage")),
    ("freezedamage", tx("Freeze damage")),
    ("keepinventory", tx("Keep inventory")),
    ("mobgriefing", tx("Mob griefing")),
    ("naturalregeneration", tx("Natural regeneration")),
    ("projectilescanbreakblocks", tx("Projectiles break blocks")),
    ("pvp", tx("Player vs player")),
    ("recipesunlock", tx("Recipes unlock")),
    ("respawnblocksexplode", tx("Respawn blocks explode")),
    ("sendcommandfeedback", tx("Command feedback")),
    ("showcoordinates", tx("Show coordinates")),
    ("showdaysplayed", tx("Show days played")),
    ("showdeathmessages", tx("Death messages")),
    ("showtags", tx("Show item tags")),
    ("tntexplodes", tx("TNT explodes")),
];

/// Bedrock game rules and world values stored as numbers.
const BEDROCK_NUMBERS: &[(&str, &str)] = &[
    ("SpawnX", tx("Spawn X")),
    ("SpawnY", tx("Spawn Y")),
    ("SpawnZ", tx("Spawn Z")),
    ("randomtickspeed", tx("Random tick speed")),
    ("spawnradius", tx("Respawn radius")),
    ("playerssleepingpercentage", tx("Players sleeping (%)")),
];

/// The local player of a Bedrock world (`~local_player` in the world's database).
pub fn is_bedrock_player(root: &Value) -> bool {
    root.get("identifier").and_then(Value::as_str) == Some("minecraft:player")
        && root.get("Inventory").is_some_and(Value::is_array)
        && root.get("PlayerGameMode").is_some()
}

/// The `Current` value of the Bedrock attribute `name` (health, hunger, level).
fn bedrock_attribute(cx: &GameCtx, name: &str) -> Option<f64> {
    let Some(Value::Array(list)) = cx.get("/Attributes") else { return None };
    list.iter().find(|a| a.get("Name").and_then(Value::as_str) == Some(name)).and_then(|a| a.get("Current")).and_then(Value::as_f64)
}

/// A Bedrock player: level, health and hunger shown, and the count of every stack in the
/// inventory and ender chest editable (empty slots stay empty).
fn show_bedrock_player(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(100, 160, 70);
    let mode = match cx.int("/PlayerGameMode") {
        Some(0) => tr("Survival").to_string(),
        Some(1) => tr("Creative").to_string(),
        Some(2) => tr("Adventure").to_string(),
        Some(5) => tr("World's game mode").to_string(),
        Some(6) => tr("Spectator").to_string(),
        _ => String::new(),
    };
    let mut sub = vec![tr("Bedrock Edition").to_string()];
    if !mode.is_empty() {
        sub.push(mode);
    }
    hero(ui, accent, tr("Minecraft player"), &sub.join("  \u{00B7}  "), |ui| {
        for (caption, name) in [("XP level", "minecraft:player.level"), ("Health", "minecraft:health"), ("Food", "minecraft:player.hunger")] {
            if let Some(v) = bedrock_attribute(cx, name) {
                fact(ui, caption, &format!("{}", v.round() as i64), accent);
            }
        }
    });
    for (title, list, id) in [("Inventory", "/Inventory", "mc_bedrock_inv"), ("Ender chest", "/EnderChestInventory", "mc_bedrock_ender")] {
        let Some(Value::Array(items)) = cx.get(list) else { continue };
        let rows: Vec<(String, String, f32)> = items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.get("Name").and_then(Value::as_str).is_some_and(|n| !n.is_empty()) && it.get("Count").and_then(Value::as_i64).is_some_and(|c| c > 0))
            .map(|(i, it)| {
                let name = it.get("Name").and_then(Value::as_str).unwrap_or_default();
                let short = name.rsplit_once(':').map_or(name, |(_, s)| s);
                let slot = it.get("Slot").and_then(Value::as_i64).unwrap_or(i as i64);
                (trf("{0} (slot {1})", &[&words(short), &(slot + 1)]), format!("{list}/{i}/Count"), 90.0)
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        panel(ui, title, |ui| {
            cx.value_grid(ui, id, &rows);
        });
    }
    ui.weak(tr("Only the number in each stack can be changed; empty slots stay empty. Most stacks hold up to 64, some (eggs, snowballs, ender pearls, signs) 16, and tools and armour 1. The world's database is written again inside the .mcworld when you save; import the edited .mcworld into the game."));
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
            let rows: Vec<(&str, String, f32)> = BEDROCK_NUMBERS.iter().map(|(k, l)| (*l, format!("/{k}"), 120.0)).collect();
            cx.value_grid(ui, "mc_bedrock_world", &rows);
            ui.weak(tr("Time counts game ticks: 24,000 make one day, and 0 is sunrise. Turning cheats on stops achievements in this world for good."));
        });
    };
    let right = |ui: &mut Ui, cx: &mut GameCtx| {
        let rules: Vec<&(&str, &str)> = BEDROCK_RULES.iter().filter(|(k, _)| cx.get(&format!("/{k}")).is_some()).collect();
        if rules.is_empty() {
            return;
        }
        panel(ui, "Game rules", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (k, l) in rules {
                    cx.chip(ui, l, &format!("/{k}"), accent);
                }
            });
        });
    };
    super::columns(ui, 360.0, 2, |ui, k| if k == 0 { left(ui, cx) } else { right(ui, cx) });
    ui.weak(tr("A Bedrock world keeps its players and their inventories in the world's database (the db folder): export the world as a .mcworld and open that to change the player's stacks. Close the world in the game first."));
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

/// One enchantment on an item: its name and where its level is stored.
#[derive(Debug, PartialEq)]
pub struct Enchant {
    pub stored: bool,
    pub name: String,
    pub level: String,
}

fn enchant_name(id: &str) -> String {
    let short = id.rsplit_once(':').map_or(id, |(_, s)| s);
    if short.chars().all(|c| c.is_ascii_digit()) {
        return trf("Enchantment {0}", &[&short]);
    }
    words(short)
}

/// Every enchantment on the item at `ip`, in either item layout.
pub fn enchantments(cx: &GameCtx, ip: &str) -> Vec<Enchant> {
    let mut out = vec![];
    for stored in [false, true] {
        // Before 1.20.5: tag.Enchantments / tag.StoredEnchantments, a list of {id, lvl}.
        let old = join(&join(ip, "tag"), if stored { "StoredEnchantments" } else { "Enchantments" });
        if let Some(Value::Array(list)) = cx.get(&old) {
            for (i, e) in list.iter().enumerate() {
                if e.get("lvl").is_none() {
                    continue;
                }
                let id = e.get("id").map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).unwrap_or_default();
                out.push(Enchant { stored, name: enchant_name(&id), level: format!("{old}/{i}/lvl") });
            }
        }
        // Since 1.20.5: components.minecraft:enchantments, {levels: {id: level}} and, from
        // 1.21.5, just {id: level}.
        let new = join(&join(ip, "components"), if stored { "minecraft:stored_enchantments" } else { "minecraft:enchantments" });
        if let Some(Value::Object(m)) = cx.get(&new) {
            let (base, map) = match m.get("levels") {
                Some(Value::Object(l)) => (join(&new, "levels"), l),
                _ => (new.clone(), m),
            };
            for (id, v) in map {
                if id.contains(':') && v.is_number() {
                    out.push(Enchant { stored, name: enchant_name(id), level: join(&base, id) });
                }
            }
        }
    }
    out
}

/// Pointer to the item in `list` that sits in inventory slot `slot`.
fn slot_item(cx: &GameCtx, list: &str, slot: i64) -> Option<String> {
    let Some(Value::Array(items)) = cx.get(list) else { return None };
    let i = items.iter().position(|it| it.get("Slot").and_then(Value::as_i64) == Some(slot))?;
    Some(format!("{list}/{i}"))
}

fn item_cell(cx: &GameCtx, ip: Option<&str>) -> Cell {
    match ip {
        Some(ip) => Cell {
            title: words(cx.text(&join(ip, "id")).unwrap_or_default().trim_start_matches("minecraft:")),
            count: cx.int(&join(ip, "Count")).or(cx.int(&join(ip, "count"))),
            empty: false,
            modified: cx.modified(ip),
            tint: None,
        },
        None => Cell { title: String::new(), count: None, empty: true, modified: false, tint: None },
    }
}

/// The 41 inventory cells: hotbar, backpack, then head, chest, legs, feet and off hand.
fn inventory_items(cx: &GameCtx, p: &str) -> Vec<Option<String>> {
    let list = join(p, "Inventory");
    let mut out: Vec<Option<String>> = (0..36).map(|s| slot_item(cx, &list, s)).collect();
    for (slot, key) in [(103, "head"), (102, "chest"), (101, "legs"), (100, "feet"), (-106, "offhand")] {
        let equipment = join(&join(p, "equipment"), key);
        out.push(slot_item(cx, &list, slot).or_else(|| cx.get(&equipment).filter(|v| v.get("id").is_some()).map(|_| equipment)));
    }
    out
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(100, 160, 70);
    let player = player_base(cx);
    let d = "/Data";
    let world = if player == Some("") {
        tr("Minecraft player").to_string()
    } else {
        cx.text(&join(d, "LevelName")).unwrap_or_else(|| tr("Minecraft world").into())
    };
    let mode = |n: Option<i64>| match n {
        Some(0) => "Survival",
        Some(1) => "Creative",
        Some(2) => "Adventure",
        Some(3) => "Spectator",
        _ => "",
    };
    let mut sub = vec![];
    if let Some(p) = player {
        sub.push(mode(cx.int(&join(p, "playerGameType")).or(cx.int(&join(d, "GameType")))).to_string());
    }
    if let Some(v) = cx.text("/Data/Version/Name") {
        sub.push(trf("Java {0}", &[&v]));
    }
    if cx.flag(&join(d, "hardcore")) || cx.flag("/Data/difficulty_settings/hardcore") {
        sub.push(tr("Hardcore").into());
    }
    sub.retain(|s| !s.is_empty());
    hero(ui, accent, &world, &sub.join("  \u{00B7}  "), |ui| {
        if let Some(p) = player {
            cx.tile(ui, "XP level", &join(p, "XpLevel"), accent);
            cx.tile(ui, "Health", &join(p, "Health"), accent);
            cx.tile(ui, "Food", &join(p, "foodLevel"), accent);
        }
    });
    let left = |ui: &mut Ui, cx: &mut GameCtx| {
        let Some(p) = player else { return };
        panel(ui, "Player", |ui| {
            if let Some(h) = cx.num(&join(p, "Health")) {
                meter(ui, "Health", h, 20.0, Color32::from_rgb(200, 60, 60));
            }
            if let Some(f) = cx.num(&join(p, "foodLevel")) {
                meter(ui, "Food", f, 20.0, Color32::from_rgb(190, 130, 60));
            }
            let rows = [("Game mode", join(p, "playerGameType")), ("XP progress", join(p, "XpP")), ("Total XP", join(p, "XpTotal")), ("Score", join(p, "Score")), ("Saturation", join(p, "foodSaturationLevel"))];
            let rows: Vec<(&str, &str, f32)> = rows.iter().map(|(l, p)| (*l, p.as_str(), 160.0)).collect();
            cx.value_grid(ui, "mc_player", &rows);
            ui.weak(tr("Game mode: 0 Survival, 1 Creative, 2 Adventure, 3 Spectator. Health and food go up to 20."));
        });
    };
    let right = |ui: &mut Ui, cx: &mut GameCtx| {
        let named = "/Data/difficulty_settings/difficulty".to_string();
        if cx.get(&join(d, "Difficulty")).is_none() && cx.get(&named).is_none() && cx.get(&join(d, "DayTime")).is_none() {
            return;
        }
        panel(ui, "World", |ui| {
            // 26.1 and later store the difficulty by name inside `difficulty_settings`.
            if cx.get(&named).is_some() {
                cx.difficulty(ui, "Difficulty", &named, &[("Peaceful", "peaceful".into()), ("Easy", "easy".into()), ("Normal", "normal".into()), ("Hard", "hard".into())]);
            } else {
                cx.difficulty(ui, "Difficulty", &join(d, "Difficulty"), &[("Peaceful", 0.into()), ("Easy", 1.into()), ("Normal", 2.into()), ("Hard", 3.into())]);
            }
            let rows = [(crate::i18n::tx("Cheats"), join(d, "allowCommands")), (crate::i18n::tx("Day time"), join(d, "DayTime")), (crate::i18n::tx("Raining"), join(d, "raining")), (crate::i18n::tx("Thundering"), join(d, "thundering"))];
            let rows: Vec<(&str, &str, f32)> = rows.iter().map(|(l, p)| (*l, p.as_str(), 160.0)).collect();
            cx.value_grid(ui, "mc_world", &rows);
            ui.weak(tr("Day time 0 is sunrise, 6000 noon, 13000 night."));
        });
    };
    // The shared columns draw the two panels one under the other when they are tabs, each full width.
    super::columns(ui, 360.0, 2, |ui, k| if k == 0 { left(ui, cx) } else { right(ui, cx) });
    let Some(p) = player else {
        ui.weak(tr("This world keeps its players in separate files. Open one from the world's playerdata folder (players/data in the newest versions) to edit a player."));
        return;
    };
    let ender = join(p, "EnderItems");
    for (title, id) in [("Inventory", "mc_inv"), ("Ender chest", "mc_ender")] {
        let items: Vec<Option<String>> = if id == "mc_inv" {
            inventory_items(cx, p)
        } else {
            (0..27).map(|s| slot_item(cx, &ender, s)).collect()
        };
        if cx.get(&if id == "mc_inv" { join(p, "Inventory") } else { ender.clone() }).is_none() {
            continue;
        }
        panel(ui, title, |ui| {
            let cells: Vec<Cell> = items.iter().map(|ip| item_cell(cx, ip.as_deref())).collect();
            let sel = selection(ui, id);
            if let Some(i) = cell_grid(ui, &cells, 9, sel, accent) {
                select(ui, id, if sel == Some(i) || cells[i].empty { None } else { Some(i) });
            }
            match selection(ui, id).and_then(|i| items.get(i)).and_then(|ip| ip.clone()) {
                Some(ip) => item_details(ui, cx, id, &ip),
                None => {
                    ui.weak(tr("Click an item to change it. Empty slots can't be filled from here (use the Tree tab)."));
                }
            }
            if id == "mc_inv" {
                ui.add_space(4.0);
                super::crafting::button(super::Game::Minecraft, ui, cx);
            }
        });
    }
}

fn item_details(ui: &mut Ui, cx: &mut GameCtx, id: &str, ip: &str) {
    let tag = join(ip, "tag");
    let comps = join(ip, "components");
    let rows = [
        ("Item", join(ip, "id")),
        ("Count", join(ip, "Count")),
        ("Count", join(ip, "count")),
        ("Damage taken", join(&tag, "Damage")),
        ("Damage taken", join(&comps, "minecraft:damage")),
    ];
    let rows: Vec<(&str, &str, f32)> = rows.iter().map(|(l, p)| (*l, p.as_str(), 160.0)).collect();
    cx.value_grid(ui, (id, "sel"), &rows);
    let list = enchantments(cx, ip);
    for (stored, title) in [(false, tx("Enchantments")), (true, tx("Stored enchantments"))] {
        let rows: Vec<(String, &str, f32)> = list.iter().filter(|e| e.stored == stored).map(|e| (e.name.clone(), e.level.as_str(), 80.0)).collect();
        if rows.is_empty() {
            continue;
        }
        ui.add_space(4.0);
        ui.label(RichText::new(tr_any(title)).strong());
        cx.value_grid(ui, (id, stored), &rows);
    }
    if !list.is_empty() {
        ui.weak(tr("Enchantment levels from 1 to 255 are accepted, and levels above the game's usual limit work. Adding or removing an enchantment isn't possible here (use the Tree tab)."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cx(root: &Value) -> GameCtx<'_> {
        GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None }
    }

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
    fn reads_enchantments_in_every_layout() {
        let root = json!({
            "old": {"id": "minecraft:diamond_sword", "Count": 1, "tag": {"Damage": 5, "Enchantments": [{"id": "minecraft:sharpness", "lvl": 5}, {"id": "minecraft:looting", "lvl": 3}]}},
            "book": {"id": "minecraft:enchanted_book", "tag": {"StoredEnchantments": [{"id": "minecraft:mending", "lvl": 1}]}},
            "wrapped": {"id": "minecraft:bow", "count": 1, "components": {"minecraft:damage": 9, "minecraft:enchantments": {"levels": {"minecraft:power": 5}, "show_in_tooltip": 1}}},
            "flat": {"id": "minecraft:axe", "count": 1, "components": {"minecraft:enchantments": {"minecraft:efficiency": 6, "minecraft:unbreaking": 3}, "minecraft:stored_enchantments": {"minecraft:fortune": 3}}},
            "none": {"id": "minecraft:stick", "count": 3}
        });
        let c = cx(&root);
        let names = |ip: &str| enchantments(&c, ip).into_iter().map(|e| (e.stored, e.name, e.level)).collect::<Vec<_>>();
        assert_eq!(names("/old"), vec![(false, "Sharpness".into(), "/old/tag/Enchantments/0/lvl".into()), (false, "Looting".into(), "/old/tag/Enchantments/1/lvl".into())]);
        assert_eq!(names("/book"), vec![(true, "Mending".into(), "/book/tag/StoredEnchantments/0/lvl".into())]);
        assert_eq!(names("/wrapped"), vec![(false, "Power".into(), "/wrapped/components/minecraft:enchantments/levels/minecraft:power".into())]);
        assert_eq!(
            names("/flat"),
            vec![
                (false, "Efficiency".into(), "/flat/components/minecraft:enchantments/minecraft:efficiency".into()),
                (false, "Unbreaking".into(), "/flat/components/minecraft:enchantments/minecraft:unbreaking".into()),
                (true, "Fortune".into(), "/flat/components/minecraft:stored_enchantments/minecraft:fortune".into()),
            ]
        );
        assert!(names("/none").is_empty());
        // Every level pointer resolves to a number.
        for ip in ["/old", "/book", "/wrapped", "/flat"] {
            for e in enchantments(&c, ip) {
                assert!(root.pointer(&e.level).is_some_and(Value::is_number), "{}", e.level);
            }
        }
    }

    #[test]
    fn armour_comes_from_slots_or_equipment() {
        let old = json!({"Inventory": [{"Slot": 0, "id": "minecraft:dirt"}, {"Slot": 103, "id": "minecraft:iron_helmet"}, {"Slot": -106, "id": "minecraft:shield"}]});
        let new = json!({"Inventory": [{"Slot": 1, "id": "minecraft:dirt"}], "equipment": {"head": {"id": "minecraft:iron_helmet", "count": 1}, "offhand": {"id": "minecraft:shield", "count": 1}}});
        let (a, b) = (cx(&old), cx(&new));
        let (old_items, new_items) = (inventory_items(&a, ""), inventory_items(&b, ""));
        assert_eq!(old_items.len(), 41);
        assert_eq!(old_items[36].as_deref(), Some("/Inventory/1"));
        assert_eq!(old_items[40].as_deref(), Some("/Inventory/2"));
        assert_eq!(new_items[1].as_deref(), Some("/Inventory/0"));
        assert_eq!(new_items[36].as_deref(), Some("/equipment/head"));
        assert_eq!(new_items[40].as_deref(), Some("/equipment/offhand"));
        assert!(new_items[37].is_none());
    }
}
