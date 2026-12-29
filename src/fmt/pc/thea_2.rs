//! Thea 2: The Shattering `PlayerProfile.ppsav`: a protobuf message with an entry for each god and
//! trait card that can be picked when a new game starts.

use super::super::fields::{Builder, Checksum};
use super::{Walk, ODD};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Thea 2 profile";
const GOD: &str = "GOD-";
const CARD: &str = "TRAIT_CARD-";
const GODS: [&str; 7] = ["DZIEVANNA", "HORZ", "LADA", "MAROVIT", "STRIBOG", "SVAROG", "ZORYA"];
/// The code of each trait card and the name shown.
const CARDS: [(&str, &str); 68] = [
    ("ALL_ENEMIES_ARE_MINE", "All enemies are mine"),
    ("BEST_MEAL_EVER", "Best meal ever"),
    ("CAMPING_GATHERING_RANGE", "Camping gathering range"),
    ("CRAFTERS_FLOCK", "Crafters flock"),
    ("ADD_CHARACTER_CRAFTSMAN", "Craftsman"),
    ("ADD_CHARACTER_CRAFTSMAN_GRAY", "Craftsman (gray)"),
    ("ADD_DEMON_YOUNG_HOHLICK_TRAIT", "Demon young hohlick"),
    ("DEMONIC_POSSESSION", "Demonic possession"),
    ("DWARF_CHILD", "Dwarf child"),
    ("ADD_DWARF_CLANLESS_SMITH_TRAIT", "Dwarf clanless smith"),
    ("EAGLE_EYE", "Eagle eye"),
    ("ADD_ELF_CHILD", "Elf child"),
    ("ADD_ELF_YOUNG_DRUID", "Elf young druid"),
    ("BASIC_EQUIPMENT", "Equipment"),
    ("FAMILY_ARMOUR", "Family armour"),
    ("FAMILY_WEAPON", "Family weapon"),
    ("FATHERS_TOOL", "Father's tool"),
    ("FOG_OF_KNOWLADGE", "Fog of knowledge"),
    ("FOUR_LEGS_FRIEND", "Four legs friend"),
    ("ADD_CHARACTER_GATHERER", "Gatherer"),
    ("ADD_CHARACTER_GATHERER_GRAY", "Gatherer (gray)"),
    ("GATHERERS_FLOCK", "Gatherers flock"),
    ("ADD_GOB_CHILD", "Gob child"),
    ("ADD_GOB_YOUNG_SKIRMISHER_TRAIT", "Gob young skirmisher"),
    ("HEALING_TOUCH", "Healing touch"),
    ("ADD_HUM_CHILDREN", "Hum children"),
    ("ADD_CHARACTER_HUNTER", "Hunter"),
    ("I_LIKE_FIGHT", "I like fight"),
    ("I_LIKE_GREEN", "I like green"),
    ("ADD_ICE_YOUNG_SNIEZYNKI_TRAIT", "Ice young sniezynki"),
    ("INNER_PEACE", "Inner peace"),
    ("JUMPING_FISH", "Jumping fish"),
    ("KINGS_TABLE", "King's table"),
    ("LOGIC_WALL", "Logic wall"),
    ("MAGIC_SCROLL", "Magic scroll"),
    ("MITHRIL_GOAT", "Mithril goat"),
    ("NATURAL_KNOWLEDGE", "Natural knowledge"),
    ("NEW_DAY", "New day"),
    ("BASIC_ONE_CRAFTING_TOOL", "One crafting tool"),
    ("BASIC_ONE_GATHERING_TOOL", "One gathering tool"),
    ("BASIC_ONE_JEWELLERY", "One jewellery"),
    ("BASIC_ONE_ROBE", "One robe"),
    ("BASIC_ONE_SHIELD", "One shield"),
    ("ADD_ORC_CHILD", "Orc child"),
    ("ADD_ORC_YOUNG_PLODDER_GATHERER", "Orc young plodder gatherer"),
    ("ADD_BASIC_PACK_FOOD", "Pack food"),
    ("RAFT", "Raft"),
    ("ADD_RAT", "Rat"),
    ("ADD_CHARACTER_SCAVENGER", "Scavenger"),
    ("ADD_CHARACTER_SCOUNDREL", "Scoundrel"),
    ("ADD_CHARACTER_SCOUNDREL_GRAY", "Scoundrel (gray)"),
    ("SEASONED_FOLLOWERS", "Seasoned followers"),
    ("ADD_CHARACTER_SHAMAN", "Shaman"),
    ("SMARTER_EVERY_DAY", "Smarter every day"),
    ("ADD_SNAKE_ROYAL", "Snake royal"),
    ("SOLAR_POWERED", "Solar powered"),
    ("ADD_SPIDER_GIANT", "Spider giant"),
    ("START_LOYALTY_DEMONS", "Start loyalty demons"),
    ("STRONG_ONE_PET_DOG", "Strong one pet dog"),
    ("BASIC_THREE_EQUIPMENT", "Three equipment"),
    ("TOUGH_GUY", "Tough guy"),
    ("TRUE_HEROES", "True heroes"),
    ("BASIC_TWENTY_SUPPLIES", "Twenty supplies"),
    ("ADD_CHARACTER_WARRIOR", "Warrior"),
    ("ADD_CHARACTER_WARRIOR_GRAY", "Warrior (gray)"),
    ("WISH_I_HAD_A_WELL", "Wish I had a well"),
    ("WOLF_ALFA", "Wolf alfa"),
    ("ADD_CHARACTER_ZERCA", "Zerca"),
];

