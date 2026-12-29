//! GRIS's `Persistent.gs`: whether the story was finished and the mementos found, by name. Every
//! value has its type in a byte in front.

use super::super::fields::{Builder, Checksum, Kind};
use super::super::uprops::spaced;
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "GRIS progress";
const TABLE: u8 = 2;
const TICK: u8 = 6;

/// The names of a table, each with where its value and the type of it are.
fn table<'a>(w: &mut Walk<'a>, out: &mut Vec<(&'a str, u8, usize)>, depth: u8) -> Option<()> {
    for _ in 0..w.u32()? {
        let name = w.net_text()?;
        let kind = w.u8()?;
        out.push((name, kind, w.at));
        value(w, kind, out, depth)?;
    }
    Some(())
}

fn value<'a>(w: &mut Walk<'a>, kind: u8, out: &mut Vec<(&'a str, u8, usize)>, depth: u8) -> Option<()> {
    match kind {
        TABLE if depth < 8 => table(w, out, depth + 1)?,
        3 => {
            w.net_text()?;
        }
        TICK => {
            w.u8()?;
        }
        _ => return None,
    }
    Some(())
}

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&TABLE) && d.get(5..23) == Some(b"\x11MainGameCompleted")
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| ODD.into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let mut w = Walk { d, at: 1 };
    let mut all = vec![];
    table(&mut w, &mut all, 0)?;
    let mut b = Builder::new(d);
    let ticks = || all.iter().filter(|(_, kind, _)| *kind == TICK);
    b.field(&["Gris", tx("Story finished")], ticks().find(|(name, ..)| *name == "MainGameCompleted")?.2, Kind::B8);
    let found = ticks().filter(|(name, ..)| name.ends_with(|c: char| c.is_ascii_digit()));
    for (name, _, at) in found {
        b.field(&["Mementos", &spaced(name), tx("Found")], *at, Kind::B8);
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"\x02\x03\0\0\0\x11MainGameCompleted\x06\0\x0cCollectibles\x02\x02\0\0\0\x08Desert_1\x06\x01\x0cDesertMill_1\x06\0\x13LastChapterSelected\x03\x05Sky_1";

    #[test]
    fn mementos() {
        assert!(looks(SAMPLE));
        let mut doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE);
        assert_eq!((&doc.view["Mementos"]["Desert 1"]["Found"], &doc.view["Mementos"]["Desert Mill 1"]["Found"]), (&true.into(), &false.into()));
        doc.set("/Mementos/Desert Mill 1/Found", true.into()).unwrap();
        doc.set("/Gris/Story finished", true.into()).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Gris"]["Story finished"], &back.view["Mementos"]["Desert Mill 1"]["Found"]), (&true.into(), &true.into()));
        assert!(parse(&SAMPLE[..60]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Persistent.gs", SAMPLE, 30);
    }
}
