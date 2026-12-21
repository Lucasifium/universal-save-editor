//! Saves of Pokémon fan games made with Pokémon Essentials before v19 (RPG Maker XP). They are
//! several Ruby dumps in a row, and a Pokémon's species, moves and items are numbers.
//!
//! Which Pokémon a number means is up to the game. Most use the National Dex, so a number is
//! only given its name when that species' base stats explain the stats the Pokémon has. Its
//! level (which the save doesn't keep, only the Exp. Points) and new stats then follow too.

use super::pkm::{self, Gen};
use super::pokemon3::{exp_for, level_for};
use serde_json::Value;
use std::collections::HashMap;

pub const KIND: &str = "Essentials fan-game save, before v19 (Ruby Marshal)";

pub const MAX_COINS: i64 = 99_999;
const MAX_MONEY: i64 = 999_999;
/// The most Exp. Points any growth rate reaches (at level 100).
const MAX_EXP: i64 = 1_640_000;
/// The stored stats, in the order of `@iv` and `@ev`.
pub const STATS: [&str; 6] = ["@totalhp", "@attack", "@defense", "@speed", "@spatk", "@spdef"];

/// Where the parts of a save are: the trainer, the bag, the PC and the global values.
#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    pub trainer: String,
    pub bag: String,
    pub storage: String,
    pub global: Option<String>,
}

pub fn parts(root: &Value) -> Option<Parts> {
    let of = |class: &str| root.as_object()?.iter().find(|(_, v)| v.get("__class__").and_then(Value::as_str) == Some(class)).map(|(k, _)| format!("/{k}"));
    let (trainer, bag, storage) = (of("PokeBattle_Trainer")?, of("PokemonBag")?, of("PokemonStorage")?);
    let list = |p: String| root.pointer(&p).is_some_and(Value::is_array);
    let all = list(format!("{trainer}/@party")) && list(format!("{bag}/@pockets")) && list(format!("{storage}/@boxes"));
    all.then_some(Parts { trainer, bag, storage, global: of("PokemonGlobalMetadata") })
}

/// Is this where a Pokémon's name sits, in the party or a box? Such names are often one text
/// used by several Pokémon, so a new one has to be written as a text of its own.
pub fn is_name(ptr: &str) -> bool {
    let number = |s: Option<&str>| s.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
    let mut at = ptr.split('/').skip(2);
    match at.next() {
        Some("@party") => number(at.next()) && at.eq(["@name"]),
        Some("@boxes") => number(at.next()) && at.next() == Some("@pokemon") && number(at.next()) && at.eq(["@name"]),
        _ => false,
    }
}

/// Every Pokémon in the party and the boxes.
fn mons(root: &Value, at: &Parts) -> Vec<String> {
    let len = |p: &str| root.pointer(p).and_then(Value::as_array).map_or(0, Vec::len);
    let party = format!("{}/@party", at.trainer);
    let boxes = format!("{}/@boxes", at.storage);
    let mut all: Vec<String> = (0..len(&party)).map(|i| format!("{party}/{i}")).collect();
    for b in 0..len(&boxes) {
        let p = format!("{boxes}/{b}/@pokemon");
        all.extend((0..len(&p)).map(|i| format!("{p}/{i}")));
    }
    all.retain(|p| root.pointer(p).is_some_and(|m| m.get("@species").is_some_and(Value::is_i64)));
    all
}

fn six(m: &Value, field: &str) -> Option<[u32; 6]> {
    let l = m.get(field)?.as_array()?;
    let v: Vec<u32> = l.iter().filter_map(|x| u32::try_from(x.as_i64()?).ok()).filter(|n| *n < 1000).collect();
    v.try_into().ok()
}

pub fn nature(m: &Value) -> Option<usize> {
    let own = m.get("@natureflag").and_then(Value::as_i64).or_else(|| Some(m.get("@personalID")?.as_i64()? % 25))?;
    usize::try_from(own).ok().filter(|n| *n < 25)
}

/// A species as the National Dex has it, and how it is worked out there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Species {
    pub number: usize,
    gen: Gen,
    form: usize,
}

impl Species {
    fn growth(self) -> u16 {
        pkm::base_for(self.gen, self.number, self.form).map_or(0, |b| b.growth as u16)
    }

    pub fn level(self, exp: i64) -> i64 {
        level_for(self.growth(), exp.clamp(0, MAX_EXP) as u32) as i64
    }

    /// The Exp. Points a level starts at. The game counts from 0 at level 1.
    pub fn exp(self, level: i64) -> i64 {
        if level <= 1 { 0 } else { exp_for(self.growth(), level.min(100) as u32) as i64 }
    }

    fn stats(self, m: &Value) -> Option<[u32; 6]> {
        let level = self.level(m.get("@exp")?.as_i64()?) as u32;
        pkm::calc_stats(self.gen, self.number, self.form, six(m, "@iv")?, six(m, "@ev")?, level, nature(m)?)
    }

    pub fn name(self) -> &'static str {
        &pkm::names().species[self.number]
    }
}

/// The species and form numbers as the save has them.
fn which(m: &Value) -> [i64; 2] {
    ["@species", "@form"].map(|f| m.get(f).and_then(Value::as_i64).unwrap_or(0))
}

