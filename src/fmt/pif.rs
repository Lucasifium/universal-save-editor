//! What Pokémon Infinite Fusion itself knows about its Pokémon, items, moves and Abilities:
//! base stats, growth rates and Abilities by dex number, which pocket an item goes in, and how
//! two Pokémon make a fusion. Its saves name all of these by symbol (`:POTION`, `:B130H390`).

use std::collections::HashMap;
use std::sync::OnceLock;

pub struct Species {
    pub id: u32,
    pub sym: &'static str,
    pub name: &'static str,
    types: [&'static str; 2],
    /// HP, Attack, Defense, Sp. Atk, Sp. Def, Speed.
    base: [i64; 6],
    rate: &'static str,
    /// `m` or `f` for a single-gender Pokémon, `n` for none, `b` for both.
    gender: &'static str,
    abilities: Vec<&'static str>,
    hidden: Vec<&'static str>,
}

/// A Pokémon as the game works it out, fused or not.
pub struct Mon {
    pub base: [i64; 6],
    pub types: [&'static str; 2],
    pub rate: &'static str,
    pub gender: &'static str,
    /// The Abilities it can have, with the number the save keeps for each.
    pub abilities: Vec<(i64, &'static str)>,
}

pub struct Item {
    pub sym: &'static str,
    pub name: &'static str,
    pub pocket: usize,
    /// Can be put in the bag here (not a key item, an HM or something taken out of the game).
    pub add: bool,
    pub hold: bool,
    since: (u32, u32),
}

pub struct Move {
    pub sym: &'static str,
    pub name: &'static str,
    pub pp: i64,
    pub pick: bool,
}

fn rows(text: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    text.lines().filter(|l| !l.is_empty()).map(|l| l.split('\t').collect())
}

fn list(s: &'static str) -> Vec<&'static str> {
    s.split(',').filter(|x| !x.is_empty()).collect()
}

pub fn species() -> &'static [Species] {
    static T: OnceLock<Vec<Species>> = OnceLock::new();
    T.get_or_init(|| {
        rows(crate::packed_text!("fmt/pif_species.tsv"))
            .filter_map(|r| {
                let [id, sym, name, t1, t2, base, rate, gender, ab, hid] = r[..] else { return None };
                let b: Vec<i64> = base.split(',').filter_map(|n| n.parse().ok()).collect();
                Some(Species { id: id.parse().ok()?, sym, name, types: [t1, t2], base: b.try_into().ok()?, rate, gender, abilities: list(ab), hidden: list(hid) })
            })
            .collect()
    })
}

pub fn items() -> &'static [Item] {
    static T: OnceLock<Vec<Item>> = OnceLock::new();
    T.get_or_init(|| {
        rows(crate::packed_text!("fmt/pif_items.tsv"))
            .filter_map(|r| {
                let [sym, name, pocket, flag, since] = r[..] else { return None };
                Some(Item { sym, name, pocket: pocket.parse().ok()?, add: flag != "-", hold: flag == "h", since: version(since) })
            })
            .collect()
    })
}

pub fn moves() -> &'static [Move] {
    static T: OnceLock<Vec<Move>> = OnceLock::new();
    T.get_or_init(|| rows(crate::packed_text!("fmt/pif_moves.tsv")).filter_map(|r| Some(Move { sym: r.first()?, name: r.get(1)?, pp: r.get(2)?.parse().ok()?, pick: r.len() == 3 })).collect())
}

/// What a Pokémon is given when it gets a fourth move to pick.
pub const FIRST_MOVES: [&str; 4] = ["TACKLE", "GROWL", "SCRATCH", "LEER"];

pub fn item(sym: &str) -> Option<&'static Item> {
    static T: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    T.get_or_init(|| items().iter().enumerate().map(|(i, x)| (x.sym, i)).collect()).get(bare(sym)).map(|&i| &items()[i])
}

pub fn move_of(sym: &str) -> Option<&'static Move> {
    static T: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    T.get_or_init(|| moves().iter().enumerate().map(|(i, x)| (x.sym, i)).collect()).get(bare(sym)).map(|&i| &moves()[i])
}

pub fn ability_name(sym: &str) -> Option<&'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| rows(crate::packed_text!("fmt/pif_abilities.tsv")).filter_map(|r| Some((*r.first()?, *r.get(1)?))).collect()).get(bare(sym)).copied()
}

fn bare(sym: &str) -> &str {
    sym.strip_prefix(':').unwrap_or(sym)
}

pub fn by_id(id: u32) -> Option<&'static Species> {
    species().iter().find(|s| s.id == id)
}

pub fn by_sym(sym: &str) -> Option<&'static Species> {
    static T: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    T.get_or_init(|| species().iter().enumerate().map(|(i, x)| (x.sym, i)).collect()).get(bare(sym)).map(|&i| &species()[i])
}

/// `B130H390` → (body 130, head 390).
pub fn fused_ids(sym: &str) -> Option<(u32, u32)> {
    let (b, h) = bare(sym).strip_prefix('B')?.split_once('H')?;
    let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit()).then(|| s.parse().ok()).flatten();
    Some((digits(b)?, digits(h)?))
}

