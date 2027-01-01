//! Suikoden IV for the PlayStation 2: the save folder's own file is one save of 57,952 bytes, the
//! same in every region: a CRC-32 of everything from 0x20 on at 0x0C, 114 characters of 0x78 bytes
//! from 0x108, the money at 0x3698 and the bag from 0x36D0, a chain of entries of 24 bytes.
//!
//! The order of the values and the names of characters and items come from the cheat code lists on
//! almarsguides.com (facts).

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Suikoden IV (PlayStation 2) save";

const LEN: usize = 57952;
const CRC: usize = 0xC;
const BODY: usize = 0x20;
const CHARACTERS: usize = 0x108;
const CHARACTER: usize = 0x78;
const POTCH: usize = 0x3698;
const BAG: usize = 0x36D0;
const BAG_ENTRY: usize = 24;
const BAG_ENTRIES: usize = 1000;

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

fn crc(d: &[u8]) -> [u8; 4] {
    (!super::crc32_raw(!0, &d[BODY..])).to_le_bytes()
}

pub fn looks_like(d: &[u8]) -> bool {
    d.len() == LEN && d[CRC..CRC + 4] == crc(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Suikoden IV save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["General", "Potch"], POTCH, Kind::U32, 0, 99_999_999);
    for (i, name) in NAMES.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
        let o = CHARACTERS + i * CHARACTER;
        // Those who never fight have no HP.
        if u32_at(d, o + 12) & 0xFFFF == 0 {
            continue;
        }
        b.ranged(&["Characters", name, "Experience"], o, Kind::U32, 0, 98_999);
        b.ranged(&["Characters", name, "Weapon level"], o + 4, Kind::U8, 0, 15);
        for (label, off, least) in [("HP", 10, 0), ("Max HP", 12, 1), ("Attack", 6, 0), ("Defense", 8, 0)] {
            b.ranged(&["Characters", name, label], o + off, Kind::U16, least, 999);
        }
        for (k, label) in ["STR", "SKL", "MAG", "EVA", "PDF", "MDF", "SPD", "LUC"].iter().enumerate() {
            b.ranged(&["Stats", name, label], o + 14 + 2 * k, Kind::U16, 0, 999);
        }
        for k in 0..4 {
            b.ranged(&["Runes", name, &format!("Level {}", k + 1)], o + 0x4D + k, Kind::U8, 0, 9);
            b.ranged(&["Runes", name, &format!("Max level {}", k + 1)], o + 0x49 + k, Kind::U8, 0, 9);
        }
    }
    for i in 0..BAG_ENTRIES {
        let o = BAG + i * BAG_ENTRY;
        let (id, count) = (u32_at(d, o + 8), u32_at(d, o + 12));
        let Some((_, name)) = ITEMS.iter().find(|(n, _)| u32::from(*n) == id) else { continue };
        // Equipment, pots and the like are single entries; only stacks can be changed.
        if (2..=99).contains(&count) && u32_at(d, o + 16) == 0 {
            let row = format!("{name} ({})", i + 1);
            b.ranged(&["Items", &row], o + 12, Kind::U32, 2, 99);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(|d| {
        let sum = crc(d);
        d[CRC..CRC + 4].copy_from_slice(&sum);
    }))
    .with_note(crate::i18n::tx("Close the emulator first. Every 1,000 experience is one level, up to level 99.")))
}

