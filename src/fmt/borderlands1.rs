//! Borderlands (2009) character saves (`Save0001.sav` ...): the letters `WSG`, the version 2,
//! then a `PLYR` block of little-endian values and length-prefixed strings. Level, experience,
//! skill points, money, skills, ammunition and the item level of every piece of gear are read
//! in place by walking the block. Nothing is checksummed on PC.
//!
//! Gear is a list of items (nine part names) and one of weapons (fourteen), each followed by a
//! count, its quality and level (two bytes each) and the slot it is equipped in. Saves with the
//! add-ons keep both lists in a second place, the backpack section of the add-on block. The
//! stored level is two above the one the game shows. The Game of the Year Enhanced version
//! (PC and PlayStation 4) adds two marks after the slot, for junk and for locked gear.
//!
//! Layout follows Gibbed.Borderlands (Rick, zlib licence).

use super::borderlands::{level_xp, xp_level};
use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Borderlands save";

/// A length-prefixed string (a negative length counts UTF-16 characters); returns it and the end.
fn string(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?);
    let at = at + 4;
    if n == 0 {
        return Some((String::new(), at));
    }
    if n < 0 {
        let len = (n.unsigned_abs() as usize).saturating_mul(2);
        if len > 1 << 20 {
            return None;
        }
        let units: Vec<u16> = d.get(at..at + len)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some((String::from_utf16_lossy(&units).trim_end_matches('\0').to_string(), at + len))
    } else {
        let len = n as usize;
        if len > 1 << 20 {
            return None;
        }
        Some((String::from_utf8_lossy(d.get(at..at + len)?).trim_end_matches('\0').to_string(), at + len))
    }
}

/// The stored level of a piece of gear is this much above the one the game shows.
const GEAR_OFFSET: i64 = 2;
/// The words that start the add-on block's first section and its backpack section.
const ADDON: u32 = 0x4321_1234;
const BACKPACK: u32 = 0x234B_A901;

/// One item or weapon: the part names and where its three numbers start.
struct Gear {
    parts: Vec<String>,
    at: usize,
}

/// The number after `PLYR` in the original game and in the Enhanced one.
const ORIGINAL: u32 = 35;
const ENHANCED: u32 = 39;

/// A counted list of gear with `parts` names each; returns it and the end.
fn gear_list(d: &[u8], at: usize, parts: usize) -> Option<(Vec<Gear>, usize)> {
    let numbers = if u32_at(d, 11) == Some(ENHANCED) { 20 } else { 12 };
    let n = u32_at(d, at)? as usize;
    let mut p = at + 4;
    if n > 10_000 {
        return None;
    }
    let mut out = vec![];
    for _ in 0..n {
        let mut names = Vec::with_capacity(parts);
        for _ in 0..parts {
            let (s, q) = string(d, p)?;
            names.push(s);
            p = q;
        }
        d.get(p..p + numbers)?;
        out.push(Gear { parts: names, at: p });
        p += numbers;
    }
    Some((out, p))
}

/// The gear in the add-on block, when its sections and the backpack read exactly to their ends.
fn addon_gear(d: &[u8], from: usize) -> Option<Vec<Gear>> {
    let first = (from..d.len().checked_sub(3)?).find(|&p| u32_at(d, p) == Some(ADDON))?;
    let end = first.checked_add(u32_at(d, first.checked_sub(4)?)? as usize).filter(|&e| e <= d.len())?;
    let mut p = first;
    let mut found = None;
    while p < end {
        let (id, size) = (u32_at(d, p)?, u32_at(d, p + 4)? as usize);
        let next = (p + 8).checked_add(size).filter(|&n| n <= end)?;
        if id == BACKPACK {
            let (mut gear, q) = gear_list(d, p + 9, 9)?;
            let (weapons, q) = gear_list(d, q, 14)?;
            if q != next {
                return None;
            }
            gear.extend(weapons);
            found = Some(gear);
        }
        p = next;
    }
    found
}

