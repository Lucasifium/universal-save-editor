//! GameCube, Nintendo 64, PlayStation 2 and Dreamcast games of `consoles`, and Yoshi's Woolly World.
//! A GameCube
//! save is the single file (`.gci`) that a memory card manager or an emulator makes.

use super::bytes::{be32, le32_or_0, put32};
use super::consoles::{has, one, Game};
use super::fields::{read, Builder, Checksum, Kind};
use super::gcsave;

pub const PIKMIN_2: &str = "Pikmin 2 save";
pub const ADVENTURES: &str = "Star Fox Adventures save";
pub const GOD_HAND: &str = "God Hand save";
pub const NXC: &str = "Namco x Capcom save";
pub const PARALLEL: &str = "Driver: Parallel Lines save";
pub const WOOLLY: &str = "Yoshi's Woolly World save";
pub const GAUNTLET: &str = "Gauntlet Legends save";
pub const STONES: &str = "Power Stone 2 save";
pub const MISCHIEF: &str = "Mischief Makers save";
pub const REPLOIDS: [&str; 4] = ["Mega Man Zero save", "Mega Man Zero 2 save", "Mega Man Zero 3 save", "Mega Man Zero 4 save"];
pub const JOE: &str = "Viewtiful Joe save";

/// What the memory card says about the file.
const HEADER: usize = 0x40;

pub(super) fn games() -> Vec<Game> {
    let game = |key, kind, slots, more, seal| Game { key, kind, slots, more, seal };
    vec![
        game("pk2", PIKMIN_2, expeditions, |_, _| {}, Checksum::Against(seal_expeditions)),
        game("sfa", ADVENTURES, foxes, fox, Checksum::Against(seal_foxes)),
        game("vjoe", JOE, reels, joe, Checksum::Against(seal_reels)),
        game("nxc", NXC, |d| one(d.len() == 0x8000 && le32_or_0(d, 0) == 1 && le32_or_0(d, 0x7FFC) == all_words(d)), |_, _| {}, Checksum::Custom(|d| {
            let sum = all_words(d);
            put32(d, 0x7FFC, sum);
        })),
        game("dpl", PARALLEL, |d| one(d.len() == 6496 && le32_or_0(d, 0) == lines_sum(d)), |_, _| {}, Checksum::Custom(|d| {
            let sum = lines_sum(d);
            put32(d, 0, sum);
        })),
        game("gaunt", GAUNTLET, |d| one(legend(d).is_some()), hero, Checksum::Custom(|d| {
            let sum = legend_sum(d);
            put32(d, LEGEND_SUM, sum);
        })),
        game("ps2dc", STONES, |d| one(d.len() == 0xA00 && has(d, 0, b"POWERSTONE2 DAT POWERSTONE2 DAT") && le32_or_0(d, 0x48) == 0x6D0), |_, _| {}, Checksum::None),
        game("misch", MISCHIEF, |d| one(matches!(d.len(), 512 | 2048 | 0x4_8800) && has(d, 0, b"TREA0722")), |_, _| {}, Checksum::None),
        game("mmz1", REPLOIDS[0], |d| missions(d, 0), |b, d| crystals(b, d, 0), Checksum::Against(|d, old| seal_missions(d, old, 0))),
        game("mmz2", REPLOIDS[1], |d| missions(d, 1), |b, d| crystals(b, d, 1), Checksum::Against(|d, old| seal_missions(d, old, 1))),
        game("mmz3", REPLOIDS[2], |d| missions(d, 2), |b, d| crystals(b, d, 2), Checksum::Against(|d, old| seal_missions(d, old, 2))),
        game("mmz4", REPLOIDS[3], |d| missions(d, 3), |b, d| crystals(b, d, 3), Checksum::Against(|d, old| seal_missions(d, old, 3))),
        game("yww", WOOLLY, |d| one(woolly(d).is_some()), wool, Checksum::None),
        game("gh", GOD_HAND, |d| one(hand_sum(d).is_some_and(|sum| has(d, HAND_SUM, &sum))), |b, d| {
            b.ranged(&["Status", "Health"], 0xA4, Kind::U32, 0, le32_or_0(d, 0xA0).into());
        }, Checksum::Custom(|d| {
            if let Some(sum) = hand_sum(d) {
                d[HAND_SUM..HAND_SUM + 8].copy_from_slice(&sum);
            }
        })),
    ]
}

