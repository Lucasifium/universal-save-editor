//! The console classics of `fmt::classics`: one panel per save slot, and one column per slot in the lists.

use super::super::{Section, Spec, Table};

pub const LINKS_AWAKENING: Spec = Spec {
    name: "The Legend of Zelda: Link's Awakening",
    tab: "Link",
    accent: (70, 140, 70),
    kind: Some(crate::fmt::classics::LINKS_AWAKENING),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists.",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Deaths", "/Status/Deaths/Slot 1"), ("Thefts", "/Status/Thefts/Slot 1"), ("Hearts", "/Status/Hearts/Slot 1"), ("Heart pieces", "/Status/Heart pieces/Slot 1"), ("Rupees", "/Status/Rupees/Slot 1"), ("Health (8 per heart)", "/Status/Health (8 per heart)/Slot 1")] },
        Section { title: "Slot 2", rows: &[("Deaths", "/Status/Deaths/Slot 2"), ("Thefts", "/Status/Thefts/Slot 2"), ("Hearts", "/Status/Hearts/Slot 2"), ("Heart pieces", "/Status/Heart pieces/Slot 2"), ("Rupees", "/Status/Rupees/Slot 2"), ("Health (8 per heart)", "/Status/Health (8 per heart)/Slot 2")] },
        Section { title: "Slot 3", rows: &[("Deaths", "/Status/Deaths/Slot 3"), ("Thefts", "/Status/Thefts/Slot 3"), ("Hearts", "/Status/Hearts/Slot 3"), ("Heart pieces", "/Status/Heart pieces/Slot 3"), ("Rupees", "/Status/Rupees/Slot 3"), ("Health (8 per heart)", "/Status/Health (8 per heart)/Slot 3")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Photos", path: "/Photos", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Key items", path: "/Key items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Dungeons", path: "/Dungeons", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Heart pieces", path: "/Heart pieces", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
    ],
};

pub const DKC: Spec = Spec {
    name: "Donkey Kong Country",
    tab: "Kongs",
    accent: (150, 95, 40),
    kind: Some(crate::fmt::classics::DKC),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists.",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Location", "/Status/Location/Slot 1")] },
        Section { title: "Slot 1: Player 2", rows: &[("Location", "/Status/Location/Slot 1: Player 2")] },
        Section { title: "Slot 2", rows: &[("Location", "/Status/Location/Slot 2")] },
        Section { title: "Slot 2: Player 2", rows: &[("Location", "/Status/Location/Slot 2: Player 2")] },
        Section { title: "Slot 3", rows: &[("Location", "/Status/Location/Slot 3")] },
        Section { title: "Slot 3: Player 2", rows: &[("Location", "/Status/Location/Slot 3: Player 2")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Levels", path: "/Levels", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 1: Player 2", "/Slot 1: Player 2"), ("Slot 2", "/Slot 2"), ("Slot 2: Player 2", "/Slot 2: Player 2"), ("Slot 3", "/Slot 3"), ("Slot 3: Player 2", "/Slot 3: Player 2")] },
        Table { title: "Bonus rooms", path: "/Bonus rooms", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 1: Player 2", "/Slot 1: Player 2"), ("Slot 2", "/Slot 2"), ("Slot 2: Player 2", "/Slot 2: Player 2"), ("Slot 3", "/Slot 3"), ("Slot 3: Player 2", "/Slot 3: Player 2")] },
    ],
};

