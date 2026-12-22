//! Dungeon Siege saves (`.dssave`): a tank archive with the party as text in `party.gas` and the
//! whole world in `world.xdat`, where every value stands behind its name. The game keeps gold and
//! skills in both, so both are written. Every skill has experience and a level that follows from it.

use super::fields::{Builder, Checksum, Kind};
use super::tank::{after, Tank};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::ops::Range;

pub const KIND: &str = "Dungeon Siege save";
const MAGIC: &[u8; 8] = b"DSigTank";
/// The most gold in a public save.
const MOST_GOLD: i64 = 6_787_127;
const MOST_LEVEL: i64 = 150;

/// How `world.xdat` and `party.gas` call the skills, in the order the first keeps them.
const SKILLS: [(&str, &str); 8] = [
    ("Uber", "uber"),
    ("Strength", "strength"),
    ("Intelligence", "intelligence"),
    ("Dexterity", "dexterity"),
    ("Melee", "melee"),
    ("Ranged", "ranged"),
    ("Nature Magic", "nature_magic"),
    ("Combat Magic", "combat_magic"),
];

/// The experience each level takes, from the player guide on Planet Dungeon Siege.
#[rustfmt::skip]
const LEVELS: [u64; 151] = [0,
    70, 650, 1_450, 2_350, 3_350, 4_650, 6_650, 9_450, 12_950, 17_100,
    22_000, 27_800, 34_300, 41_300, 49_191, 58_327, 68_882, 81_054, 95_071, 111_190,
    129_706, 150_954, 175_317, 203_567, 236_338, 274_352, 318_449, 369_600, 428_936, 497_766,
    577_609, 670_226, 777_662, 902_288, 1_046_855, 1_214_551, 1_409_080, 1_634_732, 1_896_489, 2_200_128,
    2_552_348, 2_960_924, 3_434_872, 3_984_651, 4_622_395, 5_362_179, 6_220_327, 7_215_779, 8_370_504, 9_709_985,
    11_263_782, 13_066_188, 15_156_978, 17_582_294, 20_395_661, 23_659_167, 27_444_833, 31_836_207, 36_930_200, 42_839_232,
    49_780_637, 58_283_859, 68_700_306, 81_460_453, 97_091_634, 116_239_830, 139_696_370, 168_430_631, 203_630_102, 246_749_453,
    299_570_658, 364_276_635, 443_541_456, 540_640_862, 659_587_634, 805_297_430, 983_791_930, 1_202_447_693, 1_470_301_002, 1_798_421_306,
    2_200_368_678, 2_692_754_209, 3_295_926_485, 4_034_812_522, 4_939_947_918, 6_048_738_778, 7_407_007_581, 9_070_886_865, 11_109_138_988, 13_605_997_839,
    16_664_649_931, 20_411_498_744, 25_001_388_540, 30_624_003_540, 37_511_706_915, 45_949_143_550, 56_285_003_427, 68_946_431_776, 84_456_681_504, 103_456_737_421,
    126_731_805_919, 155_243_764_829, 190_170_914_494, 232_956_672_834, 285_369_226_800, 349_574_605_408, 428_226_194_203, 524_574_390_477, 642_600_930_913, 787_183_442_946,
    964_297_020_188, 1_181_261_152_309, 1_447_042_214_156, 1_772_624_014_920, 2_171_461_720_855, 2_660_037_910_626, 3_258_543_743_095, 3_991_713_387_870, 4_889_846_202_719, 5_990_058_900_910,
    7_337_819_456_193, 8_988_826_136_414, 11_011_309_319_686, 13_488_851_219_194, 16_523_840_046_091, 20_241_701_359_039, 24_796_081_467_402, 30_375_197_100_145, 37_209_613_750_256, 45_581_774_146_643,
    55_837_670_632_215, 68_401_143_827_042, 83_791_398_490_705, 102_644_460_453_692, 125_739_461_358_351, 154_030_837_466_559, 188_687_773_199_113, 231_142_519_471_492, 283_149_583_655_156, 346_858_237_280_144,
    424_901_337_970_755, 520_504_136_316_754, 637_617_564_290_602, 781_081_513_558_566, 956_824_851_411_821, 1_172_110_440_282_060, 1_435_835_286_648_100, 1_758_898_223_446_500, 2_154_650_321_024_540, 2_639_446_640_557_650,
];

fn level_of(xp: f64) -> f64 {
    let n = LEVELS.partition_point(|&l| l as f64 <= xp).max(1);
    match LEVELS.get(n) {
        Some(&next) => (n - 1) as f64 + (xp - LEVELS[n - 1] as f64) / (next - LEVELS[n - 1]) as f64,
        None => MOST_LEVEL as f64,
    }
}

