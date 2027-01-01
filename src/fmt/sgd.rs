//! Techland "SGD" saves (Dying Light 2 / The Beast), after the gzip layer: sections of
//! class descriptions (`SGDd`: class name, then each field's name and type code) followed
//! by objects (`SGDs`: object id, class number, then the fields in order). Every block
//! states its size, so a field type we don't know only stops that one object.
//!
//! Type codes: 2/3 = 16-bit integers, 9 = f32, 5/6/8 = 32-bit integers, 7 = i64, 0x0b = bool,
//! 0x0c = string (u16 length), 0x0e = vector (3×f32), 0x14 = enum (u32 + its name),
//! 0x55 = object reference (the 64-bit id), 0x56 = list of references, 0x1e = list of strings.
//!
//! What the player owns hangs together by references: an inventory `Group` (Main or Storage)
//! lists `ItemContainer`s, those list `Item`s, and an item refers to its `ItemId` for its name.
//! A count or condition is only offered from there, so that it has a name.

use super::fields::{Builder, Checksum, Kind, read, OPEN};
use crate::tree::TreeDoc;
use std::collections::HashMap;

fn u16_at(d: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?) as usize)
}
fn u32_at(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize)
}

fn string(d: &[u8], o: usize) -> Option<(String, usize)> {
    let n = u16_at(d, o)?;
    let s = d.get(o + 2..o + 2 + n)?;
    Some((String::from_utf8_lossy(s).into_owned(), o + 2 + n))
}

pub fn looks(d: &[u8]) -> bool {
    let head = &d[..d.len().min(4096)];
    crate::fmt::find_bytes(head, b"SGDd").is_some() && crate::fmt::find_bytes(head, b"Savegame::").is_some()
}

enum Val {
    Num(Kind),
    Text(String),
    Refs(Vec<u64>),
    Skip,
}

/// An object's fields, by name without the `m_`: value and position.
type Fields = Vec<(String, Val, usize)>;

fn u64_at(d: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?))
}

/// One field's value at `o`: what it is and where the next field starts.
fn field(d: &[u8], ty: u16, o: usize) -> Option<(Val, usize)> {
    Some(match ty {
        2 | 3 => (Val::Num(Kind::U16), o + 2),
        9 => (Val::Num(Kind::F32), o + 4),
        5 | 8 => (Val::Num(Kind::I32), o + 4),
        6 => (Val::Num(Kind::U32), o + 4),
        7 => (Val::Skip, o + 8),
        0x0b => (Val::Num(Kind::B8), o + 1),
        0x0c => {
            let (s, e) = string(d, o)?;
            (Val::Text(s), e)
        }
        0x0e => (Val::Skip, o + 12),
        0x14 => {
            let (s, e) = string(d, o + 4)?;
            (Val::Text(s), e)
        }
        0x55 => (Val::Refs(vec![u64_at(d, o)?]), o + 8),
        0x56 => {
            let n = u32_at(d, o)?;
            let list = d.get(o + 4..)?.get(..n.checked_mul(8)?)?;
            (Val::Refs(list.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()), o + 4 + 8 * n)
        }
        0x1e => {
            let n = u32_at(d, o)?;
            let mut e = o + 4;
            for _ in 0..n {
                e = string(d, e)?.1;
            }
            (Val::Skip, e)
        }
        _ => return None,
    })
}

/// The most of one item a stack holds.
pub const STACK: i64 = 999;

/// UV shrooms are the one crafting part with a smaller stack.
pub fn stacks_high(name: &str) -> bool {
    name.split(" (").next() != Some("UV Shroom")
}

/// Where an item is listed, from its id: weapons, what crafting uses up, or everything else.
fn list_of(id: &str) -> &'static str {
    if id.starts_with("wpn_") {
        "Weapons"
    } else if ["Craft_", "KeyCraft_", "Plant_"].iter().any(|p| id.starts_with(p)) {
        "Crafting parts"
    } else {
        "Items"
    }
}

