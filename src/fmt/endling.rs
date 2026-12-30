//! Endling: Extinction is Forever (`ProgressionData.sav`): an Unreal save whose only value is
//! one text with the JSON of the whole game.

use super::text_values::TextValues;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use memchr::memmem::find;
use std::ops::Range;

pub const KIND: &str = "Endling save";
const HEAD: &[u8] = b"\x10\0\0\0ProgressionData\0\x0c\0\0\0StrProperty\0";
const START: &[u8] = b"{\"SaveType\": \"ProgressionData\",";

/// Where the text is. In front stand the size, four zeros, a zero, and the text's length, which
/// counts the zero behind it.
fn text(d: &[u8]) -> Option<Range<usize>> {
    if !d.starts_with(b"GVAS") {
        return None;
    }
    let at = find(&d[..d.len().min(4096)], HEAD)? + HEAD.len();
    // This version of the engine writes one more byte in front of the length.
    let from = at + find(d.get(at..at + 64)?, START)?;
    let n = super::bytes::u32_at(d, from - 4)? as usize;
    let end = from.checked_add(n)?.checked_sub(1)?;
    (n > 1 && super::bytes::u32_at(d, at)? as usize == n + 4 && d.get(end) == Some(&0)).then_some(from..end)
}

fn put(file: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((at, r)) = find(file, HEAD).map(|p| p + HEAD.len()).zip(text(file)) else { return vec![] };
    let n = inner.len() as u32 + 1;
    let mut out = file[..at].to_vec();
    out.extend((n + 4).to_le_bytes());
    out.extend(&file[at + 4..r.start - 4]);
    out.extend(n.to_le_bytes());
    out.extend(inner);
    out.extend(&file[r.end..]);
    out
}

pub fn looks(d: &[u8]) -> bool {
    text(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = &d[text(d).ok_or("not a save of this game")?];
    let mut t = TextValues::new(raw);
    t.inside(d, put);
    let value = |name: &str| {
        let from = find(raw, format!("\"{name}\": ").as_bytes())? + name.len() + 4;
        Some(from..from + raw[from..].iter().position(|b| matches!(b, b',' | b'}' | b']'))?)
    };
    t.whole(&[tx("Day")], value("CurrentDay"), 0, -1);
    t.whole(&[tx("Hunger of the cubs")], value("CubsHunger"), 0, 100);
    // The highest in public saves.
    for (label, name, most) in [
        (tx("Food eaten"), "ResultsSheets_FoodEaten", 58),
        (tx("Scents followed"), "ResultsSheets_ScentsCompleted", 21),
        (tx("Skills learned by the cubs"), "ResultsSheets_CubSkillsLearned", 4),
        (tx("Shelters reached"), "ResultsSheets_SheltersReached", 4),
        (tx("Fights"), "ResultsSheets_Fights", 3),
        (tx("Traps set off"), "ResultsSheets_TrapsActivated", 1),
    ] {
        t.whole(&["Results", label], value(name), 0, most);
    }
    Ok(t.finish(KIND).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save() -> Vec<u8> {
        let json = br#"{"SaveType": "ProgressionData","ProgressionDataVersion": "0.17.19","CurrentDay": 23,"CubsHunger": 81,"CubsPreviousHunger": -1,"CustomIntVariables": [{"ResultsSheets_FoodEaten": 58},{"ResultsSheets_Fights": 3}]}"#;
        let n = json.len() as u32 + 1;
        let end = b"\0\x05\0\0\0None\0\0\0\0\0";
        [b"GVAS\x02\0\0\0", HEAD, &(n + 4).to_le_bytes(), &[0; 5], &n.to_le_bytes(), json, end].concat()
    }

    #[test]
    fn the_text_grows_inside_the_save() {
        let d = save();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view, json!({"Day": 23, "Hunger of the cubs": 81, "Results": {"Food eaten": 58, "Fights": 3}}));
        assert!(!t.editable.contains_key("/Day"));
        assert!(t.set("/Hunger of the cubs", 101.into()).is_err());
        t.set("/Hunger of the cubs", 100.into()).unwrap();
        t.set("/Results/Fights", 2.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() + 1);
        assert_eq!(parse(&out).unwrap().view["Results"], json!({"Food eaten": 58, "Fights": 2}));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("ProgressionData.sav", &save(), 100);
    }
}
