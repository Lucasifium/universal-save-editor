//! Pathologic 2 saves: `Simulation.xml.gz`, the XML list of every object in the game, packed with
//! gzip (opened before this is asked). The player is the object named `Player`; what he carries are objects of their own that
//! name him as their storage. Conditions and stacks each state their highest number.

use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::ops::Range;

pub const KIND: &str = "Pathologic 2 save";

const CONDITIONS: [&str; 8] = ["Health", "Immunity", "Infection", "Hunger", "Thirst", "Fatigue", "Stamina", "Reputation"];
const START: &[u8] = b"\n\t\t<Entity>";
const END: &[u8] = b"\n\t\t</Entity>";

/// The text of a tag in one object, as a place in the whole file.
fn tag(d: &[u8], within: &Range<usize>, name: &str) -> Option<Range<usize>> {
    let at = between(&d[within.clone()], 0, &format!("<{name}>"), b'<')?;
    Some(within.start + at.start..within.start + at.end)
}

fn text<'a>(d: &'a [u8], within: &Range<usize>, name: &str) -> Option<&'a str> {
    std::str::from_utf8(&d[tag(d, within, name)?]).ok().map(str::trim)
}

fn objects(d: &[u8]) -> Vec<Range<usize>> {
    let (mut out, mut at) = (vec![], 0);
    while let Some(from) = super::find_bytes(&d[at..], START).map(|i| at + i + START.len()) {
        let Some(to) = super::find_bytes(&d[from..], END).map(|i| from + i) else { break };
        out.push(from..to);
        at = to;
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"<Document>") && super::find_bytes(&d[..d.len().min(64)], b"<Simulation>").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not a Pathologic 2 save").into());
    }
    let all = objects(d);
    let player = all.iter().find(|o| text(d, o, "Name") == Some("Player")).ok_or(problem!(NoPlayer, "This Pathologic 2 save has no player"))?;
    let id = text(d, player, "Id").unwrap_or_default();
    let mut t = TextValues::new(d);
    for name in CONDITIONS {
        let Some(at) = super::find_bytes(&d[player.clone()], format!("<Name>{name}</Name>").as_bytes()) else { continue };
        let from = player.start + at;
        let Some(end) = super::find_bytes(&d[from..player.end], b"</Item>") else { continue };
        let one = from..from + end;
        let limit = |name| text(d, &one, name).and_then(|t| t.parse::<f64>().ok());
        if let (Some(low), Some(high)) = (limit("MinValue"), limit("MaxValue")) {
            t.decimal(&["Condition", name], tag(d, &one, "Value"), low, high, 7);
        }
    }
    let storage = format!("<Storage>\n\t\t\t\t\t\t\t<Id>{id}</Id>");
    let mut seen: HashMap<String, usize> = HashMap::new();
    for o in all.iter().filter(|_| !id.is_empty()) {
        let body = &d[o.clone()];
        // The line ends are Windows' or Unix's, depending on the platform.
        let owner = tag(d, o, "StorableData").is_some() && (super::find_bytes(body, storage.as_bytes()).is_some() || super::find_bytes(body, storage.replace('\n', "\r\n").as_bytes()).is_some());
        let Some(name) = text(d, o, "Name").filter(|_| owner) else { continue };
        let name = name.trim_end_matches("_Entity").replace('_', " ");
        let (count, most) = (tag(d, o, "Count"), text(d, o, "Max").and_then(|m| m.parse().ok()).unwrap_or(1));
        if name == "PlayerHands" {
            continue;
        }
        if name == "Money" && !seen.contains_key("Money") {
            seen.insert(name, 1);
            t.whole(&["Condition", "Money"], count, 1, most);
            continue;
        }
        let n = seen.entry(name.clone()).or_default();
        *n += 1;
        let label = if *n > 1 { format!("{name} ({n})") } else { name };
        t.whole(&["Items", &label], count, 1, most);
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let condition = |name: &str, v: &str, most: &str| format!("\t\t\t\t\t\t<Item type=\"FloatParameter\">\n\t\t\t\t\t\t\t<Name>{name}</Name>\n\t\t\t\t\t\t\t<Value>{v}</Value>\n\t\t\t\t\t\t\t<MinValue>0</MinValue>\n\t\t\t\t\t\t\t<MaxValue>{most}</MaxValue>\n\t\t\t\t\t\t</Item>\n");
        let item = |name: &str, owner: &str, n: u32, most: u32| format!("\t\t<Entity>\n\t\t\t<Id>i-{name}</Id>\n\t\t\t<Name>{name}_Entity</Name>\n\t\t\t<Components>\n\t\t\t\t<Item type=\"StorableComponent\">\n\t\t\t\t\t<StorableData>\n\t\t\t\t\t\t<Storage>\n\t\t\t\t\t\t\t<Id>{owner}</Id>\n\t\t\t\t\t\t</Storage>\n\t\t\t\t\t</StorableData>\n\t\t\t\t\t<Count>{n}</Count>\n\t\t\t\t\t<Max>{most}</Max>\n\t\t\t\t</Item>\n\t\t\t</Components>\n\t\t</Entity>\n");
        let player = format!("\t\t<Entity>\n\t\t\t<Id>p-1</Id>\n\t\t\t<Name>Player</Name>\n\t\t\t<Components>\n{}{}\t\t\t</Components>\n\t\t</Entity>\n", condition("Health", "0.7181433", "0.9"), condition("Hunger", "0.5", "1"));
        let text = ["<Document>\n\t<Simulation>\n", &item("Water_Bottle", "p-1", 4, 10), &item("Money", "shop", 7, 1_000_000), &player, &item("Money", "p-1", 1787, 1_000_000), &item("Needle", "p-1", 6, 20), "\t</Simulation>\n</Document>\n"].concat();
        text.into_bytes()
    }

    #[test]
    fn the_player_and_his_things_open() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Condition"]["Money"], 1787);
        assert_eq!(doc.view["Items"]["Water Bottle"], 4);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Condition/Health", crate::tree::num(0.95)).is_err());
        assert!(doc.set("/Items/Needle", 21.into()).is_err());
        doc.set("/Condition/Health", crate::tree::num(0.9)).unwrap();
        doc.set("/Condition/Money", 99_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert!(!looks(b"<Document>\n\t<Info>\n"));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
