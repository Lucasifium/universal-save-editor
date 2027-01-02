//! The words of the header card, the same on every screen: the game's name, one line on what can
//! be edited, and a folded line with the place of the file. What a screen gives as its own title
//! (the character, the company, the save's name) goes beside the title with the other facts.

use super::{Game, GameCtx};
use crate::i18n::{tr, tr_any, tx};
use eframe::egui::{self, Ui};

/// The game's name and the line under it, for a screen that gives its own title.
const ABOUT: &str = "game_header_about";
/// The place the screen itself names.
const PLACE: &str = "game_header_place";
/// The game whose save folder the open file is in.
const BY_FOLDER: &str = "game_header_by_folder";

/// The facts of a save are cut to this many letters; the rest shows on hover.
const FACT_MOST: usize = 44;

/// Set by the window before it draws a screen: the game the file's folder belongs to.
pub fn set_game_by_folder(ctx: &egui::Context, name: Option<&'static str>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(BY_FOLDER), name));
}

/// What the header card of `game` says, kept for the `hero` its screen draws.
pub(super) fn begin(ctx: &egui::Context, game: Game, cx: &GameCtx) {
    let about = about(game, cx, ctx.data(|d| d.get_temp::<Option<&'static str>>(egui::Id::new(BY_FOLDER))).flatten());
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(ABOUT), about);
        d.remove_temp::<&'static str>(egui::Id::new(PLACE));
    });
}

/// Where the screen says its file is, in the language in use.
pub(super) fn set_place(ctx: &egui::Context, place: &'static str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(PLACE), place));
}

pub(super) struct Words {
    pub title: String,
    pub line: String,
    /// The save's own name and what it says about itself.
    save: Option<(String, String)>,
}

