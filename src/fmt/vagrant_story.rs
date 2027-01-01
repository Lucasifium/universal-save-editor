//! Vagrant Story for the PlayStation: three 8 KiB blocks per save. From 0x184 on every byte has a
//! running key added to it; the number the key starts from is at 0x180. Under it are 92 pages of
//! 256 bytes, and the byte from 0x1A4 on for each page is the XOR of that page (its own page has
//! to come out as zero). Pieces of equipment are fixed-size records with their numbers inside.
//!
//! The layout and the item names follow the rood-reverse decompilation (CC0), checked against
//! public saves.

use super::fields::{Builder, Checksum, Choices, Kind, OPEN};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Vagrant Story save";

const SIZE: usize = 0x5C00;
const SEED: usize = 0x180;
const VERSION: usize = 0x18C;
const PAGE_SUMS: usize = 0x1A4;
const TIMES_CLEARED: usize = 0x200;
const PERSON: usize = 0x6C8;
const WEAPONS: usize = 0x7C8;
const SHIELDS: usize = 0x8C8;
const BLADES: usize = 0xA48;
const GRIPS: usize = 0xD08;
const ARMOR: usize = 0xE08;
const GEMS: usize = 0x1088;
const ITEMS: usize = 0x15C8;
const KILLS: usize = 0x1DC8;

/// The most of one item that fits in a place.
const STACK: i64 = 100;
const CONSUMABLES: std::ops::Range<usize> = 0x143..0x165;
const GRIMOIRES: std::ops::Range<usize> = 0x182..0x1C9;

const ENEMY_TYPES: [&str; 6] = ["Human", "Beast", "Undead", "Phantom", "Dragon", "Evil"];
const AFFINITIES: [&str; 7] = ["Physical", "Air", "Fire", "Earth", "Water", "Light", "Dark"];
/// In the order of the save: a weapon's category (1 for daggers to 10 for bare hands) modulo 10.
const WEAPON_KINDS: [&str; 10] = ["Bare hands", "Daggers", "Swords", "Great swords", "Axes and maces", "Great axes", "Staves", "Heavy maces", "Polearms", "Crossbows"];
const MATERIALS: [&str; 8] = ["", "Wood", "Leather", "Bronze", "Iron", "Hagane", "Silver", "Damascus"];

