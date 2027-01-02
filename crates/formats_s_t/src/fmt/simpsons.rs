//! The Simpsons: Hit & Run saves (`Save1` to `Save8`): a 16-byte header, a flag, then the player's
//! record with one block for each of the seven levels. Nothing moves and there is no checksum.
//!
//! The GameCube version keeps the same record at 0x2084 of its .gci file, with big-endian numbers, and
//! ends in a CRC-32 (highest bit first) of everything behind the file's header.

use super::bytes::be32;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::sums::crc32_msb;
use crate::tree::TreeDoc;

pub const KIND: &str = "The Simpsons: Hit & Run save";
const SIZE: usize = 7194;
const MAGIC: [u8; 2] = 1978u16.to_le_bytes();

/// The levels start after the header, the flag and the player's name.
const LEVELS: usize = 33;
const LEVEL: usize = 620;
/// A card is 16 bytes of name and whether it was found; a mission 32, done at 16.
const CARD: usize = 17;
const MISSIONS: usize = 120;
const MISSION: usize = 32;
const RACES: usize = 8;
const BONUS: usize = 11;
const OUTFITS_BOUGHT: usize = 544;
const WASPS: usize = 548;
const GAGS: usize = 568;
/// Twelve flags of things bought: three cars, then three outfits.
const BOUGHT: usize = 608;
/// After the levels: the current level and mission, the furthest ones, a flag and the coins.
const PROGRESS: usize = LEVELS + 7 * LEVEL;
const COINS: usize = PROGRESS + 20;
const MOST_COINS: i64 = OPEN;
/// The card gallery, the last seven bytes: one per level, one bit per card.
const GALLERY: usize = SIZE - 7;

/// The GameCube's file, its header, and where the record is in it.
const GCI: usize = 0x4040;
const GCI_HEADER: usize = 0x40;
const RECORD: usize = 0x2084;

fn gamecube(d: &[u8]) -> Option<&[u8]> {
    let end = GCI - 4;
    (d.len() == GCI && d.starts_with(b"GHQ") && crc32_msb(u32::MAX, &d[GCI_HEADER..end]) == be32(d, end)).then(|| &d[RECORD..RECORD + SIZE])
}

