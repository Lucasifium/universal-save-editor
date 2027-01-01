//! 1080° Snowboarding (Nintendo 64) SRAM saves (`.sra`, 32 KiB, or an emulator's combined
//! `.srm`; the words may be swapped as Project64 writes them). Times and scores, the contest and
//! the progress each have their own pair of sums, and the first eight bytes check those pairs.
//!
//! Layout after RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::{be32, be32_or_0};
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::n64data::{sram, sram_put};
use crate::tree::TreeDoc;

pub const KIND: &str = "1080° Snowboarding save";

/// The parts with sums of their own, which follow each part.
const PARTS: [(usize, usize); 3] = [(0x8, 0x188), (0x190, 0x1f0), (0x1f8, 0x210)];

const COURSES: [&str; 8] =
    ["Air Make", "Half Pipe", "Crystal Lake", "Crystal Peak", "Golden Forest", "Mountain Village", "Dragon Cave", "Deadly Fall"];
const PROGRESS: [&str; 5] = ["-", "Normal cleared", "Hard cleared", "Expert cleared", "Gold Boarder unlocked"];
const RIDERS: [&str; 8] =
    ["Dion Blaster", "Kensuke Kimachi", "Akari Ayami", "Ricky Winterborn", "Rob Haywood", "Ice Man", "Gold Boarder", "Panda"];
/// Two boards of the same make differ in length only.
const BOARDS: [&str; 9] =
    ["Tahoe 151", "Merlot 147", "B-Line 149", "Scout 156", "Tahoe 155", "Scout Ltd 162", "Merlot 143", "B-Line 154", "Penguin Board"];
const PLACES: [&str; 3] = ["1st place", "2nd place", "3rd place"];
/// The tricks of the trick list, eight to a byte from 0x1fe. Turns come once for each direction.
const TRICKS: [&str; 29] = [
    "Melancholy", "Lien Air", "Method", "Shifty", "Indy", "Tweak", "Nose Grab", "Tail Grab",
    "Stiffy", "Mute Grab", "Stalefish", "Indy Nosebone", "180 Air (1)", "180 Air (2)", "360 Air (1)", "360 Air (2)",
    "540 Air (1)", "540 Air (2)", "720 Air (1)", "720 Air (2)", "900 Air (1)", "900 Air (2)", "1080 Air (1)", "1080 Air (2)",
    "Front Flip", "Back Flip", "Panda Tweak (1)", "Panda Tweak (2)", "One Foot",
];
const CONTEST: [&str; 5] = ["Crystal Lake", "Air Make", "Crystal Peak", "Half Pipe", "Golden Forest"];
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890.?!";

fn pair(words: impl Iterator<Item = u32>, base: u32) -> [u8; 8] {
    let sum = words.fold(0u32, u32::wrapping_add);
    let (high, low) = (0xf251_f205u32.wrapping_sub(sum), base.wrapping_add(sum.wrapping_mul(2)));
    (u64::from(high) << 32 | u64::from(low)).to_be_bytes()
}

fn part(d: &[u8], (from, to): (usize, usize)) -> [u8; 8] {
    pair((from..to).step_by(4).map(|at| be32(d, at)), 0xec5b_c9a8)
}

fn whole(d: &[u8]) -> [u8; 8] {
    pair([0x188, 0x18c, 0x1f0, 0x1f4, 0x210, 0x214, 0x228, 0x22c].into_iter().map(|at| be32(d, at)), 0xded4_6000)
}

fn valid(d: &[u8]) -> bool {
    d[..8] == whole(d) && PARTS.iter().all(|p| d[p.1..p.1 + 8] == part(d, *p)) && d[8..0x188].iter().any(|b| *b != 0)
}

fn fix(d: &mut Vec<u8>) {
    for place in 0..3 {
        let at = 0x198 + place * 0x20;
        let total = (0..5).fold(0u32, |sum, i| sum.wrapping_add(be32_or_0(d, at + i * 4)));
        d[at + 0x14..at + 0x18].copy_from_slice(&total.to_be_bytes());
    }
    for p in PARTS {
        let sums = part(d, p);
        d[p.1..p.1 + 8].copy_from_slice(&sums);
    }
    let sums = whole(d);
    d[..8].copy_from_slice(&sums);
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    sram_put(outer, inner, valid)
}

pub fn looks(d: &[u8]) -> bool {
    sram(d, valid).is_some()
}

fn numbered(names: &[&str]) -> Vec<(String, u64)> {
    names.iter().zip(0..).map(|(n, i)| (n.to_string(), i)).collect()
}

