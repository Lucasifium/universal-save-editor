//! Pillars of Eternity II: Deadfire, `crosssceneobjects.lvl` inside the `.savegame` zip: the
//! player, the party and what goes with them from map to map.
//!
//! The file starts with a list of 16-byte part ids and their versions. Each object after it
//! names its prefab, and its parts follow, each behind its id. Only the ids are fixed: what
//! lies between them grows with the game, so every value here is read next to an id.
//! Values keep their size, and nothing else in the zip repeats them.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Pillars of Eternity II save";
/// The zip entry with the party.
pub const ENTRY: &str = "crosssceneobjects.lvl";

type Id = [u8; 16];
/// Experience, then the level.
const STATS: Id = *b"\xb6\xea\xa0\x0f\x51\xaf\x03\x49\xb4\x7f\xfe\x51\x36\x20\x3a\x70";
/// Comes right after the attributes.
const DEFENSES: Id = *b"\x85\xc8\x6c\x61\x24\x00\x44\x4a\xab\x72\x55\x4f\x76\x0e\xc5\x38";
/// Two parts at a fixed distance after the player's money.
const AFTER_MONEY: Id = *b"\xc3\x3d\x21\x97\xad\x7d\x59\x45\x86\x6c\x0d\xa6\xba\x0c\x0a\x1a";
const LATER: Id = *b"\x70\xfc\x30\x69\x9a\xf0\x62\x4e\xb1\x72\x7b\xbf\x8b\xf8\x0e\xf3";
const IDS: [Id; 4] = [STATS, DEFENSES, AFTER_MONEY, LATER];
/// The versions these places were worked out from: the last patch and an early one.
const VERSIONS: [[u32; 4]; 2] = [[5, 2, 2, 1], [4, 1, 2, 1]];

const PREFAB: &[u8] = b"Assets/Prefabs/Characters/";
const PLAYER: &str = "Player_New_Game";
/// In the order the save keeps them.
const ATTRIBUTES: [&str; 6] = ["Dexterity", "Might", "Resolve", "Intellect", "Perception", "Constitution"];
/// Level 20, the last one, starts here.
const MOST_EXPERIENCE: i64 = 190_000;
const MOST_MONEY: i64 = 99_999_999;

fn finds<'a>(d: &'a [u8], id: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    memchr::memmem::find_iter(d, id)
}

/// Where the objects start and the version of the defenses, when the file is one of these.
fn objects(d: &[u8]) -> Option<(usize, u32)> {
    let count = u32_at(d, 4).filter(|n| u32_at(d, 0) == Some(1) && (1..=4096).contains(n))? as usize;
    let end = 8 + count * 20;
    let parts = d.get(8..end)?;
    let version = |id: &Id| parts.chunks_exact(20).find(|p| p[..16] == *id).map(|p| u32::from_le_bytes([p[16], p[17], p[18], p[19]]));
    VERSIONS.iter().find(|v| IDS.iter().zip(*v).all(|(id, v)| version(id) == Some(*v))).map(|v| (end, v[1]))
}

