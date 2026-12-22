//! Supergiant Games saves (Hades, Hades II `.sav`).
//!
//! `SGB1`, an Adler-32 checksum of everything after it, a header (version, location,
//! run counters, map names…), then the length-prefixed, LZ4-compressed game state in
//! "luabins" format (tagged Lua values: `T` table, `S` string, `N` number, `0`/`1`
//! booleans, `-` nil). The container layer lives in `formats.rs`; this module
//! handles the checksum/framing and edits luabins values in place.

use super::hades_unlocks::{self as unlocks, Edits, Unlock};
use crate::tree::{child, insert_unique, num, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

// ------------------------------------------------------------------ container

pub fn adler32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in d.chunks(5552) {
        for &x in chunk {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// Split a save into (header before the state length, decompressed state).
pub fn open(d: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if !d.starts_with(b"SGB1") || d.len() < 16 || adler32(&d[8..]) != u32::from_le_bytes(d[4..8].try_into().ok()?) {
        return None;
    }
    // The state is the last field: a u32 length covering the rest of the file.
    let p = (8..d.len().min(1 << 16) - 4).find(|&p| u32::from_le_bytes(d[p..p + 4].try_into().unwrap()) as usize == d.len() - p - 4)?;
    let body = &d[p + 4..];
    let mut out = vec![0u8; (body.len() * 40).clamp(1 << 20, 256 << 20)];
    let n = lz4_flex::block::decompress_into(body, &mut out).ok()?;
    out.truncate(n);
    Some((d[..p].to_vec(), out))
}

pub fn close(header: &[u8], state: &[u8]) -> Vec<u8> {
    let body = lz4_flex::block::compress(state);
    let mut out = header.to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    let sum = adler32(&out[8..]);
    out[4..8].copy_from_slice(&sum.to_le_bytes());
    out
}

// ------------------------------------------------------------------ luabins

#[derive(Clone, Copy, Debug)]
enum Kind {
    Num,
    Bool,
    Str,
}

#[derive(Clone, Debug)]
struct Span {
    start: usize,
    end: usize,
    kind: Kind,
}

struct P<'a> {
    d: &'a [u8],
    i: usize,
    spans: Vec<Span>,
    editable: HashMap<String, usize>,
    depth: usize,
}

impl P<'_> {
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.d.get(self.i..self.i + 4).ok_or("unexpected end")?;
        self.i += 4;
        Ok(u32::from_le_bytes(b.try_into().unwrap()))
    }

    fn str_body(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        let b = self.d.get(self.i..self.i + n).ok_or("unexpected end")?;
        self.i += n;
        Ok(String::from_utf8_lossy(b).into_owned())
    }

    /// Read one value; `ptr` is where it goes in the view (None for table keys).
    fn value(&mut self, ptr: Option<&str>) -> Result<Value, String> {
        let start = self.i;
        let tag = *self.d.get(self.i).ok_or("unexpected end")?;
        self.i += 1;
        let (v, kind) = match tag {
            b'-' => (Value::Null, None),
            b'0' | b'1' => (Value::Bool(tag == b'1'), Some(Kind::Bool)),
            b'N' => {
                let b = self.d.get(self.i..self.i + 8).ok_or("unexpected end")?;
                self.i += 8;
                let f = f64::from_le_bytes(b.try_into().unwrap());
                let v = if f.fract() == 0.0 && f.abs() < 9e15 { Value::from(f as i64) } else { num(f) };
                (v, Some(Kind::Num))
            }
            b'S' => (Value::String(self.str_body()?), Some(Kind::Str)),
            b'T' => {
                self.depth += 1;
                if self.depth > 250 {
                    return Err("tables nested too deeply".into());
                }
                let n = self.u32()? as usize + self.u32()? as usize;
                let mut map = Map::new();
                for _ in 0..n {
                    let key = match self.value(None)? {
                        Value::String(s) => s,
                        Value::Null => "nil".into(),
                        other => other.to_string(),
                    };
                    let k = crate::tree::unique_key(&map, &key);
                    let p = ptr.map(|p| child(p, &k));
                    let v = self.value(p.as_deref())?;
                    insert_unique(&mut map, &key, v);
                }
                self.depth -= 1;
                return Ok(Value::Object(map));
            }
            _ => return Err(format!("unknown value tag {tag:#x}")),
        };
        if let (Some(p), Some(kind)) = (ptr, kind) {
            self.editable.insert(p.to_string(), self.spans.len());
            self.spans.push(Span { start, end: self.i, kind });
        }
        Ok(v)
    }
}

