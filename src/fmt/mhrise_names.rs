//! Monster Hunter Rise (and Sunbreak) skill and decoration names by the ids the save keeps.
//!
//! Skill ids: `snow.data.DataDef.PlEquipSkillId` (1 to 111 for the base game, 112 on for Sunbreak),
//! with each skill's highest level. Decoration ids: `snow.equip.DecorationsId` (1 to 108 base, 109 on
//! Sunbreak). Item carry limits and armour upgrade steps are in here too. Facts from the game's
//! own tables as mhrice.info lists them, checked against a second public data dump.

use std::collections::HashMap;
use std::sync::OnceLock;

/// An item the save can hold.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub id: u32,
    /// How many a hunter can carry in the pouch.
    pub carry: u8,
    /// Whether the screen offers it as a new item: consumables, ammo, coatings and crafting
    /// materials, not quest supplies, room decorations or trade-in goods.
    pub addable: bool,
}

pub fn items() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| read_items(crate::packed_text!("fmt/data/mhrise_items.tsv")))
}

/// Rows of `id, carry limit, 1 when it is offered as a new item`.
pub(super) fn read_items(tsv: &str) -> Vec<Item> {
    tsv.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some(Item { id: f.next()?.parse().ok()?, carry: f.next()?.parse().ok()?, addable: f.next()? == "1" })
        })
        .collect()
}

pub fn item(id: i64) -> Option<&'static Item> {
    let id = u32::try_from(id).ok()?;
    items().binary_search_by_key(&id, |i| i.id).ok().map(|i| &items()[i])
}

/// An armour piece: its name and which row of `ARMOR_LEVELS` its upgrades follow.
#[derive(Clone, Copy, Debug)]
pub struct Armor {
    pub table: u8,
    pub name: &'static str,
}

/// A piece of layered armour, for hunters or (ids from `BUDDY_LAYERED` on) for buddies.
#[derive(Clone, Copy, Debug)]
pub struct Layered {
    pub id: u32,
    /// 0 when it isn't made at the smithy (paid extras, event rewards), 2 when it takes Sunbreak.
    pub made: u8,
    pub name: &'static str,
}

/// `snow.data.DataDef.OtArmorId` of the first piece for a Palico's head.
pub const BUDDY_LAYERED: u32 = 0x2010_0000;

/// By id. Hunter ids are the piece's number, with its place (head, chest, arms, waist, legs) in the
/// bits from the 13th up.
pub fn layered() -> &'static [Layered] {
    static LAYERED: OnceLock<Vec<Layered>> = OnceLock::new();
    LAYERED.get_or_init(|| {
        crate::packed_text!("fmt/data/mhrise_layered.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some(Layered { id: c.next()?.parse().ok()?, made: c.next()?.parse().ok()?, name: c.next()? })
            })
            .collect()
    })
}

pub fn armor(id: i64) -> Option<Armor> {
    static ARMOR: OnceLock<HashMap<i64, Armor>> = OnceLock::new();
    ARMOR
        .get_or_init(|| {
            crate::packed_text!("fmt/data/mhrise_armor.tsv")
                .lines()
                .filter_map(|l| {
                    let mut f = l.split('\t');
                    Some((f.next()?.parse().ok()?, Armor { table: f.next()?.parse().ok()?, name: f.next()? }))
                })
                .collect()
        })
        .get(&id)
        .copied()
}

/// The upgrade points (`_BuildupPoint`) a piece of this table has at each level, level 1 first.
pub fn level_points(table: u8) -> Option<&'static [i64]> {
    static POINTS: OnceLock<HashMap<u8, Vec<i64>>> = OnceLock::new();
    let all = POINTS.get_or_init(|| {
        ARMOR_LEVELS
            .iter()
            .map(|(table, stages)| {
                let mut points = vec![0];
                for &(up_to, step) in *stages {
                    while points.len() < up_to {
                        points.push(points[points.len() - 1] + step);
                    }
                }
                (*table, points)
            })
            .collect()
    });
    all.get(&table).map(Vec::as_slice)
}

