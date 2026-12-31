//! Panzer General from 1994 (`GAME.SV?`): the name and the date of the save, the map, whose size
//! depends on the scenario, and then the units of both sides, 49 bytes each with the name first.

use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Panzer General save";
const DATE: usize = 0xF;
const UNIT: usize = 49;
const NAME: usize = 20;
const SIDE: usize = 20;
const STRENGTH: usize = 31;
const SIDES: [(u8, &str); 2] = [(8, "Axis units"), (16, "Allied units")];
/// New units have 10; experienced ones can be built up to this.
const FULL_STRENGTH: u8 = 15;
/// Fewer units than this in a row are not taken for the list.
const FEWEST: usize = 6;
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn text(d: &[u8]) -> Option<&str> {
    let end = d.iter().position(|b| *b == 0)?;
    let rest_empty = d[end..].iter().all(|b| *b == 0);
    std::str::from_utf8(&d[..end]).ok().filter(|t| rest_empty && !t.is_empty() && t.bytes().all(|b| (b' '..=b'~').contains(&b)))
}

fn is_unit(u: &[u8]) -> bool {
    text(&u[..NAME]).is_some_and(|n| n.len() > 3) && SIDES.iter().any(|(s, _)| *s == u[SIDE]) && (1..=FULL_STRENGTH).contains(&u[STRENGTH])
}

/// Where the list of units starts and how many there are.
fn units(d: &[u8]) -> Option<(usize, usize)> {
    if !(5_000..200_000).contains(&d.len()) || !MONTHS.iter().any(|m| d[DATE..].starts_with(m.as_bytes())) {
        return None;
    }
    (0x40..d.len() - FEWEST * UNIT).find_map(|at| {
        let n = d[at..].chunks_exact(UNIT).take_while(|u| is_unit(u)).count();
        // Once the list is found, a unit with an odd name or strength doesn't end it.
        (n >= FEWEST).then(|| (at, d[at..].chunks_exact(UNIT).take_while(|u| u[0] != 0).count()))
    })
}

pub fn looks(d: &[u8]) -> bool {
    units(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (start, n) = units(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let date: String = d[DATE..DATE + 20].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
    b.info(&["Battle", tx("Date")], date);
    let mut seen: Vec<String> = vec![];
    for (i, u) in d[start..].chunks_exact(UNIT).take(n).enumerate() {
        let (Some(name), Some((_, side))) = (text(&u[..NAME]), SIDES.iter().find(|(s, _)| *s == u[SIDE])) else { continue };
        if !(1..=FULL_STRENGTH).contains(&u[STRENGTH]) {
            continue;
        }
        let same = seen.iter().filter(|s| *s == name).count();
        seen.push(name.to_string());
        let name = if same == 0 { name.to_string() } else { format!("{name} #{}", same + 1) };
        b.ranged(&[side, &name], start + i * UNIT + STRENGTH, Kind::U8, 1, FULL_STRENGTH.into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 25_000];
        d[..6].copy_from_slice(b"\x01Start");
        d[DATE..DATE + 16].copy_from_slice(b"September 1 1939");
        for (i, name) in ["1st 7.5 leFk 16nA", "1st PO TK3", "2nd 39 Wehr Inf", "2nd PO Infantry", "3rd 39 Wehr Inf", "3rd PO Infantry", "3rd PO Infantry"].into_iter().enumerate() {
            let at = 0x545 + i * UNIT;
            d[at..at + name.len()].copy_from_slice(name.as_bytes());
            d[at + SIDE] = SIDES[i.min(5) % 2].0;
            d[at + STRENGTH] = 7;
        }
        d
    }

    #[test]
    fn strength_of_both_sides() {
        let d = sample();
        assert_eq!(units(&d), Some((0x545, 7)));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Allied units"].as_object().unwrap().keys().collect::<Vec<_>>(), ["1st PO TK3", "2nd PO Infantry", "3rd PO Infantry", "3rd PO Infantry #2"]);
        assert!(doc.set("/Axis units/2nd 39 Wehr Inf", 16.into()).is_err());
        doc.set("/Axis units/2nd 39 Wehr Inf", 10.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((0..d.len()).filter(|i| out[*i] != d[*i]).collect::<Vec<_>>(), [0x545 + 2 * UNIT + STRENGTH]);
        assert!(!looks(&d[..0x600]) && !looks(&vec![0; 25_000]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GAME.SV9", &sample(), 30);
    }
}
