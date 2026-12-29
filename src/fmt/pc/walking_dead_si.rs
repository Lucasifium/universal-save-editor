//! The Walking Dead: Survival Instinct's `CAREER`: records of a fixed size. A slot of the
//! inventory is a count (rounds, for a gun), the item's shown name, its class and its file.

use super::super::bytes::{le32, u32_at};
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::super::uprops::spaced;
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "The Walking Dead: Survival Instinct career";
/// What the level's name is cut to, and where the count, class and file of an item are.
const TEXT: usize = 64;
const CLASS: usize = 4 + TEXT;
const FILE: usize = CLASS + TEXT;
const MOST: i64 = 99;
/// The classes of what is counted: things that are used up, and guns with their rounds.
const COUNTED: [&[u8]; 3] = [b"CItemBase", b"CRangeWeapon", b"CCrossbow"];
const NAMES: [(&str, &str); 15] = [
    ("rifle_semi", "Semi-automatic rifle"),
    ("rifle_bolt", "Bolt-action rifle"),
    ("rifle_silencer", "Silenced rifle"),
    ("shotgun_semi", "Semi-automatic shotgun"),
    ("shotgun_pump", "Pump-action shotgun"),
    ("pistol_silencer", "Silenced pistol"),
    ("pistol_semi_merle", "High-powered pistol"),
    ("pistol_semi_daryl", "Rapid-fire pistol"),
    ("pistol_revolver", "Revolver"),
    ("crossbow", "Crossbow"),
    ("road_flare", "Flare"),
    ("glass_bottle", "Glass bottle"),
    ("medkit", "MRE"),
    ("gas", "Fuel"),
    ("grenade", "Grenade"),
];

/// The text at `at`, up to its zero.
fn text(d: &[u8], at: usize) -> Option<&str> {
    let part = d.get(at..at + TEXT)?;
    std::str::from_utf8(part.split(|c| *c == 0).next()?).ok()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 0x200
        && le32(d, 0) == 24
        && le32(d, 4) as usize == d.len()
        && le32(d, 12) as usize == d.len() - 48
        && text(d, 0x30).is_some_and(|t| t.starts_with("WP_") && t.ends_with(".lvl"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    let mut seen = vec![];
    // The records are four bytes apart at least; the class says where one is.
    for at in (0..d.len().saturating_sub(FILE + TEXT)).step_by(4) {
        let class = &d[at + CLASS..];
        if class[0] != b'C' || !COUNTED.iter().any(|c| class.starts_with(c) && class[c.len()] == 0) {
            continue;
        }
        let Some(file) = text(d, at + FILE).and_then(|f| f.strip_suffix(".cit")) else { continue };
        let id = file.rsplit('\\').next().unwrap_or(file);
        let name = NAMES.iter().find(|(i, _)| *i == id).map_or_else(|| spaced(id), |(_, n)| n.to_string());
        let now = u32_at(d, at).unwrap_or(0) as i32;
        if now > 0 {
            b.ranged(&["Items", &unique(&mut seen, &name), tx("Count")], at, Kind::I32, 1, MOST.max(now.into()));
        }
    }
    if b.is_empty() {
        return Err(ODD.into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x200];
        d[0x30..0x3A].copy_from_slice(b"WP_01.lvl\0");
        for (n, class, file) in [(8, &b"CItemBase"[..], &br"items\restorative\medkit.cit"[..]), (1, b"CMeleeWeapon", br"weapon\melee\axe_2h.cit"), (40, b"CRangeWeapon", br"weapon\range\rifle_bolt.cit"), (3, b"CItemBase", br"items\restorative\medkit.cit")] {
            let at = d.len();
            d.resize(at + 0x144, 0);
            d[at] = n;
            d[at + CLASS..][..class.len()].copy_from_slice(class);
            d[at + FILE..][..file.len()].copy_from_slice(file);
        }
        let len = d.len() as u32;
        d[..4].copy_from_slice(&24u32.to_le_bytes());
        d[4..8].copy_from_slice(&len.to_le_bytes());
        d[12..16].copy_from_slice(&(len - 48).to_le_bytes());
        d
    }

    #[test]
    fn items_and_rounds() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let items = doc.view["Items"].as_object().unwrap();
        assert_eq!(items.keys().map(String::as_str).collect::<Vec<_>>(), ["MRE", "Bolt-action rifle", "MRE (2)"]);
        doc.set("/Items/MRE (2)/Count", 99.into()).unwrap();
        assert!(doc.set("/Items/MRE/Count", 100.into()).is_err());
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!((&back.view["Items"]["MRE"]["Count"], &back.view["Items"]["MRE (2)"]["Count"]), (&8.into(), &99.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CAREER", &sample(), 30);
    }
}