/// Every GameCube and Nintendo 64 file is big-endian; Viewtiful Joe is on the PlayStation 2 too.
pub(super) fn big(key: &str, d: &[u8]) -> bool {
    matches!(key, "pk2" | "sfa" | "misch") || matches!((key, d.len()), ("vjoe", 0x8040) | ("yww", 0x6000)) || key == "mmz4" && is_turned(d)
}

/// Pikmin 2: four blocks for three slots. A save goes to a free block, and the old one of the slot
/// is then let go.
const BLOCK: usize = 0xC000;
const BLOCKS: usize = HEADER + 0x6000;
const POKOS: usize = 0x834;
/// Where the Onions and the ship start in a block: leaf, bud and flower of each color.
const ONIONS: usize = 0x479;
/// The totals in the file menu, in the order of the Onions: Blue, Red, Yellow, Purple, White.
const TOTALS: [usize; 5] = [0x1C, 0x18, 0x20, 0x28, 0x24];

fn good_block(b: &[u8]) -> bool {
    has(b, 0, b"PlVa0003") && has(b, 0x40, b"900j") && b[8] < 3 && be32(b, 0x7E3) == 5 && be32(b, BLOCK - 4) == gcsave::sum(b)
}

fn expeditions(d: &[u8]) -> Vec<(String, usize)> {
    if d.len() != BLOCKS + 4 * BLOCK || !has(d, 0, b"GPV") {
        return vec![];
    }
    let good: Vec<usize> = (0..4).map(|i| BLOCKS + i * BLOCK).filter(|&at| good_block(&d[at..at + BLOCK])).collect();
    let of = |slot| good.iter().copied().filter(|at| d[at + 8] == slot).max_by_key(|at| be32(d, at + 0x10));
    (0..3).filter_map(|slot| Some((format!("Slot {}", slot + 1), of(slot)?))).collect()
}

fn seal_expeditions(d: &mut Vec<u8>, old: &[u8]) {
    for (_, at) in expeditions(old) {
        let (block, old) = (&mut d[at..at + BLOCK], &old[at..at + BLOCK]);
        if *block == *old {
            continue;
        }
        for (i, total) in TOTALS.into_iter().enumerate() {
            let count = |b: &[u8]| (0..3).fold(0u32, |n, k| n.wrapping_add(be32(b, ONIONS + i * 12 + k * 4)));
            let now = be32(block, total).wrapping_add(count(block)).wrapping_sub(count(old));
            block[total..total + 4].copy_from_slice(&now.to_be_bytes());
        }
        block.copy_within(POKOS..POKOS + 4, 0x2C);
        let sum = gcsave::sum(block);
        block[BLOCK - 4..].copy_from_slice(&sum.to_be_bytes());
    }
}

/// Star Fox Adventures: the three slots are kept twice, and the second one is only read when the
/// first is damaged.
const IMAGE: usize = 0x2000;
const IMAGES: [usize; 2] = [HEADER + IMAGE, HEADER + 2 * IMAGE];
const SLOTS: usize = 0xA50;
const SLOT: usize = 0x6EC;
/// Fox comes after Krystal.
const FOX: usize = 12;
const TRICKY: usize = 24;

fn image_sum(image: &[u8]) -> u64 {
    let words = image[..IMAGE - 8].chunks_exact(8).map(|w| w.iter().fold(0u64, |n, b| n << 8 | u64::from(*b)));
    let (mixed, added) = words.fold((0, 1u64), |(x, a), w| (x ^ w, a.wrapping_add(w)));
    mixed ^ added.wrapping_add(13)
}

