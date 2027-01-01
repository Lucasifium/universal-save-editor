//! Harvest Moon: Back to Nature for the PlayStation: four 8 KiB blocks. Every 128-byte frame
//! from 0x200 on holds 127 bytes of the save and the exclusive or of them. With those bytes
//! taken out, the farm lies as the game keeps it in memory: the stores from 0x23CF, three
//! chests of 64 places of six bytes (item, level, count) at 0x2421, and the farmer from 0x30F1.
//!
//! The places and the item numbers come from the published cheat list (almarsguides.com) and
//! were worked out from public saves.

use super::fields::{Builder, Checksum, Choices, Kind, OPEN};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Harvest Moon: Back to Nature save";

const BLOCKS: usize = 4;
const FRAMES: usize = 0x200;
const FRAME: usize = 0x80;
const LUMBER: usize = 0x2417;
const FODDER: usize = 0x2419;
const FISH_FOOD: usize = 0x241D;
const CHICKEN_FEED: usize = 0x241F;
const CHESTS: [(&str, usize); 3] = [("Refrigerator", 0x2421), ("Toolbox", 0x25A1), ("Shelf", 0x2721)];
const CHEST: usize = 64;
const SLOT: usize = 6;
const POWER_BERRIES: usize = 0x299B;
const STAMINA: usize = 0x30F1;
const TOOLS: usize = 0x311F;
const MONEY: usize = 0x313B;
const MEDALS: usize = 0x313F;
const RUCKSACK: [(&str, usize); 2] = [("Rucksack tools", 0x316F), ("Rucksack items", 0x319F)];

