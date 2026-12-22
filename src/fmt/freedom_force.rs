//! Freedom Force saves (`<name>.dat`): numbered parts in pages of 1 KB. The part
//! `_CampaignData` holds one record of 822 bytes for each hero, `sCDef`, with the names of the
//! ten powers, the level bought for each, the character points left to spend and the
//! experience. Later in the file comes a second set of the same records, which is changed
//! along with the first. The layout was worked out from public saves.

use super::fields::{Builder, Checksum, Kind};
use super::find_bytes;
use crate::tree::TreeDoc;

pub const KIND: &str = "Freedom Force save";
/// The start of a record: its type, and the version and flags every hero has.
const MARK: &[u8] = b"sCDef\x0c\0\0\0\x21\x03\0\0";
const CLASS: &[u8] = b"CGenericHero\0";
/// Places in a record, from the mark.
const POWERS: usize = 454;
const LEVELS: usize = 754;
const HERO: usize = 767;
const POINTS: usize = 797;
const EXPERIENCE: usize = 801;
const RECORD: usize = 814;

const HEROES: [(&str, &str); 17] = [
    ("minute_man", "Minuteman"),
    ("mentor", "Mentor"),
    ("el_diablo", "El Diablo"),
    ("man_o_war", "Man O' War"),
    ("the_ant", "The Ant"),
    ("man_bot", "Man-Bot"),
    ("microwave", "Microwave"),
    ("alchemiss", "Alchemiss"),
    ("liberty_lad", "Liberty Lad"),
    ("bullet", "Bullet"),
    ("eve", "Eve"),
    ("sea_urchin", "Sea Urchin"),
    ("law", "Law"),
    ("order", "Order"),
    ("blackbird", "Blackbird"),
    ("supercollider", "Supercollider"),
    ("ironox", "Iron Ox"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[0xAD, 0xDB, 0xDE, 0xFA]) && find_bytes(d, b"_CampaignData\0").is_some()
}

fn text(d: &[u8]) -> Option<&str> {
    let end = d.iter().position(|c| *c == 0)?;
    std::str::from_utf8(&d[..end]).ok().filter(|s| s.chars().all(|c| !c.is_control()))
}

/// Every hero record from the campaign part on: where it is and the game's name for the hero.
fn records(d: &[u8]) -> Vec<(usize, &str)> {
    let mut out = vec![];
    let Some(mut from) = find_bytes(d, b"_CampaignData\0") else { return out };
    while let Some(i) = find_bytes(&d[from..], MARK) {
        let at = from + i;
        from = at + 1;
        let whole = d.get(at..at + RECORD).filter(|r| r[HERO..].starts_with(CLASS));
        if let Some(name) = whole.and_then(|r| text(&r[MARK.len()..MARK.len() + 32])) {
            out.push((at, name));
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Freedom Force save".into());
    }
    let all = records(d);
    let mut b = Builder::new(d);
    let (mut heroes, mut powers) = (0, 0);
    for (id, name) in HEROES {
        let mut mine = all.iter().filter(|r| r.1 == id).map(|r| r.0);
        let Some(at) = mine.next() else { continue };
        let copies: Vec<usize> = mine.collect();
        let row = heroes.to_string();
        b.info(&["Heroes", &row, "Hero"], name);
        for (label, off) in [("Experience", EXPERIENCE), ("Character points", POINTS)] {
            let path = ["Heroes", &row, label];
            b.ranged(&path, at + off, Kind::U16, 0, 32_767);
            for c in &copies {
                b.mirror(&path, c + off);
            }
        }
        heroes += 1;
        for i in 0..10 {
            let Some(full) = text(&d[at + POWERS + i * 30..at + POWERS + (i + 1) * 30]).filter(|t| !t.is_empty()) else { continue };
            // The names start with the game's own short name for the hero, in small letters.
            let short = full.find(|c: char| c.is_ascii_uppercase()).map_or(full, |i| &full[i..]);
            let row = powers.to_string();
            b.info(&["Powers", &row, "Power"], format!("{name}: {short}"));
            let path = ["Powers", &row, "Level"];
            b.ranged(&path, at + LEVELS + i, Kind::U8, 0, 5);
            for c in &copies {
                b.mirror(&path, c + LEVELS + i);
            }
            powers += 1;
        }
    }
    if heroes == 0 {
        return Err("no heroes in this save".into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made() -> Vec<u8> {
        let person = |xp: u16, id: &str| {
            let mut r = [MARK, id.as_bytes()].concat();
            r.resize(822, 0);
            r[POWERS..POWERS + 9].copy_from_slice(b"eve Arrow");
            r[POWERS + 150..POWERS + 158].copy_from_slice(b"eve Kiss");
            r[LEVELS] = 3;
            r[HERO..HERO + CLASS.len()].copy_from_slice(CLASS);
            r[EXPERIENCE..EXPERIENCE + 2].copy_from_slice(&xp.to_le_bytes());
            r
        };
        let mut d = vec![0xAD, 0xDB, 0xDE, 0xFA];
        d.resize(4096, 0);
        d.extend(b"_CampaignData\0HDR4");
        d.extend([person(700, "eve"), person(5, "villain"), person(9, "law"), b"rest".to_vec(), person(500, "eve"), person(9, "law")].concat());
        d
    }

    #[test]
    fn both_sets_change() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Heroes/0/Hero").unwrap(), "Eve");
        assert_eq!(doc.view.pointer("/Heroes/1/Hero").unwrap(), "Law");
        assert_eq!(doc.view.pointer("/Heroes/0/Experience").unwrap(), 700);
        assert_eq!(doc.view.pointer("/Powers/1/Power").unwrap(), "Eve: Kiss");
        doc.set("/Heroes/0/Experience", 3000.into()).unwrap();
        doc.set("/Heroes/0/Character points", 400.into()).unwrap();
        doc.set("/Powers/1/Level", 5.into()).unwrap();
        assert!(doc.set("/Powers/1/Level", 6.into()).is_err());
        let out = doc.to_bytes().unwrap();
        for (at, _) in records(&out).iter().filter(|r| r.1 == "eve") {
            assert_eq!(out[at + EXPERIENCE..at + EXPERIENCE + 2], 3000u16.to_le_bytes());
            assert_eq!(out[at + POINTS..at + POINTS + 2], 400u16.to_le_bytes());
            assert_eq!(out[at + LEVELS..at + LEVELS + 10], [3, 0, 0, 0, 0, 5, 0, 0, 0, 0]);
        }
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 10);
    }

    #[test]
    fn damage_is_refused() {
        let d = made();
        for i in (0..d.len()).step_by(7) {
            let _ = parse(&d[..i]);
        }
        assert!(parse(&d[..4200]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }
}
