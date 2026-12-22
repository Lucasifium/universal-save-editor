//! Difficulty and mode values that are chosen from a few named levels: a screen shows a button
//! per level instead of a bare number.

pub struct Choice {
    /// The game screen (`Spec::name`) it belongs to.
    pub spec: &'static str,
    pub caption: &'static str,
    pub ptr: &'static str,
    /// `(name, stored value)`.
    pub levels: &'static [(&'static str, i64)],
}

pub const CHOICES: &[Choice] = &[
    Choice { spec: "Farming Simulator 19, 22 and 25: savegame", caption: "Economic difficulty", ptr: "/careerSavegame/settings/economicDifficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 19, 22 and 25: savegame", caption: "Difficulty", ptr: "/careerSavegame/settings/difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 17", caption: "Difficulty", ptr: "/careerSavegame/settings/difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Farming Simulator 15", caption: "Difficulty", ptr: "/careerSavegame/@difficulty", levels: &[("Easy", 1), ("Normal", 2), ("Hard", 3)] },
    Choice { spec: "Kingdom Rush and Kingdom Rush Frontiers", caption: "Difficulty", ptr: "/difficulty", levels: &[("Casual", 1), ("Normal", 2), ("Veteran", 3), ("Impossible", 4)] },
    Choice { spec: "Kingdom Rush Origins", caption: "Difficulty", ptr: "/difficulty", levels: &[("Casual", 1), ("Normal", 2), ("Veteran", 3), ("Impossible", 4)] },
    Choice { spec: "Kingdom Rush 5: Alliance TD", caption: "Difficulty", ptr: "/difficulty", levels: &[("Casual", 1), ("Normal", 2), ("Veteran", 3), ("Impossible", 4)] },
];

/// A value picked by name from a long list, such as a class or a weapon.
pub struct Pick {
    /// The game screen (`Spec::name`) it belongs to.
    pub spec: &'static str,
    pub caption: &'static str,
    pub ptr: &'static str,
    /// What 0 means, when the value may be empty.
    pub none: Option<&'static str>,
    /// `(stored value, the game's own name)`.
    pub names: &'static [(i64, &'static str)],
}

use crate::fmt::rogue2_names as rl2;

pub const PICKS: &[Pick] = &[
    Pick { spec: "Rogue Legacy 2", caption: "Class", ptr: "/CurrentCharacter/ClassType/value__", none: None, names: rl2::CLASSES },
    Pick { spec: "Rogue Legacy 2", caption: "Weapon", ptr: "/CurrentCharacter/Weapon/value__", none: None, names: rl2::WEAPONS },
    Pick { spec: "Rogue Legacy 2", caption: "Talent", ptr: "/CurrentCharacter/Talent/value__", none: None, names: rl2::TALENTS },
    Pick { spec: "Rogue Legacy 2", caption: "Spell", ptr: "/CurrentCharacter/Spell/value__", none: None, names: rl2::SPELLS },
    Pick { spec: "Rogue Legacy 2", caption: "First trait", ptr: "/CurrentCharacter/TraitOne/value__", none: Some("No trait"), names: rl2::TRAITS },
    Pick { spec: "Rogue Legacy 2", caption: "Second trait", ptr: "/CurrentCharacter/TraitTwo/value__", none: Some("No trait"), names: rl2::TRAITS },
];

