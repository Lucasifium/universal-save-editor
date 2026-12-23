//! City of Gangsters, `savedata.sim` in `savedata.sim.zip`: the game's own text form, one name
//! and its value after the other, with a space more on each line that lies deeper. Every person,
//! vehicle and building stands on its own in `entityman`, and says which outfit it belongs to.
//! Cash and goods are kept by them, not by the outfit.

use super::text_values::TextValues;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "City of Gangsters save";

const ENTITIES: &[u8] = b"\n entityman {";
const PLAYERS: &[u8] = b"\n players {";
const ENTITY: &[u8] = b"\n   {\n    tmpl ";
const MOST: i64 = i32::MAX as i64;

fn find(d: &[u8], within: Range<usize>, what: &[u8]) -> Option<usize> {
    memchr::memmem::find(d.get(within.clone())?, what).map(|p| p + within.start)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"{\n ") && find(d, 0..d.len(), PLAYERS).is_some() && find(d, 0..d.len(), ENTITIES).is_some()
}

/// Up to the next name at the top of the save.
fn part(d: &[u8], name: &[u8]) -> Option<Range<usize>> {
    let from = find(d, 0..d.len(), name)? + name.len();
    let end = memchr::memmem::find_iter(&d[from..], b"\n ").map(|p| p + from).find(|p| d.get(p + 2).is_some_and(|c| *c != b' '));
    Some(from..end.unwrap_or(d.len()))
}

/// The word after `before`, up to a space, a line or a bracket.
fn word(d: &[u8], within: Range<usize>, before: &str) -> Option<Range<usize>> {
    let from = find(d, within.clone(), before.as_bytes())? + before.len();
    let size = d[from..within.end].iter().position(|c| b" \n})]".contains(c))?;
    Some(from..from + size)
}

fn text(d: &[u8], at: Range<usize>) -> Option<&str> {
    std::str::from_utf8(d.get(at)?).ok()
}

/// A name of a person: in quotes when it is not plain.
fn person<'a>(d: &'a [u8], within: Range<usize>, field: &str) -> Option<&'a str> {
    let from = find(d, within.clone(), format!("\n      {field} ").as_bytes())? + 8 + field.len();
    let line = memchr::memchr(b'\n', &d[from..within.end])?;
    text(d, from..from + line).map(|t| t.trim_end_matches(['}', ']']).trim_matches('"'))
}

/// `com-small-store-two` is "Small store two", `canadian-whiskey` is "Canadian whiskey".
fn spoken(id: &str) -> String {
    let id = ["com-", "res-", "ind-", "weapon-"].iter().find_map(|p| id.strip_prefix(p)).unwrap_or(id).replace('-', " ");
    let mut rest = id.chars();
    rest.next().into_iter().flat_map(char::to_uppercase).chain(rest).collect()
}

