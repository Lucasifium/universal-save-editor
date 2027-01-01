//! Fallout and Fallout 2 `SAVE.DAT` (one per `SAVEGAME\SLOTnn` folder): big-endian, no
//! packing and no checksum. A 30,051-byte header (name, description, map, thumbnail), then
//! each engine subsystem's data in a fixed order: global variables, the visited maps, the
//! player object (hit points and the inventory, items nested in containers), the player's
//! critter data (S.P.E.C.I.A.L., skills), kill counts, tagged skills, perks, combat state,
//! (Fallout 2: party AI packets), level / experience / skill points, (Fallout 1: event
//! queue), traits.
//!
//! Some lengths aren't stored: the number of global variables, the extra bytes after each
//! item (0, 4 or 8, depending on the item's prototype in the game's data files) and, in
//! Fallout 2, how many party members have perks and AI packets. Each is worked out by
//! trying the possibilities and keeping the one where everything after it reads right; when
//! more than one fits, the inventory is shown but not editable.
//!
//! Layout and name tables after fallout-se (Ali Raheem, MIT OR Apache-2.0), with two
//! corrections: Fallout 2's critter data is one int longer (376 bytes), and its trait 13 is Sex
//! Appeal. Every value is changed in place.

use super::bytes::{i16_be_at, i32_be_at};
use super::fields::{open_to, Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use serde_json::Value;

const HEADER_LEN: usize = 30_051;
const SKILLS: usize = 18;

pub(crate) const SPECIAL: [&str; 7] = ["Strength", "Perception", "Endurance", "Charisma", "Intelligence", "Agility", "Luck"];

const SKILL_NAMES: [&str; SKILLS] = [
    "Small Guns", "Big Guns", "Energy Weapons", "Unarmed", "Melee Weapons", "Throwing", "First Aid", "Doctor", "Sneak", "Lockpick", "Steal", "Traps", "Science",
    "Repair", "Speech", "Barter", "Gambling", "Outdoorsman",
];

const TRAITS_F1: [&str; 16] = [
    "Fast Metabolism", "Bruiser", "Small Frame", "One Hander", "Finesse", "Kamikaze", "Heavy Handed", "Fast Shot", "Bloody Mess", "Jinxed", "Good Natured",
    "Chem Reliant", "Chem Resistant", "Night Person", "Skilled", "Gifted",
];

/// Fallout 2 replaced Night Person with Sex Appeal.
const TRAITS_F2: [&str; 16] = [
    "Fast Metabolism", "Bruiser", "Small Frame", "One Hander", "Finesse", "Kamikaze", "Heavy Handed", "Fast Shot", "Bloody Mess", "Jinxed", "Good Natured",
    "Chem Reliant", "Chem Resistant", "Sex Appeal", "Skilled", "Gifted",
];

const KILLS_F1: [&str; 15] = [
    "Men", "Women", "Children", "Super Mutants", "Ghouls", "Brahmin", "Radscorpions", "Rats", "Floaters", "Centaurs", "Robots", "Dogs", "Mantises", "Deathclaws",
    "Plants",
];

const KILLS_F2: [&str; 19] = [
    "Men", "Women", "Children", "Super Mutants", "Ghouls", "Brahmin", "Radscorpions", "Rats", "Floaters", "Centaurs", "Robots", "Dogs", "Mantises", "Deathclaws",
    "Plants", "Geckos", "Aliens", "Giant Ants", "Big Bad Bosses",
];

const PERKS_F1: [&str; 64] = [
    "Awareness", "Bonus HtH Attacks", "Bonus HtH Damage", "Bonus Move", "Bonus Ranged Damage", "Bonus Rate of Fire", "Earlier Sequence", "Faster Healing",
    "More Criticals", "Night Vision", "Presence", "Rad Resistance", "Toughness", "Strong Back", "Sharpshooter", "Silent Running", "Survivalist", "Master Trader",
    "Educated", "Healer", "Fortune Finder", "Better Criticals", "Empathy", "Slayer", "Sniper", "Silent Death", "Action Boy", "Mental Block", "Lifegiver", "Dodger",
    "Snakeater", "Mr. Fixit", "Medic", "Master Thief", "Speaker", "Heave Ho!", "Friendly Foe", "Pickpocket", "Ghost", "Cult of Personality", "Scrounger",
    "Explorer", "Flower Child", "Pathfinder", "Animal Friend", "Scout", "Mysterious Stranger", "Ranger", "Quick Pockets", "Smooth Talker", "Swift Learner", "Tag!",
    "Mutate!", "Nuka-Cola Addiction", "Buffout Addiction", "Mentats Addiction", "Psycho Addiction", "Radaway Addiction", "Weapon Long Range", "Weapon Accurate",
    "Weapon Penetrate", "Weapon Knockback", "Powered Armor", "Combat Armor",
];

const PERKS_F2: [&str; 119] = [
    "Awareness", "Bonus HtH Attacks", "Bonus HtH Damage", "Bonus Move", "Bonus Ranged Damage", "Bonus Rate of Fire", "Earlier Sequence", "Faster Healing",
    "More Criticals", "Night Vision", "Presence", "Rad Resistance", "Toughness", "Strong Back", "Sharpshooter", "Silent Running", "Survivalist", "Master Trader",
    "Educated", "Healer", "Fortune Finder", "Better Criticals", "Empathy", "Slayer", "Sniper", "Silent Death", "Action Boy", "Mental Block", "Lifegiver", "Dodger",
    "Snakeater", "Mr. Fixit", "Medic", "Master Thief", "Speaker", "Heave Ho!", "Friendly Foe", "Pickpocket", "Ghost", "Cult of Personality", "Scrounger",
    "Explorer", "Flower Child", "Pathfinder", "Animal Friend", "Scout", "Mysterious Stranger", "Ranger", "Quick Pockets", "Smooth Talker", "Swift Learner", "Tag!",
    "Mutate!", "Nuka-Cola Addiction", "Buffout Addiction", "Mentats Addiction", "Psycho Addiction", "Radaway Addiction", "Weapon Long Range", "Weapon Accurate",
    "Weapon Penetrate", "Weapon Knockback", "Powered Armor", "Combat Armor", "Weapon Scope Range", "Weapon Fast Reload", "Weapon Night Sight", "Weapon Flameboy",
    "Armor Advanced I", "Armor Advanced II", "Jet Addiction", "Tragic Addiction", "Armor Charisma", "Gecko Skinning", "Dermal Impact Armor",
    "Dermal Impact Assault Enhancement", "Phoenix Armor Implants", "Phoenix Assault Enhancement", "Vault City Inoculations", "Adrenaline Rush", "Cautious Nature",
    "Comprehension", "Demolition Expert", "Gambler", "Gain Strength", "Gain Perception", "Gain Endurance", "Gain Charisma", "Gain Intelligence", "Gain Agility",
    "Gain Luck", "Harmless", "Here and Now", "HtH Evade", "Kama Sutra Master", "Karma Beacon", "Light Step", "Living Anatomy", "Magnetic Personality",
    "Negotiator", "Pack Rat", "Pyromaniac", "Quick Recovery", "Salesman", "Stonewall", "Thief", "Weapon Handling", "Vault City Training",
    "Alcohol Raised Hit Points", "Alcohol Raised Hit Points II", "Alcohol Lowered Hit Points", "Alcohol Lowered Hit Points II", "Autodoc Raised Hit Points",
    "Autodoc Raised Hit Points II", "Autodoc Lowered Hit Points", "Autodoc Lowered Hit Points II", "Expert Excrement Expeditor", "Weapon Enhanced Knockout",
    "Jinxed",
];

/// Item prototype numbers and names: fallout-se's table, filled in from the lists in
/// efossvold's fallout2-save-editor (GPL-3.0) and freesalu's fallout-2-editor (MIT).
/// Fallout 2 kept Fallout's numbers. Other items show their number.
const ITEMS: &[(i32, &str)] = &[
    (1, "Leather Armor"),
    (2, "Metal Armor"),
    (3, "Power Armor"),
    (4, "Knife"),
    (5, "Club"),
    (6, "Sledgehammer"),
    (7, "Spear"),
    (8, "10mm Pistol"),
    (9, "10mm SMG"),
    (10, "Hunting Rifle"),
    (11, "Flamer"),
    (12, "Minigun"),
    (13, "Rocket Launcher"),
    (14, "Explosive Rocket"),
    (15, "Plasma Rifle"),
    (16, "Laser Pistol"),
    (17, "Combat Armor"),
    (18, "Desert Eagle .44"),
    (19, "Rock"),
    (20, "Crowbar"),
    (21, "Brass Knuckles"),
    (22, "14mm Pistol"),
    (23, "Assault Rifle"),
    (24, "Plasma Pistol"),
    (25, "Grenade (Frag)"),
    (26, "Grenade (Plasma)"),
    (27, "Grenade (Pulse)"),
    (28, "Gatling Laser"),
    (29, "10mm JHP"),
    (30, "10mm AP"),
    (31, ".44 Magnum JHP"),
    (32, "Flamethrower Fuel"),
    (33, "14mm AP"),
    (34, ".223 FMJ"),
    (35, "5mm JHP"),
    (36, "5mm AP"),
    (37, "Rocket AP"),
    (38, "Small Energy Cell"),
    (39, "Micro Fusion Cell"),
    (40, "Stimpak"),
    (41, "Bottle Caps"),
    (45, "Throwing Knife"),
    (47, "First Aid Kit"),
    (48, "RadAway"),
    (49, "Antidote"),
    (51, "Dynamite"),
    (52, "Geiger Counter"),
    (53, "Mentats"),
    (54, "Stealth Boy"),
    (55, "Water Chip"),
    (56, "Dog Tags"),
    (57, "Bug"),
    (58, "Tape"),
    (59, "Motion Sensor"),
    (71, "Fruit"),
    (72, "Briefcase"),
    (73, "Big Book of Science"),
    (74, "Leather Jacket"),
    (75, "Tool"),
    (76, "Dean's Electronics"),
    (77, "Electronic Lockpick"),
    (78, "Fuzzy Painting"),
    (79, "Flare"),
    (80, "First Aid Book"),
    (81, "Iguana-on-a-stick"),
    (84, "Lockpicks"),
    (85, "Plastic Explosives"),
    (86, "Scout Handbook"),
    (87, "Buffout"),
    (88, "Watch"),
    (89, "Motor"),
    (91, "Doctor's Bag"),
    (92, "Scorpion Tail"),
    (94, "Shotgun"),
    (95, "12 ga. Shotgun Shells"),
    (98, "Junk"),
    (99, "Gold Locket"),
    (100, "Radio"),
    (101, "Lighter"),
    (102, "Guns and Bullets"),
    (103, "Iguana-on-a-stick"),
    (104, "Tape Recorder"),
    (106, "Nuka-Cola"),
    (109, "Rad-X"),
    (110, "Psycho"),
    (111, ".44 Magnum FMJ"),
    (112, "Urn"),
    (113, "Robes"),
    (114, "Tangler's Hand"),
    (115, "Super Sledge"),
    (116, "Ripper"),
    (117, "Flower"),
    (118, "Laser Rifle"),
    (119, "Necklace"),
    (120, "Alien Blaster"),
    (121, "9mm Ball"),
    (122, "9mm Mauser"),
    (123, "Psychic Nullifier"),
    (124, "Beer"),
    (125, "Booze"),
    (126, "Water Flask"),
    (127, "Rope"),
    (140, "Access Card"),
    (141, "COC Badge"),
    (142, "COC Badge"),
    (143, "Sniper Rifle"),
    (144, "Super Stimpak"),
    (159, "Molotov Cocktail"),
    (160, "Cattle Prod"),
    (161, "Red Ryder BB Gun"),
    (162, "Red Ryder LE BB Gun"),
    (163, "BBs"),
    (164, "Brotherhood Tape"),
    (190, "FEV Disk"),
    (191, "Security Disk"),
    (192, "Alpha Experiment Disk"),
    (193, "Delta Experiment Disk"),
    (194, "Vree's Experiment Disk"),
    (195, "Brotherhood Honor Code"),
    (196, "Mutant Transmission"),
    (205, "Flare (lit)"),
    (206, "Dynamite (armed)"),
    (207, "Geiger Counter (on)"),
    (208, "Motion Sensor (on)"),
    (209, "Plastic Explosives (armed)"),
    (210, "Stealth Boy (on)"),
    (215, "Brotherhood History"),
    (216, "Maxon's History"),
    (217, "Maxson's Journal"),
    (221, "Security Card"),
    (222, "Field Switch"),
    (224, "Small Statuette"),
    (225, "Cat's Paw Magazine"),
    (226, "Box of Noodles"),
    (227, "Small Dusty Box of Some Sort"),
    (228, "Technical Manual"),
    (229, "Small Piece of Machinery"),
    (230, "Vault Records"),
    (231, "Military Base Security Codes"),
    (232, "Hardened Power Armor"),
    (233, "Turbo Plasma Rifle"),
    (234, "Spiked Knuckles"),
    (235, "Power Fist"),
    (236, "Combat Knife"),
    (237, "Chemistry Journals"),
    (238, "Regulator Transmission"),
    (239, "Brotherhood Armor"),
    (240, "Tesla Armor"),
    (241, ".223 Pistol"),
    (242, "Combat Shotgun"),
];

const ITEMS_F2: &[(i32, &str)] = &[
    (251, "Anna's Bones"),
    (252, "Anna's Gold Locket"),
    (253, "Fuel Cell Controller"),
    (254, "Fuel Cell Regulator"),
    (255, "Day Pass"),
    (256, "False Citizenship Papers"),
    (257, "Cornelius' Gold Watch"),
    (258, "Hydroelectric Part"),
    (259, "Jet"),
    (260, "Jet Antidote"),
    (261, "Jonny's BB Gun"),
    (262, "Rubber Boots"),
    (263, "Slag Message"),
    (265, "Combat Leather Jacket"),
    (266, "Vic's Radio"),
    (267, "Vic's Water Flask"),
    (268, "H&K CAWS"),
    (269, "Robot Parts"),
    (270, "Robo Rocket Launcher"),
    (271, "Broc Flower"),
    (272, "Xander Root"),
    (273, "Healing Powder"),
    (274, "Robo Rocket Ammo"),
    (275, "Trophy of Recognition"),
    (276, "Gecko Pelt"),
    (277, "Golden Gecko Pelt"),
    (278, "Flint"),
    (279, "Neural Interface"),
    (280, "Sharpened Spear"),
    (281, "Dixon's Eye"),
    (282, "Clifton's Eye"),
    (283, "Tommy Gun"),
    (284, "Meat Jerky"),
    (285, "Radscorpion Limbs"),
    (286, "Firewood"),
    (287, "Scoped Hunting Rifle"),
    (289, "Shovel"),
    (290, "Robo Melee Weapon 1"),
    (291, "Robo Melee Weapon 2"),
    (292, "Boxing Gloves"),
    (293, "Plated Boxing Gloves"),
    (294, "Vault 13 Holodisk"),
    (295, "Cheezy Poofs"),
    (296, "HK P90c"),
    (297, "Metal Pole"),
    (298, "Trapper Town Key"),
    (299, "Pipe Rifle"),
    (300, "Zip Gun"),
    (301, "Clipboard"),
    (302, "Gecko Holodisk"),
    (303, "Reactor Holodisk"),
    (304, "Deck of Tragic Cards"),
    (305, "Yellow Reactor Keycard"),
    (306, "Red Reactor Keycard"),
    (307, "3 Step Plasma Transformer"),
    (308, "Super Tool Kit"),
    (309, "Talisman"),
    (310, "Gamma Gulp Beer"),
    (311, "Roentgen Rum"),
    (312, "Part Requisition Form"),
    (313, ".44 Magnum Revolver"),
    (314, "Condom (blue package)"),
    (315, "Condom (green package)"),
    (316, "Condom (red package)"),
    (317, "Cosmetics Case"),
    (318, "Empty Hypodermic Needle"),
    (319, "Switchblade"),
    (320, "Sharpened Pole"),
    (321, "Cybernetic Brain"),
    (322, "Human Brain"),
    (323, "Chimpanzee Brain"),
    (324, "Abnormal Brain"),
    (325, "Dice"),
    (326, "Loaded Dice"),
    (327, "Easter Egg"),
    (328, "Magic 8 Ball"),
    (329, "Mutagenic Serum"),
    (331, "Cat's Paw Issue #5"),
    (332, "M3A1 Grease Gun SMG"),
    (333, "Heart Pills"),
    (334, "Poison"),
    (335, "Moore's Briefcase"),
    (336, "Moore's Briefcase"),
    (337, "Lynette Holodisk"),
    (338, "Westin Holodisk"),
    (339, "NCR Spy Holodisk"),
    (340, "Doctor's Papers"),
    (341, "Presidential Pass"),
    (342, "Ranger's Pin"),
    (343, "Ranger's Map"),
    (348, "Advanced Power Armor"),
    (349, "Advanced Power Armor Mk II"),
    (350, "Bozar"),
    (351, "FN FAL"),
    (352, "H&K G11"),
    (353, "XL70E3"),
    (354, "Pancor Jackhammer"),
    (355, "Light Support Weapon"),
    (356, "Voice Recognition Module"),
    (357, ".45 Caliber"),
    (358, "2mm EC"),
    (359, "4.7mm Caseless"),
    (360, "9mm Ammo"),
    (361, "HN Needler Cartridge"),
    (362, "HN AP Needler Cartridge"),
    (363, "7.62mm"),
    (364, "Robot Motivator"),
    (365, "Plant Spike"),
    (366, "G.E.C.K."),
    (371, "Claw"),
    (372, "Claw"),
    (373, "Vault 15 Keycard"),
    (377, "Vault 15 Computer Parts"),
    (378, "Cookie"),
    (379, "Leather Armor Mk II"),
    (380, "Metal Armor Mk II"),
    (381, "Combat Armor Mk II"),
    (382, "Flamethrower Fuel Mk II"),
    (383, "Shiv"),
    (384, "Wrench"),
    (385, "Sawed-Off Shotgun"),
    (386, "Louisville Slugger"),
    (387, "M60"),
    (388, "Needler Pistol"),
    (389, "Avenger Minigun"),
    (390, "Solar Scorcher"),
    (391, "H&K G11E"),
    (392, "M72 Gauss Rifle"),
    (393, "Phazer"),
    (394, "PPK12 Gauss Pistol"),
    (395, "Vindicator Minigun"),
    (396, "YK32 Pulse Pistol"),
    (397, "YK42B Pulse Rifle"),
    (398, ".44 Magnum (Speed Load)"),
    (399, "Super Cattle Prod"),
    (400, "Improved Flamer"),
    (401, "Laser Rifle (Ext. Cap.)"),
    (402, "Magneto-Laser Pistol"),
    (403, "FN FAL (Night Sight)"),
    (404, "Desert Eagle (Exp. Mag.)"),
    (405, "Assault Rifle (Exp. Mag.)"),
    (406, "Plasma Pistol (Ext. Cap.)"),
    (407, "Mega Power Fist"),
    (408, "Field Medic First Aid Kit"),
    (409, "Paramedic's Bag"),
    (410, "Expanded Lockpick Set"),
    (411, "Electronic Lockpick Mk II"),
    (412, "Oil Can"),
    (413, "Stables ID Badge"),
    (414, "Vault 15 Shack Key"),
    (415, "Spectacles"),
    (416, "Empty Jet Canister"),
    (417, "Oxygen Tank"),
    (418, "Poison Tank"),
    (419, "Mine Parts"),
    (420, "Morningstar Script"),
    (421, "Holy Hand Grenade"),
    (422, "Excavator Chip"),
    (423, "Gold Nugget"),
    (424, "Monument Chunk"),
    (426, "Uranium Ore"),
    (427, "Flame Breath"),
    (428, "Medical Supplies"),
    (429, "Gold Tooth"),
    (430, "Howitzer Shell"),
    (431, "Ramirez Box (closed)"),
    (432, "Ramirez Box (open)"),
    (433, "Mirrored Shades"),
    (436, "Deck of Cards"),
    (437, "Deck of Marked Cards"),
    (439, "Pocket Lint"),
    (440, "Bio-Med Gel"),
    (441, "Blondie's Dog-Tags"),
    (442, "Angel Eyes' Dog-Tags"),
    (443, "Tuco's Dog-Tags"),
    (444, "Raider's Map"),
    (445, "Sheriff's Badge"),
    (446, "Vertibird Plans"),
    (447, "Bishop's Holodisk"),
    (448, "Account Book"),
    (450, "Torn Paper 1"),
    (451, "Torn Paper 2"),
    (452, "Torn Paper 3"),
    (453, "Password Paper"),
    (454, "Explosive Switch"),
    (457, "Hubologists' Field Report"),
    (458, "Military Base Holodisk 5"),
    (459, "Military Base Holodisk 1"),
    (460, "Military Base Holodisk 2"),
    (461, "Military Base Holodisk 3"),
    (462, "Military Base Holodisk 4"),
    (463, "Evacuation Holodisk"),
    (464, "Experiment Holodisk"),
    (465, "Medical Holodisk"),
    (466, "Password Paper"),
    (468, "Smitty's Meal"),
    (469, "Rot Gut"),
    (470, "Ball Gag"),
    (471, "The Lavender Flower"),
    (472, "Hubologists' Holodisk"),
    (473, "Mutated Toe"),
    (474, "Daisies"),
    (476, "Enlightened One's Letter"),
    (477, "Broadcast Holodisk"),
    (478, "Sierra Mission Holodisk"),
    (479, "NavCom Parts"),
    (480, "Bonus +1 Agility"),
    (481, "Bonus +1 Intelligence"),
    (482, "Bonus +1 Strength"),
    (483, "Fallout 2 Hintbook"),
    (484, "Player's Ear"),
    (485, "Masticator's Ear"),
    (486, "Refined Uranium Ore"),
    (487, "Note From Francis"),
    (488, "K-9 Motivator"),
    (489, "Special Boxer Weapon"),
    (490, "NCR History Holodisk"),
    (491, "Mr. Nixon Doll"),
    (492, "Tanker Fob"),
    (493, "Teachings Holodisk"),
    (494, "Kokoweef Script"),
    (495, "Presidential Access Key"),
    (496, "Boxing Gloves"),
    (497, "Plated Boxing Gloves"),
    (498, "Dual Plasma Cannon"),
    (499, "PIPBoy Lingual Enhancer"),
    (500, "FN FAL HPFA"),
    (503, "Blue Memory Module"),
    (504, "Green Memory Module"),
    (505, "Red Memory Module"),
    (506, "Yellow Memory Module"),
    (507, "Decomposing Body"),
    (508, "Rubber Doll"),
    (509, "Damaged Rubber Doll"),
    (516, "PIPBoy Medical Enhancer"),
    (517, "Little Jesus"),
    (518, "Dual Minigun"),
    (519, "Bottle Caps"),
    (520, "Heavy Dual Minigun"),
    (522, "Wakizashi Blade"),
    (523, "Survey Map"),
    (524, "Bridgekeeper's Robes"),
    (525, "Hypo"),
    (530, "End Boss Knife"),
    (531, "End Boss Plasma Gun"),
];

pub const CAPS_PID: i32 = 41;

pub fn item_name(f2: bool, pid: i32) -> Option<&'static str> {
    let idx = pid & 0x00FF_FFFF;
    ITEMS.iter().chain(if f2 { ITEMS_F2 } else { &[] }).find(|(p, _)| *p == idx).map(|x| x.1)
}