/// In the order of the save; the two places without a name are characters we can't tell.
#[rustfmt::skip]
const NAMES: [&str; 114] = [
    "Hero", "Lino En Kuldes", "Elenor", "Ted", "Tal", "Izak", "Axel", "Selma", "Aldo", "Reinbach", "Chiepoo", "Paula", "Kika", "Keneth",
    "Ramada", "Travis", "Snowe", "Rachel", "Helga", "Cedric", "Keen", "", "Gretchen", "Konrad", "Jewel", "Katarina", "Loseng", "Shiramine",
    "Lofong", "Ugetsu", "Lohak", "Rakgi", "Rikie", "Jango", "Brec", "Flare", "Tanya", "Jeremy", "Gareth", "Jeane", "Lilon", "Gary", "Ema",
    "Sigurd", "Hervey", "Micky", "Nabokov", "Frederica", "Mao", "Bartholomew", "Helmut", "Pablo", "Bang", "Liloon", "Lilen", "Yu", "Carrie",
    "Dario", "Millay", "Reinhold", "Warlock", "Akaghi", "Mizuki", "Ornan", "Manu", "Rene", "Ameria", "Nico", "Wendel", "Tov", "Phil",
    "Eugene", "Mitsuba", "Lilan", "Nataly", "Nao", "Etienne", "Viki", "Kate", "Charlemagne", "Rita", "Oleg", "Perrault", "Deborah", "Agnes",
    "Trishtan", "Noah", "Adrienne", "Setsu", "Nalkul", "Champo", "Funghi", "Pecola", "Maxine", "Basil", "Igor", "Lilin", "Karl", "Gunter",
    "Desmond", "Louise", "Kevin", "Pam", "Taisuke", "Nalleo", "Haruto", "Oskar", "Chadli", "Knight of Gaien 1", "Knight of Gaien 2",
    "Knight of Gaien 3", "Knight of Gaien 4", "Knight of Gaien 5", "",
];

