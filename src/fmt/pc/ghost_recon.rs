//! Campaigns of the first Ghost Recon, Desert Siege and Island Thunder (`*.csf_bin`) and of The
//! Sum of All Fears (`*.csf`), made with the same engine. The file holds the squad as it stood
//! before every mission, one list of soldiers after the other; the last one counts.

use super::super::bytes::{size_at, u32_at};
use super::super::fields::{unique, Builder, Checksum, Kind};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const SKILLS: [&str; 4] = [tx("Weapon"), tx("Stealth"), tx("Stamina"), tx("Leadership")];
const MOST_SKILL: u32 = 8;
/// A soldier with all skills at the top has used this many.
const MOST_POINTS: i64 = 28;
const FILE: &str = ".atr";
/// Where in the file the campaign's own file is named, at the latest.
const HEAD: usize = 200;

struct Soldier<'a> {
    file: &'a str,
    /// Empty in The Sum of All Fears.
    name: &'a str,
    skills: usize,
}

/// Text with its length first, the zero at the end counted, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = (at + 4).checked_add(size_at(d, at).filter(|n| (2..=64).contains(n))?)?;
    let text = std::str::from_utf8(d.get(at + 4..end)?).ok()?.strip_suffix('\0')?;
    (!text.contains(char::is_control)).then_some((text, end))
}

fn kind(d: &[u8]) -> Option<&'static str> {
    let head = d.get(..HEAD)?.to_ascii_lowercase();
    let has = |s: &str| memchr::memmem::find(&head, s.as_bytes()).is_some();
    has("\\mission\\campaign.xml\0").then_some(())?;
    if d.starts_with(&[1, 1, 1, 0]) {
        return Some("The Sum of All Fears campaign");
    }
    matches!(d.get(..4)?, [5..=8, 0, 0, 0]).then_some(())?;
    match () {
        () if has("\\mods\\mp1\\") => Some("Desert Siege campaign"),
        () if has("\\mods\\mp2\\") => Some("Island Thunder campaign"),
        () if has("\\mods\\origmiss\\") => Some("Ghost Recon campaign"),
        () => None,
    }
}

/// The last list of soldiers, and how many lists there are.
fn squad(d: &[u8]) -> (Vec<Soldier<'_>>, usize) {
    let mut last: Vec<Soldier> = vec![];
    let mut lists = 0;
    for end in memchr::memmem::find_iter(d, b".atr\0") {
        // The length in front of the name finds its start.
        let Some((file, at)) = (3..=60).find_map(|n| (end + 1).checked_sub(n).and_then(|from| text(d, from.checked_sub(4)?)).filter(|t| t.1 == end + 5)) else { continue };
        let (name, skills) = match text(d, at) {
            Some((name, past)) => (name, past),
            None => ("", at),
        };
        if name.ends_with(FILE) || !(0..4).all(|i| matches!(u32_at(d, skills + 4 * i), Some(1..=MOST_SKILL))) {
            continue;
        }
        if last.is_empty() || last.iter().any(|s| s.file == file) {
            last.clear();
            lists += 1;
        }
        last.push(Soldier { file, name, skills });
    }
    (last, lists)
}

pub fn looks(d: &[u8]) -> bool {
    kind(d).is_some() && !squad(d).0.is_empty()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let kind = kind(d).ok_or(ODD)?;
    let (squad, lists) = squad(d);
    let mut b = Builder::new(d);
    b.info(&["Campaign", tx("Missions begun")], lists);
    b.info(&["Campaign", tx("Soldiers")], squad.len());
    let mut seen = vec![];
    for s in &squad {
        let who = unique(&mut seen, if s.name.is_empty() { s.file.trim_end_matches(FILE) } else { s.name });
        for (i, skill) in SKILLS.into_iter().enumerate() {
            b.ranged(&["Soldiers", &who, skill], s.skills + 4 * i, Kind::U32, 1, MOST_SKILL.into());
        }
        let points = s.skills + 16;
        if let Some(now) = u32_at(d, points).filter(|n| *n < 1000 && !s.name.is_empty()) {
            b.ranged(&["Soldiers", &who, tx("Combat points")], points, Kind::U32, 0, MOST_POINTS.max(now.into()));
        }
    }
    (!b.is_empty()).then_some(()).ok_or(ODD)?;
    Ok(b.finish(kind, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(fears: bool, folder: &str) -> Vec<u8> {
        let text = |s: &str| [&(s.len() as u32 + 1).to_le_bytes(), s.as_bytes(), b"\0"].concat();
        let ints = |v: &[u32]| v.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
        let mut d = if fears { vec![1, 1, 1, 0, 1, 0, 0, 0] } else { vec![7, 0, 0, 0] };
        d.extend([text("Desert"), text(&format!("d:\\Ghost Recon\\Mods\\{folder}\\Mission\\campaign.xml")), ints(&[1, 6, 7, 8, 1])].concat());
        for mission in 0..2 {
            for (file, name, skill) in [("rifleman-19.atr", "Matthias Fitch", 2), ("sniper-34.atr", "Ed Long", 1)] {
                d.extend(text(file));
                if !fears {
                    d.extend(text(name));
                }
                d.extend(ints(&[skill, 1, 2, 1, if fears { 0 } else { 4 + mission }, 0, 0, 0]));
                d.extend([0; 67]);
            }
            for file in ["rifleman-19.atr", "sniper-34.atr"] {
                d.extend(text(file));
            }
            d.extend(ints(&[1]));
        }
        d
    }

    #[test]
    fn soldiers_change() {
        for (fears, folder, kind) in
            [(false, "Mp1", "Desert Siege campaign"), (false, "Mp2", "Island Thunder campaign"), (false, "OrigMiss", "Ghost Recon campaign"), (true, "Origmiss", "The Sum of All Fears campaign")]
        {
            let d = sample(fears, folder);
            assert!(looks(&d), "{kind}");
            let mut doc = parse(&d).unwrap();
            assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (kind, d.clone()));
            assert_eq!(doc.view["Campaign"], serde_json::json!({ "Missions begun": 2, "Soldiers": 2 }));
            let who = if fears { "sniper-34" } else { "Ed Long" };
            assert_eq!(doc.view["Soldiers"][who]["Combat points"], if fears { serde_json::Value::Null } else { 5.into() });
            doc.set(&format!("/Soldiers/{who}/Stealth"), 8.into()).unwrap();
            assert!(doc.set(&format!("/Soldiers/{who}/Weapon"), 9.into()).is_err());
            let out = doc.to_bytes().unwrap();
            assert_eq!(parse(&out).unwrap().view, doc.view);
            let changed: Vec<_> = (0..d.len()).filter(|i| out[*i] != d[*i]).collect();
            assert!(changed.len() == 1 && changed[0] > d.len() / 2);
            for n in 0..d.len() {
                looks(&d[..n]);
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        for fears in [false, true] {
            crate::edit_fuzz::edits_hold("desert.csf_bin", &sample(fears, "Mp1"), 30);
        }
    }
}
