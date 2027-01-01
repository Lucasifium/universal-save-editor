//! Years, seeds and other numbers shown without digit groups (`plain` in `data/games/*.toml`):
//! 1942 is a year, 1,942 is an amount.

use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// The plain numbers of the screens described in Rust.
const TABLES: &[(&str, &[&str])] = &[
    ("Schedule I: game", &["/Seed"]),
    ("The Long Drive", &["/seed", "/properties/seed"]),
    ("Travellers Rest", &["/currentTime/year"]),
];

type Registry = HashMap<&'static str, &'static [&'static str]>;

fn registry() -> &'static Mutex<Registry> {
    static ALL: OnceLock<Mutex<Registry>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}

/// Called as the definitions are read.
pub fn register(spec: &'static str, pointers: &'static [&'static str]) {
    if let (false, Ok(mut all)) = (pointers.is_empty(), registry().lock()) {
        all.insert(spec, pointers);
    }
}

/// Where the save of `spec` keeps its plain numbers.
pub fn of(spec: &str, root: &Value) -> Vec<String> {
    let data = registry().lock().ok().and_then(|all| all.get(spec).copied());
    let found = data.or_else(|| TABLES.iter().find(|t| t.0 == spec).map(|t| t.1)).unwrap_or(&[]);
    found.iter().map(|p| super::resolve(root, p)).collect()
}
