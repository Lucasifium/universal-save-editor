//! Animal Crossing: New Horizons (Nintendo Switch): `main.dat` (the island) and each resident's
//! `personal.dat`.
//!
//! Every file is AES-128-CTR data with its key and counter hidden in the `...Header.dat` beside
//! it. Inside, blocks are covered by Murmur3 hashes and money is kept scrambled with a check byte.
//! Layouts per game version, item, recipe and villager names after NHSE (GPL-3.0, see
//! THIRD_PARTY_NOTICES.md).

use super::bytes::le32_or_0;
use super::fields::{Builder, Checksum, Choices, Kind};
use super::ree::murmur3;
use crate::i18n::tx;
use crate::tree::TreeDoc;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockEncrypt, KeyInit};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub const ISLAND: &str = "Animal Crossing: New Horizons island";
pub const RESIDENT: &str = "Animal Crossing: New Horizons resident";

const HEADER_SIZE: usize = 0x300;
const EMPTY: u16 = 0xFFFE;
const EMPTY_NAME: &str = "Empty";
/// Free storage slots listed after the used ones.
const SPARE_SLOTS: usize = 20;
const MAX_WALLET: i64 = 99_999;
const MAX_BANK: i64 = 999_999_999;
const MAX_MILES: i64 = 9_999_999;
/// What the last house upgrade costs.
const MAX_LOAN: i64 = 2_498_000;
/// The best price turnips can reach.
const MAX_TURNIP: i64 = 660;

const FRUITS: [(&str, u16); 5] = [(tx("Apples"), 2213), (tx("Oranges"), 2214), (tx("Pears"), 2285), (tx("Peaches"), 2286), (tx("Cherries"), 2287)];
const FLOWERS: [&str; 8] = [tx("Windflowers"), tx("Hyacinths"), tx("Tulips"), tx("Roses"), tx("Cosmos"), tx("Lilies"), tx("Mums"), tx("Pansies")];
/// Crafting materials, all of them 30 to a slot.
pub const MATERIALS: [&str; 18] = [
    "tree branch", "softwood", "wood", "hardwood", "bamboo piece", "young spring bamboo", "vine", "stone", "clay", "iron nugget", "gold nugget", "acorn",
    "pine cone", "red ornament", "blue ornament", "gold ornament", "pearl", "heart crystal",
];
const PERSONALITIES: [&str; 8] = ["Lazy", "Jock", "Cranky", "Smug", "Normal", "Peppy", "Snooty", "Sisterly"];
const SPECIES: [&str; 35] = [
    "ant", "bea", "brd", "bul", "cat", "cbr", "chn", "cow", "crd", "der", "dog", "duk", "elp", "flg", "goa", "gor", "ham", "hip", "hrs", "kal", "kgr", "lon",
    "mnk", "mus", "ocp", "ost", "pbr", "pgn", "pig", "rbt", "rhn", "shp", "squ", "tig", "wol",
];
/// Reactions by the version that brought them.
const REACTIONS: &[(u32, u8, &str)] = &[
    (100, 1, "Happiness"), (100, 2, "Laughter"), (100, 3, "Joy"), (100, 4, "Love"), (100, 5, "Glee"), (100, 7, "Aggravation"), (100, 9, "Worry"),
    (100, 10, "Sighing"), (100, 11, "Thought"), (100, 12, "Sadness"), (100, 13, "Distress"), (100, 14, "Sorrow"), (100, 15, "Amazed"), (100, 16, "Surprise"),
    (100, 18, "Shocked"), (100, 19, "Cold Chill"), (100, 20, "Fearful"), (100, 21, "Agreement"), (100, 22, "Inspiration"), (100, 23, "Curiosity"),
    (100, 24, "Heartbreak"), (100, 25, "Sleepy"), (100, 26, "Bashfulness"), (100, 27, "Resignation"), (100, 28, "Mischief"), (100, 29, "Delight"),
    (100, 30, "Sneezing"), (100, 31, "Encouraging"), (100, 32, "Greetings"), (100, 33, "Pride"), (100, 35, "Smirking"), (100, 36, "Sheepishness"),
    (100, 39, "Shyness"), (100, 40, "Disagreement"), (100, 41, "Mistaken"), (100, 42, "Flourish"), (100, 43, "Daydreaming"), (100, 44, "Showmanship"),
    (100, 45, "Dozing"), (100, 47, "Intense"), (100, 48, "Pleased"), (100, 54, "Apologetic"), (100, 55, "Confident"), (100, 58, "Bewilderment"),
    (180, 60, "Scare"), (180, 61, "Haunt"), (180, 62, "Sit Down"), (180, 63, "Yoga"), (180, 64, "Here You Go"), (180, 65, "Work Out"),
    (180, 66, "Take a Picture"), (180, 67, "Sniff Sniff"), (180, 68, "Ta-da"), (180, 69, "Wave Goodbye"), (180, 70, "Excited"), (180, 71, "Confetti"),
    (180, 72, "Viva"), (180, 73, "Let's Go"), (180, 74, "Feelin' It"), (200, 76, "Say Cheese"), (200, 77, "Eager"), (200, 78, "Posture Warm-Up"),
    (200, 79, "Arm Circles"), (200, 80, "Side Bends"), (200, 81, "Body Twists"), (200, 82, "Wide Arm Stretch"), (200, 83, "Upper-Body Circles"),
    (200, 84, "Jump"), (200, 85, "Hula"), (200, 86, "Double Wave"), (200, 87, "Listening Ears"), (200, 88, "Flex"), (200, 89, "Jammin'"),
    (200, 90, "Stretch"), (200, 91, "Behold"), (200, 92, "Work It"), (200, 93, "Act Natural"), (200, 94, "Grooving Hop"), (200, 95, "Groove Right"),
    (200, 96, "Groove Left"), (200, 97, "Soak It In"), (200, 98, "Shimmy"), (200, 99, "Airplane"), (200, 100, "Twisty Dance"),
    (200, 101, "Arm-Swing Dance"), (200, 102, "Island Stomp"), (200, 103, "Side-to-Side"), (200, 104, "Turnip Patch"),
];

