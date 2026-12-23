//! Star Wars Jedi: Fallen Order (`SaveGame00.sav`, `Backup00.sav`, an Unreal Engine 4.21
//! save) and Star Wars Jedi: Survivor (`SaveGameNN.sav`, the same layout). The GVAS file holds one byte array, `CompressedActorRecords`, that is a zlib stream;
//! inflated it is a list of actor records, each with a `UniqueIdentifier` and a byte array
//! (`ActorData` or `ComponentData`) that is a property list of its own.
//!
//! The zlib part is opened behind the file's own GVAS header (as with Ace Combat 8's packed
//! data); the player's records are walked tag by tag so every number can be
//! patched in place. Skills, abilities and cosmetics are lists of names, so ticking one
//! changes the size of every block around it (see `splice`).

use super::fields::{Builder, Checksum, Kind};
use super::wasteland3_add::spaced;
use crate::tree::TreeDoc;
use std::io::{Read, Write};
use std::sync::Arc;

pub const KIND: &str = "Star Wars Jedi: Fallen Order / Survivor save";

/// Where the parts sit in the original file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    pub original: Arc<Vec<u8>>,
    /// The property value's size field, the array's element count, and the zlib bytes.
    size_at: usize,
    count_at: usize,
    start: usize,
    end: usize,
}

fn fstring(name: &str) -> Vec<u8> {
    let mut v = ((name.len() + 1) as i32).to_le_bytes().to_vec();
    v.extend_from_slice(name.as_bytes());
    v.push(0);
    v
}

fn find(d: &[u8], what: &[u8], from: usize) -> Option<usize> {
    d.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// The inflated actor records behind the GVAS header.
pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !d.starts_with(b"GVAS") || d.len() < 64 {
        return None;
    }
    let name = find(d, &fstring("CompressedActorRecords"), 0)?;
    let mut p = name + fstring("CompressedActorRecords").len();
    if d.get(p..p + fstring("ArrayProperty").len())? != fstring("ArrayProperty").as_slice() {
        return None;
    }
    p += fstring("ArrayProperty").len();
    let size_at = p;
    p += 8;
    if d.get(p..p + fstring("ByteProperty").len())? != fstring("ByteProperty").as_slice() {
        return None;
    }
    p += fstring("ByteProperty").len() + 1;
    let count_at = p;
    let n = u32_at(d, count_at)? as usize;
    let (start, end) = (count_at + 4, count_at + 4 + n);
    if u32_at(d, size_at)? as usize != n + 4 || end > d.len() || d.get(start)? != &0x78 {
        return None;
    }
    let mut inner = Vec::new();
    flate2::read::ZlibDecoder::new(&d[start..end]).take(LARGEST).read_to_end(&mut inner).ok()?;
    if inner.len() as u64 == LARGEST || !looks(&inner) {
        return None;
    }
    Some((Packed { original: Arc::new(d.to_vec()), size_at, count_at, start, end }, inner))
}

/// Whole journeys unpack to about 60 MB; anything past this isn't one.
const LARGEST: u64 = 0x2000_0000;

pub fn close(p: &Packed, inner: &[u8]) -> Result<Vec<u8>, String> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(inner).map_err(|e| e.to_string())?;
    let z = e.finish().map_err(|e| e.to_string())?;
    let o = &p.original;
    let mut out = o[..p.start].to_vec();
    out.extend_from_slice(&z);
    // The next property is the unpacked length, which the game reads to make room for it.
    let tag = [fstring("UncompressedActorRecordsSize"), fstring("UInt32Property"), 4u64.to_le_bytes().to_vec(), vec![0]].concat();
    let length_at = out.len() + tag.len();
    let told = o[p.end..].starts_with(&tag);
    out.extend_from_slice(&o[p.end..]);
    out[p.size_at..p.size_at + 4].copy_from_slice(&(z.len() as u32 + 4).to_le_bytes());
    out[p.count_at..p.count_at + 4].copy_from_slice(&(z.len() as u32).to_le_bytes());
    if told {
        out.get_mut(length_at..length_at + 4).ok_or("the save ends early")?.copy_from_slice(&(inner.len() as u32).to_le_bytes());
    }
    Ok(out)
}

