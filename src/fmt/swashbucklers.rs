//! Swashbucklers: Blue vs. Grey saves: blocks with a name each. `GameMisc` is a list of named
//! numbers. The block `Backup` holds an earlier copy of the save with its own list, which the
//! game goes back to after a lost battle, so the money and skill points are set there too.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use memchr::memmem::{find, find_iter};

pub const KIND: &str = "Swashbucklers: Blue vs. Grey save";
/// The block's name and its version.
const MISC: &[u8] = b"\x09\0\0\0GameMisc\x01\0\0\0";
const SHOWN: [(&str, &str); 8] = [
    ("Money", "Money"),
    ("SkillPoints", "Skill points"),
    ("BoardedShips", "Ships boarded"),
    ("LevelUpCount", "Level-ups"),
    ("Frags", "Kills"),
    ("DayCounter", "Day"),
    ("HeroStoryStage", "Story stage"),
    ("Epoch", "Chapter"),
];

/// The named numbers and where each one is. A name's length counts a zero that isn't written.
fn numbers(d: &[u8], mut at: usize) -> Option<Vec<(&[u8], usize)>> {
    let size = |at: usize| super::spans::u32_at(d, at).map(|n| n as usize);
    let count = size(at).filter(|n| (1..100).contains(n))?;
    at += 4;
    let mut all = vec![];
    for _ in 0..count {
        let len = size(at).filter(|n| (2..64).contains(n))? - 1;
        let name = d.get(at + 4..at + 4 + len).filter(|n| n.iter().all(u8::is_ascii_alphanumeric))?;
        at += 4 + len;
        d.get(at..at + 4)?;
        all.push((name, at));
        at += 4;
    }
    Some(all)
}

fn list(d: &[u8]) -> Option<Vec<(&[u8], usize)>> {
    numbers(d, find(d, MISC)? + MISC.len())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() < 1 << 24 && list(d).is_some_and(|all| all.iter().any(|(name, _)| *name == b"Money"))
}

/// Money and skill points in the earlier copy follow the ones that were changed.
fn follow(d: &mut Vec<u8>, touched: &[usize]) {
    let Some(mut first) = list(d) else { return };
    first.retain(|(name, at)| touched.contains(at) && matches!(*name, b"Money" | b"SkillPoints"));
    if first.is_empty() {
        return;
    }
    // One copy is usual, the game never keeps more than a few.
    let copies: Vec<_> = find_iter(d, b"\x06\0\0\0Money").filter_map(|at| numbers(d, at.checked_sub(4)?)).take(16).collect();
    let mut to = vec![];
    for (name, at) in &first {
        to.extend(copies.iter().flatten().filter(|(n, other)| n == name && other != at).map(|(_, other)| (*at, *other)));
    }
    for (from, to) in to {
        d.copy_within(from..from + 4, to);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = list(d).ok_or(problem!(Missing, "no GameMisc block in this save"))?;
    let mut b = Builder::new(d);
    for (name, label) in SHOWN {
        if let Some((_, at)) = all.iter().find(|(n, _)| *n == name.as_bytes()) {
            if matches!(name, "HeroStoryStage" | "Epoch") {
                b.info(&[label], super::spans::u32_at(d, *at));
            } else {
                b.ranged(&[label], *at, Kind::I32, 0, OPEN);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Touched(follow)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_changes_in_the_earlier_copy_too() {
        let list = |money: i32, day: i32| {
            let mut out = MISC.to_vec();
            out.extend_from_slice(&3u32.to_le_bytes());
            for (name, v) in [("Money", money), ("DayCounter", day), ("Version", 1)] {
                out.extend_from_slice(&(name.len() as u32 + 1).to_le_bytes());
                out.extend_from_slice(name.as_bytes());
                out.extend_from_slice(&v.to_le_bytes());
            }
            out
        };
        // The earlier copy of the list has no name in front.
        let d = [b"start", &list(500, 20)[..], b"Backup", &list(300, 10)[MISC.len()..], b"end"].concat();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, serde_json::json!({"Money": 500, "Day": 20}));
        doc.set("/Day", 21.into()).unwrap();
        let day = doc.to_bytes().unwrap();
        assert_eq!(day, [b"start", &list(500, 21)[..], b"Backup", &list(300, 10)[MISC.len()..], b"end"].concat());
        doc.set("/Money", 9000.into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), [b"start", &list(9000, 21)[..], b"Backup", &list(9000, 10)[MISC.len()..], b"end"].concat());
        for end in 0..d.len() {
            let _ = looks(&d[..end]) && parse(&d[..end]).is_ok();
        }
    }
}
