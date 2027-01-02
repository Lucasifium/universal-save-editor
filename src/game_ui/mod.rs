//! Game screens: a layout made for one game's save (a character sheet, an inventory
//! grid, a party of Pokémon…) on top of the same data the Values tab edits.
//!
//! Screens never change data themselves: like every other view they push
//! `(pointer, new value)` edits, which the app applies with undo, range checks,
//! dependent values (a level following attributes) and checksums.

mod arpg;
mod borderlands;
mod cult;
mod catalog;
mod cuphead;
pub(crate) mod balatro;
mod brotato;
mod inscryption;
mod noita;
pub(crate) mod limits;
mod unlocks;
mod vampire;
mod isaac;
mod ftl;
mod medieval_dynasty;
mod space;
mod worldbox;
mod ready_or_not;
mod wreckfest;
mod wwz;
mod jedi;
mod cotw;
mod rain_world;
mod necesse;
mod spire;
mod spire2;
mod tarkov;
mod gungeon;
mod hades;
mod team_cherry;
mod re_box;
mod cairn;
mod coop;
pub(crate) mod core_keeper;
pub mod crafting;
mod darkest;
mod dead_cells;
mod dead_rising;
mod dashboards;
pub(crate) mod dont_starve;
pub mod stardew;
mod deus_ex;
mod dragon_age;
mod fallout12;
mod fallout_shelter;
mod fromsoft;
mod souls;
pub mod minecraft;
mod golden_sun;
mod half_life;
mod indie;
mod infinity;
mod kenshi;
mod kotor;
mod larian;
mod last_epoch;
mod nwn;
mod lego;
mod long_rows;
mod lego_tcs;
mod xenoverse2;
mod octopath;
mod palworld;
mod enshrouded;
mod seven_days;
mod ark;
pub mod farming;
mod astroneer;
mod dyson_sphere;
mod paradox;
mod oni;
mod oni_map;
mod pathfinder;
mod planet_crafter;
pub mod nms;
mod satisfactory;
pub mod raft;
mod raft_items;
mod essentials_classic;
mod infinite_fusion;
mod pokemon;
mod expedition33;
mod fantasian;
mod ffr;
mod fallout3nv;
mod ff12;
mod ff16;
mod nier;
mod nioh2;
mod nightreign;
mod sims;
mod slime;
mod sotf;
mod screens2;
pub mod stellaris;
pub use screens2::STORY_BACKUP_REQUEST;

/// Temp-data keys of the screen find box: needle, current match, running count, last count.
pub const FIND_NEEDLE: &str = "game_find_needle";
pub const FIND_TARGET: &str = "game_find_target";
pub const FIND_SEEN: &str = "game_find_seen";
pub const FIND_COUNT: &str = "game_find_count";

/// Starts a frame of the screen find box.
/// Where [`GameCtx::label`] leaves a row's name for the editor of the same value.
fn label_id(p: &str) -> egui::Id {
    egui::Id::new(("game_row_label", p))
}

thread_local! {
    /// The labels the game screen has drawn beside its values, for the file they were drawn for,
    /// so the lists of changes name a value the way the screen does.
    static SHOWN: std::cell::RefCell<(std::path::PathBuf, HashMap<String, String>)> = Default::default();
    /// The values of that file it drew as a play time: where the time stands (its hours, for a
    /// value that holds the minutes) and what it counts in.
    static SHOWN_TIMES: std::cell::RefCell<HashMap<String, (String, play_time::Time)>> = Default::default();
}

/// Called before the screen is drawn for `file`: another file's labels are dropped.
pub fn labels_for(file: &std::path::Path) {
    SHOWN.with_borrow_mut(|(of, labels)| {
        if of != file {
            *of = file.to_path_buf();
            labels.clear();
            SHOWN_TIMES.with_borrow_mut(HashMap::clear);
        }
    });
}

/// Dropped when the file is read again or its values move, as a label may name an item that
/// is no longer there.
pub fn forget_labels() {
    SHOWN.with_borrow_mut(|(_, labels)| labels.clear());
    SHOWN_TIMES.with_borrow_mut(HashMap::clear);
}

/// The play time the value at `p` of `file` is part of, written out from `root`, if the game
/// screen drew it as one.
pub fn shown_time(file: &std::path::Path, p: &str, root: &Value) -> Option<String> {
    if !SHOWN.with_borrow(|(of, _)| of == file) {
        return None;
    }
    let (at, time) = SHOWN_TIMES.with_borrow(|times| times.get(p).cloned())?;
    play_time::shown(&time, root, root.pointer(&at)?)
}

pub(crate) fn note_time_shown(p: &str, time: &play_time::Time) {
    SHOWN_TIMES.with_borrow_mut(|times| {
        if times.get(p).is_some_and(|(at, t)| at == p && t == time) {
            return;
        }
        if let play_time::Time::Clock(m) = time {
            times.insert(m.clone(), (p.to_string(), time.clone()));
        }
        times.insert(p.to_string(), (p.to_string(), time.clone()));
    });
}

/// The label the game screen gave the value at `p` of `file`.
pub fn shown_label(file: &std::path::Path, p: &str) -> Option<String> {
    SHOWN.with_borrow(|(of, labels)| labels.get(p).filter(|_| of == file).cloned())
}

pub(crate) fn note_shown(p: &str, label: &str) {
    SHOWN.with_borrow_mut(|(_, labels)| {
        if !label.is_empty() && labels.get(p).map(String::as_str) != Some(label) {
            labels.insert(p.to_string(), label.to_string());
        }
    });
}

/// What a screen reader says for a value: the label drawn for it this frame, or else its field
/// name, from the last part of its path that isn't a number ("/hero/max_hp" is "max hp").
fn spoken_name(ui: &Ui, p: &str) -> String {
    if let Some((frame, label)) = ui.ctx().data(|d| d.get_temp::<(u64, String)>(label_id(p))) {
        if frame == ui.ctx().cumulative_pass_nr() {
            note_shown(p, &label);
            return label;
        }
    }
    let seg = p.rsplit('/').find(|s| !s.is_empty() && !s.bytes().all(|b| b.is_ascii_digit())).unwrap_or("value");
    seg.replace(['_', '-'], " ")
}

pub fn begin_find(ctx: &egui::Context, needle: &str, target: usize) {
    let previous = ctx.data(|d| d.get_temp::<usize>(egui::Id::new(FIND_SEEN))).unwrap_or(0);
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(FIND_COUNT), previous);
        d.insert_temp(egui::Id::new(FIND_NEEDLE), needle.trim().to_lowercase());
        d.insert_temp(egui::Id::new(FIND_TARGET), target);
        d.insert_temp(egui::Id::new(FIND_SEEN), 0usize);
    });
}

/// Whether the find box is in use: a long list then draws every row, so that all matches count.
fn finding(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<String>(egui::Id::new(FIND_NEEDLE))).is_some_and(|n| !n.is_empty())
}

/// A label that matches the find box gets a highlight, and the current match is scrolled to.
/// Call with the rectangle the label occupies.
pub fn find_mark(ui: &Ui, rect: egui::Rect, text: &str) {
    // A panel on a tab that isn't open is laid out out of sight: not a match to show or scroll to.
    if !ui.is_visible() {
        return;
    }
    let ctx = ui.ctx();
    let needle = ctx.data(|d| d.get_temp::<String>(egui::Id::new(FIND_NEEDLE))).unwrap_or_default();
    if needle.is_empty() || !text.to_lowercase().contains(&needle) {
        return;
    }
    let (target, index) = ctx.data_mut(|d| {
        let seen = d.get_temp::<usize>(egui::Id::new(FIND_SEEN)).unwrap_or(0);
        d.insert_temp(egui::Id::new(FIND_SEEN), seen + 1);
        (d.get_temp::<usize>(egui::Id::new(FIND_TARGET)).unwrap_or(0), seen)
    });
    let current = index == target;
    let color = if current { theme::fg(ui, theme::MODIFIED) } else { theme::fg(ui, theme::accent()) };
    ui.painter().rect_stroke(rect.expand(2.0), 0.0, egui::Stroke::new(if current { 2.0_f32 } else { 1.0 }, color));
    if current {
        // Scroll once per search / Next press, not on every frame.
        let key = format!("{needle}#{target}");
        let id = egui::Id::new("game_find_scrolled");
        if ctx.data(|d| d.get_temp::<String>(id)).as_deref() != Some(&key) {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
            ctx.data_mut(|d| d.insert_temp(id, key));
        }
    }
}

/// Temp-data key where a value's "Show in Tree" request (its pointer) is left for the app.
pub const SHOW_IN_TREE: &str = "show_in_tree_request";
pub mod simple;

/// Texts of the table-driven screens, for the translation check.
#[allow(dead_code)] // only the tests call it (the i18n scan stops at the first cfg(test))
pub fn spec_texts() -> Vec<&'static str> {
    let mut out = simple::texts();
    out.extend(crate::fmt::witcher3::group_names());
    out.extend(crate::fmt::dai::labels());
    #[cfg(not(target_arch = "wasm32"))]
    out.extend(crate::fmt::zomboid::labels());
    out
}

/// The names of the drop-downs and of the table rows of one data/games file, for the
/// translation tests.
#[cfg_attr(not(test), allow(dead_code))]
pub fn definition_words(text: &str) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    simple::definition_words(text)
}
mod starbound;
mod survival;
mod terraria;
mod terraria_world;
mod torment;
mod story;
mod totalwar;
mod trucks;
mod death_must_die;
mod heroes3;
mod nfsmw;
mod x4;
mod txr;
mod rct2;
mod mgsv;
mod mhrise;
mod tick_groups;
mod tunic;
mod outer_wilds;
mod kingdom_rush;
mod crosscode;
mod hyper_light;
mod messenger;
mod my_summer_car;
mod monster_train;
mod hellpoint;
mod evil_west;
mod nuclear_throne;
mod wasteland2;
mod into_the_breach;
mod minecraft_dungeons;
mod minecraft_dungeons_2;
mod momodora;
mod wizard_of_legend;
mod dave;
mod mortal_shell_2;
mod schedule1;
mod mhwilds;
mod ffpr;
mod roads;
mod rogue_trader;
pub mod rpgmaker;
mod woh;
mod workshop;
mod xc3;
mod infinite_wealth;
mod yakuza7;
#[cfg(not(target_arch = "wasm32"))]
mod zomboid;

use crate::i18n::{tr, tr_any, trf};
use crate::play_time;
pub(crate) use crate::tree::child as join;
use crate::theme;
use crate::tree::TreeDoc;
use crate::widgets;
use eframe::egui::{self, Color32, FontId, RichText, Sense, Ui};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Game {
    EldenRing,
    DarkSouls3,
    DarkSouls2,
    DarkSouls1,
    Sekiro,
    Terraria,
    TerrariaWorld,
    Pokemon,
    InfiniteFusion,
    /// Another fan game made with Pokémon Essentials.
    Essentials,
    Bethesda,
    Hades,
    Stardew,
    Minecraft,
    MinecraftBedrock,
    Balatro,
    BalatroMeta,
    HollowKnight,
    SlayTheSpire,
    Isaac,
    RpgMaker,
    Onimusha,
    Paradox,
    RimWorld,
    Subnautica,
    Enshrouded,
    SevenDays,
    Zomboid,
    DysonSphere,
    Ark,
    Farming,
    CoreKeeper,
    Astroneer,
    OxygenNotIncluded,
    GreenHell,
    ReSlot,
    Hogwarts,
    RenPy,
    SugarCube,
    Tyrano,
    Naninovel,
    MassEffect,
    Xcom,
    Xcom2,
    Civ5,
    Civ6,
    Civ7,
    Diablo2,
    Diablo2Stash,
    Pathfinder,
    Ff7,
    Ff7Remake,
    HogwartsDb,
    Ff9,
    DyingLight2,
    DyingLight,
    Witcher3,
    Cyberpunk,
    Kenshi,
    KenshiSquad,
    Palworld,
    PalworldWorld,
    P3r,
    P4g,
    Ffx2,
    P5r,
    P5s,
    Ffx,
    Metro,
    Yakuza0,
    YakuzaDe,
    Kiwami,
    Ffxv,
    DeathStranding2,
    DeathStranding1,
    Andromeda,
    Inquisition,
    Gow2018,
    GowRagnarok,
    Cairn,
    Borderlands,
    Borderlands3,
    Wonderlands,
    TruckSim,
    Mgsv,
    TotalWar,
    GrimDawn,
    TitanQuest,
    Torchlight1,
    Torchlight2,
    Fallout12,
    DeusEx,
    Kotor,
    Nwn,
    Infinity,
    DragonAge,
    HalfLife,
    HalfLife2,
    Silksong,
    Undertale,
    Deltarune,
    VampireSurvivors,
    Brotato,
    Inscryption,
    Noita,
    DeadCells,
    DarkestDungeon,
    DarkestDungeon2,
    Octopath,
    LastEpoch,
    Dos2,
    Bg3,
    Wasteland3,
    Valheim,
    GoldenSun,
    Torment,
    Starbound,
    Expedition33,
    Phasmophobia,
    LethalCompany,
    Repo,
    Fallout3Nv,
    Nier,
    WorldOfHorror,
    Sims1,
    Sims2,
    Sims4,
    Sims3,
    DeadRising,
    DeadRising2,
    LegoBatman,
    PlanetCrafter,
    Satisfactory,
    FfResonance,
    Ff16,
    /// A table-driven screen (see `simple.rs`).
    Simple(u16),
}

impl Game {
    /// The game's name, for saves whose format is generic (JSON, XML, a database) so the
    /// file-type chip can say which game it is. `None` where the format already names it.
    pub fn name(self) -> Option<&'static str> {
        Some(match self {
            Game::Hades => "Hades",
            Game::LastEpoch => "Last Epoch",
            Game::InfiniteFusion => "Pok\u{00E9}mon Infinite Fusion",
            Game::Essentials => "Pok\u{00E9}mon fan game",
            Game::Stardew => "Stardew Valley",
            Game::Minecraft => "Minecraft",
            Game::MinecraftBedrock => "Minecraft (Bedrock)",
            Game::Balatro | Game::BalatroMeta => "Balatro",
            Game::Silksong => "Hollow Knight: Silksong",
            Game::HollowKnight => "Hollow Knight",
            Game::SlayTheSpire => "Slay the Spire",
            Game::Isaac => "The Binding of Isaac: Rebirth",
            Game::Pathfinder => "Pathfinder",
            Game::RenPy => "Ren'Py",
            Game::SugarCube => "Twine",
            Game::Tyrano => "TyranoScript",
            Game::Naninovel => "Naninovel",
            Game::Phasmophobia => "Phasmophobia",
            Game::LethalCompany => "Lethal Company",
            Game::Repo => "R.E.P.O.",
            Game::Brotato => "Brotato",
            Game::Inscryption => "Inscryption",
            Game::Noita => "Noita",
            Game::Subnautica => "Subnautica",
            Game::Enshrouded => "Enshrouded",
            Game::SevenDays => "7 Days to Die",
            Game::Zomboid => "Project Zomboid",
            Game::DysonSphere => "Dyson Sphere Program",
            Game::Ark => "ARK: Survival Evolved",
            Game::Farming => "Farming Simulator",
            Game::CoreKeeper => "Core Keeper",
            Game::Astroneer => "Astroneer",
            Game::DarkestDungeon2 => "Darkest Dungeon II",
            Game::GreenHell => "Green Hell",
            Game::Hogwarts | Game::HogwartsDb => "Hogwarts Legacy",
            Game::DyingLight2 => "Dying Light 2",
            Game::Simple(i) => simple::game_name(i),
            _ => return None,
        })
    }

    /// Name of the tab that shows the screen.
    pub fn tab_label(self) -> &'static str {
        match self {
            Game::Pokemon | Game::InfiniteFusion | Game::Essentials => crate::i18n::tx("Trainer"),
            Game::TerrariaWorld => crate::i18n::tx("World"),
            Game::Terraria | Game::Minecraft | Game::Stardew => crate::i18n::tx("Player"),
            Game::Isaac => crate::i18n::tx("Basement"),
            Game::Balatro | Game::SlayTheSpire => crate::i18n::tx("Run"),
            Game::BalatroMeta => crate::i18n::tx("Collection"),
            Game::Hades => crate::i18n::tx("House"),
            Game::RpgMaker => crate::i18n::tx("Party"),
            Game::Paradox => crate::i18n::tx("Empire"),
            Game::Civ5 | Game::Civ6 | Game::Civ7 => crate::i18n::tx("Civilizations"),
            Game::Diablo2 | Game::Enshrouded | Game::SevenDays | Game::Zomboid => crate::i18n::tx("Character"),
            Game::Diablo2Stash => crate::i18n::tx("Stash"),
            Game::Pathfinder => crate::i18n::tx("Party"),
            Game::RimWorld | Game::OxygenNotIncluded => crate::i18n::tx("Colony"),
            Game::Subnautica | Game::ReSlot => crate::i18n::tx("Slot"),
            Game::GreenHell => crate::i18n::tx("Survivor"),
            Game::RenPy | Game::SugarCube | Game::Tyrano | Game::Naninovel => crate::i18n::tx("Story"),
            Game::MassEffect => crate::i18n::tx("Shepard"),
            Game::Xcom | Game::Xcom2 => crate::i18n::tx("HQ"),
            Game::Ff7 | Game::Ff7Remake | Game::Ff9 => crate::i18n::tx("Party"),
            Game::HogwartsDb => crate::i18n::tx("Character"),
            Game::DyingLight2 | Game::DyingLight => crate::i18n::tx("Survivor"),
            Game::Witcher3 => crate::i18n::tx("Geralt"),
            Game::Cyberpunk => crate::i18n::tx("V"),
            Game::Kenshi => crate::i18n::tx("Faction"),
            Game::KenshiSquad => crate::i18n::tx("Squad"),
            Game::Palworld => crate::i18n::tx("Player"),
            Game::PalworldWorld => crate::i18n::tx("World"),
            Game::P3r => crate::i18n::tx("Protagonist"),
            Game::P4g => crate::i18n::tx("Protagonist"),
            Game::Ffx2 => crate::i18n::tx("Gullwings"),
            Game::P5r | Game::P5s => crate::i18n::tx("Phantom Thieves"),
            Game::Ffx => crate::i18n::tx("Party"),
            Game::Metro => crate::i18n::tx("Artyom"),
            Game::Yakuza0 => crate::i18n::tx("Kiryu & Majima"),
            Game::YakuzaDe => crate::i18n::tx("Player"),
            Game::Kiwami => crate::i18n::tx("Kiryu"),
            Game::Ffxv => crate::i18n::tx("Party"),
            Game::DeathStranding2 => crate::i18n::tx("Facilities"),
            Game::DeathStranding1 => crate::i18n::tx("Facilities"),
            Game::Andromeda => crate::i18n::tx("Pathfinder"),
            Game::Inquisition => crate::i18n::tx("Inquisitor"),
            Game::Gow2018 => crate::i18n::tx("Kratos"),
            Game::GowRagnarok => crate::i18n::tx("Kratos"),
            Game::Cairn => crate::i18n::tx("Climber"),
            Game::Borderlands | Game::Borderlands3 => crate::i18n::tx("Vault Hunter"),
            Game::Wonderlands => crate::i18n::tx("Hero"),
            Game::TruckSim => crate::i18n::tx("Driver"),
            Game::Mgsv => crate::i18n::tx("Commander"),
            Game::TotalWar => crate::i18n::tx("Campaign"),
            Game::GrimDawn | Game::TitanQuest | Game::Torchlight1 | Game::Torchlight2 => crate::i18n::tx("Character"),
            Game::Fallout12 => crate::i18n::tx("Pip-Boy"),
            Game::DeusEx => crate::i18n::tx("JC Denton"),
            Game::Kotor => crate::i18n::tx("Party"),
            Game::Infinity => crate::i18n::tx("Party"),
            Game::DragonAge => crate::i18n::tx("Warden"),
            Game::HalfLife | Game::HalfLife2 => crate::i18n::tx("Player"),
            Game::Silksong => crate::i18n::tx("Hornet"),
            Game::Deltarune => crate::i18n::tx("Party"),
            Game::VampireSurvivors => crate::i18n::tx("Collection"),
            Game::Brotato => crate::i18n::tx("Run"),
            Game::Inscryption => crate::i18n::tx("Cards"),
            Game::Noita => crate::i18n::tx("Player"),
            Game::DeadCells => crate::i18n::tx("Progress"),
            Game::DarkestDungeon => crate::i18n::tx("Hamlet"),
            Game::DarkestDungeon2 => crate::i18n::tx("Expedition"),
            Game::Octopath => crate::i18n::tx("Travellers"),
            Game::LastEpoch => crate::i18n::tx("Character"),
            Game::Dos2 | Game::Bg3 => crate::i18n::tx("Party"),
            Game::Wasteland3 => crate::i18n::tx("Rangers"),
            Game::Valheim => crate::i18n::tx("Viking"),
            Game::GoldenSun => crate::i18n::tx("Party"),
            Game::Torment => crate::i18n::tx("Party"),
            Game::Starbound => crate::i18n::tx("Character"),
            Game::Expedition33 => crate::i18n::tx("Party"),
            Game::Fallout3Nv => crate::i18n::tx("Character"),
            Game::Nier => crate::i18n::tx("YoRHa"),
            Game::WorldOfHorror => crate::i18n::tx("Unlocks"),
            Game::Sims1 | Game::Sims2 => crate::i18n::tx("Families"),
            Game::Sims4 | Game::Sims3 => crate::i18n::tx("Households"),
            Game::Phasmophobia => crate::i18n::tx("Ghost hunter"),
            Game::LethalCompany => crate::i18n::tx("Crew"),
            Game::Repo => crate::i18n::tx("Team"),
            Game::DeadRising | Game::DeadRising2 => crate::i18n::tx("Survivor"),
            Game::LegoBatman => crate::i18n::tx("Studs"),
            Game::PlanetCrafter => crate::i18n::tx("Terraformer"),
            Game::Satisfactory | Game::DysonSphere => crate::i18n::tx("Factory"),
            Game::Ark => crate::i18n::tx("Survivors"),
            Game::Farming => crate::i18n::tx("Farm"),
            Game::CoreKeeper => crate::i18n::tx("Character"),
            Game::Astroneer => crate::i18n::tx("Base"),
            Game::FfResonance => crate::i18n::tx("Party"),
            Game::Ff16 => crate::i18n::tx("Clive"),
            Game::Simple(i) => simple::tab_label(i),
            _ => crate::i18n::tx("Character"),
        }
    }
}

