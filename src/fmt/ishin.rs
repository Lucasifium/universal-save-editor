//! Like a Dragon: Ishin! (PC) `data.sav`, once the Dragon Engine wrapper is taken off (see
//! `rgg.rs`): a 193,792-byte image of the game's save data, laid out like the game's memory.
//! The distance between two values in the save is the distance between their addresses in
//! the running game, so a cheat table that lists the in-game addresses of the items, the
//! style experience and the orbs (the public one in niemasd/Game-Saves) pins all of them
//! once one is known. Item stacks cap at 999.
//!
//! Ryo (the money) is not mapped: no sample holds a Ryo figure that isn't maxed and the
//! table doesn't list it, so it stays in the Tree/Hex view.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Like a Dragon: Ishin! save";
const LEN: usize = 193_792;

/// Style experience, and the orbs of each style and of training.
const EXPERIENCE: [(&str, usize); 4] = [("Swordsman", 0x7358), ("Gunman", 0x735c), ("Wild Dancer", 0x7360), ("Brawler", 0x7364)];
const ORBS: [(&str, usize); 5] = [("Swordsman", 0x7428), ("Gunman", 0x7429), ("Wild Dancer", 0x742a), ("Brawler", 0x742b), ("Training", 0x742c)];

const FOOD: &[(&str, usize)] = &[
    ("Cucumber", 0x1265a),
    ("Potato", 0x12672),
    ("Daikon", 0x1268a),
    ("Carrot", 0x126a2),
    ("Spinach", 0x126ba),
    ("Sweet Potato", 0x126d2),
    ("Broad Bean", 0x126ea),
    ("Onion", 0x12702),
    ("Eggplant", 0x1271a),
    ("Green Onion", 0x12732),
    ("Turnip", 0x1274a),
    ("Pumpkin", 0x12762),
    ("Burdock Root", 0x1277a),
    ("Ginger", 0x12792),
    ("Garlic", 0x127aa),
    ("Bok Choy", 0x127c2),
    ("Hot Pepper", 0x127da),
    ("Strawberry", 0x127f2),
    ("Cabbage", 0x1280a),
    ("Taro", 0x12822),
    ("Tomato", 0x1283a),
    ("Ginseng", 0x12852),
    ("Egg", 0x1286a),
    ("Udon Flour", 0x12882),
    ("Honey", 0x1289a),
    ("Ginkgo", 0x128b2),
    ("Out-of-season Plum", 0x128ca),
];

const SEAFOOD: &[(&str, usize)] = &[
    ("Crawfish", 0x1295a),
    ("Whitebait", 0x12972),
    ("Goby", 0x1298a),
    ("Porcupinefish", 0x129a2),
    ("Crucian Carp", 0x129ba),
    ("Sweetfish", 0x129d2),
    ("Squid", 0x129ea),
    ("Freshwater Eel", 0x12a02),
    ("Electric Catfish", 0x12a1a),
    ("Thread-Sail Filefish", 0x12a32),
    ("Tiger Prawn", 0x12a4a),
    ("Carp", 0x12a62),
    ("Common Octopus", 0x12a7a),
    ("Conger Eel", 0x12a92),
    ("Scorpionfish", 0x12aaa),
    ("Righteye Flounder", 0x12ac2),
    ("Softshell Turtle", 0x12ada),
    ("Spider Crab", 0x12af2),
    ("Nishikigoi", 0x12b0a),
    ("Rainbow Trout", 0x12b22),
    ("Salmon", 0x12b3a),
    ("Japanese Puffer", 0x12b52),
    ("Great White Shark", 0x12b6a),
    ("Sea Breem", 0x12b82),
    ("Stringfish", 0x12b9a),
    ("Marlin", 0x12bb2),
    ("Ghost Koi", 0x12bca),
    ("Bluefin Tuna", 0x12be2),
    ("Oarfish", 0x12bfa),
];

