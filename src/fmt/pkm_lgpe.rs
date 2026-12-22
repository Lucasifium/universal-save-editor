//! Pokémon: Let's Go, Pikachu! and Let's Go, Eevee! (Nintendo Switch) `savedata.bin` saves, and
//! the rules these two games have of their own: Awakening Values in place of EVs, stats that grow
//! with friendship, and CP. Block layout, record layout and formulas follow PKHeX (GPL-3.0).

use super::pkm::{base_for, index_of, name_of, names, Base, Builder, Field, Finish, Gen, Pk, Slot, Txt, NONE};
use crate::i18n::tx;
use crate::tree::{esc, TreeDoc};
use serde_json::{Map, Value};
use std::sync::{Arc, OnceLock};

const SIZE: usize = 0x10_0000;
/// The table of blocks and their checksums.
const TABLE: usize = 0xB_8600;
/// Where each block starts; the table in the save has how long it is.
const BLOCKS: [usize; 21] = [
    0x00000, 0x00E00, 0x01000, 0x01200, 0x02A00, 0x04C00, 0x05600, 0x05800, 0x05A00, 0x05C00, 0x45400, 0x45600, 0x46600, 0x47800, 0x47A00, 0x4DC00, 0x4DE00, 0x4E000, 0x4E200, 0xB7A00, 0xB7C00,
];
const STATUS: usize = 0x01000;
const MISC: usize = 0x04C00;
/// The party's places in the list of Pokémon (1001 for a free one), the partner's, and how many there are.
const HEADER: usize = 0x05A00;
const LIST: usize = 0x05C00;
const PLAYED: usize = 0x45400;
const MOST: usize = 1000;
const PER_BOX: usize = 30;

pub const MAX_AV: u32 = 200;
pub const MAX_CP: u32 = 10_000;

// ------------------------------------------------------------------ what the games have

/// Species with a form from Alola in these games.
const ALOLAN: [usize; 18] = [19, 20, 26, 27, 28, 37, 38, 50, 51, 52, 53, 74, 75, 76, 88, 89, 103, 105];
pub const FORMS: [&str; 3] = ["Normal", tx("Alolan"), "Partner"];
/// Poké, Great, Ultra, Master and Premier: the only Balls you can throw.
pub const BALLS: [usize; 5] = [4, 3, 2, 1, 12];

pub fn has_alolan(species: usize) -> bool {
    ALOLAN.contains(&species)
}

/// The partner Pikachu and Eevee have a form number of their own.
fn is_partner(species: usize, form: usize) -> bool {
    matches!((species, form), (25, 8) | (133, 1))
}

pub fn form_name(species: usize, form: usize) -> &'static str {
    FORMS[if is_partner(species, form) { 2 } else { usize::from(form == 1 && has_alolan(species)) }]
}

/// The form number for a name from `FORMS`, as far as the species has it.
pub fn form_number(species: usize, name: &str) -> usize {
    match name {
        "Partner" if species == 25 => 8,
        "Partner" if species == 133 => 1,
        "Alolan" if has_alolan(species) => 1,
        _ => 0,
    }
}

/// Move → its PP before PP Ups, for the moves in these games.
fn moves() -> &'static [(usize, u32)] {
    static T: OnceLock<Vec<(usize, u32)>> = OnceLock::new();
    T.get_or_init(|| include_str!("data/pkm_moves7b.txt").lines().filter_map(|l| l.split_once(',')).filter_map(|(m, p)| Some((m.parse().ok()?, p.parse().ok()?))).collect())
}

pub fn has_move(id: usize) -> bool {
    id == 0 || moves().iter().any(|m| m.0 == id)
}

pub fn full_pp(id: usize, ups: u32) -> u32 {
    moves().iter().find(|m| m.0 == id).map_or(0, |m| m.1 * (5 + ups.min(3)) / 5)
}

/// The most PP any move can have (40, and three PP Ups).
pub const MAX_PP: u32 = 64;

pub fn has_species(id: usize) -> bool {
    matches!(id, 1..=151 | 808 | 809)
}

pub fn species_list() -> Arc<Vec<String>> {
    static L: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    L.get_or_init(|| Arc::new((1..=809).filter(|&i| has_species(i)).map(|i| names().species[i].clone()).collect())).clone()
}

