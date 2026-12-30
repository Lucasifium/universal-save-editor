//! FlatOut 4: Total Insanity's profile: "FOO ", the version, the options, the rest of the profile
//! and "FOO " again. Only the options have grown from version to version, so everything else is
//! at the same distance from the end of the file.
//!
//! What the places mean is known from the public notes of flatout4-save-editor.

use super::super::bytes::{le32_or_0, put32, u32_at};
use super::super::fields::{Builder, Checksum, Choices, Kind};
use super::ODD;
use crate::tree::TreeDoc;

const KIND: &str = "FlatOut 4 save";
const MARK: &[u8] = b"FOO ";
/// From the start of the statistics to the end of the file.
const PROFILE: usize = 20_644;
const VERSIONS: std::ops::RangeInclusive<u32> = 82..=95;
const OPTIONS: std::ops::Range<usize> = 700..1300;
const CREDITS: usize = 0x84C;
const REWARDS: usize = 0xA58;
const REWARD_SLOTS: usize = 150;
const CARS: usize = 0x1160;
const CAR_SLOTS: usize = 64;
const CAR: usize = 32;
/// The number of an empty place in the garage.
const NO_CAR: u32 = 39;
/// The points of all challenges together, then those of each one.
const SCORES: usize = 0x329C;
const CHALLENGES: usize = 128;
const CLASSES: [&str; 3] = ["Derby", "Classic", "All-Stars"];
const PARTS: [&str; 6] = ["Engine", "Gearbox", "Exhaust", "Nitro", "Wheels and brakes", "Chassis"];
/// Nine for each class.
const NAMES: [&str; 27] = [
    "Grosse Pointe", "Derby Cookie", "Fedora X7", "Shoven Doop", "Quarterback", "Gov'nor 500", "Preacher", "Anger M200", "Ice Machine",
    "Suburbia TJ", "Cookie", "Ol' Sweetheart", "Deep", "Alpha R477", "Scoundrel 'Zen'", "Blackwood Turbo", "Rage 72", "Parole 4000",
    "Big House '52", "Cookie Offroad", "Juggernaut 5", "Fin du Monde", "Bane RX", "Gremlin DS", "Coffin 46", "Frenzy", "Rocket Sorbet Van",
];
/// The events of each class and tier: C is a cup, T a time trial, S a survivor event.
const EVENTS: [[&str; 3]; 3] = [["C1 C2 T1 S2", "C1 C2 C3 T1 S2 S3", "C1 C2 C3 S1 T2 T3"], ["C1 C2 C3 S1 T2 S3", "C1 C2 C3 T1 S2 T3", "C1 C2 S1 T2"], ["C1 C2 S1 T2", "C1 C2 C3 S1 S2 T3", "C1 C2 C3 T1 S2 T3"]];

/// The game's hash of an event's name in capitals.
fn hash(name: &str) -> u32 {
    name.bytes().fold(0, |h: u32, c| h.wrapping_mul(0x0100_0193) ^ u32::from(c))
}

/// Every event: its number in the file, its class, tier, kind and which one of that kind it is.
fn events() -> Vec<(u32, &'static str, usize, &'static str, &'static str)> {
    let mut out = Vec::new();
    for (class, tiers) in CLASSES.into_iter().zip(EVENTS) {
        for (tier, list) in tiers.into_iter().enumerate() {
            for event in list.split(' ') {
                let (kind, number) = event.split_at(1);
                let (inside, shown, word) = match kind {
                    "C" => ("LEVEL", "Cup", "CUP"),
                    "T" => ("TIMETRIAL", "Time trial", "EVENT"),
                    _ => ("SURVIVOR", "Survivor", "EVENT"),
                };
                let name = format!("{}{inside}{tier}{word}{number}", class.replace('-', "").to_uppercase());
                out.push((hash(&name), class, tier + 1, shown, number));
            }
        }
    }
    out
}

fn profile(d: &[u8]) -> Option<usize> {
    let at = d.len().checked_sub(PROFILE).filter(|at| OPTIONS.contains(at))?;
    let whole = d.starts_with(MARK) && d.ends_with(MARK) && u32_at(d, 4).is_some_and(|v| VERSIONS.contains(&v));
    let garage = (0..CAR_SLOTS).all(|i| le32_or_0(d, at + CARS + i * CAR) <= NO_CAR && le32_or_0(d, at + CARS + i * CAR + 4) <= 6);
    (whole && garage).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    profile(d).is_some()
}

