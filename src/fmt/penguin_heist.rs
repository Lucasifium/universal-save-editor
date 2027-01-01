//! The Greatest Penguin Heist of All Time `PHSaveMain.sav`: a line of text per value,
//! `@name@value`, with the options among them.

use super::spans::{finish, read, Kind, Span};
use crate::i18n::tx;
use crate::tree::{child, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "The Greatest Penguin Heist of All Time save";
const OWNED_AT: &str = "/Items";
/// The start of the line's name, the group its things are shown in, and what one is called.
const OWNED: [(&str, &str, &str); 3] = [("itemOwned ", tx("Items owned"), "Item"), ("itemAvailable ", tx("Items in the shop"), "Item"), ("clothingOwned ", tx("Clothing owned"), "Clothing")];

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&b'@') && [&b"\n@money@"[..], b"\n@itemOwned "].iter().all(|t| memchr::memmem::find(d, t).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut groups: Vec<(&str, Vec<(i64, Value, Span)>)> = OWNED.iter().map(|o| (o.1, vec![])).collect();
    let (mut view, mut spans, mut owned) = (Map::new(), vec![], Map::new());
    let mut at = 0;
    for line in d.split_inclusive(|b| *b == b'\n') {
        let start = at;
        at += line.len();
        let line = std::str::from_utf8(line).map_err(|_| problem!(Encoding, "this save isn't UTF-8 text"))?.trim_end();
        let Some((name, text)) = line.strip_prefix('@').and_then(|l| l.split_once('@')) else { return Err("a line without a name".into()) };
        let from = start + name.len() + 2;
        let span = |kind| Span { at: vec![from..from + text.len()], lengths: vec![], kind };
        if name == "money" {
            let Some(v) = read(text.as_bytes(), Kind::Number(0, 0)) else { continue };
            let most = i64::from(i32::MAX).max(v.as_i64().unwrap_or(0));
            view.insert("Money".into(), v);
            spans.push(("/Money".into(), span(Kind::Number(0, most))));
            continue;
        }
        let Some((n, number)) = OWNED.iter().enumerate().find_map(|(n, o)| Some((n, name.strip_prefix(o.0)?.parse::<i64>().ok()?))) else { continue };
        // The game writes one line for "nothing", with the number -1.
        if let (Some(v), 0..) = (read(text.as_bytes(), Kind::Tick), number) {
            groups[n].1.push((number, v, span(Kind::Tick)));
        }
    }
    for ((group, mut things), (_, _, one)) in groups.into_iter().zip(OWNED) {
        things.sort_by_key(|t| t.0);
        let mut m = Map::new();
        for (number, v, span) in things {
            let name = format!("{one} {number}");
            if m.insert(name.clone(), v).is_none() {
                spans.push((child(&child(OWNED_AT, group), &name), span));
            }
        }
        if !m.is_empty() {
            owned.insert(group.into(), Value::Object(m));
        }
    }
    view.insert(OWNED_AT[1..].into(), Value::Object(owned));
    if spans.is_empty() {
        return Err(problem!(Missing, "no money or items").into());
    }
    Ok(finish(d, Value::Object(view), spans, KIND))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = "@graph 9@2\n@money@150\n@vSync@1\n@itemOwned 31@0\n@itemOwned 4@1\n@itemAvailable 31@1\n@clothing 2@-1\n@clothingOwned -1@0\n@clothingOwned 12@0\n";

    #[test]
    fn values_change_in_their_own_line() {
        let mut t = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(*t.view, json!({"Money": 150, "Items": {"Items owned": {"Item 4": true, "Item 31": false}, "Items in the shop": {"Item 31": true}, "Clothing owned": {"Clothing 12": false}}}));
        t.set("/Money", 90_000.into()).unwrap();
        t.set("/Items/Items owned/Item 31", true.into()).unwrap();
        t.set("/Items/Clothing owned/Clothing 12", true.into()).unwrap();
        let want = SAVE.replace("@150", "@90000").replace("Owned 31@0", "Owned 31@1").replace("Owned 12@0", "Owned 12@1");
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), want);
        assert!(parse(b"@money@1\nitemOwned").is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("PHSaveMain.sav", SAVE.as_bytes(), 200);
    }
}
