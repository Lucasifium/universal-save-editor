//! The Grinch 2: Saving Christmas (`SaveData`), once its LZMA stream is unpacked.
//!
//! Two counts, the name of the text and the text itself, each with its length before it, then zeros
//! up to a whole number of pages. The text holds names and values in quotes and curly brackets. The
//! numbers the screen changes are laid out one after the other for `fields`, and put back into the
//! text when it is saved.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "The Grinch 2 save";

const HEAD: &[u8] = b"\x01\0\0\0\x01\0\0\0\x07Session";
const PAGE: usize = 4096;
/// Each level has five stars, a bit each.
const STARS: u32 = 5;
/// More names above a value than any save has.
const DEEPEST: usize = 16;

/// A length the way .NET writes it: seven bits a byte, the lowest first.
fn length(d: &[u8], at: &mut usize) -> Option<usize> {
    let mut n = 0;
    for shift in [0, 7, 14, 21] {
        let b = *d.get(*at)?;
        *at += 1;
        n |= usize::from(b & 0x7F) << shift;
        if b < 0x80 {
            return Some(n);
        }
    }
    None
}

fn put_length(out: &mut Vec<u8>, mut n: usize) {
    while n > 0x7F {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn text(d: &[u8]) -> Option<&str> {
    let mut at = HEAD.len();
    if !d.starts_with(HEAD) {
        return None;
    }
    let n = length(d, &mut at)?;
    let (text, rest) = d.get(at..)?.split_at_checked(n)?;
    let text = std::str::from_utf8(text).ok()?;
    (text.starts_with("Session") && rest.iter().all(|b| *b == 0)).then_some(text)
}

/// Every value that stands alone in its brackets: the names above it and where it is.
fn values(text: &str) -> Vec<(Vec<&str>, Range<usize>)> {
    let (mut out, mut names, mut word) = (vec![], vec![], None);
    let mut alone = false;
    let mut from = 0;
    while let Some(i) = text[from..].find(['"', '{', '}']).map(|i| from + i) {
        from = i + 1;
        match text.as_bytes()[i] {
            b'{' if names.len() == DEEPEST => return vec![],
            b'{' => {
                names.push(word.take().map_or("", |r: Range<usize>| &text[r]));
                alone = true;
                continue;
            }
            b'}' => {
                if let Some(r) = word.take().filter(|_| alone) {
                    out.push((names.clone(), r));
                }
                names.pop();
            }
            _ => {
                let Some(end) = text[from..].find('"').map(|n| from + n) else { break };
                // A second word before the bracket closes makes it a list.
                alone &= word.is_none();
                word = Some(from..end);
                from = end + 1;
                continue;
            }
        }
        alone = false;
    }
    out
}

/// What a number is, and the slot and level it belongs to.
#[derive(PartialEq, Debug)]
enum What {
    Collected,
    Given,
    Stars(u32),
}

fn numbers(text: &str) -> Vec<(&str, What, Range<usize>, u32)> {
    let known = |(names, at): (Vec<_>, Range<usize>)| {
        let n = text[at.clone()].parse().ok()?;
        let (slot, what) = match names[..] {
            [_, "Games", slot, "TotalCoinsCollected"] => (slot, What::Collected),
            [_, "Games", slot, "TotalCoinsGivenToCindy"] => (slot, What::Given),
            [_, "Games", slot, "Levels", level, "Star"] if n < 1 << STARS => (slot, What::Stars(level.parse().ok()?)),
            _ => return None,
        };
        Some((slot, what, at, n))
    };
    values(text).into_iter().filter_map(known).collect()
}

fn put(file: &[u8], edited: &[u8]) -> Vec<u8> {
    let Some(old) = text(file) else { return vec![] };
    let mut new = old.to_string();
    for ((_, _, at, n), e) in numbers(old).into_iter().zip(edited.chunks_exact(4)).rev() {
        let e = u32::from_le_bytes([e[0], e[1], e[2], e[3]]);
        if e != n {
            new.replace_range(at, &e.to_string());
        }
    }
    let mut out = HEAD.to_vec();
    put_length(&mut out, new.len());
    out.extend(new.bytes());
    let size = if out.len() <= file.len() { file.len() } else { out.len().next_multiple_of(PAGE) };
    out.resize(size, 0);
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && text(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "not a save of The Grinch 2";
    let numbers = numbers(text(d).ok_or(bad)?);
    let laid_out: Vec<u8> = numbers.iter().flat_map(|n| n.3.to_le_bytes()).collect();
    let mut b = Builder::new(&laid_out);
    b.inside(d, put);
    for (i, (slot, what, _, n)) in numbers.iter().enumerate() {
        // Slots that were never played have no levels.
        if !numbers.iter().any(|(s, w, ..)| s == slot && matches!(w, What::Stars(_))) {
            continue;
        }
        let slot = slot.replace("Slot", "Slot ");
        match what {
            What::Collected => b.info(&["Slots", &slot, "Coins collected"], *n),
            What::Given => {
                let most = numbers.iter().find(|(s, w, ..)| *s == numbers[i].0 && *w == What::Collected).map_or(0, |c| c.3);
                b.ranged(&["Slots", &slot, "Coins given to Cindy"], 4 * i, Kind::U32, 0, most.into());
            }
            What::Stars(level) => {
                for star in 0..STARS {
                    b.tick(&["Levels", &format!("{slot}, level {level}"), &format!("Star {}", star + 1)], 4 * i, Kind::U32, star);
                }
            }
        }
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

/// The Grinch: Christmas Adventures keeps the same box, with the text named "Session.txt" and
/// written without quotes: `Name { value value }`.
pub mod christmas_adventures {
    use super::{length, put_length, PAGE};
    use crate::fmt::fields::{Builder, Checksum};
    use crate::tree::TreeDoc;
    use std::ops::Range;
    use std::sync::Arc;

    pub const KIND: &str = "The Grinch: Christmas Adventures save";
    const HEAD: &[u8] = b"\x01\0\0\0\x01\0\0\0\x0bSession.txt";
    const BAD: &str = "not a save of The Grinch: Christmas Adventures";
    /// The puzzles in the order a finished save lists them, each named for what it gives.
    const PUZZLES: [&str; 12] = ["DoubleJump", "CandyLasso", "Snowboard", "Heart1", "Boots", "Hat", "Jetpack", "Jacket", "SnowBalls", "Heart2", "Sled", "Mirror"];
    const DEEPEST: usize = 16;

    pub(super) fn text(d: &[u8]) -> Option<&str> {
        let mut at = HEAD.len();
        if !d.starts_with(HEAD) {
            return None;
        }
        let n = length(d, &mut at)?;
        let (text, rest) = d.get(at..)?.split_at_checked(n)?;
        let text = std::str::from_utf8(text).ok()?;
        (text.starts_with("Session") && rest.iter().all(|b| *b == 0)).then_some(text)
    }

    /// One pair of brackets: the names above it, what is between them and the words directly inside.
    struct Node<'a> {
        names: Vec<&'a str>,
        inner: Range<usize>,
        words: Vec<Range<usize>>,
    }

    fn nodes(text: &str) -> Option<Vec<Node<'_>>> {
        let (mut done, mut open): (Vec<Node>, Vec<Node>) = (vec![], vec![]);
        let mut names: Vec<&str> = vec![];
        let mut word: Option<Range<usize>> = None;
        let b = text.as_bytes();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'{' => {
                    if open.len() == DEEPEST {
                        return None;
                    }
                    let name = match word.take() {
                        Some(r) => {
                            // The name was taken as a word of the brackets around it.
                            if let Some(up) = open.last_mut() {
                                up.words.pop();
                            }
                            &text[r]
                        }
                        None => "",
                    };
                    names.push(name);
                    open.push(Node { names: names.clone(), inner: i + 1..i + 1, words: vec![] });
                    i += 1;
                }
                b'}' => {
                    let mut n = open.pop()?;
                    names.pop();
                    n.inner.end = i;
                    done.push(n);
                    word = None;
                    i += 1;
                }
                c if c.is_ascii_whitespace() => i += 1,
                _ => {
                    let end = b[i..].iter().position(|c| c.is_ascii_whitespace() || *c == b'{' || *c == b'}').map_or(b.len(), |n| i + n);
                    word = Some(i..end);
                    if let Some(up) = open.last_mut() {
                        up.words.push(i..end);
                    }
                    i = end;
                }
            }
        }
        open.is_empty().then_some(done)
    }

    /// One game of the save (the main one and the mirrored one): how far it has got and the
    /// puzzles solved.
    struct Game<'a> {
        name: &'a str,
        reached: Option<&'a str>,
        current: Option<&'a str>,
        puzzles: Range<usize>,
        done: Vec<&'a str>,
    }

    fn games(text: &str) -> Option<Vec<Game<'_>>> {
        let nodes = nodes(text)?;
        let names: Vec<&str> = nodes.iter().filter_map(|n| match n.names[..] {
            ["Session", "Games", game] => Some(game),
            _ => None,
        }).collect();
        if names.len() > 16 {
            return None;
        }
        let mut out = vec![];
        for game in names {
            let find = |name: &str| nodes.iter().find(|n| n.names[..] == ["Session", "Games", game, name]);
            let one = |name: &str| find(name).and_then(|n| match &n.words[..] {
                [w] => Some(&text[w.clone()]),
                _ => None,
            });
            let puzzles = find("DonePuzzles").filter(|p| !nodes.iter().any(|n| n.names.len() > 4 && n.names[..4] == p.names[..]))?;
            out.push(Game { name: game, reached: one("LevelProgression"), current: one("LevelCurrent"), puzzles: puzzles.inner.clone(), done: puzzles.words.iter().map(|r| &text[r.clone()]).collect() });
        }
        // Two games of one name couldn't be told apart.
        let unique = out.iter().enumerate().all(|(i, g)| out[..i].iter().all(|h| title(h.name) != title(g.name)));
        (!out.is_empty() && unique).then_some(out)
    }

    /// "DoubleJump" as "Double Jump", "Heart1" as "Heart 1".
    fn spaced(id: &str) -> String {
        let mut out = String::new();
        for (i, c) in id.chars().enumerate() {
            if i > 0 && (c.is_ascii_uppercase() || (c.is_ascii_digit() && !out.ends_with(|p: char| p.is_ascii_digit()))) {
                out.push(' ');
            }
            out.push(c);
        }
        out
    }

    /// "default" as "Default".
    fn title(name: &str) -> String {
        let mut c = name.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    }

    pub fn looks(d: &[u8]) -> bool {
        text(d).and_then(games).is_some()
    }

    fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
        let old = text(d).ok_or(BAD)?;
        let games = games(old).ok_or(BAD)?;
        let mut done: Vec<Vec<&str>> = games.iter().map(|g| g.done.clone()).collect();
        let mut touched = vec![false; games.len()];
        for (tag, now) in changes {
            let (game, id) = tag.strip_prefix("puzzle:").and_then(|t| t.rsplit_once(':')).ok_or(BAD)?;
            let g = games.iter().position(|g| g.name == game).ok_or(BAD)?;
            let id = PUZZLES.iter().find(|p| **p == id).ok_or(BAD)?;
            touched[g] = true;
            done[g].retain(|d| d != id);
            if now == "true" {
                done[g].push(id);
            }
        }
        let mut new = old.to_string();
        // From the end, so the earlier ranges still hold.
        for ((g, done), _) in games.iter().zip(done.iter_mut()).zip(&touched).rev().filter(|(_, t)| **t) {
            done.sort_by_key(|d| PUZZLES.iter().position(|p| p == d));
            if *done != g.done {
                new.replace_range(g.puzzles.clone(), &if done.is_empty() { " ".into() } else { format!(" {} ", done.join(" ")) });
            }
        }
        let mut out = HEAD.to_vec();
        put_length(&mut out, new.len());
        out.extend(new.bytes());
        let size = if out.len() <= d.len() { d.len() } else { out.len().next_multiple_of(PAGE) };
        out.resize(size, 0);
        *d = out;
        Ok(())
    }

    pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
        let games = text(d).and_then(games).ok_or(BAD)?;
        let mut b = Builder::new(d);
        for g in &games {
            let name = title(g.name);
            if let Some(v) = g.reached {
                b.info(&["Progress", &name, "Level progression"], v);
            }
            if let Some(v) = g.current {
                b.info(&["Progress", &name, "Current level"], v);
            }
            // A list with a name not known here stays as it is.
            let known = g.done.iter().all(|d| PUZZLES.contains(d));
            for id in PUZZLES {
                let now = g.done.contains(&id);
                if known {
                    b.choose_at(&["Puzzles solved", &name, &spaced(id)], now, format!("puzzle:{}:{id}", g.name));
                } else {
                    b.info(&["Puzzles solved", &name, &spaced(id)], now);
                }
            }
        }
        Ok(b.finish_with(KIND, Checksum::None, Some(post)))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn game(name: &str, done: &str) -> String {
            format!("\t\t{name}\r\n\t\t{{\r\n\t\t\tLevelProgression {{ 3 }}\r\n\t\t\tLevelCurrent {{ 2 }}\r\n\t\t\tIsMirroMode {{ False }}\r\n\t\t\tDonePuzzles {{ {done} }}\r\n\t\t\tLevels\r\n\t\t\t{{\r\n\t\t\t\t0 {{ }}\r\n\t\t\t\t1\r\n\t\t\t\t{{\r\n\t\t\t\t\tPresent {{ 1101 }}\r\n\t\t\t\t\tPuzzle {{ 1 2 4 3 }}\r\n\t\t\t\t}}\r\n\t\t\t}}\r\n\t\t}}\r\n")
        }

        fn sample(done: &str) -> Vec<u8> {
            let games = [game("default", done), game("mirror", "Hat Boots")].concat();
            let text = format!("Session\r\n{{\r\n\tVersion {{ 2 }}\r\n\tGames\r\n\t{{\r\n{games}\t}}\r\n}}\r\n");
            let mut d = HEAD.to_vec();
            put_length(&mut d, text.len());
            d.extend(text.bytes());
            d.resize(PAGE, 0);
            d
        }

        #[test]
        fn puzzles_change_in_each_game() {
            let d = sample("DoubleJump Snowboard");
            assert!(looks(&d) && !super::super::looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Progress"]["Default"]["Level progression"], "3");
            assert_eq!(doc.view["Puzzles solved"]["Default"]["Heart 1"], false);
            assert_eq!(doc.view["Puzzles solved"]["Default"]["Snowboard"], true);
            assert_eq!(doc.view["Puzzles solved"]["Mirror"]["Hat"], true);
            doc.set("/Puzzles solved/Default/Candy Lasso", true.into()).unwrap();
            doc.set("/Puzzles solved/Default/Double Jump", false.into()).unwrap();
            doc.set("/Puzzles solved/Mirror/Sled", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), PAGE);
            let t = text(&out).unwrap();
            assert!(t.contains("DonePuzzles { CandyLasso Snowboard }") && t.contains("DonePuzzles { Boots Hat Sled }") && t.contains("Present { 1101 }"));
            let mut other = parse(&d).unwrap();
            other.set("/Puzzles solved/Default/Hat", true.into()).unwrap();
            assert!(text(&other.to_bytes().unwrap()).unwrap().contains("DonePuzzles { Hat Boots }"));
            let mut back = parse(&out).unwrap();
            back.set("/Puzzles solved/Default/Candy Lasso", false.into()).unwrap();
            back.set("/Puzzles solved/Default/Snowboard", false.into()).unwrap();
            assert!(text(&back.to_bytes().unwrap()).unwrap().contains("DonePuzzles { }"));
        }

        #[test]
        fn a_cut_or_broken_save_never_panics() {
            let d = sample("Hat");
            for n in (0..d.len()).step_by(3) {
                let _ = parse(&d[..n]);
                let mut x = d.clone();
                x[n] ^= 0x7B;
                let _ = parse(&x);
            }
        }

        #[test]
        fn runs_of_edits_hold() {
            crate::edit_fuzz::edits_hold("SaveData", &sample("Boots Jacket"), 30);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(name: &str, given: u32, levels: &str) -> String {
        format!("\t\t\"{name}\" {{\r\n\"TotalCoinsCollected\" {{ \"1000\" }}\r\n\"TotalCoinsGivenToCindy\" {{ \"{given}\" }}\r\n\"UsedPowerUps\" {{ \"Jetpack\" \"RocketSkates\" }}\r\n\"Levels\" {{ {levels} }}\r\n}}\r\n")
    }

    fn sample() -> Vec<u8> {
        let level = |id: u32, stars: u32| format!("\"{id}\" {{ \"Coin\" {{ \"18446744073709551615\" \"255\" }} \"Star\" {{ \"{stars}\" }} }}\r\n");
        let slots = [slot("Slot0", 0, ""), slot("Slot1", 95, &[level(0, 31), level(1, 9)].concat())].concat();
        let text = format!("Session\r\n{{\r\n\t\"Version\" {{ \"2\" }}\r\n\t\"Games\" {{\r\n{slots}\t}}\r\n}}\r\n");
        let mut d = HEAD.to_vec();
        put_length(&mut d, text.len());
        d.extend(text.bytes());
        d.resize(PAGE, 0);
        d
    }

    #[test]
    fn numbers_change_inside_the_text() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Slots"].as_object().unwrap().len(), 1);
        assert_eq!(doc.view["Slots"]["Slot 1"]["Coins given to Cindy"], 95);
        assert_eq!((&doc.view["Levels"]["Slot 1, level 1"]["Star 1"], &doc.view["Levels"]["Slot 1, level 1"]["Star 2"]), (&true.into(), &false.into()));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Slots/Slot 1/Coins given to Cindy", 1000.into()).unwrap();
        doc.set("/Levels/Slot 1, level 1/Star 2", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let new = text(&d).unwrap().replace("\"95\"", "\"1000\"").replace("\"9\"", "\"11\"");
        assert_eq!(text(&out).unwrap(), new);
    }

    #[test]
    fn a_longer_text_gets_another_page() {
        let mut d = sample();
        d.truncate(HEAD.len() + 2 + text(&d).unwrap().len());
        let mut doc = parse(&d).unwrap();
        doc.set("/Slots/Slot 1/Coins given to Cindy", 1000.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap().len(), PAGE);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for n in (0..d.len()).step_by(3) {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0x22;
            let _ = parse(&x);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SaveData", &sample(), 30);
    }
}
