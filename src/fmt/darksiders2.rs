//! Darksiders II `.dsav` saves, the original game and the Deathinitive Edition. A save opens with
//! what the load menu shows, then where the hero stands and what they carry in coins, and further
//! on every item and skill, each with its name spelled out where it is first used.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use super::uprops::spaced;
use crate::tree::TreeDoc;

pub const KIND: &str = "Darksiders II save";
const MAGIC: &[u8] = b"DSAV\0\x0D\0\0";
const PLAYED: usize = 0x0F;
const LEVEL: usize = 0x23;
const TOP_LEVEL: u32 = 30;

/// The purse follows this mark, before the name of the world's own data.
const MARK: &[u8] = &[0xFF, 0xFF, 0xFF, 0xFF, 0, 1];
const WORLD: &[u8] = b"\x08\0z0_world";
const TO_WORLD: usize = 42;
const PLACES: std::ops::Range<usize> = 0x40..0x400;

const MOST_GILT: i64 = 9_999_999;
/// The coins Death holds are the entries of this part of the inventory, one each; their number follows.
const COINS: &[u8] = b"\x12\0BoatmanCoinSpecial\xE8\x03\0\0";
/// Death carries five of each kind of potion.
const MOST_POTIONS: i64 = 5;
const TO_COUNT: usize = 0x1D;
const POTIONS: [(&str, &[u8]); 2] = [("Health potions", b"items/consumable_minor_health_restore"), ("Wrath potions", b"items/consumable_minor_wrath_restore")];

const SKILLS: &[u8] = b"\x06\0Skills\xE8\x03\0\0";
const SKILL: &str = "skill_";
const SKILL_POINTS: i64 = 3;
/// More than the skill list takes up in any save.
const SKILL_BYTES: usize = 0x2000;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC)
}

/// Where `what` is, as long as it is there only once.
fn only(d: &[u8], what: &[u8]) -> Option<usize> {
    let mut all = d.windows(what.len()).enumerate().filter(|(_, w)| *w == what).map(|(at, _)| at);
    all.next().filter(|_| all.next().is_none())
}

fn purse(d: &[u8]) -> Option<usize> {
    let near = &d[..d.len().min(PLACES.end)];
    let mut found = (PLACES.start..near.len()).filter(|at| near[*at..].starts_with(MARK) && near.get(at + TO_WORLD..).is_some_and(|rest| rest.starts_with(WORLD)));
    found.next().filter(|_| found.next().is_none()).map(|at| at + MARK.len())
}

/// A text with its length in front that names a skill, and where its points are.
fn skill_at(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let long = u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?) as usize;
    if !(SKILL.len()..64).contains(&long) {
        return None;
    }
    let end = at + 2 + long;
    let text = std::str::from_utf8(d.get(at + 2..end)?).ok()?;
    let name = text.rsplit('/').next()?.strip_prefix(SKILL)?;
    let plain = !name.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'/');
    (plain && d.get(end + 1..end + 7)? == [1, 0, 0xFF, 0xFF, 0xFF, 0xFF]).then_some((name, end))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Darksiders II save".into());
    }
    let level = u32_at(d, LEVEL).filter(|n| (1..=TOP_LEVEL).contains(n)).ok_or("the hero's level could not be read")?;
    let purse = purse(d).ok_or("the hero's gilt could not be found in this save")?;
    let played = u32_at(d, PLAYED).unwrap_or(0);

    let mut b = Builder::new(d);
    // Cheat tools go past the game's limit: what the save has can stay.
    b.ranged(&["Hero", "Gilt"], purse, Kind::I32, 0, MOST_GILT.max(u32_at(d, purse).map_or(0, i64::from)));
    if let Some(coins) = only(d, COINS).and_then(|at| u32_at(d, at + COINS.len())) {
        b.info(&["Hero", "Boatman coins"], coins);
    }
    for (shown, id) in POTIONS {
        if let Some(at) = only(d, id).map(|at| at + id.len() + TO_COUNT).filter(|at| u32_at(d, *at).is_some_and(|n| i64::from(n) <= MOST_POTIONS)) {
            b.ranged(&["Hero", shown], at, Kind::I32, 0, MOST_POTIONS);
        }
    }
    b.info(&["Hero", "Level"], level);
    b.info(&["Hero", "Hours played"], (f64::from(played) / 360.0).round() / 10.0);

    if let Some(start) = only(d, SKILLS) {
        let end = d.len().min(start + SKILL_BYTES);
        let mut at = start + SKILLS.len();
        while at < end {
            let Some((name, points)) = skill_at(d, at) else {
                at += 1;
                continue;
            };
            if (1..=SKILL_POINTS).contains(&i64::from(d[points])) {
                b.ranged(&["Skills", &spaced(name).replace("Deaths", "Death's")], points, Kind::U8, 1, SKILL_POINTS);
            }
            at = points;
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as u16).to_le_bytes());
        out.extend(s.as_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.resize(0x46, 0);
        d[PLAYED..PLAYED + 4].copy_from_slice(&7200u32.to_le_bytes());
        d[LEVEL..LEVEL + 4].copy_from_slice(&12u32.to_le_bytes());
        text(&mut d, "Z1_MD1_Rm00");
        d.extend(MARK);
        for n in [1500i32, 94_074, 900] {
            d.extend(n.to_le_bytes());
        }
        d.extend(400f32.to_le_bytes());
        d.extend(300f32.to_le_bytes());
        d.extend([0; 16]);
        text(&mut d, "z0_world0");
        d[0x46 + 13 + TO_WORLD] = 8;
        for (_, id) in POTIONS {
            d.extend(id);
            d.extend([0; TO_COUNT]);
            d.extend(3u32.to_le_bytes());
        }
        d.extend(COINS);
        d.extend(7u32.to_le_bytes());
        d.extend(SKILLS);
        d.extend(3u32.to_le_bytes());
        for (name, points) in [("death/skill_teleport_slash", 2), ("death/skill_reaperform", 0), ("death/skill_ice_crows", 1)] {
            text(&mut d, name);
            d.extend([points, 1, 0, 0xFF, 0xFF, 0xFF, 0xFF, 1]);
        }
        d
    }

    #[test]
    fn coins_potions_and_skills_read_and_write() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Hero"], json!({"Gilt": 1500, "Boatman coins": 7, "Health potions": 3, "Wrath potions": 3, "Level": 12, "Hours played": 2.0}));
        assert_eq!(doc.view["Skills"], json!({"Teleport Slash": 2, "Ice Crows": 1}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Hero/Gilt", json!(50_000)).unwrap();
        doc.set("/Hero/Wrath potions", json!(5)).unwrap();
        doc.set("/Skills/Ice Crows", json!(3)).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Hero"]["Gilt"], 50_000);
        assert_eq!(again.view["Hero"]["Wrath potions"], 5);
        assert_eq!(again.view["Skills"]["Ice Crows"], 3);
        assert!(doc.set("/Skills/Ice Crows", json!(4)).is_err());
        assert!(!doc.editable.contains_key("/Hero/Level"));
        // The coins are counted from the inventory, not taken from the number beside the gilt.
        assert!(!doc.editable.contains_key("/Hero/Boatman coins"));
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = sample();
        for len in 0..d.len() {
            let _ = parse(&d[..len]);
        }
        assert!(parse(&d[..0x60]).is_err());
        let mut twice = d.clone();
        let mark = purse(&d).unwrap() - MARK.len();
        twice.splice(mark..mark, d[mark..mark + 60].to_vec());
        assert!(parse(&twice).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
