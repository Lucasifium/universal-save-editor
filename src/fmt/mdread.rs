//! Metroid Dread (Switch): `common.bmssv` in a `profile` folder.
//!
//! Sections of named values, each value with the 64-bit id of its type. There are no sizes or
//! checks, so a value can be added at the end of a section. The item names follow KhaosVoid's
//! MDSaveEditor (BSD-3-Clause).

use super::fields::{Builder, Checksum};
use crate::i18n::tx;
use crate::tree::{TreeDoc, Within};
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Metroid Dread save";
const MAGIC: [u8; 12] = [0xD0, 0xBE, 0x2F, 0x66, 0x27, 0x8B, 0xC8, 0x19, 3, 0, 1, 0];
/// What stands between the name of a section and the number of its values.
const SECTION: [u8; 20] = [0xBD, 0x14, 0x06, 0x45, 0x6F, 0x93, 0xA3, 0xF7, 1, 0, 0, 0, 0xED, 0x21, 0xC6, 0x2C, 0x3C, 0x8D, 0x27, 0xD7];
const FLOAT: [u8; 8] = [0x51, 0x8A, 0xD6, 0x5E, 0xBA, 0x59, 0x74, 0x93];
const BOOL: [u8; 8] = [0x2B, 0x1A, 0x8B, 0x33, 0xDE, 0x7B, 0x0C, 0x6A];
const INT: [u8; 8] = [0x1D, 0x4F, 0x06, 0x0F, 0x13, 0x3F, 0x1E, 0x29];
const TEXT: [u8; 8] = [0xE0, 0xD4, 0xE7, 0x13, 0xF7, 0x81, 0x97, 0x79];

const ENERGY: &str = "ITEM_CURRENT_LIFE";
const PLAY_TIME: &str = "TotalPlayTime";

/// What's carried now, the most of it, their names, and the start and the end of the game's own range.
const SUPPLIES: [(&str, &str, &str, &str, i64, i64); 3] = [
    (ENERGY, "ITEM_MAX_LIFE", "Energy", "Maximum energy", 99, 1299),
    ("ITEM_WEAPON_MISSILE_CURRENT", "ITEM_WEAPON_MISSILE_MAX", "Missiles", "Maximum missiles", 15, 275),
    ("ITEM_WEAPON_POWER_BOMB_CURRENT", "ITEM_WEAPON_POWER_BOMB_MAX", "Power Bombs", "Maximum Power Bombs", 0, 15),
];

const ABILITIES: [(&str, &str); 24] = [
    ("ITEM_VARIA_SUIT", "Varia Suit"),
    ("ITEM_GRAVITY_SUIT", "Gravity Suit"),
    ("ITEM_WEAPON_CHARGE_BEAM", "Charge Beam"),
    ("ITEM_WEAPON_DIFFUSION_BEAM", "Diffusion Beam"),
    ("ITEM_WEAPON_WIDE_BEAM", "Wide Beam"),
    ("ITEM_WEAPON_PLASMA_BEAM", "Plasma Beam"),
    ("ITEM_WEAPON_WAVE_BEAM", "Wave Beam"),
    ("ITEM_WEAPON_GRAPPLE_BEAM", "Grapple Beam"),
    ("ITEM_WEAPON_SUPER_MISSILE", "Super Missile"),
    ("ITEM_WEAPON_ICE_MISSILE", "Ice Missile"),
    ("ITEM_MULTILOCKON", "Storm Missile"),
    ("ITEM_MORPH_BALL", "Morph Ball"),
    ("ITEM_WEAPON_BOMB", "Bomb"),
    ("ITEM_WEAPON_LINE_BOMB", "Cross Bomb"),
    ("ITEM_WEAPON_POWER_BOMB", "Power Bomb"),
    ("ITEM_FLOOR_SLIDE", "Slide"),
    ("ITEM_MAGNET_GLOVE", "Spider Magnet"),
    ("ITEM_SPEED_BOOSTER", "Speed Booster"),
    ("ITEM_DOUBLE_JUMP", "Spin Boost"),
    ("ITEM_SPACE_JUMP", "Space Jump"),
    ("ITEM_SCREW_ATTACK", "Screw Attack"),
    ("ITEM_OPTIC_CAMOUFLAGE", "Phantom Cloak"),
    ("ITEM_GHOST_AURA", "Flash Shift"),
    ("ITEM_SONAR", "Pulse Radar"),
];

