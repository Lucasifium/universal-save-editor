//! Dracula: Origin, `save_<number>.jpg`: a picture of the scene, and behind it the save. That part
//! starts and ends with a sign and holds one zlib stream. In the stream, the values of the quest
//! scripts are listed by name; the bag is among them, one name, count and mark for every slot.

use super::bytes::{size16_at, size_at, u32_at};
use super::carried;
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Dracula: Origin save";
const PICTURE: &[u8] = b"\xFF\xD8\xFF";
const SIGN: &[u8] = b"\x04\xDE\x70\x9A";
/// Sign, two empty words and a one, then the packed and unpacked sizes.
const HEAD: usize = 21;
/// The sign again, where the save starts, the sign.
const TAIL: usize = 12;
const MOST: usize = 64 << 20;
const BAG: &str = "data.data_items.inventory.db.";
const EMPTY: &str = "none";
const TEXT: u32 = 2;
const NUMBER: u32 = 4;
const LONGEST: usize = 300;

/// The items the public saves hold, with a name where the game's own is not clear.
const ITEMS: &[(&str, &str)] = &[
    ("angel_1", ""), ("angel_2", ""), ("angel_3", ""), ("angel_4", ""), ("angel_5", ""), ("angel_6", ""), ("arrow", ""),
    ("bag_coptes", "Coptic bag"), ("bag_gold", "Bag of gold"), ("big_pyramid1", "Big pyramid 1"), ("big_pyramid2", "Big pyramid 2"),
    ("black_clothe", "Black clothes"), ("black_key", ""), ("calice", "Chalice"), ("cane", ""), ("chisel", ""), ("crucifix", ""), ("deben", ""),
    ("demon_1", ""), ("disc_sun", "Sun disc"), ("evil_key", ""), ("flask", ""), ("flask_water", "Flask of water"), ("garlic", ""), ("hammer", ""),
    ("head_pike", "Pike head"), ("henou", ""), ("holy_water", ""), ("host", ""), ("housefly", ""), ("ironbar", "Iron bar"), ("ironbar3", "Iron bar 3"),
    ("item_measure", "Measure"), ("jam", ""), ("key2", "Key 2"), ("key4", "Key 4"), ("killer_drac", ""), ("knife", ""), ("knife_2", ""),
    ("lantern4", "Lantern"), ("letter_suleyman", "Suleyman's letter"), ("list", ""), ("matches", ""), ("metre", ""), ("middle_pyramid1", "Middle pyramid 1"),
    ("middle_pyramid2", "Middle pyramid 2"), ("middle_pyramid3", "Middle pyramid 3"), ("mirror_break", "Broken mirror"), ("monk_clothe", "Monk's clothes"),
    ("nails", ""), ("necklace", ""), ("necklace_2", ""), ("paper_code1", "Paper with code 1"), ("paper_code2", "Paper with code 2"), ("papyrus2", "Papyrus 2"),
    ("pickaxe", ""), ("pike", ""), ("pincers2", "Pincers 2"), ("pincers3", "Pincers 3"), ("plants", ""), ("saw", ""), ("scale", ""),
    ("shovel_lantern_light", "Shovel with lit lantern"), ("small_pyramid1", "Small pyramid 1"), ("small_pyramid2", "Small pyramid 2"),
    ("small_pyramid3", "Small pyramid 3"), ("small_wood", ""), ("sphinx", ""), ("spoon", ""), ("stewpan", ""), ("stilet", "Stiletto"),
    ("string2", "String"), ("torch_light", "Lit torch"), ("vase", ""), ("white_clothes", ""),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(PICTURE) && d.ends_with(SIGN) && start(d).is_some()
}

fn start(d: &[u8]) -> Option<usize> {
    let tail = d.len().checked_sub(TAIL)?;
    let start = size_at(d, tail + 4).filter(|s| *s + HEAD <= tail)?;
    (d[start..].starts_with(SIGN) && d[tail..].starts_with(SIGN)).then_some(start)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let from = start(d)?;
    super::zlib::unzlib(&d[from + HEAD..d.len() - TAIL], size_at(d, from + 17).filter(|n| *n <= MOST)?)
}

fn put_back(old: &[u8], new: &[u8]) -> Vec<u8> {
    let Some(from) = start(old) else { return old.to_vec() };
    let packed = super::zlib::zlib(new, 6);
    [&old[..from + 13], &(packed.len() as u32).to_le_bytes(), &(new.len() as u32).to_le_bytes(), &packed, &old[old.len() - TAIL..]].concat()
}

struct Entry<'a> {
    name: &'a str,
    text: Option<&'a str>,
    value: usize,
    end: usize,
}

fn entry(d: &[u8], at: usize) -> Option<Entry<'_>> {
    let name_end = at + 4 + size_at(d, at).filter(|n| (1..LONGEST).contains(n))?;
    let name = std::str::from_utf8(d.get(at + 4..name_end)?).ok()?;
    let value = name_end + 4;
    match u32_at(d, name_end)? {
        TEXT => {
            let end = value + 2 + size16_at(d, value)?;
            Some(Entry { name, text: std::str::from_utf8(d.get(value + 2..end)?).ok(), value, end })
        }
        NUMBER => d.get(value..value + 4).map(|_| Entry { name, text: None, value, end: value + 4 }),
        _ => None,
    }
}

