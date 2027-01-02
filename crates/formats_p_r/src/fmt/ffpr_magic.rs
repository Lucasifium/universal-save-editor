//! Learning and forgetting spells in Final Fantasy I, III and IV Pixel Remaster.
//!
//! A character keeps each known spell in several places that agree with each other: the ability
//! list, the order the spells were learned in (as content ids), the list of each battle command
//! that casts them, and in FF I and III one of three slots per spell level.

use serde_json::{json, Value};

/// A school of magic: its first and last ability id.
type School = (i64, i64);

/// The spells of one game: what the content id adds to the ability id, and the schools.
/// FF I mixes white and black magic (four of each per level), so its schools are told by `school`.
struct Magic {
    offset: i64,
    schools: &'static [School],
    /// Spells per level across a school; 0 where spells take no slots.
    per_level: i64,
}

fn magic(game: u8) -> Option<Magic> {
    Some(match game {
        1 => Magic { offset: 208, schools: &[(5, 68)], per_level: 8 },
        3 => Magic { offset: 201, schools: &[(6, 29), (30, 53), (54, 61)], per_level: 3 },
        4 => Magic { offset: 310, schools: &[(6, 29), (33, 56), (61, 75)], per_level: 0 },
        _ => return None,
    })
}

/// Which school a spell belongs to and its level (0 without levels); `None` for anything else.
fn school(game: u8, id: i64) -> Option<(usize, i64)> {
    let m = magic(game)?;
    let i = m.schools.iter().position(|s| (s.0..=s.1).contains(&id))?;
    let n = id - m.schools[i].0;
    Some(match game {
        // White then black, four of each per level.
        1 => ((n % 8 / 4) as usize, n / 8 + 1),
        // One summon per level.
        3 if i == 2 => (i, n + 1),
        _ => (i, if m.per_level > 0 { n / m.per_level + 1 } else { 0 }),
    })
}

pub fn level(game: u8, id: i64) -> i64 {
    school(game, id).map_or(0, |s| s.1)
}

fn ability(v: &Value) -> Option<i64> {
    v.get("abilityId")?.as_i64()
}

fn list<'a>(who: &'a Value, p: &str) -> Option<&'a Vec<Value>> {
    who.pointer(p)?.as_array()
}

const KNOWN: &str = "/abilityList/target";
const ORDER: &str = "/additionOrderOwnedAbilityIds/target";
const SLOTS: &str = "/abilitySlotDataList/target";
const COMMANDS: &str = "/abilityDictionary/values";

pub fn knows(who: &Value, id: i64) -> bool {
    list(who, KNOWN).is_some_and(|a| a.iter().any(|v| ability(v) == Some(id)))
}

/// The spells this character can be given: every spell of each school they already know one of.
/// Empty when the game isn't covered or the save doesn't hold its spells as described above.
pub fn spells(who: &Value, game: u8) -> Vec<i64> {
    let (Some(m), Some(known), Some(order)) = (magic(game), list(who, KNOWN), list(who, ORDER)) else { return vec![] };
    let mut mine: Vec<usize> = vec![];
    for v in known {
        let Some(id) = ability(v) else { return vec![] };
        let Some((s, _)) = school(game, id) else { continue };
        let content = id + m.offset;
        if v.get("contentId").and_then(Value::as_i64) != Some(content) || !order.iter().any(|o| o.as_i64() == Some(content)) {
            return vec![];
        }
        if m.per_level > 0 && slot_of(who, id).is_none() {
            return vec![];
        }
        mine.push(s);
    }
    m.schools.iter().flat_map(|s| s.0..=s.1).filter(|id| school(game, *id).is_some_and(|(s, _)| mine.contains(&s))).collect()
}

/// The path of the slot values that hold spell `id`, and the slot.
fn slot_of(who: &Value, id: i64) -> Option<(String, usize)> {
    list(who, SLOTS)?.iter().enumerate().find_map(|(i, l)| {
        let at = l.pointer("/slotInfo/values")?.as_array()?.iter().position(|v| ability(v) == Some(id))?;
        Some((format!("{SLOTS}/{i}/slotInfo/values"), at))
    })
}

/// The first empty slot of a spell level.
fn free_slot(who: &Value, level: i64) -> Option<(String, usize)> {
    let i = list(who, SLOTS)?.iter().position(|l| l.get("level").and_then(Value::as_i64) == Some(level))?;
    let p = format!("{SLOTS}/{i}/slotInfo/values");
    let at = list(who, &p)?.iter().position(|v| v.as_str() == Some(""))?;
    Some((p, at))
}

/// Can the spell be learned: always where spells take no slots, else while its level has one free.
pub fn has_room(who: &Value, game: u8, id: i64) -> bool {
    magic(game).is_some_and(|m| m.per_level == 0) || free_slot(who, level(game, id)).is_some()
}