/// The screen for this save, if it's a game that has one.
pub fn detect(kind: &str, root: &Value) -> Option<Game> {
    let has = |p: &str| root.pointer(p).is_some();
    Some(match kind {
        "Elden Ring character" => Game::EldenRing,
        "Dark Souls III character" => Game::DarkSouls3,
        "Dark Souls II character" | crate::fmt::ds2_world::KIND => Game::DarkSouls2,
        "Dark Souls character" => Game::DarkSouls1,
        "Sekiro character" => Game::Sekiro,
        "Terraria player" => Game::Terraria,
        "Terraria world" => Game::TerrariaWorld,
        k if k.starts_with("Pok\u{00E9}mon") && ![crate::fmt::classics::PTCG, crate::fmt::classics::more::SNAP, crate::fmt::pokemon_gc::COLOSSEUM, crate::fmt::pokemon_gc::XD, crate::fmt::pokemon_stadium::KIND_1, crate::fmt::pokemon_stadium::KIND_2, crate::fmt::pokemon_quest::KIND, "Pok\u{00E9}mon Shuffle save", crate::fmt::pokemon_ranger::KIND, crate::fmt::pokemon_conquest::KIND, crate::fmt::nintendo_saves::PINBALL_RS].contains(&k) => Game::Pokemon,
        crate::fmt::essentials::KIND if crate::fmt::essentials::is_infinite_fusion(root) => Game::InfiniteFusion,
        crate::fmt::essentials::KIND | crate::fmt::essentials_classic::KIND => Game::Essentials,
        "Fallout 1 save" | "Fallout 2 save" => Game::Fallout12,
        "Deus Ex map save" | "Deus Ex save info" => Game::DeusEx,
        k if (k.starts_with("Skyrim") || k.starts_with("Fallout") || k.starts_with("Enderal")) && has("/Save") => Game::Bethesda,
        _ if pathfinder::is_pathfinder(root) => Game::Pathfinder,
        _ if has("/GameState/Resources") => Game::Hades,
        _ if has("/SaveGame/player/farmName") => Game::Stardew,
        _ if has("/Data/Player/Inventory") || minecraft::is_player_file(root) || minecraft::is_world_only(root) || minecraft::is_game_rules(root) => Game::Minecraft,
        _ if minecraft::is_bedrock_world(root) || minecraft::is_bedrock_player(root) => Game::MinecraftBedrock,
        _ if brotato::looks(root) => Game::Brotato,
        _ if inscryption::looks(root) => Game::Inscryption,
        _ if noita::looks(root) => Game::Noita,
        _ if has("/GAME/dollars") && has("/cardAreas") => Game::Balatro,
        "Lua table" if has("/unlocked") && has("/discovered") && has("/alerted") => Game::BalatroMeta,
        _ if indie::is_silksong(root) => Game::Silksong,
        _ if has("/playerData/geo") => Game::HollowKnight,
        _ if has("/current_health") && has("/relics") && has("/cards") => Game::SlayTheSpire,
        _ if has("/party/_stressEnergyCount") && simple::detect(kind, root).is_some() => return simple::detect(kind, root).map(Game::Simple),
        _ if crate::rpgmaker::locate(root).is_some_and(|l| l.engine == crate::rpgmaker::Engine::MvMz) => Game::RpgMaker,
        "RE Engine save" if dashboards::ree_slots(root).is_some() => Game::Onimusha,
        "RE Engine save" if screens2::is_re_slot(root) => Game::ReSlot,
        ".NET BinaryFormatter stream" if screens2::is_green_hell(root) => Game::GreenHell,
        k if k == crate::fmt::mgsv::KIND => Game::Mgsv,
        _ if screens2::is_hogwarts(root) => Game::Hogwarts,
        "SQLite database" if screens2::is_hogwarts_db(root) => Game::HogwartsDb,
        k if screens2::is_renpy(k, root) => Game::RenPy,
        _ if story::is_sugarcube(root) => Game::SugarCube,
        _ if story::is_naninovel(root) => Game::Naninovel,
        _ if story::is_tyrano(root) => Game::Tyrano,
        k if k.starts_with("Mass Effect") && has("/Shepard") => Game::MassEffect,
        "XCOM: Enemy Unknown game data" => Game::Xcom,
        "XCOM 2 game data" => Game::Xcom2,
        crate::fmt::civ5::KIND => Game::Civ5,
        "Civilization VI save" => Game::Civ6,
        crate::fmt::civ7::KIND => Game::Civ7,
        "Diablo II character" => Game::Diablo2,
        "Diablo II shared stash" => Game::Diablo2Stash,
        k if k == crate::fmt::isaac::KIND => Game::Isaac,
        "Undertale save" => Game::Undertale,
        k if k.starts_with("Deltarune save") => Game::Deltarune,
        crate::fmt::deadcells::KIND => Game::DeadCells,
        "Vampire Survivors save" => Game::VampireSurvivors,
        "Final Fantasy VII save" => Game::Ff7,
        "Final Fantasy IX save" => Game::Ff9,
        "Dying Light save" if has("/Group/Main/Cash") || has("/Bucket") => Game::DyingLight2,
        "Dying Light save (2015)" => Game::DyingLight,
        "The Witcher 3 game data" => Game::Witcher3,
        "Cyberpunk 2077 game data" => Game::Cyberpunk,
        "Kenshi save" => Game::Kenshi,
        "Kenshi squad" => Game::KenshiSquad,
        "Persona 3 Reload save" => Game::P3r,
        "Persona 4 Golden save" | crate::fmt::p4ps2::KIND => Game::P4g,
        "Final Fantasy X-2 save" => Game::Ffx2,
        "Persona 5 Royal save" => Game::P5r,
        "Persona 5 Strikers save" => Game::P5s,
        "Final Fantasy X save" => Game::Ffx,
        "Metro player save" => Game::Metro,
        "Yakuza 0 save" => Game::Yakuza0,
        "Yakuza Kiwami save" => Game::Kiwami,
        crate::fmt::ffxv::KIND => Game::Ffxv,
        crate::fmt::ds2::KIND => Game::DeathStranding2,
        crate::fmt::ds1::KIND => Game::DeathStranding1,
        crate::fmt::mea::KIND => Game::Andromeda,
        crate::fmt::dai::KIND => Game::Inquisition,
        "God of War save" => Game::Gow2018,
        "God of War Ragnarök save" => Game::GowRagnarok,
        "Cairn save" => Game::Cairn,
        crate::fmt::borderlands::KIND_BL2 | crate::fmt::borderlands::KIND_TPS | crate::fmt::borderlands::KIND_KEEP => Game::Borderlands,
        crate::fmt::borderlands3::KIND | crate::fmt::borderlands3::KIND_PROFILE => Game::Borderlands3,
        crate::fmt::borderlands3::KIND_WL | crate::fmt::borderlands3::KIND_WL_PROFILE => Game::Wonderlands,
        // The trucking games before Euro Truck Simulator 2 have screens of their own.
        crate::fmt::sii::KIND if ["/economy/difficulty_level", "/game_actor/money"].iter().all(|p| root.pointer(p).is_none()) => Game::TruckSim,
        crate::fmt::totalwar::KIND => Game::TotalWar,
        "Grim Dawn character" => Game::GrimDawn,
        "Titan Quest character" => Game::TitanQuest,
        "Torchlight character" => Game::Torchlight1,
        "Torchlight II character" => Game::Torchlight2,
        k if k.starts_with("Star Wars: KOTOR") => Game::Kotor,
        k if k.starts_with("Neverwinter Nights") => Game::Nwn,
        crate::fmt::infinity::KIND | crate::fmt::infinity::KIND_V21 | crate::fmt::infinity::KIND_V11 | crate::fmt::infinity::KIND_IWD => Game::Infinity,
        crate::fmt::infinity::KIND_PST => Game::Torment,
        crate::fmt::dragonage::KIND | crate::fmt::dragonage::KIND_2 => Game::DragonAge,
        crate::fmt::half_life::KIND_GOLDSRC => Game::HalfLife,
        crate::fmt::half_life::KIND_SOURCE => Game::HalfLife2,
        crate::fmt::half_life::KIND_ALYX => Game::HalfLife2,
        k if darkest::is_dd1(k) => Game::DarkestDungeon,
        "JSON" if darkest::dd2_file(root).is_some() => Game::DarkestDungeon2,
        crate::fmt::octopath::OT1 | crate::fmt::octopath::OT2 => Game::Octopath,
        crate::fmt::larian::DOS2 | crate::fmt::larian::DOS1 => Game::Dos2,
        crate::fmt::larian::BG3 => Game::Bg3,
        "Wasteland 3 save" => Game::Wasteland3,
        "Valheim character" => Game::Valheim,
        crate::fmt::subnautica::KIND => Game::Subnautica,
        crate::fmt::enshrouded::KIND => Game::Enshrouded,
        crate::fmt::sdtd::KIND => Game::SevenDays,
        #[cfg(not(target_arch = "wasm32"))]
        crate::fmt::zomboid::KIND => Game::Zomboid,
        crate::fmt::dyson_sphere::KIND => Game::DysonSphere,
        crate::fmt::ark::KIND | crate::fmt::ark::CHARACTER => Game::Ark,
        crate::fmt::astroneer::KIND => Game::Astroneer,
        crate::fmt::starbound::KIND_PLAYER => Game::Starbound,
        crate::fmt::fos::KIND => Game::Fallout3Nv,
        crate::fmt::nier::KIND => Game::Nier,
        k if woh::is_woh(k, root) => Game::WorldOfHorror,
        crate::fmt::sims1::KIND => Game::Sims1,
        crate::fmt::sims2::KIND => Game::Sims2,
        crate::fmt::sims4::KIND => Game::Sims4,
        crate::fmt::sims3::KIND => Game::Sims3,
        crate::fmt::dead_rising::KIND_DR1 => Game::DeadRising,
        crate::fmt::dead_rising::KIND_DR2 | crate::fmt::dead_rising::KIND_OTR => Game::DeadRising2,
        crate::fmt::ttgames::KIND => Game::LegoBatman,
        crate::fmt::planet_crafter::KIND => Game::PlanetCrafter,
        crate::fmt::satisfactory::KIND if satisfactory::is_save(root) => Game::Satisfactory,
        crate::fmt::ffr::KIND => Game::FfResonance,
        crate::fmt::ff16::KIND => Game::Ff16,
        crate::fmt::goldensun::KIND_GS1 | crate::fmt::goldensun::KIND_GS2 => Game::GoldenSun,
        _ if core_keeper::is_character(root) => Game::CoreKeeper,
        _ if coop::is_phasmophobia(root) => Game::Phasmophobia,
        _ if coop::is_lethal_company(root) => Game::LethalCompany,
        _ if coop::is_repo(root) => Game::Repo,
        "XML" if farming::is_save(root) => Game::Farming,
        _ if has("/base/m_title") && has("/player") => Game::YakuzaDe,
        // Yakuza 6 has no title in its save; its spearfishing minigame marks it.
        _ if has("/base/m_subtitle") && has("/player/point/m_point") && has("/mg_spearfishing") => Game::YakuzaDe,
        k if k.starts_with("Unreal Engine save (BP_SaveGameObject") && has("/CharactersCollection") && has("/Gold") => Game::Expedition33,
        "Unreal Engine save (PalWorldPlayerSaveGame)" if has("/SaveData/TechnologyPoint") => Game::Palworld,
        "Unreal Engine save (PalWorldSaveGame)" if palworld::is_world(root) => Game::PalworldWorld,
        "Final Fantasy VII Remake save" | "Final Fantasy VII Rebirth save" => Game::Ff7Remake,
        "RimWorld save" => Game::RimWorld,
        "Oxygen Not Included save" => Game::OxygenNotIncluded,
        _ if has("/gameMode") && has("/changeSet") && has("/session") => Game::Subnautica,
        "Stellaris save" | "Hearts of Iron IV save" | "Europa Universalis IV save" | "Europa Universalis III save" | "Crusader Kings II save" | "Crusader Kings III save" | "Europa Universalis V save" | "Victoria 3 save" | "Imperator: Rome save" | "Paradox save" => Game::Paradox,
        k if k.ends_with(" save (binary)") && crate::fmt::pdxbin::is_kind(k) => Game::Paradox,
        "JSON" if crate::fmt::last_epoch::is_character(root) => Game::LastEpoch,
        _ => return simple::detect(kind, root).map(Game::Simple).or_else(|| crate::rpgmaker::locate(root).map(|_| Game::RpgMaker)),
    })
}

/// Every screen this save fits, the likeliest first. Saves of two games built the same way can
/// fit both; `path` tells them apart when the file is in one game's save folder.
pub fn fitting(kind: &str, root: &Value, path: &std::path::Path) -> Vec<Game> {
    let Some(first) = detect(kind, root) else { return vec![] };
    let mut out = vec![first];
    if let Game::Simple(i) = first {
        out.extend(simple::others(kind, root, i).into_iter().map(Game::Simple));
    }
    if out.len() > 1 {
        let words = |s: &str| crate::game_search::fold(s.split('(').next().unwrap_or(s));
        if let Some(here) = crate::game_match::by_path(path).map(|g| words(g.name)) {
            // Stable: the others keep their order.
            out.sort_by_key(|g| g.name().map(words) != Some(here.clone()));
        }
    }
    out
}

/// One save-wide action offered in the strip at the top of a screen.
#[derive(Clone, PartialEq)]
struct QuickAction {
    label: String,
    tip: String,
    enabled: bool,
    why_off: String,
}

const QA_NOW: &str = "quick_actions_now";
const QA_SHOWN: &str = "quick_actions_shown";
const QA_CLICK: &str = "quick_actions_click";
const QA_AFTER_HERO: &str = "quick_actions_after_header";

/// A save-wide action such as "Max crafting materials". It doesn't draw where it is called:
/// every screen lists these in one "Quick actions" strip at its top, so the player learns
/// where to look once. Returns true on the frame the player clicked it.
pub fn quick_button(ui: &Ui, label: impl AsRef<str>, tip: impl AsRef<str>) -> bool {
    quick_action(ui, label.as_ref(), tip.as_ref(), true, "")
}

/// "3 free slots", then a picker that puts a full stack of an item in the first free one, and
/// what was added so far. The save lists its free slots under `/New items` by number, each a
/// choice of item with "Empty" first.
pub fn add_to_slots(ui: &mut Ui, cx: &mut GameCtx, id: &str) {
    add_to_slots_of(ui, cx, id, "/New items");
}

/// The same for free slots listed under `base` (one storage box of many).
pub fn add_to_slots_of(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str) {
    let number = |p: &String| p.rsplit('/').next().and_then(|n| n.parse::<u32>().ok());
    let slots: Vec<String> = cx.get(base).and_then(Value::as_object).map(|m| m.keys().map(|k| format!("{base}/{k}")).collect()).unwrap_or_default();
    let (used, mut open): (Vec<String>, Vec<String>) = slots.into_iter().partition(|p| cx.text(p).is_some_and(|t| t != "Empty"));
    open.sort_by_key(number);
    ui.label(trf("{0} free slots", &[&open.len()]));
    if let Some(first) = open.first().or(used.first()) {
        let names = cx.tree.and_then(|t| t.choices(first)).unwrap_or_default();
        let key = ui.id().with(id);
        let picked = ui.data(|d| d.get_temp::<String>(key)).filter(|p| names.contains(p)).or_else(|| names.iter().find(|n| n.starts_with("Iron")).or(names.get(1)).cloned()).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            if let Some(Value::String(v)) = crate::widgets::choice_editor_named(ui, id, &picked, names.get(1..).unwrap_or_default(), 240.0, tr("Item")) {
                ui.data_mut(|d| d.insert_temp(key, v));
            }
            ui.add_enabled_ui(!open.is_empty(), |ui| {
                if ui.button(tr("Add a full stack")).clicked() {
                    cx.set(&open[0], picked.clone().into());
                }
            });
        });
    }
    if !used.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Added")).strong());
        columns(ui, 280.0, used.len(), |ui, i| cx.editor_named(ui, &used[i], 240.0, tr("Item")));
    }
}

/// Like [`quick_button`], greyed out (with `why_off` as the hover text) when `enabled` is false.
pub fn quick_action(ui: &Ui, label: &str, tip: &str, enabled: bool, why_off: &str) -> bool {
    let ctx = ui.ctx();
    let action = QuickAction { label: label.to_string(), tip: tip.to_string(), enabled, why_off: why_off.to_string() };
    ctx.data_mut(|d| {
        let list = d.get_temp_mut_or_default::<Vec<QuickAction>>(egui::Id::new(QA_NOW));
        if !list.iter().any(|a| a.label == action.label) {
            list.push(action);
        }
    });
    if !enabled {
        return false;
    }
    let id = egui::Id::new(QA_CLICK);
    let hit = ctx.data(|d| d.get_temp::<String>(id)).as_deref() == Some(label);
    if hit {
        ctx.data_mut(|d| d.remove_temp::<String>(id));
    }
    hit
}

/// The quick actions the screen shows, with whether each can be clicked.
#[cfg(test)]
pub(crate) fn quick_actions_shown(ctx: &egui::Context) -> Vec<(String, bool)> {
    ctx.data(|d| d.get_temp::<Vec<QuickAction>>(egui::Id::new(QA_NOW))).unwrap_or_default().into_iter().map(|a| (a.label, a.enabled)).collect()
}

/// Draws the strip from the actions the screen registered on the previous frame (a screen
/// registers them as it draws, so they show one frame later).
fn quick_strip(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let now: Vec<QuickAction> = ctx.data_mut(|d| d.remove_temp::<Vec<QuickAction>>(egui::Id::new(QA_NOW))).unwrap_or_default();
    let shown: Vec<QuickAction> = ctx.data(|d| d.get_temp(egui::Id::new(QA_SHOWN))).unwrap_or_default();
    // Anything not consumed last frame was for a button that is gone.
    ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new(QA_CLICK)));
    if now != shown {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(QA_SHOWN), now));
    let list: Vec<QuickAction> = ctx.data(|d| d.get_temp(egui::Id::new(QA_SHOWN))).unwrap_or_default();
    if list.is_empty() {
        return;
    }
    theme::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Quick actions")).family(theme::semibold_family()));
            for a in &list {
                let mut r = ui.add_enabled(a.enabled, egui::Button::new(tr_any(&a.label)));
                if !a.tip.is_empty() {
                    r = r.on_hover_text(tr_any(&a.tip));
                }
                if !a.enabled && !a.why_off.is_empty() {
                    r = r.on_disabled_hover_text(tr_any(&a.why_off));
                }
                if r.clicked() {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new(QA_CLICK), a.label.clone()));
                }
            }
        });
    });
    ui.add_space(8.0);
}

/// The name a screen goes by in `data/limits.tsv`.
pub(crate) fn screen_key(game: Game) -> String {
    match game {
        Game::Simple(i) => simple::game_name(i).to_string(),
        other => format!("{other:?}"),
    }
}

