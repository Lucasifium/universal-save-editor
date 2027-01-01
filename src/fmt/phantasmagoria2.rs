//! Phantasmagoria: A Puzzle of Flesh, saved by ScummVM (`phantasmagoria2.001`): the whole memory
//! of the game's scripts. What the player carries is a list of objects there. The bar at the
//! bottom of the screen has lists of its own, which the game fills again from this one. The
//! layout is ScummVM's (`engines/sci`, GPL-3.0, see THIRD_PARTY_NOTICES.md).

use super::bytes::{i32_at, put16, u16_at, u32_at};
use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::sync::Arc;

pub const KIND: &str = "Phantasmagoria 2 save";
const LISTS: u32 = 6;
const NODES: u32 = 7;
const LIST: usize = 8;
const NODE: usize = 16;
/// Everything that can be carried, in the order of the game's own list. The nameless two are only
/// described by the game's file names.
const ITEMS: [&str; 38] = [
    "Button",
    "Wallet",
    "Key card",
    "Candy",
    "Photo of parents",
    "Christmas photo",
    "",
    "",
    "Harburg card",
    "Orderly's key",
    "Screwdriver",
    "Dad's letter",
    "Locker",
    "Paul's key",
    "Hammer",
    "Folder",
    "Hairpin",
    "Paul's book",
    "Printout",
    "Bracelet",
    "Bundle of mail",
    "Rat",
    "Lace",
    "Anagram",
    "Therese's note",
    "Paul's speech",
    "Trevor's key card",
    "Paper clip",
    "Extinguisher",
    "Alien food",
    "Alien",
    "Slime",
    "Alien 2",
    "Slime 2",
    "Alien key",
    "Electric alien",
    "Alien 3",
    "Glop",
];

/// A place in the scripts' memory: which piece, and where in it.
type Spot = (u16, u16);

fn spot(d: &[u8], at: usize) -> Option<Spot> {
    Some((u16_at(d, at)?, u16_at(d, at + 2)?))
}

fn put_spot(d: &mut [u8], at: usize, (piece, place): Spot) {
    put16(d, at, piece);
    put16(d, at + 2, place);
}

/// A table of records, some of them free: where it begins and where each record's bytes are.
struct Table {
    at: usize,
    /// For each record, where its link is and whether its bytes follow.
    records: Vec<(usize, bool)>,
}

impl Table {
    fn read(d: &[u8], at: usize, size: usize) -> Option<Table> {
        let (free, used, count) = (i32_at(d, at + 4)?, i32_at(d, at + 8)?, u32_at(d, at + 12)?);
        if !(8..20_000).contains(&count) || used < 1 || used as u32 > count || free < -1 || free >= count as i32 {
            return None;
        }
        let mut records = vec![];
        let (mut p, mut held) = (at + 16, 0);
        for _ in 0..count {
            let (link, has) = (i32_at(d, p)?, *d.get(p + 4)?);
            if has > 1 || link < -1 || link >= count as i32 {
                return None;
            }
            records.push((p, has == 1));
            held += i32::from(has);
            p += 5 + usize::from(has) * size;
        }
        (held == used && p <= d.len()).then_some(Table { at, records })
    }

    fn find(d: &[u8], kind: u32, size: usize) -> Option<Table> {
        memchr::memmem::find_iter(d, &kind.to_le_bytes()).find_map(|at| Table::read(d, at, size))
    }

    fn data(&self, i: u16) -> Option<usize> {
        self.records.get(usize::from(i)).filter(|r| r.1).map(|r| r.0 + 5)
    }
}

struct Lists {
    lists: Table,
    nodes: Table,
    /// The list of everything there is, and the one of what is carried.
    all: u16,
    carried: u16,
}

impl Lists {
    fn read(d: &[u8]) -> Option<Lists> {
        let (lists, nodes) = (Table::find(d, LISTS, LIST)?, Table::find(d, NODES, NODE)?);
        let mut found = Lists { lists, nodes, all: 0, carried: 0 };
        let full = |i: &u16| found.members(d, *i).is_some_and(|m| m.len() == ITEMS.len() && m.windows(2).all(|w| w[0].0 == w[1].0 && w[0].1 < w[1].1));
        let all = (1..found.lists.records.len() as u16).find(full)?;
        let known = found.members(d, all)?;
        let carried = found.members(d, all - 1)?;
        if !carried.iter().all(|m| known.contains(m)) {
            return None;
        }
        (found.all, found.carried) = (all, all - 1);
        Some(found)
    }

