//! YAML saves (trusted by extension only — almost any text is valid YAML).
//! Saving rebuilds the document, so comments and custom formatting are not kept.

use crate::tree::{Backend, TreeDoc};
use serde_json::Value;
use serde::de::{Deserialize, Deserializer, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor};
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct YamlBackend {
    raw: Vec<u8>,
}

/// A JSON value as a YAML value. (Serialising the JSON value directly would write numbers kept
/// at full precision as a `$serde_json::private::Number` mapping.)
pub fn to_yaml(v: &Value) -> serde_yaml::Value {
    use serde_yaml::Value as Y;
    match v {
        Value::Null => Y::Null,
        Value::Bool(b) => Y::Bool(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Y::Number(i.into())
            } else if let Some(u) = n.as_u64() {
                Y::Number(u.into())
            } else {
                Y::Number(serde_yaml::Number::from(n.as_f64().unwrap_or(0.0)))
            }
        }
        Value::String(s) => Y::String(s.clone()),
        Value::Array(a) => Y::Sequence(a.iter().map(to_yaml).collect()),
        Value::Object(m) => Y::Mapping(m.iter().map(|(k, x)| (Y::String(k.clone()), to_yaml(x))).collect()),
    }
}

/// A document as the file has it, where a key that is there twice counts as the last one (the
/// library's own reading refuses it).
struct AsWritten(serde_yaml::Value);

impl<'de> Deserialize<'de> for AsWritten {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(AsWrittenVisitor).map(AsWritten)
    }
}

struct AsWrittenVisitor;

impl<'de> Visitor<'de> for AsWrittenVisitor {
    type Value = serde_yaml::Value;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a YAML value")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_i128<E>(self, v: i128) -> Result<Self::Value, E> {
        Ok((v as f64).into())
    }
    fn visit_u128<E>(self, v: u128) -> Result<Self::Value, E> {
        Ok((v as f64).into())
    }
    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(serde_yaml::Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
        let mut out = vec![];
        while let Some(AsWritten(v)) = a.next_element()? {
            out.push(v);
        }
        Ok(serde_yaml::Value::Sequence(out))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
        let mut out = serde_yaml::Mapping::new();
        while let Some((AsWritten(k), AsWritten(v))) = a.next_entry()? {
            out.insert(k, v);
        }
        Ok(serde_yaml::Value::Mapping(out))
    }
    /// A value with a tag of its own (`!name value`) reads as the value.
    fn visit_enum<A: EnumAccess<'de>>(self, a: A) -> Result<Self::Value, A::Error> {
        let (_, v): (AsWritten, _) = a.variant()?;
        v.newtype_variant::<AsWritten>().map(|v| v.0)
    }
}

/// The text a key reads as.
fn key_text(k: &serde_yaml::Value) -> Option<String> {
    use serde_yaml::Value as Y;
    match k {
        Y::String(s) => Some(s.clone()),
        Y::Number(n) => Some(n.to_string()),
        Y::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Keys are always text in the shown tree: the ones that were numbers or on/off in the file
/// become that again.
fn keys_as_in(v: &mut serde_yaml::Value, file: &serde_yaml::Value) {
    use serde_yaml::Value as Y;
    match (v, file) {
        // The shown tree has no way to hold an infinite number.
        (v @ Y::Null, Y::Number(n)) if !n.is_finite() => *v = file.clone(),
        (Y::Sequence(a), Y::Sequence(old)) => a.iter_mut().zip(old).for_each(|(x, o)| keys_as_in(x, o)),
        (Y::Mapping(m), Y::Mapping(old)) => {
            // Both keep the file's order, so a key such as `True` or `0x10` is found by its place.
            let in_order = m.len() == old.len()
                && m.keys().zip(old.keys()).all(|(k, was)| !was.is_string() || k == was);
            let named: HashMap<String, (&Y, &Y)> = old.iter().filter_map(|(k, x)| Some((key_text(k)?, (k, x)))).collect();
            let placed: Vec<(&Y, &Y)> = if in_order { old.iter().collect() } else { Vec::new() };
            *m = std::mem::take(m)
                .into_iter()
                .enumerate()
                .map(|(i, (k, mut x))| match placed.get(i).or_else(|| named.get(k.as_str()?)) {
                    Some((key, was)) => {
                        keys_as_in(&mut x, was);
                        ((*key).clone(), x)
                    }
                    None => (k, x),
                })
                .collect();
        }
        _ => {}
    }
}

impl Backend for YamlBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.raw.clone());
        }
        let old = String::from_utf8_lossy(&self.raw);
        let mut new = to_yaml(view);
        keys_as_in(&mut new, &serde_yaml::from_str::<AsWritten>(&old).map_err(|e| e.to_string())?.0);
        let text = serde_yaml::to_string(&new).map_err(|e| e.to_string())?;
        Ok(if old.contains("\r\n") { text.replace('\n', "\r\n") } else { text }.into_bytes())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub(super) fn register(v: &Value, ptr: &str, editable: &mut HashMap<String, usize>) {
    match v {
        Value::Object(m) => {
            for (k, c) in m {
                register(c, &crate::tree::child(ptr, k), editable);
            }
        }
        Value::Array(a) => {
            for (i, c) in a.iter().enumerate() {
                register(c, &format!("{ptr}/{i}"), editable);
            }
        }
        Value::Null => {}
        _ => {
            let n = editable.len();
            editable.insert(ptr.to_string(), n);
        }
    }
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    let view: Value = serde_yaml::from_str(text).map_err(|e| e.to_string())?;
    if !(view.is_object() || view.is_array()) {
        return Err(problem!(OtherFile, "not a YAML document").into());
    }
    let mut editable = HashMap::new();
    register(&view, "", &mut editable);
    let backend = YamlBackend { raw: text.as_bytes().to_vec() };
    Ok(TreeDoc::new(view, editable, "YAML", Box::new(backend))
        .with_note(crate::i18n::tx("YAML: saving rewrites the file, so comments and custom formatting are not kept.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_keys_and_line_ends_stay_as_they_were() {
        let edited = |text: &str| {
            let mut t = parse(text).unwrap();
            t.set("/money", 20.into()).unwrap();
            String::from_utf8(t.to_bytes().unwrap()).unwrap()
        };
        let plain = "items:\r\n  1:\r\n    name: Rod\r\n  007:\r\n    name: Reel\r\nmoney: 10\r\n";
        let out = edited(plain);
        assert!(out.contains("  1:\r\n") && out.ends_with("money: 20\r\n"), "{out}");
        let mixed = "items:\n  '1':\n    name: Rod\nboats:\n- 2: a\n  true: b\nmoney: 10\n";
        assert_eq!(edited(mixed), mixed.replace("10", "20"));
        assert!(edited("m: {'1': x}\nmoney: 10\n").contains("'1': x"));
        assert!(edited("True: a\nmoney: 10\n").starts_with("true: a"));
        assert_eq!(edited("m:\n  1: x\na: 1\na: 2\nmoney: 10\n"), "m:\n  1: x\na: 2\nmoney: 20\n");
        assert_eq!(edited("best: .inf\nmoney: 10\n"), "best: .inf\nmoney: 20\n");
    }
}
