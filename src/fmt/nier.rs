//! NieR:Automata slot saves (`SlotData_N.dat`, 235,980 bytes, no checksum).
//!
//! Fixed places: play time (seconds) at 0x24, chapter at 0x2C, the name (UTF-16) at 0x34,
//! the world state as text from 0x7C (`version v0.0.2 …`), money at 0x3056C, the
//! inventory at 0x30570 (256 slots of item id, status 0x70000 when used, count; a second
//! 256 for the items left on your body after a death follow at 0x31170), the 39 weapons
//! at 0x31D70 (id, level 1–4, three counters) and experience at 0x3871C.
//!
//! The 300 plug-in chips from 0x324BC take 48 bytes each: a code and an id that both count up
//! with the level, the kind, the level, the storage cost, then where the chip starts on the
//! storage bar of chip sets A, B and C (-1 when it isn't in the set). The chips of a set lie
//! end to end.
//!
//! Layout, item and weapon names and the experience table from NieR.Automata.Editor
//! (Alexandre Quoniou, MIT), matching the offsets in atilion's save editor (MIT) and
//! Aemony's level editor (MIT); checked on a public real save. The chip records and names are
//! from nier-automata-save-editor (x07x08, Unlicense).

use crate::i18n::tx;
use crate::tree::{esc, int_in, insert_unique, Backend, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "NieR:Automata save";
pub const SIZE: usize = 0x399CC;
const WORLD: usize = 0x7C;
const MONEY: usize = 0x3056C;
const ITEMS: usize = 0x30570;
const WEAPONS: usize = 0x31D70;
const XP: usize = 0x3871C;
const CHIPS: usize = 0x324BC;
const CHIP: usize = 48;
pub const CHIP_SLOTS: usize = 300;
const USED: u32 = 0x0007_0000;

/// Experience needed for levels 1 to 99.
pub const LEVEL_XP: [i64; 99] = [
    0, 48, 139, 294, 525, 843, 1259, 1782, 2421, 3184, 4080, 5116, 6300, 7638, 9139, 10809, 12654, 14682, 16898, 19309, 21920, 24739, 27770, 31019,
    34493, 38196, 42134, 46312, 50736, 55412, 60343, 65536, 70994, 76724, 82730, 89017, 95590, 102453, 109611, 117070, 124832, 132904, 141288,
    149991, 159016, 168368, 178051, 188068, 198426, 209127, 220177, 231578, 243336, 255454, 267937, 280788, 294011, 307611, 321591, 335956,
    350709, 365854, 381395, 397336, 413680, 430431, 447594, 465171, 483167, 501585, 520429, 539702, 559408, 579552, 600135, 621162, 642637,
    664562, 686942, 709780, 733079, 756843, 781075, 805779, 830958, 856615, 882754, 909379, 936491, 964096, 992196, 1020794, 1049894, 1079499,
    1109612, 1140237, 1171376, 1203033, 1235211,
];

/// The level a total of experience gives.
pub fn level_for(xp: i64) -> usize {
    LEVEL_XP.iter().filter(|&&n| n <= xp).count().max(1)
}

/// Item ids and names.
pub const ITEM_NAMES: &[(u32, &str)] = &[
    (0, "Small Recovery"), (1, "Medium Recovery"), (2, "Large Recovery"), (3, "Full Recovery"), (50, "Volt-Proof Salve"), (60, "Visual Cure"),
    (70, "Aural Cure"), (75, "Cure Manipulation"), (80, "Cure All Status"), (90, "Cure All + Heal All"), (100, "Melee Attack Up (S)"),
    (102, "Melee Attack Up (L)"), (110, "Ranged Attack Up (S)"), (112, "Ranged Attack Up (L)"), (120, "Melee Defense Up (S)"),
    (122, "Melee Defense Up (L)"), (130, "Ranged Defense Up (S)"), (132, "Ranged Defense Up (L)"), (140, "Skill Salve (S)"),
    (142, "Skill Salve (L)"), (150, "Impact Bracer (S)"), (152, "Impact Bracer (L)"), (160, "Speed Salve (S)"), (162, "Speed Salve (L)"),
    (170, "Popola's Booze"), (300, "Animal Bait"), (330, "Small G Luck+"), (332, "Large G Luck+"), (400, "E-Drug"), (410, "Forbidden Fruit"),
    (510, "Beast Hide"), (515, "Boar Meat"), (516, "Moose Meat"), (517, "W. Boar Meat"), (518, "W. Moose Meat"), (520, "Stripped Screw"),
    (521, "Pristine Screw"), (525, "Small Gear"), (526, "Large Gear"), (530, "Rusted Clump"), (531, "Meteorite Shard"), (535, "Titanium Alloy"),
    (536, "Memory Alloy"), (540, "Broken Key"), (545, "Broken Battery"), (546, "Large Battery"), (550, "Severed Cable"), (551, "Pristine Cable"),
    (555, "New Bolt"), (560, "Clean Nut"), (570, "Machine Arm"), (571, "Machine Leg"), (572, "Machine Torso"), (573, "Machine Head"),
    (580, "Simple Gadget"), (581, "Elaborate Gadget"), (582, "Complex Gadget"), (583, "Powerup Part S"), (584, "Powerup Part M"),
    (585, "Powerup Part L"), (600, "Copper Ore"), (601, "Iron Ore"), (602, "Silver Ore"), (603, "Gold Ore"), (610, "Dented Plate"),
    (621, "Plant Seed"), (622, "Tree Sap"), (623, "Pure Water"), (624, "Tree Seed"), (625, "Desert Rose"), (626, "Mushroom"), (627, "Torn Book"),
    (628, "Machine Oil"), (629, "Tanning Agent"), (630, "Filler Metal"), (631, "Dye"), (632, "Pyrite"), (633, "Amber"), (634, "Natural Rubber"),
    (635, "Rusty Bolt"), (636, "Crushed Nut"), (637, "Giant Egg"), (638, "Eagle Eggs"), (639, "Black Pearl"), (640, "Shattered Earring"),
    (641, "Drab Bracelet"), (642, "Sturdy Socket"), (643, "Warped Wire"), (644, "Stretched Coil"), (645, "Dented Socket"), (646, "Broken Circuit"),
    (680, "Crystal"), (681, "Lovely Choker"), (682, "Ancient Mask"), (683, "Precious Earrings"), (684, "Tech Manual"), (685, "Thick Dictionary"),
    (686, "Pearl"), (687, "Moldavite"), (688, "Meteorite"), (690, "Machine Core"), (691, "Pascal's Core"), (692, "Children's Cores"),
    (693, "Pascal's Book"), (700, "Letter for Sartre"), (701, "Beautiful Glass"), (702, "Machine Fossil"), (703, "Sartre's Letter"),
    (715, "Memory Chip"), (716, "Man's Journal"), (720, "Data Chip A"), (721, "Data Chip B"), (722, "Data Chip C"), (723, "Data Chip D"),
    (724, "Data Chip E"), (740, "Rusty Dog Tag"), (741, "Dirty Dog Tag"), (742, "Damaged Dog Tag"), (743, "Bloody Dog Tag"),
    (750, "Rusty Music Box"), (760, "Desert Photo"), (761, "Amusement Park Photo"), (762, "Forest Photo"), (775, "Package"), (780, "Broken Toy"),
    (781, "Accounting Book"), (782, "Small Shoe"), (790, "Tri-color Cable"), (791, "Four-color Cable"), (792, "Five-color Cable"),
    (793, "Toothbrush"), (794, "Cosmetics"), (795, "Dietary Goods"), (796, "Writing Implement"), (797, "Medical Journal"),
    (820, "Forest Access Key"), (821, "Ocean Access Key"), (822, "Park Access Key"), (832, "Machine Part"), (833, "Stamp"), (834, "Stamp Card"),
    (835, "Aged Stick"), (836, "Commandment Slab"), (837, "Filthy Mask"), (838, "Statue of a Girl"), (839, "Toy Material"), (840, "Storage Element"),
    (841, "Plug-in Chip"), (842, "Rigid Tree Bark"), (843, "Membership Card"), (844, "Dirty Bag"), (845, "Elevator Key"), (850, "Book"),
    (851, "Fuel Filter"), (852, "Viscous Oil"), (870, "Valve: Head"), (871, "Camouflage Goggles"), (872, "A2 Wig"), (873, "Pink Ribbon"),
    (874, "Blue Ribbon"), (875, "Proof of Oath"), (876, "Masamune Mask"), (877, "Matsuda Mask"), (878, "Sato Mask"), (880, "White Hair"),
    (881, "Black Hair"), (882, "Brown Hair"), (883, "Red Hair"), (884, "Blue Hair"), (885, "Green Hair"), (886, "Purple Hair"),
    (887, "Ash Grey Hair"), (888, "Golden Hair"), (889, "Pastel Pink Hair"), (890, "Light Blue Hair"), (891, "Lime Green Hair"),
    (892, "Light Purple Hair"), (893, "Neon White Hair"), (894, "Neon Yellow Hair"), (895, "Neon Pink Hair"), (896, "Neon Blue Hair"),
    (897, "Neon Green Hair"), (898, "Neon Purple Hair"), (920, "Sachet"), (921, "Quality Sachet"), (922, "Choice Sachet"), (930, "Sound Data 1"),
    (931, "Sound Data 2"), (932, "Sound Data 3"), (933, "Sound Data 4"), (934, "Sound Data 5"), (935, "Record: 3C3C1D119440927"),
    (936, "Record: CEO"), (950, "Play System Pod"), (951, "Grimoire Weiss"), (952, "Cardboard Pod"), (953, "Blue Stripes Pod"),
    (954, "Retro Red Pod"), (955, "Retro White Pod"), (956, "Retro Black Pod"), (957, "Retro Grey Pod"), (958, "Retro Purple Pod"),
    (959, "amazarashi Head"), (960, "Emil Bullets"), (961, "CEO Bullets"), (980, "Dress Module"), (981, "Heavy Armor A"), (982, "Heavy Armor B"),
    (983, "Revealing Outfit"), (984, "Young Man's Outfit"), (985, "Destroyer Outfit"), (990, "Machine Mask"), (991, "Emil's Head"),
    (992, "Lunar Tear"), (993, "Emil Mask"), (994, "Sand Mask"), (995, "Adam's Glasses"), (996, "Alien Mask"), (997, "Valve: Left Eye"),
    (998, "Valve: Right Eye"), (999, "Valve: Both Eyes"),
];

/// The items in the game's Materials list (upgrade and selling materials), less Viscous
/// Oil (a quest item kept there) and the Children's Cores (a story item).
pub const MATERIALS: [u32; 69] = [
    510, 515, 516, 517, 518, 520, 521, 525, 526, 530, 531, 535, 536, 540, 545, 546, 550, 551, 555, 560, 570, 571, 572, 573, 580, 581, 582, 583, 584,
    585, 600, 601, 602, 603, 610, 621, 622, 623, 624, 625, 626, 627, 628, 629, 630, 631, 632, 633, 634, 635, 636, 637, 638, 639, 640, 641, 642, 643,
    644, 645, 646, 680, 681, 683, 684, 685, 686, 687, 688,
];

/// Weapon ids and names, in the order of the save's weapon list.
pub const WEAPON_NAMES: [(u32, &str); 39] = [
    (0x3EB, "Faith"), (0x3F5, "Iron Pipe"), (0x3FC, "Beastbane"), (0x410, "Phoenix Dagger"), (0x406, "Ancient Overlord"), (0x41A, "Type-40 Sword"),
    (0x424, "Type-3 Sword"), (0x42E, "Virtuous Contract"), (0x42F, "Cruel Oath"), (0x438, "YoRHa-issue Blade"), (0x442, "Machine Sword"),
    (0x4B3, "Iron Will"), (0x4BD, "Fang of the Twins"), (0x4C4, "Beastlord"), (0x4CE, "Phoenix Sword"), (0x4D8, "Type-40 Blade"),
    (0x4E2, "Type-3 Blade"), (0x4EC, "Virtuous Treaty"), (0x4ED, "Cruel Blood Oath"), (0x4F6, "Machine Axe"), (0x578, "Phoenix Lance"),
    (0x58C, "Beastcurse"), (0x596, "Dragoon Lance"), (0x5A0, "Spear of the Usurper"), (0x5AA, "Type-40 Lance"), (0x5B4, "Type-3 Lance"),
    (0x5BE, "Virtuous Dignity"), (0x5BF, "Cruel Arrogance"), (0x5C8, "Machine Spear"), (0x668, "Angel's Folly"), (0x65E, "Demon's Cry"),
    (0x64A, "Type-40 Fists"), (0x640, "Type-3 Fists"), (0x654, "Virtuous Grief"), (0x655, "Cruel Lament"), (0x672, "Machine Heads"),
    (0x753, "Engine Blade"), (0x754, "Cypress Stick"), (0x755, "Emil Heads"),
];

/// Plug-in chips: kind, name, code and id at level 0, and whether the chip has levels.
const CHIP_KINDS: [(i32, &str, i32, i32, bool); 55] = [
    (1, "Weapon Attack Up", 0, 3001, true), (2, "Down-Attack Up", 9, 3010, true), (3, "Critical Up", 18, 3019, true),
    (4, "Ranged Attack Up", 27, 3028, true), (5, "Fast Cooldown", 163, 3037, true), (6, "Melee Defense Up", 73, 3046, true),
    (7, "Ranged Defense Up", 82, 3055, true), (8, "Anti Chain Damage", 91, 3064, true), (9, "Max HP Up", 109, 3073, true),
    (10, "Offensive Heal", 118, 3082, true), (11, "Deadly Heal", 127, 3091, true), (12, "Auto-Heal", 136, 3100, true),
    (13, "Evade Range Up", 172, 3109, true), (14, "Moving Speed Up", 181, 3118, true), (15, "Drop Rate Up", 190, 3127, true),
    (16, "EXP Gain Up", 199, 3136, true), (17, "Shock Wave", 36, 3145, true), (18, "Last Stand", 45, 3154, true),
    (19, "Damage Absorb", 145, 3163, true), (20, "Vengeance", 208, 3172, true), (21, "Reset", 154, 3181, true),
    (22, "Overclock", 217, 3190, true), (23, "Resilience", 100, 3199, true), (24, "Counter", 54, 3217, true),
    (25, "Taunt Up", 226, 3226, true), (26, "Charge Attack", 63, 3235, true), (27, "Auto-use Item", 235, 3244, true),
    (29, "Hijack Boost", 253, 3262, true), (30, "Stun", 262, 3289, true), (31, "Combust", 271, 3298, true),
    (34, "Heal Drops Up", 280, 3325, true), (35, "Item Scan", 245, 3208, false), (38, "Death Rattle", 289, 3334, false),
    (39, "HUD: HP Gauge", 291, 3335, false), (40, "HUD: Sound Waves", 301, 3336, false), (41, "HUD: Enemy Data", 294, 3337, false),
    (42, "OS Chip", 290, 3338, false), (44, "Evasive System", 246, 3339, false), (45, "Continuous Combo", 72, 3340, false),
    (46, "Bullet Detonation", 247, 3341, false), (47, "Auto-collect Items", 244, 3342, false),
    (48, "HUD: Skill Gauge", 293, 3343, false), (49, "HUD: Text Log", 297, 3344, false), (50, "HUD: Mini-map", 295, 3345, false),
    (51, "HUD: EXP Gauge", 292, 3346, false), (52, "HUD: Save Points", 298, 3347, false),
    (53, "HUD: Damage Values", 300, 3348, false), (54, "HUD: Objectives", 296, 3349, false), (55, "HUD: Control", 302, 3350, false),
    (58, "HUD: Fishing Spots", 299, 3353, false), (59, "Auto-Attack", 248, 3354, false), (60, "Auto-Fire", 249, 3355, false),
    (61, "Auto-Evade", 250, 3356, false), (62, "Auto-Program", 251, 3357, false), (63, "Auto-Weapon Switch", 252, 3358, false),
];

/// The lowest storage cost a chip of each level can have.
pub const LOWEST_COST: [i64; 9] = [4, 5, 6, 7, 9, 11, 14, 17, 21];
/// Chip sets A, B and C.
pub const SETS: [&str; 3] = ["Set A", "Set B", "Set C"];
pub const NO_CHIP: &str = "None";

pub fn item_name(id: u32) -> String {
    ITEM_NAMES.iter().find(|(i, _)| *i == id).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("Item {id}"))
}

