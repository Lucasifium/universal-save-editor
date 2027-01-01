//! The bag of Falcom's PC games: records of an item number, its count and zeros, ended by the item number 9999 (or 0,
//! in the first Trails in the Sky games).
//! The Trails of Cold Steel games use longer records with a shorter count than Trails into Reverie and Tokyo Xanadu.

use super::fields::Builder;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) enum Records {
    /// 16 bytes: the item (2, then 2 left from memory), the count (4).
    Short,
    /// 32 or 36 bytes: the item (2), the count (2).
    Long(usize),
    /// 4 bytes: the item (2), the count (2). Everything after the last item is 0.
    Pairs,
}

impl Records {
    fn size(self) -> usize {
        match self {
            Records::Short => 16,
            Records::Long(n) => n,
            Records::Pairs => 4,
        }
    }

    /// The item number after the last item.
    fn end(self) -> u16 {
        if matches!(self, Records::Pairs) {
            0
        } else {
            9999
        }
    }

    fn count(self, r: &[u8]) -> u32 {
        match self {
            Records::Short => u32::from_le_bytes([r[4], r[5], r[6], r[7]]),
            _ => number(&r[2..]).into(),
        }
    }

    fn set(self, r: &mut [u8], n: u32) {
        match self {
            Records::Short => r[4..8].copy_from_slice(&n.to_le_bytes()),
            _ => r[2..4].copy_from_slice(&(n as u16).to_le_bytes()),
        }
    }

    /// The records of a bag, or None when it isn't one.
    pub fn held(self, area: &[u8]) -> Option<Vec<&[u8]>> {
        let zeros = if matches!(self, Records::Short) { 8 } else { 4 };
        let held: Vec<_> = area.chunks_exact(self.size()).take_while(|r| number(r) != self.end()).collect();
        if matches!(self, Records::Pairs) && area[held.len() * 4..].iter().any(|b| *b != 0) {
            return None;
        }
        (held.len() < area.len() / self.size() && held.iter().all(|r| r[zeros..].iter().all(|b| *b == 0))).then_some(held)
    }

    /// Every item with its count. Kinds with a small letter are shown only when they are in the bag.
    pub fn offer(self, b: &mut Builder, area: &[u8], items: &[(u16, u8, &str)], most: impl Fn(u16, u8) -> i64) {
        let held = self.held(area).unwrap_or_default();
        for &(id, kind, name) in items {
            let mut here = held.iter().filter(|r| number(r) == id);
            let n = here.next().map_or(0, |r| i64::from(self.count(r)));
            if here.next().is_some() || (n == 0 && kind.is_ascii_lowercase()) {
                continue;
            }
            let kind = kind.to_ascii_uppercase();
            b.count(&["Items", super::trails::group(kind), name], n, 0, most(id, kind).max(n), id.to_string());
        }
    }

    /// Writes the changed counts: an item set to 0 leaves the bag and a new one goes to its end.
    pub fn refill<'a>(self, area: &mut [u8], chosen: impl IntoIterator<Item = &'a (Arc<str>, String)>) -> Result<(), String> {
        let mut held: Vec<Vec<u8>> = self.held(area).ok_or(problem!(OutOfRange))?.into_iter().map(<[u8]>::to_vec).collect();
        let was = held.len();
        for (id, n) in chosen {
            let (Ok(id), Ok(n)) = (id.parse::<u16>(), n.parse::<u32>()) else { return Err(problem!(OutOfRange).into()) };
            match held.iter().position(|r| number(r) == id) {
                Some(i) if n == 0 => {
                    held.remove(i);
                }
                Some(i) => self.set(&mut held[i], n),
                None if n == 0 => {}
                None => {
                    let mut r = vec![0; self.size()];
                    r[..2].copy_from_slice(&id.to_le_bytes());
                    self.set(&mut r, n);
                    held.push(r);
                }
            }
        }
        if held.len() >= area.len() / self.size() {
            return Err(problem!(NoRoom, "There is no room left in the bag").into());
        }
        let mut empty = vec![0; self.size()];
        empty[..2].copy_from_slice(&self.end().to_le_bytes());
        // An empty record after the last item ends the list.
        held.resize((held.len() + 1).max(was), empty);
        for (to, r) in area.chunks_exact_mut(self.size()).zip(held) {
            to.copy_from_slice(&r);
        }
        Ok(())
    }
}

pub(super) fn number(record: &[u8]) -> u16 {
    u16::from_le_bytes([record[0], record[1]])
}
