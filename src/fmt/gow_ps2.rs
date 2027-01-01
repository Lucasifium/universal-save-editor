//! God of War and God of War II for the PlayStation 2: `data<n>.bin` in the save folder is one save.
//! It starts with a marker and ends with the sum of all 32-bit words before it.
//!
//! Kratos's health, magic and rage are three floats in a row, the red orbs follow, and then
//! come the upgrades. Every six Gorgon Eyes or Phoenix Feathers make a bar longer. The order of
//! the floats is known from cheat lists, the rest from public saves.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const GOW1: &str = "God of War (PlayStation 2) save";
pub const GOW2: &str = "God of War II (PlayStation 2) save";

struct Game {
    kind: &'static str,
    mark: [u8; 4],
    len: usize,
    health: usize,
    orbs: usize,
    /// How long the health and the magic bar are.
    bars: usize,
    eyes: usize,
    rage: bool,
}

const GAMES: [Game; 2] = [
    Game { kind: GOW1, mark: [0xD1, 0xBA, 0xFE, 0xCA], len: 81920, health: 0x76, orbs: 0x86, bars: 0x94, eyes: 0x9D, rage: true },
    Game { kind: GOW2, mark: [0xD4, 0xBA, 0xFE, 0xCA], len: 40960, health: 0xA2, orbs: 0xB6, bars: 0xCC, eyes: 0xDC, rage: false },
];

fn sum(d: &[u8]) -> [u8; 4] {
    d[..d.len() - 4].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))).to_le_bytes()
}

fn game(d: &[u8]) -> Option<&'static Game> {
    GAMES.iter().find(|g| d.len() == g.len && d.starts_with(&g.mark) && d[g.len - 4..] == sum(d) && d[g.bars] <= 4 && d[g.bars + 1] <= 5)
}

pub fn looks_like(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or(problem!(OtherFile, "not a God of War save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["General", "Red orbs"], g.orbs, Kind::U32, 0, 999_999);
    b.ranged(&["General", "Health"], g.health, Kind::F32Int, 1, 200);
    let bar = |most: [u64; 6], n| (0..n).map(|i| (most[i].to_string(), i as u64)).collect::<Vec<_>>();
    b.pick(&["General", "Maximum health"], g.bars, Kind::U8, &bar([100, 125, 150, 175, 200, 0], 5));
    b.ranged(&["General", "Magic"], g.health + 4, Kind::F32Int, 0, 200);
    b.pick(&["General", "Maximum magic"], g.bars + 1, Kind::U8, &bar([0, 100, 125, 150, 175, 200], 6));
    if g.rage {
        b.ranged(&["General", "Rage"], g.health + 8, Kind::F32Int, 0, 100);
    }
    b.ranged(&["General", "Gorgon Eyes"], g.eyes, Kind::U8, 0, 18);
    b.ranged(&["General", "Phoenix Feathers"], g.eyes + 1, Kind::U8, 0, 18);
    Ok(b.finish(g.kind, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn fix(d: &mut Vec<u8>) {
    let (at, sum) = (d.len() - 4, sum(d));
    d[at..].copy_from_slice(&sum);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_games() {
        for g in &GAMES {
            let mut d = vec![0u8; g.len];
            d[..4].copy_from_slice(&g.mark);
            d[g.health..g.health + 4].copy_from_slice(&100f32.to_le_bytes());
            assert!(!looks_like(&d));
            fix(&mut d);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, g.kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/General/Maximum health").unwrap(), "100");
            doc.set("/General/Red orbs", 5000.into()).unwrap();
            doc.set("/General/Maximum health", "200".into()).unwrap();
            doc.set("/General/Health", 150.into()).unwrap();
            assert!(doc.set("/General/Gorgon Eyes", 19.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert!(looks_like(&out));
            assert_eq!((out[g.orbs], out[g.bars], &out[g.health..g.health + 4]), (0x88, 4, &150f32.to_le_bytes()[..]));
        }
    }
}
