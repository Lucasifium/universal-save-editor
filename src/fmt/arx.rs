//! Arx Fatalis saves (`Gsave.sav`): many small files behind one table. `player.sav` is the hero as
//! a fixed record, and every carried item is a file of its own. The game packs them with PKWARE's
//! implode and inverts every other byte; Arx Libertatis uses deflate.
//! The layout and the rules for levels are from Arx Libertatis (GPL-3.0-or-later).

use super::fields::{Builder, Checksum, Kind};
use super::implode::{explode, implode};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::io::{Read, Write};

pub const KIND: &str = "Arx Fatalis save";
const VERSIONS: [u32; 3] = [0x1_0001, 0x2_0000, 0x2_0001];
/// No file in a save comes near this once unpacked.
const LIMIT: usize = 8 << 20;
/// The hero's record without quests, keys and map markers.
const PLAYER: usize = 144_584;
/// What the game writes at the start of every record.
const RECORD: f32 = 1.005;

/// One file of the save.
struct File {
    name: String,
    /// Where its table entry's numbers start: size, chunk count, kind, then size and offset.
    entry: usize,
    chunks: usize,
    packing: u32,
}

struct Save<'a> {
    d: &'a [u8],
    table: usize,
    old: bool,
    files: Vec<File>,
}

impl<'a> Save<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        let table = (u32_at(d, 0)? as usize).checked_add(4)?;
        let version = u32_at(d, table)?;
        let (count, old) = (u32_at(d, table + 4)? as usize, version == VERSIONS[0]);
        if !VERSIONS.contains(&version) || count > d.len() / 21 {
            return None;
        }
        let mut at = table + 8;
        let mut files = Vec::with_capacity(count);
        for _ in 0..count {
            let len = d.get(at..)?.iter().take(256).position(|&b| b == 0)?;
            let mut name: String = d[at..at + len].iter().map(|&b| (b as char).to_ascii_lowercase()).collect();
            if let Some(short) = name.strip_suffix(".sav") {
                name = short.to_string();
            }
            let entry = at + len + 1;
            let chunks = u32_at(d, entry + 4)? as usize;
            let chunks = if old { chunks.max(1) } else { chunks };
            let packing = if old { 1 } else { u32_at(d, entry + 8)? };
            at = entry.checked_add(12)?.checked_add(chunks.checked_mul(8)?)?;
            files.push(File { name, entry, chunks, packing });
        }
        (at == d.len()).then_some(Self { d, table, old, files })
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.files.iter().position(|f| f.name == name)
    }

    fn get(&self, i: usize) -> Option<Vec<u8>> {
        let f = self.files.get(i)?;
        let mut packed = vec![];
        for c in 0..f.chunks {
            let at = f.entry + 12 + c * 8;
            let (size, from) = (u32_at(self.d, at)? as usize, u32_at(self.d, at + 4)? as usize + 4);
            packed.extend(self.d.get(from..from.checked_add(size)?).filter(|_| from + size <= self.table)?);
            (packed.len() <= self.table).then_some(())?;
        }
        match f.packing {
            0 => Some(packed),
            1 => {
                packed.iter_mut().step_by(2).for_each(|b| *b = !*b);
                explode(&packed, LIMIT)
            }
            2 => {
                let mut out = vec![];
                flate2::read::ZlibDecoder::new(&packed[..]).take(LIMIT as u64 + 1).read_to_end(&mut out).ok()?;
                (out.len() <= LIMIT).then_some(out)
            }
            _ => None,
        }
    }

    /// The save with new contents for some files (each as long as before).
    fn with(&self, changed: &[(usize, &[u8])]) -> Option<Vec<u8>> {
        let mut body = self.d[..self.table].to_vec();
        let mut table = self.d[self.table..].to_vec();
        for &(i, new) in changed {
            let f = self.files.get(i)?;
            let packed = match f.packing {
                0 => new.to_vec(),
                1 => {
                    let mut p = implode(new);
                    p.iter_mut().step_by(2).for_each(|b| *b = !*b);
                    p
                }
                2 => {
                    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
                    z.write_all(new).ok()?;
                    z.finish().ok()?
                }
                _ => return None,
            };
            // Like the game: back where it was if it fits, at the end if not.
            let one = f.entry + 12;
            let (size, from) = (u32_at(self.d, one)? as usize, u32_at(self.d, one + 4)? as usize + 4);
            let from = if packed.len() <= size { from } else { body.len() };
            if from == body.len() {
                body.extend(&packed);
            } else {
                body.get_mut(from..from + packed.len())?.copy_from_slice(&packed);
            }
            let mut put = |at: usize, v: usize| -> Option<()> {
                let at = at - self.table;
                table.get_mut(at..at + 4)?.copy_from_slice(&u32::try_from(v).ok()?.to_le_bytes());
                Some(())
            };
            put(one, packed.len())?;
            put(one + 4, from - 4)?;
            if self.old {
                put(f.entry, packed.len())?;
            }
            // Further chunks are left empty.
            for c in 1..f.chunks {
                put(one + c * 8, 0)?;
            }
        }
        let start = u32::try_from(body.len() - 4).ok()?;
        body[..4].copy_from_slice(&start.to_le_bytes());
        body.extend(table);
        Some(body)
    }
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    u32_at(d, at).map(|v| v as i32)
}

