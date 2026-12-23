//! Saves of Vampire: The Masquerade - Redemption: the file !main.nsg in the folder of a save.
//! It holds the state of every place visited and then the party: its money and number of
//! members, and for each member a record with their attributes, what they carry, and a short
//! record with their name, experience and portrait. The last portrait ends the file.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Vampire: The Masquerade - Redemption save";

/// The save's name and time come first, then `NSG`.
const HEAD: usize = 0x78;
/// The most members a party can have.
const PARTY: usize = 4;
/// What every member's record starts with.
const RECORD: u32 = 30;

// The short record of a member: a number that is always 43, their name, unspent experience, all
// experience, a 1 and the portrait.
const NAME: usize = 4;
const UNSPENT: usize = 36;
const EARNED: usize = 40;
const PORTRAIT: usize = 48;
/// From one portrait to the next member, and from the last one to the end.
const TO_NEXT: usize = 70;
const TO_END: usize = 66;

// Before the record of the first member.
const MONEY_BEFORE: usize = 48;
const COUNT_BEFORE: usize = 12;

// Counted from a member's health. After it and its maximum come two numbers and a 1 that are the
// same for everybody.
const SAME: [f32; 3] = [115.0, 250.0, 1.0];
const ATTRIBUTES: usize = 0x1c;
const BLOOD: usize = 0x34;
const HUMANITY: usize = 0x38;
const MOST_BLOOD: usize = 0x5c;
/// Attributes, blood and humanity stand a second time this much later.
const AGAIN: usize = 0x74;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn f32_at(d: &[u8], at: usize) -> Option<f32> {
    u32_at(d, at).map(f32::from_bits)
}

/// Text in a slot of `size` bytes that ends with a zero.
fn text(d: &[u8], at: usize, size: usize) -> Option<&str> {
    let slot = d.get(at..at + size)?;
    let text = std::str::from_utf8(&slot[..slot.iter().position(|b| *b == 0)?]).ok()?;
    (!text.is_empty() && text.bytes().all(|b| (0x20..0x7f).contains(&b))).then_some(text)
}

/// A member's short record at `at`.
fn is_summary(d: &[u8], at: usize) -> bool {
    let earned = || Some(u32_at(d, at + UNSPENT)? <= u32_at(d, at + EARNED)?);
    u32_at(d, at) == Some(43)
        && u32_at(d, at + PORTRAIT - 4) == Some(1)
        && text(d, at + NAME, 32).is_some()
        && earned() == Some(true)
        && text(d, at + PORTRAIT, 32).is_some_and(|p| p.to_ascii_lowercase().ends_with(".nod"))
}

/// Where the record and the short record of every member start.
fn party(d: &[u8]) -> Option<Vec<(usize, usize)>> {
    if !d.get(HEAD..)?.starts_with(b"NSG\0") {
        return None;
    }
    let short: Vec<usize> = memchr::memmem::find_iter(d, &43u32.to_le_bytes()).filter(|&at| is_summary(d, at)).take(PARTY + 1).collect();
    if short.is_empty() || short.len() > PARTY || short[short.len() - 1] + PORTRAIT + TO_END != d.len() {
        return None;
    }
    let mark = RECORD.to_le_bytes();
    let mut starts = memchr::memmem::find_iter(&d[..short[0]], &mark).filter(|&at| {
        let model = || memchr::memmem::find(d.get(at..at + 0x200)?, b"\0player");
        at > HEAD + MONEY_BEFORE && u32_at(d, at - COUNT_BEFORE) == Some(short.len() as u32) && text(d, at + 8, 32).is_some() && model().is_some()
    });
    let first = starts.next()?;
    if starts.next().is_some() {
        return None;
    }
    let next = short.iter().map(|at| at + PORTRAIT + TO_NEXT);
    let all: Vec<_> = std::iter::once(first).chain(next).zip(short.iter().copied()).collect();
    all.iter().skip(1).all(|&(at, short)| at < short && u32_at(d, at) == Some(RECORD)).then_some(all)
}

