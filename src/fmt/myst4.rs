//! Myst IV: Revelation, saved as `<date>.m4s`: a name, a picture, the place the player stands in
//! and then every variable of the game by name, in groups; the photo album follows. The letters
//! of the names have the two bits of each pair swapped. The last four bytes are the sum of all
//! the bytes before them.

use super::bytes::{size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Myst IV save";
const MAGIC: &[u8] = b"ubi/b0-l\x03\0\0\0";
const NAME: usize = MAGIC.len();
const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0";
const JPEG_END: &[u8] = b"\xFF\xD9";
/// How far behind the picture, or the name where there is none, the variables may begin.
const BEFORE: usize = 400;
const AGES: [&str; 5] = ["Tomahna", "Haven", "Spire", "Serenia", "Tomahna"];
const BYTE: u8 = 1;
const INT: u8 = 3;
const SMALL: u8 = 4;
const UINT: u8 = 6;
const FLOAT: u8 = 7;
const FLAG: u8 = 9;
const POINT: u8 = 11;
const TEXT: u8 = 13;
/// The variables worth a place on the screen: group, name, and where they are shown.
const KNOWN: [(&str, &str, [&str; 3]); 18] = [
    ("amulet", "is_found", ["Story", "Amulet found", "Done"]),
    ("game", "been_to_spire", ["Story", "Been to Spire", "Done"]),
    ("game", "been_to_haven", ["Story", "Been to Haven", "Done"]),
    ("game", "game_finished", ["Story", "Game finished", "Done"]),
    ("antenna_puzzle", "is_activated", ["Puzzles", "Antenna", "Solved"]),
    ("sound_puzzle", "is_solved", ["Puzzles", "Sound machine", "Solved"]),
    ("fireplace_puzzle", "puzzle_solved", ["Puzzles", "Fireplace", "Solved"]),
    ("family_tree", "puzzle_solved", ["Puzzles", "Family tree", "Solved"]),
    ("tuning_puzzle", "instrument_tuned", ["Puzzles", "Tuned instrument", "Solved"]),
    ("sirruskey_puzzle", "is_puzzle_solved", ["Puzzles", "Sirrus's key", "Solved"]),
    ("gate_puzzle", "gates_puzzle_finished", ["Puzzles", "Gates", "Solved"]),
    ("scavenger", "is_puzzle_finish", ["Puzzles", "Scavenger", "Solved"]),
    ("3guides_puzzle", "3guidesPuzzle_won", ["Puzzles", "Three guides", "Solved"]),
    ("dream_world_puzzle", "isDreamworldPuzzleFinish", ["Puzzles", "Dream world", "Solved"]),
    ("sirrus_general", "prisondoor_opened", ["Doors", "Sirrus's prison", "Open"]),
    ("tomahna_general", "dome_door_open", ["Doors", "Dome in Tomahna", "Open"]),
    ("bathysphere_puzzle", "bathydoor", ["Doors", "Bathysphere", "Open"]),
    ("workshop", "trappe_open", ["Doors", "Trapdoor in the workshop", "Open"]),
];

struct Variable {
    group: String,
    name: String,
    kind: u8,
    at: usize,
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC)
}

/// Writes the sum of the file to its end.
fn seal(d: &mut Vec<u8>) {
    if let Some((body, end)) = d.split_last_chunk_mut::<4>() {
        *end = body.iter().fold(0u32, |sum, &b| sum.wrapping_add(u32::from(b))).to_le_bytes();
    }
}

fn swap(c: u8) -> u8 {
    (c & 0x55) << 1 | (c >> 1) & 0x55
}

/// A name with its length before it, and where it ends.
fn name(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = size_at(d, at).filter(|n| (1..100).contains(n))?;
    let text: String = d.get(at + 4..at + 4 + n)?.iter().map(|&c| char::from(swap(c))).collect();
    let plain = text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    plain.then_some((text, at + 4 + n))
}

/// Reads a group's variables and the groups inside it. Returns where it ends.
fn group(d: &[u8], mut at: usize, within: &str, out: &mut Vec<Variable>) -> Option<usize> {
    let count = u32_at(d, at)?;
    at += 4;
    for _ in 0..count {
        let (name, end) = name(d, at)?;
        let kind = *d.get(end)?;
        at = end + 1;
        out.push(Variable { group: within.to_string(), name, kind, at });
        at += match kind {
            BYTE | SMALL | FLAG => 1,
            INT | UINT | FLOAT => 4,
            POINT => 12,
            TEXT => 4 + size_at(d, at).filter(|n| *n < 200)?,
            _ => return None,
        };
    }
    let count = u32_at(d, at)?;
    at += 4;
    for _ in 0..count {
        let (name, end) = name(d, at)?;
        let path = if within.is_empty() { name } else { format!("{within} {name}") };
        // A group's name is longer the deeper it is, which also ends the search in odd files.
        if path.len() > 200 {
            return None;
        }
        at = group(d, end, &path, out)?;
    }
    Some(at)
}