#[derive(Clone, Debug)]
struct LuabinsBackend {
    raw: Vec<u8>,
    spans: Vec<Span>,
    /// Whole-number limits for values the game checks (leaf number, lowest, highest).
    limits: HashMap<usize, (i64, i64)>,
    /// Entries that can be added to the save, numbered after the values it has.
    unlocks: Vec<Unlock>,
    /// The unlocks that are read from a value of the save, by its leaf number.
    shown_by: HashMap<usize, Vec<usize>>,
}

impl LuabinsBackend {
    fn unlock(&self, leaf: usize) -> Option<&Unlock> {
        self.unlocks.get(leaf.checked_sub(self.spans.len())?)
    }

    fn edits(&self, view: &Value, changes: &[(usize, Value)]) -> Edits {
        Edits::new(view, changes.iter().filter_map(|(leaf, v)| Some((self.unlock(*leaf)?, v))))
    }
}

/// Limits for the values Hades II checks every time it saves (a card above rank III, more than
/// 499,888 Bones and the like mark the save as cheated for good), and the ranks of the vows.
fn limits_for(editable: &HashMap<String, usize>) -> HashMap<usize, (i64, i64)> {
    let two = editable.contains_key("/GameState/Resources/MemPointsCommon") || editable.contains_key("/GameState/Resources/MetaCurrency");
    let mut out = HashMap::new();
    for (ptr, &leaf) in editable {
        let parts: Vec<&str> = ptr.split('/').skip(1).collect();
        let limit = match parts.as_slice() {
            ["GameState", "MetaUpgradeState", _, "Level"] if two => Some((0, 3)),
            ["GameState", "KeepsakeChambers", _] => Some((0, 99_999)),
            ["GameState", "ShrineUpgrades", key] if two => Some((0, super::hades_data::VOWS.iter().find(|v| v.0 == *key).map_or(10, |v| v.2))),
            ["GameState", "MetaUpgradeLimitLevel"] if two => Some((0, 15)),
            ["GameState", "EasyModeLevel"] if two => Some((0, 30)),
            ["GameState", "Resources", "MetaCurrency"] if two => Some((0, 499_888)),
            _ => None,
        };
        if let Some(l) = limit {
            out.insert(leaf, l);
        }
    }
    out
}

impl Backend for LuabinsBackend {
    fn write(&self, view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        let mut entries = Vec::new();
        if changes.iter().any(|(leaf, _)| self.unlock(*leaf).is_some()) {
            self.edits(view, changes).patch(&self.raw, 1, &mut entries)?;
        }
        for (leaf, v) in changes {
            let Some(s) = self.spans.get(*leaf) else { continue };
            // An unlock that replaces or takes out this value goes first.
            if entries.iter().any(|e| e.0 <= s.start && s.end <= e.1) {
                continue;
            }
            let bytes = match (s.kind, v) {
                (Kind::Num, Value::Number(n)) => [&[b'N'][..], &n.as_f64().ok_or("bad number")?.to_le_bytes()].concat(),
                (Kind::Bool, Value::Bool(b)) => vec![if *b { b'1' } else { b'0' }],
                (Kind::Str, Value::String(t)) => [&[b'S'][..], &(t.len() as u32).to_le_bytes(), t.as_bytes()].concat(),
                _ => return Err("this value has to keep its type".into()),
            };
            p.add(s.start, s.end, bytes);
        }
        for (start, end, bytes) in entries {
            p.add(start, end, bytes);
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let kind = self.spans.get(leaf).map_or(if self.limits.contains_key(&leaf) { Kind::Num } else { Kind::Bool }, |s| s.kind);
        match (kind, v) {
            (Kind::Num, Value::Number(n)) => match self.limits.get(&leaf) {
                Some(&(lo, hi)) => {
                    let f = n.as_f64().unwrap_or(f64::NAN);
                    if f.fract() != 0.0 && f.is_finite() {
                        Err("must be a whole number".into())
                    } else if f < lo as f64 || f > hi as f64 || f.is_nan() {
                        Err(format!("must be between {lo} and {hi}"))
                    } else {
                        Ok(())
                    }
                }
                None => Ok(()),
            },
            (Kind::Bool, Value::Bool(_)) | (Kind::Str, Value::String(_)) => Ok(()),
            _ => Err("this value has to keep its type".into()),
        }
    }

    /// An unlock and the entries it stands for show the same thing, whichever is edited.
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        if let Some(u) = self.unlock(leaf) {
            return view.pointer(&u.ptr).map_or(vec![], |v| u.kept_in_step(view, v));
        }
        self.shown_by.get(&leaf).into_iter().flatten().map(|&u| (self.unlocks[u].ptr.clone(), self.unlocks[u].value(view))).collect()
    }

