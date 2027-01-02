//! Scrapland saves (`Save<number>.sav`): a title, the district with the time played, then pairs of
//! names and values. Everything is text with its length in front, numbers too.

use super::text_values::TextValues;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Scrapland save";
const TITLE: &str = "Scrapland savegame";

/// The counted text at `at`.
fn text(d: &[u8], at: usize) -> Option<Range<usize>> {
    let start = at.checked_add(4)?;
    let len = u32::from_le_bytes(d.get(at..start)?.try_into().ok()?) as usize;
    let end = start.checked_add(len)?;
    (end <= d.len()).then_some(start..end)
}

pub fn looks(d: &[u8]) -> bool {
    text(d, 0).is_some_and(|t| &d[t] == TITLE.as_bytes())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Scrapland save is cut short.";
    let title = text(d, 0).ok_or(bad)?;
    let place = text(d, title.end).ok_or(bad)?;
    let pairs = u32::from_le_bytes(d.get(place.end..place.end + 4).ok_or(bad)?.try_into().unwrap());
    let mut at = place.end + 4;
    let mut all = vec![];
    for _ in 0..pairs {
        let name = text(d, at).ok_or(bad)?;
        let value = text(d, name.end).ok_or(bad)?;
        at = value.end;
        all.push((String::from_utf8_lossy(&d[name]).into_owned(), value));
    }
    let find = |name: &str| all.iter().find(|p| p.0 == name).map(|p| p.1.clone());

    let mut t = TextValues::new(d);
    t.counted(&["D-Tritus", "Money"], find("Money"), 0, i32::MAX.into());
    t.counted(&["D-Tritus", "Lives"], find("Player.NumLives"), 0, i32::MAX.into());
    let place = String::from_utf8_lossy(&d[place]).into_owned();
    let (district, time) = place.rsplit_once(" - ").unwrap_or((&place, ""));
    t.show(&["D-Tritus", "Location"], district);
    t.show(&["D-Tritus", "Time played"], time);
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let word = |t: &str| [&(t.len() as u32).to_le_bytes()[..], t.as_bytes()].concat();
        let pairs = [["Stats.Possession", "2"], ["Money", "585"], ["Player.NumLives", "0"], ["Map", "Levels/DownTown"]];
        [word(TITLE), word("DownTown - 01:29:17"), 4u32.to_le_bytes().to_vec(), pairs.iter().flatten().flat_map(|t| word(t)).collect()].concat()
    }

    #[test]
    fn money_can_take_more_digits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert!(looks(&d));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/D-Tritus/Money", 1_000_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() + 4);
        assert_eq!(parse(&out).unwrap().view, doc.view);
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_err());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