const AREAS: [(&str, &str); 9] = [
    ("s010_cave", "Artaria"),
    ("s020_magma", "Cataris"),
    ("s030_baselab", "Dairon"),
    ("s040_aqua", "Burenia"),
    ("s050_forest", "Ghavoran"),
    ("s060_quarantine", "Elun"),
    ("s070_basesanc", "Ferenia"),
    ("s080_shipyard", "Hanubia"),
    ("s090_skybase", "Itorash"),
];

#[derive(Clone, PartialEq, Debug)]
enum Held {
    Float(f32),
    Bool(bool),
    Int(u32),
    Text(String),
}

struct Named {
    name: String,
    held: Held,
    /// Where the value itself is.
    at: Range<usize>,
}

struct Section {
    /// Where the number of values is, and where the last one ends.
    count: usize,
    end: usize,
    values: Vec<Named>,
}

impl Section {
    fn get(&self, name: &str) -> Option<&Named> {
        self.values.iter().find(|v| v.name == name)
    }

    fn number(&self, name: &str) -> i64 {
        match self.get(name).map(|v| &v.held) {
            Some(Held::Float(f)) => f.floor() as i64,
            _ => 0,
        }
    }
}

fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let s = d.get(at..)?;
    let n = s.iter().position(|&b| b == 0)?;
    Some((std::str::from_utf8(&s[..n]).ok()?.to_string(), at + n + 1))
}

fn four(d: &[u8], at: usize) -> Option<[u8; 4]> {
    d.get(at..at + 4)?.try_into().ok()
}

/// A section whose values are all of the plain types.
fn section(d: &[u8], name: &str) -> Option<Section> {
    let head = [name.as_bytes(), &[0], &SECTION].concat();
    // Another section's name can end the same way.
    let whole = |i: usize| i > 0 && d[i - 1] != b'_';
    let start = d.windows(head.len()).enumerate().find(|&(i, w)| w == head && whole(i))?.0;
    let count = start + head.len();
    let mut at = count + 4;
    let mut values = vec![];
    for _ in 0..u32::from_le_bytes(four(d, count)?) {
        let name;
        (name, at) = text(d, at)?;
        let kind: [u8; 8] = d.get(at..at + 8)?.try_into().ok()?;
        at += 8;
        let from = at;
        let held = match kind {
            FLOAT => Held::Float(f32::from_le_bytes(four(d, at)?)),
            INT => Held::Int(u32::from_le_bytes(four(d, at)?)),
            BOOL => Held::Bool(*d.get(at)? == 1),
            TEXT => {
                let (s, end) = text(d, at)?;
                at = end;
                Held::Text(s)
            }
            _ => return None,
        };
        at += match held {
            Held::Float(_) | Held::Int(_) => 4,
            Held::Bool(_) => 1,
            Held::Text(_) => 0,
        };
        values.push(Named { name, held, at: from..at });
    }
    Some(Section { count, end: at, values })
}

const ITEMS: &str = "PLAYER_INVENTORY";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MAGIC) && section(d, ITEMS).is_some_and(|s| s.get(ENERGY).is_some())
}

