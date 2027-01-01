//! Paris 1313: The Mystery of Notre-Dame Cathedral. All twelve saved games are in one file
//! without an ending (`rsrc\svg`), 48 bytes each: the name, the chapter reached, then three lists
//! of nine chapters with a 1 for each that is open.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Paris 1313 saves";
const SLOTS: usize = 12;
const SLOT: usize = 48;
const NAME: usize = 16;
const CHAPTER: usize = 16;
const LISTS: [usize; 3] = [17, 26, 35];
const CHAPTERS: usize = 9;
/// Fills the name of a slot that was never used.
const UNUSED: &[u8] = b"---------------\0";

fn slots(d: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    d.chunks_exact(SLOT).enumerate()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SLOTS * SLOT
        && slots(d).all(|(_, s)| {
            let named = s[..NAME].contains(&0) && s[0].is_ascii_graphic();
            let lists = &s[LISTS[0]..LISTS[2] + CHAPTERS];
            named && usize::from(s[CHAPTER]) < CHAPTERS && lists.iter().all(|&b| b < 2) && s[LISTS[2] + CHAPTERS..] == [0; 4]
        })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not the saved games of Paris 1313").into());
    }
    let mut b = Builder::new(d);
    let chapters: Vec<String> = (1..=CHAPTERS).map(|n| n.to_string()).collect();
    let chapters: Vec<&str> = chapters.iter().map(String::as_str).collect();
    for (i, slot) in slots(d) {
        if slot[..NAME] == *UNUSED {
            continue;
        }
        let number = (i + 1).to_string();
        let name = slot[..NAME].split(|&c| c == 0).next().unwrap_or_default();
        b.info(&["Saves", &number, "Name"], name.iter().map(|&c| super::bethesda_cp1252(c)).collect::<String>());
        b.named(&["Saves", &number, "Chapter"], i * SLOT + CHAPTER, Kind::U8, &chapters);
    }
    Ok(b.finish(KIND, Checksum::Against(open)))
}

/// Opens the chapters up to the one a slot was moved to. The last one has no mark of its own.
fn open(d: &mut Vec<u8>, before: &[u8]) {
    for (now, old) in d.chunks_exact_mut(SLOT).zip(before.chunks_exact(SLOT)) {
        if now[CHAPTER] == old[CHAPTER] {
            continue;
        }
        let reached = (usize::from(now[CHAPTER]) + 1).min(CHAPTERS - 1);
        for list in LISTS {
            for (i, mark) in now[list..list + CHAPTERS].iter_mut().enumerate() {
                *mark = u8::from(i < reached);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; SLOTS * SLOT];
        for (i, slot) in d.chunks_exact_mut(SLOT).enumerate() {
            slot[..NAME].copy_from_slice(UNUSED);
            if i < 2 {
                slot[..7].copy_from_slice(b"evening");
                slot[7] = 0;
                slot[CHAPTER] = i as u8;
                LISTS.iter().for_each(|&list| slot[list..=list + i].fill(1));
            }
        }
        d
    }

    #[test]
    fn a_new_chapter_opens_those_before_it() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Saves"]["1"]["Name"], "evening");
        assert_eq!(doc.view["Saves"]["2"]["Chapter"], "2");
        assert!(doc.view["Saves"].get("3").is_none());
        doc.set("/Saves/2/Chapter", "5".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[..SLOT], d[..SLOT]);
        assert_eq!(out[SLOT + CHAPTER], 4);
        for list in LISTS {
            assert_eq!(out[SLOT + list..SLOT + list + CHAPTERS], [1, 1, 1, 1, 1, 0, 0, 0, 0]);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("svg", &sample(), 30);
    }
}
