//! Torment: Tides of Numenera `SaveGame.sav` (inside the `.ttn` zip).
//!
//! The entry is one raw LibLZF stream. Unpacked it is a run of blocks, each behind a u32
//! length: the save's own record, the objects that travel with the player (the party, the
//! quests, the money), the companions left behind, and the levels. The first two are JSON.
//! The third is a u32 count and seven slots of 2 MiB, the first ones in use, each `[u32 used][u32 length][id in
//! quotes][u32 length][JSON]` and zeros up to the end of the slot.
//!
//! Numbers are changed in the JSON text; the lengths in front of it follow, and a companion's
//! slot keeps its size. Everything else is written back byte for byte.

use super::bytes::size_at;
use super::wasteland3::{lzf_compress, lzf_inflate};
use crate::tree::{esc, int_in, unique_key, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const KIND: &str = "Torment: Tides of Numenera save";

const SLOT: usize = 2 << 20;
/// Real saves unpack to about 25 MB.
const MAX_SIZE: usize = 128 << 20;
const DEPTH: usize = 512;
/// Values one JSON text may hold (a real party has about 30,000).
const MAX_VALUES: usize = 2_000_000;

// ------------------------------------------------------------------ the packed entry

/// Whether this is the packed `SaveGame.sav`.
pub fn packed(d: &[u8]) -> bool {
    open(d).is_some()
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    // The stream starts with a literal run: the first block's length, then its JSON.
    if !(12..32).contains(d.first()?) || !d.get(5..)?.starts_with(b"{\"$id\":\"") {
        return None;
    }
    lzf_inflate(d, MAX_SIZE).ok().filter(|o| looks(o))
}

/// The packed stream again: the original bytes when nothing changed.
pub fn pack(original: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    if open(original).as_deref() == Some(data) {
        return Ok(original.to_vec());
    }
    let out = lzf_compress(data);
    if lzf_inflate(&out, data.len()).as_deref() != Ok(data) {
        return Err(problem!(Reread, "LZF packing didn't read back the same (not saved)").into());
    }
    Ok(out)
}

// ------------------------------------------------------------------ blocks

/// Start and end of each block's data; `None` when they don't end exactly at the end of `d`.
fn blocks(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    let mut at = 0;
    let mut out = vec![];
    while at < d.len() {
        let end = (at + 4).checked_add(size_at(d, at)?)?;
        if end > d.len() || out.len() == 64 {
            return None;
        }
        out.push((at + 4, end));
        at = end;
    }
    (out.len() >= 3).then_some(out)
}

pub fn looks(d: &[u8]) -> bool {
    let Some(b) = blocks(d) else { return false };
    let head = &d[b[0].0..b[0].1.min(b[0].0 + 256)];
    head.starts_with(b"{") && crate::fmt::find_bytes(head, b"InXile.SaveLoad.Surrogates.SavedG").is_some()
}

// ------------------------------------------------------------------ JSON with positions

enum J {
    Obj(Vec<(String, J)>),
    Arr(Vec<J>),
    Num(usize, usize),
    Str(String),
    Other,
}

impl J {
    fn get(&self, key: &str) -> Option<&J> {
        match self {
            J::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn at(&self, path: &[&str]) -> Option<&J> {
        path.iter().try_fold(self, |j, k| j.get(k))
    }
    fn str(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
    fn items(&self) -> &[J] {
        match self {
            J::Arr(v) => v,
            _ => &[],
        }
    }
}

struct P<'a> {
    d: &'a [u8],
    at: usize,
    end: usize,
    left: usize,
}

impl P<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.at < self.end && self.d[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
        (self.at < self.end).then(|| self.d[self.at])
    }
    fn string(&mut self) -> Option<String> {
        let start = self.at;
        self.at += 1;
        loop {
            match (self.at < self.end).then(|| self.d[self.at])? {
                b'\\' => self.at += 2,
                b'"' => break,
                _ => self.at += 1,
            }
        }
        self.at += 1;
        serde_json::from_slice(&self.d[start..self.at]).ok()
    }
    fn value(&mut self, depth: usize) -> Option<J> {
        if depth > DEPTH {
            return None;
        }
        self.left = self.left.checked_sub(1)?;
        match self.peek()? {
            b'"' => self.string().map(J::Str),
            open @ (b'{' | b'[') => {
                self.at += 1;
                let (mut fields, mut list) = (vec![], vec![]);
                let close = if open == b'{' { b'}' } else { b']' };
                if self.peek()? == close {
                    self.at += 1;
                } else {
                    loop {
                        if open == b'{' {
                            if self.peek()? != b'"' {
                                return None;
                            }
                            let key = self.string()?;
                            if self.peek()? != b':' {
                                return None;
                            }
                            self.at += 1;
                            fields.push((key, self.value(depth + 1)?));
                        } else {
                            list.push(self.value(depth + 1)?);
                        }
                        let b = self.peek()?;
                        self.at += 1;
                        match b {
                            b',' => {}
                            b if b == close => break,
                            _ => return None,
                        }
                    }
                }
                Some(if open == b'{' { J::Obj(fields) } else { J::Arr(list) })
            }
            _ => {
                let start = self.at;
                while self.at < self.end && !b",]} \t\r\n".contains(&self.d[self.at]) {
                    self.at += 1;
                }
                match &self.d[start..self.at] {
                    b"" => None,
                    b"true" | b"false" | b"null" => Some(J::Other),
                    t => (t[0] == b'-' || t[0].is_ascii_digit()).then_some(J::Num(start, self.at)),
                }
            }
        }
    }
}

fn json(d: &[u8], start: usize, end: usize) -> Option<J> {
    let mut p = P { d, at: start, end, left: MAX_VALUES };
    let v = p.value(0)?;
    p.peek().is_none().then_some(v)
}

/// The saved data of an object's component of class `class`.
fn component<'a>(object: &'a J, class: &str) -> Option<&'a J> {
    let all = object.get("components")?;
    all.get("$values").unwrap_or(all).items().iter().find(|c| c.get("$type").and_then(J::str).is_some_and(|t| t.split(',').next() == Some(class)))?.get("data")
}

