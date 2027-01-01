//! Pokémon Mystery Dungeon: Red and Blue Rescue Team, Explorers of Time, Darkness and Sky.
//!
//! These saves are written bit by bit. The save sits in the file twice, each copy with the sum of
//! its 32-bit words in front. Offsets from sky-save (Apache-2.0) and from public saves; names of
//! items and moves from Bulbapedia, of species from SkyTemple Randomizer (GPL-3.0-or-later).

use super::fields::{Builder, Checksum, Choices};
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub const RESCUE: &str = "Mystery Dungeon: Rescue Team save";
pub const TIME: &str = "Mystery Dungeon: Explorers of Time and Darkness save";
pub const SKY: &str = "Mystery Dungeon: Explorers of Sky save";

/// Items that are thrown come in stacks of up to 99.
const STACK: u64 = 99;
/// How many things the storage of the Explorers games has room for.
const ROOM: usize = 1000;

/// Where a value of one Pokémon is: its name on screen, first bit, width and highest value.
type Field = (&'static str, usize, usize, i64);

struct Layout {
    kind: &'static str,
    /// Where the second copy starts, and where the summed part ends.
    second: usize,
    end: usize,
    /// "POKE_DUN" sits here.
    mark: usize,
    team: usize,
    rank: usize,
    top_rank: i64,
    /// The first bits of the money in hand and in the bank.
    money: [usize; 2],
    /// First bit, places and width of the bag; in a place, the bits of the amount and of the item.
    bag: (usize, usize, usize),
    bag_amount: (usize, usize),
    bag_item: (usize, usize),
    /// First bit of the storage and the width of an entry.
    storage: (usize, usize),
    /// First bit, size and number of the Pokémon that joined.
    joined: (usize, usize, usize),
    level: usize,
    species: (usize, usize),
    fields: [Field; 8],
    moves: (usize, usize, usize),
    name: usize,
    /// First bit, size and number of the Pokémon in the party, which are kept once more.
    party: (usize, usize, usize),
}

const RESCUE_TEAM: Layout = Layout {
    kind: RESCUE,
    second: 0x6000,
    end: 0x57D4,
    mark: 0x404,
    team: 0x4EC8,
    rank: 0x4ED3,
    top_rank: 15_000,
    money: [0x4E6C * 8, 0x4E6F * 8],
    bag: (0x4CF0 * 8, 20, 23),
    bag_amount: (8, 7),
    bag_item: (15, 8),
    storage: (0x4CF0 * 8 + 460, 10),
    joined: (0x448 * 8, 323, 413),
    level: 0,
    species: (7, 9),
    fields: [("Level", 0, 7, 100), ("IQ", 44, 10, 999), ("HP", 54, 10, 999), ("Attack", 64, 8, 255), ("Sp. Atk", 72, 8, 255), ("Defense", 80, 8, 255), ("Sp. Def", 88, 8, 255), ("Experience", 96, 24, 9_999_999)],
    moves: (163, 20, 9),
    name: 243,
    party: (0x448 * 8 + 413 * 323, 324, 4),
};

const TIME_DARKNESS: Layout = Layout {
    kind: TIME,
    second: 0x10000,
    end: 0xDC7C,
    mark: 4,
    team: 0x96F7,
    rank: 0x9702,
    top_rank: 100_000,
    money: [0x96D6 * 8 + 5, 0x96DC * 8 + 5],
    bag: (0x8B71 * 8, 50, 31),
    bag_amount: (8, 10),
    bag_item: (18, 10),
    storage: (0x8CF4 * 8 + 5, 10),
    joined: (0x460 * 8 + 3, 388, 550),
    level: 1,
    species: (8, 11),
    fields: [("Level", 1, 7, 100), ("IQ", 49, 10, 999), ("HP", 59, 10, 999), ("Attack", 69, 8, 255), ("Sp. Atk", 77, 8, 255), ("Defense", 85, 8, 255), ("Sp. Def", 93, 8, 255), ("Experience", 101, 24, 9_999_999)],
    moves: (221, 21, 10),
    name: 305,
    party: (0x83CB * 8, 544, 4),
};

const EXPLORERS_SKY: Layout = Layout {
    kind: SKY,
    second: 0xC800,
    end: 0xB65C,
    team: 0x994E,
    rank: 0x9958,
    money: [0x990C * 8 + 6, 0x9915 * 8 + 6],
    bag: (0x8BA2 * 8, 50, 33),
    bag_amount: (8, 11),
    bag_item: (19, 11),
    storage: (0x8E0C * 8 + 6, 11),
    joined: (0x464 * 8, 362, 555),
    moves: (198, 21, 10),
    name: 282,
    party: (0x83D9 * 8 + 1, 546, 4),
    ..TIME_DARKNESS
};

/// Where the party of the Explorers games keeps the same `fields`.
const IN_PARTY: [usize; 8] = [5, 28, 91, 101, 109, 117, 125, 133];
const HP_NOW: usize = 81;

struct Item {
    id: u64,
    name: &'static str,
    group: &'static str,
    /// Whether it's a plain item to hand out, and whether only Explorers of Sky has it.
    plain: bool,
    sky: bool,
}

struct Names {
    species: BTreeMap<u64, &'static str>,
    moves: [Choices; 2],
    rescue: Vec<Item>,
    explorers: Vec<Item>,
}

fn names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut n = Names { species: BTreeMap::new(), moves: [Choices::new(&[]), Choices::new(&[])], rescue: vec![], explorers: vec![] };
        let mut moves = [vec![], vec![]];
        for line in include_str!("data/mystery_dungeon.tsv").lines() {
            let mut p = line.split('\t');
            let (Some(what), Some(id), Some(name)) = (p.next(), p.next().and_then(|i| i.parse().ok()), p.next()) else { continue };
            match what {
                "mon" => {
                    n.species.insert(id, name);
                }
                // "Struggle" isn't learned; two moves were left out of the later games.
                "move" if id != 352 => {
                    if id < 413 {
                        moves[0].push((name.to_string(), id));
                    }
                    if !matches!(id, 361 | 362) {
                        moves[1].push((name.to_string(), id));
                    }
                }
                "rescue" | "explorers" => {
                    let (Some(group), Some(how)) = (p.next(), p.next()) else { continue };
                    let item = Item { id, name, group, plain: how != "shown", sky: how == "sky" };
                    if what == "rescue" { &mut n.rescue } else { &mut n.explorers }.push(item);
                }
                _ => {}
            }
        }
        for m in &mut moves {
            m.sort();
        }
        n.moves = moves.map(|m| Choices::new(&m));
        n
    })
}

