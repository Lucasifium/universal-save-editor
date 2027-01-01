//! Dungeon Keeper and its Deeper Dungeons (`SAVE\*.SAV`): the game's memory as it is, always
//! 1,382,437 bytes, or 1,382,458 for the add-on. There is no checksum. The layout is the one
//! KeeperFX writes down (`struct Game` and `struct Dungeon`). The add-on has one more byte near
//! the start and four more at the end of each keeper's part.
//!
//! The player is always the first keeper. Their gold stands twice: all of it, and the part that
//! is not lying in a treasure room.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dungeon Keeper save";
const SIZE: usize = 0x15_1825;
const SIZE_DEEPER: usize = SIZE + 21;
/// Where the first keeper's part starts.
const KEEPER: usize = 0x14_34DD;
/// KeeperFX takes more gold than this for a mistake.
const GOLD_MAX: i64 = 99_999_999;

/// Everything that can be researched or built: the row on the screen, where its flags start, and
/// each name with its number. The entrance, the dungeon heart, the hand and the slap are left out,
/// because every keeper has them.
type List = (&'static str, usize, &'static [(&'static str, usize)]);
const LISTS: [List; 4] = [
    (
        "Rooms",
        0xF7E,
        &[
            ("Treasure Room", 2),
            ("Library", 3),
            ("Prison", 4),
            ("Torture Chamber", 5),
            ("Training Room", 6),
            ("Workshop", 8),
            ("Scavenger Room", 9),
            ("Temple", 10),
            ("Graveyard", 11),
            ("Barracks", 12),
            ("Hatchery", 13),
            ("Lair", 14),
            ("Bridge", 15),
            ("Guard Post", 16),
        ],
    ),
    (
        "Spells",
        0xFE0,
        &[
            ("Create Imp", 2),
            ("Must Obey", 3),
            ("Sight of Evil", 5),
            ("Call to Arms", 6),
            ("Cave-In", 7),
            ("Heal", 8),
            ("Hold Audience", 9),
            ("Lightning Strike", 10),
            ("Speed Monster", 11),
            ("Protect Monster", 12),
            ("Conceal Monster", 13),
            ("Disease", 14),
            ("Chicken", 15),
            ("Destroy Walls", 16),
            ("Armageddon", 19),
        ],
    ),
    ("Traps", 0x100F, &[("Boulder Trap", 1), ("Alarm Trap", 2), ("Poison Gas Trap", 3), ("Lightning Trap", 4), ("Word of Power Trap", 5), ("Lava Trap", 6)]),
    ("Doors", 0x1022, &[("Wooden Door", 1), ("Braced Door", 2), ("Iron Door", 3), ("Magic Door", 4)]),
];

/// Where the player's part starts, if this is a save: the size fits, and so does the list of
/// research (a kind from 0 to 3 and a number for each).
fn keeper(d: &[u8]) -> Option<usize> {
    let start = match d.len() {
        SIZE => KEEPER,
        SIZE_DEEPER => KEEPER + 1,
        _ => return None,
    };
    let count = usize::from(d[start + 0xF7C]);
    let mut research = d[start + 0xEAC..].chunks_exact(6).take(34).enumerate();
    let mut flags = LISTS.iter().flat_map(|(_, at, _)| &d[start + at..start + at + 5]);
    let gold = u32_at(d, start + 0xAF9)? as i32;
    let spare = u32_at(d, start + 0xAFD)? as i32;
    let sound = (1..=34).contains(&count)
        && research.all(|(i, r)| if i < count { (1..4).contains(&r[0]) && r[1] < 32 } else { r[0] < 4 })
        && flags.all(|f| *f < 10)
        && 0 <= spare
        && spare <= gold;
    sound.then_some(start)
}

pub fn looks(d: &[u8]) -> bool {
    keeper(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let start = keeper(d).ok_or(problem!(OtherFile, "not a Dungeon Keeper save"))?;
    let mut b = Builder::new(d);
    b.info(&["Game", "Title"], if d.len() == SIZE { "Dungeon Keeper" } else { "Deeper Dungeons" });
    let gold = u32_at(d, start + 0xAF9).unwrap_or(0);
    let stored = i64::from(gold) - i64::from(u32_at(d, start + 0xAFD).unwrap_or(0));
    b.ranged(&["Game", "Gold"], start + 0xAF9, Kind::I32, stored, GOLD_MAX.max(gold.into()));
    b.mirror_less(&["Game", "Gold"], start + 0xAFD, stored);
    b.info(&["Game", "Gold in treasure rooms"], stored);
    for (list, at, names) in LISTS {
        for (name, number) in names {
            let place = start + at + number;
            // Some levels hand things out with a 2.
            let yes = u64::from(d[place]).max(1);
            b.pick_from(&[list, name, "Available"], place, Kind::U8, &Choices::new(&[("Yes".into(), yes), ("No".into(), 0)]));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::put32;

    pub fn sample(deeper: bool) -> Vec<u8> {
        let mut d = vec![0; if deeper { SIZE_DEEPER } else { SIZE }];
        let start = KEEPER + usize::from(deeper);
        put32(&mut d, start + 0xAF9, 23_000);
        put32(&mut d, start + 0xAFD, 3_000);
        d[start + 0xF7C] = 32;
        for i in 0..32 {
            d[start + 0xEAC + 6 * i] = 1 + (i % 2) as u8;
            d[start + 0xEAD + 6 * i] = i as u8;
        }
        d[start + 0xF7E + 2] = 1;
        d[start + 0xFE0 + 12] = 2;
        d
    }

    #[test]
    fn gold_and_rooms_change() {
        for deeper in [false, true] {
            let d = sample(deeper);
            let start = keeper(&d).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Game"]["Gold"], 23_000);
            assert_eq!(doc.view["Spells"]["Protect Monster"]["Available"], "Yes");
            doc.set("/Game/Gold", 99_999.into()).unwrap();
            assert!(doc.set("/Game/Gold", 19_999.into()).is_err());
            doc.set("/Rooms/Library/Available", "Yes".into()).unwrap();
            doc.set("/Doors/Magic Door/Available", "Yes".into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(u32_at(&out, start + 0xAF9), Some(99_999));
            assert_eq!(u32_at(&out, start + 0xAFD), Some(79_999));
            assert_eq!((out[start + 0xF7E + 3], out[start + 0x1022 + 4]), (1, 1));
        }
        assert!(!looks(&vec![0; SIZE]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GAME0001.SAV", &sample(false), 5);
    }
}
