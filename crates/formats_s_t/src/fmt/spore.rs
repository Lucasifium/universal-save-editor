//! Spore saves: a planet's `.spo` file (the ship's tools and cargo in the Space Stage) and the
//! galaxy's `stars.db` (the money of every empire).
//!
//! Both are DBPF 3 packages. The entries for the stage hold records one after another: a length,
//! a hash, the address other records name them by, then marked lists of values with a number each.
//! Everything inside an entry is big-endian. Changed entries are written unpacked, as the game
//! does with some of its own.

use super::dbpf::qfs;
use super::fields::{unique, Builder, Checksum, Kind};
use super::pharaoh::u32_at;
use crate::tree::TreeDoc;
use std::collections::HashMap;
use std::ops::Range;

pub const KIND: &str = "Spore save";
const HEAD: usize = 0x60;
const MARK: [u8; 4] = [0x01, 0xA8, 0x0D, 0x26];
/// The largest entry this screen unpacks: a galaxy's empires take about 1 MB.
const MOST: usize = 64 << 20;

const EMPIRES: u32 = 0x018E_B9D2;
const HOLD: u32 = 0x0226_5FDC;
const TOOL: u32 = 0x0322_29FF;
const CARGO: u32 = 0x0223_BE7B;

const EMPIRE_NAME: u32 = 0x0347_7139;
const EMPIRE_MONEY: u32 = 0x021E_6DB7;
const HOLD_ITEMS: u32 = 0x021F_FBE8;
const HOLD_STACK: u32 = 0x0649_014B;
const ITEM_KEY: u32 = 0x0223_EB9D;
const ITEM_COUNT: u32 = 0x0223_EB9E;
const TOOL_USES: u32 = 0x0385_030D;

const MONEY_CAP: i64 = 99_999_999;

/// Tools bought by the use, and the most the ship carries.
const TOOLS: [(u32, &str, i64); 33] = [
    (0xE463_F2FC, "Energy Pack", 99),
    (0xBDE7_AB7E, "Energy Mega Pack", 99),
    (0xF5B4_B113, "Repair Pack", 99),
    (0xB1C8_1165, "Repair Mega Pack", 99),
    (0x4E71_BFA6, "AOE Repair", 99),
    (0xF06A_8152, "Anti-Matter Missile", 99),
    (0x144D_F50A, "Anti-Matter Bomb", 99),
    (0x0547_5298, "Planet Buster", 99),
    (0x733B_280C, "Colony Incredi-Pak", 99),
    (0xF55D_419A, "Bio Protector", 99),
    (0xB7D2_2F27, "Bio Stabilizer", 99),
    (0x44B4_20E4, "Loyalty Booster", 99),
    (0x4A1E_2E7B, "Happiness Booster", 99),
    (0xB415_0FEB, "Spice Storage", 99),
    (0xE4EC_3F34, "Uber Turret", 99),
    (0x3AAB_4C0E, "Embassy", 99),
    (0x9314_26A0, "Atmosphere Generator", 99),
    (0x04A8_669D, "Drought Generator", 99),
    (0x1387_22CD, "Ice Storm", 99),
    (0xA867_78EC, "Meteor Shower", 99),
    (0xA1C9_D86E, "Ice Comet", 99),
    (0x4FC5_AB9D, "Volcano", 99),
    (0xBBE8_451A, "Asteroid Call Button", 99),
    (0x07AD_E670, "Atmosphere Freezer", 99),
    (0x72E0_76A7, "Staff of Life", 42),
    (0xF4ED_3F95, "Fireworks", 99),
    (0x14A7_D231, "Monolith", 99),
    (0xCACA_744A, "Global Mind Erase", 99),
    (0x45C3_D5E9, "Species Eradicator", 99),
    (0x1E18_0798, "Supersizer", 99),
    (0x6A91_3B86, "Creature Tweaker", 99),
    (0x9572_60CE, "Create Creature", 99),
    (0x405D_C1DF, "Wildlife Sanctuary", 99),
];

const SPICES: [(u32, &str); 6] = [
    (0x1CA0_1562, "Red spice"),
    (0x1CA0_1561, "Blue spice"),
    (0x1CA0_1560, "Yellow spice"),
    (0x1CA0_1567, "Green spice"),
    (0x1CA0_1566, "Pink spice"),
    (0x1CA0_1565, "Purple spice"),
];

