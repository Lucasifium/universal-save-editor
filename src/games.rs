//! The games the editor knows, where each keeps its saves, and finding them on this
//! computer (the "Select game" list).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A folder to look in, relative to one of the usual places.
#[derive(Clone, Copy, Debug)]
pub enum Base {
    /// %APPDATA% (Roaming).
    AppData,
    /// %LOCALAPPDATA%.
    LocalAppData,
    /// %USERPROFILE%\AppData\LocalLow (Unity games).
    LocalLow,
    /// The Documents folder (wherever Windows has it).
    Documents,
    /// The Documents folder shared by everyone on the computer.
    PublicDocuments,
    /// %USERPROFILE%\Saved Games.
    SavedGames,
    /// The user's own folder (%USERPROFILE%), for games that keep saves right inside it.
    UserProfile,
    /// Steam\userdata\<account>\<app id>\ for this app id.
    SteamUser(&'static str),
    /// A game's install folder in any Steam library.
    SteamGame(&'static str),
    /// %ProgramFiles(x86)% (Ubisoft Connect keeps saves there).
    ProgramFilesX86,
    /// %ProgramData% (old PopCap games keep profiles there).
    ProgramData,
    /// Unity PlayerPrefs: the exported registry values (Windows), `~/.config/unity3d` (Linux)
    /// and `~/Library/Preferences` (macOS).
    UnityPrefs,
    /// The Xbox app / PC Game Pass save container of this Store package (`*`: every package).
    GamePass(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct GameInfo {
    pub name: &'static str,
    /// What the editor can do with it.
    pub support: &'static str,
    /// The usual folder, as people would write it.
    pub folder: &'static str,
    /// What the files are called.
    pub files: &'static str,
    /// Where to look; `*` in a folder name matches any folder (account ids, profiles).
    pub places: &'static [(Base, &'static str)],
    /// File names to list (`*` and `?` wildcards, any case).
    pub patterns: &'static [&'static str],
    /// How many folders below each place to search.
    pub depth: usize,
}

/// Whether a `folder` or `files` text has prose to translate, as opposed to being only a path or
/// a file pattern: it does when two ordinary lowercase words follow each other, separated by a
/// space ("next to the ROM", "inside the save folder"). A path segment (`Saved Games\\Foo bar`,
/// `%APPDATA%\\x`), a pattern (`*.sav`), a placeholder (`<game id>`) or a capitalised name never
/// counts as a word.
pub fn has_prose(s: &str) -> bool {
    let word = |t: &str| {
        let t = t.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '(' | ')'));
        t.len() >= 2 && t.chars().all(|c| c.is_ascii_lowercase() || c == '\'' || c == '-') && t.chars().next().is_some_and(|c| c.is_ascii_lowercase())
    };
    let mut prev = false;
    for t in s.split(' ') {
        let w = word(t);
        if w && prev {
            return true;
        }
        prev = w;
    }
    false
}

/// The texts of the game list that are translated: every `support`, and the `folder` and `files`
/// that have prose (see `has_prose`).
#[cfg(test)]
pub fn translatable_texts() -> Vec<&'static str> {
    let mut out = vec![];
    for g in GAMES {
        out.push(g.support);
        for t in [g.folder, g.files] {
            if has_prose(t) {
                out.push(t);
            }
        }
    }
    out
}

/// `g.support` in the language in use.
pub fn support_text(g: &GameInfo) -> &'static str {
    crate::i18n::tr_any(g.support)
}

/// `g.folder` in the language in use (paths and patterns stay as they are).
pub fn folder_text(g: &GameInfo) -> &'static str {
    if has_prose(g.folder) { crate::i18n::tr_any(g.folder) } else { g.folder }
}

/// `g.files` in the language in use (paths and patterns stay as they are).
pub fn files_text(g: &GameInfo) -> &'static str {
    if has_prose(g.files) { crate::i18n::tr_any(g.files) } else { g.files }
}

const FULL: &str = "Game screen";
const SUBNAUTICA: &str = "Game screen: health, food, water and oxygen, battery charge, the inventory with 41 materials and supplies to add by name, over 100 blueprints and the game mode";
const BELOW_ZERO: &str = "Game screen: health, food, water and oxygen, battery charge and the game mode";
const KENSHI: &str = "Game screen: cats, faction relations and research (quick.save), and each squad member's attributes, skills, health and bags (.platoon files)";
const VALUES: &str = "Values and Tree";
const HEX: &str = "Hex view and Value search (find a number you know, then change it)";
const METRO: &str = "Game screen for the level saves (.player); the auto save is unpacked for Value search. Metro Exodus has a Max crafting materials button that fills metal and chemicals to 300 (the Reader and Ranger Hardcore limit; Normal allows more)";
const RGG_Y6: &str = "Game screen: money, HP and Kiryu's five experience pools; decrypted, with its checksum kept right";
const RGG_BASIC: &str = "Decrypted, with its checksum kept right; values in the Tree";
const HEX_UNPACKED: &str = "Unpacked for Value search (find a number you know, then change it); packed again on save";
const XCOM2: &str = "Game screen: HQ resources and soldiers (rank, kills, missions, ability points, stats including armour and shield) and, in War of the Chosen, the abilities each soldier has learned (tick to teach, untick to forget). Weapons and armour can move to another tier. The save may change size";
const STALKER: &str = "Game screen: money, rank and reputation, how many supplies and ammo boxes you carry, the rounds in each box, and the condition of weapons and suits. The save may change size";
const CIV5: &str = "Game screen: every civilization's gold, the last turn, the victory conditions and the game options (barbarians, city razing, policy saving and the rest). The packed game data is packed again on save";
const CIV6: &str = "Game screen: settings, mods and each civilisation (human or AI, whose turn it is, gold); gold is in the packed game state, which is packed again when it changes; faith and the map aren't mapped";
const CIV7: &str = "Game screen: every civilization's gold and influence, with its leader, who plays it, the turn, age, speed and map size. The packed game data is packed again on save";
const BORDERLANDS: &str = "Game screen: level, experience, skill points, money, Eridium, Seraph crystals and Torgue tokens, ammo and ammo SDUs, the backpack and bank SDUs (with the room they give), weapon slots and playthroughs completed (which opens True and Ultimate Vault Hunter Mode); gear in the backpack and bank: change each item's level, remove gear that isn't equipped, copy BL2(…) gear codes and add gear from codes. Packing and checksums are redone on save.";
const BORDERLANDS_TPS: &str = "Game screen: level, experience, skill points, money, Moonstone, ammo and ammo SDUs, the backpack and bank SDUs (with the room they give), weapon slots and playthroughs completed; gear in the backpack and bank: change each item's level, remove gear that isn't equipped, copy BLOZ(…) gear codes and add gear from codes. Packing and checksums are redone on save.";
const BORDERLANDS3: &str = "Game screen: level and experience, skill points, money, Eridium, ammo and SDU levels; gear by name, rarity and maker: change each item's level, remove gear that isn't equipped, copy BL3(…) gear codes and add gear from codes. The profile (profile.sav): golden, diamond and Vault Card keys, Guardian Rank tokens, bank and lost loot SDUs, bank gear the same way, and unlocking every character skin, head, ECHO theme, emote, room decoration, weapon skin and trinket. Encrypted again on save.";
const WONDERLANDS: &str = "Game screen: level and experience (to 40), skill points, gold (to 2 billion), moon orbs (to 16,000), Lost Souls, the six hero stats (1 to 30), the chaos level up to the highest unlocked, and ammo; gear is listed (slot, favourite/junk), not edited. The profile (profile.sav): Skeleton Keys, Myth Rank, bank and lost loot SDUs, and unlocking every cosmetic. Encrypted again on save.";
const TRUCKSIM: &str = "Game screen: money, loan limit, experience, skills and ADR classes, each vehicle's fuel, odometer and wear, with buttons to max skills, fill every tank and repair everything. Packed (ScsC) saves are unpacked and packed again with their checksum.";
const MGSV: &str = "Game screen: GMP (and the FOB wallet), heroism and demon points, every Mother Base staff member (rank, skill, section, morale, proficiency, stat bonus; buttons to promote everyone to S++ and max morale), resource stockpiles with a Max crafting materials button, a button to open every Mother Base section, and the Mother Base and lifetime-statistics counters; every other variable in the save is in the Tree under the game's own variable names. The save's encryption and checksum are redone on write";
const X4: &str = "Game screen: credits, faction standing, the pilot's inventory and the skills of the crew";
const TOTALWAR: &str = "Game screen: every faction's treasury, yours first, with a button to fill it";
const FALLOUT12: &str = "Game screen: S.P.E.C.I.A.L., hit points, level, experience, skill points, skills, traits, tagged skills, perk ranks, radiation, poison, kills, bottle caps and inventory counts.";
const DEUS_EX: &str = "Game screen for JC Denton: credits, skill points, bioelectric energy, health per body part, ammo, medkits and other item counts, skill and augmentation levels (values the game left out can't be set).";
const KOTOR: &str = "Game screen: the player and party members (attributes, skills, feats, Force powers, HP and Force points, XP) and how many of each item the party carries from SAVEGAME.sav; every story variable (the global flags and numbers: choices and quest steps, by the game's own names) from GLOBALVARS.res; credits, party XP and (KOTOR II) influence, components and chemicals from PARTYTABLE.res.";
const COTL: &str = "Game screen: level, hearts and fervour, the cult's name, faith and levels, every item by name with new ones added, each follower's level, loyalty, needs and traits, a swap for each doctrine you declared, and tarot cards, relics, weapons, curses, fleeces, outfits and follower forms to unlock. Opens the encrypted slots of version 1.5 and later and the older JSON ones";
const FALLOUT_SHELTER: &str = "Game screen: caps, food, power, water, Stimpaks, RadAway, Nuka-Cola Quantum and the boxes to open, the weapons, outfits and junk in storage, crafting recipes, and every dweller's gear, level, happiness, health, radiation and S.P.E.C.I.A.L. Decrypted and encrypted again on save";
const DRG: &str = "Game screen: credits, perk points, vanity mastery and forge XP, each dwarf's XP and retirements, and the minerals and brewing ingredients";
const SCHEDULE_I: &str = "Game screens for the save's own files: the cash and items you carry, storage racks, bank balance, rank, product prices, relationships, dealers' cash, time of day and the organisation's name";
const SOTF: &str = "Game screens for PlayerStateSaveData.json (health, stamina, hydration, rest, strength) and PlayerInventorySaveData.json (items carried by name, and more to add), with a Max crafting materials button that fills logs, sticks, rocks, bones, cloth, wire, rope, leaves and other materials to the game's own carrying limits. SaveData.json has Kelvin and Virginia: their health, energy and affection, and a button that brings them back if they died";
const DEATH_MUST_DIE: &str = "Game screen: gold, runs, wins, streaks, play time and the bonuses on worn, carried and stashed gear";
const CUPHEAD: &str = "Game screen: coins and deaths for both players, Djimmi's wishes and the unlocks (expert mode, filters, Boatman)";
const ANTIMATTER: &str = "Game screen: antimatter, infinity points, eternity points, reality machines and the counters behind them (galaxies, boosts, replicanti, dilation, perk points). Opens the text from Options > Saving > Export save as file (PC and mobile formats)";
const P3R: &str = "Game screen: yen, difficulty, every item by name, the Personas you carry and the compendium, each party member's level, stats and skills, the three social stats and every Social Link rank. Also opens Episode Aigis saves";
const HL1: &str = "Game screen: health, armour, flashlight, ammo by type and each weapon's magazine, changed in place. Values the game left out because they're zero (no armour, an empty magazine) can't be set.";
const HL2: &str = "Game screen: health, armour, suit power, ammo by type and each weapon's magazines, changed in place. Values the game left out because they're zero (no armour, an empty magazine) can't be set.";
const HL2_EPISODES: &str = "Game screen: health, armour, suit power, ammo by type and each weapon's magazines, changed in place. Values the game left out because they're zero (no armour, an empty magazine) can't be set.";
const BLACK_MESA: &str = "Game screen: health, armour, ammo by type (9mm, .357, buckshot, uranium and the rest) and each weapon's magazine, changed in place. Values the game left out because they're zero (no armour, an empty magazine) can't be set.";
const HL_ALYX: &str = "Game screen: health, resin, and pistol, shotgun and rapidfire ammo in the backpack, changed in place; the weapons Alyx has are listed. The Load menu keeps showing the old numbers until the game saves again.";
const STARBOUND: &str = "Game screen: items by name in every bag, pixels and other currencies, techs, recipes, the ship, health and food";
const FFRESONANCE: &str = "Game screen: Gil and play time; each character's level (shown from the experience), experience, HP, MP, enemies defeated and bonus stats; each Vision's awakening and mastery points; item quantities with a Max consumables button (99 each, key items left alone); the artifacts you hold, switched on or off. Decrypted and encrypted again with the checksum rewritten.";
const EXPEDITION33: &str = "Game screen: gold; each party member's level, experience, action points, health, attribute points and Lumina from Colours of Lumina; each weapon's level; item counts (cosmetics left out)";
const FALLOUT3NV: &str = "Game screen: bottle caps, experience, karma, S.P.E.C.I.A.L., the lasting bonus of each skill (as from skill books), carried items and perks. Ammo, aid items, crafting parts and regular perks can be added";
const WASTELAND3: &str = "Game screen: money, each ranger's level, XP, hit points, attributes, skills by name and unspent points, item quantities, fame and faction reputation; unpacked (LZF) and packed again on save.";
const VALHEIM: &str = "Game screen for characters saved with profile versions 33 to 47: health, stamina, skills, looks and the Forsaken power. Add, swap or remove items by name and set their stack, quality and durability up to what the game allows (gold is Coins). Buttons repair or upgrade all your gear, fill the crafting materials you carry, and unlock every recipe, material, trophy and biome. A character whose layout isn't recognised opens read-only.";
const TERRARIA_PLR: &str = "Game screen: life and mana, permanent upgrades, inventory, equipment and storage as item grids, with a Max crafting materials button (characters from 1.4.4 on) that fills the ores, bars, gems, woods, monster drops and other materials you already have to 9999, leaving critters, fish and boss summons alone.";
const STARDEW: &str = "Game screen: gold, Qi Gems, health, energy, skills, professions, friendships and farm details. Put items in the backpack by name (version 1.6), fill crafting materials to 999, and change recipes, collections, Community Center bundles and mail flags. The load menu's summary file (SaveGameInfo) follows your edits.";
const MINECRAFT: &str = "Game screen: health, food, XP, game mode, position, world settings and game rules, plus every slot of the inventory, armour and ender chest. Fill empty slots, swap or remove items, set counts, repair tools, choose potions, and add or remove enchantments. Opens level.dat, a world's player files and game_rules.dat, with a Max crafting materials button that fills the ingots, raw ores, gems, string, leather and other materials already carried to 64, leaving ender pearls, eyes of ender and other progression items alone. Bedrock Edition opens too: a world's level.dat (game mode, difficulty, cheats, game rules) and an exported .mcworld or the newest .log in the world's db folder (the player's items, health, XP and position)";
const PDX_CK3: &str = "Game screen: your ruler's gold, prestige, piety, influence, renown, skills, health, stress, dread and lifestyle experience. Personality, education and inherited traits can be swapped or removed by name, for you, your spouses and your children. Ironman saves can be edited and stay ironman";
const PDX_VIC3: &str = "Game screen: the treasury, investment pool, infamy and the progress of each technology. Ironman saves can be edited and stay ironman. Fields outside this screen show as numbers";
const PDX_IMPERATOR: &str = "Game screen: gold, manpower, political influence, stability and the country's other values, technology levels, and the ruler's attributes. Ironman saves can be edited and stay ironman";
const PDX_EU5: &str = "Game screen: gold, manpower, stability, prestige, estate satisfaction, societal values, and the abilities of your ruler, heir and consort. Ironman saves can be edited and stay ironman. Debug-mode text saves open too";
const IE_BG: &str = "Game screen: party gold and reputation; each party member's experience, hit points, levels, abilities, alignment and item stacks or charges (BALDUR.gam); every global variable by name (quest stages, who has joined, story choices)";
const IE_IWD: &str = "Game screen: party gold and reputation; each party member's experience, hit points, levels, abilities, alignment and item stacks or charges (BALDUR.gam, the same layout as Baldur's Gate: EE).";
const IE_PST: &str = "Game screen: the party's coppers; the Nameless One's and each companion's experience, level, hit points, abilities, alignment and item stacks (BALDUR.gam, same layout as the other Enhanced Editions); every global variable by name (quest stages, story choices)";
const DAO: &str = "Game screen: party money, the Warden's and followers' level, experience, attributes and unspent points, approval, backpack stack sizes.";
const GOLDEN_SUN: &str = "Game screen: every file in the flash with its coins, each party member's level, experience, HP/PP, base stats and items, and the Djinn per element (give one to a character, set it or put it on standby, or take it away); in Golden Sun, the story choices the password carries into The Lost Age; checksums kept right.";
const NES_FOLDER: &str = r"The emulator's save folder: Mesen keeps <ROM name>.sav in Saves\, FCEUX in sav\, RetroArch in saves\";
const GENESIS_FOLDER: &str = r"The emulator's save folder: BlastEm keeps it in its own folder for the game, Kega Fusion next to the ROM or in its battery RAM folder, RetroArch in saves\";
const SMS_FOLDER: &str = r"The emulator's save folder: Kega Fusion keeps it next to the ROM or in its battery RAM folder, RetroArch in saves\";
const SATURN_FOLDER: &str = r"The emulator's save folder: Mednafen keeps <ROM name>.bkr (the console's memory) and .bcr (the cartridge) in sav\, RetroArch in saves\";
const SNES_FOLDER: &str = r"The emulator's save folder: Snes9x keeps <ROM name>.srm in Saves\, bsnes and higan next to the ROM, RetroArch in saves\";
const SWITCH_FOLDER: &str = r"An emulator's save folder or a dump from your own console: yuzu-style emulators keep it under nand\user\save\0000000000000000\<profile>\<title id>, Ryujinx under bis\user\save\<number>\0";
const GB_FOLDER: &str = r"The emulator's save folder: BGB and SameBoy keep <ROM name>.sav next to the ROM, RetroArch in saves\";
const N64_FOLDER: &str = r"The emulator's save folder: Project64 keeps <ROM name>.eep in Save\, Mupen64Plus and RetroArch next to their data (RetroArch: saves\)";
const GC_FOLDER: &str = r"Dolphin keeps GameCube saves as .gci files in its User\GC folder, under the region and then Card A (Windows: Documents\Dolphin Emulator\GC or %APPDATA%\Dolphin Emulator\GC); export one from a card with Dolphin's memory card manager";
const WII_FOLDER: &str = r"Dolphin keeps Wii saves in its User\Wii\title folder, in a folder named after the game (00010000 and the game ID) with the file in its data folder. The Wii and Dolphin keep GameData.bin encrypted: only a decrypted copy works, for example one exported with a Wii save manager";
const DS_FOLDER: &str = r"The emulator's save folder: melonDS keeps <ROM name>.sav next to the ROM, DeSmuME keeps <ROM name>.dsv in its Battery folder";
const GBA_FOLDER: &str = r"The emulator's save folder: mGBA and VisualBoyAdvance-M keep <ROM name>.sav next to the ROM (or in the save folder set in their options)";

const PS1_FOLDER: &str = r"The emulator's memory card folder: DuckStation keeps shared_card_1.mcd in Documents\DuckStation\memcards, ePSXe keeps its cards in memcards\ in its install folder. A single save exported as .mcs, .psx or .psv opens too";

const PS2_FOLDER: &str = r"The emulator's memory card folder: PCSX2 keeps its cards in Documents\PCSX2\memcards. A single save exported as .psu, .max, .cbs, .xps or .psv opens too";

macro_rules! game {
    ($name:expr, $support:expr, $folder:expr, $files:expr, [$($place:expr),*], [$($pat:expr),*], $depth:expr) => {
        GameInfo { name: $name, support: $support, folder: $folder, files: $files, places: &[$($place),*], patterns: &[$($pat),*], depth: $depth }
    };
}

use Base::*;

/// Alphabetical.
pub const GAMES: &[GameInfo] = &[
    game!(".hack (PlayStation 2)", "Game screen for .hack//Infection, Mutation, Outbreak and Quarantine: play time, unlocked servers, each party member's class, level, experience, money, affection and stats, and the items in Elf's Haven; each dhdata file of the save folder is one slot, and its checksum and preview in the system file are written again", PS2_FOLDER, r"<game id>DOTHACK/dhdata01 … dhdata12 inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!(".hack//G.U. (PlayStation 2)", "Game screen: Haseo and everyone who joins the party, with level, experience toward the next level, GP, HP, SP, attack, defense and elements", PS2_FOLDER, r"<game id>HACKGU1/data01 … data07 inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("10 Million Pixels", "Game screen: each ball's damage, speed and recall", "the game's own folder", r"slot<N>\ballStats_<colour>.json", [(SteamGame("10 Million Pixels"), "")], ["ballStats_*.json"], 4),
    game!("18 Wheels of Steel: Convoy", "Game screen: money, points and totals", r"Documents\18 WoS Convoy\save", r"save<N>.sii", [(Documents, r"18 WoS Convoy\save")], ["save*.sii"], 1),
    game!("18 Wheels of Steel: Haulin' and American Long Haul", "Game screen: money, police attention and deliveries until the next hire", r"Documents\18 WoS Haulin\save, Documents\18 WoS American Long Haul\save", r"game.sii", [(Documents, r"18 WoS Haulin\save"), (Documents, r"18 WoS American Long Haul\save")], ["game.sii"], 2),
    game!("20 Minutes Till Dawn", "Game screen: souls and the darkness level unlocked", r"AppData\LocalLow\Flanne\MinutesTillDawn", r"gamedata.json", [(LocalLow, r"Flanne\MinutesTillDawn")], ["gamedata.json"], 1),
    game!("3-D Ultra Pinball: Creep Night", "Game screen: score and continues", "<install folder>", "<save name>.sav", [(SteamGame("3-D Ultra Pinball Creep Night"), "")], ["*.sav"], 1),
    game!("3D Dot Game Heroes (PS3, emulator saves)", "Game screen: gold, life, magic, shield, bombs, arrows, potions, tools, every sword and how far it is forged, inns and bestiary", r"RPCS3 keeps it in dev_hdd0\home\00000001\savedata, in a folder for each save slot", r"DATA.SAV", [(Documents, "RPCS3")], ["DATA.SAV"], 3),
    game!("7 Days to Die", "Game screen: level and skill points, health, stamina, food and water, attributes, perks, crafting skills and every book, plus the toolbelt and backpack: stack amounts, gear quality and repairs, adding materials, food, medicine and ammo by name, and a Max crafting materials button", r"%APPDATA%\7DaysToDie\Saves\<world>\<save>\Player", "<id>.ttp", [(AppData, r"7DaysToDie\Saves")], ["*.ttp"], 1),
    game!("9 Kings", "Game screen: each king's experience, the unlocked kings and challenges, and the extra game modes", r"%USERPROFILE%\AppData\LocalLow\SadSocket\9Kings", r"9KingsSettings.json", [(LocalLow, r"SadSocket\9Kings")], ["9KingsSettings.json"], 1),
    game!("9 Monkeys of Shaolin", "Game screen: the upgrade points of both players", r"%LOCALAPPDATA%\9MonkeysOfShaolin\Saved\SaveGames", r"UpgradeTreeSaveFile.sav", [(LocalAppData, r"9MonkeysOfShaolin\Saved\SaveGames")], ["UpgradeTreeSaveFile.sav"], 1),
    game!("9 Years of Shadows", "Game screen: money, health and magic upgrades, notes, armor and moves", r"AppData\LocalLow\Halberd Studios\9 Years of Shadows\SaveData", r"NineYearsSaveLog<N>.sf", [(LocalLow, r"Halberd Studios\9 Years of Shadows\SaveData")], ["NineYearsSaveLog?.sf"], 1),
    game!("A Dance of Fire and Ice", "Game screen: tries on the first worlds", r"<install folder>\User", "data.sav", [(SteamGame("A Dance of Fire and Ice"), "User")], ["data.sav"], 1),
    game!("A Game About Digging A Hole", "Game screen: money, dynamite, lamps, battery, health and the levels of drill, jetpack, battery and inventory", r"%LOCALAPPDATA%\DiggingGame\Saved\SaveGames", r"MainSave.sav", [(LocalAppData, r"DiggingGame\Saved\SaveGames")], ["MainSave.sav"], 1),
    game!("A Hat in Time", "Game screen: Pons, yarn, Rift tokens and extra badge pins, with the hats and decorations you own", r"<install folder>\HatinTimeGame\SaveData", r"slot1.hat", [(SteamGame("HatinTime"), r"HatinTimeGame\SaveData")], ["slot*.hat"], 1),
    game!("A Juggler's Tale", "Game screen: the chapter and the chapters unlocked", r"%LOCALAPPDATA%\ajugglerstale\Saved\SaveGames", "saveslot.sav", [(LocalAppData, r"ajugglerstale\Saved\SaveGames")], ["saveslot.sav"], 1),
    game!("A Knight's Quest", "Game screen: gold, health and keys", r"%LOCALAPPDATA%\AKnightsQuest\Saved\SaveGames", r"AKQ Save <N>.sav", [(LocalAppData, r"AKnightsQuest\Saved\SaveGames")], ["AKQ Save ?.sav"], 1),
    game!("A Short Hike", "Game screen: coins, golden feathers, sticks and shells", r"%USERPROFILE%\AppData\LocalLow\adamgryu\A Short Hike", r"GameSaveNew.mountain", [(LocalLow, r"adamgryu\A Short Hike")], ["GameSaveNew.mountain"], 1),
    game!("A Tale of Paper: Refolded", "Game screen: finished and open levels and the collectibles", r"%LOCALAPPDATA%\ATaleOfPaper\Saved\SaveGames", "SlotName.sav", [(LocalAppData, r"ATaleOfPaper\Saved\SaveGames")], ["SlotName.sav"], 1),
    game!("A Total War Saga: Thrones of Britannia", TOTALWAR, r"%APPDATA%\The Creative Assembly\ThronesofBritannia\save_games", r"<name>.save", [(AppData, r"The Creative Assembly\ThronesofBritannia\save_games")], ["*.save"], 1),
    game!("Abiotic Factor", "Game screen: money, needs, health, skills and item stacks", r"%LOCALAPPDATA%\AbioticFactor\Saved\SaveGames\<Steam id>\Worlds", r"<world>\*.sav", [(LocalAppData, r"AbioticFactor\Saved\SaveGames\*\Worlds")], ["*.sav"], 3),
    game!("Absolum", "Game screen: the Crystals, Primordial Seeds, Imbued Fruits and Radiance level of each slot", r"%LOCALAPPDATA%\Absolum_SaveGame_Steam\<account>", "Save.bin", [(LocalAppData, "Absolum_SaveGame_Steam")], ["Save.bin"], 3),
    game!("Abyssus", "Game screen: soul fragments and difficulty points", r"%LOCALAPPDATA%\Abyssus\Saved\SaveGames", "Profile1.sav", [(LocalAppData, r"Abyssus\Saved\SaveGames")], ["Profile?.sav"], 2),
    game!("ABZÛ", "Game screen: the shells, meditation statues and hidden pools found (none or all of each) and whether the game is finished", r"%LOCALAPPDATA%\AbzuGame\Saved\SaveGames", "ABZU.sav", [(LocalAppData, r"AbzuGame\Saved\SaveGames")], ["ABZU.sav"], 1),
    game!("Ace Combat 8: Wings of Theve", "Game screen: MRP, score and aircraft set slots. The packed save is unpacked and its checksum written again", r"%LOCALAPPDATA%\BANDAI NAMCO Entertainment\ACE COMBAT 8\Saved\SaveGames", "Campaign.sav, System.sav", [(LocalAppData, r"BANDAI NAMCO Entertainment\ACE COMBAT 8\Saved\SaveGames")], ["Campaign.sav", "System.sav"], 2),
    game!("Act of War: Direct Action", "Game screen: your money", r"<install folder>\AOW\Save", "<save name>.sav", [(ProgramFilesX86, r"Atari\Act of War - Direct Action\AOW\Save")], ["*.sav"], 2),
    game!("ActRaiser (SNES, emulator saves)", "Game screen: level, lives, HP, SP, magic, items and the best scores", SNES_FOLDER, r"<ROM name>.srm", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*ActRaiser*.srm", "*ActRaiser*.sav"], 3),
    game!("Adrenalin: Extreme Show", "Game screen: the money a new game starts with", r"<install folder>\Game", r"local_player.cfg", [(SteamGame("Adrenalin Extreme Show"), "Game")], ["local_player.cfg"], 1),
    game!("Advance Wars (GBA, emulator saves)", "Game screen: coins, points, COs, maps, campaign ranks and War Room records of the newest save", GBA_FOLDER, r"<ROM name>.sav (64 or 128 KiB flash)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Advance Wars*.sav"], 3),
    game!("Advance Wars 1+2: Re-Boot Camp (Switch)", "Game screen: the officers and extras bought in Hachi's shop", SWITCH_FOLDER, "gameState (title id 0100300012F2A000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["gameState"], 4),
    game!("Afterimage", "Game screen: coins, health, mana, attack, defence, potions, ingredients, food and trade goods", r"%LOCALAPPDATA%\Afterimage\Saved\SaveGames", r"GameSave<n>.aisav", [(LocalAppData, r"Afterimage\Saved\SaveGames")], ["GameSave?.aisav"], 1),
    game!("Against the Storm", "Opens as JSON: goods in storage, reputation and impatience, hostility, the year and season, orders and hearths in Save.save; food stockpiles, machinery, artifacts and the Smoldering City level in MetaSave.save. Every value by name; the game's own backups are left alone", r"%USERPROFILE%\AppData\LocalLow\Eremite Games\Against the Storm", r"Save.save (the settlement), MetaSave.save (world map)", [(LocalLow, r"Eremite Games\Against the Storm")], ["Save.save", "MetaSave.save"], 1),
    game!("Agarest: Generations of War", "Game screen: gold, TP, EP, and each character's level, experience, HP and stats", r"Documents\My Games\Ghostlight Ltd\Agarest - Generations of War", r"Agarest<NN>.sav", [(Documents, r"My Games\Ghostlight Ltd\Agarest - Generations of War")], ["Agarest??.sav"], 1),
    game!("Agatha Christie - Hercule Poirot: The First Cases", "Game screen: clues, mind maps, deductions, conversations and achievements", r"%USERPROFILE%\AppData\LocalLow\Microids\Agatha Christie - Hercule Poirot_ The First Cases", "GameData_v3.bin", [(LocalLow, r"Microids\Agatha Christie - Hercule Poirot_ The First Cases")], ["GameData_v3.bin"], 1),
    game!("Age of Empires II: Definitive Edition", "Game screen: food, wood, stone and gold of every player", r"%USERPROFILE%\Games\Age of Empires 2 DE\<id>\savegame", "<save name>.aoe2spgame", [(UserProfile, r"Games\Age of Empires 2 DE\*\savegame")], ["*.aoe2spgame"], 1),
    game!("Age of Empires II: The Age of Kings", "Game screen: food, wood, stone and gold of every player, in The Age of Kings and The Conquerors", r"<install folder>\SaveGame", "<save name>.gam, .gax", [(ProgramFilesX86, r"Microsoft Games\Age of Empires II\SaveGame")], ["*.gam", "*.gax"], 2),
    game!("Age of Empires III", "Game screen: each home city's name, explorer, level, experience and shipment points", r"Documents\My Games\Age of Empires 3\Savegame", r"sp_<city>_homecity.xml", [(Documents, r"My Games\Age of Empires 3\Savegame")], ["*homecity*.xml", "HomeCity*.xml"], 1),
    game!("Age of Pirates 2: City of Abandoned Ships", "Game screen: money, level, reputation, health, skills, attributes, the ship, its crew and cargo", r"<install folder>\SAVE", r"<save name>", [(SteamGame("Age of Pirates 2 City of Abandoned Ships"), "SAVE")], ["*"], 1),
    game!("Age of Pirates: Caribbean Tales", "Game screen: money, level, skill points, all eleven skills, the ship and its cargo", r"<install folder>\SAVE", r"<save name>", [(SteamGame("Age of Pirates Caribbean Tales"), "SAVE")], ["*"], 1),
    game!("Agents of Mayhem", "Game screen: cash, intel, dark matter and tech", r"Steam\userdata\<account>\304530\remote", "aom_save.sf_pc", [(SteamUser("304530"), "remote")], ["aom_save.sf_pc"], 1),
    game!("Alaskan Road Truckers", "Game screen: money, loan, reputation, levels and skill points, hunger, sleep and warmth, each truck's fuel and what you carry", r"%LOCALAPPDATA%\ATS\Saved\SaveGames", r"<profile>\Save<N>.sav", [(LocalAppData, r"ATS\Saved\SaveGames")], ["Save*.sav"], 2),
    game!("Albacete Warrior", "Game screen: health, shields, healing items and score", r"AppData\LocalLow\<developer>\Albacete Warrior", "Save.dat", [(LocalLow, r"*\Albacete Warrior")], ["Save.dat"], 2),
    game!("Albert Odyssey: Legend of Eldean (Saturn, emulator saves)", "Game screen: the HP, MP and experience of the party", SATURN_FOLDER, "<ROM name>.bkr", [(Documents, "Mednafen"), (Documents, "ROMs")], ["*Albert Odyssey*.bkr", "*Albert Odyssey*.srm"], 3),
    game!("Albion", "Game screen: gold, rations, experience, attributes, skills, spells and backpack items of every companion", r"<install folder>\SAVES (GOG: GOG Games\Albion\SAVES)", "SAVE.<number>", [(ProgramFilesX86, r"GOG Galaxy\Games\Albion")], ["SAVE.*"], 3),
    game!("Alien Hallway 2", "Game screen: your money", r"<install folder>\saves", "save.ini", [(SteamGame("Alien Hallway 2"), r"saves")], ["save.ini"], 2),
    game!("Alien Market Simulator", "Game screen: money, day, level and experience", r"AppData\LocalLow\Silly Sloth Studios\Alien Market Simulator", r"SaveFile.save", [(LocalLow, r"Silly Sloth Studios\Alien Market Simulator")], ["SaveFile.save"], 1),
    game!("Alien Shooter 2: Conscription and Vengeance", "Game screen: money, experience, skill points and every skill, saved at the start of each mission", r"Documents\AlienShooter2 Conscription Saves\Saves\Profile<N>, <install folder>\Saves\Profile<N>", r"<N>.cfg", [(Documents, r"AlienShooter2 Conscription Saves\Saves\Profile*")], ["??.cfg"], 1),
    game!("Aliens: Dark Descent", "Game screen: materials, xeno samples, engineers, physicians, tools, medikits, sentry guns, and each marine's experience and lost health", r"%LOCALAPPDATA%\ASF\Saved\SaveGames", "Otago and mission saves (.sav)", [(LocalAppData, r"ASF\Saved\SaveGames"), (LocalAppData, r"ASF\Saved\SaveGames\*")], ["*Otago*", "*.sav"], 1),
    game!("Aliens: Fireteam Elite", "Game screen: account level and experience, rank, difficulty, money, and the level and experience of every class and weapon by name", r"%LOCALAPPDATA%\Endeavor\Saved\SaveGames", r"char.sav (char_escrow.sav and char_knowngood.sav are the game's backups)", [(LocalAppData, r"Endeavor\Saved\SaveGames")], ["char.sav"], 1),
    game!("Alone in the Dark (2024)", "Game screen: the whiskey and ammunition you are carrying", r"%LOCALAPPDATA%\AloneInTheDark\Saved\SaveGames", "save_0.sav", [(LocalAppData, r"AloneInTheDark\Saved\SaveGames")], ["save_*.sav"], 1),
    game!("Alpha Prime", "Game screen: health, oxygen and ammo", r"<Steam library>\steamapps\common\Alpha Prime\save", "l<number>.sav", [(SteamGame("Alpha Prime"), r"save")], ["l*.sav"], 1),
    game!("Alpha Protocol", "Game screen: money, level, experience, skill points, skill ranks, ammunition and gadget counts from a checkpoint", r"Documents\Alpha Protocol\Checkpoints", "<name>.sav", [(Documents, r"Alpha Protocol\Checkpoints")], ["*.sav"], 1),
    game!("Alwa's Awakening", "Game screen: health, keys, orbs and magic", r"%USERPROFILE%\AppData\LocalLow\EldenPixels\Alwa's Awakening", r"playerInfo<n>.dat", [(LocalLow, r"EldenPixels\Alwa's Awakening")], ["playerInfo?.dat"], 1),
    game!("American Conquest", "Game screen: which campaign missions are open", r"<install folder>\Players", "<player>.txt", [(SteamGame("American Conquest"), "Players"), (ProgramFilesX86, r"GOG Galaxy\Games\American Conquest\Players")], ["*.txt"], 1),
    game!("American Conquest: Fight Back", "Game screen: which campaign missions are open", r"<install folder>\Players", "<player>.txt", [(SteamGame("American Conquest Fight Back"), "Players"), (ProgramFilesX86, r"GOG Galaxy\Games\American Conquest Fight Back\Players")], ["*.txt"], 1),
    game!("American Fugitive", "Game screen: cash, upgrade points, health, ammunition and upgrade levels", r"%USERPROFILE%\AppData\LocalLow\Fallen Tree Games Ltd\American Fugitive\SaveGame\SceneMap_default", r"AllManagers.dat.bson", [(LocalLow, r"Fallen Tree Games Ltd\American Fugitive\SaveGame\SceneMap_default")], ["AllManagers.dat.bson"], 1),
    game!("American McGee's Alice", "Game screen: health and willpower", r"<game folder>\base\save", "<level>.sav", [(ProgramFilesX86, r"EA GAMES\American McGee's Alice\base\save")], ["*alice*save*.sav"], 1),
    game!("American Truck Simulator", TRUCKSIM, r"Documents\American Truck Simulator\profiles\<profile>\save\<save name>", "game.sii (a packed ScsC file or plain text)", [(Documents, r"American Truck Simulator\profiles")], ["game.sii"], 4),
    game!("AMID EVIL", "Game screen: health, souls and mana", r"%LOCALAPPDATA%\AmidEvil\Saved\AE_Savegames", "Latest.save, <name>.AESAVE", [(LocalAppData, r"AmidEvil\Saved\AE_Savegames")], ["*.save", "*.AESAVE"], 1),
    game!("Amnesia: A Machine for Pigs", "Game screen: Mandus's health", r"Documents\Amnesia\Pig\<profile>", "AutoSave_*.sav", [(Documents, r"Amnesia\Pig\*")], ["*.sav"], 2),
    game!("Amnesia: Rebirth", "Game screen: the amount of everything Tasi carries: matchbooks, oil, laudanum and the rest", r"Documents\My Games\Amnesia Rebirth\Main\<user>", "AutoSave_*.sav, CheckPoint.sav …", [(Documents, r"My Games\Amnesia Rebirth\Main\*"), (Documents, r"Amnesia Rebirth\Main\*")], ["*.sav"], 2),
    game!("Amnesia: The Bunker", "Game screen: health, generator fuel, and the amount of everything in your bag, ammunition included", r"Documents\My Games\Amnesia The Bunker\Main\<user>", "AutoSave_*.sav, CheckPoint_*.sav …", [(Documents, r"My Games\Amnesia The Bunker\Main\*"), (Documents, r"Amnesia The Bunker\Main\*")], ["*.sav"], 2),
    game!("Amnesia: The Dark Descent", "Game screen: health, sanity, lamp oil and tinderboxes from the plain XML saves", r"Documents\Amnesia\Main\<profile>", "AutoSave_<map>_<date>.sav and your manual saves", [(Documents, r"Amnesia\Main\*")], ["*.sav"], 2),
    game!("Among the Sleep", "Game screen: the level and checkpoint you continue from", r"%USERPROFILE%\AppData\LocalLow\Krillbite Studio\Among The Sleep", "profile.json", [(LocalLow, r"Krillbite Studio\Among The Sleep")], ["profile.json"], 2),
    game!("An Elder Scrolls Legend: Battlespire", "Game screen: attributes", r"<install folder>\SAVE<n>", "SAVEVARS.DAT", [(SteamGame("An Elder Scrolls Legend Battlespire"), "")], ["SAVEVARS.DAT"], 4),
    game!("Anachronox", "Game screen: money and healing supplies, with everything else you carry", r"<Steam library>\steamapps\common\Anachronox\anoxdata\SAVE", "anoxsave<number>.sav", [(SteamGame("Anachronox"), r"anoxdata\SAVE")], ["anoxsave*.sav"], 2),
    game!("Ancestors: The Humankind Odyssey", "Game screen: neuronal energy and the health of your clan", r"%LOCALAPPDATA%\Ancestors\Saved\SaveGames", r"Savegame0.sav", [(LocalAppData, r"Ancestors\Saved\SaveGames")], ["Savegame?.sav"], 1),
    game!("Animal Crossing: New Horizons (Switch)", "Game screens: Bells, Nook Miles, pockets, storage, recipes, reactions, turnip prices, villager friendship, house loans and the island's fruit, flower, airport colour and hemisphere, with a Max crafting materials button. Decrypted with the header file beside the save and encrypted again", SWITCH_FOLDER, "main.dat and Villager0\\personal.dat, each with its header file beside it (title id 01006F8002326000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["personal.dat"], 4),
    game!("Animal Crossing: New Leaf (3DS, decrypted saves)", "Game screen: each resident's Bells, medals, MEOW Coupons, pockets, island box, dressers and secret storage, turnip prices, native fruit and the villagers", r"The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", "garden.dat, garden_plus.dat", [(AppData, r"Citra\sdmc")], ["garden.dat", "garden_plus.dat"], 4),
    game!("Anno 1404", "Game screen: gold, honour and the goods on each of your islands, with or without Venice", r"Documents\<Anno 1404 or Anno 1404 Venice>\Savegames", r"<save name>.sww", [(Documents, r"Anno 1404\Savegames"), (Documents, r"Anno 1404 Venice\Savegames")], ["*.sww"], 2),
    game!("Anno 1602", "Game screen: money, the goods in every city's warehouse, and the rivals' money and treaties", r"Documents\Anno 1602 History Edition\Savegame", "game<NN>.gam", [(Documents, r"Anno 1602 History Edition\Savegame")], ["game*.gam"], 1),
    game!("Anno 1800", "Game screen: your company's coins (the load screen's total is kept equal) and the rest of its storage by GUID; the save archive and its game data are unpacked and packed again", r"Documents\Anno 1800\accounts\<account id>\<profile>\savegame", "<name>.a7s", [(Documents, r"Anno 1800\accounts")], ["*.a7s"], 4),
    game!("Anno 2070", "Game screen: credits, licences and the goods on each of your islands", r"Documents\ANNO 2070\Accounts\<id>\Savegames", r"<save name>.sww", [(Documents, r"ANNO 2070\Accounts")], ["*.sww"], 3),
    game!("Another Crab's Treasure", "Game screen: microplastics, umami crystals, upgrades and stats, and how many of each item, stowaway, technique, shell and costume you have", r"%USERPROFILE%\AppData\LocalLow\Aggro Crab\AnotherCrabsTreasure", "a .CRAB file", [(LocalLow, r"Aggro Crab\AnotherCrabsTreasure")], ["*.CRAB"], 1),
    game!("Antimatter Dimensions", ANTIMATTER, r"wherever you saved the export (Options > Saving > Export save as file)", r"the exported .txt save", [(Documents, "Antimatter Dimensions")], ["*.txt"], 1),
    game!("Antioma", "Game screen: health and coins", r"%APPDATA%\Godot\app_userdata\Antioma", r"release_state.txt", [(AppData, r"Godot\app_userdata\Antioma")], ["*_state.txt"], 4),
    game!("Antonball Deluxe", "Game screen: the coins you have to spend", r"%LOCALAPPDATA%\Antonball_Deluxe", "antonball_save_data.sav", [(LocalAppData, "Antonball_Deluxe")], ["antonball_save_data.sav"], 1),
    game!("ANTONBLAST", "Game screen: points to spend, extra health, accessories, and the stages you have cleared", r"%LOCALAPPDATA%\ANTONBLAST", r"antonblast_save_slot<n>.sav", [(LocalAppData, "ANTONBLAST")], ["antonblast_save_slot?.sav"], 1),
    game!("Aquaria", "Game screen: maximum health and cooking ingredients", r"<Steam library>\steamapps\common\Aquaria\save", "save-<number>.aqs", [(SteamGame("Aquaria"), r"save")], ["save-*.aqs"], 1),
    game!("Aragami 2", "Game screen: money and experience of every save slot", r"%USERPROFILE%\AppData\LocalLow\Lince Works\Aragami 2", r"Aragami2.lin", [(LocalLow, r"Lince Works\Aragami 2")], ["Aragami2.lin"], 1),
    game!("Arcanum: Of Steamworks and Magick Obscura", "Game screen: gold, experience, attributes and skills", r"<game folder>\modules\Arcanum\Save", "Slot<NNNN>.tfaf", [(SteamGame("Arcanum"), r"modules\Arcanum\Save"), (ProgramFilesX86, r"GOG Galaxy\Games\Arcanum\modules\Arcanum\Save"), (ProgramFilesX86, r"Sierra\Arcanum\modules\Arcanum\Save")], ["Slot????.tfaf", "SlotAuto.tfaf"], 1),
    game!("ARK: Survival Evolved", "Game screen: every survivor's stat levels and inventory, tamed creatures' wild and tamed levels and imprint, and the stacks in every storage box, with items added by name and a Max crafting materials button. The character file has stat levels, engram points and every engram", r"<Steam library>\steamapps\common\ARK\ShooterGame\Saved\SavedArksLocal", "TheIsland.ark, LocalPlayer.arkprofile", [(SteamGame("ARK"), r"ShooterGame\Saved\*SavedArksLocal")], ["*.ark", "*.arkprofile"], 2),
    game!("Arx Fatalis", "Game screen: attributes, skills, points to spend, experience, gold, life and mana, the runes you know, and the count and condition of what you carry. Arx Libertatis saves open too", r"<Steam library>\steamapps\common\Arx Fatalis\Save (Arx Libertatis: %USERPROFILE%\Saved Games\Arx Libertatis\save)", "Gsave.sav", [(SteamGame("Arx Fatalis"), "Save"), (SavedGames, r"Arx Libertatis\save")], ["gsave.sav", "Gsave.sav"], 2),
    game!("Ash of Gods: Redemption", "Game screen: gold, strix and team morale of both caravans, and each companion's loyalty and injuries", r"%USERPROFILE%\AppData\LocalLow\AurumDust LLC\Ash of Gods", r"slot<n>.jp, slot<n>.jpz", [(LocalLow, r"AurumDust LLC\Ash of Gods")], ["slot*.jp", "slot*.jpz"], 3),
    game!("Assassin's Creed (Ubisoft Connect games)", "Hex view and Value search for the games without their own screen (Valhalla and later need a decoder that isn't built yet; Brotherhood to Odyssey have game screens)", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\<game number>", r"<number>.save (zlib-packed ones end in .save.z)", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\*")], ["*.save", "*.save.z"], 1),
    game!("Assassin's Creed Brotherhood", "Game screen: Ezio's florins, smoke bombs, throwing knives, poison and bullets. The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks", r"%USERPROFILE%\Saved Games\Assassin's Creed Brotherhood\SAVES (or the Ubisoft Connect savegames folder, game 26)", "ACBROTHERHOODSAVEGAME0.SAV", [(SavedGames, r"Assassin's Creed Brotherhood\SAVES"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\26")], ["*.SAV", "*.save"], 1),
    game!("Assassin's Creed III Remastered", "Game screen: money, smoke bombs, poison, rope darts, arrows, bullets and snares. The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks. The save ends with a 4-byte value that isn't understood yet and is kept as it is", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\5183 (Steam: 5184)", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\5183"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\5184")], ["*.save"], 1),
    game!("Assassin's Creed IV Black Flag", "Game screen: reales, the Jackdaw's wood, metal and cloth (with a Max crafting materials button that fills the hold to 2,000), rum and sugar, and ammunition (smoke bombs, rope darts, bullets, mortar shots, heavy shot, harpoons…). The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\273 (Steam: 437)", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\273"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\437")], ["*.save"], 1),
    game!("Assassin's Creed Liberation HD", "Game screen: Aveline's money, smoke bombs, throwing knives, rope darts and bullets. The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\625 or 632", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\625"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\632")], ["*.save"], 1),
    game!("Assassin's Creed Odyssey", "Game screen: drachmae, XP and ability points, and the six crafting materials (olive wood, iron, soft leather, obsidian glass, precious gems, ancient tablets). The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\5059 (Steam: 5092)", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\5059"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\5092")], ["*.save"], 1),
    game!("Assassin's Creed Origins", "Game screen: drachmae, XP, ability points and hard leather. The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks. The save ends with a 4-byte value that isn't understood yet and is kept as it is", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\3539 (Steam: 4923)", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\3539"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\4923")], ["*.save"], 1),
    game!("Assassin's Creed Revelations", "Game screen: Ezio's akçe, smoke bombs, throwing knives, poison and bullets. The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\40", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\40")], ["*.save"], 1),
    game!("Assassin's Creed Rogue", "Game screen: reales, the Morrigan's wood, metal, cloth and stone (with a Max crafting materials button that fills the hold to 2,500), tobacco, and ammunition (smoke bombs, rope darts, bullets, mortar shots, heavy shot, burning oil…). The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\895 (Steam: 934)", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\895"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\934")], ["*.save"], 1),
    game!("Assassin's Creed Syndicate", "Game screen: pounds, crafting materials (leather, metal, chemicals, silk), smoke bombs, darts, medicine, bullets and voltaic bombs. The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks. The save ends with a 4-byte value that isn't understood yet and is kept as it is", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\1875 (Steam: 1957)", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\1875"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\1957")], ["*.save"], 1),
    game!("Assassin's Creed Unity", "Game screen: francs and Creed Points, smoke bombs, berserk darts, medicine, bullets, cherry bombs and stun grenades. The save is unscrambled (the account's key is worked out from the file), unpacked and packed again with its block checks", r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\720 (Steam: 857)", "<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\720"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\857")], ["*.save"], 1),
    game!("Asterigos: Curse of the Stars", "Game screen: Stardust, level, attributes and points, and the number of every item carried or stored", r"%USERPROFILE%\Saved Games\AcmeGS\Asterigos\Saved\SaveGames", "MainSave[<N>].sav", [(SavedGames, r"AcmeGS\Asterigos\Saved\SaveGames")], ["MainSave*.sav"], 2),
    game!("ASTLIBRA Revision", "Game screen: gold, level, experience towards the next level and the six force pools (fire, earth, water, darkness, wind, holy). Older versions of the game keep these values in SAVE_SYSTEM_<n>.DAT instead (no checksums), which opens on its own screen", r"%LOCALAPPDATA%\ASTLIBRA\SAVE (Steam Cloud copy: Steam\userdata\<account>\1718570\remote)", "SAVE_<n>.DAT", [(LocalAppData, r"ASTLIBRA\SAVE"), (SteamUser("1718570"), "remote")], ["SAVE_*.DAT"], 1),
    game!("Astrea: Six-Sided Oracles", "Game screen: gold of the run and each oracle's experience", r"%USERPROFILE%\AppData\LocalLow\Little Leo Games\Astrea", "SaveFile.sav", [(LocalLow, r"Little Leo Games\Astrea")], ["SaveFile.sav"], 1),
    game!("Astro Looter: Survivor", "Game screen: gold and experience", r"%LOCALAPPDATA%\TopDownGame\Saved\SaveGames", "0.sav", [(LocalAppData, r"TopDownGame\Saved\SaveGames")], ["0.sav"], 2),
    game!("Astroneer", "Game screen: research bytes, the resources, canisters and packs in your backpack, and every part-used stack and big canister in the world. Max crafting materials fills the resources, and another button refills tethers, filters, extenders and power cells", r"%LOCALAPPDATA%\Astro\Saved\SaveGames (Steam version; Microsoft Store: the Xbox app container)", "SAVE_<n>.savegame", [(LocalAppData, r"Astro\Saved\SaveGames")], ["*.savegame"], 1),
    game!("Atelier Firis: The Alchemist and the Mysterious Journey", "Game screen (original 2017 release): Cole; the tagged profile has no checksum and item qualities and recipes are left alone", r"Documents\KoeiTecmo\A18\SAVEDATA", "GAMEDATA slot files", [(Documents, r"KoeiTecmo\A18\SAVEDATA")], ["GAMEDATA00", "GAMEDATA01", "GAMEDATA02", "GAMEDATA03"], 1),
    game!("Atelier Ryza 2: Lost Legends & the Secret Fairy", "Game screen (original 2020 release): Cole. The packed, checksummed save is opened and written back with its load-menu preview kept in step; item qualities, recipes and the alchemy tree are left alone", r"Documents\KoeiTecmo\Atelier Ryza 2", "GameData<n>\\data.dat, AutoSave\\data.dat", [(Documents, r"KoeiTecmo\Atelier Ryza 2")], ["data.dat"], 2),
    game!("Atelier Ryza: Ever Darkness & the Secret Hideout", "Game screen (original 2019 release): Cole. The packed, checksummed save is opened and written back with its load-menu preview kept in step; item qualities and recipes are left alone", r"Documents\KoeiTecmo\Atelier Ryza", "GameData<n>\\data.dat", [(Documents, r"KoeiTecmo\Atelier Ryza")], ["data.dat"], 2),
    game!("Atelier Sophie: The Alchemist of the Mysterious Book", "Game screen (original 2017 release): Cole and Tess exchange tickets; the tagged profile has no checksum and item qualities and recipes are left alone", r"Documents\KoeiTecmo\A17\SAVEDATA", "GAMEDATA00 to GAMEDATA30", [(Documents, r"KoeiTecmo\A17\SAVEDATA")], ["GAMEDATA00", "GAMEDATA01", "GAMEDATA02", "GAMEDATA03"], 1),
    game!("Atlantis Underwater Tycoon", "Game screen: skill points", r"<install folder>\save_game", r"<character>.apf", [(SteamGame("Atlantis Underwater Tycoon"), "save_game")], ["*.apf"], 1),
    game!("ATOM RPG", "Game screen: every party member's level, experience, attributes, skills and free points, and each inventory (rubles are the Money item). The save's gzip packing is opened and closed for you", r"%USERPROFILE%\AppData\LocalLow\AtomTeam\Atom", "Save_<n>_v10.as (one per slot)", [(LocalLow, r"AtomTeam\Atom")], ["Save_*_v10.as"], 1),
    game!("Atomic Heart", "Game screen: your metal parts, synthetic material, biomaterial, superconductors, chemicals, energy cells and microelectronics, plus neuropolymer. The save's compressed data is unpacked and packed again (needs the compression library of any game on this PC) and its SHA-1 is made again", r"%LOCALAPPDATA%\AtomicHeart\Saved\SaveGames", "<n>.sav (one per slot)", [(LocalAppData, r"AtomicHeart\Saved\SaveGames")], ["*.sav"], 1),
    game!("Attack on Titan (A.O.T.: Wings of Freedom)", "Game screen: funds and the quantity of every item you own; the stream cipher and word checksum are rewritten", r"Documents\KoeiTecmo\Attack on Titan\SAVEDATA", "atwin0000.dat", [(Documents, r"KoeiTecmo\Attack on Titan\SAVEDATA")], ["atwin*.dat"], 1),
    game!("Attack on Titan 2", "Game screen (Final Battle): regiment funds, Wings of Freedom, level and experience, Another Mode EXP of each character, Training Field points, Titan Research Room level and EXP, friendship points, every crafting material and gift by name with a Max crafting materials button, your Blades, Scabbards and ODM gear (upgrade them, add pieces or use a Max gear upgrades button), and equipped skills with an Equip all skills button; the stream cipher and word checksum are rewritten. Soldiers still shown as \"?\" in the Camaraderie list can be unlocked", r"Documents\KoeiTecmo\Attack on Titan2_AOT2\SAVEDATA", r"Attack on Titan2_AOT2_PK_WIN0000.dat", [(Documents, r"KoeiTecmo\Attack on Titan2_AOT2\SAVEDATA"), (Documents, r"KoeiTecmo\Attack on Titan 2")], ["*.dat"], 2),
    game!("Attack on Titan 3 (A.O.T. 3)", "Game screen: money, renown and the count of every item by name in the inventory's tabs (with a Max all button per tab, never for key items), and the Bravery, Knowledge and Leadership motivation points. The save's encryption is undone and redone for you. Renown changes only the rank and skill capacity, not the rewards of a real rank-up.", r"%LOCALAPPDATA%\KoeiTecmo\AOT3\<Steam id>\SAVEDATA1 (to SAVEDATA4, AUTOSAVE)", "00000005.bin, 00000007.bin", [(LocalAppData, r"KoeiTecmo\AOT3\*\SAVEDATA1"), (LocalAppData, r"KoeiTecmo\AOT3\*\SAVEDATA2"), (LocalAppData, r"KoeiTecmo\AOT3\*\SAVEDATA3"), (LocalAppData, r"KoeiTecmo\AOT3\*\SAVEDATA4"), (LocalAppData, r"KoeiTecmo\AOT3\*\AUTOSAVE")], ["00000005.bin", "00000007.bin"], 1),
    game!("Autobahn Police Simulator", "Game screen: experience, level and kilometres driven", r"Steam\userdata\<account>\348510\remote", r"profiles.bin", [(SteamUser("348510"), "remote")], ["profiles.bin"], 1),
    game!("Avatar Legends: The Fighting Game", "Game screen: coins and the experience of every fighter in story mode", r"the game's own folder", r"savedata.dat", [(SteamGame("Avatar Legends The Fighting Game"), "")], ["savedata.dat"], 4),
    game!("Avatar: Frontiers of Pandora", HEX, r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\<game number>", r"<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\*")], ["*.save"], 1),
    game!("Avowed", "Game screen: the six attributes, health, essence, the count of every stack in the bag and the quality of weapons and armor", r"Saved Games\Avowed", r"*.sav", [(SavedGames, "Avowed")], ["*.sav"], 1),
    game!("Axiom Verge", "Game screen: deaths, screens explored, red goo and bricks destroyed. The Steam save's fixed-key encryption is undone and redone on save", r"Documents\SavedGames\AxiomVerge\Saves\Player1", "Save<n>.sav", [(Documents, r"SavedGames\AxiomVerge\Saves\Player1")], ["Save*.sav"], 1),
    game!("Axiom Verge 2", "Game screen: skill points and totals", r"Documents\SavedGames\AxiomVerge2\Saves\Player1", r"Save0.sav", [(Documents, r"SavedGames\AxiomVerge2\Saves\*")], ["Save?.sav"], 1),
    game!("Backrooms Break", "Game screen: health, ammo, grenades, skills and unlocked weapons", r"AppData\Local\<game>\Saved\SaveGames", "Slot<number>.sav", [(LocalAppData, r"BackroomsBreak\Saved\SaveGames")], ["slot*.sav"], 1),
    game!("Bad Cheese", "Game screen: the level you are on and the phones found", r"%LOCALAPPDATA%\BadCheese\Saved\SaveGames", "slot1.sav", [(LocalAppData, r"BadCheese\Saved\SaveGames")], ["slot*.sav"], 1),
    game!("Bad North", "Game screen: coins, the turn, and the upgrades of each commander", r"AppData\LocalLow\Plausible Concept\Bad North\Saves", r"campaign - <N>", [(LocalLow, r"Plausible Concept\Bad North\Saves")], ["campaign - ?"], 1),
    game!("Bad Piggies", "Opens with every value of the progress file by name: stars, scores and challenges of each level, unlocked parts and sandboxes", r"%USERPROFILE%\AppData\LocalLow\Rovio\Bad Piggies", "Progress.dat, Achievements.xml", [(LocalLow, r"Rovio\Bad Piggies")], ["Progress.dat", "Achievements.xml"], 1),
    game!("Balatro", FULL, r"%APPDATA%\Balatro\<profile>", "save.jkr (the run), profile.jkr", [(AppData, "Balatro")], ["save.jkr", "profile.jkr", "meta.jkr"], 2),
    game!("Baldur's Gate (1998)", IE_BG, r"<Baldur's Gate>\save\<nnnnnnnnn-Name>", "BALDUR.gam (BALDUR.SAV holds the areas)", [(ProgramFilesX86, r"Black Isle\Baldur's Gate\save")], ["*.gam"], 1),
    game!("Baldur's Gate 3", "Game screen: ability scores and hit points of each character (level and experience shown), gold and the stack size of every stacked item each companion carries (potions, arrows, scrolls), from the save's packed entity store, the party summary (origin, class, level, experience) and story flags by area and companion, kept in step with the story's own flag list, and adding copies of items from the party's bags to a character's bag; the package is packed again with its checksum on save", r"%LOCALAPPDATA%\Larian Studios\Baldur's Gate 3\PlayerProfiles\Public\Savegames\Story\<save>", r"<save>.lsv", [(LocalAppData, r"Larian Studios\Baldur's Gate 3\PlayerProfiles\Public\Savegames\Story")], ["*.lsv"], 2),
    game!("Baldur's Gate II: Enhanced Edition", IE_BG, r"Documents\Baldur's Gate II - Enhanced Edition\save\<nnnnnnnnn-Name>", r"BALDUR.gam (BALDUR.SAV holds the areas)", [(Documents, r"Baldur's Gate II - Enhanced Edition\save"), (Documents, r"Baldur's Gate II - Enhanced Edition\mpsave")], ["*.gam"], 2),
    game!("Baldur's Gate II: Shadows of Amn (2000)", IE_BG, r"<Baldur's Gate II>\save\<nnnnnnnnn-Name>", "BALDUR.gam (BALDUR.SAV holds the areas)", [(ProgramFilesX86, r"Black Isle\BGII - SoA\save")], ["*.gam"], 1),
    game!("Baldur's Gate: Enhanced Edition / Siege of Dragonspear", IE_BG, r"Documents\Baldur's Gate - Enhanced Edition\save\<nnnnnnnnn-Name>", r"BALDUR.gam (BALDUR.SAV holds the areas)", [(Documents, r"Baldur's Gate - Enhanced Edition\save"), (Documents, r"Baldur's Gate - Enhanced Edition\mpsave")], ["*.gam"], 2),
    game!("BALL x PIT", "Game screen: the homestead's money, wheat, wood and stone, the day, and each character's level, experience and unlock from meta1.yankai (the game's Odin Serializer data; only the numbers you change are rewritten)", r"%USERPROFILE%\AppData\LocalLow\Kenny Sun\BALL x PIT", "meta1.yankai (meta1_backup.yankai is the game's second copy)", [(LocalLow, r"Kenny Sun\BALL x PIT")], ["meta1.yankai", "meta1_backup.yankai"], 1),
    game!("Ballance", "Game screen: open levels", "<install folder>", "Database.tdb", [(SteamGame("Ballance"), "")], ["Database.tdb"], 1),
    game!("Banishers: Ghosts of New Eden", "Game screen: gold, witch coins, experience, skill points and materials", r"%LOCALAPPDATA%\Banishers Ghosts of New Eden\Saved\SaveGames\Steam\<Steam id>", "BNS<date>.sav", [(LocalAppData, r"Banishers Ghosts of New Eden\Saved\SaveGames")], ["BNS*.sav"], 3),
    game!("Banjo-Kazooie (N64, emulator saves)", "Game screen: for each of the three save slots jiggies, Mumbo tokens, health, eggs and feathers with their maximums, every basic and advanced move, each world's jiggies, and the Stop 'n' Swop items; every other flag of the slot is in the Tree. The slot's Rare sum is made again on save", N64_FOLDER, r"<ROM name>.eep (2048 bytes)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Banjo*Kazooie*.eep"], 3),
    game!("Banjo-Tooie (N64, emulator saves)", "Game screen: for each of the three save slots eggs of every kind, red and gold feathers, honeycombs, Cheato's pages, Glowbos, doubloons and the other carried items, every basic and advanced move, the cheats spelled and turned on, the minigame high scores and the time spent in each world. Jiggies, notes and other world flags are left out because the American release keeps them elsewhere. The slot's Rare sum is made again on save", N64_FOLDER, r"<ROM name>.eep (2048 bytes)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Banjo*Tooie*.eep", "*Banjo*Tooie*.srm"], 3),
    game!("Barn Finders", "Game screen: money, metal, wood and scraps", r"%LOCALAPPDATA%\BarnFinders\Saved\SaveGames", r"Player0.sav", [(LocalAppData, r"BarnFinders\Saved\SaveGames")], ["Player*.sav"], 2),
    game!("Barotrauma", "Game screen: the campaign's money, levels passed, reputation with each faction, and the hired crew's experience, talent points, salary and skills. The players of a multiplayer campaign: money, experience, talent points, skills and what they carry. The .save file (a gzip bundle of the submarine and the game session) is opened and packed again with the submarine kept as it was", r"Documents\Barotrauma\Saves\Multiplayer", "<name>.save, <name>_CharacterData.xml (the players of a multiplayer campaign)", [(Documents, r"Barotrauma\Saves\Multiplayer"), (Documents, r"Barotrauma\Saves"), (LocalAppData, r"Daedalic Entertainment GmbH\Barotrauma\Saves\Multiplayer"), (LocalAppData, r"Daedalic Entertainment GmbH\Barotrauma\Saves")], ["*.save"], 1),
    game!("Barrow Hill: The Dark Path", "Game screen: items and the state of the story", r"%USERPROFILE%\Saved Games\The Dark Path", "save<NNN>.tdps", [(SavedGames, "The Dark Path")], ["*.tdps"], 1),
    game!("Bastion", "Game screen: fragments and the upgrade items you hold for each weapon", r"%USERPROFILE%\Documents\Saved Games\Bastion", "Profile1.sav", [(Documents, r"Saved Games\Bastion"), (SteamUser("107100"), "remote")], ["Profile*.sav"], 2),
    game!("Batman: Arkham Asylum", "Game screen: Batman's health and experience", r"Steam\userdata\<account>\35140\remote", "Save0.sgd to Save3.sgd", [(SteamUser("35140"), "remote"), (Documents, r"Square Enix\Batman Arkham Asylum GOTY\SaveData")], ["Save?.sgd"], 1),
    game!("Batman: Arkham City", "Game screen: difficulty, experience, player level and the upgrades bought for Batman and Catwoman; the LZO-packed save is unpacked and packed again. Saves of a brand-new game have no experience yet and are not opened", r"Documents\WB Games\Batman Arkham City GOTY\BmGame\SaveData", "<slot>.sgd", [(Documents, r"WB Games\Batman Arkham City GOTY\BmGame\SaveData")], ["*.sgd"], 1),
    game!("Batman: Arkham Knight", "Game screen: tick the Riddler Trophies, riddles, breakable objects and bomb rioters of every area you have been to as done", r"Steam\userdata\<account>\208650\remote (GOG and Epic: Documents\WB Games\Batman Arkham Knight\<id>\SaveData)", "BAK1Save<slot>x<number>.sgd", [(SteamUser("208650"), "remote"), (Documents, r"WB Games\Batman Arkham Knight")], ["BAK1Save*.sgd"], 3),
    game!("Battle Brothers", "Game screen: crowns and supplies, and every mercenary's level, experience, attributes and talent stars", r"Documents\Battle Brothers\savegames", r"<name>.sav", [(Documents, r"Battle Brothers\savegames")], ["*.sav"], 1),
    game!("Battle Mages", "Game screen: the mage's mana, skills and experience, and the people and stores of the towns", r"<install folder>\data\profiles", r"dynscene_server.xml", [(SteamGame("Battle Mages"), r"data\profiles")], ["dynscene_server.xml"], 3),
    game!("Battle Princess Madelyn", "Game screen: coins, health, score, shards, upgrade levels and Fritzy's magic", r"%USERPROFILE%\AppData\LocalLow\Causal Bit Games Inc_\Battle Princess Madelyn\BattlePrincessMadelyn", r"savegame.bpm", [(LocalLow, r"Causal Bit Games Inc_\Battle Princess Madelyn\BattlePrincessMadelyn")], ["savegame.bpm"], 1),
    game!("Battlefield 1", "Game screen: the finished chapters of each war story and the field manuals found", r"Documents\Battlefield 1\settings", "PROFSAVE", [(Documents, r"Battlefield 1\settings")], ["PROFSAVE"], 1),
    game!("Battlefield 3", "Game screen: campaign difficulty, how often each mission was finished on each difficulty, kills and score", r"Documents\Battlefield 3\settings", "PROF_SAVE_body", [(Documents, r"Battlefield 3\settings")], ["PROF_SAVE_body"], 1),
    game!("Battlefield 4", "Game screen: campaign difficulty, how often each mission was finished on each difficulty, and score", r"Documents\Battlefield 4\settings", "PROFSAVE", [(Documents, r"Battlefield 4\settings")], ["PROFSAVE"], 1),
    game!("Battlefield Hardline", "Game screen: how often each mission was finished on each difficulty", r"Documents\BFH\settings", "PROFSAVE_CPY", [(Documents, r"BFH\settings")], ["PROFSAVE_CPY"], 1),
    game!("Battlefield V", "Game screen: the finished chapters of each war story", r"Documents\Battlefield V\settings", "PROFSAVE", [(Documents, r"Battlefield V\settings")], ["PROFSAVE"], 1),
    game!("Battlefield: Bad Company 2", "Game screen: how often each mission was finished on each difficulty, kills, deaths and score", r"Documents\BFBC2", "GameSettings.bin", [(Documents, "BFBC2")], ["GameSettings.bin"], 1),
    game!("Bayonetta", "Game screen: halos and the count of each item (up to 99). The save's check word is written again", r"Steam\userdata\<account>\460790\remote", "data00, data01, … data99", [(SteamUser("460790"), "remote")], ["data??"], 1),
    game!("BeamNG.drive", "Game screen: career money, BeamXP, skills and reputation from playerAttributes.json; vehicles open by name in the Tree. Written from the game's own Lua source", r"%LOCALAPPDATA%\BeamNG\BeamNG.drive\current\settings\cloud\saves\<slot>\autosaveN\career", "playerAttributes.json, general.json, inventory.json", [(LocalAppData, r"BeamNG\BeamNG.drive\*\settings\cloud\saves\*\*\career"), (LocalAppData, r"BeamNG.drive\*\settings\cloud\saves\*\*\career")], ["playerAttributes.json"], 1),
    game!("Beholder 2", "Game screen: money and authority", r"Documents\Warm Lamp Games\Beholder 2\Saves", r"<name>.data", [(Documents, r"Warm Lamp Games\Beholder 2\Saves")], ["*.data"], 1),
    game!("Ben 10: Power Trip", "Game screen: alien points and alien upgrades", r"%USERPROFILE%\AppData\LocalLow\PHL Collective\Ben 10-2", "SaveData0.save", [(LocalLow, r"PHL Collective\Ben 10-2")], ["SaveData*.save"], 1),
    game!("Bendy and the Dark Revival", "Game screen: slugs, parts, batteries and other supplies, and upgrades", r"%USERPROFILE%\AppData\LocalLow\Joey Drew Studios\Bendy and the Dark Revival\data", r"*.save", [(LocalLow, r"Joey Drew Studios\Bendy and the Dark Revival\data")], ["*.save"], 1),
    game!("Beneath a Steel Sky", "Game screen: items Foster carries, from ScummVM saves", r"%APPDATA%\ScummVM\Saved games", "SKY-VM.<NNN>", [(AppData, r"ScummVM\Saved games")], ["SKY-VM.*"], 1),
    game!("Berkley Bass Tournament Tycoon", "Game screen: skill points", r"<install folder>\save_game", r"<character>.apf", [(SteamGame("Berkley Bass Tournament Tycoon"), "save_game")], ["*.apf"], 1),
    game!("Beyond Good & Evil", "Game screen: units", r"<game folder>", "slot0.sav to slot4.sav", [(SteamGame("Beyond Good and Evil"), "")], ["*good*evil*slot[0-4].sav"], 1),
    game!("Big Ambitions", "Game screen: money, energy, hunger, happiness and the day from a .hsg save (gzip around the game's Odin Serializer data; the numbers you change are patched in place and the file is compressed again)", r"%USERPROFILE%\AppData\LocalLow\Hovgaard Games\Big Ambitions\SaveGames\<id>", "<name>.hsg (the .hsg.meta beside it is separate)", [(LocalLow, r"Hovgaard Games\Big Ambitions\SaveGames\*")], ["*.hsg"], 1),
    game!("Big Hops", "Game screen: coins, flowers, dark bits, health and trinkets", r"AppData\LocalLow\Luckshot Games\Big Hops", r"hopsave_slot<N>_v0.hop", [(LocalLow, r"Luckshot Games\Big Hops")], ["hopsave_slot*.hop"], 2),
    game!("Binary Domain", "Game screen: credits", r"<Steam library>\steamapps\common\Binary Domain\savedata", "playdata<number>.pp", [(SteamGame("Binary Domain"), r"savedata")], ["playdata*.pp"], 1),
    game!("Biomutant", "Game screen: green leaves, level, experience, attributes, upgrade, Bio and Psi points, crafting resources and healing supplies", r"%LOCALAPPDATA%\Biomutant\Saved\SaveGames", "BIOMUTANT_SaveGame00.sav, BIOMUTANT_AutoSave00.sav", [(LocalAppData, r"Biomutant\Saved\SaveGames")], ["BIOMUTANT_SaveGame*.sav", "BIOMUTANT_AutoSave*.sav"], 1),
    game!("Bionic Commando", "Game screen: challenges", r"%LOCALAPPDATA%\BC\saves", "save<number>.sav", [(LocalAppData, r"BC\saves")], ["save*.sav"], 1),
    game!("BIOS", "Game screen: level, experience and kill counts", r"%LOCALAPPDATA%\BIOS\Saved\SaveGames", "BIOS_SG<N>.sav", [(LocalAppData, r"BIOS\Saved\SaveGames")], ["BIOS_SG*.sav"], 1),
    game!("BioShock Infinite", "Game screen: Silver Eagles, salts, lockpicks and the Health, Shield and Salts infusion levels; unpacked and packed again with the save's MD5.", r"Steam\userdata\<account>\8870\remote\savedata", r"<area>-0_<date>.bkm / .sav", [(SteamUser("8870"), r"remote\savedata")], ["*.bkm", "*.sav"], 1),
    game!("BioShock Remastered / BioShock 2 Remastered", "Game screen: money, ADAM, EVE, health, ammo, supplies and the invention components", r"Documents\BioshockHD\Bioshock (or Bioshock2)\SaveGames", r"<date>.bsb", [(Documents, r"BioshockHD"), (AppData, r"BioshockHD")], ["*.bsb"], 3),
    game!("Biped", "Game screen: the coins you can spend on outfits", r"AppData\LocalLow\NExTStudios\Biped", r"SavedGame_<date>.json", [(LocalLow, r"NExTStudios\Biped"), (LocalLow, r"NExTStudio\Biped")], ["SavedGame_*.json"], 1),
    game!("Bitburner", "Game screen: money, the experience of each skill, BitNode, karma, HP, the home computer, the stock market and the factions. Open an exported save (bitburnerSave_*.json)", r"%APPDATA%\bitburner\saves (or the browser's Export Save button)", "bitburnerSave_<time>.json", [(AppData, r"bitburner\saves")], ["bitburnerSave*.json"], 1),
    game!("Black Book", "Game screen: money, experience, sins and the day of both autosaves, and how many of each item you carry", r"%USERPROFILE%\AppData\LocalLow\Morteshka\Black Book\Saves", "savefile (no extension)", [(LocalLow, r"Morteshka\Black Book\Saves")], ["savefile"], 1),
    game!("Black Mesa", BLACK_MESA, r"<Steam library>\steamapps\common\Black Mesa\bms\save", r"quick.sav, autosave.sav, bms-001.sav …", [(SteamGame("Black Mesa"), r"bms\save")], ["*.sav"], 1),
    game!("Black Myth: Wukong", "Game screen: Will, Sparks, level, experience, play time, item counts with names, and spirits, curios, gourds and vessels you can add, from ArchiveSaveFile.<n>.sav", r"<Steam library>\steamapps\common\BlackMythWukong\b1\Saved\SaveGames\<Steam id>", r"ArchiveSaveFile.1.sav, ArchiveSaveFile.2.sav", [(SteamGame("BlackMythWukong"), r"BlackMythWukong\b1\Saved\SaveGames")], ["ArchiveSaveFile.*.sav"], 2),
    game!("Black Skylands", "Game screen: money, health, supplies and spare ammo", r"AppData\LocalLow\HungryCouch\BlackSkylands\Saves", r"save.dat", [(LocalLow, r"HungryCouch\BlackSkylands\Saves")], ["save.dat"], 2),
    game!("Black The Fall", "Game screen: the scene you go on from and the chapters that are open", r"Steam\userdata\<account>\308060\remote", "SpawnData.bson", [(SteamUser("308060"), "remote"), (LocalLow, r"Sand Sailor Studio\BlackTheFall")], ["spawndata.bson"], 1),
    game!("Blackguards", "Game screen: money, supplies and each hero's adventure points, weapon skills, talents and spells", r"%LOCALAPPDATA%\Daedalic Entertainment GmbH\Blackguards\<number>\save", r"<name>.sav", [(LocalAppData, r"Daedalic Entertainment GmbH\Blackguards")], ["*.sav"], 3),
    game!("Blackguards 2", "Game screen: the money of the party", r"%LOCALAPPDATA%\Daedalic Entertainment GmbH\Blackguards 2\<number>\Save", r"<name>.sav", [(LocalAppData, r"Daedalic Entertainment GmbH\Blackguards 2")], ["*.sav"], 3),
    game!("Blade & Sword", "Game screen: money, experience, life and mana", r"<install folder>\Save", r"<name>.000 to <name>.003", [(SteamGame("Blade & Sword"), r"Save")], ["*.00?"], 1),
    game!("Blade & Sword 2", "Game screen: money, experience, life and mana", r"<install folder>\Save", r"<name>.000 to <name>.003", [(SteamGame("Blade & Sword 2"), r"Save")], ["*.00?"], 1),
    game!("Blade Runner", "Game screen: chinyen, difficulty and special ammo", r"<game folder>\SAVE", "<name>.SAV", [(SteamGame("Blade Runner"), "SAVE")], ["*blade*runner*.SAV"], 1),
    game!("Blasphemous", "Game screen: Tears of Atonement, health and fervour, bile flasks, every permanent stat upgrade, completion and play time, and owned items by name (rosary beads, prayers, relics and sword hearts can be added or taken out)", r"%USERPROFILE%\AppData\LocalLow\TheGameKitchen\Blasphemous\Savegames\<Steam id>", r"savegame_<n>.save", [(LocalLow, r"TheGameKitchen\Blasphemous\Savegames")], ["savegame_*.save"], 2),
    game!("Blasphemous 2", "Game screen: Tears of Atonement and unspent Marks of Martyrdom, with health, fervour and flasks shown", r"%USERPROFILE%\AppData\LocalLow\The Game Kitchen\Blasphemous 2\Savegames", "savegame_<slot>.bin", [(LocalLow, r"The Game Kitchen\Blasphemous 2")], ["savegame_?.bin"], 3),
    game!("Blazing Chrome (Switch)", "Game screen: lives, finished difficulties and the best score of every mission", SWITCH_FOLDER, "save.bin (title id 0100C2700C252000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["save.bin"], 4),
    game!("Bleed", "Game screen: money, health and energy bars, and the turbo charger", r"Documents\SavedGames\Bleed\Bleed\AllPlayers", r"savegame.sav", [(Documents, r"SavedGames\Bleed\Bleed\AllPlayers")], ["savegame.sav"], 1),
    game!("Blood", "Game screen: health, armor, ammo, weapons and items", r"<game folder>", "GAME0000.SAV", [(SteamGame("One Unit Whole Blood"), "")], ["GAME00[0-9][0-9].SAV"], 1),
    game!("Blood Bowl 2", "Game screen: the money, staff and players of your offline teams", r"Documents\BloodBowl2", r"Management.db", [(Documents, r"BloodBowl2"), (Documents, r"Blood Bowl 2")], ["Management.db"], 1),
    game!("Bloodborne (PS4, decrypted saves)", "Game screen: blood echoes, insight, level, attributes, weapon levels, and items and materials to add or change in your inventory and storage. Opens a decrypted PS4 save or a shadPS4 save. Editing a save on a PlayStation Network profile you play online with can get the account banned", r"A decrypted PS4 save, or shadPS4\user\savedata\1\<CUSA id>\SPRJ0005", "the save data file (about 1.25 MB)", [(AppData, r"shadPS4\user\savedata\1")], ["userdata*", "SPRJ0005*", "*.sav"], 4),
    game!("Bloodstained: Ritual of the Night", VALUES, r"%LOCALAPPDATA%\BloodstainedRotN\Saved\SaveGames", r"Story_Slot0.sav (and System_Slot.sav)", [(LocalAppData, r"BloodstainedRotN\Saved\SaveGames")], ["Story_Slot*.sav"], 1),
    game!("Bloons TD 5", "Game screen: monkey money, tokens, rank, tower experience, special agents, specialty buildings and the monkey lab", r"Steam\userdata\<your id>\306020\local\Data\Docs", r"Profile.save", [(SteamUser("306020"), r"local\Data\Docs")], ["Profile.save"], 1),
    game!("Blue Fire", "Game screen: ore, health, stamina, spirit slots and items, and weapons, tunics, spirits and emotes to add", r"%LOCALAPPDATA%\Blue Fire\Saved\SaveGames", r"SaveGame1.sav", [(LocalAppData, r"Blue Fire\Saved\SaveGames")], ["SaveGame?.sav"], 1),
    game!("Bombshell", "Game screen: money, upgrade points and items", r"Documents\My Games\Bombshell\ShellGame\Save", "<name>_Profile.profile", [(Documents, r"My Games\Bombshell\ShellGame\Save")], ["*_Profile.profile"], 1),
    game!("BONELAB", "Game screen: unlocked avatars, guns and items, ammunition by level, and the weapons in your holsters", r"%USERPROFILE%\AppData\LocalLow\Stress Level Zero\BONELAB\Saves", "slot_0.save.json", [(LocalLow, r"Stress Level Zero\BONELAB\Saves")], ["slot_*.save.json"], 1),
    game!("BONEWORKS", "Game screen: the light, medium and heavy ammunition you carry into each level", r"%USERPROFILE%\AppData\LocalLow\Stress Level Zero\BONEWORKS", "additional_resources<slot>.dat", [(LocalLow, r"Stress Level Zero\BONEWORKS")], ["additional_resources*.dat"], 1),
    game!("Bookworm Adventures", "Game screen: health, unlocked extras and play statistics", r"C:\ProgramData\PopCap Games", "<world>__<name>.bwa", [(ProgramData, "PopCap Games")], ["*.bwa"], 4),
    game!("Booster Pack Heroes", "Game screen: coins, every other currency and the day", r"%USERPROFILE%\AppData\LocalLow\zup games\Booster Pack Heroes", r"blackbox_save_v1.json", [(LocalLow, r"zup games\Booster Pack Heroes")], ["blackbox_save_v*.json"], 1),
    game!("Borderlands (2009) and Borderlands Game of the Year Enhanced", "Game screen: level, experience, skill points, money, skill levels and ammunition of each character save. Every weapon, shield, grenade mod and class mod is listed with its item level", r"Documents\My Games\Borderlands\SaveData (Enhanced: Documents\My Games\Borderlands GOTY Enhanced\WillowGame\SaveData\<id>)", r"Save0001.sav, Save0002.sav ...", [(Documents, r"My Games\Borderlands\SaveData"), (Documents, r"My Games\Borderlands GOTY Enhanced\WillowGame\SaveData")], ["Save*.sav"], 2),
    game!("Borderlands 2", BORDERLANDS, r"Documents\My Games\Borderlands 2\WillowGame\SaveData\<Steam id>", r"Save0001.sav … (one per character; .sav.bak is the backup)", [(Documents, r"My Games\Borderlands 2\WillowGame\SaveData")], ["Save*.sav"], 2),
    game!("Borderlands 3", BORDERLANDS3, r"Documents\My Games\Borderlands 3\Saved\SaveGames\<Steam or Epic id>", r"<n>.sav (1.sav, 2.sav … one per character; profile.sav is the profile)", [(Documents, r"My Games\Borderlands 3\Saved\SaveGames")], ["?.sav", "??.sav", "???.sav"], 2),
    game!("Borderlands 4", "Game screen: cash, Eridium, level and experience, specialization, skill points to spend, play time and ammunition for each character save, and every piece of gear in the backpack, the lost loot machine and the bank by its kind and level, with the level to change (equipped gear in both places the save keeps it) and the item code to copy or replace. The save is unlocked with the Steam account found in its folder and packed again when you save", r"Documents\My Games\Borderlands 4\Saved\SaveGames\<Steam id>", r"<n>.sav (1.sav, 2.sav … one per character; profile.sav is the profile)", [(Documents, r"My Games\Borderlands 4\Saved\SaveGames")], ["?.sav", "??.sav", "???.sav"], 2),
    game!("Borderlands: The Pre-Sequel", BORDERLANDS_TPS, r"Documents\My Games\Borderlands The Pre-Sequel\WillowGame\SaveData\<Steam id>", r"Save0001.sav … (one per character; .sav.bak is the backup)", [(Documents, r"My Games\Borderlands The Pre-Sequel\WillowGame\SaveData")], ["Save*.sav"], 2),
    game!("Bound by Flame", "Game screen: gold, experience, potions, ammunition and crafting parts", r"Documents\Bound by Flame", r"*.fsav", [(Documents, r"Bound by Flame")], ["*.fsav"], 2),
    game!("Bounty of One", "Game screen: gold nuggets collected and spent", r"%USERPROFILE%\AppData\LocalLow\OptizOnion\BountyOfOne\<Steam id>", "gamedata.sav", [(LocalLow, r"OptizOnion\BountyOfOne")], ["gamedata.sav"], 2),
    game!("Bravely Default II", "Game screen: pg (money), the difficulty, each party member's level, experience, HP and MP, special ability points and the character stat raises, and how many of each item is in the bag; the SAVE header and zlib packing are handled", r"Documents\My Games\Bravely_Default_II\Steam\<Steam id>\Saved\SaveGames", "SaveGameData0.sav …", [(Documents, r"My Games\Bravely_Default_II\Steam\*\Saved\SaveGames")], ["SaveGameData*.sav"], 1),
    game!("Breath of Fire III (PlayStation)", "Game screen: zenny, the level, HP, AP, stats, equipment and master of all eight characters, and the items, weapons, armor and accessories", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Breath of Fire IV", "Game screen: Zenny, each character's level, experience, HP, AP and stats, and the items, weapons, armor and accessories in the bag", r"<install folder>", r"BOF4-<NN>.DAT", [(SteamGame("Breath of Fire IV"), r"")], ["BOF4-*.DAT"], 1),
    game!("Bright Memory", "Game screen: ammo and skills", r"%LOCALAPPDATA%\BrightMemory_EP1\Saved\SaveGames", "VRSave.sav", [(LocalAppData, r"BrightMemory_EP1\Saved\SaveGames")], ["VRSave.sav"], 1),
    game!("Bright Memory: Infinite", "Game screen: reliquaries for upgrades, and spare rounds for every gun", r"%LOCALAPPDATA%\BrightMemoryInfinite\Saved\SaveGames", r"BMI_Save.sav", [(LocalAppData, r"BrightMemoryInfinite\Saved\SaveGames")], ["BMI_Save.sav"], 1),
    game!("Brotato", "Game screen: characters, items and weapons unlocked by name, the highest Danger level of every character, and the materials, level and stats of the run in progress", r"%APPDATA%\Brotato\<number>", r"run_v3_0.json (the run), save_v3.json (progress)", [(AppData, r"Brotato\*")], ["*.json"], 1),
    game!("Brothers in Arms: Hell's Highway", "Game screen: the rounds loaded and spare for each weapon you carry at a checkpoint", r"the game's save folder, in the folder with your profile name", r"the checkpoint files, such as CP01_BoF", [(SteamGame("Brothers in Arms Hell's Highway"), r"")], ["CP??_*"], 1),
    game!("Brütal Legend", "Game screen: fire tributes and the difficulty", r"%APPDATA%\Doublefine\BrutalLegend", r"auto.sav.sav", [(AppData, r"Doublefine\BrutalLegend")], ["*.sav"], 2),
    game!("Bug Fables: The Everlasting Sapling", "Game screen: berries, rank, experience, TP, MP and play time, the HP, attack and defense of Vi, Kabbu and Leif, the items you carry and store, key items, medals, recipes and discoveries", r"<install folder> (Steam: Steam\steamapps\common\Bug Fables)", "save0.dat, save1.dat, save2.dat", [(SteamGame("Bug Fables"), "")], ["save?.dat"], 1),
    game!("Bus Flipper: Renovator Simulator", "Game screen: money, level and experience", r"%LOCALAPPDATA%\BusFlipperGame\Saved\SaveGames", r"SaveGame<N>.sav", [(LocalAppData, r"BusFlipperGame\Saved\SaveGames")], ["SaveGame??.sav"], 1),
    game!("Bus Simulator 16", "Game screen: the company's money", r"Steam\steamapps\common\Bus Simulator 16\Saves\Games", r"<company>.save", [(SteamGame("Bus Simulator 16"), r"Saves\Games"), (ProgramFilesX86, r"Bus Simulator 16\Saves\Games")], ["*.save"], 1),
    game!("Bus Simulator 18", "Game screen: money, realistic driving and the trips of each bus", r"%LOCALAPPDATA%\BusSimulator18\Saved\SaveGames", r"<id>.company.sav", [(LocalAppData, r"BusSimulator18\Saved\SaveGames")], ["*.company.sav"], 1),
    game!("Bus World", "Game screen: driver level and experience", r"<Steam folder>\steamapps\common\Bus World\Saves", r"saveData.sav", [(SteamGame("Bus World"), "Saves")], ["saveData.sav"], 1),
    game!("Cadence of Hyrule (Switch)", "Game screen: rupees, diamonds, hearts, magic seeds, bombs and the items you carry", SWITCH_FOLDER, "savedata.xml (title id 01000B900D8B0000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["savedata.xml"], 4),
    game!("Caesar III", "Game screen: the treasury, taxes, wages, city health, the prosperity, peace and favor ratings, the mood of the gods and the governor's savings. City mood and the culture rating are shown", r"C:\Program Files (x86)\GOG Galaxy\Games\Caesar 3", r"<name>.sav", [(SteamGame("Caesar 3"), ""), (ProgramFilesX86, r"GOG Galaxy\Games\Caesar 3")], ["*.sav"], 1),
    game!("Cairn", FULL, r"%USERPROFILE%\Saved Games\TheGameBakers\Cairn_RETAIL\SAVEGAMES\RETAIL\STORY (SUMMIT for summit runs)", r"SLOT_A.CPK … SLOT_D.CPK", [(SavedGames, r"TheGameBakers\Cairn_RETAIL\SAVEGAMES\RETAIL"), (SavedGames, r"TheGameBakers\Cairn\SAVEGAMES")], ["*.CPK"], 2),
    game!("Call of Duty", "Game screen: health, ammo and grenades", r"<game folder>\Main\save", "<mission>.svg", [(SteamGame("Call of Duty"), r"Main\save"), (SteamGame("Call of Duty"), r"Main\save\autosave"), (ProgramFilesX86, r"Call of Duty\Main\save"), (ProgramFilesX86, r"Call of Duty\Main\save\autosave")], ["*.svg"], 1),
    game!("Call of Duty 2", "Game screen: health, ammo and grenades", r"<game folder>\main\players\<name>\save", "<mission>.svg", [(SteamGame("Call of Duty 2"), r"main\players\*\save"), (SteamGame("Call of Duty 2"), r"main\players\*\save\autosave"), (ProgramFilesX86, r"Activision\Call of Duty 2\main\players\*\save"), (ProgramFilesX86, r"Activision\Call of Duty 2\main\players\*\save\autosave")], ["*.svg"], 1),
    game!("Call of Duty 4: Modern Warfare", "Game screen: health, difficulty, ammo and grenades", r"<game folder>\players\profiles\<name>\save", "<mission>.svg", [(SteamGame("Call of Duty 4"), r"players\profiles\*\save"), (SteamGame("Call of Duty 4"), r"players\profiles\*\save\autosave"), (ProgramFilesX86, r"Activision\Call of Duty 4 - Modern Warfare\players\profiles\*\save"), (ProgramFilesX86, r"Activision\Call of Duty 4 - Modern Warfare\players\profiles\*\save\autosave")], ["*.svg"], 1),
    game!("Call of Duty: Advanced Warfare", "Game screen: health and difficulty", r"<game folder>\players2", "savegame.svg", [(SteamGame("Call of Duty Advanced Warfare"), "players2")], ["savegame.svg"], 1),
    game!("Call of Duty: Black Ops", "Game screen: health, difficulty, ammo and grenades", r"<game folder>\players\save", "<mission>.svg", [(SteamGame("Call of Duty Black Ops"), r"players\save"), (SteamGame("Call of Duty Black Ops"), r"players\save\autosave")], ["*.svg"], 1),
    game!("Call of Duty: Black Ops II", "Game screen: health, difficulty, ammo and grenades", r"<game folder>\players", "savegame.svg", [(SteamGame("Call of Duty Black Ops II"), "players")], ["savegame.svg"], 1),
    game!("Call of Duty: Ghosts", "Game screen: health, difficulty, ammo and grenades", r"<game folder>\players2", "savegame.svg", [(SteamGame("Call of Duty Ghosts"), "players2")], ["savegame.svg"], 1),
    game!("Call of Duty: Infinite Warfare", "Game screen: health", r"<game folder>\players2", "savegame.svg", [(SteamGame("Call of Duty - Infinite Warfare"), "players2")], ["savegame.svg"], 1),
    game!("Call of Duty: Modern Warfare 2", "Game screen: health, difficulty, ammo and grenades", r"<game folder>\players\save", "<mission>.svg", [(SteamGame("Call of Duty Modern Warfare 2"), r"players\save"), (SteamGame("Call of Duty Modern Warfare 2"), r"players\save\autosave")], ["*.svg"], 1),
    game!("Call of Duty: Modern Warfare 3", "Game screen: health, difficulty, ammo and grenades", r"<game folder>\players2\save", "<mission>.svg", [(SteamGame("Call of Duty Modern Warfare 3"), r"players2\save"), (SteamGame("Call of Duty Modern Warfare 3"), r"players2\save\autosave")], ["*.svg"], 1),
    game!("Call of Duty: United Offensive", "Game screen: health, ammo and grenades", r"<game folder>\uo\save", "<mission>.svg", [(SteamGame("Call of Duty"), r"uo\save"), (SteamGame("Call of Duty"), r"uo\save\autosave"), (ProgramFilesX86, r"Call of Duty\uo\save"), (ProgramFilesX86, r"Call of Duty\uo\save\autosave")], ["*.svg"], 1),
    game!("Call of Duty: World at War", "Game screen: health, difficulty, ammo and grenades", r"%LOCALAPPDATA%\Activision\CoDWaW\players\profiles\<name>\save", "<mission>.svg", [(LocalAppData, r"Activision\CoDWaW\players\profiles\*\save"), (LocalAppData, r"Activision\CoDWaW\players\profiles\*\save\autosave")], ["*.svg"], 1),
    game!("Call of Juarez: Gunslinger", "Game screen: experience and ammo", r"<Steam folder>\userdata\<id>\204450\remote\out\save", "autosave.sav, plussave.sav", [(SteamUser("204450"), r"remote\out\save"), (LocalAppData, r"techland\cojgunslinger\out\save")], ["autosave.sav", "plussave.sav"], 1),
    game!("Call of the Sea", "Game screen: journal finds and murals by chapter", r"%LOCALAPPDATA%\COTS\Saved\SaveGames", "SlotsSaveGame.sav", [(LocalAppData, r"COTS\Saved\SaveGames")], ["SlotsSaveGame.sav"], 2),
    game!("Car Dealer Simulator", "Game screen: money, reputation, bills, and the mileage and condition of every car", r"%LOCALAPPDATA%\CarDealerSimulator\Saved", "*_SaveSlot.hrs", [(LocalAppData, r"CarDealerSimulator\Saved")], ["*.hrs"], 1),
    game!("Car Dealership Simulator 2", "Game screen: money, popularity, staff and the condition and price of each car", r"%USERPROFILE%\AppData\LocalLow\Quadfix_Games\Car Dealership Simulator 2\SavedGame\Save000", "Data.bin", [(LocalLow, r"Quadfix_Games\Car Dealership Simulator 2")], ["Data.bin"], 4),
    game!("Car For Sale Simulator 2023", "Game screen: cash, level, experience, skill points, tools, taxes and the bank loan", r"%USERPROFILE%\AppData\LocalLow\Red Axe Games\Car For Sale Simulator 2023\Data", r"gamesaves.cfs23", [(LocalLow, r"Red Axe Games\Car For Sale Simulator 2023")], ["*.cfs23"], 2),
    game!("Car Mechanic Simulator 2015", "Game screen: money, experience and totals", r"%USERPROFILE%\AppData\LocalLow\Red Dot Games\Car Mechanic Simulator 2015\profile1", r"global", [(LocalLow, r"Red Dot Games\Car Mechanic Simulator 2015\profile*")], ["global"], 1),
    game!("Car Mechanic Simulator 2018", "Game screen: money, level and experience, from the profile's GlobalData.dat, and the garage and skill upgrades from upgrades.dat (.NET BinaryFormatter files, read and written in place)", r"%USERPROFILE%\AppData\LocalLow\Red Dot Games\Car Mechanic Simulator 2018\Saves", r"profileN\GlobalData.dat, upgrades.dat", [(LocalLow, r"Red Dot Games\Car Mechanic Simulator 2018")], ["GlobalData.dat", "upgrades.dat"], 3),
    game!("Car Mechanic Simulator 2021", "Game screen: money, level, XP and scrap, the profile's name, play time and difficulty, the unlocked parking levels, barns and warehouses, the skill and garage upgrades, and the condition, mileage and number plates of your cars", r"%USERPROFILE%\AppData\LocalLow\Red Dot Games\Car Mechanic Simulator 2021\Save", "profile<N>.cms21", [(LocalLow, r"Red Dot Games\Car Mechanic Simulator 2021\Save")], ["*.cms21"], 1),
    game!("Caravan", "Game screen: money and the main character's rank, experience, health and stats", r"%LOCALAPPDATA%\Daedalic Entertainment GmbH\Caravan", r"PlayerProfile<NN>.sav", [(LocalAppData, r"Daedalic Entertainment GmbH\Caravan")], ["PlayerProfile*.sav"], 1),
    game!("Caribbean Legend", "Game screen: money, doubloons, reputation, health, skills, attributes, the ship, its crew and cargo", r"<install folder>\SAVE\<captain>", r"<save name>", [(SteamGame("Caribbean Legend"), "SAVE")], ["*"], 2),
    game!("Carmageddon", "Game screen: credits, rank and upgrades", r"<Steam library>\steamapps\common\Carmageddon1\CARMA\DATA\SAVEGAME", "SAVE<number>", [(SteamGame("Carmageddon1"), r"CARMA\DATA\SAVEGAME")], ["SAVE?"], 1),
    game!("Carnivores 2", "Game screen: points", r"<Carnivores 2>", "trophy<nn>.sav", [(ProgramFilesX86, "Carnivores 2")], ["trophy*.sav"], 1),
    game!("Cash Cleaner Simulator", "Game screen: crypto, reputation level and reputation points", r"%LOCALAPPDATA%\CashCleanerSimulator\Saved\SaveGames", "PlayerDataSlot<N>.sav", [(LocalAppData, r"CashCleanerSimulator\Saved\SaveGames")], ["PlayerDataSlot*.sav"], 1),
    game!("Castle Flipper", "Game screen: money, stone, wood, skill points and the current mission", r"%LOCALAPPDATA%Low\Castle Flipper", r"Data.dat", [(LocalLow, r"Castle Flipper")], ["Data.dat"], 4),
    game!("Castle on the Coast", "Game screen: flower points and the star keys in the bag and found so far", r"<install folder>\CastleOnTheCoast\Saved\SaveGames", r"saveA.sav", [(SteamGame("Castle on the Coast"), r"CastleOnTheCoast\Saved\SaveGames")], ["save?.sav"], 1),
    game!("Castlevania (N64, emulator saves)", "Game screen: gold, red jewels, health, items, keys, subweapon, difficulty, endings and unlocks of every slot", N64_FOLDER, r"<ROM name>.mpk (Controller Pak)", [(Documents, "Project64"), (Documents, "ROMs")], ["*Castlevania (*.mpk", "*Castlevania (*.srm", "*Castlevania (*.n64"], 3),
    game!("Castlevania Advance Collection", "Game screen: Circle of the Moon, Harmony of Dissonance and Aria of Sorrow, with the level, stats, gold, equipment, items, souls, cards and relics of every slot in each region", r"Steam\userdata\<account>\1552550\remote", "the collection's save file (about 4.6 MB)", [(SteamUser("1552550"), "remote")], ["*"], 1),
    game!("Castlevania Dominus Collection", "Game screen: Dawn of Sorrow, Portrait of Ruin and Order of Ecclesia, with the level, gold, equipment, items, souls, skills, glyphs and relics of every slot in each region", r"Steam\userdata\<account>\2369900\remote", "the collection's save file (about 1.6 MB)", [(SteamUser("2369900"), "remote")], ["*"], 1),
    game!("Castlevania: Aria of Sorrow (GBA, emulator saves)", "Game screen: the level, gold, equipment, items, abilities and unlocks of every save slot", GBA_FOLDER, r"<ROM name>.sav (32 KiB)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Aria of Sorrow*.sav", "*Castlevania*Aria*.sav"], 3),
    game!("Castlevania: Belmont's Curse", "Game screen: level, experience and upgrade fragments", r"%USERPROFILE%\AppData\LocalLow\KONAMI\Castlevania Belmont's Curse", "BuildSave_0.sav", [(LocalLow, r"KONAMI\Castlevania Belmont's Curse")], ["BuildSave_*.sav"], 2),
    game!("Castlevania: Circle of the Moon (GBA, emulator saves)", "Game screen: the level, gold, equipment, items, abilities and unlocks of every save slot", GBA_FOLDER, r"<ROM name>.sav (32 KiB)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Circle of the Moon*.sav"], 3),
    game!("Castlevania: Dawn of Sorrow (DS, emulator saves)", "Game screen: the level, gold, equipment, items, abilities and unlocks of every save slot", DS_FOLDER, r"<ROM name>.sav / .dsv / .duc", [(Documents, "DeSmuME"), (Documents, "melonDS"), (Documents, "ROMs")], ["*Dawn of Sorrow*.sav", "*Dawn of Sorrow*.dsv"], 3),
    game!("Castlevania: Harmony of Dissonance (GBA, emulator saves)", "Game screen: the level, gold, equipment, items, abilities and unlocks of every save slot", GBA_FOLDER, r"<ROM name>.sav (32 KiB)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Harmony of Dissonance*.sav"], 3),
    game!("Castlevania: Lords of Shadow - Mirror of Fate HD", "Game screen: experience points, health, magic and ammo", r"Documents\MercurySteam\Castlevania Lords of Shadow Mirror of Fate HD\<account>\profile<n>", r"common.bmssv", [(Documents, r"MercurySteam\Castlevania Lords of Shadow Mirror of Fate HD")], ["common.bmssv"], 3),
    game!("Castlevania: Lords of Shadow 2", "Game screen: experience points, potions and dodo eggs of both saves", r"Documents\MercurySteam\Castlevania Lords of Shadow 2\<account>", r"Profile.LordsOfShadow2", [(Documents, r"MercurySteam\Castlevania Lords of Shadow 2")], ["Profile*.LordsOfShadow2"], 2),
    game!("Castlevania: Order of Ecclesia (DS, emulator saves)", "Game screen: the level, gold, equipment, items, abilities and unlocks of every save slot", DS_FOLDER, r"<ROM name>.sav / .dsv / .duc", [(Documents, "DeSmuME"), (Documents, "melonDS"), (Documents, "ROMs")], ["*Order of Ecclesia*.sav", "*Order of Ecclesia*.dsv"], 3),
    game!("Castlevania: Portrait of Ruin (DS, emulator saves)", "Game screen: the level, gold, equipment, items, abilities and unlocks of every save slot", DS_FOLDER, r"<ROM name>.sav / .dsv / .duc", [(Documents, "DeSmuME"), (Documents, "melonDS"), (Documents, "ROMs")], ["*Portrait of Ruin*.sav", "*Portrait of Ruin*.dsv"], 3),
    game!("Castlevania: Symphony of the Night (PlayStation)", "Game screen: Alucard's level, experience, HP, MP, hearts, strength, constitution, intelligence and luck, gold, kills, play time, subweapon, equipment, every relic, form and familiar card, spells, familiar levels, warp rooms, and the count of every weapon, shield, armor, accessory and potion. The memory-card preview of the save (gold and time) is kept in step", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Cat Goes Fishing", "Game screen: money, level, experience, the chosen rod and gear", r"%LOCALAPPDATA%\Cat_Goes_Fishing", r"sdata<N>.ini", [(LocalAppData, r"Cat_Goes_Fishing")], ["sdata*.ini"], 1),
    game!("Cat Quest (Switch)", "Game screen: gold, level, experience, health, mana, spells and gear levels", SWITCH_FOLDER, "save.dat (title id 0100A2F006FBE000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["save.dat"], 4),
    game!("Cat Quest II", "Game screen: level, experience, gold and the levels of the gear and spells both heroes have on", r"%USERPROFILE%\Documents\Cat Quest II", r"save_file1.dat", [(Documents, r"Cat Quest II")], ["save_file*.dat"], 1),
    game!("Cave Story+", "Game screen: every save slot's difficulty (Normal, Easy, Hard), health, max health and Whimsical Stars, and each weapon's type, level, energy and ammo; equipment, items and the stage are shown. The freeware Cave Story's Profile.dat opens too", r"<install folder> (Steam: Steam\steamapps\common\Cave Story+)", "Profile.dat", [(SteamGame("Cave Story+"), "")], ["Profile.dat"], 1),
    game!("Celeste", "Game screen: strawberries, deaths and other totals, chapters unlocked, the assist options, and each chapter's cassette, completion, full clear and heart for the A, B and C sides", r"<install folder>\Saves (Steam: Steam\steamapps\common\Celeste\Saves)", r"0.celeste, 1.celeste, 2.celeste (settings.celeste holds the options)", [(SteamGame("Celeste"), "Saves")], ["?.celeste"], 1),
    game!("Chaos Domain", "Game screen: credits, weapon upgrades, mission stars and scores", r"<install folder>\Binaries\Win32", "Profile_<number>Save.bin", [(SteamGame("Chaos Domain"), r"Binaries\Win32")], ["profile_*save.bin"], 1),
    game!("Charlie Murder", "Game screen: cash, followers, skill points and stats of each fighter, and the bag", r"%APPDATA%\CharlieMurder", "game.sav", [(AppData, "CharlieMurder")], ["game.sav"], 1),
    game!("Chasm: The Rift", "Game screen: health", r"Documents\Chasm\saves", "save_NN.chsav", [(Documents, r"Chasm\saves")], ["*.chsav"], 1),
    game!("Chef: A Restaurant Tycoon Game", "Game screen: the budget, ingredient points, restaurant level, rating, seats and city map points", r"%USERPROFILE%\AppData\LocalLow\Inner Void Interactive\Chef_ A Restaurant Tycoon Game", r"save_<n>.xml", [(LocalLow, r"Inner Void Interactive\Chef_ A Restaurant Tycoon Game")], ["save_*.xml"], 1),
    game!("Chernobylite", "Game screen: skill points, and the crafting materials, ammo and medicine in your backpack and base storage", r"%LOCALAPPDATA%\ChernobylGame\Saved\SaveGames", r"SaveGameFile.sav, Day<N>.sav", [(LocalAppData, r"ChernobylGame\Saved\SaveGames")], ["SaveGameFile.sav", "Day*.sav"], 1),
    game!("Chicken Assassin: Reloaded", "Game screen: souls, level, experience, combat stats and the level of every upgrade", r"AppData\LocalLow\<developer>\ChickenAssassin", r"CASaveData.xml", [(LocalLow, r"*\ChickenAssassin")], ["CASaveData.xml"], 1),
    game!("Chinese Paladin: Sword and Fairy (new edition)", "Game screen: money, the characters and the bag", r"Documents\My Games\NewPAL", "<number>.sav", [(Documents, r"My Games\NewPAL")], ["*.sav"], 1),
    game!("Chocobo's Mystery Dungeon Every Buddy! (Switch)", "Game screen: gil, level, experience, health and every job", SWITCH_FOLDER, "000000 (title id 0100BF600BF26000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["000000"], 4),
    game!("Chris Sawyer's Locomotion", "Game screen: money and loan of every company", r"<install folder>\Single Player Saved Games", r"<save name>.SV5", [(SteamGame("Locomotion"), "Single Player Saved Games")], ["*.SV5"], 1),
    game!("Chronicon", "Game screen: character level, free skill points and free mastery points. The character is hex text (older files one hex line per section, newer files JSON); the character section is opened as bytes and written back as hex", r"%LOCALAPPDATA%\Chronicon\save", "<NAME>.char", [(LocalAppData, r"Chronicon\save")], ["*.char"], 1),
    game!("Chrono Ark", "Game screen: time money and the saved gold", r"%USERPROFILE%\AppData\LocalLow\ArkProject\ChronoArk", "Save1.sav", [(LocalLow, r"ArkProject\ChronoArk")], ["Save?.sav"], 2),
    game!("Chrono Cross (PlayStation)", "Game screen: your gold, each character's HP, stats and equipment, and every inventory slot (materials, weapons, armor, accessories) and element slot. The save's packed data and checksum are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Chrono Trigger (PlayStation)", "Game screen: Gold and silver points, the experience, tech points, HP, MP, stats and equipment of all seven heroes, and the inventory's items", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Chrono Trigger (SNES, emulator saves)", "Game screen: for each of the three slots gold and silver points, each character's experience, tech points, HP, MP, base stats and equipment. Each slot's sum is kept right", SNES_FOLDER, r"<ROM name>.srm (8 KiB)", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Chrono Trigger*.srm", "*Chrono Trigger*.sav"], 3),
    game!("City of Brass", "Game screen: the experience that opens new gear and blessings", r"%LOCALAPPDATA%\COB\Saved\SaveGames", r"COBProfile.sav", [(LocalAppData, r"COB\Saved\SaveGames")], ["COBProfile.sav"], 1),
    game!("City of Gangsters", "Game screen: the cash and goods in your safehouse, cars and other buildings, and what each member of the crew can still do this turn", r"%USERPROFILE%\AppData\LocalLow\SomaSim\City of Gangsters\saves", "savedata.sim.zip", [(LocalLow, r"SomaSim\City of Gangsters\saves\*"), (LocalLow, r"SomaSim\City of Gangsters\saves-epic\*")], ["savedata.sim.zip"], 1),
    game!("Civilization II", "Game screen: every civilization's gold and research, the food, shields and improvements of your cities, and your units' veteran status, damage and movement. From the first release to Test of Time", r"<game folder>", "<name>.sav", [(ProgramFilesX86, r"MicroProse Software\Civilization II Multiplayer Gold Edition"), (ProgramFilesX86, r"MicroProse\Test of Time")], ["*.sav"], 2),
    game!("Civilization III", "Game screen: every civilization's gold and research, and the experience and damage of your units. For Conquests and Play the World", r"<install folder>\Conquests\Saves", "<leader>.SAV", [(SteamGame("Sid Meier\'s Civilization III Complete"), r"Conquests\Saves"), (ProgramFilesX86, r"GOG Galaxy\Games\Civilization III Complete\Conquests\Saves")], ["*.sav"], 2),
    game!("Civilization IV: Beyond the Sword", "Game screen: the first player's gold (yours in a single-player game), with the leader, gold per turn and population. The game data is unpacked, packed again and the save's MD5 checksum is written again. Saves made with a mod or a scenario with its own game data are not opened", r"Documents\My Games\Beyond the Sword\Saves\single (also auto, pbem, hotseat)", "<name>.CivBeyondSwordSave", [(Documents, r"My Games\Beyond the Sword\Saves")], ["*.CivBeyondSwordSave"], 2),
    game!("Civilization V", CIV5, r"Documents\My Games\Sid Meier's Civilization 5\Saves\single (or ModdedSaves\single)", "<Leader>_<year>.Civ5Save", [(Documents, r"My Games\Sid Meier's Civilization 5\Saves"), (Documents, r"My Games\Sid Meier's Civilization 5\ModdedSaves")], ["*.Civ5Save"], 3),
    game!("Civilization VI", CIV6, r"Documents\My Games\Sid Meier's Civilization VI\Saves\Single", r"*.Civ6Save (auto\AutoSave_####.Civ6Save)", [(Documents, r"My Games\Sid Meier's Civilization VI\Saves")], ["*.Civ6Save"], 3),
    game!("Clair Obscur: Expedition 33", EXPEDITION33, r"%LOCALAPPDATA%\Sandfall\Saved\SaveGames\<Steam id>", r"EXPEDITION_*.sav", [(LocalAppData, r"Sandfall\Saved\SaveGames"), (GamePass("KeplerInteractive.Expedition33_ymj30pw7xe604"), "")], ["*.sav"], 2),
    game!("Cleopatra: Riddle of the Tomb", "Game screen: state of puzzles and items", r"<game folder>\Users\<profile>", "Save.<NNN>", [(ProgramFilesX86, r"GOG Galaxy\Games\Cleopatra - Riddle of the Tomb\Users")], ["Save.*"], 2),
    game!("Clicker Heroes", "Game screen: gold, rubies, hero souls, ancient souls, zones reached, multipliers, and the levels of every hero, ancient, outsider, relic and mercenary", r"%USERPROFILE%\AppData\LocalLow\Playsaurus\Clicker Heroes (the saved game file; the in-game Save to file option also works)", r"the exported save .txt", [(LocalLow, r"Playsaurus\Clicker Heroes"), (Documents, r"Clicker Heroes"), (AppData, r"com.playsaurus.heroclicker\Local Store")], ["*.txt", "*.sav"], 2),
    game!("Clickpocalypse II", "Game screen: the party's gold and experience", "the game's own folder", "save*", [(SteamGame("Clickpocalypse II"), "")], ["save*"], 1),
    game!("Clive Barker's Undying", "Game screen: health, mana, ammo and items", r"C:\GOG Games\Clive Barker's Undying\Save", "Current.sav in the folder of each save", [(ProgramFilesX86, r"EA Games\Undying\Save"), (ProgramFilesX86, r"GOG Galaxy\Games\Clive Barker's Undying\Save")], ["*/Current.sav"], 1),
    game!("Clone Drone in the Danger Zone", "Game screen: which challenges are beaten", r"%USERPROFILE%\AppData\LocalLow\Doborog\Clone Drone in the Danger Zone", "ChallengeData.json", [(LocalLow, r"Doborog\Clone Drone in the Danger Zone")], ["ChallengeData.json"], 1),
    game!("Cloud Cutter", "Game screen: the level reached and unlocked ships", r"%LOCALAPPDATA%\CloudCutter\Saved\SaveGames", "CloudCutter.sav", [(LocalAppData, r"CloudCutter\Saved\SaveGames")], ["CloudCutter.sav"], 1),
    game!("Cloudpunk", "Game screen: your credits", r"%USERPROFILE%\AppData\LocalLow\Ion Lands\Cloudpunk", "Slot0.sav (backups Slot0_backupN.sav)", [(LocalLow, r"Ion Lands\Cloudpunk")], ["Slot*.sav", "temp.sav"], 1),
    game!("CloverPit", "Game screen: clover tickets, spins and run counts. The save's XOR encryption is removed and put back on save", r"%USERPROFILE%\AppData\LocalLow\Panik\CloverPit\SaveData\GameData", "GameDataFull.json", [(LocalLow, r"Panik\CloverPit\SaveData\GameData")], ["*.json"], 1),
    game!("Clue Chronicles: Fatal Illusion", "Game screen: items carried", "<game folder>", "savegame.<number>", [(ProgramFilesX86, r"Hasbro Interactive\Fatal Illusion")], ["savegame.*"], 1),
    game!("Clustertruck (Switch)", "Game screen: ability points, open levels and the abilities you have bought", SWITCH_FOLDER, "Progress (title id 010096900A4D2000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["Progress"], 4),
    game!("Codename: Panzers, Phase One", "Game screen: prestige, units and experience", r"<game folder>\SaveGames", "<name>.save", [(SteamGame("Codename Panzers Phase One"), "SaveGames"), (ProgramFilesX86, r"GOG Galaxy\Games\Codename Panzers Phase One\SaveGames")], ["*.save"], 1),
    game!("Codename: Panzers, Phase Two", "Game screen: prestige, units and experience", r"<game folder>\SaveGames", "<name>.save", [(SteamGame("Codename Panzers Phase Two"), "SaveGames"), (ProgramFilesX86, r"GOG Galaxy\Games\Codename Panzers Phase Two\SaveGames")], ["*.save"], 1),
    game!("Coffin Dodgers", "Game screen: coins, experience and kart upgrades", r"<install folder>\CoffinDodgers_Data\SaveData", r"CoffinDodgersUpgradesData.dat", [(SteamGame("Coffin Dodgers"), r"CoffinDodgers_Data\SaveData")], ["CoffinDodgersUpgradesData.dat"], 1),
    game!("Command & Conquer", "Game screen: credits of every side", r"<install folder>", r"savegame.<number>", [(SteamGame("Command & Conquer"), "")], ["savegame.*"], 1),
    game!("Command & Conquer: Generals", "Game screen: the general's experience and the difficulty", r"Documents\Command and Conquer Generals Data\Save", "<number>.sav", [(Documents, r"Command and Conquer Generals Data\Save")], ["*.sav"], 1),
    game!("Command & Conquer: Generals Zero Hour", "Game screen: money and general's points of every player", r"Documents\Command and Conquer Generals Zero Hour Data\Save", r"<number>.sav", [(Documents, r"Command and Conquer Generals Zero Hour Data\Save")], ["*.sav"], 1),
    game!("Command & Conquer: Red Alert", "Game screen: credits of every side", r"<install folder>", r"savegame.<number>", [(SteamGame("Command & Conquer Red Alert"), "")], ["savegame.*"], 1),
    game!("Command & Conquer: Red Alert 2", "Game screen: credits of every side", r"<install folder>", r"<save name>.sav", [(SteamGame("Command & Conquer Red Alert II"), "")], ["*.sav"], 1),
    game!("Command & Conquer: Red Alert 3", "Game screen: credits of every side", r"%USERPROFILE%\Saved Games\Red Alert 3", "<save name>.RA3Campaign", [(SavedGames, "Red Alert 3"), (Documents, "Red Alert 3")], ["*.RA3Campaign"], 3),
    game!("Command & Conquer: Renegade", "Game screen: health, armor and ammo", r"<game folder>\Data\save", "savegame<number>.sav", [(SteamGame("Command and Conquer Renegade"), r"Data\save")], ["*enegade*.sav"], 1),
    game!("Command & Conquer: Tiberian Sun", "Game screen: credits of every side", "<install folder>", "SAVE<number>.sav", [(SteamGame("Command & Conquer Tiberian Sun"), "")], ["save*.sav"], 1),
    game!("Command & Conquer: Yuri's Revenge", "Game screen: credits of every side", r"<install folder>", r"<save name>.sav", [(SteamGame("Command & Conquer Red Alert II"), "")], ["*.sav"], 1),
    game!("Commandos: Origins", "Game screen: the best time and the feats of every finished mission", r"%LOCALAPPDATA%\Commandos\Saved\SaveGames", "StatTrackingGlobal.sav", [(LocalAppData, r"Commandos\Saved\SaveGames")], ["StatTrackingGlobal.sav"], 2),
    game!("Constance", "Game screen: glimmer, lightstones, erasers and health", r"AppData\LocalLow\bluebackpack\CONSTANCE\Saves\Prod\<account>\ConSaveSlot1", r"ConSaveSlot1_*.save", [(LocalLow, r"bluebackpack\CONSTANCE\Saves\Prod\*\*")], ["ConSaveSlot*.save"], 1),
    game!("Content Warning", "Game screen: the crew's money, the day and the score counted towards the quota", r"%USERPROFILE%\AppData\LocalLow\Landfall Games\Content Warning\Saves", r"Save0.bin, Save1.bin, Save2.bin", [(LocalLow, r"Landfall Games\Content Warning\Saves")], ["Save*.bin"], 1),
    game!("Contraband Police", "Game screen: money, experience, the items you carry with their uses left, and the fuel and damage of the vehicles in the garage", r"%USERPROFILE%\AppData\LocalLow\CrazyRocks\ContrabandPolice\saves", "save_*.dat", [(LocalLow, r"CrazyRocks\ContrabandPolice\saves"), (LocalLow, r"CrazyRocks\ContrabandPolice\saves\*")], ["save_*.dat"], 1),
    game!("ContractVille", "Game screen: the company's money and fame, and the level and experience of each player", r"%LOCALAPPDATA%\ContractVille\Saved\SaveGames", r"<town>\Level.sav", [(LocalAppData, r"ContractVille\Saved\SaveGames")], ["Level.sav"], 2),
    game!("Contrast", "Game screen: luminaries and Dawn's abilities", r"<install folder>\binaries\win32", "ContrastSave<number>.sav", [(SteamGame("Contrast"), r"binaries\win32")], ["contrastsave*"], 1),
    game!("Control", HEX_UNPACKED, r"Steam\userdata\<account>\870780\remote", r"savegame-slot-00_global …", [(SteamUser("870780"), r"remote"), (LocalAppData, r"Remedy\Control"), (GamePass("505GAMESS.P.A.ControlPCGP_tefn33qh9azfc"), "")], ["savegame-*"], 2),
    game!("CONTROL Resonant", "Game screen: Source, upgrade and talent points, crafting materials, rare materials and charm parts", r"Steam\userdata\<account>\3669870\remote", "slot-<n>_<name>-persi-global", [(SteamUser("3669870"), "remote"), (LocalAppData, r"Remedy\CONTROLResonant")], ["*persi-global*"], 3),
    game!("Cookie Clicker", "Game screen: cookies in the bank and baked, counters, ascensions and the number of every building. Opens the exported save text (base64) and writes it back in the same form; every other value in it is kept. Export from Options, edit, then import", r"Options > Export save (save the text to a file)", r"any text file holding the exported save", [(Documents, "Cookie Clicker")], ["*.txt"], 1),
    game!("Coral Island", "Game screen: coins, merits, stamina, health, masteries, friendships and the backpack", r"%LOCALAPPDATA%\ProjectCoral\Saved\SaveGames", r"DailySave_<N>.sav, Backup\SaveBackup*.sav", [(LocalAppData, r"ProjectCoral\Saved\SaveGames")], ["DailySave_*.sav", "SaveBackup*.sav"], 2),
    game!("Core Keeper", "Game screen: click a slot to add, swap or remove any item by name, in the backpack and in all three equipment sets. Skill levels and talents, Ancient Coins, the character type, a Repair everything button and a Max crafting materials button", r"%USERPROFILE%\AppData\LocalLow\Pugstorm\Core Keeper\Steam\<id>\saves", "<slot>.json", [(LocalLow, r"Pugstorm\Core Keeper")], ["*.json"], 4),
    game!("Corpse of Discovery", "Game screen: suit, boosts and the world", r"<Steam library>\steamapps\common\Corpse of Discovery", "CorpseOfDiscovery_DataSaveData.dbz", [(SteamGame("Corpse of Discovery"), r"")], ["*SaveData.dbz"], 1),
    game!("Cossacks: European Wars", "Game screens: wood, gold, stone, food, iron and coal of every nation, and which campaign missions are open", r"<install folder>\Saves", "<save name>.sav", [(SteamGame("Cossacks European Wars"), "Saves"), (SteamGame("Cossacks European Wars"), "Players"), (ProgramFilesX86, r"GOG Galaxy\Games\Cossacks European Wars\Saves"), (ProgramFilesX86, r"GOG Galaxy\Games\Cossacks European Wars\Players")], ["*.sav", "*.txt"], 1),
    game!("Cossacks: The Art of War", "Game screen: which campaign missions are open", r"<install folder>\Players", "<player>.txt", [(SteamGame("Cossacks Art of War"), "Players"), (ProgramFilesX86, r"GOG Galaxy\Games\Cossacks The Art of War\Players")], ["*.txt"], 1),
    game!("Costume Quest", "Game screen: candy, experience, battle stamps, costume patterns and costume pieces", r"%LOCALAPPDATA%\Doublefine\CostumeQuest", r"CQ_save_0", [(LocalAppData, r"Doublefine\CostumeQuest")], ["CQ_save_*"], 1),
    game!("Costume Quest 2", "Game screen: candy, experience, costume patterns, pieces and upgrades", r"%APPDATA%\Doublefine\CostumeQuest2", r"auto.sav", [(AppData, r"Doublefine\CostumeQuest2")], ["auto.sav"], 1),
    game!("Crab Champions", "Game screen: keys, account level and the record of each difficulty", r"%LOCALAPPDATA%\CrabChampions\Saved\SaveGames", "SaveSlot.sav", [(LocalAppData, r"CrabChampions\Saved\SaveGames")], ["SaveSlot.sav"], 2),
    game!("Craftopia", "Unpacked from gzip and opened as JSON: every value by name; packed again on save", r"%USERPROFILE%\AppData\LocalLow\PocketPair\Craftopia\Save", "*.ocs (players and worlds)", [(LocalLow, r"PocketPair\Craftopia\Save")], ["*.ocs"], 2),
    game!("Cralon", "Game screen: gold, health, courage, level and experience", r"%LOCALAPPDATA%\Cralon\Saved\SaveGames", r"Save<n>.sav, AutoSave.sav", [(LocalAppData, r"Cralon\Saved\SaveGames")], ["Save?.sav", "AutoSave.sav"], 2),
    game!("Crash Bandicoot (PlayStation)", "Game screen: the level you have reached, every gem, both keys and the volumes; the gem and key counts, the completion rate and the checksum are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Crash Bandicoot N. Sane Trilogy", "Game screen: lives, gems, relics and super powers", r"%APPDATA%\Game or %APPDATA%\Crash Bandicoot(TM) N. Sane Trilogy", "ALCHEMYXSAVE_<slot>.sav (Switch: MACK_<slot>.sav)", [(AppData, r"Crash Bandicoot(TM) N. Sane Trilogy"), (AppData, r"Game")], ["ALCHEMYXSAVE_*.sav"], 1),
    game!("Crash Team Racing (PlayStation)", "Game screen: the unlocked characters, tracks and menus, and for each adventure slot in use the world doors and every trophy, relic, CTR token, boss key, gem and N. Oxide challenge (a Gold or Platinum relic also gives the lower ones)", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Creature in the Well (Switch)", "Game screen: health, energy and core upgrades of every save slot", SWITCH_FOLDER, "CITW (title id 01007C600D778000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["CITW"], 4),
    game!("Creepy Nights at Freddy's 2", "Game screen: the night you are on, custom night levels, unlocks and finished challenges", r"%LOCALAPPDATA%\CNAF 2\Saved\SaveGames", "Saves.sav", [(LocalAppData, r"CNAF 2\Saved\SaveGames")], ["Saves.sav"], 1),
    game!("Crime Boss: Rockay City", "Game screen: cash, soldiers, police investigation and heat, and the level, injuries, cut, jobs per day and upkeep of every heister", r"%USERPROFILE%\Saved Games\CrimeBoss\Steam\Saved\SaveGames (Epic instead of Steam for that version)", "CareerSlot_SaveName.sav", [(SavedGames, r"CrimeBoss\*\Saved\SaveGames")], ["CareerSlot*.sav"], 1),
    game!("Crime Scene Cleaner", "Game screen: money, perk points, hazard money and points, and the score, time and pay of every finished mission", r"CrimeCleaner_Data\Saves in the game folder", "Slot1.es3", [(SteamGame("Crime Scene Cleaner"), r"CrimeCleaner_Data\Saves\*")], ["Slot?.es3"], 1),
    game!("Crimson Desert", "Game screen: the resources, the items in the inventory and in storage, and the refinement of the gear you have, with a Max crafting materials button. The save is decrypted and packed again on save", r"%LOCALAPPDATA%\Pearl Abyss\CD\save\<id>\slot<number>", "save.save", [(LocalAppData, r"Pearl Abyss\CD\save")], ["save.save"], 3),
    game!("Crimsonland", "Game screen: kills, shots, high scores and how often you played each mode. Quests and weapons open in the Tree", r"%APPDATA%\10tons\Crimsonland\profiles", "1.xml", [(AppData, r"10tons\Crimsonland\profiles")], ["?.xml"], 1),
    game!("Cris Tales", "Game screen: the gold of every save slot, and the level, experience, HP and MP of everyone in the party", r"%USERPROFILE%\AppData\LocalLow\Dreams Uncorpored LLC\Cristales", "CristalesSaveData.csd", [(LocalLow, r"Dreams Uncorpored LLC\Cristales")], ["CristalesSaveData*.csd"], 1),
    game!("Crisis Core: Final Fantasy VII Reunion", VALUES, r"Documents\My Games\CRISIS CORE FINAL FANTASY VII REUNION\Steam\<Steam id>", r"SAVEDATA_PROGRESS.sav", [(Documents, r"My Games\CRISIS CORE FINAL FANTASY VII REUNION\*\*")], ["*.sav"], 1),
    game!("Cronos: The New Dawn", "Game screen: energy, crafting resources, loaded ammo, and every stack in your inventory and storage", r"%LOCALAPPDATA%\Cronos\Saved\SaveGames\<number>", "SaveGameData_<n>.sav", [(LocalAppData, r"Cronos\Saved\SaveGames"), (LocalAppData, r"Cronos\Saved\SaveGames\*")], ["SaveGameData_*.sav"], 2),
    game!("CrossCode", "Game screen: for the auto save and every save slot, credits, level, experience, the count of every food, trade item and piece of gear by name, and what Lea wears; skill points of the auto save. Key items are left alone, and slots you don't change keep their bytes", r"%LOCALAPPDATA%\CrossCode", "cc.save", [(LocalAppData, "CrossCode")], ["cc.save"], 1),
    game!("Crusader Kings II", FULL, r"Documents\Paradox Interactive\Crusader Kings II\save games", "*.ck2", [(Documents, r"Paradox Interactive\Crusader Kings II\save games")], ["*.ck2"], 1),
    game!("Crusader Kings III", PDX_CK3, r"Documents\Paradox Interactive\Crusader Kings III\save games", "*.ck3", [(Documents, r"Paradox Interactive\Crusader Kings III\save games")], ["*.ck3"], 1),
    game!("Crying Suns", "Game screen: scrap, Neo-N and commandos of the current run", r"AppData\LocalLow\Alt Shift\Crying Suns\saves\save<N>", r"runstate_data", [(LocalLow, r"Alt Shift\Crying Suns\saves")], ["runstate_data*"], 2),
    game!("Cryptark", "Game screen: money, wave, total revenue, kills and deaths", r"<game folder>\Content\SavedGames", r"Campaign-<number>.sav", [(SteamGame("Cryptark"), r"Content\SavedGames")], ["Campaign-*.sav"], 1),
    game!("Crysis", "Game screen: health, suit energy and ammo", r"Documents\My Games\Crysis\SaveGames", "*.CRYSISJMSF", [(Documents, r"My Games\Crysis\SaveGames")], ["*.crysisjmsf"], 1),
    game!("Crysis Warhead", "Game screen: health, suit energy and ammo", r"Documents\My Games\Crysis_WARHEAD\SaveGames", "*.CRYSISPSF", [(Documents, r"My Games\Crysis_WARHEAD\SaveGames")], ["*.crysispsf"], 1),
    game!("Cult of the Lamb", COTL, r"%USERPROFILE%\AppData\LocalLow\Massive Monster\Cult Of The Lamb\saves", "slot_0.mp, slot_1.mp … (slot_0.json before version 1.5)", [(LocalLow, r"Massive Monster\Cult Of The Lamb\saves")], ["slot_*.mp", "slot_*.json"], 1),
    game!("Cuphead", CUPHEAD, r"%APPDATA%\Cuphead", r"cuphead_player_data_v1_slot_0.sav (slots 0 to 2)", [(AppData, "Cuphead")], ["cuphead_player_data_v1_slot_*.sav"], 1),
    game!("Cyberdimension Neptunia: 4 Goddesses Online", "Game screen: money, guild rank, and the totals the game keeps (money earned, enemies defeated, dungeons cleared, longest combo, time played)", r"%LOCALAPPDATA%\CyberdimensionNeptunia4GoddessesOnline\Saved\SaveGames", "SaveData<n>.sav, CommonData.sav", [(LocalAppData, r"CyberdimensionNeptunia4GoddessesOnline\Saved\SaveGames")], ["SaveData*.sav"], 1),
    game!("Cyberpunk 2077", FULL, r"%USERPROFILE%\Saved Games\CD Projekt Red\Cyberpunk 2077\<save name>", r"sav.dat", [(SavedGames, r"CD Projekt Red\Cyberpunk 2077")], ["sav.dat"], 2),
    game!("Daemon X Machina", "Game screen: money, ice cream tokens, mercenary rank, and how many of each attachment you own", r"%LOCALAPPDATA%\DXM\Saved\SaveGames (Saved_EOS for the Epic version)", "Slot1.sav", [(LocalAppData, r"DXM\Saved\SaveGames"), (LocalAppData, r"DXM\Saved_EOS\SaveGames")], ["Slot?.sav"], 1),
    game!("Daemon X Machina: Titanic Scion", "Game screen: money, element release points, mercenary rank points and item counts", r"%LOCALAPPDATA%\DXMTS\Saved\SaveGames", r"Auto<n>.sav", [(LocalAppData, r"DXMTS\Saved\SaveGames")], ["*.sav"], 2),
    game!("Daikatana", "Game screen: health, armor, experience and skills", r"<Steam library>\steamapps\common\Daikatana\data\save\save<N>", "<level>.sav", [(SteamGame("Daikatana"), r"data\save")], ["e?m*.sav"], 2),
    game!("Dakar 18", "Game screen: career experience, fuel, vehicle damage and totals", r"%LOCALAPPDATA%\Dakar18Game\Saved\SaveGames", r"DakarSaveSlot.sav", [(LocalAppData, r"Dakar18Game\Saved\SaveGames")], ["DakarSaveSlot.sav"], 1),
    game!("Dakar Desert Rally", "Game screen: Dakar Points, the player level and experience from DakarDRSave1Slot.sav (an Unreal save; the career slots stay in the Tree). Very large saves may open only as hex.", r"%LOCALAPPDATA%\Dakar2Game\Saved\SaveGames\<Steam id>", "DakarDR*Slot.sav", [(LocalAppData, r"Dakar2Game\Saved\SaveGames\*")], ["DakarDR*.sav"], 1),
    game!("Dandara: Trials of Fear Edition", "Game screen: Pleas of the Salt, health, energy and flasks", r"AppData\LocalLow\Long Hat House\Dandara", r"Slot1.banana", [(LocalLow, r"Long Hat House\Dandara")], ["Slot?.banana"], 1),
    game!("Dark Cloud (PlayStation 2)", "Game screen: gilda, HP and defense of the six characters, the bag, the storage and the stats of every weapon", PS2_FOLDER, r"<game id>dkcloud/darkcloud0 … inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Dark Deception", "Game screen: level, lives, soul shards and powers", r"%APPDATA%\DDeception\Saved\SaveGames", r"SaveSlot.sav", [(AppData, r"DDeception\Saved\SaveGames")], ["SaveSlot.sav"], 1),
    game!("Dark Deity", "Game screen: gold, and the level, experience and health of every character", r"%LOCALAPPDATA%\Dark_Deity", r"Save<N>.ini", [(LocalAppData, r"Dark_Deity")], ["Save?.ini", "Battlesave.ini"], 1),
    game!("Dark Envoy", "Game screen: gold, soul cores, ingots and health", r"%USERPROFILE%\AppData\LocalLow\Event Horizon\DarkEnvoy\save", "*.save", [(LocalLow, r"Event Horizon\DarkEnvoy\save")], ["*.save", "auto_save/*.save"], 1),
    game!("Dark Messiah of Might and Magic", "Game screen: skill points, health, stamina and arrows", r"<Steam library>\steamapps\common\Dark Messiah Might and Magic Single Player\mm\SAVE", "*.sav", [(SteamGame("Dark Messiah Might and Magic Single Player"), r"mm\SAVE")], ["*.sav"], 1),
    game!("Dark Sector", "Game screen: rubles and ammo", r"%APPDATA%\Dark Sector", "<number>.SAV, CONTINUE.SAV", [(AppData, "Dark Sector")], ["*.sav"], 1),
    game!("Dark Souls II: Scholar of the First Sin", FULL, r"%APPDATA%\DarkSoulsII\<Steam id>", "DS2SOFS0000.sl2", [(AppData, "DarkSoulsII")], ["DS2SOFS0000.sl2"], 2),
    game!("Dark Souls III", FULL, r"%APPDATA%\DarkSoulsIII\<Steam id>", "DS30000.sl2", [(AppData, "DarkSoulsIII")], ["DS30000.sl2"], 2),
    game!("Dark Souls Remastered", FULL, r"Documents\NBGI\DARK SOULS REMASTERED\<id>", "DRAKS0005.sl2", [(Documents, r"NBGI\DARK SOULS REMASTERED")], ["DRAKS0005.sl2"], 2),
    game!("Dark Souls: Prepare to Die Edition", FULL, r"Documents\NBGI\DarkSouls", r"DRAKS0005.sl2", [(Documents, r"NBGI\DarkSouls")], ["DRAKS0005.sl2"], 1),
    game!("Darkest Dungeon", "Game screen: the estate (gold, busts, portraits, deeds, crests, blueprints, shards), trinkets added and removed by name, and the roster: each hero's name, level, resolve XP, stress, HP, weapon and armour rank, quirks and diseases (add, remove, lock in) and worn trinkets. Open persist.estate.json or persist.roster.json; the profile's other files show in Values", r"Steam\userdata\<account>\262060\remote\profile_<n> (GOG: Documents\Darkest\profile_<n>)", r"persist.estate.json, persist.roster.json (binary, despite the name)", [(SteamUser("262060"), r"remote\profile_*"), (Documents, r"Darkest\profile_*")], ["persist.estate.json", "persist.roster.json"], 1),
    game!("Darkest Dungeon II", "Game screen: Candles of Hope (profile), Relics, torch and inventory (run.json), heroes' HP and stress (actors.json)", r"%USERPROFILE%\AppData\LocalLow\RedHook\Darkest Dungeon II\SaveFiles\<id>\profiles (runs in profile_<n>_runs\<run>\Save_<nnnn>_<stage>)", r"profile_<n>.json; the newest Save_<nnnn>_* folder's run.json and actors.json", [(LocalLow, r"RedHook\Darkest Dungeon II\SaveFiles\*\profiles")], ["profile_*.json", "run.json", "actors.json"], 5),
    game!("Darklands", "Game screen: money, bank notes, fame, the philosopher's stone, and the attributes and 19 skills of your party", r"<Steam library>\steamapps\common\Darklands\DARKLAND\SAVES (GOG: GOG Games\Darklands)", "DKSAVE<n>.SAV", [(SteamGame("Darklands"), r""), (ProgramFilesX86, r"GOG Galaxy\Games\Darklands")], ["DKSAVE*.SAV"], 3),
    game!("Darksiders", "Game screen: souls, health, wrath and difficulty of every save, and the level of each weapon and Wrath power", r"%USERPROFILE%\Documents\My Games\Darksiders", "dssave*.dsav, keen_savegame_0_0.sav", [(Documents, r"My Games\Darksiders"), (SteamUser("462780"), r"remote\autocloud\save")], ["dssave*.dsav", "dsauto.dsav", "keen_savegame_*.sav"], 3),
    game!("Darksiders Genesis", "Game screen: souls, coins, keys, health potions, creature cores, weapons and gadgets, the horsemen's powers, and the wrath and health shards of Strife and War", r"%LOCALAPPDATA%\THQ Nordic\Darksiders Genesis\Saved\SaveGames\user", r"SaveSlot_N.sav", [(LocalAppData, r"THQ Nordic\Darksiders Genesis\Saved\SaveGames\user")], ["SaveSlot_*.sav"], 1),
    game!("Darksiders II", "Game screen: gilt, health and wrath potions, and the points in every skill Death has learned. Boatman coins are shown", r"%USERPROFILE%\Documents\My Games\Darksiders2", "dssave0.dsav to dssave5.dsav", [(Documents, r"My Games\Darksiders2"), (SteamUser("50650"), "remote"), (SteamUser("388410"), "remote")], ["dssave*.dsav"], 4),
    game!("Darksiders III", "Game screen: souls, Fury's five attributes, weapon levels and every item count. Level, experience and play time are shown", r"%LOCALAPPDATA%\Darksiders3\Saved\SaveGames", "save_0.sav", [(LocalAppData, r"Darksiders3\Saved\SaveGames")], ["save_*.sav"], 1),
    game!("Darkwood", "Game screen: level, experience, health, stamina and lives, karma, the day and workbench level, and every item in the backpack and hotbar by name and amount. Plain JSON, read and written in place", r"%USERPROFILE%\AppData\LocalLow\Acid Wizard Studio\Darkwood\prof1", "sav.dat (one prof folder per profile; the _bak copies are backups)", [(LocalLow, r"Acid Wizard Studio\Darkwood\prof*")], ["sav.dat"], 1),
    game!("DARQ", "Game screen: unlocked levels and found journals", r"%USERPROFILE%\AppData\LocalLow\Unfold Games\DARQ", r"save.drq", [(LocalLow, r"Unfold Games\DARQ")], ["save.drq"], 1),
    game!("Dave the Diver", "Game screen: gold, Bei, chef flames, research and trust points, every sushi ingredient, ore and material by name with a Max crafting materials button, and your staff's levels and skills. The save's encryption is removed and put back on save", r"%USERPROFILE%\AppData\LocalLow\nexon\DAVE THE DIVER\SteamSData\<Steam id>", "GameSave_00_GD.sav (one per slot: 00, 01, 02)", [(LocalLow, r"nexon\DAVE THE DIVER\SteamSData")], ["GameSave_??_GD.sav"], 2),
    game!("Davyria: Heroes of Eternity (Ungraved)", "Game screen: gold", r"%LOCALAPPDATA%\Davyria\Saved\SaveGames", r"Slot<n>_m0.sav", [(LocalAppData, r"Davyria\Saved\SaveGames")], ["Slot*_m?.sav"], 3),
    game!("Daymare: 1998", "Game screen: the rounds in every ammo box and magazine", r"%LOCALAPPDATA%\Daymare_MASTER\Saved", r"Slot0InventoryObjects.sav", [(LocalAppData, r"Daymare_MASTER\Saved")], ["Slot?InventoryObjects.sav"], 1),
    game!("DC League of Super-Pets: The Adventures of Krypto and Ace", "Game screen: ability points, ability levels and pet adoption", r"%USERPROFILE%\AppData\LocalLow\Outright Games Ltd\DC League of Super Pets\saves", r"savedata.json", [(LocalLow, r"Outright Games Ltd\DC League of Super Pets\saves")], ["savedata.json"], 1),
    game!("DC's Justice League: Cosmic Chaos", "Game screen: coins, crafting resources, level and experience", "Windows: the registry; Linux: ~/.config/unity3d", "*.reg", [(UnityPrefs, "")], ["*Cosmic Chaos*.reg", "DCJLCC*.reg"], 1),
    game!("Dead Age 2", "Game screen: the medals, the level, experience, points, health and stamina of everyone in the camp, and the ammo, crafting parts and consumables in storage", r"%USERPROFILE%\AppData\LocalLow\SilentDreams\DeadAge2", r"Save1.json", [(LocalLow, r"SilentDreams\DeadAge2")], ["Save?.json"], 1),
    game!("Dead Cells", "Game screen: runes, Boss Stem Cells, every blueprint by name, the Legendary Forge, Boss Rush, outfits and statistics", r"<Steam library>\steamapps\common\Dead Cells\save (Steam Cloud: Steam\userdata\<account>\588650\remote; GOG: <install folder>\save)", r"user_0.dat … (one per slot) and its backups", [(SteamUser("588650"), r"remote"), (SteamGame("Dead Cells"), "save")], ["*.dat"], 1),
    game!("Dead in Bermuda", "Game screen: water, the fire, the day and everything in the inventory", r"AppData\LocalLow\CCCP\Dead In Bermuda\Profile<N>", r"SaveInBermuda.sib", [(LocalLow, r"CCCP\Dead In Bermuda")], ["SaveInBermuda*.sib"], 2),
    game!("Dead Island", "Game screen: money, and the weapons, crafting parts and supplies you carry or keep in storage", r"Steam\userdata\<id>\383150\remote\out\save (the original game: 91310)", r"save_0.sav (and save_0.sar)", [(SteamUser("383150"), r"remote\out\save"), (SteamUser("91310"), r"remote\out\save")], ["save_*.sav"], 1),
    game!("Dead Island 2", "Game screen: money, experience, medkits, fuses, crafting materials, zombie parts, ammunition, and the level of every weapon", r"%LOCALAPPDATA%\DeadIsland\Saved\SaveGames", "DeadIsland2SaveGame.sav", [(LocalAppData, r"DeadIsland\Saved\SaveGames"), (LocalAppData, r"DeadIsland\Saved\SaveGames\*")], ["DeadIsland2SaveGame*.sav"], 1),
    game!("Dead Island: Riptide", "Game screen: money, and the weapons, crafting parts and supplies you carry or keep in storage", r"Steam\userdata\<id>\383180\remote\out\save (the original game: 216250)", r"save_0.sav (and save_0.sar)", [(SteamUser("383180"), r"remote\out\save"), (SteamUser("216250"), r"remote\out\save")], ["save_*.sav"], 1),
    game!("Dead or Alive 2 (PlayStation 2)", "Game screen: points, games played, play time and play counts, the unlocked characters and menus, each fighter's unlocked costumes and story completions, and the count of every collection item; the collection flags and the save's checksum are written again", PS2_FOLDER, r"<game id> save folder (the save file inside it, named like the folder)", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Dead Rising", "Game screen: Frank's level, PP, maximum health and skills (with buttons to learn every skill or reach level 50)", r"Steam\userdata\<account>\427190\remote", r"DeadRising_01_Main … DeadRising_05_Main (one per slot; _Photo holds the photos)", [(SteamUser("427190"), r"remote")], ["DeadRising_*_Main"], 1),
    game!("Dead Rising 2", "Game screen: Chuck's level, PP, money and the attack, speed, health, item-slot and throwing upgrades (with a button to max them); the CRC-32 is rewritten", r"Documents\My Games\Dead Rising 2\saves (Steam: Steam\userdata\<account>\45740\remote)", r"DR2SAVE.DR2S", [(Documents, r"My Games\Dead Rising 2\saves"), (SteamUser("45740"), r"remote")], ["*.DR2S"], 2),
    game!("Dead Rising 2: Off the Record", "Game screen: Frank's level, PP, money and the attack, speed, health, item-slot and throwing upgrades (with a button to max them), with the load screen's copy kept in step; all the file's CRC-32s are rewritten", r"Documents\My Games\Dead Rising 2 Off The Record\saves (Steam: Steam\userdata\<account>\45770\remote)", r"DCSAV00.DSF … (one per slot)", [(Documents, r"My Games\Dead Rising 2 Off The Record\saves"), (SteamUser("45770"), r"remote")], ["*.DSF", "*.DSF.tmp"], 2),
    game!("Dead Rising 3", HEX, r"Documents\My Games\dead rising 3\saves\x64_build", r"D3S.*", [(Documents, r"My Games\dead rising 3\saves")], ["D3S.*", "d3s.*"], 2),
    game!("Dead Rising Deluxe Remaster", VALUES, r"Steam\userdata\<account>\2527390\remote\win64_save", "data*.bin", [(SteamUser("2527390"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Dead Space (2008)", "Game screen: credits, power nodes, health, air and stasis, and the ammunition in the inventory and the safe. Other items are shown", r"Documents\Electronic Arts\Dead Space", "ds_slot_01.deadspacesaved", [(Documents, r"Electronic Arts\Dead Space"), (LocalAppData, r"Electronic Arts\Dead Space")], ["*.deadspacesaved"], 1),
    game!("Dead Space 2", "Game screen: credits, power nodes, health, stasis and air, and the quantity of every item in the inventory by slot (ammo, med packs, stasis packs, power nodes, schematics). The game's two checksums are made again on save", r"Documents\EA Games\Dead Space 2", "ds_slot_NN.deadspace2saved (NN is the slot)", [(Documents, r"EA Games\Dead Space 2")], ["*.deadspace2saved"], 1),
    game!("Deadlink", "Game screen: Electrum, blueprints and the permanent upgrades you bought", r"%LOCALAPPDATA%\Deadlink\Saved\SaveGames", r"SaveSlot_01.sav", [(LocalAppData, r"Deadlink\Saved\SaveGames")], ["SaveSlot_*.sav"], 1),
    game!("Deadpool", "Game screen: Deadpool points, weapons and upgrades", r"%USERPROFILE%\Documents\My Games\Deadpool\SaveData", "<name>.profile", [(Documents, r"My Games\Deadpool\SaveData")], ["*Deadpool*.profile", "*eadpool*/*.profile"], 1),
    game!("Death Must Die", DEATH_MUST_DIE, r"%USERPROFILE%\AppData\LocalLow\Realm Archive\Death Must Die\Saves", r"Slot_0.sav", [(LocalLow, r"Realm Archive\Death Must Die\Saves")], ["Slot_*.sav"], 1),
    game!("Death Stranding (Director's Cut)", FULL, r"%LOCALAPPDATA%\KojimaProductions\DeathStrandingDC\<account>\<slot>", r"checkpoint.dat", [(LocalAppData, r"KojimaProductions\DeathStrandingDC"), (LocalAppData, r"KojimaProductions\DeathStranding")], ["checkpoint.dat"], 3),
    game!("Death Stranding 2: On the Beach", FULL, r"Documents\DEATH STRANDING 2 - ON THE BEACH\<Steam id>", r"manualsave<n>.dat, checkpointsave<n>.dat", [(Documents, r"DEATH STRANDING 2 - ON THE BEACH\*")], ["*save*.dat"], 1),
    game!("Death's Door", "Game screen: soul energy, the four stats, life seeds and shrine shards, and weapons, spells, shiny things and doors to add", r"%USERPROFILE%\AppData\LocalLow\Acid Nerve\DeathsDoor\SAVEDATA", r"Save_slot1.sav", [(LocalLow, r"Acid Nerve\DeathsDoor\SAVEDATA")], ["Save_slot*.sav"], 1),
    game!("Death's Gambit", "Game screen: attributes, shards and talent points", "the game's own folder", "player.sav, inventory.sav", [(LocalAppData, "DeathsGambit"), (LocalAppData, "Deaths_Gambit"), (SteamUser("356650"), "remote")], ["player*.sav", "inventory*.sav"], 3),
    game!("Deathloop", "Game screen: Residuum, stress level, the loop's day and location, and the progress flags (first loop, Golden Loop, Julianna, void essence ability). The save's compressed data is unpacked and packed again with the compression library of any game on this PC, and the file's checksum is made again. Close the game and turn Steam Cloud off for it first, or Steam may bring the old save back", r"%USERPROFILE%\Saved Games\Arkane Studios\Deathloop\base\savegame\<Steam id>\SLOT01", r"save.dloop", [(SavedGames, r"Arkane Studios\Deathloop\base\savegame")], ["*.dloop"], 3),
    game!("Deep Rock Galactic", DRG, r"<Steam library>\steamapps\common\Deep Rock Galactic\FSD\Saved\SaveGames", "<Steam id>_Player.sav", [(SteamGame("Deep Rock Galactic"), r"FSD\Saved\SaveGames")], ["*_Player.sav"], 1),
    game!("Deep Rock Galactic: Survivor", "Game screen: credits and the minerals, player and class ranks with their XP, stat upgrade levels", r"%USERPROFILE%\AppData\LocalLow\Funday Games\DRG Survivor", r"<Steam id>\drg_save_slot<n>_<m>.dat, drgs.dat", [(LocalLow, r"Funday Games\DRG Survivor")], ["drg_save_slot*.dat", "drgs.dat"], 2),
    game!("Deep Sky Derelicts", "Game screen: credits, energy, and the experience, health and ability points of the crew", r"AppData\LocalLow\Snowhound\Deep Sky Derelicts", r"SavedGame_<N>.sav", [(LocalLow, r"Snowhound\Deep Sky Derelicts")], ["SavedGame_?.sav"], 1),
    game!("Deer Hunter: Reloaded", "Game screen: money, level and experience", r"%APPDATA%\GameMill\DeerHunterReloaded\<account>\DH_Save", "PlayerState.dat", [(AppData, r"GameMill\DeerHunterReloaded")], ["PlayerState.dat"], 3),
    game!("Delta Force", "Game screen: the missions each player has finished", r"<Steam library>\steamapps\common\Delta Force", "player<NN>.ply", [(SteamGame("Delta Force"), ""), (ProgramFilesX86, r"NovaLogic\Delta Force")], ["player*.ply"], 1),
    game!("Delta Force: Black Hawk Down", "Game screen: the missions each player has finished", r"<Steam library>\steamapps\common\Delta Force Black Hawk Down", "dfvplr.sav", [(SteamGame("Delta Force Black Hawk Down"), ""), (ProgramFilesX86, r"NovaLogic\Delta Force Black Hawk Down")], ["dfvplr.sav"], 1),
    game!("Delta Force: Land Warrior", "Game screen: the missions each player has finished", r"<Steam library>\steamapps\common\Delta Force Land Warrior", "dflwplyr.sav", [(SteamGame("Delta Force Land Warrior"), ""), (ProgramFilesX86, r"NovaLogic\Delta Force Land Warrior")], ["dflwplyr.sav"], 1),
    game!("Delta Force: Task Force Dagger", "Game screen: the missions each player has finished", r"<Steam library>\steamapps\common\Delta Force Task Force Dagger", "plyr.sav", [(SteamGame("Delta Force Task Force Dagger"), ""), (ProgramFilesX86, r"NovaLogic\Delta Force Task Force Dagger")], ["plyr.sav"], 1),
    game!("Delta Force: Xtreme", "Game screen: the missions each player has finished", r"<Steam library>\steamapps\common\Delta Force Xtreme", "player.sav", [(SteamGame("Delta Force Xtreme"), ""), (ProgramFilesX86, r"NovaLogic\Delta Force Xtreme")], ["player.sav"], 1),
    game!("Delta Force: Xtreme 2", "Game screen: the missions each player has finished", r"<Steam library>\steamapps\common\Delta Force Xtreme 2", "player.sav", [(SteamGame("Delta Force Xtreme 2"), ""), (ProgramFilesX86, r"NovaLogic\Delta Force Xtreme 2")], ["player.sav"], 1),
    game!("Deltarune", "Game screen: party stats, gear and spells, Dark World items, key items, weapons, armor and storage by name, dark dollars and the Light World, in Chapters 1 to 5. Every line of the file can be edited.", r"%LOCALAPPDATA%\DELTARUNE", r"filech1_0 … filech5_2 (chapter and slot; dr.ini is the load menu)", [(LocalAppData, "DELTARUNE")], ["filech*"], 1),
    game!("Deltatraveler", "Game screen: name, gold, experience, play time and party members, and the items, weapons and armor by name", r"the folder the game writes SAVE0.sav to (a Deltatraveler folder under LocalLow is searched; otherwise open the file with the file browser)", "SAVE0.sav, SAVE1.sav, SAVE2.sav", [(LocalLow, "Deltatraveler")], ["SAVE*.sav"], 1),
    game!("Demon Slayer: The Hinokami Chronicles 2", "Game screen: your Kimetsu Points", r"%LOCALAPPDATA%\APK2\Saved\SaveGames", "DefaultData", [(LocalAppData, r"APK2\Saved\SaveGames")], ["DefaultData"], 2),
    game!("Depth Hunter 2: Deep Dive", "Game screen: coins, gold coins and experience", r"Documents\DepthHunterDeepDive", r"default, default_<N>", [(Documents, "DepthHunterDeepDive")], ["default", "default_?"], 1),
    game!("Descent 3", "Game screen: shields, energy, weapons and ammo", r"<Steam library>\steamapps\common\Descent 3\savegame", "saveg<number>", [(SteamGame("Descent 3"), r"savegame")], ["saveg[0-9]*"], 1),
    game!("Desperados III", "Game screen: the ammunition John Cooper, Doc McCoy, Hector Mendoza and Kate O'Hara carry in a saved level", r"%LOCALAPPDATA%\Desperados III\<user>\gameState_00\quickSave", "<level><number>.save", [(LocalAppData, "Desperados III")], ["*.save"], 4),
    game!("Destroy All Humans! (2020)", "Game screen: Crypto's DNA, the currency for weapon, saucer and ability upgrades", r"%LOCALAPPDATA%\DH\Saved\SaveGames", "DevAutoSave_<n>.sav, Save_<n>.sav", [(LocalAppData, r"DH\Saved\SaveGames")], ["*.sav"], 1),
    game!("Destroy All Humans! 2 - Reprobed", "Game screen: DNA and FuroTech Cells", r"%LOCALAPPDATA%\DH2\Saved\SaveGames", "DevAutoSave_<number>.sav, Save_<number>.sav", [(LocalAppData, r"DH2\Saved\SaveGames")], ["DevAutoSave_*.sav", "Save_*.sav"], 1),
    game!("Deus Ex (2000)", DEUS_EX, r"<install folder>\Save\Save#### (Steam: steamapps\common\Deus Ex\Save; some installs: Documents\Deus Ex\Save)", r"<map>.dxs: open the map named in SaveInfo.dxs, which holds JC (open SaveInfo.dxs to see which)", [(SteamGame("Deus Ex"), r"Save"), (Documents, r"Deus Ex\Save")], ["*.dxs"], 1),
    game!("Deus Ex: Human Revolution", HEX, r"Steam\userdata\<account>\238010\remote", r"GAMEA1_4 …", [(SteamUser("238010"), r"remote")], ["GAME*"], 1),
    game!("Deus Ex: Mankind Divided", "Game screen: credits, Praxis kits, crafting parts and ammo stacks; experience is shown. The game state is unpacked and packed again on save. Close the game and turn Steam Cloud off for it first, or Steam may bring the old save back", r"Steam\userdata\<account>\337000\remote", r"DXNGsavegame0000.dat", [(SteamUser("337000"), r"remote")], ["DXNGsavegame*.dat"], 1),
    game!("Devil May Cry (PlayStation 2)", "Game screen: clear and save counts, character, difficulty, mission, maximum health, red, yellow and blue orbs, the Alastor and Ifrit skills, every mission rank, the secret missions, statistics and combo rankings; each SaveData-NN file of the save folder is one slot, and its checksum is written again", PS2_FOLDER, r"<game id>/SaveData-00 … SaveData-09 inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Devil May Cry 3", "Game screen: red orbs, health, items and the level and experience of every style, for each save slot", r"Steam\userdata\<account>\631510\remote (HD Collection); <Steam library>\steamapps\common\Devil May Cry 3 (2006)", "dmc3.sav (HD Collection), save0.sav (2006 release)", [(SteamUser("631510"), "remote"), (SteamGame("Devil May Cry 3"), "")], ["dmc3.sav", "save?.sav"], 1),
    game!("Devil May Cry 3 (PlayStation 2)", "Game screen: red orbs, health, items and the level and experience of every style, for each save slot", PS2_FOLDER, r"the save folder on a PlayStation 2 card", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps"], 3),
    game!("Devil May Cry 5", "Game screen: red and gold orbs. The save is decrypted with the game's key and its checksum made again on save; edit offline (the game has online features)", r"Steam\userdata\<account>\601150\remote\win64_save", "data000.bin", [(SteamUser("601150"), r"remote\win64_save")], ["data000.bin"], 1),
    game!("Devil May Cry HD Collection (Devil May Cry 1)", "Game screen for Devil May Cry 1 (dmc1.sav): red, yellow and blue orbs and play time for each used slot", r"Steam\userdata\<account>\631510\remote", r"dmc1.sav (dmc2.sav, dmc3.sav)", [(SteamUser("631510"), r"remote")], ["dmc1.sav"], 1),
    game!("Devil May Cry HD Collection (Devil May Cry 2)", "Game screen: the red orbs of every saved game, with play time and date", r"Steam\userdata\<account>\631510\remote", r"dmc2.sav", [(SteamUser("631510"), r"remote")], ["dmc2.sav"], 1),
    game!("Devil's Hunt", "Game screen: souls and fury", r"%LOCALAPPDATA%\DevilsHuntUnreal\Saved\SaveGames", r"profile_1.sav", [(LocalAppData, r"DevilsHuntUnreal\Saved\SaveGames")], ["profile_?.sav"], 1),
    game!("Diablo", "Game screen: gold, experience, attributes, life and mana, spell levels, and the durability and charges of items. Works with DevilutionX saves too", r"%APPDATA%\diasurgical\devilution (DevilutionX) or the install folder", "single_0.sv to single_9.sv", [(AppData, r"diasurgical\devilution"), (ProgramFilesX86, r"GOG Galaxy\Games\Diablo")], ["single_?.sv"], 1),
    game!("Diablo II (Lord of Destruction 1.10+)", FULL, r"%USERPROFILE%\Saved Games\Diablo II (1.13 and older: <install folder>\Save)", r"<name>.d2s", [(SavedGames, r"Diablo II")], ["*.d2s"], 1),
    game!("Diablo II: Resurrected", FULL, r"%USERPROFILE%\Saved Games\Diablo II Resurrected", r"<name>.d2s (SharedStash*.d2i is the shared stash)", [(SavedGames, r"Diablo II Resurrected")], ["*.d2s", "SharedStash*.d2i"], 2),
    game!("Diddy Kong Racing (N64, emulator saves)", "Game screen: races, silver coins, bosses, trophies and keys of all three slots, plus Drumstick, T.T. and Adventure Two", N64_FOLDER, r"<ROM name>.eep", [(Documents, "Project64"), (Documents, "ROMs")], ["*Diddy Kong Racing*.eep", "*Diddy Kong Racing*.srm"], 3),
    game!("Digimon Story Cyber Sleuth: Complete Edition", "Game screen: yen, party memory, the ABI, CAM and personality of the party's Digimon, and the supplies, equipment and farm goods, for both stories; the PC version's encryption is handled, and Switch saves open too", r"%LOCALAPPDATA%\BANDAI NAMCO Entertainment\Digimon Story Cyber Sleuth Complete Edition\Saved\SaveGames\<Steam id>", r"0000.bin …", [(LocalAppData, r"BANDAI NAMCO Entertainment\Digimon Story Cyber Sleuth Complete Edition\Saved\SaveGames\*")], ["00??.bin"], 1),
    game!("Digimon Story: Time Stranger", "Game screen: yen, Anomaly Points, items, and the talent, bond and personality of every Digimon you own. The save is decrypted and encrypted again on save", r"<Steam library>\steamapps\common\Digimon Story Time Stranger\gamedata\savedata\<id>", "0000.bin, 0001.bin …", [(SteamGame("Digimon Story Time Stranger"), r"gamedata\savedata")], ["[0-9][0-9][0-9][0-9].bin"], 2),
    game!("Digimon World (PlayStation)", "Game screen: bits and merit points, the partner's HP, MP, stats, mood, weight and age, and the items in the bag and in storage", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Digimon World 3 (PlayStation)", "Game screen: bits, and the level, experience, HP, MP, stats and resistances of all eight partners", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Dino Crisis 2", "Game screen: health, extinction points, ammo and items", r"<Steam library>\steamapps\common\Dino Crisis 2\", "SAVE<number>.DAT", [(SteamGame("Dino Crisis 2"), r"")], ["SAVE[0-9][0-9].DAT", "*/SAVE[0-9][0-9].DAT"], 1),
    game!("Disciples III: Renaissance", "Game screen: gold, stone and mana, and your units' HP and attributes, skill points, runes and other items", r"Documents\My Games\DisciplesIII\Save\Maps", r"<map>.dat", [(Documents, r"My Games\DisciplesIII\Save\Maps"), (Documents, r"My Games\DisciplesIII Resurrection\Save\Maps")], ["*.dat"], 1),
    game!("Disciples: Liberation", "Game screen: Avyanna's level and skill points, gold, and every unit's level and experience", r"%APPDATA%\Kalypso Media\Disciples Liberation\Saves\<Steam ID>", r"ManualSave__slotData_<number>.d4s", [(AppData, r"Kalypso Media\Disciples Liberation\Saves")], ["*slotData_*.d4s"], 2),
    game!("Disco Elysium", "Game screen: money, level, experience, skill points, the four attributes and all 24 skills, from the save's .ntwtf.zip (the zip is repacked with its other files kept)", r"%USERPROFILE%\Documents\ZAUM Studio\Disco Elysium\SaveGames", r"<name>.ntwtf.zip", [(Documents, r"ZAUM Studio\Disco Elysium\SaveGames")], ["*.ntwtf.zip"], 1),
    game!("Disgaea 6 Complete", "Game screen: HL, what is stored in the Juice Bar, the level, experience, mana, karma and base stats of every character, and the base stats of every item, worn or not", r"%APPDATA%\Nippon Ichi Software, Inc\Disgaea 6 Complete", "save.<n>", [(AppData, r"Nippon Ichi Software, Inc\Disgaea 6 Complete\*")], ["save.0*"], 1),
    game!("Disgaea PC", "Game screen: each character's level, experience, current HP and SP, the eight stats and mana. The save's own compression is unpacked and packed again", r"%USERPROFILE%\Documents\Disgaea PC", "SAVE<n>.DAT", [(Documents, r"Disgaea PC")], ["SAVE*.DAT"], 1),
    game!("Dishonored", "Game screen: coins. The save's zlib chunks are unpacked and packed again on save; the coin count is found by its surroundings and only offered when exactly one record fits. Runes, rewire tools and elixirs aren't located yet (hex view)", r"Steam\userdata\<account>\205100\remote\userdata\<account>\205100\remote", r"dishonored0.sav, DisAutoSave0.sav", [(SteamUser("205100"), r"remote")], ["*.sav"], 1),
    game!("Dishonored 2 / Death of the Outsider", "Game screen: Raw Whalebone, runes, and bolts, bullets, grenades, spring razors and stun mines (each up to what the player can carry), plus the map and how many bonecharm traits are learned, for Dishonored 2. checkpoint.dat is unpacked and packed again with its check value on save; game.details opens as values (chapter, chaos level…)", r"%USERPROFILE%\Saved Games\Arkane Studios\Dishonored2\base\savegame\SLOT<n>", r"checkpoint.dat (the game state), game.details", [(SavedGames, r"Arkane Studios\Dishonored2\base\savegame"), (SavedGames, r"Arkane Studios\Dishonored2_DOTO\base\savegame")], ["checkpoint.dat", "game.details"], 2),
    game!("Disney Bolt", "Game screen: health upgrades, power upgrades and mini-games", r"%APPDATA%\Disney Interactive Studios\Disney Bolt\storage", "Saved Game<number>", [(AppData, r"Disney Interactive Studios\Disney Bolt\storage")], ["Saved Game*"], 1),
    game!("Disney Epic Mickey: Rebrushed", "Game screen: e-tickets, health, paint, thinner, guardians and sketches", r"%LOCALAPPDATA%\recolored\Saved\<user ID>\SaveGames", "Slot<n>_AutoSave<n>.sav", [(LocalAppData, r"recolored\Saved\*\SaveGames")], ["Slot*_*.sav"], 1),
    game!("Disney Infinity", "Game screen: sparks, and the money of each play set", r"%APPDATA%\Disney Interactive\Disney Infinity <N>.0\<account>\SavedGame\win32", r"P0, SCA0, SIN0, SLR0, SMU0, SPC0, STS0", [(AppData, r"Disney Interactive")], ["P0", "SCA0", "SIN0", "SLR0", "SMU0", "SPC0", "STS0", "SRR?"], 5),
    game!("Dispatch", "Game screen: each hero's level, experience, skill points and stats, your dispatcher rank and hacking lives", r"%LOCALAPPDATA%\Dispatch\Saved\SaveGames", "SaveSlot<N>.sav", [(LocalAppData, r"Dispatch\Saved\SaveGames")], ["SaveSlot?.sav"], 1),
    game!("Divine Divinity", "Game screen: experience and attributes, and the gold your hero carries", r"<install folder>\savegames\<save>", "data.000, inv.b0", [(SteamGame("divine_divinity"), "savegames")], ["data.000", "inv.b0"], 2),
    game!("Divinity II: Developer's Cut", "Game screen: gold, experience, unspent attribute and skill points, and the five attributes", r"%LOCALAPPDATA%\Divinity 2\Savegames", "savegame<NN>.dxg", [(LocalAppData, r"Divinity 2\Savegames")], ["*.dxg"], 1),
    game!("Divinity II: Ego Draconis", "Game screen: gold, experience, unspent attribute and skill points, and the five attributes", r"%LOCALAPPDATA%\Divinity 2\Savegames", r"savegame<NN>.dsg", [(LocalAppData, r"Divinity 2\Savegames")], ["*.dsg"], 1),
    game!("Divinity: Dragon Commander", "Game screen: gold and research points of every commander", r"Documents\Larian Studios\Dragon Commander\Savegames", r"<save name>.lsb", [(Documents, r"Larian Studios\Dragon Commander\Savegames")], ["*.lsb"], 1),
    game!("Divinity: Original Sin 2 Definitive Edition", "Game screen: each player character's experience, vitality, attributes, abilities, talents, unspent points, gold and item stack sizes. Skills can be learned by name, and any kind of item found in an inventory in the save can be added to a character's bag", r"Documents\Larian Studios\Divinity Original Sin 2 Definitive Edition\PlayerProfiles\<profile>\Savegames\Story\<save>", r"<save>.lsv", [(Documents, r"Larian Studios\Divinity Original Sin 2 Definitive Edition\PlayerProfiles\*\Savegames\Story")], ["*.lsv"], 2),
    game!("Divinity: Original Sin Enhanced Edition", "Game screen: each party member's attributes, unspent points, experience, vitality, gold and item stack sizes; the save package is unpacked and packed again", r"Documents\Larian Studios\Divinity Original Sin Enhanced Edition\PlayerProfiles\<profile>\Savegames_patch\<save>", "<save>.lsv", [(Documents, r"Larian Studios\Divinity Original Sin Enhanced Edition\PlayerProfiles")], ["*.lsv"], 4),
    game!("Dodo Peak", "Game screen: coins, the highest level unlocked, and the stars and best time of every level", r"%LOCALAPPDATA%\DodoPeak\Saved\SaveGames", r"DODO_SAVE.sav", [(LocalAppData, r"DodoPeak\Saved\SaveGames")], ["DODO_SAVE.sav"], 1),
    game!("Doki Doki Literature Club Plus!", "Game screen: your name, the playthrough you are on and the content warnings", r"%USERPROFILE%\AppData\LocalLow\Team Salvato\Doki Doki Literature Club Plus", "save_persistent.sav", [(LocalLow, r"Team Salvato\Doki Doki Literature Club Plus")], ["save_persistent.sav"], 1),
    game!("Don't Starve", "Health, hunger, sanity and temperature, the inventory, worn backpack and every chest (add, swap or remove items, repair gear, freshen food, full stacks of crafting materials), the recipes learned, the season and the day count", r"Documents\Klei\DoNotStarve\save", r"survival_1, survival_2, survival_3, profile", [(Documents, r"Klei\DoNotStarve\save")], ["survival_*", "profile"], 1),
    game!("Don't Starve Together", "A player's own file: health, hunger, sanity, temperature and wetness, the inventory and worn backpack (add, swap or remove items, repair gear, freshen food, full stacks of crafting materials) and the recipes learned. The world file: the season, the days passed and left in it, and every chest", r"Documents\Klei\DoNotStarveTogether\<id>\Cluster_<n>\Master\save\session\<session id>", "0000000NNN", [(Documents, r"Klei\DoNotStarveTogether")], ["0000000???"], 6),
    game!("Donkey Kong 64 (N64, emulator saves)", "Game screen: for each of the three save slots the play time, melons, the Kongs freed, each Kong's Banana Coins, Cranky's moves, slam level, gun, ammo belt and instrument upgrades, the moves and items, plus the Mystery menu unlocks; the Banana Fairies, Battle Crowns, Boss Keys and every level's Golden Bananas, Banana Medals, blueprints, coloured bananas and Bananaport pads are in the Tree. Each Kong's Golden Banana count follows the bananas ticked, and every CRC is made again on save", N64_FOLDER, r"<ROM name>.eep (2048 bytes)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Donkey Kong 64*.eep", "*Donkey Kong 64*.srm"], 3),
    game!("Donkey Kong Country (SNES, emulator saves)", "Game screen: finished levels, bonus rooms and the place on the map for every slot and player, with the completion rate counted again", SNES_FOLDER, r"<ROM name>.srm", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Donkey Kong Country*.srm", "*Donkey Kong Country*.sav"], 3),
    game!("Donkey Kong Country 2 (SNES, emulator saves)", "Game screen: Kremkoins, bonus rooms and Hero's Coins for every slot, with the completion rate counted again", SNES_FOLDER, r"<ROM name>.srm", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Donkey Kong Country 2*.srm", "*Donkey Kong Country 2*.sav"], 3),
    game!("Donkey Kong Country 3 (SNES, emulator saves)", "Game screen: DK Coins, Bear Coins and Bonus Coins for every slot", SNES_FOLDER, r"<ROM name>.srm", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Donkey Kong Country 3*.srm", "*Donkey Kong Country 3*.sav"], 3),
    game!("Donkey Kong Country: Tropical Freeze (Switch)", "Game screen: Banana Coins, balloons and the items from Funky's shop", SWITCH_FOLDER, "save.bin (title id 0100C1F0051B6000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["save.bin"], 4),
    game!("Donut County (Switch)", "Game screen: your place in the story, the Trashopedia and the finished tasks", SWITCH_FOLDER, "savegame (title id 0100E2800C364000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["savegame"], 4),
    game!("Doom 3", "Game screen: armor, ammo and weapons", r"<Steam library>\steamapps\common\Doom 3\base\savegames", "*.save", [(SteamGame("Doom 3"), r"base\savegames")], ["*.save"], 1),
    game!("DOOM Eternal", "Decrypted with your Steam account and encrypted again on save; profile.bin opens for Value search and game.details as text (its checksum isn't worked out, so leave it alone). The level saves (game_duration.dat) are packed again inside and aren't opened further", r"Steam\userdata\<account>\782330\remote", r"PROFILE\profile.bin, <slot>\game.details, <slot>\game_duration.dat", [(SteamUser("782330"), "remote")], ["profile.bin", "game.details", "game_duration.dat"], 2),
    game!("Doom II", "Game screen: health, armor, ammo, weapons and keys", r"<Steam library>\steamapps\common\Doom 2\base", "DOOMSAV<number>.DSG", [(SteamGame("Doom 2"), r"base")], ["*.dsg"], 1),
    game!("Door Kickers", "Game screen: the squad's experience, each trooper's experience, kills, injuries and mission results, the doctrine points and the stars used", r"%USERPROFILE%\Documents\KillHouseGames\DoorKickers", r"roster.xml, doctrine.xml, unlocked.xml", [(Documents, r"KillHouseGames\DoorKickers")], ["roster.xml", "doctrine.xml", "unlocked.xml"], 1),
    game!("Door Kickers 2", "Game screen: the experience and missions won of every trooper", r"%LOCALAPPDATA%\KillHouseGames\DoorKickers2", r"roster.xml", [(LocalAppData, r"KillHouseGames\DoorKickers2")], ["roster.xml"], 2),
    game!("Doors: Paradox", "Game screen: the last finished level and scroll", r"%USERPROFILE%\AppData\LocalLow\Big Loop Studios\Doors_ Paradox", "doorsparadoxlive.dat", [(LocalLow, r"Big Loop Studios\Doors_ Paradox")], ["doorsparadoxlive.dat"], 1),
    game!("Double Dragon Gaiden: Rise of the Dragons", "Game screen: tokens, and the cash and continues of each saved run", r"AppData\LocalLow\Secret Base\DoubleDragonGaiden_ROTD", r"stats", [(LocalLow, r"Secret Base\DoubleDragonGaiden_ROTD")], ["stats"], 1),
    game!("Double Dragon Neon", "Game screen: the money you spend in the shops", r"%APPDATA%\Wayforward Technologies\DoubleDragon", r"save0.sav", [(AppData, r"Wayforward Technologies\DoubleDragon")], ["save0.sav"], 1),
    game!("Dracula 3: The Path of the Dragon", "Game screen: dice games won, state of puzzles and items", r"<game folder>\Users\<profile>", "Save.<NNN>", [(SteamGame("Dracula 3"), "Users"), (ProgramFilesX86, r"GOG Galaxy\Games\Dracula 3\Users")], ["Save.*"], 2),
    game!("Dracula: Origin", "Game screen: items Van Helsing carries", r"%APPDATA%\Games\dracula\save", "save_<number>.jpg", [(AppData, r"Games\dracula\save")], ["save_*.jpg"], 1),
    game!("Dragon Age II", "Game screen: money, level, experience, attributes and unspent attribute and ability points of Hawke and each companion, friendship and rivalry, and backpack stack sizes", r"Documents\BioWare\Dragon Age 2\Characters\<name>\Saves\<slot>", r"savegame.das (and <number>.das auto saves)", [(Documents, r"BioWare\Dragon Age 2\Characters\*\Saves")], ["*.das"], 2),
    game!("Dragon Age: Inquisition", "Game screen: gold, power, influence, perk points and shards, each party member's experience and ability points, and the stack sizes of the crafting materials, research items and valuables in the inventory. Materials you don't have can be added.", r"Documents\BioWare\Dragon Age Inquisition\Save", "DAISAVE<number>.DAS", [(Documents, r"BioWare\Dragon Age Inquisition\Save")], ["DAISAVE*.DAS"], 2),
    game!("Dragon Age: Origins (and Awakening)", DAO, r"Documents\BioWare\Dragon Age\Characters\<name>\Saves\<slot>", r"<name>.das, savegame.das (auto and quick saves)", [(Documents, r"BioWare\Dragon Age\Characters\*\Saves")], ["*.das"], 2),
    game!("Dragon Age: The Veilguard", "Game screen: Rook's level, experience and skill points; the companions' experience, bonds and skill points; each faction's reputation and strength; currencies and crafting materials", r"Documents\BioWare\Dragon Age The Veilguard\save games\<account>\<character>", "<save>.csav", [(Documents, r"BioWare\Dragon Age The Veilguard\save games")], ["*.csav"], 3),
    game!("Dragon Ball Xenoverse", "Game screen: each custom character's level, experience, attribute points and the six attributes", r"Steam\userdata\<account>\323470\remote", "dbxv.sav", [(SteamUser("323470"), r"remote")], ["dbxv.sav"], 1),
    game!("Dragon Ball Xenoverse 2", "Game screen: Zeni, TP medals, items, capsules, Super Souls and clothes by name, the skills you have learned, and each custom character's level, experience and attributes. Edit offline only", r"%USERPROFILE%\Documents\DB Xenoverse2 (Steam Cloud copy: Steam\userdata\<account>\454650\remote\DBXV2)", "DBXV2.sav", [(SteamUser("454650"), r"remote\DBXV2"), (Documents, r"DB Xenoverse2")], ["DBXV2.sav", "dbxv2.sav"], 1),
    game!("Dragon Ball Z: Budokai Tenkaichi 2 (PlayStation 2)", "Game screen: zeni, every unlockable character and form, and the count of every Z-item and Dragon Ball (Budokai Tenkaichi 2 and Sparking! NEO); the obtained flags and the save's checksum are written again", PS2_FOLDER, r"<game id> save folder (the save file inside it, named like the folder)", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Dragon Quest Builders 2", "Game screen: the builder's level, experience and stats, mini medals, equipment, and the items of the bag and pockets by name. Items can be added, and materials can be set to never run out", r"Documents\My Games\DRAGON QUEST BUILDERS II\Steam\<Steam id>\SD\B00", "CMNDAT.BIN", [(Documents, r"My Games\DRAGON QUEST BUILDERS II\Steam")], ["CMNDAT.BIN"], 1),
    game!("Dragon Quest VIII (PlayStation 2)", "Game screen: gold coins, bank vault, casino tokens, mini medals, every warp place, each party member's level, experience, HP, MP, stats and skill attributes, the 396 bag slots and the battle records", PS2_FOLDER, r"<game id> save folder (the save file inside it, named like the folder)", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Dragon Quest XI S: Echoes of an Elusive Age", "Game screen: gold, mini medals, Perfectionist's Pearls and casino tokens, every party member's level and stats, and items and equipment by name with ones you don't have yet. Max crafting materials fills up everything used in forging", r"Documents\My Games\DRAGON QUEST XI S\Steam\<Steam id>", "data000.sav (and the other slots)", [(Documents, r"My Games\DRAGON QUEST XI S\Steam\*")], ["*.sav"], 2),
    game!("Dragon Warrior VII (PlayStation)", "Game screen: gold, the bank and casino coins, and the level, experience, HP, MP and stats of the hero and five companions", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Dragon's Dogma 2", "Game screen: gold and Rift Crystals. Decrypted with your Steam account (plain and compressed saves) and encrypted again on save", r"Steam\userdata\<account>\2054970\remote\win64_save", "data*.bin", [(SteamUser("2054970"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Dragon's Dogma: Dark Arisen", "Game screen: gold, Rift Crystals, level, experience, health, stamina and base stats, and every vocation's rank and experience for the Arisen and the main pawn, and item counts in both inventories and in storage. The save's packing (header, size and checksum) is opened and written again, and the Arisen's data, which the save keeps twice, is written to both copies", r"Steam\userdata\<account>\367500\remote", "DDDA.sav", [(SteamUser("367500"), "remote")], ["DDDA.sav"], 1),
    game!("Drakensang: River of Time", "Game screen: each hero's level, adventure points (earned and to spend), life, endurance, astral energy, eight attributes and every talent, with the party slot to tell your party from the cutscene copies. The SQLite save is edited in place; items and money are in the Tree", r"Documents\Drakensang_TRoT\profiles\default\save\savegame_<n>", "savegame.dsa (the screenshot and .nfo beside it are not needed)", [(Documents, r"Drakensang_TRoT\profiles\default\save\*")], ["savegame.dsa"], 2),
    game!("Drakensang: The Dark Eye", "Game screen: each hero's level, adventure points (earned and to spend), life, endurance, astral energy, eight attributes and every talent, with the party slot to tell your party from the cutscene copies. The SQLite save is edited in place; items and money are in the Tree", r"Documents\Drakensang\profiles\default\save\savegame_<n>", "savegame.dsa (the screenshot and .nfo beside it are not needed)", [(Documents, r"Drakensang\profiles\default\save\*")], ["savegame.dsa"], 2),
    game!("Draugen", "Game screen: journal pages and map drawings", r"%LOCALAPPDATA%\Draugen\Saved\SaveGames\Slot<n>", "SaveGame.sav", [(LocalAppData, r"Draugen\Saved\SaveGames")], ["SaveGame.sav"], 2),
    game!("DreamWorks Dragons Dawn of New Riders", "Game screen: extra hearts, weapon levels and resources", r"%USERPROFILE%\AppData\LocalLow\Outright Games Ltd\Dragons Dawn Of New Riders", r"storageslot0.dat", [(LocalLow, r"Outright Games Ltd\Dragons Dawn Of New Riders")], ["storageslot?.dat"], 1),
    game!("DREDGE", "Game screen: funds, hull tier, sanity and catch counts", r"%USERPROFILE%\AppData\LocalLow\Black Salt Games\DREDGE", r"dredge-save0.bin, dredge-save1.bin, dredge-save2.bin", [(LocalLow, r"Black Salt Games\DREDGE")], ["dredge-save*.bin"], 1),
    game!("Dressmaker", "Game screen: your gold", "the game's own folder", "<name>.json", [(SteamGame("Dressmaker"), "")], ["*.json"], 1),
    game!("Drive Beyond Horizons", "Game screen: the rules of the run: loot, zombies, rust, wear and damage", r"%LOCALAPPDATA%\DriveBeyondHorizons\Saved\SaveGames", "AUTOSAVE_*.sav", [(LocalAppData, r"DriveBeyondHorizons\Saved\SaveGames")], ["AUTOSAVE_*.sav"], 1),
    game!("Drug Dealer Simulator", "Game screen: money, cash stacks, debt, level and skills", r"%LOCALAPPDATA%\DrugDealerSimulator\Saved\Serialized", r"saveSlot-0.save", [(LocalAppData, r"DrugDealerSimulator\Saved\Serialized")], ["saveSlot-?.save"], 1),
    game!("DuckTales: Remastered", "Game screen: money", r"%APPDATA%\Wayforward Technologies\DuckTales", "save<n>.sav", [(AppData, r"Wayforward Technologies\DuckTales"), (SteamUser("237630"), "remote")], ["save?.sav"], 1),
    game!("Duke Nukem 3D", "Game screen: health, armor, ammo, weapons and items", r"C:\GOG Games\Duke Nukem 3D", "GAME<number>.SAV", [(ProgramFilesX86, r"GOG Galaxy\Games\Duke Nukem 3D"), (SteamGame("Duke Nukem 3D"), "")], ["GAME[0-9].SAV"], 1),
    game!("Duke Nukem Forever", "Game screen: ego and ammo", r"Steam\userdata\<account>\57900\remote", "last.dcp", [(SteamUser("57900"), "remote"), (SteamGame("Duke Nukem Forever"), "System")], ["last.dcp"], 1),
    game!("Duke of Alpha Centauri", "Game screen: experience, hull, shield and weapon damage", r"AppData\LocalLow\Duke of alpha centauri\Duke of alpha centauri", r"PlayerUpgrades.json", [(LocalLow, r"Duke of alpha centauri\Duke of alpha centauri")], ["PlayerUpgrades.json"], 1),
    game!("Dune (1992)", "Game screen: spice, Fremen troops and the equipment in every place", "<game folder>", "DUNE<number>S<number>.SAV", [(ProgramFilesX86, "Dune")], ["dune*s*.sav"], 1),
    game!("Dune II: The Building of a Dynasty", "Game screen: credits", r"<game folder>", "_SAVE<number>.DAT", [(ProgramFilesX86, "Dune II")], ["_save*.dat"], 1),
    game!("Dungeon Defenders", "Game screen: each hero's level, experience, and hero and tower stat points", r"<install folder>\Binaries\Win32", r"DunDefHeroes.dun", [(SteamGame("Dungeon Defenders"), r"Binaries\Win32")], ["DunDefHeroes.dun"], 1),
    game!("Dungeon Lords", "Game screen: gold, experience, advancement points, attributes, protections and all 43 skills", r"<install folder>\save", r"game<NN>.sav", [(SteamGame("Dungeon Lords"), r"save")], ["game*.sav"], 1),
    game!("Dungeon Rats", "Game screen: health, skill points, stats and skills of yourself, your companions and the other living fighters", r"Documents\My Games\Dungeon Rats", r"*.sav", [(Documents, r"My Games\Dungeon Rats")], ["*.sav"], 1),
    game!("Dungeon Siege", "Game screen: the party's gold, and every hero's melee, ranged, nature magic and combat magic with strength, dexterity and intelligence. Class, level, place and play time are shown", r"Documents\Dungeon Siege\Save", "Auto-Save.dsasave", [(Documents, r"Dungeon Siege\Save")], ["*.dssave", "*.dsasave", "*.dsqsave"], 1),
    game!("Dungeon Siege II", "Game screen: skill and power ranks for every character in the party, up to 20 and 3. Levels and attributes are shown", r"Documents\My Games\Dungeon Siege 2\Save", "<name>.ds2party", [(Documents, r"My Games\Dungeon Siege 2\Save")], ["*.ds2party"], 3),
    game!("Dungeons of Hinterberg", "Game screen: your Hinterbucks", r"AppData\LocalLow\<developer>\Dungeons of Hinterberg", "Inventory.hb", [(LocalLow, r"*\Dungeons of Hinterberg")], ["Inventory.hb"], 2),
    game!("Dustland Delivery", "Game screen: your money", "the game's own folder", "<slot>.json", [(SteamGame("Dustland Delivery"), "")], ["*.json"], 1),
    game!("Dying Light", FULL, r"Steam\userdata\<account>\239140\remote\out\save", r"save_main_0.sav (gzip)", [(SteamUser("239140"), r"remote\out\save")], ["*.sav"], 1),
    game!("Dying Light 2 / The Beast", FULL, r"Steam\userdata\<account>\534380\remote\out\save (backups in Documents\dying light 2\out\-save_backups)", r"save_main_0.sav (gzip)", [(SteamUser("534380"), r"remote\out\save"), (SteamUser("3008130"), r"remote\out\save"), (Documents, r"dying light 2\out\-save_backups"), (Documents, r"dying light the beast\out\-save_backups")], ["*.sav", "*.sav.bak"], 1),
    game!("Dynasty Warriors 3: Complete Edition Remastered", "Opens as an Unreal save: every property by name, numbers and text changed in place", r"%LOCALAPPDATA%\KoeiTecmo\DW3CE_RE\Saved\SaveGames", "GameStatusData.sav", [(LocalAppData, r"KoeiTecmo\DW3CE_RE\Saved\SaveGames")], ["*.sav"], 2),
    game!("Dynasty Warriors 4 Hyper", "Game screen: the difficulty, each officer's playable flag, life, Musou, attack, defense, experience and weapon experience, and the level of every item; the checksum is rewritten", r"Documents\KOEI\Dynasty Warriors 4 Hyper\Savedata", "save.dat", [(Documents, r"KOEI\Dynasty Warriors 4 Hyper\Savedata")], ["save.dat"], 1),
    game!("Dynasty Warriors 6", "Game screen: every officer's level, experience and kills, the weapons with their attack bonus and element, and the horses", r"Documents\KOEI\Dynasty Warriors 6\Savedata", r"save.dat", [(Documents, r"KOEI\Dynasty Warriors 6\Savedata")], ["save.dat"], 1),
    game!("Dynasty Warriors 7: Xtreme Legends Definitive Edition", "Game screen: gold and each officer's health, attack, defense, power, speed and skill points; the stream cipher and word checksum are rewritten", r"Documents\KoeiTecmo\Dynasty Warriors 7 DX\Savedata (Japanese PC release: Documents\TecmoKoei\Shin Sangokumusou 6\Savedata)", "save.dat", [(Documents, r"KoeiTecmo\Dynasty Warriors 7 DX\Savedata"), (Documents, r"TecmoKoei\Shin Sangokumusou 6\Savedata")], ["save.dat"], 1),
    game!("Dynasty Warriors 8: Xtreme Legends Complete Edition", "Game screen: gold, gems, facility and weapon materials, and each officer's attack, defence, health and weapon-compatibility stars. The encrypted save is opened and both checksums kept right", r"Documents\TecmoKoei\Dynasty Warriors 8\Savedata", "save.dat", [(Documents, r"TecmoKoei\Dynasty Warriors 8\Savedata")], ["save.dat"], 1),
    game!("DYSMANTLE", "Game screen: level, experience, skills to pick and every material in storage", r"%APPDATA%\10tons\DYSMANTLE\save\0", r"profile.save", [(AppData, r"10tons\DYSMANTLE\save\*")], ["profile.save"], 1),
    game!("Dyson Sphere Program", "Game screen: the soil pile and the amount of every stack in the inventory and in every depot. Any item can be added to a free inventory slot by name, and Max crafting materials fills the ores, ingots and components", r"Documents\Dyson Sphere Program\Save", "<name>.dsv, _lastexit_.dsv, _autosave_0.dsv", [(Documents, r"Dyson Sphere Program\Save")], ["*.dsv"], 1),
    game!("Earth Defense Force 5", "Game screen: the four armor totals (Ranger, Wing Diver, Air Raider, Fencer) of MAIN.GST. The save is decrypted and encrypted again and its checksum is written; the rest of the file is kept as it is", r"Documents\My Games\EDF5\SAVE_DATA\<Steam id64>\saveslot00", "MAIN.GST", [(Documents, r"My Games\EDF5\SAVE_DATA")], ["MAIN.GST"], 3),
    game!("Earthlock", "Game screen: money and the level of everyone in the party", r"AppData\LocalLow\Snowcastle Games\Earthlock", r"Earthlock_Save_*.efom", [(LocalLow, r"Snowcastle Games\Earthlock")], ["Earthlock_Save_*.efom"], 1),
    game!("Eastshade", "Game screen: glowstones, inspiration, materials and teas", r"AppData\LocalLow\Eastshade Studios\Eastshade", r"<name>.BIN", [(LocalLow, r"Eastshade Studios\Eastshade")], ["*.BIN"], 2),
    game!("ECHO: Secrets of the Lost Cavern", "Game screen: moves, state of puzzles and items", r"<game folder>\Users\<profile>", "Save.<NNN>", [(ProgramFilesX86, r"GOG Galaxy\Games\ECHO - Secrets of the Lost Cavern\Users")], ["Save.*"], 2),
    game!("Effie", "Game screen: level, experience and powers", r"%LOCALAPPDATA%\Effie\Saved\SaveGames", r"EffieGame.sav", [(LocalAppData, r"Effie\Saved\SaveGames")], ["EffieGame.sav"], 1),
    game!("Egypt II: The Heliopolis Prophecy", "Game screen: items carried", r"<game folder>\Data\SaveGame", "<number>.sav", [(ProgramFilesX86, r"GOG Galaxy\Games\Egypt 2\Data\SaveGame")], ["*.sav"], 1),
    game!("Eiyuden Chronicle: Hundred Heroes", "Opens as JSON: money, the roster, stats, equipment and inventory, every value by name. The save's Triple-DES encryption is removed and put back on save", r"%USERPROFILE%\AppData\LocalLow\505 Games S_p_A\EiyudenChronicle\<Steam id>\SaveData", "UserData<n>.dat", [(LocalLow, r"505 Games S_p_A\EiyudenChronicle\*\SaveData")], ["UserData*.dat"], 1),
    game!("Elden Ring", FULL, r"%APPDATA%\EldenRing\<Steam id>", "ER0000.sl2", [(AppData, "EldenRing")], ["ER0000.sl2"], 2),
    game!("Elden Ring Nightreign", "Game screen: Murks and Sigs of every character, and each relic's effects and curses, changed only to combinations the game makes. Relics move in and out of each hero's vessels, only into slots they fit, and can take another colour of the same relic. The encrypted save is opened and its checksums written again. Edited saves can get an account banned online (Easy Anti-Cheat): edit only for offline play", r"%APPDATA%\Nightreign\<Steam id>", "NR0000.sl2", [(AppData, "Nightreign")], ["NR0000.sl2"], 2),
    game!("ELEX", "Game screen: Elexit, experience, attribute and learning points, Cold and the five attributes", r"%USERPROFILE%\Saved Games\ELEX\SaveGames", "SaveData_<N>.save", [(SavedGames, r"ELEX\SaveGames"), (SavedGames, r"Piranha Bytes\ELEX")], ["SaveData_*.save"], 2),
    game!("ELEX II", "Game screen: Elexit, experience, attribute and learning points, Cold and the five attributes", r"%USERPROFILE%\Saved Games\ELEX2\SaveGames", "SaveData_<N>.save", [(SavedGames, r"ELEX2\SaveGames")], ["SaveData_*.save"], 1),
    game!("Emperor: Rise of the Middle Kingdom", "Game screen: the city's treasury", r"<install folder>\Save\<family name>", "<name>.sav", [(SteamGame("Emperor Rise of the Middle Kingdom"), r"Save\*"), (ProgramFilesX86, r"GOG Galaxy\Games\Emperor - Rise of the Middle Kingdom\Save\*")], ["*.sav"], 2),
    game!("Empire: Total War", "Game screen: every nation's treasury, the men and experience of your units, and your research points", r"%APPDATA%\The Creative Assembly\Empire\save_games", r"<name>.empire_save", [(AppData, r"The Creative Assembly\Empire\save_games")], ["*.empire_save"], 1),
    game!("Encased", "Game screen: combonds, crafting materials, ammunition, and every other stack your character carries", r"%USERPROFILE%\AppData\LocalLow\Dark Crystal Games\Encased\UserProfiles", "Quicksave_1.sav", [(LocalLow, r"Dark Crystal Games\Encased\UserProfiles\*")], ["*.sav"], 1),
    game!("Enclave", "Game screen: gold, the gold found in each mission, and what each character carries", r"<install folder>\Sbz1\Save\<name>", r"gamestate.xrg", [(SteamGame("Enclave"), r"Sbz1\Save")], ["gamestate.xrg"], 2),
    game!("ENDER LILIES: Quietus of the Knights", "Game screen: Lily's level, blight (experience) and prayer heals, Stagnant Blight, Furious Blight and Ancient Souls, every spirit's level, and any spirit, relic or ability to add", r"%LOCALAPPDATA%\EnderLilies\Saved\SaveGames\<Steam id>", "GameSlot_0.sav, GameSlot_1.sav, GameSlot_2.sav", [(LocalAppData, r"EnderLilies\Saved\SaveGames")], ["GameSlot_*.sav"], 2),
    game!("ENDER MAGNOLIA: Bloom in the Mist", "Game screen: level and currencies", r"%LOCALAPPDATA%\EnderMagnolia\Saved\SaveGames", "GameSlot_0.sav", [(LocalAppData, r"EnderMagnolia\Saved\SaveGames")], ["GameSlot_*.sav"], 2),
    game!("Enderal: Forgotten Stories (Special Edition)", FULL, r"Documents\My Games\Enderal Special Edition\Saves", "*.ess", [(Documents, r"My Games\Enderal Special Edition\Saves"), (Documents, r"My Games\Enderal\Saves")], ["*.ess"], 1),
    game!("Endless Space", "Game screen: the Dust in the treasury", r"Documents\Endless Space\Save", r"*.bin", [(Documents, r"Endless Space\Save")], ["*.bin"], 2),
    game!("Enshrouded", "Game screen: the character's level, every weapon's and armour piece's upgrades and durability, and the amount of every stack carried. Materials, food, potions, spells and ammo can be added to the bag by name, with a Max crafting materials button", r"%USERPROFILE%\Saved Games\Enshrouded (Steam Cloud: Steam\userdata\<account>\1203620\remote)", "character<n>.ksd", [(SavedGames, r"Enshrouded"), (SteamUser("1203620"), "remote")], ["character*.ksd"], 1),
    game!("Enslaved: Odyssey to the West", "Game screen: tech orbs and ammo", r"<Steam folder>\userdata\<id>\245280\remote", "MAINSAVE", [(SteamUser("245280"), "remote"), (Documents, r"My Games\UnrealEngine3\MonkeyGame\SaveData")], ["MAINSAVE", "*/MAINSAVE"], 1),
    game!("Enter the Gungeon", "Game screen: every Gungeoneer's Hegemony credits, runs, deaths, kills, money, play time and floors cleared, the hidden Gungeoneers, every shop item and unlock flag, and the guns and items of the Ammonomicon by name", r"%USERPROFILE%\AppData\LocalLow\Dodge Roll\Enter the Gungeon (Steam Cloud: Steam\userdata\<account>\311690\remote)", r"SlotA.save", [(SteamUser("311690"), r"remote"), (LocalLow, r"Dodge Roll\Enter the Gungeon")], ["Slot?.save"], 1),
    game!("Epic Battle Fantasy 5", "Game screen: gold, summon points, and each hero's level, experience, AP and limit; the base64 packing of the .meow save is opened and written again", r"<install folder> (Steam: Steam\steamapps\common\Epic Battle Fantasy 5)", "*.meow (the game's saves and EBF5backup.meow)", [(SteamGame("Epic Battle Fantasy 5"), "")], ["*.meow"], 1),
    game!("Epistory - Typing Chronicles", "Game screen: skill points", r"%USERPROFILE%\AppData\LocalLow\Fishing Cactus\Epistory", "skill_manager.bin", [(LocalLow, r"Fishing Cactus\Epistory")], ["skill_manager.bin"], 1),
    game!("Escape from Duckov", "Game screen: money, experience and the day. Easy Save 3 data (the game's own quirk of writing a value without its key is read)", r"%USERPROFILE%\AppData\LocalLow\TeamSoda\Duckov\Saves", "Save_<n>.sav", [(LocalLow, r"TeamSoda\Duckov\Saves")], ["Save_*.sav"], 1),
    game!("Escape the Backrooms", "Game screen: sanity, keys found, unlocks and the levels you have completed", r"%LOCALAPPDATA%\EscapeTheBackrooms\Saved\SaveGames", "SINGLEPLAYER_*.sav", [(LocalAppData, r"EscapeTheBackrooms\Saved\SaveGames")], ["*.sav"], 1),
    game!("Escape Velocity Nova", "Game screen: credits, combat rating, ship upgrades, licenses and ammunition", r"<install folder>\Pilots", "<pilot>.plt", [(ProgramFilesX86, r"EV Nova\Pilots")], ["*.plt"], 1),
    game!("Etherlords", "Game screen: each player's elemental resources and remaining mana, each hero's level, experience and skill upgrades, and the campaign's points and day", r"<game folder>\Save", r"*.savc", [(SteamGame("Etherlords"), r"Save")], ["*.savc"], 3),
    game!("Euro Truck Simulator", "Game screen: money, career level, the truck's odometer and fuel, and totals", r"Documents\Euro Truck Simulator\save", r"game.sii", [(Documents, r"Euro Truck Simulator\save")], ["game.sii"], 2),
    game!("Euro Truck Simulator 2", TRUCKSIM, r"Documents\Euro Truck Simulator 2\profiles\<profile>\save\<save name>", "game.sii (a packed ScsC file or plain text)", [(Documents, r"Euro Truck Simulator 2\profiles")], ["game.sii"], 4),
    game!("Europa Universalis III", "Game screen: your country's treasury, prestige, stability, manpower, inflation, war exhaustion and army and navy tradition; every other country by tag in the Tree", r"Documents\Paradox Interactive\Europa Universalis III\save games", "*.eu3", [(Documents, r"Paradox Interactive\Europa Universalis III\save games")], ["*.eu3"], 1),
    game!("Europa Universalis IV", FULL, r"Documents\Paradox Interactive\Europa Universalis IV\save games", "*.eu4", [(Documents, r"Paradox Interactive\Europa Universalis IV\save games")], ["*.eu4"], 1),
    game!("Europa Universalis V", PDX_EU5, r"Documents\Paradox Interactive\Europa Universalis V\save games", "*.eu5", [(Documents, r"Paradox Interactive\Europa Universalis V\save games")], ["*.eu5"], 1),
    game!("EverSiege: Untold Ages", "Game screen: glory and shards", "the game's own folder", "Campaign.sav", [(SteamGame("EverSiege"), "")], ["Campaign.sav"], 1),
    game!("EVERSPACE", "Game screen: DNA fragments, the pilot's records and every perk with its level and lock, from CurrentPlayerSave.sav (the unlocked perks and blueprints stay in the Tree)", r"<install folder>\RSG\Saved\SaveGames (Steam: Steam\steamapps\common\EVERSPACE)", "CurrentPlayerSave.sav (the pilot); the run saves beside it", [(SteamGame("EVERSPACE"), r"RSG\Saved\SaveGames"), (LocalAppData, r"RSG\Saved\SaveGames")], ["CurrentPlayerSave.sav"], 1),
    game!("Everspace 2", "Game screen: credits, level, experience and device upgrade tokens, and the crafting resources by name. The packed save is unpacked and packed again for you; ships and items are in the Tree", r"%LOCALAPPDATA%\ES2\Saved\SaveGames", "ES2_<date>.sav (the game), ES2__PREVIEW_<date>.sav and MetaData.sav (small, no progress)", [(LocalAppData, r"ES2\Saved\SaveGames")], ["ES2_2*.sav", "ES2_[0-9]*.sav"], 1),
    game!("Everwind", "Game screen: the character's level, the number of items in every bag slot, and the level of tools, weapons and armour", r"%LOCALAPPDATA%\Everwind\Saved\SaveGames\<slot>", "Player_Local.sav", [(LocalAppData, r"Everwind\Saved\SaveGames")], ["Player_*.sav"], 2),
    game!("Evil Genius", "Game screen: money, every agency's heat and notoriety, henchmen with their lives and special abilities, and each minion's health, loyalty, smarts, attention and endurance", r"<install folder>\DynamicResources\Layouts", "<name>.lay", [(SteamGame("Evil Genius"), r"DynamicResources\Layouts")], ["*.lay"], 1),
    game!("Evil West", "Game screen: experience, level, perk points and money", r"%LOCALAPPDATA%\HighMoon\Saved\SaveGames", r"PlayerStateSave.sav", [(LocalAppData, r"HighMoon\Saved\SaveGames")], ["PlayerStateSave.sav"], 1),
    game!("Exit the Gungeon", "Game screen: Hegemony credits, wins, deaths, chests opened and play time", r"AppData\LocalLow\Dodge Roll\Exit the Gungeon\<Steam id>", r"SlotA.save", [(LocalLow, r"Dodge Roll\Exit the Gungeon\*")], ["Slot?.save"], 1),
    game!("Expeditions: A MudRunner Game", "Game screen: money and statistics", r"Steam\userdata\<account>\2477340\remote", r"completesave.cfg", [(SteamUser("2477340"), "remote")], ["completesave*.cfg"], 1),
    game!("Eye of the Beholder", "Game screen: hit points, food, level, experience, attributes and alignment of every character", r"<install folder>", "EOBDATA.SAV", [(ProgramFilesX86, r"GOG Galaxy\Games\Eye of the Beholder")], ["EOBDATA.SAV"], 3),
    game!("F-Zero X (N64, emulator saves)", "Game screen: the everything-unlocked switch, the VS and sound options, each cup's Grand Prix progress, the cups won with all thirty machines in every class, the Time Attack times (five places and the best lap) of all twenty-four courses and the Death Race time. Every block's sum is made again on save; the emulator's .sra and .srm saves open with their words swapped or not", N64_FOLDER, r"<ROM name>.sra (32 KiB)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*F-Zero X*.sra", "*F-Zero X*.srm"], 3),
    game!("F.E.A.R.", "Game screen: health, slow motion, medkits and ammo", r"C:\Users\Public\Documents\Monolith Productions\FEAR\Save", "Slot<NN>.sav", [(PublicDocuments, r"Monolith Productions\FEAR\Save"), (PublicDocuments, r"TimeGate Studios\FEARXP\Save"), (PublicDocuments, r"TimeGate Studios\FEARXP2\Save")], ["Slot??.sav", "Quick.sav", "Checkpoint.sav"], 1),
    game!("F.E.A.R. 3", "Game screen: rank and points", r"Steam\userdata\<account>\21100\local", "User.profile", [(SteamUser("21100"), "")], ["User.profile"], 3),
    game!("F.I.S.T.: Forged In Shadow Torch", "Game screen: money, data disks, health and stamina", r"ZingangGame\Saved\SaveGames in the game folder or %LOCALAPPDATA%", "The file with SaveData and the slot number", [(LocalAppData, r"ZingangGame\Saved\SaveGames")], ["*SaveData ?.sav"], 1),
    game!("F1 Manager 2022", "Game screen: the manager, team and season, and your team's money; the save's packed database is unpacked, changed and packed again", r"%LOCALAPPDATA%\F1Manager22\Saved\SaveGames", r"<name>.sav", [(LocalAppData, r"F1Manager22\Saved\SaveGames")], ["*.sav"], 1),
    game!("Fable Anniversary", "Game screen: the hero's gold, morality, renown and renown level, age, and the general, strength, skill and will experience left to spend", r"Documents\My Games\FableHD\Saves\<hero>", "AutoSave, Manual - Save1", [(Documents, r"My Games\FableHD\Saves")], ["AutoSave", "Manual - Save*"], 2),
    game!("Fable III", "Game screen: gold, the royal treasury, guild seals and morality", r"%USERPROFILE%\Saved Games\Lionhead Studios\Fable 3", "hero1autosave_herosave.bin", [(SavedGames, r"Lionhead Studios\Fable 3")], ["*_herosave.bin"], 3),
    game!("Fable: The Lost Chapters", "Game screen: the hero's gold, morality, renown and renown level, age, and the general, strength, skill and will experience left to spend", r"Documents\My Games\Fable\Saves\<hero name>", "AutoSave, AutoSave.qs, Manual - Save1 ... (no extension)", [(Documents, r"My Games\Fable\Saves")], ["AutoSave*", "Manual - Save*"], 2),
    game!("Factorio", "Game screen (read only): the game version, scenario and mods from the save's level-init.dat (Factorio 2.x). Nothing is edited", r"%APPDATA%\Factorio\saves", "<name>.zip", [(AppData, r"Factorio\saves")], ["*.zip"], 1),
    game!("Fallout (1997)", FALLOUT12, r"<install folder>\data\SAVEGAME\SLOT01 … SLOT10 (Steam: steamapps\common\Fallout; GOG: GOG Games\Fallout)", r"SAVE.DAT (the .SAV files next to it are the maps)", [(SteamGame("Fallout"), r"data\SAVEGAME")], ["SAVE.DAT"], 1),
    game!("Fallout 2", FALLOUT12, r"<install folder>\data\SAVEGAME\SLOT01 … SLOT10 (Steam: steamapps\common\Fallout 2; GOG: GOG Games\Fallout 2)", r"SAVE.DAT (the .SAV files next to it are the maps)", [(SteamGame("Fallout 2"), r"data\SAVEGAME")], ["SAVE.DAT"], 1),
    game!("Fallout 3", FALLOUT3NV, r"Documents\My Games\Fallout3\Saves", "*.fos", [(Documents, r"My Games\Fallout3\Saves")], ["*.fos"], 2),
    game!("Fallout 4", FULL, r"Documents\My Games\Fallout4\Saves", "*.fos", [(Documents, r"My Games\Fallout4\Saves"), (Documents, r"My Games\Fallout4VR\Saves")], ["*.fos"], 2),
    game!("Fallout Shelter", FALLOUT_SHELTER, r"%LOCALAPPDATA%\FalloutShelter (Steam, Windows Store) or Steam\userdata\<account>\588430\remote", "Vault1.sav, Vault2.sav, Vault3.sav", [(LocalAppData, "FalloutShelter"), (SteamUser("588430"), "remote")], ["Vault*.sav"], 1),
    game!("Fallout Tactics: Brotherhood of Steel", "Game screen: health, experience, skill points, perks to take and SPECIAL of every squad member, and the ammo and other stacks they carry", r"<Steam library>\steamapps\common\Fallout Tactics\core\user\save", "<name>.sav", [(SteamGame("Fallout Tactics"), r"core\user\save")], ["*.sav"], 2),
    game!("Fallout: New Vegas", FALLOUT3NV, r"Documents\My Games\FalloutNV\Saves", "*.fos", [(Documents, r"My Games\FalloutNV\Saves")], ["*.fos"], 2),
    game!("FANTASIAN Neo Dimension", "Game screen: money, each party member's experience, skill points, HP and MP, the count of every item, and adding items you don't have. One save slot is open at a time and the others are left as they were", r"Documents\My Games\FANTASIAN Neo Dimension\Steam\<Steam id>\_data", "root.json", [(Documents, r"My Games\FANTASIAN Neo Dimension\Steam\*\_data")], ["root.json"], 1),
    game!("Fantasy Sango 5", "Game screen: money, items, and the experience, HP, MP and attributes of every hero", r"<install folder>\save", r"the numbered saves in the save folder", [(SteamGame("Fantasy Sango 5"), r"save")], ["*.sav"], 1),
    game!("Far Cry (Ubisoft Connect games)", HEX, r"Ubisoft Connect: <Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\<game number>", r"<number>.save", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\*")], ["*.save", "*.save.z"], 1),
    game!("Far Cry 2", "Game screen: diamonds, with your kills by weapon", r"Documents\My Games\Far Cry 2\Saved Games", "<number>.sav", [(Documents, r"My Games\Far Cry 2\Saved Games")], ["*.sav"], 1),
    game!("Far Cry 4", "Game screen: Ajay's money (with the completion shown), changed in place in the save's object tree", r"<Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\420 (or 856, 969)", "1.save, 2.save …", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\420"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\856"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\969")], ["*.save"], 1),
    game!("Farm Together", "Game screen: coins, diamonds, medals, the farm's level and the level of everything you grow", r"Steam\userdata\<account>\673950\remote, or %USERPROFILE%\AppData\LocalLow\Milkstone Studios\FarmTogether", r"<steam id>_farm_0", [(SteamUser("673950"), "remote"), (LocalLow, r"Milkstone Studios\FarmTogether")], ["*farm_?", "*farm_?.*"], 1),
    game!("Farming Simulator 15", "Game screen: money, loan, difficulty and the farm's totals from careerSavegame.xml, and your machines from vehicles.xml", r"Documents\My Games\FarmingSimulator2015\savegame<n>", r"careerSavegame.xml, vehicles.xml", [(Documents, r"My Games\FarmingSimulator2015\savegame*")], ["careerSavegame.xml", "vehicles.xml"], 1),
    game!("Farming Simulator 17", "Game screen: money, loan, difficulty and game rules from careerSavegame.xml, and your machines from vehicles.xml", r"Documents\My Games\FarmingSimulator2017\savegame<n>", r"careerSavegame.xml, vehicles.xml", [(Documents, r"My Games\FarmingSimulator2017\savegame*")], ["careerSavegame.xml", "vehicles.xml"], 1),
    game!("Farming Simulator 19", "Game screen: money and loan from farms.xml, your machines from vehicles.xml, land from farmland.xml, storage from items.xml, and difficulty, game rules and play time from careerSavegame.xml", r"Documents\My Games\FarmingSimulator2019\savegame<n>", r"farms.xml, vehicles.xml, farmland.xml, items.xml, careerSavegame.xml", [(Documents, r"My Games\FarmingSimulator2019\savegame*")], ["farms.xml", "vehicles.xml", "farmland.xml", "items.xml", "careerSavegame.xml"], 1),
    game!("Farming Simulator 2011", "Game screen: money, cows, difficulty and the farm's totals", r"Documents\My Games\FarmingSimulator2011", r"careerSavegame.xml", [(Documents, r"My Games\FarmingSimulator2011\savegame*")], ["careerSavegame.xml"], 1),
    game!("Farming Simulator 2013", "Game screen: money, loan, difficulty and the farm's totals", r"Documents\My Games\FarmingSimulator2013", r"careerSavegame.xml", [(Documents, r"My Games\FarmingSimulator2013\savegame*")], ["careerSavegame.xml"], 1),
    game!("Farming Simulator 22", "Game screen: money and loan from farms.xml, your machines from vehicles.xml, land from farmland.xml, animals and storage from placeables.xml, bales from items.xml, and difficulty, game rules and play time from careerSavegame.xml", r"Documents\My Games\FarmingSimulator2022\savegame<n>", r"farms.xml, vehicles.xml, farmland.xml, placeables.xml, items.xml, careerSavegame.xml", [(Documents, r"My Games\FarmingSimulator2022\savegame*")], ["farms.xml", "vehicles.xml", "farmland.xml", "placeables.xml", "items.xml", "careerSavegame.xml"], 1),
    game!("Farming Simulator 25", "Game screen: money and loan from farms.xml, your machines from vehicles.xml, land from farmland.xml, animals and storage from placeables.xml, bales from items.xml, and difficulty, game rules and play time from careerSavegame.xml", r"Documents\My Games\FarmingSimulator2025\savegame<n>", r"farms.xml, vehicles.xml, farmland.xml, placeables.xml, items.xml, careerSavegame.xml …", [(Documents, r"My Games\FarmingSimulator2025\savegame*")], ["*.xml"], 1),
    game!("Fashion Police Squad", "Game screen: which levels are open and completed, and the best time of each", r"AppData\LocalLow\Mopeful Games\Fashion Police Squad", r"Save_*.json", [(LocalLow, r"Mopeful Games\Fashion Police Squad")], ["Save_?.json"], 1),
    game!("Fast & Furious Spy Racers: Rise of SH1FT3R", "Game screen: coins and race totals", r"%LOCALAPPDATA%\3DClouds\FF\Saved\SaveGames", r"GameProgression.sav", [(LocalAppData, r"3DClouds\FF\Saved\SaveGames")], ["GameProgression.sav"], 1),
    game!("FATE", "Game screen: gold, fame, attributes, skills and unspent points", r"%LOCALAPPDATA%\WildTangent\Fate\Persistent\SAVE", "<number>.FFD", [(LocalAppData, r"WildTangent\Fate\Persistent\SAVE"), (ProgramData, r"WildTangent\FateSteam\Persistent\SAVE")], ["*.ffd"], 2),
    game!("Fenimore Fillmore: 3 Skulls of the Toltecs", "Game screen: items carried", r"%APPDATA%\CasualBrothers\3Skulls\default\Savegames", "Save<NNNN>Auto.sg1", [(AppData, r"CasualBrothers\3Skulls\default\Savegames")], ["*.sg1"], 1),
    game!("Fenimore Fillmore: The Westerner", "Game screen: money and the state of the story", r"%APPDATA%\CasualBrothers\TheWesterner\default\SavedGames", "Save<NNNN>Auto.v12", [(AppData, r"CasualBrothers\TheWesterner\default\SavedGames")], ["*.v12"], 1),
    game!("Ferocious", "Game screen: cash, health, armor, crafting materials, and the ammo in your bag and in your weapons", r"%USERPROFILE%\AppData\LocalLow\Omeletteandyogurt\Ferocious", "*.savegame", [(LocalLow, r"Omeletteandyogurt\Ferocious")], ["*.savegame"], 1),
    game!("FEZ", "Game screen: keys, cubes, anti-cubes, cube bits, owls, heart cubes, first-person view and 3D glasses", r"%APPDATA%\FEZ", r"SaveSlot0", [(AppData, "FEZ")], ["SaveSlot?"], 1),
    game!("Fight'N Rage", "Game screen: the coins you spend on characters, costumes and modes", r"AppData\LocalLow\sebagamesdev\fightnrage\savedata", r"data.sav", [(LocalLow, r"sebagamesdev\fightnrage\savedata")], ["data.sav"], 1),
    game!("Filthy Lucre", "Game screen: credits and experience", r"the game's own folder", r"<Steam ID>.json", [(SteamGame("Filthy Lucre"), "")], ["7656*.json"], 4),
    game!("Final Fantasy (NES, emulator saves)", "Game screen: gil, every hero's class, level, stats, weapons, armor and spells, the orbs, items and key items", NES_FOLDER, r"<ROM name>.sav", [(Documents, "Mesen2"), (Documents, "ROMs")], ["Final Fantasy (*.sav"], 3),
    game!("Final Fantasy (PlayStation)", "Game screen: Gil and steps, the class, level, experience, HP, MP, stats and equipment of the four heroes, and the items in the bag", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy II (PlayStation)", "Game screen: Gil and steps, the HP, MP, stats, equipment, weapon skills and spells of all nine characters, and the items in the bag", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy III (3D Remake)", "Game screen: gil, each party member's experience, HP and job levels, and every item, weapon, piece of armor and spell by name, including ones you don't have, for each save", r"%LOCALAPPDATA%\FF3_Win32\<Steam id>", "SAVE.BIN", [(LocalAppData, r"FF3_Win32\*")], ["SAVE.BIN"], 1),
    game!("Final Fantasy IV: The After Years", "Game screen: gil, each party member's experience, max HP, max MP and attributes, and every item by name, including ones you don't have, for each save of every tale", r"%LOCALAPPDATA%\FF4A\<Steam id>", "SAVE.BIN", [(LocalAppData, r"FF4A\*")], ["SAVE.BIN"], 1),
    game!("Final Fantasy IX", FULL, r"%USERPROFILE%\AppData\LocalLow\SquareEnix\FINAL FANTASY IX\Steam\EncryptedSavedData", r"SavedData_ww.dat (encrypted), SavedData_ww_Memoria_*.dat", [(LocalLow, r"SquareEnix\FINAL FANTASY IX")], ["*.dat"], 3),
    game!("Final Fantasy IX (PlayStation)", "Game screen: gil, records, every item by name, and each character's level, experience, HP, MP, stats and ability AP", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy Pixel Remaster (I-VI)", FULL, r"Documents\My Games\FINAL FANTASY <numeral> PR\Steam\<Steam id>", "Slot files with a long name ending in = (decrypted and encrypted again on save)", [(Documents, r"My Games\FINAL FANTASY*PR\Steam\*")], ["*="], 1),
    game!("Final Fantasy Resonance", FFRESONANCE, r"%LOCALAPPDATA%\FFRS\Steam\<Steam id>", "GameSaveData<n>.sav (0 is the autosave)", [(LocalAppData, r"FFRS\Steam\*")], ["GameSaveData*.sav"], 1),
    game!("Final Fantasy Tactics (PlayStation)", "Game screen: war funds, each of the 20 units' job, level, experience, Brave, Faith and equipment, and the count of every weapon, helmet, armor, accessory and item", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy V (PlayStation)", "Game screen: Your gil, the job, level, experience, HP, MP, stats and equipment of the four heroes, and the inventory's items", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy VI (PlayStation)", "Game screen: Money, steps and play time, the level, HP, MP, experience, stats, esper and equipment of the party, and the inventory's items", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy VI (SNES, emulator saves)", "Game screen: for each of the three slots gil, steps and play time, every party member's level, HP, MP, experience, stats, esper and equipment, and the inventory's items and quantities. Each slot's sum is kept right", SNES_FOLDER, r"<ROM name>.srm (8 KiB)", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Final Fantasy*.srm", "*Final Fantasy*.sav"], 3),
    game!("Final Fantasy VII (2013 Steam)", FULL, r"Documents\Square Enix\FINAL FANTASY VII Steam\user_<id>", r"save00.ff7 …", [(Documents, r"Square Enix\FINAL FANTASY VII Steam")], ["*.ff7"], 2),
    game!("Final Fantasy VII (PlayStation)", "Game screen: gil, GP and play time, every character's level, stats, equipment, materia and limit breaks, items, materia and the chocobo stables", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy VII Rebirth", FULL, r"Documents\My Games\FINAL FANTASY VII REBIRTH\Steam\<Steam id>", r"ff7rebirth000.sav …", [(Documents, r"My Games\FINAL FANTASY VII REBIRTH\*\*")], ["ff7rebirth*.sav"], 1),
    game!("Final Fantasy VII Remake Intergrade", FULL, r"Documents\My Games\FINAL FANTASY VII REMAKE\(Steam or EOS)\<id>", r"ff7remake000.sav …", [(Documents, r"My Games\FINAL FANTASY VII REMAKE\*\*")], ["ff7remake*.sav"], 1),
    game!("Final Fantasy VIII (PlayStation)", "Game screen: gil, story progression and Triple Triad record, the party's experience, HP and stat bonuses, every stocked magic, the Guardian Forces (experience, HP, obtained), all 198 bag slots and the quantity of each Triple Triad card. The save's CRC is written again. Has a Max crafting materials button", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Final Fantasy VIII Remastered", "Game screen: gil, story progression and Triple Triad record, the party's experience, HP and stat bonuses, every stocked magic, the Guardian Forces, the bag and the Triple Triad cards (also the 2000 PC release's saves). Has a Max crafting materials button", r"Documents\My Games\FINAL FANTASY VIII Remastered\Steam\<Steam id>\game_data\user\saves", "slot1_save01.ff8 (the auto save) … slot2_save30.ff8", [(Documents, r"My Games\FINAL FANTASY VIII Remastered\Steam\*\game_data\user\saves")], ["*.ff8"], 1),
    game!("Final Fantasy X (PlayStation 2)", "Game screen: gil, every character's and aeon's stats, abilities, overdrives and equipment, all item slots, key items and the Monster Arena", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Final Fantasy X / X-2 HD Remaster", FULL, r"Documents\SQUARE ENIX\FINAL FANTASY X&X-2 HD Remaster", r"ffx_###", [(Documents, r"SQUARE ENIX\FINAL FANTASY X&X-2 HD Remaster")], ["ffx_*", "ffx2_*"], 3),
    game!("Final Fantasy X-2 (PlayStation 2)", "Game screen: gil, items and accessories, dresspheres and garment grids, and Yuna, Rikku and Paine's experience, stats and dressphere abilities", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Final Fantasy XII (PlayStation 2)", "Game screen: gil and clan points, each character's level, stats, gear, licenses and gambits, every item, weapon, armor, accessory and piece of loot by name, and the magicks, technicks and gambits you own", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Final Fantasy XII The Zodiac Age", "Game screen: gil and clan points, each character's level, experience, license points, stats, jobs, gear, licenses and gambits, every item, weapon, armor, accessory and piece of loot by name with a Max crafting materials button, and the magicks, technicks and gambits you own. The save is unpacked and packed again with its checksum rewritten; the autosave (slot 000) is shown only", r"Documents\My Games\FINAL FANTASY XII THE ZODIAC AGE\<Steam id>", "FFXII_001 … (one file per slot)", [(Documents, r"My Games\FINAL FANTASY XII THE ZODIAC AGE\*")], ["FFXII_*"], 1),
    game!("Final Fantasy XIII", FULL, r"%LOCALAPPDATA%\SquareEnix\FinalFantasyXIII\save", "ff13-NN.dat", [(LocalAppData, r"SquareEnix\FinalFantasyXIII\save")], ["ff13-*.dat"], 1),
    game!("Final Fantasy XV", FULL, r"Documents\My Games\FINAL FANTASY XV\Steam\<Steam id>\savestorage (also Steam\userdata\<account>\637650\remote)", r"gameplay slot files", [(Documents, r"My Games\FINAL FANTASY XV"), (SteamUser("637650"), r"remote"), (GamePass("39EA002F.FINALFANTASYXVforPC_n746a19ndrrjg"), "")], ["*.save", "*.sav", "*.dat", "gameplay*"], 4),
    game!("Final Fantasy XVI", "Game screen: gil, Ability Points, consumables and materials, and Max crafting materials (99, 999 or 9999 per material); level and max HP shown. The save inside each slot picture is unpacked with a dictionary read from your own installed copy of the game and packed again with its CRC-32 rewritten; the autosave's ten saves are picked with Tools › Open another file in this archive", r"Documents\My Games\FINAL FANTASY XVI\Steam\<Steam id> (EOS for Epic)", r"one .png file per slot, plus the autosave", [(Documents, r"My Games\FINAL FANTASY XVI\*\*")], ["*.png", "*.sav"], 1),
    game!("Fire Emblem Engage (Switch)", "Game screen: money, bond fragments, difficulty and mode; every character's class, level, experience, skill points, stats, inherited skills and equipment; the convoy, items, ingots (with a Max crafting materials button), Emblem bonds, supports and bond rings", SWITCH_FOLDER, "Auto or Manual0 (title id 0100A6301214E000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["Manual*"], 4),
    game!("Fire Emblem: Path of Radiance (GameCube saves)", "Game screen: for each used slot the funds, bonus experience, every character's level, stat gains, weapon experience and equipment, and the convoy", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Fire Emblem*.gci", "*Path of Radiance*.gci", "*GFE*.gci"], 3),
    game!("Fire Emblem: The Blazing Blade (GBA, emulator saves)", "Game screen: for each used slot the funds, every unit's level, experience, stats, weapon experience and equipment, and Merlinus's stock", GBA_FOLDER, r"<ROM name>.sav (32 KiB)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Blazing Blade*.sav", "*Fire Emblem*.sav"], 3),
    game!("Fishing Sim World", "Game screen: points, level, experience and the fish you caught", r"%LOCALAPPDATA%\FishingGame\Saved\SaveGames", r"FSWUserProfile.sav", [(LocalAppData, r"FishingGame\Saved\SaveGames")], ["FSWUserProfile.sav"], 1),
    game!("Five Nights at Freddy's", "Game screen: night and stars", r"%APPDATA%\MMFApplications", r"freddy", [(AppData, "MMFApplications")], ["freddy"], 1),
    game!("Five Nights at Freddy's 2", "Game screen: night and stars", r"%APPDATA%\MMFApplications", r"freddy2", [(AppData, "MMFApplications")], ["freddy2"], 1),
    game!("Five Nights at Freddy's 3", "Game screen: night, stars and the good ending", r"%APPDATA%\MMFApplications", r"freddy3", [(AppData, "MMFApplications")], ["freddy3"], 1),
    game!("Five Nights at Freddy's 4", "Game screen: night, and which nights are beaten", r"%APPDATA%\MMFApplications", r"fn4", [(AppData, "MMFApplications")], ["fn4"], 1),
    game!("Five Nights at Freddy's: Security Breach", "Game screen: security level, flash charges, Fazwatch and Freddy power, Freddy's upgrades and arcade high scores", r"%LOCALAPPDATA%\fnaf9\Saved\SaveGames", r"SaveGameSlot<n>.sav, AutoSave.sav", [(LocalAppData, r"fnaf9\Saved\SaveGames")], ["SaveGameSlot?.sav", "Auto*.sav"], 1),
    game!("Five Nights at Freddy's: Sister Location", "Game screen: night, lives and the keycard", r"%APPDATA%\MMFApplications", r"sl", [(AppData, "MMFApplications")], ["sl"], 1),
    game!("Flash and AIR games (.sol saves)", "Every value by name (numbers, flags, text, lists), written back with its own type; dates, byte arrays and class names are kept as they were", r"%APPDATA%\Macromedia\Flash Player\#SharedObjects\<id>\<site or localhost> (AIR games: %APPDATA%\<game>\Local Store\#SharedObjects)", r"<name>.sol", [(AppData, r"Macromedia\Flash Player\#SharedObjects\*")], ["*.sol"], 6),
    game!("FlatOut 2", "Game screen: money", r"<Steam library>\steamapps\common\FlatOut2\Savegame", "player<number>.sav", [(SteamGame("FlatOut2"), r"Savegame"), (SteamGame("FlatOut 2"), r"Savegame")], ["player*.sav"], 1),
    game!("FNaF World", "Game screen: Faz Tokens and the level of every character", r"%APPDATA%\MMFApplications", r"fnafw1, fnafw2, fnafw3", [(AppData, "MMFApplications")], ["fnafw?"], 1),
    game!("Fobia - St. Dinfna Hotel", "Game screen: health, upgrade points, loaded rounds, and how many of each item you carry or keep in the storage box", r"%LOCALAPPDATA%\Fobia\Saved\SaveGames", "FobiaSave<n>.sav", [(LocalAppData, r"Fobia\Saved\SaveGames")], ["FobiaSave*.sav"], 1),
    game!("Food Truck Simulator", "Game screen: money, prestige and the truck's fuel", r"%LOCALAPPDATA%\FTR3\Saved\SaveGames", r"*.sav", [(LocalAppData, r"FTR3\Saved\SaveGames")], ["*.sav"], 1),
    game!("Football Referee Simulator", "Game screen: money, level, points, followers, and what you own from the shop", r"%USERPROFILE%\AppData\LocalLow\VladimirPlyashkun\Football Referee Simulator", r"save_<n>_0", [(LocalLow, r"VladimirPlyashkun\Football Referee Simulator")], ["save_*"], 1),
    game!("For The King", "Game screen: each hero's gold, level, XP, health and focus, and the party's life pool. The gzip and UTF-16 wrapping is removed and put back on save", r"%USERPROFILE%\AppData\LocalLow\IronOak Games\FTK\save", "<adventure>_<date>.run (one per adventure in progress)", [(LocalLow, r"IronOak Games\FTK\save"), (LocalLow, r"IronOak Games\FTKsave")], ["*.run"], 1),
    game!("For the King II", "Game screen: lore", r"%USERPROFILE%\AppData\LocalLow\IronOak Games\For The King II", "User.ftk2", [(LocalLow, r"IronOak Games\For The King II"), (LocalLow, r"IronOak Games\For The King II\*")], ["User.ftk2"], 2),
    game!("Forager", "Game screen: coins, the bank, health, energy, skill points and how many of each item you carry", r"%LOCALAPPDATA%\Forager\saveData<n>", "Data.cin", [(LocalAppData, r"Forager\saveData*")], ["Data.cin"], 1),
    game!("Foreclosed", "Game screen: upgrade points, level and progress to the next level", r"%USERPROFILE%\AppData\LocalLow\Antab Studio\Foreclosed", r"autosave.sav", [(LocalLow, r"Antab Studio\Foreclosed")], ["autosave.sav"], 1),
    game!("Forgive Me Father", "Game screen: skill points, health, armor and ammo", r"%LOCALAPPDATA%\FMF\Saved\SaveGames", r"<slot>\<slot>_Player.sav", [(LocalAppData, r"FMF\Saved\SaveGames")], ["*_Player.sav"], 2),
    game!("Forspoken", "Decrypted for you (AES, with the save's MD5 worked out again) and opened with its slot, chapter and play time shown; edit values with Value search.", r"Documents\Forspoken\<id> (the folder of your Steam account)", "auto.save, slot01.save …", [(Documents, r"Forspoken\*"), (Documents, "Forspoken")], ["*.save"], 2),
    game!("Fort Solis", "Game screen: the collectibles in the extras menu", r"%LOCALAPPDATA%\Sycamore\Saved\SaveGames", "PlayerProfile.sav", [(LocalAppData, r"Sycamore\Saved\SaveGames")], ["PlayerProfile.sav"], 2),
    game!("Fort Zombie", "Game screen: survivor stats and health, supplies and generators", r"Documents\Fort Zombie Saved Games", r"<name>.sav", [(Documents, "Fort Zombie Saved Games")], ["*.sav"], 1),
    game!("Freedom Force", "Game screen: each hero's experience, character points and power levels", r"<install folder>\Data\SaveGames", r"<name>.dat", [(SteamGame("Freedom Force"), r"Data\SaveGames")], ["*.dat"], 2),
    game!("Freelancer", "Game screen: credits, level, and your standing with 47 factions by name", r"Documents\My Games\Freelancer\Accts\SinglePlayer", "<save name>.fl", [(Documents, r"My Games\Freelancer\Accts\SinglePlayer")], ["*.fl"], 1),
    game!("Freeman: Guerrilla Warfare", "Game screen: credits, renown, level, attributes, skills, weapon points and every soldier", r"%USERPROFILE%\AppData\LocalLow\KK Game Studio\Freeman Guerrilla Warfare\OrdinaryCache\<save>", r"MapAgent.json", [(LocalLow, r"KK Game Studio\Freeman Guerrilla Warfare\OrdinaryCache\*")], ["MapAgent.json"], 2),
    game!("Frontier: Elite II", "Game screen: money, kills, the ship, its fuel and equipment", "The savs folder of GLFrontier", "<save name>", [(UserProfile, r"GLFrontier\savs")], ["*"], 1),
    game!("Frontline Zed", "Game screen: grenades and the area reached", r"%USERPROFILE%\AppData\LocalLow\Volcanic Games\Frontline Zed", "SaveData.sav", [(LocalLow, r"Volcanic Games\Frontline Zed")], ["SaveData.sav"], 1),
    game!("Frostpunk 2", "Game screen: heatstamps, food, coal, oil, materials, prefabs, goods and steam cores in the city and in each colony, and the size of every community", r"%LOCALAPPDATA%\11bitstudios\Frostpunk2\Steam\Saved\SaveGames", "*.sav", [(LocalAppData, r"11bitstudios\Frostpunk2\Steam\Saved\SaveGames"), (LocalAppData, r"11bitstudios\Frostpunk2\*\Saved\SaveGames")], ["*.sav"], 1),
    game!("FTL: Faster Than Light", "Game screens: scrap, fuel, missiles, drone parts and hull, the reactor and the level of every system, the run's difficulty, sector and counters, and each crew member's health, skills and records, from continue.sav; the ships and layouts unlocked, lifetime statistics and crew records, from ae_prof.sav", r"Documents\My Games\FasterThanLight", "continue.sav, ae_prof.sav", [(Documents, r"My Games\FasterThanLight")], ["continue.sav", "ae_prof.sav"], 1),
    game!("Fury Unleashed", "Game screen: hero level, skill points, skill levels and totals", r"%USERPROFILE%\AppData\LocalLow\Awesome Games Studio\Fury Unleashed", r"SaveGame.sav", [(LocalLow, r"Awesome Games Studio\Fury Unleashed")], ["SaveGame.sav"], 1),
    game!("Gabriel Knight: Sins of the Fathers", "Game screen: score and items carried", r"<game folder> (GOG: GOG Games\Gabriel Knight)", "GKSG.<number>", [(ProgramFilesX86, r"GOG Galaxy\Games\Gabriel Knight")], ["GKSG.*"], 1),
    game!("Galaxy on Fire 2", "Game screen: credits, with your level, kills and missions", r"%APPDATA%\Galaxy on Fire 2 Full HD", "GOF2_save_game_<number>", [(AppData, "Galaxy on Fire 2 Full HD")], ["GOF2_save_game_[0-9]*"], 1),
    game!("Game Dev Tycoon", "Game screen: every saved company's cash, fans, research points, staff limit and level. The game keeps its saves in a browser-style database; the company's game and the load menu's copy of cash and fans are changed together", r"%LOCALAPPDATA%\Game Dev Tycoon\Local Storage", "file__0.localstorage", [(LocalAppData, r"Game Dev Tycoon\Local Storage"), (SteamUser("239820"), "remote")], ["file__0.localstorage", "slot_*"], 1),
    game!("Garbage Truck Simulator 2011", "Game screen: money of every profile, and the fuel and damage of your trucks", r"Documents\Garbage Truck Simulator 2011", r"profiles.xml", [(Documents, "Garbage Truck Simulator 2011")], ["profiles.xml"], 1),
    game!("Garden Story (Switch)", "Game screen: amber and leaflets", SWITCH_FOLDER, "switchini.txt (title id 0100B4D012490000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["switchini.txt"], 4),
    game!("Garfield Kart", "Game screen: coins", r"%USERPROFILE%\AppData\LocalLow\Anuman Interactive\Garfield Kart", r"the save file, which has no extension", [(LocalLow, r"Anuman Interactive\Garfield Kart")], ["*"], 1),
    game!("Gas Guzzlers Extreme", "Game screen: money, sponsor level, and the upgrades and damage of every car", r"Documents\Gamepires\GasGuzzlersExtreme\Profiles", r"<name>.profile", [(Documents, r"Gamepires\GasGuzzlersExtreme\Profiles")], ["*.profile"], 1),
    game!("Gas Guzzlers: Combat Carnage", "Game screen: money, sponsor level and the upgrades of every car", r"Documents\Gamepires\GasGuzzlersCombatCarnage\Profiles", r"<name>.profile", [(Documents, r"Gamepires\GasGuzzlersCombatCarnage\Profiles")], ["*.profile"], 1),
    game!("Gas Station Simulator", "Game screen: the player's and the station's money, popularity, fuel, the station's levels, stock and decorations", r"%LOCALAPPDATA%\GSS2\Saved\SaveGames", r"GameSave_N.sav, AutoSaveN.sav", [(LocalAppData, r"GSS2\Saved\SaveGames")], ["GameSave_*.sav", "AutoSave*.sav"], 1),
    game!("Gato Roboto", "Game screen: maximum health and palettes", r"%LOCALAPPDATA%\GatoRoboto_patch_1_1\default", "save<n>.ini", [(LocalAppData, r"GatoRoboto_patch_1_1\default")], ["save?.ini"], 1),
    game!("Gauntlet: Slayer Edition", "Game screen: the gold of all five heroes", r"%APPDATA%\Arrowhead\Gauntlet\saves", r"gauntlet_steam_<account>.sav", [(AppData, r"Arrowhead\Gauntlet")], ["gauntlet_*.sav"], 2),
    game!("Gear.Club Unlimited 2", "Game screen: money, gold, tickets and rewinds", r"%USERPROFILE%\AppData\LocalLow\Eden Games\GCU2", r"savegame.json", [(LocalLow, r"Eden Games\GCU2")], ["savegame.json"], 1),
    game!("Gears 5", "Game screen: the Inconceivable difficulty for the campaign and Horde, and whether the campaign is finished", r"%LOCALAPPDATA%\Packages\Microsoft.HalifaxBaseGame_8wekyb3d8bbwe\SystemAppData\wgs", "geargamesavegame", [(GamePass("Microsoft.HalifaxBaseGame_8wekyb3d8bbwe"), "")], ["*"], 2),
    game!("Gears of War 4", "Game screen: the Inconceivable difficulty for the campaign and Horde", r"%LOCALAPPDATA%\Packages\Microsoft.SpartaUWP_8wekyb3d8bbwe\SystemAppData\wgs", "the settings save", [(GamePass("Microsoft.SpartaUWP_8wekyb3d8bbwe"), "")], ["*"], 2),
    game!("Gears of War: E-Day", "Game screen: which chapters are unlocked in chapter select, with the hardest difficulty finished in each", r"%LOCALAPPDATA%\Microsoft\Gears of War E-Day\Saves", "GearsGlobalCampaign.sav", [(LocalAppData, r"Microsoft\Gears of War E-Day\Saves"), (GamePass("Microsoft.Fairlightbasegame_8wekyb3d8bbwe"), "")], ["GearsGlobalCampaign.sav", "*"], 2),
    game!("Gears Tactics", "Game screen: each soldier's health, accuracy, strength, movement and ability points, and the roster size. The plain Unreal save is edited in place", r"%LOCALAPPDATA%\GearGame\Saved\SaveGames", "geargamesavegame_slot_<n>", [(LocalAppData, r"GearGame\Saved\SaveGames")], ["geargamesavegame_slot_*"], 1),
    game!("Gemini: Heroes Reborn", "Game screen: health, act and chapter", r"%LOCALAPPDATA%\TravelerGame\Saved\SaveGames", "Traveler.sav", [(LocalAppData, r"TravelerGame\Saved\SaveGames")], ["Traveler.sav"], 1),
    game!("Generation Zero", "Game screen: skill points, experience, level and inventory amounts of each character, the crafting resource store and the safehouse storage. Items are named from their game ids", r"Documents\Avalanche Studios\GenerationZero\Saves\<account>", r"savegame", [(Documents, r"Avalanche Studios\GenerationZero\Saves")], ["savegame"], 2),
    game!("Geometry Dash", "Game screen: stars, moons, coins, orbs, diamonds, keys, shards, play counts and unlocked icons. The XOR, base64 and gzip layers are undone and redone on save. Edits are offline only: the online account keeps its own numbers", r"%LOCALAPPDATA%\GeometryDash", "CCGameManager.dat, CCLocalLevels.dat", [(LocalAppData, "GeometryDash")], ["CCGameManager.dat", "CCLocalLevels.dat"], 1),
    game!("German Truck Simulator", "Game screen: money, reputation points, the truck's odometer and fuel, garages and visited cities", r"Documents\German Truck Simulator\save", "game.sii", [(Documents, r"German Truck Simulator\save")], ["game.sii"], 2),
    game!("Gestalt: Steam & Cinder", "Game screen: both heroes' levels, experience, health, energy and core stats, plus playtime, deaths and kills", r"%LOCALAPPDATA%Low\Metamorphosis Games\Gestalt Steam & Cinder", r"save_*.dat", [(LocalLow, r"Metamorphosis Games\Gestalt Steam & Cinder")], ["save_*.dat"], 3),
    game!("Gex 64: Enter the Gecko (N64, emulator saves)", "Game screen: for every save on the Controller Pak the lives and each level's red remotes, hidden and reward silver remotes and the gold remotes, with the totals. The game's 18-letter password is coded again for each changed save", N64_FOLDER, r"<ROM name>.mpk (Controller Pak)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Gex*.mpk", "*Gex*.srm"], 3),
    game!("Ghost Exile", "Game screen: money, level and experience", r"Steam\userdata\<account>\1807080\remote", "ghostexile_player.data", [(SteamUser("1807080"), r"remote")], ["ghostexile_player.data"], 1),
    game!("Ghost Master", "Game screen: gold plasm and hauntings", r"Public Documents\GhostMaster\GhostData\SaveGames", "<player>_<slot>.sav", [(PublicDocuments, r"GhostMaster\GhostData\SaveGames")], ["*_*.sav"], 1),
    game!("Ghost of a Tale", "Game screen: florins, experience, health and stamina", r"Documents\My Games\Ghost of a Tale", r"Save <NNN>.save", [(Documents, r"My Games\Ghost of a Tale")], ["*.save"], 1),
    game!("Ghost of Tsushima Director's Cut", "Game screen: supplies, flowers, Ghost Flowers, bamboo, yew wood, wax wood, iron, steel, gold, linen, leather, silk and predator hides with a Max crafting materials button, and technique points to spend; the legend earned on Tsushima and Iki Island is shown", r"Documents\Ghost of Tsushima DIRECTOR'S CUT\<account id>", r"manual_0000.sav …, auto.sav (backup_NN.sav are the game's own backups)", [(Documents, r"Ghost of Tsushima DIRECTOR'S CUT")], ["manual_*.sav", "auto.sav", "backup_*.sav"], 2),
    game!("Ghostrunner", "Game screen: the best deaths and times of every level and part, abilities, the equipped sword, and swords, artifacts and audio logs to add", r"%LOCALAPPDATA%\Ghostrunner\Saved\SaveGames\<Steam id>", "Ghostrunner.sav", [(LocalAppData, r"Ghostrunner\Saved\SaveGames\*")], ["Ghostrunner.sav"], 1),
    game!("Ghostrunner 2", "Game screen: data, shards, and the best and last deaths and times of every level", r"%LOCALAPPDATA%\Ghostrunner2\Saved\SaveGames", r"Ghostrunner2.sav", [(LocalAppData, r"Ghostrunner2\Saved\SaveGames")], ["Ghostrunner2.sav"], 1),
    game!("Gladiator Guild Manager", "Game screen: gold, wood, iron, stone, mana crystals and loan", r"%USERPROFILE%\AppData\LocalLow\Entertainment Forge\Gladiator Manager", r"Save_v<version>.ggm (not the _Quests and Options files)", [(LocalLow, r"Entertainment Forge\Gladiator Manager")], ["Save_v*.ggm"], 1),
    game!("Gloomhaven", "Game screen: each mercenary's gold, experience, level and perk points, the prosperity, reputation (from -20 to 20) and party gold", r"%USERPROFILE%\AppData\LocalLow\FlamingFowlStudios\Gloomhaven\GloomSaves", "The .dat file named after the campaign", [(LocalLow, r"FlamingFowlStudios\Gloomhaven\GloomSaves\Campaign\*"), (LocalLow, r"FlamingFowlStudios\Gloomhaven\GloomSaves\Guildmaster\*")], ["Campaign_*.dat", "Guildmaster_*.dat"], 1),
    game!("Goat Simulator 3", "Game screen: karma tokens and all the gear your goat can own; the save's encryption is handled", r"%LOCALAPPDATA%\Goat2\Saved\SaveGames", r"PlayerGoatSave.sav", [(LocalAppData, r"Goat2\Saved\SaveGames")], ["PlayerGoatSave.sav"], 1),
    game!("Goat Simulator: Remastered", "Game screen: Payday money, the add-ons and every quest with its progress", r"steamapps\common\GSR\Goatsim_UE4\Saved\SaveGames", "GGFirebaseReplacementPersistentData.sav", [(SteamGame("GSR"), r"Goatsim_UE4\Saved\SaveGames"), (LocalAppData, r"Goatsim_UE4\Saved\SaveGames")], ["GGFirebaseReplacementPersistentData.sav"], 1),
    game!("Goblin Sword (Switch)", "Game screen: gems, crowns and the treasures found", SWITCH_FOLDER, "gs_data (title id 010067C010F88000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["gs_data"], 4),
    game!("God of War (2018)", FULL, r"%USERPROFILE%\Saved Games\God of War\<account>", r"game.sav (all slots)", [(SavedGames, r"God of War\*")], ["*.sav"], 1),
    game!("God of War (PlayStation 2)", "Game screen: red orbs, health, magic and rage, the length of the health and magic bars, Gorgon Eyes and Phoenix Feathers", PS2_FOLDER, r"<game id>GodOfWar/data0.bin … inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("God of War II (PlayStation 2)", "Game screen: red orbs, health and magic, the length of the health and magic bars, Gorgon Eyes and Phoenix Feathers", PS2_FOLDER, r"<game id>GOWII/data00.bin … inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("God of War Ragnarök", FULL, r"%USERPROFILE%\Saved Games\God of War Ragnarök\<account>", r"GOWRSAVE10 …", [(SavedGames, r"God of War Ragnarök\*")], ["GOWRSAVE*"], 1),
    game!("Gods Will Fall", "Game screen: base vigour, speed and throwing damage of every warrior", r"%USERPROFILE%\AppData\LocalLow\Koch Media GmbH\Gods Will Fall\Saves\T-GameState-<id>", "DATA", [(LocalLow, r"Koch Media GmbH\Gods Will Fall\Saves")], ["DATA"], 2),
    game!("Godzilla: Destroy All Monsters Melee Remastered", "Game screen: each monster's level, experience, wins, losses and survival score", r"%LOCALAPPDATA%\GZPro\Saved\SaveGames", "GZProSave.sav", [(LocalAppData, r"GZPro\Saved\SaveGames")], ["GZProSave.sav"], 1),
    game!("Goemon's Great Adventure (N64, emulator saves)", "Game screen: per slot the location, ryo, armour, weapon level, item, the money given to Kenzo and Kensuke, the Chain Pipe and Underwater Device, plus the language and sound options. The CRC of each block is made again on save; Controller Pak saves (.mpk, .srm) and the Japanese .sra both open", N64_FOLDER, r"<ROM name>.mpk (Controller Pak) or .sra", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Goemon*.mpk", "*Goemon*.srm", "*Goemon*.sra"], 3),
    game!("Gold Mining Simulator", "Game screen: cash and gold", r"%USERPROFILE%\AppData\LocalLow\CodeHorizon", r"<save>\CheckpointData.sav", [(LocalLow, "CodeHorizon")], ["CheckpointData.sav"], 4),
    game!("Golden Axe Warrior (Master System, emulator saves)", "Game screen: horns, keys, life, magic, weapons, armor, items and crystals for all three slots", SMS_FOLDER, r"<ROM name>.sav", [(Documents, "ROMs")], ["*Golden Axe Warrior*.ssm", "*Golden Axe Warrior*.sav"], 3),
    game!("Golden Light", "Game screen: gold, golden keys, heart containers, golden amber, royal meat, lobotomizers, Halloween tickets, new game plus, kills and deaths", r"%USERPROFILE%\AppData\LocalLow\MrPink\GoldenLight", r"glSoloSave<number>.spook", [(LocalLow, r"MrPink\GoldenLight")], ["glSoloSave*.spook"], 1),
    game!("Golden Sun (GBA, emulator saves)", GOLDEN_SUN, GBA_FOLDER, r"Golden Sun (USA, Europe).sav … (64 KiB flash)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Golden Sun.sav", "*Golden Sun (*.sav", "*Golden Sun [*.sav"], 3),
    game!("Golden Sun: The Lost Age (GBA, emulator saves)", GOLDEN_SUN, GBA_FOLDER, r"Golden Sun - The Lost Age (USA, Europe).sav … (64 KiB flash)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Lost Age*.sav"], 3),
    game!("GoldenEye 007 (N64, emulator saves)", "Game screen: for each player slot the best time of all twenty missions on every difficulty, all cheats and the control options. The slot's Rare sum is made again on save", N64_FOLDER, r"<ROM name>.eep (2048 bytes)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*GoldenEye*.eep"], 3),
    game!("Good Job! (Switch)", "Game screen: switches that open every floor, level and costume", SWITCH_FOLDER, "SaveFile (title id 0100B0500FE4E000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["SaveFile"], 4),
    game!("Gotham Knights", "Game screen: ability points and experience of all four heroes, and salvage", r"%LOCALAPPDATA%\WB Games\Gotham Knights\Steam\Saved\SaveGames", r"GothamKnights.sav", [(LocalAppData, r"WB Games\Gotham Knights\Steam\Saved\SaveGames")], ["GothamKnights.sav"], 2),
    game!("Gothic", "Game screen: attributes, experience, learning points and items from the world file; the script variables of SAVEDAT.SAV", r"<Steam library>\steamapps\common\Gothic\Saves\savegame<N>", "the world file and SAVEDAT.SAV in the folder of each save", [(SteamGame("Gothic"), r"Saves\*")], ["WORLD.SAV", "OLDMINE.SAV", "FREEMINE.SAV", "ORCGRAVEYARD.SAV", "ORCTEMPEL.SAV", "SAVEDAT.SAV"], 2),
    game!("Gothic 3", "Game screen: gold, level, experience, learning points, life energy, endurance, mana and the six attributes, also for Forsaken Gods", r"Documents\gothic3", r"*.g3savcpdat, *.g3savcpxdat, *.g3savdat", [(Documents, r"gothic3"), (Documents, r"Gothic3ForsakenGods")], ["*.g3savcpdat", "*.g3savcpxdat", "*.g3savdat"], 1),
    game!("Gothic II", "Game screen: attributes, experience, learning points and items from the world file; the script variables of SAVEDAT.SAV", r"<Steam library>\steamapps\common\Gothic II\Saves\savegame<N>", "the world file and SAVEDAT.SAV in the folder of each save", [(SteamGame("Gothic II"), r"Saves\*")], ["NEWWORLD.SAV", "ADDONWORLD.SAV", "OLDWORLD.SAV", "DRAGONISLAND.SAV", "SAVEDAT.SAV"], 2),
    game!("Grain Rot", "Game screen: scraps, gold and artifacts in the stash, the day and the dungeon record", r"%LOCALAPPDATA%\Helden\Saved\SaveGames", r"SaveGame_0_0.sav", [(LocalAppData, r"Helden\Saved\SaveGames")], ["SaveGame_*.sav"], 1),
    game!("Gran Turismo (PlayStation)", "Game screen: credits, days, every licence test medal and the result of every league, special event and spot race. Garage cars: colour and dirtiness can be changed. Tuning parts are not edited yet", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Gran Turismo 2 (PlayStation)", "Game screen: credits and the medal of every licence test", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Grand Theft Auto", "Game screen: the scores and open episodes of every player", "<install folder>", "PLAYER_A.DAT", [(SteamGame("Grand Theft Auto"), "")], ["PLAYER_A.DAT"], 1),
    game!("Grand Theft Auto 2", "Game screen: cash, lives, multiplier, health and ammo", r"<Rockstar Games>\GTA2\player", "plyslot<n>.svg", [(ProgramFilesX86, r"Rockstar Games\GTA2\player"), (SteamGame("Grand Theft Auto 2"), "player")], ["plyslot?.svg"], 1),
    game!("Grand Theft Auto III", "Game screen: money (both copies), health, armor, the weapons held with their ammunition, hidden packages and the main statistics (progress, missions, stunt jumps, days, kills)", r"Documents\GTA3 User Files", r"GTA3sf1.b … GTA3sf8.b", [(Documents, "GTA3 User Files")], ["GTA3sf*.b"], 1),
    game!("Grand Theft Auto III (PlayStation 2)", "Game screen: money, weapons and ammunition, hidden packages and the main statistics", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Grand Theft Auto III - The Definitive Edition", "Game screen: money, hidden packages, the twenty unique stunt jumps, mission rewards such as infinite sprint, the clock and weather, and statistics", r"Documents\Rockstar Games\GTA III Definitive Edition\Profiles\<id>", "GTA3sf1.sav, GTA3sf2.sav …", [(Documents, r"Rockstar Games\GTA III Definitive Edition\Profiles\*")], ["GTA3sf*.sav"], 1),
    game!("Grand Theft Auto IV", "Game screen: money (both copies), health, armor and the ammo of each weapon held, and the main statistics (progress, missions, days, kills, times busted, stunt jumps)", r"Documents\Rockstar Games\GTA IV\Profiles\<id>", r"SGTA400 … SGTA414", [(Documents, r"Rockstar Games\GTA IV\Profiles\*"), (LocalAppData, r"Rockstar Games\GTA IV\savegames\*")], ["SGTA4*"], 1),
    game!("Grand Theft Auto V", "Game screen (story mode, PC): cash, health, armor, special ability, wanted level and skills of all three characters, their weapons with attachments, businesses, collectibles, the 100% checklist, statistics and the clock", r"Documents\Rockstar Games\GTA V\Profiles\<id>", r"SGTA50000 … SGTA50015", [(Documents, r"Rockstar Games\GTA V\Profiles\*")], ["SGTA5*"], 1),
    game!("Grand Theft Auto: Liberty City Stories (PlayStation 2)", "Game screen: money, the clock, hidden packages, mission rewards and the main statistics", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Grand Theft Auto: San Andreas", "Game screen: money (both copies), health and armor, fat, stamina, muscle, respect, driving, flying and weapon skills, weapons and ammunition, story line, days passed and a few options; the checksum is rewritten. The 2005 PC release", r"Documents\GTA San Andreas User Files", r"GTASAsf1.b … GTASAsf8.b", [(Documents, "GTA San Andreas User Files")], ["GTASAsf*.b"], 1),
    game!("Grand Theft Auto: San Andreas - The Definitive Edition", "Game screen: money, health, armor and weapons by slot, body stats, skills, girlfriends, collectibles, territories and statistics, the next mission of 24 story contacts, the clock and weather", r"Documents\Rockstar Games\GTA San Andreas Definitive Edition\Profiles\<id>", "GTASAsf1.sav, GTASAsf2.sav …", [(Documents, r"Rockstar Games\GTA San Andreas Definitive Edition\Profiles\*")], ["GTASAsf*.sav"], 1),
    game!("Grand Theft Auto: Vice City", "Game screen: money (both copies), health, armor, the weapons held with their ammunition, hidden packages and the main statistics (progress, stunt jumps, days, kills)", r"Documents\GTA Vice City User Files", r"GTAVCsf1.b … GTAVCsf8.b", [(Documents, "GTA Vice City User Files")], ["GTAVCsf*.b"], 1),
    game!("Grand Theft Auto: Vice City (PlayStation 2)", "Game screen: money, weapons and ammunition, hidden packages and the main statistics", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Grand Theft Auto: Vice City - The Definitive Edition", "Game screen: money, health, armor and weapons by slot, hidden packages, mission rewards such as infinite sprint, the clock and weather, side jobs and statistics", r"Documents\Rockstar Games\GTA Vice City Definitive Edition\Profiles\<id>", "GTAVCsf1.sav, GTAVCsf2.sav …", [(Documents, r"Rockstar Games\GTA Vice City Definitive Edition\Profiles\*")], ["GTAVCsf*.sav"], 1),
    game!("Grand Theft Auto: Vice City Stories (PlayStation 2)", "Game screen: money, the clock and the main statistics", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Grandia (PlayStation)", "Game screen: gold pieces, each character's level, experience, HP, SP and attributes, magic and weapon levels, equipment, the items in each pack, and every learned skill. Western and Japanese save slots", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Grandia HD Remaster", "Game screen: gold pieces, each character's level, experience, HP, SP and attributes, magic and weapon levels, equipment, the items in each pack, and every learned skill (the PC remaster keeps the PlayStation save block)", r"%APPDATA%\GRANDIA1\Saves\<slot>", "BISLPSP02124GRA-S00 (one file per save, in a numbered folder)", [(AppData, r"GRANDIA1\Saves")], ["BIS*GRA-S*"], 2),
    game!("Grandia II (PlayStation 2)", "Game screen: gold and coins, each party member's level, experience, HP, MP, SP, attributes, equipment and conditions, and the stock of every item, weapon, armor, accessory, mana egg and valuable", PS2_FOLDER, r"<game id>G<slot> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Graveyard Keeper", FULL, r"%USERPROFILE%\AppData\LocalLow\Lazy Bear Games\Graveyard Keeper", "<slot>.dat (and .hh)", [(LocalLow, r"Lazy Bear Games\Graveyard Keeper")], ["*.dat"], 2),
    game!("Gravity Circuit", "Game screen: money, rescue tokens, health and burst", r"%APPDATA%\Gravity Circuit\profile", r"slot<n>.sav", [(AppData, r"Gravity Circuit\profile")], ["slot?.sav"], 1),
    game!("GreedFall", "Game screen: gold, experience, attribute levels and skill points of the hero and each companion, and the stack sizes of the party's and the hero's inventories. The save's gzip blocks are unpacked and packed again with the header and preview kept", r"Documents\GreedFall", "<name>.fsav, quicksave.fsav", [(Documents, "GreedFall")], ["*.fsav"], 1),
    game!("Greedland", "Game screen: money and crystals", r"%LOCALAPPDATA%\Greedland\Saved\SaveGames", "GL-0.sav", [(LocalAppData, r"Greedland\Saved\SaveGames")], ["GL-*.sav"], 2),
    game!("Green Hell", FULL, r"Steam\userdata\<account>\815370\remote", r"SPSlot0.sav …", [(SteamUser("815370"), r"remote")], ["*Slot*.sav"], 1),
    game!("Grim Dawn", "Game screen: money, level, experience, unspent attribute/skill/devotion points, attributes, skill ranks, item stacks and faction reputation; decrypted, then encrypted again with fresh checksums.", r"Documents\My Games\Grim Dawn\save\main\_<name> (Steam Cloud: Steam\userdata\<account>\219990\remote\save\main\_<name>)", r"player.gdc", [(Documents, r"My Games\Grim Dawn\save\main"), (SteamUser("219990"), r"remote\save\main")], ["player.gdc"], 1),
    game!("GRIME", "Game screen: Mass, Ardor, hunt points and Breath", r"%USERPROFILE%\AppData\LocalLow\Clover Bite\GRIME\Save Files", "*.gd", [(LocalLow, r"Clover Bite\GRIME\Save Files")], ["*.gd"], 1),
    game!("Grind Survivors", "Game screen: every currency you own", r"%LOCALAPPDATA%\GrindSurvivors\Saved\SaveGames", "SaveGame.sav", [(LocalAppData, r"GrindSurvivors\Saved\SaveGames")], ["SaveGame.sav"], 2),
    game!("GRIS", "Game screen: the mementos found, and whether the story is finished", r"%USERPROFILE%\AppData\LocalLow\nomada studio\GRIS\<account>", "Persistent.gs", [(LocalLow, r"nomada studio\GRIS")], ["Persistent.gs"], 2),
    game!("Ground Control", "Game screen: the experience of every squad", r"<install folder>\data\games\game<number>\<campaign>", "<mission>.sav", [(SteamGame("Ground Control"), r"data\games")], ["MISSION*.sav", "W_MISSION*.sav"], 3),
    game!("Ground Control: Dark Conspiracy", "Game screen: the experience of every squad", r"<install folder>\data\games\Dark Conspiracy\game<number>\<campaign>", "<mission>.sav", [(SteamGame("Ground Control"), r"data\games\Dark Conspiracy")], ["M?.sav", "M??.sav"], 3),
    game!("Guild of Dungeoneering", "Game screen: glory, and what each hero has done", r"%APPDATA%\dungeoneering\Local Store", r"slot<N>.sav", [(AppData, r"dungeoneering\Local Store")], ["slot?.sav"], 1),
    game!("GuJian", "Game screen: money, items, and the level, experience, HP and MP of every hero", r"<install folder>\SaveData", r"<NN>.SAV", [(SteamGame("GuJian"), r"SaveData")], ["??.SAV"], 1),
    game!("Gun", "Game screen: cash, skills and ammo", r"%LOCALAPPDATA%\Activision\Gun\saves", "<save name>", [(LocalAppData, r"Activision\Gun\saves")], ["*"], 1),
    game!("Gun Metal", "Game screen: missions unlocked and the best time of each mission", r"<Steam library>\steamapps\common\Gun Metal\data\SavedGames", "0, 1, 2 …", [(SteamGame("Gun Metal"), r"data\SavedGames")], ["?"], 1),
    game!("Gunfire Reborn", "Game screen: Soul Essence and the level of each hero you have unlocked", r"Steam\userdata\<account>\1217060\remote", "user_1.dat", [(SteamUser("1217060"), "remote")], ["user_?.dat"], 1),
    game!("Gungrave G.O.R.E", "Game screen: DNA points, the upgrades, skills and outfits you bought, and your records", r"%LOCALAPPDATA%\GunGraveGore\Saved\SaveGames", "AccountDataSlot.sav", [(LocalAppData, r"GunGraveGore\Saved\SaveGames")], ["AccountDataSlot.sav"], 1),
    game!("Hades", "Game screen: all currencies, weapon aspects and their ranks, House Contractor work, keepsakes, relationships, fish and God Mode", r"Documents\Saved Games\Hades", "Profile1.sav … Profile4.sav", [(Documents, r"Saved Games\Hades"), (SavedGames, "Hades"), (GamePass("SupergiantGamesLLC.Hades_q53c1yqmx7pha"), "")], ["Profile*.sav"], 1),
    game!("Hades II", "Game screen: every resource, weapons, aspects, tools, familiars, incantations, Arcana cards, keepsakes, vows and the Grasp limit", r"Saved Games\Hades II", "Profile1.sav …", [(SavedGames, "Hades II"), (Documents, r"Saved Games\Hades II")], ["Profile*.sav"], 1),
    game!("Halcyon 6: Starbase Commander", "Game screen: crew, materials, fuel, dark matter and drones, and the experience and skill points of officers and ships", r"AppData\LocalLow\MASSDMG\Halcyon6LSE", r"*.lua", [(LocalLow, r"MASSDMG\Halcyon6*")], ["mdi_*campaign*.lua"], 3),
    game!("Half-Life / Opposing Force / Blue Shift", HL1, r"<Steam library>\steamapps\common\Half-Life\valve\SAVE (Opposing Force: gearbox\SAVE, Blue Shift: bshift\SAVE)", r"quick.sav, autosave.sav, Half-Life-001.sav …", [(SteamGame("Half-Life"), r"valve\SAVE"), (SteamGame("Half-Life"), r"gearbox\SAVE"), (SteamGame("Half-Life"), r"bshift\SAVE")], ["*.sav"], 1),
    game!("Half-Life 2 / Episode One / Episode Two", HL2_EPISODES, r"<Steam library>\steamapps\common\Half-Life 2\hl2\save (Episode One: episodic\save, Episode Two: ep2\save, Lost Coast: lostcoast\save)", r"quick.sav, autosave.sav, half-life-001.sav …", [(SteamGame("Half-Life 2"), r"hl2\save"), (SteamGame("Half-Life 2"), r"episodic\save"), (SteamGame("Half-Life 2"), r"ep2\save"), (SteamGame("Half-Life 2"), r"lostcoast\save")], ["*.sav"], 1),
    game!("Half-Life: Alyx", HL_ALYX, r"<Steam library>\steamapps\common\Half-Life Alyx\game\hlvr\SAVE\S<slot>", r"quick.sav, autosave.sav, manual saves …", [(SteamGame("Half-Life Alyx"), r"game\hlvr\SAVE\*")], ["*.sav"], 1),
    game!("Half-Life: Source", HL2, r"<Steam library>\steamapps\common\Half-Life 2\hl1\save", r"quick.sav, autosave.sav, half-life-001.sav …", [(SteamGame("Half-Life 2"), r"hl1\save")], ["*.sav"], 1),
    game!("Halo: Combat Evolved", "Game screen: health, shield, ammo and grenades", r"Documents\My Games\Halo\savegames\<profile>", "savegame.bin", [(Documents, r"My Games\Halo\savegames\*")], ["savegame.bin"], 1),
    game!("Hammerwatch", "Game screen: each player's class, money, lives, health, mana and potion, the difficulty and the modifiers", r"<install folder>\saves", r"<name>.hws", [(SteamGame("Hammerwatch"), r"saves")], ["*.hws"], 1),
    game!("Hard Reset Redux", "Game screen: level, experience, skill points, health and shield", r"Documents\Hard Reset Redux\profiles\<profile>", r"save_<id>.bin", [(Documents, r"Hard Reset Redux\profiles"), (Documents, r"Hard Reset\profiles")], ["save_*.bin"], 3),
    game!("Hard to Be a God", "Game screen: money, experience, skill points, health, energy and skills", r"Hard to Be a God\QuickSave", r"<map>.mpak", [(Documents, r"Hard to Be a God")], ["*.mpak"], 3),
    game!("Hard Truck Apocalypse", "Game screen: money, and the condition, fuel and stats of the truck and its guns", r"<install folder>\data\profiles", r"currentmap.xml", [(SteamGame("Hard Truck Apocalypse"), r"data\profiles")], ["currentmap.xml"], 5),
    game!("Harry Potter and the Chamber of Secrets", "Game screen: health, beans, potions and house points", r"Documents\Harry Potter II\Save", "Save0.usa in the folder of each slot", [(Documents, r"Harry Potter II\Save")], ["*/Save*.usa", "Save*.usa"], 1),
    game!("Harry Potter and the Philosopher's Stone", "Game screen: beans and house points", r"Documents\Harry Potter\Save", "Save<number>.usa", [(Documents, r"Harry Potter\Save")], ["*.usa"], 1),
    game!("Harry Potter and the Prisoner of Azkaban", "Game screen: beans and sweets", r"Documents\Harry Potter and the Prisoner of Azkaban\Save", "Save<number>.usa", [(Documents, r"Harry Potter and the Prisoner of Azkaban\Save")], ["*.usa"], 1),
    game!("Harvest Moon: Back to Nature (PlayStation)", "Game screen: money, lumber, fodder and feed, stamina, the experience of every tool, and the items in the rucksack, refrigerator, toolbox and shelf", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Harvester", "Game screen: the things Steve carries", r"<Steam library>\steamapps\common\Harvester", "SAVE.<N>", [(SteamGame("Harvester"), "")], ["SAVE.?", "SAVE.??"], 2),
    game!("HASTE: Broken Worlds", "Game screen: health, energy and resource of the run", r"(open the file with the file browser)", "save.haste", [(LocalLow, r"Landfall\Haste")], ["save.haste"], 1),
    game!("Haven Park", "Game screen: level, experience, skill points, and the energy, fullness and happiness of every visitor", r"%USERPROFILE%\AppData\LocalLow\BubbleStudio\HavenPark", r"game.save", [(LocalLow, r"BubbleStudio\HavenPark")], ["*.save"], 1),
    game!("Headlander", "Game screen: upgrade points and experience", r"%APPDATA%\Doublefine\Headlander", r"progress.sav", [(AppData, r"Doublefine\Headlander")], ["progress.sav"], 2),
    game!("Hearts of Iron IV", FULL, r"Documents\Paradox Interactive\Hearts of Iron IV\save games", "*.hoi4", [(Documents, r"Paradox Interactive\Hearts of Iron IV\save games")], ["*.hoi4"], 1),
    game!("Heavenly Bodies", "Opens with the finished missions, challenges and collectables, the play time and the game's statistics", r"%USERPROFILE%\AppData\LocalLow\2pt Interactive\Heavenly Bodies\savedata\slot<N>", "game.dat, params.dat", [(LocalLow, r"2pt Interactive\Heavenly Bodies\savedata")], ["game.dat", "params.dat"], 2),
    game!("Heavy Metal: F.A.K.K. 2", "Game screen: health and ammo", r"<game folder>\fakk\save", "<level>.sav", [(ProgramFilesX86, r"FAKK2\fakk\save")], ["*fakk*save*.sav"], 1),
    game!("Hell is Other Demons", "Game screen: gems, kills and equipment load", r"Steam\steamapps\common\Hell is other demons\Saves", r"Save0", [(SteamGame("Hell is other demons"), "Saves")], ["Save?"], 1),
    game!("Hell Is Us", "Game screen: Lymbic energy, consumables and shards", r"%LOCALAPPDATA%\HellIsUs\Saved\SaveGames", "HellIsUsSlot1Save1.sav …", [(LocalAppData, r"HellIsUs\Saved\SaveGames")], ["HellIsUsSlot*.sav"], 1),
    game!("Hellblade: Senua's Sacrifice", "Game screen: sword, torch and focus, the trials you have finished and the stones found", r"%LOCALAPPDATA%\HellbladeGame\Saved\SaveGames", "HellbladeSave_0.sav", [(LocalAppData, r"HellbladeGame\Saved\SaveGames")], ["HellbladeSave_*.sav"], 1),
    game!("HELLDIVERS", "Game screen: research samples and the service record", r"%APPDATA%\Arrowhead\Helldivers\saves", r"helldivers_steam_<account>_user.sav", [(AppData, r"Arrowhead\Helldivers")], ["helldivers_*_user.sav"], 2),
    game!("Hellpoint", "Game screen: axions, health, energy, the eight stats, equipment, and items by name with the ones you can add", r"%USERPROFILE%\AppData\LocalLow\Cradle Games\Hellpoint", r"<id>.hp", [(LocalLow, r"Cradle Games\Hellpoint")], ["*.hp"], 1),
    game!("Hellsplit: Arena", "Game screen: money, and the money earned and spent", r"%LOCALAPPDATA%\Hellsplit_Arena\Saved\SaveGames", r"Profile 1.sav", [(LocalAppData, r"Hellsplit_Arena\Saved\SaveGames")], ["Profile *.sav"], 1),
    game!("Heretic II", "Game screen: mana, ammo, weapons and spells", r"C:\Program Files (x86)\Heretic II\base\save", "game.ssv in the folder of each save", [(ProgramFilesX86, r"Heretic II\base\save"), (ProgramFilesX86, r"Raven\Heretic II\base\save")], ["*/game.ssv"], 1),
    game!("Heroes of Annihilated Empires", "Game screen: the hero's gold, level, experience, health, mana and speed for each campaign mission", r"<install folder>\Data\Dialogs", "SinglePlayerData.xml", [(SteamGame("Heroes of Annihilated Empires"), r"Data\Dialogs"), (ProgramFilesX86, r"GOG Galaxy\Games\Heroes of Annihilated Empires\Data\Dialogs")], ["SinglePlayerData.xml"], 1),
    game!("Heroes of Jin Yong: Jinshu Hongyan Lu", "Game screen: silver, the bag, and the party's levels, experience, attributes and martial skills", r"<install folder>\save", r"R1.grp, R2.grp or R3.grp", [(SteamGame("Heroes of Jin Yong"), r"save")], ["R?.grp"], 1),
    game!("Heroes of Might and Magic II", "Game screen: every player's gold and resources, and every hero's experience, attributes, spell points, skill levels, army and artifacts, plus castle garrisons and creatures for hire. For saves made with fheroes2", r"%APPDATA%\fheroes2\files\save", ".sav, .savc (campaign), .savh (hot seat), .savm", [(AppData, r"fheroes2\files\save")], ["*.sav", "*.savc", "*.savh", "*.savm"], 1),
    game!("Heroes of Might and Magic III", "Game screen: every player's gold and resources, and every hero's level, experience, attributes, spell points, movement, army, war machines, skills, spells and backpack, and the garrisons of the towns. Shadow of Death, Armageddon's Blade and Horn of the Abyss 1.8 or newer", r"<Heroes III folder>\Games (Steam: <Program Files (x86)>\Steam\steamapps\common\Heroes of Might and Magic 3 Complete\Games)", r"<name>.GM1 (scenario), .CGM (campaign), .GM2 (hotseat)", [(ProgramFilesX86, r"Steam\steamapps\common\Heroes of Might and Magic 3 Complete\Games"), (ProgramFilesX86, r"GOG Galaxy\Games\HoMM 3 Complete\Games")], ["*.GM1", "*.CGM", "*.GM2"], 1),
    game!("Heroes of Might and Magic: Olden Era", "Game screen: every side's resources, and the movement, mana, experience and armies of side 1's heroes", r"%USERPROFILE%\AppData\LocalLow\Unfrozen\HeroesOldenEra\users\<Steam id>\saves\singleplayer", r"quicksave.saveskirmish", [(LocalLow, r"Unfrozen\HeroesOldenEra\users\*\saves\singleplayer")], ["*.saveskirmish"], 2),
    game!("Heroes of the Three Kingdoms 3", "Game screen: the HP, MP, strength and intelligence of all 429 generals", r"<install folder>\save", r"the numbered saves in the save folder", [(SteamGame("Heroes of the Three Kingdoms 3"), r"save")], ["*.sav"], 1),
    game!("Hexen", "Game screen: mana, weapons and carried items", r"<Steam library>\steamapps\common\Hexen\base\HEXNDATA", "HEX<number>.HXS", [(SteamGame("Hexen"), r"base\HEXNDATA")], ["*.hxs"], 1),
    game!("Hexen II", "Game screen: health, mana and artifacts", r"<Steam library>\steamapps\common\Hexen 2\data1", "<map>.gip in the folder of each save", [(SteamGame("Hexen 2"), r"data1")], ["*/*.gip"], 1),
    game!("High on Life", "Game screen: pesos and Warp Crystals. The other items and the story flags are in the Tree", r"%LOCALAPPDATA%\Oregon\Saved\SaveGames", "Slot<n>.sav, Profile.sav", [(LocalAppData, r"Oregon\Saved\SaveGames")], ["Slot*.sav"], 1),
    game!("Hitman: Blood Money", "Game screen: the money kept in each of the four save slots of a profile (a plain binary file, changed in place)", r"<the game's folder>\Profiles\<profile>", r"Profile.pro", [(ProgramFilesX86, r"Steam\steamapps\common\Hitman Blood Money\Profiles\*"), (Documents, r"Hitman Blood Money\Profiles\*")], ["Profile.pro"], 1),
    game!("Hoa", "Game screen: butterflies collected", r"%USERPROFILE%\AppData\LocalLow\<company>\Hoa", "PlayerProgress_BossId<N>.dat", [(LocalLow, r"*\Hoa")], ["PlayerProgress_BossId*.dat"], 2),
    game!("Hogwarts Legacy", FULL, r"%LOCALAPPDATA%\Hogwarts Legacy\Saved\SaveGames\<account>", r"HL-00-00.sav … (needs the downloaded app, not the browser version)", [(LocalAppData, r"Hogwarts Legacy\Saved\SaveGames\*")], ["HL-*.sav"], 1),
    game!("Hollow Knight", "Game screen: geo, masks, notches, Pale Ore, every charm and ability, spells, maps and pins, the Hunter's Journal, stag stations and the Hall of Gods", r"%USERPROFILE%\AppData\LocalLow\Team Cherry\Hollow Knight", "user1.dat … user4.dat", [(LocalLow, r"Team Cherry\Hollow Knight")], ["user?.dat"], 1),
    game!("Hollow Knight: Silksong", "Game screen: rosaries, shell shards, masks, silk, needle, abilities, crests, every tool and silk skill, items, maps, stations and the Hunter's Journal. Has a Max crafting materials button", r"%USERPROFILE%\AppData\LocalLow\Team Cherry\Hollow Knight Silksong\<Steam id>", "user1.dat … user4.dat", [(LocalLow, r"Team Cherry\Hollow Knight Silksong")], ["user?.dat"], 2),
    game!("HoloCure - Save the Fans!", "Game screen: HoloCoins, every upgrade level, each idol's G rank, fandom tears, and the stages, weapons, items and outfits you have unlocked", r"%LOCALAPPDATA%\HoloCure", "save_n.dat", [(LocalAppData, r"HoloCure")], ["save_*.dat"], 1),
    game!("Home Behind 2", "Game screen: money, supplies, oil, building materials, reputation and every hero", r"<install folder>\HomeBehind2_Data\Save", r"ReSave.dat", [(SteamGame("Home Behind 2"), r"HomeBehind2_Data\Save")], ["ReSave.dat"], 1),
    game!("Homeworld: Deserts of Kharak", "Game screen: the construction and resource units of a mission or of the fleet carried into it", r"Steam\steamapps\common\Deserts of Kharak\Win64\out\cloud", r"<name>.sbsave or M<number>.sbfleet", [(SteamGame("Deserts of Kharak"), r"Win64\out"), (SteamGame("Deserts of Kharak"), r"Win32\out")], ["*.sbsave", "*.sbfleet"], 2),
    game!("Hoop Land", "Game screen: the coins of every team", "the game's own folder", "<league>.json", [(SteamGame("Hoop Land"), "")], ["*.json"], 1),
    game!("Hordes of Hunger", "Game screen: the currency you spend between runs", r"%LOCALAPPDATA%\Excarnate\Saved\SaveGames", "SAVE_….sav", [(LocalAppData, r"Excarnate\Saved\SaveGames")], ["SAVE_*.sav"], 2),
    game!("Horizon Chase 2", "Game screen: credits, blue coins, and the level, skill points and experience of every car", r"%LOCALAPPDATA%\HorizonChase2\Saved\SaveGames", r"PlayerSaveData_0.sav", [(LocalAppData, r"HorizonChase2\Saved\SaveGames")], ["PlayerSaveData_?.sav"], 1),
    game!("Horizon Chase Turbo", "Game screen: campaign tokens and race counts", r"(an Aquiris folder under LocalLow is searched; otherwise open the file with the file browser)", r"1000_userprofile!<number>!.sav", [(LocalLow, r"Aquiris Game Studio")], ["*userprofile*.sav"], 4),
    game!("Horizon Forbidden West", "Game screen: metal shards, skill points and every named resource (with a Max crafting materials button), with level and experience shown", r"Documents\Horizon Forbidden West Complete Edition\<Steam ID>", "autosave1.dat, manualsave0.dat, quicksave0.dat ... (the profile file next to them is not a save)", [(Documents, r"Horizon Forbidden West Complete Edition\*")], ["*save*.dat"], 1),
    game!("Horizon Zero Dawn", "Game screen: metal shards, skill points and every named resource, with level and experience shown. Has a Max crafting materials button", r"Documents\Horizon Zero Dawn\Saved Game\<slot>", "checkpoint.dat (slotinfo.ini next to it is the menu text)", [(Documents, r"Horizon Zero Dawn\Saved Game\*")], ["checkpoint.dat"], 1),
    game!("Hot Wheels Bash Arena", "Game screen: points, and which cars and arenas are open", r"<install folder>\core\profiles\profile<n>", r"tournament.cfg", [(SteamGame("Hot Wheels Bash Arena"), r"core\profiles")], ["tournament.cfg"], 2),
    game!("Hot Wheels Unleashed", "Game screen: coins, gears and blind boxes", r"%LOCALAPPDATA%\hotwheels\Saved\SaveGames", r"PlayerProfile.sav", [(LocalAppData, r"hotwheels\Saved\SaveGames")], ["PlayerProfile.sav"], 1),
    game!("Hot Wheels Unleashed 2: Turbocharged", "Game screen: coins, upgrade kits, skill points, spin tokens and totals", r"%LOCALAPPDATA%\hotwheels2\Saved\SaveGames", "PlayerProfile.sav", [(LocalAppData, r"hotwheels2\Saved\SaveGames"), (LocalAppData, r"hotwheels2\Saved\SaveGames\*")], ["PlayerProfile.sav"], 1),
    game!("Hotel Transylvania 3: Monsters Overboard", "Game screen: impas, nights played, wolf pups, compass pieces and defeated bosses", r"%USERPROFILE%\AppData\LocalLow\Outright Games Ltd\Hotel Transylvania 3", r"SaveData<number>.save", [(LocalLow, r"Outright Games Ltd\Hotel Transylvania 3")], ["SaveData*.save"], 1),
    game!("Hotline Miami", "Game screen: overall score, masks, levels and weapons unlocked, the hidden puzzle's letters, and each level's rank and high score; the save's file bundle is kept as it was apart from the values you change", r"Documents\My Games\HotlineMiami", "SaveData.sav", [(Documents, r"My Games\HotlineMiami")], ["SaveData.sav"], 1),
    game!("Hotline Miami 2", "Game screen: the scenes you can play, on normal and on hard, and your high scores", r"Documents\My Games\HotlineMiami2", r"savedata.vfs", [(Documents, r"My Games\HotlineMiami2")], ["savedata.vfs"], 1),
    game!("House Flipper", "Game screen: money (both copies kept equal), the perks and unused points of each skill and statistics. Plain JSON", r"%USERPROFILE%\AppData\LocalLow\Empyrean\House Flipper Game\Profiles\Profile N", r"PlayerProgress.dat", [(LocalLow, r"Empyrean\House Flipper Game\Profiles")], ["PlayerProgress.dat"], 2),
    game!("House Flipper 2", "Game screen: money and statistics", r"%USERPROFILE%\AppData\LocalLow\Frozen District\House Flipper 2", "profile.json", [(LocalLow, r"Frozen District\House Flipper 2")], ["profile.json"], 3),
    game!("How They Built the Pyramids", "Game screen: team coins, and the coins, tools and experience of every player", r"%USERPROFILE%\AppData\LocalLow\PattezGames\How They Built the Pyramids\Saves\Worlds", r"w1.json", [(LocalLow, r"PattezGames\How They Built the Pyramids\Saves\Worlds")], ["w?.json"], 1),
    game!("How to Fish", "Game screen: money, islands, the boat and its radar, and each player's health and hunger", r"%USERPROFILE%\AppData\LocalLow\Dazed Games\How to Fish\Saves", "<name>.txt", [(LocalLow, r"Dazed Games\How to Fish\Saves")], ["*.txt"], 1),
    game!("Hungry Shark World (Switch)", "Game screen: coins earned, open maps and the level of every shark", SWITCH_FOLDER, "HSWSaveData (title id 0100E1A00AF40000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["HSWSaveData"], 4),
    game!("Hunting Simulator 2", "Game screen: credits, shots fired, animals spotted, tracks inspected and time played", r"%LOCALAPPDATA%\Hunter2\Saved\SaveGames", "HSSave.sav", [(LocalAppData, r"Hunter2\Saved\SaveGames")], ["HSSave*.sav"], 1),
    game!("Hunting Unlimited 2011", "Game screen: points", "the game's own folder", "<name>.sdb", [(Documents, "HU2011"), (SteamGame("Hunting Unlimited 2011"), "")], ["*.sdb"], 3),
    game!("Hydroneer", "Game screen: the worth of the piles of coins lying in the world, and the fuel and dirt of your vehicles", r"%LOCALAPPDATA%\Mining\Saved\SaveGames", "HydroSave<N>.sav", [(LocalAppData, r"Mining\Saved\SaveGames")], ["HydroSave*.sav"], 2),
    game!("Hyper Light Drifter", "Game screen: gearbits, keys, medkits, grenades and health, the guns you own, hold and have upgraded, every cloak, sword and companion, the skills from the shops, and the modules, monoliths and warp points of each area", r"%LOCALAPPDATA%\HyperLightDrifter", r"HyperLight_RecordOfTheDrifter_0.sav (and _1, _2, _3)", [(LocalAppData, "HyperLightDrifter")], ["HyperLight_RecordOfTheDrifter_*.sav"], 1),
    game!("Hyperdimension Neptunia Re;Birth1", "Game screen: credits, and each party member's level, experience, HP and SP. The MD5 in the .savslot beside the save is kept in step", r"%USERPROFILE%\Documents\Neptunia ReBirth1", "data<NNNN>.sav (with data<NNNN>.savslot)", [(Documents, r"Neptunia ReBirth1"), (Documents, r"My Games\Idea Factory International, Inc\Hyperdimension Neptunia Re;Birth1")], ["data????.sav"], 1),
    game!("Hyperdimension Neptunia Re;Birth2", "Game screen: credits, and each character's level, experience, HP and SP", r"Steam\userdata\<your id>\351710\remote", r"data<NNNN>.sav (with data<NNNN>.savslot)", [(SteamUser("351710"), "remote")], ["data????.sav"], 1),
    game!("Hyperdimension Neptunia Re;Birth3", "Game screen: credits, and each character's level, experience, HP and SP", r"Steam\userdata\<your id>\353270\remote", r"data<NNNN>.sav (with data<NNNN>.savslot)", [(SteamUser("353270"), "remote")], ["data????.sav"], 1),
    game!("I Have No Mouth, and I Must Scream", "Game screen: spiritual barometer of each survivor, from ScummVM saves", r"%APPDATA%\ScummVM\Saved games", "ihnm.s<NN>", [(AppData, r"ScummVM\Saved games")], ["ihnm.s*"], 1),
    game!("I.G.I.-2: Covert Strike", "Game screen: the mission reached on each difficulty", r"<install folder>\pc", "config.qvm", [(SteamGame("IGI 2 - Covert Strike"), "pc"), (ProgramFilesX86, r"Codemasters\IGI 2 - Covert Strike\pc")], ["config.qvm"], 1),
    game!("ICARUS", "Game screens: each character's experience, experience debt and dead or abandoned flags (Characters.json), and the account's credits, exotics, refund tokens and licences (Profile.json). The game is online first: edit only offline or solo saves", r"%LOCALAPPDATA%\Icarus\Saved\PlayerData\<Steam id>", "Characters.json", [(LocalAppData, r"Icarus\Saved\PlayerData\*")], ["Characters.json"], 1),
    game!("ICARUS (account)", "Game screens: each character's experience, experience debt and dead or abandoned flags (Characters.json), and the account's credits, exotics, refund tokens and licences (Profile.json). The game is online first: edit only offline or solo saves", r"%LOCALAPPDATA%\Icarus\Saved\PlayerData\<Steam id>", "Profile.json", [(LocalAppData, r"Icarus\Saved\PlayerData\*")], ["Profile.json"], 1),
    game!("Icewind Dale (2000)", IE_IWD, r"<Icewind Dale>\mpsave\<nnnnnnnnn-Name>", "ICEWIND.gam", [(ProgramFilesX86, r"Black Isle\Icewind Dale\mpsave")], ["*.gam"], 1),
    game!("Icewind Dale II", "Game screen: party gold, reputation, and each character's experience, hit points, abilities and skills", r"<install folder>\mpsave\<save name>", "ICEWIND2.GAM", [(SteamGame("Icewind Dale 2"), "mpsave"), (ProgramFilesX86, r"GOG Galaxy\Games\Icewind Dale 2\mpsave")], ["icewind2.gam"], 2),
    game!("Icewind Dale: Enhanced Edition", IE_IWD, r"Documents\Icewind Dale - Enhanced Edition\save\<nnnnnnnnn-Name>", r"ICEWIND.gam", [(Documents, r"Icewind Dale - Enhanced Edition\save"), (Documents, r"Icewind Dale - Enhanced Edition\mpsave")], ["*.gam"], 2),
    game!("Idle Slayer", "Opens as JSON, every value by name. The save's XOR encryption is removed and put back on save", r"%USERPROFILE%\AppData\LocalLow\Pablo Leban\Idle Slayer", "savedata.sav", [(LocalLow, r"Pablo Leban\Idle Slayer")], ["*.sav"], 1),
    game!("Ikenfell", "Game screen: money and the party's levels and experience", "the game's own folder", "save1 to save3", [(SteamGame("Ikenfell"), "")], ["save[1-3]"], 1),
    game!("Immortal: Unchained", "Game screen: Bits, attributes, and the count of each item you carry", r"Steam\userdata\<account>\369440\remote", r"save_data_<N>", [(SteamUser("369440"), r"remote")], ["save_data_*"], 1),
    game!("Imperator: Rome", PDX_IMPERATOR, r"Documents\Paradox Interactive\Imperator\save games", "*.rome", [(Documents, r"Paradox Interactive\Imperator\save games")], ["*.rome"], 1),
    game!("Imperialism II", "Game screen: money, every good in the warehouse and the money of the other great powers", r"<install folder> (GOG: GOG Games\Imperialism 2)", "slot<n>.imp", [(SteamGame("Imperialism 2"), r""), (ProgramFilesX86, r"GOG Galaxy\Games\Imperialism 2")], ["*.imp"], 1),
    game!("In Sound Mind", "Game screen: health, the pills taken, and ammo for every weapon", r"%USERPROFILE%\AppData\LocalLow\We Create Stuff\In Sound Mind", "AutoSave*.ism", [(LocalLow, r"We Create Stuff\In Sound Mind")], ["AutoSave*.ism"], 1),
    game!("INDIKA", "Game screen: points and level at each chapter you can load", r"%LOCALAPPDATA%\Indika\Saved\SaveGames", "Save_Walkthrought_C.sav", [(LocalAppData, r"Indika\Saved\SaveGames")], ["Save_Walkthrought_C.sav"], 1),
    game!("INDUSTRIA", "Game screen: health, stamina, health vials and ammunition", r"%LOCALAPPDATA%\Industria\Saved\SaveGames", "Save_Slot01.sav …", [(LocalAppData, r"Industria\Saved\SaveGames")], ["Save_Slot*.sav"], 1),
    game!("Infernax", "Game screen: money, experience, power, life and magic levels, lives, keys and morality of each save slot", r"%USERPROFILE%\AppData\LocalLow\Berzerk Studio\Infernax", r"infernax.666", [(LocalLow, r"Berzerk Studio\Infernax")], ["infernax.666"], 1),
    game!("Inherit the Earth: Quest for the Orb", "Game screen: items Rif carries in all seven saves", r"%APPDATA%\Wyrmkeep\Inherit the Earth Data", "ITE.SAV", [(AppData, r"Wyrmkeep\Inherit the Earth Data")], ["ITE.SAV"], 1),
    game!("Inscryption", "Game screen: the decks of acts 1, 2 and 3 and of Kaycee's Mod, with every card picked by name; power, health and sigils added to a card; items, currency and lives; and the act 2 card collection", r"%USERPROFILE%\AppData\LocalLow\Daniel Mullins Games\Inscryption", r"SaveFile.gwsave", [(LocalLow, r"Daniel Mullins Games\Inscryption")], ["SaveFile.gwsave"], 1),
    game!("Internet Cafe Simulator 2", "Game screen: money, tip box, cash registers, café rating, ability points, abilities, needs and coins", r"%USERPROFILE%\AppData\LocalLow\<developer>\ICS2", r"save-data.save", [(LocalLow, r"*\ICS2")], ["save-data.save"], 1),
    game!("Into the Breach", "Game screen: the squads and pilots you have and the totals the game keeps; in a run's save, the Power Grid, Reputation, Reactor Cores, difficulty, your pilots' levels and skills, and the weapons in storage", r"Documents\My Games\Into the Breach\profile_<name>", "profile.lua, saveData.lua", [(Documents, r"My Games\Into the Breach")], ["profile.lua", "saveData.lua"], 2),
    game!("Intravenous", "Game screen: health, saves left, damage, enemy sight, noise and other difficulty settings, and statistics", r"%APPDATA%\intravenous\savegames", r"<level>.gds", [(AppData, r"intravenous\savegames"), (AppData, r"LOVE\intravenous\savegames")], ["*.gds"], 1),
    game!("Invincible VS", "Game screen: account level and the level and experience of each fighter", r"%LOCALAPPDATA%\TagFighter\Saved\SaveGames", "<id>_Slot0.sav", [(LocalAppData, r"TagFighter\Saved\SaveGames")], ["*_Slot0.sav"], 1),
    game!("Invisible, Inc.", "Game screen: experience, games played, campaigns and story wins in the profile savegame.lua, and each save slot's credits, day, hours used, rewinds left, difficulty settings and agent skills", r"Documents\Klei\InvisibleInc (Steam Cloud copy: Steam\userdata\<account>\243970\remote)", "savegame.lua", [(Documents, r"Klei\InvisibleInc"), (SteamUser("243970"), "remote")], ["savegame.lua"], 1),
    game!("Invokyr", "Game screen: the score in your bank", "the game's own folder", "<name>.sav", [(SteamGame("Invokyr"), "")], ["*.sav"], 1),
    game!("Iratus: Lord of the Dead", "Game screen: level, experience, mana, diggers' souls, the experience, points and health of every minion, and the quality of body parts", r"%USERPROFILE%\AppData\LocalLow\Unfrozen\Iratus", "PlayerSave.svf", [(LocalLow, r"Unfrozen\Iratus\*")], ["PlayerSave.svf"], 1),
    game!("Iron Marines", "Game screen: tech points and credits", "Windows: the registry; Linux: ~/.config/unity3d", "Ironhide - Iron Marines.reg (exported for you)", [(UnityPrefs, "")], ["*Iron Marines*.reg"], 1),
    game!("It Takes Two", "Game screen: the high scores and wins of the minigames", r"%LOCALAPPDATA%\ItTakesTwo", "SaveData.Nuts", [(LocalAppData, "ItTakesTwo")], ["SaveData.Nuts"], 2),
    game!("Itorah", "Game screen: money, life, stamina and heals", r"%USERPROFILE%\AppData\LocalLow\Grimbart Tales\Itorah\Itorah\gamestates", "slot1.sav", [(LocalLow, r"Grimbart Tales\Itorah\Itorah\gamestates")], ["slot*.sav"], 1),
    game!("Ittle Dew 2", "Game screen: health and the level of every item, with shards and lockpicks shown", r"<Steam library>\steamapps\common\Ittle Dew 2 (the Saves folder inside it)", "file_<number>.id2", [(SteamGame("Ittle Dew 2"), "")], ["Saves/file_*.id2", "*/Saves/file_*.id2", "*/*/Saves/file_*.id2"], 1),
    game!("Jade Empire: Special Edition", "Game screen: silver, level, experience, attributes, conversation skills, alignment, health, chi and focus, appearance and follower levels; fighting styles, gems and carried items are shown by name", r"<Steam library>\steamapps\common\Jade Empire\save\<save name>", "save.sac", [(SteamGame("Jade Empire"), "save")], ["save.sac"], 2),
    game!("Jagged Alliance", "Game screen: money, and the health, attributes, skills, level and wage of every mercenary, plus the people in the sector you are in", r"<install folder>", r"DAY.SAV, QUICK.SAV or <name>.SAV", [(SteamGame("Jagged Alliance Gold"), r"")], ["*.sav"], 2),
    game!("Jagged Alliance 2", "Game screen: the money in your account", r"C:\GOG Games\Jagged Alliance 2\SavedGames", "SaveGame<number>.sav", [(SteamGame("ja2_wildfire"), r"SavedGames"), (ProgramFilesX86, r"GOG Galaxy\Games\Jagged Alliance 2\SavedGames")], ["*.sav"], 1),
    game!("Jagged Alliance: Back in Action", "Game screen: money, and the level, experience, attributes and skills of your team and of every other mercenary", r"C:\Users\Public\Documents\Jagged Alliance - Back in Action", r"savegame<NNNN>.dat", [(PublicDocuments, r"Jagged Alliance - Back in Action")], ["savegame????.dat"], 1),
    game!("Jagged Alliance: Crossfire", "Game screen: money, and the level, experience, attributes and skills of your team and of every other mercenary", r"C:\Users\Public\Documents\Jagged Alliance - Crossfire", r"savegame<NNNN>.dat", [(PublicDocuments, r"Jagged Alliance - Crossfire")], ["savegame????.dat"], 1),
    game!("James Bond 007: Agent Under Fire (GameCube and PlayStation 2)", "Game screen: current mission, the high score and medal of every mission, and the gold and platinum rewards of each save slot", GC_FOLDER, r"<game>.gci, or the save folder on a PlayStation 2 card", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC"), (Documents, r"PCSX2\memcards")], ["*GW7*.gci", "*Agent Under Fire*.gci", "*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps"], 3),
    game!("Jaws Unleashed", "Game screen: points", "the game's own folder", "PROFILE<number>.sav", [(Documents, "Jaws Unleashed"), (ProgramFilesX86, r"Majesco\Jaws Unleashed")], ["PROFILE*.sav"], 3),
    game!("JDM: Japanese Drift Master", "Game screen: money, reputation and your driving records", r"%LOCALAPPDATA%\JDM\Saved\SaveGames", "JDMSlot_S_b_ and a number", [(LocalAppData, r"JDM\Saved\SaveGames")], ["JDMSlot_*.sav"], 1),
    game!("Jet Kave Adventure", "Game screen: money, slingshot ammo and every upgrade level", r"%USERPROFILE%\AppData\LocalLow\7Levels\Jet Kave Adventure\<id>", r"SaveData1", [(LocalLow, r"7Levels\Jet Kave Adventure\*")], ["SaveData", "SaveData?"], 1),
    game!("Jitsu Squad", "Game screen: level, health and SP level, scrolls, lives and score of every character", r"%LOCALAPPDATA%\Jitsu_Squad", r"save.dat", [(LocalAppData, "Jitsu_Squad")], ["save.dat"], 1),
    game!("John Deere: American Farmer", "Game screen: money and loan", r"<install folder>\Data\Games", r"<save name>.xml", [(SteamGame("John Deere American Farmer Deluxe"), r"Data\Games")], ["*.xml"], 1),
    game!("John Deere: Drive Green", "Game screen: coins and unlocked vehicles", r"<install folder>\Drive Green\Profile<nn>", r"Profile<nn>.sav", [(SteamGame("John Deere Drive Green"), "Drive Green")], ["Profile*.sav"], 2),
    game!("John Wick Hex (Switch)", "Game screen: coins, health, focus and ammunition", SWITCH_FOLDER, "metagame.sav (title id 01007090104EC000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["metagame.sav"], 4),
    game!("Journey", "Game screen: robe, scarf length, symbols found and journeys completed", r"%LOCALAPPDATA%\Annapurna Interactive\Journey\Steam", "SAVE.BIN", [(LocalAppData, r"Annapurna Interactive\Journey\Steam"), (LocalAppData, r"Annapurna Interactive\Journey"), (SteamUser("638230"), "remote"), (Documents, "Journey")], ["save.bin"], 1),
    game!("Journey to the Center of the Earth", "Game screen: everything Ariane has found and carries, and solved puzzles", r"<install folder>\save", "0000.jpeg …", [(SteamGame("Journey to the Center of the Earth"), "save")], ["00??.jpeg"], 1),
    game!("Journey to the Savage Planet", "Game screen: the stash resources (carbon, silicon, aluminium, alien alloy), the bag's items and the completion percentage", r"%LOCALAPPDATA%\Towers\Saved\SaveGames\<id>", r"PlayerSave_N.sav (with dated backups)", [(LocalAppData, r"Towers\Saved\SaveGames\*")], ["PlayerSave_*.sav"], 1),
    game!("Judgment", "Game screen: Yagami's money and HP; decrypted with the game's key and the checksum kept right, every other value in the Tree", r"%APPDATA%\Sega\Judgment\Steam\<Steam id>", r"data.sav", [(AppData, r"Sega\Judgment\Steam\*")], ["*.sav"], 2),
    game!("Junkster", "Game screen: cogs, deaths and time trials of each level", r"AppData\Local\junkTest\Saved\SaveGames", "Data", [(LocalAppData, r"junkTest\Saved\SaveGames")], ["data*"], 2),
    game!("Jurassic World Evolution", "Game screen: the money a career keeps for each island, with the file's checksum written again; the career, island and play time are shown", r"%USERPROFILE%\Saved Games\Frontier Developments\Jurassic World Evolution\<id>\Saves", "<name>.career, <name>.sandbox", [(SavedGames, r"Frontier Developments\Jurassic World Evolution\*\Saves")], ["*.career", "*.sandbox"], 2),
    game!("Jurassic World Evolution 2", "Game screen: the money of every park you have opened and how much of each species' genome is known; rating, guests, appeal and profit are shown. The file's checksum is written again", r"%USERPROFILE%\Saved Games\Frontier Developments\Jurassic World Evolution 2\<id>\Saves", "<name>.career, <name>.sandbox", [(SavedGames, r"Frontier Developments\Jurassic World Evolution 2\*\Saves")], ["*.career", "*.sandbox"], 2),
    game!("Just Cause 2", "Game screen: money, chaos points, and the weapon, armor and vehicle parts; each value is written in both places the save keeps it", r"Steam\userdata\<account>\8190\remote", "justcause2saveNN.sav (NN is the slot)", [(SteamUser("8190"), "remote")], ["justcause2save*.sav"], 1),
    game!("Just Die Already", "Game screen: the tickets you hold", r"%LOCALAPPDATA%\JDGame\Saved\SaveGames", r"DMSaveGameData_0.sav", [(LocalAppData, r"JDGame\Saved\SaveGames")], ["DMSaveGameData_?.sav"], 1),
    game!("Kagero: Deception II (PlayStation)", "Game screen (USA and Europe saves): the Ark you hold and the total earned, clear count, slain enemies, endings seen, every trap unlocked and how often each was used, and the options; the save's check bytes are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("KaM Remake", "Game screen: the open missions of both campaigns", r"<install folder>\Saves", "Campaigns.dat", [(SteamGame("KaM Remake"), "Saves")], ["Campaigns.dat"], 1),
    game!("Kao the Kangaroo", "Game screen: diamonds", r"%LOCALAPPDATA%\KaoDRMFree\Saved\SaveGames", r"Kao_Save.sav", [(LocalAppData, r"Kao*\Saved\SaveGames")], ["Kao_Save*.sav"], 1),
    game!("Kaze and the Wild Masks", "Game screen: levels", r"<Steam folder>\userdata\<id>\829280\remote", "savefile.kaz", [(SteamUser("829280"), "remote")], ["savefile.kaz"], 1),
    game!("Kena: Bridge of Spirits", "Game screen: crystals, Rot, health upgrades, abilities and hats", r"%LOCALAPPDATA%\Kena\Saved\SaveGames", "SaveSlot1.sav, Autosave.sav …", [(LocalAppData, r"Kena\Saved\SaveGames")], ["SaveSlot*.sav", "Autosave*.sav"], 1),
    game!("Kenshi", KENSHI, r"%LOCALAPPDATA%\kenshi\save\<save name>", r"quick.save (the faction), platoon\Nameless_0.platoon (your squad, named after your faction)", [(LocalAppData, r"kenshi\save"), (SteamGame("Kenshi"), r"save")], ["quick.save", "Nameless_*.platoon"], 3),
    game!("Kerbal Space Program", FULL, r"<game folder>\saves\<save name> (Steam: steamapps\common\Kerbal Space Program\saves)", "persistent.sfs (and the quicksaves beside it)", [(SteamGame("Kerbal Space Program"), r"saves\*")], ["*.sfs"], 2),
    game!("Kid Icarus: Uprising (3DS, decrypted saves)", "Game screen: hearts, hearts offered to Palutena and Viridi, and the play statistics", r"The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", "0x.sav (66,296 bytes)", [(AppData, r"Citra\sdmc")], ["0x.sav"], 4),
    game!("Killing Time: Resurrected", "Game screen: health and ammunition", r"%USERPROFILE%\Saved Games\Nightdive Studios\KillingTime EX\saves", r"ktsav<nn>\<n>.json.gz", [(SavedGames, r"Nightdive Studios\KillingTime EX\saves")], ["*.json.gz"], 2),
    game!("King Arthur: Knight's Tale", "Game screen: gold, relic dust, soul, spire shards, morality and faith, Camelot's buildings, and every hero's level, experience, skill points and loyalty", r"%USERPROFILE%\Documents\NeocoreGames\KA_KT\Users\<Steam id>\Save", r"*.sav, QuickSave.sav, Autosave*.sav", [(Documents, r"NeocoreGames\KA_KT\Users")], ["*.sav"], 3),
    game!("King of Seas", "Game screen: gold, supplies, hull, crew and sails, level, experience, talent points, the bank and the save slots. The slot you play keeps its own copy: give it the same values", r"%LOCALAPPDATA%\3DClouds\KOS\Saved\SaveGames", "GameProgression.sav", [(LocalAppData, r"3DClouds\KOS\Saved\SaveGames")], ["GameProgression.sav"], 1),
    game!("King's Bounty II", "Game screen: gold, mana, talent points, scrolls, gear and the units in reserve, with the army in the field shown", r"%LOCALAPPDATA%\KingsBounty2\Saved\SaveGames", "SaveSlot_0.sav, AutosaveSlot_0.sav, QuicksaveSlot.sav", [(LocalAppData, r"KingsBounty2\Saved\SaveGames")], ["SaveSlot_*.sav", "AutosaveSlot_*.sav", "QuicksaveSlot*.sav"], 1),
    game!("King's Quest", "Game screen: score and everything King Graham carries", r"<install folder>", "KQ1SG.1 …", [(ProgramFilesX86, r"GOG Galaxy\Games\King's Quest 1+2+3")], ["KQ1SG.?", "KQ1SG.??"], 1),
    game!("King's Quest II: Romancing the Throne", "Game screen: score and everything King Graham carries", r"<install folder>", "KQ2SG.1 …", [(ProgramFilesX86, r"GOG Galaxy\Games\King's Quest 1+2+3")], ["KQ2SG.?", "KQ2SG.??"], 1),
    game!("King's Quest IV: The Perils of Rosella", "Game screen: score and everything Rosella carries", r"<install folder>", "KQ4SG.000 …", [(ProgramFilesX86, r"GOG Galaxy\Games\King's Quest 4+5+6")], ["KQ4SG.0??"], 1),
    game!("Kingdom Come: Deliverance", "Game screen: Henry's skills as experience with the level each gives (level 20, the top, is 6,700), editable up to that top, and his stats as experience (shown only). The save is unpacked and packed again, and its MD5 check is made again", r"%USERPROFILE%\Saved Games\kingdomcome\saves\<profile>", "<name>.whs", [(SavedGames, r"kingdomcome\saves\*")], ["*.whs"], 2),
    game!("Kingdom Come: Deliverance II", "Game screen: Henry's groschen and everything he carries by name, with editable counts of ammunition, herbs, food, potions and crafting materials. The save is unpacked, changed in place and packed again, with its MD5 check made again", r"%USERPROFILE%\Saved Games\kingdomcome2\saves\playline<n>", "<name>.whs", [(SavedGames, r"kingdomcome2\saves\*")], ["*.whs"], 2),
    game!("Kingdom Hearts (PlayStation 2)", "Game screen: munny, difficulty, magic levels, the ten party members' level, experience, HP, MP, AP, strength, defense and weapon, and the stock of every item, weapon, accessory, key item and synthesis material, with a Max crafting materials button for the synthesis materials (original and Final Mix saves)", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Kingdom Hearts Birth by Sleep Final Mix (1.5+2.5 ReMIX, PC)", FULL, r"Documents\My Games\KINGDOM HEARTS HD 1.5+2.5 ReMIX\Steam\<Steam id> (Epic: ...\Epic Games Store\<id>)", "KHBbSFM_WW.png (every slot in one file)", [(Documents, r"My Games\KINGDOM HEARTS HD 1.5+2.5 ReMIX")], ["KHBbSFM_WW.png"], 2),
    game!("Kingdom Hearts Final Mix (1.5+2.5 ReMIX, PC)", "Game screen: munny, difficulty, magic levels, the ten party members' level, experience, HP, MP, AP, strength, defense and weapon, and the stock of every item, for each save slot in KHFM_WW.png (the slots are the PlayStation 2 game's own saves; the picture's checksum is written again)", r"Documents\My Games\KINGDOM HEARTS HD 1.5+2.5 ReMIX\Steam\<Steam id> (Epic: ...\Epic Games Store\<id>)", "KHFM_WW.png (every slot in one file)", [(Documents, r"My Games\KINGDOM HEARTS HD 1.5+2.5 ReMIX")], ["KHFM_WW.png"], 2),
    game!("Kingdom Hearts II (PlayStation 2)", "Game screen: munny, difficulty, magic levels, each party member's level, experience, HP, MP and bonuses, and the stock of every item, weapon, armor, accessory, key item and synthesis material, with a Max crafting materials button for the synthesis materials. USA, Europe, Japanese and Final Mix saves", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Kingdom Hearts II Final Mix (1.5+2.5 ReMIX, PC)", "Game screen: munny, difficulty, magic levels, each party member's level, experience, HP, MP and bonuses, and the stock of every item, for each save slot in KHIIFM_WW.png (the slots are the PlayStation 2 Final Mix saves; their checksum and the picture's checksum are written again)", r"Documents\My Games\KINGDOM HEARTS HD 1.5+2.5 ReMIX\Steam\<Steam id> (Epic: ...\Epic Games Store\<id>)", "KHIIFM_WW.png (every slot in one file)", [(Documents, r"My Games\KINGDOM HEARTS HD 1.5+2.5 ReMIX")], ["KHIIFM_WW.png"], 2),
    game!("Kingdom Hearts III", FULL, r"Documents\KINGDOM HEARTS III\Steam\<Steam id>\SaveGames\kh3sv2\data (Epic: …\Epic Games Store\1638\…)", "KHIII_slot0.bin …", [(Documents, r"KINGDOM HEARTS III\*\*\SaveGames\kh3sv2\data")], ["KHIII_*.bin"], 1),
    game!("Kingdom Hearts: Chain of Memories (GBA, emulator saves)", "Game screen: for each used slot the level, experience, HP, Sora's CP and Moogle Points, Riku's Attack and Dark Points. Each edited slot's checks are made again; the cards and items are left as they are", GBA_FOLDER, r"<ROM name>.sav (32 KiB)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Chain of Memories*.sav", "*Kingdom Hearts*.sav"], 3),
    game!("Kingdom Rush", "Game screen: gems, the difficulty, upgrades, the stars on each level and each hero's experience", r"%APPDATA%\kingdom_rush", r"slot_1.lua to slot_3.lua (also global.lua and settings.lua)", [(AppData, r"kingdom_rush")], ["slot_*.lua"], 1),
    game!("Kingdom Rush 5: Alliance TD", "Game screen: gems, the difficulty, upgrades, the consumables, the stars on each level, and each hero's experience and skills", r"%APPDATA%\kingdom_rush_alliance", r"slot_1.lua to slot_3.lua (also global.lua and settings.lua)", [(AppData, r"kingdom_rush_alliance")], ["slot_*.lua"], 1),
    game!("Kingdom Rush 6: Genesis TD", "Game screen: gems, difficulty, items, level stars and hero experience", r"(open the file with the file browser)", "slot_1.lua", [(AppData, "kingdom_rush_genesis")], ["slot_*.lua"], 1),
    game!("Kingdom Rush Frontiers", "Game screen: gems, the difficulty, upgrades, the stars on each level, and each hero's experience and skills", r"%APPDATA%\kingdom_rush_frontiers", r"slot_1.lua to slot_3.lua (also global.lua and settings.lua)", [(AppData, r"kingdom_rush_frontiers")], ["slot_*.lua"], 1),
    game!("Kingdom Rush Origins", "Game screen: gems, the difficulty, upgrades, the stars on each level, and each hero's experience and skills", r"%APPDATA%\kingdom_rush_origins", r"slot_1.lua to slot_3.lua (also global.lua and settings.lua)", [(AppData, r"kingdom_rush_origins")], ["slot_*.lua"], 1),
    game!("Kingdom Rush Vengeance", "Game screen: gems, upgrades, the stars on each level, and each hero's level and skills", r"%LOCALAPPDATA%\Kingdom Rush Vengeance", r"slot_1.plist (also UserDefault.xml and config.plist)", [(LocalAppData, r"Kingdom Rush Vengeance")], ["slot_*.plist"], 1),
    game!("Kingdom Two Crowns", "Unpacked from gzip and opened as JSON: coins, gems, islands, units and mounts, every value by name; packed again on save", r"%USERPROFILE%\AppData\LocalLow\noio\Kingdom Two Crowns\Release (macOS: ~/Library/Application Support/nl.noio.kingdom-two-crowns/Release)", r"global-v35 and the slot files beside it", [(LocalLow, r"noio\Kingdom Two Crowns\Release"), (LocalLow, r"noio\KingdomTwoCrowns\Release")], ["global-v*"], 1),
    game!("Kingdoms of Amalur: Re-Reckoning", "Game screen: backpack slots, the nine skills, the level and durability of your gear, and the count of potions, repair kits, lockpicks, reagents, shards and components, with a Max crafting materials button", r"Steam\userdata\<account>\1041720\remote\autocloud\save", "svd_fmt_5_0.sav", [(SteamUser("1041720"), r"remote\autocloud\save"), (LocalLow, r"THQNOnline\Kingdoms of Amalur Re-Reckoning\autocloud\save")], ["svd_fmt_*.sav"], 1),
    game!("Kingdoms of Amalur: Reckoning", "Game screen: backpack slots, the nine skills, the level and durability of your gear, and the count of potions, repair kits, lockpicks, reagents, shards and components, with a Max crafting materials button", r"Steam\userdata\<account>\102500\remote", "<number>save0.sav", [(SteamUser("102500"), "remote")], ["*save*.sav"], 1),
    game!("Kingpin: Life of Crime", "Game screen: cash, ammo, armor and weapons", r"<Steam library>\steamapps\common\Kingpin\main\save", "game.ssv in the folder of each save", [(SteamGame("Kingpin"), r"main\save")], ["*/game.ssv"], 1),
    game!("Kings of Lorn: The Fall of Ebris", "Game screen: lives, health, energy, arrows and bolts", r"%LOCALAPPDATA%\KINGSOFLORN\Saved\SaveGames", r"lornsavegame.sav", [(LocalAppData, r"KINGSOFLORN\Saved\SaveGames")], ["lornsavegame.sav"], 1),
    game!("Kirby and the Forgotten Land (Switch)", "Game screen: Star Coins, Rare Stones, Waddle Dees, cleared stages, Copy Abilities and figures", SWITCH_FOLDER, "file0, file1 or file2 (title id 01004D300C5AE000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["file?"], 4),
    game!("Kirby Star Allies (Switch)", "Game screen: for each file the lives, Point Stars, stages with their Big Switches, and Dream Friends", SWITCH_FOLDER, "savedata.dat (title id 01007E3006DDA000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["savedata.dat"], 4),
    game!("Kirby's Adventure (NES, emulator saves)", "Game screen: every door, switch and cleared level of all three slots", NES_FOLDER, r"<ROM name>.sav", [(Documents, "Mesen"), (Documents, "ROMs")], ["*Kirby's Adventure*.sav", "*Kirby*Adventure*.srm"], 3),
    game!("Knights of Braveland", "Game screen: fame, crystals, the gear levels of every hero and the starting bonuses", r"%USERPROFILE%\AppData\LocalLow\Tortuga Team\Knights", r"game_data.json", [(LocalLow, r"Tortuga Team\Knights")], ["game_data.json"], 1),
    game!("Knights of the Temple: Infernal Crusade", "Game screen: health, mana, the weapon of each kind, arrows, armour, divine powers, combos and special attacks", r"<install folder>\Sbz1\Save\<id>", r"LEVEL <NN>.xrg", [(SteamGame("Knights of the Temple Infernal Crusade"), r"Sbz1\Save")], ["LEVEL *.xrg"], 2),
    game!("Koei Tecmo games (Nioh, Wo Long, Stranger of Paradise)", "Decrypted and encrypted again on save, keeping the file's own keys: Nioh, Nioh 2 and Nioh 3 (the data opens for Value search), Wo Long: Fallen Dynasty and Fatal Frame II: Crimson Butterfly Remake (the JSON opens with every value by name; both checksums are made again), Stranger of Paradise: Final Fantasy Origin (Value search)", r"Documents\KoeiTecmo\<game>\Savedata\<Steam id>\SAVEDATA00", r"SAVEDATA.BIN (one folder per slot)", [(Documents, r"KoeiTecmo\*")], ["*.BIN", "*.bin"], 5),
    game!("Kona II: Brume", "Game screen: health, flashlight charge, medkits, ammunition, herbs and materials", r"%USERPROFILE%\AppData\LocalLow\Parabole\Kona 2\<user>\0", "save1.dat, saveauto.dat …", [(LocalLow, r"Parabole\Kona 2")], ["save*.dat"], 3),
    game!("Konami Krazy Racers (GBA, emulator saves)", "Game screen: coins, class, cups, and the characters, courses and tests of each save slot", GBA_FOLDER, r"<ROM name>.sav (64 KiB flash)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Krazy Racers*.sav", "*Wai Wai Racing*.sav"], 3),
    game!("Krater", "Game screen: money and the experience of every character", r"<install folder>", r"dummy_backend", [(SteamGame("Krater"), r"")], ["dummy_backend"], 3),
    game!("KUNAI (Switch)", "Game screen: the coins you spend on weapon and skill upgrades", SWITCH_FOLDER, "Save0 (title id 010035A00DF62000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["Save0"], 4),
    game!("Kunitsu-Gami: Path of the Goddess", VALUES, r"Steam\userdata\<account>\2510710\remote\win64_save", "data*.bin", [(SteamUser("2510710"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Land of the Dead: Road to Fiddler's Green", "Game screen: ammo", r"C:\Program Files (x86)\Groove Games\Land of the Dead\Saves", "Save.usa in the folder of each save", [(ProgramFilesX86, r"Groove Games\Land of the Dead\Saves"), (ProgramFilesX86, r"Groove Games\LotD\Saves")], ["*/Save.usa"], 1),
    game!("Last Epoch", "Game screen: the passive tree and specialised skill trees point by point (kept within the trees' own rules), the implicit, affix and unique rolls and forging potential of every item with Max rolls buttons, and level, experience, deaths, respecs and the hardcore and masochist flags of an offline character.", r"%USERPROFILE%\AppData\LocalLow\Eleventh Hour Games\Last Epoch\Saves", r"1CHARACTERSLOT_BETA_<n> (and Epoch_Local_Global_Data_Beta, the stash files)", [(LocalLow, r"Eleventh Hour Games\Last Epoch\Saves")], ["1CHARACTERSLOT_BETA_?", "STASH_*", "Epoch_Local_Global_Data*"], 1),
    game!("Legend of Grimrock", "Game screen: each party member's health and energy (current and maximum), strength, dexterity, vitality and willpower, unused skill points and every skill's level, with the class, level and experience shown. The GRIM header and zlib data are unpacked and packed again", r"Documents\Almost Human\Legend of Grimrock", "savegame01.sav … savegame15.sav", [(Documents, r"Almost Human\Legend of Grimrock")], ["savegame*.sav"], 1),
    game!("Legend of Grimrock II", "Game screen: each champion's health, energy, food, stats and skills", r"Documents\Almost Human\Legend of Grimrock 2", r"savegame<NN>.sav", [(Documents, r"Almost Human\Legend of Grimrock 2")], ["savegame*.sav"], 1),
    game!("Legend of Legaia (PlayStation)", "Game screen: gold, coins, fishing points, the level, HP, MP, stats and equipment of Vahn, Noa and Gala, and the items", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Legend of Mana", "Game screen: your Lucre. The save's sum is written again", r"%USERPROFILE%\Documents\Legend of Mana\Steam\<Steam id> (Steam Cloud copy: Steam\userdata\<account>\1175830\remote)", "data_000_NNNN.bin", [(Documents, r"Legend of Mana\Steam\*"), (SteamUser("1175830"), "remote")], ["data_000_*.bin"], 1),
    game!("Legend of Mana (PlayStation)", "Game screen: Lucre, and the level, experience, HP and stats of the hero, the companion and the pet", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Legendary Hoplite", "Game screen: coins, ichor, battle spirits, points to spend and attributes", r"AppData\LocalLow\<developer>\Legendary Hoplite", "gamedataFinal", [(LocalLow, r"*\Legendary Hoplite")], ["gamedataFinal"], 3),
    game!("Legends of Kingdom Rush", "Game screen: each hero's experience and unlocked flag, and the gems, stars, food, loot, fame and guild experience of a run in progress", r"(a Legends of Kingdom Rush folder under LocalLow is searched; otherwise open the file with the file browser)", r"slot_<n>_steam.json", [(LocalLow, r"Ironhide Game Studio")], ["slot_*_steam.json"], 3),
    game!("LEGO Batman 2: DC Super Heroes", "Game screen: the stud wallet (the save has no checksum)", r"%APPDATA%\Warner Bros. Interactive Entertainment\LEGO Batman 2\SavedGames", r"slot saves", [(AppData, r"Warner Bros. Interactive Entertainment\LEGO Batman 2\SavedGames")], ["*"], 2),
    game!("LEGO Batman 3: Beyond Gotham", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"Steam\userdata\<account>\313690\remote\savedgames", r"slot saves", [(SteamUser("313690"), r"remote\savedgames")], ["*"], 2),
    game!("LEGO Batman: Legacy of the Dark Knight", "Game screen: studs, WayneTech Chips and play time; the encryption is handled for you and everything else is in the Tree.", r"%LOCALAPPDATA%\Warner Bros. Interactive Entertainment\LEGO Batman - Legacy of the Dark Knight\SaveGames\steam\<Steam id>", r"SaveSlot_0_TT.sav and BackupCopy_SaveSlot_0_TT.sav", [(LocalAppData, r"Warner Bros. Interactive Entertainment\LEGO Batman - Legacy of the Dark Knight\SaveGames\*\*")], ["SaveSlot_*_TT.sav", "BackupCopy_SaveSlot_*_TT.sav"], 1),
    game!("LEGO Batman: The Videogame", "Game screen: the stud counter (the save's checksum is rewritten)", r"%LOCALAPPDATA%\Warner Bros. Interactive Entertainment\LEGO Batman\Saved Games", r"slot saves", [(LocalAppData, r"Warner Bros. Interactive Entertainment\LEGO Batman\Saved Games")], ["*"], 2),
    game!("Lego Builder's Journey", "Game screen: the current level and the levels shown", r"Steam\userdata\<account>\1544360\remote", "0", [(SteamUser("1544360"), "remote")], ["0"], 3),
    game!("LEGO City Undercover", "Game screen: the stud wallet (the save has no checksum)", r"Steam\userdata\<account>\578330\remote\savedgames", r"slot saves", [(SteamUser("578330"), r"remote\savedgames")], ["*"], 2),
    game!("LEGO DC Super-Villains", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"%APPDATA%\Warner Bros. Interactive Entertainment\LEGO DC Super-villains\SAVEDGAMES", r"slot saves", [(AppData, r"Warner Bros. Interactive Entertainment\LEGO DC Super-villains\SAVEDGAMES")], ["*"], 2),
    game!("LEGO Harry Potter Collection", "Opens in the Hex view for Value search (find your stud count, then change it); the older TT Games saves are not encrypted. No dedicated screen yet", r"%APPDATA%\LegoHarry1-4 and LegoHarry5-7", r"game saves", [(AppData, r"LegoHarry1-4"), (AppData, r"LegoHarry5-7")], ["*"], 2),
    game!("LEGO Harry Potter: Years 1-4", "Game screen: the stud wallet (the save has no checksum)", r"%APPDATA%\WB Games\LEGO® Harry Potter™\SavedGames", r"slot saves", [(AppData, r"WB Games\LEGO® Harry Potter™\SavedGames")], ["*"], 2),
    game!("LEGO Harry Potter: Years 5-7", "Game screen: the stud wallet (the save has no checksum)", r"%APPDATA%\WB Games\LEGO Harry Potter 2\SavedGames", r"slot saves", [(AppData, r"WB Games\LEGO Harry Potter 2\SavedGames")], ["*"], 2),
    game!("LEGO Indiana Jones 2: The Adventure Continues", "Game screen: the stud counter (the save's checksum is rewritten)", r"%APPDATA%\LucasArts\LEGO® Indiana Jones™ 2\SavedGames", r"slot saves", [(AppData, r"LucasArts\LEGO® Indiana Jones™ 2\SavedGames")], ["*"], 2),
    game!("LEGO Indiana Jones: The Original Adventures", "Game screen: the stud counter (the save's checksum is rewritten)", r"%LOCALAPPDATA%\LucasArts\LEGOIndianaJones\SavedGames", r"SaveGame*", [(LocalAppData, r"LucasArts\LEGOIndianaJones\SavedGames")], ["SaveGame*"], 2),
    game!("LEGO Jurassic World", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"Steam\userdata\<account>\352400", r"slot saves", [(SteamUser("352400"), r"")], ["*SAVEGAMEDATA", "*.sav"], 2),
    game!("LEGO Marvel Super Heroes", "Game screen: the stud wallet (the save has no checksum)", r"Steam\userdata\<account>\249130\remote\savedgames", r"slot1\GAME1.LEGOMarvelSuperHeroesSaveGameData", [(SteamUser("249130"), r"remote\savedgames")], ["GAME*"], 2),
    game!("LEGO Marvel Super Heroes 2", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"%APPDATA%\Warner Bros. Interactive Entertainment\LEGO Marvel Super Heroes 2\SAVEDGAMES", r"slot saves", [(AppData, r"Warner Bros. Interactive Entertainment\LEGO Marvel Super Heroes 2\SAVEDGAMES")], ["*"], 2),
    game!("LEGO Marvel's Avengers", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"Steam\userdata\<account>\405310\remote\savedgames", r"slot saves", [(SteamUser("405310"), r"remote\savedgames")], ["*"], 2),
    game!("LEGO Pirates of the Caribbean", "Game screen: the stud wallet (the save keeps five copies of it; all are written, and it has no checksum)", r"%APPDATA%\DisneyInteractiveStudios\LEGOPirates\SavedGames\Slot1", r"GAME1.LEGOPiratesSaveGameData", [(AppData, r"DisneyInteractiveStudios\LEGOPirates\SavedGames\*")], ["GAME*"], 2),
    game!("LEGO Star Wars II: The Original Trilogy", "Game screen: the stud counter (the save's checksum is rewritten)", r"<install folder> (often %LOCALAPPDATA%\VirtualStore\Program Files (x86)\LucasArts\LEGO Star Wars II)", r"savegame.bin and code.bin", [(LocalAppData, r"VirtualStore\Program Files (x86)\LucasArts\LEGO Star Wars II\*"), (LocalAppData, r"LucasArts\LEGO Star Wars II")], ["savegame.bin"], 1),
    game!("LEGO Star Wars III: The Clone Wars", "Game screen: the stud wallet (the save has no checksum)", r"%APPDATA%\Lucasarts\LEGOStarWarsIII\SavedGames\Slot1", r"GAME1.LEGOStarWarsIIISaveGameData", [(AppData, r"Lucasarts\LEGOStarWarsIII\SavedGames\*")], ["GAME*.LEGOStarWarsIIISaveGameData"], 2),
    game!("LEGO Star Wars: The Complete Saga", "Game screen: studs, minikits, red bricks and True Jedi for every chapter, characters, extras, bounty hunter missions and bonus levels", r"%LOCALAPPDATA%\LucasArts\LEGO Star Wars - The Complete Saga\SavedGames", r"SaveGame*.LEGO Star Wars - The Complete Saga_SavedGame", [(LocalAppData, r"LucasArts\LEGO Star Wars - The Complete Saga\SavedGames")], ["SaveGame*"], 2),
    game!("LEGO Star Wars: The Force Awakens", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"Steam\userdata\<account>\438640\remote\savedgames", r"slot saves", [(SteamUser("438640"), r"remote\savedgames")], ["*"], 2),
    game!("LEGO Star Wars: The Skywalker Saga", "Game screen: the stud wallet (the game saves it twice; both copies are written). Open COLLECTABLES.BLOB in a SLOTn folder", r"%APPDATA%\Warner Bros. Interactive Entertainment\LEGO Star Wars - The Skywalker Saga\SAVEDGAMES\STEAM\<number>\SLOTn", r"COLLECTABLES.BLOB", [(AppData, r"Warner Bros. Interactive Entertainment\LEGO Star Wars - The Skywalker Saga\SAVEDGAMES\*\*\*"), (GamePass("WarnerBros.Interactive.LEGOStarWarsTheSkywalkerSag_ktmk1xygcecda"), r"")], ["COLLECTABLES.BLOB"], 1),
    game!("LEGO Star Wars: The Video Game", "Game screen: the stud counter (the save's checksum is rewritten, and CODE.BIN beside LSW.BIN is rewritten with it)", r"<install folder> (often %LOCALAPPDATA%\VirtualStore\Program Files (x86)\Giant\LEGO Star Wars Game)", r"LSW.BIN and CODE.BIN", [(LocalAppData, r"VirtualStore\Program Files (x86)\Giant\LEGO Star Wars Game\*")], ["LSW.BIN"], 1),
    game!("LEGO The Hobbit", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"Steam\userdata\<account>\285160\remote\savedgames", r"slot saves", [(SteamUser("285160"), r"remote\savedgames")], ["*"], 2),
    game!("LEGO The Incredibles", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"%APPDATA%\Warner Bros. Interactive Entertainment\LEGO The Incredibles\SAVEDGAMES", r"slot saves", [(AppData, r"Warner Bros. Interactive Entertainment\LEGO The Incredibles\SAVEDGAMES")], ["*"], 2),
    game!("LEGO The Lord of the Rings", "Game screen: the stud wallet (the save has no checksum)", r"Steam\userdata\<account>\214510\remote\savedgames", r"slot saves", [(SteamUser("214510"), r"remote\savedgames")], ["*"], 2),
    game!("LEGO Worlds", "Opens in the Hex view for Value search (find your stud count, then change it); the older TT Games saves are not encrypted. No dedicated screen yet", r"%APPDATA%\Warner Bros. Interactive Entertainment\LEGOWorlds\SavedGames", r"SlotN\GAME1.SAVEGAMEDATA", [(AppData, r"Warner Bros. Interactive Entertainment\LEGOWorlds\SavedGames\*")], ["GAME*.SAVEGAMEDATA"], 2),
    game!("Let Them Come Onslaught", "Game screen: credits for the armory", r"%LOCALAPPDATA%\LetThemComeOnslaught\Saved\SaveGames", "Profile_v0_5_Release.sav", [(LocalAppData, r"LetThemComeOnslaught\Saved\SaveGames")], ["Profile_*_Release.sav"], 2),
    game!("Lethal Company", "Game screen: credits, the profit quota and what is paid towards it, quotas passed, the deadline, the current moon, ship upgrades in storage and the run's statistics (LCSaveFile1 to 3); your experience and rank (LCGeneralSaveData). Decrypted and encrypted again on save", r"%USERPROFILE%\AppData\LocalLow\ZeekerssRBLX\Lethal Company", r"LCSaveFile1 … LCSaveFile3 (one per save slot), LCGeneralSaveData", [(LocalLow, r"ZeekerssRBLX\Lethal Company")], ["LCSaveFile*", "LCGeneralSaveData"], 1),
    game!("Lies of P", "Game screen: Ergo, level, humanity, the six stats, and every item by name with its count. Add amulets, defense parts, clothing, consumables and upgrade materials", r"%LOCALAPPDATA%\LiesofP\Saved\SaveGames\<Steam id>", "SaveData-<n>_Character_<slot>.sav", [(LocalAppData, r"LiesofP\Saved\SaveGames")], ["*_Character_*.sav"], 2),
    game!("Life is Strange: Before the Storm", "Game screen: the state of each episode, with every choice and checkpoint as plain values. The save's scrambling and MD5 check are redone for you", r"%USERPROFILE%\AppData\LocalLow\Square Enix\Life is Strange_ Before the Storm\Saves\<Steam id>", r"SLOT_00\Data.Save", [(LocalLow, r"Square Enix\Life is Strange_ Before the Storm\Saves")], ["Data.Save"], 3),
    game!("Like a Dragon Gaiden: The Man Who Erased His Name", "Game screen: money; decrypted, with its checksum kept right, and every other value in the Tree", r"%APPDATA%\Sega\LikeADragonGaiden\Steam\<Steam id>", r"data.sav", [(AppData, r"Sega\LikeADragonGaiden\Steam\*"), (GamePass("SEGAofAmericaInc.l1b05f489e_s751p9cej88mt"), "")], ["*.sav"], 2),
    game!("Like a Dragon: Infinite Wealth", "Game screen: Ichiban's and Kiryu's money, everyone's level, bond and job levels, your Sujimon and the best scores of the minigames. The save is decrypted, with its checksum kept right", r"%APPDATA%\Sega\LikeADragon8\Steam\<Steam id>", r"data.sav", [(AppData, r"Sega\LikeADragon8\Steam\*")], ["*.sav"], 2),
    game!("Like a Dragon: Ishin!", "Game screen: food, seafood and crafting materials (up to 999 each, with a Max crafting materials button), the valuables (virtue, wooden tags, tickets), ammunition, style experience and training orbs; decrypted, with its checksum kept right. Ryo isn't mapped yet", r"%APPDATA%\SEGA\LikeADragonIshin\<Steam id>", r"data.sav (binary inside)", [(AppData, r"SEGA\LikeADragonIshin\*"), (GamePass("SEGAofAmericaInc.ProjectMacan_s751p9cej88mt"), "")], ["*.sav"], 2),
    game!("Like a Dragon: Pirate Yakuza in Hawaii", "Game screen: money, the upgrades of the Goromaru and the best scores of the minigames. The save is decrypted, with its checksum kept right", r"%APPDATA%\Sega\LikeADragonPirates\Steam\<Steam id>", r"data.sav (MessagePack inside)", [(AppData, r"Sega\LikeADragonPirates\Steam\*")], ["*.sav"], 2),
    game!("Lionheart: Legacy of the Crusader", "Game screen: experience, skill points, attributes and skills", r"<game folder>\Characters", "<character>.RPG", [(SteamGame("Lionheart Legacy of the Crusader"), r"Characters")], ["*.rpg"], 1),
    game!("Little Big Adventure 2", "Game screen: kashes, zlitos, health, magic and clovers", r"<Steam library>\steamapps\common\Little Big Adventure 2\SAVE", "*.LBA", [(SteamGame("Little Big Adventure 2"), r"SAVE")], ["*.lba"], 1),
    game!("Little Big Workshop", "Game screen: money and development points", r"%USERPROFILE%\AppData\LocalLow\Mirage Game Studios\Little Big Workshop\saves", r"<name>.save", [(LocalLow, r"Mirage Game Studios\Little Big Workshop\saves")], ["*.save"], 2),
    game!("Little Kitty, Big City", "Game screen: shinies, stamina, the map and the fast travel portals", r"%USERPROFILE%\AppData\LocalLow\Double Dagger Studio\Little Kitty, Big City", "SaveFile_<n>.es3", [(LocalLow, r"Double Dagger Studio\Little Kitty, Big City")], ["SaveFile_*.es3"], 1),
    game!("Lollipop Chainsaw RePOP", "Game screen: medals, health, lollipops, Chainsaw Blaster rounds and Nick tickets, in story mode and ranking mode", r"%LOCALAPPDATA%\<game folder>\Saved\SaveGames", "lollipop.sav", [(LocalAppData, r"*Lollipop*\Saved\SaveGames")], ["lollipop*.sav"], 1),
    game!("Loopmancer", "Game screen: cash, cores, element bottles, and the upgrade levels of weapons, guns, skill chips and gadgets", r"%LOCALAPPDATA%\Loopmancer\Saved\SaveGames", "LM_SaveGame_V1.0_0.sav", [(LocalAppData, r"Loopmancer\Saved\SaveGames")], ["LM_SaveGame_V*.sav"], 1),
    game!("Lords of the Fallen (2023)", "Game screen: vigor, the six attributes (the level follows), items, upgrade materials, weapon levels and what is in storage", r"%LOCALAPPDATA%\LOTF2\Saved\SaveGames", "Save00.sav …", [(LocalAppData, r"LOTF2\Saved\SaveGames")], ["Save*.sav"], 1),
    game!("Lost Castle", "Game screen: souls, talent level and playthrough of every save slot", r"AppData\LocalLow\Hunter Studio\Lost_Castle\<number>", r"game_save.sav", [(LocalLow, r"Hunter Studio\Lost_Castle\*")], ["game_save.sav"], 1),
    game!("Lost Eden", "Game screen: everything Adam carries, with the day shown", r"<install folder>", "EDV2_021.SAV …", [(ProgramFilesX86, r"GOG Galaxy\Games\Lost Eden")], ["EDV2_???.SAV", "EDMUS.*"], 1),
    game!("Lost Eidolons", "Game screen: money, the level and experience of everyone in the company, weapon and magic masteries, and friendships", r"%USERPROFILE%\AppData\LocalLow\Ocean Drive Studio\Lost Eidolons\Saves\Steam", "a .sav file with a number and a code in its name", [(LocalLow, r"Ocean Drive Studio\Lost Eidolons\Saves\*")], ["*.sav"], 1),
    game!("Lost in Random", "Game screen: the coins you carry", r"%USERPROFILE%\AppData\LocalLow\Zoink Games\Lost In Random", "SaveData_1.sav", [(LocalLow, r"Zoink Games\Lost In Random")], ["SaveData_?.sav"], 1),
    game!("Lost Judgment", RGG_BASIC, r"%APPDATA%\Sega\LostJudgment\Steam\<Steam id>", r"data.sav", [(AppData, r"Sega\LostJudgment\Steam\*")], ["*.sav"], 2),
    game!("Lost Planet 3", "Game screen: T-Energy and ammo", r"Documents\My Games\LostPlanetGame", "SPCheckpoint0.sav", [(Documents, r"My Games\LostPlanetGame\LostPlanetGame\SaveData\*"), (Documents, r"My Games\LostPlanetGame\*")], ["SPCheckpoint0.sav"], 1),
    game!("Lost Ruins", "Game screen: gold, health, mana, and how many of each weapon, spell, potion and food item you carry", r"<install folder>\Saves", "0.sav", [(SteamGame("Lost Ruins"), "Saves")], ["*.sav"], 1),
    game!("Lost Soul Aside", "Game screen: skill points, health and the count of every consumable you carry", r"Saved Games\LostSoulAside\<account>", r"0.sav", [(SavedGames, r"LostSoulAside\*")], ["0.sav", "1.sav", "2.sav"], 1),
    game!("Lovers in a Dangerous Spacetime (Switch)", "Game screen: rescued friends, ship upgrades and the current run of the first save slot", SWITCH_FOLDER, "SaveData (title id 0100230005A52000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["SaveData"], 4),
    game!("Lucius II", "Game screen: skill points, lifelines, experience, health and mana", r"AppData\LocalLow\Shiver Games\Lucius II", r"<name>.sav", [(LocalLow, r"Shiver Games\Lucius II")], ["*.sav"], 2),
    game!("Luck be a Landlord", "Game screen: coins, removal and reroll tokens, spins, the floor, the rent due and the run's progress. The save's JSON lines are opened as one object keyed by each node's path and written back line by line", r"%APPDATA%\Godot\app_userdata\Luck be a Landlord", "LBAL.save (the run in progress)", [(AppData, r"Godot\app_userdata\Luck be a Landlord")], ["LBAL.save"], 1),
    game!("Lucky Tower Ultimate", "Game screen: coins, Hubert's gold and house upgrades", r"<install folder>\Lucky Tower Ultimate_Data\StreamingAssets\SaveFiles\CloudFiles\PROFILE_ONE", r"VillageData.ltu", [(SteamGame("Lucky Tower Ultimate"), r"Lucky Tower Ultimate_Data\StreamingAssets\SaveFiles\CloudFiles\PROFILE_*")], ["VillageData.ltu"], 1),
    game!("Luigi's Mansion (GameCube saves)", "Game screen: for each of the three slots the treasures you hold, the medals and Mario's items, the gallery, the boos and portrait ghosts and every mansion room's flags, plus the sound, rumble and control options. Opens the .gci of the NTSC, PAL and Japanese discs and edits the newer of the two copies the game keeps; the sum is made again. Equipment, area and the portrait ghost ranks (which the game ties to other flags) are left out", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Luigi*Mansion*.gci", "*GLM*.gci"], 3),
    game!("Lunar 2: Eternal Blue Complete (PlayStation)", "Game screen: Your silver, the level, experience, HP, MP, stats, equipment and crests of all seven characters, and the count of every item", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Lunar: Silver Star Story Complete (PlayStation)", "Game screen: silver, the level, HP, MP, stats, equipment and carried items of every character, and the shared bag", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Lure of the Temptress", "Game screen: groats and everything Diermot carries", r"%APPDATA%\ScummVM\Saved games", "lure.001 …", [(AppData, r"ScummVM\Saved games")], ["lure.???"], 1),
    game!("Mad Max", "Game screen: scrap. The save's scrambling is undone and redone and its check value is kept valid (both copies of the value are written); the rest of the save is kept. Steam Cloud restores old saves over edited ones, so switch it off for the game", r"Steam\userdata\<id>\234140\remote", r"GameSave01.sav to GameSave10.sav", [(SteamUser("234140"), "remote")], ["GameSave*.sav"], 1),
    game!("Mad Riders", "Game screen: experience", r"MadRiders\out\profiles", "pc.pro", [(Documents, r"MadRiders\out\profiles"), (SteamGame("Mad Riders"), r"out\profiles")], ["pc.pro"], 2),
    game!("Madballs in Babo: Invasion", "Game screen: lives, campaign score and every statistic", r"Steam\userdata\<account>\25700\remote", r"udata.dat", [(SteamUser("25700"), "remote")], ["udata.dat"], 1),
    game!("Madden NFL 25 and 26", "Game screen: every player's ratings, age, years pro, jersey number, height and weight in a franchise file, by position group (overall is shown only, the game works it out). The file is unpacked and packed again the way the game writes it. Contracts, teams and money are not read", r"Documents\Madden NFL 26\saves (or Madden NFL 25)", "CAREER-<name>", [(Documents, r"Madden NFL 26\saves"), (Documents, r"Madden NFL 25\saves")], ["CAREER-*"], 1),
    game!("Mafia III: Definitive Edition", "Game screen: the money in your wallet and in your stash. The save's CRC is written again", r"%LOCALAPPDATA%\2K Games\Mafia III\Data\<Steam id>\gamesaves\default\aslot", "save0.sav, save1.sav, save2.sav", [(LocalAppData, r"2K Games\Mafia III\Data\*\gamesaves\default\aslot")], ["save*.sav"], 1),
    game!("Mafia: The City of Lost Heaven", "Game screen: health and ammo", r"<game folder>\savegame", "mafia<profile>.<number>", [(SteamGame("Mafia"), "savegame")], ["mafia???.???"], 1),
    game!("Mafia: The Old Country", "Game screen: dinari, and the bandages, grenades and ammo you carry", r"%LOCALAPPDATA%\Hangar 13 Games\Mafia The Old Country\SaveGames", r"Collectibles.sav, StoryProgression.sav", [(LocalAppData, r"Hangar 13 Games\Mafia The Old Country\SaveGames")], ["Collectibles.sav", "StoryProgression.sav"], 2),
    game!("Magicka", "Game screen: which Magicks each player has learned", r"<install folder>\SaveData", "campaign.sav", [(SteamGame("Magicka"), "SaveData")], ["campaign.sav"], 1),
    game!("Magicraft", "Game screen: magic crystals, ancient blood, chaos cores, the permanent upgrade levels, deaths and play time. The save's XOR key is removed and put back", r"%USERPROFILE%\AppData\LocalLow\<company>\Magicraft", r"WorldData0.Json, WorldData1.Json, WorldData2.Json", [(LocalLow, r"*\Magicraft"), (LocalLow, "Magicraft")], ["WorldData*.Json"], 1),
    game!("Mail Mole", "Game screen: carrots, radishes and power cells", r"%LOCALAPPDATA%\MailMole\Saved\SaveGames", r"Slot 1 - Gold.sav", [(LocalAppData, r"MailMole\Saved\SaveGames")], ["Slot *.sav"], 1),
    game!("Maize", "Game screen: the chapter and the items you carry", r"%LOCALAPPDATA%\Maize\Saved\SaveGames", "Autosave.sav", [(LocalAppData, r"Maize\Saved\SaveGames")], ["Autosave.sav", "Chapter?.sav"], 1),
    game!("Majesty 2", "Game screen: the gold of a mission, and the level, experience, health and gold of the campaign's lords", r"Documents\majesty2\profiles", r"mission.sav or <number>.profile", [(Documents, r"majesty2\profiles")], ["mission.sav", "*.profile"], 5),
    game!("Mana Spark (Switch)", "Game screen: money, runes, camp level and trap levels", SWITCH_FOLDER, "SaveData.gms (title id 01005A700CC3C000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["SaveData.gms"], 4),
    game!("Maneater", "Game screen: shark level, play time and story progress. The save's extra data after the properties is kept. Steam Cloud can restore old saves over edited ones", r"%LOCALAPPDATA%\Maneater\Saved\SaveGames", r"_<Steam id>_maneater_save_0.sav to _2.sav", [(LocalAppData, r"Maneater\Saved\SaveGames")], ["*_maneater_save_*.sav"], 1),
    game!("Manhunt (2003)", "Game screen: health and ammo", r"%USERPROFILE%\Documents\Manhunt User Files\SaveGames", "MANHUNT<number>.SAV", [(Documents, r"Manhunt User Files\SaveGames")], ["MANHUNT[0-9].SAV"], 1),
    game!("Marathon Trilogy (Aleph One)", "Game screen: health, oxygen, weapons and ammunition", r"Documents\AlephOne", "<number>.sgaA", [(Documents, "AlephOne"), (LocalAppData, "AlephOne")], ["*.sgaA"], 4),
    game!("Marine Sharpshooter 3", "Game screen: the last open mission", r"<install folder>\SAVES", "<name>.uvx", [(SteamGame("Marine Sharpshooter 3"), "SAVES")], ["*.uvx"], 1),
    game!("Mario & Luigi: Dream Team (3DS, decrypted saves)", "Game screen: coins, each brother's level, experience, HP, BP, Power, Defense, Speed and Stache, and the counts of recovery items, battle items and beans", r"The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", "ML4_001.sav (96,688 bytes)", [(AppData, r"Citra\sdmc")], ["ML4_*.sav"], 4),
    game!("Mario Kart 64 (N64, emulator saves)", "Game screen: the Grand Prix cups (bronze to gold) of all four classes, the Time Trial records of all sixteen courses (five places and the best lap, each with its character and time) and the sound mode. The game's own sums and its best-records list are kept right", N64_FOLDER, r"<ROM name>.eep (512 or 2048 bytes)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Mario Kart 64*.eep"], 3),
    game!("Mario Kart 7 (3DS, decrypted saves)", "Game screen: coins, StreetPass count, online wins and losses and VR points, with the save's CRC-32 written again", r"The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", "system<N>.dat (20,692 bytes)", [(AppData, r"Citra\sdmc")], ["system?.dat"], 4),
    game!("Mario Kart 8 Deluxe (Switch)", "Game screen: total coins, drifts, jump boosts and turbos", SWITCH_FOLDER, "userdata.dat (title id 0100152000022000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["userdata.dat"], 4),
    game!("Mario Party (N64, emulator saves)", "Game screen: stars, coins, boards, shop items, every mini-game and Mini-Game Island", N64_FOLDER, r"<ROM name>.eep", [(Documents, "Project64"), (Documents, "ROMs")], ["*Mario Party (*.eep", "*Mario Party (*.srm", "Mario Party.eep", "Mario Party.srm"], 3),
    game!("Mario Party 2 (N64, emulator saves)", "Game screen: coins, wins on every board, Bowser Land, every mini-game and the Mini-Game Coaster", N64_FOLDER, r"<ROM name>.eep", [(Documents, "Project64"), (Documents, "ROMs")], ["*Mario Party 2*.eep", "*Mario Party 2*.srm"], 3),
    game!("Mars: War Logs", "Game screen: serum, experience, ammunition, potions and crafting parts", r"Documents\Mars - War Logs", r"*.fsav", [(Documents, r"Mars - War Logs")], ["*.fsav"], 1),
    game!("Marsupilami 2: Salsa Palombia", "Game screen: fruit and completed levels", r"%LOCALAPPDATA%\Marsu2Steam\Saved\SaveGames", "Slot 1.sav", [(LocalAppData, r"Marsu2Steam\Saved\SaveGames")], ["Slot *.sav"], 1),
    game!("Marvel vs. Capcom 2 (Dreamcast and PlayStation 2)", "Game screen: level, experience, points, and every character and color bought in the shop", PS2_FOLDER, r"<save>.vms or .dci, or the save folder on a PlayStation 2 card", [(Documents, r"PCSX2\memcards")], ["*.vms", "*.dci", "*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps"], 3),
    game!("Marvel's Midnight Suns", "Game screen: gloss, credits, attack, skill and heroic essence, intel and every reagent's count. Both compressed layers of the save and its two checksums are made again on save; hero levels, friendship and cards are not edited", r"Documents\My Games\Marvel's Midnight Suns\Saved_Steam_<Steam id>\SaveGames", r"ManualSave_<n>__<name>.sav and the auto saves (not UserProfile.sav, NGPDataSaveSlot.sav or LegalDocsCache.sav)", [(Documents, r"My Games\Marvel's Midnight Suns\*\SaveGames")], ["ManualSave_*.sav", "AutoSave*.sav"], 1),
    game!("Marvel's Spider-Man 2", HEX, r"Documents\Marvel's Spider-Man 2\<Steam id>", r"slot<n>-autosave.save", [(Documents, r"Marvel's Spider-Man 2\*")], ["slot*.save"], 1),
    game!("Marvel's Spider-Man Remastered", HEX, r"Documents\Marvel's Spider-Man Remastered\<Steam id>", r"slot<n>-s.save", [(Documents, r"Marvel's Spider-Man Remastered\*")], ["slot*.save"], 1),
    game!("Marvel's Spider-Man: Miles Morales", HEX, r"Documents\Marvel's Spider-Man Miles Morales\<Steam id>", r"slot<n>-s.save", [(Documents, r"Marvel's Spider-Man Miles Morales\*")], ["slot*.save"], 1),
    game!("Mass Effect (2008)", FULL, r"Documents\BioWare\Mass Effect\Save", r"<name>_<nn>.MassEffectSave, <name>_AutoSave.MassEffectSave", [(Documents, r"BioWare\Mass Effect\Save")], ["*.MassEffectSave"], 1),
    game!("Mass Effect 2", FULL, r"Documents\BioWare\Mass Effect 2\Save\<Shepard's career folder>", r"Save_0001.pcsav, AutoSave.pcsav, QuickSave.pcsav, ChapterSave.pcsav", [(Documents, r"BioWare\Mass Effect 2\Save")], ["*.pcsav"], 2),
    game!("Mass Effect 3", FULL, r"Documents\BioWare\Mass Effect 3\Save\<Shepard's career folder>", r"Save_0001.pcsav, AutoSave.pcsav, QuickSave.pcsav", [(Documents, r"BioWare\Mass Effect 3\Save")], ["*.pcsav"], 2),
    game!("Mass Effect Legendary Edition (ME1)", FULL, r"Documents\BioWare\Mass Effect Legendary Edition\Save\ME1\<career folder>", r"<name>_<nn>.pcsav", [(Documents, r"BioWare\Mass Effect Legendary Edition\Save\ME1")], ["*.pcsav"], 2),
    game!("Mass Effect Legendary Edition (ME2)", FULL, r"Documents\BioWare\Mass Effect Legendary Edition\Save\ME2\<career folder>", r"Save_0001.pcsav, AutoSave.pcsav, QuickSave.pcsav", [(Documents, r"BioWare\Mass Effect Legendary Edition\Save\ME2")], ["*.pcsav"], 2),
    game!("Mass Effect Legendary Edition (ME3)", FULL, r"Documents\BioWare\Mass Effect Legendary Edition\Save\ME3\<career folder>", r"Save_0001.pcsav, AutoSave.pcsav, QuickSave.pcsav", [(Documents, r"BioWare\Mass Effect Legendary Edition\Save\ME3")], ["*.pcsav"], 2),
    game!("Mass Effect: Andromeda", FULL, r"Documents\BioWare\Mass Effect Andromeda\Save", r"Career<id>-<slot> (no extension)", [(Documents, r"BioWare\Mass Effect Andromeda\Save")], ["Career*"], 1),
    game!("Master of Magic", "Game screen: gold, mana, fame, casting skill, retorts, every spell by name and the population of your cities", r"<Steam library>\steamapps\common\Master of Magic Classic\Master of Magic Official Release (GOG: GOG Games\Master of Magic)", "SAVE1.GAM to SAVE9.GAM", [(SteamGame("Master of Magic Classic"), r"Master of Magic Official Release"), (SteamGame("Master of Magic Classic"), r""), (ProgramFilesX86, r"GOG Galaxy\Games\Master of Magic")], ["SAVE?.GAM"], 1),
    game!("Master of Orion (1993)", "Game screen: treasury, race, difficulty, the people, factories and missile bases of your colonies, ships in orbit and the money of your rivals", r"<Steam library>\steamapps\common\Master of Orion 1 (GOG: GOG Games\Master of Orion)", "SAVE1.GAM to SAVE7.GAM", [(SteamGame("Master of Orion 1"), r""), (SteamGame("Master of Orion"), r"MOO1"), (ProgramFilesX86, r"GOG Galaxy\Games\Master of Orion")], ["SAVE?.GAM"], 2),
    game!("Master of Orion II", "Game screen: each empire's treasury (BC), research points and ship range, and each colony's stored production, marines and tanks. The save has no checksum", r"<Master of Orion II folder> (Steam: <Program Files (x86)>\Steam\steamapps\common\Master of Orion 2)", r"SAVE1.GAM to SAVE10.GAM", [(ProgramFilesX86, r"Steam\steamapps\common\Master of Orion 2"), (ProgramFilesX86, r"GOG Galaxy\Games\Master of Orion 2")], ["SAVE*.GAM"], 1),
    game!("Max Payne", "Game screen: weapons carried, ammo for every weapon, grenades, Molotov cocktails and painkillers", r"Documents\Max Payne Savegames", "*.mps", [(Documents, r"Max Payne Savegames")], ["*.mps"], 1),
    game!("Max Payne 2: The Fall of Max Payne", "Game screen: weapons carried, ammo for every weapon, grenades, Molotov cocktails and painkillers", r"Documents\Max Payne 2 Savegames", "*.mp2s", [(Documents, r"Max Payne 2 Savegames")], ["*.mp2s"], 1),
    game!("MDK", "Game screen: health and the next level", r"<Steam library>\steamapps\common\MDK\Saves", "*.SAV", [(SteamGame("MDK"), "Saves")], ["*.sav"], 1),
    game!("MechCommander 2", "Game screen: C-Bills, and each pilot's rank, gunnery, piloting and kills", r"<install folder>\data\savegame", r"*.fit", [(SteamGame("MechCommander 2"), r"data\savegame")], ["*.fit"], 1),
    game!("MechWarrior 5: Mercenaries", "Game screen: C-Bills, every pilot's experience and limit in six skills, the weapons and equipment in cold storage, and your standing with each faction", r"%LOCALAPPDATA%\MW5Mercs\Saved\SaveGames\<campaign>", "<long code>.sav", [(LocalAppData, r"MW5Mercs\Saved\SaveGames")], ["*.sav"], 2),
    game!("Medal of Honor: Airborne", "Game screen: ammunition and grenades", r"Documents\EA Games\Medal of Honor Airborne(tm)\Saved", "MOHASAVEDGAME", [(Documents, r"EA Games\Medal of Honor Airborne(tm)\Saved")], ["MOHASAVEDGAME"], 1),
    game!("Medal of Honor: Allied Assault", "Game screen: health and ammo", r"<game folder>\main\save", "<level>.sav", [(ProgramFilesX86, r"EA GAMES\MOHAA\main\save"), (ProgramFilesX86, r"EA GAMES\MOHAA\mainta\save")], ["*moha*save*.sav"], 1),
    game!("Medal of Honor: Pacific Assault", "Game screen: American and Japanese ammo", r"Documents\EA Games\Medal of Honor Pacific Assault(tm)\save\<profile>", "<level>.sav", [(Documents, r"EA Games\Medal of Honor Pacific Assault(tm)\save")], ["*.sav"], 2),
    game!("Medal of Honor: Warfighter", "Game screen: kills, headshots and the door breaching tools", r"Documents\MOHW\settings", "PROF_SAVE_body", [(Documents, r"MOHW\settings")], ["PROF_SAVE_body"], 1),
    game!("Medieval Dynasty", "Game screen: health, stamina, food and water, reputation, tax, the technology points, the skill levels, the bag and the village storage by name (money is the Coin item), your villagers, recipes and the world rules", r"%LOCALAPPDATA%\Medieval_Dynasty\Saved\SaveGames", "Quicksave_<N>.sav, Autosave_<N>.sav, <name>.sav", [(LocalAppData, r"Medieval_Dynasty\Saved\SaveGames")], ["*.sav"], 1),
    game!("Mega Man Legends 2 (PlayStation)", "Game screen: Zenny, Mega Man's gear and buster parts, and the upgrade levels of the Mega Buster and every special weapon", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Mega Man X8", "Game screen: the metals of each save slot", "the game's own folder", "gamedata.wss", [(ProgramFilesX86, r"Capcom\Mega Man X8"), (ProgramFilesX86, r"Capcom\Rockman X8")], ["gamedata.wss"], 3),
    game!("Megabonk", "Game screen: silver, gold, shop upgrades, every character's XP and runs, and unlocks for characters, weapons, tomes, items and skins, plus the totals in stats.json. Saves up to version 1.0.17", r"%USERPROFILE%\AppData\LocalLow\Ved\Megabonk\Saves\CloudDir\<Steam id>", "progression.json, stats.json", [(LocalLow, r"Ved\Megabonk\Saves\CloudDir")], ["progression.json", "stats.json"], 2),
    game!("Megadimension Neptunia VII", "Game screen: credits, and each character's level, experience, HP and SP", r"Steam\userdata\<your id>\460120\remote", r"savelist<NNNN>_game.bin", [(SteamUser("460120"), "remote")], ["savelist????_game.bin"], 1),
    game!("Megadimension Neptunia VIIR", "Game screen: credits, and each character's level, experience, HP and SP", r"Steam\userdata\<your id>\774511\remote", r"savelist<NNNN>_game.bin", [(SteamUser("774511"), "remote")], ["savelist????_game.bin"], 1),
    game!("Men of Valor", "Game screen: health, ammo and mission stats", r"<Steam library>\steamapps\common\Men of Valor\Save", "<date> - <mission>.usa", [(SteamGame("Men of Valor"), r"Save")], ["*.usa"], 2),
    game!("Mercenaries 2: World in Flames", "Game screen: money, fuel and the stock of airstrikes", r"Mercenaries 2\SaveGames", r"<save name>.profile", [(Documents, r"Mercenaries 2\SaveGames")], ["*.profile"], 1),
    game!("Metal Garden", "Game screen: ammo, medkits, grenades, weapons and chapters", "the game's own folder", "save.sav", [(SteamGame("Metal Garden"), "")], ["save.sav"], 6),
    game!("Metal Gear Solid (PlayStation)", "Game screen: health, ammo and the most you can carry for every weapon, rations, medicine and the gear Snake owns", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Metal Gear Solid V: Ground Zeroes", "Game screen: the best score and best time of every mission, on normal and on hard. The save's encryption and checksum are redone on write", r"Steam\userdata\<account>\311340\remote", "MGSV_GZ_Save_Data_GL_EN0, MGSV_GZ_Save_Data_GL_EN1", [(SteamUser("311340"), "remote")], ["MGSV_GZ_Save_Data*"], 1),
    game!("Metal Gear Solid V: The Phantom Pain", MGSV, r"Steam\userdata\<account>\287700\local", r"TPP_GAME_DATA, TPP_GAME_DATA0, PERSONAL_DATA, TPP_CONFIG_DATA", [(SteamUser("287700"), "local"), (SteamUser("287700"), "remote")], ["TPP_GAME_DATA*", "PERSONAL_DATA*", "TPP_CONFIG_DATA*"], 1),
    game!("Metal Gear Solid: Snake Eater 3D (3DS, decrypted saves)", "Game screen: weapons, ammunition, items and medical supplies", "The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", "<save name> (20,768 bytes)", [(AppData, r"Citra\sdmc")], ["*Snake Eater 3D*"], 4),
    game!("Metal Slug Tactics", "Game screen: credits, which characters and weapons are unlocked, loadouts, prestige and tokens", r"%USERPROFILE%\AppData\LocalLow\Leikir Studio\Metal Slug Tactics\Save", "Macro", [(LocalLow, r"Leikir Studio\Metal Slug Tactics\Save\Profile*")], ["Macro*"], 2),
    game!("Metro 2033 Redux", METRO, r"Documents\4A Games\Metro 2033\<account>", r"game save files", [(Documents, r"4A Games\Metro 2033\*"), (Documents, r"4A Games\Metro Redux\*")], ["*"], 1),
    game!("Metro Exodus", METRO, r"Steam\userdata\<account>\412020\remote (and its game<n> folders)", r"m3_auto_save, m3_quick_save, m3_<level>.player", [(SteamUser("412020"), r"remote"), (SteamUser("412020"), r"remote\*")], ["m3_*"], 1),
    game!("Metro: Last Light Redux", METRO, r"Documents\4A Games\Metro Last Light\<account>", r"game save files", [(Documents, r"4A Games\Metro Last Light\*")], ["*"], 1),
    game!("Metroid Dread (Switch)", "Game screen: energy, missiles and Power Bombs with their maximums, suits, beams, missiles and every other ability, and play time", SWITCH_FOLDER, "common.bmssv in a profile folder (title id 010093801237C000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["common.bmssv"], 4),
    game!("Mewgenics", "Game screen: house gold and food, adventure coins and food, the current day and the save's completion percentage from the SQLite save's properties table (the cats' own data stays packed and is kept as it is)", r"%APPDATA%\Glaiel Games\Mewgenics\<Steam id>\saves", r"steamcampaign01.sav", [(AppData, r"Glaiel Games\Mewgenics")], ["steamcampaign*.sav"], 3),
    game!("Miasma Chronicles", "Game screen: plastic, what each trader can pay, and the level, stat points and hit points of the squad", r"%LOCALAPPDATA%\Miasma\Saved\SaveGames\Session1", r"Slot1.sav", [(LocalAppData, r"Miasma\Saved\SaveGames\*")], ["Slot*.sav"], 1),
    game!("Miasmata", "Game screen: needs, medicine and the canteen in every save", r"%APPDATA%\IonFx\Miasmata", "saves.dat", [(AppData, r"IonFx\Miasmata")], ["saves.dat"], 1),
    game!("Middle-earth: Shadow of War", "Game screen: the game's lifetime statistics (Mirian and skill points earned, highest level, quests, gear, kills of every enemy kind, how you kill, orcs branded, dominated and recruited). The save is decrypted with the user id in its file name and encrypted again with its checksum written; your current Mirian, XP, gear and orcs are not mapped yet", r"Steam\userdata\<account>\356190\remote (or %LOCALAPPDATA%\WB Games\Shadow of War)", r"<user id>_ShadowOfWar.sav (the _1 to _5 files are the game's own backups)", [(SteamUser("356190"), "remote"), (LocalAppData, r"WB Games\Shadow of War")], ["*_ShadowOfWar.sav"], 1),
    game!("Midnight Fight Express", "Game screen: money, skill points and level", r"Steam\userdata\<your id>\1390410\remote", r"MFEGameSaveData.dat", [(SteamUser("1390410"), "remote")], ["MFEGameSaveData.dat"], 1),
    game!("Might & Magic Heroes VII", "Game screen: gold and resources, and each of your heroes' experience, skill points, attributes, mana and army", r"Documents\My Games\Might & Magic Heroes VII\MMH7Game\Savegames", r"your .sav files", [(Documents, r"My Games\Might & Magic Heroes VII\MMH7Game\Savegames")], ["*.sav", "*.save"], 1),
    game!("Might and Magic II: Gates to Another World", "Game screen: level, experience, attributes, gold, gems, food and every item of your characters by name", r"<install folder> (GOG: GOG Games\Might and Magic 2)", "ROSTER.DAT", [(ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 2"), (ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic")], ["ROSTER.DAT"], 2),
    game!("Might and Magic IX: Writ of Fate", "Game screen: gold, levels, experience, attributes, all 23 skills and 48 spells, and every item in the backpacks by name", r"<install folder>\SaveGames (GOG: GOG Games\Might and Magic 9)", "<name>.HDR", [(ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 9\SaveGames"), (ProgramFilesX86, r"3DO\Might and Magic IX\SaveGames")], ["*.HDR"], 1),
    game!("Might and Magic VI: The Mandate of Heaven", "Game screen: gold, food, skill points, attributes, resistances, skills and spells", r"<game folder>\Saves (GOG: C:\GOG Games\Might and Magic 6\Saves)", "<save name>.mm6", [(ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 6\Saves"), (ProgramFilesX86, r"Steam\steamapps\common\Might and Magic 6\Saves")], ["*.mm6"], 1),
    game!("Might and Magic VII: For Blood and Honor", "Game screen: gold, food, alignment and fines, each party member's class, level, experience, skill points, health, spell points, attributes and resistances, every skill's level and rank, and which spells are learned", r"<game folder>\Saves (GOG: C:\GOG Games\Might and Magic 7\Saves)", "<save name>.mm7", [(ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 7\Saves"), (ProgramFilesX86, r"Steam\steamapps\common\Might and Magic 7\Saves")], ["*.mm7"], 1),
    game!("Might and Magic VIII: Day of the Destroyer", "Game screen: gold, food, skill points, attributes, resistances, skills and spells", r"<game folder>\Saves (GOG: C:\GOG Games\Might and Magic 8\Saves)", "<save name>.dod", [(ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 8\Saves"), (ProgramFilesX86, r"Steam\steamapps\common\Might and Magic 8\Saves")], ["*.dod"], 1),
    game!("Might and Magic: Secret of the Inner Sanctum", "Game screen: level, experience, attributes, gold, gems, food and every item of your characters by name", r"<install folder> (GOG: GOG Games\Might and Magic 1)", "ROSTER.DTA", [(ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 1"), (ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic")], ["ROSTER.DTA"], 2),
    game!("Might and Magic: World of Xeen", "Game screen: gold, gems, food, the bank, and each character's level, experience, attributes, conditions and items", r"<install folder> (GOG: GOG Games\Might and Magic 4-5)", "DARK*.SAV, XEEN*.SAV", [(ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 4-5"), (ProgramFilesX86, r"GOG Galaxy\Games\Might and Magic 4-5 - World of Xeen")], ["DARK*.SAV", "XEEN*.SAV"], 2),
    game!("Mindustry", "Game screen: the items your team's core holds", r"%APPDATA%\Mindustry\saves", "<N>.msav, sector-<planet>-<N>.msav", [(AppData, r"Mindustry\saves"), (SteamGame("Mindustry"), "saves")], ["*.msav"], 1),
    game!("Minecraft (Java Edition)", MINECRAFT, r"%APPDATA%\.minecraft\saves\<world>", r"level.dat (and region\*.mca)", [(AppData, r".minecraft\saves")], ["level.dat"], 2),
    game!("Minecraft Dungeons", "Game screen: level, emeralds, gold and Eyes of Ender, the gear you wear, and every weapon, armor and artifact by name, with rarity, power, enchantments and gilding to change and items to add", r"%USERPROFILE%\Saved Games\Mojang Studios\Dungeons\<id>\Players\Active", "<hero id>.dat (decrypted, and encrypted again on save)", [(SavedGames, r"Mojang Studios\Dungeons")], ["*.dat"], 4),
    game!("Minecraft Dungeons II", "Game screen: emeralds, Echo Shards, level and the town merchants, the twelve gear slots, and every weapon, armor piece, artifact, talisman and enchantment book by name, with rarity, power, effects and enchantment to change and items to add", r"%LOCALAPPDATA%\Dungeons2\Saved\SaveGames", r"Character<id>.sav", [(LocalAppData, r"Dungeons2\Saved\SaveGames")], ["Character*.sav"], 2),
    game!("Minit", "Game screen: coins, extra hearts, tentacles, runs and new game plus of all three slots, and Mary's mode", r"%LOCALAPPDATA%\minitGMS2\minitSaves", r"minit_v1.sav", [(LocalAppData, r"minitGMS2\minitSaves")], ["minit_v1.sav"], 1),
    game!("Minoria", "Game screen: money, level, experience, maximum health and the attack and defense figures", r"%USERPROFILE%\AppData\LocalLow\BOMBSERVICE\Minoria\saves", r"save0.sav", [(LocalLow, r"BOMBSERVICE\Minoria\saves")], ["save?.sav"], 1),
    game!("Miraculous: Rise of the Sphinx (Switch)", "Game screen: money, macaroons and the upgrades of Ladybug and Cat Noir", SWITCH_FOLDER, "gamedata.bin (title id 0100D06015B58000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["gamedata.bin"], 4),
    game!("MISERY", "Game screen: every player's health, hunger, thirst and carried items, and the world's hunger, thirst and stamina rates", r"%LOCALAPPDATA%\MISERY\Saved\SaveGames", r"<world name>.sav", [(LocalAppData, r"MISERY\Saved\SaveGames")], ["*.sav"], 1),
    game!("Mist Survival", "Game screen: health, stamina, the day, and everything in the backpack and quick slots", r"%LOCALAPPDATA%\Mist21\Saved\SaveGames", r"MST.sav", [(LocalAppData, r"Mist21\Saved\SaveGames")], ["MST.sav"], 1),
    game!("Momodora: Reverie Under the Moonlight", "Game screen: munny, health, and the active and passive items by name", r"%LOCALAPPDATA%\MomodoraRUtM", r"slot1.sav", [(LocalAppData, "MomodoraRUtM")], ["slot?.sav"], 1),
    game!("Mon Bazou", "Game screen: cash, the player's meters, the clock, the sugar shack, bills and fuel (marguerite.txt), and the fuel, distance and plate of every vehicle (braaaap.txt)", r"%USERPROFILE%\AppData\LocalLow\<company>\Mon Bazou\<profile>\<save>", r"marguerite.txt, braaaap.txt (vehicles), blopblop.txt (parts), lyne.txt (garden)", [(LocalLow, r"*\Mon Bazou")], ["*.txt"], 3),
    game!("Monster Bash", "Game screen: lives and score", "<game folder>", "SAVE<number>.MB1", [(SteamGame("Monster Bash"), "")], ["save*.mb[1-3]"], 1),
    game!("Monster Energy Supercross - The Official Videogame 2", "Game screen: credits, prestige, and career reputation and experience", r"%LOCALAPPDATA%\supercross2\Saved\SaveGames", r"PlayerProfile.sav", [(LocalAppData, r"supercross2\Saved\SaveGames")], ["PlayerProfile.sav", "Career.sav"], 1),
    game!("Monster Hunter Generations Ultimate (Switch)", "Game screen: for every hunter the Hunter Rank, zenny, Wycademy and village points, play time, the item box by name with a Max crafting materials button, talismans with only the skills and points the game can give, and Palico levels", SWITCH_FOLDER, "system (title id 0100770008DD8000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["system"], 4),
    game!("Monster Hunter Rise", "Game screen: zenny, Kamura Points, Hunter Rank, Master Rank and Anomaly Research level with their points, the item box by name with items you can add and a Max crafting materials button, pouch counts, armour upgrade levels, the decoration box and the charms in the equipment box, which you can also add. Encrypted saves open with your Steam account; saves from before the 2023 update open without it", r"Steam\userdata\<account>\1446780\remote\win64_save", "data001Slot.bin … data003Slot.bin", [(SteamUser("1446780"), r"remote\win64_save")], ["data00*Slot.bin"], 1),
    game!("Monster Hunter Stories 3: Twisted Reflection", "Game screen: the rider's experience, Bronze, Silver and Gold Points, battle items, materials and trade goods by name, and every Monstie's experience and friendship", r"Steam\userdata\<account>\2852190\remote\win64_save", "data*.bin", [(SteamUser("2852190"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Monster Hunter Wilds", "Game screen: each hunter's zenny, Guild Points and Hunter Rank points, the item box by name with items you can add, pouch counts, and the decorations each hunter owns, which you can also add. Encrypted saves open with your Steam account", r"Steam\userdata\<account>\2246340\remote\win64_save", "data*.bin", [(SteamUser("2246340"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Monster Hunter: World", "Game screen: each hunter's zenny and research points, the stacks in the item, ammo, material and decoration boxes, and the item and ammo pouches, from SAVEDATA1000. Only saves from before Iceborne open; saves written since Iceborne are not supported yet", r"Steam\userdata\<account>\582010\remote", "SAVEDATA1000", [(SteamUser("582010"), "remote")], ["SAVEDATA1000"], 1),
    game!("Monster Outbreak", "Game screen: coins and totals", r"%APPDATA%\MonsterOutbreak\saves", r"save_1.dat", [(AppData, r"MonsterOutbreak\saves")], ["save_?.dat"], 1),
    game!("Monster Sanctuary", "Game screen: gold, items by name, items and eggs you can add, and the level, experience and skill points of every monster you keep", r"%USERPROFILE%\Documents\My Games\Monster Sanctuary\<user id>", r"Savegame1.dat", [(Documents, r"My Games\Monster Sanctuary\*")], ["Savegame*.dat"], 1),
    game!("Monster Train", "Game screen: Covenant levels, clan levels, and the clans, cards and artifacts you have; in a run's save, the gold, the Pyre's health, pact shards and every card in the deck", r"%USERPROFILE%\AppData\LocalLow\Shiny Shoe\MonsterTrain", r"metagameSave.json, saves\save-singlePlayer.json", [(LocalLow, r"Shiny Shoe\MonsterTrain"), (LocalLow, r"Shiny Shoe\MonsterTrain\saves")], ["metagameSave*.json", "save-*.json"], 1),
    game!("Monster Train 2", "Game screen: Covenant levels, clan levels, and the clans, Pyre Hearts, souls, cards and artifacts you have; in a run's save, the gold, the Pyre's health, the dragon's hoard and every card in the deck", r"%USERPROFILE%\AppData\LocalLow\Shiny Shoe\MonsterTrain2", r"metagameSave.json, saves\save-singlePlayer.json", [(LocalLow, r"Shiny Shoe\MonsterTrain2"), (LocalLow, r"Shiny Shoe\MonsterTrain2\saves")], ["metagameSave*.json", "save-*.json"], 1),
    game!("Moonlighter", "Game screen: Will's gold, days passed, the banker's invested money, and the backpack and equipped items by name with their counts and enchantment levels. Has a Max crafting materials button", r"%USERPROFILE%\AppData\LocalLow\11BitStudios\Moonlighter", "gameslot (one file per save slot)", [(LocalLow, r"11BitStudios\Moonlighter")], ["gameslot*"], 1),
    game!("Morbid: The Seven Acolytes", "Game screen: experience, skill points, sanity, potions and the level of every blessing", r"%LOCALAPPDATA%\Morbid\savegame", r"profile0.msav", [(LocalAppData, r"Morbid\savegame")], ["profile?.msav"], 1),
    game!("Mortal Shell", "Game screen: Tar, the shell points of each shell, max health, deaths, New Game+ level, the Storm Mode run's Tar and Glimpses, and the count of each consumable item by the game's item code", r"Documents\My Games\MortalShell\Dungeonhaven\Saved\SaveGames", "GPData_<slot>.sav", [(Documents, r"My Games\MortalShell\Dungeonhaven\Saved\SaveGames")], ["GPData_*.sav"], 1),
    game!("Mortal Shell II", "Game screen: Gold, Gloom and Glimpses, their lifetime totals, every item's count, unlocked shells, weapons and seals, and weapon and tarstone levels", r"%LOCALAPPDATA%\MortalShell2\Saved\SaveGames", "WorldState_<n>.sav", [(LocalAppData, r"MortalShell2\Saved\SaveGames")], ["WorldState_*.sav"], 1),
    game!("MOTHERGUNSHIP", "Game screen: coins, experience, stash boxes and enemies killed", r"%LOCALAPPDATA%\TowerOfGuns2\Saved\SaveGames", r"PlayerProfile.sav", [(LocalAppData, r"TowerOfGuns2\Saved\SaveGames")], ["PlayerProfile.sav"], 1),
    game!("Moto Racer 4", "Game screen: the bike upgrades of every rider and challenge stars", r"%LOCALAPPDATA%\MR4\Saved\SaveGames", r"Game_0.sav", [(LocalAppData, r"MR4\Saved\SaveGames")], ["Game_?.sav"], 1),
    game!("MotoGP 20", "Game screen: credits, reputation, development points and historic mode money", r"%LOCALAPPDATA%\motogp20\Saved\SaveGames", r"CAREER.sav", [(LocalAppData, r"motogp20\Saved\SaveGames")], ["CAREER.sav", "PlayerProfile.sav"], 1),
    game!("Motor Rock", "Game screen: money and points", r"<install folder>\Profile", r"profile<N>.xml", [(SteamGame("Motor Rock"), "Profile")], ["profile*.xml"], 1),
    game!("MotorM4X", "Game screen: money, stars, and the fuel and damage of your cars", r"Documents\Motorm4x", r"player.xml", [(Documents, "Motorm4x")], ["player.xml"], 1),
    game!("Mount & Blade", "Game screen: gold, experience, attributes, skills, companions and troops", r"Documents\Mount&Blade Savegames\Native", "sg00.sav", [(Documents, r"Mount&Blade Savegames\*")], ["sg*.sav"], 1),
    game!("Mount & Blade: Warband", "Game screen: gold, experience, unspent points, attributes, weapon proficiencies and skills of your character and the heroes in your party, your party's troops, wounded and prisoners, and your inventory, changed in place (items, troops and companions named for the Native module). The whole save is read and must end where its records do", r"Documents\Mount&Blade Warband Savegames\<module> (Native for the base game)", "sg00.sav … sg08.sav", [(Documents, "Mount&Blade Warband Savegames\\*")], ["sg*.sav"], 1),
    game!("Mount & Blade: With Fire & Sword", "Game screen: gold, experience, unspent points, attributes, weapon proficiencies and skills of your character and the heroes in your party, your party's troops, wounded and prisoners, and your inventory, with items and troops by name", r"Documents\Mount&Blade With Fire and Sword\Savegames\<module>", "sg00.sav … sg08.sav", [(Documents, r"Mount&Blade With Fire and Sword\Savegames\*"), (Documents, r"Mount&Blade With Fire and Sword\Savegames")], ["sg*.sav"], 1),
    game!("Mr. Prepper", "Game screen: the day, the workbench level and the count of every item in the backpack and boxes", r"<install folder>\Saves", r"<name>.prp", [(SteamGame("MrPrepper"), "Saves")], ["*.prp", "*.sav"], 1),
    game!("Muramasa: The Demon Blade (Wii, decrypted save.dat)", "Game screen: level, Mon, spirit, souls and every item, accessory and book of Kisuke and Momohime, and the difficulty, for all five slots", WII_FOLDER, r"save.dat", [(AppData, r"Dolphin Emulator\Wii\title\00010000"), (Documents, r"Dolphin Emulator\Wii\title\00010000")], ["*Muramasa*save.dat"], 5),
    game!("Murder by Numbers", "Game screen: the score of the case", r"%USERPROFILE%\AppData\LocalLow\Mediatonic\Murder by Numbers", r"save<number>.txt", [(LocalLow, r"Mediatonic\Murder by Numbers")], ["save?.txt"], 1),
    game!("Muse Dash", "Game screen: experience and the pieces won for every character and elfin", r"%LOCALAPPDATA%\Steam\MuseDash", "<number>MuseDashSaves.sav", [(LocalAppData, r"Steam\MuseDash")], ["*MuseDashSaves.sav"], 1),
    game!("Must Dash Amigos (Switch)", "Game screen: money and unlocked outfits", SWITCH_FOLDER, "mda (title id 0100F6000EAA8000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["mda"], 4),
    game!("Mutant Year Zero: Road to Eden", "Game screen: scrap, weapon parts and medpacks, the Ark's artifact points, population and levels, the squad level, each squad member's health, sanity and mutation points, and the places on the map you know and can travel to", r"%LOCALAPPDATA%\ZoneUE4\Saved\SaveGames\Session<N>", "Slot<N>.sav, Autosave.sav", [(LocalAppData, r"ZoneUE4\Saved\SaveGames")], ["Slot*.sav", "Autosave.sav"], 2),
    game!("My Friendly Neighborhood", "Game screen: health, loaded ammo and maps (intData), the items you carry (stringData), cheat tapes and unlocks (permData)", r"%USERPROFILE%\AppData\LocalLow\John Szymanski\My Friendly Neighborhood", r"intData.txt, stringData.txt or permData.txt", [(LocalLow, r"John Szymanski\My Friendly Neighborhood"), (LocalLow, r"John Szymanski\My Friendly Neighborhood\*"), (LocalLow, r"John Szymanski\My Friendly Neighborhood\*\*")], ["*intData*.txt", "*stringData*.txt", "*permData*.txt"], 1),
    game!("My Garage", "Game screen: money, your needs and the clock", r"AppData\LocalLow\Viking\My Garage", r"save.dat", [(LocalLow, r"Viking\My Garage")], ["save.dat"], 2),
    game!("My Hero One's Justice", "Game screen: cash", r"%LOCALAPPDATA%\BANDAI NAMCO Entertainment\My Hero Ones Justice\Saved\SaveGames\<id>", r"systemdata.sav", [(LocalAppData, r"BANDAI NAMCO Entertainment\My Hero Ones Justice\Saved\SaveGames\*")], ["systemdata*.sav"], 1),
    game!("My Hero One's Justice 2", "Game screen: hero coins", r"%LOCALAPPDATA%\BANDAI NAMCO Entertainment\My Hero Ones Justice 2\Saved\SaveGames\<id>", r"systemdata*.sav", [(LocalAppData, r"BANDAI NAMCO Entertainment\My Hero Ones Justice 2\Saved\SaveGames\*")], ["systemdata*.sav"], 1),
    game!("My Summer Car", "Game screen: money, needs and bills, the Satsuma's fluids, wear, tuning and bolts, the fuel of the other vehicles, and the keys", r"%USERPROFILE%\AppData\LocalLow\Amistech\My Summer Car", "defaultES2File.txt, items.txt", [(LocalLow, r"Amistech\My Summer Car")], ["defaultES2File.txt", "items.txt"], 1),
    game!("My Time at Sandrock", "Game screen: gols and the counts of materials, food and ammo in the bag", r"Steam\userdata\<account>\1084600\remote", "*.save", [(SteamUser("1084600"), "remote")], ["*.save"], 1),
    game!("My Winter Car", "Game screen: money, bank account, hunger, thirst, fatigue, bills and fuel", r"%USERPROFILE%\AppData\LocalLow\Amistech\My Winter Car", "savefile.txt", [(LocalLow, r"Amistech\My Winter Car")], ["savefile.txt"], 1),
    game!("Myst", "Game screen: red and blue pages, the page in hand and the marker switches", r"%APPDATA%\ScummVM\Saved games", "myst-001.mys …", [(AppData, r"ScummVM\Saved games")], ["myst-*.mys"], 1),
    game!("Myst III: Exile", "Game screen: the books and pages you carry, play time and zip mode", r"<install folder>\SAVEGAME", "<name>.M3S", [(ProgramFilesX86, r"GOG Galaxy\Games\Myst 3 Exile\SAVEGAME")], ["*.m3s"], 1),
    game!("Myst IV: Revelation", "Game screen: solved puzzles, open doors and how far the story is", r"<install folder>\save", "<date>.m4s", [(ProgramFilesX86, r"GOG Galaxy\Games\Myst 4 Revelation\save")], ["*.m4s"], 1),
    game!("Mystic Quest (SNES, emulator saves)", "Game screen: for each of the three slots money, and the hero's and partner's level, experience, HP and spell charges. Each slot's checksum is kept right", SNES_FOLDER, r"<ROM name>.srm (8 KiB)", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Mystic Quest*.srm", "*Mystic Quest*.sav"], 3),
    game!("Mystical Ninja Starring Goemon (N64, emulator saves)", "Game screen: per slot ryo, play time, food, headwear and bodywear, fortune doll pieces, fish, keys, each character's unlock, weapon level and items, the key and miracle items, and every castle's map and boss. Each slot's CRC is made again on save", N64_FOLDER, r"<ROM name>.mpk (Controller Pak)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Goemon*.mpk", "*Goemon*.srm"], 3),
    game!("N.E.R.O.: Nothing Ever Remains Obscure", "Game screen: the current chapter and how many chapters are open", r"Steam\userdata\<user>\377480", "NERO_GameSaveFile.dat", [(SteamUser("377480"), "")], ["NERO_GameSaveFile.dat"], 3),
    game!("Nancy Drew: Message in a Haunted Mansion", "Game screen: which puzzles are solved, with the play time shown", r"<install folder>\save", "NANSTD0.SAV …", [(SteamGame("Nancy Drew Message in a Haunted Mansion"), "save")], ["NANSTD?.SAV"], 1),
    game!("Nancy Drew: Stay Tuned for Danger", "Game screen: which puzzles are solved, with the play time shown", r"<install folder>\save", "NANSTD0.SAV …", [(SteamGame("Nancy Drew Stay Tuned for Danger"), "save")], ["NANSTD?.SAV"], 1),
    game!("Nancy Drew: Treasure in the Royal Tower", "Game screen: which puzzles are solved, with the play time shown", r"<install folder>\Save", "NANSTD0.SAV …", [(SteamGame("Nancy Drew Treasure in the Royal Tower"), "Save")], ["NANSTD?.SAV"], 1),
    game!("Naninovel games", "Game screen: the story's variables (numbers, on/off flags and texts) and what the game's own parts keep, with a filter; the file every save shares also unlocks the gallery and the endings", r"%USERPROFILE%\AppData\LocalLow\<company>\<game>\Saves", "GameSave001.nson, GlobalSave.nson", [(LocalLow, r"*\*\Saves")], ["GameSave*.nson", "GameSave*.json", "GameQuickSave*.nson", "GameQuickSave*.json", "GlobalSave.nson", "GlobalSave.json"], 1),
    game!("Napoleon: Total War", "Game screen: every nation's treasury, the men and experience of your units, and your research points", r"%APPDATA%\The Creative Assembly\Napoleon\save_games", r"<name>.save", [(AppData, r"The Creative Assembly\Napoleon\save_games")], ["*.save"], 1),
    game!("Narita Boy", "Game screen: health, every ability and the keys you carry in all three slots", r"%USERPROFILE%\AppData\LocalLow\StudioKoba\Narita Boy", "SaveGame.nb", [(LocalLow, r"StudioKoba\Narita Boy\SaveData"), (LocalLow, r"StudioKoba\Narita Boy\*\SaveData")], ["SaveGame.nb"], 1),
    game!("Naruto to Boruto: Shinobi Striker", "Game screen: scrolls and rank points", r"%LOCALAPPDATA%\NARUTO TO BORUTO SHINOBI STRIKER\Saved\SaveGames", "Customize_v002.sav", [(LocalAppData, r"NARUTO TO BORUTO SHINOBI STRIKER\Saved\SaveGames")], ["Customize_v002.sav"], 2),
    game!("NBA 2K Playgrounds 2", "Game screen: Baller Bucks, Golden Bucks and experience", r"%LOCALAPPDATA%\NBAPlaygrounds2\Saved\SaveGames", r"NBA2KPlaygrounds2.sav", [(LocalAppData, r"NBAPlaygrounds2\Saved\SaveGames")], ["NBA2KPlaygrounds2.sav"], 1),
    game!("NBA 2K10", "Game screen: every player's height, weight and ratings", r"%APPDATA%\2K Sports\NBA 2K10\Saves", r"your .ROS, .FXG and .CMG files", [(AppData, r"2K Sports\NBA 2K10\Saves")], ["*.ROS", "*.FXG", "*.CMG"], 1),
    game!("NBA 2K12", "Game screen: every player's height, weight and ratings", r"%APPDATA%\2K Sports\NBA 2K12\Saves", r"your .ROS, .FXG and .CMG files", [(AppData, r"2K Sports\NBA 2K12\Saves")], ["*.ROS", "*.FXG", "*.CMG"], 1),
    game!("NBA 2K13", "Game screen: every player's height, weight, ratings, position, number and signature skills", r"%APPDATA%\2K Sports\NBA 2K13\Saves", r"your .ROS, .FXG and .CMG files", [(AppData, r"2K Sports\NBA 2K13\Saves")], ["*.ROS", "*.FXG", "*.CMG"], 1),
    game!("NBA 2K9", "Game screen: every player's height, weight and ratings", r"%APPDATA%\2K Sports\NBA 2K9\Saves", r"your .ROS, .FXG and .CMG files", [(AppData, r"2K Sports\NBA 2K9\Saves")], ["*.ROS", "*.FXG", "*.CMG"], 1),
    game!("Necesse", "Game screen: a character's health and mana, everything they carry by name with its amount, and items to add", r"%APPDATA%\Necesse\saves\characters, or saves\<world>\players", r"<name>.dat, <id>.dat", [(AppData, r"Necesse\saves")], ["*.dat"], 1),
    game!("Necromunda: Hired Gun", "Game screen: credits, level, experience, stimms, grenades, augmetics and their modules, and each faction's reputation", r"%LOCALAPPDATA%\Streumon\Necromunda\Saved\SaveGames", r"Campaign1.sav", [(LocalAppData, r"Streumon\Necromunda\Saved\SaveGames")], ["Campaign*.sav"], 1),
    game!("Necrosmith", "Game screen: the gold you spend between runs", r"Documents\Alawar\Necrosmith\Saves", r"<N>.save", [(Documents, r"Alawar\Necrosmith\Saves")], ["*.save"], 1),
    game!("NecroVision: Lost Company", "Game screen: health, armor and ammo", r"<Steam library>\steamapps\common\NecroVisioN Lost Company\Profiles", r"<profile>\SaveGames\<number>\Save.dat", [(SteamGame("NecroVisioN Lost Company"), "Profiles")], ["*/SaveGames/*/Save.dat"], 2),
    game!("Need for Speed: Carbon", "Game screen: the cash of your career", r"Documents\NFS Carbon\<profile>", "<profile>", [(Documents, r"NFS Carbon")], ["*"], 2),
    game!("Need for Speed: Most Wanted (2005)", "Game screen: money, bounty and offenses (PC and PlayStation 2). On PC also every car's bounty, heat level, upgrades and Junkman parts, and the reward markers", r"Program Files (x86)\EA GAMES\Need for Speed Most Wanted\SAVE\<profile>", "<profile>", [(ProgramFilesX86, r"EA GAMES\Need for Speed Most Wanted\SAVE"), (ProgramFilesX86, r"Electronic Arts\Need for Speed Most Wanted\SAVE"), (LocalAppData, r"VirtualStore\Program Files (x86)\EA GAMES\Need for Speed Most Wanted\SAVE"), (Documents, r"NFS Most Wanted")], ["*"], 3),
    game!("Need for Speed: Underground", "Game screen: money", r"C:\ProgramData\NFS Underground", "<profile>.ugd", [(ProgramData, "NFS Underground"), (LocalAppData, "NFS Underground"), (Documents, "NFS Underground")], ["*.ugd"], 1),
    game!("Need for Speed: Underground 2", "Game screen: money and driver name of a career profile file (the PC game); the file's three checksums are made again on save, and the career stage is shown", r"Program Files (x86)\EA GAMES\Need for Speed Underground 2\<profile>", "<profile>", [(Documents, r"NFS Underground 2"), (ProgramFilesX86, r"EA GAMES\Need for Speed Underground 2"), (LocalAppData, r"VirtualStore\Program Files (x86)\EA GAMES\Need for Speed Underground 2"), (LocalAppData, r"NFS Underground 2")], ["*"], 3),
    game!("Neighbours back From Hell", "Game screen: the best coins, best score and tries of every episode", r"%APPDATA%\Neighbours back From Hell", r"savegame.sav", [(AppData, "Neighbours back From Hell")], ["savegame.sav"], 1),
    game!("Neighbours From Hell", "Game screen: the state and rating of every episode", "<install folder>", "userdata.ngh", [(SteamGame("Neighbours From Hell"), "")], ["userdata.ngh"], 1),
    game!("Neon White", "Game screen: insight with every character and the gifts you can give them", r"AppData\LocalLow\Little Flag Software, LLC\Neon White", r"savedata.dat", [(LocalLow, r"Little Flag Software, LLC\Neon White")], ["savedata.dat"], 2),
    game!("Neoverse", "Game screen: NEO coins, and the gold and skill points of the current run", r"Steam\userdata\<your id>\994220\remote", r"neoverse_data", [(SteamUser("994220"), "remote")], ["neoverse_data"], 1),
    game!("Neverend", "Game screen: money, experience, health, attributes and weapon skills", r"<install folder>", r"<date>.sav", [(ProgramFilesX86, r"Neverend")], ["*.sav"], 3),
    game!("Neverwinter Nights 2", "Game screen: gold, experience, ability scores, hit points, alignment, skills and item stack sizes of a character file, for new games and playing online. A saved game keeps its own copy of the character", r"Documents\Neverwinter Nights 2\localvault", "<name>.bic", [(Documents, r"Neverwinter Nights 2\localvault")], ["*.bic"], 1),
    game!("Neverwinter Nights: Enhanced Edition", "Game screen: gold, experience, ability scores, hit points, alignment, skills and item stack sizes of the player (the module .sav, with player.bic kept in step) or a vault character (.bic).", r"Documents\Neverwinter Nights\saves\<nnnnnn> - <name> (characters: Documents\Neverwinter Nights\localvault)", r"<Module>.sav (the player as the game loads it), player.bic, localvault\*.bic", [(Documents, r"Neverwinter Nights\saves"), (Documents, r"Neverwinter Nights\localvault")], ["*.sav", "*.bic"], 2),
    game!("New Super Lucky's Tale", "Game screen: coins, lives and points", r"<install folder>\nslt_Data\SavesDir", r"SaveFile", [(SteamGame("New Super Lucky's Tale"), r"nslt_Data\SavesDir")], ["SaveFile"], 2),
    game!("Ni no Kuni II: Revenant Kingdom", "Game screen: guilders, kingsguilders and tokens, difficulty, each party member's experience, HP and MP, and all 554 remedies, sweets, meals, ingredients and materials by name, with a Max crafting materials button", r"Steam\userdata\<account>\589360\remote", r"USERDATA00\data.bin … USERDATA31\data.bin, AUTOSAVE\data.bin", [(SteamUser("589360"), "remote")], ["data.bin"], 2),
    game!("Ni no Kuni: Wrath of the White Witch Remastered", "Game screen: each character's and familiar's level, HP, MP and six stats", r"Steam\userdata\<account>\798460\remote", "savedata00, savedata01, …", [(SteamUser("798460"), "remote")], ["savedata*"], 1),
    game!("Nickelodeon Kart Racers 3: Slime Speedway", "Game screen: currency earned and spent, and slime tokens", r"%LOCALAPPDATA%\Nor\Saved\SaveGames", r"NorGame.sav", [(LocalAppData, r"Nor\Saved\SaveGames")], ["NorGame.sav"], 1),
    game!("NieR Replicant ver.1.22474487139...", "Game screen: health, level, experience and money of each used slot, every weapon and its level, recovery items, seeds, crops, bait, fish and materials, with a Max crafting materials button (99 each)", r"Documents\My Games\NieR Replicant ver.1.22474487139...\Steam\<account>", r"GAMEDATA", [(Documents, r"My Games\NieR Replicant ver.1.22474487139...\Steam")], ["GAMEDATA"], 2),
    game!("NieR:Automata", "Game screen: money, experience (with the level it gives), every item and material by name, weapons and their levels, plug-in chips, and Max crafting materials", r"Documents\My Games\NieR_Automata", r"SlotData_0.dat … SlotData_2.dat (one per slot)", [(Documents, r"My Games\NieR_Automata")], ["SlotData_*.dat"], 1),
    game!("Night Swarm", "Game screen: currencies and rune levels", r"AppData\LocalLow", "prefs.dat", [(LocalLow, "Fubu Games")], ["prefs.dat"], 3),
    game!("Nine Sols", "Game screen: gold, level, experience, skill points left, the death count and the ending flags from flags.sav (raw deflate over MessagePack; gold, level, experience and skill points are changed in both places the game keeps them, and the rest is rewritten byte for byte)", r"%USERPROFILE%\AppData\LocalLow\RedCandleGames\NineSols\saveslot<n>", "flags.sav (the .bak files are the game's backups)", [(LocalLow, r"RedCandleGames\NineSols")], ["flags.sav"], 2),
    game!("Ninja Gaiden 4", "Game screen: NinjaCoin, weapon EXP and items", r"%LOCALAPPDATA%\NINJAGAIDEN4", "SlotData_<slot>.dat", [(LocalAppData, "NINJAGAIDEN4")], ["SlotData_*.dat"], 3),
    game!("Ninja Gaiden Sigma", "Game screen: essence", r"%USERPROFILE%\Documents\KoeiTecmo\NINJAGAIDENSIGMA\<id>\SAVEPOINT", "<number>_SAVEDATA.DAT", [(Documents, r"KoeiTecmo\NINJAGAIDENSIGMA")], ["*_SAVEDATA.DAT"], 1),
    game!("Ninja Gaiden Sigma 2", "Game screen: essence", r"%USERPROFILE%\Documents\KoeiTecmo\NINJAGAIDENSIGMA2\<id>\STORYSAV", "STORYSAVE_<number>.DAT", [(Documents, r"KoeiTecmo\NINJAGAIDENSIGMA2")], ["STORYSAV*.DAT", "CHAPSSAVE_*.DAT"], 1),
    game!("Nioh 2", "Game screen: amrita, gold, level, the eight attributes and the experience of each weapon, ninjutsu and onmyo proficiency. Items are listed by name. You can change how many consumables, smithing materials and ammunition you have, and the level, familiarity and effects of your gear. Edit offline only", r"Documents\KoeiTecmo\NIOH2\Savedata\<Steam id>\SAVEDATA00", "SAVEDATA.BIN (one folder per slot)", [(Documents, r"KoeiTecmo\NIOH2")], ["SAVEDATA.BIN"], 4),
    game!("Nioh 3", "Game screen: amrita, gold, the seven attributes, and every item by name: the counts of consumables and materials can be changed, gear is listed with its level. The save is decrypted, its checksum made again and encrypted again. Edit offline only", r"Documents\KoeiTecmo\NIOH3\Savedata\<Steam id>\SAVEDATA00", "SAVEDATA.BIN (one folder per slot)", [(Documents, r"KoeiTecmo\NIOH3"), (LocalAppData, r"KoeiTecmo\NIOH3")], ["SAVEDATA.BIN"], 4),
    game!("Nioh: Complete Edition", "Game screen: gold, amrita, the number of consumables, ammunition and smithing materials you carry or keep in the storehouse, and the level of your gear", r"Documents\KoeiTecmo\NIOH\Savedata\<Steam id>\SAVEDATA00", "SAVEDATA.BIN (one folder per slot)", [(Documents, r"KoeiTecmo\NIOH")], ["SAVEDATA.BIN"], 4),
    game!("No Man's Sky", "Game screen: units, nanites and quicksilver, the class of every starship, multi-tool and freighter, and every inventory: stack amounts, raw materials, crafted products and trade goods added to empty slots, slots unlocked, a Max crafting materials button (each stack to the limit stored with it) and technology repaired and recharged. The mf_ file beside the save is made to agree", r"%APPDATA%\HelloGames\NMS\st_<Steam id>", "save.hg, save2.hg … (with mf_save*.hg beside them)", [(AppData, r"HelloGames\NMS\st_*")], ["save*.hg"], 1),
    game!("No More Heroes 3 (Switch)", "Game screen: money, WESN, skill levels, sushi and story unlocks", SWITCH_FOLDER, "JCTSaveSlot (title id 01007C600EB42000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["JCTSaveSlot*"], 4),
    game!("No Straight Roads", "Game screen: fans and Mini-Qwasas", r"%LOCALAPPDATA%\NoStraightRoads\Saved\SaveGames", r"SaveGame1_EE.sav", [(LocalAppData, r"NoStraightRoads\Saved\SaveGames")], ["SaveGame?_EE.sav", "SaveGame?.sav"], 1),
    game!("Noita", "Game screen: gold and health, each wand's statistics, every spell in your wands and bag by name (swap it for another, set its uses or make it always cast), and what the flasks and powder pouches hold (player.xml)", r"%USERPROFILE%\AppData\LocalLow\Nolla_Games_Noita\save00", r"player.xml (and world_state.xml)", [(LocalLow, r"Nolla_Games_Noita\save00")], ["player.xml"], 1),
    game!("Nostradamus: The Last Prophecy", "Game screen: bonus points, state of puzzles and items", r"<game folder>\Users\<profile>", "Save.<NNN>", [(ProgramFilesX86, r"GOG Galaxy\Games\Nostradamus - The Last Prophecy\Users")], ["Save.*"], 2),
    game!("Nova Lands", "Game screen: credits, level, experience, skill points, health and oxygen", r"%USERPROFILE%\AppData\LocalLow\BEHEMUTT\Nova Lands\Worlds", r"WORLD<number>.dat", [(LocalLow, r"BEHEMUTT\Nova Lands\Worlds")], ["WORLD*.dat"], 2),
    game!("Nox", "Game screen: gold, health, mana, the quality and material of weapons and armor, ammunition and spell levels", r"<install folder>\Save (GOG: GOG Games\Nox)", "Player.plr", [(ProgramFilesX86, r"GOG Galaxy\Games\Nox"), (ProgramFilesX86, r"Westwood\Nox\Save"), (ProgramFilesX86, r"GOG.com\Nox\Save")], ["Player.plr"], 3),
    game!("Nuclear Throne", "Game screen: unlock mutants, B-skins, crowns and hard mode, and each mutant's runs, wins, deaths and kills. Turn Steam Cloud off before editing", r"%LOCALAPPDATA%\nuclearthrone", "nuclearthrone.sav", [(LocalAppData, r"nuclearthrone")], ["nuclearthrone.sav"], 1),
    game!("Octopath Traveler", "Game screen: money (leaves), the eight travellers' level, EXP, JP and current HP/SP, equipment, support skills, learned job skills, and item counts by name, changed in place", r"Documents\My Games\Octopath_Traveler\<Steam id>\SaveGames", r"SaveData0.sav (autosave), SaveData1.sav …", [(Documents, r"My Games\Octopath_Traveler\*\SaveGames"), (GamePass("39EA002F.FrigateMS_n746a19ndrrjg"), "")], ["SaveData*.sav"], 1),
    game!("Octopath Traveler II", "Game screen: money (leaves), the eight travellers' level, EXP, JP and current HP/SP, equipment, support skills, learned job skills, and item counts by name, changed in place", r"Documents\My Games\Octopath_Traveler2\Steam\<Steam id>\SaveGames", r"SaveData0.sav (autosave), SaveData1.sav …", [(Documents, r"My Games\Octopath_Traveler2\*\*\SaveGames")], ["SaveData*.sav"], 1),
    game!("Oddworld: Abe's Exoddus", "Game screen: rescued Mudokons", r"<game folder>", "<name>.sav", [(SteamGame("Oddworld Abes Exoddus"), "")], ["*exoddus*.sav"], 1),
    game!("Oddworld: Abe's Oddysee", "Game screen: rescued Mudokons", r"<game folder>", "<name>.sav", [(SteamGame("Oddworld Abes Oddysee"), "")], ["*oddysee*.sav"], 1),
    game!("Of Ash and Steel", "Game screen: level, experience, and how fast you get hungry, thirsty and tired", r"%LOCALAPPDATA%\ofAshAndSteel\Saved\SaveGames\Slot_<N>", r"Player.sav", [(LocalAppData, r"ofAshAndSteel\Saved\SaveGames\Slot_*")], ["Player.sav"], 1),
    game!("Of Orcs and Men", "Game screen: favor points, and for Arkail and Styx the experience, extra attribute points and skill points", r"Documents\Of Orcs and Men", "*.fsav", [(Documents, r"Of Orcs and Men")], ["*.fsav"], 1),
    game!("Okami HD", HEX, r"Steam\userdata\<account>\587620\remote", "OKAMI (all 30 save slots in one file)", [(SteamUser("587620"), r"remote")], ["OKAMI"], 1),
    game!("Omega Quintet", "Game screen: money, each character's level, experience, HP and SP, and the count of the items, materials, weapons and equipment you carry", r"Documents\My Games\Ghostlight Ltd\Omega Quintet", r"OmegaQuintet<NN>.SAV", [(Documents, r"My Games\Ghostlight Ltd\Omega Quintet")], ["OmegaQuintet??.SAV"], 1),
    game!("Omikron: The Nomad Soul", "Game screen: seteks, magic rings and character attributes", r"<Steam library>\steamapps\common\Omikron The Nomad Soul\IAM", "GAMES", [(SteamGame("Omikron The Nomad Soul"), "IAM"), (SteamGame("Omikron - The Nomad Soul"), "IAM")], ["GAMES"], 1),
    game!("Omno", "Game screen: powers, energy, open chapters and the creatures you have found", r"%LOCALAPPDATA%\Omno\Saved\SaveGames", "Slot1.sav", [(LocalAppData, r"Omno\Saved\SaveGames")], ["Slot*.sav"], 1),
    game!("OMORI", "Game screen: Clams, each friend's level, experience, heart and juice in Headspace and Faraway Town, and the count of every snack, toy, weapon and charm by name", r"Steam\steamapps\common\OMORI\www\save", "file1.rpgsave, file2.rpgsave, file3.rpgsave …", [(SteamGame("OMORI"), r"www\save")], ["file*.rpgsave"], 1),
    game!("One Piece: Pirate Warriors 3", "Game screen: each character's health, attack, defence, special bars and skill slots. The encrypted save is opened and its checksum kept right", r"Documents\BNE\One Piece Pirate Warriors 3\SAVEDATA", "OP3WIN0000.dat", [(Documents, r"BNE\One Piece Pirate Warriors 3\SAVEDATA")], ["OP3WIN*.dat"], 1),
    game!("One Piece: Pirate Warriors 4", "Game screen: Beli and the quantity of every coin you own. The encrypted save is opened and its object checksums kept right", r"%LOCALAPPDATA%\KoeiTecmo\ONE PIECE PIRATE WARRIORS 4", "OP4WINSLOT0000.dat", [(LocalAppData, r"KoeiTecmo\ONE PIECE PIRATE WARRIORS 4")], ["OP4WINSLOT*.dat"], 1),
    game!("One Piece: Unlimited World Red - Deluxe Edition", "Game screen: berries", r"%LOCALAPPDATA%\BANDAI NAMCO Entertainment\OP Unlimited World Red\<account>", "user<slot>_save_data.bin", [(LocalAppData, r"BANDAI NAMCO Entertainment\OP Unlimited World Red")], ["user*_save_data.bin"], 2),
    game!("One Step From Eden (Switch)", "Game screen: unlock level, hell passes and the heroes and kits you can pick", SWITCH_FOLDER, "SaveData (title id 010048800F41C000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["SaveData"], 4),
    game!("Onimusha: Way of the Sword", FULL, r"Steam\userdata\<account>\2638890\remote\win64_save", "data001Slot.bin", [(SteamUser("2638890"), r"remote\win64_save")], ["*.bin"], 1),
    game!("ONINAKI", "Game screen: the Watcher's level, health, experience, souls and healing charges, the record, and every daemon's rank and soul count", r"Documents\ONINAKI\Steam\<id>", r"Slot*.sav", [(Documents, r"ONINAKI\Steam")], ["Slot*.sav"], 3),
    game!("OpenFL and HaxeFlixel games (Haxe saves)", "Every value by name (numbers, flags, text, lists, maps), written back with its own kind; dates, bytes and shared references are kept as they were. Covers Friday Night Funkin' and its engines and mods", r"%APPDATA%\<company>\<game>", r"<name>.sol (text, unlike Flash's .sol)", [(AppData, "*")], ["*.sol"], 4),
    game!("OpenTTD", "Game screen: each company's money, loan and maximum loan. The packing (zlib, xz or zstd) is opened and closed again; saves from version 84 on are read, and version 295+ by the field names in the save's own table header", r"Documents\OpenTTD\save (autosaves in the autosave folder)", "<name>.sav", [(Documents, r"OpenTTD\save")], ["*.sav"], 2),
    game!("OpenXcom (X-COM: UFO Defense)", "Game screen: funds, months and days passed, difficulty, the scientists and engineers not assigned to a project, every soldier's rank, missions, kills and stats, and the stores of the first three bases, from an OpenXcom or OpenXcom Extended save (also plays The X-Com Files and X-Piratez). The data part of the file is rewritten on save", r"Documents\OpenXcom\<mod folder, e.g. xcom1>", "<name>.sav", [(Documents, r"OpenXcom")], ["*.sav"], 3),
    game!("Orcs Must Die! Deathtrap", "Game screen: skulls, gold skulls and rift points kept for the next mission", r"<game folder>\OMDD\Saved\SaveGames", r"PlayerProfile1.sav", [(SteamGame("Orcs Must Die Deathtrap"), r"OMDD\Saved\SaveGames")], ["PlayerProfile?.sav"], 1),
    game!("Ori and the Blind Forest", "Game screen: level, experience, ability points, life and energy cells, keystones, mapstones, deaths, and every skill and ability-tree upgrade to tick on or off; the load menu's copy of life and energy is kept in step. Definitive Edition and the original", r"%LOCALAPPDATA%\Ori and the Blind Forest DE (the original: %LOCALAPPDATA%\Ori and the Blind Forest)", "saveFile0.sav … saveFile9.sav (and _bkup copies)", [(LocalAppData, "Ori and the Blind Forest DE"), (LocalAppData, "Ori and the Blind Forest")], ["saveFile*.sav"], 1),
    game!("Ori and the Will of the Wisps", "Game screen: Spirit Light, Gorlek Ore, Keystones, health, energy, difficulty, abilities and spirit shards", r"%LOCALAPPDATA%\Ori and the Will of The Wisps", "saveFile<n>.uberstate", [(LocalAppData, r"Ori and the Will of The Wisps")], ["saveFile*.uberstate"], 1),
    game!("Outer Wilds", "Game screen: the ship log, the signals of the signalscope, the loop counters, marshmallows eaten, the launch codes and the Eye of the Universe warp", r"%USERPROFILE%\AppData\LocalLow\Mobius Digital\Outer Wilds\SteamSaves\<account>", "data.owsave", [(LocalLow, r"Mobius Digital\Outer Wilds\SteamSaves\*")], ["data.owsave"], 1),
    game!("Outward", "Game screen: silver, health, stamina, mana, hunger, thirst, sleep and the burnt (reduced maximum) vitals of the character. The gzip-compressed XML is unpacked and packed again", r"%USERPROFILE%\AppData\LocalLow\Nine Dots Studio\Outward\Saves\<id>\<save>", r"Char0.charc", [(LocalLow, r"Nine Dots Studio\Outward\Saves")], ["*.charc"], 3),
    game!("Overcooked", "Game screen: the score, stars and state of every level", r"%USERPROFILE%\AppData\LocalLow\Ghost Town Games\Overcooked", r"CoopSlot_SaveFile_0.save", [(LocalLow, r"Ghost Town Games\Overcooked")], ["*CoopSlot_SaveFile_*.save"], 1),
    game!("Overlord", "Game screen: gold, and how many minions you can lead at once", r"Documents\Overlord", r"slot<N>.osg.tzf", [(Documents, "Overlord")], ["slot*.osg.tzf"], 2),
    game!("Overlord II", "Game screen: the gold in the tower", r"Documents\My Games\Overlord II", r"slot<N>.osg", [(Documents, r"My Games\Overlord II")], ["slot*.osg"], 2),
    game!("Override: Mech City Brawl", "Game screen: the coins you spend on skins and accessories, and the campaign's research points and research ranks", r"%LOCALAPPDATA%\Override\Saved\SaveGames", r"player.sav, story.sav", [(LocalAppData, r"Override\Saved\SaveGames")], ["player.sav", "story.sav"], 1),
    game!("Oxygen Not Included", FULL, r"Documents\Klei\OxygenNotIncluded\cloud_save_files\<Steam id>\<colony> (or save_files\<colony>)", "<colony>.sav", [(Documents, r"Klei\OxygenNotIncluded\cloud_save_files\*"), (Documents, r"Klei\OxygenNotIncluded\save_files")], ["*.sav"], 2),
    game!("Pacific Drive", "Game screen: stable, unstable and corrupted anchor energy, health, fuel, the health and wear of every car part, and the durability of tools", r"%LOCALAPPDATA%\PenDriverPro\Saved\SaveGames", "odsave1.sav", [(LocalAppData, r"PenDriverPro\Saved\SaveGames"), (LocalAppData, r"PenDriverPro\Saved\SaveGames\*")], ["odsave*.sav"], 1),
    game!("Painkiller", "Game screen: gold, health, armor and ammo", r"<Steam library>\steamapps\common\Painkiller Black Edition\SaveGames", r"<number>\Save.dat", [(SteamGame("Painkiller Black Edition"), r"SaveGames")], ["Save.dat"], 2),
    game!("Painkiller: Overdose", "Game screen: gold", r"%LOCALAPPDATA%\Painkiller Overdose\Saves", r"<number>\Save.OverdoseSave", [(LocalAppData, r"Painkiller Overdose\Saves")], ["Save.OverdoseSave"], 2),
    game!("Palworld", FULL, r"%LOCALAPPDATA%\Pal\Saved\SaveGames\<Steam id>\<world>", r"Level.sav, Players\*.sav", [(LocalAppData, r"Pal\Saved\SaveGames"), (GamePass("PocketpairInc.Palworld_ad4psfrxyesvt"), "")], ["*.sav"], 4),
    game!("Paper Mario (N64, emulator saves)", "Game screen: for each file coins, Star Pieces, Star Points, level, HP, FP and BP with their maximums, Star Energy and its maximum, boots and hammer, the ten bag items, the partners with their ranks, and the battle records; badges (obtained and worn), stored and key items, Tayce T.'s recipes, star pieces and super blocks found and Koopa Koot's favours are in the Tree. The newest save of each file is the one edited, and both of its sums are made again", N64_FOLDER, r"<ROM name>.fla (128 KiB)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Paper Mario*.fla", "*Paper Mario*.srm"], 3),
    game!("Paper Mario: The Thousand-Year Door (GameCube saves)", "Game screen: for each used slot the coins, Shine Sprites, Star Pieces, Mario's level, Star Points, HP, FP, BP and Star Power; both of the slot's sums are made again", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Paper Mario*.gci", "*Thousand*Year*.gci", "*G8M*.gci"], 3),
    game!("Paper Sorcerer", "Game screen: money and the levels of the active party", r"%USERPROFILE%\AppData\LocalLow\Ultra Runaway Games\Paper Sorcerer", r"savegame<n>.save", [(LocalLow, r"Ultra Runaway Games\Paper Sorcerer")], ["savegame?.save"], 2),
    game!("Parasite Eve (PlayStation)", "Game screen: Aya's level, experience, HP and bonus points, her parasite energies, and the items she carries and keeps in storage", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Pariah", "Game screen: health, weapon energy cores, ammo and the last unlocked chapter", r"<install folder>\SavedGame", "SP_LEVEL, SP_GAME_PROFILE", [(SteamGame("Pariah"), "SavedGame"), (ProgramFilesX86, r"Pariah\SavedGame")], ["SP_LEVEL", "SP_GAME_PROFILE"], 2),
    game!("Paris 1313: The Mystery of Notre-Dame Cathedral", "Game screen: the chapter each saved game starts from", r"<install folder>\rsrc", "svg", [(ProgramFilesX86, r"Paris 1313\rsrc")], ["svg"], 1),
    game!("Parisian Brasserie Simulator", "Game screen: money, customer satisfaction, dish prices and the stored ingredients", r"%LOCALAPPDATA%\BrasserieSimulator\Saved\SaveGames", r"UserSave<n>.sav", [(LocalAppData, r"BrasserieSimulator\Saved\SaveGames")], ["UserSave*.sav"], 1),
    game!("Part Time UFO (Switch)", "Game screen: coins, plane tickets and unlocked costumes", SWITCH_FOLDER, "RootData.json (title id 01006B5012B32000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["RootData.json"], 4),
    game!("Party Hard", "Game screen: the score, time and completion of every level, and which characters are open", r"%USERPROFILE%\AppData\LocalLow\PinoklGames\PartyHardGame", r"savedGames.gd", [(LocalLow, r"PinoklGames\PartyHardGame")], ["savedGames.gd"], 1),
    game!("Party Hard 2", "Game screen: upgrade points, and which levels are completed", r"AppData\LocalLow\PinoklGames\PartyHard2\savegame", r"savegameSlot<N>.data", [(LocalLow, r"PinoklGames\PartyHard2\savegame")], ["savegameSlot*.data"], 1),
    game!("Pathfinder: Kingmaker", FULL, r"%USERPROFILE%\AppData\LocalLow\Owlcat Games\Pathfinder Kingmaker\Saved Games", r"Manual_*.zks, Auto_*.zks, Quick_*.zks", [(LocalLow, r"Owlcat Games\Pathfinder Kingmaker\Saved Games")], ["*.zks"], 1),
    game!("Pathfinder: Wrath of the Righteous", FULL, r"%USERPROFILE%\AppData\LocalLow\Owlcat Games\Pathfinder Wrath Of The Righteous\Saved Games", r"Manual_*.zks, Auto_*.zks, Quick_*.zks", [(LocalLow, r"Owlcat Games\Pathfinder Wrath Of The Righteous\Saved Games")], ["*.zks"], 1),
    game!("Pathologic 2", "Game screen: the Haruspex's health, immunity, infection, hunger, thirst, fatigue, stamina and reputation, his money, and the count of every item he carries", r"%USERPROFILE%\AppData\LocalLow\Ice-Pick Lodge\Pathologic 2\Saves\<profile>\<save>", "Simulation.xml.gz", [(LocalLow, r"Ice-Pick Lodge\Pathologic 2\Saves")], ["Simulation.xml.gz"], 3),
    game!("Pathway", "Game screen: cash, fuel, ammunition, supplies and the day of the expedition, and each party member's level, experience, health, bravery and armor", r"%USERPROFILE%\AppData\LocalLow\Robotality\Pathway", r"save0.bin (the _backup files beside it are copies)", [(LocalLow, r"Robotality\Pathway"), (LocalAppData, r"Robotality\Pathway")], ["save*.bin"], 1),
    game!("PAYDAY 2", "Game screen: spending cash, offshore account, level, infamy rank and points, unspent perk points and Continental coins. The save's XOR encryption, block checksums and final hash are handled for you", r"%LOCALAPPDATA%\PAYDAY 2\saves\<Steam id>", r"save000.sav (settings), save098.sav (progress)", [(LocalAppData, r"PAYDAY 2\saves\*")], ["save*.sav"], 2),
    game!("PAYDAY: The Heist", "Game screen: levels, kills and heists", r"<Steam folder>\userdata\<id>\24240\remote", "save099.sav", [(SteamUser("24240"), "remote")], ["save*.sav"], 1),
    game!("PC Building Simulator", "Game screen: cash, kudos, rent and bills, and the condition of your parts", r"Documents\PCBS", r"save1.binary, auto.binary", [(Documents, r"PCBS")], ["*.binary"], 1),
    game!("Peglin", "Game screen: the classes you can play and the Cruciball level each has beaten, every orb and relic by name to unlock or lock, and the totals of all runs", r"%USERPROFILE%\AppData\LocalLow\Red Nexus Games Inc\Peglin", "Save_0.data", [(LocalLow, r"Red Nexus Games Inc\Peglin")], ["Save_?.data"], 1),
    game!("Penumbra: Black Plague", "Game screen: health, flashlight battery, flare time and how many of each supply you carry", r"%USERPROFILE%\Documents\Penumbra\Black Plague", "*.sav", [(Documents, r"Penumbra\Black Plague")], ["*.sav"], 1),
    game!("Penumbra: Overture", "Game screen: health, flashlight battery, flare time and how many of each supply you carry", r"%USERPROFILE%\Documents\Penumbra Overture\Episode1\save", "*.sav", [(Documents, r"Penumbra Overture\Episode1\save")], ["*.sav"], 2),
    game!("Penumbra: Requiem", "Game screen: health, flashlight battery, flare time and how many of each supply you carry", r"%USERPROFILE%\Documents\Penumbra\Requiem", "*.sav", [(Documents, r"Penumbra\Requiem")], ["*.sav"], 1),
    game!("Persona 2: Eternal Punishment (PlayStation)", "Game screen: Your money, casino tokens, the level, HP, SP, stats and equipment of the party, and the count of every tarot card and item", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Persona 3 (PlayStation 2)", "Game screen: yen, level, social stats, Social Links, the party, Personas with their skills, items and equipment; Persona 3 FES and The Answer too", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("Persona 3 Portable", FULL, r"Steam\userdata\<account>\1809700\remote", r"P3PSAVE0001.BIN …", [(SteamUser("1809700"), r"remote")], ["P3PSAVE*.BIN"], 1),
    game!("Persona 3 Reload", P3R, r"%APPDATA%\SEGA\P3R\Steam\<Steam id>", r"SaveData*.sav", [(AppData, r"SEGA\P3R\Steam\*")], ["*.sav"], 2),
    game!("Persona 4 (PlayStation 2)", "Game screen: yen, social stats, Social Link ranks, every item by name, the Personas you carry and the compendium, and each party member's level, stats and skills", PS2_FOLDER, r"<game id>/<game id> inside the save folder", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps", "*.bin"], 3),
    game!("Persona 4 Golden", "Game screen: yen, social stats, Social Link ranks, every item by name, the Personas you carry and the compendium, and each party member's level, stats and skills", r"Steam\userdata\<account>\1113000\remote", r"data0001.bin …", [(SteamUser("1113000"), r"remote")], ["data*.bin"], 1),
    game!("Persona 5 Royal", "Game screen: money, social stats, Confidant ranks and the count of every item by name, and the HP, SP, level, experience, stats, trait and skills of Joker's Personas and each party member's. Add Personas to Joker's empty slots and register any of them in the compendium. Has a Max crafting materials button", r"%APPDATA%\SEGA\P5R\Steam\<Steam id>\savedata\DATA<nn>", r"DATA.DAT (encrypted)", [(AppData, r"SEGA\P5R\Steam\*\savedata"), (GamePass("SEGAofAmericaInc.F0cb6b3aer_s751p9cej88mt"), "")], ["DATA.DAT", "SYSTEM.DAT"], 2),
    game!("Persona 5 Strikers", "Game screen: money, Persona points and BOND points, every item by name, the party's levels and skills, and the Personas you carry with the compendium, for each save slot", r"%APPDATA%\ATLUS\P5S\<account>", "SAVEDATA.BIN", [(AppData, r"ATLUS\P5S\*")], ["SAVEDATA.BIN"], 2),
    game!("Phantasmagoria", "Game screen: everything Adrienne carries", r"<install folder>", "PHANTSG.0 …", [(ProgramFilesX86, r"GOG Galaxy\Games\Phantasmagoria")], ["PHANTSG.?", "phantasmagoria-phantsg.?"], 1),
    game!("Phantasmagoria: A Puzzle of Flesh", "Game screen: everything Curtis carries", r"%APPDATA%\ScummVM\Saved games", "phantasmagoria2.000 …", [(AppData, r"ScummVM\Saved games")], ["phantasmagoria2.???"], 1),
    game!("Phantasy Star (Master System, emulator saves)", "Game screen: Meseta, the party's levels, HP, MP, stats and spells, and every item for all five slots", SMS_FOLDER, r"<ROM name>.sav", [(Documents, "ROMs")], ["*Phantasy Star*.ssm", "Phantasy Star (*.sav"], 3),
    game!("Phantom Blade Zero", "Game screen: Dust, remaining days and Spirit Shadow of every save in the file. The encrypted slots are opened and sealed again; slots packed with Oodle need the copy the game installs", r"<Steam library>\steamapps\common\PBZ\ProjectPBZ\Saved\SaveGames\Steam\<Steam id>", "PBZSaveGame.sav", [(SteamGame("PBZ"), r"ProjectPBZ\Saved\SaveGames\Steam")], ["PBZSaveGame.sav"], 2),
    game!("Phantom Fury", "Game screen: health, armor, upgrade materials and ammo", r"AppData\LocalLow\<developer>\Phantom Fury", "<name>.sav", [(LocalLow, r"*\Phantom Fury")], ["*_Save_*.sav"], 2),
    game!("Pharaoh", "Game screen: the treasury, personal savings, tax rate, wages, prosperity and kingdom ratings, the mood of the gods, and the food and goods in every granary and storage yard. Cleopatra included", r"<install folder>\Save\<family name>", "<name>.sav", [(SteamGame("Pharaoh + Cleopatra"), r"Save\*"), (ProgramFilesX86, r"GOG Galaxy\Games\Pharaoh Cleopatra\Save\*")], ["*.sav"], 2),
    game!("Phasmophobia", "Game screen: money, level, prestige and experience, how many of each item you own, item tiers and their unlocks, and the journal's statistics; each value is changed in place and the file encrypted again on save", r"%USERPROFILE%\AppData\LocalLow\Kinetic Games\Phasmophobia", r"SaveFile.txt", [(LocalLow, r"Kinetic Games\Phasmophobia")], ["SaveFile.txt"], 1),
    game!("Phoenix Point", "Game screen: food, materials, tech and mutagens, what each faction thinks of you, and every soldier's skill points, experience, attribute gains, health and stamina", r"%USERPROFILE%\AppData\LocalLow\Snapshot Games Inc\Phoenix Point", "Geoscape_*.zsav", [(LocalLow, r"Snapshot Games Inc\Phoenix Point")], ["*.zsav"], 4),
    game!("Phoenix Wright: Ace Attorney Trilogy", "Game screen: how many episodes of each of the three games are unlocked, the volumes and the window size", r"Steam\userdata\<account>\787480\remote", "systemdata", [(SteamUser("787480"), "remote")], ["systemdata"], 1),
    game!("PIGFACE", "Game screen: money, parts, kills and deaths", r"%USERPROFILE%\AppData\LocalLow\titolovesyou\PIGFACE", r"pfSaveData", [(LocalLow, r"titolovesyou\PIGFACE")], ["pfSaveData"], 1),
    game!("Pillars of Eternity", "Game screen: money, camping supplies, the difficulty, each party member's experience, attributes, skills and unspent skill points, and the size of every stack in the inventory, stash and ingredients. The .savegame zip is opened and its object list edited in place; the rest is kept", r"%USERPROFILE%\Saved Games\Pillars of Eternity", "<id> <name>.savegame (the Microsoft Store version keeps MobileObjects.save in a folder)", [(SavedGames, "Pillars of Eternity")], ["*.savegame", "MobileObjects.save"], 1),
    game!("Pillars of Eternity II: Deadfire", "Game screen: money, and the experience and attributes of everyone in your party", r"%USERPROFILE%\Saved Games\Pillars of Eternity II", "<id> <name>.savegame", [(SavedGames, "Pillars of Eternity II")], ["*.savegame"], 1),
    game!("Pirates of the Caribbean", "Game screen: money, level, reputation, skill points, all ten skills, the ship and its cargo", r"<install folder>\SAVE", r"<save name>", [(SteamGame("Pirates of the Caribbean"), "SAVE")], ["*"], 1),
    game!("Pizza Tower", "Game screen: enemies killed and play time, and every level's score, rank, treasure and secrets, bosses included; completion is shown", r"%LOCALAPPDATA%\PizzaTower_GM2", r"saveData.ini (and the numbered save slots)", [(LocalAppData, r"PizzaTower_GM2"), (AppData, r"PizzaTower_GM2")], ["saveData*.ini", "*.ini"], 1),
    game!("Plague Inc: Evolved", "Game screen: DNA points, cure progress and the extra costs of transmissions, symptoms and abilities", r"%LOCALAPPDATA%\Ndemic Creations\Plague Inc. Evolved\Saves", r"save_<number>.dat", [(LocalAppData, r"Ndemic Creations\Plague Inc. Evolved\Saves")], ["save_?.dat"], 1),
    game!("Planescape: Torment: Enhanced Edition", IE_PST, r"Documents\Planescape Torment - Enhanced Edition\save\<nnnnnnnnn-Name>", r"BALDUR.gam (BALDUR.SAV holds the areas)", [(Documents, r"Planescape Torment - Enhanced Edition\save")], ["*.gam"], 2),
    game!("Planetbase", "Game screen: coins, extra prestige, landing permissions, and the health, food, water, oxygen, sleep and morale of every colonist and the condition of every bot", r"Documents\Planetbase\Saves", "*.sav (auto, quick and named saves)", [(Documents, r"Planetbase\Saves")], ["*.sav"], 1),
    game!("Plants vs. Zombies (Game of the Year Edition)", "Game screen: money, Adventure level and completions, Crazy Dave's shop, supplies, Survival progress, the Zen Garden's plants, and the mini-game and puzzle trophies (with Win all buttons)", r"C:\ProgramData\PopCap Games\PlantsVsZombies\userdata (Steam: C:\ProgramData\Steam\PlantsVsZombies\userdata, or Steam\userdata\<account>\3590\remote)", r"user1.dat, user2.dat … (users.dat lists the profiles)", [(ProgramData, r"PopCap Games\PlantsVsZombies\userdata"), (ProgramData, r"Steam\PlantsVsZombies\userdata"), (SteamUser("3590"), "remote")], ["user*.dat"], 2),
    game!("PlayStation 2 memory cards (PCSX2)", "Every file in every save folder on the card opens on its own (Tools › Open another file in this archive) and is written back with the card's error-correction codes made again; use the value search for the numbers. .ps2 images with ECC and .bin images without", r"Documents\PCSX2\memcards", r"Mcd001.ps2, Mcd002.ps2", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.bin"], 1),
    game!("PlayStation memory cards (emulators)", "Each save on the card opens on its own (Tools › Open another file in this archive lists them by product code and title) and is written back into its own blocks; use the value search for the numbers. Raw, DexDrive and VGS images", r"Documents\DuckStation\memcards (ePSXe: <install folder>\memcards)", r"shared_card_1.mcd, <game>_1.mcd, epsxe000.mcr …", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.vmp"], 1),
    game!("Poi: Explorer Edition (Switch)", "Game screen: coins, tools and totals of all three save slots", SWITCH_FOLDER, "poi_save (title id 01005EC0039E4000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["poi_save"], 4),
    game!("Pokémon Colosseum (GameCube saves)", "Game screen: money, Poké Coupons, the bag, and every Pokémon in the party and the PC: level, moves, held item, friendship, IVs, EVs and a Shadow Pokémon's heart gauge", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Colosseum*.gci", "*GC6*.gci"], 3),
    game!("Pokémon fan games (Pokémon Essentials)", "Game screen: money, coins and badges; every Pokémon in the party and PC boxes with its nickname, level, Exp. Points, happiness, IVs, EVs and PP; and how many of each item is in the bag. Works with fan games made with Pokémon Essentials that save to Game.rxdata, older versions included", r"%USERPROFILE%\Saved Games\<game> (newer ones %APPDATA%\<game>)", "Game.rxdata", [(SavedGames, "*"), (AppData, "*")], ["Game*.rxdata"], 1),
    game!("Pokémon Gamma Emerald", "Game screen: your money", "the game's own folder", "Slot1.sav", [(SteamGame("Pokemon Gamma Emerald"), "")], ["Slot?.sav"], 1),
    game!("Pokémon Infinite Fusion", "Game screen: money, coins, Battle Points, badges and the difficulty; every Pokémon in the party and PC boxes, with its species or the head and body of its fusion, nickname, level, nature, Ability, shiny, held item, moves, IVs and EVs, with the stats kept in step; and the bag, where you can change counts and add or remove items", r"%APPDATA%\infinitefusion", r"File A.rxdata, File B.rxdata … (backups\ holds the game's own backups)", [(AppData, "infinitefusion")], ["File *.rxdata"], 1),
    game!("Pokémon Mystery Dungeon: Explorers of Sky (DS, emulator saves)", "Game screen: money, rank points, level, IQ, stats and moves of every Pokémon that joined, the bag and the storage", DS_FOLDER, r"<ROM name>.sav, .dsv or .duc", [(Documents, "melonDS"), (Documents, "DeSmuME"), (Documents, "ROMs")], ["*Explorers of Sky*.sav", "*Explorers of Sky*.dsv"], 3),
    game!("Pokémon Mystery Dungeon: Explorers of Time and Darkness (DS, emulator saves)", "Game screen: money, rank points, level, IQ, stats and moves of every Pokémon that joined, the bag and the storage", DS_FOLDER, r"<ROM name>.sav, .dsv or .duc", [(Documents, "melonDS"), (Documents, "DeSmuME"), (Documents, "ROMs")], ["*Explorers of Time*.sav", "*Explorers of Time*.dsv", "*Explorers of Darkness*.sav", "*Explorers of Darkness*.dsv"], 3),
    game!("Pokémon Mystery Dungeon: Red Rescue Team and Blue Rescue Team (GBA and DS, emulator saves)", "Game screen: money, rank points, level, IQ, stats and moves of every Pokémon that joined, the bag and the storage", GBA_FOLDER, r"<ROM name>.sav (128 KiB)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "melonDS"), (Documents, "ROMs")], ["*Mystery Dungeon*Rescue*.sav", "*Mystery Dungeon*Rescue*.dsv"], 3),
    game!("Pokémon Snap (N64, emulator saves)", "Game screen: open courses, food, Pester Balls, Poké Flute and Dash Engine, challenge scores and the score of every photo in the report", N64_FOLDER, r"<ROM name>.fla", [(Documents, "Project64"), (Documents, "ROMs")], ["*Pokemon Snap*.fla", "*Pokemon Snap*.srm"], 3),
    game!("Pokémon Trading Card Game (Game Boy Color, emulator saves)", "Game screen: spare copies of each of the 228 cards (those not in a deck), the Master Medals and the Challenge Machine", GB_FOLDER, r"<ROM name>.sav", [(Documents, "SameBoy"), (Documents, "ROMs")], ["*Pokemon Trading Card*.sav", "*Pokemon TCG*.sav", "*Pokémon Trading Card*.sav"], 3),
    game!("Pokémon XD: Gale of Darkness (GameCube saves)", "Game screen: money, Poké Coupons, the bag, and every Pokémon in the party and the PC: level, moves, held item, friendship, IVs, EVs and a Shadow Pokémon's heart gauge", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Gale of Darkness*.gci", "*GXX*.gci"], 3),
    game!("Police Force 2", "Game screen: score, shift and approval of every profile", r"%LOCALAPPDATA%\Quadriga Games\Police Force 2", r"profiles2.json", [(LocalAppData, r"Quadriga Games\Police Force 2")], ["profiles2.json"], 1),
    game!("Police Simulator: Patrol Officers", "Game screen: play time, the week, shifts, conduct points, equipment, and each district's experience and duty stars", r"%LOCALAPPDATA%\Boston\Saved\SaveGames", r"Career_0.sav", [(LocalAppData, r"Boston\Saved\SaveGames")], ["Career_*.sav"], 1),
    game!("Postal 2", "Game screen: health, armor, money, items and ammo", r"<Steam library>\steamapps\common\POSTAL2Complete\Save", "Save<number>.usa", [(SteamGame("POSTAL2Complete"), r"Save"), (SteamGame("POSTAL2Complete"), r"Paradise Lost\PLSave")], ["*.usa"], 1),
    game!("POSTAL 4: No Regerts", "Game screen: health, armor, ammo, money and items", r"%LOCALAPPDATA%\Postal4\Saved\SaveGames", r"ManualSave_<n>.sav, AutoSave_<n>.sav, QuickSave.sav", [(LocalAppData, r"Postal4\Saved\SaveGames")], ["ManualSave_*.sav", "AutoSave_*.sav", "QuickSave.sav"], 1),
    game!("POSTAL Redux", "Game screen: health and the ammo of every weapon", r"%LOCALAPPDATA%\PostalREDUX\Saved\SaveGames", r"Autosave_Classic.sav", [(LocalAppData, r"PostalREDUX\Saved\SaveGames")], ["Autosave*.sav"], 1),
    game!("Potion Craft: Alchemist Simulator", "Game screen: gold, popularity, reputation, experience and the whole inventory (ingredients, crafted potions). The .pcsave is decoded to JSON and encoded again on save", r"%USERPROFILE%\AppData\LocalLow\niceplay games\Potion Craft\SavesSteam", "<slot>.pcsave", [(LocalLow, r"niceplay games\Potion Craft")], ["*.pcsave"], 2),
    game!("PowerWash Simulator", "Game screen: career money, with the stars earned and jobs started shown", r"%USERPROFILE%\AppData\LocalLow\FuturLab\PowerWash Simulator\SaveData\<number>", r"Player.sav", [(LocalLow, r"FuturLab\PowerWash Simulator\SaveData")], ["Player.sav"], 2),
    game!("Pragmata", "Game screen: the difficulty rank points, New Game+ count and game time, every item and currency by its game code with its quantity, each weapon's level and unlock, and the perks. Items, weapons and perks use the game's codes because its text files aren't read. Close the game and turn Steam Cloud off for it first, or Steam may bring the old save back", r"Steam\userdata\<account>\3357650\remote\win64_save", "data*.bin", [(SteamUser("3357650"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Prey (2006)", "Game screen: ammo and spirit power", r"<Steam library>\steamapps\common\Prey 2006\base\savegames", "*.save", [(SteamGame("Prey 2006"), r"base\savegames")], ["*.save"], 1),
    game!("Prey (2017)", "Game screen: health, psi points, oxygen, ammo, neuromods, medkits and other items, crafting materials, and the loaded rounds and condition of every weapon", r"%USERPROFILE%\Saved Games\Arkane Studios\Prey\SaveGames (Prey_MS for the Microsoft Store version)", r"Campaign<n>\<slot>\save.CSF (the player), <level>.level (each area)", [(SavedGames, r"Arkane Studios\Prey\SaveGames"), (SavedGames, r"Arkane Studios\Prey_MS\SaveGames")], ["save.CSF"], 3),
    game!("Prince of Persia 2: The Shadow and the Flame", "Game screen: the minutes left in every save", "<install folder>", "PRINCE.SAV", [(SteamGame("Prince of Persia 2 The Shadow and the Flame"), "")], ["PRINCE.SAV"], 1),
    game!("Prince of Persia: The Lost Crown", "Game screen: Time Crystals, Xerxes Coins, arrows, healing potions, amulet slots and upgrades", r"Documents\My Games\Prince Of Persia The Lost Crown\Saves", "PopSaveGameSlot<n>Index0.AlkSave", [(Documents, r"My Games\Prince Of Persia The Lost Crown\Saves\*"), (Documents, r"My Games\Prince Of Persia The Lost Crown\Saves\*\*")], ["PopSaveGame*.AlkSave"], 3),
    game!("Prison Architect", "Game screen: the bank balance, play time, the main prison settings and every bureaucracy research item (with a Finish all research button), changed in place in the (often very large) text save", r"%LOCALAPPDATA%\Introversion\Prison Architect\saves", "<name>.prison", [(LocalAppData, r"Introversion\Prison Architect\saves")], ["*.prison"], 1),
    game!("Pro Fishing Simulator", "Game screen: name, money and stars", r"%USERPROFILE%\AppData\LocalLow\Bigben Interactive\Pro Fishing Simulator\Save\save", r"player<number>.yaml", [(LocalLow, r"Bigben Interactive\Pro Fishing Simulator\Save")], ["player*.yaml"], 2),
    game!("Project I.G.I.", "Game screen: the mission reached", r"<install folder>\pc", "config.qvm", [(SteamGame("Project IGI"), "pc"), (ProgramFilesX86, r"Eidos Interactive\Project IGI\pc")], ["config.qvm"], 1),
    game!("Project Warlock", "Game screen: score, lives, level, health, mana, the four stats, points to spend and every weapon's ammunition", r"%USERPROFILE%\AppData\LocalLow\Buckshot Software\Project Warlock\Steam\<id>", r"gamesave", [(LocalLow, r"Buckshot Software\Project Warlock")], ["gamesave"], 3),
    game!("Project Wingman", "Game screen: credits, alert level and unlocked aircraft of a Conquest run", r"%LOCALAPPDATA%\ProjectWingman\Saved\SaveGames", r"Conquest.sav", [(LocalAppData, r"ProjectWingman\Saved\SaveGames")], ["Conquest.sav"], 1),
    game!("Project Zomboid", "Game screen: every character's hours survived, kills and weight, needs, the health and wounds of each body part, all skills, and traits to add or remove, with buttons to heal fully and raise every skill to level 10. Dead characters can be brought back. For players.db (Build 42)", r"%USERPROFILE%\Zomboid\Saves\<mode>\<save name>", "players.db", [(UserProfile, r"Zomboid\Saves")], ["players.db"], 2),
    game!("Psychonauts", "Game screen: Raz's mental health, ammo, arrowheads, cards and cores", r"<Steam library>\steamapps\common\Psychonauts\Profiles", "SavedGame<number>", [(SteamGame("Psychonauts"), "Profiles"), (LocalAppData, r"Psychonauts\Profiles")], ["SavedGame*"], 2),
    game!("Psychonauts 2", "Game screen: Psitanium, upgrade points, PSI Cards and Cores, Supply Chest Keys, Dream Fluffs, and which pins you own", r"%LOCALAPPDATA%\Psychonauts2\Saved\SaveGames", "Psychonauts2Save_0.sav, Psychonauts2Save_A.sav", [(LocalAppData, r"Psychonauts2\Saved\SaveGames")], ["Psychonauts2Save_*.sav"], 1),
    game!("Pumpkin Jack", "Game screen: the crow skulls you have spent (lower it to spend them again), and the weapons and levels unlocked", r"%LOCALAPPDATA%\PumpkinJack\Saved\SaveGames", "GameSave.sav", [(LocalAppData, r"PumpkinJack\Saved\SaveGames")], ["*.sav"], 1),
    game!("Punch Club 2: Fast Forward", "Game screen: money, Good Person Points, stats, condition, reputation and the items you carry", r"%USERPROFILE%\AppData\LocalLow\Lazy Bear Games\Punch Club 2_ Fast Forward", r"1.dat", [(LocalLow, r"Lazy Bear Games\Punch Club 2_ Fast Forward")], ["?.dat"], 1),
    game!("Pyre", "Game screen: Sol, and every exile's enlightenment and unspent mastery points. Levels, masteries, attributes and the team's record are shown", r"Documents\Saved Games\Pyre", "Profile1.sav", [(Documents, r"Saved Games\Pyre")], ["Profile*.sav"], 1),
    game!("Q.U.B.E: Director's Cut", "Game screen: the extra sectors that are open, with best times", r"<install folder>\Binaries\Win32", "SaveGameATQ.bin", [(SteamGame("QUBE Directors Cut"), r"Binaries\Win32")], ["savegame*.bin"], 1),
    game!("Quake", "Game screen: health, armor, ammo and weapons", r"<Steam library>\steamapps\common\Quake\id1", "s<number>.sav, quick.sav", [(SteamGame("Quake"), r"id1")], ["*.sav"], 1),
    game!("Quake 4", "Game screen: armor, ammo and weapons", r"<Steam library>\steamapps\common\Quake 4\q4base\savegames", "*.save", [(SteamGame("Quake 4"), r"q4base\savegames")], ["*.save"], 1),
    game!("Quake II", "Game screen: armor, ammo and weapons", r"<Steam library>\steamapps\common\Quake 2\baseq2\save", "game.ssv in the folder of each save", [(SteamGame("Quake 2"), r"baseq2\save")], ["*/game.ssv"], 1),
    game!("Quarantine Zone: The Last Check", "Game screen: money, syringes, military and science points, and the food, fuel, medicine and ammunition of the base", r"%LOCALAPPDATA%\QZSim\Saved\SaveGames\<Steam ID>", "Save0", [(LocalAppData, r"QZSim\Saved\SaveGames\*")], ["Save?"], 1),
    game!("Quasimorph", "Opens as JSON (with its byte-order mark kept): the session in each slot, every value by name. Most numbers are stored as text (\"4355\"), so keep them in quotes", r"%USERPROFILE%\AppData\LocalLow\Magnum Scriptum LTD\Quasimorph", r"slot_0_session.dat … slot_2_session.dat", [(LocalLow, r"Magnum Scriptum LTD\Quasimorph")], ["slot_*_session.dat"], 1),
    game!("Quest 64 (N64, emulator saves)", "Game screen: HP, MP, agility, defense, the four elements and every healing item, wing and amulet in the bag", N64_FOLDER, r"<ROM name>.mpk (Controller Pak)", [(Documents, "Project64"), (Documents, "ROMs")], ["*Quest 64*.mpk", "*Quest 64*.srm", "*Holy Magic Century*.mpk", "*Holy Magic Century*.srm"], 3),
    game!("Quest for Glory I: So You Want to Be a Hero", "Game screen: the hero's attributes, skills, spells, money and items", "<game folder>", "GLORYSG.<number>", [(SteamGame("Quest for Glory Collection"), "")], ["glorysg.0??"], 3),
    game!("R.E.P.O.", "Game screen: levels completed, money, lives, the charging station and total haul; each player's health and upgrades; the items in the truck and bought in total. Decrypted and encrypted again on save", r"%USERPROFILE%\AppData\LocalLow\semiwork\Repo\saves\<save>", r"<save>.es3", [(LocalLow, r"semiwork\Repo\saves")], ["*.es3"], 2),
    game!("R.I.P. - Reincarnation Insurance Program", "Game screen: gold coins, crystals and hero levels", r"%LOCALAPPDATA%\RIP\Saved\SaveGames", "BTDataSaveGame.sav", [(LocalAppData, r"RIP\Saved\SaveGames")], ["BTDataSaveGame*.sav"], 2),
    game!("Rad Rodgers", "Game screen: ammo, extra lives, gems and level progress", r"%LOCALAPPDATA%\Rad\Saved\SaveGames", r"DustysMemories.sav", [(LocalAppData, r"Rad\Saved\SaveGames")], ["DustysMemories.sav"], 1),
    game!("Raft", "Game screen: a world's day, time, weather and game mode, the items in every storage box, with more added by name, and the recipes left to learn. The player file has health, hunger, thirst, hotbar and inventory in every world. Both have a Max crafting materials button", r"%USERPROFILE%\AppData\LocalLow\Redbeet Interactive\Raft\User\<id>\World\<world>", r"<world>.rgd", [(LocalLow, r"Redbeet Interactive\Raft\User\*\World\*"), (LocalLow, r"Redbeet Interactive\Raft\User\*\Player")], ["*.rgd"], 1),
    game!("Rain World", "Game screen: each slugcat's cycle, food, karma, passages, echoes and reputation, and the unlocked arenas, creatures and safari regions", r"%USERPROFILE%\AppData\LocalLow\Videocult\Rain World", "sav", [(LocalLow, r"Videocult\Rain World")], ["sav"], 1),
    game!("Rally Mechanic Simulator", "Game screen: money, level, experience and fame", r"AppData\LocalLow\Play2ChillSA\RallyMechanicSimulator\Saves", r"<name>.json", [(LocalLow, r"Play2ChillSA\RallyMechanicSimulator\Saves")], ["AutomaticSave_*.json", "QuickSave_*.json"], 1),
    game!("Rambo: The Video Game", "Game screen: skill points, rank and experience", r"%USERPROFILE%\Saved Games\Reef Entertainment\Rambo The Video Game", r"<N>", [(SavedGames, r"Reef Entertainment\Rambo The Video Game")], ["?"], 1),
    game!("Ranch Simulator", "Game screen: money, bullets and tools", r"%LOCALAPPDATA%\Ranch_Simulator\Saved\SaveGames", r"ranchsave_1.sav", [(LocalAppData, r"Ranch_Simulator\Saved\SaveGames")], ["ranchsave_*.sav"], 1),
    game!("Ratchet & Clank: Rift Apart", "Game screen: difficulty, challenge mode, the bolt multiplier and the extras such as infinite ammo and gold weapons", r"Documents\Ratchet & Clank - Rift Apart\<id>", "slot0-s.save", [(Documents, r"Ratchet & Clank - Rift Apart")], ["slot*.save"], 2),
    game!("Ravenous Devils", "Game screen: money, the day and every ingredient", r"%LOCALAPPDATA%\Ravenous_Devils\Saved\SaveGames", r"Save_01.sav", [(LocalAppData, r"Ravenous_Devils\Saved\SaveGames")], ["Save_??.sav"], 1),
    game!("Rayman (PlayStation)", "Game screen: continues, lives, health, the powers, and every level's unlock and Electoon cages; the level totals and the completion rate are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Rayman 2: The Great Escape (N64, emulator saves)", "Game screen: current level, power fists, masks, silver lums, cages and story events of each save slot. Broken cages lengthen the health bar", N64_FOLDER, r"<ROM name>.mpk (Controller Pak, 32 KiB)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Rayman 2*.mpk", "*Rayman 2*.n64"], 3),
    game!("Rayman Redemption", "Game screen: tings, lives and health", r"%LOCALAPPDATA%\RaymanRedemption", "rayrede<n>.txt", [(LocalAppData, "RaymanRedemption")], ["rayrede?.txt"], 1),
    game!("Razed (Switch)", "Game screen: abilities, totals and finished levels", SWITCH_FOLDER, "PlayerGameState_ (title id 0100CB5009A2C000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["PlayerGameState_*"], 4),
    game!("Ready or Not", "Game screen: the best rating, best time and times completed of every mission (LevelStats.sav), and the missions and grades that open rewards (MetaGameProfile.sav). Commander mode (CommanderSlot000.sav): every officer's trait, missions, years of service and stress (a file with the game's checksum in it can only be viewed)", r"%LOCALAPPDATA%\ReadyOrNot\Saved\SaveGames", r"LevelStats.sav, CommanderSlot000.sav, MetaGameProfile.sav", [(LocalAppData, r"ReadyOrNot\Saved\SaveGames")], ["*.sav"], 1),
    game!("Realms of Arkania: Blade of Destiny", "Game screen: each character's money, life points, attributes and skills", "<game folder>", "<save name>.GAM", [(SteamGame("Realms of Arkania 1 BoD Classic"), "")], ["*.gam"], 2),
    game!("Realms of Arkania: Shadows over Riva", "Game screen: each character's money, life points, attributes and skills", r"<game folder>\GAMES", "<save name>.GAM", [(ProgramFilesX86, r"GOG Galaxy\Games\Realms of Arkania 3\GAMES")], ["*.gam"], 1),
    game!("Realms of Arkania: Star Trail", "Game screen: each character's money, life points, attributes and skills", r"<game folder>\GAMES", "<save name>.GAM", [(ProgramFilesX86, r"GOG Galaxy\Games\Realms of Arkania 2\GAMES")], ["*.gam"], 1),
    game!("Recompile", "Game screen: bits, abilities, weapons, and jumps and dashes in the air", r"%USERPROFILE%\AppData\LocalLow\Phigames\Recompile", "Recompile.sav", [(LocalLow, r"Phigames\Recompile")], ["*.sav"], 1),
    game!("Red Dead Redemption", "Game screen: money, honor, fame, the Dead Eye meter and consumables (snake oil, moonshine, chewing tobacco, medicine, tonics, bait, horse pills…); weapons, horses and kit listed as owned. Decrypted and encrypted again with its CRC-32. Story, Hardcore and Undead Nightmare saves of the PC release; PS4 and Switch saves use the same format", r"Documents\Rockstar Games\Red Dead Redemption\Profiles\<id>", r"RDR2SAVE0.SAV, REDDEAD2HCOR0.SAV, RDR2ZOMBIESAVE0.SAV … (the PC port's own names)", [(Documents, r"Rockstar Games\Red Dead Redemption\Profiles\*")], ["*.SAV"], 1),
    game!("Red Dead Redemption 2", "Game screen (story mode, PC): cash, honor, the health, stamina and Dead Eye cores and XP, weight, saved health, camp funds, the satchel's ammunition, consumables, herbs and provisions (gold bars too), horses' bonding XP, dirt and hunger, every gun's wear, rust, soot and dirt, 17 statistics and the clock; bounties are shown. Missing supplies can be added to the satchel (experimental). Challenge ranks for the nine story challenges, and compendium studied, discovered and owned ticks. Decrypted, with every checksum written again and encrypted on save", r"Documents\Rockstar Games\Red Dead Redemption 2\Profiles\<id>", r"SRDR30000 … SRDR30015", [(Documents, r"Rockstar Games\Red Dead Redemption 2\Profiles\*")], ["SRDR*"], 1),
    game!("Red Faction", "Game screen: health, armor and ammunition", r"<Steam library>\steamapps\common\Red Faction\savegame", "*.svl", [(SteamGame("Red Faction"), "savegame")], ["*.svl"], 1),
    game!("Red Wings: American Aces", "Game screen: skill stars, skills, planes and solo missions", r"%USERPROFILE%\AppData\LocalLow\All in! Games\Red Wings_ American Aces", r"MySaveData.save", [(LocalLow, r"All in! Games\Red Wings_ American Aces")], ["MySaveData.save"], 1),
    game!("Redeemer", "Game screen: tablets, manuscripts and the level of every weapon and style", r"%LOCALAPPDATA%\Redeemer\Saved\SaveGames\<number>", r"UpgradesSaveFile.sav", [(LocalAppData, r"Redeemer\Saved\SaveGames\*")], ["UpgradesSaveFile.sav"], 1),
    game!("Redfall", "Game screen: experience, support, medkits, lockpicks, rewire kits, weapons and gear", r"%USERPROFILE%\Saved Games\Arkane Studios\Redfall", "<character>", [(SavedGames, r"Arkane Studios\Redfall")], ["*"], 3),
    game!("Redneck Rampage", "Game screen: health, ammo, weapons and items", r"<Steam library>\steamapps\common\Redneck Rampage\", "GAME<number>.SAV", [(SteamGame("Redneck Rampage"), r"")], ["GAME[0-9].SAV", "*/GAME[0-9].SAV"], 1),
    game!("Reigns", "Game screen: the four powers of your kingdom and the year", r"%USERPROFILE%\AppData\LocalLow\devolver\Reigns", "game_save.dat", [(LocalLow, r"devolver\Reigns")], ["game_save.dat"], 1),
    game!("Remember Me", "Game screen: PMP and Nilin's health", r"Steam\userdata\<account>\228300\remote", r"RememberMeSave<N>\checkpoint.sav", [(SteamUser("228300"), "remote")], ["checkpoint.sav"], 2),
    game!("Remnant 2", "Game screen: every character's traits and trait points, archetype levels, materials, consumables, and the levels of weapons, mutators and relic fragments. World files: the difficulty of the campaign and the adventure, and what each area rolled", r"%LOCALAPPDATA%\Remnant2\Saved\SaveGames\<Steam id> (Microsoft Store and Epic: the same folder under the account)", "profile.sav, save_0.sav …", [(LocalAppData, r"Remnant2\Saved\SaveGames")], ["*.sav"], 2),
    game!("Remnant: From the Ashes", "Game screen: every character's traits, scrap, iron and other materials, consumables, and weapon and armor levels. Experience and trait rank are shown", r"%LOCALAPPDATA%\Remnant\Saved\SaveGames", "profile.sav", [(LocalAppData, r"Remnant\Saved\SaveGames")], ["profile.sav"], 1),
    game!("Ren'Py visual novels", FULL, r"%APPDATA%\RenPy\<game>", "1-1-LT1.save, persistent", [(AppData, "RenPy")], ["*.save", "persistent"], 2),
    game!("Requiem: Avenging Angel", "Game screen: health, essence and ammunition", r"<Steam library>\steamapps\common\Requiem Avenging Angel\Gamers", "RWOTF<NNN>.sav", [(SteamGame("Requiem Avenging Angel"), "Gamers")], ["RWOTF*.sav", "REQQUICK.sav"], 1),
    game!("Rescue 2013: Everyday Heroes", "Game screen: funds, and the fitness, skill, missions and morale of every crew member", r"%USERPROFILE%\AppData\LocalLow\rondomedia GmbH\Rescue2013\Save", r"rescue2013savegame01.save", [(LocalLow, r"rondomedia GmbH\Rescue2013\Save")], ["rescue2013savegame??.save"], 1),
    game!("Resident Evil (PlayStation)", "Game screen: Chris or Jill, health, poison, ink ribbons used, the eight inventory slots and all 48 item box slots with item and quantity (Director's Cut saves too)", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Resident Evil 0 HD Remaster", "Game screen: difficulty, unlocked rewards, and what Rebecca and Billy carry, for every save in the file; the encryption and checksum are handled", r"Steam\userdata\<account>\339340\remote", r"data0.bin", [(SteamUser("339340"), "remote")], ["data0.bin"], 1),
    game!("Resident Evil 2 (2019)", "Game screen: times saved, play time, rank and rank points, enemies killed, shots fired and hit, healing items used and other records, and the counts in the inventory and the item box (items and weapons by name). The save is decrypted with the game's key and its checksum made again on save", r"Steam\userdata\<account>\883710\remote\win64_save", "data000.bin, data001slot.bin …", [(SteamUser("883710"), r"remote\win64_save")], ["data0*.bin"], 1),
    game!("Resident Evil 2 (PlayStation)", "Game screen: health, the inventory and all 64 item box slots with item and quantity", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Resident Evil 3 (2020)", "Game screen: times saved, play time, rank and rank points, enemies killed, Nemesis downs, emergency dodges, deaths and other records, and the counts in the inventory and the item box (items and weapons by name). The save is decrypted with the game's key and its checksum made again on save", r"Steam\userdata\<account>\952060\remote\win64_save", "data000.bin, data001Slot.bin …", [(SteamUser("952060"), r"remote\win64_save")], ["data0*.bin"], 1),
    game!("Resident Evil 3: Nemesis (PlayStation)", "Game screen: health, and the inventory and 64 item box slots of Jill and Carlos with item and quantity", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Resident Evil 4 (2005, GameCube and PlayStation 2)", "Game screen: pesetas, the health of Leon and Ashley, how far each weapon is tuned, and the ammo and treasures you carry", PS2_FOLDER, r"<game>.gci, or the save folder on a PlayStation 2 card", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC"), (Documents, r"PCSX2\memcards")], ["*G4B*.gci", "*Resident Evil 4*.gci", "*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps"], 3),
    game!("Resident Evil 4 (2007)", "Game screen: pesetas, health and ammo", r"<game folder>", "savedata.dat", [(ProgramFilesX86, r"CAPCOM\RESIDENT EVIL 4")], ["savedata.dat"], 1),
    game!("Resident Evil 4 (2023)", "Game screen: pesetas, spinels and the counts of everything in the attaché case, by name (weapons, ammo, herbs, treasures, key items and charms)", r"Steam\userdata\<account>\2050650\remote\win64_save", "data*.bin", [(SteamUser("2050650"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Resident Evil 5", "Game screen: money, exchange points and the Bonus Features bought (costumes, screen filters, infinite ammo, library files) (Steam edition); the save is decrypted and its checksum made again. The old Games for Windows Live save isn't supported", r"Steam\userdata\<account>\21690\remote", "savedata.bin", [(SteamUser("21690"), "remote")], ["savedata.bin"], 1),
    game!("Resident Evil 6", "Game screen: skill points", r"Steam\userdata\<account>\221040\remote", r"savedata.bin", [(SteamUser("221040"), "remote")], ["savedata.bin"], 1),
    game!("Resident Evil 7: Biohazard", "Game screen: rank points, restarts, play time and Ethan's health, and the items Ethan and Mia carry and those in the item box, by the game's item names. The save is decrypted with the game's key and its checksum made again on save", r"Steam\userdata\<account>\418370\remote\win64_save", "data000.bin, data001slot.bin …", [(SteamUser("418370"), r"remote\win64_save")], ["data0*.bin"], 1),
    game!("Resident Evil HD Remaster", "Game screen: the ammo, herbs, sprays, ink ribbons and defense items carried or kept in the item box, for every save in the file; the encryption and checksum are handled", r"Steam\userdata\<account>\304240\remote", r"biodata.bin", [(SteamUser("304240"), "remote")], ["biodata.bin"], 1),
    game!("Resident Evil Requiem", "Game screen: health of the player and other characters, money, every item by name with its count and the ammo it holds, and the save count", r"Steam\userdata\<account>\3764200\remote\win64_save", "data*.bin", [(SteamUser("3764200"), r"remote\win64_save")], ["*.bin"], 1),
    game!("Resident Evil Village", "Game screen: lei, rank points, health, deaths, lei spent, items crafted and the stack sizes in the inventory; a second screen for data00-1.bin edits CP and the number of clears. The save is decrypted with the game's key and its checksum made again on save", r"Steam\userdata\<account>\1196590\remote\win64_save", "data000.bin, data001Slot.bin …, data00-1.bin (CP)", [(SteamUser("1196590"), r"remote\win64_save")], ["data0*.bin"], 1),
    game!("Resident Evil Zero (GameCube saves)", "Game screen: health, outfits, items and ammo of both characters, difficulty, unlocked extras, maps and files", GC_FOLDER, r"<game>.gci", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*GBZ*.gci", "*Resident Evil*Zero*.gci"], 3),
    game!("ReStory: Chill Electronics Repairs", "Game screen: the money in your wallet", r"%USERPROFILE%\AppData\LocalLow\Mandragora\Restory\SaveData", "Story.slot*.restory", [(LocalLow, r"Mandragora\Restory\SaveData")], ["*.restory"], 2),
    game!("Retail Hell", "Game screen: the money and the food in stock on every day", r"%LOCALAPPDATA%\RetailHell\Saved\SaveGames\Runs", r"Retail_<id>.sav", [(LocalAppData, r"RetailHell\Saved\SaveGames\Runs")], ["Retail_*.sav"], 1),
    game!("Return to Castle Wolfenstein", "Game screen: health, armor, ammo and weapons", r"<Steam library>\steamapps\common\Return to Castle Wolfenstein\Main\save", "*.svg", [(SteamGame("Return to Castle Wolfenstein"), r"Main\save")], ["*.svg"], 1),
    game!("Return to Krondor", "Game screen: each party member's level, experience, advancement points, health and spell points, and the items they carry", r"<install folder>\Books", r"*.rtk", [(SteamGame("Return to Krondor"), r"Books")], ["*.rtk"], 1),
    game!("Returnal", "Game screen: ether and weapon trait levels in the first, and the obolites, keys, proficiency and weapon level of a suspended cycle in the second", r"%LOCALAPPDATA%\Returnal\Steam\Saved\SaveGames", "SaveProfile.sav, SaveProfile.susres.sav", [(LocalAppData, r"Returnal\Steam\Saved\SaveGames")], ["SaveProfile.sav", "SaveProfile.susres.sav"], 1),
    game!("Revenge of the Savage Planet", "Game screen: the stash resources (cash, carbon, silicon, aluminium), the bag's items and the completion percentage", r"%LOCALAPPDATA%\RevengeOfTheSavagePlanet\Saved\SaveGames", r"PlayerSave_N.sav (with dated backups)", [(LocalAppData, r"RevengeOfTheSavagePlanet\Saved\SaveGames")], ["PlayerSave_*.sav"], 1),
    game!("REZ PLZ", "Game screen: finished levels, secrets and deaths", r"%USERPROFILE%\AppData\LocalLow\Long Neck Games\REZ PLZ", "saveFileOneRef.dat", [(LocalLow, r"Long Neck Games\REZ PLZ")], ["saveFile*Ref.dat"], 1),
    game!("Rhythm Doctor", "Game screen: the rank of each level", r"(open the file with the file browser)", "slot1.rdsave", [(SteamGame("Rhythm Doctor"), "User")], ["*.rdsave"], 1),
    game!("RIDE 3", "Game screen: credits, experience and events won", r"%LOCALAPPDATA%\ride3\Saved\SaveGames", r"PlayerProfile.sav", [(LocalAppData, r"ride3\Saved\SaveGames")], ["PlayerProfile.sav"], 1),
    game!("RIDE 4", "Game screen: credits and experience", r"%LOCALAPPDATA%\ride4\Saved\SaveGames", r"PlayerProfile.sav", [(LocalAppData, r"ride4\Saved\SaveGames")], ["PlayerProfile.sav"], 1),
    game!("Ridge Racer Unbounded", "Game screen: domination points, score, and which districts are locked or dominated", r"Steam\userdata\<Steam id>\202310\local\ridge racer unbounded", r"savepool.xml", [(SteamUser("202310"), r"local\ridge racer unbounded")], ["savepool.xml"], 1),
    game!("RimWorld", FULL, r"%USERPROFILE%\AppData\LocalLow\Ludeon Studios\RimWorld by Ludeon Studios\Saves", "<colony>.rws", [(LocalLow, r"Ludeon Studios\RimWorld by Ludeon Studios\Saves")], ["*.rws"], 1),
    game!("Rise of Industry", "Game screen: money, and unlimited money on or off", r"%APPDATA%\RiseOfIndustry", "a .sav file named after the save", [(AppData, "RiseOfIndustry")], ["*.sav"], 1),
    game!("Rise of Nations: Rise of Legends", "Game screen: wealth, and military, research, magic and hero points of the campaign", r"Documents\My Games\Rise of Legends\<player>\Saves", r"CTW_<campaign>.sav", [(Documents, r"My Games\Rise of Legends")], ["CTW_*.sav"], 4),
    game!("Rise of the Argonauts", "Game screen: every power of Ares, Hermes, Apollo and Athena, and the weapons, shields and armour you own", r"Documents\My Games\Rise of the Argonauts", r"ArgoSave_<N>.sav, ArgoSave_Auto.sav", [(Documents, r"My Games\Rise of the Argonauts")], ["ArgoSave_*.sav"], 1),
    game!("Rise of the Tomb Raider", "Game screen: experience, skill points, Byzantine coins, materials and ammo", r"Steam\userdata\<account>\391220\remote", "save<n>.dat, lastcamp.dat, lastauto.dat, profile.dat", [(SteamUser("391220"), "remote")], ["*.dat"], 1),
    game!("Risen", "Game screen: gold, learning points, attributes, every skill and the items in your bag", r"%LOCALAPPDATA%\Risen\SaveGames", "*.save", [(LocalAppData, r"Risen\SaveGames"), (SavedGames, r"Risen\SaveGames")], ["*.save"], 2),
    game!("Risen 2: Dark Waters", "Game screen: gold, glory and the five talents", r"%USERPROFILE%\Saved Games\Risen2\SaveGames", "SaveData_0000.save", [(SavedGames, r"Risen2\SaveGames")], ["*.save"], 1),
    game!("Risen 3: Titan Lords", "Game screen: gold, glory, soul and seven attributes", r"%USERPROFILE%\Saved Games\Risen3\SaveGames", "SaveData_<N>.save", [(SavedGames, r"Risen3\SaveGames")], ["SaveData_*.save"], 1),
    game!("Risk of Rain 2", "Game screen: Lunar coins, coins collected and play time of a profile XML. Unlocks and logbook lists are in the Tree", r"Steam\userdata\<account>\632360\remote\UserProfiles", r"<profile id>.xml", [(SteamUser("632360"), r"remote\UserProfiles")], ["*.xml"], 1),
    game!("Risk of Rain Returns", "Game screen: totals and records across your runs", r"Steam\userdata\<account>\1337520\remote", r"save.json", [(SteamUser("1337520"), r"remote")], ["save.json"], 1),
    game!("River City Girls", "Game screen: money, level, experience and stat points of Misako, Kyoko, Kunio and Riki for each save slot", r"%USERPROFILE%\AppData\LocalLow\WayForward Technologies\River City Girls\_savedata", r"savefile.sav", [(LocalLow, r"WayForward Technologies\River City Girls\_savedata")], ["savefile.sav"], 1),
    game!("River City Girls 2", "Game screen: money and experience of all six fighters for each save slot, difficulty and New Game+", r"AppData\LocalLow\WayForward Technologies\River City Girls 2\_savedata", r"Default.sav", [(LocalLow, r"WayForward Technologies\River City Girls 2\_savedata")], ["Default.sav"], 1),
    game!("River City Ransom: Underground", "Game screen: money, and the experience of each character", r"<install folder>\Saves", "savegame<slot>.sav", [(SteamGame("River City Ransom Underground"), "Saves")], ["savegame*.sav"], 2),
    game!("River Tails: Stronger Together", "Game screen: the radishes you spend on outfits", r"AppData\LocalLow\Kid Onion Studio\River Tails - Stronger Together", r"RiverTails_save.sav", [(LocalLow, r"Kid Onion Studio\River Tails - Stronger Together")], ["RiverTails_save.sav"], 1),
    game!("Road 96", "Game screen: money, energy and karma (and their values before the current stop), from the plain JSON context.sav", r"%USERPROFILE%\AppData\LocalLow\DigixArt\Road 96\Saves", "context.sav", [(LocalLow, r"DigixArt\Road 96\Saves")], ["context.sav"], 1),
    game!("Road Redemption", "Game screen: the permanent upgrade ranks, unlocks, bikes and armor, kills, wins and the XP carried over", r"%USERPROFILE%\AppData\LocalLow\<studio>\Road Redemption\Saves", r"N_N.save", [(LocalLow, r"*\Road Redemption\Saves"), (Documents, r"Road Redemption\Saves")], ["*.save"], 1),
    game!("RoadCraft", "Game screen: company name, money, company experience, recovery coins of every map and statistics", r"%LOCALAPPDATA%\Saber\RoadCraftGame\storage\steam\user\<account>\Main\save\SLOT_<number>", r"CompleteSave", [(LocalAppData, r"Saber\RoadCraftGame\storage\steam\user\*\Main\save\*")], ["CompleteSave"], 1),
    game!("Robin Hood: The Legend of Sherwood", "Game screen: money, clovers, score, and the health, combat and archery skill and supplies of every merry man", r"<Steam library>\steamapps\common\Robin Hood\Savegame (GOG: GOG Games\Robin Hood\Savegame)", "Savegame_<n>, QuickSave, Sherwood", [(SteamGame("Robin Hood"), r""), (SteamGame("Robin Hood The Legend of Sherwood"), r""), (ProgramFilesX86, r"GOG Galaxy\Games\Robin Hood"), (ProgramFilesX86, r"GOG Galaxy\Games\Robin Hood - The Legend of Sherwood")], ["Savegame_*", "QuickSave", "ExQuickSave", "Continue", "Restart", "Sherwood"], 4),
    game!("RoboCop: Rogue City", "Game screen: free skill points, all eight skills, OCP batteries, pipe bombs and ammo, in the game and Unfinished Business", r"%LOCALAPPDATA%\RoboCop\Saved\SaveGames", r"*.sav", [(LocalAppData, r"RoboCop*\Saved\SaveGames")], ["Autosave*.sav", "?? - *.sav"], 1),
    game!("Roboquest", "Game screen: wrenches, wrenches spent, difficulty, class, player level and the run statistics. Plain Unreal GVAS", r"%LOCALAPPDATA%\RoboQuest\Saved\SaveGames", r"RQProfile.sav", [(LocalAppData, r"RoboQuest\Saved\SaveGames")], ["RQProfile*.sav"], 1),
    game!("Rogue Galaxy (PlayStation 2)", "Game screen: zehn, hunter points, and the level, HP, AP and stats of all eight party members", PS2_FOLDER, r"<game id>LV5RG_00 … (one per save)", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps"], 3),
    game!("Rogue Legacy", "Game screens: the heir's gold, health, mana, class, traits, spells, special item, bonus stats, bosses and hours played (RogueLegacyPlayer.rcdat), and the manor's skill levels (RogueLegacyBP.rcdat), each limited to what the manor allows", r"Documents\SavedGames\RogueLegacy\RogueLegacyStorageContainer\AllPlayers\Profile<N>", "RogueLegacyPlayer.rcdat, RogueLegacyBP.rcdat (and the AutoSave_ copies)", [(Documents, r"SavedGames\RogueLegacy"), (Documents, r"RogueLegacy")], ["*.rcdat"], 4),
    game!("Rogue Legacy 2", "Game screen: gold, ore, aether and the Living Safe, the heir's name, class, weapon, talent, spell and traits, New Game Plus and the house rules (Player.rc2dat). The other files open as .NET data with every value by name", r"%USERPROFILE%\AppData\LocalLow\Cellar Door Games\Rogue Legacy 2\Saves\Steam\<user id>\<profile>", "Player.rc2dat (and the other .rc2dat files)", [(LocalLow, r"Cellar Door Games\Rogue Legacy 2\Saves")], ["*.rc2dat"], 4),
    game!("RollerCoaster Tycoon", "Game screen: a saved park's cash, bank loan, maximum loan and entrance fee (Added Attractions and Loopy Landscapes parks too); the file's run-length packing is opened and closed for you", r"<install folder>\Saved Games (Steam: <Steam library>\steamapps\common\RollerCoaster Tycoon Deluxe\Saved Games)", "<park name>.SV4", [(SteamGame("RollerCoaster Tycoon Deluxe"), "Saved Games"), (SteamGame("RollerCoaster Tycoon"), "Saved Games"), (ProgramFilesX86, r"Atari\RollerCoaster Tycoon\Saved Games")], ["*.SV4"], 1),
    game!("RollerCoaster Tycoon 2", "Game screen: a saved park's cash, loan, prices, rules, goal and research, how every guest feels, and the price and reliability of every ride", r"<install folder>\Saved Games (Steam: <Steam library>\steamapps\common\Rollercoaster Tycoon 2\Saved Games)", "<park name>.SV6", [(SteamGame("Rollercoaster Tycoon 2"), "Saved Games"), (SteamGame("RollerCoaster Tycoon 2 Triple Thrill Pack"), "Saved Games")], ["*.SV6"], 1),
    game!("Romance of the Three Kingdoms XII", "Game screen: the leadership, war, intelligence and politics of the officers you made", r"Documents\KOEI\San12TC\EDIT", r"MakeData.s12", [(Documents, r"KOEI")], ["MakeData.s12"], 3),
    game!("RPG Maker 2000 / 2003 games", FULL, r"Inside each game's folder, beside RPG_RT.exe", "Save01.lsd, Save02.lsd …", [(SteamGame(""), "*")], ["Save*.lsd"], 2),
    game!("RPG Maker MV / MZ games", FULL, r"Inside each game's folder: www\save (MV) or save (MZ); Steam games are found in steamapps\common", r"file1.rpgsave, file2.rpgsave … (MZ: file1.rmmzsave)", [(SteamGame(""), r"*\www\save"), (SteamGame(""), r"*\save")], ["file*.rpgsave", "file*.rmmzsave"], 1),
    game!("RPG Maker VX and VX Ace games", FULL, r"Inside each game's folder (Steam games are found in steamapps\common)", "Save1.rvdata, Save01.rvdata2 …", [(SteamGame(""), "*")], ["Save*.rvdata", "Save*.rvdata2"], 2),
    game!("RPG Maker XP games", FULL, r"Inside each game's folder (Steam games are found in steamapps\common)", "Save1.rxdata, Save2.rxdata …", [(SteamGame(""), "*")], ["Save*.rxdata"], 2),
    game!("Rudolph The Red Nosed Reindeer", "Game screen: money", r"%USERPROFILE%\AppData\LocalLow\Headless Chicken Games\Rudolph The Red Nosed Reindeer", r"Slot<n>.es3", [(LocalLow, r"Headless Chicken Games\Rudolph The Red Nosed Reindeer")], ["Slot?.es3"], 1),
    game!("Ruined King: A League of Legends Story", "Game screen: gold, shadow coins, crafting materials, consumables and fish", r"%USERPROFILE%\AppData\LocalLow\Airship Syndicate\Ruined King", "Save01", [(LocalLow, r"Airship Syndicate\Ruined King")], ["Save0*", "Autosave*"], 3),
    game!("Runbow", "Game screen: the medals of the adventure and of the space adventure", r"AppData\LocalLow\13AM Games\RUNBOW", r"runb.bow", [(LocalLow, r"13AM Games\RUNBOW")], ["runb.bow"], 1),
    game!("Rune Classic", "Game screen: health and rune power", r"<Steam library>\steamapps\common\Rune Classic\Save", "Save<number>.usa", [(SteamGame("Rune Classic"), r"Save")], ["*.usa"], 1),
    game!("Rune Factory 4 Special", FULL, r"%APPDATA%\Rune Factory 4 Special", "rf4_s01.sav … (rf4_sys.sav is the system save)", [(AppData, "Rune Factory 4 Special")], ["rf4_s*.sav"], 1),
    game!("Rune II", "Game screen: health, level, experience and every item in the inventory and vault", r"%LOCALAPPDATA%\Rune\Saved\SaveGames", r"PlayerSave_<id>.sav", [(LocalAppData, r"Rune\Saved\SaveGames")], ["PlayerSave_*.sav"], 1),
    game!("République", "Game screen: the money Hope can spend", r"%USERPROFILE%\AppData\LocalLow\Camouflaj\R__publique\<account>\Save", r"UserSlot<n>_Player.save", [(LocalLow, "Camouflaj")], ["UserSlot*_Player.save"], 4),
    game!("S.T.A.L.K.E.R.: Call of Pripyat", STALKER, r"%PUBLIC%\Documents\STALKER-COP\savedgames (Steam: <game folder>\_appdata_\savedgames)", "<name>.scop", [(SteamGame("Stalker Call of Pripyat"), r"_appdata_\savedgames"), (Documents, r"STALKER-COP\savedgames")], ["*.scop"], 1),
    game!("S.T.A.L.K.E.R.: Clear Sky", STALKER, r"%PUBLIC%\Documents\stalker-stcs\savedgames (Steam: <game folder>\_appdata_\savedgames)", "<name>.sav", [(SteamGame("STALKER Clear Sky"), r"_appdata_\savedgames"), (Documents, r"stalker-stcs\savedgames")], ["*.sav"], 1),
    game!("S.T.A.L.K.E.R.: Shadow of Chernobyl", STALKER, r"%PUBLIC%\Documents\STALKER-SHOC\savedgames (Steam: <game folder>\_appdata_\savedgames)", "<name>.sav", [(SteamGame("Stalker Shadow of Chernobyl"), r"_appdata_\savedgames"), (Documents, r"STALKER-SHOC\savedgames")], ["*.sav"], 1),
    game!("Sable", "Game screen: Cuts and everything you carry, with how many", r"%USERPROFILE%\AppData\LocalLow\Shedworks\Sable\SaveData", "sable_data_ and eight letters", [(LocalLow, r"Shedworks\Sable\SaveData")], ["sable_data_????????"], 1),
    game!("Sacred", "Game screen: health, attributes and skills", r"<install folder>\save", "hero<number>.pax", [(SteamGame("Sacred Gold"), "save")], ["hero*.pax"], 1),
    game!("Sacred 2: Fallen Angel", "Game screen: gold, attributes and skills", r"<Saved Games>\Ascaron Entertainment\Sacred 2", "hero<number>.sacred2save", [(SavedGames, r"Ascaron Entertainment\Sacred 2"), (LocalAppData, r"Ascaron Entertainment\Sacred 2")], ["*.sacred2save"], 1),
    game!("SaGa Frontier (PlayStation)", "Game screen: Your credits, the HP, LP, WP, JP, stats and equipment of every character, and the items in the bag", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("SaGa Frontier 2 (PlayStation)", "Game screen: Your chips, the HP, LP, WP, SP, crowns, skill levels, equipment and arts of every character, and all 64 item places", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Saints Row (2022)", "Game screen: cash, experience, perks and weapon skins", r"<install folder>\sr5\_cloudfolder\saves\SR", "Save<number>.sf_pc, AUTOSAVE1.sf_pc", [(SteamGame("Saints Row"), r"sr5\_cloudfolder\saves\SR")], ["Save*.sf_pc", "AUTOSAVE*.sf_pc"], 1),
    game!("Saints Row 2", "Game screen: cash", r"%LOCALAPPDATA%\THQ\Saints Row 2", "<number>.bbsave", [(LocalAppData, r"THQ\Saints Row 2")], ["*.bbsave"], 1),
    game!("Saints Row IV", "Game screen: cash (in cents), data clusters, respect level and respect; the save's checksum (CRC-32) is rewritten", r"Steam\userdata\<account>\206420\remote", "sr4save_0.sr4s_pc or sr3save_00.sr3s_pc …", [(SteamUser("206420"), "remote")], ["sr4save_*.sr4s_pc", "sr3save_*.sr3s_pc"], 1),
    game!("Saints Row: The Third (and Remastered)", "Game screen: cash and the crib stash (in cents), respect level and respect, stunt jumps, barnstorms and difficulty; the save's checksum (CRC-32) is rewritten", r"Steam\userdata\<account>\55230\remote (Remastered: 978300)", "sr3save_00.sr3s_pc …", [(SteamUser("55230"), "remote"), (SteamUser("978300"), "remote")], ["sr3save_*.sr3s_pc"], 1),
    game!("Saloon Simulator", "Game screen: money, ice, the bottles behind the bar, spices, the size of the storage room, and everything bought for the saloon", r"%LOCALAPPDATA%\SaloonSimulator\Saved\SaveGames", "<save name>.sav", [(LocalAppData, r"SaloonSimulator\Saved\SaveGames")], ["*.sav"], 1),
    game!("Salt and Sanctuary", "Game screen: level, salt, gold, kills, deaths, sanctuary rests, corruption, the playthrough number, your creed, and your standing and devotion with each creed", r"Documents\Salt and Sanctuary\savedata", "dat<n>.slv (one per character)", [(Documents, r"Salt and Sanctuary\savedata")], ["dat*.slv"], 1),
    game!("Samson: A Tyndalston Story", "Game screen: money, debt, skill points, painkillers, health and adrenaline", r"%LOCALAPPDATA%\Samson\Saved\SaveGames", r"SaveGame.sav", [(LocalAppData, r"Samson\Saved\SaveGames")], ["SaveGame*.sav"], 1),
    game!("Samurai Jack: Battle Through Time (Switch)", "Game screen: money, skill points, health and energy of the first save slot", SWITCH_FOLDER, "SaveData (title id 01006C600E46E000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["SaveData"], 4),
    game!("Samurai Warriors 2", "Game screen (the original PC release): money and the stored stats of each unlocked officer; the checksum is rewritten", r"Documents\KOEI\Samurai Warriors 2", "save.dat", [(Documents, r"KOEI\Samurai Warriors 2")], ["save.dat"], 1),
    game!("Samurai Warriors 4-II", "Game screen: Gold, the five strategy tomes and every officer's Health, Attack, Defense, Riding and Speed bonuses; the stream cipher, section sums and checksum are rewritten", r"Documents\KoeiTecmo\SAMURAI WARRIORS 4-II\Savedata", "SAVEDATA0000.dat", [(Documents, r"KoeiTecmo\SAMURAI WARRIORS 4-II\Savedata")], ["SAVEDATA0000.dat"], 1),
    game!("Samurai Warriors 5", "Game screen: gold, the Dojo's stock EXP, shared skill points and stock weapon mastery, and the lumber, mineral and fabric of the castle; decrypted with your Steam account number and encrypted again on save", r"Documents\KoeiTecmo\SAMURAI WARRIORS 5\Savedata", "SAVEDATA00.BIN", [(Documents, r"KoeiTecmo\SAMURAI WARRIORS 5\Savedata")], ["SAVEDATA00.BIN"], 1),
    game!("Sanguo Lizhi Zhuan 2", "Game screen: money, and the party's HP and MP", "the game's own folder", "tks<slot>.sav", [(ProgramFilesX86, "三国立志传2"), (ProgramFilesX86, "三國立志傳2")], ["tks*.sav"], 3),
    game!("Satellite Reign", "Game screen: your funds, each agent's level, experience and skill points, and the researcher, scientist, doctor and kill counters", r"%LOCALAPPDATA%\SatelliteReign\<profile>", r"srbSave<N>.xml, srbAutoSave.xml", [(LocalAppData, r"SatelliteReign")], ["srbSave*.xml", "srbAutoSave.xml"], 2),
    game!("Satisfactory", "Game screen: the items in your inventory and every storage container (counts up to the stack size, materials added to empty slots, Max crafting materials), the Dimensional Depot, unlocked milestones, MAM research, alternate recipes and AWESOME Shop purchases, and the power slugs picked up. Saves from Update 6 to 1.2", r"%LOCALAPPDATA%\FactoryGame\Saved\SaveGames\<Steam id>", "<session name>_autosave_0.sav", [(LocalAppData, r"FactoryGame\Saved\SaveGames")], ["*.sav"], 2),
    game!("Schedule I", SCHEDULE_I, r"%USERPROFILE%\AppData\LocalLow\TVGS\Schedule I\Saves\<Steam id>\SaveGame_<n>", r"Money.json, Rank.json, Inventory.json, Products.json, NPCs.json, … (open one file at a time)", [(LocalLow, r"TVGS\Schedule I\Saves")], ["Money.json", "Rank.json", "Time.json", "Game.json", "Inventory.json", "WorldStorageEntities.json", "NPCs.json", "Products.json", "Barn.json", "Bungalow.json", "Docks Warehouse.json", "Hyland Manor.json", "Motel Room.json", "Sewer Office.json", "Storage Unit.json", "Sweatshop.json"], 4),
    game!("Scrapland", "Game screen: money and lives", r"<Steam library>\steamapps\common\Scrapland\Save", "Save<number>.sav", [(SteamGame("Scrapland"), r"Save")], ["Save*.sav"], 1),
    game!("Scrapnaut", "Game screen: health, hunger, oxygen and the points to spend", r"%USERPROFILE%\AppData\LocalLow\SpiffyBit\Scrapnaut\Saves", r"save1.json", [(LocalLow, r"SpiffyBit\Scrapnaut\Saves")], ["save*.json"], 1),
    game!("Sea Dogs: To Each His Own", "Game screen: money, doubloons, reputation, health, skills, attributes, the ship, its crew and cargo", r"<install folder>\SAVE\<captain>", r"<save name>", [(SteamGame("Sea Dogs To Each His Own"), "SAVE")], ["*"], 2),
    game!("Sea of Stars", "Game screen: the party's level and experience, gold and deaths. The length-prefixed JSON is unpacked and packed again for you", r"%USERPROFILE%\AppData\LocalLow\Sabotage Studio\Sea of Stars", r"SOS_SaveSlotN.sos (and Autosave_SOS_SaveSlotN.sos)", [(LocalLow, r"Sabotage Studio\Sea of Stars")], ["*SOS_SaveSlot*.sos"], 1),
    game!("Secret of Mana (2018)", "Game screen: money, each hero's experience, HP and MP, the healing items, and the weapon and magic skills", r"Documents\My Games\Secret of Mana", "slot_01.sav, slot_auto.sav", [(Documents, r"My Games\Secret of Mana")], ["slot_*.sav"], 1),
    game!("Secret of Mana (SNES, emulator saves)", "Game screen: for each of the four slots money, each hero's level, experience, HP and MP, and every weapon and spirit's level and experience. Each slot's checksum is kept right", SNES_FOLDER, r"<ROM name>.srm (8 KiB)", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Secret of Mana*.srm", "*Secret of Mana*.sav"], 4),
    game!("Sekiro: Shadows Die Twice", FULL, r"%APPDATA%\Sekiro\<Steam id>", "S0000.sl2", [(AppData, "Sekiro")], ["S0000.sl2"], 2),
    game!("Serial Cleaner", "Game screen: finished day and night levels and each level's state", r"%USERPROFILE%\AppData\LocalLow\iFun4all\Serial Cleaner", "data.sav", [(LocalLow, r"iFun4all\Serial Cleaner")], ["data.sav"], 1),
    game!("Serious Sam: The First Encounter", "Game screen: health, armor, ammo and weapons", r"<Steam library>\steamapps\common\Serious Sam Classic The First Encounter\SaveGame\Player0", "SaveGame<number>.sav", [(SteamGame("Serious Sam Classic The First Encounter"), r"SaveGame\Player0")], ["SaveGame*.sav"], 1),
    game!("Serious Sam: The Second Encounter", "Game screen: health, armor, ammo and weapons", r"<Steam library>\steamapps\common\Serious Sam Classic The Second Encounter\SaveGame\Player0", "SaveGame<number>.sav", [(SteamGame("Serious Sam Classic The Second Encounter"), r"SaveGame\Player0")], ["SaveGame*.sav"], 1),
    game!("Serpent's Gaze", "Game screen: runs, aspects, weapons, seeds, blessings, relics and boss kills", r"%LOCALAPPDATA%\SerpentsGaze\Saved\SaveGames\Steam", "profile_<number>.sav", [(LocalAppData, r"SerpentsGaze\Saved\SaveGames")], ["profile_?.sav"], 3),
    game!("Shade: Wrath of Angels", "Game screen: health and ammo", r"<game folder>\save", "l<number>.sav", [(ProgramFilesX86, r"Shade - Wrath of Angels\save")], ["l*.sav"], 1),
    game!("Shadow Fight 2", "Game screen: coins, gems, level, experience and forge materials", r"(open the file with the file browser)", "users.xml", [(LocalLow, "Nekki")], ["*users.xml"], 2),
    game!("Shadow of the Tomb Raider", "Game screen: experience, skill points, gold pieces, materials and ammo", r"Steam\userdata\<account>\750920\remote", "save<n>.dat, lastcamp.dat, lastauto.dat, profile.dat", [(SteamUser("750920"), "remote")], ["*.dat"], 1),
    game!("Shadow Warrior (1997)", "Game screen: health, armor, ammo, weapons and items", r"<Steam library>\steamapps\common\Shadow Warrior Original\game", "GAME<number>.SAV", [(SteamGame("Shadow Warrior Original"), r"game")], ["GAME[0-9].SAV", "*/GAME[0-9].SAV"], 1),
    game!("Shadow Warrior 2", "Game screen: level, experience, money, crystal points, perk points, health, mana, rage, every kind of ammunition and the level of 36 skills. Weapons and upgrades are in the Tree", r"%USERPROFILE%\Saved Games\Flying Wild Hog\Shadow Warrior 2\profiles\<id>", "save_auto.bin (the player), progress.bin and save_auto_level_*.bin", [(SavedGames, r"Flying Wild Hog\Shadow Warrior 2\profiles\*")], ["save_auto*.bin", "progress*.bin"], 2),
    game!("Shadow Warrior 3", "Game screen: health and the ammunition of every weapon", r"%LOCALAPPDATA%\SW3\Saved\SaveGames", r"SaveSlotIndex1.sav", [(LocalAppData, r"SW3\Saved\SaveGames")], ["SaveSlotIndex?.sav"], 1),
    game!("Shadowgrounds: Survivor", "Game screen: weapons, ammo, medikits and upgrade parts for all three survivors", r"<Steam library>\steamapps\common\Shadowgrounds Survivor\Profiles", "save_<number>.dhs", [(SteamGame("Shadowgrounds Survivor"), r"Profiles")], ["save_*.dhs"], 1),
    game!("Shadowrun Returns", "Game screen: nuyen and the points put into Body, Quickness, Strength, Charisma, Intelligence and Willpower, for your last save and for every earlier point the game can go back to", r"%LOCALAPPDATA%\Harebrained Schemes\Shadowrun Returns\Saves", "<save id>.sav, quicksave.sav", [(LocalAppData, r"Harebrained Schemes\Shadowrun Returns\Saves")], ["*.sav"], 1),
    game!("Shadowrun: Dragonfall - Director's Cut", "Game screen: nuyen and the points put into Body, Quickness, Strength, Charisma, Intelligence and Willpower, for your last save and for every earlier point the game can go back to", r"%LOCALAPPDATA%\Harebrained Schemes\Shadowrun Dragonfall Director's Cut\Saves", "<save id>.sav, quicksave.sav", [(LocalAppData, r"Harebrained Schemes\Shadowrun Dragonfall Director's Cut\Saves")], ["*.sav"], 1),
    game!("Shadowrun: Hong Kong", "Game screen: nuyen and the points put into Body, Quickness, Strength, Charisma, Intelligence and Willpower, for your last save and for every earlier point the game can go back to", r"%LOCALAPPDATA%\Harebrained Schemes\Shadowrun Hong Kong\Saves", "<save id>.sav, quicksave.sav", [(LocalAppData, r"Harebrained Schemes\Shadowrun Hong Kong\Saves")], ["*.sav"], 1),
    game!("Shadows of the Damned: Hella Remastered", "Game screen: health, white and red gems and ammunition", r"%USERPROFILE%\Saved Games\Shadows Of The Damned", "AUTOSAVE0.sav", [(SavedGames, "Shadows Of The Damned")], ["AUTOSAVE*.sav"], 2),
    game!("Shape of Dreams", "Game screen: stardust, spent stardust, completed reveries and the preferred traveler and difficulty from the profile file, and the mastery level, mastery points and record of every traveler from the stats file", r"%USERPROFILE%\AppData\LocalLow\Lizard Smoothie\Shape of Dreams\QuickSave", "r_profile<id>.json, r_stats<id>.json", [(LocalLow, r"Lizard Smoothie\Shape of Dreams\QuickSave")], ["r_profile*.json", "r_stats*.json"], 1),
    game!("Shenmue I", "Game screen: money, tokens, moves and capsule toys", r"Steam\userdata\<account>\758330\remote\sm1saves", "SHENMUE1_<number>", [(SteamUser("758330"), r"remote\sm1saves")], ["shenmue1_*"], 1),
    game!("Shenmue II", "Game screen: money, tokens, moves and capsule toys", r"Steam\userdata\<account>\758330\remote\sm2saves", "Game Data <number>", [(SteamUser("758330"), r"remote\sm2saves")], ["game data *"], 1),
    game!("Shenmue III", "Game screen: money and training experience", r"%LOCALAPPDATA%\Shenmue3\Saved\SaveGames", r"Slot<n>.sav", [(LocalAppData, r"Shenmue3\Saved\SaveGames")], ["Slot*.sav", "System*.sav"], 1),
    game!("Shift 87", "Game screen: anomalies seen and whether the game is finished", r"%USERPROFILE%\AppData\LocalLow\Pixelsplit\Shift87\saves", "Slot <n>.save", [(LocalLow, r"Pixelsplit\Shift87\saves")], ["*.save"], 1),
    game!("Shin Megami Tensei: Lucifer's Call (PlayStation 2)", "Game screen: Macca and the playthrough cycle, the protagonist's and each demon's level, experience, HP, MP, stats and skills, the stock of every item and gem, and the special items. USA and Europe saves", PS2_FOLDER, r"<game id> save folder (the save file inside it, named like the folder)", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin"], 3),
    game!("Shining Force (Genesis, emulator saves)", "Game screen: gold, the squad, every character's stats, items and spells for all three slots", GENESIS_FOLDER, r"<ROM name>.srm", [(Documents, "Kega Fusion"), (Documents, "ROMs")], ["*Shining Force (*.srm", "*Shining Force (*.sav", "Shining Force.srm", "Shining Force.sav"], 3),
    game!("Shining Force III (Saturn, emulator saves)", "Game screen for all three scenarios: gold, difficulty, everyone's level, stats, items and spells, and the headquarters' weapons and items", SATURN_FOLDER, r"<ROM name>.bkr or .bcr", [(Documents, "Mednafen"), (Documents, "ROMs")], ["*Shining Force III*.bkr", "*Shining Force III*.bcr"], 3),
    game!("Shining Resonance Refrain", "Game screen: money, each character's experience, HP, MP and affection, every item and material, and a Max crafting materials button", r"Steam\userdata\<account>\809890\remote", r"PLAYDATA<N>.DAT", [(SteamUser("809890"), r"remote")], ["PLAYDATA?.DAT"], 1),
    game!("Shining the Holy Ark (Saturn, emulator saves)", "Game screen: gold, everyone's level, experience, stats, items and spells, and the pixies found", SATURN_FOLDER, r"<ROM name>.bkr or .bcr", [(Documents, "Mednafen"), (Documents, "ROMs")], ["*Shining the Holy Ark*.bkr", "*Shining the Holy Ark*.bcr"], 3),
    game!("Shovel Knight: Treasure Trove", "Game screen: gold and the health and magic upgrades of the first ten save slots, and the Showdown gems", r"%APPDATA%\Yacht Club Games\Shovel Knight", r"savedata.bin", [(AppData, r"Yacht Club Games\Shovel Knight")], ["savedata.bin"], 1),
    game!("Shred a Billion", "Game screen: money, gold bars, level, experience and skill points", r"%USERPROFILE%\AppData\LocalLow\LightTriadGames\SHRED A BILLION", r"save.json", [(LocalLow, r"LightTriadGames\SHRED A BILLION")], ["save.json"], 1),
    game!("Shrek 2: The Game", "Game screen: coins", r"%USERPROFILE%\Documents\Shrek 2\Save", "Save<number>.usa", [(Documents, r"Shrek 2\Save")], ["*.usa"], 1),
    game!("Shrek the Third", "Game screen: dinars, parchment, chalices, costumes and unlocked extras", r"Activision\SHReK the THiRD", "SHReK the THiRD.s3b", [(Documents, r"Activision\SHReK the THiRD"), (LocalAppData, r"Activision\SHReK the THiRD"), (AppData, r"Activision\SHReK the THiRD")], ["*.s3b"], 1),
    game!("Sid Meier's Civilization VII", CIV7, r"Documents\My Games\Sid Meier's Civilization VII\Saves (Epic: …VII (Epic)\Saves)", "<name>.Civ7Save", [(Documents, r"My Games\Sid Meier's Civilization VII\Saves"), (Documents, r"My Games\Sid Meier's Civilization VII (Epic)\Saves")], ["*.Civ7Save"], 3),
    game!("Sid Meier's Colonization", "Game screen: gold, tax rate, the king's army, boycotts, and the goods and buildings of every colony", r"<install folder>\MPS\COLONIZE (GOG: GOG Games\Sid Meier's Colonization)", "COLONY00.SAV to COLONY09.SAV", [(SteamGame("Sid Meier's Colonization"), r""), (ProgramFilesX86, r"GOG Galaxy\Games\Sid Meier's Colonization")], ["COLONY??.SAV"], 3),
    game!("Sid Meier's Pirates!", "Game screen: gold, ranks with each nation, specialists, and the condition and upgrades of the ships in your fleet", r"%USERPROFILE%\Documents\My Games\Sid Meier's Pirates!", "*.pirates_savegame", [(Documents, r"My Games\Sid Meier's Pirates!"), (Documents, r"My Games\Sid Meier's Pirates")], ["*.pirates_savegame"], 1),
    game!("Silent Hill (PlayStation)", "Game screen: the options and unlocked endings, and for every save slot in the file the difficulty, health, save and continue counts, shooting statistics and the whole inventory with item and quantity; the checksums are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Silent Hill 4: The Room", "Game screen: health, ammo and supplies", r"<game folder>\save", "sh4.sav", [(ProgramFilesX86, r"GOG Galaxy\Games\Silent Hill 4\save"), (ProgramFilesX86, r"KONAMI\SILENT HILL 4\save")], ["sh4.sav"], 1),
    game!("SILENT HILL f", "Game screen: faith, the health, stamina and sanity upgrades, weapon durability, healing items and offerings", r"%LOCALAPPDATA%\SHf\Saved\SaveGames\<number>", "SaveSlot<n>.sav", [(LocalAppData, r"SHf\Saved\SaveGames"), (LocalAppData, r"SHf\Saved\SaveGames\*")], ["SaveSlot*.sav"], 2),
    game!("Silent Hill: Homecoming", "Game screen: health, items and ammo", r"C:\Users\Public\Documents\Silent Hill Homecoming", "shv_save.bin", [(Documents, "Silent Hill Homecoming")], ["shv_save.bin"], 1),
    game!("Silent Hill: Townfall", "Game screen: health, and the counters behind the results and achievements", r"%LOCALAPPDATA%\Townfall\Saved\SaveGames", r"SaveGame.sav", [(LocalAppData, r"Townfall\Saved\SaveGames")], ["SaveGame.sav"], 2),
    game!("Silent Hunter 4: Wolves of the Pacific", "Game screen: the captain's renown, rating, finished patrols, sunk ships and tonnage, and the crew promotions left to give", r"Documents\SH4\data\cfg\SaveGames\<number>", r"CareerTrack.upc", [(Documents, r"SH4\data\cfg\SaveGames")], ["CareerTrack.upc"], 2),
    game!("Silverfall", "Game screen: gold, points to spend, attributes and experience", r"<Steam library>\steamapps\common\Silverfall\save", "<character name>.plr", [(SteamGame("Silverfall"), "save"), (ProgramFilesX86, r"Silverfall\save")], ["*.plr"], 1),
    game!("SimCity 2000", "Game screen: money, tax rates, demand, department funding, ordinances and difficulty", r"<install folder>\CITIES (GOG: GOG Games\SimCity 2000 Special Edition)", "<name>.SC2", [(ProgramFilesX86, r"Origin Games\SimCity 2000"), (ProgramFilesX86, r"GOG Galaxy\Games\SimCity 2000 Special Edition"), (ProgramFilesX86, r"Maxis\SimCity 2000\Cities")], ["*.sc2"], 2),
    game!("SimCity 4", "Game screen: the city's funds, with its mayor and population shown", r"Documents\SimCity 4\Regions\<region>", r"City - <name>.sc4", [(Documents, r"SimCity 4\Regions")], ["City - *.sc4"], 2),
    game!("SiN", "Game screen: health, armor and ammo", r"<Steam library>\steamapps\common\SiN 1\base\save", "<level>.sav", [(SteamGame("SiN 1"), r"base\save")], ["*/*.sav"], 1),
    game!("Single Player Tarkov (SPT)", "Game screen: your PMC's level, experience, skills, trader standing, health, hideout and the roubles, dollars and euros stacks in the stash", r"<SPT folder>\user\profiles", "<profile id>.json", [(Documents, r"SPT\user\profiles")], ["*.json"], 1),
    game!("Ski-E-O! Ski Resort Tycoon", "Game screen: money, ticket price, experience, and the wage of the people you can hire", r"%LOCALAPPDATA%\Ski-E-O\SaveGames", r"<id>_<save name>.sav", [(LocalAppData, r"Ski-E-O\SaveGames")], ["*.sav"], 1),
    game!("Skies of Arcadia Legends (GameCube saves)", "Game screen: gold, all six characters with their stats, spells, super moves and equipment, the ship, the crew, discoveries, and every item, weapon and ship part you carry", GC_FOLDER, r"<game>.gci", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*GEA*.gci", "*Skies*Arcadia*.gci"], 3),
    game!("Skul: The Hero Slayer (Switch)", "Game screen: Dark Quartz, the people rescued and play counts", SWITCH_FOLDER, "gruntRushSaveFile (title id 0100ACF013E9A000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["gruntRushSaveFile"], 4),
    game!("Skyhill", "Game screen: health, food, level, experience and skill points", r"%USERPROFILE%\AppData\LocalLow\Daedalic Entertainment GmbH\Skyhill\Savegames", r"Db.xml", [(LocalLow, r"Daedalic Entertainment GmbH\Skyhill\Savegames")], ["Db.xml"], 1),
    game!("Skyrim (Special / Anniversary Edition)", FULL, r"Documents\My Games\Skyrim Special Edition\Saves", "*.ess", [(Documents, r"My Games\Skyrim Special Edition\Saves"), (Documents, r"My Games\Skyrim Special Edition GOG\Saves"), (Documents, r"My Games\Skyrim\Saves"), (Documents, r"My Games\Skyrim VR\Saves")], ["*.ess"], 2),
    game!("Slay the Spire", FULL, r"<Steam library>\steamapps\common\SlayTheSpire\saves", "IRONCLAD.autosave …", [(SteamGame("SlayTheSpire"), "saves"), (SteamGame("SlayTheSpire"), "preferences")], ["*.autosave", "STSData*", "STSUnlockProgress"], 1),
    game!("Slay the Spire 2", "Game screens: the run in progress (gold, HP, deck, relics and potions, from current_run.save), and each character's Ascension, wins, losses, win streaks and play time with the compendium's cards, relics, potions and events (from progress.save)", r"%APPDATA%\SlayTheSpire2\steam\<Steam id>\profile1\saves", r"progress.save, current_run.save", [(AppData, r"SlayTheSpire2\steam")], ["progress.save", "current_run.save"], 3),
    game!("Sleeping Dogs: Definitive Edition", "Game screen: money and face, cop and triad XP and upgrade points. The save is unscrambled and scrambled again, with its checksum, on save", r"<install folder>\data (Steam: steamapps\common\SleepingDogsDefinitiveEdition\data)", "HK GameSlot 1 ... , HK Autosave Slot (no extension)", [(SteamGame("SleepingDogsDefinitiveEdition"), "data")], ["HK GameSlot*", "HK Autosave*"], 1),
    game!("Slime Rancher", "Game screen: newbucks (the load screen's copy follows), health, energy, radiation and slime keys, the vacpack upgrades, the refinery, the plort market, and the items in the vacpack and ranch storage slots", r"%USERPROFILE%\AppData\LocalLow\Monomi Park\Slime Rancher", "<date>_<name>_<n>.sav", [(LocalLow, r"Monomi Park\Slime Rancher")], ["*.sav"], 1),
    game!("Slime Rancher 2", "Game screen: newbucks and the other currencies, health and energy, the vacpack upgrades with their levels, upgrade parts, the refinery, the items in the vacpack and silos, and the upgrades of each corral, coop, garden and silo", r"%USERPROFILE%\AppData\LocalLow\MonomiPark\SlimeRancher2", "<date>_<slot>_<n>.sav (n counts round, so pick the newest file)", [(LocalLow, r"MonomiPark\SlimeRancher2")], ["*.sav"], 3),
    game!("Slotbound", "Game screen: Originite and runs played", r"%APPDATA%\Slotbound", "save_fallback.dat", [(AppData, "Slotbound")], ["save_fallback.dat"], 1),
    game!("Slyders", "Game screen: gold and crystals", r"AppData\LocalLow\<developer>\Slyders", "data.game", [(LocalLow, r"*\Slyders")], ["data.game"], 2),
    game!("Snake Pass (Switch)", "Game screen: open and finished levels and Snake Vision", SWITCH_FOLDER, "SnakeSave1 (title id 0100C0F0020E8000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["SnakeSave1"], 4),
    game!("Sniper Ghost Warrior 3", "Game screen: money, crafting parts, skill points, skills, and the ammo and gadgets in your stash", r"%USERPROFILE%\Saved Games\Sniper Ghost Warrior 3\SaveGames, or Steam\userdata\<account>\368070\remote\SaveGames", "default_main_GlobalData.CSF", [(SavedGames, r"Sniper Ghost Warrior 3\SaveGames"), (SteamUser("368070"), r"remote\SaveGames")], ["*GlobalData.CSF"], 2),
    game!("Sniper Ghost Warrior Contracts", "Game screen: money, the three kinds of tokens, and every skill", r"Steam\userdata\<account>\973580\remote\SaveGames", "default_main_GlobalData.CSF, default_main_<mission>.CSF", [(SteamUser("973580"), r"remote\SaveGames"), (SavedGames, r"Sniper Ghost Warrior Contracts\SaveGames")], ["default_main_*.CSF"], 2),
    game!("Sniper Ghost Warrior Contracts 2", "Game screen: money, the three kinds of tokens, and every skill", r"Steam\userdata\<account>\1338770\remote\savegames", "default_main_globaldata.csf, default_main_<mission>.csf", [(SteamUser("1338770"), r"remote\savegames"), (SavedGames, r"Sniper Ghost Warrior Contracts 2\SaveGames")], ["default_main_*.csf"], 2),
    game!("Sniper: Ghost Warrior 2", "Game screen: health, and the ammo, grenades, explosives and medkits you carry", r"%USERPROFILE%\Saved Games\SniperGhostWarrior2\SaveGames", "default_basic.CSF, default_dlc1.CSF", [(SavedGames, r"SniperGhostWarrior2\SaveGames")], ["default_*.CSF"], 2),
    game!("Snow Plowing Simulator", "Game screen: money, calories, body temperature, and the vehicles you can drive", r"%LOCALAPPDATA%\SPS\Saved\SaveGames", "SnowPlow.sav", [(LocalAppData, r"SPS\Saved\SaveGames")], ["SnowPlow.sav"], 1),
    game!("SnowRunner", "Game screen: money, rank, experience, the statistics, the difficulty factors, the trucks in the warehouse, and the garages, watchtowers and hidden upgrades of every map. The save is JSON followed by a NUL byte, kept as it is", r"Steam\userdata\<account>\1465360\remote (Epic and Windows Store: Documents\My Games\SnowRunner\base\storage\<id>)", r"CompleteSave.cfg, CompleteSave1.cfg … (the profile is in user_profile.cfg)", [(SteamUser("1465360"), "remote"), (Documents, r"My Games\SnowRunner\base\storage\*")], ["CompleteSave*.cfg"], 1),
    game!("Solasta: Crown of the Magister", "Game screen: the party's money, every hero's experience, hit points and ability scores, and the count of each ingredient and stackable item, with a Max crafting materials button", r"%USERPROFILE%\AppData\LocalLow\Tactical Adventures\Solasta\Saves", "<number>.sav, QuickSave.sav, AutoSave.sav", [(LocalLow, r"Tactical Adventures\Solasta\Saves")], ["*.sav"], 2),
    game!("Solatorobo: Red the Hunter (Nintendo DS, emulator saves)", "Game screen: level, rings, P Crystals, hunter rank, robot parts, fuselages, quests, songs and theater scenes", DS_FOLDER, r"<ROM name>.sav or .dsv", [(Documents, "melonDS"), (Documents, "ROMs")], ["*Solatorobo*.sav", "*Solatorobo*.dsv"], 3),
    game!("Soldier of Fortune", "Game screen: health, armor, ammunition and items", r"<Steam library>\steamapps\common\Soldier of Fortune\user\save", "save<NN>.sof", [(SteamGame("Soldier of Fortune"), r"user\save"), (ProgramFilesX86, r"Soldier of Fortune\user\save")], ["*.sof"], 1),
    game!("Soldier of Fortune II: Double Helix", "Game screen: health, armor, ammo and grenades", r"C:\GOG Games\Soldier of Fortune II\base\save", "*.sof2", [(ProgramFilesX86, r"Soldier of Fortune II - Double Helix\base\save")], ["*.sof2"], 1),
    game!("Soleil (Genesis, emulator saves)", "Game screen: health, Malins, abilities, animal friends and items of every slot", GENESIS_FOLDER, r"<ROM name>.srm", [(Documents, "ROMs")], ["*Soleil*.srm", "*Soleil*.sav", "*Crusader of Centy*.srm", "*Crusader of Centy*.sav"], 3),
    game!("Solitairica", "Game screen: Wildstones, which buy new decks and upgrades", r"%LOCALAPPDATA%\Solitairica\Saved\SaveGames", r"Profile.sav", [(LocalAppData, r"Solitairica\Saved\SaveGames")], ["Profile.sav"], 1),
    game!("Sonic 3 & Knuckles (Genesis, emulator saves)", "Game screen: character, zone, lives and continues of every slot, and the Chaos Emeralds of Sonic 3 on its own", GENESIS_FOLDER, r"<ROM name>.srm", [(Documents, "ROMs")], ["*Sonic*3*.srm", "*Sonic*3*.sav"], 3),
    game!("Sonic 3 A.I.R.", "Game screen: lives, continues and emeralds", r"%APPDATA%\Sonic3AIR", "persistentdata.bin", [(AppData, "Sonic3AIR")], ["persistentdata.bin"], 2),
    game!("Sonic Advance (GBA, emulator saves)", "Game screen: each character's zone, the Chaos Emeralds, versus records and Chao garden rings", GBA_FOLDER, r"<ROM name>.sav", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Sonic Advance*.sav"], 3),
    game!("Sonic Advance 2 (GBA, emulator saves)", "Game screen: unlocked characters and modes, each character's Chaos Emeralds, versus records and Chao garden rings", GBA_FOLDER, r"<ROM name>.sav", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Sonic Advance*.sav"], 3),
    game!("Sonic Advance 3 (GBA, emulator saves)", "Game screen: cleared acts and medals, Chao, special keys, unlocks and versus records", GBA_FOLDER, r"<ROM name>.sav", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Sonic Advance*.sav"], 3),
    game!("Sonic Adventure 2", "Game screen: story progress, ranks, scores, times, upgrades, lives and rings, and the Chao garden with every Chao's type, stats, looks and lessons", r"<Steam library>\steamapps\common\Sonic Adventure 2\resource\gd_PC\SAVEDATA", "SONIC2B__S01 (progress), SONIC2B__ALF (Chao garden)", [(SteamGame("Sonic Adventure 2"), r"resource\gd_PC\SAVEDATA")], ["SONIC2B__S*", "SONIC2B__ALF"], 1),
    game!("Sonic Adventure 2: Battle (GameCube saves)", "Game screen: story progress, ranks, scores, times, upgrades, lives and rings, and the Chao garden with every Chao's type, stats, looks and lessons", GC_FOLDER, r"<game>.gci (progress and Chao garden are two files)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*SONIC2B__*.gci"], 3),
    game!("Sonic Adventure DX", "Game screen: rings, lives and upgrades", r"%USERPROFILE%\Documents\SEGA\Sonic Adventure DX\SAVEDATA", "Sonic<name>01.snc", [(Documents, r"SEGA\Sonic Adventure DX\SAVEDATA"), (SteamGame("Sonic Adventure DX"), "savedata")], ["Sonic*.snc"], 1),
    game!("Sonic Mania", "Game screen: all Mania Mode and Encore Mode slots with their Chaos Emeralds, the Mania Mode options and the Blue Spheres medallions", r"Steam\userdata\<account>\584400\remote", "SaveData.bin", [(SteamUser("584400"), "remote")], ["SaveData.bin"], 1),
    game!("Sonic Robo Blast 2", "Game screen: lives, score and continues", r"%USERPROFILE%\SRB2", "srb2sav<n>.ssg", [(UserProfile, "SRB2")], ["*.ssg"], 1),
    game!("Sonic Rush (Nintendo DS, emulator saves)", "Game screen: how far Sonic and Blaze have come, lives, Chaos Emeralds, Time Attack, the sound test and the score of every act", DS_FOLDER, r"<ROM name>.sav or .dsv", [(Documents, "melonDS"), (Documents, "ROMs")], ["*Sonic Rush (*.sav", "*Sonic Rush (*.dsv"], 3),
    game!("Sonic the Hedgehog: Project '06", "Game screen: the lives of each story", r"<game folder>\Sonic the Hedgehog_Data", "GameData.bin, File<n>.bin", [(SteamGame("Sonic the Hedgehog"), "")], ["GameData.bin", "File?.bin"], 1),
    game!("Sonic Triple Trouble 16-Bit", "Game screen: lives and score of each save slot", r"%APPDATA%\Sonic_Triple_Trouble_16_Bit", "save.sav", [(AppData, r"Sonic_Triple_Trouble_16_Bit")], ["save.sav"], 2),
    game!("Sons of the Forest", SOTF, r"%USERPROFILE%\AppData\LocalLow\Endnight\SonsOfTheForest\Saves\<Steam id>\Singleplayer (or Multiplayer)\<save id>", r"PlayerStateSaveData.json, PlayerInventorySaveData.json, SaveData.json (open one file at a time)", [(LocalLow, r"Endnight\SonsOfTheForest\Saves")], ["PlayerStateSaveData.json", "PlayerInventorySaveData.json"], 4),
    game!("SoulCalibur II (GameCube and PlayStation 2)", "Game screen: the modes, characters, costumes, stages and weapons unlocked, and the gold and experience of Weapon Master mode", GC_FOLDER, r"<game>.gci, or the save folder on a PlayStation 2 card", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC"), (Documents, r"PCSX2\memcards")], ["*GRS*.gci", "*Soul*alibur*.gci", "*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps"], 3),
    game!("Soulmask", "Game screen: each player's technology points and the unspent attribute points of the body they use, with both levels shown", r"%LOCALAPPDATA%\WS\<Steam id>\2646460\AutoGames\<world>", "world.db", [(LocalAppData, r"WS"), (SteamGame("Soulmask"), r"WS\Saved\Worlds")], ["world.db"], 5),
    game!("South of Midnight", "Game screen: floofs and health filament to spend", r"%LOCALAPPDATA%\SouthOfMidnight\Saved\SaveSystem\<user>\SaveSlots", "slot0000__Dat.dat …", [(LocalAppData, r"SouthOfMidnight\Saved\SaveSystem")], ["slot*__Dat.dat"], 3),
    game!("South Park: The Stick of Truth", "Game screen: how many of each consumable you carry, up to 10, with your level and place shown", r"Documents\My Games\South Park - The Stick of Truth\save", "Save Slot 001.sav, Checkpoint 1.sav", [(Documents, r"My Games\South Park - The Stick of Truth\save")], ["Save Slot *.sav", "Checkpoint *.sav"], 1),
    game!("Space Engineers", "Game screen: the world's rules (inventory, assembler, refinery, welder, grinder and hacking multipliers, damage, player limit) and the credits of every identity in Sandbox.sbc", r"%APPDATA%\SpaceEngineers\Saves\<id>\<world name>", "Sandbox.sbc (with SANDBOX_0_0_0_.sbs beside it)", [(AppData, r"SpaceEngineers\Saves\*\*")], ["Sandbox.sbc"], 1),
    game!("Space Haven", "Game screen: credits, the day and time, the difficulty options, a table of each ship's crew (health, rest, mood, the four attributes and the skill levels) and the items in each ship's storage", r"<install folder>\savegames\<save name>\save (Steam: Steam\steamapps\common\Space Haven\savegames)", "game (no extension)", [(SteamGame("Space Haven"), r"savegames\*\save")], ["game"], 1),
    game!("Space Siege", "Game screen: upgrade parts, health packs, grenades, mines and drones", r"Documents\My Games\Space Siege\Save\SinglePlayer", "*.ss1save, *.ss1asave, *.ss1arsave", [(Documents, r"My Games\Space Siege\Save\SinglePlayer")], ["*.ss1save", "*.ss1asave", "*.ss1arsave"], 1),
    game!("Spaceforce: Rogue Universe", "Game screen: money, with your experience and quests", r"<Steam library>\steamapps\common\Spaceforce Rogue Universe\Profiles", "<name>.profile", [(SteamGame("Spaceforce Rogue Universe"), r"Profiles")], ["*.profile"], 1),
    game!("Spaceland", "Game screen: money, rare money, reputation, and the level and experience of your heroes", r"%USERPROFILE%\AppData\LocalLow\Tortuga Team\Spaceland", r"*.json", [(LocalLow, r"Tortuga Team\Spaceland")], ["*.json"], 1),
    game!("SpellForce: The Order of Dawn", "Game screen: level, experience, free points, money, attributes and schools, also for The Breath of Winter and Shadow of the Phoenix", r"Documents\SpellForce\SAVE", r"<name>~<map>.sav", [(Documents, r"SpellForce\SAVE")], ["*.sav"], 2),
    game!("Spelunky", "Game screen: characters, journal entries and the Tunnel Man's shortcuts, with your totals", r"<Steam library>\steamapps\common\Spelunky\Data", "spelunky_save.sav", [(SteamGame("Spelunky"), "Data")], ["spelunky_save.sav"], 1),
    game!("Spelunky 2", "Game screen: characters, every journal entry, Terra Tunnel's shortcuts and seeded runs, with your kill counts and totals", r"<Steam library>\steamapps\common\Spelunky 2", "savegame.sav", [(SteamGame("Spelunky 2"), "")], ["savegame.sav"], 1),
    game!("Spider-Man: Friend or Foe", "Game screen: tech tokens and sidekick upgrades", r"%USERPROFILE%\Documents\Activision\Spider-Man FoF\Saved Games", "SavedGame<n>.SFOFSaveGame", [(Documents, r"Activision\Spider-Man FoF\Saved Games")], ["*.SFOFSaveGame"], 1),
    game!("Spiritfarer", "Game screen: Glims, the name, play time, quests done and distance travelled from SF_SAVE_GAME<n>.sav (the game's Odin Serializer data; numbers and text are patched in place, items stay in the Tree)", r"%USERPROFILE%\AppData\LocalLow\Thunder Lotus Games\Spiritfarer", "SF_SAVE_GAME<n>.sav (SF_SAVE_GAME_BACKUP<n>.sav is the game's backup)", [(LocalLow, r"Thunder Lotus Games\Spiritfarer")], ["SF_SAVE_GAME*.sav"], 1),
    game!("Split Fiction", "Game screen: jumps, trick points, the cats found and the phone game's progress. The text values are read as numbers and on/off flags and written back in the game's own layout", r"%LOCALAPPDATA%\SplitFiction", "SaveData.Split", [(LocalAppData, r"SplitFiction")], ["SaveData.Split"], 1),
    game!("SpongeBob SquarePants: Battle for Bikini Bottom - Rehydrated", "Game screen: shiny objects, golden spatulas, socks and health", r"%LOCALAPPDATA%\Pineapple\Saved\SaveGames", r"Slot1.sav", [(LocalAppData, r"Pineapple\Saved\SaveGames")], ["Slot?.sav"], 1),
    game!("SpongeBob SquarePants: The Cosmic Shake", "Game screen: jelly, gold doubloons and maximum health", r"%LOCALAPPDATA%\CosmicShake\Saved\SaveGames\<id>", r"Slot0.sav", [(LocalAppData, r"CosmicShake\Saved\SaveGames\*")], ["Slot?.sav", "AutoSave?.sav"], 1),
    game!("Spore", "Game screen: Sporebucks of every empire you have played, and in the Space Stage the uses left of each ship tool and the spice in the cargo hold", r"%APPDATA%\SPORE\Games\Game0", "<planet>.spo, stars.db", [(AppData, r"SPORE\Games")], ["*.spo", "stars.db"], 1),
    game!("Sports Car GT", "Game screen: credits and race results", r"<install folder>\SAVE\<player>", r"<player>.PLR", [(ProgramFilesX86, r"Electronic Arts\Sports Car GT\SAVE")], ["*.PLR"], 2),
    game!("Spyro Reignited Trilogy", "Game screen: the lives in each of the three games", r"%LOCALAPPDATA%\Falcon\Saved\SaveGames", r"FalconSave.106.sav", [(LocalAppData, r"Falcon\Saved\SaveGames"), (SteamUser("996580"), r"remote\Falcon\Saved\SaveGames")], ["FalconSave.*.sav"], 1),
    game!("Stacklands", "Game screen: the current run's moon, quests completed, difficulty options and run counters from save_0.sav (plain JSON; the cards on the board, the found cards and the achievements stay in the Tree)", r"%USERPROFILE%\AppData\LocalLow\sokpop\Stacklands", "save_0.sav", [(LocalLow, r"sokpop\Stacklands")], ["save_*.sav"], 1),
    game!("Star Trek: Deep Space Nine: The Fallen", "Game screen: health, ammo and items", r"<game folder>\Save", "*.dsa", [(ProgramFilesX86, r"Deep Space Nine The Fallen\Save")], ["*.dsa"], 1),
    game!("Star Trek: Elite Force II", "Game screen: health and ammo", r"<game folder>\base\save\<player>\<save>", "<save>.sav", [(ProgramFilesX86, r"Activision\Elite Force II\base\save")], ["*elite force*save*.sav"], 1),
    game!("Star Trek: Voyager Elite Force", "Game screen: health, armor and ammo", r"C:\GOG Games\Star Trek Voyager - Elite Force\BaseEF\saves", "*.sav", [(ProgramFilesX86, r"Raven\Star Trek Voyager Elite Force\BaseEF\saves")], ["*.sav"], 1),
    game!("Star Wars Episode I: Racer", "Game screen: Truguts, pit droids, podracer parts and unlocked podracers", r"<install folder>\data\player", r"<profile>.sav", [(SteamGame("Star Wars Episode I Racer"), r"data\player")], ["*.sav"], 1),
    game!("Star Wars Jedi Knight II: Jedi Outcast", "Game screen: health, armor, ammo, items, weapons and Force powers", r"<Steam library>\steamapps\common\Jedi Outcast\GameData\base\saves", "*.sav", [(SteamGame("Jedi Outcast"), r"GameData\base\saves")], ["*.sav"], 1),
    game!("Star Wars Jedi Knight: Dark Forces II", "Game screen: shields, ammo, weapons and Force powers", r"<Steam library>\steamapps\common\Star Wars Jedi Knight\player", r"<player>\<save>.jks", [(SteamGame("Star Wars Jedi Knight"), r"player")], ["*.jks"], 2),
    game!("Star Wars Jedi Knight: Jedi Academy", "Game screen: health, armor, ammo, items, weapons and Force powers", r"<Steam library>\steamapps\common\Jedi Academy\GameData\base\saves", "*.sav", [(SteamGame("Jedi Academy"), r"GameData\base\saves")], ["*.sav"], 1),
    game!("Star Wars Jedi Knight: Mysteries of the Sith", "Game screen: shields, ammo, weapons and Force powers", r"<Steam library>\steamapps\common\Jedi Knight Mysteries of the Sith\player", r"<player>\<save>.jks", [(SteamGame("Jedi Knight Mysteries of the Sith"), r"player")], ["*.jks"], 2),
    game!("Star Wars Jedi: Fallen Order", "Game screen: skill points, skills and abilities, stims, health and Force upgrades, lightsaber parts, ponchos, outfits and paints, secrets and map progress, deaths", r"%USERPROFILE%\Saved Games\Respawn\JediFallenOrder", "SaveGame00.sav, Backup00.sav", [(SavedGames, r"Respawn\JediFallenOrder")], ["SaveGame*.sav", "Backup*.sav", "savegame*.sav"], 1),
    game!("Star Wars Jedi: Survivor", "Game screen (shared with Fallen Order): skill points, skills, abilities and perks, stims, health and Force upgrades, outfits, hair, lightsaber, blaster and BD-1 parts, paints and materials", r"%USERPROFILE%\Saved Games\Respawn\JediSurvivor", "SaveGame00.sav … SaveGame09.sav", [(SavedGames, r"Respawn\JediSurvivor")], ["*SaveGame*.sav"], 1),
    game!("Star Wars: Empire at War", "Game screen: the money of every faction", r"%USERPROFILE%\Saved Games\Petroglyph", "*.PetroglyphEaWSave, *.PetroglyphFoCSave", [(SavedGames, "Petroglyph")], ["*.PetroglyphEaWSave", "*.PetroglyphFoCSave"], 3),
    game!("Star Wars: Knights of the Old Republic", KOTOR, r"<install folder>\saves\<nnnnnn> - <name> (Steam: steamapps\common\swkotor\saves)", r"SAVEGAME.sav, PARTYTABLE.res (auto-saves: pifo.ifo holds the player)", [(SteamGame("swkotor"), "saves")], ["SAVEGAME.sav", "PARTYTABLE.res", "pifo.ifo"], 2),
    game!("Star Wars: Knights of the Old Republic II \u{2013} The Sith Lords", KOTOR, r"<install folder>\saves\<nnnnnn> - <name> (Steam Cloud: <install folder>\cloudsaves\<Steam id>\<nnnnnn> - <name>)", r"SAVEGAME.sav, PARTYTABLE.res (auto-saves: pifo.ifo holds the player)", [(SteamGame("Knights of the Old Republic II"), "saves"), (SteamGame("Knights of the Old Republic II"), r"cloudsaves\*")], ["SAVEGAME.sav", "PARTYTABLE.res", "pifo.ifo"], 2),
    game!("Star Wars: Republic Commando", "Game screen: health and ammo", r"<Steam library>\steamapps\common\Star Wars Republic Commando\GameData\Save", "*.cts", [(SteamGame("Star Wars Republic Commando"), r"GameData\Save")], ["*/*.cts"], 1),
    game!("Star Wars: The Force Unleashed II", "Game screen: Force points and Force Fury of every slot, and the costumes and saber crystals of the slot being played", r"Documents\LucasArts\Star Wars The Force Unleashed 2\Saves", r"LEC_TFU2.BIN", [(Documents, r"LucasArts\Star Wars The Force Unleashed 2\Saves")], ["LEC_TFU2.BIN"], 1),
    game!("Star Wars: TIE Fighter", "Game screen: rank, secret order, status, score, battle progress, combat simulator missions and kills", r"<Steam library>\steamapps\common\STAR WARS Tie Fighter (GOG: GOG Games\Star Wars - TIE Fighter)", "<pilot>.TFR", [(SteamGame("STAR WARS Tie Fighter"), r""), (ProgramFilesX86, r"GOG Galaxy\Games\Star Wars - TIE Fighter")], ["*.tfr"], 2),
    game!("Star Wars: X-Wing", "Game screen: rank, medals, training levels and scores, and tour of duty missions", "<game folder>", "<pilot>.PLT", [(SteamGame("STAR WARS X-Wing"), "")], ["*.plt"], 2),
    game!("Star Wars: Zero Company", "Game screen: credits, Intel, roster and field task limits, operators' focus points, bonds, spare gear and the influence in every zone", r"%LOCALAPPDATA%\SWZeroCompany\Saved\SaveGames", r"HUB_Root_<date>.sav, Autosave_*.sav", [(LocalAppData, r"SWZeroCompany\Saved\SaveGames")], ["*.sav"], 2),
    game!("Starbound", STARBOUND, r"<Steam library>\steamapps\common\Starbound\storage\player", "<id>.player (one per character)", [(SteamGame("Starbound"), r"storage\player")], ["*.player"], 1),
    game!("StarCraft", "Game screens: minerals and gas of every player, and how far you are in each campaign, in StarCraft and Brood War", r"<install folder>\save\<player>", r"<save name>.sng", [(ProgramFilesX86, r"StarCraft\save"), (ProgramFilesX86, r"StarCraft\Characters")], ["*.sng", "*.snx", "*.spc"], 2),
    game!("StarCraft: Remastered", "Game screen: how far you are in the campaigns of StarCraft and Brood War, up to every mission open", r"Documents\StarCraft\Characters", "<player>.spc", [(Documents, r"StarCraft\Characters")], ["*.spc"], 1),
    game!("Stardew Valley", STARDEW, r"%APPDATA%\StardewValley\Saves\<Farm>_<id>", "<Farm>_<id> (no extension)", [(AppData, r"StardewValley\Saves")], ["*_[0-9]*"], 2),
    game!("Starfield", "Game screen: credits, digipicks and the count of every carried resource, ammo, aid, food and junk item by name. Resources, ammo, aid and food can be added", r"Documents\My Games\Starfield\Saves", "Save<n>_<character>_<date>....sfs, Autosave<n>_....sfs, Quicksave0_....sfs", [(Documents, r"My Games\Starfield\Saves")], ["*.sfs"], 1),
    game!("Starpoint Gemini 2", "Game screen: credits, experience, skill and perk points, reputation, and the ship's hull, troops and missiles", r"Steam\steamapps\common\Starpoint Gemini 2\Saves", r"<name>.sgs", [(SteamGame("Starpoint Gemini 2"), r"Saves")], ["*.sgs"], 1),
    game!("StarRupture", "Game screen: data points and each corporation's level and reputation", r"%LOCALAPPDATA%\StarRupture\Saved\SaveGames", "0.sav", [(LocalAppData, r"StarRupture\Saved\SaveGames")], ["*.sav"], 3),
    game!("Startup Company", "Game screen: cash, experience, research points and every component and module in stock", r"%USERPROFILE%\Saved Games\Startup Company", r"sg_<company>.json", [(SavedGames, "Startup Company"), (SavedGames, r"Startup Company\*")], ["sg_*.json"], 1),
    game!("Startup Panic", "Game screen: cash, trait points, contract points and the skills of every employee", r"%USERPROFILE%\AppData\LocalLow\Algorock\Startup Panic", r"<name>.gd", [(LocalLow, r"Algorock\Startup Panic")], ["*.gd"], 1),
    game!("State of Decay 2", "Game screen: influence, prestige and the base's resources, every survivor's skills, fatigue, sickness, trauma and injury, the stacks in storage, and the fuel and condition of your vehicles", r"%LOCALAPPDATA%\StateOfDecay2\Saved\SaveGames", "SaveGame0.sav", [(LocalAppData, r"StateOfDecay2\Saved\SaveGames")], ["SaveGame*.sav", "SaveUser.sav"], 1),
    game!("SteamWorld Heist", "Game screen: water, inventory size and each crew member's experience", r"Documents\My Games\SteamWorld Heist", r"savegame_<slot>.dat", [(Documents, r"My Games\SteamWorld Heist")], ["savegame_*.dat"], 1),
    game!("Steel Rats", "Game screen: junk and riders", r"%LOCALAPPDATA%\SteelRats\Saved\SaveGames", "SteelRats.sav", [(LocalAppData, r"SteelRats\Saved\SaveGames")], ["SteelRats.sav"], 1),
    game!("Steel Seed", "Game screen: Glitch, gadget ammo and energy", r"%LOCALAPPDATA%\SteelSeed\Saved\SaveGames", "SteelSeed_Manual_1.sav", [(LocalAppData, r"SteelSeed\Saved\SaveGames")], ["SteelSeed_*.sav"], 1),
    game!("Stellar Blade", "Game screen: Eve's health, shield, gauges, level, experience and skill points, the play time and difficulty, and every item by name with its count. Add Nano Suits, hairstyles, accessories, gear and Exospines, or max out the crafting materials", r"%LOCALAPPDATA%\SB\Saved\SaveGames\<Steam id>", "StellarBladeSave00.sav …", [(LocalAppData, r"SB\Saved\SaveGames")], ["StellarBladeSave*.sav"], 2),
    game!("Stellaris", FULL, r"Documents\Paradox Interactive\Stellaris\save games\<empire>", "autosave_<date>.sav, ironman.sav", [(Documents, r"Paradox Interactive\Stellaris\save games")], ["*.sav"], 2),
    game!("Steven Universe: Unleash the Light", "Game screen: light bits, and the level, experience and skill points of every character", r"%USERPROFILE%\AppData\LocalLow\Grumpyface Studios\Unleash the Light", r"utl.sav", [(LocalLow, r"Grumpyface Studios\Unleash the Light")], ["utl.sav"], 1),
    game!("Stirring Abyss", "Game screen: marrow, clues and supplies, and the level, health, sanity and attributes of every diver", r"Documents\My Games\Stirring Abyss", r"<name>.binary", [(Documents, r"My Games\Stirring Abyss")], ["~GAMEID-*.binary"], 1),
    game!("Stonekeep", "Game screen: Drake's attributes, hit points and skills", r"<game folder>\SAVEGAME", "GAMEINFO.SAV", [(SteamGame("Stonekeep"), "SAVEGAME")], ["gameinfo.sav"], 2),
    game!("Stoneshard", FULL, r"%LOCALAPPDATA%\Ink\Stoneshard\characters_v1\character_<n>\<save folder>", "data.sav (unpacked, with its MD5 made again on save)", [(LocalAppData, r"Ink\Stoneshard\characters_v1")], ["data.sav"], 3),
    game!("Storage Hunter Simulator", "Game screen: the credits of each player", r"%LOCALAPPDATA%\StorageHunter\Saved\SaveGames", "Slot_AutoSave.sav", [(LocalAppData, r"StorageHunter\Saved\SaveGames")], ["Slot*.sav"], 2),
    game!("Stormworks: Build and Rescue", "Game screen: money, the mission counts, the date and time, and the difficulty and game mode switches from scene.xml (plain XML, edited in place; the file can be large because it holds every vehicle)", r"%APPDATA%\Stormworks\saves\<save name>", "scene.xml", [(AppData, r"Stormworks\saves")], ["scene.xml"], 2),
    game!("Stranded Deep", "Game screen: health, food, water, sleep, the five skills, crafting recipes and the day count", r"%USERPROFILE%\AppData\LocalLow\Beam Team Games\Stranded Deep\Data\<mode>\<SteamID64>", r"<SteamID64>.json", [(LocalLow, r"Beam Team Games\Stranded Deep\Data")], ["*.json"], 3),
    game!("Stranger of Paradise: Final Fantasy Origin", "Game screen: every material and job crest you have, by name, the experience of each job for all five party members, job points, and the money and items of the Rift Labyrinth", r"Documents\My Games\STRANGER OF PARADISE FINAL FANTASY ORIGIN\Steam\<Steam id>\SAVEDATA00", "SAVEDATA.BIN (one folder per slot)", [(Documents, r"My Games\STRANGER OF PARADISE FINAL FANTASY ORIGIN")], ["SAVEDATA.BIN"], 4),
    game!("Streamer Daily", "Game screen: money, Bitcoin, followers, subscribers, level, skill points, needs and the loan", r"Documents\Streamer Daily\Saves\<save>", r"Karakter.xml", [(Documents, r"Streamer Daily\Saves")], ["Karakter.xml"], 2),
    game!("Street Fighter 6", "Decrypted with your Steam account and encrypted again on save (the layer is the one Monster Hunter Rise uses); values in the Tree", r"Steam\userdata\<account>\1364780\remote\win64_save", "data*.bin", [(SteamUser("1364780"), r"remote\win64_save")], ["data*.bin"], 1),
    game!("Streets of Rogue", "Game screen: nuggets, wins, deaths and games played, and every agent, item, trait and floor with whether it is unlocked and its cost", r"Documents\Streets of Rogue\CloudData", "GameUnlocks.dat", [(Documents, r"Streets of Rogue\CloudData")], ["GameUnlocks.dat"], 1),
    game!("Strider (2014)", "Game screen: health, difficulty and Hiryu's moves", r"Steam\userdata\<account>\235210\remote", "SaveData", [(SteamUser("235210"), "remote")], ["savedata*"], 1),
    game!("Stronghold", "Game screen: gold, popularity, taxes and rations of every castle, and the goods in its stockpile, granary and armoury", r"Documents\Stronghold\Saves", "<name>.sav", [(Documents, r"Stronghold\Saves")], ["*.sav"], 1),
    game!("Stronghold Crusader", "Game screen: gold, popularity, taxes and rations of every lord, and the goods in each stockpile, granary and armoury. Crusader Extreme too", r"Documents\Stronghold Crusader\Saves", "<name>.sav", [(Documents, r"Stronghold Crusader\Saves"), (Documents, r"Stronghold Crusader\SavesExtreme"), (Documents, "Stronghold Crusader")], ["*.sav", "*.msv", "crusader.cfg"], 1),
    game!("Styx: Master of Shadows", "Game screen: skill points, vials, sand, acid and throwing knives, up to 9 of each", r"Documents\My Games\Styx\Save", r"*.sav", [(Documents, r"My Games\Styx\Save")], ["*.sav"], 1),
    game!("Subnautica", SUBNAUTICA, r"<Steam library>\steamapps\common\Subnautica\SNAppData\SavedGames\slot0000", "scene-objects.bin (the player), gameinfo.json (game mode)", [(SteamGame("Subnautica"), r"SNAppData\SavedGames\*")], ["gameinfo.json", "scene-objects.bin"], 1),
    game!("Subnautica 2", "Game screen: health, oxygen, food and water with their maximums, the player inventory and every locker, vehicle and storage container, changed in place in the save (needs the compression library of any installed game, the same way the game reads it)", r"%LOCALAPPDATA%\Subnautica2\Saved\SaveGames", "savegame_<n>.sav", [(LocalAppData, r"Subnautica2\Saved\SaveGames")], ["savegame_*.sav"], 2),
    game!("Subnautica: Below Zero", BELOW_ZERO, r"<Steam library>\steamapps\common\SubnauticaZero\SNAppData\SavedGames\slot0000", "scene-objects.bin (the player), gameinfo.json (game mode)", [(SteamGame("SubnauticaZero"), r"SNAppData\SavedGames\*")], ["gameinfo.json", "scene-objects.bin"], 1),
    game!("Subsistence", "Game screen: the day, the time, strength, hunger, hydration, proteins and vegetables", r"<install folder>\Binaries\Win32", r"saveGame1.sav", [(SteamGame("Subsistence"), r"Binaries\Win32")], ["saveGame*.sav"], 1),
    game!("Sudden Strike 4", "Game screen: the stars of each mission", r"%USERPROFILE%\AppData\LocalLow\Kite Games\Sudden Strike 4\Profile", "profile.savegame", [(LocalLow, r"Kite Games\Sudden Strike 4\Profile")], ["profile.savegame"], 1),
    game!("Sudeki", "Game screen: money, and each character's HP and SP", r"%APPDATA%\Sudeki\Save", r"SAVESLOT<nnnn>\sudeki.fish", [(AppData, r"Sudeki\Save")], ["sudeki.fish"], 3),
    game!("Suikoden I & II HD Remaster", "Game screens for both games: Potch, every fighter's level, stats and runes, and the warehouse, where you can add items. In the second game also gear, carried items and the bag. Gear and runes keep to what each fighter can wear", r"<install folder>\Save\<user id>\gsd1 (Suikoden) and gsd2 (Suikoden II)", "Data1 … Data16", [(SteamGame("Suikoden I and II HD Remaster"), "Save")], ["Data*"], 3),
    game!("Suikoden IV (PlayStation 2)", "Game screen: potch, experience, weapon level and stats of every character, how many spells of each level they can cast, and the items in the bag", PS2_FOLDER, r"<game id>s400 … (one per save)", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.max", "*.cbs", "*.xps", "*.sps"], 3),
    game!("SULFUR", "Game screen: SulfCoins, every kind of ammo carried, and the hardcore and cheat flags", r"%USERPROFILE%\AppData\LocalLow\Perfect Random\Sulfur", r"Sulfur_SaveSlot_1.sss", [(LocalLow, r"Perfect Random\Sulfur")], ["Sulfur_SaveSlot_*.sss"], 1),
    game!("Sundered: Eldritch Edition", "Game screen: shards, elder fragments and play time of all three slots", r"%USERPROFILE%\AppData\LocalLow\Thunder Lotus Games\Sundered", r"SAVE_GAME.sav", [(LocalLow, r"Thunder Lotus Games\Sundered")], ["SAVE_GAME*.sav"], 1),
    game!("Sunless Sea", "Game screen: Echoes, fuel, supplies, crew, hull, terror and the captain's five stats", r"AppData\LocalLow\Failbetter Games\Sunless Sea\saves", r"<captain>.json", [(LocalLow, r"Failbetter Games\Sunless Sea\saves")], ["*.json"], 1),
    game!("Super Kirby Clash (3DS, decrypted saves)", "Game screen: apple gems and the red, blue, yellow and rare shards", r"The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", "savedata.dat (54,344 bytes)", [(AppData, r"Citra\sdmc")], ["savedata.dat"], 4),
    game!("Super Lucky's Tale", "Game screen: coins, lives and points", r"<install folder>\SLT_Data\SavesDir", r"SaveFile", [(SteamGame("Super Lucky's Tale"), r"SLT_Data\SavesDir")], ["SaveFile"], 2),
    game!("Super Mario 64 (N64, emulator saves)", "Game screen: for each of the four files the caps, keys, switches, secret stars, every course's six stars, 100-coin star, cannon and coin record. Both copies of the file and the checksums are kept right", N64_FOLDER, r"<ROM name>.eep (512 or 2048 bytes)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Mario 64*.eep"], 3),
    game!("Super Mario Bros. Wonder (Switch)", "Game screen: coins, Flower Coins and the lives of all four players", SWITCH_FOLDER, "game_data.sav (title id 010015100B514000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["game_data.sav"], 4),
    game!("Super Mario Galaxy (Wii, decrypted GameData.bin)", "Game screen: for each slot and for Mario and Luigi the Star Bits, deaths, the Hungry Lumas and every Power Star by portal. Opens a decrypted GameData.bin of the Wii; a ticked Power Star marks its mission as played too and the file's check is made again", WII_FOLDER, r"GameData.bin", [(AppData, r"Dolphin Emulator\Wii\title\00010000\524d4745")], ["GameData.bin"], 6),
    game!("Super Mario Galaxy 2 (Wii, decrypted GameData.bin)", "Game screen: for each slot the lives, Star Bits, coins, deaths, the Hungry Lumas, the Power Star gates, and every Power Star and Comet Medal by world. Opens a decrypted GameData.bin of the Wii; the world map is marked unlocked with a new Power Star and the file's check is made again", WII_FOLDER, r"GameData.bin", [(AppData, r"Dolphin Emulator\Wii\title\00010000\53423445")], ["GameData.bin"], 3),
    game!("Super Mario Kart (SNES, emulator saves)", "Game screen: the cups of all three classes and the best times and drivers of every track", SNES_FOLDER, r"<ROM name>.srm", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Super Mario Kart*.srm", "*Super Mario Kart*.sav"], 3),
    game!("Super Mario Odyssey (Switch)", "Game screen: coins, the Life-Up Heart, Assist Mode, two mini-game records, every Power Moon by kingdom, and the outfits, hats, souvenirs and stickers Mario owns", SWITCH_FOLDER, "File1.bin to File5.bin (title id 0100000000010000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["File?.bin"], 4),
    game!("Super Mario RPG: Legend of the Seven Stars (SNES, emulator saves)", "Game screen: for each used slot the coins, Frog Coins, flower points and Star Pieces, and every party member's level, experience, HP and stats", SNES_FOLDER, r"<ROM name>.srm (32 KiB)", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Mario RPG*.srm", "*Mario RPG*.sav", "*Seven Stars*.srm", "*Seven Stars*.sav"], 3),
    game!("Super Mario Sunshine (GameCube saves)", "Game screen: for each of the three Mario files the lives, the nozzles and Yoshi, and for every area its shine sprites, blue coins, events and scores; the shine sprite total is kept in step. Opens the .gci of the NTSC, PAL and Japanese discs and edits the newer of the two copies the game keeps; the sum is made again", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Sunshine*.gci", "*GMS*.gci", "*Mario*.gci"], 3),
    game!("Super Meat Boy 3D", "Game screen: each level's completion, bandage and deaths", r"%LOCALAPPDATA%\SuperMeatBoy3D\Saved\SaveGames", r"SG_SaveSlotData_Slot<n>.sav", [(LocalAppData, r"SuperMeatBoy3D\Saved\SaveGames")], ["SG_SaveSlotData_Slot?.sav"], 1),
    game!("Super Metroid (SNES, emulator saves)", "Game screen: for each of the three slots energy and reserve tanks, missiles, super missiles, power bombs, play time and the beams, suits and boots Samus has and has equipped. Each slot's sums, and their copies at the end of the file, are kept right", SNES_FOLDER, r"<ROM name>.srm (8 KiB)", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Super Metroid*.srm", "*Super Metroid*.sav"], 3),
    game!("Super Monkey Ball Banana Blitz HD (Switch)", "Game screen: bananas, open worlds and medals", SWITCH_FOLDER, "user_param (title id 0100B2A00E1E0000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["user_param"], 4),
    game!("Super Monkey Ball Banana Mania (Switch)", "Game screen: the points spent in the Points Shop", SWITCH_FOLDER, "user_param (title id 010001701248C000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["user_param"], 4),
    game!("Super Punch-Out!! (SNES, emulator saves)", "Game screen: the last opponent beaten, wins, losses, circuit scores and best times for all eight slots", SNES_FOLDER, r"<ROM name>.srm", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Super Punch-Out*.srm", "*Super Punch-Out*.sav"], 3),
    game!("Super Smash Bros. (N64, emulator saves)", "Game screen: the unlocked fighters and stage, every fighter's 1P Game, Break the Targets and Board the Platforms records, the 2P records and the options. The game's sum is made again on save; the emulator's .sra and .srm saves open with their words swapped or not", N64_FOLDER, r"<ROM name>.sra (32 KiB)", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Smash Bros*.sra", "*Smash Bros*.srm"], 3),
    game!("Super Smash Bros. Brawl (Wii saves)", "Game screen: hidden fighters and stages, 544 trophies, 699 stickers, songs, the challenge walls, coins and records", WII_FOLDER, "autosv0.bin", [(Documents, r"Dolphin Emulator\Wii"), (AppData, r"Dolphin Emulator\Wii")], ["autosv0.bin"], 3),
    game!("Super Smash Bros. Melee (GameCube saves)", "Game screen: the coins and what is unlocked: challengers, stages and modes. Opens the .gci of the NTSC, PAL and Japanese discs; the save blocks are unscrambled to edit and scrambled again, and every block's check is made again. Trophies and records are left out", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Smash*Melee*.gci", "*GALE*.gci"], 1),
    game!("Super Smash Bros. Ultimate (Switch)", "Game screen: fighters, gold, tickets, hammers, snacks, SP and spirit board items", SWITCH_FOLDER, "system_data.bin (title id 01006A800016E000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["system_data.bin"], 4),
    game!("Super Smash Flash", "Game screen: unlocked fighters", r"%APPDATA%\Macromedia\Flash Player\#SharedObjects", "ssfsavedata.sol", [(AppData, r"Macromedia\Flash Player\#SharedObjects")], ["ssfsavedata.sol"], 4),
    game!("Super Stunt Spectacular", "Game screen: points to spend, career level and best scores", r"<install folder>\Players", r"Player<n>.xml", [(SteamGame("Super Stunt Spectacular"), "Players")], ["Player?.xml"], 1),
    game!("Superdimension Neptune VS Sega Hard Girls", "Game screen: each character's level, experience, HP and SP", r"Steam\userdata\<your id>\571530\remote", r"data<NNNN>.sav (with data<NNNN>.savslot)", [(SteamUser("571530"), "remote")], ["data????.sav"], 1),
    game!("Supermarket Simulator", "Game screen: money, store level and points, the store upgrade and storage levels, equipment, bills, totals and the day. Easy Save 3 data", r"%USERPROFILE%\AppData\LocalLow\Nokta Games\Supermarket Simulator", "SaveFile.es3", [(LocalLow, r"Nokta Games\Supermarket Simulator")], ["*.es3"], 1),
    game!("Supraland", "Game screen: coins, the coin limit, sword damage, progress points and counters. Plain Unreal GVAS", r"%LOCALAPPDATA%\Supraland\Saved\SaveGames", r"*.sav", [(LocalAppData, r"Supraland\Saved\SaveGames")], ["*.sav"], 1),
    game!("Supraland Six Inches Under", "Game screen: coins, health, sword stats, jumps and totals", r"%LOCALAPPDATA%\SupralandSIU\Saved\SaveGames", r"SixInchesSave1.sav", [(LocalAppData, r"SupralandSIU\Saved\SaveGames")], ["SixInchesSave?.sav"], 1),
    game!("Swashbucklers: Blue vs. Grey", "Game screen: money, skill points, level-ups and totals", r"<install folder>\Save", r"save0000", [(SteamGame("Swashbucklers Blue vs. Grey"), "Save")], ["save0000"], 2),
    game!("Sword and Fairy 3", "Game screen: money, items, and the level, experience, HP, qi, MP and attributes of the five heroes", r"<install folder>\save", r"pal<NN>.arc", [(SteamGame("Sword and Fairy 3"), r"save")], ["*.arc"], 1),
    game!("Sword and Fairy 4", "Game screen: money, and the level, experience, HP, MP, rage and attributes of the four heroes", r"<install folder>\save", r"<N>.dat", [(SteamGame("Sword and Fairy 4"), r"save")], ["*.dat"], 1),
    game!("Sword and Fairy 5 Prequel", "Game screen: items, and the level, experience, HP, MP and qi of the five heroes", r"<install folder>\Save", r"<NN>.sav", [(SteamGame("Sword and Fairy 5 Prequel"), r"Save")], ["??.sav"], 1),
    game!("Sword Art Online: Fatal Bullet", "Game screen: the quantity of every weapon, costume, accessory, bullet and material in the inventory, with item names. The save is AES-256 encrypted blocks (with an HMAC at the end in newer versions), opened and re-sealed for you", r"%LOCALAPPDATA%\SAOFB\Saved\SaveGames", "SaveData.sav", [(LocalAppData, r"SAOFB\Saved\SaveGames")], ["SaveData.sav"], 1),
    game!("Sword of the Stars: The Pit", "Game screen: attributes, skills, health, psi points, food and points to spend", r"%APPDATA%\Sword of the Stars - The Pit", "*.sav", [(AppData, "Sword of the Stars - The Pit")], ["*.sav"], 1),
    game!("Syndicate (2012)", "Game screen: difficulty, the high score and best rank of every mission, and running totals", r"Documents\Syndicate\SaveGames\default", "_profile", [(Documents, r"Syndicate\SaveGames")], ["_profile"], 2),
    game!("System Shock (1994)", "Game screen: health, energy, cyberspace integrity, difficulty, and how many full clips of each ammo type and how many patches and explosives you carry, with your hardware versions", r"%APPDATA%\Nightdive Studios\System Shock EE", "SAVGAM00.DAT to SAVGAM07.DAT", [(AppData, r"Nightdive Studios\System Shock EE")], ["SAVGAM*.DAT", "savgam*.dat"], 4),
    game!("System Shock (2023)", "Game screen: health, energy, and how many of each item, patch and kind of ammunition you carry", r"%USERPROFILE%\Saved Games\Nightdive Studios\SystemShock\Saved\SaveGames", "a .sav file named after the save", [(SavedGames, r"Nightdive Studios\SystemShock\Saved\SaveGames")], ["*.sav"], 1),
    game!("Table Top Racing: World Tour", "Game screen: coins, experience, level and the result of every event", r"%USERPROFILE%\AppData\LocalLow\Playrise Digital\Table Top Racing World Tour\<id>", r"save0.dat", [(LocalLow, r"Playrise Digital\Table Top Racing World Tour\*")], ["save0.dat"], 1),
    game!("Tactics Ogre: Reborn", "Game screen: Goth, the union level, Chariot Tarot turns, the regard of every faction, the level and loyalty of each unit, and the count of consumables, magic, marks, materials, charms and equipment", r"Documents\My Games\Tactics Ogre Reborn\Steam\<number>", "GAME-<number>.SAV", [(Documents, r"My Games\Tactics Ogre Reborn")], ["GAME-*.SAV"], 3),
    game!("Taikou Risshiden V", "Game screen: your money and savings, and the soldiers, food, money and equipment of 180 castles", r"Documents\Koei\TAIKOU5", r"SAVEDATA.TR5", [(Documents, r"KOEI")], ["*.TR5"], 3),
    game!("Tails of Iron", "Game screen: health, ammunition and the unlocked weapon and ammunition types", r"<install folder>\TOI_Data\Resources\SaveFiles", r"PlayerProfile.JSON", [(SteamGame("Tails of Iron"), r"TOI_Data\Resources\SaveFiles")], ["PlayerProfile.JSON"], 1),
    game!("Tales of Phantasia (PlayStation)", "Game screen: Gald, everyone's level, HP, TP and stats, sword arts mastery, and how many of each item, food, weapon and piece of armor you hold", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Tales of Symphonia", "Game screen: gald, grade points, the records, all nine characters (level, experience, HP, TP and the stats) and every item. Gald is written in both places the game keeps it", r"Steam\userdata\<account>\372360\remote", "TOSSaveData0.dat (and TOSSaveData1.dat … for more slots)", [(SteamUser("372360"), "remote")], ["TOSSaveData*.dat"], 1),
    game!("Tales of Symphonia (GameCube)", "Game screen: gald, grade points, the records, all nine characters and every item", GC_FOLDER, r"<game>.gci", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Symphonia*.gci", "*GQS*.gci", "*GTO*.gci"], 3),
    game!("Tales of Vesperia: Definitive Edition", "Game screen: gald (also in the save list), level, experience, HP, TP and the base stats of all nine characters, and the count of each usable item, food and synthesis material by name", r"Steam\userdata\<account>\738540\remote", "TLSaveData0_00 … TLSaveData0_19", [(SteamUser("738540"), "remote")], ["TLSaveData*"], 1),
    game!("Tap Tap Infinity", "Game screen: gold, tokens, gems, heroes, guardians and spells", "The save the game exports in its options", "<save name>.txt", [(UserProfile, "Downloads")], ["*tap*infinity*.txt"], 1),
    game!("Tavern Master", "Game screen: money, quest points, the tavern's name, the skills, mood, level and salary of staff and guards, and the barrels and crates. Plain JSON", r"%USERPROFILE%\AppData\LocalLow\Untitled Studio\Tavern Master", r"CustomSave\s_N.json, save_autosave_full.json", [(LocalLow, r"Untitled Studio\Tavern Master")], ["s_*.json", "save_autosave_full.json"], 2),
    game!("Taxi Life: A City Driving Simulator", "Game screen: money (in cents), experience, skill points and skill levels of every autosave and save in the career file. The first autosave is the newest", r"%LOCALAPPDATA%\TaxiLife\Saved\SaveGames", "Career0.sav", [(LocalAppData, r"TaxiLife\Saved\SaveGames")], ["Career*.sav"], 1),
    game!("Team Kirby Clash Deluxe (3DS, decrypted saves)", "Game screen: apple gems, the four kinds of shards and the profile's counters", r"The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", "savedata.dat (8,464 bytes)", [(AppData, r"Citra\sdmc")], ["savedata.dat"], 4),
    game!("Teardown", "Game screen: cash, the tools you own with their ammunition and upgrades, mission scores, characters and valuables", r"Documents\Teardown", r"savegame.xml", [(Documents, r"Teardown"), (LocalAppData, r"Teardown")], ["savegame.xml"], 1),
    game!("Teenage Mutant Ninja Turtles: Mutants Unleashed", "Game screen: wisdom, tokens, combat shards, the day and the level of every ally", r"AppData\LocalLow\aheartfulofgames\mutants_unleashed", r"MutantsSaveData1", [(LocalLow, r"aheartfulofgames\mutants_unleashed")], ["MutantsSaveData?"], 1),
    game!("Teeto", "Game screen: points, acts, costumes and the finds in every level", r"%USERPROFILE%\AppData\LocalLow\Eat Pant Games\Teeto", r"PlayerSaveFile_<N>.json", [(LocalLow, r"Eat Pant Games\Teeto")], ["PlayerSaveFile_*.json"], 1),
    game!("Tekken (PlayStation)", "Game screen: the unlocked characters, the characters the arcade mode was completed with and the game options", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Tekken 2 (PlayStation)", "Game screen: the unlocked characters, the characters the arcade mode was completed with, the game options and each character's arcade and versus statistics; the save's scrambling and checksum are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Tekken 3 (PlayStation)", "Game screen: the unlocked characters, costumes, modes and movies, the characters the arcade mode was completed with, the Tekken Force key and high score, the game options and each character's arcade and versus statistics; the save's scrambling and checksum are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Tempest Rising", "Game screen: which campaign missions are open and finished, and the resets of doctrines and equipment used", r"%LOCALAPPDATA%\Tempest\Saved\SaveGames", r"<campaign>\<profile>.profile", [(LocalAppData, r"Tempest\Saved\SaveGames")], ["*.profile"], 2),
    game!("Terminator 2D: NO FATE", "Game screen: the modes you have opened, and the score and continues of your story run", r"%USERPROFILE%\AppData\LocalLow\Bitmap Bureau\Terminator 2D_ NO FATE", "Terminator_SaveStats.dat", [(LocalLow, r"Bitmap Bureau\Terminator 2D_ NO FATE")], ["Terminator_SaveStats.dat"], 1),
    game!("Terminator Salvation", "Game screen: ammo", r"%LOCALAPPDATA%\salvation\saves", "save<number>.sav", [(LocalAppData, r"salvation\saves")], ["save*.sav"], 1),
    game!("Terminator: Resistance", "Game screen: scrip, skill points, ammo, equipment and resources", r"%LOCALAPPDATA%\Terminator\Saved\SaveGames", "*.sav", [(LocalAppData, r"Terminator\Saved\SaveGames")], ["*.sav"], 1),
    game!("Terra Invicta", "Game screen: every faction's money, influence, operations, research, boost, mission control and space resources", r"Documents\My Games\TerraInvicta\Saves", "<name>.gz", [(Documents, r"My Games\TerraInvicta\Saves")], ["*.gz"], 1),
    game!("Terraria (characters)", TERRARIA_PLR, r"Documents\My Games\Terraria\Players", "<character>.plr", [(Documents, r"My Games\Terraria\Players"), (Documents, r"My Games\Terraria\tModLoader\Players")], ["*.plr"], 1),
    game!("Terraria (worlds)", FULL, r"Documents\My Games\Terraria\Worlds", "<world>.wld (Terraria 1.3.5 or later)", [(Documents, r"My Games\Terraria\Worlds"), (Documents, r"My Games\Terraria\tModLoader\Worlds")], ["*.wld"], 1),
    game!("TerraTech", "Game screen: money and the license level and experience with every corporation", r"%USERPROFILE%\Documents\My Games\TerraTech\Saves\<profile>\Campaign", r"<name>.sav", [(Documents, r"My Games\TerraTech\Saves\*\Campaign")], ["*.sav"], 2),
    game!("Test Drive Unlimited 2", "Game screen: money, casino coupons, the competition, collection, social and discovery points, and the upgrades of every car", r"Documents\Eden Games\Test Drive Unlimited 2\savegame\<profile>\PLAYERSAVE", "DATA", [(Documents, r"Eden Games\Test Drive Unlimited 2\savegame")], ["DATA"], 3),
    game!("Tetris Effect", "Game screen: your player level and its points", r"<install folder>\TetrisEffect\Saved\SaveGames\<Steam id>", "GAME.sav", [(SteamGame("Tetris Effect Connected"), r"TetrisEffect\Saved\SaveGames\*")], ["GAME.sav"], 2),
    game!("Tharsis", "Game screen: supplies, hull and research, and the health, dice and stress of the crew", r"Steam\userdata\<account>\323060\remote", r"savedata.sav", [(SteamUser("323060"), "remote")], ["savedata.sav"], 1),
    game!("The Admin", "Game screen: skill points and experience", r"%LOCALAPPDATA%\TheAdmin\Saved\SaveGames", "PlayerSave.sav", [(LocalAppData, r"TheAdmin\Saved\SaveGames")], ["PlayerSave.sav"], 1),
    game!("The Adventures of Chris", "Game screen: health, balloons, magic and cookies", r"AppData\LocalLow\Guin Entertainment LLC\Adventures of Chris", r"save<N>v2.aoc", [(LocalLow, r"Guin Entertainment LLC\Adventures of Chris")], ["save*v2.aoc"], 1),
    game!("The Adventures of Sir Kicksalot", "Game screen: skill ranks", r"%APPDATA%\Godot\app_userdata\The Adventures of Sir Kicksalot", r"<name>.tres", [(AppData, r"Godot\app_userdata\The Adventures of Sir Kicksalot")], ["*.tres"], 2),
    game!("The Alters", "Game screen: every resource in storage, such as metals, organic matter and rapidium, and the items made in the workshop", r"%LOCALAPPDATA%\11bitstudios\TheAlters\Steam\Saved\SaveGames", "*-day-*.sav", [(LocalAppData, r"11bitstudios\TheAlters\Steam\Saved\SaveGames\*")], ["*-day-*.sav"], 1),
    game!("The Ascent", "Game screen: credits, skill points, upgrade components and skills of every character", r"%LOCALAPPDATA%\TheAscent\Saved\SaveGames", r"SaveProfiles.sav", [(LocalAppData, r"TheAscent\Saved\SaveGames")], ["SaveProfiles.sav"], 1),
    game!("The Banner Saga", "Game screen: each caravan's renown, supplies, morale and people, and a table of every hero's ranks gained, kills, stat bonuses and injuries", r"%APPDATA%\TheBannerSaga\Local Store\save\saga1\<slot>", r"resume.save.json, sav_<chapter>.save.json", [(AppData, r"TheBannerSaga\Local Store\save")], ["resume.save.json", "sav_*.save.json"], 3),
    game!("The Banner Saga 2", "Game screen: each caravan's renown, supplies, morale and people, and a table of every hero's ranks gained, kills, stat bonuses and injuries", r"%APPDATA%\TheBannerSaga2\Local Store\save\saga2\<slot>", r"resume.save.json, sav_<chapter>.save.json", [(AppData, r"TheBannerSaga2\Local Store\save")], ["resume.save.json", "sav_*.save.json"], 3),
    game!("The Banner Saga 3", "Game screen: each caravan's renown, supplies, morale and people, and a table of every hero's ranks gained, kills, stat bonuses and injuries", r"%APPDATA%\TheBannerSaga3\Local Store\save\saga3\<slot>", r"resume.save.json, sav_<chapter>.save.json", [(AppData, r"TheBannerSaga3\Local Store\save")], ["resume.save.json", "sav_*.save.json"], 3),
    game!("The Bard's Tale", "Game screen: silver, experience, health and mana", r"%LOCALAPPDATA%\inXile entertainment\The Bard's Tale\Saved Games", r"RU0000", [(LocalAppData, r"inXile entertainment\The Bard's Tale\Saved Games")], ["RU????"], 1),
    game!("The Beast Within: A Gabriel Knight Mystery", "Game screen: score and who carries each item", r"<game folder> (GOG: GOG Games\Gabriel Knight 2)", "GK2SG.<number>", [(ProgramFilesX86, r"GOG Galaxy\Games\Gabriel Knight 2")], ["GK2SG.*"], 1),
    game!("The Binding of Isaac: Rebirth", "Game screen: Eden tokens, win streaks, deaths and the other counters, every achievement, seen collectible and challenge by name, and each character's completion marks, for Rebirth, Afterbirth, Afterbirth+ and Repentance", r"Steam\userdata\<account>\250900\remote (non-Steam: Documents\My Games\Binding of Isaac Repentance)", r"persistentgamedata<n>.dat, ab_/abp_/rep_/rep+ persistentgamedata<n>.dat", [(SteamUser("250900"), r"remote"), (Documents, r"My Games\Binding of Isaac Repentance"), (Documents, r"My Games\Binding of Isaac Afterbirth+"), (Documents, r"My Games\Binding of Isaac Rebirth")], ["*persistentgamedata?.dat"], 1),
    game!("The Bouncer (PlayStation 2)", "Game screen: for each of the 16 slots the clear count, the Bouncer Points and stat levels of Sion, Volt and Kou, their skills, the unlocked stages, characters and costumes, and the survival mode records; rank, points spent and checksum are written again", PS2_FOLDER, r"<game id> save folder (the save file inside it, named like the folder)", [(Documents, r"PCSX2\memcards")], ["*.ps2", "*.psu", "*.psv", "*.bin", "*.max", "*.cbs", "*.xps"], 3),
    game!("The Bureau: XCOM Declassified", "Game screen: experience and kills", r"Steam\userdata\<account>\65930\remote", "XSave<mission>", [(SteamUser("65930"), "remote")], ["XSave*", "xsave*"], 1),
    game!("The Callisto Protocol", "Game screen: Callisto Credits and the ammunition in every inventory slot, up to a full stack", r"%LOCALAPPDATA%\CallistoProtocol\Saved\SaveGames", "PhxManualSave<number>.sav", [(LocalAppData, r"CallistoProtocol\Saved")], ["Phx*Save*.sav"], 3),
    game!("The Dark Occult", "Game screen: talismans, voodoo dolls and crow eyes", r"%LOCALAPPDATA%\The_Dark_Occult\Saved\SaveGames", r"gamesaveslot_01.sav", [(LocalAppData, r"The_Dark_Occult\Saved\SaveGames")], ["gamesaveslot_*.sav"], 1),
    game!("The Disappearing of Gensokyo", "Game screen: points, each character's level and experience, and Kogasa's upgrades", r"Steam\userdata\<account>\776490\remote", r"save<N>", [(SteamUser("776490"), r"remote")], ["save*"], 1),
    game!("The Dungeon of Naheulbeuk: The Amulet of Chaos", "Game screen: gold, the experience, stat points, skill points, health and astral energy of every hero, and the amounts in the backpack", r"%USERPROFILE%\AppData\LocalLow\Artefacts Studio\Naheulbeuk\Save", "Game_*.sav", [(LocalLow, r"Artefacts Studio\Naheulbeuk\Save")], ["Game_*.sav"], 1),
    game!("The Elder Scrolls Adventures: Redguard", "Game screen: gold, potions and other supplies, and which items Cyrus carries", r"<install folder>\Redguard\SAVEGAME\SAVEGAME.<NNN>", r"SAVEGAME.SAV", [(SteamGame("The Elder Scrolls Adventures Redguard"), r"Redguard\SAVEGAME")], ["savegame.sav"], 2),
    game!("The Elder Scrolls II: Daggerfall", "Game screen: gold, level, health, spell points, attributes, all 35 skills, reputation, the bank account and loan in every region, letters of credit, arrows, and the condition of items. For the original game", r"<install folder>\DF\DAGGER\SAVE<n>", "SAVETREE.DAT", [(SteamGame("The Elder Scrolls Daggerfall"), r"DF\DAGGER"), (ProgramFilesX86, r"GOG Galaxy\Games\Daggerfall")], ["SAVETREE.DAT"], 3),
    game!("The Elder Scrolls II: Daggerfall (Daggerfall Unity)", "Game screen: gold carried, level, health, magicka and fatigue, the eight attributes, all 35 skills, resistances, reputations and the gold in each region's bank, from SaveData.txt", r"%USERPROFILE%\AppData\LocalLow\Daggerfall Workshop\Daggerfall Unity\Saves\<name>-<n>", "SaveData.txt", [(LocalLow, r"Daggerfall Workshop\Daggerfall Unity\Saves")], ["SaveData.txt"], 2),
    game!("The Elder Scrolls III: Morrowind", "Game screen: level, gold, the eight attributes, all 27 skills, health, fatigue and magicka, faction rank and reputation, carried items and spells. Items and spells can be added", r"<install folder>\Saves (Steam: Steam\steamapps\common\Morrowind\Saves; GOG: <install folder>\Saves)", "Quicksave.ess, Autosave.ess, Save <n>.ess", [(SteamGame("Morrowind"), "Saves"), (SteamGame("Morrowind"), r"Data Files\Saves")], ["*.ess"], 1),
    game!("The Elder Scrolls IV: Oblivion", "Game screen: level (the load screen follows), gold, the eight attributes, all 21 skills, base health, carried items and spells. Items and spells can be added", r"Documents\My Games\Oblivion\Saves", "Save <n> - <name>....ess, quiksave.ess, autosave.ess", [(Documents, r"My Games\Oblivion\Saves"), (Documents, r"My Games\Oblivion GOTY\Saves")], ["*.ess"], 1),
    game!("The Elder Scrolls IV: Oblivion Remastered", "Game screen: level, gold, the eight attributes, all 21 skills and the health gained by levelling; the level is kept equal in the load screen. The classic save inside the Unreal file is unpacked and packed again (needs the compression library of any game on this PC).", r"Documents\My Games\Oblivion Remastered\Saved\SaveGames", "<slot name>.sav", [(Documents, r"My Games\Oblivion Remastered\Saved\SaveGames")], ["*.sav"], 1),
    game!("The Elder Scrolls: Arena", "Game screen: gold, experience, health, spell points, attributes, potions, charges of magic items, and the condition of weapons and armor", r"<install folder>\ARENA", "SAVEENGN.00 to SAVEENGN.09", [(SteamGame("The Elder Scrolls Arena"), r"ARENA"), (ProgramFilesX86, r"GOG Galaxy\Games\The Elder Scrolls Arena")], ["saveengn.0?"], 3),
    game!("The Evil Within", "Game screen: green gel, trap parts, weapon upgrade levels for the handgun, shotgun, rifle, magnum and Agony Crossbow, and stat upgrades from inventory.zwei (its checksum is written again on save)", r"Saved Games\TangoGameworks\The Evil Within\base\savegame\<slot>", r"inventory.zwei", [(SavedGames, r"TangoGameworks\The Evil Within\base\savegame")], ["inventory.zwei"], 2),
    game!("The Evil Within 2", "Game screen: green gel, weapon parts, crafting materials and ammo", r"Saved Games\TangoGameworks\The Evil Within 2\base\savegame", "global.tsb", [(SavedGames, r"TangoGameworks\The Evil Within 2\base\savegame\GAME-SLOT*")], ["global.tsb"], 1),
    game!("The Fall: Last Days of Gaia", "Game screen: each party member's experience, attributes, skills and unspent points, rounds in ammo packs, and weapon and armor condition", r"%APPDATA%\Silver Style Entertainment\The Fall - Last Days of Gaia\savegames", r"savegame<NNNN>", [(AppData, r"Silver Style Entertainment\The Fall - Last Days of Gaia\savegames")], ["savegame*", "quicksave"], 1),
    game!("The First Berserker: Khazan", "Game screen: gold, Lacrima, skill points and attributes", r"%LOCALAPPDATA%\The First Berserker Khazan\Saved\SaveGames\<Steam ID>", "SaveGame00_Player.sav", [(LocalAppData, r"The First Berserker Khazan\Saved\SaveGames\*"), (LocalAppData, r"The First Berserker Khazan\Saved\SaveGames")], ["SaveGame*_Player.sav"], 1),
    game!("The First Tree", "Game screen: stars and jump height", r"AppData\LocalLow\David Wehle\The First Tree", "Save.txt", [(LocalLow, r"David Wehle\The First Tree")], ["save.txt"], 1),
    game!("The Forest", "Game screen: health, stamina, energy, fullness, thirst, sanity and strength, every item the player carries with the game's own limit, more than 80 tools, weapons, foods and materials to add, and a Max crafting materials button", r"%USERPROFILE%\AppData\LocalLow\SKS\TheForest\<Steam id>\SinglePlayer\Slot<N>", "__RESUME__ (also in each Multiplayer slot)", [(LocalLow, r"SKS\TheForest\*\SinglePlayer\*"), (LocalLow, r"SKS\TheForest\*\Multiplayer\*")], ["__RESUME__"], 3),
    game!("The Godfather: The Game", "Game screen: money", r"Documents", "<date and time>", [(Documents, "The Godfather The Game"), (Documents, "The Godfather")], ["20*/20*"], 1),
    game!("The Hong Kong Massacre", "Game screen: points, unlocked levels and the upgrades of all four weapons", r"AppData\LocalLow\VRESKI\The Hong Kong Massacre", r"playerSave.thkm", [(LocalLow, r"VRESKI\The Hong Kong Massacre")], ["playerSave*.thkm"], 1),
    game!("The House Always Wins", "Game screen: the money of your casino", r"%LOCALAPPDATA%\TheHouseAlwaysWins\Saved\SaveGames", "L_Design_NewMainWorld.sav", [(LocalAppData, r"TheHouseAlwaysWins\Saved\SaveGames")], ["L_Design_*.sav"], 2),
    game!("The Journeyman Project 2: Buried in Time", "Game screen: inventory, oxygen, and the deeds that count for the score", r"<install folder>\data2", "<name>.sav", [(ProgramFilesX86, r"GOG Galaxy\Games\The Journeyman Project 2\data2")], ["*.sav"], 1),
    game!("The Last Hero of Nostalgaia", "Game screen: Memory, stats, and the count of each item you carry", r"%USERPROFILE%\AppData\LocalLow\OverTheMoon\TLHON", r"SaveData.txt", [(LocalLow, r"OverTheMoon\TLHON")], ["SaveData.txt"], 1),
    game!("The Last of Us Part I", "Game screen: health, supplements, parts, crafting materials, ready-made items, ammunition and the rounds in each weapon", r"%USERPROFILE%\Saved Games\The Last of Us Part I\users\<id>\savedata\SAVEFILE<slot>", "USR-DATA", [(SavedGames, r"The Last of Us Part I\users\*\savedata\*")], ["USR-DATA"], 1),
    game!("The Last of Us Part II", "Game screen: health, supplements, parts, crafting materials, ready-made items, ammunition and the rounds in each weapon", r"Documents\The Last of Us Part II\<id>\savedata\SAVEFILE<slot>", "USR-DATA", [(Documents, r"The Last of Us Part II\*\savedata\*")], ["USR-DATA"], 1),
    game!("The Last Remnant", "Game screen (original PC release): gold, Battle Rank and its experience, play time, the Mr. Diggs attempts, and the item bag by name: consumables, crafting materials, monster parts, captured monsters and recipes, including ones you don't have. A Max crafting materials button fills what you carry", r"Documents\My Games\The Last Remnant\<user>\Save", r"savegame00 … (1,719,936 bytes)", [(Documents, r"My Games\The Last Remnant"), (Documents, r"My Games\The last remnant\RushGame\Save")], ["savegame*"], 1),
    game!("The Legend of Dragoon (PlayStation)", "Game screen: gold, stardust, the level, HP, MP and SP of all nine characters, their equipment and additions, and the items carried", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("The Legend of Heroes: Trails beyond the Horizon", "Game screen: mira, G-Tokens, casino tokens, sepith, difficulty, each character's experience, HP, EP and CP, and every item by name. You can add items you don't have", r"%USERPROFILE%\Saved Games\Falcom\Kai\save<NNN>", "user.dat", [(SavedGames, r"Falcom\Kai\*")], ["user.dat"], 1),
    game!("The Legend of Heroes: Trails in the Sky", "Game screen: Mira, sepith, the levels of the characters and items by name. You can add items you don't have", r"Saved Games\FALCOM\ED6", "SVDAT<NNN>.SAV", [(SavedGames, r"FALCOM\ED6"), (SteamUser("251150"), r"remote\FC")], ["SVDAT*.SAV"], 1),
    game!("The Legend of Heroes: Trails in the Sky SC", "Game screen: Mira, sepith, the levels of the characters and items by name. You can add items you don't have", r"Saved Games\FALCOM\ED_SORA2", "SVDAT<NNN>.SAV", [(SavedGames, r"FALCOM\ED_SORA2"), (SteamUser("251150"), r"remote\SC")], ["SVDAT*.SAV"], 1),
    game!("The Legend of Heroes: Trails in the Sky the 3rd", "Game screen: Mira, sepith, the levels of the characters and items by name. You can add items you don't have", r"Saved Games\FALCOM\ED_SORA3", "SVDAT001.SAV … (Auto0.sav … are the autosaves)", [(SavedGames, r"FALCOM\ED_SORA3")], ["SVDAT*.SAV", "Auto*.sav"], 1),
    game!("The Legend of Heroes: Trails into Reverie", "Game screen: mira, sepith and every item by name. You can add items you don't have", r"Saved Games\FALCOM, in the game's own folder", "save<NNN>.dat", [(SavedGames, r"FALCOM\ed8_ps5"), (SavedGames, r"FALCOM\*Reverie*")], ["save*.dat"], 1),
    game!("The Legend of Heroes: Trails of Cold Steel", "Game screen: Mira, sepith, each Class VII member's level, experience, HP, EP, CP and nine stats, and items by name. You can add items you don't have", r"Saved Games\Falcom\ed8", "save000.dat … (save511.dat is the autosave)", [(SavedGames, r"Falcom\ed8")], ["save*.dat"], 1),
    game!("The Legend of Heroes: Trails of Cold Steel II", "Game screen: Mira, sepith, the levels of the characters and items by name. You can add items you don't have", r"Saved Games\Falcom\ed8_2", "save<NNN>.dat", [(SavedGames, r"Falcom\ed8_2")], ["save*.dat"], 1),
    game!("The Legend of Heroes: Trails of Cold Steel III", "Game screen: Mira, sepith, the levels of the characters and items by name. You can add items you don't have", r"Saved Games\FALCOM\ed8_psv3", "save<NNN>.dat", [(SavedGames, r"FALCOM\ed8_psv3")], ["save*.dat"], 1),
    game!("The Legend of Heroes: Trails of Cold Steel IV", "Game screen: Mira, sepith, the levels of the characters and items by name. You can add items you don't have", r"Saved Games\FALCOM\ed8_psv4", "save<NNN>.dat, autosave<NN>.dat", [(SavedGames, r"FALCOM\ed8_psv4")], ["save*.dat", "autosave*.dat"], 1),
    game!("The Legend of Heroes: Trails through Daybreak", "Game screen: mira, sepith, difficulty, L.G.C. alignment, each character's experience, HP, EP and CP, and every item by name. You can add items you don't have", r"%USERPROFILE%\Saved Games\Falcom\Kuro\save<NNN>", "user.dat", [(SavedGames, r"Falcom\Kuro\*")], ["user.dat"], 1),
    game!("The Legend of Heroes: Trails through Daybreak II", "Game screen: mira, S-Tokens, sepith, difficulty, each character's experience, HP, EP and CP, and every item by name. You can add items you don't have", r"%USERPROFILE%\Saved Games\Falcom\Kuro2\save<NNN>", "user.dat", [(SavedGames, r"Falcom\Kuro2\*")], ["user.dat"], 1),
    game!("The Legend of Kyrandia: Book One", "Game screen: inventory, birthstones, the item in hand and the amulet's powers", r"%APPDATA%\ScummVM\Saved games", "kyra1-cd.000 …", [(AppData, r"ScummVM\Saved games")], ["kyra1*.???"], 1),
    game!("The Legend of Kyrandia: Hand of Fate", "Game screen: inventory, spellbook pages and the item in hand", r"%APPDATA%\ScummVM\Saved games", "kyra2-cd.000 …", [(AppData, r"ScummVM\Saved games")], ["kyra2*.???"], 1),
    game!("The Legend of Zelda: A Link to the Past (SNES, emulator saves)", "Game screen: for each of the three slots hearts, magic, rupees, bombs and arrows with their capacity upgrades, the sword, shield, tunic and every item, and the four bottles. The slot's sum is kept right", SNES_FOLDER, r"<ROM name>.srm (8 KiB)", [(Documents, "Snes9x"), (Documents, "ROMs")], ["*Link to the Past*.srm", "*Link to the Past*.sav"], 3),
    game!("The Legend of Zelda: Breath of the Wild", "Game screen: rupees, max hearts and stamina, Korok seeds, weapon, bow and shield durability and bonuses, armour upgrades and dyes, horse bonds, and the amounts of materials (with a Max crafting materials button at the game's 999 limit), food and arrows by name. Wii U and Switch saves of any game version", r"Cemu: mlc01\usr\save\00050000\101c9400\user\80000001. Switch: an emulator's save folder or a dump from your own console (title id 01007EF00011E000)", "game_data.sav (one per slot folder, with caption.sav and the screenshot)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["game_data.sav"], 5),
    game!("The Legend of Zelda: Link's Awakening (Game Boy and Game Boy Color, emulator saves)", "Game screen: health, rupees, items and their levels, key items, instruments, dungeon items and photos of every save slot, in the original and DX", GB_FOLDER, r"<ROM name>.sav", [(Documents, "SameBoy"), (Documents, "ROMs")], ["*Link's Awakening*.sav", "*Zelda*Awakening*.sav"], 3),
    game!("The Legend of Zelda: Majora's Mask (N64 and GameCube saves)", "Game screen: for each slot rupees and wallet, health, heart pieces, magic, double defense, the sword, shield, quiver and bomb bag with every ammunition count, all items, masks, songs and boss remains, each temple's stray fairies, keys, map, compass and boss key, and the owl statues; the Bombers' Notebook, heart pieces and other events are in the Tree. An owl-statue save is edited when the slot has one, since that is what the game loads. Opens the emulator's .fla and .srm saves (also with swapped words) and the GameCube .gci of the Collector's Edition disc; the sum and the backup copy are kept right", N64_FOLDER, r"<ROM name>.fla (128 KiB) or the .gci of the GameCube disc", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Majora*.fla", "*Majora*.srm", "*Zelda*.gci"], 3),
    game!("The Legend of Zelda: Ocarina of Time (N64 and GameCube saves)", "Game screen: for each of the three files health, magic, rupees, the equipment, every item with its ammunition and upgrades, the songs, medallions and stones, and each dungeon's map, compass and boss key; the rest (skulltulas, heart pieces, events) is in the Tree. Opens the emulator's .sra and .srm saves (also with swapped words) and the GameCube .gci of the Master Quest and Collector's Edition discs; the sum and backup copy are kept right", N64_FOLDER, r"<ROM name>.sra (32 KiB) or the .gci of the GameCube disc", [(Documents, "Project64"), (AppData, "Project64"), (Documents, "ROMs")], ["*Zelda*Ocarina*.sra", "*Ocarina*.srm", "*Zelda*.gci"], 3),
    game!("The Legend of Zelda: Oracle of Ages (Game Boy Color, emulator saves)", "Game screen: for each of the three slots health, heart pieces, rupees, deaths, sword and shield levels, bombs, bombchus and every kind of seed. Each slot's sum is kept right", GB_FOLDER, r"<ROM name>.sav (8 KiB)", [(Documents, "BGB"), (Documents, "ROMs")], ["*Oracle of Ages*.sav", "*Oracle of Ages*.srm"], 3),
    game!("The Legend of Zelda: Oracle of Seasons (Game Boy Color, emulator saves)", "Game screen: for each of the three slots health, heart pieces, rupees, deaths, sword and shield levels, bombs, bombchus and every kind of seed. Each slot's sum is kept right", GB_FOLDER, r"<ROM name>.sav (8 KiB)", [(Documents, "BGB"), (Documents, "ROMs")], ["*Oracle of Seasons*.sav", "*Oracle of Seasons*.srm"], 3),
    game!("The Legend of Zelda: Tears of the Kingdom", "Game screen: rupees, max hearts, stamina and battery, pony points, and the amounts of materials (with a Max crafting materials button at the game's limits) and arrows by name, plus the durability and bonus of weapons, bows and shields, and the dye colour and upgrade of armour. Decrypted Switch saves of any game version. Food and key items are left alone", SWITCH_FOLDER, "progress.sav (one per slot folder, with caption.sav and the screenshot)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["progress.sav"], 5),
    game!("The Legend of Zelda: The Minish Cap (Game Boy Advance, emulator saves)", "Game screen: for each of the three slots health, heart pieces, rupees and wallet, bombs and arrows with their bags, the items, bottles, quest items, tiger scrolls and dungeon keys, and the options. Opens the 8 KiB .sav of emulators and the Wii U virtual console; the file's second copy and each slot's check are written too", GBA_FOLDER, r"<ROM name>.sav (8 KiB)", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Minish*.sav", "*Minish*.srm", "*Zelda*Minish*.sav"], 3),
    game!("The Legend of Zelda: The Wind Waker (GameCube saves)", "Game screen: for each slot health (in quarter hearts), magic, rupees, the equipment and wallet, every item, bag and quantity, the figurines, the dungeons' maps, compasses and keys, the songs and quest items and the events (Big Octos, mini-games, postbox and more). Opens the .gci of the NTSC, PAL, Japanese and Korean discs; the sum is made again and the sword, shield and bracelet flags follow the equipment you pick. The heart piece flags, day time and map location are left out", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Zelda*Wind*Waker*.gci", "*GZL*.gci"], 3),
    game!("The Legend of Zelda: Twilight Princess (GameCube saves)", "Game screen: for each of the three slots hearts, rupees and wallet, the equipment, the items, bottles and bomb bags, the arrows and seeds, and the Tears of Light. Opens the .gci of the NTSC, PAL and Japanese discs; each edited slot's sum is made again and the owned flags follow the sword, shield and tunic you pick", GC_FOLDER, r"<game>.gci (one file for the whole game)", [(AppData, r"Dolphin Emulator\GC"), (Documents, r"Dolphin Emulator\GC")], ["*Twilight*Princess*.gci", "*GZ2*.gci"], 3),
    game!("The LEGO NINJAGO Movie Video Game", "Game screen: the stud wallet (the game keeps it in several places in the save; all are written, and it has no checksum)", r"<Steam folder>\userdata\<id>\640590\remote\savedgames", r"slot<number>\game01.savegamedata", [(SteamUser("640590"), r"remote\savedgames")], ["*/*.savegamedata"], 2),
    game!("The Long Dark", "Game screen: condition, hunger, thirst, fatigue and cold, skill points, and the amounts of materials, ammo and medicine in the backpack", r"%LOCALAPPDATA%\Hinterland\TheLongDark", "sandbox1 … (no extension)", [(LocalAppData, r"Hinterland\TheLongDark")], ["sandbox*", "ep*", "story*", "challenge*"], 1),
    game!("The Long Drive", "Game screen: the driver's health, food, water and sleep, the distance driven and the world time, from the .tlds save (a .NET BinaryFormatter file, read and written in place)", r"%USERPROFILE%\AppData\LocalLow\Genesz\TheLongDrive", r"<save>\TLDsaveData.tlds (and TLDsaveProp.tldsp)", [(LocalLow, r"Genesz\TheLongDrive"), (Documents, r"TheLongDrive\Saves")], ["*.tlds"], 3),
    game!("The Long Return", "Game screen: crystals and deaths, in total and by zone", r"%USERPROFILE%\AppData\LocalLow\Max Nielsen\The Long Return\data", "game_data.txt", [(LocalLow, r"Max Nielsen\The Long Return\data")], ["game_data.txt"], 1),
    game!("The Lord of the Rings: The Battle for Middle-earth", "Game screen: units, levels, experience and kills", r"%APPDATA%\My Battle for Middle-earth Files\Save", "<number>.sav", [(AppData, r"My Battle for Middle-earth Files\Save")], ["*.sav"], 1),
    game!("The Messenger", "Game screen: each save slot's Time Shards, gear, play time, deaths and New Game Plus count", r"%USERPROFILE%\AppData\LocalLow\Sabotage Studio\The Messenger", r"SaveGame.txt", [(LocalLow, r"Sabotage Studio\The Messenger")], ["SaveGame.txt"], 1),
    game!("The Outer Worlds", "Game screen: Bits, skill points, item counts and reputations", r"%USERPROFILE%\Saved Games\The Outer Worlds", "SaveGame.dat", [(SavedGames, "The Outer Worlds"), (SavedGames, "The Outer Worlds Epic Games"), (SavedGames, "The Outer Worlds Spacers Choice"), (SavedGames, "The Outer Worlds Windows 10")], ["SaveGame.dat"], 3),
    game!("The Pathless", "Game screen: crystals, spirit and statistics", r"%LOCALAPPDATA%\Pathless\Saved\SaveGames", r"PathlessSave_ManualSave<number>.sav", [(LocalAppData, r"Pathless\Saved\SaveGames")], ["PathlessSave_*.sav"], 1),
    game!("The Persistence", "Game screen: FAB chips, stem cells, Erebus tokens and DNA upgrade levels for each game mode", r"Steam\userdata\<account>\1140100\remote", r"persistencesaveslot", [(SteamUser("1140100"), "remote")], ["persistencesaveslot*"], 2),
    game!("The Planet Crafter", "Game screen: Terra tokens, each planet's terraformation levels, your oxygen, thirst and health, the game settings, your blueprints, and the items in your backpack (with a Max crafting materials button that fills the free slots, since every item takes one slot)", r"%USERPROFILE%\AppData\LocalLow\MijuGames\Planet Crafter", r"Survival-1.json … (one per save)", [(LocalLow, r"MijuGames\Planet Crafter")], ["*.json"], 1),
    game!("The Plucky Squire", "Game screen: light bulbs, moves and sword upgrades", r"%LOCALAPPDATA%\Storybook\Saved\SaveGames", "PlayerSlot<n>.sav", [(LocalAppData, r"Storybook\Saved\SaveGames"), (LocalAppData, r"Storybook\Saved\SaveGames\*")], ["PlayerSlot*.sav"], 1),
    game!("The Precinct", "Game screen: upgrade points and the ammunition for every weapon", r"%USERPROFILE%\AppData\LocalLow\Fallen Tree Games Ltd\The Precinct\SaveGame_Steam\SceneMap_default", "AllManagers.dat.bson", [(LocalLow, r"Fallen Tree Games Ltd\The Precinct\SaveGame_*\SceneMap_default")], ["AllManagers*.dat.bson"], 1),
    game!("The Riftbreaker", "Game screen: the stock of every building material and the ammunition, with specimens shown", r"Documents\The Riftbreaker\campaignV2", "<save>.cs", [(Documents, r"The Riftbreaker")], ["*.cs"], 3),
    game!("The Simpsons: Hit & Run", "Game screen: coins, collector cards and outfits, with what you have finished in each level", r"<install folder>, or %USERPROFILE%\Documents\My Games\Lucas' Simpsons Hit & Run Mod Launcher\Saved Games", "Save1", [(ProgramFilesX86, r"Vivendi Universal Games\The Simpsons Hit & Run"), (Documents, r"My Games\Lucas' Simpsons Hit & Run Mod Launcher\Saved Games")], ["Save?"], 3),
    game!("The Sims (2000) / The Sims Legacy Collection", "Game screen: each family's funds and family friends, and every Sim's skills and personality", r"%USERPROFILE%\Saved Games\Electronic Arts\The Sims 25\UserData (Legacy Collection); <install folder>\UserData (original)", r"Neighborhood.iff (one per neighbourhood: UserData, UserData2 …)", [(SavedGames, r"Electronic Arts\The Sims 25")], ["Neighborhood.iff"], 2),
    game!("The Sims 2 / The Sims 2 Legacy Collection", "Game screen: each family's funds and every Sim's skills, personality, job performance and aspiration score. The package is written again with the changed parts uncompressed (as SimPE does)", r"Documents\EA Games\The Sims 2\Neighborhoods\N001 (and N002 …); Ultimate Collection / Legacy: Documents\EA Games\The Sims 2 Ultimate Collection", r"N001_Neighborhood.package (one per neighbourhood)", [(Documents, r"EA Games\The Sims 2"), (Documents, r"EA Games\The Sims 2 Ultimate Collection"), (Documents, r"EA Games\The Sims 2 Legacy")], ["*_Neighborhood.package"], 3),
    game!("The Sims 3", "Game screen: each household's funds and every Sim's lifetime reward points, lifetime happiness, celebrity, job and school performance, needs and skills of every age group (with Fill every need and Max every skill buttons); the supernatural type is shown read-only. The game data is stored uncompressed when saved, so the file grows", r"Documents\Electronic Arts\The Sims 3\Saves\<town>.sims3", r"<world>_0x….nhd (one per saved town)", [(Documents, r"Electronic Arts\The Sims 3\Saves")], ["*.nhd"], 2),
    game!("The Sims 4", "Game screen: one tab per household with its funds and, for every Sim, needs and skill levels (Max every skill, Fill every need), satisfaction points, friendship and romance with other Sims, traits and job levels. The file grows when saved. Game versions 1.112 to 1.124", r"Documents\Electronic Arts\The Sims 4\saves", r"Slot_00000001.save … (and .save.ver0 backups)", [(Documents, r"Electronic Arts\The Sims 4\saves")], ["Slot_*.save"], 1),
    game!("The Sinking City", "Game screen: skill points, crafting resources, ammo and first aid", r"%LOCALAPPDATA%\TSCGame\Saved\SaveGames", "ManualSave<number>.sav, AutoSave<number>.sav", [(LocalAppData, r"TSCGame\Saved\SaveGames")], ["ManualSave*.sav", "AutoSave*.sav", "CheckpointSave*.sav"], 1),
    game!("The Smurfs 2: The Prisoner of the Green Stone", "Game screen: essence, green crystals and health in every slot", r"%LOCALAPPDATA%\SM2\Saved\SaveGames", r"flow.sav", [(LocalAppData, r"SM2\Saved\SaveGames")], ["flow.sav"], 1),
    game!("The Spell Brigade", "Game screen: gold, upgrades and the rank of every wizard", r"%USERPROFILE%\AppData\LocalLow\BoltBlasterGames\TheSpellBrigade", r"SaveFile.es3", [(LocalLow, r"BoltBlasterGames\TheSpellBrigade")], ["SaveFile.es3"], 1),
    game!("The Technomancer", "Game screen: serum, experience of the hero and the companions, potions and crafting parts", r"Documents\The Technomancer", r"*.fsav", [(Documents, r"The Technomancer")], ["*.fsav"], 1),
    game!("The Tenants", "Game screen: money, level, experience, skill points and unlocked leases, bank offers and storage", r"%USERPROFILE%\AppData\LocalLow\Ancient Forge Studio\The Tenants\Save Files", r"save0.sav", [(LocalLow, r"Ancient Forge Studio\The Tenants\Save Files")], ["save?.sav"], 1),
    game!("The Thing: Remastered", "Game screen: the ammunition carried for every weapon you have found", r"%USERPROFILE%\Saved Games\Nightdive Studios\The Thing\saves", "Slot0.sav …, Autosave.sav", [(SavedGames, r"Nightdive Studios\The Thing\saves")], ["Slot*.sav", "Autosave.sav"], 1),
    game!("The Vagrant", "Game screen: gold, mana, health, magic, base attack and totals", r"%LOCALAPPDATA%\TheVagrant\Saved\SaveGames", r"SaveSlot0.sav", [(LocalAppData, r"TheVagrant\Saved\SaveGames")], ["SaveSlot*.sav"], 1),
    game!("The Walking Dead: Survival Instinct", "Game screen: how many of each item and how much ammunition is carried", r"<install folder>\SavedData\<account>\CONTENT", "CAREER", [(SteamGame("The Walking Dead - Survival Instinct"), "SavedData")], ["CAREER"], 3),
    game!("The Wheel of Time", "Game screen: health and items", r"<game folder>\Save", "Save<number>.usa", [(ProgramFilesX86, r"GOG Galaxy\Games\The Wheel of Time\Save"), (ProgramFilesX86, r"WheelOfTime\Save")], ["Save*.usa"], 1),
    game!("The Wild Eight", "Game screen: skill levels and how many of each item the backpack holds", r"Documents\TheWildEight", "Player.byte", [(Documents, "TheWildEight")], ["Player.byte"], 2),
    game!("The Witcher 2: Assassins of Kings", "Game screen: Geralt's experience, unspent talent points, Orens and the counts of his stackable items (ingredients, materials, traps, enhancements, bolts and daggers) by name. The save's DZIP container is unpacked and packed again", r"Documents\Witcher 2\gamesaves (Steam Cloud: Steam\userdata\<account>\20920\remote)", r"ManualSave_<N>.sav, AutoSave_<N>.sav, QuickSave.sav", [(Documents, r"Witcher 2\gamesaves"), (SteamUser("20920"), "remote")], ["*.sav"], 1),
    game!("The Witcher 3", FULL, r"Documents\The Witcher 3\gamesaves", r"ManualSave_*.sav, AutoSave_*.sav", [(Documents, r"The Witcher 3\gamesaves")], ["*.sav"], 1),
    game!("The Witcher: Enhanced Edition", "Game screen: orens, experience, unspent bronze, silver and gold talents, toxicity, and how many of each alchemy ingredient and food you carry, with a Max crafting materials button. Potions and other items are shown", r"Documents\The Witcher\saves", "<save name>.TheWitcherSave", [(Documents, r"The Witcher\saves")], ["*.TheWitcherSave"], 1),
    game!("Thea: The Awakening", "Game screen: the experience of each god", r"<install folder>\Thea_Data\Saves\<number>", "profile", [(SteamGame("Thea The Awakening"), r"Thea_Data\Saves")], ["profile"], 2),
    game!("Theatrhythm Final Fantasy: Curtain Call (3DS, decrypted saves)", "Game screen: Rhythmia, every character with level, resets and bonus stats, items, shards, ability scrolls and CollectaCards of both slots", r"The decrypted save from Checkpoint, JKSM or GodMode9, or Citra's sdmc folder", r"savedata.bk", [(AppData, r"Citra\sdmc")], ["savedata.bk"], 3),
    game!("theHunter: Call of the Wild", "Game screen: cash, level, XP and the skill and perk points of the profile; every animal of a reserve with its weight, trophy score and medal, Great Ones, and hunting pressure", r"Documents\Avalanche Studios\COTW\Saves\<Steam id> (Steam)", "thp_player_profile_adf, animal_population_* (also in each slots folder)", [(Documents, r"Avalanche Studios\COTW\Saves\*"), (Documents, r"Avalanche Studios\theHunter Call of the Wild\Saves\*")], ["thp_player_profile_adf", "animal_population_*"], 2),
    game!("theHunter: Primal", "Game screen: tokens, experience and health", "the game's own folder", "tHPsave.sav", [(SteamGame("theHunter Primal"), "")], ["tHPsave.sav"], 1),
    game!("Theme Hospital", "Game screen: the money of your hospital", r"<Steam library>\steamapps\common\Theme Hospital\SAVE", "<name>.h1 to .h8", [(SteamGame("Theme Hospital"), r"SAVE")], ["*.h[1-8]"], 1),
    game!("Thief (2014)", "Game screen: gold, focus points, arrows, food and poppies", r"Steam\userdata\<account>\239160\remote", "Thief<slot>C.sav, Thief<slot>R.sav", [(SteamUser("239160"), "remote")], ["Thief[0-9]*.sav"], 1),
    game!("Thief Gold", "Game screen: health, arrows, potions and bombs", r"<game folder>\SAVES", "game<number>.sav", [(SteamGame("Thief Gold"), "SAVES"), (SteamGame("Thief_Gold"), "SAVES")], ["game[0-9][0-9][0-9][0-9].sav", "quick.sav"], 1),
    game!("Thief II: The Metal Age", "Game screen: health, arrows, potions and bombs", r"<game folder>\SAVES", "game<number>.sav", [(SteamGame("Thief 2"), "SAVES"), (SteamGame("thief_2"), "SAVES")], ["game[0-9][0-9][0-9][0-9].sav", "quick.sav"], 1),
    game!("Thief Simulator", "Game screen: cash, level, experience, skill points, skills, what you know about each house and hard mode. Plain JSON", r"%USERPROFILE%\AppData\LocalLow\Noble Muffins\Thief Simulator\Profile_N", r"playerdata_*", [(LocalLow, r"Noble Muffins\Thief Simulator")], ["playerdata_*"], 2),
    game!("Thimbleweed Park", "Opens with every value the game keeps, by name: story flags, each character, the rooms and objects. Numbers can be changed", r"%APPDATA%\Terrible Toybox\Thimbleweed Park", r"Savegame<N>.save", [(AppData, r"Terrible Toybox\Thimbleweed Park")], ["Savegame*.save"], 1),
    game!("This Is the Police", "Game screen: money, salary, the staff limit, the standing with City Hall and the mafia, and every officer and detective", r"%USERPROFILE%\AppData\LocalLow\Weappy\This Is The Police", r"Save.xml", [(LocalLow, r"Weappy\This Is The Police")], ["Save.xml"], 1),
    game!("This Is the Police 2", "Game screen: money, tabs, debt and the skills of every officer", r"%USERPROFILE%\AppData\LocalLow\Weappy\This Is The Police 2", r"Save.xml", [(LocalLow, r"Weappy\This Is The Police 2")], ["Save.xml"], 1),
    game!("This War of Mine", "Game screen: each survivor's hunger, illness, wounds and tiredness, and how much of each item the shelter holds", r"Steam\userdata\<account>\282070\remote", "savedgames", [(SteamUser("282070"), "remote")], ["savedgames"], 1),
    game!("Thymesia", "Game screen: experience, healing potions, play time and a table of the carried items with their quantities", r"%LOCALAPPDATA%\Thymesia\Saved\SaveGames", r"PlayerSave<N>.sav (not the QuickSave and GameConfig files)", [(LocalAppData, r"Thymesia\Saved\SaveGames"), (LocalAppData, r"PlagueProject\Saved\SaveGames"), (LocalAppData, r"Team17\Thymesia\Saved\SaveGames")], ["PlayerSave*.sav"], 1),
    game!("Tidy Up Together", "Game screen: gold, shop upgrades and clothes unlocked", r"%LOCALAPPDATA%\TidyUpTogether\Saved\SaveGames", "Slot1.sav", [(LocalAppData, r"TidyUpTogether\Saved\SaveGames")], ["Slot?.sav"], 1),
    game!("Timberborn", "Game screen: science points and the length of the temperate seasons, droughts and badtides. The .timber zip is opened and packed again with the rest of it kept. Made for settlements saved in 2021; newer ones may not open", r"Documents\Timberborn\Saves\<settlement>", "<settlement>.timber (a zip)", [(Documents, r"Timberborn\Saves\*")], ["*.timber"], 1),
    game!("Timespinner", "Game screen: money, experience, upgrades, items and gear, and orbs, spells, rings, relics and familiars to add", r"%USERPROFILE%\Saved Games\Timespinner\Timespinner\AllPlayers", r"TSSave.sav", [(SavedGames, r"Timespinner\Timespinner\AllPlayers")], ["TSSave*.sav"], 1),
    game!("Tiny Tactics", "Game screen: the points, lives and challenges of every level", r"AppData\LocalLow\Tiny Forge Gaming\Tiny Tactics", "PlayerData.ttd", [(LocalLow, r"Tiny Forge Gaming\Tiny Tactics")], ["PlayerData.ttd"], 1),
    game!("Tiny Tina's Assault on Dragon Keep", "Game screen: level, experience, skill points, money, ammo, upgrades, weapon slots and the gear you carry, with gear codes to copy and add", r"Documents\My Games\Tiny Tina's Assault On Dragon Keep\WillowGame\SaveData\<account>", r"Save0001.sav", [(Documents, r"My Games\Tiny Tina's Assault On Dragon Keep\WillowGame\SaveData")], ["Save*.sav"], 2),
    game!("Tiny Tina's Wonderlands", WONDERLANDS, r"Documents\My Games\Tiny Tina's Wonderlands\Saved\SaveGames\<Steam or Epic id>", r"<n>.sav (one per character; profile.sav is the profile)", [(Documents, r"My Games\Tiny Tina's Wonderlands\Saved\SaveGames")], ["?.sav", "??.sav", "???.sav"], 2),
    game!("Titan Quest Anniversary Edition", "Game screen: level, experience, money, unspent points, the five attributes, skill levels, kills and deaths (stash files aren't read).", r"Documents\My Games\Titan Quest - Immortal Throne\SaveData\Main\_<name>", r"Player.chr", [(Documents, r"My Games\Titan Quest - Immortal Throne\SaveData\Main"), (Documents, r"My Games\Titan Quest - Immortal Throne\SaveData\User")], ["Player.chr"], 1),
    game!("Titan Quest II", "Game screens: level, level progress, attribute points and the gold and Embers of Night carried (_Data_Player.sav), and the skill points to spend (_Data_PlayerLocal.sav). Early Access saves; delete Saving.sav after saving", r"%LOCALAPPDATA%\TQ2\Saved\SaveGames", "<hero>_Data_Player.sav", [(LocalAppData, r"TQ2\Saved\SaveGames")], ["*_Data_Player.sav"], 1),
    game!("Titan Quest II (skills)", "Game screens: level, level progress, attribute points and the gold and Embers of Night carried (_Data_Player.sav), and the skill points to spend (_Data_PlayerLocal.sav). Early Access saves; delete Saving.sav after saving", r"%LOCALAPPDATA%\TQ2\Saved\SaveGames", "<hero>_Data_PlayerLocal.sav", [(LocalAppData, r"TQ2\Saved\SaveGames")], ["*_Data_PlayerLocal.sav"], 1),
    game!("Titanfall 2", "Game screen: the campaign missions you can pick and the campaign difficulty", r"Documents\Respawn\Titanfall2\profile", "profile.cfg", [(Documents, r"Respawn\Titanfall2\profile")], ["profile.cfg"], 1),
    game!("Tokyo Xanadu eX+", "Game screen: yen and items by name. You can add items you don't have", r"Documents\My Games\Aksys Games\Tokyo Xanadu eX+", "save<NNN>.dat", [(Documents, r"My Games\Aksys Games\Tokyo Xanadu eX+")], ["save*.dat"], 1),
    game!("Tokyo Xtreme Racer (2025)", "Game screen: CP (money) and its limit, BP, garage size, every car's model, engine, distance and tuning, and the race records", r"%LOCALAPPDATA%\TokyoXtremeRacer\Saved\SaveGames\<Steam id>", "UserData_00.sav", [(LocalAppData, r"TokyoXtremeRacer\Saved\SaveGames")], ["UserData_??.sav"], 2),
    game!("Tomb Raider (1996)", "Game screen: medipacks, weapons and ammo", r"<Steam library>\steamapps\common\Tomb Raider (I)\TOMBRAID", "savegame.<number>", [(SteamGame("Tomb Raider (I)"), "TOMBRAID"), (SteamGame("Tomb Raider (I)"), "")], ["savegame.*"], 2),
    game!("Tomb Raider (2013)", "Game screen: experience, skill points, salvage and ammo", r"Steam\userdata\<account>\203160\remote", "save<n>.dat, lastcamp.dat, lastauto.dat, profile.dat", [(SteamUser("203160"), "remote")], ["*.dat", "*.macdat"], 1),
    game!("Tomb Raider I-III Remastered", "Game screen: medipacks, flares, guns and ammo of every save of Tomb Raider I, II and III, with play time and kills", r"%APPDATA%\TRX\<Steam id>", "savegame.dat", [(AppData, "TRX")], ["savegame.dat"], 2),
    game!("Tomb Raider II", "Game screen: medipacks, flares, weapons and ammo", r"<Steam library>\steamapps\common\Tomb Raider (II)", "savegame.<number>", [(SteamGame("Tomb Raider (II)"), "")], ["savegame.*"], 2),
    game!("Tomb Raider II (PlayStation)", "Game screen: the levels you have reached, and the weapons, ammunition, medi packs, secrets and statistics of each one", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Tomb Raider III", "Game screen: medipacks, flares, weapons and ammo", r"<Steam library>\steamapps\common\TombRaider (III)", "savegame.<number>", [(SteamGame("TombRaider (III)"), "")], ["savegame.*"], 2),
    game!("Tomb Raider IV-VI Remastered", "Game screen: medipacks, flares, ammo and guns of every save of Tomb Raider IV and V, with play time, kills and secrets", r"%APPDATA%\TRX2\<Steam id>", "savegame.dat", [(AppData, "TRX2")], ["savegame.dat"], 2),
    game!("Tomb Raider: Chronicles", "Game screen: medipacks, flares, weapons and ammo", r"<Steam library>\steamapps\common\Tomb Raider (V) Chronicles", "savegame.<number>", [(SteamGame("Tomb Raider (V) Chronicles"), "")], ["savegame.*"], 2),
    game!("Tomb Raider: The Last Revelation", "Game screen: medipacks, flares, weapons and ammo", r"<Steam library>\steamapps\common\Tomb Raider (IV) The Last Revelation", "savegame.<number>", [(SteamGame("Tomb Raider (IV) The Last Revelation"), "")], ["savegame.*"], 2),
    game!("Tony Hawk's American Wasteland", "Game screen: cash", r"%LOCALAPPDATA%\Activision\Tony Hawk's American Wasteland\Save", "<save name>", [(LocalAppData, r"Activision\Tony Hawk's American Wasteland\Save")], ["*"], 1),
    game!("Tony Hawk's Pro Skater 1 + 2 (Switch)", "Game screen: skate shop money, career experience and every skater's stat points", SWITCH_FOLDER, "AlcatrazSaveSlot (title id 0100CC00102B4000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["AlcatrazSaveSlot"], 4),
    game!("Tony Hawk's Pro Skater 2", "Game screen: cash and skater stats", r"<game folder>", "THPS2 CAREER- <name>.SAV", [(ProgramFilesX86, r"Activision\THPS2")], ["THPS2 CAREER*.SAV"], 1),
    game!("Tony Hawk's Skateboarding (PlayStation)", "Game screen: every skater's tapes in each level, the medals of the three competitions, the high scores and the sound levels; the tape counts and the checksum are written again", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Tooth and Tail", "Game screen: which campaign missions are marked complete", r"%APPDATA%\ToothAndTail", r"SaveData.xml", [(AppData, r"ToothAndTail")], ["SaveData.xml"], 1),
    game!("Torchlight", "Game screen: level, experience, gold, difficulty, unspent points, the four stats, health, mana, and the potions and scrolls carried.", r"%APPDATA%\runic games\torchlight\save", "<n>.SVT", [(AppData, r"runic games\torchlight\save")], ["*.svt"], 1),
    game!("Torchlight II", "Game screen: level, experience, fame, gold, unspent points, the four stats, health, mana and item stacks; scrambled again with its checksum. Saves in the older 0x40 format aren't supported.", r"Documents\My Games\Runic Games\Torchlight 2\save\<Steam id> (modsave\<Steam id> with mods)", r"<NAME>_{<id>}.SVB", [(Documents, r"My Games\Runic Games\Torchlight 2\save"), (Documents, r"My Games\Runic Games\Torchlight 2\modsave")], ["*.svb"], 1),
    game!("Torchlight III", "Game screen: level, hit points, skill points from levels and difficulty, and the level and quantity of every carried item, consumable and pet item. The Unreal save holds the character as JSON text, which is opened and written back as that string", r"%LOCALAPPDATA%\Frontiers\Saved\SaveGames", "<id>-<n>-CharacterData.sav", [(LocalAppData, r"Frontiers\Saved\SaveGames")], ["*-CharacterData.sav"], 1),
    game!("Torment: Tides of Numenera", "Game screen: shins, and for you and every companion the tier, the XP left to spend and the health, might, speed and intellect pools, plus how many of each healing item and other supplies you carry", r"%USERPROFILE%\AppData\LocalLow\InXile Entertainment\Torment\Saves", "<save name>.ttn", [(LocalLow, r"InXile Entertainment\Torment\Saves")], ["*.ttn"], 1),
    game!("Tormented Souls", "Game screen: the items you carry, loaded ammo and run statistics", r"%USERPROFILE%\AppData\LocalLow\duale-abstractd\Tormented Souls Release\Saves", r"savefileA, savefileB, savefileC", [(LocalLow, r"duale-abstractd\Tormented Souls Release\Saves")], ["savefile?"], 1),
    game!("Tormented Souls 2", "Game screen: health, item counts, loaded ammo and statistics", r"%LOCALAPPDATA%\<game>\Saved\SaveGames", r"Slot<number>.sav", [(LocalAppData, r"TormentedSouls2\Saved\SaveGames"), (LocalAppData, r"Tormented*\Saved\SaveGames")], ["Slot*.sav", "Autosave.sav"], 1),
    game!("Total War Saga: Troy", TOTALWAR, r"%APPDATA%\The Creative Assembly\Troy\save_games", "<name>.save", [(AppData, r"The Creative Assembly\Troy\save_games")], ["*.save"], 1),
    game!("Total War: Attila", TOTALWAR, r"%APPDATA%\The Creative Assembly\Attila\save_games", r"<name>.save", [(AppData, r"The Creative Assembly\Attila\save_games")], ["*.save"], 1),
    game!("Total War: ROME II", "Game screen: every faction's treasury, yours first, with a button to fill it", r"%APPDATA%\The Creative Assembly\Rome2\save_games", r"<name>.save", [(AppData, r"The Creative Assembly\Rome2\save_games")], ["*.save"], 1),
    game!("Total War: SHOGUN 2", "Game screen: every faction's treasury, yours first, with a button to fill it", r"%APPDATA%\The Creative Assembly\Shogun2\save_games", r"<name>.save", [(AppData, r"The Creative Assembly\Shogun2\save_games")], ["*.save"], 1),
    game!("Total War: THREE KINGDOMS", "Game screen: every faction's treasury, yours first, with a button to fill it", r"%APPDATA%\The Creative Assembly\ThreeKingdoms\save_games", r"<name>.save", [(AppData, r"The Creative Assembly\ThreeKingdoms\save_games")], ["*.save"], 1),
    game!("Total War: Warhammer", TOTALWAR, r"%APPDATA%\The Creative Assembly\Warhammer\save_games", r"<name>.save", [(AppData, r"The Creative Assembly\Warhammer\save_games")], ["*.save"], 1),
    game!("Total War: Warhammer II", TOTALWAR, r"%APPDATA%\The Creative Assembly\Warhammer2\save_games", "<name>.save", [(AppData, r"The Creative Assembly\Warhammer2\save_games")], ["*.save"], 1),
    game!("Touhou Luna Nights", "Game screen: gold, level, experience, HP, MP, knife and clock upgrades, the seven gems, the abilities and keys, and the shop counters. The save's base64 lines are opened as one list of 1,000 values and written back the same way", r"%LOCALAPPDATA%\touhou_luna_nights", "game0.sav (game1.sav … one per slot)", [(LocalAppData, "touhou_luna_nights")], ["game?.sav"], 1),
    game!("Touhou Mystia's Izakaya", "Opens as JSON: money, level, experience, ingredients and drinks, every value by name", r"%USERPROFILE%\AppData\LocalLow\Epicomic\Touhou Mystia Izakaya\Memory\Save", r"*.memory (one per save)", [(LocalLow, r"Epicomic\Touhou Mystia Izakaya\Memory\Save")], ["*.memory"], 1),
    game!("TowerFall Ascension", "Game screen: the towers and archers you unlocked, the Quest and Dark World records and your totals", r"<install folder>", r"tf_saveData", [(SteamGame("TowerFall"), "")], ["tf_saveData"], 1),
    game!("Toy Shire", "Game screen: your T-Coins", r"AppData\LocalLow\BluespyStudios\Toy Shire", "SaveData.txt", [(LocalLow, r"BluespyStudios\Toy Shire")], ["SaveData.txt"], 2),
    game!("Trail Out", "Game screen: money, fans, the cars you own and your records", r"%LOCALAPPDATA%\TrailOut\Saved\SaveGames", "Save0.sav", [(LocalAppData, r"TrailOut\Saved\SaveGames")], ["Save?.sav"], 1),
    game!("Trails from Zero / Zero no Kiseki KAI", "Game screen: mira, DP, medals, sepith, difficulty, bonds, and the level, experience, HP, EP, CP and stats of the four in the party", r"%USERPROFILE%\Saved Games\FALCOM\Zero\data<nnnn> (KAI: its own Saved Games folder)", "savedata.dat (KAI: NNN_save.bin)", [(SavedGames, r"FALCOM\Zero\*")], ["savedata.dat", "*_save.bin"], 2),
    game!("Trails in the Sky 1st Chapter", "Game screen: mira, sepith, difficulty, each character's experience, HP, EP and CP, and every item by name. You can add items you don't have", r"%USERPROFILE%\Saved Games\Falcom\Trails in the Sky 1st Chapter\savedata\save<NNN>", "user.dat", [(SavedGames, r"Falcom\Trails in the Sky 1st Chapter\savedata\*")], ["user.dat"], 1),
    game!("Trails in the Sky 2nd Chapter", "Game screen: mira, medals, sepith, difficulty, each character's experience, HP, EP and CP, and every item by name. You can add items you don't have", r"%USERPROFILE%\Saved Games\Falcom\<2nd Chapter>\savedata\save<NNN>", "savedata", [(SavedGames, r"Falcom\*2nd Chapter\savedata\*")], ["savedata"], 1),
    game!("Trails to Azure / Ao no Kiseki KAI", "Game screen: mira, DP, medals, sepith, difficulty, bonds, each character's level, HP, EP, CP and stats, and the bag with every item by name. You can add items you don't have", r"%USERPROFILE%\Saved Games\FALCOM\Ao\data<nnnn> (KAI: its own Saved Games folder)", "savedata.dat (KAI: NNN_save.bin)", [(SavedGames, r"FALCOM\Ao\*")], ["savedata.dat", "*_save.bin"], 2),
    game!("Transistor", "Game screen: Memory (MEM) and the slots for passive and upgrade Functions", r"Documents\Saved Games\Transistor", r"Profile<N>.sav", [(Documents, r"Saved Games\Transistor"), (SteamUser("237930"), "remote")], ["Profile?.sav"], 1),
    game!("TransOcean: The Shipping Company", "Game screen: the company's money and reputation, and every ship's fuel and condition", r"Documents\TransOcean\Savegames", r"<name>.sav", [(Documents, r"TransOcean\Savegames")], ["*.sav"], 1),
    game!("Travellers Rest", "Game screen: money (in copper), your name and the tavern's, reputation, skill points, the calendar, the crafting room, tavern floor and cellar upgrades, and the inventory and action bar by item id with their stack sizes", r"%USERPROFILE%\AppData\LocalLow\Louqou\TravellersRest\GameSaves", "SaveFile-<day>-<month>-<year>-<time>.save", [(LocalLow, r"Louqou\TravellersRest\GameSaves")], ["*.save"], 1),
    game!("Travis Strikes Again: No More Heroes (Switch)", "Game screen: money, experience, level, Azteca stones and UE tokens", SWITCH_FOLDER, "MainSaveSlot (title id 010011600C946000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["MainSaveSlot"], 4),
    game!("Trepang2", "Game screen: armor, ammo, grenades and dual wielding", r"%LOCALAPPDATA%\CPPFPS\Saved\SaveGames", r"Unlocks.sav", [(LocalAppData, r"CPPFPS\Saved\SaveGames")], ["Unlocks.sav"], 1),
    game!("Trials of Mana", "Game screen: Lucre, every consumable, magic item, throwing item, class item and seed by name, including ones you don't have, and each party member's level and total experience", r"%LOCALAPPDATA%\Mana\Saved\SaveGames", "SDAT00.sav … SDAT11.sav (ADAT.sav and DAT.sav are the auto-save and settings)", [(LocalAppData, r"Mana\Saved\SaveGames"), (Documents, r"My Games\Trials of Mana\Steam\*\Saved\SaveGames"), (LocalAppData, r"Trials of Mana\Saved\SaveGames")], ["SDAT*.sav"], 1),
    game!("Triangle Strategy", "Game screen: money, the three convictions, the level and experience of everyone in your army, and every battle item, upgrade material, medal and accessory by name, including ones you don't have, with a Max crafting materials button", r"Documents\My Games\TRIANGLE_STRATEGY\Steam", "TRIANGLE_STRATEGY-SaveData_0.sav … SaveData_9.sav (AutoSaveData is the autosave)", [(Documents, r"My Games\TRIANGLE_STRATEGY\Steam")], ["TRIANGLE_STRATEGY-SaveData_*.sav", "TRIANGLE_STRATEGY-AutoSaveData.sav", "TRIANGLE_STRATEGY-ContinueSaveData.sav"], 4),
    game!("Trimps", "Game screen: food, wood, metal, science, gems and fragments, helium, radon, bones and nullifium, how many trimps work each job and each perk's level. Opens the text from Export in the game's settings (the LZString packing is undone and redone)", r"wherever you saved the export (Settings > Export)", r"the exported .txt save", [(Documents, "Trimps")], ["*.txt"], 1),
    game!("Tropico 3", "Game screen: the treasury, and the Swiss bank account once it holds money", r"%APPDATA%\Tropico 3\Saves", r"<save name>.sav", [(AppData, r"Tropico 3\Saves")], ["*.sav"], 1),
    game!("Tropico 4", "Game screen: the treasury and the Swiss bank account", r"%APPDATA%\Tropico 4\users", r"<name>.sav", [(AppData, r"Tropico 4\users")], ["*.sav"], 3),
    game!("Tropico 5", "Game screen: the dynasty's Swiss bank account, with the treasury, population and year shown", r"%APPDATA%\Tropico 5\<number>\Savegames", "<number>.dyn.sav", [(AppData, r"Tropico 5\*\Savegames"), (AppData, r"Tropico 5\*")], ["*.dyn.sav"], 1),
    game!("Tropico 6", "Game screen: the treasury, the Swiss bank account, raid points and research points", r"%LOCALAPPDATA%\Tropico6\Saved\SaveGames", "<save name>.t6sav", [(LocalAppData, r"Tropico6\Saved\SaveGames"), (LocalAppData, r"Tropico6 - Beta\Saved\SaveGames")], ["*.t6sav"], 2),
    game!("True Crime: New York City", "Game screen: the money you carry", r"%USERPROFILE%\Documents\TCNYC\Saved Games", "slot<number>", [(Documents, r"TCNYC\Saved Games")], ["slot*"], 1),
    game!("Tunche", "Game screen: shards, charges and food, and every hero's coins, experience, health, mana and potions, once for the camp and once for the run", r"%USERPROFILE%\AppData\LocalLow\Leap Game Studios\Tunche\Tunche_SaveSlot_<n>", "Tunche_savefile.tnch", [(LocalLow, r"Leap Game Studios\Tunche*\Tunche_SaveSlot_*")], ["Tunche_savefile.tnch"], 1),
    game!("TUNIC", "Game screen: money, flasks, berries, bombs, keys and offerings, every weapon and tool, the cards and how many you can wear, upgrade levels, hero relics, golden trophies and the pages of the manual", r"%USERPROFILE%\AppData\LocalLow\Andrew Shouldice\Secret Legend\SAVES", "<name>.tunic", [(LocalLow, r"Andrew Shouldice\Secret Legend\SAVES")], ["*.tunic"], 1),
    game!("Tunnet", "Game screen: your credits", r"%APPDATA%\tunnet", "<slot>.json", [(AppData, "tunnet")], ["*.json"], 1),
    game!("Turnip Boy Commits Tax Evasion (Switch)", "Game screen: hearts and dungeon keys", SWITCH_FOLDER, "save.tnp (title id 01008DF012A7A000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["save.tnp"], 4),
    game!("Turok: Dinosaur Hunter", "Game screen: lives, life force, ammunition and weapons", "<game folder>", "save_<number>.sav", [(SteamGame("Turok"), "")], ["*turok*save_*.sav"], 2),
    game!("Twine games (SugarCube)", "Game screen: the story's variables as they are at the moment you saved (numbers, on/off flags, texts and lists), with money and the like up front and a filter. Works on saves exported to disk from the game's own menu", "Downloads", "<game>-<date>.save, exported from the game's Saves menu", [(UserProfile, "Downloads")], ["*-20*-*.save"], 1),
    game!("Twisted Tower", "Game screen: coins, snacks, grenades, health and ammo", r"AppData\LocalLow\<developer>\Twisted Tower", "Slot1.Bundle.save", [(LocalLow, r"*\Twisted Tower")], ["*.Bundle.save"], 2),
    game!("Two Point Campus", "Game screen: money, loans, salaries, and the energy and happiness of everyone on campus", r"%USERPROFILE%\AppData\LocalLow\Two Point Studios\Two Point Campus\Cloud\<id>\Saves", "<number>.sav, career.csav", [(LocalLow, r"Two Point Studios\Two Point Campus\Cloud\*\Saves*")], ["*.sav", "career.csav"], 3),
    game!("Two Point Hospital", "Game screen: money, loans, and every staff member's rank, experience, salary, energy and happiness", r"%USERPROFILE%\AppData\LocalLow\Two Point Studios\Two Point Hospital\Cloud\<id>\Saves", "<number>.sav, career.csav", [(LocalLow, r"Two Point Studios\Two Point Hospital\Cloud\*\Saves*")], ["*.sav", "career.csav"], 3),
    game!("Tyranny", "Game screen: money, camping supplies and each character's experience, attribute and talent points, attributes and skills. The save's zip is repacked; the rest of its data is kept", r"Saved Games\Tyranny", "<id>.savegame", [(SavedGames, "Tyranny")], ["*.savegame"], 1),
    game!("TyranoScript and TyranoBuilder games", "Game screen: the story's variables in every save slot (numbers, on/off flags, texts and lists), and the variables all slots share, with a button for the gallery and the endings", r"the game's own folder", "<game>_tyrano_data.sav, <game>_sf.sav, <game>_tyrano_quick_save.sav", [(SteamGame(""), "*")], ["*_tyrano_data.sav", "*_sf.sav", "*_tyrano_quick_save.sav"], 1),
    game!("Tyrian", "Game screen: cash, weapon power and difficulty of every save", "<game folder>", "TYRIAN.SAV", [(SteamGame("Tyrian 2000"), "")], ["tyrian.sav"], 1),
    game!("UFO: Aftermath", "Game screen: stats and experience of every soldier, and the items in storage", r"<install folder>\Profiles\<profile>\Saves", r"<save name>.vfs", [(SteamGame("UFO Aftermath"), "Profiles")], ["*.vfs"], 3),
    game!("UFO: Aftershock", "Game screen: resources, the items in storage and the experience of every soldier", r"<install folder>\Profiles\<profile>\Saves", r"<save name>.vfs", [(SteamGame("UFO Aftershock"), "Profiles")], ["*.vfs"], 3),
    game!("UFO: Extraterrestrials", "Game screen: money, staff, soldiers' attributes and the stores of each base", r"Steam\steamapps\common\UFO Extraterrestrials Gold\data\saves\<slot>", r"game.sav", [(SteamGame("UFO Extraterrestrials Gold"), r"data\saves")], ["game.sav"], 2),
    game!("Ultima I: The First Age of Darkness", "Game screen: hit points, coin, experience, food, attributes, gems, weapons, armor and spells", r"<install folder> (GOG: GOG Games\Ultima 1)", "PLAYER1.U1 to PLAYER4.U1", [(ProgramFilesX86, r"GOG Galaxy\Games\Ultima 1"), (ProgramFilesX86, r"GOG Galaxy\Games\Ultima I")], ["PLAYER?.U1"], 2),
    game!("Ultima II: The Revenge of the Enchantress", "Game screen: hit points, gold, experience, food, attributes, torches, keys, tools, weapons, armor, spells and items", r"<install folder> (GOG: GOG Games\Ultima 2)", "PLAYER", [(ProgramFilesX86, r"GOG Galaxy\Games\Ultima 2"), (ProgramFilesX86, r"GOG Galaxy\Games\Ultima II")], ["PLAYER"], 2),
    game!("Ultima III: Exodus", "Game screen: hit points, experience, attributes, gold, food, gems, keys, powders, weapons and armor of every character", r"<install folder> (GOG: GOG Games\Ultima 3)", "ROSTER.ULT, PARTY.ULT", [(ProgramFilesX86, r"GOG Galaxy\Games\Ultima 3"), (ProgramFilesX86, r"GOG Galaxy\Games\Ultima III")], ["ROSTER.ULT", "PARTY.ULT"], 2),
    game!("Ultima IV: Quest of the Avatar", "Game screen: gold, food, virtues, runes, stones, quest items, reagents, spells, weapons, armor and your companions, from the PC version and ScummVM", r"<install folder> (GOG: GOG Games\Ultima 4); ScummVM: %APPDATA%\ScummVM\Saved games", "PARTY.SAV, ultima4.000 and up", [(ProgramFilesX86, r"GOG Galaxy\Games\Ultima 4"), (ProgramFilesX86, r"GOG Galaxy\Games\Ultima IV"), (AppData, r"ScummVM\Saved games")], ["PARTY.SAV", "ultima4*.0??"], 2),
    game!("Ultima VIII: Pagan", "Game screen: hit points, mana, strength, dexterity and intelligence", r"<install folder>\SAVEGAME (GOG: GOG Games\Ultima 8\SAVEGAME)", "U8SAVE.<number>", [(ProgramFilesX86, r"GOG Galaxy\Games\Ultima 8")], ["U8SAVE.*"], 3),
    game!("Ultimate Custom Night", "Game screen: high score and best time", r"%APPDATA%\MMFApplications", r"cn", [(AppData, "MMFApplications")], ["cn"], 1),
    game!("Ultimate Fishing Simulator", "Game screen: money, level, experience, score and skill points", r"%USERPROFILE%\AppData\LocalLow\PlayWay\UltimateFishing", r"PROFILE_0", [(LocalLow, r"PlayWay\UltimateFishing")], ["PROFILE_?"], 1),
    game!("ULTRAKILL", "Game screen: points (P) and every weapon variant and arm you own (generalprogress.bepis); level ranks and secrets in the level files", r"<install folder>\Saves\Slot<n> (Steam: Steam\steamapps\common\ULTRAKILL\Saves)", "generalprogress.bepis, lvl<N>progress.bepis", [(SteamGame("ULTRAKILL"), "Saves")], ["generalprogress.bepis"], 2),
    game!("Unbox the Room", "Game screen: levels completed, last level and plush toys", r"<Steam folder>\steamapps\common\Unbox the Room", r"progressdata.json", [(SteamGame("Unbox the Room"), "")], ["progressdata.json"], 3),
    game!("Underrail", "Game screen: experience, level and the unspent attribute, skill, feat and specialization points of the character in global.dat. The 24-byte header and gzip layer are kept and packed again; the .NET data is edited in place", r"Documents\My Games\Underrail\Saves\<profile>\<save>", "global.dat (and info.dat)", [(Documents, r"My Games\Underrail\Saves")], ["global.dat", "info.dat"], 3),
    game!("Undertale", "Game screen: stats, gold, EXP, items, phone and equipment (by name), and the route record (kills per area, Genocide and Pacifist flags, boss outcomes); every line of the file can be edited.", r"%LOCALAPPDATA%\UNDERTALE", r"file0 (file9 is a copy; undertale.ini is the load menu)", [(LocalAppData, "UNDERTALE")], ["file0", "file9", "file8"], 1),
    game!("Undertale Yellow", "Game screen: LV, EXP, gold, HP and the other stats, equipment, the eight item slots, the Dimensional Box, the route, kills left in each area and play time", r"%LOCALAPPDATA%\UNDERTALE_YELLOW", r"save.sav (the other files are save02 and tempsave)", [(LocalAppData, "UNDERTALE_YELLOW")], ["*.sav"], 1),
    game!("Unity games (PlayerPrefs)", "Every PlayerPref by name (coins, unlocks, settings): ints, decimals and text, written back with their types. On Windows they're read from the registry and imported back on save; close the game first", r"Windows: the registry (HKCU\Software\<company>\<game>); Linux: ~/.config/unity3d/<company>/<game>; macOS: ~/Library/Preferences", r"<company> - <game>.reg (exported for you), prefs, unity.<company>.<game>.plist", [(UnityPrefs, "")], ["*.reg", "prefs", "unity.*.plist"], 3),
    game!("Unreal Gold", "Game screen: health, ammo and items", r"<Steam library>\steamapps\common\Unreal Gold\Save", "Save<number>.usa", [(SteamGame("Unreal Gold"), r"Save")], ["*.usa"], 1),
    game!("Unreal II: The Awakening", "Game screen: health, shield and ammo", r"<Steam library>\steamapps\common\Unreal II The Awakening\Save", "Save<number>.usa", [(SteamGame("Unreal II The Awakening"), r"Save")], ["*.usa"], 1),
    game!("Unreal Tournament 2003", "Game screen: career stats", r"<Steam library>\steamapps\common\Unreal Tournament 2003\Saves", "<profile>.uvx", [(SteamGame("Unreal Tournament 2003"), r"Saves")], ["*.uvx"], 1),
    game!("Unreal Tournament 2004", "Game screen: credits and career stats", r"<Steam library>\steamapps\common\Unreal Tournament 2004\Saves", "SP_<profile>.uvx", [(SteamGame("Unreal Tournament 2004"), r"Saves")], ["SP_*.uvx"], 1),
    game!("Unruly Heroes", "Game screen: coins, the air dash and your rank on every level", r"%USERPROFILE%\AppData\LocalLow\MAGIC DESIGN STUDIOS\UnrulyHeroes", "Normal_save_game_0.gd", [(LocalLow, r"MAGIC DESIGN STUDIOS\UnrulyHeroes")], ["*_save_game_*.gd"], 1),
    game!("Until We Die", "Game screen: wagon level, victories and the notes found", r"%USERPROFILE%\AppData\LocalLow\Pixeye Games\Until We Die", "GameGlobals.Sav", [(LocalLow, r"Pixeye Games\Until We Die")], ["GameGlobals.Sav"], 1),
    game!("Untitled Goose Game", "Game screen: every task on the to-do list and the gates that are open", r"%USERPROFILE%\AppData\LocalLow\House House\Untitled Goose Game", "savegame0.save", [(LocalLow, r"House House\Untitled Goose Game")], ["savegame*.save"], 1),
    game!("Urban Trial Playground (Switch)", "Game screen: the money for bikes, parts and outfits", SWITCH_FOLDER, "PlayerProgress (title id 01001B10068EC000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["PlayerProgress"], 4),
    game!("Vagrant Story (PlayStation)", "Game screen: Ashley's HP, MP and stats, the points and values of every blade, piece of armor and gem against enemy types and affinities, the items, and the kills with each kind of weapon", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Valheim (characters)", VALHEIM, r"%USERPROFILE%\AppData\LocalLow\IronGate\Valheim\characters_local (older or Steam Cloud: characters)", "<name>.fch", [(LocalLow, r"IronGate\Valheim\characters_local"), (LocalLow, r"IronGate\Valheim\characters"), (SteamUser("892970"), r"remote\characters")], ["*.fch"], 1),
    game!("Valor Mortis", "Game screen: your experience points, and the count of consumables and upgrade materials you carry or keep in the stash", r"%LOCALAPPDATA%\ValorMortis\Saved\SaveGames", "Autosave<number>.sav", [(LocalAppData, r"ValorMortis\Saved\SaveGames")], ["Autosave*.sav"], 2),
    game!("Vampire Survivors", "Game screen: coins, power-up ranks, golden eggs, and every character, stage, weapon, Arcana and relic by name.", r"Steam\userdata\<account>\1794680\remote (older builds: %APPDATA%\Vampire_Survivors\saves)", r"SaveData (older builds: SaveData.sav)", [(SteamUser("1794680"), "remote"), (AppData, r"Vampire_Survivors\saves"), (AppData, "Vampire_Survivors_Data")], ["SaveData", "SaveData.sav"], 1),
    game!("Vampire: The Masquerade - Bloodlines", "Game screen: money, experience to spend, humanity, and every attribute, ability and discipline (base and current copies written together); the save's map file is packed again", r"<Steam library>\steamapps\common\Vampire The Masquerade - Bloodlines\Vampire\SAVE", "Vampire-NNN.sav (NNN is the slot)", [(SteamGame("Vampire The Masquerade - Bloodlines"), r"Vampire\SAVE"), (SteamGame("Vampire The Masquerade - Bloodlines"), r"Unofficial_Patch\save")], ["Vampire-*.sav"], 1),
    game!("Vampire: The Masquerade - Bloodlines 2", "Game screen: ability points, experience, resonance, elixirs and relationships", r"%LOCALAPPDATA%\Bloodlines2\Steam\Saved\SaveGames", r"<N>\<long name>.sav", [(LocalAppData, r"Bloodlines2")], ["*.sav"], 5),
    game!("Vampire: The Masquerade - Redemption", "Game screen: money, experience, health, blood, humanity, strength, dexterity and stamina", r"<game folder>\SaveGames\SP0", "!main.nsg", [(SteamGame("Vampire The Masquerade - Redemption"), "SaveGames")], ["!main.nsg"], 1),
    game!("Vampyr", "Game screen: shillings, XP to spend, health, blood, deaths, and the count of every serum, kind of ammunition and crafting material you have carried", r"%LOCALAPPDATA%\AVGame\Saved\SaveGames", "GameSave_Slot<n>.sav", [(LocalAppData, r"AVGame\Saved\SaveGames")], ["GameSave_Slot*.sav"], 1),
    game!("Vengeful Guardian: Moonrider", "Game screen: best scores and armor colors of the first save slot", r"steamapps\common\Vengeful Guardian Moonrider", "SAVEDATA_1909160031.PIK", [(SteamGame("Vengeful Guardian Moonrider"), r"")], ["SAVEDATA_*.PIK"], 1),
    game!("Victoria 3", PDX_VIC3, r"Documents\Paradox Interactive\Victoria 3\save games", "*.v3", [(Documents, r"Paradox Interactive\Victoria 3\save games")], ["*.v3"], 1),
    game!("Viking: Battle for Asgard", "Game screen: gold", r"Documents\My Games\Viking\Saved Games", "Autosave", [(Documents, r"My Games\Viking\Saved Games")], ["Autosave"], 2),
    game!("Vikings: Wolves of Midgard", "Game screen: gold, iron, steel, blood, jotunjarn, the ores and bloodstone, level, skill points, difficulty, village buildings and trophies", r"%USERPROFILE%\AppData\LocalLow\Games Farm s_r_o_\Vikings_ Wolves of Midgard\saves", r"game_r<N>_s<N>_c<N>.sav", [(LocalLow, r"Games Farm s_r_o_\Vikings_ Wolves of Midgard\saves")], ["game_*.sav"], 1),
    game!("Vintage Story", "Game screen: the first player's health and food, and the size of every stack in the hotbar and the backpack with its bags (named from the world's own item list). Has a Max crafting materials button", r"%APPDATA%\VintagestoryData\Saves", r"<world>.vcdbs", [(AppData, r"VintagestoryData\Saves")], ["*.vcdbs"], 1),
    game!("Virtual City", "Game screen: the money of each city", r"%APPDATA%\Virtual City", "ProfileInfo_<number>.nut", [(AppData, "Virtual City")], ["ProfileInfo_*.nut"], 1),
    game!("Voices of the Void", "Game screen: points, food, sleep, suit battery, the moon phase and the base upgrade levels of each save, and the lifetime statistics in data.sav", r"%LOCALAPPDATA%\VotV\Saved\SaveGames", "s_<name>.sav (one per save) and data.sav (statistics)", [(LocalAppData, r"VotV\Saved\SaveGames")], ["s_*.sav", "data.sav"], 1),
    game!("Void Bastards", "Game screen: health, ammunition, fuel, food, materials and every part on board", r"%USERPROFILE%\AppData\LocalLow\BlueManchu\VoidBastards\Standalone", r"VB.xml", [(LocalLow, r"BlueManchu\VoidBastards\Standalone")], ["VB.xml"], 1),
    game!("VOID/BREAKER", "Game screen: Void coins, Voidium, Decryptors, health, ammo and every permanent upgrade", r"%LOCALAPPDATA%\<game>\Saved\SaveGames", r"LimaSaveGame.sav", [(LocalAppData, r"*\Saved\SaveGames")], ["LimaSaveGame.sav"], 1),
    game!("Voidtrain", "Game screen: research points, ammo and the items in the backpack", r"%LOCALAPPDATA%\VoidTrain\Saved\SaveGames", r"world.sav (in a SaveSlot or Autosave folder)", [(LocalAppData, r"VoidTrain\Saved\SaveGames\SteamCloud\*\Game\*")], ["world.sav"], 1),
    game!("Volcanoids", "Game screen: the world's difficulty settings and the first player's health and inventory", r"%USERPROFILE%\AppData\LocalLow\Volcanoid\Volcanoids\Saves", r"<name>.sav", [(LocalLow, r"Volcanoid\Volcanoids\Saves")], ["*.sav"], 2),
    game!("VVVVVV", "Game screen: trinkets, deaths, flips and play time of the saved game", r"%USERPROFILE%\Documents\VVVVVV\saves", "tsave.vvv", [(Documents, r"VVVVVV\saves")], ["tsave.vvv", "qsave.vvv"], 1),
    game!("Wall World", "Game screen: dust and keys", r"Documents\Alawar\WallWorld\Saves", r"0SGP.save", [(Documents, r"Alawar\WallWorld\Saves")], ["*SGP.save"], 1),
    game!("Wandering Sword", "Game screen: your money, with the map, mount, play time and difficulty shown; the save's zlib wrapping is removed and put back", r"%LOCALAPPDATA%\JH\Saved\SaveGames (the game's Unreal project is called JH)", "<number>.sav", [(LocalAppData, r"JH\Saved\SaveGames")], ["*.sav"], 2),
    game!("Wanted: Dead", "Game screen: skill points of the first save slot", r"%LOCALAPPDATA%\WDGame\Saved\SaveGames", "SaveData.sav", [(LocalAppData, r"WDGame\Saved\SaveGames")], ["SaveData.sav"], 2),
    game!("Warcraft II: Battle.net Edition", "Game screen: gold, lumber and oil of every player", r"<install folder>\Save", r"<save name>.sav", [(SteamGame("Warcraft II BNE"), "Save")], ["*.sav"], 1),
    game!("Warcraft II: Tides of Darkness", "Game screen: gold, lumber and oil", r"C:\WAR2", "<name>.SAV", [(ProgramFilesX86, r"Warcraft II")], ["*.SAV"], 1),
    game!("Warcraft: Orcs & Humans", "Game screen: gold and lumber", "<game folder>", "SAVE<number>.SAV", [(ProgramFilesX86, r"GOG Galaxy\Games\Warcraft Orcs and Humans")], ["*warcraft*save*.sav"], 1),
    game!("Warhammer 40,000: Dawn of War II", "Game screen: the experience and the four traits (stamina, strength, ranged and will) of the Force Commander and every squad", r"Documents\My Games\Dawn of War 2\Saved Games", r"<name>.sav", [(Documents, r"My Games\Dawn of War 2\Saved Games")], ["*.sav"], 1),
    game!("Warhammer 40,000: Dawn of War II - Chaos Rising", "Game screen: the experience and the four traits (stamina, strength, ranged and will) of the Force Commander and every squad, and their corruption", r"Documents\My Games\Dawn of War 2\Saved Games", r"<name>.sav", [(Documents, r"My Games\Dawn of War 2\Saved Games")], ["*.sav"], 1),
    game!("Warhammer 40,000: Deathwatch - Enhanced Edition", "Game screen: requisition, unopened packs, and the level and experience of each marine", r"%LOCALAPPDATA%\DeathwatchGame\Saved\SaveGames", "dw_metagame.save", [(LocalAppData, r"DeathwatchGame\Saved\SaveGames")], ["dw_metagame.save"], 1),
    game!("Warhammer 40,000: Mechanicus", "Game screen: Blackstone, the Ark's bonus points and slots, and each Techpriest's level, XP, skill points, slot points and augment capacity. Values are patched in place and the checksum in SaveState.sav is written again", r"%USERPROFILE%\AppData\LocalLow\BulwarkStudios\Mechanicus\Saves\<slot>", "Meta.sav (with SaveState.sav beside it)", [(LocalLow, r"BulwarkStudios\Mechanicus\Saves\*")], ["Meta.sav"], 1),
    game!("Warhammer 40,000: Rogue Trader", "Game screen: scrap, Profit Factor, reputation, colony resources, the characteristics and skills of the party, medikits, grenades and drugs, and the lowest difficulty played", r"%USERPROFILE%\AppData\LocalLow\Owlcat Games\Warhammer 40000 Rogue Trader\Saved Games", r"Manual_*.zks, Auto_*.zks, Quick_*.zks", [(LocalLow, r"Owlcat Games\Warhammer 40000 Rogue Trader\Saved Games")], ["*.zks"], 1),
    game!("Warhammer 40,000: Shootas, Blood & Teef", "Game screen: teef, unlocked campaign levels and the kill counters", r"%USERPROFILE%\AppData\LocalLow\Rogueside\Shootas, Blood & Teef", r"savedData.sav", [(LocalLow, r"Rogueside\Shootas, Blood & Teef")], ["savedData.sav"], 2),
    game!("Warhammer Survivors", "Game screen: your coins", r"(open the file with the file browser)", "SaveData", [(AppData, "Warhammer_Survivors")], ["SaveData"], 1),
    game!("Wario Land 3 (Game Boy Color, emulator saves)", "Game screen: coins, power-ups, all 100 treasures and the musical coins", GB_FOLDER, r"<ROM name>.sav", [(Documents, "SameBoy"), (Documents, "ROMs")], ["*Wario Land 3*.sav"], 3),
    game!("Wario Land 4 (GBA, emulator saves)", "Game screen: money, medals, minigame scores, difficulty, and the jewel pieces, CDs and Keyzers of both slots", GBA_FOLDER, r"<ROM name>.sav", [(Documents, "mGBA"), (AppData, "visualboyadvance-m"), (Documents, "ROMs")], ["*Wario Land*.sav"], 3),
    game!("Wario Land II (Game Boy and Game Boy Color, emulator saves)", "Game screen: stage coins, opened and cleared levels, treasures and picture panels", GB_FOLDER, r"<ROM name>.sav", [(Documents, "SameBoy"), (Documents, "ROMs")], ["*Wario Land*.sav"], 3),
    game!("Wario Land: Super Mario Land 3 (Game Boy, emulator saves)", "Game screen: lives, hearts, hats, courses and treasures of all three slots", GB_FOLDER, r"<ROM name>.sav", [(Documents, "SameBoy"), (Documents, "ROMs")], ["*Wario Land*.sav", "*Super Mario Land 3*.sav"], 3),
    game!("Warm Snow", "Game screen: memento souls, red souls, souls, upgrade levels, health and difficulty", r"%USERPROFILE%\AppData\LocalLow\Gamesyo\Warm Snow\save", r"save_0, save_1, save_2", [(LocalLow, r"Gamesyo\Warm Snow\save")], ["save_*"], 1),
    game!("Warrior Kings", "Game screen: food, wood and gold of every player on the map", r"<install folder>\saved", r"<save name>.sav", [(SteamGame("Warrior Kings"), "saved")], ["*.sav"], 1),
    game!("Warriors All-Stars", "Game screen: the gold and the materials you own in each of the nine campaign slots; all encrypted blocks and their seeds are rewritten", r"Documents\KoeiTecmo\WARRIORS ALL-STARS\Savedata", "SAVEDATA.BIN", [(Documents, r"KoeiTecmo\WARRIORS ALL-STARS\Savedata")], ["SAVEDATA.BIN"], 1),
    game!("Warriors Orochi", "Game screen (the original 2008 release): the shared Growth Points and each officer's Life, Musou, Attack, Defense and Speed; the checksum is rewritten", r"Documents\KOEI\Warriors OROCHI\Savedata", "save.dat", [(Documents, r"KOEI\Warriors OROCHI\Savedata")], ["save.dat"], 1),
    game!("Warriors Orochi 3 Ultimate Definitive Edition", "Game screen: Growth Points, Gems, each officer's health, Musou, attack, defense and speed, and the weapon attribute orbs and crafting materials you own", r"Documents\KoeiTecmo\WARRIORS OROCHI 3 Ultimate\SAVEDATA", "SAVEDATA.BIN", [(Documents, r"KoeiTecmo\WARRIORS OROCHI 3 Ultimate\SAVEDATA")], ["SAVEDATA.BIN"], 1),
    game!("Warriors Orochi 4", "Game screen (original and Ultimate): Gems, Crystals, Growth Points, Skill Orbs (lower only), the weapon-element stacks you own with a Max crafting materials button, and each progressed officer's skill points; both AES blocks and their seeds are handled", r"Documents\KoeiTecmo\WARRIORS OROCHI 4\Savedata", "SAVEDATA.BIN (original), SAVEDATAU.BIN (Ultimate)", [(Documents, r"KoeiTecmo\WARRIORS OROCHI 4\Savedata")], ["SAVEDATA.BIN", "SAVEDATAU.BIN"], 1),
    game!("Warriors Orochi Z", "Game screen: growth points, every officer's level, experience and stats, and the attack bonus of every weapon", r"Documents\KOEI\Warriors OROCHI Z\Savedata", r"save.dat", [(Documents, r"KOEI\Warriors OROCHI Z\Savedata")], ["save.dat"], 1),
    game!("Wartales", "Game screen: krowns, influence, happiness, valour points, companions, professions, paths, gear and items", r"<install folder>\save", "save<N>.dat", [(SteamGame("Wartales"), "save")], ["save*.dat"], 1),
    game!("Wasteland 2", "Game screen: each ranger's level, experience, health, points, attributes, skill levels and item counts, for the Director's Cut and the original release. Open <save name>.xml", r"Documents\My Games\Wasteland2DC\Save Games\<save name> (Wasteland2 for the original release)", "<save name>.xml (the .bin beside it is not edited)", [(Documents, r"My Games\Wasteland2DC\Save Games\*"), (Documents, r"My Games\Wasteland2\Save Games\*")], ["*.xml"], 2),
    game!("Wasteland 3", WASTELAND3, r"Documents\My Games\Wasteland3\Save Games", r"<save name>.xml (packed, despite the name)", [(Documents, r"My Games\Wasteland3\Save Games")], ["*.xml"], 3),
    game!("Watch Dogs", "Game screen: money, unspent skill points and experience, changed in place in the save's object tree", r"<Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\274 (or 541)", "1.save, 2.save …", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\274"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\541")], ["*.save"], 1),
    game!("Watch Dogs 2", "Game screen: money, followers and research points (while some are unspent), and the lifetime totals, changed in place in the save's object tree", r"<Program Files (x86)>\Ubisoft\Ubisoft Game Launcher\savegames\<user>\2688 (or 3619)", "1.save, 2.save …", [(ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\2688"), (ProgramFilesX86, r"Ubisoft\Ubisoft Game Launcher\savegames\*\3619")], ["*.save"], 1),
    game!("Way of the Samurai 4", "Game screen: money, samurai points, health and vitality, items, and every weapon's attack, durability and quality", r"Documents\My Games\Ghostlight Ltd\Way of the Samurai 4", r"S4-DATA_<NN>", [(Documents, r"My Games\Ghostlight Ltd\Way of the Samurai 4")], ["S4-DATA_*"], 1),
    game!("We Happy Few", "Game screen: the amount and condition of everything you carry or keep in the stash, and the skills you have learned", r"Documents\We Happy Few\SaveGames\Slot<n>", "AutoSave.sav", [(Documents, r"We Happy Few\SaveGames\*")], ["AutoSave.sav"], 2),
    game!("WEBFISHING", "Game screen: money, level, bait, rod upgrades, the camp loan, quests and the fishing journal", r"%APPDATA%\Godot\app_userdata\webfishing_2_newver", r"webfishing_save_slot_0.sav", [(AppData, r"Godot\app_userdata\webfishing_2_newver")], ["webfishing_save_slot_*.sav"], 1),
    game!("Wednesdays", "Game screen: the money for the park", r"%USERPROFILE%\AppData\LocalLow\The Pixel Hunt\Wednesdays", "gamedata.json", [(LocalLow, r"The Pixel Hunt\Wednesdays")], ["gamedata.json"], 1),
    game!("Weird West", "Game screen: money, relics, ammo and supplies", r"%LOCALAPPDATA%\Nova\Saved\SaveGames", "WeirdWest*.sav", [(LocalAppData, r"Nova\Saved\SaveGames")], ["WeirdWest*.sav"], 1),
    game!("West of Loathing", "Game screen: meat (money), experience to spend, the class and resistances, the stats, skills and perks by name, and the inventory with quantities", r"%USERPROFILE%\AppData\LocalLow\Asymmetric Software\West of Loathing", "save-<name>-<number>.json", [(LocalLow, r"Asymmetric Software\West of Loathing")], ["save-*.json"], 1),
    game!("while True: learn()", "Game screen: money, the week and day, and the startup's servers, views and action points", r"Steam\userdata\<account>\619150\remote", r"WTL_saves_game_idPLAYER0", [(SteamUser("619150"), "remote")], ["WTL_saves_game_idPLAYER?"], 1),
    game!("Who Wants to Be a Millionaire? (Switch)", "Game screen: neurons, right answers and your best online score", SWITCH_FOLDER, "save (title id 010027F0128EA000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["save"], 4),
    game!("Wild Arms (PlayStation)", "Game screen: gella, and the level, experience, HP, MP and stats of Rudy, Jack and Cecilia", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Wild Arms 2 (PlayStation)", "Game screen: gella, the level, experience, HP, stats and equipment of every character, and the items", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Wild West Supermarket Simulator", "Game screen: the money of your store", r"AppData\LocalLow\<developer>\Wild West Supermarket Simulator", "save_1.dat", [(LocalLow, r"*\Wild West Supermarket Simulator")], ["save_*.dat"], 2),
    game!("Wildcat Gun Machine", "Game screen: money, lives, health, armor, ammo, speed and unlocked dash, grenades and special weapons", r"%USERPROFILE%\AppData\LocalLow\<developer>\Wildcat Gun Machine", r"save<number>.es3", [(LocalLow, r"*\Wildcat Gun Machine")], ["save?.es3"], 1),
    game!("Wind Fantasy 3", "Game screen: money, items and gems, and each character's level, experience, job level and attributes", r"<install folder>\Save", r"UnfixedData_Game.DATA, UnfixedData_TeamOur.DATA and UnfixedData_WarehouseTool.DATA", [(SteamGame("Wind Fantasy 3"), r"Save")], ["UnfixedData_Game.DATA", "UnfixedData_TeamOur.DATA", "UnfixedData_WarehouseTool.DATA"], 2),
    game!("Windbound", "Game screen: sea shards", r"%USERPROFILE%\AppData\LocalLow\5 Lives Studios\Windbound\Saves", r"Profile.json", [(LocalLow, r"5 Lives Studios\Windbound\Saves")], ["Profile.json"], 1),
    game!("Winter Burrow", "Game screen: skill points, money, friendships and the items in the backpack and chests", r"%USERPROFILE%\AppData\LocalLow\Pine Creek Games\Winter Burrow", r"Profile_1.survival", [(LocalLow, r"Pine Creek Games\Winter Burrow")], ["*.survival"], 1),
    game!("Wizard of Legend", "Game screen: chaos gems, play time, the outfits, and every arcana, signature and relic to unlock", r"%USERPROFILE%\AppData\LocalLow\Contingent99\Wizard of Legend", r"GameData.gd", [(LocalLow, r"Contingent99\Wizard of Legend")], ["GameData.gd"], 1),
    game!("Wizardry 8", "Game screen: gold, and every character's experience, attributes, skills and known spells, with the party's items", r"<Steam library>\steamapps\common\Wizardry8\Saves", "*.SAV", [(SteamGame("Wizardry8"), "Saves"), (SteamGame("Wizardry 8"), "Saves")], ["*.sav"], 1),
    game!("Wizardry: Bane of the Cosmic Forge", "Game screen: gold, experience, attributes and spell points", r"<game folder>", "SAVEGAME.DBS", [(SteamGame("Wizardry6"), ""), (ProgramFilesX86, r"GOG Galaxy\Games\Wizardry 6")], ["*savegame.dbs"], 1),
    game!("Wobbly Life", "Game screen: money for each player of the save", r"%USERPROFILE%\AppData\LocalLow\RubberBandGames\Wobbly Life\Save", r"<Steam id>\GameSaves\SaveSlot_<n>\PlayerData_<player>.sav (older versions: SystemPlayer.sav, LocalPlayer_2.sav)", [(LocalLow, r"RubberBandGames\Wobbly Life\Save\*\GameSaves\*"), (LocalLow, r"RubberBandGames\Wobbly Life\Save"), (LocalLow, r"RubberBandGames\Wobbly Life\Save\*")], ["PlayerData_*.sav", "SystemPlayer.sav", "LocalPlayer_*.sav"], 1),
    game!("Wolcen: Lords of Mayhem", "Game screen: gold, level, experience, attributes, the points to spend and the level of each skill, from a character file", r"%USERPROFILE%\Saved Games\wolcen\savegames\characters", r"<character>.json", [(SavedGames, r"wolcen\savegames\characters")], ["*.json"], 1),
    game!("Wolfenstein (2009)", "Game screen: gold and ammunition", r"%LOCALAPPDATA%\id Software\WolfSP\base\savegames", "FULL<NN>.SAV, PART<NN>.SAV", [(LocalAppData, r"id Software\WolfSP\base\savegames")], ["FULL*.SAV", "PART*.SAV"], 1),
    game!("Wolfenstein 3D", "Game screen: lives, health, ammo, keys, weapon, score and difficulty, in Spear of Destiny too", r"<Steam library>\steamapps\common\Wolfenstein 3D\base (GOG: GOG Games\Wolfenstein 3D)", "SAVEGAM0.WL6 to SAVEGAM9.WL6, SAVEGAM?.SOD", [(SteamGame("Wolfenstein 3D"), r"base"), (SteamGame("Spear of Destiny"), r"base"), (ProgramFilesX86, r"GOG Galaxy\Games\Wolfenstein 3D"), (ProgramFilesX86, r"GOG Galaxy\Games\Spear of Destiny")], ["SAVEGAM?.WL?", "SAVEGAM?.SOD", "SAVEGAM?.SD?"], 2),
    game!("Wolfenstein: The New Order", "Game screen: ammunition and armor", r"%USERPROFILE%\Saved Games\MachineGames\Wolfenstein The New Order\base\savegame", "checkpoint<N>.dat, mapstart<N>.dat", [(SavedGames, r"MachineGames\Wolfenstein The New Order\base\savegame")], ["checkpoint*.dat", "mapstart*.dat"], 4),
    game!("Wolfenstein: The Old Blood", "Game screen: ammunition and armor", r"%USERPROFILE%\Saved Games\MachineGames\Wolfenstein The Old Blood\base\savegame", "checkpoint<N>.dat, mapstart<N>.dat", [(SavedGames, r"MachineGames\Wolfenstein The Old Blood\base\savegame")], ["checkpoint*.dat", "mapstart*.dat"], 4),
    game!("Wonderland Adventures", "Game screen: coins, stars, score and the size of the bag", r"<game folder>\Player Profiles\<name>", "playerfile.wpf", [(ProgramFilesX86, "Midnight Synergy"), (Documents, "Midnight Synergy")], ["playerfile.wpf"], 6),
    game!("Workers & Resources: Soviet Republic", "Game screen: the republic's rubles and dollars, and the date", r"<Steam library>\steamapps\common\SovietRepublic\media_soviet\save\<name>", "header.bin", [(SteamGame("SovietRepublic"), r"media_soviet\save")], ["header.bin"], 2),
    game!("Workshop Simulator", "Game screen: the account balance, total money earned and orders finished. Large files take a moment to open", r"%LOCALAPPDATA%\WS2020\Saved\SaveGames", r"WorkshopSave_<n>.sav, AutoSave.sav", [(LocalAppData, r"WS2020\Saved\SaveGames")], ["WorkshopSave_*.sav", "AutoSave.sav"], 1),
    game!("World in Conflict", "Game screen: your reinforcement points and tactical aid points, in World in Conflict and Soviet Assault", r"Documents\World in Conflict\Savegames", "<save name>.WiCSaveGame", [(Documents, "World in Conflict")], ["*.WiCSaveGame"], 2),
    game!("World of Goo", "Game screen: the most goo balls, fewest moves and best time of every finished level", r"%LOCALAPPDATA%\2DBoy\WorldOfGoo", r"pers3.dat", [(LocalAppData, r"2DBoy\WorldOfGoo")], ["pers3.dat"], 1),
    game!("World of Horror", "Game screen: unlock every achievement, mystery ending, enemy, event and pantheon entry the way the game itself records them (each with its own code), the unlock counts, the last run's character, items and mystery board, and the settings", r"%LOCALAPPDATA%\wohgame (macOS: ~/Library/Application Support/com.panstasz.wohgame)", "save.ito", [(LocalAppData, "wohgame")], ["save.ito"], 1),
    game!("World War Z (and Aftermath)", "Game screen: currency, coins, account level, classes with their skills and prestige, weapons, outfits and rewards", r"%LOCALAPPDATA%\Saber\WWZ\client\storage\slots", r"user_progression.dat, user_firearms.dat (and user_profile.dat)", [(LocalAppData, r"Saber\WWZ\client\storage\slots")], ["user_progression.dat"], 2),
    game!("WorldBox - God Simulator", "Game screen: every unit's level, experience, health, hunger and ruler stats (diplomacy, intelligence, stewardship, warfare) and traits, the world laws and ages, and every village's stored resources. The map.wbox is unpacked and packed again on save", r"%USERPROFILE%\AppData\LocalLow\mkarpenko\WorldBox\saves", r"saveN\map.wbox (and map.meta)", [(LocalLow, r"mkarpenko\WorldBox\saves")], ["map.wbox"], 2),
    game!("Worms 3D", "Game screen: weapons, maps, challenges and voices", r"<Steam library>\steamapps\common\Worms 3D\Data", "SaveGame.xom", [(SteamGame("Worms 3D"), "Data")], ["SaveGame.xom"], 1),
    game!("Worms 4 Mayhem", "Game screen: coins and shop items", r"<Steam library>\steamapps\common\Worms 4 Mayhem\data", "SaveGame.xom", [(SteamGame("Worms 4 Mayhem"), r"data")], ["SaveGame.xom"], 2),
    game!("Worms Forts: Under Siege", "Game screen: weapons, missions, maps, hats and flags", r"<Steam library>\steamapps\common\Worms Forts Under Siege\data", "SaveGame.xom", [(SteamGame("Worms Forts Under Siege"), "data")], ["SaveGame.xom"], 1),
    game!("Worms Revolution", "Game screen: credits earned and spent, and the record of every worm", r"Steam\userdata\<account>\200170\remote", "MainData.dat", [(SteamUser("200170"), "remote")], ["MainData.dat"], 1),
    game!("Worms Ultimate Mayhem", "Game screen: coins and shop items", r"<Steam folder>\userdata\<id>\70600\remote", "savegame.xom", [(SteamUser("70600"), "remote")], ["savegame.xom"], 2),
    game!("WRATH: Aeon of Ruin", "Game screen: health, armor and the ammunition of every weapon", r"<Steam library>\steamapps\common\WRATH\kp1\data\profiles", "<map>.sav", [(SteamGame("WRATH"), r"kp1\data\profiles\*\*\maps")], ["*.sav"], 2),
    game!("Wreckfest", "Game screen: credits, experience and tournament fame from career.cres, and the paint of every car from cars5.ccrs", r"Steam\userdata\<account>\228380\local\wreckfest (also Documents\My Games\wreckfest\<number>, GOG: %USERPROFILE%\AppData\LocalLow\THQNordic\Wreckfest\goguserdata\wreckfest)", "career.cres, cars5.ccrs", [(SteamUser("228380"), r"local\wreckfest"), (Documents, r"My Games\wreckfest"), (LocalLow, r"THQNordic\Wreckfest\goguserdata\wreckfest")], ["career.cres", "cars5.ccrs"], 2),
    game!("WUCHANG: Fallen Feathers", "Game screen: Red Mercury, Red Mercury Essence, and every consumable and material carried or in storage", r"%LOCALAPPDATA%\Project_Plague\Saved\<user ID>\GameSlots\maingame0", "maingame0.sav", [(LocalAppData, r"Project_Plague\Saved\*\GameSlots\*")], ["maingame*.sav"], 1),
    game!("WWE 2K Battlegrounds", "Game screen: whether the campaign is unlocked for each wrestler the save lists, from WWE2KBATTLEGROUNDS.sav (an Unreal save; the lists of unlocked wrestlers, outfits and arenas stay in the Tree, and the game has no currency)", r"%LOCALAPPDATA%\WWEPlaygrounds\Saved\SaveGames", "WWE2KBATTLEGROUNDS.sav", [(LocalAppData, r"WWEPlaygrounds\Saved\SaveGames")], ["WWE2KBATTLEGROUNDS.sav"], 1),
    game!("X Rebirth", "Game screen: your credits and name from the save. Large files take a few seconds to open", r"%USERPROFILE%\Documents\Egosoft\X Rebirth\<id>\save", r"save_NNN.xml, save_NNN.xml.gz", [(Documents, r"Egosoft\X Rebirth")], ["save_*.xml", "save_*.xml.gz"], 3),
    game!("X-Blades", "Game screen: souls and skills", r"%LOCALAPPDATA%\XBlades", "save<number>.blk", [(LocalAppData, r"XBlades")], ["save*.blk"], 1),
    game!("X-COM: Terror from the Deep (original saves)", "Game screen: the money from LIGLOB.DAT, every aquanaut's rank, stats and armor from SOLDIER.DAT, and the stores, staff and unfinished buildings of each base from BASE.DAT, in a save slot folder of the original game", r"<Steam library>\steamapps\common\XCom Terror from the Deep\TFD\GAME_<1-10>", "LIGLOB.DAT, SOLDIER.DAT, BASE.DAT", [(SteamGame("XCom Terror from the Deep"), "TFD")], ["LIGLOB.DAT", "SOLDIER.DAT", "BASE.DAT"], 2),
    game!("X-COM: UFO Defense (original saves)", "Game screen: the money from LIGLOB.DAT, every soldier's rank, stats and armor from SOLDIER.DAT, and the stores, staff and unfinished buildings of each base from BASE.DAT, in a save slot folder (GAME_1 to GAME_10) of the original game", r"<Steam library>\steamapps\common\XCom UFO Defense\XCOM\GAME_<1-10>", "LIGLOB.DAT, SOLDIER.DAT, BASE.DAT", [(SteamGame("XCom UFO Defense"), "XCOM")], ["LIGLOB.DAT", "SOLDIER.DAT", "BASE.DAT"], 2),
    game!("X-Morph: Defense", "Game screen: upgrade points, skill points, finished missions, and the weapons and towers you have", r"Documents\X-Morph Defense\playerinfo", r"main_story", [(Documents, r"X-Morph Defense\playerinfo")], ["main_story*", "main_survival*", "dlc_?", "dlc_?_multiplayer"], 1),
    game!("X2: The Threat", "Game screen: the credits on your account", r"Steam\steamapps\common\x2 the threat\save", r"X<number>.sav", [(SteamGame("x2 the threat"), r"save")], ["X*.sav"], 1),
    game!("X3: Albion Prelude", "Game screen: the credits on your account", r"Documents\Egosoft\X3AP\save", r"X<number>.sav", [(Documents, r"Egosoft\X3AP\save")], ["X*.sav"], 1),
    game!("X3: Reunion", "Game screen: the credits on your account", r"Documents\Egosoft\X3\save", r"X<number>.sav", [(Documents, r"Egosoft\X3\save")], ["X*.sav"], 1),
    game!("X4: Foundations", X4, r"Documents\Egosoft\X4\<id>\save", "quicksave.xml.gz, autosave.xml.gz, save_001.xml.gz …", [(Documents, r"Egosoft\X4")], ["*.xml.gz"], 3),
    game!("Xbox app / PC Game Pass saves (any game)", "Every save the Xbox app keeps, listed under the names the game gave them; each opens like the same game's Steam save (the game's screen if it has one) and is written back in place. Let the Xbox app finish syncing first", r"%LOCALAPPDATA%\Packages\<game package>\SystemAppData\wgs\<Xbox user>_<title>", r"containers.index, plus one folder per save slot", [(GamePass("*"), "")], ["*"], 1),
    game!("XCOM 2", XCOM2, r"Documents\My Games\XCOM2\XComGame\SaveData", r"save1, save2 … (no extension)", [(Documents, r"My Games\XCOM2\XComGame\SaveData")], ["save*"], 1),
    game!("XCOM 2: War of the Chosen", XCOM2, r"Documents\My Games\XCOM2 War of the Chosen\XComGame\SaveData", r"save_AUTOSAVE- Campaign …, save_<name>", [(Documents, r"My Games\XCOM2 War of the Chosen\XComGame\SaveData")], ["save*"], 1),
    game!("XCOM: Chimera Squad", "Game screen: each agent's rank, kills, missions and stats (Aim, HP, Will and the rest). Credits and intel are not found yet; the other game data opens in Value search", r"Documents\My Games\XCOM Chimera Squad\XComGame\SaveData", r"save*", [(Documents, r"My Games\XCOM Chimera Squad\XComGame\SaveData")], ["save*"], 1),
    game!("XCOM: Enemy Unknown / Enemy Within", FULL, r"Documents\My Games\XCOM - Enemy Unknown (or XCOM - Enemy Within)\XComGame\SaveData", r"save1, save2 … (no extension)", [(Documents, r"My Games\XCOM - Enemy Unknown\XComGame\SaveData"), (Documents, r"My Games\XCOM - Enemy Within\XComGame\SaveData")], ["save*"], 1),
    game!("Xenoblade Chronicles 2 (Switch, emulator saves)", "Game screen: gold, every driver's bonus experience, SP, ideas and weapon points, and items by name (collectibles, core crystals, core chips, accessories, aux cores, pouch items, boosters, treasure), with Max crafting materials (99 each)", SWITCH_FOLDER, "bf2savefile.sav (title id 0100E95004038000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["bf2savefile.sav"], 4),
    game!("Xenoblade Chronicles 3 (Switch, emulator saves)", "Game screen: gold, Nopon Coins, ether cylinders, every character's level and experience, class ranks and unlocks, gem levels, collectibles and accessories by name, and Max crafting materials (99 each)", SWITCH_FOLDER, "bf3game*.sav (title id 010074F013262000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["bf3game*.sav"], 4),
    game!("Xenoblade Chronicles: Definitive Edition (Switch, emulator saves)", "Game screen: money, Noponstones, every character's level, AP, Affinity Coins, arts and skills, affinity, and materials, collectables, art manuals, weapons and armor by name, with Max crafting materials (99 each)", SWITCH_FOLDER, "bfsgame00.sav (title id 0100FF500E34A000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["bfsgame*.sav"], 4),
    game!("Xenogears (PlayStation)", "Game screen: gold, and the level, HP, EP and stats of all eleven party members", PS1_FOLDER, r"shared_card_1.mcd, <save>.mcs (one save per card slot)", [(Documents, r"DuckStation\memcards")], ["*.mcd", "*.mcr", "*.mc", "*.mem", "*.vgs", "*.gme", "*.mcs", "*.psx", "*.psv"], 3),
    game!("Xenon Racer", "Game screen: which career championships are locked, and the races played and won", r"%LOCALAPPDATA%\3DClouds\XenonRacer\Saved\SaveGames", r"GameProgression.sav", [(LocalAppData, r"3DClouds\XenonRacer\Saved\SaveGames")], ["GameProgression.sav"], 1),
    game!("Xenonauts", "Game screen: the funds and each soldier's six stats (time units, health, strength, accuracy, reflexes, bravery), changed in place; the 2014 game only, not Xenonauts 2", r"%USERPROFILE%\Documents\Xenonauts (the folder can be changed in the launcher)", "<name>.sav, Autosave<n>.sav", [(Documents, "Xenonauts")], ["*.sav"], 1),
    game!("XIII", "Game screen: health, armor, medkits and ammunition in each of the profile's saves", r"<install folder>\Save", "<profile>.pro", [(SteamGame("XIII"), "Save"), (ProgramFilesX86, r"Ubisoft\XIII\Save")], ["*.pro"], 1),
    game!("XIII (2020)", "Game screen: the level reached and the difficulty of each save", r"%USERPROFILE%\AppData\LocalLow\Microids\XIII", "XIII_Save.bin", [(LocalLow, r"Microids\XIII")], ["XIII_Save.bin"], 1),
    game!("Xin Shenqi Chuanshuo 3", "Game screen: money, experience and items", "the game's own folder", "fs<slot>.sav", [(ProgramFilesX86, "新神奇传说3"), (ProgramFilesX86, "新神奇傳說3")], ["fs*.sav"], 3),
    game!("Xuan-Yuan Sword 4", "Game screen: money, and the level, experience, HP, MP and SP of the three characters", r"<install folder>\save", r"<NN>.sav", [(SteamGame("Xuan-Yuan Sword 4"), r"save")], ["*.sav"], 1),
    game!("Xuan-Yuan Sword V", "Game screen: money, and the level, HP and MP of every character", r"<install folder>\save", r"the numbered saves in the save folder", [(SteamGame("Xuan-Yuan Sword V"), r"save")], ["*.sav"], 1),
    game!("Xuan-Yuan Sword: The Clouds Faraway", "Game screen: money, and the level, HP and MP of every character", r"<install folder>\save", r"the numbered saves in the save folder", [(SteamGame("Xuan-Yuan Sword: The Clouds Faraway"), r"save")], ["*.sav"], 1),
    game!("Yaga", "Game screen: kopeks, body parts, bad luck, bonuses, reputation and items", r"%USERPROFILE%\AppData\LocalLow\Breadcrumbs\Yaga\save_data", r"saveslot_<id>.dat", [(LocalLow, r"Breadcrumbs\Yaga\save_data")], ["saveslot_*.dat"], 1),
    game!("Yakuza 0", FULL, r"Steam\userdata\<account>\638970\remote", r"SaveData00NN.sav", [(SteamUser("638970"), r"remote"), (GamePass("SEGAofAmericaInc.Yakuza0PC_s751p9cej88mt"), "")], ["SaveData*.sav"], 1),
    game!("Yakuza 3 Remastered", "Game screen: Kiryu's money, the hostess club's money and his experience. The save has no checksum", r"Steam\userdata\<account>\1088710\remote", r"savegameN.sav", [(SteamUser("1088710"), r"remote")], ["savegame*.sav"], 1),
    game!("Yakuza 4 Remastered", "Game screen: each of the four playable characters' money, experience, skill orbs and eco points. The save has no checksum", r"Steam\userdata\<account>\1105500\remote", r"save files", [(SteamUser("1105500"), r"remote")], ["*.sav"], 1),
    game!("Yakuza 5 Remastered", "Game screen: money, experience and skill orbs for each of the five playable characters. The save has no checksum", r"Steam\userdata\<account>\1105510\remote", r"save files", [(SteamUser("1105510"), r"remote")], ["*.sav"], 1),
    game!("Yakuza 6: The Song of Life", RGG_Y6, r"Steam\userdata\<account>\1388590\remote", r"save files", [(SteamUser("1388590"), r"remote")], ["*.sav"], 2),
    game!("Yakuza Kiwami", FULL, r"Steam\userdata\<account>\834530\remote", r"SaveData00NN.sav, autosave00NN.sav", [(SteamUser("834530"), r"remote")], ["SaveData*.sav", "autosave*.sav"], 1),
    game!("Yakuza Kiwami 2", FULL, r"%APPDATA%\SEGA\YakuzaKiwami2\<Steam account>\saveNN", r"data.sav (one folder per slot)", [(AppData, r"SEGA\YakuzaKiwami2\*"), (AppData, r"SEGA\YakuzaKiwami2_GOG")], ["data.sav"], 2),
    game!("Yakuza Kiwami 3 & Dark Ties", "Game screen: Kiryu's money and each character's HP and heat; the MessagePack save is decrypted with the game's key and its checksum kept right, every other value in the Tree", r"%APPDATA%\Sega\YakuzaKiwami3\Steam\<Steam id>", r"data.sav (MessagePack inside)", [(AppData, r"Sega\YakuzaKiwami3\Steam\*")], ["*.sav"], 2),
    game!("Yakuza: Like a Dragon", FULL, r"%APPDATA%\SEGA\YakuzaLikeADragon\<Steam account>\saveNNN", r"data.sav (one folder per slot)", [(AppData, r"SEGA\YakuzaLikeADragon\*"), (AppData, r"SEGA\YakuzaLikeADragon_GOG\*"), (GamePass("SEGAofAmericaInc.Yazawa_s751p9cej88mt"), "")], ["data.sav"], 2),
    game!("Yarn Guardians", "Game screen: cookies, fish and the cats' health", r"%APPDATA%\Godot\app_userdata\Yarn Guardians", r"yg<n>.save", [(AppData, r"Godot\app_userdata\Yarn Guardians")], ["yg*.save"], 1),
    game!("Yoku's Island Express", "Game screen: fruit and the collected totals", r"Steam\userdata\<account>\334940\remote, or %APPDATA%\Villa Gorilla\Yoku's Island Express", r"0.save", [(SteamUser("334940"), "remote"), (AppData, r"Villa Gorilla\*")], ["?.save"], 1),
    game!("Yooka-Laylee", "Game screen: unspent Pagies, quills paid to Trowzer, and the booster, extender and Play Coin totals", r"%USERPROFILE%\AppData\LocalLow\Playtonic Ltd\Yooka-Laylee", r"slot0.dat", [(LocalLow, r"Playtonic Ltd\Yooka-Laylee")], ["slot?.dat"], 1),
    game!("Yooka-Laylee and the Impossible Lair", "Game screen: quills, T.W.I.T. Coins, butterflies and tonic ingredients", r"%USERPROFILE%\AppData\LocalLow\Playtonic Ltd\Yooka-Laylee and the Impossible Lair", r"slot-patch-0.dat", [(LocalLow, r"Playtonic Ltd\Yooka-Laylee and the Impossible Lair")], ["slot-patch-*.dat"], 1),
    game!("Yoshi's Story (N64, emulator saves)", "Game screen: Black and White Yoshi, the trial courses, and the best scores of the story and every course", N64_FOLDER, r"<ROM name>.eep", [(Documents, "Project64"), (Documents, "ROMs")], ["*Yoshi's Story*.eep", "*Yoshi's Story*.srm"], 3),
    game!("You Are Empty", "Game screen: health, armor and spare rounds", r"Documents\My Games\YaE\savegames", "Save<N>.ds2gsf", [(Documents, r"My Games\YaE\savegames")], ["*.ds2gsf"], 1),
    game!("Youtubers Life", "Game screen: money, house, work hours, your channel (subscribers, views, status) and every youtuber's needs, skills, levels and experience. The SQLite save is written back as a database", r"Documents\U-play online\Youtubers Life\Saves", "<name>_<date>.yls", [(Documents, r"U-play online\Youtubers Life\Saves")], ["*.yls"], 1),
    game!("Ys Origin", "Game screen: the SP you spend on blessings; the save's two cipher layers and checksums are handled", r"%USERPROFILE%\Saved Games\FALCOM\yso_win", r"yso_00.bin …", [(SavedGames, r"FALCOM\yso_win")], ["yso_??.bin"], 1),
    game!("Ys VI: The Ark of Napishtim", "Game screen: Adol's gold, HP and maximum HP; the save's two cipher layers and checksums are handled", r"%USERPROFILE%\Saved Games\FALCOM\YS6_WIN", r"ys6_00.nacci …", [(SavedGames, r"FALCOM\YS6_WIN")], ["ys6_*.nacci"], 1),
    game!("Ys VIII: Lacrimosa of DANA", "Game screen: level, experience, strength, defense and equipment of all six party members, and every material, medicine, ingredient, fish, armor and accessory by name, with Max crafting materials", r"Documents\FALCOM\ys8\savedata\steamsave\data<nnnn>", "savedata.dat", [(Documents, r"FALCOM\ys8\savedata\steamsave\*")], ["savedata.dat"], 2),
    game!("Ys: Memories of Celceta", "Game screen: gold, and the level, experience and HP of Adol and everyone who joins him", r"%USERPROFILE%\Saved Games\FALCOM\Ys Memories of Celceta\game", r"savedata.dat, in a folder for each slot", [(SavedGames, r"FALCOM\Ys Memories of Celceta\game")], ["savedata.dat"], 2),
    game!("Ys: The Oath in Felghana", "Game screen: Adol's level, maximum HP, experience and gold, and the difficulty (all six levels, written everywhere the game keeps it); the save's two cipher layers and checksums are handled", r"Steam\userdata\<account>\207320\remote", "ysf_00.nacci …", [(SteamUser("207320"), "remote")], ["ysf_*.nacci"], 1),
    game!("Yu-Gi-Oh! Legacy of the Duelist", "Game screen: duel points, three copies of every card, card packs, avatars, deck recipes, the shop and challenges, every campaign duel, and the statistics, from Legacy of the Duelist or Link Evolution", r"Steam\userdata\<account>\601510\remote", "savegame.dat", [(SteamUser("601510"), "remote"), (SteamUser("1150640"), "remote")], ["savegame.dat"], 1),
    game!("Yu-Gi-Oh! Rush Duel: Dawn of the Battle Royale!! (Switch)", "Game screen: money, wins and duel points", SWITCH_FOLDER, "GeneralSaveData.json (title id 0100261015BE2000)", [(AppData, r"yuzu\nand\user\save\0000000000000000"), (AppData, r"Ryujinx\bis\user\save")], ["GeneralSaveData.json"], 4),
    game!("Yuppie Psycho", "Game screen: credits, and how many of each item you carry", r"<install folder>\saves", r"save_<time>", [(SteamGame("Yuppie Psycho"), "saves")], ["save_*"], 1),
    game!("Z: The Game Remastered", "Game screen: open levels and won levels", "<install folder>", "saveinfo-0", [(SteamGame("Z The Game Remastered"), "")], ["saveinfo-?"], 1),
    game!("ZanZarah: The Hidden Portal", "Game screen: gold, potions and orbs, and each fairy's level and experience", r"<install folder>\Save", r"_<NNNN>.dat", [(SteamGame("ZanZarah The Hidden Portal"), r"Save")], ["_????.dat"], 1),
    game!("Zeus: Master of Olympus", "Game screen: the treasury, and the food and goods in every granary, storehouse, pier and trading post. Poseidon included", r"<install folder>\Save\<family name>", "<name>.sav", [(SteamGame("Zeus + Poseidon"), r"Save\*"), (ProgramFilesX86, r"GOG Galaxy\Games\Zeus and Poseidon\Save\*")], ["*.sav"], 2),
    game!("Zombie Driver HD", "Game screen: money, the next mission, and the weapon and car upgrades", r"Documents\ZombieDriverHD", r"StorInfo.sav", [(Documents, "ZombieDriverHD"), (Documents, r"ZombieDriverHD\*")], ["StorInfo.sav"], 1),
    game!("Zombie Panic in Wonderland DX", "Game screen: lives, credits and ammo of the story run in progress", r"AppData\LocalLow\Akaoni Studio\Zombie Panic in Wonderland DX\SaveData", r"ZPIW_SavedData.dat", [(LocalLow, r"Akaoni Studio\Zombie Panic in Wonderland DX\SaveData")], ["ZPIW_SavedData.dat"], 1),
    game!("Zombie Shooter", "Game screen: money, experience and level-ups to spend", r"Documents\ZombieShooter Saves", r"user001_<level>.dat", [(Documents, "ZombieShooter Saves"), (SteamGame("Zombie Shooter"), "userdata")], ["user0??_??.dat"], 1),
    game!("Zombotron", "Game screen: level, experience, stats, coins and ammo for each save slot", r"AppData\LocalLow\AntKarlovGames\Zombotron\Saves", r"SaveData.zsav", [(LocalLow, r"AntKarlovGames\Zombotron\Saves")], ["SaveData.zsav"], 1),
];

/// A save found for a game.
#[derive(Clone, Debug)]
pub struct Found {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
    pub size: u64,
    /// The name to show when the file's own name says nothing (Game Pass blobs).
    pub label: Option<String>,
}

/// `*` (any run), `?` (one character) and `[0-9]` (a digit), ignoring case.
pub fn wildcard(pat: &str, name: &str) -> bool {
    fn go(p: &[char], n: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| go(&p[1..], &n[i..])),
            Some('?') => !n.is_empty() && go(&p[1..], &n[1..]),
            Some('[') if p.len() >= 5 && p[2] == '-' && p[4] == ']' => {
                n.first().is_some_and(|c| (p[1]..=p[3]).contains(c)) && go(&p[5..], &n[1..])
            }
            Some(c) => n.first().is_some_and(|x| x == c) && go(&p[1..], &n[1..]),
        }
    }
    let p: Vec<char> = pat.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    go(&p, &n)
}

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The Documents folder (it may have been moved to another drive).
pub fn documents() -> Option<PathBuf> {
    crate::drives::known_folder(crate::drives::Known::Documents).or_else(|| env("USERPROFILE").or_else(|| env("HOME")).map(|h| h.join("Documents")))
}

fn push_new(v: &mut Vec<PathBuf>, p: PathBuf) {
    if !v.contains(&p) {
        v.push(p);
    }
}

/// The user's home folder.
fn home() -> Option<PathBuf> {
    env("USERPROFILE").or_else(|| env("HOME"))
}

/// OneDrive folders: the ones Windows names in the environment, and every `OneDrive*` folder in
/// the user folder ("OneDrive - Company").
fn onedrive_roots() -> Vec<PathBuf> {
    let mut v = vec![];
    for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Some(p) = env(var) {
            push_new(&mut v, p);
        }
    }
    if let Some(h) = home() {
        for e in std::fs::read_dir(h).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().to_lowercase().starts_with("onedrive") && e.path().is_dir() {
                push_new(&mut v, e.path());
            }
        }
    }
    v
}

/// The folder a Linux desktop calls Documents (`XDG_DOCUMENTS_DIR`, which may carry a translated
/// name), read from `user-dirs.dirs`.
fn xdg_documents(home: &Path) -> Option<PathBuf> {
    let conf = env("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    xdg_documents_in(&conf, home)
}

fn xdg_documents_in(conf: &Path, home: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(conf.join("user-dirs.dirs")).ok()?;
    let line = text.lines().find(|l| l.trim_start().starts_with("XDG_DOCUMENTS_DIR="))?;
    let value = line.split_once('=')?.1.trim().trim_matches('"');
    let rel = value.strip_prefix("$HOME").unwrap_or(value);
    Some(if rel.len() < value.len() { home.join(rel.trim_start_matches('/')) } else { PathBuf::from(value) })
}

/// Every place a game may have put Documents: the one Windows reports (redirected to another
/// drive or to OneDrive when the user moved it), `Documents` in the user folder (some games
/// ignore a redirect), the OneDrive copies, the shared Documents folder and the desktop's.
pub fn documents_all() -> Vec<PathBuf> {
    let mut v = vec![];
    v.extend(documents());
    if let Some(h) = home() {
        push_new(&mut v, h.join("Documents"));
        v.extend(xdg_documents(&h));
    }
    for o in onedrive_roots() {
        push_new(&mut v, o.join("Documents"));
    }
    if let Some(p) = env("PUBLIC") {
        push_new(&mut v, p.join("Documents"));
    }
    v.retain(|p| p.is_dir());
    let mut seen = vec![];
    v.retain(|p| {
        let key = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        !seen.contains(&key) && {
            seen.push(key);
            true
        }
    });
    v
}

/// Every place a game may have put Saved Games (see `documents_all`).
fn saved_games_all() -> Vec<PathBuf> {
    let mut v = vec![];
    v.extend(crate::drives::known_folder(crate::drives::Known::SavedGames));
    if let Some(h) = home() {
        push_new(&mut v, h.join("Saved Games"));
    }
    for o in onedrive_roots() {
        push_new(&mut v, o.join("Saved Games"));
    }
    v.retain(|p| p.is_dir());
    v
}

/// Library folders listed in a `libraryfolders.vdf`: `"path"` entries (current format) and
/// `"<n>" "<path>"` lines (the older one).
fn vdf_library_paths(text: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    for line in text.lines() {
        let mut parts = line.split('"').filter(|s| !s.trim().is_empty());
        let (Some(key), Some(val)) = (parts.next(), parts.next()) else { continue };
        let numbered = key.bytes().all(|b| b.is_ascii_digit());
        let pathlike = val.contains('\\') || val.contains('/');
        if key == "path" || (numbered && pathlike) {
            out.push(PathBuf::from(val.replace(r"\\", r"\")));
        }
    }
    out
}

/// Every Steam library folder (`…\steamapps\common` is under each).
pub fn steam_libraries() -> Vec<PathBuf> {
    crate::drives::STEAM_LIBRARIES.get(steam_libraries_now)
}

fn steam_libraries_now() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    let mut steams: Vec<PathBuf> = crate::platform::steam_userdata_dirs().iter().filter_map(|u| u.parent().map(Path::to_path_buf)).collect();
    // Libraries on other drives that Steam's own list may not mention any more.
    steams.extend(crate::drives::steam_roots_on(&crate::drives::roots()));
    for steam in steams {
        out.push(steam.clone());
        for vdf in [steam.join("steamapps").join("libraryfolders.vdf"), steam.join("config").join("libraryfolders.vdf")] {
            out.extend(vdf_library_paths(&std::fs::read_to_string(vdf).unwrap_or_default()));
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase().replace('/', "\\")));
    out.retain(|p| p.is_dir());
    out
}

/// Folders where games from other stores and launchers are installed (Epic, GOG, Xbox, EA,
/// Ubisoft, Heroic, Lutris), for games that keep their saves in their install folder.
fn other_install_roots() -> Vec<PathBuf> {
    const UNDER_DRIVE: &[&str] = &[
        "Program Files/Epic Games",
        "Epic Games",
        "Games/Epic Games",
        "GOG Games",
        "Games/GOG Games",
        "GOG Galaxy/Games",
        "Program Files (x86)/GOG Galaxy/Games",
        "Program Files/GOG Galaxy/Games",
        "XboxGames",
        "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games",
        "Program Files/Ubisoft/Ubisoft Game Launcher/games",
        "Program Files (x86)/EA Games",
        "Program Files/EA Games",
        "Program Files (x86)/Origin Games",
        "Games",
    ];
    let mut out = vec![];
    for drive in crate::drives::roots() {
        for rel in UNDER_DRIVE {
            push_new(&mut out, drive.join(rel));
        }
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = env(var) {
            for rel in ["Epic Games", "GOG Galaxy/Games", "EA Games", "Ubisoft/Ubisoft Game Launcher/games"] {
                push_new(&mut out, pf.join(rel));
            }
        }
    }
    if let Some(h) = env("HOME") {
        for rel in ["Games", "GOG Games", "Games/Heroic", "Games/Epic Games", "Games/GOG Games", "Games/Lutris"] {
            push_new(&mut out, h.join(rel));
        }
    }
    out.retain(|p| p.is_dir());
    out
}

/// Where each emulator keeps its files on Linux and macOS, by the folder name Windows uses:
/// (folder under Documents or AppData, [(folder under home, that emulator's folder there)]).
const EMULATOR_HOMES: &[(&str, &[(&str, &str)])] = &[
    ("DuckStation", &[(".local/share", "duckstation"), ("Library/Application Support", "DuckStation"), (".var/app/org.duckstation.DuckStation/data", "duckstation")]),
    ("PCSX2", &[(".config", "PCSX2"), ("Library/Application Support", "PCSX2"), (".var/app/net.pcsx2.PCSX2/config", "PCSX2")]),
    ("Dolphin Emulator", &[(".local/share", "dolphin-emu"), ("Library/Application Support", "Dolphin"), (".var/app/org.DolphinEmu.dolphin-emu/data", "dolphin-emu")]),
    ("Citra", &[(".local/share", "citra-emu"), (".var/app/org.citra_emu.citra/data", "citra-emu")]),
    ("yuzu", &[(".local/share", "yuzu"), (".var/app/org.yuzu_emu.yuzu/data", "yuzu")]),
    ("mGBA", &[(".local/share", "mgba"), ("Library/Application Support", "mGBA")]),
];

/// Extra (folder, path under it) pairs to look in for a place, beyond `bases(base)`: the
/// Linux and macOS homes of emulators, the shared data folders that native ports use instead of
/// `Documents\My Games`, and Dolphin's second Windows location. `home` is the user folder.
fn extra_places(base: Base, rel: &str, home: Option<&Path>) -> Vec<(PathBuf, String)> {
    let mut out = vec![];
    let parts: Vec<&str> = rel.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    let Some(first) = parts.first() else { return out };
    let rest = |skip: usize| parts[skip..].join("/");
    let replaced = |name: &str| std::iter::once(name).chain(parts[1..].iter().copied()).collect::<Vec<_>>().join("/");
    if matches!(base, AppData) && first.eq_ignore_ascii_case("Dolphin Emulator") {
        // Dolphin moved to Documents\Dolphin Emulator in newer versions.
        for d in documents_all() {
            out.push((d, rel.to_string()));
        }
    }
    if matches!(base, ProgramFilesX86) {
        // A store's own folder may be on any drive, and holds what the place names after it.
        let path = rel.replace('\\', "/");
        for store in ["Steam/steamapps/common/", "GOG Galaxy/Games/"] {
            if path.get(..store.len()).is_some_and(|p| p.eq_ignore_ascii_case(store)) {
                out.extend(install_roots().into_iter().map(|r| (r, path[store.len()..].to_string())));
            }
        }
    }
    if cfg!(windows) {
        return out;
    }
    let Some(home) = home else { return out };
    if matches!(base, LocalAppData) && parts.iter().any(|p| p.eq_ignore_ascii_case("Saved")) {
        // Unreal games built for Linux and macOS.
        for dir in [".config/Epic", "Library/Application Support/Epic"] {
            out.push((home.join(dir), rest(0)));
        }
    }
    if matches!(base, AppData) && first.eq_ignore_ascii_case("RenPy") {
        out.push((home.to_path_buf(), replaced(".renpy")));
        out.push((home.join("Library"), rest(0)));
    }
    if matches!(base, AppData) && first.eq_ignore_ascii_case("Macromedia") {
        out.push((home.join(".macromedia/Flash_Player"), rest(2)));
        out.push((home.join("Library/Preferences"), rest(0)));
    }
    if matches!(base, Documents | AppData | LocalAppData) {
        if let Some((_, homes)) = EMULATOR_HOMES.iter().find(|(n, _)| n.eq_ignore_ascii_case(first)) {
            for (dir, name) in *homes {
                out.push((home.join(dir), replaced(name)));
            }
        }
    }
    if matches!(base, Documents) {
        // Native ports keep what Windows puts in Documents\My Games\<game> in ~/.local/share/<game>.
        let shared = ["My Games", "Saved Games"].iter().any(|d| first.eq_ignore_ascii_case(d));
        let sub = rest(usize::from(shared));
        if !sub.is_empty() {
            for dir in [".local/share", ".config", "Library/Application Support"] {
                out.push((home.join(dir), sub.clone()));
            }
        }
    }
    out
}

/// Windows user folders inside Wine prefixes (`drive_c/users/<name>`): Steam Play / Proton
/// prefixes in every Steam library (one per game, under `steamapps/compatdata/<app id>/pfx`),
/// plus the default Wine prefix and the usual Heroic, Lutris and Bottles prefix folders. On
/// Linux and the Steam Deck this is where Windows games run through Proton keep their saves.
pub fn wine_user_dirs() -> Vec<PathBuf> {
    if cfg!(windows) {
        return vec![];
    }
    crate::drives::WINE_USERS.get(wine_user_dirs_now)
}

fn wine_user_dirs_now() -> Vec<PathBuf> {
    let mut prefixes: Vec<PathBuf> = vec![];
    for lib in steam_libraries() {
        for e in std::fs::read_dir(lib.join("steamapps").join("compatdata")).into_iter().flatten().flatten() {
            prefixes.push(e.path().join("pfx"));
        }
    }
    if let Some(p) = env("WINEPREFIX") {
        prefixes.push(p);
    }
    if let Some(home) = env("HOME") {
        prefixes.push(home.join(".wine"));
        // Heroic, Lutris, Bottles, PlayOnLinux, CrossOver (Linux and macOS) and Whisky keep one
        // prefix per game (or per bottle) inside these folders.
        for dir in [
            "Games/Heroic/Prefixes",
            "Games/Heroic/Prefixes/default",
            ".local/share/bottles/bottles",
            ".var/app/com.usebottles.bottles/data/bottles/bottles",
            ".PlayOnLinux/wineprefix",
            ".cxoffice",
            "Library/Application Support/CrossOver/Bottles",
            "Library/Containers/com.isaacmarovitz.Whisky/Bottles",
            "Games",
            "Games/umu",
        ] {
            for e in std::fs::read_dir(home.join(dir)).into_iter().flatten().flatten() {
                prefixes.push(e.path());
                prefixes.push(e.path().join("pfx"));
            }
        }
    }
    users_in_prefixes(&prefixes)
}

fn users_in_prefixes(prefixes: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = vec![];
    for p in prefixes {
        for e in std::fs::read_dir(p.join("drive_c").join("users")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name != "public" && e.path().is_dir() {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The first of `names` that exists under `dir` (Wine has used both spellings).
fn first_existing(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    names.iter().map(|n| dir.join(n)).find(|p| p.is_dir())
}

/// The folders `base` stands for inside Wine and Proton prefixes.
fn wine_bases(base: Base) -> Vec<PathBuf> {
    let users = wine_user_dirs();
    let pick = |names: &[&str]| -> Vec<PathBuf> { users.iter().filter_map(|u| first_existing(u, names)).collect() };
    match base {
        AppData => pick(&["AppData/Roaming", "Application Data"]),
        LocalAppData => pick(&["AppData/Local", "Local Settings/Application Data"]),
        LocalLow => pick(&["AppData/LocalLow"]),
        Documents => pick(&["Documents", "My Documents"]),
        PublicDocuments => users
            .iter()
            .filter_map(|u| first_existing(&u.parent()?.join("Public"), &["Documents", "My Documents"]))
            .collect(),
        SavedGames => pick(&["Saved Games"]),
        UserProfile => users.to_vec(),
        ProgramFilesX86 => users
            .iter()
            .filter_map(|u| u.parent()?.parent())
            .flat_map(|c| [c.join("Program Files (x86)"), c.join("Program Files")])
            .filter(|p| p.is_dir())
            .collect(),
        ProgramData => users
            .iter()
            .filter_map(|u| u.parent()?.parent().map(|c| c.join("ProgramData")))
            .filter(|p| p.is_dir())
            .collect(),
        SteamGame(dir) => crate::drives::WINE_INSTALLS.get(|| installs_in_prefixes(&users)).iter().flat_map(|r| expand(r, dir)).collect(),
        SteamUser(_) | GamePass(_) | UnityPrefs => vec![],
    }
}

/// Where stores and old disc games put their games inside Wine prefixes, given the prefixes'
/// user folders.
fn installs_in_prefixes(users: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = vec![];
    for c in users.iter().filter_map(|u| u.parent()?.parent()) {
        for rel in ["GOG Games", "Games", "Epic Games"] {
            push_new(&mut out, c.join(rel));
        }
        for programs in ["Program Files (x86)", "Program Files"] {
            for rel in ["", "Steam/steamapps/common", "GOG Galaxy/Games", "Epic Games", "EA Games", "Ubisoft/Ubisoft Game Launcher/games"] {
                push_new(&mut out, if rel.is_empty() { c.join(programs) } else { c.join(programs).join(rel) });
            }
        }
    }
    out.retain(|p| p.is_dir());
    out
}

/// Where Windows keeps what an old game wrote into its own folder under Program Files without
/// being allowed to: a copy of the path under `VirtualStore`.
fn virtual_store(local: &Path) -> Vec<PathBuf> {
    ["Program Files (x86)", "Program Files"].iter().map(|p| local.join("VirtualStore").join(p)).filter(|p| p.is_dir()).collect()
}

/// Every folder on this computer that games are installed in, one folder per game.
fn install_roots() -> Vec<PathBuf> {
    crate::drives::INSTALLS.get(|| {
        let mut out: Vec<PathBuf> = steam_libraries().into_iter().map(|l| l.join("steamapps").join("common")).collect();
        out.extend(other_install_roots());
        for programs in env("LOCALAPPDATA").iter().flat_map(|l| virtual_store(l)) {
            for rel in ["Steam/steamapps/common", "GOG Galaxy/Games", "GOG Games", "EA Games", "Origin Games", "Ubisoft/Ubisoft Game Launcher/games"] {
                out.push(programs.join(rel));
            }
            out.push(programs);
        }
        out.retain(|p| p.is_dir());
        out
    })
}

/// The folders `base` stands for on this computer.
fn bases(base: Base) -> Vec<PathBuf> {
    let mut out = native_bases(base);
    for p in unix_bases(base) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    for p in wine_bases(base) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn native_bases(base: Base) -> Vec<PathBuf> {
    let home = env("USERPROFILE").or_else(|| env("HOME"));
    match base {
        AppData => env("APPDATA").into_iter().collect(),
        LocalAppData => env("LOCALAPPDATA").into_iter().collect(),
        LocalLow => {
            let mut v: Vec<PathBuf> = vec![];
            // The LocalLow next to the real Local folder, which may not be under the user folder.
            if let Some(l) = env("LOCALAPPDATA") {
                v.extend(l.parent().map(|a| a.join("LocalLow")));
            }
            v.extend(home.map(|h| h.join("AppData").join("LocalLow")));
            v.dedup();
            v
        }
        Documents => documents_all(),
        PublicDocuments => env("PUBLIC").map(|p| p.join("Documents")).into_iter().collect(),
        SavedGames => saved_games_all(),
        UserProfile => home.into_iter().collect(),
        SteamUser(app) => crate::platform::steam_userdata_dirs()
            .into_iter()
            .flat_map(|u| std::fs::read_dir(u).into_iter().flatten().flatten().map(|e| e.path().join(app)))
            .filter(|p| p.is_dir())
            .collect(),
        ProgramFilesX86 => {
            let mut v: Vec<PathBuf> = ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(|n| env(n)).collect();
            v.extend(env("LOCALAPPDATA").iter().flat_map(|l| virtual_store(l)));
            v.dedup();
            v
        }
        ProgramData => env("ProgramData").into_iter().collect(),
        UnityPrefs => {
            let mut v: Vec<PathBuf> = vec![];
            #[cfg(not(target_arch = "wasm32"))]
            v.extend(crate::drives::UNITY_EXPORTS.get(|| {
                if crate::drives::export_prefs() {
                    crate::playerprefs::export_all().into_iter().collect()
                } else {
                    crate::playerprefs::export_dir().into_iter().collect()
                }
            }));
            if let Some(h) = env("HOME") {
                v.push(h.join(".config").join("unity3d"));
                v.push(h.join("Library").join("Preferences"));
            }
            v.into_iter().filter(|p| p.is_dir()).collect()
        }
        GamePass(pkg) => env("LOCALAPPDATA").map(|l| crate::xgp::user_dirs(&l.join("Packages"), pkg)).unwrap_or_default(),
        SteamGame(dir) => install_roots().iter().flat_map(|r| expand(r, dir)).collect(),
    }
}

/// The folders Linux and macOS use where Windows has AppData: `~/.config`, `~/.local/share`
/// and `~/Library/Application Support`; Unity's LocalLow is `~/.config/unity3d`.
fn unix_bases(base: Base) -> Vec<PathBuf> {
    if cfg!(windows) {
        return vec![];
    }
    let Some(home) = env("HOME") else { return vec![] };
    let config = env("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    let data = env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
    let support = home.join("Library/Application Support");
    let v = match base {
        AppData => vec![config, data, support],
        LocalAppData => vec![data, config, support],
        LocalLow => vec![config.join("unity3d"), support, data],
        _ => vec![],
    };
    v.into_iter().filter(|p| p.is_dir()).collect()
}

/// Folders matching `rel` (with `*` folder names) under `root`.
fn expand(root: &Path, rel: &str) -> Vec<PathBuf> {
    let mut cur = vec![root.to_path_buf()];
    for part in rel.split(['\\', '/']).filter(|p| !p.is_empty()) {
        let mut next = vec![];
        for dir in cur {
            if part.contains('*') {
                for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    if e.path().is_dir() && wildcard(part, &e.file_name().to_string_lossy()) {
                        next.push(e.path());
                    }
                }
            } else {
                let p = dir.join(part);
                if p.is_dir() {
                    next.push(p);
                } else if !cfg!(windows) {
                    // Windows folder names ignore case; inside a Wine prefix they don't.
                    let want = part.to_lowercase();
                    if let Some(e) = std::fs::read_dir(&dir).into_iter().flatten().flatten().find(|e| e.file_name().to_string_lossy().to_lowercase() == want && e.path().is_dir()) {
                        next.push(e.path());
                    }
                }
            }
        }
        cur = next;
    }
    cur
}

fn walk(dir: &Path, depth: usize, g: &GameInfo, out: &mut Vec<Found>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, g, out);
            }
        } else {
            let name = e.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            // Backups and the side files some games keep next to a save (Hades' Profile1.v.sav,
            // Profile1_Temp.sav).
            let backup = [".bak", ".old", ".tmp", ".saving", "_old", ".vdf"].iter().any(|x| lower.ends_with(x))
                || lower.contains(".v.")
                || lower.contains("_temp");
            if !backup && g.patterns.iter().any(|pat| wildcard(pat, &name)) {
                // A save's character, level and place, when its header gives them.
                let label = crate::preview::peek(&p).map(|peek| format!("{name} \u{2014} {peek}"));
                out.push(Found { path: p, modified: meta.modified().ok(), size: meta.len(), label });
            }
        }
    }
}

/// Every file in a Game Pass user folder, named the way the game named it.
fn game_pass_saves(dir: &Path, out: &mut Vec<Found>) {
    let Ok(idx) = crate::xgp::read_index(dir) else { return };
    for c in &idx.containers {
        for f in &c.files {
            let Ok(meta) = std::fs::metadata(&f.path) else { continue };
            let label = if c.files.len() == 1 { c.name.clone() } else { format!("{}/{}", c.name, f.name) };
            out.push(Found { path: f.path.clone(), modified: meta.modified().ok(), size: meta.len(), label: Some(format!("{label} (Xbox app)")) });
        }
    }
}

/// Consoles in the order the lists show them, each with the words that name it inside a game's
/// parenthesis, e.g. "Tekken (PlayStation)" or "Super Mario 64 (N64, emulator saves)".
pub const CONSOLES: &[(&str, &[&str])] = &[
    ("PlayStation", &["PlayStation", "PS1", "PSX"]),
    ("PlayStation 2", &["PlayStation 2", "PS2"]),
    ("PlayStation 3", &["PlayStation 3", "PS3"]),
    ("PlayStation 4", &["PlayStation 4", "PS4"]),
    ("PlayStation 5", &["PlayStation 5", "PS5"]),
    ("PSP", &["PSP"]),
    ("PS Vita", &["PS Vita", "Vita"]),
    ("NES", &["NES"]),
    ("SNES", &["SNES"]),
    ("N64", &["N64", "Nintendo 64"]),
    ("GameCube", &["GameCube"]),
    ("Wii", &["Wii"]),
    ("Wii U", &["Wii U"]),
    ("Switch", &["Switch"]),
    ("Game Boy", &["Game Boy", "GB", "GBC"]),
    ("GBA", &["GBA", "Game Boy Advance"]),
    ("Nintendo DS", &["Nintendo DS", "NDS", "DS"]),
    ("3DS", &["3DS"]),
    ("Xbox", &["Xbox"]),
    ("Xbox 360", &["Xbox 360"]),
    ("Dreamcast", &["Dreamcast"]),
    ("Master System", &["Master System"]),
    ("Sega Genesis", &["Genesis", "Mega Drive"]),
    ("Sega Saturn", &["Saturn"]),
];

fn find_word(hay: &str, key: &str) -> Option<usize> {
    let b = hay.as_bytes();
    let mut from = 0;
    while let Some(i) = hay[from..].find(key) {
        let at = from + i;
        let end = at + key.len();
        let before = at == 0 || !b[at - 1].is_ascii_alphanumeric();
        let after = end >= b.len() || !b[end].is_ascii_alphanumeric();
        if before && after {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

/// The consoles a game is for (empty for PC games), read from the console named in its
/// parenthesis, in the order of `CONSOLES`. "N64 and GameCube saves" names both.
pub fn consoles_of(name: &str) -> Vec<&'static str> {
    let mut text = if name.starts_with("PlayStation 2 memory cards") {
        "(PlayStation 2)".to_string()
    } else if name.starts_with("PlayStation memory cards") {
        "(PlayStation)".to_string()
    } else {
        match (name.rfind('('), name.ends_with(')')) {
            // "(PC; the PS4 release uses the same format)" is still a PC game.
            (Some(i), true) if !name[i + 1..].starts_with("PC") => name[i..].to_string(),
            _ => return vec![],
        }
    };
    // Longest words first, so "PlayStation 2" is taken before "PlayStation".
    let mut keys: Vec<(usize, &str)> = CONSOLES.iter().enumerate().flat_map(|(i, (_, ks))| ks.iter().map(move |k| (i, *k))).collect();
    keys.sort_by_key(|(_, k)| std::cmp::Reverse(k.len()));
    let mut hit = vec![];
    for (i, k) in keys {
        while let Some(at) = find_word(&text, k) {
            if !hit.contains(&i) {
                hit.push(i);
            }
            text.replace_range(at..at + k.len(), &" ".repeat(k.len()));
        }
    }
    hit.sort_unstable();
    hit.into_iter().map(|i| CONSOLES[i].0).collect()
}

/// Entries that cover many games (an engine or a launcher): their saves are listed by game.
const MANY_GAMES: [&str; 15] = ["Naninovel games", "Twine games (SugarCube)", "TyranoScript and TyranoBuilder games", "Pokémon fan games (Pokémon Essentials)", "RPG Maker XP games", "RPG Maker VX and VX Ace games", "RPG Maker 2000 / 2003 games", "Koei Tecmo games (Nioh, Wo Long, Stranger of Paradise)", "Flash and AIR games (.sol saves)", "OpenFL and HaxeFlixel games (Haxe saves)", "Xbox app / PC Game Pass saves (any game)", "Ren'Py visual novels", "RPG Maker MV / MZ games", "Assassin's Creed (Ubisoft Connect games)", "Far Cry (Ubisoft Connect games)"];

pub fn many_games(g: &GameInfo) -> bool {
    MANY_GAMES.contains(&g.name)
}

/// Which game a save belongs to, for entries that cover many games: the folder the game
/// has under the search place (its last `*` part, or the folder right under it).
pub fn group_of(g: &GameInfo, path: &Path) -> String {
    if g.places.iter().any(|(b, _)| matches!(b, GamePass(_))) {
        if let Some(p) = crate::xgp::package_of(path) {
            return p;
        }
    }
    for (base, rel) in g.places {
        let parts: Vec<&str> = rel.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
        let at = parts.iter().rposition(|p| p.contains('*')).unwrap_or(parts.len());
        for root in bases(*base) {
            let Ok(sub) = path.strip_prefix(&root) else { continue };
            // Flash Player: <random id>\<site>\…: the site names the game.
            let at = if g.name.starts_with("Flash and AIR") { at + 1 } else { at };
            let Some(name) = sub.components().nth(at).map(|c| c.as_os_str().to_string_lossy().to_string()) else { continue };
            if sub.components().count() <= at + 1 {
                continue; // the save itself, not a folder
            }
            // Ren'Py folders end in "-<digits>"; Ubisoft names games by number.
            let name = match name.rsplit_once('-') {
                Some((n, d)) if !n.is_empty() && !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) => n.to_string(),
                _ => name,
            };
            if name.bytes().all(|b| b.is_ascii_digit()) {
                return format!("Game #{name}");
            }
            return name;
        }
    }
    path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// A folder that held a game's saves: where the search found them, so the next start can look
/// there first. `pass` marks an Xbox app (Game Pass) folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub dir: PathBuf,
    pub pass: bool,
}

fn finish(mut out: Vec<Found>) -> Vec<Found> {
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| seen.insert(f.path.clone()));
    out
}

fn look_in(g: &GameInfo, loc: &Located, out: &mut Vec<Found>) {
    if loc.pass {
        game_pass_saves(&loc.dir, out);
    } else {
        walk(&loc.dir, g.depth.saturating_sub(1), g, out);
    }
}

/// The game a Game Pass save (or user folder) belongs to: the entry that names its Store package.
pub fn game_pass_game(path: &Path) -> Option<&'static GameInfo> {
    let parts: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    let i = parts.iter().position(|p| p.eq_ignore_ascii_case("SystemAppData"))?;
    let pkg = parts.get(i.checked_sub(1)?)?;
    GAMES.iter().find(|g| g.places.iter().any(|(b, _)| matches!(b, GamePass(p) if *p != "*" && p.eq_ignore_ascii_case(pkg))))
}

/// Where this game's other versions (Steam, or a launcher) keep saves on this computer: the
/// folders that hold such saves, newest first, then the game's usual folders that exist.
/// Never a Game Pass folder.
pub fn other_save_folders(g: &GameInfo) -> Vec<PathBuf> {
    let home = env("HOME");
    let mut usual = vec![];
    let mut saves = vec![];
    for (base, rel) in g.places {
        if matches!(base, GamePass(_)) {
            continue;
        }
        let mut roots: Vec<(PathBuf, String)> = bases(*base).into_iter().map(|r| (r, rel.to_string())).collect();
        roots.extend(extra_places(*base, rel, home.as_deref()));
        for (root, rel) in roots {
            for dir in expand(&root, &rel) {
                walk(&dir, g.depth.saturating_sub(1), g, &mut saves);
                push_new(&mut usual, dir);
            }
        }
    }
    let mut out = vec![];
    for f in finish(saves) {
        if let Some(p) = f.path.parent() {
            push_new(&mut out, p.to_path_buf());
        }
    }
    for d in usual {
        push_new(&mut out, d);
    }
    out
}

/// This game's saves on this computer, newest first.
#[cfg(test)]
pub fn find(g: &GameInfo) -> Vec<Found> {
    find_locating(g).0
}

/// Like `find`, with the folders the saves were in (to be remembered).
pub fn find_locating(g: &GameInfo) -> (Vec<Found>, Vec<Located>) {
    let mut out = vec![];
    let mut locs = vec![];
    let home = env("HOME");
    for (base, rel) in g.places {
        let pass = matches!(base, GamePass(_));
        let mut roots: Vec<(PathBuf, String)> = bases(*base).into_iter().map(|r| (r, rel.to_string())).collect();
        roots.extend(extra_places(*base, rel, home.as_deref()));
        for (root, rel) in roots {
            for dir in expand(&root, &rel) {
                let before = out.len();
                let loc = Located { dir, pass };
                look_in(g, &loc, &mut out);
                if out.len() > before && !locs.contains(&loc) {
                    locs.push(loc);
                }
            }
        }
    }
    (finish(out), locs)
}

/// This game's saves: the folders that held them before (when `remembered_first`), then every
/// usual place again, so a game, account or profile that appeared since the last search is found
/// too. Cheap: the Steam and Wine folder lists are worked out once per search.
pub fn find_remembering(g: &GameInfo, known: &[Located], remembered_first: bool) -> (Vec<Found>, Vec<Located>) {
    let (mut found, mut locs) = if remembered_first { find_in(g, known) } else { (vec![], vec![]) };
    let (more, more_locs) = find_locating(g);
    found.extend(more);
    for l in more_locs {
        if !locs.contains(&l) {
            locs.push(l);
        }
    }
    (finish(found), locs)
}

/// Looks only in folders that held this game's saves before: no search of the computer's
/// folders. Folders that are gone, or no longer hold a matching save, give nothing.
pub fn find_in(g: &GameInfo, known: &[Located]) -> (Vec<Found>, Vec<Located>) {
    let mut out = vec![];
    let mut still = vec![];
    for loc in known {
        let before = out.len();
        look_in(g, loc, &mut out);
        if out.len() > before {
            still.push(loc.clone());
        }
    }
    (finish(out), still)
}

#[cfg(test)]
mod proton_tests {
    use super::*;

    #[test]
    fn finds_saves_inside_a_proton_prefix() {
        let tmp = std::env::temp_dir().join(format!("use_proton_{}", std::process::id()));
        let pfx = tmp.join("steamapps/compatdata/1245620/pfx");
        let roaming = pfx.join("drive_c/users/steamuser/AppData/Roaming/EldenRing/7656");
        std::fs::create_dir_all(&roaming).unwrap();
        std::fs::create_dir_all(pfx.join("drive_c/users/Public")).unwrap();
        let users = users_in_prefixes(&[pfx.clone()]);
        assert_eq!(users, vec![pfx.join("drive_c/users/steamuser")]);
        let appdata = first_existing(&users[0], &["AppData/Roaming", "Application Data"]).unwrap();
        // Folder names are matched without regard to case inside a prefix.
        let found = expand(&appdata, r"eldenring\*");
        if !cfg!(windows) {
            assert_eq!(found, vec![roaming.clone()]);
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_is_told_from_paths_and_patterns() {
        for t in [
            SNES_FOLDER,
            "Next to the ROM, as <ROM name>.srm",
            r"Inside the save folder: Slot1\\data.sav",
            "next to the ROM",
            "inside the save folder",
            r"The emulator's memory card folder: DuckStation keeps shared_card_1.mcd in Documents\DuckStation\memcards",
            r"A single save exported as .mcs, .psx or .psv",
        ] {
            assert!(has_prose(t), "{t}");
        }
        for t in [
            r"%APPDATA%\Game\Saves",
            "*.sav",
            r"<Steam>\userdata\<id>\123\remote",
            r"Documents\My Games\Skyrim\Saves",
            r"Saved Games\Some Game",
            r"%LOCALAPPDATA%\Game\save games",
            "<game id>.sav",
            "Profile*.sav, Slot?.dat",
            "slot1.sav",
        ] {
            assert!(!has_prose(t), "{t}");
        }
    }

    #[test]
    fn real_table_entries_split_sensibly() {
        let texts = translatable_texts();
        assert!(texts.contains(&SNES_FOLDER));
        assert!(!texts.contains(&r"%APPDATA%\Game\Saves"));
        // Every support text is listed; folder and files only with prose.
        assert!(GAMES.iter().all(|g| texts.contains(&g.support)));
        // English stays as it is.
        crate::i18n::set(Some("en"));
        assert_eq!(support_text(&GAMES[0]), GAMES[0].support);
    }

    #[test]
    fn wildcards() {
        assert!(wildcard("*.ess", "Save1_Player.ESS"));
        assert!(wildcard("user?.dat", "user3.dat"));
        assert!(!wildcard("user?.dat", "user10.dat"));
        assert!(wildcard("*_[0-9]*", "MyFarm_123456789"));
        assert!(!wildcard("*_[0-9]*", "SaveGameInfo"));
        assert!(wildcard("Profile*.sav", "Profile1.sav"));
    }

    #[test]
    fn catalog_is_sorted_and_complete() {
        let names: Vec<&str> = GAMES.iter().map(|g| g.name).collect();
        let mut sorted = names.clone();
        sorted.sort_by_key(|n| n.to_lowercase());
        assert_eq!(names, sorted);
        assert!(GAMES.iter().all(|g| !g.places.is_empty() && !g.patterns.is_empty() && g.depth >= 1));
    }

    #[test]
    fn reads_both_library_list_formats() {
        let new = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"apps\"\n\t\t{\n\t\t\t\"440\"\t\t\"1234\"\n\t\t}\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/run/media/card/steamapps-lib\"\n\t}\n}";
        assert_eq!(vdf_library_paths(new), vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from("/run/media/card/steamapps-lib")]);
        let old = "\"LibraryFolders\"\n{\n\t\"TimeNextStatsReport\"\t\t\"1234567\"\n\t\"1\"\t\t\"C:\\\\Games\\\\Steam\"\n}";
        assert_eq!(vdf_library_paths(old), vec![PathBuf::from(r"C:\Games\Steam")]);
    }

    #[test]
    fn emulators_and_native_ports_have_unix_places() {
        let home = Path::new("/home/x");
        let e = extra_places(Documents, r"DuckStation\memcards", Some(home));
        if !cfg!(windows) {
            assert!(e.contains(&(home.join(".local/share"), "duckstation/memcards".to_string())));
            let m = extra_places(Documents, r"My Games\Terraria\Players", Some(home));
            assert!(m.contains(&(home.join(".local/share"), "Terraria/Players".to_string())));
            let c = extra_places(AppData, r"Citra\sdmc", Some(home));
            assert!(c.contains(&(home.join(".local/share"), "citra-emu/sdmc".to_string())));
        }
        // Dolphin's newer Windows folder is Documents\Dolphin Emulator, whatever the system.
        let _ = extra_places(AppData, r"Dolphin Emulator\GC", Some(home));
    }

    #[test]
    fn unreal_renpy_and_flash_games_have_unix_places() {
        if cfg!(windows) {
            return;
        }
        let home = Path::new("/home/x");
        let ue = extra_places(LocalAppData, r"Studio\Game\Saved\SaveGames", Some(home));
        assert!(ue.contains(&(home.join(".config/Epic"), "Studio/Game/Saved/SaveGames".to_string())));
        assert!(ue.contains(&(home.join("Library/Application Support/Epic"), "Studio/Game/Saved/SaveGames".to_string())));
        assert!(!extra_places(LocalAppData, r"Studio\Game", Some(home)).iter().any(|(d, _)| d.ends_with("Epic")));
        assert!(extra_places(AppData, "RenPy", Some(home)).contains(&(home.to_path_buf(), ".renpy".to_string())));
        assert!(extra_places(AppData, r"Macromedia\Flash Player\#SharedObjects\*", Some(home)).contains(&(home.join(".macromedia/Flash_Player"), "#SharedObjects/*".to_string())));
        assert!(extra_places(Documents, r"Saved Games\Bastion", Some(home)).contains(&(home.join(".local/share"), "Bastion".to_string())));
    }

    #[test]
    fn finds_games_installed_inside_a_prefix_and_in_the_virtual_store() {
        let tmp = std::env::temp_dir().join(format!("use_installs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let c = tmp.join("game/drive_c");
        for d in ["users/steamuser", "GOG Games/Old Game/Save", "Program Files (x86)/Old Game"] {
            std::fs::create_dir_all(c.join(d)).unwrap();
        }
        let roots = installs_in_prefixes(&users_in_prefixes(&[tmp.join("game")]));
        assert_eq!(roots, [c.join("GOG Games"), c.join("Program Files (x86)")]);
        let found: Vec<PathBuf> = roots.iter().flat_map(|r| expand(r, "Old Game")).collect();
        assert_eq!(found, [c.join("GOG Games/Old Game"), c.join("Program Files (x86)/Old Game")]);
        let store = tmp.join("Local/VirtualStore/Program Files (x86)");
        std::fs::create_dir_all(&store).unwrap();
        assert_eq!(virtual_store(&tmp.join("Local")), [store]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn finds_saves_in_onedrive_and_xdg_documents() {
        let tmp = std::env::temp_dir().join(format!("use_docs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".config")).unwrap();
        std::fs::create_dir_all(tmp.join("Dokumente")).unwrap();
        std::fs::write(tmp.join(".config/user-dirs.dirs"), "XDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\n").unwrap();
        assert_eq!(xdg_documents_in(&tmp.join(".config"), &tmp), Some(tmp.join("Dokumente")));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    fn norm(s: &str) -> String {
        s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    }

    /// The screens whose name in `tests/screen-samples.tsv` is a code name: the words that appear in
    /// the name of the catalog entry that holds their saves.
    const SCREEN_ALIASES: &[(&str, &[&str])] = &[
        ("FEZ", &["FEZ"]),
        ("MDK", &["MDK"]),
        ("Bethesda", &["Skyrim", "Fallout 3", "Fallout 4", "Fallout: New Vegas", "Oblivion", "Morrowind"]),
        ("Bg3", &["Baldur's Gate 3"]),
        ("Gun", &["Gun"]),
        ("World War Z weapons", &["World War Z"]),
        ("MinecraftBedrock", &["Minecraft"]),
        ("Attack on Titan 3 (Motivation)", &["Attack on Titan 3"]),
        ("Suikoden I HD Remaster", &["Suikoden I & II HD"]),
        ("Suikoden II HD Remaster", &["Suikoden I & II HD"]),
        ("Castlevania (Nintendo 64)", &["Castlevania (N64"]),
        ("Civ5", &["Civilization V"]),
        ("Mystery Dungeon: Rescue Team", &["Red Rescue Team"]),
        ("SevenDays", &["7 Days to Die"]),
        ("SiN", &["SiN"]),
        ("Ark", &["ARK: Survival Evolved"]),
        ("Civ6", &["Civilization VI"]),
        ("Civ7", &["Sid Meier's Civilization VII"]),
        ("DarkSouls1", &["Dark Souls Remastered", "Dark Souls: Prepare"]),
        ("DarkSouls2", &["Dark Souls II"]),
        ("DarkSouls3", &["Dark Souls III"]),
        ("DeathStranding1", &["Death Stranding (Director"]),
        ("Diablo2", &["Diablo II"]),
        ("Diablo2Stash", &["Diablo II: Resurrected"]),
        ("Dos2", &["Divinity: Original Sin 2"]),
        ("Fallout12", &["Fallout (1997)", "Fallout 2"]),
        ("Ff16", &["Final Fantasy XVI"]),
        ("Ff7", &["Final Fantasy VII (2013"]),
        ("Ff7Remake", &["Final Fantasy VII Remake"]),
        ("Ff9", &["Final Fantasy IX"]),
        ("FfResonance", &["Final Fantasy Resonance"]),
        ("Ffx", &["Final Fantasy X"]),
        ("Ffx2", &["Final Fantasy X"]),
        ("Ffxv", &["Final Fantasy XV"]),
        ("Gow2018", &["God of War (2018)"]),
        ("GowRagnarok", &["God of War Ragnar"]),
        ("HogwartsDb", &["Hogwarts Legacy"]),
        ("Infinity", &["Baldur's Gate"]),
        ("X4", &["X4: Foundations"]),
        ("Kotor", &["Knights of the Old Republic"]),
        ("Mgsv", &["Metal Gear Solid V"]),
        ("Need for Speed: Most Wanted (2005)", &["Need for Speed"]),
        ("Need for Speed: Underground 2", &["Need for Speed"]),
        ("Nwn", &["Neverwinter Nights"]),
        ("Hoa", &["Hoa"]),
        ("Nox", &["Nox"]),
        ("Older LEGO games", &["LEGO"]),
        ("P3r", &["Persona 3 Reload"]),
        ("P4g", &["Persona 4 Golden"]),
        ("P5r", &["Persona 5 Royal"]),
        ("P5s", &["Persona 5 Strikers"]),
        ("Paradox", &["Crusader Kings", "Europa Universalis", "Hearts of Iron", "Imperator", "Stellaris", "Victoria"]),
        ("Pokemon", &["Pok"]),
        ("ReSlot", &["Resident Evil"]),
        ("Sims1", &["The Sims (2000)"]),
        ("Torchlight1", &["Torchlight"]),
        ("Torchlight2", &["Torchlight II"]),
        ("X-COM: UFO Defense and Terror from the Deep (original saves)", &["X-COM"]),
        ("YakuzaDe", &["Like a Dragon", "Yakuza"]),
    ];

    /// Screens that open saves a game does not keep anywhere on its own: the file is exported or
    /// picked by hand.
    const NO_FIXED_PLACE: &[&str] = &[];

    /// Every game with a screen has at least one place the finder looks in, and every place is
    /// written the way the finder reads it (relative to its base, never a full path).
    #[test]
    fn every_screen_has_a_save_location() {
        let screens: Vec<String> = include_str!("../tests/screen-samples.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| l.split('\t').next().unwrap_or("").to_string())
            .collect();
        let mut lost = vec![];
        for screen in &screens {
            if NO_FIXED_PLACE.contains(&screen.as_str()) {
                continue;
            }
            let key = norm(screen);
            let words: Vec<&str> = SCREEN_ALIASES.iter().find(|(n, _)| n == screen).map(|(_, w)| w.to_vec()).unwrap_or_default();
            let hit = GAMES.iter().any(|g| {
                let name = norm(g.name);
                let by_name = key.len() > 3 && (name.contains(&key) || key.contains(&name));
                (by_name || words.iter().any(|w| g.name.contains(w))) && !g.places.is_empty() && !g.patterns.is_empty()
            });
            if !hit {
                lost.push(screen.clone());
            }
        }
        assert!(lost.is_empty(), "screens with no catalog entry (add one to GAMES, or a word to SCREEN_ALIASES): {lost:?}");
    }

    #[test]
    fn places_are_relative_and_plausible() {
        for g in GAMES {
            for (base, rel) in g.places {
                assert!(!rel.starts_with(['\\', '/']) && !rel.contains(':') && !rel.contains('%') && !rel.contains('<'), "{}: place `{rel}` must be relative to its base", g.name);
                let first = rel.split(['\\', '/']).next().unwrap_or("").to_lowercase();
                // Starting a place with the base's own name looks in a folder that does not exist.
                let own = match base {
                    Documents => "documents",
                    AppData => "appdata",
                    LocalAppData => "localappdata",
                    SavedGames => "saved games",
                    LocalLow => "locallow",
                    _ => "\0",
                };
                assert!(first != own, "{}: place `{rel}` repeats its base", g.name);
                if !matches!(base, SteamGame(_) | SteamUser(_) | UnityPrefs | GamePass(_)) {
                    assert!(!rel.is_empty(), "{}: empty place", g.name);
                }
            }
        }
    }

    /// Research aid: lists what's found for every game in the catalog.
    #[test]
    #[ignore]
    fn find_on_this_computer() {
        for g in GAMES {
            let f = find(g);
            println!("{}: {} saves {:?}", g.name, f.len(), f.iter().take(2).map(|x| x.path.display().to_string()).collect::<Vec<_>>());
        }
    }
}

/// How far the editor goes with a game, for the badge in Select game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    /// A screen of its own (character, inventory…).
    Screen,
    /// Every value listed by name (Values and Tree).
    Values,
    /// Hex view and value search only.
    Hex,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Screen, Level::Values, Level::Hex];

    pub fn label(self) -> &'static str {
        match self {
            Level::Screen => crate::i18n::tr("Screen"),
            Level::Values => crate::i18n::tr("Values"),
            Level::Hex => crate::i18n::tr("Hex"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Level::Screen => crate::i18n::tr("Has a screen of its own for this game"),
            Level::Values => crate::i18n::tr("Its values are listed by name in Values and Tree"),
            Level::Hex => crate::i18n::tr("Opens in the hex view: find a number you know with Value search, then change it"),
        }
    }
}

pub fn level(g: &GameInfo) -> Level {
    let s = g.support.to_lowercase();
    if s.starts_with("game screen") {
        Level::Screen
    } else if s.starts_with("hex") || (s.contains("value search") && !s.contains("tree") && !s.contains("values")) {
        Level::Hex
    } else {
        Level::Values
    }
}

#[cfg(test)]
mod level_tests {
    #[test]
    #[ignore]
    fn dump_levels() {
        for g in super::GAMES {
            if super::level(g) != super::Level::Screen {
                println!("{:?}\t{}\t{}", super::level(g), g.name, g.support);
            }
        }
    }

    #[test]
    fn every_level_used() {
        for l in super::Level::ALL {
            assert!(super::GAMES.iter().any(|g| super::level(g) == l), "{l:?}");
        }
    }
}

#[cfg(test)]
mod console_tests {
    use super::*;

    #[test]
    fn consoles_are_read_from_the_name() {
        assert_eq!(consoles_of("Tekken (PlayStation)"), ["PlayStation"]);
        assert_eq!(consoles_of("Kingdom Hearts II (PlayStation 2)"), ["PlayStation 2"]);
        assert_eq!(consoles_of("PlayStation 2 memory cards (PCSX2)"), ["PlayStation 2"]);
        assert_eq!(consoles_of("PlayStation memory cards (emulators)"), ["PlayStation"]);
        assert_eq!(consoles_of("Mario Kart 7 (3DS, decrypted saves)"), ["3DS"]);
        assert_eq!(consoles_of("The Legend of Zelda: Ocarina of Time (N64 and GameCube saves)"), ["N64", "GameCube"]);
        assert_eq!(consoles_of("Chrono Trigger (SNES, emulator saves)"), ["SNES"]);
        assert_eq!(consoles_of("Super Smash Bros. Ultimate (Switch)"), ["Switch"]);
        assert_eq!(consoles_of("Wii U game (Wii U)"), ["Wii U"]);
        assert!(consoles_of("Skyrim (Special / Anniversary Edition)").is_empty());
        assert!(consoles_of("Borderlands 2").is_empty());
        assert!(consoles_of("Red Dead Redemption (PC; the PS4 and Switch release uses the same format)").is_empty());
        for g in GAMES {
            for c in consoles_of(g.name) {
                assert!(CONSOLES.iter().any(|(n, _)| *n == c));
            }
        }
    }
}

/// The PC and console game counts as shown to people, each rounded down to ten.
pub fn shown_counts() -> (usize, usize) {
    static COUNTS: std::sync::OnceLock<(usize, usize)> = std::sync::OnceLock::new();
    *COUNTS.get_or_init(|| {
        let console = GAMES.iter().filter(|g| !consoles_of(g.name).is_empty()).count();
        ((GAMES.len() - console) / 10 * 10, console / 10 * 10)
    })
}

/// "1500+ PC games and 200+ console games".
pub fn count_label() -> String {
    let (pc, console) = shown_counts();
    format!("{pc}+ PC games and {console}+ console games")
}
