//! Persona 2: Eternal Punishment for the PlayStation, three 8 KiB blocks per save. The money is at
//! 0x3C58 and the casino tokens at 0x3C5C, then one byte for the count of every item from 0x3C60,
//! the tarot cards from 0x3E96 and seven character records of 0x54 bytes from 0x4E48. The 32-bit
//! word at 0x56CC is the sum of the bytes from 0x238 up to it.
//!
//! The item and card numbers come from the published cheat lists (cheatcc.com, almarsguides.com);
//! the places were worked out from those addresses and public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::tree::TreeDoc;

pub const KIND: &str = "Persona 2: Eternal Punishment save";

const DATA: usize = 0x238;
const SUM: usize = 0x56CC;
const MONEY: usize = 0x3C58;
const TOKENS: usize = 0x3C5C;
const ITEMS: usize = 0x3C60;
const CARDS: usize = 0x3E96;
const CHARACTERS: usize = 0x4E48;
const STRIDE: usize = 0x54;
const CARD_NAMES: [&str; 23] = [
    "Magician", "Priestess", "Empress", "Emperor", "Hierophant", "Lovers", "Chariot", "Strength", "Hermit", "Fortune", "Justice", "Hanged Man", "Death", "Temperance", "Devil", "Tower", "Star", "Moon", "Sun",
    "Judgement", "World", "Joker", "Free Tarot",
];
/// Each character with the numbers of the weapons they use.
const NAMES: [(&str, std::ops::Range<usize>); 7] =
    [("Maya", 229..257), ("Ulala", 269..295), ("Katsuya", 229..257), ("Baofu", 309..333), ("Nate", 349..367), ("Ellen", 389..404), ("Tatsuya", 349..367)];
