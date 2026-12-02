//! Cyberpunk 2077 game data. The file's uncompressed tail holds a table of named sections
//! ("EDON", packed count, then per section: name, next, child, offset, size; offsets count
//! from the file start). The `inventory` section starts with a size, the number of
//! sub-inventories, then the first one's id (1 = the player) and item count; its items are
//! the `itemData` sections that follow it in the table. An item starts with a counter,
//! then its TweakDB id (CRC-32 of the name, and the name's length), seed, flags, creation
//! time, and — for stackable items like money — the quantity. V's own items are sub-inventory
//! 1, the stash's 1,000,000.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

/// TweakDB id of an item name.
fn tdbid(name: &str) -> u64 {
    let mut h = flate2::Crc::new();
    h.update(name.as_bytes());
    u64::from(h.sum()) | ((name.len() as u64) << 32)
}

struct Section {
    name: String,
    offset: usize,
    size: usize,
}

/// The section table from the file's tail (after the compressed data).
fn sections(tail: &[u8]) -> Option<Vec<Section>> {
    if tail.len() < 12 || &tail[tail.len() - 4..] != b"ENOD" {
        return None;
    }
    // The table's position is stored just before "DONE" — as a file offset; find "EDON".
    let at = tail.windows(4).position(|w| w == b"EDON")?;
    let mut q = at + 4;
    let packed = |q: &mut usize| -> Option<i64> {
        let b = *tail.get(*q)?;
        *q += 1;
        let mut v = i64::from(b & 0x3F);
        let mut shift = 6;
        if b & 0x40 != 0 {
            loop {
                let c = *tail.get(*q)?;
                *q += 1;
                v |= i64::from(c & 0x7F) << shift;
                shift += 7;
                if c & 0x80 == 0 {
                    break;
                }
            }
        }
        Some(if b & 0x80 != 0 { -v } else { v })
    };
    let n = packed(&mut q)?;
    if !(1..200_000).contains(&n) {
        return None;
    }
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let len = (*tail.get(q)? & 0x7F) as usize;
        let name = String::from_utf8_lossy(tail.get(q + 1..q + 1 + len)?).into_owned();
        q += 1 + len;
        let offset = u32_at(tail, q + 8)? as usize;
        let size = u32_at(tail, q + 12)? as usize;
        q += 16;
        out.push(Section { name, offset, size });
    }
    Some(out)
}

/// The sub-inventory of V's own inventory, and of the stash (the game's `PlayerStash` tag).
const PLAYER: u64 = 1;
const STASH: u64 = 1_000_000;

/// Group names of the item lists (the screen shows one tab each).
pub const COMPONENTS: &str = crate::i18n::tx("Crafting components");
pub const AMMO: &str = crate::i18n::tx("Ammo");
pub const CONSUMABLES: &str = crate::i18n::tx("Consumables");
pub const OTHER: &str = crate::i18n::tx("Other items");
pub const QUEST: &str = crate::i18n::tx("Quest items");

/// The most of each ammo type V can carry (Cyberpunk wiki, patch 2.x).
const AMMO_CAPS: &[(&str, i64)] = &[("Handgun Ammo", 1000), ("Heavy Ammo", 1000), ("Shotgun Ammo", 200), ("Sniper Ammo", 100)];

/// Name and category (see `cyberpunk_names`) of an item id.
fn name_of(id: u64) -> Option<(u8, &'static str)> {
    let n = super::cyberpunk_names::NAMES;
    n.binary_search_by_key(&id, |e| e.0).ok().map(|i| (n[i].1, n[i].2))
}

/// One stackable item: where its count is, and whether it's a quest item.
struct Stack {
    id: u64,
    count_at: usize,
    quest: bool,
}