fn image(d: &[u8]) -> Option<usize> {
    if d.len() != HEADER + 3 * IMAGE || !has(d, 0, b"GSA") {
        return None;
    }
    IMAGES.into_iter().find(|&at| d[at + IMAGE - 8..at + IMAGE] == image_sum(&d[at..at + IMAGE]).to_be_bytes())
}

fn foxes(d: &[u8]) -> Vec<(String, usize)> {
    let Some(image) = image(d) else { return vec![] };
    // A slot in use has a life for both, three hearts at the least.
    (0..3).map(|i| (format!("Slot {}", i + 1), image + SLOTS + i * SLOT)).filter(|(_, at)| d[at + 1] >= 12 && d[at + FOX + 1] >= 12).collect()
}

fn fox(b: &mut Builder, d: &[u8]) {
    for (slot, at) in foxes(d) {
        // Kept in quarters. More hearts leave the health as it is, fewer would not.
        let hearts = i64::from(d[at + FOX + 1] / 4);
        b.count(&["Status", "Heart containers", &slot], hearts, hearts, hearts.max(7), format!("q:{}", at + FOX + 1));
        let mut upto = |what: &str, at: usize, kind: Kind, lo: i64, most: i64| {
            b.ranged(&["Status", what, &slot], at, kind, lo, most);
        };
        upto("Health (4 per heart)", at + FOX, Kind::U8, 1, d[at + FOX + 1].into());
        upto("Magic", at + FOX + 4, Kind::U16, 0, u16::from_be_bytes([d[at + FOX + 6], d[at + FOX + 7]]).into());
        upto("BafomDads", at + FOX + 9, Kind::U8, 0, d[at + FOX + 10].into());
        upto("Tricky's energy", at + TRICKY, Kind::U8, 0, d[at + TRICKY + 1].into());
    }
}

fn seal_foxes(d: &mut Vec<u8>, old: &[u8]) {
    let Some(from) = image(old).filter(|_| d[..] != *old) else { return };
    let sum = image_sum(&d[from..from + IMAGE]);
    d[from + IMAGE - 8..from + IMAGE].copy_from_slice(&sum.to_be_bytes());
    let whole = d[from..from + IMAGE].to_vec();
    IMAGES.into_iter().for_each(|at| d[at..at + IMAGE].copy_from_slice(&whole));
}

/// Viewtiful Joe: nine slots behind the pictures of the memory card, and a copy of them all.
const REELS: usize = 0x2800;
const REEL: usize = 0x400;
const COPY: usize = 0x2C00;

/// How one version of the game keeps its slots.
struct Cinema {
    first: usize,
    /// What the words of a slot mix to, with the sum at 8 among them: the day the game was finished.
    mark: u32,
    /// Revival has an extra word near the start of a slot.
    more: usize,
    word: fn([u8; 4]) -> u32,
}

fn cinema(d: &[u8]) -> Option<Cinema> {
    let revival = |first, word| Cinema { first, mark: 0x2003_1028, more: 4, word };
    match d.len() {
        0x8000 if d.starts_with(b"VIEWTIFUL JOE") => Some(revival(REELS, u32::from_le_bytes)),
        0x8040 if has(d, 0, b"GVFJ") => Some(revival(HEADER + REELS, u32::from_be_bytes)),
        0x8040 if has(d, 0, b"GVJ") => Some(Cinema { first: HEADER + REELS, mark: 0x2003_0528, more: 0, word: u32::from_be_bytes }),
        _ => None,
    }
}

impl Cinema {
    fn mixed(&self, slot: &[u8]) -> u32 {
        slot.chunks_exact(4).fold(0, |x, w| x ^ (self.word)([w[0], w[1], w[2], w[3]]))
    }
}

fn reels(d: &[u8]) -> Vec<(String, usize)> {
    let Some(c) = cinema(d) else { return vec![] };
    let used = |at: usize| d[at..at + 8].iter().any(|b| *b != 0) && c.mixed(&d[at..at + REEL]) == c.mark;
    (0..9).map(|i| (format!("Slot {}", i + 1), c.first + i * REEL)).filter(|s| used(s.1)).collect()
}

