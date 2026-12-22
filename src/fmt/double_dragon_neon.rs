//! Double Dragon Neon saves (`save0.sav`): the game's name in a 128-byte field, then a list of
//! shop prices, unlock flags and the money at fixed places. No checksum. The layout was
//! worked out from public saves.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Double Dragon Neon save";
const SIZE: usize = 7_296;

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(b"Double Dragon\0") && d[128..132] == [0x73, 0xD4, 0xFE, 0x54]
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Double Dragon Neon save".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Money"], 856, Kind::U32, 0, 999_999);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}
