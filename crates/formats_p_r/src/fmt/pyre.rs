//! Pyre saves (`ProfileN.sav`): a file of a fixed size that starts with the Adler-32 of the rest.
//! After a header comes the game's Lua state in the luabins format, and zeros fill the end.
//! Numbers there are always eight bytes, so everything here changes in place.

use super::fields::{open_to, Builder, Checksum, Kind};
use super::adler32;
use super::uprops::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Pyre save";
const VERSION: usize = 7;
/// The Lua state starts well inside this much of the file.
const HEADER: usize = 0x10_000;
const MAX_DEPTH: usize = 100;

/// A level, the experience it takes to finish it, and all the experience gained before it.
const LEVELS: [(i64, i64, i64); 3] = [(3, 2500, 2500), (4, 3300, 5000), (5, 10_000, 8300)];

/// Internal names of the exiles and the names the game shows.
const EXILES: [(&str, &str); 9] = [
    ("Friend", "Hedwyn"),
    ("Badass", "Jodariel"),
    ("Joker", "Rukey Greentail"),
    ("Psycho", "The Moon-Touched Girl"),
    ("Mascot", "Ti'zo"),
    ("Knight", "Sir Gilman"),
    ("Vamp", "Pamitha Theyn"),
    ("Doc", "Volfred Sandalwood"),
    ("Diva", "Bertrude"),
];

/// Where the value at `at` ends.
fn end(d: &[u8], at: usize, depth: usize) -> Option<usize> {
    match *d.get(at)? {
        b'-' | b'0' | b'1' => Some(at + 1),
        b'N' => Some(at + 9).filter(|&e| e <= d.len()),
        b'S' => (at + 5).checked_add(u32_at(d, at + 1)?).filter(|&e| e <= d.len()),
        b'T' if depth < MAX_DEPTH => {
            let (mut p, n) = body(d, at)?;
            for _ in 0..2 * n {
                p = end(d, p, depth + 1)?;
            }
            Some(p)
        }
        _ => None,
    }
}

/// Where the first key of the table at `at` stands, and how many entries it has.
fn body(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let n = u32_at(d, at + 1)?.checked_add(u32_at(d, at + 5)?)?;
    (d[at] == b'T' && n <= d.len()).then_some((at + 9, n))
}

/// The values of the table at `at`, each with the position of its key.
fn entries(d: &[u8], at: usize) -> Option<Vec<(usize, usize)>> {
    let (mut p, n) = body(d, at)?;
    let mut out = vec![];
    for _ in 0..n {
        let v = end(d, p, 0)?;
        out.push((p, v));
        p = end(d, v, 0)?;
    }
    Some(out)
}

fn text(d: &[u8], at: usize) -> Option<&str> {
    let e = end(d, at, 0)?;
    (d[at] == b'S').then(|| std::str::from_utf8(&d[at + 5..e]).ok())?
}

fn number(d: &[u8], at: usize) -> Option<i64> {
    let e = end(d, at, 0)?;
    let f = (d[at] == b'N').then(|| f64::from_le_bytes(d[at + 1..e].try_into().unwrap()))?;
    (f.fract() == 0.0 && f.abs() < 9e15).then_some(f as i64)
}

