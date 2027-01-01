//! Grand Theft Auto V story mode saves on PC (`SGTA5<nnnn>`).
//!
//! ```text
//! 0x000  u32 1 (big-endian), title (128 UTF-16 letters), u32 one-at-a-time hash of the title
//! 0x108  AES-256-ECB from here (whole 16-byte blocks):
//!        PSIN data, PMAP blocks, PSCH structures, PSIG, CHKS (20 bytes: tag, size,
//!        length of everything up to its end, one-at-a-time hash of that with both words 0),
//!        then zeros up to the block size
//! ```
//!
//! The data is a tree of big-endian structures described by the save's own schema, so values
//! are found by the hash of their field name in every version of the game. Statistics are
//! sorted tables of (name hash, value). Field meanings, the weapon slots, the 100% checklist
//! rules and the collectible flags are ported from GtaVEditor (Apache-2.0).

use super::fields::{Builder, Checksum, Kind};
use super::gta5_names::{Weapon, CHECKLIST, WEAPONS};
use super::rdr::{be32, ecb_2, frame, name_hash, ph, Frame, CHKS_SEED};
use crate::apollo::hash::jenkins_oaat;
use crate::tree::TreeDoc;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const KIND: &str = "Grand Theft Auto V save";

const HEAD: usize = 0x108;
const TITLE_SEED: u32 = 0x009D_BEE6;
const WHO: [&str; 3] = ["Michael", "Franklin", "Trevor"];
/// A business nobody owns.
const NOBODY: u64 = 145;

/// What the script's saved data is called since the August 2024 update and in the Enhanced version.
const GLOBALS_SINCE_2024: u32 = 0xB08F_5BE3;

/// An encrypted story save: version 1 and a title that matches its hash.
pub fn looks_packed(d: &[u8]) -> bool {
    d.len() > HEAD + 64 && (d.len() - HEAD) % 16 == 0 && be32(d, 0) == Some(1) && be32(d, 0x104) == Some(jenkins_oaat(&d[4..0x104], TITLE_SEED))
}

/// A decrypted story save.
pub fn looks(d: &[u8]) -> bool {
    d.len() > HEAD + 64 && be32(d, 0) == Some(1) && &d[HEAD..HEAD + 4] == b"PSIN"
}

/// Where the CHKS record starts.
fn chks_at(p: &[u8]) -> Option<usize> {
    let mut at = HEAD;
    for tag in [b"PSIN", b"PMAP", b"PSCH", b"PSIG"] {
        if p.get(at..at + 4)? != tag {
            return None;
        }
        let size = be32(p, at + 4)? as usize;
        if size < 8 || size > p.len() - at {
            return None;
        }
        at += size;
    }
    (p.get(at..at + 8)? == b"CHKS\0\0\0\x14" && at + 20 <= p.len()).then_some(at)
}

fn chks(p: &[u8], at: usize) -> u32 {
    let mut s = p[HEAD..at + 20].to_vec();
    let n = s.len();
    s[n - 12..n - 4].fill(0);
    jenkins_oaat(&s, CHKS_SEED)
}

/// Decrypts a save whose checksum holds (None otherwise).
pub fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !looks_packed(d) {
        return None;
    }
    let mut p = d.to_vec();
    ecb_2(&mut p[HEAD..], false);
    let at = chks_at(&p)?;
    (be32(&p, at + 8)? as usize == at + 20 - HEAD && be32(&p, at + 12)? == chks(&p, at)).then_some(p)
}

/// Writes the checksum again and encrypts.
pub fn pack(plain: &[u8]) -> Result<Vec<u8>, String> {
    let at = chks_at(plain).filter(|_| (plain.len() - HEAD) % 16 == 0).ok_or(problem!(Missing, "the Grand Theft Auto V save's checksum record is missing"))?;
    let mut p = plain.to_vec();
    let sum = chks(&p, at);
    p[at + 12..at + 16].copy_from_slice(&sum.to_be_bytes());
    ecb_2(&mut p[HEAD..], true);
    Ok(p)
}

/// A structure in the data: its layout and where it starts.
type Node = (u32, usize);

struct Save<'a> {
    p: &'a [u8],
    f: Frame,
    /// Where each statistic keeps its value, by name hash: whole numbers, decimals, 64-bit.
    ints: HashMap<u32, usize>,
    floats: HashMap<u32, usize>,
    longs: HashMap<u32, usize>,
    root: Node,
    /// The script's own saved data.
    script: Node,
}

impl<'a> Save<'a> {
    fn open(p: &'a [u8]) -> Option<Self> {
        let end = chks_at(p)?;
        let f = frame(p, HEAD, end)?;
        let map = HEAD + be32(p, HEAD + 4)? as usize;
        let &(st, at, _) = f.blocks.get((be32(p, map + 8)? as usize).checked_sub(1)?)?;
        let mut s = Self { p, f, ints: HashMap::new(), floats: HashMap::new(), longs: HashMap::new(), root: (st, at), script: (0, 0) };
        let globals = s.sub(s.root, 0x4B04_1FD7)?;
        let reg = s.sub(globals, ph("standard_global_reg")).or_else(|| s.sub(globals, GLOBALS_SINCE_2024))?;
        s.script = s.sub(reg, 0x412D_DFE6)?;
        let stats = s.sub(s.root, ph("Stats"))?;
        s.ints = s.stats(stats, 0x085E_E24C, 8)?;
        s.floats = s.stats(stats, 0x0D49_085D, 8)?;
        s.longs = s.stats(stats, 0x9723_2209, 12)?;
        Some(s)
    }

