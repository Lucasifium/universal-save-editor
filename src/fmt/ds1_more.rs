//! Dark Souls (Prepare to Die Edition and Remastered) beyond the item list: bosses, how far
//! lit bonfires are kindled, the bonfires that can be warped to, attuned spells, the Estus
//! Flask's level, the covenant and the New Game+ cycle.
//!
//! Event flags have no fixed place; they start 13 bytes after a record that appears once
//! (FF FF FF FF, a number in three bytes, 00 00 08). A flag's number is group (1 digit),
//! area (3), section (1) and bit (3); each area holds ten sections of 1000 bits, kept as u32
//! words with the first flag in the highest bit. The New Game+ count lies 0xC13 bytes before
//! the flags. Bonfires of the maps visited so far follow further on as objects: type 11, the
//! bonfire's id and its state (10 lit, 20 to 40 kindled). Flag and bonfire numbers were
//! checked against a run of public saves of one playthrough. The warp flags' names are those of
//! ArsonAssassin's DSAP (MIT).
//!
//! Twelve attuned spells (goods id, uses left) are followed by the selected one's place. The
//! game keeps no gap between them and refills them at a bonfire.

use super::ds1_inv::{estus_name, is_estus, spells};
use super::sekiro_inv::EMPTY;
use crate::tree::int_in;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