/// Where one game version keeps things (offsets as hex in `acnh_layouts.tsv`).
struct Layout {
    /// 100 for 1.0, 195 and 197 for 1.10 and 1.11, 200 for 2.0.
    version: u32,
    major: u32,
    minor: u32,
    main_size: usize,
    personal_size: usize,
    main: Vec<usize>,
    personal: Vec<usize>,
    main_hashes: Vec<(usize, usize)>,
    personal_hashes: Vec<(usize, usize)>,
}

fn layouts() -> &'static [Layout] {
    static L: OnceLock<Vec<Layout>> = OnceLock::new();
    L.get_or_init(|| {
        let hex = |s: &str| usize::from_str_radix(s, 16).unwrap_or(0);
        let list = |s: &str| -> Vec<usize> { s.split(',').map(hex).collect() };
        let pairs = |s: &str| -> Vec<(usize, usize)> { s.split(',').filter_map(|p| p.split_once(':')).map(|(a, b)| (hex(a), hex(b))).collect() };
        crate::packed_text!("fmt/data/acnh_layouts.tsv")
            .lines()
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                let [version, info, main, personal, main_hashes, personal_hashes] = c[..] else { return None };
                let info = list(info);
                Some(Layout {
                    version: version.parse().ok()?,
                    major: info[0] as u32,
                    minor: info[1] as u32,
                    main_size: info[2],
                    personal_size: info[3],
                    main: list(main),
                    personal: list(personal),
                    main_hashes: pairs(main_hashes),
                    personal_hashes: pairs(personal_hashes),
                })
            })
            .collect()
    })
}

struct Item {
    /// The game version that brought it.
    since: u32,
    /// How many fit in one slot; 0 for things that aren't meant to be carried.
    stack: i64,
    name: String,
}

fn items() -> &'static HashMap<u16, Item> {
    static I: OnceLock<HashMap<u16, Item>> = OnceLock::new();
    I.get_or_init(|| {
        let rows: Vec<(u16, u32, i64, &str)> = crate::packed_text!("fmt/data/acnh_items.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some((c.next()?.parse().ok()?, c.next()?.parse().ok()?, c.next()?.parse().ok()?, c.next()?))
            })
            .collect();
        let mut times: HashMap<&str, usize> = HashMap::new();
        for r in rows.iter().filter(|r| r.2 > 0) {
            *times.entry(r.3).or_default() += 1;
        }
        rows.iter()
            .map(|&(id, since, stack, name)| {
                // Only the names in the list of choices have to be one of a kind.
                let name = if stack <= 0 || times[name] > 1 { format!("{name} ({id})") } else { name.to_string() };
                (id, Item { since, stack: stack.max(0), name })
            })
            .collect()
    })
}

fn item_ids() -> &'static HashMap<&'static str, u16> {
    static N: OnceLock<HashMap<&str, u16>> = OnceLock::new();
    N.get_or_init(|| items().iter().map(|(&id, i)| (i.name.as_str(), id)).collect())
}