/// The inflated stream starts with the `ActorRecords` array property.
pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&fstring("ActorRecords")) && d.len() > 4096 && crate::fmt::find_bytes(&d[..2048], b"RsActorRecord\0").is_some()
}

// ------------------------------------------------------------------ property walker

/// One property tag inside a byte array: where its value (or, for a boolean, its flag byte) is.
struct Prop {
    name: String,
    typ: String,
    at: usize,
    size: usize,
}

fn fstr(d: &[u8], p: usize) -> Option<(String, usize)> {
    let n = u32_at(d, p)? as i32;
    if n > 0 {
        let s = d.get(p + 4..p + 4 + n as usize)?;
        Some((String::from_utf8_lossy(&s[..s.len() - 1]).into_owned(), p + 4 + n as usize))
    } else if n == 0 {
        Some((String::new(), p + 4))
    } else {
        let len = (n.unsigned_abs() as usize).saturating_mul(2);
        d.get(p + 4..p + 4 + len)?;
        Some((String::new(), p + 4 + len))
    }
}

/// Structs whose value is plain bytes, not a list of properties.
fn plain_struct(name: &str) -> bool {
    matches!(name, "Vector" | "Quat" | "Rotator" | "Vector2D" | "Guid" | "LinearColor" | "DateTime" | "Timespan" | "IntPoint" | "GameplayTagContainer") || name.starts_with("RsBitfield")
}

fn walk(d: &[u8], p: usize, end: usize, out: &mut Vec<Prop>) {
    walk_at(d, p, end, out, 0);
}

fn walk_at(d: &[u8], mut p: usize, end: usize, out: &mut Vec<Prop>, depth: usize) {
    // A damaged file could nest without end, and each level takes stack space.
    if depth > 200 {
        return;
    }
    while p < end {
        let Some((name, q)) = fstr(d, p) else { return };
        if name == "None" || name.is_empty() {
            return;
        }
        let Some((typ, q)) = fstr(d, q) else { return };
        let (Some(size), Some(_idx)) = (u32_at(d, q), u32_at(d, q + 4)) else { return };
        let mut q = q + 8;
        let mut extra = String::new();
        match typ.as_str() {
            "StructProperty" => {
                let Some((s, n)) = fstr(d, q) else { return };
                extra = s;
                q = n + 16;
            }
            "ArrayProperty" | "SetProperty" | "ByteProperty" | "EnumProperty" => {
                let Some((s, n)) = fstr(d, q) else { return };
                extra = s;
                q = n;
            }
            "MapProperty" => {
                let Some((_, n)) = fstr(d, q) else { return };
                let Some((_, n)) = fstr(d, n) else { return };
                q = n;
            }
            _ => {}
        }
        if typ == "BoolProperty" {
            // The value is the byte in the tag, then the flags byte.
            out.push(Prop { name, typ, at: q, size: 1 });
            p = q + 2;
            continue;
        }
        q += 1;
        let size = size as usize;
        if q.saturating_add(size) > end {
            return;
        }
        out.push(Prop { name, typ: typ.clone(), at: q, size });
        if typ == "StructProperty" && !plain_struct(&extra) {
            walk_at(d, q, q + size, out, depth + 1);
        }
        p = q + size;
    }
}

/// The properties inside the byte array of the record `id` (`ActorData` or `ComponentData`).
fn record(d: &[u8], id: &str, from: usize, to: usize) -> Option<Vec<Prop>> {
    let key = [fstring("UniqueIdentifier"), fstring("StrProperty")].concat();
    let value = fstring(id);
    let mut at = from;
    while let Some(i) = find(d.get(..to.min(d.len()))?, &key, at) {
        // size + index (8 bytes) and a flags byte, then the id.
        let v = i + key.len() + 9;
        if d.get(v..v + value.len())? == value.as_slice() {
            let mut tags = Vec::new();
            walk(d, v + value.len(), to.min(d.len()), &mut tags);
            let a = tags.iter().find(|t| t.name == "ActorData" || t.name == "ComponentData")?;
            let (s, e) = (a.at + 4, a.at + a.size);
            let mut inner = Vec::new();
            walk(d, s, e, &mut inner);
            return Some(inner);
        }
        at = i + key.len();
    }
    None
}