const FLAG_AREAS: [u32; 18] = [0, 100, 101, 102, 110, 120, 121, 130, 131, 132, 140, 141, 150, 151, 160, 170, 180, 181];
const FLAG_GROUPS: [(u32, usize); 5] = [(0, 0), (1, 0x500), (5, 0x5F00), (6, 0xB900), (7, 0x11300)];
const FLAGS_LEN: usize = 0x16D00;
/// Where to look for the record before the flags, and its distance to them.
const RECORD: std::ops::Range<usize> = 0x1E000..0x21000;
const RECORD_LEN: usize = 13;
const CYCLE_BEFORE_FLAGS: usize = 0xC13;
/// The game stops getting harder at New Game+6.
const MAX_CYCLE: i128 = 6;
const BOSSES: [(&str, &[u32]); 26] = [
    ("Asylum Demon", &[16]),
    ("Taurus Demon", &[11_010_901]),
    ("Bell Gargoyles", &[3]),
    ("Capra Demon", &[11_010_902]),
    ("Gaping Dragon", &[2]),
    ("Chaos Witch Quelaag", &[9]),
    ("Moonlight Butterfly", &[11_200_900]),
    ("Great Grey Wolf Sif", &[5]),
    ("Stray Demon", &[11_810_900]),
    ("Iron Golem", &[11]),
    ("Dragon Slayer Ornstein & Executioner Smough", &[12]),
    ("Dark Sun Gwyndolin", &[11_510_900]),
    ("Crossbreed Priscilla", &[4]),
    ("Pinwheel", &[6]),
    ("Gravelord Nito", &[7]),
    ("Seath the Scaleless", &[14]),
    ("Four Kings", &[13]),
    ("Ceaseless Discharge", &[11_410_900]),
    ("Demon Firesage", &[11_410_410]),
    ("Centipede Demon", &[11_410_901]),
    ("Bed of Chaos", &[10]),
    ("Gwyn, Lord of Cinder", &[15]),
    ("Sanctuary Guardian (DLC)", &[11_210_000]),
    ("Knight Artorias (DLC)", &[11_210_001]),
    ("Black Dragon Kalameet (DLC)", &[11_210_004]),
    ("Manus, Father of the Abyss (DLC)", &[17, 11_210_002]),
];
const BONFIRES: [(u32, &str); 42] = [
    (1_811_960, "Undead Asylum: Courtyard"),
    (1_811_961, "Undead Asylum: Interior"),
    (1_021_960, "Firelink Shrine"),
    (1_011_962, "Undead Burg"),
    (1_011_961, "Undead Burg: Sunlight Altar"),
    (1_011_964, "Undead Parish"),
    (1_001_960, "Depths"),
    (1_401_962, "Blighttown: Catwalk"),
    (1_401_961, "Blighttown: Swamp"),
    (1_401_960, "Quelaag's Domain: Daughter of Chaos"),
    (1_321_962, "The Great Hollow"),
    (1_321_961, "Ash Lake"),
    (1_321_960, "Ash Lake: Stone Dragon"),
    (1_201_961, "Darkroot Garden"),
    (1_601_961, "Darkroot Basin"),
    (1_501_961, "Sen's Fortress"),
    (1_511_960, "Anor Londo"),
    (1_511_961, "Anor Londo: Residence"),
    (1_511_962, "Anor Londo: Darkmoon Tomb"),
    (1_511_950, "Anor Londo: Chamber of the Princess"),
    (1_101_960, "Painted World of Ariamis"),
    (1_701_962, "The Duke's Archives: Entrance"),
    (1_701_961, "The Duke's Archives: Prison cell"),
    (1_701_960, "The Duke's Archives: Balcony"),
    (1_701_950, "Crystal Cave"),
    (1_301_960, "The Catacombs: Necromancer"),
    (1_301_961, "The Catacombs: Illusory wall"),
    (1_311_961, "Tomb of the Giants: Patches"),
    (1_311_960, "Tomb of the Giants"),
    (1_311_950, "Tomb of the Giants: Altar of the Gravelord"),
    (1_601_950, "The Abyss"),
    (1_411_961, "Demon Ruins: Entrance"),
    (1_411_962, "Demon Ruins: Staircase"),
    (1_411_963, "Demon Ruins: Catacombs"),
    (1_411_964, "Lost Izalith: Lava pits"),
    (1_411_960, "Lost Izalith: Illusory wall"),
    (1_411_950, "Lost Izalith: Heart of Chaos"),
    (1_801_960, "Firelink Altar"),
    (1_211_963, "Sanctuary Garden (DLC)"),
    (1_211_961, "Oolacile Sanctuary (DLC)"),
    (1_211_962, "Oolacile Township (DLC)"),
    (1_211_964, "Oolacile Township: Dungeon (DLC)"),
];
/// Set once a bonfire can be warped to.
const WARPS: [(u32, &str); 20] = [
    (200, "Firelink Shrine"),
    (205, "Undead Burg: Sunlight Altar"),
    (215, "Undead Parish"),
    (214, "Depths"),
    (202, "Quelaag's Domain: Daughter of Chaos"),
    (201, "Ash Lake: Stone Dragon"),
    (203, "Anor Londo"),
    (208, "Anor Londo: Darkmoon Tomb"),
    (207, "Anor Londo: Chamber of the Princess"),
    (216, "Painted World of Ariamis"),
    (218, "The Duke's Archives: Balcony"),
    (219, "Crystal Cave"),
    (217, "Tomb of the Giants: Patches"),
    (206, "Tomb of the Giants: Altar of the Gravelord"),
    (204, "The Abyss"),
    (209, "Sanctuary Garden (DLC)"),
    (210, "Oolacile Sanctuary (DLC)"),
    (211, "Oolacile Township (DLC)"),
    (213, "Oolacile Township: Dungeon (DLC)"),
    (212, "Chasm of the Abyss (DLC)"),
];
const REMASTERED_WARP: (u32, &str) = (220, "The Catacombs: Vamos");
/// Remastered only: the attuned spells.
pub const ATTUNED: usize = 0xE364;
pub const SPELL_SLOTS: usize = 12;
/// Spells that fill two slots; how the game lists those isn't known.
const TWO_SLOTS: [u32; 8] = [3740, 4500, 4510, 4520, 5030, 5050, 5520, 5810];
const COVENANT: usize = 0x163;
pub const COVENANTS: [&str; 10] = [
    "None", "Way of White", "Princess's Guard", "Warrior of Sunlight", "Darkwraith", "Path of the Dragon", "Gravelord Servant", "Forest Hunter", "Blade of the Darkmoon", "Chaos Servant",
];
const MAX_FLASK: i128 = 7;
/// "Estus Flask +1 obtained", then one for every further level.
const FLASK_FLAGS: u32 = 8131;

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

