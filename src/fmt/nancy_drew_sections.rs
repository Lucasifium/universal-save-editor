//! The later Nancy Drew games, from The Haunting of Castle Malloy to Sea of Darkness, with the
//! remastered Secrets Can Kill (`<name>.HiHauSave` and the like). After a header with a picture
//! comes a list of parts: the name in 64 bytes, a u32 length, then the contents. There is no
//! checksum. The parts used here:
//! - ENGINEFLAGS: a count, then the names of everything that has happened, in order. What has not
//!   happened is not in the list.
//! - FLAGS (from Tomb of the Lost Queen on): a count, then every name with a byte, 0 or 1.
//! - VARTABLE or VARS: a count, then names, each with an f64.
//! - TASKMANAGER: a Lua table with the player's checklist.

use super::bytes::{put32, size_at, u32_at};
use super::fields::{unique, Builder, Checksum, Choices, Kind};
use super::nancy_drew::KIND;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

/// Length of a part's name in the file.
const NAME: usize = 64;

enum Mark {
    /// The title in the header.
    Title(&'static str),
    /// A name that only this game's FLAGS hold.
    Flag(&'static str),
}
use Mark::{Flag, Title};

struct Game {
    title: &'static str,
    mark: Mark,
    /// The names of the money in the save and of the most that can be held.
    money: Option<(&'static str, &'static str)>,
    /// The puzzles: names in the save without `SOLVED_` and `_FL`.
    solved: &'static str,
}

const GAMES: [Game; 15] = [
    Game {
        title: "Secrets Can Kill Remastered",
        mark: Title("Secrets Can Kill REMASTERED"),
        money: Some(("TOTAL_QUARTERS_VT", "MAX_QUARTER_COUNT_VT")),
        solved: "BOILER_LEVERS BOILER_LOCKED BRAILLE_LOCK JAKES_BOX KIT_GAS LIBRARY LOCKER LOUNGE PASSWORD SAFE SLIDER SODA",
    },
    Game {
        title: "The Haunting of Castle Malloy",
        mark: Title("The Haunting of Castle Malloy"),
        money: None,
        solved: "8CIRCLE_CROSS BAG1 BAG2 BAG3 BODRAN_BEAT BOG_CROSS BOOK_FIND BOUQUET_PICK CELTIC_CROSSES CLAW_ARM \
            CREATE_LADDER DARTS DENSITY_BLOCKS DOLL_MATCH DRAGON_POSTS GEAR_SPIN JETPACK_SEQUENCE MAKE_DOLL MIX_DRINKS \
            NINE_SQUARE NOSE OGHAM_C OGHAM_D OGHAM_E OGHAM_EGG OGHAM_STONES OPEN_DESK PAGODA PRINTING_PRESS PROGRAMS \
            REPEL_BUGS SHEEP_HERDING SHEEP_SHEARING SPOT STONE_WALL WINDOW_TAP WIRE_CONNECT",
    },
    Game {
        title: "Ransom of the Seven Ships",
        mark: Title("Ransom of the Seven Ships"),
        money: None,
        solved: "ALLEYWAY ASTRO_DECODE ASTRO_SIGHTINGS BAIT_OCTOPUS BATTERY_FILL BAT_PAGE BEACH_DETECTION BEACON \
            BURIED_TREASURE CAVE_DIVE_EXIT CAVE_DIVE CAVE_RESET CAVE_SLIDER CLIMBING CLRSQR_PARROT CRYPTO ECHOLOCATION GPS \
            HOURGLASSES JELLYFISH LIGHT_PANEL MAKE_DETECTOR METAL_DETECTION MIRROR_LIGHTS MIRROR_LIGHT MONKEY_BRIBE \
            MOSAIC_TILES OCTODIALS OCTODIALS_ORDER OCTOPUS_BOX OPENED_SHED OPEN_SHED OWL_SILHOUETTE PERCH_TRADE \
            PULLEY_LINE SAIL_BIN SUNDIALS SYMBOL_PRESS WELL_LOCK",
    },
    Game {
        title: "Warnings at Waverly Academy",
        mark: Title("Warnings at Waverly Academy"),
        money: None,
        solved: "AIR_HOCKEY HOMEWORK PASSWORD UPLOAD_FACE_PICS",
    },
    Game {
        title: "Trail of the Twister",
        mark: Title("Trail of the Twister"),
        money: Some(("Penny_Count", "Max_Penny_Count")),
        solved: "ANTENNA AVOID_STORM BUY_SUPPLIES CABLES CAMERA_RECONFIG CANDY_DISPLAY CIRCUITRY CLEAR_DEBRIS CLOUD_HUNT \
            DISASTER_KIT DISPLAY DOG_VACUUM DOPPLER ENGINE_REPAIR FILINGTABS FILING FUJITA_SCALE ILLUSTRATION LAND_RUSH \
            MAGNETS MOUSE_TRAP1 MOUSE_TRAP2 MOUSE_TRAP3 MOUSE_TRAP_FINAL REPAIR_ANTENNA REPAIR_PHONE RESCUE SENSORS \
            SIREN_PLACEMENT SPRINKLERS TWISTER_QUIZ WEATHER_SYMBOLS WIND_SPEED",
    },
    Game {
        title: "Shadow at the Water's Edge",
        mark: Title("Shadow at the Water's Edge"),
        money: None,
        solved: "BACKING BENTO CALLIGRAPHY DOLLS EVP HIDATO2 HIDATO3 HIDATO4 HIDATO5 HIDATO6 HIDATO7 HIDATO_FINAL HIDATO \
            KEYBOARD LATTICE MASTER_SUDOKU NONOGRAMS2 NONOGRAMS3 NONOGRAMS4 NONOGRAMS5 NONOGRAMS6 NONOGRAMS7 \
            NONOGRAMS_FINAL NONOGRAMS OMINOES ORIGAMI PASSWORD PATTERNS PUZZLE_BOX SNAPSHOT STONES STRINGS SUDOKU2 SUDOKU3 \
            SUDOKU4 SUDOKU5 SUDOKU6 SUDOKU7 SUDOKU_FINAL SUDOKU SUKI SYMMETRY TANGRAMS TEA",
    },
    Game {
        title: "The Captive Curse",
        mark: Title("The Captive Curse"),
        money: Some(("PENNY_COUNT_VT", "PENNY_MAX_COUNT_VT")),
        solved: "BELLS CLOCK COMBO CONTROLS CROSSBAR DROP_QUOTE GLASS_SQUARES KEYPAD LOCKED_DRAWER LOCKED_DRAWER_STU \
            LOCKED_PANEL MASTER_LOCK MATCH PICTOWALL REARRANGE SEQUENCE SLIDERS SWITCHBOARD THREES WINCH",
    },
    Game {
        title: "Alibi in Ashes",
        mark: Title("Alibi in Ashes"),
        money: None,
        solved: "BACK_DOOR CABINET CHROMATOGRAPHY CRAWL DROP_QUOTE DUST EQUALIZER FINGERPRINTS JAMMER LIGHTS LOCKER LOCKPICK \
            NUMBERS PANEL PARTIAL_FINGERPRINTS PASSWORD PINS PLAYER POLICE_BOARD QUESTIONING STACKING SUPPLY_CLOSET TICKET \
            TRUNK TUNNEL_DOORS WIRE WITNESS_TAPE",
    },
    Game {
        title: "Tomb of the Lost Queen",
        mark: Flag("AB_SAID_ANKHTIFI_FL"),
        money: None,
        solved: "BIRDS CLEAN CLEARING COLUMNS DECODE_CAT_GLYPHS DECODE_COLUMNS DECODE_CURSE DECODE_GLYPH DECODE_GODS_GLYPHS \
            DECODE_KIDS_GLYPHS DECODE_MURAL_GLYPHS DECODE_PAPYRUS DECODE_SCROLL DIALS DIG DISARM GODS_LOCK HIEROGLYPHS \
            HORUS JIGSAW KIDS_LOCK LETTERS LEVERS LOCKER_AB MIRRORS_CAT MIRRORS NAME REBUILD REPLACE SCALES SCARABS \
            SORTING SYMBOLS TRACKS TRANSLATE_CURSE TRANSLATE_NAME TRANSLATE_TEM_GLYPHS TRIVIATAMER UNSCRAMBLE WALLS",
    },
    Game {
        title: "The Deadly Device",
        mark: Flag("SOLVED_KEYBOARD_COMPUTER_MQ_FL"),
        money: None,
        solved: "BIN BRAKE CAT CHARTS CIRCUIT CONTROLS CONTROLS_STU DESIGN DUCTS ESCAPE FLIP FREQUENCY HANGARS JIGSAW \
            KEYBOARD_COMPUTER_MQ KEYBOARD_SEC KEYBOARD_STU KEYPAD LASER MELT NOTES NUMBERS POWER PROGRAM SCANNER SHAPES \
            SIMON SONGS SPINES STACK SWITCHES_1 SWITCHES_2 VIDEO_STU WHEEL",
    },
    Game {
        title: "Ghost of Thornton Hall",
        mark: Flag("HAL_BESSCALLFADE_FL"),
        money: None,
        solved: "",
    },
    Game {
        title: "The Silent Spy",
        mark: Flag("SAL_ROUNDFINISHED_FL"),
        money: Some(("UI_MONEY_COUNT_VT", "UI_MONEY_MAX_COUNT_VT")),
        solved: "",
    },
    Game {
        title: "The Shattered Medallion",
        mark: Flag("CAV_TRIED_COMPASSINTRO_FL"),
        money: None,
        solved: "",
    },
    Game {
        title: "Labyrinth of Lies",
        mark: Flag("STY_SAWCHARON_FL"),
        money: None,
        solved: "",
    },
    Game {
        title: "Sea of Darkness",
        mark: Flag("TUT_FROMBADGES_FL"),
        money: Some(("UI_MONEY_COUNT_VT", "UI_MONEY_MAX_COUNT_VT")),
        solved: "",
    },
];

/// What the phone can do in the games that keep it as flags.
const PHONE: [(&str, &str); 8] = [
    ("CAMERA", "Camera"),
    ("GALLERY", "Gallery"),
    ("GAMES", "Games"),
    ("HINTS", "Hints"),
    ("JOURNAL", "Journal"),
    ("MESSAGES", "Messages"),
    ("TALK", "Calls"),
    ("WALLPAPER", "Wallpaper"),
];

/// The parts of a save, up to its exact end.
struct Parts<'a> {
    d: &'a [u8],
    parts: Vec<(&'a [u8], Range<usize>)>,
}

impl<'a> Parts<'a> {
    fn read(d: &'a [u8]) -> Option<Self> {
        let mut at = if d.starts_with(b"RGMH") {
            // The parts stand in alphabetical order; those before the flags are not needed.
            let mut name = [0; NAME];
            name[..11].copy_from_slice(b"ENGINEFLAGS");
            memchr::memmem::find(d, &name)?
        } else {
            // The picture: 25 bytes about it, its length and a JPEG. Then how many parts there are.
            if d.get(33..35)? != [0xFF, 0xD8] || size_at(d, 29)?.checked_add(29) != size_at(d, 0) {
                return None;
            }
            size_at(d, 0)?.checked_add(8)?
        };
        let mut parts = vec![];
        while at < d.len() {
            let name = d.get(at..at + NAME)?;
            let name = &name[..name.iter().position(|b| *b == 0)?];
            let start = at + NAME + 4;
            let end = start.checked_add(size_at(d, at + NAME)?)?;
            if name.is_empty() || end > d.len() {
                return None;
            }
            parts.push((name, start..end));
            at = end;
        }
        Some(Self { d, parts })
    }

    fn find(&self, name: &str) -> Option<Range<usize>> {
        self.parts.iter().find(|(n, _)| *n == name.as_bytes()).map(|(_, r)| r.clone())
    }

    /// The names in a part and where the `tail` bytes after each of them start.
    fn names(&self, part: &Range<usize>, tail: usize) -> Option<Vec<(&'a str, usize)>> {
        let mut at = part.start + 4;
        let mut out = vec![];
        for _ in 0..u32_at(self.d, part.start)? {
            let end = (at + 4).checked_add(size_at(self.d, at)?)?;
            if end + tail > part.end {
                return None;
            }
            out.push((std::str::from_utf8(self.d.get(at + 4..end)?).ok()?, end));
            at = end + tail;
        }
        (at == part.end).then_some(out)
    }
}

fn game(d: &[u8], flags: &[(&str, usize)]) -> Option<&'static Game> {
    GAMES.iter().find(|g| match g.mark {
        Title(t) => d.starts_with(b"RGMH") && t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).eq(d[0x28..].iter().copied().take(2 * t.len() + 2)),
        Flag(f) => !d.starts_with(b"RGMH") && flags.iter().any(|(n, _)| *n == f),
    })
}

