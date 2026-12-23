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
    subtitle: "survival_1 (2, 3) from Documents\\Klei\\DoNotStarve\\save. Health, hunger, sanity, the inventory, backpack and chests, the recipes learned, the season and the day count. Close the game first.",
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
    subtitle: "Open marguerite.txt from a save's folder for the player, and braaaap.txt beside it for the vehicles. Close the game first.",
    tiles: &[("Cash", "/intCash"), ("Energy", "/Energy"), ("Anxiety", "/Anxiety")],
    sections: &[
        Section { title: "Money", rows: &[("Cash", "/intCash"), ("Spent at the traveling van", "/CashSpentAtTravelingVan")] },
        Section { title: "Meters", rows: &[("Maple syrup", "/MappleSyrup"), ("Poutine", "/Poutine"), ("Energy", "/Energy"), ("Anxiety", "/Anxiety")] },
        Section { title: "Game", rows: &[("Hard mode", "/gameSaveData/isHardMode"), ("Permadeath", "/gameSaveData/isPermadeath"), ("Cheats activated", "/isCheatsActivated")] },
        Section { title: "Day and time", rows: &[("Day", "/NumberOfDays"), ("Hour", "/Hour"), ("Minute", "/Minute")] },
        Section {
            title: tx("Sugar shack"),
            rows: &[
                (tx("Water in the tank"), "/WaterLevelInTank"), (tx("Water in the evaporator"), "/WaterLevelInEvap"), (tx("Syrup"), "/SyrupLevel"),
                (tx("Lids at the canning machine"), "/CrimpingMachine_LidsAmount"), (tx("Logs on the slab"), "/AmountOfLogOnTheSlab"),
            ],
        },
        Section {
            title: tx("Property"),
            rows: &[
                (tx("Unpaid electricity bill"), "/hydroData/BillToPay"), (tx("Fuel in the generator"), "/Generator_Fuel"), (tx("Fuel in the speedway tank"), "/speedwayData/StorageFuelTank"),
                (tx("Cheese curds at the fryer"), "/homeData/Fryer_FromageCurdsIn"), (tx("Compost at the cottage"), "/homeData/Cottage_Compost_Compost"), (tx("Fertilizer at the cottage"), "/homeData/Cottage_Compost_Fertilizer"),
                (tx("Fertilizer in the bunker"), "/dealerBunkerData/FertilizerAmounInReservoir"),
            ],
        },
        Section {
            title: "Records",
            rows: &[(tx("Best drag time"), "/speedwayData/Player_Best_Drag"), (tx("Best track time"), "/speedwayData/Player_Best_Track"), (tx("Best oval time"), "/speedwayData/Player_Best_Oval"), (tx("Derbies won"), "/speedwayData/DerbyWon")],
        },
    ],
    lists: &[],
    tables: &[],
};
pub(super) const MON_BAZOU_VEHICLES: Spec = Spec {
    name: "Mon Bazou: vehicles",
    tab: "Vehicles",
    accent: (200, 90, 50),
    kind: Some(".NET BinaryFormatter"),
    markers: &["/0/TotalKM", "/0/FuelLevel", "/0/InteriorLightMode"],
    subtitle: tx("braaaap.txt from a save's folder. Your cash is in marguerite.txt beside it. Close the game first."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[Table {
        title: "Vehicles",
        path: "",
        name: &["/id"],
        cols: &[("Fuel", "/FuelLevel"), (tx("Distance (km)"), "/TotalKM"), (tx("Plate"), "/PlateText")],
        only: &[],
        names: &[
            ("MainVehicle", tx("Main car")), ("OlTruck", "Ol' Truck"), ("SmollATV", "Smoll ATV"), ("LeMissile", "Le Missile"), ("Racecar", tx("Race car")), ("Buggy", "Buggy"),
            ("SmallCruiser", "Small Cruiser"), ("AluminiumTrailer", tx("Aluminium trailer")), ("DollyTrailer", tx("Dolly trailer")), ("WoodSplitter", tx("Wood splitter")),
        ],
    }],
};
// ------------------------------------------------------------------ Dead Island

pub(super) const DEAD_ISLAND: Spec = Spec {
    name: "Dead Island",
    tab: "Survivor",
    accent: (200, 60, 50),
    kind: None,
    markers: &["/Money", "/Level", "/Maximum health"],
    subtitle: tx("Close the game before you save here. What you carry and what is in storage are in the same lists."),
    tiles: &[("Money", "/Money"), ("Level", "/Level"), ("Health", "/Health")],
    sections: &[Section { title: "Survivor", rows: &[("Money", "/Money"), ("Level", "/Level"), ("Maximum health", "/Maximum health"), ("Health", "/Health")] }],
    lists: &[],
    tables: &[
        Table { title: tx("Melee weapons"), path: "/Melee weapons", name: &["/Name"], cols: &[(tx("Condition"), "/Condition"), ("Upgrades", "/Upgrades")], only: &[], names: &[] },
        Table { title: tx("Firearms"), path: "/Firearms", name: &["/Name"], cols: &[(tx("Rounds loaded"), "/Rounds loaded"), ("Upgrades", "/Upgrades")], only: &[], names: &[] },
        Table { title: tx("Crafting parts"), path: "/Crafting parts", name: &["/Name"], cols: &[("Amount", "/Amount")], only: &[], names: &[] },
        Table { title: tx("Supplies"), path: "/Supplies", name: &["/Name"], cols: &[("Amount", "/Amount")], only: &[], names: &[] },
    ],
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
    sections: &[Section { title: "Career", rows: &[("Play time (seconds)", "/StatisticalData/PlaytimeSeconds"), ("Shifts played", "/StatisticalData/NumShiftsPlayed"), ("Days taken off", "/StatisticalData/NumDaysTakenOff"), ("Encounters", "/StatisticalData/NumTotalEncounters"), (tx("Week"), "/CareerData/CurrentWeek")] },
        Section { title: tx("Shift and equipment"), rows: &[(tx("Conduct points"), "/ActiveShiftData/PendingPlayerScore/ConductPoints"), (tx("Handcuffs"), "/ActiveShiftData/PlayerInventory/NumberOfHandcuffs"), (tx("Taser cartridges"), "/ActiveShiftData/PlayerInventory/TaserGunAmmo"), (tx("Rounds in the gun"), "/ActiveShiftData/PlayerInventory/LoadedGunAmmo"), (tx("Spare magazines"), "/ActiveShiftData/PlayerInventory/SpareGunClips")] },
    ],
    lists: &[],
    tables: &[Table { title: "Districts", path: "/CareerData/DistrictsProgress", name: &["/District"], only: &["!EDistrict::Dev_FeatureMap"], cols: &[("Unlocked", "/bIsUnlocked"), ("Experience", "/Xp"), ("Duty stars", "/DutyStars")], names: &[("EDistrict::MeltingPot", "Melting Pot"), ("EDistrict::FreeRoam", "Free Roam")] }],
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
        Table { title: "Turnip prices", path: "/Turnip prices", name: &[], only: &[], cols: &[("Morning", "/Morning"), ("Afternoon", "/Afternoon")], names: &[("Monday", tx("Monday")), ("Tuesday", tx("Tuesday")), ("Wednesday", tx("Wednesday")), ("Thursday", tx("Thursday")), ("Friday", tx("Friday")), ("Saturday", tx("Saturday"))] },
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

pub(super) const ACNL: Spec = Spec {
    name: "Animal Crossing: New Leaf",
    tab: "Town",
    accent: (90, 170, 120),
    kind: Some(crate::fmt::acnl::KIND),
    markers: &["/Residents"],
    subtitle: "garden.dat, or garden_plus.dat after the Welcome amiibo update. Each resident's Bells, medals and items, turnip prices and the villagers.",
    tiles: &[("Town", "/Town/Name"), ("Days played", "/Town/Days played")],
    sections: &[Section { title: "Town", rows: &[("Native fruit", "/Town/Native fruit")] }],
    lists: &[],
    tables: &[
        Table {
            title: "Residents",
            path: "/Residents",
            name: &["/Name"],
            only: &[],
            cols: &[
                ("Bells carried", "/Bells carried"), ("Bells in the bank", "/Bells in the bank"), ("Medals", "/Medals"), ("MEOW Coupons", "/MEOW Coupons"),
            ],
            names: &[],
        },
        Table { title: "Turnip prices", path: "/Turnip prices", name: &[], only: &[], cols: &[("Morning", "/Morning"), ("Afternoon", "/Afternoon")], names: &[] },
        Table { title: "Villagers", path: "/Villagers", name: &["/Name"], only: &[], cols: &[("Personality", "/Personality"), ("Catchphrase", "/Catchphrase")], names: &[] },
        Table { title: "Pockets", path: "/Pockets", name: &["/Resident"], only: &[], cols: &[("Slot", "/Slot"), ("Item", "/Item"), ("Count", "/Count")], names: &[] },
        Table { title: "Island box", path: "/Island box", name: &["/Resident"], only: &[], cols: &[("Slot", "/Slot"), ("Item", "/Item"), ("Count", "/Count")], names: &[] },
        Table { title: "Dressers", path: "/Dressers", name: &["/Resident"], only: &[], cols: &[("Slot", "/Slot"), ("Item", "/Item"), ("Count", "/Count")], names: &[] },
        Table { title: "Secret storage", path: "/Secret storage", name: &["/Resident"], only: &[], cols: &[("Slot", "/Slot"), ("Item", "/Item"), ("Count", "/Count")], names: &[] },
    ],
};

const POKEMON_GC_TABLES: &[Table] = &[
    Table {
        title: "Pokémon",
        path: "/Pokémon",
        name: &["/Nickname"],
        only: &[],
        cols: &[
            ("Species", "/Species"), ("Level", "/Level"), ("Held item", "/Held item"), ("Friendship", "/Friendship"), ("Nature", "/Nature"), ("Heart gauge", "/Heart gauge"),
        ],
        names: &[],
    },
    Table {
        title: "Moves",
        path: "/Pokémon",
        name: &["/Nickname"],
        only: &[],
        cols: &[
            ("Move 1", "/Moves/Move 1"), ("Move 2", "/Moves/Move 2"), ("Move 3", "/Moves/Move 3"), ("Move 4", "/Moves/Move 4"),
        ],
        names: &[],
    },
    Table {
        title: "IVs",
        path: "/Pokémon",
        name: &["/Nickname"],
        only: &[],
        cols: &[
            ("HP", "/IVs/HP"), ("Attack", "/IVs/Attack"), ("Defense", "/IVs/Defense"), ("Sp. Atk", "/IVs/Sp. Atk"), ("Sp. Def", "/IVs/Sp. Def"), ("Speed", "/IVs/Speed"),
        ],
        names: &[],
    },
    Table {
        title: "EVs",
        path: "/Pokémon",
        name: &["/Nickname"],
        only: &[],
        cols: &[
            ("HP", "/EVs/HP"), ("Attack", "/EVs/Attack"), ("Defense", "/EVs/Defense"), ("Sp. Atk", "/EVs/Sp. Atk"), ("Sp. Def", "/EVs/Sp. Def"), ("Speed", "/EVs/Speed"),
        ],
        names: &[],
    },
];

pub(super) const POKEMON_COLOSSEUM: Spec = Spec {
    name: "Pokémon Colosseum",
    tab: "Trainer",
    accent: (120, 90, 170),
    kind: Some(crate::fmt::pokemon_gc::COLOSSEUM),
    markers: &["/Trainer/Poké Coupons"],
    subtitle: "A .gci file from Dolphin or a memory card. Money, the bag and every Pokémon in the party and the PC, from the newest save in the file.",
    tiles: &[("Trainer", "/Trainer/Name")],
    sections: &[Section { title: "Trainer", rows: &[("Money", "/Trainer/Money"), ("Poké Coupons", "/Trainer/Poké Coupons")] }],
    lists: &[
        List { title: "Items", path: "/Items", shape: Shape::Map, names: &[], max: None },
        List { title: "Poké Balls", path: "/Poké Balls", shape: Shape::Map, names: &[], max: None },
        List { title: "TMs", path: "/TMs", shape: Shape::Map, names: &[], max: None },
        List { title: "Berries", path: "/Berries", shape: Shape::Map, names: &[], max: None },
        List { title: "Scents", path: "/Scents", shape: Shape::Map, names: &[], max: None },
    ],
    tables: POKEMON_GC_TABLES,
};

pub(super) const POKEMON_XD: Spec = Spec {
    name: "Pokémon XD: Gale of Darkness",
    tab: "Trainer",
    accent: (120, 90, 170),
    kind: Some(crate::fmt::pokemon_gc::XD),
    markers: &["/Trainer/Poké Coupons"],
    subtitle: "A .gci file from Dolphin or a memory card. Money, the bag, Battle CDs and every Pokémon in the party and the PC, from the newest save in the file.",
    tiles: &[("Trainer", "/Trainer/Name")],
    sections: &[Section { title: "Trainer", rows: &[("Money", "/Trainer/Money"), ("Poké Coupons", "/Trainer/Poké Coupons")] }],
    lists: &[
        List { title: "Items", path: "/Items", shape: Shape::Map, names: &[], max: None },
        List { title: "Poké Balls", path: "/Poké Balls", shape: Shape::Map, names: &[], max: None },
        List { title: "TMs", path: "/TMs", shape: Shape::Map, names: &[], max: None },
        List { title: "Berries", path: "/Berries", shape: Shape::Map, names: &[], max: None },
        List { title: "Scents", path: "/Scents", shape: Shape::Map, names: &[], max: None },
        List { title: "Battle CDs", path: "/Battle CDs", shape: Shape::Map, names: &[], max: None },
    ],
    tables: POKEMON_GC_TABLES,
};

pub(super) const FE9: Spec = Spec {
    name: "Fire Emblem: Path of Radiance",
    tab: "Army",
    accent: (70, 110, 90),
    kind: Some(crate::fmt::fe9::KIND),
    markers: &[],
    subtitle: "A .gci file from Dolphin or a memory card. Funds, bonus experience, characters, equipment and the convoy of each slot.",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Save slots", path: "/Slots", name: &[], only: &[], names: &[], cols: &[("Chapter", "/Chapter"), ("Difficulty", "/Difficulty"), ("Funds", "/Funds"), ("Bonus experience", "/Bonus experience"), ("Fixed level-ups", "/Fixed level-ups")] },
        Table { title: "Characters", path: "/Characters", name: &[], only: &[], names: &[], cols: &[("Class", "/Class"), ("Status", "/Status"), ("Level", "/Level"), ("Experience", "/Experience"), ("Battles", "/Battles"), ("Wins", "/Wins")] },
        Table { title: "Stat gains", path: "/Stat gains", name: &[], only: &[], names: &[], cols: &[("HP", "/HP"), ("Strength", "/Strength"), ("Magic", "/Magic"), ("Skill", "/Skill"), ("Speed", "/Speed"), ("Luck", "/Luck"), ("Defense", "/Defense"), ("Resistance", "/Resistance"), ("Constitution", "/Constitution"), ("Movement", "/Movement")] },
        Table { title: "Weapon experience", path: "/Weapon experience", name: &[], only: &[], names: &[], cols: &[("Sword", "/Sword"), ("Lance", "/Lance"), ("Axe", "/Axe"), ("Bow", "/Bow"), ("Fire", "/Fire"), ("Thunder", "/Thunder"), ("Wind", "/Wind"), ("Staff", "/Staff")] },
        Table { title: "Equipment", path: "/Equipment", name: &[], only: &[], names: &[], cols: &[("Weapon 1", "/Weapon 1"), ("Weapon 1 uses", "/Weapon 1 uses"), ("Weapon 2", "/Weapon 2"), ("Weapon 2 uses", "/Weapon 2 uses"), ("Weapon 3", "/Weapon 3"), ("Weapon 3 uses", "/Weapon 3 uses"), ("Weapon 4", "/Weapon 4"), ("Weapon 4 uses", "/Weapon 4 uses"), ("Item 1", "/Item 1"), ("Item 1 uses", "/Item 1 uses"), ("Item 2", "/Item 2"), ("Item 2 uses", "/Item 2 uses"), ("Item 3", "/Item 3"), ("Item 3 uses", "/Item 3 uses"), ("Item 4", "/Item 4"), ("Item 4 uses", "/Item 4 uses")] },
        Table { title: "Convoy", path: "/Convoy", name: &[], only: &[], names: &[], cols: &[("Item", "/Item"), ("Uses", "/Uses")] },
    ],
};

pub(super) const P3_PS2: Spec = Spec {
    name: "Persona 3 (PlayStation 2)",
    tab: "Protagonist",
    accent: (40, 90, 170),
    kind: Some(crate::fmt::p3ps2::KIND),
    markers: &[],
    subtitle: "Persona 3 and Persona 3 FES from a PlayStation 2 memory card. The Journey and The Answer both open.",
    tiles: &[("Yen", "/Protagonist/Yen"), ("Level", "/Protagonist/Level")],
    sections: &[
        Section { title: "Protagonist", rows: &[("Name", "/Protagonist/Name"), ("Story", "/Protagonist/Story"), ("Difficulty", "/Protagonist/Difficulty"), ("Experience", "/Protagonist/Experience"), ("HP", "/Protagonist/HP"), ("SP", "/Protagonist/SP")] },
        Section { title: "Social stats", rows: &[("Academics", "/Protagonist/Academics"), ("Charm", "/Protagonist/Charm"), ("Courage", "/Protagonist/Courage")] },
    ],
    lists: &[
        List { title: "Items", path: "/Items", shape: Shape::Map, names: &[], max: None },
        List { title: "Quest items", path: "/Quest items", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[
        Table { title: "Party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Persona", "/Persona"), ("Level", "/Level"), ("Experience", "/Experience"), ("HP", "/HP"), ("SP", "/SP"), ("Strength", "/Strength"), ("Magic", "/Magic"), ("Endurance", "/Endurance"), ("Agility", "/Agility"), ("Luck", "/Luck")] },
        Table { title: "Party skills", path: "/Party skills", name: &[], only: &[], names: &[], cols: &[("Skill 1", "/Skill 1"), ("Skill 2", "/Skill 2"), ("Skill 3", "/Skill 3"), ("Skill 4", "/Skill 4"), ("Skill 5", "/Skill 5"), ("Skill 6", "/Skill 6"), ("Skill 7", "/Skill 7"), ("Skill 8", "/Skill 8")] },
        Table { title: "Party equipment", path: "/Party equipment", name: &[], only: &[], names: &[], cols: &[("Weapon", "/Weapon"), ("Weapon effect", "/Weapon effect"), ("Body", "/Body"), ("Body effect", "/Body effect"), ("Feet", "/Feet"), ("Feet effect", "/Feet effect"), ("Accessory", "/Accessory"), ("Accessory effect", "/Accessory effect")] },
        Table { title: "Personas", path: "/Personas", name: &[], only: &[], names: &[], cols: &[("Persona", "/Persona"), ("Level", "/Level"), ("Experience", "/Experience"), ("Strength", "/Strength"), ("Magic", "/Magic"), ("Endurance", "/Endurance"), ("Agility", "/Agility"), ("Luck", "/Luck")] },
        Table { title: "Persona skills", path: "/Persona skills", name: &[], only: &[], names: &[], cols: &[("Skill 1", "/Skill 1"), ("Skill 2", "/Skill 2"), ("Skill 3", "/Skill 3"), ("Skill 4", "/Skill 4"), ("Skill 5", "/Skill 5"), ("Skill 6", "/Skill 6"), ("Skill 7", "/Skill 7"), ("Skill 8", "/Skill 8")] },
        Table { title: "Equipment", path: "/Equipment", name: &[], only: &[], names: &[], cols: &[("Item", "/Item"), ("Effect", "/Effect")] },
        Table { title: "Social Links", path: "/Social Links", name: &[], only: &[], names: &[], cols: &[("Rank", "/Rank"), ("Reversed", "/Reversed"), ("Broken", "/Broken")] },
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

pub(super) const SMO: Spec = Spec {
    name: "Super Mario Odyssey",
    tab: "Mario",
    accent: (200, 60, 50),
    kind: Some(crate::fmt::smo::KIND),
    markers: &["/Mario/Coins"],
    subtitle: "File1.bin to File5.bin from the Switch game: coins, Power Moons by kingdom, outfits, caps, souvenirs and stickers.",
    tiles: &[("Coins", "/Mario/Coins"), ("Moons collected", "/Mario/Moons collected")],
    sections: &[
        Section { title: "Mario", rows: &[("Life-Up Heart", "/Mario/Life-Up Heart"), ("Assist Mode", "/Mario/Assist Mode"), ("Coins collected in all", "/Mario/Coins collected in all")] },
        Section { title: "Records", rows: &[("Jump-Rope Challenge", "/Mario/Jump-Rope Challenge record"), ("Beach Volleyball", "/Mario/Beach Volleyball record")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Power Moons", path: "/Moons", name: &["/Moon"], only: &[], cols: &[("Kingdom", "/Kingdom"), ("Collected", "/Collected")], names: &[] },
        Table { title: "Outfits", path: "/Outfits", name: &[], only: &[], cols: &[("Owned", "/Owned")], names: &[] },
        Table { title: "Caps", path: "/Caps", name: &[], only: &[], cols: &[("Owned", "/Owned")], names: &[] },
        Table { title: "Souvenirs", path: "/Souvenirs", name: &[], only: &[], cols: &[("Owned", "/Owned")], names: &[] },
        Table { title: "Stickers", path: "/Stickers", name: &[], only: &[], cols: &[("Owned", "/Owned")], names: &[] },
    ],
};

pub(super) const MDREAD: Spec = Spec {
    name: "Metroid Dread",
    tab: "Samus",
    accent: (70, 120, 190),
    kind: Some(crate::fmt::mdread::KIND),
    markers: &["/Samus/Maximum energy"],
    subtitle: "common.bmssv in a profile folder: energy, missiles, Power Bombs, suits, beams and abilities.",
    tiles: &[("Energy", "/Samus/Energy"), ("Missiles", "/Samus/Missiles"), ("Power Bombs", "/Samus/Power Bombs")],
    sections: &[Section {
        title: "Samus",
        rows: &[
            ("Maximum energy", "/Samus/Maximum energy"), ("Maximum missiles", "/Samus/Maximum missiles"), ("Maximum Power Bombs", "/Samus/Maximum Power Bombs"),
            ("Area", "/Samus/Area"), ("Play time (seconds)", "/Samus/Play time (seconds)"),
        ],
    }],
    lists: &[],
    tables: &[Table { title: "Abilities", path: "/Abilities", name: &[], only: &[], cols: &[("Owned", "/Owned")], names: &[] }],
};

pub(super) const SMBW: Spec = Spec {
    name: "Super Mario Bros. Wonder",
    tab: "Mario",
    accent: (200, 80, 150),
    kind: Some(crate::fmt::smbw::KIND),
    markers: &["/Mario/Flower Coins"],
    subtitle: "game_data.sav from the Switch game: coins, Flower Coins and every player's lives.",
    tiles: &[("Coins", "/Mario/Coins"), ("Flower Coins", "/Mario/Flower Coins")],
    sections: &[Section { title: "Lives", rows: &[("Player 1", "/Lives/Player 1"), ("Player 2", "/Lives/Player 2"), ("Player 3", "/Lives/Player 3"), ("Player 4", "/Lives/Player 4")] }],
    lists: &[],
    tables: &[],
};

pub(super) const KIRBY_LAND: Spec = Spec {
    name: "Kirby and the Forgotten Land",
    tab: "Kirby",
    accent: (225, 110, 150),
    kind: Some(crate::fmt::kirby::FORGOTTEN_LAND),
    markers: &["/Kirby/Star Coins"],
    subtitle: "file0, file1 or file2 from the Switch game: Star Coins, Rare Stones, Waddle Dees, Copy Abilities and figures.",
    tiles: &[("Star Coins", "/Kirby/Star Coins"), ("Rare Stones", "/Kirby/Rare Stones")],
    sections: &[],
    lists: &[],
    tables: &[
        Table {
            title: "Stages",
            path: "/Stages",
            name: &["/Stage"],
            only: &[],
            cols: &[("Cleared", "/Cleared"), ("Hidden Waddle Dees", "/Hidden Waddle Dees"), ("Missions done", "/Missions done")],
            names: &[],
        },
        Table { title: "Copy Abilities", path: "/Copy Abilities", name: &["/Ability"], only: &[], cols: &[("Available", "/Available")], names: &[] },
        Table { title: "Figures", path: "/Figures", name: &["/Figure"], only: &[], cols: &[("Owned", "/Owned")], names: &[] },
    ],
};

pub(super) const KIRBY_ALLIES: Spec = Spec {
    name: "Kirby Star Allies",
    tab: "Files",
    accent: (225, 110, 150),
    kind: Some(crate::fmt::kirby::STAR_ALLIES),
    markers: &["/Files"],
    subtitle: "savedata.dat from the Switch game: lives, Point Stars, stages and Dream Friends in each of the three files.",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Files", path: "/Files", name: &[], only: &[], cols: &[("Lives", "/Lives"), ("Point Stars", "/Point Stars")], names: &[] },
        Table {
            title: "Stages",
            path: "/Stages",
            name: &["/Stage"],
            only: &[],
            cols: &[
                ("File", "/File"), ("Opened", "/Opened"), ("Unlocked", "/Unlocked"), ("Cleared", "/Cleared"), ("Big Switch", "/Big Switch"),
                ("Rare piece", "/Rare piece"),
            ],
            names: &[],
        },
        Table { title: "Dream Friends", path: "/Dream Friends", name: &["/Friend"], only: &[], cols: &[("File", "/File"), ("Unlocked", "/Unlocked")], names: &[] },
    ],
};

pub(super) const MK8D: Spec = Spec {
    name: "Mario Kart 8 Deluxe",
    tab: "Records",
    accent: (215, 60, 60),
    kind: Some(crate::fmt::mk8d::KIND),
    markers: &["/Records/Coins"],
    subtitle: "userdata.dat from the Switch game: total coins, drifts and turbos.",
    tiles: &[("Coins", "/Records/Coins")],
    sections: &[Section {
        title: "Records",
        rows: &[
            ("Drifts", "/Records/Drifts"), ("Jump Boosts", "/Records/Jump Boosts"), ("Mini-Turbos", "/Records/Mini-Turbos"),
            ("Super Mini-Turbos", "/Records/Super Mini-Turbos"), ("Ultra Mini-Turbos", "/Records/Ultra Mini-Turbos"),
        ],
    }],
    lists: &[],
    tables: &[],
};

pub(super) const DKCTF: Spec = Spec {
    name: "Donkey Kong Country: Tropical Freeze",
    tab: "Items",
    accent: (80, 150, 200),
    kind: Some(crate::fmt::dkctf::KIND),
    markers: &["/Items/Banana Coins"],
    subtitle: "save.bin from the Switch game: Banana Coins, balloons and the items from Funky's shop.",
    tiles: &[("Banana Coins", "/Items/Banana Coins"), ("Red Balloon", "/Items/Red Balloon")],
    sections: &[Section {
        title: "Items",
        rows: &[
            ("Squawks", "/Items/Squawks"), ("Crash Guard", "/Items/Crash Guard"), ("Heart Boost", "/Items/Heart Boost"),
            ("Blue Balloon", "/Items/Blue Balloon"), ("Green Balloon", "/Items/Green Balloon"), ("Banana Juice", "/Items/Banana Juice"),
            ("Diddy Kong Barrel", "/Items/Diddy Kong Barrel"), ("Dixie Kong Barrel", "/Items/Dixie Kong Barrel"),
            ("Cranky Kong Barrel", "/Items/Cranky Kong Barrel"),
        ],
    }],
    lists: &[],
    tables: &[],
};

pub(super) const MHGU: Spec = Spec {
    name: "Monster Hunter Generations Ultimate",
    tab: "Hunters",
    accent: (190, 140, 60),
    kind: Some(crate::fmt::mhgu::KIND),
    markers: &["/Hunters"],
    subtitle: "system from the Switch game: zenny, Hunter Rank, points, the item box, talismans and Palicoes of every hunter.",
    tiles: &[],
    sections: &[],
    lists: &[List {
        title: "Crafting materials",
        path: "/Crafting materials",
        shape: Shape::Map,
        names: &[],
        max: Some(Max {
            ids: &crate::fmt::mhgu::MATERIALS,
            cap: 99,
            caps: &[],
            estimate: false,
            label: "",
            about: "Fills the first stack of each crafting material in the item box to 99, the most one slot holds, for the hunter you played last. Materials you have none of are left alone.",
        }),
    }],
    tables: &[
        Table {
            title: "Hunters",
            path: "/Hunters",
            name: &["/Name"],
            only: &[],
            cols: &[
                ("Hunter Rank", "/Hunter Rank"), ("Zenny", "/Zenny"), ("Wycademy points", "/Wycademy points"),
                ("Play time (seconds)", "/Play time (seconds)"),
            ],
            names: &[],
        },
        Table {
            title: "Village points",
            path: "/Village points",
            name: &["/Village"],
            only: &[],
            cols: &[("Hunter", "/Hunter"), ("Points", "/Points"), ("G Rank points", "/G Rank points")],
            names: &[],
        },
        Table { title: "Item box", path: "/Item box", name: &[], only: &[], cols: &[("Item", "/Item"), ("Count", "/Count"), ("Hunter", "/Hunter")], names: &[] },
        Table {
            title: "Talismans",
            path: "/Talismans",
            name: &["/Talisman"],
            only: &[],
            cols: &[
                ("Skill 1", "/Skill 1"), ("Points 1", "/Points 1"), ("Skill 2", "/Skill 2"), ("Points 2", "/Points 2"), ("Slots", "/Slots"),
                ("Hunter", "/Hunter"),
            ],
            names: &[],
        },
        Table { title: "Palicoes", path: "/Palicoes", name: &["/Name"], only: &[], cols: &[("Level", "/Level"), ("Forte", "/Forte"), ("Hunter", "/Hunter")], names: &[] },
    ],
};