fn joe(b: &mut Builder, d: &[u8]) {
    let Some(c) = cinema(d) else { return };
    let big = b.big_endian;
    let number = |at, kind| read(d, at, kind, big).and_then(|v| v.as_i64()).unwrap_or(0);
    for (slot, at) in reels(d) {
        let at = at + c.more;
        b.ranged(&["Slots", &slot, "Viewtiful Points"], at + 0x30, Kind::U32, 0, number(at + 0x30, Kind::U32).max(999_999));
        b.ranged(&["Slots", &slot, "Life"], at + 0x1C, Kind::U16, 1, number(at + 0x1E, Kind::U16));
        b.ranged(&["Slots", &slot, "VFX Power"], at + 0x18, Kind::U16, 0, number(at + 0x1A, Kind::U16));
    }
}

fn seal_reels(d: &mut Vec<u8>, old: &[u8]) {
    let Some(c) = cinema(old) else { return };
    for (_, at) in reels(old) {
        if d[at..at + REEL] != old[at..at + REEL] {
            // The sum takes up whatever the edit added to the mix.
            let off = c.mixed(&d[at..at + REEL]) ^ c.mark;
            let bytes = if d.len() == 0x8000 { off.to_le_bytes() } else { off.to_be_bytes() };
            d[at + 8..at + 12].iter_mut().zip(bytes).for_each(|(b, o)| *b ^= o);
            d.copy_within(at..at + REEL, at + COPY);
        }
    }
}

/// Mega Man Zero 1 to 4: blocks that start with INTI and the sum of their bytes, then, from the
/// second game on, a copy of each. The save of the fourth game is on a chip that most emulators
/// store with every 8 bytes turned round.
struct Cartridge {
    slots: usize,
    /// From one block to the next, and how many bytes of it count for the sum.
    size: usize,
    used: u32,
    crystals: usize,
}

const CARTRIDGES: [Cartridge; 4] = [
    Cartridge { slots: 3, size: 0xAAA, used: 0x170, crystals: 0x12A },
    Cartridge { slots: 6, size: 0xAAA, used: 0x1B4, crystals: 0x102 },
    Cartridge { slots: 6, size: 0xAAA, used: 0x250, crystals: 0x21A },
    Cartridge { slots: 6, size: 0x2A8, used: 0x14C, crystals: 0x102 },
];
/// The sum starts behind this.
const INTI: usize = 16;

/// Where the bytes `at` and `at + 1` of a block are, lower half first.
fn halves(at: usize, turned: bool) -> [usize; 2] {
    if turned { [at ^ 7, (at + 1) ^ 7] } else { [at, at + 1] }
}

fn is_turned(d: &[u8]) -> bool {
    has(d, 4, b"ITNI")
}

fn half(block: &[u8], at: usize, turned: bool) -> u16 {
    u16::from_le_bytes(halves(at, turned).map(|i| block[i]))
}

fn block_sum(block: &[u8], c: &Cartridge, turned: bool) -> u16 {
    (INTI..INTI + c.used as usize).fold(0, |sum: u16, i| sum.wrapping_add(block[if turned { i ^ 7 } else { i }].into()))
}

fn missions(d: &[u8], game: usize) -> Vec<(String, usize)> {
    let c = &CARTRIDGES[game];
    let turned = is_turned(d);
    if !matches!(d.len(), 0x2000 | 0x8000 | 0x1_0000) || !(turned && game == 3 || has(d, 0, b"INTI")) || d.len() < 2 * c.slots * c.size {
        return vec![];
    }
    let good = |at: usize| {
        let block = &d[at..at + c.size];
        // A slot that was finished has one bit set after the sum was made.
        let magic = if turned { &block[4..8] == b"ITNI" } else { &block[..4] == b"INTI" };
        magic && u32::from(half(block, 8, turned)) == c.used && block_sum(block, c, turned).wrapping_sub(half(block, 4, turned)) <= 1
    };
    (0..c.slots).map(|i| (format!("Slot {}", i + 1), i * c.size)).filter(|s| good(s.1)).collect()
}

