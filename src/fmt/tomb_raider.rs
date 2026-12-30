//! `savegame.dat` of Tomb Raider I-III Remastered and Tomb Raider IV-VI Remastered: one file with
//! 32 fixed slots for every game. Medipacks and guns stand in the record of the level being played.
//! In the first three games the ammunition of guns Lara carries is kept a second time after the
//! objects of the level, whose number differs; it is found by what it must hold.
//! Offsets as documented by TRR-SaveMaster (JulianOzelRose); facts only.

use super::fields::{Builder, Checksum, Kind, open_to};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};

pub const KIND: &str = "Tomb Raider I-III Remastered save";
pub const KIND_LATER: &str = "Tomb Raider IV-VI Remastered save";
const SLOTS: usize = 32;
/// Two bytes, whose highest number means that it never runs out.
const MOST_AMMO: i64 = 65_534;

/// A gun: its name, its bit (or its byte), its place among the stored ammunition and how far its
/// second number is into that block.
struct Gun(&'static str, usize, usize, usize);

struct Game {
    title: &'static str,
    /// Where the first slot starts, before and after the change of size in Patch 5.
    first: [usize; 2],
    level: usize,
    levels: &'static [&'static str],
    /// Ammunition, medipacks, flares and guns of level 0, and how far apart the levels are.
    ammo: usize,
    medipacks: usize,
    flares: Option<usize>,
    guns: usize,
    step: usize,
    /// Time, ammo used, hits, kills, distance, secrets, pickups.
    stats: usize,
    /// Where the objects of the level can start.
    objects: usize,
    list: &'static [Gun],
}

#[rustfmt::skip]
const GAMES: [Game; 3] = [
    Game {
        title: "Tomb Raider I", first: [0x2004, 0x2004], level: 0x628, ammo: 0x4BE, medipacks: 0x4C4, flares: None, guns: 0x4E8, step: 0, stats: 0x610, objects: 0x6A0,
        levels: &["Caves", "City of Vilcabamba", "Lost Valley", "Tomb of Qualopec", "St. Francis' Folly", "Colosseum", "Palace Midas", "The Cistern", "Tomb of Tihocan", "City of Khamoon", "Obelisk of Khamoon", "Sanctuary of the Scion", "Natla's Mines", "Atlantis", "The Great Pyramid", "Return to Egypt", "Temple of the Cat", "Atlantean Stronghold", "The Hive"],
        list: &[Gun("Magnums", 2, 0, 0), Gun("Uzis", 3, 1, 8), Gun("Shotgun", 4, 2, 16)],
    },
    Game {
        title: "Tomb Raider II", first: [0x7_2004, 0xD_2004], level: 0x624, ammo: 0x0E, medipacks: 0x1A, flares: Some(0x1D), guns: 0x38, step: 0x30, stats: 0x60C, objects: 0x6A0,
        levels: &["The Great Wall", "Venice", "Bartoli's Hideout", "Opera House", "Offshore Rig", "Diving Area", "40 Fathoms", "Wreck of the Maria Doria", "Living Quarters", "The Deck", "Tibetan Foothills", "Barkhang Monastery", "Catacombs of the Talion", "Ice Palace", "Temple of Xian", "Floating Islands", "The Dragon's Lair", "Home Sweet Home", "The Cold War", "Fool's Gold", "Furnace of the Gods", "Kingdom", "Nightmare in Vegas"],
        list: &[Gun("Automatic pistols", 2, 0, 0), Gun("Uzis", 3, 1, 8), Gun("Shotgun", 4, 2, 16), Gun("M16", 5, 3, 48), Gun("Grenade launcher", 6, 4, 32), Gun("Harpoon gun", 7, 5, 24)],
    },
    Game {
        title: "Tomb Raider III", first: [0xE_2004, 0x1A_2004], level: 0x8D2, ammo: 0x62, medipacks: 0x70, flares: Some(0x73), guns: 0x9C, step: 0x40, stats: 0x8A8, objects: 0x980,
        levels: &["Jungle", "Temple Ruins", "The River Ganges", "Caves of Kaliya", "Coastal Village", "Crash Site", "Madubu Gorge", "Temple of Puna", "Thames Wharf", "Aldwych", "Lud's Gate", "City", "Nevada Desert", "High Security Compound", "Area 51", "Antarctica", "RX-Tech Mines", "Lost City of Tinnos", "Meteorite Cavern", "All Hallows", "Highland Fling", "Willard's Lair", "Shakespeare Cliff", "Sleeping with the Fishes", "It's a Madhouse!", "Reunion"],
        list: &[
            Gun("Desert Eagle", 2, 0, 0), Gun("Uzis", 3, 1, 8), Gun("Shotgun", 4, 2, 16), Gun("MP5", 5, 3, 48), Gun("Rocket launcher", 6, 4, 32), Gun("Harpoon gun", 8, 5, 24),
            Gun("Grenade launcher", 7, 6, 40),
        ],
    },
];

