//! Mindustry saves (`*.msav`), unpacked. `MSAV`, a version, then regions with their sizes: the
//! facts about the save, the names behind every number, the map with its buildings, and the units.
//! What your team's cores hold is kept in each of its core buildings.

use super::fields::{Builder, Checksum, Kind, unique, OPEN};
use crate::tree::TreeDoc;
use std::collections::BTreeMap;

pub const KIND: &str = "Mindustry save";
/// The team the player is on when the save does not say.
const SHARDED: u8 = 1;
const ITEMS: u8 = 0;
const BLOCKS: u8 = 1;

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && d.starts_with(b"MSAV\0\0\0") && d[7] < 64
}

/// Reads numbers and texts with the high byte first, one after another.
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<usize> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]).into())
    }
    fn u32(&mut self) -> Option<usize> {
        self.take(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    fn text(&mut self) -> Option<&'a str> {
        let n = self.u16()?;
        std::str::from_utf8(self.take(n)?).ok()
    }
}

struct Core {
    team: u8,
    /// Each item's number and where its amount is.
    items: Vec<(usize, usize)>,
}

/// The items of the building in `d[at..end]`, when it holds any.
fn core(d: &[u8], at: usize, end: usize) -> Option<Core> {
    let mut r = Reader { d: d.get(..end)?, at };
    // The revision of the block, its health, how it is turned, its team.
    r.take(5)?;
    let turned = r.u8()?;
    let team = r.u8()?;
    if turned & 0x80 == 0 {
        return None;
    }
    let version = r.u8()?;
    if version < 2 {
        return None;
    }
    r.u8()?;
    if r.u8()? & 1 == 0 {
        return None;
    }
    let mut items = vec![];
    for _ in 0..r.u16()? {
        let id = r.u16()?;
        items.push((id, r.at));
        r.u32()?;
    }
    Some(Core { team, items })
}

/// Every core building of the map. The size in front of a building is wider in newer saves.
fn cores(d: &[u8], at: usize, end: usize, blocks: &[&str], wide: bool) -> Option<Vec<Core>> {
    let mut r = Reader { d: d.get(..end)?, at };
    let tiles = r.u16()? * r.u16()?;
    let mut i = 0;
    while i < tiles {
        r.take(4)?;
        i += 1 + usize::from(r.u8()?);
    }
    let (mut i, mut out) = (0, vec![]);
    while i < tiles {
        let block = r.u16()?;
        let about = r.u8()?;
        let more = about & 4 != 0;
        if more {
            r.take(7)?;
        }
        if about & 1 != 0 {
            if r.u8()? != 0 {
                let size = if wide { r.u32()? } else { r.u16()? };
                let from = r.at;
                r.take(size)?;
                if blocks.get(block)?.split('-').any(|w| w == "core") {
                    out.extend(core(d, from, from + size));
                }
            }
        } else if about & 2 != 0 {
            if !more {
                r.u8()?;
            }
        } else if !more {
            i += usize::from(r.u8()?);
        }
        i += 1;
    }
    (r.at == end).then_some(out)
}

/// `phase-fabric` as `Phase Fabric`.
fn title(id: &str) -> String {
    let words = id.split(['-', '_']).filter(|w| !w.is_empty()).map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    });
    words.collect::<Vec<_>>().join(" ")
}

