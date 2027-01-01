//! The Legend of Kyrandia (Book One) and The Hand of Fate, saved by ScummVM: `kyra1-cd.001`,
//! `kyra2-cd.001`. A gzip stream around `WWSV`, the game's number, the version of the layout,
//! the name of the save and a small picture, then the state of the game in big-endian numbers.
//! The first game's own saves (`_KYRA001.SAV`) hold the same pockets at a fixed place.
//! The order of the values is ScummVM's (`engines/kyra`, GPL-3.0, see THIRD_PARTY_NOTICES.md).

use super::bytes::{i16_be_at, size_be_at, u32_be_at};
use super::fields::{Builder, Checksum, Choices, Kind};
use super::kyrandia_items::{FIRST, SECOND};
use crate::tree::TreeDoc;

pub const KIND_1: &str = "Kyrandia save";
pub const KIND_2: &str = "Hand of Fate save";
/// The oldest layout with a picture whose size is written down, and the newest one known.
const VERSIONS: std::ops::RangeInclusive<u32> = 14..=25;
/// From this version on the date and the time played follow the picture.
const WITH_DATE: u32 = 21;
const TIMER: usize = 10;
const FLAG_BYTES: usize = 100;
/// The flags of the first game for the amulet and for the powers of its gems.
const AMULET: usize = 0x2D;
const POWERS: [(&str, usize); 3] = [("Healing", 0x56), ("Invisibility", 0x57), ("Will-o'-the-wisp", 0x58)];
/// Garnet to rainbowstone: the gems the four birthstones are drawn from.
const GEMS: usize = 15;

/// The game's own saves: 30 letters of name, this mark, and Brandon's ten pockets.
const OWN_MARK: (usize, &[u8]) = (0x1E, b"MBL1%\0");
const OWN_POCKETS: usize = 0x89;
const OWN_LEAST: usize = 1024;

fn is_own(d: &[u8]) -> bool {
    d.len() >= OWN_LEAST
        && d[OWN_MARK.0..].starts_with(OWN_MARK.1)
        && d[OWN_POCKETS..OWN_POCKETS + 10].iter().all(|i| *i == 0xFF || usize::from(*i) < FIRST.len())
}

pub fn looks(d: &[u8]) -> bool {
    is_own(d) || is_scummvm(d)
}

fn is_scummvm(d: &[u8]) -> bool {
    d.starts_with(b"WWSV") && d.get(4).is_some_and(|g| *g < 2) && u32_be_at(d, 5).is_some_and(|v| VERSIONS.contains(&v))
}

/// The game (0 or 1) and where its state begins.
fn head(d: &[u8]) -> Option<(u8, usize)> {
    let version = u32_be_at(d, 5)?;
    let name = d.get(9..)?;
    let picture = 9 + memchr::memchr(0, name)? + 1 + 4;
    if d.get(picture..picture + 4)? != b"THMB" {
        return None;
    }
    let at = picture.checked_add(size_be_at(d, picture + 4)?)?;
    Some((d[4], if version >= WITH_DATE { at + 32 } else { at }))
}

/// Past the timers and the count of flag bytes, to the first flag.
fn flags(d: &[u8], timers: usize) -> Option<usize> {
    let at = timers + 1 + usize::from(*d.get(timers)?) * TIMER;
    (size_be_at(d, at)? == FLAG_BYTES && at + 4 + FLAG_BYTES <= d.len()).then_some(at + 4)
}

fn items(names: &[&str], none: u64) -> Choices {
    let options: Vec<(String, u64)> = std::iter::once(("Empty".to_string(), none)).chain(names.iter().zip(0..).map(|(n, i)| (n.to_string(), i))).collect();
    Choices::new(&options)
}

fn pockets(b: &mut Builder, at: usize) {
    let choices = items(&FIRST, 0xFF);
    for i in 0..10 {
        b.pick_from(&["Inventory", &(i + 1).to_string(), "Item"], at + i, Kind::U8, &choices);
    }
}

fn first(b: &mut Builder, start: usize) -> Option<()> {
    let choices = items(&FIRST, 0xFF);
    // The first of eleven people is Brandon: room, height, facing, frame, then ten pockets.
    pockets(b, start + 6);
    let at = start + 11 * 24 + 2;
    b.pick_from(&["Brandon", "Item in hand"], at, Kind::U8, &choices);
    let gems: Vec<(String, u64)> = FIRST[..GEMS].iter().zip(0..).map(|(n, i)| (n.to_string(), i)).collect();
    for i in 0..4 {
        b.pick(&["Birthstones", &(i + 1).to_string(), "Item"], at + 1 + i, Kind::U8, &gems);
    }
    let status = at + 1 + 4 + 3 + 3 + 1 + 2;
    b.tick(&["Brandon", "Poisoned"], status, Kind::U16, 0);
    let flag = flags(b.d, status + 4 + 256 + 2 + 1 + 2)?;
    let mut tick = |path: &[&str], n: usize| b.tick(path, flag + n / 8, Kind::U8, (n % 8) as u32);
    tick(&["Brandon", "Amulet"], AMULET);
    for (name, n) in POWERS {
        tick(&["Amulet powers", name, "Owned"], n);
    }
    Some(())
}

