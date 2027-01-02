//! XCOM 2 / War of the Chosen game data (what's left once the save's LZO chunks are
//! unpacked): an `XComGameStateHistory`. Each state object is written as its class
//! index, -1, sometimes a few native bytes, then Unreal Engine 3 property tags (name,
//! type, size, array index, value) ending at "None". Names are an FString plus a number.
//!
//! Objects are found with one forward pass: wherever a tag list parses all the way to
//! "None" and has an `ObjectID`, that's an object, and the pass carries on after it.
//! Only numbers that are already written can be changed (UE3 leaves default values
//! out), and they're changed in place, so nothing moves.

use crate::i18n::tx;
use super::bytes::i32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Inventory slots in the order the armory lists them (`eInvSlot_` names).
const SLOT_ORDER: [&str; 10] = ["PrimaryWeapon", "SecondaryWeapon", "HeavyWeapon", "Armor", "Utility", "GrenadePocket", "AmmoPocket", "CombatSim", "SeptenaryWeapon", "Backpack"];

/// Resources HQ holds as items, in the order the screen shows them.
pub const RESOURCES: [(&str, &str); 6] = [
    ("Supplies", "Supplies"),
    ("Intel", "Intel"),
    ("AlienAlloy", "Alien Alloys"),
    ("EleriumDust", "Elerium Crystals"),
    ("EleriumCore", "Elerium Cores"),
    ("AbilityPoint", "Ability Points"),
];

fn fstring(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = i32_at(d, at)?;
    if n == 0 {
        return Some((String::new(), at + 4));
    }
    if n > 0 {
        let n = n as usize;
        if n > 4096 {
            return None;
        }
        let s = d.get(at + 4..at + 4 + n)?;
        if s[n - 1] != 0 {
            return None;
        }
        Some((s[..n - 1].iter().map(|&c| super::bethesda_cp1252(c)).collect(), at + 4 + n))
    } else {
        let n = n.unsigned_abs() as usize;
        if n > 4096 {
            return None;
        }
        let s = d.get(at + 4..at + 4 + 2 * n)?;
        let u: Vec<u16> = s.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&x| x != 0).collect();
        Some((String::from_utf16_lossy(&u), at + 4 + 2 * n))
    }
}

/// An FName: FString plus its number ("Soldier", 0). Names with a number show as `name_N-1`
/// the way Unreal prints them.
fn fname(d: &[u8], at: usize) -> Option<(String, usize)> {
    let (s, q) = fstring(d, at)?;
    let n = i32_at(d, q)?;
    Some((if n > 0 { format!("{s}_{}", n - 1) } else { s }, q + 4))
}

/// A property name or type: a plain identifier with number 0.
fn ident(d: &[u8], at: usize) -> Option<(String, usize)> {
    // Quick check before building a string: most positions fail here.
    let n = i32_at(d, at)?;
    if !(2..80).contains(&n) {
        return None;
    }
    let (s, q) = fstring(d, at)?;
    let ok = s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    (ok && i32_at(d, q)? == 0).then_some((s, q + 4))
}

#[derive(Debug, Clone)]
struct Prop {
    name: String,
    ty: String,
    /// Where the value starts and its size (BoolProperty: 1).
    at: usize,
    size: usize,
    /// StructProperty: its own tags; ArrayProperty of structs: one list per element.
    sub: Vec<Vec<Prop>>,
    /// Where the whole tag (its name) starts and where its value ends.
    start: usize,
    end: usize,
}

impl Prop {
    fn int(&self, d: &[u8]) -> Option<i32> {
        (self.ty == "IntProperty" && self.size == 4).then(|| i32_at(d, self.at)).flatten()
    }
    fn name_value(&self, d: &[u8]) -> Option<String> {
        match self.ty.as_str() {
            "NameProperty" | "ByteProperty" => fname(d, self.at).map(|x| x.0),
            "StrProperty" => fstring(d, self.at).map(|x| x.0),
            _ => None,
        }
    }
}

fn get<'p>(props: &'p [Prop], name: &str) -> Option<&'p Prop> {
    props.iter().find(|p| p.name == name)
}

/// Reads tags from `at` up to and including "None"; returns them and where they end.
fn tags(d: &[u8], at: usize, limit: usize, depth: usize) -> Option<(Vec<Prop>, usize)> {
    let mut out = vec![];
    let mut p = at;
    loop {
        if p >= limit || out.len() > 5000 {
            return None;
        }
        let (name, q) = ident(d, p)?;
        if name == "None" {
            return Some((out, q));
        }
        let (ty, q) = ident(d, q)?;
        if !ty.ends_with("Property") {
            return None;
        }
        let size = i32_at(d, q)?;
        let index = i32_at(d, q + 4)?;
        if size < 0 || index < 0 {
            return None;
        }
        let size = size as usize;
        let mut v = q + 8;
        if ty == "StructProperty" || ty == "ByteProperty" {
            v = ident(d, v)?.1;
        }
        let end = if ty == "BoolProperty" { v + 1 } else { v + size };
        if end > limit {
            return None;
        }
        let mut sub = vec![];
        if depth < 8 {
            if ty == "StructProperty" && ident(d, v).is_some() {
                if let Some((s, e)) = tags(d, v, end, depth + 1) {
                    if e == end {
                        sub.push(s);
                    }
                }
            } else if ty == "ArrayProperty" && size > 4 {
                let count = i32_at(d, v)?.max(0) as usize;
                let mut e = v + 4;
                if ident(d, e).is_some() {
                    for _ in 0..count.min(5000) {
                        match tags(d, e, end, depth + 1) {
                            Some((s, n)) => {
                                sub.push(s);
                                e = n;
                            }
                            None => {
                                sub.clear();
                                break;
                            }
                        }
                    }
                }
            }
        }
        let size = if ty == "BoolProperty" { 1 } else { size };
        out.push(Prop { name, ty, at: v, size, sub, start: p, end });
        p = end;
    }
}

/// State objects: (ObjectID, tags), the newest copy of each.
fn objects(d: &[u8]) -> Vec<(i32, Vec<Prop>)> {
    scan(d).into_iter().map(|(id, _, _, p)| (id, p)).collect()
}

