//! Saves of the Raven shooters on the Quake III engine: Star Trek: Voyager Elite Force, Jedi
//! Knight II: Jedi Outcast and Jedi Knight: Jedi Academy. A save is a row of chunks, each with a
//! four-letter tag written backwards, its length (negative when the data is packed by run lengths)
//! and a check value, the four words of the data's MD4 combined with exclusive or. A save made
//! between two levels holds what the player carries as text; one made in a level holds the
//! player's own record, and the health stands once more in the first entity.

use super::bytes::i32_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::ops::Range;

pub const OUTCAST: &str = "Jedi Outcast save";
pub const ACADEMY: &str = "Jedi Academy save";
pub const ELITE_FORCE: &str = "Elite Force save";

const MAGIC: [u8; 4] = [0xcd, 0xab, 0x34, 0x12];

/// The places in the row of numbers the screen works on.
const HEALTH: usize = 0;
const ARMOR: usize = 1;
const WEAPONS: usize = 2;
const AMMO: usize = 3;
const ITEMS: usize = 13;
const FORCE: usize = 18;
const ROW: usize = 34;

const JEDI_AMMO: [(usize, &str, i64); 7] = [
    (2, "Blaster packs", 300),
    (3, "Power cells", 300),
    (4, "Metallic bolts", 400),
    (5, "Rockets", 10),
    (7, "Thermal detonators", 10),
    (8, "Trip mines", 5),
    (9, "Detonation packs", 5),
];
/// The cheats of the Jedi games and the big dispensers of Elite Force fill past the usual limits.
const MOST_AMMO: i64 = OPEN;
const STAR_TREK_AMMO: [(usize, &str, i64); 2] = [(1, "Starfleet ammunition", 300), (2, "Alien ammunition", 300)];
const JEDI_WEAPONS: [&str; 11] = [
    "Blaster pistol",
    "E-11 blaster rifle",
    "Tenloss disruptor rifle",
    "Wookiee bowcaster",
    "Imperial heavy repeater",
    "DEMP 2 gun",
    "Golan Arms flechette",
    "Merr-Sonn missile system",
    "Thermal detonators",
    "Trip mines",
    "Detonation packs",
];
const JEDI_ITEMS: [(usize, &str); 3] = [(1, "Bacta canisters"), (2, "Seeker drones"), (4, "Assault sentries")];
const FORCE_POWERS: [&str; 16] = [
    "Force Heal",
    "Force Jump",
    "Force Speed",
    "Force Push",
    "Force Pull",
    "Mind Trick",
    "Force Grip",
    "Force Lightning",
    "Saber Throw",
    "Saber Defense",
    "Saber Offense",
    "Dark Rage",
    "Force Protection",
    "Force Absorb",
    "Force Drain",
    "Force Sense",
];

#[derive(Clone, Copy, PartialEq)]
enum Game {
    Outcast,
    Academy,
    EliteForce,
}

struct Chunk {
    tag: [u8; 4],
    at: Range<usize>,
    packed: bool,
    data: Vec<u8>,
}

fn words(d: &[u8]) -> Vec<i32> {
    d.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect()
}

/// MD4 of the data, its four words combined into one.
pub(super) fn check(data: &[u8]) -> u32 {
    let mut m = data.to_vec();
    m.push(0x80);
    m.resize((m.len() + 8).next_multiple_of(64), 0);
    let end = m.len() - 8;
    m[end..].copy_from_slice(&(data.len() as u64 * 8).to_le_bytes());
    let mut s = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    const ORDER: [[usize; 16]; 3] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        [0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15],
        [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15],
    ];
    const TURN: [[u32; 4]; 3] = [[3, 7, 11, 19], [3, 5, 9, 13], [3, 9, 11, 15]];
    for block in m.chunks_exact(64) {
        let x = words(block);
        let [mut a, mut b, mut c, mut d] = s;
        for round in 0..3 {
            for (i, &k) in ORDER[round].iter().enumerate() {
                let (f, add) = match round {
                    0 => ((b & c) | (!b & d), 0),
                    1 => ((b & c) | (b & d) | (c & d), 0x5a82_7999),
                    _ => (b ^ c ^ d, 0x6ed9_eba1),
                };
                let new = a.wrapping_add(f).wrapping_add(x[k] as u32).wrapping_add(add).rotate_left(TURN[round][i % 4]);
                (a, b, c, d) = (d, new, b, c);
            }
        }
        for (old, new) in s.iter_mut().zip([a, b, c, d]) {
            *old = old.wrapping_add(new);
        }
    }
    s[0] ^ s[1] ^ s[2] ^ s[3]
}

