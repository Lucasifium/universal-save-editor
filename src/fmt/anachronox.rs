//! Anachronox saves (`anoxsave<n>.sav`), after their gzip layer. The game builds on Quake II and
//! writes its world first; the party's record comes late in the file, behind eight fixed bytes:
//! a running total, the money, the party members with their gear, then everything carried as a name
//! and a count. Some items keep notes of their own after the count.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Anachronox save";
const PARTY: [u8; 8] = [0x3e, 0xcd, 0x15, 0x4a, 0xf1, 0xfb, 0x09, 0x00];
/// Stands before an item's own notes.
const NOTES: u32 = 0xdead_beef;
/// Stands after the leader's name, which follows the items.
const LEADER: [u8; 4] = [0x4f, 0x1e, 0xdd, 0xba];
/// Healing, energy and throwing supplies. The rest are gear, keepsakes and things quests look for.
const SUPPLIES: [&str; 7] = ["BlastSack", "Bindlebag", "Glodent", "Glodent Colony", "HealGrease", "HealGrease Complete", "HealGrease Plus"];

fn le(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// A counted name in Latin-1, and where it ends.
fn name(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = le(d, at)? as usize;
    let text = d.get(at + 4..at + 4 + n).filter(|t| (1..=60).contains(&t.len()))?;
    text.iter().all(|&b| (0x20..0x7f).contains(&b) || b >= 0xa0).then(|| (text.iter().map(|&b| b as char).collect(), at + 4 + n))
}

/// The items listed at `at`: each name and where its count stands.
fn items(d: &[u8], at: usize) -> Option<Vec<(String, usize)>> {
    let n = le(d, at).filter(|n| (1..=400).contains(n))?;
    let (mut p, mut out) = (at + 4, vec![]);
    for _ in 0..n {
        let (item, count) = name(d, p)?;
        out.push((item, count));
        p = count + 4;
        if le(d, p)? == NOTES {
            let notes = le(d, p + 4).filter(|n| *n < 10)?;
            p += 8;
            for _ in 0..notes {
                let value = name(d, p + 4)?.1;
                p = match le(d, p)? {
                    0 => value + 4,
                    2 => name(d, value)?.1,
                    // A MysTech host with everything set in it.
                    3 => value + 272,
                    _ => return None,
                };
            }
        }
    }
    let end = name(d, p)?.1;
    (d.get(end..end + 4)? == LEADER).then_some(out)
}

/// Where the party's record starts.
fn party(d: &[u8]) -> Option<usize> {
    let at = memchr::memmem::find(d, &PARTY)?;
    (1..=8).contains(&le(d, at + 16)?).then_some(at).filter(|_| name(d, at + 20).is_some())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 100_000 && party(d).is_some() && memchr::memmem::find(d, b".bsp\0").is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = party(d).ok_or("This is not an Anachronox save.")?;
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Money"], at + 12, Kind::U32, 0, 999_999);
    b.info(&["Party", "Members"], le(d, at + 16).unwrap_or(0));
    // The gear of each member comes first and varies in size, so look for the list that ends well.
    let carried = (at + 20..at + 40_000).take_while(|p| *p < d.len()).find_map(|p| items(d, p));
    for (item, count) in carried.unwrap_or_default() {
        if SUPPLIES.contains(&item.as_str()) {
            b.ranged(&["Supplies", &item], count, Kind::U32, 1, 999);
        } else {
            b.info(&["Other items", &item], le(d, count).unwrap_or(0));
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat()
    }

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 100_000];
        d.extend(b"maps/mystech1.bsp\0");
        d.extend(PARTY);
        [3818u32, 3277, 1].iter().for_each(|n| d.extend(n.to_le_bytes()));
        d.extend([text("Boots"), vec![1, 0, 0, 0], text("Vistin ThreeBeam"), vec![9; 40]].concat());
        d.extend(4u32.to_le_bytes());
        d.extend([text("Glodent"), vec![6, 0, 0, 0], text("HealGrease"), vec![19, 0, 0, 0]].concat());
        d.extend([text("Pre-owned Shieldcell"), vec![1, 0, 0, 0], NOTES.to_le_bytes().to_vec(), vec![1, 0, 0, 0, 0, 0, 0, 0], text("current_nrg"), vec![8, 0, 0, 0]].concat());
        d.extend([text("TACO"), vec![2, 0, 0, 0], text("Boots"), LEADER.to_vec(), vec![0; 64]].concat());
        d
    }

    #[test]
    fn money_and_supplies() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Other items/TACO").unwrap(), 2);
        assert_eq!(doc.view.pointer("/Supplies/HealGrease").unwrap(), 19);
        assert!(!doc.editable.contains_key("/Other items/TACO"));
        doc.set("/Party/Money", 50_000.into()).unwrap();
        doc.set("/Supplies/Glodent", 99.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        for n in 100_000..d.len() {
            let _ = parse(&d[..n]);
        }
    }

    /// Checks real saves: `ANACHRONOX_SAVES` is a folder of them.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("ANACHRONOX_SAVES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "sav")) {
            let packed = std::fs::read(f.path()).unwrap();
            let mut d = vec![];
            std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&packed[..]), &mut d).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{} {}", f.path().display(), doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set("/Party/Money", 123_456.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
