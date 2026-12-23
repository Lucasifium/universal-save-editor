//! Dark Souls II: Scholar of the First Sin, the second entry a character has in the save
//! archive (ten entries after the character's own): the world as the character left it.
//!
//! Every bonfire's id (u16, ascending) is listed in a run of 256, followed by a byte per
//! bonfire that is 1 once it's lit and another with the Bonfire Ascetics burned there. The
//! runs are found by the ids; most characters have a second copy further on. The bonfire last
//! rested at lies 0xC00 bytes after the first run (map, bonfire, state). The layout was worked
//! out by er-save-manager and checked on public saves.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dark Souls II bonfires";

const LEN: usize = 0x7A8B0;
const PLACES: usize = 256;
const LIT: usize = PLACES * 2;
const RESTED: usize = 0xC00;
const BONFIRES: [(u16, &str); 77] = [
    (2650, "Fire Keepers' Dwelling"),
    (4650, "The Far Fire: Majula"),
    (10655, "Cardinal Tower"),
    (10660, "Soldiers' Rest"),
    (10670, "The Crestfallen's Retreat"),
    (10675, "The Place Unbeknownst"),
    (11650, "Tower of Prayer: Shrine of Amana"),
    (11655, "Crumbled Ruins"),
    (11660, "Rhoy's Resting Place"),
    (11670, "Rise of the Dead"),
    (14650, "Lower Brightstone Cove"),
    (14655, "Royal Army Campsite"),
    (14660, "Chapel Threshold"),
    (15650, "Foregarden"),
    (15655, "Ritual Site"),
    (16650, "Straid's Cell"),
    (16655, "Exile Holding Cells"),
    (16660, "The Tower Apart"),
    (16665, "Upper Ramparts"),
    (16670, "McDuff's Workshop"),
    (16675, "Servants' Quarters"),
    (16685, "The Saltfort"),
    (17650, "The Mines"),
    (17655, "Lower Earthen Peak"),
    (17665, "Poison Pool"),
    (17670, "Central Earthen Peak"),
    (17675, "Upper Earthen Peak"),
    (18650, "Unseen Path to Heide"),
    (19650, "Ironhearth Hall"),
    (19655, "Threshold Bridge"),
    (19660, "Eygil's Idol"),
    (19665, "Belfry Sol Approach"),
    (21650, "King's Gate"),
    (21655, "Central Castle Drangleic"),
    (21660, "Forgotten Chamber"),
    (21665, "Under Castle Drangleic"),
    (23650, "Undead Refuge"),
    (23655, "Bridge Approach"),
    (23660, "Undead Lockaway"),
    (23665, "Undead Purgatory"),
    (24650, "Undead Ditch"),
    (24655, "Undead Crypt Entrance"),
    (25650, "Black Gulch Mouth"),
    (25655, "Central Gutter"),
    (25660, "Hidden Chamber"),
    (25665, "Upper Gutter"),
    (27650, "Dragon Aerie"),
    (27655, "Shrine Entrance"),
    (29650, "Old Akelarre"),
    (31650, "Tower of Flame"),
    (31655, "Heide's Ruin"),
    (31660, "The Blue Cathedral"),
    (32655, "Ruined Fork Road"),
    (32660, "Shaded Ruins"),
    (33655, "Gyrm's Respite"),
    (33660, "Ordeal's End"),
    (34650, "Grave Entrance"),
    (34655, "Harval's Resting Place"),
    (35650, "Sanctum Walk (DLC)"),
    (35655, "Priestess' Chamber (DLC)"),
    (35665, "Sanctum Nadir (DLC)"),
    (35670, "Hidden Sanctum Chamber (DLC)"),
    (35675, "Lair of the Imperfect (DLC)"),
    (35680, "Sanctum Interior (DLC)"),
    (35685, "Tower of Prayer: Shulva (DLC)"),
    (36650, "Throne Floor (DLC)"),
    (36655, "Foyer (DLC)"),
    (36660, "Upper Floor (DLC)"),
    (36665, "Iron Hallway Entrance (DLC)"),
    (36670, "Lowermost Floor (DLC)"),
    (36675, "The Smelter Throne (DLC)"),
    (37650, "Outer Wall (DLC)"),
    (37660, "Abandoned Dwelling (DLC)"),
    (37665, "Lower Garrison (DLC)"),
    (37670, "Grand Cathedral (DLC)"),
    (37675, "Expulsion Chamber (DLC)"),
    (37685, "Inner Wall (DLC)"),
];

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

/// Where the runs of ids start, with a sound list of lit bonfires behind each.
fn runs(d: &[u8]) -> Vec<usize> {
    if d.len() != LEN {
        return vec![];
    }
    let ids: Vec<u8> = BONFIRES.iter().flat_map(|b| b.0.to_le_bytes()).collect();
    (0..LEN - RESTED - 12).filter(|&o| d[o..].starts_with(&ids) && d[o + LIT..][..BONFIRES.len()].iter().all(|&b| b <= 1)).collect()
}

pub fn looks(d: &[u8]) -> bool {
    !runs(d).is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let runs = runs(d);
    let first = *runs.first().ok_or("no bonfires in this slot")?;
    let rested = u32_at(d, first + RESTED + 4);
    let mut b = Builder::new(d);
    for (i, (id, name)) in BONFIRES.iter().enumerate() {
        let path = ["Bonfires", *name];
        let at = first + LIT + i;
        // The game puts the character at the bonfire last rested at, so that one stays lit.
        if *id as u32 == rested || runs.iter().any(|r| d[r + LIT + i] != d[at]) {
            b.info(&path, d[at] == 1);
            continue;
        }
        b.field(&path, at, Kind::B8);
        for r in &runs[1..] {
            b.mirror(&path, r + LIT + i);
        }
    }
    let note = crate::i18n::tx("The bonfires of one character. Close the game before saving.");
    Ok(b.finish(KIND, Checksum::None).with_note(note))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn slot() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        for at in [0x282CC, 0x2E318] {
            for (i, (id, _)) in BONFIRES.iter().enumerate() {
                d[at + i * 2..at + i * 2 + 2].copy_from_slice(&id.to_le_bytes());
            }
            d[at + LIT + 1] = 1;
            // Bonfire Ascetics burned at the first.
            d[at + LIT + PLACES] = 3;
        }
        d[0x282CC + RESTED + 4..][..4].copy_from_slice(&4650u32.to_le_bytes());
        d
    }

    #[test]
    fn lighting_changes_every_copy() {
        let d = slot();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Bonfires"].as_object().unwrap().len(), BONFIRES.len());
        assert_eq!(doc.view["Bonfires"]["The Far Fire: Majula"], true);
        assert!(!doc.editable.contains_key("/Bonfires/The Far Fire: Majula"), "last rested at");
        doc.set("/Bonfires/Foyer (DLC)", Value::from(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let changed: Vec<usize> = (0..LEN).filter(|&i| out[i] != d[i]).collect();
        let i = BONFIRES.iter().position(|b| b.1 == "Foyer (DLC)").unwrap();
        assert_eq!(changed, vec![0x282CC + LIT + i, 0x2E318 + LIT + i]);
        assert!(!looks(&d[1..]) && !looks(&vec![0; LEN]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("slot", &slot(), 30);
    }
}
