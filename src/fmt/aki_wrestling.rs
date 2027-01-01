//! The wrestling games AKI made for the Nintendo 64: WCW/nWo Revenge and WWF WrestleMania 2000.
//! SRAM saves (`.sra`, 32 KiB, or an emulator's combined `.srm`) with a record for each wrestler:
//! four outfits, each with a name of its own, then a sum. A record without the right sum is left
//! alone.

use super::bytes::be32;
use super::n64data::{sram, sram_put};
use crate::tree::{Backend, TreeDoc};
use serde_json::{Map, Value};

pub const REVENGE: &str = "WCW/nWo Revenge save";
pub const WRESTLEMANIA: &str = "WWF WrestleMania 2000 save";

const OUTFITS: usize = 4;
const SUM: usize = 4;

#[derive(Debug, Clone, Copy)]
struct Game {
    kind: &'static str,
    /// What the save starts with, eight times over: the date of the game's build.
    mark: [u8; 4],
    first: usize,
    count: usize,
    /// How long an outfit is, and a wrestler without the sum.
    outfit: usize,
    record: usize,
    /// Where the name for the ring is; the full name is at the start of an outfit.
    short: usize,
}

/// Letters that fit the ring name.
const SHORT: usize = 10;

const GAMES: [Game; 2] = [
    Game { kind: REVENGE, mark: [0x19, 0x97, 0x10, 0x21], first: 0x6bc, count: 63, outfit: 0x26, record: 0x98, short: 24 },
    Game { kind: WRESTLEMANIA, mark: [0x19, 0x99, 0x09, 0x01], first: 0x12c, count: 66, outfit: 0x40, record: 0x108, short: 28 },
];

pub(super) fn sum(record: &[u8]) -> u32 {
    record.iter().zip(0u32..).fold(0, |s: u32, (b, i)| s.wrapping_add(u32::from(*b) << (i % 16)).wrapping_add(i))
}

impl Game {
    fn of(d: &[u8]) -> Option<Self> {
        GAMES.into_iter().find(|g| d.len() == 0x8000 && d[..0x20].chunks(4).all(|c| c == g.mark) && !g.records(d).is_empty())
    }

    /// The wrestlers whose sum is right, by number and place.
    fn records(self, d: &[u8]) -> Vec<(usize, usize)> {
        let places = (0..self.count).map(|i| (i + 1, self.first + i * (self.record + SUM)));
        places.filter(|(_, at)| be32(d, at + self.record) == sum(&d[*at..at + self.record])).collect()
    }
}

fn valid(d: &[u8]) -> bool {
    Game::of(d).is_some()
}

pub fn looks(d: &[u8]) -> bool {
    sram(d, valid).is_some()
}

fn text(d: &[u8]) -> Option<String> {
    let end = d.iter().position(|c| *c == 0).unwrap_or(d.len());
    let letters = d[..end].iter().all(|c| (0x20..0x7f).contains(c)) && d[end..].iter().all(|c| *c == 0);
    letters.then(|| d[..end].iter().map(|c| char::from(*c)).collect())
}

#[derive(Debug, Clone)]
struct Names {
    save: Vec<u8>,
    /// Where each name is, how many letters it can have, and the wrestler it belongs to.
    names: Vec<(usize, usize, usize)>,
    record: usize,
}