pub fn show(game: Game, ui: &mut Ui, cx: &mut GameCtx) {
    // What `columns` remembers about widths belongs to this game's screen only.
    let screen = egui::Id::new(("game_screen", format!("{game:?}")));
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(SCREEN_SALT), screen));
    let color = simple::families::screen_color(game);
    ui.ctx().data_mut(|d| {
        d.remove_temp::<(Color32, Color32)>(egui::Id::new(ACCENT));
        match color {
            Some(c) => d.insert_temp(egui::Id::new(GAME_COLOR), c),
            None => {
                d.remove_temp::<Color32>(egui::Id::new(GAME_COLOR));
            }
        }
    });
    // On a phone the header card goes first, so that the values in it are in sight at once.
    let after_hero = egui::Id::new(QA_AFTER_HERO);
    if crate::touch::phone(ui) {
        ui.ctx().data_mut(|d| d.insert_temp(after_hero, true));
    } else {
        quick_strip(ui);
    }
    begin_sections(ui.ctx());
    limits::with(&screen_key(game), || show_screen(game, ui, cx));
    end_sections(ui.ctx());
    if ui.ctx().data_mut(|d| d.remove_temp::<bool>(after_hero)).is_some() {
        quick_strip(ui);
    }
}

// ------------------------------------------------------------------ sections (tabs)

/// A titled panel of a game screen. Each one is a tab of the screen; the header card and anything
/// drawn outside a panel stay above the tabs on every one of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    /// Holds a field that was changed.
    pub edited: bool,
}

const SEC_NOW: &str = "game_sections_now";
const SEC_SHOWN: &str = "game_sections_shown";
const SEC_ACTIVE: &str = "game_section_active";
const SEC_EDITS: &str = "game_section_edits";
const SEC_DEPTH: &str = "game_section_depth";
/// The title of the tab being laid out.
const SEC_TITLE: &str = "game_section_title";
const SEC_PAGES_NOW: &str = "game_section_pages_now";
const SEC_PAGES_SHOWN: &str = "game_section_pages_shown";

fn begin_sections(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(SEC_NOW), Vec::<Section>::new());
        d.insert_temp(egui::Id::new(SEC_EDITS), 0usize);
        d.insert_temp(egui::Id::new(SEC_DEPTH), 0usize);
        d.remove::<(String, Vec<String>)>(egui::Id::new(SEC_PAGES_NOW));
    });
}

fn end_sections(ctx: &egui::Context) {
    let now: Vec<Section> = ctx.data_mut(|d| {
        d.remove_temp::<usize>(egui::Id::new(SEC_EDITS));
        d.remove_temp::<usize>(egui::Id::new(SEC_DEPTH));
        d.remove_temp(egui::Id::new(SEC_NOW))
    })
    .unwrap_or_default();
    let now = slots_together(now);
    let shown: Vec<Section> = ctx.data(|d| d.get_temp(egui::Id::new(SEC_SHOWN))).unwrap_or_default();
    if now != shown {
        ctx.request_repaint();
    }
    let pages: Option<(String, Vec<String>)> = ctx.data(|d| d.get_temp(egui::Id::new(SEC_PAGES_NOW)));
    if pages != page_tabs(ctx) {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(SEC_SHOWN), now);
        match pages {
            Some(p) => d.insert_temp(egui::Id::new(SEC_PAGES_SHOWN), p),
            None => {
                d.remove::<(String, Vec<String>)>(egui::Id::new(SEC_PAGES_SHOWN));
            }
        }
    });
}

/// The tabs with those of one save slot next to each other: "Slot 1", "Slot 2", "Slot 1: items",
/// "Slot 2: items" becomes "Slot 1", "Slot 1: items", "Slot 2", "Slot 2: items".
fn slots_together(tabs: Vec<Section>) -> Vec<Section> {
    // What a title says before its colon, when that has a number. "Items (12)" has only a count.
    let slot = |title: &str| {
        let head = title.split([':', '\u{FF1A}']).next().unwrap_or(title).trim();
        let head = head.split_once(" (").map_or(head, |(h, _)| h);
        head.bytes().any(|b| b.is_ascii_digit()).then(|| head.to_string())
    };
    let mut first = std::collections::HashMap::new();
    let mut placed: Vec<(usize, Section)> = tabs.into_iter().enumerate().map(|(i, s)| (slot(&s.title).map_or(i, |k| *first.entry(k).or_insert(i)), s)).collect();
    placed.sort_by_key(|(at, _)| *at);
    placed.into_iter().map(|(_, s)| s).collect()
}

/// The screen's pages (see [`pages`]) as drawn last frame: the id they are remembered under and
/// their names. These are the tabs when a screen has them, in place of its panels.
pub fn page_tabs(ctx: &egui::Context) -> Option<(String, Vec<String>)> {
    ctx.data(|d| d.get_temp(egui::Id::new(SEC_PAGES_SHOWN)))
}

/// Opens page `i` of the pages remembered under `id`.
pub fn open_page(ctx: &egui::Context, id: &str, i: usize) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("game_sel", id)), i));
}

/// Like [`tabs`] for a screen whose content is a few pages rather than panels: on a game screen
/// the names become the screen's own tabs (next to Advanced) and nothing is drawn here; the
/// page chosen is returned. What the screen draws after this call shows in full.
pub fn pages(ui: &mut Ui, id: &str, names: &[String]) -> usize {
    let ctx = ui.ctx().clone();
    let on_screen = ctx.data(|d| d.get_temp::<usize>(egui::Id::new(SEC_EDITS))).is_some() && section_depth(&ctx) == 0 && active_section(&ctx).is_some();
    if !on_screen {
        return tabs(ui, id, names);
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(SEC_PAGES_NOW), (id.to_string(), names.to_vec())));
    set_section_depth(&ctx, 1);
    selection(ui, id).unwrap_or(0).min(names.len().saturating_sub(1))
}

/// The tabs the game screen drew last frame, in drawing order.
pub fn sections(ctx: &egui::Context) -> Vec<Section> {
    ctx.data(|d| d.get_temp(egui::Id::new(SEC_SHOWN))).unwrap_or_default()
}

/// Shows only the panel titled `title` (the others are laid out out of sight, so their quick
/// actions and edit marks still count). `None` draws every panel, as a dialog or test does.
pub fn set_active_section(ctx: &egui::Context, title: Option<&str>) {
    ctx.data_mut(|d| match title {
        Some(t) => d.insert_temp(egui::Id::new(SEC_ACTIVE), t.to_string()),
        None => {
            d.remove_temp::<String>(egui::Id::new(SEC_ACTIVE));
        }
    });
}

fn active_section(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp(egui::Id::new(SEC_ACTIVE)))
}

/// Whether the open tab of the game screen is none of the panels titled `titles` (in English, or
/// as drawn; a count at the end of a title doesn't matter). Something drawn outside the panels,
/// such as a character picker that several panels share, is then left off the tabs it isn't
/// for. Outside a game screen (a dialog, a test) every panel shows, so this is always true there.
pub fn open_tab_is_none_of(ui: &Ui, titles: &[&str]) -> bool {
    open_tab(ui).map_or(true, |open| !titles.iter().any(|t| same_tab(&open, t) || same_tab(&open, tr_any(t))))
}

/// Whether the panel titled `title` (in English) is on view: its tab is the open one, or the
/// screen shows every panel. For a line under the panels that is about one of them.
pub fn panel_on_view(ui: &Ui, title: &str) -> bool {
    open_tab(ui).map_or(true, |open| same_tab(&open, title) || same_tab(&open, tr_any(title)))
}

/// The title (as drawn) of the game screen's open tab, as [`tab_body`] picks it; `None` outside
/// a game screen, where every panel shows.
fn open_tab(ui: &Ui) -> Option<String> {
    let ctx = ui.ctx();
    let shown = sections(ctx);
    let on_screen = ctx.data(|d| d.get_temp::<usize>(egui::Id::new(SEC_EDITS))).is_some() && section_depth(ctx) == 0;
    let active = active_section(ctx).filter(|_| on_screen && !shown.is_empty() && page_tabs(ctx).is_none())?;
    Some(shown.iter().find(|s| s.title == active).or_else(|| shown.iter().find(|s| same_tab(&s.title, &active))).unwrap_or(&shown[0]).title.clone())
}

/// Panels inside a panel are not tabs of their own.
fn section_depth(ctx: &egui::Context) -> usize {
    ctx.data(|d| d.get_temp::<usize>(egui::Id::new(SEC_DEPTH))).unwrap_or(0)
}

fn set_section_depth(ctx: &egui::Context, depth: usize) {
    ctx.data_mut(|d| {
        if d.get_temp::<usize>(egui::Id::new(SEC_DEPTH)).is_some() {
            d.insert_temp(egui::Id::new(SEC_DEPTH), depth);
        }
    });
}

/// A changed field was drawn: the section around it gets the "edited" mark.
/// Whether a changed number box was only left: on the way out it reads its rounded text back,
/// which isn't an edit by the player.
fn only_left(r: &egui::Response, was: f64, now: f64, most: f64, decimals: i32) -> bool {
    let by = 10f64.powi(decimals);
    r.lost_focus() && (now - ((was * by).round() / by).min(most)).abs() < 1e-9
}

fn note_edited(ui: &Ui) {
    ui.ctx().data_mut(|d| *d.get_temp_mut_or_default::<usize>(egui::Id::new(SEC_EDITS)) += 1);
}

fn edits_so_far(ui: &Ui) -> usize {
    ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::new(SEC_EDITS))).unwrap_or(0)
}

/// Stands for the save's data as drawn: set by the window (see [`set_data_version`]).
const DATA_VERSION: &str = "game_data_version";

/// What a tab showed the last time it was laid out, for the data version it was laid out for.
#[derive(Clone, Default)]
struct TabCache {
    version: u64,
    edited: bool,
    actions: Vec<QuickAction>,
}

/// A number that changes whenever the save's data (or what it is compared with) may have:
/// hidden tabs are laid out again only when it does. Without it, every tab is laid out on
/// every frame.
pub fn set_data_version(ctx: &egui::Context, v: u64) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(DATA_VERSION), v));
}

/// Whether two tab titles name the same tab: equal, or equal but for the count at their end
/// ("Loot (2)" and "Loot (1)" once a piece is removed), so the open tab stays open as it changes.
pub fn same_tab(a: &str, b: &str) -> bool {
    fn stem(t: &str) -> &str {
        match t.strip_suffix(')').and_then(|r| r.rsplit_once(" (")) {
            Some((head, n)) if n.starts_with(|c: char| c.is_ascii_digit()) => head,
            _ => t,
        }
    }
    a == b || stem(a) == stem(b)
}

/// Draws a top-level panel's body as a tab: in place when it is the open tab, out of sight (and
/// not clickable) when it isn't. Both take the same ids, so what a panel remembers (an open
/// group, a scroll position) survives switching tabs.
fn tab_body(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx().clone();
    // Drawn outside a game screen (a test, a dialog): nothing collects it, every panel shows.
    if ctx.data(|d| d.get_temp::<usize>(egui::Id::new(SEC_EDITS))).is_none() || section_depth(&ctx) > 0 {
        body(ui);
        return;
    }
    let edits = edits_so_far(ui);
    // The open tab; a title the screen no longer draws leaves the first one open.
    let shown = sections(&ctx);
    let open = active_section(&ctx).filter(|_| !shown.is_empty() && page_tabs(&ctx).is_none()).map(|a| shown.iter().find(|s| s.title == a).or_else(|| shown.iter().find(|s| same_tab(&s.title, &a))).unwrap_or(&shown[0]).title.clone());
    let hidden = open.as_ref().is_some_and(|o| o != title);
    // A hidden tab whose data hasn't changed since it was last laid out isn't laid out again:
    // its edit mark and quick actions are taken from then (a screen with hundreds of tabs took
    // several times as long per frame otherwise). It is laid out whenever something may differ:
    // a change to the save, a quick action clicked, a search on the screen.
    let screen = ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::new(SCREEN_SALT))).unwrap_or(egui::Id::NULL);
    let key = egui::Id::new(("game_tab_cache", screen, title));
    let version: Option<u64> = ctx.data(|d| d.get_temp(egui::Id::new(DATA_VERSION)));
    let busy = ctx.data(|d| d.get_temp::<String>(egui::Id::new(QA_CLICK)).is_some() || d.get_temp::<String>(egui::Id::new(FIND_NEEDLE)).is_some_and(|n| !n.is_empty()));
    if let (true, Some(v), false) = (hidden, version, busy) {
        if let Some(c) = ctx.data(|d| d.get_temp::<TabCache>(key)).filter(|c| c.version == v) {
            ctx.data_mut(|d| {
                let list = d.get_temp_mut_or_default::<Vec<QuickAction>>(egui::Id::new(QA_NOW));
                for a in c.actions {
                    if !list.iter().any(|x| x.label == a.label) {
                        list.push(a);
                    }
                }
                d.get_temp_mut_or_default::<Vec<Section>>(egui::Id::new(SEC_NOW)).push(Section { title: title.to_string(), edited: c.edited });
            });
            return;
        }
    }
    let actions_before = ctx.data(|d| d.get_temp::<Vec<QuickAction>>(egui::Id::new(QA_NOW)).map_or(0, |l| l.len()));
    set_section_depth(&ctx, 1);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(SEC_TITLE), title.to_string()));
    if hidden {
        let away = egui::vec2(-100_000.0, 0.0);
        let rect = ui.available_rect_before_wrap().translate(away);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        child.set_invisible();
        body(&mut child);
    } else {
        ui.scope(body);
    }
    set_section_depth(&ctx, 0);
    let edited = edits_so_far(ui) > edits;
    if let Some(v) = version {
        let actions: Vec<QuickAction> = ctx.data(|d| d.get_temp::<Vec<QuickAction>>(egui::Id::new(QA_NOW)).map(|l| l.get(actions_before..).unwrap_or_default().to_vec()).unwrap_or_default());
        ctx.data_mut(|d| d.insert_temp(key, TabCache { version: v, edited, actions }));
    }
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<Section>>(egui::Id::new(SEC_NOW)).push(Section { title: title.to_string(), edited }));
}


fn show_screen(game: Game, ui: &mut Ui, cx: &mut GameCtx) {
    match game {
        Game::EldenRing | Game::DarkSouls3 | Game::DarkSouls2 | Game::DarkSouls1 | Game::Sekiro => fromsoft::show(game, ui, cx),
        Game::Terraria => terraria::show(ui, cx),
        Game::TerrariaWorld => terraria_world::show(ui, cx),
        Game::Pokemon => pokemon::show(ui, cx),
        Game::InfiniteFusion => infinite_fusion::show(ui, cx),
        Game::Essentials if crate::fmt::essentials_classic::parts(cx.root).is_some() => essentials_classic::show(ui, cx),
        Game::Essentials => infinite_fusion::show(ui, cx),
        Game::Bethesda => dashboards::bethesda(ui, cx),
        Game::Hades => dashboards::hades(ui, cx),
        Game::Stardew => dashboards::stardew(ui, cx),
        Game::Minecraft => minecraft::show(ui, cx),
        Game::MinecraftBedrock => minecraft::show_bedrock(ui, cx),
        Game::Balatro => dashboards::balatro(ui, cx),
        Game::BalatroMeta => dashboards::balatro_meta(ui, cx),
        Game::HollowKnight => dashboards::hollow_knight(ui, cx),
        Game::SlayTheSpire => spire::show(ui, cx),
        Game::Isaac => isaac::show(ui, cx),
        Game::RpgMaker => rpgmaker::show(ui, cx),
        Game::Onimusha => dashboards::onimusha(ui, cx),
        Game::RimWorld => dashboards::rimworld(ui, cx),
        Game::Enshrouded => enshrouded::show(ui, cx),
        Game::SevenDays => seven_days::show(ui, cx),
        #[cfg(not(target_arch = "wasm32"))]
        Game::Zomboid => zomboid::show(ui, cx),
        // The database reader is not part of the browser version.
        #[cfg(target_arch = "wasm32")]
        Game::Zomboid => {}
        Game::DysonSphere => dyson_sphere::show(ui, cx),
        Game::Ark => ark::show(ui, cx),
        Game::Farming => farming::show(ui, cx),
        Game::CoreKeeper => core_keeper::show(ui, cx),
        Game::Astroneer => astroneer::show(ui, cx),
        Game::Subnautica if cx.get("/Player").is_some() => survival::subnautica(ui, cx),
        Game::Subnautica => dashboards::subnautica(ui, cx),
        Game::OxygenNotIncluded => oni::show(ui, cx),
        Game::GreenHell => screens2::green_hell(ui, cx),
        Game::ReSlot => screens2::re_slot(ui, cx),
        Game::Hogwarts => screens2::hogwarts(ui, cx),
        Game::HogwartsDb => screens2::hogwarts_db(ui, cx),
        Game::Ff9 => screens2::ff9(ui, cx),
        Game::DyingLight2 => screens2::dying_light2(ui, cx),
        Game::DyingLight => screens2::dying_light(ui, cx),
        Game::Witcher3 => screens2::witcher3(ui, cx),
        Game::Cyberpunk => screens2::cyberpunk(ui, cx),
        Game::Kenshi => kenshi::show(ui, cx),
        Game::KenshiSquad => kenshi::squad(ui, cx),
        Game::Palworld => screens2::palworld(ui, cx),
        Game::PalworldWorld => palworld::show(ui, cx),
        Game::P3r => screens2::p3r(ui, cx),
        Game::P4g => screens2::p4g(ui, cx),
        Game::Ffx2 => screens2::ffx2(ui, cx),
        Game::P5r => screens2::p5r(ui, cx),
        Game::P5s => screens2::p5s(ui, cx),
        Game::Ffx => screens2::ffx(ui, cx),
        Game::Metro => screens2::metro(ui, cx),
        Game::Yakuza0 => screens2::yakuza0(ui, cx),
        Game::YakuzaDe => screens2::yakuza_de(ui, cx),
        Game::Kiwami => screens2::kiwami(ui, cx),
        Game::Ffxv => screens2::ffxv(ui, cx),
        Game::DeathStranding2 => screens2::death_stranding2(ui, cx),
        Game::DeathStranding1 => screens2::death_stranding1(ui, cx),
        Game::Andromeda => screens2::andromeda(ui, cx),
        Game::Inquisition => screens2::inquisition(ui, cx),
        Game::Gow2018 => screens2::gow2018(ui, cx),
        Game::GowRagnarok => screens2::gow_ragnarok(ui, cx),
        Game::Cairn => cairn::show(ui, cx),
        Game::Borderlands => borderlands::show(ui, cx),
        Game::Borderlands3 => borderlands::show3(ui, cx),
        Game::Wonderlands => borderlands::show_wl(ui, cx),
        Game::TruckSim => trucks::show(ui, cx),
        Game::Mgsv => mgsv::show(ui, cx),
        Game::TotalWar => totalwar::show(ui, cx),
        Game::GrimDawn => arpg::grim_dawn(ui, cx),
        Game::TitanQuest => arpg::titan_quest(ui, cx),
        Game::Torchlight1 | Game::Torchlight2 => arpg::torchlight(ui, cx),
        Game::Fallout12 => fallout12::show(ui, cx),
        Game::DeusEx => deus_ex::show(ui, cx),
        Game::Kotor => kotor::show(ui, cx),
        Game::Nwn => nwn::show(ui, cx),
        Game::Infinity => infinity::show(ui, cx),
        Game::Torment => torment::show(ui, cx),
        Game::DragonAge => dragon_age::show(ui, cx),
        Game::HalfLife | Game::HalfLife2 => half_life::show(ui, cx),
        Game::DarkestDungeon => darkest::show_dd1(ui, cx),
        Game::DarkestDungeon2 => darkest::show_dd2(ui, cx),
        Game::Octopath => octopath::show(ui, cx),
        Game::LastEpoch => last_epoch::show(ui, cx),
        Game::Dos2 => larian::dos2(ui, cx),
        Game::Bg3 => larian::bg3(ui, cx),
        Game::Wasteland3 => survival::wasteland3(ui, cx),
        Game::Valheim => survival::valheim(ui, cx),
        Game::GoldenSun => golden_sun::show(ui, cx),
        Game::Starbound => starbound::show(ui, cx),
        Game::Expedition33 => expedition33::show(ui, cx),
        Game::Fallout3Nv => fallout3nv::show(ui, cx),
        Game::Nier => nier::show(ui, cx),
        Game::WorldOfHorror => woh::show(ui, cx),
        Game::Sims1 => sims::show(ui, cx, false),
        Game::Sims2 => sims::show(ui, cx, true),
        Game::Sims4 => sims::show4(ui, cx),
        Game::Sims3 => sims::show3(ui, cx),
        Game::Phasmophobia => coop::phasmophobia(ui, cx),
        Game::LethalCompany => coop::lethal_company(ui, cx),
        Game::Repo => coop::repo(ui, cx),
        Game::DeadRising => dead_rising::dead_rising(ui, cx),
        Game::DeadRising2 => dead_rising::dead_rising2(ui, cx),
        Game::LegoBatman => lego::show(ui, cx),
        Game::PlanetCrafter => planet_crafter::show(ui, cx),
        Game::Satisfactory => satisfactory::show(ui, cx),
        Game::FfResonance => ffr::show(ui, cx),
        Game::Ff16 => ff16::show(ui, cx),
        Game::Simple(i) => simple::show(i, ui, cx),
        Game::RenPy => screens2::renpy(ui, cx),
        Game::SugarCube => story::sugarcube(ui, cx),
        Game::Tyrano => story::tyrano(ui, cx),
        Game::Naninovel => story::naninovel(ui, cx),
        Game::MassEffect => screens2::mass_effect(ui, cx),
        Game::Xcom => screens2::xcom(ui, cx),
        Game::Xcom2 => screens2::xcom2(ui, cx),
        Game::Civ5 => screens2::civ5(ui, cx),
        Game::Civ6 => screens2::civ6(ui, cx),
        Game::Civ7 => screens2::civ7(ui, cx),
        Game::Diablo2 => screens2::diablo2(ui, cx),
        Game::Diablo2Stash => screens2::diablo2_stash(ui, cx),
        Game::Pathfinder => pathfinder::show(ui, cx),
        Game::Silksong => indie::silksong(ui, cx),
        Game::Undertale => indie::undertale(ui, cx),
        Game::Deltarune => indie::deltarune(ui, cx),
        Game::VampireSurvivors => indie::vampire_survivors(ui, cx),
        Game::Brotato => brotato::show(ui, cx),
        Game::Inscryption => inscryption::show(ui, cx),
        Game::Noita => noita::show(ui, cx),
        Game::DeadCells => dead_cells::show(ui, cx),
        Game::Ff7 => screens2::ff7(ui, cx),
        Game::Ff7Remake => screens2::ff7_remake(ui, cx),
        Game::Paradox => {
            let kind = cx.tree.map_or_else(String::new, |t| t.kind_name.clone());
            dashboards::paradox(ui, cx, &kind)
        }
    }
}

