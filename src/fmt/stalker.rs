//! S.T.A.L.K.E.R.: Shadow of Chernobyl, Lost Alpha, Clear Sky and Call of Pripyat saves (`.sav`, `.scop`).
//!
//! The file is `FF FF FF FF`, a container version (3 = SoC and Lost Alpha, 5 = CS, 6 = CoP), the unpacked size,
//! then one LZO1X stream. Unpacked, it is a run of chunks (`u32 type, u32 size, data`): chunk 0 holds
//! the ALife version, chunk 5 the game time and chunk 2 the server objects, each a spawn packet and an
//! update packet. The actor is the object named `actor`; its spawn STATE holds the money after the
//! creature block, and the data the running game keeps with the actor repeats it after the
//! character's name (both are written). The layout follows the GPL-3.0 S.T.A.L.K.E.R. Save Editor by Dmitriy-DE
//! (`XRayContainer`, `XRayTrilogyReader`), ported here.

use super::bytes::{ReadBytes, put16, u16_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "S.T.A.L.K.E.R. save";

const MAX_UNPACKED: usize = 256 << 20;

/// Objects of the later release of Lost Alpha: laid out like those of Call of Pripyat.
const LOST_ALPHA_2: u16 = 121;

/// (container version, ALife version, actor spawn versions, game name) of the original games.
const FORMATS: &[(u32, u32, &[u16], &str)] = &[
    (3, 3, &[118], "Shadow of Chernobyl"),
    (3, 3, &[119, LOST_ALPHA_2], "Lost Alpha"),
    (5, 5, &[122, 123, 124], "Clear Sky"),
    (6, 6, &[128], "Call of Pripyat"),
];

struct Rd<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> ReadBytes<'a> for Rd<'a> {
    fn place(&mut self) -> (&'a [u8], &mut usize) {
        (self.d, &mut self.p)
    }
}

impl<'a> Rd<'a> {
    fn sz(&mut self) -> Option<&'a [u8]> {
        let n = self.d.get(self.p..)?.iter().position(|c| *c == 0)?;
        let s = self.take(n)?;
        self.p += 1;
        Some(s)
    }
    fn u16_vec(&mut self) -> Option<()> {
        let n = self.u32()? as usize;
        self.skip(n.checked_mul(2)?)
    }
}

fn header(d: &[u8]) -> Option<(u32, usize)> {
    let w = |i: usize| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]);
    if d.len() < 16 || w(0) != u32::MAX || !FORMATS.iter().any(|f| f.0 == w(4)) {
        return None;
    }
    let size = w(8) as usize;
    (size >= 16 && size <= MAX_UNPACKED).then_some((w(4), size))
}

pub fn looks(d: &[u8]) -> bool {
    header(d).is_some()
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (_, size) = header(d)?;
    let body = &d[12..];
    super::lzo1x::decompress(body, size)
}

fn chunks(raw: &[u8]) -> Option<Vec<(u32, usize, usize)>> {
    let mut out = vec![];
    let mut r = Rd { d: raw, p: 0 };
    while r.p < raw.len() {
        let t = r.u32()?;
        let n = r.u32()? as usize;
        let at = r.p;
        r.skip(n)?;
        out.push((t, at, n));
    }
    (!out.is_empty()).then_some(out)
}

fn only(ch: &[(u32, usize, usize)], t: u32) -> Option<(usize, usize)> {
    let mut it = ch.iter().filter(|c| c.0 == t);
    let first = it.next()?;
    it.next().is_none().then_some((first.1, first.2))
}

struct Object {
    name: String,
    id: u16,
    parent: u16,
    version: u16,
    state: usize,
    state_len: usize,
    /// Where the record (SPAWN length, SPAWN, UPDATE length, UPDATE) starts and ends.
    rec: usize,
    rec_end: usize,
    /// Where the object id, the parent id and the spawn id sit.
    id_at: usize,
    spawn_id_at: usize,
    /// The packet's second string (the object's own name), with its zero byte.
    name2: std::ops::Range<usize>,
    /// The data the running game keeps with the object (where it is carried, its condition).
    client: std::ops::Range<usize>,
    /// The UPDATE packet's bytes.
    update: std::ops::Range<usize>,
}

