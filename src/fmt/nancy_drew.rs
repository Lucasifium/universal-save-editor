//! The Nancy Drew games from Stay Tuned for Danger to The Curse of Blackmoor Manor (the later ones
//! are in nancy_drew_sections.rs). A save (`NANSTD1.SAV`) always has the same length and holds the title, what the hero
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
    /// Milliseconds played, where that is known.
    time: Option<usize>,
    events: usize,
    /// The number for something that has happened; one less means it has not.
    yes: u32,
    puzzles: &'static [(usize, &'static str)],
}

const GAMES: [Game; 10] = [
    Game {
        size: 28_599,
        title: "Stay Tuned For Danger",
        time: Some(0x1AB),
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
        time: Some(0x1B1),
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
        time: Some(0x1E5),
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
    Game {
        size: 30_897,
        title: "The Final",
        time: Some(0x203),
        events: 0x238,
        yes: 1,
        puzzles: &[
            (224, "Tile move"),
            (225, "Control keypad"),
            (226, "Coin souvenir"),
            (227, "Depot door"),
            (228, "JJ box coin"),
            (229, "JJ box lid"),
            (230, "JJ panel"),
            (231, "Keymaker"),
            (232, "Monty"),
            (233, "Palm pilot"),
            (234, "Pencil trick"),
            (235, "Ropes"),
            (236, "Safe"),
            (237, "Spark gate"),
            (281, "Cage trick"),
        ],
    },
    Game {
        size: 91_258,
        title: "Scarlet Hand",
        time: Some(0x215),
        events: 0x24A,
        yes: 1,
        puzzles: &[
            (317, "Basketball"),
            (318, "Bul"),
            (319, "Calendar"),
            (320, "Cinnabar"),
            (321, "Elements"),
            (322, "Eye"),
            (323, "God match"),
            (334, "Ham"),
            (335, "HH password"),
            (336, "Key puzzle, east"),
            (337, "Key puzzle, north"),
            (338, "Key puzzle, south"),
            (339, "Key puzzle, west"),
            (340, "Lamat"),
            (341, "Landa code"),
            (342, "Leche"),
            (346, "Logograph match"),
            (347, "Logograph numbers"),
            (358, "Maze"),
            (359, "Mercury"),
            (360, "Mold"),
            (361, "Narrations"),
            (362, "Nightmare"),
            (363, "Number channel"),
            (364, "Pottery task"),
            (365, "Smuggler station"),
            (366, "Sonny's password"),
            (367, "SpectroX"),
            (368, "Sulphur"),
        ],
    },
    Game {
        size: 92_212,
        title: "Moon Lake",
        time: Some(0x387),
        events: 0x3BC,
        yes: 1,
        puzzles: &[
            (392, "Bail"),
            (393, "Bait"),
            (394, "Birds"),
            (398, "Boards"),
            (399, "Cardinal"),
            (400, "Cassette"),
            (401, "Dog levers"),
            (402, "Fire"),
            (403, "Floor"),
            (404, "Gold door"),
            (405, "Goldfinch"),
            (406, "Hawk"),
            (407, "Historical"),
            (408, "Jay"),
            (409, "Prime"),
            (410, "Robin"),
            (411, "Roman"),
            (412, "Safe"),
            (413, "Screws"),
            (414, "Shed escape"),
            (415, "Spark"),
            (416, "Spigot"),
            (417, "Spigot switch"),
            (418, "Stack"),
            (419, "Tanager"),
            (420, "Tomb"),
            (421, "Tomb lock"),
            (422, "Toolbox"),
            (423, "Tumbler"),
            (424, "Water sample"),
        ],
    },
    Game {
        size: 95_797,
        title: "Carousel",
        time: Some(0x392),
        events: 0x3C7,
        yes: 1,
        puzzles: &[
            (339, "Brass ring"),
            (340, "Coaster"),
            (341, "Dowel"),
            (342, "Fundae"),
            (343, "Gear room"),
            (344, "Harmonica tune"),
            (345, "Hidden door"),
            (346, "House"),
            (347, "IC keypad"),
            (348, "Lemon"),
            (349, "Locker"),
            (350, "Midway repair"),
            (351, "Nickname spin"),
            (352, "Organ"),
            (353, "Quest 1"),
            (354, "Quest 2"),
            (355, "Reader"),
            (356, "Resistors"),
            (357, "Riddle"),
            (358, "Rolfe letter"),
            (359, "Roll cabinet"),
            (360, "Roll frame"),
            (361, "Skewer"),
            (362, "Solder"),
            (363, "Spook arm"),
            (364, "Spook red tag"),
            (365, "Spook 10"),
            (366, "Spook 10 ring"),
            (367, "Steno horse"),
            (368, "Tissues"),
        ],
    },
    Game {
        size: 115_501,
        title: "Deception Island",
        time: Some(0x16E8),
        events: 0x171D,
        yes: 1,
        puzzles: &[
            (396, "AJ Hilda object"),
            (397, "Books"),
            (398, "Bottle dislodge"),
            (399, "Buoys"),
            (400, "Center games"),
            (401, "Chess task"),
            (402, "Clam task"),
            (403, "Crab"),
            (404, "Flush"),
            (409, "Geocache"),
            (410, "GPS beach"),
            (411, "GPS cache A"),
            (412, "GPS cache B"),
            (413, "Hawkins door"),
            (414, "Hawkins key"),
            (415, "Hawkins lock"),
            (416, "Letter assembler"),
            (417, "LIG wall"),
            (418, "Lighthouse door"),
            (419, "Lighthouse turn"),
            (420, "Morse code"),
            (421, "Morse oil"),
            (422, "Morse repair"),
            (423, "Necklace box"),
            (424, "Permit task"),
            (425, "Pipes"),
            (426, "Quiz"),
            (427, "Red mulberry"),
            (429, "Sandwich"),
            (431, "Own sandwich"),
            (432, "Shanghai riddle"),
            (433, "Slider heck"),
            (434, "Trap door"),
            (435, "TUN wall"),
            (436, "Whale call"),
            (437, "Whale feed"),
            (438, "Whale quiz"),
            (439, "Whale survivor"),
            (440, "Wood ID"),
            (441, "Wood sample"),
            (445, "Whale quiz level 4"),
        ],
    },
    Game {
        size: 155_713,
        title: "Shadow Ranch",
        time: Some(0x241C),
        events: 0x2451,
        yes: 1,
        puzzles: &[
            (498, "Ace"),
            (499, "Agate"),
            (500, "Animal feed"),
            (501, "Arrowhead task"),
            (502, "Barrel race"),
            (503, "Basket repair"),
            (504, "Blanket chest"),
            (505, "Bob"),
            (506, "Bottle"),
            (507, "Bridle assembly"),
            (508, "Burnt note"),
            (509, "Cake"),
            (510, "Campfire"),
            (511, "Chicken feed"),
            (512, "Chicken wire"),
            (513, "Clyde"),
            (514, "Compartment"),
            (516, "Cowboy game 1"),
            (517, "Display task"),
            (518, "Eggs"),
            (519, "Hash marks"),
            (520, "Horse feed"),
            (521, "Inner Frances"),
            (522, "Inner Meryl"),
            (523, "Jail escape"),
            (524, "Kindling"),
            (525, "Lasso"),
            (526, "Lasso game"),
            (527, "Locket"),
            (528, "Magnet shoe"),
            (529, "Marz flower"),
            (530, "Meryl locket"),
            (531, "Mud wall"),
            (532, "Music box"),
            (533, "Night task"),
            (534, "Petrified"),
            (535, "Petro puzzle one"),
            (536, "Petro puzzle two"),
            (537, "Piano"),
            (538, "Purse"),
            (539, "Quiz"),
            (540, "Ring display"),
            (541, "Rolltop"),
            (542, "Secret door puzzle"),
            (543, "Store game"),
            (544, "Treasure"),
            (545, "Treasure decode"),
            (546, "Trunk"),
            (547, "Tuning fork puzzle"),
            (548, "Veggies"),
            (551, "Water bucket"),
            (552, "Wood split"),
        ],
    },
    Game {
        size: 170_770,
        title: "Blackmoor Manor",
        time: None,
        events: 0x2E86,
        yes: 1,
        puzzles: &[
            (958, "13 ghosts"),
            (959, "Air flow"),
            (960, "Alchemy test"),
            (961, "All columns"),
            (962, "Apple"),
            (963, "Automaton"),
            (964, "Bee"),
            (965, "Bells"),
            (966, "Bonnet"),
            (967, "Book"),
            (968, "Brigitte"),
            (969, "Bul"),
            (970, "Bulls eye"),
            (971, "East"),
            (972, "Fire lock"),
            (973, "Gargoyle light"),
            (974, "Gargoyle turn"),
            (975, "Ghosts"),
            (976, "Ghosts again"),
            (977, "Glass"),
            (978, "Grenny"),
            (979, "Hill"),
            (980, "Jigsaw"),
            (981, "Jupiter column"),
            (982, "Jupiter knight"),
            (983, "Keys"),
            (984, "Leech"),
            (985, "Login"),
            (986, "Mars column"),
            (987, "Mars knight"),
            (988, "Match constellation"),
            (989, "Maze"),
            (990, "Mercury column"),
            (991, "Mercury knight"),
            (992, "Mitten"),
            (993, "Moon box"),
            (994, "Moon column"),
            (995, "Moon knight"),
            (996, "Moon panel"),
            (997, "Multi-arm"),
            (998, "Muse code"),
            (999, "Oil flow"),
            (1000, "One column"),
            (1001, "Petroglyph"),
            (1002, "Plant task"),
            (1003, "Rune lock"),
            (1004, "Sanctum key"),
            (1005, "Saturn column"),
            (1006, "Saturn knight"),
            (1007, "Silly"),
            (1008, "Skulls"),
            (1009, "Slider lock"),
            (1010, "Slider puzzle"),
            (1011, "Sonnet"),
            (1012, "Squeaky key"),
            (1013, "Squeaky lock"),
            (1014, "Type"),
            (1015, "Venus column"),
            (1016, "Venus knight"),
            (1017, "Well lock"),
            (1018, "Word lock"),
            (1019, "Zodiac"),
        ],
    },
];

fn game(d: &[u8]) -> Option<&'static Game> {
    let game = GAMES.iter().find(|g| g.size == d.len())?;
    let titled = memchr::memmem::find(&d[..0x60], game.title.as_bytes()).is_some();
    let known = |&(n, _): &(usize, &str)| u32_at(d, game.events + 4 * n).is_some_and(|v| v == game.yes || v == game.yes - 1);
    (titled && game.puzzles.iter().all(known)).then_some(game)
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let game = game(d).ok_or(problem!(OtherFile, "not a Nancy Drew save"))?;
    let mut b = Builder::new(d);
    b.info(&["Game", "Title"], game.title);
    if let Some(time) = game.time {
        b.info(&["Game", "Play time (seconds)"], size_at(d, time).unwrap_or(0) / 1000);
    }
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
        if let Some(time) = game.time {
            d[time..time + 4].copy_from_slice(&3_536_000u32.to_le_bytes());
        }
        for (i, (event, _)) in game.puzzles.iter().enumerate() {
            d[game.events + 4 * event] = game.yes as u8 - (i % 2) as u8;
        }
        d
    }

    #[test]
    fn puzzles_change_in_place() {
        for (n, game) in GAMES.iter().enumerate() {
            let (solved, open) = (game.puzzles[0].1, game.puzzles[1].1);
            let d = sample(n);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Game"].get("Play time (seconds)").cloned(), game.time.map(|_| 3536.into()));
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
