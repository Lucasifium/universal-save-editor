//! Battlestations: Pacific `player` and `quick`: Lua text in pieces of up to 64 KiB, each a zlib
//! stream with its packed size in front. The size and the first two bytes of every stream are
//! XORed with a fixed mask.

use super::bytes::u32_at;
use super::zlib::{unzlib_up_to, zlib};
use std::sync::Arc;

const SIZE_MASK: u32 = 0x480F_04C7;
const START_MASK: [u8; 2] = [0xFE, 0x0A];
const PIECE: usize = 1 << 16;
/// What the player's profile and the options start with.
const STARTS: [&[u8]; 2] = [b"PlayerProfile = {", b"Options = {"];

/// The file as it was, given back as long as its text is the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    text: Arc<Vec<u8>>,
}

fn mask(stream: &mut [u8]) {
    for (b, k) in stream.iter_mut().zip(START_MASK) {
        *b ^= k;
    }
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let mut text = vec![];
    let mut at = 0;
    while at < d.len() {
        let size = (u32_at(d, at)? ^ SIZE_MASK) as usize;
        let mut stream = d.get(at + 4..)?.get(..size)?.to_vec();
        mask(&mut stream);
        // Only the last piece is a short one.
        if text.len() % PIECE != 0 {
            return None;
        }
        text.extend(unzlib_up_to(&stream, PIECE).filter(|t| !t.is_empty())?);
        if !STARTS.iter().any(|s| text.starts_with(s)) {
            return None;
        }
        at += 4 + size;
    }
    (!text.is_empty()).then(|| (Packed { file: Arc::new(d.to_vec()), text: Arc::new(text.clone()) }, text))
}

pub fn close(p: &Packed, text: &[u8]) -> Vec<u8> {
    if text == p.text.as_slice() {
        return (*p.file).clone();
    }
    let mut out = vec![];
    for piece in text.chunks(PIECE) {
        // The game packs at the highest level.
        let mut stream = zlib(piece, 9);
        mask(&mut stream);
        out.extend((stream.len() as u32 ^ SIZE_MASK).to_le_bytes());
        out.extend(stream);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{decode, encode, Content, Layer};

    fn sample() -> Vec<u8> {
        let mut text = "PlayerProfile = {\n\t[\"Name\"] = \"Player\",\n\t[\"Difficulty\"] = 1,\n\t[\"Score\"] = {\n\t\t[\"singleBestScores\"] = {\n\t\t\t[\"IJN01\"] = 1200,\n\t\t},\n\t\t[\"missionScores\"] = {\n\t\t\t[\"IJN01\"] = {\n\t\t\t\t[\"count\"] = 2,\n\t\t\t},\n\t\t},\n\t},\n\t[\"AllSeenHints\"] = {\n".to_string();
        for i in 0..4000 {
            text += &format!("\t\t[{i}] = \"IJN_Hint{i}\",\n");
        }
        text += "\t},\n}\n";
        assert!(text.len() > PIECE);
        close(&Packed { file: Arc::default(), text: Arc::default() }, text.as_bytes())
    }

    #[test]
    fn scores_change_across_the_pieces() {
        let file = sample();
        let mut d = decode(&file);
        assert!(matches!(d.layers.as_slice(), [Layer::BattlestationsPacific(_)]), "{:?}", d.layers);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), file);
        let Content::Tree(doc) = &mut d.content else { panic!("not a tree") };
        doc.set("/Score/singleBestScores/IJN01", 15_000.into()).unwrap();
        let (_, text) = open(&encode(&d.layers, &d.content).unwrap()).unwrap();
        assert!(String::from_utf8(text).unwrap().contains("[\"IJN01\"] = 15000,"));
    }

    #[test]
    fn other_files_are_refused() {
        let file = sample();
        for end in [0, 3, 30, file.len() - 1] {
            assert!(open(&file[..end]).is_none());
        }
        assert!(open(&close(&Packed { file: Arc::default(), text: Arc::default() }, b"Other = {}")).is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("player", &sample(), 10);
    }
}
