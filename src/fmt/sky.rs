//! The first releases of Trails in the Sky (`SVDATnnn.SAV`, 212,160 bytes), Trails in the Sky
//! SC (177,184 bytes) and Trails in the Sky the 3rd (184,176 bytes, also `Auto<n>.sav`): plain
//! files of a fixed layout without a checksum. The Chinese releases end 16,384 bytes sooner.
//! Offsets follow the GameSaveEditor by Andrew
//! Cornforth and contributors (GPL-3.0).

use super::bytes::{le16, le32};
use super::falcom_bag::Records;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::sky_items::{SC, SKY, THIRD};
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND_SKY: &str = "Trails in the Sky save";
pub const KIND_SC: &str = "Trails in the Sky SC save";
pub const KIND_THIRD: &str = "Trails in the Sky the 3rd save";
pub const KINDS: [&str; 3] = [KIND_SKY, KIND_SC, KIND_THIRD];

const MIRA_CAP: i64 = 9_999_999;
const SEPITH_CAP: i64 = OPEN;
/// No character of a save goes beyond this level.
const LEVEL_MOST: u16 = 200;

/// How much shorter the files of the Chinese releases are.
const SHORTER: usize = 0x4000;

impl Game {
    fn sized(&self, len: usize) -> bool {
        len == self.size || len == self.size - SHORTER
    }
}

struct Game {
    kind: &'static str,
    size: usize,
    /// In SC and the 3rd another bag follows, with the items put aside while the party is split.
    bag: Range<usize>,
    items: &'static [(u16, u8, &'static str)],
    mira: usize,
    sepith: usize,
    characters: usize,
    stride: usize,
    top_level: i64,
    names: &'static [&'static str],
}

const GAMES: [Game; 3] = [
    Game {
        kind: KIND_SKY,
        size: 212_160,
        bag: 0x2_4C88..0x2_5C88,
        items: SKY,
        mira: 0x2_5C88,
        sepith: 0x2_5C90,
        characters: 0x2_3E58,
        stride: 52,
        top_level: 49,
        names: &["Estelle", "Joshua", "Scherazard", "Olivier", "Kloe", "Agate", "Tita", "Zin"],
    },
    Game {
        kind: KIND_SC,
        size: 177_184,
        bag: 0x2_2ECC..0x2_3ECC,
        items: SC,
        mira: 0x2_534C,
        sepith: 0x2_5354,
        characters: 0x1_F44C,
        stride: 60,
        top_level: 99,
        names: &[
            "Estelle", "Joshua", "Scherazard", "Olivier", "Kloe", "Agate", "Tita", "Zin", "Kevin", "Anelace", "Josette", "Richard", "Kanone", "Kurt", "Julia",
            "Mueller",
        ],
    },
    Game {
        kind: KIND_THIRD,
        size: 184_176,
        bag: 0x2_2F0C..0x2_4B2C,
        items: THIRD,
        mira: 0x2_6BCC,
        sepith: 0x2_6BD4,
        characters: 0x1_F48C,
        stride: 60,
        top_level: 150,
        names: &[
            "Estelle", "Joshua", "Scherazard", "Olivier", "Kloe", "Agate", "Tita", "Zin", "Kevin", "Anelace", "Josette", "Richard", "Mueller", "Julia", "Ries",
            "Renne", "Deen", "Rais", "Rocco",
        ],
    },
];

fn game(d: &[u8]) -> Option<&'static Game> {
    GAMES.iter().find(|g| {
        g.sized(d.len())
            && le32(d, g.mira) <= 99_999_999
            && (0..g.names.len()).all(|i| le16(d, g.characters + i * g.stride) <= LEVEL_MOST)
            && (0..g.names.len()).any(|i| le16(d, g.characters + i * g.stride) > 0)
            && Records::Pairs.held(&d[g.bag.clone()]).is_some()
    })
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

/// The experience a level starts at in SC and the 3rd.
fn experience(level: u32) -> u32 {
    10 * level * level
}

/// Items carry their number as a tag, levels "level" and the character's place.
fn put(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let g = GAMES.iter().find(|g| g.sized(d.len())).ok_or(problem!(OutOfRange))?;
    let mut items = vec![];
    for c in chosen {
        let Some(who) = c.0.strip_prefix("level") else {
            items.push(c);
            continue;
        };
        let (Ok(who), Ok(level)) = (who.parse::<usize>(), c.1.parse::<u16>()) else { return Err(problem!(OutOfRange).into()) };
        let at = g.characters + who * g.stride;
        d[at..at + 2].copy_from_slice(&level.to_le_bytes());
        d[at + 20..at + 24].copy_from_slice(&experience(level.into()).to_le_bytes());
    }
    Records::Pairs.refill(&mut d[g.bag.clone()], items)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or(problem!(OtherFile, "not a Trails in the Sky save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Mira"], g.mira, Kind::U32, 0, i64::from(le32(d, g.mira)).max(MIRA_CAP));
    for (i, name) in ["Earth", "Water", "Fire", "Wind", "Time", "Space", "Mirage"].iter().enumerate() {
        let at = g.sepith + 4 * i;
        b.ranged(&["Sepith", name], at, Kind::U32, 0, i64::from(le32(d, at)).max(SEPITH_CAP));
    }
    for (i, name) in g.names.iter().enumerate() {
        let at = g.characters + g.stride * i;
        let level = i64::from(le16(d, at));
        if level == 0 {
            continue;
        }
        let most = level.max(g.top_level);
        if g.kind == KIND_SKY {
            b.ranged(&["Characters", name, "Level"], at, Kind::U16, 1, most);
            continue;
        }
        b.count(&["Characters", name, "Level"], level, 1, most, format!("level{i}"));
        b.ranged(&["Characters", name, "HP"], at + 8, Kind::U32, 0, le32(d, at + 4).max(le32(d, at + 8)).into());
        b.ranged(&["Characters", name, "EP"], at + 14, Kind::U16, 0, le16(d, at + 12).max(le16(d, at + 14)).into());
        b.ranged(&["Characters", name, "CP"], at + 16, Kind::U32, 0, i64::from(le32(d, at + 16)).max(200));
    }
    // One copy of each book is all there is to own.
    Records::Pairs.offer(&mut b, &d[g.bag.clone()], g.items, |_, kind| if kind == b'K' { 1 } else { 99 });
    Ok(b.finish_with(g.kind, Checksum::None, Some(put)).with_note(crate::i18n::tx("Close the game first. The save has no checksum.")))
}