struct Entry {
    kind: u32,
    /// Where the index keeps the offset, the two sizes and how it is packed.
    row: usize,
    body: Range<usize>,
    unpacked: usize,
    packed: bool,
}

fn index(d: &[u8]) -> Option<Vec<Entry>> {
    if d.len() < HEAD || d[..4] != *b"DBPF" || u32_at(d, 4)? != 3 {
        return None;
    }
    let (n, at) = (u32_at(d, 0x24)? as usize, u32_at(d, 0x40)? as usize);
    let (flags, mut p) = (u32_at(d, at)?, at + 4);
    if flags > 7 || n > d.len() / 20 {
        return None;
    }
    // Parts of the key that every entry shares are written once, ahead of the entries.
    let mut same = [None; 3];
    for (i, s) in same.iter_mut().enumerate() {
        if flags >> i & 1 == 1 {
            *s = Some(u32_at(d, p)?);
            p += 4;
        }
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let mut key = [0; 3];
        for (k, s) in key.iter_mut().zip(same) {
            *k = match s {
                Some(v) => v,
                None => {
                    p += 4;
                    u32_at(d, p - 4)?
                }
            };
        }
        let row = p + 4;
        let (start, size) = (u32_at(d, row)? as usize, (u32_at(d, row + 4)? & 0x7FFF_FFFF) as usize);
        let end = start.checked_add(size)?;
        let packed = u32_at(d, row + 12)? & 0xFFFF != 0;
        if end > d.len() {
            return None;
        }
        out.push(Entry { kind: key[0], row, body: start..end, unpacked: u32_at(d, row + 8)? as usize, packed });
        p = row + 16;
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    index(d).is_some_and(|i| i.iter().any(|e| e.kind == HOLD || e.kind == EMPIRES))
}

/// The entries the screen reads, unpacked and put one after another.
fn unpack(d: &[u8]) -> Option<(Vec<(Entry, Range<usize>)>, Vec<u8>)> {
    let (mut parts, mut out) = (vec![], vec![]);
    for e in index(d)? {
        if ![EMPIRES, HOLD, TOOL, CARGO].contains(&e.kind) || parts.iter().any(|(p, _): &(Entry, _)| p.kind == e.kind) {
            continue;
        }
        if e.unpacked > MOST {
            return None;
        }
        let body = &d[e.body.clone()];
        let was = out.len();
        if e.packed {
            out.extend(qfs(body)?);
        } else {
            out.extend(body);
        }
        if out.len() - was != e.unpacked {
            return None;
        }
        let part = was..out.len();
        parts.push((e, part));
    }
    Some((parts, out))
}

/// The file with every changed entry written unpacked: over the old one if that was too, or else
/// at the end.
fn put_back(d: &[u8], new: &[u8]) -> Vec<u8> {
    let Some((parts, old)) = unpack(d) else { return vec![] };
    let mut out = d.to_vec();
    if new.len() != old.len() {
        return vec![];
    }
    for (e, part) in parts {
        if new[part.clone()] == old[part.clone()] {
            continue;
        }
        let new = &new[part];
        if !e.packed {
            out[e.body].copy_from_slice(new);
            continue;
        }
        let (Ok(at), Ok(size)) = (u32::try_from(out.len()), u32::try_from(new.len())) else { return vec![] };
        let kept = u32_at(d, e.row + 4).unwrap_or(0) & 0x8000_0000;
        for (i, v) in [at, size | kept, size].into_iter().enumerate() {
            out[e.row + 4 * i..e.row + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        out[e.row + 12..e.row + 14].fill(0);
        out.extend(new);
    }
    out
}

fn be(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// The records in `part`.
fn records(d: &[u8], part: Range<usize>) -> Option<Vec<Range<usize>>> {
    let (mut at, mut out) = (part.start, vec![]);
    while at < part.end {
        let size = be(d, at)? as usize;
        let end = at.checked_add(size)?;
        if size < 12 || end > part.end {
            return None;
        }
        out.push(at..end);
        at = end;
    }
    Some(out)
}

/// The first value of each number in the record's own lists.
fn values(d: &[u8], record: &Range<usize>) -> HashMap<u32, Range<usize>> {
    let mut out = HashMap::new();
    let mut at = record.start + 12;
    while let Some(i) = d[at..record.end].windows(4).position(|w| w == MARK) {
        let list = at + i;
        let (Some(size), Some(n)) = (be(d, list + 4), be(d, list + 8)) else { break };
        let end = (list + 8).saturating_add(size as usize);
        let mut p = (list + 12).saturating_add((n as usize).saturating_mul(8));
        if end > record.end || p > end {
            break;
        }
        for k in 0..n as usize {
            let (Some(id), Some(len)) = (be(d, list + 12 + 8 * k), be(d, list + 16 + 8 * k)) else { return out };
            let to = p.saturating_add(len as usize);
            if to > end {
                return out;
            }
            out.entry(id).or_insert(p..to);
            p = to;
        }
        at = end;
    }
    out
}

/// Where a value of four bytes is.
fn number(v: &HashMap<u32, Range<usize>>, id: u32) -> Option<usize> {
    v.get(&id).filter(|r| r.len() == 4).map(|r| r.start)
}

fn text(d: &[u8], at: &Range<usize>) -> Option<String> {
    let units: Vec<u16> = d.get(at.start + 4..at.end)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(String::from_utf16_lossy(&units).trim_matches(|c: char| c.is_control() || c.is_whitespace()).to_string())
}

/// A galaxy holds some 2,200 empires. All but the ones that were played have the same money.
fn empires(b: &mut Builder, d: &[u8], part: Range<usize>) -> Option<()> {
    let mut all = vec![];
    for r in records(d, part)? {
        let v = values(d, &r);
        let (Some(at), Some(name)) = (number(&v, EMPIRE_MONEY), v.get(&EMPIRE_NAME).and_then(|r| text(d, r))) else { continue };
        all.push((be(d, at)?, at, name));
    }
    let mut often: HashMap<u32, usize> = HashMap::new();
    for (money, ..) in &all {
        *often.entry(*money).or_default() += 1;
    }
    let usual = often.into_iter().find(|(_, n)| 2 * n > all.len()).map(|(m, _)| m);
    let mut seen = vec![];
    for (money, at, name) in all {
        if Some(money) == usual || name.is_empty() {
            continue;
        }
        if seen.len() == 500 {
            return None;
        }
        let name = unique(&mut seen, &name);
        b.ranged(&["Empires", &name, "Sporebucks"], at, Kind::I32, 0, MONEY_CAP);
    }
    b.info(&["Save", "Type"], "Galaxy");
    (!seen.is_empty()).then_some(())
}

fn hold(b: &mut Builder, d: &[u8], parts: &HashMap<u32, Range<usize>>) -> Option<()> {
    let v = values(d, records(d, parts.get(&HOLD)?.clone())?.first()?);
    let stack = i64::from(be(d, number(&v, HOLD_STACK)?)?).clamp(1, 99);
    let mut found = HashMap::new();
    for kind in [TOOL, CARGO] {
        for r in parts.get(&kind).map_or(Some(vec![]), |p| records(d, p.clone()))? {
            found.insert((be(d, r.start + 8)?, kind), r);
        }
    }
    let items = v.get(&HOLD_ITEMS)?.clone();
    let mut seen = vec![];
    let (mut tools, mut spices) = (vec![], vec![]);
    for at in (items.start + 4..items.end.saturating_sub(7)).step_by(8) {
        // Taken out of the list, so an item named twice is only shown once.
        let Some(r) = found.remove(&(be(d, at)?, be(d, at + 4)?)) else { continue };
        let v = values(d, &r);
        let Some(key) = v.get(&ITEM_KEY).filter(|r| r.len() == 12).and_then(|r| be(d, r.start + 8)) else { continue };
        if let Some(i) = TOOLS.iter().position(|t| t.0 == key) {
            tools.extend(number(&v, TOOL_USES).map(|at| (i, at)));
        } else if let Some(i) = SPICES.iter().position(|s| s.0 == key) {
            spices.extend(number(&v, ITEM_COUNT).map(|at| (i, at)));
        }
    }
    // A ship holds a few dozen.
    if tools.len() + spices.len() > 500 {
        return None;
    }
    tools.sort_unstable();
    spices.sort_unstable();
    b.info(&["Save", "Type"], "Planet");
    b.info(&["Save", "Tools on board"], tools.len());
    for (i, at) in tools {
        let name = unique(&mut seen, TOOLS[i].1);
        b.ranged(&["Tools", &name, "Uses"], at, Kind::I32, 0, TOOLS[i].2);
    }
    for (i, at) in spices {
        let name = unique(&mut seen, SPICES[i].1);
        b.ranged(&["Cargo", &name, "Amount"], at, Kind::I32, 0, stack);
    }
    (!seen.is_empty()).then_some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (parts, flat) = unpack(d).ok_or(problem!(Damaged, "This Spore save is damaged"))?;
    let parts: HashMap<u32, Range<usize>> = parts.into_iter().map(|(e, r)| (e.kind, r)).collect();
    let mut b = Builder::new(&flat);
    b.big_endian = true;
    b.inside(d, put_back);
    match parts.get(&EMPIRES) {
        Some(p) => empires(&mut b, &flat, p.clone()).ok_or(problem!(Missing, "No played empires were found in this galaxy"))?,
        None => hold(&mut b, &flat, &parts).ok_or(problem!(Nothing, "The ship in this save carries nothing that can be changed"))?,
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn record(address: u32, lists: &[Vec<(u32, Vec<u8>)>]) -> Vec<u8> {
        let mut out = [&[0; 4][..], &0xABCD_1234u32.to_be_bytes(), &address.to_be_bytes()].concat();
        for l in lists {
            out.extend(MARK);
            out.extend((4 + l.iter().map(|(_, v)| 8 + v.len()).sum::<usize>() as u32).to_be_bytes());
            out.extend((l.len() as u32).to_be_bytes());
            for (id, v) in l {
                out.extend(id.to_be_bytes());
                out.extend((v.len() as u32).to_be_bytes());
            }
            out.extend(l.iter().flat_map(|(_, v)| v.clone()));
        }
        let size = out.len() as u32;
        out[..4].copy_from_slice(&size.to_be_bytes());
        out
    }

    /// RefPack with nothing but copied bytes.
    fn pack(b: &[u8]) -> Vec<u8> {
        let mut out = vec![0x10, 0xFB, (b.len() >> 16) as u8, (b.len() >> 8) as u8, b.len() as u8];
        let whole = b.len() / 4 * 4;
        for c in b[..whole].chunks(112) {
            out.push(0xE0 + (c.len() / 4 - 1) as u8);
            out.extend(c);
        }
        out.push(0xFC + (b.len() - whole) as u8);
        out.extend(&b[whole..]);
        out
    }

    fn package(entries: &[(u32, Vec<u8>, bool)]) -> Vec<u8> {
        let mut out = vec![0; HEAD];
        out[..4].copy_from_slice(b"DBPF");
        out[4] = 3;
        let mut index = [4u32.to_le_bytes(), [0; 4]].concat();
        for (kind, body, packed) in entries {
            let stored = if *packed { pack(body) } else { body.clone() };
            for v in [*kind, 0, 0x0179_D304, out.len() as u32, stored.len() as u32 | 0x8000_0000, body.len() as u32, if *packed { 0x1_FFFF } else { 0x1_0000 }] {
                index.extend(v.to_le_bytes());
            }
            out.extend(stored);
        }
        let at = out.len() as u32;
        out[0x24] = entries.len() as u8;
        out[0x2C..0x30].copy_from_slice(&(index.len() as u32).to_le_bytes());
        out[0x40..0x44].copy_from_slice(&at.to_le_bytes());
        out.extend(index);
        out
    }

    fn item(address: u32, key: u32, count: u32, uses: Option<u32>) -> Vec<u8> {
        let mut lists = vec![vec![(ITEM_KEY, [[0; 8].as_slice(), &key.to_be_bytes()].concat()), (ITEM_COUNT, count.to_be_bytes().to_vec())]];
        lists.extend(uses.map(|n| vec![(TOOL_USES, n.to_be_bytes().to_vec())]));
        record(address, &lists)
    }

    fn sample() -> Vec<u8> {
        let tools = [item(16, 0x08EF_6A62, 1, Some(0)), item(32, 0xF5B4_B113, 1, Some(34)), item(48, 0xE463_F2FC, 1, Some(2757)), item(64, 0x72E0_76A7, 1, Some(41))].concat();
        // The last one belongs to a trading post.
        let cargo = [item(80, 0x1CA0_1565, 7, None), item(96, 0x1CA0_1562, 61, None), item(112, 0x1CA0_1561, 5, None)].concat();
        let list: Vec<u8> = [6u32, 16, TOOL, 32, TOOL, 48, TOOL, 64, TOOL, 80, CARGO, 96, CARGO].iter().flat_map(|v| v.to_be_bytes()).collect();
        let hold = record(8, &[vec![(0x0240_E421, vec![0; 4])], vec![(HOLD_ITEMS, list), (HOLD_STACK, 99u32.to_be_bytes().to_vec())]]);
        package(&[(0x0179_D310, vec![5; 40], false), (HOLD, hold, true), (TOOL, tools, true), (CARGO, cargo, false)])
    }

    fn galaxy() -> Vec<u8> {
        let empire = |name: &str, money: u32| {
            let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let name = [&(name.len() as u32).to_be_bytes()[..], &units].concat();
            record(money, &[vec![(1, vec![0; 4])], vec![(EMPIRE_MONEY, money.to_be_bytes().to_vec()), (EMPIRE_NAME, name)]])
        };
        package(&[(EMPIRES, [empire("unknown", 200_000), empire("unknown", 200_000), empire("unknown", 200_000), empire("Willosaur Empire", 41_807_170), empire("Grox", 200_000), empire("Willosaur Empire", 46_672)].concat(), true)])
    }

    #[test]
    fn tools_and_spice_read_and_write_back() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        let at = |t: &TreeDoc, p: &str| t.view.pointer(p).cloned();
        assert_eq!(at(&t, "/Tools/Repair Pack/Uses"), Some(Value::from(34)));
        assert_eq!(at(&t, "/Tools/Energy Pack/Uses"), Some(Value::from(2757)), "more than the game gives stays as it is");
        assert_eq!(at(&t, "/Cargo/Purple spice/Amount"), Some(Value::from(7)));
        assert_eq!(at(&t, "/Cargo/Blue spice"), None, "only what is on board");
        t.set("/Tools/Repair Pack/Uses", Value::from(99)).unwrap();
        t.set("/Cargo/Purple spice/Amount", Value::from(99)).unwrap();
        assert!(t.set("/Tools/Staff of Life/Uses", Value::from(43)).is_err() || at(&t, "/Tools/Staff of Life/Uses") == Some(Value::from(42)));
        let out = t.to_bytes().unwrap();
        let mut t = parse(&out).unwrap();
        assert_eq!(at(&t, "/Tools/Repair Pack/Uses"), Some(Value::from(99)));
        assert_eq!(at(&t, "/Cargo/Purple spice/Amount"), Some(Value::from(99)));
        // The tools are unpacked by now, so a second save is no longer.
        t.set("/Tools/Repair Pack/Uses", Value::from(12)).unwrap();
        assert_eq!(t.to_bytes().unwrap().len(), out.len());
    }

    #[test]
    fn only_played_empires_are_listed() {
        let d = galaxy();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Empires"].as_object().unwrap().len(), 2);
        t.set("/Empires/Willosaur Empire/Sporebucks", Value::from(99_999_999)).unwrap();
        let out = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(out.view.pointer("/Empires/Willosaur Empire/Sporebucks"), Some(&Value::from(99_999_999)));
        assert_eq!(out.view.pointer("/Empires/Willosaur Empire (2)/Sporebucks"), Some(&Value::from(46_672)));
    }

    #[test]
    fn damaged_files_are_refused() {
        for d in [sample(), galaxy()] {
            for n in (0..d.len()).step_by(7) {
                let _ = looks(&d[..n]) && parse(&d[..n]).is_ok();
                let mut hurt = d.clone();
                hurt[n] ^= 0xFF;
                let _ = parse(&hurt);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 10);
        crate::edit_fuzz::edits_hold("galaxy", &galaxy(), 10);
    }
}