fn put(d: &mut [u8], o: usize, v: u32) {
    d[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

/// Byte (from the start of the flags) and bit of an event flag.
fn flag_at(flag: u32) -> Option<(usize, u8)> {
    let group = FLAG_GROUPS.iter().find(|g| g.0 == flag / 10_000_000)?.1;
    let area = FLAG_AREAS.iter().position(|&a| a == flag / 10_000 % 1000)?;
    let bit = (flag % 1000) as usize;
    Some((group + area * 0x500 + (flag / 1000 % 10) as usize * 128 + bit / 32 * 4 + 3 - bit % 32 / 8, 0x80 >> (bit % 8)))
}

/// Where the event flags start, if the record before them is there exactly once.
fn flags_start(d: &[u8]) -> Option<usize> {
    let area = d.get(RECORD)?;
    let mut hits = area.windows(10).enumerate().filter(|(_, w)| w[..4] == [0xFF; 4] && w[4..7] != [0; 3] && w[7..] == [0, 0, 8]);
    let at = RECORD.start + hits.next()?.0 + RECORD_LEN;
    (hits.next().is_none() && at + FLAGS_LEN <= d.len()).then_some(at)
}

/// Spells that can be attuned at an Attunement of `a`.
pub fn attunement_slots(a: u64) -> usize {
    [10, 12, 14, 16, 19, 23, 28, 34, 41, 50].iter().filter(|&&n| a >= n).count()
}

/// The spells in the view's attunement slots, in order.
pub fn attuned(view: &Value) -> Vec<&str> {
    let slots = view.get("Attuned spells").and_then(Value::as_object);
    slots.into_iter().flat_map(|m| m.values()).filter_map(Value::as_str).filter(|s| *s != EMPTY).collect()
}

fn spell_name(id: u32) -> Option<&'static str> {
    spells().iter().find(|s| s.1 == id && !TWO_SLOTS.contains(&id)).map(|s| s.0.as_str())
}

/// The attuned spells' names, if they are all ones that can be put back.
fn read_spells(d: &[u8]) -> Option<Vec<&'static str>> {
    let ids: Vec<u32> = d.get(ATTUNED..ATTUNED + SPELL_SLOTS * 8)?.chunks_exact(8).map(|c| u32_at(c, 0)).collect();
    let used = ids.iter().position(|&id| id == u32::MAX).unwrap_or(SPELL_SLOTS);
    ids[used..].iter().all(|&id| id == u32::MAX).then(|| ids[..used].iter().map(|&id| spell_name(id)).collect())?
}

/// The Estus Flask among the carried items.
#[derive(Clone, Debug)]
pub struct Flask {
    pub off: usize,
    /// Its name's pointer.
    pub name: String,
    /// Copies of its id in the quick slots.
    pub copies: Vec<usize>,
}

#[derive(Clone, Debug)]
enum What {
    /// Every one of these bits.
    Flag(Vec<(usize, u8)>),
    Cycle { at: usize, max: i128 },
    /// A lit bonfire's state, and how far it was kindled.
    Kindled { at: usize, was: u32 },
    Covenant,
    FlaskLevel,
    /// An attuned spell's place.
    Spell(usize),
}

#[derive(Clone, Debug)]
pub struct More {
    first_leaf: usize,
    leaves: Vec<(String, What)>,
    flask: Option<Flask>,
    flags: Option<usize>,
}

pub fn build(d: &[u8], ptde: bool, mut flasks: Vec<Flask>, first_leaf: usize, root: &mut Map<String, Value>, editable: &mut HashMap<String, usize>) -> More {
    let mut leaves: Vec<(String, What)> = vec![];
    let mut add = |section: &str, key: &str, v: Value, what: What| {
        let ptr = format!("/{section}/{}", key.replace('~', "~0").replace('/', "~1"));
        if let Some(m) = root.entry(section.to_string()).or_insert_with(|| Value::Object(Map::new())).as_object_mut() {
            m.insert(key.to_string(), v);
            editable.insert(ptr.clone(), first_leaf + leaves.len());
            leaves.push((ptr, what));
        }
    };
    if let Some(name) = d.get(COVENANT).and_then(|&c| COVENANTS.get(c as usize)) {
        add("Covenants", "Covenant", Value::from(*name), What::Covenant);
    }
    if let Some(names) = (!ptde).then(|| read_spells(d)).flatten() {
        for i in 0..SPELL_SLOTS {
            add("Attuned spells", &format!("Slot {}", i + 1), Value::from(names.get(i).copied().unwrap_or(EMPTY)), What::Spell(i));
        }
    }
    let flask = if flasks.len() == 1 { flasks.pop() } else { None };
    if let Some(f) = &flask {
        add("Flasks", "Flask level", Value::from((u32_at(d, f.off + 4) - 200) / 2), What::FlaskLevel);
    }
    let flags = flags_start(d);
    if let Some(start) = flags {
        let at = start - CYCLE_BEFORE_FLAGS;
        let cycle = u32_at(d, at);
        if cycle < 100 {
            add("Character", "New Game+ cycle", Value::from(cycle), What::Cycle { at, max: MAX_CYCLE.max(cycle as i128) });
        }
        // Bonfires: each id once in the whole region, or it isn't touched.
        let objects = start + FLAGS_LEN;
        let mut found: HashMap<u32, Vec<usize>> = HashMap::new();
        for o in RECORD.start..d.len().saturating_sub(12) {
            if d[o] == 11 && u32_at(d, o) == 11 && !(start..objects).contains(&o) {
                found.entry(u32_at(d, o + 4)).or_default().push(o + 8);
            }
        }
        for (id, name) in BONFIRES {
            let Some([at]) = found.get(&id).map(Vec::as_slice) else { continue };
            let state = u16::from_le_bytes([d[*at], d[*at + 1]]) as u32;
            if matches!(state, 10 | 20 | 30 | 40) {
                add("Bonfires kindled", name, Value::from(state / 10 - 1), What::Kindled { at: *at, was: state / 10 - 1 });
            }
        }
        for (flag, name) in WARPS.into_iter().chain((!ptde).then_some(REMASTERED_WARP)) {
            if let Some((at, m)) = flag_at(flag).map(|(at, m)| (start + at, m)) {
                add("Bonfire warps", name, Value::Bool(d[at] & m != 0), What::Flag(vec![(at, m)]));
            }
        }
        for (name, ids) in BOSSES {
            let bits: Vec<(usize, u8)> = ids.iter().filter_map(|&f| flag_at(f)).map(|(at, m)| (start + at, m)).collect();
            add("Bosses defeated", name, Value::Bool(bits.iter().any(|&(at, m)| d[at] & m != 0)), What::Flag(bits));
        }
    }
    More { first_leaf, leaves, flask, flags }
}

