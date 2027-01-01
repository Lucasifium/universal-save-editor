//! Breath of Fire III for the PlayStation: one 8 KiB block per save. Eight characters have 0xA4
//! bytes each from 0x290 on. The bag has four pages of 128 places, one byte for the item and,
//! 0x200 further on, one for the number. A 16-bit sum of the bytes from 0x200 to 0x1300 is at 0x270.
//!
//! The places and item numbers follow from the memory addresses in the cheat lists on
//! almarsguides.com, checked against public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Breath of Fire III save";

/// The hero is named by the player, so he goes by his default name here.
const NAMES: [&str; 8] = ["Ryu", "Nina", "Garr", "Teepo", "Rei", "Momo", "Peco", "Whelp"];
const CHARACTERS: usize = 0x290;
const STRIDE: usize = 0xA4;
const LEVEL: usize = 6;
/// From a value with equipment to the same one without.
const BASE: usize = 0x20;
const ZENNY: usize = 0x878;
const ZENNY_MAX: i64 = 9_999_999;
const SUM: usize = 0x270;
const SUMMED: std::ops::Range<usize> = 0x200..0x1300;
const PAGE_SLOTS: usize = 128;
const COUNTS: usize = 0x200;

const ITEMS: &[&str] = &["(empty)", "Green Apple", "Bread", "Healing Herb", "Vitamin", "Multivitamin", "Vitamins", "Wisdom Seed", "Wisdom Fruit", "Croc Tear", "Antidote", "Eye Drops", "The Mochi", "Panacea", "Ammonia", "Moon Tears", "Dynamite", "Weather Vane", "Taser", "Belladonna", "Vodka Shot", "Firecracker", "Icicle", "Napalm", "Molotov", "Life Shard", "Magic Shard", "Power Food", "Protein", "Swallow Eye", "Fish-Head", "Moxa", "Hourglass", "Ivory Dice", "Plate", "Shaly Seed", "Vinegar", "Rusted Metal", "Gems", "Beef Jerky", "Cheese", "Berries", "Mandrake", "Clay Vase", "Marbles", "Moldy Vase", "Dirty Rags", "Tea Cup", "Beads", "Rare Book", "Old Painting", "Myria Icon", "Ladon Icon", "Lithograph", "Dragon Tear", "Rice Ball", "Jellyfish", "Piranha", "Puffer", "Trout", "Rainbow Trout", "Red Catfish", "Bass", "Martian Squid", "Black Bass", "Barandy", "Man-O'-War", "Flying Fish", "Blowfish", "Sea Bream", "Sea Bass", "Black Porgy", "Octopus", "Angler", "Devil Fish", "Spear Fish", "Whale", "Mackerel", "Part A", "Part B", "Part C", "Part D", "Part E", "Part F", "Part G", "Part H", "Horseradish", "Faerie Tiara", "Skill Ink", "Flower Jewel", "Rakda Meat", "Water Jug"];
const WEAPONS: &[&str] = &["(empty)", "Dagger", "Ballockknife", "Bronze Sword", "Broad Sword", "Silver Knife", "Scramasax", "Moon Sword", "Claymore", "Flare Sword", "Feather Sword", "Royal Dagger", "Baselard", "Deadly Blade", "Heavy Dagger", "Ascension", "Heat Shotel", "Barbarossa", "Piercing Edge", "Demonsbane", "Damascus Sword", "Seeking Sword", "Dragon Blade", "Holy Avenger", "Royal Sword", "Gooking Sword", "Ashuras Sword", "Hidden Dagger", "Bent Sword", "Pointed Stick", "Oaken Stick", "Mace", "Magician Rod", "Quarter Staff", "Windcutter", "Ruby Scepter", "Lacquer Staff", "Beryl Rod", "Thunder Rod", "Blessed Staff", "Ouroboros", "Spear", "Long Spear", "Halberd", "Rood Spear", "Flame Spear", "Flying Spear", "Piercing Pike", "Gigantess", "Gale Javelin", "Ice Halberd", "Aries Spear", "Gunginir", "Dragon Spear", "Rufad's Spear", "Claws", "Rippers", "Spiked Claws", "Flame Talons", "Tiger Claws", "Raptor Claws", "Rock Breaker", "Brass Claws", "Death Claws", "Dragonfang", "Thieves Knife", "Katzbalger", "Slicer", "Life Stealer", "Melted Blade", "Ammo", "Flame Chrysm", "Ice Chrysm", "Shotgun Shell", "Sleep Shells", "HE Shells", "Flash Shells", "Homing Bomb", "AP Shells", "Gas Shells", "Atomic Bomb", "Ghostbuster", "Beast Spear"];
const ARMOR: &[&str] = &["(empty)", "Clothing", "Leather Armor", "Waist Cloth", "Ranger Garb", "Leather Apron", "Mage's Robes", "Cuirass", "Breast Plate", "Chain Cap", "Scale Mail", "Crepe Cape", "Asbestos Armor", "Mithril Armor", "Light Clothing", "Magma Armor", "Silver Mail", "Robe of Wind", "Amber Breastplate", "Phantom Dress", "Blizzard Mail", "Lacquer Armor", "Sage's Frock", "Damascus Mail", "Holy Robe", "Burglar Garb", "Royal Armor", "Force Armor", "Gideon's Garb", "Diana's Dress", "Dragon Armor", "Life Armor", "Mist Armor", "Bandana", "Hairband", "Brass Helm", "Iron Helm", "Knight's Helm", "Glass Domino", "Mithril Helm", "Laurel", "Gold Hairpin", "Platinum Helm", "UV Glasses", "Tiger's Cap", "Sun Mask", "Lacquer Helm", "Silver Tiara", "Divine Helm", "Dragon Helm", "Bracers", "Cloth Shield", "Gauntlet", "Bronze Shield", "Buckler", "Mithril Shield", "Steel Gauntlets", "Flame Shield", "Kite Shield", "Ice Shield", "Spiked Gauntlets", "Lacquer Shield", "Protectors", "Giant Shield", "Mind Shield", "Dragon Shield", "Aries Gloves", "Manly Clothes"];
const ACCESSORIES: &[&str] = &["(empty)", "Titan Belt", "High Boots", "Speed Boots", "Wisdom Ring", "Lion's Belt", "Dream Ring", "Midas Stone", "Balance Ring", "Bat Amulet", "Ring of Ice", "Ring of Fire", "Thunder Ring", "Talisman", "Diamond Ring", "Life Sandals", "Light Bangle", "Barrier Ring", "Hawk's Ring", "Artemis' Cap", "Bell Collar", "Holy Mantle", "Cupid's Lyre", "Ivory Charm", "Soul Gem", "Shaman's Ring", "Spirit Ring", "Coupons", "Worm", "Spirit", "Caro", "Heavy Caro", "Toad", "Baby Frog", "Frog", "Fat Frog", "Old Popper", "Popper", "Top", "Dogwalker", "Sinker", "Float", "Hanger", "Deep Diver", "Coin", "Ding Frog", "Wooden Rod", "Bamboo Rod", "Deluxe Rod", "Angling Rod", "Spanner", "Master's Rod"];
const MASTERS: [&str; 18] = ["Bunyan", "Mygas", "Yggdrasil", "D'lonzo", "Fahl", "Durandal", "Giotto", "Hondara", "Emitai", "Deis", "Hachio", "Bais", "Lang", "Lee", "Wynn", "Ladon", "Meryleep", "Woodsman"];
/// Body armor comes first in the armor list, then headgear, then shields. "Manly Clothes" is last.
const HEADGEAR: usize = 0x21;
const SHIELDS: usize = 0x32;
const MANLY_CLOTHES: usize = 0x43;

