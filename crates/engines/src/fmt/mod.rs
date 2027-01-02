//! Readers that several games share: engines, containers and cartridge or card files.

pub use base::fmt::*;

pub mod bethesda;
pub mod carried;
pub mod ciphers;
pub mod crypto;
pub mod dbpf;
pub mod deadspace2;
pub mod dothack;
pub mod es3;
pub mod gcsave;
pub mod hackgu;
pub mod implode;
pub mod jsondoc;
pub mod layouts;
pub mod lsf;
pub mod lspk;
pub mod lzari;
pub mod lzo1x;
pub mod lzss;
pub mod memcard;
pub mod mpk;
pub mod msgpack;
pub mod n64data;
pub mod nrbf;
pub mod pharaoh;
pub mod ps1;
pub mod pssave;
pub mod retro;
pub mod rpgmaker_data;
pub mod sii;
#[cfg(not(target_arch = "wasm32"))]
pub mod sqlite;
pub mod sumfind;
pub mod tables;
pub mod trucks;
pub mod ue_pieces;
pub mod ue_tags;
pub mod unreal_package;
#[cfg(any(test, feature = "testing"))]
pub mod unreal_samples;
pub mod uprops;
pub mod xml;

/// Windows-1252 byte to character (older Paradox and Bethesda text).
pub fn bethesda_cp1252(b: u8) -> char {
    bethesda::cp1252(b)
}

/// Text in the player's Windows code page: UTF-8, Windows-1251 for Cyrillic, else Windows-1252.
pub fn bethesda_legacy_text(b: &[u8]) -> String {
    bethesda::legacy_text(b)
}

/// Character to Windows-1252 byte, if it has one.
pub fn bethesda_cp1252_encode(c: char) -> Option<u8> {
    if (c as u32) < 0x80 || (0xA0..=0xFF).contains(&(c as u32)) {
        return Some(c as u32 as u8);
    }
    (0x80..=0x9Fu8).find(|&b| bethesda::cp1252(b) == c)
}

