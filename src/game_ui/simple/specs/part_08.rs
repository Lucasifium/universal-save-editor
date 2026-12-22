use super::super::{List, Max, Section, Shape, Spec, Table};
use crate::i18n::tx;

// ------------------------------------------------------------------ FANTASIAN Neo Dimension

pub(super) const FANTASIAN: Spec = Spec {
    name: "FANTASIAN Neo Dimension",
    tab: "Party",
    accent: (90, 140, 200),
    kind: None,
    markers: &["/GameSystemInfo/_money", "/PlayerStatus/_items", "/Inventory/itemTable/valueList"],
    subtitle: "root.json from Documents\\My Games\\FANTASIAN Neo Dimension\\Steam. One save slot is open at a time. Close the game first.",
    tiles: &[("Money", "/GameSystemInfo/_money")],
    sections: &[Section {
        title: "Records",
        rows: &[
            ("Play time (seconds)", "/GameSystemInfo/_playTimeSec"),
            ("Battles", "/BattleData/systemInfo/resultCount"),
            ("Escapes", "/BattleData/systemInfo/escapeCount"),
        ],
    }],
    lists: &[List {
        title: "Items",
        path: "/Inventory/itemTable/valueList",
        shape: Shape::Array { id_key: "itemId", qty_keys: &["count"], empty: crate::fmt::fantasian_items::STORY },
        names: crate::fmt::fantasian_items::ITEMS,
        max: None,
    }],
    tables: &[Table {
        title: "Party",
        path: "/PlayerStatus/_items",
        name: &["/_characterId"],
        cols: &[("Experience", "/_exp"), ("Skill points", "/_growthPoint"), ("HP", "/_hp"), ("MP", "/_mp")],
        only: &[],
        names: &[
            ("PC001", "Leo"), ("PC002", "Kina"), ("PC003", "Cheryl"), ("PC004", "Zinikr"), ("PC005", "Tan"), ("PC006", "Prickle"),
            ("PC007", "Valrika"), ("PC008", "Ez"),
        ],
    }],
};
// ------------------------------------------------------------------ Don't Starve

pub(super) const DONT_STARVE: Spec = Spec {
    name: "Don't Starve",
    tab: "Survivor",
    accent: (200, 150, 70),
    kind: Some("Lua table"),
    markers: &["/playerinfo/data/sanity/current", "/map/persistdata/clock/numcycles"],
    subtitle: "survival_1 (2, 3) from Documents\\Klei\\DoNotStarve\\save (base64 and zlib are removed and put back; the Lua text inside is edited by name). Health, hunger, sanity, temperature and the day count. Close the game first.",
    tiles: &[("Health", "/playerinfo/data/health/health"), ("Hunger", "/playerinfo/data/hunger/hunger"), ("Sanity", "/playerinfo/data/sanity/current")],
    sections: &[
        Section {
            title: "Survivor",
            rows: &[
                ("Character", "/playerinfo/prefab"),
                ("Health", "/playerinfo/data/health/health"),
                ("Hunger", "/playerinfo/data/hunger/hunger"),
                ("Sanity", "/playerinfo/data/sanity/current"),
                ("Temperature", "/playerinfo/data/temperature/current"),
                ("Time alive (seconds)", "/playerinfo/data/age/age"),
            ],
        },
        Section { title: "World", rows: &[("Days passed", "/map/persistdata/clock/numcycles"), ("Phase of the day", "/map/persistdata/clock/phase")] },
    ],
    lists: &[],
    tables: &[],
};
// ------------------------------------------------------------------ Mon Bazou

pub(super) const MON_BAZOU: Spec = Spec {
    name: "Mon Bazou",
    tab: "Driver",
    accent: (200, 90, 50),
    kind: Some(".NET BinaryFormatter (PlayerData)"),
    markers: &["/intCash", "/Poutine"],
    subtitle: "marguerite.txt from a save's folder in AppData\\LocalLow\\<company>\\Mon Bazou (.NET BinaryFormatter, read and written in place). Cash, the player's meters and the game mode. Close the game first.",
    tiles: &[("Cash", "/intCash"), ("Energy", "/Energy"), ("Anxiety", "/Anxiety")],
    sections: &[
        Section { title: "Money", rows: &[("Cash", "/intCash"), ("Spent at the traveling van", "/CashSpentAtTravelingVan")] },
        Section { title: "Meters", rows: &[("Maple syrup", "/MappleSyrup"), ("Poutine", "/Poutine"), ("Energy", "/Energy"), ("Anxiety", "/Anxiety")] },
        Section { title: "Game", rows: &[("Hard mode", "/gameSaveData/isHardMode"), ("Permadeath", "/gameSaveData/isPermadeath"), ("Cheats activated", "/isCheatsActivated")] },
    ],
    lists: &[],
    tables: &[],
};
// ------------------------------------------------------------------ Dead Island

