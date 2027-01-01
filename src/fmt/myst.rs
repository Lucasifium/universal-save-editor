//! Myst: the state of the island and its ages as plain numbers, 664 bytes in the Masterpiece
//! Edition and 601 in the first release (switches are four bytes in one, one byte in the other).
//! ScummVM keeps the same bytes in a gzip stream (`myst-001.mys`) with the name of the save in a
//! `.mym` file beside it. The order of the values is ScummVM's (`engines/mohawk`, GPL-3.0, see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::u16_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Myst save";
const MASTERPIECE: usize = 664;
const FIRST_RELEASE: usize = 601;
const AGES: [&str; 8] = ["Selenitic", "Stoneship", "Myst", "Mechanical", "Channelwood", "Intro", "D'ni", "Myst (start)"];
const HELD: [&str; 14] = [
    "None",
    "Blue page: library",
    "Blue page: Selenitic",
    "Blue page: Mechanical",
    "Blue page: Stoneship",
    "Blue page: Channelwood",
    "Blue page: fireplace",
    "Red page: library",
    "Red page: Selenitic",
    "Red page: Mechanical",
    "Red page: Stoneship",
    "Red page: Channelwood",
    "Red page: fireplace",
    "White page",
];
/// The pages of each brother's book, by their bits.
const PAGES: [&str; 6] = ["Library", "Selenitic", "Mechanical", "Stoneship", "Channelwood", "Fireplace"];
const SWITCHES: [&str; 8] = ["Cabin", "Clock tower", "Dock", "Pool", "Gears", "Generator", "Observatory", "Rocketship"];

pub fn looks(d: &[u8]) -> bool {
    let word = |i: usize| u16_at(d, i * 2).unwrap_or(u16::MAX);
    let switch = if d.len() == MASTERPIECE { 4 } else { 1 };
    matches!(d.len(), MASTERPIECE | FIRST_RELEASE)
        && word(0) == 2
        && usize::from(word(1)) < AGES.len()
        && usize::from(word(2)) < HELD.len()
        && word(3) == 1
        && word(6) < 128
        && word(7) < 128
        && (0..SWITCHES.len()).all(|i| d[16 + i * switch] < 2 && d[16 + i * switch + 1..16 + (i + 1) * switch].iter().all(|b| *b == 0))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Myst save").into());
    }
    let mut b = Builder::new(d);
    let (switch, kind) = if d.len() == MASTERPIECE { (4, Kind::U32) } else { (1, Kind::U8) };
    b.info(&["Island", "Age"], AGES[usize::from(d[2])]);
    b.named(&["Island", "Page in hand"], 4, Kind::U16, &HELD);
    for (bit, name) in PAGES.iter().enumerate() {
        b.tick(&["Pages", name, "Red"], 12, Kind::U16, bit as u32);
        b.tick(&["Pages", name, "Blue"], 14, Kind::U16, bit as u32);
    }
    for (i, name) in SWITCHES.iter().enumerate() {
        b.tick(&["Marker switches", name, "On"], 16 + i * switch, kind, 0);
    }
    // The values of the island behind the switches, two bytes each.
    let at = |i: usize| 16 + SWITCHES.len() * switch + i * 2;
    b.tick(&["Island", "Ship raised"], at(1), Kind::U16, 0);
    b.tick(&["Island", "Clock tower gears open"], at(5), Kind::U16, 0);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample(size: usize) -> Vec<u8> {
        let mut d = vec![0; size];
        for (i, v) in [2u8, 3, 0, 1, 0, 0, 5, 1].into_iter().enumerate() {
            d[i * 2] = v;
        }
        d
    }

    #[test]
    fn pages_and_switches_change_in_place() {
        for (size, ship) in [(MASTERPIECE, 50), (FIRST_RELEASE, 26)] {
            let d = sample(size);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.view.pointer("/Pages/Mechanical/Red"), Some(&true.into()));
            assert_eq!(doc.view.pointer("/Island/Age"), Some(&"Mechanical".into()));
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Island/Page in hand", "White page".into()).unwrap();
            doc.set("/Pages/Stoneship/Blue", true.into()).unwrap();
            doc.set("/Island/Ship raised", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((out[4], out[14], out[ship]), (13, 9, 1));
            parse(&out).unwrap();
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("myst-001.mys", &sample(MASTERPIECE), 30);
        crate::edit_fuzz::edits_hold("Save.mys", &sample(FIRST_RELEASE), 30);
    }
}
