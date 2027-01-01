//! Final Fantasy I and II for the PlayStation (Final Fantasy Origins), one 8 KiB block per save.
//!
//! In the first game the four characters have records of 0x50 bytes from 0x104, the bag's pairs of
//! item and count start at 0x252, the gil is at 0x320, and the word at 0x4EC is the exclusive or of
//! the words from 0x100 up to it. In the second game nine characters have records of 0x76 bytes from
//! 0x1F8, the steps, gil and play time are at 0x620 and the bag's 64 items at 0x630. Three words from
//! 0x1EC are sums of a part of the file each, with one added for every byte.
//!
//! The item and spell numbers and the order of the values come from the cheat lists at
//! almarsguides.com; the places and sums were worked out from public saves.

use super::fields::{Builder, Checksum, Choices, Kind};
use super::ps1::{is_save, title};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND_1: &str = "Final Fantasy (PlayStation) save";
pub const KIND_2: &str = "Final Fantasy II (PlayStation) save";

const CHECK_1: std::ops::Range<usize> = 0x100..0x4EC;
const PARTY_1: usize = 0x104;
const STRIDE_1: usize = 0x50;
const BAG_1: usize = 0x252;
const BAG_1_SLOTS: usize = 86;
const GIL_1: usize = 0x320;
const CLASSES: [&str; 12] =
    ["Fighter", "Thief", "Monk", "Red Mage", "White Mage", "Black Mage", "Knight", "Ninja", "Master", "Red Wizard", "White Wizard", "Black Wizard"];

/// The bytes each of the second game's sums covers, with its place. The last covers the first two.
const SUMS_2: [(std::ops::Range<usize>, usize); 3] = [(0..0x180, 0x1EC), (0x1F8..0xA48, 0x1F0), (0x180..0x1F4, 0x1F4)];
/// What the load screen shows: one character's name, their HP and most HP, their most MP and MP,
/// the gil and the steps.
const SHOWN_NAME_2: usize = 0x184;
const SHOWN_HP_2: usize = 0x190;
const SHOWN_MP_2: usize = 0x194;
const SHOWN_GIL_2: usize = 0x198;
const SHOWN_STEPS_2: usize = 0x19C;
const PARTY_2: usize = 0x1F8;
const STRIDE_2: usize = 0x76;
const STEPS_2: usize = 0x620;
const GIL_2: usize = 0x624;
const BAG_2: usize = 0x630;
/// An empty hand.
const BARE_HAND: u64 = 0x30;
const SKILLS: [&str; 8] = ["Unarmed", "Daggers", "Swords", "Staves", "Axes", "Spears", "Bows", "Shields"];

