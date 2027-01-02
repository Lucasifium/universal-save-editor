//! Pokémon Essentials v19+ saves (Pokémon Infinite Fusion and other fan games): one Ruby
//! Marshal hash with `:player`, `:bag`, `:storage_system` and so on. The Marshal reader
//! does the reading and writing; this module adds what the game itself keeps in step:
//!
//! * the caps the game clamps to (money 999,999, 999 of an item, IVs 0–31, EVs 0–252…);
//! * a Pokémon's Exp. Points follow its level (and the level its Exp.), using the game's
//!   six growth rates, because the game works the level out from Exp. after the next battle;
//! * its stats are worked out again after a change to level, IVs, EVs or nature, with the
//!   game's own formula, when the save carries the species' base stats (Infinite Fusion
//!   keeps them with each Pokémon) and the stored stats match that formula;
//! * natures are picked from the game's 25, and shininess can be switched on for a
//!   Pokémon whose save still says "work it out" (nil);
//! * in Infinite Fusion, whose Pokémon, items and moves are known (`pif`), the species, Ability,
//!   moves and held item can be changed and items added to the bag. The save only keeps the
//!   names of these; the game looks everything else up again when it needs it.

use super::pif;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const KIND: &str = "Essentials fan-game save (Ruby Marshal)";

const PARTY: &str = "/Part 1/player/@party/";
const BOXES: &str = "/Part 1/storage_system/@boxes/";
/// Infinite Fusion's difficulty switches (Easy, Hard; neither on is Normal).
pub const SWITCH_EASY: &str = "/Part 1/switches/@data/665";
pub const SWITCH_HARD: &str = "/Part 1/switches/@data/666";
/// Infinite Fusion's "no levels" mode: stats then follow the badge count, not the level.
const SWITCH_NO_LEVELS: &str = "/Part 1/switches/@data/774";

pub const MAX_MONEY: i64 = 999_999;
pub const MAX_COINS: i64 = 99_999;
pub const MAX_PER_SLOT: i64 = 999;

/// The 25 natures in the game's order; nature n raises stat n / 5 and lowers stat n % 5
/// of Attack, Defense, Speed, Sp. Atk, Sp. Def (the same stat both ways: no change).
pub const NATURES: [&str; 25] = [
    "HARDY", "LONELY", "BRAVE", "ADAMANT", "NAUGHTY", "BOLD", "DOCILE", "RELAXED", "IMPISH", "LAX", "TIMID", "HASTY", "SERIOUS", "JOLLY", "NAIVE", "MODEST", "MILD", "QUIET", "BASHFUL", "RASH", "CALM", "GENTLE", "SASSY", "CAREFUL", "QUIRKY",
];
const NATURE_STATS: [&str; 5] = ["ATTACK", "DEFENSE", "SPEED", "SPECIAL_ATTACK", "SPECIAL_DEFENSE"];
/// Stat key in `@iv`/`@ev`/base stats → the Pokémon's stored stat.
const STATS: [(&str, &str); 6] = [("HP", "@totalhp"), ("ATTACK", "@attack"), ("DEFENSE", "@defense"), ("SPECIAL_ATTACK", "@spatk"), ("SPECIAL_DEFENSE", "@spdef"), ("SPEED", "@speed")];

/// Growth rates, by the names the game stores (`@growth_rate`).
const RATES: [&str; 6] = ["Medium", "Erratic", "Fluctuating", "Parabolic", "Fast", "Slow"];

/// Exp. Points needed to reach `level` at a growth rate (level 1 is 0).
pub fn min_exp(rate: &str, level: i64) -> i64 {
    let n = level.clamp(1, 100);
    if n == 1 {
        return 0;
    }
    let c = n * n * n;
    match rate {
        "Erratic" => match n {
            ..=50 => c * (100 - n) / 50,
            51..=68 => c * (150 - n) / 100,
            69..=98 => c * ((1911 - 10 * n) / 3) / 500,
            _ => c * (160 - n) / 100,
        },
        "Fluctuating" => match n {
            ..=15 => c * ((n + 1) / 3 + 24) / 50,
            16..=36 => c * (n + 14) / 50,
            _ => c * (n / 2 + 32) / 50,
        },
        "Parabolic" => c * 6 / 5 - 15 * n * n + 100 * n - 140,
        "Fast" => c * 4 / 5,
        "Slow" => c * 5 / 4,
        _ => c,
    }
}

/// The level a Pokémon with `exp` Exp. Points is at.
pub fn level_for_exp(rate: &str, exp: i64) -> i64 {
    (1..=100).rev().find(|&l| exp >= min_exp(rate, l)).unwrap_or(1)
}