/// Tomb Raider IV and V: their levels, guns (name, place) and ammunition (name, place, shots each).
struct Later {
    title: &'static str,
    first: usize,
    levels: &'static [&'static str],
    guns: &'static [(&'static str, usize)],
    ammo: &'static [(&'static str, usize, i64)],
}

const LATER_SIZE: usize = 0xA470;
/// Guns can be given from here on; before it Lara is a girl who has none.
const GROWN_UP: usize = 3;
#[rustfmt::skip]
const LATER: [Later; 2] = [
    Later {
        title: "Tomb Raider IV", first: 0x2004,
        levels: &["Angkor Wat", "Race for the Iris", "The Tomb of Seth", "Burial Chambers", "Valley of the Kings", "KV5", "Temple of Karnak", "The Great Hypostyle Hall", "Sacred Lake", "", "Tomb of Semerkhet", "Guardian of Semerkhet", "Desert Railroad", "Alexandria", "Coastal Ruins", "Pharos, Temple of Isis", "Cleopatra's Palaces", "Catacombs", "Temple of Poseidon", "The Lost Library", "Hall of Demetrius", "City of the Dead", "Trenches", "Chambers of Tulun", "Street Bazaar", "Citadel Gate", "Citadel", "The Sphinx Complex", "", "Underneath the Sphinx", "Menkaure's Pyramid", "Inside Menkaure's Pyramid", "The Mastabas", "The Great Pyramid", "Khufu's Queens Pyramids", "Inside the Great Pyramid", "Temple of Horus", "Temple of Horus", "", "The Times Exclusive"],
        guns: &[("Pistols", 0x190), ("Uzis", 0x191), ("Shotgun", 0x192), ("Crossbow", 0x193), ("Grenade gun", 0x195), ("Revolver", 0x196)],
        ammo: &[
            ("Uzis", 0x1C2, 1), ("Revolver", 0x1C4, 1), ("Shotgun, normal", 0x1C6, 6), ("Shotgun, wideshot", 0x1C8, 6), ("Grenades, normal", 0x1CC, 1), ("Grenades, super", 0x1CE, 1),
            ("Grenades, flash", 0x1D0, 1), ("Crossbow, normal", 0x1D2, 1), ("Crossbow, poison", 0x1D4, 1), ("Crossbow, explosive", 0x1D6, 1),
        ],
    },
    Later {
        title: "Tomb Raider V", first: 0x14_AE04,
        levels: &["Streets of Rome", "Trajan's Markets", "The Colosseum", "The Base", "The Submarine", "Deepsea Dive", "Sinking Submarine", "Gallows Tree", "Labyrinth", "Old Mill", "The 13th Floor", "Escape with the Iris", "", "Red Alert!"],
        guns: &[("Pistols", 0x190), ("Uzis", 0x191), ("Shotgun", 0x192), ("Grappling gun", 0x193), ("HK gun", 0x194), ("Revolver", 0x196)],
        ammo: &[("Uzis", 0x1C2, 1), ("Revolver", 0x1C4, 1), ("Shotgun, normal", 0x1C6, 6), ("Shotgun, wideshot", 0x1C8, 6), ("HK gun", 0x1CA, 1), ("Grappling gun", 0x1D2, 1)],
    },
];

