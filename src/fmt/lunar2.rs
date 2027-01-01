//! Lunar 2: Eternal Blue Complete for the PlayStation: one 8 KiB block with places for two
//! saves of 0xC24 bytes, the first at 0x300; an unused second place holds leftovers. The 32-bit
//! word at 0x204 is the sum of the bytes of both. In a save, seven character records of 0xC4
//! bytes start at 0x10, the count of every item is one byte at 0x568 plus its number, and the
//! silver is at 0x6C4.
//!
//! The order inside a record and the item numbers come from the published cheat lists
//! (etherealgames.com, almarsguides.com); the places were worked out from public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Lunar 2: Eternal Blue Complete save";

const SUM: usize = 0x204;
const STATES: usize = 0x300;
const STATE: usize = 0xC24;
const END: usize = STATES + 2 * STATE;
const NAMES: [&str; 7] = ["Hiro", "Ronfar", "Jean", "Leo", "Lemina", "Gwyn", "Lucia"];
const CHARACTERS: usize = 0x10;
const STRIDE: usize = 0xC4;
const GEAR: usize = 0x78;
const COUNTS: usize = 0x568;
const SILVER: usize = 0x6C4;
const MONEY: i64 = 9_999_999;
const STACK: i64 = 20;

const HANDS: usize = 134;
const BODY: usize = 171;
const HEAD: usize = 224;
const RINGS: usize = 270;
const CRESTS: usize = 311;
/// By number; the empty ones have no name in the lists.
#[rustfmt::skip]
const ITEM_NAMES: [&str; 337] = ["(empty)", "Herb", "Healing Nut", "Passion Fruit", "", "Jewel of Life", "", "Star Light", "", "Silver Light", "", "Dragonfly Wing", "White Dragon Wings", "Lucia's Pendant", "Litany Ocarina", "Crystal Rememberizer", "Luna's Bromide", "Mia's Bromide", "Jessica's Bromide", "Lucia's Bromide 1", "Lucia's Bromide 2", "Lucia's Bromide 3", "Jean's Bromide 1", "Jean's Bromide 2", "Jean's Bromide 3", "Lemina's Bromide 1", "Lemina's Bromide 2", "Lemina's Bromide 3", "Mauri's Bromide 1", "Nall's Bromide", "Mystere's Bromide", "Borgan's Bromide", "Lucia's Bromide 4", "Lemina's Bromide 4", "Jean's Bromide 4", "Hiro's Bromide", "Mauri's Bromide 2", "Ghaleon's Bromide", "", "", "", "Purity Herb", "Spring Water", "Holy Water", "Vitality Vial", "Angel's Tear", "", "", "", "", "", "Right Dragon Jewel", "Left Dragon Jewel", "Right Dragon Jewel (2)", "Left Dragon Jewel (2)", "White Dragon Aura", "Blue Dragon Aura", "Black Dragon Aura", "Red Dragon Aura", "Rope Ladder", "Snow Crest", "Mask", "Entry Pass", "Cave Key", "Tears of Althena", "Undersea Key", "", "", "", "", "", "Dagger", "Ancient Dagger", "Star Dagger", "Rusty Dagger", "", "Short Sword", "Long Sword", "Broadsword", "Silver Sword", "Bastard Sword", "Crush Saber", "Rune Sword", "Platinum Blade", "Samurai Blade", "Onyx Sword", "Master's Sword", "", "Gall Sword", "Althena's Sword", "", "Dyne's Sword", "White Fang", "Unsigned Sword", "", "Mace", "Flail", "Silver Mace", "Amber Mace", "Soul Mace", "Ritual Mace", "Sinistron", "Onyx Mace", "Prayer Mace", "Holy Mace", "Justice Rod", "", "Feather Fan", "Iron Fan", "Silver Fan", "Platinum Fan", "Jean's Fan", "", "Iron Claw", "Black Claw", "White Tiger Claw", "Mars' Iron Fist", "Fierce Claw", "Anger Fist", "", "Dark Cane", "Quake Cane", "Thunder Cane", "Water Cane", "Fireball Cane", "Wind Cane", "Earth Cane", "Lightning Cane", "Ice Cane", "Hellfire Cane", "Storm Cane", "Shaman's Cane", "Thieve's Cane", "Saucepan Lid", "Wood Shield", "Iron Shield", "Silver Shield", "Steel Shield", "Platinum Shield", "Soldier's Shield", "Onyx Shield", "Swordsmith's Shield", "Holy Saucepan", "Dragon Shield", "", "Light Shield", "", "Bracelet", "Iron Bracelet", "Silver Bracelet", "Steel Bracelet", "Platinum Bracelet", "Gem Bracelet", "Onyx Bracelet", "Holy Bracelet", "Goddess Bracelet", "", "Wrist Gauntlet", "Silver Gauntlet", "Platinum Gauntlet", "Litany Gauntlet", "Jewel Gauntlet", "Mystra Gauntlet", "Psycho Gauntlet", "Seal Gauntlet", "", "Taka's Crest", "Leopard Crest", "Tiger Crest", "Lunn's Crest", "", "Peasant Clothes", "Adventurer's Clothes", "Water Pajamas", "Flame Pajamas", "Timon's Pajamas", "Plate Armor", "", "Lucia's Clothes", "Lucia's Clothes (2)", "", "", "", "", "Iron Armor", "Silver Armor", "Platinum Armor", "Soldier's Armor", "Onyx Armor", "Dyne's Armor", "", "Dragon Armor", "", "Goddess Armor", "", "Priest's Clothes", "Purity Clothes", "Ritual Clothes", "Holy Clothes", "Battle Clothes", "Miracle Clothes", "Saint's Clothes", "Chaos Armor", "", "Pretty Dress", "Flared Dress", "Fur Dress", "Silk Dress", "Jean's Dress", "", "Taka's Suit", "Ninja Suit", "Tiger Wrap", "Dyne's Clothes", "", "Robe", "Silver Robe", "Fur Robe", "Litanyan's Robe", "Immortal Robe", "Litany Robe", "", "Shaman's Robe", "Safety First", "Leather Cap", "Iron Helm", "Silver Helm", "Steel Helm", "Platinum Helm", "Soldier's Helm", "Onyx Helm", "Swordsmith's Helm", "", "Lucia's Hat", "", "Dragon Helm", "", "Lion's Helmet", "", "Bandanna", "Colorful Bandanna", "Silver Bandanna", "Lucky Bandanna", "Soul Bandanna", "", "Charm Bandanna", "Prayer Bandanna", "Spirit Eye Bandanna", "Aura Bandanna", "Miracle Bandanna", "Pink Ribbon", "Hairband", "Silver Clip", "Platinum Clip", "Jeweled Clip", "Spirit Clip", "Money Clip", "Onyx Clip", "Holy Bell Clip", "", "Goddess Clip", "", "Fantasy Ribbon", "Headband", "", "", "", "", "", "", "", "Angel Ring", "Heal Ring", "Stardust Ring", "Eagle Ring", "Shield Ring", "Force Ring", "Defense Ring", "Spiritproof Ring", "Luck Ring", "Barrier Ring", "Protection Ring", "Anti-spirit Ring", "Grounding Ring", "Plasma Ring", "Love Pendant", "Phoenix Ring", "Wind Ring", "Spirit Amulet", "Refresh Ring", "Register Ring", "Wake Ring", "Amulet", "Talisman", "Fresh Ring", "Clear Ring", "Tri-Ring", "Demon Ring", "Gauss's Necklace", "Lemina's Pendant", "Mystere's Mask", "Medallion", "Gon-Chan Doll", "Iron Clogs", "Rain Charm", "Hero's Charm", "", "", "", "", "", "Earth Crest", "Thunder Crest", "Water Crest", "Fire Crest", "Wind Crest", "Seal Crest", "Charm Crest", "Chain Crest", "Snake Crest", "Dream Crest", "Litany Eye Crest", "Revenge Crest", "Healing Crest", "Soldier's Crest", "Chiro's Crest", "Hunter's Crest", "Shiro's Crest", "Gale Crest", "Bernie's Crest", "Ogre's Crest", "Power Crest", "Goddess Crest", "White Dragon Crest", "Red Dragon Crest", "Blue Dragon Crest", "Black Dragon Crest"];

