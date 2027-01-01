//! Gabriel Knight 3: Blood of the Sacred, Blood of the Damned, `<name>.gk3`: a header with the
//! size of the file, the save's name, place, time and score, a PNG picture, and one zlib stream.
//! Inside, the engine's objects follow each other without any sizes. Texts have their length in
//! front and a zero behind. Three lists are read, each found by its first entry: the events that
//! give points (behind the score), the story's numbers, and who has each item.

use super::super::bytes::{i32_at, put32, size_at, u32_at};
use super::super::fields::{Builder, Checksum, Kind};
use super::super::zlib::{unzlib_up_to, zlib};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::sync::Arc;

const KIND: &str = "Gabriel Knight 3 save";
const MAGIC: &[u8] = b"GK3!Save";
/// Where the header has the size of the file.
const SIZE: usize = 51;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_END: &[u8] = b"IEND\xAE\x42\x60\x82";
const MOST: usize = 32 << 20;
/// All the points there are, which the save has next to the score.
const MOST_SCORE: u32 = 965;

const FIRST_EVENT: &[u8] = b"\x0f\0\0\0e_110a_r25_tape\0";
const FIRST_NUMBER: &[u8] = b"\x15\0\0\0MoselyOnCandyPath102p\0";
const FIRST_ITEM: &str = "ABBE_FINGERPRINT";

const PLACES: [(&str, &str); 5] =
    [("NotPlaced", tx("Not found")), ("GabeHas", "Gabriel"), ("GraceHas", "Grace"), ("BothHave", tx("Both")), ("Used", "Used")];

/// Where the picture and the packed part start.
fn parts(d: &[u8]) -> Option<(usize, usize)> {
    let png = memchr::memmem::find(d.get(..4096.min(d.len()))?, PNG).filter(|at| *at >= SIZE + 20)?;
    Some((png, png + memchr::memmem::find(&d[png..], PNG_END)? + PNG_END.len()))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && size_at(d, SIZE) == Some(d.len()) && parts(d).is_some()
}

/// A text, and where the next thing starts.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = (at + 4).checked_add(size_at(d, at)?)?;
    (*d.get(end)? == 0).then(|| std::str::from_utf8(&d[at + 4..end]).ok()).flatten().map(|t| (t, end + 1))
}

/// The score, just in front of the list of events.
fn score(d: &[u8]) -> Option<usize> {
    let at = memchr::memmem::find(d, FIRST_EVENT)?.checked_sub(12)?;
    (u32_at(d, at)? == MOST_SCORE).then_some(at + 4)
}

/// Every item: its name, where its owner is written and where that ends.
fn items(d: &[u8]) -> Option<Vec<(&str, usize, usize)>> {
    let first = [&(FIRST_ITEM.len() as u32).to_le_bytes(), FIRST_ITEM.as_bytes(), &[0]].concat();
    memchr::memmem::find_iter(d, &first).find_map(|mut at| {
        let count = size_at(d, at.checked_sub(4)?)?;
        let mut all = vec![];
        for _ in 0..count.min(1000) {
            let (name, owner) = text(d, at)?;
            let (now, next) = text(d, owner)?;
            PLACES.iter().find(|p| p.0 == now)?;
            all.push((name, owner, next));
            at = next;
        }
        Some(all)
    })
}

