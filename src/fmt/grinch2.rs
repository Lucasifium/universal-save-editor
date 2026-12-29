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
