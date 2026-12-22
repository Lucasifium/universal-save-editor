//! Darksiders saves. The 2010 game keeps one `.dsav` file per slot; the Warmastered Edition keeps
//! eleven of the same in one file with a CRC-32. A save starts with what the load menu shows, then
//! holds the player as a zlib stream of named properties, then the worlds.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::{unique_key, TreeDoc};
use flate2::{write::ZlibEncoder, Compression, Decompress, FlushDecompress, Status};
use serde_json::{Map, Value};
use std::io::Write;
use std::rc::Rc;

pub const KIND: &str = "Darksiders save";
const MAGIC: &[u8] = b"DSAV\0\x05\0\0\0";
const PACK_NAME: &[u8] = b"Darksiders Warfinitive Edition";
const PACK_SIZE: usize = 0x11_4AC8;
const PACK_SUM: usize = 0x84;
const FIRST_SLOT: usize = 655;
const SLOT_SIZE: usize = 0x1_9200;
const SLOTS: usize = 11;

/// The menu's part, up to the "BOD" mark, and the player's part up to the packed bytes.
const MENU: usize = 37;
const HEAD: usize = MENU + 20;
const MOST_BYTES: usize = 16 << 20;

const MOST_SOULS: i64 = 9_999_999;
const PER_HEALTH_STONE: usize = 100;
const PER_WRATH_STONE: usize = 50;
const DIFFICULTIES: [&str; 3] = ["Easy", "Normal", "Apocalyptic"];
/// What a weapon and a wrath power reach in finished public saves.
const MOST_WEAPON: i64 = 5;
const MOST_POWER: i64 = 4;
const WEAPONS: [(&str, &str); 4] = [("warsword", "Chaoseater"), ("harvester", "Scythe"), ("hellraiser", "Hellraiser"), ("weapon_gauntlets", "Tremor Gauntlet")];
const POWERS: [(&str, &str); 4] = [("wrath_bladegeyser", "Blade Geyser"), ("wrath_stoneskin", "Stoneskin"), ("wrath_immolation", "Immolation"), ("wrath_affliction", "Affliction")];

enum Prop {
    Int(usize),
    Float(usize),
    Object(Vec<(Rc<str>, Prop)>, Rc<str>),
    List(Vec<Prop>),
    Other,
}

impl Prop {
    fn get(&self, name: &str) -> Option<&Prop> {
        match self {
            Prop::Object(all, _) => all.iter().find(|p| &*p.0 == name).map(|p| &p.1),
            _ => None,
        }
    }

    fn list(&self) -> &[Prop] {
        match self {
            Prop::List(all) => all,
            _ => &[],
        }
    }

    fn at(&self, name: &str) -> Option<usize> {
        match self.get(name)? {
            Prop::Int(at) | Prop::Float(at) => Some(*at),
            _ => None,
        }
    }

    /// The last part of an object's class, `sword/warsword`.
    fn class(&self) -> &str {
        match self {
            Prop::Object(_, class) => class.rsplit('/').next().unwrap_or(class),
            _ => "",
        }
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    names: Vec<Rc<str>>,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let out = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(out)
    }

    fn number(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }

    /// How many entries follow; each takes at least a byte.
    fn count(&mut self) -> Option<usize> {
        self.number().filter(|&n| n <= self.d.len() - self.at)
    }

    fn text(&mut self) -> Option<String> {
        let len = self.take(2)?;
        Some(self.take(usize::from(len[0]) | usize::from(len[1]) << 8)?.iter().map(|&b| b as char).collect())
    }

    /// A name is spelled out once, after its hash, and is a number from then on.
    fn name(&mut self) -> Option<Rc<str>> {
        if self.take(1)?[0] == 0 {
            let i = self.number()?;
            return self.names.get(i).cloned();
        }
        self.take(8)?;
        let name: Rc<str> = self.text()?.into();
        self.names.push(name.clone());
        Some(name)
    }

    fn object(&mut self, deep: usize) -> Option<Prop> {
        if self.take(1)?[0] != 1 {
            return None;
        }
        let (class, count) = (self.name()?, self.count()?);
        let mut all = vec![];
        for _ in 0..count {
            all.push((self.name()?, self.value(deep)?));
        }
        Some(Prop::Object(all, class))
    }