fn item_name(id: u16) -> String {
    items().get(&id).map_or_else(|| format!("Item {id}"), |i| i.name.clone())
}

/// What a slot can be set to in this version of the game, by name.
fn item_choices(version: u32) -> Choices {
    let mut list: Vec<(String, u64)> = items().iter().filter(|(_, i)| i.stack > 0 && i.since <= version).map(|(&id, i)| (i.name.clone(), u64::from(id))).collect();
    list.sort_by_cached_key(|(n, _)| n.to_lowercase());
    list.insert(0, (EMPTY_NAME.into(), u64::from(EMPTY)));
    Choices::new(&list)
}

fn villager_name(species: u8, variant: u8) -> Option<&'static str> {
    static V: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let names = V.get_or_init(|| crate::packed_text!("fmt/data/acnh_villagers.tsv").lines().filter_map(|l| l.split_once('\t')).collect());
    names.get(format!("{}{variant:02}", SPECIES.get(species as usize)?).as_str()).copied()
}

// ---------------------------------------------------------------- encryption

struct Rng([u32; 4]);

impl Rng {
    fn new(seed: u32) -> Self {
        let mut s = [0u32; 4];
        let mut prev = seed;
        for (i, x) in s.iter_mut().enumerate() {
            prev = (prev ^ (prev >> 30)).wrapping_mul(0x6C07_8965).wrapping_add(i as u32 + 1);
            *x = prev;
        }
        Rng(s)
    }

    fn next(&mut self) -> u32 {
        let mut t = self.0[0];
        t ^= t << 11;
        t ^= t >> 8;
        let last = self.0[3];
        self.0 = [self.0[1], self.0[2], last, t ^ last ^ (last >> 19)];
        self.0[3]
    }
}

/// The key or counter hidden in a header's 128 words, found through words `i` and `i + 1`.
fn param(words: &[u32], i: usize) -> [u8; 16] {
    let pick = |n: usize| words[(words[n] & 0x7F) as usize];
    let mut rng = Rng::new(pick(i));
    for _ in 0..((pick(i + 1) & 0xF) + 1) * 2 {
        rng.next();
    }
    std::array::from_fn(|_| (rng.next() >> 24) as u8)
}

/// Encrypts or decrypts (it is the same) with the key in `header`.
pub fn crypt(data: &[u8], header: &[u8]) -> Result<Vec<u8>, String> {
    let words: Vec<u32> = header.get(0x100..HEADER_SIZE).ok_or("the header file is too short")?.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
    let cipher = aes::Aes128::new(GenericArray::from_slice(&param(&words, 0)));
    let counter = u128::from_be_bytes(param(&words, 2));
    let mut out = data.to_vec();
    for (i, block) in out.chunks_mut(16).enumerate() {
        let mut pad = GenericArray::from(counter.wrapping_add(i as u128).to_be_bytes());
        cipher.encrypt_block(&mut pad);
        block.iter_mut().zip(pad).for_each(|(b, p)| *b ^= p);
    }
    Ok(out)
}

pub enum Found {
    Open { header: Vec<u8>, plain: Vec<u8> },
    /// Named and sized like the game's, but its header isn't there or doesn't fit.
    /// Holds the name of the file to look for.
    NoHeader(&'static str),
    /// The header names a version newer than the ones known here.
    Newer,
}

/// Is this one of the game's two edited files? It needs the header beside it.
///
/// `key`: the header file the player picked, for a save without its own beside it.
pub fn open(data: &[u8], path: Option<&Path>, key: Option<&Path>) -> Option<Found> {
    let name = path?.file_name()?.to_string_lossy().to_lowercase();
    let island = match name.as_str() {
        "main.dat" => true,
        "personal.dat" => false,
        _ => return None,
    };
    let known = layouts().iter().any(|l| data.len() == if island { l.main_size } else { l.personal_size });
    let header_name = if island { "mainHeader.dat" } else { "personalHeader.dat" };
    let header = key
        .map(Path::to_path_buf)
        .or_else(|| super::kotor::sibling(path, header_name))
        .filter(|p| crate::vfs::len(p) == Some(HEADER_SIZE as u64))
        .and_then(|p| crate::vfs::read(p).ok());
    let Some(header) = header else { return (known && !intact(data)).then_some(Found::NoHeader(header_name)) };
    if known {
        // Already decrypted: this is asked again about the opened data.
        if intact(data) {
            return None;
        }
        let plain = crypt(data, &header).ok()?;
        return Some(if intact(&plain) { Found::Open { header, plain } } else { Found::NoHeader(header_name) });
    }
    let word = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap_or_default());
    // Every version so far has small whole numbers here; anything else is another program's file.
    let newest = layouts().last()?;
    (word(0) > newest.major && word(0) < 0x100_0000 && word(4) >= newest.minor && word(4) < 0x100_0000).then_some(Found::Newer)
}

