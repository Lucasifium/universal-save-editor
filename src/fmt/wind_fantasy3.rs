//! Wind Fantasy 3 keeps each save as a folder of files: "FEFE", 24 more bytes, then Big5 text
//! where every byte has the byte two places back added to it. The text is a list of blocks from
//! "@Start" to "@End" with one `Name"value"` on a line.

use crate::i18n::tx;
use crate::tree::{Backend, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Wind Fantasy 3 save file";
const MARK: &[u8] = b"FEFE\0\0\x01\0\x02\0\0\0";
const HEAD: usize = 28;
/// The kinds of block that hold the money, a person, a gem and a tool.
const STORY: &[u8] = b"H00070001";
const PERSON: &[u8] = b"H00160001";
const GEM: &[u8] = b"H00040001";
const TOOL: &[u8] = b"H00040002";

fn clear(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for i in 2..out.len() {
        out[i] = out[i].wrapping_sub(out[i - 2]);
    }
    out
}

fn coded(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for i in 2..out.len() {
        out[i] = d[i].wrapping_add(d[i - 2]);
    }
    out
}

/// The lines of one block without the parts inside it: the name and where the value is.
struct Block<'a> {
    text: &'a [u8],
    lines: Vec<(&'a [u8], Range<usize>)>,
}

impl Block<'_> {
    fn find(&self, name: &str) -> Option<Range<usize>> {
        self.lines.iter().find(|l| l.0 == name.as_bytes()).map(|l| l.1.clone())
    }

    fn is(&self, kind: &[u8]) -> bool {
        self.find("@MainUseTemplateID").is_some_and(|at| &self.text[at] == kind)
    }

    fn words(&self, name: &str) -> Option<String> {
        self.find(name).map(|at| encoding_rs::BIG5.decode(&self.text[at]).0.trim().to_string())
    }

    fn number(&self, name: &str) -> Option<(i64, Range<usize>)> {
        let at = self.find(name)?;
        let digits = std::str::from_utf8(&self.text[at.clone()]).ok()?;
        // The number has to read back as it was written.
        digits.parse().ok().filter(|n: &i64| n.to_string() == digits).map(|n| (n, at))
    }
}

fn blocks(text: &[u8]) -> Vec<Block<'_>> {
    let mut out: Vec<Block> = vec![];
    let (mut at, mut deep, mut open) = (0, 0, false);
    for line in text.split_inclusive(|&b| b == b'\n') {
        let start = at;
        at += line.len();
        let line = line.trim_ascii_end();
        if line == b"@Start" {
            out.push(Block { text, lines: vec![] });
            (open, deep) = (true, 0);
        } else if line == b"@End" {
            open = false;
        } else if line.starts_with(b"@StartSub") {
            deep += 1;
        } else if line.starts_with(b"@EndSub") {
            deep -= 1;
        } else if open && deep == 0 {
            let (Some(quote), Some(block)) = (line.iter().position(|&b| b == b'"'), out.last_mut()) else { continue };
            if line.len() > quote + 1 && line.ends_with(b"\"") {
                block.lines.push((&line[..quote], start + quote + 1..start + line.len() - 1));
            }
        }
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    // The text opens with a comment, which the coding leaves as it is.
    d.starts_with(MARK) && d.get(HEAD..HEAD + 2) == Some(b"//") && super::find_bytes(&clear(&d[HEAD..]), b"\n[HeadEnd]").is_some()
}

#[derive(Clone, Debug)]
struct Place {
    at: Range<usize>,
    /// The line is not there yet: one thing of a kind is kept without a count.
    fresh: bool,
    least: i64,
    most: i64,
}

#[derive(Clone, Debug)]
struct Lines {
    head: Vec<u8>,
    text: Arc<Vec<u8>>,
    places: Vec<Place>,
}