/// "dlc3_gd_weap_UniqueParts.Title.TitleP_Torgue_Undertaker" → "Undertaker".
fn title(part: &str) -> String {
    let t = part.rsplit('.').next().unwrap_or(part);
    let t = ["TitleP_", "TitleM_", "Title_P_", "Title_", "Prefix_"].iter().find_map(|p| t.strip_prefix(p)).unwrap_or(t);
    let t = t.rsplit('_').next().unwrap_or(t);
    if t.starts_with("ComDeck") {
        return "Class Mod".into();
    }
    t.trim_end_matches(|c: char| c.is_ascii_digit()).to_string()
}

/// The words of a part name such as "CustomWeap_SMG" or "SandSMunitions".
fn spaced(name: &str) -> String {
    match name {
        "SandSMunitions" => "S&S Munitions".into(),
        "GrenadeModulator" => "Grenade mod".into(),
        "patrol_smg" => "SMG".into(),
        "support_machinegun" => "Machine gun".into(),
        _ if name.starts_with("CommandDeck") => "Class mod".into(),
        _ => crate::game_ui::words(name),
    }
}

fn add_gear(b: &mut Builder, gear: &[Gear]) {
    let mut seen = std::collections::HashMap::new();
    for g in gear {
        let last = |i: usize| g.parts.get(i).map(|s| s.rsplit('.').next().unwrap_or(s).to_string()).unwrap_or_default();
        let weapon = g.parts.len() == 14;
        let (prefix, name, maker) = if weapon { (12, 13, 1) } else { (7, 8, 6) };
        let kind = if weapon { last(2) } else { last(1) };
        let kind = kind.trim_start_matches("BSG_").trim_start_matches("WeaponType_").trim_start_matches("Item_");
        let part = |i: usize| g.parts.get(i).filter(|s| !s.is_empty() && *s != "None").map(|s| title(s)).filter(|t| t != "PrefixOverride" && t != "blank").unwrap_or_default();
        let mut label = [part(prefix), part(name)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        if label.is_empty() {
            label = spaced(kind);
        }
        let n = seen.entry(label.clone()).and_modify(|n| *n += 1).or_insert(1);
        if *n > 1 {
            label = format!("{label} ({n})");
        }
        let level = b.d.get(g.at + 6..g.at + 8).map_or(0, |v| i64::from(u16::from_le_bytes([v[0], v[1]])));
        b.info(&["Gear", &label, "Type"], spaced(kind));
        b.info(&["Gear", &label, "Maker"], spaced(&last(maker)));
        // Gear stored below the offset has no level to show.
        if level >= GEAR_OFFSET {
            let shown = level - GEAR_OFFSET;
            b.bits(&["Gear", &label, "Item level"], g.at + 6, Kind::U16, 0, 16, -GEAR_OFFSET, shown.min(1), TOP_LEVEL.max(shown));
        }
    }
}

/// The highest level the game gives.
const TOP_LEVEL: i64 = 69;

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && &d[..3] == b"WSG" && u32_at(d, 3) == Some(2) && &d[7..11] == b"PLYR" && matches!(u32_at(d, 11), Some(ORIGINAL | ENHANCED))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Borderlands save").into());
    }
    let bad = || "unexpected Borderlands save layout".to_string();
    let (class, mut p) = string(d, 15).ok_or_else(bad)?;
    let mut b = Builder::new(d);
    b.info(&["Character", "Class"], class);
    b.ranged(&["Character", "Level"], p, Kind::U32, 1, TOP_LEVEL).ok_or_else(bad)?;
    b.ranged(&["Character", "Experience"], p + 4, Kind::U32, 0, OPEN).ok_or_else(bad)?;
    b.ranged(&["Character", "Skill points"], p + 8, Kind::U32, 0, OPEN).ok_or_else(bad)?;
    b.ranged(&["Character", "Money"], p + 16, Kind::U32, 0, OPEN).ok_or_else(bad)?;
    p += 24;
    // Skills: name, level, experience, artifact mode.
    let n = u32_at(d, p).ok_or_else(bad)? as usize;
    p += 4;
    if n > 1000 {
        return Err(bad());
    }
    for _ in 0..n {
        let (name, q) = string(d, p).ok_or_else(bad)?;
        let name = name.rsplit('.').next().unwrap_or(&name);
        let name = crate::game_ui::words(name.trim_start_matches("Skill_").trim_start_matches("A_").trim_start_matches("SMG"));
        let name = if name == "Proficiency" { "SMG proficiency".to_string() } else { name };
        // Weapon proficiencies go up to 50.
        let top = if name.ends_with("proficiency") { 50 } else { 10 };
        b.ranged(&["Skills", &name, "Level"], q, Kind::U32, 0, top);
        p = q + 12;
    }
    p += 16;
    // Ammunition pools: name, pool, quantity (float), upgrade level.
    let n = u32_at(d, p).ok_or_else(bad)? as usize;
    p += 4;
    if n > 1000 {
        return Err(bad());
    }
    for _ in 0..n {
        let (_, q) = string(d, p).ok_or_else(bad)?;
        let (pool, q) = string(d, q).ok_or_else(bad)?;
        let pool = pool.rsplit('.').next().unwrap_or(&pool);
        // "Ammo_Combat_Rifle_Pool" is the combat rifle's.
        let pool = pool.trim_start_matches("Ammo_").trim_end_matches("_Pool").replace('_', " ");
        b.ranged(&["Ammunition", &pool, "Quantity"], q, Kind::F32Int, 0, OPEN);
        b.ranged(&["Ammunition", &pool, "Upgrade level"], q + 4, Kind::I32, 0, 9);
        p = q + 8;
    }
    // Items, backpack slots and weapon slots, weapons. Later versions of the game leave these
    // two lists empty and use the add-on block.
    if let Some((mut gear, q)) = gear_list(d, p, 9) {
        if let Some((weapons, q)) = gear_list(d, q + 8, 14) {
            gear.extend(weapons);
            gear.extend(addon_gear(d, q).unwrap_or_default());
            add_gear(&mut b, &gear);
        }
    }
    let mut doc = b.finish(KIND, Checksum::None).with_note(crate::i18n::tr("Close the game first."));
    doc.rule(std::sync::Arc::new(Levels));
    Ok(doc)
}

