//! Screens for games whose saves are plain Unreal, JSON or XML trees (see `specs.rs` for the shape).

use crate::i18n::tx;
use super::{List, Section, Shape, Spec, Table};

// ------------------------------------------------------------------ Darksiders Genesis

pub const DARKSIDERS_GENESIS: Spec = Spec {
    name: "Darksiders Genesis",
    tab: "Horsemen",
    accent: (214, 92, 28),
    kind: Some("Unreal Engine save (MayhemSaveGame)"),
    markers: &["/PlayerStateData/PlayerData/Souls", "/PlayerStateData/CharacterData"],
    subtitle: "SaveSlot_N.sav from %LOCALAPPDATA%\\THQ Nordic\\Darksiders Genesis\\Saved\\SaveGames\\user. Souls, coins, keys, potions and the shards and wrath of Strife and War. Close the game first.",
    tiles: &[("Souls", "/PlayerStateData/PlayerData/Souls"), ("Coins", "/PlayerStateData/PlayerData/Coins"), ("Keys", "/PlayerStateData/PlayerData/Keys")],
    sections: &[Section {
        title: "Account",
        rows: &[
            ("Souls", "/PlayerStateData/PlayerData/Souls"), ("Coins", "/PlayerStateData/PlayerData/Coins"),
            ("Keys", "/PlayerStateData/PlayerData/Keys"), ("Health potions", "/PlayerStateData/PlayerData/HealthPotions"),
            ("Strife power", "/StrifePower"), ("War power", "/WarPower"),
            ("Play time (hours)", "/PlayTimeHours"), ("Play time (minutes)", "/PlayTimeMinutes"),
        ],
    }],
    lists: &[],
    tables: &[Table {
        title: "Horsemen",
        path: "/PlayerStateData/CharacterData",
        name: &["/CharacterStats/ID"],
        cols: &[
            ("Wrath", "/PlayerCharacterStats/CurrentWrath"),
            ("Health shards", "/PlayerCharacterStats/HealthShards"),
            ("Wrath shards", "/PlayerCharacterStats/WrathShards"),
        ],
        only: &[],
        names: &[],
    },
    Table {
        title: tx("Weapons and gadgets"),
        path: "/PlayerStateData/CharacterData/*/EquipmentStats",
        name: &["/ID"],
        cols: &[("Unlocked", "/bUnlocked")],
        only: &[],
        names: DARKSIDERS_GEAR,
    },
    Table {
        title: tx("Creature cores"),
        path: "/PlayerStateData/CreatureCoreData",
        name: &["/CreatureId"],
        cols: &[(tx("Cores collected"), "/CurrentExp")],
        only: &[],
        names: DARKSIDERS_CORES,
    }],
};

const DARKSIDERS_GEAR: &[(&str, &str)] = &[("AetherSpark", "Aether Spark"), ("DarkspearGlove", "Darkspear Glove"), ("DualPistolsBP", "Mercy and Redemption"), ("EarthSplitter", "Earth Splitter"), ("Flamebrand", "Flamebrand"), ("GhostHook", "Ghost Hook"), ("GhostHookWeapon", "Ghost Hook (weapon)"), ("GraspingShadows", "Grasping Shadows"), ("MayhemBeamShot", "Beam Shot"), ("MayhemChargeShot", "Charged Shot"), ("MayhemGravityShot", "Gravity Shot"), ("MayhemLavaShot", "Lava Shot"), ("MayhemNatureShot", "Nature Shot"), ("MayhemStandardShot", "Standard Shot"), ("MayhemStaticShot", "Static Shot"), ("MayhemWorldEnder", "World Ender"), ("Thunderclap", "Thunderclap"), ("TremorGauntlet", "Tremor Gauntlet"), ("Vampiric", "Vampiric"), ("VoidGrenadeThrower", "Void Bomb"), ("VorpalBlade", "Vorpal Blade"), ("chaoseater", "Chaoseater")];

