//! Item numbers of The Messenger with their names.

/// What the shop takes, and its number.
pub const SHARDS: (i64, &str) = (0, "Time Shards");

/// What gets Ninja to new places.
pub const GEAR: [(i64, &str); 4] = [(7, "Climbing Claws"), (6, "Wingsuit"), (4, "Rope Dart"), (40, "Lightfoot Tabi")];
/// The rest of what a slot can carry that has a name in the game; upgrades from the shop have none here.
pub const OTHERS: [(i64, &str); 24] = [
    (2, "Heart Container"),
    (11, "Key of Courage"),
    (12, "Key of Hope"),
    (13, "Key of Love"),
    (14, "Key of Strength"),
    (15, "Key of Chaos"),
    (16, "Key of Symbiosis"),
    (19, "Magic Seashell"),
    (20, "Necro"),
    (21, "Acro"),
    (22, "Claustro"),
    (23, "Pyro"),
    (25, "Power Thistle"),
    (26, "Shuriken"),
    (29, "Candle"),
    (51, "Demon King Crown"),
    (52, "Map"),
    (55, "Ruxxtin's Amulet"),
    (56, "Tea Seed"),
    (57, "Astral Tea Leaves"),
    (58, "Sun Crest"),
    (59, "Moon Crest"),
    (60, "Fairy Bottle"),
    (72, "Windmill Shuriken"),
];
