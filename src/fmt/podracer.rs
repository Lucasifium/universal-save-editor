//! Star Wars Episode I: Racer profiles (`<name>.sav`, 84 bytes): a version number, the name, the
//! open races and podracers as bits, Truguts, pit droids and the seven parts of the podracer.
//! The layout is described by the OpenSWE1R tools; the code here is new.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Star Wars Episode I: Racer profile";

const SIZE: usize = 84;
const NAME: std::ops::Range<usize> = 4..36;
const PODRACERS: usize = 0x38;
const TRUGUTS: usize = 0x3C;
const DROIDS: usize = 0x44;
const LEVELS: usize = 0x45;
const HEALTH: usize = 0x4C;

const PILOTS: [&str; 23] = [
    "Anakin Skywalker",
    "Teemto Pagalies",
    "Sebulba",
    "Ratts Tyerell",
    "Aldar Beedo",
    "Mawhonic",
    "Ark 'Bumpy' Roose",
    "Wan Sandage",
    "Mars Guo",
    "Ebe Endocott",
    "Dud Bolt",
    "Gasgano",
    "Clegg Holdfast",
    "Elan Mak",
    "Neva Kee",
    "Bozzie Baranta",
    "Boles Roor",
    "Ody Mandrell",
    "Fud Sang",
    "Ben Quadinaros",
    "Slide Paramita",
    "Toy Dampner",
    "'Bullseye' Navior",
];

/// Each part and what it is called at every level.
const PARTS: [(&str, [&str; 6]); 7] = [
    ("Traction", ["R-20 Repulsorgrip", "R-60 Repulsorgrip", "R-80 Repulsorgrip", "R-100 Repulsorgrip", "R-300 Repulsorgrip", "R-600 Repulsorgrip"]),
    ("Turning", ["Control Linkage", "Control Shift Plate", "Control Vectro-Jet", "Control Coupling", "Control Nozzle", "Control Stabilizer"]),
    ("Acceleration", ["Dual 20 PCX Injector", "44 PCX Injector", "Dual 32 PCX Injector", "Quad 32 PCX Injector", "Quad 44 Injector", "Mag-6 Injector"]),
    ("Top speed", ["Plug 2 Thrust Coil", "Plug 3 Thrust Coil", "Plug 5 Thrust Coil", "Plug 8 Thrust Coil", "Block 5 Thrust Coil", "Block 6 Thrust Coil"]),
    ("Air brake", ["Mark II Air Brake", "Mark III Air Brake", "Mark IV Air Brake", "Mark V Air Brake", "Tri-Jet Air Brake", "Quadrijet Air Brake"]),
    ("Cooling", ["Coolant Radiator", "Stack-3 Radiator", "Stack-6 Radiator", "Rod Coolant Pump", "Dual Coolant Pump", "Turbo Coolant Pump"]),
    ("Repair", ["Single Power Cell", "Dual Power Cell", "Quad Power Cell", "Cluster Power Plug", "Rotary Power Plug", "Cluster 2 Power Plug"]),
];

fn name(d: &[u8]) -> Option<&str> {
    let all = d.get(NAME)?;
    let end = all.iter().position(|b| *b == 0)?;
    let text = std::str::from_utf8(&all[..end]).ok()?;
    let plain = !text.is_empty() && text.bytes().all(|b| (b' '..=b'~').contains(&b));
    (plain && all[end..].iter().all(|b| *b == 0)).then_some(text)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() != SIZE || d[..4] != [3, 0, 1, 0] || d[DROIDS] > 4 || d[LEVELS..HEALTH].iter().any(|l| *l > 5) {
        return None;
    }
    let mut b = Builder::new(d);
    b.info(&["Name"], name(d)?);
    b.ranged(&["Truguts"], TRUGUTS, Kind::I32, 0, 999_999_999)?;
    b.ranged(&["Pit droids"], DROIDS, Kind::U8, 0, 4)?;
    for (i, (part, levels)) in PARTS.iter().enumerate() {
        b.named(&["Parts", part], LEVELS + i, Kind::U8, levels)?;
        b.field(&["Condition", part], HEALTH + i, Kind::U8)?;
    }
    for (i, pilot) in PILOTS.iter().enumerate() {
        b.tick(&["Podracers", pilot], PODRACERS, Kind::U32, i as u32)?;
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..4].copy_from_slice(&[3, 0, 1, 0]);
        d[4..10].copy_from_slice(b"PLAYER");
        d[PODRACERS] = 0b11;
        d[TRUGUTS..TRUGUTS + 4].copy_from_slice(&1500i32.to_le_bytes());
        d[DROIDS] = 1;
        d[HEALTH..HEALTH + 7].fill(255);
        d
    }

    #[test]
    fn changes_money_parts_and_podracers() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!((&doc.view["Truguts"], &doc.view["Parts"]["Traction"]), (&json!(1500), &json!("R-20 Repulsorgrip")));
        assert_eq!((&doc.view["Podracers"]["Teemto Pagalies"], &doc.view["Podracers"]["Sebulba"]), (&json!(true), &json!(false)));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Truguts", json!(27_108)).unwrap();
        doc.set("/Parts/Repair", json!("Cluster 2 Power Plug")).unwrap();
        doc.set("/Podracers/Sebulba", json!(true)).unwrap();
        assert!(doc.set("/Pit droids", json!(5)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!((out[PODRACERS], out[TRUGUTS + 1], out[LEVELS + 6]), (0b111, 0x69, 5));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
    }

    #[test]
    fn leaves_other_files_alone() {
        let mut d = save();
        d[LEVELS] = 6;
        assert!(parse(&d).is_none());
        assert!(parse(&save()[..80]).is_none());
        assert!(parse(&[0; SIZE]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
