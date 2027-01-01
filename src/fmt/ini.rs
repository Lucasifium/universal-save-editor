//! INI / CFG style saves (`[Section]` + `key=value`), including Godot ConfigFile.
//! A value that holds a GameMaker map or list (`ini_write_string` of `ds_map_write`) opens as one.
//! Only value spans are rewritten, so comments, ordering and line endings survive.

use super::gamemaker::Dump;
use crate::tree::{child, insert_unique, plain_decimal, text_to_value, unique_key, value_to_text, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    quoted: bool,
    orig: String,
    /// In a structure: which one, and where in it.
    inside: Option<(usize, Vec<usize>)>,
}

#[derive(Clone, Debug)]
struct IniBackend {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
    dumps: Vec<Dump>,
    /// Whether this is a Pizza Tower `saveData.ini`.
    pizza_tower: bool,
}

/// Pizza Tower works this out from the rest of the file and writes it anew with every save.
const COMPLETION: &str = "/Game/percent";

impl Backend for IniBackend {
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        if self.leaves[leaf].inside.is_some() { v } else { plain_decimal(v) }
    }

    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut changed: BTreeMap<usize, (usize, usize, Dump)> = BTreeMap::new();
        for (id, v) in changes {
            let l = &self.leaves[*id];
            if let Some((n, path)) = &l.inside {
                changed.entry(*n).or_insert_with(|| (l.start, l.end, self.dumps[*n].clone())).2.set(path, v)?;
                continue;
            }
            let mut t = value_to_text(&l.orig, v);
            if l.quoted {
                t = t.replace('"', "\\\"");
            }
            p.add(l.start, l.end, t.into_bytes());
        }
        for (start, end, d) in changed.into_values() {
            p.add(start, end, d.write().into_bytes());
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if let Some((n, path)) = &self.leaves[leaf].inside {
            return self.dumps[*n].clone().set(path, v);
        }
        if v.as_str().is_some_and(|s| s.contains(['\n', '\r'])) {
            return Err(problem!(Letters, "INI values can't contain line breaks").into());
        }
        Ok(())
    }

    fn read_only_reason(&self, _view: &Value, ptr: &str) -> Option<String> {
        (self.pizza_tower && ptr == COMPLETION).then(|| crate::i18n::tr("The game works Completion % out again from the levels, toppins, treasures, secrets and ranks every time it saves.").to_string())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

const INI_EXTS: &[&str] = &["ini", "cfg", "conf", "inf", "properties", "config", "settings"];

pub fn parse(text: &str, ext: &str) -> Result<TreeDoc, String> {
    let mut root = Map::new();
    let mut section: Option<String> = None;
    let mut leaves = Vec::new();
    let mut dumps = Vec::new();
    let mut editable = HashMap::new();
    let (mut kv, mut sections, mut other) = (0, 0, 0);

    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let line_start = offset;
        offset += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let t = body.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with("//") {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            let name = t[1..t.len() - 1].trim().to_string();
            let key = unique_key(&root, &name);
            root.insert(key.clone(), Value::Object(Map::new()));
            section = Some(key);
            sections += 1;
            continue;
        }
        let Some(eq) = body.find('=') else {
            other += 1;
            continue;
        };
        let key = body[..eq].trim();
        if key.is_empty() || key.contains(char::is_whitespace) && !key.contains('.') && key.split_whitespace().count() > 3 {
            other += 1;
            continue;
        }
        kv += 1;
        // Value span: trimmed, and inside quotes if quoted.
        let raw_val = &body[eq + 1..];
        let lead = raw_val.len() - raw_val.trim_start().len();
        let mut vs = line_start + eq + 1 + lead;
        let mut val = raw_val.trim();
        let mut ve = vs + val.len();
        let quoted = val.len() >= 2 && val.starts_with('"') && val.ends_with('"');
        if quoted {
            vs += 1;
            ve -= 1;
            val = &val[1..val.len() - 1];
        }
        let dump = Dump::read(val);
        let shown = if dump.is_some() { Value::Null } else if quoted { Value::String(val.replace("\\\"", "\"")) } else { text_to_value(val) };
        let map = match &section {
            Some(s) => root.get_mut(s).and_then(Value::as_object_mut).unwrap(),
            None => &mut root,
        };
        let k = insert_unique(map, key, shown);
        let ptr = match &section {
            Some(s) => child(&child("", s), &k),
            None => child("", &k),
        };
        if let Some(d) = dump {
            let mut places = vec![];
            let v = d.view(&ptr, &mut vec![], &mut places);
            for (p, path) in places {
                editable.insert(p, leaves.len());
                leaves.push(Leaf { start: vs, end: ve, quoted, orig: String::new(), inside: Some((dumps.len(), path)) });
            }
            dumps.push(d);
            let map = match &section {
                Some(s) => root.get_mut(s).and_then(Value::as_object_mut).unwrap(),
                None => &mut root,
            };
            map.insert(k, v);
            continue;
        }
        editable.insert(ptr, leaves.len());
        leaves.push(Leaf { start: vs, end: ve, quoted, orig: val.to_string(), inside: None });
    }

    let by_ext = INI_EXTS.contains(&ext);
    let looks_ini = kv >= 2 && (sections >= 1 || kv >= 3) && kv * 10 >= (kv + other) * 7;
    if kv == 0 || !(by_ext || looks_ini) {
        return Err(problem!(OtherFile, "not an INI file").into());
    }
    let pizza_tower = ["Highscore", "Ranks", "Secret", "Treasure"].iter().all(|s| root.get(*s).is_some_and(Value::is_object)) && root.get("Game").is_some_and(|g| g.get("percent").is_some());
    if pizza_tower {
        editable.remove(COMPLETION);
    }
    let backend = IniBackend { raw: text.as_bytes().to_vec(), leaves, dumps, pizza_tower };
    Ok(TreeDoc::new(Value::Object(root), editable, "INI / config", Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "; game settings\r\n[Player]\r\nName = \"Ash Ketchum\"\r\nGold=1500\r\nHardMode=False\r\n\r\n[World]\r\nDay = 12 ; inline\r\nSeed=0042\r\n";

    #[test]
    fn edit_values_keep_everything_else() {
        let mut doc = parse(SAMPLE, "").unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAMPLE.as_bytes());
        assert_eq!(doc.view.pointer("/Player/Gold").unwrap(), 1500);
        assert_eq!(doc.view.pointer("/Player/Name").unwrap(), "Ash Ketchum");
        assert_eq!(doc.view.pointer("/World/Seed").unwrap(), "0042", "leading zeros stay text");
        doc.set("/Player/Gold", Value::from(25)).unwrap();
        doc.set("/Player/HardMode", Value::Bool(true)).unwrap();
        doc.set("/Player/Name", Value::from("Misty")).unwrap();
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, SAMPLE.replace("Gold=1500", "Gold=25").replace("HardMode=False", "HardMode=True").replace("Ash Ketchum", "Misty"));
        assert!(doc.set("/Player/Name", Value::from("two\nlines")).is_err());
    }

    #[test]
    fn a_gamemaker_structure_opens_inside_its_value() {
        let dump = super::super::gamemaker::tests::sample(3, false);
        let text = format!("[Save]\nHP=\"20.0\"\nInv=\"{dump}\"\nEnd=1\n");
        let mut doc = parse(&text, "ini").unwrap();
        assert_eq!(doc.to_bytes().unwrap(), text.as_bytes());
        assert_eq!(doc.view.pointer("/Save/Inv/bag/0").unwrap(), "rope");
        doc.set("/Save/Inv/gold", Value::from(5.0)).unwrap();
        doc.set("/Save/Inv/bag/0", Value::from("net")).unwrap();
        doc.set("/Save/End", Value::from(2)).unwrap();
        assert!(doc.set("/Save/Inv/n", Value::from(1i64 << 40)).is_err());
        let again = parse(std::str::from_utf8(&doc.to_bytes().unwrap()).unwrap(), "ini").unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn pizza_tower_completion_is_shown_only() {
        let text = "[Game]\npercent=\"86.000000\"\nenemies=\"10.000000\"\n[Highscore]\n[Ranks]\n[Secret]\n[Treasure]\n";
        let mut doc = parse(text, "ini").unwrap();
        assert_eq!(doc.view.pointer(COMPLETION), Some(&Value::from("86.000000")));
        assert!(!doc.editable.contains_key(COMPLETION));
        assert!(!doc.read_only_reason(COMPLETION).is_empty());
        doc.set("/Game/enemies", Value::from("11.000000")).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), text.replace("10.000000", "11.000000").as_bytes());
    }

    #[test]
    fn plain_prose_is_not_ini() {
        assert!(parse("Hello there.\nThis is a note = not config.\nJust text here.\n", "").is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAMPLE", SAMPLE.as_bytes(), 30);
    }
}