/// How a puzzle's name reads: `MOUSE_TRAP1` is "Mouse trap 1".
fn label(name: &str) -> String {
    match name {
        "CLRSQR_PARROT" => return "Parrot squares".into(),
        "8CIRCLE_CROSS" => return "Eight circle cross".into(),
        "PICTOWALL" => return "Picto wall".into(),
        "BODRAN_BEAT" => return "Bodhrán beat".into(),
        "FILINGTABS" => return "Filing tabs".into(),
        "TRIVIATAMER" => return "Trivia Tamer".into(),
        "JAKES_BOX" => return "Jake's box".into(),
        _ => {}
    }
    let mut out = String::new();
    for word in name.split('_') {
        if !out.is_empty() {
            out.push(' ');
        }
        if matches!(word, "GPS" | "EVP" | "STU" | "MQ" | "AB" | "SEC" | "TEM" | "C" | "D" | "E") {
            out.push_str(word);
            continue;
        }
        let digits = word.find(|c: char| c.is_ascii_digit()).filter(|n| *n > 0).unwrap_or(word.len());
        out.push_str(&if out.is_empty() { word[..1].to_string() + &word[1..digits].to_lowercase() } else { word[..digits].to_lowercase() });
        if digits < word.len() {
            if digits > 0 {
                out.push(' ');
            }
            out.push_str(&word[digits..]);
        }
    }
    out
}

