//! Short risk notes for values that are easy to get wrong: shown on hover next to the value
//! and repeated in the "Save changes?" list. Matching is by the value's own key (the last
//! part of its path) and, for a few, the kind of save. The notes only say what is generally
//! true; they are advice, not a block.

/// The note for amounts of money and the like, said only for a large one (see `worth_saying`).
const LARGE: &str = crate::i18n::tx("Very large amounts can overflow the game's own limit and wrap around to a negative number. Stay under the game's in-game cap (often 999,999,999) to be safe.");

/// Where the value's own limit isn't known, amounts up to this are ordinary.
const ORDINARY: f64 = 999_999_999.0;

/// Whether `note` is worth showing for a change to `new`: the warning about very large amounts
/// only when the new value is above the limit (`cap`), or very large where there is none.
pub fn worth_saying(note: &str, new: Option<&serde_json::Value>, cap: Option<f64>) -> bool {
    if note != LARGE {
        return true;
    }
    let number = new.and_then(|v| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()));
    number.is_some_and(|n| n > cap.unwrap_or(ORDINARY))
}

/// The note for the value `v` at `ptr`, where it is worth saying: with the limit the game is known
/// to have (`most`), or else the one the save's own format gives.
pub fn note_for(kind: &str, tree: Option<&crate::tree::TreeDoc>, most: Option<i64>, ptr: &str, v: &serde_json::Value) -> Option<&'static str> {
    note(kind, ptr).filter(|n| worth_saying(n, Some(v), known_cap(tree, most, ptr)))
}

/// The cap the game is known to put on the value at `ptr`.
pub fn known_cap(tree: Option<&crate::tree::TreeDoc>, most: Option<i64>, ptr: &str) -> Option<f64> {
    if let Some(most) = most {
        return Some(most as f64);
    }
    let (lo, hi) = tree.filter(|t| !t.no_known_limit(ptr))?.range(ptr)?;
    let top = hi.as_f64()?;
    // The range of the type that stores it is no limit of the game's.
    (!crate::number_input::is_type_range(&lo, &hi) && top < 1e8).then_some(top)
}

struct Rule {
    /// The save kind must contain this (case-insensitive); empty: any kind.
    kind: &'static str,
    /// The value's key must contain one of these (lower case).
    keys: &'static [&'static str],
    /// The key must not contain any of these.
    not: &'static [&'static str],
    note: &'static str,
}

const RULES: &[Rule] = &[
    Rule {
        kind: "",
        keys: &["steamid", "steam_id", "accountid", "account_id", "userid", "user_id", "profileid", "xuid", "playerid", "player_id"],
        not: &[],
        note: crate::i18n::tx("An account id. If it doesn't match the account that opens the save, the game may refuse to load it or ignore it (the Steam account switch tool moves a save between accounts)."),
    },
    Rule {
        kind: "",
        keys: &["gold", "money", "cash", "credits", "coins", "currency", "souls", "runes", "bells", "gil", "zenny", "meseta", "dollars", "silver", "bits"],
        not: &["max", "limit", "cap", "name", "icon", "id", "type", "count_", "recipe", "rate", "multiplier"],
        note: LARGE,
    },
    Rule {
        kind: "",
        keys: &["seed"],
        not: &[],
        note: crate::i18n::tx("The world seed only matters for terrain the game hasn't made yet. Changing it won't redo explored areas, so new areas may not line up with them."),
    },
    Rule {
        kind: "",
        keys: &["version", "build", "revision", "schema"],
        not: &["name", "text", "string"],
        note: crate::i18n::tx("The game reads this to decide how to load the save. A wrong value can make it refuse the save or convert it."),
    },
    Rule {
        kind: "",
        keys: &["quest", "chapter", "mission", "objective", "storyprogress", "story_progress", "questflag", "cutscene"],
        not: &["name", "title", "text", "desc", "icon"],
        note: crate::i18n::tx("Story progress. Setting it out of order can skip, repeat or break quests; keep a backup of the save you started from (the editor makes one automatically)."),
    },
    Rule {
        kind: "",
        keys: &["experience", "exp", "xp", "totalxp", "total_xp"],
        not: &["expire", "expand", "explos", "expos", "export", "expr", "name", "text", "next", "required", "need"],
        note: crate::i18n::tx("Experience and level are linked in most games. If you change one, change the other to match, or the game may recalculate it or show a mismatch."),
    },
    Rule {
        kind: "",
        keys: &["level", "lvl"],
        not: &["name", "text", "id", "type", "icon", "unlock", "required", "req", "scal", "map", "difficulty", "volume", "sound", "audio", "music", "light", "detail", "graphics", "quality", "blocklevel", "water"],
        note: crate::i18n::tx("A level above what the game expects can crash it or lock content. The allowed range shown is what the save file can hold, not what the game accepts."),
    },
    Rule {
        kind: "elden ring",
        keys: &["runes", "murks", "sigs", "level", "quantity", "count", "vigor", "mind", "endurance", "strength", "dexterity", "intelligence", "faith", "arcane"],
        not: &[],
        note: crate::i18n::tx("Edited stats or items can get an account banned if you play online. Edit offline saves only, and play offline (without Easy Anti-Cheat) afterwards."),
    },
    Rule {
        kind: "dark souls",
        keys: &["souls", "level", "quantity", "count", "humanity", "vitality", "attunement", "endurance", "strength", "dexterity", "resistance", "intelligence", "faith", "vigor"],
        not: &[],
        note: crate::i18n::tx("Edited stats or items can get an account banned if you play online. Edit offline saves only."),
    },
    Rule {
        kind: "sekiro",
        keys: &["level", "attack", "vitality", "xp", "skill", "quantity", "count", "money"],
        not: &[],
        note: crate::i18n::tx("Edited stats or items can get an account banned if you play online. Edit offline saves only."),
    },
    Rule {
        kind: "stellaris",
        keys: &["level"],
        not: &[],
        note: crate::i18n::tx("Stellaris leaders go from level 1 to 10, so the editor keeps a leader's level in that range."),
    },
    Rule {
        kind: "borderlands",
        keys: &["level", "xp", "experience", "badass"],
        not: &["name", "text"],
        note: crate::i18n::tx("Characters above the game's level cap, or with impossible XP, can fail to load or be rejected in online co-op."),
    },
    Rule {
        kind: "",
        keys: &["playtime", "play_time", "timeplayed", "time_played", "playedtime", "totaltime", "total_time"],
        not: &[],
        note: crate::i18n::tx("A play-time counter the game uses for display and some achievements. Odd values can confuse its save list or achievement checks."),
    },
    Rule {
        kind: "",
        keys: &["unlock", "achievement", "trophy"],
        not: &["name", "text", "title", "desc", "icon", "count", "level", "required", "req"],
        note: crate::i18n::tx("Unlocking everything at once can skip content you later find missing, and some games tie platform achievements to these flags."),
    },
];