// ------------------------------------------------------------------ lists of names

/// Where the size fields of every block around byte `target` are, outermost first. `p` is the
/// start of a run of property lists that ends at `end`.
fn blocks_around(d: &[u8], mut p: usize, end: usize, target: usize, out: &mut Vec<usize>, depth: usize) -> Option<()> {
    if depth > 64 {
        return None;
    }
    while p < end {
        let (name, q) = fstr(d, p)?;
        if name == "None" || name.is_empty() {
            p = q;
            continue;
        }
        let (typ, q) = fstr(d, q)?;
        let (size_at, size) = (q, u32_at(d, q)? as usize);
        let mut q = q + 8;
        let mut inner = String::new();
        match typ.as_str() {
            "StructProperty" => {
                (inner, q) = fstr(d, q)?;
                q += 16;
            }
            "ArrayProperty" | "SetProperty" | "ByteProperty" | "EnumProperty" => (inner, q) = fstr(d, q)?,
            "MapProperty" => {
                q = fstr(d, q)?.1;
                q = fstr(d, q)?.1;
            }
            "BoolProperty" => {
                p = q + 2;
                continue;
            }
            _ => {}
        }
        q += 1;
        let next = q.checked_add(size).filter(|n| *n <= end)?;
        if !(q..next).contains(&target) {
            p = next;
            continue;
        }
        out.push(size_at);
        if target == q {
            return Some(());
        }
        let start = match (typ.as_str(), inner.as_str()) {
            ("StructProperty", _) => q,
            ("ArrayProperty", "ByteProperty") => {
                out.push(q);
                q + 4
            }
            ("ArrayProperty", "StructProperty") => {
                // The list's own tag: name, type, size, index, struct, guid and a flag.
                let i = fstr(d, fstr(d, q + 4)?.1)?.1;
                out.push(i);
                fstr(d, i + 8)?.1 + 17
            }
            _ => return None,
        };
        return blocks_around(d, start, next, target, out, depth + 1);
    }
    None
}

/// Puts `new` in place of the `size` bytes of the property value at `at`, and corrects the size
/// of every block around it.
fn splice(d: &mut Vec<u8>, at: usize, size: usize, new: Vec<u8>) -> Option<()> {
    let mut sizes = vec![];
    blocks_around(d, 0, d.len(), at, &mut sizes, 0)?;
    for s in sizes {
        let n = (u32_at(d, s)? as usize).checked_sub(size)?.checked_add(new.len())?;
        d[s..s + 4].copy_from_slice(&u32::try_from(n).ok()?.to_le_bytes());
    }
    d.splice(at..at + size, new);
    Some(())
}

/// How a list of names is written.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// One text: "(LeapUnlock, LeapDistance)".
    Flags,
    /// A count, then the names.
    Names,
}

/// Things a save can have unlocked: which list they are in and what they are called there.
struct Unlocks {
    survivor: bool,
    path: Vec<&'static str>,
    record: &'static str,
    list: String,
    form: Form,
    /// Goes before each id to make the name in the list.
    prefix: &'static str,
    ids: Vec<&'static str>,
}