fn crystals(b: &mut Builder, d: &[u8], game: usize) {
    for (slot, at) in missions(d, game) {
        let [low, high] = halves(CARTRIDGES[game].crystals, is_turned(d));
        b.ranged(&["Slots", &slot, "Energy Crystals"], at + low.min(high), Kind::U16, 0, 9_999);
    }
}

fn seal_missions(d: &mut Vec<u8>, old: &[u8], game: usize) {
    let c = &CARTRIDGES[game];
    let turned = is_turned(old);
    for (_, at) in missions(old, game) {
        let (now, was) = (&d[at..at + c.size], &old[at..at + c.size]);
        if now == was {
            continue;
        }
        let sum = half(was, 4, turned).wrapping_add(block_sum(now, c, turned)).wrapping_sub(block_sum(was, c, turned));
        for (to, byte) in halves(4, turned).into_iter().zip(sum.to_le_bytes()) {
            d[at + to] = byte;
        }
        // The first game keeps no copy.
        let copy = at + c.slots * c.size;
        let magic = if turned { 4..8 } else { 0..4 };
        if old[copy..copy + c.size][magic.clone()] == was[magic] {
            d.copy_within(at..at + c.size, copy);
        }
    }
}

/// Yoshi's Woolly World: where the beads and the first of the 55 levels are, on the Wii U and in
/// the 3DS version with Poochy.
fn woolly(d: &[u8]) -> Option<(usize, usize)> {
    let (at, first) = match d.len() {
        0x6000 if has(d, 0, &[0, 0, 0, 0x16, 0, 0, 0x4B, 0x28]) => (0x334, 0x3BC),
        0x1_9000 if has(d, 0, &[0x29, 0, 0, 0, 0xD0, 0x84, 1, 0]) => (0x544, 0x5EC),
        _ => return None,
    };
    let big = d.len() == 0x6000;
    let numbered = |i: usize| read(d, first + i * LEVEL, Kind::U32, big).and_then(|v| v.as_u64()) == Some(i as u64);
    (0..LEVELS).all(numbered).then_some((at, first))
}

const LEVELS: usize = 55;
const LEVEL: usize = 32;
/// The things to find in a level, one bit each: 20 stamp patches; 5 flowers, then 5 bundles of
/// wool.
const STAMPS: u32 = 0xF_FFFF;
const FIVE: u32 = 0x1F;

fn wool(b: &mut Builder, d: &[u8]) {
    let Some((beads, first)) = woolly(d) else { return };
    let big = b.big_endian;
    let number = |at| read(d, at, Kind::U32, big).and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    b.ranged(&["Status", "Beads"], beads, Kind::U32, 0, i64::from(number(beads)).max(999_999));
    for i in 0..LEVELS {
        let at = first + i * LEVEL;
        let level = format!("Level {}", i + 1);
        b.choose_at(&["Levels", &level, "All stamp patches"], number(at + 8) == STAMPS, format!("stamps:{}", at + 8));
        b.choose_at(&["Levels", &level, "All flowers and wool"], number(at + 12) & number(at + 16) == FIVE, format!("wool:{}", at + 12));
    }
}

/// Finds everything of one sort in a level, or loses it again.
pub(super) fn find_all(d: &mut [u8], sort: &str, at: usize, all: bool) {
    let words: &[u32] = if sort == "stamps" { &[STAMPS] } else { &[FIVE, FIVE] };
    let big = d.len() == 0x6000;
    for (word, to) in words.iter().zip(d[at..].chunks_exact_mut(4)) {
        let word = if all { *word } else { 0 };
        to.copy_from_slice(&if big { word.to_be_bytes() } else { word.to_le_bytes() });
    }
}