/// What a screen reads and where it puts its edits.
pub struct GameCtx<'a> {
    pub root: &'a Value,
    pub baseline: &'a Value,
    /// The structured document (editable values, drop-down lists); `None` for plain JSON,
    /// where every value can be edited.
    pub tree: Option<&'a TreeDoc>,
    pub edits: Vec<(String, Value)>,
    /// For saves inside an archive (a Cairn slot pack, a FromSoftware save): the entry open now and all entries.
    /// The third item is the entry the game itself would load (Cairn: the newest save).
    pub archive: Option<(&'a str, &'a [String], Option<&'a str>)>,
    /// An entry of that archive the screen asked to open instead.
    pub open_entry: Option<String>,
}

impl GameCtx<'_> {
    pub fn get(&self, p: &str) -> Option<&Value> {
        #[cfg(test)]
        crate::layout_check::note_read(p);
        self.root.pointer(p)
    }

    pub fn int(&self, p: &str) -> Option<i64> {
        let v = self.get(p)?;
        v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
    }

    pub fn num(&self, p: &str) -> Option<f64> {
        let v = self.get(p)?;
        v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
    }

    pub fn text(&self, p: &str) -> Option<String> {
        match self.get(p)? {
            Value::String(s) => Some(s.clone()),
            Value::Null => None,
            v => Some(widgets::display(v)),
        }
    }

    pub fn flag(&self, p: &str) -> bool {
        match self.get(p) {
            Some(Value::Bool(b)) => *b,
            Some(v) => v.as_i64().is_some_and(|n| n != 0) || v.as_str().is_some_and(|s| s == "true"),
            None => false,
        }
    }

    pub fn can_edit(&self, p: &str) -> bool {
        match self.tree {
            Some(t) => t.editable.contains_key(p),
            None => self.get(p).is_some_and(|v| !matches!(v, Value::Object(_) | Value::Array(_))),
        }
    }

    pub fn modified(&self, p: &str) -> bool {
        self.baseline.pointer(p) != self.root.pointer(p)
    }

    pub fn set(&mut self, p: &str, v: Value) {
        self.edits.push((p.to_string(), v));
    }

    /// Editor for one value (drop-down when the field has a fixed list). Nothing is shown
    /// when the value isn't in this save.
    pub fn editor(&mut self, ui: &mut Ui, p: &str, width: f32) {
        let name = spoken_name(ui, p);
        self.editor_as(ui, p, width, &name, false, false);
    }

    /// The width that fits the widest current choice among the drop-downs at `paths`, so a
    /// column of them lines up; `None` when none of them is a drop-down.
    pub fn choice_width<'p>(&self, ui: &Ui, paths: impl IntoIterator<Item = &'p str>) -> Option<f32> {
        let font = egui::TextStyle::Button.resolve(ui.style());
        let picks = simple::picks::any();
        let widest = paths
            .into_iter()
            .filter_map(|p| {
                if picks && self.can_edit(p) {
                    if let Some(n) = self.get(p).and_then(|v| simple::picks::at(p, v, self.root)) {
                        return Some(n.shown);
                    }
                }
                let list = self.tree?.choices(p)?;
                let text = self.text(p)?;
                Some(widgets::choice_text(&text, widgets::choices_in_words(&list)).to_string())
            })
            .collect::<HashSet<String>>()
            .into_iter()
            .map(|t| ui.fonts(|f| f.layout_no_wrap(t, font.clone(), Color32::WHITE).size().x))
            .reduce(f32::max)?;
        let sp = ui.spacing();
        Some((widest + sp.icon_width + sp.icon_spacing + 2.0 * sp.button_padding.x + 4.0).ceil())
    }

    /// The width a column of number and text boxes needs so that all of them line up: that of the
    /// longest value at `paths` that can be edited, within reason.
    pub fn box_width<'p>(&self, ui: &Ui, paths: impl IntoIterator<Item = &'p str>) -> f32 {
        let font = egui::TextStyle::Body.resolve(ui.style());
        // A table can have thousands of rows with the same few numbers.
        let mut measured = HashSet::new();
        let longest = paths
            .into_iter()
            .filter_map(|p| match self.get(p)? {
                Value::Number(n) if measured.contains(n) => None,
                _ if !self.can_edit(p) => None,
                Value::Number(n) => {
                    measured.insert(n);
                    Some(widgets::number_shown(n))
                }
                Value::String(s) if gamemaker_number(s).is_some() => gamemaker_number(s).and_then(serde_json::Number::from_f64).map(|n| widgets::number_shown(&n)),
                Value::String(s) if self.exponent(p, s).is_some() => self.exponent(p, s).map(|n| widgets::number_shown(&n)),
                Value::String(s) => Some(s.chars().take(40).collect()),
                _ => None,
            })
            .collect::<HashSet<String>>()
            .into_iter()
            .map(|t| ui.fonts(|f| f.layout_no_wrap(t, font.clone(), Color32::WHITE).size().x))
            .fold(0.0, f32::max);
        (longest + 20.0).ceil().min(200.0)
    }

    /// Whether the numbers at `paths`, which stand in one list or row, get −/+ buttons: all of them
    /// or none. One that is big or may be, or has decimals, leaves them off the others too.
    pub fn step_together<'p>(&self, paths: impl IntoIterator<Item = &'p str>) -> bool {
        !paths.into_iter().any(|p| self.past_steps(p))
    }

    /// Whether the number at `p` is typed rather than stepped, or may grow to where it is.
    fn past_steps(&self, p: &str) -> bool {
        let Some(v) = self.get(p).filter(|_| self.can_edit(p) && play_time::noted(p).is_none()) else { return false };
        match v {
            Value::Number(_) if simple::picks::at(p, v, self.root).is_some() => false,
            // A decimal never has the buttons.
            Value::Number(n) => n.is_f64() || !widgets::steps(v) || !widgets::cap_steps(self.tree, p, self.most(p)),
            Value::String(s) => gamemaker_number(s).is_some() || self.exponent(p, s).is_some(),
            _ => false,
        }
    }

    /// The most the game allows at `p`, for a save whose format sets no limit of its own.
    pub fn most(&self, p: &str) -> Option<i64> {
        limits::at(p, self.root)
    }

    /// The width of the longest text at `paths` among the values that are only shown.
    pub fn text_width<'p>(&self, ui: &Ui, paths: impl IntoIterator<Item = &'p str>) -> f32 {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let texts: HashSet<String> = paths
            .into_iter()
            .filter(|p| !self.can_edit(p))
            .filter_map(|p| match self.get(p)? {
                v if play_time::noted(p).is_some() => play_time::shown(&play_time::noted(p)?, self.root, v),
                Value::Number(n) => Some(widgets::number_shown(n)),
                Value::Object(_) | Value::Array(_) => None,
                v => Some(widgets::display(v)),
            })
            .collect();
        texts.into_iter().map(|t| ui.fonts(|f| f.layout_no_wrap(t, font.clone(), Color32::WHITE).size().x + widgets::LOCK_W)).fold(0.0, f32::max).min(400.0)
    }

    /// The number `text` at `p` stands for, when the save wrote it with an exponent. Once edited
    /// it is in plain digits, and still a number.
    fn exponent(&self, p: &str, text: &str) -> Option<serde_json::Number> {
        exponent_number(text).or_else(|| {
            let was = self.baseline.pointer(p)?.as_str()?;
            exponent_number(was).and_then(|_| text.parse::<i64>().ok()).map(Into::into)
        })
    }

    /// `editor`, whose controls are named `name` for a screen reader.
    pub fn editor_named(&mut self, ui: &mut Ui, p: &str, width: f32, name: &str) {
        note_shown(p, name);
        self.editor_as(ui, p, width, name, true, false);
    }

    fn editor_as(&mut self, ui: &mut Ui, p: &str, width: f32, name: &str, copyable: bool, yes_no: bool) {
        match play_time::noted(p) {
            Some(time) => self.time_editor(ui, p, width, name, copyable, &time),
            None => self.own_editor(ui, p, width, name, copyable, yes_no),
        }
    }

    /// The editor of a play time: its hours and its minutes, whatever the save counts in.
    fn time_editor(&mut self, ui: &mut Ui, p: &str, width: f32, name: &str, copyable: bool, time: &play_time::Time) {
        let Some(v) = self.get(p).cloned() else { return };
        if self.can_edit(p) {
            note_time_shown(p, time);
            note_shown(p, name);
            if let play_time::Time::Clock(m) = time {
                note_shown(m, name);
            }
        }
        let name_opt = Some(name).filter(|n| copyable && !n.is_empty());
        let mut opts = widgets::EditOpts { tree: self.tree, baseline: Some(self.baseline).filter(|_| self.modified(p)), name: name_opt, spoken: Some(name), kind: self.tree.map(|t| t.kind_name.as_str()), show_in_tree: true, reset_button: true, most: self.most(p) };
        let out = match time {
            play_time::Time::Clock(m) if self.can_edit(p) => {
                let places = [p, m.as_str()];
                ui.horizontal(|ui| {
                    widgets::time_boxes(ui, |ui, i| {
                        let before = self.edits.len();
                        widgets::compact(|| self.own_editor(ui, places[i], widgets::time_box(i), name, copyable, false));
                        // The hours are in the other box.
                        for (_, v) in self.edits[before..].iter_mut().filter(|(at, v)| at == m && v.as_f64() > Some(59.0)) {
                            *v = Value::from(59);
                        }
                        true
                    });
                });
                return;
            }
            play_time::Time::Count(per) if self.can_edit(p) => {
                if self.modified(p) {
                    note_edited(ui);
                }
                #[cfg(test)]
                crate::layout_check::note_editor(p);
                ui.push_id(("play_time", p), |ui| ui.horizontal(|ui| widgets::time_editor(ui, p, &v, *per, &opts)).inner).inner
            }
            _ => {
                let Some(shown) = play_time::shown(time, self.root, &v) else { return };
                opts.reset_button = false;
                widgets::value_editor_ex(ui, p, &Value::String(shown), false, width, &opts)
            }
        };
        if out.go_to_tree {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(SHOW_IN_TREE), p.to_string()));
        }
        if let Some(v) = out.edit {
            self.set(p, v);
        }
    }

    fn own_editor(&mut self, ui: &mut Ui, p: &str, width: f32, name: &str, copyable: bool, yes_no: bool) {
        let Some(v) = self.get(p).cloned() else { return };
        if self.modified(p) {
            note_edited(ui);
        }
        let editable = self.can_edit(p);
        #[cfg(test)]
        if editable {
            crate::layout_check::note_editor(p);
        }
        // An id the screen has names for: the name stands in for it until something is picked.
        let named = simple::picks::at(p, &v, self.root);
        let id = v.clone();
        let v = named.as_ref().map_or(v, |n| Value::String(n.shown.clone()));
        let choices = match &named {
            _ if !editable => None,
            Some(n) => Some(n.names().clone()),
            None => self.tree.and_then(|t| t.choices(p)),
        };
        // One group, so a number's box and its −/+ stay in one cell of a grid.
        let mut opts = widgets::EditOpts { tree: self.tree, baseline: Some(self.baseline).filter(|_| self.modified(p)), name: Some(name).filter(|n| copyable && !n.is_empty()), spoken: Some(name), kind: self.tree.map(|t| t.kind_name.as_str()), show_in_tree: true, reset_button: true, most: self.most(p) };
        // A value shown twice on one screen (a hero tile and its panel row) got the same widget
        // ids for both boxes: they shared focus and the debug build painted ID-clash warnings.
        // The first box keeps its ids; later ones this frame are told apart by their count.
        let seen = egui::Id::new(("game_editor_seen", p));
        let frame = ui.ctx().cumulative_pass_nr();
        let dup = ui.ctx().data_mut(|d| {
            let (f, n) = d.get_temp::<(u64, u32)>(seen).unwrap_or((u64::MAX, 0));
            let n = if f == frame { n + 1 } else { 0 };
            d.insert_temp(seen, (frame, n));
            n
        });
        // GameMaker INI files keep numbers as text with six decimals ("0.600000"): they are
        // edited as numbers and written back the same way.
        let gm = match &v {
            Value::String(s) if choices.is_none() => gamemaker_number(s),
            _ => None,
        };
        // Large numbers some games write as "3.1838e+006" read as 3,183,800 and are written
        // back in plain digits.
        let exponent = match &v {
            Value::String(s) if choices.is_none() => self.exponent(p, s),
            _ => None,
        };
        // Yes/no values kept as the text "True"/"False" (.NET) or as 0 and 1 get a switch and are
        // written back the way they were.
        let flag = editable && choices.is_none() && (matches!(v.as_str(), Some("True" | "False")) || (yes_no && matches!(v.as_i64(), Some(0 | 1))));
        let old = v.clone();
        let v = match gm.and_then(serde_json::Number::from_f64).or_else(|| exponent.clone()) {
            Some(n) => Value::Number(n),
            None if flag => Value::Bool(v == "True" || v == 1),
            None => v,
        };
        // Read as a number, the value no longer equals the text it was opened with.
        if (gm.is_some() || exponent.is_some()) && !self.modified(p) {
            opts.baseline = None;
        }
        let body = |ui: &mut Ui| match (&choices, &v) {
            (Some(list), Value::String(cur)) => {
                let e = widgets::choice_editor_named(ui, p, cur, list, width, name);
                let e = match &named {
                    Some(n) => e.and_then(|v| n.value(v.as_str()?, &id)),
                    None => e,
                };
                e.or_else(|| widgets::reset_button(ui, p, &v, editable, &opts))
            }
            _ => {
                let o = widgets::value_editor_ex(ui, p, &v, editable, width, &opts);
                if o.go_to_tree {
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(SHOW_IN_TREE), p.to_string()));
                }
                o.edit
            }
        };
        let out = if dup == 0 { ui.horizontal(body).inner } else { ui.push_id(("dup", dup), |ui| ui.horizontal(body).inner).inner };
        if let Some(nv) = out {
            let nv = match (gm, &nv) {
                (Some(_), Value::Number(n)) => Value::String(format!("{:.6}", n.as_f64().unwrap_or(0.0))),
                (None, Value::Bool(on)) if flag && old.is_string() => Value::from(if *on { "True" } else { "False" }),
                (None, Value::Bool(on)) if flag => Value::from(i64::from(*on)),
                (None, Value::Number(n)) if exponent.is_some() => Value::String(widgets::number_text(n)),
                _ => nv,
            };
            self.set(p, nv);
        }
    }

    /// For table cells: the normal editor, or the compact one on a narrow screen and in a panel
    /// they would make too wide.
    pub fn cell(&mut self, ui: &mut Ui, p: &str, width: f32) {
        if ui.ctx().screen_rect().width() < 640.0 || TIGHT_CELLS.get() {
            self.compact(ui, p, width.min(72.0));
        } else {
            self.editor(ui, p, width);
        }
    }

    /// The editor of a value that is only ever 0 or 1, as a switch.
    pub fn switch(&mut self, ui: &mut Ui, p: &str, width: f32) {
        let name = spoken_name(ui, p);
        self.editor_as(ui, p, width, &name, false, true);
    }

    /// An editor without −/+ buttons, for tables with many columns.
    pub fn compact(&mut self, ui: &mut Ui, p: &str, width: f32) {
        widgets::compact(|| self.editor(ui, p, width));
    }

    /// "Label   [editor]" for use inside a two-column `egui::Grid`.
    pub fn grid_row(&mut self, ui: &mut Ui, label: &str, p: &str, width: f32) {
        self.grid_row_as_is(ui, tr_any(self.time_label(label, p)), p, width);
    }

    /// `grid_row` for a name that is never translated.
    pub fn grid_row_as_is(&mut self, ui: &mut Ui, label: &str, p: &str, width: f32) {
        // A grid doesn't say how wide its panel is: the edge of a panel's content on a phone.
        let right = ui.clip_rect().right() - 33.0;
        self.grid_row_to(ui, label, p, width, right);
    }

    /// `grid_row_as_is` in a grid that ends at `right`.
    fn grid_row_to(&mut self, ui: &mut Ui, label: &str, p: &str, width: f32, right: f32) {
        if self.get(p).is_none() {
            return;
        }
        // Lists like this mix small limits with amounts of money.
        let beside = widgets::beside_box_up_to(ui, "9,999,999");
        if crate::touch::phone(ui) {
            // A long name takes more lines, so that the box and the button beside it stay in sight.
            let room = right - ui.cursor().left() - 12.0 - beside - 64.0;
            let font = egui::TextStyle::Body.resolve(ui.style());
            let words = ui.fonts(|f| f.layout(label.to_string(), font, Color32::WHITE, room.max(90.0)).size());
            ui.vertical(|ui| {
                ui.set_max_width(words.x.ceil() + 1.0);
                // Level with the middle of the box.
                ui.add_space(((ui.spacing().interact_size.y - words.y) / 2.0).max(0.0));
                self.label_as_is(ui, label, p);
            });
        } else {
            self.label_as_is(ui, label, p);
        }
        ui.horizontal(|ui| {
            if crate::touch::phone(ui) {
                // The grid offers the width of a column here; the row goes on to the edge.
                ui.set_max_width((right - ui.cursor().left()).max(120.0));
            }
            // The box gives way to the bigger buttons beside it.
            let width = if crate::touch::on() { width.min((ui.available_width() - beside).max(64.0)) } else { width };
            self.editor_named(ui, p, width, label)
        });
        ui.end_row();
    }

    /// "Label [editor]" with the label cut to `label_w`, so columns of them line up.
    pub fn row_fixed(&mut self, ui: &mut Ui, label: &str, p: &str, label_w: f32, width: f32) {
        self.row_fixed_as_is(ui, tr_any(self.time_label(label, p)), p, label_w, width);
    }

    /// The caption of the value at `p`: a play time is captioned without the unit the save counts
    /// in, as it is shown in hours and minutes.
    pub fn time_label<'l>(&self, label: &'l str, p: &str) -> &'l str {
        play_time::note(self.root, label, p).unwrap_or(label)
    }

    /// The room the two boxes of the play time at `p` take, 0 for any other value.
    fn time_room(&self, ui: &Ui, p: &str) -> f32 {
        if play_time::noted(p).is_none() || !self.can_edit(p) {
            return 0.0;
        }
        widgets::time_width(ui) + if !self.modified(p) { 0.0 } else if crate::touch::on() { 56.0 } else { TIME_RESET_W }
    }

    /// `row_fixed` for a name that is never translated.
    pub fn row_fixed_as_is(&mut self, ui: &mut Ui, label: &str, p: &str, label_w: f32, width: f32) {
        if self.get(p).is_none() {
            return;
        }
        // Never wider than the editor and its −/+ leave room for, so a narrow column doesn't push them out.
        // A name wider than its column takes the room that is left (up to what the editor and its −/+
        // leave free) instead of being cut short; only when even that is too little does it shorten.
        let room = (ui.available_width() - (width + widgets::beside_box(ui)).max(self.time_room(ui, p))).max(56.0);
        let text_w = ui.fonts(|f| f.layout_no_wrap(label.to_string(), egui::TextStyle::Body.resolve(ui.style()), Color32::WHITE).size().x);
        let label_w = label_w.max(text_w.ceil() + 2.0).min(room);
        ui.horizontal(|ui| {
            // A value that is only shown is as tall as one with a box, so the rows keep their pace.
            ui.set_min_height(ui.spacing().interact_size.y);
            let c = if self.modified(p) { theme::fg(ui, theme::MODIFIED) } else { ui.visuals().text_color() };
            ui.allocate_ui_with_layout(egui::vec2(label_w, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(label_w);
                let r = ui.add(egui::Label::new(RichText::new(label).color(c)).truncate());
                find_mark(ui, r.rect, label);
                let r = self.hint(r, p);
                // A name cut short shows in full on hover.
                if r.hovered() && ui.fonts(|f| f.layout_no_wrap(label.to_string(), egui::TextStyle::Body.resolve(ui.style()), c).size().x) > label_w {
                    r.on_hover_text(label);
                }
            });
            self.editor_named(ui, p, width, label);
        });
    }

    /// A field's label, orange when it was changed.
    pub fn label(&self, ui: &mut Ui, label: &str, p: &str) {
        self.label_as_is(ui, tr_any(self.time_label(label, p)), p);
    }

    /// `label` for a name that is never translated (an item's name from the game).
    pub fn label_as_is(&self, ui: &mut Ui, label: &str, p: &str) {
        let c = if self.modified(p) { theme::fg(ui, theme::MODIFIED) } else { ui.visuals().text_color() };
        let r = ui.label(RichText::new(label).color(c));
        find_mark(ui, r.rect, label);
        self.hint(r, p);
        self.name_value(ui, p, label);
    }

    /// On a touch screen a tap on the name of a value shows what pointing at its box shows with a
    /// mouse: a tap on the box starts typing.
    fn hint(&self, name: egui::Response, p: &str) -> egui::Response {
        if !crate::touch::on() || !name.hovered() {
            return name;
        }
        let opts = widgets::EditOpts { tree: self.tree, baseline: Some(self.baseline), kind: self.tree.map(|t| t.kind_name.as_str()), most: self.most(p), ..Default::default() };
        match self.get(p).filter(|_| self.can_edit(p)).and_then(|v| widgets::hover_extra(&opts, p, v)) {
            Some(text) => name.on_hover_text(text),
            None => name,
        }
    }

    /// What a screen reader calls the editor of `p` drawn later this frame.
    pub fn name_value(&self, ui: &Ui, p: &str, name: &str) {
        let frame = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|d| d.insert_temp(label_id(p), (frame, name.to_string())));
    }

    /// A compact tile: small caption, big value with its editor.
    pub fn tile(&mut self, ui: &mut Ui, caption: &str, p: &str, accent: Color32) {
        if self.get(p).is_none() {
            return;
        }
        let caption = self.time_label(caption, p);
        let time = play_time::noted(p).filter(|_| self.can_edit(p));
        if caption == "Play time" || play_time::noted(p).is_some() {
            note_time(ui);
        }
        let caption = tr_any(caption);
        let modified = self.modified(p);
        // Long numbers (money in the trillions) get a wider tile instead of being cut off.
        let digits = self.get(p).map(|v| v.to_string().len()).unwrap_or(0) as f32;
        let need = digits * 11.0 + 18.0;
        // Small whole numbers get −/+ beside the box (kept on a phone too: a tile has the room);
        // big ones (experience, gold) are typed and use the whole width.
        // All the tiles of a header have them, or none. Half a phone has no room for them beside
        // a grouped number ("3,745").
        let past = self.past_steps(p) || (time.is_none() && digits >= 4.0 && ui.ctx().screen_rect().width() < 640.0 && self.get(p).is_some_and(Value::is_number) && self.can_edit(p));
        let apart = ui.ctx().data_mut(|d| {
            let (before, now) = d.get_temp::<(bool, bool)>(egui::Id::new(HERO_BIG))?;
            d.insert_temp(egui::Id::new(HERO_BIG), (before, now || past));
            Some(before)
        });
        let phone = crate::touch::phone(ui);
        let steps = time.is_none() && !phone && !apart.unwrap_or(past) && self.get(p).is_some_and(widgets::steps) && self.can_edit(p);
        // The limit after the box ("/ 99") needs room as well.
        let cap = self.get(p).filter(|v| time.is_none() && v.is_number() && self.can_edit(p) && (phone || ui.ctx().screen_rect().width() >= 520.0)).and_then(|v| widgets::cap_shown(self.tree, p, self.most(p)).filter(|(hi, _)| v.as_f64() <= hi.as_f64()));
        // On a phone it stands in a row of its own if half a row has no room for its Max button.
        let firm = time.is_some() || (phone && cap.is_some());
        let cap_w = match &cap {
            Some((_, text)) if crate::touch::on() => widgets::max_width(ui, text) + 8.0,
            Some((_, text)) => ui.fonts(|f| f.layout_no_wrap(format!("/ {text}"), crate::theme::font(crate::theme::size::PANEL), Color32::WHITE).size().x) + 16.0,
            // The button that takes the change back.
            None if phone && modified => 56.0,
            None => 0.0,
        };
        let whole = self.get(p).is_some_and(|v| v.as_i64().is_some() || v.as_u64().is_some());
        let after = cap_w + if !steps { 8.0 } else if crate::touch::on() { 116.0 } else { 76.0 };
        // The box never gets narrower than 50 (see below).
        let need = if time.is_some() { self.time_room(ui, p) } else if phone { need.max(60.0) } else { need };
        tile_frame_in(ui, accent, modified, need + after, firm, |ui| {
            let r = ui.add(egui::Label::new(RichText::new(caption).size(crate::theme::size::CAPTION).color(caption_color(ui))).truncate());
            find_mark(ui, r.rect, caption);
            self.hint(r, p);
            ui.horizontal(|ui| {
                ui.style_mut().override_font_id = Some(crate::theme::font(crate::theme::size::PANEL));
                let room = ui.available_width() - after;
                let w = if steps || whole { room.clamp(50.0, 104.0f32.max(need)) } else { room.clamp(60.0, 160.0f32.max(need)) };
                note_shown(p, caption);
                widgets::steps_if(steps, || widgets::with_steppers(|| self.editor_as(ui, p, w, caption, true, false)));
            });
        });
    }

    /// An attribute line with a bar, for a value whose top is a real limit of the game
    /// (`max`). Every call carries a `// cap:` note saying where the limit comes from; a value
    /// that can go higher uses `attribute_open`, which has the same line without the bar.
    pub fn capped_attribute(&mut self, ui: &mut Ui, name: &str, p: &str, max: f64, color: Color32) {
        self.attribute_line(ui, name, p, Some((max, color)));
    }

    /// An attribute line with no bar: name, then the value with −/+. For values that can go
    /// past any fixed top, or whose limit isn't known.
    pub fn attribute_open(&mut self, ui: &mut Ui, name: &str, p: &str) {
        self.attribute_line(ui, name, p, None);
    }

    /// `grid_row`s for `(label, pointer, editor width)` rows in a label/editor grid, split into
    /// columns where the panel is wide (one on a phone). Rows the save doesn't have are left out.
    pub fn value_grid<L: AsRef<str>, P: AsRef<str>>(&mut self, ui: &mut Ui, id: impl std::hash::Hash + Copy, rows: &[(L, P, f32)]) {
        let rows: Vec<(&str, &str, f32)> = rows.iter().map(|(l, p, w)| (l.as_ref(), p.as_ref(), *w)).filter(|(_, p, _)| self.get(p).is_some()).collect();
        let parts: HashSet<String> = rows.iter().flat_map(|(l, p, _)| play_time::parts(self.root, l, p)).collect();
        let rows: Vec<(&str, &str, f32)> = rows.into_iter().filter(|r| !parts.contains(r.1)).map(|(l, p, w)| (self.time_label(l, p), p, w)).collect();
        let beside = widgets::beside_box(ui);
        // With a finger's bigger buttons the boxes give way, not the names: those keep 90 (see below).
        let most = if crate::touch::on() { (ui.available_width() - 90.0 - 12.0 - beside).max(64.0) } else { f32::INFINITY };
        // A small window has no room for a wide number box with its −/+ and limit.
        let small = !crate::touch::on() && ui.ctx().screen_rect().width() < 640.0;
        let number = |p: &str| small && self.get(p).is_some_and(Value::is_number);
        let rows: Vec<(&str, &str, f32)> = rows.into_iter().map(|(l, p, w)| (l, p, w.min(if number(p) { 110.0 } else { most }))).collect();
        let widest = rows.iter().map(|(_, p, w)| w.max(self.time_room(ui, p) - beside)).fold(0.0, f32::max);
        let steps = self.step_together(rows.iter().map(|r| r.1));
        row_columns(ui, (widest + 12.0 + beside + 110.0).max(360.0), rows.len(), |ui, range, col| {
            // A long label is held to the room left of its box (and −/+) and wraps: on a phone it went
            // past the edge, on a desktop it left the panel one half-empty column.
            let grid = egui::Grid::new((id, col)).num_columns(2).spacing([12.0, 6.0]).max_col_width((ui.available_width() - widest - 12.0 - beside).max(90.0));
            let right = ui.max_rect().right();
            grid.show(ui, |ui| {
                widgets::steps_if(steps, || {
                    for (label, p, w) in &rows[range] {
                        self.grid_row_to(ui, tr_any(label), p, *w, right);
                    }
                });
            });
        });
    }

    /// `attribute_open` lines for `(name, pointer)` rows, in columns where the panel is wide (one
    /// on a phone), so a panel of stats isn't mostly empty. Rows the save doesn't have are left out.
    pub fn open_attributes<L: AsRef<str>, P: AsRef<str>>(&mut self, ui: &mut Ui, rows: &[(L, P)]) {
        let rows: Vec<(&str, &str)> = rows.iter().map(|(l, p)| (l.as_ref(), p.as_ref())).filter(|(_, p)| self.num(p).is_some()).collect();
        let steps = self.step_together(rows.iter().map(|r| r.1));
        row_columns(ui, 300.0, rows.len(), |ui, range, _| {
            widgets::steps_if(steps, || {
                for (name, p) in &rows[range] {
                    self.attribute_open(ui, name, p);
                }
            });
        });
    }

    fn attribute_line(&mut self, ui: &mut Ui, name: &str, p: &str, cap: Option<(f64, Color32)>) {
        let name = tr_any(name);
        let Some(n) = self.num(p) else { return };
        // The lines of one column share a name width: the id of the column they sit in.
        let group = ui.id();
        ui.horizontal(|ui| {
            let c = if self.modified(p) { theme::fg(ui, theme::MODIFIED) } else { ui.visuals().strong_text_color() };
            // The widest box so far, so the boxes of a column line up and so do the bars after them.
            let font = egui::TextStyle::Body.resolve(ui.style());
            let own = self.get(p).map(|v| match v {
                Value::Number(n) => widgets::number_shown(n),
                other => widgets::display(other),
            });
            let own = own.map_or(0.0, |t| ui.fonts(|f| f.layout_no_wrap(t, font, Color32::WHITE).size().x) + 20.0);
            let own = own.clamp(if n.fract().abs() > 1e-9 { 84.0 } else { 52.0 }, 130.0).ceil();
            let key = egui::Id::new(("attribute_box", group));
            let (frame, now, before) = ui.data(|d| d.get_temp::<(u64, f32, f32)>(key)).unwrap_or((0, 0.0, 0.0));
            let this = ui.ctx().cumulative_pass_nr();
            let (now, before) = if frame == this { (now, before) } else { (0.0, now) };
            ui.data_mut(|d| d.insert_temp(key, (this, now.max(own), before)));
            let box_w = own.max(before);
            // A bar takes at least 38 px after the box, so the name leaves room for it too.
            let label_w = attribute_label_width(ui, group, name, box_w + if cap.is_some() { 38.0 } else { 0.0 });
            ui.allocate_ui_with_layout(egui::vec2(label_w, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(label_w);
                let r = ui.add(egui::Label::new(RichText::new(name).color(c)).truncate());
                find_mark(ui, r.rect, name);
                self.hint(r, p);
            });
            // Decimals need a wider box than whole numbers. The line has room for −/+ on a phone.
            // A value that is only shown keeps that width too, so the bars start in line.
            let left = ui.cursor().left();
            note_shown(p, name);
            widgets::with_steppers(|| self.editor_as(ui, p, box_w, name, false, false));
            if let Some((max, color)) = cap {
                ui.add_space((left + box_w - ui.cursor().left()).max(0.0));
                let w = (ui.available_width() - 8.0).max(30.0);
                bar(ui, w, (n / max) as f32, color, None);
            }
        });
    }

    /// A difficulty (or game mode) selector: one button per level, writing the value in the
    /// type the save already uses (number or text). `levels` are (name, stored value).
    pub fn difficulty(&mut self, ui: &mut Ui, caption: &str, p: &str, levels: &[(&str, Value)]) {
        let caption = tr_any(caption);
        let Some(cur) = self.get(p).cloned() else { return };
        note_shown(p, caption);
        let editable = self.can_edit(p);
        let levels = levels_as_saved(&cur, levels);
        let same = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => x == y,
            _ => a == b,
        };
        let modified = self.modified(p);
        if modified {
            note_edited(ui);
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            let c = if modified { theme::fg(ui, theme::MODIFIED) } else { ui.visuals().text_color() };
            let r = ui.label(RichText::new(caption).color(c));
            find_mark(ui, r.rect, caption);
            for (name, v) in &levels {
                let on = same(&cur, v);
                if ui.add_enabled(editable, egui::SelectableLabel::new(on, tr_any(name))).clicked() && !on {
                    pick = Some(v.clone());
                }
            }
            if !levels.iter().any(|(_, v)| same(&cur, v)) {
                ui.weak(trf("(now {0})", &[&(widgets::display_shown(&cur))]));
            }
        });
        if let Some(v) = pick {
            self.set(p, v);
        }
    }

    /// A toggle chip for an on/off value.
    pub fn chip(&mut self, ui: &mut Ui, label: &str, p: &str, color: Color32) {
        self.chip_as_is(ui, tr_any(label), p, color);
    }

    /// `chip` for a name that is never translated (a character's or an item's name from the game).
    pub fn chip_as_is(&mut self, ui: &mut Ui, label: &str, p: &str, color: Color32) {
        let Some(v) = self.get(p).cloned() else { return };
        note_shown(p, label);
        let on = self.flag(p);
        let editable = self.can_edit(p);
        let modified = self.modified(p);
        if modified {
            note_edited(ui);
        }
        let color = accent_of(ui, color);
        let fill = if on { color } else { ui.visuals().widgets.inactive.bg_fill };
        // A chip that can't be changed is drawn faded, so its text is picked for the faded fill.
        let text_c = if on { theme::text_on(if editable && ui.is_enabled() { fill } else { ui.visuals().gray_out(fill) }) } else { theme::dim(ui) };
        let mut btn = egui::Button::new(RichText::new(label).color(text_c).size(crate::theme::size::CAPTION)).fill(fill);
        if modified {
            btn = btn.stroke(egui::Stroke::new(1.5_f32, theme::fg(ui, theme::MODIFIED)));
        }
        let r = ui.add_enabled(editable, btn);
        find_mark(ui, r.rect, label);
        if r.clicked() {
            // Keep the value's own type: true/false, 1/0 or "true"/"false".
            let nv = match v {
                Value::Bool(_) => Value::Bool(!on),
                Value::String(_) => Value::String((!on).to_string()),
                _ => Value::from(i64::from(!on)),
            };
            self.set(p, nv);
        }
    }
}

