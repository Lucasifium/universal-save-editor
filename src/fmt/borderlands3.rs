//! Borderlands 3 characters (`<n>.sav`, PC).
//!
//! An Unreal "GVAS" header (versions, build, custom format GUIDs, the save type
//! `OakSaveGame`), the payload's length, then the payload: a protobuf message
//! (`OakSave.Character`) under a rolling XOR. Each byte is XORed with a fixed 32-byte key
//! and with the (encrypted) byte 32 places before it, or a fixed prefix for the first 32.
//! There's no checksum. An edit rewrites the fields it touches, then the payload is
//! encrypted again and its length updated; the header is copied as it was.
//!
//! Tiny Tina's Wonderlands uses the same encryption and protobuf, under the save type
//! `BPSaveGame_Default_C` (build id `DAFFODIL-…`); it has its own experience curve, a
//! level cap of 40, gold and moon orbs, and spell ammo.
//!
//! Keys, header layout, currency hashes, the experience table, SDU limits and item flags
//! from apocalyptech's bl3-cli-saveedit (zlib); field numbers from the published
//! OakSave protobuf schema (gibbed's Borderlands3Protos, facts only). Wonderlands: the
//! experience formula and the save type from TTWLSaveEditor (GPL-3.0).

use super::bl3_gear;
use super::borderlands::pb;
use crate::tree::{Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const PREFIX: [u8; 32] = [
    0x71, 0x34, 0x36, 0xB3, 0x56, 0x63, 0x25, 0x5F, 0xEA, 0xE2, 0x83, 0x73, 0xF4, 0x98, 0xB8, 0x18, 0x2E, 0xE5, 0x42, 0x2E, 0x50, 0xA2, 0x0F, 0x49, 0x87, 0x24, 0xE6, 0x65, 0x9A, 0xF0, 0x7C, 0xD7,
];
const XOR: [u8; 32] = [
    0x7C, 0x07, 0x69, 0x83, 0x31, 0x7E, 0x0C, 0x82, 0x5F, 0x2E, 0x36, 0x7F, 0x76, 0xB4, 0xA2, 0x71, 0x38, 0x2B, 0x6E, 0x87, 0x39, 0x05, 0x02, 0xC6, 0xCD, 0xD8, 0xB1, 0xCC, 0xA1, 0x33, 0xF9, 0xB6,
];

const MONEY: u64 = 618_814_354;
const ERIDIUM: u64 = 3_679_636_065;
pub const MAX_LEVEL: i64 = 72;

/// Experience needed for each level (1 to 72).
const XP: [u64; 72] = [
    0, 358, 1241, 2850, 5376, 8997, 13886, 20208, 28126, 37798, 49377, 63016, 78861, 97061, 117757, 141092, 167206, 196238, 228322, 263595, 302190, 344238, 389873, 439222,
    492414, 549578, 610840, 676325, 746158, 820463, 899363, 982980, 1071435, 1164850, 1263343, 1367034, 1476041, 1590483, 1710476, 1836137, 1967582, 2104926, 2248285,
    2397772, 2553501, 2715586, 2884139, 3059273, 3241098, 3429728, 3625271, 3827840, 4037543, 4254491, 4478792, 4710556, 4949890, 5196902, 5451701, 5714393, 5985086,
    6263885, 6550897, 6846227, 7149982, 7462266, 7783184, 8112840, 8451340, 8798786, 9155282, 9520932,
];

pub fn level_for(xp: u64) -> i64 {
    XP.iter().rposition(|&need| xp >= need).unwrap_or(0) as i64 + 1
}

/// Wonderlands: highest level, and the experience each level needs.
pub const WL_MAX_LEVEL: i64 = 40;

fn wl_xp(level: i64) -> u64 {
    if level <= 1 {
        0
    } else {
        ((level as f64).powf(2.8) * 65.0).ceil() as u64 - 65
    }
}

fn level_of(xp: u64, wl: bool) -> i64 {
    if wl {
        (1..=WL_MAX_LEVEL).rev().find(|&l| xp >= wl_xp(l)).unwrap_or(1)
    } else {
        level_for(xp)
    }
}

fn xp_of(level: i64, wl: bool) -> u64 {
    if wl {
        wl_xp(level)
    } else {
        XP[level as usize - 1]
    }
}

fn max_level(wl: bool) -> i64 {
    if wl {
        WL_MAX_LEVEL
    } else {
        MAX_LEVEL
    }
}

/// SDU object → (name, highest level).
const SDUS: [(&str, &str, i64); 8] = [
    ("SDU_Backpack", "Backpack", 13),
    ("SDU_AssaultRifle", "Assault rifle", 10),
    ("SDU_Pistol", "Pistol", 10),
    ("SDU_SniperRifle", "Sniper rifle", 13),
    ("SDU_Shotgun", "Shotgun", 10),
    ("SDU_Grenade", "Grenades", 10),
    ("SDU_SMG", "SMG", 10),
    ("SDU_Heavy", "Heavy weapons", 13),
];

const AMMO: [(&str, &str); 7] = [
    ("Resource_Ammo_AssaultRifle", "Assault rifle"),
    ("Resource_Ammo_Pistol", "Pistol"),
    ("Resource_Ammo_SniperRifle", "Sniper rifle"),
    ("Resource_Ammo_Sniper", "Sniper rifle"),
    ("Resource_Ammo_Shotgun", "Shotgun"),
    ("Resource_Ammo_Grenade", "Grenades"),
    ("Resource_Ammo_SMG", "SMG"),
];

const CLASSES: [(&str, &str, &str); 4] = [
    ("PlayerClassId_Siren", "Siren", "Amara"),
    ("PlayerClassId_Beastmaster", "Beastmaster", "FL4K"),
    ("PlayerClassId_Gunner", "Gunner", "Moze"),
    ("PlayerClassId_Operative", "Operative", "Zane"),
];

fn object(path: &str) -> &str {
    path.rsplit(['.', '/']).next().unwrap_or(path)
}

fn ammo_name(path: &str) -> String {
    let o = object(path);
    match AMMO.iter().find(|a| a.0 == o) {
        Some(a) => a.1.to_string(),
        None if o == "Resource_Ammo_Heavy" => "Heavy weapons".into(),
        None => o.trim_start_matches("Resource_Ammo_").replace('_', " "),
    }
}

/// Equipped slot object → name ("BPInvSlot_Weapon1" → "Weapon 1").
fn slot_name(path: &str) -> String {
    let o = object(path).trim_start_matches("BPInvSlot_");
    match o {
        "GrenadeMod" => "Grenade mod".into(),
        "ClassMod" => "Class mod".into(),
        _ => match o.strip_prefix("Weapon") {
            Some(n) if !n.is_empty() => format!("Weapon {n}"),
            _ => o.to_string(),
        },
    }
}

// ------------------------------------------------------------------ file layout

struct Layout {
    /// Where the payload length is; the payload follows it to the end of the file.
    len_at: usize,
    /// A Tiny Tina's Wonderlands save.
    wl: bool,
    /// A Borderlands 3 profile (`profile.sav`) rather than a character.
    profile: bool,
}

fn layout(d: &[u8]) -> Option<Layout> {
    if !d.starts_with(b"GVAS") {
        return None;
    }
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let fstring = |o: usize| -> Option<(String, usize)> {
        let n = i32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?);
        if !(0..=1024).contains(&n) {
            return None;
        }
        let n = n as usize;
        let s = d.get(o + 4..o + 4 + n)?;
        Some((String::from_utf8_lossy(s.strip_suffix(&[0]).unwrap_or(s)).into_owned(), o + 4 + n))
    };
    if u32_at(4)? != 2 {
        return None;
    }
    // Package version, engine version (3 × u16 + build), build id.
    let (build, at) = fstring(4 + 4 + 4 + 6 + 4)?;
    let count = u32_at(at + 4)? as usize;
    if count > 4096 {
        return None;
    }
    let (kind, at) = fstring(at + 8 + count * 20)?;
    let wl = kind == "BPSaveGame_Default_C" && build.starts_with("DAFFODIL");
    let profile = kind == "BP_DefaultOakProfile_C" && build.starts_with("OAK");
    if kind != "OakSaveGame" && !wl && !profile {
        return None;
    }
    let len = u32_at(at)? as usize;
    (at + 4 + len == d.len()).then_some(Layout { len_at: at, wl, profile })
}