/// Things that are safe to add or use up: the consumables shops sell and the upgrade materials.
fn plain(id: u32) -> bool {
    id <= 410 || MATERIALS.contains(&id)
}

/// Weapons that are found or bought, not handed out by the story.
fn found(id: u32) -> bool {
    !matches!(id, 0x42E | 0x42F | 0x438 | 0x4EC | 0x4ED | 0x5BE | 0x5BF | 0x654 | 0x655)
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn i32_at(d: &[u8], at: usize) -> i32 {
    u32_at(d, at) as i32
}

fn put(d: &mut [u8], at: usize, v: i64) {
    d[at..at + 4].copy_from_slice(&(v as i32).to_le_bytes());
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[WORLD..].starts_with(b"version v")
}

#[derive(Clone, Copy, Debug)]
enum Leaf {
    /// A plain number at an offset.
    Num(usize, i64, i64),
    /// The count of the item in a slot; 0 empties it where the item can be used up.
    Item(usize, bool),
    /// The count of an item not carried yet.
    NewItem(u32),
    /// The level of a weapon not owned yet, by its place in the list.
    NewWeapon(usize),
    ChipKind(usize),
    ChipLevel(usize),
    ChipCost(usize),
}

#[derive(Clone, Debug)]
struct Slot {
    data: Arc<Vec<u8>>,
    leaves: Arc<Vec<Leaf>>,
}

/// A chip record: kind, level, storage cost and its place in each set (-1: not in it).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Chip {
    kind: i32,
    level: i64,
    cost: i64,
    place: [i32; 3],
}