fn unlocks() -> &'static [Unlocks] {
    static ALL: std::sync::OnceLock<Vec<Unlocks>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let row = |line: &'static str| {
            let mut f = line.split('\t');
            let (kind, part, ids) = (f.next()?, f.next()?, f.next()?.split('|').collect());
            let (path, record, list, form, prefix) = match kind {
                "abilities" | "sv-abilities" => (vec!["Abilities"], PLAYER, "LoadoutFlags", Form::Flags, ""),
                "upgrades" => (vec!["Skills"], PLAYER, "UpgradeFlags", Form::Flags, ""),
                "sv-upgrades" => (vec!["Skills"], PLAYER, "HeroUpgradeTags", Form::Names, "HeroUpgrades."),
                "sv-perks" => (vec!["Perks"], GAME, "LevelTags", Form::Names, "ForceCharms."),
                "sv-cosmetic" => (vec!["Cosmetics", part], GAME, "LevelTags", Form::Names, "Customization."),
                _ => {
                    let shown = COSMETICS.iter().find(|c| c.0 == part)?.1;
                    let list = format!("Unlocked_{part}");
                    return Some(Unlocks { survivor: false, path: vec!["Cosmetics", shown], record: WARDROBE, list, form: Form::Names, prefix: "Enum_Cosmetics::NewEnumerator", ids });
                }
            };
            Some(Unlocks { survivor: kind.starts_with("sv-"), path, record, list: list.into(), form, prefix, ids })
        };
        include_str!("data/jedi_unlocks.tsv").lines().filter_map(row).collect()
    })
}

/// Fallen Order's lists of cosmetics, whose entries are only numbered.
const COSMETICS: [(&str, &str); 8] = [
    ("Emitters", "Lightsaber emitters"),
    ("Switches", "Lightsaber switches"),
    ("Sleeves", "Lightsaber sleeves"),
    ("Metal", "Lightsaber metals"),
    ("PonchoSkins", "Ponchos"),
    ("OutfitSkin", "Outfits"),
    ("BD1Skins", "BD-1 colors"),
    ("MantisSkins", "Mantis paints"),
];

impl Unlocks {
    /// The list in this save: where its value is, how long it is, and the names in it.
    fn find(&self, d: &[u8]) -> Option<(usize, usize, Vec<String>)> {
        let props = record(d, self.record, 0, WINDOW)?;
        let p = props.iter().find(|p| p.name == self.list)?;
        let v = d.get(p.at..p.at + p.size)?;
        let names = match self.form {
            Form::Flags => {
                let (text, end) = fstr(v, 0)?;
                let inside = text.strip_prefix('(')?.strip_suffix(')')?;
                (end == v.len()).then_some(())?;
                inside.split(", ").filter(|s| !s.is_empty()).map(String::from).collect()
            }
            Form::Names => {
                let (n, mut at) = (u32_at(v, 0)?, 4);
                let mut names = vec![];
                for _ in 0..n {
                    let (name, next) = fstr(v, at)?;
                    names.push(name);
                    at = next;
                }
                (at == v.len()).then_some(())?;
                names
            }
        };
        Some((p.at, p.size, names))
    }

    fn write(&self, names: &[String]) -> Vec<u8> {
        match self.form {
            Form::Flags => fstring(&format!("({})", names.join(", "))),
            Form::Names => (names.len() as u32).to_le_bytes().into_iter().chain(names.iter().flat_map(|n| fstring(n))).collect(),
        }
    }

    /// What the list calls entry `n`, and what a player would.
    fn shown(&self, n: usize) -> String {
        let id = self.ids[n];
        if self.prefix.starts_with("Enum") {
            return format!("{} {}", self.path[1], n + 1);
        }
        // "Customization.Hero.Hair.Mullet" is under Hair already.
        let id = match (self.prefix, id.split_once('.')) {
            ("ForceCharms.", Some((_, name))) => name,
            ("Customization.", Some(("Hero", rest))) => rest.split_once('.').map_or(rest, |r| r.1),
            ("Customization.", Some(("MaterialPack", rest))) => return spaced(&rest.replace("BD.", "BD-1: ")).replace("  ", " "),
            ("Customization.", Some((_, rest))) => return rest.split('.').map(spaced).collect::<Vec<_>>().join(": "),
            _ => id,
        };
        let id = id.trim_end_matches("Unlocked").trim_end_matches("Unlock").replace("Lightsber", "Lightsaber").replace("UnlockB", "B").replace("UnlockD", "D").replace("UnlockM", "M").replace("UnlockProbe", "Probe");
        let word = id.trim_end_matches(|c: char| c.is_ascii_digit());
        match id[word.len()..].parse::<u32>() {
            // "HackB1" is one droid's name, "MaxHealth01" the first step of a skill.
            Ok(k) if !word.ends_with('B') => format!("{} {k}", spaced(word)),
            _ => spaced(&id),
        }
    }
}