/// Every blade, grip, shield, piece of armor, accessory, gem and item by its number.
const ITEM_NAMES: [&str; 490] = ["", "Battle Knife", "Scramasax", "Dirk", "Throwing Knife", "Kudi", "Cinquedea", "Kris", "Hatchet", "Khukuri", "Baselard", "Stiletto", "Jamadhar", "Spatha", "Scimitar", "Rapier", "Short Sword", "Firangi", "Shamshir", "Falchion", "Shotel", "Khora", "Khopesh", "Wakizashi", "Rhomphaia", "Broad Sword", "Norse Sword", "Katana", "Executioner", "Claymore", "Schiavona", "Bastard Sword", "Nodachi", "Rune Blade", "Holy Win", "Hand Axe", "Battle Axe", "Francisca", "Tabarzin", "Chamkaq", "Tabar", "Bullova", "Crescent", "Goblin Club", "Spiked Club", "Ball Mace", "Footman's Mace", "Morning Star", "War Hammer", "Bec de Corbin", "War Maul", "Guisarme", "Large Crescent", "Sabre Halberd", "Balbriggan", "Double Blade", "Halberd", "Wizard Staff", "Clergy Rod", "Summoner Baton", "Shamanic Staff", "Bishop's Crosier", "Sage's Cane", "Langdebeve", "Sabre Mace", "Footman's Mace", "Gloomwing", "Mjolnir", "Griever", "Destroyer", "Hand of Light", "Spear", "Glaive", "Scorpion", "Corcesca", "Trident", "Awl Pike", "Boar Spear", "Fauchard", "Voulge", "Pole Axe", "Bardysh", "Brandestoc", "Gastraph Bow", "Light Crossbow", "Target Bow", "Windlass", "Cranequin", "Lug Crossbow", "Siege Bow", "Arbalest", "", "", "", "", "", "Short Hilt", "Swept Hilt", "Cross Guard", "Knuckle Guard", "Counter Guard", "Side Ring", "Power Palm", "Murderer's Hilt", "Spiral Hilt", "Wooden Grip", "Sand Face", "Czekan Type", "Sarissa Grip", "Gendarme", "Heavy Grip", "Runkasyle", "Bhuj Type", "Grimoire Grip", "Elephant", "Wooden Pole", "Spiculum Pole", "Winged Pole", "Framea Pole", "Ahlspies", "Spiral Pole", "Simple Bolt", "Steel Bolt", "Javelin Bolt", "Falarica Bolt", "Stone Bullet", "Sonic Bullet", "Buckler", "Pelta Shield", "Targe", "Quad Shield", "Circle Shield", "Tower Shield", "Spiked Shield", "Round Shield", "Kite Shield", "Casserole Shield", "Heater Shield", "Oval Shield", "Knight Shield", "Hoplite Shield", "Jazeraint Shield", "Dread Shield", "Bandana", "Bear Mask", "Wizard Hat", "Bone Helm", "Chain Coif", "Spangenhelm", "Cabasset", "Sallet", "Barbut", "Basinet", "Armet", "Close Helm", "Burgonet", "Hoplite Helm", "Jazeraint Helm", "Dread Helm", "Jerkin", "Hauberk", "Wizard Robe", "Cuirass", "Banded Mail", "Ring Mail", "Chain Mail", "Breastplate", "Segmentata", "Scale Armor", "Brigandine", "Plate Mail", "Fluted Armor", "Hoplite Armor", "Jazeraint Armor", "Dread Armor", "Sandals", "Boots", "Long Boots", "Cuisse", "Light Greave", "Ring Leggings", "Chain Leggings", "Fusskampf", "Poleyn", "Jambeau", "Missaglia", "Plate Leggings", "Fluted Leggings", "Hoplite Leggings", "Jazeraint Leggings", "Dread Leggings", "Bandage", "Leather Glove", "Reinforced Glove", "Knuckles", "Ring Sleeve", "Chain Sleeve", "Gauntlet", "Vambrace", "Plate Glove", "Rondanche", "Tilt Glove", "Freiturnier", "Fluted Glove", "Hoplite Glove", "Jazeraint Glove", "Dread Glove", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Rood Necklace", "Rune Earrings", "Lionhead", "Rusted Nails", "Sylphid Ring", "Marduk", "Salamander Ring", "Tamulis Tongue", "Gnome Bracelet", "Palolo's Ring", "Undine Bracelet", "Talian Ring", "Agrias's Balm", "Kadesh Ring", "Agrippa's Choker", "Diadra's Earring", "Titan's Ring", "Lau Fei's Armlet", "Swan Song", "Pushpaka", "Edgar's Earrings", "Cross Choker", "Ghost Hound", "Beaded Anklet", "Dragonhead", "Faufnir's Tear", "Agaless Chain", "Balam Ring", "Nimje Coif", "Morgan's Nails", "Marlene's Ring", "Wood", "Leather", "Bronze", "Iron", "Hagane", "Silver", "Damascus", "Talos Feldspar", "Titan Malachite", "Sylphid Topaz", "Djinn Amber", "Salamander Ruby", "Ifrit Carnelian", "Gnome Emerald", "Dao Moonstone", "Undine Jasper", "Marid Aquamarine", "Angel Pearl", "Seraphim Diamond", "Morlock Jet", "Berial Blackpearl", "Haeralis", "Orlandu", "Orion", "Ogmius", "Iocus", "Balvus", "Trinity", "Beowulf", "Dragonite", "Sigguld", "Demonia", "Altema", "Polaris", "Basivalen", "Galerian", "Vedivier", "Berion", "Gervin", "Tertia", "Lancer", "Arturos", "Braveheart", "Hellraiser", "Nightkiller", "Manabreaker", "Powerfist", "Brainshield", "Speedster", "", "Silent Queen", "Dark Queen", "Death Queen", "White Queen", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Cure Root", "Cure Bulb", "Cure Tonic", "Cure Potion", "Mana Root", "Mana Bulb", "Mana Tonic", "Mana Potion", "Vera Root", "Vera Bulb", "Vera Tonic", "Vera Potion", "Acolyte's Nostrum", "Saint's Nostrum", "Alchemist's Reagent", "Sorcerer's Reagent", "Yggdrasil's Tears", "Faerie Chortle", "Spirit Orison", "Angelic Paean", "Panacea", "Snowfly Draught", "Faerie Wing", "Elixir of Kings", "Elixir of Sages", "Elixir of Dragoons", "Elixir of Queens", "Elixir of Mages", "Valens", "Prudens", "Volare", "Audentia", "Virtus", "Eye of Argon", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Grimoire Zephyr", "Grimoire Teslae", "Grimoire Incendie", "Grimoire Terre", "Grimoire Glace", "Grimoire Lux", "Grimoire Patir", "Grimoire Exsorcer", "Grimoire Banish", "Grimoire Demolir", "", "", "", "Grimoire Foudre", "", "", "", "Grimoire Flamme", "", "", "", "Grimoire Gaea", "", "", "", "Grimoire Avalanche", "", "", "", "Grimoire Radius", "", "", "", "Grimoire Meteore", "", "", "", "Grimoire Egout", "Grimoire Demance", "Grimoire Guerir", "Grimoire Mollesse", "Grimoire Antidote", "Grimoire Benir", "Grimoire Purifier", "Grimoire Vie", "Grimoire Intensite", "Grimoire Debile", "Grimoire Eclairer", "Grimoire Nuageux", "Grimoire Agilite", "Grimoire Tardif", "Grimoire Ameliorer", "Grimoire Deteriorer", "Grimoire Muet", "Grimoire Annuler", "Grimoire Paralysie", "Grimoire Venin", "Grimoire Fleau", "Grimoire Halte", "Grimoire Dissiper", "Grimoire Clef", "Grimoire Visible", "Grimoire Analyse", "Grimoire Sylphe", "Grimoire Salamandre", "Grimoire Gnome", "Grimoire Undine", "Grimoire Parebrise", "Grimoire Ignifuge", "Grimoire Rempart", "Grimoire Barrer", "", "Bronze Key", "Iron Key", "Silver Key", "Gold Key", "Platinum Key", "Steel Key", "Crimson Key", "Chest Key", "Chamomile Sigil", "Lily Sigil", "Tearose Sigil", "Clematis Sigil", "Hyacinth Sigil", "Fern Sigil", "Aster Sigil", "Eulelia Sigil", "Melissa Sigil", "Calla Sigil", "Laurel Sigil", "Acacia Sigil", "Palm Sigil", "Kalmia Sigil", "Colombine Sigil", "Anemone Sigil", "Verbena Sigil", "Schirra Sigil", "Marigold Sigil", "Azalea Sigil", "Tigertail Sigil", "Stock Sigil", "Cattleya Sigil", "Mandrake Sigil"];

/// Takes the running key off (or adds it) from the end of the seed on.
fn scramble(d: &mut [u8], add: bool) {
    let mut key = u32::from_le_bytes(d[SEED..SEED + 4].try_into().unwrap());
    for x in &mut d[SEED + 4..SIZE] {
        key = key.wrapping_mul(0x19660D);
        let k = (key >> 24) as u8;
        *x = if add { x.wrapping_add(k) } else { x.wrapping_sub(k) };
    }
}

fn page_xor(d: &[u8], page: usize) -> u8 {
    d[page * 256..][..256].iter().fold(0, |a, x| a ^ x)
}

fn pages_add_up(d: &[u8]) -> bool {
    (0..SIZE / 256).all(|p| page_xor(d, p) == if p == 1 { 0 } else { d[PAGE_SUMS + p] })
}

/// The plain bytes of a save.
fn plain(d: &[u8]) -> Option<Vec<u8>> {
    if !is_save(d, 3) || d[3] != 3 {
        return None;
    }
    let mut p = d.to_vec();
    scramble(&mut p, false);
    (p[VERSION..VERSION + 4] == 0x2000_0107u32.to_le_bytes() && pages_add_up(&p)).then_some(p)
}

pub fn looks_like(d: &[u8]) -> bool {
    plain(d).is_some()
}

fn u16_at(d: &[u8], at: usize) -> usize {
    u16::from_le_bytes([d[at], d[at + 1]]) as usize
}

fn item_name(id: usize) -> &'static str {
    ITEM_NAMES.get(id).copied().unwrap_or("")
}