impl More {
    fn leaf(&self, leaf: usize) -> Option<&(String, What)> {
        self.leaves.get(leaf.checked_sub(self.first_leaf)?)
    }

    pub fn owns(&self, leaf: usize) -> bool {
        self.leaf(leaf).is_some()
    }

    /// `carried`: whether the named spell is among the carried items.
    pub fn check_with(&self, leaf: usize, v: &Value, view: &Value, carried: &dyn Fn(&str) -> bool) -> Result<(), String> {
        self.check(leaf, v)?;
        let Some((ptr, What::Spell(slot))) = self.leaf(leaf) else { return Ok(()) };
        let name = v.as_str().unwrap_or(EMPTY);
        if name == EMPTY || view.pointer(ptr) == Some(v) {
            return Ok(());
        }
        if !carried(name) {
            return Err("you can only attune a spell you carry".into());
        }
        if attuned(view).contains(&name) {
            return Err("this spell is attuned already".into());
        }
        let a = view.pointer("/Attributes/Attunement").and_then(Value::as_u64).unwrap_or(0);
        // Rings add slots, so one that holds a spell can always take another.
        if *slot >= attunement_slots(a) && view.pointer(ptr).and_then(Value::as_str) == Some(EMPTY) {
            return Err("your Attunement is too low for this slot".into());
        }
        Ok(())
    }

