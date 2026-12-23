//! What each Pokémon game from Diamond to Scarlet and Violet has: its Pokémon and their forms,
//! which moves can be used and their PP, what goes in each pocket of the bag, and what can be
//! held. The lists come from PKHeX (GPL-3.0).

use super::pkm::{index_of, name_of, names, NONE};
use crate::i18n::tx;
use std::ops::RangeInclusive;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    DiamondPearl,
    Platinum,
    HeartGoldSoulSilver,
    BlackWhite,
    Black2White2,
    XY,
    RubySapphire,
    SunMoon,
    UltraSunMoon,
    SwordShield,
    DiamondPearlRemakes,
    LegendsArceus,
    ScarletViolet,
}

const TAGS: [&str; 13] = ["DP", "Pt", "HGSS", "BW", "B2W2", "XY", "AO", "SM", "UU", "SwSh", "BDSP", "PLA", "SV"];

/// Pocket titles of these games, for the translations.
#[allow(dead_code)]
const TITLES: [&str; 2] = [tx("Satchel"), tx("Picnic ingredients")];

/// Ranges of numbers.
#[derive(Debug, Default)]
pub struct Ids(Vec<RangeInclusive<usize>>);

impl Ids {
    fn read(s: &str) -> Self {
        let one = |r: &str| {
            let (a, b) = r.split_once('-').unwrap_or((r, r));
            Some(a.parse().ok()?..=b.parse().ok()?)
        };
        Ids(s.split(',').filter_map(one).collect())
    }
    pub fn has(&self, id: usize) -> bool {
        self.0.iter().any(|r| r.contains(&id))
    }
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().cloned().flatten()
    }
}

#[derive(Debug)]
pub struct Pocket {
    pub title: &'static str,
    /// The most of one item it holds, for the items that aren't in `one`.
    pub most: u32,
    pub items: Ids,
}

#[derive(Debug, Default)]
pub struct Rules {
    tag: &'static str,
    species: Ids,
    /// The forms a species can be changed between.
    forms: Vec<(usize, Vec<usize>)>,
    pub pockets: Vec<Pocket>,
    /// Items that come one at a time.
    one: Ids,
    held: Ids,
    /// PP of each move before PP Ups; 0 for a move the game doesn't have or can't use.
    pp: Vec<u32>,
    species_list: Arc<Vec<String>>,
    move_list: Arc<Vec<String>>,
    held_list: Arc<Vec<String>>,
}

/// (species, names by form number), for every game.
type FormNames = Vec<(usize, Vec<(usize, &'static str)>)>;

fn form_names() -> &'static FormNames {
    static T: OnceLock<FormNames> = OnceLock::new();
    T.get_or_init(|| {
        let src = crate::packed_text!("fmt/data/pkm_rules.txt").split("[forms]\n").nth(1).unwrap_or("");
        let row = |l: &'static str| {
            let mut p = l.split('|');
            let species = p.next()?.parse().ok()?;
            Some((species, p.filter_map(|f| f.split_once('=')).filter_map(|(n, s)| Some((n.parse().ok()?, s))).collect()))
        };
        src.lines().filter_map(row).collect()
    })
}

/// The name of a form, or "Form 3" for one that only battles, items or events give.
pub fn form_name(species: usize, form: usize) -> String {
    let named = form_names().iter().find(|f| f.0 == species).and_then(|f| f.1.iter().find(|n| n.0 == form));
    match named {
        Some((_, s)) => s.to_string(),
        None if form == 0 => "Normal".into(),
        None => format!("Form {form}"),
    }
}

pub fn form_number(species: usize, name: &str) -> Option<usize> {
    let named = form_names().iter().find(|f| f.0 == species).and_then(|f| f.1.iter().find(|n| n.1 == name));
    named.map(|n| n.0).or_else(|| name.strip_prefix("Form ")?.parse().ok()).or_else(|| (name == "Normal").then_some(0))
}

fn read(tag: &'static str) -> Rules {
    let mut r = Rules { tag, ..Rules::default() };
    let src = crate::packed_text!("fmt/data/pkm_rules.txt");
    for l in src.lines().skip_while(|l| l.trim_matches(['[', ']']) != tag).skip(1).take_while(|l| !l.starts_with('[')) {
        let p: Vec<&'static str> = l.split('|').collect();
        match p[..] {
            ["species", s] => r.species = Ids::read(s),
            ["one", s] => r.one = Ids::read(s),
            ["held", s] => r.held = Ids::read(s),
            ["pp", s] => r.pp = s.split(',').filter_map(|x| x.parse().ok()).collect(),
            ["pocket", title, most, s] => r.pockets.push(Pocket { title, most: most.parse().unwrap_or(1), items: Ids::read(s) }),
            ["forms", s] => {
                let one = |e: &str| {
                    let (sp, f) = e.split_once(':')?;
                    Some((sp.parse().ok()?, f.split('.').filter_map(|x| x.parse().ok()).collect()))
                };
                r.forms = s.split(',').filter_map(one).collect();
            }
            _ => {}
        }
    }
    let t = names();
    r.species_list = Arc::new(r.species.iter().map(|i| t.species[i].clone()).collect());
    r.move_list = Arc::new(std::iter::once(NONE.to_string()).chain((1..r.pp.len()).filter(|&i| r.pp[i] > 0).map(|i| t.moves[i].clone())).collect());
    r.held_list = Arc::new(std::iter::once(NONE.to_string()).chain(r.held.iter().map(|i| r.item_name(i))).collect());
    r
}

