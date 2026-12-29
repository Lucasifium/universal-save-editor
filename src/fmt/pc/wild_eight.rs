//! The Wild Eight's `Player.byte`: where the player stands, the skills by name, then the slots of
//! the backpack.

use super::super::fields::{Builder, Checksum, Kind};
use super::super::uprops::spaced;
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "The Wild Eight player";
const SKILLS_AT: usize = 28;
/// What a slot is known to hold.
const STACK: i64 = 100;
/// The highest level of the skills that have more than one.
const LEVELS: [(&str, i64); 11] = [
    ("DamageModifier", 4),
    ("Armor", 4),
    ("Backpack", 5),
    ("Speed", 4),
    ("AttackSpeed", 4),
    ("BleedingResistence", 4),
    ("SprintStamina", 4),
    ("CritModifier", 4),
    ("StaminaSpeedup", 4),
    ("CritChance", 4),
    ("StunningResistence", 4),
];

pub fn looks(d: &[u8]) -> bool {
    d.get(SKILLS_AT..SKILLS_AT + 13).is_some_and(|s| s[0] < 64 && s[1..4] == [0; 3] && &s[4..10] == b"\x05Build" && s[11..13] == [0; 2])
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| ODD.into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    let mut w = Walk { d, at: SKILLS_AT };
    for _ in 0..w.u32()? {
        let id = w.net_text()?;
        let at = w.at;
        let now = i64::from(w.u32()?);
        let most = LEVELS.iter().find(|(name, _)| *name == id).map_or(1, |(_, most)| *most);
        let name = spaced(&id.replace("Resistence", "Resistance"));
        b.ranged(&["Skills", &name, "Level"], at, Kind::I32, 0, most.max(now));
    }
    w.take(9)?;
    for i in 1..=w.u32()? {
        if w.u8()? == 0 {
            continue;
        }
        let name = spaced(w.net_text()?);
        let at = w.at;
        let now = i64::from(w.u32()?);
        w.take(4)?;
        let path = ["Backpack", &format!("{i}. {name}"), tx("Count")];
        // Tools and clothes take a slot each.
        if now > 1 {
            b.ranged(&path, at, Kind::I32, 1, STACK.max(now));
        } else {
            b.info(&path, now);
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SKILLS_AT];
        d.extend(b"\x02\0\0\0\x05Build\x01\0\0\0\x08Backpack\x02\0\0\0");
        d.extend([0; 9]);
        d.extend(b"\x03\0\0\0\x01\x05Stone\x50\0\0\0\0\0\xc8\x42\0\x01\x06IceAxe\x01\0\0\0\0\0\x16\x43rest");
        d
    }

    #[test]
    fn skills_and_stacks() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Backpack"]["1. Stone"]["Count"], 80);
        assert_eq!(doc.view["Backpack"]["3. Ice Axe"]["Count"], 1);
        doc.set("/Backpack/1. Stone/Count", 100.into()).unwrap();
        doc.set("/Skills/Backpack/Level", 5.into()).unwrap();
        assert!(doc.set("/Skills/Build/Level", 2.into()).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Backpack"]["1. Stone"]["Count"], &back.view["Skills"]["Backpack"]["Level"]), (&100.into(), &5.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Player.byte", &sample(), 30);
    }
}