    /// The nodes of a list in order.
    fn walk(&self, d: &[u8], list: u16) -> Option<Vec<u16>> {
        let mut next = spot(d, self.lists.data(list)?)?;
        let mut out = vec![];
        while next.0 != 0 {
            if out.len() > ITEMS.len() {
                return None;
            }
            out.push(next.1);
            next = spot(d, self.nodes.data(next.1)? + 4)?;
        }
        Some(out)
    }

    /// The objects in a list.
    fn members(&self, d: &[u8], list: u16) -> Option<Vec<Spot>> {
        self.walk(d, list)?.into_iter().map(|n| spot(d, self.nodes.data(n)? + 12)).collect()
    }
}

pub fn looks(d: &[u8]) -> bool {
    let has = |name: &[u8]| memchr::memmem::find(d, name).is_some();
    has(b"P2InvItem\0") && has(b"invItems\0") && Lists::read(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let lists = Lists::read(d).ok_or(problem!(Missing, "no list of items"))?;
    let (all, carried) = (lists.members(d, lists.all), lists.members(d, lists.carried));
    let (all, carried) = all.zip(carried).ok_or(problem!(Missing, "no list of items"))?;
    let mut b = Builder::new(d);
    for (i, item) in all.iter().enumerate() {
        if !ITEMS[i].is_empty() {
            b.choose_at(&["Items", ITEMS[i], "Carried"], carried.contains(item), i.to_string());
        }
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(carry)))
}

fn carry(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, now) in changes {
        let i: usize = tag.parse().map_err(|_| problem!(NotInGame))?;
        change(d, i, now == "true").ok_or("the list of items does not fit together")?;
    }
    Ok(())
}

/// Puts one item at the end of what is carried, or takes it out.
fn change(d: &mut Vec<u8>, i: usize, give: bool) -> Option<()> {
    let found = Lists::read(d)?;
    let item = *found.members(d, found.all)?.get(i)?;
    let before = found.members(d, found.carried)?;
    if before.contains(&item) == give {
        return Some(());
    }
    let piece = spot(d, found.lists.data(found.all)?)?.0;
    let count = before.len() as u16;
    set_size(d, found.carried, count, if give { count + 1 } else { count - 1 })?;
    if give {
        append(d, &found, piece, item)
    } else {
        remove(d, &found, item)
    }
}

/// The set that owns the list is an object of five values, the last two its size and the list.
fn set_size(d: &mut [u8], list: u16, from: u16, to: u16) -> Option<()> {
    let owner = |at: &usize| {
        let (at, d) = (*at, &*d);
        u16_at(d, at) == Some(list) && u16_at(d, at - 2).is_some_and(|piece| piece != 0) && u16_at(d, at - 4) == Some(from) && u16_at(d, at - 6) == Some(0) && u32_at(d, at - 22) == Some(5)
    };
    let mut owners = (22..d.len().saturating_sub(1)).filter(owner);
    let at = owners.next().filter(|_| owners.next().is_none())?;
    put16(d, at - 4, to);
    Some(())
}

fn append(d: &mut Vec<u8>, found: &Lists, piece: u16, item: Spot) -> Option<()> {
    let free = usize::try_from(i32_at(d, found.nodes.at + 4)?).ok()?;
    let (link, _) = *found.nodes.records.get(free).filter(|r| !r.1)?;
    let head = found.lists.data(found.carried)?;
    let last = spot(d, head + 4)?;
    let new = (piece, free as u16);
    if last.0 == 0 {
        put_spot(d, head, new);
    } else {
        put_spot(d, found.nodes.data(last.1)? + 4, new);
    }
    put_spot(d, head + 4, new);
    let next_free = d[link..link + 4].to_vec();
    d[found.nodes.at + 4..found.nodes.at + 8].copy_from_slice(&next_free);
    add_used(d, found, 1);
    d[link..link + 4].copy_from_slice(&(free as u32).to_le_bytes());
    d[link + 4] = 1;
    let mut node = vec![0; NODE];
    put_spot(&mut node, 0, last);
    put_spot(&mut node, 8, item);
    put_spot(&mut node, 12, item);
    // The list of nodes comes after the list of lists, and both keep their place until here.
    d.splice(link + 5..link + 5, node);
    Some(())
}

fn remove(d: &mut Vec<u8>, found: &Lists, item: Spot) -> Option<()> {
    let node = found.walk(d, found.carried)?.into_iter().find(|&n| found.nodes.data(n).and_then(|at| spot(d, at + 12)) == Some(item))?;
    let at = found.nodes.data(node)?;
    let (before, after) = (spot(d, at)?, spot(d, at + 4)?);
    let head = found.lists.data(found.carried)?;
    let toward_after = if before.0 == 0 { head } else { found.nodes.data(before.1)? + 4 };
    let toward_before = if after.0 == 0 { head + 4 } else { found.nodes.data(after.1)? };
    put_spot(d, toward_after, after);
    put_spot(d, toward_before, before);
    let free = d[found.nodes.at + 4..found.nodes.at + 8].to_vec();
    d[at - 5..at - 1].copy_from_slice(&free);
    d[at - 1] = 0;
    d[found.nodes.at + 4..found.nodes.at + 8].copy_from_slice(&u32::from(node).to_le_bytes());
    add_used(d, found, -1);
    d.drain(at..at + NODE);
    Some(())
}