fn text(d: &[u8], at: usize, len: usize) -> String {
    let raw = d.get(at..at + len).unwrap_or_default();
    super::bethesda_legacy_text(&raw[..raw.iter().position(|&c| c == 0).unwrap_or(raw.len())])
}

/// The minor version in the header: 1 is always Fallout; 2 is Fallout 2, or Fallout with its
/// 1.2 patch.
fn version(d: &[u8]) -> Option<i16> {
    if d.len() < HEADER_LEN + 64 || !d.starts_with(b"FALLOUT SAVE FILE") || i16_be_at(d, 24)? != 1 || d[28] != b'R' {
        return None;
    }
    i16_be_at(d, 26).filter(|v| (1..=2).contains(v))
}

pub fn looks(d: &[u8]) -> bool {
    version(d).is_some()
}

/// One inventory entry: where its count is, its prototype number, and the item's extra
/// bytes (8 for weapons: rounds loaded and the ammo's prototype).
#[derive(Clone, Debug)]
struct Item {
    qty_at: usize,
    pid: i32,
    extra_at: usize,
    extra: usize,
    depth: usize,
}

/// Visited-map list (handler 3) at `at`: (count, end) when it reads as one.
fn map_list(d: &[u8], at: usize) -> Option<(Vec<String>, usize)> {
    let n = i32_be_at(d, at)?;
    if !(1..=512).contains(&n) {
        return None;
    }
    let mut q = at + 4;
    let mut names = vec![];
    for _ in 0..n {
        let s = d.get(q..(q + 17).min(d.len()))?;
        let nul = s.iter().position(|&c| c == 0)?;
        let name = &s[..nul];
        if name.len() < 5 || !name.is_ascii() || !name.to_ascii_uppercase().ends_with(b".SAV") {
            return None;
        }
        names.push(String::from_utf8_lossy(name).into_owned());
        q += nul + 1;
    }
    let automap = i32_be_at(d, q)?;
    if !(0..=200_000_000).contains(&automap) {
        return None;
    }
    Some((names, q + 4))
}