const MATERIALS: &[(&str, usize)] = &[
    ("Iron Scrap", 0x12dda),
    ("Metal Sheet", 0x12df2),
    ("Precious Steel", 0x12e0a),
    ("Silver Scrap", 0x12e22),
    ("Gold Nugget", 0x12e3a),
    ("Gold Chunk", 0x12e52),
    ("Platinum Filings", 0x12e6a),
    ("Platinum Chunk", 0x12e82),
    ("Rainbow Shard", 0x12e9a),
    ("Misshapen Screw", 0x12eb2),
    ("New Screw", 0x12eca),
    ("Worn Out Cogwheel", 0x12ee2),
    ("Exquisite Cogwheel", 0x12efa),
    ("Rusty Spring", 0x12f12),
    ("Small Wind-Up Device", 0x12f2a),
    ("Mechanical Parts", 0x12f42),
    ("Broken Compass", 0x12f5a),
    ("Precise Machinery", 0x12f72),
    ("Dead Branch", 0x12f8a),
    ("Solid Wood", 0x12fa2),
    ("Soft Lumber", 0x12fba),
    ("Sturdy Lumber", 0x12fd2),
    ("Driftwood", 0x12fea),
    ("Thousand-Year Tree Branch", 0x13002),
    ("Sacred Wood", 0x1301a),
    ("Quality Hide", 0x13032),
    ("Beautiful Pelt", 0x1304a),
    ("Wild Silk", 0x13062),
    ("Beast's Tail", 0x1307a),
    ("Fine Horse's Mane", 0x13092),
    ("Vermilion Fabric", 0x130aa),
    ("Fine Silk Fabric", 0x130c2),
    ("European Fabric", 0x130da),
    ("Rainbow Fabric", 0x130f2),
    ("Iron Hammer", 0x1310a),
    ("Bronze Hammer", 0x13122),
    ("Silver Hammer", 0x1313a),
    ("Gold Hammer", 0x13152),
    ("Kiwami Hammer", 0x1316a),
    ("Brown Metal Dust", 0x13182),
    ("Green Metal Dust", 0x1319a),
    ("Grey Metal Dust", 0x131b2),
    ("Black Metal Dust", 0x131ca),
    ("White Metal Dust", 0x131e2),
    ("Bronze Metal Dust", 0x131fa),
    ("Silver Metal Dust", 0x13212),
    ("Gold Metal Dust", 0x1322a),
    ("Grinding Stone", 0x13242),
    ("Charcoal", 0x1325a),
    ("Volcanic Rock Fragment", 0x13272),
    ("Ceramic Sake Bottle", 0x1328a),
    ("Crooked Magnet", 0x132a2),
    ("Cloudy Hand Mirror", 0x132ba),
    ("Cracked Cutting Board", 0x132d2),
    ("Lime Powder", 0x132ea),
    ("Beautiful Leaf", 0x13302),
    ("Amber", 0x1331a),
    ("Picture of a Ghost", 0x13332),
    ("Gold Dust", 0x1334a),
    ("Lead Chunk", 0x13362),
    ("Emerald", 0x1337a),
    ("Pearl", 0x13392),
    ("Elegant Hair Ornament", 0x133aa),
    ("Obsidian Chunk", 0x133c2),
    ("Carved Wooden Bear", 0x133da),
    ("Ominous Prayer Beads", 0x133f2),
    ("Fluorite", 0x1340a),
    ("Broken Awl", 0x13422),
    ("Ronin's Hair Tie", 0x1343a),
    ("Straw Effigy", 0x13452),
    ("Water God Stone", 0x1346a),
    ("Flint Stone", 0x13482),
    ("Jet Black Belt", 0x1349a),
    ("Killer's Handcuffs", 0x134b2),
    ("Marksman's Fan", 0x134ca),
    ("Bloodstained Cloth", 0x134e2),
    ("Aquamarine", 0x134fa),
    ("Gold Seal", 0x13512),
    ("Charming Doll", 0x1352a),
    ("Tear of the Dragon", 0x13542),
    ("Crystal", 0x1355a),
    ("Phoenix Feather", 0x13572),
    ("Ancient Amulet", 0x1358a),
    ("Crimson Bead", 0x135a2),
    ("Eye of the Dragon", 0x135ba),
    ("Golden Medicine Case", 0x135d2),
    ("Great Serpent Skin", 0x135ea),
    ("Godslayer's Talisman", 0x13602),
    ("Dragon Whisker", 0x1361a),
    ("Dragon Fang", 0x13632),
    ("Provincial Dojo Certificate", 0x1364a),
    ("Snake Eyepatch", 0x13662),
    ("Torn Haori", 0x1367a),
    ("Firework Ball", 0x13692),
    ("Sphere Seal: Educated", 0x136aa),
    ("Sphere Seal: Loyalty", 0x136c2),
    ("Sphere Seal: Corporal", 0x136da),
    ("Sphere Seal: Attack", 0x136f2),
    ("Sphere Seal: Fierce Attack", 0x1370a),
    ("Sphere Seal: Pierce", 0x13722),
    ("Sphere Seal: Crush", 0x1373a),
    ("Sphere Seal: Madness", 0x13752),
    ("Square Seal: Raging Flame", 0x1376a),
    ("Square Seal: Champion", 0x13782),
    ("Sword Seal: Mighty", 0x1379a),
    ("Sword Seal: Composure", 0x137b2),
    ("Sword Seal: Fierce Deity", 0x137ca),
    ("Gun Seal: Double Shot", 0x137e2),
    ("Exclusive Seal: Rapid Fire", 0x137fa),
    ("Exclusive Seal: Flash Fire", 0x13812),
    ("Square Seal: Brawl", 0x1382a),
    ("Square Seal: Fierce Battle", 0x13842),
    ("Exclusive Seal: Grip", 0x1385a),
    ("Sphere Seal: Drunken Craze", 0x13872),
    ("Sphere Seal: Fighting Spirit", 0x1388a),
    ("Sphere Seal: On the Brink", 0x138a2),
    ("Sphere Seal: Special Moves", 0x138ba),
    ("Square Seal: Drunken Craze", 0x138d2),
    ("Square Seal: Fighting Spirit", 0x138ea),
    ("Square Seal: On the Brink", 0x13902),
    ("Square Seal: Special Moves", 0x1391a),
    ("Exclusive Seal: Calm", 0x13932),
    ("Gun Seal: Sure Shot", 0x1394a),
    ("Exclusive Seal: Tiger", 0x13962),
    ("Exclusive Seal: Kiku", 0x1397a),
    ("Exclusive Seal: Ujishige", 0x13992),
    ("Sphere Seal: Elements", 0x139aa),
    ("Sphere Seal: Bewitched", 0x139c2),
    ("Exclusive Seal: Flame", 0x139da),
    ("Exclusive Seal: Wind", 0x139f2),
    ("Exclusive Seal: Thunder", 0x13a0a),
    ("Exclusive Seal: Light", 0x13a22),
    ("Exclusive Seal: Poison", 0x13a3a),
    ("Square Seal: Reversal", 0x13a52),
    ("Square Seal: Bleached Cloth", 0x13a6a),
    ("Square Seal: Chain Mail", 0x13a82),
    ("Sphere Seal: Endurance", 0x13a9a),
    ("Sphere Seal: Adamantine", 0x13ab2),
    ("Exclusive Seal: Bullets", 0x13aca),
    ("Exclusive Seal: Blades", 0x13ae2),
    ("Square Seal: Durable", 0x13afa),
    ("Square Seal: Fireproof", 0x13b12),
    ("Square Seal: Antidote", 0x13b2a),
    ("Square Seal: Hemostasis", 0x13b42),
    ("Square Seal: Awakened", 0x13b5a),
    ("Sphere Seal: Experience", 0x13b72),
    ("Square Seal: Experience", 0x13b8a),
    ("Sphere Seal: Greed", 0x13ba2),
    ("Exclusive Seal: Damned", 0x13bba),
    ("Square Seal: Heavy Drinker", 0x13bd2),
    ("Square Seal: Reverance", 0x13bea),
    ("Square Seal: Virtuous", 0x13c02),
    ("Exclusive Seal: Sense", 0x13c1a),
    ("Exclusive Seal: Perception", 0x13c32),
    ("Exclusive Seal: Scout", 0x13c4a),
    ("Exclusive Seal: Conflict", 0x13c62),
    ("Exclusive Seal: Coin", 0x13c7a),
    ("Sphere Seal: Repentance", 0x13c92),
    ("Square Seal: Blessing", 0x13caa),
    ("Sphere Seal: Kiwami", 0x13cc2),
    ("Square Seal: Kiwami", 0x13cda),
];