fn bits(d: &[u8], at: usize, width: usize) -> u64 {
    let mut word = [0; 8];
    for (to, from) in word.iter_mut().zip(d.iter().skip(at / 8)) {
        *to = *from;
    }
    u64::from_le_bytes(word) >> (at % 8) & ((1 << width) - 1)
}

fn set_bits(d: &mut [u8], at: usize, width: usize, v: u64) {
    for i in 0..width {
        let (byte, bit) = ((at + i) / 8, (at + i) % 8);
        if let Some(b) = d.get_mut(byte) {
            *b = *b & !(1 << bit) | u8::from(v >> i & 1 == 1) << bit;
        }
    }
}

fn sum(d: &[u8], from: usize, end: usize) -> [u8; 4] {
    d[from + 4..from + end].chunks_exact(4).fold(0u32, |s, w| s.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))).to_le_bytes()
}

fn marked(d: &[u8], l: &Layout, from: usize) -> bool {
    d.get(from + l.mark..from + l.mark + 8) == Some(b"POKE_DUN")
}

fn good(d: &[u8], l: &Layout, from: usize) -> bool {
    marked(d, l, from) && d.len() >= from + l.end && d[from..from + 4] == sum(d, from, l.end)
}

/// The game a save is from, and where the copy starts that the game reads.
fn find(d: &[u8]) -> Option<(&'static Layout, usize)> {
    // Sky's save is the shorter one. With nothing behind it, its sum is right for the other game too.
    let earlier = marked(d, &TIME_DARKNESS, TIME_DARKNESS.second) && !marked(d, &EXPLORERS_SKY, EXPLORERS_SKY.second);
    let explorers = if earlier { [&TIME_DARKNESS, &EXPLORERS_SKY] } else { [&EXPLORERS_SKY, &TIME_DARKNESS] };
    [&RESCUE_TEAM].into_iter().chain(explorers).find_map(|l| Some((l, [0, l.second].into_iter().find(|&at| good(d, l, at))?)))
}

