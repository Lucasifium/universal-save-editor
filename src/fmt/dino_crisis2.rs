//! Dino Crisis 2 saves, for PC (`SAVE00.DAT`) and PlayStation: the block of the memory card, with its
//! title and picture, then the game's data. No checksum. Weapons and items share one table of twelve
//! bytes a slot: owned, number, shots fired, what is left and the most the slot holds.

use super::bytes::le16;
use super::fields::{Builder, Checksum, Kind};
use super::unreal_package::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Dino Crisis 2 save";
const PLAYSTATION: &str = "Dino Crisis 2 (PlayStation) save";
const SIZE: usize = 1524;
/// A block of the memory card.
const BLOCK: usize = 0x2000;
/// "DINO CRISIS2" in the wide letters the memory card shows.
const TITLE: &[u8] = b"\x82\x63\x82\x68\x82\x6d\x82\x6e\x81\x40\x82\x62\x82\x71\x82\x68\x82\x72\x82\x68\x82\x72\x82\x51";
const TIME: usize = 0x10C;
/// Who is played: 1 for Dylan.
const PLAYED: usize = 0x103;
const SLOTS: std::ops::Range<usize> = 0x1B4..0x2EC;
const POINTS: usize = 0x2EC;
const REGINA: usize = 0x2F0;
const DYLAN: usize = 0x2F4;
/// The health of who is played, once more.
const NOW: usize = 0x2FA;
const FULL: i64 = 1200;
/// What the ammo of a weapon that never runs out says.
const ENDLESS: u16 = 9999;

const WEAPONS: [(u8, &str); 11] = [
    (1, tx("Shotgun")),
    (2, tx("Handgun")),
    (3, tx("Rocket Launcher")),
    (4, tx("Solid Cannon")),
    (5, tx("Flame Launcher")),
    (6, tx("Submachine Gun")),
    (10, tx("Needle Gun")),
    (11, tx("Aqua Grenade")),
    (19, tx("Firewall")),
    (21, tx("Shockwave")),
    (22, tx("Chainmine")),
];
const ITEMS: [(u8, &str); 5] = [
    (26, tx("Hemostat")),
    (27, tx("Small Med Pak")),
    (28, tx("Medium Med Pak")),
    (29, tx("Large Med Pak")),
    (30, tx("Resuscitation Pak")),
];

pub fn looks(d: &[u8]) -> bool {
    (d.len() == SIZE || d.len() == BLOCK) && d.starts_with(b"SC") && d[4..].starts_with(TITLE)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Dino Crisis 2 save").into());
    }
    let mut b = Builder::new(d);
    let seconds = u32_at(d, TIME).unwrap_or(0) / 60;
    b.info(&["Save", "Play time"], format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60));
    let points = u32_at(d, POINTS).map_or(0, i64::from);
    b.ranged(&["Player", "Extinction points"], POINTS, Kind::U32, 0, points.max(9_999_999));
    for (name, at, played) in [(tx("Regina's health"), REGINA, d[PLAYED] != 1), (tx("Dylan's health"), DYLAN, d[PLAYED] == 1)] {
        // A save made after the ending holds no health of its own for who is played.
        let now = le16(d, NOW);
        if le16(d, at) == 0 || (played && now != 0 && now != le16(d, at)) {
            continue;
        }
        b.ranged(&["Player", name], at, Kind::U16, 1, FULL.max(le16(d, at).into()));
        if played && now != 0 {
            b.mirror(&["Player", name], NOW);
        }
    }
    for at in SLOTS.step_by(12) {
        let (left, most) = (le16(d, at + 8), le16(d, at + 10));
        if d[at] != 1 || most == ENDLESS || left > most {
            continue;
        }
        let id = d[at + 1];
        for (group, names) in [("Ammo", &WEAPONS[..]), ("Items", &ITEMS[..])] {
            if let Some((_, name)) = names.iter().find(|(n, _)| *n == id) {
                // A slot with an item always has at least one.
                let least = i64::from(group == "Items").min(left.into());
                b.ranged(&[group, name], at + 8, Kind::U16, least, most.into());
            }
        }
    }
    Ok(b.finish(if d.len() == BLOCK { PLAYSTATION } else { KIND }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..2].copy_from_slice(b"SC");
        d[4..][..TITLE.len()].copy_from_slice(TITLE);
        d[TIME..][..4].copy_from_slice(&(3_725u32 * 60).to_le_bytes());
        for (at, v) in [(REGINA, 700u16), (NOW, 700), (DYLAN, 1100), (POINTS, 2050)] {
            d[at..][..2].copy_from_slice(&v.to_le_bytes());
        }
        for (i, (id, left, most)) in [(1u8, 96u16, 100u16), (2, 112, 200), (17, 9999, 9999)].into_iter().enumerate() {
            let at = SLOTS.start + 12 * i;
            d[at..at + 2].copy_from_slice(&[1, id]);
            d[at + 8..][..2].copy_from_slice(&left.to_le_bytes());
            d[at + 10..][..2].copy_from_slice(&most.to_le_bytes());
        }
        d[0x2A4..0x2B0].copy_from_slice(&[1, 30, 0, 0, 0, 0, 0, 0, 1, 0, 2, 0]);
        d
    }

    #[test]
    fn health_points_ammo_and_items_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Save/Play time").unwrap(), "1:02:05");
        assert_eq!(doc.view.pointer("/Ammo").unwrap().as_object().unwrap().len(), 2);
        assert!(doc.set("/Ammo/Shotgun", 101.into()).is_err());
        assert!(doc.set("/Items/Resuscitation Pak", 0.into()).is_err());
        doc.set("/Player/Regina's health", 1200.into()).unwrap();
        doc.set("/Ammo/Handgun", 200.into()).unwrap();
        doc.set("/Items/Resuscitation Pak", 2.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!((le16(&new, REGINA), le16(&new, NOW), le16(&new, DYLAN)), (1200, 1200, 1100));
        let changed = d.iter().zip(&new).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 6);
        assert!(parse(&d[1..]).is_err());
        let mut card = d;
        card.resize(BLOCK, 0);
        assert_eq!(parse(&card).unwrap().kind_name, PLAYSTATION);
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE00.DAT", &sample(), 30);
    }
}