// ------------------------------------------------------------------ layout pieces

/// The colour of the open game's screen, where its series or its definition names one.
const GAME_COLOR: &str = "game_color";
/// The colour a screen gave its header card, and the game colour drawn in its place.
const ACCENT: &str = "game_accent";
/// Facts about the open file for the header card: (caption, value, hover text).
const HEADER_FACTS: &str = "game_header_facts";

/// Facts about the open file the header card shows beside the title (when it was last saved,
/// play time), set by the window before it draws the screen. They are about the file, so a
/// screen drawn alone (a test, a dialog) has none.
pub fn set_header_facts(ctx: &egui::Context, facts: Vec<(String, String, String)>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(HEADER_FACTS), facts));
}

fn header_facts(ui: &Ui) -> Vec<(String, String, String)> {
    ui.ctx().data(|d| d.get_temp(egui::Id::new(HEADER_FACTS))).unwrap_or_default()
}

/// `c`, or the game's colour where `c` is the colour the screen gave its header card.
pub fn accent_of(ui: &Ui, c: Color32) -> Color32 {
    match ui.ctx().data(|d| d.get_temp::<(Color32, Color32)>(egui::Id::new(ACCENT))) {
        Some((from, to)) if from == c => to,
        _ => c,
    }
}

/// A number written as text with a signed exponent ("3.1838e+006"), when it is a whole number
/// of up to 15 digits.
fn exponent_number(s: &str) -> Option<serde_json::Number> {
    let (mantissa, exp) = s.split_once(['e', 'E'])?;
    let digits = exp.strip_prefix('+').filter(|d| (2..=3).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()));
    let plain = mantissa.strip_prefix('-').unwrap_or(mantissa);
    if digits.is_none() || !plain.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<f64>().ok().filter(|f| f.fract() == 0.0 && f.abs() < 1e15).map(|f| (f as i64).into())
}

/// A number GameMaker wrote as text: digits, a point and exactly six decimals ("110.000000").
pub fn gamemaker_number(s: &str) -> Option<f64> {
    let t = s.strip_prefix('-').unwrap_or(s);
    let (whole, frac) = t.split_once('.')?;
    let ok = !whole.is_empty() && whole.len() <= 15 && whole.bytes().all(|b| b.is_ascii_digit()) && frac.len() == 6 && frac.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| s.parse().ok()).flatten()
}