/// The fewest Exp. Points that put a Pokémon at `level` whichever of `rates` it has, if
/// there is such a number (with one rate, simply where that level starts).
fn exp_for_level(rates: &[&str], level: i64) -> Option<i64> {
    if !(1..=100).contains(&level) {
        return None;
    }
    let lo = rates.iter().map(|r| min_exp(r, level)).max()?;
    let hi = if level == 100 { i64::MAX } else { rates.iter().map(|r| min_exp(r, level + 1)).min()? };
    (lo < hi).then_some(lo)
}

/// The level `exp` gives, if all of `rates` agree on it.
fn level_of(rates: &[&str], exp: i64) -> Option<i64> {
    let l = level_for_exp(rates.first()?, exp);
    rates.iter().all(|r| level_for_exp(r, exp) == l).then_some(l)
}

/// Splits a pointer into (the Pokémon's pointer, the field below it) for party and PC Pokémon.
pub fn mon_field(p: &str) -> Option<(&str, &str)> {
    let digits = |s: &str| s.find('/').filter(|&i| i > 0 && s[..i].bytes().all(|b| b.is_ascii_digit()));
    let cut = if let Some(rest) = p.strip_prefix(PARTY) {
        PARTY.len() + digits(rest)?
    } else {
        let rest = p.strip_prefix(BOXES)?;
        let a = digits(rest)?;
        let rest2 = rest[a..].strip_prefix("/@pokemon/")?;
        BOXES.len() + a + "/@pokemon/".len() + digits(rest2)?
    };
    Some((&p[..cut], &p[cut + 1..]))
}

/// A value the reader hands over whole, because it can change into something else: a nil or a
/// symbol another one, a list a longer one.
pub fn whole_value(p: &str) -> bool {
    if p == SWITCH_EASY || p == SWITCH_HARD || pocket_of(p).is_some() {
        return true;
    }
    mon_field(p).is_some_and(|(_, f)| WHOLE.contains(&f))
}

const WHOLE: [&str; 15] = [
    "@species", "@species_data", "@ability", "@ability_index", "@item", "@name", "@poke_ball", "@shiny", "@head_shiny", "@body_shiny", "@nature", "@gender", "@moves", "@spriteform_body", "@spriteform_head",
];

const POCKETS: &str = "/Part 1/bag/@pockets/";

/// `/Part 1/bag/@pockets/2` → 2.
fn pocket_of(p: &str) -> Option<usize> {
    p.strip_prefix(POCKETS)?.parse().ok()
}

/// Is this Marshal tree an Essentials v19+ save?
pub fn looks(root: &Value) -> bool {
    let p = |s: &str| root.pointer(s).is_some();
    p("/Part 1/player/@party") && p("/Part 1/bag/@pockets") && p("/Part 1/storage_system/@boxes") && root.get("Part 2").is_none()
}

/// Is an Essentials v19+ save one of Infinite Fusion's? It keeps two things of its own: a
/// Pokémon's Exp. from before it was fused, and whether New Game Plus is open.
pub fn is_infinite_fusion(root: &Value) -> bool {
    root.pointer("/Part 1/player/@new_game_plus_unlocked").is_some() || root.pointer("/Part 1/player/@party/0/@exp_when_fused_head").is_some()
}

/// Infinite Fusion's own limits, for a save made by it.
#[derive(Clone, Copy, Debug)]
pub struct Fusion {
    pub last_species: u32,
    version: (u32, u32),
}

impl Fusion {
    /// Checks that every Pokémon in the save is one of the game's, under the same number.
    fn of(view: &Value, mons: &HashSet<String>) -> Option<Fusion> {
        let version = pif::version(view.pointer("/Part 1/game_version")?.as_str()?);
        let mut marked = is_infinite_fusion(view);
        for m in mons {
            let m = view.pointer(m)?;
            marked |= m.get("@exp_when_fused_head").is_some();
            for d in ["/@species_data", "/@species_data/@body_pokemon", "/@species_data/@head_pokemon"] {
                let Some(d) = m.pointer(d).filter(|d| d.is_object()) else { continue };
                let id = d.get("@id")?.as_str()?;
                let same = match pif::by_sym(id) {
                    Some(s) => int(d, "/@id_number") == Some(s.id as i64),
                    // Newer versions can add Pokémon, but only after the ones listed.
                    None => pif::fused_ids(id).is_some() || int(d, "/@id_number").is_some_and(|n| n > 501),
                };
                if !same {
                    return None;
                }
            }
        }
        marked.then_some(Fusion { last_species: pif::last_species(version), version })
    }

    pub fn has_species(self, sym: &str) -> bool {
        let known = |id: u32| (1..=self.last_species).contains(&id);
        match pif::fused_ids(sym) {
            Some((b, h)) => known(b) && known(h),
            None => sym.starts_with(':') && pif::by_sym(sym).is_some_and(|s| known(s.id)),
        }
    }