// ------------------------------------------------------------------ the tree

/// Where a JSON text's length is kept, and how it may grow.
#[derive(Clone, Copy, Debug)]
enum Home {
    /// The block's length is the four bytes at this offset.
    Block(usize),
    /// A companion's slot: its start, the offset of the JSON's length and the JSON's end.
    Slot { start: usize, len_at: usize, end: usize },
}

#[derive(Clone, Debug)]
struct Leaf {
    span: (usize, usize),
    home: usize,
    range: (i128, i128),
    /// A second number that moves by the same amount (the total behind the unspent XP).
    with: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
struct Backing {
    data: Arc<Vec<u8>>,
    homes: Vec<Home>,
    leaves: Vec<Leaf>,
}

fn number(d: &[u8], span: (usize, usize)) -> Option<i64> {
    std::str::from_utf8(d.get(span.0..span.1)?).ok()?.parse().ok()
}

impl Backend for Backing {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let d = &self.data;
        let mut p = Patches::default();
        let mut grown = vec![0isize; self.homes.len()];
        for (leaf, v) in changes {
            let l = &self.leaves[*leaf];
            let new = int_in(v, l.range.0, l.range.1, "This value")? as i64;
            let old = number(d, l.span).ok_or(problem!(Damaged, "a number in the save can't be read"))?;
            let mut put = |span: (usize, usize), n: i64| {
                let text = n.to_string().into_bytes();
                grown[l.home] += text.len() as isize - (span.1 - span.0) as isize;
                p.add(span.0, span.1, text);
            };
            put(l.span, new);
            if let Some(span) = l.with {
                let total = number(d, span).ok_or(problem!(Damaged, "a number in the save can't be read"))?;
                put(span, total.saturating_add(new - old).clamp(0, i64::from(i32::MAX)));
            }
        }
        for (home, by) in self.homes.iter().zip(grown).filter(|(_, by)| *by != 0) {
            let mut size = |at: usize| -> Result<(), String> {
                let n = size_at(d, at).and_then(|n| n.checked_add_signed(by)).and_then(|n| u32::try_from(n).ok()).ok_or(problem!(Damaged, "the save's lengths don't add up"))?;
                p.add(at, at + 4, n.to_le_bytes().to_vec());
                Ok(())
            };
            match *home {
                Home::Block(at) => size(at)?,
                Home::Slot { start, len_at, end } => {
                    size(start)?;
                    size(len_at)?;
                    let slot_end = start + SLOT;
                    if by > 0 {
                        let cut = slot_end - by as usize;
                        if cut < end || d[cut..slot_end].iter().any(|&b| b != 0) {
                            return Err(problem!(NoRoom, "there is no room left in this companion's slot").into());
                        }
                        p.add(cut, slot_end, vec![]);
                    } else {
                        p.add(slot_end, slot_end, vec![0; by.unsigned_abs()]);
                    }
                }
            }
        }
        p.apply(d)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let (lo, hi) = self.leaves[leaf].range;
        int_in(v, lo, hi, "This value").map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Build<'a> {
    d: &'a [u8],
    leaves: Vec<Leaf>,
    editable: HashMap<String, usize>,
}

impl Build<'_> {
    /// Adds the whole number `j` as `ptr/key`; one outside `range` is shown only.
    fn number(&mut self, m: &mut Map<String, Value>, ptr: &str, key: &str, j: Option<&J>, home: usize, range: (i128, i128), with: Option<&J>) {
        let Some(&J::Num(s, e)) = j else { return };
        let Some(n) = number(self.d, (s, e)) else { return };
        let with = match with {
            Some(&J::Num(a, b)) => Some((a, b)),
            _ => None,
        };
        if (range.0..=range.1).contains(&i128::from(n)) {
            self.editable.insert(format!("{ptr}/{}", esc(key)), self.leaves.len());
            self.leaves.push(Leaf { span: (s, e), home, range, with });
        }
        m.insert(key.into(), Value::from(n));
    }