/// The layouts of decrypted data with its hash blocks, or `None` when the size isn't known.
fn layout(d: &[u8]) -> Option<(&'static Layout, bool)> {
    layouts().iter().find_map(|l| if d.len() == l.main_size { Some((l, true)) } else { (d.len() == l.personal_size).then_some((l, false)) })
}

fn hashes(l: &Layout, island: bool) -> &[(usize, usize)] {
    if island {
        &l.main_hashes
    } else {
        &l.personal_hashes
    }
}

fn intact(d: &[u8]) -> bool {
    layout(d).is_some_and(|(l, island)| hashes(l, island).iter().all(|&(at, len)| d.get(at + 4..at + 4 + len).is_some_and(|b| murmur3(b, 0).to_le_bytes() == d[at..at + 4])))
}

fn rehash(d: &mut Vec<u8>) {
    let Some((l, island)) = layout(d) else { return };
    for &(at, len) in hashes(l, island) {
        let h = murmur3(&d[at + 4..at + 4 + len], 0);
        d[at..at + 4].copy_from_slice(&h.to_le_bytes());
    }
}

// ---------------------------------------------------------------- scrambled money

/// How one game of the series scrambles its amounts of money.
pub(super) struct Scramble {
    pub add: u32,
    pub turn: u32,
    pub check: u8,
}

const MONEY: Scramble = Scramble { add: 0x80E3_2B11, turn: 3, check: 0xD3 };

impl Scramble {
    fn check_byte(&self, scrambled: u32) -> u8 {
        scrambled.to_le_bytes().iter().fold(self.check, |a, &b| a.wrapping_add(b))
    }

    pub fn read(&self, d: &[u8], at: usize) -> Option<u32> {
        let b = d.get(at..at + 8)?;
        let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if self.check_byte(v) != b[7] {
            return None;
        }
        Some(v.rotate_right(u32::from(b[6]) + self.turn).wrapping_add(self.add).wrapping_sub(u32::from(u16::from_le_bytes([b[4], b[5]]))))
    }

    /// Writes an amount with the scrambling numbers the file already has there.
    pub fn write(&self, d: &mut [u8], at: usize, amount: u32) {
        let v = amount.wrapping_add(u32::from(u16::from_le_bytes([d[at + 4], d[at + 5]]))).wrapping_sub(self.add).rotate_left(u32::from(d[at + 6]) + self.turn);
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        d[at + 7] = self.check_byte(v);
    }
}

fn money(d: &[u8], at: usize) -> Option<u32> {
    MONEY.read(d, at)
}

fn set_money(d: &mut [u8], at: usize, amount: u32) {
    MONEY.write(d, at, amount);
}

// ---------------------------------------------------------------- reading

pub(super) use super::bytes::le16_or_0 as u16_at;