    fn pointer(&self, at: usize) -> Option<(Node, usize)> {
        let w = be32(self.p, at)?;
        let &(st, start, len) = self.f.blocks.get(((w & 0xFFF) as usize).checked_sub(1)?)?;
        let off = (w >> 12) as usize;
        (off <= len).then(|| ((st, start + off), len - off))
    }

    /// (hash, type, subtype, absolute offset, reference) of every field, in file order.
    fn fields(&self, n: Node) -> Vec<(u32, u8, u8, usize, u32)> {
        let Some((size, ms)) = self.f.structs.get(&n.0) else { return vec![] };
        if n.1 + size > self.p.len() {
            return vec![];
        }
        let mut v: Vec<_> = ms
            .iter()
            .filter(|m| m.hash != 0x100)
            .map(|m| (m.hash, m.kind, m.sub & 0x3F, m.off as usize | (usize::from(m.sub >> 6) << 16), m.reference))
            .filter(|m| m.3 + 4 <= *size)
            .map(|m| (m.0, m.1, m.2, n.1 + m.3, m.4))
            .collect();
        v.sort_by_key(|m| m.3);
        v
    }

    fn node(&self, m: &(u32, u8, u8, usize, u32)) -> Option<Node> {
        match (m.1, m.2) {
            (12, 0) => Some((m.4, m.3)),
            (12, _) => self.pointer(m.3).map(|(n, _)| n),
            _ => None,
        }
    }

    fn sub(&self, n: Node, name: u32) -> Option<Node> {
        self.fields(n).iter().find(|m| m.0 == name).and_then(|m| self.node(m))
    }

    /// The structures directly inside `n`.
    fn subs(&self, n: Node) -> Vec<Node> {
        self.fields(n).iter().filter_map(|m| self.node(m)).collect()
    }

    /// Where the number `name` of type `kind` (5 whole, 6 whole without sign, 7 decimal) is.
    fn value(&self, n: Node, name: u32, kind: u8) -> Option<usize> {
        self.fields(n).iter().find(|m| m.0 == name && m.1 == kind).map(|m| m.3)
    }

    /// Every number of one type directly inside `n`.
    fn values(&self, n: Node, kind: u8) -> Vec<usize> {
        self.fields(n).iter().filter(|m| m.1 == kind).map(|m| m.3).collect()
    }

    fn stats(&self, stats: Node, table: u32, width: usize) -> Option<HashMap<u32, usize>> {
        let at = self.fields(stats).iter().find(|m| m.0 == table && m.1 == 13)?.3;
        let count = usize::from(u16::from_be_bytes(self.p.get(at + 8..at + 10)?.try_into().ok()?));
        let ((_, start), left) = self.pointer(at)?;
        if count * width > left {
            return None;
        }
        (0..count).map(|i| start + i * width).map(|e| Some((be32(self.p, e)?, e + 4))).collect()
    }

    fn int(&self, at: usize) -> i32 {
        be32(self.p, at).unwrap_or(0) as i32
    }

    fn ped(&self) -> Option<Node> {
        self.sub(self.script, 0x6228_52C8)
    }

    /// One value per character.
    fn trio(&self, ped: Node, name: u32, kind: u8) -> Option<[usize; 3]> {
        self.values(self.sub(ped, name)?, kind).try_into().ok()
    }
}

// ------------------------------------------------------------------ weapons

/// The weapon slots of each character: `[character][table]` holds (offset of the first slot's
/// numbers, slots); numbers per slot are 5 now and 3 in older saves.
struct Slots {
    ints: Vec<usize>,
    stride: usize,
}

impl Slots {
    fn count(&self) -> usize {
        self.ints.len() / self.stride
    }

    fn get(&self, slot: usize) -> &[usize] {
        &self.ints[slot * self.stride..(slot + 1) * self.stride]
    }

    /// The slot holding `w`, or the empty slot it would go in (`None` when this table is laid
    /// out differently and lacks it).
    fn find(&self, s: &Save, table: usize, w: &Weapon) -> Option<(&[usize], bool)> {
        let hash = name_hash(w.id);
        let held = |i: usize| s.int(self.get(i)[0]) as u32;
        if let Some(i) = (0..self.count()).find(|&i| held(i) == hash) {
            return Some((self.get(i), true));
        }
        let standard = WEAPONS.iter().filter(|w| w.table == table && w.slot < self.count()).all(|w| matches!(held(w.slot), 0) || held(w.slot) == name_hash(w.id));
        (standard && w.slot < self.count() && held(w.slot) == 0).then(|| (self.get(w.slot), false))
    }
}

/// The weapon tables: outer characters, inner base game and added weapons.
fn weapon_slots(s: &Save) -> Option<Vec<Vec<Slots>>> {
    let all = s.subs(s.sub(s.ped()?, ph("WEAPONS"))?);
    if all.len() != 3 {
        return None;
    }
    all.into_iter()
        .map(|c| {
            s.subs(c)
                .into_iter()
                .map(|t| {
                    let fields = s.fields(t);
                    let stride = fields.iter().position(|m| m.0 == 0x7866_D171)?;
                    let ok = fields.first()?.0 == 0x6DBF_BC23 && matches!(stride, 3 | 5) && fields.len() % stride == 0 && fields.iter().all(|m| m.1 == 5);
                    ok.then(|| Slots { ints: fields.iter().map(|m| m.3).collect(), stride })
                })
                .collect()
        })
        .collect()
}