/// The tasks in the checklist: each one's name and where the byte for "done" is.
fn tasks(d: &[u8], part: Range<usize>) -> Option<Vec<(&str, usize)>> {
    /// Text: a 4, its length, then the letters.
    fn text(d: &[u8], at: &mut usize) -> Option<Range<usize>> {
        let start = *at + 8;
        let end = start.checked_add(size_at(d, *at + 4)?)?;
        (u32_at(d, *at) == Some(4) && end <= d.len()).then(|| *at = end)?;
        Some(start..end)
    }
    let d = &d[..part.end];
    // 32 bytes that never change, then a table (5) of numbered (3) tables.
    let mut at = part.start + 32;
    (u32_at(d, at)? == 5).then_some(())?;
    at += 4;
    let mut out = vec![];
    while u32_at(d, at)? != u32::MAX {
        (u32_at(d, at)? == 3 && u32_at(d, at + 12)? == 5).then_some(())?;
        at += 16;
        let (mut id, mut done) = (None, None);
        while u32_at(d, at)? != u32::MAX {
            let key = text(d, &mut at)?;
            match (&d[key], u32_at(d, at)?) {
                (b"id", _) => id = Some(std::str::from_utf8(&d[text(d, &mut at)?]).ok()?),
                (b"complete", 1) if *d.get(at + 4)? < 2 => {
                    done = Some(at + 4);
                    at += 5;
                }
                _ => return None,
            }
        }
        at += 4;
        out.push((id?, done?));
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    parse(d).is_ok()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| problem!(OtherFile, "not a Nancy Drew save").into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let parts = Parts::read(d)?;
    // Older games list only what has happened, newer ones everything.
    let (listed, flags) = match parts.find("ENGINEFLAGS") {
        Some(p) => (true, parts.names(&p, 0)?),
        None => (false, parts.names(&parts.find("FLAGS")?, 1)?),
    };
    let game = game(d, &flags)?;
    let mut b = Builder::new(d);
    b.info(&["Game", "Title"], game.title);
    let both = Choices::new(&[("Yes".to_string(), 1), ("No".to_string(), 0)]);
    let vars = parts.names(&parts.find(if listed { "VARTABLE" } else { "VARS" })?, 8)?;
    if let Some((now, most)) = game.money {
        let var = |name: &str| vars.iter().find(|(n, _)| *n == name).map(|(_, at)| *at);
        if let (Some(now), Some(most)) = (var(now), var(most)) {
            let most = f64::from_le_bytes(d[most..most + 8].try_into().ok()?);
            if (1.0..1e9).contains(&most) {
                b.ranged(&["Money", "Money"], now, Kind::F64Int, 0, most as i64);
            }
        }
    }
    let end = if matches!(game.mark, Title("The Haunting of Castle Malloy")) { "" } else { "_FL" };
    for puzzle in game.solved.split_whitespace() {
        let flag = format!("SOLVED_{puzzle}{end}");
        let found = flags.iter().find(|(n, _)| *n == flag);
        let path = ["Puzzles", &label(puzzle), "Solved"];
        if listed {
            let names = vec!["Yes".to_string(), "No".to_string()];
            b.option_at(&path, names, usize::from(found.is_none()), flag);
        } else if let Some((_, at)) = found {
            b.pick_from(&path, *at, Kind::U8, &both);
        }
    }
    for (flag, shown) in PHONE {
        let flag = format!("CELLPHONE_ENABLE_{flag}_FL");
        if let Some((_, at)) = flags.iter().find(|(n, _)| !listed && *n == flag) {
            b.pick_from(&["Phone", shown, "Works"], *at, Kind::U8, &both);
        }
    }
    if let Some(list) = parts.find("TASKMANAGER").and_then(|p| tasks(d, p)) {
        let mut seen = vec![];
        for (id, done) in list {
            let number = id.trim_start_matches(|c: char| !c.is_ascii_digit());
            b.pick_from(&["Tasks", &unique(&mut seen, &format!("Task {number}")), "Done"], done, Kind::U8, &both);
        }
    }
    Some(b.finish_with(KIND, Checksum::None, listed.then_some(write_flags)))
}

/// Puts names in the list of what has happened, or takes them out, and corrects its count and length.
fn write_flags(out: &mut Vec<u8>, changed: &[(Arc<str>, String)]) -> Result<(), String> {
    for (flag, now) in changed {
        let parts = Parts::read(out).ok_or(problem!(Damaged, "the save's parts do not add up"))?;
        let part = parts.find("ENGINEFLAGS").ok_or(problem!(Lost, "the save has no list of events"))?;
        let names = parts.names(&part, 0).ok_or(problem!(Damaged, "the save's list of events does not add up"))?;
        let there = names.iter().position(|(n, _)| *n == &**flag);
        let place = there.unwrap_or_else(|| names.partition_point(|(n, _)| *n < &**flag));
        let found = there.is_some();
        let at = names.get(place).map_or(part.end, |(n, end)| end - n.len() - 4);
        let (count, len) = (names.len(), part.len());
        let more = flag.len() + 4;
        let (count, len) = match (now == "Yes", found) {
            (true, false) => {
                let mut new = (flag.len() as u32).to_le_bytes().to_vec();
                new.extend_from_slice(flag.as_bytes());
                out.splice(at..at, new);
                (count + 1, len + more)
            }
            (false, true) => {
                out.drain(at..at + more);
                (count - 1, len - more)
            }
            _ => continue,
        };
        put32(out, part.start - 4, len as u32);
        put32(out, part.start, count as u32);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn part(name: &str, body: &[u8]) -> Vec<u8> {
        let mut out = name.as_bytes().to_vec();
        out.resize(NAME, 0);
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }

    fn list(names: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = (names.len() as u32).to_le_bytes().to_vec();
        for (name, tail) in names {
            out.extend(text(name));
            out.extend_from_slice(tail);
        }
        out
    }

    pub fn sample(title: &str) -> Vec<u8> {
        let game = GAMES.iter().find(|g| g.title == title).unwrap();
        let (mut d, mut flags, tail) = match game.mark {
            Title(t) => {
                let mut d = b"RGMH".to_vec();
                d.resize(0x28, 0);
                d.extend(t.encode_utf16().flat_map(u16::to_le_bytes));
                d.resize(0x400, 0);
                (d, vec![], false)
            }
            Flag(f) => {
                let mut d = vec![0; 29];
                d[0] = 35;
                d.extend([6, 0, 0, 0, 0xFF, 0xD8, 0xFF, 0xE0, 0, 0]);
                (d, vec![f.to_string()], true)
            }
        };
        let end = if title.contains("Malloy") { "" } else { "_FL" };
        flags.extend(game.solved.split_whitespace().enumerate().filter(|(i, _)| tail || i % 2 == 0).map(|(_, p)| format!("SOLVED_{p}{end}")));
        if tail {
            flags.extend(PHONE.iter().map(|(p, _)| format!("CELLPHONE_ENABLE_{p}_FL")));
        }
        flags.sort();
        let flags: Vec<(&str, &[u8])> = flags.iter().enumerate().map(|(i, f)| (&**f, if !tail { &[][..] } else { &[[0], [1]][i % 2][..] })).collect();
        let (now, most) = (250f64.to_le_bytes(), 9999f64.to_le_bytes());
        let vars: Vec<(&str, &[u8])> = game.money.iter().flat_map(|(n, m)| [(*n, &now[..]), (*m, &most[..])]).collect();
        let mut tasks = vec![7; 32];
        tasks.extend(5u32.to_le_bytes());
        for (n, done) in [(1f64, 0), (2.0, 1)] {
            tasks.extend(3u32.to_le_bytes());
            tasks.extend(n.to_le_bytes());
            for piece in [&5u32.to_le_bytes()[..], &4u32.to_le_bytes(), &text("id"), &4u32.to_le_bytes(), &text(&format!("SrTask0{n}")), &4u32.to_le_bytes(), &text("complete"), &1u32.to_le_bytes(), &[done], &[0xFF; 4]] {
                tasks.extend_from_slice(piece);
            }
        }
        tasks.extend([0xFF; 4]);
        let parts = [
            part(if tail { "FLAGS" } else { "ENGINEFLAGS" }, &list(&flags)),
            part("TASKMANAGER", if tail { &tasks } else { &[] }),
            part(if tail { "VARS" } else { "VARTABLE" }, &list(&vars)),
        ];
        d.extend(3u32.to_le_bytes());
        d.extend(parts.concat());
        d
    }

    #[test]
    fn every_game_changes_and_opens_again() {
        for game in &GAMES {
            let d = sample(game.title);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d, "{}", game.title);
            assert_eq!(doc.view["Game"]["Title"], game.title);
            let mut want = vec![];
            for (table, value) in [("Puzzles", "Solved"), ("Phone", "Works"), ("Tasks", "Done")] {
                for (row, now) in doc.view.get(table).and_then(|t| t.as_object()).into_iter().flatten() {
                    want.push((format!("/{table}/{row}/{value}"), if now[value] == "Yes" { "No" } else { "Yes" }));
                }
            }
            assert!(!want.is_empty());
            for (path, value) in &want {
                doc.set(path, (*value).into()).unwrap();
            }
            if game.money.is_some() {
                doc.set("/Money/Money", 9999.into()).unwrap();
                assert!(doc.set("/Money/Money", 10_000.into()).is_err());
            }
            let out = parse(&doc.to_bytes().unwrap()).unwrap();
            for (path, value) in &want {
                assert_eq!(out.view.pointer(path).unwrap(), value, "{} {path}", game.title);
            }
            if game.money.is_some() {
                assert_eq!(out.view["Money"]["Money"], 9999);
            }
        }
    }

    /// Solving a puzzle and taking it back gives the same file.
    #[test]
    fn the_list_of_events_stays_in_order() {
        let d = sample("Alibi in Ashes");
        let mut doc = parse(&d).unwrap();
        doc.set("/Puzzles/Trunk/Solved", "Yes".into()).unwrap();
        let more = doc.to_bytes().unwrap();
        assert_ne!(more, d);
        let mut doc = parse(&more).unwrap();
        doc.set("/Puzzles/Trunk/Solved", "No".into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        for title in ["The Captive Curse", "The Silent Spy", "Tomb of the Lost Queen"] {
            crate::edit_fuzz::edits_hold("Player.HiCapSave", &sample(title), 30);
        }
    }
}
