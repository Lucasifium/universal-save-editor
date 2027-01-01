//! Shining Resonance Refrain (`PLAYDATAn.DAT`). A plain file of one size with no checksum: every
//! count, and every character's record, is at a fixed place.
//! Offsets and names from the Shining Resonance Refrain save editor (GPL-3.0).

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

const LEN: usize = 395_264;
const HEAD: [u8; 12] = [1, 0, 0, 0, 4, 0, 0, 0, 0x8C, 0xB4, 5, 0];
const MONEY: usize = 0xD080;
const FIRST: usize = 0x58134;
const RECORD: usize = 0xF0;

/// In the order of their records.
const PEOPLE: [&str; 9] = ["Yuma", "Kirika", "Sonia", "Agnum", "Lestin", "Marion", "Rinna", "Jinas", "Excella"];

// Where each count is, a 16-bit number.
#[rustfmt::skip]
const ITEMS: [(usize, &str); 38] = [
    (0x1504, "Potion"), (0x1508, "High Potion"), (0x150c, "Ether"), (0x1510, "High Ether"),
    (0x1514, "Mana Potion"), (0x1518, "Heal Mist"), (0x151c, "Heal Blessing"), (0x1520, "Mana Mist"),
    (0x1524, "Mana Blessing"), (0x1528, "Healing Incense"), (0x152c, "Detox Bottle"), (0x1530, "Melt Bottle"),
    (0x1534, "Flash Bottle"), (0x1538, "Aroma Bottle"), (0x153c, "Cram Bottle"), (0x1540, "Water Bottle"),
    (0x1544, "Refresh Bottle"), (0x1548, "Panacea Charm"), (0x154c, "Happy Drink"),
    (0x1550, "Fighting Charge"), (0x1554, "Tough Buff"), (0x1558, "Excecider"), (0x155c, "Jiggly Flan"),
    (0x1560, "Life Soma"), (0x1564, "Magic Nectar"), (0x1568, "Elixir"), (0x156c, "Spirit Seedling"),
    (0x1570, "Spirit Tonic"), (0x15c8, "Marga Stone"), (0x15ec, "Sweet Parfait"), (0x15f0, "Marga Kebab"),
    (0x15f4, "Burning Cookbook"), (0x15f8, "Diva's Lost Item"), (0x15fc, "Fairy Doll"),
    (0x1600, "Four-Leaf Clover"), (0x1630, "Seagull Drink"), (0x1638, "Primula's Donut"),
    (0x1644, "Valentine Chocolate"),
];