pub fn looks(d: &[u8]) -> bool {
    layout(d).is_some()
}

/// Profiles use their own pair of keys.
const PROFILE_PREFIX: [u8; 32] = [
    0xD8, 0x04, 0xB9, 0x08, 0x5C, 0x4E, 0x2B, 0xC0, 0x61, 0x9F, 0x7C, 0x8D, 0x5D, 0x34, 0x00, 0x56, 0xE7, 0x7B, 0x4E, 0xC0, 0xA4, 0xD6, 0xA7, 0x01, 0x14, 0x15, 0xA9, 0x93, 0x1F, 0x27, 0x2C, 0x8F,
];
const PROFILE_XOR: [u8; 32] = [
    0xE8, 0xDC, 0x3A, 0x66, 0xF7, 0xEF, 0x85, 0xE0, 0xBD, 0x4A, 0xA9, 0x73, 0x57, 0x99, 0x30, 0x8C, 0x94, 0x63, 0x59, 0xA8, 0xC9, 0xAE, 0xD9, 0x58, 0x7D, 0x51, 0xB0, 0x1E, 0xBE, 0xD0, 0x77, 0x43,
];

fn keys(profile: bool) -> (&'static [u8; 32], &'static [u8; 32]) {
    if profile {
        (&PROFILE_PREFIX, &PROFILE_XOR)
    } else {
        (&PREFIX, &XOR)
    }
}

fn decrypt_with(p: &mut [u8], profile: bool) {
    let (prefix, xor) = keys(profile);
    for i in (0..p.len()).rev() {
        let k = if i < 32 { prefix[i] } else { p[i - 32] };
        p[i] ^= k ^ xor[i % 32];
    }
}

fn encrypt_with(p: &mut [u8], profile: bool) {
    let (prefix, xor) = keys(profile);
    for i in 0..p.len() {
        let k = if i < 32 { prefix[i] } else { p[i - 32] };
        p[i] ^= k ^ xor[i % 32];
    }
}

fn decrypt(p: &mut [u8]) {
    decrypt_with(p, false)
}

fn encrypt(p: &mut [u8]) {
    encrypt_with(p, false)
}

/// Gear edits on the list kept in field `num`: new serials by index, removals, and entries
/// to add after the list's last entry (already encoded as whole fields). In a character the
/// serial is field 1 of each entry (`wrapped`); in a profile's bank the entry is the serial.
/// Insertions come first in the patches, so one at the end of an edited entry sorts first.
fn gear_patches(top: &[pb::Field], proto_len: usize, num: u32, wrapped: bool, levels: &HashMap<usize, Vec<u8>>, removed: &HashSet<usize>, added: Vec<u8>) -> Result<Patches, String> {
    let mut patches = Patches::default();
    if !added.is_empty() {
        let at = pb::all(top, num).last().map_or(proto_len, |f| f.end);
        patches.add(at, at, added);
    }
    for (i, f) in pb::all(top, num).enumerate() {
        if removed.contains(&i) {
            patches.add(f.start, f.end, vec![]);
        } else if let Some(s) = levels.get(&i) {
            let body = if wrapped { pb::replace(f.bytes().ok_or("unreadable gear")?, 1, &pb::bytes_field(1, s)).ok_or("unreadable gear")? } else { s.clone() };
            patches.add(f.start, f.end, pb::bytes_field(num, &body));
        }
    }
    Ok(patches)
}

/// Shared gear edit targets of characters and profiles.
#[derive(Clone, Debug)]
enum Gear {
    /// The level of the `idx`th item, whose serial is `serial`.
    Level { idx: usize, serial: Arc<Vec<u8>> },
    Remove(usize),
    /// "BL3(…)" codes to add.
    Add,
}

fn gear_check(g: &Gear, v: &Value) -> Result<(), String> {
    match g {
        Gear::Level { .. } => {
            let n = whole(v)?;
            if !(1..=bl3_gear::MAX_LEVEL).contains(&n) {
                return Err(format!("must be between 1 and {}", bl3_gear::MAX_LEVEL));
            }
            Ok(())
        }
        Gear::Remove(_) => v.as_bool().map(|_| ()).ok_or_else(|| "expected yes or no".to_string()),
        Gear::Add => bl3_gear::import_codes(v.as_str().ok_or("expected text")?).map(|_| ()),
    }
}

/// Gear edits gathered from a list of changes.
#[derive(Default)]
struct GearEdits {
    levels: HashMap<usize, Vec<u8>>,
    removed: HashSet<usize>,
    added: Vec<Vec<u8>>,
}

impl GearEdits {
    fn take(&mut self, g: &Gear, v: &Value) -> Result<(), String> {
        gear_check(g, v)?;
        match g {
            Gear::Level { idx, serial } => {
                self.levels.insert(*idx, bl3_gear::with_level(serial, whole(v)?)?);
            }
            Gear::Remove(i) => {
                if v.as_bool() == Some(true) {
                    self.removed.insert(*i);
                }
            }
            Gear::Add => self.added = bl3_gear::import_codes(v.as_str().unwrap_or(""))?,
        }
        Ok(())
    }
}

/// An item's code follows its level.
fn gear_derived(g: &Gear, base: &str, view: &Value) -> Vec<(String, Value)> {
    let Gear::Level { idx, serial } = g else { return vec![] };
    let Some(lv) = view.pointer(&format!("{base}/{idx}/Level")).and_then(Value::as_i64) else { return vec![] };
    match bl3_gear::with_level(serial, lv).ok().and_then(|s| bl3_gear::gear_code(&s)) {
        Some(c) => vec![(format!("{base}/{idx}/Code"), c.into())],
        None => vec![],
    }
}

/// Name, maker, rarity, level and code of an item, and its level edit target when it can
/// be read.
fn gear_row(m: &mut Map<String, Value>, serial: &[u8], idx: usize) -> Option<Gear> {
    let it = bl3_gear::item(serial)?;
    m.insert("Name".into(), bl3_gear::name(&it).into());
    m.insert("Manufacturer".into(), bl3_gear::maker(&it).into());
    m.insert("Rarity".into(), bl3_gear::rarity(&it).into());
    m.insert("Level".into(), it.level.into());
    if let Some(c) = bl3_gear::gear_code(serial) {
        m.insert("Code".into(), c.into());
    }
    (it.level >= 1).then(|| Gear::Level { idx, serial: Arc::new(serial.to_vec()) })
}

/// An item serial: is its check right, and the serial format's version.
pub fn serial_ok(s: &[u8]) -> Option<(bool, u8)> {
    if s.len() < 8 {
        return None;
    }
    let seed = i32::from_be_bytes(s[1..5].try_into().ok()?);
    let mut t = s[5..].to_vec();
    if seed != 0 {
        let mut x = (seed >> 5) as u32 as u64;
        for b in t.iter_mut() {
            x = (x * 0x10A8_60C1) % 0xFFFF_FFFB;
            *b ^= x as u8;
        }
        let r = (seed as u32 & 31) as usize % t.len();
        t.rotate_right(r);
    }
    let mut h = flate2::Crc::new();
    h.update(&s[..5]);
    h.update(&[0xFF, 0xFF]);
    h.update(&t[2..]);
    let c = h.sum();
    Some((((c >> 16) ^ c) as u16 == u16::from_be_bytes([t[0], t[1]]), s[0]))
}

// ------------------------------------------------------------------ editable document

#[derive(Clone, Debug)]
enum Target {
    Experience,
    /// Shown from the experience; editing it sets the experience.
    Level,
    SkillPoints,
    /// A currency by its hash.
    Currency(u64),
    /// Ammo pool: index of the field-5 entry.
    Ammo(usize),
    /// SDU: index of the field-29 entry, highest level.
    Sdu(usize, i64),
    /// Backpack gear (field 10).
    Gear(Gear),
}

#[derive(Clone, Debug)]
struct Bl3Backend {
    file: Arc<Vec<u8>>,
    proto: Arc<Vec<u8>>,
    len_at: usize,
    wl: bool,
    targets: Vec<Target>,
}

fn whole(v: &Value) -> Result<i64, String> {
    v.as_i64().or_else(|| v.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64)).ok_or_else(|| "expected a whole number".to_string())
}

