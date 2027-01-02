//! King's Bounty II saves: an Unreal 4 save whose hero is one JSON text, with Unreal's own
//! `(Name=Value,...)` notation inside its strings. Only the changed numbers are replaced, and the
//! three sizes around the text follow. There is no checksum.

use super::uprops::{get, props4, text, u32_at, Prop, Props};
use crate::tree::{esc, int_in, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "King's Bounty II save";
const CLASS: &[u8] = b"/Script/KingsBounty2.SaveGameData\0";

/// (key, name, most); `None` is shown only. All the talent points a hero earns come to 128.
const HERO: [(&str, &str, Option<i64>); 6] =
    [("Level", "Level", None), ("Experience", "Experience", None), ("Gold", "Gold", Some(999_999_999)), ("Mana", "Mana", Some(999_999_999)), ("TalentPoints", "Talent points", Some(128)), ("TotalTalentPoints", "Talent points earned", None)];
const GEAR: [(&str, &str); 11] = [
    ("Helmet", "helmet"),
    ("Neck", "amulet"),
    ("Body", "armor"),
    ("Gloves", "gloves"),
    ("Belt", "belt"),
    ("Boots", "boots"),
    ("Ring", "ring"),
    ("Shield", "shield"),
    ("WeaponOne", "one-handed"),
    ("WeaponTwo", "two-handed"),
    ("Artefact", "artefact"),
];
const MOST_ITEMS: i64 = i32::MAX as i64;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(&d[..d.len().min(16 << 10)], CLASS).is_some()
}

#[derive(Clone, Debug)]
struct Back {
    d: Vec<u8>,
    /// Where the sizes of the hero's text and of the two structs around it are kept.
    sizes: [usize; 3],
    /// The text with its length in front.
    from: usize,
    end: usize,
    wide: bool,
    json: String,
    /// The start and end of each number in the text, and its limits.
    leaves: Vec<(usize, usize, i64, i64)>,
}

impl Backend for Back {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let (from, end, ..) = self.leaves[*id];
            p.add(from, end, v.to_string().into_bytes());
        }
        let json = String::from_utf8(p.apply(self.json.as_bytes())?).map_err(|e| e.to_string())?;
        let new = pack(&json, self.wide);
        let more = new.len() as i64 - (self.end - self.from) as i64;
        let mut out = self.d.clone();
        for &at in &self.sizes {
            let size = u32_at(&out, at).ok_or(problem!(Lost, "a size is missing"))? as i64 + more;
            out[at..at + 4].copy_from_slice(&u32::try_from(size).map_err(|e| e.to_string())?.to_le_bytes());
        }
        out.splice(self.from..self.end, new);
        Ok(out)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (_, _, lo, hi) = self.leaves[leaf];
        int_in(v, i128::from(lo), i128::from(hi), "This value").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// `s` the way Unreal stores a text: one byte a letter when it can, and two when `wide`.
