//! Carmageddon II's `SAVEDGAMES.ARS`: every saved game one after the other, with the driver, the
//! car, the credits and the car's upgrades.

use super::super::bytes::{le32, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Carmageddon II save";
const RECORD: usize = 808;
const MARK: u32 = 0x1234_5678;
const DRIVER: usize = 4;
const CAR: usize = 0x12;
const CREDITS: usize = 0x204;
const SKILL: usize = 0x208;
const FINISHED: usize = 0x20C;
const CARS: usize = 0x210;
const GROUP: usize = 0x308;
/// Armour, power and offensive: what is fitted, then the slots there are.
const UPGRADES: usize = 0x310;
const SLOTS: usize = 0x31C;
/// The game never has more slots than this for one of the three.
const MOST_SLOTS: u32 = 30;
/// The highest in public saves.
const MOST_CREDITS: i64 = 6_603_230;

fn text(d: &[u8]) -> Option<&str> {
    let end = memchr::memchr(0, d)?;
    std::str::from_utf8(&d[..end]).ok().filter(|t| !t.is_empty() && !t.contains(char::is_control))
}

fn sound(r: &[u8]) -> bool {
    le32(r, 0) == MARK
        && text(&r[DRIVER..CAR]).is_some()
        && text(&r[CAR..CAR + 0x20]).is_some_and(|car| car.to_ascii_uppercase().ends_with(".TXT"))
        && le32(r, SKILL) <= 2
        && le32(r, FINISHED) <= 1
        && le32(r, CARS) <= 60
        && (0..3).all(|i| le32(r, UPGRADES + 4 * i) <= MOST_SLOTS && le32(r, SLOTS + 4 * i) <= MOST_SLOTS)
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0) == Some(MARK) && d.len() % RECORD == 0 && d.chunks_exact(RECORD).all(sound)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    looks(d).then_some(()).ok_or(ODD)?;
    let mut b = Builder::new(d);
    for (i, r) in d.chunks_exact(RECORD).enumerate() {
        let at = i * RECORD;
        let save = format!("Save {}", i + 1);
        let car = text(&r[CAR..CAR + 0x20]).unwrap_or_default();
        b.info(&["Saves", &save, "Driver"], text(&r[DRIVER..CAR]).unwrap_or_default());
        b.info(&["Saves", &save, "Car"], car.split('.').next().unwrap_or_default().to_uppercase());
        b.info(&["Saves", &save, "Race group"], u64::from(le32(r, GROUP)) + 1);
        b.ranged(&["Saves", &save, "Credits"], at + CREDITS, Kind::U32, 0, MOST_CREDITS.max(le32(r, CREDITS).into()));
        for (k, name) in ["Armor", "Power", "Offensive"].into_iter().enumerate() {
            let fitted = le32(r, UPGRADES + 4 * k);
            b.ranged(&["Saves", &save, name], at + UPGRADES + 4 * k, Kind::U32, 0, le32(r, SLOTS + 4 * k).max(fitted).into());
        }
        b.tick(&["Saves", &save, tx("Game completed")], at + FINISHED, Kind::U32, 0);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::super::super::bytes::put32;
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 2 * RECORD];
        for r in d.chunks_exact_mut(RECORD) {
            put32(r, 0, MARK);
            r[DRIVER..DRIVER + 3].copy_from_slice(b"MAX");
            r[CAR..CAR + 10].copy_from_slice(b"EAGLE3.TXT");
            for (at, v) in [(CREDITS, 127_900), (CARS, 1), (GROUP, 1), (UPGRADES, 2), (SLOTS, 7), (SLOTS + 4, 7)] {
                put32(r, at, v);
            }
        }
        d
    }

    #[test]
    fn every_saved_game_changes_on_its_own() {
        let d = sample();
        assert!(looks(&d) && !looks(&d[..RECORD + 1]) && !looks(&[]));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Saves"]["Save 1"]["Car"], "EAGLE3");
        doc.set("/Saves/Save 2/Credits", 6_603_230.into()).unwrap();
        doc.set("/Saves/Save 2/Armor", 7.into()).unwrap();
        assert!(doc.set("/Saves/Save 2/Offensive", 1.into()).is_err());
        doc.set("/Saves/Save 1/Game completed", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(le32(&out, CREDITS), 127_900);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVEDGAMES.ARS", &sample(), 30);
    }
}