impl Layout {
    fn explorers(&self) -> bool {
        self.kind != RESCUE
    }

    fn items(&self) -> &'static [Item] {
        if self.explorers() { &names().explorers } else { &names().rescue }
    }

    fn moves(&self) -> &'static Choices {
        &names().moves[usize::from(self.explorers())]
    }

    /// The first ten (or eight) items are thrown.
    fn thrown(&self, id: u64) -> bool {
        (1..=if self.explorers() { 10 } else { 8 }).contains(&id)
    }

    fn species(&self, id: u64) -> String {
        let known = match self.explorers() {
            // The second half of the list is the same Pokémon as females.
            true => id % 600,
            false => match id {
                0..=226 => id,
                227..=276 => id + 2,
                277..=380 => id + 3,
                _ => id + 4,
            },
        };
        names().species.get(&known).map_or_else(|| format!("Pokémon {id}"), |n| n.to_string())
    }

    fn name(&self, d: &[u8], at: usize) -> String {
        text((0..10).map(|i| bits(d, at + i * 8, 8) as u8))
    }

    /// The Pokémon that joined: number, first bit, species and name.
    fn joined(&self, d: &[u8], from: usize) -> Vec<(usize, usize, String, String)> {
        let (first, size, count) = self.joined;
        (0..count)
            .map(|i| (i, from * 8 + first + i * size))
            // Only Explorers of Sky marks a place in use; in the others it's one with a level.
            .filter(|&(_, at)| bits(d, at + self.species.0, self.species.1) != 0 && bits(d, at + self.level, 7) != 0)
            .filter(|&(_, at)| self.kind != SKY || bits(d, at, 1) == 1)
            .map(|(i, at)| (i, at, self.species(bits(d, at + self.species.0, self.species.1)), self.name(d, at + self.name)))
            .collect()
    }

    /// The place in the party that holds another copy of the Pokémon `i`, which starts at `at`.
    fn copy_of(&self, d: &[u8], from: usize, i: usize, at: usize) -> Option<usize> {
        let (first, size, count) = self.party;
        let places = || (0..count).map(move |p| from * 8 + first + p * size).filter(|&p| bits(d, p, 1) == 1);
        if self.explorers() {
            return places().find(|&p| bits(d, p + 38, 10) == i as u64 && bits(d, p + 70, 11) == bits(d, at + self.species.0, 11));
        }
        let same = |p: usize, at: usize, from: usize, to: usize| (from..to).step_by(32).all(|b| bits(d, p + 1 + b, 32.min(to - b)) == bits(d, at + b, 32.min(to - b)));
        let whole = |p, at| same(p, at, 0, 323);
        // Level to Experience, then the moves and the name: the party's record can differ in
        // what lies between.
        let shown = |p, at| same(p, at, 0, 120) && same(p, at, self.moves.0, 323);
        places().find(|&p| whole(p, at)).or_else(|| {
            let (first, size, count) = self.joined;
            let others = || (0..count).map(|o| from * 8 + first + o * size).filter(|&o| o != at);
            places().find(|&p| shown(p, at) && !others().any(|o| shown(p, o)))
        })
    }
}

