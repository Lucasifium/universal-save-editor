//! Tales of Symphonia (PC, Steam): `TOSSaveData0.dat`, a fixed 10,240-byte save with no
//! checksum the PC version checks.
//!
//! Layout (little-endian), from public notes on the save format (facts): game time in
//! frames at 0x10 (60 a second), gald at 0x14 (copied at 0x1D0), records from 0x2C, nine
//! 0x118-byte character records from 0x548 (Lloyd, Colette, Genis, Raine, Sheena, Zelos,
//! Presea, Regal, Kratos), the party at 0x111D, one byte per item from 0x112E, and the grade
//! points (× 100) at 0x1D84.
//!
//! The GameCube save (`.gci`, 24,640 bytes) holds the same data big-endian from 0x2080, with
//! the parts after the header a little earlier. It starts with two sums of the 32-bit words
//! from its eighth byte on: the whole save's and the header's.

use super::bytes::{be32_or_0, le32_or_0};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Tales of Symphonia save";
pub const SIZE: usize = 10240;
const STRIDE: usize = 0x118;
const NAMES: [&str; 9] = ["Lloyd", "Colette", "Genis", "Raine", "Sheena", "Zelos", "Presea", "Regal", "Kratos"];

/// Where one version of the game keeps things.
struct Layout {
    big_endian: bool,
    /// Where the save starts in the file.
    base: usize,
    gald_copy: usize,
    chars: usize,
    items: usize,
    grade: usize,
    /// Where a character record keeps its affection: the low half of a 4-byte number.
    affection: usize,
}

const PC: Layout = Layout { big_endian: false, base: 0, gald_copy: 0x1D0, chars: 0x548, items: 0x112E, grade: 0x1D84, affection: 72 };
const GAMECUBE: Layout = Layout { big_endian: true, base: 0x2080, gald_copy: 0x1C0, chars: 0x488, items: 0x106E, grade: 0x2100, affection: 74 };
/// The copies of each character the load screen reads, after the name: level, HP, max HP, TP, max TP.
const HEADS: usize = 0x98;
const HEAD: usize = 0x1C;
const GCI_SIZE: usize = 0x6040;
/// The ends of what the GameCube save's two sums cover, from the save's start.
const SUM_ENDS: [usize; 2] = [0x29D4, 0x198];

/// The sum of the GameCube save's words up to `end`.
fn sum(d: &[u8], end: usize) -> u32 {
    d[GAMECUBE.base + 8..GAMECUBE.base + end].chunks_exact(4).fold(0, |t, w| t.wrapping_add(be32_or_0(w, 0)))
}

fn fix_sums(d: &mut Vec<u8>) {
    for (i, end) in SUM_ENDS.into_iter().enumerate() {
        let (v, at) = (sum(d, end), GAMECUBE.base + i * 4);
        d[at..at + 4].copy_from_slice(&v.to_be_bytes());
    }
}

fn layout(d: &[u8]) -> Option<&'static Layout> {
    let l = match d.len() {
        SIZE => &PC,
        // GQS is the game's code outside Japan, GTO the Japanese one.
        GCI_SIZE if (d.starts_with(b"GQS") || d.starts_with(b"GTO")) && d[4..6] == *b"AF" => &GAMECUBE,
        _ => return None,
    };
    if l.big_endian && (0..2).any(|i| be32_or_0(d, l.base + i * 4) != sum(d, SUM_ENDS[i])) {
        return None;
    }
    let read = if l.big_endian { be32_or_0 } else { le32_or_0 };
    let chars = l.base + l.chars;
    let levels_ok = (0..9).all(|i| (1..=250).contains(&d[chars + i * STRIDE]));
    let exp_ok = (0..9).all(|i| read(d, chars + i * STRIDE + 8) <= 99_999_999);
    let gald = read(d, l.base + 0x14);
    (levels_ok && exp_ok && gald <= 99_999_999 && gald == read(d, l.base + l.gald_copy)).then_some(l)
}