/// Offers a tick box for everything the save's own lists can hold.
fn offer(b: &mut Builder, d: &[u8]) {
    let survivor = record(d, PLAYER, 0, WINDOW).is_some_and(|p| p.iter().any(|p| p.name == "HeroUpgradeTags"));
    for (i, u) in unlocks().iter().enumerate().filter(|(_, u)| u.survivor == survivor) {
        let Some((_, _, have)) = u.find(d) else { continue };
        for (n, id) in u.ids.iter().enumerate() {
            let name = u.shown(n);
            let path: Vec<&str> = u.path.iter().copied().chain([name.as_str()]).collect();
            b.choose_at(&path, have.contains(&format!("{}{id}", u.prefix)), format!("{i}\t{id}"));
        }
    }
}

/// Writes the ticked and unticked names into their lists.
fn unlock(out: &mut Vec<u8>, picked: &[(Arc<str>, String)]) -> Result<(), String> {
    for (i, u) in unlocks().iter().enumerate() {
        let mine: Vec<(String, bool)> = picked
            .iter()
            .filter_map(|(tag, v)| {
                let (n, id) = tag.split_once('\t')?;
                (n.parse() == Ok(i)).then(|| (format!("{}{id}", u.prefix), v == "true"))
            })
            .collect();
        if mine.is_empty() {
            continue;
        }
        let gone = || "the save's lists aren't laid out as expected, so unlocks can't be changed".to_string();
        let (at, size, mut names) = u.find(out).ok_or_else(gone)?;
        names.retain(|n| !mine.contains(&(n.clone(), false)));
        for (name, on) in mine {
            if on && !names.contains(&name) {
                names.push(name);
            }
        }
        splice(out, at, size, u.write(&names)).ok_or_else(gone)?;
    }
    Ok(())
}

// ------------------------------------------------------------------ the screen's values