fn chip(d: &[u8], n: usize) -> Chip {
    let at = CHIPS + n * CHIP;
    Chip { kind: i32_at(d, at + 8), level: i32_at(d, at + 12).into(), cost: i32_at(d, at + 16).into(), place: std::array::from_fn(|s| i32_at(d, at + 20 + 4 * s)) }
}

fn chip_kind(kind: i32) -> Option<&'static (i32, &'static str, i32, i32, bool)> {
    CHIP_KINDS.iter().find(|k| k.0 == kind)
}

fn chip_named(name: &str) -> Option<&'static (i32, &'static str, i32, i32, bool)> {
    CHIP_KINDS.iter().find(|k| k.1 == name)
}

/// The key a chip slot is shown under.
pub fn chip_key(n: usize) -> String {
    format!("{:03}", n + 1)
}

impl Slot {
    /// The chip in slot `n` as the view has it, with its places from the save.
    fn shown(&self, view: &Value, n: usize) -> Chip {
        let was = chip(&self.data, n);
        let Some(m) = view.pointer(&format!("/Chips/{}", chip_key(n))) else { return was };
        let num = |k: &str, or: i64| m.get(k).and_then(Value::as_i64).unwrap_or(or);
        let kind = m.get("Chip").and_then(Value::as_str).and_then(chip_named).map_or(was.kind, |k| k.0);
        Chip { kind, level: num("Level", was.level), cost: num("Storage cost", was.cost), place: was.place }
    }