/// A PC or GameCube save: nine characters with levels up to 250 and plausible gald.
pub fn looks(d: &[u8]) -> bool {
    layout(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = layout(d).ok_or(problem!(OtherFile, "not a Tales of Symphonia save"))?;
    let mut b = Builder::new(d);
    b.big_endian = l.big_endian;
    let g = "Party";
    b.ranged(&[g, "Gald"], l.base + 0x14, Kind::U32, 0, 99_999_999);
    b.mirror(&[g, "Gald"], l.base + l.gald_copy);
    for (name, at, max) in [
        ("Most gald held", 0x30, 99_999_999),
        ("Total gald spent", 0x34, 4_000_000_000),
        ("Times saved", 0x38, 99_999),
        ("Times the game was cleared", 0x3C, 99),
        ("Battles", 0x40, 999_999),
        ("Escapes", 0x44, 999_999),
        ("Grade points (stored x100)", l.grade, 99_999_999),
        ("Play time (frames, 60 a second)", 0x10, 4_000_000_000),
    ] {
        b.ranged(&[g, name], l.base + at, Kind::U32, 0, max);
    }
    for (i, name) in NAMES.iter().enumerate() {
        let o = l.base + l.chars + i * STRIDE;
        let c = "Characters";
        b.ranged(&[c, name, "Level"], o, Kind::U8, 1, 250);
        b.ranged(&[c, name, "Experience"], o + 8, Kind::U32, 0, 99_999_999);
        b.ranged(&[c, name, "HP"], o + 2, Kind::U16, 0, 9999);
        b.ranged(&[c, name, "TP"], o + 4, Kind::U16, 0, 999);
        b.ranged(&[c, name, "Max HP"], o + 38, Kind::U16, 1, 9999);
        b.ranged(&[c, name, "Max TP"], o + 40, Kind::U16, 0, 999);
        let head = l.base + HEADS + i * HEAD;
        for (label, off) in [("Level", 13), ("HP", 14), ("Max HP", 16), ("TP", 18), ("Max TP", 20)] {
            b.mirror(&[c, name, label], head + off);
        }
        for (label, off) in [("Strength", 42), ("Attack", 44), ("Attack 2", 46), ("Defense", 48), ("Luck", 50), ("Accuracy", 52), ("Evasion", 54), ("Intelligence", 56)] {
            b.ranged(&[c, name, label], o + off, Kind::U16, 0, 1999);
        }
        b.ranged(&[c, name, "Overlimit (%)"], o + 70, Kind::U8, 0, 100);
        b.ranged(&[c, name, "Affection"], o + l.affection, Kind::U16, 0, 9999);
    }
    for (i, name) in ITEM_NAMES.iter().enumerate() {
        b.ranged(&["Items", name], l.base + l.items + i, Kind::U8, 0, 20);
    }
    let checksum = if l.big_endian { Checksum::Custom(fix_sums) } else { Checksum::None };
    Ok(b.finish(KIND, checksum).with_note(crate::i18n::tx("Close the game first. Item counts go up to 20; key items are single items. Techs, titles, recipes and the Collector's Book are not shown.")))
}

const ITEM_NAMES: [&str; 530] = [
    "Apple Gel",
    "Lemon Gel",
    "Orange Gel",
    "Pineapple Gel",
    "Melange Gel",
    "Miracle Gel",
    "Elixir",
    "Energy Tablets",
    "Spirit Bottle",
    "Panacea Bottle",
    "Life Bottle",
    "Miracle Bottle",
    "Anti-Magic Bottle",
    "Flare Bottle",
    "Flanoir Potion",
    "Guard Bottle",
    "Acuity Bottle",
    "Syrup Bottle",
    "Palma Potion",
    "Shell Bottle",
    "Mizuho Potion",
    "Rune Bottle",
    "Holy Bottle",
    "Dark Bottle",
    "Savory",
    "Sage",
    "Lavender",
    "Bellabane",
    "Rosemary",
    "Saffron",
    "Red Savory",
    "Red Sage",
    "Red Lavender",
    "Red Bellebane",
    "Red Rosemary",
    "Red Saffron",
    "Magic Lens",
    "All-Divide",
    "Hourglass",
    "Ex Gem Lv1",
    "Ex Gem Lv2",
    "Ex Gem Lv3",
    "Ex Gem Lv4",
    "Aqua Quartz",
    "Green Quartz",
    "Red Quartz",
    "Yellow Quartz",
    "Blue Quartz",
    "Purple Quartz",
    "Black Quartz",
    "White Quartz",
    "Unicorn Horn",
    "Boltzman's Book",
    "Map of Balacruf",
    "Sorcerer's Ring",
    "Tower Key",
    "Card Key",
    "Wing Pack",
    "Inhibitor Ore",
    "Pass",
    "Colette's Necklace",
    "Lyla's Letter",
    "Spiritua Statue",
    "Desian Orb",
    "Mana Fragment",
    "Mana Leaf Herb",
    "Zircon",
    "Tethe'alla Map",
    "Sylvarant Map",
    "Collector's Book",
    "Monster List",
    "Figurine Book",
    "Training Manual",
    "Eternal Ring",
    "Metal Sphere",
    "Magical Cloth",
    "Mythril",
    "Beast Fang",
    "Brass",
    "Beast Hide",
    "White Silver",
    "Black Silver",
    "Mystic Herb",
    "Mermaid's Tear",
    "Pork",
    "Beef",
    "Chicken",
    "Juicy Meat",
    "Beef Strips",
    "Snapper",
    "Tuna",
    "Cod",
    "Squid",
    "Shrimp",
    "Octopus",
    "Tomato",
    "Bell Pepper",
    "Cucumber",
    "Cabbage",
    "Lettuce",
    "Mushroom",
    "Potato",
    "Onion",
    "Radish",
    "Carrot",
    "Strawberry",
    "Banana",
    "Grapes",
    "Apple",
    "Lemon",
    "Peach",
    "Pear",
    "Melon",
    "Pineapple",
    "Kirima",
    "Amango",
    "Rice",
    "Barley Rice",
    "Pasta",
    "Panyan",
    "Bread",
    "Roll",
    "Purple Satay",
    "White Satay",
    "Red Satay",
    "Black Satay",
    "Egg",
    "Cheese",
    "Milk",
    "Seaweed",
    "Kelp",
    "Tofu",
    "Konjac",
    "Miso",
    "Wooden Blade",
    "Rapier",
    "Mumei",
    "Knight's Saber",
    "Masamune",
    "Osafune",
    "Sinclaire",
    "Nimble Rapier",
    "Ogre Sword",
    "Kotetsu",
    "Shiden",
    "Saint Rapier",
    "Dragon Tooth",
    "Defenser",
    "Elemental Brand",
    "Muramasa",
    "Wasier Rapier",
    "Angel's Tear",
    "Ninja Sword",
    "Material Blade",
    "Kusanagi Blade",
    "Valkyrie Saber",
    "Paper Fan",
    "Nebilim",
    "Chakram",
    "Flying Disk",
    "Duel Ring",
    "Slicer Ring",
    "Mystic Ring",
    "Stinger Ring",
    "Ray Thrust",
    "Mythril Ring",
    "Shuriken",
    "Solar Spinner",
    "Lunar Ring",
    "Toroid",
    "Stardust",
    "Angel's Halo",
    "Tambourine",
    "Evil Eye",
    "Nova",
    "Fine Star",
    "Duel Star",
    "Falling Star",
    "Cool Orbit",
    "Thunderbolt",
    "Shining Star",
    "Shadow Dancer",
    "Cor Leonis",
    "Northern Lights",
    "Southern Cross",
    "Final Player",
    "One World",
    "Pantasmagoria",
    "Disaster",
    "Rod",
    "Battle Staff",
    "Gem Rod",
    "Earth Rod",
    "Ruby Wand",
    "Rune Staff",
    "Gale Staff",
    "Phoenix Rod",
    "Holy Staff",
    "Thunder Scepter",
    "Ancient Rod",
    "Hanuman's Staff",
    "Crystal Rod",
    "Deck Brush",
    "Heart of Chaos",
    "Spell Card",
    "Card of Water",
    "Card of Earth",
    "Card of Fire",
    "Card of Lightning",
    "Card of Wind",
    "Card of Ice",
    "Vajra",
    "Yaksa",
    "Asura",
    "Acalanatha",
    "Divine Judgement",
    "Money Bag",
    "Gates of Hell",
    "Stiletto",
    "Earth Dagger",
    "Hydra Dagger",
    "Assault Dagger",
    "Flame Dagger",
    "Gladius",
    "Crystal Dagger",
    "Toy Dagger",
    "Fafnir",
    "Long Sword",
    "Steel Sword",
    "Silver Sword",
    "Aqua Brand",
    "Sand Saber",
    "Lightning Sword",
    "Ice Coffin",
    "Ether Sword",
    "Flamberge",
    "Laser Blade",
    "Excalibur",
    "Last Fencer",
    "Baseball Bat",
    "Soul Eater",
    "Francesca",
    "Battle Ax",
    "Great Ax",
    "Crescent Ax",
    "Tomahawk Lance",
    "Halberd",
    "Bardiche",
    "Mythril Ax",
    "War Hammer",
    "Battle Pick",
    "Strike Ax",
    "Ogre Ax",
    "Bahamut's Tear",
    "Gaia Cleaver",
    "Pow Hammer DX",
    "Diablos",
    "Leather Greaves",
    "Iron Greaves",
    "Power Greaves",
    "Venom",
    "Bear Claw",
    "Ghost Shell",
    "Mythril Greaves",
    "Aqua Greaves",
    "Crystal Shell",
    "Flare Greaves",
    "Dragon Fang",
    "Diamond Shell",
    "Kaiser Greaves",
    "Dynast",
    "Glory Arts",
    "Apocalypse",
    "Soft Leather",
    "Chain Mail",
    "Ring Mail",
    "Iron Mail",
    "Splint Mail",
    "Breastplate",
    "Battlesuit",
    "Silver Mail",
    "Mythril Armor",
    "Rune Mail",
    "Brunnhilde",
    "Reflect",
    "Rare Plate",
    "Dragon Mail",
    "Golden Armor",
    "Star Mail",
    "Mumbane",
    "Leather Guard",
    "Fine Guard",
    "Iron Guard",
    "Elven Protector",
    "Lunar Guard",
    "Rune Guard",
    "Star Guard",
    "Prism Guard",
    "Mana Protector",
    "Elemental Guard",
    "Cloak",
    "White Cloak",
    "Amber Cloak",
    "Silk Cloak",
    "Rune Cloak",
    "Holy Cloak",
    "Mythril Mesh",
    "Star Cloak",
    "Phoenix Cloak",
    "Mortality Cloak",
    "Robe",
    "Feather Robe",
    "Misty Robe",
    "Witch's Robe",
    "Silk Robe",
    "Rune Robe",
    "Holy Robe",
    "Spirit Robe",
    "Shaman Dress",
    "Kannazuki",
    "Leather Helm",
    "Iron Helm",
    "Armet Helm",
    "Cross Helm",
    "Duel Helm",
    "Rune Helm",
    "Sigurd",
    "Rare Helm",
    "Star Helm",
    "Golden Helm",
    "NOTHING",
    "Ribbon",
    "Blue Ribbon",
    "Striped Ribbon",
    "Tartan Ribbon",
    "Pretty Ribbon",
    "Hairpin",
    "Maid's Hairband",
    "Magical Ribbon",
    "Beret",
    "Cleric's Hat",
    "Straw Hat",
    "Pointed Hat",
    "Rune Hat",
    "Headband",
    "Star Cap",
    "Aifread's Hat",
    "Circlet",
    "Silver Circlet",
    "Gold Circlet",
    "Mythril Circlet",
    "Rune Circlet",
    "Holy Circlet",
    "Star Circlet",
    "Elemental Circlet",
    "Lid Shield",
    "Wooden Shield",
    "Omega Shield",
    "Mythril Shield",
    "Rune Shield",
    "Red Shield",
    "Rare Shield",
    "Arredoval",
    "Star Shield",
    "Beam Shield",
    "Blue Shield",
    "Leather Glove",
    "Iron Gauntlet",
    "Claw Gauntlet",
    "Mythril Gauntlet",
    "Rune Gauntlet",
    "Penguinist Gloves",
    "Rare Gauntlet",
    "Star Gauntlet",
    "Hyper Gauntlet",
    "Bracelet",
    "Iron Bracelet",
    "Mythril Bracelet",
    "Lapis Bracelet",
    "Star Bracelet",
    "Angel Bracelet",
    "Drapnir",
    "Shield Ring",
    "Gloves",
    "Kitchen Mittens",
    "Pretty Mittens",
    "Bridal Gloves",
    "Silk Gloves",
    "Cute Mittens",
    "Lovely Mittens",
    "Katz Mittens",
    "Poison Charm",
    "Drain Charm",
    "Stone Charm",
    "Paralysis Charm",
    "Stun Charm",
    "Amulet",
    "Talisman",
    "Blue Talisman",
    "Manji Seal",
    "Stun Bracelet",
    "Heal Bracelet",
    "Spirit Bangle",
    "Yasakani Jewel",
    "Yata Mirror",
    "Emerald Ring",
    "Faerie Ring",
    "Protect Ring",
    "Force Ring",
    "Resist Ring",
    "Reflect Ring",
    "Holy Ring",
    "Spirit Ring",
    "Revive Ring",
    "Attack Ring",
    "Defense Ring",
    "Magic Ring",
    "Warrior Symbol",
    "Guardian Symbol",
    "Rabbit's Foot",
    "Holy Symbol",
    "Spirit Symbol",
    "Dark Seal",
    "Demon's Seal",
    "Extreme Symbol",
    "Mystic Symbol",
    "Krona Symbol",
    "Attack Symbol",
    "Cape",
    "Leather Cape",
    "Thief's Cape",
    "Elven Cape",
    "Aqua Cape",
    "Flare Cape",
    "Thunder Cape",
    "Rune Cape",
    "Boots",
    "Leather Boots",
    "Elven Boots",
    "Water Spider",
    "Heavy Boots",
    "Rune Boots",
    "Persian Boots",
    "Jet Boots",
    "Aquamarine",
    "Amethyst",
    "Opal",
    "Garnet",
    "Sapphire",
    "Diamond",
    "Topaz",
    "Ruby",
    "Sardonyx",
    "Black Onyx",
    "Moonstone",
    "Magic Mist",
    "Reverse Doll",
    "Sephira",
    "Blue Sephira",
    "Hard Leather",
    "Lemallar Leather",
    "Silver Guard",
    "Rare Guard",
    "Mage Cloak",
    "Druid Cloak",
    "Warlock Garb",
    "Battle Cloak",
    "White Robe",
    "Yayoi",
    "Minazuki",
    "Nagazuki",
    "Mirror Shard",
    "Spider Figurine",
    "Chipped Dagger",
    "Derris Emblem",
    "Strike Ring",
    "Technical Ring",
    "Elevator Key",
    "Mithos' Panpipe",
    "Linkite Ocarina",
    "Snow Hare",
    "The Chosen's Orb",
    "Kratos' Locket",
    "Elf Elder's Staff",
    "Mythril Guard",
    "Solar Guard",
    "Elder Cloak",
    "Moon Robe",
    "Ancient Robe",
    "Heavenly Robe",
    "Memory Gem",
    "Employee ID",
    "Past Stone",
    "Future Stone",
    "Ymir Fruit",
    "Ex Gem Max",
    "King's Letter",
    "Corrine's Bell",
    "Rename Gem",
    "Linkite Nut",
    "Exsphere Shard",
    "Blue Candle",
    "Celsius' Tear",
    "Kuchinawa's Charm",
    "Purple Card",
    "Red Card",
    "Blue Card",
    "Blue Seed",
    "White Seed",
    "The Chosen's Bible",
    "Sacred Stone",
    "Step Ring",
    "Penguinist Quill",
    "Sheena's Letter",
    "Pellets",
    "Fine Pellets",
    "Super Pellets",
    "Rare Pellets",
    "Assassin's Ring",
    "Turquoise",
    "Virginia's Diary",
    "Aifread's Letter",
    "Nebilim's Key",
    "Secret Notebook",
    "Pink Pearl Ring",
    "Spiritua's Ring",
    "Vinheim Key",
    "Free Pass",
    "Theater Ticket",
    "Forget-Me-Not",
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        for i in 0..9 {
            d[PC.chars + i * STRIDE] = 10 + i as u8;
        }
        d[0x14..0x18].copy_from_slice(&5000u32.to_le_bytes());
        d[0x1D0..0x1D4].copy_from_slice(&5000u32.to_le_bytes());
        d[PC.items] = 7;
        d
    }

    #[test]
    fn reads_and_writes_in_place() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Party/Gald").unwrap(), &Value::from(5000));
        assert_eq!(doc.view.pointer("/Characters/Colette/Level").unwrap(), &Value::from(11));
        assert_eq!(doc.view.pointer("/Items/Apple Gel").unwrap(), &Value::from(7));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Party/Gald", Value::from(123_456)).unwrap();
        doc.set("/Characters/Lloyd/Level", Value::from(200)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(le32_or_0(&out, 0x14), 123_456);
        assert_eq!(le32_or_0(&out, 0x1D0), 123_456, "the copy follows");
        assert_eq!(out[PC.chars], 200);
        assert_eq!(out.len(), SIZE);
    }

    #[test]
    fn hp_tp_and_the_load_screen_copies() {
        for (d, l) in [(sample(), &PC), (gamecube(), &GAMECUBE)] {
            let u16_at = |d: &[u8], at: usize| {
                let b = [d[l.base + at], d[l.base + at + 1]];
                if l.big_endian { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }
            };
            let mut doc = parse(&d).unwrap();
            doc.set("/Characters/Colette/HP", 1234.into()).unwrap();
            doc.set("/Characters/Colette/Max TP", 567.into()).unwrap();
            doc.set("/Characters/Colette/Affection", 890.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let (o, head) = (l.chars + STRIDE, HEADS + HEAD);
            assert_eq!((u16_at(&out, o + 2), u16_at(&out, head + 14)), (1234, 1234));
            assert_eq!((u16_at(&out, o + 40), u16_at(&out, head + 20)), (567, 567));
            assert_eq!(u16_at(&out, o + l.affection), 890);
            assert!(looks(&out));
        }
    }

    fn gamecube() -> Vec<u8> {
        let l = &GAMECUBE;
        let mut d = vec![0u8; GCI_SIZE];
        d[..6].copy_from_slice(b"GQSEAF");
        for i in 0..9 {
            d[l.base + l.chars + i * STRIDE] = 10 + i as u8;
        }
        for at in [0x14, l.gald_copy] {
            d[l.base + at..l.base + at + 4].copy_from_slice(&5000u32.to_be_bytes());
        }
        fix_sums(&mut d);
        d
    }

    #[test]
    fn gamecube_saves_keep_their_sums() {
        let d = gamecube();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Party/Gald", Value::from(123_456)).unwrap();
        doc.set("/Items/Life Bottle", Value::from(20)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x2080 + 0x1078], 20);
        assert_eq!(parse(&out).unwrap().view.pointer("/Party/Gald").unwrap(), &Value::from(123_456));
        let mut bad = d;
        bad[0x2080 + 0x1078] = 1;
        assert!(!looks(&bad), "the sums must fit");
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&vec![0u8; SIZE]));
        assert!(!looks(&sample()[..SIZE - 1]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("gamecube", &gamecube(), 30);
    }
}