/// By number; the empty ones have no name in the lists.
#[rustfmt::skip]
const ITEMS_1: [&str; 0x98] = [
    "", "Lute", "Crown", "Crystal Eye", "Jolt Tonic", "Mystic Key", "Nitro Powder", "Adamantite", "Rosetta Stone", "Star Ruby",
    "Earth Rod", "Levistone", "Bell", "Rat's Tail", "Warp Cube", "Bottled Faerie", "Oxyale", "Canoe", "", "",
    "", "", "", "", "", "", "", "", "", "",
    "", "", "Sleeping Bag", "Tent", "Cottage", "Potion", "Antidote", "Gold Needle", "", "",
    "", "", "", "", "", "", "", "", "", "",
    "", "", "", "", "", "", "", "", "", "",
    "", "", "", "", "Nunchaku", "Knife", "Staff", "Rapier", "Hammer", "Broadsword",
    "Battle Axe", "Scimitar", "Iron Nunchaku", "Dagger", "Crosier", "Saber", "Long Sword", "Great Axe", "Falchion", "Mythril Knife",
    "Mythril Sword", "Mythril Hammer", "Mythril Axe", "Flame Sword", "Ice Brand", "Wyrmkiller", "Claymore", "Sunblade", "Coral Sword", "Werebane",
    "Rune Blade", "Power Staff", "Light Axe", "Healing Staff", "Mage's Staff", "Defender", "Spellbinder", "Vorpal Sword", "Cat Claws", "Thor's Hammer",
    "Venom Blade", "Sasuke", "Excalibur", "Masamune", "", "", "", "", "", "",
    "", "", "Shirt", "Leather Armor", "Chain Mail", "Steel Plate", "Knight's Armor", "Mythril Mail", "Flame Mail", "Ice Armor",
    "Diamond Armor", "Dragon Mail", "Copper Armlet", "Silver Armlet", "Ruby Armlet", "Diamond Armlet", "White Robe", "Black Robe", "Leather Shield", "Iron Shield",
    "Mythril Shield", "Flame Shield", "Ice Shield", "Diamond Shield", "Aegis Shield", "Buckler", "Protect Cape", "Leather Cap", "Helmet", "Grand Helm",
    "Mythril Helm", "Diamond Helm", "Healing Helm", "Ribbon", "Leather Gloves", "Bronze Gloves", "Steel Gloves", "Mythril Gloves", "Gauntlets", "Giant's Gloves",
    "Diamond Gloves", "Protect Ring",
];
#[rustfmt::skip]
const ITEMS_2: [&str; 0xC0] = [
    "", "Ring", "Canoe", "Pass", "Mythril", "SnowCraft", "Goddess's Bell", "Egil's Torch", "Sunfire", "Pendant",
    "Dragon Egg", "White Mask", "Black Mask", "Crystal Rod", "Wind Drake", "Discard", "Potion", "Antidote", "Gold Needle", "Cross",
    "Maiden's Kiss", "Mallet", "Eye Drops", "Phoenix Down", "Elixir", "Ether", "Hi-Potion", "Cottage", "Zephyr's Flute", "Gaia Drum",
    "Garlic", "Unicorn Horn", "Notus", "Sage's Wisdom", "Saint's Spirit", "Hermes", "Silk Web", "Mute Bell", "Hourglass", "Thanatos",
    "Bacchus's Wine", "Acid Bottle", "Slumber Stalk", "Magiconch", "Backstabber", "Mythril Mirror", "Hellfire", "", "", "Buckler",
    "Bronze Shield", "Mythril Shield", "Gold Shield", "Ice Shield", "Flame Shield", "Diamond Shield", "Dragon Shield", "Aegis Shield", "Knife", "Dagger",
    "Mythril Knife", "Main Gauche", "Orichaldagger", "Ripper", "Cat Claws", "Staff", "Mace", "Mythril Mace", "Werebane", "Mage's Staff",
    "Power Staff", "Spellbinder", "Healing Staff", "Diamond Mace", "Javelin", "Spear", "Mythril Spear", "Trident", "Demon Spear", "Flame Lance",
    "Ice Lance", "Thunder Spear", "Holy Lance", "Broadsword", "Long Sword", "Mythril Sword", "Ancient Sword", "Crescent", "Wing Blade", "Blood Sword",
    "Terra Sword", "Flame Sword", "Ice Brand", "Defender", "Sunblade", "Excalibur", "Masamune", "Axe", "Battle Axe", "Mythril Axe",
    "Demon Axe", "Ogrekiller", "Venom Axe", "Rune Axe", "Bow", "Longbow", "Mythril Bow", "Shade Bow", "Flame Bow", "Ice Bow",
    "", "Yoichi's Bow", "Leather Cap", "Bronze Helm", "Mythril Helm", "Titan's Helm", "Flame Helm", "Diamond Helm", "Genji Helm", "Headband",
    "Gold Hairpin", "Ribbon", "Shirt", "Leather Armor", "Bronze Mail", "Mythril Mail", "Golden Mail", "Knight's Armor", "Flame Mail", "Ice Mail",
    "Diamond Mail", "Dragon Mail", "Genji Armor", "Copper Plate", "Silver Plate", "Ruby Plate", "Gold Plate", "Diamond Plate", "White Robe", "Black Robe",
    "Power Sash", "Ninja Suit", "Leather Gloves", "Bronze Gloves", "Mythril Gloves", "Thief's Glove", "Titan's Gloves", "Ice Gloves", "Diamond Gloves", "Genji Gloves",
    "Protect Ring", "Power Armlet", "Fire Scroll", "Bolt Scroll", "Ice Scroll", "Poison Scroll", "Drain Scroll", "Osmose Scroll", "Flare Scroll", "Sleep Scroll",
    "Stun Scroll", "Stop Scroll", "Muddle Scroll", "Blind Scroll", "Curse Scroll", "Toad Scroll", "Break Scroll", "Doom Scroll", "Banish Scroll", "Berserk Scroll",
    "Haste Scroll", "Aura Scroll", "Cure Scroll", "Life Scroll", "Basuna Scroll", "Esuna Scroll", "Barrier Scroll", "Blink Scroll", "Shield Scroll", "Shell Scroll",
    "Wall Scroll", "Dispel Scroll", "Mini Scroll", "Silence Scroll", "Faze Scroll", "Fog Scroll", "Slow Scroll", "Swap Scroll", "Fear Scroll", "Holy Scroll",
    "Warp Scroll", "Ultima Scroll",
];
#[rustfmt::skip]
const SPELLS_2: [&str; 0x29] = [
    "", "Fire", "Bolt", "Ice", "Poison", "Drain", "Osmose", "Flare", "Sleep", "Stun",
    "Stop", "Muddle", "Blind", "Curse", "Toad", "Break", "Doom", "Banish", "Berserk", "Haste",
    "Aura", "Cure", "Life", "Basuna", "Esuna", "Barrier", "Blink", "Shield", "Shell", "Wall",
    "Dispel", "Mini", "Silence", "Faze", "Fog", "Slow", "Swap", "Fear", "Holy", "Warp",
    "Ultima",
];

