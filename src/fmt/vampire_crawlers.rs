//! Vampire Crawlers `SaveProfile0.save` and `SettingsData.save`: JSON with the version, a checksum
//! and the data. The checksum is the SHA-1 of the data as the game writes it on its own (two
//! spaces less in front of each line, Windows line ends), in Base64.
//!
//! What the values are and their limits: inventory-crawler (Slydee23, MIT).

use super::jsondoc::{Builder, Field};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashSet;

pub const KIND: &str = "Vampire Crawlers save";

/// The file around the data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Around {
    /// Up to the checksum's first letter.
    head: String,
    /// From behind its last one to the data.
    middle: String,
    tail: String,
}

fn sum(data: &str) -> String {
    use sha1::{Digest, Sha1};
    let text = data.replace("\r\n", "\n").replace('\n', "\r\n");
    base64::engine::general_purpose::STANDARD.encode(Sha1::digest(text.as_bytes()))
}

pub fn open(d: &[u8]) -> Option<(Around, Vec<u8>)> {
    if d.first() != Some(&b'{') {
        return None;
    }
    let start = d.get(..d.len().min(200)).map(String::from_utf8_lossy)?;
    if !start.contains("\"Checksum\": \"") || !start.contains("\"Data\": {") {
        return None;
    }
    let text = std::str::from_utf8(d).ok()?;
    let from = text.find("\"Checksum\": \"")? + 13;
    let to = from + text[from..].find('"')?;
    let data = to + text[to..].find("\"Data\": {")? + 8;
    let end = text.rfind('}')?;
    let end = end - (text.get(data..end)?.len() - text[data..end].trim_end().len());
    let inner = text[data..end].replace("\n  ", "\n");
    if sum(&inner) != text[from..to] || indented(&inner) != text[data..end] {
        return None;
    }
    Some((Around { head: text[..from].into(), middle: text[to..data].into(), tail: text[end..].into() }, inner.into_bytes()))
}

fn indented(data: &str) -> String {
    data.replace('\n', "\n  ")
}

pub fn pack(data: &[u8], around: &Around) -> Result<Vec<u8>, String> {
    let data = std::str::from_utf8(data).map_err(|_| "this save isn't UTF-8 text")?;
    Ok([&around.head, &sum(data), &around.middle, &indented(data), &around.tail].map(|s| s.as_str()).concat().into_bytes())
}

/// Id, name and highest level.
const POWER_UPS: &[(&str, &str, i64)] = &[
    ("PowerUp_Amount", "Amount", 3),
    ("PowerUp_Area", "Area", 5),
    ("PowerUp_Armor", "Armor", 3),
    ("PowerUp_Banish", "Banish", 5),
    ("PowerUp_CharacterSlot", "Crawler Slot", 2),
    ("PowerUp_Cooldown", "Cooldown", 2),
    ("PowerUp_Curse", "Curse", 5),
    ("PowerUp_Duration", "Duration", 5),
    ("PowerUp_Greed", "Greed", 4),
    ("PowerUp_Growth", "Growth", 5),
    ("PowerUp_Luck", "Luck", 5),
    ("PowerUp_Magnet", "Magnet", 1),
    ("PowerUp_MaxHealth", "Max Health", 5),
    ("PowerUp_Might", "Might", 5),
    ("PowerUp_Recovery", "Recovery", 3),
    ("PowerUp_Reroll", "Reroll", 5),
    ("PowerUp_Revival", "Revival", 1),
    ("PowerUp_Skip", "Skip", 5),
    ("PowerUp_Speed", "Deal Count", 2),
];

