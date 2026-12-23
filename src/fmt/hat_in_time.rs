//! A Hat in Time saves (`*.hat`): two numbers, then Unreal Engine 3 property tags with their names
//! as text. Only whole numbers are changed, so nothing in the file moves. The Switch file holds
//! the save among the game's other files.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::spaced;
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "A Hat in Time save";
const START: usize = 8;
const FIRST: &[u8] = b"\x0D\0\0\0LastPlayTime\0\x0C\0\0\0IntProperty\0";
const MOST_PONS: i64 = 999_999;
const MOST_THINGS: i64 = 999;
/// The badge seller has two more pins to sell on top of the first.
const MOST_PINS: i64 = 2;
const TOKEN: &str = "Hat_Collectible_RouletteToken";

/// Hats by the class the game keeps for each; the names are the ones on screen.
#[rustfmt::skip]
const HATS: [(&str, &str); 6] = [
    ("Hat_Ability_Help", "Kid's Hat"), ("Hat_Ability_Sprint", "Sprint Hat"), ("Hat_Ability_Chemical", "Brewing Hat"),
    ("Hat_Ability_StatueFall", "Ice Hat"), ("Hat_Ability_FoxMask", "Dweller's Mask"), ("Hat_Ability_TimeStop", "Time Stop Hat"),
];

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

/// A property: its type, and where its value starts and ends.
struct Tag<'a> {
    name: &'a str,
    kind: &'a str,
    start: usize,
    end: usize,
}

impl<'a> Reader<'a> {
    fn int(&mut self) -> Option<i32> {
        let b = self.d.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(i32::from_le_bytes(b.try_into().ok()?))
    }
    fn text(&mut self) -> Option<&'a str> {
        let n = usize::try_from(self.int()?).ok()?;
        let end = self.at.checked_add(n)?;
        let s = self.d.get(self.at..end)?;
        self.at = end;
        if s.is_empty() { Some("") } else { std::str::from_utf8(s.strip_suffix(b"\0")?).ok() }
    }
    /// The next property and past it, or `None` at the end of its object.
    fn tag(&mut self) -> Option<Tag<'a>> {
        let name = self.text().filter(|n| !n.is_empty() && *n != "None")?;
        let kind = self.text()?;
        let size = usize::try_from(self.int()?).ok()?;
        self.int()?;
        if kind == "StructProperty" || kind == "ByteProperty" {
            self.text()?;
        }
        // A tick's one byte isn't counted.
        let size = if kind == "BoolProperty" { 1 } else { size };
        let (start, end) = (self.at, self.at.checked_add(size).filter(|e| *e <= self.d.len())?);
        self.at = end;
        Some(Tag { name, kind, start, end })
    }
    fn tags(d: &'a [u8], at: usize) -> impl Iterator<Item = Tag<'a>> {
        let mut r = Reader { d, at };
        std::iter::from_fn(move || r.tag())
    }
}

/// The things in one list of the backpack: the class of each and where its amount is.
fn things<'a>(d: &'a [u8], list: &Tag) -> Vec<(&'a str, Option<usize>)> {
    let mut r = Reader { d: &d[..list.end], at: list.start };
    let mut out = vec![];
    for _ in 0..r.int().unwrap_or(0) {
        match r.text() {
            None => break,
            Some("None") => continue,
            Some(_) => {}
        }
        let (mut class, mut amount) = (None, None);
        while let Some(t) = r.tag() {
            match t.name {
                "BackpackClass" => class = Reader { d, at: t.start }.text().and_then(|c| c.rsplit('.').next()),
                "Amount" if t.kind == "IntProperty" => amount = Some(t.start),
                _ => {}
            }
        }
        out.extend(class.map(|c| (c, amount)));
    }
    out
}

/// Where the properties start. The PC file is the save itself. The Switch file holds the save
/// among the game's other files, after its path.
fn start(d: &[u8]) -> Option<usize> {
    let at = |at: usize| d.get(at..).is_some_and(|d| d.starts_with(FIRST)) && d[at - 4..at] == [0xFF; 4];
    if at(START) {
        return Some(START);
    }
    let path = crate::fmt::find_bytes(d, b"HatinTimeGame/SaveData/")?;
    let found = path + crate::fmt::find_bytes(&d[path..], FIRST)?;
    at(found).then_some(found)
}

/// The Switch file ends with the CRC-32 of everything before it.
fn crc_holds(d: &[u8]) -> bool {
    d.split_last_chunk::<4>().is_some_and(|(body, crc)| super::borderlands::crc32(body).to_le_bytes() == *crc)
}