/// The name the player gave a weapon; None when it has letters of the Japanese game.
fn weapon_name(raw: &[u8]) -> Option<String> {
    let mut out = String::new();
    for &c in raw.iter().take_while(|&&c| c != 0xE7) {
        out.push(match c {
            0..=9 => (b'0' + c) as char,
            0x0A..=0x23 => (b'A' + c - 0x0A) as char,
            0x24..=0x3D => (b'a' + c - 0x24) as char,
            0x8F => ' ',
            _ => return None,
        });
    }
    (!out.is_empty()).then_some(out)
}

/// Hands out names for pieces of equipment, numbering the ones that come up again.
#[derive(Default)]
struct Labels(std::collections::HashMap<&'static str, usize>);

impl Labels {
    fn next(&mut self, id: usize) -> Option<String> {
        let name = item_name(id);
        if name.is_empty() {
            return None;
        }
        let n = self.0.entry(name).or_default();
        *n += 1;
        Some(if *n == 1 { name.to_string() } else { format!("{name} ({n})") })
    }
}

/// Strength, intelligence and agility of a piece.
fn stats(b: &mut Builder, path: [&str; 2], at: usize) {
    for (k, name) in ["Strength", "Intelligence", "Agility"].iter().enumerate() {
        b.ranged(&[path[0], path[1], name], at + k, Kind::I8, -128, 127);
    }
}

/// How a piece does against each type of enemy, and its affinities.
fn traits(b: &mut Builder, label: &str, at: usize) {
    for (k, name) in ENEMY_TYPES.iter().enumerate() {
        b.ranged(&["Enemy types", label, name], at + k, Kind::I8, -100, 100);
    }
    for (k, name) in AFFINITIES.iter().enumerate() {
        b.ranged(&["Affinities", label, name], at + 8 + k, Kind::I8, -100, 100);
    }
}

/// Damage points (kept in hundredths) and phantom points, now and at most.
fn points(b: &mut Builder, path: [&str; 2], at: usize) {
    // A piece without a maximum has no points at all, so that one stays above zero.
    let least = i64::from(u16_at(b.d, at) > 0);
    for (off, name, kind, hi) in [(4, "DP", Kind::PartsU16(100), 655), (0, "Max DP", Kind::PartsU16(100), 655), (6, "PP", Kind::U16, 999), (2, "Max PP", Kind::U16, 999)] {
        b.ranged(&[path[0], path[1], name], at + off, kind, if off == 0 { least } else { 0 }, hi);
    }
}

fn material(b: &mut Builder, path: [&str; 2], at: usize) {
    if let Some(name) = MATERIALS.get(u16_at(b.d, at)).filter(|n| !n.is_empty()) {
        b.info(&[path[0], path[1], "Material"], *name);
    }
}

/// A shield or a piece of armor; accessories have no points of their own.
fn armor(b: &mut Builder, label: &str, at: usize) {
    let path = ["Armor", label];
    material(b, path, at + 0x24);
    if u16_at(b.d, at + 4) > 0 {
        points(b, path, at + 4);
    }
    stats(b, path, at + 0xD);
    traits(b, label, at + 0x14);
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = &plain(file).ok_or(problem!(OtherFile, "not a Vagrant Story save"))?[..];
    let mut b = Builder::new(d);
    b.inside(file, |_, inner| {
        let mut out = inner.to_vec();
        scramble(&mut out, true);
        out
    });
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Times cleared"], TIMES_CLEARED, Kind::U8, 0, OPEN);
    b.mirror(&["General", "Times cleared"], 0x19D);
    // The first page repeats some of these for the list of saves.
    for (name, off, hi, copy) in [("HP", 4, 999, 0x198), ("Max HP", 6, 999, 0x19A), ("MP", 8, 999, 0x1A0), ("Max MP", 0xA, 999, 0x1A2)] {
        b.ranged(&["Ashley", name], PERSON + off, Kind::U16, 0, hi);
        b.mirror(&["Ashley", name], copy);
    }
    // Kept twice: the value now and the usual one. Worn equipment is part of both.
    for (name, off) in [("Strength", 0xC), ("Intelligence", 0x10), ("Agility", 0x14)] {
        b.ranged(&["Ashley", name], PERSON + off + 2, Kind::U16, 1, OPEN);
        b.mirror(&["Ashley", name], PERSON + off);
    }
    b.ranged(&["Ashley", "Risk"], PERSON + 0x18, Kind::U16, 0, 100);
    for (k, name) in WEAPON_KINDS.iter().enumerate() {
        b.ranged(&["Kills", name], KILLS + k * 2, Kind::U16, 0, OPEN);
    }

    let blade_id = |place: u8| (1..=16).contains(&place).then(|| d[BLADES + (place as usize - 1) * 0x2C] as usize);
    let grip_id = |place: u8| (1..=16).contains(&place).then(|| u16_at(d, GRIPS + (place as usize - 1) * 0x10));
    for i in 0..8 {
        let at = WEAPONS + i * 0x20;
        let Some(blade) = blade_id(d[at + 1]) else { continue };
        let slot = format!("Weapon {}", i + 1);
        if let Some(name) = weapon_name(&d[at + 8..at + 0x20]) {
            b.info(&["Weapons", &slot, "Name"], name);
        }
        b.info(&["Weapons", &slot, "Blade"], item_name(blade));
        if let Some(grip) = grip_id(d[at + 2]) {
            b.info(&["Weapons", &slot, "Grip"], item_name(grip));
        }
    }
    let mut labels = Labels::default();
    for at in (0..16).map(|i| BLADES + i * 0x2C) {
        let Some(label) = labels.next(d[at] as usize) else { continue };
        let path = ["Blades", &label[..]];
        material(&mut b, path, at + 0x28);
        points(&mut b, path, at + 4);
        stats(&mut b, path, at + 0xC);
        traits(&mut b, &label, at + 0x18);
    }
    for at in (0..8).map(|i| SHIELDS + i * 0x30 + 4).chain((0..16).map(|i| ARMOR + i * 0x28)) {
        if let Some(label) = labels.next(d[at] as usize) {
            armor(&mut b, &label, at);
        }
    }
    for at in (0..16).map(|i| GRIPS + i * 0x10) {
        if let Some(label) = labels.next(u16_at(d, at)) {
            stats(&mut b, ["Grips and gems", &label], at + 5);
        }
    }
    for at in (0..48).map(|i| GEMS + i * 0x1C) {
        if let Some(label) = labels.next(u16_at(d, at)) {
            stats(&mut b, ["Grips and gems", &label], at + 5);
            traits(&mut b, &label, at + 8);
        }
    }
    let usable = Choices::new(&CONSUMABLES.chain(GRIMOIRES).filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)).collect::<Vec<_>>());
    for i in 0..64 {
        let at = ITEMS + i * 4;
        let id = u16_at(d, at);
        // Keys and sigils stay as they are.
        if usable.has(id as u64) && d[at + 2] > 0 {
            let slot = format!("Item slot {}", i + 1);
            b.pick_from(&["Items", &slot, "Item"], at, Kind::U16, &usable);
            b.ranged(&["Items", &slot, "Count"], at + 2, Kind::U8, 1, STACK);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    for p in (0..SIZE / 256).filter(|p| *p != 1) {
        d[PAGE_SUMS + p] = page_xor(d, p);
    }
    d[PAGE_SUMS + 1] = 0;
    d[PAGE_SUMS + 1] = page_xor(d, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic() -> Vec<u8> {
        let mut d = vec![0u8; 0x6000];
        d[..4].copy_from_slice(b"SC\x11\x03");
        d[SEED..SEED + 4].copy_from_slice(&0x1234_5679u32.to_le_bytes());
        d[VERSION..VERSION + 4].copy_from_slice(&0x2000_0107u32.to_le_bytes());
        d[PERSON + 0xE] = 100;
        d[WEAPONS..WEAPONS + 3].copy_from_slice(&[1, 1, 1]);
        d[WEAPONS + 8..WEAPONS + 11].copy_from_slice(&[0x0A, 0x24, 0xE7]);
        d[BLADES] = 5;
        d[BLADES + 0x2C] = 5;
        d[GRIPS] = 0x6F;
        d[ITEMS..ITEMS + 4].copy_from_slice(&[0x43, 1, 7, 1]);
        d[ITEMS + 4..ITEMS + 8].copy_from_slice(&[0xCA, 1, 1, 2]);
        fix(&mut d);
        scramble(&mut d, true);
        d
    }

    #[test]
    fn opens_edits_and_reads_back() {
        let d = synthetic();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Weapons/Weapon 1/Name").unwrap(), "Aa");
        assert_eq!(doc.view.pointer("/Weapons/Weapon 1/Blade").unwrap(), "Kudi");
        assert!(doc.view.pointer("/Items/Item slot 2").is_none());
        doc.set("/Ashley/Strength", 250.into()).unwrap();
        doc.set("/Ashley/HP", 300.into()).unwrap();
        doc.set("/Affinities/Kudi (2)/Dark", (-100).into()).unwrap();
        doc.set("/Items/Item slot 1/Item", "Vera Potion".into()).unwrap();
        doc.set("/Items/Item slot 1/Count", 101.into()).unwrap_err();
        let out = doc.to_bytes().unwrap();
        let p = plain(&out).unwrap();
        assert_eq!((p[PERSON + 0xC], p[PERSON + 0xE]), (250, 250));
        assert_eq!((u16_at(&p, 0x198), u16_at(&p, PERSON + 4)), (300, 300));
        assert_eq!(p[BLADES + 0x2C + 0x26], 0x9C);
        assert_eq!(u16_at(&p, ITEMS), 0x14E);
    }

    #[test]
    fn kills_start_with_bare_hands() {
        let mut doc = parse(&synthetic()).unwrap();
        doc.set("/Kills/Bare hands", 7.into()).unwrap();
        doc.set("/Kills/Daggers", 8.into()).unwrap();
        doc.set("/Kills/Crossbows", 9.into()).unwrap();
        let p = plain(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((u16_at(&p, KILLS), u16_at(&p, KILLS + 2), u16_at(&p, KILLS + 18)), (7, 8, 9));
    }

    #[test]
    fn a_changed_byte_is_not_opened() {
        let mut d = synthetic();
        d[0x2000] ^= 1;
        assert!(!looks_like(&d));
    }
}
