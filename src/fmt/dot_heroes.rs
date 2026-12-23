//! 3D Dot Game Heroes (PlayStation 3): `DATA.SAV`, big-endian and without a sum. The hero's name
//! and the name of their model come first, so everything after them moves with their length.
//! Places, names and limits from game-tools-collection (MIT).

use super::fields::{Builder, Checksum, Choices, Kind};
use crate::tree::TreeDoc;
use std::sync::{Arc, OnceLock};

pub const KIND: &str = "3D Dot Game Heroes save";

/// The length of a save without its two names.
const REST: usize = 209_578;
const SWORD: usize = 0x16E;
const SWORD_SIZE: usize = 12;
/// The columns of a sword after its potential, and where they are in its record.
const TRAITS: [(&str, usize); 7] = [("Length", 5), ("Width", 6), ("Strength", 9), ("Spin", 7), ("Beam", 8), ("Pierce", 10), ("Special", 11)];
const SHIELDS: [&str; 6] = ["Shield", "Iron Shield", "Magic Shield", "Fire Shield", "Bolt Shield", "Hero Shield"];
const BOTTLES: [(&str, usize); 4] = [("Empty Bottle", 0xA2), ("Red Potion", 0x79), ("Blue Potion", 0x7B), ("Elixir", 0xB5)];

/// Life in half hearts and magic, and the most of each.
const LIFE: usize = 0x5F;
const HEARTS: usize = 0x5E;
const MAGIC: usize = 0x61;
const TOP_MAGIC: usize = 0x60;
/// What is counted, the bag for it, where both are, and what each size of bag holds.
const BAGS: [(&str, &str, usize, usize, [i64; 5]); 2] = [("Bombs", "Bomb bag", 0x5A, 0xA5, [0, 10, 20, 30, 40]), ("Arrows", "Quiver", 0x5B, 0xB0, [0, 15, 30, 60, 99])];

struct Sword {
    name: &'static str,
    potential: i64,
    traits: [(u8, u8); 7],
}

const fn sword(name: &'static str, potential: i64, traits: [(u8, u8); 7]) -> Sword {
    Sword { name, potential, traits }
}

/// The swords, their potential, and what each trait goes from and to.
const SWORDS: [Sword; 24] = [
    sword("Ancient Sword", 2300, [(2, 5), (1, 5), (3, 9), (1, 1), (0, 0), (0, 1), (0, 0)]),
    sword("Holy Sword", 4800, [(0, 9), (0, 9), (7, 16), (1, 1), (0, 1), (0, 1), (0, 0)]),
    sword("Hero Sword", 7500, [(0, 12), (0, 12), (15, 19), (1, 1), (0, 2), (0, 1), (0, 0)]),
    sword("Luck Mallet", 4400, [(0, 0), (0, 0), (4, 6), (0, 1), (0, 0), (0, 0), (1, 5)]),
    sword("Gorgon Sword", 5800, [(0, 6), (0, 7), (5, 9), (1, 1), (0, 0), (0, 0), (1, 5)]),
    sword("Luck Sword", 6800, [(0, 8), (0, 5), (6, 12), (0, 1), (0, 0), (0, 0), (1, 5)]),
    sword("Wing Sword", 4200, [(0, 0), (0, 0), (1, 4), (0, 0), (0, 0), (0, 0), (1, 5)]),
    sword("Star Sword", 7400, [(0, 9), (0, 8), (8, 15), (0, 1), (0, 0), (0, 0), (1, 5)]),
    sword("Mage Sword", 3000, [(0, 4), (0, 5), (9, 13), (0, 1), (0, 2), (0, 0), (1, 1)]),
    sword("Rare Fish", 1800, [(0, 18), (0, 18), (4, 4), (1, 1), (0, 0), (0, 0), (0, 0)]),
    sword("Sword", 0, [(0, 0), (0, 0), (3, 3), (1, 1), (0, 0), (0, 0), (0, 0)]),
    sword("Excalibur", 6600, [(0, 17), (0, 17), (13, 18), (1, 1), (0, 0), (0, 1), (0, 0)]),
    sword("Katana", 6200, [(0, 20), (0, 0), (9, 16), (0, 1), (0, 0), (1, 1), (0, 0)]),
    sword("Moon Sword", 5350, [(0, 18), (0, 15), (20, 20), (1, 1), (0, 2), (1, 1), (0, 0)]),
    sword("Wyrm Sword", 6000, [(0, 0), (0, 14), (10, 15), (0, 0), (0, 0), (1, 1), (0, 0)]),
    sword("Orihalcon", 6700, [(0, 0), (0, 20), (15, 20), (0, 1), (0, 0), (1, 1), (0, 0)]),
    sword("Karasawa", 4400, [(0, 0), (0, 0), (14, 19), (0, 0), (1, 3), (0, 0), (0, 0)]),
    sword("Wood Bat", 3000, [(0, 8), (0, 4), (2, 10), (1, 1), (0, 0), (0, 0), (0, 0)]),
    sword("Home Run Bat", 3400, [(0, 12), (0, 6), (7, 13), (1, 1), (0, 0), (0, 0), (0, 0)]),
    sword("Giga Sword", 10000, [(0, 20), (0, 20), (9, 20), (0, 1), (0, 3), (0, 1), (0, 0)]),
    sword("Claymore", 5800, [(0, 8), (0, 12), (6, 13), (0, 1), (0, 0), (0, 1), (0, 0)]),
    sword("Beam Saber", 3000, [(0, 5), (0, 0), (14, 16), (1, 1), (0, 3), (0, 1), (0, 0)]),
    sword("Gungnir", 5500, [(0, 20), (0, 0), (18, 19), (0, 0), (0, 0), (1, 1), (0, 0)]),
    sword("Gladius", 7000, [(0, 2), (0, 18), (13, 19), (0, 1), (0, 0), (0, 1), (0, 0)]),
];