/// Id, name and what unlocks the character.
const CRAWLERS: &[(&str, &str, &str)] = &[
    ("FCC_Antonio", "Antonio Belpaese", "SimpleAchievement_Character_Antonio"),
    ("FCC_Imelda", "Imelda Belpaese", "DungeonAchievement_Inn"),
    ("FCC_Pasqualina", "Pasqualina Belpaese", "DungeonAchievement_Character_Pasqualina"),
    ("FCC_Gennaro", "Gennaro Belpaese", "MetricAchievement_Character_Gennaro"),
    ("FCC_Arca", "Arca Ladonna", "MetricAchievement_Character_Arca"),
    ("FCC_Porta", "Porta Ladonna", "MetricAchievement_Character_Porta"),
    ("FCC_Lama", "Lama Ladonna", "EndRunAchievement_Character_Lama"),
    ("FCC_Poe", "Poe Ratcho", "MetricAchievement_Character_Poe"),
    ("FCC_Dommario", "Dommario", "MetricAchievement_Character_Dommario"),
    ("FCC_Krochi", "Krochi Freetto", "MetricAchievement_Character_Krochi"),
    ("FCC_Pugnala", "Pugnala Provola", "SimpleAchievement_Character_Pugnala"),
    ("FCC_Poppea", "Poppea Pecorina", "SimpleAchievement_Character_Poppea"),
    ("FCC_Concetta", "Concetta Caciotta", "SimpleAchievement_Character_Concetta"),
    ("FCC_Cavallo", "Yatta Cavallo", "MetricAchievement_Character_Cavallo"),
    ("FCC_OSole", "O'Sole Meeo", "MetricAchievement_Character_OSole"),
    ("FCC_Mortaccio", "Mortaccio", "MetricAchievement_Character_Mortuccio"),
    ("FCC_Ramba", "Bianca Ramba", "MetricAchievement_Character_Ramba"),
    ("FCC_Clerici", "Suor Clerici", "MetricAchievement_Character_Clerici"),
    ("FCC_Giovanna", "Giovanna Grana", "SimpleAchievement_Character_Giovanna"),
    ("FCC_Christine", "Christine Davain", "MetricAchievement_Character_Christine"),
    ("FCC_Gallo", "Gallo", "DungeonAchievement_Character_Gallo"),
    ("FCC_MissingNo", "MissingN0", "SimpleAchievement_Character_MissingNo"),
    ("FCC_Ambrojoe", "Sir Ambrojoe", "MetricAchievement_Ambrojoe"),
    ("FCC_Leda", "Leda", "MetricAchievement_Character_Leda"),
    ("FCC_BigTroubler", "Big Troubler", "SimpleAchievement_Character_BigTroubler"),
];

