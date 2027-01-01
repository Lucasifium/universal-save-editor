//! Remember Me (`checkpoint.sav`): a checksum of all that follows, the engine's mark, the state
//! of the checkpoint and one property list. Unreal Engine 3 writes no byte between a property's
//! head and its value, so the numbers are found by name.

use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Remember Me save";
const MARK: [u8; 8] = [0x55, 0x7B, 0xAF, 0xCD, 0x35, 0x12, 0xDD, 0xAA];

fn head(name: &str) -> Vec<u8> {
    [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0\x0c\0\0\0IntProperty\0\x04\0\0\0\0\0\0\0"].concat()
}

/// Where the number called `name` is, when there is only one.
fn place(d: &[u8], name: &str) -> Option<usize> {
    let head = head(name);
    let mut all = memchr::memmem::find_iter(d, &head).map(|at| at + head.len());
    all.next().filter(|at| all.next().is_none() && at + 4 <= d.len())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && d[4..12] == MARK && place(d, "CurrentPMP").is_some()
}

fn fix(d: &mut Vec<u8>) {
    let sum = super::crc32_bzip2(&d[4..]).to_le_bytes();
    d[..4].copy_from_slice(&sum);
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Remember Me save").into());
    }
    let mut b = Builder::new(d);
    for (label, name) in [("Episode", "CurrentEpisodeNumber"), ("Scaramechs found", "CurrentScarabug"), ("Mnesist memories found", "CurrentNarrative"), ("Completion", "CompletionStat")] {
        if let Some(at) = place(d, name) {
            let v = super::fields::read(d, at, Kind::I32, false).unwrap_or_default();
            b.info(&["Progress", label], v);
        }
    }
    for (label, name, least, most) in [("PMP", "CurrentPMP", 0, OPEN), ("Health", "CurNilinHealth", 1, OPEN)] {
        if let Some(at) = place(d, name) {
            b.ranged(&["Nilin", label], at, Kind::I32, least, most);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = [&[0; 4][..], &MARK, &18u32.to_le_bytes(), &[0; 48]].concat();
        for (name, v) in [("CurrentEpisodeNumber", 8i32), ("CurrentPMP", 48_720), ("CurNilinHealth", 200), ("CurrentScarabug", 55), ("CompletionStat", 100)] {
            d.extend(head(name));
            d.extend(v.to_le_bytes());
        }
        d.extend(b"\x05\0\0\0None\0");
        fix(&mut d);
        d
    }

    #[test]
    fn reads_and_writes_the_points() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Nilin"], serde_json::json!({"PMP": 48_720, "Health": 200}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Nilin/PMP", 90_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[..4], super::super::crc32_bzip2(&out[4..]).to_le_bytes());
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for end in 0..d.len() {
            let _ = parse(&d[..end]);
        }
        for at in 0..d.len() {
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
