//! Schedule I: items with their stack sizes, qualities and packaging. Game names stay as they are.

pub const INVENTORY: &str = "Schedule I: inventory";
pub const STORAGE: &str = "Schedule I: storage";
pub const PROPERTY: &str = "Schedule I: property";
pub const PEOPLE: &str = "Schedule I: people";
pub const PRODUCTS: &str = "Schedule I: products";
/// The mark on a dealer who works for the player.
pub const RECRUITED: &str = "Recruited";

/// How an item's entry is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Plain,
    /// Has a quality.
    Graded,
    Weed,
    Meth,
    Cocaine,
    Shroom,
}

/// `(id, name, sort, stack size, only in game version 0.4 and later)`.
pub type Item = (&'static str, &'static str, Sort, i64, bool);

/// cap: stack sizes are the full stacks found in saves of versions 0.3 and 0.4.
pub const ITEMS: &[Item] = {
    use Sort::*;
    &[
        ("ogkush", "OG Kush", Weed, 20, false),
        ("sourdiesel", "Sour Diesel", Weed, 20, false),
        ("greencrack", "Green Crack", Weed, 20, false),
        ("granddaddypurple", "Granddaddy Purple", Weed, 20, false),
        ("meth", "Meth", Meth, 20, false),
        ("cocaine", "Cocaine", Cocaine, 20, false),
        ("shroom", "Shroom", Shroom, 20, true),
        ("cuke", "Cuke", Plain, 20, false),
        ("banana", "Banana", Plain, 20, false),
        ("paracetamol", "Paracetamol", Plain, 20, false),
        ("donut", "Donut", Plain, 20, false),
        ("viagor", "Viagor", Plain, 20, true),
        ("mouthwash", "Mouth Wash", Plain, 20, false),
        ("flumedicine", "Flu Medicine", Plain, 20, false),
        ("gasoline", "Gasoline", Plain, 20, false),
        ("energydrink", "Energy Drink", Plain, 20, false),
        ("motoroil", "Motor Oil", Plain, 20, false),
        ("megabean", "Mega Bean", Plain, 20, false),
        ("chili", "Chili", Plain, 20, false),
        ("battery", "Battery", Plain, 20, false),
        ("iodine", "Iodine", Plain, 20, false),
        ("addy", "Addy", Plain, 20, false),
        ("horsesemen", "Horse Semen", Plain, 20, false),
        ("baggie", "Baggie", Plain, 20, false),
        ("jar", "Jar", Plain, 20, false),
        ("soil", "Soil", Plain, 10, false),
        ("longlifesoil", "Long-Life Soil", Plain, 10, false),
        ("extralonglifesoil", "Extra Long-Life Soil", Plain, 10, false),
        ("fertilizer", "Fertilizer", Plain, 10, false),
        ("pgr", "PGR", Plain, 10, false),
        ("speedgrow", "Speed Grow", Plain, 10, false),
        ("ogkushseed", "OG Kush Seed", Plain, 10, false),
        ("sourdieselseed", "Sour Diesel Seed", Plain, 10, false),
        ("greencrackseed", "Green Crack Seed", Plain, 10, false),
        ("granddaddypurpleseed", "Granddaddy Purple Seed", Plain, 10, false),
        ("cocaseed", "Coca Seed", Plain, 10, false),
        ("shroomspawn", "Shroom Spawn", Plain, 10, true),
        ("mushroomsubstrate", "Mushroom Substrate", Plain, 10, true),
        ("cocaleaf", "Coca Leaf", Graded, 20, false),
        ("cocainebase", "Cocaine Base", Graded, 20, false),
        ("acid", "Acid", Plain, 10, false),
        ("phosphorus", "Phosphorus", Plain, 10, false),
        ("lowqualitypseudo", "Low-Quality Pseudo", Graded, 10, false),
        ("pseudo", "Pseudo", Graded, 10, false),
        ("highqualitypseudo", "High-Quality Pseudo", Graded, 10, false),
        ("liquidmeth", "Liquid Meth", Graded, 10, false),
        ("trashbag", "Trash Bag", Plain, 10, false),
        ("goldbar", "Gold Bar", Plain, 10, false),
        ("trimmers", "Trimmers", Plain, 1, false),
        ("electrictrimmers", "Electric Trimmers", Plain, 1, false),
        ("baseballbat", "Baseball Bat", Plain, 1, false),
        ("machete", "Machete", Plain, 1, false),
        ("skateboard", "Skateboard", Plain, 1, false),
        ("goldenskateboard", "Golden Skateboard", Plain, 1, false),
        ("moisturepreservingpot", "Moisture-Preserving Pot", Plain, 1, false),
        ("airpot", "Air Pot", Plain, 1, false),
        ("fullspectrumgrowlight", "Full Spectrum Grow Light", Plain, 1, false),
        ("suspensionrack", "Suspension Rack", Plain, 1, false),
        ("dryingrack", "Drying Rack", Plain, 1, false),
        ("smallstoragerack", "Small Storage Rack", Plain, 1, false),
        ("mediumstoragerack", "Medium Storage Rack", Plain, 1, false),
        ("largestoragerack", "Large Storage Rack", Plain, 1, false),
        ("packagingstationmk2", "Packaging Station Mk II", Plain, 1, false),
        ("mixingstationmk2", "Mixing Station Mk II", Plain, 1, false),
        ("chemistrystation", "Chemistry Station", Plain, 1, false),
        ("laboven", "Lab Oven", Plain, 1, false),
        ("cauldron", "Cauldron", Plain, 1, false),
        ("brickpress", "Brick Press", Plain, 1, false),
        ("bed", "Bed", Plain, 1, false),
        ("safe", "Safe", Plain, 1, false),
    ]
};

pub const QUALITIES: [&str; 5] = ["Trash", "Poor", "Standard", "Premium", "Heavenly"];
/// What a product can be packed in.
pub const PACKAGES: [(&str, &str); 3] = [("baggie", "Baggie"), ("jar", "Jar"), ("brick", "Brick")];
/// The most any one product sells for.
pub const TOP_PRICE: i64 = 999;
/// cap: the most cash one slot of a rack holds.
pub const RACK_CASH: f64 = 1000.0;
/// Full relationship.
pub const FRIEND: f64 = 5.0;
