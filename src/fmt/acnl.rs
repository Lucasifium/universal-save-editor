//! Animal Crossing: New Leaf (Nintendo 3DS): `garden.dat`, and `garden_plus.dat` once the Welcome
//! amiibo update has converted the town.
//!
//! Blocks are covered by CRC-32s of two kinds and money is scrambled as in New Horizons. Layouts,
//! item and villager names after marcrobledo's ACNL editor and Slattz's NLTK (both MIT, see
//! THIRD_PARTY_NOTICES.md).

use super::acnh::{text, u16_at, Scramble};
use super::fields::{Builder, Checksum, Choices, Kind};
use crate::i18n::{trf, tx};
use crate::tree::{Rules, TreeDoc};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "Animal Crossing: New Leaf save";

const MONEY: Scramble = Scramble { add: 0x70E7_8BCE, turn: 4, check: 0xBA };
const EMPTY: u16 = 0x7FFE;
const EMPTY_NAME: &str = "Empty";
/// Free slots listed after the used ones in dressers and lockers.
const SPARE_SLOTS: usize = 20;
const MAX_WALLET: i64 = 99_999;
const MAX_BANK: i64 = 999_999_999;
const MAX_MEDALS: i64 = 9_999;
const MAX_COUPONS: i64 = 9_999;
/// The best price turnips can reach.
const MAX_TURNIP: i64 = 660;
const PLAYERS: usize = 4;
const VILLAGERS: usize = 10;
const PERSONALITIES: [&str; 8] = ["Lazy", "Jock", "Cranky", "Smug", "Normal", "Peppy", "Snooty", "Uchi"];

/// Where one version of the game keeps things. Player and villager offsets count from the start
/// of their own record.
struct Layout {
    size: usize,
    /// Which column of `acnl_items.tsv` holds its item numbers.
    items: usize,
    player: usize,
    /// Start and length of the two checked blocks in a player's record.
    player_blocks: [(usize, usize); 2],
    /// The other checked blocks, by the kind of CRC.
    reflected: &'static [(usize, usize)],
    plain: &'static [(usize, usize)],
    wallet: usize,
    bank: usize,
    medals: usize,
    coupons: Option<usize>,
    pockets: usize,
    island_box: usize,
    dressers: usize,
    lockers: Option<usize>,
    town: usize,
    days: usize,
    fruit: usize,
    turnips: usize,
    villagers: usize,
    villager: usize,
    catchphrase: usize,
}

const FIRST_PLAYER: usize = 0xA0;
const NAME: usize = 0x55A8;
const LOCKER_SLOTS: usize = 360;

const LAYOUTS: [Layout; 2] = [
    Layout {
        size: 0x7FA00,
        items: 0,
        player: 0x9F10,
        player_blocks: [(0, 0x6B64), (0x6B68, 0x33A4)],
        reflected: &[(0x80, 0x1C), (0x27CE0, 0x218B0), (0x495A0, 0x44B8), (0x4DA5C, 0x1E420), (0x6BE80, 0x20), (0x6BEA4, 0x13AF8)],
        plain: &[],
        wallet: 0x6E38,
        bank: 0x6B6C,
        medals: 0x6B7C,
        coupons: None,
        pockets: 0x6BB0,
        island_box: 0x6E40,
        dressers: 0x8E18,
        lockers: None,
        town: 0x5C7BA,
        days: 0x5C83A,
        fruit: 0x5C836,
        turnips: 0x653DC,
        villagers: 0x27D10,
        villager: 0x24F8,
        catchphrase: 0x24A6,
    },
    Layout {
        size: 0x89B00,
        items: 1,
        player: 0xA480,
        player_blocks: [(0, 0x6B84), (0x6B88, 0x38F4)],
        reflected: &[(0x80, 0x1C), (0x292A0, 0x22BC8), (0x4BE80, 0x44B8), (0x53424, 0x1E4D8), (0x71900, 0x20), (0x71924, 0xBE4), (0x73954, 0x16188)],
        plain: &[(0x5033C, 0x28F0), (0x52C30, 0x7F0), (0x7250C, 0x1444)],
        wallet: 0x6F08,
        bank: 0x6B8C,
        medals: 0x6B9C,
        coupons: Some(0x8D1C),
        pockets: 0x6BD0,
        island_box: 0x6F10,
        dressers: 0x92F0,
        lockers: Some(0x7A778),
        town: 0x621BA,
        days: 0x6223E,
        fruit: 0x6223A,
        turnips: 0x6ADE0,
        villagers: 0x292D0,
        villager: 0x2518,
        catchphrase: 0x24C6,
    },
];

