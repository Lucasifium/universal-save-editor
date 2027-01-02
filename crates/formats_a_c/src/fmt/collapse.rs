//! Collapse and Collapse: The Rage, `saveGame/profile.<name>/<level>_<n>.jpg`: a screenshot that
//! any picture viewer opens, then the save. The last 43 bytes are where the save starts and a sign.
//! A program that writes to the picture (a photo sorter adding its tags) moves the save, so the
//! picture's own end counts when the place is off.
//!
//! The save names every item once and gives the player a list of 16 bytes for each one held: which
//! name, how many, flags and the rounds loaded.

use super::bytes::{f32_at, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Collapse save";
const KIND_RAGE: &str = "Collapse: The Rage save";
const SIGN: &[u8; 39] = b"{3B73A8D9-3E4F-4d68-8AA3-6EC754FBA89F}\0";
const SIGN_RAGE: &[u8; 39] = b"{3B73A8D9-3E4F-4d68-8AA3-6EC754FBA8A0}\0";
/// The end of a picture.
const PICTURE_END: [u8; 2] = [0xFF, 0xD9];
/// The names of the items follow the place in the level.
const NAMES_WITHIN: usize = 1024;

/// Group, label, the game's name and how much can be carried, where it is known.
const ITEMS: [(&str, &str, &str, Option<i64>); 11] = [
    ("Ammo", tx("AK ammo"), "ak_ammo", Some(240)),
    ("Ammo", tx("Pistol ammo"), "gun_ammo", Some(150)),
    ("Ammo", tx("Shotgun ammo"), "shotgun_ammo", None),
    ("Ammo", tx("Sniper rifle ammo"), "sniper_ammo", None),
    ("Ammo", tx("Thunder ammo"), "thunder_ammo", None),
    ("Items", tx("Small health kits"), "health_small", None),
    ("Items", tx("Medium health kits"), "health_mid", None),
    ("Items", tx("Large health kits"), "health_big", None),
    ("Player", "Rage", "rage", None),
    ("Player", "Energy", "energy", None),
    ("Player", "Level", "level", None),
];

/// Where the save starts behind the picture.
fn start(d: &[u8]) -> Option<usize> {
    let end = d.len().checked_sub(SIGN.len() + 4)?;
    if !d.starts_with(&[0xFF, 0xD8]) || ![SIGN, SIGN_RAGE].into_iter().any(|s| d.ends_with(s)) {
        return None;
    }
    let after = |at: &usize| *at >= 4 && *at < end && d[at - 2..*at] == PICTURE_END;
    size_at(d, end).filter(after).or_else(|| Some(memchr::memmem::rfind(&d[..end], &PICTURE_END)? + 2))
}

/// A text with its length before it, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = at.checked_add(4)?.checked_add(size_at(d, at).filter(|n| (1..64).contains(n))?)?;
    let t = d.get(at + 4..end)?;
    t.iter().all(|c| (0x21..0x7F).contains(c)).then(|| std::str::from_utf8(t).ok().map(|t| (t, end)))?
}

/// The items' names from `at` on, and where they end.
fn names(d: &[u8], at: usize) -> Option<(Vec<&str>, usize)> {
    let count = size_at(d, at).filter(|n| (6..400).contains(n))?;
    let (mut out, mut p) = (Vec::with_capacity(count), at + 4);
    for _ in 0..count {
        let (name, end) = text(d, p)?;
        out.push(name);
        p = end;
    }
    Some((out, p))
}

struct Player<'a> {
    /// The health, with the most of it right after.
    health: usize,
    /// Each item's name and where its amount is.
    items: Vec<(&'a str, usize)>,
}

fn player(d: &[u8], from: usize) -> Option<Player<'_>> {
    let (names, p) = (from..from + NAMES_WITHIN).find_map(|at| names(d, at))?;
    if d.get(p + 4..p + 16)? != [&[0xFF; 8][..], &[0; 4]].concat() {
        return None;
    }
    // Who it is, where they stand and what they are doing.
    let (_, p) = text(d, p + 16)?;
    let (_, p) = text(d, p + 49)?;
    let (health, count) = (p + 4, size_at(d, p + 16)?);
    let ok = |v: f32| (0.0..100_000.0).contains(&v);
    if !ok(f32_at(d, health)?) || !ok(f32_at(d, health + 4)?) || count > names.len() {
        return None;
    }
    let items = (0..count).map(|i| p + 20 + 16 * i).map(|at| Some((*names.get(size_at(d, at)?)?, f32_at(d, at + 12).map(|_| at + 4)?)));
    Some(Player { health, items: items.collect::<Option<_>>()? })
}