/// The game's letters are those of Windows for the languages of western Europe, with the signs for
/// male and female in place of two fractions.
fn text(bytes: impl Iterator<Item = u8>) -> String {
    let b: Vec<u8> = bytes.take_while(|b| *b != 0).collect();
    encoding_rs::WINDOWS_1252.decode_without_bom_handling(&b).0.replace('½', "♂").replace('¾', "♀")
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (l, from) = find(d)?;
    let mut b = Builder::new(d);
    let at = |bit: usize| from * 8 + bit;
    let number = |b: &mut Builder, path: &[&str], spots: &[usize], width: usize, lo: i64, hi: i64| {
        let now = bits(d, spots[0], width) as i64;
        let spots = spots.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
        b.count(path, now, lo.min(now), hi.max(now), format!("bits:{width}:{spots}"));
    };
    b.info(&["Status", "Team"], text(d[from + l.team..from + l.team + 10].iter().copied()));
    number(&mut b, &["Status", "Poké"], &[at(l.money[0])], 24, 0, 99_999);
    number(&mut b, &["Status", "Poké in the bank"], &[at(l.money[1])], 24, 0, 9_999_999);
    number(&mut b, &["Status", "Rank points"], &[at(l.rank * 8)], 32, 0, l.top_rank);

    for (i, spot, species, name) in l.joined(d, from) {
        let row = if name == species || name.is_empty() { format!("{:03} {species}", i + 1) } else { format!("{:03} {name} ({species})", i + 1) };
        let copy = l.copy_of(d, from, i, spot);
        b.info(&["Pokémon", &row, "Party"], copy.is_some());
        for (f, &(what, off, width, hi)) in l.fields.iter().enumerate() {
            let mut spots = vec![spot + off];
            if let Some(p) = copy {
                let there = if l.explorers() { p + IN_PARTY[f] } else { p + 1 + off };
                if bits(d, there, width) == bits(d, spot + off, width) {
                    spots.push(there);
                    // Someone in full health stays so.
                    if l.explorers() && what == "HP" && bits(d, p + HP_NOW, 10) == bits(d, there, 10) {
                        spots.push(p + HP_NOW);
                    }
                }
            }
            number(&mut b, &["Pokémon", &row, what], &spots, width, i64::from(matches!(what, "Level" | "HP" | "IQ")), hi);
        }
        let (first, size, width) = l.moves;
        let flags = size - width - 7;
        for m in 0..4 {
            let off = first + m * size;
            let what = format!("Move {}", m + 1);
            let path = ["Moves", &row, &what];
            let id = bits(d, spot + off + flags, width);
            if bits(d, spot + off, 1) == 0 || id == 0 {
                continue;
            }
            let Some(now) = l.moves().name(id) else {
                b.info(&path, id);
                continue;
            };
            let mut spots = format!("{}", spot + off + flags);
            if let Some(p) = copy {
                let there = if l.explorers() { p + 157 + m * 29 + 5 } else { p + 1 + off + flags };
                if bits(d, there, width) == id {
                    spots += &format!(",{there}");
                }
            }
            b.option_from(&path, l.moves(), now, format!("move:{width}:{spots}"));
        }
    }

    let bag_names = bag_choices(l);
    let (first, places, size) = l.bag;
    for i in 0..places {
        let spot = at(first + i * size);
        if bits(d, spot, 1) == 0 {
            continue;
        }
        let row = format!("{:02}", i + 1);
        let id = bits(d, spot + l.bag_item.0, l.bag_item.1);
        match l.items().iter().find(|x| x.id == id) {
            Some(x) if bag_names.has(id) => b.option_from(&["Bag", &row, "Item"], bag_names, x.name, format!("bag:0:{spot}")),
            Some(x) => b.info(&["Bag", &row, "Item"], x.name),
            None => b.info(&["Bag", &row, "Item"], id),
        }
        if l.thrown(id) {
            number(&mut b, &["Bag", &row, "Amount"], &[spot + l.bag_amount.0], l.bag_amount.1, 1, STACK as i64);
        }
    }

    let stored = stored(d, l, from);
    let mut kept = BTreeMap::new();
    for item in l.items().iter().filter(|x| !x.sky || l.kind == SKY) {
        let path = [item.group, item.name, "Amount"];
        if !l.explorers() {
            let spot = at(l.storage.0 + item.id as usize * 10);
            match (item.plain, bits(d, spot, 10)) {
                (true, _) => number(&mut b, &path, &[spot], 10, 0, 999),
                (false, 0) => {}
                (false, n) => b.info(&path, n),
            }
            continue;
        }
        let of_it = stored.iter().filter(|e| e.0 == item.id);
        let (stacks, pieces) = of_it.fold((0, 0), |(s, p), e| (s + 1, p + e.1));
        let thrown = l.thrown(item.id);
        let n = if thrown { pieces } else { stacks as u64 } as i64;
        if item.plain {
            // The storage as a whole is checked when the file is written.
            let hi = if thrown { 999 } else { ROOM as i64 };
            b.count(&path, n, 0, hi.max(n), format!("stored:{}:{}", item.id, u8::from(thrown)));
        } else if n > 0 {
            *kept.entry((item.group, item.name)).or_insert(0) += n;
        }
    }
    // Several boxes share a name.
    for ((group, name), n) in kept {
        b.info(&[group, name, "Amount"], n);
    }
    b.agree_by(agrees);
    Some(b.finish_with(l.kind, Checksum::None, Some(post)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// What can lie in the bag.
fn bag_choices(l: &Layout) -> &'static Choices {
    static ALL: OnceLock<[Choices; 3]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        [&RESCUE_TEAM, &TIME_DARKNESS, &EXPLORERS_SKY].map(|l| {
            let mut c: Vec<_> = l.items().iter().filter(|x| x.plain && (!x.sky || l.kind == SKY)).map(|x| (x.name.to_string(), x.id)).collect();
            c.sort();
            Choices::new(&c)
        })
    });
    &all[usize::from(l.explorers()) + usize::from(l.kind == SKY)]
}