#[rustfmt::skip]
const ITEMS: &[(u16, &str)] = &[
    (1, "Medicine"), (2, "Mega Medicine"), (3, "Cough Drop"), (4, "Needle"), (5, "Antitoxin"), (6, "Jizo Clock"), (7, "Escape Talisman"),
    (8, "Mushroom"), (9, "Mint"), (10, "Mixed Herbs"), (11, "Training Sword 1"), (12, "Training Sword 2"), (13, "Training Sword 3"),
    (14, "Golden Seal"), (15, "Commander's Meal"), (16, "Commander's Medicine"), (20, "Wood"), (21, "Old Robe"), (22, "Coconut"),
    (23, "Rose Crest"), (24, "Soap"), (25, "Elven Remedy"), (26, "Green Bottle"), (27, "Crest"), (28, "Supplementary Ticket"),
    (29, "Lottery Ticket"), (30, "Fire Rune Piece"), (31, "Water Rune Piece"), (32, "Lightning Rune Piece"), (33, "Wind Rune Piece"),
    (34, "Earth Rune Piece"), (35, "Ocean Rune Piece"), (36, "Fire Orb"), (37, "Water Orb"), (38, "Lightning Orb"), (39, "Wind Orb"),
    (40, "Earth Orb"), (41, "Rage Orb"), (42, "Flowing Orb"), (43, "Thunder Orb"), (44, "Cyclone Orb"), (45, "Mother Earth Orb"),
    (46, "Mittens"), (47, "Gloves"), (48, "Wristbands"), (49, "Cotton Mittens"), (50, "Leather Gloves"), (51, "Scale Shield"),
    (52, "Bone Shield"), (53, "Bangle"), (54, "Shell Shield"), (55, "Gauntlet"), (56, "Iron Shield"), (57, "Linen Mittens"),
    (58, "Wool Mittens"), (59, "Kite Shield"), (60, "Feather Gloves"), (61, "Silver Bracers"), (62, "Gold Bracers"), (63, "Wing Shield"),
    (64, "Master's Wristbands"), (65, "Magic Hand"), (66, "Pirate Bracers"), (67, "Dragon Shield"), (68, "Paw Gloves"), (69, "Silver Shield"),
    (70, "Gold Shield"), (71, "Warrior Bracers"), (72, "Power Gloves"), (73, "Silk Gloves"), (74, "Noble's GLoves"), (75, "Long Gloves"),
    (76, "Platinum Shield"), (77, "Diamond Shield"), (78, "Ninja Braces"), (79, "Ivory Bracelet"), (80, "Goblin Beads"), (81, "Ogre Breath"),
    (82, "Bondage Glove"), (83, "Unicorn Bracelet"), (84, "Mermaid Bracelet"), (85, "Venus Gloves"), (86, "Pirate King Bracers"),
    (87, "Hero's Shield"), (88, "Guardian Bracelet"), (89, "Chaos Shield"), (90, "God Hand"), (91, "Sandals"), (92, "Shoes"),
    (93, "Fur Shoes"), (94, "Leather Boots"), (95, "Bone Boots"), (96, "Knee Socks"), (97, "Cotton Shoes"), (98, "Anklet"),
    (99, "Shin Guards"), (100, "Iron Boots"), (101, "Shell Sandals"), (102, "Thief Shoes"), (103, "Leg Armor"), (104, "Silver Anklet"),
    (105, "Linen Shoes"), (106, "Wool Shoes"), (107, "Feather Shoes"), (108, "Wing Boots"), (109, "Master's Shoes"), (110, "Gold Anklet"),
    (111, "Pirate Boots"), (112, "Silver Boots"), (113, "Magic Sandals"), (114, "Paw Shoes"), (115, "Dragon Shin Guards"),
    (116, "Warrior Shin Guards"), (117, "Mercury Boots"), (118, "Silk Shoes"), (119, "Silk Sandals"), (120, "Noble's Shoes"),
    (121, "Ivory Sandals"), (122, "Ninja Leggings"), (123, "Gold Boots"), (124, "Spiked Heels"), (125, "Goblin Clogs"), (126, "Ogre Boots"),
    (127, "Platinum Boots"), (128, "Diamond Boots"), (129, "Unicorn Boots"), (130, "Venus Anklet"), (131, "Mermaid Sandals"),
    (132, "Pirate King Shoes"), (133, "Hero's Shoes"), (134, "Guardian Sandals"), (135, "Stomach Band"), (136, "Tunic"), (137, "Robe"),
    (138, "Martial Arts Garb"), (139, "Leather Armor"), (140, "Needle Sash"), (141, "Guard Robe"), (142, "Cotton Robe"), (143, "Chain Mail"),
    (144, "Thorn Armor"), (145, "Splint Armor"), (146, "Happi Coat"), (147, "Wool Loincloth"), (148, "Corset"), (149, "Shell Armor"),
    (150, "Crab Armor"), (151, "Bone Armor"), (152, "Iron Mail"), (153, "Scale Mail"), (154, "Linen Outfit"), (155, "One-Piece Dress"),
    (156, "Linen Robe"), (157, "Wool Vest"), (158, "Wool Robe"), (159, "Battle Suit"), (160, "Silver Chain"), (161, "Gold Chain"),
    (162, "Feather Robe"), (163, "Master's Vest"), (164, "Magic Robe"), (165, "Thunder God's Garb"), (166, "Wing Mail"),
    (167, "Pirate Armor"), (168, "Rock Armor"), (169, "Night Armor"), (170, "Silver Mail"), (171, "Gold Mail"), (172, "Master's Robe"),
    (173, "Tai Chi Garb"), (174, "Nay-Kobold Garb"), (175, "General Armor"), (176, "Dragon Armor"), (177, "Warrior Armor"),
    (178, "Red Loincloth"), (179, "Ninja Garb"), (180, "Silk Robe"), (181, "Noble's Garb"), (182, "Party Dress"), (183, "Robe of the Dead"),
    (184, "Ivory Robe"), (185, "Fog Rope"), (186, "Great Earth Armor"), (187, "S Dragon Armor"), (188, "Phantasmal Coat"),
    (189, "Platinum Mail"), (190, "Diamond Mail"), (191, "Ginkaku Armor"), (192, "Kinkaku Armor"), (193, "Ancient Vestment"),
    (194, "Mythical Armor"), (195, "Wind-Spun Armor"), (196, "Bondage Suit"), (197, "Ogre Mail"), (198, "Goblin Overcoat"),
    (199, "Holy Armor"), (200, "Dragon Bone Armor"), (201, "Master's Garb"), (202, "Unicorn Robe"), (203, "Mermaid Robe"),
    (204, "Venus Armor"), (205, "Pirate King Vest"), (206, "Hero's Armor"), (207, "Guardian Garb"), (208, "Goddess Robe"), (209, "Bandana"),
    (210, "Leather Helm"), (211, "Forehead Guard"), (212, "Circlet"), (213, "Bone Helmet"), (214, "Fur Mask"), (215, "Pointy Hat"),
    (216, "Cotton Hat"), (217, "Feather Trinket"), (218, "Necklace"), (219, "Iron Helm"), (220, "Linen Hat"), (221, "Wool Hat"),
    (222, "Feather Hat"), (223, "Master's Headband"), (224, "Pirate Bandana"), (225, "Silver Circlet"), (226, "Silver Necklace"),
    (227, "Magical Hat"), (228, "Nay-Kobold Hat"), (229, "Gold Circlet"), (230, "Wing Helm"), (231, "Silver Helm"), (232, "Gold Helm"),
    (233, "Gold Necklace"), (234, "Gold Mask"), (235, "Horn Helm"), (236, "Warrior's Mask"), (237, "Dragon Helmet"), (238, "Gale Bandana"),
    (239, "NOble's Hat"), (240, "Ivory Crown"), (241, "Hat of Wisdom"), (242, "Ninja Head Piece"), (243, "Dragon Head Piece"),
    (244, "Platinum Helm"), (245, "Diamond Helm"), (246, "Ogre Helm"), (247, "Cat Mask"), (248, "Ribbon"), (249, "Goblin Court Hat"),
    (250, "Silk Hat"), (251, "Unicorn Hat"), (252, "Mermaid Crown"), (253, "Venus Comb"), (254, "Pirate King Crown"), (255, "Hero's Helmet"),
    (256, "Guardian Circlet"), (257, "Mystical Circlet"), (258, "Old Book Volume 1"), (259, "Old Book Volume 2"), (260, "Old Book Volume 3"),
    (261, "Old Book Volume 4"), (262, "Old Book Volume 5"), (263, "Old Book Volume 6"), (264, "Old Book Volume 7"),
    (265, "Old Book Volume 8"), (266, "Old Book Volume 9"), (267, "Old Book Volume 10"), (268, "Window Set 1"), (269, "Window Set 2"),
    (270, "Window Set 3"), (271, "Window Set 4"), (272, "Window Set 5"), (273, "Window Set 6"), (274, "Window Set 7"), (275, "Window Set 8"),
    (276, "Window Set 9"), (277, "Window Set 10"), (278, "Canvas 1"), (279, "Canvas 2"), (280, "Canvas 3"), (281, "Canvas 4"),
    (282, "Canvas 5"), (283, "Canvas 6"), (284, "Canvas 7"), (285, "Canvas 8"), (286, "Canvas 9"), (287, "Canvas 10"), (288, "Hull Paint 1"),
    (289, "Hull Paint 2"), (290, "Hull Paint 3"), (291, "Hull Paint 4"), (292, "Hull Paint 5"), (293, "Hull Paint 6"), (294, "Hull Paint 7"),
    (295, "Hull Paint 8"), (296, "Hull Paint 9"), (297, "Hull Paint 10"), (298, "Scale"), (299, "Dragon Scale"), (300, "Feather"),
    (301, "Giant Bird's Feather"), (302, "Horn"), (303, "Unicorn's Horn"), (304, "Skin"), (305, "Frog's Skin"), (306, "Bone"),
    (307, "Dragon's Bone"), (308, "Shell"), (309, "Giant Crab's Shell"), (310, "Seashell"), (311, "Pearl Shell"), (312, "Bad Iron Ore"),
    (313, "Normal Iron Ore"), (314, "Good Iron Ore"), (315, "Bad Silver Ore"), (316, "Normal Silver Ore"), (317, "Good Silver Ore"),
    (318, "Bad Gold Ore"), (319, "Normal Gold Ore"), (320, "Good Gold Ore"), (321, "Platinum"), (322, "Diamond"), (323, "Crystal Ball"),
    (324, "Flute"), (325, "Sugar"), (326, "Salt"), (327, "Soy Sauce"), (328, "Mayonnaise"), (329, "Candle"), (330, "Fur"),
    (331, "Native Costume"), (332, "Holly Berry"), (333, "Wine"), (334, "Rum"), (335, "Deer Antler"), (336, "Book"), (337, "Musk"),
    (338, "Ancient Text"), (339, "Herbal Medicine"), (340, "Flower Seed"), (341, "Wooden Amulet"), (342, "Fish"), (343, "Broiled Fish"),
    (344, "Steamed Bun"), (345, "Meat Bun"), (346, "Crab Bun"), (347, "Salad"), (348, "Pot of Failure"), (349, "Pot of Razril"),
    (350, "Pot of Obel"), (351, "Pot of Nay"), (352, "Pot of Na-Nal"), (353, "Gold Pot"), (354, "Celedon Pot"), (355, "Graffiti"),
    (356, "Hanging Scroll"), (357, "'Noble Portrait'"), (358, "'Abstract'"), (359, "'Landscape'"), (360, "'Flower'"), (361, "Voodoo Doll"),
    (362, "Angel Statue"), (363, "Knight Statue"), (364, "Good Luck Cat"), (365, "Pearl"), (366, "Iron Hammer"), (367, "Copper Hammer"),
    (368, "Silver Hammer"), (369, "Golden Hammer"), (370, "Fancy Wallpaper"), (371, "Fancy Table"), (372, "Fancy Sofa"),
    (373, "Fancy Console"), (374, "Tiger Carpet"), (375, "Mink Wallpaper"), (376, "Sheepskin Sofa"), (377, "Chinchilla Stand"),
    (378, "Forest Carpet"), (379, "Forest Wallpaper"), (380, "Log Desk"), (381, "Log Bench"), (382, "Log Display Stand"),
    (383, "Ocean Floor Carpet"), (384, "Wave Wallpaper"), (385, "Coral Table"), (386, "Seashell Bench"), (387, "Coral Console"),
    (388, "Tatami Mat"), (389, "Sliding Door"), (390, "Natural Wood Desk"), (391, "Natural Wood Bench"), (392, "Natural Wood Stand"),
    (393, "Simple Carpet"), (394, "Simple Wallpaper"), (395, "Simple Table"), (396, "Simple Sofa"), (397, "Simple Display Stand"),
    (398, "Stone of Strength"), (399, "Stone of Defense"), (400, "Stone of Skill"), (401, "Stone of Evasion"), (402, "Stone of Magic"),
    (403, "Stone of Magic Def"), (404, "Stone of Speed"), (405, "Stone of Luck"), (406, "Guard Ring"), (407, "Magic Ring"),
    (408, "Counter Ring"), (409, "Lucky Ring"), (410, "Power Ring"), (411, "Speed Ring"), (412, "Fire Magic Ring"), (413, "Water Magic Ring"),
    (414, "Thunder Magic Ring"), (415, "Wind Magic Ring"), (416, "Earth Magic Ring"), (417, "Magic Canceller"), (418, "Star Earrings"),
    (419, "Strength Sash"), (420, "Water Amulet"), (421, "Wind Amulet"), (422, "Thunder Amulet"), (423, "Flame Amulet"), (424, "Gold Emblem"),
    (425, "Cape"), (426, "Fur Cape"), (427, "Cape of Darkness"), (428, "Crimson Cape"), (429, "Blue Ribbon"), (430, "Pearl Ring"),
    (431, "Pearl Necklace"), (432, "Pearl Bracelet"), (433, "Glowing Hand Mirror"), (434, "Double-Strike Orb"), (435, "Fury Orb"),
    (436, "Violence Orb"), (437, "Medicine Orb"), (438, "Drain Orb"), (439, "Killer Orb"), (440, "Skunk Orb"), (441, "Fortune Orb"),
    (442, "Prosperity Orb"), (443, "Warrior Orb"), (444, "Wizard Orb"), (445, "Champion's Orb"), (446, "Sunbeam Orb"), (447, "Alert Orb"),
    (448, "Gale Orb"), (449, "Slash Orb"), (450, "Counter Orb"), (451, "Fancy Garb"), (452, "Taisuke's Clothes"), (453, "Snowe's Armor"),
    (454, "Snowe's Noble Garb"), (455, "Snowe's Pirate Garb"), (456, "Snowe's Rags"), (457, "Interior Design Book"), (458, "Message Bottle"),
    (459, "Fancy Carpet"), (460, "Blue Fox Desk"), (461, "Document"), (492, "Bad Cotton Cloth"), (493, "Normal Cotton Cloth"),
    (494, "Good Cotton CLoth"), (495, "Bad Flax Cloth"), (496, "Normal Flax Cloth"), (497, "Good Flax Cloth"), (498, "Bad Wool Cloth"),
    (499, "Normal Wool Cloth"), (500, "Good Wool Cloth"), (501, "Silk"), (502, "Ruins Entry Permit"), (503, "Bonito"), (504, "Red Snapper"),
    (505, "Mackerel"), (506, "Puffer Fish"), (507, "Sardine"), (508, "Crab"), (509, "Minced Bonito"), (510, "Whole Roast Snapper"),
    (511, "Mackerel Miso Stew"), (512, "Puffer Fish Sashimi"), (513, "Broiled Sardine"), (514, "Crab Stew"), (515, "Lilan"),
    (516, "Knight's Lunch"), (517, "Special Lunch"), (518, "Poisonous Mushroom"), (519, "Mysterious Mushroom"), (520, "Silence Mushroom"),
    (521, "Sleep Mushroom"), (522, "Gloomy Mushroom"), (523, "Bucket Mushroom"), (524, "Poisonous Mint"), (525, "Mysterious Mint"),
    (526, "Silence Mint"), (527, "Sleep Mint"), (528, "Gloomy Mint"), (529, "Bucket Mint"), (530, "Stair Room Key"),
    (531, "Figure of Old Man"), (532, "Master Graffiti"), (533, "Maestro Graffiti"), (534, "Lotery Ticket"),
    (539, "Imbues Sword With the Power of Fire"), (540, "Platinum Shield"), (541, "Foot Gear-Part of Ivory Set"), (542, "Body Gear"),
    (543, "Body Gear-Part of Goblin Set"), (544, "Pirate King Crown"), (545, "Dragon Scale"), (546, "Steamed Bun"), (547, "Magic Ring"),
    (548, "Holds Rune That Enables More Countering"), (549, "Treasure Map"), (550, "Key To Stair Room-Fort El-Eal"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_potch_and_items() {
        let mut d = vec![0u8; LEN];
        d[CHARACTERS + 10] = 120;
        d[CHARACTERS + 12] = 130;
        d[POTCH] = 7;
        d[BAG + 8] = 1;
        d[BAG + 12] = 5;
        assert!(!looks_like(&d));
        let sum = crc(&d);
        d[CRC..CRC + 4].copy_from_slice(&sum);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Items/Medicine (1)").unwrap(), 5);
        assert!(doc.view.pointer("/Characters/Elenor").is_none());
        doc.set("/Items/Medicine (1)", 99.into()).unwrap();
        doc.set("/General/Potch", 99_999_999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!(parse(&out).unwrap().view.pointer("/General/Potch").unwrap(), 99_999_999);
    }
}
