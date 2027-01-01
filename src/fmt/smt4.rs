//! Shin Megami Tensei IV (3DS), `sdds4game1.sav` and `sdds4game2.sav`: "DDS4GAME", the length of
//! what follows the first 128 bytes, then the values as they are, without a checksum. The places
//! of the values and the names of skills and demons come from SMT_IV_Save_Editor (MIT, see
//! THIRD_PARTY_NOTICES.md); the limits are those of the published cheat codes.

use super::bytes::{size16_at, size_at};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::OnceLock;

pub const KIND: &str = "Shin Megami Tensei IV save";
const SIZE: usize = 151_088;
const STATS: [&str; 5] = ["Strength", "Dexterity", "Magic", "Agility", "Luck"];
const DEMONS: usize = 24;
const DEMON: (usize, usize) = (0x19C, 0x604);

/// Where one fighter's values are, from the start of the file.
struct Fighter {
    base: usize,
    stats: usize,
    now: usize,
    skills: usize,
}

fn names(text: &'static str) -> Vec<(String, u64)> {
    text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(id, name)| Some((name.to_string(), id.parse().ok()?))).collect()
}

fn skills() -> &'static Choices {
    static T: OnceLock<Choices> = OnceLock::new();
    T.get_or_init(|| {
        let mut all = vec![("None".to_string(), 0)];
        all.extend(names(crate::packed_text!("fmt/data/smt4_skills.tsv")));
        all[1..].sort_by(|a, b| a.0.cmp(&b.0));
        Choices::new(&all)
    })
}

fn demons() -> &'static Choices {
    static T: OnceLock<Choices> = OnceLock::new();
    T.get_or_init(|| Choices::new(&names(crate::packed_text!("fmt/data/smt4_demons.tsv"))))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"DDS4GAME") && size_at(d, 12) == Some(SIZE - 128)
}

fn fighter(b: &mut Builder, path: &[&str], f: &Fighter) {
    let at = |name: &'static str| [path, &[name][..]].concat();
    let word = |at: usize| size16_at(b.d, at).unwrap_or(0) as i64;
    let (most_hp, most_mp) = (word(f.base + 10), word(f.base + 12));
    // Equipment adds to the second set of stats; the difference stays.
    let more: Vec<i64> = (0..5).map(|i| word(f.stats + 2 * i) - word(f.base + 2 * i)).collect();
    b.ranged(&at("HP"), f.now, Kind::U16, 0, most_hp);
    b.ranged(&at("Max HP"), f.base + 10, Kind::U16, 1, 9999);
    b.ranged(&at("MP"), f.now + 2, Kind::U16, 0, most_mp);
    b.ranged(&at("Max MP"), f.base + 12, Kind::U16, 1, 9999);
    for (i, name) in STATS.into_iter().enumerate() {
        b.ranged(&at(name), f.base + 2 * i, Kind::U16, 1.max(1 - more[i]).min(word(f.base + 2 * i)), 999.min(999 - more[i]));
        b.mirror_less(&at(name), f.stats + 2 * i, -more[i]);
    }
    for i in 0..8 {
        let name = format!("Skill {}", i + 1);
        let place = f.skills + 2 * i;
        if size16_at(b.d, place).is_some_and(|id| skills().has(id as u64)) {
            b.pick_from(&[path, &[name.as_str()][..]].concat(), place, Kind::U16, skills());
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Shin Megami Tensei IV save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Game", "Macca"], 0x10C, Kind::U32, 0, 999_999);
    b.ranged(&["Game", "App Points"], 0x98F0, Kind::U16, 0, 9999);
    b.info(&["Hero", "Flynn", "Level"], size16_at(d, 0x186).unwrap_or(0));
    fighter(&mut b, &["Hero", "Flynn"], &Fighter { base: 0x122, stats: 0x130, now: 0x13A, skills: 0x144 });
    let mut seen = vec![];
    for n in 0..DEMONS {
        let at = DEMON.0 + n * DEMON.1;
        let id = size16_at(d, at + 0x46).unwrap_or(0) as u64;
        if id == 0 {
            continue;
        }
        let name = demons().name(id).map_or_else(|| format!("Demon {id}"), str::to_string);
        let name = super::fields::unique(&mut seen, &name);
        b.info(&["Demons", &name, "Level"], d[at + 0x48]);
        fighter(&mut b, &["Demons", &name], &Fighter { base: at + 4, stats: at + 0x12, now: at + 0x2A, skills: at + 0x34 });
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fmt::bytes::{put16, put32};

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..8].copy_from_slice(b"DDS4GAME");
        put32(&mut d, 12, SIZE as u32 - 128);
        put32(&mut d, 0x10C, 37_495);
        put16(&mut d, 0x186, 31);
        let mut one = |base: usize, stats: usize, now: usize, skill: usize| {
            for (i, v) in [7, 7, 94, 60, 17, 334, 150].into_iter().enumerate() {
                put16(&mut d, base + 2 * i, v);
            }
            for (i, v) in [10, 7, 97, 60, 20].into_iter().enumerate() {
                put16(&mut d, stats + 2 * i, v);
            }
            put16(&mut d, now, 300);
            put16(&mut d, now + 2, 150);
            put16(&mut d, skill, 19);
        };
        one(0x122, 0x130, 0x13A, 0x144);
        for at in [DEMON.0, DEMON.0 + DEMON.1] {
            one(at + 4, at + 0x12, at + 0x2A, at + 0x34);
        }
        for at in [DEMON.0, DEMON.0 + DEMON.1] {
            put16(&mut d, at + 0x46, 39);
            d[at + 0x48] = 29;
        }
        d
    }

    #[test]
    fn hero_and_demons_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Hero"]["Flynn"]["Skill 1"], "Zio");
        assert_eq!(doc.view["Demons"]["Parvati (2)"]["Level"], 29);
        doc.set("/Game/Macca", 999_999.into()).unwrap();
        doc.set("/Hero/Flynn/Strength", 90.into()).unwrap();
        assert!(doc.set("/Hero/Flynn/Strength", 997.into()).is_err());
        doc.set("/Demons/Parvati/Skill 2", "Megidolaon".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        // With equipment, 3 more.
        assert_eq!((size16_at(&out, 0x122), size16_at(&out, 0x130)), (Some(90), Some(93)));
        assert_eq!(size16_at(&out, DEMON.0 + 0x36), Some(0x27));
        assert_eq!(size_at(&out, 0x10C), Some(999_999));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sdds4game1.sav", &sample(), 30);
    }
}