fn f32_at(d: &[u8], at: usize) -> Option<f32> {
    u32_at(d, at).map(f32::from_bits)
}

fn word(d: &[u8], at: usize, len: usize) -> Option<String> {
    let d = d.get(at..at + len)?;
    let end = d.iter().position(|&b| b == 0)?;
    Some(d[..end].iter().map(|&b| (b as char).to_ascii_lowercase()).collect())
}

/// An item the hero carries or wears.
struct Item {
    file: usize,
    name: String,
    worn: bool,
    /// Where the price, a count and the stack are.
    stack: usize,
    data: Vec<u8>,
}

/// Where the part about items starts, after the timers and the variables of two scripts.
fn stack_at(d: &[u8]) -> Option<usize> {
    let timers = usize::try_from(i32_at(d, 448)?).ok()?;
    let mut at = 55_192usize.checked_add(timers.checked_mul(92)?)?;
    for _ in 0..2 {
        let vars = i32_at(d, at)?;
        at += 12;
        for _ in 0..vars {
            if matches!(u32_at(d, at)?, 1 | 2) {
                at = at.checked_add(f32_at(d, at + 4)? as usize)?;
            }
            at = at.checked_add(72)?;
        }
    }
    (d.len() >= at.checked_add(502)?).then_some(at)
}

fn item(save: &Save, id: &str, worn: bool) -> Option<Item> {
    let file = save.find(id)?;
    let data = save.get(file)?;
    // Kind 2 is an item.
    if u32_at(&data, 0)? != 2 || f32_at(&data, 8)? != RECORD {
        return None;
    }
    let stack = stack_at(&data)?;
    // `LONG_SWORD_0003`, and the spell of a scroll from `[system_spell_name_fireball]`.
    let plain = id.rsplit_once('_').map_or(id, |(n, _)| n);
    let spell = word(&data, 372, 64)?.trim_matches(['[', ']']).strip_prefix("system_spell_name_").map(str::to_string);
    let mut name = match spell {
        Some(s) if plain.starts_with("scroll") => format!("scroll: {s}"),
        _ => plain.to_string(),
    }
    .replace('_', " ");
    if let Some(better) = NAMES.iter().find(|n| n.0 == name) {
        name = better.1.to_string();
    }
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    Some(Item { file, name, worn, stack, data })
}

/// Better names for items whose file names read backwards ("food_apple") or are run together.
const NAMES: [(&str, &str); 40] = [
    ("amulet troll", "Troll amulet"),
    ("bottle blood", "Bottle of blood"),
    ("bottle empty", "Empty bottle"),
    ("bottle water", "Bottle of water"),
    ("bottle wine", "Bottle of wine"),
    ("bread half", "Half a loaf"),
    ("chest leather ac", "Leather armor"),
    ("food apple", "Apple"),
    ("food chicken", "Chicken"),
    ("food fish", "Raw fish"),
    ("food fish cooked", "Cooked fish"),
    ("food leek", "Leek"),
    ("food mushroom", "Mushroom"),
    ("helmet chain", "Chain helmet"),
    ("key base", "Key"),
    ("keyring full", "Keyring"),
    ("legging chain", "Chain leggings"),
    ("legging leather", "Leather leggings"),
    ("long sword ciprian", "Long sword (Ciprian)"),
    ("long sword jeweld", "Jeweled long sword"),
    ("pick axe", "Pickaxe"),
    ("pie uncooked", "Uncooked pie"),
    ("piece wood", "Piece of wood"),
    ("potion green", "Green potion"),
    ("potion invisible", "Invisibility potion"),
    ("potion life", "Life potion"),
    ("potion mana", "Mana potion"),
    ("potion purple", "Purple potion"),
    ("potion2begreen", "Green potion, unfinished"),
    ("potion2bepurple", "Purple potion, unfinished"),
    ("ribs mini", "Small ribs"),
    ("ring casting", "Ring of casting"),
    ("ring daarka", "Daarka ring"),
    ("ring regeneration", "Ring of regeneration"),
    ("rock akbaa", "Akbaa stone"),
    ("rock amikar", "Amikar stone"),
    ("scroll: dispell field", "Scroll: dispel field"),
    ("shield metal", "Metal shield"),
    ("snow drop", "Snowdrop"),
    ("waterlily", "Water lily"),
];