/// Id, name and the most gem slots.
const CARDS: &[(&str, &str, i64)] = &[
    ("Card_A_0_Bone", "Bone", 2),
    ("Card_A_0_CherryBomb", "Cherry Bomb", 2),
    ("Card_A_0_Cross", "Cross", 3),
    ("Card_A_0_Garlic", "Garlic", 2),
    ("Card_A_0_GorgeousMoon", "Gorgeous Moon", 3),
    ("Card_A_0_Knife", "Knife", 2),
    ("Card_A_0_Whip", "Whip", 2),
    ("Card_A_1_FireWand", "Fire Wand", 2),
    ("Card_A_1_GattiAmari", "Gatti Amari", 2),
    ("Card_A_1_KingBible", "King Bible", 2),
    ("Card_A_1_MagicWand", "Magic Wand", 2),
    ("Card_A_1_Runetracer", "Runetracer", 2),
    ("Card_A_1_SoulEater", "Soul Eater", 3),
    ("Card_A_1_UnearthlyBolt", "Unearthly Bolt", 3),
    ("Card_A_2_BloodyTear", "Bloody Tear", 3),
    ("Card_A_2_Carrello", "Carrello", 3),
    ("Card_A_2_CelestialDusting", "Celestial Dusting", 3),
    ("Card_A_2_EightTheSparrow", "Eight the Sparrow", 3),
    ("Card_A_2_GlassFandango", "Glass Fandango", 3),
    ("Card_A_2_HolyWand", "Holy Wand", 3),
    ("Card_A_2_LaRobba", "La Robba", 3),
    ("Card_A_2_LightningRing", "Lightning Ring", 3),
    ("Card_A_2_UnholyVespers", "Unholy Vespers", 3),
    ("Card_A_2_ValkyrieTurner", "Valkyrie Turner", 3),
    ("Card_A_2_ViciousHunger", "Vicious Hunger", 3),
    ("Card_A_3_Axe", "Axe", 3),
    ("Card_A_3_DeathSpiral", "Death Spiral", 3),
    ("Card_A_3_HeavenSword", "Heaven Sword", 3),
    ("Card_A_3_HellFire", "Hell Fire", 3),
    ("Card_A_3_NoFuture", "No Future", 3),
    ("Card_A_3_SantaWater", "Santa Water", 3),
    ("Card_A_3_ShadowPinion", "Shadow Pinion", 3),
    ("Card_A_3_ThousandEdge", "Thousand Edge", 3),
    ("Card_A_3_VentoSacro", "Vento Sacro", 3),
    ("Card_A_4_Fuwalafuwaloo", "Fuwalafuwaloo", 3),
    ("Card_A_4_LaBorra", "La Borra", 3),
    ("Card_A_4_Pentagram", "Pentagram", 3),
    ("Card_A_4_PhieraDerTuphello", "Phiera der Tuphello", 3),
    ("Card_A_4_Phieraggi", "Phieraggi", 3),
    ("Card_A_4_SpiritDisturbance", "Spirit Disturbance", 2),
    ("Card_A_4_Thunderloop", "Thunderloop", 3),
    ("Card_A_5_Peachone", "Peachone", 3),
    ("Card_A_5_Vandalier", "Vandalier", 3),
    ("Card_A_6_EbonyWings", "Ebony Wings", 3),
    ("Card_B_0_EmptyTome", "Empty Tome", 1),
    ("Card_B_1_EmptyTome", "Light Tome", 2),
    ("Card_B_2_EmptyTome", "Weighty Tome", 3),
    ("Card_B_3_EmptyTome", "Ancient Tome", 3),
    ("Card_D_0_Armor", "Armor (0 mana)", 1),
    ("Card_D_1_Armor", "Armor (1 mana)", 2),
    ("Card_D_2_Armor", "Armor (2 mana)", 2),
    ("Card_D_3_Armor", "Armor (3 mana)", 3),
    ("Card_D_3_ClockLancet", "Clock Lancet", 3),
    ("Card_D_6_InfiniteCorridor", "Infinite Corridor", 3),
    ("Card_E_BagOfCoins", "Bag of Coins", 1),
    ("Card_E_CloverPetal", "Clover Petal", 1),
    ("Card_E_CoinCard", "Coin Card", 1),
    ("Card_E_CoinPurse", "Coin Purse", 1),
    ("Card_E_LargeBagOfCoins", "Large Bag of Coins", 1),
    ("Card_E_LittleClover", "Little Clover", 1),
    ("Card_E_Orologion", "Orologion", 1),
    ("Card_E_Rosary", "Rosary", 1),
    ("Card_E_Vacuum", "Vacuum", 1),
    ("Card_M_0_Wings", "Wings", 3),
    ("Card_M_3_SongOfMana", "Song of Mana", 3),
    ("Card_M_5_Mannajja", "Mannajja", 3),
    ("Card_S_0_Candelabrador", "Candelabrador (0 mana)", 2),
    ("Card_S_0_Crown", "Crown (0 mana)", 1),
    ("Card_S_0_HollowHeart", "Hollow Heart (0 mana)", 1),
    ("Card_S_0_Pummarola", "Pummarola (0 mana)", 1),
    ("Card_S_0_SkullOManic", "Skull O'Maniac", 2),
    ("Card_S_0_Spinach", "Spinach (0 mana)", 1),
    ("Card_S_0_StoneMask", "Stone Mask (0 mana)", 1),
    ("Card_S_1_Attractorb", "Attractorb (1 mana)", 2),
    ("Card_S_1_Candelabrador", "Candelabrador (1 mana)", 2),
    ("Card_S_1_Crown", "Crown (1 mana)", 2),
    ("Card_S_1_Duplicator", "Duplicator (1 mana)", 2),
    ("Card_S_1_HollowHeart", "Hollow Heart (1 mana)", 2),
    ("Card_S_1_Pummarola", "Pummarola (1 mana)", 2),
    ("Card_S_1_SpellBinder", "Spell Binder", 2),
    ("Card_S_1_Spinach", "Spinach (1 mana)", 2),
    ("Card_S_1_StoneMask", "Stone Mask (1 mana)", 2),
    ("Card_S_2_Attractorb", "Attractorb (2 mana)", 1),
    ("Card_S_2_Bracer", "Bracer", 2),
    ("Card_S_2_Candelabrador", "Candelabrador (2 mana)", 2),
    ("Card_S_2_Clover", "Clover", 2),
    ("Card_S_2_Crown", "Crown (2 mana)", 2),
    ("Card_S_2_Duplicator", "Duplicator (2 mana)", 2),
    ("Card_S_2_HollowHeart", "Hollow Heart (2 mana)", 2),
    ("Card_S_2_Pummarola", "Pummarola (2 mana)", 2),
    ("Card_S_2_Spinach", "Spinach (2 mana)", 3),
    ("Card_S_2_StoneMask", "Stone Mask (2 mana)", 1),
    ("Card_S_2_Tiramisu", "Tiramisu", 2),
    ("Card_S_KaromasMana", "Karoma's Mana", 1),
    ("Card_W_Bracelet", "Bracelet", 3),
    ("Card_W_Combo", "Combo", 3),
    ("Card_W_GoldRing", "Gold Ring", 2),
    ("Card_W_WildDefence", "Wild Defence", 3),
];

