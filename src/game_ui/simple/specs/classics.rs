//! The console classics of `fmt::classics`: one panel per save slot, and one column per slot in the lists.

use crate::i18n::tx;
use super::super::{Section, Spec, Table};

pub const LINKS_AWAKENING: Spec = Spec {
    name: "The Legend of Zelda: Link's Awakening",
    tab: "Link",
    accent: (70, 140, 70),
    kind: Some(crate::fmt::classics::LINKS_AWAKENING),
    markers: &[],
    subtitle: tx("Health, rupees, items, key items, instruments, dungeon items, and photos."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Finished levels, bonus rooms and the place on the map for every slot and player, with the completion rate counted again."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Kremkoins, bonus rooms and Hero's Coins for every slot, with the completion rate counted again."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("DK Coins, Bear Coins and Bonus Coins for every slot."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Lives, hearts, hats, courses and treasures of all three slots."),
    place: tx("An emulator's save file."),
    note: "",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Progression", "/Status/Progression/Slot 1"), ("Current course", "/Status/Current course/Slot 1"), ("Lives", "/Status/Lives/Slot 1"), ("Hearts", "/Status/Hearts/Slot 1"), ("Power-up", "/Status/Power-up/Slot 1"), ("Checkpoint", "/Status/Checkpoint/Slot 1"), ("Checkpoint course", "/Status/Checkpoint course/Slot 1")] },
        Section { title: "Slot 2", rows: &[("Progression", "/Status/Progression/Slot 2"), ("Current course", "/Status/Current course/Slot 2"), ("Lives", "/Status/Lives/Slot 2"), ("Hearts", "/Status/Hearts/Slot 2"), ("Power-up", "/Status/Power-up/Slot 2"), ("Checkpoint", "/Status/Checkpoint/Slot 2"), ("Checkpoint course", "/Status/Checkpoint course/Slot 2")] },
        Section { title: "Slot 3", rows: &[("Progression", "/Status/Progression/Slot 3"), ("Current course", "/Status/Current course/Slot 3"), ("Lives", "/Status/Lives/Slot 3"), ("Hearts", "/Status/Hearts/Slot 3"), ("Power-up", "/Status/Power-up/Slot 3"), ("Checkpoint", "/Status/Checkpoint/Slot 3"), ("Checkpoint course", "/Status/Checkpoint course/Slot 3")] },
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
    subtitle: tx("Stage coins, opened and cleared levels, treasures and picture panels."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Coins, power-ups, all 100 treasures and the musical coins."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Money, medals, minigame scores, difficulty, and the jewel pieces, CDs and Keyzers of both slots."),
    place: tx("An emulator's save file."),
    note: "",
    tiles: &[],
    sections: &[
        Section { title: "Slot 1", rows: &[("Money", "/Status/Money/Slot 1"), ("Difficulty", "/Status/Difficulty/Slot 1"), ("Medals", "/Status/Medals/Slot 1"), ("Wario's Homerun Derby", "/Status/Wario's Homerun Derby/Slot 1"), ("The Wario Hop", "/Status/The Wario Hop/Slot 1"), ("Wario's Roulette", "/Status/Wario's Roulette/Slot 1")] },
        Section { title: "Slot 2", rows: &[("Money", "/Status/Money/Slot 2"), ("Difficulty", "/Status/Difficulty/Slot 2"), ("Medals", "/Status/Medals/Slot 2"), ("Wario's Homerun Derby", "/Status/Wario's Homerun Derby/Slot 2"), ("The Wario Hop", "/Status/The Wario Hop/Slot 2"), ("Wario's Roulette", "/Status/Wario's Roulette/Slot 2")] },
        Section { title: "Status", rows: &[("Super Hard Mode", "/Status/Super Hard Mode/Value")] },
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
    subtitle: tx("Each character's zone, the Chaos Emeralds, versus records and Chao garden rings."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Unlocked characters and modes, each character's Chaos Emeralds, versus records and Chao garden rings."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Cleared acts and medals, Chao, special keys, unlocks and versus records."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Every door, switch and cleared level of all three slots."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Gold, stats, spells, super moves, equipment, ship, crew, and items."),
    place: tx("A GameCube memory card save (.gci)."),
    note: tx("An item set to 0 leaves the bag, and any other item can be added."),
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

pub const SKIES_DC: Spec = Spec {
    name: "Skies of Arcadia",
    tab: "Party",
    accent: (50, 120, 170),
    kind: Some(crate::fmt::classics::SKIES_DC),
    markers: &[],
    subtitle: tx("Gold, stats, spells, super moves, equipment, ship, crew, and items."),
    place: tx("A Dreamcast memory card save (.vms or .dci)."),
    note: tx("An item set to 0 leaves the bag, and any other item can be added."),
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
    subtitle: tx("Health, outfits, items and ammo of both characters, difficulty, unlocked extras, maps and files."),
    place: tx("A GameCube memory card save (.gci)."),
    note: tx("An amount of 65535 never runs out."),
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
    subtitle: tx("Hidden fighters and stages, 544 trophies, 699 stickers, songs, the challenge walls, coins and records."),
    place: tx("The autosv0.bin file of a Wii save, as copied off the console or out of an emulator."),
    note: "",
    tiles: &[("Golden Hammers", "/Status/Golden Hammers/Value"), ("Coins", "/Status/Coins/Value")],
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
    subtitle: tx("Stars, coins, boards, shop items, every mini-game and Mini-Game Island."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Coins, wins on every board, Bowser Land, every mini-game and the Mini-Game Coaster."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Spare copies of each of the 228 cards (those not in a deck), the Master Medals and the Challenge Machine."),
    place: tx("The save of the Game Boy Color game."),
    note: tx("Choose Continue from Diary to load the changes. Card numbers are spare copies: cards in your decks are not counted. Ticking Challenge Machine tells the game you have the Legendary cards, so the Hall of Honor no longer gives all four at once."),
    tiles: &[],
    sections: &[
    ],
    lists: &[],
    tables: &[
        Table { title: "Medals", path: "/Medals", name: &[], only: &[], names: &[], cols: &[("Won", "/Value")] },
        Table { title: "Unlocks", path: "/Unlocks", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Value")] },
        Table { title: "Cards", path: "/Cards", name: &[], only: &[], names: &[], cols: &[("Spare copies", "/Value")] },
    ],
};

pub const DKR: Spec = Spec {
    name: "Diddy Kong Racing",
    tab: "Adventure",
    accent: (200, 110, 40),
    kind: Some(crate::fmt::classics::DKR),
    markers: &[],
    subtitle: tx("Races, silver coins, bosses, trophies and keys of all three slots, plus Drumstick, T.T."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Gil, orbs, ship, airship, items, key items, and party stats."),
    place: tx("An emulator's save file."),
    note: tx("A weapon or armor that is worn is only shown: take it off in the game to change it here."),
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
    subtitle: tx("The cups of all three classes and the best times and drivers of every track."),
    place: tx("An emulator's save file."),
    note: tx("Times are in hundredths of a second: 6000 is one minute."),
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
    subtitle: tx("Meseta, the party's levels, HP, MP, stats and spells, and every item for all five slots."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("The last opponent beaten, wins, losses, circuit scores and best times for all eight slots."),
    place: tx("An emulator's save file."),
    note: tx("Times are in hundredths of a second: 6000 is one minute."),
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
    subtitle: tx("Black and White Yoshi, the trial courses, and the best scores of the story and every course."),
    place: tx("An emulator's save file."),
    note: "",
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
    subtitle: tx("Open courses, items, challenge scores, and photo scores."),
    place: tx("An emulator's save file."),
    note: tx("A Pokémon without a photo in the report has no score to change."),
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
    subtitle: tx("How far Sonic and Blaze have come, lives, Chaos Emeralds, Time Attack, the sound test and the score of every act."),
    place: tx("An emulator's save file."),
    note: "",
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

pub const SOLATOROBO: Spec = Spec {
    name: "Solatorobo: Red the Hunter",
    tab: "Progress",
    accent: (200, 70, 40),
    kind: Some(crate::fmt::classics::more::discs::SOLATOROBO),
    markers: &[],
    subtitle: tx("Level, rings, P Crystals, hunter rank, robot parts, fuselages, quests, songs and theater scenes."),
    place: tx("An emulator's save file."),
    note: "",
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Level", "/Status/Level/Value"), ("Experience", "/Status/Experience/Value"), ("Rings", "/Status/Rings/Value"), ("P Crystals", "/Status/P Crystals/Value"), ("Hunter Rank", "/Status/Hunter Rank/Value"), ("Quest Points", "/Status/Quest Points/Value"), ("Tune Points", "/Status/Tune Points/Value"), ("Fishing Points", "/Status/Fishing Points/Value")] },
        Section { title: "Unlocks", rows: &[("Customize menu", "/Unlocks/Customize menu/Value"), ("Change Type menu", "/Unlocks/Change Type menu/Value")] },
        Section { title: "Library", rows: &[("Enemies beaten", "/Library/Enemies beaten/Value"), ("Rings collected", "/Library/Rings collected/Value"), ("Ships harpooned", "/Library/Ships harpooned/Value"), ("Steps", "/Library/Steps/Value"), ("Talks with people", "/Library/Talks with people/Value"), ("Objects broken", "/Library/Objects broken/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Fuselages", path: "/Fuselages", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Crafts", path: "/Crafts", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Parts", path: "/Parts", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Quests", path: "/Quests", name: &[], only: &[], names: &[], cols: &[("Progress", "/Value")] },
        Table { title: "Songs", path: "/Songs", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Unlocked"), ("Bought", "/Bought")] },
        Table { title: "Theater", path: "/Theater", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Unlocked"), ("Bought", "/Bought")] },
    ],
};

pub const MURAMASA: Spec = Spec {
    name: "Muramasa: The Demon Blade",
    tab: "Status",
    accent: (150, 40, 60),
    kind: Some(crate::fmt::classics::more::discs::MURAMASA),
    markers: &[],
    subtitle: tx("Level, money, spirit, souls, items, accessories, books, and difficulty."),
    place: tx("A decrypted save.dat."),
    note: "",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Slot 1: Kisuke", "/Slot 1: Kisuke"), ("Slot 1: Momohime", "/Slot 1: Momohime"), ("Slot 2: Kisuke", "/Slot 2: Kisuke"), ("Slot 2: Momohime", "/Slot 2: Momohime"), ("Slot 3: Kisuke", "/Slot 3: Kisuke"), ("Slot 3: Momohime", "/Slot 3: Momohime"), ("Slot 4: Kisuke", "/Slot 4: Kisuke"), ("Slot 4: Momohime", "/Slot 4: Momohime"), ("Slot 5: Kisuke", "/Slot 5: Kisuke"), ("Slot 5: Momohime", "/Slot 5: Momohime")] },
        Table { title: "Recovery", path: "/Recovery", name: &[], only: &[], names: &[], cols: &[("Slot 1: Kisuke", "/Slot 1: Kisuke"), ("Slot 1: Momohime", "/Slot 1: Momohime"), ("Slot 2: Kisuke", "/Slot 2: Kisuke"), ("Slot 2: Momohime", "/Slot 2: Momohime"), ("Slot 3: Kisuke", "/Slot 3: Kisuke"), ("Slot 3: Momohime", "/Slot 3: Momohime"), ("Slot 4: Kisuke", "/Slot 4: Kisuke"), ("Slot 4: Momohime", "/Slot 4: Momohime"), ("Slot 5: Kisuke", "/Slot 5: Kisuke"), ("Slot 5: Momohime", "/Slot 5: Momohime")] },
        Table { title: "Supplies", path: "/Supplies", name: &[], only: &[], names: &[], cols: &[("Slot 1: Kisuke", "/Slot 1: Kisuke"), ("Slot 1: Momohime", "/Slot 1: Momohime"), ("Slot 2: Kisuke", "/Slot 2: Kisuke"), ("Slot 2: Momohime", "/Slot 2: Momohime"), ("Slot 3: Kisuke", "/Slot 3: Kisuke"), ("Slot 3: Momohime", "/Slot 3: Momohime"), ("Slot 4: Kisuke", "/Slot 4: Kisuke"), ("Slot 4: Momohime", "/Slot 4: Momohime"), ("Slot 5: Kisuke", "/Slot 5: Kisuke"), ("Slot 5: Momohime", "/Slot 5: Momohime")] },
        Table { title: "Ingredients", path: "/Ingredients", name: &[], only: &[], names: &[], cols: &[("Slot 1: Kisuke", "/Slot 1: Kisuke"), ("Slot 1: Momohime", "/Slot 1: Momohime"), ("Slot 2: Kisuke", "/Slot 2: Kisuke"), ("Slot 2: Momohime", "/Slot 2: Momohime"), ("Slot 3: Kisuke", "/Slot 3: Kisuke"), ("Slot 3: Momohime", "/Slot 3: Momohime"), ("Slot 4: Kisuke", "/Slot 4: Kisuke"), ("Slot 4: Momohime", "/Slot 4: Momohime"), ("Slot 5: Kisuke", "/Slot 5: Kisuke"), ("Slot 5: Momohime", "/Slot 5: Momohime")] },
        Table { title: "Accessories", path: "/Accessories", name: &[], only: &[], names: &[], cols: &[("Slot 1: Kisuke", "/Slot 1: Kisuke"), ("Slot 1: Momohime", "/Slot 1: Momohime"), ("Slot 2: Kisuke", "/Slot 2: Kisuke"), ("Slot 2: Momohime", "/Slot 2: Momohime"), ("Slot 3: Kisuke", "/Slot 3: Kisuke"), ("Slot 3: Momohime", "/Slot 3: Momohime"), ("Slot 4: Kisuke", "/Slot 4: Kisuke"), ("Slot 4: Momohime", "/Slot 4: Momohime"), ("Slot 5: Kisuke", "/Slot 5: Kisuke"), ("Slot 5: Momohime", "/Slot 5: Momohime")] },
        Table { title: "Books", path: "/Books", name: &[], only: &[], names: &[], cols: &[("Slot 1: Kisuke", "/Slot 1: Kisuke"), ("Slot 1: Momohime", "/Slot 1: Momohime"), ("Slot 2: Kisuke", "/Slot 2: Kisuke"), ("Slot 2: Momohime", "/Slot 2: Momohime"), ("Slot 3: Kisuke", "/Slot 3: Kisuke"), ("Slot 3: Momohime", "/Slot 3: Momohime"), ("Slot 4: Kisuke", "/Slot 4: Kisuke"), ("Slot 4: Momohime", "/Slot 4: Momohime"), ("Slot 5: Kisuke", "/Slot 5: Kisuke"), ("Slot 5: Momohime", "/Slot 5: Momohime")] },
        Table { title: "Difficulty", path: "/Difficulty", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5")] },
    ],
};

pub const SA2: Spec = Spec {
    name: "Sonic Adventure 2",
    tab: "Progress",
    accent: (70, 130, 230),
    kind: Some(crate::fmt::classics::more::discs::SONIC),
    markers: &[],
    subtitle: tx("Story progress, ranks, scores, times, upgrades, lives, rings, and Chao."),
    place: "",
    note: tx("Times are in hundredths of a second: 6000 is one minute."),
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Lives", "/Status/Lives/Value"), ("Total rings", "/Status/Total rings/Value"), ("Emblems", "/Status/Emblems/Value"), ("Hero story", "/Status/Hero story/Value"), ("Dark story", "/Status/Dark story/Value"), ("Last story", "/Status/Last story/Value"), ("2P battles won: Player 1", "/Status/2P battles won: Player 1/Value"), ("2P battles won: Player 2", "/Status/2P battles won: Player 2/Value"), ("Green Hill Zone", "/Status/Green Hill Zone/Value")] },
        Section { title: "Boss attack", rows: &[("Hero story bosses", "/Boss attack/Hero story bosses/Value"), ("Dark story bosses", "/Boss attack/Dark story bosses/Value"), ("All bosses", "/Boss attack/All bosses/Value")] },
        Section { title: "Chao gardens", rows: &[("Sonic", "/Chao gardens/Sonic/Value"), ("Tails", "/Chao gardens/Tails/Value"), ("Knuckles", "/Chao gardens/Knuckles/Value"), ("Shadow", "/Chao gardens/Shadow/Value"), ("Eggman", "/Chao gardens/Eggman/Value"), ("Rouge", "/Chao gardens/Rouge/Value")] },
        Section { title: "Chao races and karate", rows: &[("Chao Race: visited", "/Chao races and karate/Chao Race: visited/Value"), ("Chao Race: Beginner", "/Chao races and karate/Chao Race: Beginner/Value"), ("Chao Race: Jewel", "/Chao races and karate/Chao Race: Jewel/Value"), ("Chao Race: Challenge", "/Chao races and karate/Chao Race: Challenge/Value"), ("Chao Race: Hero", "/Chao races and karate/Chao Race: Hero/Value"), ("Chao Race: Dark", "/Chao races and karate/Chao Race: Dark/Value"), ("Chao Karate: visited", "/Chao races and karate/Chao Karate: visited/Value"), ("Chao Karate: Beginner", "/Chao races and karate/Chao Karate: Beginner/Value"), ("Chao Karate: Standard", "/Chao races and karate/Chao Karate: Standard/Value"), ("Chao Karate: Expert", "/Chao races and karate/Chao Karate: Expert/Value"), ("Chao Karate: Super", "/Chao races and karate/Chao Karate: Super/Value")] },
        Section { title: "Kart racing", rows: &[("Sonic", "/Kart racing/Sonic/Value"), ("Omochao", "/Kart racing/Omochao/Value"), ("Knuckles", "/Kart racing/Knuckles/Value"), ("Shadow", "/Kart racing/Shadow/Value"), ("Eggman", "/Kart racing/Eggman/Value"), ("Eggrobo", "/Kart racing/Eggrobo/Value"), ("Beginner: cleared", "/Kart racing/Beginner: cleared/Value"), ("Beginner: best time", "/Kart racing/Beginner: best time/Value"), ("Standard: cleared", "/Kart racing/Standard: cleared/Value"), ("Standard: best time", "/Kart racing/Standard: best time/Value"), ("Expert: cleared", "/Kart racing/Expert: cleared/Value"), ("Expert: best time", "/Kart racing/Expert: best time/Value")] },
        Section { title: "Menu themes", rows: &[("Maria", "/Menu themes/Maria/Value"), ("Secretary", "/Menu themes/Secretary/Value"), ("Omochao", "/Menu themes/Omochao/Value")] },
        Section { title: "Places", rows: &[("Chao Kindergarten", "/Places/Chao Kindergarten/Value"), ("Hero Garden", "/Places/Hero Garden/Value"), ("Dark Garden", "/Places/Dark Garden/Value")] },
        Section { title: "Races", rows: &[("Beginner Race", "/Races/Beginner Race/Value"), ("Jewel Race", "/Races/Jewel Race/Value"), ("Challenge Race", "/Races/Challenge Race/Value"), ("Hero Race", "/Races/Hero Race/Value"), ("Dark Race", "/Races/Dark Race/Value"), ("Party Race", "/Races/Party Race/Value")] },
        Section { title: "Races won", rows: &[("Beginner: Crab Pool", "/Races won/Beginner: Crab Pool/Value"), ("Beginner: Stump Valley", "/Races won/Beginner: Stump Valley/Value"), ("Beginner: Mushroom Forest", "/Races won/Beginner: Mushroom Forest/Value"), ("Beginner: Block Canyon", "/Races won/Beginner: Block Canyon/Value"), ("Jewel: Aquamarine", "/Races won/Jewel: Aquamarine/Value"), ("Jewel: Topaz", "/Races won/Jewel: Topaz/Value"), ("Jewel: Peridot", "/Races won/Jewel: Peridot/Value"), ("Jewel: Garnet", "/Races won/Jewel: Garnet/Value"), ("Jewel: Onyx", "/Races won/Jewel: Onyx/Value"), ("Jewel: Diamond", "/Races won/Jewel: Diamond/Value"), ("Challenge", "/Races won/Challenge/Value"), ("Hero", "/Races won/Hero/Value"), ("Dark", "/Races won/Dark/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Upgrades", path: "/Upgrades", name: &[], only: &[], names: &[], cols: &[("Owned", "/Value")] },
        Table { title: "Ranks", path: "/Ranks", name: &[], only: &[], names: &[], cols: &[("Mission 1", "/Mission 1"), ("Mission 2", "/Mission 2"), ("Mission 3", "/Mission 3"), ("Mission 4", "/Mission 4"), ("Mission 5", "/Mission 5")] },
        Table { title: "Best scores", path: "/Best scores", name: &[], only: &[], names: &[], cols: &[("Mission 1", "/Mission 1"), ("Mission 2", "/Mission 2"), ("Mission 3", "/Mission 3"), ("Mission 4", "/Mission 4"), ("Mission 5", "/Mission 5")] },
        Table { title: "Best times", path: "/Best times", name: &[], only: &[], names: &[], cols: &[("Mission 1", "/Mission 1"), ("Mission 2", "/Mission 2"), ("Mission 3", "/Mission 3"), ("Mission 4", "/Mission 4"), ("Mission 5", "/Mission 5")] },
        Table { title: "Most rings", path: "/Most rings", name: &[], only: &[], names: &[], cols: &[("Mission 1", "/Mission 1"), ("Mission 2", "/Mission 2"), ("Mission 3", "/Mission 3"), ("Mission 4", "/Mission 4"), ("Mission 5", "/Mission 5")] },
        Table { title: "Chao", path: "/About", name: &[], only: &[], names: &[], cols: &[("Type", "/Type"), ("Garden", "/Garden"), ("Karate rank", "/Karate rank"), ("Happiness", "/Happiness")] },
        Table { title: "Stat levels", path: "/Stat levels", name: &[], only: &[], names: &[], cols: &[("Swim", "/Swim"), ("Fly", "/Fly"), ("Run", "/Run"), ("Power", "/Power"), ("Stamina", "/Stamina"), ("Luck", "/Luck"), ("Intelligence", "/Intelligence")] },
        Table { title: "Stat points", path: "/Stat points", name: &[], only: &[], names: &[], cols: &[("Swim", "/Swim"), ("Fly", "/Fly"), ("Run", "/Run"), ("Power", "/Power"), ("Stamina", "/Stamina"), ("Luck", "/Luck"), ("Intelligence", "/Intelligence")] },
        Table { title: "Stat grades", path: "/Stat grades", name: &[], only: &[], names: &[], cols: &[("Swim", "/Swim"), ("Fly", "/Fly"), ("Run", "/Run"), ("Power", "/Power"), ("Stamina", "/Stamina"), ("Luck", "/Luck"), ("Intelligence", "/Intelligence")] },
        Table { title: "Looks", path: "/Looks", name: &[], only: &[], names: &[], cols: &[("Color", "/Color"), ("Jewel", "/Jewel"), ("Eyes", "/Eyes"), ("Mouth", "/Mouth"), ("Emote ball", "/Emote ball"), ("Hat", "/Hat"), ("Medal", "/Medal"), ("Shiny", "/Shiny")] },
        Table { title: "Animal parts", path: "/Animal parts", name: &[], only: &[], names: &[], cols: &[("Arms", "/Arms"), ("Ears", "/Ears"), ("Forehead", "/Forehead"), ("Horns", "/Horns"), ("Legs", "/Legs"), ("Tail", "/Tail"), ("Wings", "/Wings")] },
        Table { title: "Race medals", path: "/Race medals", name: &[], only: &[], names: &[], cols: &[("Beginner", "/Beginner"), ("Aquamarine", "/Aquamarine"), ("Topaz", "/Topaz"), ("Peridot", "/Peridot"), ("Garnet", "/Garnet"), ("Onyx", "/Onyx"), ("Diamond", "/Diamond"), ("Challenge", "/Challenge"), ("Hero", "/Hero"), ("Dark", "/Dark")] },
        Table { title: "Drawings", path: "/Drawings", name: &[], only: &[], names: &[], cols: &[("Drawing 1", "/Drawing 1"), ("Drawing 2", "/Drawing 2"), ("Drawing 3", "/Drawing 3"), ("Drawing 4", "/Drawing 4"), ("Drawing 5", "/Drawing 5")] },
        Table { title: "Songs", path: "/Songs", name: &[], only: &[], names: &[], cols: &[("Song 1", "/Song 1"), ("Song 2", "/Song 2"), ("Song 3", "/Song 3"), ("Song 4", "/Song 4"), ("Song 5", "/Song 5")] },
        Table { title: "Instruments", path: "/Instruments", name: &[], only: &[], names: &[], cols: &[("Bell", "/Bell"), ("Castanets", "/Castanets"), ("Cymbals", "/Cymbals"), ("Drum", "/Drum"), ("Flute", "/Flute"), ("Maracas", "/Maracas"), ("Trumpet", "/Trumpet"), ("Tambourine", "/Tambourine")] },
        Table { title: "Dances", path: "/Dances", name: &[], only: &[], names: &[], cols: &[("Shake dance", "/Shake dance"), ("Spin dance", "/Spin dance"), ("Step dance", "/Step dance"), ("Go go dance", "/Go go dance"), ("Exercise", "/Exercise")] },
    ],
};

pub const SHINING_FORCE3: Spec = Spec {
    name: "Shining Force III",
    tab: "Status",
    accent: (60, 110, 190),
    kind: Some(crate::fmt::classics::more::quests::FORCE),
    markers: &[],
    subtitle: tx("Gold, difficulty, everyone's level, stats, items and spells, and the headquarters' weapons and items."),
    place: "",
    note: tx("New equipment goes in an empty place or in the headquarters, and is put on in the game."),
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Gold", "/Status/Gold/Value"), ("Battle difficulty", "/Status/Battle difficulty/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Level", "/Level"), ("Experience", "/Experience"), ("HP", "/HP"), ("Highest HP", "/Highest HP"), ("MP", "/MP"), ("Highest MP", "/Highest MP"), ("Attack", "/Attack"), ("Defense", "/Defense"), ("Agility", "/Agility"), ("Luck", "/Luck"), ("Move", "/Move")] },
        Table { title: "Careers", path: "/Careers", name: &[], only: &[], names: &[], cols: &[("Class", "/Class"), ("Kills", "/Kills"), ("Losses", "/Losses")] },
        Table { title: "Gear", path: "/Gear", name: &[], only: &[], names: &[], cols: &[("Weapon", "/Weapon"), ("Accessory", "/Accessory"), ("Item 1", "/Item 1"), ("Item 2", "/Item 2"), ("Item 3", "/Item 3"), ("Item 4", "/Item 4")] },
        Table { title: "Spells", path: "/Spells", name: &[], only: &[], names: &[], cols: &[("Spell 1", "/Spell 1"), ("Level 1", "/Level 1"), ("Spell 2", "/Spell 2"), ("Level 2", "/Level 2"), ("Spell 3", "/Spell 3"), ("Level 3", "/Level 3"), ("Spell 4", "/Spell 4"), ("Level 4", "/Level 4")] },
        Table { title: "Headquarters: weapons", path: "/Headquarters: weapons", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
        Table { title: "Headquarters: accessories", path: "/Headquarters: accessories", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
        Table { title: "Headquarters: items", path: "/Headquarters: items", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
    ],
};

pub const HOLY_ARK: Spec = Spec {
    name: "Shining the Holy Ark",
    tab: "Status",
    accent: (120, 90, 180),
    kind: Some(crate::fmt::classics::more::quests::ARK),
    markers: &[],
    subtitle: tx("Gold, everyone's level, experience, stats, items and spells, and the pixies found."),
    place: "",
    note: tx("Items someone wears can be changed once they are taken off in the game."),
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Gold", "/Status/Gold/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Arthur", "/Arthur"), ("Melody", "/Melody"), ("Rodi", "/Rodi"), ("Basso", "/Basso"), ("Akane", "/Akane"), ("Forte", "/Forte"), ("Doyle", "/Doyle"), ("Lisa", "/Lisa")] },
        Table { title: "Bags", path: "/Bags", name: &[], only: &[], names: &[], cols: &[("Arthur", "/Arthur"), ("Melody", "/Melody"), ("Rodi", "/Rodi"), ("Basso", "/Basso"), ("Akane", "/Akane"), ("Forte", "/Forte"), ("Doyle", "/Doyle"), ("Lisa", "/Lisa")] },
        Table { title: "Spells", path: "/Spells", name: &[], only: &[], names: &[], cols: &[("Arthur", "/Arthur"), ("Melody", "/Melody"), ("Rodi", "/Rodi"), ("Basso", "/Basso"), ("Akane", "/Akane"), ("Forte", "/Forte"), ("Doyle", "/Doyle"), ("Lisa", "/Lisa")] },
        Table { title: "Pixies", path: "/Pixies", name: &[], only: &[], names: &[], cols: &[("Found", "/Value")] },
    ],
};

pub const ACTRAISER: Spec = Spec {
    name: "ActRaiser",
    tab: "Status",
    accent: (170, 130, 50),
    kind: Some(crate::fmt::classics::more::quests::ACTRAISER),
    markers: &[],
    subtitle: tx("Experience follows the level."),
    place: tx("An emulator's save file."),
    note: "",
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Value", "/Value")] },
        Table { title: "Magic and items", path: "/Magic and items", name: &[], only: &[], names: &[], cols: &[("Value", "/Value")] },
        Table { title: "Areas", path: "/Areas", name: &[], only: &[], names: &[], cols: &[("Value", "/Value")] },
        Table { title: "Scores", path: "/Scores", name: &[], only: &[], names: &[], cols: &[("Value", "/Value")] },
    ],
};

pub const GOLDEN_AXE_WARRIOR: Spec = Spec {
    name: "Golden Axe Warrior",
    tab: "Status",
    accent: (190, 90, 40),
    kind: Some(crate::fmt::classics::more::quests::WARRIOR),
    markers: &[],
    subtitle: tx("Horns, keys, life, magic, weapons, armor, items and crystals for all three slots."),
    place: tx("An emulator's save file."),
    note: tx("A full heart or magic pot is eight eighths."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Gear", path: "/Gear", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
        Table { title: "Crystals", path: "/Crystals", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3")] },
    ],
};

pub const CASTLEVANIA64: Spec = Spec {
    name: "Castlevania (Nintendo 64)",
    tab: "Status",
    accent: (150, 40, 50),
    kind: Some(crate::fmt::classics::more::voyages::CASTLEVANIA),
    markers: &[],
    subtitle: tx("Status, items, and unlocks."),
    place: tx("A Controller Pak or an emulator's save file."),
    note: tx("A key counts as found once you hold it."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4")] },
        Table { title: "Unlocks", path: "/Unlocks", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4")] },
    ],
};

pub const QUEST64: Spec = Spec {
    name: "Quest 64",
    tab: "Status",
    accent: (70, 120, 200),
    kind: Some(crate::fmt::classics::more::voyages::QUEST),
    markers: &[],
    subtitle: tx("HP, MP, agility, defense, the four elements and every healing item, wing and amulet in the bag."),
    place: "",
    note: tx("The bag holds 150 things."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5"), ("Slot 6", "/Slot 6"), ("Slot 7", "/Slot 7"), ("Slot 8", "/Slot 8"), ("Slot 9", "/Slot 9"), ("Slot 10", "/Slot 10"), ("Slot 11", "/Slot 11"), ("Slot 12", "/Slot 12"), ("Slot 13", "/Slot 13"), ("Slot 14", "/Slot 14"), ("Slot 15", "/Slot 15"), ("Slot 16", "/Slot 16")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5"), ("Slot 6", "/Slot 6"), ("Slot 7", "/Slot 7"), ("Slot 8", "/Slot 8"), ("Slot 9", "/Slot 9"), ("Slot 10", "/Slot 10"), ("Slot 11", "/Slot 11"), ("Slot 12", "/Slot 12"), ("Slot 13", "/Slot 13"), ("Slot 14", "/Slot 14"), ("Slot 15", "/Slot 15"), ("Slot 16", "/Slot 16")] },
    ],
};

pub const SONIC3K: Spec = Spec {
    name: "Sonic 3 & Knuckles",
    tab: "Sonic 3 & Knuckles",
    accent: (40, 90, 200),
    kind: Some(crate::fmt::classics::more::voyages::SONIC),
    markers: &[],
    subtitle: tx("Character, zone, lives and continues of every slot, and the Chaos Emeralds of Sonic 3 on its own."),
    place: "",
    note: tx("Sonic 3 on its own and together with Sonic & Knuckles keep separate slots."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Sonic 3 & Knuckles", path: "/Sonic 3 & Knuckles", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5"), ("Slot 6", "/Slot 6"), ("Slot 7", "/Slot 7"), ("Slot 8", "/Slot 8")] },
        Table { title: "Sonic 3", path: "/Sonic 3", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4"), ("Slot 5", "/Slot 5"), ("Slot 6", "/Slot 6")] },
    ],
};

pub const SOLEIL: Spec = Spec {
    name: "Soleil",
    tab: "Status",
    accent: (60, 140, 80),
    kind: Some(crate::fmt::classics::more::voyages::SOLEIL),
    markers: &[],
    subtitle: tx("Health, Malins, abilities, animal friends and items of every slot."),
    place: "",
    note: tx("The animals you add wait for you to pick them."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4")] },
        Table { title: "Abilities", path: "/Abilities", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4")] },
        Table { title: "Animals", path: "/Animals", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2"), ("Slot 3", "/Slot 3"), ("Slot 4", "/Slot 4")] },
    ],
};

pub const TALES_OF_PHANTASIA: Spec = Spec {
    name: "Tales of Phantasia",
    tab: "Status",
    accent: (60, 130, 170),
    kind: Some(crate::fmt::classics::more::voyages::PHANTASIA),
    markers: &[],
    subtitle: tx("Gald, character levels, HP, TP, stats, sword arts, items, food, weapons, and armor."),
    place: "",
    note: tx("A new level sets the experience, not the stats. Equipment is put on in the game."),
    tiles: &[],
    sections: &[
        Section { title: "Status", rows: &[("Gald", "/Status/Gald/Value"), ("Most hits in a combo", "/Status/Most hits in a combo/Value")] },
        Section { title: "Cress's mastery", rows: &[("Demon Fang", "/Cress's mastery/Demon Fang/Value"), ("Swallow Dance", "/Cress's mastery/Swallow Dance/Value"), ("Lightning Tiger Blade", "/Cress's mastery/Lightning Tiger Blade/Value"), ("Sword Rain: Alpha", "/Cress's mastery/Sword Rain: Alpha/Value"), ("Tiger Blade", "/Cress's mastery/Tiger Blade/Value"), ("Rising Phoenix", "/Cress's mastery/Rising Phoenix/Value"), ("Beast", "/Cress's mastery/Beast/Value"), ("Light Spear", "/Cress's mastery/Light Spear/Value"), ("Chaos Blade", "/Cress's mastery/Chaos Blade/Value"), ("Void Shift", "/Cress's mastery/Void Shift/Value"), ("Distortion Blade", "/Cress's mastery/Distortion Blade/Value")] },
    ],
    lists: &[],
    tables: &[
        Table { title: "Party", path: "/Party", name: &[], only: &[], names: &[], cols: &[("Cress", "/Cress"), ("Mint", "/Mint"), ("Arche", "/Arche"), ("Claus", "/Claus"), ("Chester", "/Chester"), ("Suzu", "/Suzu")] },
        Table { title: "Gear", path: "/Gear", name: &[], only: &[], names: &[], cols: &[("Cress", "/Cress"), ("Mint", "/Mint"), ("Arche", "/Arche"), ("Claus", "/Claus"), ("Chester", "/Chester"), ("Suzu", "/Suzu")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
        Table { title: "Food", path: "/Food", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
        Table { title: "Weapons", path: "/Weapons", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
        Table { title: "Armor", path: "/Armor", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
        Table { title: "Accessories", path: "/Accessories", name: &[], only: &[], names: &[], cols: &[("Amount", "/Value")] },
    ],
};

pub const RESCUE_TEAM: Spec = Spec {
    name: "Mystery Dungeon: Rescue Team",
    tab: "Status",
    accent: (200, 70, 60),
    kind: Some(crate::fmt::mystery_dungeon::RESCUE),
    markers: &[],
    subtitle: tx("A new level doesn't change the stats."),
    place: tx("An emulator's save file."),
    note: "",
    tiles: &[],
    sections: &[Section { title: "Status", rows: &[("Team", "/Status/Team"), ("Rank points", "/Status/Rank points"), ("Poké", "/Status/Poké"), ("Poké in the bank", "/Status/Poké in the bank")] }],
    lists: &[],
    tables: &[
        Table { title: "Pokémon", path: "/Pokémon", name: &[], only: &[], names: &[], cols: &[("Party", "/Party"), ("Level", "/Level"), ("IQ", "/IQ"), ("HP", "/HP"), ("Attack", "/Attack"), ("Sp. Atk", "/Sp. Atk"), ("Defense", "/Defense"), ("Sp. Def", "/Sp. Def"), ("Experience", "/Experience")] },
        Table { title: "Moves", path: "/Moves", name: &[], only: &[], names: &[], cols: &[("Move 1", "/Move 1"), ("Move 2", "/Move 2"), ("Move 3", "/Move 3"), ("Move 4", "/Move 4")] },
        Table { title: "Bag", path: "/Bag", name: &[], only: &[], names: &[], cols: &[("Item", "/Item"), ("Amount", "/Amount")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Gummis", path: "/Gummis", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Orbs", path: "/Orbs", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "TMs and HMs", path: "/TMs and HMs", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
    ],
};

pub const EXPLORERS_TIME: Spec = Spec {
    name: "Mystery Dungeon: Explorers of Time and Darkness",
    tab: "Status",
    accent: (60, 110, 180),
    kind: Some(crate::fmt::mystery_dungeon::TIME),
    markers: &[],
    subtitle: tx("A new level doesn't change the stats."),
    place: tx("An emulator's save file."),
    note: "",
    tiles: &[],
    sections: &[Section { title: "Status", rows: &[("Team", "/Status/Team"), ("Rank points", "/Status/Rank points"), ("Poké", "/Status/Poké"), ("Poké in the bank", "/Status/Poké in the bank")] }],
    lists: &[],
    tables: &[
        Table { title: "Pokémon", path: "/Pokémon", name: &[], only: &[], names: &[], cols: &[("Party", "/Party"), ("Level", "/Level"), ("IQ", "/IQ"), ("HP", "/HP"), ("Attack", "/Attack"), ("Sp. Atk", "/Sp. Atk"), ("Defense", "/Defense"), ("Sp. Def", "/Sp. Def"), ("Experience", "/Experience")] },
        Table { title: "Moves", path: "/Moves", name: &[], only: &[], names: &[], cols: &[("Move 1", "/Move 1"), ("Move 2", "/Move 2"), ("Move 3", "/Move 3"), ("Move 4", "/Move 4")] },
        Table { title: "Bag", path: "/Bag", name: &[], only: &[], names: &[], cols: &[("Item", "/Item"), ("Amount", "/Amount")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Gummis", path: "/Gummis", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Orbs", path: "/Orbs", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "TMs and HMs", path: "/TMs and HMs", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Exclusive items", path: "/Exclusive items", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
    ],
};

pub const EXPLORERS_SKY: Spec = Spec {
    name: "Mystery Dungeon: Explorers of Sky",
    tab: "Status",
    accent: (60, 150, 130),
    kind: Some(crate::fmt::mystery_dungeon::SKY),
    markers: &[],
    subtitle: tx("A new level doesn't change the stats."),
    place: tx("An emulator's save file."),
    note: "",
    tiles: &[],
    sections: &[Section { title: "Status", rows: &[("Team", "/Status/Team"), ("Rank points", "/Status/Rank points"), ("Poké", "/Status/Poké"), ("Poké in the bank", "/Status/Poké in the bank")] }],
    lists: &[],
    tables: &[
        Table { title: "Pokémon", path: "/Pokémon", name: &[], only: &[], names: &[], cols: &[("Party", "/Party"), ("Level", "/Level"), ("IQ", "/IQ"), ("HP", "/HP"), ("Attack", "/Attack"), ("Sp. Atk", "/Sp. Atk"), ("Defense", "/Defense"), ("Sp. Def", "/Sp. Def"), ("Experience", "/Experience")] },
        Table { title: "Moves", path: "/Moves", name: &[], only: &[], names: &[], cols: &[("Move 1", "/Move 1"), ("Move 2", "/Move 2"), ("Move 3", "/Move 3"), ("Move 4", "/Move 4")] },
        Table { title: "Bag", path: "/Bag", name: &[], only: &[], names: &[], cols: &[("Item", "/Item"), ("Amount", "/Amount")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Gummis", path: "/Gummis", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Orbs", path: "/Orbs", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "TMs and HMs", path: "/TMs and HMs", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
        Table { title: "Exclusive items", path: "/Exclusive items", name: &[], only: &[], names: &[], cols: &[("Amount", "/Amount")] },
    ],
};

pub const DOT_HEROES: Spec = Spec {
    name: "3D Dot Game Heroes",
    tab: "Status",
    accent: (60, 150, 70),
    kind: Some(crate::fmt::dot_heroes::KIND),
    markers: &[],
    subtitle: tx("Gold, life, magic, shield, bombs, arrows, potions, tools, every sword and how far it is forged, inns and bestiary."),
    place: "",
    note: tx("All potions share four bottles."),
    tiles: &[],
    sections: &[Section { title: "Status", rows: &[("Name", "/Status/Name"), ("Model", "/Status/Model"), ("Class", "/Status/Class"), ("Gold", "/Status/Gold"), ("Life (half hearts)", "/Status/Life (half hearts)"), ("Hearts", "/Status/Hearts"), ("Magic", "/Status/Magic"), ("Highest magic", "/Status/Highest magic"), ("Sword", "/Status/Sword"), ("Shield", "/Status/Shield"), ("Bomb bag", "/Status/Bomb bag"), ("Quiver", "/Status/Quiver")] }],
    lists: &[],
    tables: &[
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Count", "/Count")] },
        Table { title: "Swords", path: "/Swords", name: &[], only: &[], names: &[], cols: &[("Owned", "/Owned"), ("Potential", "/Potential"), ("Length", "/Length"), ("Width", "/Width"), ("Strength", "/Strength"), ("Spin", "/Spin"), ("Beam", "/Beam"), ("Pierce", "/Pierce"), ("Special", "/Special")] },
        Table { title: "Tools", path: "/Tools", name: &[], only: &[], names: &[], cols: &[("Owned", "/Owned")] },
        Table { title: "Warp points", path: "/Warp points", name: &[], only: &[], names: &[], cols: &[("Opened", "/Opened")] },
        Table { title: "Bestiary", path: "/Bestiary", name: &[], only: &[], names: &[], cols: &[("Seen", "/Seen")] },
    ],
};

pub const THEATRHYTHM: Spec = Spec {
    name: "Theatrhythm Final Fantasy: Curtain Call",
    tab: "Status",
    accent: (200, 150, 60),
    kind: Some(crate::fmt::theatrhythm::KIND),
    markers: &[],
    subtitle: tx("Rhythmia, character levels, resets, bonus stats, items, shards, scrolls, and cards."),
    place: "",
    note: tx("Bonus stats are those a character keeps from resets."),
    tiles: &[],
    sections: &[],
    lists: &[],
    tables: &[
        Table { title: "Status", path: "/Status", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2")] },
        Table { title: "Slot 1 characters", path: "/Slot 1 characters", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Unlocked"), ("Level", "/Level"), ("Resets", "/Resets"), ("Bonus HP", "/Bonus HP"), ("Bonus CP", "/Bonus CP"), ("Bonus Strength", "/Bonus Strength"), ("Bonus Agility", "/Bonus Agility"), ("Bonus Magic", "/Bonus Magic"), ("Bonus Luck", "/Bonus Luck"), ("Bonus Stamina", "/Bonus Stamina"), ("Bonus Spirit", "/Bonus Spirit")] },
        Table { title: "Slot 2 characters", path: "/Slot 2 characters", name: &[], only: &[], names: &[], cols: &[("Unlocked", "/Unlocked"), ("Level", "/Level"), ("Resets", "/Resets"), ("Bonus HP", "/Bonus HP"), ("Bonus CP", "/Bonus CP"), ("Bonus Strength", "/Bonus Strength"), ("Bonus Agility", "/Bonus Agility"), ("Bonus Magic", "/Bonus Magic"), ("Bonus Luck", "/Bonus Luck"), ("Bonus Stamina", "/Bonus Stamina"), ("Bonus Spirit", "/Bonus Spirit")] },
        Table { title: "Items", path: "/Items", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2")] },
        Table { title: "Shards", path: "/Shards", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2")] },
        Table { title: "Ability Scrolls", path: "/Ability Scrolls", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2")] },
        Table { title: "Quest Medleys", path: "/Quest Medleys", name: &[], only: &[], names: &[], cols: &[("Slot 1", "/Slot 1"), ("Slot 2", "/Slot 2")] },
        Table { title: "Slot 1 cards", path: "/Slot 1 cards", name: &[], only: &[], names: &[], cols: &[("Normal", "/Normal"), ("Rare", "/Rare"), ("Premium", "/Premium")] },
        Table { title: "Slot 2 cards", path: "/Slot 2 cards", name: &[], only: &[], names: &[], cols: &[("Normal", "/Normal"), ("Rare", "/Rare"), ("Premium", "/Premium")] },
    ],
};