/// A count and one byte to repeat, or a negative count and that many bytes as they are.
fn unpack(mut d: &[u8], len: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        let (&n, rest) = d.split_first()?;
        let n = n as i8;
        let (count, taken) = (usize::from(n.unsigned_abs()), if n > 0 { 1 } else { usize::from(n.unsigned_abs()) });
        if n == 0 || rest.len() < taken || count > len - out.len() {
            return None;
        }
        if n > 0 {
            out.resize(out.len() + count, rest[0]);
        } else {
            out.extend_from_slice(&rest[..count]);
        }
        d = &rest[taken..];
    }
    d.is_empty().then_some(out)
}

fn pack(d: &[u8]) -> Vec<u8> {
    let run = |at: usize| d[at..].iter().take(127).take_while(|b| **b == d[at]).count();
    let (mut out, mut i) = (vec![], 0);
    while i < d.len() {
        let same = run(i);
        if same > 2 {
            out.extend([same as u8, d[i]]);
            i += same;
            continue;
        }
        let from = i;
        while i < d.len() && i - from < 127 && run(i) < 3 {
            i += 1;
        }
        out.push(((i - from) as i8).wrapping_neg() as u8);
        out.extend_from_slice(&d[from..i]);
    }
    out
}

fn game(d: &[u8]) -> Option<Game> {
    let first = i32_at(d, 4)?;
    match d.get(..4)? {
        b"REV_" if first == 4 && d.get(16..20)? == MAGIC => Some(Game::Outcast),
        b"REV_" if first == 4 && d.get(16..20)? == b"MMOC" => Some(Game::Academy),
        b"MMOC" if first == 128 && d.get(140..144)? == MAGIC => Some(Game::EliteForce),
        _ => None,
    }
}

pub fn looks(d: &[u8]) -> bool {
    game(d).is_some()
}

/// The chunks that say what the player has, each with its check value proven.
fn chunks(d: &[u8], game: Game) -> Option<Vec<Chunk>> {
    let late = game == Game::Academy;
    let (mut out, mut at) = (Vec::<Chunk>::new(), 0);
    while at < d.len() {
        let start = at;
        let tag: [u8; 4] = d.get(at..at + 4)?.try_into().ok()?;
        let len = i32_at(d, at + 4)?;
        at += 8;
        let mut sum = i32_at(d, at)?;
        if !late {
            at += 4;
        }
        let packed = len < 0;
        let size = if packed { i32_at(d, at)? } else { len };
        at += if packed { 4 } else { 0 };
        let raw = d.get(at..at.checked_add(usize::try_from(size).ok()?)?)?;
        at += raw.len();
        if late {
            sum = i32_at(d, at)?;
        } else if d.get(at..at + 4)? != MAGIC {
            return None;
        }
        at += 4;
        let wanted = matches!(&tag, b"VSVC" | b"OMMA" | b"YTVI" | b"VLPF" | b"TNEG" | b"ILCG" | b"MCPM");
        if wanted && !out.iter().any(|c| c.tag == tag) {
            let len = len.unsigned_abs() as usize;
            if len > 1 << 20 {
                return None;
            }
            let data = if packed { unpack(raw, len)? } else { raw.to_vec() };
            if check(&data) != sum as u32 {
                return None;
            }
            out.push(Chunk { tag, at: start..at, packed, data });
        }
    }
    Some(out)
}

fn write(chunk: &Chunk, game: Game) -> Vec<u8> {
    let mut tag = chunk.tag.to_vec();
    let sum = check(&chunk.data).to_le_bytes();
    let short = Some(pack(&chunk.data)).filter(|p| chunk.packed && p.len() < chunk.data.len());
    let len = chunk.data.len() as i32;
    tag.extend((if short.is_some() { -len } else { len }).to_le_bytes());
    if game != Game::Academy {
        tag.extend(sum);
    }
    if let Some(short) = &short {
        tag.extend((short.len() as i32).to_le_bytes());
    }
    tag.extend(short.as_ref().unwrap_or(&chunk.data));
    tag.extend(if game == Game::Academy { sum } else { MAGIC });
    tag
}

/// Where a number of the row stands in the save: the chunk, and a word of it or a word of its text.
#[derive(Clone, Copy)]
enum Place {
    Word([u8; 4], usize),
    Text([u8; 4], usize),
}