    fn character(&mut self, o: &J, ptr: &str, name: &str, home: usize) -> Option<Map<String, Value>> {
        let stats = component(o, "Game.Character.PCStats")?;
        let xp = component(o, "Game.Character.PC")?.at(&["characterAdvancement", "experience"]);
        let mut m = Map::new();
        m.insert("Name".into(), Value::from(name));
        let total = xp.and_then(|x| x.get("totalXP"));
        if let Some(&J::Num(s, e)) = xp.and_then(|x| x.get("tier")) {
            m.insert("Tier".into(), number(self.d, (s, e)).into());
        }
        self.number(&mut m, ptr, "XP to spend", xp.and_then(|x| x.get("unspentXP")), home, (0, i32::MAX.into()), total);
        for (label, pool) in POOLS {
            let Some(p) = stats.get(pool) else { continue };
            self.number(&mut m, ptr, label, p.get("_current"), home, (-999, 999), None);
            self.number(&mut m, ptr, &format!("{label} (base)"), p.get("_base"), home, (0, 999), None);
        }
        Some(m)
    }
}

/// (label, field) of a character's pools, in the order shown.
const POOLS: [(&str, &str); 4] = [("Health", "healthStatPool"), ("Might", "mightStatPool"), ("Speed", "speedStatPool"), ("Intellect", "intellectStatPool")];

const PLAYER: &str = "Last Castoff";

/// "Companion_Rhin(Clone)_3" → "Rhin".
fn person(object: &str) -> String {
    let s = object.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_').replace("(Clone)", "");
    match s.strip_prefix("Companion_") {
        Some(n) => n.replace('_', " "),
        None if s == "Player" => PLAYER.into(),
        None => s,
    }
}