struct Profile<'a> {
    name: &'a str,
    /// The code of each entry and where it is.
    open: Vec<(&'a str, Range<usize>)>,
    /// The god of the last game.
    god: Option<&'a str>,
    /// Where a new entry goes.
    end: usize,
}

fn read(d: &[u8]) -> Option<Profile<'_>> {
    let mut w = Walk::new(d);
    let mut p = Profile { name: "", open: vec![], god: None, end: 0 };
    while w.at < d.len() {
        let from = w.at;
        match w.varint()? {
            0x0A if from == 0 => {
                p.name = w.net_text()?;
                p.end = w.at;
            }
            0x22 => {
                let n = usize::try_from(w.varint()?).ok()?;
                let end = w.at.checked_add(n)?;
                if w.varint()? != 0x0A {
                    return None;
                }
                let code = w.net_text()?;
                if w.at != end || !(code.starts_with(GOD) || code.starts_with(CARD)) {
                    return None;
                }
                p.open.push((code, from..end));
                p.end = end;
            }
            0x2A => p.god = Some(w.net_text()?.strip_prefix(GOD)?),
            0x10 | 0x30 | 0x40 => {
                w.varint()?;
            }
            _ => return None,
        }
    }
    Some(p)
}

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&0x0A) && read(d).is_some_and(|p| p.open.iter().any(|(code, _)| code.starts_with(GOD)))
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (code, now) in changes {
        let p = read(d).ok_or(ODD)?;
        let place = p.open.iter().find(|(c, _)| *c == &**code).map(|(_, at)| at.clone());
        let end = p.end;
        match (now == "true", place) {
            (true, None) => {
                let n = u8::try_from(code.len()).ok().filter(|n| *n < 126).ok_or(ODD)?;
                d.splice(end..end, [&[0x22, n + 2, 0x0A, n], code.as_bytes()].concat());
            }
            (false, Some(at)) => {
                d.drain(at);
            }
            _ => {}
        }
    }
    Ok(())
}

/// "ZORYA" gives "Zorya".
fn name(code: &str) -> String {
    code.chars().take(1).chain(code.chars().skip(1).flat_map(char::to_lowercase)).collect()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let p = read(d).ok_or(ODD)?;
    let has = |code: &str| p.open.iter().any(|(c, _)| *c == code);
    let mut b = Builder::new(d);
    b.info(&["Profile", tx("Name")], p.name);
    // The god of the last game stays open, or the first one if there was no game yet.
    let kept = p.god.or_else(|| p.open.iter().find_map(|(code, _)| code.strip_prefix(GOD)));
    for god in GODS {
        if kept == Some(god) {
            b.info(&["Gods", &name(god), tx("Unlocked")], true);
            continue;
        }
        let code = format!("{GOD}{god}");
        b.choose_at(&["Gods", &name(god), tx("Unlocked")], has(&code), code);
    }
    for (card, name) in CARDS {
        let code = format!("{CARD}{card}");
        b.choose_at(&["Trait cards", name, tx("Unlocked")], has(&code), code);
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"\x0a\x05Guest\x10\x05\x22\x0a\x0a\x08GOD-LADA\x22\x11\x0a\x0fTRAIT_CARD-RAFT\x2a\x08GOD-LADA\x30\x05\x40\x00\x40\x01";

    #[test]
    fn entries_come_and_go() {
        assert!(looks(SAMPLE));
        let mut doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE);
        assert_eq!((&doc.view["Trait cards"]["Raft"]["Unlocked"], &doc.view["Gods"]["Horz"]["Unlocked"]), (&true.into(), &false.into()));
        doc.set("/Trait cards/Raft/Unlocked", false.into()).unwrap();
        doc.set("/Gods/Horz/Unlocked", true.into()).unwrap();
        assert!(doc.editable.get("/Gods/Lada/Unlocked").is_none());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out, b"\x0a\x05Guest\x10\x05\x22\x0a\x0a\x08GOD-LADA\x22\x0a\x0a\x08GOD-HORZ\x2a\x08GOD-LADA\x30\x05\x40\x00\x40\x01");
    }

    #[test]
    fn a_god_stays_and_the_name_comes_first() {
        let d = b"\x0a\x05Guest\x10\x05\x22\x0a\x0a\x08GOD-LADA";
        let mut doc = parse(d).unwrap();
        assert!(doc.editable.get("/Gods/Lada/Unlocked").is_none());
        doc.set("/Gods/Horz/Unlocked", true.into()).unwrap();
        assert!(looks(&doc.to_bytes().unwrap()));
        let mut bare = b"\x0a\x05Guest\x10\x05".to_vec();
        post(&mut bare, &[("GOD-LADA".into(), "true".into())]).unwrap();
        assert_eq!(read(&bare).unwrap().name, "Guest");
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("PlayerProfile.ppsav", SAMPLE, 30);
    }
}
