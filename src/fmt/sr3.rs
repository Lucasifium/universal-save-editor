//! Saints Row: The Third and Remastered (`sr3save_NN.sr3s_pc`): a 108,776-byte memory image of
//! the player's profile, uncompressed. Offsets and the checksum (CRC-32 with a zero start and
//! no final inversion, over bytes 4 to the end of the 0x1AA00-byte save buffer, whose last
//! 0x118 bytes are zeros that aren't written to the file) are from the MIT-licensed
//! IdolRecomp-Saints-Row-The-Third save format notes.
//! The Switch version (`sr3save_NN.sr3s_nx64`) writes 112,688 bytes of a 0x1BA00-byte buffer:
//! the same image with 0x20 more bytes ahead of the statistics and 0x230 ahead of the player.

use super::bytes::le32;
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;

pub const KIND: &str = "Saints Row: The Third save";

struct Version {
    size: usize,
    buffer: usize,
    /// How much further the statistics and the difficulty are than on PC.
    game: usize,
    /// How much further the player's values are than on PC.
    player: usize,
}

const PC: Version = Version { size: 0x1A8E8, buffer: 0x1AA00, game: 0, player: 0 };
const SWITCH: Version = Version { size: 0x1B830, buffer: 0x1BA00, game: 0x20, player: 0x230 };

fn version(d: &[u8]) -> Option<&'static Version> {
    [&PC, &SWITCH].into_iter().find(|v| v.size == d.len())
}

fn crc(d: &[u8], v: &Version) -> u32 {
    super::crc32_raw(super::crc32_raw(0, &d[4..v.size]), &[0; 0x200][..v.buffer - v.size])
}

pub fn looks(d: &[u8]) -> bool {
    version(d).is_some_and(|v| le32(d, 0) == crc(d, v) && le32(d, 4) == 0)
}

fn fix(d: &mut Vec<u8>) {
    if let Some(v) = version(d) {
        let c = crc(d, v);
        d[..4].copy_from_slice(&c.to_le_bytes());
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let Some(&Version { game, player, .. }) = version(d).filter(|_| looks(d)) else {
        return Err(problem!(OtherFile, "not a Saints Row: The Third save").into());
    };
    let mut b = Builder::new(d);
    // The game keeps cash as hundredths of a dollar and caps it at 2,000,000,000.
    b.ranged(&["Player", "Cash (in cents)"], player + 0x4A70, Kind::U32, 0, 2_000_000_000);
    b.ranged(&["Player", "Crib money stash (in cents)"], player + 0x4F58, Kind::U32, 0, 2_000_000_000);
    b.ranged(&["Player", "Respect level"], player + 0x4420, Kind::U32, 0, 50);
    b.ranged(&["Player", "Respect in this level"], player + 0x441C, Kind::U32, 0, OPEN);
    b.ranged(&["Player", "Total respect"], player + 0x4418, Kind::U32, 0, OPEN);
    b.ranged(&["Statistics", "Barnstorms found"], game + 0x3F0, Kind::U32, 0, OPEN);
    b.ranged(&["Statistics", "Stunt jumps found"], game + 0x3F8, Kind::U32, 0, OPEN);
    b.ranged(&["Game", "Difficulty index"], game + 0x2B64, Kind::U32, 0, 2);
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the game first. Cash is in cents (500000 is $5,000). Changing the respect level alone doesn't change the respect the game thinks you have earned, so set total respect with it.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn cash_is_written_and_the_checksum_fixed() {
        for v in [&PC, &SWITCH] {
            let cash = 0x4A70 + v.player;
            let mut d = vec![0u8; v.size];
            d[8..12].copy_from_slice(&94u32.to_le_bytes());
            d[cash..cash + 4].copy_from_slice(&5700u32.to_le_bytes());
            fix(&mut d);
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            doc.set("/Player/Cash (in cents)", Value::from(123_400_000u64)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(le32(&out, cash), 123_400_000);
            assert!(looks(&out));
        }
    }

    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(dir) = std::env::var("SR3_SAMPLES") else { return };
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let d = std::fs::read(e.path()).unwrap();
            if version(&d).is_none() {
                continue;
            }
            assert!(looks(&d), "{:?}", e.path());
            let doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
        }
    }
}
