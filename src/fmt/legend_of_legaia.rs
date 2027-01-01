//! Legend of Legaia for the PlayStation: one 8 KiB block per save. Three characters have 0x414
//! bytes each from 0x5C8 on, the bag is pairs of item and number from 0x1818 on, and the last
//! 32-bit word is the sum of all the others.
//!
//! The places and item numbers follow from the memory addresses in the cheat lists on
//! almarsguides.com, checked against public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Legend of Legaia save";

const NAMES: [&str; 3] = ["Vahn", "Noa", "Gala"];
const CHARACTERS: usize = 0x5C8;
const STRIDE: usize = 0x414;
const LEVEL: usize = 0x130;
const GOLD: usize = 0x45C;
const COINS: usize = 0x464;
const BAG: usize = 0x1818;
const BAG_SLOTS: usize = 256;
const SUM: usize = 0x1FFC;

/// Every item, by its number, but the Ra-Seru at the start, which only grow in the story. Weapons
/// come first, then headgear, body armor and footwear.
const ITEM_NAMES: [&str; 256] = ["", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Vahn Fist", "Ra-Seru Blade", "Noa Feral", "Hard Beat", "Heavy Strike", "Ra-Seru Fangs", "Gala Mace", "Ra-Seru Club", "Survival Knife", "Battle Knife", "Short Sword", "Force Blade", "Beast Buster", "Chaos Breaker", "Nail Glove", "Crimson Nails", "Fighter Claw", "Bloody Claw", "Holy Claw", "Golden Claw", "Survival Club", "Red Club", "Power Club", "Survival Axe", "Battle Axe", "Great Axe", "Warrior Seal", "Ironman Seal", "Expert Seal", "Hero Seal", "Ra-Seru Seal", "Guardian Clip", "Green Clip", "Jeweled Clip", "Royal Crown", "Pronged Crown", "Ra-Seru Plume", "Power Earring", "Fighter's Band", "War God Band", "Ra-Seru Helmet", "Hunter Clothes", "Savior Clothes", "Warrior Armor", "Ironman Armor", "Master Armor", "Expert Armor", "Hero Armor", "Triumph Armor", "Ra-Seru Armor", "Fighting Robe", "Green Robe", "Scarlet Robe", "Tempest Robe", "Battle Robe", "Ra-Seru Robe", "", "Power Plate", "Fighting Plate", "Valor Plate", "War God Plate", "Ra-Seru Plate", "Swimsuit", "Warrior Boots", "Ironman Boots", "Master Boots", "Expert Boots", "Hero Boots", "Triumph Boots", "Ra-Seru Boots", "Electric Shoes", "Tempest Shoes", "Olive Shoes", "Steel Boots", "Ra-Seru Shoes", "Honey", "Power Shoes", "Fighting Boots", "War God Boots", "Ra-Seru Thongs", "Zalan's Letter", "Something Good", "Minea's Ring", "Miracle Water", "Earth Egg", "Water Egg", "Light Egg", "Dark Stone", "Earth Talisman", "Water Talisman", "Light Talisman", "Dark Talisman", "Evil Talisman", "Healing Leaf", "Healing Flower", "Healing Berry", "Healing Bloom", "Healing Fruit", "Magic Leaf", "Magic Fruit", "Antidote", "Medicine", "Phoenix", "Fury Boost", "Life Water", "Power Water", "Guardian Water", "Swift Water", "Wisdom Water", "Magic Water", "Door of Light", "Door of Wind", "Increase", "Power Elixir", "Shield Elixir", "Speed Elixir", "Wonder Elixir", "Fire Book I", "Fire Book II", "Fire Book III", "Wind Book I", "Wind Book II", "Wind Book III", "Thunder Book I", "Thunder Book II", "Thunder Book III", "Lippian Flute", "Spikefish Flute", "Mary's Diary", "Soren Secrets", "Gold Card", "Light Lure", "Normal Lure", "Heavy Lure", "Old Rod", "Deluxe Rod", "Legendary Rod", "Healing Shroom", "Sunrise Key", "Lightning Key", "Star Key", "Mountain Key", "Water Key", "Fertilizer", "Weed Hammer", "Ra-Seru Egg", "Mei's Pendant", "Camera Stone", "Star Pearl", "Yuma's Ring", "Spring Salts", "Zalan's Crown", "Soru Bread", "Letona Key", "West Ratayu Key", "Nemesis Gem", "Seru Flame", "Genesis Seedling", "Soren Flute", "", "Astral Sword", "Music Score", "Fire Droplet", "Ruins Key", "Time-Space Bomb", "Evil Seru Key", "Life Ring", "Life Armband", "Magic Ring", "Magic Armband", "Spirit Jewel", "Spirit Talisman", "Power Ring", "Scarlet Jewel", "Azure Jewel", "Guardian Ring", "Speed Ring", "Wisdom Ring", "Vitality Ring", "War God Icon", "Unholy Icon", "Warrior Icon", "Evil God Icon", "Speed Chain", "Slowness Chain", "Target Chain", "Defender Chain", "Guardian Chain", "Cure Amulet", "Pure Amulet", "Forest Amulet", "Magic Amulet", "Stone Amulet", "Nature Amulet", "Wonder Amulet", "Earth Jewel", "Deep Sea Jewel", "Burning Jewel", "Tempest Jewel", "Madlight Jewel", "Luminous Jewel", "Ebony Jewel", "Rainbow Jewel", "Life Grail", "Magic Grail", "Lost Grail", "Mettle Ring", "Mettle Armband", "Mettle Goblet", "Mettle Gem", "War Soul", "Evil Medallion", "Ivory Book", "Crimson Book", "Golden Book", "Bronze Book", "Golden Compass", "Silver Compass", "Chicken Heart", "Chicken Safe", "Chicken Guard", "Chicken King", "Life Source", "Magic Source", "Mettle Source", "Bad Luck Bell", "Good Luck Bell", "Seru Encounter", "Point Card", "Platinum Card"];

fn sum(d: &[u8]) -> u32 {
    d[..SUM].chunks_exact(4).fold(0, |a: u32, w| a.wrapping_add(u32::from_le_bytes(w.try_into().unwrap())))
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1)
        && title(d).to_ascii_uppercase().contains("LEGAIA")
        && d[SUM..] == sum(d).to_le_bytes()
        && (0..NAMES.len()).all(|i| (1..=99).contains(&d[CHARACTERS + i * STRIDE + LEVEL]))
}