#[rustfmt::skip]
const MATERIALS: [(usize, &str); 254] = [
    (0x24a4, "Insect Wing"), (0x24a8, "Facet Eyes"), (0x24ac, "Insect Fluid"), (0x24b0, "Scale Powder"),
    (0x24b4, "Vampire Serum"), (0x24b8, "Buzzing Wing"), (0x24bc, "Goblin Charm"), (0x24c0, "Goblin Kukri"),
    (0x24c4, "Goblin Loincloth"), (0x24c8, "Goblin Shoe"), (0x24cc, "Brave Heart"), (0x24d0, "Goblin Mask"),
    (0x24d4, "Thief Mask"), (0x24d8, "Hunter Mask"), (0x24dc, "Brave Mask"), (0x24e0, "Goblin Pill"),
    (0x24e4, "Topaz"), (0x24e8, "Emerald"), (0x24ec, "Onyx"), (0x24f0, "Sapphire"), (0x24f4, "Opal"),
    (0x24f8, "Ruby"), (0x24fc, "Paste Core"), (0x2500, "Green Jiggly"), (0x2504, "Yellow Bouncy"),
    (0x2508, "Purple Wiggly"), (0x250c, "Blue Squishy"), (0x2510, "Red Wobbly"), (0x2514, "Silver Stiffy"),
    (0x2518, "Rainbow Jiggly"), (0x251c, "Enduring Fire"), (0x2520, "Imp Wing"), (0x2524, "Luring Kandelaar"),
    (0x2528, "Devilish Candle"), (0x252c, "Cursed Lamp"), (0x2530, "Hell Ember"), (0x2534, "Empty Husk"),
    (0x2538, "Lantern Ring"), (0x253c, "Light Rock"), (0x2540, "Frigid Rock"), (0x2544, "Wind Rock"),
    (0x2548, "Invisible Skin"), (0x254c, "Fish Lens"), (0x2550, "Fish Oil"), (0x2554, "Flying Fish Fin"),
    (0x2558, "Sand Fish Fin"), (0x255c, "Gold Fin"), (0x2560, "Hihiiro Scale"), (0x2564, "Vocal Sac"),
    (0x2568, "Frog Tongue"), (0x256c, "Frog Oil"), (0x2570, "Poison Liver"), (0x2574, "Fire Skin"),
    (0x2578, "Thyroxine"), (0x257c, "Sticky Fluid"), (0x2580, "Hard Exo"), (0x2584, "Insulated Exo"),
    (0x2588, "Poison Tusk"), (0x258c, "Antibacterial Exo"), (0x2590, "Hound Tail"), (0x2594, "Hound Collar"),
    (0x2598, "Hell Chain"), (0x259c, "Flame Fang"), (0x25a0, "Twin-Colored Horn"),
    (0x25a4, "Twin-Colored Fur"), (0x25a8, "Hound Leg"), (0x25ac, "Sharp Beak"), (0x25b0, "Bird Legs"),
    (0x25b4, "Red Bird Feather"), (0x25b8, "White Bird Feather"), (0x25bc, "Thunderbird Combs"),
    (0x25c0, "Thunderbird Feather"), (0x25c4, "Chicken Heart"), (0x25c8, "Big Petal"),
    (0x25cc, "Shell Pollen"), (0x25d0, "Large Shell"), (0x25d4, "Sand Shell"), (0x25d8, "Immobile Shell"),
    (0x25dc, "Steel Shell"), (0x25e0, "Lizard Tail"), (0x25e4, "Lizard Liver"), (0x25e8, "Lizard Skin"),
    (0x25ec, "Lizard Scales"), (0x25f0, "Lizard Headdress"), (0x25f4, "Lizard Edge"),
    (0x25f8, "Fungus Spores"), (0x25fc, "Cordyceps"), (0x2600, "Fungus Hypha"), (0x2604, "Poison Spores"),
    (0x2608, "Cactus Leaf"), (0x260c, "Thousand Spines"), (0x2610, "Cactus Flower"),
    (0x2614, "Mistletoe Seed"), (0x2618, "Spirit Mistletoe"), (0x261c, "Tree Seedling"),
    (0x2620, "Soothing Bark"), (0x2624, "Mandragora"), (0x2628, "Miracle Herb"), (0x262c, "Statue Fragment"),
    (0x2630, "Statue Moss"), (0x2634, "Ash of Life"), (0x2638, "Warding Talisman"),
    (0x263c, "Protecting Talisman"), (0x2640, "Demon Talisman"), (0x2644, "Forbidden Talisman"),
    (0x2648, "Cracked Skull"), (0x264c, "Skullcium"), (0x2650, "Broken Bone"), (0x2654, "Rusty Sword"),
    (0x2658, "Broken Arrow"), (0x265c, "Rotting Cross"), (0x2664, "Muting Cloth"), (0x2668, "Ghost Choker"),
    (0x266c, "Cursed Words"), (0x2670, "Unseen Malice"), (0x2674, "Dark Matter"), (0x2678, "Ghost Medicine"),
    (0x267c, "Octopus Legs"), (0x2680, "Octopus Pot"), (0x2684, "Electric Suckers"), (0x2688, "Octopus Gas"),
    (0x268c, "Vitalizing Fluid"), (0x2694, "Lion-Ape Bicep"), (0x2698, "Smash Gloves"),
    (0x269c, "Deadly Gloves"), (0x26a4, "Spider Joint"), (0x26a8, "Spider Sickle"),
    (0x26b0, "Executioner Scythe"), (0x26b4, "Executioner Feet"), (0x26bc, "Predator Stomach"),
    (0x26c4, "Giant Weapon"), (0x26c8, "Gigantic Liquor"), (0x26cc, "Giant Fist"), (0x26d0, "Ander Needle"),
    (0x26d4, "Giant Axe"), (0x26d8, "Berserker Cast"), (0x26dc, "Enormous Bone"), (0x26e0, "Gigantic Fist"),
    (0x26e4, "Old Magic Sand"), (0x26e8, "Sedimentary Rock"), (0x26ec, "Magnetized Metal"),
    (0x26f0, "Black Iron Wall"), (0x26f4, "Chronotized Sand"), (0x26fc, "Emeth Core"),
    (0x2700, "Demon Blood"), (0x2704, "Demon Wing"), (0x2708, "Demon Fruit"), (0x270c, "Fallen Tear"),
    (0x2714, "Demon Heart"), (0x2718, "Demon Scripture"), (0x271c, "Crest of Darkness"),
    (0x2720, "Chipped Darkblade"), (0x2724, "Shield of Darkness"), (0x2728, "Night Helmet"),
    (0x2738, "Fluffy Mane"), (0x273c, "Hybrid Fluid"), (0x2740, "Ferocious Fur"), (0x2744, "Bloody Claw"),
    (0x2748, "Man-Eater Hair"), (0x274c, "Blue Beast Fang"), (0x2754, "Twisted Horn"),
    (0x2758, "Crushing Fang"), (0x275c, "Eagle Eye"), (0x2760, "Avian Talon"), (0x2764, "Avian Wing"),
    (0x2768, "Ice Talon"), (0x276c, "Ice Wing"), (0x2770, "Phantom Fur"), (0x2774, "Phantom Tail"),
    (0x277c, "Crescent Talon"), (0x2784, "Twisted Armor"), (0x2788, "Magic Spring"),
    (0x278c, "Broken Cannon"), (0x2798, "Dragon Scale"), (0x279c, "Dragon Horn"), (0x27a4, "Ice Essence"),
    (0x27ac, "Wind Essence"), (0x27b0, "Dragon Maw Scale"), (0x27b8, "Drake Clad"), (0x27bc, "Drake Fin"),
    (0x27c0, "Glacial Breath"), (0x27c4, "Emperor Fang"), (0x27c8, "Drake Maw Scale"), (0x27cc, "Wyrm Scale"),
    (0x27d0, "Wyrm Wing"), (0x27d4, "Wyrm Spike"), (0x27d8, "Thunder Marrow"), (0x27dc, "Black Horn"),
    (0x27e0, "Wyrm Maw Scale"), (0x27e4, "Medical Kit"), (0x27e8, "Imperial Sword"),
    (0x27ec, "Night Vision Goggles"), (0x27f0, "Imperial String"), (0x27f4, "Magic Sight"),
    (0x27f8, "Guardtech"), (0x27fc, "Egg Fragment"), (0x2800, "Egg Tail"), (0x2804, "Egg Pouch"),
    (0x2808, "Egg Shell"), (0x2888, "Heal Mint"), (0x288c, "Cure Basil"), (0x2890, "Soothe Sage"),
    (0x2894, "Mana Fragment"), (0x2898, "Mana Crystal"), (0x289c, "Moon Dust"), (0x28a0, "Elmore Water"),
    (0x28a4, "Sharion Water"), (0x28a8, "Ulde Water"), (0x28ac, "Melted Snow"), (0x28b0, "Tree Drop"),
    (0x28b4, "Afterworld Dew"), (0x28b8, "Cheer Carrot"), (0x28bc, "Rosso Tomato"),
    (0x28c0, "Muscle Pumpkin"), (0x28c4, "Bull Balm"), (0x28c8, "Fishwort Mushroom"), (0x28cc, "Happyberry"),
    (0x28d0, "Spirit Seed"), (0x28d4, "Kaiser Shroom"), (0x28d8, "Dynamo Mushroom"), (0x28dc, "Elmore Aloe"),
    (0x28e0, "Emperor Cactus"), (0x28e4, "Bomb Cone"), (0x28e8, "Shiny Moss"), (0x28ec, "Purivine"),
    (0x28f0, "Hollow Grass"), (0x28f4, "Snowsplit Lilith"), (0x28f8, "Dragon Fruit"),
    (0x28fc, "Dragon Apple"), (0x2900, "Burning Peppermint"), (0x2904, "Malta Fruit"), (0x2908, "Frozemary"),
    (0x290c, "Hammer Banana"), (0x2910, "Windia Swallowtail"), (0x2914, "Ulde Scorpion"),
    (0x2918, "Angelite"), (0x291c, "Lavar Stone"), (0x2920, "Hihiirokane"), (0x2924, "Twilight Amber"),
    (0x2928, "Star Sand"), (0x292c, "Coral Reef"), (0x2930, "Sea Remnant"), (0x2934, "Mountain Stone"),
    (0x2938, "Logos Ice"), (0x293c, "Shining Score"), (0x2940, "Dark Score"), (0x2944, "Earth Score"),
    (0x2948, "Sky Score"), (0x294c, "Sea Score"), (0x2950, "Shining Note"), (0x2954, "Dark Note"),
    (0x2958, "Earth Note"), (0x295c, "Sky Note"), (0x2960, "Sea Note"),
];

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN && d.starts_with(&HEAD) && d.get(0x18..0x1C) == Some(b"DIGV".as_slice())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Shining Resonance Refrain save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Money"], MONEY, Kind::U32, 0, 9_999_999);
    for (i, name) in PEOPLE.iter().enumerate() {
        let at = FIRST + i * RECORD;
        // No HP: this character hasn't joined yet.
        if d[at + 4..at + 8] == [0; 4] {
            continue;
        }
        b.ranged(&["Characters", name, "Experience"], at, Kind::U32, 0, 9_999_999);
        b.ranged(&["Characters", name, "HP"], at + 4, Kind::U32, 1, OPEN);
        b.ranged(&["Characters", name, "MP"], at + 8, Kind::U32, 0, OPEN);
        // Yuma has no bond with himself.
        if i > 0 {
            b.ranged(&["Characters", name, "Affection"], at + 0x3C, Kind::U32, 0, 500);
        }
    }
    for (group, list) in [("Items", ITEMS.as_slice()), ("Materials", MATERIALS.as_slice())] {
        for (at, name) in list {
            b.ranged(&[group, name], *at, Kind::U16, 0, 99);
        }
    }
    Ok(b.finish("Shining Resonance Refrain save", Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_characters_are_edited_in_place() {
        let mut d = vec![0u8; LEN];
        d[..12].copy_from_slice(&HEAD);
        d[0x18..0x1C].copy_from_slice(b"DIGV");
        d[MONEY] = 200;
        d[FIRST + RECORD + 4] = 90;
        d[0x1504] = 7;
        d[0x24A4] = 3;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Items/Potion").unwrap(), 7);
        assert_eq!(doc.view.pointer("/Materials/Insect Wing").unwrap(), 3);
        assert_eq!(doc.view.pointer("/Characters/Kirika/HP").unwrap(), 90);
        assert!(doc.view.pointer("/Characters/Yuma").is_none());
        assert!(doc.set("/Items/Potion", 100.into()).is_err());
        doc.set("/Items/Potion", 99.into()).unwrap();
        doc.set("/Party/Money", 500_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x1504], 99);
        assert_eq!(out[MONEY..MONEY + 4], 500_000u32.to_le_bytes());
        d[0x18] = 0;
        assert!(!looks(&d));
    }
}
