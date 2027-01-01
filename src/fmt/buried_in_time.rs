//! The Journeyman Project 2: Buried in Time (`<name>.sav`, 1,147 bytes, the same from the game
//! and from ScummVM): the place, 1,024 bytes of what has happened, and up to 50 things carried.
//! The order of the values is ScummVM's (`engines/buried`, GPL-3.0, see THIRD_PARTY_NOTICES.md).

use super::bytes::{put16, u16_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Buried in Time save";
const SIZE: usize = 1147;
const MAGIC: &[u8] = b"BITMPC\0";
const PLACE: usize = 9;
const EVENTS: usize = PLACE + 12;
const COUNT: usize = EVENTS + 1024;
const SLOTS: usize = 50;
/// Where the player is, by the first number of the place.
const ERAS: [&str; 7] = ["Chateau Gaillard", "Chichen Itza", "Missile silo", "Gage's apartment", "Da Vinci's studio", "Farnstein space station", "Krynn embassy"];
/// The air left in the suit, and the refills the station holds.
const OXYGEN: usize = EVENTS + 167;
const REFILLS: usize = EVENTS + 172;
const WALKTHROUGH: usize = EVENTS + 500;
/// The deeds the score counts, a byte each.
const DEEDS: usize = EVENTS + 300;
const DEED_NAMES: [&str; 35] = [
    "Got the Translate BioChip",
    "Entered the space station",
    "Downloaded Arthur",
    "Found the sculpture diagram",
    "Entered the keep",
    "Got the key from the smithy",
    "Entered the treasure room",
    "Found the sword diamond",
    "Made the siege cycle",
    "Entered the codex tower",
    "Logged the codex evidence",
    "Entered the main cavern",
    "Got the wealth god's piece",
    "Got the rain god's piece",
    "Got the war god's piece",
    "Completed the death god",
    "Eliminated Agent 3",
    "Transported to Krynn",
    "Got the Krynn artifacts",
    "Defeated Icarus",
    "Research: Louvre report",
    "Research: high bidder",
    "Research: appeal",
    "Research: update",
    "Research: jumpsuit (INN)",
    "Research: jumpsuit (BioChip)",
    "Research: Michelle",
    "Research: Michelle's background",
    "Research: lens filter",
    "Research: castle footprint",
    "Research: Da Vinci footprint",
    "Research: morph sculpture",
    "Research: environ cartridge",
    "Research: Agent 3's note",
    "Research: Agent 3 at Da Vinci's",
];
/// Everything that can be carried, by number (two of them were never used).
const ITEMS: [&str; 46] = [
    "Balcony Key",
    "AI BioChip",
    "Blank BioChip",
    "Cloak BioChip",
    "Evidence BioChip",
    "Files BioChip",
    "Interface BioChip",
    "Jump BioChip",
    "Translate BioChip",
    "Bloody Arrow",
    "Burned Letter",
    "Burned Out Core",
    "Ceramic Bowl",
    "Cheese Girl",
    "",
    "Codex Atlanticus",
    "Coil of Rope",
    "Copper Key",
    "Copper Medallion",
    "",
    "Environ Cartridge",
    "Explosive Charge",
    "Drive Assembly",
    "Generator Core",
    "Geno-Single Cartridge",
    "Gold Coins",
    "Grappling Hook",
    "Hammer",
    "Interactive Sculpture",
    "Jade Block",
    "Lens Filter",
    "Limestone Block",
    "Mayan Puzzle Box",
    "Metal Bar",
    "Obsidian Block",
    "Preserved Heart",
    "Remote Control",
    "Richard's Sword",
    "Siege Cycle",
    "Cavern Skull",
    "Entry Skull",
    "Spear Skull",
    "Water Canister (empty)",
    "Water Canister (full)",
    "Wheel Assembly",
    "Wooden Pegs",
];

fn carried(d: &[u8]) -> Option<Vec<u16>> {
    let n = usize::from(u16_at(d, COUNT)?);
    (n <= SLOTS).then(|| (1..=n).filter_map(|i| u16_at(d, COUNT + i * 2)).collect())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(MAGIC) && carried(d).is_some_and(|c| c.iter().all(|i| usize::from(*i) < ITEMS.len()))
}

/// Puts the ticked things in the list, after those already there.
fn carry(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut list = carried(d).ok_or(problem!(Damaged, "the list of what is carried is damaged"))?;
    for (tag, on) in changes {
        let item: u16 = tag.parse().map_err(|_| problem!(NotInGame))?;
        list.retain(|v| *v != item);
        if on == "true" {
            list.push(item);
        }
    }
    put16(d, COUNT, list.len() as u16);
    for i in 0..SLOTS {
        put16(d, COUNT + 2 + i * 2, list.get(i).copied().unwrap_or(0));
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let list = carried(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a Buried in Time save"))?;
    let mut b = Builder::new(d);
    if let Some(era) = usize::from(d[PLACE]).checked_sub(1).and_then(|i| ERAS.get(i)) {
        b.info(&["Agent 5", "Place"], *era);
    }
    b.ranged(&["Agent 5", "Oxygen"], OXYGEN, Kind::U8, 1, 100);
    b.ranged(&["Agent 5", "Oxygen refills"], REFILLS, Kind::U8, 0, 255);
    b.field(&["Agent 5", "Walkthrough mode"], WALKTHROUGH, Kind::B8);
    for (i, name) in ITEMS.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
        b.choose_at(&["Items", name, "Carried"], list.contains(&(i as u16)), i.to_string());
    }
    for (i, name) in DEED_NAMES.iter().enumerate() {
        b.field(&["Score", name, "Done"], DEEDS + i, Kind::B8);
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = [MAGIC, &[0, 120, 1, 0]].concat();
        d.resize(SIZE, 0);
        d[OXYGEN] = 75;
        d[REFILLS] = 1;
        d[DEEDS] = 1;
        for (i, v) in [3, 1, 8, 27].into_iter().enumerate() {
            put16(&mut d, COUNT + i * 2, v);
        }
        d
    }

    #[test]
    fn items_and_deeds_change_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Agent 5"]["Place"], ERAS[0]);
        doc.set("/Items/Hammer/Carried", false.into()).unwrap();
        doc.set("/Items/Balcony Key/Carried", true.into()).unwrap();
        doc.set("/Score/Entered the keep/Done", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(carried(&out).unwrap(), [1, 8, 0]);
        assert_eq!(out[DEEDS + 4], 1);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Chateau Gaillard.sav", &sample(), 30);
    }
}
