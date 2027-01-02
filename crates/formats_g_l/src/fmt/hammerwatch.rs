//! Hammerwatch (`saves\*.hws`): one tree of named values. Each value starts with its kind:
//! 1 list, 2 names and values, 3 yes or no, 4 and 5 fractions, 6 whole number, 7 text,
//! 8 list of whole numbers, 9 two fractions.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

const DEPTH: usize = 32;

const DIFFICULTIES: [&str; 3] = ["Easy", "Medium", "Hard"];
const POTIONS: [&str; 4] = ["None", "Damage potion", "Rejuvenation potion", "Invulnerability potion"];
const CLASSES: [&str; 7] = ["Paladin", "Wizard", "Ranger", "Warlock", "Thief", "Priest", "Sorcerer"];

/// (name in the file, name on the screen)
const MODIFIERS: [(&str, &str); 11] = [
    ("nolives", "No extra lives"),
    ("1hp", "1 HP"),
    ("sharehp", "Shared HP"),
    ("nohppup", "No HP pickups"),
    ("nomanaregen", "No mana regeneration"),
    ("revhpregen", "Reverse HP regeneration"),
    ("inflives", "Infinite lives"),
    ("hpregen", "HP regeneration"),
    ("doubledmg", "Double damage"),
    ("doublelife", "Double lives"),
    ("quickmana", "5x mana regeneration"),
];

fn size(d: &[u8], p: usize) -> Option<usize> {
    let n = i32::from_le_bytes(d.get(p..p.checked_add(4)?)?.try_into().ok()?);
    // Even the smallest entry takes a byte.
    usize::try_from(n).ok().filter(|n| *n <= d.len())
}

/// The text at `p`, whose length takes one byte or two, and where it ends.
fn text(d: &[u8], p: usize) -> Option<(&str, usize)> {
    let first = usize::from(*d.get(p)?);
    let (len, from) = if first < 128 { (first, p + 1) } else { (first & 127 | usize::from(*d.get(p + 1).filter(|b| **b < 128)?) << 7, p + 2) };
    Some((std::str::from_utf8(d.get(from..from + len)?).ok()?, from + len))
}

/// The end of the value at `p`.
fn skip(d: &[u8], p: usize, depth: usize) -> Option<usize> {
    if depth > DEPTH {
        return None;
    }
    let v = p + 1;
    let end = match d.get(p)? {
        0 => v,
        1 => {
            let mut at = v + 4;
            for _ in 0..size(d, v)? {
                at = skip(d, at, depth + 1)?;
            }
            at
        }
        2 => entries(d, p, depth)?.1,
        3 => v + 1,
        4 | 9 => v + 8,
        5 | 6 => v + 4,
        7 => text(d, v)?.1,
        8 => v + 4 + size(d, v)?.checked_mul(4)?,
        _ => return None,
    };
    (end <= d.len()).then_some(end)
}

/// The names in the value at `p`, each with the place of its value, and where they end.
fn entries(d: &[u8], p: usize, depth: usize) -> Option<(Vec<(&str, usize)>, usize)> {
    if d.get(p) != Some(&2) {
        return None;
    }
    let (mut all, mut at) = (vec![], p + 5);
    for _ in 0..size(d, p + 1)? {
        let (name, value) = text(d, at)?;
        all.push((name, value));
        at = skip(d, value, depth + 1)?;
    }
    Some((all, at))
}

