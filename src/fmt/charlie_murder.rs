//! Charlie Murder (`game.sav`): the game's own number, the profile's name and twenty characters
//! (four bands of five), written one after the other without a checksum. Layout, relic and item
//! names from charlie-murder-save-editor (MIT; see THIRD_PARTY_NOTICES.md).

use super::bytes::{le32, u32_at};
use super::fields::{unique, Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Charlie Murder save";
const MARK: u32 = 5_143_132;
const NAMES: [&str; 5] = ["Charlie", "Lester", "Tommy", "Rex", "Kelly"];
const STATS: [&str; 4] = ["Strength", "Defense", "Speed", "Anar-Chi"];
const RELICS: [&str; 55] = ["Kitty Chain", "Ivory Skull", "Jeweled Cross", "Mithril Bottle Opener", "Cobalt Drum Key", "Stress Cube", "Silver Bottlecap", "Sapphire Car", "Rusty Key", "Rabbit's Foot", "Smockula's Tooth", "Moonstone Claw", "Spark Plug", "Safety Pin", "Jasper Cross", "Smockula's Eye", "Toy Microscope", "Smockula's Heart", "Heart of Soul", "Emerald Mug", "Crystal Syringe", "Dish Plush", "Car Battery", "Xbox360 Controller", "Mookite Pick", "Epic Mix Tape", "Super Goo", "Iron Lighter", "Opal Monocle", "Spoonfork", "Spider Ring", "Tattoo Coupon", "Blessed Toothbrush", "Dirty Bandage", "Mithril Cog", "Solid Rainbow", "Smockula's Brain", "Smockula's Liver", "Ancient Ice Pack", "Silver Hammer", "Build Failed", "Anarchy Pin", "\"The Cause\"", "Robot Button", "Trash Pin", "Star Button", "3.5\" Floppy", "Creepy Doll", "Haunted Tape", "Golden Ticket", "Corruption Orb", "Magnifying Glass", "Pestilence Vial", "Diamond Scale", "Bag of Oregano"];
const ITEMS: [&str; 22] = ["Prop", "Aged Malt", "Gold Barley", "Red Wort", "Ale Yeast", "White Malt", "Red Barley", "Lager Yeast", "Bitter wort", "Sweet Wort", "Rich Wort", "Blanc'd Dye", "Enreddening Dye", "Dorange Dye", "Enyellowing Dye", "Dergernen Dye", "Bluesephine Dye", "Purplexor Dye", "Enblackening Dye", "Mimic Blood", "Seed Dye", "Graden Dye"];

/// Something carried: its name, where its count is, and whether it can be stacked.
struct Loot {
    name: String,
    count: Option<usize>,
}

struct Fighter {
    loot: Vec<Loot>,
    stats: usize,
    health: usize,
    skill_points: usize,
    level_points: usize,
    followers: usize,
    cash: usize,
    /// Whether this character has been played.
    played: bool,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn skip(&mut self, n: usize) -> Option<usize> {
        let at = self.at;
        self.at = at.checked_add(n).filter(|end| *end <= self.d.len())?;
        Some(at)
    }

    fn number(&mut self) -> Option<u32> {
        let at = self.skip(4)?;
        u32_at(self.d, at)
    }

    /// A length of seven bits to a byte, then the text.
    fn text(&mut self) -> Option<String> {
        let (mut n, mut shift) = (0usize, 0);
        loop {
            let b = self.d[self.skip(1)?];
            n |= usize::from(b & 0x7F) << shift;
            shift += 7;
            if b < 0x80 {
                break;
            }
            if shift > 21 {
                return None;
            }
        }
        let at = self.skip(n)?;
        Some(String::from_utf8_lossy(&self.d[at..at + n]).into_owned())
    }

    fn count(&mut self, most: u32) -> Option<u32> {
        self.number().filter(|n| *n <= most)
    }

    fn loot(&mut self) -> Option<Option<Loot>> {
        Some(Some(match self.number()? {
            0 => return Some(None),
            1 => {
                self.skip(5)?;
                for _ in 0..self.count(100)? {
                    self.text()?;
                    self.skip(48)?;
                }
                self.text()?;
                self.skip(8)?;
                let name = self.text()?;
                self.skip(6 * 4 + 8 * 4 + 4)?;
                Loot { name, count: None }
            }
            2 => {
                let count = Some(self.skip(4)?);
                let name = self.text()?;
                self.skip(8 * 4)?;
                self.text()?;
                self.skip(4 * 4)?;
                Loot { name, count }
            }
            3 => {
                let count = Some(self.skip(4)?);
                let id = self.number()? as usize;
                Loot { name: RELICS.get(id).map_or_else(|| format!("Relic {id}"), |n| n.to_string()), count }
            }
            4 => {
                let count = Some(self.skip(4)?);
                let id = self.number()? as usize;
                self.skip(4)?;
                Loot { name: ITEMS.get(id).map_or_else(|| format!("Item {id}"), |n| n.to_string()), count }
            }
            _ => return None,
        }))
    }

    fn fighter(&mut self) -> Option<Fighter> {
        let mut loot = vec![];
        for _ in 0..101 {
            loot.extend(self.loot()?);
        }
        self.skip(7 + 6 * 4 + 9 * 4)?;
        let stats = self.skip(6 * 4)?;
        self.skip(4 * 4 + 4 + 100 * 5)?;
        let health = self.skip(4)?;
        if self.text()? != "sanestats" {
            return None;
        }
        self.skip(32)?;
        let skill_points = self.skip(4)?;
        let mut played = !loot.is_empty();
        for _ in 0..2 {
            for _ in 0..self.count(10_000)? {
                self.text()?;
                played = true;
            }
        }
        let (level_points, followers, cash) = (self.skip(4)?, self.skip(4)?, self.skip(4)?);
        let mails = self.count(10_000)? as usize;
        self.skip(5 * mails)?;
        Some(Fighter { loot, stats, health, skill_points, level_points, followers, cash, played })
    }
}

fn read(d: &[u8]) -> Option<Vec<Fighter>> {
    if u32_at(d, 0) != Some(MARK) || !d.ends_with(b"\x04sane") {
        return None;
    }
    let mut r = Reader { d, at: 4 };
    r.text()?;
    (0..20).map(|_| r.fighter()).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 5000 && read(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = read(d).ok_or("not a Charlie Murder save")?;
    let mut b = Builder::new(d);
    for (i, f) in all.iter().enumerate().filter(|(_, f)| f.played) {
        let who = if i < 5 { NAMES[i].to_string() } else { format!("{} (band {})", NAMES[i % 5], i / 5 + 1) };
        for (name, at, kind) in [("Cash", f.cash, Kind::F32), ("Followers", f.followers, Kind::I32), ("Skill points", f.skill_points, Kind::I32), ("Level points", f.level_points, Kind::I32), ("Health", f.health, Kind::F32)] {
            let most = match name {
                "Skill points" | "Level points" => 999,
                _ => 9_999_999,
            };
            b.ranged(&["Fighters", &who, name], at, kind, 0, most);
        }
        for (k, name) in STATS.iter().enumerate() {
            b.ranged(&["Fighters", &who, name], f.stats + 4 * k, Kind::I32, 0, 9999);
        }
        let mut seen = vec![];
        for l in &f.loot {
            let name = unique(&mut seen, &l.name);
            match l.count {
                Some(at) => {
                    b.ranged(&["Bag", &format!("{who}: {name}"), "Quantity"], at, Kind::I32, 1, i64::from(le32(d, at)).clamp(99, 9999));
                }
                None => b.info(&["Bag", &format!("{who}: {name}"), "Quantity"], 1),
            }
        }
    }
    if b.is_empty() {
        return Err("no character of this save has been played yet".into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = MARK.to_le_bytes().to_vec();
        d.extend(b"\x06Player");
        for i in 0..20u32 {
            let mut loot = vec![0u32; 101];
            if i == 0 {
                // Three of a relic.
                loot = [&[3, 3, 2][..], &loot[1..]].concat();
            }
            d.extend(loot.iter().flat_map(|n| n.to_le_bytes()));
            d.extend([0; 7 + 15 * 4]);
            d.extend([12u32, 8, 9, 4, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
            d.extend([0; 20 + 500]);
            d.extend(150f32.to_le_bytes());
            d.extend(b"\x09sanestats");
            d.extend([0; 32]);
            d.extend([2u32, 0, 0, 1, 500].iter().flat_map(|n| n.to_le_bytes()));
            d.extend(99.5f32.to_le_bytes());
            d.extend(0u32.to_le_bytes());
        }
        d.extend([0; 40]);
        d.extend(b"\x04sane");
        d
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Fighters"].as_object().unwrap().len(), 1);
        assert_eq!(doc.view.pointer("/Bag/Charlie: Jeweled Cross/Quantity"), Some(&3.into()));
        doc.set("/Fighters/Charlie/Cash", 5000.into()).unwrap();
        doc.set("/Fighters/Charlie/Anar-Chi", 40.into()).unwrap();
        doc.set("/Bag/Charlie: Jeweled Cross/Quantity", 5.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in (0..d.len()).step_by(3) {
            let _ = parse(&d[..at]);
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