/// The newest copy of each state object with where its tags start and end.
fn scan(d: &[u8]) -> Vec<(i32, usize, usize, Vec<Prop>)> {
    let mut found: Vec<(i32, usize, usize, Vec<Prop>)> = vec![];
    let mut at = 0;
    while at + 16 < d.len() {
        if ident(d, at).is_some() {
            if let Some((props, end)) = tags(d, at, d.len(), 0) {
                if props.len() >= 3 {
                    if let Some(id) = get(&props, "ObjectID").and_then(|p| p.int(d)) {
                        found.push((id, at, end, props));
                        at = end;
                        continue;
                    }
                }
            }
        }
        at += 1;
    }
    // A history can keep older copies of an object: the last one is the current state.
    let mut last: HashMap<i32, usize> = HashMap::new();
    for (i, (id, ..)) in found.iter().enumerate() {
        last.insert(*id, i);
    }
    found.into_iter().enumerate().filter(|(i, (id, ..))| last[id] == *i).map(|(_, x)| x).collect()
}

/// A name as the save writes it: FString plus its number 0.
fn put_name(o: &mut Vec<u8>, s: &str) {
    o.extend(((s.len() + 1) as i32).to_le_bytes());
    o.extend(s.as_bytes());
    o.push(0);
    o.extend(0i32.to_le_bytes());
}

fn put_int_prop(o: &mut Vec<u8>, n: &str, v: i32) {
    put_name(o, n);
    put_name(o, "IntProperty");
    o.extend(4i32.to_le_bytes());
    o.extend(0i32.to_le_bytes());
    o.extend(v.to_le_bytes());
}

const PICKS: &str = "m_SoldierProgressionAbilties";

/// The whole `m_SoldierProgressionAbilties` tag: a list of (iRank, iBranch) structs, each
/// written as its tags with the fields at 0 left out, then "None".
fn picks_tag(picks: &[(i32, i32)]) -> Vec<u8> {
    let mut v = (picks.len() as i32).to_le_bytes().to_vec();
    for &(r, b) in picks {
        if r != 0 {
            put_int_prop(&mut v, "iRank", r);
        }
        if b != 0 {
            put_int_prop(&mut v, "iBranch", b);
        }
        put_name(&mut v, "None");
    }
    let mut o = vec![];
    put_name(&mut o, PICKS);
    put_name(&mut o, "ArrayProperty");
    o.extend((v.len() as i32).to_le_bytes());
    o.extend(0i32.to_le_bytes());
    o.extend(v);
    o
}

fn picks_of(d: &[u8], p: &[Prop]) -> Vec<(i32, i32)> {
    get(p, PICKS)
        .map(|a| a.sub.iter().map(|e| (get(e, "iRank").and_then(|x| x.int(d)).unwrap_or(0), get(e, "iBranch").and_then(|x| x.int(d)).unwrap_or(0))).collect())
        .unwrap_or_default()
}

/// The words the game uses for the tiers of weapons, and for the armour a soldier starts with
/// and what research makes of it.
const WEAPON_TIERS: [&str; 3] = [tx("Conventional"), tx("Magnetic"), tx("Beam")];
const ARMOUR_TIERS: [&str; 3] = [tx("Basic"), tx("Plated"), tx("Powered")];

/// Weapons that come in tiers; `true` when there is a third (beam) one.
const WEAPONS: [(&str, bool); 16] = [
    ("AssaultRifle", true),
    ("Shotgun", true),
    ("Cannon", true),
    ("SniperRifle", true),
    ("Pistol", true),
    ("Sword", true),
    ("Gremlin", true),
    ("PsiAmp", true),
    ("GrenadeLauncher", false),
    ("VektorRifle", true),
    ("Bullpup", true),
    ("Sidearm", true),
    ("WristBlade", true),
    ("ShardGauntlet", true),
    // The left hand of the two above: it follows the right one.
    ("WristBladeLeft", true),
    ("ShardGauntletLeft", true),
];

/// Armour by tier. An empty name is a tier that armour doesn't have.
const ARMOUR: [[&str; 3]; 6] = [
    ["KevlarArmor", "MediumPlatedArmor", "MediumPoweredArmor"],
    ["", "LightPlatedArmor", "LightPoweredArmor"],
    ["", "HeavyPlatedArmor", "HeavyPoweredArmor"],
    ["ReaperArmor", "PlatedReaperArmor", "PoweredReaperArmor"],
    ["SkirmisherArmor", "PlatedSkirmisherArmor", "PoweredSkirmisherArmor"],
    ["TemplarArmor", "PlatedTemplarArmor", "PoweredTemplarArmor"],
];