fn read(d: &[u8]) -> Option<(BTreeMap<&str, &str>, Vec<&str>, Vec<Core>)> {
    let mut r = Reader { d, at: 8 };
    let mut region = || {
        let n = r.u32()?;
        let from = r.at;
        r.take(n)?;
        Some((from, from + n))
    };
    let (facts, names, map) = (region()?, region()?, region()?);

    let mut r = Reader { d: &d[..facts.1], at: facts.0 };
    let mut about = BTreeMap::new();
    for _ in 0..r.u16()? {
        about.insert(r.text()?, r.text()?);
    }
    let mut r = Reader { d: &d[..names.1], at: names.0 };
    let (mut items, mut blocks) = (vec![], vec![]);
    for _ in 0..r.u8()? {
        let kind = r.u8()?;
        let count = r.u16()?;
        let list = (0..count).map(|_| r.text()).collect::<Option<Vec<_>>>()?;
        match kind {
            ITEMS => items = list,
            BLOCKS => blocks = list,
            _ => {}
        }
    }
    let found = [false, true].into_iter().find_map(|wide| cores(d, map.0, map.1, &blocks, wide))?;
    Some((about, items, found))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Mindustry save").into());
    }
    let (about, names, mut cores) = read(d).ok_or(problem!(Version, "This Mindustry save is from a version whose map this editor cannot read"))?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    for (key, label) in [("mapname", "Map"), ("wave", "Wave"), ("build", "Game build")] {
        if let Some(v) = about.get(key) {
            b.info(&["Save", label], *v);
        }
    }
    let team = about.get("playerteam").and_then(|t| t.parse().ok()).unwrap_or(SHARDED);
    cores.retain(|c| c.team == team && !c.items.is_empty());
    let amounts = |c: &Core| c.items.iter().map(|&(id, at)| (id, d[at..at + 4].to_vec())).collect::<Vec<_>>();
    // Cores of one team share what they hold, and each keeps a copy.
    let mut groups: Vec<Vec<&Core>> = vec![];
    for c in &cores {
        match groups.iter_mut().find(|g| amounts(g[0]) == amounts(c)) {
            Some(g) => g.push(c),
            None => groups.push(vec![c]),
        }
    }
    if groups.is_empty() {
        return Err(problem!(Nothing, "Your team's core holds no items in this Mindustry save, so there is nothing to change").into());
    }
    let mut seen = vec![];
    for group in groups {
        let group_name = unique(&mut seen, "Core");
        let mut used = vec![];
        for (i, &(id, at)) in group[0].items.iter().enumerate() {
            let name = names.get(id).map_or_else(|| format!("Item {id}"), |n| title(n));
            let path = [&*group_name, &*unique(&mut used, &name)];
            b.ranged(&path, at, Kind::I32, 0, OPEN);
            for other in &group[1..] {
                b.mirror(&path, other.items[i].1);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn text(t: &str) -> Vec<u8> {
        [&(t.len() as u16).to_be_bytes()[..], t.as_bytes()].concat()
    }

    fn region(body: Vec<u8>) -> Vec<u8> {
        [&(body.len() as u32).to_be_bytes()[..], &body].concat()
    }

    pub fn sample(wide: bool) -> Vec<u8> {
        let facts = [vec![0, 2], text("wave"), text("12"), text("playerteam"), text("1")].concat();
        let names = [vec![2, 0, 0, 2], text("copper"), text("phase-fabric"), vec![1, 0, 3], text("air"), text("core-shard"), text("router")].concat();
        let building = |block: u8, team: u8, copper: i32| {
            let body = [&[0, 0x44, 0x89, 0x80, 0, 0x80, team, 3, 1, 1, 0, 2, 0, 0][..], &copper.to_be_bytes(), &[0, 1, 0, 0, 0, 9], &[7; 8]].concat();
            let size = if wide { (body.len() as u32).to_be_bytes().to_vec() } else { (body.len() as u16).to_be_bytes().to_vec() };
            [vec![0, block, 1, 1], size, body].concat()
        };
        let map = [
            vec![0, 3, 0, 4],
            vec![0, 5, 0, 0, 11],
            building(1, 1, 400),
            vec![0, 1, 1, 0],
            building(1, 1, 400),
            building(1, 2, 77),
            building(2, 1, 5),
            vec![0, 0, 2, 9],
            vec![0, 0, 4, 1, 2, 3, 4, 5, 6, 7],
            vec![0, 0, 0, 4],
        ]
        .concat();
        [b"MSAV\0\0\0\x07".to_vec(), region(facts), region(names), region(map), region(vec![0; 30])].concat()
    }

    #[test]
    fn reads_and_writes_every_core_of_the_team() {
        for wide in [false, true] {
            let d = sample(wide);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.view["Core"], serde_json::json!({"Copper": 400, "Phase Fabric": 9}));
            assert_eq!(doc.view["Save"]["Wave"], "12");
            doc.set("/Core/Copper", 13_000.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.windows(4).filter(|w| *w == 13_000i32.to_be_bytes()).count(), 2);
            assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
            assert_eq!(parse(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample(false);
        for end in 0..d.len() - 34 {
            assert!(parse(&d[..end]).is_err());
        }
        for at in 0..d.len() {
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for wide in [false, true] {
            crate::edit_fuzz::edits_hold("sample", &sample(wide), 30);
        }
    }
}
