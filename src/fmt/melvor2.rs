//! Melvor Idle 2 saves (`save_<id>.sav`): a Brotli stream without its end mark. Inside are a version, what the list of
//! saves shows, and the game's entities, each a name, a size and its parts, which have a name and a size as well.
//! Experience is one decimal number per skill, money is in the bank's wallet, and items are stacks in the bank's tabs.
//!
//! The layout follows the save format notes of aevv/melvor (MIT; see THIRD_PARTY_NOTICES.md). Values are written in
//! place, and the save goes out as a Brotli stream of plain blocks, which any decoder reads.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::spaced;
use crate::tree::TreeDoc;
use std::io::Read;

pub const KIND: &str = "Melvor Idle 2 save";
const MAX: u64 = 64 << 20;
/// The first version whose experience is a number alone, and the first whose bank tabs can have an icon.
const PLAIN_XP: i32 = 29;
const TAB_ICON: i32 = 32;
const TOP_LEVEL: i32 = 99;

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let b = self.d.get(self.at..end)?;
        self.at = end;
        Some(b)
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.i32()?).ok()
    }
    /// A text with its length in front, seven bits to a byte.
    fn text(&mut self) -> Option<&'a str> {
        let mut n = 0usize;
        for shift in [0, 7, 14, 21] {
            let b = self.take(1)?[0];
            n |= usize::from(b & 0x7f) << shift;
            if b < 0x80 {
                return std::str::from_utf8(self.take(n)?).ok();
            }
        }
        None
    }
}

/// Where the values are.
#[derive(Default)]
struct Found<'a> {
    version: i32,
    total_level: usize,
    gold: usize,
    slayer: usize,
    skills: Vec<(&'a str, usize)>,
    wallet: Vec<(&'a str, usize)>,
    /// The stacks of all tabs of the bank.
    items: Vec<(&'a str, usize)>,
}

fn own_name(id: &str) -> String {
    spaced(id.rsplit(':').next().unwrap_or(id))
}

fn read(d: &[u8]) -> Option<Found<'_>> {
    let mut r = Reader { d, at: 0 };
    let mut f = Found { version: r.i32()?, ..Default::default() };
    if !(PLAIN_XP..=99).contains(&f.version) {
        return None;
    }
    r.take(16)?;
    r.text()?;
    r.text()?;
    r.take(8)?;
    for _ in 0..4 {
        r.text()?;
    }
    f.total_level = r.at;
    f.gold = r.at + 4;
    f.slayer = r.at + 12;
    r.take(21)?;
    for _ in 0..r.count()? {
        let entity = r.text()?;
        let size = r.count()?;
        let end = r.at.checked_add(size).filter(|&e| e <= d.len())?;
        for _ in 0..r.count()? {
            let part = r.text()?;
            let size = r.count()?;
            let next = r.at.checked_add(size).filter(|&e| e <= end)?;
            match (entity, part) {
                (_, "Experience") if size == 8 => f.skills.push((entity, r.at)),
                ("MelvorBase:Bank", "Wallet") => {
                    let mut r = Reader { d: &d[..next], at: r.at };
                    for _ in 0..r.count()? {
                        let at = r.at;
                        r.take(8)?;
                        f.wallet.push((r.text()?, at));
                    }
                }
                ("MelvorBase:Bank", "Inventory") => bank(&mut Reader { d: &d[..next], at: r.at }, &mut f)?,
                _ => {}
            }
            r.at = next;
        }
        r.at = end;
    }
    (!f.skills.is_empty() && !f.wallet.is_empty()).then_some(f)
}

fn bank<'a>(r: &mut Reader<'a>, f: &mut Found<'a>) -> Option<()> {
    r.i32()?;
    for _ in 0..r.count()? {
        r.take(14)?;
        for _ in 0..r.count()? {
            let at = r.at;
            // The amount, whether the place is only kept free for the item, and whether it is locked.
            let kept_free = r.take(6)?[4] != 0;
            let item = r.text()?;
            if !kept_free {
                f.items.push((item, at));
            }
        }
        r.text()?;
        for _ in 0..r.count()? {
            r.take(2)?;
            r.text()?;
        }
        if f.version >= TAB_ICON && r.take(1)?[0] != 0 {
            r.text()?;
        }
    }
    Some(())
}

/// Reads up to `most` bytes; the stream stops short of its end mark, which the decoder reports as an error.
fn unbrotli(d: &[u8], most: u64) -> Vec<u8> {
    let mut out = vec![];
    let _ = brotli_decompressor::Decompressor::new(d, 1 << 16).take(most).read_to_end(&mut out);
    out
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    // Brotli has no mark of its own: the first bytes have to be a version and a number that is never all zeros.
    let start = unbrotli(d, 20);
    let version = i32::from_le_bytes(start.get(..4)?.try_into().ok()?);
    if !(PLAIN_XP..=99).contains(&version) || start.get(4..20)? == [0; 16] {
        return None;
    }
    Some(unbrotli(d, MAX)).filter(|raw| (raw.len() as u64) < MAX)
}

/// A Brotli stream of blocks that are not packed.
fn pack(_: &[u8], raw: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    for (i, block) in raw.chunks(1 << 16).enumerate() {
        // One bit for the window (only at the start), "not the last", "four digits", the size less one, "not packed".
        let head = ((block.len() as u32 - 1) << 3) | (1 << 19);
        out.extend(&(if i == 0 { head << 1 } else { head }).to_le_bytes()[..3]);
        out.extend(block);
    }
    out.push(3);
    out
}

