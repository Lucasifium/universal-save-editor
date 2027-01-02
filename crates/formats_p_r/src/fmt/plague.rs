//! Plague Inc: Evolved saves (`save_1.dat` to `save_3.dat`): base64 of an LZF stream. The text in it
//! has one `name:value` a line, and a value that is a block of lines itself is base64 again. The
//! plague is the block `0` after the line `diseases`, and every value in it is base64 too. DNA points are kept three times and all copies
//! are written. Worked out from public saves.

use super::wasteland3::{lzf_compress, lzf_inflate};
use crate::tree::{Backend, TreeDoc};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{Map, Value};

pub const KIND: &str = "Plague Inc: Evolved save";
const START: &[u8] = b"version:";
const MOST: usize = 64 << 20;

/// Whether the base64 begins with an LZF run of letters that is the text's first word.
pub fn looks(d: &[u8]) -> bool {
    let head = d.get(..12).and_then(|b| STANDARD.decode(b).ok());
    head.is_some_and(|b| b.len() == 9 && b[0] < 32 && &b[1..] == START)
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let text = lzf_inflate(&STANDARD.decode(d).ok()?, MOST).ok()?;
    text.starts_with(START).then_some(text)
}

pub fn pack(text: &[u8]) -> Vec<u8> {
    STANDARD.encode(lzf_compress(text)).into_bytes()
}

