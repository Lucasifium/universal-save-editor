//! Sacred 2 heroes (`heroNN.sacred2save`): a 132-byte header that ends with the unpacked size, then
//! one zlib stream. The hero's own record in it keeps level, points, attributes and skills.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::u32_at;
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "Sacred 2 save";
const MAGIC: &[u8] = b"EEX\0";
const HEADER: usize = 132;
const MOST_UNPACKED: usize = 64 << 20;

const CLASSES: [(usize, &str); 7] = [
    (1, "Seraphim"),
    (51, "Inquisitor"),
    (93, "Shadow Warrior"),
    (94, "Dryad"),
    (209, "High Elf"),
    (210, "Temple Guardian"),
    (1949, "Dragon Mage"),
];
const ATTRIBUTES: [&str; 6] = ["Strength", "Dexterity", "Intelligence", "Stamina", "Vitality", "Willpower"];
/// The skill numbers, from the summary (`.sacred2stats`) the game writes beside a hero.
#[rustfmt::skip]
const SKILLS: [(u8, &str); 33] = [
    (1, "Sword Weapons"), (2, "Hafted Weapons"), (3, "Armor Lore"), (4, "Ranged Weapons"), (6, "Dual Wield"),
    (8, "Magic Staffs"), (9, "Tactics Lore"), (10, "Speed Lore"), (11, "Damage Lore"), (12, "Shield Lore"),
    (13, "Constitution"), (14, "Toughness"), (17, "Combat Discipline"), (18, "Concentration"), (19, "Ancient Magic"),
    (20, "Riding"), (21, "Blacksmith"), (24, "Alchemy"), (27, "Divine Devotion"), (28, "Death Warrior Focus"),
    (29, "Malevolent Champion Focus"), (30, "Astral Lord Focus"), (31, "Exalted Warrior Focus"),
    (34, "Gruesome Inquisition Focus"), (35, "Astute Supremacy Focus"), (36, "Nefarious Netherworld Focus"),
    (40, "Devout Guardian Focus"), (43, "Capricious Hunter Focus"), (46, "Celestial Magic Lore"),
    (47, "Revered Technology Lore"), (50, "Arrant Pyromancer Lore"), (51, "Mystic Stormite Lore"), (52, "Delphic Arcania Lore"),
];

/// A hero is done at level 200, with this many skill and attribute points in all.
const MOST_LEVEL: i64 = 200;
const MOST_SKILL_POINTS: i64 = 921;
const MOST_ATTRIBUTE_POINTS: i64 = 401;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && u32_at(d, 8) == Some(8) && d.get(HEADER) == Some(&0x78)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let size = u32_at(d, HEADER - 4).filter(|&n| n <= MOST_UNPACKED)?;
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(d.get(HEADER..)?).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut out = outer[..HEADER - 4].to_vec();
    out.extend((inner.len() as u32).to_le_bytes());
    let mut z = flate2::write::ZlibEncoder::new(out, flate2::Compression::default());
    z.write_all(inner).and_then(|()| z.finish()).expect("writing to memory")
}

/// Where the hero's record starts and how many skills it lists.
fn hero(d: &[u8]) -> Option<(usize, usize)> {
    memchr::memmem::find_iter(d, b"\xff\xff\xaa\x07").map(|at| at + 2).find_map(|at| {
        let fixed = d.get(at + 24) == Some(&6) && d.get(at + 37) == Some(&4) && d.get(at + 46) == Some(&0xac) && d.get(at + 55..at + 61)? == b"\0\0\x80\x3f\xad\xae";
        let skills = u16_at(d, at + 61)?;
        let end = at + 63 + 5 * skills;
        let level = u16_at(d, at + 2)? as i64;
        (fixed && skills <= 10 && (1..=MOST_LEVEL).contains(&level) && d.get(end) == Some(&0xea) && end + 335 <= d.len()).then_some((at, skills))
    })
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?).into())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack(d).filter(|_| looks(d)).ok_or("This is not a Sacred 2 save.")?;
    let (at, skills) = hero(&inner).ok_or("The hero in this Sacred 2 save can't be read.")?;
    let mut b = Builder::new(&inner);
    b.inside(d, pack);
    let class = u32_at(&inner, at + 16).and_then(|n| CLASSES.iter().find(|c| c.0 == n));
    b.info(&["Hero", "Class"], class.map_or("-", |c| c.1));
    let level = u16_at(&inner, at + 2).unwrap_or(1);
    b.info(&["Hero", "Level"], level as u64);
    b.ranged(&["Hero", "Gold"], at + 63 + 5 * skills + 331, Kind::U32, 0, i64::from(i32::MAX));
    b.ranged(&["Hero", "Skill points"], at + 6, Kind::U16, 0, MOST_SKILL_POINTS);
    b.ranged(&["Hero", "Attribute points"], at + 8, Kind::U16, 0, MOST_ATTRIBUTE_POINTS);
    for (i, name) in ATTRIBUTES.iter().enumerate() {
        b.ranged(&["Attributes", name], at + 25 + 2 * i, Kind::U16, 0, MOST_ATTRIBUTE_POINTS);
    }
    for i in 0..skills {
        let skill = at + 63 + 5 * i;
        let id = inner[skill];
        let name = SKILLS.iter().find(|s| s.0 == id).map_or_else(|| format!("Skill {id}"), |s| s.1.to_string());
        // A skill never passes the level of its hero.
        b.ranged(&["Skills", &name], skill + 1, Kind::U16, 1, level as i64);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0; 80];
        d.extend(b"\xff\xff\xaa\x07");
        for n in [107u16, 0, 3, 4] {
            d.extend(n.to_le_bytes());
        }
        d.extend(181_713_504u32.to_le_bytes());
        d.extend([0, 0, 94, 0, 0, 0, 8, 0, 0, 0, 6]);
        for n in [0u16, 58, 31, 67, 8, 0] {
            d.extend(n.to_le_bytes());
        }
        d.push(4);
        d.extend([0; 8]);
        d.push(0xac);
        d.extend([0; 8]);
        d.extend(b"\0\0\x80\x3f\xad\xae\x02\0");
        d.extend([4, 100, 0, 0, 0, 200, 5, 0, 0, 0]);
        let end = d.len();
        d.push(0xea);
        d.resize(end + 331, 0);
        d.extend(5000u32.to_le_bytes());
        d.resize(end + 900, 0);
        let mut head = vec![0; HEADER];
        head[..4].copy_from_slice(MAGIC);
        head[8] = 8;
        pack(&head, &d)
    }

    #[test]
    fn gold_points_and_skills_change() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Hero/Class").unwrap(), "Dryad");
        assert_eq!(doc.view.pointer("/Hero/Gold").unwrap(), 5000);
        assert_eq!(doc.view.pointer("/Attributes/Stamina").unwrap(), 67);
        assert_eq!(doc.view.pointer("/Skills/Skill 200").unwrap(), 5);
        assert!(doc.set("/Skills/Ranged Weapons", 108.into()).is_err());
        doc.set("/Skills/Ranged Weapons", 107.into()).unwrap();
        doc.set("/Hero/Gold", 1_000_000.into()).unwrap();
        doc.set("/Hero/Attribute points", 10.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Skills/Ranged Weapons").unwrap(), 107);
        assert_eq!(again.view.pointer("/Hero/Gold").unwrap(), 1_000_000);
        assert_eq!(again.view.pointer("/Hero/Attribute points").unwrap(), 10);
        assert_eq!(again.view.pointer("/Hero/Skill points").unwrap(), 3);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&[0; 300]));
        assert!(parse(&save()[..200]).is_err());
        assert!(parse(b"EEX\0").is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