/// The kind of save and its level.
fn level(d: &[u8], from: usize) -> Option<(&'static str, &str)> {
    if d.ends_with(SIGN) {
        Some((KIND, text(d, from + 44)?.0))
    } else {
        // Which campaign comes first.
        Some((KIND_RAGE, text(d, text(d, from + 32)?.1)?.0))
    }
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some_and(|at| level(d, at).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let from = start(d).ok_or(problem!(OtherFile, "Not a Collapse save"))?;
    let (kind, level) = level(d, from).ok_or(problem!(OtherFile, "Not a Collapse save"))?;
    let mut b = Builder::new(d);
    b.info(&["Save", "Level"], level);
    // The start of a level is kept without a player.
    if let Some(player) = player(d, from) {
        let most = f32_at(d, player.health + 4).unwrap_or(0.0);
        b.ranged(&["Player", "Health"], player.health, Kind::F32, 1, (most as i64).max(1));
        b.info(&["Player", "Max health"], f64::from(most));
        for (group, label, name, most) in ITEMS {
            let Some(at) = player.items.iter().find(|i| i.0 == name).map(|i| i.1) else { continue };
            let now = f32_at(d, at).unwrap_or(0.0);
            match most {
                Some(most) => _ = b.ranged(&[group, label], at, Kind::F32, 0, most.max(now.ceil() as i64)),
                None => b.info(&[group, label], f64::from(now)),
            }
        }
    }
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put_text(d: &mut Vec<u8>, t: &str) {
        d.extend((t.len() as u32).to_le_bytes());
        d.extend(t.as_bytes());
    }

    fn sample(rage: bool) -> Vec<u8> {
        let mut d = b"\xFF\xD8\xFF\xE0picture\xFF\xD9".to_vec();
        let from = d.len();
        d.resize(from + if rage { 32 } else { 44 }, 0);
        if rage {
            put_text(&mut d, "story");
        }
        put_text(&mut d, "tutorial");
        d.extend([0; 40]);
        let names = ["health_small", "health_mid", "ak_ammo", "gun_ammo", "rage", "rodan_sword"];
        d.extend((names.len() as u32).to_le_bytes());
        names.iter().for_each(|n| put_text(&mut d, n));
        d.extend([1, 0, 0, 0]);
        d.extend([[0xFF; 4], [0xFF; 4], [0; 4]].concat());
        put_text(&mut d, "rodan");
        d.extend([0; 49]);
        put_text(&mut d, "sword");
        d.extend([0xFF; 4]);
        d.extend([56.25f32, 60.0].iter().flat_map(|v| v.to_le_bytes()));
        d.extend([0, 0, 0, 0, 5, 0, 0, 0]);
        for (name, amount) in [(2u32, 98.0f32), (3, 60.0), (0, 7.0), (4, 12.5), (5, 1.0)] {
            d.extend(name.to_le_bytes());
            d.extend(amount.to_le_bytes());
            d.extend([0; 8]);
        }
        d.extend(b"the rest");
        d.extend((from as u32).to_le_bytes());
        d.extend(if rage { SIGN_RAGE } else { SIGN });
        d
    }

    #[test]
    fn health_and_ammo_change() {
        for (rage, kind) in [(false, KIND), (true, KIND_RAGE)] {
            let raw = sample(rage);
            let mut doc = reader::fmt::parse_binary(&raw).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (kind, raw.clone()));
            assert_eq!(doc.view["Save"]["Level"], "tutorial");
            assert_eq!(doc.view["Player"], json!({"Health": 56.25, "Max health": 60.0, "Rage": 12.5}));
            assert_eq!(doc.view["Items"], json!({"Small health kits": 7.0}));
            doc.set("/Player/Health", json!(60)).unwrap();
            doc.set("/Ammo/AK ammo", json!(240)).unwrap();
            assert!(doc.set("/Ammo/Pistol ammo", json!(151)).is_err() && doc.set("/Player/Health", json!(61)).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), raw.len());
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    /// Tags added to the picture push the save away from where the file says it starts.
    #[test]
    fn a_picture_with_added_tags_still_opens() {
        let mut d = sample(false);
        d.splice(4..4, [7; 500]);
        assert_eq!(parse(&d).unwrap().view["Ammo"]["AK ammo"], 98.0);
    }

    #[test]
    fn a_plain_picture_is_refused() {
        let d = sample(true);
        assert!(!looks(&d[..d.len() - 1]) && !looks(&d[1..]));
        // The sign of the other game.
        let mut d = sample(true);
        let sign = d.len() - SIGN.len();
        d[sign..].copy_from_slice(SIGN);
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(true), 30);
    }
}