/// The tiers an item comes in as (word, template), and which of them it is. A soldier's class
/// can use every tier of a weapon it has, and tiers of one item differ only in the template.
fn tiers(template: &str) -> Option<(Vec<(&'static str, String)>, usize)> {
    let all: Vec<(&'static str, String)> = if let Some((name, tier)) = template.rsplit_once('_') {
        let (_, beam) = WEAPONS.iter().find(|(n, _)| *n == name)?;
        let marks = &["CV", "MG", "BM"][..if *beam { 3 } else { 2 }];
        marks.contains(&tier).then(|| marks.iter().zip(WEAPON_TIERS).map(|(m, word)| (word, format!("{name}_{m}"))).collect())?
    } else {
        let row = ARMOUR.iter().find(|row| row.contains(&template) && !template.is_empty())?;
        row.iter().zip(ARMOUR_TIERS).filter(|(t, _)| !t.is_empty()).map(|(t, word)| (word, t.to_string())).collect()
    };
    let now = all.iter().position(|(_, t)| t == template)?;
    Some((all, now))
}

/// Puts `new` over the bytes `from..to` of the state object whose tags run from `at` to `end`,
/// and writes the object's length in front (the only length that covers it) again.
fn splice(d: &mut Vec<u8>, at: usize, end: usize, from: usize, to: usize, new: Vec<u8>) -> Result<(), String> {
    let bad = || "this soldier could not be found in the save again".to_string();
    if at < 8 || i32_at(d, at - 4) != Some(-1) {
        return Err(bad());
    }
    let len = i32_at(d, at - 8).ok_or_else(bad)?;
    if len < 4 || (at - 4).saturating_add(len as usize) > d.len() || at - 4 + (len as usize) < end {
        return Err(bad());
    }
    let len = (i64::from(len) + new.len() as i64 - (to - from) as i64) as i32;
    d.splice(from..to, new);
    d[at - 8..at - 4].copy_from_slice(&len.to_le_bytes());
    Ok(())
}

/// One change to a state object: where its tags start and end, the bytes to replace, the new ones.
type Edit = (usize, usize, usize, usize, Vec<u8>);

/// Gives an item (its newest copy) another template.
fn set_template((_, at, end, props): &(i32, usize, usize, Vec<Prop>), template: &str) -> Option<Edit> {
    let t = get(props, "m_TemplateName").filter(|t| t.ty == "NameProperty")?;
    let mut value = vec![];
    put_name(&mut value, template);
    let mut new = vec![];
    put_name(&mut new, "m_TemplateName");
    put_name(&mut new, "NameProperty");
    new.extend((value.len() as i32).to_le_bytes());
    new.extend(0i32.to_le_bytes());
    new.extend(value);
    Some((*at, *end, t.start, t.end, new))
}

/// Puts `picks` in as the learned abilities of a soldier (its newest copy). The tag is
/// replaced, or added in front of the closing "None" when the soldier has none yet.
fn set_picks(d: &[u8], (_, at, end, props): &(i32, usize, usize, Vec<Prop>), picks: &[(i32, i32)]) -> Option<Edit> {
    let (from, to) = match get(props, PICKS) {
        Some(a) => (a.start, a.end),
        None => (end - 13, end - 13),
    };
    (d.get(end - 13..*end)? == b"\x05\0\0\0None\0\0\0\0\0").then(|| (*at, *end, from, to, picks_tag(picks)))
}

/// Learn and forget requests: tags `L<id>:<rank>:<branch>` and `F<id>:<rank>:<branch>`. New
/// item tiers: tags `T<id>[:<id of the left hand>]` with the tier's word.
fn post(out: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    let lost = || "this soldier or item could not be found in the save again".to_string();
    let number = |x: &str| x.parse::<i32>().map_err(|_| problem!(Lost).to_string());
    let objs: HashMap<i32, _> = scan(out).into_iter().map(|o| (o.0, o)).collect();
    let mut edits: Vec<Edit> = vec![];
    let mut soldiers: Vec<(i32, Vec<(i32, i32)>)> = vec![];
    for (tag, choice) in chosen {
        if let Some(ids) = tag.strip_prefix('T') {
            for id in ids.split(':') {
                let item = objs.get(&number(id)?).ok_or_else(lost)?;
                let now = get(&item.3, "m_TemplateName").and_then(|t| t.name_value(out)).ok_or_else(lost)?;
                let (all, at) = tiers(&now).ok_or_else(lost)?;
                let to = all.iter().position(|(word, _)| word == choice).ok_or_else(lost)?;
                if to != at {
                    edits.push(set_template(item, &all[to].1).ok_or_else(lost)?);
                }
            }
            continue;
        }
        if choice != "Learn" && choice != "Forget" {
            continue;
        }
        let ids = tag[1..].split(':').map(number).collect::<Result<Vec<i32>, _>>()?;
        let &[id, rank, branch] = ids.as_slice() else { return Err(problem!(Lost).into()) };
        let i = match soldiers.iter().position(|x| x.0 == id) {
            Some(i) => i,
            None => {
                soldiers.push((id, picks_of(out, &objs.get(&id).ok_or_else(lost)?.3)));
                soldiers.len() - 1
            }
        };
        let picks = &mut soldiers[i].1;
        picks.retain(|x| tag.starts_with('L') || *x != (rank, branch));
        if tag.starts_with('L') && !picks.contains(&(rank, branch)) {
            picks.push((rank, branch));
        }
    }
    for (id, picks) in soldiers {
        edits.push(set_picks(out, objs.get(&id).ok_or_else(lost)?, &picks).ok_or_else(lost)?);
    }
    // From the back, so the places of the ones still to do stay right.
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    for (at, end, from, to, new) in edits {
        splice(out, at, end, from, to, new)?;
    }
    Ok(())
}

pub fn looks(d: &[u8]) -> bool {
    let head = &d[..d.len().min(1 << 20)];
    d.len() > 4096 && find(head, b"XComGameState").is_some() && find(d, b"m_TemplateName\0").is_some()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    super::find_bytes(hay, needle)
}

/// Stat names as the game's eStat_ values, shortened.
fn stat_label(s: &str) -> String {
    let s = s.strip_prefix("eStat_").unwrap_or(s);
    match s {
        "HP" => "HP".into(),
        "Offense" => "Aim".into(),
        "Will" => "Will".into(),
        "Mobility" => "Mobility".into(),
        "Defense" => "Defense".into(),
        "Dodge" => "Dodge".into(),
        "Hacking" => "Hacking".into(),
        "PsiOffense" => "Psi".into(),
        "ArmorMitigation" => "Armor".into(),
        "ShieldHP" => "Shield".into(),
        "SightRadius" => "Sight".into(),
        other => other.to_string(),
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let objs = objects(d);
    if objs.is_empty() {
        return Err(problem!(Missing, "no XCOM 2 state objects found").into());
    }
    let by_id: HashMap<i32, &Vec<Prop>> = objs.iter().map(|(id, p)| (*id, p)).collect();
    let template = |p: &[Prop]| get(p, "m_TemplateName").and_then(|t| t.name_value(d));
    let chimera = find(d, b"XComGameState_Dio").is_some();
    let mut b = Builder::new(d);
    if chimera {
        b.info(&["Edition"], "XCOM: Chimera Squad");
    }
    b.info(&["Objects read"], objs.len());

    // HQ: the object with an Inventory and HighestSoldierRank.
    let hq = objs.iter().find(|(_, p)| get(p, "Inventory").is_some() && get(p, "HighestSoldierRank").is_some());
    if let Some((_, hq)) = hq {
        let inv = get(hq, "Inventory").map(|p| p.sub.clone()).unwrap_or_default();
        let mut have: HashMap<String, (i32, usize)> = HashMap::new();
        for el in &inv {
            let Some(id) = get(el, "ObjectID").and_then(|p| p.int(d)) else { continue };
            let Some(item) = by_id.get(&id) else { continue };
            let Some(t) = template(item) else { continue };
            if let Some(q) = get(item, "Quantity").filter(|q| q.int(d).is_some()) {
                have.entry(t).or_insert((id, q.at));
            }
        }
        for (t, label) in RESOURCES {
            if let Some(&(_, at)) = have.get(t) {
                b.ranged(&["Resources", label], at, Kind::I32, 0, i32::MAX as i64);
            }
        }
        // The rest of what HQ holds, by template name.
        let mut rest: Vec<(&String, &(i32, usize))> = have.iter().filter(|(t, _)| !RESOURCES.iter().any(|r| r.0 == t.as_str())).collect();
        rest.sort();
        for (t, &(_, at)) in rest {
            b.ranged(&["Storage", t], at, Kind::I32, 0, i32::MAX as i64);
        }
    }

    // The Avatar Project's bar is the sum of the points kept on the alien fortress and on each
    // facility still standing. A facility without points leaves the value out.
    for (_, p) in &objs {
        let source = get(p, "Source").and_then(|x| x.name_value(d)).unwrap_or_default();
        let place = match source.as_str() {
            "MissionSource_Final" => "Fortress".to_string(),
            "MissionSource_AlienNetwork" => {
                let region = get(p, "Region").and_then(|r| get(r.sub.first()?, "ObjectID")?.int(d)).and_then(|id| template(by_id.get(&id)?));
                format!("Facility {}", region.unwrap_or_default().trim_start_matches("WorldRegion_"))
            }
            _ => continue,
        };
        let live = get(p, "Available").is_some_and(|a| a.ty == "BoolProperty" && d.get(a.at) == Some(&1));
        if let Some(x) = get(p, "Doom").filter(|x| live && x.int(d).is_some()) {
            b.ranged(&["Avatar Project", place.trim()], x.at, Kind::I32, 0, 12);
        }
    }

    // Soldiers.
    let mut n = 0;
    for (id, p) in &objs {
        // XCOM 2 units are "Soldier"; Chimera Squad agents carry their own class templates.
        if template(p).as_deref() != Some("Soldier") && !(chimera && get(p, "m_SoldierRank").is_some() && get(p, "CharacterStats").is_some()) {
            continue;
        }
        let text = |k: &str| get(p, k).and_then(|x| x.name_value(d)).unwrap_or_default();
        let key = format!("{:04} {}", id, [text("strFirstName"), text("strLastName")].join(" ").trim());
        let path = |f: &str| vec!["Soldiers".to_string(), key.clone(), f.to_string()];
        let put = |b: &mut Builder, f: &str, v: String| {
            let p = path(f);
            let r: Vec<&str> = p.iter().map(String::as_str).collect();
            b.info(&r, v);
        };
        put(&mut b, "First name", text("strFirstName"));
        put(&mut b, "Last name", text("strLastName"));
        put(&mut b, "Nickname", text("strNickName"));
        put(&mut b, "Class", text("m_SoldierClassTemplateName"));
        for (tag, label, kind) in [
            ("m_SoldierRank", "Rank", Kind::I32),
            ("iNumMissions", "Missions", Kind::I32),
            // The weighed tally promotions go by. The number on the soldier's page is the length
            // of the KilledUnits list.
            ("KillCount", "Kills toward promotion", Kind::F32),
            ("SpentAbilityPoints", "Spent ability points", Kind::I32),
            ("AbilityPoints", "Ability points", Kind::I32),
        ] {
            if let Some(x) = get(p, tag) {
                let want = if kind == Kind::I32 { "IntProperty" } else { "FloatProperty" };
                if x.ty == want && x.size == 4 {
                    let pp = path(label);
                    let r: Vec<&str> = pp.iter().map(String::as_str).collect();
                    if kind == Kind::I32 {
                        b.ranged(&r, x.at, kind, 0, i32::MAX as i64);
                        // The rank decides which abilities can be learned.
                        if label == "Rank" {
                            b.moves(&r);
                        }
                    } else {
                        b.field(&r, x.at, kind);
                    }
                }
            }
        }
        // War of the Chosen keeps each soldier's own ability tree: AbilityTree[rank].Abilities[branch]
        // names the ability, and m_SoldierProgressionAbilties lists the (iRank, iBranch) picks
        // learned. Fields left at 0 aren't written, so a missing iRank or iBranch is 0.
        if let Some(tree) = get(p, "AbilityTree").filter(|t| !t.sub.is_empty()) {
            let picks: Vec<(i32, i32)> = get(p, "m_SoldierProgressionAbilties")
                .map(|a| a.sub.iter().map(|e| (get(e, "iRank").and_then(|x| x.int(d)).unwrap_or(0), get(e, "iBranch").and_then(|x| x.int(d)).unwrap_or(0))).collect())
                .unwrap_or_default();
            let rank_now = get(p, "m_SoldierRank").and_then(|x| x.int(d)).unwrap_or(0);
            let ranks: Vec<Value> = tree
                .sub
                .iter()
                .enumerate()
                .map(|(r, rank)| {
                    let list = get(rank, "Abilities").map(|a| a.sub.as_slice()).unwrap_or_default();
                    Value::Array(
                        list.iter()
                            .enumerate()
                            .filter_map(|(b, e)| {
                                let name = get(e, "AbilityName").and_then(|x| x.name_value(d)).filter(|n| !n.is_empty())?;
                                let learned = picks.contains(&(r as i32, b as i32));
                                // The abilities of ranks the soldier has reached can be learned or forgotten.
                                if !chimera && (r as i32) < rank_now {
                                    return Some(json!({ "Ability": name, "Learned": learned, "option": format!("Rank {}.{}: {name}", r + 1, b + 1) }));
                                }
                                Some(json!({ "Ability": name, "Learned": learned }))
                            })
                            .collect(),
                    )
                })
                .collect();
            let pp = path("Abilities");
            let r: Vec<&str> = pp.iter().map(String::as_str).collect();
            b.info(&r, Value::Array(ranks));
            // Abilities of the ranks the soldier has reached can be learned or forgotten.
            if !chimera {
                for (r, level) in tree.sub.iter().enumerate().take(rank_now.max(0) as usize) {
                    for (br, e) in get(level, "Abilities").map(|a| a.sub.as_slice()).unwrap_or_default().iter().enumerate() {
                        let Some(name) = get(e, "AbilityName").and_then(|x| x.name_value(d)).filter(|n| !n.is_empty()) else { continue };
                        let label = format!("Rank {}.{}: {name}", r + 1, br + 1);
                        let (g, tag, choices) = if picks.contains(&(r as i32, br as i32)) {
                            ("Forget ability", format!("F{id}:{r}:{br}"), vec!["Keep".to_string(), "Forget".to_string()])
                        } else {
                            ("Learn ability", format!("L{id}:{r}:{br}"), vec!["Don't learn".to_string(), "Learn".to_string()])
                        };
                        b.option(&["Soldiers", key.as_str(), g, label.as_str()], choices, tag);
                    }
                }
            }
        }
        // What the soldier carries: InventoryItems point at item objects with a slot and template.
        if let Some(inv) = get(p, "InventoryItems") {
            let mut gear: Vec<(usize, String, String, i32)> = inv
                .sub
                .iter()
                .filter_map(|e| {
                    let id = get(e, "ObjectID")?.int(d)?;
                    let item = by_id.get(&id)?;
                    let t = template(item)?;
                    let slot = get(item, "InventorySlot").and_then(|s| s.name_value(d)).unwrap_or_default();
                    let slot = slot.strip_prefix("eInvSlot_").unwrap_or(&slot).to_string();
                    Some((SLOT_ORDER.iter().position(|s| *s == slot).unwrap_or(SLOT_ORDER.len()), slot, t, id))
                })
                .collect();
            gear.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
            let mut rows = vec![];
            for (_, slot, item, id) in &gear {
                let mut row = json!({ "Slot": slot, "Item": item });
                if let Some((all, now)) = tiers(item).filter(|_| !chimera && !item.contains("Left_")) {
                    // The left hand's item, when there is one, moves with this one.
                    let left = item.rsplit_once('_').map(|(n, t)| format!("{n}Left_{t}"));
                    let left = left.and_then(|l| gear.iter().find(|g| g.2 == l)).map(|g| format!(":{}", g.3)).unwrap_or_default();
                    let label = format!("{slot}: {}", all[0].1.rsplit_once('_').map_or(all[0].1.as_str(), |x| x.0));
                    let pp = [path("Item tier"), vec![label.clone()]].concat();
                    let r: Vec<&str> = pp.iter().map(String::as_str).collect();
                    b.option_at(&r, all.iter().map(|(word, _)| word.to_string()).collect(), now, format!("T{id}{left}"));
                    row["tier"] = json!(label);
                }
                rows.push(row);
            }
            let pp = path("Equipment");
            let r: Vec<&str> = pp.iter().map(String::as_str).collect();
            b.info(&r, Value::Array(rows));
        }
        // CharacterStats[i]: { Type, CurrentValue, MaxValue, BaseMaxValue, mods }. MaxValue is
        // BaseMaxValue plus what gear and training add (StatModAmounts). The editor shows
        // MaxValue; CurrentValue follows it, and BaseMaxValue follows it less the bonus.
        for st in p.iter().filter(|x| x.name == "CharacterStats" && x.ty == "StructProperty") {
            let Some(s) = st.sub.first() else { continue };
            let Some(ty) = get(s, "Type").and_then(|t| t.name_value(d)) else { continue };
            let floats = |k: &str| get(s, k).filter(|v| v.ty == "FloatProperty" && v.size == 4).map(|v| v.at);
            let Some(max) = floats("MaxValue") else { continue };
            let pp = vec!["Soldiers".to_string(), key.clone(), "Stats".to_string(), stat_label(&ty)];
            let r: Vec<&str> = pp.iter().map(String::as_str).collect();
            b.field(&r, max, Kind::F32);
            if let Some(at) = floats("CurrentValue") {
                b.mirror(&r, at);
            }
            if let Some(at) = floats("BaseMaxValue") {
                let read = |at: usize| d.get(at..at + 4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]));
                match read(max).zip(read(at)).map(|(m, base)| m - base) {
                    Some(bonus) if bonus == 0.0 => b.mirror(&r, at),
                    Some(bonus) if bonus.fract() == 0.0 => b.mirror_less(&r, at, bonus as i64),
                    _ => {}
                }
            }
        }
        n += 1;
    }
    if n == 0 && hq.is_none() {
        return Err(problem!(Missing, "no XCOM 2 HQ or soldiers found").into());
    }
    if chimera {
        return Ok(b.finish("XCOM 2 game data", Checksum::None).with_note(
            crate::i18n::tx("Agents (rank, kills, missions, stats) can be changed. A stat sets its current and maximum value; a bonus already counted in it stays a bonus. Values the game left at their default aren't written in the save, so they can't be changed here. Credits and intel aren't found yet."),
        ));
    }
    Ok(b.finish_with("XCOM 2 game data", Checksum::None, Some(post)).with_note(
        crate::i18n::tx("HQ resources and soldiers (rank, kills, missions, stats) can be changed. A stat sets its current and maximum value; a bonus \
         already counted in it stays a bonus. Values the game left at their default aren't written in the save, so they can't be changed here."),
    ))
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    use super::*;

    fn fstr(o: &mut Vec<u8>, s: &str) {
        o.extend(((s.len() + 1) as i32).to_le_bytes());
        o.extend(s.as_bytes());
        o.push(0);
    }
    fn name(o: &mut Vec<u8>, s: &str) {
        fstr(o, s);
        o.extend(0i32.to_le_bytes());
    }
    fn head(o: &mut Vec<u8>, n: &str, ty: &str, size: usize, extra: Option<&str>) {
        name(o, n);
        name(o, ty);
        o.extend((size as i32).to_le_bytes());
        o.extend(0i32.to_le_bytes());
        if let Some(e) = extra {
            name(o, e);
        }
    }
    pub fn int(o: &mut Vec<u8>, n: &str, v: i32) {
        head(o, n, "IntProperty", 4, None);
        o.extend(v.to_le_bytes());
    }
    fn float(o: &mut Vec<u8>, n: &str, v: f32) {
        head(o, n, "FloatProperty", 4, None);
        o.extend(v.to_le_bytes());
    }
    fn name_prop(o: &mut Vec<u8>, n: &str, v: &str) {
        let mut x = vec![];
        name(&mut x, v);
        head(o, n, "NameProperty", x.len(), None);
        o.extend(x);
    }
    fn str_prop(o: &mut Vec<u8>, n: &str, v: &str) {
        let mut x = vec![];
        fstr(&mut x, v);
        head(o, n, "StrProperty", x.len(), None);
        o.extend(x);
    }
    fn none(o: &mut Vec<u8>) {
        name(o, "None");
    }
    fn object(o: &mut Vec<u8>, body: Vec<u8>) {
        // The length covers the -1 marker, the tags and the closing "None" (13 bytes).
        o.extend(((4 + body.len() + 13) as i32).to_le_bytes());
        o.extend((-1i32).to_le_bytes());
        o.extend(body);
        none(o);
    }

    /// A small synthetic history: HQ, two resource items, a soldier with two stats.
    pub fn sample() -> Vec<u8> {
        let mut d = b"XComGameStateHistory XComGameState_HeadquartersXCom ".to_vec();
        d.extend([0u8; 64]);
        let item = |id: i32, t: &str, q: i32| {
            let mut x = vec![];
            int(&mut x, "Quantity", q);
            name_prop(&mut x, "m_TemplateName", t);
            int(&mut x, "ObjectID", id);
            x
        };
        let supplies = item(11, "Supplies", 250);
        let intel = item(12, "Intel", 40);
        let mut hq = vec![];
        let mut arr = 2i32.to_le_bytes().to_vec();
        for id in [11, 12] {
            int(&mut arr, "ObjectID", id);
            none(&mut arr);
        }
        head(&mut hq, "Inventory", "ArrayProperty", arr.len(), None);
        hq.extend(arr);
        int(&mut hq, "HighestSoldierRank", 3);
        int(&mut hq, "ObjectID", 2);
        let mut sol = vec![];
        str_prop(&mut sol, "strFirstName", "Ana");
        str_prop(&mut sol, "strLastName", "Test");
        name_prop(&mut sol, "m_TemplateName", "Soldier");
        name_prop(&mut sol, "m_SoldierClassTemplateName", "Ranger");
        int(&mut sol, "m_SoldierRank", 2);
        float(&mut sol, "KillCount", 5.0);
        int(&mut sol, "iNumMissions", 4);
        for (i, (t, v)) in [("eStat_HP", 6.0f32), ("eStat_Offense", 70.0)].iter().enumerate() {
            let mut s = vec![];
            let mut e = vec![];
            name(&mut e, t);
            head(&mut s, "Type", "ByteProperty", e.len(), Some("ECharStatType"));
            s.extend(e);
            float(&mut s, "CurrentValue", *v);
            float(&mut s, "MaxValue", *v);
            float(&mut s, "BaseMaxValue", *v);
            none(&mut s);
            name(&mut sol, "CharacterStats");
            name(&mut sol, "StructProperty");
            sol.extend((s.len() as i32).to_le_bytes());
            sol.extend((i as i32).to_le_bytes());
            name(&mut sol, "CharacterStat");
            sol.extend(s);
        }
        // Carries item 13; ability tree of one rank (two abilities), first one learned.
        let mut inv = 1i32.to_le_bytes().to_vec();
        int(&mut inv, "ObjectID", 13);
        none(&mut inv);
        head(&mut sol, "InventoryItems", "ArrayProperty", inv.len(), None);
        sol.extend(inv);
        let mut picks = 1i32.to_le_bytes().to_vec();
        none(&mut picks);
        head(&mut sol, "m_SoldierProgressionAbilties", "ArrayProperty", picks.len(), None);
        sol.extend(picks);
        let mut abil = 2i32.to_le_bytes().to_vec();
        for a in ["Squadsight", "PistolStandardShot"] {
            name_prop(&mut abil, "AbilityName", a);
            none(&mut abil);
        }
        let mut tree = 1i32.to_le_bytes().to_vec();
        head(&mut tree, "Abilities", "ArrayProperty", abil.len(), None);
        tree.extend(abil);
        none(&mut tree);
        head(&mut sol, "AbilityTree", "ArrayProperty", tree.len(), None);
        sol.extend(tree);
        int(&mut sol, "ObjectID", 20);
        let mut rifle = vec![];
        let mut e = vec![];
        name(&mut e, "eInvSlot_PrimaryWeapon");
        head(&mut rifle, "InventorySlot", "ByteProperty", e.len(), Some("EInventorySlot"));
        rifle.extend(e);
        name_prop(&mut rifle, "m_TemplateName", "SniperRifle_CV");
        int(&mut rifle, "ObjectID", 13);
        for body in [hq, supplies, intel, rifle, sol] {
            object(&mut d, body);
        }
        d.extend([0u8; 4096]);
        d
    }

    #[test]
    fn learning_and_forgetting_an_ability_resizes_the_object() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        let sol = |doc: &TreeDoc| doc.view["Soldiers"].as_object().unwrap().iter().find(|(k, _)| k.contains("Ana")).map(|(k, v)| (k.clone(), v.clone())).unwrap();
        let (key, s) = sol(&doc);
        let learn = s["Learn ability"].as_object().unwrap();
        assert!(learn.contains_key("Rank 1.2: PistolStandardShot"), "{learn:?}");
        // The first ability (branch 0) isn't a pick yet either: the sample's one pick is (0, 0).
        assert!(s["Forget ability"].as_object().unwrap().contains_key("Rank 1.1: Squadsight"));
        doc.set(&format!("/Soldiers/{}/Learn ability/Rank 1.2: PistolStandardShot", crate::tree::esc(&key)), json!("Learn")).unwrap();
        let grown = doc.to_bytes().unwrap();
        assert!(grown.len() > d.len());
        // Only the soldier's own length changed, by what was added: an iBranch tag and a "None".
        let back = parse(&grown).unwrap();
        let (_, s2) = sol(&back);
        assert!(s2["Forget ability"].as_object().unwrap().contains_key("Rank 1.2: PistolStandardShot"));
        assert_eq!(s2["Abilities"][0][1]["Learned"], true);
        assert_eq!(s2["Rank"], s["Rank"]);
        let mut back = back;
        back.set(&format!("/Soldiers/{}/Forget ability/Rank 1.2: PistolStandardShot", crate::tree::esc(&key)), json!("Forget")).unwrap();
        assert_eq!(back.to_bytes().unwrap(), d);
    }

    #[test]
    fn a_stat_bonus_is_kept_above_the_base() {
        let mut d = sample();
        // The HP base under its maximum of 6: a bonus of 2.
        let key = b"BaseMaxValue\0";
        let tag = d.windows(key.len()).position(|w| w == key).unwrap();
        let at = tag + d[tag..].windows(4).position(|w| w == 6f32.to_le_bytes()).unwrap();
        d[at..at + 4].copy_from_slice(&4f32.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        let key = doc.view["Soldiers"].as_object().unwrap().keys().find(|k| k.contains("Ana")).unwrap().clone();
        doc.set(&format!("/Soldiers/{}/Stats/HP", crate::tree::esc(&key)), json!(20.0)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[at..at + 4], 18f32.to_le_bytes());
    }

    #[test]
    fn a_changed_rank_reads_back() {
        for rank in [0, 1, 7] {
            let mut doc = parse(&sample()).unwrap();
            doc.set("/Soldiers/0020 Ana Test/Rank", rank.into()).unwrap();
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            assert_eq!(back.view.pointer("/Soldiers/0020 Ana Test/Rank"), Some(&rank.into()));
            assert!(doc.reshaped() && doc.agrees_with(&back), "{rank}");
            let mut other = back;
            other.set("/Soldiers/0020 Ana Test/Rank", 5.into()).unwrap();
            assert!(!doc.agrees_with(&other), "{rank}");
        }
    }

    #[test]
    fn a_weapon_moves_up_a_tier_and_back() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        let p = "/Soldiers/0020 Ana Test/Item tier/PrimaryWeapon: SniperRifle";
        assert_eq!(doc.view.pointer(p).unwrap(), "Conventional");
        doc.set(p, json!("Beam")).unwrap();
        doc.set("/Soldiers/0020 Ana Test/Learn ability/Rank 1.2: PistolStandardShot", json!("Learn")).unwrap();
        let mut back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view.pointer(p).unwrap(), "Beam");
        let s = back.view.pointer("/Soldiers/0020 Ana Test").unwrap();
        assert_eq!(s["Equipment"][0]["Item"], "SniperRifle_BM");
        assert_eq!(s["Abilities"][0][1]["Learned"], true);
        back.set(p, json!("Conventional")).unwrap();
        back.set("/Soldiers/0020 Ana Test/Forget ability/Rank 1.2: PistolStandardShot", json!("Forget")).unwrap();
        assert_eq!(back.to_bytes().unwrap(), d);
    }

    #[test]
    fn items_know_their_tiers() {
        let words = |t: &str| tiers(t).map(|(all, now)| (all.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join(" "), now));
        assert_eq!(words("GrenadeLauncher_CV"), Some(("GrenadeLauncher_CV GrenadeLauncher_MG".into(), 0)));
        assert_eq!(words("LightPoweredArmor"), Some(("LightPlatedArmor LightPoweredArmor".into(), 1)));
        assert_eq!(words("PlatedTemplarArmor").unwrap().1, 1);
        for t in ["GrenadeLauncher_BM", "ChosenRifle_XCOM", "AlienHunterRifle_BM", "XPad", "HeavyAlienArmor", ""] {
            assert!(tiers(t).is_none(), "{t}");
        }
    }

    #[test]
    fn a_soldier_with_no_picks_gets_the_tag() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        let key = doc.view["Soldiers"].as_object().unwrap().keys().find(|k| k.contains("Ana")).cloned().unwrap();
        let e = crate::tree::esc(&key);
        // Forget the only pick, then learn another: the array goes empty and back.
        doc.set(&format!("/Soldiers/{e}/Forget ability/Rank 1.1: Squadsight"), json!("Forget")).unwrap();
        let empty = doc.to_bytes().unwrap();
        let mut doc = parse(&empty).unwrap();
        assert_eq!(doc.view["Soldiers"][&key]["Abilities"][0][0]["Learned"], false);
        doc.set(&format!("/Soldiers/{e}/Learn ability/Rank 1.2: PistolStandardShot"), json!("Learn")).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Soldiers"][&key]["Abilities"][0][1]["Learned"], true);
    }

    #[test]
    fn a_soldier_without_the_tag_gets_it_added() {
        let mut d = sample();
        // Take the whole tag out of the soldier and shorten its length to match.
        let (id, at, _, props) = scan(&d).into_iter().find(|o| get(&o.3, PICKS).is_some()).unwrap();
        let a = get(&props, PICKS).unwrap();
        let (from, to) = (a.start, a.end);
        d.drain(from..to);
        let len = i32_at(&d, at - 8).unwrap() - (to - from) as i32;
        d[at - 8..at - 4].copy_from_slice(&len.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        let key = doc.view["Soldiers"].as_object().unwrap().keys().find(|k| k.contains("Ana")).cloned().unwrap();
        doc.set(&format!("/Soldiers/{}/Learn ability/Rank 1.1: Squadsight", crate::tree::esc(&key)), json!("Learn")).unwrap();
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view["Soldiers"][&key]["Abilities"][0][0]["Learned"], true);
        assert_eq!(id, 20);
    }

    #[test]
    fn reads_hq_and_soldiers() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        let v = &doc.view;
        assert_eq!(v.pointer("/Resources/Supplies"), Some(&250.into()));
        assert_eq!(v.pointer("/Resources/Intel"), Some(&40.into()));
        let s = v.pointer("/Soldiers/0020 Ana Test").unwrap();
        assert_eq!(s["Class"], "Ranger");
        assert_eq!(s["Rank"], 2);
        assert_eq!(s["Missions"], 4);
        assert_eq!(s["Stats"]["Aim"], 70.0);
        assert_eq!(s["Equipment"], serde_json::json!([{ "Slot": "PrimaryWeapon", "Item": "SniperRifle_CV", "tier": "PrimaryWeapon: SniperRifle" }]));
        assert_eq!(s["Abilities"], serde_json::json!([[{ "Ability": "Squadsight", "Learned": true, "option": "Rank 1.1: Squadsight" }, { "Ability": "PistolStandardShot", "Learned": false, "option": "Rank 1.2: PistolStandardShot" }]]));
        doc.set("/Resources/Supplies", 999.into()).unwrap();
        doc.set("/Soldiers/0020 Ana Test/Stats/HP", 10.0.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let doc2 = parse(&out).unwrap();
        assert_eq!(doc2.view.pointer("/Resources/Supplies"), Some(&999.into()));
        assert_eq!(doc2.view.pointer("/Soldiers/0020 Ana Test/Stats/HP"), Some(&10.0.into()));
        // Current and base max follow: all three 10.0 now.
        let ten = 10.0f32.to_le_bytes();
        assert_eq!(out.windows(4).filter(|w| *w == ten).count(), 3);
    }

    /// `XCOM2_WOTC_SAVE=<War of the Chosen save> cargo test --lib xcom2::tests::wotc_tree -- --ignored --nocapture`:
    /// every promoted soldier has an ability tree with learned abilities in it, and carries gear.
    #[test]
    #[ignore]
    fn wotc_tree() {
        use crate::formats::{decode_with, Content, Options};
        let Ok(p) = std::env::var("XCOM2_WOTC_SAVE") else { return };
        let d = decode_with(&std::fs::read(p).unwrap(), &Options::default());
        let Content::Tree(doc) = d.content else { panic!("not a tree") };
        let mut promoted = 0;
        for (k, s) in doc.view["Soldiers"].as_object().unwrap() {
            let gear = s["Equipment"].as_array().map(Vec::len).unwrap_or(0);
            assert!(gear > 0, "{k} carries nothing");
            if s["Rank"].as_i64().unwrap_or(0) > 0 && s["Class"] != "Rookie" {
                let learned: Vec<&str> = s["Abilities"].as_array().unwrap().iter().flat_map(|r| r.as_array().unwrap()).filter(|a| a["Learned"] == true).map(|a| a["Ability"].as_str().unwrap()).collect();
                assert!(!learned.is_empty(), "{k}: no learned abilities");
                println!("{k} {}: {} | {}", s["Class"], learned.join(", "), s["Equipment"]);
                promoted += 1;
            }
        }
        assert!(promoted > 0);
    }

    /// Research aid: SAVE_EDITOR_XCOM2 = unpacked XCOM 2 data.
    #[test]
    #[ignore]
    fn real_save() {
        let d = std::fs::read(std::env::var("SAVE_EDITOR_XCOM2").unwrap()).unwrap();
        let t = std::time::Instant::now();
        let doc = parse(&d).unwrap();
        println!("{:?}\n{}", t.elapsed(), serde_json::to_string_pretty(&doc.view).unwrap().chars().take(6000).collect::<String>());
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}


