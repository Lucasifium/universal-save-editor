//! Final Fantasy X-2 HD Remaster (PC) `ffx2_NNN`. Layout facts from FFX2SaveEditor
//! (Meth962): gil at 0x7818 (the load screen's copy at 0x14), the three characters'
//! records at 0x8204 (0x80 bytes each: experience, next level, HP, MP, max HP, max MP,
//! one unused byte, then strength, defense, magic, magic defense, agility, accuracy,
//! evasion, luck and level). A CRC-16 (polynomial 0x1021, start and final XOR 0xFFFF, and
//! the game's own table, whose last entry is 0)
//! of 0x40..0x1626C, worked out with its own place zeroed, is stored at 0x16268 and 0x1A.
//!
//! The inventory: 256 item slots of (id, 0x20) at 0x7980 with their counts at 0x7B80,
//! 128 accessory slots of (id, 0x90) at 0x7CC0 with counts at 0x7DC0, the garment grids
//! as 64 bits at 0x7844 and one count per dressphere from 0x784D.
//!
//! Each character's AP per ability is a run of u16 from 0x8D70, 0x6A0 bytes apart. A mastered
//! ability holds exactly its AP cost.
//!
//! The PlayStation 2 games: International + Last Mission and the European release have the same
//! layout in 0x16270 bytes, all of them summed. The American release is 0xD428 bytes, with the
//! sum at 0xD424, the bags 0x10 bytes earlier, records of 0x70 bytes from 0x81F4 without a level
//! (it follows from the experience) and the AP from 0x8BF0.

use super::ffx2_tables::{ABILITIES, ACCESSORIES, DRESSPHERES, GARMENT_GRIDS, ITEMS};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const GIL: usize = 0x7818;
const GRIDS: usize = 0x7844;
const DRESS: usize = 0x784D;
const AP_LEN: usize = 0x6A0;

/// Dresspheres the American release doesn't have.
const LATER: [&str; 2] = ["Psychic", "Festivalist"];

struct Layout {
    /// Where the sum is, and the end of what it covers.
    crc: usize,
    end: usize,
    chars: usize,
    char_len: usize,
    ap: usize,
    /// How much earlier than on PC the bags start.
    bags: usize,
    /// The American release: no level in the records and two dresspheres fewer.
    first: bool,
}

const PC: Layout = Layout { crc: 0x16268, end: 0x1626C, chars: 0x8204, char_len: 0x80, ap: 0x8D70, bags: 0, first: false };
const PS2: Layout = Layout { end: PS2_LEN, ..PC };
const PS2_US: Layout = Layout { crc: 0xD424, end: PS2_US_LEN, chars: 0x81F4, char_len: 0x70, ap: 0x8BF0, bags: 0x10, first: true };
const PS2_LEN: usize = 0x16270;
const PS2_US_LEN: usize = 0xD428;

fn layout(d: &[u8]) -> Option<&'static Layout> {
    let fits = |l: &Layout| {
        let s = stored(d, l);
        (s == sum(d, l, 2) || s == sum(d, l, 4)) && d[0x1A..0x1C] == s.to_le_bytes()
    };
    let l = match d.len() {
        PS2_US_LEN => &PS2_US,
        PS2_LEN if fits(&PS2) => &PS2,
        0x1626C..0x40000 => &PC,
        _ => return None,
    };
    fits(l).then_some(l)
}

/// (panel, names, first slot, marker byte of a filled slot, first count, slots)
const BAGS: [(&str, &[&str], usize, u8, usize, usize); 2] =
    [("Items", &ITEMS, 0x7980, 0x20, 0x7B80, 256), ("Accessories", &ACCESSORIES, 0x7CC0, 0x90, 0x7DC0, 128)];

pub(super) fn crc16(d: &[u8]) -> u16 {
    static TABLE: std::sync::OnceLock<[u16; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u16; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = (i as u16) << 8;
            for _ in 0..8 {
                c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
            }
            *e = c;
        }
        // The game's table has 0 as its last entry (0x1EF0 in the standard one).
        t[255] = 0;
        t
    });
    d.iter().fold(0xFFFF, |c, &b| t[((c >> 8) as u8 ^ b) as usize] ^ (c << 8)) ^ 0xFFFF
}