fn fix_crc(d: &mut Vec<u8>) {
    let Some(at) = d.len().checked_sub(4) else { return };
    let crc = super::borderlands::crc32(&d[..at]).to_le_bytes();
    d[at..].copy_from_slice(&crc);
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Some(first) = start(d) else {
        return Err("not an A Hat in Time save".into());
    };
    let mut b = Builder::new(d);
    let int = |at: usize| Reader { d, at }.int().map_or(0, i64::from);
    let mut pieces: HashMap<&str, bool> = HashMap::new();
    for t in Reader::tags(d, first) {
        match (t.name, t.kind) {
            ("MyEnergyBits", "IntProperty") => {
                b.ranged(&["Progress", "Pons"], t.start, Kind::I32, 0, MOST_PONS.max(int(t.start)));
            }
            ("MyBadgePoints", "IntProperty") => {
                b.ranged(&["Progress", "Yarn"], t.start, Kind::I32, 0, MOST_THINGS.max(int(t.start)));
            }
            ("MyLifeTimeBadgePoints", "IntProperty") => b.info(&["Progress", "Yarn found in all"], int(t.start)),
            ("MyBadgeSlots", "IntProperty") => {
                b.ranged(&["Progress", "Extra badge pins"], t.start, Kind::I32, 0, MOST_PINS.max(int(t.start)));
            }
            ("TimeObjects", "ArrayProperty") => {
                let mut r = Reader { d: &d[..t.end], at: t.start };
                for _ in 0..r.int().unwrap_or(0) {
                    if r.at >= t.end {
                        break;
                    }
                    let (mut id, mut have) = ("", false);
                    while let Some(t) = r.tag() {
                        match t.name {
                            "Id" => id = Reader { d, at: t.start }.text().unwrap_or(""),
                            "Collected" => have = d.get(t.start) == Some(&1),
                            _ => {}
                        }
                    }
                    if !id.is_empty() {
                        pieces.insert(id, have);
                    }
                }
            }
            ("MyBackpack2017", "StructProperty") => {
                for list in Reader::tags(&d[..t.end], t.start).filter(|l| l.kind == "ArrayProperty") {
                    let held = things(d, &list);
                    if list.name == "Hats" {
                        for (class, name) in HATS {
                            b.info(&["Hats", name, "Owned"], if held.iter().any(|(c, _)| *c == class) { "Yes" } else { "No" });
                        }
                    }
                    for (class, amount) in held {
                        match (list.name, amount) {
                            ("Collectibles", Some(at)) if class == TOKEN => {
                                b.ranged(&["Progress", "Rift tokens"], at, Kind::I32, 0, MOST_THINGS.max(int(at)));
                            }
                            ("Collectibles", at) if class.starts_with("Hat_Collectible_Decoration_") => {
                                let name = spaced(&class["Hat_Collectible_Decoration_".len()..]);
                                b.info(&["Decorations", &name, "Count"], at.map_or(1, int));
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
    b.info(&["Progress", "Time pieces and tasks"], pieces.values().filter(|h| **h).count() as i64);
    let sum = if first != START && crc_holds(d) { Checksum::Custom(fix_crc) } else { Checksum::None };
    Ok(b.finish(KIND, sum))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as i32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }
    fn tag(name: &str, kind: &str, of: Option<&str>, value: &[u8]) -> Vec<u8> {
        let size = if kind == "BoolProperty" { 0 } else { value.len() as i32 };
        let of = of.map(text).unwrap_or_default();
        [&text(name)[..], &text(kind), &size.to_le_bytes(), &[0; 4], &of, value].concat()
    }
    fn number(name: &str, n: i32) -> Vec<u8> {
        tag(name, "IntProperty", None, &n.to_le_bytes())
    }

    fn sample() -> Vec<u8> {
        let thing = |class: &str, n: Option<i32>| {
            let class = tag("BackpackClass", "ObjectProperty", None, &text(&format!("hatintimegamecontent.{class}")));
            [text("hatintimegamecontent.Item"), n.map(|n| number("Amount", n)).unwrap_or_default(), class, text("None")].concat()
        };
        let list = |name: &str, all: &[Vec<u8>]| tag(name, "ArrayProperty", None, &[&(all.len() as i32).to_le_bytes()[..], &all.concat()].concat());
        let bag = [
            list("Hats", &[thing("Hat_Ability_Sprint", None)]),
            list("Collectibles", &[text("None"), thing(TOKEN, Some(3)), thing("Hat_Collectible_Decoration_BurgerTop", None)]),
            text("None"),
        ]
        .concat();
        let piece = |id: &str, have: u8| [tag("Id", "StrProperty", None, &text(id)), tag("Collected", "BoolProperty", None, &[have]), text("None")].concat();
        [
            &[1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF][..],
            &number("LastPlayTime", 9),
            &list("TimeObjects", &[piece("chapter1_tutorial", 1), piece("chapter1_boss", 0)]),
            &number("MyBadgePoints", 16),
            &number("MyEnergyBits", 420),
            &number("MyBadgeSlots", 1),
            &tag("MyBackpack2017", "StructProperty", Some("BackpackInfo2017"), &bag),
            &text("None"),
        ]
        .concat()
    }

    #[test]
    fn reads_and_writes_what_hat_kid_carries() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Progress"]["Rift tokens"], 3);
        assert_eq!(doc.view["Progress"]["Time pieces and tasks"], 1);
        assert_eq!(doc.view["Hats"]["Sprint Hat"]["Owned"], "Yes");
        assert_eq!(doc.view["Hats"]["Ice Hat"]["Owned"], "No");
        assert_eq!(doc.view["Decorations"]["Burger Top"]["Count"], 1);
        for (ptr, n) in [("Pons", 5000), ("Yarn", 40), ("Rift tokens", 25), ("Extra badge pins", 2)] {
            doc.set(&format!("/Progress/{ptr}"), n.into()).unwrap();
        }
        assert!(doc.set("/Progress/Extra badge pins", 3.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view["Progress"], doc.view["Progress"]);
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = sample();
        for cut in 0..d.len() {
            let _ = parse(&d[..cut]);
        }
        for at in 0..d.len() {
            let mut bad = d.clone();
            bad[at] ^= 0xFF;
            let _ = parse(&bad);
        }
    }

    #[test]
    #[ignore = "reads public saves named in HAT_SAVES"]
    fn real_saves() {
        for p in std::env::var("HAT_SAVES").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let d = std::fs::read(p).unwrap();
            let doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            println!("{}", doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