/// The game's variables, and where what comes behind the picture begins.
fn variables(d: &[u8]) -> Option<(Vec<Variable>, usize)> {
    let named = NAME + 4 + 2 * size_at(d, NAME).filter(|n| *n < 1000)?;
    let head = d.get(named..d.len().min(named + BEFORE))?;
    let behind = match memchr::memmem::find(head, JPEG) {
        Some(p) => named + p + memchr::memmem::find(&d[named + p..], JPEG_END)? + JPEG_END.len(),
        None => named,
    };
    (behind..behind + BEFORE).find_map(|at| {
        // Everything is in groups, so the outermost one has no variables of its own.
        (u32_at(d, at)? == 0 && (1..500).contains(&u32_at(d, at + 4)?)).then_some(())?;
        let mut out = vec![];
        group(d, at, "", &mut out)?;
        (out.len() > 10).then_some((out, behind))
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (found, behind) = variables(d).ok_or(problem!(Missing, "no list of variables"))?;
    let mut b = Builder::new(d);
    let title = 2 * size_at(d, NAME).unwrap_or(0);
    let letters: Vec<u16> = d[NAME + 4..NAME + 4 + title].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    b.info(&["Game", "Name"], String::from_utf16_lossy(&letters));
    let age = size_at(d, behind).and_then(|age| AGES.get(age.wrapping_sub(1)));
    if let (Some(age), true) = (age, behind > NAME + 4 + title) {
        b.info(&["Game", "Age"], *age);
    }
    for v in &found {
        let known = KNOWN.iter().find(|k| v.kind == FLAG && k.0 == v.group && k.1 == v.name);
        if let Some((_, _, path)) = known {
            b.field(path, v.at, Kind::B8);
        }
    }
    for v in &found {
        let path = ["Variables", &v.group, &v.name];
        let kind = match v.kind {
            _ if KNOWN.iter().any(|k| v.kind == FLAG && k.0 == v.group && k.1 == v.name) => continue,
            FLAG => Kind::B8,
            BYTE => Kind::U8,
            SMALL => Kind::I8,
            INT => Kind::I32,
            UINT => Kind::U32,
            FLOAT => Kind::F32,
            _ => continue,
        };
        b.field(&path, v.at, kind);
    }
    Ok(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32).to_le_bytes()[..], &s.bytes().map(swap).collect::<Vec<u8>>()].concat()
    }

    pub fn sample() -> Vec<u8> {
        let count = |n: usize| (n as u32).to_le_bytes();
        let mut d = [MAGIC, &count(3)[..], b"T\0w\0o\0", &count(8), &[0; 12], JPEG, &[7; 30], JPEG_END].concat();
        for n in [3u32, 5, 90, 0, 0x3E33_3333] {
            d.extend(n.to_le_bytes());
        }
        d.extend(count(0));
        d.extend(count(KNOWN.len() + 1));
        for (group, name, _) in KNOWN {
            d.extend([text(group), count(1).to_vec(), text(name), vec![FLAG, u8::from(name == "is_solved")], count(0).to_vec()].concat());
        }
        d.extend([text("rockship_puzzle"), count(7).to_vec()].concat());
        d.extend([text("n070_power"), vec![SMALL, 0xFC]].concat());
        d.extend([text("n070_lever_state"), vec![BYTE, 4]].concat());
        d.extend([text("time_in_spire"), vec![INT], count(60).to_vec()].concat());
        d.extend([text("square_pressed_X"), vec![UINT], count(2).to_vec()].concat());
        d.extend([text("last_yaw"), vec![FLOAT], 42.5f32.to_le_bytes().to_vec()].concat());
        d.extend([text("factor1"), vec![POINT], vec![0; 12]].concat());
        d.extend([text("last_node"), vec![TEXT], count(4).to_vec(), b"none".to_vec()].concat());
        d.extend([count(1).to_vec(), text("inner"), count(0).to_vec(), count(0).to_vec()].concat());
        d.extend(JPEG);
        d.extend([9; 60]);
        d.extend([0; 4]);
        seal(&mut d);
        d
    }

    #[test]
    fn variables_have_their_names() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Game"]["Name"], "Two");
        assert_eq!(doc.view["Game"]["Age"], "Spire");
        assert_eq!(doc.view["Puzzles"]["Sound machine"]["Solved"], true);
        assert_eq!(doc.view["Variables"]["rockship_puzzle"]["n070_power"], -4);
        doc.set("/Story/Amulet found/Done", true.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Story"]["Amulet found"]["Done"], true);
        // One more bit set in the file is one more in the sum at its end.
        let sum = |d: &[u8]| u32_at(d, d.len() - 4).unwrap();
        let edited = doc.to_bytes().unwrap();
        assert_eq!(edited[..edited.len() - 4].iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(sum(&edited), sum(&d) + 1);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("2023.01.25.m4s", &sample(), 30);
    }
}