/// The checksum with `zero` bytes of its own place cleared.
fn sum(d: &[u8], l: &Layout, zero: usize) -> u16 {
    let mut v = d[0x40..l.end].to_vec();
    v[l.crc - 0x40..][..zero].fill(0);
    crc16(&v)
}

fn stored(d: &[u8], l: &Layout) -> u16 {
    u16::from_le_bytes([d[l.crc], d[l.crc + 1]])
}

pub fn looks(d: &[u8]) -> bool {
    layout(d).is_some()
}

fn fix(out: &mut [u8], l: &Layout) {
    // As the game's own editor does: clear the whole 32-bit place, then store the 16-bit sum.
    out[l.crc..l.crc + 4].fill(0);
    let s = sum(out, l, 4).to_le_bytes();
    out[l.crc..l.crc + 2].copy_from_slice(&s);
    out[0x1A..0x1C].copy_from_slice(&s);
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = layout(d).ok_or(problem!(OtherFile, "not a Final Fantasy X-2 save"))?;
    let mut b = Builder::new(d);
    b.ranged(&["Gullwings", "Gil"], GIL, Kind::I32, 0, 9_999_999);
    b.mirror(&["Gullwings", "Gil"], 0x14);
    for (c, who) in ["Yuna", "Rikku", "Paine"].into_iter().enumerate() {
        let r = l.chars + l.char_len * c;
        let mut f = |k: &str, off: usize, kind: Kind, lo: i64, hi: i64| {
            b.ranged(&["Party", who, k], r + off, kind, lo, hi);
        };
        if !l.first {
            f("Level", 33, Kind::U8, 1, 99);
        }
        f("Experience", 0, Kind::U32, 0, 99_999_999);
        f("HP", 8, Kind::U32, 0, 99_999);
        f("Max HP", 16, Kind::U32, 1, 99_999);
        f("MP", 12, Kind::U32, 0, 9_999);
        f("Max MP", 20, Kind::U32, 0, 9_999);
        for (i, s) in ["Strength", "Defense", "Magic", "Magic defense", "Agility", "Accuracy", "Evasion", "Luck"].into_iter().enumerate() {
            f(s, 25 + i, Kind::U8, 0, 255);
        }
        let learns = |a: &&(&str, u8, &[_])| (a.1 == 0 || usize::from(a.1) == c + 1) && !(l.first && LATER.contains(&a.0));
        for (dress, _, list) in ABILITIES.iter().filter(learns) {
            for (off, name, cost) in *list {
                let at = l.ap + AP_LEN * c + off;
                // A save that somehow holds more than the cost keeps what it has.
                let held = i64::from(u16::from_le_bytes([d[at], d[at + 1]]));
                b.ranged(&["Abilities", who, dress, name], at, Kind::U16, 0, held.max(i64::from(*cost)));
            }
        }
    }
    for (group, names, slots, marker, counts, n) in BAGS {
        let (slots, counts) = (slots - l.bags, counts - l.bags);
        let mut seen = std::collections::HashSet::new();
        for i in 0..n {
            let (id, mark) = (d[slots + 2 * i] as usize, d[slots + 2 * i + 1]);
            if mark == marker && id < names.len() && d[counts + i] > 0 && seen.insert(id) {
                b.ranged(&[group, names[id]], counts + i, Kind::U8, 1, 99);
            }
        }
    }
    for (i, name) in DRESSPHERES.into_iter().filter(|s| !(l.first && LATER.contains(&s.1))) {
        // One already held may be worn, so it can't be taken away.
        let lowest = i64::from(d[DRESS + i] > 0);
        b.ranged(&["Dresspheres", name], DRESS + i, Kind::U8, lowest, 99);
    }
    for (i, name) in GARMENT_GRIDS.iter().enumerate() {
        b.bits(&["Garment grids", name], GRIDS + i / 8, Kind::U8, (i % 8) as u32, 1, 0, 0, 1);
    }
    let seal: fn(&mut Vec<u8>) = match l.end {
        PS2_US_LEN => |o| fix(o, &PS2_US),
        PS2_LEN => |o| fix(o, &PS2),
        _ => |o| fix(o, &PC),
    };
    Ok(b.finish("Final Fantasy X-2 save", Checksum::Custom(seal)).with_note(
        crate::i18n::tx("Gil, items, accessories, dresspheres, garment grids and Yuna, Rikku and Paine's level, experience, HP/MP, base stats and abilities."),
    ))
}

