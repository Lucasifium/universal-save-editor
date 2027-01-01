//! Penumbra saves (Overture, Black Plague and Requiem, `*.sav`): XML text written by the game's own engine. Item names are
//! lists of character codes, so they are read out here. Changes rewrite one number each.

use crate::tree::{int_in, num, Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Penumbra save";
pub const BLACK_PLAGUE: &str = "Penumbra: Black Plague save";
pub const REQUIEM: &str = "Penumbra: Requiem save";
/// The game keeps health and battery power between 0 and this.
const FULL: f64 = 100.0;
/// A flare burns this long.
const FLARE: f64 = 160.0;
const MOST_ITEMS: i128 = i32::MAX as i128;

pub fn looks(text: &str) -> bool {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    t.starts_with("<SaveGame>") && t.get(..200).is_some_and(|h| h.contains("type=\"cSavedGame\""))
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    /// The most a decimal number can be; whole numbers are item counts.
    decimal: Option<f64>,
}

#[derive(Clone, Debug)]
struct Penumbra {
    raw: Vec<u8>,
    leaves: Vec<Leaf>,
}

impl Backend for Penumbra {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let leaf = &self.leaves[*id];
            let text = match leaf.decimal {
                Some(_) => format!("{:.6}", v.as_f64().ok_or(problem!(Number))?),
                None => int_in(v, 1, MOST_ITEMS, "Count")?.to_string(),
            };
            p.add(leaf.start, leaf.end, text.into_bytes());
        }
        p.apply(&self.raw)
    }
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        // The game writes six decimals.
        match (self.leaves[leaf].decimal, v.as_f64()) {
            (Some(_), Some(n)) => num((n * 1e6).round() / 1e6),
            _ => v,
        }
    }
    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.leaves[leaf].decimal {
            Some(most) if v.as_f64().is_some_and(|n| (0.0..=most).contains(&n)) => Ok(()),
            Some(most) => Err(format!("this must be a number from 0 to {most}")),
            None => int_in(v, 1, MOST_ITEMS, "Count").map(|_| ()),
        }
    }
    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The value of the variable `name` in `part`, and where that is in the whole text.
fn var<'a>(text: &'a str, part: (usize, usize), name: &str) -> Option<(&'a str, usize)> {
    let key = format!("name=\"{name}\" val=\"");
    let start = part.0 + text.get(part.0..part.1)?.find(&key)? + key.len();
    let end = start + text.get(start..part.1)?.find('"')?;
    Some((&text[start..end], start))
}

/// The text between `open` and the next `close` after `from`.
fn part(text: &str, from: usize, open: &str, close: &str) -> Option<(usize, usize)> {
    let start = from + text.get(from..)?.find(open)?;
    Some((start, start + text[start..].find(close)?))
}

/// "80 97 105 110 " as "Pain".
fn letters(codes: &str) -> String {
    codes.split_whitespace().filter_map(|c| c.parse().ok().and_then(char::from_u32)).collect()
}

