//! Phoenix Point saves (`.zsav`), once their gzip is off: one tree of named values, then the list of the names.
//! A name is a number into that list; an object or a list starts with its size. The world is a flat
//! list of numbered objects that refer to each other. Numbers keep their size, so nothing moves.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::u32_at;
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Phoenix Point save";
const MAGIC: [u8; 5] = [0x4F, 0x13, 0x15, 0xAB, 0x11];

/// The Phoenix Project among the factions and among the soldiers' sides.
const PHOENIX: &str = "4ffc3579-4ee1-ba14-88c5-27d14cff816c";
const PHOENIX_SIDE: &str = "8be7e8";
const FACTIONS: [(&str, &str); 3] = [
    ("744560d4-4747-a6a4-7848-833d06f64930", "Disciples of Anu"),
    ("975f0cbb-2dbc-b274-4b54-3d1479a989f4", "New Jericho"),
    ("e1964d03-aad7-2a74-2a99-9876110748a0", "Synedrion"),
];
/// The game's name of each resource, the one on screen, and the most in a public save.
const RESOURCES: [(&str, &str, i64); 4] = [("Supplies", "Food", 129_115), ("Materials", "Materials", 74_740), ("Tech", "Tech", 96_464), ("Mutagen", "Mutagens", 2_999_236)];
/// What a public save's trained soldiers reached: the points added to each attribute, the
/// experience of the last level and the skill points of one soldier and of the whole project.
const ATTRIBUTES: [(&str, i64); 3] = [("Strength gained", 16), ("Willpower gained", 14), ("Speed gained", 11)];
const MOST_XP: i64 = 2350;
const MOST_SKILL: i64 = 1009;
const MOST_SHARED: i64 = 1234;

#[derive(Clone, Copy)]
enum Val {
    Int(usize),
    Float(usize),
    Text(usize, usize),
    Object(usize, usize),
    List(usize, usize),
    Name(usize),
    Other,
}

/// The value at `at` and where the next one starts.
fn value(d: &[u8], at: usize) -> Option<(Val, usize)> {
    let from = at + 1;
    let sized = |n: usize| (from + n <= d.len()).then_some(from + n);
    let block = || from.checked_add(u32_at(d, from)?.max(4)).filter(|&e| e <= d.len());
    Some(match d.get(at)? {
        0x0E => (Val::Name(u32_at(d, from)?), from + 4),
        0x08 => (Val::Int(from), sized(4)?),
        0x0C => (Val::Float(from), sized(4)?),
        0x0F => {
            let end = block()?;
            // The length of the text again, seven bits a byte.
            let head = d[from + 4..end].iter().position(|b| b & 0x80 == 0).map_or(0, |i| i + 1);
            (Val::Text(from + 4 + head, end), end)
        }
        0x10 => (Val::List(from + 4, block()?), block()?),
        0x11 => (Val::Object(from + 4, block()?), block()?),
        0x01 => (Val::Other, from),
        0x02..=0x04 => (Val::Other, sized(1)?),
        0x05..=0x07 => (Val::Other, sized(2)?),
        0x09 => (Val::Other, sized(4)?),
        0x0A | 0x0B | 0x0D => (Val::Other, sized(8)?),
        _ => return None,
    })
}

struct Save<'a> {
    d: &'a [u8],
    names: Vec<&'a str>,
    objects: HashMap<i64, Val>,
}

