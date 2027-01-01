//! Summon Night: Swordcraft Story 1 and 2 for the Game Boy Advance: 8 KiB of save memory that some
//! programs write with every 8 bytes the other way around, so a file is turned first if it has to be.
//! Each of the two slots has a name at 0x10 times its number ("SNCSS___FILE1___",
//! "SNCSS2_FILE1_NAY").
//!
//! In the first game slots of 0xa80 bytes start at 0x30. Eight u32s at 0x9c4 of a slot are the
//! sums of the u32s in eight blocks of it. The second block has the experience and the items, the
//! third the money. In the second game slots of 0xee0 bytes start at 0x140, each with a CRC-16
//! (0x8408) of the slot in its first two bytes, which count as 0xffff like the two after them.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND_1: &str = "Summon Night: Swordcraft Story save";
pub const KIND_2: &str = "Summon Night: Swordcraft Story 2 save";

const SIZE: usize = 0x2000;
/// The two blocks of the first game whose values can be changed, with the place of their sums.
const BLOCKS: [(Range<usize>, usize); 2] = [(0x78..0x398, 0x9C8), (0x3DC..0x45C, 0x9CC)];
const ITEMS: usize = 0x2CF;

/// The items in the order of the bag.
#[rustfmt::skip]
const ITEM_NAMES: [&str; 139] = [
    "Siltrn Water", "Wheatgrass Juice", "Banana Smoothie", "Tomato Juice", "Bandage", "Kicker Potion", "Klotzen Potion", "Med Kit", "Amulet", "Summon Charm",
    "Mild Spice", "Red Hot Spice", "Naan Bread", "Mild Curry", "Red Hot Curry", "Mystic Ore", "Weapon Shard (S)", "Weapon Shard (M)", "Weapon Shard (L)",
    "Small Tinder", "Portable Canteen", "Red Lantern", "Fire Starter", "Oni Hibachi", "Lava Stone", "Crimson Magatama", "Blazing Ore", "Fire Dragon Fang",
    "Coffee Mug", "Small Faucet", "Blue Flask", "Water Pistol", "Water Tank", "Glacier Stone", "Indigo Magatama", "Deep Sea Ore", "Sea Dragon Scale",
    "Heatsink", "Cooling Fan", "Mini Fan", "Nobile Iron Fan", "Large Fan", "Wind Fossil", "Emerald Magatama", "Gale Ore", "Wyvern Talon", "Large Bolt",
    "Gear Parts", "Core Parts", "Conductor Rod", "Small Generator", "Electric Stone", "Golden Magatama", "Magnetic Ore", "Machinawyrm Bolt", "Iron Ore",
    "Martial Ore", "Beast Fossils", "Dragon Fossils", "Red Seed", "Shiny Shell", "Feather Ornament", "Curved Horn", "Oni Horn", "Rigid Scale", "Green Bucket",
    "Big Furball", "Clogged Tube", "Cursed Ware", "Overpriced Pot", "Eerie Mask", "Steel Plate", "Large Fishhook", "Burnt Scale", "Large Scale", "Matchbox",
    "Bottomless Cup", "Broken Fan", "Small Bolt", "Mineral Ring", "Iron Ring", "Gold Ring", "Jewel Ring", "Silver Ring", "Toy Ring", "Pumpkin Ring",
    "Spiral Ring", "Gem Ring", "Fighter's Ring", "Dragon Ring", "Ancient Ring", "CraftLord Ring", "Fireproof Ring", "Flameproof Ring", "Mineral Bracelet",
    "Iron Bracelet", "Gold Bracelet", "Jewel Bracelet", "Silver Bracelet", "Thunder Bracelet", "Arm Supporter", "Wrist Band", "Steel Bracelet",
    "Pumpkin Bracelet", "Crimson Bracelet", "Ancient Bracelet", "CraftLord Bracelet", "Water Bracelet", "Marine Bracelet", "Leather Shoes", "Miner's Boots",
    "Fur Boots", "Light Shoes", "Feather Boots", "Sandals", "Beat Shoes", "Black Boots", "Spiked Shoes", "Wind Boots", "Black Greaves", "Ancient Boots",
    "CraftLord Boots", "Windproof Shoes", "Windproof Boots", "Iron Necklace", "Gold Necklace", "Jewel Necklace", "Silver Necklace", "Fan Belt",
    "Coral Necklace", "Fang Necklace", "Crimson Beads", "Magatama Necklet", "Steel Necklace", "Dragon Necklet", "Ancient Necklet", "CraftLord Amulet",
    "Lightning Amulet", "Storm Amulet",
];

#[derive(Clone, Copy, PartialEq)]
enum Game {
    First,
    Second,
}

impl Game {
    fn of(d: &[u8]) -> Option<Game> {
        let named = |by: &[u8]| (0..2).any(|i| d[0x10 * i..].starts_with(by));
        if named(b"SNCSS___FILE") {
            Some(Game::First)
        } else {
            named(b"SNCSS2_FILE").then_some(Game::Second)
        }
    }

    fn slot(self, i: usize) -> Range<usize> {
        let (first, size) = if self == Game::First { (0x30, 0xA80) } else { (0x140, 0xEE0) };
        first + i * size..first + (i + 1) * size
    }