impl Layout {
    fn of(d: &[u8]) -> Option<&'static Layout> {
        LAYOUTS.iter().find(|l| l.size == d.len())
    }

    /// Every checked block with whether its CRC is the reflected kind.
    fn blocks(&self) -> impl Iterator<Item = (usize, usize, bool)> + '_ {
        let players = (0..PLAYERS).flat_map(move |p| self.player_blocks.iter().map(move |&(at, len)| (FIRST_PLAYER + p * self.player + at, len, true)));
        let rest = self.reflected.iter().map(|&(at, len)| (at, len, true)).chain(self.plain.iter().map(|&(at, len)| (at, len, false)));
        players.chain(rest)
    }
}

fn crc(data: &[u8], reflected: bool) -> u32 {
    if reflected {
        return crc32c(data);
    }
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    let t = T.get_or_init(|| std::array::from_fn(|i| (0..8).fold((i as u32) << 24, |c, _| if c >> 31 == 1 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 })));
    !data.iter().fold(0, |c, &b| (c << 8) ^ t[((c >> 24) as u8 ^ b) as usize])
}

fn crc32c(data: &[u8]) -> u32 {
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    let t = T.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { (c >> 1) ^ 0x82F6_3B78 } else { c >> 1 })));
    !data.iter().fold(u32::MAX, |c, &b| (c >> 8) ^ t[(c as u8 ^ b) as usize])
}

fn intact(d: &[u8]) -> bool {
    Layout::of(d).is_some_and(|l| l.blocks().all(|(at, len, kind)| d[at..at + 4] == crc(&d[at + 4..at + 4 + len], kind).to_le_bytes()))
}

fn rehash(d: &mut Vec<u8>) {
    let Some(l) = Layout::of(d) else { return };
    for (at, len, kind) in l.blocks() {
        let sum = crc(&d[at + 4..at + 4 + len], kind);
        d[at..at + 4].copy_from_slice(&sum.to_le_bytes());
    }
}

// ---------------------------------------------------------------- items and villagers

struct Item {
    /// How many fit in one slot; 0 for things that aren't meant to be carried.
    stack: i64,
    name: String,
}

struct Items {
    by_id: HashMap<u16, Item>,
    /// The ones a slot can be set to.
    ids: HashMap<String, u16>,
}

/// The items of one version (a column of the table: the update moved most numbers).
fn items(column: usize) -> &'static Items {
    static I: [OnceLock<Items>; 2] = [const { OnceLock::new() }; 2];
    I[column].get_or_init(|| {
        let rows: Vec<(u16, i64, &str)> = crate::packed_text!("fmt/data/acnl_items.tsv")
            .lines()
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                Some((u16::from_str_radix(c.get(column)?, 16).ok()?, c.get(2)?.parse().ok()?, *c.get(3)?))
            })
            .collect();
        let mut times: HashMap<&str, usize> = HashMap::new();
        for r in rows.iter().filter(|r| r.1 > 0) {
            *times.entry(r.2).or_default() += 1;
        }
        let mut list = Items { by_id: HashMap::new(), ids: HashMap::new() };
        for (id, stack, name) in rows {
            // Two things of one name are told apart by their numbers.
            let name = if stack > 0 && times[name] > 1 { format!("{name} ({id})") } else { name.to_string() };
            if stack > 0 {
                list.ids.insert(name.clone(), id);
            }
            list.by_id.insert(id, Item { stack, name });
        }
        list
    })
}

fn item_choices(list: &Items) -> Choices {
    let mut all: Vec<(String, u64)> = list.ids.iter().map(|(n, &id)| (n.clone(), u64::from(id))).collect();
    all.sort_by_cached_key(|(n, id)| (n.to_lowercase(), *id));
    all.insert(0, (EMPTY_NAME.into(), u64::from(EMPTY)));
    Choices::new(&all)
}

fn villager_name(id: u16) -> Option<&'static str> {
    static V: OnceLock<Vec<&str>> = OnceLock::new();
    V.get_or_init(|| include_str!("data/acnl_villagers.txt").lines().collect()).get(usize::from(id)).copied()
}

// ---------------------------------------------------------------- reading

fn money_field(b: &mut Builder, d: &[u8], path: &[&str], at: usize, max: i64) {
    if let Some(n) = MONEY.read(d, at) {
        b.count(path, n.into(), 0, max.max(n.into()), format!("m{at}"));
    }
}