/// The time as the list of saves shows it.
fn clock(seconds: i64) -> String {
    format!(" / {:02}:{:02}:{:02} / ", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// Each tag is the game's own name of a value.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let bad = || String::from("the save can't be read back");
    let put = |d: &mut Vec<u8>, name: &str, v: f32| -> Result<(), String> {
        let s = section(d, ITEMS).ok_or_else(bad)?;
        if let Some(old) = s.get(name) {
            let at = old.at.clone();
            d[at].copy_from_slice(&v.to_le_bytes());
        } else {
            let n = s.values.len() as u32 + 1;
            d.splice(s.end..s.end, [name.as_bytes(), &[0], &FLOAT, &v.to_le_bytes()].concat());
            d[s.count..s.count + 4].copy_from_slice(&n.to_le_bytes());
        }
        Ok(())
    };
    for (tag, v) in chosen.iter().filter(|(tag, _)| **tag != *PLAY_TIME) {
        let n = match v.as_str() {
            "true" => 1.0,
            "false" => 0.0,
            v => v.parse::<u16>().map_err(|_| problem!(Whole))?.into(),
        };
        put(d, tag, n)?;
    }
    // Nobody carries more than the most they can.
    let s = section(d, ITEMS).ok_or_else(bad)?;
    for (now, most, ..) in SUPPLIES {
        if s.number(now) > s.number(most) && chosen.iter().any(|(tag, _)| **tag == *now || **tag == *most) {
            put(d, now, s.number(most) as f32)?;
        }
    }
    if let Some((_, v)) = chosen.iter().find(|(tag, _)| **tag == *PLAY_TIME) {
        let n = v.parse::<i64>().map_err(|_| problem!(Whole))?;
        let s = section(d, "GAME").ok_or_else(bad)?;
        let old = s.number(PLAY_TIME);
        for name in [PLAY_TIME, "TotalCummulativePlayTime"] {
            let Some(v) = s.get(name) else { continue };
            // The second one also counts what was played and not saved.
            let n = if name == PLAY_TIME { n } else { n.saturating_add(s.number(name).saturating_sub(old)) };
            d[v.at.clone()].copy_from_slice(&(n.max(0) as f32).to_le_bytes());
        }
        if let Some(Named { held: Held::Text(line), at, .. }) = s.get("Description") {
            let line = line.replace(&clock(old), &clock(n));
            d.splice(at.start..at.end - 1, line.into_bytes());
        }
    }
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Metroid Dread save").into());
    }
    let items = section(d, ITEMS).ok_or(problem!(OtherFile, "not a layout of the game that is known"))?;
    let mut b = Builder::new(d);
    if let Some(s) = section(d, "PLAYER") {
        if let Some(Held::Text(id)) = s.get("ScenarioID").map(|v| &v.held) {
            b.info(&["Samus", "Area"], AREAS.iter().find(|a| a.0 == id).map_or(id.as_str(), |a| a.1));
        }
    }
    if let Some(s) = section(d, "GAME").filter(|s| s.get(PLAY_TIME).is_some()) {
        let n = s.number(PLAY_TIME);
        b.count(&["Samus", "Play time (seconds)"], n, 0, n.max(359_999), PLAY_TIME.into());
    }
    for (now, most, name, most_name, low, high) in SUPPLIES {
        let (n, m) = (items.number(now), items.number(most));
        b.count(&["Samus", name], n, low.min(1).min(n), high.max(n), now.into());
        b.count(&["Samus", most_name], m, low.min(m), high.max(m), most.into());
    }
    for (id, name) in ABILITIES {
        let path = ["Abilities", name, "Owned"];
        b.choose(&path, id.into());
        b.info(&path, items.number(id) != 0);
    }
    let mut doc = b.finish_with(KIND, Checksum::None, Some(apply));
    doc.rule(Arc::new(Within(SUPPLIES.iter().map(|s| (format!("/Samus/{}", s.2), format!("/Samus/{}", s.3))).collect())));
    Ok(doc.with_note(tx("Close the game or emulator first. Abilities you add early can open areas out of order, so keep a copy of the save.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn small() -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        let mut open = |name: &str, values: &[(&str, [u8; 8], &[u8])]| {
            d.extend([name.as_bytes(), &[0], &SECTION, &(values.len() as u32).to_le_bytes()].concat());
            for (n, kind, v) in values {
                d.extend([n.as_bytes(), &[0], kind, v].concat());
            }
        };
        let f = |n: f32| n.to_le_bytes();
        open("X_PLAYER", &[("A", INT, &[1, 0, 0, 0])]);
        open("PLAYER", &[("ScenarioID", TEXT, b"s040_aqua\0"), ("B", BOOL, &[1])]);
        open("GAME", &[("Description", TEXT, b"[x] / 00:58:23 /   0% \0"), (PLAY_TIME, FLOAT, &f(3503.9)), ("TotalCummulativePlayTime", FLOAT, &f(3736.7))]);
        open(ITEMS, &[(ENERGY, FLOAT, &f(150.0)), ("ITEM_MAX_LIFE", FLOAT, &f(199.0)), ("ITEM_MORPH_BALL", FLOAT, &f(1.0))]);
        d.extend(b"tail");
        d
    }

    #[test]
    fn values_change_and_join() {
        let d = small();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Samus"]["Area"], "Burenia");
        assert!(doc.set("/Samus/Energy", 1299.into()).is_err());
        for (p, v) in [("/Samus/Maximum energy", 299.into()), ("/Samus/Energy", 299.into()), ("/Samus/Play time (seconds)", 36_005.into())] {
            doc.set(p, v).unwrap();
        }
        doc.set("/Abilities/Morph Ball/Owned", false.into()).unwrap();
        doc.set("/Abilities/Wide Beam/Owned", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Samus"]["Energy"], 299);
        assert_eq!(again.view["Samus"]["Play time (seconds)"], 36_005);
        assert_eq!(again.view["Abilities"]["Morph Ball"]["Owned"], false);
        assert_eq!(again.view["Abilities"]["Wide Beam"]["Owned"], true);
        assert!(doc.reshaped() && doc.agrees_with(&again) && out.ends_with(b"tail"));
        assert_eq!(section(&out, "GAME").unwrap().get("Description").unwrap().held, Held::Text("[x] / 10:00:05 /   0% ".into()));
        assert_eq!(section(&out, "GAME").unwrap().number("TotalCummulativePlayTime"), 36_238);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    /// Real `common.bmssv` files below the folder `DREAD_SAVES`: they read, stay the same, and
    /// every edit reads back.
    #[test]
    #[ignore]
    fn real_saves() {
        fn files(at: std::path::PathBuf, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(at).unwrap().flatten() {
                match e.path() {
                    p if p.is_dir() => files(p, out),
                    p if p.file_name().is_some_and(|n| n == "common.bmssv") => out.push(p),
                    _ => {}
                }
            }
        }
        let mut found = vec![];
        files(std::env::var("DREAD_SAVES").expect("DREAD_SAVES").into(), &mut found);
        assert!(!found.is_empty());
        for f in &found {
            let d = std::fs::read(f).unwrap();
            // The game keeps a file with nothing in it before the first save.
            if d.len() < 1000 {
                assert!(!looks(&d));
                continue;
            }
            let doc = parse(&d).unwrap_or_else(|e| panic!("{f:?}: {e}"));
            assert_eq!(doc.to_bytes().unwrap(), d);
            let mut all = parse(&d).unwrap();
            for (p, _) in doc.editable.iter() {
                let new: Value = match doc.view.pointer(&p).unwrap() {
                    Value::Bool(b) => (!b).into(),
                    Value::Number(n) if p.contains("Maximum") => n.as_i64().unwrap().max(14).into(),
                    Value::Number(n) => (n.as_i64().unwrap() / 2 + 1).into(),
                    v => panic!("{p}: {v}"),
                };
                all.set(&p, new).unwrap();
            }
            let again = parse(&all.to_bytes().unwrap()).unwrap();
            for (p, _) in doc.editable.iter() {
                assert_eq!(all.view.pointer(&p), again.view.pointer(&p), "{p}");
            }
            assert!(all.reshaped() && all.agrees_with(&again));
        }
        println!("{} saves, the last {}", found.len(), parse(&std::fs::read(found.last().unwrap()).unwrap()).unwrap().view);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("small", &small(), 30);
    }
}