impl Backend for Names {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.save.clone());
        }
        let (_, mut d) = sram(&self.save, valid).ok_or(problem!(OtherFile, "not a wrestling save"))?;
        for (leaf, v) in changes {
            self.check(*leaf, v)?;
            let (at, room, wrestler) = self.names[*leaf];
            let new = v.as_str().unwrap_or_default().as_bytes();
            d[at..at + room].fill(0);
            d[at..at + new.len()].copy_from_slice(new);
            let end = wrestler + self.record;
            let new = sum(&d[wrestler..end]);
            d[end..end + SUM].copy_from_slice(&new.to_be_bytes());
        }
        Ok(sram_put(&self.save, &d, valid))
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let room = self.names[leaf].1;
        let s = v.as_str().ok_or(problem!(Text))?;
        if s.is_empty() || s.len() > room || !s.bytes().all(|c| (0x20..0x7f).contains(&c)) {
            return Err(problem!(Letters, fmt "expected 1 to {room} plain letters, digits or signs"));
        }
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(save: &[u8]) -> Result<TreeDoc, String> {
    let (_, d) = sram(save, valid).ok_or(problem!(OtherFile, "not a wrestling save"))?;
    let game = Game::of(&d).ok_or(problem!(OtherFile, "not a wrestling save"))?;
    let (mut names, mut editable, mut outfits) = (vec![], std::collections::HashMap::new(), Map::new());
    for outfit in 0..OUTFITS {
        let mut wrestlers = Map::new();
        for (number, at) in game.records(&d) {
            let mut row = Map::new();
            let start = at + outfit * game.outfit;
            // The full name keeps its last byte empty.
            for (what, from, room) in [("Name", start, game.short - 1), ("Ring name", start + game.short, SHORT)] {
                let Some(name) = text(&d[from..from + room]).filter(|n| !n.is_empty()) else { continue };
                editable.insert(format!("/Outfit {}/{number:02}/{what}", outfit + 1), names.len());
                names.push((from, room, at));
                row.insert(what.into(), name.into());
            }
            wrestlers.insert(format!("{number:02}"), row.into());
        }
        outfits.insert(format!("Outfit {}", outfit + 1), wrestlers.into());
    }
    let backend = Names { save: save.to_vec(), names, record: game.record };
    let mut doc = TreeDoc::new(outfits.into(), editable, game.kind, Box::new(backend));
    doc.note = Some(crate::i18n::tx("Close the emulator first.").into());
    Ok(doc)
}

/// A made up save of each game, with two wrestlers.
#[cfg(test)]
pub(crate) fn samples() -> [Vec<u8>; 2] {
    GAMES.map(|g| {
        let mut d = vec![0; 0x8000];
        d[..0x20].copy_from_slice(&g.mark.repeat(8));
        for (i, name) in ["Player One", "Player Two"].iter().enumerate() {
            let at = g.first + i * (g.record + SUM);
            for outfit in 0..OUTFITS {
                let from = at + outfit * g.outfit;
                d[from..from + 10].copy_from_slice(name.as_bytes());
                d[from + g.short..from + g.short + 6].copy_from_slice(b"Player");
                d[from + g.outfit - 1] = 0xef;
            }
            let new = sum(&d[at..at + g.record]);
            d[at + g.record..at + g.record + SUM].copy_from_slice(&new.to_be_bytes());
        }
        d
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrestlers_are_renamed_and_keep_their_sums() {
        for (d, g) in samples().iter().zip(GAMES) {
            assert!(looks(d));
            let mut doc = parse(d).unwrap();
            assert_eq!((doc.kind_name.as_str(), &doc.to_bytes().unwrap()), (g.kind, d));
            assert_eq!(doc.view["Outfit 4"]["02"], serde_json::json!({ "Name": "Player Two", "Ring name": "Player" }));
            doc.set("/Outfit 2/02/Name", "Short".into()).unwrap();
            doc.set("/Outfit 2/02/Ring name", "Ten Letter".into()).unwrap();
            assert!(doc.set("/Outfit 2/02/Ring name", "Eleven Lett".into()).is_err());
            assert!(doc.set("/Outfit 2/02/Name", "".into()).is_err());
            let new = doc.to_bytes().unwrap();
            let again = parse(&new).unwrap();
            assert_eq!(again.view, doc.view);
            let at = g.first + g.record + SUM + g.outfit;
            assert_eq!((&new[at..at + 11], &new[at + g.short..at + g.short + 11]), (&b"Short\0\0\0\0\0\0"[..], &b"Ten Letter\0"[..]));
            assert_eq!(new[..at - g.outfit], d[..at - g.outfit]);
        }
    }

    #[test]
    fn a_wrestler_with_a_wrong_sum_is_left_out() {
        for (mut d, g) in samples().into_iter().zip(GAMES) {
            d[g.first] ^= 1;
            assert!(parse(&d).unwrap().view["Outfit 1"].get("01").is_none());
            d[g.first + g.record + SUM] ^= 1;
            assert!(!looks(&d) && !looks(&d[1..]) && !looks(&[]) && !looks(&vec![0; 0x8000]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for d in samples() {
            crate::edit_fuzz::edits_hold("wrestling", &d, 30);
        }
    }
}