pub fn move_list() -> Arc<Vec<String>> {
    static L: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    L.get_or_init(|| Arc::new(std::iter::once(NONE.to_string()).chain(moves().iter().map(|m| names().moves[m.0].clone())).collect())).clone()
}

// ------------------------------------------------------------------ stats

/// IVs with the ones raised by Hyper Training at 31, which leaves the real ones as they are.
fn trained(pk: &Pk, mut ivs: [u32; 6]) -> [u32; 6] {
    let bits = pk.u8(0xDE);
    for (iv, bit) in ivs.iter_mut().zip([0, 1, 2, 5, 3, 4]) {
        if bits >> bit & 1 == 1 {
            *iv = 31;
        }
    }
    ivs
}

pub struct Mon {
    pub species: usize,
    pub form: usize,
    pub ivs: [u32; 6],
    pub avs: [u32; 6],
    pub level: u32,
    pub nature: usize,
    pub friendship: u32,
}

/// The six stats and the CP. `pk` is the record in the save, for its Hyper Training.
pub fn stats(pk: &Pk, m: &Mon) -> Option<([u32; 6], u32)> {
    let base = base_for(Gen::G7b, m.species, m.form)?.stats;
    let ivs = trained(pk, m.ivs);
    let friends = ((m.friendship as f32 / 255.0 / 10.0 + 1.0) * 100.0) as u32;
    let (up, down) = (m.nature / 5 + 1, m.nature % 5 + 1);
    let plain: [u32; 6] = std::array::from_fn(|i| {
        let core = (ivs[i] + 2 * base[i] as u32) * m.level / 100;
        if i == 0 {
            return core + 10 + m.level;
        }
        let v = match core + 5 {
            v if up == down => v,
            v if i == up => v * 110 / 100,
            v if i == down => v * 90 / 100,
            v => v,
        };
        v * friends / 100
    });
    let from_stats = plain.iter().sum::<u32>() as f32 * 6.0 * m.level as f32 / 100.0;
    let from_avs = m.avs.iter().sum::<u32>() as f32 * (m.level as f32 * 4.0 / 100.0 + 2.0);
    let cp = (from_stats as u32 + from_avs as u32).min(MAX_CP);
    Some((std::array::from_fn(|i| plain[i] + m.avs[i]), cp))
}

/// Gives a record the ability, height and weight that go with its species and form.
pub fn refit(pk: &mut Pk) {
    let (species, form) = (pk.species(), pk.form());
    let Some(b): Option<Base> = base_for(Gen::G7b, species, form) else { return };
    let slot = match pk.u8(0x15) & 7 {
        2 => 1,
        4 => 2,
        _ => 0,
    };
    pk.put(0x14, 1, b.abil[slot] as u32);
    let row = if form > 0 && b.fidx > 0 { b.fidx as usize + form - 1 } else { species };
    let sizes = include_bytes!("data/pkm_size7b.bin");
    let average = |o: usize| sizes.get(row * 4 + o..row * 4 + o + 2).map_or(0.0, |s| u16::from_le_bytes([s[0], s[1]]) as f32);
    let tall = pk.u8(0x3A) as f32 / 255.0 * 0.799_999_95 + 0.6;
    let heavy = pk.u8(0x3B) as f32 / 255.0 * 0.400_000_04 + 0.8;
    pk.put(0x2C, 4, (tall * average(0)).to_bits());
    pk.put(0xE4, 4, (tall * (heavy * average(2))).to_bits());
}

// ------------------------------------------------------------------ the bag

struct Pouch {
    title: &'static str,
    off: usize,
    slots: usize,
    items: &'static [std::ops::RangeInclusive<usize>],
}

const POUCHES: [Pouch; 7] = [
    Pouch { title: "Medicine", off: 0x000, slots: 60, items: &[17..=32, 38..=41, 709..=709, 903..=903] },
    Pouch { title: tx("TMs"), off: 0x0F0, slots: 108, items: &[328..=387] },
    Pouch { title: "Candy", off: 0x2A0, slots: 200, items: &[50..=50, 960..=1057] },
    Pouch { title: "Power-ups", off: 0x5C0, slots: 150, items: &[51..=51, 53..=53, 81..=85, 849..=849] },
    Pouch { title: "Catching", off: 0x818, slots: 50, items: &[1..=4, 12..=12, 164..=164, 166..=166, 168..=168, 861..=866] },
    Pouch { title: "Battle items", off: 0x8E0, slots: 150, items: &[55..=62, 656..=656, 659..=663, 671..=672, 675..=676, 678..=679, 760..=760, 762..=762, 770..=770, 773..=773] },
    Pouch { title: "Items", off: 0xB38, slots: 150, items: &[76..=79, 86..=93, 101..=103, 571..=571, 795..=796, 900..=902] },
];