struct Walk<'a> {
    d: &'a [u8],
    steps: usize,
    stack: Vec<Item>,
    found: Vec<(Vec<Item>, usize)>,
    proto_len: usize,
}

const MAX_STEPS: usize = 400_000;

impl Walk<'_> {
    /// Does an item object start at `at` (its 18-int header and inventory header)?
    fn item_header(&self, at: usize) -> Option<(i32, i32)> {
        let d = self.d;
        let (tile, pid, cid, inv) = (i32_be_at(d, at + 4)?, i32_be_at(d, at + 44)?, i32_be_at(d, at + 48)?, i32_be_at(d, at + 72)?);
        let ok = (tile == -1 || cid == -1) && (pid >> 24) == 0 && (1..0x10000).contains(&(pid & 0xFF_FFFF)) && (-1..1000).contains(&inv);
        ok.then_some((pid, inv.max(0)))
    }

    /// `n` (count, item) entries from `at`; `k` gets where they end. Returns true to stop.
    fn items(&mut self, at: usize, n: usize, depth: usize, k: &mut dyn FnMut(&mut Self, usize) -> bool) -> bool {
        if n == 0 {
            return k(self, at);
        }
        self.steps += 1;
        if self.steps > MAX_STEPS || depth > 4 {
            return self.steps > MAX_STEPS;
        }
        let Some(qty) = i32_be_at(self.d, at) else { return false };
        if qty < 1 {
            return false;
        }
        let Some((pid, inner)) = self.item_header(at + 4) else { return false };
        let data = at + 4 + 84 + 4; // header, inventory header, item flags
        for extra in [0usize, 4, 8] {
            self.stack.push(Item { qty_at: at, pid, extra_at: data, extra, depth });
            let stop = self.items(data + extra, inner as usize, depth + 1, &mut |w: &mut Self, end: usize| w.items(end, n - 1, depth, &mut *k));
            self.stack.pop();
            if stop {
                return true;
            }
        }
        false
    }

    /// The critter data (handler 6), kill counts and tagged skills read right at `at`.
    fn proto_ok(&self, at: usize, kills: usize) -> bool {
        let d = self.d;
        let Some(sneak) = i32_be_at(d, at) else { return false };
        let stat = |i: usize| i32_be_at(d, at + 8 + 4 * i);
        let special = (0..7).all(|i| stat(i).is_some_and(|v| (1..=10).contains(&v)));
        let age = stat(33).is_some_and(|v| (1..=150).contains(&v));
        let gender = stat(34).is_some_and(|v| v == 0 || v == 1);
        let skills = (0..SKILLS).all(|i| i32_be_at(d, at + 288 + 4 * i).is_some_and(|v| (0..=1000).contains(&v)));
        let k = at + self.proto_len;
        let kills_ok = (0..kills).all(|i| i32_be_at(d, k + 4 * i).is_some_and(|v| v >= 0));
        let tags_ok = (0..4).all(|i| i32_be_at(d, k + 4 * kills + 4 * i).is_some_and(|v| (-1..SKILLS as i32).contains(&v)));
        (sneak == 0 || sneak == 1) && special && age && gender && skills && kills_ok && tags_ok
    }
}