/// "wpn_1hs_mach_g_fpp_r18" is One-handed Machete G, rank 18; "Potion_Antizine_Upgrade8"
/// Potion Antizine, upgrade 8.
fn item_name(id: &str) -> String {
    let words = |s: &str| {
        let mut out = String::new();
        let mut last = ' ';
        // "UVShroom" runs two words together with no small letter between them.
        for c in s.replacen("UVS", "UV_S", 1).chars() {
            let c = if c == '_' { ' ' } else { c };
            // A capital after a small letter starts a word: "ThrowingKnife".
            if last.is_lowercase() && c.is_uppercase() {
                out.push(' ');
            }
            out.extend(if last == ' ' || out.ends_with(' ') { c.to_uppercase().collect::<Vec<_>>() } else { vec![c] });
            last = c;
        }
        out.trim().to_string()
    };
    if let Some(rest) = id.strip_prefix("wpn_") {
        let mut hands = "";
        let mut kind = vec![];
        let mut rank = String::new();
        for part in rest.split('_') {
            match part {
                "1hb" | "1hs" => hands = "One-handed",
                "15hb" | "15hs" | "2hb" | "2hs" => hands = "Two-handed",
                "2hp" | "2hr" | "fpp" => {}
                "mach" => kind.push("machete".to_string()),
                "ham" => kind.push("hammer".into()),
                "stk" => kind.push("stick".into()),
                "axdb" => kind.push("double axe".into()),
                p if p.len() == 1 => kind.push(p.to_uppercase()),
                p if p.len() > 1 && p[1..].bytes().all(|c| c.is_ascii_digit()) && (p.starts_with('r') || p.starts_with('t')) => {
                    rank = format!(", rank {}", &p[1..]);
                }
                p => kind.push(p.to_string()),
            }
        }
        // "2hb_f" names no kind.
        if kind.first().is_some_and(|k| k.len() == 1) {
            kind.insert(0, "weapon".into());
        }
        return words(&format!("{hands} {}", kind.join(" "))).replacen(" Handed", "-handed", 1) + &rank;
    }
    let id = ["KeyCraft_", "Craft_", "Plant_"].iter().find_map(|p| id.strip_prefix(p)).unwrap_or(id);
    match id.rsplit_once("_Upgrade") {
        Some((name, n)) if !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => format!("{}, upgrade {n}", words(name)),
        _ => words(id),
    }
}

