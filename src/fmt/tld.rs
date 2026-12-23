//! The Long Dark saves (slot files without an extension, e.g. `sandbox1`).
//!
//! The file is a LibLZF stream of a JSON object `{"m_Timestamp": …, "m_Dict": {"boot": …,
//! "global": …, …}}`. Each `boot`/`global` entry is another LZF stream of JSON, as base64 or, in
//! older versions of the game, as a list of byte values, and
//! inside those many values (`m_Condition_Serialized`, …) are again JSON in a string. All of
//! it is opened as one tree here, and every level is packed again on save. The layering is as
//! The Long Dark Save Editor (MIT, FINDarkside) reads it.

use super::wasteland3::{lzf_compress, lzf_inflate};
use base64::Engine;
use serde_json::Value;

const LIMIT: usize = 512 << 20;

/// How a value opened as part of the tree is written in the save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum As {
    /// JSON in a string.
    Text,
    /// LZF, then base64.
    Base64,
    /// LZF, then a list of byte values.
    Bytes,
}

/// What to turn back again, deepest first: where it is, and how it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrapped(pub Vec<(String, As)>);

pub(crate) fn esc(k: &str) -> String {
    k.replace('~', "~0").replace('/', "~1")
}

pub(crate) fn as_json(s: &str) -> Option<Value> {
    let t = s.trim_start();
    if !(t.starts_with('{') || t.starts_with('[')) {
        return None;
    }
    // Some values are the bare words Infinity and NaN, which come as marker texts.
    let read = serde_json::from_str::<Value>(s).ok().or_else(|| serde_json::from_slice(&super::nonfinite::open(s.as_bytes())?).ok());
    read.filter(|v| v.is_object() || v.is_array())
}

pub(crate) fn expand(v: &mut Value, ptr: &str, out: &mut Vec<(String, As)>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                let p = format!("{ptr}/{}", esc(k));
                if let Value::String(s) = x {
                    if let Some(mut inner) = as_json(s) {
                        expand(&mut inner, &p, out);
                        out.push((p, As::Text));
                        *x = inner;
                    }
                } else {
                    expand(x, &p, out);
                }
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter_mut().enumerate() {
                let p = format!("{ptr}/{i}");
                if let Value::String(s) = x {
                    if let Some(mut inner) = as_json(s) {
                        expand(&mut inner, &p, out);
                        out.push((p, As::Text));
                        *x = inner;
                    }
                } else {
                    expand(x, &p, out);
                }
            }
        }
        _ => {}
    }
}

fn unpack_entry(entry: &Value) -> Option<(Value, As)> {
    let (raw, how) = match entry {
        Value::String(s) if s.len() >= 24 => (base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()?, As::Base64),
        Value::Array(a) => (a.iter().map(|b| b.as_u64()?.try_into().ok()).collect::<Option<Vec<u8>>>()?, As::Bytes),
        _ => return None,
    };
    let text = String::from_utf8(lzf_inflate(&raw, LIMIT).ok()?).ok()?;
    Some((as_json(&text)?, how))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 16 && d[0] < 32
}

/// Unpacks a slot file into one JSON text.
pub fn open(d: &[u8]) -> Option<(Wrapped, Vec<u8>)> {
    if !looks(d) {
        return None;
    }
    // The text must be a JSON object: anything but white space before a `{` rules it out before
    // the whole file is unpacked. A match before that only repeats white space.
    let mut at = 0;
    while at < d.len() {
        let ctrl = usize::from(d[at]);
        if ctrl >= 32 {
            at += if ctrl >> 5 == 7 { 3 } else { 2 };
            continue;
        }
        let run = &d[at + 1..(at + ctrl + 2).min(d.len())];
        match run.iter().find(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r')) {
            Some(b'{') => break,
            Some(_) => return None,
            None => at += ctrl + 2,
        }
    }
    let text = String::from_utf8(lzf_inflate(d, LIMIT).ok()?).ok()?;
    if !text.contains("\"m_Dict\"") {
        return None;
    }
    let mut root: Value = serde_json::from_str(&text).ok()?;
    let mut out = vec![];
    let keys: Vec<String> = root.get("m_Dict")?.as_object()?.keys().cloned().collect();
    for k in keys {
        let p = format!("/m_Dict/{}", esc(&k));
        let Some((mut inner, how)) = root.pointer(&p).and_then(unpack_entry) else { continue };
        expand(&mut inner, &p, &mut out);
        out.push((p.clone(), how));
        *root.pointer_mut(&p)? = inner;
    }
    if !out.iter().any(|(_, how)| *how != As::Text) {
        return None;
    }
    Some((Wrapped(out), serde_json::to_vec_pretty(&root).ok()?))
}