pub const DKC2: Spec = Spec {
    name: "Donkey Kong Country 2",
    tab: "Kongs",
    accent: (170, 60, 50),
    kind: Some(crate::fmt::classics::DKC2),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists.",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Kremkoins", "/Status/Kremkoins/Slot 1")] },
        Section { title: "Slot 1: Player 2", rows: &[("Kremkoins", "/Status/Kremkoins/Slot 1: Player 2")] },
        Section { title: "Slot 2", rows: &[("Kremkoins", "/Status/Kremkoins/Slot 2")] },
        Section { title: "Slot 2: Player 2", rows: &[("Kremkoins", "/Status/Kremkoins/Slot 2: Player 2")] },
        Section { title: "Slot 3", rows: &[("Kremkoins", "/Status/Kremkoins/Slot 3")] },
        Section { title: "Slot 3: Player 2", rows: &[("Kremkoins", "/Status/Kremkoins/Slot 3: Player 2")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Bonus rooms", path: "/Bonus rooms", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 1: Player 2", "/Slot 1: Player 2"), ("Slot 2", "/Slot 2"), ("Slot 2: Player 2", "/Slot 2: Player 2"), ("Slot 3", "/Slot 3"), ("Slot 3: Player 2", "/Slot 3: Player 2")] },
        Table { title: "Hero's Coins", path: "/Hero's Coins", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 1: Player 2", "/Slot 1: Player 2"), ("Slot 2", "/Slot 2"), ("Slot 2: Player 2", "/Slot 2: Player 2"), ("Slot 3", "/Slot 3"), ("Slot 3: Player 2", "/Slot 3: Player 2")] },
    ],
};

pub const DKC3: Spec = Spec {
    name: "Donkey Kong Country 3",
    tab: "Kongs",
    accent: (60, 120, 170),
    kind: Some(crate::fmt::classics::DKC3),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists.",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("DK Coins", "/Status/DK Coins/Slot 1"), ("Bear Coins", "/Status/Bear Coins/Slot 1"), ("Bonus Coins", "/Status/Bonus Coins/Slot 1")] },
        Section { title: "Slot 1: Player 2", rows: &[("DK Coins", "/Status/DK Coins/Slot 1: Player 2"), ("Bear Coins", "/Status/Bear Coins/Slot 1: Player 2"), ("Bonus Coins", "/Status/Bonus Coins/Slot 1: Player 2")] },
        Section { title: "Slot 2", rows: &[("DK Coins", "/Status/DK Coins/Slot 2"), ("Bear Coins", "/Status/Bear Coins/Slot 2"), ("Bonus Coins", "/Status/Bonus Coins/Slot 2")] },
        Section { title: "Slot 2: Player 2", rows: &[("DK Coins", "/Status/DK Coins/Slot 2: Player 2"), ("Bear Coins", "/Status/Bear Coins/Slot 2: Player 2"), ("Bonus Coins", "/Status/Bonus Coins/Slot 2: Player 2")] },
        Section { title: "Slot 3", rows: &[("DK Coins", "/Status/DK Coins/Slot 3"), ("Bear Coins", "/Status/Bear Coins/Slot 3"), ("Bonus Coins", "/Status/Bonus Coins/Slot 3")] },
        Section { title: "Slot 3: Player 2", rows: &[("DK Coins", "/Status/DK Coins/Slot 3: Player 2"), ("Bear Coins", "/Status/Bear Coins/Slot 3: Player 2"), ("Bonus Coins", "/Status/Bonus Coins/Slot 3: Player 2")] },
    ],
    lists: &[],
    tables: &[
    ],
};

pub const WARIO1: Spec = Spec {
    name: "Wario Land: Super Mario Land 3",
    tab: "Wario",
    accent: (180, 140, 50),
    kind: Some(crate::fmt::classics::WARIO1),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists.",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Progression", "/Status/Progression/Slot 1"), ("Current course", "/Status/Current course/Slot 1"), ("Lives", "/Status/Lives/Slot 1"), ("Hearts", "/Status/Hearts/Slot 1"), ("Power-up", "/Status/Power-up/Slot 1"), ("Checkpoint course", "/Status/Checkpoint course/Slot 1")] },
        Section { title: "Slot 2", rows: &[("Progression", "/Status/Progression/Slot 2"), ("Current course", "/Status/Current course/Slot 2"), ("Lives", "/Status/Lives/Slot 2"), ("Hearts", "/Status/Hearts/Slot 2"), ("Power-up", "/Status/Power-up/Slot 2"), ("Checkpoint course", "/Status/Checkpoint course/Slot 2")] },
        Section { title: "Slot 3", rows: &[("Progression", "/Status/Progression/Slot 3"), ("Current course", "/Status/Current course/Slot 3"), ("Lives", "/Status/Lives/Slot 3"), ("Hearts", "/Status/Hearts/Slot 3"), ("Power-up", "/Status/Power-up/Slot 3"), ("Checkpoint course", "/Status/Checkpoint course/Slot 3")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Treasures", path: "/Treasures", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Levels", path: "/Levels", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
    ],
};