/// The named items among `ids`, and an empty place.
fn choices(ids: impl Iterator<Item = usize>) -> Choices {
    let mut all = vec![("(empty)".to_string(), 0)];
    all.extend(ids.filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)));
    Choices::new(&all)
}

fn bag_choices() -> Choices {
    Choices::new(&ITEM_NAMES.iter().enumerate().filter(|(_, n)| !n.is_empty()).map(|(i, n)| (n.to_string(), i as u64)).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Legend of Legaia save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Gold"], GOLD, Kind::U32, 0, 9_999_999);
    b.ranged(&["General", "Coins"], COINS, Kind::U32, 0, 9_999_999);
    b.ranged(&["General", "Fishing points"], 0x30C, Kind::U32, 0, 999_999);
    let weapons = choices(0x1A..0x34);
    let accessories = || choices([0xAC, 0xB5, 0xB6].into_iter().chain(0xC0..0x100));
    let worn = [
        ("Headgear", 0x197, choices(0x34..0x43)),
        ("Armor", 0x196, choices(0x43..0x59)),
        ("Footwear", 0x19A, choices(0x59..0x6A)),
        ("Accessory 1", 0x19B, accessories()),
        ("Accessory 2", 0x19C, accessories()),
        ("Accessory 3", 0x19D, accessories()),
    ];
    for (i, who) in NAMES.iter().enumerate() {
        let at = CHARACTERS + i * STRIDE;
        b.ranged(&["Characters", who, "Level"], at + LEVEL, Kind::U8, 1, 99);
        b.ranged(&["Characters", who, "Experience"], at, Kind::U32, 0, 9_999_999);
        // The game works the maxima from +0x104 out again from the base values and the equipment, so
        // they are only shown.
        let word = |off: usize| u16::from_le_bytes([d[at + off], d[at + off + 1]]);
        for (max, max_off, name, off, most) in [("Max HP", 0x104, "HP", 0x106, 9999), ("Max MP", 0x108, "MP", 0x10A, 999)] {
            b.info(&["Characters", who, max], word(max_off));
            b.ranged(&["Characters", who, name], at + off, Kind::U16, 0, most);
        }
        b.ranged(&["Characters", who, "AP"], at + 0x10E, Kind::U16, 0, 100);
        // The stats without equipment, which the game builds the shown ones from.
        for (name, base, shown, least, most) in [("Base maximum HP", 0x11C, 0x104, 1, 9999), ("Base maximum MP", 0x11E, 0x108, 0, 999)] {
            b.ranged(&["Stats", who, name], at + base, Kind::U16, least, most);
            // A maximum no accessory raises is a plain copy, written along.
            if word(base) == word(shown) {
                b.mirror(&["Stats", who, name], at + shown);
            }
        }
        for (k, name) in ["Agility", "Attack", "Upper defense", "Lower defense", "Speed", "Intelligence"].iter().enumerate() {
            b.ranged(&["Stats", who, name], at + 0x122 + k * 2, Kind::U16, 0, 999);
            // The shown stats from +0x110 are saved too. One that no accessory raises is a plain copy.
            let (base, shown) = (at + 0x122 + k * 2, at + 0x110 + k * 2);
            if d[base..base + 2] == d[shown..shown + 2] {
                b.mirror(&["Stats", who, name], shown);
            }
        }
        // The Ra-Seru sits on the left arm of Vahn and Gala and on the right arm of Noa.
        b.pick_from(&["Equipment", who, "Weapon"], at + if *who == "Noa" { 0x199 } else { 0x198 }, Kind::U8, &weapons);
        for (part, off, options) in &worn {
            b.pick_from(&["Equipment", who, part], at + off, Kind::U8, options);
        }
    }
    let all = bag_choices();
    // The first empty place ends the bag.
    for (i, at) in (BAG..).step_by(2).take(BAG_SLOTS).take_while(|&at| d[at] != 0).enumerate() {
        let slot = format!("Item slot {}", i + 1);
        b.pick_from(&["Items", &slot, "Item"], at, Kind::U8, &all);
        b.ranged(&["Items", &slot, "Quantity"], at + 1, Kind::U8, 1, 99);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    let v = sum(d);
    d[SUM..].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        d[4..20].copy_from_slice(b"Legend of Legaia");
        for i in 0..NAMES.len() {
            d[CHARACTERS + i * STRIDE + LEVEL] = 5;
        }
        d[BAG..BAG + 2].copy_from_slice(&[0x77, 3]);
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Items/Item slot 1/Item").unwrap(), "Healing Leaf");
        doc.set("/General/Gold", 5000.into()).unwrap();
        doc.set("/Stats/Gala/Attack", 300.into()).unwrap();
        doc.set("/Characters/Noa/Level", 99.into()).unwrap();
        // The maximum is shown; the base value takes its copy along.
        assert!(!doc.editable.contains_key("/Characters/Gala/Max HP") && !doc.editable.contains_key("/Characters/Gala/Max MP"));
        doc.set("/Stats/Gala/Base maximum HP", 500.into()).unwrap();
        doc.set("/Equipment/Vahn/Weapon", "Hero Boots".into()).unwrap_err();
        doc.set("/Equipment/Vahn/Weapon", "Chaos Breaker".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        // Gala's record starts at 0xDF0: the attack without equipment and the shown one.
        assert_eq!((&out[0xF14..0xF16], &out[0xF02..0xF04]), (&[0x2C, 1][..], &[0x2C, 1][..]));
        assert_eq!((out[GOLD], out[0xB0C], out[0x760]), (0x88, 99, 0x27));
        // Gala's maximum HP and its base, both 0 at open.
        assert_eq!((&out[0xEF4..0xEF6], &out[0xF0C..0xF0E]), (&[0xF4, 1][..], &[0xF4, 1][..]));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