    fn reshapes(&self, leaf: usize) -> bool {
        self.unlock(leaf).is_some()
    }

    fn agrees(&self, view: &Value, changes: &[(usize, Value)], other: &Value) -> Option<bool> {
        changes.iter().any(|(leaf, _)| self.unlock(*leaf).is_some()).then(|| {
            let mut want = view.clone();
            self.edits(view, changes).apply(&mut want);
            let shown = unlocks::shown(&want, &unlocks::list(&want));
            if let Some(m) = want.as_object_mut() {
                m.insert(unlocks::VIEW.into(), shown);
            }
            want == *other
        })
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let count = *d.first().ok_or("empty")? as usize;
    let mut p = P { d, i: 1, spans: vec![], editable: HashMap::new(), depth: 0 };
    let mut root = Map::new();
    for n in 0..count {
        let key = if count == 1 { "Game state".to_string() } else { format!("Value {}", n + 1) };
        let v = p.value(Some(&child("", &key)))?;
        root.insert(key, v);
    }
    if p.i != d.len() {
        return Err("unexpected data after the game state".into());
    }
    // Unwrap a single table so its fields become the top-level sections.
    let (mut view, mut editable): (Value, HashMap<String, usize>) = match root.into_iter().next() {
        Some((k, Value::Object(m))) if count == 1 => {
            let prefix = child("", &k);
            let editable = p.editable.into_iter().map(|(ptr, l)| (ptr[prefix.len()..].to_string(), l)).collect();
            (Value::Object(m), editable)
        }
        Some((k, v)) => (Value::Object(Map::from_iter([(k, v)])), p.editable),
        None => (Value::Object(Map::new()), p.editable),
    };
    let mut limits = limits_for(&editable);
    let unlocks = if count == 1 { unlocks::list(&view) } else { vec![] };
    let mut shown_by: HashMap<usize, Vec<usize>> = HashMap::new();
    if !unlocks.is_empty() && view.get(unlocks::VIEW).is_none() {
        for (i, u) in unlocks.iter().enumerate() {
            for leaf in u.places().iter().filter_map(|p| editable.get(p)) {
                shown_by.entry(*leaf).or_default().push(i);
            }
        }
        for (leaf, u) in (p.spans.len()..).zip(&unlocks) {
            let now = u.value(&view);
            match u.limits(&now) {
                Some(l) => drop(limits.insert(leaf, l)),
                // What is owned stays owned.
                None if now == Value::Bool(true) => continue,
                None => {}
            }
            editable.insert(u.ptr.clone(), leaf);
        }
        let shown = unlocks::shown(&view, &unlocks);
        if let Some(m) = view.as_object_mut() {
            m.insert(unlocks::VIEW.into(), shown);
        }
    }
    let backend = LuabinsBackend { raw: d.to_vec(), spans: p.spans, limits, unlocks, shown_by };
    Ok(TreeDoc::new(view, editable, "Supergiant game state", Box::new(backend)).with_note(
        crate::i18n::tx("Close the game before saving. Search for a resource or upgrade by name (Ctrl+F) \u{2014} the game state is large."),
    ))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn s(t: &str) -> Vec<u8> {
        [&[b'S'][..], &(t.len() as u32).to_le_bytes(), t.as_bytes()].concat()
    }

    fn num(n: f64) -> Vec<u8> {
        [&[b'N'][..], &n.to_le_bytes()].concat()
    }

    fn table(rows: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
        let mut out = vec![b'T', 0, 0, 0, 0];
        out.extend((rows.len() as u32).to_le_bytes());
        for (k, v) in rows {
            out.extend(s(k));
            out.extend(v);
        }
        out
    }

    /// A made-up Hades II game state (cards, keepsakes, vows, a few resources), as luabins.
    pub fn hades2_state() -> Vec<u8> {
        let card = |level: f64, unlocked: bool| {
            let mut rows = vec![("Level", num(level)), ("AdjacencyBonuses", table(vec![]))];
            if unlocked {
                rows.push(("Unlocked", vec![b'1']));
            }
            table(rows)
        };
        let game = table(vec![
            ("Resources", table(vec![("MetaCurrency", num(1000.0)), ("MemPointsCommon", num(50.0)), ("MetaCardPointsCommon", num(30.0))])),
            ("MetaUpgradeState", table(vec![("ChanneledCast", card(2.0, true)), ("HealthRegen", card(1.0, false)), ("CastCount", card(3.0, true))])),
            ("KeepsakeChambers", table(vec![("BonusMoneyKeepsake", num(127.0)), ("ReincarnationKeepsake", num(0.0))])),
            ("GiftPresentation", table(vec![("BonusMoneyKeepsake", vec![b'1'])])),
            ("ShrineUpgrades", table(vec![("EnemyDamageShrineUpgrade", num(2.0)), ("MinibossCountShrineUpgrade", num(0.0))])),
            ("MetaUpgradeLimitLevel", num(7.0)),
            ("EasyModeLevel", num(3.0)),
            ("CompletedRunsCache", num(12.0)),
        ]);
        let mut out = vec![1u8];
        out.extend(table(vec![("GameState", game)]));
        out
    }

    /// The same state inside a Supergiant save file.
    pub fn hades2_sample() -> Vec<u8> {
        let mut header = b"SGB1\0\0\0\0".to_vec();
        header.extend_from_slice(&[18, 0, 1, 0]);
        close(&header, &hades2_state())
    }

    #[test]
    fn hades2_limits_hold_what_the_game_checks() {
        let st = hades2_state();
        let mut doc = parse(&st).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), st);
        assert_eq!(doc.range("/GameState/MetaUpgradeState/ChanneledCast/Level"), Some((Value::from(0), Value::from(3))));
        assert!(doc.set("/GameState/MetaUpgradeState/ChanneledCast/Level", Value::from(4)).is_err());
        assert!(doc.set("/GameState/MetaUpgradeState/ChanneledCast/Level", Value::from(1.5)).is_err());
        doc.set("/GameState/MetaUpgradeState/ChanneledCast/Level", Value::from(3)).unwrap();
        doc.set("/GameState/MetaUpgradeState/HealthRegen/Unlocked", Value::from(true)).ok();
        assert!(doc.set("/GameState/ShrineUpgrades/EnemyDamageShrineUpgrade", Value::from(4)).is_err());
        doc.set("/GameState/ShrineUpgrades/EnemyDamageShrineUpgrade", Value::from(3)).unwrap();
        assert!(doc.set("/GameState/Resources/MetaCurrency", Value::from(500_000)).is_err());
        doc.set("/GameState/Resources/MetaCurrency", Value::from(499_888)).unwrap();
        doc.set("/GameState/KeepsakeChambers/BonusMoneyKeepsake", Value::from(500)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    /// A Hades II save with next to nothing in it.
    pub fn small_hades() -> Vec<u8> {
        let game = table(vec![
            ("Resources", table(vec![("MemPointsCommon", num(50.0))])),
            ("MetaUpgradeState", table(vec![])),
            ("WeaponsUnlocked", table(vec![])),
            ("WorldUpgradesAdded", table(vec![])),
        ]);
        let mut st = vec![1u8];
        st.extend(table(vec![("GameState", game)]));
        let mut header = b"SGB1\0\0\0\0".to_vec();
        header.extend_from_slice(&[18, 0, 1, 0]);
        close(&header, &st)
    }

    /// Unlocks are entries that aren't there until they're earned: added, taken out and read back.
    #[test]
    fn hades_unlocks_add_and_take_out_entries() {
        let yes = || vec![b'1'];
        let game = table(vec![
            ("Resources", table(vec![("MemPointsCommon", num(50.0))])),
            ("MetaUpgradeState", table(vec![("ChanneledCast", table(vec![("Level", num(1.0))]))])),
            ("TextLinesRecord", table(vec![])),
            ("WeaponsUnlocked", table(vec![("WeaponAxe", yes()), ("AxeRecoveryAspect2", yes()), ("AxeRecoveryAspect3", yes())])),
            ("WorldUpgradesAdded", table(vec![("WeaponAxe", yes()), ("AxeRecoveryAspect2", yes()), ("AxeRecoveryAspect3", yes())])),
        ]);
        let mut st = vec![1u8];
        st.extend(table(vec![("GameState", game), ("Last", s("one"))]));
        let mut doc = parse(&st).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), st);
        let axe = "/Unlocks/Weapons/Moonstone Axe";
        assert_eq!(doc.view.pointer(&format!("{axe}/Aspect of Melino\u{EB}")), Some(&Value::from(3)));
        assert!(!doc.editable.contains_key(&format!("{axe}/Unlocked")), "what is owned stays owned");
        assert!(doc.set(&format!("{axe}/Aspect of Melino\u{EB}"), Value::from(6)).is_err());
        doc.set(&format!("{axe}/Aspect of Melino\u{EB}"), Value::from(1)).unwrap();
        doc.set(&format!("{axe}/Aspect of Nergal"), Value::from(2)).unwrap();
        doc.set("/Unlocks/Familiars/Toula/Unlocked", Value::from(true)).unwrap();
        doc.set("/Unlocks/Arcana/The Sorceress", Value::from(true)).unwrap();
        doc.set("/Unlocks/Resources/Nectar", Value::from(7)).unwrap();
        doc.set("/GameState/Resources/MemPointsCommon", Value::from(60)).unwrap();
        doc.set("/Last", Value::from("two")).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(doc.agrees_with(&back));
        let g = back.view.pointer("/GameState").unwrap();
        let owned: Vec<&String> = g["WeaponsUnlocked"].as_object().unwrap().keys().collect();
        assert_eq!(owned, ["WeaponAxe", "AxeRallyAspect", "AxeRallyAspect2"]);
        assert_eq!(g["WeaponsUnlocked"], g["WorldUpgradesAdded"]);
        assert_eq!(g["TextLinesRecord"]["CharonGrantsHiddenAspect01"], true);
        assert_eq!(g["FamiliarsUnlocked"]["CatFamiliar"], true);
        assert_eq!(g["MetaUpgradeState"]["ChanneledCast"]["Unlocked"], true);
        assert_eq!((&g["Resources"]["GiftPoints"], &g["Resources"]["MemPointsCommon"], &back.view["Last"]), (&Value::from(7), &Value::from(60), &Value::from("two")));
        doc.set("/GameState/Resources/MemPointsCommon", Value::from(61)).unwrap();
        assert!(!doc.agrees_with(&back));
    }

    /// Editing an entry itself moves the unlock shown for it, and the other way round.
    #[test]
    fn hades_unlocks_follow_their_entries() {
        let game = table(vec![
            ("MetaUpgradeState", table(vec![("ChanneledCast", table(vec![("Unlocked", vec![b'1'])]))])),
            ("WeaponsUnlocked", table(vec![("WeaponAxe", vec![b'1'])])),
            ("WorldUpgradesAdded", table(vec![("WeaponAxe", vec![b'1'])])),
        ]);
        let mut st = vec![1u8];
        st.extend(table(vec![("GameState", game)]));
        let mut doc = parse(&st).unwrap();
        doc.set("/GameState/MetaUpgradeState/ChanneledCast/Unlocked", Value::from(false)).unwrap();
        assert_eq!(doc.view.pointer("/Unlocks/Arcana/The Sorceress"), Some(&Value::from(false)));
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);

        let game = table(vec![
            ("WeaponsUnlocked", table(vec![("SwordWeapon", vec![b'1'])])),
            ("WeaponUnlocks", table(vec![("SwordWeapon", [vec![b'T', 1, 0, 0, 0, 0, 0, 0, 0], num(1.0), num(2.0)].concat())])),
            ("CosmeticsAdded", table(vec![])),
        ]);
        let mut st = vec![1u8];
        st.extend(table(vec![("GameState", game)]));
        let mut doc = parse(&st).unwrap();
        let (unlock, entry) = ("/Unlocks/Weapons/Stygian Blade/Aspect of Zagreus", "/GameState/WeaponUnlocks/SwordWeapon/1");
        for (edit, other, n) in [(unlock, entry, 3), (entry, unlock, 4), (unlock, entry, 5)] {
            doc.set(edit, Value::from(n)).unwrap();
            assert_eq!(doc.view.pointer(other), Some(&Value::from(n)));
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(back.view, doc.view);
        }
    }

    /// Hades numbers a weapon's aspects, and work comes in steps.
    #[test]
    fn hades_aspects_go_by_number() {
        let game = table(vec![
            ("WeaponsUnlocked", table(vec![("SwordWeapon", vec![b'1'])])),
            ("WeaponUnlocks", table(vec![("SwordWeapon", [vec![b'T', 1, 0, 0, 0, 0, 0, 0, 0], num(1.0), num(2.0)].concat())])),
            ("Cosmetics", table(vec![])),
            ("CosmeticsAdded", table(vec![])),
        ]);
        let mut st = vec![1u8];
        st.extend(table(vec![("GameState", game), ("TextLinesRecord", table(vec![]))]));
        let mut doc = parse(&st).unwrap();
        doc.set("/Unlocks/Weapons/Stygian Blade/Aspect of Zagreus", Value::from(5)).unwrap();
        doc.set("/Unlocks/Weapons/Stygian Blade/Aspect of Arthur", Value::from(1)).unwrap();
        doc.set("/Unlocks/Weapons/Twin Fists/Aspect of Talos", Value::from(3)).unwrap();
        doc.set("/Unlocks/Contractor/Plunder 2", Value::from(true)).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(doc.agrees_with(&back));
        let g = back.view.pointer("/GameState").unwrap();
        assert_eq!(g["WeaponUnlocks"], serde_json::json!({"SwordWeapon": {"1": 5, "4": 1}, "FistWeapon": {"2": 3}}));
        assert_eq!(g["Cosmetics"], serde_json::json!({"ChallengeSwitches1": "pending", "ChallengeSwitches2": "pending"}));
        assert_eq!(back.view["TextLinesRecord"]["NyxRevealsArthurAspect01"], true);
    }

    #[test]
    fn edit_luabins_and_container() {
        let mut st = vec![1u8, b'T', 0, 0, 0, 0, 2, 0, 0, 0];
        st.extend(s("Gold"));
        st.push(b'N');
        st.extend(250f64.to_le_bytes());
        st.extend(s("Name"));
        st.extend(s("Mel"));
        let mut doc = parse(&st).unwrap();
        assert_eq!(doc.view.pointer("/Gold").unwrap(), 250);
        assert_eq!(doc.to_bytes().unwrap(), st);
        doc.set("/Gold", Value::from(9999)).unwrap();
        doc.set("/Name", Value::from("Melinoë")).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);

        let mut header = b"SGB1\0\0\0\0".to_vec();
        header.extend_from_slice(&[18, 0, 1, 0]);
        let file = close(&header, &out);
        let (h, back) = open(&file).unwrap();
        assert_eq!((&h[8..], back), (&header[8..], out));
    }

    #[test]
    #[ignore]
    fn real_hades_saves() {
        let dir = std::env::var("HADES_SAVES").unwrap_or_else(|_| format!("{}\\Saved Games\\Hades II", std::env::var("USERPROFILE").unwrap()));
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if !p.to_string_lossy().ends_with(".sav") {
                continue;
            }
            let d = std::fs::read(&p).unwrap();
            let Some((h, state)) = open(&d) else {
                println!("{} not a full save", p.display());
                continue;
            };
            let doc = parse(&state).unwrap();
            println!("{} header {} state {} leaves {}", p.display(), h.len(), state.len(), doc.editable.len());
            assert_eq!(doc.to_bytes().unwrap(), state);
            let again = open(&close(&h, &state)).unwrap();
            assert_eq!(again.1, state);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("hades2_state", &hades2_state(), 30);
        crate::edit_fuzz::edits_hold("hades2_sample", &hades2_sample(), 30);
        crate::edit_fuzz::edits_hold("small_hades", &small_hades(), 30);
    }
}
