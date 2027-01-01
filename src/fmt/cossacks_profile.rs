//! Player files of Cossacks: European Wars, The Art of War, American Conquest and Fight Back
//! (`Players\<name>.txt`): how many campaigns there are, then for each one how many missions it
//! has and a number per mission. The lowest byte of that number is 0 for a mission that is still
//! locked; the others say which missions come before it.

use super::text_spots::{number, put_text, Screen, What};
use crate::tree::TreeDoc;
use serde_json::{Map, Value};
use std::ops::Range;

const SMALLEST: usize = 100;
const LARGEST: usize = 4096;

/// The games by how many missions their campaigns have.
const GAMES: [(&str, &[usize]); 4] = [
    ("Cossacks: European Wars profile", &[3, 8, 7, 10, 8]),
    ("Cossacks: The Art of War profile", &[5, 5, 5, 10, 5, 5]),
    ("American Conquest profile", &[5, 7, 5, 5, 5, 5, 5, 5]),
    ("American Conquest: Fight Back profile", &[4, 4, 2, 2, 4, 4, 3, 3]),
];

struct Mission {
    at: Range<usize>,
    state: u32,
}

/// The game a file belongs to and the missions of its campaigns.
fn campaigns(d: &[u8]) -> Option<(&'static str, Vec<Vec<Mission>>)> {
    let mut at = 0;
    let mut numbers = d.split(|c| c.is_ascii_whitespace()).filter_map(|word| {
        let from = at;
        at += word.len() + 1;
        (!word.is_empty()).then_some((from..from + word.len(), word))
    });
    let mut next = || {
        let (at, word) = numbers.next()?;
        Some(Mission { at, state: number(word)?.try_into().ok()? })
    };
    let mut out = vec![];
    for _ in 0..Some(next()?.state).filter(|n| *n <= 10)? {
        let missions = Some(next()?.state).filter(|n| *n <= 20)?;
        out.push((0..missions).map(|_| next()).collect::<Option<Vec<_>>>()?);
    }
    let (kind, _) = GAMES.iter().find(|(_, sizes)| sizes.iter().copied().eq(out.iter().map(Vec::len)))?;
    Some((kind, out))
}

pub fn looks(d: &[u8]) -> bool {
    (SMALLEST..=LARGEST).contains(&d.len()) && d.iter().all(|c| c.is_ascii_digit() || c.is_ascii_whitespace())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (kind, campaigns) = campaigns(d).ok_or(problem!(Missing, "no campaigns"))?;
    let mut s = Screen::default();
    let mut all = Map::new();
    for (i, missions) in campaigns.into_iter().enumerate() {
        let campaign = format!("Campaign {}", i + 1);
        let mut row = Map::new();
        for (n, m) in missions.into_iter().enumerate() {
            let mission = (n + 1).to_string();
            let open = m.state & 0xFF;
            row.insert(mission.clone(), Value::Bool(open != 0));
            let on = m.state & !0xFF | open.max(1);
            s.spot(format!("/Campaigns/{campaign}/{mission}"), vec![m.at], What::Flag((m.state & !0xFF).to_string(), on.to_string()));
        }
        all.insert(campaign, row.into());
    }
    s.root.insert("Campaigns".into(), all.into());
    Ok(s.finish(kind, d, d.to_vec(), put_text, |d| d).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save(sizes: &[usize], state: u32) -> Vec<u8> {
        let mut text = format!("{} ", sizes.len());
        for n in sizes {
            text += &format!("{n} 16843009 ");
            for i in 2..=*n as u32 {
                text += &format!("{} ", 0x0101_0100 * i + state);
            }
        }
        text.into_bytes()
    }

    #[test]
    fn opens_missions() {
        for (kind, sizes) in GAMES {
            let d = save(sizes, 0);
            assert!(looks(&d), "{kind}");
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, kind);
            assert_eq!(doc.to_bytes().unwrap(), d);
            crate::edit_fuzz::edits_hold("sample", &d, 30);
            assert_eq!((&doc.view["Campaigns"]["Campaign 1"]["1"], &doc.view["Campaigns"]["Campaign 1"]["2"]), (&json!(true), &json!(false)));
            for (i, n) in sizes.iter().enumerate() {
                for m in 2..=*n {
                    doc.set(&format!("/Campaigns/Campaign {}/{m}", i + 1), json!(true)).unwrap();
                }
            }
            assert_eq!(doc.to_bytes().unwrap(), save(sizes, 1));
        }
    }

    #[test]
    fn leaves_other_files_alone() {
        let d = save(GAMES[2].1, 1);
        for n in 0..d.len() - 10 {
            assert!(parse(&d[..n]).is_err(), "{n}");
        }
        assert!(!looks(b"8 5 16843009 name"));
        assert!(parse(&save(&[5, 5], 1)).is_err());
    }
}