struct Level {
    name: &'static str,
    cards: [&'static str; 7],
    outfits: [&'static str; 3],
    gags: i64,
}

#[rustfmt::skip]
const NAMES: [Level; 7] = [
    Level { name: "1. Homer", gags: 15, outfits: ["Casual", "Muumuu", "Chosen One"],
        cards: ["Home Made Football", "Crab Juice", "Insanity Pepper", "Spinemelter 2000", "Parchment", "Carbon Rod", "Mr. Sparkle Box"] },
    Level { name: "2. Bart", gags: 11, outfits: ["Tall", "Football", "Ninja"],
        cards: ["Head of Jebediah", "AM Radio Toy", "Bonestorm Game", "Big Butt Skinner", "Mr. Honeybunny", "Driver's License", "Pregnancy Test"] },
    Level { name: "3. Lisa", gags: 11, outfits: ["Cool", "Florida", "Hockey"],
        cards: ["Angel Skeleton", "Bart's Soul", "Lisa Lionheart", "Lisa's Valentine", "Lisa's Machine", "Evil Braces", "Soy Pop"] },
    Level { name: "4. Marge", gags: 15, outfits: ["Inmate", "Classy", "Police"],
        cards: ["Mr. Plow Jacket", "Burns Portrait", "Love Letter", "\"Homer\" Bowling Ball", "Red Blazer", "Boudoir Album", "Pepper Spray"] },
    Level { name: "5. Apu", gags: 6, outfits: ["Army", "American", "Be Sharps"],
        cards: ["Apu's T-Shirt", "Pin Pals Shirt", "Prop 24 Sign", "Baby Feeder", "Ganesh Costume", "Chutney Squishee", "Hot Dog"] },
    Level { name: "6. Bart", gags: 11, outfits: ["Hugo", "Military Cadet", "Bartman"],
        cards: ["Radioactive Man #1", "\"Bort\" License Plate", "Bart T-Shirt", "Australia Boot", "Itchy and Scratchy Cel", "Gabbo Doll", "Flying Hamster Science Project"] },
    Level { name: "7. Homer", gags: 15, outfits: ["Dirty", "Evil", "Donut Head"],
        cards: ["Soul Donut", "Krusty Doll", "Human Cookbook", "Time Travel Toaster", "Hell Toupee", "Monkey's Paw", "\"Smarch\" Calendar"] },
];

fn int(d: &[u8], at: usize) -> i64 {
    let big = d.starts_with(&1978u16.to_be_bytes());
    d.get(at..at + 4).map_or(0, |b| if big { i32::from_be_bytes([b[0], b[1], b[2], b[3]]) } else { i32::from_le_bytes([b[0], b[1], b[2], b[3]]) }.into())
}

fn card(level: usize, i: usize) -> usize {
    LEVELS + level * LEVEL + i * CARD
}

/// Every flag that can be edited, for a quick look at whether this is laid out as expected.
fn flags() -> impl Iterator<Item = usize> {
    (0..7).flat_map(|l| (0..7).map(move |i| card(l, i) + 16).chain((0..6).map(move |i| LEVELS + l * LEVEL + BOUGHT + i)))
}

pub fn looks(d: &[u8]) -> bool {
    match gamecube(d) {
        Some(d) => d.starts_with(&1978u16.to_be_bytes()) && sound(d),
        None => d.starts_with(&MAGIC) && sound(d),
    }
}

fn sound(d: &[u8]) -> bool {
    d.len() == SIZE && int(d, 12) == SIZE as i64 && flags().all(|at| d[at] < 2)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a The Simpsons: Hit & Run save").into());
    }
    let file = d;
    let record = gamecube(d);
    let d = record.unwrap_or(d);
    let mut b = Builder::new(d);
    b.big_endian = record.is_some();
    b.ranged(&["Progress", "Coins"], COINS, Kind::I32, 0, MOST_COINS.max(int(d, COINS)));
    for (shown, at) in [("Current level", 0), ("Furthest level", 8)] {
        b.info(&["Progress", shown], int(d, PROGRESS + at) + 1);
    }
    for (l, level) in NAMES.iter().enumerate() {
        let base = LEVELS + l * LEVEL;
        let done = |from: usize, to: usize| (from..to).filter(|i| d[base + MISSIONS + i * MISSION + 16] == 1).count();
        // The first level has the opening mission on top of the seven.
        b.info(&["Levels", level.name, "Missions"], format!("{} / {}", done(0, RACES), if l == 0 { 8 } else { 7 }));
        b.info(&["Levels", level.name, "Street races"], format!("{} / 3", done(RACES, BONUS)));
        b.info(&["Levels", level.name, "Bonus mission"], format!("{} / 1", done(BONUS, BONUS + 1)));
        b.info(&["Levels", level.name, "Wasps"], format!("{} / 20", int(d, base + WASPS)));
        b.info(&["Levels", level.name, "Gags"], format!("{} / {}", int(d, base + GAGS), level.gags));
        for (i, name) in level.cards.iter().enumerate() {
            b.tick(&["Cards", name, "Collected"], card(l, i) + 16, Kind::U8, 0);
            b.info(&["Cards", name, "Level"], level.name);
        }
        // The level counts its outfits as well; `put` keeps that right.
        let bought = (3..6).filter(|i| d[base + BOUGHT + i] == 1).count() as i64;
        if bought == int(d, base + OUTFITS_BOUGHT) {
            for (i, name) in level.outfits.iter().enumerate() {
                let shown = format!("{}: {name}", &level.name[3..]);
                b.tick(&["Outfits", &shown, "Bought"], base + BOUGHT + 3 + i, Kind::U8, 0);
                b.info(&["Outfits", &shown, "Level"], level.name);
            }
        }
    }
    b.inside(file, if record.is_some() { put_gamecube } else { put });
    Ok(b.finish(KIND, Checksum::None))
}

fn put_gamecube(file: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    out[RECORD..RECORD + SIZE].copy_from_slice(&put(&file[RECORD..RECORD + SIZE], new));
    let end = GCI - 4;
    let sum = crc32_msb(u32::MAX, &out[GCI_HEADER..end]);
    out[end..].copy_from_slice(&sum.to_be_bytes());
    out
}

/// The save with what follows from the flags that changed: a card's name and its bit in the card
/// gallery, a level's outfit count.
fn put(old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = new.to_vec();
    for l in 0..7 {
        for i in 0..7 {
            let at = card(l, i);
            if new[at + 16] != old[at + 16] {
                let name: &[u8] = if new[at + 16] == 1 { b"Cardx" } else { b"NULL" };
                out[at..at + 16].fill(0);
                out[at..at + name.len()].copy_from_slice(name);
                // The gallery's bit, where it said the same as the level when the file was opened.
                let (byte, bit) = (GALLERY + l, 1 << i);
                if (old[byte] & bit != 0) == (old[at + 16] == 1) {
                    out[byte] = out[byte] & !bit | if new[at + 16] == 1 { bit } else { 0 };
                }
            }
        }
        let base = LEVELS + l * LEVEL;
        let outfits = base + BOUGHT + 3..base + BOUGHT + 6;
        if new[outfits.clone()] != old[outfits.clone()] {
            let bought = new[outfits].iter().filter(|&&b| b == 1).count() as i32;
            let bought = if out.starts_with(&MAGIC) { bought.to_le_bytes() } else { bought.to_be_bytes() };
            out[base + OUTFITS_BOUGHT..][..4].copy_from_slice(&bought);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..2].copy_from_slice(&MAGIC);
        d[12..16].copy_from_slice(&(SIZE as u32).to_le_bytes());
        d[17..24].copy_from_slice(b"Player1");
        for l in 0..7 {
            for i in 0..7 {
                d[card(l, i)..card(l, i) + 4].copy_from_slice(b"NULL");
            }
        }
        d[LEVELS + MISSIONS + 16] = 1;
        d[COINS] = 250;
        d
    }

    #[test]
    fn coins_cards_and_outfits_read_and_write() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(at("/Progress/Coins"), 250);
        assert_eq!(at("/Levels/1. Homer/Missions"), "1 / 8");
        assert_eq!(at("/Cards/AM Radio Toy/Collected"), false);
        doc.set("/Progress/Coins", 5000.into()).unwrap();
        doc.set("/Cards/AM Radio Toy/Collected", true.into()).unwrap();
        doc.set("/Outfits/Homer: Evil/Bought", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), SIZE);
        assert_eq!(&out[card(1, 1)..card(1, 1) + 17], b"Cardx\0\0\0\0\0\0\0\0\0\0\0\x01");
        assert_eq!(&out[GALLERY..], [0, 2, 0, 0, 0, 0, 0]);
        assert_eq!(int(&out, LEVELS + 6 * LEVEL + OUTFITS_BOUGHT), 1);
        assert_eq!(int(&out, COINS), 5000);
        // Turning them off again gives the file it started as.
        let mut doc = parse(&out).unwrap();
        doc.set("/Progress/Coins", 250.into()).unwrap();
        doc.set("/Cards/AM Radio Toy/Collected", false.into()).unwrap();
        doc.set("/Outfits/Homer: Evil/Bought", false.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn gamecube_save() {
        let mut block = sample();
        block[..2].reverse();
        for at in [12, COINS] {
            block[at..at + 4].reverse();
        }
        let mut file = vec![0; GCI];
        file[..3].copy_from_slice(b"GHQ");
        file[RECORD..RECORD + SIZE].copy_from_slice(&block);
        let d = put_gamecube(&file, &block);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Progress"]["Coins"], 250);
        doc.set("/Progress/Coins", 5000.into()).unwrap();
        doc.set("/Outfits/Homer: Evil/Bought", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out) && doc.agrees_with(&parse(&out).unwrap()));
        assert_eq!(be32(&out, RECORD + COINS), 5000);
        assert_eq!(be32(&out, RECORD + LEVELS + 6 * LEVEL + OUTFITS_BOUGHT), 1);
        let mut bad = d.clone();
        bad[0x3000] ^= 1;
        assert!(!looks(&bad));
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample();
        assert!(!looks(&d[..SIZE - 1]) && !looks(&[]));
        let mut odd = d.clone();
        odd[card(3, 2) + 16] = 7;
        assert!(!looks(&odd) && parse(&odd).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