pub const WARIO2: Spec = Spec {
    name: "Wario Land II",
    tab: "Wario",
    accent: (150, 110, 60),
    kind: Some(crate::fmt::classics::WARIO2),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Progression", "/Status/Progression/Value"), ("Stage coins", "/Status/Stage coins/Value"), ("Flagman D.D high score", "/Status/Flagman D.D high score/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Unlocked levels", path: "/Unlocked levels", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Cleared levels", path: "/Cleared levels", name: &[], only: &[], names: &[], cols: &[("Cleared", "/Value")] },
        Table { title: "Treasures", path: "/Treasures", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
        Table { title: "Picture panels", path: "/Picture panels", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
    ],
};

pub const WARIO3: Spec = Spec {
    name: "Wario Land 3",
    tab: "Wario",
    accent: (190, 150, 40),
    kind: Some(crate::fmt::classics::WARIO3),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Coins", "/Status/Coins/Value"), ("Final boss seen", "/Status/Final boss seen/Value"), ("Final boss defeated", "/Status/Final boss defeated/Value"), ("Time Attack enabled", "/Status/Time Attack enabled/Value"), ("Newest power-up", "/Status/Newest power-up/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Treasures", path: "/Treasures", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
        Table { title: "Musical coins", path: "/Musical coins", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
    ],
};

pub const WARIO4: Spec = Spec {
    name: "Wario Land 4",
    tab: "Wario",
    accent: (170, 80, 130),
    kind: Some(crate::fmt::classics::WARIO4),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists.",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Money", "/Status/Money/Slot 1"), ("Difficulty", "/Status/Difficulty/Slot 1"), ("Medals", "/Status/Medals/Slot 1"), ("Wario's Homerun Derby", "/Status/Wario's Homerun Derby/Slot 1"), ("The Wario Hop", "/Status/The Wario Hop/Slot 1"), ("Wario's Roulette", "/Status/Wario's Roulette/Slot 1"), ("Super Hard Mode", "/Status/Super Hard Mode/Slot 1")] },
        Section { title: "Slot 2", rows: &[("Money", "/Status/Money/Slot 2"), ("Difficulty", "/Status/Difficulty/Slot 2"), ("Medals", "/Status/Medals/Slot 2"), ("Wario's Homerun Derby", "/Status/Wario's Homerun Derby/Slot 2"), ("The Wario Hop", "/Status/The Wario Hop/Slot 2"), ("Wario's Roulette", "/Status/Wario's Roulette/Slot 2"), ("Super Hard Mode", "/Status/Super Hard Mode/Slot 2")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Levels", path: "/Levels", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2")] },
    ],
};