/// The header card: the character's name in the game's colour and a line under it, below a thin
/// line in the same colour.
pub fn hero(ui: &mut Ui, accent: Color32, title: &str, subtitle: &str, add: impl FnOnce(&mut Ui)) {
    let subtitle = tr_any(subtitle);
    // The game's own colour, or the one nearest to what the screen asks for. Bars, chips
    // and tiles in the colour it gave here take it too (see `accent_of`).
    let named: Option<Color32> = ui.ctx().data(|d| d.get_temp(egui::Id::new(GAME_COLOR)));
    let color = named.unwrap_or_else(|| theme::game_color(theme::nearest_game_color(accent), ""));
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(ACCENT), (accent, color)));
    let accent = color;
    // A screen whose tiles already show the play time doesn't get it twice (known from the
    // frame before, as the tiles are drawn after the title).
    let tiles_have_time = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new(HERO_TIME))).unwrap_or(false);
    let time_caption = tr("Play time");
    let facts: Vec<_> = header_facts(ui).into_iter().filter(|(c, _, _)| !(tiles_have_time && c == time_caption)).collect();
    // The play time shown at the right isn't repeated in the subtitle ("15 h 17 min played").
    let subtitle = if facts.iter().any(|(c, _, _)| *c == time_caption) { play_time::left_out(&subtitle) } else { subtitle.to_string() };
    // A longer subtitle or a full sentence describes the screen, and may be cut short (below).
    let long_subtitle = subtitle.chars().count() > 120 || subtitle.trim_end().ends_with(['.', '\u{3002}']);
    let fill = ui.visuals().window_fill;
    let resp = egui::Frame::none().fill(fill).inner_margin(if crate::touch::phone(ui) { egui::Margin::symmetric(12.0, 8.0) } else { egui::Margin::symmetric(18.0, 14.0) }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // On a wide window the facts about the file (when it was saved, play time) sit at the
        // right of the title; on a phone they follow the subtitle as one line.
        let phone = ui.ctx().screen_rect().width() < 640.0;
        let measure = |ui: &Ui, t: &str, size: f32| ui.fonts(|f| f.layout_no_wrap(t.to_string(), crate::theme::font(size), Color32::WHITE).size().x);
        let facts_w: f32 = facts.iter().map(|(c, v, _)| measure(ui, c, crate::theme::size::CAPTION).max(measure(ui, v, crate::theme::size::BODY))).sum::<f32>()
            + 24.0 * facts.len() as f32;
        let side = !phone && !facts.is_empty() && facts_w < ui.available_width() * 0.45;
        let left_w = if side { ui.available_width() - facts_w } else { ui.available_width() };
        let top_right = ui.max_rect().right_top().max(ui.cursor().left_top());
        // On a touch phone a short subtitle and the facts share a line: the values are near.
        let one_line = crate::touch::phone(ui) && !long_subtitle && !facts.is_empty();
        let subtitle = if one_line {
            let all = (!subtitle.is_empty()).then(|| subtitle.clone()).into_iter().chain(facts.iter().map(|(c, v, _)| crate::i18n::labelled(c, v)));
            all.collect::<Vec<_>>().join("  \u{00B7}  ")
        } else {
            subtitle
        };
        ui.vertical(|ui| {
            ui.set_max_width(left_w);
            let r = ui.label(crate::theme::title(title).color(theme::fg(ui, accent)));
            find_mark(ui, r.rect, title);
            if !subtitle.is_empty() {
                let color = ui.visuals().text_color();
                // A description longer than three lines would push the tiles out of sight on a
                // small window: its first sentence shows, the rest behind "More" (like the note
                // bar under the toolbar).
                let lines = ui.fonts(|f| f.layout(subtitle.clone(), crate::theme::font(crate::theme::size::BODY), color, ui.available_width()).rows.len());
                let first = subtitle.match_indices(". ").map(|(i, _)| i + 1).find(|&i| i >= 40 && i + 1 < subtitle.len());
                match first.filter(|_| long_subtitle && lines > 3) {
                    Some(cut) => {
                        let id = egui::Id::new(("hero_more", title));
                        let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                        let shown = if open { subtitle.as_str() } else { &subtitle[..cut] };
                        ui.label(RichText::new(shown).size(crate::theme::size::BODY).color(color));
                        if crate::widgets::small_button(ui, if open { tr("Less") } else { tr("More") }).clicked() {
                            ui.data_mut(|d| d.insert_temp(id, !open));
                        }
                    }
                    None => {
                        ui.label(RichText::new(&subtitle).size(crate::theme::size::BODY).color(color));
                    }
                }
            }
            if !side && !facts.is_empty() && !one_line {
                let line: Vec<String> = facts.iter().map(|(c, v, _)| crate::i18n::labelled(c, v)).collect();
                ui.label(crate::theme::caption(line.join("  \u{00B7}  ")).color(caption_color(ui)));
            }
        });
        if side {
            // Drawn over the right of the title's lines, which are taller than the facts.
            let top = egui::pos2(ui.max_rect().right(), top_right.y);
            // Each fact gets its own column, at the width it was measured at, from the right.
            let mut x = top.x;
            for (c, v, tip) in facts.iter().rev() {
                let w = measure(ui, c, crate::theme::size::CAPTION).max(measure(ui, v, crate::theme::size::BODY));
                let rect = egui::Rect::from_min_max(egui::pos2(x - w - 2.0, top.y), egui::pos2(x, top.y + 60.0));
                x -= w + 24.0;
                let mut col = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
                col.label(crate::theme::caption(c.as_str()).color(caption_color(&col)));
                col.label(RichText::new(v.as_str()).size(crate::theme::size::BODY).color(col.visuals().strong_text_color()));
                if !tip.is_empty() {
                    col.interact(col.min_rect(), col.id().with("fact_tip"), egui::Sense::hover()).on_hover_text(tip.as_str());
                }
            }
        }
        ui.add_space(6.0);
        // Tiles count themselves, so on a phone the last of an odd number can fill its row
        // (see `tile_frame_min`); the count is known from the frame before.
        let key = ui.id().with("hero_tiles");
        let before = ui.ctx().data(|d| d.get_temp::<usize>(key)).unwrap_or(0);
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::new(HERO_TILES), (before, 0usize));
            d.insert_temp(egui::Id::new(HERO_TIME_NOW), false);
            let big = d.get_temp::<bool>(key.with("big")).unwrap_or(false);
            d.insert_temp(egui::Id::new(HERO_BIG), (big, false));
        });
        // A header with no tiles doesn't keep an empty line for them.
        let bare = key.with("bare");
        let line = if ui.ctx().data(|d| d.get_temp::<bool>(bare)).unwrap_or(false) { 0.0 } else { ui.spacing().interact_size.y };
        let wrapped = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
        let empty = ui
            .allocate_ui_with_layout(egui::vec2(ui.available_width(), line), wrapped, |ui| {
                add(ui);
                ui.min_rect().width() < 1.0
            })
            .inner;
        if empty != (line == 0.0) {
            ui.ctx().data_mut(|d| d.insert_temp(bare, empty));
            ui.ctx().request_repaint();
        }
        let now = ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new(HERO_TIME_NOW))).unwrap_or(false);
        if now != tiles_have_time {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(HERO_TIME), now));
            ui.ctx().request_repaint();
        }
        if let Some((_, big)) = ui.ctx().data_mut(|d| d.remove_temp::<(bool, bool)>(egui::Id::new(HERO_BIG))).filter(|(was, big)| was != big) {
            ui.ctx().data_mut(|d| d.insert_temp(key.with("big"), big));
            ui.ctx().request_repaint();
        }
        let drawn = ui.ctx().data_mut(|d| d.remove_temp::<(usize, usize)>(egui::Id::new(HERO_TILES))).map_or(0, |(_, n)| n);
        if drawn != before {
            ui.ctx().data_mut(|d| d.insert_temp(key, drawn));
            ui.ctx().request_repaint();
        }
    });
    let r = resp.response.rect;
    theme::double_edge(ui, r, theme::edge_color(theme::Look::of(ui.visuals())));
    ui.painter().rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(r.width(), HERO_LINE)), 0.0, accent);
    ui.add_space(10.0);
    if ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new(QA_AFTER_HERO))).is_some() {
        quick_strip(ui);
    }
}

/// How many bytes at the start of every tab's title are the same words before a colon
/// ("Harmony of Dissonance: Slot 1", "Harmony of Dissonance: Inventory").
pub fn shared_start<'a>(mut titles: impl Iterator<Item = &'a str> + Clone) -> usize {
    let first = titles.clone().next().unwrap_or_default();
    let end = first.rmatch_indices(": ").map(|(i, _)| i + 2).find(|&n| titles.clone().all(|t| t.starts_with(&first[..n]) && t.len() > n));
    end.filter(|_| titles.nth(1).is_some()).unwrap_or(0)
}

/// The title as its tab shows it. What is left after the shared words starts a label of its own
/// ("Slot 1: characters" becomes "Characters").
pub fn tab_name<'a>(title: &'a str, shared: usize, lang: &str) -> std::borrow::Cow<'a, str> {
    let rest = &title[shared..];
    let mut chars = rest.chars();
    match chars.next() {
        Some(c) if shared > 0 && c.is_lowercase() => {
            let first = if c == 'i' && lang == "tr" { "İ".to_string() } else { c.to_uppercase().collect() };
            (first + chars.as_str()).into()
        }
        _ => rest.into(),
    }
}

/// Whether `title` only says again what the open tab or page is called, so it need not stand
/// above its content too.
fn repeats_tab(ui: &Ui, title: &str) -> bool {
    let ctx = ui.ctx();
    if ctx.data(|d| d.get_temp::<usize>(egui::Id::new(SEC_EDITS))).is_none() {
        return false;
    }
    let same = |tab: &str| tab.to_lowercase() == title.to_lowercase();
    if let Some((id, names)) = page_tabs(ctx) {
        let at = selection(ui, &id).unwrap_or(0).min(names.len().saturating_sub(1));
        return names.get(at).is_some_and(|n| same(tr_any(n)));
    }
    let tab = if section_depth(ctx) == 0 { Some(title.to_string()) } else { ctx.data(|d| d.get_temp::<String>(egui::Id::new(SEC_TITLE))) };
    let shown = sections(ctx);
    let shared = shared_start(shown.iter().map(|s| s.title.as_str()));
    tab.is_some_and(|t| same(&tab_name(&t, if t.is_char_boundary(shared) && shared < t.len() { shared } else { 0 }, crate::i18n::current().code)))
}

/// A titled card. At the top of a game screen each one is a tab (see [`tab_body`]).
pub fn panel(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let title = tr_any(title);
    let headed = !repeats_tab(ui, title);
    tab_body(ui, title, |ui| {
        theme::card(ui, |ui| {
            if headed {
                let r = ui.add(egui::Label::new(theme::heading(ui, title)).truncate());
                theme::diamond(ui, egui::pos2(r.rect.left() - 7.0, r.rect.center().y));
                find_mark(ui, r.rect, title);
                ui.add_space(4.0);
            }
            held_to_width(ui, title, add);
            #[cfg(test)]
            crate::layout_check::note_panel(ui, title);
        });
        ui.add_space(8.0);
    });
}

thread_local! {
    /// Table cells leave out −/+ and limits, to fit their panel.
    static TIGHT_CELLS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How a panel fits the width it has.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    Full,
    /// With the cells of its tables tight.
    Tight,
    /// Too wide even so: it scrolls sideways.
    Slides,
}

/// What [`held_to_width`] found out about a panel, for one width.
#[derive(Clone, Copy, PartialEq)]
struct Held {
    room: f32,
    fit: Fit,
    /// The next frame still has widths from before the last change, so it decides nothing.
    settling: bool,
}

/// Draws `add`. Once it turned out wider than the room it has, the cells of its tables go without
/// −/+ and limits; where that is not enough (a table on a phone), it is drawn inside an area that
/// scrolls sideways by itself, so the rest of the page stays in place.
fn held_to_width(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let room = ui.available_width();
    // Kept for one width of one screen's panel: known from the frame before.
    let screen = ui.ctx().data(|d| d.get_temp::<egui::Id>(egui::Id::new(SCREEN_SALT))).unwrap_or(egui::Id::NULL);
    let key = egui::Id::new(("panel_too_wide", screen, title));
    let was = ui.ctx().data(|d| d.get_temp::<Held>(key));
    let mut held = match was {
        Some(h) if (h.room - room).abs() < 0.5 => h,
        // The columns of a grid still have the widths of the last frame. A phone's cells have no
        // tighter form to fall back to, so there it may slide at once.
        Some(_) => Held { room, fit: Fit::Full, settling: !crate::touch::phone(ui) },
        None => Held { room, fit: Fit::Full, settling: false },
    };
    let settling = std::mem::take(&mut held.settling);
    let before = TIGHT_CELLS.replace(held.fit != Fit::Full);
    if held.fit == Fit::Slides {
        let _out = widgets::ScrollLock::show_wide(egui::ScrollArea::horizontal().id_salt(key).auto_shrink([false, true]), ui, |ui| {
            ui.set_max_width(room);
            add(ui);
        });
        #[cfg(test)]
        crate::layout_check::note_sideways(title, room, _out.content_size.x);
    } else {
        let left = ui.min_rect().left();
        add(ui);
        if ui.min_rect().right() > left + room + 1.0 {
            #[cfg(test)]
            crate::layout_check::note_sideways(title, room, ui.min_rect().right() - left);
            if !settling {
                // On a phone the cells are tight as it is.
                held.fit = if held.fit == Fit::Full && ui.ctx().screen_rect().width() >= 640.0 { Fit::Tight } else { Fit::Slides };
                held.settling = true;
            }
        }
    }
    TIGHT_CELLS.set(before);
    if was != Some(held) {
        ui.ctx().data_mut(|d| d.insert_temp(key, held));
        if settling || held.settling {
            ui.ctx().request_repaint();
        }
    }
}

/// Background for boxes inside a panel: distinct from both the panel and the text fields.
pub fn inset_fill(ui: &Ui, accent: Color32) -> Color32 {
    blend(ui.visuals().faint_bg_color, accent_of(ui, accent), 0.10)
}

/// The colour of a tile's small caption: faint text is a little too faint on a tile's fill.
pub fn caption_color(ui: &Ui) -> Color32 {
    theme::dim(ui)
}

const TILE_W: f32 = 196.0;
/// The line in the game's colour along the top of the header card.
const HERO_LINE: f32 = 4.0;
/// How much of the screen's colour goes into a tile's background and edge (0 to 1). None: the
/// header card's line and title show it, and a tint this dark looks brown in the warm colours.
const TILE_TINT: f32 = 0.0;
/// The button that takes back a changed play time.
const TIME_RESET_W: f32 = 30.0;

/// While a header card lays out its tiles: (how many it had last frame, how many so far).
const HERO_TILES: &str = "game_hero_tiles";
/// Whether a tile of the header card shows the play time (this frame so far, and last frame).
const HERO_TIME_NOW: &str = "game_hero_time_now";
const HERO_TIME: &str = "game_hero_time";
/// Whether any tile of the header card is too big for −/+ (last frame, and this frame so far).
const HERO_BIG: &str = "game_hero_big";

/// Notes that a header tile with the play time was drawn.
fn note_time(ui: &Ui) {
    ui.ctx().data_mut(|d| {
        if d.get_temp::<bool>(egui::Id::new(HERO_TIME_NOW)).is_some() {
            d.insert_temp(egui::Id::new(HERO_TIME_NOW), true);
        }
    });
}

pub fn tile_frame(ui: &mut Ui, accent: Color32, modified: bool, add: impl FnOnce(&mut Ui)) {
    tile_frame_min(ui, accent, modified, 0.0, add)
}

/// A tile at least `min` wide inside (when the row has room).
pub fn tile_frame_min(ui: &mut Ui, accent: Color32, modified: bool, min: f32, add: impl FnOnce(&mut Ui)) {
    tile_frame_in(ui, accent, modified, min, false, add)
}

/// `tile_frame_min`, with a tile whose parts can't be made narrower (`firm`) on a phone row of its
/// own when half of one is too little.
fn tile_frame_in(ui: &mut Ui, accent: Color32, modified: bool, min: f32, firm: bool, add: impl FnOnce(&mut Ui)) {
    let accent = accent_of(ui, accent);
    // At least two tiles per row, even on a phone.
    let row = ui.max_rect().width();
    let half = (row / 2.0 - 30.0).max(110.0);
    // On a phone a tile that would want more than half the row still takes half: its box is
    // narrower and scrolls, rather than every tile below it getting a row of its own.
    let phone = ui.ctx().screen_rect().width() < 640.0;
    let own_row = firm && phone && min > half;
    let min = if phone { min.min(half) } else { min };
    let mut tile_w = TILE_W.max(min).min(half.max(min.min(row - 40.0)));
    // On a phone tiles sit two to a row; the last of an odd number would leave half a row
    // blank, so it takes the width of both.
    let id = egui::Id::new(HERO_TILES);
    let place = ui.ctx().data_mut(|d| {
        let at = d.get_temp::<(usize, usize)>(id)?;
        // A tile with a row of its own stands for two, and ends the row before it.
        d.insert_temp(id, (at.0, if own_row { at.1.next_multiple_of(2) + 2 } else { at.1 + 1 }));
        Some(at)
    });
    if phone && (own_row || place.is_some_and(|(total, i)| total % 2 == 1 && i + 1 == total)) && tile_w <= half {
        tile_w = tile_w * 2.0 + 20.0 + ui.spacing().item_spacing.x;
    }
    // Tiles flow in rows; start a new row when this one is full (frames can't wrap by themselves).
    if ui.layout().main_wrap() && ui.available_size_before_wrap().x < tile_w + 24.0 {
        ui.end_row();
    }
    let stroke = if modified { egui::Stroke::new(1.5_f32, theme::fg(ui, theme::MODIFIED)) } else { egui::Stroke::new(1.0_f32, blend(ui.visuals().widgets.noninteractive.bg_stroke.color, accent, TILE_TINT)) };
    egui::Frame::none()
        .fill(blend(ui.visuals().faint_bg_color, accent, TILE_TINT))
        .stroke(stroke)
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(tile_w.min(ui.available_width()));
            ui.vertical(add);
        });
}

/// The names of the entries under a pointer, none when it isn't a list of named entries.
pub(crate) fn keys(cx: &GameCtx, base: &str) -> Vec<String> {
    cx.get(base).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

/// A read-only figure in the same style as `tile`.
pub fn fact(ui: &mut Ui, caption: &str, value: &str, accent: Color32) {
    if caption == "Play time" {
        note_time(ui);
    }
    let caption = tr_any(caption);
    tile_frame(ui, accent, false, |ui| {
        let r = ui.add(egui::Label::new(RichText::new(caption).size(crate::theme::size::CAPTION).color(caption_color(ui))).truncate());
        find_mark(ui, r.rect, caption);
        ui.label(RichText::new(value).size(crate::theme::size::PANEL).color(ui.visuals().strong_text_color()));
    });
}

/// A horizontal meter (0..=1), with optional text drawn on it.
pub fn bar(ui: &mut Ui, width: f32, frac: f32, color: Color32, text: Option<&str>) {
    let h = if text.is_some() { 18.0 } else { 8.0 };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, h), Sense::hover());
    let color = accent_of(ui, color);
    let p = ui.painter();
    p.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        p.rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * f, h)), 0.0, color);
    }
    p.rect_stroke(rect, 0.0, egui::Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color));
    if let Some(t) = text {
        // A dark copy underneath keeps the white figures readable where they lie on a light
        // fill (green health) or straddle the end of the fill.
        for d in [egui::vec2(1.0, 1.0), egui::vec2(-1.0, 1.0), egui::vec2(1.0, -1.0), egui::vec2(-1.0, -1.0)] {
            p.text(rect.center() + d, egui::Align2::CENTER_CENTER, t, crate::theme::font(crate::theme::size::CAPTION), Color32::from_black_alpha(150));
        }
        p.text(rect.center(), egui::Align2::CENTER_CENTER, t, crate::theme::font(crate::theme::size::CAPTION), Color32::WHITE);
    }
}

/// A labelled meter: "HP  [=====    ] 450 / 600".
pub fn meter(ui: &mut Ui, label: &str, cur: f64, max: f64, color: Color32) {
    let label = tr_any(label);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(70.0, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_width(70.0);
            let r = ui.label(RichText::new(label).strong());
            find_mark(ui, r.rect, label);
        });
        let w = (ui.available_width() - 4.0).max(60.0);
        let frac = if max > 0.0 { (cur / max) as f32 } else { 0.0 };
        bar(ui, w, frac, color, Some(&format!("{} / {}", fmt_num(cur), fmt_num(max))));
    });
}

/// Where `show` leaves the id of the game screen being drawn, for `columns`.
const SCREEN_SALT: &str = "game_screen_salt";

/// Lays `n` items out in as many columns of at least `min_w` as fit.
pub fn columns(ui: &mut Ui, min_w: f32, n: usize, mut add: impl FnMut(&mut Ui, usize)) {
    if n == 0 {
        return;
    }
    // A column whose rows need more than `min_w` (long labels, a box and its −/+) ran under
    // the next column, which then covered its controls. The widest column seen is kept, and
    // fewer columns are used from the next frame on when it didn't fit.
    // Kept per call (its place in this Ui) and per game screen, so one group's wide column
    // doesn't narrow another group or another game's screen.
    let screen = ui.ctx().data(|d| d.get_temp::<egui::Id>(egui::Id::new(SCREEN_SALT))).unwrap_or(egui::Id::NULL);
    let key = ui.next_auto_id().with(("columns_need", n, min_w.to_bits(), screen));
    // Panels are tabs, one shown at a time: a row of them in columns would leave all but one
    // column empty, so they are drawn one under the other. Known from the frame before.
    let tabbed = active_section(ui.ctx()).is_some() && section_depth(ui.ctx()) == 0;
    // The layout check draws every tab at once, each laid out as it is when open.
    #[cfg(test)]
    let tabbed = tabbed || (crate::layout_check::stacking() && section_depth(ui.ctx()) == 0);
    let panels_key = key.with("panels");
    if tabbed && ui.ctx().data(|d| d.get_temp::<bool>(panels_key)).unwrap_or(false) {
        for i in 0..n {
            add(ui, i);
        }
        return;
    }
    let sections_before = ui.ctx().data(|d| d.get_temp::<Vec<Section>>(egui::Id::new(SEC_NOW)).map_or(0, |l| l.len()));
    let avail = ui.available_rect_before_wrap().width();
    // What a column needed at another window width says nothing about this one.
    let need = ui.ctx().data(|d| d.get_temp::<(f32, f32)>(key)).filter(|&(_, w)| (w - avail).abs() < 0.5).map_or(0.0, |(n, _)| n);
    let gap = ui.spacing().item_spacing.x;
    let cols = ((avail / min_w).floor() as usize).min(((avail + gap) / (need + gap)).floor() as usize).clamp(1, n);
    let col_w = (avail - gap * (cols - 1) as f32) / cols as f32;
    let mut widest = 0.0_f32;
    ui.columns(cols, |cs| {
        for i in 0..n {
            // Columns are justified layouts: wrapped text in them was spread across the width.
            cs[i % cols].with_layout(egui::Layout::top_down(egui::Align::Min), |ui| add(ui, i));
        }
        widest = cs.iter().map(|c| c.min_rect().width()).fold(0.0, f32::max);
    });
    if tabbed && ui.ctx().data(|d| d.get_temp::<Vec<Section>>(egui::Id::new(SEC_NOW)).map_or(0, |l| l.len())) > sections_before {
        ui.ctx().data_mut(|d| d.insert_temp(panels_key, true));
        ui.ctx().request_repaint();
    }
    if cols > 1 && widest > col_w + 1.0 && widest > need {
        ui.ctx().data_mut(|d| d.insert_temp(key, (widest, avail)));
        ui.ctx().request_repaint();
    }
}