/// ".../ITM_QKSL_FleetfoodMoss_Greater.asset" → "Fleetfood Moss (greater)".
fn item_name(asset: &str) -> String {
    let file = asset.rsplit('/').next().unwrap_or(asset).trim_end_matches(".asset");
    let file = file.strip_prefix("ITM_").map_or(file, |f| f.split_once('_').map_or(f, |x| x.1));
    let (file, greater) = match file.strip_suffix("_Greater") {
        Some(f) => (f, " (greater)"),
        None => (file, ""),
    };
    let mut out = String::new();
    let mut before = ' ';
    for c in file.replace('_', " ").chars() {
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out + greater
}

/// The counted stacks below `j`: (asset, count).
fn stacks<'a>(j: &'a J, out: &mut Vec<(&'a str, &'a J)>) {
    match j {
        J::Obj(m) => {
            if let (Some(count), Some(asset)) = (j.at(&["itemStack", "count"]), j.get("itemTemplate").and_then(J::str)) {
                out.push((asset, count));
            }
            m.iter().filter(|(k, _)| k != "questItemInventory").for_each(|(_, v)| stacks(v, out));
        }
        J::Arr(v) => v.iter().for_each(|x| stacks(x, out)),
        _ => {}
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    const NOT: &str = "not a Torment: Tides of Numenera save";
    let blocks = blocks(d).filter(|_| looks(d)).ok_or(NOT)?;
    let (start, end) = blocks[1];
    let party = json(d, start, end).ok_or(NOT)?;
    let objects = party.get("$values").unwrap_or(&party).items();
    let mut b = Build { d, leaves: vec![], editable: HashMap::new() };
    let mut homes = vec![Home::Block(start - 4)];
    let mut view = Map::new();

    if let Some(money) = objects.iter().find_map(|o| component(o, "InXile.Inventory.PartyInventory")) {
        b.number(&mut view, "", "Shins", money.at(&["money", "amount"]), 0, (0, i32::MAX.into()), None);
    }
    let (mut people, mut supplies, mut here) = (Map::new(), Map::new(), vec![]);
    for o in objects {
        let name = person(o.get("name").and_then(J::str).unwrap_or(""));
        let key = unique_key(&people, &name);
        let Some(m) = b.character(o, &format!("/Party/{}", esc(&key)), &name, 0) else { continue };
        people.insert(key, Value::Object(m));
        here.push(name.clone());
        let mut found = vec![];
        if let Some(c) = o.get("components") {
            stacks(c, &mut found);
        }
        // Cyphers, oddities and gear are single items: only the ordinary supplies pile up.
        for (asset, count) in found.into_iter().filter(|(a, _)| a.contains("/Mundane Consumables/")) {
            let item = item_name(asset);
            let label = if name == PLAYER { item } else { format!("{item} ({name})") };
            let key = unique_key(&supplies, &label);
            b.number(&mut supplies, "/Supplies", &key, Some(count), 0, (1, i32::MAX.into()), None);
        }
    }
    if people.is_empty() {
        return Err(NOT.into());
    }
    view.insert("Party".into(), Value::Object(people));

    let mut away = Map::new();
    let (first, last) = blocks[2];
    let count = size_at(d, first).unwrap_or(0);
    // The block has room for every companion in the game; the count is of those met.
    if count.checked_mul(SLOT).is_some_and(|n| n <= (last - first).saturating_sub(4)) {
        for i in 0..count {
            let start = first + 4 + i * SLOT;
            let Some((len_at, js, je)) = slot(d, start) else { continue };
            let Some(o) = json(d, js, je) else { continue };
            // A companion back in the party still has an old copy here, which the game replaces.
            let name = person(o.get("name").and_then(J::str).unwrap_or(""));
            if here.contains(&name) {
                continue;
            }
            homes.push(Home::Slot { start, len_at, end: je });
            let key = unique_key(&away, &name);
            if let Some(m) = b.character(&o, &format!("/Away/{}", esc(&key)), &name, homes.len() - 1) {
                away.insert(key, Value::Object(m));
            }
        }
    }
    if !away.is_empty() {
        view.insert("Away".into(), Value::Object(away));
    }
    if !supplies.is_empty() {
        view.insert("Supplies".into(), Value::Object(supplies));
    }
    let backing = Backing { data: Arc::new(d.to_vec()), homes, leaves: b.leaves };
    Ok(TreeDoc::new(Value::Object(view), b.editable, KIND, Box::new(backing)))
}

/// A companion's slot: the offset of the JSON's length, and the JSON's start and end.
fn slot(d: &[u8], start: usize) -> Option<(usize, usize, usize)> {
    let used = size_at(d, start)?;
    let id = size_at(d, start + 4)?;
    let len_at = (start + 8).checked_add(id)?;
    let end = (len_at + 4).checked_add(size_at(d, len_at)?)?;
    (used <= SLOT && end == start + used).then_some((len_at, len_at + 4, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person_json(name: &str, extra: &str) -> String {
        let pool = |n: i32| format!("{{\"_current\":{n},\"_bonus\":0,\"_base\":{n}}}");
        format!(
            "{{\"name\":\"{name}\",\"components\":[{{\"$type\":\"Game.Character.PC, A\",\"data\":{{\"characterAdvancement\":{{\"experience\":{{\"totalXP\":105,\"tier\":1,\"unspentXP\":5}}}}}}}},\
             {{\"$type\":\"Game.Character.PCStats, A\",\"data\":{{\"mightStatPool\":{},\"speedStatPool\":{},\"intellectStatPool\":{},\"healthStatPool\":{}}}}}{extra}]}}",
            pool(9), pool(8), pool(7), pool(30)
        )
    }

    fn made_up() -> Vec<u8> {
        let mut d = vec![];
        let mut block = |b: &[u8]| {
            d.extend((b.len() as u32).to_le_bytes());
            d.extend(b);
        };
        block(b"{\"$id\":\"1\",\"$type\":\"InXile.SaveLoad.Surrogates.SavedGame, A\"}");
        let bag = ",{\"$type\":\"InXile.Inventory.PCInventory, A\",\"data\":{\"contents\":{\"0\":{\"itemStack\":{\"count\":9,\"maxStack\":2147483647},\"itemTemplate\":\"Items/Consumables/Mundane Consumables/ITM_QKSL_FleetfoodMoss_Greater.asset\"},\
                   \"1\":{\"itemStack\":{\"count\":1,\"maxStack\":1},\"itemTemplate\":\"Items/Consumables/Cyphers/ITM_CYPH_Stim.asset\"}}}}";
        let money = "{\"name\":\"InGameGlobal(Clone)\",\"components\":[{\"$type\":\"InXile.Inventory.PartyInventory, A\",\"data\":{\"money\":{\"amount\":99}}}]}";
        block(format!("{{\"$values\":[{money},{},{}]}}", person_json("Player(Clone)_0", bag), person_json("Companion_Tybir(Clone)_1", "")).as_bytes());
        let mut away = 2u32.to_le_bytes().to_vec();
        for name in ["Companion_Rhin(Clone)_3", "Companion_Tybir(Clone)_4"] {
            let j = person_json(name, "");
            let mut s = vec![];
            s.extend(((12 + 4 + j.len()) as u32).to_le_bytes());
            s.extend(4u32.to_le_bytes());
            s.extend(b"\"id\"");
            s.extend((j.len() as u32).to_le_bytes());
            s.extend(j.as_bytes());
            s.resize(SLOT, 0);
            away.extend(s);
        }
        away.resize(4 + 3 * SLOT, 0);
        block(&away);
        block(b"levels");
        d
    }

    #[test]
    fn numbers_grow_and_the_lengths_in_front_follow() {
        let d = made_up();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Shins"], 99);
        assert_eq!(doc.view["Supplies"].as_object().unwrap().len(), 1);
        assert_eq!(doc.view["Supplies"]["Fleetfood Moss (greater)"], 9);
        assert_eq!(doc.view["Away"].as_object().unwrap().keys().collect::<Vec<_>>(), ["Rhin"], "one copy of each companion");
        doc.view["Shins"] = 5000.into();
        doc.view["Supplies"]["Fleetfood Moss (greater)"] = 100.into();
        doc.view["Away"]["Rhin"]["XP to spend"] = 995.into();
        doc.view["Away"]["Rhin"]["Health (base)"] = 5.into();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        let b = (blocks(&d).unwrap(), blocks(&out).unwrap());
        assert_eq!(b.0[2].1 - b.0[2].0, b.1[2].1 - b.1[2].0, "a slot keeps its size");
        assert_eq!(&out[b.1[3].0..], b"levels");
        assert!(String::from_utf8_lossy(&out).contains("\"totalXP\":1095"), "the total moves with the unspent XP");
        assert!(doc.set("/Shins", (-1).into()).is_err());
    }

    #[test]
    fn packs_and_opens_from_the_zip() {
        use std::io::Write;
        let d = made_up();
        let small = lzf_compress(&d);
        assert_eq!(open(&small).as_deref(), Some(&d[..]));
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let opt = zip::write::SimpleFileOptions::default();
        for (n, b) in [("Header.sav", b"{\"title\":\"a\"}".as_slice()), ("SaveGame.sav", &small), ("Screenshot.png", b"\x89PNG")] {
            z.start_file(n, opt).unwrap();
            z.write_all(b).unwrap();
        }
        let file = z.finish().unwrap().into_inner();
        let mut got = crate::formats::decode(&file);
        let crate::formats::Content::Tree(t) = &mut got.content else { panic!("not opened as a save") };
        assert_eq!(t.kind_name, KIND);
        t.view["Shins"] = 7.into();
        let out = crate::formats::encode(&got.layers, &got.content).unwrap();
        let crate::formats::Content::Tree(t) = crate::formats::decode(&out).content else { panic!() };
        assert_eq!(t.view["Shins"], 7);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = made_up();
        for cut in [0, 3, 40, 200, 900, d.len() / 2, d.len() - 1] {
            assert!(parse(&d[..cut]).is_err());
        }
        let deep = "[".repeat(100_000);
        assert!(json(deep.as_bytes(), 0, deep.len()).is_none());
        assert!(json(b"\"\\", 0, 2).is_none());
    }

    /// Research: every `.ttn` listed in `TORMENT_SAVES` reads back with the edits.
    #[test]
    #[ignore]
    fn real_saves_round_trip() {
        for f in std::env::var("TORMENT_SAVES").unwrap_or_default().split('|').filter(|f| !f.is_empty()) {
            let raw = std::fs::read(f).unwrap();
            let mut got = crate::formats::decode(&raw);
            let crate::formats::Content::Tree(t) = &mut got.content else { panic!("{f}") };
            assert_eq!(t.kind_name, KIND);
            println!("{f}\n{}", serde_json::to_string(&t.view).unwrap());
            t.view["Shins"] = 123_456.into();
            if let Some(m) = t.view.get_mut("Away").and_then(|a| a.as_object_mut()).and_then(|a| a.values_mut().next()) {
                m["XP to spend"] = 4321.into();
            }
            let want = t.view.clone();
            let out = crate::formats::encode(&got.layers, &got.content).unwrap();
            let crate::formats::Content::Tree(t) = crate::formats::decode(&out).content else { panic!("{f}") };
            assert_eq!(t.view, want);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made_up", &made_up(), 30);
    }
}