/// Per upgrade table: `(up to this level, points each level takes)`.
const ARMOR_LEVELS: &[(u8, &[(usize, i64)])] = &[
    (0, &[(3, 1), (6, 2), (11, 5), (16, 10), (28, 20), (34, 40)]),
    (1, &[(2, 2), (7, 5), (12, 10), (28, 20), (30, 40)]),
    (2, &[(4, 5), (9, 10), (22, 20), (27, 40)]),
    (3, &[(2, 5), (7, 10), (19, 20), (26, 40)]),
    (4, &[(4, 10), (12, 20), (23, 40)]),
    (5, &[(2, 10), (12, 20), (21, 40), (22, 80)]),
    (6, &[(1, 10)]),
    (7, &[(1, 10), (4, 20)]),
    (8, &[(11, 20), (18, 40), (20, 80)]),
    (9, &[(4, 20), (11, 40), (15, 80), (16, 200)]),
    (10, &[(4, 20), (11, 40), (15, 80), (16, 200)]),
    (11, &[(6, 40), (10, 80), (11, 200)]),
    (12, &[(6, 40), (10, 80), (11, 200)]),
    (13, &[(8, 80), (11, 200)]),
    (14, &[(6, 40), (8, 80), (9, 0), (10, 80), (11, 200)]),
    (15, &[(8, 80), (11, 200)]),
    (16, &[(8, 80), (9, 0), (10, 80), (11, 200)]),
    (17, &[(3, 80), (11, 200)]),
    (18, &[(3, 80), (11, 200)]),
    (19, &[(10, 200), (16, 400), (22, 800), (37, 1200)]),
    (20, &[(4, 200), (10, 400), (16, 800), (33, 1200)]),
    (21, &[(6, 400), (12, 800), (31, 1200)]),
    (25, &[(4, 400), (9, 800), (31, 1200)]),
    (26, &[(2, 400), (9, 800), (30, 1200)]),
    (29, &[(6, 800), (29, 1200)]),
    (32, &[(3, 10), (4, 20)]),
];