/// What a value on the screen is in the file.
#[derive(Clone, Copy, Debug)]
enum What {
    Points,
    /// Progress in percent.
    Cure,
    Cost(&'static str),
}

const VALUES: [(&str, What); 5] = [
    ("DNA points", What::Points),
    ("Cure progress", What::Cure),
    ("Extra cost of transmissions", What::Cost("transmissionExtraCost")),
    ("Extra cost of symptoms", What::Cost("symptomExtraCost")),
    ("Extra cost of abilities", What::Cost("abilityExtraCost")),
];
const MOST_POINTS: f64 = 999_999.0;

#[derive(Clone, Debug)]
struct Plague {
    text: String,
    /// The line of `text` that holds the plague, and its own text.
    line: usize,
    block: String,
}

fn value(block: &str, key: &str) -> Option<String> {
    let packed = block.split('\n').find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
    String::from_utf8(STANDARD.decode(packed).ok()?).ok()
}

fn set(block: &str, key: &str, to: &str) -> String {
    let to = STANDARD.encode(to);
    let line = |l: &str| match l.strip_prefix(key) {
        Some(rest) if rest.starts_with(':') => format!("{key}:{to}"),
        _ => l.to_string(),
    };
    block.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

/// A whole number without its `.0`.
fn num(f: f64) -> Value {
    if f.fract() == 0.0 { (f as i64).into() } else { crate::tree::num(f) }
}

fn number(block: &str, key: &str) -> Option<f64> {
    value(block, key)?.parse::<f64>().ok().filter(|f| f.is_finite())
}

impl Backend for Plague {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.text.clone().into_bytes());
        }
        let mut block = self.block.clone();
        for (i, v) in changes {
            let n = v.as_f64().ok_or(problem!(Number))?;
            match VALUES[*i].1 {
                What::Points => {
                    for key in ["evoPoints", "_ep2"] {
                        block = set(&block, key, &format!("{n}"));
                    }
                }
                What::Cost(key) => block = set(&block, key, &format!("{n}")),
                What::Cure => {
                    let part = n / 100.0;
                    let needed = number(&block, "cureRequirements").ok_or(problem!(Lost, "the cure has no size"))?;
                    block = set(&block, "globalCureResearch", &format!("{}", (needed * part).round()));
                    for key in ["cureCompletePercent", "cureCompletePerc"] {
                        block = set(&block, key, &format!("{}", part as f32));
                    }
                }
            }
        }
        let packed = STANDARD.encode(block);
        let lines = self.text.split('\n').enumerate();
        Ok(lines.map(|(i, l)| if i == self.line { format!("0:{packed}") } else { l.to_string() }).collect::<Vec<_>>().join("\n").into_bytes())
    }

    /// The cure to two places, as it is shown when the save is read again.
    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match (&VALUES[leaf].1, v.as_f64()) {
            (What::Cure, Some(f)) if f.is_finite() => num((f * 100.0).round() / 100.0),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let n = v.as_f64().ok_or(problem!(Number))?;
        let (most, whole) = match VALUES[leaf].1 {
            What::Points => (MOST_POINTS, true),
            What::Cure => (100.0, false),
            What::Cost(_) => (999.0, true),
        };
        if whole && n.fract() != 0.0 {
            return Err(problem!(Whole).into());
        }
        if !(0.0..=most).contains(&n) {
            return Err(format!("this must be a number from 0 to {most}"));
        }
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| problem!(OtherFile, "not a Plague Inc: Evolved save").to_string())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let text = std::str::from_utf8(d).ok()?;
    let after = text.split('\n').position(|l| l.starts_with("diseases:"))?;
    let line = after + 1;
    let packed = text.split('\n').nth(line)?.strip_prefix("0:")?;
    let block = String::from_utf8(STANDARD.decode(packed).ok()?).ok()?;
    let mut view = Map::new();
    let mut editable = std::collections::HashMap::new();
    if let Some(name) = value(&block, "name") {
        view.insert("Name".into(), name.into());
    }
    if let Some(day) = number(&block, "turnNumber") {
        view.insert("Day".into(), num(day));
    }
    if value(&block, "evoPoints")? != value(&block, "_ep2")? {
        return None;
    }
    for (i, (name, what)) in VALUES.iter().enumerate() {
        let shown = match what {
            What::Points => number(&block, "evoPoints")?,
            What::Cure => (number(&block, "cureCompletePercent")? * 10_000.0).round() / 100.0,
            What::Cost(key) => number(&block, key)?,
        };
        view.insert(name.to_string(), num(shown));
        editable.insert(format!("/{name}"), i);
    }
    let backend = Plague { text: text.to_string(), line, block };
    Some(TreeDoc::new(Value::Object(view), editable, KIND, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(points: &str, research: &str, part: &str) -> Vec<u8> {
        let block = [("name", "Test"), ("evoPoints", points), ("cureRequirements", "4E+07"), ("globalCureResearch", research), ("cureCompletePercent", part), ("turnNumber", "523"), ("evoPointsSpent", "4881"), ("symptomExtraCost", "34"), ("abilityExtraCost", "22"), ("transmissionExtraCost", "19"), ("_ep2", points), ("cureCompletePerc", part), ("evoPoints", points)];
        let block: String = block.iter().map(|(k, v)| format!("{k}:{}\n", STANDARD.encode(v))).collect();
        format!("version:0.1.1\nworld:{}\ncountries:1\ndiseases:1\n0:{}\nlocal:58\n0/peru:YTox", STANDARD.encode("gameWon:False\n".repeat(40)), STANDARD.encode(block)).into_bytes()
    }

    #[test]
    fn stream_goes_both_ways() {
        let d = made("2462", "2E+07", "0.5");
        let packed = pack(&d);
        assert!(looks(&packed) && packed.len() < d.len());
        assert_eq!(open(&packed).unwrap(), d);
        for n in 0..packed.len() {
            let _ = open(&packed[..n]);
        }
    }

    #[test]
    fn every_copy_changes() {
        let d = made("2462", "2E+07", "0.5");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["DNA points"], &doc.view["Cure progress"], &doc.view["Day"]), (&2462.into(), &50.into(), &523.into()));
        assert!(doc.set("/Cure progress", 101.into()).is_err());
        assert!(doc.set("/DNA points", num(0.5)).is_err());
        doc.set("/DNA points", 9000.into()).unwrap();
        doc.set("/Cure progress", 25.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), made("9000", "10000000", "0.25"));
        crate::edit_fuzz::edits_hold("made", &pack(&d), 30);
    }

    #[test]
    fn copies_that_differ_are_refused() {
        let text = String::from_utf8(made("2462", "2E+07", "0.5")).unwrap();
        let packed = text.split('\n').find_map(|l| l.strip_prefix("0:")).unwrap();
        let block = String::from_utf8(STANDARD.decode(packed).unwrap()).unwrap();
        let bad = text.replace(packed, &STANDARD.encode(set(&block, "_ep2", "1")));
        assert!(parse(bad.as_bytes()).is_err());
        assert!(parse(b"version:0.1.1\ndiseases:1").is_err());
    }
}
