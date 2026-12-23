//! The Elder Scrolls Adventures: Redguard (`SAVEGAME.SAV`): tagged parts, each with its length
//! as a big-endian number. `SVIT` holds what Cyrus carries, 22 bytes for every item in the order
//! of the game's `ITEM.INI`: a hidden flag, two limits, the count and how often it was used.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const ITEM: usize = 22;

/// (number, name); the numbers are the ones the game's console takes.
const ITEMS: [(usize, &str); 76] = [
    (0, "Compass"), (1, "Sabre"), (2, "Gold"), (3, "Potion of Ironskin"), (4, "Health potion"), (5, "Ring of Invisibility"), (6, "Voa's Ring"),
    (7, "Guard sword"), (8, "Rusty key"), (9, "Gold key"), (10, "Silver key"), (11, "Amulet"), (12, "Soul gem"), (13, "Soul Sword"), (14, "Crowbar"),
    (15, "Rune (two lines and a dot)"), (16, "Rune (16)"), (17, "Rune (17)"), (18, "Tobias's letter"), (19, "Orc's Blood"), (20, "Orc's Blood (sublimated)"),
    (21, "Spider's Milk"), (22, "Spider's Milk (sublimated)"), (23, "Ectoplasm"), (24, "Ectoplasm (sublimated)"), (25, "Hist Sap"), (26, "Hist Sap (sublimated)"),
    (27, "Dwarven Lore"), (28, "Dwarven gear"), (29, "Glass vial"), (30, "Glass vial with elixir"), (31, "Iron weight"), (32, "Bucket"), (33, "Bucket with water"),
    (34, "Rune (fist)"), (35, "Elven Artifacts VIII (copy)"), (36, "Elven Artifacts VIII"), (37, "Redguard History"), (38, "Flora of Hammerfell"), (39, "Maiko's map"),
    (40, "Leather pouch"), (41, "Trithik's map piece"), (42, "Silver boat"), (43, "Shovel"), (44, "Aloe"), (45, "Torch"), (46, "Monocle"), (47, "Flag"),
    (48, "Silver locket"), (49, "League insignia"), (50, "Joto's map piece"), (51, "Flask of Lillandril"), (52, "Talisman"), (53, "Iszara's journal (open)"),
    (54, "Canah Feather"), (55, "Kithral's journal"), (56, "Ffoulke's Firmament"), (57, "Iszara's journal (locked)"), (58, "Starstone"),
    (59, "Key to Krisandra's storeroom"), (60, "Key to Iszara's lodge"), (61, "N'Gasta's spellbook"), (62, "Bar mug"), (63, "Mariah's watering can"),
    (64, "Glass bottle"), (65, "Glass bottle with pure water"), (66, "Pure water and aloe mix"), (67, "Strength potion"), (68, "Bandage"), (69, "Bloody bandage"),
    (74, "Bone key"), (75, "Flaming Sabre"), (79, "Silver key (palace)"), (83, "Island map"), (84, "Wanted poster"), (85, "Palace diagram"),
];

/// What Cyrus uses up; the rest is owned or not.
const SUPPLIES: [usize; 12] = [2, 3, 4, 44, 45, 54, 64, 65, 66, 67, 68, 69];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Where the list of items starts, and how many there are.
fn items(d: &[u8]) -> Option<(usize, usize)> {
    if !d.starts_with(b"SVGM\0\0\x01\x10") {
        return None;
    }
    let mut p = 0;
    // A real save has 18 parts.
    for _ in 0..64 {
        let len = u32::from_be_bytes(d.get(p + 4..p + 8)?.try_into().ok()?) as usize;
        let end = (p + 8).checked_add(len).filter(|e| *e <= d.len())?;
        if d[p..].starts_with(b"SVIT") {
            return Some((p + 8, len / ITEM));
        }
        p = end;
    }
    None
}

pub fn looks(d: &[u8]) -> bool {
    items(d).is_some_and(|(_, n)| n > 85)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (start, count) = items(d).filter(|_| looks(d)).ok_or("not a Redguard save")?;
    let mut b = Builder::new(d);
    for (id, name) in ITEMS.into_iter().filter(|(id, _)| *id < count) {
        let at = start + id * ITEM + 2;
        let (Some(all), Some(most), Some(n)) = (u32_at(d, at), u32_at(d, at + 4), u32_at(d, at + 8)) else { continue };
        let most = all.min(most);
        if !SUPPLIES.contains(&id) && n < 2 {
            b.field(&["Items", name, "Owned"], at + 8, Kind::B32);
        } else {
            b.ranged(&["Supplies", name], at + 8, Kind::U32, 0, i64::from(most.max(n)));
        }
    }
    Ok(b.finish("Redguard save", Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = b"SVGM\0\0\x01\x10".to_vec();
        d.resize(8 + 272, 0);
        d.extend(b"SVIT");
        d.extend(((86 * ITEM + 4) as u32).to_be_bytes());
        for id in 0..86u32 {
            let (all, most, n) = match id {
                2 => (1_000_000, 500, 351),
                4 => (10_000, 10_000, 11),
                1 | 83 => (1, 1, 1),
                _ => (1, 1, 0),
            };
            d.extend([0, 0]);
            d.extend([all, most, n, 7, 0u32].iter().flat_map(|n| n.to_le_bytes()));
        }
        d.extend(1u32.to_le_bytes());
        d.extend(b"END ");
        d
    }

    #[test]
    fn items_change_in_place() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Supplies/Gold").unwrap(), 351);
        assert_eq!(doc.view.pointer("/Items/Island map/Owned").unwrap(), true);
        assert_eq!(doc.view.pointer("/Items/Shovel/Owned").unwrap(), false);
        doc.set("/Supplies/Gold", 500.into()).unwrap();
        assert!(doc.set("/Supplies/Gold", 501.into()).is_err());
        doc.set("/Items/Shovel/Owned", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn cut_files_are_refused() {
        let d = save();
        for n in (0..d.len() - 4).step_by(7) {
            assert!(parse(&d[..n]).is_err());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