fn at<const N: usize>(d: &[u8], at: usize) -> Option<[u8; N]> {
    d.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn short(d: &[u8], o: usize) -> Option<usize> {
    at(d, o).map(|b| usize::from(u16::from_le_bytes(b)))
}

fn int(d: &[u8], o: usize) -> Option<i64> {
    at(d, o).map(|b| i64::from(i32::from_le_bytes(b)))
}

/// Which file this is: what one slot of the first trilogy takes and whether it is the later size,
/// or nothing for the second trilogy.
enum Which {
    First { size: usize, patched: usize },
    Later,
}

fn which(d: &[u8]) -> Option<Which> {
    match (d.len(), int(d, 0)?) {
        (0x15_2004, 0x3B) => Some(Which::First { size: 0x3800, patched: 0 }),
        (0x27_2004, 0x3C) => Some(Which::First { size: 0x6800, patched: 1 }),
        (0x3D_CA04, 0x28) => Some(Which::Later),
        _ => None,
    }
}

/// How a number is kept.
#[derive(Clone, Copy, PartialEq)]
enum Keep {
    Byte,
    /// So many units each; 65,535 is endless and shown as -1.
    Rounds(i64),
    /// One bit of a 16-bit number.
    Bit(usize),
    /// A byte that is 9 for a gun Lara has.
    Gun,
    Int,
}

/// One value of the screen, shown at `path` and kept at `at`.
struct Cell {
    path: [String; 4],
    at: usize,
    keep: Keep,
    value: i64,
    most: i64,
}

fn read(d: &[u8], at: usize, keep: Keep) -> Option<i64> {
    Some(match keep {
        Keep::Byte => i64::from(*d.get(at)?),
        Keep::Rounds(each) => match short(d, at)? as i64 {
            0xFFFF => -1,
            n => n / each,
        },
        Keep::Bit(bit) => (short(d, at)? >> bit & 1) as i64,
        Keep::Gun => i64::from(*d.get(at)? != 0),
        Keep::Int => int(d, at)?,
    })
}

/// A slot of the first trilogy whose numbers can be edited.
struct Slot<'a> {
    game: &'a Game,
    /// The whole slot in the file.
    from: usize,
    size: usize,
    /// Where the level's own ammunition and guns are in the file.
    ammo: usize,
    guns: usize,
    /// Where the second ammunition is in the file.
    live: Option<usize>,
}

impl Slot<'_> {
    fn has(&self, d: &[u8], gun: &Gun) -> bool {
        short(d, self.guns).is_some_and(|w| w >> gun.1 & 1 == 1)
    }

    /// The one place that holds the stored number of every gun Lara has, and that number or nothing
    /// for the others.
    fn find(&self, d: &[u8]) -> Option<usize> {
        let guns: Vec<(usize, i64, bool)> = self.game.list.iter().map(|g| Some((g.3, short(d, self.ammo + g.2 * 2)? as i64, self.has(d, g)))).collect::<Option<_>>()?;
        if !guns.iter().any(|g| g.2 && g.1 > 0) {
            return None;
        }
        let last = guns.iter().map(|g| g.0).max()? + 8;
        let mut best = (0, 0, false);
        for o in self.from + self.game.objects..self.from + self.size - last {
            let mut score = 0;
            let fits = guns.iter().all(|&(step, stored, has)| {
                let n = int(d, o + step).unwrap_or(-1);
                score += usize::from(n != 0);
                n == stored || (n == 0 && !has)
            });
            if fits && score >= best.1 {
                best = (o, score, score == best.1);
            }
        }
        (best.1 > 0 && !best.2).then_some(best.0)
    }
}

/// Everything the screen shows of the file, with the slots of the first trilogy.
struct Shown {
    cells: Vec<Cell>,
    /// What is only shown, with how many cells come before it.
    facts: Vec<(usize, [String; 4], Value)>,
    slots: Vec<Slot<'static>>,
}

const SUPPLIES: &str = "Supplies";
const GUNS: &str = "Guns";
const AMMO: &str = "Ammo";

