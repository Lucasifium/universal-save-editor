//! SteamWorld Dig 2 saves (`savegame_00N.dat`): the artifacts found, and to look at, the money and
//! the level of every upgrade. A CRC-32 of the rest of the file follows its first five bytes. The
//! file is a row of blocks that each start with a four-letter tag; besides the money, only the two that
//! hold names are read.

use super::super::bytes::{le32, u16_at, u32_at};
use super::super::crc32;
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "SteamWorld Dig 2 save";
const SUM: usize = 5;
const BODY: usize = 9;
const MONEY: usize = 0x23;

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x100 && d.starts_with(b"SD2S\x01") && &d[BODY..BODY + 4] == b"Head" && le32(d, SUM) == crc32(&d[BODY..])
}

fn fix(d: &mut Vec<u8>) {
    let sum = crc32(&d[BODY..]);
    d[SUM..BODY].copy_from_slice(&sum.to_le_bytes());
}

/// A name and where it ends.
fn name(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = at + 2 + usize::from(u16_at(d, at)?);
    let text = std::str::from_utf8(d.get(at + 2..end)?).ok()?;
    let id = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'.');
    (!text.is_empty() && text.bytes().all(id)).then_some((text, end))
}

/// The names of the block with this tag and where the value of each is, `size` bytes long. The
/// entries can start with a tag of their own.
fn block<'a>(d: &'a [u8], tag: &[u8; 5], entry: &[u8], size: usize) -> Option<Vec<(&'a str, usize)>> {
    let read = |at: usize| {
        let mut at = at + tag.len();
        let n = *d.get(at)?;
        at += 1;
        (0..n)
            .map(|_| {
                at += d.get(at..)?.starts_with(entry).then_some(entry.len())?;
                let (name, end) = name(d, at)?;
                at = end + size;
                (at <= d.len()).then_some((name, end))
            })
            .collect::<Option<Vec<_>>>()
    };
    // The two are near the end.
    (0..d.len().saturating_sub(tag.len())).rev().filter(|&i| d[i..].starts_with(tag)).find_map(read)
}

fn title(id: &str) -> String {
    let mut text = id.trim_end_matches("_01").replace('_', " ").replace('.', ": ");
    for (run, apart) in [("watertank", "water tank"), ("pressurebomb", "pressure bomb"), ("falldamage", "fall damage"), ("resistliquids", "resist liquids"), ("hp bar", "HP bar"), ("bonus xp", "bonus XP"), ("xpx2", "double XP")] {
        text = text.replace(run, apart);
    }
    text[..1].to_uppercase() + &text[1..]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let artifacts = block(d, b"Coll\0", b"CoSl\0", 2).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.info(&["Progress", tx("Money")], u32_at(d, MONEY).unwrap_or(0));
    for (id, at) in artifacts {
        b.pick(&["Artifacts", &title(id), "Found"], at + 1, Kind::U8, &[("No".into(), 0), ("Yes".into(), 1)]);
    }
    for (id, at) in block(d, b"Upgr\0", b"", 4).unwrap_or_default() {
        b.info(&["Upgrades", &title(id)], u32_at(d, at).unwrap_or(0));
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = b"SD2S\x01....Head\x01".to_vec();
        d.resize(0x120, 0);
        d[MONEY..MONEY + 2].copy_from_slice(&500u16.to_le_bytes());
        let text = |t: &str| [&(t.len() as u16).to_le_bytes()[..], t.as_bytes()].concat();
        d.extend([b"Upgr\0\x02".to_vec(), text("pickaxe"), vec![3, 0, 0, 0], text("watertank.speed_01"), vec![1, 0, 0, 0]].concat());
        d.extend([b"Coll\0\x02CoSl\0".to_vec(), text("amulet"), vec![0, 1], b"CoSl\0".to_vec(), text("dead_rat"), vec![0, 0], vec![0; 9]].concat());
        fix(&mut d);
        d
    }

    #[test]
    fn artifacts() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!((&doc.view["Progress"]["Money"], &doc.view["Upgrades"]["Pickaxe"], &doc.view["Upgrades"]["Water tank: speed"]), (&500.into(), &3.into(), &1.into()));
        assert_eq!((&doc.view["Artifacts"]["Amulet"]["Found"], doc.to_bytes().unwrap()), (&"Yes".into(), d.clone()));
        doc.set("/Artifacts/Dead rat/Found", "Yes".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out) && parse(&out).unwrap().view["Artifacts"]["Dead rat"]["Found"] == "Yes");
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("savegame_000.dat", &sample(), 30);
    }
}
