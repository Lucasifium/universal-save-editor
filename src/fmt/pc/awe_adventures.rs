//! Adventure games of AWE Games (the three Agatha Christie mysteries, The SpongeBob SquarePants
//! Movie, Cold Case Files): parts with a four-letter tag written backwards. The part `TAGS` holds
//! the state of the story, every entry a name of 64 letters and a number.

use super::super::bytes::u16_at;
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const TAGS: &[u8] = b"SGAT";
const NAME: usize = 64;
const STEP: usize = 0x1C;

struct Game {
    kind: &'static str,
    start: &'static [u8],
    /// Where the story stands, or one `STEP` before or after it.
    tags: usize,
    /// Two bytes for a letter instead of one.
    wide: bool,
}

const GAMES: [Game; 5] = [
    Game { kind: "And Then There Were None save", start: b"CSED", tags: 0x1C4, wide: false },
    Game { kind: "Murder on the Orient Express save", start: b"CSED", tags: 0xD94, wide: true },
    Game { kind: "Evil Under the Sun save", start: b"CSED", tags: 0x1394, wide: true },
    Game { kind: "The SpongeBob SquarePants Movie save", start: b"CSED", tags: 0x168, wide: false },
    Game { kind: "Cold Case Files save", start: b"ACOL", tags: 0x128, wide: false },
];

fn name(d: &[u8], wide: bool) -> Option<String> {
    let step = if wide { 2 } else { 1 };
    let letters: Vec<u8> = d.chunks_exact(step).map(|c| c[0]).take_while(|c| *c != 0).collect();
    let sound = letters.len() < NAME && letters.iter().all(|c| (b' '..0x7F).contains(c)) && d.chunks_exact(step).take(letters.len()).all(|c| !wide || c[1] == 0);
    (sound && !letters.is_empty()).then(|| letters.into_iter().map(char::from).collect())
}

/// The game, and the name and place of every number.
fn open(d: &[u8]) -> Option<(&'static Game, Vec<(String, usize)>)> {
    let tags = |g: &Game| [g.tags, g.tags - STEP, g.tags + STEP].into_iter().find(|at| d.get(*at..at + 4) == Some(TAGS));
    let (game, tags) = GAMES.iter().filter(|g| d.starts_with(g.start)).find_map(|g| Some((g, tags(g)?)))?;
    let count = usize::from(u16_at(d, tags + 4)?);
    let long = if game.wide { 2 * NAME } else { NAME };
    let all = (0..count).map(|i| {
        let at = tags + 6 + i * (long + 2);
        d.get(at..at + long + 2)?;
        Some((name(&d[at..at + long], game.wide)?, at + long))
    });
    Some((game, all.collect::<Option<Vec<_>>>().filter(|all| !all.is_empty())?))
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (game, all) = open(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Entries"], all.len());
    let mut seen = vec![];
    for (name, at) in all {
        let now = u16_at(d, at).ok_or(ODD)?;
        let name = unique(&mut seen, &name);
        let path = ["Story", name.as_str(), "Value"];
        // Yes or no. What counts higher has no known limit and is shown only.
        if now <= 1 {
            b.ranged(&path, at, Kind::U16, 0, 1);
        } else {
            b.info(&path, now);
        }
    }
    Ok(b.finish(game.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(game: &Game) -> Vec<u8> {
        let mut d = game.start.to_vec();
        d.resize(game.tags, 0xCD);
        d.extend(TAGS);
        d.extend([3, 0]);
        for (name, value) in [("rainstart", 0u16), ("jetty_scuttle", 1), ("rainstart", 7)] {
            let mut n = vec![];
            for c in name.bytes() {
                n.push(c);
                n.extend(game.wide.then_some(0));
            }
            n.resize(if game.wide { 128 } else { 64 }, 0);
            d.extend(n);
            d.extend(value.to_le_bytes());
        }
        d.extend(b"TATS\x0c\0");
        d
    }

    #[test]
    fn the_story_changes() {
        for game in &GAMES {
            let d = sample(game);
            assert!(looks(&d), "{}", game.kind);
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (game.kind, d.clone()));
            assert_eq!(doc.view["Story"]["rainstart (2)"]["Value"], 7);
            doc.set("/Story/jetty_scuttle/Value", 0.into()).unwrap();
            assert!(doc.set("/Story/rainstart/Value", 2.into()).is_err());
            assert!(!doc.editable.contains_key("/Story/rainstart (2)/Value"));
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
            for n in 0..d.len() {
                looks(&d[..n]);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for game in &GAMES {
            crate::edit_fuzz::edits_hold("slot1.ac1", &sample(game), 10);
        }
    }
}