/// Is this the only spell the character knows of its school? It has to stay: the schools a
/// character can use, and the commands that cast them, are told from the spells they know.
pub fn is_last(who: &Value, game: u8, id: i64) -> bool {
    let Some((mine, _)) = school(game, id) else { return false };
    knows(who, id) && !list(who, KNOWN).into_iter().flatten().filter_map(ability).any(|a| a != id && school(game, a).is_some_and(|s| s.0 == mine))
}

/// Learns (`on`) or forgets a spell: the character's lists that change, as paths below the
/// character. `None` when there is nothing to change, no slot for it, or it is
/// the last spell of its school.
pub fn set_spell(who: &Value, game: u8, id: i64, on: bool) -> Option<Vec<(String, Value)>> {
    let m = magic(game)?;
    let (mine, _) = school(game, id)?;
    if knows(who, id) == on || (!on && is_last(who, game, id)) {
        return None;
    }
    let content = id + m.offset;
    let entry = json!({"abilityId": id, "contentId": content, "skillLevel": 0});
    let mut out = vec![];
    let mut change = |p: String, is: &dyn Fn(&Value) -> bool, new: Value| -> Option<()> {
        let mut a = list(who, &p)?.clone();
        a.retain(|v| !is(v));
        if on {
            a.push(new);
        }
        out.push((p, Value::Array(a)));
        Some(())
    };
    let same = |v: &Value| ability(v) == Some(id);
    change(KNOWN.into(), &same, entry.clone())?;
    change(ORDER.into(), &|v| v.as_i64() == Some(content), Value::from(content))?;
    // The commands that already list spells of this school.
    for (i, c) in list(who, COMMANDS).into_iter().flatten().enumerate() {
        let casts = c.get("target").and_then(Value::as_array).is_some_and(|t| t.iter().filter_map(ability).any(|a| school(game, a).is_some_and(|s| s.0 == mine)));
        if casts {
            change(format!("{COMMANDS}/{i}/target"), &same, entry.clone())?;
        }
    }
    if m.per_level > 0 {
        let (p, at) = if on { free_slot(who, level(game, id))? } else { slot_of(who, id)? };
        let mut a = list(who, &p)?.clone();
        a[at] = if on { entry } else { Value::from("") };
        out.push((p, Value::Array(a)));
    }
    Some(out)
}

/// Do two states of a character know the same spells and abilities?
pub fn same_spells(a: &Value, b: &Value) -> bool {
    let ids = |w: &Value| {
        let mut v: Vec<i64> = list(w, KNOWN).into_iter().flatten().filter_map(ability).collect();
        v.sort_unstable();
        v
    };
    ids(a) == ids(b)
}

