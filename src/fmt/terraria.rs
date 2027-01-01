//! Terraria player files (`.plr`, after the AES layer is removed), Terraria 1.4+ and 1.3.5
//! (which tModLoader 1.3 still writes).
//!
//! The format is a packed sequence of fields that depends on the file version. We
//! walk it up to the end of the containers (inventory, piggy bank, safe, forge, void
//! vault) and edit those fields in place, then on to the angler quest count and the golf score
//! when what follows reads as it should. Everything after stays untouched.

use crate::i18n::tx;
use crate::tree::{esc, int_in, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub(crate) const EMPTY: &str = "(empty)";
pub(crate) const NO_PREFIX: &str = "(none)";
const DIFFICULTY: [&str; 4] = ["Classic", "Mediumcore", "Hardcore", "Journey"];

/// The difficulties the version of the game has: Journey came with 1.4.
fn difficulties(version: i32) -> &'static [&'static str] {
    if before_1_4(version) { &DIFFICULTY[..3] } else { &DIFFICULTY }
}
pub(crate) const MIN_VERSION: i32 = 230; // Terraria 1.4.0

/// Whether a player or world file was written by Terraria 1.3.5.
pub(crate) fn is_1_3(version: i32) -> bool {
    (190..=194).contains(&version)
}
/// Whether a player file was written by Terraria 1.3.0, before the Defender's Forge, the Old
/// One's Army and the hotbar's D-pad slots.
fn is_1_3_0(version: i32) -> bool {
    (145..=163).contains(&version)
}

fn before_1_4(version: i32) -> bool {
    is_1_3(version) || is_1_3_0(version)
}

/// What 1.3.5 and 1.3.0 know: item ids below these (they empty a slot with another), modifiers
/// up to this one, and stacks of this many.
const ITEMS_1_3: i32 = 3930;
const ITEMS_1_3_0: i32 = 3601;
const LAST_PREFIX_1_3: u8 = 83;
const STACK_1_3: i64 = 999;
const STACK: i64 = 9999;

/// The largest stack to offer where there are `now`: mods lift the game's own limit.
pub(crate) fn stack_cap(version: i32, now: i64) -> i64 {
    if before_1_4(version) { STACK_1_3.max(now) } else { STACK }
}

/// The id of an item the version of the game knows.
pub(crate) fn known_item(version: i32, name: &str) -> Option<i32> {
    item_id(name).filter(|&i| !before_1_4(version) || i < if is_1_3_0(version) { ITEMS_1_3_0 } else { ITEMS_1_3 })
}

pub(crate) fn known_prefix(version: i32, name: &str) -> Option<u8> {
    prefix_id(name).filter(|&p| !before_1_4(version) || p <= LAST_PREFIX_1_3)
}

/// The items to choose from, by name or by id, and the modifiers.
pub(crate) fn item_choices(version: i32, by_id: bool) -> Arc<Vec<String>> {
    static OLD: [OnceLock<[Arc<Vec<String>>; 2]>; 2] = [const { OnceLock::new() }; 2];
    let t = tables();
    let all = [&t.item_list, &t.item_list_by_id];
    if !before_1_4(version) {
        return all[usize::from(by_id)].clone();
    }
    OLD[usize::from(is_1_3_0(version))].get_or_init(|| all.map(|l| Arc::new(l.iter().filter(|n| known_item(version, n).is_some()).cloned().collect())))[usize::from(by_id)].clone()
}

pub(crate) fn prefix_choices(version: i32) -> Arc<Vec<String>> {
    let all = &tables().prefix_list;
    if before_1_4(version) { Arc::new(all.iter().filter(|n| known_prefix(version, n).is_some()).cloned().collect()) } else { all.clone() }
}

pub(crate) struct Tables {
    items: HashMap<i32, String>,
    item_ids: HashMap<String, i32>,
    pub(crate) item_list: Arc<Vec<String>>,
    /// The same names in item id order.
    pub(crate) item_list_by_id: Arc<Vec<String>>,
    prefixes: Vec<String>,
    pub(crate) prefix_list: Arc<Vec<String>>,
}