fn check_1(d: &[u8]) -> [u8; 4] {
    d[CHECK_1].chunks_exact(4).fold([0; 4], |a, w| [a[0] ^ w[0], a[1] ^ w[1], a[2] ^ w[2], a[3] ^ w[3]])
}

fn sum_2(d: &[u8], part: &std::ops::Range<usize>) -> [u8; 4] {
    d[part.clone()].iter().map(|x| u32::from(*x) + 1).sum::<u32>().to_le_bytes()
}

pub fn is_1(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("FF1 FILE") && d[CHECK_1.end..CHECK_1.end + 4] == check_1(d)
}

pub fn is_2(d: &[u8]) -> bool {
    is_save(d, 1) && title(d).starts_with("FF2 FILE") && SUMS_2.iter().all(|(part, at)| d[*at..at + 4] == sum_2(d, part))
}

/// The text of a name, whose capitals start at `upper` and small letters at `upper + 26`.
fn name(b: &[u8], upper: u8) -> String {
    b.iter()
        .filter_map(|c| match c.wrapping_sub(upper) {
            i @ 0..=25 => Some(char::from(b'A' + i)),
            i @ 26..=51 => Some(char::from(b'a' + i - 26)),
            _ => None,
        })
        .collect()
}

/// The rows of the party: each name, with a number when it is blank or taken.
fn rows(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (i, n) in names.enumerate() {
        out.push(if n.is_empty() {
            format!("Character {}", i + 1)
        } else if out.contains(&n) {
            format!("{n} #{}", i + 1)
        } else {
            n
        });
    }
    out
}

/// The names in `list` with a number in `ids`, and an empty place, which has the number `none`.
fn choices(list: &[&str], none: u64, ids: impl Iterator<Item = usize>) -> Choices {
    let mut v = vec![("(empty)".to_string(), none)];
    v.extend(ids.filter(|i| !list[*i].is_empty()).map(|i| (list[i].to_string(), i as u64)));
    Choices::new(&v)
}