const VALUABLES: &[(&str, usize)] = &[
    ("Wooden Tags", 0x17718),
    ("Mahjong Sticks", 0x17720),
    ("Shogi Points", 0x17724),
    ("Virtue", 0x17738),
    ("Prize Tickets", 0x17744),
];

const AMMO: &[(&str, usize)] = &[
    ("Flame Rounds", 0xdb5a),
    ("Enhanced Rounds", 0xdb72),
    ("Flash Rounds", 0xdb8a),
    ("Thunder Rounds", 0xdba2),
    ("Acid Rounds", 0xdbba),
    ("Poison Rounds", 0xdbd2),
];

pub const MAX_STACK: i64 = 999;

/// The crafting materials the "Max" button of the Materials list raises.
pub const MATERIAL_NAMES: &[&str] = &{
    let mut names = [""; MATERIALS.len()];
    let mut i = 0;
    while i < names.len() {
        names[i] = MATERIALS[i].0;
        i += 1;
    }
    names
};

pub fn looks(d: &[u8]) -> bool {
    // The wrapper's plain data starts with the counts 6, 23, 20, 21.
    d.len() == LEN && d.starts_with(&[6, 0, 0, 0, 0x17, 0, 0, 0, 0x14, 0, 0, 0, 0x15, 0, 0, 0])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Like a Dragon: Ishin! save").into());
    }
    let mut b = Builder::new(d);
    for (name, at) in EXPERIENCE {
        b.ranged(&["Style experience", name], at, Kind::U32, 0, OPEN);
    }
    for (name, at) in ORBS {
        b.ranged(&["Orbs", name], at, Kind::U8, 0, OPEN);
    }
    for (group, items) in [("Food", FOOD), ("Seafood", SEAFOOD), ("Materials", MATERIALS)] {
        for &(name, at) in items {
            b.ranged(&[group, name], at, Kind::U16, 0, MAX_STACK);
        }
    }
    for &(name, at) in VALUABLES {
        b.ranged(&["Valuables", name], at, Kind::U32, 0, OPEN);
    }
    for &(name, at) in AMMO {
        b.ranged(&["Ammo", name], at, Kind::U8, 0, OPEN);
    }
    Ok(b.finish(KIND, Checksum::None).with_note(
        crate::i18n::tx("Food, seafood and crafting materials (up to 999 each), the valuables (virtue, tokens, tickets), ammunition, style experience and training orbs. The wrapper's checksum is rewritten."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[..16].copy_from_slice(&[6, 0, 0, 0, 0x17, 0, 0, 0, 0x14, 0, 0, 0, 0x15, 0, 0, 0]);
        d
    }

    #[test]
    fn stacks_and_wallet() {
        let mut d = image();
        let (_, at) = MATERIALS[0];
        d[at..at + 2].copy_from_slice(&12u16.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        let p = format!("/Materials/{}", MATERIALS[0].0);
        assert_eq!(doc.view.pointer(&p).unwrap(), 12);
        doc.set(&p, serde_json::Value::from(999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u16::from_le_bytes([out[at], out[at + 1]]), 999);
        assert!(doc.set(&p, serde_json::Value::from(1000)).is_err());
    }

    #[test]
    fn rejects_other_images() {
        assert!(!looks(&vec![0u8; LEN]));
        assert!(!looks(&image()[..1000]));
    }

    /// Each group's records follow each other every 0x18 bytes from its first item to its last.
    #[test]
    fn groups_are_whole() {
        for (items, first, last) in [
            (FOOD, ("Cucumber", 0x1265a), ("Out-of-season Plum", 0x128ca)),
            (SEAFOOD, ("Crawfish", 0x1295a), ("Oarfish", 0x12bfa)),
            (MATERIALS, ("Iron Scrap", 0x12dda), ("Square Seal: Kiwami", 0x13cda)),
            (AMMO, ("Flame Rounds", 0xdb5a), ("Poison Rounds", 0xdbd2)),
        ] {
            assert_eq!((items[0], items[items.len() - 1]), (first, last));
            assert!(items.windows(2).all(|w| w[1].1 - w[0].1 == 0x18));
        }
    }

    #[test]
    fn offsets_inside_the_image() {
        for &(_, at) in FOOD.iter().chain(SEAFOOD).chain(MATERIALS).chain(VALUABLES).chain(AMMO) {
            assert!(at + 4 <= LEN);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("image", &image(), 30);
    }
}