struct Layout {
    f2: bool,
    globals: usize,
    maps: Vec<String>,
    player: usize,
    items: Vec<Item>,
    /// More than one way to read the inventory fits.
    ambiguous: bool,
    proto: usize,
    kills: usize,
    tags: usize,
    perks: usize,
    pc: usize,
    traits: usize,
}

/// Fallout 1's event queue (handler 15): count, then (time, type, object) and a payload
/// whose size depends on the type. Returns its end.
fn event_queue(d: &[u8], at: usize) -> Option<usize> {
    let n = i32_be_at(d, at)?;
    if !(0..=10_000).contains(&n) {
        return None;
    }
    let mut q = at + 4;
    for _ in 0..n {
        let ty = i32_be_at(d, q + 4)?;
        q += 12
            + match ty {
                0 => 24,
                2 => 12,
                3 | 6 => 8,
                1 | 4 | 5 | 7..=12 => 0,
                _ => return None,
            };
    }
    (q <= d.len()).then_some(q)
}

/// The combat block (handler 11) at `at`: flags, and when in combat the turn data, the
/// combatants and (`ai`) four ints of AI state per combatant. Returns its end.
fn combat(d: &[u8], at: usize, ai: bool) -> Option<usize> {
    let flags = i32_be_at(d, at)?;
    if flags & 1 == 0 {
        return Some(at + 4);
    }
    let (com, noncom, total) = (i32_be_at(d, at + 16)?, i32_be_at(d, at + 20)?, i32_be_at(d, at + 24)?);
    if com < 0 || noncom < 0 || com + noncom != total || total > 500 {
        return None;
    }
    let end = at + 32 + 4 * total as usize * if ai { 5 } else { 1 };
    (end <= d.len()).then_some(end)
}