/// `(skill id, name, highest level)`.
pub const SKILLS: &[(u32, &str, u8)] = &[
    (1, "Attack Boost", 7),
    (2, "Agitator", 5),
    (3, "Peak Performance", 3),
    (4, "Resentment", 5),
    (5, "Resuscitate", 3),
    (6, "Critical Eye", 7),
    (7, "Critical Boost", 3),
    (8, "Weakness Exploit", 3),
    (9, "Latent Power", 5),
    (10, "Maximum Might", 3),
    (11, "Critical Element", 3),
    (12, "Master's Touch", 3),
    (13, "Fire Attack", 5),
    (14, "Water Attack", 5),
    (15, "Ice Attack", 5),
    (16, "Thunder Attack", 5),
    (17, "Dragon Attack", 5),
    (18, "Poison Attack", 3),
    (19, "Paralysis Attack", 3),
    (20, "Sleep Attack", 3),
    (21, "Blast Attack", 3),
    (22, "Handicraft", 5),
    (23, "Razor Sharp", 3),
    (24, "Spare Shot", 3),
    (25, "Protective Polish", 3),
    (26, "Mind's Eye", 3),
    (27, "Ballistics", 3),
    (28, "Bludgeoner", 3),
    (29, "Bow Charge Plus", 1),
    (30, "Focus", 3),
    (31, "Power Prolonger", 3),
    (32, "Marathon Runner", 3),
    (33, "Constitution", 5),
    (34, "Stamina Surge", 3),
    (35, "Guard", 5),
    (36, "Guard Up", 3),
    (37, "Offensive Guard", 3),
    (38, "Critical Draw", 3),
    (39, "Punishing Draw", 3),
    (40, "Quick Sheathe", 3),
    (41, "Slugger", 3),
    (42, "Stamina Thief", 3),
    (43, "Affinity Sliding", 1),
    (44, "Horn Maestro", 1),
    (45, "Artillery", 3),
    (46, "Load Shells", 2),
    (47, "Special Ammo Boost", 2),
    (48, "Normal/Rapid Up", 3),
    (49, "Pierce Up", 3),
    (50, "Spread Up", 3),
    (51, "Ammo Up", 3),
    (52, "Reload Speed", 3),
    (53, "Recoil Down", 3),
    (54, "Steadiness", 3),
    (55, "Rapid Fire Up", 3),
    (56, "Defense Boost", 7),
    (57, "Divine Blessing", 3),
    (58, "Recovery Up", 3),
    (59, "Recovery Speed", 3),
    (60, "Speed Eating", 3),
    (61, "Earplugs", 5),
    (62, "Windproof", 3),
    (63, "Tremor Resistance", 3),
    (64, "Bubbly Dance", 3),
    (65, "Evade Window", 5),
    (66, "Evade Extender", 3),
    (67, "Fire Resistance", 3),
    (68, "Water Resistance", 3),
    (69, "Ice Resistance", 3),
    (70, "Thunder Resistance", 3),
    (71, "Dragon Resistance", 3),
    (72, "Blight Resistance", 3),
    (73, "Poison Resistance", 3),
    (74, "Paralysis Resistance", 3),
    (75, "Sleep Resistance", 3),
    (76, "Stun Resistance", 3),
    (77, "Muck Resistance", 2),
    (78, "Blast Resistance", 3),
    (79, "Botanist", 4),
    (80, "Geologist", 3),
    (81, "Partbreaker", 3),
    (82, "Capture Master", 1),
    (83, "Carving Master", 1),
    (84, "Good Luck", 3),
    (85, "Speed Sharpening", 3),
    (86, "Bombardier", 3),
    (87, "Mushroomancer", 3),
    (88, "Item Prolonger", 3),
    (89, "Wide-Range", 5),
    (90, "Free Meal", 3),
    (91, "Heroics", 5),
    (92, "Fortify", 1),
    (93, "Flinch Free", 3),
    (94, "Jump Master", 1),
    (95, "Carving Pro", 1),
    (96, "Hunger Resistance", 3),
    (97, "Leap of Faith", 1),
    (98, "Diversion", 1),
    (99, "Master Mounter", 1),
    (100, "Chameleos Blessing", 4),
    (101, "Kushala Blessing", 4),
    (102, "Teostra Blessing", 4),
    (103, "Dragonheart", 5),
    (104, "Wirebug Whisperer", 3),
    (105, "Wall Runner", 3),
    (106, "Counterstrike", 3),
    (107, "Rapid Morph", 3),
    (108, "Hellfire Cloak", 4),
    (109, "Wind Alignment", 5),
    (110, "Thunder Alignment", 5),
    (111, "Stormsoul", 5),
    (112, "Blood Rite", 3),
    (113, "Dereliction", 3),
    (114, "Furious", 3),
    (115, "Mail of Hellfire", 3),
    (116, "Coalescence", 3),
    (117, "Bloodlust", 3),
    (118, "Defiance", 5),
    (119, "Sneak Attack", 3),
    (120, "Adrenaline Rush", 3),
    (121, "Embolden", 3),
    (122, "Redirection", 2),
    (123, "Spiribird's Call", 1),
    (124, "Charge Master", 3),
    (125, "Foray", 3),
    (126, "Tune-Up", 2),
    (127, "Grinder (S)", 3),
    (128, "Bladescale Hone", 3),
    (129, "Wall Runner (Boost)", 1),
    (130, "Element Exploit", 3),
    (131, "Burst", 3),
    (132, "Guts", 3),
    (133, "Quick Breath", 1),
    (134, "Status Trigger", 3),
    (135, "Intrepid Heart", 2),
    (136, "Buildup Boost", 3),
    (137, "Berserk", 2),
    (138, "Wind Mantle", 3),
    (139, "Powder Mantle", 3),
    (140, "Frostcraft", 3),
    (141, "Dragon Conversion", 3),
    (142, "Heaven-Sent", 3),
    (143, "Frenzied Bloodlust", 3),
    (144, "Blood Awakening", 3),
    (145, "Strife", 3),
    (146, "Shock Absorber", 1),
    (147, "Inspiration", 1),
];