fn add_used(d: &mut [u8], found: &Lists, n: i32) {
    let at = found.nodes.at + 8;
    let used = i32_at(d, at).unwrap_or(0) + n;
    d[at..at + 4].copy_from_slice(&used.to_le_bytes());
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const LIST_PIECE: u16 = 24;
    const NODE_PIECE: u16 = 28;

    /// A save with everything in one list, three things carried, and the same three in the bar.
    pub fn sample() -> Vec<u8> {
        let words = |w: &[u16]| w.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let longs = |w: &[i32]| w.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let item = |i: usize| 1560 + 656 * i as u16;
        let sets: [Vec<usize>; 3] = [vec![1, 4, 10], (0..ITEMS.len()).collect(), vec![1, 4, 10]];
        let mut d = b"Chapter 1\0P2InvItem\0invItems\0\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF".to_vec();
        // The two objects that own these lists.
        for list in [3, 5] {
            d.extend(longs(&[0, 4, 5]));
            d.extend(words(&[9, 3696, 0, 0, 0, 0, 0, 3, LIST_PIECE, list]));
        }
        let mut nodes = vec![];
        let mut heads = vec![];
        for set in &sets {
            let first = nodes.len();
            heads.push((first as u16, (first + set.len() - 1) as u16));
            for (k, &i) in set.iter().enumerate() {
                let near = |there: bool, n: usize| if there { [NODE_PIECE, n as u16] } else { [0, 0] };
                let (before, after) = (near(k > 0, (first + k).wrapping_sub(1)), near(k + 1 < set.len(), first + k + 1));
                nodes.push(words(&[before[0], before[1], after[0], after[1], 32, item(i), 32, item(i)]));
            }
        }
        d.extend(longs(&[LISTS as i32, -1, 9, 9]));
        for i in 0..9 {
            let (first, last) = match i {
                3 => heads[0],
                4 => heads[1],
                5 => heads[2],
                _ => (0, 0),
            };
            let piece = if (3..6).contains(&i) { NODE_PIECE } else { 0 };
            d.extend(longs(&[i]));
            d.push(1);
            d.extend(words(&[piece, first, piece, last]));
        }
        let (used, count) = (nodes.len() as i32, nodes.len() as i32 + 12);
        d.extend(longs(&[NODES as i32, used, used, count]));
        for (i, node) in nodes.iter().enumerate() {
            d.extend(longs(&[i as i32]));
            d.push(1);
            d.extend(node);
        }
        for i in used..count {
            d.extend(longs(&[if i + 1 < count { i + 1 } else { -1 }]));
            d.push(0);
        }
        d.extend([0xEE; 40]);
        d
    }

    fn carried(d: &[u8]) -> [Vec<Spot>; 2] {
        let l = Lists::read(d).unwrap();
        [3, 5].map(|i| l.members(d, i).unwrap())
    }

    #[test]
    fn items_come_and_go() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Items"]["Wallet"]["Carried"], true);
        assert_eq!(doc.view["Items"]["Hammer"]["Carried"], false);
        doc.set("/Items/Hammer/Carried", true.into()).unwrap();
        doc.set("/Items/Photo of parents/Carried", false.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let [bag, bar] = carried(&out);
        assert_eq!(bag, [1, 10, 14].map(|i| (32, 1560 + 656 * i)));
        assert_eq!(bar, carried(&d)[1]);
        assert_eq!(out.len(), d.len());
        let doc = parse(&out).unwrap();
        assert_eq!(doc.view["Items"]["Hammer"]["Carried"], true);
    }

    #[test]
    fn everything_can_be_given_and_taken() {
        let mut d = sample();
        for i in [1, 4, 10] {
            change(&mut d, i, false).unwrap();
        }
        assert_eq!(carried(&d)[0], []);
        assert!(d.windows(8).any(|w| w == [0, 0, 0, 0, LIST_PIECE as u8, 0, 3, 0]));
        change(&mut d, 7, true).unwrap();
        assert_eq!(carried(&d)[0], [(32, 1560 + 656 * 7)]);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("phantasmagoria2.001", &sample(), 30);
    }
}
