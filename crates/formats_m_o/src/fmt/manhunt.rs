//! Manhunt (2003) saves (`MANHUNT0.SAV`): the scene reached, what was carried into every scene so
//! far, then every changed object of the running scene, each closed by the same made-up word. The
//! player is one of them. Behind the objects stand the four places once more, with what is
//! carried at the save point: other amounts than at the scene's start. There is no checksum.

use super::bytes::i32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Manhunt save";
const SIZE: usize = 69_620;
const HEAD: [u8; 8] = [0, 0, 0, 0, 130, 0, 0, 0];
/// The last two numbers of the table every save ends with.
const TAIL: [u8; 8] = [0x15, 0x27, 0, 0, 0x16, 0x27, 0, 0];

const REACHED: usize = 0x90;
const SCENES: usize = 20;
/// What is carried into the first scene, and from one scene to the next. Each has four places.
const CARRIED: usize = 0x120;
const PER_SCENE: usize = 0xb0;
/// The four places as they are at the save point.
const NOW: usize = 0xe998;
const PLACE: usize = 28;
const AMMO: usize = 24;

const WORD: &[u8] = b"wibble\0";
/// From the player's name to that word and to the health.
const TO_WORD: usize = 0x2c;
const TO_HEALTH: usize = 0x34;

const GUNS: [(&str, &str); 11] = [
    ("Nail_Gun_(CT)", tx("Nail gun")),
    ("Tranq_Rifle_(CT)", tx("Tranquilizer rifle")),
    ("6Shooter_(CT)", "Revolver"),
    ("SawnOff_Shotgun_(CT)", "Sawed-off shotgun"),
    ("Shotgun_(CT)", "Shotgun"),
    ("Glock_(CT)", "Glock"),
    ("Desert_Eagle_(CT)", "Desert Eagle"),
    ("Uzi_(CT)", "Uzi"),
    ("C_Commando_(CT)", tx("Colt Commando")),
    ("Sniper_Rifle_(CT)", "Sniper rifle"),
    ("Chainsaw_Player_(CT)", "Chainsaw"),
];

fn player(d: &[u8]) -> Option<usize> {
    let mut found = memchr::memmem::find_iter(d, b"player\0").filter(|at| d.get(at + TO_WORD..).is_some_and(|d| d.starts_with(WORD)));
    let at = found.next()?;
    (found.next().is_none() && (1..=100).contains(&i32_at(d, at + TO_HEALTH)?)).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(&HEAD) && d.ends_with(&TAIL) && player(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let me = player(d).ok_or(problem!(NoPlayer, "The player isn't in this Manhunt save"))?;
    let reached = i32_at(d, REACHED).and_then(|n| usize::try_from(n).ok()).filter(|n| *n < SCENES).ok_or(problem!(Missing, "The scene isn't in this Manhunt save"))?;
    let mut b = Builder::new(d);
    b.info(&["Player", tx("Scene")], reached as u64 + 1);
    b.ranged(&["Player", "Health"], me + TO_HEALTH, Kind::I32, 1, 100);
    let rows = (0..=reached).map(|scene| (format!("{} {}", crate::i18n::tr("Scene"), scene + 1), CARRIED + scene * PER_SCENE));
    for (row, table) in rows.chain([(crate::i18n::tr("Now").to_string(), NOW)]) {
        for (place, label, ammo) in [(0, tx("Large gun"), tx("Large gun ammo")), (1, tx("Small gun"), tx("Small gun ammo"))] {
            let at = table + place * PLACE;
            let name = d[at..at + AMMO].split(|&c| c == 0).next().unwrap_or_default();
            let Some((_, gun)) = GUNS.iter().find(|(known, _)| known.as_bytes() == name) else { continue };
            if i32_at(d, at + AMMO).is_some_and(|n| n >= 0) {
                b.info(&["Weapons", &row, label], crate::i18n::tr(gun));
                b.ranged(&["Weapons", &row, ammo], at + AMMO, Kind::I32, 0, OPEN);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        let mut put = |at: usize, v: &[u8]| d[at..at + v.len()].copy_from_slice(v);
        put(0, &HEAD);
        put(SIZE - 8, &TAIL);
        put(REACHED, &[2]);
        for (scene, place, name, ammo) in [(1, 0, "W_B_Bat_(CT)", -1i32), (2, 0, "Shotgun_(CT)", 15), (2, 1, "6Shooter_(CT)", 31), (2, 2, "Shard_(CT)", -1), (3, 0, "Shotgun_(CT)", 62)] {
            let at = CARRIED + scene * PER_SCENE + place * PLACE;
            put(at, name.as_bytes());
            put(at + AMMO, &ammo.to_le_bytes());
        }
        put(0x1800, b"player\0gplayer\0");
        put(0x1808 + TO_WORD, WORD);
        put(0x1808 + TO_HEALTH, &[40]);
        d
    }

    #[test]
    fn health_and_ammo_can_be_changed() {
        let d = sample();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"], serde_json::json!({ "Scene": 3, "Health": 40 }));
        // A scene that hasn't been reached isn't listed, and neither is one without a gun.
        assert_eq!(doc.view["Weapons"], serde_json::json!({ "Scene 3": { "Large gun": "Shotgun", "Large gun ammo": 15, "Small gun": "Revolver", "Small gun ammo": 31 } }));
        doc.set("/Player/Health", 100.into()).unwrap();
        doc.set("/Weapons/Scene 3/Small gun ammo", 36.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let changed: Vec<_> = (0..SIZE).filter(|&at| out[at] != d[at]).collect();
        assert_eq!(changed, [CARRIED + 2 * PER_SCENE + PLACE + AMMO, 0x1808 + TO_HEALTH]);
    }

    #[test]
    fn the_guns_at_the_save_point_are_listed_too() {
        let mut d = sample();
        d[NOW + PLACE..NOW + PLACE + 13].copy_from_slice(b"6Shooter_(CT)");
        d[NOW + PLACE + AMMO] = 20;
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.view["Weapons"]["Now"], serde_json::json!({ "Small gun": "Revolver", "Small gun ammo": 20 }));
        doc.set("/Weapons/Now/Small gun ammo", 36.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[NOW + PLACE + AMMO], 36);
        assert_eq!(out[CARRIED + 2 * PER_SCENE + PLACE + AMMO], 31);
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut d = sample();
        assert!(!looks(&d[..SIZE - 1]) && !looks(&[]));
        d[0x1808 + TO_HEALTH] = 0;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("MANHUNT0.SAV", &sample(), 20);
    }
}