pub fn parse_1(d: &[u8]) -> Result<TreeDoc, String> {
    if !is_1(d) {
        return Err(problem!(OtherFile, "not a Final Fantasy (PlayStation) save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Gil"], GIL_1, Kind::U32, 0, 9_999_999);
    b.ranged(&["General", "Steps"], GIL_1 + 8, Kind::U32, 0, 9_999_999);
    let classes = Choices::new(&CLASSES.iter().enumerate().map(|(i, n)| ((*n).to_string(), i as u64)).collect::<Vec<_>>());
    let gear = [
        ("Weapon", choices(&ITEMS_1, 0, 0x40..0x68)),
        ("Shield", choices(&ITEMS_1, 0, 0x80..0x89)),
        ("Head", choices(&ITEMS_1, 0, 0x89..0x90)),
        ("Body", choices(&ITEMS_1, 0, 0x70..0x80)),
        ("Hands", choices(&ITEMS_1, 0, 0x90..0x98)),
    ];
    let at = |i| PARTY_1 + i * STRIDE_1;
    for (i, who) in rows((0..4).map(|i| name(&d[at(i)..at(i) + 8], 0xA1))).iter().enumerate() {
        let r = at(i);
        b.pick_from(&["Characters", who, "Class"], r + 8, Kind::U16, &classes);
        b.ranged(&["Characters", who, "Level"], r + 0x0A, Kind::U16, 1, 99);
        b.ranged(&["Characters", who, "Experience"], r + 0x0C, Kind::U32, 0, 999_999);
        b.ranged(&["Characters", who, "HP"], r + 0x10, Kind::U16, 0, 999);
        b.ranged(&["Characters", who, "Max HP"], r + 0x12, Kind::U16, 1, 999);
        for (k, stat) in ["Strength", "Agility", "Intelligence", "Vitality", "Luck"].iter().enumerate() {
            b.ranged(&["Characters", who, stat], r + 0x24 + k, Kind::U8, 0, 99);
        }
        for (k, col) in ["Level 1", "Level 2", "Level 3", "Level 4", "Level 5", "Level 6", "Level 7", "Level 8"].iter().enumerate() {
            b.ranged(&["Max MP", who, col], r + 0x1C + k, Kind::U8, 0, 99);
        }
        for (k, (part, options)) in gear.iter().enumerate() {
            b.pick_from(&["Equipment", who, part], r + 0x30 + k, Kind::U8, options);
        }
    }
    let items = choices(&ITEMS_1, 0, 1..ITEMS_1.len());
    for i in 0..BAG_1_SLOTS {
        let slot = format!("Item slot {}", i + 1);
        b.pick_from(&["Items", &slot, "Item"], BAG_1 + i * 2, Kind::U8, &items);
        b.ranged(&["Items", &slot, "Count"], BAG_1 + i * 2 + 1, Kind::U8, 0, 99);
    }
    let fix = |d: &mut Vec<u8>| {
        let v = check_1(d);
        d[CHECK_1.end..CHECK_1.end + 4].copy_from_slice(&v);
    };
    Ok(b.finish(KIND_1, Checksum::Custom(fix)).with_note(tx("Close the emulator first.")))
}

/// The record of the character the load screen shows: the first with that name and those MP.
fn shown_2(d: &[u8]) -> Option<usize> {
    (0..9).map(|i| PARTY_2 + i * STRIDE_2).find(|r| {
        d[r + 2..r + 10] == d[SHOWN_NAME_2..SHOWN_NAME_2 + 8] && d[r + 0x0E..r + 0x10] == d[SHOWN_MP_2 + 2..SHOWN_MP_2 + 4] && d[r + 0x10..r + 0x12] == d[SHOWN_MP_2..SHOWN_MP_2 + 2]
    })
}

pub fn parse_2(d: &[u8]) -> Result<TreeDoc, String> {
    if !is_2(d) {
        return Err(problem!(OtherFile, "not a Final Fantasy II (PlayStation) save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Gil"], GIL_2, Kind::U32, 0, 99_999_999);
    b.ranged(&["General", "Steps"], STEPS_2, Kind::U32, 0, 9_999_999);
    let hand = choices(&ITEMS_2, BARE_HAND, 0x31..0x70);
    let items = choices(&ITEMS_2, 0, 1..ITEMS_2.len());
    let head = choices(&ITEMS_2, 0, 0x70..0x7A);
    let body = choices(&ITEMS_2, 0, 0x7A..0x8E);
    let hands = choices(&ITEMS_2, 0, 0x8E..0x98);
    let gear = [("Right hand", &hand), ("Left hand", &hand), ("Head", &head), ("Body", &body), ("Hands", &hands), ("Item 1", &items), ("Item 2", &items)];
    let spells = choices(&SPELLS_2, 0, 1..SPELLS_2.len());
    let at = |i| PARTY_2 + i * STRIDE_2;
    let shown = shown_2(d);
    for (i, who) in rows((0..9).map(|i| name(&d[at(i) + 2..at(i) + 10], 0x0A))).iter().enumerate() {
        let r = at(i);
        for (k, col) in ["HP", "Max HP", "MP", "Max MP"].into_iter().enumerate() {
            b.ranged(&["Characters", who, col], r + 0x0A + k * 2, Kind::U16, 0, if k < 2 { 9999 } else { 999 });
        }
        if shown == Some(r) {
            b.mirror(&["Characters", who, "MP"], SHOWN_MP_2 + 2);
            b.mirror(&["Characters", who, "Max MP"], SHOWN_MP_2);
            // Which of the two HP comes first can only be told where they differ; `fix_2` sees to
            // two that are the same.
            let (hp, most) = (&d[r + 0x0A..r + 0x0C], &d[r + 0x0C..r + 0x0E]);
            let copy = [&d[SHOWN_HP_2..SHOWN_HP_2 + 2], &d[SHOWN_HP_2 + 2..SHOWN_HP_2 + 4]];
            if hp != most && (copy == [hp, most] || copy == [most, hp]) {
                let first = usize::from(copy[0] != hp) * 2;
                b.mirror(&["Characters", who, "HP"], SHOWN_HP_2 + first);
                b.mirror(&["Characters", who, "Max HP"], SHOWN_HP_2 + 2 - first);
            }
        }
        for (k, stat) in ["Strength", "Agility", "Endurance", "Intelligence", "Spirit", "Magic"].iter().enumerate() {
            b.ranged(&["Characters", who, stat], r + 0x12 + k, Kind::U8, 0, 99);
        }
        for (k, (part, options)) in gear.iter().enumerate() {
            b.pick_from(&["Equipment", who, part], r + 0x1B + k, Kind::U8, options);
        }
        for (k, skill) in SKILLS.iter().enumerate() {
            b.ranged(&["Weapon skills", who, skill], r + 0x43 + k * 2, Kind::U8, 1, 16);
        }
        for k in 0..16 {
            let row = format!("{who} {}", k + 1);
            b.pick_from(&["Spells", &row, "Spell"], r + 0x32 + k, Kind::U8, &spells);
            b.ranged(&["Spells", &row, "Level"], r + 0x53 + k * 2, Kind::U8, 1, 16);
            b.ranged(&["Spells", &row, "Experience"], r + 0x52 + k * 2, Kind::U8, 0, 99);
        }
    }
    for i in 0..64 {
        b.pick_from(&["Items", &format!("Item slot {}", i + 1), "Item"], BAG_2 + i, Kind::U8, &items);
    }
    Ok(b.finish(KIND_2, Checksum::Custom(fix_2)).with_note(tx("Close the emulator first.")))
}

fn fix_2(d: &mut Vec<u8>) {
    d.copy_within(GIL_2..GIL_2 + 4, SHOWN_GIL_2);
    d.copy_within(STEPS_2..STEPS_2 + 4, SHOWN_STEPS_2);
    if let Some(r) = shown_2(d).filter(|r| d[r + 0x0A..r + 0x0C] == d[r + 0x0C..r + 0x0E]) {
        d.copy_within(r + 0x0A..r + 0x0E, SHOWN_HP_2);
    }
    for (part, at) in SUMS_2 {
        let v = sum_2(d, &part);
        d[at..at + 4].copy_from_slice(&v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(game: u16) -> Vec<u8> {
        let mut d = vec![0u8; 0x2000];
        d[..4].copy_from_slice(b"SC\x11\x01");
        for (i, w) in [0x8265u16, 0x8265, 0x824F + game, 0x8140, 0x8265, 0x8268, 0x826B, 0x8264].iter().enumerate() {
            d[4 + i * 2..6 + i * 2].copy_from_slice(&w.to_be_bytes());
        }
        d
    }

    #[test]
    fn first_game() {
        let mut d = block(1);
        for i in 0..4 {
            let r = PARTY_1 + i * STRIDE_1;
            d[r..r + 5].copy_from_slice(&[0xA3, 0xC3, 0xBE, 0xFF, 0xFF]);
            d[r + 0x0A] = 5;
        }
        d[PARTY_1 + 0x30] = 0x57;
        d[BAG_1..BAG_1 + 2].copy_from_slice(&[0x23, 9]);
        let v = check_1(&d);
        d[CHECK_1.end..CHECK_1.end + 4].copy_from_slice(&v);
        let mut doc = parse_1(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Equipment/Cid/Weapon").unwrap(), "Sunblade");
        doc.set("/Characters/Cid #4/Level", 50.into()).unwrap();
        doc.set("/Characters/Cid/Strength", 20.into()).unwrap();
        doc.set("/Characters/Cid/Agility", 5.into()).unwrap();
        doc.set("/Items/Item slot 1/Count", 99.into()).unwrap();
        doc.set("/General/Gil", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(is_1(&out));
        assert_eq!(out[PARTY_1 + 0x24..PARTY_1 + 0x26], [20, 5]);
        assert_eq!((out[0x1FE], out[BAG_1 + 1], out[GIL_1 + 2]), (50, 99, 1));
        d[CHECK_1.end] ^= 1;
        assert!(!is_1(&d));
    }

    #[test]
    fn second_game() {
        let mut d = block(2);
        for i in 0..9 {
            let r = PARTY_2 + i * STRIDE_2;
            d[r + 2..r + 5].copy_from_slice(&[0x0A + i as u8, 0x24, 0xFF]);
            d[r + 0x1B..r + 0x1D].fill(0x30);
            d[r + 0x42..r + 0x72].iter_mut().skip(1).step_by(2).for_each(|x| *x = 1);
        }
        // The load screen shows the first character.
        d.copy_within(PARTY_2 + 2..PARTY_2 + 10, SHOWN_NAME_2);
        fix_2(&mut d);
        let mut doc = parse_2(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Equipment/Aa/Left hand").unwrap(), "(empty)");
        doc.set("/Equipment/Aa/Right hand", "Excalibur".into()).unwrap();
        doc.set("/Weapon skills/Aa/Swords", 16.into()).unwrap();
        doc.set("/Spells/Ba 2/Spell", "Ultima".into()).unwrap();
        doc.set("/General/Gil", 70_000.into()).unwrap();
        doc.set("/Characters/Aa/Max MP", 321.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(is_2(&out));
        assert_eq!(out[0x194..0x196], 321u16.to_le_bytes());
        assert_eq!((out[PARTY_2 + 0x1B], out[PARTY_2 + 0x47], out[PARTY_2 + STRIDE_2 + 0x33]), (0x5F, 16, 0x28));
        assert_eq!(out[GIL_2..GIL_2 + 4], out[SHOWN_GIL_2..SHOWN_GIL_2 + 4]);
        d[0x700] ^= 1;
        assert!(!is_2(&d));
    }

    /// The load screen's part and Firion's record as the game writes them, with these HP, most
    /// HP, MP and most MP, and the shown HP pair.
    fn firion(now: [u16; 4], shown: [u16; 2]) -> Vec<u8> {
        let name = [0x0F, 0x2C, 0x35, 0x2C, 0x32, 0x31, 0xFF, 0xFF];
        let mut d = block(2);
        d[0x180] = 1;
        d[0x184..0x18C].copy_from_slice(&name);
        d[0x1FA..0x202].copy_from_slice(&name);
        for (i, v) in now.iter().enumerate() {
            d[0x202 + i * 2..0x204 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in [shown[0], shown[1], now[3], now[2]].iter().enumerate() {
            d[0x190 + i * 2..0x192 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        fix_2(&mut d);
        d
    }

    fn after(d: &[u8], edits: &[(&str, u16)]) -> [u16; 4] {
        let mut doc = parse_2(d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        for (col, v) in edits {
            doc.set(&format!("/Characters/Firion/{col}"), (*v).into()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        assert!(is_2(&out));
        [0x190, 0x192, 0x194, 0x196].map(|at| u16::from_le_bytes([out[at], out[at + 1]]))
    }

    #[test]
    fn the_load_screen_shows_the_new_hp_and_mp() {
        let full = firion([2890, 2890, 430, 577], [2890, 2890]);
        assert_eq!(after(&full, &[("MP", 400), ("Max MP", 600)]), [2890, 2890, 600, 400]);
        assert_eq!(after(&full, &[("HP", 9999), ("Max HP", 9999)]), [9999, 9999, 577, 430]);
        // The two HP were the same, so it can't be told which copy this one is.
        assert_eq!(after(&full, &[("HP", 1234)]), [2890, 2890, 577, 430]);
        assert_eq!(after(&firion([100, 2890, 430, 577], [100, 2890]), &[("HP", 1234)]), [1234, 2890, 577, 430]);
        assert_eq!(after(&firion([100, 2890, 430, 577], [2890, 100]), &[("HP", 1234)]), [2890, 1234, 577, 430]);
    }
}
