//! Afterimage saves (`GameSave<n>.aisav`): every property has a number, listed with its name in a
//! table, and each character then has a run of properties, each a number, some text or a packed
//! Lua table. The front of the file holds a short copy for the list of saves.

use crate::tree::{Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use super::bytes::size_at;

pub const KIND: &str = "Afterimage save";

/// The highest whole number a 32-bit float holds exactly.
const WHOLE: i64 = 1 << 24;
const LUA_TABLE: [u8; 3] = [0xE1, 0x01, 0x8B];

const STATS: [(&str, &str, i64); 7] = [
    ("prop_item_coin", "Coins", WHOLE),
    ("prop_status_hp_max", "Maximum health", WHOLE),
    ("prop_status_mp_max", "Maximum mana", WHOLE),
    ("prop_status_atk", "Attack", WHOLE),
    ("prop_status_magatk", "Magic attack", WHOLE),
    ("prop_status_def", "Defence", WHOLE),
    ("prop_status_level", "Level", 0),
];
const BAG: [(&str, &str); 4] = [("Potion_", "Potions"), ("Cook_", "Ingredients"), ("Food_", "Food"), ("Trade_", "Trade goods")];

#[derive(Clone, Debug)]
enum Leaf {
    /// A 32-bit float, at every one of these places.
    Number(Vec<usize>, i64),
    /// How many of an item: which packed table, and the bytes there from the type on.
    Stack(usize, Range<usize>),
}

/// A packed Lua table: where it is in the file (its length first), and its bytes unpacked.
#[derive(Clone, Debug)]
struct Table {
    at: Range<usize>,
    lua: Vec<u8>,
    packed: bool,
}

#[derive(Clone, Debug)]
struct Afterimage {
    data: Arc<Vec<u8>>,
    leaves: Vec<Leaf>,
    tables: Vec<Table>,
}

/// Text as the file keeps it: the length in bytes, then UTF-16.
fn text_bytes(s: &str) -> Vec<u8> {
    let b: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
    [&(b.len() as u32).to_le_bytes()[..], &b].concat()
}

/// The number the last table of names gives this property.
fn number_of(d: &[u8], name: &str) -> Option<usize> {
    let at = memchr::memmem::rfind(d, &text_bytes(name))?;
    let id = size_at(d, at.checked_sub(8)?)?;
    (id < 0x1000 && size_at(d, at - 4)? == 0).then_some(id)
}

/// The properties from here on: their number, and where the type byte is.
fn properties(d: &[u8], mut at: usize) -> HashMap<usize, usize> {
    let mut found = HashMap::new();
    while let (Some(id), Some(0), Some(kind)) = (size_at(d, at), size_at(d, at + 4), d.get(at + 8)) {
        let len = match kind {
            0 => 4,
            1 | 2 => match size_at(d, at + 9) {
                Some(n) if n < 1 << 30 => n + 4,
                _ => break,
            },
            _ => break,
        };
        if id >= 0x1000 || d.len() - at < 9 + len || found.insert(id, at + 8).is_some() {
            break;
        }
        at += 9 + len;
    }
    found
}

fn unpack(b: &[u8]) -> Option<(Vec<u8>, bool)> {
    let packed = b.starts_with(&[0xFF, 0]);
    let lua = if packed {
        let len = usize::from(u16::from_be_bytes([*b.get(2)?, *b.get(3)?]));
        let lua = lz4_flex::block::decompress(&b[4..], len).ok()?;
        (lua.len() == len).then_some(lua)?
    } else {
        b.to_vec()
    };
    lua.starts_with(&LUA_TABLE).then_some((lua, packed))
}

impl Table {
    fn pack(&self, lua: &[u8]) -> Result<Vec<u8>, String> {
        let body = if self.packed {
            let len = u16::try_from(lua.len()).map_err(|_| problem!(WontFit, "the bag no longer fits in the save"))?;
            [&[0xFF, 0][..], &len.to_be_bytes(), &lz4_flex::block::compress(lua)].concat()
        } else {
            lua.to_vec()
        };
        Ok([&(body.len() as u32).to_le_bytes()[..], &body].concat())
    }
}

/// `Potion_HPPotionBig` in a flat table: each name with where its count is.
fn stacks(lua: &[u8]) -> Option<Vec<(String, u16, Range<usize>)>> {
    let mut at = 7;
    let mut out = vec![];
    loop {
        match lua.get(at)? & 0x7F {
            0 => return (at + 1 == lua.len()).then_some(out),
            8 => {}
            _ => return None,
        }
        let len = usize::from(*lua.get(at + 1)?);
        let name = std::str::from_utf8(lua.get(at + 2..at + 2 + len)?).ok()?;
        at += 2 + len;
        let kind = *lua.get(at)?;
        let (n, size) = match kind & 0x7F {
            3 => (u16::from(*lua.get(at + 1)?), 2),
            4 => (u16::from_le_bytes([*lua.get(at + 1)?, *lua.get(at + 2)?]), 3),
            _ => return None,
        };
        // The high bit marks a number that points at something else.
        if kind & 0x80 == 0 {
            out.push((name.to_string(), n, at..at + size));
        }
        at += size;
    }
}

/// `HPPotionBig` as `HP Potion Big`.
fn spaced(name: &str) -> String {
    let c: Vec<char> = name.chars().map(|c| if c == '_' { ' ' } else { c }).collect();
    let mut out = String::new();
    for (i, x) in c.iter().enumerate() {
        let before = i.checked_sub(1).map_or(' ', |i| c[i]);
        let after = c.get(i + 1).copied().unwrap_or(' ');
        let new = x.is_ascii_uppercase() && (before.is_ascii_lowercase() || (before.is_ascii_uppercase() && after.is_ascii_lowercase()));
        if new || (x.is_ascii_digit() && before.is_ascii_alphabetic()) {
            out.push(' ');
        }
        out.push(*x);
    }
    out
}

impl Backend for Afterimage {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut patches = Patches::default();
        let mut luas: HashMap<usize, Vec<u8>> = HashMap::new();
        for (i, v) in changes {
            match &self.leaves[*i] {
                Leaf::Number(at, _) => {
                    let f = v.as_f64().ok_or(problem!(Number))? as f32;
                    at.iter().for_each(|at| patches.add(*at, at + 4, f.to_le_bytes().to_vec()));
                }
                Leaf::Stack(table, at) => {
                    let lua = luas.entry(*table).or_insert_with(|| self.tables[*table].lua.clone());
                    let n = v.as_u64().and_then(|n| u16::try_from(n).ok()).ok_or(problem!(Whole))?;
                    match &mut lua[at.start + 1..at.end] {
                        [one] => *one = u8::try_from(n).map_err(|e| e.to_string())?,
                        two => two.copy_from_slice(&n.to_le_bytes()),
                    }
                }
            }
        }
        for (i, lua) in luas {
            patches.add(self.tables[i].at.start, self.tables[i].at.end, self.tables[i].pack(&lua)?);
        }
        patches.apply(&self.data)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let whole = matches!(self.leaves[leaf], Leaf::Stack(..));
        let most = match self.leaves[leaf] {
            Leaf::Number(_, most) => most,
            // One byte or two behind the type.
            Leaf::Stack(_, ref at) if at.len() == 2 => 255,
            Leaf::Stack(..) => 65_535,
        };
        match v.as_f64() {
            Some(n) if (0.0..=most as f64).contains(&n) && (!whole || v.is_u64()) => Ok(()),
            _ if whole => Err(format!("this must be a whole number from 0 to {most}")),
            _ => Err(format!("this must be a number from 0 to {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !d.starts_with(&[0x23, 0x0E]) || d.len() > 64 << 20 {
        return None;
    }
    let names = usize::from(u16::from_le_bytes([*d.get(6)?, *d.get(7)?]));
    let mut at = 8;
    for _ in 0..names {
        let len = size_at(d, at + 8)?;
        d.get(at + 12..at + 12 + len)?;
        at += 12 + len;
    }
    let short = properties(d, at);
    let me = text_bytes("PlayerCharacter");
    let from = memchr::memmem::find(d, &me)?;
    // One player only: with two there would be no telling which one is meant.
    if memchr::memmem::find(&d[from + 1..], &me).is_some() {
        return None;
    }
    let mine = properties(d, from + me.len());

    let mut view = Map::new();
    let mut editable = HashMap::new();
    let mut leaves = vec![];
    for (name, label, most) in STATS {
        let Some(id) = number_of(d, name) else { continue };
        let Some(&at) = mine.get(&id).filter(|at| d[**at] == 0) else { continue };
        let f = f32::from_le_bytes(d[at + 1..at + 5].try_into().ok()?);
        if !f.is_finite() {
            return None;
        }
        view.insert(label.into(), crate::tree::round_f32(f64::from(f).into()));
        if most > 0 {
            let mut places = vec![at + 1];
            // The short copy only counts when it holds the same value.
            places.extend(short.get(&id).filter(|s| d[**s..**s + 5] == d[at..at + 5]).map(|s| s + 1));
            editable.insert(format!("/{label}"), leaves.len());
            leaves.push(Leaf::Number(places, most));
        }
    }
    view.get("Coins")?;

    let mut tables = vec![];
    let mut lists: Vec<(&str, Vec<Value>)> = BAG.iter().map(|b| (b.1, vec![])).chain([("Potions in storage", vec![])]).collect();
    for name in ["prop_item_bag", "prop_item_storage"] {
        let Some(&at) = number_of(d, name).and_then(|id| mine.get(&id)).filter(|at| d[**at] == 2) else { continue };
        let len = size_at(d, at + 1)?;
        let Some((lua, packed)) = unpack(d.get(at + 5..at + 5 + len)?) else { continue };
        let Some(found) = stacks(&lua) else { continue };
        for (item, n, at) in found {
            let Some(which) = BAG.iter().position(|(front, _)| item.starts_with(front)) else { continue };
            // What the storage holds has a list of its own.
            let which = if tables.is_empty() && name == "prop_item_bag" { which } else { BAG.len() };
            let (list, rows) = &mut lists[which];
            editable.insert(format!("/{list}/{}/Count", rows.len()), leaves.len());
            leaves.push(Leaf::Stack(tables.len(), at));
            let shown = item.split_once('_').map_or(item.as_str(), |(_, s)| s);
            rows.push(json!({"Item": spaced(shown), "Count": n}));
        }
        tables.push(Table { at: at + 1..at + 5 + len, lua, packed });
    }
    for (list, rows) in lists {
        if !rows.is_empty() {
            view.insert(list.into(), rows.into());
        }
    }
    let backend = Afterimage { data: Arc::new(d.to_vec()), leaves, tables };
    Some(TreeDoc::new(view.into(), editable, KIND, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u32, name: &str) -> Vec<u8> {
        [&id.to_le_bytes()[..], &[0; 4], &text_bytes(name)].concat()
    }

    fn number(id: u32, f: f32) -> Vec<u8> {
        [&id.to_le_bytes()[..], &[0; 5], &f.to_le_bytes()].concat()
    }

    fn save(packed: bool) -> Vec<u8> {
        let mut lua = LUA_TABLE.to_vec();
        lua.extend([0; 4]);
        for (name, n) in [("Potion_HPPotionBig", 4), ("Weapon_Whip_001", 1), ("Trade_BatWing", 12)] {
            lua.extend([8, name.len() as u8]);
            lua.extend(name.as_bytes());
            lua.extend([3, n]);
        }
        lua.extend(b"\x08\x07__index\x83\x02\x00");
        let table = Table { at: 0..0, lua: lua.clone(), packed };
        let mut d = vec![0x23, 0x0E, 1, 0, 0, 0, 1, 0];
        d.extend(entry(0x14, "prop_item_coin"));
        d.extend(number(0x14, 2160.0));
        d.extend([0xFF; 16]);
        d.extend(entry(0x14, "prop_item_coin"));
        d.extend(entry(2, "prop_status_hp_max"));
        d.extend(entry(0x13, "prop_item_bag"));
        d.extend([0xFF; 16]);
        d.extend(text_bytes("PlayerCharacter"));
        d.extend(number(2, 103.5));
        d.extend(number(0x14, 2160.0));
        d.extend(0x13u32.to_le_bytes());
        d.extend([0, 0, 0, 0, 2]);
        d.extend(table.pack(&lua).unwrap());
        d.extend([0xFF; 16]);
        d
    }

    #[test]
    fn changes_coins_and_what_is_in_the_bag() {
        for packed in [false, true] {
            let d = save(packed);
            let mut doc = parse(&d).unwrap();
            assert_eq!(
                doc.view,
                json!({"Coins": 2160.0, "Maximum health": 103.5, "Potions": [{"Item": "HP Potion Big", "Count": 4}], "Trade goods": [{"Item": "Bat Wing", "Count": 12}]})
            );
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Coins", json!(9000)).unwrap();
            doc.set("/Trade goods/0/Count", json!(99)).unwrap();
            assert!(doc.set("/Trade goods/0/Count", json!(100_000)).is_err());
            assert!(doc.set("/Coins", json!(-1)).is_err());
            let new = doc.to_bytes().unwrap();
            assert_eq!(new.windows(4).filter(|w| *w == 9000f32.to_le_bytes()).count(), 2);
            let back = parse(&new).unwrap();
            assert_eq!((&back.view["Coins"], &back.view["Trade goods"][0]["Count"], &back.view["Potions"][0]["Count"]), (&json!(9000.0), &json!(99), &json!(4)));
            assert!(new.ends_with(&[0xFF; 16]));
        }
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save(true);
        assert!(parse(&d[..60]).is_none());
        assert!(parse(&[&d[..], &text_bytes("PlayerCharacter")].concat()).is_none());
        assert!(parse(&[0x23, 0x0E]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(true), 30);
    }
}