    /// How much of the storage bar each set takes.
    fn used(chips: impl Iterator<Item = Chip>) -> [i64; 3] {
        let mut sum = [0; 3];
        for c in chips {
            for (s, total) in sum.iter_mut().enumerate() {
                if c.place[s] >= 0 {
                    *total += c.cost;
                }
            }
        }
        sum
    }

    fn check_chip(&self, view: &Value, n: usize, c: Chip) -> Result<(), String> {
        let Some(kind) = chip_kind(c.kind) else { return Err("pick one from the list".into()) };
        if !kind.4 {
            return if c.level == 0 && c.cost == chip(&self.data, n).cost { Ok(()) } else { Err("This chip has no levels.".into()) };
        }
        let low = LOWEST_COST[c.level.clamp(0, 8) as usize];
        if c.cost < low {
            return Err(format!("A chip of this level takes at least {low}."));
        }
        if c.place.iter().any(|&p| p >= 0) {
            let was = Self::used((0..CHIP_SLOTS).map(|i| chip(&self.data, i)));
            let now = Self::used((0..CHIP_SLOTS).map(|i| if i == n { c } else { self.shown(view, i) }));
            if (0..3).any(|s| now[s] > was[s]) {
                return Err("This chip is installed and there is no room for it to grow. Take it out in the game first.".into());
            }
        }
        Ok(())
    }

    fn add_item(d: &mut [u8], id: u32, count: i64) -> Result<(), String> {
        let slot = (0..256).find(|s| u32_at(d, ITEMS + s * 12) == u32::MAX).ok_or("The bag has no free slot.")?;
        let at = ITEMS + slot * 12;
        put(d, at, id.into());
        put(d, at + 4, USED.into());
        put(d, at + 8, count);
        Ok(())
    }

    /// Where each chip added in the view goes: (slot in the view, slot in the file). The game keeps
    /// its chips without gaps, so new ones fill the empty slots from the first one on.
    fn new_chips(&self, view: &Value) -> Vec<(usize, usize)> {
        let empty: Vec<usize> = (0..CHIP_SLOTS).filter(|&n| chip(&self.data, n).kind < 0).collect();
        empty.iter().copied().filter(|&n| self.shown(view, n).kind >= 0).zip(empty.iter().copied()).collect()
    }

    fn write_chips(&self, d: &mut [u8], view: &Value) {
        let was: Vec<Chip> = (0..CHIP_SLOTS).map(|n| chip(&self.data, n)).collect();
        let now: Vec<Chip> = (0..CHIP_SLOTS).map(|n| self.shown(view, n)).collect();
        if was == now {
            return;
        }
        let moved: HashMap<usize, usize> = self.new_chips(view).into_iter().collect();
        for n in 0..CHIP_SLOTS {
            let (Some(kind), true) = (chip_kind(now[n].kind), now[n] != was[n]) else { continue };
            let slot = moved.get(&n).copied().unwrap_or(n);
            let at = CHIPS + slot * CHIP;
            let c = now[n];
            for (i, v) in [i64::from(kind.2) + c.level, i64::from(kind.3) + c.level, kind.0.into(), c.level, c.cost].into_iter().enumerate() {
                put(d, at + 4 * i, v);
            }
        }
        for s in 0..3 {
            let mut set: Vec<usize> = (0..CHIP_SLOTS).filter(|&n| was[n].place[s] >= 0).collect();
            set.sort_by_key(|&n| was[n].place[s]);
            let mut end = 0;
            let joined = set.iter().all(|&n| {
                let ok = i64::from(was[n].place[s]) == end;
                end += was[n].cost;
                ok
            });
            if !joined || set.iter().all(|&n| was[n].cost == now[n].cost) {
                continue;
            }
            // Cheaper chips move up, so the free room stays in one piece at the end.
            let mut end = 0;
            for &n in &set {
                put(d, CHIPS + n * CHIP + 20 + 4 * s, end);
                end += now[n].cost;
            }
        }
    }
}