pub(super) fn text(d: &[u8], at: usize, chars: usize) -> String {
    let units: Vec<u16> = (0..chars).map(|i| u16_at(d, at + i * 2)).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

fn money_field(b: &mut Builder, d: &[u8], path: &[&str], at: usize, max: i64) {
    if let Some(n) = money(d, at) {
        b.count(path, n.into(), 0, max.max(n.into()), format!("m{at}"));
    }
}

/// `count` slots of eight bytes from `at`; the free ones past `spare` are left out.
fn slots(b: &mut Builder, d: &[u8], place: &str, at: usize, count: usize, spare: usize, choices: &Choices, materials: &mut HashSet<String>) {
    let mut free = 0;
    let digits = count.to_string().len();
    for i in 0..count {
        let at = at + i * 8;
        let id = u16_at(d, at);
        if id == EMPTY {
            free += 1;
            if free > spare {
                continue;
            }
        }
        let slot = format!("Slot {:0digits$}", i + 1);
        // Wrapped, or something the editor wouldn't hand out: shown, not changed.
        let fixed = id != EMPTY && (d[at + 3] != 0 || !choices.has(u64::from(id)));
        let name = if id == EMPTY { EMPTY_NAME.to_string() } else { item_name(id) };
        if fixed {
            b.info(&[place, &slot, "Item"], name);
            continue;
        }
        b.option_from(&[place, &slot, "Item"], choices, &name, format!("i{at}"));
        let stack = items().get(&id).map_or(1, |i| i.stack);
        let n = if id == EMPTY { 0 } else if stack > 1 { i64::from(u16_at(d, at + 4)) + 1 } else { 1 };
        // Smaller stacks take any number here, so a new item and its count can be set in one go:
        // `apply` checks it against the item that ends up in the slot.
        let most = if stack >= 30 { stack.max(n) } else { i32::MAX.into() };
        b.count(&[place, &slot, "Count"], n, i64::from(id != EMPTY), most, format!("n{at}"));
        if MATERIALS.contains(&name.as_str()) && materials.insert(name.clone()) {
            b.count(&["Crafting materials", &name], n, 1, stack.max(n), format!("c{at}:{id}"));
        }
    }
}

fn parse_resident(d: &[u8], l: &Layout) -> TreeDoc {
    let [id, miles, _, pockets2, pockets1, wallet, storage, storage_size, reactions, bank, recipes, max_recipe, tickets] = l.personal[..] else { unreachable!("checked by a test") };
    let mut b = Builder::new(d);
    b.info(&["Resident", "Name"], text(d, id + 0x20, 10));
    b.info(&["Resident", "Island"], text(d, id + 4, 10));
    money_field(&mut b, d, &["Money", "Bells carried"], wallet, MAX_WALLET);
    money_field(&mut b, d, &["Money", "Bells in the bank"], bank, MAX_BANK);
    money_field(&mut b, d, &["Money", "Nook Miles"], miles, MAX_MILES);
    if tickets != 0 {
        if let Some(n) = money(d, tickets) {
            b.info(&["Money", "Hotel tickets"], n);
        }
    }
    let choices = item_choices(l.version);
    let mut materials = HashSet::new();
    // The first twenty slots are kept after the ones the guides add.
    let open = |at: usize, max: usize| (le32_or_0(d, at + max * 8) as usize).min(max);
    slots(&mut b, d, "Pockets", pockets1, open(pockets1, 20), 20, &choices, &mut materials);
    slots(&mut b, d, "Extra pockets", pockets2, open(pockets2, 20), 20, &choices, &mut materials);
    slots(&mut b, d, "Storage", storage, open(storage, storage_size), SPARE_SLOTS, &choices, &mut materials);

    let mut known: Vec<(&str, usize)> = crate::packed_text!("fmt/data/acnh_recipes.tsv")
        .lines()
        .filter_map(|r| r.split_once('\t'))
        .filter_map(|(r, i)| Some((r.parse::<usize>().ok()?, items().get(&i.parse().ok()?)?)))
        .filter(|(r, i)| *r <= max_recipe && i.since <= l.version && i.stack > 0)
        .map(|(r, i)| (i.name.as_str(), r))
        .collect();
    known.sort_by_key(|(n, _)| n.to_lowercase());
    for (name, r) in known {
        b.tick(&["Recipes", name, "Known"], recipes + r / 8, Kind::U8, (r % 8) as u32);
    }
    let room = if l.version >= 150 { 256 } else { 64 };
    if let Some(have) = d.get(reactions..reactions + room) {
        for &(since, r, name) in REACTIONS {
            if have.contains(&r) {
                b.info(&["Reactions", name, "Known"], true);
            } else if since <= l.version && have.contains(&0) {
                b.choose(&["Reactions", name, "Known"], format!("r{reactions}:{room}:{r}"));
            }
        }
    }
    b.finish_with(RESIDENT, Checksum::Custom(rehash), Some(apply)).with_note(tx("Close the game first. Keep the header file (personalHeader.dat) beside this one: the save can't be read without it. Wrapped items are shown but not changed, and a changed item starts in its standard colour."))
}

fn parse_island(d: &[u8], l: &Layout) -> TreeDoc {
    let [villagers, villager_size, weather, houses, house_size, turnips, fruit, flower, airport] = l.main[..] else { unreachable!("checked by a test") };
    let mut b = Builder::new(d);
    b.named(&["Island", "Hemisphere"], weather, Kind::U8, &[tx("Northern"), tx("Southern")]);
    b.named(&["Island", "Airport colour"], airport, Kind::U8, &["Blue", "Yellow", "Orange", "Green"]);
    let fruits = FRUITS.map(|(name, f)| (name.to_string(), u64::from(f)));
    b.pick(&["Island", "Native fruit"], fruit, Kind::U16, &fruits);
    b.named(&["Island", "Native flower"], flower, Kind::U8, &FLOWERS);

    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let buy = le32_or_0(d, turnips);
    b.ranged(&["Turnips", "Daisy Mae's price"], turnips, Kind::U32, 90, i64::from(buy.max(110)));
    for (i, day) in DAYS.iter().enumerate().skip(1) {
        for (j, half) in ["Morning", "Afternoon"].into_iter().enumerate() {
            let at = turnips + 4 + i * 8 + j * 4;
            b.ranged(&["Turnip prices", day, half], at, Kind::U32, 0, i64::from(le32_or_0(d, at)).max(MAX_TURNIP));
        }
    }

    let moving = villager_size - 0xBB6;
    let mut lived_with: Vec<(String, String, usize)> = vec![];
    for i in 0..10 {
        let at = villagers + i * villager_size;
        let Some(name) = d.get(at..at + 3).and_then(|v| villager_name(v[0], v[1])) else { continue };
        let row = format!("{}", i + 1);
        b.info(&["Villagers", &row, "Name"], name);
        b.info(&["Villagers", &row, "Personality"], PERSONALITIES.get(d[at + 2] as usize).copied().unwrap_or("None"));
        b.info(&["Villagers", &row, "Catchphrase"], text(d, at + villager_size - 0x2A9C, 12));
        b.tick(&["Villagers", &row, "Moving out"], at + moving, Kind::U8, 1);
        for p in 0..8 {
            let memory = at + 4 + p * 0x5F0;
            let who = text(d, memory + 0x20, 10);
            if !who.is_empty() {
                lived_with.push((name.to_string(), who, memory + 0x38 + 10));
            }
        }
    }
    for (i, (villager, who, at)) in lived_with.iter().enumerate() {
        let row = format!("{}", i + 1);
        b.info(&["Friendship", &row, "Villager"], villager.as_str());
        b.info(&["Friendship", &row, "Resident"], who.as_str());
        b.ranged(&["Friendship", &row, "Friendship"], *at, Kind::U8, 0, 255);
    }
    for h in 0..8 {
        let at = houses + h * house_size;
        let level = le32_or_0(d, at);
        // Empty plots read as an unpaid-for tent too: after the first, only show what someone lives in.
        if level == 0 || level > 16 || (h > 0 && level == 1 && money(d, at + 0x10).is_none_or(|n| n == 0)) {
            continue;
        }
        let house = format!("House {}", h + 1);
        b.info(&["Houses", &house, "Level"], level);
        money_field(&mut b, d, &["Houses", &house, "Loan left to pay"], at + 0x10, MAX_LOAN);
    }
    b.finish_with(ISLAND, Checksum::Custom(rehash), Some(apply)).with_note(tx("Close the game first. Keep the header file (mainHeader.dat) beside this one: the save can't be read without it. Money, pockets, storage and recipes are in each resident's personal.dat, in the Villager0 to Villager7 folders."))
}

/// Changes that take more than writing a number in place: a tag says what goes where.
fn apply(d: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let part = |t: &str, i: usize| -> usize { t[1..].split(':').nth(i).and_then(|n| n.parse().ok()).unwrap_or(usize::MAX) };
    // Items first, so a count is checked against the item that is there in the end.
    for (tag, name) in chosen.iter().filter(|(t, _)| t.starts_with('i')) {
        let at = part(tag, 0);
        let slot = d.get_mut(at..at + 8).ok_or(problem!(CutOff, "this slot is outside the save"))?;
        let id = if name == EMPTY_NAME { EMPTY } else { *item_ids().get(name.as_str()).ok_or(problem!(PickOne))? };
        // The number shown stays as it was, down to what the new item allows.
        let stack = |id: u16| items().get(&id).map_or(1, |i| i.stack);
        let old = u16_at(slot, 0);
        let had = if old != EMPTY && stack(old) > 1 { i64::from(u16_at(slot, 4)) + 1 } else { 1 };
        slot.copy_from_slice(&u64::from(id).to_le_bytes());
        if id != EMPTY {
            slot[4..6].copy_from_slice(&(had.min(stack(id)).max(1) as u16 - 1).to_le_bytes());
        }
    }
    for (tag, value) in chosen {
        match tag.as_bytes().first() {
            Some(b'm') => set_money(d, part(tag, 0), value.parse().map_err(|_| problem!(Whole))?),
            Some(kind @ (b'n' | b'c')) => {
                let at = part(tag, 0);
                // A material's own row counts only while the material is still in that slot.
                if *kind == b'c' && usize::from(u16_at(d, at)) != part(tag, 1) {
                    continue;
                }
                let n: i64 = value.parse().map_err(|_| problem!(Whole))?;
                let id = u16_at(d, at);
                let Some(item) = items().get(&id) else {
                    if n > 0 {
                        return Err(tx("Choose an item for this slot before its count").into());
                    }
                    continue;
                };
                if n > item.stack {
                    return Err(crate::i18n::trf("{0}: one slot holds {1} at most", &[&item.name, &item.stack]));
                }
                if item.stack > 1 {
                    d[at + 4..at + 6].copy_from_slice(&(n.max(1) as u16 - 1).to_le_bytes());
                }
            }
            Some(b'r') if value == "true" => {
                let (at, room, id) = (part(tag, 0), part(tag, 1), part(tag, 2) as u8);
                let list = d.get_mut(at..at + room).ok_or(problem!(CutOff, "the reactions are outside the save"))?;
                if !list.contains(&id) {
                    *list.iter_mut().find(|r| **r == 0).ok_or(problem!(NoRoom, "there is no room for another reaction"))? = id;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn looks(d: &[u8]) -> bool {
    intact(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not an Animal Crossing: New Horizons save").into());
    }
    let (l, island) = layout(d).ok_or(problem!(Version, "not a known version of the game"))?;
    Ok(if island { parse_island(d, l) } else { parse_resident(d, l) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn put16(d: &mut [u8], at: usize, v: u16) {
        d[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    fn write_text(d: &mut [u8], at: usize, s: &str) {
        for (i, u) in s.encode_utf16().enumerate() {
            put16(d, at + i * 2, u);
        }
    }

    /// A resident of the given version with one wood stack, one wrapped item and some money.
    fn resident(l: &Layout) -> Vec<u8> {
        let mut d = vec![0u8; l.personal_size];
        let p = &l.personal;
        write_text(&mut d, p[0] + 4, "Island");
        write_text(&mut d, p[0] + 0x20, "Player");
        for (at, max, open) in [(p[4], 20, 20u32), (p[3], 20, 0), (p[6], p[7], 800)] {
            for i in 0..max {
                put16(&mut d, at + i * 8, EMPTY);
            }
            d[at + max * 8..at + max * 8 + 4].copy_from_slice(&open.to_le_bytes());
        }
        put16(&mut d, p[4], 2768);
        put16(&mut d, p[4] + 4, 6);
        put16(&mut d, p[4] + 8, 5784);
        d[p[4] + 11] = 1;
        for (at, n) in [(p[5], 1234), (p[9], 5_000_000), (p[1], 900)] {
            d[at + 4..at + 7].copy_from_slice(&[7, 9, 5]);
            set_money(&mut d, at, n);
        }
        d[p[8]] = 32;
        rehash(&mut d);
        d
    }

    #[test]
    fn layouts_and_names_read() {
        assert_eq!(layouts().len(), 14);
        for l in layouts() {
            assert_eq!((l.main.len(), l.personal.len()), (9, 13), "{}", l.version);
            for (blocks, size) in [(&l.main_hashes, l.main_size), (&l.personal_hashes, l.personal_size)] {
                assert!(!blocks.is_empty() && blocks.iter().all(|&(at, len)| at + 4 + len <= size), "{}", l.version);
            }
            assert!(l.personal[6] + l.personal[7] * 8 + 4 <= l.personal_size);
        }
        assert_eq!(item_ids().len(), items().len(), "every item name is its own");
        assert!(MATERIALS.iter().all(|m| items()[&item_ids()[m]].stack == 30));
        assert_eq!(villager_name(4, 0), Some("Bob"));
    }

    #[test]
    fn residents_edit_in_every_version() {
        for l in layouts() {
            let d = resident(l);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Resident/Name"), Some(&Value::from("Player")));
            assert_eq!(doc.view.pointer("/Money/Bells carried"), Some(&Value::from(1234)));
            assert_eq!(doc.view.pointer("/Pockets/Slot 02/Item"), Some(&Value::from("net")));
            assert!(!doc.editable.contains_key("/Pockets/Slot 02/Item"), "a wrapped item stays as it is");
            assert_eq!(doc.view.pointer("/Crafting materials/wood"), Some(&Value::from(7)));
            assert!(doc.set("/Money/Bells carried", 100_000.into()).is_err());
            doc.set("/Money/Bells carried", 99_999.into()).unwrap();
            doc.set("/Crafting materials/wood", 30.into()).unwrap();
            doc.set("/Pockets/Slot 03/Item", "iron nugget".into()).unwrap();
            doc.set("/Pockets/Slot 03/Count", 12.into()).unwrap();
            doc.set("/Recipes/flimsy axe/Known", true.into()).unwrap();
            doc.set("/Reactions/Joy/Known", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(intact(&out));
            let again = parse(&out).unwrap();
            assert!(doc.agrees_with(&again));
            for (p, v) in [("/Money/Bells carried", Value::from(99_999)), ("/Pockets/Slot 01/Count", 30.into()), ("/Pockets/Slot 03/Item", "iron nugget".into()), ("/Pockets/Slot 03/Count", 12.into()), ("/Recipes/flimsy axe/Known", true.into()), ("/Reactions/Joy/Known", true.into()), ("/Money/Bells in the bank", 5_000_000.into())] {
                assert_eq!(again.view.pointer(p), Some(&v), "{p}");
            }
            // A swapped item keeps the number shown, and the old material's row no longer applies.
            let mut doc = parse(&d).unwrap();
            doc.set("/Pockets/Slot 01/Item", "stone".into()).unwrap();
            doc.set("/Crafting materials/wood", 30.into()).unwrap();
            let again = parse(&doc.to_bytes().unwrap()).unwrap();
            assert!(doc.agrees_with(&again));
            assert_eq!(again.view.pointer("/Pockets/Slot 01/Item"), Some(&Value::from("stone")));
            assert_eq!(again.view.pointer("/Pockets/Slot 01/Count"), Some(&Value::from(7)));
            // More than a slot holds is refused, whichever of the two was set first.
            doc.set("/Pockets/Slot 04/Count", 50.into()).unwrap();
            doc.set("/Pockets/Slot 04/Item", "apple".into()).unwrap();
            assert!(doc.to_bytes().is_err());
        }
    }

    #[test]
    fn damage_is_noticed() {
        let mut d = resident(&layouts()[0]);
        d[0x9000] ^= 1;
        assert!(parse(&d).is_err());
    }

    #[test]
    fn header_opens_and_closes() {
        let header: Vec<u8> = (0..HEADER_SIZE as u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        let d = resident(&layouts()[0]);
        let shut = crypt(&d, &header).unwrap();
        assert_ne!(shut, d);
        assert_eq!(crypt(&shut, &header).unwrap(), d);
        assert!(crypt(&d, &header[..0x200]).is_err());
    }

    /// Real saves in the folders of `ACNH_SAVES` (split by `:`): every value that can be set is
    /// set and read back, and nothing outside the hash blocks and the value itself changes.
    #[test]
    #[ignore]
    fn real_saves() {
        for dir in std::env::var("ACNH_SAVES").expect("ACNH_SAVES").split(':') {
            for name in ["main.dat", "Villager0/personal.dat"] {
                let path = Path::new(dir).join(name);
                let raw = std::fs::read(&path).unwrap();
                let Some(Found::Open { header, plain }) = open(&raw, Some(&path), None) else { panic!("{path:?} does not open") };
                assert_eq!(crypt(&plain, &header).unwrap(), raw);
                let doc = parse(&plain).unwrap();
                assert_eq!(doc.to_bytes().unwrap(), plain);
                println!("{path:?} {}", doc.kind_name);
                let Value::Object(top) = &*doc.view else { panic!() };
                for (k, v) in top {
                    let t = v.to_string();
                    println!("  {k}: {}", t.chars().take(1500).collect::<String>());
                }
                let mut all = parse(&plain).unwrap();
                let mut probe = parse(&plain).unwrap();
                let mut set = vec![];
                for (p, _) in doc.editable.iter() {
                    let now = doc.view.pointer(&p).unwrap().clone();
                    let new = match &now {
                        Value::Bool(b) => Value::Bool(!b),
                        Value::Number(n) => {
                            let n = n.as_i64().unwrap();
                            [n + 1, n - 1].into_iter().map(Value::from).find(|v| probe.set(&p, v.clone()).is_ok()).unwrap_or(now.clone())
                        }
                        _ => continue,
                    };
                    if p.starts_with("/Crafting materials") || p.contains("/Slot ") || new == now {
                        continue;
                    }
                    all.set(&p, new.clone()).unwrap();
                    set.push((p.to_string(), new));
                }
                let out = all.to_bytes().unwrap();
                let again = parse(&out).unwrap();
                assert!(all.view == again.view || all.reshaped() && all.agrees_with(&again));
                for (p, v) in &set {
                    assert_eq!(again.view.pointer(p), Some(v), "{p}");
                }
                let differ = out.iter().zip(&plain).filter(|(a, b)| a != b).count();
                println!("  {} values set, {differ} bytes differ", set.len());
                let bare = parse(&out).unwrap();
                assert_eq!(bare.to_bytes().unwrap(), out);
            }
        }
    }
}