/// Who set a record and on which board, with the three letters of their name.
fn holder(b: &mut Builder, d: &[u8], place: &[&str], at: usize, name: usize) {
    let to = |last: &'static str| place.iter().copied().chain([last]).collect::<Vec<_>>();
    let letters = d[name..name + 3].iter().map(|c| LETTERS.get(usize::from(*c)).map_or(' ', |c| char::from(*c))).collect::<String>();
    b.info(&to("Name"), letters.trim_end());
    b.pick_bits(&to("Rider"), at, Kind::U8, 0, 3, &numbered(&RIDERS));
    b.pick_bits(&to("Board"), at, Kind::U8, 3, 5, &numbered(&BOARDS));
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    let (_, d) = sram(save, valid).ok_or(problem!(OtherFile, "not a 1080° Snowboarding save"))?;
    let mut b = Builder::new(&d);
    b.inside(save, put);
    b.big_endian = true;
    let progress: Vec<(String, u64)> = PROGRESS.iter().zip(1..).map(|(n, i)| (n.to_string(), i)).collect();
    b.pick(&["General", "Progress"], 0x1fb, Kind::U8, &progress);
    for (name, at) in [("Music volume", 0x20a), ("Effects volume", 0x20b), ("Voice volume", 0x20c)] {
        b.ranged(&["General", name], at, Kind::U8, 0, 10);
    }
    for (name, bit) in COURSES.iter().zip(0..) {
        b.tick(&["Courses", name, "Unlocked"], 0x1f9, Kind::U8, bit);
        if bit > 1 {
            b.tick(&["Courses", name, "Time attack completed"], 0x206, Kind::U8, bit);
        }
        b.tick(&["Courses", name, "Trick attack completed"], 0x207, Kind::U8, bit);
    }
    for (i, trick) in TRICKS.iter().enumerate() {
        b.tick(&["Tricks", trick], 0x1fe + i / 8, Kind::U8, i as u32 % 8);
    }
    for (c, course) in COURSES.iter().enumerate() {
        for (p, place) in PLACES.iter().enumerate() {
            let row = format!("{course}, {place}");
            let at = 0x8 + c * 0x30 + p * 8;
            if c > 1 {
                holder(&mut b, &d, &["Best times", &row], at, at + 2);
                b.ranged(&["Best times", &row, "Minutes"], at + 5, Kind::U8, 0, 9);
                b.ranged(&["Best times", &row, "Seconds"], at + 6, Kind::U8, 0, 59);
                b.ranged(&["Best times", &row, "Hundredths"], at + 7, Kind::U8, 0, 99);
            }
            let at = at + 0x18;
            holder(&mut b, &d, &["Best scores", &row], at, at + 1);
            b.ranged(&["Best scores", &row, "Score"], at + 4, Kind::U32, 0, OPEN);
        }
    }
    for (p, place) in PLACES.iter().enumerate() {
        let at = 0x190 + p * 0x20;
        holder(&mut b, &d, &["Contest", place], at + 3, at + 5);
        for (i, course) in CONTEST.iter().enumerate() {
            b.ranged(&["Contest", place, course], at + 8 + i * 4, Kind::U32, 0, OPEN);
            b.moves(&["Contest", place, course]);
        }
        b.info(&["Contest", place, "Total"], be32(&d, at + 0x1c));
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up save with one record in each table.
#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let mut d = vec![0; 0x8000];
    d[0x1f9] = 0x1f;
    d[0x1fb] = 1;
    d[0x68..0x70].copy_from_slice(&[0, 0, 15, 11, 0, 1, 30, 25]);
    d[0x20..0x28].copy_from_slice(&[9, 15, 11, 0, 0, 0, 3, 0xe8]);
    d[0x198..0x19c].copy_from_slice(&15000u32.to_be_bytes());
    fix(&mut d);
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::n64data::swap32;

    #[test]
    fn a_swapped_save_stays_swapped_and_the_total_follows() {
        let d = swap32(&sample());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Best times"]["Crystal Lake, 1st place"]["Name"], "PLA");
        assert_eq!(doc.view["Best scores"]["Air Make, 1st place"]["Board"], "Merlot 147");
        doc.set("/Contest/1st place/Half Pipe", 5000.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert!(!valid(&new) && valid(&swap32(&new)));
        assert_eq!(parse(&new).unwrap().view["Contest"]["1st place"]["Total"], 20000);
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("1080° Snowboarding", &sample(), 40);
    }
}
