//! Crusader Kings III's traits: which can be added or taken without touching anything else
//! in the save, and which can't be held together.
//!
//! Left out: traits that store experience (commander and hobby traits: the save keeps the
//! experience of all of them in one bare list, in trait order), and traits the game ties to
//! something else, such as pregnancy, birth, religion, titles and story events.

use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Personality,
    Education,
    Inborn,
    Stress,
    Lifestyle,
    /// Illnesses and wounds: offered to take away only.
    Health,
    /// Crimes and reputation: offered to take away only.
    Fame,
}

impl Group {
    pub const ALL: [Group; 7] = [Group::Personality, Group::Education, Group::Inborn, Group::Lifestyle, Group::Stress, Group::Health, Group::Fame];

    pub fn can_add(self) -> bool {
        !matches!(self, Group::Health | Group::Fame)
    }
}

/// The traits of a group. Those joined by `|` can't be held together.
const TRAITS: &[(Group, &str)] = &[
    (Group::Personality, "ambitious|content arbitrary|just arrogant|humble brave|craven calm|wrathful callous|compassionate|sadistic chaste|lustful cynical|zealous deceitful|honest diligent|lazy eccentric|fickle|stubborn forgiving|vengeful generous|greedy gluttonous|temperate gregarious|shy impatient|patient paranoid|trusting"),
    (Group::Education, "education_diplomacy_1|education_diplomacy_2|education_diplomacy_3|education_diplomacy_4|education_diplomacy_5|education_martial_1|education_martial_2|education_martial_3|education_martial_4|education_martial_5|education_stewardship_1|education_stewardship_2|education_stewardship_3|education_stewardship_4|education_stewardship_5|education_intrigue_1|education_intrigue_2|education_intrigue_3|education_intrigue_4|education_intrigue_5|education_learning_1|education_learning_2|education_learning_3|education_learning_4|education_learning_5"),
    (Group::Education, "education_martial_prowess_1|education_martial_prowess_2|education_martial_prowess_3|education_martial_prowess_4"),
    (Group::Inborn, "beauty_good_1|beauty_good_2|beauty_good_3|beauty_bad_1|beauty_bad_2|beauty_bad_3 intellect_good_1|intellect_good_2|intellect_good_3|intellect_bad_1|intellect_bad_2|intellect_bad_3 physique_good_1|physique_good_2|physique_good_3|physique_bad_1|physique_bad_2|physique_bad_3"),
    (Group::Inborn, "fecund|infertile|impotent pure_blooded|inbred strong|weak shrewd|dull dwarf|giant albino bleeder clubfooted hunchbacked lisping scaly spindly stuttering wheezing"),
    (Group::Lifestyle, "administrator architect august avaricious diplomat erudite family_first gallant overseer schemer seducer strategist theologian torturer whole_of_body"),
    (Group::Stress, "athletic comfort_eater confider contrite drunkard flagellant hashishiyah improvident inappetetic irritable journaller profligate rakish reclusive"),
    (Group::Health, "wounded_1|wounded_2|wounded_3 blind bubonic_plague cancer consumption depressed_1|depressed_genetic disfigured dysentery early_great_pox ergotism gout_ridden great_pox ill leper lovers_pox lunatic_1|lunatic_genetic maimed measles one_eyed one_legged pneumonic possessed_1|possessed_genetic sickly smallpox typhus"),
    (Group::Fame, "kinslayer_1|kinslayer_2|kinslayer_3 adulterer cannibal deviant fornicator incestuous murderer"),
];

/// The most personality traits a character is given here. The game hands out three; events
/// add one or two more.
const MOST_PERSONALITY: usize = 5;

/// The group of a trait and the number of the set it is exclusive in, if it can be edited.
pub fn get(name: &str) -> Option<(Group, usize)> {
    let mut set = 0;
    for (g, list) in TRAITS {
        for alt in list.split(' ') {
            set += 1;
            if alt.split('|').any(|t| t == name) {
                return Some((*g, set));
            }
        }
    }
    None
}

/// Every editable trait of a group, as listed above.
pub fn of_group(g: Group) -> impl Iterator<Item = &'static str> {
    TRAITS.iter().filter(move |t| t.0 == g).flat_map(|t| t.1.split([' ', '|']))
}