/// Where the list of values starts, and how many it has: the number stands before the first one.
fn list(d: &[u8]) -> Option<(usize, usize)> {
    let known = memchr::memmem::find(d, BAG.as_bytes())?.checked_sub(4)?;
    // From the bag back to the first value: a value ends where the next one starts.
    let mut first = known;
    while let Some(before) = (first.saturating_sub(2 * LONGEST)..first.saturating_sub(8)).rev().find(|a| entry(d, *a).is_some_and(|e| e.end == first)) {
        first = before;
    }
    let count = size_at(d, first.checked_sub(4)?)?;
    (count < 100_000).then_some((first, count))
}

fn entries(d: &[u8]) -> Option<Vec<Entry<'_>>> {
    let (mut at, count) = list(d)?;
    let mut out = vec![];
    for _ in 0..count {
        let e = entry(d, at)?;
        at = e.end;
        out.push(e);
    }
    Some(out)
}

/// The slot number and item of every slot.
fn bag(d: &[u8]) -> Option<Vec<(usize, String)>> {
    let slot = |e: &Entry| Some((e.name.strip_prefix(BAG)?.strip_prefix("item.")?.parse::<u16>().ok()?.into(), e.text?.to_string()));
    Some(entries(d)?.iter().filter_map(slot).collect())
}

fn shown(name: &str, given: &str) -> String {
    if !given.is_empty() {
        return given.into();
    }
    let text = name.replace('_', " ");
    text[..1].to_uppercase() + &text[1..]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack(d).ok_or(problem!(CutOff))?;
    let bag = bag(&inner).ok_or(problem!(Missing, "the inventory was not found in this save"))?;
    let mut b = Builder::new(&inner);
    for (name, given) in ITEMS {
        carried::offer(&mut b, &shown(name, given), bag.iter().any(|s| s.1 == *name), name.to_string());
    }
    b.inside(d, put_back);
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

fn text(name: &str, text: &str) -> Vec<u8> {
    [&(name.len() as u32).to_le_bytes()[..], name.as_bytes(), &TEXT.to_le_bytes(), &(text.len() as u16).to_le_bytes(), text.as_bytes()].concat()
}

fn number(name: &str, v: f32) -> Vec<u8> {
    [&(name.len() as u32).to_le_bytes()[..], name.as_bytes(), &NUMBER.to_le_bytes(), &v.to_le_bytes()].concat()
}

fn carry(d: &mut Vec<u8>, picks: &[(Arc<str>, String)]) -> Result<(), String> {
    const LOST: &str = "the inventory is missing";
    for (item, place) in picks {
        let bag = bag(d).ok_or(LOST)?;
        let (slot, name, count) = if place == carried::CARRIED {
            let free = bag.iter().find(|s| s.1 == EMPTY).map(|s| s.0);
            (free.unwrap_or(bag.iter().map(|s| s.0).max().unwrap_or(0) + 1), &**item, 1.0)
        } else {
            (bag.iter().find(|s| s.1 == **item).ok_or(LOST)?.0, EMPTY, 0.0)
        };
        let (first, all) = list(d).ok_or(LOST)?;
        let mut added = 0;
        for (part, new) in [("item.", None), ("count.", Some(count)), ("new.", Some(count))] {
            let key = format!("{BAG}{part}{slot}");
            let new = new.map_or_else(|| text(&key, name), |v| number(&key, v));
            let entries = entries(d).ok_or(LOST)?;
            let span = match entries.iter().find(|e| e.name == key) {
                Some(e) => e.value - 8 - key.len()..e.end,
                None => {
                    added += 1;
                    let group = format!("{BAG}{part}");
                    let last = entries.iter().rev().find(|e| e.name.starts_with(&group)).ok_or(LOST)?.end;
                    last..last
                }
            };
            d.splice(span, new);
        }
        super::bytes::put32(d, first - 4, (all + added) as u32);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let list = [
            number("quest.debug", 0.0),
            text(&format!("{BAG}item.1"), "matches"),
            text(&format!("{BAG}item.2"), EMPTY),
            number(&format!("{BAG}count.1"), 1.0),
            number(&format!("{BAG}count.2"), 0.0),
            number(&format!("{BAG}new.1"), 1.0),
            number(&format!("{BAG}new.2"), 0.0),
            number("data.data_reports.stack.sp", 0.0),
        ];
        let inner = [&[0; 900][..], &(list.len() as u32).to_le_bytes(), &list.concat(), b"\x62\x20\0\0NXUSTREAM"].concat();
        let picture = [PICTURE, &[7; 60], b"\xFF\xD9"].concat();
        let head = [SIGN, &[0; 8], &[1], &[0; 8]].concat();
        let tail = [SIGN, &(picture.len() as u32).to_le_bytes(), SIGN].concat();
        put_back(&[picture, head, tail].concat(), &inner)
    }

    #[test]
    fn items_change() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Inventory"]["Matches"]["Where"], carried::CARRIED);
        for item in ["Hammer", "Garlic", "Chalice"] {
            doc.set(&format!("/Inventory/{item}/Where"), carried::CARRIED.into()).unwrap();
        }
        doc.set("/Inventory/Matches/Where", carried::AWAY.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        let inner = unpack(&out).unwrap();
        assert!(inner.ends_with(b"\x62\x20\0\0NXUSTREAM"));
        assert_eq!(entries(&inner).unwrap().last().unwrap().name, "data.data_reports.stack.sp");
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