/// The parts of a character that `set_spell` writes, for putting back what the save held.
pub const PARTS: [&str; 4] = ["/abilityList", "/additionOrderOwnedAbilityIds", "/abilityDictionary", "/abilitySlotDataList"];

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, off: i64) -> Value {
        json!({"abilityId": id, "contentId": id + off, "skillLevel": 0})
    }

    fn apply(who: &Value, edits: Vec<(String, Value)>) -> Value {
        let mut w = who.clone();
        for (p, v) in edits {
            *w.pointer_mut(&p).unwrap() = v;
        }
        w
    }

    #[test]
    fn spells_take_a_slot_of_their_level() {
        // A white mage of FF I with Dia, Cure and Protect, and one second-level spell.
        let who = json!({
            "abilityList": {"target": [entry(7, 208), entry(5, 208), entry(6, 208), entry(14, 208)]},
            "additionOrderOwnedAbilityIds": {"target": [215, 213, 214, 222]},
            "abilityDictionary": {"keys": [], "values": []},
            "abilitySlotDataList": {"target": [
                {"level": 1, "slotInfo": {"keys": [1, 2, 3], "values": [entry(7, 208), entry(5, 208), entry(6, 208)]}},
                {"level": 2, "slotInfo": {"keys": [1, 2, 3], "values": [entry(14, 208), "", ""]}}
            ]}
        });
        let all = spells(&who, 1);
        assert_eq!((all.len(), all[0], all[4]), (32, 5, 13), "white magic only, four a level");
        assert!(!has_room(&who, 1, 8) && has_room(&who, 1, 15));
        assert!(set_spell(&who, 1, 8, true).is_none(), "level 1 is full");
        assert!(set_spell(&who, 1, 7, true).is_none(), "known already");
        let two = apply(&who, set_spell(&who, 1, 15, true).unwrap());
        assert!(knows(&two, 15));
        assert_eq!(two.pointer("/abilitySlotDataList/target/1/slotInfo/values/1/contentId"), Some(&json!(223)));
        assert_eq!(two.pointer("/additionOrderOwnedAbilityIds/target/4"), Some(&json!(223)));
        assert_eq!(apply(&two, set_spell(&two, 1, 15, false).unwrap()), who);
        let one = apply(&who, set_spell(&who, 1, 5, false).unwrap());
        assert!(has_room(&one, 1, 8) && !same_spells(&one, &who));
    }

    #[test]
    fn spells_join_the_command_that_casts_them() {
        let who = json!({
            "abilityList": {"target": [entry(13, 310), entry(43, 310)]},
            "additionOrderOwnedAbilityIds": {"target": [323, 353]},
            "abilityDictionary": {"keys": [7, 8], "values": [{"target": [entry(13, 310)]}, {"target": [entry(43, 310)]}]},
            "abilitySlotDataList": {"target": []}
        });
        assert_eq!(spells(&who, 4).len(), 48);
        let more = apply(&who, set_spell(&who, 4, 33, true).unwrap());
        assert_eq!(more.pointer("/abilityDictionary/values/1/target/1"), Some(&entry(33, 310)));
        assert_eq!(more.pointer("/abilityDictionary/values/0"), who.pointer("/abilityDictionary/values/0"));
        // The only white spell stays until another is learned.
        assert!(is_last(&who, 4, 13) && set_spell(&who, 4, 13, false).is_none());
        let both = apply(&who, set_spell(&who, 4, 14, true).unwrap());
        let swapped = apply(&both, set_spell(&both, 4, 13, false).unwrap());
        assert_eq!(swapped.pointer("/abilityDictionary/values/0/target"), Some(&json!([entry(14, 310)])));
        assert_eq!(spells(&swapped, 4).len(), 48);
        assert!(set_spell(&who, 4, 85, true).is_none(), "not one of the three schools");
        // Lists that disagree with each other are left alone.
        let mut odd = who.clone();
        *odd.pointer_mut("/additionOrderOwnedAbilityIds/target/0").unwrap() = json!(1);
        assert!(spells(&odd, 4).is_empty());
        assert!(spells(&who, 5).is_empty());
    }

    /// The same public saves as in `ffpr_names` (FFPR_COLLECTION): each character learns every
    /// spell there is room for, and the save packs and opens again as edited. Forgetting them
    /// gives back what the save held.
    #[test]
    fn public_saves_learn_and_forget() {
        let Ok(dir) = std::env::var("FFPR_COLLECTION") else { return };
        let mut learned = [0; 5];
        for (folder, game) in [("Final Fantasy Pixel Remaster", 1u8), ("Final Fantasy III Pixel Remaster", 3), ("Final Fantasy IV Pixel Remaster", 4)] {
            for e in std::fs::read_dir(format!("{dir}/{folder}")).unwrap() {
                let bytes = std::fs::read(e.unwrap().path()).unwrap();
                let Some((w, text)) = super::super::ffpr::open(&bytes) else { continue };
                let root: Value = serde_json::from_slice(&text).unwrap();
                let mut edited = root.clone();
                let Some(chars) = edited.pointer_mut("/userData/ownedCharacterList/target").and_then(Value::as_array_mut) else { continue };
                for c in chars.iter_mut() {
                    let before = c.clone();
                    let has_magic = list(&before, KNOWN).unwrap().iter().filter_map(ability).any(|id| school(game, id).is_some());
                    assert_eq!(!spells(c, game).is_empty(), has_magic, "{folder}");
                    let mut new = vec![];
                    for id in spells(&before, game) {
                        if !knows(c, id) && has_room(c, game, id) {
                            *c = apply(c, set_spell(c, game, id, true).unwrap());
                            new.push(id);
                        }
                    }
                    learned[game as usize] += new.len();
                    let mut back = c.clone();
                    for id in new.iter().rev() {
                        back = apply(&back, set_spell(&back, game, *id, false).unwrap());
                    }
                    assert_eq!(back, before);
                }
                let packed = super::super::ffpr::pack(&w, bytes.starts_with(b"\xEF\xBB\xBF"), &serde_json::to_vec(&edited).unwrap()).unwrap();
                let (_, again) = super::super::ffpr::open(&packed).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&again).unwrap(), edited, "{folder}");
                // Forget one spell of the first character that knows any.
                let mut less = root.clone();
                let c = less.pointer_mut("/userData/ownedCharacterList/target").unwrap().as_array_mut().unwrap().iter_mut().find(|c| !spells(c, game).is_empty()).unwrap();
                let id = spells(c, game).into_iter().find(|id| knows(c, *id) && !is_last(c, game, *id)).unwrap();
                *c = apply(c, set_spell(c, game, id, false).unwrap());
                let packed = super::super::ffpr::pack(&w, false, &serde_json::to_vec(&less).unwrap()).unwrap();
                let (_, again) = super::super::ffpr::open(&packed).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&again).unwrap(), less, "{folder}");
            }
        }
        println!("learned {learned:?}");
        assert!(learned[1] > 0 && learned[3] > 0 && learned[4] > 0);
    }
}