/// Is this one of the items the story hands out, which sit in the last pouch with the others?
fn is_key(id: usize) -> bool {
    !POUCHES.iter().any(|p| p.items.iter().any(|r| r.contains(&id)))
}

/// TMs and Mega Stones come one at a time.
fn most_of(id: usize) -> u32 {
    if matches!(id, 328..=387 | 656..=773) && id != 709 { 1 } else { 999 }
}

fn pouch_at(off: usize) -> Option<(&'static Pouch, usize)> {
    POUCHES.iter().find(|p| (p.off..p.off + p.slots * 4).contains(&off)).map(|p| (p, (off - p.off) / 4))
}

fn item_in(view: &Value, p: &Pouch, slot: usize) -> usize {
    let name = view.pointer(&format!("/Bag/{}/Slot {}/Item", p.title, slot + 1)).and_then(Value::as_str);
    name.and_then(|n| index_of(&names().items, n)).unwrap_or(0)
}

/// The items that go in the slot at `off`: what its pouch takes and doesn't hold yet.
pub fn item_choices(off: usize, view: &Value) -> Arc<Vec<String>> {
    let Some((p, slot)) = pouch_at(off) else { return Arc::default() };
    let held: Vec<usize> = (0..p.slots).filter(|&s| s != slot).map(|s| item_in(view, p, s)).collect();
    let now = item_in(view, p, slot);
    let mut l: Vec<String> = p.items.iter().cloned().flatten().filter(|i| !held.contains(i)).map(|i| name_of(&names().items, i)).collect();
    if now == 0 {
        l.insert(0, NONE.into());
    }
    Arc::new(l)
}

pub fn check_item(off: usize, name: &str) -> Result<(), String> {
    let id = index_of(&names().items, name).unwrap_or(0);
    let (p, _) = pouch_at(off).ok_or("not a bag slot")?;
    if id == 0 {
        return Err("set the quantity to 0 instead of emptying the slot".into());
    }
    p.items.iter().any(|r| r.contains(&id)).then_some(()).ok_or_else(|| format!("\u{201C}{name}\u{201D} doesn't go in this pocket"))
}

pub fn check_item_with(off: usize, name: &str, view: &Value) -> Result<(), String> {
    let id = index_of(&names().items, name).unwrap_or(0);
    let (p, slot) = pouch_at(off).ok_or("not a bag slot")?;
    if (0..p.slots).any(|s| s != slot && item_in(view, p, s) == id) {
        return Err(format!("\u{201C}{name}\u{201D} is already in this pocket"));
    }
    if slot > 0 && item_in(view, p, slot - 1) == 0 {
        return Err("fill the free slot before this one first".into());
    }
    Ok(())
}

pub fn check_quantity(off: usize, n: i64, view: &Value) -> Result<(), String> {
    let id = pouch_at(off).map_or(0, |(p, s)| item_in(view, p, s));
    let most = if id == 0 { 0 } else { most_of(id) as i64 };
    if (0..=most).contains(&n) { Ok(()) } else { Err(format!("This number must be between 0 and {most}")) }
}

/// The games keep a pocket's items together. Undoing one of several new items can leave a gap.
pub fn check_gaps(was: &[u8], now: &[u8]) -> Result<(), String> {
    for p in &POUCHES {
        let gap = |d: &[u8]| {
            let id = |s: usize| rd16(d, p.off + s * 4) & 0x7FF;
            (1..p.slots).find(|&s| id(s) != 0 && id(s - 1) == 0)
        };
        if let (Some(s), None) = (gap(now), gap(was)) {
            return Err(format!("In the pocket \u{201C}{}\u{201D}, slot {s} is empty but the one after it isn't. Pick an item for it first.", p.title));
        }
    }
    Ok(())
}

/// The quantity that goes with a newly picked item.
pub fn quantity_after(off: usize, view: &Value) -> Option<(String, Value)> {
    let (p, s) = pouch_at(off)?;
    let at = format!("/Bag/{}/Slot {}/Quantity", p.title, s + 1);
    let n = view.pointer(&at)?.as_u64()? as u32;
    let n = match item_in(view, p, s) {
        0 => 0,
        id => n.clamp(1, most_of(id)),
    };
    Some((at, Value::from(n)))
}