    /// Items that can be put in `pocket`, by name.
    pub fn items(self, pocket: usize) -> impl Iterator<Item = &'static pif::Item> {
        pif::items().iter().filter(move |i| i.add && i.pocket == pocket && i.in_version(self.version))
    }

    pub fn can_hold(self, sym: &str) -> bool {
        sym.starts_with(':') && pif::item(sym).is_some_and(|i| i.hold && i.in_version(self.version))
    }
}

#[derive(Debug, Default)]
pub struct Info {
    /// Leaf → (lowest, highest) the game accepts.
    limits: HashMap<usize, (i64, i64)>,
    /// Leaf → (Pokémon pointer, field) for the fields with rules of their own.
    mon_leaves: HashMap<usize, (String, String)>,
    /// Leaf → bag pocket, for the list of what is in it.
    pockets: HashMap<usize, usize>,
    /// What the save held where that is outside what is accepted now, or worth going back to.
    was: HashMap<usize, Value>,
    /// Pokémon pointer → its growth rate, or the rates its stored level and Exp. fit when
    /// the save doesn't name it (older versions).
    rates: HashMap<String, Vec<&'static str>>,
    /// Pokémon whose stored stats follow the formula, so they can be worked out again.
    stats_ok: HashSet<String>,
    nature_list: Arc<Vec<String>>,
    /// Items this save shows the game lets a Pokémon hold, and the Poké Balls it has.
    holdable: Arc<Vec<String>>,
    balls: Arc<Vec<String>>,
    /// The same as shown to the player, in the same order.
    hold_names: Vec<String>,
    ball_names: Vec<String>,
    pub fusion: Option<Fusion>,
}

fn int(v: &Value, p: &str) -> Option<i64> {
    v.pointer(p)?.as_i64()
}

fn sym(v: &Value, p: &str) -> Option<String> {
    v.pointer(p)?.as_str()?.strip_prefix(':').map(str::to_string)
}

/// A Pokémon's base stats and growth rate: from the species data the save keeps with it while
/// that is still about the same species, else from Infinite Fusion's own list.
fn species_facts(m: &Value) -> Option<([i64; 6], &'static str)> {
    let d = m.get("@species_data").filter(|d| d.is_object() && d.get("@species") == m.get("@species"));
    if let Some(d) = d {
        let mut base = [0; 6];
        for (b, (key, _)) in base.iter_mut().zip(STATS) {
            *b = int(d, &format!("/@base_stats/{key}"))?;
        }
        let r = sym(d, "/@growth_rate")?;
        return Some((base, RATES.into_iter().find(|x| *x == r)?));
    }
    let k = pif::mon(m.get("@species")?.as_str()?)?;
    Some((k.base, k.rate))
}

/// The stats the game's `calc_stats` gives the Pokémon `m`, at `level`.
fn calc_stats(m: &Value, base: &[i64; 6], level: i64) -> Option<Vec<(&'static str, i64)>> {
    let nature = sym(m, "/@nature_for_stats").or_else(|| sym(m, "/@nature"))?;
    let ni = NATURES.iter().position(|n| *n == nature)?;
    let ivmax = |s: &str| m.pointer(&format!("/@ivMaxed/{s}")).and_then(Value::as_bool).unwrap_or(false);
    let mut out = vec![];
    for (&base, (key, field)) in base.iter().zip(STATS) {
        let iv = if ivmax(key) { 31 } else { int(m, &format!("/@iv/{key}"))? };
        let ev = int(m, &format!("/@ev/{key}"))?;
        let core = (base * 2 + iv + ev / 4) * level / 100;
        let v = if key == "HP" {
            if base == 1 || sym(m, "/@ability").as_deref() == Some("WONDERGUARD") {
                1
            } else {
                core + level + 10
            }
        } else {
            let si = NATURE_STATS.iter().position(|s| *s == key)?;
            let (up, down) = (ni / 5, ni % 5);
            let modi = 100 + if up != down && si == up { 10 } else { 0 } - if up != down && si == down { 10 } else { 0 };
            (core + 5) * modi / 100
        };
        out.push((field, v));
    }
    Some(out)
}

/// The stats a made-up Pokémon should have.
#[cfg(any(test, feature = "testing"))]
pub fn stats_of(m: &Value, level: i64) -> Vec<(&'static str, i64)> {
    species_facts(m).and_then(|(b, _)| calc_stats(m, &b, level)).unwrap()
}

fn stored_stats(m: &Value) -> Option<Vec<(&'static str, i64)>> {
    STATS.iter().map(|(_, f)| Some((*f, int(m, &format!("/{f}"))?))).collect()
}