/// The outfit of the player: the only one of the first type.
fn outfit(d: &[u8]) -> Option<&str> {
    let all = part(d, PLAYERS)?;
    let mut mine = memchr::memmem::find_iter(&d[all.clone()], b"\n     type 1\n").map(|p| p + all.start);
    let at = mine.next().filter(|_| mine.next().is_none())?;
    // Outfits start with a bracket of their own; the number stands close to the type.
    let start = memchr::memmem::rfind(&d[all.start..at], b"\n    {\n")? + all.start;
    let end = find(d, at..all.end, b"\n    {\n").unwrap_or(all.end);
    text(d, word(d, start..end, "\n     pid ")?)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The player's outfit was not found in this save";
    let me = outfit(d).ok_or(bad)?;
    let all = part(d, ENTITIES).ok_or(bad)?;
    let mut t = TextValues::new(d);
    let starts: Vec<usize> = memchr::memmem::find_iter(&d[all.clone()], ENTITY).map(|p| p + all.start).collect();
    let (mut places, mut goods, mut crew, mut cars) = (0, 0, 0, 0);
    for (n, start) in starts.iter().enumerate() {
        let one = *start..starts.get(n + 1).copied().unwrap_or(all.end);
        let owner = ["\n      pid ", "controlled {pid "].iter().find_map(|b| word(d, one.clone(), b));
        if owner.and_then(|o| text(d, o)) != Some(me) {
            continue;
        }
        let kind = text(d, start + ENTITY.len()..one.end).and_then(|k| k.lines().next()).unwrap_or_default();
        if kind.starts_with("person") {
            crew += 1;
            let row = crew.to_string();
            let name = ["first", "last"].map(|f| person(d, one.clone(), f).unwrap_or_default()).join(" ");
            t.show(&["Crew", &row, "Name"], name);
            for (label, before) in [("Actions left", "\n      actionsLeft "), ("Moves left", "\n      movesLeft ")] {
                t.whole(&["Crew", &row, label], word(d, one.clone(), before), 0, MOST);
            }
        }
        let name = if kind.starts_with("vehicle") {
            cars += 1;
            format!("{} {cars}", spoken(kind.strip_prefix("vehicle-").unwrap_or(kind)))
        } else if word(d, one.clone(), "\n      safehouse ").and_then(|w| text(d, w)) == Some(me) {
            "Safehouse".into()
        } else {
            spoken(kind)
        };
        // What a place does and stores, each in a bracket of its own, with its fields in any order.
        let Some(from) = find(d, one.clone(), b" slotData [") else { continue };
        let modules: Vec<usize> = memchr::memmem::find_iter(&d[from..one.end], b"{\n        ").map(|p| p + from).collect();
        for (n, from) in modules.iter().enumerate() {
            let store = *from..modules.get(n + 1).copied().unwrap_or(one.end);
            if find(d, store.clone(), b"\n        \"#type\" Sim.Modules.InventoryModuleData\n").is_none() {
                continue;
            }
            places += 1;
            t.show(&["Places", &places.to_string(), "Place"], name.clone());
            t.whole(&["Places", &places.to_string(), "Cash"], word(d, store.clone(), "\n        money {cash "), 0, MOST);
            let Some(list) = find(d, store.clone(), b"\n        contents [") else { continue };
            let end = memchr::memchr(b']', &d[list..store.end]).map_or(store.end, |p| p + list);
            for at in memchr::memmem::find_iter(&d[list..end], b"{qty ").map(|p| p + list) {
                let item = at..memchr::memchr(b'}', &d[at..end]).map_or(end, |p| p + at + 1);
                let Some(id) = word(d, item.clone(), " id ").and_then(|w| text(d, w)) else { continue };
                goods += 1;
                let row = goods.to_string();
                t.show(&["Goods", &row, "Item"], spoken(id));
                t.show(&["Goods", &row, "Place"], name.clone());
                t.whole(&["Goods", &row, "Amount"], word(d, item, "{qty "), 0, MOST);
            }
        }
    }
    if places == 0 {
        return Err(bad.into());
    }
    Ok(t.finish(KIND).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAVE: &str = r##"{
 entityman {
  count 4
  entities [{
    tmpl deco-rocks
    data {
     model {}}}
   {
    tmpl vehicle-car
    data {
     modules {
      slotData [{
        id inventory-vehicle-car
        "#type" Sim.Modules.InventoryModuleData
        contents [{qty 1 id weapon-bat} {qty 50 id canadian-whiskey}]
        money {cash 100}}]}
     mobile {
      pid PID_1
      health 100}}}
   {
    tmpl vehicle-car
    data {
     modules {
      slotData [{
        id inventory-vehicle-car
        "#type" Sim.Modules.InventoryModuleData
        contents []
        money {cash 77}}]}
     mobile {
      pid PID_12}}}
   {
    tmpl person-base
    data {
     person {
      first Joe
      last "Bloggs Ü"
      famId 43}
     agent {
      pid PID_1
      actionsLeft 2
      movesLeft 3}}}
   {
    tmpl com-small-store-two
    data {
     building {
      safehouse PID_1
      controlled {pid PID_1}}
     modules {
      slotData [{
        money {cash 250}
        contents [{qty 8 id grape-juice}]
        "#type" Sim.Modules.InventoryModuleData
        id inventory-basement-small}
       #null]}}}]}
 players {
  data {
   players [{
     rng 1}
    {
     pid PID_1
     type 1
     social {}}
    {
     pid PID_2
     type 5}]}}}
"##;

    #[test]
    fn cash_and_goods_of_the_player() {
        assert!(looks(SAVE.as_bytes()));
        let mut t = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(t.view["Crew"], json!({"1": {"Name": "Joe Bloggs Ü", "Actions left": 2, "Moves left": 3}}));
        assert_eq!(t.view["Places"], json!({"1": {"Place": "Car 1", "Cash": 100}, "2": {"Place": "Safehouse", "Cash": 250}}));
        assert_eq!(t.view["Goods"]["2"], json!({"Item": "Canadian whiskey", "Place": "Car 1", "Amount": 50}));
        assert_eq!(t.view["Goods"]["3"], json!({"Item": "Grape juice", "Place": "Safehouse", "Amount": 8}));
        assert_eq!(t.to_bytes().unwrap(), SAVE.as_bytes());
        t.set("/Places/2/Cash", json!(12_000)).unwrap();
        t.set("/Goods/1/Amount", json!(30)).unwrap();
        let new = SAVE.replace("cash 250", "cash 12000").replace("qty 1 id", "qty 30 id");
        assert_eq!(String::from_utf8(t.to_bytes().unwrap()).unwrap(), new);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