fn spawn(p: &[u8], base: usize) -> Option<Object> {
    let mut r = Rd { d: p, p: 0 };
    if r.u16()? != 1 {
        return None;
    }
    let name = String::from_utf8_lossy(r.sz()?).into_owned();
    let n2 = r.p;
    r.sz()?;
    let name2 = base + n2..base + r.p;
    r.skip(2 + 24 + 2)?;
    let id_at = base + r.p;
    let id = r.u16()?;
    let parent = r.u16()?;
    // The spawn id: which entry of the level's spawn list made this object (0xFFFF for none).
    let spawn_id_at = base + r.p;
    r.skip(2)?;
    let flags = r.u16()?;
    if flags & (1 << 5) == 0 {
        return None;
    }
    let version = r.u16()?;
    if version < 112 {
        return None;
    }
    if version > LOST_ALPHA_2 {
        r.skip(2)?;
    }
    r.skip(2)?;
    let client = if version > 93 { r.u16()? as usize } else { r.u8()? as usize };
    let client_at = base + r.p;
    r.skip(client)?;
    r.skip(2)?;
    let state_size = r.u16()? as usize;
    let state_len = state_size.checked_sub(2)?;
    if p.len() - r.p != state_len {
        return None;
    }
    Some(Object { name, id, parent, version, state: base + r.p, state_len, rec: base - 2, rec_end: 0, id_at, spawn_id_at, name2, client: client_at..client_at + client, update: 0..0 })
}

fn objects(raw: &[u8], at: usize, n: usize) -> Option<Vec<Object>> {
    let mut r = Rd { d: &raw[..at + n], p: at };
    let count = r.u32()? as usize;
    if count == 0 || count > 1_000_000 {
        return None;
    }
    let mut out = Vec::with_capacity(count.min(65_536));
    let mut seen = std::collections::HashSet::new();
    for _ in 0..count {
        let sn = r.u16()? as usize;
        let base = r.p;
        let mut o = spawn(r.take(sn)?, base)?;
        let un = r.u16()? as usize;
        let ub = r.p;
        let up = r.take(un)?;
        o.update = ub..r.p;
        o.rec_end = r.p;
        if up.len() < 2 || up[0] != 0 || up[1] != 0 || !seen.insert(o.id) {
            return None;
        }
        out.push(o);
    }
    (r.p == at + n).then_some(out)
}

struct Actor {
    health: Option<f32>,
    money_at: usize,
    rank: Option<(usize, i32)>,
    reputation: Option<(usize, i32)>,
    name: Option<String>,
    /// The money in the client data, when it stands there behind the name.
    money_copy: Option<usize>,
}

fn visual(r: &mut Rd, v: u16) -> Option<()> {
    // The versions here are all above 111: graph id, distance, direct control, node id, ALife flags,
    // ini string, story id, spawn story id, visual name and flags.
    if v < 83 {
        return None;
    }
    r.skip(2 + 4 + 4 + 4 + 4)?;
    r.sz()?;
    r.skip(4 + 4)?;
    r.sz()?;
    r.skip(1)
}

fn actor(raw: &[u8], o: &Object) -> Option<Actor> {
    let mut r = Rd { d: raw.get(o.state..o.state + o.state_len)?, p: 0 };
    let v = o.version;
    visual(&mut r, v)?;
    r.skip(3)?;
    let h = r.f32()?;
    let health = (0.0..=1.0).contains(&h).then_some(h);
    r.u16_vec()?;
    r.u16_vec()?;
    r.skip(2)?;
    r.skip(8)?;
    let money_at = o.state + r.p;
    r.skip(4)?;
    r.sz()?;
    r.skip(4)?;
    r.sz()?;
    r.skip(4)?; // community
    let rank = Some((o.state + r.p, r.u32()? as i32));
    let reputation = Some((o.state + r.p, r.u32()? as i32));
    let name = r.sz().filter(|s| !s.is_empty());
    let money_copy = name.and_then(|n| client_money(raw, o, n, money_at));
    let name = name.map(super::bethesda::legacy_text);
    Some(Actor { health, money_at, rank, reputation, name, money_copy })
}

/// Where the client data keeps the money: the character's name, its zero byte, then the same
/// number as in the state. `None` unless that stands there exactly once.
fn client_money(raw: &[u8], o: &Object, name: &[u8], money_at: usize) -> Option<usize> {
    let key: Vec<u8> = name.iter().copied().chain([0]).chain(raw.get(money_at..money_at + 4)?.iter().copied()).collect();
    let mut found = memchr::memmem::find_iter(raw.get(o.client.clone())?, &key);
    let at = found.next()?;
    found.next().is_none().then_some(o.client.start + at + name.len() + 1)
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Ok(packed) = lzokay_native::compress(inner) else { return vec![] };
    // Read the packed stream back before handing it over: a stream that does not unpack to the
    // edited bytes is never written.
    if super::lzo1x::decompress(&packed, inner.len()).as_deref() != Some(inner) {
        return vec![];
    }
    let mut out = Vec::with_capacity(12 + packed.len());
    out.extend_from_slice(&outer[..8]);
    out.extend_from_slice(&(inner.len() as u32).to_le_bytes());
    out.extend_from_slice(&packed);
    out
}

