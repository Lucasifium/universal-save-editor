//! Names the player gave to places in saves the editor has no reader for, kept per game in
//! `hexnames.json` in the settings folder, so that the game's other saves get them too. (Each
//! save also keeps its own names in a file beside it.)

use crate::hex_view::{NumType, OffsetLabel};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The names of one game's saves, and the size of the save they were given in.
pub struct Kept {
    pub size: usize,
    pub labels: BTreeMap<usize, OffsetLabel>,
}

pub struct Store {
    games: serde_json::Map<String, Value>,
    path: Option<PathBuf>,
}

pub fn read_list(v: &Value) -> BTreeMap<usize, OffsetLabel> {
    let one = |l: &Value| {
        let ty = l["type"].as_str().and_then(NumType::from_name)?;
        Some((l["offset"].as_u64()? as usize, OffsetLabel { name: l["name"].as_str()?.to_string(), ty, note: l["note"].as_str().unwrap_or("").to_string() }))
    };
    v.as_array().into_iter().flatten().filter_map(one).collect()
}

pub fn write_list(labels: &BTreeMap<usize, OffsetLabel>) -> Value {
    labels
        .iter()
        .map(|(o, l)| {
            let mut v = json!({"offset": o, "name": l.name, "type": l.ty.name()});
            if !l.note.is_empty() {
                v["note"] = json!(l.note);
            }
            v
        })
        .collect()
}

/// Saves of one game are told apart from its other files by their extension. Without a folder
/// that names the game there is nothing to go by.
fn key(save: &Path) -> Option<String> {
    let ext = save.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let k = crate::pins::game_key(save, &ext);
    (!k.ends_with("| ")).then_some(k)
}

impl Store {
    pub fn load() -> Self {
        Self::load_from(if cfg!(test) { None } else { crate::platform::config_dir().map(|d| d.join("hexnames.json")) })
    }

    pub fn load_from(path: Option<PathBuf>) -> Self {
        let text = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        let games = text.and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|mut v| v["games"].as_object_mut().map(std::mem::take)).unwrap_or_default();
        Self { games, path }
    }

    pub fn of(&self, save: &Path) -> Option<Kept> {
        let v = self.games.get(&key(save)?)?;
        let labels = read_list(&v["labels"]);
        (!labels.is_empty()).then_some(Kept { size: v["size"].as_u64()? as usize, labels })
    }

    /// Keeps the names of a save for its game, in place of the earlier ones (none: forgets them).
    pub fn keep(&mut self, save: &Path, size: usize, labels: &BTreeMap<usize, OffsetLabel>) -> std::io::Result<()> {
        let Some(k) = key(save) else { return Ok(()) };
        if labels.is_empty() {
            if self.games.remove(&k).is_none() {
                return Ok(());
            }
        } else {
            self.games.insert(k, json!({ "size": size, "labels": write_list(labels) }));
        }
        let Some(path) = &self.path else { return Ok(()) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Written beside it first, so a crash half-way never leaves half a file.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&json!({ "games": self.games })).unwrap_or_default())?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_kept_per_game() {
        let dir = std::env::temp_dir().join(format!("use-hexnames-{}", std::process::id()));
        let file = dir.join("hexnames.json");
        let names: BTreeMap<_, _> = [(64, OffsetLabel { name: "Gold".into(), ty: NumType::I32, note: String::new() })].into();
        let save = |s: &str| PathBuf::from(format!("C:/Users/user/Saved Games/{s}").replace('/', std::path::MAIN_SEPARATOR_STR));
        Store::load_from(Some(file.clone())).keep(&save("Some Game/slot1.sav"), 900, &names).unwrap();
        let s = Store::load_from(Some(file.clone()));
        let k = s.of(&save("Some Game/slot2.sav")).unwrap();
        assert_eq!((k.size, k.labels[&64].name.as_str()), (900, "Gold"));
        assert!(s.of(&save("Some Game/options.cfg")).is_none());
        assert!(s.of(&save("Other Game/slot1.sav")).is_none());
        Store::load_from(Some(file.clone())).keep(&save("Some Game/slot2.sav"), 900, &BTreeMap::new()).unwrap();
        assert!(Store::load_from(Some(file)).of(&save("Some Game/slot1.sav")).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
