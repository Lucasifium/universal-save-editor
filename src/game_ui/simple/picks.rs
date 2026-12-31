//! Values a screen shows by name in a drop-down (`[[picks]]` in `data/games/*.toml`): the save
//! keeps an id, such as 17 or "Shiny Charm", and the player picks the thing itself.

use super::choices::same_kind;
use serde_json::Value;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// One `[[picks]]` group.
pub struct Picks {
    /// Pointers of the values; a `*` step stands for any key.
    pub at: Vec<String>,
    /// The value as the save writes it, for each name in `names`.
    pub ids: Vec<String>,
    pub names: Arc<Vec<String>>,
}

type Registry = HashMap<&'static str, &'static [Picks]>;

fn registry() -> &'static Mutex<Registry> {
    static ALL: OnceLock<Mutex<Registry>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}

/// Called as the definitions are read.
pub fn register(spec: &'static str, picks: Vec<Picks>) {
    if let (false, Ok(mut all)) = (picks.is_empty(), registry().lock()) {
        all.insert(spec, Box::leak(picks.into_boxed_slice()));
    }
}

pub fn of(spec: &str) -> &'static [Picks] {
    registry().lock().ok().and_then(|all| all.get(spec).copied()).unwrap_or(&[])
}

thread_local!(static NOW: Cell<&'static [Picks]> = const { Cell::new(&[]) });

/// Runs `f`, which draws the screen of `spec`, with its picks in place.
pub fn with<R>(spec: &str, f: impl FnOnce() -> R) -> R {
    let before = NOW.replace(of(spec));
    let r = f();
    NOW.set(before);
    r
}

/// Whether the screen being drawn has any ids with names.
pub fn any() -> bool {
    !NOW.get().is_empty()
}

/// The names the value at `p` can be set to on the screen being drawn, with the value it has now.
pub fn at(p: &str, v: &Value, root: &Value) -> Option<Named> {
    let picks = NOW.get().iter().find(|g| g.at.iter().any(|a| fits(a, p, root)))?;
    let raw = match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let shown = position(picks, &raw).map_or(raw, |i| picks.names[i].clone());
    Some(Named { picks, shown })
}

/// Numbers match by value: GameMaker writes 17 as "17.000000".
fn position(picks: &Picks, raw: &str) -> Option<usize> {
    picks.ids.iter().position(|id| id == raw).or_else(|| {
        let n: f64 = raw.parse().ok()?;
        picks.ids.iter().position(|id| id.parse() == Ok(n))
    })
}

/// A `=?name=value` step stands for the entry whose field `name` holds that text or number.
pub(crate) fn fits(at: &str, p: &str, root: &Value) -> bool {
    let mut a = at.split('/');
    let mut steps = p.split('/');
    let mut seen = 0;
    loop {
        match (a.next(), steps.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) => {
                seen += 1;
                let named = x.strip_prefix("=?").and_then(|x| x.split_once('='));
                if let Some((field, wanted)) = named.filter(|_| x != y) {
                    let field = field.replace("~1", "/").replace("~0", "~");
                    let prefix: Vec<&str> = p.split('/').take(seen).collect();
                    let held = root.pointer(&prefix.join("/")).and_then(|e| e.get(&field));
                    let same = match held {
                        Some(Value::String(s)) => s == wanted,
                        Some(Value::Number(n)) => n.to_string() == wanted,
                        _ => false,
                    };
                    if !same {
                        return false;
                    }
                } else if x != "*" && x != y {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

pub struct Named {
    picks: &'static Picks,
    /// The name of the value now; its id when it has none.
    pub shown: String,
}

impl Named {
    pub fn names(&self) -> &'static Arc<Vec<String>> {
        &self.picks.names
    }

    /// The value the save keeps for `name`, written the way `old` was.
    pub fn value(&self, name: &str, old: &Value) -> Option<Value> {
        let id = &self.picks.ids[self.picks.names.iter().position(|n| n == name)?];
        if let (Some(_), Ok(n)) = (old.as_str().filter(|s| s.contains('.') && s.parse::<f64>().is_ok()), id.parse::<f64>()) {
            return Some(Value::from(format!("{n:.6}")));
        }
        Some(same_kind(&Value::from(id.as_str()), old))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_step_naming_a_field_matches_that_entry() {
        let root = json!({"param": [{"@name": "speech", "#text": "EN"}, {"@name": "text", "#text": "EN"}]});
        assert!(fits("/param/=?@name=speech/#text", "/param/0/#text", &root));
        assert!(!fits("/param/=?@name=speech/#text", "/param/1/#text", &root));
    }

    #[test]
    fn names_for_numbers_and_texts() {
        register("picks test", vec![Picks { at: vec!["/items/*".into()], ids: vec!["3".into(), "Pie".into()], names: Arc::new(vec!["Pencil".into(), "Snail Pie".into()]) }]);
        with("picks test", || {
            let n = at("/items/0", &json!(3), &Value::Null).unwrap();
            assert_eq!((n.shown.as_str(), n.value("Pencil", &json!(8))), ("Pencil", Some(json!(3))));
            assert_eq!(n.value("Pencil", &json!("8.000000")), Some(json!("3.000000")));
            assert_eq!(at("/items/0", &json!("3.000000"), &Value::Null).unwrap().shown, "Pencil");
            assert_eq!(at("/items/1", &json!("Pie"), &Value::Null).unwrap().shown, "Snail Pie");
            assert_eq!(at("/items/1", &json!(99), &Value::Null).unwrap().shown, "99");
            assert!(at("/items/1/2", &json!(3), &Value::Null).is_none() && at("/other", &json!(3), &Value::Null).is_none());
        });
        assert!(at("/items/0", &json!(3), &Value::Null).is_none());
    }
}
