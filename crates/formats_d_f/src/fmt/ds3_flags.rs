//! Dark Souls III event flags for bosses: (name, byte, bits that make it true), from alfizari's Dark-Souls-3-Save-Editor
//! (MIT, Copyright (c) 2024 Ahmed). Bosses of the
//! DLCs end in "(DLC)". Two entries with one name belong together.

/// Bosses, in the order of the game. The mask is every bit the game sets with the kill.
pub const BOSSES: &[(&str, u32, u16)] = &[
    ("Iudex Gundyr", 23254, 0xE0),
    ("Vordt of the Boreal Valley", 4054, 0xC0),
    ("Curse-Rotted Greatwood", 6614, 0xC0),
    ("Crystal Sage", 11736, 0x28),
    ("Abyss Watchers", 11734, 0xC0),
    ("High Lord Wolnir", 20694, 0xC0),
    ("Oceiros, the Consumed King", 4051, 0x42),
    ("Oceiros, the Consumed King", 4058, 0x02),
    ("Dancer of the Boreal Valley", 4059, 0x20),
    ("Deacons of the Deep", 15574, 0xC0),
    ("Old Demon King", 20691, 0x02),
    ("Yhorm the Giant", 21974, 0xC0),
    ("Pontiff Sulyvahn", 19416, 0x20),
    ("Aldrich, Devourer of Gods", 19414, 0x80),
    ("Dragonslayer Armour", 5334, 0x80),
    ("Nameless King", 9176, 0x21),
    ("Twin Princes", 14291, 0x03),
    ("Champion Gundyr", 23251, 0x03),
    ("Soul of Cinder", 24534, 0xC0),
    ("Champion's Gravetender (DLC)", 25815, 0x0C),
    ("Father Ariandel and Sister Friede (DLC)", 25814, 0xC0),
    ("Halflight, Spear of the Church (DLC)", 30934, 0xC0),
    ("Darkeater Midir (DLC)", 30936, 0x30),
    ("Slave Knight Gael (DLC)", 32214, 0xC0),
    ("Demon Prince (DLC)", 29654, 0x80),
];