pub(super) const DEAD_ISLAND: Spec = Spec {
    name: "Dead Island",
    tab: "Survivor",
    accent: (200, 60, 50),
    kind: None,
    markers: &["/Money", "/Level", "/Maximum health"],
    subtitle: "save_N.sav from the game's remote\\out\\save folder (the gzip wrapper is removed and put back; only these four values are shown and the rest of the file is kept). Money, level and health. Close the game first.",
    tiles: &[("Money", "/Money"), ("Level", "/Level"), ("Health", "/Health")],
    sections: &[Section { title: "Survivor", rows: &[("Money", "/Money"), ("Level", "/Level"), ("Maximum health", "/Maximum health"), ("Health", "/Health")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Kid Icarus: Uprising and Team Kirby Clash Deluxe

pub(super) const KIDICARUS: Spec = Spec {
    name: "Kid Icarus: Uprising",
    tab: "Icarus",
    accent: (240, 200, 70),
    kind: Some(crate::fmt::nintendo::KI_KIND),
    markers: &["/Hearts/Hearts"],
    subtitle: tx("A decrypted 3DS 0x.sav. Hearts, the hearts offered to Palutena and Viridi, and the play statistics."),
    tiles: &[(tx("Hearts"), "/Hearts/Hearts")],
    sections: &[
        Section {
            title: tx("Hearts"),
            rows: &[(tx("Hearts"), "/Hearts/Hearts"), (tx("Offered to Palutena"), "/Hearts/Offered to Palutena"), (tx("Offered to Viridi"), "/Hearts/Offered to Viridi")],
        },
        Section {
            title: tx("Statistics"),
            rows: &[
                (tx("Times played"), "/Statistics/Times played"),
                (tx("Total play time (in seconds)"), "/Statistics/Total play time (in seconds)"),
                (tx("Total Solo play time (in seconds)"), "/Statistics/Total Solo play time (in seconds)"),
                (tx("Hearts acquired"), "/Statistics/Hearts acquired"),
                (tx("Weapons acquired"), "/Statistics/Weapons acquired"),
                (tx("Powers acquired"), "/Statistics/Powers acquired"),
                (tx("Enemies defeated"), "/Statistics/Enemies defeated"),
                (tx("Bosses defeated"), "/Statistics/Bosses defeated"),
                (tx("Ranged attacks"), "/Statistics/Ranged attacks"),
                (tx("Melee attacks"), "/Statistics/Melee attacks"),
                (tx("Attacks evaded"), "/Statistics/Attacks evaded"),
                (tx("Knockback recoveries"), "/Statistics/Knockback recoveries"),
                (tx("Shots narrowly avoided"), "/Statistics/Shots narrowly avoided"),
                (tx("Special Attacks used"), "/Statistics/Special Attacks used"),
                (tx("Times finished"), "/Statistics/Times finished"),
                (tx("Powers used"), "/Statistics/Powers used"),
                (tx("Items used"), "/Statistics/Items used"),
                (tx("Times eggplanted"), "/Statistics/Times eggplanted"),
                (tx("Times tempuraed"), "/Statistics/Times tempuraed"),
                (tx("Centurions summoned"), "/Statistics/Centurions summoned"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const TKC: Spec = Spec {
    name: "Team Kirby Clash Deluxe",
    tab: "Clash",
    accent: (240, 110, 170),
    kind: Some(crate::fmt::nintendo::TKC_KIND),
    markers: &["/Resources/Apple gems"],
    subtitle: tx("A decrypted 3DS savedata.dat. Apple gems, the four kinds of shards and the profile's counters."),
    tiles: &[(tx("Apple gems"), "/Resources/Apple gems")],
    sections: &[
        Section {
            title: tx("Profile"),
            rows: &[
                (tx("Name"), "/Profile/Name"),
                (tx("Play time (seconds)"), "/Profile/Play time (seconds)"),
                (tx("Missions completed"), "/Profile/Missions completed"),
                (tx("Multiplayer battles"), "/Profile/Multiplayer battles"),
                (tx("Multiplayer encounters"), "/Profile/Multiplayer encounters"),
            ],
        },
        Section {
            title: tx("Resources"),
            rows: &[
                (tx("Apple gems"), "/Resources/Apple gems"),
                (tx("Apple gems bought"), "/Resources/Apple gems bought"),
                (tx("Red shards"), "/Resources/Red shards"),
                (tx("Blue shards"), "/Resources/Blue shards"),
                (tx("Yellow shards"), "/Resources/Yellow shards"),
                (tx("Rare shards"), "/Resources/Rare shards"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Police Simulator: Patrol Officers

pub(super) const POLICE_SIM: Spec = Spec {
    name: "Police Simulator: Patrol Officers",
    tab: "Career",
    accent: (60, 110, 200),
    kind: Some("Unreal Engine save (PsSaveGame)"),
    markers: &["/CareerData/DistrictsProgress", "/StatisticalData/PlaytimeSeconds"],
    subtitle: "Career_0.sav from %LOCALAPPDATA%\\Boston\\Saved\\SaveGames (Unreal GVAS). Play time, shifts, and each district's experience and duty stars. Close the game first.",
    tiles: &[("Play time (seconds)", "/StatisticalData/PlaytimeSeconds"), ("Shifts played", "/StatisticalData/NumShiftsPlayed"), ("Encounters", "/StatisticalData/NumTotalEncounters")],
    sections: &[Section { title: "Career", rows: &[("Play time (seconds)", "/StatisticalData/PlaytimeSeconds"), ("Shifts played", "/StatisticalData/NumShiftsPlayed"), ("Days taken off", "/StatisticalData/NumDaysTakenOff"), ("Encounters", "/StatisticalData/NumTotalEncounters")] }],
    lists: &[],
    tables: &[Table { title: "Districts", path: "/CareerData/DistrictsProgress", name: &[], only: &[], cols: &[("Unlocked", "/bIsUnlocked"), ("Experience", "/Xp"), ("Duty stars", "/DutyStars")], names: &[] }],
};

// ------------------------------------------------------------------ Aliens: Fireteam Elite

pub(super) const ALIENS_FE: Spec = Spec {
    name: "Aliens: Fireteam Elite",
    tab: "Marine",
    accent: (210, 120, 40),
    kind: None,
    markers: &["/DocLevel/LevelInstance/Level", "/CharacterInventory/CharacterKits", "/PromotionRank"],
    subtitle: "char.sav from %LOCALAPPDATA%\\Endeavor\\Saved\\SaveGames (the game writes every byte one lower; that is undone and redone). Account level and experience, rank, difficulty, and the level and experience of every class and weapon. Close the game first.",
    tiles: &[("Level", "/DocLevel/LevelInstance/Level"), ("Experience", "/DocLevel/LevelInstance/ExperiencePoints"), ("Time played (seconds)", "/TimePlayed")],
    sections: &[Section { title: "Marine", rows: &[("Level", "/DocLevel/LevelInstance/Level"), ("Experience", "/DocLevel/LevelInstance/ExperiencePoints"), ("Time played (seconds)", "/TimePlayed"), ("Rank", "/PromotionRank"), ("Last difficulty", "/LastUsedDifficulty"), ("Highest difficulty unlocked", "/MaxUnlockedDifficulty")] }],
    lists: &[],
    tables: &[
        Table {
            title: "Classes",
            path: "/CharacterInventory/CharacterKits",
            name: &["/CharacterClass"],
            only: &[],
            cols: &[("Level", "/LevelData/Level"), ("Experience", "/LevelData/ExperiencePoints")],
            names: &[],
        },
        Table { title: "Weapons", path: "/GunInventory/GunFrames", name: &["/GunClass"], only: &[], cols: &[("Level", "/LevelData/Level"), ("Experience", "/LevelData/ExperiencePoints")], names: &[] },
    ],
};

// ------------------------------------------------------------------ Mad Max

pub(super) const MAD_MAX: Spec = Spec {
    name: "Mad Max",
    tab: "Road warrior",
    accent: (200, 120, 40),
    kind: None,
    markers: &["/Mad Max scrap"],
    subtitle: "GameSave01.sav (to 10) from Steam\\userdata\\<id>\\234140\\remote. The save's scrambling is undone and redone and its check value is kept valid; only the scrap is shown. Close the game first, and switch Steam Cloud off for the game or it restores the old save.",
    tiles: &[("Scrap", "/Mad Max scrap")],
    sections: &[Section { title: "Resources", rows: &[("Scrap", "/Mad Max scrap")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Maneater

pub(super) const MANEATER: Spec = Spec {
    name: "Maneater",
    tab: "Shark",
    accent: (40, 140, 190),
    kind: Some("Unreal Engine save (ME_SaveGameObject)"),
    markers: &["/PlayerLevel"],
    subtitle: "_<Steam id>_maneater_save_0.sav (to 2) from %LOCALAPPDATA%\\Maneater\\Saved\\SaveGames. Close the game first; Steam Cloud can restore the old save.",
    tiles: &[("Shark level", "/PlayerLevel"), ("Play time (seconds)", "/TotalPlayTime")],
    sections: &[Section { title: "Progress", rows: &[("Shark level", "/PlayerLevel"), ("Play time (seconds)", "/TotalPlayTime"), ("Story progress", "/StoryLineProgress")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Cookie Clicker

pub(super) const COOKIE_CLICKER: Spec = Spec {
    name: "Cookie Clicker",
    tab: "Bakery",
    accent: (200, 140, 70),
    kind: None,
    markers: &["/Cookie Clicker/cookies"],
    subtitle: "The save text from Options > Export save (or its file). Cookies, counters and the number of every building are changed in place; everything else in the text is kept. Import the edited text in the game again.",
    tiles: &[("Cookies in bank", "/Cookie Clicker/cookies"), ("Cookies baked this run", "/Cookie Clicker/cookiesEarned"), ("Ascensions", "/Cookie Clicker/ascensions")],
    sections: &[
        Section {
            title: "Cookies",
            rows: &[
                ("Cookies in bank", "/Cookie Clicker/cookies"),
                ("Cookies baked this run", "/Cookie Clicker/cookiesEarned"),
                ("Cookies baked before the last ascension", "/Cookie Clicker/cookiesBeforeAscending"),
                ("Hand-made cookies", "/Cookie Clicker/handmadeCookies"),
            ],
        },
        Section {
            title: "Counters",
            rows: &[
                ("Cookie clicks", "/Cookie Clicker/cookieClicks"),
                ("Golden cookie clicks", "/Cookie Clicker/goldenClicks"),
                ("Ascensions", "/Cookie Clicker/ascensions"),
                ("Wrinklers popped", "/Cookie Clicker/wrinklersPopped"),
                ("Santa level", "/Cookie Clicker/santaLevel"),
            ],
        },
        Section {
            title: "Buildings owned",
            rows: &[
                ("Cursor", "/Cookie Clicker/buildings/Cursor/owned"),
                ("Grandma", "/Cookie Clicker/buildings/Grandma/owned"),
                ("Farm", "/Cookie Clicker/buildings/Farm/owned"),
                ("Mine", "/Cookie Clicker/buildings/Mine/owned"),
                ("Factory", "/Cookie Clicker/buildings/Factory/owned"),
                ("Bank", "/Cookie Clicker/buildings/Bank/owned"),
                ("Temple", "/Cookie Clicker/buildings/Temple/owned"),
                ("Wizard tower", "/Cookie Clicker/buildings/Wizard tower/owned"),
                ("Shipment", "/Cookie Clicker/buildings/Shipment/owned"),
                ("Alchemy lab", "/Cookie Clicker/buildings/Alchemy lab/owned"),
                ("Portal", "/Cookie Clicker/buildings/Portal/owned"),
                ("Time machine", "/Cookie Clicker/buildings/Time machine/owned"),
                ("Antimatter condenser", "/Cookie Clicker/buildings/Antimatter condenser/owned"),
                ("Prism", "/Cookie Clicker/buildings/Prism/owned"),
                ("Chancemaker", "/Cookie Clicker/buildings/Chancemaker/owned"),
                ("Fractal engine", "/Cookie Clicker/buildings/Fractal engine/owned"),
                ("Javascript console", "/Cookie Clicker/buildings/Javascript console/owned"),
                ("Idleverse", "/Cookie Clicker/buildings/Idleverse/owned"),
                ("Cortex baker", "/Cookie Clicker/buildings/Cortex baker/owned"),
                ("You", "/Cookie Clicker/buildings/You/owned"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Final Fantasy XII

pub(super) const FF12: Spec = Spec {
    name: "Final Fantasy XII The Zodiac Age",
    tab: "Party",
    accent: (190, 150, 90),
    kind: Some(crate::fmt::ff12::KIND),
    markers: &["/Party/Gil"],
    subtitle: "Each FFXII_0NN file is one save slot. FFXII_000 is the autosave, which is shown only. The bag holds up to 99 of each thing.",
    tiles: &[("Gil", "/Party/Gil"), ("Clan points", "/Party/Clan points")],
    sections: &[],
    lists: &[
        List { title: "Items", path: "/Items", shape: Shape::Map, names: &[], max: None },
        List { title: "Weapons", path: "/Weapons", shape: Shape::Map, names: &[], max: None },
        List { title: "Armor", path: "/Armor", shape: Shape::Map, names: &[], max: None },
        List { title: "Accessories", path: "/Accessories", shape: Shape::Map, names: &[], max: None },
        List { title: "Ammunition", path: "/Ammunition", shape: Shape::Map, names: &[], max: None },
        List {
            title: "Loot",
            path: "/Loot",
            shape: Shape::Map,
            names: &[],
            max: Some(Max {
                ids: &crate::fmt::ff12::MATERIALS,
                cap: crate::fmt::ff12::STACK,
                caps: &[],
                estimate: false,
                label: "",
                about: "Sets all loot the bazaar makes goods from to 99, the most the bag holds. Teleport Stones and loot for quests are left alone.",
            }),
        },
    ],
    tables: &[
        Table {
            title: "Characters",
            path: "/Characters",
            name: &[],
            only: &[],
            cols: &[("Level", "/Level"), ("Experience", "/Experience"), ("License points", "/License points"), ("HP", "/HP"), ("Max HP", "/Max HP")],
            names: &[],
        },
        Table {
            title: "Stats",
            path: "/Characters",
            name: &[],
            only: &[],
            cols: &[("MP", "/MP"), ("Max MP", "/Max MP"), ("Strength", "/Strength"), ("Magick power", "/Magick power"), ("Vitality", "/Vitality"), ("Speed", "/Speed")],
            names: &[],
        },
        Table {
            title: "Jobs and gear",
            path: "/Characters",
            name: &[],
            only: &[],
            cols: &[
                ("First job", "/First job"), ("Second job", "/Second job"), ("Weapon", "/Weapon"), ("Off hand", "/Off hand"), ("Head", "/Head"),
                ("Body", "/Body"), ("Accessory", "/Accessory"),
            ],
            names: &[],
        },
    ],
};

// ------------------------------------------------------------------ Animal Crossing: New Horizons
pub(super) const ACNH_RESIDENT: Spec = Spec {
    name: "Animal Crossing: New Horizons",
    tab: "Resident",
    accent: (90, 170, 120),
    kind: Some(crate::fmt::acnh::RESIDENT),
    markers: &["/Resident/Name"],
    subtitle: "personal.dat in a Villager folder: one resident's Bells, Nook Miles, pockets, storage, recipes and reactions. The island itself is in main.dat.",
    tiles: &[("Bells carried", "/Money/Bells carried"), ("Bells in the bank", "/Money/Bells in the bank"), ("Nook Miles", "/Money/Nook Miles")],
    sections: &[Section { title: "Resident", rows: &[("Name", "/Resident/Name"), ("Island", "/Resident/Island"), ("Hotel tickets", "/Money/Hotel tickets")] }],
    lists: &[
        List {
            title: "Crafting materials",
            path: "/Crafting materials",
            shape: Shape::Map,
            names: &[],
            max: Some(Max {
                ids: &crate::fmt::acnh::MATERIALS,
                cap: 30,
                caps: &[],
                estimate: false,
                label: "",
                about: "Fills the first stack you have of each crafting material to 30, the most one slot holds. Materials you have none of are left alone.",
            }),
        },
    ],
    tables: &[
        Table { title: "Pockets", path: "/Pockets", name: &[], only: &[], cols: &[("Item", "/Item"), ("Count", "/Count")], names: &[] },
        Table { title: "Extra pockets", path: "/Extra pockets", name: &[], only: &[], cols: &[("Item", "/Item"), ("Count", "/Count")], names: &[] },
        Table { title: "Recipes", path: "/Recipes", name: &[], only: &[], cols: &[("Known", "/Known")], names: &[] },
        Table { title: "Reactions", path: "/Reactions", name: &[], only: &[], cols: &[("Known", "/Known")], names: &[] },
        Table { title: "Storage", path: "/Storage", name: &[], only: &[], cols: &[("Item", "/Item"), ("Count", "/Count")], names: &[] },
    ],
};

pub(super) const ACNH_ISLAND: Spec = Spec {
    name: "Animal Crossing: New Horizons",
    tab: "Island",
    accent: (90, 170, 120),
    kind: Some(crate::fmt::acnh::ISLAND),
    markers: &["/Island/Hemisphere"],
    subtitle: "main.dat: the island, turnip prices, villagers and house loans. Each resident's money and items are in personal.dat in their Villager folder.",
    tiles: &[("Daisy Mae's price", "/Turnips/Daisy Mae's price")],
    sections: &[
        Section {
            title: "Island",
            rows: &[
                ("Hemisphere", "/Island/Hemisphere"), ("Airport colour", "/Island/Airport colour"), ("Native fruit", "/Island/Native fruit"),
                ("Native flower", "/Island/Native flower"),
            ],
        },
    ],
    lists: &[],
    tables: &[
        Table { title: "Turnip prices", path: "/Turnip prices", name: &[], only: &[], cols: &[("Morning", "/Morning"), ("Afternoon", "/Afternoon")], names: &[] },
        Table {
            title: "Villagers",
            path: "/Villagers",
            name: &["/Name"],
            only: &[],
            cols: &[("Personality", "/Personality"), ("Catchphrase", "/Catchphrase"), ("Moving out", "/Moving out")],
            names: &[],
        },
        Table { title: "Friendship", path: "/Friendship", name: &["/Villager"], only: &[], cols: &[("Resident", "/Resident"), ("Friendship", "/Friendship")], names: &[] },
        Table { title: "Houses", path: "/Houses", name: &[], only: &[], cols: &[("Level", "/Level"), ("Loan left to pay", "/Loan left to pay")], names: &[] },
    ],
};

pub(super) const FE_ENGAGE: Spec = Spec {
    name: "Fire Emblem Engage",
    tab: "Army",
    accent: (60, 110, 200),
    kind: Some(crate::fmt::fe_engage::KIND),
    markers: &["/Army/Bond fragments"],
    subtitle: "Auto or Manual save files from the Switch game: money, every character's class, level, stats, equipment and skills, the convoy, items, bonds and supports.",
    tiles: &[("Money", "/Army/Money"), ("Bond fragments", "/Army/Bond fragments")],
    sections: &[Section { title: "Army", rows: &[("Difficulty", "/Army/Difficulty"), ("Mode", "/Army/Mode"), ("Play time (seconds)", "/Army/Play time (seconds)")] }],
    lists: &[
        List {
            title: "Ingots",
            path: "/Ingots",
            shape: Shape::Map,
            names: &[],
            max: Some(Max { ids: &crate::fmt::fe_engage::INGOTS, cap: 9999, caps: &[], estimate: false, label: "", about: "Sets iron, steel and silver ingots to 9999, the most the game keeps." }),
        },
        List { title: "Items", path: "/Items", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[
        Table {
            title: "Units",
            path: "/Units",
            name: &["/Name"],
            only: &[],
            cols: &[
                ("Class", "/Class"), ("Level", "/Level"), ("Experience", "/Experience"), ("Skill points", "/Skill points"),
                ("Inherited skill 1", "/Inherited skill 1"), ("Inherited skill 2", "/Inherited skill 2"),
            ],
            names: &[],
        },
        Table {
            title: "Stats",
            path: "/Stats",
            name: &["/Name"],
            only: &[],
            cols: &[
                ("HP", "/HP"), ("Strength", "/Strength"), ("Dexterity", "/Dexterity"), ("Speed", "/Speed"), ("Luck", "/Luck"), ("Defense", "/Defense"),
                ("Magic", "/Magic"), ("Resistance", "/Resistance"), ("Build", "/Build"),
            ],
            names: &[],
        },
        Table { title: "Equipment", path: "/Equipment", name: &["/Unit"], only: &[], cols: &[("Item", "/Item"), ("Uses", "/Uses"), ("Forge level", "/Forge level")], names: &[] },
        Table { title: "Convoy", path: "/Convoy", name: &[], only: &[], cols: &[("Item", "/Item"), ("Uses", "/Uses"), ("Forge level", "/Forge level")], names: &[] },
        Table { title: "Supports", path: "/Supports", name: &["/Unit"], only: &[], cols: &[("With", "/With"), ("Rank", "/Rank")], names: &[] },
        Table { title: "Emblem bonds", path: "/Emblem bonds", name: &["/Emblem"], only: &[], cols: &[("Unit", "/Unit"), ("Level", "/Level")], names: &[] },
        Table { title: "Bond rings", path: "/Bond rings", name: &["/Ring"], only: &[], cols: &[("Copies", "/Copies")], names: &[] },
    ],
};
