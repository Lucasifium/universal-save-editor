//! Ground Control and Dark Conspiracy saves (`MISSION<N>.sav`): the state before each mission,
//! scrambled with a key that starts from the file's size. Inside are the missions played so far
//! and the squads, each with a record of every mission it fought in.

use super::bytes::{put32, u32_at};
use super::fields::{Builder, Checksum, Kind, unique, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Ground Control save";
pub const KIND_DC: &str = "Ground Control: Dark Conspiracy save";

const KEY: u32 = 0x81E7_C3A5;
const VERSION: [u8; 2] = [0x31, 0x01];
const SMALLEST: usize = 40;
const LARGEST: usize = 1 << 20;
const MOST_MISSIONS: usize = 60;
const MOST_SQUADS: usize = 100;
const LONGEST_NAME: usize = 64;
/// What a mission's record holds after the experience.
const COUNTS: usize = 11 * 4;
const MOST: i64 = OPEN;
/// The first mission of Dark Conspiracy starts with more squads than any other first mission.
const FEW_SQUADS: usize = 4;

const UNITS: [(&str, &str); 42] = [
    ("MARINE", "Marines"),
    ("JAEGER", "Jaegers"),
    ("SCOUTTERRADYNE", "Scout terradynes"),
    ("LIGHTTERRADYNE", "Light terradynes"),
    ("MEDIUMTERRADYNE", "Medium terradynes"),
    ("HEAVYTERRADYNE", "Heavy terradynes"),
    ("ARTILLERYTERRADYNE", "Artillery terradynes"),
    ("ROCKETTERRADYNE", "Rocket terradynes"),
    ("AATERRADYNE", "Anti-air terradynes"),
    ("LIGHTAERODYNE", "Light aerodynes"),
    ("FIGHTERAERODYNE", "Fighter aerodynes"),
    ("ATTACKAERODYNE", "Attack aerodynes"),
    ("BOMBERAERODYNE", "Bomber aerodynes"),
    ("CRUSADER", "Crusaders"),
    ("TEMPLAR", "Templars"),
    ("SCOUTHOVERDYNE", "Scout hoverdynes"),
    ("LIGHTHOVERDYNE", "Light hoverdynes"),
    ("MEDIUMHOVERDYNE", "Medium hoverdynes"),
    ("HEAVYHOVERDYNE", "Heavy hoverdynes"),
    ("ARTILLERYHOVERDYNE", "Artillery hoverdynes"),
    ("BEAMHOVERDYNE", "Beam hoverdynes"),
    ("DRONEHOVERDYNE", "Drone hoverdynes"),
    ("AAHOVERDYNE", "Anti-air hoverdynes"),
    ("WCLIGHTAERODYNE", "Light aerodynes"),
    ("WCFIGHTERAERODYNE", "Fighter aerodynes"),
    ("WCATTACKAERODYNE", "Attack aerodynes"),
    ("WCBOMBERAERODYNE", "Bomber aerodynes"),
    ("PX_BASIC", "Infantry"),
    ("PX_PLASMAG", "Plasma infantry"),
    ("PX_SNIPER", "Snipers"),
    ("PX_POWERARMOR", "Power armor infantry"),
    ("PX_SCOUTTANK", "Scout tanks"),
    ("PX_LIGHTTANK", "Light tanks"),
    ("PX_MEDIUMTANK", "Medium tanks"),
    ("PX_HEAVYTANK", "Heavy tanks"),
    ("PX_ARTILLERYVEHICLE", "Artillery"),
    ("PX_AAVEHICLE", "Anti-air vehicles"),
    ("PX_PYRODYNE", "Pyrodynes"),
    ("PX_LIGHTAERODYNE", "Light aerodynes"),
    ("PX_FIGHTERAERODYNE", "Fighter aerodynes"),
    ("PX_ATTACKAERODYNE", "Attack aerodynes"),
    ("PX_SWARM", "Swarms"),
];

/// Every whole word XORed with a key that changes from word to word, which both scrambles a save
/// and reads it.
fn turn(d: &[u8]) -> Vec<u8> {
    let size = d.len() as u32;
    let mut key = KEY ^ size;
    let mut out = d.to_vec();
    for at in (0..d.len() / 4).map(|i| 4 * i) {
        put32(&mut out, at, u32_at(d, at).unwrap_or(0) ^ key);
        key = key.rotate_right(key & 31) ^ (size - at as u32);
    }
    out
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn int(&mut self) -> Option<u32> {
        let n = u32_at(self.d, self.at)?;
        self.at += 4;
        Some(n)
    }

    fn count(&mut self, most: usize) -> Option<usize> {
        self.int().map(|n| n as usize).filter(|n| *n <= most)
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let rest = self.d.get(self.at..)?;
        let len = memchr::memchr(0, &rest[..rest.len().min(LONGEST_NAME)])?;
        self.at += len + 1;
        rest[..len].iter().all(|c| *c >= b' ').then_some(&rest[..len])
    }
}

struct Squad {
    name: String,
    unit: String,
    /// The missions it fought in, and where the experience it got in each stands.
    fought: Vec<(String, usize)>,
}

fn show(text: &[u8]) -> String {
    text.iter().map(|c| char::from(*c)).collect()
}

fn squads(d: &[u8]) -> Option<(Vec<Squad>, bool)> {
    if !d.starts_with(&VERSION) {
        return None;
    }
    let mut r = Reader { d, at: 2 };
    let played = r.count(MOST_MISSIONS)?;
    for _ in 0..played {
        r.text()?;
    }
    let mut out: Vec<Squad> = vec![];
    for _ in 0..r.count(MOST_SQUADS)? {
        let name = show(r.text()?);
        r.int()?;
        let unit = show(r.text()?);
        // The weapon and equipment it took into each mission, with the unit they are for.
        for _ in 0..3 * r.count(MOST_MISSIONS)? {
            r.text()?;
        }
        let mut fought = vec![];
        for _ in 0..r.count(MOST_MISSIONS)? {
            let mission = show(r.text()?);
            f32::from_bits(u32_at(d, r.at)?).is_finite().then_some(())?;
            fought.push((mission, r.at));
            r.at += 4 + COUNTS;
        }
        out.push(Squad { name, unit, fought });
    }
    (r.at <= d.len()).then_some(())?;
    let own = |m: &str| m.strip_prefix('M').is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
    let conspiracy = out.iter().any(|s| s.unit.starts_with("PX_") || s.fought.iter().any(|f| own(&f.0))) || played == 0 && out.len() > FEW_SQUADS;
    Some((out, conspiracy))
}

pub fn looks(d: &[u8]) -> bool {
    (SMALLEST..=LARGEST).contains(&d.len()) && u32_at(d, 0).is_some_and(|n| (n ^ KEY ^ d.len() as u32).to_le_bytes().starts_with(&VERSION))
}

fn put(_: &[u8], inner: &[u8]) -> Vec<u8> {
    turn(inner)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = turn(d);
    let (squads, conspiracy) = squads(&inner).ok_or(problem!(Missing, "no squads"))?;
    let mut b = Builder::new(&inner);
    let mut seen = vec![];
    for s in squads {
        let Some((_, at)) = s.fought.last() else { continue };
        let row = unique(&mut seen, &s.name);
        let unit = s.unit.trim_end_matches("_B").trim_end_matches("_A");
        b.info(&["Squads", &row, "Unit"], UNITS.iter().find(|u| u.0 == unit).map_or(unit, |u| u.1));
        b.info(&["Squads", &row, "Missions"], s.fought.len());
        b.ranged(&["Squads", &row, "Experience"], *at, Kind::F32, 0, MOST);
    }
    if b.is_empty() {
        return Err(problem!(Missing, "no squad has fought yet").into());
    }
    b.inside(d, put);
    Ok(b.finish(if conspiracy { KIND_DC } else { KIND }, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn squad(name: &str, unit: &str, fought: &[(&str, f32)]) -> Vec<u8> {
        let text = |s: &str| [s.as_bytes(), b"\0"].concat();
        let mut d = [text(name), vec![0; 4], text(unit), 1u32.to_le_bytes().to_vec(), text(unit), text("HE ROUNDS"), text("SE_HEALTH2")].concat();
        d.extend((fought.len() as u32).to_le_bytes());
        for (mission, n) in fought {
            d.extend(text(mission));
            d.extend(n.to_le_bytes());
            d.extend([1; COUNTS]);
        }
        d
    }

    fn save(squads: &[Vec<u8>]) -> Vec<u8> {
        let mut d = [&VERSION[..], &1u32.to_le_bytes(), b"__MISSION1\0", &(squads.len() as u32).to_le_bytes()].concat();
        d.extend(squads.concat());
        d.extend([0; 21]);
        turn(&d)
    }

    #[test]
    fn scrambles_as_the_game_does() {
        for n in [40, 41, 42, 43] {
            let plain: Vec<u8> = (0..n).collect();
            let turned = turn(&plain);
            assert_eq!(turned[..4], (0x0302_0100 ^ KEY ^ u32::from(n)).to_le_bytes());
            assert_eq!(turned[usize::from(n) / 4 * 4..], plain[usize::from(n) / 4 * 4..]);
            assert_eq!(turn(&turned), plain);
        }
    }

    #[test]
    fn changes_experience() {
        let d = save(&[squad("Lucky Seven", "MARINE_B", &[("MISSION1", 2.5), ("MISSION2", 1.5)]), squad("New", "JAEGER_B", &[])]);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        crate::edit_fuzz::edits_hold("sample", &d, 30);
        assert_eq!(doc.view["Squads"], json!({"Lucky Seven": {"Unit": "Marines", "Missions": 2, "Experience": 1.5}}));
        doc.set("/Squads/Lucky Seven/Experience", json!(200)).unwrap();
        assert!(doc.set("/Squads/Lucky Seven/Experience", json!(-1)).is_err());
        let new = doc.to_bytes().unwrap();
        assert_eq!(new, save(&[squad("Lucky Seven", "MARINE_B", &[("MISSION1", 2.5), ("MISSION2", 200.0)]), squad("New", "JAEGER_B", &[])]));
        let dc = save(&[squad("Nike's Wings", "PX_SNIPER_B", &[("M5", 75.0)])]);
        assert_eq!(parse(&dc).unwrap().kind_name, KIND_DC);
    }

    #[test]
    fn leaves_other_files_alone() {
        let plain = turn(&save(&[squad("Lucky Seven", "MARINE_B", &[("MISSION1", 2.5)])]));
        for n in SMALLEST..plain.len() - 21 {
            let cut = turn(&plain[..n]);
            assert!(looks(&cut) && parse(&cut).is_err(), "{n}");
        }
        assert!(!looks(&plain));
    }
}