const DARKSIDERS_CORES: &[(&str, &str)] = &[("Angel_Bow", "Angel (bow)"), ("Angel_Bow_Corrupted", "Angel (bow, corrupted)"), ("Angel_Bow_Flame", "Angel (bow, flame)"), ("Angel_Melee", "Angel (melee)"), ("Borrower", "Borrower"), ("Boss_Astarte", "Astarte"), ("Boss_Belial", "Belial"), ("Boss_Dagon", "Dagon"), ("Boss_HollowLord", "Hollow Lord"), ("Boss_Mammon", "Mammon"), ("Boss_Moloch", "Moloch"), ("DemonCaster", "Demon Caster"), ("DemonCaster_Sand", "Demon Caster (sand)"), ("FallenDog", "Fallen Dog"), ("FallenDog_Molten", "Fallen Dog (molten)"), ("Fleamag_Acid", "Fleamag (acid)"), ("Fleamag_Acid_Hulk", "Fleamag (acid, hulk)"), ("Fleamag_Armored", "Fleamag (armored)"), ("Fleamag_Default", "Fleamag"), ("Ghoul_Default", "Ghoul"), ("Ghoul_Fallen", "Ghoul (fallen)"), ("Grinner", "Grinner"), ("Grub_Default", "Grub"), ("Grubling", "Grubling"), ("Hazard_AcidConstruct", "Acid Construct"), ("HellBrute_Default", "Hell Brute"), ("Hellhound", "Hellhound"), ("Husk_Separate", "Husk (separate)"), ("Legion_Bomber", "Legion (bomber)"), ("Legion_Champion", "Legion (champion)"), ("Legion_Champion_Armored", "Legion (champion, armored)"), ("Legion_Default", "Legion"), ("Legion_Flame", "Legion (flame)"), ("Legion_Houndmaster", "Legion (houndmaster)"), ("Leviathan", "Leviathan"), ("LimboCaster", "Limbo Caster"), ("Nephilim_Female", "Nephilim (female)"), ("Nephilim_Male", "Nephilim (male)"), ("ScarabHulk", "Scarab Hulk"), ("ScarabHulk_Acid", "Scarab Hulk (acid)"), ("ScarabQueen", "Scarab Queen"), ("ShieldDemon", "Shield Demon"), ("Skeleton_Champion", "Skeleton (champion)"), ("Skeleton_Melee", "Skeleton (melee)"), ("Skeleton_Ranged", "Skeleton (ranged)"), ("SteamRoller_Default", "Steam Roller"), ("SteamRoller_Lava", "Steam Roller (lava)"), ("TideHunter", "Tidehunter"), ("Tidehunter_Ranged", "Tidehunter (ranged)"), ("Tidehunter_Shaman", "Tidehunter (shaman)"), ("Tidehunter_Shaman_Undead", "Tidehunter (shaman, undead)"), ("Tidehunter_Undead", "Tidehunter (undead)"), ("Vendor_AngelicBeast", "Angelic Beast"), ("Vendor_Ashworm", "Ashworm"), ("Vendor_Broodling", "Broodling"), ("Vendor_ConstructChampion", "Construct Champion"), ("Vendor_Duskwing", "Duskwing"), ("Vendor_Gholen", "Gholen"), ("Vendor_Jailer", "Jailer"), ("Vendor_PhantomGuard", "Phantom Guard"), ("Vendor_ShadowCaster", "Shadow Caster"), ("Vendor_Stinger", "Stinger"), ("Vendor_Suffering", "Suffering"), ("Vendor_TormentedGate", "Tormented Gate"), ("Vendor_Trauma", "Trauma"), ("Vendor_Wraith", "Wraith"), ("Vortex", "Vortex"), ("WickedKillington", "Wicked Killington")];

// ------------------------------------------------------------------ My Hero One's Justice

pub const MHOJ1: Spec = Spec {
    name: "My Hero One's Justice",
    tab: "Heroes",
    accent: (46, 150, 90),
    kind: Some("Unreal Engine save (SystemSaveGameX170)"),
    markers: &["/Cash", "/ItemSaveData"],
    subtitle: "systemdata.sav from %LOCALAPPDATA%\\BANDAI NAMCO Entertainment\\My Hero Ones Justice\\Saved\\SaveGames\\<id>. Cash. Close the game first.",
    tiles: &[("Cash", "/Cash")],
    sections: &[Section { title: "Account", rows: &[("Cash", "/Cash")] }],
    lists: &[],
    tables: &[],
};