const TINTS: [&str; 8] = ["Normal", "Green", "Gold", "Pink", "Army", "LSPD", "Orange", "Platinum"];
/// Older saves keep the tint as one bit from here up, above the attachments.
const OLD_TINT: u32 = 20;

fn weapons(b: &mut Builder, s: &Save) {
    let Some(slots) = weapon_slots(s) else { return };
    // Weapons with nothing to set (knives and the like) go last.
    let (guns, blades): (Vec<&Weapon>, Vec<&Weapon>) = WEAPONS.iter().partition(|w| w.ammo > 0);
    for w in guns.into_iter().chain(blades) {
        for (c, who) in WHO.iter().enumerate() {
            let Some((slot, owned)) = slots[c].get(w.table).and_then(|t| t.find(s, w.table, w)) else { continue };
            if !owned {
                let tag = format!("w:{}:{}:{}:{}", slot[0], slot.len(), name_hash(w.id), w.ammo);
                b.option(&["Add weapons", w.name, who], vec!["Don't add".into(), "Add".into()], tag);
                continue;
            }
            let row = ["Weapons", who, w.name];
            let cell = |k: &'static str| [row[0], row[1], row[2], k];
            b.info(&cell("Group"), w.group);
            if w.ammo > 0 {
                b.ranged(&cell("Ammo"), slot[1], Kind::I32, 0, w.ammo.max(s.int(slot[1]).into()));
            }
            let mods = slot[2];
            // A weapon still in its shop state has no attachment bits: that is the first choice.
            let one_of = |first: u32, names: &[&str]| -> Vec<(String, u64)> {
                let none = (s.int(mods) as u32 >> first) & ((1 << names.len()) - 1) == 0;
                names.iter().enumerate().map(|(i, n)| (n.to_string(), if i == 0 && none { 0 } else { 1 << i })).collect()
            };
            if let Some((first, n)) = w.clip {
                let third = if w.id == "WEAPON_CARBINERIFLE" { "Box magazine" } else { "Drum magazine" };
                let names = one_of(first, &["Standard", "Extended", third][..n as usize]);
                b.pick_bits(&cell("Clip"), mods, Kind::U32, first, n, &names);
            }
            match w.scope {
                Some((first, 1)) => {
                    b.tick(&cell("Scope"), mods, Kind::U32, first);
                }
                Some((first, n)) => {
                    let names = one_of(first, &["Standard", "Advanced"]);
                    b.pick_bits(&cell("Scope"), mods, Kind::U32, first, n, &names);
                }
                None => {}
            }
            for (k, bit) in [("Flashlight", w.flashlight), ("Suppressor", w.suppressor), ("Grip", w.grip)] {
                if let Some(bit) = bit {
                    b.tick(&cell(k), mods, Kind::U32, bit);
                }
            }
            if w.tint {
                let names = |f: fn(u64) -> u64| -> Vec<(String, u64)> { TINTS.iter().zip(0..).map(|(n, i)| (n.to_string(), f(i))).collect() };
                if slot.len() == 5 {
                    b.pick(&cell("Tint"), slot[3], Kind::U32, &names(|i| i));
                } else {
                    b.pick_bits(&cell("Tint"), mods, Kind::U32, OLD_TINT, 8, &names(|i| 1 << i));
                }
            }
        }
    }
}

/// Puts a weapon in its empty slot: full ammo, nothing fitted, normal tint.
fn add_weapon(p: &mut [u8], tag: &str) -> Option<()> {
    let n: Vec<u64> = tag.split(':').skip(1).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let &[at, stride, hash, ammo] = &n[..] else { return None };
    let at = usize::try_from(at).ok()?;
    let s = Save::open(p)?;
    let slot = weapon_slots(&s)?.iter().flatten().flat_map(|t| (0..t.count()).map(|i| t.get(i).to_vec()).collect::<Vec<_>>()).find(|t| t[0] == at && t.len() as u64 == stride)?;
    if s.int(at) != 0 {
        return None;
    }
    let new: &[u32] = if stride == 5 { &[hash as u32, ammo as u32, 0, 0, u32::MAX] } else { &[hash as u32, ammo as u32, 1 << OLD_TINT] };
    for (at, v) in slot.iter().zip(new) {
        p[*at..at + 4].copy_from_slice(&v.to_be_bytes());
    }
    Some(())
}

// ------------------------------------------------------------------ checklist and collectibles

struct Goal {
    label: String,
    weight: f32,
    done: usize,
    group: i32,
}