impl<'a> Save<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        d.starts_with(&MAGIC).then_some(())?;
        let (root, next) = value(d, 4)?;
        let mut s = Self { d, names: vec![], objects: HashMap::new() };
        let (list, _) = value(d, next)?;
        s.names = s.list(list)?.into_iter().map(|v| s.text(v)).collect::<Option<_>>()?;
        let all = s.get(s.get(root, "Contents")?, "Objects")?;
        for o in s.list(all)? {
            s.objects.insert(s.int(s.get(o, "ObjectID")?)?.1, s.get(o, "ObjectValue")?);
        }
        Some(s)
    }

    /// A value of an object by its name, with a reference followed.
    fn get(&self, v: Val, name: &str) -> Option<Val> {
        let Val::Object(mut at, end) = v else { return None };
        while at < end {
            let (Val::Name(key), next) = value(self.d, at)? else { return None };
            let (v, next) = value(self.d, next)?;
            if self.names.get(key) == Some(&name) {
                return Some(self.follow(v));
            }
            at = next;
        }
        None
    }

    /// The object a reference stands for: `{ ObjectID: n }` with nothing else in it.
    fn follow(&self, v: Val) -> Val {
        let Val::Object(at, end) = v else { return v };
        let id = || {
            let (Val::Name(key), next) = value(self.d, at)? else { return None };
            let (v, next) = value(self.d, next)?;
            (next == end && self.names.get(key) == Some(&"ObjectID")).then_some(())?;
            self.objects.get(&self.int(v)?.1).copied()
        };
        id().unwrap_or(v)
    }

    fn path(&self, v: Val, path: &[&str]) -> Option<Val> {
        path.iter().try_fold(v, |v, name| self.get(v, name))
    }

    fn list(&self, v: Val) -> Option<Vec<Val>> {
        // The game's own lists are objects around one.
        let inner = if let Val::Object(..) = v { self.get(v, "CollectionValues")? } else { v };
        let Val::List(mut at, end) = inner else { return None };
        let mut out = vec![];
        while at < end {
            let (v, next) = value(self.d, at)?;
            out.push(self.follow(v));
            at = next;
        }
        Some(out)
    }

    fn text(&self, v: Val) -> Option<&'a str> {
        let Val::Text(from, to) = v else { return None };
        std::str::from_utf8(&self.d[from..to]).ok()
    }

    fn int(&self, v: Val) -> Option<(usize, i64)> {
        let Val::Int(at) = v else { return None };
        Some((at, i64::from(u32_at(self.d, at)? as u32 as i32)))
    }

    fn float(&self, v: Val) -> Option<(usize, f32)> {
        let Val::Float(at) = v else { return None };
        Some((at, f32::from_bits(u32_at(self.d, at)? as u32)))
    }

    fn guid(&self, v: Val) -> Option<&'a str> {
        self.text(self.get(v, "SerializationGuid")?)
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MAGIC)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let s = Save::new(d).ok_or("this save could not be read")?;
    let level = s.objects.values().copied().find_map(|v| s.get(v, "FactionsInstanceData").map(|_| v)).ok_or("this save holds no world map; pick one made on the Geoscape")?;
    let mut b = Builder::new(d);
    read(&s, level, &mut b).ok_or("this save could not be read")?;
    Ok(b.finish(KIND, Checksum::None))
}