/// "6.4.3" → (6, 4).
pub fn version(s: &str) -> (u32, u32) {
    let mut n = s.split('.').map(|p| p.parse().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}

/// Every answer `last_species` gives.
pub const LAST_SPECIES: [u32; 3] = [501, 470, 420];

/// The last dex number a game version has. Version 6.0 and 6.1 still call themselves 5.0.0 in
/// their saves, so everything before 6.2 is held to what 5 had.
pub fn last_species(v: (u32, u32)) -> u32 {
    match v {
        v if v >= (6, 4) => LAST_SPECIES[0],
        v if v >= (6, 2) => LAST_SPECIES[1],
        _ => LAST_SPECIES[2],
    }
}

impl Item {
    pub fn in_version(&self, v: (u32, u32)) -> bool {
        self.since == (5, 0) || v >= self.since
    }
}

/// The species `sym` names, worked out the way the game does it: a fusion takes two thirds of
/// its HP, Sp. Atk and Sp. Def from the head and of its Attack, Defense and Speed from the body.
pub fn mon(sym: &str) -> Option<Mon> {
    let Some((b, h)) = fused_ids(sym) else {
        let s = by_sym(sym)?;
        let hidden = s.hidden.iter().enumerate().map(|(i, a)| (i as i64 + 2, *a));
        return Some(Mon { base: s.base, types: s.types, rate: s.rate, gender: s.gender, abilities: s.abilities.iter().enumerate().map(|(i, a)| (i as i64, *a)).chain(hidden).collect() });
    };
    let (b, h) = (by_id(b)?, by_id(h)?);
    let mut base = [0; 6];
    for (i, v) in base.iter_mut().enumerate() {
        let (main, other) = if matches!(i, 0 | 3 | 4) { (h, b) } else { (b, h) };
        *v = (2 * main.base[i] / 3 + other.base[i] / 3).max(1);
    }
    let t1 = if h.types == ["NORMAL", "FLYING"] { h.types[1] } else { h.types[0] };
    let t2 = if b.types[1] == t1 { b.types[0] } else { b.types[1] };
    let rate = ["Fast", "Medium", "Parabolic", "Fluctuating", "Erratic", "Slow"].into_iter().find(|r| *r == b.rate || *r == h.rate).unwrap_or("Medium");
    let second = |s: &Species| s.abilities.get(1).or(s.abilities.first()).copied();
    let hidden = |s: &Species| s.hidden.first().copied().or(second(s));
    let abilities = [b.abilities.first().copied(), h.abilities.first().copied(), second(b), second(h), hidden(b), hidden(h)];
    Some(Mon { base, types: [t1, t2], rate, gender: "n", abilities: abilities.into_iter().enumerate().filter_map(|(i, a)| Some((i as i64, a?))).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_read_whole() {
        assert_eq!(species().len(), crate::packed_text!("fmt/pif_species.tsv").lines().count());
        assert_eq!(items().len(), crate::packed_text!("fmt/pif_items.tsv").lines().count());
        assert_eq!(moves().len(), crate::packed_text!("fmt/pif_moves.tsv").lines().count());
        for id in 1..=501 {
            assert!(by_id(id).is_some(), "{id}");
        }
        let mut names: Vec<&str> = species().iter().filter(|s| s.id <= 501).map(|s| s.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 501, "every Pokémon can be told apart by name");
        for pocket in 1..=7 {
            let mut n: Vec<&str> = items().iter().filter(|i| i.add && i.pocket == pocket).map(|i| i.name).collect();
            let all = n.len();
            n.sort_unstable();
            n.dedup();
            assert_eq!(n.len(), all, "pocket {pocket}");
        }
        assert!(items().iter().all(|i| i.pocket < 8 || !i.add), "key items stay out");
        let mut m: Vec<&str> = moves().iter().filter(|m| m.pick).map(|m| m.name).collect();
        let all = m.len();
        m.sort_unstable();
        m.dedup();
        assert_eq!(m.len(), all);
        for s in species() {
            for a in s.abilities.iter().chain(&s.hidden) {
                assert!(ability_name(a).is_some(), "{a}");
            }
        }
    }

    #[test]
    fn a_fusion_is_worked_out_like_the_game_does() {
        assert_eq!(fused_ids(":B130H390"), Some((130, 390)));
        assert_eq!(fused_ids(":BULBASAUR"), None);
        // Head Charmander (39, 52, 43, 60, 50, 65), body Bulbasaur (45, 49, 49, 65, 65, 45).
        let m = mon(":B1H4").unwrap();
        assert_eq!(m.base, [41, 49, 46, 61, 54, 51]);
        assert_eq!(m.types, ["FIRE", "POISON"]);
        assert_eq!(m.rate, "Parabolic");
        assert_eq!(m.abilities[0], (0, "OVERGROW"));
        assert_eq!(m.abilities[1], (1, "BLAZE"));
        assert!(mon(":B1H9999").is_none());
        assert_eq!(last_species(version("5.0.0")), 420);
        assert_eq!(last_species(version("6.4.5")), 501);
    }
}