pub fn rules(e: Edition) -> &'static Rules {
    static T: OnceLock<[OnceLock<Rules>; 13]> = OnceLock::new();
    T.get_or_init(Default::default)[e as usize].get_or_init(|| read(TAGS[e as usize]))
}

impl Rules {
    pub fn is(&self, e: Edition) -> bool {
        self.tag == TAGS[e as usize]
    }
    /// Can a pocket have free slots between its items? The other games keep them together.
    pub fn has_gaps(&self) -> bool {
        self.is(Edition::LegendsArceus)
    }
    pub fn has_species(&self, id: usize) -> bool {
        self.species.has(id)
    }
    pub fn species(&self) -> impl Iterator<Item = usize> + '_ {
        self.species.iter()
    }
    pub fn species_list(&self) -> Arc<Vec<String>> {
        self.species_list.clone()
    }
    /// The forms this game lets a species have; one that isn't listed has form 0 only.
    pub fn forms(&self, species: usize) -> &[usize] {
        self.forms.iter().find(|f| f.0 == species).map_or(&[0], |f| &f.1)
    }

    pub fn has_move(&self, id: usize) -> bool {
        id == 0 || self.pp.get(id).is_some_and(|&p| p > 0)
    }
    pub fn move_list(&self) -> Arc<Vec<String>> {
        self.move_list.clone()
    }
    pub fn full_pp(&self, id: usize, ups: u32) -> u32 {
        self.pp.get(id).map_or(0, |p| p * (5 + ups.min(3)) / 5)
    }

    pub fn can_hold(&self, id: usize) -> bool {
        id == 0 || self.held.has(id)
    }
    /// Legends: Arceus has no held items.
    pub fn holds_items(&self) -> bool {
        self.held_list.len() > 1
    }
    pub fn held_list(&self) -> Arc<Vec<String>> {
        self.held_list.clone()
    }

    /// The most of an item its pocket holds.
    pub fn most_of(&self, pocket: usize, id: usize) -> u32 {
        if self.one.has(id) { 1 } else { self.pockets[pocket].most }
    }
    /// Items are numbered alike in all games, but a few have another name in one of them.
    pub fn item_name(&self, id: usize) -> String {
        match (self.tag, id) {
            // Moves that were HMs in Diamond and Pearl.
            ("BDSP", 420..=427) => format!("TM{}", id - 420 + 93),
            ("PLA", 1640..=1677 | 1729..=1731 | 1751..=1753 | 1783..=1784) => {
                let n = name_of(&names().items, id);
                format!("{} (recipe)", n.split(" (#").next().unwrap_or(&n))
            }
            _ => name_of(&names().items, id),
        }
    }
    pub fn item_id(&self, name: &str) -> Option<usize> {
        match self.tag {
            // Dive got a new number in Omega Ruby and Alpha Sapphire.
            "AO" if name == "HM07" => Some(737),
            "BDSP" => (420..=427).find(|&i| self.item_name(i) == name),
            "PLA" if name.ends_with("(recipe)") => (1640..=1784).find(|&i| self.item_name(i) == name),
            _ => None,
        }
        .or_else(|| index_of(&names().items, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_have_what_each_game_has() {
        for e in 0..13 {
            let r = read(TAGS[e]);
            assert!(r.species.has(387) || r.tag == "SwSh", "{}", r.tag);
            assert!(r.pockets.len() >= 4 && r.move_list.len() > 100, "{}", r.tag);
            for (p, pocket) in r.pockets.iter().enumerate() {
                for id in pocket.items.iter() {
                    let name = r.item_name(id);
                    assert!(!name.starts_with('#'), "{} item {id} has no name", r.tag);
                    assert_eq!(r.item_id(&name), Some(id), "{} {name}", r.tag);
                    assert!(r.most_of(p, id) >= 1);
                }
            }
            for (species, forms) in &r.forms {
                assert!(r.has_species(*species));
                for &f in forms {
                    let name = form_name(*species, f);
                    assert!(!name.starts_with("Form "), "{species} form {f}");
                    assert_eq!(form_number(*species, &name), Some(f));
                }
            }
        }
        let (dp, bdsp, swsh, pla, sv) = (rules(Edition::DiamondPearl), rules(Edition::DiamondPearlRemakes), rules(Edition::SwordShield), rules(Edition::LegendsArceus), rules(Edition::ScarletViolet));
        assert_eq!(dp.item_name(420), "HM01");
        assert_eq!(bdsp.item_name(420), "TM93");
        // No Z-Moves, and no Struggle to pick.
        assert!(!swsh.has_move(622) && !swsh.has_move(165) && swsh.has_move(33));
        // Growlithe is only there as the Hisuian one.
        assert_eq!(pla.forms(58), [1]);
        assert_eq!(sv.forms(128), [0, 1, 2, 3]);
        assert_eq!(dp.full_pp(33, 3), 35 * 8 / 5);
        assert!(!pla.holds_items() && dp.holds_items());
    }
}