/// The stackable items of each sub-inventory, by sub-inventory id. An item is stored as its
/// node id, TweakDB id, seed, structure (bit 2: has a quantity; 0 with seed 2: a plain
/// stack), unique counter, id flags, item flags (bit 1: quest item), creation time, then the
/// quantity (WolvenKit's InventoryHelper, GPL-3.0; CyberCAT, MIT).
fn stacks(data: &[u8], head: usize, secs: &[Section], inv: usize) -> Option<Vec<(u64, Vec<Stack>)>> {
    let mut p = secs[inv].offset.checked_sub(head)? + 4;
    let count = u32_at(data, p)?;
    p += 4;
    if count == 0 || count > 10_000 {
        return None;
    }
    // The items are the `itemData` sections inside the inventory's bytes, in file order; each
    // item is the first of them that starts at or after the reading position (the table can
    // list other `itemData` sections between them, so they are matched by place, not by count).
    let start = secs[inv].offset;
    let end = start.checked_add(secs[inv].size)?;
    let mut places: Vec<&Section> = secs[inv + 1..].iter().filter(|s| s.name == "itemData" && s.offset >= start && s.offset < end).collect();
    places.sort_by_key(|s| s.offset);
    let mut next = 0;
    let mut out = vec![];
    for _ in 0..count {
        let id = u64::from(u32_at(data, p)?) | (u64::from(u32_at(data, p + 4)?) << 32);
        let n = u32_at(data, p + 8)? as usize;
        p += 12;
        if n > 100_000 {
            return None;
        }
        let mut list = vec![];
        for _ in 0..n {
            while places.get(next)?.offset.checked_sub(head)? < p {
                next += 1;
            }
            let s = places[next];
            next += 1;
            let o = s.offset.checked_sub(head)?;
            p = o.checked_add(s.size)?;
            if s.size < 29 || p > data.len() {
                continue;
            }
            let structure = data[o + 16];
            let seed = u32_at(data, o + 12)?;
            if structure & 2 != 0 || (structure == 0 && seed == 2) {
                let tdb = u64::from(u32_at(data, o + 4)?) | (u64::from(u32_at(data, o + 8)?) << 32);
                list.push(Stack { id: tdb, count_at: o + 25, quest: data[o + 20] & 1 != 0 });
            }
        }
        out.push((id, list));
    }
    Some(out)
}

/// The oldest save version whose items have the layout read here (patch 1.6 writes 224, 2.x
/// 254). Saves of patch 1.0x (version 193) lay an item out without the item-flags byte, so the
/// quantity sits one byte earlier: their inventory is not read rather than misread.
const MIN_VERSION: u32 = 224;

/// The save version in the file's header (`VASC`, then the version), if it has one.
pub fn save_version(prefix: &[u8]) -> Option<u32> {
    (prefix.get(..4)? == b"VASC").then(|| u32_at(prefix, 4)).flatten()
}

/// `head` is the file before the compressed data (section offsets count from its start);
/// `version` the save version from its header.
pub fn parse(data: &[u8], head: usize, tail: &[u8], version: Option<u32>) -> Option<TreeDoc> {
    if version.is_some_and(|v| v < MIN_VERSION) {
        return None;
    }
    let secs = sections(tail)?;
    let inv = secs.iter().position(|s| s.name == "inventory")?;
    let subs = stacks(data, head, &secs, inv)?;
    if subs.first()?.0 != PLAYER {
        return None;
    }
    let money = tdbid("Items.money");
    let mut b = Builder::new(data);
    for (sub, owner) in [(PLAYER, "V"), (STASH, "Stash")] {
        let Some((_, list)) = subs.iter().find(|(id, _)| *id == sub) else { continue };
        let mut seen: std::collections::HashMap<(&str, String), usize> = Default::default();
        for s in list {
            if s.id == money && !s.quest {
                b.ranged(&[owner, "Eurodollars"], s.count_at, Kind::U32, 0, i32::MAX as i64);
                continue;
            }
            let (cat, name) = match name_of(s.id) {
                Some((c, n)) => (c, n.to_string()),
                None => (3, format!("Item {:010X}", s.id)),
            };
            let group = match cat {
                0 => COMPONENTS,
                1 => AMMO,
                2 => CONSUMABLES,
                _ => OTHER,
            };
            // Two stacks of one item (or two items with one name) get a number.
            let k = seen.entry((group, name.clone())).or_insert(0);
            *k += 1;
            let key = if *k == 1 { name.clone() } else { format!("{name} ({k})") };
            if s.quest {
                // Quest items keep their count: the story checks for them.
                if let Some(v) = super::fields::read(data, s.count_at, Kind::U32, false) {
                    b.info(&[owner, QUEST, &key], v);
                }
                continue;
            }
            let hi = AMMO_CAPS.iter().find(|(n, _)| *n == name).map_or(i32::MAX as i64, |c| c.1);
            b.ranged(&[owner, group, &key], s.count_at, Kind::U32, 0, hi);
        }
    }
    if b.is_empty() {
        return None;
    }
    #[rustfmt::skip]
    let note = crate::i18n::tx("V's eurodollars and every item that stacks (crafting components, ammo, consumables and the rest) in V's inventory and the stash. Other values: use Value search with a number you know.");
    Some(b.finish("Cyberpunk 2077 game data", Checksum::None).with_note(note))
}

#[cfg(test)]
pub mod tests {
    /// The id of the first item named `name`.
    fn id_named(name: &str) -> u64 {
        super::super::cyberpunk_names::NAMES.iter().find(|e| e.2 == name).unwrap().0
    }