fn clock(seconds: i64) -> String {
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

impl Shown {
    fn new(d: &[u8]) -> Option<Self> {
        let mut s = Shown { cells: vec![], facts: vec![], slots: vec![] };
        match which(d)? {
            Which::First { size, patched } => {
                for game in &GAMES {
                    let mut rows = Map::new();
                    for from in (0..SLOTS).map(|i| game.first[patched] + i * size) {
                        s.first(d, game, from, size, &mut rows)?;
                    }
                }
            }
            Which::Later => {
                for game in &LATER {
                    let mut rows = Map::new();
                    for from in (0..SLOTS).map(|i| game.first + i * LATER_SIZE) {
                        s.later(d, game, from, &mut rows)?;
                    }
                }
            }
        }
        Some(s)
    }

    fn cell(&mut self, d: &[u8], path: [&str; 4], at: usize, keep: Keep, most: i64) -> Option<()> {
        let value = read(d, at, keep)?;
        self.cells.push(Cell { path: path.map(str::to_string), at, keep, value, most: most.max(value) });
        Some(())
    }

    fn fact(&mut self, path: [&str; 4], v: impl Into<Value>) {
        self.facts.push((self.cells.len(), path.map(str::to_string), v.into()));
    }

    /// The name of a slot's row, or nothing when the slot is empty.
    fn row(rows: &mut Map<String, Value>, used: i64, number: i64, level: usize, levels: &[&str]) -> Option<Option<String>> {
        if used == 0 {
            return Some(None);
        }
        let name = levels.get(level.checked_sub(1)?).filter(|n| !n.is_empty() && used == 1)?;
        let row = unique_key(rows, &format!("{number}. {name}"));
        rows.insert(row.clone(), Value::Null);
        Some(Some(row))
    }

    fn first(&mut self, d: &[u8], game: &'static Game, from: usize, size: usize, rows: &mut Map<String, Value>) -> Option<()> {
        let level = short(d, from + game.level)?;
        let Some(row) = Self::row(rows, int(d, from)?, int(d, from + 8)?, level, game.levels)? else { return Some(()) };
        let here = from + level * game.step;
        let mut slot = Slot { game, from, size, ammo: here + game.ammo, guns: here + game.guns, live: None };
        slot.live = slot.find(d);
        let t = game.title;
        self.cell(d, [t, SUPPLIES, &row, "Small medipacks"], here + game.medipacks, Keep::Byte, 255)?;
        self.cell(d, [t, SUPPLIES, &row, "Large medipacks"], here + game.medipacks + 1, Keep::Byte, 255)?;
        if let Some(flares) = game.flares {
            self.cell(d, [t, SUPPLIES, &row, "Flares"], here + flares, Keep::Byte, 255)?;
        }
        self.cell(d, [t, SUPPLIES, &row, "New Game+"], from + 4, Keep::Int, 1)?;
        self.fact([t, SUPPLIES, &row, "Time"], clock(int(d, from + game.stats)? / 30));
        self.fact([t, SUPPLIES, &row, "Kills"], int(d, from + game.stats + 12)?);
        for gun in game.list {
            let ammo = slot.ammo + gun.2 * 2;
            let each = if gun.0 == "Shotgun" { 6 } else { 1 };
            if slot.live.is_some() {
                self.cell(d, [t, GUNS, &row, gun.0], slot.guns, Keep::Bit(gun.1), 1)?;
                self.cell(d, [t, AMMO, &row, gun.0], ammo, Keep::Rounds(each), open_to(MOST_AMMO / each))?;
            } else {
                self.fact([t, GUNS, &row, gun.0], slot.has(d, gun));
                self.fact([t, AMMO, &row, gun.0], read(d, ammo, Keep::Rounds(each))?);
            }
        }
        self.slots.push(slot);
        Some(())
    }

    fn later(&mut self, d: &[u8], game: &Later, from: usize, rows: &mut Map<String, Value>) -> Option<()> {
        let level = usize::from(*d.get(from + 0x26B)?);
        let Some(row) = Self::row(rows, int(d, from)?, int(d, from + 4)?, level, game.levels)? else { return Some(()) };
        let t = game.title;
        for (name, at) in [("Small medipacks", 0x1BA), ("Large medipacks", 0x1BC), ("Flares", 0x1BE)] {
            self.cell(d, [t, SUPPLIES, &row, name], from + at, Keep::Rounds(1), open_to(MOST_AMMO))?;
        }
        self.cell(d, [t, SUPPLIES, &row, "New Game+"], from + 0x18, Keep::Int, 1)?;
        self.fact([t, SUPPLIES, &row, "Time"], clock(int(d, from + 0x22C)? / 30));
        self.fact([t, SUPPLIES, &row, "Kills"], short(d, from + 0x240)?);
        self.fact([t, SUPPLIES, &row, "Secrets"], *d.get(from + 0x242)?);
        for &(name, at) in game.guns {
            // The levels of Chronicles only hold the guns their story needs.
            if game.first == LATER[0].first && level >= GROWN_UP {
                self.cell(d, [t, GUNS, &row, name], from + at, Keep::Gun, 1)?;
            } else {
                self.fact([t, GUNS, &row, name], *d.get(from + at)? != 0);
            }
        }
        for &(name, at, each) in game.ammo {
            self.cell(d, [t, AMMO, &row, name], from + at, Keep::Rounds(each), open_to(MOST_AMMO / each))?;
        }
        Some(())
    }

    fn numbers(&self) -> Vec<u8> {
        self.cells.iter().flat_map(|c| (c.value as i32).to_le_bytes()).collect()
    }
}

fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    write(d, new).unwrap_or_default()
}