/// The experience a level starts at.
fn start_of(level: i32) -> f64 {
    let sum: f64 = (1..level).map(|n| (f64::from(n) + 300.0 * 2f64.powf(f64::from(n) / 7.0)).floor()).sum();
    (sum / 4.0).floor()
}

/// The list of saves shows the levels added up.
fn total_level(d: &mut Vec<u8>) {
    let Some(f) = read(d) else { return };
    let starts: Vec<f64> = (2..=TOP_LEVEL).map(start_of).collect();
    let level = |at: usize| {
        let xp = f64::from_le_bytes(d[at..at + 8].try_into().unwrap_or_default());
        1 + starts.iter().filter(|&&s| xp >= s).count() as i32
    };
    let total: i32 = f.skills.iter().map(|s| level(s.1)).sum();
    let at = f.total_level;
    d[at..at + 4].copy_from_slice(&total.to_le_bytes());
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let raw = unpack(d)?;
    let f = read(&raw)?;
    let mut b = Builder::new(&raw);
    b.inside(d, pack);
    for (id, at) in &f.wallet {
        let path = ["Wallet", &own_name(id)];
        // The most of each in public saves.
        let most = match *id {
            "MelvorBase:GoldPieces" => Some(250_000_000),
            "MelvorBase:SlayerCoins" | "MelvorBase:PrayerPoints" => Some(500_000),
            _ => None,
        };
        b.limited(&path, *at, Kind::I64, 0, most);
        match *id {
            "MelvorBase:GoldPieces" => b.mirror(&path, f.gold),
            "MelvorBase:SlayerCoins" => b.mirror(&path, f.slayer),
            _ => {}
        }
    }
    for (id, at) in &f.skills {
        b.ranged(&["Skill experience", &own_name(id)], *at, Kind::F64Int, 0, 13_034_428);
    }
    let mut names = vec![];
    for (id, at) in &f.items {
        let name = super::fields::unique(&mut names, &own_name(id));
        b.shown(&["Bank", &name], *at, Kind::I32);
    }
    Some(b.finish(KIND, Checksum::Custom(total_level)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&[s.len() as u8][..], s.as_bytes()].concat()
    }

    fn sized(v: Vec<u8>) -> Vec<u8> {
        [&(v.len() as i32).to_le_bytes()[..], &v].concat()
    }

    fn entity(name: &str, parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let parts: Vec<u8> = parts.iter().flat_map(|(n, v)| [text(n), sized(v.clone())].concat()).collect();
        let n = if name.ends_with("Bank") { 2i32 } else { 1 };
        [text(name), sized([&n.to_le_bytes()[..], &parts, &[7]].concat())].concat()
    }

    fn sample() -> Vec<u8> {
        let int = |n: i32| n.to_le_bytes().to_vec();
        let mut d = [int(32), vec![5; 16], text("Player"), text("Standard"), vec![1; 8], text(""), text(""), text(""), text(""), int(11)].concat();
        d.extend(500i64.to_le_bytes());
        d.extend(20i64.to_le_bytes());
        d.extend([0, 3, 0, 0, 0]);
        let wallet = [int(2), 500i64.to_le_bytes().to_vec(), text("MelvorBase:GoldPieces"), 20i64.to_le_bytes().to_vec(), text("MelvorBase:SlayerCoins")].concat();
        let stack = |n: i32, free: u8, id: &str| [int(n), vec![free, 0], text(id)].concat();
        let tab = [vec![9; 14], int(2), stack(250, 0, "MelvorBase:NormalLog"), stack(0, 1, "MelvorBase:Shrimp"), text("Tab 1"), int(1), vec![1, 0], text("Wood"), vec![1], text("MelvorBase:NormalLog")].concat();
        d.extend(entity("MelvorBase:Bank", &[("Inventory", [int(0), int(1), tab, vec![0; 9]].concat()), ("Wallet", wallet)]));
        d.extend(entity("MelvorBase:Fishing", &[("Experience", 0f64.to_le_bytes().to_vec())]));
        d.extend(entity("MelvorBase:Hitpoints", &[("Experience", 1154f64.to_le_bytes().to_vec())]));
        d.extend([4; 41]);
        let mut out = pack(&[], &d);
        out.pop();
        out
    }

    #[test]
    fn money_skills_and_items_are_edited() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Bank"], serde_json::json!({ "Normal Log": 250 }));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Wallet/Gold Pieces", 9_000.into()).unwrap();
        doc.set("/Skill experience/Fishing", 13_034_428.into()).unwrap();
        let raw = unpack(&doc.to_bytes().unwrap()).unwrap();
        let f = read(&raw).unwrap();
        assert_eq!(raw[f.gold..f.gold + 8], 9_000i64.to_le_bytes());
        assert_eq!(raw[f.total_level..f.total_level + 4], 108i32.to_le_bytes());
    }

    #[test]
    fn other_files_are_refused() {
        let d = sample();
        for n in 0..d.len() - 60 {
            assert!(parse(&d[..n]).is_none(), "{n}");
        }
        assert!(parse(&[0; 100]).is_none());
        assert!(parse(b"plain text").is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