    fn value(&mut self, deep: usize) -> Option<Prop> {
        let deep = deep.checked_sub(1)?;
        let kind = self.take(1)?[0];
        let at = self.at;
        Some(match kind {
            2 | 3 => {
                self.take(4)?;
                if kind == 2 { Prop::Int(at) } else { Prop::Float(at) }
            }
            4 => {
                self.take(1)?;
                Prop::Other
            }
            5 => {
                if self.take(1)?[0] != 0xFF {
                    return None;
                }
                self.text()?;
                Prop::Other
            }
            7 => {
                self.take(4)?;
                self.object(deep)?
            }
            9 | 10 => {
                let (count, keyed) = (self.count()?, self.take(1)?[0] != 0);
                let mut all = vec![];
                for _ in 0..count {
                    if keyed {
                        self.value(deep)?;
                    }
                    all.push(self.value(deep)?);
                }
                Prop::List(all)
            }
            11 => {
                for _ in 0..self.count()? {
                    self.value(deep)?;
                }
                Prop::Other
            }
            15 => {
                self.name()?;
                Prop::Other
            }
            0xFE => Prop::Other,
            0xFF => {
                self.take(4)?;
                Prop::Other
            }
            _ => return None,
        })
    }
}

/// One save: the menu's part as it is and the player's part unpacked.
struct Slot {
    name: String,
    /// Where the save starts in the file, and how much room it has there.
    start: usize,
    room: Option<usize>,
    /// Where the worlds start, counted from the save's start.
    worlds: usize,
    menu: Vec<u8>,
    player: Vec<u8>,
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn f32_at(d: &[u8], at: usize) -> f32 {
    u32_at(d, at).map_or(0.0, |n| f32::from_bits(n as u32))
}

fn read(d: &[u8], start: usize, room: Option<usize>, name: String) -> Option<Slot> {
    let d = d.get(start..room.map_or(d.len(), |r| start + r))?;
    let (menu, bod) = (d.get(..MENU)?, d.get(MENU..HEAD)?);
    let worlds = u32_at(d, MAGIC.len())?;
    if !d.starts_with(MAGIC) || bod[..8] != *b"BOD\xFD\x03\x01\x01\x00" {
        return None;
    }
    let (packed, size) = (d.get(HEAD..worlds)?, u32_at(bod, 16)?);
    if size > MOST_BYTES || size > packed.len().saturating_mul(1100) {
        return None;
    }
    let (mut z, mut player) = (Decompress::new(true), Vec::with_capacity(size));
    let end = z.decompress_vec(packed, &mut player, FlushDecompress::Finish).ok()?;
    let whole = end == Status::StreamEnd && player.len() == size && z.total_in() == packed.len() as u64;
    whole.then(|| Slot { name, start, room, worlds, menu: menu.to_vec(), player })
}

fn is_pack(d: &[u8]) -> bool {
    d.len() == PACK_SIZE && d.starts_with(PACK_NAME)
}

fn slots(d: &[u8]) -> Vec<Slot> {
    if !is_pack(d) {
        return read(d, 0, None, "Save".into()).into_iter().collect();
    }
    let one = |i: usize| read(d, FIRST_SLOT + i * SLOT_SIZE, Some(SLOT_SIZE), if i + 1 == SLOTS { "Autosave".into() } else { format!("Slot {}", i + 1) });
    (0..SLOTS).filter_map(one).collect()
}

fn sum(d: &[u8]) -> [u8; 4] {
    let mut crc = flate2::Crc::new();
    crc.update(&d[..PACK_SUM]);
    crc.update(&[0; 4]);
    crc.update(&d[PACK_SUM + 4..]);
    crc.sum().to_le_bytes()
}

fn joined(all: &[Slot]) -> Vec<u8> {
    all.iter().flat_map(|s| [&s.menu[..], &s.player[..]].concat()).collect()
}

fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    write(d, new).unwrap_or_default()
}

fn write(d: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let mut out = d.to_vec();
    let mut at = 0;
    for s in slots(d) {
        let size = MENU + s.player.len();
        let part = new.get(at..at + size)?;
        at += size;
        if part[..MENU] == s.menu && part[MENU..] == s.player {
            continue;
        }
        let (mut menu, player) = (part[..MENU].to_vec(), &part[MENU..]);
        let root = Reader { d: player, at: 0, names: vec![] }.object(32)?;
        // The load menu has its own copy of how full both bars are, in stones.
        menu[15] = (f32_or_int(player, &root, "Health")? / PER_HEALTH_STONE as f32) as u8;
        menu[20] = (f32_or_int(player, &root, "Wrath")? / PER_WRATH_STONE as f32).ceil() as u8;
        let mut z = ZlibEncoder::new(vec![], Compression::best());
        z.write_all(player).ok()?;
        let packed = z.finish().ok()?;
        menu[9..13].copy_from_slice(&u32::try_from(HEAD + packed.len()).ok()?.to_le_bytes());
        let old = &d[s.start..s.room.map_or(d.len(), |r| s.start + r)];
        let mut save = [&menu, &old[MENU..HEAD], &packed, &old[s.worlds..]].concat();
        match s.room {
            Some(room) => {
                // The room after a save is empty; what doesn't fit is never cut.
                let used = save.iter().rposition(|&b| b != 0)? + 1;
                if used > room {
                    return None;
                }
                save.resize(room, 0);
                out[s.start..s.start + room].copy_from_slice(&save);
            }
            None => out = save,
        }
    }
    if is_pack(&out) {
        let crc = sum(&out);
        out[PACK_SUM..PACK_SUM + 4].copy_from_slice(&crc);
    }
    Some(out)
}