/// The trait's name in the game, where its key reads differently.
pub fn label(key: &str) -> Option<&'static str> {
    Some(match key {
        "beauty_good_1" => "Comely",
        "beauty_good_2" => "Handsome / Pretty",
        "beauty_good_3" => "Beautiful",
        "beauty_bad_1" => "Homely",
        "beauty_bad_2" => "Ugly",
        "beauty_bad_3" => "Hideous",
        "intellect_good_1" => "Quick",
        "intellect_good_2" => "Intelligent",
        "intellect_good_3" => "Genius",
        "intellect_bad_1" => "Slow",
        "intellect_bad_2" => "Stupid",
        "intellect_bad_3" => "Imbecile",
        "physique_good_1" => "Hale",
        "physique_good_2" => "Robust",
        "physique_good_3" => "Herculean / Amazonian",
        "physique_bad_1" => "Delicate",
        "physique_bad_2" => "Frail",
        "physique_bad_3" => "Feeble",
        _ => return None,
    })
}

/// The list to write when a character holding `had` is given `want`: what is kept stays in
/// its order and new traits go last.
pub fn change(had: &[String], want: &[&str], known: &[String], tracked: &HashSet<String>) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = vec![];
    for h in had {
        if want.contains(&h.as_str()) {
            out.push(h.clone());
        } else if get(h).is_none() || tracked.contains(h) {
            return Err(problem!(CantRemove, fmt "the trait {h} can't be taken away here"));
        }
    }
    for (i, w) in want.iter().enumerate() {
        if want[..i].contains(w) {
            return Err(format!("{w} is listed twice"));
        }
        if had.iter().any(|h| h == w) {
            continue;
        }
        let Some((g, set)) = get(w).filter(|(g, _)| g.can_add() && !tracked.contains(*w)) else {
            return Err(problem!(CantAdd, fmt "the trait {w} can't be added here"));
        };
        if !known.iter().any(|k| k == w) {
            return Err(problem!(NotInGame, fmt "this version of the game has no trait {w}"));
        }
        if let Some(o) = out.iter().find(|o| get(o).is_some_and(|x| x.1 == set)) {
            return Err(format!("{w} and {o} can't be held together"));
        }
        out.push(w.to_string());
        if g == Group::Personality && out.iter().filter(|o| get(o).is_some_and(|x| x.0 == g)).count() > MOST_PERSONALITY {
            return Err(format!("a character has at most {MOST_PERSONALITY} personality traits here"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_checked() {
        let own = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let known = own("brave craven calm just lazy education_martial_1 education_martial_4 lifestyle_hunter ill pregnant content shy humble");
        let none = HashSet::new();
        let had = own("brave education_martial_1 lifestyle_hunter ill");
        let ch = |want: &str| change(&had, &want.split_whitespace().collect::<Vec<_>>(), &known, &none).map(|v| v.join(" "));
        assert_eq!(ch("lifestyle_hunter calm education_martial_4 brave").unwrap(), "brave lifestyle_hunter calm education_martial_4");
        assert_eq!(ch("brave education_martial_1 lifestyle_hunter ill").unwrap(), had.join(" "));
        for bad in [
            "brave education_martial_1 ill",
            "brave craven education_martial_1 lifestyle_hunter ill",
            "brave education_martial_1 lifestyle_hunter ill education_martial_4",
            "brave education_martial_1 lifestyle_hunter ill pregnant",
            "brave education_martial_1 lifestyle_hunter ill honest",
            "brave education_martial_1 lifestyle_hunter ill calm calm",
            "brave calm just lazy content shy humble education_martial_1 lifestyle_hunter ill",
        ] {
            assert!(ch(bad).is_err(), "{bad}");
        }
        // Not when a mod gives the trait experience.
        let tracked = HashSet::from(["calm".to_string(), "brave".to_string()]);
        assert!(change(&had, &["brave", "education_martial_1", "lifestyle_hunter", "ill", "calm"], &known, &tracked).is_err());
        assert!(change(&had, &["education_martial_1", "lifestyle_hunter", "ill"], &known, &tracked).is_err());
    }

    #[test]
    fn no_trait_is_listed_twice() {
        let all: Vec<&str> = Group::ALL.iter().flat_map(|g| of_group(*g)).collect();
        let set: HashSet<&&str> = all.iter().collect();
        assert_eq!(all.len(), set.len());
        assert!(all.iter().all(|t| get(t).is_some()));
    }
}