// ------------------------------------------------------------------ Final Fantasy X

/// Final Fantasy X (PC) `ffx_NNN`: the same CRC, over 0x40..0x64F8, stored at 0x64F4 and 0x1A.
/// Gil at 0x3D88 (copy at 0x14), and 18 character records of 0x94 bytes from 0x5610 (HP, MP,
/// max HP and max MP at +0x18..+0x27; the eight stats as the Sphere Grid has raised them, from
/// +0x2B).
mod ffx {
    pub const CRC_AT: usize = 0x64F4;
    pub const LEN: usize = 0x6900;
    pub const GIL: usize = 0x3D88;
    pub const CHARS: usize = 0x5610;
    pub const NAMES: [&str; 18] = [
        "Tidus", "Yuna", "Auron", "Kimahri", "Wakka", "Lulu", "Rikku", "Seymour", "Valefor", "Ifrit", "Ixion", "Shiva", "Bahamut", "Anima",
        "Yojimbo", "Cindy", "Sandy", "Mindy",
    ];
    pub const MODES: [&str; 20] = [
        "Warrior", "Comrade", "Stoic", "Healer", "Tactician", "Victim", "Dancer", "Avenger", "Slayer", "Hero", "Rook", "Victor", "Coward",
        "Ally", "Sufferer", "Daredevil", "Loner", "(unused 17)", "(unused 18)", "Aeons only",
    ];
    pub const ITEM_SLOTS: usize = 112;
    pub const ITEM_IDS: usize = 0x3F0C;
    pub const ITEM_COUNTS: usize = 0x410C;
    pub const KEY_ITEMS: usize = 0x44CC;
    pub const MONSTERS: usize = 0x424C;
    /// Weapons and armor: 200 records of 22 bytes, laid out as the community's save notes
    /// say. +0 name (u16, 0x5000 and up), +2 in use, +3 a mark for story pieces, +4 whose
    /// it is, +5 weapon or armor, +6 who wears it (0xFF nobody), +8 how it hits, +11
    /// ability slots, +12 the look (u16), +14 four abilities (u16).
    pub const GEAR: usize = 0x44DC;
    pub const GEAR_SLOTS: usize = 200;
    pub const GEAR_LEN: usize = 22;
    /// The plain weapon's and armor's look (the low byte) for each of the seven party members.
    pub const LOOKS: [[u8; 2]; 7] = [[0x02, 0x42], [0x0B, 0x47], [0x15, 0x4C], [0x1F, 0x50], [0x29, 0x55], [0x33, 0x5A], [0x3D, 0x5F]];
    /// "No ability" in one of the four places.
    pub const NO_ABILITY: u64 = 0xFF;
    /// Rows of the names table that start with `tag` (tab-separated; see data/ffx.txt).
    pub fn table(tag: char) -> impl Iterator<Item = Vec<&'static str>> {
        crate::packed_text!("fmt/data/ffx.txt").lines().filter(move |l| l.starts_with(tag)).map(|l| l.split('\t').collect())
    }
}

fn ffx_sum(d: &[u8]) -> u16 {
    let mut v = d[0x40..ffx::CRC_AT + 4].to_vec();
    v[ffx::CRC_AT - 0x40..ffx::CRC_AT - 0x40 + 2].fill(0);
    crc16(&v)
}

pub fn looks_ffx(d: &[u8]) -> bool {
    (ffx::CRC_AT + 4..=ffx::LEN).contains(&d.len()) && {
        let s = u16::from_le_bytes([d[ffx::CRC_AT], d[ffx::CRC_AT + 1]]);
        s == ffx_sum(d) && d[0x1A..0x1C] == s.to_le_bytes() || first_release(d)
    }
}

/// The first Japanese release leaves both sums at 0. Its load screen still repeats the gil.
fn first_release(d: &[u8]) -> bool {
    let zero = |at: usize, n: usize| d[at..at + n].iter().all(|&b| b == 0);
    d.len() == ffx::CRC_AT + 4
        && d.starts_with(&[1, 0, 0, 0])
        && d[7..12] == [0xFF; 5]
        && zero(ffx::CRC_AT, 4)
        && zero(0x1A, 2)
        && d[0x14..0x18] == d[ffx::GIL..ffx::GIL + 4]
}