/// The items of the backpack or the stash, under their names.
fn list_items(b: &mut Builder, d: &[u8], stash: bool, items: &[&Fields], owned: &HashMap<u64, Fields>) {
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    for item in items {
        let at = |name: &str, kind: Kind| item.iter().find(|(f, v, _)| f == name && matches!(v, Val::Num(k) if *k == kind)).map(|x| x.2);
        let id = item.iter().find_map(|(f, v, _)| match v {
            Val::Refs(r) if f == "Id" => owned.get(r.first()?)?.iter().find_map(|(f, v, _)| match v {
                Val::Text(s) if f == "NameId" => Some(s.as_str()),
                _ => None,
            }),
            _ => None,
        });
        let (Some(id), Some(count_at), Some(cond_at)) = (id.filter(|i| *i != "None"), at("Count", Kind::I32), at("Condition", Kind::F32)) else { continue };
        let list = match (stash, list_of(id)) {
            (false, l) => l,
            (true, "Weapons") => "Stash weapons",
            (true, _) => "Stash",
        };
        let mut name = item_name(id);
        for n in 2.. {
            if used.insert(format!("{list}/{name}")) {
                break;
            }
            name = format!("{} ({n})", item_name(id));
        }
        let count = u32_at(d, count_at).map_or(0, |v| v as i32 as i64);
        if list_of(id) == "Weapons" {
            // Bows never wear out, which the game writes as -1.
            if u32_at(d, cond_at).is_some_and(|v| f32::from_bits(v as u32) >= 0.0) {
                b.ranged(&[list, &name, "Condition"], cond_at, Kind::F32, 0, OPEN);
                if let Some(at) = at("RepairsDone", Kind::I32) {
                    b.ranged(&[list, &name, "Repairs done"], at, Kind::I32, 0, 99);
                }
            }
        } else if count > 0 && !id.starts_with("Outfit") {
            b.ranged(&[list, &name], count_at, Kind::I32, 1, count.max(if stacks_high(&name) { STACK } else { 99 }));
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Techland SGD save").into());
    }
    let mut b = Builder::new(d);
    let mut classes: HashMap<usize, (String, Vec<(String, u16)>)> = HashMap::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut used: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    let mut objects = 0;
    let mut owned: HashMap<u64, Fields> = HashMap::new();
    let mut containers: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut groups: Vec<(String, Vec<u64>)> = vec![];
    // Where each skill's level is, and each skill's buff, which holds the level a second time.
    let mut levels: HashMap<String, (usize, Kind)> = HashMap::new();
    let mut buffs: Vec<(String, usize, Kind)> = vec![];
    let mut p = 0;
    while let Some(i) = crate::fmt::find_bytes(&d[p..], b"SGD").map(|i| i + p) {
        p = i + 4;
        let tag = d.get(i + 3).copied();
        let (Some(size), Some(body)) = (u32_at(d, i + 8), Some(i + 12)) else { continue };
        let Some(end) = body.checked_add(size).filter(|&e| e <= d.len()) else { continue };
        match tag {
            Some(b'd') => {
                let Some(idx) = u32_at(d, i + 12) else { continue };
                let own = &d[..end];
                let Some((name, mut q)) = string(own, i + 24) else { continue };
                let Some(n) = u32_at(own, q) else { continue };
                q += 4;
                let mut fields = vec![];
                for _ in 0..n {
                    let Some((f, e)) = string(own, q) else { break };
                    let Some(t) = u16_at(own, e) else { break };
                    fields.push((f, t as u16));
                    q = e + 2;
                }
                // Numbering starts again with each section's descriptions.
                if idx == 0 {
                    classes.clear();
                }
                classes.insert(idx, (name, fields));
                p = end;
            }
            Some(b's') => {
                let Some(c) = u32_at(d, body + 8) else { continue };
                let Some((cname, fields)) = classes.get(&c) else { continue };
                // Objects with a name (skills, buffs, items) are listed under it.
                let mut q = body + 16;
                let mut vals: Fields = vec![];
                for (f, t) in fields {
                    if q >= end {
                        break;
                    }
                    let Some((v, e)) = field(d, *t, q) else { break };
                    if e > end {
                        break;
                    }
                    vals.push((f.trim_start_matches("m_").to_string(), v, q));
                    q = e;
                }
                let label = vals.iter().find_map(|(f, v, _)| match v {
                    Val::Text(s) if (f == "NameId" || f == "Type" || f == "Name") && !s.is_empty() => Some(s.clone()),
                    _ => None,
                });
                let short = cname.rsplit("::").next().unwrap_or(cname).to_string();
                p = end;
                if cname.starts_with("Savegame::Inventory::") {
                    let Some(id) = u64_at(d, body) else { continue };
                    if matches!(short.as_str(), "Item" | "ItemId" | "ItemSpot" | "SlotItem" | "Mod") {
                        owned.insert(id, vals);
                        continue;
                    }
                    if matches!(short.as_str(), "Group" | "ItemContainer") {
                        let refs = |name: &str| vals.iter().find_map(|(f, v, _)| match v {
                            Val::Refs(r) if f == name => Some(r.clone()),
                            _ => None,
                        });
                        if let Some(list) = refs("ItemContainers") {
                            groups.push((label.clone().unwrap_or_default(), list));
                        }
                        if let Some(list) = refs("Items") {
                            containers.insert(id, list);
                        }
                    }
                }
                let n = counts.entry(short.clone()).or_default();
                *n += 1;
                let mut key = match label {
                    Some(l) => l,
                    None => format!("#{n}"),
                };
                // Two objects with the same name keep apart.
                let mut k = 2;
                while !used.insert((short.clone(), key.clone())) {
                    key = format!("{} ({k})", key.trim_end_matches(&format!(" ({})", k - 1)));
                    k += 1;
                }
                let mut any = false;
                for (name, v, at) in vals {
                    match v {
                        // Ids (slot ids, seeds) are kept as they are: changing them breaks links.
                        Val::Num(_) if name.ends_with("Id") || name == "Seed" => {}
                        Val::Num(k) if short == "BuffInstance" && name == "StackCount" && key.ends_with("_skill") => {
                            buffs.push((key.clone(), at, k));
                        }
                        Val::Num(k) => {
                            if short == "SkillInstance" && name == "SkillLevel" {
                                levels.insert(key.clone(), (at, k));
                            }
                            b.field(&[&short, &key, &name], at, k);
                            any = true;
                        }
                        Val::Text(s) => b.info(&[&short, &key, &name], s),
                        Val::Refs(_) | Val::Skip => {}
                    }
                }
                if any {
                    objects += 1;
                }
            }
            _ => {}
        }
    }
    for (key, at, kind) in buffs {
        let skill = key.trim_end_matches("_skill");
        match levels.get(skill) {
            Some(&(level_at, level_kind)) if read(d, level_at, level_kind, false) == read(d, at, kind, false) => {
                b.mirror_as(&["SkillInstance", skill, "SkillLevel"], at, kind);
            }
            _ => {
                b.field(&["BuffInstance", &key, "StackCount"], at, kind);
                objects += 1;
            }
        }
    }
    for (group, list) in &groups {
        let items: Vec<&Fields> = list.iter().filter_map(|c| containers.get(c)).flatten().filter_map(|i| owned.get(i)).collect();
        list_items(&mut b, d, group == "Storage", &items, &owned);
    }
    if objects == 0 {
        return Err(problem!(Missing, "no objects could be read").into());
    }
    Ok(b.finish("Dying Light save", Checksum::None).with_note(
        crate::i18n::tx("Every saved object's numbers, by class (money is in Group \u{203A} Main \u{203A} Cash). Text and links between \
         objects are shown but not changed."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.extend((s.len() as u16).to_le_bytes());
        d.extend(s.as_bytes());
    }

    /// Classes, then one backpack and one stash with an item each.
    pub(crate) fn sample() -> Vec<u8> {
        let mut d = vec![];
        let classes: &[(&str, &[(&str, u16)])] = &[
            ("Savegame::Inventory::Group", &[("m_Type", 0x14), ("m_ItemContainers", 0x56), ("m_Cash", 5)]),
            ("Savegame::Inventory::ItemContainer", &[("m_Type", 0x14), ("m_Items", 0x56)]),
            ("Savegame::Inventory::Item", &[("m_SlotId", 3), ("m_Id", 0x55), ("m_Count", 5), ("m_Condition", 9), ("m_RepairsDone", 5)]),
            ("Savegame::Inventory::ItemId", &[("m_Id", 5), ("m_NameId", 0x0c)]),
            ("Skills::SkillInstance", &[("m_NameId", 0x0c), ("m_SkillLevel", 3), ("m_SkillSlot", 2)]),
            ("Buffs::BuffInstance", &[("m_NameId", 0x0c), ("m_StackCount", 5)]),
        ];
        for (i, (name, fields)) in classes.iter().enumerate() {
            let mut b = (i as u32).to_le_bytes().to_vec();
            b.extend([0u8; 8]);
            text(&mut b, name);
            b.extend((fields.len() as u32).to_le_bytes());
            for (f, t) in *fields {
                text(&mut b, f);
                b.extend(t.to_le_bytes());
            }
            d.extend(b"SGDd\x01\0\0\0");
            d.extend((b.len() as u32).to_le_bytes());
            d.extend(b);
        }
        let mut object = |id: u64, class: u32, fields: &[u8]| {
            d.extend(b"SGDs\x01\0\0\0");
            d.extend((16 + fields.len() as u32).to_le_bytes());
            d.extend(id.to_le_bytes());
            d.extend(class.to_le_bytes());
            d.extend([0u8; 4]);
            d.extend(fields);
        };
        let kind = |s: &str| {
            let mut b = 1u32.to_le_bytes().to_vec();
            text(&mut b, s);
            b
        };
        let refs = |ids: &[u64]| {
            let mut b = (ids.len() as u32).to_le_bytes().to_vec();
            ids.iter().for_each(|i| b.extend(i.to_le_bytes()));
            b
        };
        for (n, name, cash, items) in [(1u64, "Main", 500i32, &[100u64, 101, 102][..]), (2, "Storage", 0, &[103][..])] {
            object(n, 0, &[kind(name), refs(&[10 + n]), cash.to_le_bytes().to_vec()].concat());
            object(10 + n, 1, &[kind("Items"), refs(items)].concat());
        }
        for (n, name, count, condition) in
            [(100u64, "Craft_Scrap", 12i32, -1f32), (101, "wpn_1hs_mach_g_fpp_r18", 1, 34.0), (102, "Potion_Antizine_Upgrade8", 3, -1.0), (103, "Plant_Honey", 5, -1.0)]
        {
            let item = [&3u16.to_le_bytes()[..], &(n + 100).to_le_bytes(), &count.to_le_bytes(), &condition.to_le_bytes(), &0i32.to_le_bytes()].concat();
            object(n, 2, &item);
            let mut id = 7i32.to_le_bytes().to_vec();
            text(&mut id, name);
            object(n + 100, 3, &id);
        }
        let mut skill = vec![];
        text(&mut skill, "dash");
        skill.extend([1, 0, 0, 0]);
        object(300, 4, &skill);
        let mut buff = vec![];
        text(&mut buff, "dash_skill");
        buff.extend(1i32.to_le_bytes());
        object(301, 5, &buff);
        d
    }

    #[test]
    fn reads_what_the_player_owns_by_name() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        for (p, v) in [
            ("/Group/Main/Cash", json!(500)),
            ("/Crafting parts/Scrap", json!(12)),
            ("/Weapons/One-handed Machete G, rank 18/Condition", json!(34.0)),
            ("/Items/Potion Antizine, upgrade 8", json!(3)),
            ("/Stash/Honey", json!(5)),
            ("/SkillInstance/dash/SkillLevel", json!(1)),
        ] {
            assert_eq!(doc.view.pointer(p), Some(&v), "{p}");
        }
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Crafting parts/Scrap", json!(999)).unwrap();
        assert!(doc.set("/Crafting parts/Scrap", json!(1000)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(parse(&out).unwrap().view.pointer("/Crafting parts/Scrap"), Some(&json!(999)));
    }

    #[test]
    fn a_skill_level_is_written_to_its_buff_too() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/BuffInstance/dash_skill/StackCount"), None);
        doc.set("/SkillInstance/dash/SkillLevel", json!(3)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
        assert_eq!(out[out.len() - 4..], 3i32.to_le_bytes());
    }

    #[test]
    fn edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }

    /// Research aid: SAVE_EDITOR_SGD = an unpacked Dying Light 2 save.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_SGD").unwrap()).unwrap();
        let doc = super::parse(&d).unwrap();
        println!("{} editable; classes {:?}", doc.editable.len(), doc.view.as_object().unwrap().keys().take(60).collect::<Vec<_>>());
        println!("cash {:?}", doc.view.pointer("/Group/Main/Cash"));
        println!("{:?}", doc.view.pointer("/Bucket"));
        for k in ["Weapons", "Items", "Crafting parts", "Stash", "Stash weapons"] {
            println!("{k}: {}", doc.view.get(k).map(|v| v.to_string()).unwrap_or_default());
        }
        assert_eq!(doc.to_bytes().unwrap(), d);
    }
}