fn is_ammo(o: &Object) -> bool {
    o.name.to_ascii_lowercase().starts_with("ammo_")
}

/// Where an ammo box keeps its round count: after the visual part of its state, four bytes, and
/// (from version 124 on, and in the later Lost Alpha) a list of strings. The UPDATE packet repeats the count in its last two bytes.
fn ammo_count_at(raw: &[u8], o: &Object) -> Option<usize> {
    let mut r = Rd { d: raw.get(o.state..o.state + o.state_len)?, p: 0 };
    visual(&mut r, o.version)?;
    r.skip(4)?;
    if o.version > 123 || o.version == LOST_ALPHA_2 {
        for _ in 0..r.u32()?.min(10_000) {
            r.sz()?;
        }
    }
    (r.p + 2 <= o.state_len).then_some(o.state + r.p)
}

/// The objects of a save and where the object list starts and how long it is.
fn layout(raw: &[u8]) -> Option<(Vec<Object>, usize, usize)> {
    let ch = chunks(raw)?;
    let (oat, on) = only(&ch, 2)?;
    Some((objects(raw, oat, on)?, oat, on))
}

/// Things that are used up and that every trader sells: any number can be carried.
const SUPPLIES: &[&str] = &[
    "antirad", "bandage", "bread", "conserva", "drug_antidot", "drug_booster", "drug_coagulant", "drug_psy_blockade", "drug_radioprotector", "energy_drink", "grenade_f1", "grenade_rgd5", "kolbasa", "medkit",
    "medkit_army", "medkit_scientic", "vodka",
];
/// The most of one supply or ammo box this editor carries out.
const MOST: usize = 200;

fn is_supply(name: &str) -> bool {
    SUPPLIES.binary_search(&name).is_ok()
}

/// Where a thing is carried (1 a slot, 2 the belt, 3 the backpack) and where the save keeps it:
/// the second byte of the client data. Call of Pripyat packs slot numbers above the low four bits.
fn place(raw: &[u8], o: &Object) -> Option<(u8, usize)> {
    let at = o.client.start + 1;
    let b = *raw.get(at).filter(|_| o.client.len() >= 3)?;
    let kind = if packed_place(o) { b & 0xF } else { b };
    (1..=3).contains(&kind).then_some((kind, at))
}

/// Call of Pripyat and the later Lost Alpha keep the place in two bytes, the older games in one.
fn packed_place(o: &Object) -> bool {
    o.version >= 128 || o.version == LOST_ALPHA_2
}

fn in_a_slot(raw: &[u8], o: &Object) -> bool {
    place(raw, o).is_some_and(|p| p.0 == 1)
}

/// A copy of `o` as a new object carried by `actor`, in the backpack: a new id, no spawn id, and
/// the object's own name left empty (the game names it again). An object with a story id isn't
/// copied.
fn clone_record(raw: &[u8], o: &Object, new_id: u16, actor: u16) -> Option<Vec<u8>> {
    let base = o.rec;
    let mut rec = raw.get(o.rec..o.rec_end)?.to_vec();
    let rel = |a: usize| a - base;
    let mut r = Rd { d: raw.get(o.state..o.state + o.state_len)?, p: 0 };
    r.skip(2 + 4 + 4 + 4 + 4)?;
    r.sz()?;
    let (story, spawn_story) = (r.u32()?, r.u32()?);
    if ![0, u32::MAX].contains(&story) || ![0, u32::MAX].contains(&spawn_story) {
        return None;
    }
    put16(&mut rec, rel(o.id_at), new_id);
    put16(&mut rec, rel(o.id_at) + 2, actor);
    put16(&mut rec, rel(o.spawn_id_at), u16::MAX);
    if let Some((_, at)) = place(raw, o) {
        let b = &mut rec[rel(at)];
        *b = if packed_place(o) { *b & 0xF0 | 3 } else { 3 };
    }
    let d2 = 1isize - (o.name2.end - o.name2.start) as isize;
    if d2 != 0 {
        rec.splice(rel(o.name2.start)..rel(o.name2.end), [0u8]);
        let spawn_len = u16_at(&rec, 0)? as isize + d2;
        put16(&mut rec, 0, u16::try_from(spawn_len).ok()?);
    }
    Some(rec)
}