fn place(all: &[(&str, usize)], d: &[u8], name: &str, kind: u8) -> Option<usize> {
    all.iter().find(|(n, _)| *n == name).map(|(_, p)| *p).filter(|p| d.get(*p) == Some(&kind)).map(|p| p + 1)
}

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&2) && d.get(5..18) == Some(b"\x0cgame-version") && entries(d, 0, 0).is_some_and(|(all, end)| end == d.len() && all.iter().any(|e| e.0 == "players"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (root, _) = entries(d, 0, 0).ok_or(problem!(OtherFile, "not a Hammerwatch save"))?;
    let mut b = Builder::new(d);
    if let Some(at) = place(&root, d, "difficulty", 6) {
        b.named(&["Game", "Difficulty"], at, Kind::I32, &DIFFICULTIES);
    }
    let found = root.iter().find(|e| e.0 == "players").map(|e| e.1).filter(|p| d.get(*p) == Some(&1)).ok_or(problem!(NoPlayer, "the save has no players"))?;
    let mut at = found + 5;
    let mut seen: Vec<String> = vec![];
    for _ in 0..size(d, found + 1).unwrap_or(0).min(16) {
        let here = at;
        let Some(end) = skip(d, here, 0) else { break };
        at = end;
        // An empty place is there for everyone who left.
        let Some((all, _)) = entries(d, here, 0) else { continue };
        let name = place(&all, d, "name", 7).and_then(|p| text(d, p)).map_or("", |t| t.0);
        let name = if name.is_empty() { "Player" } else { name };
        let row = (1..).map(|n| if n == 1 { name.to_owned() } else { format!("{name} ({n})") }).find(|r| !seen.contains(r)).unwrap_or_default();
        if let Some(p) = place(&all, d, "class", 6) {
            b.named(&["Players", &row, "Class"], p, Kind::I32, &CLASSES);
        }
        for (key, shown, most) in [("money", "Money", 9_999_999), ("lives", "Lives", 999), ("health", "Health", 9_999), ("mana", "Mana", 9_999)] {
            if let Some(p) = place(&all, d, key, 6) {
                b.ranged(&["Players", &row, shown], p, Kind::I32, i64::from(key == "health"), most);
            }
        }
        if let Some(p) = place(&all, d, "potion", 6) {
            b.named(&["Players", &row, "Potion"], p, Kind::I32, &POTIONS);
        }
        if let Some(p) = place(&all, d, "deaths", 6) {
            b.ranged(&["Players", &row, "Deaths"], p, Kind::I32, 0, OPEN);
        }
        seen.push(row);
    }
    if let Some((all, _)) = root.iter().find(|e| e.0 == "modifiers").and_then(|e| entries(d, e.1, 0)) {
        for (key, shown) in MODIFIERS {
            if let Some(p) = place(&all, d, key, 3) {
                b.field(&["Modifiers", shown], p, Kind::B8);
            }
        }
    }
    Ok(b.finish("Hammerwatch save", Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(out: &mut Vec<u8>, s: &str) {
        out.push(s.len() as u8);
        out.extend(s.bytes());
    }

    fn number(out: &mut Vec<u8>, key: &str, n: i32) {
        name(out, key);
        out.push(6);
        out.extend(n.to_le_bytes());
    }

    fn save() -> Vec<u8> {
        let mut d = vec![2, 5, 0, 0, 0];
        number(&mut d, "game-version", 101);
        name(&mut d, "levels");
        d.extend([1, 3, 0, 0, 0, 5, 0, 0, 128, 63, 9, 0, 0, 0, 0, 0, 0, 0, 0, 8, 1, 0, 0, 0, 7, 0, 0, 0]);
        name(&mut d, "modifiers");
        d.extend([2, 1, 0, 0, 0]);
        name(&mut d, "inflives");
        d.extend([3, 0]);
        name(&mut d, "players");
        d.extend([1, 3, 0, 0, 0, 0]);
        for money in [269, 47_823] {
            d.extend([2, 4, 0, 0, 0]);
            name(&mut d, "name");
            d.push(7);
            name(&mut d, "Hero");
            number(&mut d, "class", 6);
            number(&mut d, "money", money);
            number(&mut d, "potion", 2);
        }
        number(&mut d, "difficulty", 1);
        d
    }

    #[test]
    fn values_change_in_place() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Players"]["Hero"]["Money"], 269);
        assert_eq!(doc.view["Players"]["Hero (2)"]["Money"], 47_823);
        assert_eq!(doc.view["Game"]["Difficulty"], "Medium");
        doc.set("/Players/Hero (2)/Money", 50_000.into()).unwrap();
        doc.set("/Players/Hero/Potion", "Damage potion".into()).unwrap();
        doc.set("/Modifiers/Infinite lives", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        assert_eq!(again.view["Players"]["Hero"]["Money"], 269);
    }

    #[test]
    fn broken_files_are_refused() {
        let d = save();
        for n in 0..d.len() {
            assert!(!looks(&d[..n]));
        }
        let mut deep = save();
        deep.truncate(30);
        deep.extend([1, 1, 0, 0, 0].repeat(100_000));
        assert!(!looks(&deep));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