impl Backend for Slot {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut d = self.data.as_ref().clone();
        let mut new = vec![];
        let mut chips = false;
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let n = v.as_i64().unwrap_or(0);
            match self.leaves[*leaf] {
                Leaf::Num(at, ..) => put(&mut d, at, n),
                Leaf::Item(at, _) if n == 0 => {
                    put(&mut d, at, -1);
                    put(&mut d, at + 4, -1);
                    put(&mut d, at + 8, 0);
                }
                Leaf::Item(at, _) => put(&mut d, at + 8, n),
                Leaf::NewItem(id) if n > 0 => new.push((id, n)),
                Leaf::NewWeapon(i) if n > 0 => {
                    put(&mut d, WEAPONS + i * 20, WEAPON_NAMES[i].0.into());
                    put(&mut d, WEAPONS + i * 20 + 4, n);
                }
                Leaf::NewItem(_) | Leaf::NewWeapon(_) => {}
                Leaf::ChipKind(_) | Leaf::ChipLevel(_) | Leaf::ChipCost(_) => chips = true,
            }
        }
        for (id, n) in new {
            Self::add_item(&mut d, id, n)?;
        }
        if chips {
            self.write_chips(&mut d, view);
        }
        Ok(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (lo, hi) = match self.leaves[leaf] {
            Leaf::Num(_, lo, hi) => (lo, hi),
            Leaf::Item(_, spend) => (i64::from(!spend), 99),
            Leaf::NewItem(_) => (0, 99),
            Leaf::NewWeapon(_) => (0, 4),
            Leaf::ChipKind(_) => return v.as_str().filter(|s| *s == NO_CHIP || chip_named(s).is_some()).map(|_| ()).ok_or_else(|| "pick one from the list".into()),
            Leaf::ChipLevel(_) => (0, 8),
            Leaf::ChipCost(n) => (LOWEST_COST[0].min(chip(&self.data, n).cost.max(0)), chip(&self.data, n).cost.max(LOWEST_COST[8])),
        };
        int_in(v, lo.into(), hi.into(), "This value").map(|_| ())
    }

    fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        self.check(leaf, v)?;
        match self.leaves[leaf] {
            Leaf::ChipKind(n) => {
                if self.choices(leaf, view).is_some_and(|c| c.iter().any(|x| v == x.as_str())) {
                    Ok(())
                } else if chip(&self.data, n).place != [-1; 3] {
                    Err("This chip is installed. Take it out in the game first.".into())
                } else {
                    Err("pick one from the list".into())
                }
            }
            Leaf::ChipLevel(n) => {
                let c = self.shown(view, n);
                if c.kind < 0 {
                    return Err("Pick a chip first.".into());
                }
                let level = v.as_i64().unwrap_or(0);
                self.check_chip(view, n, Chip { level, cost: self.cost_for(&c, level), ..c })
            }
            Leaf::ChipCost(n) => {
                let c = self.shown(view, n);
                if c.kind < 0 {
                    return Err("Pick a chip first.".into());
                }
                self.check_chip(view, n, Chip { cost: v.as_i64().unwrap_or(0), ..c })
            }
            _ => Ok(()),
        }
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        let Leaf::ChipKind(n) = self.leaves[leaf] else { return None };
        let was = chip(&self.data, n);
        let own = chip_kind(was.kind);
        if was.place != [-1; 3] || own.is_some_and(|k| !k.4) {
            return Some(Arc::new(own.iter().map(|k| k.1.to_string()).collect()));
        }
        Some(Arc::new(own.is_none().then(|| NO_CHIP.to_string()).into_iter().chain(CHIP_KINDS.iter().filter(|k| k.4).map(|k| k.1.to_string())).collect()))
    }

    /// A new chip starts at level 0 with the lowest cost, and a level that needs more room
    /// takes it.
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let set = |n: usize, k: &str, v: i64| (format!("/Chips/{}/{k}", chip_key(n)), Value::from(v));
        match self.leaves[leaf] {
            Leaf::ChipKind(n) => {
                let now = view.pointer(&format!("/Chips/{}/Chip", chip_key(n))).and_then(Value::as_str);
                if now == Some(NO_CHIP) {
                    vec![set(n, "Level", 0), set(n, "Storage cost", 0)]
                } else if self.shown(view, n).cost < LOWEST_COST[0] {
                    vec![set(n, "Level", 0), set(n, "Storage cost", LOWEST_COST[0])]
                } else {
                    vec![]
                }
            }
            Leaf::ChipLevel(n) => {
                let c = self.shown(view, n);
                vec![set(n, "Storage cost", self.cost_for(&c, c.level))]
            }
            _ => vec![],
        }
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.leaves[leaf], Leaf::ChipKind(_))
    }

    /// New chips can land in an earlier slot than the one they were made in; everything else has
    /// to read back as shown.
    fn agrees(&self, view: &Value, _changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        let mut want = view.clone();
        let chips = want.get_mut("Chips")?;
        let new = self.new_chips(view);
        for &(n, _) in &new {
            chips[chip_key(n)] = chip_view(&chip(&self.data, n));
        }
        for &(n, slot) in &new {
            chips[chip_key(slot)] = view["Chips"][chip_key(n)].clone();
        }
        Some(want == *other)
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

impl Slot {
    /// The storage cost a chip keeps or has to take at `level`.
    fn cost_for(&self, c: &Chip, level: i64) -> i64 {
        c.cost.max(LOWEST_COST[level.clamp(0, 8) as usize])
    }
}

/// What the view shows of a chip.
fn chip_view(c: &Chip) -> Value {
    let mut m = Map::new();
    match chip_kind(c.kind) {
        None if c.kind != -1 => {
            m.insert("Chip".into(), Value::from(format!("#{}", c.kind)));
        }
        k => {
            m.insert("Chip".into(), Value::from(k.map_or(NO_CHIP, |k| k.1)));
            m.insert("Level".into(), Value::from(c.level.max(0)));
            m.insert("Storage cost".into(), Value::from(c.cost.max(0)));
        }
    }
    for (set, at) in SETS.iter().zip(c.place) {
        m.insert(set.to_string(), Value::from(at >= 0));
    }
    Value::Object(m)
}

/// Collects the view and where its values live.
#[derive(Default)]
struct Build {
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl Build {
    fn add(&mut self, m: &mut Map<String, Value>, group: &str, k: &str, v: Value, leaf: Leaf) {
        let k = insert_unique(m, k, v);
        self.editable.insert(format!("/{group}/{}", esc(&k)), self.leaves.len());
        self.leaves.push(leaf);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a NieR:Automata slot save".into());
    }
    let mut b = Build::default();
    let mut root = Map::new();
    let mut save = Map::new();
    let name: Vec<u16> = d[0x34..0x34 + 70].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    save.insert("Name".into(), Value::from(String::from_utf16_lossy(&name)));
    let secs = u32_at(d, 0x24);
    save.insert("Play time".into(), Value::from(format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)));
    let chapter = i32_at(d, 0x2C);
    if chapter >= 0 {
        save.insert("Chapter".into(), Value::from(chapter));
    }
    root.insert("Save".into(), Value::Object(save));

    let mut player = Map::new();
    b.add(&mut player, "Player", "Money", Value::from(u32_at(d, MONEY)), Leaf::Num(MONEY, 0, 9_999_999));
    b.add(&mut player, "Player", "Experience", Value::from(u32_at(d, XP)), Leaf::Num(XP, 0, 9_999_999));
    player.insert("Level".into(), Value::from(level_for(u32_at(d, XP).into())));
    root.insert("Player".into(), Value::Object(player));

    let (mut items, mut materials) = (Map::new(), Map::new());
    let mut have = HashMap::new();
    for slot in 0..256 {
        let at = ITEMS + slot * 12;
        if u32_at(d, at + 4) == USED {
            *have.entry(u32_at(d, at)).or_insert(0) += 1;
        }
    }
    for slot in 0..256 {
        let at = ITEMS + slot * 12;
        let (id, status) = (u32_at(d, at), u32_at(d, at + 4));
        if id == u32::MAX || status != USED {
            continue;
        }
        let (m, group) = if MATERIALS.contains(&id) { (&mut materials, "Materials") } else { (&mut items, "Items") };
        let mut name = item_name(id);
        // The same item can take two slots; the second gets its slot number.
        if m.contains_key(&name) {
            name = format!("{name} (slot {})", slot + 1);
        }
        // Used up only where the item is still listed afterwards, under the same name.
        let spend = plain(id) && have[&id] == 1 && ITEM_NAMES.iter().any(|(i, _)| *i == id);
        b.add(m, group, &name, Value::from(u32_at(d, at + 8)), Leaf::Item(at, spend));
    }
    for (id, name) in ITEM_NAMES.iter().filter(|(id, _)| plain(*id) && !have.contains_key(id)) {
        let (m, group) = if MATERIALS.contains(id) { (&mut materials, "Materials") } else { (&mut items, "Items") };
        b.add(m, group, name, Value::from(0), Leaf::NewItem(*id));
    }
    root.insert("Items".into(), Value::Object(items));
    root.insert("Materials".into(), Value::Object(materials));

    let mut weapons = Map::new();
    for (i, (id, name)) in WEAPON_NAMES.iter().enumerate() {
        let at = WEAPONS + i * 20;
        if u32_at(d, at) == *id {
            b.add(&mut weapons, "Weapons", name, Value::from(u32_at(d, at + 4)), Leaf::Num(at + 4, 1, 4));
        } else if u32_at(d, at) == u32::MAX && found(*id) {
            b.add(&mut weapons, "Weapons", name, Value::from(0), Leaf::NewWeapon(i));
        }
    }
    root.insert("Weapons".into(), Value::Object(weapons));

    let mut chips = Map::new();
    for n in 0..CHIP_SLOTS {
        let c = chip(d, n);
        let key = chip_key(n);
        // Chips without levels are part of the character or bought once; they stay as they are.
        if c.kind == -1 || chip_kind(c.kind).is_some_and(|k| k.4) {
            for (k, leaf) in [("Chip", Leaf::ChipKind(n)), ("Level", Leaf::ChipLevel(n)), ("Storage cost", Leaf::ChipCost(n))] {
                b.editable.insert(format!("/Chips/{key}/{k}"), b.leaves.len());
                b.leaves.push(leaf);
            }
        }
        chips.insert(key, chip_view(&c));
    }
    root.insert("Chips".into(), Value::Object(chips));

    let back = Slot { data: Arc::new(d.to_vec()), leaves: Arc::new(b.leaves) };
    let mut doc = TreeDoc::new(Value::Object(root), b.editable, KIND, Box::new(back)).with_note(tx("Close the game first (and turn off Steam cloud saves)."));
    doc.follow("/Player/Experience", "/Player/Level", |xp| level_for(xp) as i64);
    Ok(doc)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::Value;

    pub(crate) fn synthetic() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[0x24..0x28].copy_from_slice(&3725u32.to_le_bytes());
        d[0x2C..0x30].copy_from_slice(&2u32.to_le_bytes());
        for (i, c) in "2B".encode_utf16().enumerate() {
            d[0x34 + 2 * i..0x36 + 2 * i].copy_from_slice(&c.to_le_bytes());
        }
        d[WORLD..WORLD + 14].copy_from_slice(b"version v0.0.2");
        d[MONEY..MONEY + 4].copy_from_slice(&1500u32.to_le_bytes());
        d[XP..XP + 4].copy_from_slice(&600u32.to_le_bytes());
        for slot in 0..512 {
            let at = ITEMS + slot * 12;
            d[at..at + 12].copy_from_slice(&[0xFF; 12]);
        }
        for (slot, (id, n)) in [(0u32, 5u32), (600, 12), (690, 1)].iter().enumerate() {
            let at = ITEMS + slot * 12;
            d[at..at + 4].copy_from_slice(&id.to_le_bytes());
            d[at + 4..at + 8].copy_from_slice(&USED.to_le_bytes());
            d[at + 8..at + 12].copy_from_slice(&n.to_le_bytes());
        }
        for n in 0..CHIP_SLOTS {
            let at = CHIPS + n * CHIP;
            d[at..at + CHIP - 4].fill(0xFF);
        }
        // OS Chip and a level 2 Weapon Attack Up in set A, and a loose Counter.
        for (n, r) in [[290, 3338, 42, 0, 2, 0], [2, 3003, 1, 2, 11, 2], [55, 3218, 24, 1, 8, -1]].iter().enumerate() {
            for (i, v) in r.iter().enumerate() {
                put(&mut d, CHIPS + n * CHIP + 4 * i, *v);
            }
        }
        for i in 0..39 {
            d[WEAPONS + i * 20..WEAPONS + i * 20 + 4].copy_from_slice(&[0xFF; 4]);
        }
        d[WEAPONS + 9 * 20..WEAPONS + 9 * 20 + 4].copy_from_slice(&0x438u32.to_le_bytes());
        d[WEAPONS + 9 * 20 + 4..WEAPONS + 9 * 20 + 8].copy_from_slice(&2u32.to_le_bytes());
        d
    }

    /// Saves the way the program does: the bytes have to read back as edited.
    fn saved(doc: &TreeDoc) -> Vec<u8> {
        use crate::formats::{verified, Content};
        let out = doc.to_bytes().unwrap();
        assert!(verified(&Content::Tree(Box::new(parse(&out).unwrap())), &Content::Tree(Box::new(doc.clone()))), "reads back as edited");
        out
    }

    #[test]
    fn chips_close_ranks() {
        let mut doc = parse(&synthetic()).unwrap();
        doc.set("/Chips/004/Chip", Value::from("Auto-Heal")).unwrap();
        doc.set("/Chips/005/Chip", Value::from("Counter")).unwrap();
        doc.set("/Chips/005/Level", Value::from(4)).unwrap();
        saved(&doc);
        doc.set("/Chips/004/Chip", Value::from(NO_CHIP)).unwrap();
        let out = saved(&doc);
        assert_eq!(chip(&out, 3).level, 4);
        assert_eq!(chip(&out, 4).kind, -1);
        doc.set("/Chips/005/Chip", Value::from(NO_CHIP)).unwrap();
        assert_eq!(saved(&doc), synthetic());
    }

    #[test]
    fn two_stacks_of_one_item_both_stay() {
        let mut d = synthetic();
        let at = ITEMS + 3 * 12;
        d.copy_within(ITEMS..ITEMS + 12, at);
        let mut doc = parse(&d).unwrap();
        for k in ["/Items/Small Recovery", "/Items/Small Recovery (slot 4)"] {
            assert!(doc.set(k, Value::from(0)).is_err());
            doc.set(k, Value::from(1)).unwrap();
        }
        saved(&doc);
    }

    #[test]
    fn reads_and_edits_in_place() {
        let d = synthetic();
        let mut doc = parse(&d).unwrap();
        let v = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned();
        assert_eq!(v(&doc, "/Save/Name"), Some(Value::from("2B")));
        assert_eq!(v(&doc, "/Save/Play time"), Some(Value::from("1:02:05")));
        assert_eq!(v(&doc, "/Player/Level"), Some(Value::from(5)));
        doc.set("/Player/Experience", Value::from(0)).unwrap();
        assert_eq!(v(&doc, "/Player/Level"), Some(Value::from(1)), "the level shown follows the experience");
        assert_eq!(parse(&saved(&doc)).unwrap().view, doc.view);
        doc.set("/Player/Experience", Value::from(600)).unwrap();
        assert_eq!(v(&doc, "/Items/Small Recovery"), Some(Value::from(5)));
        assert_eq!(v(&doc, "/Materials/Copper Ore"), Some(Value::from(12)));
        // Machine Core is a material; Children's Cores (692) would not be.
        assert_eq!(v(&doc, "/Materials/Machine Core"), None);
        assert_eq!(v(&doc, "/Items/Sartre's Letter"), None, "story items show once held");
        assert_eq!(v(&doc, "/Items/Machine Core"), Some(Value::from(1)));
        assert_eq!(v(&doc, "/Weapons/YoRHa-issue Blade"), Some(Value::from(2)));
        assert_eq!(saved(&doc), d);
        doc.set("/Player/Money", Value::from(9_999_999)).unwrap();
        doc.set("/Materials/Copper Ore", Value::from(99)).unwrap();
        doc.set("/Weapons/YoRHa-issue Blade", Value::from(4)).unwrap();
        assert!(doc.set("/Materials/Copper Ore", Value::from(100)).is_err());
        assert!(doc.set("/Weapons/YoRHa-issue Blade", Value::from(5)).is_err());
        let out = saved(&doc);
        assert_eq!(out.len(), SIZE);
        let again = parse(&out).unwrap();
        assert_eq!(v(&again, "/Player/Money"), Some(Value::from(9_999_999)));
        assert_eq!(v(&again, "/Materials/Copper Ore"), Some(Value::from(99)));
        assert_eq!(v(&again, "/Weapons/YoRHa-issue Blade"), Some(Value::from(4)));
        assert!(parse(&d[..SIZE - 1]).is_err());
        assert_eq!(level_for(0), 1);
        assert_eq!(level_for(1_235_211), 99);
    }

    #[test]
    fn items_and_weapons_are_added_and_used_up() {
        let d = synthetic();
        let mut doc = parse(&d).unwrap();
        doc.set("/Items/Small Recovery", Value::from(0)).unwrap();
        doc.set("/Items/E-Drug", Value::from(7)).unwrap();
        doc.set("/Materials/Pearl", Value::from(3)).unwrap();
        doc.set("/Weapons/Beastlord", Value::from(4)).unwrap();
        assert!(doc.set("/Items/Machine Core", Value::from(0)).is_err(), "a key item stays");
        assert_eq!(doc.view.pointer("/Weapons/Cruel Oath"), None);
        let out = saved(&doc);
        let ids: Vec<u32> = (0..5).map(|s| u32_at(&out, ITEMS + s * 12)).collect();
        assert_eq!(ids.iter().filter(|&&i| i == 400 || i == 686).count(), 2);
        assert!(!ids.contains(&0));
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Materials/Pearl"), Some(&Value::from(3)));
        assert_eq!(back.view.pointer("/Items/Small Recovery"), Some(&Value::from(0)));
        assert_eq!(i32_at(&out, WEAPONS + 13 * 20), 0x4C4);
    }

    #[test]
    fn chips_level_up_get_cheaper_and_are_added() {
        let d = synthetic();
        let mut doc = parse(&d).unwrap();
        assert!(!doc.editable.contains_key("/Chips/001/Level"), "the OS chip stays");
        assert!(doc.set("/Chips/002/Chip", Value::from("Reset")).is_err(), "installed");
        assert!(doc.set("/Chips/002/Level", Value::from(8)).is_err(), "no room for 21");
        assert!(doc.set("/Chips/002/Storage cost", Value::from(5)).is_err(), "level 2 takes at least 6");
        doc.set("/Chips/002/Storage cost", Value::from(6)).unwrap();
        doc.set("/Chips/002/Level", Value::from(5)).unwrap();
        doc.set("/Chips/003/Level", Value::from(8)).unwrap();
        assert!(doc.set("/Chips/004/Level", Value::from(8)).is_err(), "nothing there yet");
        doc.set("/Chips/009/Chip", Value::from("Auto-Heal")).unwrap();
        doc.set("/Chips/009/Level", Value::from(3)).unwrap();
        let out = saved(&doc);
        let rec = |n: usize| -> Vec<i32> { (0..6).map(|i| i32_at(&out, CHIPS + n * CHIP + 4 * i)).collect() };
        assert_eq!(rec(1), [5, 3006, 1, 5, 11, 2]);
        assert_eq!(rec(2), [62, 3225, 24, 8, 21, -1]);
        assert_eq!(rec(3), [139, 3103, 12, 3, 7, -1], "the first empty slot");
        assert_eq!(rec(8)[0], -1);
    }

    #[test]
    fn a_cheaper_chip_moves_the_ones_after_it_up() {
        let mut d = synthetic();
        put(&mut d, CHIPS + 2 * CHIP + 20, 13);
        let mut doc = parse(&d).unwrap();
        doc.set("/Chips/002/Storage cost", Value::from(7)).unwrap();
        assert_eq!(i32_at(&saved(&doc), CHIPS + 2 * CHIP + 20), 9);
        doc.set("/Chips/003/Level", Value::from(3)).unwrap();
        assert!(doc.set("/Chips/003/Level", Value::from(8)).is_err());
    }

    /// Research aid: SAVE_EDITOR_NIER = `SlotData_N.dat` files separated by `|`.
    #[test]
    #[ignore]
    fn real_files() {
        for path in std::env::var("SAVE_EDITOR_NIER").unwrap().split('|').filter(|s| !s.is_empty()) {
            let d = std::fs::read(path).unwrap();
            let doc = parse(&d).unwrap();
            println!("{}", serde_json::to_string(&doc.view).unwrap());
            assert_eq!(saved(&doc), d, "round trip");
            let mut doc = doc;
            for n in 0..CHIP_SLOTS {
                let p = format!("/Chips/{}/", chip_key(n));
                let level = doc.view.pointer(&format!("{p}Level")).and_then(Value::as_i64).unwrap_or(0);
                let cost = format!("{p}Storage cost");
                if doc.editable.contains_key(&cost) && doc.view.pointer(&format!("{p}Chip")).and_then(Value::as_str) != Some(NO_CHIP) {
                    doc.set(&cost, Value::from(LOWEST_COST[level as usize])).unwrap();
                }
            }
            let free = (0..CHIP_SLOTS).find(|n| i32_at(&d, CHIPS + n * CHIP) == -1).unwrap();
            doc.set(&format!("/Chips/{}/Chip", chip_key(free)), Value::from("Critical Up")).unwrap();
            doc.set(&format!("/Chips/{}/Level", chip_key(free)), Value::from(8)).unwrap();
            doc.set("/Weapons/Beastlord", Value::from(4)).unwrap();
            doc.set("/Items/E-Drug", Value::from(9)).unwrap();
            let out = saved(&doc);
            if let Ok(dir) = std::env::var("NIER_OUT") {
                std::fs::write(std::path::Path::new(&dir).join(std::path::Path::new(path).file_name().unwrap()), &out).unwrap();
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