/// The storage of an Explorers game: which item, and how many or what is in it.
fn stored(d: &[u8], l: &Layout, from: usize) -> Vec<(u64, u64)> {
    let (first, width) = l.storage;
    if !l.explorers() {
        return vec![];
    }
    let read = |list: usize, i: usize| bits(d, from * 8 + first + (list * ROOM + i) * width, width);
    (0..ROOM).map(|i| (read(0, i), read(1, i))).filter(|e| e.0 != 0).collect()
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let (l, from) = find(d).ok_or(problem!(Moved))?;
    let whole = || "this must be a whole number".to_string();
    let other = if from == 0 { l.second } else { 0 };
    // The older copy stays as it is, unless it can't be read or says the same.
    let room = d.len() >= other + l.end;
    let refresh = room && (!good(d, l, other) || d[from..from + l.end] == d[other..other + l.end]);
    let mut store = stored(d, l, from);
    // What lies in the bag comes last, because the new item says whether it has an amount.
    let (bag, rest): (Vec<_>, Vec<_>) = changes.iter().partition(|c| c.0.starts_with("bag:"));
    for (tag, value) in rest.into_iter().chain(bag) {
        let mut parts = tag.split(':');
        let (Some(what), Some(a), Some(b)) = (parts.next(), parts.next().and_then(|a| a.parse::<usize>().ok()), parts.next()) else { continue };
        match what {
            "bits" | "move" => {
                let v = if what == "move" { l.moves().value(value).ok_or(problem!(NotInGame, "There is no such move"))? } else { value.parse().map_err(|_| whole())? };
                for spot in b.split(',').filter_map(|s| s.parse().ok()) {
                    set_bits(d, spot, a, v);
                }
            }
            "bag" => {
                let spot: usize = b.parse().map_err(|_| whole())?;
                let id = bag_choices(l).value(value).ok_or(problem!(NotInGame, "There is no such item"))?;
                set_bits(d, spot + l.bag_item.0, l.bag_item.1, id);
                let (off, width) = l.bag_amount;
                let now = bits(d, spot + off, width);
                set_bits(d, spot + off, width, if l.thrown(id) { now.clamp(1, STACK) } else { 0 });
            }
            _ => keep(&mut store, a as u64, value.parse().map_err(|_| whole())?, b == "1"),
        }
    }
    if l.explorers() && changes.iter().any(|c| c.0.starts_with("stored:")) {
        if store.len() > ROOM {
            return Err(crate::i18n::tr("There is no room left in the storage.").into());
        }
        let (first, width) = l.storage;
        store.resize(ROOM, (0, 0));
        for (i, (id, n)) in store.into_iter().enumerate() {
            let spot = from * 8 + first + i * width;
            set_bits(d, spot, width, id);
            set_bits(d, spot + ROOM * width, width, n);
        }
    }
    let now = sum(d, from, l.end);
    d[from..from + 4].copy_from_slice(&now);
    if refresh {
        d.copy_within(from..from + l.end, other);
    }
    Ok(())
}