/// The object a new `name` is copied from: one the actor carries, else any other in the world.
fn template<'a>(raw: &[u8], objs: &'a [Object], name: &str, actor: u16) -> Option<&'a Object> {
    let fits = |o: &&Object| o.name == name && clone_record(raw, o, 0, actor).is_some();
    objs.iter().filter(|o| o.parent == actor).find(fits).or_else(|| objs.iter().find(fits))
}

/// Makes the actor carry `want` objects named `name`: copies are added at the end of the object
/// list, and the newest ones outside the actor's slots are taken out.
fn set_count(raw: &mut Vec<u8>, name: &str, want: usize) -> Result<(), String> {
    let bad = || "this save's objects could not be read again".to_string();
    if !(is_supply(name) || name.starts_with("ammo_")) {
        return Err(bad());
    }
    let (objs, oat, on) = layout(raw).ok_or_else(bad)?;
    let actor = objs.iter().find(|o| o.name.eq_ignore_ascii_case("actor")).ok_or_else(bad)?.id;
    let have = objs.iter().filter(|o| o.parent == actor && o.name == name).count();
    let (mut count, mut size) = (u32::from_le_bytes(raw[oat..oat + 4].try_into().unwrap()), u32::from_le_bytes(raw[oat - 4..oat].try_into().unwrap()));
    if want > have {
        let t = template(raw, &objs, name, actor).ok_or_else(bad)?;
        let used: std::collections::HashSet<u16> = objs.iter().map(|o| o.id).collect();
        // Numbers past the highest one in use first, then gaps.
        let top = used.iter().copied().max().unwrap_or(0);
        let free = (top..u16::MAX).chain(1..top).filter(|n| !used.contains(n));
        let mut new = vec![];
        let ids: Vec<u16> = free.take(want - have).collect();
        if ids.len() < want - have {
            return Err(problem!(NoRoom, "the save has no free object number left").into());
        }
        for id in ids {
            let rec = clone_record(raw, t, id, actor).ok_or_else(bad)?;
            count += 1;
            size += rec.len() as u32;
            new.extend(rec);
        }
        raw.splice(oat + on..oat + on, new);
    } else {
        let mut out: Vec<&Object> = objs.iter().filter(|o| o.parent == actor && o.name == name && !in_a_slot(raw, o) && !objs.iter().any(|x| x.parent == o.id)).collect();
        out.sort_by_key(|o| std::cmp::Reverse(o.rec));
        if out.len() < have - want {
            return Err(problem!(CantRemove, "some of these are in use and can't be taken out").into());
        }
        for o in &out[..have - want] {
            count = count.checked_sub(1).ok_or_else(bad)?;
            size = size.checked_sub((o.rec_end - o.rec) as u32).ok_or_else(bad)?;
            raw.drain(o.rec..o.rec_end);
        }
    }
    raw[oat..oat + 4].copy_from_slice(&count.to_le_bytes());
    raw[oat - 4..oat].copy_from_slice(&size.to_le_bytes());
    Ok(())
}

/// The new counts: the tag is the object's name.
fn post(raw: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    for (name, n) in chosen {
        set_count(raw, name, n.parse().map_err(|_| problem!(Lost))?)?;
    }
    Ok(())
}

/// Weapons, suits and helmets, which wear.
fn wears(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["wpn_", "weapon_", "outfit_", "scientific_", "helm_", "armor_"].iter().any(|p| n.starts_with(p)) && !n.starts_with("wpn_addon_") || ["_outfit", "_helmet", "_helm", "_armor"].iter().any(|p| n.ends_with(p)) && !n.starts_with("flesh_up_")
}

/// The condition of an object after the visual part of its state (a 0 to 1 float), and its
/// copies: a byte in the UPDATE packet and a float in the client data right after the place, which
/// is the exact one (the others are rounded to 255ths).
struct Condition {
    at: usize,
    update: Option<usize>,
    client: Option<usize>,
}

