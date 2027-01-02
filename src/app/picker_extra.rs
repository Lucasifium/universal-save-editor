//! The extra ways into the "Find my game's saves" list: a short list of well-known games shown
//! above the A to Z groups, and a genre filter (the genres the website groups games by).

use crate::i18n::tr;

/// The genres, by key (as in `genres::GAME_GENRES`), in the order the list offers them.
pub const GENRES: &[&str] = &["rpg", "soulslike", "action", "shooter", "roguelike", "survival", "simulation", "strategy"];

/// A genre's name in the interface language.
pub fn genre_label(key: &str) -> &'static str {
    match key {
        "rpg" => tr("RPG"),
        "soulslike" => tr("Soulslike and Metroidvania"),
        "action" => tr("Action and adventure"),
        "shooter" => tr("Shooter"),
        "roguelike" => tr("Roguelike, roguelite and idle"),
        "survival" => tr("Survival and crafting"),
        "simulation" => tr("Simulation, farming and management"),
        "strategy" => tr("Strategy"),
        _ => tr("Any genre"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_genre_has_a_name_and_games() {
        for g in GENRES {
            assert_ne!(genre_label(g), tr("Any genre"), "{g}");
            assert!(crate::genres::GAME_GENRES.iter().any(|(_, k)| k == g), "{g} has no games");
        }
        for (_, k) in crate::genres::GAME_GENRES {
            assert!(GENRES.contains(k), "genre {k} is not offered");
        }
    }

    #[test]
    fn the_genre_table_gives_each_game_its_one_genre() {
        let mut seen = std::collections::HashSet::new();
        for (n, k) in crate::genres::GAME_GENRES {
            assert!(seen.insert(*n), "{n} is listed twice");
            if let Some(i) = crate::games::GAMES.iter().position(|g| g.name == *n) {
                assert_eq!(crate::game_search::facts(i).genre, Some(*k));
            }
        }
    }
}