const PROGRESS: &str = "/ProgressionSaveData";
const LEVELS: &str = "PowerUpLevelsUnlocked";
const BOUGHT: &str = "CharactersPurchased";
const UNLOCKED: &str = "AchievementsUnlocked";
/// Where the tree lists the levels of the power-ups and the gem slots of the cards.
const UPGRADES: &str = "Upgrades";
const REST: &str = tx("Other values");
const SLOTS: &str = tx("Gem slots");
/// The most coins in public saves.
const COINS: i64 = 488_094;

pub fn looks(text: &str) -> bool {
    text.trim_start().starts_with('{') && text.contains("\"ProgressionSaveData\": {") && text.contains("\"PowerUpLevelsUnlocked\": [") && text.contains("\"CharactersPurchased\": [")
}

/// The place of `id` in a list of `Key` and `Value`.
fn place(file: &Value, list: &str, id: &str) -> Option<usize> {
    file.pointer(PROGRESS)?.get(list)?.as_array()?.iter().position(|e| e["Key"] == id)
}

pub fn parse(text: &str) -> Option<TreeDoc> {
    let mut b = Builder::new(text)?;
    let coins = b.num(&format!("{PROGRESS}/TotalCoins"))?;
    b.made(&["Progress", "Coins"], coins, Field::Int(0, COINS.max(coins)), "coins");
    let known = |b: &Builder, list: &str, id: &str| place(&b.file, list, id).is_some();
    for (id, name, most) in POWER_UPS {
        match place(&b.file, LEVELS, id) {
            Some(i) => b.int(&[UPGRADES, "Power-ups", name], &format!("{PROGRESS}/{LEVELS}/{i}/Value"), 0, *most),
            None if known(&b, "PowerUpEnabled", id) => b.made(&[UPGRADES, "Power-ups", name], 0, Field::Int(0, *most), format!("level {id}")),
            None => {}
        }
    }
    for (id, name, _) in CRAWLERS {
        let bought = place(&b.file, BOUGHT, id).is_some_and(|i| b.file.pointer(&format!("{PROGRESS}/{BOUGHT}/{i}/Value")) == Some(&Value::Bool(true)));
        if bought {
            b.info(&["Crawlers", name], true);
        } else if known(&b, "CardGemSlots", id) {
            b.made(&["Crawlers", name], false, Field::Flag, format!("crawler {id}"));
        }
    }
    for (id, name, most) in CARDS {
        if let Some(i) = place(&b.file, "CardGemSlots", id) {
            b.int(&[UPGRADES, SLOTS, name], &format!("{PROGRESS}/CardGemSlots/{i}/Value"), 0, *most);
        }
    }
    b.rest(REST, |p| p.ends_with("SaveData/TotalCoins") || p.starts_with("/ProgressionSaveData/CharactersPurchased/") || p.ends_with("/Key"));
    Some(b.finish(KIND, Some(post), None).with_advanced(vec![REST.into()]))
}

/// Sets `id` in a list of `Key` and `Value`, adding it when it isn't there.
fn put(file: &mut Value, list: &str, id: &str, v: Value) -> Result<(), String> {
    let at = place(file, list, id);
    let entries = file.pointer_mut(PROGRESS).and_then(|p| p.get_mut(list)).and_then(Value::as_array_mut).ok_or("This value isn't in the save any more")?;
    match at {
        Some(i) => entries[i]["Value"] = v,
        None => entries.push(json!({ "Key": id, "Value": v })),
    }
    Ok(())
}