fn sum(d: &[u8]) -> u16 {
    SUMMED.filter(|i| !(SUM..SUM + 2).contains(i)).fold(0, |a: u16, i| a.wrapping_add(d[i].into()))
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1)
        && (1..NAMES.len()).all(|i| d[CHARACTERS + i * STRIDE..].starts_with(NAMES[i].as_bytes()))
        && (0..NAMES.len()).all(|i| d[CHARACTERS + i * STRIDE + LEVEL] <= 99)
        && d[SUM..SUM + 2] == sum(d).to_le_bytes()
}

fn choices(names: &[&str], ids: impl Iterator<Item = usize>) -> Choices {
    Choices::new(&ids.map(|i| (names[i].to_string(), i as u64)).filter(|(n, _)| !n.is_empty()).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Breath of Fire III save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Zenny"], ZENNY, Kind::U32, 0, ZENNY_MAX);
    let worn = [
        ("Weapon", 0x0E, choices(WEAPONS, 0..WEAPONS.len())),
        ("Shield", 0x0F, choices(ARMOR, std::iter::once(0).chain(SHIELDS..MANLY_CLOTHES))),
        ("Headgear", 0x10, choices(ARMOR, std::iter::once(0).chain(HEADGEAR..SHIELDS))),
        ("Armor", 0x11, choices(ARMOR, (0..HEADGEAR).chain([MANLY_CLOTHES]))),
        ("Accessory 1", 0x12, choices(ACCESSORIES, 0..ACCESSORIES.len())),
        ("Accessory 2", 0x13, choices(ACCESSORIES, 0..ACCESSORIES.len())),
    ];
    let mut masters = vec![("(none)".to_string(), 0xFF)];
    masters.extend(MASTERS.iter().enumerate().map(|(i, n)| (n.to_string(), i as u64)));
    let mut worn_adds = vec![];
    for (i, who) in NAMES.iter().enumerate() {
        let at = CHARACTERS + i * STRIDE;
        b.ranged(&["Characters", who, "Level"], at + LEVEL, Kind::U8, 0, 99);
        b.ranged(&["Characters", who, "Experience"], at + 8, Kind::U32, 0, 9_999_999);
        for (name, off, base) in [("HP", 0x14, None), ("Max HP", 0x1C, Some(BASE)), ("AP", 0x16, None), ("Max AP", 0x1E, Some(BASE))] {
            b.ranged(&["Characters", who, name], at + off, Kind::U16, 0, 999);
            if let Some(more) = base {
                b.mirror(&["Characters", who, name], at + off + more);
            }
        }
        b.pick(&["Characters", who, "Master"], at + 0x1B, Kind::U8, &masters);
        for (k, name) in ["Power", "Defense", "Agility", "Intelligence"].iter().enumerate() {
            // The game adds the equipment to the base again whenever it changes, so the two are
            // kept as far apart as the file has them, and neither is offered where the other would
            // have to leave 0 to 999.
            let base = format!("Base {}", name.to_lowercase());
            let word = |at: usize| d.get(at..at + 2).map_or(0, |v| i64::from(u16::from_le_bytes([v[0], v[1]])));
            let adds = word(at + 0x20 + k * 2) - word(at + 0x20 + BASE + k * 2);
            let linked = (-999..=999).contains(&adds);
            let gear = if linked { adds } else { 0 };
            b.ranged(&["Stats", who, name], at + 0x20 + k * 2, Kind::U16, gear.max(0), 999 + gear.min(0));
            b.ranged(&["Stats", who, &base], at + 0x20 + BASE + k * 2, Kind::U16, (-gear).max(0), 999 - gear.max(0));
            if linked {
                worn_adds.push((format!("/Stats/{who}/{name}"), format!("/Stats/{who}/{base}"), adds));
            }
        }
        for (part, off, options) in &worn {
            b.pick_from(&["Equipment", who, part], at + off, Kind::U8, options);
        }
    }
    for (page, at, names) in [("Items", 0x974, ITEMS), ("Weapons", 0x9F4, WEAPONS), ("Armor", 0xA74, ARMOR), ("Accessories", 0xAF4, ACCESSORIES)] {
        let options = choices(names, 0..names.len());
        for i in 0..PAGE_SLOTS {
            let slot = format!("Item slot {}", i + 1);
            b.pick_from(&[page, &slot, "Item"], at + i, Kind::U8, &options);
            b.ranged(&[page, &slot, "Quantity"], at + COUNTS + i, Kind::U8, 0, 99);
        }
    }
    let mut doc = b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first."));
    doc.rule(std::sync::Arc::new(Worn(worn_adds)));
    Ok(doc)
}

/// A value with equipment and the same one without move together: (with, without, what the
/// equipment adds). Changed alone, the first lasts only until the equipment changes and the
/// second shows only after it.
#[derive(Debug)]
struct Worn(Vec<(String, String, i64)>);

impl crate::tree::Rules for Worn {
    fn derived(&self, ptr: &str, view: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
        let n = |p: &str| view.pointer(p).and_then(serde_json::Value::as_i64);
        let other = |to: &str, v: Option<i64>| -> Vec<(String, serde_json::Value)> { v.map(|v| (to.to_string(), v.into())).into_iter().collect() };
        match self.0.iter().find(|(with, without, _)| with == ptr || without == ptr) {
            Some((with, without, adds)) if with == ptr => other(without, n(with).map(|v| v - adds)),
            Some((with, without, adds)) => other(with, n(without).map(|v| v + adds)),
            None => vec![],
        }
    }

    fn check(&self, _ptr: &str, _v: &serde_json::Value, _view: &serde_json::Value) -> Result<(), String> {
        Ok(())
    }
}

fn fix(d: &mut Vec<u8>) {
    let v = sum(d);
    d[SUM..SUM + 2].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, n) in NAMES.iter().enumerate() {
            d[CHARACTERS + i * STRIDE..][..n.len()].copy_from_slice(n.as_bytes());
        }
        d[0x974] = 1;
        d[0xB74] = 5;
        // Garr's power: 84 with his weapon, 58 without.
        (d[CHARACTERS + 2 * STRIDE + 0x20], d[CHARACTERS + 2 * STRIDE + 0x20 + BASE]) = (84, 58);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Items/Item slot 1/Item").unwrap(), "Green Apple");
        doc.set("/General/Zenny", 5000.into()).unwrap();
        doc.set("/Characters/Garr/Max HP", 999.into()).unwrap();
        doc.set("/Stats/Garr/Power", 500.into()).unwrap();
        assert_eq!(doc.view.pointer("/Stats/Garr/Base power").unwrap(), 474);
        doc.set("/Stats/Garr/Base power", 100.into()).unwrap();
        assert_eq!(doc.view.pointer("/Stats/Garr/Power").unwrap(), 126);
        doc.set("/Weapons/Item slot 1/Item", "Dragon Blade".into()).unwrap();
        doc.set("/Weapons/Item slot 1/Quantity", 2.into()).unwrap();
        doc.set("/Equipment/Garr/Armor", "Manly Clothes".into()).unwrap();
        doc.set("/Equipment/Garr/Headgear", "Manly Clothes".into()).unwrap_err();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((out[ZENNY], out[0x9F4], out[0xBF4], out[0x3E9]), (0x88, 0x16, 2, 0x43));
        assert_eq!((&out[0x3F4..0x3F6], &out[0x414..0x416]), (&[0xE7, 3][..], &[0xE7, 3][..]));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }

    /// Every number offered for a value or its base leaves the two as far apart as they were.
    #[test]
    fn gear_keeps_its_share_at_the_edges() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, n) in NAMES.iter().enumerate() {
            d[CHARACTERS + i * STRIDE..][..n.len()].copy_from_slice(n.as_bytes());
        }
        // Garr's gear adds 26 to his power and takes 5 off his agility.
        let garr = CHARACTERS + 2 * STRIDE + 0x20;
        (d[garr], d[garr + BASE], d[garr + 4], d[garr + 4 + BASE]) = (84, 58, 30, 35);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        for (name, base, adds, with, without) in [("Power", "Base power", 26, (26, 999), (0, 973)), ("Agility", "Base agility", -5, (0, 994), (5, 999)), ("Defense", "Base defense", 0, (0, 999), (0, 999))] {
            let (name, base) = (format!("/Stats/Garr/{name}"), format!("/Stats/Garr/{base}"));
            for (p, (lo, hi)) in [(&name, with), (&base, without)] {
                assert_eq!(doc.range(p), Some((lo.into(), hi.into())), "{p}");
                for n in [lo, hi] {
                    doc.set(p, n.into()).unwrap();
                    let back = parse(&doc.to_bytes().unwrap()).unwrap();
                    let at = |p: &str| back.view.pointer(p).and_then(serde_json::Value::as_i64).unwrap();
                    assert_eq!((at(p), at(&name) - at(&base)), (n, adds), "{p}");
                }
                assert!(doc.set(p, (lo - 1).into()).is_err() && doc.set(p, (hi + 1).into()).is_err());
            }
        }
    }
}