const ACCESSORIES: std::ops::Range<usize> = 127..182;
const HELMETS: std::ops::Range<usize> = 432..448;
const ARMOR: std::ops::Range<usize> = 474..501;
const SHOES: std::ops::Range<usize> = 519..538;
/// By number; the empty ones have no name in the lists.
#[rustfmt::skip]
const ITEM_NAMES: [&str; 538] = ["(empty)", "Medicine", "Medical Powder", "4D Eraser", "Gala-Gala Drink", "Yamatano Drink", "Mystic Peach", "Gem", "Gem Ring", "Snuff Soul", "Soul Forever", "Chewing Soul", "Limitless Soul", "Precious Egg", "Hiranya", "Ball of Returning", "Incense of Life", "Crisis Powder", "Do or Die", "Antidote", "Sedative", "Awaken G", "Lucky Bag", "Miracle Soda", "Soma", "Muscle Drink", "Bacchus Drink", "", "Eternal Desire", "", "", "", "STR Incense", "VIT Incense", "TEC Incense", "AGI Incense", "LUC Incense", "HP Incense", "SP Incense", "ALL Incense", "Growth Hammer", "", "", "", "Bead of Fire", "Bead of Flame", "Bead of Water", "Bead of Torrent", "Bead of Wind", "Bead of Hurricane", "Bead of Earth", "Bead of Earthquake", "Bead of Ice", "Bead of Lightning", "Bead of Heat", "Bead of Impact", "Bead of Torment", "Bead of Shockwave", "Bead of Pressure", "Explosive Bead", "Bead of Devastation", "Bead of Annihilation", "Bead of Holiness", "Bead of Darkness", "Bead of Power", "Bead of Protection", "Bead of Magic Power", "Bead of Magic Wall", "Bead of Speed", "Anti-Force Bead", "Anti-Magic Bead", "Seed of Escape", "Run Away", "Silver Manisha", "", "", "Clean Salt", "Disguise Goods", "Devil's Capote", "Item Breeder", "Awaken", "Golden Honey", "", "", "Battle Master", "Miracle Magazine", "Fantasy World", "Sumaru Magazine", "Sumaru Magazine 2", "", "Legenbright", "Akashic Ring", "Beyondite", "Meteorite S", "Rainbow Piece", "Dream Droplet", "Moon Stone", "Sun Stone", "Obsidian", "Hihi-irokane", "Orichalch", "Mithril Silver", "Damascus Steel", "Tenshou Coin", "", "", "CD 1", "CD 2", "CD 3", "CD 4", "CD 5", "CD 6", "CD 7", "CD 8", "CD 9", "CD 10", "CD 11", "CD 12", "CD 13", "CD 14", "CD 15", "CD 16", "CD 17", "CD 18", "Secret CD 1", "Secret CD 2", "", "Good Luck Bunny", "Sunglasses", "Silver Earring", "Protector", "Diamond Ring", "Magenta Choker", "Crimson Choker", "Power Bracelet", "Strength Bracelet", "Carma Ring", "Saffron Earring", "Tangerine Earring", "Stamina Ring", "Amulet", "Ring of Admirer", "Orchid Lariette", "Iris Lariette", "Skill Earring", "Technical Earring", "Master Earring", "Sky Barrette", "Navy Blue Ornament", "Speed Anklet", "High Speed Anklet", "Anotheright", "White Bandana", "Pure White Bandana", "Happy Pendant", "Hadda Pendant", "Miracle Object", "Go Go Tasuki", "Panther Choker", "Falcon Choker", "Dragon Choker", "Soldier's Manual", "Leader's Manual", "Warlord's Manual", "War God's Manual", "Strength Source", "Vitality Source", "Technique Source", "Agility Source", "Lucky Source", "Hit Point Source", "Spirit Source", "All-Round Earring", "Synchronize Gear", "Mutation Gear", "Adjustment Gear", "Solving Orb", "Free Catch", "Police Glove", "Dragon Charm", "Emerald Ring", "Crystal Ring", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "New Nanbu", "Colt Pony", "Astral Falcon", "Beretta M93R", "Sauer P229", "AMT Hardballer", "AutoMag Five", "Buster Shot", "Dark Side", "Metal Snake", "Blue Panther", "Black Unicorn", "Hell Gate", "Grim Reaper", "Legendary Handgun", "Dead End", "Legendary Zip Gun", "Megido Fire", "Future War", "Give and Break", "Vampire", "Dragoon", "Penta-Spirit", "Super Nova", "Meteor Dragoon", "S&W Magma", "Pipe Fox", "Gun of Might", "", "", "", "", "", "", "", "", "", "", "", "", "Boxing Glove", "Kakute", "Metal Glove", "Guardian Knuckle", "Jamadhar", "Yaminade Glove", "Beat Device", "Burning Knuckle", "Dash Knuckle", "Core Hand", "Delta Knuckle", "Karula Claw", "Ixchel's Nail", "Legendary Glove", "Fist of Darkness", "Legendary Mitten", "Fist of Godliness", "Damascus Hand", "Luna Hand", "Sol Hand", "Life Force", "Viper", "Spiral Nemesis", "Meow Claw", "Taping", "Ogre Hand", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Game Coin", "Future Coin", "Heiji's Coin", "Justice Coin", "Coin the Great", "Mandlar", "Hell Cash", "Round Edge", "Cross Medal", "Spinning", "Magical Coin", "Star Medal", "Billion Maka Coin", "Legendary Coin", "Gougasha", "Legendary Penny", "Nayuta", "Greedy", "Gambler", "Shining Coin", "Orichalch Coin", "Micro Chakram", "$1 Coin", "Striker", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Karasu Tengu Maru", "Kotetsu", "Zweihander", "Shichisei Sword", "Eighty Eight Lords", "Kamudo no Tsurugi", "Sword of Sage", "Totsuka no Tsurugi", "Legendary Katana", "Victory", "Dull Katana", "Laevateinn", "Damascus Sword", "Kusanagino Tsurugi", "Musou Ken", "Soshu Masamune", "Plasma Sword", "Myohou Muramasa", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Epee Rapieree", "Mail Piercing", "Raitel Pallasch", "Filangi", "Shamsheer", "Luna Blade", "Legendary Rapier", "Paradoxer", "Legendary Rapoor", "Genesis", "Sword Breaker", "Star Freezer", "Absorblade", "Soul Starver", "Sol Blade", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Cowboy Hat", "Chain Coif", "Spangenhelm", "Star-White Helmet", "Shinshuku Helmet", "Genji Helmet", "Full-Face", "Gale Gear", "Princess Crown", "Mystique Helmet", "Training Helmet", "Magical Hair Piece", "Helmet of Eternity", "Mechanical Hat", "Glistening Mane", "Windreading Helmet", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Casual Shirt", "Silver Dress", "Sexy Suit", "Velour Two-Piece", "Dark Suit", "Gold Suit", "Hard Jacket", "Chain Mail", "Brigandine", "Golden White Armor", "Sage's Cloak", "Genji Armor", "Drunkard Suit", "Yama Dress", "Maximilian", "Angel Robe", "Novel Armor", "Gesetsusan", "Mithril Armor", "Hihi-irokane Armor", "The Gorgeous", "Hide Cloak", "Nature's Cloak", "Aurora Armor", "Woman Powered", "Best Dresser", "Guzei Armor", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "Long Boots", "Suede Boots", "Half Boots", "Leather Boots", "Cowboy Boots", "Mesh Stockings", "Protect Boots", "Parade Boots", "Fluted Leg", "Genji Leg Guards", "Quick Pumps", "Benkei's Greaves", "Black Leg Guards", "Wizard's Sandals", "Goddess Leg", "Tengu's Clogs", "Thule Greaves", "Achilles' Greaves", "Angel Leg"];

fn sum(d: &[u8]) -> u32 {
    d[DATA..SUM].iter().map(|x| u32::from(*x)).sum()
}

pub fn looks_like(d: &[u8]) -> bool {
    is_save(d, 3) && title(d).starts_with("Persona2") && d[SUM..SUM + 4] == sum(d).to_le_bytes()
}

/// The named items in `ids`, and an empty place.
fn choices(ids: std::ops::Range<usize>) -> Choices {
    Choices::new(&std::iter::once(0).chain(ids).filter(|i| !ITEM_NAMES[*i].is_empty()).map(|i| (ITEM_NAMES[i].to_string(), i as u64)).collect::<Vec<_>>())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_like(d) {
        return Err(problem!(OtherFile, "not a Persona 2: Eternal Punishment save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Money"], MONEY, Kind::U32, 0, 99_999_999);
    b.ranged(&["General", "Casino tokens"], TOKENS, Kind::U32, 0, 9_999_999);
    let (helmets, armor, shoes, accessories) = (choices(HELMETS), choices(ARMOR), choices(SHOES), choices(ACCESSORIES));
    for (i, (who, weapons)) in NAMES.into_iter().enumerate() {
        let at = CHARACTERS + i * STRIDE;
        b.ranged(&["Characters", who, "Level"], at + 5, Kind::U8, 1, 99);
        b.ranged(&["Characters", who, "Experience"], at + 0x14, Kind::U32, 0, 9_999_999);
        b.ranged(&["Characters", who, "Experience to next level"], at + 0x18, Kind::U32, 0, 9_999_999);
        for (k, name) in ["HP", "Max HP", "SP", "Max SP"].iter().enumerate() {
            b.ranged(&["Characters", who, name], at + 0x0C + k * 2, Kind::U16, 0, 999);
        }
        for (k, name) in ["Strength", "Vitality", "Technique", "Agility", "Luck"].iter().enumerate() {
            b.ranged(&["Stats", who, name], at + 6 + k, Kind::U8, 1, 99);
        }
        let weapons = choices(weapons);
        for (k, (part, options)) in [("Weapon", &weapons), ("Helmet", &helmets), ("Armor", &armor), ("Shoes", &shoes), ("Accessory", &accessories)].into_iter().enumerate() {
            b.pick_from(&["Equipment", who, part], at + 0x40 + k * 2, Kind::U16, options);
        }
    }
    for (i, name) in CARD_NAMES.iter().enumerate() {
        b.ranged(&["Tarot cards", name, "Count"], CARDS + i * 2, Kind::U16, 0, 999);
    }
    for (i, name) in ITEM_NAMES.iter().enumerate().skip(1).filter(|(_, n)| !n.is_empty()) {
        b.ranged(&["Items", name, "Count"], ITEMS + i, Kind::U8, 0, 99);
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first. Experience and experience to next level add up to what the next level needs: take from one what you add to the other, and change the level only with both.")))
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
        let mut d = vec![0u8; 0x6000];
        d[..4].copy_from_slice(b"SC\x13\x03");
        for (i, c) in b"Persona2".iter().enumerate() {
            let w: u16 = match c {
                b'2' => 0x8251,
                b'P' => 0x826F,
                _ => 0x8281 + u16::from(c - b'a'),
            };
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        let ellen = CHARACTERS + 5 * STRIDE;
        d[ellen + 5] = 20;
        d[ellen + 0x40..ellen + 0x42].copy_from_slice(&389u16.to_le_bytes());
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Equipment/Ellen/Weapon").unwrap(), "Epee Rapieree");
        doc.set("/Equipment/Ellen/Weapon", "Sol Blade".into()).unwrap();
        doc.set("/Items/Medicine/Count", 9.into()).unwrap();
        doc.set("/Tarot cards/Free Tarot/Count", 999.into()).unwrap();
        doc.set("/General/Money", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_like(&out));
        assert_eq!((out[ITEMS + 1], out[CARDS + 44], out[ellen + 0x40]), (9, 0xE7, 147));
        d[SUM] ^= 1;
        assert!(!looks_like(&d));
    }
}
