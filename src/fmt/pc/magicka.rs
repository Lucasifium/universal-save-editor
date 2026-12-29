//! Magicka's `campaign.sav`: the players of the campaign with their weapons and the magicks they
//! have found, then how often each hint was shown.

use super::super::fields::{Builder, Checksum, Kind};
use super::super::uprops::spaced;
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Magicka campaign";

/// The magicks in the order of their bits, from bit 1.
const MAGICKS: [&str; 23] = [
    "Revive",
    "Grease",
    "Haste",
    "Invisibility",
    "Teleport",
    "Fear",
    "Charm",
    "Thunder Bolt",
    "Rain",
    "Tornado",
    "Blizzard",
    "Meteor Shower",
    "Conflagration",
    "Thunder Storm",
    "Time Warp",
    "Vortex",
    "Raise Dead",
    "Summon Elemental",
    "Summon Death",
    "Summon Phoenix",
    "Nullify",
    "Corporealize",
    "Crash to Desktop",
];

/// Every player's name, weapons and where their magicks are.
fn players(d: &[u8]) -> Option<Vec<(&str, &str, &str, usize)>> {
    // Three bytes of marks stand after the magicks; how many of them belong to each player only
    // shows when the hints after them fill the rest of the file.
    (0..=3).find_map(|own| players_with(d, own))
}

fn players_with(d: &[u8], own: usize) -> Option<Vec<(&str, &str, &str, usize)>> {
    let mut w = Walk::new(d);
    (w.take(4)?.iter().all(|b| *b < 32) && w.u32()? == w.u32()?).then_some(())?;
    let n = w.u32()?;
    let mut out = vec![];
    for _ in 0..(1..=4).contains(&n).then_some(n)? {
        let (name, staff, weapon) = (w.net_text()?, w.net_text()?, w.net_text()?);
        (staff.starts_with("staff_") && weapon.starts_with("weapon_")).then_some(())?;
        out.push((name, staff, weapon, w.at));
        w.take(4 + own)?;
    }
    w.take(3 - own)?;
    for _ in 0..w.u32()? {
        w.net_text()?.starts_with('#').then_some(())?;
        w.take(4)?;
    }
    (w.at == d.len()).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 0x4000 && players(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    for (i, (name, staff, weapon, at)) in players(d).ok_or(ODD)?.into_iter().enumerate() {
        let who = format!("{} {}", tx("Player"), i + 1);
        b.info(&["Players", &who, tx("Name")], name);
        b.info(&["Players", &who, tx("Staff")], spaced(staff.trim_start_matches("staff_")));
        b.info(&["Players", &who, tx("Weapon")], spaced(weapon.trim_start_matches("weapon_")));
        for (bit, magick) in (1..).zip(MAGICKS) {
            b.tick(&["Magicks", magick, &who], at, Kind::U32, bit);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"\0\x01\x01\x01\x79\xc7\0\0\x79\xc7\0\0\x01\0\0\0\x03Abc\x09staff_bug\x0aweapon_m60\x06\0\0\0\0\0\0\x01\0\0\0\x06#tip09\x01\0\0\0";

    #[test]
    fn magicks_are_bits() {
        assert!(looks(SAMPLE));
        let mut doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE);
        assert_eq!(doc.view["Players"]["Player 1"]["Weapon"], "M60");
        assert_eq!((&doc.view["Magicks"]["Grease"]["Player 1"], &doc.view["Magicks"]["Haste"]["Player 1"]), (&true.into(), &false.into()));
        doc.set("/Magicks/Crash to Desktop/Player 1", true.into()).unwrap();
        doc.set("/Magicks/Revive/Player 1", false.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[41..45], [0x04, 0, 0x80, 0]);
        assert!(!looks(&SAMPLE[..SAMPLE.len() - 1]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("campaign.sav", SAMPLE, 30);
    }
}
