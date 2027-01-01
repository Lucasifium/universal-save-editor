//! Tomb Raider (2013), Rise of the Tomb Raider and Shadow of the Tomb Raider (`saveN.dat`,
//! `lastcamp.dat`, `lastauto.dat`), already unpacked from their one zlib stream. A count and that
//! many pairs of item code and amount are at a fixed place; experience, level and skill points
//! follow the pairs.

use super::bytes::size_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

/// The state Lara's hands are in, saved right after the pairs: "Normal".
const NORMAL: usize = 0xA530_EE3D;

struct Game {
    kind: &'static str,
    size: usize,
    /// Where the count of pairs is, and how far from it `NORMAL` is.
    items: usize,
    state: usize,
    /// How far from the count experience is; the level and the skill points come 8 and 12 later.
    experience: usize,
    most_experience: i64,
    most_skill_points: i64,
    /// Whether the header holds how much of the game is done.
    percent: bool,
    ammo: &'static [(u32, &'static str, i64)],
    materials: &'static [(u32, &'static str, i64)],
}

const GAMES: [Game; 4] = [
    Game {
        kind: "Tomb Raider 2013 save",
        size: 0x14_0028,
        items: 0x2678,
        state: 0x1FC,
        experience: 0x200,
        most_experience: 60_000,
        most_skill_points: 24,
        percent: false,
        ammo: &[(0x8863_BA99, "Arrows", 40), (0xB62B_6E6C, "Pistol ammo", 100), (0x5C52_2579, "Rifle ammo", 150), (0xA230_E397, "Shotgun shells", 30), (0xAA96_C1D1, "Grenades", 7)],
        materials: &[(0x8720_EBCE, "Salvage", 9_999)],
    },
    Game {
        kind: "Rise of the Tomb Raider save",
        size: 0x40_0038,
        items: 0x812C,
        state: 0x204,
        experience: 0x20C,
        most_experience: 80_000,
        most_skill_points: 99,
        percent: true,
        ammo: &[
            (0x8863_BA99, "Arrows", 55),
            (0x540F_3C56, "Fire arrows", 22),
            (0x9CDA_8C92, "Poison arrows", 11),
            (0x3C7C_95A2, "Explosive arrows", 11),
            (0xB62B_6E6C, "Pistol ammo", 75),
            (0x8CE1_97A7, "Hollow-point pistol ammo", 75),
            (0x5C52_2579, "Rifle ammo", 180),
            (0xA230_E397, "Shotgun shells", 36),
            (0xEFB0_8959, "Incendiary shells", 45),
            (0xAA96_C1D1, "Grenades", 14),
        ],
        materials: &[
            (0xE426_82B1, "Byzantine coins", 999),
            (0x1EC9_9446, "Hardwood", 40),
            (0x4D82_6A39, "Cloth", 44),
            (0x90F8_019C, "Feathers", 40),
            (0x5F28_F125, "Hides", 40),
            (0x5F28_85E7, "Herbs", 21),
            (0x6EE6_5E59, "Mushrooms", 22),
            (0xFA60_F478, "Oil", 45),
            (0x50F3_E958, "Magnesite ore", 44),
            (0x97C8_C7FB, "Chromite ore", 15),
            (0x045E_C57E, "Salvage", 50),
            (0x55C9_ED57, "Technical parts", 30),
            (0x50B0_25C6, "Exotic animal hide", 20),
            (0xEF21_C8DA, "Deer antlers", 20),
            (0xC501_46F2, "Boar fat", 20),
            (0x104D_7CDF, "Bear hide", 10),
        ],
    },
    Game {
        kind: "Shadow of the Tomb Raider save",
        size: 0x40_0000,
        items: 0xC610,
        state: 0x204,
        experience: 0x20C,
        most_experience: 160_000,
        most_skill_points: 99,
        percent: true,
        ammo: &[
            (0x8863_BA99, "Arrows", 45),
            (0x540F_3C56, "Fire arrows", 6),
            (0xC1E3_D56A, "Lure arrows", 5),
            (0x72CC_463A, "Fear arrows", 5),
            (0xB62B_6E6C, "Pistol ammo", 60),
            (0x01A0_9FB6, "Flares", 5),
            (0x5C52_2579, "Rifle ammo", 180),
            (0xA230_E397, "Shotgun shells", 30),
            (0x0B7C_D833, "Concussive shells", 5),
            (0xEFB0_8959, "Incendiary shells", 5),
            (0xAA96_C1D1, "Poison grenades", 5),
        ],
        materials: &[
            (0xD367_830F, "Gold pieces", 64_000),
            (0x1EC9_9446, "Hardwood", 60),
            (0x90F8_019C, "Feathers", 60),
            (0x4D82_6A39, "Cloth", 60),
            (0x6A40_0495, "Black powder", 60),
            (0x3D9B_411E, "Salvage", 60),
            (0xFA60_504C, "Fat", 60),
            (0x5F28_F125, "Hides", 60),
            (0x2B62_301B, "Medicine", 45),
            (0x4CDD_4347, "Perception plants", 45),
            (0xDC39_D571, "Focus plants", 45),
            (0x85DE_8318, "Endurance plants", 45),
            (0xDDC2_903F, "Gold ore", 105),
            (0xDDEA_19B5, "Jade ore", 60),
            (0x16FC_CAD4, "Jaguar hides", 45),
            (0xDDB9_F64A, "Eagle feathers", 45),
            (0xF87A_DE60, "Condor feathers", 45),
            (0x62B0_2C57, "Albino capybara hides", 35),
            (0x0020_D2C8, "Black wolf hides", 35),
            (0xCA34_5EA3, "Empress jaguar hides", 35),
            (0x6F63_8224, "Venom", 30),
            (0x1309_20A0, "Dart poison", 21),
        ],
    },
    // Tomb Raider (2013) on macOS keeps the pairs earlier and experience one word further.
    Game {
        kind: "Tomb Raider 2013 save",
        size: 0x14_0024,
        items: 0x2268,
        state: 0x1FC,
        experience: 0x204,
        most_experience: 60_000,
        most_skill_points: 24,
        percent: false,
        ammo: &[(0x8863_BA99, "Arrows", 40), (0xB62B_6E6C, "Pistol ammo", 100), (0x5C52_2579, "Rifle ammo", 150), (0xA230_E397, "Shotgun shells", 30), (0xAA96_C1D1, "Grenades", 7)],
        materials: &[(0x8720_EBCE, "Salvage", 9_999)],
    },
];

