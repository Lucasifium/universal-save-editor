//! Raptor: Call of the Shadows pilots (`CHARnnnn.FIL`): a record of 88 bytes about the pilot, then
//! one of 24 for everything bought. Each record is scrambled on its own: a letter of a short word
//! and the scrambled byte before are added to every byte.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::{dos_text, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Raptor: Call of the Shadows save";
const WORD: &[u8; 6] = b"CASTLE";
const PILOT: usize = 88;
const THING: usize = 24;
const CALL_SIGN: usize = 20;
const MONEY: usize = 36;
const WAVES: usize = 48;
const THINGS: usize = 60;
const LEVELS: usize = 64;
/// The counter in the hangar has seven digits.
const MOST_MONEY: i64 = 9_999_999;
const SECTORS: [&str; 3] = ["Bravo sector", "Tango sector", "Outer regions"];
const GEAR: [&str; 18] = [
    "Dual machine guns", "Plasma guns", "Micro missiles", "Dumb fire missiles", "Mini gun", "Laser turret", "Missile pods", "Air-to-air missiles", "Air-to-ground missiles",
    "Bombs", "Energy grab", "Mega bombs", "Pulse cannon", "Forward laser", "Death ray", "Phase shields", "Ship energy", "Damage detector",
];
const MEGA_BOMB: usize = 11;
const SHIELD: usize = 15;
const ENERGY: usize = 16;

/// The records of the file: the pilot's, then the things.
fn records(d: &mut [u8], mut f: impl FnMut(&mut [u8])) {
    let (pilot, things) = d.split_at_mut(PILOT.min(d.len()));
    f(pilot);
    things.chunks_mut(THING).for_each(f);
}

fn open(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    records(&mut out, |r| {
        let mut before = WORD[1];
        for (i, b) in r.iter_mut().enumerate() {
            let own = *b;
            *b = own.wrapping_sub(WORD[(i + 1) % WORD.len()]).wrapping_sub(before);
            before = own;
        }
    });
    out
}

fn close(d: &mut Vec<u8>) {
    records(d, |r| {
        let mut before = WORD[1];
        for (i, b) in r.iter_mut().enumerate() {
            *b = b.wrapping_add(WORD[(i + 1) % WORD.len()]).wrapping_add(before);
            before = *b;
        }
    });
}

fn pilot(d: &[u8]) -> Option<Vec<u8>> {
    let n = d.len().checked_sub(PILOT).filter(|n| n % THING == 0 && *n < 200 * THING)? / THING;
    let p = open(d);
    let sound = le32(&p, THINGS) as usize == n
        && dos_text(&p[..CALL_SIGN]).is_some()
        && dos_text(&p[CALL_SIGN..32]).is_some()
        && (0..4).all(|i| le32(&p, LEVELS + 4 * i) < 4)
        && (0..n).all(|i| (le32(&p, PILOT + i * THING + 12) as usize) < GEAR.len());
    sound.then_some(p)
}

pub fn looks(d: &[u8]) -> bool {
    pilot(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = pilot(d).ok_or(ODD)?;
    let mut b = Builder::new(&p);
    b.info(&["Pilot", tx("Name")], dos_text(&p[..CALL_SIGN]).unwrap_or_default());
    b.info(&["Pilot", tx("Call sign")], dos_text(&p[CALL_SIGN..32]).unwrap_or_default());
    b.ranged(&["Pilot", tx("Money")], MONEY, Kind::U32, 0, MOST_MONEY);
    for (i, sector) in SECTORS.iter().enumerate() {
        b.info(&["Waves flown", sector], le32(&p, WAVES + 4 * i));
    }
    let mut seen = [0; GEAR.len()];
    for at in (PILOT..p.len()).step_by(THING) {
        let kind = le32(&p, at + 12) as usize;
        seen[kind] += 1;
        let name = if seen[kind] == 1 { GEAR[kind].to_string() } else { format!("{} ({})", GEAR[kind], seen[kind]) };
        let most = match kind {
            MEGA_BOMB => 5,
            SHIELD | ENERGY => 100,
            _ => {
                b.info(&["Gear", &name, tx("Amount")], le32(&p, at + 8));
                continue;
            }
        };
        b.ranged(&["Gear", &name, tx("Amount")], at + 8, Kind::I32, 1, most);
    }
    Ok(b.finish(KIND, Checksum::Repack(close)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; PILOT + 3 * THING];
        d[..5].copy_from_slice(b"Pilot");
        d[CALL_SIGN..CALL_SIGN + 3].copy_from_slice(b"Ace");
        d[MONEY..MONEY + 2].copy_from_slice(&10_000u16.to_le_bytes());
        d[THINGS] = 3;
        for (i, (kind, n)) in [(0, 1), (ENERGY, 40), (SHIELD, 100)].into_iter().enumerate() {
            let at = PILOT + i * THING;
            (d[at + 8], d[at + 12]) = (n, kind as u8);
        }
        close(&mut d);
        d
    }

    #[test]
    fn money_and_energy() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Pilot"]["Money"], &doc.view["Gear"]["Ship energy"]["Amount"]), (&10_000.into(), &40.into()));
        assert!(doc.set("/Gear/Ship energy/Amount", 101.into()).is_err());
        doc.set("/Gear/Ship energy/Amount", 100.into()).unwrap();
        doc.set("/Pilot/Money", MOST_MONEY.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap().view;
        assert_eq!((&again["Pilot"]["Money"], &again["Gear"]["Ship energy"]["Amount"], &again["Pilot"]["Call sign"]), (&MOST_MONEY.into(), &100.into(), &"Ace".into()));
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CHAR0001.FIL", &sample(), 30);
    }
}