/// By number; the empty ones have no name in the list.
#[rustfmt::skip]
const ITEM_NAMES: [&str; 320] = ["(empty)", "Sickle", "Copper Sickle", "Silver Sickle", "Gold Sickle", "Mystrile Sickle", "Hoe", "Copper Hoe", "Silver Hoe", "Gold Hoe", "Mystrile Hoe", "Ax", "Copper Ax", "Silver Ax", "Gold Ax", "Mystrile Ax", "Hammer", "Copper Hammer", "Silver Hammer", "Gold Hammer", "Mystrile Hammer", "Watering Can", "Copper Watering Can", "Silver Watering Can", "Gold Watering Can", "Mystrile Watering Can", "Milker", "Clippers", "Brush", "Bell", "Animal Medicine", "Cow Miracle Potion", "Sheep Miracle Potion", "Blue Feather", "Turnip Seeds", "Potato Seeds", "Cucumber Seeds", "Strawberry Seeds", "Cabbage Seeds", "Tomato Seeds", "Corn Seeds", "Onion Seeds", "Pumpkin Seeds", "Pineapple Seeds", "Eggplant Seeds", "Carrot Seeds", "Sweet Potato Seeds", "Spinach Seeds", "Green Pepper Seeds", "Moondrop Seeds", "Pink Cat Seeds", "Magic Red Seeds", "Toy Flower Seeds", "Orange Cup Seeds", "Grass Seeds", "Ocarina", "Fishing Rod", "Fishing Pole", "Stone", "Big Stone", "Rock", "Stump", "Branch", "Lumber", "Weeds", "Turnip", "Potato", "Cucumber", "Strawberry", "Cabbage", "Tomato", "Corn", "Onion", "Pumpkin", "Pineapple", "Eggplant", "Carrot", "Sweet Potato", "Spinach", "Green Pepper", "Grass", "Moon Drop Flower", "Pink Cat Flower", "Blue Magic Red Flower", "Red Magic Red Flower", "Toy Flower", "Orange Cup Fruit", "Apple", "Bamboo Shoot", "Wild Grape", "Mushroom", "Poisonous Mushroom", "Truffle", "Blue Grass", "Red Grass", "Green Grass", "Mystrile", "Orichalcum", "Adamantite", "", "Basket", "Dog Ball", "Coin", "Power Berry", "Fodder", "Chicken Feed", "Fodder (2)", "Chicken Feed (2)", "Fish Food", "Rucksack Level 2", "Rucksack Level 3", "PocketStation", "Gift Wrap", "Vase", "Knife", "Frying Pan", "Pot", "Mixer", "Whisk", "Rolling Pin", "Oven", "Seasoning Set", "Gold", "Silver", "Copper", "Carp Print", "Char Print", "Catfish Print", "Squid Print", "Angler Print", "Sea Bream", "Beehive", "Fish Food (2)", "Orange Cup Fruit (2)", "Egg", "Spa-boiled Egg", "Mayonnaise S", "Mayonnaise M", "Mayonnaise L", "Milk S", "Milk M", "Milk L", "Cheese S", "Cheese M", "Cheese L", "Wool S", "Wool M", "Wool L", "Yarn S", "Yarn M", "Yarn L", "Honey", "SUGDW Apple", "Riceballs", "Bread", "Bodigizer", "Bodigizer XL", "Turbojolt", "Turbojolt XL", "Wine", "Grape Juice", "Fish L", "Fish M", "Fish S", "Gift", "Oil", "Flour", "Curry Powder", "Set Meal", "Wild Grape Wine", "Milk", "Water", "Snowcone", "Veggie Pancake", "Fried Rice", "Stir Fry", "Miso Soup", "Stew", "Curry", "Salad", "Fruit Juice", "Veggie Juice", "Mixed Juice", "Sandwich", "Pickled Turnips", "Fries", "Pickles", "Strawberry Jam", "Strawberry Milk", "Tomato Juice", "Popcorn", "Pumpkin Pudding", "Happy Eggplant", "Sweet Potato (recipe)", "Roasted Potatoes", "Greens", "Scrambled Eggs", "Omelet", "Boiled Egg", "Hot Milk", "Butter", "Cheese Cake", "Cheese Fondue", "Apple Jam", "Apple Pie", "Bamboo Rice", "Mushroom Rice", "Truffle Rice", "Grape Jam", "Sushi", "Chirashi Sushi", "Jam Bun", "Raisin Bread", "Dinner Roll", "Sashimi", "Grilled Fish", "Pizza", "Pasta", "Noodles", "Curry Noodles", "Tempura Noodles", "Fried Noodles", "Tempura", "Cookie", "Ice Cream", "Cake", "Food Fiasco", "Milk G", "Cheese G", "Mayonnaise G", "Yarn G", "Wool G", "Egg G", "Can", "Message In Bottle", "Boot", "Dead Fish", "Carp", "Char", "Catfish", "Squid", "Angler", "Sea Bream (2)", "Chocolate", "Chocolate Cookies", "Chocolate Cake", "Moonview Dumplings", "Bracelet", "Necklace", "Earrings", "Bandage", "Relax Tea Leaves", "Relaxation Tea", "Fruit Latte", "Veggie Latte", "Mixed Latte", "Perfume", "Cliff's Photo", "Letter", "Invitation", "Woodcutter Book", "Picturebook Of People", "Adult Dog", "Young Dog", "Cat", "Chicken", "Chick", "White Rabbit", "Brown Rabbit", "Squirrel", "Fox", "Monkey", "Snake", "Crab", "Butterfly", "Butterfly 2", "Beetle", "Stag Beetle", "Cicada", "Dragonfly", "Cricket", "Lady Bug", "Grasshopper", "Triangle Sandwich", "Deluxe Sandwich", "Riceball", "Red Bean Bun", "Pizza (2)", "Meat", "Toast", "Egg N", "Egg G (2)", "Egg E", "Popuri's Egg", "Mystic Berry", "Unclear Message In Bottle", "Spring Seeds", "Summer Seeds", "Spring Seeds (2)", "Toy Chick", "Cow Reins", "God Map", "Ketchup", "Rice Omelet", "Salad (2)", "Apple Pie (2)", "Cheese Cake (2)", "Cookie (2)", "Water (2)", "Roasted Corn", "Pasta (2)", "Pizza (3)", "Junk Ore", "Aja Grapes", "Dead Weed", "Winter Stone", "Winter Branch", "Winter Lumber", "Water (3)", "Mayonnaise Maker"];

