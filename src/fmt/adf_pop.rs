//! theHunter: Call of the Wild: the animals of a reserve (`animal_population_0` and on).
//!
//! The same kind of ADF file as the profile (see `adf`). Its instance holds one record per
//! species, each with its groups, each with its animals: gender (1 male, 2 female), weight,
//! trophy score, whether it is a Great One and the seed of its fur. After them comes a map of
//! 256 by 256 bytes with the hunting pressure of every spot.

use super::adf::{f32at, u32at, Adf, Type};
use super::cotw_species::{Range, Species, NAMES, SPECIES};
use crate::tree::{child, f32_value, Backend, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "theHunter: Call of the Wild animals";

/// The medals an animal can earn, from the lowest score up.
pub const MEDALS: [&str; 6] = ["None", "Bronze", "Silver", "Gold", "Diamond", "Great One"];

pub const PRESSURE: &str = "/Reserve/Spots under hunting pressure";

#[derive(Clone, Debug)]
enum Leaf {
    Number { at: usize, lo: f32, hi: f32 },
    /// Bit 0 of the byte at this place.
    GreatOne(usize),
    /// The start and length of the pressure map.
    Pressure(usize, usize),
}

#[derive(Clone, Debug)]
struct Animals {
    data: Arc<Vec<u8>>,
    leaves: Arc<Vec<Leaf>>,
}

impl Backend for Animals {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut out = self.data.to_vec();
        for (leaf, v) in changes {
            match &self.leaves[*leaf] {
                Leaf::Number { at, .. } => {
                    let n = v.as_f64().ok_or(problem!(Number))? as f32;
                    out[*at..at + 4].copy_from_slice(&n.to_le_bytes());
                }
                Leaf::GreatOne(at) => out[*at] = out[*at] & !1 | u8::from(v == &Value::Bool(true)),
                Leaf::Pressure(at, len) => out[*at..at + len].fill(0),
            }
        }
        Ok(out)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match (&self.leaves[leaf], v.as_f64()) {
            (Leaf::Number { .. }, Some(n)) => f32_value(n as f32),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match &self.leaves[leaf] {
            Leaf::Number { lo, hi, .. } => match v.as_f64() {
                Some(n) if (*lo..=*hi).contains(&(n as f32)) => Ok(()),
                _ => Err(format!("this must be a number from {lo} to {hi}")),
            },
            Leaf::GreatOne(_) if v.is_boolean() => Ok(()),
            Leaf::GreatOne(_) => Err(problem!(OnOff).into()),
            Leaf::Pressure(..) if v.as_u64() == Some(0) => Ok(()),
            Leaf::Pressure(..) => Err("It can only be cleared (0)".into()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn species(name: &str, hash: Option<u32>) -> Option<&'static Species> {
    SPECIES.iter().find(|s| hash.map_or(s.name == name, |h| s.hash == h))
}

/// The number in `MEDALS` of an animal's medal.
pub fn medal(s: &Species, score: f32, great_one: bool) -> usize {
    match score {
        _ if great_one => 5,
        x if x <= 1.0 && s.silver > 2.0 => 0,
        x if x >= s.diamond[2] => 4,
        x if x >= s.gold => 3,
        x if x >= s.silver => 2,
        _ => 1,
    }
}

/// The medals an animal of this sex can earn.
pub fn medals(s: &Species, male: bool) -> impl Iterator<Item = &'static str> + '_ {
    (1..=5).filter(move |&m| trophy(s, male, m, 0).is_some()).map(|m| MEDALS[m])
}

/// The highest medal an animal of this sex can earn.
pub fn best_medal(s: &Species, male: bool) -> usize {
    let r = if male { &s.male } else { &s.female };
    if r[3] <= 1.0 && s.silver > 2.0 {
        0
    } else if male && s.great_one.is_some() {
        5
    } else {
        medal(s, r[3], false)
    }
}

/// A weight and a trophy score that earn the medal. `n` spreads a herd over the range, so its
/// animals don't all come out the same.
pub fn trophy(s: &Species, male: bool, medal: usize, n: usize) -> Option<(f32, f32)> {
    if medal == 0 || medal > best_medal(s, male) {
        return None;
    }
    let part = (n as f32 * 0.618_034).fract();
    let all = if male { s.male } else { s.female };
    let between = |r: Range, p: f32| (r[0] + p * (r[1] - r[0]), r[2] + p * (r[3] - r[2]));
    if medal == 5 {
        return Some(between(s.great_one?, 0.3 + 0.4 * part));
    }
    let from = [0.0, all[2], s.silver, s.gold, s.diamond[2]][medal].max(all[2]);
    let to = [0.0, s.silver, s.gold, s.diamond[2], s.diamond[3]][medal].min(all[3]);
    // A rack that grew badly scores less than its weight promises, so the lowest part is left out.
    let score = from + (0.25 + 0.6 * part) * (to - from);
    let (weight, score) = between(all, (score - all[2]) / (all[3] - all[2]));
    // Some species start above the bronze scores.
    (self::medal(s, score, false) == medal).then_some((weight, score))
}

fn members(d: &[u8]) -> Option<(Adf<'_>, usize, usize)> {
    let f = Adf::read(d)?;
    let root = f.root_type();
    let (pops, pop_type) = f.member(root, "Populations")?;
    let (map, _) = f.member(root, "HuntingPressureMap")?;
    matches!(f.types.get(&pop_type), Some(Type::Array(_))).then_some(())?;
    Some((f, pops, map))
}

pub fn looks(d: &[u8]) -> bool {
    members(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    build(d).ok_or_else(|| problem!(OtherFile, "not a theHunter animal population").to_string())
}

fn build(d: &[u8]) -> Option<TreeDoc> {
    let (f, pops, map) = members(d)?;
    let root = f.root_type();
    let mut leaves: Vec<Leaf> = vec![];
    let mut editable: HashMap<String, usize> = HashMap::new();
    let mut add = |ptr: String, leaf: Leaf| {
        editable.insert(ptr, leaves.len());
        leaves.push(leaf);
    };
    let pop = f.element(f.member(root, "Populations")?.1)?;
    let (hash_at, _) = f.member(pop, "NameHashId")?;
    let (groups_at, groups_type) = f.member(pop, "Groups")?;
    let group = f.element(groups_type)?;
    let (animals_at, animals_type) = f.member(group, "Animals")?;
    let animal = f.element(animals_type)?;
    let at_of = |name: &str| f.member(animal, name).map(|m| m.0);
    let (gender, weight, score) = (at_of("Gender")?, at_of("Weight")?, at_of("Score")?);
    // Later versions keep it as the first of a set of flags.
    let great = at_of("IsGreatOne").or_else(|| at_of("FeatureModifiers"));

    let mut all = Map::new();
    let (mut total, mut groups) = (0usize, 0usize);
    for p in f.items(f.start + pops, pop)? {
        let hash = u32at(d, p + hash_at)?;
        let known = species("", Some(hash));
        let name = known.map(|s| s.name).or_else(|| NAMES.iter().find(|n| n.0 == hash).map(|n| n.1));
        let name = crate::tree::unique_key(&all, &name.map_or_else(|| format!("Species {hash:08X}"), str::to_string));
        let base = child("/Animals", &name);
        let mut list = vec![];
        for g in f.items(p + groups_at, group)? {
            groups += 1;
            if groups > 200_000 {
                return None;
            }
            for a in f.items(g + animals_at, animal)? {
                let ptr = format!("{base}/{}", list.len());
                let male = *d.get(a + gender)? == 1;
                let (w, s) = (f32at(d, a + weight)?, f32at(d, a + score)?);
                if !w.is_finite() || !s.is_finite() {
                    return None;
                }
                let mut one = json!({"Sex": if male { "Male" } else { "Female" }, "Weight": f32_value(w), "Trophy score": f32_value(s)});
                if let Some(at) = great {
                    one["Great One"] = Value::Bool(d.get(a + at)? & 1 == 1);
                }
                if let Some(k) = known {
                    let r = if male { k.male } else { k.female };
                    let top = k.great_one.filter(|_| male && great.is_some());
                    if r[3] > 0.0 {
                        let (whi, shi) = top.map_or((r[1], r[3]), |g| (g[1], g[3].max(r[3])));
                        add(format!("{ptr}/Weight"), Leaf::Number { at: a + weight, lo: r[0], hi: whi });
                        add(format!("{ptr}/Trophy score"), Leaf::Number { at: a + score, lo: r[2], hi: shi });
                        if let (Some(_), Some(at)) = (top, great) {
                            add(format!("{ptr}/Great One"), Leaf::GreatOne(a + at));
                        }
                    }
                }
                list.push(one);
                total += 1;
                if total > 200_000 {
                    return None;
                }
            }
        }
        all.insert(name, Value::Array(list));
    }
    let (at, len) = f.span(f.start + map, 1)?;
    let spots = d[at..at + len].iter().filter(|b| **b != 0).count();
    add(PRESSURE.to_string(), Leaf::Pressure(at, len));
    let view = json!({"Reserve": {"Animals": total, "Species": all.len(), "Spots under hunting pressure": spots}, "Animals": all});
    let backend = Animals { data: Arc::new(d.to_vec()), leaves: Arc::new(leaves) };
    Some(TreeDoc::new(view, editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first. The number in the file's name is the reserve, starting with 0 for Hirschfelden.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::adf::tests::{file, Field};

    /// One species (red deer) in two groups, three animals, and a pressure map.
    fn population(flags: bool) -> Vec<u8> {
        const U8: u32 = 0x0CA2_821D;
        const U32: u32 = 0x075E_4E4F;
        const F32: u32 = 0x7515_A207;
        let field = |name, ty, at| Field { name, ty, at };
        let great = if flags { "FeatureModifiers" } else { "IsGreatOne" };
        let types = [
            (1, 0x10, 40, 0, vec![field("Populations", 0x20, 8), field("HuntingPressureMap", 0x21, 24)]),
            (3, 0x20, 8, 0x11, vec![]),
            (3, 0x21, 8, U8, vec![]),
            (1, 0x11, 24, 0, vec![field("NameHashId", U32, 0), field("Groups", 0x22, 8)]),
            (3, 0x22, 8, 0x12, vec![]),
            (1, 0x12, 16, 0, vec![field("Animals", 0x23, 0)]),
            (3, 0x23, 8, 0x13, vec![]),
            (1, 0x13, 16, 0, vec![field("Gender", U8, 0), field("Weight", F32, 4), field("Score", F32, 8), field(great, U8, 12)]),
        ];
        let slot = |at: u32, n: u32| [at, 16, n, 0].map(u32::to_le_bytes).concat();
        let animal = |g: u8, w: f32, s: f32| [vec![g, 0, 0, 0], w.to_le_bytes().to_vec(), s.to_le_bytes().to_vec(), vec![0u8, 1, 0, 0]].concat();
        let mut data = vec![1u8, 0, 0, 0, 0, 0, 0, 0];
        data.extend(slot(40, 1));
        data.extend(slot(144, 16));
        data.extend([0xD8B6_A893u32.to_le_bytes(), [0; 4]].concat());
        data.extend(slot(64, 2));
        data.extend(slot(96, 2));
        data.extend(slot(128, 1));
        data.extend([animal(1, 200.0, 160.0), animal(2, 140.0, 0.0), animal(1, 239.0, 270.0)].concat());
        data.extend([0u8, 0, 30, 30, 0, 95, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5]);
        file(&types, &data)
    }

    #[test]
    fn animals_and_pressure_edit_in_place() {
        for flags in [false, true] {
            let d = population(flags);
            assert!(looks(&d));
            assert!(!crate::fmt::adf::looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.view["Reserve"], json!({"Animals": 3, "Species": 1, "Spots under hunting pressure": 4}));
            assert_eq!(doc.view["Animals"]["Red Deer"][0], json!({"Sex": "Male", "Weight": 200.0, "Trophy score": 160.0, "Great One": false}));
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Animals/Red Deer/0/Great One", true.into()).unwrap();
            doc.set("/Animals/Red Deer/0/Weight", 250.into()).unwrap();
            assert!(doc.set("/Animals/Red Deer/0/Weight", 300.into()).is_err());
            // A hind has no trophy, so nothing about it is edited.
            assert!(doc.editable.get("/Animals/Red Deer/1/Trophy score").is_none());
            assert!(doc.set(PRESSURE, 9.into()).is_err());
            doc.set(PRESSURE, 0.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4 + 1 + 1);
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn every_medal_asked_for_is_the_one_earned() {
        for s in SPECIES {
            for male in [true, false] {
                let r = if male { s.male } else { s.female };
                for m in 1..=best_medal(s, male) {
                    for n in 0..50 {
                        let Some((w, x)) = trophy(s, male, m, n) else {
                            assert!(m < 3 && s.silver <= r[2] + 1.0 || m == 1, "{} {m}", s.name);
                            continue;
                        };
                        assert_eq!(medal(s, x, m == 5), m, "{} {x}", s.name);
                        let r = if m == 5 { s.great_one.unwrap() } else { r };
                        assert!((r[0]..=r[1]).contains(&w) && (r[2]..=r[3]).contains(&x), "{} {w} {x}", s.name);
                    }
                }
            }
        }
    }

    #[test]
    fn a_broken_file_is_refused() {
        let d = population(false);
        for cut in 0..d.len() {
            let _ = parse(&d[..cut]);
        }
        for at in 0..d.len() {
            let mut d = d.clone();
            d[at] = 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("animal_population_0", &population(false), 30);
    }
}