/// `BLACK_MARKER` as `Black marker`.
fn plain(name: &str) -> String {
    let words: Vec<String> = name
        .split('_')
        .map(|w| if matches!(w, "LSR" | "NYT" | "ID" | "HBHG" | "MS3I" | "I") { w.to_string() } else { w.to_lowercase() })
        .collect();
    let all = words.join(" ");
    let mut letters = all.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The places of the events, by the start of their names.
const ROOMS: &[(&str, &str)] = &[
    ("lby", "Lobby"), ("din", "Dining room"), ("hal", "Hallway"), ("kit", "Kitchen"),
    ("cem", "Cemetery"), ("chu", "Church"), ("mag", "Tour Magdala"), ("mop", "Moped rental"),
];

fn place(code: &str) -> String {
    match (ROOMS.iter().find(|r| r.0 == code), code.strip_prefix('r').map(str::parse::<u8>)) {
        (Some((_, name)), _) => name.to_string(),
        // `r25`, but not `rc1`.
        (_, Some(Ok(number))) => format!("Room {number}"),
        _ => code.to_uppercase(),
    }
}

/// `102p` as `Day 1, 2 PM`.
fn hour(block: &str) -> Option<String> {
    let day = block.get(..1)?.parse::<u8>().ok()?;
    let hour = block.get(1..3)?.parse::<u8>().ok()?;
    let half = if block.get(3..)? == "a" { "AM" } else { "PM" };
    Some(format!("Day {day}, {hour} {half}"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (_, packed) = parts(d).ok_or(problem!(OtherFile, "not a Gabriel Knight 3 save"))?;
    let inner = unzlib_up_to(&d[packed..], MOST).ok_or(problem!(CutOff))?;
    let i = &inner[..];
    let score = score(i).ok_or(problem!(Missing, "the score was not found in this save"))?;
    let mut b = Builder::new(i);
    b.ranged(&["Score"], score, Kind::U32, 0, MOST_SCORE.into());

    for (name, owner, _) in items(i).ok_or(problem!(Missing, "the inventory was not found in this save"))? {
        let now = text(i, owner).and_then(|(now, _)| PLACES.iter().position(|p| p.0 == now)).unwrap_or(0);
        b.option_at(&["Inventory", &plain(name), "Who has it"], PLACES.iter().map(|p| p.1.into()).collect(), now, name.into());
    }

    let mut at = score + 8;
    for _ in 0..size_at(i, score + 4).unwrap_or(0).min(1000) {
        let Some((name, done)) = text(i, at) else { break };
        // `e_102p_mop_get_keys` has the hour it can happen in, `e_sidney_...` where it happens.
        let (block, what) = name.strip_prefix("e_").and_then(|n| n.split_once('_')).unwrap_or(("other", name));
        let label = match hour(block) {
            // Rooms have three letters or digits.
            Some(when) => match what.split_once('_').filter(|w| w.0.len() == 3) {
                Some((room, what)) => format!("{when}, {}: {}", place(room), plain(what)),
                None => format!("{when}: {}", plain(what)),
            },
            None => format!("{}: {}", plain(block), plain(what)),
        };
        b.tick(&["Points", &label, "Received"], done, Kind::U8, 0);
        at = done + 1;
    }

    if let Some(first) = memchr::memmem::find(i, FIRST_NUMBER) {
        let mut at = first;
        for _ in 0..first.checked_sub(4).and_then(|n| size_at(i, n)).unwrap_or(0).min(1000) {
            let Some((name, value)) = text(i, at).filter(|t| i32_at(i, t.1).is_some()) else { break };
            b.field(&["Story", name], value, Kind::I32);
            at = value + 4;
        }
    }
    b.inside(d, put_back);
    Ok(b.finish_with(KIND, Checksum::None, Some(hand_over)))
}

fn hand_over(d: &mut Vec<u8>, picks: &[(Arc<str>, String)]) -> Result<(), String> {
    for (item, who) in picks {
        let who = PLACES.iter().find(|p| p.1 == who).ok_or(problem!(NoPlayer, "nobody has this name"))?.0;
        let (from, to) = items(d)
            .and_then(|all| all.into_iter().find(|i| i.0 == &**item).map(|i| (i.1, i.2)))
            .ok_or("this item is not in the save")?;
        d.splice(from..to, [&(who.len() as u32).to_le_bytes(), who.as_bytes(), &[0]].concat());
    }
    Ok(())
}

/// Packs the edited part again. The header has the score too, for the list of saves, and the
/// size of the file.
fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let Some((png, packed)) = parts(outer) else { return outer.to_vec() };
    let mut out = [&outer[..packed], &zlib(inner, 6)].concat();
    let shown = png - 16;
    if let Some(now) = score(inner).and_then(|at| u32_at(inner, at)) {
        if u32_at(outer, shown + 4) == Some(MOST_SCORE) {
            put32(&mut out, shown, now);
        }
    }
    let size = out.len() as u32;
    put32(&mut out, SIZE, size);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let t = |s: &str| [&(s.len() as u32).to_le_bytes(), s.as_bytes(), &[0]].concat();
        let n = |n: u32| n.to_le_bytes().to_vec();
        let inner = [
            t("ABBE_FINGERPRINT"), n(21331),
            n(MOST_SCORE), n(101), n(2), t("e_110a_r25_tape"), vec![1], t("e_202a_te1_get_sword"), vec![0],
            n(2), t("MoselyOnCandyPath102p"), n(5), t("BikeLocation"), n(0),
            n(3), t("ABBE_FINGERPRINT"), t("NotPlaced"), t("FAKE_ID_NYT_REP"), t("Used"), t("WALLET"), t("GabeHas"),
            vec![7; 40],
        ]
        .concat();
        let mut d = [MAGIC, &[0; 47], b"PC1200", &n(101), &n(MOST_SCORE), &n(1), &n(24), PNG, &[1; 8], PNG_END, &zlib(&inner, 6)].concat();
        let size = d.len() as u32;
        put32(&mut d, SIZE, size);
        d
    }

    #[test]
    fn score_items_and_events_change() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Points"]["Day 1, 10 AM, Room 25: Tape"]["Received"], true);
        assert_eq!(t.view["Story"]["MoselyOnCandyPath102p"], 5);
        assert_eq!(t.view["Inventory"]["Fake ID NYT rep"]["Who has it"], "Used");
        t.set("/Score", 965.into()).unwrap();
        assert!(t.set("/Score", 966.into()).is_err());
        t.set("/Points/Day 2, 2 AM, TE1: Get sword/Received", true.into()).unwrap();
        t.set("/Inventory/Abbe fingerprint/Who has it", "Grace".into()).unwrap();
        t.set("/Inventory/Wallet/Who has it", "Both".into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out));
        assert_eq!(parse(&out).unwrap().view, t.view);
        assert_eq!(u32_at(&out, parts(&out).unwrap().0 - 16), Some(965));
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]));
        assert!(parse(&d[..d.len() - 30]).is_err());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save0001.gk3", &sample(), 30);
    }
}