/// The place of each number the save has, and the place of the health in the first entity.
fn places(game: Game, all: &[Chunk]) -> Option<(Vec<Option<Place>>, Place)> {
    let find = |tag: &[u8; 4]| all.iter().find(|c| c.tag == *tag);
    let mut out = vec![None; ROW];
    let (stats, ammo, body) = match game {
        Game::Outcast => (49, 97, 134),
        Game::Academy => (49, 97, 145),
        Game::EliteForce => (47, 95, 135),
    };
    if let Some(player) = find(b"ILCG") {
        let w = |i| Place::Word(*b"ILCG", i);
        out[HEALTH] = Some(w(stats));
        out[WEAPONS] = Some(w(stats + 2));
        out[ARMOR] = Some(w(stats + 3));
        for i in 0..if game == Game::EliteForce { 4 } else { 10 } {
            out[AMMO + i] = Some(w(ammo + i));
        }
        if game != Game::EliteForce {
            (0..5).for_each(|i| out[ITEMS + i] = Some(w(ammo + 10 + i)));
        }
        // The Force levels stand at the same distance from the end in every version.
        if let (Game::Academy, Some(from)) = (game, (player.data.len() / 4).checked_sub(644)) {
            (0..16).for_each(|i| out[FORCE + i] = Some(w(from + i)));
        }
        let number = |i: usize| i32_at(&player.data, 4 * i);
        if number(stats + 6)? != 100 || !matches!(number(ammo)?, 0 | 32_000) {
            return None;
        }
    } else {
        if game == Game::EliteForce {
            return None;
        }
        out[HEALTH] = Some(Place::Text(*b"VSVC", 0));
        out[ARMOR] = Some(Place::Text(*b"VSVC", 1));
        out[WEAPONS] = Some(Place::Text(*b"VSVC", 2));
        (0..10).for_each(|i| out[AMMO + i] = Some(Place::Text(*b"OMMA", i)));
        (0..5).for_each(|i| out[ITEMS + i] = Some(Place::Text(*b"YTVI", i)));
        let powers = if game == Game::Outcast { 11 } else { 16 };
        (0..powers).for_each(|i| out[FORCE + i] = Some(Place::Text(*b"VLPF", i)));
    }
    Some((out, Place::Word(*b"TNEG", body)))
}

/// Where a word of a chunk's text stands.
fn token(d: &[u8], n: usize) -> Option<Range<usize>> {
    let end = memchr::memchr(0, d)?;
    let mut at = 0;
    for (i, word) in d[..end].split(|c| *c == b' ').filter(|w| !w.is_empty()).enumerate() {
        at = memchr::memmem::find(&d[at..end], word)? + at;
        if i == n {
            return Some(at..at + word.len());
        }
        at += word.len();
    }
    None
}

fn read(all: &[Chunk], place: Place) -> Option<i32> {
    match place {
        Place::Word(tag, i) => i32_at(&all.iter().find(|c| c.tag == tag)?.data, 4 * i),
        Place::Text(tag, i) => {
            let d = &all.iter().find(|c| c.tag == tag)?.data;
            std::str::from_utf8(&d[token(d, i)?]).ok()?.parse().ok()
        }
    }
}

fn change(all: &mut [Chunk], place: Place, new: i32) -> Option<()> {
    let (Place::Word(tag, i) | Place::Text(tag, i)) = place;
    let d = &mut all.iter_mut().find(|c| c.tag == tag)?.data;
    if matches!(place, Place::Word(..)) {
        d.get_mut(4 * i..4 * i + 4)?.copy_from_slice(&new.to_le_bytes());
        return Some(());
    }
    // The text is followed by zeros up to the chunk's own length.
    let (len, at, new) = (d.len(), token(d, i)?, new.to_string());
    if memchr::memchr(0, d)? + new.len() >= len + at.len() {
        return None;
    }
    d.splice(at, new.into_bytes());
    d.resize(len, 0);
    Some(())
}

fn gather(all: &[Chunk], places: &[Option<Place>]) -> Vec<u8> {
    places.iter().flat_map(|p| p.and_then(|p| read(all, p)).unwrap_or(-1).to_le_bytes()).collect()
}