/// The game whose size this is and whose pairs and state are where they should be.
fn game(d: &[u8]) -> Option<&'static Game> {
    GAMES.iter().find(|g| g.size == d.len() && size_at(d, g.items + g.state) == Some(NORMAL) && size_at(d, g.items).is_some_and(|n| n <= (g.state - 4) / 8))
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let g = game(d).ok_or(problem!(OtherFile, "not a save of these games"))?;
    let mut b = Builder::new(d);
    let xp = g.items + g.experience;
    b.info(&["Lara", "Level"], size_at(d, xp + 8).unwrap_or(0) as u64);
    b.ranged(&["Lara", "Experience"], xp, Kind::I32, 0, g.most_experience);
    b.ranged(&["Lara", "Skill points"], xp + 12, Kind::I32, 0, g.most_skill_points);
    let minutes = size_at(d, 24).unwrap_or(0) / 60;
    b.info(&["Lara", "Play time"], format!("{}:{:02}", minutes / 60, minutes % 60));
    if g.percent {
        let done = f32::from_bits(size_at(d, 40).unwrap_or(0) as u32);
        if (0.0..=100.0).contains(&done) {
            b.info(&["Lara", "Completion %"], (f64::from(done) * 10.0).round() / 10.0);
        }
    }
    for i in 0..size_at(d, g.items).unwrap_or(0) {
        let at = g.items + 4 + 8 * i;
        let code = size_at(d, at);
        for (list, items) in [("Ammo", g.ammo), ("Materials", g.materials)] {
            if let Some((_, name, most)) = items.iter().find(|(c, ..)| code == Some(*c as usize)) {
                b.ranged(&[list, name], at + 4, Kind::I32, 0, *most);
            }
        }
    }
    Ok(b.finish(g.kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(g: &Game) -> Vec<u8> {
        let mut d = vec![0; g.size];
        let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(24, 7_500);
        put(40, 12.34f32.to_bits());
        put(g.items, 3);
        for (i, (code, n)) in [(0xB62B_6E6C, 20), (0x1234_5678, 1), (g.materials[0].0, 12)].into_iter().enumerate() {
            put(g.items + 4 + 8 * i, code);
            put(g.items + 8 + 8 * i, n);
        }
        put(g.items + g.state, NORMAL as u32);
        for (i, v) in [(0, 4_555), (8, 5), (12, 2)] {
            put(g.items + g.experience + i, v);
        }
        d
    }

    #[test]
    fn values_change_in_place() {
        for g in &GAMES {
            let d = save(g);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.kind_name, g.kind);
            assert_eq!(doc.view["Lara"]["Level"], 5);
            assert_eq!(doc.view["Lara"]["Experience"], 4_555);
            assert_eq!(doc.view["Lara"]["Play time"], "2:05");
            assert_eq!(doc.view["Ammo"], serde_json::json!({"Pistol ammo": 20}));
            assert_eq!(doc.view["Materials"][g.materials[0].1], 12);
            doc.set("/Lara/Skill points", 9.into()).unwrap();
            doc.set("/Ammo/Pistol ammo", 60.into()).unwrap();
            assert!(doc.set("/Ammo/Pistol ammo", 101.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn gold_stops_at_what_lara_can_carry() {
        let mut doc = parse(&save(&GAMES[2])).unwrap();
        assert!(doc.set("/Materials/Gold pieces", 64_001.into()).is_err());
        doc.set("/Materials/Gold pieces", 64_000.into()).unwrap();
    }

    #[test]
    fn other_files_are_refused() {
        let d = save(&GAMES[0]);
        assert!(!looks(&[]) && !looks(&d[1..]) && !looks(&vec![0; d.len()]));
        let mut many = d.clone();
        many[GAMES[0].items] = 200;
        assert!(!looks(&many));
    }
}