/// A grid of `cols` columns that cannot grow past the room it is in: each column is held to its
/// share of the width, so a long translated heading wraps instead of pushing the last column past a
/// phone's edge.
pub fn fit_grid(ui: &Ui, id: impl std::hash::Hash, cols: usize, spacing: [f32; 2]) -> egui::Grid {
    let share = ((ui.available_width() - spacing[0] * cols.saturating_sub(1) as f32) / cols.max(1) as f32).max(40.0);
    egui::Grid::new(id).num_columns(cols).spacing(spacing).max_col_width(share)
}

/// A label/editor grid for `grid_row`s whose widest editor is `widest` wide: the label column is held
/// to the room left of the editor and its −/+, so a long translated label wraps instead of pushing
/// them past a phone's edge.
pub fn row_grid(ui: &Ui, id: impl std::hash::Hash, spacing: [f32; 2], widest: f32) -> egui::Grid {
    egui::Grid::new(id).num_columns(2).spacing(spacing).max_col_width((ui.available_width() - widest - spacing[0] - widgets::beside_box(ui)).max(90.0))
}

/// A heading for a `fit_grid` column: one line, shortened with "…" when the column is narrower than
/// the (translated) word, the whole word on hover.
pub fn grid_head(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).strong()).truncate()).on_hover_text(text);
}

/// The rows of one panel (label and editor) in as many columns of at least `min_w` as fit, so a
/// wide panel isn't mostly empty: one column on a phone, filled top to bottom. `add` draws the rows `range` of column `col` (a grid of them, or one row each).
pub fn row_columns(ui: &mut Ui, min_w: f32, n: usize, mut add: impl FnMut(&mut Ui, std::ops::Range<usize>, usize)) {
    if n == 0 {
        return;
    }
    // As in `columns`: a column whose rows need more than `min_w` is remembered, and fewer
    // columns are used from the next frame on.
    let screen = ui.ctx().data(|d| d.get_temp::<egui::Id>(egui::Id::new(SCREEN_SALT))).unwrap_or(egui::Id::NULL);
    let key = ui.next_auto_id().with(("row_columns_need", n, min_w.to_bits(), screen));
    let avail = ui.available_rect_before_wrap().width();
    let need = ui.ctx().data(|d| d.get_temp::<(f32, f32)>(key)).filter(|&(_, w)| (w - avail).abs() < 0.5).map_or(0.0, |(n, _)| n);
    let gap = ui.spacing().item_spacing.x;
    let fit = (((avail + gap) / (min_w.max(need) + gap)).floor() as usize).clamp(1, n);
    // As many rows to a column as that takes, then no more columns than those rows fill.
    let per = n.div_ceil(fit);
    let cols = n.div_ceil(per);
    if cols == 1 {
        add(ui, 0..n, 0);
        return;
    }
    let col_w = (avail - gap * (cols - 1) as f32) / cols as f32;
    let mut widest = 0.0_f32;
    ui.columns(cols, |cs| {
        for (c, col) in cs.iter_mut().enumerate() {
            let range = (c * per).min(n)..((c + 1) * per).min(n);
            if !range.is_empty() {
                col.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| add(ui, range, c));
            }
        }
        widest = cs.iter().map(|c| c.min_rect().width()).fold(0.0, f32::max);
    });
    if widest > col_w + 1.0 && widest > need {
        ui.ctx().data_mut(|d| d.insert_temp(key, (widest, avail)));
        ui.ctx().request_repaint();
    }
}

pub fn fmt_num(n: f64) -> String {
    let loc = crate::number_input::locale();
    // An idle game's fortune: 5.155e143.
    if n.abs() >= 1e18 {
        return format!("{n:.3e}").replace('.', &loc.decimal.to_string());
    }
    // Tenths are kept, and rounded before the digits are grouped (999.96 reads 1,000.0).
    let tenths = (n.fract().abs() > 1e-9).then(|| format!("{:.1}", n.abs()));
    let (s, rest) = match &tenths {
        Some(t) => t.split_once('.').map_or((t.clone(), None), |(a, b)| (a.to_string(), Some(b))),
        None => ((n.abs() as u64).to_string(), None),
    };
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(loc.group);
        }
        out.push(c);
    }
    if let Some(r) = rest {
        out.push(loc.decimal);
        out.push_str(r);
    }
    if n < 0.0 {
        out.insert(0, '-');
    }
    out
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// "MetaCardPointsCommon" → "Meta card points common".
pub fn words(key: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in key.chars() {
        if c == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        out.push(if out.is_empty() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
    }
    out
}

/// What a game screen's "Give upgrade materials" button does (for tests).
#[cfg(test)]
pub fn give_materials(game: Game, cx: &mut GameCtx) {
    fromsoft::give_materials(game, cx);
}

/// What a game screen's "Max crafting materials" button does (for tests); returns the
/// number of stacks raised.
#[cfg(test)]
pub fn max_crafting_materials(game: Game, cx: &mut GameCtx) -> usize {
    crafting::apply(game, cx)
}

/// The "max upgrade materials" button: `what` names the amount ("99 of each").
pub fn materials_button(ui: &mut Ui, what: &str, tip: &str) -> bool {
    quick_button(ui, trf("Max upgrade materials ({0})", &[&tr_any(what)]), tip)
}

// ------------------------------------------------------------------ item grids

/// One cell of an inventory grid.
pub struct Cell {
    pub title: String,
    pub count: Option<i64>,
    pub empty: bool,
    pub modified: bool,
    pub tint: Option<Color32>,
}

/// A grid of item cells; returns the index clicked. `selected` is highlighted.
pub fn cell_grid(ui: &mut Ui, cells: &[Cell], cols: usize, selected: Option<usize>, accent: Color32) -> Option<usize> {
    let accent = accent_of(ui, accent);
    let gap = 4.0;
    let cols = cols.max(1).min(((ui.available_width() + gap) / 58.0).floor().max(1.0) as usize);
    let size = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).clamp(52.0, 96.0);
    let mut clicked = None;
    for (r, row) in cells.chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, cell) in row.iter().enumerate() {
                let i = r * cols + c;
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
                let p = ui.painter();
                let base = cell.tint.unwrap_or(ui.visuals().extreme_bg_color);
                let fill = if resp.hovered() { blend(base, accent, 0.25) } else { base };
                p.rect_filled(rect, 0.0, fill);
                let stroke = if selected == Some(i) {
                    egui::Stroke::new(2.0_f32, theme::fg(ui, accent))
                } else if cell.modified {
                    egui::Stroke::new(1.5_f32, theme::fg(ui, theme::MODIFIED))
                } else {
                    egui::Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color)
                };
                p.rect_stroke(rect, 0.0, stroke);
                if !cell.empty {
                    let galley = fit_title(ui, &cell.title, size);
                    let pos = rect.center() - galley.size() / 2.0 - egui::vec2(0.0, 4.0);
                    ui.painter().with_clip_rect(rect.shrink(2.0)).galley(pos, galley, Color32::WHITE);
                    if let Some(n) = cell.count.filter(|&n| n > 1) {
                        ui.painter().text(rect.right_bottom() - egui::vec2(4.0, 3.0), egui::Align2::RIGHT_BOTTOM, fmt_num(n as f64), crate::theme::font(crate::theme::size::CAPTION), theme::fg(ui, accent));
                    }
                }
                if !cell.empty {
                    find_mark(ui, rect, &cell.title);
                }
                // The cell is painted: tell screen readers what is in it and whether it is picked.
                let name = match cell.count.filter(|&n| n > 1) {
                    _ if cell.empty => tr("(empty)").to_string(),
                    Some(n) => format!("{} \u{00D7} {}", cell.title, fmt_num(n as f64)),
                    None => cell.title.clone(),
                };
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected == Some(i), &name));
                let resp = resp.on_hover_text(if cell.empty { tr("(empty)").to_string() } else { cell.title.clone() });
                if resp.clicked() {
                    clicked = Some(i);
                }
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
    clicked
}

/// A cell's title, in the largest size (11 down to 8; the one place off the type scale, as
/// item names must fit cells 52 px wide) where every word fits on a line and
/// the text leaves room for the count below it.
fn fit_title(ui: &Ui, title: &str, size: f32) -> std::sync::Arc<egui::Galley> {
    let color = ui.visuals().strong_text_color();
    let width = size - 6.0;
    let mut last = None;
    for pt in [11.0, 10.0, 9.0, 8.0] {
        let font = FontId::proportional(pt);
        let longest = title.split_whitespace().map(|w| ui.fonts(|f| f.layout_no_wrap(w.to_string(), font.clone(), color).size().x)).fold(0.0, f32::max);
        let galley = ui.painter().layout(title.to_string(), font, color, width);
        if longest <= width && galley.size().y <= size - 16.0 {
            return galley;
        }
        last = Some(galley);
    }
    last.unwrap()
}

/// Remembered selection for a grid (per save view).
pub fn selection(ui: &Ui, id: &str) -> Option<usize> {
    ui.data(|d| d.get_temp::<usize>(egui::Id::new(("game_sel", id))))
}

pub fn select(ui: &Ui, id: &str, i: Option<usize>) {
    ui.data_mut(|d| match i {
        Some(i) => d.insert_temp(egui::Id::new(("game_sel", id)), i),
        None => d.remove::<usize>(egui::Id::new(("game_sel", id))),
    });
}

/// More names than this go in a drop-down instead of a row of tabs.
const MANY_TABS: usize = 12;

/// A row of tabs; returns the chosen index (remembered under `id`).
pub fn tabs(ui: &mut Ui, id: &str, names: &[String]) -> usize {
    tabs_shown(ui, id, names, tr_any)
}

/// The same for people's names, which stay as they are (Snow isn't the weather).
pub fn name_tabs(ui: &mut Ui, id: &str, names: &[String]) -> usize {
    tabs_shown(ui, id, names, |n| n)
}

