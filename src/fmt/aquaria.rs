//! Aquaria saves (`save-<number>.aqs`): XML tags without a root, packed with zlib. By the time it
//! gets here it is unpacked. Lists of numbers are written into one attribute each.

use super::text_values::{between, quoted, TextValues};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Aquaria save";
/// The game holds at most this many of an ingredient.
const MOST: i64 = 8;

/// The `StartData` tag, which holds everything about Naija.
fn start(d: &[u8]) -> Option<Range<usize>> {
    between(d, 0, "<StartData ", b'>')
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"<Version ") && start(d).is_some_and(|t| quoted(d, &t, "naijaModel").is_some())
}

/// Every word of an attribute.
fn words(d: &[u8], range: Range<usize>) -> Vec<Range<usize>> {
    let (mut out, mut from) = (vec![], range.start);
    for at in range.start..=range.end {
        if at == range.end || d[at] == b' ' {
            if from < at {
                out.push(from..at);
            }
            from = at + 1;
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let tag = start(d).ok_or(problem!(NoPlayer, "This Aquaria save has no player in it"))?;
    let word = |r: Range<usize>| String::from_utf8_lossy(&d[r]).into_owned();
    let number = |r: Range<usize>| word(r).parse::<i64>().ok();
    let get = |name: &str| quoted(d, &tag, name);

    let mut t = TextValues::new(d);
    t.whole(&["Naija", "Maximum health"], get("h"), 5, 10);
    if let Some(s) = get("seconds").and_then(|r| word(r).parse::<f64>().ok()) {
        t.show(&["Naija", "Hours played"], (s / 360.0).round() / 10.0);
    }
    // Newer versions write the ingredients by name as well, and read only those.
    if let Some(list) = get("ingrNames") {
        for pair in words(d, list).chunks_exact(2) {
            t.whole(&["Ingredients", &word(pair[0].clone())], Some(pair[1].clone()), 1, MOST);
        }
    } else if let Some(list) = get("ingr") {
        let mut pairs: Vec<_> = words(d, list).chunks_exact(2).filter_map(|p| Some((number(p[0].clone())?, p[1].clone()))).collect();
        pairs.sort_by_key(|p| p.0);
        for (id, amount) in pairs {
            t.whole(&["Ingredients", &format!("#{}", id + 1)], Some(amount), 1, MOST);
        }
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "<Version major=\"1\" minor=\"1\" revision=\"1\" />\r\n<StartData x=\"3006\" scene=\"finalboss\" exp=\"378\" h=\"7\" naijaModel=\"Naija\" seconds=\"32462\" songs=\"1 4 \" ingr=\"51 5 0 1 67 8 \" rec=\"0 1 \" />";

    #[test]
    fn health_and_ingredients() {
        let d = SAVE.as_bytes();
        assert!(looks(d));
        let mut doc = parse(d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Ingredients/#1", 9.into()).is_err());
        doc.set("/Ingredients/#1", 8.into()).unwrap();
        doc.set("/Naija/Maximum health", 10.into()).unwrap();
        let want = SAVE.replace("h=\"7\"", "h=\"10\"").replace(" 0 1 67", " 0 8 67");
        assert_eq!(String::from_utf8(doc.to_bytes().unwrap()).unwrap(), want);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