pub fn parse(text: &str) -> Result<TreeDoc, String> {
    if !looks(text) {
        return Err(problem!(OtherFile, "not a Penumbra save").into());
    }
    let player = part(text, 0, "type=\"cPlayer_GlobalSave\"", "</class>").ok_or(problem!(NoPlayer, "no player in the save"))?;
    let (mut leaves, mut editable) = (vec![], HashMap::new());
    let mut edit = |ptr: String, (value, start): (&str, usize), decimal| {
        editable.insert(ptr, leaves.len());
        leaves.push(Leaf { start, end: start + value.len(), decimal });
    };

    let mut stats = Map::new();
    for (shown, name, most) in [("Health", "mfHealth", FULL), ("Flashlight battery", "mfPower", FULL), ("Flare time left", "mfFlareTime", FLARE)] {
        // The game takes the saved flare time only when a flare was lit at saving; lighting one
        // starts it afresh.
        if name == "mfFlareTime" && var(text, player, "mbFlareActive").is_none_or(|(v, _)| v != "true") {
            continue;
        }
        let Some(found) = var(text, player, name) else { continue };
        let Ok(n) = found.0.parse::<f64>() else { continue };
        stats.insert(shown.into(), num(n));
        edit(format!("/Philip/{shown}"), found, Some(most));
    }
    let difficulty = var(text, (0, player.0), "mDifficulty").and_then(|(v, _)| ["Easy", "Normal", "Hard"].get(v.parse::<usize>().ok()?).copied());
    if let Some(d) = difficulty {
        stats.insert("Difficulty".into(), d.into());
    }

    let mut items: Map<String, Value> = Map::new();
    if let Some(list) = part(text, 0, "name=\"mlstItems\"", "</container>") {
        let mut at = list.0;
        while let Some(one) = part(text, at, "<class type=\"cInventoryItem_GlobalSave\"", "</class>").filter(|p| p.1 <= list.1) {
            at = one.1;
            let name = var(text, one, "msGameName").map(|(v, _)| letters(v)).filter(|n| !n.trim().is_empty());
            let (Some(name), Some(count)) = (name, var(text, one, "mlCount")) else { continue };
            let row = crate::tree::unique_key(&items, name.trim());
            let Ok(held) = count.0.parse::<i64>() else { continue };
            items.insert(row.clone(), json!({ "Count": held }));
            if var(text, one, "mbHasCount").is_some_and(|(v, _)| v == "true") {
                edit(format!("/Items/{}/Count", crate::tree::esc(&row)), count, None);
            }
        }
    }
    // The later two games have gas to hold your breath in, and Requiem's maps have numbers alone.
    let map = var(text, (0, text.len()), "msCurrentMap").map_or("", |(v, _)| v);
    let kind = match var(text, player, "mfOxygen") {
        None => KIND,
        Some(_) if map.contains('_') => BLACK_PLAGUE,
        Some(_) => REQUIEM,
    };
    let view = json!({ "Philip": stats, "Items": items });
    Ok(TreeDoc::new(view, editable, kind, Box::new(Penumbra { raw: text.as_bytes().to_vec(), leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = r#"<SaveGame>
    <class type="cSavedGame" name="">
        <var type="2" name="mDifficulty" val="1" />
        <class type="cPlayer_GlobalSave" name="mPlayer">
            <var type="3" name="mfHealth" val="74.756485" />
            <var type="3" name="mfPower" val="8.725084" />
            <var type="3" name="mfFlareTime" val="-0.005052" />
        </class>
        <class type="cInventory_GlobalSave" name="mInventory">
            <container type="100" name="mlstItems" class_type="cInventoryItem_GlobalSave">
                <class type="cInventoryItem_GlobalSave" name="">
                    <var type="14" name="msGameName" val="80 105 108 108 115 " />
                    <var type="1" name="mbHasCount" val="true" />
                    <var type="2" name="mlCount" val="4" />
                </class>
                <class type="cInventoryItem_GlobalSave" name="">
                    <var type="14" name="msGameName" val="66 114 111 111 109 " />
                    <var type="1" name="mbHasCount" val="false" />
                    <var type="2" name="mlCount" val="1" />
                </class>
            </container>
        </class>
        <var type="3" name="mfHealth" val="25.000000" />
    </class>
</SaveGame>
"#;

    #[test]
    fn the_later_games_are_told_apart() {
        let later = SAVE.replace("<var type=\"3\" name=\"mfPower\"", "<var type=\"3\" name=\"mfOxygen\" val=\"100.0\" />\n<var type=\"3\" name=\"mfPower\"");
        let on = |map: &str| later.replace("<class type=\"cInventory_G", &format!("<var type=\"4\" name=\"msCurrentMap\" val=\"{map}\" />\n<class type=\"cInventory_G"));
        assert_eq!(parse(SAVE).unwrap().kind_name, KIND);
        assert_eq!(parse(&on("level14_cave")).unwrap().kind_name, BLACK_PLAGUE);
        assert_eq!(parse(&on("level07")).unwrap().kind_name, REQUIEM);
    }

    #[test]
    fn flare_time_only_while_a_flare_is_lit() {
        assert!(!parse(SAVE).unwrap().editable.contains_key("/Philip/Flare time left"));
        let lit = SAVE.replace("<var type=\"3\" name=\"mfFlareTime\"", "<var type=\"1\" name=\"mbFlareActive\" val=\"true\" />\n<var type=\"3\" name=\"mfFlareTime\"");
        let mut doc = parse(&lit).unwrap();
        doc.set("/Philip/Flare time left", 120.into()).unwrap();
        assert!(String::from_utf8(doc.to_bytes().unwrap()).unwrap().contains("name=\"mfFlareTime\" val=\"120.000000\""));
    }

    #[test]
    fn reads_and_writes_the_player() {
        let mut doc = parse(SAVE).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        assert_eq!(doc.view["Philip"]["Health"], 74.756485);
        assert_eq!(doc.view["Philip"]["Difficulty"], "Normal");
        assert_eq!(doc.view["Items"]["Pills"]["Count"], 4);
        assert!(!doc.editable.contains_key("/Items/Broom/Count"));
        doc.set("/Philip/Health", 100.into()).unwrap();
        doc.set("/Items/Pills/Count", 12.into()).unwrap();
        assert!(doc.set("/Philip/Flashlight battery", 101.into()).is_err());
        assert!(doc.set("/Items/Pills/Count", 0.into()).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        assert_eq!(out, SAVE.replace("74.756485", "100.000000").replace("\"mlCount\" val=\"4\"", "\"mlCount\" val=\"12\""));
    }

    #[test]
    fn cut_saves_never_crash() {
        for cut in 0..SAVE.len() {
            let _ = parse(&SAVE[..cut]);
        }
    }

    #[test]
    #[ignore = "reads public saves named in PENUMBRA_SAVES"]
    fn real_saves() {
        for p in std::env::var("PENUMBRA_SAVES").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let text = std::fs::read_to_string(p).unwrap();
            let doc = parse(&text).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), text.as_bytes());
            println!("{}", doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