const PLAYER: &str = "BP_SwPlayerState_C";
const GAME: &str = "SwGameState_C";
const WARDROBE: &str = "BP_SwPlayerState_C:HC_Cosmetics";
/// The player's records are all this close to the start.
const WINDOW: usize = 0x40_0000;

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Jedi: Fallen Order save".into());
    }
    let player = record(d, PLAYER, 0, WINDOW).ok_or("the player's record wasn't found")?;
    let mut b = Builder::new(d);
    let int = |b: &mut Builder, path: &[&str], props: &[Prop], name: &str, hi: i64| {
        if let Some(p) = props.iter().find(|p| p.name == name && p.typ == "IntProperty" && p.size == 4) {
            b.ranged(path, p.at, Kind::I32, 0, hi);
        }
    };
    let part = |name: &str| record(d, &format!("{PLAYER}:{name}"), 0, WINDOW).unwrap_or_default();
    let fp = part("HC_ForcePoint");
    let g = "Skill points";
    int(&mut b, &[g, "Total skill points earned"], &fp, "TotalForcePointsEarned", 999);
    int(&mut b, &[g, "Unspent skill points"], &fp, "UnspentForcePoints", 999);
    if let Some(p) = fp.iter().find(|p| p.name == "CurrentXPCollected" && p.typ == "FloatProperty") {
        b.ranged(&[g, "XP collected toward the next point"], p.at, Kind::F32, 0, 99_999_999);
    }
    let g = "Health and Force";
    int(&mut b, &[g, "Stims carried"], &player, "HealthPotsCur", 99);
    int(&mut b, &[g, "Stim capacity"], &player, "HealthPotsMax", 99);
    int(&mut b, &[g, "Stim canisters found"], &part("HC_Collectibles"), "HealthPotCount", 10);
    for name in ["HealthMeterPickUps", "HealthPickUps"] {
        int(&mut b, &[g, "Health upgrades found"], &player, name, 99);
    }
    for name in ["ForceMeterPickUps", "ForcePickUps"] {
        int(&mut b, &[g, "Force upgrades found"], &player, name, 99);
    }
    int(&mut b, &[g, "Health upgrade fragments"], &player, "HealthMeterFractions", 99);
    int(&mut b, &[g, "Force upgrade fragments"], &player, "ForceMeterFractions", 99);
    int(&mut b, &[g, "Perk slots found"], &part("HC_ForceCharms"), "CollectedSlots", 7);
    let g = "Progress";
    int(&mut b, &[g, "Secrets collected"], &player, "CurrentCollectables", 9_999);
    int(&mut b, &[g, "Secrets in the game"], &player, "TotalCollectables", 9_999);
    int(&mut b, &[g, "Map sections explored"], &player, "CurrentMapSections", 9_999);
    int(&mut b, &[g, "Map sections in the game"], &player, "TotalMapSections", 9_999);
    int(&mut b, &[g, "Deaths"], &player, "NumDeaths", 999_999);
    int(&mut b, &[g, "Revives used"], &player, "TotalRevives", 999_999);
    offer(&mut b, d);
    Ok(b.finish_with(KIND, Checksum::None, Some(unlock)).with_note(crate::i18n::tx("Close the game first. Skill points are what the skill tree spends.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn prop(name: &str, typ: &str, size: u32, extra: &[u8], value: &[u8]) -> Vec<u8> {
        let mut v = fstring(name);
        v.extend(fstring(typ));
        v.extend(size.to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.extend(extra);
        v.push(0);
        v.extend(value);
        v
    }

    fn int(name: &str, v: i32) -> Vec<u8> {
        prop(name, "IntProperty", 4, &[], &v.to_le_bytes())
    }

    fn bytes_array(name: &str, body: &[u8]) -> Vec<u8> {
        let mut v = fstring(name);
        v.extend(fstring("ArrayProperty"));
        v.extend((body.len() as u32 + 4).to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.extend(fstring("ByteProperty"));
        v.push(0);
        v.extend((body.len() as u32).to_le_bytes());
        v.extend(body);
        v
    }

    fn unique(id: &str) -> Vec<u8> {
        let s = fstring(id);
        let mut v = fstring("UniqueIdentifier");
        v.extend(fstring("StrProperty"));
        v.extend((s.len() as u32).to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.push(0);
        v.extend(s);
        v
    }

    fn inner() -> Vec<u8> {
        let mut d = fstring("ActorRecords");
        d.extend(fstring("ArrayProperty"));
        d.extend(vec![0; 8]);
        d.extend(fstring("StructProperty"));
        d.push(0);
        d.extend(fstring("RsActorRecord"));
        d.extend(vec![0; 17]);
        d.extend(unique(PLAYER));
        let mut a = int("HealthPotsCur", 5);
        a.extend(int("HealthPotsMax", 7));
        a.extend(int("NumDeaths", 49));
        a.extend(fstring("None"));
        d.extend(bytes_array("ActorData", &a));
        d.extend(unique("BP_SwPlayerState_C:HC_ForcePoint"));
        let mut c = int("TotalForcePointsEarned", 48);
        c.extend(int("UnspentForcePoints", 3));
        c.extend(fstring("None"));
        d.extend(bytes_array("ComponentData", &c));
        d.extend(vec![0; 4096]);
        d
    }

    fn sample() -> Vec<u8> {
        packed(&inner())
    }

    fn packed(body: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
        e.write_all(body).unwrap();
        let z = e.finish().unwrap();
        let mut d = b"GVAS".to_vec();
        d.extend(vec![0; 60]);
        d.extend(bytes_array("CompressedActorRecords", &z));
        d.extend(prop("UncompressedActorRecordsSize", "UInt32Property", 4, &[], &(body.len() as u32).to_le_bytes()));
        d.extend(fstring("None"));
        d
    }

    #[test]
    fn skill_points_and_stims_are_written_and_packed_again() {
        let raw = sample();
        let (p, body) = open(&raw).expect("opens");
        let mut doc = parse(&body).expect("parses");
        assert_eq!(doc.view_and_editable().0.pointer("/Skill points/Unspent skill points").cloned(), Some(Value::from(3)));
        assert_eq!(doc.view_and_editable().0.pointer("/Health and Force/Stims carried").cloned(), Some(Value::from(5)));
        doc.set("/Skill points/Unspent skill points", Value::from(99)).unwrap();
        doc.set("/Health and Force/Stims carried", Value::from(12)).unwrap();
        let edited = doc.to_bytes().unwrap();
        let out = close(&p, &edited).unwrap();
        let (_, again) = open(&out).expect("opens again");
        let mut doc = parse(&again).unwrap();
        assert_eq!(doc.view_and_editable().0.pointer("/Skill points/Unspent skill points").cloned(), Some(Value::from(99)));
        assert_eq!(doc.view_and_editable().0.pointer("/Health and Force/Stims carried").cloned(), Some(Value::from(12)));
        assert_eq!(doc.view_and_editable().0.pointer("/Progress/Deaths").cloned(), Some(Value::from(49)));
    }

    fn boxed(name: &str, kind: &str, body: &[u8]) -> Vec<u8> {
        let mut head = fstring(kind);
        head.extend([0; 16]);
        prop(name, "StructProperty", body.len() as u32, &head, body)
    }

    /// Two actors laid out as the game does, with every block's size right.
    fn tree(survivor: bool, gap: usize) -> Vec<u8> {
        let names = |list: &[&str]| -> Vec<u8> { (list.len() as u32).to_le_bytes().into_iter().chain(list.iter().flat_map(|n| fstring(n))).collect() };
        let mut player = int("HealthPotsCur", 5);
        player.extend(boxed("LoadoutFlags", "RsBitfield_HeroLoadoutFlags", &fstring("(WallRunUnlocked, BoganoUnlocked)")));
        if survivor {
            player.extend(boxed("HeroUpgradeTags", "GameplayTagContainer", &names(&["HeroUpgrades.AutoDeflect", "HeroUpgrades.CiGUnlocked"])));
        } else {
            player.extend(boxed("UpgradeFlags", "RsBitfield_HeroUpgradeFlags", &fstring("(LeapUnlock)")));
        }
        player.extend(int("NumDeaths", 49));
        player.extend(fstring("None"));
        let mut wardrobe = prop("Unlocked_Emitters", "ArrayProperty", 0, &fstring("ByteProperty"), &[]);
        let list = names(&["Enum_Cosmetics::NewEnumerator22"]);
        let at = wardrobe.len() - 1 - fstring("ByteProperty").len() - 8;
        wardrobe[at..at + 4].copy_from_slice(&(list.len() as u32).to_le_bytes());
        wardrobe.extend(list);
        wardrobe.extend(fstring("None"));
        let mut game = boxed("LevelTags", "GameplayTagContainer", &names(&["ForceCharms.Combat.BlockCharm", "Shop.Item1", "Customization.Hero.Hair.JFO"]));
        game.extend(fstring("None"));
        let part = |id: &str, body: &[u8]| [unique(id), bytes_array("ComponentData", body), fstring("None")].concat();
        let list = |name: &str, kind: &str, items: &[Vec<u8>]| {
            let inside = boxed(name, kind, &items.concat());
            let body = [(items.len() as u32).to_le_bytes().to_vec(), inside].concat();
            prop(name, "ArrayProperty", body.len() as u32, &fstring("StructProperty"), &body)
        };
        let parts = list("SerializedComponents", "RsComponentRecord", &[part(WARDROBE, &wardrobe)]);
        let actor = |id: &str, body: &[u8], more: &[u8]| [unique(id), bytes_array("ActorData", body), more.to_vec(), fstring("None")].concat();
        let filler = actor("Filler", &vec![0; gap], &[]);
        let mut d = list("ActorRecords", "RsActorRecord", &[filler, actor(GAME, &game, &[]), actor(PLAYER, &player, &parts)]);
        d.extend(fstring("None"));
        d
    }

    #[test]
    fn unlocking_keeps_every_size_right() {
        // Survivor's records can start past the first quarter megabyte.
        for (survivor, gap) in [(false, 5000), (true, 0x5_0000)] {
            let d = tree(survivor, gap);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let set: &[(&str, bool)] = match survivor {
                false => &[("/Skills/Leap", false), ("/Skills/Throw", true), ("/Abilities/Double Jump", true), ("/Cosmetics/Lightsaber emitters/Lightsaber emitters 2", true)],
                true => &[("/Skills/Throw", true), ("/Perks/Block Charm", false), ("/Cosmetics/Hair/Mullet", true), ("/Cosmetics/BD-1/Body: Scrapper", true)],
            };
            for (at, on) in set {
                assert_eq!(doc.view_and_editable().0.pointer(at), Some(&Value::from(!on)), "{at}");
                doc.set(at, Value::from(*on)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            assert_ne!(out.len(), d.len());
            let (p, body) = open(&packed(&d)).unwrap();
            assert_eq!(body, d);
            let file = close(&p, &out).unwrap();
            assert_eq!(file[p.start + u32_at(&file, p.count_at).unwrap() as usize..], packed(&out)[p.start + u32_at(&file, p.count_at).unwrap() as usize..]);
            let mut again = parse(&open(&file).unwrap().1).unwrap();
            for (at, on) in set {
                assert_eq!(again.view_and_editable().0.pointer(at), Some(&Value::from(*on)), "{at}");
            }
            assert_eq!(again.view_and_editable().0.pointer("/Progress/Deaths"), Some(&Value::from(49)));
            // What the lists hold that the screen doesn't offer stays, and the sizes still add up.
            let text = String::from_utf8_lossy(&out).into_owned();
            assert!(text.contains("BoganoUnlocked") && text.contains("Shop.Item1"));
            let mut sizes = vec![];
            let deaths = out.windows(9).position(|w| w == b"NumDeaths").unwrap();
            let at = record(&out, PLAYER, 0, WINDOW).unwrap().iter().find(|p| p.name == "NumDeaths").unwrap().at;
            assert!(at > deaths && blocks_around(&out, 0, out.len(), at, &mut sizes, 0).is_some());
            assert_eq!(u32_at(&out, sizes[0]).unwrap() as usize + out.windows(15).position(|w| w == b"StructProperty\0").unwrap() + 16 + 9, out.len());
        }
    }

    #[test]
    fn every_unlock_has_a_name_of_its_own() {
        let mut seen = std::collections::HashSet::new();
        for u in unlocks() {
            for n in 0..u.ids.len() {
                let name = u.shown(n);
                assert!(!name.is_empty() && name.trim() == name, "{name}");
                assert!(seen.insert((u.survivor, u.path.clone(), name.clone())), "{:?} {name}", u.path);
            }
        }
        assert_eq!(unlocks().len(), 22);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("inner", &inner(), 30);
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
        crate::edit_fuzz::edits_hold("fallen order", &tree(false, 5000), 30);
        crate::edit_fuzz::edits_hold("survivor", &tree(true, 5000), 30);
    }
}

#[cfg(test)]
mod real {
    use super::*;

    /// Local check against a real save: `JFO_SAMPLE=<path> cargo test --release real_save -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_save() {
        let Ok(path) = std::env::var("JFO_SAMPLE") else { return };
        let raw = std::fs::read(path).unwrap();
        let (p, body) = open(&raw).expect("opens");
        let mut doc = parse(&body).expect("parses");
        println!("{}", serde_json::to_string_pretty(doc.view_and_editable().0).unwrap());
        let out = close(&p, &doc.to_bytes().unwrap()).unwrap();
        let (_, again) = open(&out).expect("reopens");
        assert_eq!(again, body);
    }
}