#[cfg(test)]
mod chimera_tests {
    /// `XCOM2_SAVE=<save> cargo test --lib chimera_tests -- --ignored --nocapture`: an agent's rank
    /// and a stat are edited, saved and read back through the app's save check.
    #[test]
    #[ignore]
    fn agent_edits_round_trip() {
        use crate::formats::{decode_with, encode, verified, Content, Options};
        let Ok(p) = std::env::var("XCOM2_SAVE") else { return };
        let raw = std::fs::read(p).unwrap();
        let opts = Options::default();
        let d = decode_with(&raw, &opts);
        let Content::Tree(mut doc) = d.content else { panic!("not a tree") };
        assert_eq!(doc.view["Edition"], "XCOM: Chimera Squad");
        let agents = doc.view["Soldiers"].as_object().unwrap().clone();
        assert!(agents.len() >= 2, "agents found");
        let (name, a) = agents.iter().next().unwrap();
        println!("{name}: {a}");
        let esc = crate::tree::esc(name);
        doc.set(&format!("/Soldiers/{esc}/Kills toward promotion"), serde_json::json!(77)).unwrap();
        let content = Content::Tree(doc);
        let bytes = encode(&d.layers, &content).unwrap();
        let back = decode_with(&bytes, &opts).content;
        assert!(verified(&back, &content));
        let Content::Tree(t) = back else { panic!() };
        assert_eq!(t.view["Soldiers"][name]["Kills toward promotion"].as_f64(), Some(77.0));
    }
}