fn sum(d: &[u8]) -> u32 {
    d[STATES..END].iter().map(|x| u32::from(*x)).sum()
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("LUNAR 2") && d[SUM..SUM + 4] == sum(d).to_le_bytes()
}

/// Whether the state at `at` is a save: an unused place holds other bytes.
fn in_use(d: &[u8], at: usize) -> bool {
    let silver = u32::from_le_bytes(d[at + SILVER..at + SILVER + 4].try_into().unwrap());
    i64::from(silver) <= MONEY && (0..NAMES.len()).all(|i| (1..=99).contains(&d[at + CHARACTERS + i * STRIDE + 1]))
}

/// The named items in `ids`, and an empty place.
fn choices(ids: std::ops::Range<usize>) -> Choices {
    Choices::new(&std::iter::once(0).chain(ids).filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Lunar 2: Eternal Blue Complete save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    let worn = [
        ("Weapon", choices(1..HANDS)),
        ("Shield", choices(HANDS..BODY)),
        ("Helmet", choices(HEAD..RINGS)),
        ("Armor", choices(BODY..HEAD)),
        ("Accessory 1", choices(RINGS..CRESTS)),
        ("Accessory 2", choices(RINGS..CRESTS)),
        ("Crest 1", choices(CRESTS..ITEM_NAMES.len())),
        ("Crest 2", choices(CRESTS..ITEM_NAMES.len())),
    ];
    let titles = [
        ["Silver", "Characters", "Stats", "Equipment", "Items"],
        ["Silver, save 2", "Characters, save 2", "Stats, save 2", "Equipment, save 2", "Items, save 2"],
    ];
    for (n, [silver, characters, stats, equipment, items]) in titles.into_iter().enumerate() {
        let state = STATES + n * STATE;
        if n > 0 && !in_use(d, state) {
            continue;
        }
        b.ranged(&["General", silver], state + SILVER, Kind::U32, 0, MONEY);
        for (i, who) in NAMES.iter().enumerate() {
            let at = state + CHARACTERS + i * STRIDE;
            b.ranged(&[characters, who, "Level"], at + 1, Kind::U8, 1, 99);
            b.ranged(&[characters, who, "Experience"], at + 4, Kind::U32, 0, MONEY);
            // The total at which the next level is reached, not what is still missing.
            b.ranged(&[characters, who, "Experience for next level"], at + 8, Kind::U32, 0, MONEY);
            for (k, name) in ["HP", "Max HP", "MP", "Max MP"].iter().enumerate() {
                b.ranged(&[characters, who, name], at + 0x0C + k * 2, Kind::U16, 0, 999);
            }
            for (k, name) in ["Attack", "Attacks", "Defense", "Agility", "Speed", "Wisdom", "Magic endurance", "Range", "Luck"].iter().enumerate() {
                b.ranged(&[stats, who, name], at + 0x14 + k * 2, Kind::U16, 0, if *name == "Attacks" { 15 } else { 999 });
            }
            for (k, (part, options)) in worn.iter().enumerate() {
                b.pick_from(&[equipment, who, part], at + GEAR + k * 4, Kind::U32, options);
            }
        }
        for (i, name) in ITEM_NAMES.iter().enumerate().skip(1).filter(|(_, n)| !n.is_empty()) {
            b.ranged(&[items, name, "Count"], state + COUNTS + i, Kind::U8, 0, STACK);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    let v = sum(d);
    d[SUM..SUM + 4].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_sum() {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x13\x01");
        for (i, c) in b"LUNAR 2".iter().enumerate() {
            let w: u16 = match c {
                b' ' => 0x8140,
                b'2' => 0x8251,
                _ => 0x8260 + u16::from(c - b'A'),
            };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        let hiro = STATES + CHARACTERS;
        d[hiro + 1] = 12;
        d[hiro + GEAR] = 89;
        d[hiro + 8..hiro + 12].copy_from_slice(&856u32.to_le_bytes());
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Equipment/Hiro/Weapon").unwrap(), "Althena's Sword");
        assert_eq!(doc.view.pointer("/Characters/Hiro/Experience for next level").unwrap(), 856);
        doc.set("/Characters/Hiro/Level", 50.into()).unwrap();
        doc.set("/Equipment/Lucia/Crest 2", "Healing Crest".into()).unwrap();
        doc.set("/Items/Herb/Count", 20.into()).unwrap();
        doc.set("/General/Silver", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((out[hiro + 1], out[STATES + COUNTS + 1]), (50, 20));
        assert_eq!(out[hiro + 6 * STRIDE + GEAR + 28..][..2], 323u16.to_le_bytes());
        assert!(doc.view.pointer("/Characters, save 2").is_none());
        for i in 0..NAMES.len() {
            d[STATES + STATE + CHARACTERS + i * STRIDE + 1] = 9;
        }
        fix(&mut d);
        assert_eq!(parse(&d).unwrap().view.pointer("/Characters, save 2/Lucia/Level").unwrap(), 9);
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