#[cfg(test)]
mod tests {
    use super::super::falcom_bag::number;
    use super::*;

    fn made(g: &Game) -> Vec<u8> {
        let mut d = vec![0u8; g.size];
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        for (i, (id, n)) in [(501u32, 4u32), (800, 1), (901, 7)].into_iter().enumerate() {
            put(g.bag.start + i * 4, id | n << 16);
        }
        put(g.mira, 1234);
        put(g.sepith + 24, 77);
        put(g.characters, 30);
        d
    }

    #[test]
    fn items_levels_and_money() {
        for g in &GAMES {
            let d = made(g);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.kind_name, g.kind);
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!((&t.view["Party"]["Mira"], &t.view["Sepith"]["Mirage"]), (&1234.into(), &77.into()));
            assert_eq!(t.view["Characters"].as_object().unwrap().len(), 1);
            for (p, v) in [("Items/Supplies/Tear Balm", 0), ("Items/Supplies/Teara Balm", 9), ("Party/Mira", 5_000_000), ("Characters/Estelle/Level", 49)] {
                t.set(&format!("/{p}"), v.into()).unwrap();
            }
            assert!(t.set("/Items/Supplies/Teara Balm", 100.into()).is_err());
            assert!(t.set("/Characters/Estelle/Level", (g.top_level + 1).into()).is_err());
            let out = t.to_bytes().unwrap();
            let held: Vec<_> = Records::Pairs.held(&out[g.bag.clone()]).unwrap().iter().map(|r| (number(r), number(&r[2..]))).collect();
            assert_eq!(held, [(800, 1), (901, 7), (502, 9)]);
            assert_eq!((le16(&out, g.characters), le32(&out, g.mira)), (49, 5_000_000));
            assert_eq!(le32(&out, g.characters + 20), if g.kind == KIND_SKY { 0 } else { 24_010 });
            assert_eq!(*parse(&out).unwrap().view, *t.view);
        }
    }

    #[test]
    fn shorter_releases_open() {
        for g in &GAMES {
            let d = made(g);
            let short = &d[..g.size - SHORTER];
            assert!(looks(short));
            assert_eq!(parse(short).unwrap().to_bytes().unwrap(), short);
        }
    }

    #[test]
    fn a_broken_save_is_refused() {
        for g in &GAMES {
            let d = made(g);
            let mut full = d.clone();
            full[g.bag.clone()].fill(1);
            let mut after = d.clone();
            after[g.bag.end - 4] = 1;
            let mut level = d.clone();
            level[g.characters] = 201;
            assert!(looks(&d) && !looks(&full) && !looks(&after) && !looks(&level) && !looks(&d[1..]) && !looks(&vec![0; g.size]));
        }
    }

    #[test]
    fn every_item_has_its_own_name() {
        for g in &GAMES {
            assert!(g.items.is_sorted_by(|a, b| a.0 < b.0));
            let mut names: Vec<_> = g.items.iter().map(|x| x.2.to_ascii_uppercase()).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), g.items.len());
        }
    }

    /// SKY_SAMPLE = a save of any of the three games.
    #[test]
    fn public_sample_if_given() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(path) = std::env::var("SKY_SAMPLE") else { return };
        let file = std::fs::read(path).unwrap();
        let mut opened = decode_with(&file, &Options::default());
        assert!(encode(&opened.layers, &opened.content).unwrap() == file, "unchanged");
        let Content::Tree(doc) = &mut opened.content else { panic!("not opened") };
        assert!(KINDS.contains(&doc.kind_name.as_str()));
        doc.set("/Party/Mira", 1_234_567.into()).unwrap();
        doc.set("/Items/Supplies/Tear Balm", 0.into()).unwrap();
        doc.set("/Items/Supplies/Teara Balm", 42.into()).unwrap();
        if doc.view.pointer("/Characters/Estelle/Level").is_some() {
            doc.set("/Characters/Estelle/Level", 44.into()).unwrap();
        }
        if let Ok(to) = std::env::var("SKY_OUT") {
            std::fs::write(to, encode(&opened.layers, &opened.content).unwrap()).unwrap();
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(&GAMES[0]), 30);
    }
}
