//! TUNIC: the game's own word for each thing the fox can own, and its name.

/// Gear on the item buttons and what is always carried.
pub const GEAR: [(&str, &str); 10] = [
    ("Stick", "Stick"),
    ("Sword", "Sword"),
    ("Shield", "Shield"),
    ("Lantern", "Lantern"),
    ("Techbow", "Magic Wand"),
    ("Stundagger", "Magic Dagger"),
    ("Wand", "Magic Orb"),
    ("Shotgun", "Gun"),
    ("SlowmoItem", "Hourglass"),
    ("Hyperdash", "Hero's Laurels"),
];

pub const CARDS: [(&str, &str); 15] = [
    ("Trinket - Walk Speed Plus", "Anklet"),
    ("Trinket - Parry Window", "Aura's Gem"),
    ("Trinket - IFrames", "Bone Card"),
    ("Trinket - Block Plus", "Bracer"),
    ("Trinket - BTSR", "Cyan Peril Ring"),
    ("Trinket - Fast Icedagger", "Dagger Strap"),
    ("Trinket - Glass Cannon", "Glass Cannon"),
    ("Trinket - MP Flasks", "Inverted Ash"),
    ("Trinket - Bloodstain Plus", "Louder Echo"),
    ("Trinket - Heartdrops", "Lucky Cup"),
    ("Trinket - Bloodstain MP", "Magic Echo"),
    ("Trinket - RTSR", "Orange Peril Ring"),
    ("Trinket - Stamina Recharge Plus", "Perfume"),
    ("Mask", "Scavenger Mask"),
    ("Trinket - Attack Up Defense Down", "Tincture"),
];

pub const TROPHIES: [(&str, &str); 12] = [
    ("GoldenTrophy_1", "Mr Mayor"),
    ("GoldenTrophy_2", "Secret Legend"),
    ("GoldenTrophy_3", "Sacred Geometry"),
    ("GoldenTrophy_4", "Vintage"),
    ("GoldenTrophy_5", "Just Some Pals"),
    ("GoldenTrophy_6", "Regal Weasel"),
    ("GoldenTrophy_7", "Spring Falls"),
    ("GoldenTrophy_8", "Power Up"),
    ("GoldenTrophy_9", "Back To Work"),
    ("GoldenTrophy_10", "Phonomath"),
    ("GoldenTrophy_11", "Dusty"),
    ("GoldenTrophy_12", "Forever Friend"),
];

pub const RELICS: [&str; 6] = ["Relic - Hero Sword", "Relic - Hero Crown", "Relic - Hero Water", "Relic - Hero Pendant HP", "Relic - Hero Pendant SP", "Relic - Hero Pendant MP"];

pub const LEVELS: [&str; 6] = ["Level Up - Attack", "Level Up - DamageResist", "Level Up - PotionEfficiency", "Level Up - Health", "Level Up - Stamina", "Level Up - Magic"];

/// How many more cards can be worn at once.
pub const SLOTS: &str = "Trinket Slot";

/// What is counted.
const COUNTS: [&str; 18] = [
    "MoneySmall",
    "Flask Container",
    "Flask Shard",
    "Berry_HP",
    "Berry_MP",
    "Pepper",
    "Ivy",
    "Bait",
    "Piggybank L1",
    "Firecracker",
    "Firebomb",
    "Ice Bomb",
    "Trinket Coin",
    "Upgrade Offering - Attack - Tooth",
    "Upgrade Offering - DamageResist - Effigy",
    "Upgrade Offering - Health HP - Flower",
    "Upgrade Offering - Stamina SP - Feather",
    "Upgrade Offering - Magic MP - Mushroom",
];

/// The manual's sheets, two pages on each.
pub const SHEETS: usize = 28;

pub fn carried(word: &str) -> String {
    format!("inventory quantity {word}")
}

pub fn sheet(n: usize) -> String {
    format!("unlocked page {n}")
}

/// The names of the lines the game writes only once the fox has the thing.
pub fn lines() -> impl Iterator<Item = String> {
    let things = GEAR.iter().chain(&CARDS).chain(&TROPHIES).map(|t| t.0);
    things.chain(RELICS).chain(LEVELS).chain([SLOTS, "Upgrade Offering - PotionEfficiency Swig - Ash"]).chain(COUNTS).map(carried).chain((0..SHEETS).map(sheet))
}
