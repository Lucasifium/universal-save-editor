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
        return Err("not a Breath of Fire III save".into());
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
            // The game adds the equipment to these again whenever it changes.
            b.ranged(&["Stats", who, name], at + 0x20 + k * 2, Kind::U16, 0, 999);
            b.ranged(&["Stats", who, &format!("Base {}", name.to_lowercase())], at + 0x20 + BASE + k * 2, Kind::U16, 0, 999);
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
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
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
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Items/Item slot 1/Item").unwrap(), "Green Apple");
        doc.set("/General/Zenny", 5000.into()).unwrap();
        doc.set("/Characters/Garr/Max HP", 999.into()).unwrap();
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
}