pub(crate) fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut items = HashMap::new();
        let mut prefixes = vec![String::new(); 1];
        for line in crate::packed_text!("fmt/data/terraria.txt").lines() {
            let mut parts = line.splitn(2, '\t');
            let (Some(id), Some(name)) = (parts.next(), parts.next()) else { continue };
            if let Some(i) = id.strip_prefix('I').and_then(|n| n.parse().ok()) {
                items.insert(i, name.to_string());
            } else if let Some(i) = id.strip_prefix('P').and_then(|n| n.parse::<usize>().ok()) {
                if prefixes.len() <= i {
                    prefixes.resize(i + 1, String::new());
                }
                prefixes[i] = name.to_string();
            }
        }
        let item_ids = items.iter().map(|(k, v)| (v.to_lowercase(), *k)).collect();
        let mut sorted: Vec<&String> = items.values().collect();
        sorted.sort_by_key(|s| s.to_lowercase());
        let mut item_list = vec![EMPTY.to_string()];
        item_list.extend(sorted.into_iter().cloned());
        let mut ids: Vec<(&i32, &String)> = items.iter().collect();
        ids.sort();
        let mut by_id = vec![EMPTY.to_string()];
        by_id.extend(ids.into_iter().map(|(_, n)| n.clone()));
        let mut prefix_list = vec![NO_PREFIX.to_string()];
        prefix_list.extend(prefixes.iter().filter(|p| !p.is_empty()).cloned());
        Tables { items, item_ids, item_list: Arc::new(item_list), item_list_by_id: Arc::new(by_id), prefixes, prefix_list: Arc::new(prefix_list) }
    })
}

pub(crate) fn item_name(id: i32) -> String {
    match id {
        0 => EMPTY.into(),
        _ => tables().items.get(&id).cloned().unwrap_or_else(|| format!("#{id}")),
    }
}

pub(crate) fn item_id(name: &str) -> Option<i32> {
    let n = name.trim();
    if n.is_empty() || n.eq_ignore_ascii_case(EMPTY) {
        return Some(0);
    }
    if let Some(num) = n.strip_prefix('#') {
        return num.parse().ok().filter(|&i| i > 0);
    }
    tables().item_ids.get(&n.to_lowercase()).copied()
}

pub(crate) fn prefix_name(id: u8) -> String {
    match tables().prefixes.get(id as usize) {
        _ if id == 0 => NO_PREFIX.into(),
        Some(p) if !p.is_empty() => p.clone(),
        _ => format!("#{id}"),
    }
}

pub(crate) fn prefix_id(name: &str) -> Option<u8> {
    let n = name.trim();
    if n.eq_ignore_ascii_case(NO_PREFIX) || n.is_empty() {
        return Some(0);
    }
    if let Some(num) = n.strip_prefix('#') {
        return num.parse().ok();
    }
    tables().prefixes.iter().position(|p| p.eq_ignore_ascii_case(n)).map(|i| i as u8)
}

// ------------------------------------------------------------------ reader

