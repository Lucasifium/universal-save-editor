//! Nancy Drew: Stay Tuned for Danger, Message in a Haunted Mansion and Treasure in the Royal
//! Tower. A save (`NANSTD1.SAV`) always has the same length and holds the title, what the hero
//! carries, the clocks and one number for everything that can have happened. What each of those
//! numbers stands for comes from ScummVM (`engines/nancy` and `devtools/create_nancy`, GPL-3.0,
//! see THIRD_PARTY_NOTICES.md).

use super::bytes::{size_at, u32_at};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Nancy Drew save";

struct Game {
    size: usize,
    /// Words of the title at the start of the file.
    title: &'static str,
    /// Milliseconds played.
    time: usize,
    events: usize,
    /// The number for something that has happened; one less means it has not.
    yes: u32,
    puzzles: &'static [(usize, &'static str)],
}

const GAMES: [Game; 3] = [
    Game {
        size: 28_599,
        title: "Stay Tuned For Danger",
        time: 0x1AB,
        events: 0x1DC,
        yes: 2,
        puzzles: &[
            (80, "Side entrance"),
            (77, "Ripped letter"),
            (79, "Riddle"),
            (81, "Tower"),
            (78, "Levers"),
            (74, "Briefcase"),
            (76, "Control room lock"),
            (75, "Clock"),
            (73, "Bomb"),
        ],
    },
    Game {
        size: 29_618,
        title: "Haunted Mansion",
        time: 0x1B1,
        events: 0x1E6,
        yes: 1,
        puzzles: &[
            (234, "Attic"),
            (238, "Charm"),
            (239, "Desk"),
            (240, "Dumbwaiter"),
            (243, "Inlay"),
            (244, "Mantle"),
            (245, "Piano"),
            (246, "Safe"),
            (247, "Slider"),
            (248, "Spindle"),
            (249, "Template"),
            (298, "Tiles"),
            (250, "Zodiac"),
        ],
    },
    Game {
        size: 30_392,
        title: "Royal Tower",
        time: 0x1E5,
        events: 0x21A,
        yes: 1,
        puzzles: &[
            (278, "Chains"),
            (279, "Crest"),
            (281, "Door"),
            (282, "Garden gate"),
            (283, "Globe"),
            (284, "Keypad"),
            (285, "Lever"),
            (286, "Ricochet"),
            (287, "Riddle"),
            (288, "Sextant"),
            (289, "Shaft door"),
        ],
    },
];

fn game(d: &[u8]) -> Option<&'static Game> {
    let game = GAMES.iter().find(|g| g.size == d.len())?;
    let titled = u32_at(d, 0) == Some(1) && memchr::memmem::find(&d[..0x60], game.title.as_bytes()).is_some();
    let known = |&(n, _): &(usize, &str)| u32_at(d, game.events + 4 * n).is_some_and(|v| v == game.yes || v == game.yes - 1);
    (titled && game.puzzles.iter().all(known)).then_some(game)
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let game = game(d).ok_or("not a Nancy Drew save")?;
    let mut b = Builder::new(d);
    b.info(&["Game", "Title"], game.title);
    b.info(&["Game", "Play time (seconds)"], size_at(d, game.time).unwrap_or(0) / 1000);
    let both = Choices::new(&[("Yes".to_string(), game.yes.into()), ("No".to_string(), (game.yes - 1).into())]);
    for (event, name) in game.puzzles {
        b.pick_from(&["Puzzles", name, "Solved"], game.events + 4 * event, Kind::U32, &both);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample(n: usize) -> Vec<u8> {
        let game = &GAMES[n];
        let mut d = vec![0; game.size];
        d[0] = 1;
        d[0x22..0x22 + game.title.len()].copy_from_slice(game.title.as_bytes());
        d[game.time..game.time + 4].copy_from_slice(&3_536_000u32.to_le_bytes());
        for (i, (event, _)) in game.puzzles.iter().enumerate() {
            d[game.events + 4 * event] = game.yes as u8 - (i % 2) as u8;
        }
        d
    }

    #[test]
    fn puzzles_change_in_place() {
        for (n, solved, open) in [(0, "Side entrance", "Ripped letter"), (1, "Attic", "Charm"), (2, "Chains", "Crest")] {
            let d = sample(n);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Game"]["Play time (seconds)"], 3536);
            assert_eq!(doc.view["Puzzles"][solved]["Solved"], "Yes");
            doc.set(&format!("/Puzzles/{open}/Solved"), "Yes".into()).unwrap();
            doc.set(&format!("/Puzzles/{solved}/Solved"), "No".into()).unwrap();
            let out = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!((&out.view["Puzzles"][open]["Solved"], &out.view["Puzzles"][solved]["Solved"]), (&"Yes".into(), &"No".into()));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("NANSTD1.SAV", &sample(1), 30);
    }
}