/// The risk note for the value at `ptr` in a save of `kind`, if one applies.
pub fn note(kind: &str, ptr: &str) -> Option<&'static str> {
    let key = ptr.rsplit('/').next().unwrap_or("").to_lowercase();
    if key.is_empty() || key.chars().all(|c| c.is_ascii_digit()) {
        // An array element: judge it by the list it is in.
        let parent = ptr.rsplit('/').nth(1)?.to_lowercase();
        return match_rules(kind, &parent);
    }
    match_rules(kind, &key)
}

fn match_rules(kind: &str, key: &str) -> Option<&'static str> {
    let kind = kind.to_lowercase();
    let key: String = key.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
    // Rules for one game first, so they win over the general ones.
    let specific = RULES.iter().filter(|r| !r.kind.is_empty());
    let general = RULES.iter().filter(|r| r.kind.is_empty());
    specific.chain(general).find_map(|r| {
        let kind_ok = r.kind.is_empty() || kind.contains(r.kind);
        (kind_ok && r.keys.iter().any(|k| key == *k || key.contains(k)) && !r.not.iter().any(|n| key.contains(n))).then_some(r.note)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_large_amount_warning_waits_for_a_large_amount() {
        use serde_json::json;
        let money = note("JSON", "/player/gil").unwrap();
        assert!(!worth_saying(money, Some(&json!(99_999)), None));
        assert!(!worth_saying(money, Some(&json!("99999")), None));
        assert!(worth_saying(money, Some(&json!(2_000_000_000u64)), None));
        assert!(!worth_saying(money, Some(&json!(2_000_000_000u64)), Some(4e9)));
        assert!(worth_saying(money, Some(&json!(100_000)), Some(99_999.0)));
        // The other notes are said whatever the value.
        assert!(worth_saying(note("JSON", "/player/Level").unwrap(), Some(&json!(2)), None));
    }

    #[test]
    fn notes_match_by_key_and_kind() {
        assert!(note("JSON", "/player/gold").unwrap().contains("overflow"));
        let said = |most, v: u64| note_for("JSON", None, most, "/player/gold", &serde_json::json!(v)).is_some();
        assert!(!said(None, 500) && said(None, 2_000_000_000));
        assert!(!said(Some(9_999), 9_999) && said(Some(9_999), 10_000));
        assert!(note("JSON", "/player/Level").unwrap().contains("level"));
        assert!(note("JSON", "/player/name").is_none());
        assert!(note("JSON", "/player/goldMax").is_none(), "limits aren't amounts");
        assert!(note("Elden Ring character", "/stats/vigor").unwrap().contains("banned"));
        assert!(note("Elden Ring Nightreign save", "/Characters/0/Murks").unwrap().contains("banned"));
        assert!(note("JSON", "/stats/vigor").is_none(), "the ban note is for the From Software games");
        assert!(note("JSON", "/SteamID").unwrap().contains("account"));
        assert!(note("JSON", "/items/3").is_none());
        assert!(note("JSON", "/gold/0").is_some(), "list elements use their list's name");
    }
}