impl Bl3Backend {
    fn range(&self, t: &Target) -> (i64, i64) {
        match t {
            Target::Level => (1, max_level(self.wl)),
            Target::Experience | Target::SkillPoints | Target::Currency(_) => (0, i64::from(i32::MAX)),
            Target::Ammo(_) => (0, 99_999),
            Target::Sdu(_, max) => (0, *max),
            Target::Gear(Gear::Level { .. }) => (1, bl3_gear::MAX_LEVEL),
            Target::Gear(_) => (0, 1),
        }
    }
}

impl Backend for Bl3Backend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.file.to_vec());
        }
        let proto = self.proto.as_slice();
        let top = pb::fields(proto).ok_or("the character data couldn't be read")?;
        let bad = || "the character data couldn't be read".to_string();
        let mut patches = Patches::default();
        // A field-`num` entry with a field inside it replaced (or added).
        let rewrite = |f: &pb::Field, inner_num: u32, encoded: &[u8]| -> Result<Vec<u8>, String> {
            let msg = pb::replace(f.bytes().ok_or_else(bad)?, inner_num, encoded).ok_or_else(bad)?;
            Ok(pb::bytes_field(f.num, &msg))
        };
        let mut gear = GearEdits::default();
        for (leaf, v) in changes {
            let t = &self.targets[*leaf];
            if let Target::Gear(g) = t {
                gear.take(g, v)?;
                continue;
            }
            let n = whole(v)?;
            let (lo, hi) = self.range(t);
            if n < lo || n > hi {
                return Err(format!("must be between {lo} and {hi}"));
            }
            let n = n as u64;
            match t {
                Target::Level => {}
                Target::Experience => match pb::first(&top, 7) {
                    Some(f) => patches.add(f.start, f.end, pb::int_field(7, n)),
                    None => patches.add(proto.len(), proto.len(), pb::int_field(7, n)),
                },
                Target::SkillPoints => match pb::first(&top, 13) {
                    Some(f) => patches.add(f.start, f.end, rewrite(&f, 1, &pb::int_field(1, n))?),
                    None => patches.add(proto.len(), proto.len(), pb::bytes_field(13, &pb::int_field(1, n))),
                },
                Target::Currency(hash) => {
                    let found = pb::all(&top, 9).find(|f| f.bytes().and_then(pb::fields).is_some_and(|i| pb::first(&i, 1).and_then(|x| x.int()) == Some(*hash)));
                    match found {
                        Some(f) => patches.add(f.start, f.end, rewrite(&f, 2, &pb::int_field(2, n))?),
                        None => {
                            let mut e = pb::int_field(1, *hash);
                            e.extend(pb::int_field(2, n));
                            patches.add(proto.len(), proto.len(), pb::bytes_field(9, &e));
                        }
                    }
                }
                Target::Ammo(i) => {
                    let f = pb::all(&top, 5).nth(*i).ok_or_else(bad)?;
                    patches.add(f.start, f.end, rewrite(&f, 1, &pb::f32_field(1, n as f32))?);
                }
                Target::Sdu(i, _) => {
                    let f = pb::all(&top, 29).nth(*i).ok_or_else(bad)?;
                    patches.add(f.start, f.end, rewrite(&f, 1, &pb::int_field(1, n))?);
                }
                Target::Gear(_) => {}
            }
        }
        // Added gear: picked up after everything else, marked as seen.
        let mut next_pickup = pb::all(&top, 10).filter_map(|f| pb::first(&pb::fields(f.bytes()?)?, 2)?.int()).map(|n| n as i32).max().unwrap_or(0);
        let mut added = vec![];
        for s in &gear.added {
            next_pickup = next_pickup.wrapping_add(1);
            let mut e = pb::bytes_field(1, s);
            e.extend(pb::int_field(2, next_pickup as u32 as u64));
            e.extend(pb::int_field(3, 1));
            added.extend(pb::bytes_field(10, &e));
        }
        let mut all = gear_patches(&top, proto.len(), 10, true, &gear.levels, &gear.removed, added)?;
        // Equipped slots point at items by index: those after a removed item move up.
        if !gear.removed.is_empty() {
            for f in pb::all(&top, 11) {
                // proto3 leaves out an index of 0, so a slot without one holds the first item.
                let Some(idx) = f.bytes().and_then(pb::fields).map(|i| pb::first(&i, 1).and_then(|x| x.int()).unwrap_or(0)) else { continue };
                // A negative index (-1) is an empty slot.
                if idx > i32::MAX as u64 {
                    continue;
                }
                let before = gear.removed.iter().filter(|&&r| (r as u64) < idx).count() as u64;
                if gear.removed.contains(&(idx as usize)) {
                    return Err("equipped gear can't be removed".into());
                }
                if before > 0 {
                    patches.add(f.start, f.end, rewrite(&f, 1, &pb::int_field(1, idx - before))?);
                }
            }
        }
        all.append(patches);
        let mut payload = all.apply(proto)?;
        encrypt(&mut payload);
        let mut out = self.file[..self.len_at].to_vec();
        out.extend((payload.len() as u32).to_le_bytes());
        out.extend(payload);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        if let Target::Gear(g) = &self.targets[leaf] {
            return gear_check(g, v);
        }
        let n = whole(v)?;
        let (lo, hi) = self.range(&self.targets[leaf]);
        if n < lo || n > hi {
            return Err(format!("must be between {lo} and {hi}"));
        }
        Ok(())
    }

    /// Level and experience follow each other.
    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        match &self.targets[leaf] {
            Target::Gear(g) => gear_derived(g, "/Inventory", view),
            Target::Level => {
                let lv = view.pointer("/Character/Level").and_then(Value::as_i64).unwrap_or(1).clamp(1, max_level(self.wl));
                let xp = view.pointer("/Character/Experience").and_then(Value::as_u64).unwrap_or(0);
                if level_of(xp, self.wl) == lv {
                    return vec![];
                }
                vec![("/Character/Experience".into(), xp_of(lv, self.wl).into())]
            }
            Target::Experience => {
                let xp = view.pointer("/Character/Experience").and_then(Value::as_u64).unwrap_or(0);
                vec![("/Character/Level".into(), level_of(xp, self.wl).into())]
            }
            _ => vec![],
        }
    }

    fn reshapes(&self, leaf: usize) -> bool {
        // Gear levels too: after a removal the rows below move up, so their levels are
        // compared by row only when nothing was added or removed.
        matches!(self.targets[leaf], Target::Gear(_))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

pub const KIND: &str = "Borderlands 3 character";
pub const KIND_WL: &str = "Tiny Tina's Wonderlands character";

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let lay = layout(d).ok_or("not a Borderlands 3 or Wonderlands character")?;
    if lay.profile {
        return parse_profile(d, &lay);
    }
    let wl = lay.wl;
    let mut proto = d[lay.len_at + 4..].to_vec();
    decrypt(&mut proto);
    let top = pb::fields(&proto).ok_or("the character data couldn't be read (is this a console save?)")?;
    let class_path = pb::first(&top, 4).and_then(|f| f.bytes()).and_then(|b| pb::first(&pb::fields(b)?, 1)?.text()).ok_or("no character class")?;

    let mut view = Map::new();
    let mut editable = HashMap::new();
    let mut targets = vec![];
    let mut add = |view: &mut Map<String, Value>, group: &str, key: &str, v: Value, t: Option<Target>| {
        if let Some(t) = t {
            editable.insert(format!("/{}/{}", crate::tree::esc(group), crate::tree::esc(key)), targets.len());
            targets.push(t);
        }
        view.entry(group.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap().insert(key.to_string(), v);
    };
    let class = CLASSES.iter().find(|c| c.0 == object(&class_path));
    let (money_label, orb_label) = if wl { ("Gold", "Moon orbs") } else { ("Money", "Eridium") };
    let name = pb::first(&top, 43).and_then(|f| f.text()).unwrap_or_default();
    add(&mut view, "Character", "Name", name.into(), None);
    add(&mut view, "Character", "Class", class.map_or_else(|| object(&class_path).to_string(), |c| c.1.to_string()).into(), None);
    if !wl {
        add(&mut view, "Character", "Vault hunter", class.map_or("", |c| c.2).into(), None);
    }
    let xp = pb::first(&top, 7).and_then(|f| f.int()).unwrap_or(0);
    add(&mut view, "Character", "Level", level_of(xp, wl).into(), Some(Target::Level));
    add(&mut view, "Character", "Experience", xp.into(), Some(Target::Experience));
    let ability = pb::first(&top, 13).and_then(|f| f.bytes()).and_then(pb::fields);
    let points = ability.as_ref().and_then(|a| pb::first(a, 1)).and_then(|f| f.int()).unwrap_or(0);
    add(&mut view, "Character", "Skill points", points.into(), Some(Target::SkillPoints));
    add(&mut view, "Character", "Playthroughs completed", pb::first(&top, 15).and_then(|f| f.int()).unwrap_or(0).into(), None);

    let currencies: Vec<(u64, u64)> = pb::all(&top, 9)
        .filter_map(|f| {
            let i = pb::fields(f.bytes()?)?;
            Some((pb::first(&i, 1)?.int()?, pb::first(&i, 2).and_then(|x| x.int()).unwrap_or(0)))
        })
        .collect();
    for (hash, label) in [(MONEY, money_label), (ERIDIUM, orb_label)] {
        let n = currencies.iter().find(|c| c.0 == hash).map_or(0, |c| c.1);
        add(&mut view, "Currency", label, n.into(), Some(Target::Currency(hash)));
    }

    let mut seen = Map::new();
    for (i, f) in pb::all(&top, 5).enumerate() {
        let Some(inner) = f.bytes().and_then(pb::fields) else { continue };
        let Some(path) = pb::first(&inner, 2).and_then(|x| x.text()) else { continue };
        let amount = pb::first(&inner, 1).and_then(|x| x.f32()).unwrap_or(0.0);
        let key = crate::tree::insert_unique(&mut seen, &ammo_name(&path), Value::Null);
        add(&mut view, "Ammo", &key, super::borderlands::amount_value(amount), Some(Target::Ammo(i)));
    }
    let mut seen = Map::new();
    for (i, f) in pb::all(&top, 29).enumerate() {
        let Some(inner) = f.bytes().and_then(pb::fields) else { continue };
        let Some(path) = pb::first(&inner, 2).and_then(|x| x.text()) else { continue };
        let level = pb::first(&inner, 1).and_then(|x| x.int()).unwrap_or(0);
        let known = SDUS.iter().find(|s| s.0 == object(&path));
        let key = crate::tree::insert_unique(&mut seen, known.map_or(object(&path), |s| s.1), Value::Null);
        add(&mut view, "SDU upgrades", &key, level.into(), known.map(|s| Target::Sdu(i, s.2)));
    }

    // Equipped slots point at inventory entries by index.
    let mut slots: HashMap<u64, String> = HashMap::new();
    for f in pb::all(&top, 11) {
        let Some(inner) = f.bytes().and_then(pb::fields) else { continue };
        // proto3 leaves out an index of 0.
        let (idx, Some(path)) = (pb::first(&inner, 1).and_then(|x| x.int()).unwrap_or(0), pb::first(&inner, 3).and_then(|x| x.text())) else { continue };
        slots.insert(idx, slot_name(&path));
    }
    // One row per item (an unreadable one too, so rows line up with the save's list).
    // Borderlands 3 gear can have its level changed, be removed when it isn't equipped and
    // be shared as codes; Wonderlands gear (other tables) is only shown.
    let mut items = vec![];
    for (i, f) in pb::all(&top, 10).enumerate() {
        let inner = f.bytes().and_then(pb::fields).unwrap_or_default();
        let raw = pb::first(&inner, 1).and_then(|x| x.bytes()).unwrap_or_default();
        let flags = pb::first(&inner, 3).and_then(|x| x.int()).unwrap_or(0);
        let slot = slots.get(&(i as u64)).cloned();
        let mut m = Map::new();
        let level = if wl { None } else { gear_row(&mut m, raw, i) };
        m.insert("Slot".into(), slot.clone().unwrap_or_else(|| "Backpack".into()).into());
        m.insert("Favorite".into(), (flags & 2 != 0).into());
        m.insert("Junk".into(), (flags & 4 != 0).into());
        m.insert("Has skin".into(), pb::first(&inner, 4).is_some().into());
        let (ok, version) = serial_ok(raw).unwrap_or((false, 0));
        m.insert("Serial version".into(), version.into());
        m.insert("Serial check".into(), if ok { "OK" } else { "doesn't match" }.into());
        if let Some(g) = level {
            editable.insert(format!("/Inventory/{i}/Level"), targets.len());
            targets.push(Target::Gear(g));
        }
        if !wl && slot.is_none() {
            m.insert("Remove".into(), false.into());
            editable.insert(format!("/Inventory/{i}/Remove"), targets.len());
            targets.push(Target::Gear(Gear::Remove(i)));
        }
        items.push(Value::Object(m));
    }
    view.insert("Inventory".into(), Value::Array(items));
    if !wl {
        let mut add_gear = Map::new();
        add_gear.insert("Codes".into(), "".into());
        view.insert("Add gear".into(), Value::Object(add_gear));
        editable.insert("/Add gear/Codes".into(), targets.len());
        targets.push(Target::Gear(Gear::Add));
    }

    let backend = Bl3Backend { file: Arc::new(d.to_vec()), proto: Arc::new(proto), len_at: lay.len_at, wl, targets };
    let note = if wl {
        crate::i18n::tx("Level (set through experience), skill points, money, Eridium (moon orbs), ammo and SDU levels can be changed; the save is encrypted again when you save. \
         Items are shown, not edited. Turn off cloud saves for the game first, or the old save may come back.")
    } else {
        crate::i18n::tx("Level (set through experience), skill points, money, Eridium, ammo, SDU levels and the level of each piece of gear can be changed, gear can be added from codes or removed; the save is encrypted again when you save. Turn off cloud saves for the game first, or the old save may come back.")
    };
    Ok(TreeDoc::new(Value::Object(view), editable, if wl { KIND_WL } else { KIND }, Box::new(backend)).with_note(note))
}

// ------------------------------------------------------------------ profile

pub const KIND_PROFILE: &str = "Borderlands 3 profile";

/// Key kinds kept in the profile (field 136), by the hash of their inventory category
/// (`InventoryCategory_GoldenKey` and so on; hashes worked out as bl3-cli-saveedit does).
const KEYS: [(u64, &str); 5] = [
    (4_031_389_239, "Golden keys"),
    (2_268_671_775, "Diamond keys"),
    (3_707_609_395, "Vault Card 1 keys"),
    (182_401_352, "Vault Card 2 keys"),
    (3_896_398_502, "Vault Card 3 keys"),
];

/// Profile SDUs (field 143): object path, name, highest level.
const PROFILE_SDUS: [(&str, &str, i64); 2] = [("/Game/Pickups/SDU/SDU_Bank.SDU_Bank", "Bank", 28), ("/Game/Pickups/SDU/SDU_LostLoot.SDU_LostLoot", "Lost loot", 10)];

#[derive(Clone, Debug)]
enum PTarget {
    Key(u64),
    /// Unspent Guardian Rank tokens; the rank follows (rewards bought plus tokens).
    Tokens,
    /// Index into `PROFILE_SDUS`.
    Sdu(usize),
    /// Bank gear (field 137).
    Gear(Gear),
}

#[derive(Clone, Debug)]
struct ProfileBackend {
    file: Arc<Vec<u8>>,
    proto: Arc<Vec<u8>>,
    len_at: usize,
    targets: Vec<PTarget>,
    /// Tokens spent on Guardian Rank rewards, and the rank as saved.
    rewards: i64,
    rank: i64,
}

impl ProfileBackend {
    fn range(&self, t: &PTarget) -> (i64, i64) {
        match t {
            PTarget::Key(_) => (0, i64::from(i32::MAX)),
            PTarget::Tokens => (0, i64::from(i32::MAX) - self.rewards),
            PTarget::Sdu(i) => (0, PROFILE_SDUS[*i].2),
            PTarget::Gear(Gear::Level { .. }) => (1, bl3_gear::MAX_LEVEL),
            PTarget::Gear(_) => (0, 1),
        }
    }

    /// The rank once `tokens` are unspent: never lower than saved.
    fn rank_for(&self, tokens: i64) -> i64 {
        self.rank.max(self.rewards + tokens)
    }
}

impl Backend for ProfileBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok(self.file.to_vec());
        }
        let proto = self.proto.as_slice();
        let bad = || "the profile couldn't be read".to_string();
        let top = pb::fields(proto).ok_or_else(bad)?;
        let mut patches = Patches::default();
        let mut gear = GearEdits::default();
        for (leaf, v) in changes {
            let t = &self.targets[*leaf];
            if let PTarget::Gear(g) = t {
                gear.take(g, v)?;
                continue;
            }
            self.check(*leaf, v)?;
            let n = whole(v)? as u64;
            match t {
                PTarget::Key(hash) => {
                    let found = pb::all(&top, 136).find(|f| f.bytes().and_then(pb::fields).is_some_and(|i| pb::first(&i, 1).and_then(|x| x.int()) == Some(*hash)));
                    match found {
                        Some(f) => {
                            let msg = pb::replace(f.bytes().ok_or_else(bad)?, 2, &pb::int_field(2, n)).ok_or_else(bad)?;
                            patches.add(f.start, f.end, pb::bytes_field(136, &msg));
                        }
                        None => {
                            let mut e = pb::int_field(1, *hash);
                            e.extend(pb::int_field(2, n));
                            patches.add(proto.len(), proto.len(), pb::bytes_field(136, &e));
                        }
                    }
                }
                PTarget::Tokens => {
                    let f = pb::first(&top, 146).ok_or_else(bad)?;
                    let msg = pb::replace(f.bytes().ok_or_else(bad)?, 1, &pb::int_field(1, n)).ok_or_else(bad)?;
                    let msg = pb::replace(&msg, 3, &pb::int_field(3, self.rank_for(n as i64) as u64)).ok_or_else(bad)?;
                    patches.add(f.start, f.end, pb::bytes_field(146, &msg));
                }
                PTarget::Sdu(i) => {
                    let path = PROFILE_SDUS[*i].0;
                    let found = pb::all(&top, 143).find(|f| f.bytes().and_then(pb::fields).is_some_and(|x| pb::first(&x, 2).and_then(|y| y.text()).as_deref() == Some(path)));
                    match found {
                        Some(f) => {
                            let msg = pb::replace(f.bytes().ok_or_else(bad)?, 1, &pb::int_field(1, n)).ok_or_else(bad)?;
                            patches.add(f.start, f.end, pb::bytes_field(143, &msg));
                        }
                        None => {
                            let mut e = pb::int_field(1, n);
                            e.extend(pb::bytes_field(2, path.as_bytes()));
                            patches.add(proto.len(), proto.len(), pb::bytes_field(143, &e));
                        }
                    }
                }
                PTarget::Gear(_) => {}
            }
        }
        let added: Vec<u8> = gear.added.iter().flat_map(|s| pb::bytes_field(137, s)).collect();
        let mut all = gear_patches(&top, proto.len(), 137, false, &gear.levels, &gear.removed, added)?;
        all.append(patches);
        let mut payload = all.apply(proto)?;
        encrypt_with(&mut payload, true);
        let mut out = self.file[..self.len_at].to_vec();
        out.extend((payload.len() as u32).to_le_bytes());
        out.extend(payload);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let t = &self.targets[leaf];
        if let PTarget::Gear(g) = t {
            return gear_check(g, v);
        }
        let n = whole(v)?;
        let (lo, hi) = self.range(t);
        if n < lo || n > hi {
            return Err(format!("must be between {lo} and {hi}"));
        }
        Ok(())
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        match &self.targets[leaf] {
            PTarget::Gear(g) => gear_derived(g, "/Bank", view),
            PTarget::Tokens => {
                let n = view.pointer("/Guardian Rank/Tokens").and_then(Value::as_i64).unwrap_or(0);
                vec![("/Guardian Rank/Rank".into(), self.rank_for(n).into())]
            }
            _ => vec![],
        }
    }

    fn reshapes(&self, leaf: usize) -> bool {
        matches!(self.targets[leaf], PTarget::Gear(_))
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

fn parse_profile(d: &[u8], lay: &Layout) -> Result<TreeDoc, String> {
    let mut proto = d[lay.len_at + 4..].to_vec();
    decrypt_with(&mut proto, true);
    let top = pb::fields(&proto).ok_or("the profile couldn't be read (is this a console profile?)")?;
    let mut view = Map::new();
    let mut editable = HashMap::new();
    let mut targets = vec![];
    let mut put = |view: &mut Map<String, Value>, group: &str, key: &str, v: Value, t: Option<PTarget>| {
        if let Some(t) = t {
            editable.insert(format!("/{}/{}", crate::tree::esc(group), crate::tree::esc(key)), targets.len());
            targets.push(t);
        }
        view.entry(group.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut().unwrap().insert(key.to_string(), v);
    };
    let entries = |num: u32, key_field: u32, val_field: u32| -> Vec<(u64, u64)> {
        pb::all(&top, num)
            .filter_map(|f| {
                let i = pb::fields(f.bytes()?)?;
                Some((pb::first(&i, key_field)?.int()?, pb::first(&i, val_field).and_then(|x| x.int()).unwrap_or(0)))
            })
            .collect()
    };
    let keys = entries(136, 1, 2);
    for (hash, label) in KEYS {
        let n = keys.iter().find(|k| k.0 == hash).map_or(0, |k| k.1);
        put(&mut view, "Keys", label, n.into(), Some(PTarget::Key(hash)));
    }
    let gr = pb::first(&top, 146).and_then(|f| f.bytes()).and_then(pb::fields);
    let (mut rewards, mut rank) = (0i64, 0i64);
    if let Some(gr) = &gr {
        let int = |n: u32| pb::first(gr, n).and_then(|x| x.int()).unwrap_or(0) as i64;
        rewards = pb::all(gr, 2).filter_map(|f| pb::first(&pb::fields(f.bytes()?)?, 1)?.int()).map(|n| n as i64).sum();
        rank = int(3);
        put(&mut view, "Guardian Rank", "Rank", rank.into(), None);
        put(&mut view, "Guardian Rank", "Tokens", int(1).into(), Some(PTarget::Tokens));
        put(&mut view, "Guardian Rank", "Spent on rewards", rewards.into(), None);
    }
    let sdus: Vec<(String, u64)> = pb::all(&top, 143)
        .filter_map(|f| {
            let i = pb::fields(f.bytes()?)?;
            Some((pb::first(&i, 2)?.text()?, pb::first(&i, 1).and_then(|x| x.int()).unwrap_or(0)))
        })
        .collect();
    for (i, (path, label, _)) in PROFILE_SDUS.iter().enumerate() {
        let n = sdus.iter().find(|s| s.0 == *path).map_or(0, |s| s.1);
        put(&mut view, "SDU upgrades", label, n.into(), Some(PTarget::Sdu(i)));
    }
    let mut bank = vec![];
    for (i, f) in pb::all(&top, 137).enumerate() {
        let raw = f.bytes().unwrap_or_default();
        let mut m = Map::new();
        if let Some(g) = gear_row(&mut m, raw, i) {
            editable.insert(format!("/Bank/{i}/Level"), targets.len());
            targets.push(PTarget::Gear(g));
        }
        let (ok, _) = serial_ok(raw).unwrap_or((false, 0));
        m.insert("Serial check".into(), if ok { "OK" } else { "doesn't match" }.into());
        m.insert("Remove".into(), false.into());
        editable.insert(format!("/Bank/{i}/Remove"), targets.len());
        targets.push(PTarget::Gear(Gear::Remove(i)));
        bank.push(Value::Object(m));
    }
    view.insert("Bank".into(), Value::Array(bank));
    view.insert("Lost loot".into(), Value::from(pb::all(&top, 138).count()));
    let mut add_gear = Map::new();
    add_gear.insert("Codes".into(), "".into());
    view.insert("Add gear".into(), Value::Object(add_gear));
    editable.insert("/Add gear/Codes".into(), targets.len());
    targets.push(PTarget::Gear(Gear::Add));
    let backend = ProfileBackend { file: Arc::new(d.to_vec()), proto: Arc::new(proto), len_at: lay.len_at, targets, rewards, rank };
    Ok(TreeDoc::new(Value::Object(view), editable, KIND_PROFILE, Box::new(backend)).with_note(crate::i18n::tx(
        "Keys, Guardian Rank tokens, bank and lost loot SDU levels and bank gear can be changed; the profile is encrypted again when you save. Close the game first, and turn off cloud saves for it, or the old profile may come back.",
    )))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A synthetic BL3 save: header with two format GUIDs, then an encrypted character.
    pub(crate) fn sample() -> Vec<u8> {
        sample_of(b"OAK-TEST\0", b"OakSaveGame\0")
    }

    fn sample_of(build: &[u8], kind: &[u8]) -> Vec<u8> {
        let mut p = vec![];
        p.extend(pb::int_field(1, 3));
        p.extend(pb::bytes_field(4, &pb::bytes_field(1, b"/Game/PlayerCharacters/Gunner/PlayerClassId_Gunner.PlayerClassId_Gunner")));
        for (amount, res) in [(Some(120.0f32), "Resource_Ammo_Pistol"), (None, "Resource_Ammo_Heavy")] {
            let mut r = amount.map(|a| pb::f32_field(1, a)).unwrap_or_default();
            r.extend(pb::bytes_field(2, format!("/Game/GameData/Weapons/Ammo/{res}.{res}").as_bytes()));
            p.extend(pb::bytes_field(5, &r));
        }
        p.extend(pb::int_field(7, 30_000));
        let mut c = pb::int_field(1, MONEY);
        c.extend(pb::int_field(2, 500));
        p.extend(pb::bytes_field(9, &c));
        let mut s = vec![3u8, 0, 0, 0, 0, 0, 0];
        s.extend([7u8; 20]);
        let mut h = flate2::Crc::new();
        h.update(&s[..5]);
        h.update(&[0xFF, 0xFF]);
        h.update(&s[7..]);
        let c = h.sum();
        s[5..7].copy_from_slice(&(((c >> 16) ^ c) as u16).to_be_bytes());
        let mut it = pb::bytes_field(1, &s);
        it.extend(pb::int_field(3, 3));
        p.extend(pb::bytes_field(10, &it));
        p.extend(pb::bytes_field(10, &it));
        let mut eq = pb::int_field(1, 1);
        eq.extend(pb::bytes_field(3, b"/Game/Gear/Weapons/_Shared/_Design/InventorySlots/BPInvSlot_Weapon2.BPInvSlot_Weapon2"));
        p.extend(pb::bytes_field(11, &eq));
        p.extend(pb::bytes_field(13, &pb::bytes_field(2, b"tree")));
        let mut sdu = pb::int_field(1, 2);
        sdu.extend(pb::bytes_field(2, b"/Game/Pickups/SDU/SDU_Backpack.SDU_Backpack"));
        p.extend(pb::bytes_field(29, &sdu));
        p.extend(pb::bytes_field(43, b"Tester"));
        let mut d = b"GVAS".to_vec();
        for v in [2u32, 516] {
            d.extend(v.to_le_bytes());
        }
        d.extend([4, 0, 20, 0, 3, 0, 1, 2, 3, 4]);
        let s = build;
        d.extend((s.len() as i32).to_le_bytes());
        d.extend(s);
        d.extend(3u32.to_le_bytes());
        d.extend(2u32.to_le_bytes());
        d.extend([0xAB; 40]);
        let s = kind;
        d.extend((s.len() as i32).to_le_bytes());
        d.extend(s);
        d.extend((p.len() as u32).to_le_bytes());
        encrypt(&mut p);
        d.extend(p);
        d
    }

    #[test]
    fn xor_round_trip() {
        let plain: Vec<u8> = (0..300u32).map(|i| (i * 7) as u8).collect();
        let mut e = plain.clone();
        encrypt(&mut e);
        assert_ne!(e, plain);
        decrypt(&mut e);
        assert_eq!(e, plain);
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        let v = &doc.view;
        assert_eq!(v.pointer("/Character/Class"), Some(&"Gunner".into()));
        assert_eq!(v.pointer("/Character/Level"), Some(&9.into()));
        assert_eq!(v.pointer("/Character/Skill points"), Some(&0.into()));
        assert_eq!(v.pointer("/Currency/Money"), Some(&500.into()));
        assert_eq!(v.pointer("/Currency/Eridium"), Some(&0.into()));
        assert_eq!(v.pointer("/Ammo/Pistol"), Some(&120.into()));
        assert_eq!(v.pointer("/Ammo/Heavy weapons"), Some(&0.into()));
        assert_eq!(v.pointer("/SDU upgrades/Backpack"), Some(&2.into()));
        assert_eq!(v.pointer("/Inventory/1/Slot"), Some(&"Weapon 2".into()));
        assert_eq!(v.pointer("/Inventory/0/Favorite"), Some(&true.into()));
        assert_eq!(v.pointer("/Inventory/0/Serial check"), Some(&"OK".into()));
        assert_eq!(doc.to_bytes().unwrap(), d);
        // Values that weren't in the file (eridium, skill points, heavy ammo) are added.
        doc.set("/Currency/Eridium", 250.into()).unwrap();
        doc.set("/Currency/Money", 1_000_000.into()).unwrap();
        doc.set("/Character/Skill points", 4.into()).unwrap();
        doc.set("/Ammo/Heavy weapons", 12.into()).unwrap();
        doc.set("/SDU upgrades/Backpack", 13.into()).unwrap();
        doc.set("/Character/Level", 50.into()).unwrap();
        assert_eq!(doc.view.pointer("/Character/Experience"), Some(&3_429_728.into()));
        assert!(doc.set("/SDU upgrades/Backpack", 14.into()).is_err());
        let out = doc.to_bytes().unwrap();
        let at = layout(&d).unwrap().len_at;
        assert_eq!(out[..at], d[..at], "header kept");
        let again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
    }

    /// Wrap a payload in a GVAS header of the given build and save type.
    fn wrap(build: &[u8], kind: &[u8], mut p: Vec<u8>, profile: bool) -> Vec<u8> {
        let mut d = b"GVAS".to_vec();
        for v in [2u32, 516] {
            d.extend(v.to_le_bytes());
        }
        d.extend([4, 0, 20, 0, 3, 0, 1, 2, 3, 4]);
        d.extend((build.len() as i32).to_le_bytes());
        d.extend(build);
        d.extend(3u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        d.extend((kind.len() as i32).to_le_bytes());
        d.extend(kind);
        d.extend((p.len() as u32).to_le_bytes());
        encrypt_with(&mut p, profile);
        d.extend(p);
        d
    }

    #[test]
    fn character_gear() {
        use crate::fmt::bl3_gear::tests::serial;
        let mut p = pb::bytes_field(4, &pb::bytes_field(1, b"/Game/PlayerCharacters/Gunner/PlayerClassId_Gunner.PlayerClassId_Gunner"));
        p.extend(pb::int_field(7, 3_429_728));
        for (i, lv) in [20u64, 30, 40].iter().enumerate() {
            let mut it = pb::bytes_field(1, &serial(2, *lv, 77 + i as i32));
            it.extend(pb::int_field(2, 5 + i as u64));
            it.extend(pb::int_field(3, 1));
            p.extend(pb::bytes_field(10, &it));
        }
        // The third item is equipped.
        let mut eq = pb::int_field(1, 2);
        eq.extend(pb::bytes_field(3, b"/Game/Gear/Weapons/_Shared/_Design/InventorySlots/BPInvSlot_Weapon1.BPInvSlot_Weapon1"));
        p.extend(pb::bytes_field(11, &eq));
        let d = wrap(b"OAK-TEST\0", b"OakSaveGame\0", p, false);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = &doc.view;
        assert_eq!(v["Inventory"][0]["Name"], "White Dahl SMG");
        assert_eq!(v["Inventory"][0]["Rarity"], "Common");
        assert_eq!(v["Inventory"][1]["Level"], 30);
        assert_eq!(v["Inventory"][2]["Slot"], "Weapon 1");
        assert!(!doc.editable.contains_key("/Inventory/2/Remove"), "equipped gear stays");
        let code = v["Inventory"][1]["Code"].as_str().unwrap().to_string();
        doc.set("/Inventory/1/Level", 72.into()).unwrap();
        assert_ne!(doc.view["Inventory"][1]["Code"], code.as_str());
        doc.set("/Inventory/0/Remove", true.into()).unwrap();
        doc.set("/Add gear/Codes", code.clone().into()).unwrap();
        assert!(doc.set("/Add gear/Codes", "BL3(AwAAAAA=)".into()).is_err());
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert!(doc.agrees_with(&again));
        let inv = again.view["Inventory"].as_array().unwrap();
        assert_eq!(inv.len(), 3);
        assert_eq!(inv[0]["Level"], 72);
        // The equipped item moved up one place and its slot followed it.
        assert_eq!(inv[1]["Level"], 40);
        assert_eq!(inv[1]["Slot"], "Weapon 1");
        assert_eq!(inv[2]["Level"], 30);
        assert_eq!(inv[2]["Code"], code.as_str());
        assert!(inv.iter().all(|i| i["Serial check"] == "OK"));
        assert_eq!(again.view["Character"], doc.view["Character"]);
        // The added item is picked up after the others.
        let l = layout(&out).unwrap();
        let mut plain = out[l.len_at + 4..].to_vec();
        decrypt(&mut plain);
        let top = pb::fields(&plain).unwrap();
        let last = pb::all(&top, 10).last().unwrap();
        assert_eq!(pb::first(&pb::fields(last.bytes().unwrap()).unwrap(), 2).unwrap().int(), Some(8));
    }

    #[test]
    fn slot_without_index_holds_the_first_item() {
        use crate::fmt::bl3_gear::tests::serial;
        let mut p = pb::bytes_field(4, &pb::bytes_field(1, b"/Game/PlayerCharacters/Gunner/PlayerClassId_Gunner.PlayerClassId_Gunner"));
        for (i, lv) in [20u64, 30, 40].iter().enumerate() {
            let mut it = pb::bytes_field(1, &serial(2, *lv, 77 + i as i32));
            it.extend(pb::int_field(2, 5 + i as u64));
            p.extend(pb::bytes_field(10, &it));
        }
        let slot = |n: u8| format!("/Game/Gear/Weapons/_Shared/_Design/InventorySlots/BPInvSlot_Weapon{n}.BPInvSlot_Weapon{n}").into_bytes();
        // Item 0 (index left out, as proto3 writes 0), item 2, and an empty slot (-1).
        p.extend(pb::bytes_field(11, &pb::bytes_field(3, &slot(1))));
        let mut eq = pb::int_field(1, 2);
        eq.extend(pb::bytes_field(3, &slot(2)));
        p.extend(pb::bytes_field(11, &eq));
        let mut empty = pb::int_field(1, u64::MAX);
        empty.extend(pb::bytes_field(3, &slot(3)));
        p.extend(pb::bytes_field(11, &empty));
        let d = wrap(b"OAK-TEST\0", b"OakSaveGame\0", p, false);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Inventory"][0]["Slot"], "Weapon 1");
        assert!(!doc.editable.contains_key("/Inventory/0/Remove"), "equipped gear stays");
        doc.set("/Inventory/1/Remove", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        let inv = again.view["Inventory"].as_array().unwrap();
        assert_eq!(inv.len(), 2);
        assert_eq!((inv[0]["Level"].clone(), inv[0]["Slot"].clone()), (20.into(), "Weapon 1".into()));
        assert_eq!((inv[1]["Level"].clone(), inv[1]["Slot"].clone()), (40.into(), "Weapon 2".into()));
        // The empty slot is left as it was.
        let l = layout(&out).unwrap();
        let mut plain = out[l.len_at + 4..].to_vec();
        decrypt(&mut plain);
        let top = pb::fields(&plain).unwrap();
        let last = pb::all(&top, 11).last().unwrap();
        assert_eq!(pb::first(&pb::fields(last.bytes().unwrap()).unwrap(), 1).unwrap().int(), Some(u64::MAX));
    }

    #[test]
    fn profile() {
        use crate::fmt::bl3_gear::tests::serial;
        let mut p = vec![];
        let mut k = pb::int_field(1, KEYS[0].0);
        k.extend(pb::int_field(2, 12));
        p.extend(pb::bytes_field(136, &k));
        p.extend(pb::bytes_field(137, &serial(2, 50, 9)));
        p.extend(pb::bytes_field(137, &serial(2, 60, 0)));
        p.extend(pb::bytes_field(138, &serial(2, 60, 0)));
        let mut sdu = pb::int_field(1, 3);
        sdu.extend(pb::bytes_field(2, PROFILE_SDUS[0].0.as_bytes()));
        p.extend(pb::bytes_field(143, &sdu));
        let mut gr = pb::int_field(1, 4);
        let mut reward = pb::int_field(1, 10);
        reward.extend(pb::bytes_field(2, b"/Game/x"));
        gr.extend(pb::bytes_field(2, &reward));
        gr.extend(pb::int_field(3, 14));
        p.extend(pb::bytes_field(146, &gr));
        let d = wrap(b"OAK-PATCHWIN64-1\0", b"BP_DefaultOakProfile_C\0", p, true);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_PROFILE);
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = &doc.view;
        assert_eq!(v["Keys"]["Golden keys"], 12);
        assert_eq!(v["Keys"]["Diamond keys"], 0);
        assert_eq!(v["Guardian Rank"]["Rank"], 14);
        assert_eq!(v["SDU upgrades"]["Bank"], 3);
        assert_eq!(v["Lost loot"], 1);
        assert_eq!(v["Bank"][1]["Level"], 60);
        doc.set("/Keys/Golden keys", 999.into()).unwrap();
        doc.set("/Keys/Diamond keys", 5.into()).unwrap();
        doc.set("/Guardian Rank/Tokens", 100.into()).unwrap();
        assert_eq!(doc.view["Guardian Rank"]["Rank"], 110);
        doc.set("/SDU upgrades/Bank", 28.into()).unwrap();
        doc.set("/SDU upgrades/Lost loot", 10.into()).unwrap();
        assert!(doc.set("/SDU upgrades/Bank", 29.into()).is_err());
        doc.set("/Bank/0/Level", 72.into()).unwrap();
        doc.set("/Bank/1/Remove", true.into()).unwrap();
        let code = doc.view["Bank"][0]["Code"].as_str().unwrap().to_string();
        doc.set("/Add gear/Codes", code.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(doc.agrees_with(&again));
        let v = &again.view;
        assert_eq!(v["Keys"]["Golden keys"], 999);
        assert_eq!(v["Keys"]["Diamond keys"], 5);
        assert_eq!(v["Guardian Rank"]["Tokens"], 100);
        assert_eq!(v["Guardian Rank"]["Rank"], 110);
        assert_eq!(v["SDU upgrades"]["Bank"], 28);
        assert_eq!(v["SDU upgrades"]["Lost loot"], 10);
        let bank = v["Bank"].as_array().unwrap();
        assert_eq!(bank.len(), 2);
        assert!(bank.iter().all(|b| b["Level"] == 72 && b["Serial check"] == "OK"));
        assert_eq!(v["Lost loot"], 1);
    }

    #[test]
    fn wonderlands() {
        let d = sample_of(b"DAFFODIL-PATCHDIESEL-82\0", b"BPSaveGame_Default_C\0");
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_WL);
        assert_eq!(doc.view.pointer("/Currency/Gold"), Some(&500.into()));
        assert_eq!(doc.view.pointer("/Currency/Moon orbs"), Some(&0.into()));
        doc.set("/Character/Level", 40.into()).unwrap();
        assert_eq!(doc.view.pointer("/Character/Experience"), Some(&wl_xp(40).into()));
        assert!(doc.set("/Character/Level", 41.into()).is_err());
        doc.set("/Currency/Moon orbs", 99.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Currency/Moon orbs"), Some(&99.into()));
        assert_eq!(again.view.pointer("/Character/Level"), Some(&40.into()));
        assert_eq!(level_of(wl_xp(12), true), 12);
    }

    #[test]
    fn levels() {
        assert_eq!(level_for(0), 1);
        assert_eq!(level_for(357), 1);
        assert_eq!(level_for(358), 2);
        assert_eq!(level_for(3_429_728), 50);
        assert_eq!(level_for(u64::MAX), 72);
        assert!(!looks(b"GVAS"));
    }

    fn real_profile(f: &std::path::Path, raw: &[u8], d: &crate::formats::Decoded, doc: &TreeDoc) {
        use crate::formats::{decode_with, encode, Content, Options};
        let v = &doc.view;
        println!("{}: profile keys {} rank {} sdus {} bank {} lost loot {}", f.display(), v["Keys"], v["Guardian Rank"], v["SDU upgrades"], v["Bank"].as_array().unwrap().len(), v["Lost loot"]);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "unchanged profile writes back byte for byte");
        let bank = v["Bank"].as_array().unwrap();
        assert!(bank.iter().all(|b| b["Serial check"] == "OK" && b.get("Name").is_some()));
        let mut g = doc.clone();
        g.set("/Keys/Golden keys", 500.into()).unwrap();
        if g.editable.contains_key("/Guardian Rank/Tokens") {
            g.set("/Guardian Rank/Tokens", 20.into()).unwrap();
        }
        g.set("/SDU upgrades/Bank", 28.into()).unwrap();
        for i in 0..bank.len() {
            let k = format!("/Bank/{i}/Level");
            if g.editable.contains_key(&k) {
                g.set(&k, 65.into()).unwrap();
            }
        }
        if !bank.is_empty() {
            let code = g.view["Bank"][0]["Code"].as_str().unwrap().to_string();
            g.set("/Add gear/Codes", code.into()).unwrap();
            g.set("/Bank/0/Remove", true.into()).unwrap();
        }
        let out = encode(&d.layers, &Content::Tree(Box::new(g.clone()))).unwrap();
        let back = decode_with(&out, &Options::for_path(f));
        let Content::Tree(b) = &back.content else { panic!("edited profile doesn't open") };
        assert!(g.agrees_with(b));
        assert_eq!(b.view["Keys"]["Golden keys"], 500);
        assert_eq!(b.view["SDU upgrades"]["Bank"], 28);
        assert_eq!(b.view["Bank"].as_array().unwrap().len(), bank.len());
        assert!(b.view["Bank"].as_array().unwrap().iter().all(|x| x["Level"] == 65 && x["Serial check"] == "OK"));
    }

    /// Research aid: SAVE_EDITOR_BL3 = Borderlands 3 saves separated by `|`.
    #[test]
    #[ignore]
    fn real_saves() {
        use crate::formats::{decode_with, encode, Content, Options};
        let Ok(list) = std::env::var("SAVE_EDITOR_BL3") else { return };
        for f in list.split('|').map(std::path::PathBuf::from) {
            let raw = std::fs::read(&f).unwrap();
            let d = decode_with(&raw, &Options::for_path(&f));
            let Content::Tree(doc) = &d.content else {
                println!("{}: not opened (console?)", f.display());
                continue;
            };
            if doc.kind_name == KIND_PROFILE {
                real_profile(&f, &raw, &d, doc);
                continue;
            }
            assert_eq!(doc.kind_name, KIND);
            let v = &doc.view;
            println!("{}: {} {} L{} xp {} money {} eridium {} ammo {} sdu {} items {}", f.display(), v["Character"]["Name"], v["Character"]["Class"], v["Character"]["Level"], v["Character"]["Experience"], v["Currency"]["Money"], v["Currency"]["Eridium"], v["Ammo"], v["SDU upgrades"], v["Inventory"].as_array().unwrap().len());
            assert!(v["Inventory"].as_array().unwrap().iter().all(|i| i["Serial check"] == "OK"));
            assert_eq!(encode(&d.layers, &d.content).unwrap(), raw, "unchanged save writes back byte for byte");
            let mut doc = doc.as_ref().clone();
            let money = doc.view.pointer("/Currency/Money").and_then(Value::as_i64).unwrap();
            doc.set("/Currency/Money", (money + 1).into()).unwrap();
            doc.set("/Ammo/Pistol", 7.into()).unwrap();
            let out = encode(&d.layers, &Content::Tree(Box::new(doc.clone()))).unwrap();
            let back = decode_with(&out, &Options::for_path(&f));
            let Content::Tree(again) = &back.content else { panic!("edited save doesn't open") };
            assert_eq!(again.view, doc.view);
            assert_eq!(again.view.pointer("/Currency/Money").and_then(Value::as_i64), Some(money + 1));
            assert_eq!(again.view.pointer("/Ammo/Pistol"), Some(&7.into()));
            // Only the money entry (field 9) and an ammo entry (field 5) changed.
            let plain = |b: &[u8]| {
                let l = layout(b).unwrap();
                let mut p = b[l.len_at + 4..].to_vec();
                decrypt(&mut p);
                p
            };
            let (p0, p1) = (plain(&raw), plain(&out));
            assert_eq!(out[..layout(&out).unwrap().len_at], raw[..layout(&raw).unwrap().len_at]);
            let (t0, t1) = (pb::fields(&p0).unwrap(), pb::fields(&p1).unwrap());
            assert_eq!(t0.len(), t1.len());
            let changed: Vec<u32> = t0.iter().zip(&t1).filter(|(a, b)| p0[a.start..a.end] != p1[b.start..b.end]).map(|(a, _)| a.num).collect();
            assert!(changed.iter().all(|&n| n == 9 || n == 5) && changed.len() == 2, "{changed:?}");
            // Gear: every item readable, every level to 60, the first unequipped item removed,
            // one added from a code; everything reads back and equipped slots still match.
            let inv = v["Inventory"].as_array().unwrap();
            let named = inv.iter().filter(|i| i.get("Name").is_some()).count();
            println!("  gear: {} items, {} readable; e.g. {:?}", inv.len(), named, inv.iter().take(4).map(|i| (i["Name"].clone(), i["Rarity"].clone(), i["Level"].clone())).collect::<Vec<_>>());
            for f in pb::all(&t0, 10).take(3) {
                let s = pb::first(&pb::fields(f.bytes().unwrap()).unwrap(), 1).unwrap().bytes().unwrap().to_vec();
                let pl = crate::fmt::bl_serial::decrypt(&s).unwrap();
                println!("  serial header {} data {:?} check {:?}", s[0], [crate::fmt::bl_serial::bits(&pl, 56, 8), crate::fmt::bl_serial::bits(&pl, 64, 7)], serial_ok(&s));
            }
            // Development and other odd entries may not read; the rest must.
            assert!(named * 2 >= inv.len() || inv.len() < 10 && named == 0, "most items' serials read");
            let mut g = again.as_ref().clone();
            let levels: Vec<String> = g.editable.keys().filter(|k| k.starts_with("/Inventory/") && k.ends_with("/Level")).cloned().collect();
            for k in &levels {
                g.set(k, 60.into()).unwrap();
            }
            let code = inv.iter().find_map(|i| i["Code"].as_str()).map(str::to_string);
            if let Some(code) = &code {
                g.set("/Add gear/Codes", code.clone().into()).unwrap();
            }
            let rm = (0..inv.len()).find(|i| g.editable.contains_key(&format!("/Inventory/{i}/Remove")));
            if let Some(i) = rm {
                g.set(&format!("/Inventory/{i}/Remove"), true.into()).unwrap();
            }
            let out = encode(&d.layers, &Content::Tree(Box::new(g.clone()))).unwrap();
            let back = decode_with(&out, &Options::for_path(&f));
            let Content::Tree(b) = &back.content else { panic!("gear-edited save doesn't open") };
            assert!(g.agrees_with(b));
            let binv = b.view["Inventory"].as_array().unwrap();
            assert_eq!(binv.len(), inv.len() + usize::from(code.is_some()) - usize::from(rm.is_some()));
            assert!(binv.iter().all(|i| i["Serial check"] == "OK"), "{}", f.display());
            // Every level that could change did (one may have been removed); levelless entries stay.
            let at60 = binv.iter().filter(|i| i["Level"] == 60).count();
            assert!(at60 + usize::from(rm.is_some()) >= levels.len(), "{}", f.display());
            // (The added item keeps the level its code had; it comes last.)
            let kept = &binv[..binv.len() - usize::from(code.is_some())];
            let odd: Vec<&Value> = kept.iter().filter(|i| !(i.get("Level").is_none() || i["Level"] == 60 || i["Level"] == 0)).collect();
            assert!(odd.is_empty(), "{}: {odd:?}", f.display());
            let slots = |items: &[Value]| -> Vec<(String, Value)> { items.iter().filter(|i| i["Slot"] != "Backpack").map(|i| (i["Slot"].as_str().unwrap().to_string(), i["Code"].clone())).collect() };
            let mut before = slots(inv);
            let mut after = slots(binv);
            before.sort_by(|a, b| a.0.cmp(&b.0));
            after.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(before.iter().map(|x| &x.0).collect::<Vec<_>>(), after.iter().map(|x| &x.0).collect::<Vec<_>>(), "equipped slots kept");
        }
    }
}
