//! Saves of Blade Runner (1997) on PC: a .SAV file with a small picture, then the detective's
//! settings, the scene he is in with every object of the set, and the story variables, chinyen
//! among them. The file starts with its own length and has no checksum.
//!
//! The layout follows ScummVM's Blade Runner engine, which reads the same files.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Blade Runner save";

const VERSION: usize = 0x2584;
/// Scene, set, chapter, talking mode, a spare number, difficulty, the ammunition in the gun and
/// how much there is of each of the three kinds.
const SETTINGS: usize = VERSION + 4;
const SCENE: usize = SETTINGS + 40;
/// Whether the set is loaded, then how many objects and places to walk on it has.
const SET: usize = 0x27d4;
const OBJECT: usize = 448;
const WALKBOX: usize = 188;
/// The sounds of each place to walk on and the footsteps, after the last of them.
const SOUNDS: usize = 86 * 4;
const VARIABLES: usize = 56;

const CHAPTER: usize = 1;
const CHINYEN: usize = 2;

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// Where the story variables start.
fn variables(d: &[u8]) -> Option<usize> {
    let n = |at: usize| i32_at(d, at);
    let whole = n(0)? as usize == d.len() && d.get(VERSION..).is_some_and(|v| v.starts_with(&1f32.to_le_bytes()));
    // The scene and its set are kept twice, the other way round the second time.
    if !whole || n(SETTINGS)? != n(SCENE + 4)? || n(SETTINGS + 4)? != n(SCENE)? {
        return None;
    }
    let count = |at: usize, most: i32| n(at).filter(|v| (0..=most).contains(v)).map(|v| v as usize);
    let at = SET + 12 + count(SET + 4, 85)? * OBJECT + count(SET + 8, 95)? * WALKBOX + SOUNDS;
    let chapter = n(at + CHAPTER * 4)?;
    let sound = chapter == n(SETTINGS + 8)? && (1..=5).contains(&chapter) && at + VARIABLES * 4 <= d.len();
    (sound && n(at + CHINYEN * 4)? >= 0 && (0..3).contains(&n(SETTINGS + 20)?)).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    variables(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = variables(d).ok_or("This is not a Blade Runner save.")?;
    let mut b = Builder::new(d);
    b.info(&["McCoy", "Act"], i32_at(d, SETTINGS + 8).unwrap_or(0));
    b.ranged(&["McCoy", tx("Chinyen")], at + CHINYEN * 4, Kind::I32, 0, 999_999);
    b.pick(&["McCoy", tx("Difficulty")], SETTINGS + 20, Kind::I32, &["Easy", "Medium", "Hard"].map(String::from).into_iter().zip(0..).collect::<Vec<_>>());
    // Plain bullets never run out, so only the two special kinds are counted.
    b.ranged(&["Ammo", tx("Bullet Bob's rounds")], SETTINGS + 32, Kind::I32, 0, 999);
    b.ranged(&["Ammo", tx("Izo's rounds")], SETTINGS + 36, Kind::I32, 0, 999);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let end = SET + 12 + 3 * OBJECT + 2 * WALKBOX + SOUNDS;
        let mut d = vec![0; end + VARIABLES * 4 + 5000];
        let len = d.len() as i32;
        let mut put = |at: usize, v: i32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        for (i, v) in [55, 11, 4, 1, 0, 1, 2, 1, 24, 18, 11, 55].into_iter().enumerate() {
            put(SETTINGS + i * 4, v);
        }
        for (at, v) in [(0, len), (VERSION, 1f32.to_bits() as i32), (SET, 1), (SET + 4, 3), (SET + 8, 2), (end + 4, 4), (end + 8, 100)] {
            put(at, v);
        }
        d
    }

    #[test]
    fn chinyen_and_special_rounds_change() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["McCoy"], serde_json::json!({ "Act": 4, "Chinyen": 100, "Difficulty": "Medium" }));
        assert_eq!(doc.view["Ammo"], serde_json::json!({ "Bullet Bob's rounds": 24, "Izo's rounds": 18 }));
        doc.set("/McCoy/Chinyen", 5000.into()).unwrap();
        doc.set("/Ammo/Izo's rounds", 60.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let at = variables(&out).unwrap();
        assert_eq!((i32_at(&out, at + 8), i32_at(&out, SETTINGS + 36)), (Some(5000), Some(60)));
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 3);
    }

    #[test]
    fn a_file_that_does_not_add_up_is_left_alone() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]) && !looks(&d[..600]) && !looks(&[]));
        for at in [VERSION, SCENE, SET + 4, SETTINGS + 8] {
            let mut bad = d.clone();
            bad[at + 1] ^= 0x7f;
            assert!(!looks(&bad), "{at:#x}");
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("LEVEL 1.SAV", &sample(), 20);
    }
}