/// Level and experience follow each other, on the curve Borderlands 2 uses too.
#[derive(Debug)]
struct Levels;

impl crate::tree::Rules for Levels {
    fn derived(&self, ptr: &str, view: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
        let n = |p: &str| view.pointer(p).and_then(serde_json::Value::as_i64);
        let (Some(lv), Some(xp)) = (n("/Character/Level"), n("/Character/Experience")) else { return vec![] };
        let has = xp_level(xp, TOP_LEVEL);
        match ptr {
            "/Character/Level" if has != lv => vec![("/Character/Experience".into(), level_xp(lv).into())],
            "/Character/Experience" if has != lv => vec![("/Character/Level".into(), has.into())],
            _ => vec![],
        }
    }

    fn check(&self, _ptr: &str, _v: &serde_json::Value, _view: &serde_json::Value) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(out: &mut Vec<u8>, t: &str) {
        out.extend_from_slice(&((t.len() + 1) as i32).to_le_bytes());
        out.extend_from_slice(t.as_bytes());
        out.push(0);
    }

    /// A made-up save, and where the pack of its add-on block starts.
    fn sample(version: u32) -> (Vec<u8>, usize) {
        let mut d = b"WSG".to_vec();
        d.extend_from_slice(&2u32.to_le_bytes());
        d.extend_from_slice(b"PLYR");
        d.extend_from_slice(&version.to_le_bytes());
        s(&mut d, "gd_siren.Character");
        for v in [20u32, 5000, 3, 0, 1234, 1] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&1u32.to_le_bytes());
        s(&mut d, "gd_siren.Skills.Phasewalk");
        for v in [2u32, 10, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&[0u8; 16]);
        d.extend_from_slice(&1u32.to_le_bytes());
        s(&mut d, "name");
        s(&mut d, "d_resources.AmmoPools.Pistol");
        d.extend_from_slice(&80f32.to_le_bytes());
        d.extend_from_slice(&1i32.to_le_bytes());
        // One shield in the main list, one weapon in the add-on block.
        let gear = |d: &mut Vec<u8>, parts: &[&str], level: u16| {
            for t in parts {
                s(d, t);
            }
            d.extend_from_slice(&1u32.to_le_bytes());
            d.extend_from_slice(&5u16.to_le_bytes());
            d.extend_from_slice(&level.to_le_bytes());
            d.extend_from_slice(&1u32.to_le_bytes());
            if version == ENHANCED {
                d.extend_from_slice(&[0, 0, 0, 0, 1, 0, 0, 0]);
            }
        };
        d.extend_from_slice(&1u32.to_le_bytes());
        gear(&mut d, &["g", "gd_shields.A_Item.Item_Shield", "b", "l", "r", "m", "gd_manufacturers.Manufacturers.Tediore", "gd_shields.Prefix.Prefix_Max2_Hardened", "gd_shields.Title.Title_Shield"], 20);
        for v in [12u32, 4, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(b"story and echoes");
        let mut pack = vec![1u8];
        pack.extend_from_slice(&0u32.to_le_bytes());
        pack.extend_from_slice(&1u32.to_le_bytes());
        let mut parts = ["None"; 14];
        parts[1] = "gd_manufacturers.Manufacturers.SandSMunitions";
        parts[2] = "gd_weap_patrol_smg.A_Weapon.WeaponType_patrol_smg";
        parts[13] = "gd_weap_patrol_smg.Title.TitleM_Damage1_Stinger";
        gear(&mut pack, &parts, 33);
        let mut block = vec![];
        for (id, data) in [(ADDON, &[1u8][..]), (BACKPACK, &pack)] {
            block.extend_from_slice(&id.to_le_bytes());
            block.extend_from_slice(&(data.len() as u32).to_le_bytes());
            block.extend_from_slice(data);
        }
        d.extend_from_slice(&(block.len() as u32).to_le_bytes());
        let pack_at = d.len() + 9 + 8;
        d.extend_from_slice(&block);
        (d, pack_at)
    }

