//! Grand Theft Auto: Liberty City Stories and Vice City Stories (PlayStation 2): five named blocks
//! (`SIMP`, `SRPT`, `GRGE`, `PLYR`, `STAT`), each `[4-letter name][u32 size][data]`, then leftovers of
//! memory up to a fixed file size. The last four bytes are the sum of every byte before them.
//!
//! Where the money, rewards and statistics sit comes from public notes on the Liberty City Stories
//! format (facts), checked on public saves of both games. The weapons held are not in these blocks.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND_LCS: &str = "GTA Liberty City Stories save";
pub const KIND_VCS: &str = "GTA Vice City Stories save";

struct Game {
    kind: &'static str,
    file: usize,
    /// Sizes of `SIMP` and `STAT`; `PLYR` has 400 bytes in both.
    simple: usize,
    stats: usize,
    /// The most hidden packages, where the game has any.
    packages: Option<i64>,
    /// (label, offset in `STAT`, float, maximum)
    fields: &'static [(&'static str, usize, bool, i64)],
}

const GAMES: [Game; 2] = [
    Game {
        kind: KIND_LCS,
        file: 102_400,
        simple: 248,
        stats: 897,
        packages: Some(100),
        fields: &[
            ("Progress made", 120, true, 171),
            ("Total progress in the game", 124, true, 171),
            ("Days passed", 160, false, 99_999),
            ("Unique stunt jumps found", 192, false, 26),
            ("Total unique stunt jumps", 196, false, 26),
            ("Missions given", 200, false, 9_999),
            ("Times arrested", 152, false, 99_999),
            ("Times died", 156, false, 99_999),
            ("People killed by the player", 0, false, 9_999_999),
            ("Cars exploded", 8, false, 9_999_999),
            ("Boats exploded", 12, false, 9_999_999),
            ("Rounds fired", 20, false, 99_999_999),
            ("Helicopters destroyed", 116, false, 99_999),
        ],
    },
    Game {
        kind: KIND_VCS,
        file: 98_304,
        simple: 260,
        stats: 958,
        packages: None,
        fields: &[
            ("Progress made", 120, true, 240),
            ("Total progress in the game", 124, true, 240),
            ("Days passed", 156, false, 99_999),
            ("Unique stunt jumps found", 188, false, 36),
            ("Total unique stunt jumps", 192, false, 36),
            ("Missions given", 196, false, 9_999),
            ("Times arrested", 148, false, 99_999),
            ("Times died", 152, false, 99_999),
            ("People killed by the player", 0, false, 9_999_999),
            ("Cars exploded", 8, false, 9_999_999),
            ("Boats exploded", 12, false, 9_999_999),
            ("Rounds fired", 20, false, 99_999_999),
            ("Helicopters destroyed", 116, false, 99_999),
        ],
    },
];

const NAMES: [&[u8; 4]; 5] = [b"SIMP", b"SRPT", b"GRGE", b"PLYR", b"STAT"];

/// The game, and where the data of `SIMP`, `PLYR` and `STAT` starts.
fn places(d: &[u8]) -> Option<(&'static Game, [usize; 3])> {
    let g = GAMES.iter().find(|g| g.file == d.len())?;
    let mut at = 0;
    let mut found = [(0, 0); 5];
    for (name, f) in NAMES.iter().zip(&mut found) {
        let head = d.get(at..at + 8).filter(|h| &h[..4] == *name)?;
        let n = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
        *f = (at + 8, n);
        at = (at + 8).checked_add(n).filter(|&e| e <= d.len() - 4)?;
    }
    ((found[0].1, found[3].1, found[4].1) == (g.simple, 400, g.stats)).then_some((g, [found[0].0, found[3].0, found[4].0]))
}

pub fn looks(d: &[u8]) -> bool {
    places(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (g, [simple, p, stats]) = places(d).ok_or("not a GTA Liberty City Stories or Vice City Stories save")?;
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Money"], p, Kind::I32, 0, 99_999_999);
    b.ranged(&["Player", "Money shown on screen"], p + 15, Kind::I32, 0, 99_999_999);
    b.ranged(&["Clock", "Hour"], simple + 28, Kind::U8, 0, 23);
    b.ranged(&["Clock", "Minute"], simple + 29, Kind::U8, 0, 59);
    if let Some(all) = g.packages {
        b.ranged(&["Player", "Hidden packages collected"], p + 19, Kind::I32, 0, all);
        for (label, at) in [("Infinite sprint", 27), ("Fast reload", 31), ("Fireproof", 35), ("Get out of jail free", 41), ("Get out of hospital free", 45)] {
            b.tick(&["Rewards", label], p + at, Kind::U8, 0);
        }
        b.ranged(&["Rewards", "Maximum health"], p + 39, Kind::U8, 100, 200);
        b.ranged(&["Rewards", "Maximum armor"], p + 40, Kind::U8, 100, 200);
    }
    for &(label, off, float, max) in g.fields {
        b.ranged(&["Statistics", label], stats + off, if float { Kind::F32Int } else { Kind::I32 }, 0, max);
    }
    Ok(b.finish(g.kind, Checksum::Custom(super::gta3::fix_sum)).with_note(tx("Close the emulator first. Money is kept in two places and both should match.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(g: &Game) -> Vec<u8> {
        let mut d = Vec::new();
        for (name, n) in NAMES.iter().zip([g.simple, 64, 32, 400, g.stats]) {
            d.extend_from_slice(*name);
            d.extend_from_slice(&(n as u32).to_le_bytes());
            d.resize(d.len() + n, 0);
        }
        d.resize(g.file, 0);
        super::super::gta3::fix_sum(&mut d);
        d
    }

    #[test]
    fn both_games() {
        for g in &GAMES {
            let d = blank(g);
            assert!(looks(&d) && !looks(&d[1..]) && !looks(&vec![0; g.file]));
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (g.kind, d.clone()));
            assert_eq!(doc.view.pointer("/Rewards/Fireproof").is_some(), g.packages.is_some());
            doc.set("/Player/Money", 1_000_000.into()).unwrap();
            doc.set("/Statistics/Progress made", 100.into()).unwrap();
            doc.set("/Clock/Hour", 23.into()).unwrap();
            assert!(doc.set("/Clock/Hour", 24.into()).is_err());
            let out = doc.to_bytes().unwrap();
            let (_, [simple, p, stats]) = places(&out).unwrap();
            assert_eq!(out[p..p + 4], 1_000_000i32.to_le_bytes());
            assert_eq!((out[simple + 28], &out[stats + 120..stats + 124]), (23, &100f32.to_le_bytes()[..]));
            let n = out.len() - 4;
            assert_eq!(out[n..], out[..n].iter().map(|&b| u32::from(b)).sum::<u32>().to_le_bytes());
        }
    }
}