struct Hero {
    file: usize,
    data: Vec<u8>,
    items: Vec<Item>,
}

fn load(save: &Save) -> Option<Hero> {
    let file = save.find("player")?;
    let data = save.get(file)?;
    // The original game leaves the first number of this record at zero.
    if data.len() < PLAYER || ![0.0, RECORD].contains(&f32_at(&data, 0)?) {
        return None;
    }
    let mut ids: Vec<(String, bool)> = vec![];
    let worn = (0..12).map(|i| (91_372 + i * 64, true));
    for (at, worn) in worn.chain((0..144).map(|i| (684 + i * 64, false))) {
        let id = word(&data, at, 64)?;
        if !id.is_empty() && id != "none" && ids.iter().all(|x| x.0 != id) {
            ids.push((id, worn));
        }
    }
    let items = ids.iter().filter_map(|(id, worn)| item(save, id, *worn)).collect();
    Some(Hero { file, data, items })
}

/// The hero's record and then every item, one after the other.
fn joined(h: &Hero) -> Vec<u8> {
    let mut out = h.data.clone();
    h.items.iter().for_each(|i| out.extend(&i.data));
    out
}

fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    write(d, new).unwrap_or_default()
}

fn write(d: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let save = Save::new(d)?;
    let hero = load(&save)?;
    let mut changed = vec![];
    let mut at = 0;
    for (file, old) in std::iter::once((hero.file, &hero.data)).chain(hero.items.iter().map(|i| (i.file, &i.data))) {
        let part = new.get(at..at + old.len())?;
        at += old.len();
        if part != old {
            changed.push((file, part));
        }
    }
    if changed.is_empty() {
        return Some(d.to_vec());
    }
    save.with(&changed)
}

pub fn looks(d: &[u8]) -> bool {
    Save::new(d).is_some_and(|s| s.find("player").is_some() && s.find("globals").is_some())
}