struct Head {
    name: String,
    model: String,
    /// Where the hero's own data starts, less four.
    looks: usize,
    base: usize,
}

fn long(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn head(d: &[u8]) -> Option<Head> {
    let first = long(d, 0).filter(|n| *n <= 256)?;
    let second = long(d, first + 0x10).filter(|n| *n <= 256)?;
    let base = first + second;
    if d.len() != REST + base {
        return None;
    }
    // The game writes in wide letters; plain ones read better and mean the same.
    let plain = |c: char| if ('！'..='～').contains(&c) { char::from_u32(c as u32 - 0xFEE0).unwrap_or(c) } else { c };
    let text = |at: usize, n: usize| std::str::from_utf8(&d[at..at + n]).ok().map(|s| s.chars().map(plain).collect());
    let h = Head { name: text(4, first)?, model: text(first + 0x14, second)?, looks: first, base };
    let swords = (0..SWORDS.len()).all(|i| d[base + SWORD + i * SWORD_SIZE] <= 1);
    (swords && long(d, first + 8)? <= 1 && long(d, first + 12)? <= 5 && long(d, base + 0x38)? <= 2).then_some(h)
}

/// The hearts and magic a class has on top of what the save counts.
fn extra(d: &[u8], h: &Head) -> (i64, i64) {
    if long(d, h.base + 0x38) == Some(2) {
        return (0, 0);
    }
    match long(d, h.looks + 12).unwrap_or(0) / 2 {
        0 => (2, 0),
        1 => (1, 1),
        _ => (0, 2),
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let h = head(d)?;
    let at = |off: usize| h.base + off;
    let byte = |off: usize| i64::from(d[at(off)]);
    let mut b = Builder::new(d);
    b.big_endian = true;
    let kind = long(d, h.looks + 12)?;
    b.info(&["Status", "Name"], h.name.clone());
    if !h.model.is_empty() {
        b.info(&["Status", "Model"], h.model.clone());
    }
    b.info(&["Status", "Class"], ["Hero", "Royal", "Scholar"][kind / 2]);
    b.ranged(&["Status", "Gold"], at(0x56), Kind::U32, 0, 9999);
    let (hearts, magic) = extra(d, &h);
    // Life is kept in half hearts, and the most of it without what the class adds.
    let number = |b: &mut Builder, path: &[&str], off: usize, now: i64, lo: i64, hi: i64| {
        b.count(path, now, lo.min(now), hi.max(now), format!("byte:{off}"));
    };
    number(&mut b, &["Status", "Life (half hearts)"], LIFE, byte(LIFE), 1, (16 + hearts) * 2);
    number(&mut b, &["Status", "Hearts"], HEARTS, byte(HEARTS) / 2 + hearts, 1 + hearts, 16 + hearts);
    number(&mut b, &["Status", "Magic"], MAGIC, byte(MAGIC), 0, 16 + magic);
    number(&mut b, &["Status", "Highest magic"], TOP_MAGIC, byte(TOP_MAGIC) + magic, magic, 16 + magic);

    let owned = |i: usize| d[at(SWORD + i * SWORD_SIZE)] == 1;
    let held: Vec<_> = SWORDS.iter().enumerate().filter(|(i, _)| owned(*i) || byte(0x5C) == *i as i64 + 1).map(|(i, s)| (s.name.to_string(), i as u64 + 1)).collect();
    b.pick(&["Status", "Sword"], at(0x5C), Kind::U8, &held);
    let shields: Vec<String> = SHIELDS.map(String::from).into();
    if let Some(now) = shields.get(d[at(0x5D)] as usize).cloned() {
        static ALL: OnceLock<Choices> = OnceLock::new();
        let all = ALL.get_or_init(|| Choices::new(&shields.iter().cloned().zip(0..).collect::<Vec<_>>()));
        b.option_from(&["Status", "Shield"], all, &now, "shield:93".into());
    }

    for (what, bag, count, held, sizes) in BAGS {
        if d[at(held)] as usize >= sizes.len() {
            continue;
        }
        number(&mut b, &["Items", what, "Count"], count, byte(count), 0, sizes[4]);
        b.option_at(&["Status", bag], sizes.map(|n| n.to_string()).into(), d[at(held)].into(), format!("bag:{held}"));
    }
    for (name, off) in BOTTLES {
        number(&mut b, &["Items", name, "Count"], off, byte(off), 0, 4);
    }
    for (name, off, hi) in [("Sun Stone", 0x7F, 9), ("Sleeping Bag", 0x81, 9), ("Magical Bag", 0x82, 9), ("Tent", 0x83, 1), ("Candle", 0x84, 9), ("Lamp", 0x85, 9), ("Wind Wing", 0x9E, 9), ("Small Block", 0xA1, 99)] {
        b.ranged(&["Items", name, "Count"], at(off), Kind::U8, 0, hi);
    }

    for (i, s) in SWORDS.iter().enumerate() {
        let r = at(SWORD + i * SWORD_SIZE);
        if !owned(i) {
            b.choose(&["Swords", s.name, "Owned"], format!("sword:{i}"));
            continue;
        }
        b.info(&["Swords", s.name, "Owned"], true);
        let limit = |b: &mut Builder, what: &str, at: usize, kind: Kind, lo: i64, hi: i64, now: i64| {
            if hi > lo || now != lo {
                b.ranged(&["Swords", s.name, what], at, kind, lo, hi);
            }
        };
        limit(&mut b, "Potential", r + 3, Kind::U16, 0, s.potential, i64::from(d[r + 3]) << 8 | i64::from(d[r + 4]));
        for ((what, off), (lo, hi)) in TRAITS.into_iter().zip(s.traits) {
            limit(&mut b, what, r + off, Kind::U8, lo.into(), hi.into(), d[r + off].into());
        }
    }
    for l in include_str!("data/dot_heroes.tsv").lines() {
        let mut p = l.split('\t');
        let (Some(group), Some(off), Some(bit), Some(name)) = (p.next(), p.next().and_then(|x| x.parse().ok()), p.next().and_then(|x| x.parse().ok()), p.next()) else { continue };
        b.tick(&[group, name, if group == "Bestiary" { "Seen" } else if group == "Tools" { "Owned" } else { "Opened" }], at(off), Kind::U8, bit);
    }
    Some(b.finish_with(KIND, Checksum::None, Some(post)).with_note(crate::i18n::tx("Close the emulator first.")))
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let h = head(d).ok_or("The save changed while it was open.")?;
    let base = h.base;
    let (hearts, magic) = extra(d, &h);
    for (tag, value) in changes {
        let Some((what, n)) = tag.split_once(':').and_then(|(w, n)| Some((w, n.parse::<usize>().ok()?))) else { continue };
        match what {
            // The hero has every shield up to the one in use.
            "shield" => {
                let now = SHIELDS.iter().position(|s| s == value).ok_or("There is no such shield.")?;
                d[base + n] = now as u8;
                for i in 0..SHIELDS.len() {
                    d[base + 0xBB + i] = u8::from(i <= now);
                }
            }
            "byte" => {
                let v: i64 = value.parse().map_err(|_| "this must be a whole number")?;
                let raw = match n {
                    HEARTS => (v - hearts) * 2 + i64::from(d[base + n] & 1),
                    TOP_MAGIC => v - magic,
                    _ => v,
                };
                d[base + n] = u8::try_from(raw).map_err(|_| "this must be a whole number")?;
            }
            "bag" => {
                let sizes = BAGS.iter().find(|b| b.3 == n).map(|b| b.4).unwrap_or_default();
                d[base + n] = sizes.iter().position(|s| s.to_string() == *value).ok_or("There is no such bag.")? as u8;
            }
            _ => {
                let r = base + SWORD + n * SWORD_SIZE;
                if value != "true" {
                    continue;
                }
                d[r] = 1;
                if d[r + 3..r + SWORD_SIZE].iter().all(|x| *x == 0) {
                    d[r + 3..r + 5].copy_from_slice(&(SWORDS[n].potential as u16).to_be_bytes());
                    for ((_, off), (lo, _)) in TRAITS.into_iter().zip(SWORDS[n].traits) {
                        d[r + off] = lo;
                    }
                }
            }
        }
    }
    let touched = |spots: &[usize]| changes.iter().any(|c| spots.iter().any(|s| c.0.split(':').nth(1) == Some(&s.to_string())));
    let byte = |off: usize| i64::from(d[base + off]);
    if touched(&BOTTLES.map(|x| x.1)) && BOTTLES.iter().map(|x| byte(x.1)).sum::<i64>() > 4 {
        return Err(crate::i18n::tr("There are only four bottles.").into());
    }
    if touched(&[LIFE, HEARTS]) && byte(LIFE) > byte(HEARTS) + hearts * 2 {
        return Err(crate::i18n::tr("There is more life than the hearts hold.").into());
    }
    if touched(&[MAGIC, TOP_MAGIC]) && byte(MAGIC) > byte(TOP_MAGIC) + magic {
        return Err(crate::i18n::tr("There is more magic than the highest magic allows.").into());
    }
    for (_, _, count, bag, sizes) in BAGS {
        if touched(&[count, bag]) && sizes.get(d[base + bag] as usize).is_some_and(|n| byte(count) > *n) {
            return Err(crate::i18n::tr("There is more in the bag than it holds.").into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> Vec<u8> {
        let mut d = vec![0; REST + name.len()];
        let n = name.len();
        d[3] = n as u8;
        d[4..4 + n].copy_from_slice(name.as_bytes());
        for (off, v) in [(0x5E, 6), (0x5F, 10), (0x5C, 11), (0xBB, 1), (0xB0, 1), (SWORD + 120, 1), (SWORD + 129, 3), (SWORD + 127, 1)] {
            d[n + off] = v;
        }
        d
    }

    #[test]
    fn values_go_where_they_belong() {
        for name in ["", "PASS", "Ｐ"] {
            let d = sample(name);
            let n = name.len();
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view["Status"]["Hearts"], 5);
            assert_eq!(doc.view["Status"]["Name"], name.replace('Ｐ', "P"));
            for (p, v) in [("/Status/Gold", 777), ("/Status/Hearts", 18), ("/Items/Arrows/Count", 15), ("/Items/Elixir/Count", 4)] {
                doc.set(p, v.into()).unwrap();
            }
            doc.set("/Status/Shield", "Fire Shield".into()).unwrap();
            doc.set("/Swords/Giga Sword/Owned", true.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!((out[n + 0x58], out[n + 0x59], out[n + 0x5E], out[n + 0x5B], out[n + 0xB5]), (3, 9, 32, 15, 4));
            assert_eq!(out[n + 0xBB..n + 0xC1], [1, 1, 1, 1, 0, 0]);
            let back = parse(&out).unwrap();
            assert!(doc.agrees_with(&back));
            assert_eq!((back.view["Swords"]["Giga Sword"]["Potential"].as_i64(), back.view["Swords"]["Giga Sword"]["Strength"].as_i64()), (Some(10_000), Some(9)));
        }
    }

    #[test]
    fn there_are_four_bottles() {
        let mut doc = parse(&sample("A")).unwrap();
        doc.set("/Items/Elixir/Count", 3.into()).unwrap();
        doc.set("/Items/Red Potion/Count", 2.into()).unwrap();
        assert!(doc.to_bytes().is_err());
        doc.set("/Items/Elixir/Count", 2.into()).unwrap();
        assert!(doc.to_bytes().is_ok());
    }

    #[test]
    fn what_belongs_together_is_checked_together() {
        let d = sample("A");
        for (pairs, fits) in [
            (vec![("/Status/Hearts", 10), ("/Status/Life (half hearts)", 20)], true),
            (vec![("/Status/Hearts", 3)], false),
            (vec![("/Items/Arrows/Count", 16)], false),
            (vec![("/Status/Magic", 1)], false),
            (vec![("/Status/Magic", 1), ("/Status/Highest magic", 1)], true),
        ] {
            let mut doc = parse(&d).unwrap();
            for (p, v) in &pairs {
                doc.set(p, (*v).into()).unwrap();
            }
            assert_eq!(doc.to_bytes().is_ok(), fits, "{pairs:?}");
        }
        let mut doc = parse(&d).unwrap();
        assert!(doc.set("/Status/Hearts", 2.into()).is_err());
        doc.set("/Items/Arrows/Count", 60.into()).unwrap();
        doc.set("/Status/Quiver", "60".into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[1 + 0xB0], 3);
    }

    #[test]
    fn other_files_are_left_alone() {
        let d = sample("PASS");
        assert!(parse(&d[1..]).is_none());
        assert!(parse(&vec![0xFF; REST]).is_none());
        assert!(parse(&[]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample("A"), 30);
        crate::edit_fuzz::edits_hold("sample", &sample("PASS"), 30);
    }
}
