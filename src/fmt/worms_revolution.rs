//! Worms Revolution `MainData.dat`: a text of names and values in braces at the start of a file
//! of 5 MB. The rest is zeros but for the last four bytes, which say how long the text is.

use super::fields::{unique, OPEN};
use super::pharaoh::u32_at;
use super::text_values::{between, TextValues};
use crate::tree::TreeDoc;

pub const KIND: &str = "Worms Revolution save";
const HEAD: &[u8] = b"MainFile =";
/// The game always writes 5 MB. This leaves room for other versions.
const MOST: usize = 64 << 20;
const MOST_WORMS: usize = 64;
const MOST_COUNT: i64 = OPEN;
const COUNTS: [(&str, &str); 9] = [
    ("Kills", "Kills"), ("Deaths", "Deaths"), ("EnemiesDrowned", "Enemies drowned"), ("DamageDealtToEnemies", "Damage dealt"),
    ("HighestTurnDamage", "Most damage in a turn"), ("Wins", "Wins"), ("Losses", "Losses"), ("ShotsFired", "Shots fired"), ("CratesCollected", "Crates collected"),
];

/// The text without the zeros behind it.
fn text(d: &[u8]) -> Option<&[u8]> {
    let end = d.len().checked_sub(4)?;
    let long = u32_at(d, end)? as usize;
    (d.len() <= MOST && d.starts_with(HEAD) && long <= end && d[long..end].iter().all(|b| *b == 0)).then(|| &d[..long])
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && text(d).is_some()
}

fn put_back(file: &[u8], new: &[u8]) -> Vec<u8> {
    let end = file.len() - 4;
    if new.len() > end {
        return vec![];
    }
    let mut out = new.to_vec();
    out.resize(end, 0);
    out.extend((new.len() as u32).to_le_bytes());
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let s = text(d).ok_or(problem!(Damaged, "This Worms Revolution save is damaged"))?;
    let get = |own: &[u8], from: usize, name: &str| between(own, from, &format!(" {name} = "), b';');
    let earned = get(s, 0, "CreditsEarned").ok_or(problem!(Missing, "This Worms Revolution save has no team in it"))?;
    let spent = get(s, earned.end, "CreditsSpent");

    let mut t = TextValues::new(s);
    t.inside(d, put_back);
    t.whole(&["Team", "Credits earned"], Some(earned), 0, MOST_COUNT);
    t.whole(&["Team", "Credits spent"], spent, 0, MOST_COUNT);

    const WORM: &[u8] = b" WormTitle = \"";
    let starts: Vec<usize> = memchr::memmem::find_iter(s, WORM).collect();
    let (mut seen, mut names) = (vec![], vec![]);
    for (i, &at) in starts.iter().enumerate() {
        let own = &s[..starts.get(i + 1).copied().unwrap_or(s.len())];
        // The other worms in the file are only names in a list of teams.
        let Some(class) = get(own, at, "TweakRef").map(|r| String::from_utf8_lossy(&s[r]).trim_matches('"').to_string()) else { continue };
        let kind = class.trim_end_matches(|c: char| c.is_ascii_digit());
        if names.contains(&class) || !["Soldier", "Scout", "Heavy", "Scientist"].contains(&kind) || names.len() == MOST_WORMS {
            continue;
        }
        let Some(title) = between(own, at, " WormTitle = \"", b'"').filter(|r| r.len() <= 64) else { continue };
        let name = String::from_utf8_lossy(&s[title]).trim().replace('/', "-");
        let name = unique(&mut seen, if name.is_empty() { &class } else { &name });
        t.show(&["Worms", &name, "Class"], kind);
        for (field, label) in COUNTS {
            t.whole(&["Worms", &name, label], get(own, at, field), 0, MOST_COUNT);
        }
        names.push(class);
    }
    Ok(t.finish(KIND))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let worm = |title: &str, class: &str| {
            let counts: String = COUNTS.iter().enumerate().map(|(i, (field, _))| format!("                {field} = {i};\r\n")).collect();
            format!("            Worm =\r\n            {{\r\n                WormTitle = \"{title}\";\r\n                TweakRef = \"{class}\";\r\n{counts}            }}\r\n")
        };
        let s = format!(
            "MainFile =\r\n{{\r\n    VersionName = \"titanium\";\r\n    MainData =\r\n    {{\r\n        Name = \" \";\r\n        CreditsEarned = 1920;\r\n        CreditsSpent = 0;\r\n{}{}{}        WormTitle = \"Boggy\";\r\n        WormClass = \"Scout\";\r\n    }}\r\n}}\r\n",
            worm(" Anna", "Soldier01"), worm("Борис", "Scout02"), worm("", "Heavy03")
        );
        let mut out = s.clone().into_bytes();
        out.resize(8192, 0);
        out.extend((s.len() as u32).to_le_bytes());
        out
    }

    #[test]
    fn credits_and_worms_open_and_save() {
        let d = sample();
        assert!(looks(&d) && !looks(&d[..d.len() - 1]));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Team"]["Credits earned"], 1920);
        assert_eq!(t.view["Worms"].as_object().unwrap().len(), 3);
        assert_eq!(t.view["Worms"]["Anna"]["Class"], "Soldier");
        assert_eq!(t.view["Worms"]["Heavy03"]["Wins"], 5);
        t.set("/Team/Credits earned", 250_000.into()).unwrap();
        t.set("/Worms/Борис/Kills", 12.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let t = parse(&out).unwrap();
        assert_eq!(t.view["Team"]["Credits earned"], 250_000);
        assert_eq!(t.view["Worms"]["Борис"]["Kills"], 12);
    }

    #[test]
    fn a_text_that_outgrows_the_file_is_refused() {
        let d = sample();
        let n = text(&d).unwrap().len();
        let mut full = d[..n].to_vec();
        full.extend((n as u32).to_le_bytes());
        let mut t = parse(&full).unwrap();
        t.set("/Team/Credits earned", 999_999.into()).unwrap();
        assert!(t.to_bytes().is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 10);
    }
}