fn fix_ffx(out: &mut Vec<u8>) {
    if first_release(out) {
        return;
    }
    let s = ffx_sum(out).to_le_bytes();
    out[ffx::CRC_AT..ffx::CRC_AT + 2].copy_from_slice(&s);
    out[0x1A..0x1C].copy_from_slice(&s);
}

/// The party's weapons and armor with their ability slots, and a plain piece to add for each.
fn ffx_gear(b: &mut Builder, d: &[u8]) {
    let names: Vec<Vec<&str>> = ffx::table('E').collect();
    let abilities = |armor: bool| {
        let not = if armor { "W" } else { "A" };
        let mut v = vec![("Empty".to_string(), ffx::NO_ABILITY)];
        v.extend(ffx::table('U').filter(|l| l[3] != not).map(|l| (l[2].to_string(), 0x8000 + l[1].parse::<u64>().unwrap_or(0))));
        v.sort_by(|a, b| (a.1 != ffx::NO_ABILITY, &a.0).cmp(&(b.1 != ffx::NO_ABILITY, &b.0)));
        super::fields::Choices::new(&v)
    };
    let abilities = [abilities(false), abilities(true)];
    let mut free = 0;
    for i in 0..ffx::GEAR_SLOTS {
        let at = ffx::GEAR + ffx::GEAR_LEN * i;
        let r = &d[at..at + ffx::GEAR_LEN];
        if r[2] & 1 == 0 {
            free += 1;
            continue;
        }
        let (who, armor) = (usize::from(r[4]), usize::from(r[5]));
        // Seymour's and the aeons' own gear is left alone.
        if who >= 7 || armor > 1 {
            continue;
        }
        let group = ["Weapons", "Armor"][armor];
        let named = names.iter().find(|l| r[1] == 0x50 && l[1] == r[0].to_string()).map_or("-", |l| l[2 + who]);
        // Always with its place in the list, so that a new piece never renames the others.
        let name = format!("{:03} {named}", i + 1);
        let mut path = ["Equipment", ffx::NAMES[who], group, &name, "Slots"];
        b.ranged(&path, at + 11, Kind::U8, 0, 4);
        path[4] = "Worn";
        b.info(&path, usize::from(r[6]) == who);
        for (n, key) in ["Ability 1", "Ability 2", "Ability 3", "Ability 4"].into_iter().enumerate() {
            path[4] = key;
            if b.pick_from(&path, at + 14 + 2 * n, Kind::U16, &abilities[armor]).is_none() {
                b.info(&path, format!("{:04X}", u16::from_le_bytes([r[14 + 2 * n], r[15 + 2 * n]])));
            }
        }
    }
    if free > 0 {
        for (who, name) in ffx::NAMES.iter().enumerate().take(7).filter(|(c, _)| d[ffx::CHARS + 0x94 * c + 0x20..][..4] != [0; 4]) {
            for (armor, kind) in ["Weapon", "Armor"].into_iter().enumerate() {
                b.option(&["Add equipment", name, kind], vec!["Don't add".into(), "Add".into()], format!("{who} {armor}"));
            }
        }
    }
}

/// Adds the plain weapons and armor asked for, with four free slots and worn by nobody.
fn add_ffx_gear(out: &mut Vec<u8>, chosen: &[(std::sync::Arc<str>, String)]) -> Result<(), String> {
    for (tag, _) in chosen.iter().filter(|c| c.1 == "Add") {
        let (who, armor) = tag.split_once(' ').and_then(|(w, a)| Some((w.parse::<usize>().ok()?, a.parse::<usize>().ok()?))).ok_or(problem!(Lost))?;
        let at = (0..ffx::GEAR_SLOTS).map(|i| ffx::GEAR + ffx::GEAR_LEN * i).find(|at| out[at + 2] & 1 == 0).ok_or("All 200 places for weapons and armor are taken. Sell something in the game first.")?;
        let name = [0x46, 0x9D][armor];
        let r = [name, 0x50, 1, 0, who as u8, armor as u8, 0xFF, 0, 1, 16, 3, 4, ffx::LOOKS[who][armor], 0x40, 0xFF, 0, 0xFF, 0, 0xFF, 0, 0xFF, 0];
        out[at..at + ffx::GEAR_LEN].copy_from_slice(&r);
    }
    Ok(())
}