/// The save with the check bytes taken out.
fn body(d: &[u8]) -> Vec<u8> {
    d[FRAMES..].chunks_exact(FRAME).flat_map(|f| &f[..FRAME - 1]).copied().collect()
}

fn xor(f: &[u8]) -> u8 {
    f.iter().fold(0, |x, b| x ^ b)
}

/// The edited save in its frames again.
fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for (f, b) in out[FRAMES..].chunks_exact_mut(FRAME).zip(inner.chunks_exact(FRAME - 1)) {
        f[..FRAME - 1].copy_from_slice(b);
        f[FRAME - 1] = xor(b);
    }
    out
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, BLOCKS) && title(d).starts_with("HARVEST MOON FILE") && d[FRAMES..].chunks_exact(FRAME).all(|f| xor(f) == 0)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Harvest Moon: Back to Nature save").into());
    }
    let inner = body(d);
    let mut b = Builder::new(&inner);
    b.inside(d, put);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Money"], MONEY, Kind::U32, 0, OPEN);
    b.ranged(&["General", "Medals"], MEDALS, Kind::U32, 0, OPEN);
    for (name, at) in [("Lumber", LUMBER), ("Fodder", FODDER), ("Chicken feed", CHICKEN_FEED), ("Fish food", FISH_FOOD)] {
        b.ranged(&["General", name], at, Kind::U16, 0, OPEN);
    }
    b.ranged(&["General", "Stamina"], STAMINA, Kind::U16, 0, 200);
    b.ranged(&["General", "Max stamina"], STAMINA + 2, Kind::U16, 1, 200);
    b.ranged(&["General", "Power Berries eaten"], POWER_BERRIES, Kind::U16, 0, 10);
    for (i, name) in ["Sickle", "Hoe", "Ax", "Hammer", "Watering can"].iter().enumerate() {
        b.ranged(&["Tool experience", name], TOOLS + i * 2, Kind::U16, 0, 65_535);
    }
    let items = Choices::new(&ITEM_NAMES.iter().enumerate().filter(|(_, n)| !n.is_empty()).map(|(i, n)| (n.to_string(), i as u64)).collect::<Vec<_>>());
    for ((table, start), places) in RUCKSACK.into_iter().map(|t| (t, 8)).chain(CHESTS.into_iter().map(|t| (t, CHEST))) {
        for i in 0..places {
            let (row, at) = (format!("Item slot {}", i + 1), start + i * SLOT);
            b.pick_from(&[table, &row, "Item"], at, Kind::U16, &items);
            b.ranged(&[table, &row, "Quantity"], at + 4, Kind::U16, 0, 99);
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_frames() {
        let mut d = vec![0u8; 0x8000];
        d[..4].copy_from_slice(b"SC\x13\x04");
        for (i, c) in b"HARVEST MOON FILE".iter().enumerate() {
            let w: u16 = if *c == b' ' { 0x8140 } else { 0x8260 + u16::from(c - b'A') };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        let mut inner = body(&d);
        inner[MONEY..MONEY + 2].copy_from_slice(&18_260u16.to_le_bytes());
        inner[CHESTS[1].1] = 0x36;
        inner[CHESTS[1].1 + 4] = 4;
        let d = put(&d, &inner);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Toolbox/Item slot 1/Item").unwrap(), "Grass Seeds");
        doc.set("/General/Money", 9_000_000.into()).unwrap();
        doc.set("/General/Lumber", 999.into()).unwrap();
        doc.set("/Refrigerator/Item slot 64/Item", "Cake".into()).unwrap();
        doc.set("/Refrigerator/Item slot 64/Quantity", 9.into()).unwrap();
        doc.set("/Rucksack tools/Item slot 8/Item", "Milker".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(doc.agrees_with(&parse(&out).unwrap()));
        let inner = body(&out);
        assert_eq!(inner[LUMBER..LUMBER + 2], 999u16.to_le_bytes());
        assert_eq!(inner[CHESTS[1].1 - 2], 9);
        let mut bad = out;
        bad[0x400] ^= 1;
        assert!(!looks_like(&bad));
    }
}
