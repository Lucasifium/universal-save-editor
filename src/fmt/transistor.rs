//! Transistor saves (`Profile1.sav`): an Adler-32 of everything after it, then the state of every
//! place visited and, near the end, named counters in groups. A group is a name, a count and that
//! many entries of name, 32-bit number and the time it last changed. The layout was worked out
//! from public saves.

use super::fields::{Builder, Checksum, Kind};
use super::luabins::adler32;
use crate::tree::TreeDoc;

pub const KIND: &str = "Transistor save";
const VERSION: usize = 4;
/// The game fills the file up to this size.
const SIZE: usize = 1_572_868;

fn seal(d: &mut Vec<u8>) {
    let s = adler32(&d[VERSION..]);
    d[..VERSION].copy_from_slice(&s.to_le_bytes());
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d[VERSION..].starts_with(&[8, 0, 0, 0]) && d[..VERSION] == adler32(&d[VERSION..]).to_le_bytes()
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn count(&mut self, most: u32) -> Option<u32> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        (n <= most).then_some(n)
    }

    /// Every name in these groups is short, so its length is one byte.
    fn name(&mut self) -> Option<&'a str> {
        let n = self.take(1)?[0];
        if !(1..128).contains(&n) {
            return None;
        }
        let s = self.take(n.into())?;
        s.iter().all(|c| (0x20..0x7F).contains(c)).then(|| std::str::from_utf8(s).ok())?
    }
}

/// Group, counter and the place of its number, for all groups starting at `at`.
fn groups(d: &[u8], at: usize) -> Option<Vec<(&str, &str, usize)>> {
    let mut r = Reader { d, at };
    let mut out = vec![];
    for _ in 0..r.count(200)? {
        let group = r.name()?;
        for _ in 0..r.count(20_000)? {
            let name = r.name()?;
            out.push((group, name, r.at));
            r.take(12)?;
        }
    }
    Some(out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Transistor save".into());
    }
    // GENERAL is the first group, right after the number of groups. The name is also used elsewhere.
    let all = memchr::memmem::find_iter(d, b"\x07GENERAL")
        .filter_map(|g| groups(d, g.checked_sub(4)?))
        .find(|all| all.iter().any(|(g, n, _)| (*g, *n) == ("GENERAL", "EXPERIENCE_LEVEL")))
        .ok_or("the counters could not be read")?;
    let mut b = Builder::new(d);
    for (group, name, at) in &all {
        let (least, most) = match *name {
            "SUPPLY" => (0, 99),
            "MAX_PASSIVE_SIZE" => (0, 4),
            "MAX_UPGRADES_PER_SLOT" => (1, 2),
            _ => (0, u32::MAX.into()),
        };
        b.ranged(&[group, name], *at, Kind::U32, least, most);
    }
    Ok(b.finish(KIND, Checksum::Custom(seal)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(d: &mut Vec<u8>, s: &str) {
        d.push(s.len() as u8);
        d.extend(s.as_bytes());
    }

    fn save() -> Vec<u8> {
        let mut d = vec![0, 0, 0, 0, 8, 0, 0, 0];
        text(&mut d, "Goldwalk01");
        d.extend([1; 40]);
        d.extend(2u32.to_le_bytes());
        for (group, names) in [("GENERAL", &["EXPERIENCE_LEVEL", "SUPPLY", "UNDOS"][..]), ("MAP_LOADS", &["Goldwalk01"])] {
            text(&mut d, group);
            d.extend((names.len() as u32).to_le_bytes());
            for (i, n) in names.iter().enumerate() {
                text(&mut d, n);
                d.extend((i as u32 + 5).to_le_bytes());
                d.extend(129_000_000_000_000_000u64.to_le_bytes());
            }
        }
        d.resize(SIZE, 0);
        seal(&mut d);
        d
    }

    #[test]
    fn edits_and_seals() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["GENERAL"]["SUPPLY"], 6);
        assert_eq!(doc.view["MAP_LOADS"]["Goldwalk01"], 5);
        doc.set("/GENERAL/SUPPLY", 32.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(parse(&out).unwrap().view["GENERAL"]["SUPPLY"], 32);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let mut d = save();
        d[70] ^= 1;
        assert!(!looks(&d));
        let d = save();
        assert!(!looks(&d[..d.len() - 1]));
        let mut cut = d.clone();
        cut[d.iter().rposition(|b| *b != 0).unwrap() - 20..].fill(0);
        cut[66] = 200;
        seal(&mut cut);
        assert!(parse(&cut).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
