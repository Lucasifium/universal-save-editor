//! Game series whose screens share one colour, so the games of one series look like one
//! family on their header cards (see `game_ui::accent_of`). The names here are
//! matched against the screens' names, never shown.

use crate::game_ui::Game;
use crate::theme;
use eframe::egui::Color32;

/// Series whose screens share one colour: the games of one series look like one family.
/// Table-driven screens join by name; the colour is that of the series' first screen in the
/// table, unless a hand-made screen of the series sets it below.
const FAMILIES: &[(&[&str], Option<&str>)] = &[
    (&["Final Fantasy"], Some("blue")),
    (&["Yakuza", "Like a Dragon"], Some("coral")),
    (&["Assassin's Creed"], None),
    (&["Kingdom Hearts"], None),
    (&["The Legend of Zelda", "Oracle of Ages", "Oracle of Seasons"], None),
    (&["Grand Theft Auto"], None),
    (&["Kingdom Rush", "Legends of Kingdom Rush"], None),
    (&["Warriors Orochi", "Dynasty Warriors", "Samurai Warriors", "Warriors All-Stars"], None),
    (&["Resident Evil"], None),
    (&["Red Dead Redemption"], None),
    (&["Tekken"], None),
    (&["Farming Simulator"], None),
    (&["Car Mechanic Simulator"], None),
    (&["Grandia"], None),
    (&["Atelier"], None),
    (&["Mortal Shell"], None),
    (&["Sons of the Forest"], None),
    (&["Schedule I"], None),
    (&["Tales of"], None),
    (&["The Legend of Heroes", "Trails in the Sky"], None),
    (&["Dishonored"], None),
    (&["Horizon Zero Dawn", "Horizon Forbidden West"], None),
    (&["Attack on Titan"], None),
    (&["Crash Bandicoot", "Crash Team Racing"], None),
    (&["Banjo-"], None),
    (&["Saints Row"], None),
    (&["Deep Rock Galactic"], None),
    (&["Super Mario", "Mario ", "Paper Mario"], None),
    (&["Kirby", "Super Kirby", "Team Kirby"], None),
    (&["My Hero One's Justice"], None),
    (&["The Elder Scrolls"], None),
    (&["Shape of Dreams"], None),
];

/// The colour of `game`'s screen: its series' (where more than one screen is of that series), or
/// the one its definition names. `None` for a hand-made screen, which brings its own.
pub fn screen_color(game: Game) -> Option<Color32> {
    let (color, name) = match (family_color(game), game) {
        (Some(c), _) => (c, ""),
        (None, Game::Simple(i)) => (super::all()[i as usize].color, super::game_name(i)),
        _ => return None,
    };
    Some(theme::game_color(color, name))
}

/// The name of the series' colour for `game`, if it belongs to a series with more than one screen.
fn family_color(game: Game) -> Option<&'static str> {
    let fixed = match game {
        Game::EldenRing | Game::DarkSouls3 | Game::DarkSouls2 | Game::DarkSouls1 | Game::Sekiro => return Some("brass"),
        Game::Ffx | Game::Ffx2 | Game::Ff7 | Game::Ff7Remake | Game::Ff9 | Game::Ffxv | Game::Ff16 | Game::FfResonance => Some("Final Fantasy"),
        Game::Yakuza0 | Game::YakuzaDe | Game::Kiwami => Some("Yakuza"),
        Game::P4g | Game::P5r | Game::P5s => return Some("brass"),
        Game::DyingLight | Game::DyingLight2 => return Some("copper"),
        Game::Gow2018 | Game::GowRagnarok => return Some("coral"),
        Game::Xcom | Game::Xcom2 => return Some("blue"),
        Game::MassEffect | Game::Andromeda => return Some("coral"),
        _ => None,
    };
    let name = match (fixed, game) {
        (Some(n), _) => n,
        (None, Game::Simple(i)) => super::game_name(i),
        _ => return None,
    };
    let (prefixes, colour) = FAMILIES.iter().find(|(ps, _)| ps.iter().any(|p| name.starts_with(p)))?;
    if colour.is_some() {
        return *colour;
    }
    // The first table-driven screen of the series, when there are at least two.
    let members: Vec<&str> = super::all().iter().filter(|s| prefixes.iter().any(|p| s.name.starts_with(p))).map(|s| s.color).collect();
    (members.len() > 1).then(|| members[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(name: &str) -> Game {
        Game::Simple(super::super::all().iter().position(|s| s.name == name).unwrap_or_else(|| panic!("{name}")) as u16)
    }

    #[test]
    fn games_of_one_series_share_a_colour() {
        assert_eq!(family_color(Game::DarkSouls1), family_color(Game::EldenRing));
        assert_eq!(family_color(Game::Ffx), family_color(spec("Final Fantasy VIII")));
        assert_eq!(family_color(Game::Yakuza0), family_color(spec("Yakuza 3 Remastered")));
        assert_eq!(family_color(Game::Yakuza0), family_color(spec("Like a Dragon: Ishin!")));
        assert_eq!(family_color(spec("Assassin's Creed Unity")), family_color(spec("Assassin's Creed Rogue")));
        assert!(family_color(spec("Assassin's Creed Unity")).is_some());
        assert_eq!(family_color(spec("Celeste")), None);
        // "Horizon Chase Turbo" is not Horizon Zero Dawn's series.
        assert_eq!(family_color(spec("Horizon Chase Turbo")), None);
        assert_eq!(family_color(Game::Terraria), None);
    }

    /// A series listed here has at least two screens, or it does nothing.
    #[test]
    fn every_series_has_two_screens() {
        let names: Vec<&str> = super::super::all().iter().map(|s| s.name).collect();
        for (prefixes, colour) in FAMILIES {
            let n = names.iter().filter(|n| prefixes.iter().any(|p| n.starts_with(p))).count();
            assert!(n >= 2 || colour.is_some(), "{prefixes:?} matches {n} screen(s)");
        }
    }
}
