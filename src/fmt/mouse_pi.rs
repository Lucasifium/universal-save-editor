//! Mouse: P.I. For Hire `save<N>.rsf` and `checkpoint<N>.rsf`: a version, the lengths of three
//! parts, and the parts. The first is the card of the load menu (Odin Serializer data), the
//! other two are raw deflate streams of Odin data: the game as it is, and as it was when the
//! level began. The screen shows the game as it is.

use super::bytes::u32_at;
use super::zlib::{deflate, inflate_up_to};
use std::sync::Arc;

const HEAD: usize = 26;
const LIMIT: usize = 256 << 20;

/// The file as it was, and the data of its middle part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    state: Arc<Vec<u8>>,
}

/// Where the three parts end.
fn ends(d: &[u8]) -> Option<[usize; 3]> {
    let len = |i: usize| (u32_at(d, 6 + 8 * i)? == 0).then_some(u32_at(d, 2 + 8 * i)? as usize);
    let a = HEAD.checked_add(len(0)?)?;
    let b = a.checked_add(len(1)?)?;
    let c = b.checked_add(len(2)?)?;
    Some([a, b, c])
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !d.starts_with(&[1, 0]) {
        return None;
    }
    let [card, state, start] = ends(d)?;
    if start != d.len() || !super::odin::looks(&d[HEAD..card]) {
        return None;
    }
    let plain = inflate_up_to(&d[card..state], LIMIT).filter(|p| super::odin::looks(p))?;
    Some((Packed { file: Arc::new(d.to_vec()), state: Arc::new(plain.clone()) }, plain))
}

pub fn close(p: &Packed, plain: &[u8]) -> Vec<u8> {
    let d = &p.file;
    if plain == p.state.as_slice() {
        return (**d).clone();
    }
    let Some([card, state, _]) = ends(d) else { return (**d).clone() };
    let stream = deflate(plain, 6);
    let mut out = d[..card].to_vec();
    out[10..18].copy_from_slice(&(stream.len() as u64).to_le_bytes());
    out.extend(stream);
    out.extend(&d[state..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::odin::tests::{named_int, root};
    use crate::formats::{decode, encode, Content, Layer};

    fn odin(cash: i32) -> Vec<u8> {
        let mut o = vec![];
        root(&mut o, "SaveSystem.GameState, Mouse", 0);
        for (name, v) in [("health", 100), ("armor", 15), ("ownedCash", cash)] {
            named_int(&mut o, name, v);
        }
        o.push(5);
        o
    }

    fn sample() -> Vec<u8> {
        let mut card = vec![];
        root(&mut card, "SaveSystem.GameMetadata, Mouse", 0);
        named_int(&mut card, "Difficulty", 16);
        card.push(5);
        let (now, start) = (deflate(&odin(319), 6), deflate(&odin(0), 6));
        let mut d = vec![1, 0];
        for p in [&card, &now, &start] {
            d.extend((p.len() as u64).to_le_bytes());
        }
        for p in [&card, &now, &start] {
            d.extend(p);
        }
        d
    }

    #[test]
    fn cash_changes_and_the_other_parts_stay() {
        let file = sample();
        let mut d = decode(&file);
        assert!(matches!(d.layers.as_slice(), [Layer::MousePi(_)]), "{:?}", d.layers);
        assert_eq!(encode(&d.layers, &d.content).unwrap(), file);
        let Content::Tree(t) = &mut d.content else { panic!("not a tree") };
        t.set("/ownedCash", 123_456.into()).unwrap();
        let out = encode(&d.layers, &d.content).unwrap();
        assert_eq!(open(&out).unwrap().1, odin(123_456));
        let ([a, _, _], [b, s, e], [_, was, end]) = (ends(&file).unwrap(), ends(&out).unwrap(), ends(&file).unwrap());
        assert_eq!((&out[HEAD..b], &out[s..e]), (&file[HEAD..a], &file[was..end]));
    }

    #[test]
    fn other_files_are_left_alone() {
        let file = sample();
        assert!(open(&file[..file.len() - 1]).is_none());
        assert!(open(&[&[1, 0][..], &[0xFF; 60]].concat()).is_none());
        assert!(open(&[1, 0, 9]).is_none());
    }
}