/// Turns the opened strings back into strings (and LZF + base64 where marked), deepest first.
pub(crate) fn restring(root: &mut Value, list: &[(String, As)]) -> Result<(), String> {
    let mut order: Vec<&(String, As)> = list.iter().collect();
    // Deepest first, so inner strings are made before the entries that hold them.
    order.sort_by_key(|(p, _)| std::cmp::Reverse(p.matches('/').count()));
    for (p, how) in order {
        let Some(slot) = root.pointer_mut(p) else { continue };
        let text = String::from_utf8(super::nonfinite::pack(&serde_json::to_vec(slot).map_err(|e| e.to_string())?)?).map_err(|e| e.to_string())?;
        *slot = match how {
            As::Text => Value::String(text),
            As::Base64 => Value::String(base64::engine::general_purpose::STANDARD.encode(lzf_compress(text.as_bytes()))),
            As::Bytes => lzf_compress(text.as_bytes()).into(),
        };
    }
    Ok(())
}

/// Packs every level again.
pub fn pack(w: &Wrapped, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut root: Value = serde_json::from_slice(data).map_err(|e| format!("The save is no longer valid JSON: {e}"))?;
    restring(&mut root, &w.0)?;
    let text = serde_json::to_string(&root).map_err(|e| e.to_string())?;
    Ok(lzf_compress(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_levels_round_trip() {
        let cond = r#"{"m_CurrentHPProxy":87.5,"m_NeverDieProxy":false}"#;
        let global = serde_json::json!({"m_Version": 5, "m_Condition_Serialized": cond, "m_Inventory_Serialized": "not json"}).to_string();
        let boot = serde_json::json!({"m_SceneName": "RuralRegion"}).to_string();
        let enc = |s: &str| base64::engine::general_purpose::STANDARD.encode(lzf_compress(s.as_bytes()));
        let slot = serde_json::json!({"m_Timestamp": "2024-01-01 00:00:00", "m_Dict": {"boot": enc(&boot), "global": enc(&global)}}).to_string();
        let file = lzf_compress(slot.as_bytes());
        let (w, json) = open(&file).expect("opens");
        let v: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v.pointer("/m_Dict/global/m_Condition_Serialized/m_CurrentHPProxy").unwrap(), 87.5);
        assert_eq!(v.pointer("/m_Dict/boot/m_SceneName").unwrap(), "RuralRegion");
        let mut v2 = v.clone();
        *v2.pointer_mut("/m_Dict/global/m_Condition_Serialized/m_CurrentHPProxy").unwrap() = Value::from(100);
        let again = pack(&w, &serde_json::to_vec(&v2).unwrap()).unwrap();
        let (_, back) = open(&again).expect("reopens");
        let b: Value = serde_json::from_slice(&back).unwrap();
        assert_eq!(b.pointer("/m_Dict/global/m_Condition_Serialized/m_CurrentHPProxy").unwrap(), 100);
        assert_eq!(b.pointer("/m_Dict/global/m_Inventory_Serialized").unwrap(), "not json");
    }
    #[test]
    fn entries_written_as_byte_lists_stay_lists() {
        let global = serde_json::json!({"m_Version": 5, "m_Condition_Serialized": r#"{"m_CurrentHPProxy":87.5,"m_NumSecondsSinceLastVoiceOver":Infinity}"#}).to_string();
        let slot = serde_json::json!({"m_Timestamp": "", "m_Dict": {"global": lzf_compress(global.as_bytes())}}).to_string();
        let (w, json) = open(&lzf_compress(slot.as_bytes())).expect("opens");
        let v: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v.pointer("/m_Dict/global/m_Condition_Serialized/m_CurrentHPProxy").unwrap(), 87.5);
        let text = lzf_inflate(&pack(&w, &json).unwrap(), LIMIT).unwrap();
        assert_eq!(String::from_utf8(text).unwrap(), slot);
    }
}
