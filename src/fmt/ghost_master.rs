//! Ghost Master saves (`<player>_<slot>.sav`): the gold plasm, one record for each haunting with
//! the ghosts it can free, then the haunters of the team in records of 526 bytes. No checksum.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Ghost Master save";
const MAGIC: u32 = 0x3564_9374;
const VERSION: u32 = 6;
const DONE: usize = 8;
const PLASM: usize = 16;
const HAUNTINGS: usize = 20;
const HAUNTING_COUNT: usize = 14;
/// Within a haunting's record, which the numbers of the ghosts follow.
const SCORE: usize = 0;
const FINISHED: usize = 24;
const OPEN: usize = 28;
const GHOSTS: usize = 32;
const MOST_GHOSTS: usize = 32;
/// After the hauntings: three numbers and how many haunters come next.
const TEAM: usize = 12;
const HAUNTER: usize = 526;
const NAME: usize = 50;
const MOST_PLASM: f64 = 99_999.0;
const MOST_SCORE: i64 = 9_999_999;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

struct Save {
    hauntings: Vec<usize>,
    haunters: Vec<String>,
}

/// Reads the file from the first haunting to the last byte.
fn walk(d: &[u8]) -> Option<Save> {
    if u32_at(d, 0)? != MAGIC || u32_at(d, 4)? != VERSION || u32_at(d, DONE)? as usize > HAUNTING_COUNT {
        return None;
    }
    let plasm = f32::from_bits(u32_at(d, PLASM)?);
    if !(0.0..=1e7).contains(&plasm) {
        return None;
    }
    let mut at = HAUNTINGS;
    let mut hauntings = Vec::new();
    for _ in 0..HAUNTING_COUNT {
        let ghosts = u32_at(d, at + GHOSTS)? as usize;
        if ghosts > MOST_GHOSTS || u32_at(d, at + FINISHED)? > 1 || u32_at(d, at + OPEN)? > 1 {
            return None;
        }
        hauntings.push(at);
        at += GHOSTS + 4 + 4 * ghosts;
    }
    let count = u32_at(d, at + TEAM)? as usize;
    let first = at + TEAM + 4;
    // Four bytes close the file.
    if count > 200 || d.len() != first + count * HAUNTER + 4 {
        return None;
    }
    let name = |i: usize| {
        let field = &d[first + i * HAUNTER + NAME..][..NAME];
        let letters = field.split(|b| *b == 0).next().unwrap_or_default();
        let mut name = String::from_utf8(letters.to_vec()).ok()?;
        let good = !name.is_empty() && name.bytes().all(|b| (b' '..=b'~').contains(&b));
        name.get_mut(..1)?.make_ascii_uppercase();
        good.then_some(name)
    };
    Some(Save { hauntings, haunters: (0..count).map(name).collect::<Option<_>>()? })
}

pub fn looks(d: &[u8]) -> bool {
    walk(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let save = walk(d).ok_or("Not a complete Ghost Master save.")?;
    let whole = |at: usize| u32_at(d, at).unwrap_or(0);
    let mut b = Builder::new(d);
    b.ranged(&["Player", tx("Gold plasm")], PLASM, Kind::F32, 0, MOST_PLASM as i64);
    b.info(&["Player", tx("Hauntings finished")], whole(DONE));
    b.info(&["Player", tx("Haunters")], save.haunters.len());
    for (i, at) in save.hauntings.iter().enumerate() {
        let row = (i + 1).to_string();
        if whole(at + FINISHED) == 1 {
            b.ranged(&["Hauntings", &row, "Score"], at + SCORE, Kind::I32, 0, MOST_SCORE);
        }
        b.tick(&["Hauntings", &row, "Unlocked"], at + OPEN, Kind::U32, 0);
        b.info(&["Hauntings", &row, "Finished"], whole(at + FINISHED) == 1);
    }
    for (i, name) in save.haunters.iter().enumerate() {
        b.info(&["Team", &(i + 1).to_string()], name.as_str());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = Vec::new();
        let put = |d: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|v| d.extend(v.to_le_bytes()));
        put(&mut d, &[MAGIC, VERSION, 1, 0, 187.0_f32.to_bits()]);
        for i in 0..HAUNTING_COUNT as u32 {
            let score = if i == 0 { 68_596 } else { 0 };
            put(&mut d, &[score, 0, 0, 0, 0, 1, u32::from(i == 0), u32::from(i < 3), 2, 340 + i, 360 + i]);
        }
        put(&mut d, &[5, 1, 0, 2]);
        for name in ["whirlweird", "shivers"] {
            let mut haunter = vec![0; HAUNTER];
            haunter[NAME..NAME + name.len()].copy_from_slice(name.as_bytes());
            d.extend(haunter);
        }
        put(&mut d, &[0]);
        d
    }

    #[test]
    fn plasm_and_hauntings_are_read_and_written() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"]["Gold plasm"], 187.0);
        assert_eq!(doc.view["Hauntings"]["1"]["Score"], 68_596);
        assert_eq!(doc.view["Hauntings"]["2"].get("Score"), None);
        assert_eq!(doc.view["Team"]["2"], "Shivers");
        doc.set("/Player/Gold plasm", json!(500)).unwrap();
        doc.set("/Hauntings/4/Unlocked", json!(true)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(f32::from_bits(u32_at(&out, PLASM).unwrap()), 500.0);
        assert_eq!(out.len(), d.len());
        let again = crate::fmt::parse_binary(&out).unwrap();
        assert_eq!(again.view["Hauntings"]["4"]["Unlocked"], true);
    }

    #[test]
    fn a_short_or_strange_file_is_refused() {
        let d = sample();
        assert!(!looks(&d[..d.len() - 1]) && parse(&d[..400]).is_err());
        let mut d = sample();
        d[HAUNTINGS + GHOSTS] = 200;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("1_0.sav", &sample(), 20);
    }
}
