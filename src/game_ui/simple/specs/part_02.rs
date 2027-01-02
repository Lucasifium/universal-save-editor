use super::super::{List, Max, Section, Shape, Spec, Table};
use crate::i18n::tx;

// ------------------------------------------------------------------ Dave the Diver

pub(super) const DAVE: Spec = Spec {
    name: "Dave the Diver",
    tab: "Dave",
    accent: (40, 150, 210),
    kind: None,
    markers: &["/PlayerInfo/m_Gold", "/Ingredients"],
    subtitle: tx("Gold, Bei, research points, ingredients, materials, staff, and skills."),
    place: tx("GameSave_NN_GD.sav."),
    note: "",
    tiles: &[("Gold", "/PlayerInfo/m_Gold"), ("Bei", "/PlayerInfo/m_Bei"), ("Chef flames", "/PlayerInfo/m_ChefFlame")],
    sections: &[Section {
        title: "Dave",
        rows: &[
            ("Gold", "/PlayerInfo/m_Gold"), ("Bei", "/PlayerInfo/m_Bei"), ("Chef flames", "/PlayerInfo/m_ChefFlame"),
            ("Research points", "/PlayerInfo/m_researchPoint"), ("Trust points", "/PlayerInfo/m_trustPoint"),
            ("Deepest dive (m)", "/PlayerInfo/m_BestReachDepth"), ("Dives", "/GameInfo/totalDivingCount"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ My Winter Car

// Before My Summer Car, whose values it has too.
pub(super) const MWC: Spec = Spec {
    name: "My Winter Car",
    tab: "Finland",
    accent: (120, 170, 210),
    kind: Some(crate::fmt::es2::KIND),
    markers: &["/PlayerMoney", "/PlayerMoneyBank", "/HomeElecUnpaidBills"],
    subtitle: tx("Money, bank account, hunger, thirst, fatigue, bills and fuel."),
    place: tx("Open savefile.txt in %USERPROFILE%\\AppData\\LocalLow\\Amistech\\My Winter Car."),
    note: tx("Money is in marks. For the needs, lower is better."),
    tiles: &[("Money (mk)", "/PlayerMoney"), ("Bank (mk)", "/PlayerMoneyBank"), ("Hunger", "/PlayerHunger"), ("Fatigue", "/PlayerFatigue")],
    sections: &[
        Section {
            title: "Player",
            rows: &[
                ("Money (mk)", "/PlayerMoney"), ("Bank (mk)", "/PlayerMoneyBank"), ("Hunger", "/PlayerHunger"), ("Thirst", "/PlayerThirst"), ("Fatigue", "/PlayerFatigue"),
                ("Stress", "/PlayerStress"), ("Urine", "/PlayerUrine"), ("Dirtiness", "/PlayerDirtiness"),
                (tx("Drunkenness"), "/PlayerDrunk"), (tx("Body weight"), "/PlayerWeight"), ("Cigarettes", "/PlayerCigarettes"),
            ],
        },
        Section {
            title: "Unpaid bills",
            rows: &[
                (tx("Unpaid fines"), "/PlayerFines"), ("Rent owed", "/RentDebt"), ("Home electricity", "/HomeElecUnpaidBills"), ("New home electricity", "/NewHomeElecUnpaidBills"),
                ("Phone 1", "/Phone1UnpaidBills"), ("Phone 2", "/Phone2UnpaidBills"),
            ],
        },
        Section {
            title: "Fuel",
            rows: &[("Sorbett", "/SorbettFuelLevel"), ("Bachglotz", "/BachglotzFuelLevel"), ("Gifu", "/GifuFuelLevel"), ("Tractor", "/TractorFuelLevel")],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ My Summer Car

pub(super) const MSC: Spec = Spec {
    name: "My Summer Car",
    tab: "Finland",
    accent: (214, 168, 46),
    kind: Some(crate::fmt::es2::KIND),
    markers: &["/PlayerMoney", "/PlayerHunger"],
    subtitle: tx("Money, needs and bills, the Satsuma's fluids, wear, tuning and bolts, the fuel of the other vehicles, and the keys."),
    place: tx("Open defaultES2File.txt."),
    note: tx("Money is in marks. For the needs, lower is better."),
    tiles: &[("Money (mk)", "/PlayerMoney"), ("Hunger", "/PlayerHunger"), ("Thirst", "/PlayerThirst"), ("Fatigue", "/PlayerFatigue")],
    sections: &[Section {
        title: "Player",
        rows: &[
            ("Money (mk)", "/PlayerMoney"), ("Hunger", "/PlayerHunger"), ("Thirst", "/PlayerThirst"), ("Fatigue", "/PlayerFatigue"),
            ("Stress", "/PlayerStress"), ("Urine", "/PlayerUrine"), ("Dirtiness", "/PlayerDirtiness"),
            (tx("Drunkenness"), "/PlayerDrunk"), (tx("Body weight"), "/PlayerWeight"), (tx("Unpaid fines"), "/PlayerFines"),
            (tx("Unpaid electricity bill"), "/ElectricityUnpaidBills"), (tx("Unpaid phone bill"), "/PhoneUnpaidBills"), (tx("Lottery jackpot"), "/LottoPot"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ ULTRAKILL

pub(super) const ULTRAKILL: Spec = Spec {
    name: "ULTRAKILL",
    tab: "V1",
    accent: (200, 30, 40),
    kind: Some(".NET BinaryFormatter (GameProgressMoneyAndGear)"),
    markers: &["/money", "/rev0"],
    subtitle: tx("Points and weapons."),
    place: tx("generalprogress.bepis in the save slot folder."),
    note: tx("Each weapon variant is 1 when owned and 0 when not; the level files (lvlNprogress.bepis) hold ranks and secrets."),
    tiles: &[("Points (P)", "/money")],
    sections: &[
        Section {
            title: "Revolver and shotgun",
            rows: &[
                ("Piercer", "/rev0"), ("Marksman", "/rev2"), ("Sharpshooter", "/rev1"), ("Slab revolvers", "/revalt"),
                ("Core Eject", "/sho0"), ("Pump Charge", "/sho1"), ("Sawed-On", "/sho2"),
            ],
        },
        Section {
            title: "Nailgun, railcannon, rockets, arms",
            rows: &[
                ("Attractor", "/nai0"), ("Overheat", "/nai1"), ("JumpStart", "/nai2"), ("Sawblade launchers", "/naialt"),
                ("Electric railcannon", "/rai0"), ("Screwdriver", "/rai1"), ("Malicious", "/rai2"),
                ("Freezeframe", "/rock0"), ("S.R.S. Cannon", "/rock1"), ("Firestarter", "/rock2"),
                ("Knuckleblaster", "/arm1"), ("Whiplash", "/arm2"),
            ],
        },
        Section {
            title: "Progress",
            rows: &[("Tutorial beaten", "/tutorialBeat"), ("Intro seen", "/introSeen"), ("Clash mode unlocked", "/clashModeUnlocked")],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Resident Evil 5

pub(super) const RE5: Spec = Spec {
    name: "Resident Evil 5",
    tab: "BSAA",
    accent: (190, 120, 40),
    kind: Some(crate::fmt::re5::KIND),
    markers: &["/Save/Money"],
    subtitle: tx("Money buys and upgrades weapons; exchange points buy the Bonus Features."),
    place: tx("savedata.bin of the Steam edition."),
    note: "",
    tiles: &[("Money", "/Save/Money"), ("Exchange points", "/Save/Exchange points")],
    sections: &[
        Section { title: "Saved game", rows: &[("Money", "/Save/Money"), ("Exchange points", "/Save/Exchange points"), ("Saved", "/Save/Saved")] },
        Section {
            title: "Costumes",
            rows: &[
                ("Chris: BSAA", "/Chris's costumes/BSAA"),
                ("Chris: Safari", "/Chris's costumes/Safari"),
                ("Chris: S.T.A.R.S.", "/Chris's costumes/S.T.A.R.S."),
                ("Chris: Warrior", "/Chris's costumes/Warrior"),
                ("Sheva: BSAA", "/Sheva's costumes/BSAA"),
                ("Sheva: Clubbin'", "/Sheva's costumes/Clubbin'"),
                ("Sheva: Tribal", "/Sheva's costumes/Tribal"),
                ("Sheva: Business", "/Sheva's costumes/Business"),
            ],
        },
        Section {
            title: "Screen filters",
            rows: &[("Default", "/Screen filters/Default"), ("Classic", "/Screen filters/Classic"), ("Retro", "/Screen filters/Retro"), ("Noise", "/Screen filters/Noise")],
        },
        Section {
            title: "Infinite ammo",
            rows: &[
                ("M92F", "/Infinite ammo/M92F"),
                ("H&K P8", "/Infinite ammo/H&K P8"),
                ("SIG P226", "/Infinite ammo/SIG P226"),
                ("M93R", "/Infinite ammo/M93R"),
                ("Ithaca M37", "/Infinite ammo/Ithaca M37"),
                ("M3", "/Infinite ammo/M3"),
                ("Jail Breaker", "/Infinite ammo/Jail Breaker"),
                ("Hydra", "/Infinite ammo/Hydra"),
                ("VZ61", "/Infinite ammo/VZ61"),
                ("AK-74", "/Infinite ammo/AK-74"),
                ("H&K MP5", "/Infinite ammo/H&K MP5"),
                ("SIG 556", "/Infinite ammo/SIG 556"),
                ("S75", "/Infinite ammo/S75"),
                ("Dragunov SVD", "/Infinite ammo/Dragunov SVD"),
                ("H&K PSG-1", "/Infinite ammo/H&K PSG-1"),
                ("S&W M29", "/Infinite ammo/S&W M29"),
                ("L. Hawk", "/Infinite ammo/L. Hawk"),
                ("S&W M500", "/Infinite ammo/S&W M500"),
                ("Rocket launcher", "/Infinite ammo/Rocket launcher"),
            ],
        },
        Section {
            title: "Library files",
            rows: &[
                ("History of Resident Evil", "/Library files/History of Resident Evil"),
                ("BSAA", "/Library files/BSAA"),
                ("Majini", "/Library files/Majini"),
                ("Chris Redfield", "/Library files/Chris Redfield"),
                ("Sheva Alomar", "/Library files/Sheva Alomar"),
                ("Ricardo Irving", "/Library files/Ricardo Irving"),
                ("Ndipaya Tribe", "/Library files/Ndipaya Tribe"),
                ("U-8", "/Library files/U-8"),
                ("Tricell", "/Library files/Tricell"),
                ("Jill Valentine", "/Library files/Jill Valentine"),
                ("Excella Gionne", "/Library files/Excella Gionne"),
                ("Albert Wesker", "/Library files/Albert Wesker"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Anno 1800

pub(super) const ANNO1800: Spec = Spec {
    name: "Anno 1800",
    tab: "Company",
    accent: (176, 140, 70),
    kind: Some(crate::fmt::anno::KIND),
    markers: &["/Player/Coins"],
    subtitle: tx("Your company's coins (the load screen's total is kept equal) and the rest of its storage by GUID."),
    place: tx("A .a7s save (Documents\\Anno 1800\\accounts\\<id>\\<profile>\\savegame)."),
    note: tx("Coins are your company's money; the load screen's figure is changed with them."),
    tiles: &[("Coins", "/Player/Coins"), ("Influence", "/Player/Influence")],
    sections: &[],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ For The King

pub(super) const FTK: Spec = Spec {
    name: "For The King",
    tab: "Party",
    accent: (196, 150, 60),
    kind: None,
    markers: &["/m_GameInfo/m_GameDefinition", "/m_PlayerSerialize", "/m_GameStates/m_GameFlowStates/m_LifePool/$content"],
    subtitle: tx("Each hero's gold, level, XP, health and focus, and the party's life pool."),
    place: tx("An adventure save (.run) in the game's save folder."),
    note: tx("Each hero keeps their own gold. Health above the hero's maximum is cut back by the game; the life pool is how many times the party can still be revived."),
    tiles: &[("Life pool", "/m_GameStates/m_GameFlowStates/m_LifePool/$content")],
    sections: &[Section {
        title: "Adventure",
        rows: &[
            ("Life pool", "/m_GameStates/m_GameFlowStates/m_LifePool/$content"), ("Extra life pool", "/m_GameStates/m_GameFlowStates/m_LifePoolMaxMod/$content"),
        ],
    }],
    lists: &[],
    tables: &[Table {
        title: "Heroes",
        path: "/m_PlayerSerialize",
        name: &["/m_InstData/3/$content"],
        only: &[],
        cols: &[
            ("Gold", "/m_StateCSData/m_Gold/$content"), ("Level", "/m_StateCSData/m_PlayerLevel/$content"), ("XP", "/m_StateCSData/m_PlayerXP/$content"),
            ("Health", "/m_StateCSData/m_HealthCurrent/$content"), ("Focus", "/m_StateCSData/m_FocusPoints/$content"),
            ("Max health +", "/m_StateCSData/m_AugmentedMaxHealth/$content"), ("Max focus +", "/m_StateCSData/m_AugmentedMaxFocus/$content"),
        ],
        names: &[],
    }],
};
// ------------------------------------------------------------------ LEGO Star Wars: The Skywalker Saga

pub(super) const LEGO_TSS: Spec = Spec {
    name: "LEGO Star Wars: The Skywalker Saga",
    tab: "Studs",
    accent: (240, 200, 40),
    kind: Some(crate::fmt::lego_tss::KIND),
    markers: &["/Studs"],
    subtitle: tx("Studs."),
    place: tx("COLLECTABLES.BLOB in a SLOTn folder."),
    note: "",
    tiles: &[("Studs", "/Studs")],
    sections: &[Section { title: "Studs", rows: &[("Studs", "/Studs")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Older LEGO games (stud counter)

pub(super) const LEGO_CLASSIC: Spec = Spec {
    name: "Older LEGO games",
    tab: "Studs",
    accent: (240, 200, 40),
    kind: Some(crate::fmt::lego_classic::KIND),
    markers: &["/Studs"],
    subtitle: tx("The studs in this save."),
    place: "",
    note: "",
    tiles: &[("Studs", "/Studs")],
    sections: &[Section { title: "Studs", rows: &[("Studs", "/Studs"), ("Game", "/Game")] }],
    lists: &[],
    tables: &[],
};

pub(super) const LEGO_COMPLETE_SAGA: Spec = Spec {
    name: "LEGO Star Wars: The Complete Saga",
    tab: "Saga",
    accent: (240, 200, 40),
    kind: Some(crate::fmt::lego_classic::KIND_COMPLETE_SAGA),
    markers: &["/Studs", "/Chapters"],
    subtitle: tx("Studs, minikits, red bricks, characters, extras, and bonus levels."),
    place: tx("A SaveGameN file."),
    note: tx("The gold brick total follows what you change."),
    tiles: &[("Studs", "/Studs"), (tx("Gold bricks"), "/Gold bricks")],
    sections: &[],
    lists: &[],
    tables: &[Table {
        title: "Chapters",
        path: "/Chapters",
        name: &[],
        only: &[],
        cols: &[(tx("Open"), "/Open"), (tx("Story finished"), "/Story"), (tx("True Jedi"), "/True Jedi"), (tx("Minikits"), "/Minikits"), (tx("Red brick"), "/Red brick")],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Dragon Ball Xenoverse 2

pub(super) const XENOVERSE_2: Spec = Spec {
    name: "Dragon Ball Xenoverse 2",
    tab: "Account",
    accent: (240, 140, 40),
    kind: Some(crate::fmt::xenoverse2::KIND),
    markers: &["/Account/Zeni"],
    subtitle: tx("Zeni, medals, items, capsules, clothes, skills, character levels, experience, and attributes."),
    place: tx("DBXV2.sav."),
    note: tx("Items and skills are shared by all your characters. Edit offline only."),
    tiles: &[("Zeni", "/Account/Zeni"), ("TP medals", "/Account/TP medals")],
    sections: &[],
    lists: &[
        List { title: tx("Mix items"), path: "/Mix items", shape: Shape::Map, names: &[], max: Some(Max {
                ids: &["Senzu Beansprout", "Soul Echo Device", "Soul Diffusion Mix Dev.", "Energy Shard", "Energy Crystal", "All-Energy Shard", "All-Energy Crystal", "Regen Shard", "Regen Crystal", "All-Regen Shard", "All-Regen Crystal", "Aura Shard", "Aura Crystal", "All-Aura Shard", "All-Aura Crystal", "Guard Shard", "Guard Crystal", "All-Guard Shard", "All-Guard Crystal", "Antidote Drop", "Antidote Essence", "Shape Up Drop", "Shape Up Essence", "Small Mix Capsule", "Med. Mix Capsule", "High Mix Capsule", "Ultimate Mix Capsule", "Super Mix Capsule", "Super Mix Capsule Z", "Hercule Badge (Common)", "Hercule Badge (Uncommon)", "Hercule Badge (Rare)", "Hercule Badge (Super Rare)", "Hercule Badge (Legendary)"],
                cap: crate::fmt::xenoverse2::STACK,
                caps: &[],
                estimate: false,
                label: "",
                about: tx("Sets the shards, crystals, mix capsules, badges and devices to 99, the most a stack holds. Food and presents stay as they are."),
            }) },
        List { title: tx("Capsules"), path: "/Capsules", shape: Shape::Map, names: &[], max: Some(Max {
                ids: &["*"],
                cap: crate::fmt::xenoverse2::STACK,
                caps: &[],
                estimate: false,
                label: tx("Max capsules"),
                about: tx("Sets every capsule in the list to 99, the most a stack holds."),
            }) },
        List { title: tx("Super Souls"), path: "/Super Souls", shape: Shape::Map, names: &[], max: None },
        List { title: tx("Tops"), path: "/Tops", shape: Shape::Map, names: &[], max: None },
        List { title: tx("Bottoms"), path: "/Bottoms", shape: Shape::Map, names: &[], max: None },
        List { title: tx("Gloves"), path: "/Gloves", shape: Shape::Map, names: &[], max: None },
        List { title: tx("Shoes"), path: "/Shoes", shape: Shape::Map, names: &[], max: None },
        List { title: tx("Accessories"), path: "/Accessories", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[Table { title: "Characters", path: "/Characters", name: &[], only: &[], cols: &[(tx("Level"), "/Level"), (tx("Experience"), "/Experience"), (tx("Attribute points"), "/Attribute points"), (tx("Health"), "/Health"), (tx("Ki"), "/Ki"), (tx("Basic attack"), "/Basic attack"), (tx("Strike supers"), "/Strike supers"), (tx("Ki blast supers"), "/Ki blast supers"), (tx("Stamina"), "/Stamina")], names: &[] }],
};

// ------------------------------------------------------------------ X4: Foundations

pub(super) const X4: Spec = Spec {
    name: "X4: Foundations",
    tab: "Pilot",
    accent: (80, 190, 230),
    kind: Some(crate::fmt::x4::KIND),
    markers: &["/Credits"],
    subtitle: tx("Credits, faction standing, the pilot's inventory and the crew."),
    place: "",
    note: "",
    tiles: &[("Credits", "/Credits")],
    sections: &[],
    lists: &[
        List { title: tx("Faction standing"), path: "/Standing", shape: Shape::Map, names: &[], max: None },
        List { title: "Inventory", path: "/Inventory", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[Table { title: "Crew", path: "/Crew", name: &["/Name"], only: &[], cols: &[("Piloting", "/Piloting"), ("Morale", "/Morale"), ("Management", "/Management"), ("Engineering", "/Engineering"), ("Boarding", "/Boarding")], names: &[] }],
};

// ------------------------------------------------------------------ Car Mechanic Simulator 2021

pub(super) const CMS21: Spec = Spec {
    name: "Car Mechanic Simulator 2021",
    tab: "Mechanic",
    accent: (230, 120, 40),
    kind: None,
    markers: &["/globalDataWrapper/PlayerMoney", "/carsInGarage"],
    subtitle: tx("Money, level, experience, scrap, difficulty, barns, skills, garage upgrades, and car condition."),
    place: tx("A profile file (profile0.cms21 …) in the game's Save folder; the Backup folder keeps an older copy, so edit the one the game loads."),
    note: "",
    tiles: &[("Money", "/globalDataWrapper/PlayerMoney"), ("Level", "/globalDataWrapper/PlayerLevel"), ("XP", "/globalDataWrapper/PlayerExp"), ("Scrap", "/globalDataWrapper/PlayerScraps")],
    sections: &[
        Section {
            title: "Profile",
            rows: &[
                ("Name", "/Name"),
                ("Play time", "/PlayTime"),
                ("Difficulty", "/Difficulty"),
                ("Best race time", "/BestRaceTime"),
                ("Top speed", "/TopSpeed"),
                ("Finished tutorial", "/FinishedTutorial"),
            ],
        },
        Section {
            title: "Garage and missions",
            rows: &[
                ("Parking levels unlocked", "/globalDataWrapper/UnlockedParkingLevels"), ("Barns found", "/globalDataWrapper/BarnsAmount"),
                ("Missions finished", "/globalDataWrapper/MissionsFinished"), ("Warehouses unlocked", "/warehouseData/amountOfUnlockedWarehouses"),
                ("Unspent skill points", "/upgradeForPointsData/points"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Medieval Dynasty

pub(super) const MEDIEVAL_DYNASTY: Spec = Spec {
    name: "Medieval Dynasty",
    tab: "Settler",
    accent: (170, 130, 70),
    kind: Some("Unreal Engine save (SAVE_Game_C)"),
    markers: &["/DynastyReputation", "/PlayerData"],
    subtitle: tx("Needs, skills, items, village storage, villagers, technology points, and world rules."),
    place: "",
    note: tx("Money is the Coin item in the bag. Health, stamina, food and water are kept as fractions, where 1 is 100%."),
    tiles: &[("Reputation", "/DynastyReputation"), ("Tax", "/CurrentTax")],
    sections: &[
        Section {
            title: "Needs",
            rows: &[
                ("Health", "/PlayerData/Stats_57_CF87A144455D92DB6C482FB22BA8C487/Health_5_87035C8C4554FD207A64F392A82F8C80"),
                ("Stamina", "/PlayerData/Stats_57_CF87A144455D92DB6C482FB22BA8C487/Stamina_9_BDAAE3B24DB2260CE2A8E291179CE762"),
                ("Food", "/PlayerData/Stats_57_CF87A144455D92DB6C482FB22BA8C487/Food_3_AB4C50FD4267F3D70946EABDE7841042"),
                ("Water", "/PlayerData/Stats_57_CF87A144455D92DB6C482FB22BA8C487/Water_7_D4D5072F4C90181D22D20584CF754102"),
                ("Age", "/PlayerData/Age_17_95D4C25B404796B039F50EAB60304D82"),
            ],
        },
        Section {
            title: "Technology points",
            rows: &[
                ("Building", "/TechnologyPoints/Building_2_1C1D5F674D6813156020C48175C195CD"),
                ("Survival", "/TechnologyPoints/Survival_6_6503F9984203857C64CE4499504F6D5B"),
                ("Farming", "/TechnologyPoints/Farming_7_B3769E3E4F33E547F9CE24837510332E"),
                ("Crafting", "/TechnologyPoints/Crafting_8_538BF3D54E1E6799C4919CB13D94A5C4"),
            ],
        },
        Section {
            title: "Skill levels",
            rows: &[
                ("Extraction", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/E_L_62_87035C8C4554FD207A64F392A82F8C80"),
                ("Hunting", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/H_L_65_BDAAE3B24DB2260CE2A8E291179CE762"),
                ("Farming", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/F_L_83_AB4C50FD4267F3D70946EABDE7841042"),
                ("Diplomacy", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/D_L_71_D4D5072F4C90181D22D20584CF754102"),
                ("Survival", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/S_L_74_380CB82E4C3CAFE24FB611B17954B35F"),
                ("Crafting", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/C_L_80_2067C5474E664F95D07DB69DD2B8968B"),
            ],
        },
        Section {
            title: "Unspent skill points",
            rows: &[
                ("Extraction", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/E_Pt_64_6F840D5D41BFBBFF5E49CB8F78BC2346"),
                ("Hunting", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/H_Pt_67_3979F61044D5201D9295D196DF566391"),
                ("Farming", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/F_Pt_85_4B923C784F6BDF87BEFE43A4A0FE2451"),
                ("Diplomacy", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/D_Pt_73_035768C54579004A4DDA54AED93629E7"),
                ("Survival", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/S_Pt_76_1DB5D1F74F08D7F9AFBA568B562A0A5D"),
                ("Crafting", "/PlayerData/Skills_27_BC25071441646825BA0361A6C186A2B6/C_Pt_82_480053A347F908412C2AEAAA6927EF92"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Ori and the Blind Forest

pub(super) const ORI: Spec = Spec {
    name: "Ori and the Blind Forest",
    tab: "Ori",
    accent: (90, 170, 230),
    kind: Some(crate::fmt::ori::KIND),
    markers: &["/Ori"],
    subtitle: tx("Level, ability points, life and energy cells, keystones, mapstones and every skill and ability-tree upgrade."),
    place: tx("saveFile<n>.sav."),
    note: "",
    tiles: &[("Level", "/Ori/Level"), ("Ability points", "/Ori/Ability points"), ("Keystones", "/Ori/Keystones"), ("Mapstones", "/Ori/Mapstones")],
    sections: &[
        Section {
            title: "Ori",
            rows: &[
                ("Level", "/Ori/Level"), ("Experience", "/Ori/Experience"), ("Ability points", "/Ori/Ability points"),
                ("Life (4 per cell)", "/Ori/Life (4 per cell)"), ("Max life (4 per cell)", "/Ori/Max life (4 per cell)"),
                ("Energy", "/Ori/Energy"), ("Max energy", "/Ori/Max energy"), ("Keystones", "/Ori/Keystones"),
                ("Mapstones", "/Ori/Mapstones"), ("Deaths", "/Ori/Deaths"),
            ],
        },
        Section {
            title: "Skills",
            rows: &[
                ("Spirit Flame", "/Skills/Spirit Flame"),
                ("Wall Jump", "/Skills/Wall Jump"),
                ("Charge Flame", "/Skills/Charge Flame"),
                ("Double Jump", "/Skills/Double Jump"),
                ("Bash", "/Skills/Bash"),
                ("Stomp", "/Skills/Stomp"),
                ("Glide", "/Skills/Glide"),
                ("Climb", "/Skills/Climb"),
                ("Charge Jump", "/Skills/Charge Jump"),
                ("Dash", "/Skills/Dash"),
                ("Light Burst", "/Skills/Light Burst"),
            ],
        },
        Section {
            title: "Ability tree",
            rows: &[
                ("Spirit Efficiency", "/Ability tree/Spirit Efficiency"),
                ("Water Breath", "/Ability tree/Water Breath"),
                ("Charge Flame Blast", "/Ability tree/Charge Flame Blast"),
                ("Charge Flame Burn", "/Ability tree/Charge Flame Burn"),
                ("Triple Jump", "/Ability tree/Triple Jump"),
                ("Ultra Defense", "/Ability tree/Ultra Defense"),
                ("Life Efficiency", "/Ability tree/Life Efficiency"),
                ("Sense", "/Ability tree/Sense"),
                ("Ultra Stomp", "/Ability tree/Ultra Stomp"),
                ("Quick Flame", "/Ability tree/Quick Flame"),
                ("Map Markers", "/Ability tree/Map Markers"),
                ("Energy Efficiency", "/Ability tree/Energy Efficiency"),
                ("Life Markers", "/Ability tree/Life Markers"),
                ("Energy Markers", "/Ability tree/Energy Markers"),
                ("Ability Markers", "/Ability tree/Ability Markers"),
                ("Rekindle", "/Ability tree/Rekindle"),
                ("Regroup", "/Ability tree/Regroup"),
                ("Charge Flame Efficiency", "/Ability tree/Charge Flame Efficiency"),
                ("Ultra Soul Link", "/Ability tree/Ultra Soul Link"),
                ("Soul Link Efficiency", "/Ability tree/Soul Link Efficiency"),
                ("Split Flame", "/Ability tree/Split Flame"),
                ("Spark Flame", "/Ability tree/Spark Flame"),
                ("Cinder Flame", "/Ability tree/Cinder Flame"),
                ("Ultra Split Flame", "/Ability tree/Ultra Split Flame"),
                ("Ultra Light Burst", "/Ability tree/Ultra Light Burst"),
                ("Charge Dash", "/Ability tree/Charge Dash"),
                ("Air Dash", "/Ability tree/Air Dash"),
                ("Magnet", "/Ability tree/Magnet"),
                ("Ultra Magnet", "/Ability tree/Ultra Magnet"),
                ("Rapid Flame", "/Ability tree/Rapid Flame"),
            ],
        },
        Section { title: "Saved game", rows: &[("Area", "/Save/Area"), ("Completion (%)", "/Save/Completion (%)"), ("Play time", "/Save/Play time")] },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ OMORI

pub(super) const OMORI_ITEMS: &[(&str, &str)] = &[("2", "Cold Steak"), ("3", "Microwaved Steak"), ("4", "Snacktime"), ("7", "Rubberband"), ("13", "Tofu"), ("14", "Candy"), ("15", "Smores"), ("16", "Granola Bar"), ("17", "Bread"), ("18", "Nachos"), ("19", "Chicken Wing"), ("20", "Hot Dog"), ("21", "Waffle"), ("22", "Pancake"), ("23", "Pizza Slice"), ("24", "Fish Taco"), ("25", "Cheeseburger"), ("26", "Chocolate"), ("27", "Donut"), ("28", "Ramen"), ("29", "Spaghetti"), ("30", "Popcorn"), ("31", "Fries"), ("32", "Cheese Wheel"), ("33", "Whole Chicken"), ("34", "Whole Pizza"), ("35", "Sno-Cone"), ("36", "Tomato"), ("37", "Combo Meal"), ("38", "Dino Clumps"), ("39", "Dino Pasta"), ("41", "Mari's Cookie"), ("42", "Mari's Cookie"), ("46", "Plum Juice"), ("47", "Apple Juice"), ("48", "Cherry Soda"), ("49", "Star Fruit Soda"), ("50", "Breadfruit Juice"), ("51", "Tasty Soda"), ("52", "Lemonade"), ("53", "Peach Soda"), ("54", "Butt Peach Soda"), ("55", "Orange Juice"), ("56", "Pineapple Juice"), ("57", "Grape Soda"), ("58", "Banana Smoothie"), ("59", "Mango Smoothie"), ("60", "Berry Smoothie"), ("61", "Melon Smoothie"), ("62", "S.Berry Smoothie"), ("63", "Watermelon Juice"), ("64", "Dino Melon Soda"), ("65", "Dino Smoothie"), ("66", "Bottled Water"), ("67", "Fruit Juice?"), ("68", "Prune Juice"), ("69", "Rotten Milk"), ("70", "Milk"), ("73", "Can"), ("74", "Glass Bottle"), ("75", "Cardboard"), ("76", "Dead Batteries"), ("77", "Computer Part"), ("78", "Jacks"), ("79", "Rubber Band"), ("80", "Dynamite"), ("81", "Sparkler"), ("82", "Confetti"), ("83", "Poetry Book"), ("84", "Rain Cloud"), ("85", "Present"), ("86", "Air Horn"), ("87", "Dandelion"), ("88", "Mush"), ("89", "Life Jam"), ("91", "Coffee"), ("92", "Dino Jam"), ("93", "Mystery Potion"), ("94", "Big Rubber Band"), ("95", "Pearl"), ("96", "Jam Packets"), ("101", "Donut"), ("102", "Candy"), ("103", "Salad"), ("104", "Bread"), ("105", "Chocolate"), ("106", "Pizza Slice"), ("107", "Hero Sandwich"), ("108", "Caramel Apple"), ("109", "Whole Pizza"), ("110", "Pie"), ("111", "Big Bag of Candy"), ("112", "Slice of Cake"), ("113", "Bandage"), ("114", "First Aid Kit"), ("115", "Hamburger"), ("116", "Meat"), ("117", "Fish"), ("118", "Pepper Spray"), ("120", "Tasty Soda"), ("121", "Orange Joe"), ("122", "Apple Juice"), ("123", "Orange Juice"), ("124", "Coffee"), ("125", "Small Sketch"), ("128", "Foe Facts!"), ("129", "Junkyard Key"), ("130", "Special Mixtape"), ("131", "Show Tickets"), ("132", "Cool Key Card"), ("133", "V.I.P. Key Card"), ("134", "Wooden Track"), ("135", "Slimy Key Card"), ("136", "Emotion Chart"), ("138", "Cold Steak"), ("139", "Lukewarm Steak"), ("140", "Hero's Gift"), ("141", "\"Pizza\" Order"), ("142", "Bakery Order"), ("143", "Homecooked Meal"), ("144", "Microwaved Meal"), ("146", "Toy Box Key"), ("151", "Light Bulb"), ("153", "Toy Box Key"), ("157", "Sheet Music"), ("158", "Flower Crown"), ("161", "Joke Book"), ("162", "Big Airhorn"), ("163", "B.E.D."), ("164", "Blackmail"), ("165", "Strange List"), ("166", "Interesting Book"), ("167", "Thingamabob"), ("168", "Whatchamacallit"), ("169", "Doohickey"), ("170", "Care Package"), ("171", "Giant Check"), ("172", "Spooky Map"), ("173", "Batteries"), ("174", "Orange Crest"), ("176", "Teddy Bear"), ("177", "Rat Meat"), ("178", "Snot"), ("179", "Scrap Metal"), ("180", "Thank-You Fossil"), ("181", "Pessi's Thing"), ("185", "Potato Spoon"), ("186", "Plastic Spoon"), ("187", "Wooden Spoon"), ("188", "Silver Spoon"), ("190", "Butt Certificate"), ("191", "Flower Puzzle"), ("192", "Ancient Code"), ("195", "Seashell"), ("196", "Rare Card"), ("197", "Small Sketch"), ("198", "Nostalgic CD"), ("199", "Celestial CD"), ("200", "Merry CD"), ("201", "Devilish CD"), ("202", "Otherworldly CD"), ("203", "Lively CD"), ("204", "Brutal CD"), ("205", "Ethereal CD"), ("206", "Ghoulish CD"), ("207", "Tranquil CD"), ("208", "Chill CD"), ("209", "Dynamic CD"), ("210", "Secret CD"), ("211", "Trash"), ("212", "Bubble Wrap"), ("213", "Arcade Piece"), ("214", "Flower Clip"), ("215", "Prescription"), ("216", "ID Card"), ("217", "Lunchbox"), ("218", "Letter for Dad"), ("219", "Garden Shears"), ("220", "Green Flyer"), ("221", "Blue Flyer"), ("222", "TV Remote"), ("223", "Granny's Medicine"), ("224", "Floor Lamp"), ("225", "Flowers"), ("226", "Missing Teeth"), ("227", "Coin"), ("241", "Sprout Mole Masks"), ("242", "Matchbox"), ("243", "Bad Drawing"), ("244", "Clems"), ("246", "Recipe 4 Disaster"), ("247", "Sheet Music"), ("248", "Pyramid Key"), ("249", "Treasure Map"), ("250", "Train Pass"), ("251", "Sno-Cone Ticket"), ("252", "Actual Mole"), ("254", "Self-Help Guide"), ("286", "Tomato (Backup)"), ("287", "Combo Meal (Backup)"), ("401", "Mixtape"), ("410", "Sugar"), ("411", "All-Purpose Flour"), ("412", "Garden Soil"), ("413", "Strawberries"), ("414", "Pineberries"), ("415", "Bottles of Fruit Juice"), ("416", "Stick of Butter"), ("417", "Jar of Pickles"), ("418", "Blue Fish"), ("419", "Egg"), ("420", "Leather Shoe"), ("421", "Roast Chicken"), ("700", "Twenty Dollars"), ("703", "'Key' Ingredient"), ("800", "Yellow Keychain"), ("801", "Green Keychain"), ("802", "Pink Keychain"), ("803", "Amazing Keychain"), ("804", "Purple Ball"), ("805", "Pink Ball"), ("806", "Green Ball"), ("807", "Red Hand"), ("808", "Green Hand"), ("809", "Purple Hand"), ("810", "Green Slinky"), ("811", "Blue Slinky"), ("812", "Yellow Slinky"), ("876", "Dreamworld Album (Hidden)"), ("877", "DW Polaroid 1"), ("878", "DW Polaroid 2"), ("879", "DW Polaroid 3"), ("880", "DW Polaroid 4"), ("881", "DW Polaroid 5"), ("882", "DW Polaroid 6"), ("883", "DW Polaroid 7"), ("884", "DW Polaroid 8"), ("885", "DW Polaroid 9"), ("886", "DW Polaroid 10"), ("887", "DW Polaroid 11"), ("888", "DW Polaroid 12"), ("889", "BlackSpace Album (Hidden)"), ("890", "BS Polaroid 1"), ("891", "BS Polaroid 2"), ("892", "BS Polaroid 3"), ("893", "BS Polaroid 4"), ("894", "BS Polaroid 5"), ("895", "BS Polaroid 6"), ("896", "BS Polaroid 7"), ("897", "BS Polaroid 8"), ("898", "BS Polaroid 9"), ("899", "BS Polaroid 10"), ("900", "BS Polaroid 11"), ("901", "BS Polaroid 12"), ("902", "BS Polaroid 13"), ("903", "BS Polaroid 14"), ("904", "BS Polaroid 15"), ("905", "BS Polaroid 16"), ("906", "BS Polaroid 17"), ("907", "BS Polaroid 18"), ("908", "BS Polaroid 19"), ("909", "BS Polaroid 20"), ("910", "BS Polaroid 21"), ("911", "BS Polaroid 22"), ("912", "BS Polaroid 23"), ("913", "BS Polaroid 24"), ("914", "Faraway Album (Hidden)"), ("915", "FA Polaroid 1"), ("916", "FA Polaroid 2"), ("917", "FA Polaroid 3"), ("918", "FA Polaroid 4"), ("919", "FA Polaroid 5"), ("920", "FA Polaroid 6"), ("921", "FA Polaroid 7"), ("922", "FA Polaroid 8"), ("923", "FA Polaroid 9"), ("924", "FA Polaroid 10"), ("925", "FA Polaroid 11"), ("926", "FA Polaroid 12"), ("927", "FA Polaroid 13"), ("928", "FA Polaroid 14"), ("929", "FA Polaroid 15"), ("930", "FA Polaroid 16"), ("931", "FA Polaroid 17"), ("932", "FA Polaroid 18"), ("933", "FA Polaroid 19"), ("934", "FA Polaroid 20"), ("935", "FA Polaroid 21"), ("936", "FA Polaroid 22"), ("937", "FA Polaroid 23"), ("938", "FA Polaroid 24"), ("939", "FA Polaroid 25"), ("940", "FA Polaroid 26"), ("941", "FA Polaroid 27"), ("942", "FA Polaroid 28"), ("943", "FA Polaroid 29"), ("944", "FA Polaroid 30"), ("945", "FA Polaroid 31"), ("946", "FA Polaroid 32"), ("947", "FA Polaroid 33"), ("948", "FA Polaroid 34"), ("949", "FA Polaroid 35"), ("950", "FA Polaroid 36"), ("951", "FA Polaroid 37"), ("952", "FA Polaroid 38"), ("953", "FA Polaroid 39"), ("954", "FA Polaroid 40"), ("955", "FA Polaroid 41"), ("956", "FA Polaroid 42"), ("957", "FA Polaroid 43"), ("958", "FA Polaroid 44"), ("959", "FA Polaroid 45"), ("960", "FA Polaroid 46"), ("961", "FA Polaroid 47"), ("962", "FA Polaroid 48"), ("963", "DW Polaroid 13"), ("964", "Blurry Photo"), ("966", "Photo Album"), ("967", "Photo Album"), ("968", "Photo Album"), ("970", "FA Polaroid 1"), ("971", "FA Polaroid 4"), ("972", "FA Polaroid 5"), ("973", "FA Polaroid 8"), ("974", "FA Polaroid 9"), ("975", "FA Polaroid 10"), ("976", "FA Polaroid 11"), ("977", "FA Polaroid 12"), ("978", "FA Polaroid 16"), ("979", "FA Polaroid 18"), ("980", "FA Polaroid 19"), ("981", "FA Polaroid 20"), ("982", "FA Polaroid 21"), ("983", "FA Polaroid 22"), ("984", "FA Polaroid 25"), ("985", "FA Polaroid 26"), ("986", "FA Polaroid 27"), ("987", "FA Polaroid 31"), ("988", "FA Polaroid 32"), ("989", "FA Polaroid 33"), ("990", "FA Polaroid 34"), ("991", "FA Polaroid 35"), ("992", "FA Polaroid 38"), ("993", "FA Polaroid 43"), ("994", "FA Polaroid 44")];
pub(super) const OMORI_WEAPONS: &[(&str, &str)] = &[("2", "Shiny Knife"), ("3", "Knife"), ("4", "Dull Knife"), ("5", "Rusty Knife"), ("6", "Red Knife"), ("8", "Fly Swatter"), ("9", "Hands"), ("10", "Violin"), ("11", "Violin"), ("12", "Violin"), ("14", "Stuffed Toy"), ("15", "Comet Hammer"), ("16", "Body Pillow"), ("17", "Pool Noodle"), ("18", "Cool Noodle"), ("19", "Hero's Trophy"), ("20", "Mailbox"), ("21", "Baguette"), ("22", "Baseball Bat"), ("23", "Lol Sword"), ("25", "Nail Bat"), ("28", "Rubber Ball"), ("29", "Meteor Ball"), ("30", "Blood Orange"), ("31", "Jack"), ("32", "Beach Ball"), ("33", "Coconut"), ("34", "Globe"), ("35", "Chicken Ball"), ("36", "Snowball"), ("37", "Basketball"), ("42", "Basketball"), ("45", "Spatula"), ("46", "Rolling Pin"), ("47", "Teapot"), ("48", "Frying Pan"), ("49", "Blender"), ("50", "Baking Pan"), ("51", "Tenderizer"), ("52", "Ol' Reliable"), ("53", "Shucker"), ("55", "Fist"), ("61", "Steak Knife"), ("62", "Sweetheart Bust"), ("110", "Steak Knife"), ("112", "Shiny Knife"), ("113", "Knife"), ("114", "Dull Knife")];
pub(super) const OMORI_CHARMS: &[(&str, &str)] = &[("2", "\"Gold\" Watch"), ("4", "3D Glasses"), ("5", "3-Leaf Clover"), ("6", "4-Leaf Clover"), ("7", "5-Leaf Clover"), ("8", "Appendix"), ("9", "Baby Chicken"), ("10", "Backpack"), ("11", "Baseball Cap"), ("12", "Binoculars"), ("13", "Blanket"), ("14", "Book"), ("15", "Bow-Tie"), ("16", "Bracelet"), ("17", "Breadphones"), ("18", "Bubble Wrap"), ("19", "Bunny Ears"), ("20", "Cactus"), ("21", "Cat Ears"), ("22", "Cellphone"), ("23", "Clam Coin"), ("24", "Cool Glasses"), ("25", "Bottle Cap"), ("26", "Cough Mask"), ("27", "Daisy"), ("28", "Eye Patch"), ("29", "Faux Tail"), ("30", "Fedora"), ("31", "Finger"), ("32", "Flower Clip"), ("33", "Fox Tail"), ("34", "Friendship Bracelet"), ("35", "Nerdy Glasses"), ("36", "Gold Watch"), ("37", "Hard Hat"), ("38", "Headband"), ("39", "Heart String"), ("40", "High Heels"), ("41", "Homework"), ("42", "Inner Tube"), ("43", "Lucky Token"), ("44", "Magical Bean"), ("45", "Monocle"), ("46", "Mustache"), ("47", "Onion Ring"), ("48", "Oven Mitts"), ("49", "Paper Bag"), ("50", "Hector"), ("51", "Pretty Bow"), ("52", "Punching Bag"), ("53", "Rabbit Foot"), ("54", "Red Ribbon"), ("55", "Deep Poetry Book"), ("56", "Rubber Duck"), ("57", "Sales Tag"), ("58", "Seashell Necklace"), ("59", "Seer Goggles"), ("60", "Top Hat"), ("61", "Pet Rock"), ("62", "Hector Jr"), ("63", "Wedding Ring"), ("64", "Wishbone"), ("65", "Veggie Kid"), ("66", "Watering Pail"), ("67", "Rake"), ("68", "Scarf"), ("69", "Teddy Bear"), ("70", "Cotton Ball"), ("71", "Flashlight"), ("72", "Universal Remote"), ("73", "Chef's Hat"), ("74", "Tv Remote"), ("75", "Sunscreen"), ("76", "Contract"), ("77", "Flower Crown"), ("78", "Abbi's Eye"), ("81", "Red Hand"), ("82", "Green Hand"), ("83", "Purple Hand"), ("84", "Purple Ball"), ("85", "Pink Ball"), ("86", "Green Ball"), ("87", "Green Slinky"), ("88", "Blue Slinky"), ("89", "Yellow Slinky"), ("90", "Yellow Keychain"), ("91", "Green Keychain"), ("92", "Pink Keychain"), ("93", "Chimera Keychain"), ("94", "Pet Rock"), ("95", "Flower Clip"), ("96", "Red Headband"), ("97", "Orange Headband"), ("98", "Cool Glasses"), ("99", "Seashell Necklace"), ("100", "Gold Watch"), ("101", "\"Gold\" Watch"), ("102", "Fedora"), ("103", "Rabbit Foot"), ("104", "Teddy Bear"), ("105", "\"You Rock\" Cap"), ("106", "Pinwheel"), ("107", "Paint Brush"), ("108", "Cool Bottlecap"), ("109", "Kel's Pet Rock"), ("120", "Tulip Hairstick"), ("121", "Gladiolus Hairband"), ("122", "Cactus Hairclip"), ("123", "Rose Hairclip")];

pub(super) const OMORI: Spec = Spec {
    name: "OMORI",
    tab: "OMORI",
    accent: (150, 110, 200),
    kind: None,
    markers: &["/party/_stressEnergyCount", "/party/_blackLetters", "/actors/_data/@a"],
    subtitle: tx("Money, character levels, experience, hearts, juice, snacks, toys, weapons, and charms."),
    place: tx("file<n>.rpgsave in www\\save."),
    note: tx("The game works the level out from the experience the next time experience is gained, so raise both. The other world's bag is stored until you go back there."),
    tiles: &[("Clams", "/party/_gold"), ("Steps", "/party/_steps")],
    // Kept under the number of the friend's class.
    sections: &[Section {
        title: "Experience",
        rows: &[
            ("OMORI", "/actors/_data/@a/1/_exp/1"),
            ("AUBREY", "/actors/_data/@a/2/_exp/2"),
            ("KEL", "/actors/_data/@a/3/_exp/3"),
            ("HERO", "/actors/_data/@a/4/_exp/4"),
            ("SUNNY (Faraway Town)", "/actors/_data/@a/8/_exp/6"),
            ("AUBREY (Faraway Town)", "/actors/_data/@a/9/_exp/7"),
            ("KEL (Faraway Town)", "/actors/_data/@a/10/_exp/8"),
            ("HERO (Faraway Town)", "/actors/_data/@a/11/_exp/9"),
        ],
    }],
    lists: &[
        List { title: "Snacks, toys and key items", path: "/party/_items", shape: Shape::Map, names: OMORI_ITEMS, max: None },
        List { title: "Weapons", path: "/party/_weapons", shape: Shape::Map, names: OMORI_WEAPONS, max: None },
        List { title: "Charms", path: "/party/_armors", shape: Shape::Map, names: OMORI_CHARMS, max: None },
        // The other world's bag is kept aside until the party goes back there (the current
        // world's slot only points at the lists above, so it shows nothing).
        List { title: "Stored Headspace bag", path: "/party/_worldItemsContainer/1/items", shape: Shape::Map, names: OMORI_ITEMS, max: None },
        List { title: "Stored Faraway Town bag", path: "/party/_worldItemsContainer/2/items", shape: Shape::Map, names: OMORI_ITEMS, max: None },
    ],
    tables: &[Table {
        title: "Friends",
        path: "/actors/_data/@a",
        name: &["/_actorId"],
        cols: &[("Level", "/_level"), ("Heart", "/_hp"), ("Juice", "/_mp")],
        only: &["1", "2", "3", "4", "8", "9", "10", "11"],
        names: &[
            ("1", "OMORI"),
            ("2", "AUBREY"),
            ("3", "KEL"),
            ("4", "HERO"),
            ("8", "SUNNY (Faraway Town)"),
            ("9", "AUBREY (Faraway Town)"),
            ("10", "KEL (Faraway Town)"),
            ("11", "HERO (Faraway Town)"),
        ],
    }],
};

// ------------------------------------------------------------------ ENDER LILIES

pub(super) const ENDER_LILIES: Spec = Spec {
    name: "ENDER LILIES: Quietus of the Knights",
    tab: "Lily",
    accent: (200, 205, 230),
    kind: Some("Unreal Engine save (SaveData)"),
    markers: &["/Player/Inventory", "/Player/SpiritEquip", "/GameMode/GameStats"],
    subtitle: tx("Lily's level and blight, prayer heals, the spirit upgrade materials and every spirit's level."),
    place: tx("GameSlot_<n>.sav."),
    note: tx("Add the spirits, relics and abilities you don't have yet."),
    tiles: &[("Level", "/Player/Parameters/Level"), ("Blight (experience)", "/Player/Parameters/ExpPoint"), ("Prayer level", "/Player/Heals/HealPowerLevel")],
    sections: &[Section {
        title: "Lily",
        rows: &[
            ("Level", "/Player/Parameters/Level"), ("Blight (experience)", "/Player/Parameters/ExpPoint"),
            ("Prayer (heal) level", "/Player/Heals/HealPowerLevel"), ("Prayers left", "/Player/Heals/CurrHealCount"),
            ("Relic slots", "/Player/PassiveEquip/SlotCount"), ("Stone Tablet Fragments", "/Player/Parameters/FinalPassivePartCount"),
            ("Play time (seconds)", "/GameMode/GameStats/PlayTime"),
        ],
    }],
    lists: &[
        List {
            title: "Spirit upgrade materials",
            path: "/Player/Inventory/Currencies",
            shape: Shape::Map,
            names: &[
                ("ECurrencyType::Spirit_Lv1", "Stagnant Blight"),
                ("ECurrencyType::Spirit_Lv2", "Furious Blight"),
                ("ECurrencyType::Spirit_Lv3", "Ancient Souls"),
            ],
            max: None,
        },
        List { title: "Spirit levels", path: "/Player/Inventory/ItemSpiritLevels", shape: Shape::Map, names: crate::fmt::gvas_items::ENDER_LILIES_SPIRITS, max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ Everspace 2

pub(super) const ES2_NAMES: &[(&str, &str)] = &[("crafting_resource_basic", "Crafting Resource (basic)"), ("crafting_resource_common", "Crafting Resource (common)"), ("crystal_aetheum_common", "Crystal Aetheum (common)"), ("crystal_aetheum_uncommon", "Crystal Aetheum (uncommon)"), ("scrap_metal", "Scrap Metal"), ("ore_iron_common", "Ore Iron (common)"), ("cooling_unit", "Cooling Unit"), ("power_casing", "Power Casing"), ("ore_copper_common", "Ore Copper (common)"), ("device_reset_item", "Device Reset Item"), ("plasma", "Plasma"), ("wiring_kit", "Wiring Kit"), ("biomass", "Biomass"), ("ore_iron_uncommon", "Ore Iron (uncommon)"), ("crafting_resource_uncommon", "Crafting Resource (uncommon)"), ("ore_titanium_uncommon", "Ore Titanium (uncommon)"), ("heat_detector", "Heat Detector"), ("hadron_buffers", "Hadron Buffers"), ("charge_compensator", "Charge Compensator"), ("dark_matter", "Dark Matter"), ("crystal_culver_uncommon", "Crystal Culver (uncommon)"), ("neutron_membrane", "Neutron Membrane"), ("power_cell", "Power Cell"), ("supra_gel", "Supra Gel"), ("crystal_culver_rare", "Crystal Culver (rare)"), ("crystal_mallemite_uncommon", "Crystal Mallemite (uncommon)"), ("crystal_mallemite_rare", "Crystal Mallemite (rare)"), ("crystal_diode", "Crystal Diode"), ("ore_insidium_uncommon", "Ore Insidium (uncommon)"), ("ore_insidium_rare", "Ore Insidium (rare)"), ("ore_baromite_rare", "Ore Baromite (rare)"), ("crafting_resource_rare", "Crafting Resource (rare)"), ("particle_modulator", "Particle Modulator"), ("ore_clygon_rare", "Ore Clygon (rare)"), ("solar_particles", "Solar Particles"), ("power_unit_hx1", "Power Unit Hx1"), ("ore_titanium_rare", "Ore Titanium (rare)"), ("crafting_resource_superior", "Crafting Resource (superior)"), ("proton_capacitor", "Proton Capacitor"), ("quantum_conductor", "Quantum Conductor"), ("pulse_mutator", "Pulse Mutator"), ("signal_circulator", "Signal Circulator"), ("fusion_core", "Fusion Core"), ("ore_coruscate_superior", "Ore Coruscate (superior)"), ("crystal_phazium_superior", "Crystal Phazium (superior)"), ("crystal_phazium_rare", "Crystal Phazium (rare)"), ("ore_baromite_superior", "Ore Baromite (superior)"), ("dark_energy", "Dark Energy"), ("ore_glacit_superior", "Ore Glacit (superior)"), ("rift_resource", "Rift Resource"), ("ore_copper_uncommon", "Ore Copper (uncommon)"), ("bio_processor", "Bio Processor"), ("multiphase_propellant", "Multiphase Propellant"), ("echo_canceller", "Echo Canceller"), ("tachyon_emitter", "Tachyon Emitter"), ("resistor_array", "Resistor Array"), ("fission_controller", "Fission Controller"), ("gauss_receptor", "Gauss Receptor"), ("crafting_resource_ascendant", "Crafting Resource (ascendant)"), ("eshahar_fragments", "Eshahar Fragments"), ("ore_clygon_superior", "Ore Clygon (superior)"), ("resources_okkar", "Resources Okkar"), ("ore_leviathan_uncommon", "Ore Leviathan (uncommon)"), ("ore_leviathan_superior", "Ore Leviathan (superior)"), ("leviathan_attractant", "Leviathan Attractant"), ("crafting_resource_legendary", "Crafting Resource (legendary)"), ("organic_conduit", "Organic Conduit"), ("crystal_okkar1_rare", "Crystal Okkar1 (rare)"), ("okkar_component_1", "Okkar Component 1"), ("okkar_component_2", "Okkar Component 2"), ("ore_okkar1_rare", "Ore Okkar1 (rare)"), ("ore_okkar1_uncommon", "Ore Okkar1 (uncommon)"), ("crystal_okkar1_uncommon", "Crystal Okkar1 (uncommon)"), ("resources_okkar_special", "Resources Okkar Special"), ("crystal_okkar_refined", "Crystal Okkar Refined"), ("ancient_shielding_component", "Ancient Shielding Component")];

pub(super) const ES2: Spec = Spec {
    name: "Everspace 2",
    tab: "Pilot",
    accent: (64, 160, 230),
    kind: Some("Unreal Engine save (PlayerData)"),
    markers: &["/credits", "/PlayerLevel", "/CraftingResourcesSaveState/Cargo"],
    subtitle: tx("Credits, level, experience and device upgrade tokens, and the crafting resources by name."),
    place: tx("ES2_<date>.sav in the game's SaveGames folder."),
    note: "",
    tiles: &[("Credits", "/credits"), ("Level", "/PlayerLevel"), ("Experience", "/XP"), ("Device upgrade tokens", "/DeviceUpgradeTokens")],
    sections: &[Section {
        title: "Pilot",
        rows: &[
            ("Credits", "/credits"), ("Level", "/PlayerLevel"), ("Experience", "/XP"), ("Device upgrade tokens", "/DeviceUpgradeTokens"),
        ],
    }],
    lists: &[List {
        title: "Crafting resources",
        path: "/CraftingResourcesSaveState/Cargo",
        shape: Shape::Array { id_key: "ItemTemplateID", qty_keys: &["Amount"], empty: &[] },
        names: ES2_NAMES,
        max: None,
    }],
    tables: &[],
};

// ------------------------------------------------------------------ Moonlighter

pub(super) const MOONLIGHTER: Spec = Spec {
    name: "Moonlighter",
    tab: "Will",
    accent: (226, 160, 56),
    kind: None,
    markers: &["/gameSlot/willGold", "/gameSlot/willInventory"],
    subtitle: tx("Gold, days, invested money, backpack, equipment, and enchantment levels."),
    place: tx("The gameslot file in the game's save folder."),
    note: tx("Enchantment levels run 0 to 3. Gold is Will's gold; the banker's invested money is separate."),
    tiles: &[("Gold", "/gameSlot/willGold"), ("Days passed", "/gameSlot/daysPassed")],
    sections: &[Section {
        title: "Will and the shop",
        rows: &[
            ("Gold", "/gameSlot/willGold"), ("Days passed", "/gameSlot/daysPassed"), ("Money invested with the banker", "/gameSlot/bankerSaveInfo/moneyInvested"),
            ("Cultures defeated (a sum of flags)", "/gameSlot/culturesDefeated"), ("Equipped weapon set", "/gameSlot/equippedWeaponSet"),
        ],
    }],
    lists: &[],
    tables: &[
        Table { title: "Backpack", path: "/gameSlot/willInventory", name: &["/name"], only: &["!"], cols: &[("Quantity", "/quantity"), ("Enchantment level", "/enchantmentLevel")], names: &[] },
        Table { title: "Equipped", path: "/gameSlot/willEquippedItems", name: &["/name"], only: &["!"], cols: &[("Quantity", "/quantity"), ("Enchantment level", "/enchantmentLevel")], names: &[] },
    ],
};

/// The Switch version keeps every save slot in one file.
pub(super) const MOONLIGHTER_SWITCH: Spec = Spec {
    name: "Moonlighter",
    tab: "Will",
    accent: (226, 160, 56),
    kind: None,
    markers: &["/gameSlots", "/globalAchievementStats"],
    subtitle: tx("Gold, days, invested money, backpack, equipment, and enchantment levels."),
    place: tx("The gameslot file in the game's save folder."),
    note: tx("Enchantment levels run 0 to 3. Gold is Will's gold; the banker's invested money is separate."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Save slots", path: "/gameSlots", name: &[], only: &[], cols: &[("Gold", "/willGold"), ("Days passed", "/daysPassed"), ("Money invested with the banker", "/bankerSaveInfo/moneyInvested")], names: &[] },
        Table { title: "Backpack", path: "/gameSlots/0/willInventory", name: &["/name"], only: &["!"], cols: &[("Quantity", "/quantity"), ("Enchantment level", "/enchantmentLevel")], names: &[] },
        Table { title: "Equipped", path: "/gameSlots/0/willEquippedItems", name: &["/name"], only: &["!"], cols: &[("Quantity", "/quantity"), ("Enchantment level", "/enchantmentLevel")], names: &[] },
        Table { title: "Backpack, save slot 2", path: "/gameSlots/1/willInventory", name: &["/name"], only: &["!"], cols: &[("Quantity", "/quantity"), ("Enchantment level", "/enchantmentLevel")], names: &[] },
        Table { title: "Backpack, save slot 3", path: "/gameSlots/2/willInventory", name: &["/name"], only: &["!"], cols: &[("Quantity", "/quantity"), ("Enchantment level", "/enchantmentLevel")], names: &[] },
    ],
};

/// The backpack's crafting materials with their stack sizes, from the Crafting Materials page of
/// the Moonlighter wiki and each item's own page ("Flamable Dust" is the game's own spelling).
pub(in crate::game_ui::simple) const MOONLIGHTER_BACKPACK: List = List {
    title: "Backpack",
    path: "/gameSlot/willInventory",
    shape: Shape::Array { id_key: "name", qty_keys: &["quantity"], empty: &[""] },
    names: &[],
    max: Some(Max {
        ids: &["Broken Sword", "Rune Tool", "Fabric", "Foundry Rests", "Whetstone", "Root", "Teethstone", "Vine", "Water Sphere", "Rich Jelly", "Golem Chisel", "Hardened Steel", "Iron Bar", "Ancient Wood", "Desert Rope", "Desert Steel Ingot", "Fire Gem", "Fireproof Cloth", "Flammable Dust", "Flamable Dust", "Insulating Dust", "Magnetite", "Thermo Magnetic Engine", "Magic Wood", "Old Bulb", "Preserved Root", "Pure Acid", "Straw", "Conductor Metal", "Copper Reel", "Strong Leaves", "Electric Jelly", "Fire Jelly", "Gold Strands", "Welding Gun", "Wires", "Treated Wood", "Triple Cell Battery", "Venom Jelly", "Wolfram Rock", "Small Spectral Flame", "Ancient Sacred Volume", "Dimensional Resistant Glass", "Jewels", "Dimensional Garbage", "Dimensional Res. Mineral Ore", "Fossil Bone", "Dimensional Resistant Metal", "Carbon Fiber Plate", "Heavy Metal Plates"],
        cap: 5,
        caps: &[("Whetstone", 10), ("Root", 10), ("Teethstone", 10), ("Vine", 10), ("Water Sphere", 10), ("Rich Jelly", 10), ("Iron Bar", 10), ("Fire Gem", 10), ("Fireproof Cloth", 10), ("Flammable Dust", 10), ("Flamable Dust", 10), ("Insulating Dust", 10), ("Magnetite", 10), ("Magic Wood", 10), ("Pure Acid", 10), ("Conductor Metal", 10), ("Strong Leaves", 10), ("Electric Jelly", 10), ("Fire Jelly", 10), ("Gold Strands", 10), ("Wires", 10), ("Venom Jelly", 10), ("Dimensional Resistant Metal", 10), ("Heavy Metal Plates", 10)],
        estimate: false,
        label: "", about: tx("Raises the crafting materials in the backpack (metals, cloth, wood, plants, jellies and machine parts) to one full stack, which is 5 or 10 depending on the item. Potions, artifacts, notes, gear and New Game+ materials are left alone."),
    }),
};

// ------------------------------------------------------------------ Wasteland 2

pub(super) const WASTELAND2: Spec = Spec {
    name: "Wasteland 2",
    tab: "Rangers",
    accent: (196, 120, 48),
    kind: Some(crate::fmt::wasteland2::KIND),
    markers: &["/save/pcs/pc/0/xp"],
    subtitle: tx("Your rangers' levels, points, attributes, skills and the items they carry."),
    place: tx("<save name>.xml in a folder under Save Games (the .bin beside it is not needed)."),
    note: "",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[Table {
        title: "Rangers",
        path: "/save/pcs/pc",
        name: &["/displayName"],
        only: &[],
        cols: &[
            ("Level", "/level"), ("XP", "/xp"), ("Health", "/curHp"), ("Attribute points", "/availableAttributePoints"),
            ("Skill points", "/availableSkillPoints"), ("Trait points", "/availableTraitPoints"), ("Kills", "/noOfKills"),
            ("Coordination", "/attributes/pair/=?key=coordination/value"), ("Luck", "/attributes/pair/=?key=luck/value"),
            ("Awareness", "/attributes/pair/=?key=awareness/value"), ("Strength", "/attributes/pair/=?key=strength/value"),
            ("Speed", "/attributes/pair/=?key=speed/value"), ("Intelligence", "/attributes/pair/=?key=intelligence/value"),
            ("Charisma", "/attributes/pair/=?key=charisma/value"),
        ],
        names: &[],
    }],
};

// ------------------------------------------------------------------ ATOM RPG

pub(super) const ATOM: Spec = Spec {
    name: "ATOM RPG",
    tab: "Party",
    accent: (150, 130, 80),
    kind: None,
    markers: &["/0/class", "/0/stats/xp", "/0/stats/level"],
    subtitle: tx("Character levels, experience, attributes, skills, and inventory."),
    place: tx("Save_N_v10.as in the game's save folder (the game's own packing is opened and closed for you; the character file player.dat is shown)."),
    note: tx("Rubles are the Money item in the player's inventory."),
    tiles: &[],
    sections: &[],
    lists: &[
        List { title: "Inventory (character 1)", path: "/0/inventory", shape: Shape::Array { id_key: "proto", qty_keys: &["count"], empty: &[] }, names: &[("Money", "Rubles")], max: None },
        List { title: "Inventory (character 2)", path: "/1/inventory", shape: Shape::Array { id_key: "proto", qty_keys: &["count"], empty: &[] }, names: &[("Money", "Rubles")], max: None },
        List { title: "Inventory (character 3)", path: "/2/inventory", shape: Shape::Array { id_key: "proto", qty_keys: &["count"], empty: &[] }, names: &[("Money", "Rubles")], max: None },
        List { title: "Inventory (character 4)", path: "/3/inventory", shape: Shape::Array { id_key: "proto", qty_keys: &["count"], empty: &[] }, names: &[("Money", "Rubles")], max: None },
        List { title: "Inventory (character 5)", path: "/4/inventory", shape: Shape::Array { id_key: "proto", qty_keys: &["count"], empty: &[] }, names: &[("Money", "Rubles")], max: None },
        List { title: "Inventory (character 6)", path: "/5/inventory", shape: Shape::Array { id_key: "proto", qty_keys: &["count"], empty: &[] }, names: &[("Money", "Rubles")], max: None },
    ],
    tables: &[Table {
        title: "Party",
        path: "",
        name: &["/character"],
        only: &[],
        cols: &[
            ("Level", "/stats/level"), ("XP", "/stats/xp"), ("Strength", "/stats/strength"), ("Perception", "/stats/perception"),
            ("Endurance", "/stats/endurance"), ("Charisma", "/stats/charisma"), ("Intelligence", "/stats/intelligence"),
            ("Agility", "/stats/agility"), ("Luck", "/stats/luck"), ("Skill points", "/stats/freeSkillPoints"),
            ("Stat points", "/stats/freeStatPoints"), ("Perk points", "/stats/freeSpecPoints"),
            ("Small Guns", "/stats/skills/SmallGuns"), ("Big Guns", "/stats/skills/BigGuns"), ("Automatic Firearms", "/stats/skills/AutomaticFirearms"), ("Unarmed", "/stats/skills/Unarmed"), ("Melee Weapons", "/stats/skills/MeleeWeapons"), ("Throwing", "/stats/skills/Throwing"), ("First Aid", "/stats/skills/FirstAid"), ("Crafting", "/stats/skills/Crafting"), ("Sneak", "/stats/skills/Sneak"), ("Lockpick", "/stats/skills/Lockpick"), ("Steal", "/stats/skills/Steal"), ("Alertness", "/stats/skills/Alertness"), ("Science", "/stats/skills/Science"), ("Speech", "/stats/skills/Speech"), ("Barter", "/stats/skills/Barter"), ("Gambling", "/stats/skills/Gambling"), ("Outdoorsman", "/stats/skills/Outdoorsman"),
        ],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Mortal Shell

pub(super) const MORTAL_SHELL: Spec = Spec {
    name: "Mortal Shell",
    tab: "Fallgrim",
    accent: (150, 140, 120),
    kind: Some("Unreal Engine save (ServerSaveGame_C)"),
    markers: &["/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/BoneShards"],
    subtitle: tx("Tar, shell points, max health, deaths, new game plus, Glimpses, and consumables."),
    place: tx("GPData_<slot>.sav in Documents\\My Games\\MortalShell\\Dungeonhaven\\Saved\\SaveGames."),
    note: tx("Tar is stored as BoneShards; the Storm Mode run keeps its own copy."),
    tiles: &[
        ("Tar", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/BoneShards"),
        ("Max health", "/SaveGameFile/PlayerMaxHealth_7_329129454F2E3E21AAC8A2A0554AEBE1"),
        ("Deaths", "/SaveGameFile/TotalPlayerDeaths_19_3F1ADF634C3F62BBD1BEC4B7DF4B0301"),
    ],
    sections: &[
        Section {
            title: "Tar and shell points",
            rows: &[
            ("Tar", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/BoneShards"),
            ("Tar gained in total", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/BoneShardsEverGained"),
            ("Tar lost on death", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/BoneShardsLost"),
            ("Balanced shell points", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/BalancedShellPoints"),
            ("Fluted shell points", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/FlutedShellPoints"),
            ("Heavy shell points", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/HeavyShellPoints"),
            ("Ninja shell points", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/NinjaShellPoints"),
            ("Hadern shell points", "/SaveGameFile/NamedInts_82_CB032F6F45A54ED7B3582AB3AF6AC3F2/HadernShellPoints"),
            ],
        },
        Section {
            title: "Character",
            rows: &[
            ("Max health", "/SaveGameFile/PlayerMaxHealth_7_329129454F2E3E21AAC8A2A0554AEBE1"),
            ("Deaths", "/SaveGameFile/TotalPlayerDeaths_19_3F1ADF634C3F62BBD1BEC4B7DF4B0301"),
            ("New Game+ level", "/SaveGameFile/NewGamePlusLevel_98_0DCE90C549CCEE82E941888FFD7D0984"),
            ("Death statue uses", "/SaveGameFile/PlayerDeathStatueUsedCounter_67_AB6D290345536982E2EB93B982821F1F"),
            ],
        },
        Section {
            title: "Storm Mode run",
            rows: &[
            ("Tar", "/StormModeSaveFile/NamedInts_StormMode_31_CF554F674F568B81370C968E9EF1459F/BoneShards"),
            ("Tar gained in total", "/StormModeSaveFile/NamedInts_StormMode_31_CF554F674F568B81370C968E9EF1459F/BoneShardsEverGained"),
            ("Glimpses", "/StormModeSaveFile/NamedInts_StormMode_31_CF554F674F568B81370C968E9EF1459F/StormModeGlimpses"),
            ("Glimpses gained in total", "/StormModeSaveFile/NamedInts_StormMode_31_CF554F674F568B81370C968E9EF1459F/StormModeGlimpsesEverGained"),
            ("Max health", "/StormModeSaveFile/MaxHealth_89_747BF7B7416D17384FCE89AC1280800B"),
            ("Deaths", "/StormModeSaveFile/NamedInts_StormMode_31_CF554F674F568B81370C968E9EF1459F/StormMode_TotalDeaths"),
            ],
        },
    ],
    lists: &[],
    tables: &[Table {
        title: "Items",
        path: "/SaveGameFile/InventoryItems_3_A146AD914BF14E66B6512E99EACB9BB1",
        name: &["/ID_35_21A6C172469948671FD3CB8A1BBED0DB"],
        cols: &[("Count", "/Amount_104_5BD0F40343BC83E7582405A59DEF24E8")],
        // Consumables, tar, effigies, tokens and the like by the game's item codes; key items,
        // weapons, boss glimpses and gear are left out.
        only: &[
            "Amulet_Revival",
            "Bell_Golden",
            "Bell_Scarlet",
            "Food_Baguette",
            "Food_Boiled_Frog",
            "food_boiled_frog",
            "Food_Mango",
            "Food_Small_Roasted_Rat",
            "Food_Spoiled",
            "Intuition_0",
            "Intuition_1",
            "Intuition_2",
            "Intuition_3",
            "Intuition_4",
            "Intuition_5",
            "Intuition_6",
            "Moonshine_Inferior",
            "Moonshine_Superior",
            "Mushroom_Brown",
            "Mushroom_Red",
            "Scripture_0",
            "Scripture_1",
            "Scripture_2",
            "Scripture_3",
            "Scripture_4",
            "Tainted_Nectar",
            "Tar_0",
            "Tar_1",
            "Tar_2",
            "Tar_3",
            "Tar_4",
            "Tar_5",
            "Tar_6",
            "Token_Mortal",
            "Token_Ornate",
            "Token_Spectral",
            "ammo_ballistazooka",
            "effigy_balanced",
            "effigy_fluted",
            "effigy_hadern",
            "effigy_heavy",
            "effigy_light",
        ],
        names: &[],
    }],
};

// ------------------------------------------------------------------ Mortal Shell II

pub(super) const MORTAL_SHELL_2: Spec = Spec {
    name: "Mortal Shell II",
    tab: "Harbinger",
    accent: (176, 120, 96),
    kind: Some("Unreal Engine save (SpartaSaveGame)"),
    markers: &["/SaveObjects/BP_SpartaPlayerSaveObject_C/CumulativeGold", "/SaveObjects/BP_SpartaPlayerSaveObject_C/DropItems"],
    subtitle: tx("Gold, Gloom, Glimpses, and lifetime totals."),
    place: tx("WorldState_<n>.sav in %LOCALAPPDATA%\\MortalShell2\\Saved\\SaveGames."),
    note: tx("Gold, Gloom and Glimpses held are stored with the items; the lifetime totals are kept separately, so change both together."),
    tiles: &[
        ("Gold", "/SaveObjects/BP_SpartaPlayerSaveObject_C/DropItems/~1Game~1Sparta~1Items~1Pickups~1ID_Gold.ID_Gold_C"),
        ("Gloom", "/SaveObjects/BP_SpartaPlayerSaveObject_C/DropItems/~1Game~1Sparta~1Items~1Pickups~1ID_Gloom.ID_Gloom_C"),
        ("Glimpses", "/SaveObjects/BP_SpartaPlayerSaveObject_C/DropItems/~1Game~1Sparta~1Items~1Pickups~1ID_Glimpses.ID_Glimpses_C"),
    ],
    sections: &[Section {
        title: "Totals",
        rows: &[
            ("Gold earned in total", "/SaveObjects/BP_SpartaPlayerSaveObject_C/CumulativeGold"),
            ("Gloom earned in total", "/SaveObjects/BP_SpartaPlayerSaveObject_C/CumulativeGloom"),
            ("Glimpses earned in total", "/SaveObjects/BP_SpartaPlayerSaveObject_C/CumulativeGlimpses"),
            ("Play time (seconds)", "/SaveObjects/BP_SpartaPlayerSaveObject_C/TotalPlayTimeSeconds"),
            ("Prologue finished", "/SaveObjects/BP_SpartaPlayerSaveObject_C/FinishedPrologue"),
        ],
    }],
    lists: &[List {
        title: "Items",
        path: "/SaveObjects/BP_SpartaPlayerSaveObject_C/DropItems",
        shape: Shape::Map,
        names: &[
            ("/Game/Sparta/Items/Pickups/ID_Gloom.ID_Gloom_C", "Gloom"),
            ("/Game/Sparta/Items/Pickups/ID_Gold.ID_Gold_C", "Gold"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Moonshine_Inferior.ID_PP_Moonshine_Inferior_C", "Inferior Moonshine"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_Tarforge_ForgeMode_Weapon.ID_Tarforge_ForgeMode_Weapon_C", "Tarforge: enhance weapons"),
            ("/Game/Sparta/Items/Pickups/ID_Glimpses.ID_Glimpses_C", "Glimpses"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Effigy_Burned.ID_PP_Effigy_Burned_C", "Burned Effigy"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_TFM_01_Ventrium.ID_TFM_01_Ventrium_C", "Ventrium"),
            ("/Game/Sparta/Items/Pickups/Core/ID_Ovum.ID_Ovum_C", "Ovum"),
            ("/Game/Sparta/Items/Map/ID_MapUnlock.ID_MapUnlock_C", "Map"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_TFM_03_Dorsalite.ID_TFM_03_Dorsalite_C", "Dorsalite"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_MartyrAsh.ID_PP_MartyrAsh_C", "Martyr Ash"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Bloodseed.ID_PP_Bloodseed_C", "Bloodseed"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Gear_Strange.ID_PP_Gear_Strange_C", "Strange Gear"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_HealingAmount.ID_PP_HealingAmount_C", "Healing Amount"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_HealingCharge.ID_PP_HealingCharge_C", "Healing Charge"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Mango.ID_PP_Mango_C", "Mango"),
            ("/Game/Sparta/Items/Pickups/ID_BagheadMoonshine.ID_BagheadMoonshine_C", "Baghead Moonshine"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Tarspore.ID_PP_Tarspore_C", "Tarspore"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_ParadoxicalScripture.ID_PP_ParadoxicalScripture_C", "Paradoxical Scripture"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_UniqueScripture.ID_PP_UniqueScripture_C", "Unique Scripture"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Mushroom_Weltcap.ID_PP_Mushroom_Weltcap_C", "Weltcap Mushroom"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Trollweed.ID_PP_Trollweed_C", "Trollweed"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Sheep.ID_PP_Sheep_C", "Sheep"),
            ("/Game/Sparta/Items/Pickups/PermProgression/ID/ID_PP_Grisha.ID_PP_Grisha_C", "Grisha"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_TFM_02_Laterite.ID_TFM_02_Laterite_C", "Laterite"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_TFM_04_Thoracium.ID_TFM_04_Thoracium_C", "Thoracium"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_TFM_05_Thoracium_Prime.ID_TFM_05_Thoracium_Prime_C", "Ossinite"),
            ("/Game/Sparta/Items/Pickups/Tardust/ID_Tarcore.ID_Tarcore_C", "Tarcore"),
            ("/Game/Sparta/Items/Pickups/ID_Common_Old_Artifact.ID_Common_Old_Artifact_C", "Devout's Chalice"),
            ("/Game/Sparta/Items/Pickups/ID_Rare_Old_Artifact.ID_Rare_Old_Artifact_C", "Coin of Mammon"),
            ("/Game/Sparta/Items/Pickups/ID_Ancient_Artifact.ID_Ancient_Artifact_C", "Ancient Artifact"),
            ("/Game/Sparta/Items/Pickups/ID_Epic_Old_Artifact.ID_Epic_Old_Artifact_C", "Winterglass Gem"),
            ("/Game/Sparta/Items/Pickups/ID_Artifact_MarshPearl.ID_Artifact_MarshPearl_C", "Marsh Pearl"),
            ("/Game/Sparta/Items/Pickups/ID_Legendary_Old_Artifact.ID_Legendary_Old_Artifact_C", "Muradean Tome"),
            ("/Game/Sparta/Items/Pickups/ID_Specimen.ID_Specimen_C", "Specimen"),
            ("/Game/Sparta/Items/Pickups/ID_MushroomVillageKey.ID_MushroomVillageKey_C", "Mushroom Village Key"),
            ("/Game/Sparta/Items/Pickups/ID_MissingLever.ID_MissingLever_C", "Missing Lever"),
            ("/Game/Sparta/Items/Pickups/ID_MissingCannonBall.ID_MissingCannonBall_C", "Missing Cannon Ball"),
            ("/Game/Sparta/Items/Pickups/ID_GraveyardCryptKey.ID_GraveyardCryptKey_C", "Graveyard Crypt Key"),
            ("/Game/Sparta/Items/Pickups/ID_GrishaCageKey.ID_GrishaCageKey_C", "Grisha Cage Key"),
            ("/Game/Sparta/Items/Pickups/ID_MemoryTiel_TheContract_Key.ID_MemoryTiel_TheContract_Key_C", "Memory Tiel The Contract Key"),
            ("/Game/Sparta/Items/Pickups/ID_KS_GenessaIncenseBurner.ID_KS_GenessaIncenseBurner_C", "Genessa's Incense Burner"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_Tarforge_ForgeMode_Sidearm.ID_Tarforge_ForgeMode_Sidearm_C", "Tarforge: enhance sidearms"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_Tarforge_SmeltMode.ID_Tarforge_SmeltMode_C", "Tarforge: smelting"),
            ("/Game/Sparta/Items/Pickups/Tarforge/ID_Tarforge_TarstoneMode.ID_Tarforge_TarstoneMode_C", "Tarforge: Tarstones"),
            ("/Game/Sparta/Items/Pickups/ID_Map_Weapon_ObsidianHammer.ID_Map_Weapon_ObsidianHammer_C", "Map: Obsidian Hammer"),
            ("/Game/Sparta/Items/Pickups/ID_Map_Weapon_GreatMartyrSword.ID_Map_Weapon_GreatMartyrSword_C", "Map: Great Martyr Sword"),
            ("/Game/Sparta/Items/Pickups/ID_Map_Weapon_AxeDagger.ID_Map_Weapon_AxeDagger_C", "Map: Axe Dagger"),
            ("/Game/Sparta/Items/Pickups/ID_Map_Weapon_BlackNeedle.ID_Map_Weapon_BlackNeedle_C", "Map: Black Needle"),
            ("/Game/Sparta/Items/Pickups/ID_GrimoriumObscurum.ID_GrimoriumObscurum_C", "Grimorium Obscurum"),
            ("/Game/Sparta/Items/Pickups/ID_FastTravel.ID_FastTravel_C", "Fast travel"),
            ("/Game/Sparta/Items/Pickups/ID_BlackMarrowKey.ID_BlackMarrowKey_C", "Black Marrow Key"),
            ("/Game/Sparta/Items/Pickups/ID_EndlessCore.ID_EndlessCore_C", "Endless Core"),
            ("/Game/Sparta/Items/Pickups/ID_VlasCageKey.ID_VlasCageKey_C", "Vlas Cage Key"),
            ("/Game/Sparta/Items/Pickups/ID_Artifact_FinalBoss.ID_Artifact_FinalBoss_C", "Artifact: Final Boss"),
            ("/Game/Sparta/Items/Pickups/ID_Artifact_TwinSesters.ID_Artifact_TwinSesters_C", "Artifact: Twin Sesters"),
            ("/Game/Sparta/Items/Pickups/ID_Artifact_Monolith.ID_Artifact_Monolith_C", "Artifact: Monolith"),
            ("/Game/Sparta/Items/Pickups/ID_Artifact_Offspring.ID_Artifact_Offspring_C", "Artifact: Offspring"),
            ("/Game/Sparta/Items/Pickups/ID_Artifact_ParasiteGolem.ID_Artifact_ParasiteGolem_C", "Artifact: Parasite Golem"),
            ("/Game/Sparta/Items/Pickups/ID_MethersFlesh.ID_MethersFlesh_C", "Mether's Flesh"),
            ("/Game/Sparta/Items/Pickups/ID_SacredGland_Fire.ID_SacredGland_Fire_C", "Sacred Gland Fire"),
            ("/Game/Sparta/Items/Pickups/ID_SacredGland_Cathedral.ID_SacredGland_Cathedral_C", "Sacred Gland Cathedral"),
            ("/Game/Sparta/Items/Pickups/ID_SacredGland_Snow.ID_SacredGland_Snow_C", "Sacred Gland Snow"),
            ("/Game/Sparta/Items/Pickups/ID_ThestusFlame.ID_ThestusFlame_C", "Thestus' Flame"),
            ("/Game/Sparta/Items/Pickups/ID_IceCrown.ID_IceCrown_C", "Ice Crown"),
            ("/Game/Sparta/Items/Pickups/ID_ElectricConduit.ID_ElectricConduit_C", "Electric Conduit"),
            ("/Game/Sparta/Items/Pickups/ID_VratkoFeetPic_01.ID_VratkoFeetPic_01_C", "Vratko Feet Pic 01"),
            ("/Game/Sparta/Items/Pickups/ID_VratkoFeetPic_02.ID_VratkoFeetPic_02_C", "Vratko Feet Pic 02"),
            ("/Game/Sparta/Items/Pickups/ID_VratkoFeetPic_03.ID_VratkoFeetPic_03_C", "Vratko Feet Pic 03"),
            ("/Game/Sparta/Items/Pickups/ID_VratkoFeetPic_04.ID_VratkoFeetPic_04_C", "Vratko Feet Pic 04"),
            ("/Game/Sparta/Items/Pickups/ID_VratkoFeetPic_05.ID_VratkoFeetPic_05_C", "Vratko Feet Pic 05"),
            ("/Game/Sparta/Items/Pickups/ID_VratkoFeetPic_06.ID_VratkoFeetPic_06_C", "Vratko Feet Pic 06"),
        ],
        max: None,
    }],
    tables: &[],
};

// ------------------------------------------------------------------ theHunter: Call of the Wild

pub(super) const COTW: Spec = Spec {
    name: "theHunter: Call of the Wild",
    tab: "Hunter",
    accent: (200, 150, 60),
    kind: Some(crate::fmt::adf::KIND),
    markers: &["/Hunter/Cash"],
    subtitle: tx("Money, level, experience, skill points, and perk points."),
    place: tx("thp_player_profile_adf in your Saves folder (each slot folder keeps its own copy)."),
    note: tx("Skill points already spent are stored per skill tree and are not shown."),
    tiles: &[("Cash", "/Hunter/Cash"), ("Level", "/Hunter/Level"), ("XP", "/Hunter/XP")],
    sections: &[Section { title: "Points", rows: &[("Skill points", "/Hunter/Skill points"), ("Perk points", "/Hunter/Perk points")] }],
    lists: &[],
    tables: &[],
};

/// The animals of one reserve; `cotw.rs` draws the herds.
pub(super) const COTW_ANIMALS: Spec = Spec {
    name: "theHunter: Call of the Wild",
    tab: "Reserve",
    accent: (200, 150, 60),
    kind: Some(crate::fmt::adf_pop::KIND),
    markers: &["/Reserve/Animals"],
    subtitle: tx("Every animal with its weight, trophy score and medal, and the hunting pressure on the map."),
    place: tx("animal_population_0 and the files after it in your Saves folder, one for each reserve."),
    note: "",
    tiles: &[("Animals", "/Reserve/Animals"), ("Species", "/Reserve/Species"), ("Spots under hunting pressure", "/Reserve/Spots under hunting pressure")],
    sections: &[],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ BeamNG.drive

pub(super) const BEAMNG: Spec = Spec {
    name: "BeamNG.drive",
    tab: "Career",
    accent: (240, 120, 30),
    kind: None,
    markers: &["/money/value", "/beamXP/value"],
    subtitle: tx("Money, experience, skills, and reputation."),
    place: tx("career/playerAttributes.json inside a career save slot's newest autosave folder (the game loads the newest of its rotating autosaves, so edit that one)."),
    note: tx("With the RLS Career Overhaul mod, money above what career/attributeLog.json adds up to is cut back when the game loads."),
    tiles: &[("Money", "/money/value"), ("BeamXP", "/beamXP/value")],
    sections: &[],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ The Forest

pub(super) const FOREST: Spec = Spec {
    name: "The Forest",
    tab: "Survivor",
    accent: (90, 140, 70),
    kind: Some(crate::fmt::forest::KIND),
    markers: &["/Inventory"],
    subtitle: tx("Health, stamina, energy, hunger, thirst, sanity, strength, and items."),
    place: tx("The __RESUME__ file of a single-player or multiplayer slot."),
    note: tx("Set an amount under Add items to carry something new; story items aren't listed."),
    tiles: &[("Health", "/Survivor/Health"), ("Stamina", "/Survivor/Stamina"), ("Energy", "/Survivor/Energy")],
    sections: &[Section {
        title: "Survivor",
        rows: &[
            ("Fullness (%)", "/Survivor/Fullness (%)"),
            ("Thirst (%)", "/Survivor/Thirst (%)"),
            ("Sanity", "/Survivor/Sanity"),
            ("Strength", "/Survivor/Strength"),
            ("Flashlight battery", "/Survivor/Flashlight battery"),
            ("Chainsaw fuel", "/Survivor/Chainsaw fuel"),
        ],
    }],
    lists: &[List {
        title: "Inventory",
        path: "/Inventory",
        shape: Shape::Records { qty_key: "Amount" },
        names: &[],
        max: Some(Max {
            ids: &["Rock", "Stick", "Skull", "Rope", "Bone", "Lizard Skin", "Deer Skin", "Boar Skin", "Raccoon Skin", "Rabbit Fur", "Circuit Board"],
            cap: 10,
            caps: &[("Rock", 5), ("Skull", 4), ("Rope", 4), ("Bone", 15), ("Circuit Board", 5)],
            estimate: false,
            label: "", about: "Raises rocks, sticks, skulls, rope, bones, skins, rabbit fur and circuit boards to the limit the game stores for each in the save. Items with no limit (cloth, leaves, feathers, teeth, sap, tape), tools, weapons, food and story items are left alone.",
        }),
    }, List {
        title: "Add items",
        path: "/Add items",
        shape: Shape::Map,
        names: &[],
        max: None,
    }],
    tables: &[],
};

// ------------------------------------------------------------------ Yakuza 3, 4 and 5 Remastered

pub(super) const YAKUZA3: Spec = Spec {
    name: "Yakuza 3 Remastered",
    tab: "Kiryu",
    accent: (200, 150, 40),
    kind: Some(crate::fmt::yakuza_old::KIND_Y3),
    markers: &["/Kiryu/Money"],
    subtitle: tx("Kiryu's money, the hostess club's money and his experience."),
    place: tx("savegameN.sav in the Steam remote folder."),
    note: "",
    tiles: &[("Money", "/Kiryu/Money"), ("Club money", "/Kiryu/Club money"), ("Experience in hand", "/Kiryu/Experience in hand")],
    sections: &[Section {
        title: "Kiryu",
        rows: &[("Money", "/Kiryu/Money"), ("Club money", "/Kiryu/Club money"), ("Casino chips", "/Kiryu/Casino chips"), ("Wooden tags", "/Kiryu/Wooden tags"), ("Total experience", "/Kiryu/Total experience"), ("Experience in hand", "/Kiryu/Experience in hand")],
    }],
    lists: &[],
    tables: &[],
};

pub(super) const YAKUZA4: Spec = Spec {
    name: "Yakuza 4 Remastered",
    tab: "Characters",
    accent: (200, 150, 40),
    kind: Some(crate::fmt::yakuza_old::KIND_Y4),
    markers: &["/Kiryu/Money"],
    subtitle: tx("Each of the four playable characters' money, experience, skill orbs and eco points."),
    place: tx("savegameN.sav in the Steam remote folder."),
    note: tx("Each of the four playable characters keeps their own money, experience, skill orbs and eco points."),
    tiles: &[("Akiyama's money", "/Akiyama/Money"), ("Saejima's money", "/Saejima/Money"), ("Tanimura's money", "/Tanimura/Money"), ("Kiryu's money", "/Kiryu/Money")],
    sections: &[
        Section {
            title: "Akiyama",
            rows: &[("Money", "/Akiyama/Money"), ("Experience", "/Akiyama/Experience"), ("Experience to next level", "/Akiyama/Experience to next level"), ("Skill orbs", "/Akiyama/Skill orbs"), ("Eco points", "/Akiyama/Eco points")],
        },
        Section {
            title: "Saejima",
            rows: &[("Money", "/Saejima/Money"), ("Experience", "/Saejima/Experience"), ("Experience to next level", "/Saejima/Experience to next level"), ("Skill orbs", "/Saejima/Skill orbs"), ("Eco points", "/Saejima/Eco points")],
        },
        Section {
            title: "Tanimura",
            rows: &[("Money", "/Tanimura/Money"), ("Experience", "/Tanimura/Experience"), ("Experience to next level", "/Tanimura/Experience to next level"), ("Skill orbs", "/Tanimura/Skill orbs"), ("Eco points", "/Tanimura/Eco points")],
        },
        Section {
            title: "Kiryu",
            rows: &[("Money", "/Kiryu/Money"), ("Experience", "/Kiryu/Experience"), ("Experience to next level", "/Kiryu/Experience to next level"), ("Skill orbs", "/Kiryu/Skill orbs"), ("Eco points", "/Kiryu/Eco points")],
        },
    ],
    lists: &[],
    tables: &[],
};

pub(super) const YAKUZA5: Spec = Spec {
    name: "Yakuza 5 Remastered",
    tab: "Characters",
    accent: (200, 150, 40),
    kind: Some(crate::fmt::yakuza_old::KIND_Y5),
    markers: &["/Haruka/Money"],
    subtitle: tx("Money, experience and skill orbs for each of the five playable characters."),
    place: tx("SAVEGAMEN.sav in the Steam remote folder."),
    note: tx("Each of the five playable characters keeps their own money, experience and skill orbs."),
    tiles: &[
        ("Kiryu's money", "/Kiryu/Money"),
        ("Saejima's money", "/Saejima/Money"),
        ("Akiyama's money", "/Akiyama/Money"),
        ("Shinada's money", "/Shinada/Money"),
        ("Haruka's money", "/Haruka/Money"),
    ],
    sections: &[
        Section {
            title: "Kiryu",
            rows: &[("Money", "/Kiryu/Money"), ("Experience", "/Kiryu/Experience"), ("Experience to next level", "/Kiryu/Experience to next level"), ("Skill orbs", "/Kiryu/Skill orbs")],
        },
        Section {
            title: "Saejima",
            rows: &[("Money", "/Saejima/Money"), ("Experience", "/Saejima/Experience"), ("Experience to next level", "/Saejima/Experience to next level"), ("Skill orbs", "/Saejima/Skill orbs")],
        },
        Section {
            title: "Akiyama",
            rows: &[("Money", "/Akiyama/Money"), ("Experience", "/Akiyama/Experience"), ("Experience to next level", "/Akiyama/Experience to next level"), ("Skill orbs", "/Akiyama/Skill orbs")],
        },
        Section {
            title: "Shinada",
            rows: &[("Money", "/Shinada/Money"), ("Experience", "/Shinada/Experience"), ("Experience to next level", "/Shinada/Experience to next level"), ("Skill orbs", "/Shinada/Skill orbs")],
        },
        Section {
            title: "Haruka",
            rows: &[("Money", "/Haruka/Money"), ("Experience", "/Haruka/Experience"), ("Experience to next level", "/Haruka/Experience to next level"), ("Skill orbs", "/Haruka/Skill orbs")],
        }
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Like a Dragon: Ishin!

pub(super) const ISHIN: Spec = Spec {
    name: "Like a Dragon: Ishin!",
    tab: "Items",
    accent: (190, 40, 50),
    kind: Some(crate::fmt::ishin::KIND),
    markers: &["/Materials", "/Valuables"],
    subtitle: tx("Food, materials, Virtue, ammo, and experience."),
    place: tx("data.sav in %APPDATA%\\Sega\\LikeADragonIshin."),
    note: "",
    tiles: &[("Virtue", "/Valuables/Virtue"), ("Wooden tags", "/Valuables/Wooden Tags"), ("Prize tickets", "/Valuables/Prize Tickets")],
    sections: &[
        Section {
            title: "Valuables",
            rows: &[
                ("Virtue", "/Valuables/Virtue"),
                ("Wooden tags", "/Valuables/Wooden Tags"),
                ("Mahjong sticks", "/Valuables/Mahjong Sticks"),
                ("Shogi points", "/Valuables/Shogi Points"),
                ("Prize tickets", "/Valuables/Prize Tickets"),
            ],
        },
        Section {
            title: "Style experience",
            rows: &[("Swordsman", "/Style experience/Swordsman"), ("Gunman", "/Style experience/Gunman"), ("Wild Dancer", "/Style experience/Wild Dancer"), ("Brawler", "/Style experience/Brawler")],
        },
        Section { title: "Orbs", rows: &[("Swordsman", "/Orbs/Swordsman"), ("Gunman", "/Orbs/Gunman"), ("Wild Dancer", "/Orbs/Wild Dancer"), ("Brawler", "/Orbs/Brawler"), ("Training", "/Orbs/Training")] },
    ],
    lists: &[
        List {
            title: "Crafting materials",
            path: "/Materials",
            shape: Shape::Map,
            names: &[],
            max: Some(Max {
                ids: crate::fmt::ishin::MATERIAL_NAMES,
                cap: 999,
                caps: &[],
                estimate: false,
                label: "", about: "Raises every crafting and upgrade material you already have to 999, the game's stack limit. Food, seafood, ammunition and the valuables are left alone.",
            }),
        },
        List { title: "Food", path: "/Food", shape: Shape::Map, names: &[], max: None },
        List { title: "Seafood", path: "/Seafood", shape: Shape::Map, names: &[], max: None },
        List { title: "Ammunition", path: "/Ammo", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ Salt and Sanctuary

pub(super) const SALT: Spec = Spec {
    name: "Salt and Sanctuary",
    tab: "Character",
    accent: (196, 180, 150),
    kind: Some(crate::fmt::saltsanc::KIND),
    markers: &["/Character/Salt", "/Character/Gold"],
    subtitle: tx("Level, salt, gold, kills, deaths, corruption, new game plus, creed, and devotion."),
    place: tx("datN.slv in the game's savedata folder (one file per character)."),
    note: tx("Devotion runs from 0 to 7, and -1 means you left that creed."),
    tiles: &[("Salt", "/Character/Salt"), ("Gold", "/Character/Gold"), ("Level", "/Character/Level")],
    sections: &[Section {
        title: "Character",
        rows: &[
            ("Level", "/Character/Level"), ("Salt", "/Character/Salt"), ("Gold", "/Character/Gold"), ("Kills", "/Character/Kills"),
            ("Deaths", "/Character/Deaths"), ("Sanctuary rests", "/Character/Sanctuary rests"), ("Corruption", "/Character/Corruption"),
            ("Playthrough (0 = first)", "/Character/Playthrough"), ("Creed", "/Character/Creed"),
        ],
    }, Section {
        title: "Creed standing",
        rows: &[
            ("The Iron Ones", "/Creed standing/The Iron Ones"),
            ("Devara's Light", "/Creed standing/Devara's Light"),
            ("The Three", "/Creed standing/The Three"),
            ("The Stone Roots", "/Creed standing/The Stone Roots"),
            ("Order of the Betrayer", "/Creed standing/Order of the Betrayer"),
            ("The House of Splendor", "/Creed standing/The House of Splendor"),
            ("Keepers of Fire and Sky", "/Creed standing/Keepers of Fire and Sky"),
        ],
    }, Section {
        title: "Creed devotion",
        rows: &[
            ("The Iron Ones", "/Creed devotion/The Iron Ones"),
            ("Devara's Light", "/Creed devotion/Devara's Light"),
            ("The Three", "/Creed devotion/The Three"),
            ("The Stone Roots", "/Creed devotion/The Stone Roots"),
            ("Order of the Betrayer", "/Creed devotion/Order of the Betrayer"),
            ("The House of Splendor", "/Creed devotion/The House of Splendor"),
            ("Keepers of Fire and Sky", "/Creed devotion/Keepers of Fire and Sky"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Drakensang

pub(super) const DRAKENSANG: Spec = Spec {
    name: "Drakensang",
    tab: "Heroes",
    accent: (176, 120, 70),
    kind: Some("SQLite database"),
    markers: &["/_Instance_PC/0/Stufe", "/_Instance_PC/0/UpgradeXP"],
    subtitle: tx("Hero levels, adventure points, life, endurance, astral energy, attributes, and talents."),
    place: tx("savegame.dsa in a savegame_N folder."),
    note: tx("Adventure points to spend are in \"Spendable AP\"; a talent at -500 hasn't been learned."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[Table {
        title: "Heroes",
        path: "/_Instance_PC",
        name: &["/Name"],
        only: &[],
        cols: &[
            ("Party slot", "/PartySlotId"), ("Level", "/Stufe"), ("AP earned", "/XP"), ("Spendable AP", "/UpgradeXP"),
            // What the hero has left; the most of each (LEmax, AUmax, AEmax) is another column of the row.
            ("Life now", "/LE"), ("Endurance now", "/AU"), ("Astral energy now", "/AE"),
            ("Courage", "/MU"), ("Cleverness", "/KL"), ("Intuition", "/IN"), ("Charisma", "/CH"),
            ("Dexterity", "/FF"), ("Agility", "/GE"), ("Constitution", "/KO"), ("Strength", "/KK"),
            ("Crossbows", "/TaArmbrust"), ("Daggers", "/TaDolche"), ("Fencing weapons", "/TaFechtwaffen"), ("Blunt weapons", "/TaHiebwaffen"), ("Sabers", "/TaSaebel"), ("Swords", "/TaSchwerter"), ("Spears", "/TaSpeere"), ("Staves", "/TaStaebe"), ("Two-handed blunt weapons", "/TaZwHiebwaffen"), ("Two-handed swords", "/TaZwSchwerter"), ("Brawling", "/TaRaufen"), ("Bows", "/TaBogen"), ("Throwing weapons", "/TaWurfwaffen"), ("Sneak", "/TaSchleichen"), ("Self-control", "/TaSelbstbeherrschung"), ("Perception", "/TaSinnenschaerfe"), ("Pickpocket", "/TaTaschendiebstahl"), ("Dwarfnose", "/TaZwergennase"), ("Set traps", "/TaFallenstellen"), ("Plant lore", "/TaPflanzenkunde"), ("Animal lore", "/TaTierkunde"), ("Survival", "/TaWildnisleben"), ("Arcane lore", "/TaMagiekunde"), ("Treat wounds", "/TaHeilkundeWunden"), ("Treat poison", "/TaHeilkundeGift"), ("Streetwise", "/TaGassenwissen"), ("Alchemy", "/TaAlchimie"), ("Bowmaking", "/TaBogenbau"), ("Blacksmithing", "/TaSchmieden"), ("Disarm traps", "/TaFallenEntschaerfen"), ("Pick locks", "/TaSchloesser"), ("Haggle", "/TaFeilschen"), ("Etiquette", "/TaEtikette"), ("Intimidate", "/TaEinschuechtern"), ("Seduce", "/TaBetoeren"), ("Fast talk", "/TaUeberreden"), ("Human nature", "/TaMenschenkenntnis"),
        ],
        names: &[("pc_buddy_halbelfe", "Half-elf"), ("pc_buddy_magier", "Mage"), ("pc_cuano", "Cuano"), ("pc_forgrimm", "Forgrimm"), ("pc_ardo", "Ardo"), ("pc_rhulana", "Rhulana"), ("pc_dranor", "Dranor"), ("pc_traldar", "Traldar"), ("pc_gladys", "Gladys")],
    }],
};

// ------------------------------------------------------------------ Alpha Protocol

pub(super) const ALPHA: Spec = Spec {
    name: "Alpha Protocol",
    tab: "Agent",
    accent: (170, 150, 110),
    kind: Some(crate::fmt::alphaprotocol::KIND),
    markers: &["/Agent/Money", "/Agent/PlayerLevel"],
    subtitle: tx("Money, experience, skill points, skill ranks, ammunition and gadgets."),
    place: tx("A checkpoint .sav from Documents\\Alpha Protocol\\Checkpoints."),
    note: "",
    tiles: &[("Money", "/Agent/Money"), ("Level", "/Agent/PlayerLevel"), ("Skill points", "/Agent/AdvancementPoints")],
    sections: &[Section {
        title: "Agent",
        rows: &[
            ("Level", "/Agent/PlayerLevel"), ("Experience", "/Agent/ExperiencePoints"), ("Experience (total)", "/Agent/ExperiencePointsTotal"),
            ("Skill points to spend", "/Agent/AdvancementPoints"), ("Skill points (total)", "/Agent/AdvancementPointsTotal"), ("Money", "/Agent/Money"),
        ],
    }],
    lists: &[
        List { title: "Skills", path: "/Skills", shape: Shape::Map, names: &[], max: None },
        List { title: "Ammunition carried", path: "/Ammunition", shape: Shape::Map, names: &[], max: None },
        List { title: "Ammunition in the safehouse locker", path: "/Locker", shape: Shape::Map, names: &[], max: None },
        List { title: "Gadgets carried", path: "/Gadget slots", shape: Shape::Map, names: &[], max: None },
        List { title: "Gadgets in stock", path: "/Gadgets", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ Tyranny

pub(super) const TYRANNY: Spec = Spec {
    name: "Tyranny",
    tab: "Party",
    accent: (190, 90, 60),
    kind: Some(crate::fmt::obsidian::KIND),
    markers: &["/Party/Money", "/Characters"],
    subtitle: tx("Money, camping supplies, and each character's experience, attributes, skill points and skills."),
    place: tx("A .savegame from Saved Games\\Tyranny."),
    note: "",
    tiles: &[("Money", "/Party/Money"), ("Camping supplies", "/Party/Camping supplies")],
    sections: &[],
    lists: &[],
    tables: &[Table {
        title: "Characters",
        path: "/Characters",
        name: &["/Name"],
        only: &[],
        cols: &[
            ("Experience", "/Experience"), ("Attribute pts", "/AttributePoints"), ("Talent pts", "/TalentPoints"),
            ("Resolve", "/Resolve"), ("Might", "/Might"), ("Finesse", "/Finesse"), ("Quickness", "/Quickness"), ("Wits", "/Wits"), ("Vitality", "/Vitality"),
            ("Lore", "/LoreSkill"), ("Athletics", "/AthleticsSkill"), ("Stealth", "/StealthSkill"), ("Mechanics", "/MechanicsSkill"),
            ("One-handed", "/OneHandedSkill"), ("Dual wield", "/DualWieldSkill"), ("Two-handed", "/TwoHandedSkill"), ("Staves", "/StaffSkill"),
            ("Unarmed", "/UnarmedSkill"), ("Bows", "/BowsSkill"), ("Magical weapons", "/MagicalWeaponSkill"),
            ("Light armor", "/LightArmorSkill"), ("Heavy armor", "/HeavyArmorSkill"), ("Parry", "/ParrySkill"), ("Dodge", "/DodgeSkill"),
            ("Engagement", "/EngagementSkill"), ("Protection", "/ProtectionSkill"),
        ],
        names: &[("Player_NewCharacter(Clone)_0", "Player character"), ("Comp_Historian", "Lantry"), ("Comp_RangedMagic", "Eb")],
    }],
};

// ------------------------------------------------------------------ Star Wars Jedi: Fallen Order

pub(super) const JEDI_FO: Spec = Spec {
    name: "Star Wars Jedi: Fallen Order / Survivor",
    tab: "Cal Kestis",
    accent: (60, 150, 220),
    kind: Some(crate::fmt::jedi::KIND),
    markers: &["/Skill points/Unspent skill points"],
    subtitle: tx("Skill points, health upgrades, force upgrades, stims, and deaths."),
    place: tx("SaveGame00.sav and on, one file for each journey."),
    note: "",
    tiles: &[("Unspent skill points", "/Skill points/Unspent skill points"), ("Stims", "/Health and Force/Stims carried"), ("Deaths", "/Progress/Deaths")],
    sections: &[
        Section {
            title: "Skill points",
            rows: &[
                ("Unspent skill points", "/Skill points/Unspent skill points"), ("Total skill points earned", "/Skill points/Total skill points earned"),
                ("XP collected toward the next point", "/Skill points/XP collected toward the next point"),
            ],
        },
        Section {
            title: "Health and Force",
            rows: &[
                ("Stims carried", "/Health and Force/Stims carried"), ("Stim capacity", "/Health and Force/Stim capacity"),
                ("Health upgrades found", "/Health and Force/Health upgrades found"), ("Force upgrades found", "/Health and Force/Force upgrades found"),
                ("Health upgrade fragments", "/Health and Force/Health upgrade fragments"), ("Force upgrade fragments", "/Health and Force/Force upgrade fragments"),
                ("Stim canisters found", "/Health and Force/Stim canisters found"), ("Perk slots found", "/Health and Force/Perk slots found"),
            ],
        },
        Section {
            title: "Progress",
            rows: &[
                ("Secrets collected", "/Progress/Secrets collected"), ("Secrets in the game", "/Progress/Secrets in the game"),
                ("Map sections explored", "/Progress/Map sections explored"), ("Map sections in the game", "/Progress/Map sections in the game"),
                ("Deaths", "/Progress/Deaths"), ("Revives used", "/Progress/Revives used"),
            ],
        },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Saints Row: The Third

pub(super) const SR3: Spec = Spec {
    name: "Saints Row: The Third (and Remastered)",
    tab: "Boss",
    accent: (150, 60, 190),
    kind: Some(crate::fmt::sr3::KIND),
    markers: &["/Player/Cash (in cents)"],
    subtitle: tx("Cash and the crib stash (in cents), respect level and respect, stunt jumps, barnstorms and difficulty."),
    place: tx("sr3save_NN.sr3s_pc."),
    note: tx("Cash is kept in cents."),
    tiles: &[("Cash (in cents)", "/Player/Cash (in cents)"), ("Respect level", "/Player/Respect level"), ("Crib stash (in cents)", "/Player/Crib money stash (in cents)")],
    sections: &[
        Section {
            title: "Player",
            rows: &[
                ("Cash (in cents)", "/Player/Cash (in cents)"), ("Crib money stash (in cents)", "/Player/Crib money stash (in cents)"),
                ("Respect level", "/Player/Respect level"), ("Respect in this level", "/Player/Respect in this level"), ("Total respect", "/Player/Total respect"),
            ],
        },
        Section { title: "Statistics", rows: &[("Barnstorms found", "/Statistics/Barnstorms found"), ("Stunt jumps found", "/Statistics/Stunt jumps found")] },
        Section { title: "Game", rows: &[("Difficulty index (0 to 2)", "/Game/Difficulty index")] },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Saints Row IV

pub(super) const SR4: Spec = Spec {
    name: "Saints Row IV",
    tab: "President",
    accent: (120, 70, 200),
    kind: Some(crate::fmt::sr4::KIND),
    markers: &["/Player/Cash (in cents)"],
    subtitle: tx("Cash (in cents), data clusters, respect level and respect."),
    place: tx("sr4save_N.sr4s_pc / sr3save_NN.sr3s_pc."),
    note: tx("Cash is kept in cents."),
    tiles: &[("Cash (in cents)", "/Player/Cash (in cents)"), ("Data clusters", "/Player/Data clusters"), ("Respect level", "/Player/Respect level")],
    sections: &[Section {
        title: "Player",
        rows: &[
            ("Cash (in cents)", "/Player/Cash (in cents)"), ("Data clusters", "/Player/Data clusters"),
            ("Respect level (from 0)", "/Player/Respect level"), ("Respect in this level", "/Player/Respect in this level"), ("Total respect", "/Player/Total respect"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Watch Dogs 2

pub(super) const WD2: Spec = Spec {
    name: "Watch Dogs 2",
    tab: "Marcus",
    accent: (230, 60, 110),
    kind: Some(crate::fmt::wd2::KIND),
    markers: &[],
    subtitle: tx("Money, followers, research points, and lifetime totals."),
    place: tx("Numbered .save files in the Ubisoft Connect save folder (2688 or 3619)."),
    note: "",
    tiles: &[("Money", "/Player/Money"), ("Followers", "/Player/Followers"), ("Research points", "/Player/Research points")],
    sections: &[
        Section { title: "Player", rows: &[("Money", "/Player/Money"), ("Followers", "/Player/Followers"), ("Research points", "/Player/Research points")] },
        Section { title: "Totals", rows: &[("Money earned in total", "/Totals/Money earned in total"), ("Followers gained in total", "/Totals/Followers gained in total")] },
    ],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Fable: The Lost Chapters

pub(super) const FABLE: Spec = Spec {
    name: "Fable: The Lost Chapters",
    tab: "Albion",
    accent: (170, 130, 60),
    kind: Some(crate::fmt::fable::KIND),
    markers: &["/Hero/Gold"],
    subtitle: tx("Gold, morality, renown, age, and experience."),
    place: tx("AutoSave or a Manual - Save file in Documents\\My Games\\Fable\\Saves\\<hero name>."),
    note: tx("Morality runs from evil (negative) to good (positive); the game keeps it within its own limits. Renown is the renown earned, which the renown level follows: change both together."),
    tiles: &[("Gold", "/Hero/Gold"), ("Morality", "/Hero/Morality"), ("Renown level", "/Hero/Renown level")],
    sections: &[Section { title: "Hero", rows: &[("Gold", "/Hero/Gold"), ("Morality", "/Hero/Morality"), ("Renown level", "/Hero/Renown level"), ("Renown", "/Hero/Renown"), ("Age", "/Hero/Age")] }, Section { title: "Experience", rows: &[("General experience", "/Hero/General experience"), ("Strength experience", "/Hero/Strength experience"), ("Skill experience", "/Hero/Skill experience"), ("Will experience", "/Hero/Will experience")] }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Wandering Sword

pub(super) const WANDERING_SWORD: Spec = Spec {
    name: "Wandering Sword",
    tab: "Jianghu",
    accent: (176, 64, 48),
    kind: Some("Unreal Engine save (JHSaveGame)"),
    markers: &["/Money", "/MapName"],
    subtitle: tx("Your money and play time."),
    place: tx("<n>.sav, one file per save."),
    note: "",
    tiles: &[("Money", "/Money")],
    sections: &[Section {
        title: "Saved game",
        rows: &[
            ("Money", "/Money"),
            ("Play time (seconds)", "/SaveGameTime"), ("Difficulty", "/DifficultyMode"),
        ],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Stellar Blade

pub(super) const STELLAR_BLADE: Spec = Spec {
    name: "Stellar Blade",
    tab: "Eve",
    accent: (200, 205, 220),
    kind: Some("Unreal Engine save (SBSaveGame)"),
    markers: &["/DataMap_SBActor/PlayerActor/HP", "/DataMap_SBItem/Item/Inventory"],
    subtitle: tx("Health, shield, level, experience, skill points, play time, difficulty, and items."),
    place: tx("StellarBladeSave00.sav in %LOCALAPPDATA%\\SB\\Saved\\SaveGames\\<Steam id>."),
    note: "",
    tiles: &[("Skill points", "/DataMap_SBActor/PlayerActor/SP"), ("Level", "/DataMap_SBActor/PlayerActor/SPLevel"), ("Beta gauge", "/DataMap_SBActor/PlayerActor/BetaGauge")],
    sections: &[
        Section {
            title: "Eve",
            rows: &[
                ("Health", "/DataMap_SBActor/PlayerActor/HP"), ("Shield", "/DataMap_SBActor/PlayerActor/Shield"),
                ("Stamina", "/DataMap_SBActor/PlayerActor/Stamina"), ("Beta gauge", "/DataMap_SBActor/PlayerActor/BetaGauge"),
                ("Burst gauge", "/DataMap_SBActor/PlayerActor/BurstGauge"), ("Tachy gauge", "/DataMap_SBActor/PlayerActor/TachyGauge"),
                ("Skill points", "/DataMap_SBActor/PlayerActor/SP"), ("Level", "/DataMap_SBActor/PlayerActor/SPLevel"),
                ("Experience", "/DataMap_SBActor/PlayerActor/SPExp"),
            ],
        },
        Section {
            title: "Game",
            rows: &[
                ("Play time (seconds)", "/DataMap_int32/PlayTime"), ("Difficulty setting", "/DataMap_int32/GameDifficulty"),
                ("New Game+ playthroughs", "/DataMap_int32/NewGamePlusPlayCount"), ("Current map", "/DataMap_FString/MapName"),
            ],
        },
    ],
    lists: &[List {
        title: "Inventory",
        path: "/DataMap_SBItem/Item/Inventory",
        shape: Shape::Array { id_key: "/ItemInstance/ItemAlias", qty_keys: &["/ItemInstance/ItemCount", "/ItemInstance/ItemChargeCount"], empty: &[] },
        names: crate::fmt::gvas_items::STELLAR_BLADE,
        max: Some(Max {
            ids: &["LowDensityWafer", "HighDensityWafer", "2DQuantumWafer", "PolymerOrganicFilm", "ElastomerFiber", "ECelluloseRayon"],
            cap: 1000,
            caps: &[],
            estimate: false,
            label: "", about: "Raises the six nano-element and polymer crafting materials you already have to 1,000, the stack size the game's materials database lists. Gold, cores, bait, grenades, potions, gear and key items are left alone.",
        }),
    }],
    tables: &[],
};

// ------------------------------------------------------------------ Pragmata

pub(super) const PRAGMATA_ITEMS: &[(&str, &str)] = &[
    ("37185847", "It00043"), ("60698712", "It10016"), ("179699175", "It00020"), ("187746965", "It00034"), ("410847773",
    "It00052"), ("456045304", "It00060"), ("477967137", "It32010"), ("546576816", "It10020"), ("558265447", "It30002"),
    ("594303752", "It50000"), ("619773764", "It32001"), ("659273485", "It31015"), ("662500995", "It32003"), ("663376744",
    "It00026"), ("701076331", "It00035"), ("725482672", "It50020"), ("772735750", "It00054"), ("827358611", "It32102"),
    ("890096294", "It31003"), ("902949829", "It32005"), ("972633138", "It31005"), ("1010019990", "It10025"), ("1049082274",
    "It31001"), ("1123299822", "It10017"), ("1179591319", "It00021"), ("1247845661", "It00032"), ("1273641536", "It32004"),
    ("1363364141", "It50010"), ("1449550544", "It10010"), ("1566293329", "It32002"), ("1591402201", "It10013"), ("1629885634",
    "It31018"), ("1650242729", "It10023"), ("1669182627", "It30006"), ("1764290202", "It00042"), ("1786547206", "It00053"),
    ("1802091743", "It00041"), ("1852445624", "It00022"), ("1855745451", "It31012"), ("1883713603", "It00027"), ("1887847758",
    "It30004"), ("1931569026", "It00062"), ("1942031930", "It30000"), ("1951767408", "It10019"), ("1966150077", "It10018"),
    ("1984889503", "It00033"), ("2009356002", "It31017"), ("2037365272", "It32007"), ("2041150774", "It31002"), ("2074518467",
    "It00023"), ("2107318115", "It00036"), ("2142691531", "It10000"), ("2202646009", "It00028"), ("2214733431", "It31016"),
    ("2227368435", "It00025"), ("2429803748", "It00051"), ("2577669408", "It32000"), ("2658089936", "It32200"), ("2716541145",
    "It10012"), ("2817286685", "It10011"), ("2819440956", "It31007"), ("2838867836", "It32006"), ("2863592220", "It31013"),
    ("2870192522", "It00010"), ("2947257529", "It31008"), ("2995522671", "It31004"), ("3018310814", "It00044"), ("3036423139",
    "It30003"), ("3084090558", "It10015"), ("3090659029", "It30001"), ("3118172021", "It31000"), ("3136906403", "It10024"),
    ("3279827537", "It30007"), ("3287219028", "It31011"), ("3319989394", "It32100"), ("3440652198", "It10021"), ("3530230425",
    "It60000"), ("3549133694", "It00039"), ("3558176768", "It32009"), ("3604778020", "It31009"), ("3720674438", "It32008"),
    ("3746788365", "It30005"), ("3800993639", "It99999"), ("3820139266", "It31010"), ("3929263919", "It10014"), ("3940343410",
    "It00061"), ("3970737334", "It10022"), ("4023811948", "It32101"), ("4128867654", "It31014"), ("4235794659", "It31006")
];

pub(super) const PRAGMATA_WEAPONS: &[(&str, &str)] = &[
    ("163051433", "It03100"), ("494541585", "It01600"), ("713657173", "It01200"), ("775612873", "It01500"), ("860467045",
    "It01400"), ("1028629837", "It01000"), ("1107688515", "It02700"), ("1504483110", "It02100"), ("2427932221", "It01300"),
    ("2600790876", "It01900"), ("2620883957", "It01800"), ("2629333698", "It02300"), ("3183340999", "It02200"), ("3320209826",
    "It02600"), ("3516715133", "It04000"), ("3613536690", "It01700"), ("4281100518", "It02500")
];

pub(super) const PRAGMATA_PERKS: &[(&str, &str)] = &[
    ("110906079", "Pe21015"), ("155565408", "Pe00006"), ("271799045", "Pe21014"), ("450124851", "Pe13630"), ("560564079",
    "Pe21002"), ("598897470", "Pe20007"), ("690202999", "Pe30000"), ("841271601", "Pe20004"), ("911942583", "Pe00000"),
    ("1040890151", "Pe21009"), ("1042964762", "Pe20002"), ("1147259676", "Pe13650"), ("1189307844", "Pe13640"), ("1218555137",
    "Pe30022"), ("1317660761", "Pe00001"), ("1379549660", "Pe30001"), ("1420355279", "Pe21018"), ("1585667794", "Pe00003"),
    ("1596387545", "Pe20011"), ("1611914211", "Pe21013"), ("1698913819", "Pe21011"), ("1740597971", "Pe20003"), ("1908354787",
    "Pe20001"), ("1908363473", "Pe30002"), ("2169297064", "Pe20010"), ("2208997515", "Pe20005"), ("2237314716", "Pe30013"),
    ("2253119052", "Pe30017"), ("2313963936", "Pe20006"), ("2365119386", "Pe20008"), ("2420827925", "Pe30018"), ("2481915581",
    "Pe30019"), ("2544407042", "Pe30021"), ("2605892101", "Pe21007"), ("2620558456", "Pe20000"), ("2722744742", "Pe21010"),
    ("2760485071", "Pe30023"), ("2797002247", "Pe21016"), ("2820153309", "Pe60001"), ("2897315983", "Pe21012"), ("2960685315",
    "Pe30020"), ("3000094269", "Pe13660"), ("3032724676", "Pe21003"), ("3035662856", "Pe21004"), ("3074270727", "Pe00007"),
    ("3219377548", "Pe21017"), ("3245834254", "Pe21001"), ("3307507513", "Pe30024"), ("3345336964", "Pe13600"), ("3372994762",
    "Pe30003"), ("3523414087", "Pe21008"), ("3553535700", "Pe30005"), ("3575509088", "Pe13620"), ("3713912905", "Pe20009"),
    ("3735227779", "Pe13610"), ("3810885086", "Pe60000"), ("3840123116", "Pe30012"), ("3889127890", "Pe00004"), ("4063943238",
    "Pe00005"), ("4085891812", "Pe00002"), ("4133191251", "Pe30015"), ("4191270525", "Pe20012"), ("4251594225", "Pe30007"),
    ("4252418028", "Pe21006")
];

pub(super) const PRAGMATA: Spec = Spec {
    name: "Pragmata",
    tab: "Hugh & Diana",
    accent: (120, 190, 230),
    kind: Some("RE Engine save"),
    markers: &["/#7c416083/_GameSaveDataList/@4249498766/_InventoryItems", "/#7c416083/_GameSaveDataList/@3874718496/_PurchaseWeapons"],
    subtitle: tx("Rank points, new game plus, play time, items, currencies, weapon levels, and perks."),
    place: tx("data000.bin and the slot files in Steam\\userdata\\<account>\\3357650\\remote\\win64_save, opened with your own Steam account."),
    note: "",
    tiles: &[("Difficulty rank points", "/#7c416083/_GameSaveDataList/@3086865873/RankPoint"), ("New Game+ playthroughs", "/#7c416083/_GameSaveDataList/@60430928/_CurrentCampaignPlaythroughCount")],
    sections: &[Section {
        title: "Progress",
        rows: &[
            ("Difficulty rank points", "/#7c416083/_GameSaveDataList/@3086865873/RankPoint"), ("Stored rank points", "/#7c416083/_GameSaveDataList/@3086865873/StoredRankPoint"),
            ("New Game+ playthroughs", "/#7c416083/_GameSaveDataList/@60430928/_CurrentCampaignPlaythroughCount"), ("Game time (microseconds)", "/#7c416083/_GameSaveDataList/@3540344843/_GameElapsedTime"),
        ],
    }],
    lists: &[List {
        title: "Items and currencies",
        path: "/#7c416083/_GameSaveDataList/@4249498766/_InventoryItems",
        shape: Shape::Array { id_key: "_ID", qty_keys: &["_Quantity"], empty: &[] },
        names: PRAGMATA_ITEMS,
        max: None,
    }],
    tables: &[
        Table {
            title: "Weapons",
            path: "/#7c416083/_GameSaveDataList/@3874718496/_PurchaseWeapons",
            name: &["/_ID"],
            only: &[],
            cols: &[("Level", "/_Level"), ("Unlocked", "/_Unlock")],
            names: PRAGMATA_WEAPONS,
        },
        Table {
            title: "Perks",
            path: "/#7c416083/_GameSaveDataList/@3656688439/EquipmentPerkSaveData/PossessionPerkUnits",
            name: &["/_ID"],
            only: &[],
            cols: &[("Level", "/_Level"), ("Unlocked", "/_Unlock")],
            names: PRAGMATA_PERKS,
        },
    ],
};

// ------------------------------------------------------------------ Slime Rancher

pub(super) const SLIME_RANCHER: Spec = Spec {
    name: "Slime Rancher",
    tab: "Ranch",
    accent: (230, 120, 170),
    kind: Some(crate::fmt::slime::KIND),
    markers: &["/Player/Newbucks"],
    subtitle: tx("Newbucks, health, energy, radiation, slime keys, vacpack upgrades, refinery, plort market, and items."),
    place: tx("A .sav in %USERPROFILE%\\AppData\\LocalLow\\Monomi Park\\Slime Rancher (the first game)."),
    note: tx("The load screen's newbucks are changed with yours."),
    tiles: &[("Newbucks", "/Player/Newbucks"), ("Slime keys", "/Player/Slime keys")],
    sections: &[
        Section {
            title: "Beatrix",
            rows: &[("Newbucks", "/Player/Newbucks"), ("Health", "/Player/Health"), ("Energy", "/Player/Energy"), ("Radiation", "/Player/Radiation"), ("Slime keys", "/Player/Slime keys")],
        },
        Section {
            title: "Upgrades",
            rows: &[
                ("Health 1", "/Upgrades/Health 1"),
                ("Health 2", "/Upgrades/Health 2"),
                ("Health 3", "/Upgrades/Health 3"),
                ("Health 4", "/Upgrades/Health 4"),
                ("Energy 1", "/Upgrades/Energy 1"),
                ("Energy 2", "/Upgrades/Energy 2"),
                ("Energy 3", "/Upgrades/Energy 3"),
                ("Tank 1", "/Upgrades/Tank 1"),
                ("Tank 2", "/Upgrades/Tank 2"),
                ("Tank 3", "/Upgrades/Tank 3"),
                ("Tank 4", "/Upgrades/Tank 4"),
                ("Run 1", "/Upgrades/Run 1"),
                ("Run 2", "/Upgrades/Run 2"),
                ("Cracker 1", "/Upgrades/Cracker 1"),
                ("Cracker 2", "/Upgrades/Cracker 2"),
                ("Cracker 3", "/Upgrades/Cracker 3"),
                ("Jetpack", "/Upgrades/Jetpack"),
                ("Jetpack efficiency", "/Upgrades/Jetpack efficiency"),
                ("Air burst", "/Upgrades/Air burst"),
                ("Water tank slot", "/Upgrades/Water tank slot"),
            ],
        },
    ],
    lists: &[
        List {
            title: "Refinery",
            path: "/Refinery",
            shape: Shape::Map,
            names: &[],
            max: Some(Max {
                ids: crate::fmt::slime_items::REFINERY,
                cap: crate::fmt::slime::MAX_REFINERY,
                caps: &[],
                estimate: false,
                label: "",
                about: "Raises every plort and Slime Science resource in the refinery to 999, the most it holds of each.",
            }),
        },
        List { title: "Plort market", path: "/Market", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[
        Table {
            title: "Vacpack slots",
            path: "/Pack",
            name: &[],
            only: &[],
            cols: &[("Item", "/Item"), ("Count", "/Count")],
            names: &[("#", "Inventory slot {0}")],
        },
        Table {
            title: "Ranch storage slots",
            path: "/Storage",
            name: &["/Item"],
            only: &[],
            cols: &[("Item", "/Item"), ("Count", "/Count")],
            names: &[],
        },
    ],
};

// ------------------------------------------------------------------ Slime Rancher 2

pub(super) const SLIME_RANCHER_2: Spec = Spec {
    name: "Slime Rancher 2",
    tab: "Ranch",
    accent: (240, 130, 150),
    kind: Some(crate::fmt::slime2::KIND),
    markers: &["/Player/Newbucks"],
    subtitle: tx("Newbucks, currencies, health, energy, vacpack upgrades, upgrade parts, refinery, items, and ranch upgrades."),
    place: tx("A .sav in %USERPROFILE%\\AppData\\LocalLow\\MonomiPark\\SlimeRancher2; each slot keeps several, so pick the newest by date."),
    note: tx("The load screen's newbucks are changed with yours. In early access saves, extra tanks and the water tank can be added but not taken away."),
    tiles: &[("Newbucks", "/Player/Newbucks"), ("Rainbow Coins", "/Player/Rainbow Coins"), ("Sprinkles", "/Player/Sprinkles")],
    sections: &[
        Section {
            title: "Beatrix",
            rows: &[
                ("Newbucks", "/Player/Newbucks"), ("Rainbow Coins", "/Player/Rainbow Coins"), ("Sprinkles", "/Player/Sprinkles"),
                ("Health", "/Player/Health"), ("Energy", "/Player/Energy"), ("Radiation", "/Player/Radiation"),
            ],
        },
        Section {
            title: "Upgrades",
            rows: &[
                ("Heart Module", "/Upgrades/Heart Module"),
                ("Power Core", "/Upgrades/Power Core"),
                ("Regenerator", "/Upgrades/Regenerator"),
                ("Power Injector", "/Upgrades/Power Injector"),
                ("Tank Booster", "/Upgrades/Tank Booster"),
                ("Extra Tank", "/Upgrades/Extra Tank"),
                ("Water Tank", "/Upgrades/Water Tank"),
                ("Tank Guard", "/Upgrades/Tank Guard"),
                ("Dash Boots", "/Upgrades/Dash Boots"),
                ("Jetpack", "/Upgrades/Jetpack"),
                ("Pulse Wave", "/Upgrades/Pulse Wave"),
                ("Resource Harvester", "/Upgrades/Resource Harvester"),
                ("Golden Sureshot", "/Upgrades/Golden Sureshot"),
                ("Shadow Sureshot", "/Upgrades/Shadow Sureshot"),
                ("Drone Archive Key", "/Upgrades/Drone Archive Key"),
            ],
        },
    ],
    lists: &[
        List { title: "Refinery", path: "/Refinery", shape: Shape::Map, names: &[], max: None },
        List { title: "Upgrade parts", path: "/Upgrade parts", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[
        Table {
            title: "Vacpack slots",
            path: "/Pack",
            name: &[],
            only: &[],
            cols: &[("Item", "/Item"), ("Count", "/Count")],
            names: &[("#", "Inventory slot {0}")],
        },
        Table {
            title: "Silos and feeders",
            path: "/Storage",
            name: &["/Place"],
            only: &[],
            cols: &[("Item", "/Item"), ("Count", "/Count")],
            names: &[],
        },
        Table {
            title: "Corral upgrades",
            path: "/Plots/Corrals",
            name: &[],
            only: &[],
            cols: &[("High Walls", "/High Walls"), ("Air Net", "/Air Net"), ("Solar Shield", "/Solar Shield"), ("Music Box", "/Music Box")],
            names: &[("#", "Corral {0}")],
        },
        Table {
            title: "Coop upgrades",
            path: "/Plots/Coops",
            name: &[],
            only: &[],
            cols: &[("High Walls", "/High Walls"), ("Vitamizer", "/Vitamizer")],
            names: &[("#", "Coop {0}")],
        },
        Table {
            title: "Garden upgrades",
            path: "/Plots/Gardens",
            name: &[],
            only: &[],
            cols: &[("Sprinkler", "/Sprinkler"), ("Scareslime", "/Scareslime")],
            names: &[("#", "Garden {0}")],
        },
        Table {
            title: "Silo upgrades",
            path: "/Plots/Silos",
            name: &[],
            only: &[],
            cols: &[("Storage 2", "/Storage 2"), ("Storage 3", "/Storage 3"), ("Storage 4", "/Storage 4"), ("Improved Storage Capacity", "/Improved Storage Capacity")],
            names: &[("#", "Silo {0}")],
        },
    ],
};

// ------------------------------------------------------------------ Subnautica 2

pub(super) const SUBNAUTICA2: Spec = Spec {
    name: "Subnautica 2",
    tab: "Survival",
    accent: (46, 196, 214),
    kind: Some("Subnautica 2 save"),
    markers: &["/Save"],
    subtitle: tx("Health, oxygen, food, water, inventory, and storage."),
    place: tx("savegame_<n>.sav in %LOCALAPPDATA%\\Subnautica2\\Saved\\SaveGames."),
    note: tx("Needs the compression library of any game on this PC."),
    tiles: &[("Health", "/Survival/Health"), ("Oxygen", "/Survival/Oxygen"), ("Food", "/Survival/Food"), ("Water", "/Survival/Water")],
    sections: &[Section {
        title: "Survival",
        rows: &[
            ("Health", "/Survival/Health"), ("Health (base)", "/Survival/Health (base)"),
            ("Oxygen", "/Survival/Oxygen"), ("Oxygen (base)", "/Survival/Oxygen (base)"),
            ("Food", "/Survival/Food"), ("Food (base)", "/Survival/Food (base)"),
            ("Water", "/Survival/Water"), ("Water (base)", "/Survival/Water (base)"),
        ],
    }],
    lists: &[
        List { title: "Player inventory", path: "/Player", shape: Shape::Map, names: &[], max: None },
        List { title: "Lockers, vehicles and other storage", path: "/Storage", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ Horizon Zero Dawn

pub(super) const HZD: Spec = Spec {
    name: "Horizon Zero Dawn",
    tab: "Aloy",
    accent: (222, 120, 60),
    kind: Some(crate::fmt::hzd::KIND),
    markers: &["/Aloy/Metal shards"],
    subtitle: tx("Metal shards, skill points and every named resource, with level and experience shown."),
    place: tx("checkpoint.dat in Documents\\Horizon Zero Dawn\\Saved Game\\<slot> (the PC Complete Edition)."),
    note: "",
    tiles: &[("Metal shards", "/Aloy/Metal shards"), ("Skill points", "/Aloy/Skill points"), ("Level", "/Aloy/Level")],
    sections: &[Section {
        title: "Aloy",
        rows: &[("Metal shards", "/Aloy/Metal shards"), ("Skill points", "/Aloy/Skill points"), ("Level", "/Aloy/Level"), ("Experience", "/Aloy/Experience")],
    }],
    lists: &[List {
        title: "Resources",
        path: "/Materials",
        shape: Shape::Map,
        names: &[],
        max: Some(Max {
            ids: crate::fmt::hzd_items::HZD_MAX_IDS,
            cap: 5,
            caps: crate::fmt::hzd_items::HZD_CAPS,
            estimate: false,
            label: "", about: tx("Raises each material you have to one full stack: 250 Ridge-Wood, 100 Wire and Sparker, 50 Chillwater, Metalburn and Metal Vessels, 25 of each root and Processed Metal Blocks, and 5 machine hearts, lenses, animal bones and skins. Blaze, Echo Shells, ammunition, treasure boxes, trade goods and collectibles are left alone."),
        }),
    }],
    tables: &[],
};

// ------------------------------------------------------------------ Horizon Forbidden West

pub(super) const HFW: Spec = Spec {
    name: "Horizon Forbidden West",
    tab: "Aloy",
    accent: (222, 120, 60),
    kind: Some(crate::fmt::hzd::KIND_FW),
    markers: &["/Aloy/Metal shards"],
    subtitle: tx("Metal shards, skill points, and resources."),
    place: tx("<slot>.dat in Documents\\Horizon Forbidden West Complete Edition\\<Steam ID> (autosave, manualsave, quicksave and courtesy saves)."),
    note: tx("Resources are listed by name; a resource the save does not hold yet cannot be added here."),
    tiles: &[("Metal shards", "/Aloy/Metal shards"), ("Skill points", "/Aloy/Skill points"), ("Level", "/Aloy/Level")],
    sections: &[Section {
        title: "Aloy",
        rows: &[("Metal shards", "/Aloy/Metal shards"), ("Skill points", "/Aloy/Skill points"), ("Level", "/Aloy/Level"), ("Experience", "/Aloy/Experience")],
    }],
    lists: &[List {
        title: "Resources",
        path: "/Materials",
        shape: Shape::Map,
        names: &[],
        max: Some(Max {
            ids: crate::fmt::hzd_items::HFW_MAX_IDS,
            cap: 200,
            caps: crate::fmt::hzd_items::HFW_CAPS,
            estimate: false,
            label: "", about: "Raises common and uncommon resources to 200, rare ones to 35 and very rare ones to 15, the largest Resource Pouch capacities the Horizon wiki lists. Legendary resources, food, ammunition, outfits and key items are left alone.",
        }),
    }],
    tables: &[],
};

// ------------------------------------------------------------------ Sleeping Dogs

pub(super) const SLEEPING_DOGS: Spec = Spec {
    name: "Sleeping Dogs",
    tab: "Wei",
    accent: (200, 40, 50),
    kind: Some(crate::fmt::sleeping_dogs::KIND),
    markers: &["/Wei/Money"],
    subtitle: tx("Money, experience, and skill points."),
    place: tx("HK GameSlot 1 ..."),
    note: tx("Each XP track tops out at 50,000."),
    tiles: &[("Money", "/Wei/Money"), ("Face XP", "/Wei/Face XP")],
    sections: &[Section {
        title: "Wei Shen",
        rows: &[("Money", "/Wei/Money"), ("Face XP", "/Wei/Face XP"), ("Cop XP", "/Wei/Cop XP"), ("Triad XP", "/Wei/Triad XP"), ("Cop upgrade points", "/Wei/Cop upgrade points"), ("Triad upgrade points", "/Wei/Triad upgrade points")],
    }],
    lists: &[],
    tables: &[],
};

// ------------------------------------------------------------------ Deus Ex: Mankind Divided

pub(super) const DXMD: Spec = Spec {
    name: "Deus Ex: Mankind Divided",
    tab: "Adam",
    accent: (214, 160, 50),
    kind: Some(crate::fmt::dxmd::KIND),
    markers: &["/Adam/Credits"],
    subtitle: tx("Credits, Praxis kits, crafting parts and ammo stacks."),
    place: tx("DXNGsavegame0000.dat ... in Steam\\userdata\\<account>\\337000\\remote."),
    note: tx("Turn Steam Cloud off for this game first, or the old save may come back."),
    tiles: &[("Credits", "/Adam/Credits"), ("Praxis kits", "/Adam/Praxis kits"), ("Crafting parts", "/Crafting/Crafting parts")],
    sections: &[Section {
        title: "Adam Jensen",
        rows: &[
            ("Credits", "/Adam/Credits"), ("Praxis kits", "/Adam/Praxis kits"),
            ("XP toward next Praxis kit", "/Adam/XP toward next Praxis kit"), ("Total XP", "/Adam/Total XP"),
        ],
    }],
    lists: &[
        List {
            title: "Crafting",
            path: "/Crafting",
            shape: Shape::Map,
            names: &[],
            max: None,
        },
        List { title: "Ammo", path: "/Ammo", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};

// ------------------------------------------------------------------ Atomic Heart

pub(super) const ATOMIC_HEART: Spec = Spec {
    name: "Atomic Heart",
    tab: "P-3",
    accent: (200, 60, 50),
    kind: Some(crate::fmt::atomic_heart::KIND),
    markers: &["/Save/Stacks found"],
    subtitle: tx("Metal parts, synthetic material, biomaterial, superconductors, chemicals, energy cells, and microelectronics."),
    place: tx("<n>.sav in %LOCALAPPDATA%\\AtomicHeart\\Saved\\SaveGames."),
    note: tx("Only stacks the save already holds are listed: pick up one of an item in the game first to add it."),
    tiles: &[("Neuropolymer", "/Special/Neuropolymer")],
    sections: &[],
    lists: &[
        List { title: "Special", path: "/Special", shape: Shape::Map, names: &[], max: None },
        List { title: "Resources", path: "/Resources", shape: Shape::Map, names: &[], max: None },
    ],
    tables: &[],
};