/// `(decoration id, name)`.
pub const DECORATIONS: &[(u32, &str)] = &[
    (1, "Attack Jewel 2"),
    (2, "Challenger Jewel 2"),
    (3, "Flawless Jewel 2"),
    (4, "Furor Jewel 2"),
    (5, "Crisis Jewel 2"),
    (6, "Expert Jewel 2"),
    (7, "Critical Jewel 2"),
    (8, "Tenderizer Jewel 2"),
    (9, "Throttle Jewel 2"),
    (10, "Mighty Jewel 2"),
    (11, "Crit Element Jewel 2"),
    (12, "Mastery Jewel 2"),
    (13, "Blaze Jewel 1"),
    (14, "Stream Jewel 1"),
    (15, "Frost Jewel 1"),
    (16, "Bolt Jewel 1"),
    (17, "Dragon Jewel 1"),
    (18, "Venom Jewel 1"),
    (19, "Paralyzer Jewel 2"),
    (20, "Sleep Jewel 2"),
    (21, "Blast Jewel 2"),
    (22, "Handicraft Jewel 3"),
    (23, "Razor Jewel 2"),
    (24, "Thrift Jewel 2"),
    (25, "Sharp Jewel 2"),
    (26, "Mind's Eye Jewel 2"),
    (27, "Precise Jewel 2"),
    (28, "Blunt Jewel 2"),
    (30, "Charger Jewel 2"),
    (31, "Enhancer Jewel 2"),
    (32, "Sprinter Jewel 2"),
    (33, "Physique Jewel 2"),
    (34, "Refresh Jewel 2"),
    (35, "Ironwall Jewel 2"),
    (36, "Shield Jewel 2"),
    (37, "Guardian Jewel 3"),
    (38, "Draw Jewel 3"),
    (39, "Gambit Jewel 2"),
    (40, "Sheath Jewel 2"),
    (41, "KO Jewel 2"),
    (42, "Drain Jewel 1"),
    (43, "Slider Jewel 1"),
    (44, "Sonorous Jewel 1"),
    (45, "Artillery Jewel 2"),
    (46, "Magazine Jewel 2"),
    (47, "Trueshot Jewel 2"),
    (48, "Forceshot Jewel 3"),
    (49, "Pierce Jewel 3"),
    (50, "Spread Jewel 3"),
    (51, "Capacity Jewel 3"),
    (52, "Quickload Jewel 1"),
    (53, "Absorber Jewel 1"),
    (54, "Sniper Jewel 1"),
    (55, "Salvo Jewel 3"),
    (56, "Defense Jewel 1"),
    (57, "Protection Jewel 2"),
    (58, "Medicine Jewel 2"),
    (59, "Recovery Jewel 1"),
    (60, "Gobbler Jewel 2"),
    (61, "Earplug Jewel 3"),
    (62, "Wind Res Jewel 1"),
    (63, "Footing Jewel 2"),
    (64, "Bubble Jewel 2"),
    (65, "Evasion Jewel 2"),
    (66, "Jumping Jewel 2"),
    (67, "Fire Res Jewel 1"),
    (68, "Water Res Jewel 1"),
    (69, "Ice Res Jewel 1"),
    (70, "Thunder Res Jewel 1"),
    (71, "Dragon Res Jewel 1"),
    (72, "Resistor Jewel 2"),
    (73, "Antidote Jewel 1"),
    (74, "Antipara Jewel 1"),
    (75, "Pep Jewel 1"),
    (76, "Steadfast Jewel 1"),
    (77, "Muck Jewel 1"),
    (78, "Antiblast Jewel 1"),
    (79, "Botany Jewel 1"),
    (80, "Geology Jewel 1"),
    (81, "Destroyer Jewel 2"),
    (82, "Capture Jewel 3"),
    (84, "Fate Jewel 3"),
    (85, "Grinder Jewel 1"),
    (86, "Bomber Jewel 1"),
    (87, "Fungiform Jewel 3"),
    (88, "Enduring Jewel 2"),
    (89, "Friendship Jewel 2"),
    (90, "Satiated Jewel 1"),
    (91, "Potential Jewel 2"),
    (92, "Fortitude Jewel 2"),
    (93, "Brace Jewel 1"),
    (94, "Leap Jewel 3"),
    (95, "Carver Jewel 1"),
    (96, "Hungerless Jewel 1"),
    (97, "Dive Jewel 1"),
    (98, "Diversion Jewel 1"),
    (99, "Rodeo Jewel 2"),
    (104, "Wirebug Jewel 2"),
    (105, "Wall Run Jewel 2"),
    (106, "Counter Jewel 2"),
    (107, "Quickswitch Jewel 2"),
    (108, "Hellfire Jewel 3"),
    (110, "Hard Fire Res Jewel 4"),
    (111, "Hard Water Res Jewel 4"),
    (112, "Hard Ice Res Jewel 4"),
    (113, "Hard Thunder Res Jewel 4"),
    (114, "Hard Dragon Res Jewel 4"),
    (115, "Hard Antidote Jewel 4"),
    (116, "Hard Antipara Jewel 4"),
    (117, "Hard Pep Jewel 4"),
    (118, "Hard Antiblast Jewel 4"),
    (119, "Hard Botany Jewel 4"),
    (120, "Hard Geology Jewel 4"),
    (121, "Hard Satiated Jewel 4"),
    (122, "Hard Drain Jewel 4"),
    (123, "Hard Enduring Jewel 4"),
    (124, "Hard Hungerless Jewel 4"),
    (125, "Blaze Jewel+ 2"),
    (126, "Hard Blaze Jewel 3"),
    (127, "Hard Blaze Jewel+ 4"),
    (128, "Stream Jewel+ 2"),
    (129, "Hard Stream Jewel 3"),
    (130, "Hard Stream Jewel+ 4"),
    (131, "Frost Jewel+ 2"),
    (132, "Hard Frost Jewel 3"),
    (133, "Hard Frost Jewel+ 4"),
    (134, "Bolt Jewel+ 2"),
    (135, "Hard Bolt Jewel 3"),
    (136, "Hard Bolt Jewel+ 4"),
    (137, "Dragon Jewel+ 2"),
    (138, "Hard Dragon Jewel 3"),
    (139, "Hard Dragon Jewel+ 4"),
    (140, "Defense Jewel+ 2"),
    (141, "Hard Defense Jewel 3"),
    (142, "Hard Defense Jewel++ 4"),
    (143, "Hard Bomber Jewel 4"),
    (144, "Hard Grinder Jewel 4"),
    (145, "Medicine Jewel+ 4"),
    (146, "Physique Jewel+ 4"),
    (147, "Wirebug Jewel+ 4"),
    (148, "Hard Wall Run Jewel 4"),
    (149, "Hard Venom Jewel 4"),
    (150, "Hard Recovery Jewel 4"),
    (151, "Protection Jewel+ 4"),
    (152, "Gobbler Jewel+ 4"),
    (153, "Resistor Jewel+ 4"),
    (154, "Destroyer Jewel+ 4"),
    (155, "Hard Friendship Jewel 3"),
    (156, "Hard Friendship Jewel+ 4"),
    (157, "Evasion Jewel+ 4"),
    (158, "Sheath Jewel+ 4"),
    (159, "Hard Sniper Jewel 4"),
    (160, "Gambit Jewel+ 4"),
    (161, "Hard Brace Jewel 4"),
    (162, "Bubble Jewel+ 4"),
    (163, "KO Jewel+ 4"),
    (164, "Jumping Jewel+ 4"),
    (165, "Hard Wind Res Jewel 4"),
    (166, "Counter Jewel+ 4"),
    (167, "Attack Jewel+ 4"),
    (168, "Expert Jewel+ 4"),
    (169, "Refresh Jewel+ 4"),
    (170, "Ironwall Jewel+ 3"),
    (171, "Shield Jewel+ 4"),
    (172, "Precise Jewel+ 4"),
    (173, "Mighty Jewel+ 4"),
    (174, "Crit Element Jewel+ 4"),
    (175, "Charger Jewel+ 4"),
    (176, "Sprinter Jewel+ 4"),
    (177, "Guardian Jewel+ 4"),
    (178, "Capacity Jewel+ 4"),
    (179, "Draw Jewel+ 4"),
    (180, "Fungiform Jewel+ 4"),
    (181, "Hard Steadfast Jewel 4"),
    (182, "Potential Jewel+ 4"),
    (183, "Razor Jewel+ 4"),
    (184, "Thrift Jewel+ 4"),
    (185, "Mind's Eye Jewel+ 4"),
    (186, "Quickswitch Jewel+ 4"),
    (187, "Artillery Jewel+ 4"),
    (188, "Earplug Jewel+ 4"),
    (189, "Enhancer Jewel+ 4"),
    (190, "Trueshot Jewel+ 4"),
    (191, "Magazine Jewel+ 4"),
    (192, "Footing Jewel+ 4"),
    (193, "Blast Jewel+ 4"),
    (194, "Spread Jewel+ 4"),
    (195, "Challenger Jewel+ 4"),
    (196, "Furor Jewel+ 4"),
    (197, "Crisis Jewel+ 4"),
    (198, "Throttle Jewel+ 4"),
    (199, "Paralyzer Jewel+ 4"),
    (200, "Sleep Jewel+ 4"),
    (201, "Sharp Jewel+ 4"),
    (202, "Forceshot Jewel+ 4"),
    (203, "Pierce Jewel+ 4"),
    (205, "Hellfire Jewel+ 4"),
    (206, "Handicraft Jewel+ 4"),
    (207, "Fate Jewel+ 4"),
    (208, "Mastery Jewel+ 4"),
    (209, "Flawless Jewel+ 4"),
    (210, "Foil Jewel 3"),
    (211, "Polisher Pro Jewel 3"),
    (212, "Spiribird's Call Jewel 1"),
    (213, "Charge Jewel 2"),
    (214, "Phoenix Jewel 2"),
    (215, "Bladescale Jewel 2"),
    (216, "Flywall Jewel 1"),
    (217, "Chain Jewel 2"),
    (218, "Redirection Jewel 3"),
    (219, "Foray Jewel 2"),
    (221, "Breath Jewel 3"),
    (223, "Mighty Bow Jewel 4"),
    (224, "Sniper Jewel+ 4"),
    (225, "Cornerstone Jewel 1"),
    (226, "Element Exploit Jewel 2"),
    (227, "Counterattack Jewel 2"),
    (228, "Backstab Jewel 2"),
    (230, "Trigger Jewel 3"),
    (231, "Embolden Jewel 2"),
    (232, "Intrepid Jewel 1"),
    (238, "Phoenix Jewel+ 4"),
    (239, "Haze Jewel 1"),
    (240, "Charge Jewel+ 4"),
    (241, "Foil Jewel+ 4"),
    (242, "Bloodening Jewel 3"),
    (243, "Polisher Pro Jewel+ 4"),
    (244, "Ironshell Jewel 1"),
    (245, "Flamescale Jewel 1"),
    (246, "Redirection Jewel+ 4"),
    (247, "Dragon Spirit Jewel 4"),
    (248, "Element Exploit Jewel+ 4"),
    (249, "Hard Cornerstone Jewel 4"),
    (250, "Counterattack Jewel+ 4"),
    (251, "Backstab Jewel+ 4"),
    (252, "Foray Jewel+ 4"),
    (253, "Chain Jewel+ 4"),
    (254, "Bloodlust Jewel 4"),
    (255, "Embolden Jewel+ 4"),
    (256, "Intrepid Jewel+ 3"),
    (257, "Trigger Jewel+ 4"),
    (258, "Bloodening Jewel+ 4"),
    (259, "Shockproof Jewel 1"),
    (260, "Inspiration Jewel 1"),
    (261, "Bladescale Jewel+ 4"),
];