fn read(s: &Save, level: Val, b: &mut Builder) -> Option<()> {
    for faction in s.list(s.get(level, "FactionsInstanceData")?)? {
        let id = s.guid(s.get(faction, "FactionDef")?)?;
        if let Some((_, name)) = FACTIONS.iter().find(|f| f.0 == id) {
            standing(s, faction, name, b);
        } else if id == PHOENIX {
            for held in s.list(s.path(faction, &["Wallet", "_resources"])?)? {
                let kind = s.text(s.path(held, &["Key", "EnumName"])?)?;
                let Some((_, name, most)) = RESOURCES.iter().find(|r| r.0 == kind) else { continue };
                let (at, _) = s.float(s.path(held, &["Value", "Value"])?)?;
                b.ranged(&["Resources", name], at, Kind::F32Int, 0, *most);
            }
            if let Some((at, _)) = s.path(faction, &["ExtendedInstanceData", "Skillpoints"]).and_then(|v| s.int(v)) {
                b.ranged(&["Resources", "Shared skill points"], at, Kind::I32, 0, MOST_SHARED);
            }
        }
    }
    let mut used = Map::new();
    for unit in s.list(s.get(level, "TacUnits")?)? {
        let ours = s.get(unit, "_factionDef").and_then(|f| s.guid(f)).is_some_and(|g| g.starts_with(PHOENIX_SIDE));
        // Vehicles have no progress of their own.
        let (true, Some(grown), Some(name)) = (ours, s.get(unit, "_progression"), s.path(unit, &["_identity", "Name"]).and_then(|v| s.text(v))) else { continue };
        let Some(points) = s.get(grown, "SkillPoints").and_then(|v| s.int(v)) else { continue };
        let name = unique_key(&used, name);
        used.insert(name.clone(), Value::Null);
        b.ranged(&["Soldiers", &name, "Skill points"], points.0, Kind::I32, 0, MOST_SKILL);
        if let Some((at, _)) = s.path(grown, &["LevelProgression", "Experience"]).and_then(|v| s.int(v)) {
            b.ranged(&["Soldiers", &name, "Experience"], at, Kind::I32, 0, MOST_XP);
        }
        let gained = s.get(grown, "_baseStats").and_then(|v| s.list(v)).unwrap_or_default();
        if gained.len() == ATTRIBUTES.len() {
            for (v, (label, most)) in gained.into_iter().zip(ATTRIBUTES) {
                if let Some((at, _)) = s.int(v) {
                    b.ranged(&["Soldiers", &name, label], at, Kind::I32, 0, most);
                }
            }
        }
        for (label, stat) in [("Health", s.get(unit, "_health")), ("Stamina", s.path(unit, &["_fatigue", "_stamina"]))] {
            let Some(stat) = stat else { continue };
            let part = |of: &str, name: &str| s.path(stat, &[of, name]).and_then(|v| s.float(v));
            let (Some((at, now)), Some((copy, same)), Some((_, most))) = (part("Value", "EndValue"), part("Value", "BaseValue"), part("Max", "EndValue")) else { continue };
            if now == same && (0.0..1e6).contains(&most) {
                b.ranged(&["Soldiers", &name, label], at, Kind::F32Int, 1, most as i64);
                b.mirror(&["Soldiers", &name, label], copy);
            }
        }
    }
    Some(())
}