fn second(b: &mut Builder, start: usize) -> Option<()> {
    let choices = items(&SECOND, 0xFFFF);
    let at = flags(b.d, start)? + FLAG_BYTES;
    // Music, chapter, shape, cauldron (3), page of the spellbook, its last page.
    b.info(&["Zanthia", "Chapter"], *b.d.get(at + 2)?);
    let last = i64::from(*b.d.get(at + 8)?);
    b.ranged(&["Zanthia", "Spellbook pages"], at + 8, Kind::U8, 0, last.max(10));
    let scene = at + 9 + 14 + 2 * (25 + 20) + 19 * 14 + 32 + 2;
    let pockets = scene + 8;
    for i in 0..20 {
        b.pick_from(&["Inventory", &(i + 1).to_string(), "Item"], pockets + 2 * i, Kind::U16, &choices);
    }
    let hand = pockets + 40 + 8 + 30 * 7 + 72 * 19 + 86 * 20;
    i16_be_at(b.d, hand)?;
    b.pick_from(&["Zanthia", "Item in hand"], hand, Kind::U16, &choices);
    Some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if is_own(d) {
        let mut b = Builder::new(d);
        pockets(&mut b, OWN_POCKETS);
        return Ok(b.finish(KIND_1, Checksum::None));
    }
    let (game, start) = head(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a Kyrandia save"))?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    let (state, kind) = if game == 0 { (first(&mut b, start), KIND_1) } else { (second(&mut b, start), KIND_2) };
    state.ok_or(problem!(CutOff, "the save ends before the state of the game does"))?;
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn with_head(game: u8, version: u32) -> Vec<u8> {
        let mut d = [b"WWSV", &[game][..], &version.to_be_bytes(), b"Forest\0", &2u32.to_be_bytes(), b"THMB", &12u32.to_be_bytes(), &[7; 4]].concat();
        if version >= WITH_DATE {
            d.extend([0; 32]);
        }
        d
    }

    fn timers_and_flags() -> Vec<u8> {
        let mut d = vec![2];
        d.extend([1; 2 * TIMER]);
        d.extend((FLAG_BYTES as u32).to_be_bytes());
        d.extend([0; FLAG_BYTES]);
        d
    }

    pub fn first_game(version: u32) -> Vec<u8> {
        let mut d = with_head(0, version);
        let start = d.len();
        d.extend([0; 11 * 24 + 2]);
        d[start + 6..start + 16].fill(0xFF);
        d[start + 6] = 80;
        d.extend([0xFF, 12, 1, 9, 6, 0, 0, 0, 255, 255, 255, 0, 255, 255, 0, 0, 10, 10]);
        d.extend([0; 256 + 2 + 1 + 2]);
        d.extend(timers_and_flags());
        d.extend([0xFF; 5]);
        d
    }

    pub fn second_game() -> Vec<u8> {
        let mut d = with_head(1, 17);
        d.extend(timers_and_flags());
        d.extend([0, 52, 2, 2, 5, 0, 255, 0, 8]);
        d.extend([0xFF; 14 + 90 + 19 * 14 + 32 + 2]);
        d.extend([0; 8]);
        d.extend([0, 13]);
        d.extend([0xFF; 38]);
        d.extend([0; 8 + 30 * 7 + 72 * 19 + 86 * 20]);
        d.extend([0xFF; 10]);
        d
    }

    #[test]
    fn the_games_own_saves_open_too() {
        let mut d = vec![0; 1740];
        d[OWN_MARK.0..OWN_MARK.0 + 6].copy_from_slice(OWN_MARK.1);
        d[OWN_POCKETS..OWN_POCKETS + 10].fill(0xFF);
        d[OWN_POCKETS + 3] = 24;
        assert_eq!(parse(&d).unwrap().view.pointer("/Inventory/4/Item"), Some(&"Royal Chalice".into()));
        crate::edit_fuzz::edits_hold("_KYRA001.SAV", &d, 30);
        d[OWN_POCKETS] = 200;
        assert!(!looks(&d));
    }

    #[test]
    fn items_and_powers_change_in_place() {
        for version in [17, 25] {
            let d = first_game(version);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.view.pointer("/Inventory/1/Item"), Some(&"Scroll".into()));
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Inventory/2/Item", "Flute".into()).unwrap();
            doc.set("/Amulet powers/Healing/Owned", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
            assert_eq!(parse(&out).unwrap().view.pointer("/Inventory/2/Item"), Some(&"Flute".into()));
        }
        let mut doc = parse(&second_game()).unwrap();
        assert_eq!(doc.view.pointer("/Inventory/1/Item"), Some(&"Alchemist's magnet".into()));
        doc.set("/Zanthia/Item in hand", "Onion".into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view.pointer("/Zanthia/Item in hand"), Some(&"Onion".into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("kyra1-cd.001", &first_game(17), 30);
        crate::edit_fuzz::edits_hold("kyra2-cd.001", &second_game(), 30);
    }
}