fn f32_or_int(d: &[u8], root: &Prop, name: &str) -> Option<f32> {
    match root.get(name)? {
        Prop::Int(at) => u32_at(d, *at).map(|n| n as f32),
        Prop::Float(at) => Some(f32_at(d, *at)),
        _ => None,
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) || is_pack(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if is_pack(d) && sum(d) != d[PACK_SUM..PACK_SUM + 4] {
        return Err("this save is damaged: its checksum is wrong".into());
    }
    let all = slots(d);
    if all.is_empty() {
        return Err("this file holds no save that could be read".into());
    }
    let buf = joined(&all);
    let mut b = Builder::new(&buf);
    let mut start = 0;
    for s in &all {
        let one = Reader { d: &s.player, at: 0, names: vec![] }.object(32).and_then(|root| show(s, &root, start, &mut b));
        one.ok_or("this save could not be read")?;
        start += MENU + s.player.len();
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

/// Shows one save whose parts start at `menu` in the joined bytes.
fn show(s: &Slot, root: &Prop, menu: usize, b: &mut Builder) -> Option<()> {
    let player = menu + MENU;
    let float = |b: &mut Builder, name: &str, most: i64| -> Option<()> {
        let at = root.at(name)?;
        let now = f32_at(&s.player, at);
        if (0.0..=most as f32).contains(&now) && matches!(root.get(name)?, Prop::Float(_)) {
            b.ranged(&["Saves", &s.name, name], player + at, Kind::F32Int, 0, most);
        } else {
            b.info(&["Saves", &s.name, name], now.round() as i64);
        }
        Some(())
    };
    let bags = root.get("Inventory")?.get("Containers")?.list();
    let (health, stones) = (root.at("Health")?, usize::from(s.menu[14]));
    float(b, "Souls", MOST_SOULS)?;
    if u32_at(&s.player, health)? <= stones * PER_HEALTH_STONE && u32_at(&s.player, health)? > 0 {
        b.ranged(&["Saves", &s.name, "Health"], player + health, Kind::I32, 1, (stones * PER_HEALTH_STONE) as i64);
    } else {
        b.info(&["Saves", &s.name, "Health"], u32_at(&s.player, health)?);
    }
    float(b, "Wrath", (u32_at(&s.menu, 16)?.min(1000) * PER_WRATH_STONE) as i64)?;
    b.named(&["Saves", &s.name, "Difficulty"], menu + 13, Kind::U8, &DIFFICULTIES);
    b.info(&["Saves", &s.name, "Hours played"], u32_at(&s.menu, 21)? / 3600);
    let mut used = Map::new();
    for item in bags.iter().flat_map(|c| c.get("Items").map_or(&[][..], Prop::list)) {
        let known = |all: &[(&str, &'static str)]| all.iter().find(|n| n.0 == item.class()).map(|n| n.1);
        let (group, name, most) = match (known(&WEAPONS), known(&POWERS)) {
            (Some(name), _) => ("Weapons", name, MOST_WEAPON),
            (_, Some(name)) => ("Wrath powers", name, MOST_POWER),
            _ => continue,
        };
        let Some(at) = item.at("Level") else { continue };
        let row = unique_key(&used, &format!("{}: {name}", s.name));
        used.insert(row.clone(), Value::Null);
        let level = u32_at(&s.player, at)? as i64;
        if (1..=most).contains(&level) {
            b.ranged(&[group, &row, "Level"], player + at, Kind::I32, 1, most);
        } else {
            b.info(&[group, &row, "Level"], level);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes names the way the game does: spelled out the first time only.
    #[derive(Default)]
    struct Maker {
        out: Vec<u8>,
        names: Vec<String>,
    }

    impl Maker {
        fn name(&mut self, n: &str) {
            if let Some(i) = self.names.iter().position(|x| x == n) {
                self.out.push(0);
                self.out.extend((i as u32).to_le_bytes());
            } else {
                self.out.push(1);
                self.out.extend([0xAB; 8]);
                self.out.extend((n.len() as u16).to_le_bytes());
                self.out.extend(n.as_bytes());
                self.names.push(n.into());
            }
        }

        fn object(&mut self, class: &str, count: u32) {
            self.out.push(1);
            self.name(class);
            self.out.extend(count.to_le_bytes());
        }

        fn number(&mut self, name: &str, kind: u8, bytes: [u8; 4]) {
            self.name(name);
            self.out.push(kind);
            self.out.extend(bytes);
        }

        fn list(&mut self, name: &str, count: u32) {
            self.name(name);
            self.out.push(9);
            self.out.extend(count.to_le_bytes());
            self.out.push(0);
        }

        fn child(&mut self, id: u32) {
            self.out.push(7);
            self.out.extend(id.to_le_bytes());
        }
    }

    fn save(health: i32) -> Vec<u8> {
        let mut m = Maker::default();
        m.object("PlayerSaveData", 4);
        m.number("Souls", 3, 1609.5f32.to_le_bytes());
        m.number("Health", 2, health.to_le_bytes());
        m.number("Wrath", 3, 120f32.to_le_bytes());
        m.name("Inventory");
        m.child(1);
        m.object("Inventory", 1);
        m.list("Containers", 1);
        m.child(2);
        m.object("Container", 2);
        m.number("NumSlots", 2, 1000i32.to_le_bytes());
        m.list("Items", 2);
        for (id, class) in [(3, "sword/warsword"), (4, "wrath_stoneskin/wrath_stoneskin")] {
            m.child(id);
            m.object(class, 1);
            m.number("Level", 2, 3i32.to_le_bytes());
        }
        let mut z = ZlibEncoder::new(vec![], Compression::fast());
        z.write_all(&m.out).unwrap();
        let packed = z.finish().unwrap();
        let mut d = MAGIC.to_vec();
        d.extend(((HEAD + packed.len()) as u32).to_le_bytes());
        d.extend([1, 6, (health / 100) as u8, 6, 0, 0, 0, 3]);
        d.extend([0; 16]);
        d.extend(b"BOD\xFD\x03\x01\x01\x00");
        d.extend([0; 8]);
        d.extend((m.out.len() as u32).to_le_bytes());
        d.extend(packed);
        d.extend(b"\x07\0\0\0worlds!");
        d
    }

    #[test]
    fn edits_one_save() {
        let d = save(476);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Weapons"]["Save: Chaoseater"]["Level"], 3);
        assert!(doc.set("/Saves/Save/Health", 601.into()).is_err());
        assert!(doc.set("/Saves/Save/Wrath", 301.into()).is_err());
        for (path, n) in [("/Saves/Save/Health", 600), ("/Saves/Save/Wrath", 201), ("/Saves/Save/Souls", 5000), ("/Wrath powers/Save: Stoneskin/Level", 4)] {
            doc.set(path, n.into()).unwrap();
        }
        let new = doc.to_bytes().unwrap();
        assert_eq!(parse(&new).unwrap().view, doc.view);
        assert_eq!((new[15], new[20]), (6, 5));
        assert!(new.ends_with(b"\x07\0\0\0worlds!"));
        assert!(new[u32_at(&new, 9).unwrap()..].starts_with(b"\x07"));
    }

    #[test]
    fn edits_one_slot_of_a_pack() {
        let mut d = PACK_NAME.to_vec();
        d.resize(PACK_SIZE, 0);
        for (i, health) in [(0, 476), (10, 300)] {
            let s = save(health);
            d[FIRST_SLOT + i * SLOT_SIZE..][..s.len()].copy_from_slice(&s);
        }
        let crc = sum(&d);
        d[PACK_SUM..PACK_SUM + 4].copy_from_slice(&crc);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Saves"]["Autosave"]["Health"], 300);
        doc.set("/Saves/Slot 1/Souls", 77.into()).unwrap();
        let new = doc.to_bytes().unwrap();
        assert_eq!(new.len(), PACK_SIZE);
        assert_eq!(parse(&new).unwrap().view, doc.view);
        assert_eq!(new[FIRST_SLOT + SLOT_SIZE..], d[FIRST_SLOT + SLOT_SIZE..]);
        d[FIRST_SLOT + 40] ^= 1;
        assert!(parse(&d).is_err());
    }

    #[test]
    fn damaged_saves_never_crash() {
        let d = save(476);
        for i in 0..d.len() {
            let mut bad = d.clone();
            bad[i] ^= 0xFF;
            for d in [&bad[..], &d[..i]] {
                if let Ok(mut doc) = parse(d) {
                    let _ = doc.set("/Saves/Save/Souls", 1.into());
                    let _ = doc.to_bytes();
                }
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(476), 30);
    }
}