/// The level stats go by: the Pokémon's own, or one from the badge count in "no levels" mode.
fn stat_level(view: &Value, pif: bool, own: i64) -> i64 {
    if !pif || !view.pointer(SWITCH_NO_LEVELS).and_then(Value::as_bool).unwrap_or(false) {
        return own;
    }
    let badges = view.pointer("/Part 1/player/@badges").and_then(Value::as_array).map_or(0, |b| b.iter().filter(|x| **x == Value::Bool(true)).count() as i64);
    ((badges * 58 + 60 + 9) / 10).min(100)
}

/// The PP a move has with `ups` PP Ups.
pub fn full_pp(base: i64, ups: i64) -> i64 {
    base + base * ups / 5
}

const MAX_MOVES: usize = 4;
const MOVE_CLASS: &str = "Pokemon::Move";
/// The longest nickname: Infinite Fusion's, and Essentials' own for other games.
pub const MAX_NICKNAME: (usize, usize) = (16, 10);

/// A move as a Pokémon that has just learned it knows it.
pub fn new_move(m: &pif::Move) -> Value {
    serde_json::json!({ "__class__": MOVE_CLASS, "@id": format!(":{}", m.sym), "@ppup": 0, "@pp": m.pp })
}

impl Info {
    /// `editable` loses the values that turn out to have nothing they could be changed to.
    pub fn build(view: &Value, editable: &mut HashMap<String, usize>) -> Info {
        let mons: HashSet<String> = editable.keys().filter_map(|p| mon_field(p)).filter(|(_, f)| *f == "@level").map(|(m, _)| m.to_string()).collect();
        let mut info = Info { nature_list: Arc::new(NATURES.iter().map(|n| format!(":{n}")).collect()), fusion: Fusion::of(view, &mons), ..Default::default() };
        let pif = info.fusion.is_some();
        editable.retain(|p, _| match mon_field(p) {
            Some((_, "@species" | "@species_data" | "@ability" | "@ability_index" | "@moves" | "@spriteform_body" | "@spriteform_head")) => pif,
            Some(_) => true,
            // Another game can use the difficulty's two switches for anything.
            None if p == SWITCH_EASY || p == SWITCH_HARD => pif,
            None => pocket_of(p).is_none_or(|n| pif && (1..8).contains(&n)),
        });
        for (p, &leaf) in editable.iter() {
            let lim = match p.as_str() {
                "/Part 1/player/@money" => Some((0, MAX_MONEY)),
                "/Part 1/player/@coins" => Some((0, MAX_COINS)),
                "/Part 1/player/@battle_points" | "/Part 1/player/@soot" => Some((0, 9_999)),
                _ if p.starts_with(POCKETS) && p.ends_with("/1") && p.matches('/').count() == 6 => Some((1, MAX_PER_SLOT)),
                _ => None,
            };
            if let Some(l) = lim {
                info.limits.insert(leaf, l);
            }
            if let Some(n) = pocket_of(p) {
                info.pockets.insert(leaf, n);
            }
            let value = view.pointer(p).filter(|v| !v.is_object());
            if whole_value(p) || lim.is_some() {
                info.was.extend(value.map(|v| (leaf, v.clone())));
            }
            let Some((mon, field)) = mon_field(p) else { continue };
            let one = field.matches('/').count() == 1;
            let lim = match field {
                "@level" => Some((1, 100)),
                "@happiness" => Some((0, 255)),
                f if f.starts_with("@iv/") && one => Some((0, 31)),
                f if f.starts_with("@ev/") && one => Some((0, 252)),
                f if f.starts_with("@moves/") && f.ends_with("/@ppup") => Some((0, 3)),
                _ => None,
            };
            if let Some(l) = lim {
                info.limits.insert(leaf, l);
                info.was.extend(value.map(|v| (leaf, v.clone())));
            }
            if lim.is_some() || field == "@exp" || WHOLE.contains(&field) || field.starts_with("@moves/") {
                info.mon_leaves.insert(leaf, (mon.to_string(), field.to_string()));
            }
        }
        for mon in &mons {
            let Some(m) = view.pointer(mon) else { continue };
            let (Some(level), Some(exp)) = (int(m, "/@level"), int(m, "/@exp")) else { continue };
            let facts = species_facts(m).filter(|_| pif || m.get("@species_data").is_some_and(Value::is_object));
            if facts.is_none() {
                let rates: Vec<&'static str> = RATES.into_iter().filter(|r| level_for_exp(r, exp) == level).collect();
                if !rates.is_empty() {
                    info.rates.insert(mon.clone(), rates);
                }
            }
            if let Some((base, rate)) = facts {
                info.rates.insert(mon.clone(), vec![rate]);
                if calc_stats(m, &base, stat_level(view, pif, level)).is_some_and(|c| Some(c) == stored_stats(m)) {
                    info.stats_ok.insert(mon.clone());
                }
            }
        }
        // Outside Infinite Fusion the game's lists aren't known, but what is in the bag shows
        // some of what it has: pockets 1 to 3, 5 and 7 hold things a Pokémon can carry.
        if !pif {
            let ids = |n: usize| view.pointer(&format!("{POCKETS}{n}")).and_then(Value::as_array).into_iter().flatten().filter_map(|e| Some(e.get(0)?.as_str()?.to_string()));
            let mut hold: Vec<String> = [1, 2, 3, 5, 7].into_iter().flat_map(ids).collect();
            let mut balls: Vec<String> = ids(3).collect();
            for m in mons.iter().filter_map(|m| view.pointer(m)) {
                hold.extend(m.get("@item").and_then(Value::as_str).map(str::to_string));
                balls.extend(m.get("@poke_ball").and_then(Value::as_str).map(str::to_string));
            }
            for l in [&mut hold, &mut balls] {
                l.retain(|s| s.starts_with(':'));
                l.sort_unstable();
                l.dedup();
            }
            (info.holdable, info.balls) = (Arc::new(hold), Arc::new(balls));
        } else if let Some(f) = info.fusion {
            let names = |it: &mut dyn Iterator<Item = &'static pif::Item>| Arc::new(it.map(|i| format!(":{}", i.sym)).collect::<Vec<_>>());
            info.holdable = names(&mut pif::items().iter().filter(|i| f.can_hold(&format!(":{}", i.sym))));
            info.balls = names(&mut f.items(3));
        }
        for (ids, names) in [(&mut info.holdable, &mut info.hold_names), (&mut info.balls, &mut info.ball_names)] {
            let mut l: Vec<(String, String)> = ids.iter().map(|s| (item_name(s), s.clone())).collect();
            l.sort();
            let (n, i): (Vec<_>, Vec<_>) = l.into_iter().unzip();
            (*names, *ids) = (n, Arc::new(i));
        }
        info
    }

