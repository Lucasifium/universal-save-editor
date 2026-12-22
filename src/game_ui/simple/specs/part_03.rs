use super::super::{List, Max, Section, Shape, Spec, Table};
use crate::i18n::tx;

// ------------------------------------------------------------------ Ghost of Tsushima
pub(super) const GHOST_OF_TSUSHIMA: Spec = Spec {
    name: "Ghost of Tsushima",
    tab: "Jin Sakai",
    accent: (190, 40, 40),
    kind: Some(crate::fmt::ghost_tsushima::KIND),
    markers: &["/Resources/Bamboo"],
    subtitle: "Documents\\Ghost of Tsushima DIRECTOR'S CUT\\<id>\\manual_NNNN.sav or auto.sav: supplies, flowers, Ghost Flowers, crafting materials and technique points to spend. The save's checksum is made again on save.",
    tiles: &[("Supplies", "/Resources/Supplies"), ("Technique points to spend", "/Progress/Technique points to spend")],
    sections: &[Section {
        title: "Progress",
        rows: &[
            ("Technique points to spend", "/Progress/Technique points to spend"),
            ("Legend earned (Tsushima)", "/Progress/Legend earned (Tsushima)"),
            ("Legend earned (Iki Island)", "/Progress/Legend earned (Iki Island)"),
        ],
    }],
    lists: &[List {
        title: "Resources",
        path: "/Resources",
        shape: Shape::Map,
        names: &[],
        max: Some(Max {
            ids: &["Bamboo", "Yew Wood", "Wax Wood", "Iron", "Steel", "Gold", "Linen", "Leather", "Silk", "Predator Hides"],
            cap: crate::fmt::ghost_tsushima::MATERIAL_MAX,
            caps: &[],
            estimate: false,
            label: "", about: "Raises bamboo, yew wood, wax wood, iron, steel, gold, linen, leather, silk and predator hides to 500, the carry limit fan wikis give. Amounts above that are kept. Flowers and Ghost Flowers are left alone.",
        }),
    }],
    tables: &[],
};

// ------------------------------------------------------------------ Dishonored 2
pub(super) const DISHONORED2: Spec = Spec {
    name: "Dishonored 2",
    tab: "Bonecharms",
    accent: (150, 110, 70),
    kind: Some(crate::fmt::dishonored2::KIND),
    markers: &["/Crafting/Raw Whalebone"],
    subtitle: "savegame\\SLOT<n>\\checkpoint.dat: Raw Whalebone, runes and ammo. Each ammo count goes up to what the save says the player can carry. The save is unpacked and packed again, with its check value, on save.",
    tiles: &[("Raw Whalebone", "/Crafting/Raw Whalebone"), ("Runes", "/Inventory/Runes")],
    sections: &[Section {
        title: "Save",
        rows: &[("Map", "/Save/Map"), ("Bonecharm traits learned", "/Save/Bonecharm traits learned")],
    }],
    lists: &[List {
        title: "Crafting materials",
        path: "/Crafting",
        shape: Shape::Map,
        names: &[],
        max: None,
    },
    List { title: "Runes and ammo", path: "/Inventory", shape: Shape::Map, names: &[], max: None }],
    tables: &[],
};

// ------------------------------------------------------------------ Deathloop