/// Experience that is surely enough for a level: the guide rounds, so a thousandth of the next one
/// comes on top.
fn enough(level: usize) -> Option<f64> {
    let xp = *LEVELS.get(level)? as f64;
    Some(match LEVELS.get(level + 1) {
        Some(&next) if level > 0 => (xp + (next as f64 - xp) / 1000.0).ceil(),
        _ => xp,
    })
}

/// A number the way the game writes one: six digits, and three for an exponent.
fn number(x: f64) -> String {
    let text = format!("{x:.5e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    let trim = |t: &str| if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t.to_string() };
    if (-4..6).contains(&power) {
        trim(&format!("{x:.*}", (5 - power) as usize))
    } else {
        format!("{}e{}{:03}", trim(digits), if power < 0 { '-' } else { '+' }, power.abs())
    }
}

/// Where a skill's numbers are in `world.xdat`.
#[derive(Clone, Copy, Default)]
struct Place {
    xp: usize,
    next: usize,
    level: usize,
}

#[derive(Default)]
struct Hero {
    name: String,
    class: String,
    /// Where the level and the experience of each skill are in `party.gas`.
    text: [[Range<usize>; 2]; 8],
    xp: [f64; 8],
    /// What every hero has on top of the levels: 10 for the attributes.
    bias: [i64; 8],
    /// The same skills in `world.xdat`.
    world: Option<[Place; 8]>,
    /// The levels follow from the experience, so they can be written.
    known: bool,
}

struct Party {
    text: Vec<u8>,
    world: Option<Vec<u8>>,
    heroes: Vec<Hero>,
    gold: i64,
    /// Every place in the text and in the world that holds the party's gold.
    gold_text: Vec<Range<usize>>,
    gold_world: Vec<usize>,
}

/// The heroes and the gold in `party.gas`.
fn heroes(text: &[u8]) -> Option<(Vec<Hero>, Vec<Range<usize>>)> {
    let (mut heroes, mut gold) = (Vec::<Hero>::new(), vec![]);
    let (mut at, mut in_skills) = (0, false);
    for line in text.split_inclusive(|&b| b == b'\n') {
        let from = at;
        at += line.len();
        let row = line.trim_ascii();
        match row {
            b"[member]" => heroes.push(Hero::default()),
            b"[skills]" => in_skills = true,
            b"}" => in_skills = false,
            _ => {}
        }
        let Some(eq) = line.windows(3).position(|w| w == b" = ") else { continue };
        let Some(end) = line.iter().rposition(|&b| b == b';').filter(|&e| e >= eq + 3) else { continue };
        let key = std::str::from_utf8(line[..eq].trim_ascii()).ok()?;
        let place = from + eq + 3..from + end;
        let value: String = line[eq + 3..end].iter().map(|&b| b as char).collect();
        if key == "gold" {
            gold.push(place);
            continue;
        }
        let Some(hero) = heroes.last_mut() else { continue };
        if key == "screen_name" && hero.name.is_empty() {
            hero.name = value.trim_matches('"').to_string();
        } else if key == "actor_class" && hero.class.is_empty() {
            hero.class = value.trim_matches('"').to_string();
        } else if in_skills {
            let found = SKILLS.iter().position(|s| key.strip_prefix(s.1).is_some_and(|r| r == "_level" || r == "_xp"));
            if let Some(i) = found {
                hero.text[i][usize::from(key.ends_with("_xp"))] = place;
            }
        }
    }
    Some((heroes, gold))
}

/// The skills that start at `at` in `world.xdat`, right after their list's name.
fn skills(d: &[u8], mut at: usize) -> Option<[Place; 8]> {
    let mut out = [Place::default(); 8];
    let word = |at: &mut usize, w: &str| {
        let end = *at + w.len();
        (d.get(*at..end)? == w.as_bytes() && *d.get(end)? == 0).then(|| *at = end + 1)
    };
    for (i, (name, _)) in SKILLS.iter().enumerate() {
        word(&mut at, &i.to_string())?;
        word(&mut at, "m_sname")?;
        word(&mut at, name)?;
        word(&mut at, "m_sclass")?;
        at += d.get(at..)?.iter().position(|&b| b == 0)? + 1;
        for (w, size) in [("m_strinfluence", 4), ("m_dexinfluence", 4), ("m_intinfluence", 4), ("m_xp", 8), ("m_xp_nextlevel", 8), ("m_level", 4), ("m_levelbias", 4), ("m_levelbiasmodifier", 4), ("m_maxlevel", 4), ("m_pgo", 4)] {
            word(&mut at, w)?;
            match w {
                "m_xp" => out[i].xp = at,
                "m_xp_nextlevel" => out[i].next = at,
                "m_level" => out[i].level = at,
                _ => {}
            }
            at += size;
        }
    }
    (at <= d.len()).then_some(out)
}

fn f64_at(d: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(std::array::from_fn(|i| d[at + i]))
}

fn load(d: &[u8]) -> Option<Party> {
    let tank = Tank::new(d, MAGIC)?;
    let text = tank.get("party.gas")?;
    let has_world = tank.names().any(|n| n.eq_ignore_ascii_case("world.xdat"));
    let world = if has_world { Some(tank.get("world.xdat")?) } else { None };
    let (mut heroes, gold_text) = heroes(&text)?;
    let said = |r: &Range<usize>| std::str::from_utf8(&text[r.clone()]).ok().and_then(|t| t.parse::<f64>().ok());
    let marks = |w: &[u8]| world.as_ref().map(|d| after(d, w)).unwrap_or_default();
    let lists: Vec<[Place; 8]> = marks(b"m_skills\0").into_iter().filter_map(|at| skills(world.as_ref()?, at)).collect();
    for h in &mut heroes {
        let Some(levels) = h.text.iter().map(|t| said(&t[0])).collect::<Option<Vec<f64>>>() else { continue };
        for i in 0..8 {
            h.xp[i] = said(&h.text[i][1]).unwrap_or(-1.0);
            h.bias[i] = if levels[i] - level_of(h.xp[i]) > 5.0 { 10 } else { 0 };
        }
        // The world keeps the experience in full; the text has six digits of it.
        let same = |l: &&[Place; 8]| (0..8).all(|i| world.as_ref().is_some_and(|d| number(f64_at(d, l[i].xp)) == number(h.xp[i])));
        let found: Vec<_> = lists.iter().filter(same).collect();
        if let ([one], Some(d)) = (&found[..], &world) {
            h.world = Some(**one);
            h.xp = one.map(|p| f64_at(d, p.xp));
        }
        h.known = h.world.is_some() == world.is_some() && (0..8).all(|i| h.xp[i] >= 0.0 && (level_of(h.xp[i]) + h.bias[i] as f64 - levels[i]).abs() < 0.01);
    }
    let gold = said(gold_text.last()?)? as i64;
    let gold_world = match &world {
        Some(d) => marks(b"\0gold\0").into_iter().filter(|&at| d.get(at..at + 4) == Some(&(gold as i32).to_le_bytes()[..])).collect(),
        None => vec![],
    };
    Some(Party { heroes, gold, gold_text, gold_world, world, text })
}

/// The skills shown, in this order.
const SHOWN: [(usize, &str); 7] = [(4, "Melee"), (5, "Ranged"), (6, "Nature magic"), (7, "Combat magic"), (1, "Strength"), (3, "Dexterity"), (2, "Intelligence")];

fn shown_level(h: &Hero, skill: usize) -> i64 {
    level_of(h.xp[skill]) as i64 + h.bias[skill]
}

/// The numbers on the screen: the gold, then the levels of every hero.
fn numbers(p: &Party) -> Vec<u8> {
    let levels = p.heroes.iter().flat_map(|h| SHOWN.iter().map(|&(i, _)| shown_level(h, i)));
    std::iter::once(p.gold).chain(levels).flat_map(|n| (n as i32).to_le_bytes()).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && Tank::new(d, MAGIC).is_some_and(|t| t.names().any(|n| n.eq_ignore_ascii_case("party.gas")))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let party = load(d).ok_or("this save could not be read")?;
    let info = Tank::new(d, MAGIC).and_then(|t| t.get("info.gas")).unwrap_or_default();
    let info: String = info.iter().map(|&b| b as char).collect();
    let buf = numbers(&party);
    let mut b = Builder::new(&buf);
    for (label, key) in [("Place", "map_screen_name"), ("Play time", "time_elapsed_text")] {
        if let Some(v) = info.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix("\";")) {
            b.info(&["Overview", label], v);
        }
    }
    // Every hero and the party itself name the same gold, in the text and in the world.
    let same = party.gold_text.iter().all(|r| party.text[r.clone()] == party.text[party.gold_text[0].clone()]);
    if same && i32::try_from(party.gold).is_ok() && party.gold_text.len() == party.heroes.len() + 1 && (party.world.is_none() || party.gold_world.len() == party.heroes.len()) {
        b.ranged(&["Overview", "Gold"], 0, Kind::I32, 0, MOST_GOLD);
    } else {
        b.info(&["Overview", "Gold"], party.gold);
    }
    let mut used = Map::new();
    for (n, h) in party.heroes.iter().enumerate() {
        let name = unique_key(&used, if h.name.is_empty() { "?" } else { &h.name });
        used.insert(name.clone(), Value::Null);
        b.info(&["Party", &name, "Class"], h.class.as_str());
        b.info(&["Party", &name, "Level"], level_of(h.xp[0]) as i64);
        for (i, &(skill, label)) in SHOWN.iter().enumerate() {
            let path = ["Party", &name, label];
            if h.known {
                b.ranged(&path, 4 + (n * SHOWN.len() + i) * 4, Kind::I32, h.bias[skill], MOST_LEVEL);
                if skill >= 4 {
                    // The character level shown follows from these.
                    b.moves(&path);
                }
            } else {
                b.info(&path, shown_level(h, skill));
            }
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

/// Writes the numbers of the screen that changed into both files of the save.
fn put(d: &[u8], new: &[u8]) -> Vec<u8> {
    write(d, new).unwrap_or_default()
}

fn write(d: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let mut party = load(d)?;
    let old = numbers(&party);
    (old.len() == new.len()).then_some(())?;
    if old == new {
        return Some(d.to_vec());
    }
    let at = |d: &[u8], i: usize| i64::from(i32::from_le_bytes(std::array::from_fn(|b| d[i * 4 + b])));
    let mut text: Vec<(Range<usize>, String)> = vec![];
    if at(new, 0) != at(&old, 0) {
        text.extend(party.gold_text.iter().map(|r| (r.clone(), at(new, 0).to_string())));
        for &g in &party.gold_world {
            party.world.as_mut()?[g..g + 4].copy_from_slice(&new[..4]);
        }
    }
    for (n, h) in party.heroes.iter_mut().enumerate() {
        let mut changed = vec![];
        for (i, &(skill, _)) in SHOWN.iter().enumerate() {
            let place = 1 + n * SHOWN.len() + i;
            if at(new, place) != at(&old, place) {
                h.xp[skill] = enough(usize::try_from(at(new, place) - h.bias[skill]).ok()?)?;
                changed.push(skill);
            }
        }
        if changed.iter().any(|&s| s >= 4) {
            // The character level comes from the four fighting skills together.
            h.xp[0] = h.xp[4..].iter().sum();
            changed.push(0);
        }
        for skill in changed {
            let (xp, level) = (h.xp[skill], level_of(h.xp[skill]));
            text.push((h.text[skill][0].clone(), number(level + h.bias[skill] as f64)));
            text.push((h.text[skill][1].clone(), number(xp)));
            if let (Some(places), Some(world)) = (&h.world, party.world.as_mut()) {
                let p = places[skill];
                let next = LEVELS[(level as usize + 1).min(LEVELS.len() - 1)];
                world[p.xp..p.xp + 8].copy_from_slice(&xp.to_le_bytes());
                world[p.next..p.next + 8].copy_from_slice(&(next as f64).to_le_bytes());
                world[p.level..p.level + 4].copy_from_slice(&(level as f32).to_le_bytes());
            }
        }
    }
    text.sort_by_key(|t| std::cmp::Reverse(t.0.start));
    for (place, value) in text {
        party.text.splice(place, value.into_bytes());
    }
    let mut files = vec![("party.gas", party.text)];
    files.extend(party.world.map(|w| ("world.xdat", w)));
    Tank::new(d, MAGIC)?.with(&files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str, xp: [f64; 8]) -> (String, Vec<u8>) {
        let mut text = format!("\t\t[0]\n\t\t{{\n\t\t\t[member]\n\t\t\t{{\n\t\t\t\tactor_class = \"Knight\";\n\t\t\t\tgold = 500;\n\t\t\t\tscreen_name = \"{name}\";\n\t\t\t\t[skills]\n\t\t\t\t{{\n");
        let mut world = b"selected\0\0gold\0\xF4\x01\0\0m_skills\0".to_vec();
        for (i, (long, key)) in SKILLS.iter().enumerate() {
            let bias = if (1..4).contains(&i) { 10.0 } else { 0.0 };
            text += &format!("\t\t\t\t\t{key}_level = {};\n\t\t\t\t\t{key}_xp = {};\n", number(level_of(xp[i]) + bias), number(xp[i]));
            world.extend(format!("{i}\0m_sname\0{long}\0m_sclass\0Fighter\0").bytes());
            for w in ["m_strinfluence", "m_dexinfluence", "m_intinfluence"] {
                world.extend([w.as_bytes(), &[0; 5]].concat());
            }
            world.extend([b"m_xp\0", &xp[i].to_le_bytes()[..], b"m_xp_nextlevel\0", &[0; 8], b"m_level\0", &(level_of(xp[i]) as f32).to_le_bytes()].concat());
            for w in ["m_levelbias", "m_levelbiasmodifier", "m_maxlevel", "m_pgo"] {
                world.extend([w.as_bytes(), &[0; 5]].concat());
            }
        }
        (text + "\t\t\t\t}\n\t\t\t}\n\t\t}\n", world)
    }

    fn save(with_world: bool) -> Vec<u8> {
        let a = person("Friend", [137_845.0, 34_137.5, 901.4, 4869.25, 136_615.625, 1002.125, 0.0, 227.25]);
        let b = person("Helper", [70.0, 38.0, 22.0, 25.0, 0.0, 0.0, 70.0, 0.0]);
        let text = format!("[party]\n{{\n{}{}\t[party]\n\t{{\n\t\tgold = 500;\n\t}}\n}}\n", a.0, b.0);
        let info = b"[info]\n{\n\tmap_screen_name = \"Kingdom of Ehb\";\n\ttime_elapsed_text = \"13:44:27\";\n}\n".to_vec();
        let world = [&b"DSigDXfr"[..], &a.1, &[7; 40_000], &b.1].concat();
        let mut files = vec![("info.gas", info), ("party.gas", text.into_bytes())];
        if with_world {
            files.push(("world.xdat", world));
        }
        super::super::tank::tests::pack(MAGIC, &files)
    }

    #[test]
    fn levels_and_numbers_match_the_game() {
        assert!((level_of(136_615.640625) - 21.325288).abs() < 1e-3);
        assert_eq!(level_of(2350.0), 4.0);
        // A save can leave a skill's experience out.
        assert_eq!(level_of(-1.0) as i64, 0);
        assert!(LEVELS.windows(2).all(|w| w[0] < w[1]));
        for (x, t) in [(18_133_616.0, "1.81336e+007"), (22.9749, "22.9749"), (70.0, "70"), (0.0, "0"), (0.480985, "0.480985"), (136_616.4, "136616"), (2_639_446_640_557_650.0, "2.63945e+015")] {
            assert_eq!(number(x), t);
        }
    }

    #[test]
    fn edits_gold_and_levels_in_both_files() {
        for with_world in [true, false] {
            let d = save(with_world);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            let at = |p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
            assert_eq!(at("/Overview/Place"), "Kingdom of Ehb");
            assert_eq!(at("/Overview/Gold"), 500);
            assert_eq!(at("/Party/Friend/Level"), 21);
            assert_eq!(at("/Party/Friend/Strength"), 22);
            assert_eq!(at("/Party/Helper/Nature magic"), 1);
            assert!(doc.set("/Party/Friend/Melee", 151.into()).is_err());
            assert!(doc.set("/Party/Friend/Strength", 9.into()).is_err());
            doc.set("/Overview/Gold", 6000.into()).unwrap();
            doc.set("/Party/Friend/Ranged", 30.into()).unwrap();
            doc.set("/Party/Helper/Strength", 25.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let party = load(&out).unwrap();
            let text = String::from_utf8(party.text.clone()).unwrap();
            assert_eq!(text.matches("gold = 6000;").count(), 3);
            assert!(text.contains("ranged_level = 30.001;\n\t\t\t\t\tranged_xp = 497846;"));
            assert!(text.contains("strength_level = 25.0011;\n\t\t\t\t\tstrength_xp = 49201;"));
            // The text keeps six digits.
            assert!((party.heroes[0].xp[0] - 634_688.875).abs() < 0.2);
            assert_eq!(party.gold_world.len(), if with_world { 2 } else { 0 });
            assert!(party.heroes.iter().all(|h| h.known && h.world.is_some() == with_world));
            let again = parse(&out).unwrap();
            assert_ne!(again.view.pointer("/Party/Friend/Level"), doc.view.pointer("/Party/Friend/Level"));
            assert!(doc.reshaped() && doc.agrees_with(&again));
            assert_eq!(again.view.pointer("/Party/Friend/Ranged").unwrap(), 30);
            assert_eq!(again.view.pointer("/Party/Friend/Melee").unwrap(), 21);
            assert!(again.editable.contains_key("/Overview/Gold"));
        }
    }
}
