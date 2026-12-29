//! The Darkness II `CONTINUE.SAV`, unpacked: the level's objects, each with its type, the length
//! of its text and `Name=value` lines. Jackie's belongings are in it twice: as they are and as
//! they were when the level began. The first is shown; the game goes back to the second when the
//! level is started again.

use super::super::spans::{self, u32_at, Kind, Span};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use serde_json::{json, Map, Value};

const KIND: &str = "The Darkness II save";
const OBJECT: &[u8] = b"\x20\0\0\0/D2/Types/Game/D2PlayerInventory";
const LEVELS: &[u8] = b"/D2/Levels/";
/// The game's own numbers have 32 bits.
const NUMBER: Kind = Kind::Number(0, i32::MAX as i64);

const AMMO: [(&str, &str); 7] = [
    ("PistolAmmo", tx("Pistol ammo")),
    ("AssaultRifleAmmo", tx("Assault rifle ammo")),
    ("ShotgunAmmo", tx("Shotgun shells")),
    ("SniperRifleAmmo", tx("Sniper rifle ammo")),
    ("SMGAmmo", tx("SMG ammo")),
    ("GasCanAmmo", tx("Gas cans")),
    ("DarknessGunAmmo", tx("Darkness gun ammo")),
];

/// The place of the text's length, and the text.
fn belongings(d: &[u8]) -> Option<(usize, &str)> {
    let at = memchr::memmem::find(d, OBJECT)? + OBJECT.len();
    let text = d.get(at + 4..)?.get(..u32_at(d, at)? as usize)?;
    Some((at, std::str::from_utf8(text).ok()?))
}

pub fn looks(d: &[u8]) -> bool {
    d.get(8..8 + LEVELS.len()) == Some(LEVELS) && belongings(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (size, text) = belongings(d).ok_or(ODD)?;
    let start = size + 4;
    let (mut view, mut found) = (Map::new(), vec![]);
    let mut add = |group: &str, label: &str, at: usize, value: &str, kind: Kind| {
        if let Some(v) = spans::read(value.as_bytes(), kind) {
            let list = view.entry(group).or_insert_with(|| json!({}));
            let row = group == "Relics";
            list[label] = if row { json!({ "Found": v }) } else { v };
            let from = start + at;
            found.push((format!("/{group}/{label}{}", if row { "/Found" } else { "" }), Span { at: vec![from..from + value.len()], lengths: vec![size], kind }));
        }
    };
    let (mut at, mut last, mut relic, mut talents) = (0, "", 0, Map::new());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        let value = at + line.find('=').map_or(0, |i| i + 1);
        match trimmed.split_once('=') {
            Some(("PlayerHealth", v)) => add("Player", "Health", value, v, NUMBER),
            Some(("XP", v)) => add("Player", "Experience", value, v, NUMBER),
            Some(("Essence", v)) => add("Player", "Dark Essence", value, v, NUMBER),
            Some(("TalentPoints", v)) => add("Player", "Talent points", value, v, NUMBER),
            Some(("IsNewGamePlus", v)) => add("Player", "New Game Plus", value, v, Kind::Tick),
            Some(("type" | "Talent", v)) => last = v.rsplit('/').next().unwrap_or(v).trim_end_matches("Talent"),
            Some(("amount", v)) => {
                if let Some((_, label)) = AMMO.iter().find(|(id, _)| *id == last) {
                    add("Ammo", label, value, v, NUMBER);
                }
            }
            Some(("Level", v)) => {
                talents.insert(super::super::uprops::spaced(last), json!({ "Level": v.parse::<i64>().unwrap_or(0) }));
            }
            Some(("RelicsFound", _)) => relic = 1,
            _ if relic > 0 => match trimmed.trim_end_matches(',') {
                v @ ("0" | "1") => {
                    let from = at + line.find(v).unwrap_or(0);
                    add("Relics", &format!("Relic {relic}"), from, v, Kind::Tick);
                    relic += 1;
                }
                _ => relic = 0,
            },
            _ => {}
        }
        at += line.len();
    }
    let level = u32_at(d, 4).and_then(|n| d.get(8..8 + n as usize)).map(String::from_utf8_lossy).unwrap_or_default();
    let level = level.rsplit('/').next().unwrap_or_default().trim_end_matches(".level").to_string();
    view.insert("Save".into(), json!({ "Level": level }));
    if !talents.is_empty() {
        view.insert("Talents".into(), talents.into());
    }
    Ok(spans::finish(d, Value::Object(view), found, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::darkness2::{open, sample};

    fn plain() -> Vec<u8> {
        let text = |inside: &str| {
            let t = format!("PlayerID=0\nAmmoEx={{\n    {{\n        type=/D2/Weapons/Ammo/PistolAmmo\n        amount=7\n    }}\n}}\nXP=290\n{inside}PlayerHealth=200\nJACKIE={{\n    Rank=1\n    Essence=993\n    TalentPoints=12\n    Talents={{\n        {{\n            Talent=/D2/Types/Talents/Demonic/DarkLife\n            Level=1\n        }}\n    }}\n}}\nIsNewGamePlus=0\nRelicsFound={{\n    1,\n    0\n}}\nLowestDifficulty=NORMAL\n");
            [OBJECT, &(t.len() as u32).to_le_bytes(), t.as_bytes()].concat()
        };
        let mut d = b"\x13\0\0\0\x1c\0\0\0/D2/Levels/Hub/HubMain.level\0\0\0\0".to_vec();
        for i in 0..900 {
            d.extend(format!("Position={{{}.{},6.2,48.3}}\nHasPortConnections=1\n", i * 7 % 91, i * i % 97).bytes());
        }
        [d, text(""), vec![0; 8], text("IsLevelStartInventory=1\n")].concat()
    }

    #[test]
    fn essence_changes_through_the_key_and_the_sum() {
        let file = sample(&plain(), "1234567890");
        let (key, d) = open(&file).unwrap();
        assert_eq!(d, plain());
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Save"]["Level"], &t.view["Talents"]["Dark Life"]["Level"]), (&"HubMain".into(), &1.into()));
        t.set("/Player/Dark Essence", 25_000.into()).unwrap();
        t.set("/Ammo/Pistol ammo", 42.into()).unwrap();
        t.set("/Relics/Relic 2/Found", true.into()).unwrap();
        let (_, new) = open(&crate::fmt::darkness2::pack(&key, &t.to_bytes().unwrap())).unwrap();
        assert_eq!(new.len(), d.len() + 3);
        let view = parse(&new).unwrap().view;
        assert_eq!((&view["Player"]["Dark Essence"], &view["Player"]["Talent points"]), (&25_000.into(), &12.into()));
        assert_eq!((&view["Ammo"]["Pistol ammo"], &view["Relics"]["Relic 2"]["Found"]), (&42.into(), &true.into()));
        // The belongings from the start of the level stay.
        assert!(memchr::memmem::rfind(&new, b"Essence=993").is_some());
    }

    #[test]
    fn damaged_files_are_refused() {
        let mut file = sample(&plain(), "1234567890");
        let at = file.len() / 2;
        file[at] ^= 1;
        assert!(open(&file).is_none());
        assert!(open(&file[..60]).is_none());
        assert_eq!(open(&sample(&plain(), "98765432")).unwrap().1, plain());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("CONTINUE.SAV", &sample(&plain(), "1234567890"), 30);
    }
}