/// Where a member's health is. What comes before it isn't equally long for everyone.
fn health(d: &[u8], record: usize, short: usize) -> Option<usize> {
    let same = SAME.map(f32::to_le_bytes).concat();
    let mut found = memchr::memmem::find_iter(d.get(record..short)?, &same).map(|at| record + at);
    let at = found.next()?.checked_sub(8)?;
    let within = |now: usize, most: f32| f32_at(d, now).is_some_and(|v| (0.0..=most).contains(&v));
    let whole = within(at, f32_at(d, at + 4)?) && within(at + BLOOD, f32_at(d, at + MOST_BLOOD)?) && (0..6).all(|n| within(at + ATTRIBUTES + n * 4, 100.0)) && within(at + HUMANITY, 100.0);
    (found.next().is_none() && whole && at + BLOOD + AGAIN + 8 <= short).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    party(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let party = party(d).ok_or("The party isn't in this Redemption save. Open the file !main.nsg.")?;
    let mut b = Builder::new(d);
    b.ranged(&["Party", "Money"], party[0].0 - MONEY_BEFORE, Kind::I32, 0, 999_999);
    for &(record, short) in &party {
        let Some(name) = text(d, short + NAME, 32) else { continue };
        let (unspent, earned) = (u32_at(d, short + UNSPENT).unwrap_or(0), u32_at(d, short + EARNED).unwrap_or(0));
        if earned <= 9_999_999 {
            let most = (9_999_999 - i64::from(earned - unspent)).min(999_999);
            b.ranged(&["Members", name, "Experience to spend"], short + UNSPENT, Kind::I32, 0, most);
            // What has been spent stays the same, so the total goes up and down with it.
            b.mirror_less(&["Members", name, "Experience to spend"], short + EARNED, i64::from(unspent) - i64::from(earned));
        }
        let Some(at) = health(d, record, short) else { continue };
        let mut bar = |label: &str, at: usize, most: f32, again: bool| {
            let path = ["Members", name, label];
            b.ranged(&path, at, Kind::F32, 0, most as i64);
            if again && d[at..at + 4] == d[at + AGAIN..at + AGAIN + 4] {
                b.mirror(&path, at + AGAIN);
            }
        };
        bar("Health", at, f32_at(d, at + 4).unwrap_or(0.0), false);
        // Before the Embrace Christof draws on faith instead of blood.
        let human = text(d, short + PORTRAIT, 32).is_some_and(|p| p.contains("_human"));
        bar(if human { "Faith" } else { "Blood" }, at + BLOOD, f32_at(d, at + MOST_BLOOD).unwrap_or(0.0), true);
        bar("Humanity", at + HUMANITY, 100.0, true);
        for (n, label) in ["Strength", "Dexterity", tx("Stamina")].into_iter().enumerate() {
            bar(label, at + ATTRIBUTES + n * 4, 100.0, true);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; 0x400];
        d[..24].copy_from_slice(b"Golden Lane  (00:19:46)\0");
        d[HEAD..HEAD + 4].copy_from_slice(b"NSG\0");
        let put = |d: &mut Vec<u8>, at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut d, 0x400 - MONEY_BEFORE, 230);
        put(&mut d, 0x400 - COUNT_BEFORE, 2);
        for (n, name) in ["Christof", "Wilhem"].into_iter().enumerate() {
            let start = d.len();
            let mut one = vec![0; 0x500];
            put(&mut one, 0, RECORD);
            for (at, s) in [(8, name), (0xf1, "player.nag"), (0x400 + NAME, name), (0x400 + PORTRAIT, "wilhemH.nod")] {
                one[at..at + s.len()].copy_from_slice(s.as_bytes());
            }
            // The second one's health stands further on.
            let at = 0x1a8 + n * 0x78;
            let numbers = [94.5, 100., SAME[0], SAME[1], SAME[2], 1., 0., 43., 35., 30., 25., 37., 29., 66., 70.];
            for (k, v) in numbers.into_iter().enumerate() {
                put(&mut one, at + k * 4, f32::to_bits(v));
                if k > 6 {
                    put(&mut one, at + k * 4 + AGAIN, f32::to_bits(v));
                }
            }
            put(&mut one, at + MOST_BLOOD, 100f32.to_bits());
            for (at, v) in [(0, 43), (UNSPENT, 79), (EARNED, 12_080), (PORTRAIT - 4, 1)] {
                put(&mut one, 0x400 + at, v);
            }
            one.truncate(0x400 + PORTRAIT + if n == 1 { TO_END } else { TO_NEXT });
            d.extend(one);
            assert_eq!(u32_at(&d, start), Some(RECORD));
        }
        d
    }

    #[test]
    fn the_whole_party_can_be_changed() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Party"]["Money"], 230);
        let wilhem = &doc.view["Members"]["Wilhem"];
        assert_eq!((&wilhem["Health"], &wilhem["Blood"], &wilhem["Stamina"], &wilhem["Experience to spend"]), (&94.5.into(), &66.0.into(), &30.0.into(), &79.into()));
        for (path, v) in [("/Party/Money", 5000), ("/Members/Wilhem/Experience to spend", 1079), ("/Members/Christof/Strength", 90)] {
            doc.set(path, v.into()).unwrap();
        }
        let out = doc.to_bytes().unwrap();
        let party = party(&out).unwrap();
        assert_eq!((u32_at(&out, party[1].1 + UNSPENT), u32_at(&out, party[1].1 + EARNED)), (Some(1079), Some(13_080)));
        let at = health(&out, party[0].0, party[0].1).unwrap() + ATTRIBUTES;
        assert_eq!((f32_at(&out, at), f32_at(&out, at + AGAIN)), (Some(90.0), Some(90.0)));
    }

    #[test]
    fn a_file_that_does_not_end_with_the_party_is_left_alone() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]) && !looks(&d[..0x300]) && !looks(&[]));
    }

    #[test]
    fn members_that_overlap_are_left_alone() {
        let mut d = sample();
        let (first, second) = (party(&d).unwrap()[0].1, party(&d).unwrap()[1].1);
        // The second summary starts before the first one is over, so its record would start inside it.
        let mut summary = d[second..].to_vec();
        summary[NAME..NAME + 2].copy_from_slice(b"A\0");
        summary[18..22].copy_from_slice(&RECORD.to_le_bytes());
        d.truncate(first + PORTRAIT + TO_NEXT - 18);
        d.extend(summary);
        assert!(is_summary(&d, first) && is_summary(&d, first + 100) && !looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("!main.nsg", &sample(), 20);
    }
}