/// `count` slots of four bytes from `at`; the free ones past `spare` are left out.
#[allow(clippy::too_many_arguments)]
fn slots(b: &mut Builder, d: &[u8], place: &str, (player, who): (usize, &str), at: usize, count: usize, spare: usize, (list, choices): (&Items, &Choices)) {
    let mut free = 0;
    for i in 0..count {
        let at = at + i * 4;
        let id = u16_at(d, at);
        if id == EMPTY {
            free += 1;
            if free > spare {
                continue;
            }
        }
        let row = format!("{}-{:03}", player + 1, i + 1);
        b.info(&[place, &row, "Resident"], who);
        b.info(&[place, &row, "Slot"], (i + 1) as i64);
        if id != EMPTY && (d[at + 3] != 0 || !choices.has(u64::from(id))) {
            // Wrapped, or something the editor wouldn't hand out: shown, not changed.
            b.info(&[place, &row, "Item"], list.by_id.get(&id).map_or_else(|| format!("Item {id}"), |i| i.name.clone()));
            continue;
        }
        let item = list.by_id.get(&id);
        b.option_from(&[place, &row, "Item"], choices, item.map_or(EMPTY_NAME, |i| &i.name), format!("i{at}"));
        let n = match item {
            None => 0,
            Some(i) if i.stack > 1 => i64::from(d[at + 2]) + 1,
            Some(_) => 1,
        };
        // `Packs` narrows this to what the item in the slot allows.
        b.count(&[place, &row, "Count"], n, 0, n.max(9), format!("n{at}"));
    }
}

/// What a slot's item says about its count: none without one, at most a full pack with one.
#[derive(Debug)]
struct Packs(usize);

impl Packs {
    /// The counts that go with the item now in the slot at `slot`.
    fn range(&self, slot: &str, view: &Value) -> Option<(i64, i64)> {
        let name = view.pointer(&format!("{slot}/Item"))?.as_str()?;
        if name == EMPTY_NAME {
            return Some((0, 0));
        }
        let list = items(self.0);
        Some((1, list.by_id.get(list.ids.get(name)?)?.stack))
    }
}

impl Rules for Packs {
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let change = || {
            let slot = ptr.strip_suffix("/Item")?;
            let (lo, hi) = self.range(slot, view)?;
            let at = format!("{slot}/Count");
            let n = view.pointer(&at)?.as_i64()?;
            (n < lo || n > hi).then(|| (at, n.clamp(lo, hi).into()))
        };
        change().into_iter().collect()
    }
    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let Some((slot, n)) = ptr.strip_suffix("/Count").zip(v.as_i64()) else { return Ok(()) };
        match self.range(slot, view) {
            Some((_, 0)) if n > 0 => Err(tx("Choose an item for this slot before its count").into()),
            Some((lo, hi)) if n < lo || n > hi => Err(format!("must be between {lo} and {hi}")),
            _ => Ok(()),
        }
    }
}

pub fn looks(d: &[u8]) -> bool {
    intact(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = Layout::of(d).filter(|_| intact(d)).ok_or("not an Animal Crossing: New Leaf save")?;
    let list = items(l.items);
    let choices = item_choices(list);
    let mut b = Builder::new(d);
    b.info(&["Town", "Name"], text(d, l.town, 8));
    b.info(&["Town", "Days played"], u16_at(d, l.days));
    let fruits: Vec<(String, u64)> = ["Apple", "Orange", "Pear", "Peach", "Cherry"].iter().zip(1..).map(|(n, i)| (n.to_string(), i)).collect();
    b.pick(&["Town", "Native fruit"], l.fruit, Kind::U8, &fruits);

    for (p, at) in (0..PLAYERS).map(|p| (p, FIRST_PLAYER + p * l.player)) {
        let who = text(d, at + NAME, 8);
        if who.is_empty() {
            continue;
        }
        let row = (p + 1).to_string();
        b.info(&["Residents", &row, "Name"], who.as_str());
        money_field(&mut b, d, &["Residents", &row, "Bells carried"], at + l.wallet, MAX_WALLET);
        money_field(&mut b, d, &["Residents", &row, "Bells in the bank"], at + l.bank, MAX_BANK);
        money_field(&mut b, d, &["Residents", &row, "Medals"], at + l.medals, MAX_MEDALS);
        if let Some(coupons) = l.coupons {
            money_field(&mut b, d, &["Residents", &row, "MEOW Coupons"], at + coupons, MAX_COUPONS);
        }
        let mut place = |name: &str, at: usize, count: usize, spare: usize| slots(&mut b, d, name, (p, &who), at, count, spare, (list, &choices));
        place("Pockets", at + l.pockets, 16, 16);
        place("Island box", at + l.island_box, 40, 40);
        place("Dressers", at + l.dressers, 180, SPARE_SLOTS);
        if let Some(lockers) = l.lockers {
            place("Secret storage", lockers + p * LOCKER_SLOTS * 4, LOCKER_SLOTS, SPARE_SLOTS);
        }
    }

    for (i, day) in ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"].iter().enumerate() {
        for (j, half) in ["Morning", "Afternoon"].iter().enumerate() {
            money_field(&mut b, d, &["Turnip prices", day, half], l.turnips + (i * 2 + j) * 8, MAX_TURNIP);
        }
    }
    for i in 0..VILLAGERS {
        let at = l.villagers + i * l.villager;
        let Some(name) = villager_name(u16_at(d, at)) else { continue };
        let row = (i + 1).to_string();
        b.info(&["Villagers", &row, "Name"], name);
        b.info(&["Villagers", &row, "Personality"], PERSONALITIES.get(usize::from(d[at + 2])).copied().unwrap_or("None"));
        b.info(&["Villagers", &row, "Catchphrase"], text(d, at + l.catchphrase, 11));
    }
    let mut doc = b.finish_with(KIND, Checksum::Custom(rehash), Some(apply)).with_note(tx("Close the game first. Wrapped presents and event items are shown but not changed."));
    doc.rule(Arc::new(Packs(l.items)));
    Ok(doc)
}

