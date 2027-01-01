//! Chasm: The Rift, the remastered release (`save_NN.chsav`): a header that names the save and
//! holds a checksum, then the game's state. The player's health sits at a fixed place, after
//! the player's name. The header also repeats it in the save's title.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Chasm save";
/// Where the data starts; its length is stored at 12 and its checksum at 16.
const HEAD: usize = 148;
const TITLE: std::ops::Range<usize> = 20..84;
const NAME: usize = 3477;
const HEALTH: usize = 3516;
const MOST_HEALTH: i64 = 200;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"CsmRiftR") && d.len() > HEALTH + 4 && d[12..16] == ((d.len() - HEAD) as u32).to_le_bytes() && d[NAME..].starts_with(b"Conan\0")
}

/// A CRC-32 of the data without the usual final inversion.
fn crc(d: &[u8]) -> u32 {
    super::crc32_raw(!0, &d[HEAD..])
}

fn seal(d: &mut Vec<u8>) {
    let health = u32::from_le_bytes(d[HEALTH..HEALTH + 4].try_into().unwrap_or_default());
    if let Some(at) = memchr::memmem::find(&d[TITLE], b"health ") {
        let at = TITLE.start + at + 7;
        d[at..at + 3].copy_from_slice(format!("{:03}", health.min(999)).as_bytes());
    }
    let sum = crc(d).to_le_bytes();
    d[16..20].copy_from_slice(&sum);
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Chasm save").into());
    }
    if d[16..20] != crc(d).to_le_bytes() {
        return Err(problem!(Checksum, "the checksum of this save is wrong; it may be damaged").into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Player", "Health"], HEALTH, Kind::I32, 1, MOST_HEALTH);
    Ok(b.finish(KIND, Checksum::Custom(seal)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; 4096];
        d[..8].copy_from_slice(b"CsmRiftR");
        d[12..16].copy_from_slice(&((4096 - HEAD) as u32).to_le_bytes());
        d[20..38].copy_from_slice(b"Level 1  health 75");
        d[NAME..NAME + 5].copy_from_slice(b"Conan");
        d[HEALTH] = 75;
        seal(&mut d);
        d
    }

    #[test]
    fn health_is_changed_with_the_title_and_checksum() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Player/Health", 150.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(memchr::memmem::find(&out, b"health 150").is_some());
        assert_eq!(parse(&out).unwrap().view.pointer("/Player/Health"), Some(&150.into()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