/// The header card's words, from what a screen calls itself.
pub(super) fn words(ui: &Ui, title: &str, subtitle: &str) -> Words {
    let Some((game, line)) = ui.ctx().data(|d| d.get_temp::<Option<(String, &'static str)>>(egui::Id::new(ABOUT))).flatten() else {
        return Words { title: title.to_string(), line: tr_any(subtitle).to_string(), save: None };
    };
    // The game's name needn't stand there twice.
    let of_game = |s: &str| {
        let (g, s) = (game.to_lowercase(), s.to_lowercase());
        // "XCOM" for "XCOM: Enemy Unknown", "Knights of the Old Republic" for "Star Wars: Knights of...".
        g == s || g.strip_suffix(&s).is_some_and(|r| r.ends_with(": ")) || g.strip_prefix(&s).is_some_and(|r| r.starts_with([':', ' ']))
    };
    let own = |s: &str| !s.is_empty() && !of_game(s);
    let said: Vec<&str> = tr_any(subtitle).split("  \u{00B7}  ").map(str::trim).filter(|s| own(s)).collect();
    let save = (if own(title) { title } else { "" }.to_string(), said.join("  \u{00B7}  "));
    Words { title: game, line: tr_any(line).to_string(), save: Some(save).filter(|(t, s)| !(t.is_empty() && s.is_empty())) }
}

impl Words {
    /// The save's own name and what it says, as one more fact: caption and value.
    pub fn fact(&self, time_shown: bool) -> Option<(String, String)> {
        let (name, said) = self.save.as_ref()?;
        let said = if time_shown { crate::play_time::left_out(said) } else { said.clone() };
        match (name.as_str(), said.as_str()) {
            ("", "") => None,
            (v, "") | ("", v) => Some((tr("This save").to_string(), v.to_string())),
            (n, v) => Some((n.to_string(), v.to_string())),
        }
    }
}

/// A fact cut to fit beside the title: caption, value, and all of it as the hover text.
pub(super) fn beside((caption, value): &(String, String)) -> (String, String, String) {
    let cut = |s: &str| if s.chars().count() > FACT_MOST { s.chars().take(FACT_MOST - 1).collect::<String>().trim_end().to_string() + "\u{2026}" } else { s.to_string() };
    let (c, v) = (cut(caption), cut(value));
    let tip = if c == *caption && v == *value { String::new() } else { format!("{caption}\n{value}") };
    (c, v, tip)
}

/// The place of the save, if the screen or the list of games has one.
fn place(ui: &Ui, title: &str) -> Option<String> {
    let (own, folder) = ui.ctx().data(|d| (d.get_temp::<&'static str>(egui::Id::new(PLACE)), d.get_temp::<Option<&'static str>>(egui::Id::new(BY_FOLDER)).flatten()));
    own.map(str::to_string).or_else(|| listed(folder, title))
}

pub(super) fn has_place(ui: &Ui, title: &str) -> bool {
    place(ui, title).is_some()
}

/// "Where is this file?", folded: opens to the place of the save, and the `facts` under it.
pub(super) fn place_line(ui: &mut Ui, title: &str, facts: &str) {
    let Some(place) = place(ui, title) else { return };
    let head = crate::theme::caption(tr("Where is this file?")).color(super::caption_color(ui));
    egui::CollapsingHeader::new(head).id_salt("header_place").show(ui, |ui| {
        ui.label(place); // i18n-ok: already translated
        if !facts.is_empty() {
            ui.label(crate::theme::caption(facts).color(super::caption_color(ui)));
        }
    });
}

/// Titles the list of games has more than one entry for, or has under a longer name.
const LISTED_AS: &[(&str, &str)] = &[
    ("Dark Souls", "Dark Souls Remastered"),
    ("Minecraft", "Minecraft (Java Edition)"),
    ("Civilization VII", "Sid Meier's Civilization VII"),
    ("Final Fantasy VII", "Final Fantasy VII (2013 Steam)"),
    ("Final Fantasy X", "Final Fantasy X / X-2 HD Remaster"),
    ("Final Fantasy X-2", "Final Fantasy X / X-2 HD Remaster"),
    ("Persona 4", "Persona 4 (PlayStation 2)"),
    ("God of War", "God of War (2018)"),
    ("Death Stranding", "Death Stranding (Director's Cut)"),
    ("Titan Quest", "Titan Quest Anniversary Edition"),
    ("Fallout", "Fallout (1997)"),
    ("Deus Ex", "Deus Ex (2000)"),
    ("Neverwinter Nights", "Neverwinter Nights: Enhanced Edition"),
    ("Planescape: Torment (Enhanced Edition)", "Planescape: Torment: Enhanced Edition"),
    ("Half-Life", "Half-Life / Opposing Force / Blue Shift"),
    ("Golden Sun", "Golden Sun (GBA, emulator saves)"),
    ("The Sims", "The Sims (2000) / The Sims Legacy Collection"),
];

/// The folder and file names the list of games has for the game.
fn listed(folder: Option<&str>, title: &str) -> Option<String> {
    let games = crate::games::GAMES;
    // "Dark Souls" stands in the list as "Dark Souls Remastered" and "Dark Souls: Prepare to Die Edition".
    let longer = |n: &str| n.strip_prefix(title).is_some_and(|r| r.starts_with([' ', ':', '/']));
    let named = |n: &str| games.iter().find(|g| g.name == n);
    let other = LISTED_AS.iter().find(|(t, _)| *t == title).map(|(_, n)| *n);
    let g = named(title).or_else(|| named(folder?)).or_else(|| named(other?)).or_else(|| {
        let mut all = games.iter().filter(|g| longer(g.name));
        all.next().filter(|_| all.next().is_none())
    })?;
    let (folder, files) = (crate::games::folder_text(g), crate::games::files_text(g));
    let lines = [(tr("Folder"), folder), (tr("Files"), files)];
    let lines: Vec<String> = lines.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| crate::i18n::labelled(k, v)).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The game's name and what its screen edits. `None` for the screens that say it themselves.
fn about(game: Game, cx: &GameCtx, folder: Option<&'static str>) -> Option<(String, &'static str)> {
    let kind = cx.tree.map(|t| t.kind_name.as_str()).unwrap_or_default();
    let kind = [" save (binary)", " character", " save"].iter().find_map(|e| kind.strip_suffix(e)).unwrap_or(kind);
    let named = |paths: &[&str], other: &str| paths.iter().find_map(|p| cx.text(p)).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| other.to_string());
    let has = |p: &str| cx.get(p).is_some();
    // Engines many games share: the folder may tell which game it is.
    let made_with = |engine: &str| folder.unwrap_or(engine).to_string();
    let of_kind = |other: &str| if kind.is_empty() { other.to_string() } else { kind.to_string() };
    Some(match game {
        Game::Simple(_) => return None,
        Game::EldenRing => ("Elden Ring".into(), tx("Runes, attributes, items, weapons, spells, flasks, and bonfires.")),
        Game::DarkSouls3 => ("Dark Souls III".into(), tx("Souls, attributes, items, spells, and bonfires.")),
        Game::DarkSouls2 => ("Dark Souls II".into(), tx("Souls, attributes, items, spells, and bonfires.")),
        Game::DarkSouls1 => ("Dark Souls".into(), tx("Souls, humanity, attributes, items, spells, and bonfires.")),
        Game::Sekiro => ("Sekiro: Shadows Die Twice".into(), tx("Skill points, items, attack, and new game plus.")),
        Game::Terraria => ("Terraria (characters)".into(), tx("Life, mana, upgrades, inventory, equipment, and storage.")),
        Game::TerrariaWorld => ("Terraria (worlds)".into(), tx("Chests, signs, town NPCs, map, and world settings.")),
        Game::Pokemon => (of_kind("Pok\u{00E9}mon"), tx("Money, items, Pokémon, moves, and stats.")),
        Game::InfiniteFusion => ("Pok\u{00E9}mon Infinite Fusion".into(), tx("Money, coins, badges, Pokémon, items, and difficulty.")),
        Game::Essentials => (made_with("Pok\u{00E9}mon Essentials"), tx("Money, coins, badges, Pokémon, and items.")),
        Game::Bethesda if kind.starts_with("Fallout") => (of_kind("Fallout 4"), tx("Caps, S.P.E.C.I.A.L., perks, items, and statistics.")),
        Game::Bethesda => (of_kind("Skyrim"), tx("Gold, dragon souls, attributes, skills, perks, items, and statistics.")),
        Game::Hades if has("/GameState/Resources/MemPointsCommon") || has("/GameState/Resources/MetaCurrency") => ("Hades II".into(), tx("Resources, weapons, arcana, keepsakes, vows, and familiars.")),
        Game::Hades => ("Hades".into(), tx("Resources, weapons, keepsakes, relationships, fish, and upgrades.")),
        Game::Stardew => ("Stardew Valley".into(), tx("Gold, energy, skills, friendships, backpack, recipes, and collections.")),
        Game::Minecraft => ("Minecraft".into(), tx("Health, experience, items, enchantments, position, world settings, and game rules.")),
        Game::MinecraftBedrock => ("Minecraft (Bedrock)".into(), tx("Health, experience, items, world settings, and game rules.")),
        Game::Balatro => ("Balatro".into(), tx("Money, jokers, and cards.")),
        Game::BalatroMeta => ("Balatro".into(), tx("Jokers, decks, cards, and vouchers.")),
        Game::HollowKnight => ("Hollow Knight".into(), tx("Geo, masks, charms, abilities, spells, maps, and stations.")),
        Game::Silksong => ("Hollow Knight: Silksong".into(), tx("Rosaries, shell shards, masks, silk, abilities, crests, tools, and items.")),
        Game::SlayTheSpire => ("Slay the Spire".into(), tx("Gold, HP, deck, relics, and potions.")),
        Game::Isaac => ("The Binding of Isaac: Rebirth".into(), tx("Counters, achievements, collectibles, challenges, and completion marks.")),
        Game::RpgMaker => (made_with("RPG Maker"), tx("Gold, party, characters, items, variables, and switches.")),
        Game::Onimusha => ("Onimusha: Way of the Sword".into(), tx("Red souls, health, items, and charms.")),
        Game::Paradox if kind.starts_with("Stellaris") => (of_kind("Stellaris"), tx("Resources, leaders, research, systems, and empire name.")),
        Game::Paradox if kind.starts_with("Hearts of Iron") => (of_kind("Hearts of Iron IV"), tx("Political power, stability, war support, fuel, research, and commanders.")),
        Game::Paradox if kind == "Europa Universalis III" => (of_kind(""), tx("Treasury, prestige, stability, manpower, inflation, and war exhaustion.")),
        Game::Paradox if kind == "Europa Universalis IV" => (of_kind(""), tx("Treasury, monarch power, prestige, stability, manpower, and ruler.")),
        Game::Paradox if kind == "Europa Universalis V" => (of_kind(""), tx("Gold, manpower, stability, prestige, estate satisfaction, and ruler.")),
        Game::Paradox if kind == "Crusader Kings II" => (of_kind(""), tx("Money, prestige, piety, and attributes.")),
        Game::Paradox if kind == "Crusader Kings III" => (of_kind(""), tx("Gold, prestige, piety, renown, skills, health, and traits.")),
        Game::Paradox if kind == "Victoria 3" => (of_kind(""), tx("Treasury, investment pool, infamy, and technology.")),
        Game::Paradox if kind.starts_with("Imperator") => (of_kind(""), tx("Gold, manpower, political influence, stability, technology, and ruler.")),
        Game::Paradox => (of_kind("Paradox"), tx("Country and resources.")),
        Game::RimWorld => ("RimWorld".into(), tx("Skills, research, silver, and resources.")),
        Game::Subnautica if has("/Player") => (named(&["/Game"], "Subnautica"), tx("Health, food, water, oxygen, items, and blueprints.")),
        Game::Subnautica => (if has("/userName") { "Subnautica: Below Zero" } else { "Subnautica" }.into(), tx("Game mode.")),
        Game::Enshrouded => ("Enshrouded".into(), tx("Level, weapons, armor, durability, and items.")),
        Game::SevenDays => ("7 Days to Die".into(), tx("Level, skill points, health, attributes, perks, and items.")),
        Game::Zomboid => ("Project Zomboid".into(), tx("Health, needs, skills, traits, kills, and weight.")),
        Game::DysonSphere => ("Dyson Sphere Program".into(), tx("Soil pile, items, and storage.")),
        Game::Ark => ("ARK: Survival Evolved".into(), tx("Levels, inventory, tamed creatures, storage, and engrams.")),
        Game::Farming => {
            let line = if has("/farmlands") {
                tx("Which land your farm owns.")
            } else if has("/placeables") {
                tx("Animals, and what is stored in your buildings.")
            } else if has("/items") {
                tx("What is stored in your buildings, bales and pallets.")
            } else {
                tx("Wear, dirt, age and fuel of your machines.")
            };
            (made_with("Farming Simulator"), line)
        }
        Game::CoreKeeper => ("Core Keeper".into(), tx("Items, equipment, skills, talents, and Ancient Coins.")),
        Game::Astroneer => ("Astroneer".into(), tx("Research points, resources, backpack, and items.")),
        Game::OxygenNotIncluded => ("Oxygen Not Included".into(), tx("Duplicants, skills, attributes, and geysers.")),
        Game::GreenHell => ("Green Hell".into(), tx("Sanity, condition, skills, and statistics.")),
        Game::ReSlot => (made_with("Resident Evil Requiem"), tx("Health, money, items, ammo, and save count.")),
        Game::Hogwarts => ("Hogwarts Legacy".into(), tx("Level, difficulty, and name.")),
        Game::HogwartsDb => ("Hogwarts Legacy".into(), tx("Gold, experience, talent points, resources, and talents.")),
        Game::RenPy => (made_with("Ren'Py"), tx("Numbers, flags, texts, and lists.")),
        Game::SugarCube => (made_with("Twine"), tx("Numbers, flags, texts, and lists.")),
        Game::Tyrano => (made_with("TyranoScript"), tx("Numbers, flags, texts, and lists.")),
        Game::Naninovel => (made_with("Naninovel"), tx("Numbers, flags, texts, and lists.")),
        Game::MassEffect => (named(&["/Save/Game"], "Mass Effect"), tx("Level, experience, talent points, resources, weapons, squad, powers, and story.")),
        Game::Xcom => ("XCOM: Enemy Unknown".into(), tx("Money, soldiers, storage, staff, and panic.")),
        Game::Xcom2 if has("/Edition") => ("XCOM: Chimera Squad".into(), tx("Agents, rank, kills, missions, and stats.")),
        Game::Xcom2 => ("XCOM 2".into(), tx("Resources, soldiers, rank, stats, abilities, and equipment.")),
        Game::Civ5 => ("Civilization V".into(), tx("Gold, turn, victory conditions, and options.")),
        Game::Civ6 => ("Civilization VI".into(), tx("Gold, civilizations, and settings.")),
        Game::Civ7 => ("Civilization VII".into(), tx("Gold, influence, and civilizations.")),
        Game::Diablo2 => ("Diablo II".into(), tx("Level, gold, attributes, skills, waypoints, quests, and items.")),
        Game::Diablo2Stash => ("Diablo II".into(), tx("Gold and items.")),
        Game::Pathfinder => (if has("/player/Corruption") || has("/player/m_LeadersManager") { "Pathfinder: Wrath of the Righteous" } else { "Pathfinder: Kingmaker" }.into(), tx("Money, ability scores, experience, feats, spells, and inventory.")),
        Game::Ff7 => ("Final Fantasy VII".into(), tx("Gil, GP, characters, items, materia, and chocobos.")),
        Game::Ff7Remake => (named(&["/Game"], "Final Fantasy VII Remake"), tx("Gil, party, weapons, materia, and items.")),
        Game::Ff9 => ("Final Fantasy IX".into(), tx("Gil, characters, abilities, items, and records.")),
        Game::DyingLight2 => ("Dying Light 2".into(), tx("Money, health, and skills.")),
        Game::DyingLight => ("Dying Light".into(), tx("Money, skill trees, weapons, ammo, and crafting parts.")),
        Game::Witcher3 => ("The Witcher 3".into(), tx("Crowns, level, skill points, gear, inventory, and Gwent.")),
        Game::Cyberpunk => ("Cyberpunk 2077".into(), tx("Money, attributes, skills, perks, and inventory.")),
        Game::Kenshi => ("Kenshi".into(), tx("Money, relations, and research.")),
        Game::KenshiSquad => ("Kenshi".into(), tx("Attributes, skills, health, and items.")),
        Game::Palworld => ("Palworld".into(), tx("Technology points and records.")),
        Game::PalworldWorld => ("Palworld".into(), tx("Players, Pals, items, and stats.")),
        Game::P3r => ("Persona 3 Reload".into(), tx("Yen, Personas, Social Links, social stats, skills, items, and difficulty.")),
        Game::P4g => (if has("/Items/Skill cards") { "Persona 4 Golden" } else { "Persona 4" }.into(), tx("Yen, Personas, Social Links, social stats, skills, and items.")),
        Game::P5r => ("Persona 5 Royal".into(), tx("Money, Personas, confidants, social stats, skills, and items.")),
        Game::P5s => ("Persona 5 Strikers".into(), tx("Money, Personas, skills, items, and BOND.")),
        Game::Ffx => ("Final Fantasy X".into(), tx("Gil, characters, abilities, equipment, items, and Monster Arena.")),
        Game::Ffx2 => ("Final Fantasy X-2".into(), tx("Gil, items, dresspheres, garment grids, and abilities.")),
        Game::Metro => (named(&["/Game"], "Metro"), tx("Military-grade rounds and ammo.")),
        Game::Yakuza0 => ("Yakuza 0".into(), tx("Money, CP, items, weapons, gear, pocket circuit parts, and crafting materials.")),
        Game::Kiwami => ("Yakuza Kiwami".into(), tx("Money and experience.")),
        Game::YakuzaDe if super::infinite_wealth::is_wealth(cx.root) || super::infinite_wealth::is_pirate(cx.root) => (named(&["/base/m_title"], "Like a Dragon"), tx("Money, level, jobs, bonds, Sujimon, and best scores.")),
        Game::YakuzaDe => (named(&["/base/m_title"], if has("/mg_spearfishing") { "Yakuza 6: The Song of Life" } else { "Yakuza" }), tx("Money, level, HP, and experience.")),
        Game::Ffxv => ("Final Fantasy XV".into(), tx("Gil, ability points, medals, and items.")),
        Game::Ff16 => ("Final Fantasy XVI".into(), tx("Gil, ability points, items, and materials.")),
        Game::DeathStranding1 => ("Death Stranding".into(), tx("Likes, materials, and facilities.")),
        Game::DeathStranding2 => ("Death Stranding 2: On the Beach".into(), tx("Likes, materials, and facilities.")),
        Game::Andromeda => ("Mass Effect: Andromeda".into(), tx("Credits, level, skill points, squad, and resources.")),
        Game::Inquisition => ("Dragon Age: Inquisition".into(), tx("Gold, power, influence, perk points, experience, and materials.")),
        Game::Gow2018 => ("God of War".into(), tx("Hacksilver, experience, resources, and equipment.")),
        Game::GowRagnarok => ("God of War Ragnar\u{00F6}k".into(), tx("Hacksilver, health, experience, resources, and equipment levels.")),
        Game::Cairn => ("Cairn".into(), tx("Backpack, items, and condition.")),
        Game::Borderlands => (of_kind("Borderlands 2"), tx("Level, skill points, money, ammo, gear, and bank.")),
        Game::Borderlands3 => ("Borderlands 3".into(), tx("Level, skill points, money, Eridium, ammo, gear, and bank.")),
        Game::Wonderlands => ("Tiny Tina's Wonderlands".into(), tx("Level, skill points, gold, hero stats, ammo, gear, and bank.")),
        Game::TruckSim => (made_with(tr("Truck simulator profile")), tx("Money, loan, experience, skills, vehicles, and garages.")),
        Game::Mgsv => ("Metal Gear Solid V: The Phantom Pain".into(), tx("GMP, staff, resources, research, heroism, and demon points.")),
        Game::TotalWar => (made_with("Total War"), tx("Treasury.")),
        Game::GrimDawn => ("Grim Dawn".into(), tx("Money, level, attributes, skills, items, and faction reputation.")),
        Game::TitanQuest => ("Titan Quest".into(), tx("Money, level, attributes, skills, kills, and deaths.")),
        Game::Torchlight1 => ("Torchlight".into(), tx("Gold, level, stats, health, mana, potions, and scrolls.")),
        Game::Torchlight2 => ("Torchlight II".into(), tx("Gold, level, fame, stats, health, mana, and items.")),
        Game::Fallout12 => (named(&["/Save/Game"], "Fallout"), tx("S.P.E.C.I.A.L., level, skills, traits, perks, bottle caps, and items.")),
        Game::DeusEx => ("Deus Ex".into(), tx("Credits, skill points, health, ammo, skills, augmentations, and items.")),
        Game::Kotor if has("/Party/Credits") => (named(&["/Save/Game"], "Star Wars: Knights of the Old Republic"), tx("Credits, experience, influence, components, and chemicals.")),
        Game::Kotor => (named(&["/Save/Game"], "Star Wars: Knights of the Old Republic"), tx("Credits, experience, attributes, skills, feats, force powers, and items.")),
        Game::Nwn => (of_kind("Neverwinter Nights"), tx("Gold, experience, ability scores, hit points, alignment, skills, and items.")),
        Game::Infinity => (match cx.tree.map(|t| t.kind_name.as_str()) { Some(crate::fmt::infinity::KIND_V11) => tr("Baldur's Gate (original edition)"), Some(crate::fmt::infinity::KIND_V21) => tr("Baldur's Gate II (original edition)"), Some(crate::fmt::infinity::KIND_IWD) => tr("Icewind Dale (original edition)"), _ => folder.unwrap_or(tr("Baldur's Gate / Icewind Dale (Enhanced Edition)")) }.into(), tx("Gold, reputation, experience, hit points, abilities, items, and global variables.")),
        Game::Torment => ("Planescape: Torment (Enhanced Edition)".into(), tx("Coppers, experience, level, hit points, abilities, and items.")),
        Game::DragonAge => (if has("/Player/Ability points") { "Dragon Age II" } else { "Dragon Age: Origins" }.into(), tx("Money, level, experience, attributes, approval, and backpack.")),
        Game::HalfLife | Game::HalfLife2 if cx.text("/Save/Game").is_some_and(|g| g.ends_with("Alyx")) => ("Half-Life: Alyx".into(), tx("Health, resin, and ammo.")),
        Game::HalfLife | Game::HalfLife2 => (named(&["/Save/Game"], "Half-Life"), tx("Health, armor, ammo, and weapons.")),
        Game::Undertale => ("Undertale".into(), tx("Gold, stats, items, equipment, phone, and kills.")),
        Game::Deltarune => ("Deltarune".into(), tx("Dark dollars, stats, equipment, spells, and items.")),
        Game::VampireSurvivors => ("Vampire Survivors".into(), tx("Coins, power-ups, golden eggs, characters, weapons, and relics.")),
        Game::Brotato => ("Brotato".into(), tx("Characters, weapons, items, materials, level, and stats.")),
        Game::Inscryption => ("Inscryption".into(), tx("Cards, decks, items, currency, and lives.")),
        Game::Noita => ("Noita".into(), tx("Gold, health, wands, spells, and flasks.")),
        Game::DeadCells => ("Dead Cells".into(), tx("Runes, Boss Stem Cells, blueprints, outfits, and statistics.")),
        Game::DarkestDungeon => ("Darkest Dungeon".into(), tx("Heirlooms, trinkets, heroes, quirks, skills, and upgrades.")),
        Game::DarkestDungeon2 => ("Darkest Dungeon II".into(), tx("Candles of Hope, relics, torch, inventory, health, and stress level.")),
        Game::Octopath => (if kind.ends_with("II") { "Octopath Traveler II" } else { "Octopath Traveler" }.into(), tx("Money, level, equipment, job skills, and items.")),
        Game::LastEpoch => ("Last Epoch".into(), tx("Level, experience, passives, skills, and items.")),
        Game::Dos2 => (named(&["/Save/Game"], "Divinity: Original Sin 2"), tx("Gold, attributes, abilities, talents, experience, and items.")),
        Game::Bg3 => ("Baldur's Gate 3".into(), tx("Gold, ability scores, hit points, items, and flags.")),
        Game::Wasteland3 => ("Wasteland 3".into(), tx("Money, level, attributes, skills, items, and faction reputation.")),
        Game::Valheim => ("Valheim".into(), tx("Health, stamina, skills, items, and appearance.")),
        Game::GoldenSun => (of_kind("Golden Sun"), tx("Coins, level, experience, stats, items, and Djinn.")),
        Game::Starbound => ("Starbound".into(), tx("Items, currencies, techs, recipes, ship, health, and food.")),
        Game::Expedition33 => ("Clair Obscur: Expedition 33".into(), tx("Gold, level, attribute points, weapons, and items.")),
        Game::Phasmophobia => ("Phasmophobia".into(), tx("Money, level, prestige, items, and statistics.")),
        Game::LethalCompany if !has("/GroupCredits") => ("Lethal Company".into(), tx("Rank and experience.")),
        Game::LethalCompany => ("Lethal Company".into(), tx("Credits, profit quota, deadline, ship upgrades, and statistics.")),
        Game::Repo => ("R.E.P.O.".into(), tx("Money, lives, health, upgrades, and items.")),
        Game::Fallout3Nv => (named(&["/Character/Game"], "Fallout 3"), tx("Bottle caps, experience, karma, S.P.E.C.I.A.L., skills, perks, and items.")),
        Game::Nier => ("NieR:Automata".into(), tx("Money, experience, items, weapons, and plug-in chips.")),
        Game::WorldOfHorror => ("World of Horror".into(), tx("Achievements, endings, events, unlocks, and settings.")),
        Game::Sims1 => ("The Sims".into(), tx("Funds, friends, skills, and personality.")),
        Game::Sims2 => ("The Sims 2".into(), tx("Funds, skills, personality, and job performance.")),
        Game::Sims3 => ("The Sims 3".into(), tx("Funds, needs, skills, celebrity, and job performance.")),
        Game::Sims4 => ("The Sims 4".into(), tx("Funds, needs, skills, traits, and career levels.")),
        Game::DeadRising => ("Dead Rising".into(), tx("Level, PP, and stats.")),
        Game::DeadRising2 => (if cx.tree.is_some_and(|t| t.kind_name.contains("Off the Record")) { "Dead Rising 2: Off the Record" } else { "Dead Rising 2" }.into(), tx("Level, PP, money, and stats.")),
        Game::LegoBatman => ("LEGO Batman: Legacy of the Dark Knight".into(), tx("Studs, WayneTech Chips, and play time.")),
        Game::PlanetCrafter => ("The Planet Crafter".into(), tx("Terra tokens, health, settings, blueprints, and items.")),
        Game::Satisfactory => ("Satisfactory".into(), tx("Items, storage, milestones, research, and recipes.")),
        Game::FfResonance => ("Final Fantasy Resonance".into(), tx("Gil, characters, visions, items, and artifacts.")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ui::simple;

    /// The lines of the screens with code of their own, as written in `about`.
    fn own_lines() -> Vec<String> {
        let code = include_str!("header.rs").split("#[cfg(test)]").next().unwrap();
        code.split("tx(\"").skip(1).filter_map(|t| t.split_once("\")")).map(|(t, _)| t.replace("\\u{2019}", "'")).collect()
    }

    /// "save1.dat", "%APPDATA%" or "AppData\\Local": words that belong behind the fold.
    fn names_a_place(line: &str) -> bool {
        let file = |w: &str| {
            let w = w.trim_end_matches(['.', ',', ':', ')']);
            w.rsplit_once('.').is_some_and(|(_, e)| (2..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && e.starts_with(|c: char| c.is_ascii_lowercase()))
        };
        let variable = line.contains('\\') || line.split('%').skip(1).any(|t| t.starts_with(|c: char| c.is_ascii_uppercase()));
        variable || ["AppData", "Saved Games", "Documents", "userdata"].iter().any(|p| line.contains(p)) || line.split_whitespace().any(file)
    }

    #[test]
    fn a_header_has_one_short_line_and_no_folder_in_it() {
        let simple = simple::all().iter().map(|s| (s.name.to_string(), s.subtitle.to_string()));
        let all: Vec<_> = simple.chain(own_lines().into_iter().map(|l| ("header.rs".to_string(), l))).collect();
        let long: Vec<_> = all.iter().filter(|(_, l)| l.chars().count() > 120).collect();
        assert!(long.is_empty(), "cut these to about 110 letters: {long:#?}");
        let places: Vec<_> = all.iter().filter(|(_, l)| names_a_place(l)).collect();
        assert!(places.is_empty(), "file and folder names go in `place`: {places:#?}");
    }

    #[test]
    fn every_header_fits_the_window_in_every_language() {
        for lang in crate::i18n::LANGS {
            crate::i18n::set(Some(lang.code));
            for width in [1150.0_f32, 420.0] {
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                let mut wrong = vec![];
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 900.0))), ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let right = ui.max_rect().right() + 1.0;
                        for s in simple::all() {
                            let line = tr_any(s.subtitle);
                            let rows = ui.fonts(|f| f.layout(line.to_string(), crate::theme::font(crate::theme::size::BODY), egui::Color32::WHITE, ui.available_width() - 36.0).rows.len());
                            let most = if width > 1000.0 { 2 } else { 6 };
                            let r = ui.scope(|ui| {
                                ui.push_id(s.name, |ui| {
                                    set_place(ui.ctx(), tr(s.place));
                                    super::super::hero(ui, egui::Color32::GREEN, s.name, s.subtitle, |_| {});
                                    for t in [s.place, s.note] {
                                        ui.label(tr(t));
                                    }
                                });
                            });
                            if rows > most || r.response.rect.right() > right {
                                wrong.push(format!("{} ({rows} lines, {:.0} wide): {line}", s.name, r.response.rect.right()));
                            }
                        }
                    });
                });
                assert!(wrong.is_empty(), "{} at {width}: {wrong:#?}", lang.code);
            }
        }
        crate::i18n::set(Some("en"));
    }

    fn with_about(game: &str, title: &str, subtitle: &str) -> Words {
        crate::i18n::set(Some("en"));
        let ctx = egui::Context::default();
        let mut words = None;
        let _ = ctx.run(Default::default(), |ctx| {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(ABOUT), Some((game.to_string(), "Money and items."))));
            egui::CentralPanel::default().show(ctx, |ui| words = Some(super::words(ui, title, subtitle)));
        });
        words.unwrap()
    }

    #[test]
    fn the_save_s_own_name_stands_beside_the_game_s() {
        let w = with_about("Elden Ring", "Player", "Level 12  \u{00B7}  Elden Ring");
        assert_eq!((w.title.as_str(), w.line.as_str()), ("Elden Ring", "Money and items."));
        assert_eq!(w.fact(false), Some(("Player".into(), "Level 12".into())));
        // Only one of the two: captioned.
        assert_eq!(with_about("XCOM: Enemy Unknown", "XCOM", "3 soldier records").fact(false), Some(("This save".into(), "3 soldier records".into())));
        // Nothing but the game's name: no fact.
        assert_eq!(with_about("Star Wars: Knights of the Old Republic", "Knights of the Old Republic", "").fact(false), None);
        // A long one is cut, with all of it on hover.
        let (_, v, tip) = beside(&with_about("Kenshi", &"x".repeat(60), "").fact(false).unwrap());
        assert!(v.chars().count() == FACT_MOST && v.ends_with('\u{2026}') && tip.contains(&"x".repeat(60)));
    }

    #[test]
    fn the_list_of_games_names_the_folder_where_the_screen_does_not() {
        crate::i18n::set(Some("en"));
        let place = listed(None, "Stardew Valley").unwrap();
        assert!(place.contains("Folder: ") && place.contains("StardewValley"), "{place}");
        assert_eq!(listed(None, "No such game"), None);
        for (title, name) in LISTED_AS {
            assert!(crate::games::GAMES.iter().any(|g| g.name == *name), "{name}");
            assert!(listed(None, title).is_some(), "{title}");
        }
    }
}