/// Gauntlet Legends: one hero, behind the header and the picture of a Dreamcast memory card file.
const LEGEND: usize = 0x280;
const LEGEND_SUM: usize = 0x3A0;
/// The most Strength, Speed, Magic and Armor each hero can reach.
const HEROES: [(&str, [i64; 4]); 12] = [
    ("Warrior", [999, 750, 500, 700]),
    ("Valkyrie", [700, 700, 700, 850]),
    ("Wizard", [650, 750, 999, 550]),
    ("Archer", [650, 999, 700, 600]),
    ("Dwarf", [999, 700, 500, 750]),
    ("Knight", [750, 700, 650, 850]),
    ("Sorceress", [600, 800, 999, 550]),
    ("Jester", [600, 999, 750, 600]),
    ("Minotaur", [999, 850, 600, 800]),
    ("Falconess", [800, 800, 800, 950]),
    ("Jackal", [750, 850, 999, 650]),
    ("Tigress", [750, 999, 800, 700]),
];

fn legend_sum(d: &[u8]) -> u32 {
    (LEGEND..LEGEND_SUM).step_by(4).fold(0, |sum, at| sum.wrapping_add(le32_or_0(d, at)))
}

fn legend(d: &[u8]) -> Option<&'static (&'static str, [i64; 4])> {
    let ours = d.len() == 0x600 && has(d, 0x10, b"GAUNTLET LEGENDS") && le32_or_0(d, LEGEND) == 0xABCD_EF01 && le32_or_0(d, LEGEND_SUM) == legend_sum(d);
    HEROES.get(le32_or_0(d, LEGEND + 12) as usize).filter(|_| ours)
}

fn hero(b: &mut Builder, d: &[u8]) {
    let Some((name, most)) = legend(d) else { return };
    let float = |at| f32::from_bits(le32_or_0(d, at)) as i64;
    b.info(&["Status", "Hero"], *name);
    b.ranged(&["Status", "Health"], LEGEND + 0x24, Kind::F32, 1, 9_999);
    b.ranged(&["Status", "Gold"], LEGEND + 0x38, Kind::U32, 0, i64::from(le32_or_0(d, LEGEND + 0x38)).max(99_999));
    for (i, what) in ["Strength", "Speed", "Magic", "Armor"].into_iter().enumerate() {
        let at = LEGEND + 0x3C + 4 * i;
        b.ranged(&["Status", what], at, Kind::F32, 1, most[i].max(float(at)));
    }
}

/// Where the sum at the end of a Namco x Capcom save starts.
const NXC_START: u32 = 0x7894_5612;

fn all_words(d: &[u8]) -> u32 {
    (0..d.len().saturating_sub(4)).step_by(4).fold(NXC_START, |sum, at| sum.wrapping_add(le32_or_0(d, at)))
}

/// The profile of Driver: Parallel Lines starts with the sum of its bytes, each with its sign.
fn lines_sum(d: &[u8]) -> u32 {
    d[4..].iter().fold(0x1F8A_C471, |sum: u32, b| sum.wrapping_add_signed(i32::from(*b as i8)))
}

/// God Hand: two sums, one of the even words and one of the odd ones. The two numbers in front of
/// them stay out of it.
const HAND_SUM: usize = 0xB110;

fn hand_sum(d: &[u8]) -> Option<[u8; 8]> {
    let words = d.get(..HAND_SUM - 8).filter(|_| d.len() == 46_080)?;
    let start = [0x72AF_DA1Du32, 0x9BE6_FA3B].map(u32::to_le_bytes).concat().try_into().ok()?;
    Some(words.chunks_exact(8).fold(start, |sum: [u8; 8], w| std::array::from_fn(|i| sum[i] ^ w[i])))
}