    /// Writes the checksums of a slot. True when they were right already.
    fn sign(self, s: &mut [u8]) -> bool {
        match self {
            Game::First => BLOCKS.iter().fold(true, |good, (block, at)| {
                let sum = s[block.clone()].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])));
                let was = s[*at..at + 4].to_vec();
                s[*at..at + 4].copy_from_slice(&sum.to_le_bytes());
                good && was == sum.to_le_bytes()
            }),
            Game::Second => {
                let step = |c: u16, b: u8| (0..8).fold(c ^ u16::from(b), |c, _| if c & 1 != 0 { c >> 1 ^ 0x8408 } else { c >> 1 });
                let sum = s[4..].iter().fold([0xFF; 4].into_iter().fold(0xFFFF, step), |c, b| step(c, *b));
                let was = [s[0], s[1]];
                s[..2].copy_from_slice(&sum.to_le_bytes());
                was == sum.to_le_bytes()
            }
        }
    }

    fn used(self, d: &[u8]) -> Vec<usize> {
        let name = |i: usize| d[0x10 * i..].starts_with(b"SNCSS") && d[0x10 * i + 7..].starts_with(if self == Game::First { b"_FILE" } else { b"FILE" });
        (0..2).filter(|i| name(*i) && d[self.slot(*i)].iter().any(|b| *b != 0) && self.sign(&mut d[self.slot(*i)].to_vec())).collect()
    }
}

fn turned(d: &[u8]) -> Vec<u8> {
    let mut d = d.to_vec();
    d[..SIZE].chunks_exact_mut(8).for_each(|c| c.reverse());
    d
}

/// The save the right way around, and whether it had to be turned.
fn upright(d: &[u8]) -> Option<(Vec<u8>, bool, Game)> {
    if !matches!(d.len(), SIZE | 0x10000) {
        return None;
    }
    if let Some(g) = Game::of(d) {
        return Some((d.to_vec(), false, g));
    }
    let d = turned(d);
    Game::of(&d).map(|g| (d, true, g))
}

pub fn looks_like(d: &[u8]) -> bool {
    upright(d).is_some_and(|(d, _, g)| !g.used(&d).is_empty())
}

/// The file with the checksums of the slots that were good before made good again.
fn put(file: &[u8], plain: &[u8]) -> Vec<u8> {
    let Some((old, turn, game)) = upright(file) else { return file.to_vec() };
    let mut d = plain.to_vec();
    for i in game.used(&old) {
        game.sign(&mut d[game.slot(i)]);
    }
    if turn { turned(&d) } else { d }
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let (d, _, game) = upright(file).ok_or(problem!(OtherFile, "not a Summon Night: Swordcraft Story save"))?;
    let used = game.used(&d);
    if used.is_empty() {
        return Err(problem!(Missing, "no slot of the save is in use").into());
    }
    let mut b = Builder::new(&d);
    b.inside(file, put);
    b.info(&["Info", "Slots in use"], used.len());
    for i in used {
        let at = game.slot(i).start;
        let slot = format!("Slot {}", i + 1);
        let mut value = |name, off, kind, hi| b.ranged(&[&slot, name], at + off, kind, 0, hi);
        if game == Game::Second {
            value("Money", 0xD28, Kind::U32, 9_999_999);
            value("HP", 0x824, Kind::U16, 9999);
            value("Max HP", 0x822, Kind::U16, 9999);
            b.open(&[&slot, "Fishing points"], at + 0xD76, Kind::U16);
            continue;
        }
        value("Money", 0x3E8, Kind::U32, 99_999_999);
        value("Experience", 0xB8, Kind::U32, 99_999_999);
        value("Guardian beast experience", 0x198, Kind::U32, 99_999_999);
        for (n, name) in ITEM_NAMES.iter().enumerate() {
            b.ranged(&[&slot, "Items", name, "Quantity"], at + ITEMS + n, Kind::U8, 0, 99);
        }
    }
    let kind = if game == Game::First { KIND_1 } else { KIND_2 };
    Ok(b.finish(kind, Checksum::None).with_note(crate::i18n::tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(game: Game) -> Vec<u8> {
        let mut d = vec![0xFF; SIZE];
        for i in 0..2 {
            let name = if game == Game::First { "SNCSS___FILE1___" } else { "SNCSS2_FILE1_NAY" };
            d[0x10 * i..0x10 * i + 16].copy_from_slice(name.as_bytes());
            let s = &mut d[game.slot(i)];
            s.fill(0);
            s[0x3E8] = 7;
            s[0xD0] = 1 + i as u8;
            game.sign(s);
        }
        d
    }

    #[test]
    fn both_ways_around_can_be_edited() {
        for (game, money) in [(Game::First, 0x3E8), (Game::Second, 0xD28)] {
            let d = made(game);
            for (file, turn) in [(d.clone(), false), (turned(&d), true)] {
                let mut t = parse(&file).unwrap();
                assert_eq!(t.to_bytes().unwrap(), file);
                t.set("/Slot 2/Money", 123_456.into()).unwrap();
                let new = t.to_bytes().unwrap();
                let new = if turn { turned(&new) } else { new };
                assert_eq!(new[game.slot(1).start + money..][..4], 123_456u32.to_le_bytes());
                assert_eq!(new[..game.slot(0).end], d[..game.slot(0).end]);
                assert_eq!(game.used(&new), [0, 1]);
            }
        }
    }

    #[test]
    fn items_have_their_places() {
        let mut t = parse(&made(Game::First)).unwrap();
        t.set("/Slot 1/Items/Storm Amulet/Quantity", 5.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap()[0x30 + 0x359], 5);
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = made(Game::First);
        d[0x30 + 0x80] ^= 1;
        d[0x30 + 0xA80 + 0x80] ^= 1;
        assert!(!looks_like(&d) && !looks_like(&d[..0x1000]) && !looks_like(&[]) && !looks_like(&vec![0; SIZE]));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        for game in [Game::First, Game::Second] {
            crate::edit_fuzz::edits_hold("game.sav", &made(game), 10);
        }
    }
}
