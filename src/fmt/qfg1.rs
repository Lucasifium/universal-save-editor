//! Quest for Glory I (Hero's Quest), the first edition with 16 colors: `GLORYSG.000` and on. The
//! save holds the whole memory of the game like that of King's Quest IV, and the hero is a run of
//! the global variables. Read for version 1.200, the last one.

use super::bytes::u16_at;
use super::fields::{Builder, Checksum, Kind};
use super::sierra_sci0::{globals, memory, put, Names};
use crate::tree::TreeDoc;

pub const KIND: &str = "Quest for Glory I save";
const GAME: Names = Names { base: 0x1570, player: "egoObj", game: "Glory" };
const SCORE: usize = 15;
const MAX_SCORE: usize = 16;
const DAY: usize = 132;
const TYPE: usize = 136;
const STATS: usize = 139;
const EXPERIENCE: usize = 13;
const SPELLS_AT: usize = 17;
const ITEMS_AT: usize = 441;
const LAST: usize = ITEMS_AT + 41;
const STATS_AND_SKILLS: [(&str, &str); 13] = [
    ("Attributes", "Strength"),
    ("Attributes", "Intelligence"),
    ("Attributes", "Agility"),
    ("Attributes", "Vitality"),
    ("Attributes", "Luck"),
    ("Skills", "Weapon use"),
    ("Skills", "Parry"),
    ("Skills", "Dodge"),
    ("Skills", "Stealth"),
    ("Skills", "Pick locks"),
    ("Skills", "Throwing"),
    ("Skills", "Climbing"),
    ("Skills", "Magic"),
];
const SPELLS: [&str; 8] = ["Open", "Detect magic", "Trigger", "Dazzle", "Zap", "Calm", "Flame dart", "Fetch"];
/// What the hero can have any number of. Things a quest turns on stay out.
const ITEMS: [(usize, &str); 9] = [
    (1, "Silver"),
    (2, "Gold"),
    (3, "Food rations"),
    (7, "Daggers"),
    (22, "Flowers"),
    (30, "Magic mushrooms"),
    (34, "Healing potions"),
    (35, "Mana potions"),
    (36, "Vigor potions"),
];

/// Memory and the place of its global variables, if the hero in it makes sense.
fn open(d: &[u8]) -> Option<(Vec<u8>, usize)> {
    if d.get(4..9)? != b"1.200" {
        return None;
    }
    let (m, _) = memory(d)?;
    let vars = globals(&m, &GAME)?;
    let var = |n: usize| u16_at(&m, vars + 2 * n);
    let sound = var(LAST).is_some() && var(TYPE)? <= 2 && var(MAX_SCORE)? == 500 && (0..13).chain(SPELLS_AT..SPELLS_AT + 8).all(|i| var(STATS + i).is_some_and(|v| v <= 100));
    sound.then_some((m, vars))
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (m, vars) = open(d).ok_or(problem!(OtherFile, "not a Quest for Glory I save"))?;
    let at = |n: usize| vars + 2 * n;
    let mut b = Builder::new(&m);
    b.inside(d, put);
    let class = ["Fighter", "Magic user", "Thief"][usize::from(u16_at(&m, at(TYPE)).unwrap_or(0))];
    b.info(&["Hero", "Class"], class);
    b.info(&["Hero", "Day"], u16_at(&m, at(DAY)).unwrap_or(0));
    b.ranged(&["Hero", "Score"], at(SCORE), Kind::U16, 0, 500);
    b.ranged(&["Hero", "Experience"], at(STATS + EXPERIENCE), Kind::U16, 0, 9999);
    // The most the game allows with every attribute at 100. It lowers what is too much by itself.
    for (i, label, most) in [(1, "Health", 200), (2, "Stamina", 400), (3, "Magic points", 100)] {
        b.ranged(&["Hero", label], at(STATS + EXPERIENCE + i), Kind::U16, 0, most);
    }
    for (i, (group, label)) in STATS_AND_SKILLS.iter().enumerate() {
        b.ranged(&[group, label], at(STATS + i), Kind::U16, 0, 100);
    }
    for (i, label) in SPELLS.iter().enumerate() {
        b.ranged(&["Spells", label], at(STATS + SPELLS_AT + i), Kind::U16, 0, 100);
    }
    for (i, label) in ITEMS {
        b.ranged(&["Items", label], at(ITEMS_AT + i), Kind::U16, 0, 999);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = super::super::sierra_sci0::tests::build(&GAME, 0x800, &[(SCORE, 147), (MAX_SCORE, 500), (DAY, 4), (TYPE, 1), (STATS, 28), (STATS + 13, 205), (STATS + 14, 38), (STATS + 21, 12), (ITEMS_AT + 1, 35)]);
        d[4..14].copy_from_slice(b"1.200    \n");
        d
    }

    #[test]
    fn the_hero_reads_and_changes() {
        let d = sample();
        assert!(looks(&d) && !super::super::sierra_sci0::looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Hero"]["Class"], &doc.view["Attributes"]["Strength"], &doc.view["Spells"]["Zap"], &doc.view["Items"]["Silver"]), (&json!("Magic user"), &json!(28), &json!(12), &json!(35)));
        doc.set("/Spells/Fetch", 40.into()).unwrap();
        doc.set("/Items/Gold", 300.into()).unwrap();
        assert!(doc.set("/Skills/Parry", 101.into()).is_err());
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for at in 0..d.len() {
            let _ = parse(&d[..at]);
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("GLORYSG.000", &sample(), 30);
    }
}