/// Changes that take more than writing a number in place: a tag says what goes where.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let list = items(Layout::of(d).ok_or("not a known version of the game")?.items);
    let place = |t: &str, kind: char| -> Option<usize> { t.strip_prefix(kind)?.parse().ok() };
    let stack = |id: u16| list.by_id.get(&id).map_or(0, |i| i.stack);
    // Items first, so a count is checked against the item that is there in the end.
    for (tag, name) in chosen {
        let Some(at) = place(tag, 'i') else { continue };
        let slot = d.get_mut(at..at + 4).ok_or("this slot is outside the save")?;
        let id = if name == EMPTY_NAME { EMPTY } else { *list.ids.get(name.as_str()).ok_or("pick an item from the list")? };
        // The number shown stays as it was, down to what the new item allows.
        let had = if stack(u16_at(slot, 0)) > 1 { i64::from(slot[2]) + 1 } else { 1 };
        slot[..2].copy_from_slice(&id.to_le_bytes());
        slot[2] = (had.min(stack(id)).max(1) - 1) as u8;
        slot[3] = 0;
    }
    for (tag, value) in chosen {
        if let Some(at) = place(tag, 'm') {
            MONEY.write(d, at, value.parse().map_err(|_| "this amount must be a whole number")?);
        } else if let Some(at) = place(tag, 'n') {
            let n: i64 = value.parse().map_err(|_| "a count must be a whole number")?;
            let Some(item) = list.by_id.get(&u16_at(d, at)) else {
                if n > 0 {
                    return Err(tx("Choose an item for this slot before its count").into());
                }
                continue;
            };
            if n > item.stack {
                return Err(trf("{0}: one slot holds {1} at most", &[&item.name, &item.stack]));
            }
            if item.stack > 1 {
                d[at + 2] = (n.max(1) - 1) as u8;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put16(d: &mut [u8], at: usize, v: u16) {
        d[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    fn write_text(d: &mut [u8], at: usize, s: &str) {
        for (i, u) in s.encode_utf16().enumerate() {
            put16(d, at + i * 2, u);
        }
    }

    /// A town with one resident, who carries a basket of three apples and an unknown item.
    fn town(l: &Layout) -> Vec<u8> {
        let mut d = vec![0u8; l.size];
        write_text(&mut d, l.town, "Town");
        d[l.fruit] = 1;
        for i in 0..VILLAGERS {
            put16(&mut d, l.villagers + i * l.villager, 0xFFFF);
        }
        put16(&mut d, l.villagers, 0);
        let p = FIRST_PLAYER;
        write_text(&mut d, p + NAME, "Player");
        let lockers = l.lockers.map(|at| (at, LOCKER_SLOTS));
        for (at, n) in [(p + l.pockets, 16), (p + l.island_box, 40), (p + l.dressers, 180)].into_iter().chain(lockers) {
            (0..n).for_each(|i| put16(&mut d, at + i * 4, EMPTY));
        }
        put16(&mut d, p + l.pockets, 0x2018);
        d[p + l.pockets + 2] = 2;
        put16(&mut d, p + l.pockets + 4, 0x4DE7);
        for (at, n) in [(l.wallet, 1234), (l.bank, 5_000_000), (l.medals, 12)] {
            d[p + at + 4..p + at + 7].copy_from_slice(&[7, 9, 5]);
            MONEY.write(&mut d, p + at, n);
        }
        rehash(&mut d);
        d
    }

    #[test]
    fn checksums_match_known_values() {
        assert_eq!(crc(b"123456789", true), 0xE306_9283);
        assert_eq!(crc(b"123456789", false), 0x765E_7680);
    }

    #[test]
    fn blocks_stay_apart_and_inside() {
        for l in &LAYOUTS {
            let mut blocks: Vec<_> = l.blocks().collect();
            blocks.sort_unstable();
            assert!(blocks.windows(2).all(|w| w[0].0 + 4 + w[0].1 <= w[1].0));
            assert!(blocks.iter().all(|b| b.0 + 4 + b.1 <= l.size));
        }
        for c in 0..2 {
            let list = items(c);
            assert_eq!(list.ids.len(), list.by_id.values().filter(|i| i.stack > 0).count(), "every name is its own");
        }
        assert_eq!((villager_name(0), villager_name(0xFFFF)), (Some("Cyrano"), None));
    }

    #[test]
    fn both_versions_edit() {
        for l in &LAYOUTS {
            let d = town(l);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            for (p, v) in [("/Residents/1/Name", Value::from("Player")), ("/Residents/1/Bells carried", 1234.into()), ("/Pockets/1-001/Item", "apples".into()), ("/Pockets/1-001/Count", 3.into()), ("/Villagers/1/Name", "Cyrano".into())] {
                assert_eq!(doc.view.pointer(p), Some(&v), "{p}");
            }
            assert!(!doc.editable.contains_key("/Pockets/1-002/Item"), "an unknown item stays as it is");
            assert!(doc.set("/Residents/1/Bells carried", 100_000.into()).is_err());
            let sets = [
                ("/Residents/1/Bells carried", Value::from(99_999)),
                ("/Residents/1/Medals", 500.into()),
                ("/Town/Native fruit", "Pear".into()),
                ("/Pockets/1-001/Count", 9.into()),
                ("/Pockets/1-003/Item", "golden shovel".into()),
                ("/Pockets/1-003/Count", 1.into()),
                ("/Dressers/1-001/Item", "exotic bed".into()),
                ("/Dressers/1-001/Count", 1.into()),
            ];
            for (p, v) in &sets {
                doc.set(p, v.clone()).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert!(doc.agrees_with(&again));
            for (p, v) in &sets {
                assert_eq!(again.view.pointer(p), Some(v), "{p}");
            }
            // More than a slot holds is refused.
            assert!(doc.set("/Pockets/1-003/Count", 2.into()).is_err());
            assert!(doc.set("/Pockets/1-001/Count", 0.into()).is_err());
            // Emptying a slot takes its count along, and a new item starts at one.
            doc.set("/Pockets/1-001/Item", EMPTY_NAME.into()).unwrap();
            assert_eq!(doc.view.pointer("/Pockets/1-001/Count"), Some(&0.into()));
            assert!(doc.agrees_with(&parse(&doc.to_bytes().unwrap()).unwrap()));
            doc.set("/Pockets/1-001/Item", "apples".into()).unwrap();
            assert_eq!(doc.view.pointer("/Pockets/1-001/Count"), Some(&1.into()));
            assert!(doc.agrees_with(&parse(&doc.to_bytes().unwrap()).unwrap()));
        }
    }

    #[test]
    fn money_reads_as_the_game_writes_it() {
        // 1,234 with the numbers 0x1234 and 5 the game mixes in.
        let raw = [0x1E, 0x71, 0x16, 0x31, 0x34, 0x12, 0x05, 0x90];
        assert_eq!(MONEY.read(&raw, 0), Some(1234));
        let mut d = raw;
        MONEY.write(&mut d, 0, 99_999);
        assert_eq!(MONEY.read(&d, 0), Some(99_999));
        MONEY.write(&mut d, 0, 1234);
        assert_eq!(d, raw);
    }

    #[test]
    fn damage_is_noticed() {
        let mut d = town(&LAYOUTS[0]);
        d[0x9000] ^= 1;
        assert!(parse(&d).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        for l in &LAYOUTS {
            crate::edit_fuzz::edits_hold("garden.dat", &town(l), 10);
        }
    }
}