/// The species whose base stats give exactly the stats this Pokémon has.
fn species(m: &Value) -> Option<Species> {
    let number = usize::try_from(m.get("@species")?.as_i64()?).ok().filter(|n| *n > 0)?;
    let mut stored = [0; 6];
    for (s, f) in stored.iter_mut().zip(STATS) {
        *s = u32::try_from(m.get(f)?.as_i64()?).ok()?;
    }
    let form = m.get("@form").and_then(Value::as_i64).and_then(|f| usize::try_from(f).ok()).unwrap_or(0);
    let gens = [Gen::G9, Gen::G8, Gen::G7, Gen::G6, Gen::G5, Gen::G4];
    gens.into_iter().filter(|g| number <= g.max_species()).map(|gen| Species { number, gen, form }).find(|s| s.stats(m) == Some(stored))
}

#[derive(Debug, Default)]
pub struct Info {
    limits: HashMap<usize, (i64, i64)>,
    /// What a limited value was when the save was opened, which it can always go back to.
    was: HashMap<usize, Value>,
    names: HashMap<usize, String>,
    /// Leaf → (Pokémon, field) where changing it changes the stats.
    feeds: HashMap<usize, (String, String)>,
    /// A recognised Pokémon, with the numbers it had when it was recognised.
    known: HashMap<String, (Species, [i64; 2])>,
}

impl Info {
    pub fn build(view: &Value, at: &Parts, editable: &HashMap<String, usize>) -> Info {
        let mut info = Info::default();
        let mut limit = |p: String, lo: i64, hi: i64| {
            if let (Some(&leaf), Some(v)) = (editable.get(&p), view.pointer(&p)) {
                info.limits.insert(leaf, (lo, hi));
                info.was.insert(leaf, v.clone());
            }
        };
        let int = |p: &str| view.pointer(p).and_then(Value::as_i64).unwrap_or(0);
        // Some games raise these two limits, which shows once the save is past the usual one.
        let money = format!("{}/@money", at.trainer);
        let most = MAX_MONEY.max(int(&money));
        limit(money, 0, most);
        if let Some(g) = &at.global {
            limit(format!("{g}/@coins"), 0, MAX_COINS);
        }
        let mut counts = vec![];
        for (p, pocket) in view.pointer(&format!("{}/@pockets", at.bag)).and_then(Value::as_array).into_iter().flatten().enumerate() {
            for i in 0..pocket.as_array().map_or(0, Vec::len) {
                counts.push(format!("{}/@pockets/{p}/{i}/1", at.bag));
            }
        }
        let most = if counts.iter().any(|p| int(p) > 99) { 999 } else { 99 };
        for p in counts {
            limit(p, 1, most);
        }
        let all = mons(view, at);
        for m in &all {
            limit(format!("{m}/@exp"), 0, MAX_EXP);
            limit(format!("{m}/@happiness"), 0, 255);
            limit(format!("{m}/@natureflag"), 0, 24);
            for i in 0..6 {
                limit(format!("{m}/@iv/{i}"), 0, 31);
                limit(format!("{m}/@ev/{i}"), 0, 252);
            }
            for i in 0..4 {
                limit(format!("{m}/@moves/{i}/@ppup"), 0, 3);
                // 40 PP is the most a move has, and three PP Ups add three fifths.
                limit(format!("{m}/@moves/{i}/@pp"), 0, 64);
            }
        }
        for m in all {
            if let Some(&leaf) = editable.get(&format!("{m}/@name")) {
                info.names.insert(leaf, view.pointer(&format!("{m}/@name")).and_then(Value::as_str).unwrap_or_default().to_string());
            }
            let Some((s, numbers)) = view.pointer(&m).and_then(|v| Some((species(v)?, which(v)))) else { continue };
            let fields = (0..6).flat_map(|i| [format!("@iv/{i}"), format!("@ev/{i}")]).chain(["@exp".to_string(), "@natureflag".to_string()]);
            for f in fields {
                if let Some(&leaf) = editable.get(&format!("{m}/{f}")) {
                    info.feeds.insert(leaf, (m.clone(), f));
                }
            }
            info.known.insert(m, (s, numbers));
        }
        info
    }

    /// What the Pokémon at `mon` was recognised as, unless its number has been changed since.
    pub fn species(&self, mon: &str, now: &Value) -> Option<Species> {
        let (s, numbers) = self.known.get(mon)?;
        (which(now) == *numbers).then_some(*s)
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if self.was.get(&leaf) == Some(v) {
            return Ok(());
        }
        if let Some(&(lo, hi)) = self.limits.get(&leaf) {
            crate::tree::int_in(v, lo as i128, hi as i128, "This number")?;
        }
        if let Some(was) = self.names.get(&leaf) {
            let s = v.as_str().ok_or("must be text")?;
            if s != was && (s.is_empty() || s.chars().count() > super::essentials::MAX_NICKNAME.1 || s.chars().any(char::is_control)) {
                return Err("A nickname has 1 to 10 letters".into());
            }
        }
        Ok(())
    }

    /// New stats after a change to the Exp. Points, IVs, EVs or nature. HP lost stays lost.
    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let Some((mon, _)) = self.feeds.get(&leaf) else { return vec![] };
        let Some(m) = view.pointer(mon) else { return vec![] };
        let Some(s) = self.species(mon, m) else { return vec![] };
        let Some(new) = s.stats(m) else { return vec![] };
        let int = |f: &str| m.get(f).and_then(Value::as_i64).unwrap_or(0);
        let lost = (int("@totalhp") - int("@hp")).max(0);
        let hp = if int("@hp") <= 0 { 0 } else { (new[0] as i64 - lost).max(1) };
        let mut out: Vec<(String, Value)> = STATS.iter().zip(new).map(|(f, v)| (format!("{mon}/{f}"), Value::from(v))).collect();
        out.push((format!("{mon}/@hp"), Value::from(hp)));
        out
    }
}
