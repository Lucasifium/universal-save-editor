//! Enslaved: Odyssey to the West saves (`MAINSAVE`): a SHA-1 of everything behind it, a table of
//! names, and Unreal Engine 3 properties whose names and kinds are numbers in that table. Behind
//! the values of the whole game stand the chapters, then the checkpoints passed on the way.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};
use std::collections::HashMap;

pub const KIND: &str = "Enslaved: Odyssey to the West save";
const SUM: usize = 20;
const NAMES: usize = 432;
/// The game's saves hold 48 names, 17 chapters and 157 checkpoints.
const MOST: usize = 2_000;
const MOST_ORBS: i64 = 99_999_999;
const MOST_AMMO: i64 = 99;

fn long(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// A text with its length in front and a zero at the end.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = at.checked_add(4)?.checked_add(long(d, at)?.checked_sub(1)?)?;
    (d.get(end) == Some(&0)).then_some(())?;
    Some((std::str::from_utf8(&d[at + 4..end]).ok()?, end + 1))
}

struct Save<'a> {
    d: &'a [u8],
    names: Vec<&'a str>,
}

/// Where the value of a property stands, by the name of the property.
type Values<'a> = HashMap<&'a str, (&'a str, usize)>;

impl<'a> Save<'a> {
    fn name(&self, at: usize) -> Option<&'a str> {
        self.names.get(long(self.d, at)?).copied()
    }

    /// The properties from `at` up to the one named None, and where they end.
    fn values(&self, mut at: usize) -> Option<(Values<'a>, usize)> {
        let mut all = Values::new();
        loop {
            let name = self.name(at)?;
            if name == "None" {
                return Some((all, at + 4));
            }
            let (kind, size) = (self.name(at + 4)?, long(self.d, at + 8)?);
            if kind == "IntProperty" && size != 4 {
                return None;
            }
            let value = at + 16;
            at = value.checked_add(size)?.checked_add(usize::from(kind == "BoolProperty"))?;
            if at > self.d.len() {
                return None;
            }
            all.entry(name).or_insert((kind, value));
        }
    }

    /// The objects of a list: each with its size in front.
    fn objects(&self, mut at: usize) -> Option<(Vec<Values<'a>>, usize)> {
        let count = long(self.d, at).filter(|n| *n <= MOST)?;
        at += 4;
        let mut all = vec![];
        for _ in 0..count {
            let end = at.checked_add(4)?.checked_add(long(self.d, at)?)?;
            all.push(self.values(at + 8).filter(|v| v.1 == end)?.0);
            at = end;
        }
        Some((all, at))
    }

    fn word(&self, of: &Values<'a>, name: &str) -> Option<&'a str> {
        of.get(name).filter(|v| v.0 == "StrProperty").and_then(|v| text(self.d, v.1)).map(|t| t.0)
    }
}

fn open(d: &[u8]) -> Option<(Save<'_>, usize)> {
    let count = long(d, NAMES).filter(|n| *n <= MOST)?;
    let (mut at, mut names) = (NAMES + 4, vec![]);
    for _ in 0..count {
        let (name, next) = text(d, at)?;
        names.push(name);
        at = next;
    }
    Some((Save { d, names }, at))
}

fn seal(d: &mut Vec<u8>) {
    let sum = Sha1::digest(&d[SUM..]);
    d[..SUM].copy_from_slice(&sum);
}

pub fn looks(d: &[u8]) -> bool {
    long(d, NAMES - 4).is_some_and(|n| NAMES + n == d.len()) && text(d, NAMES + 4).is_some_and(|t| t.0 == "m_iNumTechOrbs") && Sha1::digest(&d[SUM..])[..] == d[..SUM]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| "This Enslaved save has a layout that is not known yet.".into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let (save, after) = open(d)?;
    // A list of what the save holds, of no fixed length, stands in front of the first property.
    let int = save.names.iter().position(|n| *n == "IntProperty")? as u32;
    let first: Vec<u8> = [0, int, 4, 0].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let start = after + memchr::memmem::find(&d[after..], &first)?;
    let (game, at) = save.values(start)?;
    let (chapters, at) = save.objects(at)?;
    let checkpoints = save.objects(at).map(|c| c.0).unwrap_or_default();

    let whole = |b: &mut Builder, path: &[&str], of: &Values, name: &str, most: i64| {
        let Some((_, at)) = of.get(name).filter(|v| v.0 == "IntProperty") else { return };
        if long(d, *at).is_some_and(|n| n as i64 <= most) {
            b.ranged(path, *at, Kind::I32, 0, most);
        }
    };
    let mut b = Builder::new(d);
    whole(&mut b, &["Monkey", tx("Tech orbs")], &game, "m_iNumTechOrbs", MOST_ORBS);
    for (label, name) in [(tx("Combat upgrades"), "m_iShopCombat"), (tx("Health upgrades"), "m_iShopHealth"), (tx("Staff upgrades"), "m_iShopStaff"), (tx("Shield upgrades"), "m_iShopShield")] {
        if let Some(bought) = game.get(name).and_then(|v| long(d, v.1)) {
            b.info(&["Monkey", label], bought.count_ones());
        }
    }
    b.info(&["Monkey", tx("Chapter")], save.word(&game, "m_sCJMissionName").and_then(chapter).unwrap_or(1));
    let ammo = |b: &mut Builder, list: &str, row: &str, of: &Values| {
        for (label, name) in [(tx("Plasma ammo"), "m_iPlasmaAmmo"), (tx("Stun ammo"), "m_iStunAmmo")] {
            whole(b, &[list, row, label], of, name, MOST_AMMO);
        }
    };
    for of in &chapters {
        if let Some(n) = save.word(of, "m_nMissionName").and_then(chapter) {
            ammo(&mut b, "Chapters", &n.to_string(), of);
        }
    }
    for of in &checkpoints {
        if let Some(name) = save.word(of, "m_nCheckpointName") {
            ammo(&mut b, "Checkpoints", &name.replace('_', " "), of);
        }
    }
    Some(b.finish(KIND, Checksum::Custom(seal)))
}

/// The number in a name such as "ch12_main".
fn chapter(name: &str) -> Option<u32> {
    name.strip_prefix("ch")?.split('_').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: [&str; 10] = ["m_iNumTechOrbs", "IntProperty", "m_iShopCombat", "None", "m_nMissionName", "StrProperty", "m_iPlasmaAmmo", "m_iStunAmmo", "m_bCompleted", "BoolProperty"];

    fn longs(out: &mut Vec<u8>, all: &[u32]) {
        out.extend(all.iter().flat_map(|n| n.to_le_bytes()));
    }

    fn word(out: &mut Vec<u8>, s: &str) {
        longs(out, &[s.len() as u32 + 1]);
        out.extend(s.as_bytes());
        out.push(0);
    }

    fn save() -> Vec<u8> {
        let mut d = vec![0; NAMES];
        longs(&mut d, &[WORDS.len() as u32]);
        WORDS.iter().for_each(|w| word(&mut d, w));
        longs(&mut d, &[99, 3, 7]);
        longs(&mut d, &[0, 1, 4, 0, 1_200, 2, 1, 4, 0, 0b111, 3]);
        let mut chapter = vec![];
        longs(&mut chapter, &[u32::MAX, 6, 1, 4, 0, 11, 7, 1, 4, 0, 6, 4, 5, 13, 0]);
        word(&mut chapter, "ch4_main");
        longs(&mut chapter, &[8, 9, 0, 0]);
        chapter.push(1);
        longs(&mut chapter, &[3]);
        longs(&mut d, &[1, chapter.len() as u32]);
        d.extend(chapter);
        longs(&mut d, &[0]);
        let size = (d.len() - NAMES) as u32;
        d[NAMES - 4..NAMES].copy_from_slice(&size.to_le_bytes());
        seal(&mut d);
        d
    }

    #[test]
    fn orbs_and_ammo_change_and_the_sum_follows() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Monkey"]["Tech orbs"], &doc.view["Monkey"]["Combat upgrades"]), (&1_200.into(), &3.into()));
        doc.set("/Monkey/Tech orbs", 50_000.into()).unwrap();
        doc.set("/Chapters/4/Plasma ammo", 99.into()).unwrap();
        assert!(doc.set("/Chapters/4/Stun ammo", 100.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        let back = parse(&out).unwrap();
        assert_eq!((&back.view["Monkey"]["Tech orbs"], &back.view["Chapters"]["4"]["Plasma ammo"]), (&50_000.into(), &99.into()));
    }

    #[test]
    fn a_cut_or_changed_save_is_refused() {
        let mut d = save();
        assert!(!looks(&d[..d.len() - 1]));
        d[NAMES + 10] ^= 1;
        assert!(!looks(&d));
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
            let _ = parse(&d[..n]);
        }
    }
}
