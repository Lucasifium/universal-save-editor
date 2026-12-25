//! NieR Replicant ver.1.22474487139... (`GAMEDATA`, 295,424 bytes): a 33,120-byte header and
//! seven 37,472-byte save slots (0-2 NieR, 3-5 Kaine, 6 the saved ending D). A slot's last
//! checksum is the plain byte sum of its first 3,104 bytes, stored as a u32 at slot offset
//! 37,456.
//!
//! The slot layout (health, magic, level, experience, money, weapon levels, item counts) and
//! the item names are as published by nier_replicant (dskrypa, MIT), which credits Acurisu's
//! NieR-Replicant editor for most of the field decoding; the code is a new implementation.

use super::bytes::le32;
use super::fields::{Builder, Choices, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "NieR Replicant save";
const SIZE: usize = 295_424;
const HEAD: usize = 33_120;
const SLOT: usize = 37_472;
const SUM_LEN: usize = 3_104;
const SUM_AT: usize = 37_456;

const RECOVERY: &[(&str, usize)] = &[("Medicinal Herb", 192), ("Health Salve", 193), ("Recovery Potion", 194), ("Strength Drop", 213), ("Strength Capsule", 214), ("Magic Drop", 215), ("Magic Capsule", 216), ("Defense Drop", 217), ("Defense Capsule", 218), ("Spirit Drop", 219), ("Spirit Capsule", 220), ("Antidotal Weed", 223), ("Smelling Salts", 225)];

const MATERIALS: &[(&str, usize)] = &[("Aquatic Plant", 323), ("Deadwood", 324), ("Rusty Bucket", 325), ("Empty Can", 326), ("Gold Ore", 330), ("Silver Ore", 331), ("Copper Ore", 332), ("Iron Ore", 333), ("Crystal", 334), ("Pyrite", 335), ("Moldavite", 336), ("Meteorite", 337), ("Amber", 338), ("Fluorite", 339), ("Clay", 340), ("Berries", 345), ("Royal Fern", 346), ("Tree Branch", 347), ("Log", 348), ("Natural Rubber", 349), ("Ivy", 350), ("Lichen", 351), ("Mushroom", 352), ("Sap", 353), ("Mutton", 359), ("Boar Meat", 360), ("Wool", 361), ("Boar Hide", 362), ("Wolf Hide", 363), ("Wolf Fang", 364), ("Giant Spider Silk", 365), ("Bat Fang", 366), ("Bat Wing", 367), ("Goat Meat", 368), ("Goat Hide", 369), ("Venison", 370), ("Rainbow Spider Silk", 371), ("Boar Liver", 372), ("Scorpion Claw", 373), ("Scorpion Tail", 374), ("Dented Metal Board", 375), ("Stripped Bolt", 376), ("Broken Lens", 377), ("Severed Cable", 378), ("Broken Arm", 379), ("Broken Antenna", 380), ("Broken Motor", 381), ("Broken Battery", 382), ("Mysterious Switch", 383), ("Large Gear", 384), ("Titanium Alloy", 385), ("Memory Alloy", 386), ("Rusted Clump", 387), ("Machine Oil", 388), ("Forlorn Necklace", 393), ("Twisted Ring", 394), ("Broken Earring", 395), ("Pretty Choker", 396), ("Metal Piercing", 397), ("Subdued Bracelet", 398), ("Technical Guide", 399), ("Grubby Book", 400), ("Thick Dictionary", 401), ("Closed Book", 402), ("Used Coloring Book", 403), ("Old Schoolbook", 404), ("Dirty Bag", 405), ("Flashy Hat", 406), ("Leather Gloves", 407), ("Silk Handkerchief", 408), ("Leather Boots", 409), ("Complex Machine", 410), ("Elaborate Machine", 411), ("Simple Machine", 412), ("Stopped Clock", 413), ("Broken Wristwatch", 414), ("Rusty Kitchen Knife", 415), ("Broken Saw", 416), ("Dented Metal Bat", 417), ("Shell", 419), ("Gastropod", 420), ("Bivalve", 421), ("Seaweed", 422), ("Empty Bottle", 423), ("Driftwood", 424), ("Pearl", 425), ("Black Pearl", 426), ("Crab", 427), ("Starfish", 428), ("Sea Turtle Egg", 434), ("Broken Pottery", 435), ("Desert Rose", 436), ("Giant Egg", 437), ("Damascus Steel", 438), ("Eagle Egg", 439), ("Chicken Egg", 440), ("Mouse Tail", 442), ("Lizard Tail", 443), ("Deer Antler", 447)];

/// One byte each: the upgrade level minus one, or `NOT_OWNED`.
const WEAPONS: &[(&str, usize)] = &[("Nameless Blade", 1196), ("Phoenix Dagger", 1197), ("Beastbain", 1198), ("Labyrinth's Whisper", 1199), ("Fool's Embrace", 1200), ("Ancient Overlord", 1201), ("Rebirth", 1202), ("Earth Wyrm's Claw", 1203), ("Nirvana Dagger", 1204), ("Moonrise", 1205), ("Blade of Treachery", 1206), ("Lily-Leaf Sword", 1207), ("Faith", 1208), ("Iron Pipe", 1209), ("Kainé's Sword", 1210), ("Virtuous Contract", 1211), ("Cruel Oath", 1212), ("Kusanagi", 1216), ("Phoenix Sword", 1217), ("Beastlord", 1218), ("Labyrinth's Song", 1219), ("Fool's Lament", 1220), ("Fang of the Twins", 1221), ("Axe of Beheading", 1222), ("Vile Axe", 1223), ("Iron Will", 1224), ("Virtuous Treaty", 1225), ("Transience", 1236), ("Phoenix Spear", 1237), ("Beastcurse", 1238), ("Labyrinth's Shout", 1239), ("Fool's Accord", 1240), ("The Devil Queen", 1241), ("Sunrise", 1242), ("Spear of the Usurper", 1243), ("Dragoon Lance", 1244), ("Captain's Holy Spear", 1245), ("Virtuous Dignity", 1246)];
const NOT_OWNED: u64 = 255;
const LEVELS: [&str; 4] = ["Level 1", "Level 2", "Level 3", "Level 4"];

/// Fertilizers, seeds and what grows from them.
const CULTIVATION: &[(&str, usize)] = &[("Speed Fertilizer", 233), ("Flowering Fertilizer", 234), ("Bounty Fertilizer", 235), ("Pumpkin Seed", 238), ("Watermelon Seed", 239), ("Melon Seed", 240), ("Gourd Seed", 241), ("Tomato Seed", 242), ("Eggplant Seed", 243), ("Bell Pepper Seed", 244), ("Bean Seed", 245), ("Wheat Seedling", 246), ("Rice Plant Seedling", 247), ("Dahlia Bulb", 248), ("Tulip Bulb", 249), ("Freesia Bulb", 250), ("Red Moonflower Seed", 251), ("Gold Moonflower Seed", 252), ("Peach Moonflower Seed", 253), ("Pink Moonflower Seed", 254), ("Blue Moonflower Seed", 255), ("Indigo Moonflower Seed", 256), ("White Moonflower Seed", 257), ("Pumpkin", 263), ("Watermelon", 264), ("Melon", 265), ("Gourd", 266), ("Tomato", 267), ("Eggplant", 268), ("Bell Pepper", 269), ("Beans", 270), ("Wheat", 271), ("Rice", 272), ("Dahlia", 273), ("Tulip", 274), ("Freesia", 275), ("Red Moonflower", 276), ("Gold Moonflower", 277), ("Peach Moonflower", 278), ("Pink Moonflower", 279), ("Blue Moonflower", 280), ("Indigo Moonflower", 281), ("White Moonflower", 282)];

const FISHING: &[(&str, usize)] = &[("Lugworm", 293), ("Earthworm", 294), ("Lure", 295), ("Sardine", 303), ("Carp", 304), ("Blowfish", 305), ("Bream", 306), ("Shark", 307), ("Blue Marlin", 308), ("Dunkleosteus", 309), ("Rainbow Trout", 310), ("Black Bass", 311), ("Giant Catfish", 312), ("Royal Fish", 313), ("Hyneria", 314), ("Sandfish", 315), ("Rhizodont", 316), ("Shaman Fish", 317)];

/// The most of each recovery item and each bait the game carries.
const RECOVERY_MOST: i64 = 10;
const BAIT_MOST: i64 = 20;
const BAIT: [&str; 3] = ["Lugworm", "Earthworm", "Lure"];

fn sum_ok(d: &[u8], slot: usize) -> bool {
    let b = HEAD + slot * SLOT;
    let s: u32 = d[b..b + SUM_LEN].iter().map(|&x| u32::from(x)).sum();
    d[b + SUM_AT..b + SUM_AT + 4] == s.to_le_bytes()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && (0..7).all(|i| le32(d, HEAD + i * SLOT) == 200 && sum_ok(d, i))
}

/// Writes the checksum of every slot that was touched.
fn fix(d: &mut Vec<u8>, touched: &[usize]) {
    for slot in 0..7 {
        let b = HEAD + slot * SLOT;
        if touched.iter().any(|&t| t >= b && t < b + SLOT) {
            let s: u32 = d[b..b + SUM_LEN].iter().map(|&x| u32::from(x)).sum();
            d[b + SUM_AT..b + SUM_AT + 4].copy_from_slice(&s.to_le_bytes());
        }
    }
}

const SLOTS: [&str; 7] = ["NieR 1", "NieR 2", "NieR 3", "Kaine 1", "Kaine 2", "Kaine 3", "NieR (after ending D)"];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a NieR Replicant save".into());
    }
    let mut b = Builder::new(d);
    let steps: Vec<(String, u64)> = LEVELS.iter().zip(0..).map(|(n, v)| (n.to_string(), v)).collect();
    let levels = Choices::new(&steps);
    let levels_or_none = Choices::new(&[vec![("Not owned".to_string(), NOT_OWNED)], steps].concat());
    for (i, name) in SLOTS.iter().enumerate() {
        let o = HEAD + i * SLOT;
        let used = le32(d, o + 76) > 0 || le32(d, o + 112) > 0 || le32(d, o + 188) > 0 || le32(d, o + 100) > 0;
        if !used {
            continue;
        }
        b.ranged(&[name, "Health"], o + 76, Kind::I32, 1, 9_999_999);
        b.ranged(&[name, "Health (Kaine)"], o + 80, Kind::I32, 1, 9_999_999);
        b.ranged(&[name, "Health (Emil)"], o + 84, Kind::I32, 1, 9_999_999);
        b.ranged(&[name, "Magic"], o + 88, Kind::F32, 0, 999);
        b.ranged(&[name, "Level (shown level minus one)"], o + 100, Kind::I32, 0, 98);
        b.ranged(&[name, "Experience"], o + 112, Kind::I32, 0, 99_999_999);
        // Like health, these come in threes: NieR's (above), Kaine's and Emil's.
        b.ranged(&[name, "Level (Kaine, shown level minus one)"], o + 104, Kind::I32, 0, 98);
        b.ranged(&[name, "Experience (Kaine)"], o + 116, Kind::I32, 0, 99_999_999);
        b.ranged(&[name, "Level (Emil, shown level minus one)"], o + 108, Kind::I32, 0, 98);
        b.ranged(&[name, "Experience (Emil)"], o + 120, Kind::I32, 0, 99_999_999);
        b.ranged(&[name, "Money"], o + 188, Kind::I32, 0, 999_999_999);
        for (item, at) in RECOVERY {
            b.ranged(&[name, "Recovery items", item], o + at, Kind::U8, 0, RECOVERY_MOST);
        }
        for (item, at) in MATERIALS {
            b.ranged(&[name, "Materials", item], o + at, Kind::U8, 0, 99);
        }
        for (weapon, at) in WEAPONS {
            // A weapon in hand can't be taken away, so an owned one only changes level.
            let owned = d[o + at] != NOT_OWNED as u8;
            b.pick_from(&[name, "Weapons", weapon], o + at, Kind::U8, if owned { &levels } else { &levels_or_none });
        }
        for (item, at) in CULTIVATION {
            b.ranged(&[name, "Seeds and crops", item], o + at, Kind::U8, 0, 99);
        }
        for (item, at) in FISHING {
            b.ranged(&[name, "Bait and fish", item], o + at, Kind::U8, 0, if BAIT.contains(item) { BAIT_MOST } else { 99 });
        }
    }
    Ok(b.finish(KIND, Checksum::Touched(fix)).with_note(crate::i18n::tr("Close the game first. Slot checksums are written again on save. Level is stored one lower than the level the game shows.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        for i in 0..7 {
            let b = HEAD + i * SLOT;
            d[b..b + 4].copy_from_slice(&200u32.to_le_bytes());
            d[b + 76..b + 80].copy_from_slice(&500u32.to_le_bytes());
            d[b + 188..b + 192].copy_from_slice(&1000u32.to_le_bytes());
            let s: u32 = d[b..b + SUM_LEN].iter().map(|&x| u32::from(x)).sum();
            d[b + SUM_AT..b + SUM_AT + 4].copy_from_slice(&s.to_le_bytes());
        }
        d
    }

    #[test]
    fn edit_keeps_the_checksum_right() {
        let d = synthetic();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        t.set("/NieR 1/Money", serde_json::Value::from(5000)).unwrap();
        t.set("/NieR 1/Materials/Aquatic Plant", serde_json::Value::from(99)).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(le32(&out, HEAD + 188), 5000);
    }

    #[test]
    fn weapons_are_given_and_upgraded_but_not_taken_away() {
        let mut d = synthetic();
        d[HEAD + 1216] = 255;
        fix(&mut d, &[HEAD]);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view.pointer("/NieR 1/Weapons/Kusanagi").unwrap(), "Not owned");
        assert_eq!(t.view.pointer("/NieR 1/Weapons/Nameless Blade").unwrap(), "Level 1");
        t.set("/NieR 1/Weapons/Kusanagi", "Level 4".into()).unwrap();
        assert!(t.set("/NieR 1/Weapons/Nameless Blade", "Not owned".into()).is_err());
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!((out[HEAD + 1216], out[HEAD + 1196]), (3, 0));
    }
    #[test]
    fn kaine_has_a_level_of_her_own() {
        let mut t = parse(&synthetic()).unwrap();
        t.set("/Kaine 1/Level (Kaine, shown level minus one)", 29.into()).unwrap();
        t.set("/Kaine 1/Experience (Kaine)", 5000.into()).unwrap();
        let out = t.to_bytes().unwrap();
        let slot = HEAD + 3 * SLOT;
        assert!(looks(&out));
        assert_eq!((le32(&out, slot + 100), le32(&out, slot + 104), le32(&out, slot + 116)), (0, 29, 5000));
    }

    /// `REPLICANT_SAVES`: a folder of real saves; every weapon level and count is changed alone.
    #[test]
    #[ignore]
    fn real_saves_keep_everything_else() {
        let Ok(dir) = std::env::var("REPLICANT_SAVES") else { return };
        let mut n = 0;
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let Ok(d) = std::fs::read(f.path()) else { continue };
            let mut t = parse(&d).unwrap();
            assert!(t.to_bytes().unwrap() == d);
            let slot = SLOTS.iter().position(|s| t.view.get(*s).is_some()).unwrap();
            let base = HEAD + slot * SLOT;
            for (group, item, v) in [("Weapons", "Kusanagi", serde_json::json!("Level 4")), ("Seeds and crops", "Rice", 99.into()), ("Bait and fish", "Lure", 20.into())] {
                t.set(&format!("/{}/{group}/{item}", SLOTS[slot]), v).unwrap();
            }
            let out = t.to_bytes().unwrap();
            assert!(looks(&out));
            let changed: Vec<usize> = (0..d.len()).filter(|&i| d[i] != out[i]).map(|i| i - base).collect();
            assert!(changed.iter().all(|i| [272, 295, 1216].contains(i) || (SUM_AT..SUM_AT + 4).contains(i)), "{changed:?}");
            n += 1;
        }
        assert!(n > 0);
        println!("{n} saves");
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
