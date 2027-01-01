//! Dune (1992) saves (`DUNE*.SAV`): a six-byte head with the file's length, then the game's
//! memory with runs of one byte packed behind 0xF7. Spice, seventy places and up to 68 Fremen
//! troops. Layout and names from DuneEdit (BSD-2-Clause; see THIRD_PARTY_NOTICES.md).

use super::bytes::le16;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Dune save";
const HEAD: usize = 6;
const SIZE: usize = 22_057;
const MARK: u8 = 0xF7;
const SPICE: usize = 0x445B;
const PLACES: usize = 0x44BB;
const PLACE: usize = 28;
const TROOPS: usize = 0x4C65;
const TROOP: usize = 27;

const REGIONS: [&str; 12] = ["Arrakeen", "Carthag", "Tuono", "Habbanya", "Oxtyn", "Tsympo", "Bledan", "Ergsun", "Haga", "Cielago", "Sihaya", "Celimyn"];
const PARTS: [&str; 11] = ["(Atreides Palace)", "(Harkonnen Palace)", "Tabr", "Timin", "Tuek", "Harg", "Clam", "Tsymyn", "Siet", "Pyons", "Pyort"];
/// What a place holds, from 0x14; a troop's bits for the same things go down from bit 7.
const GEAR: [&str; 7] = ["Harvesters", "Ornithopters", "Krys knives", "Laser guns", "Weirding modules", "Atomics", "Bulbs"];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if usize::from(le16(d.get(..HEAD)?, 4)) + 2 != d.len() {
        return None;
    }
    let mut out = d[..HEAD].to_vec();
    let mut i = HEAD;
    while i < d.len() && out.len() <= SIZE {
        if d[i] == MARK {
            out.resize(out.len() + usize::from(*d.get(i + 1)?), *d.get(i + 2)?);
            i += 3;
        } else {
            out.push(d[i]);
            i += 1;
        }
    }
    let named = |k: usize| {
        let at = PLACES + PLACE * k;
        (1..=12).contains(&out[at]) && (1..=11).contains(&out[at + 1])
    };
    (out.len() == SIZE && (0..70).all(named)).then_some(out)
}

fn pack(d: &[u8]) -> Vec<u8> {
    let mut out = d[..HEAD].to_vec();
    for run in d[HEAD..].chunk_by(|a, b| a == b) {
        for run in run.chunks(255) {
            if run[0] == MARK || run.len() > 2 {
                out.extend([MARK, run.len() as u8, run[0]]);
            } else {
                out.extend(run);
            }
        }
    }
    let size = (out.len() - 2) as u16;
    out[4..6].copy_from_slice(&size.to_le_bytes());
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 1000 && d.len() < 0x10000 && unpack(d).is_some()
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let d = unpack(file).ok_or(problem!(OtherFile, "not a Dune save"))?;
    let mut b = Builder::new(&d);
    b.inside(file, |outer, inner| if unpack(outer).as_deref() == Some(inner) { outer.to_vec() } else { pack(inner) });
    b.ranged(&["Stock", "Spice (tens of kg)"], SPICE, Kind::U16, 0, 65_535);
    for k in 0..68 {
        let at = TROOPS + TROOP * k;
        // Jobs 128 to 159 are troops that haven't joined.
        if d[at] == 0 || (128..160).contains(&d[at + 3]) {
            continue;
        }
        let who = format!("Troop {}", d[at]);
        for (name, off, most) in [("Motivation", 0x15, 100), ("Spice skill", 0x16, 100), ("Military skill", 0x17, 100), ("Ecology skill", 0x18, 100), ("People (tens)", 0x1A, 255)] {
            b.ranged(&["Troops", &who, name], at + off, Kind::U8, 0, most);
        }
        for (i, name) in GEAR.iter().enumerate() {
            b.tick(&["Troops", &who, name], at + 0x19, Kind::U8, 7 - i as u32);
        }
    }
    for k in 0..70 {
        let at = PLACES + PLACE * k;
        // The last bit is set until the place has been found.
        if d[at + 10] & 0x80 != 0 {
            continue;
        }
        let place = format!("{} {}", REGIONS[usize::from(d[at]) - 1], PARTS[usize::from(d[at + 1]) - 1]);
        for (i, name) in GEAR.iter().enumerate() {
            b.open(&["Places", &place, name], at + 0x14 + i, Kind::U8);
        }
        b.ranged(&["Places", &place, "Water"], at + 0x1B, Kind::U8, 0, 255);
        b.ranged(&["Places", &place, "Spice field"], at + 0x11, Kind::U8, 0, 255);
        b.ranged(&["Places", &place, "Spice density"], at + 0x12, Kind::U8, 0, 255);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[HEAD + 40] = MARK;
        d[SPICE] = 32;
        for k in 0..70 {
            let at = PLACES + PLACE * k;
            (d[at], d[at + 1], d[at + 10]) = (1 + (k / 11) as u8, 1 + (k % 11) as u8, if k > 2 { 0x80 } else { 0x10 });
            d[at + 0x14] = 2;
        }
        for k in 0..5 {
            let at = TROOPS + TROOP * k;
            (d[at], d[at + 3], d[at + 0x15], d[at + 0x19], d[at + 0x1A]) = (k as u8 + 1, if k > 3 { 128 } else { 16 }, 80, 0xA0, 120);
        }
        pack(&d)
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Troops"].as_object().unwrap().len(), 4);
        assert_eq!(doc.view["Places"].as_object().unwrap().len(), 3);
        assert_eq!(doc.view["Troops"]["Troop 1"]["Krys knives"], true);
        doc.set("/Stock/Spice (tens of kg)", 5000.into()).unwrap();
        doc.set("/Troops/Troop 2/Atomics", true.into()).unwrap();
        doc.set("/Places/Arrakeen Tabr/Harvesters", 9.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in 0..d.len() {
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