/// The points of all challenges together follow each one.
fn fix(d: &mut Vec<u8>, before: &[u8]) {
    let Some(at) = profile(d).map(|at| at + SCORES) else { return };
    let scores = at + 4..at + 4 + 4 * CHALLENGES;
    if d[scores.clone()] != before[scores.clone()] {
        let total: u64 = scores.step_by(4).map(|at| u64::from(le32_or_0(d, at))).sum();
        put32(d, at, total.min(i32::MAX as u64) as u32);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = profile(d).ok_or(ODD)?;
    let mut b = Builder::new(d);
    b.ranged(&["Career", "Credits"], at + CREDITS, Kind::I32, 0, i32::MAX.into());
    let medals = ["Bronze", "Silver", "Gold", "None"];
    for (place, (id, class, tier, name, number)) in events().into_iter().enumerate() {
        let Some(slot) = (0..REWARD_SLOTS).map(|i| at + REWARDS + 12 * i).find(|slot| le32_or_0(d, *slot) == id) else { continue };
        let row = format!("{:02}", place + 1);
        b.info(&["Events", &row, "Class"], class);
        b.info(&["Events", &row, "Tier"], tier);
        b.info(&["Events", &row, "Event"], name);
        b.info(&["Events", &row, "Number"], number);
        b.named(&["Events", &row, "Medal"], slot + 4, Kind::U32, &medals);
    }
    let list = |names: &[&str], first: u32| Choices::new(&names.iter().zip(0u32..).map(|(n, i)| (n.to_string(), first.wrapping_add(i).into())).collect::<Vec<_>>());
    let states = list(&["Locked", "New", "Unlocked", "Owned"], 0);
    // A part not bought yet is -1. Each class has one level more than the one before it.
    let levels = [4, 5, 6].map(|many| list(&["None", "1", "2", "3", "4", "5"][..many], u32::MAX));
    for (id, name) in NAMES.into_iter().enumerate() {
        let Some(slot) = (0..CAR_SLOTS).map(|i| at + CARS + i * CAR).find(|slot| le32_or_0(d, *slot) as usize == id) else { continue };
        let row = format!("{:02}", id + 1);
        b.info(&["Cars", &row, "Car"], name);
        b.info(&["Cars", &row, "Class"], CLASSES[id / 9]);
        b.pick_from(&["Cars", &row, "Status"], slot + 4, Kind::U32, &states);
        for (part, what) in PARTS.into_iter().enumerate() {
            b.pick_from(&["Cars", &row, what], slot + 8 + 4 * part, Kind::U32, &levels[id / 9]);
        }
    }
    b.info(&["Career", "Total challenge score"], le32_or_0(d, at + SCORES));
    // Without points a challenge hasn't been done.
    for i in 0..CHALLENGES {
        let place = at + SCORES + 4 + 4 * i;
        if le32_or_0(d, place) != 0 {
            let row = (i + 1).to_string();
            let path = ["Challenges", &row, "Best score"];
            b.ranged(&path, place, Kind::I32, 1, i32::MAX.into());
            b.moves(&path);
        }
    }
    Ok(b.finish(KIND, Checksum::Against(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_save() -> Vec<u8> {
        let at = 780;
        let mut d = vec![0; at + PROFILE];
        d[..4].copy_from_slice(MARK);
        let end = d.len() - 4;
        d[end..].copy_from_slice(MARK);
        put32(&mut d, 4, 82);
        put32(&mut d, at + CREDITS, 5000);
        for (i, (id, medal)) in [(0x02B8_3CE9, 3), (0xECF2_B477, 1)].into_iter().enumerate() {
            put32(&mut d, at + REWARDS + 12 * i, id);
            put32(&mut d, at + REWARDS + 12 * i + 4, medal);
        }
        for i in 0..CAR_SLOTS {
            let car = [[9, 3, 3, 0, 1, 2, u32::MAX, 0], [NO_CAR, 6, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX]][i.min(1)];
            for (k, v) in car.into_iter().enumerate() {
                put32(&mut d, at + CARS + i * CAR + 4 * k, v);
            }
        }
        for (i, v) in [300, 100, 200].into_iter().enumerate() {
            put32(&mut d, at + SCORES + 4 * i, v);
        }
        d
    }

    #[test]
    fn career_cars_and_challenges_change() {
        let d = a_save();
        assert!(looks(&d) && !looks(&d[..d.len() - 4]));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Events"].as_object().unwrap().len(), 2);
        assert_eq!(doc.view["Cars"]["10"]["Car"], "Suburbia TJ");
        assert_eq!(doc.view["Cars"]["10"]["Engine"], "4");
        assert_eq!(doc.view["Cars"]["10"]["Wheels and brakes"], "None");
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Challenges/2/Best score", 900.into()).unwrap();
        doc.set("/Cars/10/Wheels and brakes", "1".into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Career"]["Total challenge score"], 1000);
        assert_eq!(again.view["Cars"]["10"]["Wheels and brakes"], "1");
        crate::edit_fuzz::edits_hold(KIND, &d, 30);
    }
}
