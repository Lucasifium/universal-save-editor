//! Clutch `profiles\0000000N.prfl`: "RHPP", the size of the text and one zlib stream whose first
//! two bytes are XORed with the low half of that size. Inside is a Lua table with the profile.

use super::bytes::u32_at;
use super::zlib::{unzlib, zlib};
use std::sync::Arc;

const MARK: &[u8] = b"RHPP";
const HEAD: usize = 8;

/// The file as it was, given back as long as its text is the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    text: Arc<Vec<u8>>,
}

fn mask(stream: &mut [u8], size: u32) {
    for (b, k) in stream.iter_mut().zip(&size.to_le_bytes()[..2]) {
        *b ^= k;
    }
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    let size = u32_at(d, MARK.len()).filter(|n| d.starts_with(MARK) && *n < 1 << 26)?;
    let mut stream = d.get(HEAD..)?.to_vec();
    mask(&mut stream, size);
    let text = unzlib(&stream, size as usize).filter(|t| t.starts_with(b"profile_"))?;
    Some((Packed { file: Arc::new(d.to_vec()), text: Arc::new(text.clone()) }, text))
}

pub fn close(p: &Packed, text: &[u8]) -> Vec<u8> {
    if text == p.text.as_slice() {
        return (*p.file).clone();
    }
    let size = text.len() as u32;
    let mut stream = zlib(text, 6);
    mask(&mut stream, size);
    [MARK, &size.to_le_bytes(), &stream].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{decode, encode, Content, Layer};

    fn sample() -> Vec<u8> {
        let text = "profile_1 = \n{\n\t[\"diary\"] = \n\t{\n\t\t[\"Intro\"] = 3,\n\t},\n\t[\"money\"] = 5400,\n\t[\"Name\"] = \"Driver\",\n\t[\"collectables\"] = \n\t{\n\t},\n\t[\"car\"] = \n\t{\n\t},\n\t[\"stats\"] = \n\t{\n\t\t[\"BestScore\"] = 1200,\n\t\t[\"DamageDone\"] = 13.25,\n\t},\n}";
        let none = Packed { file: Arc::default(), text: Arc::default() };
        close(&none, text.as_bytes())
    }

    #[test]
    fn money_changes_and_the_rest_stays() {
        let file = sample();
        let mut d = decode(&file);
        assert!(matches!(d.layers.as_slice(), [Layer::Clutch(_)]), "{:?}", d.layers);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), file);
        let Content::Tree(doc) = &mut d.content else { panic!("not a tree") };
        assert_eq!(doc.view["money"], 5400);
        doc.set("/money", 1_000_000.into()).unwrap();
        let out = encode(&d.layers, &d.content).unwrap();
        let text = String::from_utf8(open(&out).unwrap().1).unwrap();
        assert!(text.contains("[\"money\"] = 1000000,\n\t[\"Name\"] = \"Driver\""));
    }

    #[test]
    fn other_files_are_refused() {
        let file = sample();
        assert!(open(&file[..file.len() - 1]).is_none());
        assert!(open(&[MARK, &[0; 40]].concat()).is_none());
        assert!(open(b"RHPP").is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("00000001.prfl", &sample(), 30);
    }
}