/// A table with text keys, read once.
struct Table<'a>(&'a [u8], Vec<(&'a str, usize)>);

impl<'a> Table<'a> {
    fn at(d: &'a [u8], at: usize) -> Option<Self> {
        Some(Self(d, entries(d, at)?.into_iter().filter_map(|(k, v)| Some((text(d, k)?, v))).collect()))
    }

    fn find(&self, key: &str) -> Option<usize> {
        self.1.iter().find(|(k, _)| *k == key).map(|&(_, v)| v)
    }

    /// A whole number and where its eight bytes are.
    fn int(&self, key: &str) -> Option<(i64, usize)> {
        let at = self.find(key)?;
        Some((number(self.0, at)?, at + 1))
    }
}

/// Where the table with every global of the game stands: after its length (seven bits a byte)
/// and a one for the number of values saved.
fn globals(d: &[u8]) -> Option<usize> {
    for at in 12..d.len().min(HEADER) {
        if !d[at..].starts_with(&[1, b'T']) || d[at - 1] & 0x80 != 0 {
            continue;
        }
        let mut len = usize::from(d[at - 1]);
        for b in d[at - 4..at - 1].iter().rev().take_while(|&&b| b & 0x80 != 0) {
            len = len << 7 | usize::from(b & 0x7F);
        }
        if len > 1000 && at + len <= d.len() && end(d, at + 1, 0) == Some(at + len) {
            return Some(at + 1);
        }
    }
    None
}

/// The player's team, and its exiles by name.
fn team(d: &[u8]) -> Option<(Table<'_>, Vec<(&'static str, Table<'_>)>)> {
    let league = Table::at(d, globals(d)?)?.find("League")?;
    let first = entries(d, league)?.into_iter().find(|&(k, _)| number(d, k) == Some(1))?.1;
    let team = Table::at(d, first)?;
    let mut exiles = vec![];
    for (_, at) in entries(d, team.find("TeamBench")?)? {
        let Some(one) = Table::at(d, at) else { continue };
        let first = one.find("FirstName").and_then(|a| text(d, a));
        let first = first.or_else(|| one.find("ShortNameNF").and_then(|a| text(d, a))).unwrap_or_default();
        let inner = first.strip_prefix("Chars_").and_then(|r| r.split('_').next());
        if let Some((_, name)) = EXILES.iter().find(|(i, _)| Some(*i) == inner) {
            exiles.push((*name, one));
        }
    }
    Some((team, exiles))
}

pub fn looks(d: &[u8]) -> bool {
    // A short name of the place comes twice.
    let n = d.get(8).map_or(0, |&n| usize::from(n));
    u32_at(d, 4) == Some(VERSION) && (1..0x80).contains(&n) && d.len() > 0x1000 && d[9..9 + n].is_ascii() && d[..n + 9 + n + 1][8..9 + n] == d[9 + n..10 + 2 * n]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Pyre save").into());
    }
    if u32_at(d, 0) != Some(adler32(&d[4..]) as usize) {
        return Err(problem!(Checksum, "the checksum of this Pyre save is wrong; it may be damaged").into());
    }
    read(d).ok_or_else(|| problem!(Damaged, "this Pyre save could not be read").into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let (team, exiles) = team(d)?;
    let mut b = Builder::new(d);
    for (label, key) in [("Wins", "Wins"), ("Losses", "Losses"), ("Winning streak", "SuccessiveWins"), ("Money earned", "MoneyEarnedLifeTime"), ("Money spent", "MoneySpentLifeTime")] {
        if let Some((n, _)) = team.int(key) {
            b.info(&["Nightwings", label], n);
        }
    }
    b.ranged(&["Nightwings", "Sol"], team.int("Money")?.1, Kind::F64Int, 0, open_to(1_000_000_000_000));
    for (name, one) in &exiles {
        let Some((level, _)) = one.int("Level") else { continue };
        b.info(&["Exiles", name, "Level"], level);
        if let (Some((xp, at)), Some((_, full, _))) = (one.int("XP"), LEVELS.iter().find(|l| l.0 == level)) {
            let path = ["Exiles", *name, "Enlightenment"];
            if in_step(one, full - xp) {
                // One below the level's end: the level itself is gained in a rite.
                b.ranged(&path, at, Kind::F64Int, 0, full - 1);
            } else {
                b.info(&path, xp);
            }
        }
        let learnt = one.find("Skills").and_then(|at| entries(d, at)).map_or(0, |s| s.len()) as i64;
        if let Some((_, at)) = one.int("SkillPoints") {
            // Each exile has two paths of four masteries.
            b.ranged(&["Exiles", name, "Mastery points"], at, Kind::F64Int, 0, (8 - learnt).max(0));
        }
        b.info(&["Exiles", name, "Masteries"], learnt);
        for (label, key) in [("Quickness", "Speed"), ("Presence", "Aura"), ("Hope", "Respawn"), ("Glory", "Fame")] {
            if let Some((n, _)) = one.int(&format!("PlayerAttribute{key}")) {
                b.info(&["Exiles", name, label], n);
            }
        }
    }
    Some(b.finish(KIND, Checksum::Custom(seal)))
}

/// Whether the experience still missing for the next level and the total agree with the rest.
fn in_step(one: &Table, missing: i64) -> bool {
    one.int("NextLevelXP").map(|n| n.0) == Some(missing) && total(one).is_some_and(|(want, now, _)| want == now)
}

/// The total experience as it should be and as it is, and where it stands.
fn total(one: &Table) -> Option<(i64, i64, usize)> {
    let level = one.int("Level")?.0;
    let (now, at) = one.int("TotalXP")?;
    Some((LEVELS.iter().find(|l| l.0 == level)?.2 + one.int("XP")?.0, now, at))
}

/// Brings the counts that follow from the experience back in step, then writes the checksum.
fn seal(d: &mut Vec<u8>) {
    let mut writes = vec![];
    if let Some((_, exiles)) = team(d) {
        for (_, one) in &exiles {
            let (Some((want, now, at)), Some((missing, next))) = (total(one), one.int("NextLevelXP")) else { continue };
            // Only where the experience was changed: both counts are off by the same amount.
            let (Some((xp, _)), Some((level, _))) = (one.int("XP"), one.int("Level")) else { continue };
            let Some((_, full, _)) = LEVELS.iter().find(|l| l.0 == level) else { continue };
            if want != now && missing - (full - xp) == want - now {
                writes.extend([(at, want), (next, full - xp)]);
            }
        }
    }
    for (at, n) in writes {
        d[at..at + 8].copy_from_slice(&(n as f64).to_le_bytes());
    }
    let sum = adler32(&d[4..]);
    d[..4].copy_from_slice(&sum.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn s(t: &str) -> Vec<u8> {
        [vec![b'S'], (t.len() as u32).to_le_bytes().to_vec(), t.as_bytes().to_vec()].concat()
    }

    fn num(n: i64) -> Vec<u8> {
        [vec![b'N'], (n as f64).to_le_bytes().to_vec()].concat()
    }

    fn table(rows: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let mut out = [vec![b'T'], 0u32.to_le_bytes().to_vec(), (rows.len() as u32).to_le_bytes().to_vec()].concat();
        rows.iter().for_each(|(k, v)| out.extend([&k[..], v].concat()));
        out
    }

    fn exile(name: &str, level: i64, xp: i64, next: i64, total: i64) -> Vec<u8> {
        table(&[
            (s("FirstName"), s(&format!("Chars_{name}_FirstName"))),
            (s("Level"), num(level)),
            (s("XP"), num(xp)),
            (s("NextLevelXP"), num(next)),
            (s("TotalXP"), num(total)),
            (s("SkillPoints"), num(1)),
            (s("Skills"), table(&[(num(1), s("StaminaSkill")), (num(2), s("MassivePowerShot"))])),
            (s("PlayerAttributeSpeed"), num(12)),
        ])
    }

    fn synthetic() -> Vec<u8> {
        let bench = table(&[(num(1), exile("Friend", 4, 850, 2450, 5850)), (num(2), exile("Knight", 2, 70, 900, 1900)), (num(3), exile("Doc", 5, 840, 9000, 9140))]);
        let team = table(&[(s("Money"), num(65)), (s("Wins"), num(23)), (s("TeamBench"), bench)]);
        let filler = s(&"/VO/Match_93".repeat(100));
        let state = table(&[(s("campaign"), vec![b'1']), (s("League"), table(&[(num(2), table(&[])), (num(1), team)])), (s("SpeechRecord"), filler)]);
        let mut d = vec![0, 0, 0, 0, 7, 0, 0, 0];
        for t in ["Swath_09", "Swath_09", "TeamName11"] {
            d.push(t.len() as u8);
            d.extend(t.as_bytes());
        }
        let len = state.len() + 1;
        d.extend([len as u8 | 0x80, (len >> 7) as u8, 1]);
        d.extend(state);
        d.resize(6000, 0);
        let sum = adler32(&d[4..]);
        d[..4].copy_from_slice(&sum.to_le_bytes());
        d
    }

    #[test]
    fn sol_enlightenment_and_mastery_points_change_in_place() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!((&t.view["Nightwings"]["Sol"], &t.view["Exiles"]["Hedwyn"]["Quickness"]), (&Value::from(65), &Value::from(12)));
        t.set("/Nightwings/Sol", Value::from(5000)).unwrap();
        t.set("/Exiles/Hedwyn/Enlightenment", Value::from(3000)).unwrap();
        t.set("/Exiles/Sir Gilman/Mastery points", Value::from(6)).unwrap();
        assert!(t.set("/Exiles/Hedwyn/Enlightenment", Value::from(3300)).is_err());
        assert!(t.set("/Exiles/Hedwyn/Mastery points", Value::from(7)).is_err());
        // Experience whose counts do not agree, or on a level with no known length, is only shown.
        assert!(!t.editable.contains_key("/Exiles/Volfred Sandalwood/Enlightenment"));
        assert!(t.view["Exiles"]["Sir Gilman"].get("Enlightenment").is_none());
        let out = t.to_bytes().unwrap();
        assert_eq!((out.len(), parse(&out).unwrap().view), (d.len(), t.view.clone()));
        let (_, exiles) = team(&out).unwrap();
        let of = |i: usize, key: &str| exiles[i].1.int(key).unwrap().0;
        assert_eq!((of(0, "NextLevelXP"), of(0, "TotalXP")), (300, 8000));
        assert_eq!((of(2, "NextLevelXP"), of(2, "TotalXP")), (9000, 9140));
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic();
        for n in 0..d.len() {
            assert!(parse(&d[..n]).is_err());
            let mut x = d.clone();
            x[n] ^= 0xFF;
            assert!(parse(&x).is_err());
            // Also with the checksum put right.
            seal(&mut x);
            let _ = parse(&x);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