fn put(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let rebuilt = || {
        let game = game(outer)?;
        let mut all = chunks(outer, game)?;
        let (places, body) = places(game, &all)?;
        let old = words(&gather(&all, &places));
        let mut touched = vec![];
        for (i, (_, b)) in old.into_iter().zip(words(inner)).enumerate().filter(|(_, (a, b))| a != b) {
            for place in places[i].into_iter().chain((i == HEALTH).then_some(body)) {
                change(&mut all, place, b)?;
                let (Place::Word(tag, _) | Place::Text(tag, _)) = place;
                touched.push(tag);
            }
        }
        let mut out = outer.to_vec();
        all.sort_by_key(|c| std::cmp::Reverse(c.at.start));
        for chunk in all.iter().filter(|c| touched.contains(&c.tag)) {
            out.splice(chunk.at.clone(), write(chunk, game));
        }
        Some(out)
    };
    // An empty result is reported as a save that could not be written.
    rebuilt().unwrap_or_default()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let game = game(d).ok_or(problem!(OtherFile, "This is not a save of Jedi Knight II, Jedi Academy or Elite Force"))?;
    let odd = "What the player carries was not found in this save.";
    let all = chunks(d, game).ok_or(problem!(CutOff))?;
    let (places, body) = places(game, &all).ok_or(odd)?;
    let inner = gather(&all, &places);
    let row = words(&inner);
    let ammo: &[(usize, &str, i64)] = if game == Game::EliteForce { &STAR_TREK_AMMO } else { &JEDI_AMMO };
    let within = |i: usize, most: i64| (0..=most).contains(&i64::from(row[i]));
    let sound = (1..=200).contains(&row[HEALTH])
        && read(&all, body) == Some(row[HEALTH])
        && within(ARMOR, 200)
        && row[WEAPONS] >= 0
        && ammo.iter().all(|(i, _, _)| within(AMMO + i, MOST_AMMO))
        && (game == Game::EliteForce || JEDI_ITEMS.iter().all(|(i, _)| within(ITEMS + i, 5)))
        && row[FORCE..].iter().all(|n| (-1..=3).contains(n));
    if !sound {
        return Err(odd.into());
    }

    let mut b = Builder::new(&inner);
    b.inside(d, put);
    if let Some(map) = all.iter().find(|c| c.tag == *b"MCPM") {
        let name = map.data.split(|c| *c == 0).next().unwrap_or_default();
        b.info(&["Save", "Map"], String::from_utf8_lossy(name).into_owned());
    }
    b.ranged(&["Player", "Health"], 4 * HEALTH, Kind::I32, 1, i64::from(row[HEALTH]).max(100));
    b.ranged(&["Player", "Armor"], 4 * ARMOR, Kind::I32, 0, i64::from(row[ARMOR]).max(100));
    for (i, name, most) in ammo {
        b.ranged(&["Ammo", name], 4 * (AMMO + i), Kind::I32, 0, i64::from(row[AMMO + i]).max(*most));
    }
    if game != Game::EliteForce {
        for (i, name) in JEDI_ITEMS {
            b.ranged(&["Items", name], 4 * (ITEMS + i), Kind::I32, 0, 5);
        }
        for (i, name) in JEDI_WEAPONS.iter().enumerate() {
            let name = if i == 0 && game == Game::Outcast { "Bryar pistol" } else { name };
            b.tick(&["Weapons", name, "Owned"], 4 * WEAPONS, Kind::U32, i as u32 + 2);
        }
        if game == Game::Academy {
            b.tick(&["Weapons", "Concussion rifle", "Owned"], 4 * WEAPONS, Kind::U32, 13);
        }
        for (i, name) in FORCE_POWERS.iter().enumerate() {
            // A power that has not been learned is switched off elsewhere as well.
            match row[FORCE + i] {
                1..=3 => _ = b.ranged(&["Force", name], 4 * (FORCE + i), Kind::I32, 1, 3),
                0 => b.info(&["Force", name], 0),
                _ => {}
            }
        }
    }
    let kind = match game {
        Game::Outcast => OUTCAST,
        Game::Academy => ACADEMY,
        Game::EliteForce => ELITE_FORCE,
    };
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(tag: &[u8; 4], packed: bool, mut data: Vec<u8>, len: usize) -> Chunk {
        data.resize(len, 0);
        Chunk { tag: *tag, at: 0..0, packed, data }
    }

    fn save(game: Game, rest: Vec<Chunk>) -> Vec<u8> {
        let mut all = if game == Game::EliteForce { vec![] } else { vec![chunk(b"REV_", false, vec![5], 4)] };
        all.push(chunk(b"MMOC", game != Game::EliteForce, b"level".to_vec(), if game == Game::EliteForce { 128 } else { 64 }));
        all.push(chunk(b"MCPM", true, b"hoth2".to_vec(), 64));
        all.extend(rest);
        all.iter().flat_map(|c| write(c, game)).collect()
    }

    fn numbers(len: usize, set: &[(usize, i32)]) -> Vec<u8> {
        let mut v = vec![0i32; len];
        set.iter().for_each(|(i, n)| v[*i] = *n);
        v.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    #[test]
    fn check_value_is_md4() {
        // MD4 of nothing is 31d6cfe0 d16ae931 b73c59d7 e0c089c0.
        assert_eq!(check(b""), 0xe0cf_d631 ^ 0x31e9_6ad1 ^ 0xd759_3cb7 ^ 0xc089_c0e0);
        for n in [54, 55, 56, 63, 64, 65] {
            let packed = pack(&vec![7; n]);
            assert_eq!(unpack(&packed, n).unwrap(), vec![7; n]);
            check(&vec![7; n]);
        }
    }

    #[test]
    fn a_save_between_levels_is_text() {
        for (game, body) in [(Game::Outcast, 134), (Game::Academy, 145)] {
            let d = save(
                game,
                vec![
                    chunk(b"VSVC", true, b"69 31 3199 0 1 6 2500 0.000000 -90.000000 0.000000 34655".to_vec(), 1024),
                    chunk(b"OMMA", true, b" 32000 100 300 130 347 0 922 10 5 5".to_vec(), 1024),
                    chunk(b"YTVI", true, b" 1 5 0 1 0 0 0".to_vec(), 1024),
                    chunk(b"VLPF", true, b" 2 1 1 1 1 0 3 0 1 1 1 0 0 0 0 1".to_vec(), 1024),
                    chunk(b"TNEG", true, numbers(300, &[(body, 69)]), 1200),
                ],
            );
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Player/Health", 100.into()).unwrap();
            doc.set("/Ammo/Rockets", 10.into()).unwrap();
            doc.set("/Items/Seeker drones", 5.into()).unwrap();
            doc.set("/Force/Force Heal", 3.into()).unwrap();
            doc.set("/Weapons/DEMP 2 gun/Owned", true.into()).unwrap();
            assert!(doc.set("/Ammo/Power cells", 301.into()).is_err());
            assert!(!doc.editable.contains_key("/Force/Mind Trick"));
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            let all = chunks(&out, game).unwrap();
            assert_eq!(read(&all, Place::Word(*b"TNEG", body)), Some(100));
            assert!(all.iter().any(|c| c.data.starts_with(b"100 31 3327 0 1 6 2500 0.000000 -90.000000 0.000000 34655\0")));
        }
    }

    #[test]
    fn filled_past_the_usual_limit_still_opens() {
        let player = numbers(1571, &[(47, 48), (49, 15), (50, 82), (53, 100), (96, 999)]);
        let d = save(Game::EliteForce, vec![chunk(b"TNEG", false, numbers(300, &[(135, 48)]), 1200), chunk(b"ILCG", false, player, 6284)]);
        let mut doc = parse(&d).unwrap();
        doc.set("/Ammo/Starfleet ammunition", 500.into()).unwrap();
        assert!(doc.set("/Ammo/Alien ammunition", 301.into()).is_err());
    }

    #[test]
    fn a_save_in_a_level_holds_the_record() {
        for (game, stats, ammo, body) in [(Game::Outcast, 49, 97, 134), (Game::Academy, 49, 97, 145), (Game::EliteForce, 47, 95, 135)] {
            let packed = game != Game::EliteForce;
            let player = numbers(1571, &[(stats, 48), (stats + 2, 15), (stats + 3, 82), (stats + 6, 100), (ammo, 32000), (ammo + 2, 200)]);
            let d = save(game, vec![chunk(b"TNEG", packed, numbers(300, &[(body, 48)]), 1200), chunk(b"ILCG", packed, player, 6284)]);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Player/Health", 90.into()).unwrap();
            doc.set(if packed { "/Ammo/Blaster packs" } else { "/Ammo/Alien ammunition" }, 299.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            assert_eq!(read(&chunks(&out, game).unwrap(), Place::Word(*b"ILCG", ammo + 2)), Some(299));
            // A damaged check value is refused.
            let mut bad = d.clone();
            let n = bad.len();
            bad[n - 6] ^= 1;
            assert!(parse(&bad).is_err());
            assert!(parse(&d[..n - 1]).is_err());
        }
    }
}