    /// The Enhanced version's two extra numbers are stepped over.
    #[test]
    fn enhanced_saves_read_the_same() {
        let (d, _) = sample(ENHANCED);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view, parse(&sample(ORIGINAL).0).unwrap().view);
        t.set("/Gear/Stinger/Item level", 69.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, t.view);
        assert!(parse(&sample(36).0).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(ORIGINAL).0, 30);
        crate::edit_fuzz::edits_hold("enhanced", &sample(ENHANCED).0, 30);
    }

    #[test]
    fn level_money_and_ammo_edit_in_place() {
        let (d, pack_at) = sample(ORIGINAL);
        // A backpack that doesn't end where its section does is left out.
        let mut odd = d.clone();
        odd[pack_at + 1..pack_at + 5].copy_from_slice(&7u32.to_le_bytes());
        let kept = parse(&odd).unwrap();
        assert_eq!(kept.view["Gear"].as_object().unwrap().len(), 1);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view.pointer("/Character/Money"), Some(&serde_json::Value::from(1234)));
        assert_eq!(t.view.pointer("/Skills/Phasewalk/Level"), Some(&serde_json::Value::from(2)));
        assert_eq!(t.view.pointer("/Ammunition/Pistol/Quantity"), Some(&serde_json::Value::from(80)));
        t.set("/Character/Money", serde_json::Value::from(999_999)).unwrap();
        t.set("/Character/Level", 30.into()).unwrap();
        assert_eq!(t.view["Character"]["Experience"], level_xp(30));
        assert_eq!(t.view["Gear"]["Hardened Shield"], serde_json::json!({"Type": "Shield", "Maker": "Tediore", "Item level": 18}));
        assert_eq!(t.view["Gear"]["Stinger"], serde_json::json!({"Type": "SMG", "Maker": "S&S Munitions", "Item level": 31}));
        assert!(t.set("/Gear/Stinger/Item level", 70.into()).is_err());
        t.set("/Gear/Stinger/Item level", 69.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&out).unwrap();
        assert_eq!(again.view, t.view);
        // The file holds two more than the level shown.
        assert!(out.windows(4).any(|w| w == [5, 0, 71, 0]));
    }
}