/// The most one attribute can reach: 6, and all 16 points from the start and 10 from levels.
const MOST_ATTRIBUTE: i64 = 32;
/// The most one skill can reach: 18 points from the start and 15 for each of ten levels.
const MOST_SKILL: i64 = 168;
/// What level 10, the last, takes.
const MOST_XP: i64 = 178_000;
const ATTRIBUTES: [&str; 4] = ["Strength", "Dexterity", "Constitution", "Mental"];
const SKILLS: [&str; 9] = ["Stealth", "Technical", "Intuition", "Ethereal link", "Object knowledge", "Casting", "Projectile weapons", "Close combat", "Defense"];
const RUNES: [&str; 20] = [
    "Aam", "Nhi", "Mega", "Yok", "Taar", "Kaom", "Vitae", "Vista", "Stregum", "Morte", "Cosum", "Comunicatum", "Movis", "Tempus", "Folgora", "Spacium", "Tera", "Cetrius",
    "Rhaa", "Fridd",
];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let hero = Save::new(d).and_then(|s| load(&s)).ok_or("this save could not be read")?;
    let buf = joined(&hero);
    let mut b = Builder::new(&buf);
    let int = |at: usize| i64::from(i32_at(&buf, at).unwrap_or(0));
    let real = |at: usize| f32_at(&buf, at).unwrap_or(0.0) as i64;
    let level = int(92);
    b.info(&["Hero", "Level"], level);
    b.ranged(&["Hero", "Experience"], 112, Kind::I32, 0, MOST_XP.max(int(112)));
    b.ranged(&["Hero", "Gold"], 556, Kind::I32, 0, 9_999_999.max(int(556)));
    // The game works both limits out from these two attributes.
    b.ranged(&["Hero", "Life"], 76, Kind::F32, 1, real(24).saturating_mul(level.saturating_add(2)).max(real(76).saturating_add(1)));
    b.ranged(&["Hero", "Mana"], 84, Kind::F32, 0, real(28).saturating_mul(level.saturating_add(1)).max(real(84).saturating_add(1)));
    b.ranged(&["Hero", "Food"], 132, Kind::F32, 0, 100);
    if f32_at(&buf, 128).is_some_and(|p| p > 0.0) {
        b.ranged(&["Hero", "Poison"], 128, Kind::F32, 0, real(128).saturating_add(1));
    }
    b.ranged(&["Hero", "Attribute points"], 96, Kind::I16, 0, 26);
    b.ranged(&["Hero", "Skill points"], 98, Kind::I16, 0, MOST_SKILL);
    for (i, name) in ATTRIBUTES.iter().enumerate() {
        b.ranged(&["Attributes", name], 16 + i * 4, Kind::F32Int, 1, MOST_ATTRIBUTE.max(real(16 + i * 4)));
    }
    for (i, name) in SKILLS.iter().enumerate() {
        b.ranged(&["Skills", name], 32 + i * 4, Kind::F32Int, 0, MOST_SKILL.max(real(32 + i * 4)));
    }
    for (i, name) in RUNES.iter().enumerate() {
        b.tick(&["Runes", name, "Learned"], 120, Kind::U32, i as u32);
    }
    let mut used = Map::new();
    let mut at = hero.data.len();
    for i in &hero.items {
        let name = unique_key(&used, &i.name);
        used.insert(name.clone(), Value::Null);
        let group = if i.worn { "Worn" } else { "Bags" };
        let short = |o: usize| i64::from(i16::from_le_bytes([i.data[i.stack + o], i.data[i.stack + o + 1]]));
        let (count, most) = (short(6), short(10));
        // Things a quest needs come once.
        let quest = word(&i.data, 12, 256).is_some_and(|p| p.contains("quest_item"));
        if most > 1 && count >= 1 && !quest {
            b.ranged(&[group, &name, "Count"], at + i.stack + 6, Kind::I16, 1, most.max(count));
        } else {
            b.info(&[group, &name, "Count"], count);
        }
        let whole = f32_at(&i.data, 52_068).unwrap_or(0.0);
        if whole >= 1.0 && whole <= 1000.0 && whole.fract() == 0.0 {
            b.ranged(&[group, &name, "Condition"], at + 52_072, Kind::F32, 0, whole as i64);
            b.info(&[group, &name, "Best condition"], whole as i64);
        }
        at += i.data.len();
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(d: &mut [u8], at: usize, s: &str) {
        d[at..at + s.len()].copy_from_slice(s.as_bytes());
    }

    fn player() -> Vec<u8> {
        let mut d = vec![0; PLAYER + 80];
        d[..4].copy_from_slice(&RECORD.to_le_bytes());
        for i in 0..13 {
            d[16 + i * 4..20 + i * 4].copy_from_slice(&(10.0 + i as f32).to_le_bytes());
        }
        d[76..80].copy_from_slice(&30f32.to_le_bytes());
        d[92] = 3;
        d[112..116].copy_from_slice(&7000i32.to_le_bytes());
        d[120] = 0b101;
        d[132..136].copy_from_slice(&55.5f32.to_le_bytes());
        d[556] = 200;
        text(&mut d, 684, "SCROLL_GENERIC_0003");
        text(&mut d, 684 + 64, "BREAD_0001");
        text(&mut d, 684 + 128, "BREAD_0001");
        text(&mut d, 684 + 192, "BREAD_0002");
        text(&mut d, 91_372, "SWORD_0001");
        d
    }

    fn thing(path: &str, loc: &str, condition: f32, count: u8, most: u8) -> Vec<u8> {
        let mut d = vec![0; 55_192];
        d[0] = 2;
        d[8..12].copy_from_slice(&RECORD.to_le_bytes());
        text(&mut d, 12, path);
        text(&mut d, 372, loc);
        d[448] = 1;
        d[52_068..52_072].copy_from_slice(&80f32.to_le_bytes());
        d[52_072..52_076].copy_from_slice(&condition.to_le_bytes());
        d.extend([0; 92]);
        // One text of 5 bytes and one number, then a script without variables.
        d.extend([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let mut var = vec![2, 0, 0, 0];
        var.extend(5f32.to_le_bytes());
        var.extend([0; 64]);
        var.extend(b"text\0");
        var.extend([8, 0, 0, 0]);
        var.extend([0; 68]);
        d.extend(var);
        d.extend([0; 12]);
        d.extend([20, 0, 0, 0, 1, 0, count, 0, 0, 50, most, 0]);
        d.extend([0; 490]);
        d
    }

    fn save(version: u32) -> Vec<u8> {
        let files = [
            ("lvl001", vec![1; 700]),
            ("Globals", vec![2; 40]),
            ("player", player()),
            ("SWORD_0001", thing("ITEMS\\WEAPONS\\SWORD\\SWORD.teo", "[description_sword]", 12.5, 1, 1)),
            ("SCROLL_GENERIC_0003", thing("ITEMS\\MAGIC", "[system_spell_name_disarm_trap]", 80.0, 1, 1)),
            ("BREAD_0001", thing("ITEMS\\PROVISIONS", "[description_loafbread]", 80.0, 3, 10)),
            ("BREAD_0002", thing("ITEMS\\QUEST_ITEM", "[description_loafbread]", 80.0, 3, 10)),
        ];
        let old = version == VERSIONS[0];
        let (mut body, mut table) = (vec![0; 4], vec![]);
        table.extend(version.to_le_bytes());
        table.extend((files.len() as u32).to_le_bytes());
        for (name, data) in files {
            let packed = if old {
                let mut p = implode(&data);
                p.iter_mut().step_by(2).for_each(|b| *b = !*b);
                p
            } else {
                let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
                z.write_all(&data).unwrap();
                z.finish().unwrap()
            };
            table.extend(name.as_bytes());
            table.extend(if old { &b".sav\0"[..] } else { b"\0" });
            let size = if old { packed.len() } else { data.len() };
            for n in [size, usize::from(!old), if old { 0 } else { 2 }, packed.len(), body.len() - 4] {
                table.extend((n as u32).to_le_bytes());
            }
            body.extend(packed);
        }
        let start = (body.len() - 4) as u32;
        body[..4].copy_from_slice(&start.to_le_bytes());
        body.extend(table);
        body
    }

    #[test]
    fn both_kinds_of_save_take_edits() {
        for version in VERSIONS {
            let d = save(version);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let see = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
            assert_eq!(see(&doc, "/Attributes/Mental"), 13);
            assert_eq!(see(&doc, "/Runes/Mega/Learned"), true);
            assert_eq!(see(&doc, "/Runes/Nhi/Learned"), false);
            assert_eq!(see(&doc, "/Worn/Sword/Condition"), 12.5);
            assert_eq!(see(&doc, "/Bags/Scroll: disarm trap/Count"), 1);
            assert_eq!(see(&doc, "/Bags/Bread/Count"), 3);
            assert!(doc.editable.contains_key("/Bags/Bread/Count"));
            assert!(!doc.editable.contains_key("/Bags/Bread (2)/Count"), "{:?}", doc.view);
            for (p, v) in [("/Hero/Gold", 5000.into()), ("/Skills/Casting", 90.into()), ("/Runes/Nhi/Learned", true.into()), ("/Worn/Sword/Condition", 80.into()), ("/Bags/Bread/Count", 10.into())] {
                doc.set(p, v).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            for (p, v) in [("/Hero/Gold", Value::from(5000)), ("/Skills/Casting", 90.into()), ("/Runes/Nhi/Learned", true.into()), ("/Runes/Mega/Learned", true.into()), ("/Bags/Bread/Count", 10.into())] {
                assert_eq!(see(&again, p), v, "{p}");
            }
            assert_eq!(see(&again, "/Worn/Sword/Condition").as_f64(), Some(80.0));
            let (a, b) = (Save::new(&d).unwrap(), Save::new(&out).unwrap());
            for i in [0, 1, 4, 6] {
                assert_eq!(a.get(i), b.get(i));
            }
        }
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save(VERSIONS[0]);
        for n in [0, 3, 8, d.len() / 2, d.len() - 1] {
            assert!(!looks(&d[..n]));
            assert!(parse(&d[..n]).is_err());
        }
        assert!(!looks(&[0; 64]));
    }
}