fn tabs_shown(ui: &mut Ui, id: &str, names: &[String], show: fn(&str) -> &str) -> usize {
    #[cfg(test)]
    crate::layout_check::note_tabs(id, names.len());
    let mut cur = selection(ui, id).unwrap_or(0).min(names.len().saturating_sub(1));
    // One tab named as the tab it is in leaves nothing to pick.
    if names.len() == 1 && repeats_tab(ui, show(&names[0])) {
        return 0;
    }
    // Dozens of names (a Sims 4 save's households) would wrap into a wall of tabs that pushes
    // the page out of sight: they become one drop-down with a search box instead.
    if names.len() > MANY_TABS {
        // Wrapped, so on a phone the "3 of 40" count goes under the drop-down instead of past the edge.
        ui.horizontal_wrapped(|ui| {
            let q_id = egui::Id::new(("tabs_find", id));
            let pop = ui.make_persistent_id(("tabs_pick", id));
            // A plain ComboBox closes on any click, the search box's too: this pop-up stays open
            // until a name is picked or the click lands outside it.
            let wide = 280f32.min(ui.available_width());
            let head = ui.add_sized([wide, ui.spacing().interact_size.y], egui::Button::new(format!("{}  \u{23F7}", show(&names[cur]))).truncate());
            if head.clicked() {
                ui.memory_mut(|m| m.toggle_popup(pop));
                ui.data_mut(|d| d.insert_temp(pop, true));
            }
            egui::popup_below_widget(ui, pop, &head, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                ui.set_min_width(280.0);
                let mut q: String = ui.data(|d| d.get_temp(q_id)).unwrap_or_default();
                let find = ui.add(crate::widgets::line_edit(&mut q).id(q_id).hint_text(tr("Find\u{2026}")).desired_width(260.0));
                // Typing can start at once: the box takes focus as the list opens.
                if ui.data_mut(|d| d.remove_temp::<bool>(pop)).unwrap_or(false) {
                    find.request_focus();
                }
                let ql = q.to_lowercase();
                egui::ScrollArea::vertical().max_height(360.0).auto_shrink([true, true]).show(ui, |ui| {
                    for (i, n) in names.iter().enumerate().filter(|(_, n)| ql.is_empty() || show(n).to_lowercase().contains(&ql)) {
                        if ui.selectable_label(cur == i, show(n)).clicked() {
                            cur = i;
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                });
                ui.data_mut(|d| d.insert_temp(q_id, q));
            });
            ui.label(RichText::new(trf("{0} of {1}", &[&(cur + 1), &names.len()])).color(theme::dim(ui)));
        });
        select(ui, id, Some(cur));
        return cur;
    }
    ui.horizontal_wrapped(|ui| {
        for (i, n) in names.iter().enumerate() {
            if ui.selectable_label(cur == i, show(n)).clicked() {
                cur = i;
            }
        }
    });
    select(ui, id, Some(cur));
    cur
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A panel's title stands on its tab, so the panel doesn't say it again. A panel inside it
    /// does, unless it has the same name.
    #[test]
    fn a_panel_named_like_its_tab_has_no_title_of_its_own() {
        fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let (outer, same, other) = ("Aaa", "AAA", "Bbb");
        let mut seen = vec![];
        // The tabs are known from the second frame on.
        for _ in 0..2 {
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    begin_sections(ui.ctx());
                    panel(ui, outer, |ui| {
                        panel(ui, same, |_| {});
                        panel(ui, other, |_| {});
                    });
                    end_sections(ui.ctx());
                });
            });
            seen.clear();
            out.shapes.iter().for_each(|s| texts(&s.shape, &mut seen));
        }
        assert_eq!(seen, [other]);
    }

    #[test]
    fn a_save_two_games_fit_offers_both_and_the_folder_decides() {
        let kind = "Unreal Engine save (AfrPersistentUser)";
        let racers = json!({"ShopData": {"AvailableCoins": 5}, "PlayerStats": {"ChampionshipWon": 1, "QuickRaceWon": 2, "RacesWon": 3, "RacesPlayed": 4}, "CareerProgression": [{"bLocked": false}]});
        let names = |path: &str| fitting(kind, &racers, std::path::Path::new(path)).iter().filter_map(|g| g.name()).collect::<Vec<_>>();
        let (spy, xenon) = ("Fast & Furious Spy Racers: Rise of SH1FT3R", "Xenon Racer");
        // Nothing in the path to go by: the screen the save has always opened on.
        let plain = names("GameProgression.sav");
        assert_eq!(plain.len(), 2, "{plain:?}");
        assert!(plain.contains(&spy) && plain.contains(&xenon));
        assert_eq!(names("C:/Users/user/AppData/Local/3DClouds/XenonRacer/Saved/SaveGames/GameProgression.sav"), [xenon, spy]);
        assert_eq!(names("C:/Users/user/AppData/Local/3DClouds/FF/Saved/SaveGames/GameProgression.sav"), [spy, xenon]);
        // A save only one screen fits offers no choice.
        assert_eq!(fitting(kind, &json!({"PlayerStats": {"RacesWon": 3}, "CareerProgression": [{"bLocked": false}]}), std::path::Path::new("a.sav")).len(), 1);
    }

    /// A bar means "this far toward the game's own limit". `capped_attribute` calls must say
    /// where the limit comes from (`// cap: ..` on the line above); a value that can go higher,
    /// or whose limit isn't known from public sources, uses `attribute_open` (a number box only).
    /// Sliders are never used on a game screen.
    #[test]
    fn bars_only_for_values_with_a_known_cap() {
        let mut bad = vec![];
        let mut all_sources: Vec<String> = vec![];
        let mut walk = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(d) = walk.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    all_sources.push(std::fs::read_to_string(&p).unwrap());
                }
            }
        }
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src/game_ui"))];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap();
                let text = text.split("#[cfg(test)]").next().unwrap_or("");
                let lines: Vec<&str> = text.lines().collect();
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                for (n, line) in lines.iter().enumerate() {
                    let l = line.trim();
                    if l.starts_with("//") {
                        continue;
                    }
                    if l.contains("Slider::new") || l.contains(".slider(") {
                        bad.push(format!("{name}:{}: slider on a game screen: {l}", n + 1));
                    }
                    let note = if n > 0 { lines[n - 1].trim_start().strip_prefix("// cap:") } else { None };
                    if (l.contains(".capped_attribute(") || (name != "mod.rs" && l.contains("bar(ui,"))) && note.is_none() {
                        bad.push(format!("{name}:{}: bar without a `// cap:` note above it: {l}", n + 1));
                    }
                    // A bar's top must be a number written at the call, or a named table of
                    // researched limits (`// cap: table: NAME`, NAME a const in the sources), or a
                    // note stating the numbers. "The game's own limit" is not a source.
                    if let (true, Some(note)) = (l.contains(".capped_attribute("), note) {
                        let args = l.trim_end_matches([';', ')', ',']);
                        let args = args.trim_end_matches(|c| c == ')' || c == ',');
                        let max = args.rsplit(',').nth(1).map(str::trim).unwrap_or("");
                        let literal = max.parse::<f64>().is_ok();
                        let table = note.split("table:").nth(1).map(|s| s.trim().split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("").to_string());
                        let table_ok = table.is_some_and(|tb| !tb.is_empty() && all_sources.iter().any(|s| s.contains(&format!("const {tb}")) || s.contains(&format!("static {tb}"))));
                        let numbers = note.chars().any(|c| c.is_ascii_digit());
                        if !(literal || table_ok || numbers) {
                            bad.push(format!("{name}:{}: bar top `{max}` is not a number, a `// cap: table: NAME` or a note with the real limits: {l}", n + 1));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "bars need a known cap, otherwise use attribute_open:\n{}", bad.join("\n"));
    }

    #[test]
    fn detects_games_from_their_data() {
        assert_eq!(detect("Elden Ring character", &json!({})), Some(Game::EldenRing));
        assert_eq!(detect("Pok\u{00E9}mon Crystal", &json!({})), Some(Game::Pokemon));
        assert_ne!(detect(crate::fmt::classics::PTCG, &json!({"Medals": {}})), Some(Game::Pokemon));
        assert_ne!(detect(crate::fmt::classics::more::SNAP, &json!({"Progress": {}})), Some(Game::Pokemon));
        assert_ne!(detect(crate::fmt::pokemon_gc::XD, &json!({"Trainer": {"Pok\u{00E9} Coupons": 0}})), Some(Game::Pokemon));
        assert_eq!(detect("Lua table", &json!({"GAME": {"dollars": 4}, "cardAreas": {}})), Some(Game::Balatro));
        assert_eq!(detect("Lua table", &json!({"unlocked": {"j_joker": true}, "discovered": {}, "alerted": {}})), Some(Game::BalatroMeta));
        assert_eq!(detect("JSON", &json!({"playerData": {"geo": 1}})), Some(Game::HollowKnight));
        assert_eq!(detect("JSON", &json!({"playerData": {"geo": 1, "silkMax": 9, "ShellShards": 0}})), Some(Game::Silksong));
        assert_eq!(detect("Undertale save", &json!({})), Some(Game::Undertale));
        assert_eq!(detect("Deltarune save (Chapter 1)", &json!({})), Some(Game::Deltarune));
        assert_eq!(detect("Vampire Survivors save", &json!({})), Some(Game::VampireSurvivors));
        assert_eq!(detect("XML", &json!({"SaveGame": {"player": {"farmName": "x"}}})), Some(Game::Stardew));
        assert_eq!(detect("JSON", &json!({"actors": {"_data": {"@a": [null, {}]}}, "party": {"_actors": {"@a": [1]}}})), Some(Game::RpgMaker));
        assert_eq!(detect("JSON", &json!({"gold": 1})), None);
        assert_eq!(detect(crate::fmt::nier::KIND, &json!({})), Some(Game::Nier));
        assert_eq!(detect(crate::fmt::sims1::KIND, &json!({})), Some(Game::Sims1));
        assert_eq!(detect(crate::fmt::sims2::KIND, &json!({})), Some(Game::Sims2));
        assert_eq!(detect(crate::fmt::sims4::KIND, &json!({})), Some(Game::Sims4));
        assert_eq!(detect(crate::fmt::sims3::KIND, &json!({})), Some(Game::Sims3));
        let es3 = |n: i64| json!({"__type": "int", "value": n});
        assert_eq!(detect(crate::fmt::es3::KIND_PHASMOPHOBIA, &json!({"PlayersMoney": es3(5), "NewLevel": es3(2)})), Some(Game::Phasmophobia));
        assert_eq!(detect("JSON", &json!({"GroupCredits": es3(60), "ProfitQuota": es3(130)})), Some(Game::LethalCompany));
        assert_eq!(detect("JSON", &json!({"PlayerXPNum": es3(60), "PlayerLevel": es3(1)})), Some(Game::LethalCompany));
        assert_eq!(detect("JSON", &json!({"dictionaryOfDictionaries": {"__type": "d", "value": {"runStats": {"level": 1}}}})), Some(Game::Repo));
        assert_eq!(detect("JSON", &json!({"GroupCredits": 60})), None);
        let y6 = json!({"base": {"m_subtitle": "chapter1"}, "player": {"point": {"m_point": [0, 5000]}}, "mg_spearfishing": {}});
        assert_eq!(detect("Yakuza save (Dragon Engine: Yakuza 6)", &y6), Some(Game::YakuzaDe));
        assert_eq!(detect("JSON", &json!({"base": {"m_subtitle": "x"}, "player": {"point": {"m_point": []}}})), None);
        assert_eq!(detect("Mass Effect 3 save", &json!({"Shepard": {"Level": 60}})), Some(Game::MassEffect));
        assert_eq!(detect("XCOM: Enemy Unknown game data", &json!({})), Some(Game::Xcom));
        assert_eq!(detect("XCOM 2 game data", &json!({})), Some(Game::Xcom2));
        assert_eq!(detect(crate::fmt::civ5::KIND, &json!({})), Some(Game::Civ5));
        assert_eq!(detect("Civilization VI save", &json!({})), Some(Game::Civ6));
        assert_eq!(detect("Diablo II character", &json!({})), Some(Game::Diablo2));
        assert_eq!(detect("Divinity: Original Sin 2 save", &json!({})), Some(Game::Dos2));
        assert_eq!(detect("Baldur's Gate 3 save", &json!({})), Some(Game::Bg3));
        assert_eq!(detect("JSON", &json!({"player": {"Money": 1}, "party": {"m_EntityData": []}})), Some(Game::Pathfinder));
        let trader = json!({"player": {"Money": 0, "Scrap": {"m_Value": 5}, "ProfitFactor": {"InitialValue": 10}}, "party": {"m_EntityData": []}});
        assert!(matches!(detect("JSON", &trader), Some(Game::Simple(i)) if simple::game_name(i) == "Warhammer 40,000: Rogue Trader"));
        assert_eq!(detect("Borderlands: The Pre-Sequel character", &json!({})), Some(Game::Borderlands));
        assert_eq!(detect("Borderlands 3 character", &json!({})), Some(Game::Borderlands3));
        assert_eq!(detect("Tiny Tina's Wonderlands character", &json!({})), Some(Game::Wonderlands));
        assert_eq!(detect(crate::fmt::sii::KIND, &json!({})), Some(Game::TruckSim));
        assert_eq!(detect(crate::fmt::mgsv::KIND, &json!({})), Some(Game::Mgsv));
        assert_eq!(detect(crate::fmt::totalwar::KIND, &json!({})), Some(Game::TotalWar));
        assert_eq!(detect("Fallout 2 save", &json!({"Save": {}})), Some(Game::Fallout12));
        assert_eq!(detect("Deus Ex map save", &json!({})), Some(Game::DeusEx));
        assert_eq!(detect(crate::fmt::infinity::KIND, &json!({})), Some(Game::Infinity));
        for k in [crate::fmt::infinity::KIND_V21, crate::fmt::infinity::KIND_V11, crate::fmt::infinity::KIND_IWD] {
            assert_eq!(detect(k, &json!({})), Some(Game::Infinity));
        }
        assert_eq!(detect(crate::fmt::infinity::KIND_PST, &json!({})), Some(Game::Torment));
        assert_eq!(detect(crate::fmt::dragonage::KIND, &json!({})), Some(Game::DragonAge));
        assert_eq!(detect(crate::fmt::dragonage::KIND_2, &json!({})), Some(Game::DragonAge));
        assert_eq!(detect(crate::fmt::half_life::KIND_GOLDSRC, &json!({})), Some(Game::HalfLife));
        assert_eq!(detect(crate::fmt::half_life::KIND_SOURCE, &json!({})), Some(Game::HalfLife2));
        assert_eq!(detect(crate::fmt::half_life::KIND_ALYX, &json!({})), Some(Game::HalfLife2));
        assert_eq!(detect("Final Fantasy VII save", &json!({})), Some(Game::Ff7));
        assert_eq!(detect("Final Fantasy VII Rebirth save", &json!({})), Some(Game::Ff7Remake));
        assert_eq!(detect(".NET BinaryFormatter stream", &json!([{"m_Major": 1}, {"PCM_HP": 90.0}])), Some(Game::GreenHell));
        assert_eq!(detect("RE Engine save", &json!({"#1": {"_Data": {"_InventoryData": []}}})), Some(Game::ReSlot));
        assert_eq!(detect("Unreal Engine save (PersistentGameData)", &json!({"CharacterSaveGameInfo": {"CharacterHouse": "Ravenclaw"}})), Some(Game::Hogwarts));
        assert_eq!(detect("Ren'Py save", &json!({"Variables": {"money": 5}})), Some(Game::RenPy));
        assert_eq!(detect("Grim Dawn character", &json!({})), Some(Game::GrimDawn));
        assert_eq!(detect("Titan Quest character", &json!({})), Some(Game::TitanQuest));
        assert_eq!(detect("Torchlight character", &json!({})), Some(Game::Torchlight1));
        assert_eq!(detect("Torchlight II character", &json!({})), Some(Game::Torchlight2));
        assert_eq!(detect("Star Wars: KOTOR II party table", &json!({})), Some(Game::Kotor));
        assert_eq!(detect("Neverwinter Nights character", &json!({})), Some(Game::Nwn));
        assert_eq!(detect("Darkest Dungeon estate", &json!({})), Some(Game::DarkestDungeon));
        assert_eq!(detect("Darkest Dungeon save file", &json!({})), None);
        assert_eq!(detect("JSON", &json!({"run_values": {"values": {}}, "inventory": {"m_items": []}})), Some(Game::DarkestDungeon2));
        assert_eq!(detect("Octopath Traveler II save", &json!({})), Some(Game::Octopath));
        assert_eq!(detect("Wasteland 3 save", &json!({})), Some(Game::Wasteland3));
        assert_eq!(detect("Valheim character", &json!({})), Some(Game::Valheim));
        assert_eq!(detect("Golden Sun save", &json!({})), Some(Game::GoldenSun));
        assert_eq!(detect("Golden Sun: The Lost Age save", &json!({})), Some(Game::GoldenSun));
    }

    #[test]
    fn quick_actions_register_and_report_clicks() {
        crate::i18n::set(Some("en"));
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let run = |ctx: &egui::Context, click: Option<&str>| {
            let mut got = false;
            let _ = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    quick_strip(ui);
                    if let Some(c) = click {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new(QA_CLICK), c.to_string()));
                    }
                    got = quick_button(ui, tr("Max gold"), tr("tip"));
                });
            });
            got
        };
        assert!(!run(&ctx, None), "no click, no result");
        let shown: Vec<QuickAction> = ctx.data(|d| d.get_temp(egui::Id::new(QA_NOW))).unwrap_or_default();
        assert_eq!(shown.len(), 1, "the screen registered its action");
        assert!(run(&ctx, Some("Max gold")), "a click on the strip reaches the screen's button");
        assert!(!run(&ctx, None), "and is reported once");
    }

    #[test]
    fn numbers_with_an_exponent_read_as_plain_numbers() {
        assert_eq!(super::exponent_number("3.1838e+006"), Some(3_183_800.into()));
        assert_eq!(super::exponent_number("-1e+07"), Some((-10_000_000).into()));
        for s in ["12e45", "e+006", "1.5e+300", "1.23456e+02", "12", "3e-05", "nane+01"] {
            assert_eq!(super::exponent_number(s), None, "{s}");
        }
    }

    #[test]
    fn item_lists_read_a_to_z_with_numbered_items_last() {
        let mut rows: Vec<(String, String)> = ["Void Salts", "0001F4A2", "bone Meal", "Arrow 10", "10mm pistol", "Arrow 9"].iter().map(|n| (n.to_string(), String::new())).collect();
        sort_by_name(&mut rows);
        let names: Vec<&str> = rows.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["10mm pistol", "Arrow 9", "Arrow 10", "bone Meal", "Void Salts", "0001F4A2"]);
    }

    /// Two hundred households must not wrap into a wall of tabs over the page (as a Sims 4 save's did).
    #[test]
    fn many_tabs_take_one_line() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let names: Vec<String> = (0..200).map(|i| format!("Household {i}")).collect();
        let mut h = 0.0;
        let _ = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let top = ui.cursor().top();
                tabs(ui, "many", &names);
                h = ui.cursor().top() - top;
            });
        });
        assert!(h < 40.0, "the tabs took {h} points of height");
    }

    /// The drop-down's search box must take a click and typing without the list closing, and
    /// picking a found name must select it.
    #[test]
    fn many_tabs_search_keeps_the_list_open() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let names: Vec<String> = (0..200).map(|i| format!("Household {i}")).collect();
        let screen = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0)));
        let click = |p: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() },
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() },
            ]
        };
        let mut picked = 0;
        let mut frame = |events: Vec<egui::Event>| {
            let mut found = None;
            let _ = ctx.run(egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| picked = tabs(ui, "search", &names));
                found = Some(ctx.memory(|m| m.any_popup_open()));
            });
            found.unwrap_or(false)
        };
        frame(vec![]);
        let head = egui::pos2(60.0, 18.0);
        frame(click(head));
        assert!(frame(vec![]), "the list did not open");
        let field = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).map(|r| r.rect.center());
        let field = field.expect("the search box did not take focus");
        assert!(frame(click(field)), "clicking the search box closed the list");
        assert!(frame(vec![egui::Event::Text("ld 17".into())]), "typing closed the list");
        // Only "Household 17" matches "ld 17" now, so it is the first row under the search box.
        let row = egui::pos2(field.x, field.y + 26.0);
        frame(click(row));
        assert!(!frame(vec![]), "picking a name left the list open");
        assert_eq!(picked, 17);
    }

    #[test]
    fn find_marks_count_matches() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() }, |ctx| {
            begin_find(ctx, " Lock", 0);
            egui::CentralPanel::default().show(ctx, |ui| {
                for label in ["Lockpick", "Sneak", "Unlocking tools"] {
                    let r = ui.label(label);
                    find_mark(ui, r.rect, label);
                }
            });
        });
        assert_eq!(ctx.data(|d| d.get_temp::<usize>(egui::Id::new(FIND_SEEN))), Some(2));
        begin_find(&ctx, "", 0);
        assert_eq!(ctx.data(|d| d.get_temp::<usize>(egui::Id::new(FIND_COUNT))), Some(2), "last frame's count is kept for the find box");
    }

    #[test]
    fn a_tab_stays_open_when_its_count_changes() {
        assert!(super::same_tab("Loot (2)", "Loot (1)"));
        assert!(super::same_tab("Bank (1,024)", "Bank (999)"));
        assert!(super::same_tab("Inventory (12 stacks)", "Inventory (11 stacks)"));
        assert!(super::same_tab("Skills", "Skills"));
        assert!(!super::same_tab("Loot (2)", "Bank (2)"));
        assert!(!super::same_tab("Slot 1 (Main)", "Slot 1 (Alt)"));
        assert!(!super::same_tab("Skills", "Skills (old)"));
    }

    #[test]
    fn tabs_of_one_slot_stay_together() {
        let order = |titles: &[&str]| -> Vec<String> {
            let tabs = titles.iter().map(|t| super::Section { title: t.to_string(), edited: false }).collect();
            super::slots_together(tabs).into_iter().map(|s| s.title).collect()
        };
        assert_eq!(order(&["Slot 1", "Slot 2", "Slot 1: items (3)", "Slot 2: items (4)"]), ["Slot 1", "Slot 1: items (3)", "Slot 2", "Slot 2: items (4)"]);
        assert_eq!(order(&["Emplacement 1", "Emplacement 2", "Emplacement 1\u{A0}: objets"]), ["Emplacement 1", "Emplacement 1\u{A0}: objets", "Emplacement 2"]);
        assert_eq!(order(&["Hero", "Items (3)", "Slot 1", "Loot", "Skills (3)"]), ["Hero", "Items (3)", "Slot 1", "Loot", "Skills (3)"]);
    }

    #[test]
    fn friendly_words() {
        crate::i18n::set(Some("en"));
        assert_eq!(words("MetaCardPointsCommon"), "Meta card points common");
        assert_eq!(words("current_health"), "Current health");
        assert_eq!(fmt_num(1234567.0), "1,234,567");
        assert_eq!(fmt_num(-1500.0), "-1,500");
        assert_eq!(fmt_num(-1234.56), "-1,234.6");
        assert_eq!(fmt_num(999.96), "1,000.0");
        assert_eq!(fmt_num(5.1551728307903655e143), "5.155e143");
        assert_eq!(fmt_num(-1e24), "-1.000e24");
    }
}

/// The width for the name of an attribute line: 110 px, or what the longest name among the
/// lines of the same column needed on the last frame (a translated name is often longer), as
/// far as the value box (and a bar after it: `box_w` is all of what follows the name) and its −/+
/// leave room. All lines of a column get the same width, so
/// their boxes stay in one line.
fn attribute_label_width(ui: &Ui, group: egui::Id, name: &str, box_w: f32) -> f32 {
    const BASE: f32 = 110.0;
    let text_w = ui.fonts(|f| f.layout_no_wrap(name.to_string(), egui::TextStyle::Body.resolve(ui.style()), Color32::WHITE).size().x).ceil() + 2.0;
    let key = group.with("attribute_label_w");
    let frame = ui.ctx().cumulative_pass_nr();
    // (widest on the last frame, widest so far on this frame, this frame's number)
    let (last, now, at) = ui.ctx().data(|d| d.get_temp::<(f32, f32, u64)>(key)).unwrap_or((0.0, 0.0, frame));
    let (last, now) = if at == frame { (last, now.max(text_w)) } else { (now, text_w) };
    ui.ctx().data_mut(|d| d.insert_temp(key, (last, now, frame)));
    // On a phone a name that needs more than the room left is shortened (in full on hover) rather
    // than pushing the box and its −/+ past the edge.
    let room = (ui.available_width() - box_w - widgets::beside_box(ui) - 2.0 * ui.spacing().item_spacing.x).max(60.0);
    BASE.max(last).max(text_w).min(room)
}

/// Rows of an item list in A to Z order, as the other item lists are; items known only by their
/// number (no name in the game's data) come last.
pub(super) fn sort_by_name(rows: &mut [(String, String)]) {
    // Unnamed items show as their bare number (hex form ids such as 0001F4A2); a name that only
    // starts with a digit ("10mm pistol") sorts with the other names.
    let numbered = |k: &str| k.starts_with(|c: char| c.is_ascii_digit()) && k.chars().all(|c| c.is_ascii_hexdigit());
    // By the name as shown, which may be translated (Fallout's item names are).
    let translated = crate::i18n::mostly_known(rows.iter().map(|(n, _)| n.as_str()));
    let shown = |n: &str| if translated { tr_any(n).to_string() } else { n.to_string() };
    rows.sort_by(|(a, _), (b, _)| numbered(a).cmp(&numbered(b)).then_with(|| simple::natural_cmp(&shown(a), &shown(b))));
}

/// The levels of a selector as this save keeps them. A game may move from numbers to the level's
/// name in a later version ("EASY"): then the names are what is compared and written, in the same
/// letter case. Selectors that already give texts are left as they are.
fn levels_as_saved<'a>(cur: &Value, levels: &[(&'a str, Value)]) -> Vec<(&'a str, Value)> {
    let named = cur
        .as_str()
        .filter(|_| levels.iter().all(|(_, v)| v.is_number()))
        .filter(|s| levels.iter().any(|(n, _)| n.eq_ignore_ascii_case(s)));
    let Some(now) = named else { return levels.to_vec() };
    let as_now = |n: &str| match now {
        s if s.chars().all(|c| !c.is_lowercase()) => n.to_uppercase(),
        s if s.chars().all(|c| !c.is_uppercase()) => n.to_lowercase(),
        _ => n.to_string(),
    };
    levels.iter().map(|(n, _)| (*n, Value::String(as_now(n)))).collect()
}

/// Item rows (name, then its editor of `width`; `extra` is room for buttons beside it) in as many
/// columns as fit, each column as wide as its longest item name needs, so no name is cut off.
/// Only when even one column is too narrow (a phone) is a name shortened, and its full text shows
/// on hover.
pub(super) fn fit_rows(ui: &mut Ui, cx: &mut GameCtx, id: impl std::hash::Hash + Copy, rows: &[(String, String)], width: f32, extra: f32) {
    // Decided on the longest list shown here, so typing in a filter doesn't change the language of
    // the rows that stay.
    let memo = ui.id().with((id, "translated", crate::i18n::current_index()));
    let translated = match ui.data(|d| d.get_temp::<(usize, bool)>(memo)) {
        Some((longest, t)) if longest > rows.len() => t,
        _ => {
            let t = crate::i18n::mostly_known(rows.iter().map(|(l, _)| l.as_str()));
            ui.data_mut(|d| d.insert_temp(memo, (rows.len(), t)));
            t
        }
    };
    let rows: Vec<(&str, &str)> = rows.iter().filter(|(_, p)| cx.get(p).is_some()).map(|(l, p)| (if translated { tr_any(l) } else { l.as_str() }, p.as_str())).collect();
    if rows.is_empty() {
        return;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().text_color();
    let widest = rows.iter().map(|(l, _)| ui.fonts(|f| f.layout_no_wrap(l.to_string(), font.clone(), color).size().x)).fold(0.0_f32, f32::max);
    let gap = ui.spacing().item_spacing.x;
    let label_w = widest.ceil() + 4.0;
    let extra = extra - 84.0 + widgets::beside_box(ui);
    // The faint limit after a box ("/ 99") takes room too, or it runs into the next column's names.
    let cap_w = rows
        .iter()
        .filter(|_| !crate::touch::on())
        .filter_map(|(_, p)| widgets::cap_shown(cx.tree, p, cx.most(p)))
        .map(|(_, t)| ui.fonts(|f| f.layout_no_wrap(format!("/ {t}"), font.clone(), color).size().x) + gap + 8.0)
        .fold(0.0_f32, f32::max);
    // Drop-downs are as wide as the widest choice in them, so they line up.
    let width = cx.choice_width(ui, rows.iter().map(|(_, p)| *p)).map_or(width, |w| w.max(width));
    let need = label_w + width + extra + cap_w + gap * 2.0 + 16.0;
    let avail = ui.available_width();
    let cols = ((avail / need).floor() as usize).clamp(1, rows.len().min(3));
    let per = rows.len().div_ceil(cols);
    ui.columns(cols, |cs| {
        for (c, chunk) in rows.chunks(per.max(1)).enumerate() {
            let ui = &mut cs[c];
            ui.push_id((id, c), |ui| {
                for (label, p) in chunk {
                    cx.row_fixed_as_is(ui, label, p, label_w, width);
                }
            });
        }
    });
}

#[cfg(test)]
mod hero_subtitle_tests {
}

#[cfg(test)]
mod gamemaker_number_tests {
    #[test]
    fn six_decimal_text_only() {
        assert_eq!(super::gamemaker_number("0.600000"), Some(0.6));
        assert_eq!(super::gamemaker_number("-110.000000"), Some(-110.0));
        assert_eq!(super::gamemaker_number("0.6"), None);
        assert_eq!(super::gamemaker_number("1.0000000"), None);
        assert_eq!(super::gamemaker_number("v1.000000"), None);
        assert_eq!(super::gamemaker_number(".600000"), None);
    }
}

#[cfg(test)]
mod level_name_tests {
    use super::{levels_as_saved, Value};
    use serde_json::json;

    #[test]
    fn a_level_kept_by_name_is_written_by_name() {
        let numbers = [("Easy", json!(1)), ("Hard", json!(3))];
        let values = |cur: Value, levels: &[(&str, Value)]| levels_as_saved(&cur, levels).into_iter().map(|(_, v)| v).collect::<Vec<_>>();
        assert_eq!(values(json!("EASY"), &numbers), [json!("EASY"), json!("HARD")]);
        assert_eq!(values(json!("easy"), &numbers), [json!("easy"), json!("hard")]);
        assert_eq!(values(json!(1), &numbers), [json!(1), json!(3)]);
        assert_eq!(values(json!("1"), &numbers), [json!(1), json!(3)]);
        // A selector with its own texts keeps them.
        let texts = [("Easy", json!("easy")), ("Hard", json!("hard"))];
        assert_eq!(values(json!("easy"), &texts), [json!("easy"), json!("hard")]);
    }
}
