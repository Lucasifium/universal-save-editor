//! Wonderland Adventures `playerfile.wpf`: numbers and texts one after the other, a text as its
//! length and its letters. Coins, stars and score are kept twice, as they are now and as they
//! were before the adventure in progress (the game goes back to those when it is given up).

use super::bytes::{f32_at, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Wonderland Adventures save";
const ITEMS: usize = 100;
/// Everything behind the second bag has a fixed size.
const REST: usize = 18_404;

/// Where a text ends; it has to be made of plain letters.
fn past_text(d: &[u8], at: usize) -> Option<usize> {
    let end = (at + 4).checked_add(size_at(d, at)?)?;
    let text = d.get(at + 4..end)?;
    (text.len() < 256 && text.iter().all(|b| *b >= b' ')).then_some(end)
}

struct Bag {
    size: usize,
    /// The names of the things in it, with how many letters they take.
    names: Vec<(usize, usize)>,
    end: usize,
}

fn bag(d: &[u8], at: usize) -> Option<Bag> {
    let held = size_at(d, at + 4)?;
    if !(1..=7).contains(&u32_at(d, at)?) || held > 49 {
        return None;
    }
    let mut names = vec![];
    let mut p = at + 8;
    for i in 0..ITEMS {
        let name = p + 12;
        let name_end = past_text(d, name)?;
        if i < held {
            names.push((name + 4, name_end));
        }
        p = past_text(d, name_end)?;
    }
    Some(Bag { size: at, names, end: p })
}

fn bags(d: &[u8]) -> Option<(usize, Bag, Bag)> {
    let name_end = past_text(d, 0)?;
    let looks = past_text(d, name_end)?;
    // The size of the character on each axis.
    if name_end == 4 || !(0..3).all(|i| f32_at(d, looks + 20 + 4 * i).is_some_and(|s| (0.001..10.0).contains(&s))) {
        return None;
    }
    let now = bag(d, looks + 40)?;
    let before = bag(d, now.end + 32)?;
    (d.len() == before.end + REST).then_some((name_end, now, before))
}

pub fn looks(d: &[u8]) -> bool {
    bags(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (name_end, now, before) = bags(d).ok_or("not a Wonderland Adventures save")?;
    let text = |from: usize, to: usize| d[from..to].iter().map(|b| super::bethesda::cp1252(*b)).collect::<String>();
    let mut b = Builder::new(d);
    b.info(&["Player", "Name"], text(4, name_end));
    for (group, bag) in [("Player", &now), ("Before this adventure", &before)] {
        // The highest in public saves.
        for (i, (name, most)) in [("Coins", 1), ("Coins collected", 1), ("Stars", 1), ("Score", 1270)].into_iter().enumerate() {
            b.ranged(&[group, name], bag.end + 4 * i, Kind::I32, 0, most);
        }
        // The bag is a square of up to seven rows; a smaller one could lose what is in it.
        let least = (1..=7).find(|n| n * n >= bag.names.len()).unwrap_or(7);
        b.ranged(&[group, "Bag size"], bag.size, Kind::I32, least as i64, 7);
        b.info(&[group, "Bag"], bag.names.iter().map(|n| text(n.0, n.1)).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", "));
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![];
        let text = |d: &mut Vec<u8>, t: &[u8]| {
            d.extend((t.len() as u32).to_le_bytes());
            d.extend(t);
        };
        let numbers = |d: &mut Vec<u8>, n: &[u32]| d.extend(n.iter().flat_map(|n| n.to_le_bytes()));
        text(&mut d, b"Stinky");
        text(&mut d, b"Anonymous");
        let size = 0.041f32.to_bits();
        numbers(&mut d, &[4, 9, 1, 102, 2, size, size, size, 4, 0]);
        for coins in [12, 7] {
            numbers(&mut d, &[3, 1]);
            for i in 0..ITEMS {
                numbers(&mut d, &[3021, 1, 41]);
                text(&mut d, if i == 0 { b"Shard" } else { b"" });
                text(&mut d, if i == 0 { b"Use" } else { b"Empty" });
            }
            numbers(&mut d, &[coins, 20, 3, 1270]);
            if coins == 12 {
                numbers(&mut d, &[0; 4]);
            }
        }
        d.resize(d.len() + REST - 16, 0);
        d
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Player"]["Bag"], &doc.view["Player"]["Coins"], &doc.view["Before this adventure"]["Coins"]), (&json!("Shard"), &json!(12), &json!(7)));
        doc.set("/Player/Score", 900.into()).unwrap();
        doc.set("/Player/Bag size", 7.into()).unwrap();
        assert!(doc.set("/Player/Bag size", 8.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in 0..400 {
            assert!(parse(&d[..at]).is_err());
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