#[cfg(test)]
mod learn_tests {
    use crate::formats::{decode_with, encode, verified, Content, Options};

    /// `XCOM2_SAVE=<WotC save> cargo test --lib learn_tests -- --ignored --nocapture`: an ability is
    /// learned (the save grows), re-read, then forgotten (it shrinks to the original data).
    #[test]
    #[ignore]
    fn learn_and_forget_on_a_real_save() {
        let Ok(p) = std::env::var("XCOM2_SAVE") else { return };
        let raw = std::fs::read(p).unwrap();
        let opts = Options::default();
        let d = decode_with(&raw, &opts);
        let Content::Tree(doc) = &d.content else { panic!("not a tree") };
        let original = doc.to_bytes().unwrap();
        let soldiers = doc.view["Soldiers"].as_object().unwrap().clone();
        let mut done = 0;
        for (name, s) in &soldiers {
            let Some(learn) = s.get("Learn ability").and_then(|v| v.as_object()) else { continue };
            let Some(label) = learn.keys().next().cloned() else { continue };
            let (e, l) = (crate::tree::esc(name), crate::tree::esc(&label));
            let Content::Tree(mut doc) = decode_with(&raw, &opts).content else { panic!() };
            doc.set(&format!("/Soldiers/{e}/Learn ability/{l}"), serde_json::json!("Learn")).unwrap();
            let content = Content::Tree(doc);
            let grown = encode(&d.layers, &content).unwrap();
            let back = decode_with(&grown, &opts);
            assert!(verified(&back.content, &content), "{name}");
            let Content::Tree(t) = &back.content else { panic!() };
            assert!(t.view["Soldiers"][name]["Forget ability"].get(&label).is_some(), "{name} {label} learned");
            assert!(t.view["Soldiers"][name]["Learn ability"].get(&label).is_none());
            for (o, v) in &soldiers {
                if o != name {
                    assert_eq!(&t.view["Soldiers"][o], v, "other soldier {o} unchanged");
                }
            }
            let Content::Tree(mut t2) = back.content else { panic!() };
            t2.set(&format!("/Soldiers/{e}/Forget ability/{l}"), serde_json::json!("Forget")).unwrap();
            let shrunk = encode(&back.layers, &Content::Tree(t2)).unwrap();
            let Content::Tree(t3) = decode_with(&shrunk, &opts).content else { panic!() };
            assert_eq!(t3.to_bytes().unwrap(), original, "{name}: forgetting it restores the original data");
            println!("{name}: {label} learned, grown by {} bytes, forgotten again", grown.len() as i64 - raw.len() as i64);
            done += 1;
            if done == 3 {
                break;
            }
        }
        assert!(done > 0, "a soldier with a tree was found");
    }