/// A trait is only had once: choosing the one in the other slot empties that slot.
#[derive(Debug)]
struct Traits;

impl crate::tree::Rules for Traits {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let other = match ptr {
            "/Trait slots/Trait 1" => "/Trait slots/Trait 2",
            "/Trait slots/Trait 2" => "/Trait slots/Trait 1",
            _ => return vec![],
        };
        match view.pointer(ptr) {
            Some(v) if v != "(none)" && view.pointer(other) == Some(v) => vec![(other.into(), "(none)".into())],
            _ => vec![],
        }
    }
    fn check(&self, _ptr: &str, _v: &Value, _view: &Value) -> Result<(), String> {
        Ok(())
    }
}

fn traits_ok(d: &[u8], at: usize) -> bool {
    let (Some(a), Some(b)) = (i32_be_at(d, at), i32_be_at(d, at + 4)) else { return false };
    let ok = |t: i32| (-1..16).contains(&t);
    ok(a) && ok(b) && (a == -1 || a != b)
}

/// Level, experience and unspent skill points (handler 13) look right at `at`.
fn pc_ok(d: &[u8], at: usize) -> bool {
    let (Some(points), Some(level), Some(exp)) = (i32_be_at(d, at), i32_be_at(d, at + 4), i32_be_at(d, at + 8)) else { return false };
    (0..=1_000_000).contains(&points) && (1..=9999).contains(&level) && exp >= 0
}

fn layout(d: &[u8]) -> Result<Layout, String> {
    if version(d).ok_or(problem!(OtherFile, "not a Fallout SAVE.DAT"))? == 1 {
        return layout_of(d, false);
    }
    // Fallout begins in 2161 and Fallout 2 in 2241.
    let f2 = i16_be_at(d, 105).is_none_or(|year| year >= 2241);
    layout_of(d, f2).or_else(|why| layout_of(d, !f2).map_err(|_| why))
}

