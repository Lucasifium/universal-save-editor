//! X-Blades saves (`save<number>.blk`): plain text with `name:type=value` lines and blocks in
//! braces. A skill that was bought has a line in one block, and one that can't be bought yet has
//! a line in another.

use super::fields::{Builder, Checksum};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "X-Blades save";

const MOST_SOULS: i64 = 1_000_000_000;
const SOULS: &str = "money";
const BOUGHT: &str = "boughtSkills";
const LOCKED: &str = "lockedSkills";

/// The skills of both paths of the story; the light and the dark ones shut each other out.
const SKILLS: [&str; 21] = [
    "FastAttack",
    "MightyGroundStrike",
    "FlashingSword",
    "Shoot",
    "MadGuns",
    "MadBullets",
    "WideShoot",
    "WideShoot2",
    "MegaShot",
    "MegaShot2",
    "Fireball",
    "FireBuff",
    "RageOfFire",
    "IceNeedle",
    "IceRain",
    "ElectroBuff",
    "Lightning",
    "ChainLightning",
    "InstantMove",
    "InstantStrike",
    "InstantAirStrike",
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"disable_save:b=") && [SOULS, BOUGHT].iter().all(|name| super::find_bytes(d, format!("\n{name}").as_bytes()).is_some())
}

/// Where the value of a line stands, looked for within `part`.
fn value(text: &str, part: Range<usize>, name: &str, kind: char) -> Option<Range<usize>> {
    let mut at = part.start;
    for line in text.get(part)?.split_inclusive('\n') {
        if let Some(v) = line.trim_start().strip_prefix(name).and_then(|l| l.strip_prefix(&format!(":{kind}="))) {
            let start = at + line.len() - v.len();
            return Some(start..start + v.trim_end().len());
        }
        at += line.len();
    }
    None
}

/// The lines before the first block.
fn head(text: &str) -> Range<usize> {
    0..text.find('{').unwrap_or(text.len())
}

/// The lines between the braces of a block.
fn block(text: &str, name: &str) -> Option<Range<usize>> {
    let open = text.find(&format!("\n{name}{{"))?;
    let start = open + text[open + 1..].find('\n')? + 2;
    let end = start + text.get(start..)?.split_inclusive('\n').scan(0, |at, l| Some((std::mem::replace(at, *at + l.len()), l))).find(|(_, l)| l.starts_with('}'))?.0;
    Some(start..end)
}

fn put(text: &mut String, name: &str, now: &str) -> Result<(), String> {
    if name == SOULS {
        let at = value(text, head(text), SOULS, 'i').ok_or(problem!(Lost, "The souls aren't in the save any more"))?;
        text.replace_range(at, now);
        return Ok(());
    }
    let bought = block(text, BOUGHT).ok_or(problem!(Lost, "The skills aren't in the save any more"))?;
    let line = value(text, bought.clone(), name, 'b');
    // A skill that was never bought has no line, so unlearning one takes its line out.
    if now != "true" {
        if let Some(at) = line {
            let start = text[..at.start].rfind('\n').map_or(0, |i| i + 1);
            let end = text[at.end..].find('\n').map_or(text.len(), |i| at.end + i + 1);
            text.replace_range(start..end, "");
        }
        return Ok(());
    }
    match line {
        Some(at) => text.replace_range(at, "yes"),
        None => {
            let end = if text[..bought.start].ends_with("\r\n") { "\r\n" } else { "\n" };
            text.insert_str(bought.end, &format!("  {name}:b=yes{end}"));
        }
    }
    if let Some(at) = block(text, LOCKED).and_then(|part| value(text, part, name, 'b')) {
        text.replace_range(at, "no");
    }
    Ok(())
}

fn post(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let mut text = String::from_utf8(std::mem::take(d)).map_err(|_| problem!(Encoding, "This save isn't plain text"))?;
    for (name, now) in changes {
        put(&mut text, name, now)?;
    }
    *d = text.into_bytes();
    Ok(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d).ok_or_else(|| problem!(Layout, "This save has a layout that is not known yet").into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let text = std::str::from_utf8(d).ok()?;
    let mut b = Builder::new(d);
    let number = |name: &str| text[value(text, head(text), name, 'i')?].parse::<i64>().ok();
    let souls = number(SOULS)?;
    if (0..=MOST_SOULS).contains(&souls) {
        b.count(&["Ayumi", tx("Souls")], souls, 0, MOST_SOULS, SOULS.into());
    } else {
        b.info(&["Ayumi", tx("Souls")], souls);
    }
    let bought = block(text, BOUGHT)?;
    for name in SKILLS {
        let has = value(text, bought.clone(), name, 'b').is_some_and(|at| &text[at] == "yes");
        b.choose_at(&["Skills", &super::uprops::spaced(name).replace('2', " 2"), "Learned"], has, name.into());
    }
    let done = block(text, "locationComplete").map_or(0, |part| text[part].matches(":b=yes").count());
    b.info(&["Ayumi", tx("Places finished")], done);
    Some(b.finish_with(KIND, Checksum::None, Some(post)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "disable_save:b=no\r\ndifficulty:i=1\r\nmoney:i=1200\r\n\r\nboughtSkills{\r\n  Shoot:b=yes\r\n}\r\n\r\nlockedSkills{\r\n  Shoot:b=no\r\n  Fireball:b=yes\r\n}\r\n\r\nstats{\r\n  money:i=5\r\n}\r\n";

    #[test]
    fn souls_and_skills_change_line_by_line() {
        assert!(looks(SAVE.as_bytes()));
        let mut doc = parse(SAVE.as_bytes()).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), SAVE.as_bytes());
        assert_eq!(doc.view["Skills"]["Shoot"]["Learned"], true);
        assert_eq!(doc.view["Skills"]["Fireball"]["Learned"], false);
        doc.set("/Ayumi/Souls", 90_000.into()).unwrap();
        doc.set("/Skills/Fireball/Learned", true.into()).unwrap();
        doc.set("/Skills/Shoot/Learned", false.into()).unwrap();
        assert!(doc.set("/Ayumi/Souls", (-1).into()).is_err());
        let out = String::from_utf8(doc.to_bytes().unwrap()).unwrap();
        let want = SAVE.replace("money:i=1200", "money:i=90000").replace("  Shoot:b=yes\r\n", "  Fireball:b=yes\r\n").replacen("  Fireball:b=yes\r\n}\r\n\r\nstats", "  Fireball:b=no\r\n}\r\n\r\nstats", 1);
        assert_eq!(out, want);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE", SAVE.as_bytes(), 30);
    }
}
