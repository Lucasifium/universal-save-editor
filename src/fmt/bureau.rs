//! The Bureau: XCOM Declassified saves (`XSave…`): Unreal Engine 3 campaign data, a CRC-32 in the
//! header and the squad twice, as it is now and as it was when the mission began.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "The Bureau: XCOM Declassified save";
const VERSION: u32 = 12;
/// The CRC-32 of the whole file with these four bytes zeroed.
const SUM: usize = 4;
/// The name of the mission, as text.
const PLACE: usize = 16;
const PERK: &[u8] = b"CampaignPerks.";
/// Hangar 6 R&D has perks of its own.
const DLC: &[u8] = b"D3_";
/// The longest an agent's record can be between the name and the perks.
const RECORD: usize = 400;
const MOST_PERKS: u32 = 64;
/// In both lists together: a squad has about a dozen.
const MOST_AGENTS: usize = 200;
const MOST_EXPERIENCE: i64 = 99_999;
const MOST: i64 = 999_999;

/// The first perk of each class (`D3_` in Hangar 6 R&D).
const CLASSES: [(&str, &str); 10] = [
    ("SquadLeader", tx("Field commander")),
    ("SquadLeader_DaSilva", tx("Field commander")),
    ("D3_Commando", tx("Commando")),
    ("D3_Engineer", tx("Engineer")),
    ("D3_Recon", tx("Recon")),
    ("D3_Support", tx("Support")),
    ("Commando", tx("Commando")),
    ("Engineer", tx("Engineer")),
    ("Recon", tx("Recon")),
    ("Support", tx("Support")),
];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    u32_at(d, at).map(|v| v as i32)
}

/// An Unreal string: its length with the closing zero, negative for UTF-16.
fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = i32_at(d, at)?;
    let from = at + 4;
    match n {
        0 => Some((String::new(), from)),
        1..=200 => {
            let (zero, letters) = d.get(from..from + n as usize)?.split_last()?;
            let good = *zero == 0 && letters.iter().all(|b| (b' '..=b'~').contains(b));
            good.then(|| (String::from_utf8_lossy(letters).into_owned(), from + n as usize))
        }
        -100..=-1 => {
            let raw = d.get(from..from + 2 * n.unsigned_abs() as usize)?;
            let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let (zero, letters) = units.split_last()?;
            let name = String::from_utf16(letters).ok()?;
            (*zero == 0 && !name.chars().any(char::is_control)).then_some((name, from + raw.len()))
        }
        _ => None,
    }
}

#[derive(Debug, PartialEq)]
struct Agent {
    /// The numbers of the first name, last name and nickname, or the names typed in.
    who: ([i32; 3], String),
    class: &'static str,
    experience: usize,
}

impl Agent {
    const LEVEL: usize = 4;
    /// In the mission under way.
    const KILLS_NOW: usize = 12;
    const KILLS: usize = 28;
}

/// The record that starts at `at` and whose perk list starts at `perks`.
fn agent(d: &[u8], at: usize, perks: usize, class: &'static str) -> Option<Agent> {
    let (first, last) = (i32_at(d, at)?, i32_at(d, at + 4)?);
    if !(-1..1000).contains(&first) || !(-1..1000).contains(&last) {
        return None;
    }
    let mut p = at + 8;
    let mut typed = String::new();
    if (first, last) == (-1, -1) {
        let (a, next) = text(d, p)?;
        let (b, next) = text(d, next)?;
        typed = format!("{a} {b}").trim().to_string();
        p = next;
    }
    let nickname = i32_at(d, p)?;
    let experience = p + 4;
    let level = i32_at(d, experience + Agent::LEVEL)?;
    let numbers = [0, 8, Agent::KILLS_NOW, Agent::KILLS];
    if !(-1..1000).contains(&nickname) || !(1..=10).contains(&level) || numbers.iter().any(|n| !i32_at(d, experience + n).is_some_and(|v| (0..=MOST as i32).contains(&v))) {
        return None;
    }
    let (_, p) = text(d, experience + 32)?;
    // Neither is known, but both keep to these in every agent.
    let flags = u32_at(d, experience + 16)? == 1 && u32_at(d, experience + 20)? <= 1 && u32_at(d, experience + 24)? == 0;
    if !flags || u32_at(d, p)? > 1 {
        return None;
    }
    let (_, p) = text(d, p + 4)?;
    // Whether a new perk can be chosen comes last.
    let whole = u32_at(d, p)? == 0 && u32_at(d, p + 4)? <= 1 && p + 8 == perks;
    whole.then_some(Agent { who: ([first, last, nickname], typed), class, experience })
}

/// Every agent, found by the perk list that each record holds. `None` where one doesn't read.
fn agents(d: &[u8]) -> Option<Vec<Agent>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(n) = d.get(from..)?.windows(PERK.len()).position(|w| w == PERK) {
        let at = from + n;
        from = at + PERK.len();
        let name = &d[from..];
        let Some((_, class)) = CLASSES.iter().find(|(key, _)| {
            name.strip_prefix(key.as_bytes()).is_some_and(|rest| rest.starts_with(b"_Milestone_01\0") || rest.starts_with(b"__Root\0"))
        }) else {
            continue;
        };
        // Only the first perk of a list has the number of perks before its length.
        let package = if d[..at].ends_with(DLC) { DLC.len() } else { 0 };
        let Some(perks) = at.checked_sub(8 + package) else { continue };
        if !(1..=MOST_PERKS).contains(&u32_at(d, perks)?) {
            continue;
        }
        let mut reads = (perks.saturating_sub(RECORD)..perks.saturating_sub(48)).filter_map(|p| agent(d, p, perks, class));
        let one = reads.next()?;
        if reads.next().is_some() {
            return None;
        }
        if found.len() == MOST_AGENTS {
            return None;
        }
        found.push(one);
    }
    Some(found)
}