fn write(d: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let shown = Shown::new(d)?;
    let mut out = d.to_vec();
    for (i, c) in shown.cells.iter().enumerate() {
        let v = int(new, i * 4)?;
        if v == c.value {
            continue;
        }
        match c.keep {
            Keep::Byte => out[c.at] = u8::try_from(v).ok()?,
            Keep::Gun => out[c.at] = if v != 0 { 9 } else { 0 },
            Keep::Int => out[c.at..c.at + 4].copy_from_slice(&(v as i32).to_le_bytes()),
            Keep::Rounds(_) | Keep::Bit(_) => {
                let n = match c.keep {
                    Keep::Bit(bit) => short(&out, c.at)? as i64 & !(1 << bit) | v << bit,
                    Keep::Rounds(_) if v < 0 => 0xFFFF,
                    Keep::Rounds(each) => v * each,
                    _ => return None,
                };
                out[c.at..c.at + 2].copy_from_slice(&u16::try_from(n).ok()?.to_le_bytes());
            }
        }
    }
    // The second ammunition follows the guns Lara has now.
    for slot in &shown.slots {
        let Some(live) = slot.live else { continue };
        for gun in slot.game.list {
            let ammo = slot.ammo + gun.2 * 2;
            if (slot.has(d, gun), short(d, ammo)) != (slot.has(&out, gun), short(&out, ammo)) {
                let n = if slot.has(&out, gun) { short(&out, ammo)? as i32 } else { 0 };
                out[live + gun.3..live + gun.3 + 4].copy_from_slice(&n.to_le_bytes());
            }
        }
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    which(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let shown = Shown::new(d).ok_or("this save could not be read")?;
    let buf = shown.numbers();
    let mut b = Builder::new(&buf);
    let mut facts = shown.facts.iter().peekable();
    for (i, c) in shown.cells.iter().enumerate() {
        while let Some((_, p, v)) = facts.next_if(|f| f.0 <= i) {
            b.info(&p.each_ref().map(String::as_str), v.clone());
        }
        let path = c.path.each_ref().map(String::as_str);
        match c.keep {
            Keep::Bit(_) | Keep::Gun => b.tick(&path, i * 4, Kind::U32, 0),
            Keep::Int if c.value & !1 == 0 => b.tick(&path, i * 4, Kind::U32, 0),
            Keep::Int => None,
            Keep::Rounds(_) => b.ranged(&path, i * 4, Kind::I32, -1, c.most),
            _ => b.ranged(&path, i * 4, Kind::I32, 0, c.most),
        };
    }
    for (_, p, v) in facts {
        b.info(&p.each_ref().map(String::as_str), v.clone());
    }
    b.inside(d, put);
    Ok(b.finish(if matches!(which(d), Some(Which::Later)) { KIND_LATER } else { KIND }, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(d: &mut [u8], at: usize, v: &[u8]) {
        d[at..at + v.len()].copy_from_slice(v);
    }

    /// A slot of the second game: The Deck, with four guns, and the block with their ammunition.
    fn trilogy(patched: usize) -> (Vec<u8>, usize) {
        let mut d = vec![0; [0x15_2004, 0x27_2004][patched]];
        d[0] = [0x3B, 0x3C][patched];
        let from = GAMES[1].first[patched] + 2 * [0x3800, 0x6800][patched];
        for (at, v) in [(0, 1), (8, 37), (0x624, 10), (0x60C, 90), (0x618, 7)] {
            d[from + at] = v;
        }
        let here = from + 10 * 0x30;
        set(&mut d, here + 0x0E, &[20, 0, 200, 0, 60, 0, 40, 0, 0, 0, 9, 0]);
        set(&mut d, here + 0x1A, &[5, 6, 0, 7]);
        d[here + 0x38] = 0b0001_1111;
        let live = from + 0x1501;
        for (at, v) in [(0, 20), (8, 200), (16, 60)] {
            d[live + at] = v;
        }
        // The same numbers in part elsewhere are not it.
        d[from + 0x2000] = 200;
        (d, live)
    }

    #[test]
    fn guns_and_their_ammunition_stay_together() {
        for patched in 0..2 {
            let (d, live) = trilogy(patched);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, KIND);
            assert_eq!(doc.to_bytes().unwrap(), d);
            let row = "/Tomb Raider II/Ammo/37. The Deck";
            let see = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
            assert_eq!(see(&doc, &format!("{row}/Shotgun")), 10);
            assert_eq!(see(&doc, "/Tomb Raider II/Supplies/37. The Deck/Time"), "0:00:03");
            assert_eq!(see(&doc, "/Tomb Raider II/Guns/37. The Deck/Uzis"), true);
            doc.set(&format!("{row}/Shotgun"), 50.into()).unwrap();
            doc.set("/Tomb Raider II/Guns/37. The Deck/M16", true.into()).unwrap();
            doc.set("/Tomb Raider II/Guns/37. The Deck/Uzis", false.into()).unwrap();
            doc.set("/Tomb Raider II/Supplies/37. The Deck/Flares", 99.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(int(&out, live), Some(20));
            assert_eq!(int(&out, live + 8), Some(0));
            assert_eq!(int(&out, live + 16), Some(300));
            assert_eq!(int(&out, live + 48), Some(40));
            let again = parse(&out).unwrap();
            assert_eq!(see(&again, &format!("{row}/Shotgun")), 50);
            assert_eq!(see(&again, &format!("{row}/Uzis")), 200);
            assert_eq!(see(&again, "/Tomb Raider II/Guns/37. The Deck/M16"), true);
            assert_eq!(see(&again, "/Tomb Raider II/Supplies/37. The Deck/Flares"), 99);
        }
    }

    #[test]
    fn guns_are_only_shown_when_their_ammunition_is_not_found() {
        let (mut d, live) = trilogy(0);
        d.copy_within(live..live + 24, live + 0x900);
        let doc = parse(&d).unwrap();
        assert!(!doc.editable.contains_key("/Tomb Raider II/Guns/37. The Deck/M16"));
        assert!(doc.editable.contains_key("/Tomb Raider II/Supplies/37. The Deck/Large medipacks"));
    }

    #[test]
    fn the_later_games_take_edits() {
        let mut d = vec![0; 0x3D_CA04];
        d[0] = 0x28;
        for (first, level) in [(LATER[0].first, 13), (LATER[1].first, 5)] {
            for (at, v) in [(0, 1), (4, 21), (0x26B, level), (0x190, 9), (0x1BA, 4), (0x240, 12)] {
                d[first + at] = v;
            }
            set(&mut d, first + 0x1C2, &[255, 255, 30, 0, 36, 0]);
        }
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, KIND_LATER);
        assert_eq!(doc.to_bytes().unwrap(), d);
        let see = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(see(&doc, "/Tomb Raider IV/Ammo/21. Desert Railroad/Uzis"), -1);
        assert_eq!(see(&doc, "/Tomb Raider V/Ammo/21. The Submarine/Shotgun, normal"), 6);
        assert!(!doc.editable.contains_key("/Tomb Raider V/Guns/21. The Submarine/Uzis"));
        doc.set("/Tomb Raider IV/Guns/21. Desert Railroad/Crossbow", true.into()).unwrap();
        doc.set("/Tomb Raider IV/Ammo/21. Desert Railroad/Shotgun, normal", 20.into()).unwrap();
        doc.set("/Tomb Raider V/Ammo/21. The Submarine/Revolver", (-1).into()).unwrap();
        doc.set("/Tomb Raider V/Supplies/21. The Submarine/Small medipacks", 40.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[LATER[0].first + 0x193], 9);
        assert_eq!(short(&out, LATER[0].first + 0x1C6), Some(120));
        assert_eq!(short(&out, LATER[1].first + 0x1C4), Some(0xFFFF));
        assert_eq!(short(&out, LATER[1].first + 0x1BA), Some(40));
    }

    #[test]
    fn odd_files_are_refused() {
        let (mut d, _) = trilogy(0);
        d[GAMES[1].first[0] + 2 * 0x3800 + 0x624] = 200;
        assert!(parse(&d).is_err());
        assert!(!looks(&d[..d.len() - 1]));
        assert!(!looks(&[]));
    }
}