/// What a faction thinks of the Phoenix Project, within the limits the save gives.
fn standing(s: &Save, faction: Val, name: &str, b: &mut Builder) -> Option<()> {
    for r in s.list(s.path(faction, &["Diplomacy", "_relations"])?)? {
        if s.guid(s.get(r, "Key")?) != Some(PHOENIX) {
            continue;
        }
        let part = |n: &str| s.path(r, &["Value", n]).and_then(|v| s.int(v));
        let ((at, now), (_, low), (_, high)) = (part("_diplomacy")?, part("MinValue")?, part("MaxValue")?);
        if (low..=high).contains(&now) {
            b.ranged(&["Standing", name], at, Kind::I32, low, high);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Made(Vec<String>);

    fn sized(tag: u8, body: Vec<u8>) -> Vec<u8> {
        [vec![tag], (body.len() as u32 + 4).to_le_bytes().to_vec(), body].concat()
    }

    fn text(t: &str) -> Vec<u8> {
        sized(0x0F, [&[t.len() as u8], t.as_bytes()].concat())
    }

    fn int(n: i32) -> Vec<u8> {
        [&[8][..], &n.to_le_bytes()].concat()
    }

    fn real(n: f32) -> Vec<u8> {
        [&[12][..], &n.to_le_bytes()].concat()
    }

    fn list(rows: Vec<Vec<u8>>) -> Vec<u8> {
        sized(0x10, rows.concat())
    }

    impl Made {
        fn object(&mut self, parts: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
            let mut out = vec![];
            for (name, v) in parts {
                let i = self.0.iter().position(|n| n == name).unwrap_or_else(|| {
                    self.0.push(name.into());
                    self.0.len() - 1
                });
                out.push(0x0E);
                out.extend((i as u32).to_le_bytes());
                out.extend(v);
            }
            sized(0x11, out)
        }

        fn link(&mut self, id: i32) -> Vec<u8> {
            self.object(vec![("ObjectID", int(id))])
        }

        fn wrap(&mut self, rows: Vec<Vec<u8>>) -> Vec<u8> {
            self.object(vec![("#Type", int(1)), ("CollectionValues", list(rows))])
        }

        fn guid(&mut self, id: &str) -> Vec<u8> {
            self.object(vec![("SerializationGuid", text(id))])
        }

        fn stat(&mut self, now: f32, most: f32) -> Vec<u8> {
            let max = self.object(vec![("EndValue", real(most))]);
            let v = self.object(vec![("EndValue", real(now)), ("BaseValue", real(now))]);
            self.object(vec![("Max", max), ("Value", v)])
        }
    }

    fn save() -> Vec<u8> {
        let mut m = Made::default();
        let kind = m.object(vec![("EnumName", text("Supplies"))]);
        let amount = m.object(vec![("Value", real(120.5))]);
        let held = m.object(vec![("Key", kind), ("Value", amount)]);
        let held = m.wrap(vec![held]);
        let wallet = m.object(vec![("_resources", held)]);
        let shared = m.object(vec![("Skillpoints", int(12))]);
        let ph = m.link(3);
        let phoenix = m.object(vec![("FactionDef", ph.clone()), ("Wallet", wallet), ("ExtendedInstanceData", shared)]);
        let relation = m.object(vec![("_diplomacy", int(-20)), ("MaxValue", int(49)), ("MinValue", int(-100))]);
        let row = m.object(vec![("Key", ph), ("Value", relation)]);
        let rows = m.wrap(vec![row]);
        let diplomacy = m.object(vec![("_relations", rows)]);
        let nj = m.guid(FACTIONS[1].0);
        let jericho = m.object(vec![("FactionDef", nj), ("Diplomacy", diplomacy)]);
        let factions = m.wrap(vec![phoenix, jericho]);
        let mut units = vec![];
        for side in ["8be7e8aa", "edc67800"] {
            let gained = m.wrap(vec![int(6), int(3), int(0)]);
            let progress = m.object(vec![("Experience", int(300))]);
            let grown = m.object(vec![("SkillPoints", int(20)), ("LevelProgression", progress), ("_baseStats", gained)]);
            let who = m.object(vec![("Name", text("Ann \"Ace\" Reed"))]);
            let side = m.guid(side);
            let (health, stamina) = (m.stat(150.0, 200.0), m.stat(12.0, 40.0));
            let tired = m.object(vec![("_stamina", stamina)]);
            units.push(m.object(vec![("_identity", who), ("_progression", grown), ("_health", health), ("_fatigue", tired), ("_factionDef", side)]));
        }
        let units = m.wrap(units);
        let level = m.object(vec![("FactionsInstanceData", factions), ("TacUnits", units)]);
        let def = m.guid(PHOENIX);
        let objects = [(2, level), (3, def)].map(|(id, v)| m.object(vec![("ObjectID", int(id)), ("TopLevel", vec![2, 1]), ("ObjectValue", v)]));
        let contents = m.object(vec![("Objects", list(objects.to_vec()))]);
        let root = m.object(vec![("Version", int(1)), ("Contents", contents)]);
        let names = list(m.0.iter().map(|n| text(n)).collect());
        [&MAGIC[..4], &root, &names].concat()
    }

    #[test]
    fn edits_the_project_and_its_soldiers() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Soldiers"].as_object().unwrap().len(), 1);
        assert_eq!(doc.view["Standing"], serde_json::json!({ "New Jericho": -20 }));
        assert!(doc.set("/Standing/New Jericho", 50.into()).is_err());
        assert!(doc.set("/Soldiers/Ann \"Ace\" Reed/Strength gained", 17.into()).is_err());
        for (path, n) in [("/Standing/New Jericho", 49), ("/Resources/Food", 5000), ("/Resources/Shared skill points", 200), ("/Soldiers/Ann \"Ace\" Reed/Stamina", 40), ("/Soldiers/Ann \"Ace\" Reed/Speed gained", 11)] {
            doc.set(path, n.into()).unwrap();
        }
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        // Both copies of the stamina changed, or it would no longer be shown.
        assert_eq!(again.view["Soldiers"]["Ann \"Ace\" Reed"]["Stamina"], 40);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let plain = save();
        for i in 0..plain.len() {
            let mut bad = plain.clone();
            bad[i] ^= 0xFF;
            for d in [&bad[..], &plain[..i]] {
                let _ = parse(d);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
