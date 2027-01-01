//! Master of Orion (1993), `SAVE1.GAM` to `SAVE7.GAM` of version 1.3: the stars, the ships on their
//! way, the empires, their ship designs, then the state of the galaxy. Places as described by the
//! 1oom project.

use super::fields::{Builder, Checksum, Kind, unique, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Master of Orion save";
const LEN: usize = 59_036;
const STAR: usize = 0xB8;
const EMPIRE: usize = 0x7118;
const EMPIRE_LEN: usize = 0xDD4;
const DESIGNS: usize = 0xC410;
const DESIGN_LEN: usize = 0x44;
const EMPERORS: usize = 0xE1BA;
const EMPEROR_LEN: usize = 15;
const YEAR: usize = 0xE232;
const PLAYERS: usize = 0xE2D2;
const DIFFICULTY_AT: usize = 0xE2D4;
const STARS: usize = 0xE2D6;
const GALAXY: usize = 0xE2D8;
/// What the player last saw of each star's colony: people, bases, factories.
const SEEN: [usize; 3] = [0xE3BA, 0xE492, 0xE56A];

const RACES: [&str; 10] = ["Human", "Mrrshan", "Silicoid", "Sakkra", "Psilon", "Alkari", "Klackon", "Bulrathi", "Meklar", "Darlok"];
const LEVELS: [&str; 5] = ["Simple", "Easy", "Average", "Hard", "Impossible"];
const SIZES: [&str; 4] = ["Small", "Medium", "Large", "Huge"];

const MONEY_MOST: i64 = OPEN;
const FACTORIES_MOST: i64 = 2500;
const BASES_MOST: i64 = OPEN;
const SHIPS_MOST: i64 = 32_000;

fn short(d: &[u8], at: usize) -> usize {
    u16::from_le_bytes([d[at], d[at + 1]]).into()
}

fn name(d: &[u8]) -> String {
    d.split(|b| *b == 0).next().unwrap_or_default().iter().map(|b| if (0x20..0x7F).contains(b) { char::from(*b) } else { '?' }).collect::<String>().trim().to_string()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && (2..=6).contains(&short(d, PLAYERS))
        && short(d, DIFFICULTY_AT) < LEVELS.len()
        && (24..=108).contains(&short(d, STARS))
        && short(d, GALAXY) < SIZES.len()
        && (0..short(d, PLAYERS)).all(|p| usize::from(d[EMPIRE + p * EMPIRE_LEN]) < RACES.len() && short(d, EMPIRE + p * EMPIRE_LEN + 0x3A0) <= 6)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not a Master of Orion save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Empire", "Emperor"], name(&d[EMPERORS..EMPERORS + EMPEROR_LEN]));
    b.named(&["Empire", "Race"], EMPIRE, Kind::U8, &RACES);
    b.ranged(&["Empire", "Treasury"], EMPIRE + 0x2FC, Kind::U32, 0, MONEY_MOST);
    b.named(&["Empire", "Difficulty"], DIFFICULTY_AT, Kind::U16, &LEVELS);
    b.info(&["Empire", "Galaxy"], SIZES[short(d, GALAXY)]);
    b.info(&["Empire", "Year"], 2299 + short(d, YEAR));

    let designs = short(d, EMPIRE + 0x3A0);
    for i in 0..designs {
        let at = DESIGNS + i * DESIGN_LEN;
        let row = format!("Design {}", i + 1);
        b.info(&["Ship designs", &row, "Name"], name(&d[at..at + 11]));
        b.info(&["Ship designs", &row, "Cost"], short(d, at + 0x14));
    }
    let (mut stars, mut rivals) = (Vec::new(), Vec::new());
    for i in 0..short(d, STARS) {
        let at = i * STAR;
        let star = name(&d[at..at + 12]);
        if star.is_empty() {
            continue;
        }
        let star = unique(&mut stars, &star);
        if short(d, at + 0x36) == 0 {
            let room = short(d, at + 0x1E).max(short(d, at + 0x3A)) as i64;
            for (j, (n, at, most)) in [("Population", at + 0x3A, room), ("Missile bases", at + 0x5E, BASES_MOST), ("Factories", at + 0x3E, FACTORIES_MOST)].into_iter().enumerate() {
                b.ranged(&["Colonies", &star, n], at, Kind::U16, i64::from(j == 0), most);
                if short(d, at) == short(d, SEEN[j] + 2 * i) {
                    b.mirror(&["Colonies", &star, n], SEEN[j] + 2 * i);
                }
            }
            b.info(&["Colonies", &star, "Most people"], room);
            b.ranged(&["Colonies", &star, "Reserve"], at + 0x30, Kind::U32, 0, MONEY_MOST);
            b.ranged(&["Colonies", &star, "Waste"], at + 0x34, Kind::U16, 0, 0xFFFF);
        }
        let orbit = EMPIRE + 0x3A2 + i * 0x18 + 0x0C;
        if (0..6).any(|k| short(d, orbit + 2 * k) > 0) {
            for k in 0..designs {
                b.ranged(&["Ships in orbit", &star, &format!("Design {}", k + 1)], orbit + 2 * k, Kind::U16, 0, SHIPS_MOST);
            }
        }
    }
    for p in 1..short(d, PLAYERS) {
        let who = name(&d[EMPERORS + p * EMPEROR_LEN..EMPERORS + (p + 1) * EMPEROR_LEN]);
        let who = unique(&mut rivals, if who.is_empty() { "?" } else { &who });
        let at = EMPIRE + p * EMPIRE_LEN;
        b.info(&["Rivals", &who, "Race"], RACES[usize::from(d[at])]);
        b.ranged(&["Rivals", &who, "Treasury"], at + 0x2FC, Kind::U32, 0, MONEY_MOST);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; LEN];
        (d[PLAYERS], d[STARS], d[GALAXY], d[YEAR], d[DIFFICULTY_AT]) = (2, 24, 1, 10, 2);
        d[EMPERORS..EMPERORS + 4].copy_from_slice(b"Alda");
        d[EMPERORS + EMPEROR_LEN..EMPERORS + EMPEROR_LEN + 5].copy_from_slice(b"Kaxal");
        (d[EMPIRE], d[EMPIRE + 0x3A0], d[EMPIRE + EMPIRE_LEN]) = (4, 1, 6);
        d[DESIGNS..DESIGNS + 5].copy_from_slice(b"SCOUT");
        for i in 0..24 {
            d[i * STAR..i * STAR + 3].copy_from_slice(&[b'S', b'a' + i as u8, 0]);
            d[i * STAR + 0x36..i * STAR + 0x38].fill(0xFF);
        }
        d[STAR + 0x36..STAR + 0x38].fill(0);
        (d[STAR + 0x1E], d[STAR + 0x3A], d[STAR + 0x3E], d[SEEN[0] + 2]) = (100, 50, 30, 50);
        d[EMPIRE + 0x3A2 + 0x18 + 0x0C] = 2;
        d
    }

    #[test]
    fn treasury_and_colonies_change() {
        let mut d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Empire/Race").unwrap(), "Psilon");
        assert_eq!(doc.view.pointer("/Empire/Year").unwrap(), 2309);
        assert_eq!(doc.view.pointer("/Rivals/Kaxal/Race").unwrap(), "Klackon");
        assert_eq!(doc.view.pointer("/Ships in orbit/Sb/Design 1").unwrap(), 2);
        assert!(doc.set("/Colonies/Sb/Population", 101.into()).is_err());
        doc.set("/Empire/Treasury", 5000.into()).unwrap();
        doc.set("/Colonies/Sb/Population", 100.into()).unwrap();
        d[EMPIRE + 0x2FC..EMPIRE + 0x2FE].copy_from_slice(&5000u16.to_le_bytes());
        (d[STAR + 0x3A], d[SEEN[0] + 2]) = (100, 100);
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