struct Reader<'a> {
    d: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<usize, String> {
        let at = self.pos;
        if at.saturating_add(n) > self.d.len() {
            return Err(problem!(CutOff, "unexpected end of player file").into());
        }
        self.pos += n;
        Ok(at)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.d[self.take(1)?])
    }
    fn i32(&mut self) -> Result<i32, String> {
        let o = self.take(4)?;
        Ok(i32::from_le_bytes(self.d[o..o + 4].try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64, String> {
        let o = self.take(8)?;
        Ok(i64::from_le_bytes(self.d[o..o + 8].try_into().unwrap()))
    }
    /// .NET string: 7-bit encoded length then UTF-8. Returns (start, end, text).
    fn string(&mut self) -> Result<(usize, usize, String), String> {
        let start = self.pos;
        let (mut len, mut shift) = (0usize, 0);
        loop {
            let b = self.u8()?;
            len |= ((b & 0x7F) as usize) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 28 {
                return Err(problem!(Damaged, "bad string").into());
            }
        }
        let o = self.take(len)?;
        let s = std::str::from_utf8(&self.d[o..o + len]).map_err(|_| problem!(Damaged, "bad string"))?.to_string();
        Ok((start, self.pos, s))
    }
}

fn net_string(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut n = s.len();
    while n >= 0x80 {
        out.push((n as u8 & 0x7F) | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend_from_slice(s.as_bytes());
    out
}

// ------------------------------------------------------------------ fields

#[derive(Clone, Debug)]
enum Field {
    Name { start: usize, end: usize },
    Difficulty { at: usize },
    Int { at: usize, min: i32, max: i32 },
    Bool { at: usize },
    Item { at: usize },
    Stack { at: usize, max: i64 },
    Prefix { at: usize },
}

#[derive(Default)]
struct Builder {
    version: i32,
    fields: Vec<Field>,
    editable: HashMap<String, usize>,
}

impl Builder {
    fn add(&mut self, map: &mut Map<String, Value>, base: &str, key: &str, v: Value, f: Field) {
        self.editable.insert(format!("{base}/{}", esc(key)), self.fields.len());
        self.fields.push(f);
        map.insert(key.to_string(), v);
    }

    /// An item slot: id (i32), [stack (i32)], prefix (u8), [favorite (bool)].
    /// `extra`: one more byte after the prefix (the favorite mark), as armor and dye slots
    /// have since 1.4.5.
    fn slot(&mut self, r: &mut Reader, parent: &mut Map<String, Value>, base: &str, key: &str, stack: bool, fav: bool, extra: bool) -> Result<(), String> {
        let ptr = format!("{base}/{}", esc(key));
        let mut m = Map::new();
        let at = r.take(4)?;
        let id = i32::from_le_bytes(r.d[at..at + 4].try_into().unwrap());
        // Sanity checks: a misread layout shows up as nonsense ids/stacks right away.
        // (1.3.5 files are read exactly to their end instead, so any stack a cheat made is fine.)
        if !(0..20_000).contains(&id) {
            return Err(problem!(Layout, "unexpected player layout").into());
        }
        self.add(&mut m, &ptr, "Item", Value::from(item_name(id)), Field::Item { at });
        if stack {
            let s = r.take(4)?;
            let n = i32::from_le_bytes(r.d[s..s + 4].try_into().unwrap());
            if n < 0 || (n > 1_000_000 && !before_1_4(self.version)) {
                return Err(problem!(Layout, "unexpected player layout").into());
            }
            self.add(&mut m, &ptr, "Stack", Value::from(n), Field::Stack { at: s, max: stack_cap(self.version, n.into()) });
        }
        let p = r.take(1)?;
        self.add(&mut m, &ptr, "Prefix", Value::from(prefix_name(r.d[p])), Field::Prefix { at: p });
        if extra {
            r.take(1)?;
        }
        if fav {
            let f = r.take(1)?;
            if r.d[f] > 1 {
                return Err(problem!(Layout, "unexpected player layout").into());
            }
            self.add(&mut m, &ptr, "Favorite", Value::Bool(r.d[f] != 0), Field::Bool { at: f });
        }
        parent.insert(key.to_string(), Value::Object(m));
        Ok(())
    }

    fn container(&mut self, r: &mut Reader, root: &mut Map<String, Value>, title: &str, n: usize, stack: bool, fav: bool) -> Result<(), String> {
        let base = format!("/{}", esc(title));
        let mut m = Map::new();
        for i in 0..n {
            self.slot(r, &mut m, &base, &format!("Slot {}", i + 1), stack, fav, false)?;
        }
        root.insert(title.to_string(), Value::Object(m));
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct PlrBackend {
    version: i32,
    raw: Vec<u8>,
    fields: Vec<Field>,
    /// For each slot's Item leaf: pointers of its Stack and Prefix (for empty/new items).
    slot_ptrs: HashMap<usize, (Option<String>, String)>,
}

impl Backend for PlrBackend {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (leaf, v) in changes {
            let (at, bytes) = match &self.fields[*leaf] {
                Field::Name { start, end } => {
                    let s = v.as_str().ok_or(problem!(Text))?;
                    p.add(*start, *end, net_string(s));
                    continue;
                }
                Field::Difficulty { at } => {
                    let i = difficulties(self.version).iter().position(|d| Some(*d) == v.as_str()).ok_or(problem!(NotInGame))?;
                    (*at, vec![i as u8])
                }
                Field::Int { at, min, max } => (*at, (int_in(v, *min as i128, *max as i128, "This value")? as i32).to_le_bytes().to_vec()),
                Field::Bool { at } => (*at, vec![u8::from(v.as_bool().ok_or(problem!(OnOff))?)]),
                Field::Item { at } => (*at, known_item(self.version, v.as_str().ok_or(problem!(Text))?).ok_or(problem!(NotInGame))?.to_le_bytes().to_vec()),
                Field::Stack { at, max } => (*at, (int_in(v, 0, (*max).into(), "Stack")? as i32).to_le_bytes().to_vec()),
                Field::Prefix { at } => (*at, vec![known_prefix(self.version, v.as_str().ok_or(problem!(Text))?).ok_or(problem!(NotInGame))?]),
            };
            p.add(at, at + bytes.len(), bytes);
        }
        p.apply(&self.raw)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let s = || v.as_str().ok_or_else(|| problem!(Text).to_string());
        match &self.fields[leaf] {
            Field::Name { .. } => match s()?.chars().count() {
                0 => Err(problem!(Empty).into()),
                n if n > 20 => Err("Terraria names can be at most 20 characters".into()),
                _ => Ok(()),
            },
            Field::Difficulty { .. } => difficulties(self.version).contains(&s()?).then_some(()).ok_or_else(|| problem!(NotInGame).into()),
            Field::Int { min, max, .. } => int_in(v, *min as i128, *max as i128, "This value").map(|_| ()),
            Field::Bool { .. } => Ok(()),
            Field::Item { .. } => known_item(self.version, s()?).map(|_| ()).ok_or_else(|| problem!(NotInGame, fmt "there's no item called \u{201C}{}\u{201D}", s().unwrap_or_default())),
            Field::Stack { max, .. } => int_in(v, 0, (*max).into(), "Stack").map(|_| ()),
            Field::Prefix { .. } => known_prefix(self.version, s()?).map(|_| ()).ok_or_else(|| problem!(NotInGame).into()),
        }
    }

    fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        let (Field::Item { .. }, Some((stack, prefix))) = (&self.fields[leaf], self.slot_ptrs.get(&leaf)) else { return vec![] };
        let item_ptr = format!("{}/Item", prefix.rsplit_once('/').map_or("", |p| p.0));
        let empty = view.pointer(&item_ptr).and_then(Value::as_str) == Some(EMPTY);
        let mut out = Vec::new();
        if let Some(stack) = stack {
            let n = view.pointer(stack).and_then(Value::as_i64).unwrap_or(0);
            if empty {
                out.push((stack.clone(), Value::from(0)));
            } else if n <= 0 {
                out.push((stack.clone(), Value::from(1)));
            }
        }
        if empty {
            out.push((prefix.clone(), Value::from(NO_PREFIX)));
        }
        out
    }

    fn choices(&self, leaf: usize, _view: &Value) -> Option<Arc<Vec<String>>> {
        match &self.fields[leaf] {
            Field::Item { .. } => Some(item_choices(self.version, false)),
            Field::Prefix { .. } => Some(prefix_choices(self.version)),
            Field::Difficulty { .. } => Some(Arc::new(difficulties(self.version).iter().map(|s| s.to_string()).collect())),
            _ => None,
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// For a Terraria player or world file saved before 1.3.5 (which these readers don't open): a
/// note saying why it shows as hex and how to bring it up to date.
pub fn old_version_hint(d: &[u8]) -> Option<String> {
    if d.len() <= 24 || &d[4..11] != b"relogic" {
        return None;
    }
    let v = i32::from_le_bytes(d[0..4].try_into().ok()?);
    let (min, text) = match d[11] {
        3 => (MIN_VERSION, crate::i18n::tx("This Terraria player was saved by a version older than 1.4 (file version {0}), so it is shown as hex. Load the character in the current game and let the game save it once; it then opens in the dedicated editor.")),
        2 => (225, crate::i18n::tx("This Terraria world was saved by a version older than 1.4 (file version {0}), so it is shown as hex. Load the world in the current game and let the game save it once; it then opens in the dedicated editor.")),
        _ => return None,
    };
    ((0..min).contains(&v) && !is_1_3(v) && !(d[11] == 3 && is_1_3_0(v))).then(|| crate::i18n::trf(text, &[&v]))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 24 && &d[4..11] == b"relogic" && d[11] == 3
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Terraria player").into());
    }
    let v = i32::from_le_bytes(d[0..4].try_into().unwrap());
    if v < MIN_VERSION && !before_1_4(v) {
        return Err(problem!(Version, fmt "player file version {v} is older than Terraria 1.4"));
    }
    // File versions above 318 (Terraria 1.4.5) come in two layouts seen in real files: with the
    // extra bytes the code below reads, or laid out like 1.4.4. A wrong guess shows up as
    // nonsense item ids right away, so the layout that fits is used. When both fit (a character
    // with nothing in any slot), nothing tells them apart and an edit could land at the wrong
    // place in the file, so the file is not opened for editing.
    if v > 318 {
        return match (parse_layout(d, true), parse_layout(d, false)) {
            (Ok(doc), Err(_)) | (Err(_), Ok(doc)) => Ok(doc),
            (Ok(_), Ok(_)) => Err(problem!(Layout, "can't tell which player layout this file uses (every slot is empty)").into()),
            (Err(e), Err(_)) => Err(e),
        };
    }
    parse_layout(d, false)
}

/// What follows the containers, up to the golf score: where the number of finished angler quests
/// and that score are (1.3 has no golf, and ends before it). None when anything on the way isn't what the game writes there.
fn tail(r: &mut Reader, v: i32) -> Option<(usize, usize)> {
    let flags = |r: &mut Reader, n: usize| (0..n).all(|_| r.u8().is_ok_and(|b| b <= 1));
    if v >= 199 {
        r.u8().ok()?; // void bag open
    }
    for _ in 0..if v >= 252 { 44 } else { 22 } {
        let (buff, time) = (r.i32().ok()?, r.i32().ok()?);
        if !(0..1000).contains(&buff) || time < 0 {
            return None;
        }
    }
    // Spawn points by world, at most 200, ended by -1.
    for n in 0.. {
        match r.i32().ok()? {
            -1 => break,
            x if n < 200 && (0..20_000).contains(&x) => {}
            _ => return None,
        }
        if !(0..20_000).contains(&r.i32().ok()?) {
            return None;
        }
        r.i32().ok()?;
        r.string().ok()?;
    }
    // Hotbar locked, and which of the 13 info displays are hidden.
    if !flags(r, 1 + 13) {
        return None;
    }
    let angler = r.take(4).ok()?;
    if is_1_3_0(v) {
        return (i32::from_le_bytes(r.d[angler..angler + 4].try_into().unwrap()) >= 0).then_some((angler, angler));
    }
    // Four hotbar slots of the D-pad and the switches of the building accessories.
    let in_range = |r: &mut Reader, n: usize, lo: i32, hi: i32| (0..n).all(|_| r.i32().is_ok_and(|x| (lo..=hi).contains(&x)));
    if !in_range(r, 4, -1, 58) || !in_range(r, if is_1_3(v) { 10 } else { 12 }, 0, 10) {
        return None;
    }
    r.i32().ok()?; // the Tavernkeep's quests
    if is_1_3(v) {
        return (i32::from_le_bytes(r.d[angler..angler + 4].try_into().unwrap()) >= 0).then_some((angler, angler));
    }
    if r.u8().ok()? == 1 {
        r.i32().ok()?; // time to respawn
    }
    // When the character was saved: a .NET time, whose two highest bits say which kind.
    let ticks = (r.i64().ok()? as u64) & !(3 << 62);
    if !(630_000_000_000_000_000..700_000_000_000_000_000).contains(&ticks) {
        return None;
    }
    let golf = r.take(4).ok()?;
    [angler, golf].iter().all(|&at| i32::from_le_bytes(r.d[at..at + 4].try_into().unwrap()) >= 0).then_some((angler, golf))
}

fn parse_layout(d: &[u8], new: bool) -> Result<TreeDoc, String> {
    let mut r = Reader { d, pos: 0 };
    let v = r.i32()?;
    r.take(7 + 1 + 4 + 8)?; // signature, file type, revision, favourite flags
    let mut b = Builder { version: v, ..Default::default() };
    let mut root = Map::new();
    let mut ch = Map::new();
    let cp = "/Character";
    let (start, end, name) = r.string()?;
    b.add(&mut ch, cp, "Name", Value::from(name), Field::Name { start, end });
    let at = r.take(1)?;
    let diff = d[at] as usize;
    if diff < difficulties(v).len() {
        b.add(&mut ch, cp, "Difficulty", Value::from(DIFFICULTY[diff]), Field::Difficulty { at });
    }
    let ticks = r.i64()?;
    ch.insert("File version".into(), Value::from(v));
    ch.insert("Play time (hours)".into(), Value::from((ticks as f64 / 36e9 * 10.0).round() / 10.0));
    r.i32()?; // hair
    r.u8()?; // hair dye
    if v >= 283 {
        r.u8()?; // team
    }
    r.take(2 + 1 + 1)?; // hidden accessories, hidden pets, skin variant
    let int = |b: &mut Builder, r: &mut Reader, ch: &mut Map<String, Value>, key: &str, min: i32, max: i32| -> Result<(), String> {
        let at = r.take(4)?;
        let n = i32::from_le_bytes(d[at..at + 4].try_into().unwrap());
        b.add(ch, cp, key, Value::from(n), Field::Int { at, min, max });
        Ok(())
    };
    // The game caps max life at 500, max mana at 200 and current mana at 400 when it loads a
    // player (current life can be higher thanks to buffs).
    int(&mut b, &mut r, &mut ch, "Life", 0, 2000)?;
    int(&mut b, &mut r, &mut ch, "Max life", 100, 500)?;
    int(&mut b, &mut r, &mut ch, "Mana", 0, 400)?;
    int(&mut b, &mut r, &mut ch, "Max mana", 20, 200)?;
    let mut upgrades = Map::new();
    let up = "/Permanent upgrades";
    let flag = |b: &mut Builder, r: &mut Reader, m: &mut Map<String, Value>, key: Option<&str>| -> Result<(), String> {
        let at = r.take(1)?;
        if let Some(k) = key {
            b.add(m, up, k, Value::Bool(d[at] != 0), Field::Bool { at });
        }
        Ok(())
    };
    flag(&mut b, &mut r, &mut upgrades, Some(tx("Extra accessory slot (Demon Heart)")))?;
    if v >= 229 {
        flag(&mut b, &mut r, &mut upgrades, Some(tx("Torch God's Favor")))?;
        flag(&mut b, &mut r, &mut upgrades, None)?; // using biome torches (unused copy)
    }
    if v >= 256 {
        flag(&mut b, &mut r, &mut upgrades, Some(tx("Artisan Loaf eaten")))?;
    }
    if new && v >= 324 {
        r.take(1)?; // reserved, the game writes it as off
    }
    if v >= 260 {
        for k in [tx("Vital Crystal used"), tx("Aegis Fruit used"), tx("Arcane Crystal used"), tx("Galaxy Pearl used"), tx("Gummy Worm used"), tx("Ambrosia used")] {
            flag(&mut b, &mut r, &mut upgrades, Some(k))?;
        }
    }
    if !is_1_3_0(v) {
        flag(&mut b, &mut r, &mut upgrades, Some(tx("Old One's Army defeated")))?;
    }
    // Files with the longer equipment slots from before version 322 have an extra byte
    // somewhere around the tax field, so tax isn't editable in those.
    if new && v < 322 {
        r.take(5)?;
    } else {
        int(&mut b, &mut r, &mut ch, "Tax money collected (copper)", 0, i32::MAX)?;
    }
    if v >= 254 {
        int(&mut b, &mut r, &mut ch, "Deaths (enemies)", 0, i32::MAX)?;
        int(&mut b, &mut r, &mut ch, "Deaths (players)", 0, i32::MAX)?;
    }
    r.take(7 * 3)?; // colours
    root.insert("Character".into(), Value::Object(ch));
    root.insert("Permanent upgrades".into(), Value::Object(upgrades));

    // Equipment: 10 armor/accessory, 10 vanity, 10 dye slots (item id + prefix).
    let mut eq = Map::new();
    let names = ["Helmet", "Chestplate", "Leggings", "Accessory 1", "Accessory 2", "Accessory 3", "Accessory 4", "Accessory 5", "Accessory 6", "Accessory 7"];
    for group in ["", "Vanity ", "Dye "] {
        for n in names {
            b.slot(&mut r, &mut eq, "/Equipment", &format!("{group}{n}"), false, false, new)?;
        }
    }
    b.container(&mut r, &mut root, "Inventory", 50, true, true)?;
    let mut coins = Map::new();
    for i in 0..4 {
        b.slot(&mut r, &mut coins, "/Coins and ammo", &format!("Coin slot {}", i + 1), true, true, false)?;
    }
    for i in 0..4 {
        b.slot(&mut r, &mut coins, "/Coins and ammo", &format!("Ammo slot {}", i + 1), true, true, false)?;
    }
    root.insert("Coins and ammo".into(), Value::Object(coins));
    for n in ["Pet", "Pet dye", "Light pet", "Light pet dye", "Minecart", "Minecart dye", "Mount", "Mount dye", "Hook", "Hook dye"] {
        b.slot(&mut r, &mut eq, "/Equipment", n, false, false, false)?;
    }
    root.insert("Equipment".into(), Value::Object(eq));
    b.container(&mut r, &mut root, "Piggy bank", 40, true, false)?;
    b.container(&mut r, &mut root, "Safe", 40, true, false)?;
    if !is_1_3_0(v) {
        b.container(&mut r, &mut root, "Defender's Forge", 40, true, false)?;
    }
    let counts = if before_1_4(v) {
        // The last thing in the file: anything left over, or short, is another layout.
        let angler = tail(&mut r, v).filter(|_| r.pos == d.len()).ok_or(problem!(Layout, "unexpected player layout"))?.0;
        vec![("Angler quests completed", angler)]
    } else {
        b.container(&mut r, &mut root, "Void Vault", 40, true, v >= 255)?;
        tail(&mut r, v).map(|(angler, golf)| vec![("Angler quests completed", angler), ("Golf score", golf)]).unwrap_or_default()
    };
    if let Some(Value::Object(ch)) = root.get_mut("Character") {
        for (key, at) in counts {
            let n = i32::from_le_bytes(d[at..at + 4].try_into().unwrap());
            b.add(ch, cp, key, Value::from(n), Field::Int { at, min: 0, max: i32::MAX });
        }
    }

    let mut slot_ptrs = HashMap::new();
    for (ptr, &leaf) in &b.editable {
        if let (Some(base), Field::Item { .. }) = (ptr.strip_suffix("/Item"), &b.fields[leaf]) {
            let stack = format!("{base}/Stack");
            let stack = b.editable.contains_key(&stack).then_some(stack);
            slot_ptrs.insert(leaf, (stack, format!("{base}/Prefix")));
        }
    }
    let backend = PlrBackend { version: v, raw: d.to_vec(), fields: b.fields, slot_ptrs };
    let doc = TreeDoc::new(Value::Object(root), b.editable, "Terraria player", Box::new(backend));
    Ok(doc.with_note(crate::i18n::tx("Close Terraria (or at least go back to the title screen) before saving, or the game will overwrite your edit.")))
}

/// A made-up player file of `version` (1.4.4 to 1.4.4.9) with `items` (inventory slot
/// from 0, item id, stack) and the same in the piggy bank (`bank`).
#[cfg(test)]
pub(crate) fn synthetic(version: i32, items: &[(usize, i32, i32)], bank: &[(usize, i32, i32)]) -> Vec<u8> {
    assert!((260..=318).contains(&version));
    let mut d = version.to_le_bytes().to_vec();
    d.extend(b"relogic");
    d.push(3);
    d.extend([0u8; 12]);
    d.extend(net_string("Tester"));
    d.push(0); // classic
    d.extend(36_000_000_000i64.to_le_bytes());
    d.extend([0u8; 5]); // hair, hair dye
    d.extend([0u8; 4]);
    for n in [100i32, 100, 20, 20] {
        d.extend(n.to_le_bytes());
    }
    d.extend([0u8; 3 + 1 + 6 + 1]); // upgrade flags
    d.extend(0i32.to_le_bytes()); // tax
    d.extend([0u8; 8]); // deaths
    d.extend([0u8; 21]); // colours
    d.extend(vec![0u8; 30 * 5]); // armor, vanity, dyes
    let slot = |d: &mut Vec<u8>, list: &[(usize, i32, i32)], i: usize, fav: bool| {
        let (id, n) = list.iter().find(|s| s.0 == i).map_or((0, 0), |s| (s.1, s.2));
        d.extend(id.to_le_bytes());
        d.extend(n.to_le_bytes());
        d.push(0);
        if fav {
            d.push(0);
        }
    };
    for i in 0..50 {
        slot(&mut d, items, i, true);
    }
    for i in 0..8 {
        slot(&mut d, &[], i, true);
    }
    d.extend(vec![0u8; 10 * 5]); // pet, mount, hook…
    for i in 0..40 {
        slot(&mut d, bank, i, false);
    }
    for _ in 0..2 * 40 {
        slot(&mut d, &[], 0, false);
    }
    for _ in 0..40 {
        slot(&mut d, &[], 0, true);
    }
    d.push(0); // void bag
    d.extend(vec![0u8; 44 * 8]); // buffs
    for n in [2100, 300, 77] {
        d.extend(i32::to_le_bytes(n)); // a spawn point
    }
    d.extend(net_string("World"));
    d.extend((-1i32).to_le_bytes());
    d.extend([0u8; 14]);
    d.extend(12i32.to_le_bytes()); // angler quests
    d.extend([0xFFu8; 16]);
    d.extend([0u8; 12 * 4 + 4 + 1]);
    d.extend(5_250_799_279_590_029_061i64.to_le_bytes());
    d.extend(345i32.to_le_bytes()); // golf score
    d.extend([0u8; 64]); // the rest of the file
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_player_reads() {
        let d = synthetic(279, &[(0, 22, 7)], &[(3, 9, 50)]);
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Character/File version").unwrap(), 279);
        assert_eq!(doc.view.pointer("/Inventory/Slot 1/Item").unwrap(), "Iron Bar");
        assert_eq!(doc.view.pointer("/Piggy bank/Slot 4/Stack").unwrap(), 50);
        assert_eq!(doc.to_bytes().unwrap(), d);
        // The counts behind the containers, and none when what's there doesn't read as it should.
        assert_eq!(doc.view.pointer("/Character/Golf score").unwrap(), 345);
        let mut edited = parse(&d).unwrap();
        edited.set("/Character/Angler quests completed", Value::from(30)).unwrap();
        let out = edited.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(parse(&out).unwrap().view.pointer("/Character/Angler quests completed").unwrap(), 30);
        let mut cut = d.clone();
        cut.truncate(d.len() - 90);
        assert!(parse(&cut).unwrap().view.pointer("/Character/Golf score").is_none());
    }

    /// A made-up 1.3.5 player: Iron Bars in the first slot, an endless stack from a mod in the bank.
    fn synthetic_1_3(version: i32) -> Vec<u8> {
        let first = version < 190;
        let mut d = synthetic(279, &[], &[])[..24].to_vec();
        d[..4].copy_from_slice(&version.to_le_bytes());
        d.extend(net_string("Tester"));
        d.push(0); // classic
        d.extend(36_000_000_000i64.to_le_bytes());
        d.extend([0; 5 + 4]);
        for n in [100i32, 100, 20, 20] {
            d.extend(n.to_le_bytes());
        }
        d.push(1); // the extra accessory slot
        if !first {
            d.push(0); // the Old One's Army
        }
        d.extend([0; 4 + 21 + 30 * 5]);
        d.extend([22i32.to_le_bytes(), 7i32.to_le_bytes()].concat());
        d.extend([0; 2 + 57 * 10 + 10 * 5]);
        d.extend([22i32.to_le_bytes(), i32::MAX.to_le_bytes()].concat());
        d.resize(d.len() + 1 + if first { 79 } else { 119 } * 9 + 22 * 8, 0);
        d.extend((-1i32).to_le_bytes()); // no spawn points
        d.extend([0; 14]);
        d.extend(12i32.to_le_bytes()); // angler quests
        if !first {
            d.extend([0xFF; 16]);
            d.extend([0; 10 * 4 + 4]);
        }
        d
    }

    #[test]
    fn version_1_3_players_read() {
        for version in [155, 194] {
            let d = synthetic_1_3(version);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Character"]["Angler quests completed"], 12);
            assert_eq!((&doc.view["Inventory"]["Slot 1"]["Item"], &doc.view["Piggy bank"]["Slot 1"]["Stack"]), (&"Iron Bar".into(), &i32::MAX.into()));
            assert!(doc.view.get("Void Vault").is_none() && doc.view["Character"].get("Golf score").is_none());
            // Only what that version of the game knows can be put in.
            let item = "/Inventory/Slot 1/Item";
            assert!(doc.set(item, "Zenith".into()).is_err() && !doc.choices(item).unwrap().iter().any(|n| n == "Zenith"));
            assert!(doc.set("/Inventory/Slot 1/Stack", 1000.into()).is_err());
            assert!(doc.set("/Character/Difficulty", "Journey".into()).is_err() && doc.choices("/Character/Difficulty").unwrap().len() == 3);
            doc.set("/Inventory/Slot 1/Stack", 999.into()).unwrap();
            doc.set(item, "Terra Blade".into()).unwrap();
            doc.set("/Character/Angler quests completed", 30.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
            assert_eq!(doc.view.get("Defender's Forge").is_some(), version == 194);
            // The file has to end where the layout says it does.
            assert!(parse(&d[..d.len() - 1]).is_err() && parse(&[&d[..], &[0]].concat()).is_err());
            crate::edit_fuzz::edits_hold("1.3", &d, 30);
            // 1.3.0 fills the file up with zeros.
            let file = super::super::crypto::terraria_encrypt(&d);
            assert_eq!(file.len() == 2000, version == 155);
            assert_eq!(super::super::crypto::terraria_decrypt(&file).unwrap(), d);
        }
    }

    #[test]
    fn every_modifier_has_its_own_name() {
        for id in 0..=u8::MAX {
            assert_eq!(prefix_id(&prefix_name(id)), Some(id), "{id}");
        }
        assert_eq!(prefix_id("Quick (accessory)"), Some(76));
    }

    #[test]
    fn version_319_laid_out_like_1_4_4_still_reads() {
        // Some files that say 1.4.5 (version 319) have no extra bytes: the 1.4.4 layout must still open.
        let mut d = synthetic(279, &[(0, 4, 1)], &[]);
        d.insert(45, 0); // the team byte that files from version 283 on have after the hair dye
        d[0..4].copy_from_slice(&319i32.to_le_bytes());
        let doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Character/File version").unwrap(), 319);
        assert!(doc.view.pointer("/Character/Tax money collected (copper)").is_some());
        assert_eq!(doc.to_bytes().unwrap(), d);
    }

    #[test]
    fn version_324_has_a_reserved_byte_before_the_used_items() {
        // What a new character carries: Copper Shortsword, Copper Pickaxe and Copper Axe.
        let mut d = synthetic(279, &[(0, 3507, 1), (1, 3509, 1), (2, 3506, 1)], &[]);
        d.insert(45, 0); // team
        d.insert(70, 0); // reserved, after the Artisan Loaf flag
        // The favorite byte of each of the 30 armor, vanity and dye slots.
        for slot in (0..30).rev() {
            d.insert(111 + slot * 5 + 5, 0);
        }
        d[0..4].copy_from_slice(&326i32.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Inventory/Slot 1/Item").unwrap(), "Copper Shortsword");
        doc.set("/Permanent upgrades/Vital Crystal used", Value::Bool(true)).unwrap();
        doc.set("/Character/Tax money collected (copper)", Value::from(5)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[71], 1);
        assert_eq!(out[78..82], 5i32.to_le_bytes());
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 2);
    }

    #[test]
    fn version_319_with_nothing_to_tell_layouts_apart_is_not_opened() {
        let mut d = synthetic(279, &[], &[]);
        d.insert(45, 0);
        d[0..4].copy_from_slice(&319i32.to_le_bytes());
        assert!(parse(&d).is_err());
    }

    #[test]
    #[ignore]
    fn real_player() {
        let dir = std::env::var("TERRARIA_PLAYERS").expect("TERRARIA_PLAYERS");
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().extension().is_none_or(|x| x != "plr") {
                continue;
            }
            let raw = std::fs::read(e.path()).unwrap();
            let plain = crate::fmt::crypto::terraria_decrypt(&raw).expect("decrypts");
            println!("{} version {}", e.path().display(), i32::from_le_bytes(plain[0..4].try_into().unwrap()));
            let mut doc = parse(&plain).unwrap();
            println!("{}", serde_json::to_string(&doc.view["Character"]).unwrap());
            println!("{}", serde_json::to_string(&doc.view["Inventory"]["Slot 1"]).unwrap());
            assert_eq!(doc.to_bytes().unwrap(), plain);
            doc.set("/Character/Name", Value::from("Edited Name")).unwrap();
            doc.set("/Character/Max life", Value::from(500)).unwrap();
            doc.set("/Inventory/Slot 50/Item", Value::from("Terra Blade")).unwrap();
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert_eq!(again.view, doc.view);
            assert!(again.view.pointer("/Inventory/Slot 50/Stack").unwrap().as_i64().unwrap() >= 1);
            assert_eq!(crate::fmt::crypto::terraria_decrypt(&crate::fmt::crypto::terraria_encrypt(&out)).unwrap(), out);
        }
    }
}