pub(super) const DEATHLOOP: Spec = Spec {
    name: "Deathloop",
    tab: "Colt",
    accent: (232, 120, 40),
    kind: None,
    markers: &["/save/commonState/TimeEssence/m_currency", "/save/commonState/Progression/m_day"],
    subtitle: "save.dloop in Saved Games\\Arkane Studios\\Deathloop\\base\\savegame\\<Steam id>\\SLOT01. The save's compressed data is unpacked and packed again with the compression library of any game on this PC (the game's own works), and the file's checksum is made again. Close the game and turn Steam Cloud off for it first, or Steam may bring the old save back. Weapons, trinkets and slabs are stored as numbers and are not listed.",
    tiles: &[
        ("Residuum", "/save/commonState/TimeEssence/m_currency"),
        ("Day of the loop", "/save/commonState/Progression/m_day"),
        ("Stress level", "/save/commonState/Progression/stressLoop/currentStressLevel"),
    ],
    sections: &[
        Section {
            title: "Colt",
            rows: &[
                ("Residuum", "/save/commonState/TimeEssence/m_currency"),
                ("Stress level", "/save/commonState/Progression/stressLoop/currentStressLevel"),
                ("Stress XP", "/save/commonState/Progression/stressLoop/currentStressXp"),
            ],
        },
        Section {
            title: "The loop",
            rows: &[
                ("Day", "/save/commonState/Progression/m_day"),
                ("Current location", "/save/commonState/Progression/m_currentLocation"),
                ("Targets killed this loop", "/save/commonState/Progression/m_killedTargetsCountInLoop"),
                ("Invasions so far", "/save/commonState/Progression/m_curInvasionCount"),
                ("First loop done", "/save/commonState/Progression/m_firstLoopDone"),
                ("Golden Loop done", "/save/commonState/Progression/m_goldenLoopDone"),
                ("Hunter (Julianna) unlocked", "/save/commonState/Progression/m_hunterUnlocked"),
                ("Void essence ability unlocked", "/save/commonState/Progression/m_voidEssenceAbilityUnlocked"),
                ("Speedrun challenge available", "/save/commonState/Progression/m_speedrunChallengeAvailable"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Dishonored

pub(super) const DISHONORED1: Spec = Spec {
    name: "Dishonored",
    tab: "Corvo",
    accent: (150, 130, 90),
    kind: Some(crate::fmt::dishonored1::KIND),
    markers: &[],
    subtitle: "Coins only for now: runes, rewire tools, elixirs and remedies aren't located yet. Back up the save first.",
    tiles: &[("Coins", "/Corvo/Coins")],
    sections: &[Section { title: "Purse", rows: &[("Coins", "/Corvo/Coins")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Red Dead Redemption

pub(super) const RDR1: Spec = Spec {
    name: "Red Dead Redemption",
    tab: "John",
    accent: (178, 34, 34),
    kind: Some(crate::fmt::rdr::KIND_1),
    markers: &["/John"],
    subtitle: "RDR2SAVE<n>.SAV (and REDDEAD2HCOR<n>.SAV, RDR2ZOMBIESAVE<n>.SAV) in Documents\\Rockstar Games\\Red Dead Redemption\\Profiles\\<id>. The save is decrypted and encrypted again with its CRC-32 when you save. Money, honor, fame, the Dead Eye meter and consumables can be changed; weapons, horses and kit are listed as owned. PS4 and Switch saves of the same release use the same format.",
    tiles: &[("Money ($)", "/John/Money ($)"), ("Honor", "/John/Honor"), ("Fame", "/John/Fame")],
    sections: &[
        Section { title: "John", rows: &[("Money ($)", "/John/Money ($)"), ("Honor", "/John/Honor"), ("Fame", "/John/Fame"), ("Dead Eye meter", "/John/Dead Eye meter")] },
        Section { title: "Save", rows: &[("Title", "/Save/Title")] },
    ],
    lists: &[
        List { title: "Consumables", path: "/Supplies", shape: Shape::Map, names: &[], max: None },
        List { title: "Weapons, horses and kit", path: "/Inventory", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ Red Dead Redemption 2

pub(super) const RDR2: Spec = Spec {
    name: "Red Dead Redemption 2",
    tab: "Arthur",
    accent: (160, 30, 30),
    kind: Some(crate::fmt::rdr::KIND_2),
    markers: &["/Arthur"],
    subtitle: "SRDR3<nnnn> in Documents\\Rockstar Games\\Red Dead Redemption 2\\Profiles\\<id> (story mode, PC). The save is decrypted, and its checksums are written again and it is encrypted when you save. Satchel stacks can be changed, and supplies the satchel lacks can be added (Add to satchel: an experimental step that grows the save; keep a backup). Weapons keep their own loaded ammo, which is left alone. Challenge ranks and compendium ticks change the record only: they do not hand out rewards. Compendium entries whose name is not known yet are shown by their number. Honor and camp funds also update the matching saved statistic. Horses show their bonding XP (2,450 reaches bonding level 4 on any horse), dirt and hunger, and each gun its wear, rust, soot and dirt (0 like new, 1 worn out); gold bars can be changed or added. Turn Steam/Rockstar cloud saves off for the game first, or the old save may come back. The gold bars are the treasure-hunting bars you sell to fences, not Online gold.",
    tiles: &[("Cash ($)", "/Arthur/Cash ($)"), ("Honor", "/Arthur/Honor"), ("Camp funds ($)", "/Camp/Camp funds ($)"), ("Gold bars", "/Provisions/Gold Bar")],
    sections: &[
        Section {
            title: "Arthur",
            rows: &[
                ("Cash ($)", "/Arthur/Cash ($)"),
                ("Honor", "/Arthur/Honor"),
                ("Health core", "/Arthur/Health core"),
                ("Stamina core", "/Arthur/Stamina core"),
                ("Dead Eye core", "/Arthur/Dead Eye core"),
                ("Health XP", "/Arthur/Health XP"),
                ("Stamina XP", "/Arthur/Stamina XP"),
                ("Dead Eye XP", "/Arthur/Dead Eye XP"),
                ("Weight", "/Arthur/Weight"),
                ("Saved health", "/Arthur/Saved health"),
            ],
        },
        Section { title: "Camp", rows: &[("Camp funds ($)", "/Camp/Camp funds ($)")] },
        Section {
            title: "Bounties",
            rows: &[
                ("Ambarino ($)", "/Bounties/Ambarino ($)"),
                ("New Hanover ($)", "/Bounties/New Hanover ($)"),
                ("Lemoyne ($)", "/Bounties/Lemoyne ($)"),
                ("West Elizabeth ($)", "/Bounties/West Elizabeth ($)"),
                ("New Austin ($)", "/Bounties/New Austin ($)"),
                ("Guarma ($)", "/Bounties/Guarma ($)"),
            ],
        },
        Section { title: "World", rows: &[("Hour", "/World/Hour"), ("Minute", "/World/Minute"), ("Second", "/World/Second"), ("Save", "/Save/Title")] },
    ],
    lists: &[
        List { title: "Ammunition", path: "/Ammunition", shape: Shape::Map, names: &[], max: None },
        List {
            title: "Consumables and herbs",
            path: "/Consumables",
            shape: Shape::Map,
            names: &[],
            max: None,
        },
        List {
            title: "Provisions",
            path: "/Provisions",
            shape: Shape::Map,
            names: &[],
            max: None,
        },
        List { title: "Statistics", path: "/Statistics", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[
        Table { title: "Challenges (rank 0 to 10)", path: "/Challenges", name: &[], cols: &[("Rank", "/Rank")], only: &[], names: &[] },
        Table { title: "Horses", path: "/Horses", name: &[], cols: &[("Bonding XP", "/Bonding XP"), ("Dirt", "/Dirt"), ("Hunger", "/Hunger")], only: &[], names: &[] },
        Table {
            title: "Weapon condition (0 like new, 1 worn out)",
            path: "/Weapons",
            name: &[],
            cols: &[("Wear", "/Wear"), ("Rust", "/Rust"), ("Soot", "/Soot"), ("Dirt", "/Dirt")],
            only: &[],
            names: &[],
        },
        Table { title: "Add to satchel", path: "/Add to satchel", name: &[], cols: &[("Add", "/Add"), ("Group", "/Group")], only: &[], names: &[] },
        Table { title: "Compendium: animals", path: "/Compendium/Animals", name: &[], cols: &[("Studied", "/Studied"), ("Discovered", "/Discovered")], only: &[], names: &[] },
        Table { title: "Compendium: plants", path: "/Compendium/Plants", name: &[], cols: &[("Studied", "/Studied")], only: &[], names: &[] },
        Table { title: "Compendium: fish", path: "/Compendium/Fish", name: &[], cols: &[("Studied", "/Studied")], only: &[], names: &[] },
        Table { title: "Compendium: horses", path: "/Compendium/Horses", name: &[], cols: &[("Studied", "/Studied")], only: &[], names: &[] },
        Table { title: "Compendium: weapons", path: "/Compendium/Weapons", name: &[], cols: &[("Owned", "/Owned")], only: &[], names: &[] },
        Table { title: "Compendium: equipment", path: "/Compendium/Equipment", name: &[], cols: &[("Owned", "/Owned")], only: &[], names: &[] },
    ],
};

// ------------------------------------------------------------------ Assassin's Creed (Brotherhood to Odyssey)
pub(super) const AC_BROTHERHOOD: Spec = Spec {
    name: "Assassin's Creed Brotherhood",
    tab: "Ezio",
    accent: (180, 40, 40),
    kind: Some(crate::fmt::anvil::KIND_BROTHERHOOD),
    markers: &["/Money/Money"],
    subtitle: "ACBROTHERHOODSAVEGAME0.SAV in Saved Games\\Assassin's Creed Brotherhood\\SAVES (or the Ubisoft Connect savegames folder). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back.",
    tiles: &[("Florins", "/Money/Money")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_REVELATIONS: Spec = Spec {
    name: "Assassin's Creed Revelations",
    tab: "Ezio",
    accent: (170, 60, 40),
    kind: Some(crate::fmt::anvil::KIND_REVELATIONS),
    markers: &["/Money/Money"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 40). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back.",
    tiles: &[("Akçe", "/Money/Money")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC3R: Spec = Spec {
    name: "Assassin's Creed III Remastered",
    tab: "Connor",
    accent: (60, 110, 160),
    kind: Some(crate::fmt::anvil::KIND_AC3R),
    markers: &["/Money/Money"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 5183). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back. The save ends with a 4-byte value that isn't understood yet and is kept as it is.",
    tiles: &[("Money", "/Money/Money")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_LIBERATION: Spec = Spec {
    name: "Assassin's Creed Liberation HD",
    tab: "Aveline",
    accent: (150, 80, 140),
    kind: Some(crate::fmt::anvil::KIND_LIBERATION),
    markers: &["/Money/Money"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (games 625 and 632). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back.",
    tiles: &[("Money", "/Money/Money")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_BLACK_FLAG: Spec = Spec {
    name: "Assassin's Creed IV Black Flag",
    tab: "Edward",
    accent: (40, 90, 150),
    kind: Some(crate::fmt::anvil::KIND_BLACK_FLAG),
    markers: &["/Money/Money"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 273 or 437). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back.",
    tiles: &[("Reales", "/Money/Money")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List {
            title: "Crafting materials",
            path: "/Crafting materials",
            shape: Shape::Map,
            names: &[],
            max: Some(Max { ids: &["Wood", "Metal", "Cloth"], cap: crate::fmt::anvil::BLACK_FLAG_CARGO, caps: &[], estimate: false, label: "", about: "Sets wood, metal and cloth to 2,000, what the Jackdaw's fully upgraded hold takes. Rum and sugar are trade goods and are left alone." }),
        },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_ROGUE: Spec = Spec {
    name: "Assassin's Creed Rogue",
    tab: "Shay",
    accent: (60, 120, 90),
    kind: Some(crate::fmt::anvil::KIND_ROGUE),
    markers: &["/Money/Money"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 895 or 934). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back.",
    tiles: &[("Reales", "/Money/Money")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List {
            title: "Crafting materials",
            path: "/Crafting materials",
            shape: Shape::Map,
            names: &[],
            max: Some(Max { ids: &["Wood", "Metal", "Cloth", "Stone"], cap: crate::fmt::anvil::ROGUE_CARGO, caps: &[], estimate: false, label: "", about: "Sets wood, metal, cloth and stone to 2,500, what the Morrigan's fully upgraded hold takes. Tobacco is a trade good and is left alone." }),
        },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_UNITY: Spec = Spec {
    name: "Assassin's Creed Unity",
    tab: "Arno",
    accent: (70, 80, 160),
    kind: Some(crate::fmt::anvil::KIND_UNITY),
    markers: &["/Money/Money"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 720 or 857). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back.",
    tiles: &[("Francs", "/Money/Money"), ("Creed Points", "/Money/Creed Points")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_SYNDICATE: Spec = Spec {
    name: "Assassin's Creed Syndicate",
    tab: "Frye twins",
    accent: (140, 40, 60),
    kind: Some(crate::fmt::anvil::KIND_SYNDICATE),
    markers: &["/Money/Money"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 1875 or 1957). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back. The save ends with a 4-byte value that isn't understood yet and is kept as it is.",
    tiles: &[("Pounds", "/Money/Money")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_ORIGINS: Spec = Spec {
    name: "Assassin's Creed Origins",
    tab: "Bayek",
    accent: (200, 150, 60),
    kind: Some(crate::fmt::anvil::KIND_ORIGINS),
    markers: &["/Money/Drachmae"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 3539 or 4923). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back. The save ends with a 4-byte value that isn't understood yet and is kept as it is. Other crafting materials are stored by item number and aren't named yet.",
    tiles: &[("Drachmae", "/Money/Drachmae"), ("XP", "/Progress/XP"), ("Ability points", "/Progress/Ability points")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }, Section { title: "Progress", rows: &[("XP", "/Progress/XP"), ("Ability points", "/Progress/Ability points")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
pub(super) const AC_ODYSSEY: Spec = Spec {
    name: "Assassin's Creed Odyssey",
    tab: "Misthios",
    accent: (60, 140, 170),
    kind: Some(crate::fmt::anvil::KIND_ODYSSEY),
    markers: &["/Money/Drachmae"],
    subtitle: "<number>.save in the Ubisoft Connect savegames folder (game 5059 or 5092). The save is unscrambled, unpacked and packed again with its block checks; the account it belongs to is kept. Close the game and turn cloud saves off in Ubisoft Connect first, or the old save may come back.",
    tiles: &[("Drachmae", "/Money/Drachmae"), ("XP", "/Progress/XP"), ("Ability points", "/Progress/Ability points")],
    sections: &[Section { title: "Save", rows: &[("Game", "/Save/Game")] }, Section { title: "Progress", rows: &[("XP", "/Progress/XP"), ("Ability points", "/Progress/Ability points")] }],
    lists: &[
        List { title: "Crafting materials", path: "/Crafting materials", shape: Shape::Map, names: &[], max: None },
        List { title: "Trade goods", path: "/Trade goods", shape: Shape::Map, names: &[], max: None },
        List { title: "Tools and ammunition", path: "/Tools and ammunition", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ WorldBox

pub(super) const WORLDBOX: Spec = Spec {
    name: "WorldBox - God Simulator",
    tab: "World",
    accent: (92, 168, 96),
    kind: None,
    markers: &["/mapStats/id_unit", "/actors_data"],
    subtitle: "A map.wbox from AppData\\LocalLow\\mkarpenko\\WorldBox\\saves\\saveN (zlib-compressed JSON, unpacked and packed again). Every unit's level, experience, health, hunger and ruler stats, and the first village's stored resources.",
    tiles: &[("Population", "/mapStats/population"), ("Deaths", "/mapStats/deaths")],
    sections: &[],
    lists: &[List {
        title: "First village: stored resources",
        path: "/cities/0/storage/savedResources",
        shape: Shape::Array { id_key: "id", qty_keys: &["amount"], empty: &[] },
        names: &[],
        max: None,
    }],
    tables: &[Table {
        title: "Units",
        path: "/actors_data",
        name: &["/name"],
        only: &[],
        cols: &[
            ("Level", "/level"), ("Experience", "/experience"), ("Health", "/health"), ("Hunger", "/hunger"), ("Diplomacy", "/diplomacy"),
            ("Intelligence", "/intelligence"), ("Stewardship", "/stewardship"), ("Warfare", "/warfare"), ("Age", "/age_overgrowth"), ("Children", "/children"),
        ],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Core Keeper

pub(super) const CK_SKILLS: &[(&str, &str)] = &[("0", "Mining"), ("1", "Running"), ("2", "Melee"), ("3", "Vitality"), ("4", "Crafting"), ("5", "Range"), ("6", "Gardening"), ("7", "Fishing"), ("8", "Cooking"), ("9", "Magic"), ("10", "Summoning")];

pub(super) const CK_ITEMS: &[(&str, &str)] = &[("37", "Galaxite Mining Pick"), ("38", "Galaxite Shovel"), ("52", "Iron Fishing Rod"), ("55", "Galaxite Fishing Rod"), ("65", "Galaxite Sledge"), ("110", "Torch"), ("210", "Locked Copper Chest"), ("212", "Copper Key"), ("300", "Wall Dirt Block"), ("327", "Wall Limestone Block"), ("1246", "Pet Prince Slime Blob"), ("1500", "Copper Ore"), ("1522", "Octarine Ore"), ("1610", "Wood"), ("1640", "Fiber"), ("1648", "Scrap Part"), ("3510", "Jelly Fish"), ("5041", "Rusty Spoon"), ("5042", "Green Kelp"), ("5044", "Amber Fish Egg"), ("6581", "Speeder Boat"), ("7900", "Milk"), ("8301", "Orb Lantern"), ("8322", "Octarine Shield"), ("8340", "Swift Feather"), ("8341", "Azeos Swift Feather"), ("8384", "Bait Octopus Boss"), ("8404", "Octarine Backpack"), ("8504", "Iron Helm"), ("8514", "Octarine Helm"), ("8523", "Galaxite Helm"), ("8614", "Octarine Breast Armor"), ("8623", "Galaxite Breast Armor"), ("8652", "Alien Tech Breast Armor"), ("8704", "Iron Pants Armor"), ("8708", "Octarine Pants Armor"), ("8717", "Galaxite Pants Armor"), ("8727", "Tamer Pants Armor"), ("8808", "Remedaisy Necklace"), ("8839", "Fang Necklace"), ("8850", "Clot Ring"), ("8855", "Ring Of Rock"), ("8859", "Sky Ring"), ("8861", "Petal Ring"), ("8862", "Mold Ring"), ("8907", "Slippery Slime Sword"), ("8908", "Galaxite Sword"), ("9002", "Small Bomb"), ("9112", "Blowpipe"), ("9114", "Octarine Bow"), ("9119", "Bubble Gun"), ("9400", "Healing Potion"), ("9404", "Greater Healing Potion"), ("9500", "Cooked Soup"), ("9502", "Cooked Salad"), ("9503", "Cooked Wrap"), ("9504", "Cooked Steak"), ("9509", "Cooked Fillet"), ("9513", "Cooked Pan Curry")];

pub(super) const COREKEEPER: Spec = Spec {
    name: "Core Keeper",
    tab: "Character",
    accent: (200, 140, 70),
    kind: None,
    markers: &["/characterGuid", "/skills", "/inventory"],
    subtitle: "A character .json from AppData\\LocalLow\\Pugstorm\\Core Keeper\\Steam\\<id>\\saves. Skill experience, coins, health and inventory counts. Close the game before editing.",
    tiles: &[("Ancient coins", "/coinAmount"), ("Max health", "/maxHealth")],
    sections: &[],
    lists: &[
        List { title: "Skill experience", path: "/skills", shape: Shape::Array { id_key: "skillID", qty_keys: &["value"], empty: &[] }, names: CK_SKILLS, max: None },
        List { title: "Inventory", path: "/inventory", shape: Shape::Array { id_key: "objectID", qty_keys: &["amount"], empty: &[] }, names: CK_ITEMS, max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ HoloCure

pub(super) const HOLOCURE: Spec = Spec {
    name: "HoloCure - Save the Fans!",
    tab: "Fans",
    accent: (110, 190, 235),
    kind: None,
    markers: &["/holoCoins", "/unlockedWeapons", "/ATK"],
    subtitle: "A save_n.dat from %LOCALAPPDATA%\\HoloCure (base64 JSON, unpacked and packed again). HoloCoins and the level of each upgrade.",
    tiles: &[("HoloCoins", "/holoCoins")],
    sections: &[Section {
        title: "Upgrades (levels)",
        rows: &[
            ("ATK", "/ATK"), ("HP", "/HP"), ("SPD", "/SPD"), ("Crit", "/crit"), ("Pickup range", "/pickupRange"), ("Haste", "/haste"),
            ("Damage resistance", "/DR"), ("Regen", "/regen"), ("Special cooldown", "/specCDR"), ("Enhance", "/enhanceUp"), ("EXP", "/EXP"),
            ("Money gain", "/moneyGain"), ("Rerolls", "/reroll"), ("Refund", "/refund"), ("Eliminate", "/eliminate"), ("Skill damage", "/skillDamage"),
            ("Food", "/food"), ("Growth", "/growth"), ("Item limit", "/itemLimit"), ("Weapon limit", "/weaponLimit"), ("Fandom", "/fandom"), ("Stamps", "/stamps"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Potion Craft

pub(super) const POTION_CRAFT: Spec = Spec {
    name: "Potion Craft: Alchemist Simulator",
    tab: "Alchemist",
    accent: (150, 110, 200),
    kind: None,
    markers: &["/1/gold", "/1/playerInventory"],
    subtitle: "A .pcsave from AppData\\LocalLow\\niceplay games\\Potion Craft\\SavesSteam (shown as two parts: the save's name and day, then the game state). Close the game before editing.",
    tiles: &[("Gold", "/1/gold"), ("Popularity", "/1/popularity"), ("Karma", "/1/karma"), ("Level", "/1/experience/currentLvl")],
    sections: &[Section {
        title: "Alchemist",
        rows: &[("Gold", "/1/gold"), ("Popularity", "/1/popularity"), ("Karma", "/1/karma"), ("Experience", "/1/experience/currentExp"), ("Level", "/1/experience/currentLvl"), ("Day", "/1/day")],
    }],
    lists: &[List {
        title: "Inventory",
        path: "/1/playerInventory",
        shape: Shape::Array { id_key: "name", qty_keys: &["count"], empty: &[] },
        names: &[],
        max: None,
    }],
    tables: &[],
};

// ------------------------------------------------------------------ World War Z

pub(super) const WWZ: Spec = Spec {
    name: "World War Z (and Aftermath)",
    tab: "Survivor",
    accent: (200, 80, 60),
    kind: None,
    markers: &["/UserProgression/Shared/sharedProgressionJson/currency"],
    subtitle: "user_progression.dat from %LOCALAPPDATA%\\Saber\\WWZ\\client\\storage\\slots (unpacked with the key derived from the file name, and packed again).",
    tiles: &[
        ("Currency", "/UserProgression/Shared/sharedProgressionJson/currency"),
        ("Coins", "/UserProgression/Shared/sharedProgressionJson/coins"),
        ("Level", "/UserProgression/Shared/sharedProgressionJson/level"),
    ],
    sections: &[],
    lists: &[],
    tables: &[Table {
        title: "Class perks",
        path: "/UserProgression/PVE/perksProgressionJson/data",
        name: &[],
        only: &[],
        cols: &[("Level", "/level"), ("Experience", "/experience"), ("Prestige", "/prestige")],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Roboquest

pub(super) const ROBOQUEST: Spec = Spec {
    name: "Roboquest",
    tab: "Robot",
    accent: (240, 170, 40),
    kind: Some("Unreal Engine save (BP_SaveGame_Profile_C)"),
    markers: &["/WrenchAmount", "/PlayerClass"],
    subtitle: "RQProfile.sav from %LOCALAPPDATA%\\RoboQuest\\Saved\\SaveGames. Wrenches, difficulty, class and statistics.",
    tiles: &[("Wrenches", "/WrenchAmount"), ("Wrenches spent", "/ConsumedWrenches"), ("Player level", "/Saved_PlayerData/PlayerLevel")],
    sections: &[
        Section {
            title: "Profile",
            rows: &[("Wrenches", "/WrenchAmount"), ("Wrenches spent", "/ConsumedWrenches"), ("Class", "/PlayerClass"), ("Difficulty", "/Difficulty"), ("Secret ruins found", "/SecretRuins")],
        },
        Section {
            title: "Statistics",
            rows: &[
                ("Enemies destroyed", "/Stats/NB_ENEMY_DESTROY"), ("Bosses taken down", "/Stats/NB_BOSS_TAKEDOWN"), ("Damage dealt", "/Stats/NB_DAMAGE_DEALT"),
                ("Power cells gathered", "/Stats/NB_POWERCELL_GATHER"), ("Wrenches gathered", "/Stats/NB_WRENCH_GATHER"), ("Gadgets unlocked", "/Stats/NB_GADGET_UNLOCK"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Car Mechanic Simulator 2018

pub(super) const CMS18: Spec = Spec {
    name: "Car Mechanic Simulator 2018",
    tab: "Mechanic",
    accent: (230, 120, 40),
    kind: Some(".NET BinaryFormatter (GlobalDataWrapper)"),
    markers: &["/playerMoney", "/PlayerLevel"],
    subtitle: "GlobalData.dat from a profile folder (profile0 …) of the game's Saves folder. Money, level and experience.",
    tiles: &[("Money", "/playerMoney"), ("Level", "/PlayerLevel"), ("Experience", "/playerExp")],
    sections: &[Section { title: "Profile", rows: &[("Money", "/playerMoney"), ("Level", "/PlayerLevel"), ("Experience", "/playerExp"), ("Missions finished", "/MissionsFinished"), ("Sheds available", "/ShedsAvailable")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ The Long Drive

pub(super) const LONGDRIVE: Spec = Spec {
    name: "The Long Drive",
    tab: "Driver",
    accent: (230, 170, 60),
    kind: Some(".NET BinaryFormatter (savedata)"),
    markers: &["/player/hp", "/player/food", "/time"],
    subtitle: "TLDsaveData.tlds from a save folder of the game. The driver's vitals and the world time; the distance driven is in TLDsaveProp.tldsp (the same folder).",
    tiles: &[("Health", "/player/hp"), ("Food", "/player/food"), ("Water", "/player/water"), ("Sleep", "/player/sleep")],
    sections: &[Section { title: "Driver", rows: &[("Health", "/player/hp"), ("Food", "/player/food"), ("Water", "/player/water"), ("Sleep", "/player/sleep"), ("World time", "/time")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ The Long Drive (properties)

pub(super) const LONGDRIVE_PROP: Spec = Spec {
    name: "The Long Drive",
    tab: "Trip",
    accent: (230, 170, 60),
    kind: Some(".NET BinaryFormatter (saveproperties)"),
    markers: &["/driven", "/seed"],
    subtitle: "TLDsaveProp.tldsp from a save folder of the game: the distance driven and the world seed.",
    tiles: &[("Driven", "/driven"), ("Seed", "/seed")],
    sections: &[Section { title: "Trip", rows: &[("Distance driven", "/driven"), ("World seed", "/seed")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Xenoblade Chronicles 2

/// An item list of Xenoblade Chronicles 2.
const fn xc2_items(title: &'static str, path: &'static str, max: Option<Max>) -> List {
    List { title, path, shape: Shape::Map, names: &[], max }
}

pub(super) const XC2: Spec = Spec {
    name: "Xenoblade Chronicles 2",
    tab: "Party",
    accent: (70, 190, 130),
    kind: Some(crate::fmt::xc2::KIND),
    markers: &["/Party/Gold"],
    subtitle: "A Switch save from an emulator or a dump (bf2savefile.sav).",
    tiles: &[("Gold", "/Party/Gold"), ("Ether crystals", "/Party/Ether crystals"), ("Play time", "/Party/Play time")],
    sections: &[],
    lists: &[
        xc2_items(
            "Collectibles",
            "/Collectibles",
            Some(Max {
                ids: &crate::fmt::xc2_tables::REFINING,
                cap: crate::fmt::xc2::STACK,
                caps: &[],
                estimate: false,
                label: "",
                about: "Sets everything used to refine aux cores to 99, the most the game holds. Quest items are left alone.",
            }),
        ),
        xc2_items("Core crystals", "/Core crystals", None),
        xc2_items("Core chips", "/Core chips", None),
        xc2_items("Accessories", "/Accessories", None),
        xc2_items("Aux cores", "/Aux cores", None),
        xc2_items("Unrefined aux cores", "/Unrefined aux cores", None),
        xc2_items("Pouch items", "/Pouch items", None),
        xc2_items("Boosters", "/Boosters", None),
        xc2_items("Treasure", "/Treasure", None),
        xc2_items("Salvage cylinders", "/Salvage cylinders", None),
    ],
    tables: &[Table {
        title: "Drivers",
        path: "/Drivers",
        name: &[],
        cols: &[
            ("Level", "/Level"),
            ("Bonus experience", "/Bonus experience"),
            ("SP", "/SP"),
            ("Bravery", "/Bravery"),
            ("Truth", "/Truth"),
            ("Compassion", "/Compassion"),
            ("Justice", "/Justice"),
        ],
        only: &[],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Dragon Quest XI S

pub(super) const DQ11: Spec = Spec {
    name: "Dragon Quest XI S",
    tab: "Party",
    accent: (90, 150, 235),
    kind: Some(crate::fmt::dq11::KIND),
    markers: &["/Characters"],
    subtitle: "A PC save (data000.sav and the other slots).",
    tiles: &[
        ("Gold", "/Party/Gold"),
        ("Mini medals", "/Party/Mini medals"),
        ("Perfectionist pearls", "/Party/Perfectionist pearls"),
        ("Casino tokens", "/Party/Casino tokens"),
    ],
    sections: &[],
    lists: &[
        List {
            title: "Items",
            path: "/Items",
            shape: Shape::Map,
            names: &[],
            max: Some(Max {
                ids: &crate::fmt::dq11_items::MATERIALS,
                cap: crate::fmt::dq11::STACK,
                caps: &[],
                estimate: false,
                label: "",
                about: "Sets everything used in forging to 99, the most the bag holds. Key items are left alone.",
            }),
        },
        List { title: "Equipment", path: "/Equipment", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[Table {
        title: "Characters",
        path: "/Characters",
        name: &[],
        cols: &[
            ("Level", "/Level"),
            ("Experience", "/Experience"),
            ("HP", "/HP"),
            ("Max HP", "/Max HP"),
            ("MP", "/MP"),
            ("Max MP", "/Max MP"),
            ("Attack", "/Attack"),
            ("Defence", "/Defence"),
            ("Agility", "/Agility"),
            ("Deftness", "/Deftness"),
            ("Charm", "/Charm"),
            ("Magical might", "/Magical might"),
            ("Magical mending", "/Magical mending"),
        ],
        only: &[],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Xenoblade Chronicles 3

pub(super) const XC3: Spec = Spec {
    name: "Xenoblade Chronicles 3",
    tab: "Party",
    accent: (64, 160, 220),
    kind: Some(crate::fmt::xc3::KIND),
    markers: &["/Party/Gold"],
    subtitle: "A Switch save from an emulator or a dump (bf3game*.sav).",
    tiles: &[
        ("Gold", "/Party/Gold"),
        ("Nopon Coins (Silver)", "/Party/Nopon Coins (Silver)"),
        ("Nopon Coins (Gold)", "/Party/Nopon Coins (Gold)"),
        ("Ether cylinders", "/Party/Ether cylinders"),
        ("Play time (seconds)", "/Party/Play time (seconds)"),
    ],
    sections: &[],
    lists: &[
        List {
            title: "Collectibles",
            path: "/Collectibles",
            shape: Shape::Map,
            names: &[],
            max: Some(Max {
                ids: &crate::fmt::xc3_tables::GEM_MATERIALS,
                cap: crate::fmt::xc3::STACK,
                caps: &[],
                estimate: false,
                label: "",
                about: "Sets everything gem recipes use to 99, the most the game holds. Quest items are left alone.",
            }),
        },
        List { title: "Accessories", path: "/Accessories", shape: Shape::Map, names: &[], max: None },
        List { title: "Gems", path: "/Gems", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[Table {
        title: "Characters",
        path: "/Characters",
        name: &[],
        cols: &[("Level", "/Level"), ("Experience", "/Experience"), ("Bonus experience", "/Bonus experience")],
        only: &[],
        names: &[],
    }],
};

pub(super) const MLDT: Spec = Spec {
    name: "Mario & Luigi: Dream Team",
    tab: "Brothers",
    accent: (220, 50, 50),
    kind: Some(crate::fmt::mldt::KIND),
    markers: &["/Coins"],
    subtitle: "A decrypted 3DS save (ML4_001.sav). Coins, both brothers' level, experience and stats, and the counts of recovery items, battle items and beans.",
    tiles: &[("Coins", "/Coins")],
    sections: &[
        Section {
            title: "Mario",
            rows: &[
                ("Level", "/Mario/Level"),
                ("Experience", "/Mario/Experience"),
                ("HP", "/Mario/HP"),
                ("Max HP", "/Mario/Max HP"),
                ("BP", "/Mario/BP"),
                ("Max BP", "/Mario/Max BP"),
                ("Power", "/Mario/Power"),
                ("Defense", "/Mario/Defense"),
                ("Speed", "/Mario/Speed"),
                ("Stache", "/Mario/Stache"),
            ],
        },
        Section {
            title: "Luigi",
            rows: &[
                ("Level", "/Luigi/Level"),
                ("Experience", "/Luigi/Experience"),
                ("HP", "/Luigi/HP"),
                ("Max HP", "/Luigi/Max HP"),
                ("BP", "/Luigi/BP"),
                ("Max BP", "/Luigi/Max BP"),
                ("Power", "/Luigi/Power"),
                ("Defense", "/Luigi/Defense"),
                ("Speed", "/Luigi/Speed"),
                ("Stache", "/Luigi/Stache"),
            ],
        },
        Section {
            title: "Recovery items",
            rows: &[
                ("Mushroom", "/Recovery items/Mushroom"),
                ("Super Mushroom", "/Recovery items/Super Mushroom"),
                ("Ultra Mushroom", "/Recovery items/Ultra Mushroom"),
                ("Max Mushroom", "/Recovery items/Max Mushroom"),
                ("Nut", "/Recovery items/Nut"),
                ("Super Nut", "/Recovery items/Super Nut"),
                ("Ultra Nut", "/Recovery items/Ultra Nut"),
                ("Max Nut", "/Recovery items/Max Nut"),
                ("Syrup Jar", "/Recovery items/Syrup Jar"),
                ("Super Syrup Jar", "/Recovery items/Super Syrup Jar"),
                ("Ultra Syrup Jar", "/Recovery items/Ultra Syrup Jar"),
                ("Max Syrup Jar", "/Recovery items/Max Syrup Jar"),
                ("Candy", "/Recovery items/Candy"),
                ("Super Candy", "/Recovery items/Super Candy"),
                ("Ultra Candy", "/Recovery items/Ultra Candy"),
                ("Max Candy", "/Recovery items/Max Candy"),
                ("1-Up Mushroom", "/Recovery items/1-Up Mushroom"),
                ("1-Up Deluxe", "/Recovery items/1-Up Deluxe"),
                ("Refreshing Herb", "/Recovery items/Refreshing Herb"),
            ],
        },
        Section {
            title: "Battle items",
            rows: &[("Taunt Ball", "/Battle items/Taunt Ball"), ("Shock Bomb", "/Battle items/Shock Bomb"), ("Boo Biscuit", "/Battle items/Boo Biscuit"), ("Secret Box", "/Battle items/Secret Box")],
        },
        Section {
            title: "Beans",
            rows: &[
                ("HP Bean", "/Beans/HP Bean"),
                ("Bros. Bean", "/Beans/Bros. Bean"),
                ("Power Bean", "/Beans/Power Bean"),
                ("Defense Bean", "/Beans/Defense Bean"),
                ("Speed Bean", "/Beans/Speed Bean"),
                ("Stache Bean", "/Beans/Stache Bean"),
                ("Super HP Bean", "/Beans/Super HP Bean"),
                ("Super Bros. Bean", "/Beans/Super Bros. Bean"),
                ("Super Power Bean", "/Beans/Super Power Bean"),
                ("Super Defense Bean", "/Beans/Super Defense Bean"),
                ("Super Speed Bean", "/Beans/Super Speed Bean"),
                ("Super Stache Bean", "/Beans/Super Stache Bean"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const SMASH: Spec = Spec {
    name: "Super Smash Bros. Ultimate",
    tab: "Smash",
    accent: (230, 60, 60),
    kind: Some(crate::fmt::nintendo::SMASH_KIND),
    markers: &["/Main/Gold"],
    subtitle: "A Switch system_data.bin (decrypted). Gold, tickets, hammers, snacks, SP and the spirit board item counts.",
    tiles: &[("Gold", "/Main/Gold"), ("SP", "/Spirits/SP")],
    sections: &[
        Section {
            title: "Main",
            rows: &[("Tickets", "/Main/Tickets"), ("Gold", "/Main/Gold"), ("Hammers", "/Main/Hammers")],
        },
        Section {
            title: "Spirits",
            rows: &[("Snacks (S)", "/Spirits/Snacks (S)"), ("Snacks (M)", "/Spirits/Snacks (M)"), ("Snacks (L)", "/Spirits/Snacks (L)"), ("SP", "/Spirits/SP")],
        },
        Section {
            title: "Spirit board items",
            rows: &[
                ("Shuffle all", "/Spirit board items/Shuffle all"),
                ("All primaries", "/Spirit board items/All primaries"),
                ("All supports", "/Spirit board items/All supports"),
                ("Filler", "/Spirit board items/Filler"),
                ("Rematch", "/Spirit board items/Rematch"),
                ("50% damage", "/Spirit board items/50% damage"),
                ("Slow FS charging", "/Spirit board items/Slow FS charging"),
                ("Weaken minions", "/Spirit board items/Weaken minions"),
                ("Health drain", "/Spirit board items/Health drain"),
                ("Disable items", "/Spirit board items/Disable items"),
                ("Shield spacer", "/Spirit board items/Shield spacer"),
                ("Sluggish shield", "/Spirit board items/Sluggish shield"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const MK7: Spec = Spec {
    name: "Mario Kart 7",
    tab: "Kart",
    accent: (230, 120, 30),
    kind: Some(crate::fmt::nintendo::MK7_KIND),
    markers: &["/Player/Coins"],
    subtitle: "A decrypted 3DS system0.dat. Coins, StreetPass count, online wins and losses, and VR points; the save's checksum is rewritten.",
    tiles: &[("Coins", "/Player/Coins"), ("VR points", "/Player/VR points")],
    sections: &[
        Section {
            title: "Player",
            rows: &[
                ("Name", "/Player/Name"),
                ("Coins", "/Player/Coins"),
                ("StreetPass", "/Player/StreetPass"),
                ("Online wins", "/Player/Online wins"),
                ("Online losses", "/Player/Online losses"),
                ("VR points", "/Player/VR points"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const SKC: Spec = Spec {
    name: "Super Kirby Clash",
    tab: "Clash",
    accent: (240, 110, 170),
    kind: Some(crate::fmt::nintendo::SKC_KIND),
    markers: &["/Resources/Apple gems"],
    subtitle: "A decrypted 3DS savedata.dat. Apple gems and the four kinds of shards.",
    tiles: &[("Apple gems", "/Resources/Apple gems")],
    sections: &[
        Section {
            title: "Resources",
            rows: &[
                ("Apple gems", "/Resources/Apple gems"),
                ("Apple gems bought", "/Resources/Apple gems bought"),
                ("Red shards", "/Resources/Red shards"),
                ("Blue shards", "/Resources/Blue shards"),
                ("Yellow shards", "/Resources/Yellow shards"),
                ("Rare shards", "/Resources/Rare shards"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Undertale Yellow

pub(super) const UTY: Spec = Spec {
    name: "Undertale Yellow",
    tab: "Clover",
    accent: (255, 222, 0),
    kind: Some("INI / config"),
    markers: &["/Save1/Gold", "/Save1/MAXHP", "/Items"],
    subtitle: "The save file from %LOCALAPPDATA%\\UNDERTALE_YELLOW (the one with Save1 and Items sections). Stats, gold, equipment names, the eight item slots and the play time. Layout from KockaAdmiralac's uty-save-editor.",
    tiles: &[("Gold", "/Save1/Gold"), ("LV", "/Save1/LV"), ("HP", "/Save1/HP")],
    sections: &[
        Section { title: "Stats", rows: &[
            ("LV", "/Save1/LV"), ("EXP", "/Save1/EXP"), ("Gold", "/Save1/Gold"), ("HP", "/Save1/HP"), ("Max HP", "/Save1/MAXHP"),
            ("AT (primary)", "/Save1/AT - Primary"), ("AT (ammo)", "/Save1/AT - Secondary"), ("DF (primary)", "/Save1/DFP"), ("DF (accessory)", "/Save1/DFS"),
            ("PP", "/Save1/PP"), ("Max PP", "/Save1/MAXPP"), ("SP", "/Save1/SP"), ("Max SP", "/Save1/MAXSP"), ("RP", "/Save1/RP"), ("Max RP", "/Save1/MAXRP"),
        ] },
        Section { title: "Equipment (names as the game writes them)", rows: &[
            ("Weapon", "/Save1/Weapon"), ("Ammo", "/Save1/Ammo"), ("Armor", "/Save1/Armor"), ("Accessory", "/Save1/Accessory"),
        ] },
        Section { title: "Items", rows: &[
            ("Slot 1", "/Items/00"), ("Slot 2", "/Items/01"), ("Slot 3", "/Items/02"), ("Slot 4", "/Items/03"),
            ("Slot 5", "/Items/04"), ("Slot 6", "/Items/05"), ("Slot 7", "/Items/06"), ("Slot 8", "/Items/07"),
        ] },
        Section { title: "Progress", rows: &[("Play time (seconds)", "/Playtime/Seconds"), ("Fast travel unlocked", "/Save1/FTravel"), ("Running allowed", "/Save1/playerCanRun")] },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Daggerfall Unity

pub(super) const DAGGERFALL_UNITY: Spec = Spec {
    name: "The Elder Scrolls II: Daggerfall (Daggerfall Unity)",
    tab: "Character",
    accent: (170, 60, 50),
    kind: None,
    markers: &["/playerData/playerEntity/goldPieces", "/playerData/playerEntity/stats/Luck", "/playerData/playerEntity/skills/Archery"],
    subtitle: "SaveData.txt from a Daggerfall Unity save folder (LocalLow\\Daggerfall Workshop\\Daggerfall Unity\\Saves\\<name>-<n>). Gold carried, level, health, the eight attributes, all 35 skills, resistances, reputations and the gold in each region's bank. Attributes and skills run 0 to 100.",
    tiles: &[("Gold carried", "/playerData/playerEntity/goldPieces"), ("Level", "/playerData/playerEntity/level")],
    sections: &[
        Section {
            title: "Character",
            rows: &[
                ("Gold carried", "/playerData/playerEntity/goldPieces"),
                ("Level", "/playerData/playerEntity/level"),
                ("Current health", "/playerData/playerEntity/currentHealth"),
                ("Maximum health", "/playerData/playerEntity/maxHealth"),
                ("Current magicka", "/playerData/playerEntity/currentMagicka"),
                ("Current fatigue", "/playerData/playerEntity/currentFatigue"),
            ],
        },
        Section {
            title: "Attributes",
            rows: &[
                ("Strength", "/playerData/playerEntity/stats/Strength"),
                ("Intelligence", "/playerData/playerEntity/stats/Intelligence"),
                ("Willpower", "/playerData/playerEntity/stats/Willpower"),
                ("Agility", "/playerData/playerEntity/stats/Agility"),
                ("Endurance", "/playerData/playerEntity/stats/Endurance"),
                ("Personality", "/playerData/playerEntity/stats/Personality"),
                ("Speed", "/playerData/playerEntity/stats/Speed"),
                ("Luck", "/playerData/playerEntity/stats/Luck"),
            ],
        },
        Section {
            title: "Skills",
            rows: &[
                ("Medical", "/playerData/playerEntity/skills/Medical"),
                ("Etiquette", "/playerData/playerEntity/skills/Etiquette"),
                ("Streetwise", "/playerData/playerEntity/skills/Streetwise"),
                ("Jumping", "/playerData/playerEntity/skills/Jumping"),
                ("Orcish", "/playerData/playerEntity/skills/Orcish"),
                ("Harpy", "/playerData/playerEntity/skills/Harpy"),
                ("Giantish", "/playerData/playerEntity/skills/Giantish"),
                ("Dragonish", "/playerData/playerEntity/skills/Dragonish"),
                ("Nymph", "/playerData/playerEntity/skills/Nymph"),
                ("Daedric", "/playerData/playerEntity/skills/Daedric"),
                ("Spriggan", "/playerData/playerEntity/skills/Spriggan"),
                ("Centaurian", "/playerData/playerEntity/skills/Centaurian"),
                ("Impish", "/playerData/playerEntity/skills/Impish"),
                ("Lockpicking", "/playerData/playerEntity/skills/Lockpicking"),
                ("Mercantile", "/playerData/playerEntity/skills/Mercantile"),
                ("Pickpocket", "/playerData/playerEntity/skills/Pickpocket"),
                ("Stealth", "/playerData/playerEntity/skills/Stealth"),
                ("Swimming", "/playerData/playerEntity/skills/Swimming"),
                ("Climbing", "/playerData/playerEntity/skills/Climbing"),
                ("Backstabbing", "/playerData/playerEntity/skills/Backstabbing"),
                ("Dodging", "/playerData/playerEntity/skills/Dodging"),
                ("Running", "/playerData/playerEntity/skills/Running"),
                ("Destruction", "/playerData/playerEntity/skills/Destruction"),
                ("Restoration", "/playerData/playerEntity/skills/Restoration"),
                ("Illusion", "/playerData/playerEntity/skills/Illusion"),
                ("Alteration", "/playerData/playerEntity/skills/Alteration"),
                ("Thaumaturgy", "/playerData/playerEntity/skills/Thaumaturgy"),
                ("Mysticism", "/playerData/playerEntity/skills/Mysticism"),
                ("Short Blade", "/playerData/playerEntity/skills/ShortBlade"),
                ("Long Blade", "/playerData/playerEntity/skills/LongBlade"),
                ("Hand-to-Hand", "/playerData/playerEntity/skills/HandToHand"),
                ("Axe", "/playerData/playerEntity/skills/Axe"),
                ("Blunt Weapon", "/playerData/playerEntity/skills/BluntWeapon"),
                ("Archery", "/playerData/playerEntity/skills/Archery"),
                ("Critical Strike", "/playerData/playerEntity/skills/CriticalStrike"),
            ],
        },
        Section {
            title: "Resistances",
            rows: &[
                ("Fire", "/playerData/playerEntity/resistances/Fire"),
                ("Frost", "/playerData/playerEntity/resistances/Frost"),
                ("Disease or poison", "/playerData/playerEntity/resistances/DiseaseOrPoison"),
                ("Shock", "/playerData/playerEntity/resistances/Shock"),
                ("Magic", "/playerData/playerEntity/resistances/Magic"),
            ],
        },
        Section {
            title: "Reputation",
            rows: &[
                ("Commoners", "/playerData/playerEntity/reputationCommoners"),
                ("Merchants", "/playerData/playerEntity/reputationMerchants"),
                ("Nobility", "/playerData/playerEntity/reputationNobility"),
                ("Scholars", "/playerData/playerEntity/reputationScholars"),
                ("Underworld", "/playerData/playerEntity/reputationUnderworld"),
            ],
        },
    ],
    lists: &[],
    tables: &[Table {
        title: "Bank accounts (by region number)",
        path: "/bankAccounts",
        name: &["/regionIndex"],
        only: &[],
        cols: &[("Gold in bank", "/accountGold"), ("Loan", "/loanTotal")],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Devil May Cry 1

pub(super) const DMC1: Spec = Spec {
    name: "Devil May Cry HD Collection (Devil May Cry 1)",
    tab: "Slots",
    accent: (200, 40, 50),
    kind: Some(crate::fmt::dmc1::KIND),
    markers: &[],
    subtitle: "dmc1.sav from Steam\\userdata\\<account>\\631510\\remote: orbs and play time of each used slot.",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[Table {
        title: "Slots",
        path: "",
        name: &[],
        only: &["Slot 1", "Slot 2", "Slot 3", "Slot 4", "Slot 5", "Slot 6", "Slot 7", "Slot 8", "Slot 9", "Slot 10"],
        cols: &[("Red orbs", "/Red orbs"), ("Yellow orbs", "/Yellow orbs"), ("Blue orbs", "/Blue orbs"), ("Play time (frames)", "/Play time (frames, 60 per second)")],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Mewgenics

pub(super) const MEWGENICS: Spec = Spec {
    name: "Mewgenics",
    tab: "House",
    accent: (225, 150, 90),
    kind: Some("SQLite database"),
    markers: &["/properties/=house_gold/data", "/cats"],
    subtitle: "steamcampaign01.sav from %APPDATA%\\Glaiel Games\\Mewgenics\\<Steam id>\\saves (a SQLite database). The cats' own data is kept as it is.",
    tiles: &[("House gold", "/properties/=house_gold/data"), ("House food", "/properties/=house_food/data"), ("Day", "/properties/=current_day/data")],
    sections: &[Section {
        title: "House and adventure",
        rows: &[
            ("House gold", "/properties/=house_gold/data"), ("House food", "/properties/=house_food/data"), ("Current day", "/properties/=current_day/data"),
            ("Adventure coins", "/properties/=adventure_coins/data"), ("Adventure food", "/properties/=adventure_food/data"),
            ("Storage upgrades", "/properties/=house_storage_upgrades/data"), ("Blank collars", "/properties/=blank_collars/data"),
            ("Completion (%)", "/properties/=save_file_percent/data"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Deltatraveler

pub(super) const DELTATRAVELER: Spec = Spec {
    name: "Deltatraveler",
    tab: "Party",
    accent: (90, 160, 230),
    kind: Some(".NET BinaryFormatter (SAVEFile)"),
    markers: &["/gold", "/exp", "/susieActive"],
    subtitle: "A SAVEn.sav (a .NET BinaryFormatter file; it is unpacked and written back for you). Name, gold, experience, play time, party members, and the item, weapon and armor ids. Layout from BenjaminUrquhart's DeltatravelerSaveEditor.",
    tiles: &[("Gold", "/gold"), ("EXP", "/exp")],
    sections: &[
        Section {
            title: "Save",
            rows: &[
                ("Name", "/name"),
                ("Gold", "/gold"),
                ("EXP", "/exp"),
                ("Play time", "/playTime"),
                ("Zone", "/zone"),
                ("Deaths", "/deaths"),
                ("Susie in party", "/susieActive"),
                ("Noelle in party", "/noelleActive"),
            ],
        },
        Section {
            title: "Items (ids)",
            rows: &[
                ("Item 1", "/items/0"),
                ("Item 2", "/items/1"),
                ("Item 3", "/items/2"),
                ("Item 4", "/items/3"),
                ("Item 5", "/items/4"),
                ("Item 6", "/items/5"),
                ("Item 7", "/items/6"),
                ("Item 8", "/items/7"),
            ],
        },
        Section {
            title: "Weapons and armor (ids per party member)",
            rows: &[("Weapon", "/weapon/0"), ("Weapon", "/weapon/1"), ("Weapon", "/weapon/2"), ("Armor", "/armor/0"), ("Armor", "/armor/1"), ("Armor", "/armor/2")],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ The Elder Scrolls III / IV

pub(super) const MORROWIND: Spec = Spec {
    name: "The Elder Scrolls III: Morrowind",
    tab: "Character",
    accent: (170, 140, 90),
    kind: Some(crate::fmt::morrowind::KIND),
    markers: &["/Attributes/Strength"],
    subtitle: "A Morrowind .ess save: level, gold, the eight attributes, all 27 skills, health, fatigue and magicka, faction ranks, carried items and spells. Items and spells can be added.",
    tiles: &[("Level", "/Character/Level"), ("Gold", "/Character/Gold")],
    sections: &[
        Section { title: "Character", rows: &[("Level", "/Character/Level"), ("Progress to next level", "/Character/Progress to next level"), ("Gold", "/Character/Gold")] },
        Section {
            title: "Vitals (now and full)",
            rows: &[
                ("Health", "/Vitals/Health"),
                ("Full health", "/Vitals/Full health"),
                ("Fatigue", "/Vitals/Fatigue"),
                ("Full fatigue", "/Vitals/Full fatigue"),
                ("Magicka", "/Vitals/Magicka"),
                ("Full magicka", "/Vitals/Full magicka"),
            ],
        },
        Section {
            title: "Attributes",
            rows: &[
                ("Strength", "/Attributes/Strength"),
                ("Intelligence", "/Attributes/Intelligence"),
                ("Willpower", "/Attributes/Willpower"),
                ("Agility", "/Attributes/Agility"),
                ("Speed", "/Attributes/Speed"),
                ("Endurance", "/Attributes/Endurance"),
                ("Personality", "/Attributes/Personality"),
                ("Luck", "/Attributes/Luck"),
            ],
        },
        Section {
            title: "Skills",
            rows: &[
                ("Block", "/Skills/Block"),
                ("Armorer", "/Skills/Armorer"),
                ("Medium armor", "/Skills/Medium armor"),
                ("Heavy armor", "/Skills/Heavy armor"),
                ("Blunt weapon", "/Skills/Blunt weapon"),
                ("Long blade", "/Skills/Long blade"),
                ("Axe", "/Skills/Axe"),
                ("Spear", "/Skills/Spear"),
                ("Athletics", "/Skills/Athletics"),
                ("Enchant", "/Skills/Enchant"),
                ("Destruction", "/Skills/Destruction"),
                ("Alteration", "/Skills/Alteration"),
                ("Illusion", "/Skills/Illusion"),
                ("Conjuration", "/Skills/Conjuration"),
                ("Mysticism", "/Skills/Mysticism"),
                ("Restoration", "/Skills/Restoration"),
                ("Alchemy", "/Skills/Alchemy"),
                ("Unarmored", "/Skills/Unarmored"),
                ("Security", "/Skills/Security"),
                ("Sneak", "/Skills/Sneak"),
                ("Acrobatics", "/Skills/Acrobatics"),
                ("Light armor", "/Skills/Light armor"),
                ("Short blade", "/Skills/Short blade"),
                ("Marksman", "/Skills/Marksman"),
                ("Mercantile", "/Skills/Mercantile"),
                ("Speechcraft", "/Skills/Speechcraft"),
                ("Hand-to-hand", "/Skills/Hand-to-hand"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const OBLIVION: Spec = Spec {
    name: "The Elder Scrolls IV: Oblivion",
    tab: "Character",
    accent: (120, 150, 80),
    kind: Some(crate::fmt::oblivion::KIND),
    markers: &["/Attributes/Strength"],
    subtitle: "An Oblivion .ess save: level, gold, the eight attributes, all 21 skills, base health, carried items and spells. Items and spells can be added.",
    tiles: &[("Level", "/Character/Level"), ("Gold", "/Character/Gold")],
    sections: &[
        Section { title: "Character", rows: &[("Level", "/Character/Level"), ("Gold", "/Character/Gold"), ("Base health", "/Character/Base health")] },
        Section {
            title: "Attributes",
            rows: &[
                ("Strength", "/Attributes/Strength"),
                ("Intelligence", "/Attributes/Intelligence"),
                ("Willpower", "/Attributes/Willpower"),
                ("Agility", "/Attributes/Agility"),
                ("Speed", "/Attributes/Speed"),
                ("Endurance", "/Attributes/Endurance"),
                ("Personality", "/Attributes/Personality"),
                ("Luck", "/Attributes/Luck"),
            ],
        },
        Section {
            title: "Skills",
            rows: &[
                ("Armorer", "/Skills/Armorer"),
                ("Athletics", "/Skills/Athletics"),
                ("Blade", "/Skills/Blade"),
                ("Block", "/Skills/Block"),
                ("Blunt", "/Skills/Blunt"),
                ("Hand to Hand", "/Skills/Hand to Hand"),
                ("Heavy Armor", "/Skills/Heavy Armor"),
                ("Alchemy", "/Skills/Alchemy"),
                ("Alteration", "/Skills/Alteration"),
                ("Conjuration", "/Skills/Conjuration"),
                ("Destruction", "/Skills/Destruction"),
                ("Illusion", "/Skills/Illusion"),
                ("Mysticism", "/Skills/Mysticism"),
                ("Restoration", "/Skills/Restoration"),
                ("Acrobatics", "/Skills/Acrobatics"),
                ("Light Armor", "/Skills/Light Armor"),
                ("Marksman", "/Skills/Marksman"),
                ("Mercantile", "/Skills/Mercantile"),
                ("Security", "/Skills/Security"),
                ("Sneak", "/Skills/Sneak"),
                ("Speechcraft", "/Skills/Speechcraft"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const OBLIVION_REMASTERED: Spec = Spec {
    name: "The Elder Scrolls IV: Oblivion Remastered",
    tab: "Character",
    accent: (150, 130, 70),
    kind: Some(crate::fmt::oblivion::KIND_REMASTERED),
    markers: &["/Attributes/Strength"],
    subtitle: tx("An Oblivion Remastered .sav save: level, gold, the eight attributes, all 21 skills, base health and the carried items of the classic save inside it."),
    tiles: OBLIVION.tiles,
    sections: OBLIVION.sections,
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ West of Loathing

pub(super) const WOL: Spec = Spec {
    name: "West of Loathing",
    tab: "Cowpoke",
    accent: (196, 150, 70),
    kind: None,
    markers: &["/PLAYER/flags/meat", "/PLAYER/skills", "/WAA_ID"],
    subtitle: tx("save-<name>-<number>.json. Meat is the money; muscle, mysticality, moxie and every skill and perk are in the skills list below (skills are levels, perks are 1 or 0). The game stores most numbers as text, so type digits only."),
    tiles: &[(tx("Meat"), "/PLAYER/flags/meat"), (tx("Level"), "/PLAYER/flags/level"), (tx("XP"), "/PLAYER/flags/xp")],
    sections: &[
        Section {
            title: tx("The cowpoke"),
            rows: &[
                (tx("First name"), "/PLAYER/flags/firstname"), (tx("Last name"), "/PLAYER/flags/lastname"), (tx("Meat"), "/PLAYER/flags/meat"),
                (tx("Level"), "/PLAYER/flags/level"), (tx("XP"), "/PLAYER/flags/xp"), (tx("Total XP"), "/PLAYER/flags/totalxp"),
                ("Muscle XP", "/PLAYER/flags/musxp"), ("Mysticality XP", "/PLAYER/flags/mysxp"), ("Moxie XP", "/PLAYER/flags/moxxp"),
                ("Class (1 cow puncher, 2 beanslinger, 3 snake oiler)", "/PLAYER/flags/class"), (tx("Day"), "/PLAYER/flags/day"),
                (tx("Seconds played"), "/PLAYER/flags/secondsplayed"),
            ],
        },
        Section {
            title: tx("Resistances"),
            rows: &[
                ("Hot", "/PLAYER/flags/hotresist"), ("Cold", "/PLAYER/flags/coldresist"), ("Spooky", "/PLAYER/flags/spookyresist"),
                ("Stench", "/PLAYER/flags/stenchresist"), ("Sleaze", "/PLAYER/flags/sleazeresist"),
            ],
        },
    ],
    lists: &[List { title: tx("Stats, skills and perks"), path: "/PLAYER/skills", shape: Shape::Map, names: &[], max: None }],
    tables: &[Table { title: tx("Inventory"), path: "/PLAYER/items", name: &["/name"], cols: &[(tx("Quantity"), "/qty")], only: &[], names: &[] }],
};

// ------------------------------------------------------------------ Shape of Dreams

pub(super) const SOD_PROFILE: Spec = Spec {
    name: "Shape of Dreams",
    tab: "Traveler",
    accent: (150, 120, 220),
    kind: None,
    markers: &["/root/stardust", "/root/spentStardust", "/root/preferredHero"],
    subtitle: tx("r_profile<id>.json in the QuickSave folder. Stardust is the meta currency; the unlocked items live in r_items.json, which the game encrypts (not opened). Mastery and records are in the r_stats file."),
    tiles: &[(tx("Stardust"), "/root/stardust"), (tx("Spent stardust"), "/root/spentStardust"), (tx("Reveries done"), "/root/completedReveries")],
    sections: &[
        Section {
            title: tx("Profile"),
            rows: &[
                (tx("Name"), "/root/name"), (tx("Stardust"), "/root/stardust"), (tx("Spent stardust"), "/root/spentStardust"),
                (tx("Reveries completed"), "/root/completedReveries"), (tx("Play time (minutes)"), "/root/totalPlayTimeMinutes"),
            ],
        },
        Section {
            title: tx("Preferences"),
            rows: &[
                ("Difficulty (diffNormal, …)", "/root/preferredDifficulty"), (tx("Traveler"), "/root/preferredHero"),
                (tx("Lobby name"), "/root/preferredLobbyName"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const SOD_STATS: Spec = Spec {
    name: "Shape of Dreams (statistics)",
    tab: "Mastery",
    accent: (150, 120, 220),
    kind: None,
    markers: &["/root/total/masteryLevel", "/root/heroes"],
    subtitle: tx("r_stats<id>.json in the QuickSave folder: mastery and the record of every traveler."),
    tiles: &[(tx("Mastery level"), "/root/total/masteryLevel"), (tx("Mastery points"), "/root/total/currentMasteryPoints"), (tx("Wins"), "/root/total/wins")],
    sections: &[Section {
        title: tx("All travelers"),
        rows: &[
            (tx("Mastery level"), "/root/total/masteryLevel"), (tx("Mastery points to spend"), "/root/total/currentMasteryPoints"),
            (tx("Total mastery points"), "/root/total/totalMasteryPoints"), (tx("Wins"), "/root/total/wins"), (tx("Losses"), "/root/total/loses"),
            (tx("Runs played"), "/root/total/playCount"), (tx("Level ups"), "/root/total/levelUps"), (tx("Kills"), "/root/total/kills"),
            (tx("Deaths"), "/root/total/deaths"), (tx("Gold earned"), "/root/total/earnedGold"), ("Dream dust earned", "/root/total/earnedDreamDust"),
        ],
    }],
    lists: &[],
    tables: &[Table {
        title: tx("Travelers"),
        path: "/root/heroes",
        name: &[],
        cols: &[
            (tx("Mastery level"), "/masteryLevel"), (tx("Mastery points"), "/currentMasteryPoints"), (tx("Total mastery points"), "/totalMasteryPoints"),
            (tx("Wins"), "/wins"), (tx("Losses"), "/loses"), (tx("Runs"), "/playCount"), (tx("Kills"), "/kills"),
        ],
        only: &[],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Travellers Rest

pub(super) const TRAVELLERS_REST: Spec = Spec {
    name: "Travellers Rest",
    tab: "Tavern",
    accent: (214, 150, 60),
    kind: Some(".NET BinaryFormatter (SaveData)"),
    markers: &["/money", "/ingredients", "/itemsInInventory"],
    subtitle: tx("SaveFile-<day>-<month>-<year>-<time>.save. Money is counted in copper (100 copper = 1 silver, 100 silver = 1 gold). Items are shown by their game id."),
    tiles: &[(tx("Money (copper)"), "/money")],
    sections: &[Section {
        title: tx("Tavern"),
        rows: &[
            (tx("Money (copper)"), "/money"), ("Crafting room upgrades", "/craftingRoomUpgradeNumber"), (tx("Tavern floor upgrades"), "/tavernFloorUpgradeNumber"),
            (tx("Cellar upgrades"), "/cellarUpgradeNumber"), ("Halloween candles", "/halloweenCandlesNum"),
        ],
    }],
    lists: &[
        List { title: tx("Inventory"), path: "/itemsInInventory", shape: Shape::Array { id_key: "/itemInstanceSave/itemID", qty_keys: &["stack"], empty: &[] }, names: &[], max: None },
        List { title: tx("Action bar"), path: "/itemsInActionBar", shape: Shape::Array { id_key: "/itemInstanceSave/itemID", qty_keys: &["stack"], empty: &[] }, names: &[], max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ Youtubers Life

pub(super) const YOUTUBERS_LIFE: Spec = Spec {
    name: "Youtubers Life",
    tab: "Youtuber",
    accent: (230, 60, 60),
    kind: Some("SQLite database"),
    markers: &["/savegame/0/money", "/youtuber/0/gaming_exp", "/channel/0/subscribers"],
    subtitle: tx("<name>_<date>.yls in the Saves folder (a SQLite database, written back as one). The first row of each table is yours; the other youtuber and channel rows are the game's rivals and friends."),
    tiles: &[(tx("Money"), "/savegame/0/money"), (tx("Subscribers"), "/channel/0/subscribers"), (tx("Views"), "/channel/0/views")],
    sections: &[
        Section {
            title: tx("Savegame"),
            rows: &[
                (tx("Money"), "/savegame/0/money"), (tx("House"), "/savegame/0/house"), (tx("Work hours"), "/savegame/0/work_hours"),
                (tx("Study hours"), "/savegame/0/study_hours"), (tx("Current date (days)"), "/savegame/0/current_date"),
            ],
        },
        Section {
            title: tx("Your channel"),
            rows: &[
                (tx("Name"), "/channel/0/name"),
                (tx("Subscribers"), "/channel/0/subscribers"),
                (tx("Views"), "/channel/0/views"),
                (tx("Status"), "/channel/0/status"),
                (tx("Videos"), "/channel/0/num_videos"),
            ],
        },
    ],
    lists: &[],
    tables: &[Table {
        title: tx("Youtubers"),
        path: "/youtuber",
        name: &["/name"],
        cols: &[
            (tx("Energy"), "/energy"), (tx("Hunger"), "/hunger"), (tx("Social life"), "/social_life"), (tx("Motivation"), "/motivation"),
            (tx("Scripting"), "/scripting"), ("Acting", "/acting"), (tx("Sound"), "/sound"), (tx("Editing"), "/editing"), (tx("Effects"), "/effects"),
            (tx("Gaming level"), "/gaming"), (tx("Cooking level"), "/cooking"), (tx("Life level"), "/life"), (tx("Music level"), "/music"), (tx("Fashion level"), "/fashion"),
            (tx("Gaming EXP"), "/gaming_exp"), (tx("Main level"), "/main_level"), (tx("Main EXP"), "/main_exp"), (tx("Perk points"), "/perk"),
        ],
        only: &[],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Luck be a Landlord

pub(super) const LUCK_LANDLORD: Spec = Spec {
    name: "Luck be a Landlord",
    tab: "Run",
    accent: (240, 190, 60),
    kind: None,
    markers: &["/~1root~1Main~1Coins/coins", "/~1root~1Main~1Pop-up Sprite~1Pop-up/removal_tokens"],
    subtitle: tx("LBAL.save (the run in progress). The save is one JSON object per line; each node of the run is shown under its path. Symbols and items are lists of names in the Tree."),
    tiles: &[
        (tx("Coins"), "/~1root~1Main~1Coins/coins"),
        (tx("Removal tokens"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/removal_tokens"),
        (tx("Reroll tokens"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/reroll_tokens"),
    ],
    sections: &[
        Section {
            title: tx("The run"),
            rows: &[
                (tx("Coins"), "/~1root~1Main~1Coins/coins"), (tx("Removal tokens"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/removal_tokens"),
                (tx("Reroll tokens"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/reroll_tokens"), (tx("Spins"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/spins"),
                (tx("Symbols to choose from"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/symbols_to_choose_from"),
                (tx("Current floor"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/current_floor"),
            ],
        },
        Section {
            title: tx("Rent and progress"),
            rows: &[
                (tx("Rent due (coins)"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/rent_values/0"), (tx("Spins until rent"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/rent_values/1"),
                (tx("Rent payments made"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/times_rent_paid"), (tx("Rent payments to make"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/times_to_pay_rent"),
                (tx("Highest unlocked floor"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/highest_unlocked_floor"), (tx("Total runs"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/total_runs"),
                (tx("Endless mode"), "/~1root~1Main~1Pop-up Sprite~1Pop-up/endless_mode"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Touhou Luna Nights

pub(super) const LUNA_NIGHTS: Spec = Spec {
    name: "Touhou Luna Nights",
    tab: "Sakuya",
    accent: (110, 130, 230),
    kind: None,
    markers: &["/118", "/117", "/102", "/134"],
    subtitle: tx("gameN.sav is a list of 1,000 values, one per line (stored as base64 text); the screen names the lines worked out by the Luna Nights save editor. Abilities and keys are owned when the value equals their line number (80 to 84, 90 to 94) and 0 when not."),
    tiles: &[(tx("Gold"), "/118"), (tx("Level"), "/117"), (tx("HP upgrades"), "/104")],
    sections: &[
        Section {
            title: "Sakuya",
            rows: &[
                (tx("Gold"), "/118"), (tx("Level (upgrade number)"), "/117"), (tx("Experience"), "/106"), (tx("HP upgrades"), "/104"), (tx("MP upgrades"), "/105"),
                (tx("Knife upgrades"), "/108"), (tx("Clock upgrades"), "/109"), (tx("Stage"), "/102"), (tx("Save time"), "/107"),
            ],
        },
        Section {
            title: tx("Gems"),
            rows: &[
                ("Amethyst", "/110"), ("Turquoise", "/111"), ("Topaz", "/112"), ("Ruby", "/113"), ("Sapphire", "/114"), ("Emerald", "/115"), ("Diamond", "/116"),
            ],
        },
        Section {
            title: tx("Abilities and keys"),
            rows: &[
                ("Slide (80)", "/80"), ("Double jump (81)", "/81"), ("Wall grip (82)", "/82"), ("Screw (83)", "/83"), ("Dash (84)", "/84"),
                ("Red key (90)", "/90"), ("Yellow key (91)", "/91"), ("Green key (92)", "/92"), ("Blue key (93)", "/93"), ("Purple key (94)", "/94"), ("Ice magatama (95)", "/95"),
            ],
        },
        Section {
            title: tx("Shop and trash cans"),
            rows: &[(tx("Clock upgrades bought"), "/134"), (tx("Knife upgrades bought"), "/135"), (tx("Trash cans opened"), "/120")],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ EVERSPACE

pub(super) const EVERSPACE1: Spec = Spec {
    name: "EVERSPACE",
    tab: "Pilot",
    accent: (70, 170, 230),
    kind: Some("Unreal Engine save (CurrentPlayerData)"),
    markers: &["/DNAFragments", "/NumRuns", "/Perks/0/Level"],
    subtitle: tx("CurrentPlayerSave.sav: the pilot's permanent progress. DNA fragments buy perks in the Lab; every perk shows its level and whether it is still locked. Credits, resources and the ship of a run are in the run's own save files."),
    tiles: &[(tx("DNA fragments"), "/DNAFragments"), (tx("Runs"), "/NumRuns"), (tx("Wins"), "/NumWins")],
    sections: &[
        Section {
            title: tx("Pilot"),
            rows: &[
                (tx("Pilot name"), "/PlayerName"), (tx("DNA fragments"), "/DNAFragments"), (tx("Flashback progression"), "/FlashbackProgression"),
                ("Difficulty (EDifficulty::Easy, …)", "/LastDifficulty"), (tx("Highest sector"), "/MaxSector"),
            ],
        },
        Section {
            title: tx("Records"),
            rows: &[
                (tx("Runs"), "/NumRuns"), (tx("Wins"), "/NumWins"), (tx("Lifetime kills"), "/LifeTimeKills"), (tx("Most kills in a run"), "/MaxKills"),
                (tx("Most credits held"), "/MaxCredits"), (tx("Credits picked up"), "/TotalCreditsPickedUp"), (tx("Play time (seconds)"), "/TotalPlayTime"),
            ],
        },
    ],
    lists: &[],
    tables: &[Table {
        title: tx("Perks"),
        path: "/Perks",
        name: &["/Name"],
        cols: &[(tx("Locked"), "/IsLocked"), (tx("Level"), "/Level"), (tx("Sub-level"), "/SubLevel")],
        only: &[],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Streets of Rogue

pub(super) const STREETS_OF_ROGUE: Spec = Spec {
    name: "Streets of Rogue",
    tab: "Unlocks",
    accent: (230, 150, 40),
    kind: Some(".NET BinaryFormatter (UnlockSaveData)"),
    markers: &["/nuggets", "/totalWins", "/unlocks/0/unlockName"],
    subtitle: tx("GameUnlocks.dat in Documents\\Streets of Rogue\\CloudData. Nuggets buy unlocks; every agent, item, trait and floor is listed with whether it is unlocked and what it costs. Close the game first."),
    tiles: &[(tx("Nuggets"), "/nuggets"), (tx("Wins"), "/totalWins"), (tx("Games played"), "/totalGamesPlayed")],
    sections: &[Section {
        title: tx("Progress"),
        rows: &[
            (tx("Nuggets"), "/nuggets"), (tx("Wins"), "/totalWins"), (tx("Deaths"), "/totalDeaths"), (tx("Games played"), "/totalGamesPlayed"),
            (tx("Tutorial finished"), "/finishedTutorial"), (tx("Game version"), "/currentVersion"),
        ],
    }],
    lists: &[],
    tables: &[Table {
        title: tx("Unlocks"),
        path: "/unlocks",
        name: &["/unlockName"],
        cols: &[
            (tx("Type"), "/unlockType"), (tx("Unlocked"), "/unlocked"), (tx("Available now"), "/nowAvailable"), (tx("Cost"), "/cost"), (tx("Cost 2"), "/cost2"), (tx("Cost 3"), "/cost3"), (tx("Progress"), "/progressCount"),
        ],
        only: &[],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Pizza Tower
pub(super) const PIZZA_TOWER: Spec = Spec {
    name: "Pizza Tower",
    tab: "Tower",
    accent: (214, 92, 54),
    kind: Some("INI / config"),
    markers: &["/Game/percent", "/Highscore", "/Ranks"],
    subtitle: "saveData.ini (the file is a GameMaker ini; values are written as text like 1.000000). Scores are points, ranks are the letters d, c, b, a, s and p, treasure is 1 when found and secrets found are 0 to 3.",
    tiles: &[("Completion %", "/Game/percent"), ("Enemies killed", "/Game/enemies"), ("Minutes played", "/Game/minutes")],
    sections: &[
        Section {
            title: "Game",
            rows: &[
                ("Completion %", "/Game/percent"),
                ("Enemies killed", "/Game/enemies"),
                ("Damage taken", "/Game/damage"),
                ("Minutes played", "/Game/minutes"),
                ("Seconds played", "/Game/seconds"),
                ("Final rank", "/Game/finalrank"),
            ],
        },
        Section {
            title: "Level scores",
            rows: &[
                ("Entrance", "/Highscore/entrance"),
                ("Medieval", "/Highscore/medieval"),
                ("Ruin", "/Highscore/ruin"),
                ("Dungeon", "/Highscore/dungeon"),
                ("Graveyard", "/Highscore/graveyard"),
                ("Farm", "/Highscore/farm"),
                ("Saloon", "/Highscore/saloon"),
                ("Pineapple Beach", "/Highscore/plage"),
                ("Forest", "/Highscore/forest"),
                ("Space", "/Highscore/space"),
                ("Golf", "/Highscore/minigolf"),
                ("Street", "/Highscore/street"),
                ("Sewer", "/Highscore/sewer"),
                ("Industrial", "/Highscore/industrial"),
                ("Freezer", "/Highscore/freezer"),
                ("Chateau", "/Highscore/chateau"),
                ("Kid's Party", "/Highscore/kidsparty"),
                ("War", "/Highscore/war"),
                ("Badland", "/Highscore/badland"),
                ("Exit", "/Highscore/exit"),
                ("Secret World", "/Highscore/secretworld"),
                ("Pepperman", "/Highscore/b_pepperman"),
                ("The Vigilante", "/Highscore/b_vigilante"),
                ("The Noise", "/Highscore/b_noise"),
                ("Fake Peppino", "/Highscore/b_fakepep"),
            ],
        },
        Section {
            title: "Level ranks",
            rows: &[
                ("Entrance", "/Ranks/entrance"),
                ("Medieval", "/Ranks/medieval"),
                ("Ruin", "/Ranks/ruin"),
                ("Dungeon", "/Ranks/dungeon"),
                ("Graveyard", "/Ranks/graveyard"),
                ("Farm", "/Ranks/farm"),
                ("Saloon", "/Ranks/saloon"),
                ("Pineapple Beach", "/Ranks/plage"),
                ("Forest", "/Ranks/forest"),
                ("Space", "/Ranks/space"),
                ("Golf", "/Ranks/minigolf"),
                ("Street", "/Ranks/street"),
                ("Sewer", "/Ranks/sewer"),
                ("Industrial", "/Ranks/industrial"),
                ("Freezer", "/Ranks/freezer"),
                ("Chateau", "/Ranks/chateau"),
                ("Kid's Party", "/Ranks/kidsparty"),
                ("War", "/Ranks/war"),
                ("Badland", "/Ranks/badland"),
                ("Exit", "/Ranks/exit"),
                ("Secret World", "/Ranks/secretworld"),
                ("Pepperman", "/Ranks/b_pepperman"),
                ("The Vigilante", "/Ranks/b_vigilante"),
                ("The Noise", "/Ranks/b_noise"),
                ("Fake Peppino", "/Ranks/b_fakepep"),
            ],
        },
        Section {
            title: "Treasure found",
            rows: &[
                ("Entrance", "/Treasure/entrance"),
                ("Medieval", "/Treasure/medieval"),
                ("Ruin", "/Treasure/ruin"),
                ("Dungeon", "/Treasure/dungeon"),
                ("Graveyard", "/Treasure/graveyard"),
                ("Farm", "/Treasure/farm"),
                ("Saloon", "/Treasure/saloon"),
                ("Pineapple Beach", "/Treasure/plage"),
                ("Forest", "/Treasure/forest"),
                ("Space", "/Treasure/space"),
                ("Golf", "/Treasure/minigolf"),
                ("Street", "/Treasure/street"),
                ("Sewer", "/Treasure/sewer"),
                ("Industrial", "/Treasure/industrial"),
                ("Freezer", "/Treasure/freezer"),
                ("Chateau", "/Treasure/chateau"),
                ("Kid's Party", "/Treasure/kidsparty"),
                ("War", "/Treasure/war"),
                ("Badland", "/Treasure/badland"),
                ("Exit", "/Treasure/exit"),
                ("Secret World", "/Treasure/secretworld"),
            ],
        },
        Section {
            title: "Secrets found",
            rows: &[
                ("Entrance", "/Secret/entrance"),
                ("Medieval", "/Secret/medieval"),
                ("Ruin", "/Secret/ruin"),
                ("Dungeon", "/Secret/dungeon"),
                ("Graveyard", "/Secret/graveyard"),
                ("Farm", "/Secret/farm"),
                ("Saloon", "/Secret/saloon"),
                ("Pineapple Beach", "/Secret/plage"),
                ("Forest", "/Secret/forest"),
                ("Space", "/Secret/space"),
                ("Golf", "/Secret/minigolf"),
                ("Street", "/Secret/street"),
                ("Sewer", "/Secret/sewer"),
                ("Industrial", "/Secret/industrial"),
                ("Freezer", "/Secret/freezer"),
                ("Chateau", "/Secret/chateau"),
                ("Kid's Party", "/Secret/kidsparty"),
                ("War", "/Secret/war"),
                ("Badland", "/Secret/badland"),
                ("Exit", "/Secret/exit"),
                ("Secret World", "/Secret/secretworld"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Teardown
pub(super) const TEARDOWN: Spec = Spec {
    name: "Teardown",
    tab: "Crew",
    accent: (235, 160, 40),
    kind: Some("XML"),
    markers: &["/registry/savegame/cash/@value", "/registry/savegame/tool"],
    subtitle: "savegame.xml from Documents\\Teardown (inside the game's data folder). Cash, tool ammunition and tool upgrades, and each mission's score. Upgrades beyond what the shop sells can look odd in the game.",
    tiles: &[("Cash", "/registry/savegame/cash/@value"), ("Hub score", "/registry/savegame/hub/score/@value")],
    sections: &[
        Section {
            title: "Cash and progress",
            rows: &[
                ("Cash", "/registry/savegame/cash/@value"),
                ("Hub score", "/registry/savegame/hub/score/@value"),
            ],
        },
        Section {
            title: "Ammunition",
            rows: &[
                ("Blowtorch", "/registry/savegame/tool/blowtorch/ammo/@value"),
                ("Shotgun", "/registry/savegame/tool/shotgun/ammo/@value"),
                ("Plank", "/registry/savegame/tool/plank/ammo/@value"),
                ("Pipe bomb", "/registry/savegame/tool/pipebomb/ammo/@value"),
                ("Gun", "/registry/savegame/tool/gun/ammo/@value"),
                ("Bomb", "/registry/savegame/tool/bomb/ammo/@value"),
                ("Rocket", "/registry/savegame/tool/rocket/ammo/@value"),
            ],
        },
        Section {
            title: "Range, damage and size upgrades",
            rows: &[
                ("Shotgun range", "/registry/savegame/tool/shotgun/range/@value"),
                ("Shotgun damage", "/registry/savegame/tool/shotgun/damage/@value"),
                ("Gun range", "/registry/savegame/tool/gun/range/@value"),
                ("Gun damage", "/registry/savegame/tool/gun/damage/@value"),
                ("Pipe bomb damage", "/registry/savegame/tool/pipebomb/damage/@value"),
                ("Bomb damage", "/registry/savegame/tool/bomb/damage/@value"),
                ("Rocket damage", "/registry/savegame/tool/rocket/damage/@value"),
                ("Plank width", "/registry/savegame/tool/plank/width/@value"),
                ("Plank length", "/registry/savegame/tool/plank/length/@value"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Wolcen: Lords of Mayhem
pub(super) const WOLCEN: Spec = Spec {
    name: "Wolcen: Lords of Mayhem",
    tab: "Character",
    accent: (200, 40, 50),
    kind: None,
    markers: &["/Stats/Gold", "/Stats/Level", "/CharacterId"],
    subtitle: "A character file from Saved Games\\wolcen\\savegames\\characters (plain JSON). Gold, level, experience, the four attributes and the points to spend. Items, the skill bar and passive skills are in the Tree; the shared chest is its own file.",
    tiles: &[("Gold", "/Stats/Gold"), ("Level", "/Stats/Level"), ("Passive skill points", "/Stats/PassiveSkillPoints")],
    sections: &[
        Section {
            title: "Stats",
            rows: &[
                ("Level", "/Stats/Level"),
                ("Experience", "/Stats/CurrentXP"),
                ("Gold", "/Stats/Gold"),
                ("Primordial affinity", "/Stats/PrimordialAffinity"),
                ("Passive skill points", "/Stats/PassiveSkillPoints"),
                ("Attribute points to spend", "/Stats/RemainingStatsPoints"),
            ],
        },
        Section {
            title: "Attributes",
            rows: &[
                ("Strength", "/Stats/Strength"),
                ("Agility", "/Stats/Agility"),
                ("Constitution", "/Stats/Constitution"),
                ("Power", "/Stats/Power"),
            ],
        },
        Section {
            title: "Character",
            rows: &[
                ("Difficulty mode", "/DifficultyMode"),
                ("League", "/League"),
                ("Archetype", "/CharacterCustomization/Archetype"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Blasphemous
pub(super) const BLASPHEMOUS: Spec = Spec {
    name: "Blasphemous",
    tab: "Penitent One",
    accent: (150, 20, 30),
    kind: None,
    markers: &["/commonElements/ID_STATS/currentValues/Purge", "/commonElements/ID_PERSISTENT_MANAGER"],
    subtitle: "Tears of Atonement, current health and fervour, the upgrade levels of each stat and the flask count. Rosary beads, prayers, relics and sword hearts can be added or taken out. Bones and quest items are shown only, because owning them early can break the story.",
    tiles: &[
        ("Tears of Atonement", "/commonElements/ID_STATS/currentValues/Purge"),
        ("Health", "/commonElements/ID_STATS/currentValues/Life"),
        ("Fervour", "/commonElements/ID_STATS/currentValues/Fervour"),
    ],
    sections: &[
        Section {
            title: "Current values",
            rows: &[
                ("Tears of Atonement", "/commonElements/ID_STATS/currentValues/Purge"),
                ("Health", "/commonElements/ID_STATS/currentValues/Life"),
                ("Fervour", "/commonElements/ID_STATS/currentValues/Fervour"),
                ("Bile flasks", "/commonElements/ID_STATS/currentValues/Flask"),
                ("Attack speed", "/commonElements/ID_STATS/currentValues/AttackSpeed"),
            ],
        },
        Section {
            title: "Permanent upgrades",
            rows: &[
                ("Health", "/commonElements/ID_STATS/permanetBonus/Life"),
                ("Fervour", "/commonElements/ID_STATS/permanetBonus/Fervour"),
                ("Strength", "/commonElements/ID_STATS/permanetBonus/Strength"),
                ("Defence", "/commonElements/ID_STATS/permanetBonus/Defense"),
                ("Resistance", "/commonElements/ID_STATS/permanetBonus/Resistance"),
                ("Speed", "/commonElements/ID_STATS/permanetBonus/Speed"),
                ("Agility", "/commonElements/ID_STATS/permanetBonus/Agility"),
                ("Flask", "/commonElements/ID_STATS/permanetBonus/Flask"),
                ("Fervour strength", "/commonElements/ID_STATS/permanetBonus/FervourStrength"),
                ("Dash cooldown", "/commonElements/ID_STATS/permanetBonus/DashCooldown"),
            ],
        },
        Section {
            title: "Progress",
            rows: &[
                ("Tears collected (total)", "/commonElements/ID_PERSISTENT_MANAGER/Purge"),
                ("Play time (seconds)", "/commonElements/ID_PERSISTENT_MANAGER/Time"),
                ("Completion %", "/commonElements/ID_PERSISTENT_MANAGER/Percent"),
                ("New Game+ upgrades", "/commonElements/ID_PERSISTENT_MANAGER/NewGamePlusUpgrades"),
            ],
        },
    ],
    lists: &[
        List {
            title: "Rosary beads",
            path: "/commonElements/ID_INVENTORY/ownBeads",
            shape: Shape::Ids { free: &["RB01", "RB02", "RB03", "RB04", "RB05", "RB06", "RB07", "RB08", "RB09", "RB10", "RB11", "RB12", "RB13", "RB14", "RB15", "RB16", "RB28", "RB30", "RB31", "RB32", "RB33", "RB34", "RB35", "RB36", "RB37", "RB101", "RB102", "RB103", "RB104", "RB106", "RB107", "RB108", "RB201", "RB202", "RB204", "RB301"], keep: &["/commonElements/ID_INVENTORY/wearBeads"] },
            names: &[
                ("RB01", "Dove Skull"),
                ("RB02", "Ember of the Holy Cremation"),
                ("RB03", "Silver Grape"),
                ("RB04", "Uvula of Proclamation"),
                ("RB05", "Hollow Pearl"),
                ("RB06", "Knot of Hair"),
                ("RB07", "Painted Wood Bead"),
                ("RB08", "Piece of a Golden Mask"),
                ("RB09", "Moss Preserved in Glass"),
                ("RB10", "Frozen Olive"),
                ("RB11", "Quirce's Scorched Bead"),
                ("RB12", "Wicker Knot"),
                ("RB13", "Perpetva's Protection"),
                ("RB14", "Thorned Symbol"),
                ("RB15", "Piece of a Tombstone"),
                ("RB16", "Sphere of the Sacred Smoke"),
                ("RB20", "Little Toe made of Limestone"),
                ("RB21", "Big Toe made of Limestone"),
                ("RB22", "Fourth Toe made of Limestone"),
                ("RB28", "Pelican Effigy"),
                ("RB30", "Drop of Coagulated Ink"),
                ("RB31", "Amber Eye"),
                ("RB32", "Muted Bell"),
                ("RB33", "Consecrated Amethyst"),
                ("RB34", "Embers of a Broken Star"),
                ("RB35", "Scaly Coin"),
                ("RB36", "Seashell of the Inverted Spiral"),
                ("RB37", "Calcified Eye of Erudition"),
                ("RB41", "Weight of True Guilt"),
                ("RB101", "Reliquary of the Fervent Heart"),
                ("RB102", "Reliquary of the Suffering Heart"),
                ("RB103", "Reliquary of the Sorrowful Heart"),
                ("RB104", "Token of Appreciation"),
                ("RB105", "Cloistered Ruby"),
                ("RB106", "Bead of Gold Thread"),
                ("RB107", "Cloistered Sapphire"),
                ("RB108", "Fire Enclosed in Enamel"),
                ("RB201", "Light of the Lady of the Lamp"),
                ("RB202", "Scale of Burnished Alabaster"),
                ("RB203", "The Young Mason's Wheel"),
                ("RB204", "Crown of Gnawed Iron"),
                ("RB301", "Crimson Heart of a Miura"),
            ],
            max: None,
        },
        List {
            title: "Prayers",
            path: "/commonElements/ID_INVENTORY/ownPrayers",
            shape: Shape::Ids { free: &["PR01", "PR03", "PR04", "PR05", "PR07", "PR08", "PR09", "PR10", "PR11", "PR12", "PR14", "PR15", "PR16", "PR101", "PR201", "PR202", "PR203"], keep: &["/commonElements/ID_INVENTORY/wearPrayers"] },
            names: &[
                ("PR01", "Seguiriya to your Eyes like Stars"),
                ("PR03", "Debla of the Lights"),
                ("PR04", "Saeta Dolorosa"),
                ("PR05", "Campanillero to the Sons of the Aurora"),
                ("PR07", "Lorquiana"),
                ("PR08", "Zarabanda of the Safe Haven"),
                ("PR09", "Taranto to my Sister"),
                ("PR10", "Solea of Excommunication"),
                ("PR11", "Tiento to your Thorned Hairs"),
                ("PR12", "Cante Jondo of the Three Sisters"),
                ("PR14", "Verdiales of the Forsaken Hamlet"),
                ("PR15", "Romance to the Crimson Mist"),
                ("PR16", "Zambra to the Resplendent Crown"),
                ("PR101", "Aubade of the Nameless Guardian"),
                ("PR201", "Cantina of the Blue Rose"),
                ("PR202", "Mirabras of the Return to Port"),
                ("PR203", "Tirana of the Celestial Bastion"),
            ],
            max: None,
        },
        List {
            title: "Relics",
            path: "/commonElements/ID_INVENTORY/ownRellics",
            shape: Shape::Ids { free: &["RE01", "RE02", "RE03", "RE04", "RE05", "RE07", "RE10"], keep: &["/commonElements/ID_INVENTORY/wearRellics"] },
            names: &[
                ("RE01", "Blood Perpetuated in Sand"),
                ("RE02", "Incorrupt Hand of the Fraternal Master"),
                ("RE03", "Nail Uprooted from Dirt"),
                ("RE04", "Shroud of Dreamt Sins"),
                ("RE05", "Linen of Golden Thread"),
                ("RE07", "Silvered Lung of Dolphos"),
                ("RE10", "Three Gnarled Tongues"),
                ("RE401", "Boots of Pleading"),
                ("RE402", "Purified Hand of the Nun"),
            ],
            max: None,
        },
        List {
            title: "Sword hearts",
            path: "/commonElements/ID_INVENTORY/ownSwords",
            shape: Shape::Ids { free: &["HE01", "HE02", "HE03", "HE04", "HE05", "HE06", "HE07", "HE10", "HE11"], keep: &["/commonElements/ID_INVENTORY/wearSwords"] },
            names: &[
                ("HE01", "Smoking Heart of Incense"),
                ("HE02", "Heart of the Virtuous Pain"),
                ("HE03", "Heart of Saltpeter Blood"),
                ("HE04", "Heart of Oils"),
                ("HE05", "Heart of Cerulean Incense"),
                ("HE06", "Heart of the Holy Purge"),
                ("HE07", "Molten Heart of Boiling Blood"),
                ("HE10", "Heart of the Single Tone"),
                ("HE11", "Heart of the Unnamed Minstrel"),
                ("HE101", "Brilliant Heart of Dawn"),
                ("HE201", "Apodictic Heart of Mea Culpa"),
            ],
            max: None,
        },
        List {
            title: "Bones of the Ossuary",
            path: "/commonElements/ID_INVENTORY/ownCollectibleItems",
            shape: Shape::Ids { free: &[], keep: &[] },
            names: &[
                ("CO01", "Parietal bone of Lasser, the Inquisitor"),
                ("CO02", "Jaw of Ashgan, the Inquisitor"),
                ("CO03", "Cervical vertebra of Zicher, the Brewmaster"),
                ("CO04", "Clavicle of Dalhuisen, the Schoolchild"),
                ("CO05", "Sternum of Vitas, the Performer"),
                ("CO06", "Ribs of Sabnock, the Guardian"),
                ("CO07", "Vertebra of John, the Gambler"),
                ("CO08", "Scapula of Carlos, the Executioner"),
                ("CO09", "Humerus of McMittens, the Nurse"),
                ("CO10", "Ulna of Koke, the Troubadour"),
                ("CO11", "Radius of Helzer, the Poet"),
                ("CO12", "Frontal of Martinus, the Ropemaker"),
                ("CO13", "Metacarpus of Hodges, the Blacksmith"),
                ("CO14", "Phalanx of Arthur, the Sailor"),
                ("CO15", "Phalanx of Miriam, the Counsellor"),
                ("CO16", "Phalanx of Brannon, the Gravedigger"),
                ("CO17", "Coxal of June, the Prostitute"),
                ("CO18", "Sacrum of the Dark Warlock"),
                ("CO19", "Coccyx of Daniel, the Possessed"),
                ("CO20", "Femur of Karpow, the Bounty Hunter"),
                ("CO21", "Kneecap of Sebastien, the Puppeteer"),
                ("CO22", "Tibia of Alsahli, the Mystic"),
                ("CO23", "Fibula of Rysp, the Ranger"),
                ("CO24", "Temporal of Joel, the Thief"),
                ("CO25", "Metatarsus of Rikusyo, the Traveller"),
                ("CO26", "Phalanx of Zeth, the Prisoner"),
                ("CO27", "Phalanx of William, the Sceptic"),
                ("CO28", "Phalanx of Aralcarim, the Archivist"),
                ("CO29", "Occipital of Tequila, the Metalsmith"),
                ("CO30", "Maxilla of Tarradax, the Cleric"),
                ("CO31", "Nasal bone of Charles, the Artist"),
                ("CO32", "Hyoid bone of Senex, the Beggar"),
                ("CO33", "Vertebra of Lindquist, the Forger"),
                ("CO34", "Trapezium of Jeremiah, the Hangman"),
                ("CO35", "Trapezoid of Yeager, the Jeweller"),
                ("CO36", "Capitate of Barock, the Herald"),
                ("CO37", "Hamate of Vukelich, the Copyist"),
                ("CO38", "Pisiform of Hernandez, the Explorer"),
                ("CO39", "Triquetral of Luca, the Tailor"),
                ("CO40", "Lunate of Keiya, the Butcher"),
                ("CO41", "Scaphoid of Fierce, the Leper"),
                ("CO42", "Anklebone of Weston, the Pilgrim"),
                ("CO43", "Calcaneum of Persian, the Bandit"),
                ("CO44", "Navicular of Kahnnyhoo, the Murderer"),
            ],
            max: None,
        },
        List {
            title: "Quest items",
            path: "/commonElements/ID_INVENTORY/ownQuestItems",
            shape: Shape::Ids { free: &[], keep: &[] },
            names: &[
                ("QI01", "Cord of the True Burying"),
                ("QI02", "Mark of the First Refuge"),
                ("QI03", "Mark of the Second Refuge"),
                ("QI04", "Mark of the Third Refuge"),
                ("QI06", "Tentudia's Carnal Remains"),
                ("QI07", "Remains of Tentudia's Hair"),
                ("QI08", "Tentudia's Skeletal Remains"),
                ("QI10", "Melted Golden Coins"),
                ("QI11", "Torn Bridal Ribbon"),
                ("QI12", "Black Grieving Veil"),
                ("QI13", "Egg of Deformity"),
                ("QI14", "Hatched Egg of Deformity"),
                ("QI19", "Bouquet of Rosemary"),
                ("QI20", "Incense Garlic"),
                ("QI37", "Olive Seeds"),
                ("QI38", "Holy Wound of Attrition"),
                ("QI39", "Holy Wound of Contrition"),
                ("QI40", "Holy Wound of Compunction"),
                ("QI57", "Golden Thimble Filled with Burning Oil"),
                ("QI58", "Key to the Chamber of the Eldest Brother"),
                ("QI59", "Empty Golden Thimble"),
                ("QI60", "Deformed Mask of Orestes"),
                ("QI61", "Mirrored Mask of Dolphos"),
                ("QI62", "Embossed Mask of Crescente"),
                ("QI63", "Dried Clove"),
                ("QI64", "Sooty Garlic"),
                ("QI65", "Bouquet of Thyme"),
                ("QI66", "Linen Cloth"),
                ("QI67", "Severed Hand"),
                ("QI68", "Dried Flowers bathed in Tears"),
                ("QI69", "Key of the Secular"),
                ("QI70", "Key of the Scribe"),
                ("QI71", "Key of the Inquisitor"),
                ("QI72", "Key of the High Peaks"),
                ("QI75", "Chalice of Inverted Verses"),
                ("QI106", "Petrified Bell"),
                ("QI201", "Severed Right Eye of the Traitor"),
                ("QI202", "Broken Left Eye of the Traitor"),
                ("QI203", "Incomplete Scapular"),
                ("QI204", "Key Grown from Twisted Wood"),
                ("QI301", "Holy Wound of Abnegation"),
            ],
            max: None,
        },

    ],
    tables: &[],
};

// ------------------------------------------------------------------ Noita
pub(super) const NOITA: Spec = Spec {
    name: "Noita",
    tab: "Player",
    accent: (180, 60, 200),
    kind: Some("XML"),
    markers: &["/Entity/WalletComponent/@money", "/Entity/DamageModelComponent/@hp"],
    subtitle: "player.xml from the save00 folder (close the game first). Gold and health (the game shows health 25 times the stored value), each wand's statistics and the uses left of each spell. A wand's spells (by its slot among the carried items; slots holding flasks stay empty) can't be added or removed here, and its capacity must stay at least as large as its spell count. Perks are entities inside the file, in the Tree.",
    tiles: &[("Gold", "/Entity/WalletComponent/@money"), ("Health (stored)", "/Entity/DamageModelComponent/@hp"), ("Max health (stored)", "/Entity/DamageModelComponent/@max_hp")],
    sections: &[
        Section {
            title: "Wallet",
            rows: &[
                ("Gold", "/Entity/WalletComponent/@money"),
                ("Gold spent", "/Entity/WalletComponent/@money_spent"),
                ("Gold shown by the HUD", "/Entity/InventoryGuiComponent/@wallet_money_target"),
            ],
        },
        Section {
            title: "Health (shown value = stored x 25)",
            rows: &[
                ("Health", "/Entity/DamageModelComponent/@hp"),
                ("Max health", "/Entity/DamageModelComponent/@max_hp"),
                ("Max health cap", "/Entity/DamageModelComponent/@max_hp_cap"),
            ],
        },
    ],
    lists: &[],
    tables: &[
        Table {
            title: "Wands",
            path: "/Entity/Entity/2/Entity",
            name: &["/AbilityComponent/@ui_name"],
            cols: &[
                ("Mana max", "/AbilityComponent/@mana_max"),
                ("Mana", "/AbilityComponent/@mana"),
                ("Mana charge speed", "/AbilityComponent/@mana_charge_speed"),
                ("Capacity (spell slots)", "/AbilityComponent/gun_config/@deck_capacity"),
                ("Spells per cast", "/AbilityComponent/gun_config/@actions_per_round"),
                ("Recharge time (frames)", "/AbilityComponent/gun_config/@reload_time"),
                ("Cast delay (frames)", "/AbilityComponent/gunaction_config/@fire_rate_wait"),
                ("Spread (degrees)", "/AbilityComponent/gunaction_config/@spread_degrees"),
                ("Shuffle", "/AbilityComponent/gun_config/@shuffle_deck_when_empty"),
            ],
            // Flasks, powder pouches and runestones share the quick slots; they have no spell slots.
            only: &["!$*"],
            names: &[],
        },
        Table {
            title: "Slot 1 spells",
            path: "/Entity/Entity/2/Entity/0/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Slot 2 spells",
            path: "/Entity/Entity/2/Entity/1/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Slot 3 spells",
            path: "/Entity/Entity/2/Entity/2/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Slot 4 spells",
            path: "/Entity/Entity/2/Entity/3/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Slot 5 spells",
            path: "/Entity/Entity/2/Entity/4/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Slot 6 spells",
            path: "/Entity/Entity/2/Entity/5/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Slot 7 spells",
            path: "/Entity/Entity/2/Entity/6/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Slot 8 spells",
            path: "/Entity/Entity/2/Entity/7/Entity",
            name: &["/ItemActionComponent/@action_id"],
            cols: &[("Uses left (-1: unlimited)", "/ItemComponent/@uses_remaining")],
            only: &[],
            names: &[],
        },
    ],
};

// ------------------------------------------------------------------ Ys VIII

pub(super) const YS8: Spec = Spec {
    name: "Ys VIII: Lacrimosa of DANA",
    tab: "Party",
    accent: (80, 170, 200),
    kind: Some(crate::fmt::ys8::KIND),
    markers: &["/Party"],
    subtitle: "A PC save (savedata.dat in one of the data folders).",
    tiles: &[],
    sections: &[],
    lists: &[
        List {
            title: "Crafting materials",
            path: "/Items/Crafting materials",
            shape: Shape::Map,
            names: &[],
            max: Some(Max {
                ids: crate::fmt::ys8_items::MATERIAL_NAMES,
                cap: 999,
                caps: &[],
                estimate: false,
                label: "",
                about: "Raises every crafting material to 999, the most the game holds of each. Ones you don't have yet are added too.",
            }),
        },
        List { title: "Medicine and food", path: "/Items/Medicine and food", shape: Shape::Map, names: &[], max: None },
        List { title: "Cooking ingredients", path: "/Items/Cooking ingredients", shape: Shape::Map, names: &[], max: None },
        List { title: "Fish and bait", path: "/Items/Fish and bait", shape: Shape::Map, names: &[], max: None },
        List { title: "Armor and accessories", path: "/Items/Armor and accessories", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[
        Table {
            title: "Characters",
            path: "/Party",
            name: &[],
            cols: &[("Level", "/Level"), ("Experience", "/Experience"), ("Strength", "/Strength"), ("Defense", "/Defense")],
            only: &[],
            names: &[],
        },
        Table {
            title: "Equipment",
            path: "/Party",
            name: &[],
            cols: &[("Weapon", "/Weapon"), ("Body", "/Body"), ("Arms", "/Arms"), ("Accessory 1", "/Accessory 1"), ("Accessory 2", "/Accessory 2")],
            only: &[],
            names: &[],
        },
    ],
};
