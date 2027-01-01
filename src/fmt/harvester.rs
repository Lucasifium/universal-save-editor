//! Harvester (`SAVE.0` to `SAVE.29`): timers, then every story flag and every object by name.
//! An object has a name, a place on the screen, what it is worth to others, the room it is in and
//! two yes or no bytes, the first for whether it's there. What the player carries is in the room
//! `INVENTORY`.

use super::bytes::le32_or_0;
use super::fields::{unique, Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Harvester save";
const ROOM: &[u8] = b"\x0a\0\0\0INVENTORY\0";

/// Objects whose own name says little.
const NAMES: [(&str, &str); 44] = [
    ("BARCASH200", tx("Bar cash, $200")),
    ("BARCASHFIVE", tx("Bar cash, $5")),
    ("BARKEY", tx("Bar key")),
    ("BAT", tx("Baseball bat")),
    ("BOLTCLTH", tx("Bolt of cloth")),
    ("BOYLES_BUTTON", tx("Boyle's button")),
    ("BROOMKEY", tx("Broom closet key")),
    ("BURNTFLYER", tx("Burnt flyer")),
    ("CAKEMAIN", tx("Cake")),
    ("CASKET_PHOTO", tx("Casket photo")),
    ("CHECKBOOK_PHOTOCOPY", tx("Checkbook photocopy")),
    ("CHESSKEY", tx("Chess key")),
    ("CHUNK_O_MEAT", tx("Chunk of meat")),
    ("CHUNK_O_MEAT2", tx("Chunk of meat")),
    ("COMPLETED_LODGE_APPLICATION", tx("Completed lodge application")),
    ("FIREAXE", tx("Fire axe")),
    ("FLATHEAD", tx("Flathead screwdriver")),
    ("GASCAN", tx("Gas can")),
    ("GOOJF_CARD", tx("Get out of jail free card")),
    ("INV_MAG", tx("Magazine to read")),
    ("INV_TAPE", tx("Tape")),
    ("K_PURSE", tx("Karin's purse")),
    ("LEDGER2", tx("Ledger")),
    ("LITERFLUID", tx("Lighter fluid")),
    ("LODGE_APPLICATION", tx("Lodge application")),
    ("MANKEY", tx("Manhole key")),
    ("MEAT_PERMISSION", tx("Meat permission slip")),
    ("MEAT_PERMISSION0", tx("Meat permission slip")),
    ("MRJ_PHILIPS", tx("Phillips screwdriver")),
    ("NAILGUN", tx("Nail gun")),
    ("NOTE_PHOTOCOPY", tx("Note photocopy")),
    ("PC_PEN", tx("Pen")),
    ("PHOTO_OF_WHALEY_HERRILL", tx("Photo of Whaley Herrill")),
    ("POOLSTICK", tx("Pool cue")),
    ("REWARD_MONEY", tx("Reward money")),
    ("SHOTSHELL", "Shotgun shells"),
    ("STAG_PLANK1", tx("Stage plank")),
    ("ST_ASPRIN", tx("Aspirin")),
    ("ST_COUGHM", tx("Cough medicine")),
    ("ST_TAMPON", tx("Tampons")),
    ("ST_VITAMN", tx("Vitamins")),
    ("WATERGLASEMP", tx("Empty water glass")),
    ("WED_MATCHES", tx("Wedding matches")),
    ("WEEDKILLER", tx("Weed killer")),
];

pub fn looks(d: &[u8]) -> bool {
    (0x4000..0x40000).contains(&d.len()) && (1..=3).contains(&le32_or_0(d, 0)) && find(d, b"INV_STAT1\0").is_some() && find(d, ROOM).is_some()
}

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    d.windows(what.len()).position(|w| w == what)
}

/// The name of the object that ends right before its room, and where its first yes or no stands.
fn object(d: &[u8], room: usize) -> Option<(&str, usize)> {
    let end = room.checked_sub(12)?;
    let flag = room + ROOM.len();
    let name = (2..48).find_map(|len| {
        let from = end.checked_sub(len)?;
        (le32_or_0(d, from.checked_sub(4)?) as usize == len).then(|| &d[from..end])
    })?;
    let name = std::str::from_utf8(name.strip_suffix(&[0])?).ok()?;
    let plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_graphic());
    (plain && d.get(flag..flag + 2)?.iter().all(|f| *f < 2)).then_some((name, flag))
}

fn label(name: &str) -> String {
    if let Some((_, label)) = NAMES.iter().find(|n| n.0 == name) {
        return (*label).to_owned();
    }
    let name = name.replace(['_', '-'], " ").to_lowercase();
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    let (mut at, mut seen) = (0, vec![]);
    while let Some(room) = find(&d[at..], ROOM).map(|i| at + i) {
        at = room + ROOM.len();
        let Some((name, flag)) = object(d, room) else { continue };
        // The parts of the inventory's own picture, and of the pipe puzzle.
        if ["INV_EXIT", "INV_STAT", "SUPLY", "SUPPLY"].iter().any(|p| name.starts_with(p)) {
            continue;
        }
        b.tick(&["Items", &unique(&mut seen, &label(name)), "Carried"], flag, Kind::U8, 0);
    }
    if b.is_empty() {
        return Err(problem!(Missing, "no carried items in this save").into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let text = |t: &str| [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), &[0]].concat();
        let mut d = [1u32, 1, 0, 0x0501_0700].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        for (name, room, there) in [("INV_STAT1", "INVENTORY", 1), ("QUARTER", "INVENTORY", 0), ("PC_PEN", "INVENTORY", 1), ("PC_BED", "PCROOM", 1)] {
            d.extend(text(name));
            d.extend([73, 0, 0, 0, 115, 0, 0, 0, 2, 0, 0, 0]);
            d.extend(text(room));
            d.extend([there, 1]);
        }
        d.resize(0x4000, 0);
        d
    }

    #[test]
    fn an_item_is_given_back() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"], serde_json::json!({"Quarter": {"Carried": false}, "Pen": {"Carried": true}}));
        doc.set("/Items/Quarter/Carried", true.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE.0", &sample(), 30);
    }
}