/// `None` when the object keeps no condition, or its client data doesn't agree with it.
fn condition(raw: &[u8], o: &Object) -> Option<Condition> {
    let mut r = Rd { d: raw.get(o.state..o.state + o.state_len)?, p: 0 };
    visual(&mut r, o.version)?;
    let at = o.state + r.p;
    let c = r.f32().filter(|c| (0.0..=1.0).contains(c))?;
    let close = |x: f32| (x - c).abs() <= 1.0 / 255.0 + 1e-6;
    // The later Lost Alpha has the byte sooner and leaves the client data without a condition.
    let lost_alpha = o.version == LOST_ALPHA_2;
    let update: Vec<usize> = (if lost_alpha { &[2][..] } else { &[3, 4] }).iter().filter(|i| **i < o.update.len()).map(|i| o.update.start + i).filter(|p| close(f32::from(raw[*p]) / 255.0)).collect();
    let client = if o.client.len() >= 3 && !lost_alpha {
        let p = place(raw, o)?.1 + if packed_place(o) { 2 } else { 1 };
        let b = raw.get(p..p + 4).filter(|_| p + 4 <= o.client.end)?;
        Some(p).filter(|_| close(f32::from_le_bytes([b[0], b[1], b[2], b[3]])))?.into()
    } else {
        None
    };
    Some(Condition { at, update: update.first().copied().filter(|_| update.len() == 1), client })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "not a S.T.A.L.K.E.R. save this editor knows".to_string();
    let (cv, _) = header(d).ok_or_else(bad)?;
    let raw = unpack(d).ok_or(problem!(Unpack, "the save's packed data could not be unpacked"))?;
    let ch = chunks(&raw).ok_or_else(bad)?;
    let (aat, an) = only(&ch, 0).ok_or_else(bad)?;
    if an != 4 {
        return Err(bad());
    }
    let alife = u32::from_le_bytes(raw[aat..aat + 4].try_into().map_err(|_| bad())?);
    let (_, tn) = only(&ch, 5).ok_or_else(bad)?;
    if tn < 16 {
        return Err(bad());
    }
    let (oat, on) = only(&ch, 2).ok_or_else(bad)?;
    let objs = objects(&raw, oat, on).ok_or_else(bad)?;
    let mut actors = objs.iter().filter(|o| o.name.eq_ignore_ascii_case("actor"));
    let a = actors.next().ok_or_else(bad)?;
    if actors.next().is_some() {
        return Err(bad());
    }
    let game = FORMATS.iter().find(|f| f.0 == cv && f.1 == alife && f.2.contains(&a.version)).ok_or_else(bad)?.3;
    let st = actor(&raw, a).ok_or_else(bad)?;

    let mut b = Builder::new(&raw);
    b.info(&["Actor", "Game"], game);
    if let Some(n) = &st.name {
        b.info(&["Actor", "Name"], n.clone());
    }
    b.ranged(&["Actor", "Money"], st.money_at, Kind::U32, 0, i32::MAX as i64);
    if let Some(at) = st.money_copy {
        b.mirror(&["Actor", "Money"], at);
    }
    if let Some(h) = st.health {
        b.info(&["Actor", "Health (%)"], (h as f64 * 100.0).round());
    }
    // Rank and reputation are plain points the game compares with its own thresholds, so any value in
    // a wide range is read back correctly (the rank titles follow the points).
    if let Some((at, _)) = st.rank {
        b.ranged(&["Actor", "Rank"], at, Kind::I32, 0, 100_000);
    }
    if let Some((at, _)) = st.reputation {
        b.ranged(&["Actor", "Reputation"], at, Kind::I32, -100_000, 100_000);
    }
    let carried: Vec<&Object> = objs.iter().filter(|o| o.parent == a.id && o.id != a.id).collect();
    let mut items: std::collections::BTreeMap<&str, usize> = Default::default();
    for o in &carried {
        *items.entry(o.name.as_str()).or_default() += 1;
    }
    // Supplies and ammo boxes: more are copied from one in the save, so a supply nobody in the
    // world has can't be added.
    for name in SUPPLIES.iter().copied().chain(items.keys().copied().filter(|n| n.starts_with("ammo_"))) {
        let have = items.get(name).copied().unwrap_or(0);
        let group = if is_supply(name) { "Supplies" } else { "Ammo boxes" };
        if template(&raw, &objs, name, a.id).is_some() {
            let stays = carried.iter().filter(|o| o.name == name && in_a_slot(&raw, o)).count();
            b.count(&[group, name], have as i64, stays as i64, MOST.max(have) as i64, name.to_string());
        } else if have > 0 {
            b.info(&[group, name], have);
        }
    }
    // The rounds in each ammo box; the UPDATE packet repeats them in its last two bytes.
    for o in carried.iter().filter(|o| is_ammo(o)) {
        let Some((at, n)) = ammo_count_at(&raw, o).and_then(|at| Some((at, u16_at(&raw, at)?))) else { continue };
        let label = format!("{} (box {})", o.name, o.id);
        let path = ["Rounds", label.as_str()];
        b.ranged(&path, at, Kind::U16, 1, 9999.max(i64::from(n)));
        if o.update.len() >= 5 && u16_at(&raw, o.update.end - 2) == Some(n) {
            b.mirror(&path, o.update.end - 2);
        }
    }
    for o in carried.iter().filter(|o| wears(&o.name)) {
        let Some(c) = condition(&raw, o) else { continue };
        let label = if items[o.name.as_str()] > 1 { format!("{} ({})", o.name, o.id) } else { o.name.clone() };
        let path = ["Condition (%)", label.as_str()];
        b.ranged(&path, c.client.unwrap_or(c.at), Kind::PercentF32, 0, 100);
        b.mirror(&path, c.at);
        if let Some(at) = c.update {
            b.mirror_as(&path, at, Kind::PercentU8);
        }
    }
    for (name, n) in items.iter().filter(|(n, _)| !is_supply(n) && !n.starts_with("ammo_")) {
        b.info(&["Inventory", name], *n);
    }
    b.inside(d, put);
    Ok(b.finish_with(KIND, Checksum::None, Some(post)).with_note(crate::i18n::tx("Close the game first. New supplies and ammo boxes go into the backpack, and what you wear or have in a slot stays.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(t: u32, data: &[u8]) -> Vec<u8> {
        let mut v = t.to_le_bytes().to_vec();
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    fn object(name: &str, id: u16, parent: u16, version: u16, state: &[u8]) -> Vec<u8> {
        let mut s = 1u16.to_le_bytes().to_vec();
        s.extend(name.as_bytes());
        s.push(0);
        s.extend(b"x\0");
        s.extend([0u8; 2 + 24 + 2]);
        s.extend(id.to_le_bytes());
        s.extend(parent.to_le_bytes());
        s.extend([0xFF, 0xFF]);
        s.extend(0x20u16.to_le_bytes());
        s.extend(version.to_le_bytes());
        s.resize(s.len() + if version > LOST_ALPHA_2 { 4 } else { 2 }, 0); // game type, script version
        s.extend(0u16.to_le_bytes()); // client data
        s.extend([0u8; 2]); // spawn id
        s.extend(((state.len() + 2) as u16).to_le_bytes());
        s.extend(state);
        let mut v = (s.len() as u16).to_le_bytes().to_vec();
        v.extend(s);
        v.extend(2u16.to_le_bytes());
        v.extend([0, 0]);
        v
    }

    /// An object whose UPDATE packet is `update`.
    fn object_with(name: &str, id: u16, parent: u16, version: u16, state: &[u8], update: &[u8]) -> Vec<u8> {
        let mut o = object(name, id, parent, version, state);
        let cut = o.len() - 4;
        o.truncate(cut);
        o.extend((update.len() as u16).to_le_bytes());
        o.extend(update);
        o
    }

    /// An ammo box's state in a Call of Pripyat save holding `count` rounds.
    fn ammo_state(count: u16) -> Vec<u8> {
        let mut s = vec![0u8; 2 + 4 + 4 + 4 + 4];
        s.push(0); // ini string
        s.extend([0u8; 8]); // story ids
        s.push(0); // visual name
        s.push(0); // flags
        s.extend([0u8; 4]);
        s.extend(0u32.to_le_bytes()); // no strings (version above 123)
        s.extend(count.to_le_bytes());
        s.extend([0u8; 3]);
        s
    }

    fn made_with_ammo(count: u16) -> Vec<u8> {
        let mut objs = 3u32.to_le_bytes().to_vec();
        objs.extend(object("actor", 0, 0xFFFF, 128, &actor_state(100)));
        objs.extend(object("wpn_pm", 1, 0, 128, &[]));
        objs.extend(object_with("ammo_9x18_fmj", 2, 0, 128, &ammo_state(count), &[0, 0, 5, count as u8, (count >> 8) as u8]));
        let mut raw = chunk(0, &6u32.to_le_bytes());
        raw.extend(chunk(5, &[0u8; 16]));
        raw.extend(chunk(2, &objs));
        let mut d = vec![0xFF; 4];
        d.extend(6u32.to_le_bytes());
        d.extend((raw.len() as u32).to_le_bytes());
        d.extend(lzokay_native::compress(&raw).unwrap());
        d
    }

    #[test]
    fn ammo_rounds_boxes_added_and_removed() {
        let d = made_with_ammo(30);
        let mut doc = parse(&d).unwrap();
        let rounds = "/Rounds/ammo_9x18_fmj (box 2)";
        assert_eq!(doc.view.pointer(rounds).unwrap(), 30);
        assert_eq!(doc.to_bytes().unwrap(), d);
        // Rounds change in the object and in its UPDATE packet.
        doc.set(rounds, 150.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let raw = unpack(&out).unwrap();
        assert_eq!(&raw[raw.len() - 2..], &150u16.to_le_bytes());
        assert_eq!(parse(&out).unwrap().view.pointer(rounds).unwrap(), 150);
        // Boxes are added as copies with the next free numbers, then taken out again.
        let mut doc = parse(&d).unwrap();
        doc.set("/Ammo boxes/ammo_9x18_fmj", 3.into()).unwrap();
        let mut back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view.pointer("/Ammo boxes/ammo_9x18_fmj").unwrap(), 3);
        assert_eq!(back.view.pointer("/Rounds/ammo_9x18_fmj (box 4)").unwrap(), 30);
        back.set("/Ammo boxes/ammo_9x18_fmj", 1.into()).unwrap();
        assert_eq!(unpack(&back.to_bytes().unwrap()).unwrap(), unpack(&d).unwrap());
        assert!(back.set("/Ammo boxes/ammo_9x18_fmj", 201.into()).is_err());
    }

    /// SAVE_EDITOR_STALKER = saves, separated by `|`.
    #[test]
    #[ignore]
    fn real_saves() {
        for f in std::env::var("SAVE_EDITOR_STALKER").unwrap().split('|') {
            let d = std::fs::read(f).unwrap();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            println!("{f}\n{}", serde_json::to_string(&doc.view).unwrap());
            let raw = unpack(&d).unwrap();
            let (objs, ..) = layout(&raw).unwrap();
            let actor = objs.iter().find(|o| o.name == "actor").unwrap().id;
            for o in objs.iter().filter(|o| o.parent == actor && wears(&o.name)) {
                let Some(c) = condition(&raw, o) else {
                    println!("  {} not read: {:02x?}", o.name, &raw[o.client.clone()]);
                    continue;
                };
                println!("  {} state {} update {:?} client {:?}", o.name, c.at, c.update, c.client);
                if c.client.is_none() {
                    println!("    {:02x?}", &raw[o.client.clone()]);
                }
            }
            for o in objs.iter().filter(|o| o.parent == actor && is_ammo(o)).take(5) {
                println!("  {} {:?} {:02x?}", o.name, ammo_count_at(&raw, o).and_then(|a| u16_at(&raw, a)), &raw[o.client.clone()]);
            }
            let keys: Vec<String> = doc.editable.keys().cloned().collect();
            for k in &keys {
                let v = match k.split('/').nth(1).unwrap() {
                    "Supplies" => 60.into(),
                    "Ammo boxes" => 1.into(),
                    "Condition (%)" => 87.5.into(),
                    _ => continue,
                };
                doc.set(k, v).unwrap();
            }
            let back = parse(&doc.to_bytes().unwrap()).unwrap();
            for g in ["Supplies", "Ammo boxes", "Condition (%)", "Inventory", "Actor"] {
                assert_eq!(back.view.get(g), doc.view.get(g), "{g}");
            }
        }
    }

    fn actor_state(money: u32) -> Vec<u8> {
        let mut s = vec![0u8; 18];
        s.extend(b"\0");
        s.extend([0u8; 8]);
        s.extend(b"actors\\stalker\0");
        s.push(0);
        s.extend([0u8; 3]);
        s.extend(0.5f32.to_le_bytes());
        s.extend([0u8; 8]); // two empty u16 vectors
        s.extend([0u8; 2 + 8]);
        s.extend(money.to_le_bytes());
        s.extend(b"\0");
        s.extend([0u8; 4]);
        s.extend(b"\0");
        s.extend(3i32.to_le_bytes());
        s.extend(250i32.to_le_bytes());
        s.extend(10i32.to_le_bytes());
        s.extend(b"Player\0");
        s.extend([0u8; 2]);
        s
    }

    /// A save of Lost Alpha with the actor alone.
    fn made_lost_alpha(version: u16) -> Vec<u8> {
        let mut state = ammo_state(30);
        if version != LOST_ALPHA_2 {
            state.drain(state.len() - 9..state.len() - 5);
        }
        let ammo = object_with("ammo_9x18_fmj", 7, 0, version, &state, &[0, 0, 255, 30, 0]);
        let objs = [2u32.to_le_bytes().to_vec(), object("actor", 0, 0xFFFF, version, &actor_state(70)), ammo].concat();
        let raw = [chunk(0, &3u32.to_le_bytes()), chunk(5, &[0u8; 16]), chunk(2, &objs)].concat();
        [&[0xFF; 4][..], &3u32.to_le_bytes(), &(raw.len() as u32).to_le_bytes(), &lzokay_native::compress(&raw).unwrap()].concat()
    }

    #[test]
    fn both_releases_of_lost_alpha_open() {
        for version in [119, 121] {
            let mut doc = parse(&made_lost_alpha(version)).unwrap();
            assert_eq!(doc.view["Actor"]["Game"], "Lost Alpha");
            assert_eq!(doc.view["Rounds"]["ammo_9x18_fmj (box 7)"], 30);
            doc.set("/Actor/Money", 5000.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Actor"]["Money"], 5000);
        }
    }

    fn made(money: u32) -> Vec<u8> {
        let mut objs = 2u32.to_le_bytes().to_vec();
        objs.extend(object("actor", 0, 0xFFFF, 128, &actor_state(money)));
        objs.extend(object("wpn_pm", 1, 0, 128, &[]));
        let mut raw = chunk(0, &6u32.to_le_bytes());
        raw.extend(chunk(5, &[0u8; 16]));
        raw.extend(chunk(2, &objs));
        let mut d = vec![0xFF; 4];
        d.extend(6u32.to_le_bytes());
        d.extend((raw.len() as u32).to_le_bytes());
        d.extend(lzokay_native::compress(&raw).unwrap());
        d
    }

    #[test]
    fn reads_and_edits_the_money() {
        let d = made(12_345);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Actor/Money").unwrap(), 12_345);
        assert_eq!(doc.view.pointer("/Actor/Name").unwrap(), "Player");
        assert_eq!(doc.view.pointer("/Actor/Game").unwrap(), "Call of Pripyat");
        assert_eq!(doc.view.pointer("/Actor/Rank").unwrap(), 250);
        assert_eq!(doc.view.pointer("/Inventory/wpn_pm").unwrap(), 1);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Actor/Rank", serde_json::Value::from(1_500)).unwrap();
        doc.set("/Actor/Reputation", serde_json::Value::from(-40)).unwrap();
        doc.set("/Actor/Money", serde_json::Value::from(500_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(&out[..8], &d[..8]);
        let back = parse(&out).unwrap();
        assert_eq!(back.view.pointer("/Actor/Money").unwrap(), 500_000);
        assert_eq!(back.view.pointer("/Actor/Rank").unwrap(), 1_500);
        assert_eq!(back.view.pointer("/Actor/Reputation").unwrap(), -40);
        let (a, b) = (unpack(&d).unwrap(), unpack(&out).unwrap());
        assert_eq!(a.len(), b.len());
        assert!((1..=12).contains(&a.iter().zip(&b).filter(|(x, y)| x != y).count()));
    }

    #[test]
    fn the_money_behind_the_name_is_written_too() {
        // The actor with client data that names it and holds its money.
        let client = [&[1u8, 2][..], b"Player\0", &900u32.to_le_bytes(), &[3]].concat();
        let mut actor = object("actor", 0, 0xFFFF, 128, &actor_state(900));
        // The client data's length stands after the name strings, ids and versions.
        let at = actor.windows(8).position(|w| w == [0x80, 0, 0, 0, 0, 0, 0, 0]).unwrap() + 6;
        actor[at..at + 2].copy_from_slice(&(client.len() as u16).to_le_bytes());
        actor.splice(at + 2..at + 2, client.iter().copied());
        let spawn_len = u16_at(&actor, 0).unwrap() + client.len() as u16;
        put16(&mut actor, 0, spawn_len);
        let mut objs = 1u32.to_le_bytes().to_vec();
        objs.extend(actor);
        let mut raw = chunk(0, &6u32.to_le_bytes());
        raw.extend(chunk(5, &[0u8; 16]));
        raw.extend(chunk(2, &objs));
        let mut d = vec![0xFF; 4];
        d.extend(6u32.to_le_bytes());
        d.extend((raw.len() as u32).to_le_bytes());
        d.extend(lzokay_native::compress(&raw).unwrap());
        let mut doc = parse(&d).unwrap();
        doc.set("/Actor/Money", serde_json::Value::from(5000)).unwrap();
        let out = unpack(&doc.to_bytes().unwrap()).unwrap();
        let key = [&b"Player\0"[..], &5000u32.to_le_bytes(), &[3]].concat();
        assert!(memchr::memmem::find(&out, &key).is_some());
    }

    #[test]
    fn other_files_are_not_taken() {
        let mut d = made(1);
        d[4] = 4;
        assert!(!looks(&d));
        assert!(parse(&d).is_err());
        let mut d = made(1);
        d[20] ^= 0x55;
        let _ = parse(&d);
        assert!(parse(&[0xFF; 40]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(500), 30);
        crate::edit_fuzz::edits_hold("made_with_ammo", &made_with_ammo(30), 30);
    }
}