pub const SONIC1: Spec = Spec {
    name: "Sonic Advance",
    tab: "Progress",
    accent: (40, 90, 190),
    kind: Some(crate::fmt::classics::SONIC1),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Chao garden rings", "/Status/Chao garden rings/Value")] },
        Section { title: "VS records", rows: &[("Total wins", "/VS records/Total wins/Value"), ("Total losses", "/VS records/Total losses/Value")] },
        Section { title: "Story", rows: &[("Sonic", "/Story/Sonic/Value"), ("Tails", "/Story/Tails/Value"), ("Knuckles", "/Story/Knuckles/Value"), ("Amy", "/Story/Amy/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Chaos Emeralds", path: "/Chaos Emeralds", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
    ],
};

pub const SONIC2: Spec = Spec {
    name: "Sonic Advance 2",
    tab: "Progress",
    accent: (40, 110, 190),
    kind: Some(crate::fmt::classics::SONIC2),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Chao garden rings", "/Status/Chao garden rings/Value")] },
        Section { title: "VS records", rows: &[("Total wins", "/VS records/Total wins/Value"), ("Total losses", "/VS records/Total losses/Value"), ("Total draws", "/VS records/Total draws/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Unlocks", path: "/Unlocks", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Chaos Emeralds", path: "/Chaos Emeralds", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
    ],
};

pub const SONIC3: Spec = Spec {
    name: "Sonic Advance 3",
    tab: "Progress",
    accent: (60, 90, 170),
    kind: Some(crate::fmt::classics::SONIC3),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "VS records", rows: &[("Total wins", "/VS records/Total wins/Value"), ("Total losses", "/VS records/Total losses/Value"), ("Total draws", "/VS records/Total draws/Value")] },
        Section { title: "Special keys", rows: &[("Route 99", "/Special keys/Route 99/Value"), ("Sunset Hill", "/Special keys/Sunset Hill/Value"), ("Ocean Base", "/Special keys/Ocean Base/Value"), ("Toy Kingdom", "/Special keys/Toy Kingdom/Value"), ("Twinkle Snow", "/Special keys/Twinkle Snow/Value"), ("Cyber Track", "/Special keys/Cyber Track/Value"), ("Chaos Angel", "/Special keys/Chaos Angel/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Unlocks", path: "/Unlocks", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Levels", path: "/Levels", name: &[], only: &[], names: &[], cols: &[("Done", "/Value")] },
        Table { title: "Chao", path: "/Chao", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
    ],
};

pub const KIRBY: Spec = Spec {
    name: "Kirby's Adventure",
    tab: "Levels",
    accent: (210, 110, 150),
    kind: Some(crate::fmt::classics::KIRBY),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own column.",
    tiles: &[],
    sections: &[
    ],
    lists: &[],
    tables: &[
        Table { title: "Levels", path: "/Levels", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
    ],
};

pub const SKIES: Spec = Spec {
    name: "Skies of Arcadia Legends",
    tab: "Party",
    accent: (50, 120, 170),
    kind: Some(crate::fmt::classics::SKIES),
    markers: &[],
    subtitle: "A GameCube memory card save (.gci). An item set to 0 leaves the bag, and any other item can be added.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Gold", "/Status/Gold/Value"), ("Cupil's form", "/Status/Cupil's form/Value"), ("Chams given", "/Status/Chams given/Value"), ("Abirik Chams given", "/Status/Abirik Chams given/Value"), ("Battles won", "/Status/Battles won/Value"), ("Times fled", "/Status/Times fled/Value"), ("Enemies defeated", "/Status/Enemies defeated/Value"), ("Fish caught", "/Status/Fish caught/Value"), ("Value of fish caught", "/Status/Value of fish caught/Value")] },
        Section { title: "Ship", rows: &[("Cannon 1", "/Ship/Cannon 1/Value"), ("Cannon 2", "/Ship/Cannon 2/Value"), ("Cannon 3", "/Ship/Cannon 3/Value"), ("Cannon 4", "/Ship/Cannon 4/Value"), ("Cannon 5", "/Ship/Cannon 5/Value"), ("Accessory 1", "/Ship/Accessory 1/Value"), ("Accessory 2", "/Ship/Accessory 2/Value"), ("Accessory 3", "/Ship/Accessory 3/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Characters", path: "/Characters", name: &[], only: &[], names: &[], cols: &[("Vyse", "/Vyse"), ("Aika", "/Aika"), ("Fina", "/Fina"), ("Drachma", "/Drachma"), ("Enrique", "/Enrique"), ("Gilder", "/Gilder")] },
        Table { title: "Super moves", path: "/Super moves", name: &[], only: &[], names: &[], cols: &[("Learned", "/Value")] },
        Table { title: "Magic", path: "/Magic", name: &[], only: &[], names: &[], cols: &[("Vyse", "/Vyse"), ("Aika", "/Aika"), ("Fina", "/Fina"), ("Drachma", "/Drachma"), ("Enrique", "/Enrique"), ("Gilder", "/Gilder")] },
        Table { title: "Equipment", path: "/Equipment", name: &[], only: &[], names: &[], cols: &[("Vyse", "/Vyse"), ("Aika", "/Aika"), ("Fina", "/Fina"), ("Drachma", "/Drachma"), ("Enrique", "/Enrique"), ("Gilder", "/Gilder")] },
        Table { title: "Crew", path: "/Crew", name: &[], only: &[], names: &[], cols: &[("Recruited", "/Value")] },
        Table { title: "Discoveries", path: "/Discoveries", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
        Table { title: "Weapons", path: "/Weapons", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
        Table { title: "Armor", path: "/Armor", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
        Table { title: "Accessories", path: "/Accessories", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
        Table { title: "Key items", path: "/Key items", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
        Table { title: "Ship items", path: "/Ship items", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
        Table { title: "Ship weapons", path: "/Ship weapons", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
        Table { title: "Ship accessories", path: "/Ship accessories", name: &[], only: &[], names: &[], cols: &[("Carried", "/Value")] },
    ],
};

pub const RE0: Spec = Spec {
    name: "Resident Evil Zero",
    tab: "Inventory",
    accent: (120, 50, 50),
    kind: Some(crate::fmt::classics::RE0),
    markers: &[],
    subtitle: "A GameCube memory card save (.gci). An amount of 65535 never runs out.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Difficulty", "/Status/Difficulty/Value"), ("Rebecca: health", "/Status/Rebecca: health/Value"), ("Rebecca: outfit", "/Status/Rebecca: outfit/Value"), ("Billy: health", "/Status/Billy: health/Value"), ("Billy: outfit", "/Status/Billy: outfit/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Rewards", path: "/Rewards", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Item", "/Item"), ("Amount", "/Amount")] },
        Table { title: "Maps", path: "/Maps", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
        Table { title: "Files", path: "/Files", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
    ],
};

pub const BRAWL: Spec = Spec {
    name: "Super Smash Bros. Brawl",
    tab: "Status",
    accent: (150, 60, 60),
    kind: Some(crate::fmt::classics::BRAWL),
    markers: &[],
    subtitle: "The autosv0.bin file of a Wii save, as copied off the console or out of an emulator.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Golden Hammers", "/Status/Golden Hammers/Value"), ("Coins", "/Status/Coins/Value")] },
        Section { title: "Records", rows: &[("Times turned on", "/Records/Times turned on/Value"), ("Matches watched", "/Records/Matches watched/Value"), ("Time matches", "/Records/Time matches/Value"), ("Stock matches", "/Records/Stock matches/Value"), ("Coin matches", "/Records/Coin matches/Value"), ("Other matches", "/Records/Other matches/Value"), ("Fighters in versus matches", "/Records/Fighters in versus matches/Value"), ("Matches reset", "/Records/Matches reset/Value"), ("Damage dealt", "/Records/Damage dealt/Value"), ("KOs", "/Records/KOs/Value"), ("Self-destructs", "/Records/Self-destructs/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Fighters", path: "/Fighters", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Stages", path: "/Stages", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Modes", path: "/Modes", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Assist trophies", path: "/Assist trophies", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Stage parts", path: "/Stage parts", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Masterpieces", path: "/Masterpieces", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Trophies", path: "/Trophies", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Stickers", path: "/Stickers", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Challenges", path: "/Challenges", name: &[], only: &[], names: &[], cols: &[("State", "/Value")] },
        Table { title: "Songs", path: "/Songs", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Movies", path: "/Movies", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
    ],
};

pub const PARTY1: Spec = Spec {
    name: "Mario Party",
    tab: "Boards",
    accent: (200, 60, 60),
    kind: Some(crate::fmt::classics::PARTY1),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Stars", "/Status/Stars/Value"), ("Coins", "/Status/Coins/Value"), ("Island lives", "/Status/Island lives/Value"), ("Island coins", "/Status/Island coins/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Boards", path: "/Boards", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Times played", path: "/Times played", name: &[], only: &[], names: &[], cols: &[("Games", "/Value")] },
        Table { title: "Stars won", path: "/Stars won", name: &[], only: &[], names: &[], cols: &[("Stars", "/Value")] },
        Table { title: "Shop items", path: "/Shop items", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Mini-games", path: "/Mini-games", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Mini-Game Island", path: "/Mini-Game Island", name: &[], only: &[], names: &[], cols: &[("Cleared", "/Value")] },
    ],
};

pub const PARTY2: Spec = Spec {
    name: "Mario Party 2",
    tab: "Boards",
    accent: (60, 110, 190),
    kind: Some(crate::fmt::classics::PARTY2),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Coins", "/Status/Coins/Value"), ("Coaster lives", "/Status/Coaster lives/Value"), ("Coaster coins", "/Status/Coaster coins/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Wins", path: "/Wins", name: &[], only: &[], names: &[], cols: &[("Mario", "/Mario"), ("Luigi", "/Luigi"), ("Peach", "/Peach"), ("Yoshi", "/Yoshi"), ("Wario", "/Wario"), ("DK", "/DK")] },
        Table { title: "Unlocks", path: "/Unlocks", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Mini-games", path: "/Mini-games", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Mini-Game Coaster", path: "/Mini-Game Coaster", name: &[], only: &[], names: &[], cols: &[("Cleared", "/Value")] },
    ],
};

pub const PTCG: Spec = Spec {
    name: "Pokémon Trading Card Game",
    tab: "Cards",
    accent: (210, 170, 40),
    kind: Some(crate::fmt::classics::PTCG),
    markers: &[],
    subtitle: "The save of the Game Boy Color game. Choose Continue from Diary to load the changes.",
    tiles: &[],
    sections: &[
    ],
    lists: &[],
    tables: &[
        Table { title: "Medals", path: "/Medals", name: &[], only: &[], names: &[], cols: &[("Won", "/Value")] },
        Table { title: "Unlocks", path: "/Unlocks", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Cards", path: "/Cards", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
    ],
};

pub const DKR: Spec = Spec {
    name: "Diddy Kong Racing",
    tab: "Adventure",
    accent: (200, 110, 40),
    kind: Some(crate::fmt::classics::DKR),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists.",
    tiles: &[],
    sections: &[
    ],
    lists: &[],
    tables: &[
        Table { title: "Races", path: "/Races", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Bosses and T.T.", path: "/Bosses and T.T.", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Unlocks", path: "/Unlocks", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Found", path: "/Found", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Keys", path: "/Keys", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Trophies", path: "/Trophies", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
    ],
};

pub const FF1: Spec = Spec {
    name: "Final Fantasy (NES)",
    tab: "Party",
    accent: (60, 80, 180),
    kind: Some(crate::fmt::classics::more::FF1),
    markers: &[],
    subtitle: "An emulator's save file. A weapon or armor that is worn is only shown: take it off in the game to change it here.",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Gil", "/Status/Gil/Value"), ("Fire Orb lit", "/Status/Fire Orb lit/Value"), ("Water Orb lit", "/Status/Water Orb lit/Value"), ("Air Orb lit", "/Status/Air Orb lit/Value"), ("Earth Orb lit", "/Status/Earth Orb lit/Value"), ("Ship", "/Status/Ship/Value"), ("Airship", "/Status/Airship/Value")] },
        Section { title: "Items", rows: &[("Tent", "/Items/Tent/Value"), ("Cabin", "/Items/Cabin/Value"), ("House", "/Items/House/Value"), ("Heal", "/Items/Heal/Value"), ("Pure", "/Items/Pure/Value"), ("Soft", "/Items/Soft/Value")] },
        Section { title: "Key items", rows: &[("Lute", "/Key items/Lute/Value"), ("Crown", "/Key items/Crown/Value"), ("Crystal", "/Key items/Crystal/Value"), ("Herb", "/Key items/Herb/Value"), ("Key", "/Key items/Key/Value"), ("TNT", "/Key items/TNT/Value"), ("Adamant", "/Key items/Adamant/Value"), ("Slab", "/Key items/Slab/Value"), ("Ruby", "/Key items/Ruby/Value"), ("Rod", "/Key items/Rod/Value"), ("Floater", "/Key items/Floater/Value"), ("Chime", "/Key items/Chime/Value"), ("Tail", "/Key items/Tail/Value"), ("Cube", "/Key items/Cube/Value"), ("Bottle", "/Key items/Bottle/Value"), ("Oxyale", "/Key items/Oxyale/Value"), ("Canoe", "/Key items/Canoe/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Hero 1", "/Hero 1"), ("Hero 2", "/Hero 2"), ("Hero 3", "/Hero 3"), ("Hero 4", "/Hero 4")] },
        Table { title: "Weapons", path: "/Weapons", name: &[], only: &[], names: &[], cols: &[("Hero 1", "/Hero 1"), ("Hero 2", "/Hero 2"), ("Hero 3", "/Hero 3"), ("Hero 4", "/Hero 4")] },
        Table { title: "Armor", path: "/Armor", name: &[], only: &[], names: &[], cols: &[("Hero 1", "/Hero 1"), ("Hero 2", "/Hero 2"), ("Hero 3", "/Hero 3"), ("Hero 4", "/Hero 4")] },
        Table { title: "Spells", path: "/Spells", name: &[], only: &[], names: &[], cols: &[("Hero 1", "/Hero 1"), ("Hero 2", "/Hero 2"), ("Hero 3", "/Hero 3"), ("Hero 4", "/Hero 4")] },
        Table { title: "Spell charges", path: "/Spell charges", name: &[], only: &[], names: &[], cols: &[("Hero 1", "/Hero 1"), ("Hero 2", "/Hero 2"), ("Hero 3", "/Hero 3"), ("Hero 4", "/Hero 4")] },
    ],
};

pub const KART: Spec = Spec {
    name: "Super Mario Kart",
    tab: "Cups",
    accent: (200, 50, 50),
    kind: Some(crate::fmt::classics::more::KART),
    markers: &[],
    subtitle: "An emulator's save file. Times are in hundredths of a second: 6000 is one minute.",
    tiles: &[],
    sections: &[
        Section { title: "Cups", rows: &[("50cc: Mushroom Cup", "/Cups/50cc: Mushroom Cup/Value"), ("50cc: Flower Cup", "/Cups/50cc: Flower Cup/Value"), ("50cc: Star Cup", "/Cups/50cc: Star Cup/Value"), ("100cc: Mushroom Cup", "/Cups/100cc: Mushroom Cup/Value"), ("100cc: Flower Cup", "/Cups/100cc: Flower Cup/Value"), ("100cc: Star Cup", "/Cups/100cc: Star Cup/Value"), ("100cc: Special Cup", "/Cups/100cc: Special Cup/Value"), ("150cc: Mushroom Cup", "/Cups/150cc: Mushroom Cup/Value"), ("150cc: Flower Cup", "/Cups/150cc: Flower Cup/Value"), ("150cc: Star Cup", "/Cups/150cc: Star Cup/Value"), ("150cc: Special Cup", "/Cups/150cc: Special Cup/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Records", path: "/Records", name: &[], only: &[], names: &[], cols: &[("Time", "/Time"), ("Driver", "/Driver")] },
    ],
};

pub const PHANTASY: Spec = Spec {
    name: "Phantasy Star",
    tab: "Party",
    accent: (190, 70, 120),
    kind: Some(crate::fmt::classics::more::PHANTASY),
    markers: &[],
    subtitle: "An emulator's save file. Every slot in use has its own panel, and its own column in the lists. The whole party shares one bag with room for 24 items.",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5")] },
        Table { title: "Slot 1: party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Alis", "/Slot 1: Alis"), ("Myau", "/Slot 1: Myau"), ("Odin", "/Slot 1: Odin"), ("Noah", "/Slot 1: Noah")] },
        Table { title: "Slot 2: party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Alis", "/Slot 2: Alis"), ("Myau", "/Slot 2: Myau"), ("Odin", "/Slot 2: Odin"), ("Noah", "/Slot 2: Noah")] },
        Table { title: "Slot 3: party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Alis", "/Slot 3: Alis"), ("Myau", "/Slot 3: Myau"), ("Odin", "/Slot 3: Odin"), ("Noah", "/Slot 3: Noah")] },
        Table { title: "Slot 4: party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Alis", "/Slot 4: Alis"), ("Myau", "/Slot 4: Myau"), ("Odin", "/Slot 4: Odin"), ("Noah", "/Slot 4: Noah")] },
        Table { title: "Slot 5: party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Alis", "/Slot 5: Alis"), ("Myau", "/Slot 5: Myau"), ("Odin", "/Slot 5: Odin"), ("Noah", "/Slot 5: Noah")] },
        Table { title: "Spells", path: "/Spells", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5")] },
        Table { title: "Key items", path: "/Key items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5")] },
    ],
};