impl Backend for Lines {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut text = (*self.text).clone();
        let mut todo = vec![];
        for (leaf, v) in changes {
            let n = v.as_i64().ok_or("expected a whole number")?;
            let place = &self.places[*leaf];
            match (place.fresh, n) {
                (true, 1) => {}
                (true, _) => todo.push((place.at.clone(), format!("ThingCount\"{n}\"\r\n"))),
                (false, _) => todo.push((place.at.clone(), n.to_string())),
            }
        }
        // From the back, so the places in front stay where they are.
        todo.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
        for (at, words) in todo {
            text.splice(at, words.into_bytes());
        }
        let mut out = self.head.clone();
        out.extend(coded(&text));
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Place { least, most, .. } = self.places[leaf];
        match v.as_i64() {
            Some(n) if (least..=most).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between {least} and {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[derive(Default)]
struct Shown {
    view: Map<String, Value>,
    editable: HashMap<String, usize>,
    places: Vec<Place>,
}

impl Shown {
    fn add(&mut self, group: &str, row: Option<&str>, name: &str, value: impl Into<Value>, place: Option<Place>) {
        let mut map = &mut self.view;
        for step in [Some(group), row].into_iter().flatten() {
            let Some(inner) = map.entry(step).or_insert_with(|| json!({})).as_object_mut() else { return };
            map = inner;
        }
        let value = value.into();
        if let Some(place) = place.filter(|p| value.as_i64().is_some_and(|n| (p.least..=p.most).contains(&n))) {
            let key = |s: &str| s.replace('~', "~0").replace('/', "~1");
            let row = row.map(|r| format!("/{}", key(r))).unwrap_or_default();
            self.editable.insert(format!("/{group}{row}/{name}"), self.places.len());
            self.places.push(place);
        }
        map.insert(name.into(), value);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Wind Fantasy 3 save file.".into());
    }
    let text = clear(&d[HEAD..]);
    let mut s = Shown::default();
    let mut names = vec![];
    for block in blocks(&text) {
        if block.is(STORY) {
            for (label, name) in [("Chapter", "SaveTitleChapter"), (tx("Battle"), "SaveTitleBattle")] {
                if let Some(words) = block.words(name) {
                    s.add("Game", None, label, words, None);
                }
            }
            if let Some((n, at)) = block.number("Money") {
                // The highest in public saves.
                s.add("Game", None, "Money", n, Some(Place { at, fresh: false, least: 0, most: 309_076 }));
            }
        } else if block.is(PERSON) && block.find("Exp").is_some() {
            // Enemies stand in the same list, without experience.
            let Some(name) = block.words("PersonName") else { continue };
            let row = super::fields::unique(&mut names, &name);
            // Where nothing says how high the game goes, the value is only shown.
            for (label, name, least, most) in [
                ("Level", "Level", 1, Some(99)),
                ("Experience", "Exp", 0, Some(499)),
                (tx("Unused points"), "NotUsePoint", 0, None),
                (tx("Job level"), "JobLevel", 1, None),
                (tx("Job experience"), "JobExp", 0, Some(499)),
                (tx("Unused job points"), "NotUseJobPoint", 0, None),
                ("HP", "HP", 1, None),
                (tx("Max HP"), "MaxHP", 1, None),
                ("SP", "SP", 0, None),
                (tx("Max SP"), "MaxSP", 0, None),
                (tx("Strength"), "Strength", 0, None),
                (tx("Vitality"), "Vitality", 0, None),
                (tx("Agility"), "Agile", 0, None),
                (tx("Dexterity"), "Dexterity", 0, None),
                (tx("Intelligence"), "Intelligence", 0, None),
                (tx("Wisdom"), "Wisdom", 0, None),
                (tx("Charm"), "Charm", 0, None),
                (tx("Luck"), "Luck", 0, None),
            ] {
                if let Some((n, at)) = block.number(name) {
                    s.add("Characters", Some(&row), label, n, most.map(|most| Place { at, fresh: false, least, most }));
                }
            }
        } else if block.is(GEM) || block.is(TOOL) {
            let Some((id, at)) = block.number("ThingID") else { continue };
            let (group, name) = if block.is(GEM) { ("Gems", format!("Gem {id}")) } else { ("Items", format!("Item {id}")) };
            if s.view.get(group).is_some_and(|g| g.get(&name).is_some()) {
                continue;
            }
            // Past the closing quote and the line end.
            let next = at.end + 3;
            let (n, at, fresh) = match block.number("ThingCount") {
                Some((n, at)) => (n, at, false),
                None if block.find("ThingCount").is_none() && text.get(at.end..next) == Some(b"\"\r\n") => (1, next..next, true),
                None => continue,
            };
            s.add(group, None, &name, n, Some(Place { at, fresh, least: 1, most: 99 }));
        }
    }
    if s.places.is_empty() {
        return Err(tx("This file of the save holds no money, people or items. Open UnfixedData_Game, UnfixedData_TeamOur or UnfixedData_WarehouseTool.").into());
    }
    let backend = Lines { head: d[..HEAD].to_vec(), text: Arc::new(text), places: s.places };
    Ok(TreeDoc::new(s.view.into(), s.editable, KIND, Box::new(backend)).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(blocks: &[&str]) -> Vec<u8> {
        let mut text = "//!程式 Mon Jul 11 16:04:12 2005\n\r\n[File]\r\n[Head]\r\n@Version\"H00080000\"\r\n[HeadEnd]\r\n\r\n".to_string();
        for (i, b) in blocks.iter().enumerate() {
            text += &format!("@Start\r\n{}@End\r\n", b.replacen('\n', &format!("\n@DataOrder\"0,{i}\"\n"), 1).replace('\n', "\r\n"));
        }
        text += "[FileEnd]\r\n";
        let mut d = MARK.to_vec();
        d.resize(HEAD, 0);
        d.extend(coded(&encoding_rs::BIG5.encode(&text).0));
        d
    }

    fn party() -> Vec<u8> {
        let person = "@MainUseTemplateID\"H00160001\"\nID\"1\"\nPersonName\"西撒\"\nLevel\"47\"\nExp\"149\"\nNotUsePoint\"3\"\nJobLevel\"18\"\nJobExp\"409\"\nLearnSkillLV\"[1],3\"\n@StartSub\"HandRight\"\nID\"33\"\nLevel\"5\"\n@EndSub\"HandRight\"\nHP\"1498\"\nMaxHP\"1500\"\nSP\"392\"\nMaxSP\"392\"\nStrength\"99\"\nVitality\"20\"\n";
        file(&[person, &person.replace("Exp\"149\"\n", ""), &person.replace("Level\"47\"", "Level\"9\"")])
    }

    fn items() -> Vec<u8> {
        file(&["@MainUseTemplateID\"H00040002\"\nThingID\"1\"\nThingCount\"90\"\n", "@MainUseTemplateID\"H00040002\"\nThingID\"4\"\n", "@MainUseTemplateID\"H00040001\"\nThingID\"4\"\nThingCount\"2\"\n"])
    }

    fn story() -> Vec<u8> {
        file(&["@MainUseTemplateID\"H00070001\"\nMoney\"147062\"\nEventFlag\"[0],1\"\nSaveTitleChapter\"第六章  選擇\"\nSaveTitleBattle\"罪與罰的鎮魂歌\"\n"])
    }

    fn changed(raw: &[u8], at: &str, to: Value) -> Value {
        let mut doc = crate::fmt::parse_binary(raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set(at, to).unwrap();
        let again = crate::fmt::parse_binary(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        (*again.view).clone()
    }

    #[test]
    fn each_file_opens_and_changes() {
        assert_eq!(changed(&story(), "/Game/Money", json!(5)), json!({"Game": {"Chapter": "第六章  選擇", "Battle": "罪與罰的鎮魂歌", "Money": 5}}));
        assert_eq!(changed(&items(), "/Items/Item 4", json!(99)), json!({"Items": {"Item 1": 90, "Item 4": 99}, "Gems": {"Gem 4": 2}}));
        let view = changed(&party(), "/Characters/西撒/Experience", json!(9));
        assert_eq!(view["Characters"].as_object().unwrap().len(), 2);
        assert_eq!(view["Characters"]["西撒"]["Level"], 47);
        assert_eq!(view["Characters"]["西撒"]["Experience"], 9);
        assert_eq!(view["Characters"]["西撒"]["Job experience"], 409);
        assert_eq!(view["Characters"]["西撒 (2)"]["Level"], 9);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(b"FEFE"));
        assert!(!looks(&[MARK, &[0; 200]].concat()));
        assert!(parse(&file(&[])).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("UnfixedData_TeamOur.DATA", &party(), 20);
        crate::edit_fuzz::edits_hold("UnfixedData_WarehouseTool.DATA", &items(), 20);
    }
}