    /// `XCOM2_SAVE=<save> cargo test --lib tiers_on_a_real_save -- --ignored --nocapture`: every
    /// item with tiers goes to its top one and back to where it was.
    #[test]
    #[ignore]
    fn tiers_on_a_real_save() {
        let Ok(p) = std::env::var("XCOM2_SAVE") else { return };
        let raw = std::fs::read(p).unwrap();
        let opts = Options::default();
        let d = decode_with(&raw, &opts);
        let Content::Tree(doc) = &d.content else { panic!("not a tree") };
        let (original, mut up) = (doc.to_bytes().unwrap(), doc.clone());
        let mut old = vec![];
        for (name, s) in doc.view["Soldiers"].as_object().unwrap() {
            for (label, now) in s.get("Item tier").and_then(|v| v.as_object()).into_iter().flatten() {
                let p = format!("/Soldiers/{}/Item tier/{}", crate::tree::esc(name), crate::tree::esc(label));
                let top = if up.choices(&p).unwrap().last().unwrap() == now { up.choices(&p).unwrap()[0].clone() } else { up.choices(&p).unwrap().last().unwrap().clone() };
                up.set(&p, serde_json::json!(top)).unwrap();
                old.push((p, now.clone(), top));
            }
        }
        println!("{} items with tiers", old.len());
        let content = Content::Tree(up);
        let bytes = encode(&d.layers, &content).unwrap();
        let back = decode_with(&bytes, &opts);
        assert!(verified(&back.content, &content));
        let Content::Tree(mut t) = back.content else { panic!() };
        for (p, now, top) in old {
            assert_eq!(t.view.pointer(&p).unwrap(), &serde_json::json!(top));
            t.set(&p, now).unwrap();
        }
        assert_eq!(t.to_bytes().unwrap(), original);
    }
}