// ------------------------------------------------------------------ the save

fn rd16(d: &[u8], o: usize) -> usize {
    u16::from_le_bytes([d[o], d[o + 1]]) as usize
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[TABLE + 0x10..TABLE + 0x14] == *b"FEEB" && matches!(d[STATUS + 4], 42 | 43)
}

fn crc16(d: &[u8]) -> u16 {
    d.iter().fold(0, |crc, &b| (0..8).fold(crc ^ b as u16, |c: u16, _| if c & 1 != 0 { (c >> 1) ^ 0xA001 } else { c >> 1 }))
}

fn finish(out: &mut Vec<u8>, _: &[usize]) -> Result<Vec<u8>, String> {
    for (i, at) in BLOCKS.into_iter().enumerate() {
        let row = TABLE + 0x14 + i * 8;
        let len = u32::from_le_bytes(out[row..row + 4].try_into().unwrap()) as usize;
        let end = BLOCKS.get(i + 1).copied().unwrap_or(TABLE);
        if len > end - at {
            return Err("this save's table of blocks isn't the one these games write".into());
        }
        let sum = crc16(&out[at..at + len]);
        out[row + 6..row + 8].copy_from_slice(&sum.to_le_bytes());
    }
    Ok(out.clone())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Pokémon: Let's Go save".into());
    }
    let g = Gen::G7b;
    let kind = if d[STATUS + 4] == 42 { "Pokémon: Let's Go, Pikachu!" } else { "Pokémon: Let's Go, Eevee!" };
    let mut b = Builder::default();
    let mut root = Map::new();
    let mut tr = Map::new();
    b.text(&mut tr, "/Trainer", "Name", d, STATUS + 0x38, 0x1A, 12, Txt::U16Z);
    tr.insert("Gender".into(), Value::from(if d[STATUS + 5] == 1 { "Girl" } else { "Boy" }));
    tr.insert("Trainer ID".into(), Value::from(rd16(d, STATUS)));
    tr.insert("Secret ID".into(), Value::from(rd16(d, STATUS + 2)));
    b.int(&mut tr, "/Trainer", "Money", d, MISC + 4, 4, 9_999_999);
    b.text(&mut tr, "/Trainer", tx("Rival's name"), d, MISC + 0x200, 0x1A, 12, Txt::U16Z);
    b.int(&mut tr, "/Trainer", "Play time (hours)", d, PLAYED, 2, 999);
    b.int(&mut tr, "/Trainer", "Play time (minutes)", d, PLAYED + 2, 1, 59);
    b.int(&mut tr, "/Trainer", "Play time (seconds)", d, PLAYED + 3, 1, 59);
    root.insert("Trainer".into(), Value::Object(tr));

    let count = rd16(d, HEADER + 14).min(MOST);
    let party: Vec<usize> = (0..6).map(|i| rd16(d, HEADER + i * 2)).filter(|&i| i < count).collect();
    let mut pm = Map::new();
    for (i, &at) in party.iter().enumerate() {
        let key = format!("Pokémon {}", i + 1);
        if let Some(v) = b.mon(g, d, LIST + at * g.party(), true, &format!("/Party/{}", esc(&key))) {
            pm.insert(key, v);
        }
    }
    root.insert("Party".into(), Value::Object(pm));

    let mut bag = Map::new();
    for p in &POUCHES {
        let mut slots = Map::new();
        for i in 0..p.slots {
            let off = p.off + i * 4;
            let v = u32::from_le_bytes(d[off..off + 4].try_into().unwrap());
            let (id, qty) = ((v & 0x7FF) as usize, (v >> 15) & 0x3FF);
            let key = format!("Slot {}", i + 1);
            let at = format!("/Bag/{}/{key}", p.title);
            let edit = id == 0 || !is_key(id);
            let mut s = Map::new();
            b.add(&mut s, &at, "Item", Value::from(name_of(&names().items, id)), edit.then_some(Field::ItemId { off, slot: Slot::Swsh }));
            b.add(&mut s, &at, "Quantity", Value::from(qty), edit.then_some(Field::ItemQty { off, slot: Slot::Swsh, max: 999, id: 0 }));
            slots.insert(key, Value::Object(s));
        }
        bag.insert(p.title.into(), Value::Object(slots));
    }
    root.insert("Bag".into(), Value::Object(bag));

    // The games keep one long list; it is shown thirty at a time, without the party.
    let rest: Vec<usize> = (0..count).filter(|i| !party.contains(i)).collect();
    let mut boxes = Map::new();
    for (n, part) in rest.chunks(PER_BOX).enumerate() {
        let key = format!("Box {}", n + 1);
        let mut m = Map::new();
        for (s, &at) in part.iter().enumerate() {
            let k = format!("Slot {}", s + 1);
            if let Some(v) = b.mon(g, d, LIST + at * g.party(), true, &format!("/PC boxes/{key}/{k}")) {
                m.insert(k, v);
            }
        }
        boxes.insert(key, Value::Object(m));
    }
    root.insert("PC boxes".into(), Value::Object(boxes));

    let note = tx("Changing a Pokémon's level, IVs, AVs, nature or friendship also sets its stats and CP. Your partner Pokémon can't be changed into another one. This works on saves you extract from your console (JKSV, Checkpoint) or from a Switch emulator.");
    Ok(b.finish(g, d.to_vec(), root, kind, Finish::Custom(finish, vec![]), note))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn record(species: usize, form: u32, level: u32) -> Vec<u8> {
        let mut pk = Pk { g: Gen::G7b, d: vec![0; Gen::G7b.party()] };
        for (at, size, v) in [(0, 4, 0x1234_5678), (0x0C, 4, 0x0001_2345), (0x18, 4, 0x9ABC_DEF0), (0x1C, 1, 3), (0x3A, 1, 100), (0x3B, 1, 200), (0xCA, 1, 120), (0xDC, 1, 4), (0x15, 1, 1)] {
            pk.put(at, size, v);
        }
        pk.set_species(species);
        pk.put(0x1D, 1, form << 3);
        pk.set_gender(super::super::pkm::gender_as(Gen::G7b, species, 0));
        pk.put(0x24, 4, 0x0A00_0005);
        pk.put(0x5A, 2, 33);
        pk.put(0x62, 1, 35);
        // IVs of 20, with Hyper Training in Attack.
        pk.put(0x74, 4, (0..6).fold(0, |w, i| w | 20 << (5 * i)));
        pk.put(0xDE, 1, 2);
        for (i, u) in "Buddy".encode_utf16().enumerate() {
            pk.put(0x40 + i * 2, 2, u as u32);
        }
        let growth = base_for(Gen::G7b, species, form as usize).unwrap().growth;
        pk.put(0x10, 4, super::super::pkm::exp_for(growth as u16, level));
        pk.put(0xEC, 1, level);
        let now = Mon { species, form: form as usize, ivs: pk.ivs(), avs: pk.evs(), level, nature: pk.nature(), friendship: 120 };
        let (stats, cp) = stats(&pk, &now).unwrap();
        pk.put(0xF0, 2, stats[0]);
        for (i, v) in stats.into_iter().enumerate() {
            pk.put(0xF2 + i * 2, 2, v);
        }
        pk.put(0xFE, 2, cp);
        refit(&mut pk);
        pk.encrypted()
    }

    /// A made-up save: the partner and an Alolan Rattata in the party, Mew and a Magikarp in the box.
    pub(crate) fn sample() -> Vec<u8> {
        let mut d = vec![0u8; SIZE];
        d[TABLE + 0x10..TABLE + 0x14].copy_from_slice(b"FEEB");
        for (i, len) in [0xD90u32, 0x200, 0x168, 0x1800, 0x20E8, 0x930, 4, 0x130, 0x12, 0x3F7A0, 8, 0xE90, 0x10A4, 0xF0, 0x6010, 0x200, 0x98, 0x68, 0x69780, 0xB0, 0x940].into_iter().enumerate() {
            d[TABLE + 0x14 + i * 8..][..4].copy_from_slice(&len.to_le_bytes());
            d[TABLE + 0x18 + i * 8] = i as u8;
        }
        d[STATUS + 4] = 42;
        for (at, name) in [(STATUS + 0x38, "Player"), (MISC + 0x200, "Trace")] {
            for (i, u) in name.encode_utf16().enumerate() {
                d[at + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
            }
        }
        d[MISC + 4..][..4].copy_from_slice(&5000u32.to_le_bytes());
        for (i, v) in [0u16, 1, 1001, 1001, 1001, 1001, 0, 4].into_iter().enumerate() {
            d[HEADER + i * 2..][..2].copy_from_slice(&v.to_le_bytes());
        }
        for (i, r) in [record(25, 8, 40), record(19, 1, 12), record(151, 0, 1), record(129, 0, 5)].into_iter().enumerate() {
            d[LIST + i * r.len()..][..r.len()].copy_from_slice(&r);
        }
        for (off, id, n) in [(0x000, 17u32, 5u32), (0x0F0, 328, 1), (0x818, 4, 30), (0xB38, 121, 1), (0xB3C, 900, 3)] {
            d[off..off + 4].copy_from_slice(&(id | n << 15).to_le_bytes());
        }
        finish(&mut d, &[]).unwrap()
    }

    fn text(doc: &TreeDoc, p: &str) -> String {
        doc.view.pointer(p).and_then(Value::as_str).unwrap_or_else(|| panic!("no text at {p}")).to_string()
    }

    fn num(doc: &TreeDoc, p: &str) -> i64 {
        doc.view.pointer(p).and_then(Value::as_i64).unwrap_or_else(|| panic!("no number at {p}"))
    }

    #[test]
    fn a_lets_go_save_is_edited_by_the_games_own_rules() {
        let raw = sample();
        let crate::formats::Content::Tree(mut doc) = crate::formats::decode(&raw).content else { panic!("not recognised") };
        assert_eq!(doc.kind_name, "Pokémon: Let's Go, Pikachu!");
        assert_eq!(doc.to_bytes().unwrap(), raw);
        let (partner, rat, mew) = ("/Party/Pokémon 1", "/Party/Pokémon 2", "/PC boxes/Box 1/Slot 1");
        assert_eq!(text(&doc, &format!("{partner}/Form")), "Partner");
        assert!(!doc.editable.contains_key(&format!("{partner}/Species")));
        // Level 12, base HP 30, IV 20 and 5 AVs.
        assert_eq!(num(&doc, &format!("{rat}/Stats/Max HP")), 80 * 12 / 100 + 10 + 12 + 5);

        // Mew is genderless; a Raichu has a gender, and can be one from Alola.
        assert_eq!(text(&doc, &format!("{mew}/Gender")), "Genderless");
        assert!(doc.set(&format!("{mew}/Species"), Value::from("Chikorita")).is_err());
        doc.set(&format!("{mew}/Species"), Value::from("Raichu")).unwrap();
        doc.set(&format!("{mew}/Level"), Value::from(100)).unwrap();
        doc.set(&format!("{mew}/Form"), Value::from("Alolan")).unwrap();
        assert!(doc.set(&format!("{mew}/Form"), Value::from("Partner")).is_err());
        assert_eq!(text(&doc, &format!("{mew}/Gender")), "Male");
        // Attack from base 85, an IV raised to 31 by Hyper Training, +10% nature and +4% friendship.
        assert_eq!(num(&doc, &format!("{mew}/Stats/Attack")), 206 * 110 / 100 * 104 / 100);
        let cp = num(&doc, &format!("{mew}/Stats/CP"));
        doc.set(&format!("{mew}/AVs/Attack"), Value::from(200)).unwrap();
        assert_eq!(num(&doc, &format!("{mew}/Stats/CP")), cp + 200 * 6);
        assert!(doc.set(&format!("{mew}/AVs/HP"), Value::from(201)).is_err());

        // An Alolan Rattata turned into a Pikachu is a plain one, not the partner.
        doc.set(&format!("{rat}/Species"), Value::from("Pikachu")).unwrap();
        assert_eq!(text(&doc, &format!("{rat}/Form")), "Normal");
        assert!(doc.set(&format!("{rat}/Form"), Value::from("Partner")).is_err());
        doc.set(&format!("{rat}/Moves/Move 2"), Value::from("Thunderbolt")).unwrap();
        doc.set(&format!("{rat}/Moves/PP Ups 2"), Value::from(3)).unwrap();
        assert_eq!(num(&doc, &format!("{rat}/Moves/PP 2")), 24);
        assert!(doc.set(&format!("{rat}/Moves/PP 2"), Value::from(25)).is_err());
        assert!(doc.set(&format!("{rat}/Moves/Move 1"), Value::from(NONE)).is_err());
        assert!(doc.set(&format!("{rat}/Moves/Move 4"), Value::from("Karate Chop")).is_err(), "leaves a gap");
        assert!(doc.set(&format!("{rat}/Moves/Move 3"), Value::from("Thunderbolt")).is_err());
        assert!(doc.set(&format!("{rat}/Moves/Move 3"), Value::from("Karate Chop")).is_ok());
        assert!(doc.set(&format!("{rat}/Moves/Move 4"), Value::from("Aeroblast")).is_err());

        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
    }

    #[test]
    fn lets_go_pockets_take_their_own_items() {
        let mut doc = parse(&sample()).unwrap();
        assert!(!doc.editable.contains_key("/Bag/Items/Slot 1/Quantity"), "the story's items stay as they are");
        assert!(doc.set("/Bag/Medicine/Slot 2/Item", Value::from("Poké Ball")).is_err());
        assert!(doc.set("/Bag/Medicine/Slot 2/Item", Value::from("Potion")).is_err(), "already there");
        assert!(doc.set("/Bag/Medicine/Slot 3/Item", Value::from("Revive")).is_err(), "leaves a gap");
        doc.set("/Bag/Medicine/Slot 2/Item", Value::from("Revive")).unwrap();
        assert_eq!(num(&doc, "/Bag/Medicine/Slot 2/Quantity"), 1);
        doc.set("/Bag/Medicine/Slot 2/Quantity", Value::from(999)).unwrap();
        assert!(doc.set("/Bag/TMs/Slot 1/Quantity", Value::from(2)).is_err());
        doc.set("/Bag/TMs/Slot 1/Quantity", Value::from(0)).unwrap(); // the games leave a used-up item there too
        doc.set("/Bag/TMs/Slot 1/Quantity", Value::from(1)).unwrap();
        assert!(doc.set("/Bag/Candy/Slot 1/Quantity", Value::from(2)).is_err(), "nothing in it");
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);

        // Slots can be set back to how they were, as long as no gap is left behind.
        doc.set("/Bag/Medicine/Slot 3/Item", Value::from("Super Potion")).unwrap();
        doc.set("/Bag/Medicine/Slot 2/Item", Value::from(NONE)).unwrap();
        assert_eq!(num(&doc, "/Bag/Medicine/Slot 2/Quantity"), 0);
        assert!(doc.to_bytes().unwrap_err().contains("slot 2 is empty"));
        doc.set("/Bag/Medicine/Slot 3/Item", Value::from(NONE)).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), sample());
        for p in &POUCHES {
            for i in p.items.iter().cloned().flatten() {
                assert!(!names().items[i].is_empty(), "item {i} has a name");
            }
        }
        assert_eq!(species_list().len(), 153);
        assert!(species_list().iter().all(|s| !s.is_empty()) && move_list().iter().all(|m| !m.is_empty()));
    }

    /// Real saves: `PKM_SAMPLES=<dir> cargo test --lib pkm_lgpe::tests::real_saves -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_saves() {
        for e in std::fs::read_dir(std::env::var("PKM_SAMPLES").expect("PKM_SAMPLES")).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            if !looks(&d) {
                continue;
            }
            let mut doc = parse(&d).unwrap();
            println!("{}: {} {}", e.path().display(), doc.kind_name, doc.view["Trainer"]);
            assert!(doc.to_bytes().unwrap() == d, "an unchanged save is written back as it was");
            let mons: Vec<String> = doc.editable.keys().filter_map(|k| k.strip_suffix("/Nature")).map(str::to_string).collect();
            for m in &mons {
                // Setting a value to what it is works the stats out again.
                let before = doc.view.pointer(m).unwrap().clone();
                doc.set(&format!("{m}/Friendship"), before["Friendship"].clone()).unwrap();
                assert_eq!(doc.view.pointer(m), Some(&before), "{m}");
                println!("  {m}: {} {} level {} CP {}", before["Form"], before["Species"], before["Level"], before["Stats"]["CP"]);
            }
            let twin: Vec<Vec<u8>> = (0..rd16(&d, HEADER + 14))
                .map(|i| {
                    let mut pk = Pk::read(Gen::G7b, &d, LIST + i * 260, true).unwrap();
                    refit(&mut pk);
                    pk.encrypted()
                })
                .collect();
            assert!(d[LIST..LIST + twin.len() * 260] == twin.concat(), "ability, height and weight come out as the game has them");
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
