//! For the tests that change values in a save: which there are, a likely new value, and whether two
//! saves hold the same.

use crate::formats::Content;
use serde_json::Value;

/// The kind name and tree the screens are detected from.
pub fn kind_root(c: &Content) -> Option<(&str, &Value)> {
    match c {
        Content::Tree(t) => Some((t.kind_name.as_str(), &t.view)),
        Content::Json { value, .. } => Some(("JSON", value)),
        _ => None,
    }
}

pub fn root(c: &Content) -> Option<&Value> {
    kind_root(c).map(|(_, v)| v)
}

/// The editable values, spread over the document, at most `n`.
pub fn fields(c: &Content, n: usize) -> Vec<String> {
    let mut out: Vec<String> = match c {
        Content::Tree(t) => t.editable.keys().filter(|p| t.view.pointer(p).is_some_and(|v| !v.is_object() && !v.is_array())).cloned().collect(),
        Content::Json { value, .. } => {
            let mut out = Vec::new();
            fn walk(v: &Value, p: String, out: &mut Vec<String>) {
                match v {
                    Value::Object(m) => m.iter().for_each(|(k, c)| walk(c, format!("{p}/{}", k.replace('~', "~0").replace('/', "~1")), out)),
                    Value::Array(a) => a.iter().enumerate().for_each(|(i, c)| walk(c, format!("{p}/{i}"), out)),
                    Value::Null => {}
                    _ => out.push(p),
                }
            }
            walk(value, String::new(), &mut out);
            out
        }
        _ => vec![],
    };
    out.sort();
    let step = (out.len() / n.max(1)).max(1);
    out.into_iter().step_by(step).take(n).collect()
}

pub fn get<'a>(c: &'a Content, p: &str) -> Option<&'a Value> {
    root(c).and_then(|r| r.pointer(p))
}

/// A plausible other value (as the edit spread in `bughunt` makes), for the minimal-diff check.
pub fn plausible(c: &Content, p: &str) -> Option<Value> {
    let cur = get(c, p)?;
    if let Content::Tree(t) = c {
        if let Some(list) = t.choices(p) {
            return list.iter().find(|x| Some(x.as_str()) != cur.as_str()).map(|x| Value::from(x.clone()));
        }
    }
    Some(match cur {
        Value::Bool(b) => Value::Bool(!b),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(0), _) => Value::from(1),
            (Some(i), _) => Value::from(i - 1),
            (_, Some(f)) => crate::tree::num(f / 2.0),
            _ => return None,
        },
        Value::String(s) if s.is_empty() => Value::from("A"),
        Value::String(s) => {
            let mut c: Vec<char> = s.chars().collect();
            let last = c.len() - 1;
            c[last] = if c[last] == 'A' { 'B' } else { 'A' };
            Value::from(c.into_iter().collect::<String>())
        }
        _ => return None,
    })
}

/// Do two values say the same thing? Floats stored as 32-bit numbers may round.
pub fn same_value(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        // Text formats may read a long number back as its text.
        (Value::Number(_), Value::String(t)) | (Value::String(t), Value::Number(_)) => {
            let n = if let Value::Number(n) = a { n } else if let Value::Number(n) = b { n } else { unreachable!() };
            t.trim().parse::<f64>().ok().zip(n.as_f64()).is_some_and(|(x, y)| x == y || (x - y).abs() <= x.abs().max(y.abs()) * 1e-6)
        }
        (Value::Number(x), Value::Number(y)) if x.as_i64().is_none() || y.as_i64().is_none() => {
            let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
            x == y || ((x - y).abs() <= x.abs().max(y.abs()) * 1e-6)
        }
        _ => false,
    }
}

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

pub fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// Where two views first differ, with both values.
pub fn first_difference(a: Option<&Value>, b: Option<&Value>, at: String) -> Option<String> {
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))).find_map(|k| first_difference(x.get(k), y.get(k), format!("{at}/{k}")))
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) => (0..x.len().max(y.len())).find_map(|i| first_difference(x.get(i), y.get(i), format!("{at}/{i}"))),
        (x, y) if x == y => None,
        (x, y) => Some(format!("{at}: {} -> {}", x.map_or("nothing".into(), Value::to_string), y.map_or("nothing".into(), Value::to_string))),
    }
}