/// The squad as it is now, each with the place of the experience in the second list, where the
/// recruits can be others.
fn squad(d: &[u8]) -> Option<Vec<(Agent, Option<usize>)>> {
    let mut now = agents(d)?;
    if now.is_empty() || now.len() % 2 != 0 {
        return None;
    }
    let then = now.split_off(now.len() / 2);
    let before = |a: &Agent| {
        let mut same = then.iter().filter(|b| b.who == a.who && b.class == a.class);
        same.next().filter(|_| same.next().is_none()).map(|b| b.experience)
    };
    Some(now.into_iter().map(|a| (before(&a), a)).map(|(b, a)| (a, b)).collect())
}

fn sum(d: &[u8]) -> u32 {
    let mut whole = d.to_vec();
    whole[SUM..SUM + 4].fill(0);
    super::crc32_bzip2(&whole)
}

fn resum(d: &mut Vec<u8>) {
    let sum = sum(d);
    d[SUM..SUM + 4].copy_from_slice(&sum.to_le_bytes());
}

fn header(d: &[u8]) -> bool {
    d.len() > 0x400 && u32_at(d, 0) == Some(VERSION) && text(d, PLACE).is_some_and(|(place, _)| !place.is_empty())
}

pub fn looks(d: &[u8]) -> bool {
    header(d) && u32_at(d, SUM) == Some(sum(d)) && squad(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !header(d) || u32_at(d, SUM) != Some(sum(d)) {
        return Err("Not a complete The Bureau: XCOM Declassified save.".into());
    }
    let squad = squad(d).ok_or("The agents of this save can't be read.")?;
    let mut b = Builder::new(d);
    for (i, (agent, then)) in squad.iter().enumerate() {
        let (typed, class) = (agent.who.1.as_str(), agent.class);
        let row = (i + 1).to_string();
        let at = agent.experience;
        // Names the game made up are only numbers here.
        b.info(&["Agents", &row, "Name"], if typed.is_empty() { class } else { typed });
        b.info(&["Agents", &row, "Class"], class);
        b.info(&["Agents", &row, "Level"], i32_at(d, at + Agent::LEVEL).unwrap_or(0));
        for (key, field, most) in [("Experience", 0, MOST_EXPERIENCE), ("Kills", Agent::KILLS, MOST)] {
            let path = ["Agents", row.as_str(), key];
            b.ranged(&path, at + field, Kind::I32, 0, most);
            if let Some(then) = then {
                b.mirror(&path, then + field);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(resum)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, numbers: &[i32]) {
        numbers.iter().for_each(|v| d.extend(v.to_le_bytes()));
    }

    fn put_text(d: &mut Vec<u8>, s: &str) {
        put(d, &[s.len() as i32 + 1]);
        d.extend(s.as_bytes());
        d.push(0);
    }

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        put(&mut d, &[12, 0, 0, 2_177_831]);
        put_text(&mut d, "University");
        d.extend([0; 900]);
        for experience in [4_650, 990] {
            put_text(&mut d, "CampaignAgents.FAPChar_Faulke");
            for (names, class) in [([1, 1, -1], "SquadLeader_Milestone_01"), ([-1, -1, 3], "Recon__Root"), ([117, 7, 8], "Support_Milestone_01")] {
                put(&mut d, &[2, 2, 0, -1, 0, 2, 0]);
                put(&mut d, &names[..2]);
                if names[0] == -1 {
                    for name in ["Ann", "Lee"] {
                        put(&mut d, &[-(name.len() as i32) - 1]);
                        name.encode_utf16().chain([0]).for_each(|u| d.extend(u.to_le_bytes()));
                    }
                }
                put(&mut d, &[names[2], experience, 2, 990, 6, 1, 0, 0, 84]);
                put_text(&mut d, "PlasmaFire");
                put(&mut d, &[0]);
                put_text(&mut d, "SpaceSuit");
                put(&mut d, &[0, 0, 2]);
                put_text(&mut d, &format!("CampaignPerks.{class}"));
                put_text(&mut d, "CampaignPerks.Support_2");
                put(&mut d, &[0; 9]);
            }
        }
        d.extend([0; 64]);
        resum(&mut d);
        d
    }

    #[test]
    fn both_lists_and_the_checksum_follow_an_edit() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Agents"]["1"]["Experience"], 4_650);
        assert_eq!(doc.view["Agents"]["2"]["Name"], "Ann Lee");
        assert_eq!(doc.view["Agents"]["3"]["Kills"], 84);
        doc.set("/Agents/2/Experience", json!(12_000)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks(&out));
        for (agent, then) in [&squad(&out).unwrap()[1]] {
            assert_eq!((i32_at(&out, agent.experience), i32_at(&out, then.unwrap())), (Some(12_000), Some(12_000)));
        }
        assert!(crate::fmt::parse_binary(&out).unwrap().view["Agents"]["3"]["Experience"] == 4_650);
    }

    #[test]
    fn a_wrong_checksum_or_a_missing_agent_is_refused() {
        let mut d = sample();
        d[40] ^= 1;
        assert!(!looks(&d) && parse(&d).is_err());
        let mut d = sample();
        let list = squad(&d).unwrap()[2].1.unwrap();
        d[list + Agent::LEVEL] = 99;
        resum(&mut d);
        assert!(!looks(&d) && parse(&d).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("XSaveCUniversity_0", &sample(), 20);
    }
}