fn checklist(s: &Save) -> Option<Vec<Goal>> {
    /// `left` keeps a damaged schema that refers to itself from being searched without end.
    fn table(s: &Save, n: Node, depth: usize, left: &mut usize) -> Option<Node> {
        *left = left.checked_sub(1)?;
        if let Some(t) = s.sub(n, 0x1A34_1F71) {
            return Some(t);
        }
        if depth == 0 {
            return None;
        }
        s.subs(n).into_iter().find_map(|c| table(s, c, depth - 1, left))
    }
    let t = table(s, s.script, 3, &mut 5000)?;
    let mut out = vec![];
    for e in s.subs(t) {
        let at = |name, kind| s.value(e, name, kind);
        let label = at(0x2D4B_9B3A, 11)?;
        let text = s.p.get(label..label + 16)?;
        let text = String::from_utf8_lossy(&text[..text.iter().position(|b| *b == 0).unwrap_or(16)]).into_owned();
        let goal = Goal { label: text, weight: f32::from_bits(be32(s.p, at(0x8EF7_2701, 7)?)?), done: at(0x1178_2F19, 5)?, group: s.int(at(0xEB56_86E6, 5)?) };
        if !goal.label.is_empty() {
            out.push(goal);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Random events that count towards 100%.
const EVENTS: usize = 14;

/// The completion figures the pause menu shows, worked out from the checklist.
fn figures(s: &Save, goals: &[Goal]) -> [(&'static str, f32); 9] {
    let of = |g: &[i32]| goals.iter().filter(|x| g.contains(&x.group)).collect::<Vec<_>>();
    let done = |g: &[i32]| of(g).iter().filter(|x| s.int(x.done) != 0).count();
    let share = |g: &[i32]| of(g).iter().filter(|x| s.int(x.done) != 0).map(|x| x.weight).sum::<f32>();
    let events = done(&[9]).min(EVENTS);
    let percent = |n: usize, all: usize| if all == 0 { 0.0 } else { (100 * n / all) as f32 };
    let total = share(&[1]) + share(&[3]) + share(&[7]) + 5.0 * events as f32 / EVENTS as f32 + share(&[11, 13]);
    [
        // The weights add up to a hair under 100, which the game writes as 100.
        ("TOTAL_PROGRESS_MADE", if total > 99.999 { 100.0 } else { total }),
        ("NUM_MISSIONS_COMPLETED", done(&[1]) as f32),
        ("NUM_MINIGAMES_COMPLETED", done(&[3]) as f32),
        ("NUM_RNDPEOPLE_COMPLETED", done(&[7]) as f32),
        ("NUM_RNDEVENTS_COMPLETED", events as f32),
        ("NUM_MISC_COMPLETED", done(&[11, 13]) as f32),
        ("PERCENT_STORY_MISSIONS", percent(done(&[1]), of(&[1]).len())),
        ("PERCENT_ODDJOBS", percent(done(&[3]), of(&[3]).len())),
        ("PERCENT_AMBIENT_MISSIONS", percent(done(&[7]) + events, of(&[7]).len() + EVENTS)),
    ]
}

/// One kind of collectible: where each one's bit is, the statistic that counts them and the
/// checklist entry they complete.
struct Finds {
    name: &'static str,
    /// (offset, 64-bit, bit)
    bits: Vec<(usize, bool, u32)>,
    count: &'static str,
    goal: Option<(&'static str, usize)>,
}

/// Bridge flags that stand for knife flights, and ones the game never uses.
const KNIFE: [u32; 15] = [33, 34, 35, 36, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60];
const NO_BRIDGE: [u32; 5] = [2, 8, 37, 65, 66];

fn finds(s: &Save) -> Vec<Finds> {
    let mut out = vec![];
    // Flags 705 and up are packed into the 64-bit statistics SP_PSTAT_BOOL0 and on.
    let packed = [
        ("Letter scraps", 705, 50, "NUM_HIDDEN_PACKAGES_0", Some(("SC_CO_DLS1", 50))),
        ("Spaceship parts", 755, 50, "NUM_HIDDEN_PACKAGES_1", Some(("SC_CO_UFOP1", 50))),
        ("Epsilon tracts", 805, 10, "NUM_HIDDEN_PACKAGES_2", None),
        ("Nuclear waste", 815, 30, "NUM_HIDDEN_PACKAGES_3", Some(("SC_MSC_SON", 30))),
        ("Submarine pieces", 845, 30, "NUM_HIDDEN_PACKAGES_4", Some(("SC_MSC_DIV", 30))),
    ];
    for (name, first, n, count, goal) in packed {
        let bits: Option<Vec<_>> = (first..first + n)
            .map(|i: u32| {
                let i = i - 705;
                s.longs.get(&name_hash(&format!("SP_PSTAT_BOOL{}", i / 64))).map(|at| (*at, true, i % 64))
            })
            .collect();
        if let Some(bits) = bits {
            out.push(Finds { name, bits, count, goal });
        }
    }
    let int = |n: Option<Node>, name: u32| s.value(n?, name, 5);
    let here = Some(s.script);
    let inside = |name: &str| s.sub(s.script, ph(name));
    let mut flags = |name, words: Vec<Option<usize>>, bits: Vec<u32>, count, goal| {
        if let Some(words) = words.into_iter().collect::<Option<Vec<usize>>>() {
            out.push(Finds { name, bits: bits.into_iter().map(|b| (words[b as usize / 32], false, b % 32)).collect(), count, goal });
        }
    };
    let bridges = vec![int(here, 0xF144_B45F), int(here, ph("BRIDGES_FLOWN_UNDER_FLAGS_2")), int(here, ph("BRIDGES_FLOWN_UNDER_FLAGS_3"))];
    flags("Under the bridge", bridges.clone(), (0..70).filter(|b| !KNIFE.contains(b) && !NO_BRIDGE.contains(b)).collect(), "SP_UNDER_THE_BRIDGE_COUNT", Some(("SC_MSC_BRG", 25)));
    flags("Knife flights", bridges, KNIFE.to_vec(), "SP_KNIFE_FLIGHTS_COUNT", Some(("SC_MSC_KFT", 8)));
    let monkeys = inside("PHOTOGRAPHY_MONKEY_FLAGS");
    flags("Monkey mosaics", vec![int(monkeys, ph("PHOTOGRAPHY_MONKEY_FLAGS_1")), int(monkeys, ph("PHOTOGRAPHY_MONKEY_FLAGS_2"))], (0..50).collect(), "NUM_HIDDEN_PACKAGES_6", None);
    if let Some(p) = inside("PEYOTE_PICKUP_OF_TYPE_FOUND").map(|n| s.values(n, 5)).filter(|p| p.len() >= 3) {
        flags("Peyote plants", p.into_iter().map(Some).collect(), (0..15).chain(32..38).chain(64..70).collect(), "NUM_HIDDEN_PACKAGES_5", None);
    }
    flags("Parachute jumps", vec![int(inside("BASEJUMP_SAVED_STRUCT"), 0x6EC0_87BF)], (0..13).collect(), "", Some(("SC_MG_BJUM", 13)));
    out
}

impl Finds {
    fn found(&self, p: &[u8]) -> usize {
        self.bits.iter().filter(|(at, long, bit)| word(p, *at, *long) >> bit & 1 == 1).count()
    }
}

fn word(p: &[u8], at: usize, long: bool) -> u64 {
    let n = if long { 8 } else { 4 };
    p[at..at + n].iter().fold(0, |v, b| v << 8 | u64::from(*b))
}

const STUNTS: i64 = 50;

fn stunt_jumps(s: &Save) -> Option<usize> {
    s.value(s.sub(s.script, ph("STUNT_JUMPS_SAVED_STRUCT"))?, ph("STUNT_JUMPS_iStuntJumpsCompleted"), 5)
}

// ------------------------------------------------------------------ businesses

const BUSINESSES: [(&str, &str); 15] = [
    ("PROPERTY_TOWING_IMPOUND", "Towing Impound"),
    ("PROPERTY_TAXI_LOT", "Downtown Cab Co"),
    ("PROPERTY_ARMS_TRAFFICKING", "McKenzie Field Hangar"),
    ("PROPERTY_SONAR_COLLECTIONS", "Sonar Collections Dock"),
    ("PROPERTY_CAR_MOD_SHOP", "Los Santos Customs"),
    ("PROPERTY_CINEMA_VINEWOOD", "Cinema, Vinewood"),
    ("PROPERTY_CINEMA_DOWNTOWN", "Cinema, Downtown"),
    ("PROPERTY_CINEMA_MORNINGWOOD", "Cinema, Morningwood"),
    ("PROPERTY_GOLF_CLUB", "Los Santos Golf Club"),
    ("PROPERTY_CAR_SCRAP_YARD", "Car Scrapyard"),
    ("PROPERTY_WEED_SHOP", "Smoke on the Water"),
    ("PROPERTY_BAR_TEQUILALA", "Tequi-la-la"),
    ("PROPERTY_BAR_PITCHERS", "Pitchers"),
    ("PROPERTY_BAR_HEN_HOUSE", "The Hen House"),
    ("PROPERTY_BAR_HOOKIES", "Hookies"),
];

/// (name, owner, state, time of the next income) of each business, and where the present time is.
#[allow(clippy::type_complexity)]
fn businesses(s: &Save) -> Option<(Vec<(&'static str, [usize; 3])>, usize)> {
    let data = s.sub(s.script, 0x3830_1D26)?;
    let list = s.sub(data, 0xD6B3_AB33)?;
    let now = s.value(data, 0x9EEC_B4A5, 5)?;
    let rows = BUSINESSES
        .iter()
        .filter_map(|(id, name)| {
            let e = s.sub(list, ph(id))?;
            Some((*name, [s.value(e, 0xBE27_B286, 5)?, s.value(e, 0xAD21_F043, 5)?, s.value(e, 0x9EEC_B4A5, 5)?]))
        })
        .collect();
    Some((rows, now))
}

// ------------------------------------------------------------------ saving

/// Keeps the game's own totals in step with what was edited: collectible counts, the checklist
/// entries they complete, the completion figures, and a sold or bought business's state.
fn in_step(p: &mut Vec<u8>, touched: &[usize]) {
    let touched: HashSet<usize> = touched.iter().copied().collect();
    let mut puts: Vec<(usize, u32)> = vec![];
    let mut tally = false;
    {
        let Some(s) = Save::open(p) else { return };
        let goals = checklist(&s).unwrap_or_default();
        tally |= goals.iter().any(|g| touched.contains(&g.done));
        let mut goal = |label: &str, met: bool| {
            if let Some(g) = goals.iter().find(|g| g.label == label).filter(|g| (s.int(g.done) != 0) != met && !touched.contains(&g.done)) {
                puts.push((g.done, met.into()));
                tally = true;
            }
        };
        let mut counts = vec![];
        for f in finds(&s).iter().filter(|f| f.bits.iter().any(|b| touched.contains(&b.0))) {
            let n = f.found(&s.p[..]);
            if let Some(at) = s.ints.get(&name_hash(f.count)) {
                counts.push((*at, n as u32));
            }
            if let Some((label, needed)) = f.goal {
                goal(label, n >= needed);
            }
        }
        if let Some(at) = stunt_jumps(&s).filter(|at| touched.contains(at)) {
            goal("SC_MSC_STJ", s.int(at) >= 25);
        }
        puts.extend(counts);
        if let Some((rows, now)) = businesses(&s) {
            for (_, [owner, state, time]) in rows.into_iter().filter(|r| touched.contains(&r.1[0])) {
                let owned = s.int(owner) as u32 as u64 != NOBODY;
                puts.push((state, if !owned { 0 } else if s.int(state) != 0 { s.int(state) as u32 } else { 5 }));
                puts.push((time, if owned { s.int(now) as u32 } else { 0 }));
            }
        }
    }
    let write = |p: &mut Vec<u8>, puts: Vec<(usize, u32)>| {
        for (at, v) in puts {
            p[at..at + 4].copy_from_slice(&v.to_be_bytes());
        }
    };
    write(p, puts);
    if tally {
        let Some(s) = Save::open(p) else { return };
        let goals = checklist(&s).unwrap_or_default();
        let puts = figures(&s, &goals)
            .into_iter()
            .filter_map(|(name, v)| {
                let h = name_hash(name);
                s.floats.get(&h).map(|at| (*at, v.to_bits())).or_else(|| s.ints.get(&h).map(|at| (*at, v as u32)))
            })
            .collect();
        write(p, puts);
    }
}

const ALL_FOUND: &str = "Mark all found";
const NONE_FOUND: &str = "Mark none found";

fn post(p: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, name) in chosen {
        if tag.starts_with("w:") {
            if name == "Add" {
                add_weapon(p, tag).ok_or("this weapon could not be added")?;
            }
        } else if let Some(kind) = tag.strip_prefix("c:") {
            let on = match name.as_str() {
                ALL_FOUND => true,
                NONE_FOUND => false,
                _ => continue,
            };
            let bits = Save::open(p).and_then(|s| finds(&s).into_iter().find(|f| f.name == kind)).ok_or("this collectible could not be changed")?.bits;
            for &(at, long, bit) in &bits {
                let v = word(p, at, long);
                let v = if on { v | 1 << bit } else { v & !(1 << bit) };
                let n = if long { 8 } else { 4 };
                p[at..at + n].copy_from_slice(&v.to_be_bytes()[8 - n..]);
            }
            in_step(p, &bits.iter().map(|b| b.0).collect::<Vec<_>>());
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ the view

const SKILLS: [(&str, &str); 7] = [
    ("Stamina", "STAMINA"),
    ("Shooting", "SHOOTING_ABILITY"),
    ("Strength", "STRENGTH"),
    ("Stealth", "STEALTH_ABILITY"),
    ("Flying", "FLYING_ABILITY"),
    ("Driving", "WHEELIE_ABILITY"),
    ("Lung capacity", "LUNG_CAPACITY"),
];

/// Statistics each character keeps, as the pause menu groups them.
const STATISTICS: &[(&str, &str)] = &[
    ("Total cash earned", "TOTAL_CASH_EARNED"),
    ("Total cash spent", "MONEY_TOTAL_SPENT"),
    ("Earned from missions", "MONEY_MADE_FROM_MISSIONS"),
    ("Cash picked up", "MONEY_PICKED_UP_ON_STREET"),
    ("Spent on weapons", "MONEY_SPENT_IN_BUYING_GUNS"),
    ("Spent on clothes", "MONEY_SPENT_IN_CLOTHES"),
    ("Spent on car mods", "MONEY_SPENT_CAR_MODS"),
    ("Spent on property", "MONEY_SPENT_PROPERTY"),
    ("Kills", "KILLS"),
    ("Headshot kills", "HEADSHOTS"),
    ("Stealth kills", "KILLS_STEALTH"),
    ("Armed enemies killed", "KILLS_ARMED"),
    ("Police killed", "KILLS_COP"),
    ("Shots fired", "SHOTS"),
    ("Shots that hit", "HITS"),
    ("Deaths", "DEATHS"),
    ("Times arrested", "BUSTED"),
    ("Wanted stars gained", "STARS_ATTAINED"),
    ("Wanted stars lost", "STARS_EVADED"),
    ("Cars stolen", "NUMBER_STOLEN_CARS"),
    ("Motorcycles stolen", "NUMBER_STOLEN_BIKES"),
    ("Boats stolen", "NUMBER_STOLEN_BOATS"),
    ("Helicopters stolen", "NUMBER_STOLEN_HELIS"),
    ("Planes stolen", "NUMBER_STOLEN_PLANES"),
    ("Cars blown up", "CARS_EXPLODED"),
    ("Near misses", "NUMBER_NEAR_MISS"),
    ("Missions passed", "MISSIONS_PASSED"),
    ("Missions failed", "MISSIONS_FAILED"),
    ("Photos taken", "NO_PHOTOS_TAKEN"),
    ("Cheats used", "TIMES_CHEATED"),
];

pub fn parse(p: &[u8]) -> Option<TreeDoc> {
    if !looks(p) {
        return None;
    }
    let s = Save::open(p)?;
    let mut b = Builder::new(p);
    b.big_endian = true;
    let stat = |c: usize, name: &str| s.ints.get(&name_hash(&format!("SP{c}_{name}"))).copied();
    for (c, who) in WHO.iter().enumerate() {
        b.ranged(&["Characters", who, "Cash ($)"], stat(c, "TOTAL_CASH")?, Kind::I32, 0, i32::MAX.into());
    }
    if let Some(ped) = s.ped() {
        for (label, name, value, kind, top) in [
            ("Health (%)", 0xCC13_AAD0, 7, Kind::F32Int, 100),
            ("Body armor (%)", 0x9CDB_82CB, 5, Kind::I32, 100),
            ("Special ability (%)", ph("SPEC_AB_UNLOCK"), 5, Kind::I32, 100),
            ("Wanted level", ph("LAST_KNOWN_WANTED"), 5, Kind::I32, 5),
        ] {
            for (c, (who, at)) in WHO.iter().zip(s.trio(ped, name, value).into_iter().flatten()).enumerate() {
                b.ranged(&["Characters", who, label], at, kind, 0, top);
                // The statistics keep the special ability again.
                if label == "Special ability (%)" {
                    if let Some(copy) = stat(c, "SPECIAL_ABILITY_UNLOCKED") {
                        b.mirror(&["Characters", who, label], copy);
                    }
                }
            }
        }
        if let Some(at) = s.value(ped, ph("PP_CURRENT_PED"), 5) {
            b.info(&["Save", "Playing as"], *WHO.get(s.int(at) as usize).unwrap_or(&"?"));
        }
    }
    let title: Vec<u16> = p[4..0x104].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    b.info(&["Save", "Title"], String::from_utf16_lossy(&title));
    for (label, name) in SKILLS {
        for (c, who) in WHO.iter().enumerate() {
            if let Some(at) = stat(c, name) {
                b.ranged(&["Skills", label, who], at, Kind::I32, 0, 100);
            }
        }
    }
    weapons(&mut b, &s);
    if let Some((rows, _)) = businesses(&s) {
        let owners: Vec<(String, u64)> = [("Nobody", NOBODY), (WHO[0], 0), (WHO[1], 1), (WHO[2], 2)].map(|(n, v)| (n.to_string(), v)).to_vec();
        for (name, [owner, ..]) in rows {
            b.pick(&["Businesses", name, "Owner"], owner, Kind::U32, &owners);
        }
    }
    for f in finds(&s) {
        b.info(&["Collectibles", f.name, "Found"], f.found(p));
        b.info(&["Collectibles", f.name, "Total"], f.bits.len());
        b.option(&["Collectibles", f.name, "Change"], vec!["Leave as it is".into(), ALL_FOUND.into(), NONE_FOUND.into()], format!("c:{}", f.name));
    }
    if let Some(at) = stunt_jumps(&s) {
        b.ranged(&["Collectibles", "Stunt jumps", "Found"], at, Kind::I32, 0, STUNTS);
        // The completion shown below is worked out from it.
        b.moves(&["Collectibles", "Stunt jumps", "Found"]);
        // Two statistics hold the same count. One that differs counts something else, and stays.
        for name in ["USJS_COMPLETED", "USJS_FOUND"] {
            if let Some(&copy) = s.ints.get(&name_hash(name)).filter(|copy| s.int(**copy) == s.int(at)) {
                b.mirror(&["Collectibles", "Stunt jumps", "Found"], copy);
            }
        }
        b.info(&["Collectibles", "Stunt jumps", "Total"], STUNTS);
    }
    if let Some(goals) = checklist(&s) {
        let now = figures(&s, &goals);
        b.info(&["Progress", "Completion (%)"], (f64::from(now[0].1) * 10.0).round() / 10.0);
        for (label, i, group) in [("Missions", 1, &[1][..]), ("Hobbies and pastimes", 2, &[3]), ("Strangers and freaks", 3, &[7]), ("Random events", 4, &[9]), ("Miscellaneous", 5, &[11, 13])] {
            let all = if i == 4 { EVENTS } else { goals.iter().filter(|g| group.contains(&g.group)).count() };
            b.info(&["Progress", label], format!("{} / {all}", now[i].1));
        }
        for (id, name) in CHECKLIST {
            let Some(g) = goals.iter().find(|g| g.label == *id) else { continue };
            let group = match g.group {
                3 => "Hobbies and pastimes",
                9 => "Random events",
                11 | 13 => "Miscellaneous",
                _ => continue,
            };
            b.tick(&["Checklist", group, name, "Done"], g.done, Kind::U32, 0);
            // The completion is worked out from these, and finding all of a collectible ticks its entry.
            b.moves(&["Checklist", group, name, "Done"]);
            b.follows(&["Checklist", group, name, "Done"]);
        }
    }
    for (label, name) in STATISTICS {
        for (c, who) in WHO.iter().enumerate() {
            if let Some(at) = stat(c, name) {
                b.ranged(&["Statistics", label, who], at, Kind::I32, 0, i32::MAX.into());
            }
        }
    }
    if let Some(vars) = s.sub(s.root, 0x765F_B4E3) {
        for (label, name, lo, hi) in [("Hour", 0xC889_3D05, 0, 23), ("Minute", 0xFB8C_5018, 0, 59), ("Day", 0xDBCB_068B, 1, 28), ("Year", 0x9EBB_BABF, 1900, 2100)] {
            if let Some(at) = s.value(vars, name, 6) {
                b.ranged(&["World", label], at, Kind::U32, lo, hi);
            }
        }
        if let Some(at) = s.value(vars, 0xBB64_A995, 6) {
            let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
            b.named(&["World", "Month"], at, Kind::U32, &months);
        }
    }
    Some(b.finish_with(KIND, Checksum::Touched(in_step), Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_other_files() {
        assert!(!looks_packed(&[0; 1000]) && !looks(&[0; 1000]) && unpack(&[1; 600]).is_none());
        // The right header with nothing sensible behind it.
        let mut d = vec![0u8; HEAD + 640];
        d[3] = 1;
        d[4] = b'A';
        let h = jenkins_oaat(&d[4..0x104], TITLE_SEED);
        d[0x104..0x108].copy_from_slice(&h.to_be_bytes());
        assert!(looks_packed(&d) && unpack(&d).is_none());
        d[HEAD..HEAD + 4].copy_from_slice(b"PSIN");
        assert!(looks(&d) && parse(&d).is_none() && pack(&d).is_err());
    }

    #[test]
    fn checksum_and_encryption_round_trip() {
        let mut p = vec![0u8; HEAD];
        p[3] = 1;
        let h = jenkins_oaat(&p[4..0x104], TITLE_SEED);
        p[0x104..0x108].copy_from_slice(&h.to_be_bytes());
        for tag in [b"PSIN", b"PMAP", b"PSCH", b"PSIG"] {
            p.extend(tag);
            p.extend(24u32.to_be_bytes());
            p.extend([7u8; 16]);
        }
        let at = p.len();
        p.extend(b"CHKS\0\0\0\x14");
        p.extend(((at + 20 - HEAD) as u32).to_be_bytes());
        p.extend([0; 8]);
        p.resize(p.len().next_multiple_of(16) + 8, 0);
        let packed = pack(&p).unwrap();
        let back = unpack(&packed).unwrap();
        assert_eq!(back[..at + 12], p[..at + 12]);
        assert_eq!(pack(&back).unwrap(), packed);
        let mut bad = packed;
        bad[HEAD + 20] ^= 1;
        assert!(unpack(&bad).is_none());
    }

    /// Real saves: `GTA5_SAVES="a|b" cargo test --lib gta5_real -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn gta5_real_saves() {
        for f in std::env::var("GTA5_SAVES").unwrap().split('|') {
            let d = std::fs::read(f).unwrap();
            let p = unpack(&d).unwrap();
            assert_eq!(pack(&p).unwrap(), d, "{f}");
            let mut t = parse(&p).unwrap();
            if std::env::var_os("GTA5_SHOW").is_some() {
                println!("{}", serde_json::to_string_pretty(&t.view).unwrap());
            }
            assert_eq!(t.to_bytes().unwrap(), p, "{f}");
            // The completion figures worked out here are the ones the game wrote.
            let s = Save::open(&p).unwrap();
            for (name, v) in figures(&s, &checklist(&s).unwrap()) {
                let h = name_hash(name);
                let own = s.floats.get(&h).map(|at| f32::from_bits(be32(&p, *at).unwrap())).or_else(|| s.ints.get(&h).map(|at| s.int(*at) as f32));
                println!("{name}: {v} / {own:?}");
            }
            for k in finds(&s) {
                println!("{}: {} of {}, counted {:?}", k.name, k.found(&p), k.bits.len(), s.ints.get(&name_hash(k.count)).map(|a| s.int(*a)));
            }
            // Every choice can be made at once, and the result reads back as asked.
            let mut all: Vec<String> = vec![];
            for (section, inner) in [("Add weapons", "Add"), ("Collectibles", ALL_FOUND)] {
                for (row, cols) in t.view.get(section).and_then(|v| v.as_object()).cloned().unwrap_or_default() {
                    for (col, _) in cols.as_object().unwrap() {
                        let ptr = format!("/{section}/{}/{col}", crate::tree::esc(&row));
                        if t.choices(&ptr).is_some() {
                            t.set(&ptr, json!(inner)).unwrap();
                            all.push(ptr);
                        }
                    }
                }
            }
            t.set("/Characters/Trevor/Cash ($)", json!(123_456_789)).unwrap();
            t.set("/Businesses/Hookies/Owner", json!("Nobody")).unwrap();
            let out = t.to_bytes().unwrap();
            let again = parse(&unpack(&pack(&out).unwrap()).unwrap()).unwrap();
            assert_eq!(again.view.pointer("/Characters/Trevor/Cash ($)"), Some(&json!(123_456_789)));
            for (name, v) in again.view["Collectibles"].as_object().unwrap() {
                assert!(name == "Stunt jumps" || v["Found"] == v["Total"], "{f}: {name} {v}");
            }
            for ptr in all.iter().filter_map(|p| p.strip_prefix("/Add weapons/")) {
                let (weapon, who) = ptr.split_once('/').unwrap();
                assert!(again.view.pointer(&format!("/Weapons/{who}/{weapon}/Group")).is_some(), "{f}: {ptr}");
            }
            println!("{f}: {} choices, {}", all.len(), again.view["Progress"]);
        }
    }
}