    /// A small made-up `sav.dat`: V carries eddies, components, ammo, a consumable and a quest
    /// item; the stash holds more components.
    pub fn synthetic() -> Vec<u8> {
        synthetic_with(b"CSAV")
    }

    /// The made-up save with `magic` (the file's header up to its chunk table) in front.
    fn synthetic_with(magic: &[u8]) -> Vec<u8> {
        let item = |id: u64, qty: u32, quest: bool| {
            let mut n = 7u32.to_le_bytes().to_vec();
            n.extend(id.to_le_bytes());
            n.extend(2u32.to_le_bytes()); // seed 2 with structure 0: a plain stack
            n.extend([0, 0, 0, 0, u8::from(quest)]);
            n.extend(1000u32.to_le_bytes());
            n.extend(qty.to_le_bytes());
            n
        };
        let subs: [(u64, Vec<(u64, u32, bool)>); 2] = [
            (1, vec![
                (super::tdbid("Items.money"), 12345, false),
                (id_named("Tier 1 Item Components"), 50, false),
                (id_named("Handgun Ammo"), 120, false),
                (id_named("MaxDoc Mk.1"), 3, false),
                (id_named("Key to Jackie's Room"), 1, true),
            ]),
            (1_000_000, vec![(id_named("Tier 3 Item Components"), 20, false)]),
        ];
        let head = magic.len() + 24;
        let mut plain = vec![0u8; 16];
        let inv_at = plain.len();
        plain.extend(0u32.to_le_bytes());
        plain.extend((subs.len() as u32).to_le_bytes());
        let mut nodes = vec![("inventory".to_string(), inv_at, 0usize)];
        for (id, items) in &subs {
            plain.extend(id.to_le_bytes());
            plain.extend((items.len() as u32).to_le_bytes());
            for &(tdb, q, quest) in items {
                plain.extend([0u8; 15]); // the next item's header
                nodes.push(("itemData".into(), plain.len(), 29));
                plain.extend(item(tdb, q, quest));
            }
        }
        nodes[0].2 = plain.len() - inv_at;
        let mut out = magic.to_vec();
        out.extend(b"FZLC");
        out.extend(1u32.to_le_bytes());
        out.extend((head as u32).to_le_bytes());
        let packed = lz4_flex::block::compress(&plain);
        let mut chunk = b"4ZLX".to_vec();
        chunk.extend((plain.len() as u32).to_le_bytes());
        chunk.extend(packed);
        out.extend((chunk.len() as u32).to_le_bytes());
        out.extend((plain.len() as u32).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        assert_eq!(out.len(), head);
        out.extend(chunk);
        let mut tail = b"EDON".to_vec();
        tail.push(nodes.len() as u8);
        for (name, at, size) in &nodes {
            tail.push(name.len() as u8);
            tail.extend(name.as_bytes());
            tail.extend((-1i32).to_le_bytes());
            tail.extend((-1i32).to_le_bytes());
            tail.extend(((head + at) as u32).to_le_bytes());
            tail.extend((*size as u32).to_le_bytes());
        }
        let pos = out.len() as u32;
        tail.extend(pos.to_le_bytes());
        tail.extend(b"ENOD");
        out.extend(tail);
        out
    }

    /// A save cut short anywhere, or with its section table pointing past the data, is
    /// turned down without a panic.
    #[test]
    fn damaged_saves_never_panic() {
        let raw = synthetic();
        for n in 0..raw.len() {
            let _ = crate::formats::decode_with(&raw[..n], &crate::formats::Options::default());
        }
        let tail_at = raw.windows(4).position(|w| w == b"EDON").unwrap();
        for k in tail_at..raw.len() - 8 {
            let mut bad = raw.clone();
            bad[k] = 0xFF;
            let _ = crate::formats::decode_with(&bad, &crate::formats::Options::default());
        }
    }

    #[test]
    fn reads_the_made_up_save() {
        use crate::formats::{decode_with, encode, Content, Options};
        let raw = synthetic();
        let d = decode_with(&raw, &Options::default());
        let Content::Tree(t) = &d.content else { panic!("not read: {:?}", d.layers.len()) };
        assert_eq!(t.view["V"]["Eurodollars"], 12345);
        assert_eq!(t.view["V"][super::COMPONENTS]["Tier 1 Item Components"], 50);
        assert_eq!(t.view["V"][super::AMMO]["Handgun Ammo"], 120);
        assert_eq!(t.view["V"][super::CONSUMABLES]["MaxDoc Mk.1"], 3);
        assert_eq!(t.view["Stash"][super::COMPONENTS]["Tier 3 Item Components"], 20);
        // Quest items are shown, not editable.
        assert_eq!(t.view["V"][super::QUEST]["Key to Jackie's Room"], 1);
        let quest = format!("/V/{}/Key to Jackie's Room", super::QUEST);
        assert!(!t.editable.contains_key(&quest));
        // Ammo stops at the carry limit.
        let mut t = (**t).clone();
        assert!(t.set(&format!("/V/{}/Handgun Ammo", super::AMMO), 5000.into()).is_err());
        t.set(&format!("/V/{}/Tier 1 Item Components", super::COMPONENTS), 9999.into()).unwrap();
        let out = encode(&d.layers, &Content::Tree(Box::new(t))).unwrap();
        let again = decode_with(&out, &Options::default());
        let Content::Tree(t2) = &again.content else { panic!("not read back") };
        assert_eq!(t2.view["V"][super::COMPONENTS]["Tier 1 Item Components"], 9999);
        assert_eq!(t2.view["Stash"][super::COMPONENTS]["Tier 3 Item Components"], 20);
    }

    /// Patch 1.0x saves (version 193) lay items out differently: their inventory is not read.
    /// Patch 1.6 (224) and later are.
    #[test]
    fn old_save_versions_are_not_read() {
        use crate::formats::{decode_with, Content, Options};
        let header = |v: u32| [b"VASC".as_slice(), &v.to_le_bytes(), &7u32.to_le_bytes()].concat();
        assert_eq!(super::save_version(&header(193)), Some(193));
        let old = decode_with(&synthetic_with(&header(193)), &Options::default());
        assert!(!matches!(old.content, Content::Tree(_)), "a version 193 save must not show its items");
        let new = decode_with(&synthetic_with(&header(224)), &Options::default());
        let Content::Tree(t) = &new.content else { panic!("a version 224 save must open") };
        assert_eq!(t.view["V"]["Eurodollars"], 12345);
    }

    #[test]
    fn tweakdb_id() {
        // Items.money: CRC-32 0xF5E188EC, length 11.
        assert_eq!(super::tdbid("Items.money"), 0x0B_F5E1_88EC);
    }

    #[test]
    fn names_are_sorted_and_unique() {
        let n = super::super::cyberpunk_names::NAMES;
        assert!(n.windows(2).all(|w| w[0].0 < w[1].0));
        // Tier 1 Item Components (Items.CommonMaterial1) is a crafting component.
        assert_eq!(super::name_of(super::tdbid("Items.CommonMaterial1")), Some((0, "Tier 1 Item Components")));
    }

    /// SAVE_EDITOR_CP_DIR = a folder of save folders (each with sav.dat): every save opens on the
    /// Cyberpunk screen with its stackable items, takes an edit, and writes back otherwise unchanged.
    #[test]
    #[ignore]
    fn real_saves() {
        use crate::formats::{decode_with, encode, Content, Options};
        let dir = std::env::var("SAVE_EDITOR_CP_DIR").expect("SAVE_EDITOR_CP_DIR");
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path().join("sav.dat");
            let raw = std::fs::read(&p).unwrap();
            let d = decode_with(&raw, &Options::default());
            let Content::Tree(t) = &d.content else { panic!("{}: not a tree", p.display()) };
            assert_eq!(t.kind_name, "Cyberpunk 2077 game data");
            let mut t = (**t).clone();
            let owner = if t.view["V"].get(super::COMPONENTS).is_some() { "V" } else { "Stash" };
            let comps = t.view[owner][super::COMPONENTS].as_object().cloned().unwrap_or_default();
            let total: usize = ["V", "Stash"].iter().map(|o| t.view.get(*o).and_then(|v| v.as_object()).map_or(0, |m| m.values().map(|g| g.as_object().map_or(0, |g| g.len())).sum())).sum();
            println!("{}: {} components in {owner}, {total} entries, {}", p.display(), comps.len(), t.view["V"].get("Eurodollars").map_or("no eddies".into(), |v| v.to_string()));
            let Some(first) = comps.keys().next().cloned() else { continue };
            let ptr = format!("/{owner}/{}/{}", super::COMPONENTS, crate::tree::esc(&first));
            t.set(&ptr, serde_json::Value::from(4321)).unwrap();
            let out = encode(&d.layers, &Content::Tree(Box::new(t.clone()))).unwrap();
            let again = decode_with(&out, &Options::default());
            let Content::Tree(t2) = &again.content else { panic!("re-read") };
            assert_eq!(t2.view.pointer(&ptr), Some(&serde_json::Value::from(4321)));
            let mut a = t.view.clone();
            let mut b = t2.view.clone();
            *a.pointer_mut(&ptr).unwrap() = 0.into();
            *b.pointer_mut(&ptr).unwrap() = 0.into();
            assert_eq!(a, b, "{}: other values changed", p.display());
        }
    }
}