pub const MHOJ2: Spec = Spec {
    name: "My Hero One's Justice 2",
    tab: "Heroes",
    accent: (46, 150, 90),
    kind: Some("Unreal Engine save (SaveData)"),
    markers: &["/HeroCoin", "/ItemSaveData"],
    subtitle: "systemdata*.sav from %LOCALAPPDATA%\\BANDAI NAMCO Entertainment\\My Hero Ones Justice 2\\Saved\\SaveGames\\<id>. Hero coins. Close the game first.",
    tiles: &[("Hero coins", "/HeroCoin")],
    sections: &[Section { title: "Account", rows: &[("Hero coins", "/HeroCoin")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Vikings: Wolves of Midgard

pub const VIKINGS_WOLVES: Spec = Spec {
    name: "Vikings: Wolves of Midgard",
    tab: "Clan",
    accent: (150, 100, 50),
    kind: None,
    markers: &["/playerStorage/data/0/goldStor", "/playerStorage/data/0/ironStor"],
    subtitle: "game_*.sav from %USERPROFILE%\\AppData\\LocalLow\\Games Farm s_r_o_\\Vikings_ Wolves of Midgard\\saves. Gold, iron, steel, blood and jotunjarn, the ores, secrets found and finished runs. Close the game first.",
    tiles: &[("Gold", "/playerStorage/data/0/goldStor"), ("Iron", "/playerStorage/data/0/ironStor"), ("Steel", "/playerStorage/data/0/steelStor")],
    sections: &[
        Section {
            title: "Resources",
            rows: &[
                ("Gold", "/playerStorage/data/0/goldStor"), ("Iron", "/playerStorage/data/0/ironStor"),
                ("Steel", "/playerStorage/data/0/steelStor"), ("Blood", "/playerStorage/data/0/bloodStor"),
                ("Jotunjarn", "/playerStorage/data/0/jotunjarnStor"), ("Gold ore", "/playerStorage/data/0/goldOreStor"),
                ("Iron ore", "/playerStorage/data/0/ironOreStor"), ("Bloodstone", "/playerStorage/data/0/bloodStoneStor"),
            ],
        },
        Section {
            title: "Progress",
            rows: &[("Secrets found", "/playerStorage/data/0/numSecretsFoundStor"), ("Finished games", "/playerStorage/data/0/finishedGameCount")],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Sea of Stars

pub const SEA_OF_STARS: Spec = Spec {
    name: "Sea of Stars",
    tab: "Party",
    accent: (96, 170, 230),
    kind: None,
    markers: &["/partyProgressData/totalXP", "/currencySaveData/currencyQuantities"],
    subtitle: "SOS_SaveSlotN.sos from %USERPROFILE%\\AppData\\LocalLow\\Sabotage Studio\\Sea of Stars (JSON behind a length prefix, unpacked and packed again). The party's level and experience, gold and the number of deaths. Close the game first.",
    tiles: &[("Level", "/partyProgressData/currentLevel"), ("Gold", "/currencySaveData/currencyQuantities/values/0")],
    sections: &[Section {
        title: "Party",
        rows: &[
            ("Level", "/partyProgressData/currentLevel"), ("Total experience", "/partyProgressData/totalXP"),
            ("Gold", "/currencySaveData/currencyQuantities/values/0"), ("Deaths", "/deathCount"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ The Messenger

pub const THE_MESSENGER: Spec = Spec {
    name: "The Messenger",
    tab: "Ninja",
    accent: (230, 90, 60),
    kind: None,
    markers: &["/saveSlots/0/secondsPlayed", "/saveSlots/0/totalDeathCount"],
    subtitle: "SaveGame.txt from %USERPROFILE%\\AppData\\LocalLow\\Sabotage Studio\\The Messenger (every character is scrambled, unpacked and scrambled again). Each save slot's Time Shards, gear, play time, deaths and New Game Plus. Close the game first.",
    tiles: &[("Deaths", "/saveSlots/0/totalDeathCount")],
    sections: &[
        Section {
            title: "Save slot 1",
            rows: &[("Play time (seconds)", "/saveSlots/0/secondsPlayed"), ("Deaths", "/saveSlots/0/totalDeathCount"), ("New Game Plus count", "/saveSlots/0/newGamePlusCount")],
        },
        Section {
            title: "Save slot 2",
            rows: &[("Play time (seconds)", "/saveSlots/1/secondsPlayed"), ("Deaths", "/saveSlots/1/totalDeathCount"), ("New Game Plus count", "/saveSlots/1/newGamePlusCount")],
        },
        Section {
            title: "Save slot 3",
            rows: &[("Play time (seconds)", "/saveSlots/2/secondsPlayed"), ("Deaths", "/saveSlots/2/totalDeathCount"), ("New Game Plus count", "/saveSlots/2/newGamePlusCount")],
        },
    ],
    lists: &[],
    tables: &[],
};

pub const KR1_HEROES: &[(&str, &str)] = &[("hero_10yr", "Ten'Shi"), ("hero_alleria", "Alleria Swiftwind"), ("hero_bolin", "Bolin"), ("hero_denas", "King Denas"), ("hero_elora", "Elora Wintersong"), ("hero_gerald", "Gerald Lightseeker"), ("hero_hacksaw", "Hacksaw"), ("hero_ignus", "Ignus"), ("hero_ingvar", "Ingvar Bearclaw"), ("hero_magnus", "Magnus Spellbane"), ("hero_malik", "Malik Hammerfury"), ("hero_oni", "Oni"), ("hero_thor", "Thor"), ("hero_alien", "Sha'Tra"), ("hero_alric", "Alric"), ("hero_beastmaster", "Cronan"), ("hero_crab", "Karkinos"), ("hero_dracolich", "Bonehart"), ("hero_dragon", "Ashbite"), ("hero_giant", "Grawl"), ("hero_minotaur", "Kahz"), ("hero_mirage", "Mirage"), ("hero_monk", "Kutsao"), ("hero_monkey_god", "Saitam"), ("hero_pirate", "Captain Blackthorne"), ("hero_priest", "Dierdre"), ("hero_van_helsing", "Dante"), ("hero_voodoo_witch", "Jun'Pai"), ("hero_wizard", "Nivus")];

pub const KR1: Spec = Spec {
    name: "Kingdom Rush and Kingdom Rush Frontiers",
    tab: "Kingdom",
    accent: (200, 150, 50),
    kind: Some("Lua table"),
    markers: &["/upgrades/rain", "/upgrades/engineers"],
    subtitle: "slot_N.lua from %APPDATA%\\kingdom_rush (or kingdom_rush_frontiers). Gems, the difficulty, the upgrade ranks and each hero's experience. Close the game first.",
    tiles: &[("Gems", "/gems")],
    sections: &[
        Section { title: "Game", rows: &[("Gems", "/gems")] },
        Section {
            title: "Upgrade ranks",
            rows: &[
                ("Archers", "/upgrades/archers"),
                ("Barracks", "/upgrades/barracks"),
                ("Mages", "/upgrades/mages"),
                ("Engineers", "/upgrades/engineers"),
                ("Rain of Fire", "/upgrades/rain"),
                ("Reinforcements", "/upgrades/reinforcements"),
            ],
        },
    ],
    lists: &[List {
        title: "Heroes (experience)",
        path: "/heroes/status",
        shape: Shape::Records { qty_key: "xp" },
        names: KR1_HEROES,
        max: None,
    }],
    tables: &[Table { title: "Campaign levels", path: "/levels", name: &[], cols: &[("Stars", "/stars")], only: &[], names: &[] }],
};


pub const KRO_HEROES: &[(&str, &str)] = &[("hero_arivan", "Arivan"), ("hero_bravebark", "Bravebark"), ("hero_bruce", "Bruce"), ("hero_catha", "Catha"), ("hero_durax", "Durax"), ("hero_elves_archer", "Eridan"), ("hero_elves_denas", "Prince Denas"), ("hero_faustus", "Faustus"), ("hero_lilith", "Lilith"), ("hero_lynn", "Lynn"), ("hero_phoenix", "Phoenix"), ("hero_rag", "Rag"), ("hero_regson", "Reg'son"), ("hero_veznan", "Veznan"), ("hero_wilbur", "Wilbur"), ("hero_xin", "Xin")];

pub const KRO: Spec = Spec {
    name: "Kingdom Rush Origins",
    tab: "Forest",
    accent: (80, 160, 80),
    kind: Some("Lua table"),
    markers: &["/gems", "/upgrades/thunder", "/upgrades/rocks"],
    subtitle: "slot_N.lua from %APPDATA%\\kingdom_rush_origins. Gems, the difficulty, the upgrade ranks and each hero's experience. Close the game first.",
    tiles: &[("Gems", "/gems")],
    sections: &[
        Section { title: "Game", rows: &[("Gems", "/gems")] },
        Section {
            title: "Upgrade ranks",
            rows: &[
                ("Archers", "/upgrades/archers"),
                ("Barracks", "/upgrades/barracks"),
                ("Mages", "/upgrades/mages"),
                ("Rocks", "/upgrades/rocks"),
                ("Thunder", "/upgrades/thunder"),
                ("Reinforcements", "/upgrades/reinforcements"),
            ],
        },
    ],
    lists: &[List {
        title: "Heroes (experience)",
        path: "/heroes/status",
        shape: Shape::Records { qty_key: "xp" },
        names: KRO_HEROES,
        max: None,
    }],
    tables: &[Table { title: "Campaign levels", path: "/levels", name: &[], cols: &[("Stars", "/stars")], only: &[], names: &[] }],
};

pub const KRA_HEROES: &[(&str, &str)] = &[("hero_bird", "Broden"), ("hero_builder", "Torres"), ("hero_dragon_arb", "Sylvara"), ("hero_dragon_bone", "Bonehart"), ("hero_dragon_gem", "Kosmyr"), ("hero_hunter", "Anya"), ("hero_lava", "Kratoa"), ("hero_lumenir", "Lumenir"), ("hero_mecha", "Onagro"), ("hero_muyrn", "Nyru"), ("hero_raelyn", "Raelyn"), ("hero_robot", "Warhead"), ("hero_space_elf", "Therien"), ("hero_spider", "Spydyr"), ("hero_venom", "Grimson"), ("hero_vesper", "Vesper"), ("hero_witch", "Stregi"), ("hero_wukong", "Sun Wukong")];

pub const KRA: Spec = Spec {
    name: "Kingdom Rush 5: Alliance TD",
    tab: "Alliance",
    accent: (120, 100, 210),
    kind: Some("Lua table"),
    markers: &["/gems", "/upgrades/alliance", "/upgrades/towers"],
    subtitle: "slot_N.lua from %APPDATA%\\kingdom_rush_alliance. Gems, the difficulty, the upgrade ranks and each hero's experience. Close the game first.",
    tiles: &[("Gems", "/gems")],
    sections: &[
        Section { title: "Game", rows: &[("Gems", "/gems")] },
    ],
    lists: &[List {
        title: "Heroes (experience)",
        path: "/heroes/status",
        shape: Shape::Records { qty_key: "xp" },
        names: KRA_HEROES,
        max: None,
    },
        List {
            title: "Consumables",
            path: "/items/status",
            shape: Shape::Map,
            names: &[
                ("cluster_bomb", "Cluster bomb"),
                ("deaths_touch", "Death's touch"),
                ("loot_box", "Loot box"),
                ("medical_kit", "Medical kit"),
                ("portable_coil", "Portable coil"),
                ("scroll_of_spaceshift", "Scroll of space shift"),
                ("second_breath", "Second breath"),
                ("summon_blackburn", "Summon Blackburn"),
                ("veznan_wrath", "Veznan's wrath"),
                ("winter_age", "Winter age"),
            ],
            max: None,
        }],
    tables: &[Table { title: "Campaign levels", path: "/levels", name: &[], cols: &[("Stars", "/stars")], only: &[], names: &[] }],
};

// ------------------------------------------------------------------ Kingdom Rush Vengeance

pub const KR_VENGEANCE: Spec = Spec {
    name: "Kingdom Rush Vengeance",
    tab: "Dark army",
    accent: (150, 60, 170),
    kind: Some("Property list (XML)"),
    markers: &["/veznan/gems", "/campaign/levels"],
    subtitle: "slot_N.plist from %LOCALAPPDATA%\\Kingdom Rush Vengeance. Gems and the stars earned on each campaign level. Close the game first.",
    tiles: &[("Gems", "/veznan/gems")],
    sections: &[Section { title: "Game", rows: &[("Gems", "/veznan/gems")] }],
    lists: &[],
    tables: &[Table {
        title: "Campaign levels",
        path: "/campaign/levels",
        name: &["/level_index"],
        cols: &[("Stars", "/stars"), (tx("Heroic challenge"), "/heroic"), (tx("Iron challenge"), "/iron")],
        only: &[],
        names: &[],
    }],
};

/// Difficulty names of the Kingdom Rush games (see `choices.rs`).
#[allow(dead_code)]
const KR_DIFFICULTY_TEXTS: &[&str] = &["Casual", "Veteran", "Impossible"];