fn companion(prefab: &str) -> String {
    match prefab.trim_start_matches("Companion_") {
        "Eder" => "Edér".into(),
        name => name.replace('_', " "),
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (start, defenses) = objects(d)?;
    // The characters, and where the next prefab of any kind begins.
    let any: Vec<usize> = finds(&d[start..], b"Assets/Prefabs/").map(|at| start + at).collect();
    let mut b = Builder::new(d);
    let mut seen: Vec<&str> = vec![];
    for (i, &at) in any.iter().enumerate() {
        let part = &d[at..any.get(i + 1).copied().unwrap_or(d.len())];
        let Some(path) = part.strip_prefix(PREFAB) else { continue };
        let Some(end) = finds(&path[..path.len().min(200)], b".prefab").next() else { continue };
        let Ok(prefab) = std::str::from_utf8(&path[..end]) else { continue };
        let prefab = prefab.rsplit('/').next().unwrap_or(prefab);
        // Someone who left and came back is in the file twice; the first one is in use.
        if !(prefab == PLAYER || prefab.starts_with("Companion_")) || seen.contains(&prefab) {
            continue;
        }
        let Some(stats) = finds(part, &STATS).next().map(|p| at + p) else { continue };
        let (Some(xp), Some(level)) = (u32_at(d, stats + 21), u32_at(d, stats + 25)) else { continue };
        if !(1..=20).contains(&level) || i64::from(xp) > MOST_EXPERIENCE {
            continue;
        }
        let row = seen.len().to_string();
        seen.push(prefab);
        let field = |name| ["Party", row.as_str(), name];
        b.info(&field("Name"), if prefab == PLAYER { "Player".into() } else { companion(prefab) });
        b.info(&field("Level"), level);
        b.ranged(&field("Experience"), stats + 21, Kind::I32, 0, MOST_EXPERIENCE);
        let attributes = finds(part, &DEFENSES).filter_map(|p| p.checked_sub(32)).find(|&p| {
            (0..6).all(|n| u32_at(part, p + n * 4).is_some_and(|v| (1..=50).contains(&v))) && u32_at(part, p + 24) == Some(12) && u32_at(part, p + 28) == Some(defenses)
        });
        if let Some(p) = attributes {
            for (n, name) in ATTRIBUTES.iter().enumerate() {
                b.ranged(&field(name), at + p + n * 4, Kind::I32, 1, 35);
            }
        }
        if prefab == PLAYER {
            let money = finds(part, &AFTER_MONEY).find(|p| *p >= 6 && part.get(p + 78..p + 94) == Some(&LATER[..]));
            if let Some(p) = money {
                b.ranged(&["Player", "Money"], at + p - 6, Kind::I32, 0, MOST_MONEY);
            }
        }
    }
    (!seen.is_empty()).then(|| b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn character(prefab: &str, xp: i32, defenses: u32) -> Vec<u8> {
        let mut d = format!("xAssets/Prefabs/Characters/{prefab}.prefab").into_bytes();
        d.extend([0; 30]);
        d.extend(STATS);
        d.extend([1, 5, 0, 0, 0]);
        d.extend(xp.to_le_bytes());
        d.extend(3u32.to_le_bytes());
        d.extend([0; 40]);
        for v in [10u32, 14, 13, 11, 15, 12, 12, defenses] {
            d.extend(v.to_le_bytes());
        }
        d.extend(DEFENSES);
        d
    }

    fn sample() -> Vec<u8> {
        sample_of(VERSIONS[0])
    }

    fn sample_of(versions: [u32; 4]) -> Vec<u8> {
        let mut d = 1u32.to_le_bytes().to_vec();
        d.extend(4u32.to_le_bytes());
        for (id, v) in IDS.into_iter().zip(versions) {
            d.extend(id);
            d.extend(v.to_le_bytes());
        }
        d.extend(character("Prototype/Player_New_Game", 5000, versions[1]));
        d.extend(750u32.to_le_bytes());
        d.extend([0, 0]);
        d.extend(AFTER_MONEY);
        d.extend([0; 62]);
        d.extend(LATER);
        d.extend(character("Companion/Companion_Eder", 4000, versions[1]));
        d.extend(character("Companion/Companion_Eder", 100, versions[1]));
        d
    }

    #[test]
    fn money_experience_and_attributes_are_edited_in_place() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Player/Money"), Some(&json!(750)));
        assert_eq!(doc.view.pointer("/Party/1/Name"), Some(&json!("Edér")));
        assert_eq!(doc.view.pointer("/Party/1/Experience"), Some(&json!(4000)));
        assert_eq!(doc.view.pointer("/Party/1/Constitution"), Some(&json!(12)));
        assert!(doc.view.pointer("/Party/2").is_none(), "the older copy is left alone");
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Money", json!(5000)).unwrap();
        doc.set("/Party/0/Might", json!(20)).unwrap();
        assert!(doc.set("/Party/0/Experience", json!(190_001)).is_err());
        let out = doc.to_bytes().unwrap();
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Player/Money"), Some(&json!(5000)));
        assert_eq!(back.view.pointer("/Party/0/Might"), Some(&json!(20)));
        assert_eq!(out.len(), d.len());
    }

    #[test]
    fn an_early_patch_reads_the_same() {
        let d = sample_of(VERSIONS[1]);
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view, parse(&sample()).unwrap().view);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(parse(&sample_of([5, 1, 2, 1])).is_none());
    }

    #[test]
    fn another_version_is_not_read() {
        let mut d = sample();
        d[24] = 9;
        assert!(parse(&d).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("early patch", &sample_of(VERSIONS[1]), 30);
    }
}
