//! Zanzarah: The Hidden Portal (`_NNNN.dat`): the build, the player's name, what has changed in
//! each scene, then the cards: items, spells and fairies. The layout follows Helco/zzio (MIT, see
//! THIRD_PARTY_NOTICES).

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::collections::HashMap;

const MAKER: &[u8] = b"\x08\0\0\0Funatics";
/// How many numbers each kind of scene change has.
const CHANGES: [usize; 7] = [1, 1, 2, 1, 1, 5, 2];
const ITEM: u32 = 0;
const SPELL: u32 = 1;
const FAIRY: u32 = 2;
const GOLD: u32 = 4;
const ITEMS: [(u32, &str); 8] = [
    (0, "Small Healing Potion"),
    (1, "Healing Potion"),
    (2, "Big Healing Potion"),
    (3, "Healing Herb"),
    (60, "Mana Potion"),
    (17, "Silver Orb"),
    (18, "Golden Orb"),
    (19, "Crystal Orb"),
];
/// The number of values the game keeps for its scripts.
const VARIABLES: u32 = 49;

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn skip(&mut self, n: usize) -> Option<&'a [u8]> {
        let got = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(got)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.skip(4)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let len = self.number()? as usize;
        self.skip(len)
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAKER)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    fill(&mut b, d).filter(|_| looks(d) && !b.is_empty()).ok_or(problem!(OtherFile, "not a Zanzarah save"))?;
    Ok(b.finish("Zanzarah save", Checksum::None))
}

fn fill(b: &mut Builder, d: &[u8]) -> Option<()> {
    let mut r = Reader { d, at: 0 };
    r.text()?;
    r.skip(16)?;
    r.text()?;
    r.text()?;
    r.skip(8)?;
    // The player's name, the time played and the progress, then the scene.
    r.text()?;
    r.skip(8)?;
    if r.number()? != 8 {
        return None;
    }
    r.skip(8)?;
    for _ in 0..r.number()? {
        r.text()?;
        for _ in 0..r.number()? {
            let kind = r.number()? as usize;
            r.skip(CHANGES.get(kind)? * 4)?;
        }
    }

    let mut names: HashMap<String, usize> = HashMap::new();
    for _ in 0..r.number()? {
        let card = r.number()?;
        let (kind, id) = (card >> 8 & 0xFF, card >> 16);
        // Its place and its id in the game's data, then the amount and whether it is in use.
        r.skip(8)?;
        let amount = r.at;
        r.skip(5)?;
        match kind {
            ITEM if id == GOLD => {
                b.ranged(&["Bag", "Gold"], amount, Kind::U32, 0, OPEN);
            }
            ITEM => {
                if let Some((_, name)) = ITEMS.iter().find(|x| x.0 == id) {
                    b.ranged(&["Items", name], amount, Kind::U32, 1, OPEN);
                }
            }
            SPELL => {
                r.skip(8)?;
            }
            FAIRY => {
                let at = r.at;
                r.skip(24 + 12 + 16 + 8 + 20 + 8)?;
                let name = String::from_utf8_lossy(r.text()?).trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let copies = names.entry(name.clone()).and_modify(|n| *n += 1).or_insert(1);
                let name = if *copies == 1 { name } else { format!("{name} ({copies})") };
                count(b, d, &["Fairies", &name, "Level"], at, at + 4, 60);
                count(b, d, &["Fairies", &name, "Experience"], at + 16, at + 20, 15_000);
            }
            _ => return None,
        }
    }
    r.skip(8)?;
    (r.number()? == VARIABLES).then_some(())
}

/// A value the game keeps with a counter that goes up along with it.
fn count(b: &mut Builder, d: &[u8], path: &[&str], counter: usize, at: usize, most: i64) {
    let read = |at: usize| i64::from(u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]));
    b.ranged(path, at, Kind::U32, 0, most);
    b.mirror_less(path, counter, read(at) - read(counter));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as u32).to_le_bytes());
        d.extend(s.as_bytes());
    }

    fn numbers(d: &mut Vec<u8>, n: &[u32]) {
        d.extend(n.iter().flat_map(|n| n.to_le_bytes()));
    }

    fn save() -> Vec<u8> {
        let mut d = vec![];
        text(&mut d, "Funatics");
        numbers(&mut d, &[1, 1, 0, 1005]);
        text(&mut d, "Sep 11 2002");
        text(&mut d, "12:00:00");
        numbers(&mut d, &[2002, 0]);
        text(&mut d, "Player");
        numbers(&mut d, &[600, 1, 8, 2400, 1]);
        numbers(&mut d, &[1]);
        text(&mut d, "sc_2400");
        numbers(&mut d, &[2, 1, 7, 5, 1, 2, 3, 4, 5]);
        numbers(&mut d, &[5]);
        for (id, amount) in [(GOLD, 600), (29, 1), (0, 3)] {
            numbers(&mut d, &[id << 16, 0, 9, amount]);
            d.push(0);
        }
        numbers(&mut d, &[30 << 16 | SPELL << 8, 0, 9, 1]);
        d.push(1);
        numbers(&mut d, &[500, 15]);
        numbers(&mut d, &[9 << 16 | FAIRY << 8, 0, 9, 1]);
        d.push(1);
        numbers(&mut d, &[3016 + 7, 7, 0, 0, 900 + 38, 38]);
        d.extend([0; 12 + 16 + 8 + 20]);
        numbers(&mut d, &[77, 51]);
        text(&mut d, "Worgot");
        numbers(&mut d, &[6, 6, VARIABLES]);
        d.extend([0; 49 * 8 + 4]);
        d
    }

    #[test]
    fn gold_items_and_fairies_can_be_changed() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Bag/Gold").unwrap(), 600);
        assert_eq!(doc.view.pointer("/Items").unwrap().as_object().unwrap().len(), 1);
        doc.set("/Items/Small Healing Potion", 99.into()).unwrap();
        doc.set("/Fairies/Worgot/Level", 60.into()).unwrap();
        assert!(doc.set("/Fairies/Worgot/Level", 61.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let counter = memchr::memmem::find(&d, &(3016u32 + 7).to_le_bytes()).unwrap();
        assert_eq!(out[counter..counter + 8], [(3016u32 + 60).to_le_bytes(), 60u32.to_le_bytes()].concat()[..]);
        assert_eq!(parse(&out).unwrap().view.pointer("/Items/Small Healing Potion").unwrap(), 99);
    }

    #[test]
    fn short_files_are_refused() {
        let d = save();
        for end in 0..d.len() - 49 * 8 - 4 {
            assert!(parse(&d[..end]).is_err());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