fn post(file: &mut Value, view: &Value, tags: &HashSet<&str>) -> Result<(), String> {
    if tags.contains("coins") {
        for part in ["/ProgressionSaveData/TotalCoins", "/ProfileSaveData/TotalCoins"] {
            if let Some(v) = file.pointer_mut(part) {
                *v = view["Progress"]["Coins"].clone();
            }
        }
    }
    for (id, name, _) in POWER_UPS.iter().filter(|p| tags.contains(format!("level {}", p.0).as_str())) {
        let level = &view[UPGRADES]["Power-ups"][name];
        if level != 0 {
            put(file, LEVELS, id, level.clone())?;
        }
    }
    for (id, name, unlock) in CRAWLERS.iter().filter(|c| tags.contains(format!("crawler {}", c.0).as_str())) {
        if view["Crawlers"][name] == true {
            put(file, BOUGHT, id, true.into())?;
            // Without it the inn doesn't list the character.
            put(file, UNLOCKED, unlock, true.into())?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A made-up save, with the line ends of the computer (`true`) or phone version.
    pub(crate) fn save(windows: bool) -> Vec<u8> {
        let data = json!({
            "ProfileId": "SaveProfile0",
            "ProfileSaveData": { "TotalCoins": 40 },
            "ProgressionSaveData": {
                "TotalCoins": 40,
                "CharactersPurchased": [{ "Key": "FCC_Antonio", "Value": true }],
                "PowerUpLevelsUnlocked": [{ "Key": "PowerUp_Might", "Value": 2 }],
                "PowerUpEnabled": [{ "Key": "PowerUp_Might", "Value": true }, { "Key": "PowerUp_Greed", "Value": true }],
                "AchievementsUnlocked": [{ "Key": "SimpleAchievement_Character_Antonio", "Value": true }],
                "CardGemSlots": [{ "Key": "FCC_Antonio", "Value": 0 }, { "Key": "FCC_Poe", "Value": 0 }, { "Key": "Card_A_0_Knife", "Value": 1 }]
            },
            "MetricsSaveData": { "Damage": 1.5 }
        });
        let data = serde_json::to_string_pretty(&data).unwrap().replace("1.5", "28.0");
        let data = if windows { data.replace('\n', "\r\n") } else { data };
        let nl = if windows { "\r\n" } else { "\n" };
        format!("{{{nl}  \"Version\": 1,{nl}  \"Checksum\": \"{}\",{nl}  \"Data\": {}{nl}}}", sum(&data), indented(&data)).into_bytes()
    }

    #[test]
    fn the_checksum_is_the_same_for_both_line_ends() {
        let (a, b) = (save(true), save(false));
        let (around, data) = open(&a).unwrap();
        assert_eq!(pack(&data, &around).unwrap(), a);
        let (around, data) = open(&b).unwrap();
        assert_eq!(pack(&data, &around).unwrap(), b);
        let bad = String::from_utf8(a).unwrap().replace("\"TotalCoins\": 40", "\"TotalCoins\": 41");
        assert!(open(bad.as_bytes()).is_none());
    }

    #[test]
    fn edits_reach_every_copy_and_new_entries() {
        let raw = save(true);
        let mut d = crate::formats::decode(&raw);
        let crate::formats::Content::Tree(t) = &mut d.content else { panic!("not read") };
        assert_eq!(t.kind_name, KIND);
        t.set("/Progress/Coins", 5000.into()).unwrap();
        t.set("/Upgrades/Power-ups/Might", 5.into()).unwrap();
        assert!(t.set("/Upgrades/Power-ups/Might", 6.into()).is_err());
        t.set("/Upgrades/Power-ups/Greed", 1.into()).unwrap();
        t.set("/Crawlers/Poe Ratcho", true.into()).unwrap();
        t.set("/Upgrades/Gem slots/Knife", 2.into()).unwrap();
        assert!(!t.editable.contains_key("/Crawlers/Antonio Belpaese"));
        let view = t.view.clone();
        let out = crate::formats::encode(&d.layers, &d.content).unwrap();
        let (_, data) = open(&out).expect("the checksum is right");
        let text = String::from_utf8(data).unwrap();
        assert_eq!(text.matches("\"TotalCoins\": 5000").count(), 2);
        assert!(text.contains("28.0") && text.contains("MetricAchievement_Character_Poe"));
        let back = parse(&text).unwrap();
        for group in ["Progress", "Crawlers", UPGRADES] {
            assert_eq!(back.view[group], view[group]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SaveProfile0.save", &save(true), 300);
    }
}
