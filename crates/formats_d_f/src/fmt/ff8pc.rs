//! Final Fantasy VIII on PC (2000 release and the 2019 Remastered): a save file is a 4-byte
//! little-endian length followed by that many bytes of LZSS (`lzss.rs`). Unpacked it is the same
//! 8 KiB block the PlayStation version keeps, so the PlayStation screen reads it (offsets follow
//! the MIT editor in THIRD_PARTY_NOTICES.md).

use std::sync::Arc;

const BLOCK: usize = 0x2000;
const RING_START: usize = 0xfee;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    original: Arc<Vec<u8>>,
    file: Arc<Vec<u8>>,
}

pub fn maybe(d: &[u8]) -> bool {
    d.len() > 8 && d.len() < 0x4000 && u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as usize == d.len() - 4
}

/// The unpacked bytes, or `None` when the stream ends early or does not give one 8 KiB block.
pub fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    if !maybe(d) {
        return None;
    }
    super::lzss::unpack(&d[4..], BLOCK, RING_START)
}

pub fn pack(data: &[u8]) -> Vec<u8> {
    let body = super::lzss::pack(data, RING_START);
    let mut out = (body.len() as u32).to_le_bytes().to_vec();
    out.extend(body);
    out
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let inner = unpack(d)?;
    if !super::ff8::looks(&inner) {
        return None;
    }
    Some((Packed { original: Arc::new(inner.clone()), file: Arc::new(d.to_vec()) }, inner))
}

pub fn close(p: &Packed, data: &[u8]) -> Result<Vec<u8>, String> {
    if data == p.original.as_slice() {
        return Ok((*p.file).clone());
    }
    Ok(pack(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_round_trips_and_unchanged_files_come_back_exactly() {
        let mut block = vec![0u8; BLOCK];
        block[..2].copy_from_slice(b"SC");
        for (i, b) in block.iter_mut().enumerate().skip(0x100) {
            *b = (i * 7 % 251) as u8 ^ if i % 5 == 0 { 0 } else { 0x33 };
        }
        let packed = pack(&block);
        assert_eq!(unpack(&packed).unwrap(), block);
        assert!(packed.len() < BLOCK);
        assert!(unpack(&packed[..packed.len() - 3]).is_none());
        assert!(unpack(&[0u8; 12]).is_none());
    }

    /// Edit gil through the whole chain: the file written is LZSS again, reads back with the new
    /// value, and keeps a correct CRC.
    fn edit_through_the_chain(raw: &[u8]) {
        use crate::formats::{decode_with, encode, verified, Content, Options};
        let opts = Options::default();
        let d = decode_with(raw, &opts);
        assert!(matches!(d.layers.first(), Some(crate::formats::Layer::Ff8Pc(_))));
        let Content::Tree(mut doc) = d.content else { panic!("not a tree") };
        doc.set("/General/Gil (Squall)", serde_json::json!(4242)).unwrap();
        let content = Content::Tree(doc);
        let bytes = encode(&d.layers, &content).unwrap();
        assert_ne!(bytes, raw);
        let back = decode_with(&bytes, &opts);
        assert!(verified(&back.content, &content));
        let Content::Tree(t) = back.content else { panic!() };
        assert_eq!(t.view["General"]["Gil (Squall)"], serde_json::json!(4242));
        assert!(super::super::ff8::crc_ok(&unpack(&bytes).unwrap()));
    }

    /// `FF8PC_SAVES=<file>|<file> cargo test --lib fmt::ff8pc::tests::real_saves -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("FF8PC_SAVES") else { return };
        for p in list.split('|') {
            let raw = std::fs::read(p).unwrap();
            let (pk, inner) = open(&raw).unwrap_or_else(|| panic!("not opened: {p}"));
            assert_eq!(close(&pk, &inner).unwrap(), raw);
            assert_eq!(unpack(&pack(&inner)).unwrap(), inner);
            assert!(super::super::ff8::crc_ok(&inner), "stored CRC differs: {p}");
            edit_through_the_chain(&raw);
            let t = super::super::ff8::parse(&inner).unwrap();
            println!("{p}: {}", serde_json::to_string(&t.view).unwrap().chars().take(500).collect::<String>());
        }
    }
}