    /// What a Pokémon can hold, and the Poké Balls it can be in.
    pub fn holdable(&self) -> (&[String], &[String]) {
        (&self.holdable, &self.hold_names)
    }

    pub fn balls(&self) -> (&[String], &[String]) {
        (&self.balls, &self.ball_names)
    }

    fn rates(&self, mon: &str, view: &Value) -> Vec<&'static str> {
        if self.fusion.is_some() {
            if let Some((_, r)) = view.pointer(mon).and_then(species_facts) {
                return vec![r];
            }
        }
        self.rates.get(mon).cloned().unwrap_or_default()
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if self.was.get(&leaf) == Some(v) {
            return Ok(());
        }
        if let Some(&(lo, hi)) = self.limits.get(&leaf) {
            crate::tree::int_in(v, lo as i128, hi as i128, "This number")?;
        }
        if let Some(&n) = self.pockets.get(&leaf) {
            return self.check_pocket(n, self.was.get(&leaf).unwrap_or(&Value::Null), v);
        }
        let Some((_, field)) = self.mon_leaves.get(&leaf) else { return Ok(()) };
        let s = v.as_str();
        let one_of = |l: &[String]| s.is_some_and(|s| l.iter().any(|x| x == s));
        let (ok, why) = match field.as_str() {
            "@nature" => (one_of(&self.nature_list), "Pick one of the 25 natures"),
            "@item" => (v.is_null() || one_of(&self.holdable), "A Pokémon can't hold this"),
            "@poke_ball" => (one_of(&self.balls), "Pick one of the game's Poké Balls"),
            "@shiny" | "@head_shiny" | "@body_shiny" => (v.is_null() || v.is_boolean(), "must be on/off"),
            "@species" => (s.is_some_and(|s| self.fusion.is_some_and(|f| f.has_species(s))), "This version of the game doesn't have that Pokémon"),
            "@name" => {
                let max = if self.fusion.is_some() { MAX_NICKNAME.0 } else { MAX_NICKNAME.1 };
                let fits = |s: &str| (1..=max).contains(&s.chars().count()) && !s.starts_with(':') && !s.chars().any(char::is_control);
                (v.is_null() || s.is_some_and(fits), "That nickname is too long, or starts with a colon")
            }
            "@gender" => (v.is_null() || v.as_i64().is_some_and(|n| (0..=2).contains(&n)), "must be 0, 1 or 2"),
            "@moves" => return check_moves(self.was.get(&leaf).unwrap_or(&Value::Null), v),
            "@species_data" | "@spriteform_body" | "@spriteform_head" => (v.is_null(), "The game fills this in"),
            "@ability" | "@ability_index" => return Ok(()), // depends on the species, see `check_with`
            _ => return Ok(()),
        };
        if ok { Ok(()) } else { Err(why.into()) }
    }

    pub fn check_with(&self, leaf: usize, v: &Value, view: &Value) -> Result<(), String> {
        if self.was.get(&leaf) == Some(v) {
            return Ok(());
        }
        let Some((mon, field)) = self.mon_leaves.get(&leaf) else { return Ok(()) };
        let Some(m) = view.pointer(mon) else { return Ok(()) };
        let n = v.as_i64().unwrap_or(0);
        match field.as_str() {
            "@level" | "@exp" => {
                let r = self.rates(mon, view);
                let ok = if field == "@level" { exp_for_level(&r, n).is_some() } else { level_of(&r, n).is_some() };
                if !ok {
                    return Err(problem!(Fixed, "The save doesn't say how fast this Pokémon levels up, and the growth rates it could have don't agree on this; change it in the game").into());
                }
            }
            "@ability" | "@ability_index" => {
                let list = m.get("@species").and_then(Value::as_str).and_then(pif::mon).map(|k| k.abilities).unwrap_or_default();
                let ok = list.iter().any(|(i, a)| if field == "@ability" { v.as_str().and_then(|s| s.strip_prefix(':')) == Some(*a) } else { v.as_i64() == Some(*i) });
                if !ok {
                    return Err("This Pokémon can't have that Ability".into());
                }
            }
            f if f.starts_with("@moves/") && f.ends_with("/@pp") => {
                let mv = m.pointer(&format!("/{}", f.trim_end_matches("/@pp")));
                let full = mv.and_then(|mv| Some(full_pp(pif::move_of(mv.get("@id")?.as_str()?)?.pp, int(mv, "/@ppup")?)));
                if let Some(full) = full.filter(|_| self.fusion.is_some()) {
                    crate::tree::int_in(v, 0, full as i128, "This number")?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn check_pocket(&self, pocket: usize, was: &Value, v: &Value) -> Result<(), String> {
        let rows = |v: &Value| -> Option<Vec<(String, i64)>> {
            v.as_array()?.iter().map(|e| e.as_array().filter(|e| e.len() == 2).and_then(|e| Some((e[0].as_str()?.to_string(), e[1].as_i64()?)))).collect()
        };
        let (Some(fusion), Some(now)) = (self.fusion, rows(v)) else { return Err(problem!(Fixed).into()) };
        let was = rows(was).unwrap_or_default();
        let times = |l: &[(String, i64)], s: &str| l.iter().filter(|(x, _)| x == s).count();
        for (s, n) in &now {
            if !(1..=MAX_PER_SLOT).contains(n) && !was.contains(&(s.clone(), *n)) {
                return Err(format!("this must be a number from 1 to {MAX_PER_SLOT}"));
            }
            let known = fusion.items(pocket).any(|i| Some(i.sym) == s.strip_prefix(':'));
            let before = times(&was, s);
            if times(&now, s) > before.max(known as usize) {
                return Err(problem!(CantAdd, "That item can't be added to this pocket").into());
            }
        }
        for (s, _) in &was {
            if times(&now, s) < times(&was, s) && !fusion.items(pocket).any(|i| Some(i.sym) == s.strip_prefix(':')) {
                return Err("The game may still need this item, so it has to stay in the bag".into());
            }
        }
        Ok(())
    }

    pub fn choices(&self, leaf: usize, view: &Value) -> Option<Arc<Vec<String>>> {
        let (mon, field) = self.mon_leaves.get(&leaf)?;
        match field.as_str() {
            "@nature" => Some(self.nature_list.clone()),
            "@item" => Some(self.holdable.clone()),
            "@poke_ball" => Some(self.balls.clone()),
            "@ability" => {
                let mut l: Vec<String> = pif::mon(view.pointer(mon)?.get("@species")?.as_str()?)?.abilities.iter().map(|(_, a)| format!(":{a}")).collect();
                let mut seen = HashSet::new();
                l.retain(|a| seen.insert(a.clone()));
                Some(Arc::new(l))
            }
            _ => None,
        }
    }

    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some((mon, field)) = self.mon_leaves.get(&leaf) else { return vec![] };
        let Some(old) = view.pointer(mon) else { return vec![] };
        // The Pokémon as it ends up, changed field by field.
        let mut m = old.clone();
        let mut out: Vec<(String, Value)> = vec![];
        let mut put = |m: &mut Value, f: &str, v: Value| {
            if let Some(t) = m.pointer_mut(&format!("/{f}")) {
                if *t != v || f == "@exp" {
                    *t = v.clone();
                    out.push((format!("{mon}/{f}"), v));
                }
            }
        };
        let mut stats = self.stats_ok.contains(mon);
        match field.as_str() {
            "@species" => {
                let Some(k) = old.get("@species").and_then(Value::as_str).and_then(pif::mon) else { return vec![] };
                let fused = old.get("@species").and_then(Value::as_str).and_then(pif::fused_ids).is_some();
                put(&mut m, "@species_data", Value::Null);
                for f in ["@forced_form", "@spriteform_body", "@spriteform_head"] {
                    put(&mut m, f, Value::Null);
                }
                put(&mut m, "@form", Value::from(0));
                if !fused {
                    for f in ["@exp_when_fused_head", "@exp_when_fused_body"] {
                        put(&mut m, f, Value::Null);
                    }
                    for f in ["@head_shiny", "@body_shiny"] {
                        if old.get(f) == Some(&Value::Bool(true)) {
                            put(&mut m, f, Value::Bool(false));
                        }
                    }
                } else if old.get("@shiny") == Some(&Value::Bool(true)) && !half_shiny(old) {
                    for f in ["@head_shiny", "@body_shiny"] {
                        put(&mut m, f, Value::Bool(true));
                    }
                }
                let gender = match (k.gender, int(old, "/@gender")) {
                    ("m", _) => Some(0),
                    ("f", _) => Some(1),
                    // A fusion keeps the gender its body had.
                    ("n", _) if !fused => Some(2),
                    ("b", Some(2)) => Some((int(old, "/@personalID").unwrap_or(0) & 1).abs()),
                    _ => None,
                };
                if let Some(g) = gender {
                    put(&mut m, "@gender", Value::from(g));
                }
                let i = int(old, "/@ability_index").unwrap_or_else(|| int(old, "/@personalID").unwrap_or(0) & 1);
                if let Some((i, a)) = k.abilities.iter().find(|(x, _)| *x == i).or(k.abilities.first()) {
                    put(&mut m, "@ability", Value::from(format!(":{a}")));
                    put(&mut m, "@ability_index", Value::from(*i));
                }
                if let (Some(level), Some(exp)) = (int(old, "/@level"), int(old, "/@exp")) {
                    if level_for_exp(k.rate, exp) != level {
                        put(&mut m, "@exp", Value::from(min_exp(k.rate, level)));
                    }
                }
                stats = true;
            }
            "@ability" => {
                let i = old.get("@species").and_then(Value::as_str).and_then(pif::mon).and_then(|k| k.abilities.iter().find(|(_, a)| sym(old, "/@ability").as_deref() == Some(a)).map(|x| x.0));
                if let Some(i) = i {
                    put(&mut m, "@ability_index", Value::from(i));
                }
            }
            "@shiny" => {
                let on = old.get("@shiny") == Some(&Value::Bool(true));
                let fused = old.get("@species").and_then(Value::as_str).and_then(pif::fused_ids).is_some();
                // The game colours the half of a fusion that is marked shiny.
                if fused && on != half_shiny(old) {
                    for f in ["@head_shiny", "@body_shiny"] {
                        put(&mut m, f, Value::Bool(on));
                    }
                }
                stats = false;
            }
            "@level" => {
                if let Some(e) = int(old, "/@level").and_then(|l| exp_for_level(&self.rates(mon, view), l)) {
                    put(&mut m, "@exp", Value::from(e));
                }
            }
            "@exp" => {
                let rates = self.rates(mon, view);
                if let Some(e) = int(old, "/@exp") {
                    let e = e.clamp(0, rates.iter().map(|r| min_exp(r, 100)).min().unwrap_or(0));
                    put(&mut m, "@exp", Value::from(e));
                    if let Some(l) = level_of(&rates, e) {
                        put(&mut m, "@level", Value::from(l));
                    }
                }
            }
            "@moves" => {
                let as_it_was = |m: &Value| self.was.get(&leaf).and_then(Value::as_array).is_some_and(|w| w.contains(m));
                let mut l = old.get("@moves").cloned().unwrap_or_default();
                for m in l.as_array_mut().into_iter().flatten().filter(|m| !as_it_was(m)) {
                    let full = m.get("@id").and_then(Value::as_str).and_then(pif::move_of).and_then(|k| Some(full_pp(k.pp, int(m, "/@ppup")?)));
                    if let Some(full) = full.filter(|f| int(m, "/@pp").is_some_and(|pp| pp > *f)) {
                        m["@pp"] = Value::from(full);
                    }
                }
                put(&mut m, "@moves", l);
                stats = false;
            }
            f if f.starts_with("@moves/") && f.ends_with("/@ppup") => {
                let at = f.trim_end_matches("/@ppup");
                let mv = old.pointer(&format!("/{at}"));
                if let Some(full) = mv.and_then(|mv| Some(full_pp(pif::move_of(mv.get("@id")?.as_str()?)?.pp, int(mv, "/@ppup")?))).filter(|_| self.fusion.is_some()) {
                    if int(old, &format!("/{at}/@pp")).is_some_and(|pp| pp > full) {
                        put(&mut m, &format!("{at}/@pp"), Value::from(full));
                    }
                }
                stats = false;
            }
            "@nature" => {}
            f if f.starts_with("@iv/") || f.starts_with("@ev/") => {}
            _ => stats = false,
        }
        if stats {
            let level = stat_level(view, self.fusion.is_some(), int(&m, "/@level").unwrap_or(1));
            if let (Some(new), Some(was)) = (species_facts(&m).and_then(|(b, _)| calc_stats(&m, &b, level)), stored_stats(old)) {
                let hp = int(old, "/@hp").unwrap_or(0);
                let hp_lost = was.iter().find(|(f, _)| *f == "@totalhp").map_or(0, |x| x.1) - hp;
                for (f, v) in new {
                    put(&mut m, f, Value::from(v));
                    if f == "@totalhp" {
                        put(&mut m, "@hp", Value::from(if hp <= 0 { hp } else { (v - hp_lost).max(1) }));
                    }
                }
            }
        }
        out
    }
}

/// ":THUNDER_STONE" → "Thunder Stone".
pub fn nice(sym: &str) -> String {
    let s = sym.trim_start_matches(':');
    if let Some(rest) = s.strip_prefix("DNA").filter(|r| !r.is_empty()) {
        return format!("DNA {}", nice(rest));
    }
    s.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn item_name(sym: &str) -> String {
    pif::item(sym).map_or_else(|| nice(sym), |i| i.name.to_string())
}

fn half_shiny(m: &Value) -> bool {
    ["@head_shiny", "@body_shiny"].iter().any(|f| m.get(*f) == Some(&Value::Bool(true)))
}

/// A Pokémon knows one to four moves, each once, with no more PP than the move has.
fn check_moves(was: &Value, v: &Value) -> Result<(), String> {
    let ids = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|m| Some(m.get("@id")?.as_str()?.to_string())).collect() };
    let (was, now) = (ids(was), ids(v));
    let list = v.as_array().ok_or("A Pokémon needs at least one move")?;
    if list.is_empty() || list.len() > MAX_MOVES || now.len() != list.len() {
        return Err("A Pokémon knows one to four moves".into());
    }
    for (m, id) in list.iter().zip(&now) {
        if now.iter().filter(|x| *x == id).count() > was.iter().filter(|x| *x == id).count().max(1) {
            return Err(problem!(AlreadyThere, "This Pokémon already knows that move").into());
        }
        let known = pif::move_of(id).filter(|_| id.starts_with(':'));
        if !was.contains(id) && !known.is_some_and(|k| k.pick) {
            return Err("The game doesn't have that move".into());
        }
        let (Some(pp), Some(ups)) = (int(m, "/@pp"), int(m, "/@ppup")) else { return Err(problem!(Lost, "This move is missing its PP").into()) };
        if m.get("__class__").and_then(Value::as_str) != Some(MOVE_CLASS) || !(0..=3).contains(&ups) || pp < 0 {
            return Err(problem!(Damaged, "This move's PP can't be read").into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_rates_match_known_values() {
        // Spot values of the six curves (level 2, 50 and 100).
        let want = [("Medium", [8, 125_000, 1_000_000]), ("Erratic", [15, 125_000, 600_000]), ("Fluctuating", [4, 142_500, 1_640_000]), ("Parabolic", [9, 117_360, 1_059_860]), ("Fast", [6, 100_000, 800_000]), ("Slow", [10, 156_250, 1_250_000])];
        for (r, v) in want {
            assert_eq!([min_exp(r, 2), min_exp(r, 50), min_exp(r, 100)], v, "{r}");
            assert_eq!(min_exp(r, 1), 0);
            for l in 1..=100 {
                assert_eq!(level_for_exp(r, min_exp(r, l)), l, "{r} {l}");
            }
        }
    }

    #[test]
    fn pointers_split_into_pokemon_and_field() {
        assert_eq!(mon_field("/Part 1/player/@party/3/@iv/HP"), Some(("/Part 1/player/@party/3", "@iv/HP")));
        assert_eq!(mon_field("/Part 1/storage_system/@boxes/12/@pokemon/29/@level"), Some(("/Part 1/storage_system/@boxes/12/@pokemon/29", "@level")));
        assert_eq!(mon_field("/Part 1/storage_system/@boxes/12/@name"), None);
        assert_eq!(mon_field("/Part 1/player/@party"), None);
        assert!(whole_value("/Part 1/player/@party/0/@shiny"));
        assert!(whole_value("/Part 1/storage_system/@boxes/0/@pokemon/1/@nature"));
        assert!(!whole_value("/Part 1/player/@party/0/@nature_for_stats"));
        assert!(whole_value("/Part 1/bag/@pockets/3"));
        assert!(!whole_value("/Part 1/bag/@pockets/3/0"));
    }
}