pub const PUNCH: Spec = Spec {
    name: "Super Punch-Out!!",
    tab: "Career",
    accent: (40, 130, 90),
    kind: Some(crate::fmt::classics::more::PUNCH),
    markers: &[],
    subtitle: "An emulator's save file. Times are in hundredths of a second: 6000 is one minute.",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Career", path: "/Career", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5"), ("Slot 6", "/Slot 6"), ("Slot 7", "/Slot 7"), ("Slot 8", "/Slot 8")] },
        Table { title: "Best times", path: "/Best times", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5"), ("Slot 6", "/Slot 6"), ("Slot 7", "/Slot 7"), ("Slot 8", "/Slot 8")] },
    ],
};

pub const YOSHI: Spec = Spec {
    name: "Yoshi's Story",
    tab: "Story",
    accent: (80, 160, 60),
    kind: Some(crate::fmt::classics::more::YOSHI),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Unlocks", rows: &[("Black Yoshi", "/Unlocks/Black Yoshi/Value"), ("White Yoshi", "/Unlocks/White Yoshi/Value")] },
        Section { title: "Story scores", rows: &[("Place 1", "/Story scores/Place 1/Value"), ("Place 2", "/Story scores/Place 2/Value"), ("Place 3", "/Story scores/Place 3/Value"), ("Place 4", "/Story scores/Place 4/Value"), ("Place 5", "/Story scores/Place 5/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Trial courses", path: "/Trial courses", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Trial scores", path: "/Trial scores", name: &[], only: &[], names: &[], cols: &[("Score", "/Value")] },
    ],
};

pub const SNAP: Spec = Spec {
    name: "Pokémon Snap",
    tab: "Report",
    accent: (60, 120, 200),
    kind: Some(crate::fmt::classics::more::SNAP),
    markers: &[],
    subtitle: "An emulator's save file. A Pokémon without a photo in the report has no score to change.",
    tiles: &[],
    sections: &[
        Section { title: "Progress", rows: &[("Courses", "/Progress/Courses/Value"), ("Pokémon Food", "/Progress/Pokémon Food/Value"), ("Pester Balls", "/Progress/Pester Balls/Value"), ("Poké Flute", "/Progress/Poké Flute/Value"), ("Dash Engine", "/Progress/Dash Engine/Value"), ("PKMN Report", "/Progress/PKMN Report/Value"), ("Challenge Score", "/Progress/Challenge Score/Value")] },
        Section { title: "Challenge scores", rows: &[("Beach", "/Challenge scores/Beach/Value"), ("Tunnel", "/Challenge scores/Tunnel/Value"), ("Volcano", "/Challenge scores/Volcano/Value"), ("River", "/Challenge scores/River/Value"), ("Cave", "/Challenge scores/Cave/Value"), ("Valley", "/Challenge scores/Valley/Value"), ("Rainbow Cloud", "/Challenge scores/Rainbow Cloud/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Report scores", path: "/Report scores", name: &[], only: &[], names: &[], cols: &[("Score", "/Value")] },
    ],
};

pub const RUSH: Spec = Spec {
    name: "Sonic Rush",
    tab: "Progress",
    accent: (40, 90, 200),
    kind: Some(crate::fmt::classics::more::RUSH),
    markers: &[],
    subtitle: "An emulator's save file.",
    tiles: &[],
    sections: &[
        Section { title: "Characters", rows: &[("Progress: Sonic", "/Characters/Progress: Sonic/Value"), ("Progress: Blaze", "/Characters/Progress: Blaze/Value"), ("Lives: Sonic", "/Characters/Lives: Sonic/Value"), ("Lives: Blaze", "/Characters/Lives: Blaze/Value")] },
        Section { title: "Status", rows: &[("Time Attack", "/Status/Time Attack/Value"), ("Sound Test", "/Status/Sound Test/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Chaos Emeralds", path: "/Chaos Emeralds", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
        Table { title: "Scores", path: "/Scores", name: &[], only: &[], names: &[], cols: &[("Score", "/Value")] },
    ],
};