fn pack(s: &str, wide: bool) -> Vec<u8> {
    if wide {
        let units: Vec<u16> = s.encode_utf16().chain([0]).collect();
        let mut out = (-(units.len() as i32)).to_le_bytes().to_vec();
        out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        return out;
    }
    [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
}

/// The property list at `at`, which ends at `end` when that is known, and where the size of the one
/// called `name` is kept.
fn list(d: &[u8], at: usize, end: Option<usize>, name: &str) -> Option<(Props, Prop, usize)> {
    let (props, stop) = props4(d, at)?;
    if end.is_some_and(|e| e != stop) {
        return None;
    }
    let i = props.iter().position(|p| p.name == name)?;
    let tag = if i == 0 { at } else { props[i - 1].end };
    let size = text(d, text(d, tag)?.1)?.1;
    let found = props[i].clone();
    Some((props, found, size))
}

/// Where the digits right after `at` end.
fn digits(s: &str, at: usize) -> usize {
    at + s[at..].bytes().take_while(u8::is_ascii_digit).count()
}

/// "GolemSummon" as "Golem Summon".
fn spaced(id: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    for c in id.chars() {
        if c.is_uppercase() && last.is_lowercase() {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
        last = c;
    }
    out
}

/// The list an item belongs to and its name: "Scroll_SEA03_GolemSummon_01" is the scroll "Golem Summon 1".
/// Story items are left out.
fn item(id: &str) -> Option<(&'static str, String)> {
    let (kind, rest) = id.split_once('_')?;
    if kind == "Scroll" {
        let rest = rest.split_once('_')?.1;
        return Some(match rest.rsplit_once("_0") {
            Some((name, level)) => ("Scrolls", format!("{} {level}", spaced(name))),
            None => ("Scrolls", spaced(rest)),
        });
    }
    let (_, what) = GEAR.iter().find(|g| g.0 == kind)?;
    Some(("Gear", format!("{} ({what})", spaced(rest))))
}

/// "Nos_Healer_03" as "Healer (Nos), rank 3". The first part is the unit's side in the game's
/// own letters; it stays in the name because two sides can have a unit of one name ("Nos_Knight"
/// and "Und_Knight" are different units).
fn unit(id: &str) -> Option<String> {
    let (side, rest) = id.split_once('_')?;
    let (name, rank) = rest.rsplit_once("_0")?;
    Some(format!("{} ({side}), rank {rank}", spaced(name)))
}

struct Reader {
    root: Map<String, Value>,
    editable: HashMap<String, usize>,
    leaves: Vec<(usize, usize, i64, i64)>,
}

impl Reader {
    /// Adds the number at `at` as `group`/`name`; with limits it can be changed.
    fn add(&mut self, json: &str, group: &str, name: &str, at: usize, limits: Option<(i64, i64)>) {
        let end = digits(json, at);
        let Ok(n) = json[at..end].parse::<i64>() else { return };
        let Some(map) = self.root.entry(group).or_insert_with(|| Map::new().into()).as_object_mut() else { return };
        let mut key = name.to_string();
        let mut i = 2;
        while map.contains_key(&key) {
            key = format!("{name} ({i})");
            i += 1;
        }
        if let Some((lo, hi)) = limits.filter(|&(lo, hi)| (lo..=hi).contains(&n)) {
            self.editable.insert(format!("/{}/{}", esc(group), esc(&key)), self.leaves.len());
            self.leaves.push((at, end, lo, hi));
        }
        map.insert(key, n.into());
    }
}

/// The part of the JSON text that is the value of `key`, as it is written.
fn part<'a>(json: &'a str, key: &str) -> Option<(usize, &'a str)> {
    let open = format!("\"{key}\":\"");
    let from = json.find(&open)? + open.len();
    let mut skip = false;
    let len = json[from..].bytes().position(|c| {
        let done = c == b'"' && !skip;
        skip = c == b'\\' && !skip;
        done
    })?;
    Some((from, &json[from..from + len]))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a King's Bounty II save").into());
    }
    read(d).ok_or_else(|| problem!(Damaged, "the hero in this King's Bounty II save could not be read").into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let start = super::find_bytes(&d[..d.len().min(16 << 10)], CLASS)? + CLASS.len();
    let (_, entities, a) = list(d, start, None, "EntitySaveData")?;
    let (_, player, b) = list(d, entities.at, Some(entities.end), "PlayerData")?;
    let (props, data, c) = list(d, player.at, Some(player.end), "ClassData")?;
    if text(d, get(&props, "ClassName")?.at)?.0 != "/Script/KingsBounty2.EntityPlayer" {
        return None;
    }
    let (json, end) = text(d, data.at)?;
    let wide = (u32_at(d, data.at)? as u32 as i32) < 0;
    // Only a text that packs back to the same bytes is safe to change.
    if end != data.end || d[data.at..end] != pack(&json, wide) {
        return None;
    }

    let mut r = Reader { root: Map::new(), editable: HashMap::new(), leaves: vec![] };
    let (base, hero) = part(&json, "EntityPlayerParams")?;
    for (key, name, most) in HERO {
        let key = format!(",{key}=");
        let mut hits = hero.match_indices(&key);
        if let (Some((at, _)), None) = (hits.next(), hits.next()) {
            r.add(&json, "Hero", name, base + at + key.len(), most.map(|m| (0, m)));
        }
    }
    r.root.get("Hero")?.get("Gold")?;
    if let Some((from, len)) = hero.find("Inventory=(Items=(").and_then(|i| Some((i, hero[i..].find("),PlayerItems=")?))) {
        let open = "(ID=\\\"";
        for (at, _) in hero[from..from + len].match_indices(open) {
            let at = from + at + open.len();
            let Some((id, rest)) = hero[at..].split_once("\\\",Count=") else { continue };
            let Some((group, name)) = item(id).filter(|_| rest.starts_with(|c: char| c.is_ascii_digit())) else { continue };
            r.add(&json, group, &name, base + hero.len() - rest.len(), Some((1, MOST_ITEMS)));
        }
    }
    if let Some((base, army)) = part(&json, "ArmyParams") {
        let open = "(UnitId=\\\"";
        for (at, _) in army.match_indices(open) {
            let squad = &army[at + open.len()..];
            let squad = &squad[..squad.find(')').unwrap_or(squad.len())];
            let Some(name) = squad.split_once("\\\"").and_then(|(id, _)| unit(id)) else { continue };
            let place = |key: &str| squad.find(key).map(|i| base + at + open.len() + i + key.len());
            let (Some(units), reserve) = (place(",UnitNum="), place(",ReserveUnitNum=")) else { continue };
            if json[units..].starts_with(|c: char| c.is_ascii_digit() && c != '0') {
                r.add(&json, "Army", &name, units, None);
            }
            if let Some(at) = reserve {
                r.add(&json, "Reserve", &name, at, Some((1, MOST_ITEMS)));
            }
        }
    }
    let back = Back { d: d.to_vec(), sizes: [a, b, c], from: data.at, end, wide, json: json.clone(), leaves: r.leaves };
    Some(TreeDoc::new(Value::Object(r.root), r.editable, KIND, Box::new(back)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<u8> {
        pack(s, false)
    }

    fn prop(name: &str, ty: &str, of: &[u8], value: &[u8]) -> Vec<u8> {
        [words(name), words(ty), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], of.to_vec(), vec![0], value.to_vec()].concat()
    }

    fn strukt(name: &str, parts: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", &[words("Some"), vec![0; 16]].concat(), &[parts.concat(), words("None")].concat())
    }

    fn synthetic(hero: &str, wide: bool) -> Vec<u8> {
        let q = "\\\"";
        let json = format!(
            "{{\"ClassName\":\"/Script/KingsBounty2.EntityPlayer\",\"EntityPlayerParams\":\"(Hero={hero},Inventory=(Items=((ID={q}Scroll_SEA03_GolemSummon_01{q},Count=2),(ID={q}Item_FamilyTable{q},Count=1),(ID={q}Ring_Amber{q},Count=1)),PlayerItems=),Level=4,Experience=185,Gold=2979,Mana=262,TalentPoints=1,TotalTalentPoints=3)\",\"ArmyParams\":\"(Squads=((UnitId={q}Nos_Healer_01{q},UnitNum=5,Experience=66),(UnitId={q}Und_Archer_01{q},UnitNum=0,ReserveUnitNum=3)))\"}}"
        );
        let class = prop("ClassName", "StrProperty", &[], &words("/Script/KingsBounty2.EntityPlayer"));
        let player = strukt("PlayerData", &[class, prop("ClassData", "StrProperty", &[], &pack(&json, wide))]);
        let body = [prop("Version", "IntProperty", &[], &1u32.to_le_bytes()), strukt("EntitySaveData", &[player]), prop("PlayerId", "NameProperty", &[], &words("Elisa")), words("None"), vec![0; 4]].concat();
        [b"GVAS\x02\0\0\0".to_vec(), vec![0; 40], words("/Script/KingsBounty2.SaveGameData"), body].concat()
    }

    #[test]
    fn changes_resize_the_text_and_everything_around_it() {
        for (hero, wide) in [("Elisa", false), ("Элиза", true)] {
            let d = synthetic(hero, wide);
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            assert_eq!(t.view["Hero"]["Gold"], 2979);
            assert_eq!(t.view["Scrolls"], serde_json::json!({ "Golem Summon 1": 2 }));
            assert_eq!(t.view["Gear"], serde_json::json!({ "Amber (ring)": 1 }));
            assert_eq!(t.view["Army"], serde_json::json!({ "Healer (Nos), rank 1": 5 }));
            assert_eq!(t.view["Reserve"], serde_json::json!({ "Archer (Und), rank 1": 3 }));
            assert!(!t.editable.contains_key("/Hero/Level"));
            assert!(t.set("/Hero/Talent points", Value::from(129)).is_err());
            t.set("/Hero/Gold", Value::from(1_000_000)).unwrap();
            t.set("/Hero/Talent points", Value::from(12)).unwrap();
            t.set("/Reserve/Archer (Und), rank 1", Value::from(25)).unwrap();
            let out = t.to_bytes().unwrap();
            assert_eq!(out.len(), d.len() + 5 * if wide { 2 } else { 1 });
            assert_eq!(parse(&out).unwrap().view, t.view);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic("Elisa", false);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic("Elisa", false), 30);
    }
}