pub fn parse_ffx(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks_ffx(d) {
        return Err(problem!(OtherFile, "not a Final Fantasy X save").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Gil"], ffx::GIL, Kind::I32, 0, 999_999_999);
    b.mirror(&["Party", "Gil"], 0x14);
    for (c, who) in ffx::NAMES.into_iter().enumerate() {
        let r = ffx::CHARS + 0x94 * c;
        let max_hp = u32::from_le_bytes(d[r + 0x20..r + 0x24].try_into().unwrap());
        if max_hp == 0 {
            continue;
        }
        let group = if c < 8 { "Characters" } else { "Aeons" };
        let mut f = |k: &str, off: usize, kind: Kind, lo: i64, hi: i64| {
            b.ranged(&[group, who, k], r + off, kind, lo, hi);
        };
        f("HP", 0x18, Kind::U32, 0, 99_999);
        f("MP", 0x1C, Kind::U32, 0, 9_999);
        f("Max HP", 0x20, Kind::U32, 1, 99_999);
        f("Max MP", 0x24, Kind::U32, 0, 9_999);
        for (i, s) in ["Strength", "Defense", "Magic", "Magic defense", "Agility", "Luck", "Evasion", "Accuracy"].into_iter().enumerate() {
            f(s, 0x2B + i, Kind::U8, 0, 255);
        }
        // A character's starting values, which the Sphere Grid adds to; an aeon's bonuses on top of
        // its own growth, 0 until it has been given any. The totals above are made from them.
        f("Base max HP", 0x0, Kind::U32, i64::from(c < 8), 99_999);
        f("Base max MP", 0x4, Kind::U32, 0, 9_999);
        for (i, s) in ["Strength", "Defense", "Magic", "Magic defense", "Agility", "Luck", "Evasion", "Accuracy"].into_iter().enumerate() {
            f(&format!("Base {}", s.to_lowercase()), 0x8 + i, Kind::U8, 0, 255);
        }
        f("Overdrive gauge", 0x35, Kind::U8, 0, if c < 8 { 100 } else { 20 });
        if c < 8 {
            f("AP", 0x14, Kind::U32, 0, 99_999_999);
            f("Sphere levels", 0x37, Kind::U8, 0, 99);
            b.named(&[group, who, "Overdrive mode"], r + 0x34, Kind::U8, &ffx::MODES);
            for (i, m) in ffx::MODES.iter().enumerate().take(17) {
                b.bits(&["Overdrive modes", who, m], r + 0x84 + i / 8, Kind::U8, (i % 8) as u32, 1, 0, 0, 1);
            }
        }
        for l in ffx::table('A') {
            let (i, aeon_excluded) = (l[1].parse::<usize>().unwrap_or(0), l[4] == "1");
            if c >= 8 && aeon_excluded {
                continue;
            }
            b.bits(&["Abilities", who, l[2], l[3]], r + 0x3A + i / 8, Kind::U8, (i % 8) as u32, 1, 0, 0, 1);
        }
    }
    for l in ffx::table('O') {
        let (at, bit, c) = (l[1].parse::<usize>().unwrap_or(0), l[2].parse::<u32>().unwrap_or(0), l[3].parse::<usize>().unwrap_or(0));
        b.bits(&["Overdrives", ffx::NAMES[c], l[4]], at, Kind::U8, bit, 1, 0, 0, 1);
    }
    let mut items: Vec<(String, u64)> = vec![("(empty)".into(), 0xFF)];
    items.extend(ffx::table('I').map(|l| (l[3].to_string(), l[1].parse::<u64>().unwrap_or(0))));
    for i in 0..ffx::ITEM_SLOTS {
        let slot = format!("Slot {:03}", i + 1);
        b.pick(&["Items", &slot, "Item"], ffx::ITEM_IDS + 2 * i, Kind::U16, &items);
        b.ranged(&["Items", &slot, "Count"], ffx::ITEM_COUNTS + i, Kind::U8, 0, 99);
    }
    ffx_gear(&mut b, d);
    for l in ffx::table('K') {
        let i = l[1].parse::<usize>().unwrap_or(0);
        // The Al Bhed primers are counted in two more places, so they are left alone.
        if (4..30).contains(&i) {
            continue;
        }
        b.bits(&["Key items", l[2]], ffx::KEY_ITEMS + i / 8, Kind::U8, (i % 8) as u32, 1, 0, 0, 1);
    }
    for l in ffx::table('M') {
        let i = l[1].parse::<usize>().unwrap_or(0);
        b.ranged(&["Monster Arena", l[2], l[3]], ffx::MONSTERS + i, Kind::U8, 0, l[4].parse().unwrap_or(10));
    }
    Ok(b.finish_with("Final Fantasy X save", Checksum::Custom(fix_ffx), Some(add_ffx_gear)).with_note(
        crate::i18n::tx("Gil, items, key items, every character's and aeon's HP, MP, stats, abilities and overdrives, and the Monster Arena captures."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_the_standard_check() {
        // CRC-16/GENIBUS check value (these bytes never reach the table's last entry).
        assert_eq!(crc16(b"123456789"), 0xD64E);
    }

    #[test]
    fn edit_and_checksum() {
        let mut d = vec![0u8; PC.crc + 0x100];
        d[GIL..GIL + 4].copy_from_slice(&1500i32.to_le_bytes());
        d[PC.chars + 33] = 7;
        fix(&mut d, &PC);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Gullwings/Gil").unwrap(), 1500);
        assert_eq!(doc.view.pointer("/Party/Yuna/Level").unwrap(), 7);
        doc.set("/Gullwings/Gil", serde_json::Value::from(250000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out), "the checksum was updated");
        assert_eq!(i32::from_le_bytes(out[0x14..0x18].try_into().unwrap()), 250000);
        assert_eq!(i32::from_le_bytes(out[GIL..GIL + 4].try_into().unwrap()), 250000);
    }

    #[test]
    fn playstation_2_layouts() {
        for l in [&PS2, &PS2_US] {
            let mut d = vec![0u8; l.end];
            d[l.chars + l.char_len + 8] = 200;
            d[0x7980 - l.bags..][..2].copy_from_slice(&[4, 0x20]);
            d[0x7B80 - l.bags] = 5;
            d[l.ap + 0x66] = 7;
            fix(&mut d, l);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Party/Rikku/HP").unwrap(), 200);
            assert_eq!(doc.view.pointer("/Party/Rikku/Level").is_some(), !l.first);
            assert_eq!(doc.view.pointer("/Dresspheres/Psychic").is_some(), !l.first);
            assert_eq!(doc.view.pointer("/Abilities/Paine/Psychic").is_some(), !l.first);
            assert_eq!(doc.view.pointer("/Abilities/Yuna/Gunner/Potshot").unwrap(), 7);
            doc.set("/Items/Ether", serde_json::Value::from(50)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            assert_eq!(out[0x7B80 - l.bags], 50);
        }
    }

    #[test]
    fn inventory_edits_only_what_is_held() {
        let mut d = vec![0u8; PC.crc + 0x100];
        // Slot 3 holds 5 Ethers (id 4); slot 0 is empty; accessory slot 1 holds a Ribbon.
        d[0x7980 + 6..0x7980 + 8].copy_from_slice(&[4, 0x20]);
        d[0x7B80 + 3] = 5;
        d[0x7CC0 + 2..0x7CC0 + 4].copy_from_slice(&[86, 0x90]);
        d[0x7DC0 + 1] = 1;
        d[GRIDS] = 0b1;
        fix(&mut d, &PC);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Items").unwrap().as_object().unwrap().len(), 1);
        assert_eq!(doc.view.pointer("/Accessories/Ribbon").unwrap(), 1);
        assert_eq!(doc.view.pointer("/Garment grids/First Steps").unwrap(), 1);
        assert!(doc.set("/Items/Ether", serde_json::Value::from(100)).is_err());
        doc.set("/Items/Ether", serde_json::Value::from(99)).unwrap();
        doc.set("/Dresspheres/Festivalist", serde_json::Value::from(1)).unwrap();
        doc.set("/Garment grids/Vanguard", serde_json::Value::from(1)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(out[0x7B80 + 3], 99);
        assert_eq!(out[DRESS + 28], 1);
        assert_eq!(out[GRIDS], 0b11);
    }

    #[test]
    fn ability_points_stop_at_the_cost() {
        let mut d = vec![0u8; PC.crc + 0x100];
        d[PC.ap + AP_LEN + 0x66] = 7;
        fix(&mut d, &PC);
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view.pointer("/Abilities/Rikku/Gunner/Potshot").unwrap(), 7);
        assert!(t.set("/Abilities/Rikku/Gunner/Potshot", 21.into()).is_err());
        t.set("/Abilities/Rikku/Gunner/Potshot", 20.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(out[PC.ap + AP_LEN + 0x66], 20);
        // The special dresspheres belong to one character each, and no two abilities share a place.
        let abilities = t.view["Abilities"].as_object().unwrap();
        assert!(abilities["Yuna"].get("Festivalist").is_some());
        for c in 1..4 {
            let mut at: Vec<usize> = ABILITIES.iter().filter(|a| a.1 == 0 || a.1 == c).flat_map(|a| a.2.iter().map(|x| x.0)).collect();
            let n = at.len();
            at.sort_unstable();
            at.dedup();
            assert_eq!(at.len(), n);
            assert!(at.iter().all(|x| x % 2 == 0 && *x < AP_LEN));
        }
    }

    #[test]
    #[ignore = "needs saves in USE_FFX2_SAVES"]
    fn real_ffx2_abilities() {
        for f in std::fs::read_dir(std::env::var("USE_FFX2_SAVES").unwrap()).unwrap() {
            let d = std::fs::read(f.unwrap().path()).unwrap();
            let mut t = parse(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            let (mut n, mut started, mut full, mut over) = (0, 0, 0, vec![]);
            for (c, who) in ["Yuna", "Rikku", "Paine"].into_iter().enumerate() {
                for (dress, _, list) in ABILITIES.iter().filter(|a| a.1 == 0 || usize::from(a.1) == c + 1) {
                    for (_, name, cost) in *list {
                        let p = format!("/Abilities/{who}/{dress}/{}", crate::json_view::pointer_escape(name));
                        let v = t.view.pointer(&p).unwrap().as_u64().unwrap();
                        n += 1;
                        started += usize::from(v > 0);
                        full += usize::from(v == u64::from(*cost));
                        if v > u64::from(*cost) {
                            over.push((p.clone(), v, *cost));
                        } else {
                            t.set(&p, (*cost).into()).unwrap();
                        }
                    }
                }
            }
            let out = t.to_bytes().unwrap();
            assert_eq!(*parse(&out).unwrap().view, *t.view);
            println!("{n} abilities, {started} started, {full} full, over the cost: {over:?}");
        }
    }

    #[test]
    fn ffx_gear_takes_abilities_and_new_pieces() {
        let mut d = vec![0u8; ffx::LEN];
        for c in 0..7 {
            d[ffx::CHARS + 0x94 * c + 0x20] = 100;
        }
        let rec = |i: usize| ffx::GEAR + ffx::GEAR_LEN * i;
        d[rec(0)..rec(1)].copy_from_slice(&[0x37, 0x50, 1, 0, 3, 0, 3, 0, 1, 16, 3, 2, 0x1F, 0x40, 0, 0x80, 0x0B, 0x80, 0xFF, 0, 0xFF, 0]);
        d[rec(1)..rec(2)].copy_from_slice(&[0, 0, 1, 7, 8, 0, 8, 0, 1, 16, 3, 4, 0, 0, 0x7B, 0x80, 0xFF, 0, 0xFF, 0, 0xFF, 0]);
        fix_ffx(&mut d);
        let mut t = parse_ffx(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        let spear = t.view.pointer("/Equipment/Kimahri/Weapons").unwrap().as_object().unwrap().keys().next().unwrap().clone();
        let at = |k: &str| format!("/Equipment/Kimahri/Weapons/{spear}/{k}");
        assert_eq!(t.view.pointer(&at("Ability 1")).unwrap(), "Sensor");
        assert!(t.set(&at("Ability 3"), "Ribbon".into()).is_err(), "armor only");
        t.set(&at("Ability 3"), "Break Damage Limit".into()).unwrap();
        t.set(&at("Slots"), 3.into()).unwrap();
        t.set("/Add equipment/Rikku/Armor", "Add".into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks_ffx(&out));
        assert_eq!(&out[rec(0) + 11..rec(1)], &[3, 0x1F, 0x40, 0, 0x80, 0x0B, 0x80, 0x19, 0x80, 0xFF, 0]);
        assert_eq!(out[rec(1)..rec(2)], d[rec(1)..rec(2)]);
        let mut back = parse_ffx(&out).unwrap();
        // A second one goes in the first free place and leaves the first one's row as it was.
        back.set("/Equipment/Rikku/Armor/003 Targe/Ability 1", "Ribbon".into()).unwrap();
        let mut out = back.to_bytes().unwrap();
        out.copy_within(rec(2)..rec(3), rec(5));
        out[rec(2)..rec(3)].copy_from_slice(&d[rec(2)..rec(3)]);
        fix_ffx(&mut out);
        let mut two = parse_ffx(&out).unwrap();
        two.set("/Add equipment/Rikku/Armor", "Add".into()).unwrap();
        let two = parse_ffx(&two.to_bytes().unwrap()).unwrap();
        assert_eq!(two.view.pointer("/Equipment/Rikku/Armor/006 Targe/Ability 1").unwrap(), "Ribbon");
        assert_eq!(two.view.pointer("/Equipment/Rikku/Armor/003 Targe/Ability 1").unwrap(), "Empty");
        let back = parse_ffx(&parse_ffx(&d).map(|mut t| { t.set("/Add equipment/Rikku/Armor", "Add".into()).unwrap(); t.to_bytes().unwrap() }).unwrap()).unwrap();
        assert_eq!(back.view.pointer("/Equipment/Rikku/Armor/003 Targe/Slots").unwrap(), 4);
        // Every name row covers the seven party members and every ability has a kind.
        assert!(ffx::table('E').all(|l| l.len() == 9) && ffx::table('U').all(|l| l.len() == 4));
    }

    #[test]
    #[ignore = "needs saves in USE_FFX_SAVES"]
    fn real_ffx_gear() {
        for f in std::fs::read_dir(std::env::var("USE_FFX_SAVES").unwrap()).unwrap() {
            let d = std::fs::read(f.unwrap().path()).unwrap();
            let mut t = parse_ffx(&d).unwrap();
            assert_eq!(t.to_bytes().unwrap(), d);
            let (mut n, mut odd) = (0, 0);
            for (who, kinds) in t.view["Equipment"].as_object().unwrap().clone() {
                for (kind, pieces) in kinds.as_object().unwrap() {
                    for name in pieces.as_object().unwrap().keys() {
                        let p = format!("/Equipment/{who}/{kind}/{}", crate::json_view::pointer_escape(name));
                        n += 1;
                        odd += usize::from(name.ends_with('-')) + (1..5).filter(|i| !t.editable.contains_key(&format!("{p}/Ability {i}"))).count();
                        t.set(&format!("{p}/Ability 4"), if kind == "Armor" { "Ribbon" } else { "Break Damage Limit" }.into()).unwrap();
                        t.set(&format!("{p}/Slots"), 4.into()).unwrap();
                    }
                }
            }
            let out = t.to_bytes().unwrap();
            assert_eq!(*parse_ffx(&out).unwrap().view, *t.view);
            println!("{n} pieces, {odd} not understood, {} bytes changed", d.iter().zip(&out).filter(|(a, b)| a != b).count());
        }
    }

    #[test]
    fn ps2_memory_card_file_is_shorter_but_reads() {
        // A PS2 memory card keeps the file without the PC version's padding (0x64F8 bytes).
        let mut d = vec![0u8; ffx::CRC_AT + 4];
        d[ffx::GIL..ffx::GIL + 4].copy_from_slice(&1234i32.to_le_bytes());
        fix_ffx(&mut d);
        assert!(looks_ffx(&d));
        let mut doc = parse_ffx(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Party/Gil").unwrap(), 1234);
        doc.set("/Party/Gil", serde_json::Value::from(99)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_ffx(&out));
        assert_eq!(out.len(), d.len());
        d[ffx::GIL] ^= 1;
        assert!(!looks_ffx(&d), "a changed byte breaks the check");
    }

    #[test]
    fn the_first_japanese_release_keeps_empty_sums() {
        let mut d = vec![0u8; ffx::CRC_AT + 4];
        d[0] = 1;
        d[7..12].fill(0xFF);
        for at in [0x14, ffx::GIL] {
            d[at..at + 4].copy_from_slice(&300u32.to_le_bytes());
        }
        assert!(looks_ffx(&d));
        let mut doc = parse_ffx(&d).unwrap();
        doc.set("/Party/Gil", 99.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_ffx(&out));
        assert_eq!((&out[0x1A..0x1C], &out[ffx::CRC_AT..]), (&[0u8; 2][..], &[0u8; 4][..]));
    }
}