fn layout_of(d: &[u8], f2: bool) -> Result<Layout, String> {
    let start = HEADER_LEN + 4;
    let extra = usize::from(!f2); // Fallout 1 adds a byte after the globals
    let (globals, maps, after_maps) = (1..5000)
        .find_map(|n| {
            let (maps, end) = map_list(d, start + 4 * n + extra)?;
            // The globals are written twice; the copy must match.
            let len = 4 * n + extra;
            (d.get(end..end + len)? == d.get(start..start + len)?).then_some((n, maps, end + len))
        })
        .ok_or(problem!(Missing, "couldn't find the global variables"))?;
    let player = after_maps;
    let d_ = d;
    let (pid, inv_len) = (i32_be_at(d, player + 44).ok_or(problem!(CutOff, "short file"))?, i32_be_at(d, player + 72).ok_or(problem!(CutOff, "short file"))?);
    if pid != 0x0100_0000 || !(0..1000).contains(&inv_len) {
        return Err(problem!(NoPlayer, "the player object isn't where it should be").into());
    }
    let proto_len = if f2 { 376 } else { 372 };
    let kill_n = if f2 { 19 } else { 15 };
    let mut w = Walk { d: d_, steps: 0, stack: vec![], found: vec![], proto_len };
    let first = player + 84 + 44; // object header, inventory header, critter data
    w.items(first, inv_len as usize, 0, &mut |w: &mut Walk, end: usize| {
        if w.proto_ok(end + 4, kill_n) {
            w.found.push((w.stack.clone(), end + 4));
        }
        w.found.len() > 1
    });
    if w.found.is_empty() {
        return Err(if w.steps > MAX_STEPS { "the inventory has too many possible readings" } else { "couldn't read the inventory" }.into());
    }
    let ambiguous = w.found.len() > 1;
    let (items, proto) = w.found.swap_remove(0);
    let kills = proto + proto_len;
    let tags = kills + 4 * kill_n;
    let perks = tags + 16;
    let (pc, traits) = if f2 {
        // Perks of every party member (119 each), combat state, AI packets (45 ints each)
        // for party members; then the player's level etc., traits, automap flags and the
        // preferences, whose first values have small ranges.
        let prefs_ok = |t: usize| {
            let r = |i: usize, hi: i32| i32_be_at(d, t + 12 + 4 * i).is_some_and(|v| (0..=hi).contains(&v));
            r(0, 2) && r(1, 2) && r(2, 3) && r(3, 2) && r(4, 1)
        };
        let mut hits = vec![];
        for party in 1..=64usize {
            let combat_at = perks + 476 * party;
            if !(perks..combat_at).step_by(4).all(|q| i32_be_at(d, q).is_some_and(|v| (0..=20).contains(&v))) {
                break;
            }
            let Some(after) = combat(d, combat_at, true) else { continue };
            for ai in 0..=party {
                let pc = after + 180 * ai;
                if pc_ok(d, pc) && traits_ok(d, pc + 20) && prefs_ok(pc + 20) {
                    hits.push(pc);
                }
            }
        }
        hits.dedup();
        match hits.as_slice() {
            [pc] => (*pc, *pc + 20),
            [] => return Err(problem!(Missing, "couldn't find the level and experience").into()),
            _ => return Err("the level and experience could be in more than one place".into()),
        }
    } else {
        let combat_at = perks + 4 * 64;
        let mut found = None;
        for ai in [false, true] {
            let Some(pc) = combat(d, combat_at, ai) else { continue };
            if !pc_ok(d, pc) {
                continue;
            }
            let Some(t) = event_queue(d, pc + 20) else { continue };
            if traits_ok(d, t) {
                found = Some((pc, t));
                break;
            }
        }
        found.ok_or(problem!(Missing, "couldn't find the level and experience"))?
    };
    Ok(Layout { f2, globals, maps, player, items, ambiguous, proto, kills, tags, perks, pc, traits })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = layout(d)?;
    let f2 = l.f2;
    let mut b = Builder::new(d);
    b.big_endian = true;
    let game = if f2 { "Fallout 2" } else { "Fallout" };
    b.info(&["Save", "Game"], game);
    b.info(&["Save", "Character name"], text(d, 29, 32));
    b.info(&["Save", "Description"], text(d, 61, 30));
    b.info(&["Save", "Map"], text(d, 115, 16));
    let (day, month, year) = (i16_be_at(d, 91).unwrap_or(0), i16_be_at(d, 93).unwrap_or(0), i16_be_at(d, 95).unwrap_or(0));
    b.info(&["Save", "Saved on"], format!("{year:04}-{month:02}-{day:02}"));
    let (gm, gd, gy) = (i16_be_at(d, 101).unwrap_or(0), i16_be_at(d, 103).unwrap_or(0), i16_be_at(d, 105).unwrap_or(0));
    b.info(&["Save", "Game date"], format!("{gy:04}-{gm:02}-{gd:02}"));
    b.info(&["Save", "Maps visited"], l.maps.len() as u64);
    b.info(&["Save", "Global variables"], l.globals as u64);

    // Player object: hit points in its critter data.
    let crit = l.player + 84;
    // The last level is 21 in Fallout and 99 in Fallout 2. Saves changed by other tools can be past it.
    let level = i32_be_at(d, l.pc + 4).unwrap_or(1);
    b.ranged(&["Character", "Level"], l.pc + 4, Kind::I32, 1, level.max(if f2 { 99 } else { 21 }).into());
    b.ranged(&["Character", "Experience"], l.pc + 8, Kind::I32, 0, i32::MAX as i64);
    b.ranged(&["Character", "Skill points"], l.pc, Kind::I32, 0, open_to(1_000_000));
    b.ranged(&["Character", "Hit points"], crit + 32, Kind::I32, 1, 999);
    let stat = |i: usize| l.proto + 8 + 4 * i;
    let bonus = |i: usize| i32_be_at(d, l.proto + 148 + 4 * i).unwrap_or(0);
    // From 11: up to 10 it could be one of the attributes when the file is read again.
    b.ranged(&["Character", "Max hit points (base)"], stat(7), Kind::I32, 11, 999);
    b.info(&["Character", "Max hit points"], i64::from(i32_be_at(d, stat(7)).unwrap_or(0) + bonus(7)));
    b.ranged(&["Character", "Radiation"], crit + 36, Kind::I32, 0, OPEN);
    b.ranged(&["Character", "Poison"], crit + 40, Kind::I32, 0, OPEN);
    if i32_be_at(d, stat(33)).is_some_and(|a| (1..=200).contains(&a)) {
        b.ranged(&["Character", "Age"], stat(33), Kind::I32, 16, 120);
    } else {
        b.info(&["Character", "Age"], i64::from(i32_be_at(d, stat(33)).unwrap_or(0)));
    }
    b.info(&["Character", "Gender"], if i32_be_at(d, stat(34)) == Some(1) { "Female" } else { "Male" });

    for (i, name) in SPECIAL.iter().enumerate() {
        b.ranged(&["S.P.E.C.I.A.L.", name], stat(i), Kind::I32, 1, 10);
        b.info(&["S.P.E.C.I.A.L. bonus", name], i64::from(bonus(i)));
    }
    for (i, name) in SKILL_NAMES.iter().enumerate() {
        b.ranged(&["Skills", name], l.proto + 288 + 4 * i, Kind::I32, 0, 300);
    }
    // Tags, traits and perks are looked up by the game whenever it needs them, so they can be changed in place.
    let none = ("(none)".to_string(), u64::from(u32::MAX));
    let skill_opts: Vec<(String, u64)> = std::iter::once(none.clone()).chain(SKILL_NAMES.iter().enumerate().map(|(i, n)| (n.to_string(), i as u64))).collect();
    for i in 0..4 {
        b.pick(&["Tagged skill slots", &format!("Tag {}", i + 1)], l.tags + 4 * i, Kind::U32, &skill_opts);
    }
    let trait_names: &[&str] = if f2 { &TRAITS_F2 } else { &TRAITS_F1 };
    let trait_opts: Vec<(String, u64)> = std::iter::once(none).chain(trait_names.iter().enumerate().map(|(i, n)| (n.to_string(), i as u64))).collect();
    for i in 0..2 {
        b.pick(&["Trait slots", &format!("Trait {}", i + 1)], l.traits + 4 * i, Kind::U32, &trait_opts);
    }
    let perk_names: &[&str] = if f2 { &PERKS_F2 } else { &PERKS_F1 };
    for (i, name) in perk_names.iter().enumerate() {
        if i32_be_at(d, l.perks + 4 * i).is_some_and(|r| (0..=3).contains(&r)) {
            b.ranged(&["Perk ranks", name], l.perks + 4 * i, Kind::I32, 0, 3);
        }
    }
    let kill_names: &[&str] = if f2 { &KILLS_F2 } else { &KILLS_F1 };
    for (i, name) in kill_names.iter().enumerate() {
        b.ranged(&["Kills", name], l.kills + 4 * i, Kind::I32, 0, OPEN);
    }

    // Inventory: one entry per stack, items inside containers after their container.
    let mut caps: Option<String> = None;
    let width = l.items.len().to_string().len().max(2);
    for (n, it) in l.items.iter().enumerate() {
        let idx = it.pid & 0xFF_FFFF;
        let name = item_name(f2, it.pid).map(str::to_string).unwrap_or_else(|| format!("Item #{idx}"));
        let label = format!("{:0width$} {}{name}", n + 1, if it.depth > 0 { "\u{203A} " } else { "" });
        let qty = i32_be_at(d, it.qty_at).unwrap_or(0);
        if l.ambiguous {
            b.info(&["Inventory", &label, "Count"], i64::from(qty));
        } else {
            b.ranged(&["Inventory", &label, "Count"], it.qty_at, Kind::I32, 1, OPEN);
            if idx == CAPS_PID && it.depth == 0 && caps.is_none() {
                caps = Some(format!("/Inventory/{}/Count", crate::tree::esc(&label)));
            }
        }
        b.info(&["Inventory", &label, "Item number"], i64::from(idx));
        if it.extra == 8 {
            let ammo = i32_be_at(d, it.extra_at + 4).unwrap_or(-1);
            if l.ambiguous {
                b.info(&["Inventory", &label, "Loaded rounds"], i64::from(i32_be_at(d, it.extra_at).unwrap_or(0)));
            } else {
                b.ranged(&["Inventory", &label, "Loaded rounds"], it.extra_at, Kind::I32, 0, 999);
            }
            if ammo > 0 {
                let an = item_name(f2, ammo).map(str::to_string).unwrap_or_else(|| format!("Item #{}", ammo & 0xFF_FFFF));
                b.info(&["Inventory", &label, "Loaded with"], an);
            }
        }
    }
    if l.items.is_empty() {
        b.info(&["Inventory"], Value::Object(Default::default()));
    }
    let kind = if f2 { "Fallout 2 save" } else { "Fallout 1 save" };
    let mut doc = b.finish(kind, Checksum::None);
    doc.rule(std::sync::Arc::new(Traits));
    // Bottle caps: the caps stack, under a second name for the money tile (the same leaf,
    // so an edit to either shows in both).
    if let Some(p) = caps {
        if let (Some(&leaf), Some(v)) = (doc.editable.get(&p), doc.view.pointer(&p).cloned()) {
            doc.editable.insert("/Money/Bottle caps".into(), leaf);
            if let Some(o) = doc.view.as_object_mut() {
                o.insert("Money".into(), serde_json::json!({ "Bottle caps": v }));
            }
        }
    }
    let mut note = crate::i18n::trf(
        "{0} character from SAVE.DAT. Hit points, level, experience, skill points, S.P.E.C.I.A.L., skills, kills and inventory counts are changed in place.",
        &[&game],
    );
    if l.ambiguous {
        note.push(' ');
        note.push_str(crate::i18n::tr("The inventory could be read in more than one way, so its counts are shown but can't be changed."));
    }
    Ok(doc.with_note(note))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn put(d: &mut Vec<u8>, v: i32) {
        d.extend(v.to_be_bytes());
    }

    /// An inventory item object (18-int header, inventory header, flags, extra ints).
    fn item(d: &mut Vec<u8>, qty: i32, pid: i32, extra: &[i32]) {
        put(d, qty);
        for (i, v) in [7, -1, 0, 0, 0, 0, 0, 0, 0x0700_0000, 0, 0, pid, -1, 0, 0, 0, -1, -1].iter().enumerate() {
            let _ = i;
            put(d, *v);
        }
        for v in [0, 0, 0, 0] {
            put(d, v);
        }
        for &v in extra {
            put(d, v);
        }
    }

    /// A synthetic SAVE.DAT for Fallout (`f2` false) or Fallout 2.
    pub(crate) fn sample(f2: bool) -> Vec<u8> {
        let mut d = b"FALLOUT SAVE FILE".to_vec();
        d.resize(24, 0);
        d.extend(1i16.to_be_bytes());
        d.extend((if f2 { 2i16 } else { 1 }).to_be_bytes());
        d.push(b'R');
        let mut name = b"Tester".to_vec();
        name.resize(32, 0);
        d.extend(name);
        let mut desc = b"Synthetic".to_vec();
        desc.resize(30, 0);
        d.extend(desc);
        for v in [6i16, 11, 2024] {
            d.extend(v.to_be_bytes());
        }
        put(&mut d, 0);
        for v in [7i16, 25, 2241] {
            d.extend(v.to_be_bytes());
        }
        put(&mut d, 0);
        d.extend([0, 0, 0, 1]);
        let mut map = b"ARTEMPLE.SAV".to_vec();
        map.resize(16, 0);
        d.extend(map);
        d.resize(HEADER_LEN, 0);
        put(&mut d, 4); // player combat id
        let globals: Vec<i32> = (0..50).map(|i| i % 3).collect();
        let write_globals = |d: &mut Vec<u8>| {
            for &g in &globals {
                put(d, g);
            }
            if !f2 {
                d.push(0);
            }
        };
        write_globals(&mut d);
        put(&mut d, 2);
        d.extend(b"ARTEMPLE.SAV\0ARVILLAG.SAV\0");
        put(&mut d, 1234); // automap size
        write_globals(&mut d);
        // Player object.
        for v in [1, 20000, 0, 0, 0, 0, 0, 3, 0x0100_003E, 0x6000_0000u32 as i32, 0, 0x0100_0000, 1, 4, 0x10000, 0, -1, -1] {
            put(&mut d, v);
        }
        for v in [3, 3, 0] {
            put(&mut d, v);
        }
        for v in [0, 0, 0, 8, 0, 0, 1, -1, 33, 5, 0] {
            put(&mut d, v); // critter data: … hit points 33, radiation 5, poison 0
        }
        item(&mut d, 250, 41, &[0]); // caps (an ammo-like 4 extra bytes)
        item(&mut d, 1, 8, &[6, 38]); // a weapon with 6 rounds of small energy cells
        item(&mut d, 3, 40, &[]); // stimpaks
        put(&mut d, 20000); // centre tile
        // Critter data.
        put(&mut d, 0);
        put(&mut d, 0);
        let mut base = [0i32; 35];
        base[..7].copy_from_slice(&[6, 7, 5, 4, 8, 6, 5]);
        base[7] = 30;
        base[33] = 25;
        base[34] = 1;
        for v in base {
            put(&mut d, v);
        }
        let mut bonus = [0i32; 35];
        bonus[0] = 1;
        for v in bonus {
            put(&mut d, v);
        }
        for i in 0..SKILLS as i32 {
            put(&mut d, i % 4);
        }
        for v in [0, 0, 0] {
            put(&mut d, v);
        }
        if f2 {
            put(&mut d, 0);
        }
        for i in 0..if f2 { 19 } else { 15 } {
            put(&mut d, i);
        }
        for v in [0, 14, 6, -1] {
            put(&mut d, v);
        }
        let party = if f2 { 2 } else { 1 };
        let perks = if f2 { 119 } else { 64 };
        for p in 0..party {
            for i in 0..perks {
                put(&mut d, i32::from(p == 0 && (i == 3 || i == 26)));
            }
        }
        put(&mut d, 2); // not in combat
        if f2 {
            for i in 0..45 {
                put(&mut d, 1000 + i);
            }
        }
        for v in [7, 3, 3500, 0, 0] {
            put(&mut d, v); // skill points, level, experience
        }
        if !f2 {
            put(&mut d, 1); // one queued event
            for v in [100, 0, 1, 1, 2, 3, 4, 5, 6] {
                put(&mut d, v);
            }
        }
        for v in [15, 2] {
            put(&mut d, v); // traits
        }
        put(&mut d, 0);
        for v in [1, 1, 3, 2, 0, 1, 1, 0, 1] {
            put(&mut d, v);
        }
        d.extend([0u8; 64]);
        d
    }

    /// Fallout's 1.2 patch writes the version number Fallout 2 uses.
    #[test]
    fn fallout_with_its_last_patch_is_not_taken_for_fallout_2() {
        let mut d = sample(false);
        d[26..28].copy_from_slice(&2i16.to_be_bytes());
        for year in [2162i16, 2241] {
            d[105..107].copy_from_slice(&year.to_be_bytes());
            assert_eq!(parse(&d).unwrap().kind_name, "Fallout 1 save");
        }
    }

    #[test]
    fn reads_and_edits_both_games() {
        for f2 in [false, true] {
            let d = sample(f2);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
            assert_eq!(doc.kind_name, if f2 { "Fallout 2 save" } else { "Fallout 1 save" });
            assert_eq!(v(&doc, "/Character/Level"), Some(3.into()));
            assert_eq!(v(&doc, "/Character/Experience"), Some(3500.into()));
            assert_eq!(v(&doc, "/Character/Skill points"), Some(7.into()));
            assert_eq!(v(&doc, "/Character/Hit points"), Some(33.into()));
            assert_eq!(v(&doc, "/Character/Gender"), Some("Female".into()));
            assert_eq!(v(&doc, "/S.P.E.C.I.A.L./Intelligence"), Some(8.into()));
            assert_eq!(v(&doc, "/S.P.E.C.I.A.L. bonus/Strength"), Some(1.into()));
            assert_eq!(v(&doc, "/Skills/Steal"), Some(2.into()));
            assert_eq!(v(&doc, "/Tagged skill slots/Tag 1"), Some("Small Guns".into()));
            assert_eq!(v(&doc, "/Tagged skill slots/Tag 3"), Some("First Aid".into()));
            assert_eq!(v(&doc, "/Tagged skill slots/Tag 4"), Some("(none)".into()));
            assert_eq!(v(&doc, "/Trait slots/Trait 2"), Some("Small Frame".into()));
            assert_eq!(v(&doc, "/Perk ranks/Action Boy"), Some(1.into()));
            assert_eq!(v(&doc, "/Kills/Rats"), Some(7.into()));
            assert_eq!(v(&doc, "/Money/Bottle caps"), Some(250.into()));
            assert_eq!(v(&doc, "/Inventory/01 Bottle Caps/Count"), Some(250.into()));
            assert_eq!(v(&doc, "/Inventory/02 10mm Pistol/Loaded rounds"), Some(6.into()));
            assert_eq!(v(&doc, "/Inventory/02 10mm Pistol/Loaded with"), Some("Small Energy Cell".into()));
            assert_eq!(v(&doc, "/Inventory/03 Stimpak/Count"), Some(3.into()));
            let mut e = parse(&d).unwrap();
            e.set("/Trait slots/Trait 2", "Finesse".into()).unwrap();
            e.set("/Perk ranks/Awareness", 1.into()).unwrap();
            let again = parse(&e.to_bytes().unwrap()).unwrap();
            assert_eq!(v(&again, "/Trait slots/Trait 2"), Some("Finesse".into()));
            assert_eq!(v(&again, "/Perk ranks/Awareness"), Some(1.into()));
            assert_eq!(doc.to_bytes().unwrap(), d, "no edit, same bytes");
            doc.set("/Money/Bottle caps", 251.into()).unwrap();
            assert_eq!(v(&doc, "/Inventory/01 Bottle Caps/Count"), Some(251.into()));
            doc.set("/S.P.E.C.I.A.L./Luck", 10.into()).unwrap();
            assert!(doc.set("/S.P.E.C.I.A.L./Luck", 11.into()).is_err());
            assert_eq!(parse(&d).unwrap().set("/Character/Level", 22.into()).is_ok(), f2);
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let back = parse(&out).unwrap();
            assert_eq!(v(&back, "/Money/Bottle caps"), Some(251.into()));
            assert_eq!(v(&back, "/S.P.E.C.I.A.L./Luck"), Some(10.into()));
            assert_eq!(v(&back, "/Character/Experience"), Some(3500.into()));
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        }
    }

    /// Research aid: FALLOUT_SAVES = SAVE.DAT files separated by `|` (or a .txt file listing
    /// them). Each must read, write back unchanged, and take an edit (caps +1, Luck) that
    /// reads back with nothing else moved.
    #[test]
    #[ignore]
    fn real_saves() {
        let arg = std::env::var("FALLOUT_SAVES").unwrap();
        let list = if arg.ends_with(".txt") { std::fs::read_to_string(&arg).unwrap().replace('\n', "|") } else { arg };
        for path in list.split('|').map(str::trim).filter(|s| !s.is_empty()) {
            let d = std::fs::read(path).unwrap();
            let mut doc = match parse(&d) {
                Ok(doc) => doc,
                Err(e) => panic!("{path}: {e}"),
            };
            let l = layout(&d).unwrap();
            let get = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or(Value::Null);
            println!(
                "{path}\n  {} | lvl {} exp {} sp {} hp {} | SPECIAL {:?} | caps {} | items {} amb {} | traits {} | tags {}",
                get(&doc, "/Save/Character name"),
                get(&doc, "/Character/Level"),
                get(&doc, "/Character/Experience"),
                get(&doc, "/Character/Skill points"),
                get(&doc, "/Character/Hit points"),
                SPECIAL.iter().map(|s| get(&doc, &format!("/S.P.E.C.I.A.L./{s}"))).collect::<Vec<_>>(),
                get(&doc, "/Money/Bottle caps"),
                l.items.len(),
                l.ambiguous,
                get(&doc, "/Trait slots"),
                get(&doc, "/Tagged skill slots"),
            );
            assert_eq!(doc.to_bytes().unwrap(), d);
            let before = doc.view.clone();
            if let Some(c) = get(&doc, "/Money/Bottle caps").as_i64() {
                doc.set("/Money/Bottle caps", (c + 1).into()).unwrap();
            }
            let luck = get(&doc, "/S.P.E.C.I.A.L./Luck").as_i64().unwrap();
            doc.set("/S.P.E.C.I.A.L./Luck", (if luck == 10 { 9 } else { luck + 1 }).into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len());
            let back = parse(&out).unwrap();
            assert_eq!(back.view, doc.view, "{path}: edits read back, nothing else moved");
            assert_ne!(back.view, before);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(false), 30);
        crate::edit_fuzz::edits_hold("sample", &sample(true), 30);
    }
}