/// Values the game keeps twice: `(screen, edited value, copy)`. When the first is changed the copy
/// is set to the same number (written as text where the copy is text), so the two never disagree.
pub const MIRRORS: &[(&str, &str, &str)] = &[
    ("The Banner Saga", "/caravans/=?name=rookcaravan/legend/renown", "/caravans/=?name=rookcaravan/vars/renown"),
    ("The Banner Saga", "/caravans/=?name=hakoncaravan/legend/renown", "/caravans/=?name=hakoncaravan/vars/renown"),
    ("The Banner Saga 2", "/caravans/=?name=hero_caravan/legend/renown", "/caravans/=?name=hero_caravan/vars/renown"),
    ("The Banner Saga 2", "/caravans/=?name=bolverk_caravan/legend/renown", "/caravans/=?name=bolverk_caravan/vars/renown"),
    ("The Banner Saga 2", "/caravans/=?name=iver_caravan/legend/renown", "/caravans/=?name=iver_caravan/vars/renown"),
    ("The Banner Saga 3", "/caravans/=?name=hero_caravan/legend/renown", "/caravans/=?name=hero_caravan/vars/renown"),
    ("The Banner Saga 3", "/caravans/=?name=iver_caravan/legend/renown", "/caravans/=?name=iver_caravan/vars/renown"),
    ("House Flipper", "/moneyProgress/Money", "/moneyProgress/_money"),
];

/// `v` in the form `old` has: a number the save also keeps as text stays text there.
pub fn same_kind(v: &serde_json::Value, old: &serde_json::Value) -> serde_json::Value {
    match (v, old) {
        (serde_json::Value::Number(n), serde_json::Value::String(_)) => n.to_string().into(),
        (serde_json::Value::String(t), serde_json::Value::Number(_)) => t.parse::<serde_json::Number>().map_or_else(|_| old.clone(), Into::into),
        _ => v.clone(),
    }
}

/// Tables whose rows are named by an id that another list of the same save explains:
/// `(screen, table path, [(list path, pointer of the id inside an entry, pointer of the name)])`.
pub const NAME_LOOKUPS: &[(&str, &str, &[(&str, &str, &str)])] = &[(
    "Space Engineers",
    "/MyObjectBuilder_Checkpoint/SessionComponents/MyObjectBuilder_SessionComponent/=MyObjectBuilder_BankingSystem/Accounts/MyObjectBuilder_AccountEntry",
    &[
        ("/MyObjectBuilder_Checkpoint/Identities/MyObjectBuilder_Identity", "/IdentityId", "/DisplayName"),
        ("/MyObjectBuilder_Checkpoint/Factions/Factions/MyObjectBuilder_Faction", "/FactionId", "/Name"),
    ],
)];

/// The name another list gives to `id` for this table, if any.
pub fn lookup_name(root: &serde_json::Value, spec: &str, table: &str, id: &str) -> Option<String> {
    let (_, _, lists) = NAME_LOOKUPS.iter().find(|(s, t, _)| *s == spec && *t == table)?;
    for (list, id_ptr, name_ptr) in *lists {
        let list = super::resolve(root, list);
        let entries: Vec<&serde_json::Value> = match root.pointer(&list)? {
            serde_json::Value::Array(a) => a.iter().collect(),
            o @ serde_json::Value::Object(_) => vec![o],
            _ => continue,
        };
        for e in entries {
            let same = match e.pointer(id_ptr) {
                Some(serde_json::Value::String(s)) => s == id,
                Some(v) => v.to_string() == id,
                None => false,
            };
            if same {
                if let Some(n) = e.pointer(name_ptr).and_then(|v| v.as_str()).filter(|n| !n.is_empty()) {
                    return Some(n.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod lookup_tests {
    use super::*;

    #[test]
    fn space_engineers_credits_are_named_from_identities_and_factions() {
        let root = serde_json::json!({"MyObjectBuilder_Checkpoint": {
            "Identities": {"MyObjectBuilder_Identity": [{"IdentityId": 7, "DisplayName": "Pilot"}]},
            "Factions": {"Factions": {"MyObjectBuilder_Faction": [{"FactionId": 9, "Name": "Space Pirates"}]}}}});
        let t = NAME_LOOKUPS[0].1;
        assert_eq!(lookup_name(&root, "Space Engineers", t, "7").as_deref(), Some("Pilot"));
        assert_eq!(lookup_name(&root, "Space Engineers", t, "9").as_deref(), Some("Space Pirates"));
        assert_eq!(lookup_name(&root, "Space Engineers", t, "11"), None);
    }
}
