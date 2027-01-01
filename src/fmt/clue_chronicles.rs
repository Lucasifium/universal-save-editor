//! Clue Chronicles: Fatal Illusion, `savegame.<number>`: the scripts' state machines by name, each
//! with the length of what follows, the state it started from and the state it is in. An item is
//! such a machine, and it is carried when its state says so.

use super::bytes::size_at;
use super::carried;
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Clue Chronicles save";
/// A machine every save has.
const SIGN: &[u8] = b"\x10\0\0\0cabinetkeycommon";

/// Item, name of its machine, state when carried, state before it is taken.
const ITEMS: [(&str, &str, &str, &str); 10] = [
    ("Dagger", "daggercommon", "daggerininventory", "daggerincoffin"),
    ("Flashlight", "flashlightcommon", "flashlightininventory", "flashlightincabinet"),
    ("Gloves", "glovescommon", "glovesininventory", "glovesonshelf"),
    ("Isis papyrus", "isispapercommon", "isispaperininv", "isispaperinbox"),
    ("Kerosene", "kerosenecommon", "keroseneininventory", "keroseneonfloor"),
    ("Ouija board", "ouijacommon", "ouijaininventory", "ouijaonshelf"),
    ("Pendant", "pendantcommon", "pendantininventory", "pendantlocked"),
    ("Photo", "photocommon", "photoininventory", "photoinfireplace"),
    ("Puzzle keys", "puzzkeyscommon", "puzzkeysininventory", "puzzkeysonfloor"),
    ("Spout", "spoutcommon", "spoutininventory", "spoutincabinet"),
];

pub fn looks(d: &[u8]) -> bool {
    d.len() < 1 << 20 && size_at(d, 0).is_some_and(|n| n < 100) && memchr::memmem::find(d, SIGN).is_some()
}

fn text(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let end = (at + 4).checked_add(size_at(d, at)?)?;
    Some((d.get(at + 4..end)?, end))
}

struct Machine {
    /// Where the length of the record is, and where the state starts and ends.
    size: usize,
    state: usize,
    end: usize,
}

fn machine(d: &[u8], name: &str) -> Option<Machine> {
    let sign = [&(name.len() as u32).to_le_bytes()[..], name.as_bytes()].concat();
    let size = memchr::memmem::find(d, &sign)? + sign.len();
    let (_, state) = text(d, size + 4).filter(|t| t.0 == name.as_bytes())?;
    let (_, end) = text(d, state)?;
    (size_at(d, size)? == end - size - 4).then_some(Machine { size, state, end })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Clue Chronicles save").into());
    }
    let mut b = Builder::new(d);
    for (item, name, have, _) in ITEMS {
        if let Some(m) = machine(d, name) {
            carried::offer(&mut b, item, d[m.state + 4..m.end] == *have.as_bytes(), name.into());
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

fn carry(d: &mut Vec<u8>, picks: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, place) in picks {
        let &(_, name, have, away) = ITEMS.iter().find(|i| i.1 == &**tag).ok_or(problem!(Layout, "this item is not known"))?;
        let m = machine(d, name).ok_or(problem!(Lost, "this item is missing"))?;
        let to = if place == carried::CARRIED { have } else { away };
        let state = [&(to.len() as u32).to_le_bytes()[..], to.as_bytes()].concat();
        super::bytes::put32(d, m.size, (m.state + state.len() - m.size - 4) as u32);
        d.splice(m.state..m.end, state);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let string = |s: &str| [&(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat();
        let mut d = [&6u32.to_le_bytes()[..], &string("water"), &string("assets\\audio\\river_engine.wav")].concat();
        for (name, state) in [("cabinetkeycommon", "cabinetkeyininventory"), ("glovescommon", "glovesonshelf"), ("daggercommon", "daggerininventory")] {
            let machine = [string(name), string(state)].concat();
            d.extend([string(name), (machine.len() as u32).to_le_bytes().to_vec(), machine].concat());
        }
        d
    }

    #[test]
    fn items_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Inventory/Gloves/Where", carried::CARRIED.into()).unwrap();
        doc.set("/Inventory/Dagger/Where", carried::AWAY.into()).unwrap();
        let out = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