#[cfg(test)]
pub(super) fn sample(key: &str) -> Vec<u8> {
    let put = |d: &mut [u8], at: usize, bytes: &[u8]| d[at..at + bytes.len()].copy_from_slice(bytes);
    if key == "pk2" {
        let mut d = vec![0; BLOCKS + 4 * BLOCK];
        put(&mut d, 0, b"GPVE01");
        let block = &mut d[BLOCKS + BLOCK..BLOCKS + 2 * BLOCK];
        put(block, 0, b"PlVa0003\x01");
        put(block, 0x18, &25u32.to_be_bytes());
        put(block, 0x40, b"900j");
        put(block, ONIONS + 12, &20u32.to_be_bytes());
        put(block, 0x7E3, &5u32.to_be_bytes());
        let sum = gcsave::sum(block);
        put(block, BLOCK - 4, &sum.to_be_bytes());
        return d;
    }
    if key == "vjoe" {
        let mut d = vec![0; 0x8040];
        put(&mut d, 0, b"GVJE08");
        let slot = &mut d[HEADER + REELS..HEADER + REELS + REEL];
        put(slot, 0, &[0, 0x11, 0x2A, 0x8B]);
        put(slot, 0x18, &[5, 20, 5, 20, 0, 9, 0, 14]);
        put(slot, 8, &[0x20 ^ 5, 0x03 ^ 0x11 ^ 20 ^ 9, 0x05 ^ 0x2A ^ 5, 0x28 ^ 0x8B ^ 20 ^ 14]);
        d.copy_within(HEADER + REELS..HEADER + REELS + REEL, HEADER + REELS + COPY);
        return d;
    }
    if key == "nxc" {
        let mut d = vec![0; 0x8000];
        d[0] = 1;
        let sum = all_words(&d);
        put(&mut d, 0x7FFC, &sum.to_le_bytes());
        return d;
    }
    if key == "dpl" {
        let mut d = vec![0; 6496];
        put(&mut d, 0x1424, &20_000u32.to_le_bytes());
        let sum = lines_sum(&d);
        put(&mut d, 0, &sum.to_le_bytes());
        return d;
    }
    if key == "gaunt" {
        let mut d = vec![0; 0x600];
        put(&mut d, 0x10, b"GAUNTLET LEGENDS");
        put(&mut d, LEGEND, &0xABCD_EF01u32.to_le_bytes());
        put(&mut d, LEGEND + 12, &[9]);
        for (at, n) in [(0x24, 1200f32), (0x3C, 350.0), (0x40, 350.0), (0x44, 350.0), (0x48, 500.0)] {
            put(&mut d, LEGEND + at, &n.to_le_bytes());
        }
        let sum = legend_sum(&d);
        put(&mut d, LEGEND_SUM, &sum.to_le_bytes());
        return d;
    }
    if key == "ps2dc" {
        let mut d = vec![0; 0xA00];
        put(&mut d, 0, b"POWERSTONE2 DAT POWERSTONE2 DAT");
        put(&mut d, 0x48, &[0xD0, 6]);
        return d;
    }
    if key == "misch" {
        let mut d = vec![0; 512];
        put(&mut d, 0, b"TREA0722");
        return d;
    }
    if let Some(game) = key.strip_prefix("mmz").and_then(|n| n.parse::<usize>().ok()) {
        let c = &CARTRIDGES[game - 1];
        let mut d = vec![0; if game == 4 { 0x2000 } else { 0x8000 }];
        put(&mut d, 0, b"INTI");
        put(&mut d, 8, &c.used.to_le_bytes());
        put(&mut d, c.crystals, &[0x2C, 1]);
        put(&mut d, 4, &[0x2D]);
        if game > 1 {
            d.copy_within(..c.size, c.slots * c.size);
        }
        if game == 4 {
            d.chunks_exact_mut(8).for_each(<[u8]>::reverse);
        }
        return d;
    }
    if key == "yww" {
        let mut d = vec![0; 0x6000];
        put(&mut d, 0, &[0, 0, 0, 0x16, 0, 0, 0x4B, 0x28]);
        (0..LEVELS).for_each(|i| d[0x3BF + i * LEVEL] = i as u8);
        return d;
    }
    if key == "gh" {
        let mut d = vec![0; 46_080];
        put(&mut d, 0xA0, &[100, 0, 0, 0, 90]);
        let sum = hand_sum(&d).unwrap();
        put(&mut d, HAND_SUM, &sum);
        return d;
    }
    let mut d = vec![0; HEADER + 3 * IMAGE];
    put(&mut d, 0, b"GSAE01");
    for image in IMAGES {
        put(&mut d, image + SLOTS, &[12, 12, 0, 0, 0, 0, 0, 25, 0, 0, 1, 0, 10, 16, 0, 0, 0, 5, 0, 50, 20, 2, 10, 0, 4, 20]);
        let sum = image_sum(&d[image..image + IMAGE]);
        put(&mut d, image + IMAGE - 8, &sum.to_be_bytes());
    }
    d
}

