//! Disciples: Liberation `.d4s` files: twenty bytes (two versions and the time) and then Odin
//! Serializer data. A unit's level is always one more than its thousands of experience.

use super::odin;
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use std::sync::Arc;

pub const KIND: &str = "Disciples: Liberation save";
const HEAD: usize = 20;
const TOP_LEVEL: i64 = 80;
const STEP: f64 = 1000.0;

#[derive(Debug)]
struct Levels;

fn level(exp: f64) -> i64 {
    ((exp / STEP).floor() as i64 + 1).min(TOP_LEVEL)
}

impl Rules for Levels {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let Some((base, key)) = ptr.rsplit_once('/').filter(|(b, _)| b.ends_with("/Stats")) else { return vec![] };
        let (exp_at, level_at) = (format!("{base}/Experience"), format!("{base}/Level"));
        let exp = view.pointer(&exp_at).and_then(Value::as_f64);
        let shown = view.pointer(&level_at).and_then(Value::as_i64);
        match (key, exp, shown) {
            ("Experience", Some(e), Some(l)) if level(e) != l => vec![(level_at, level(e).into())],
            ("Level", Some(e), Some(l)) if level(e) != l => vec![(exp_at, ((l - 1) as f64 * STEP).into())],
            _ => vec![],
        }
    }

    fn check(&self, ptr: &str, v: &Value, _view: &Value) -> Result<(), String> {
        if !ptr.ends_with("/Stats/Experience") {
            return Ok(());
        }
        // Past the top level it may still grow.
        match v.as_f64() {
            Some(n) if n >= 0.0 => Ok(()),
            _ => Err("this must be 0 or more".into()),
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&[1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]) && d.get(HEAD..).is_some_and(odin::looks)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let mut doc = odin::parse_after(d, HEAD).ok()?;
    if doc.kind_name != KIND {
        return Some(doc);
    }
    let levels: Vec<String> = doc.editable.iter().map(|(p, _)| p).filter(|p| p.starts_with("/Player/Unit") && p.ends_with("/Stats/Level")).collect();
    doc.limit(&levels, 1, TOP_LEVEL);
    doc.limit(&["/Player/UnspentSkillPoints".into()], 0, TOP_LEVEL);
    doc.limit(&["/Player/Resources/items/2".into()], 0, i32::MAX as i64);
    doc.rule(Arc::new(Levels));
    Some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::odin::tests::{named_float, named_int, root};

    fn named_node(out: &mut Vec<u8>, name: &str) {
        out.push(3);
        out.push(0);
        out.extend((name.len() as i32).to_le_bytes());
        out.extend(name.bytes());
        out.push(0x2E);
    }

    fn file(level: i32, exp: f32) -> Vec<u8> {
        let mut o = vec![1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 9, 9, 9, 9, 9, 9, 9, 9];
        root(&mut o, "DataCentral, Assembly-CSharp", 0);
        named_node(&mut o, "Player");
        named_int(&mut o, "UnspentSkillPoints", 2);
        named_node(&mut o, "Units");
        named_node(&mut o, "0");
        named_node(&mut o, "Stats");
        named_int(&mut o, "Level", level);
        named_float(&mut o, "Experience", exp);
        o.extend([5; 5]);
        o
    }

    #[test]
    fn level_and_experience_stay_together() {
        let d = file(3, 2500.0);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!((t.kind_name.as_str(), t.to_bytes().unwrap()), (KIND, d));
        t.set("/Player/Units/0/Stats/Level", 10.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), file(10, 9000.0));
        t.set("/Player/Units/0/Stats/Experience", 41_423.0.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), file(42, 41_423.0));
        assert!(t.set("/Player/Units/0/Stats/Level", 81.into()).is_err());
        assert!(t.set("/Player/Units/0/Stats/Experience", (-1.0).into()).is_err());
        t.set("/Player/Units/0/Stats/Experience", 90_000.0.into()).unwrap();
        assert_eq!(t.to_bytes().unwrap(), file(80, 90_000.0));
        assert!(t.set("/Player/UnspentSkillPoints", 81.into()).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("file", &file(10, 9000.0), 30);
    }
}