/// Whether a save read back says what was asked for. Only the amount in the bag may come or go,
/// with the item it belongs to.
fn agrees(view: &Value, back: &Value) -> bool {
    fn same(a: &Value, b: &Value, bag: bool) -> bool {
        let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else { return a == b };
        let extra = |k: &String| bag && k == "Amount";
        a.iter().all(|(k, v)| b.get(k).map_or(extra(k), |w| same(v, w, bag || k == "Bag"))) && b.keys().all(|k| a.contains_key(k) || extra(k))
    }
    same(view, back, false)
}

/// Makes the storage hold `n` of an item; those that are thrown lie there in stacks.
fn keep(store: &mut Vec<(u64, u64)>, id: u64, n: u64, thrown: bool) {
    let places = if thrown { n.div_ceil(STACK) } else { n } as usize;
    while store.iter().filter(|e| e.0 == id).count() > places {
        if let Some(last) = store.iter().rposition(|e| e.0 == id) {
            store.remove(last);
        }
    }
    while store.iter().filter(|e| e.0 == id).count() < places {
        store.push((id, 0));
    }
    if thrown {
        let mut left = n;
        for e in store.iter_mut().filter(|e| e.0 == id) {
            e.1 = left.min(STACK);
            left -= e.1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save with two Pokémon, one of them in the party, a bag of two and a few things stored.
    fn sample(l: &Layout) -> Vec<u8> {
        let mut d = vec![0; 0x20000];
        for from in [0, l.second] {
            d[from + l.mark..from + l.mark + 8].copy_from_slice(b"POKE_DUN");
            d[from + l.team..from + l.team + 4].copy_from_slice(b"Team");
            let base = from * 8;
            for (i, species) in [(0, 1), (3, 25)] {
                let at = base + l.joined.0 + i * l.joined.1;
                if l.kind == SKY {
                    set_bits(&mut d, at, 1, 1);
                }
                set_bits(&mut d, at + l.species.0, l.species.1, species);
                for (_, off, width, _) in l.fields {
                    set_bits(&mut d, at + off, width, 7);
                }
                let (first, size, width) = l.moves;
                set_bits(&mut d, at + first, size - width - 7, 5);
                set_bits(&mut d, at + first + size - width - 7, width, 10);
            }
            let at = base + l.joined.0 + 3 * l.joined.1;
            let p = base + l.party.0 + l.party.1;
            set_bits(&mut d, p, 1, 1);
            if l.explorers() {
                set_bits(&mut d, p + 38, 10, 3);
                set_bits(&mut d, p + 70, 11, 25);
                for (f, there) in l.fields.iter().zip(IN_PARTY) {
                    set_bits(&mut d, p + there, f.2, 7);
                }
                set_bits(&mut d, p + HP_NOW, 10, 7);
                set_bits(&mut d, p + 157, 15, 10 << 5 | 5);
            } else {
                for i in 0..323 {
                    let v = bits(&d, at + i, 1);
                    set_bits(&mut d, p + 1 + i, 1, v);
                }
            }
            for (i, (id, n)) in [(1, 9), (55, 0)].into_iter().enumerate() {
                let at = base + l.bag.0 + i * l.bag.2;
                set_bits(&mut d, at, 1, 1);
                set_bits(&mut d, at + l.bag_amount.0, l.bag_amount.1, n);
                set_bits(&mut d, at + l.bag_item.0, l.bag_item.1, id);
            }
            let (first, width) = l.storage;
            if l.explorers() {
                for (i, (id, n)) in [(70, 0), (2, 40), (364, 500), (70, 0)].into_iter().enumerate() {
                    set_bits(&mut d, base + first + i * width, width, id);
                    set_bits(&mut d, base + first + (ROOM + i) * width, width, n);
                }
            } else {
                set_bits(&mut d, base + first + 55 * width, width, 12);
            }
            let s = sum(&d, from, l.end);
            d[from..from + 4].copy_from_slice(&s);
        }
        d
    }

    fn paths(doc: &TreeDoc) -> Vec<(String, Value)> {
        let mut out = vec![];
        for (group, rows) in doc.view.as_object().unwrap() {
            for (row, v) in rows.as_object().unwrap() {
                let at = format!("/{group}/{}", row.replace('/', "~1"));
                match v.as_object() {
                    Some(cols) => out.extend(cols.iter().map(|(c, v)| (format!("{at}/{c}"), v.clone()))),
                    None => out.push((at, v.clone())),
                }
            }
        }
        out
    }

    fn other(doc: &TreeDoc, p: &str, v: &Value) -> Option<Value> {
        if let Some((lo, hi)) = doc.range(p) {
            // The most of an item is all the storage has room for, so one more has to do.
            if hi == ROOM as i64 {
                return Some((v.as_i64()? + 1).min(ROOM as i64).into());
            }
            return Some(if v == &hi { lo } else { hi });
        }
        Some(doc.choices(p)?.iter().find(|o| Some(o.as_str()) != v.as_str())?.clone().into())
    }

    /// Values of each kind are changed one at a time, and nothing else changes with them.
    fn edits(d: &[u8], what: &str) {
        let doc = parse(d).unwrap_or_else(|| panic!("{what} doesn't open"));
        assert_eq!(doc.to_bytes().unwrap(), d, "{what}");
        let all = paths(&doc);
        for (p, v) in all.iter().step_by(all.len() / 60 + 1) {
            let Some(new) = other(&doc, p, v) else { continue };
            let mut one = parse(d).unwrap();
            one.set(p, new.clone()).unwrap();
            let out = one.to_bytes().unwrap();
            let (l, from) = find(&out).unwrap();
            assert!(good(&out, l, from) && good(&out, l, l.second), "{what} {p}");
            assert_eq!(out.len(), d.len());
            let back = parse(&out).unwrap();
            assert_eq!(back.view.pointer(p), Some(&new), "{what} {p}");
            let changed: Vec<_> = paths(&back).into_iter().zip(&all).filter(|(a, b)| a != *b).collect();
            // A place of the bag gets or loses its amount with what lies in it.
            assert!(changed.len() == 1 || p.starts_with("/Bag/"), "{what} {p}: {changed:?}");
        }
    }

    #[test]
    fn every_game_reads_back() {
        for l in [&RESCUE_TEAM, &TIME_DARKNESS, &EXPLORERS_SKY] {
            let d = sample(l);
            let doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, l.kind);
            edits(&d, l.kind);
            assert_eq!(doc.view["Pokémon"]["004 Pikachu"]["Party"], true);
            assert_eq!(doc.view["Pokémon"]["001 Bulbasaur"]["Party"], false);
            // The copy in the party follows.
            let mut doc = parse(&d).unwrap();
            doc.set("/Pokémon/004 Pikachu/HP", 321.into()).unwrap();
            doc.set("/Moves/004 Pikachu/Move 1", "Charm".into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let p = l.party.0 + l.party.1;
            let (hp, id) = if l.explorers() { (91, 162) } else { (55, 164 + 4) };
            assert_eq!((bits(&out, p + hp, 10), bits(&out, p + id, 9)), (321, 11), "{}", l.kind);
            assert_eq!(out[..l.end], out[l.second..l.second + l.end]);
        }
    }

    #[test]
    fn a_party_record_that_differs_between_experience_and_moves_is_still_the_copy() {
        let l = &RESCUE_TEAM;
        let mut d = sample(l);
        let p = l.party.0 + l.party.1;
        set_bits(&mut d, p + 1 + 148, 1, 1);
        let s = sum(&d, 0, l.end);
        d[..4].copy_from_slice(&s);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Pokémon"]["004 Pikachu"]["Party"], true);
        doc.set("/Pokémon/004 Pikachu/HP", 321.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!((bits(&out, p + 55, 10), bits(&out, p + 1 + 148, 1)), (321, 1));
    }

    #[test]
    fn the_storage_keeps_what_is_in_boxes() {
        for l in [&TIME_DARKNESS, &EXPLORERS_SKY] {
            let mut doc = parse(&sample(l)).unwrap();
            assert_eq!(doc.view["Items"]["Oran Berry"]["Amount"], 2);
            assert_eq!(doc.view["Items"]["Iron Thorn"]["Amount"], 40);
            doc.set("/Items/Oran Berry/Amount", 1.into()).unwrap();
            doc.set("/Items/Iron Thorn/Amount", 250.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(stored(&out, l, 0), [(70, 0), (2, 99), (364, 500), (2, 99), (2, 52)]);
        }
        // Full but for one place: one thing can make room for another.
        let l = &TIME_DARKNESS;
        let mut d = sample(l);
        for i in 0..ROOM - 1 {
            set_bits(&mut d, l.storage.0 + i * 10, 10, if i < 5 { 73 } else { 70 });
        }
        let s = sum(&d, 0, l.end);
        d[..4].copy_from_slice(&s);
        let names: Vec<_> = [71, 72, 73].map(|id| l.items().iter().find(|x| x.id == id).unwrap()).map(|x| format!("/{}/{}/Amount", x.group, x.name)).into();
        for (left, fits) in [(3, true), (5, false), (0, true)] {
            let mut doc = parse(&d).unwrap();
            for (p, n) in names.iter().zip([1, 1, left]) {
                doc.set(p, n.into()).unwrap();
            }
            assert_eq!(doc.to_bytes().is_ok(), fits);
        }
    }

    #[test]
    fn a_new_item_in_the_bag_says_whether_it_has_an_amount() {
        for l in [&RESCUE_TEAM, &TIME_DARKNESS, &EXPLORERS_SKY] {
            let mut doc = parse(&sample(l)).unwrap();
            doc.set("/Bag/01/Amount", 50.into()).unwrap();
            doc.set("/Bag/01/Item", "Reviver Seed".into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(bits(&out, l.bag.0 + l.bag_amount.0, l.bag_amount.1), 0);
            let back = parse(&out).unwrap();
            assert!(doc.agrees_with(&back));
            assert!(back.view["Bag"]["01"].get("Amount").is_none());
            let mut wrong = parse(&out).unwrap();
            wrong.set("/Status/Poké", 77.into()).unwrap();
            assert!(!doc.agrees_with(&wrong));
        }
    }

    #[test]
    fn sky_without_its_second_copy_is_still_sky() {
        let mut d = sample(&EXPLORERS_SKY);
        d[0xC800..].fill(0);
        assert_eq!(parse(&d).unwrap().kind_name, SKY);
        assert_eq!(parse(&sample(&TIME_DARKNESS)).unwrap().kind_name, TIME);
    }

    #[test]
    fn a_broken_first_copy_gives_way_to_the_second() {
        for l in [&RESCUE_TEAM, &TIME_DARKNESS, &EXPLORERS_SKY] {
            let mut d = sample(l);
            d[0x5000] ^= 1;
            let mut doc = parse(&d).unwrap();
            doc.set("/Status/Poké", 5.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out[..l.end], out[l.second..l.second + l.end]);
            d[l.second + 0x5000] ^= 1;
            assert!(parse(&d).is_none());
        }
        for l in [&RESCUE_TEAM, &TIME_DARKNESS, &EXPLORERS_SKY] {
            let d = sample(l);
            for n in (0..d.len()).step_by(4099) {
                if let Some(doc) = parse(&d[..n]) {
                    doc.to_bytes().unwrap();
                }
            }
        }
    }

    /// Set MYSTERY_DUNGEON_SAVES to a folder of saves.
    #[test]
    #[ignore = "needs saves"]
    fn real_saves() {
        let Ok(dir) = std::env::var("MYSTERY_DUNGEON_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap() {
            let f = f.unwrap().path();
            let d = std::fs::read(&f).unwrap();
            let doc = parse(&d).unwrap_or_else(|| panic!("{f:?}"));
            println!("{f:?} {} {}", doc.kind_name, doc.view["Status"]);
            for (row, v) in doc.view["Pokémon"].as_object().unwrap().iter().take(3) {
                println!("  {row} {v}");
            }
            edits(&d, &f.to_string_lossy());
        }
    }
}