#[cfg(test)]
mod tests {
    use super::super::consoles::parse;
    use super::*;

    #[test]
    fn pikmin_are_added_to_the_totals_of_the_file_menu() {
        let mut doc = parse(&sample("pk2")).unwrap();
        doc.set("/Pikmin/Red, leaf/Slot 2", 50.into()).unwrap();
        doc.set("/Status/Pokos/Slot 2", 700.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let block = &out[BLOCKS + BLOCK..BLOCKS + 2 * BLOCK];
        assert!(good_block(block));
        assert_eq!((be32(block, 0x18), be32(block, 0x2C)), (55, 700));
    }

    #[test]
    fn both_copies_of_star_fox_adventures_change() {
        let mut doc = parse(&sample("sfa")).unwrap();
        doc.set("/Status/Scarabs/Slot 1", 99.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(image(&out), Some(IMAGES[0]));
        assert_eq!(out[IMAGES[0]..IMAGES[1]], out[IMAGES[1]..]);
    }

    #[test]
    fn a_slot_of_viewtiful_joe_and_its_copy_change() {
        let mut doc = parse(&sample("vjoe")).unwrap();
        doc.set("/Slots/Slot 1/Viewtiful Points", 5000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(reels(&out).len(), 1);
        assert_eq!(out[HEADER + REELS..][..REEL], out[HEADER + REELS + COPY..][..REEL]);
    }

    #[test]
    fn mega_man_zero_1_has_no_copy_to_change() {
        let mut doc = parse(&sample("mmz1")).unwrap();
        doc.set("/Slots/Slot 1/Energy Crystals", 9999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x12A..0x12C], 9999u16.to_le_bytes());
        assert!(out[0xAAA..].iter().all(|b| *b == 0));
    }

    #[test]
    fn a_turned_save_of_mega_man_zero_4_keeps_its_order() {
        let mut doc = parse(&sample("mmz4")).unwrap();
        doc.set("/Slots/Slot 1/Energy Crystals", 9999.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x104..0x106], [0x27, 0x0F]);
        assert_eq!(out[2..4], [0, 0x36]);
        assert_eq!(out[..0x2A8], out[0xFF0..0x1298]);
    }

    #[test]
    fn a_hero_of_gauntlet_legends_stops_at_its_own_limits() {
        let mut doc = parse(&sample("gaunt")).unwrap();
        assert!(doc.set("/Status/Armor", 951.into()).is_err());
        doc.set("/Status/Armor", 950.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[LEGEND + 0x48..][..4], 950f32.to_le_bytes());
        assert!(legend(&out).is_some_and(|h| h.0 == "Falconess"));
    }

    #[test]
    fn a_level_of_yoshis_woolly_world_is_filled() {
        let mut doc = parse(&sample("yww")).unwrap();
        doc.set("/Levels/Level 2/All stamp patches", true.into()).unwrap();
        doc.set("/Levels/Level 2/All flowers and wool", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x3DC..0x3F4], [0, 0, 0, 1, 0, 0, 0, 0, 0, 0x0F, 0xFF, 0xFF, 0, 0, 0, 0x1F, 0, 0, 0, 0x1F, 0, 0, 0, 0]);
    }
}