    pub fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match &self.leaf(leaf).ok_or("unknown value")?.1 {
            What::Flag(_) => v.as_bool().map(|_| ()).ok_or_else(|| "tick or untick it".to_string()),
            What::Cycle { max, .. } => int_in(v, 0, *max, "New Game+ cycle").map(|_| ()),
            What::Kindled { was, .. } => int_in(v, *was as i128, 3, "Kindling").map(|_| ()),
            What::FlaskLevel => int_in(v, 0, MAX_FLASK, "Flask level").map(|_| ()),
            What::Spell(_) => {
                let name = v.as_str().ok_or("pick a spell from the list")?;
                match spells().iter().find(|s| s.0 == name) {
                    Some(s) if TWO_SLOTS.contains(&s.1) => Err(format!("{name} fills two slots, so it can only be attuned in the game")),
                    None if name != EMPTY => Err(format!("\u{201C}{name}\u{201D} isn't a Dark Souls spell")),
                    _ => Ok(()),
                }
            }
            What::Covenant => v.as_str().filter(|s| COVENANTS.contains(s)).map(|_| ()).ok_or_else(|| "pick a covenant from the list".to_string()),
        }
    }

    /// The flask's id at a level, as full or empty as it is (odd ids are filled flasks).
    fn flask_id(was: u32, level: u32) -> u32 {
        200 + level * 2 + (was & 1)
    }

    pub fn derived(&self, leaf: usize, view: &Value) -> Vec<(String, Value)> {
        match (self.leaf(leaf), &self.flask) {
            (Some((ptr, What::FlaskLevel)), Some(f)) => {
                let level = view.pointer(ptr).and_then(Value::as_u64).unwrap_or(0) as u32;
                let empty = view.pointer(&f.name).and_then(Value::as_str).is_some_and(|n| n.contains("Empty"));
                vec![(f.name.clone(), Value::from(estus_name(Self::flask_id(u32::from(!empty), level))))]
            }
            // Attuned spells close ranks.
            (Some((_, What::Spell(_))), _) => {
                let names = attuned(view);
                (0..SPELL_SLOTS).map(|i| (format!("/Attuned spells/Slot {}", i + 1), Value::from(names.get(i).copied().unwrap_or(EMPTY)))).collect()
            }
            _ => vec![],
        }
    }

    pub fn choices(&self, leaf: usize, view: &Value, carried: &dyn Fn(&str) -> bool) -> Option<Arc<Vec<String>>> {
        let (ptr, what) = self.leaf(leaf)?;
        match what {
            What::Covenant => Some(Arc::new(COVENANTS.iter().map(|s| s.to_string()).collect())),
            What::Spell(_) => {
                let now = view.pointer(ptr).and_then(Value::as_str).unwrap_or(EMPTY);
                let taken = attuned(view);
                let mut all = vec![EMPTY.to_string()];
                let open = spells().iter().filter(|s| !TWO_SLOTS.contains(&s.1)).map(|s| &s.0);
                all.extend(open.filter(|n| *n == now || carried(n) && !taken.contains(&n.as_str())).cloned());
                Some(Arc::new(all))
            }
            _ => None,
        }
    }

    /// Spells keep the uses they have left; new ones are filled by resting.
    fn write_spells(out: &mut [u8], names: &[&str]) -> Result<(), String> {
        let mut had: Vec<(u32, u32)> = (0..SPELL_SLOTS).map(|i| (u32_at(out, ATTUNED + i * 8), u32_at(out, ATTUNED + i * 8 + 4))).collect();
        for i in 0..SPELL_SLOTS {
            let id = match names.get(i) {
                Some(n) => spells().iter().find(|s| s.0 == *n).ok_or("pick a spell from the list")?.1,
                None => u32::MAX,
            };
            let uses = had.iter().position(|h| h.0 == id).map_or(0, |at| had.remove(at).1);
            put(out, ATTUNED + i * 8, id);
            put(out, ATTUNED + i * 8 + 4, uses);
        }
        // The selected spell: none without spells, else one that's there.
        let at = ATTUNED + SPELL_SLOTS * 8;
        let selected = u32_at(out, at);
        put(out, at, if names.is_empty() { u32::MAX } else if (selected as usize) < names.len() { selected } else { 0 });
        Ok(())
    }

    pub fn write(&self, out: &mut [u8], view: &Value, changes: &[(usize, Value)], carried: &dyn Fn(&str) -> bool) -> Result<(), String> {
        let names = attuned(view);
        if let Some(gone) = names.iter().find(|n| !carried(n)).filter(|_| !changes.is_empty()) {
            return Err(format!("{gone} is attuned, so it has to stay among your items"));
        }
        if changes.iter().any(|(l, _)| matches!(self.leaf(*l), Some((_, What::Spell(_))))) {
            Self::write_spells(out, &names)?;
        }
        for (leaf, v) in changes {
            let Some((ptr, what)) = self.leaf(*leaf) else { continue };
            self.check(*leaf, v)?;
            let v = view.pointer(ptr).unwrap_or(v);
            match what {
                What::Flag(bits) => {
                    for &(at, m) in bits {
                        out[at] = if v == &Value::Bool(true) { out[at] | m } else { out[at] & !m };
                    }
                }
                What::Spell(_) => {}
                What::Cycle { at, max } => put(out, *at, int_in(v, 0, *max, "New Game+ cycle")? as u32),
                What::Kindled { at, was } => {
                    let level = int_in(v, *was as i128, 3, "Kindling")? as u8 + 1;
                    out[*at] = level * 10;
                    // In the map the character is in, the fire's size is kept next to it.
                    if let Some(size) = out.get_mut(*at + 6).filter(|s| **s == *was as u8 + 1) {
                        *size = level;
                    }
                }
                What::Covenant => out[COVENANT] = COVENANTS.iter().position(|c| Some(*c) == v.as_str()).ok_or("pick a covenant from the list")? as u8,
                What::FlaskLevel => {
                    let level = int_in(v, 0, MAX_FLASK, "Flask level")? as u32;
                    let Some(f) = &self.flask else { continue };
                    let id = Self::flask_id(u32_at(out, f.off + 4), level);
                    if !is_estus(id) {
                        return Err("this isn't an Estus Flask".into());
                    }
                    for at in f.copies.iter().copied().chain([f.off + 4]) {
                        put(out, at, id);
                    }
                    for n in 0..MAX_FLASK as u32 {
                        if let Some((at, m)) = self.flags.zip(flag_at(FLASK_FLAGS + n)).map(|(s, (at, m))| (s + at, m)) {
                            out[at] = if n < level { out[at] | m } else { out[at] & !m };
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
