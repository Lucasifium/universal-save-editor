//! PowerWash Simulator `Player.sav`: MessagePack whose one value is an extension of type 99, an
//! unpacked size and one LZ4 block. Inside is a list; its second entry holds the career: a time,
//! the stars earned, the money, then the jobs and the equipment by number.

use super::fields::{Builder, Checksum, Kind};
use super::msgpack::spans;
use crate::tree::TreeDoc;
use rmpv::Value as M;

pub const KIND: &str = "PowerWash Simulator save";
/// Money is a 32-bit float, which holds every cent up to here.
const MOST: i64 = 99_999;

/// Where the packed data starts, when the file is one extension of type 99 and nothing else.
fn body(d: &[u8]) -> Option<usize> {
    let wide = match d.first()? {
        0xc7 => 1,
        0xc8 => 2,
        0xc9 => 4,
        _ => return None,
    };
    let size = d.get(1..=wide)?.iter().fold(0usize, |n, &b| n << 8 | usize::from(b));
    (d.get(wide + 1) == Some(&99) && d.len() == wide + 2 + size).then_some(wide + 2)
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let inner = &d[body(d)?..];
    if inner.first() != Some(&0xd2) {
        return None;
    }
    let size = i32::from_be_bytes(inner.get(1..5)?.try_into().ok()?);
    let size = usize::try_from(size).ok().filter(|&n| n <= 1 << 28)?;
    lz4_flex::block::decompress(&inner[5..], size).ok().filter(|out| out.len() == size)
}

fn pack(_: &[u8], plain: &[u8]) -> Vec<u8> {
    let block = lz4_flex::block::compress(plain);
    let mut out = vec![0xc9];
    out.extend((block.len() as u32 + 5).to_be_bytes());
    out.extend([99, 0xd2]);
    out.extend((plain.len() as u32).to_be_bytes());
    out.extend(block);
    out
}

pub fn looks(d: &[u8]) -> bool {
    body(d).is_some()
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let plain = unpack(d)?;
    let whole = rmpv::decode::read_value(&mut &plain[..]).ok()?;
    let career = whole.as_array()?.get(1)?.as_array()?.first()?.as_array()?;
    let [M::Integer(_), M::Integer(stars), M::F32(money), M::Map(jobs), ..] = &career[..] else { return None };
    if whole[0].as_i64().is_none() || !(0.0..=1e7).contains(money) {
        return None;
    }
    let mut at = vec![];
    spans(&plain, 0, false, &mut at)?;
    // The save's version, the time, the stars, then the money after its type byte.
    let &(start, _) = at.get(3).filter(|&&(s, _)| plain[s] == 0xca)?;
    let mut b = Builder::new(&plain);
    b.big_endian = true;
    b.inside(d, pack);
    b.ranged(&["Career", "Money"], start + 1, Kind::F32, 0, MOST.max(money.ceil() as i64));
    b.info(&["Career", "Stars"], stars.as_i64()?);
    b.info(&["Career", "Jobs started"], jobs.len());
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn money_goes_back_into_the_packed_block() {
        let career = M::Array(vec![1_737_771_018.into(), 85.into(), M::F32(810.5), M::Map(vec![(5.into(), M::Nil)]), M::Array(vec![1.into()])]);
        let mut plain = vec![];
        rmpv::encode::write_value(&mut plain, &M::Array(vec![0.into(), M::Array(vec![career]), 7.into()])).unwrap();
        let file = pack(&[], &plain);
        assert!(looks(&file));
        let mut t = parse(&file).unwrap();
        assert_eq!(t.to_bytes().unwrap(), file);
        assert_eq!(t.view.pointer("/Career/Money"), Some(&Value::from(810.5)));
        t.set("/Career/Money", Value::from(20_000)).unwrap();
        let back = parse(&t.to_bytes().unwrap()).unwrap();
        assert_eq!(back.view.pointer("/Career/Money").and_then(Value::as_f64), Some(20_000.0));
        assert_eq!(back.view.pointer("/Career/Stars"), Some(&Value::from(85)));
        assert!(!looks(&file[..file.len() - 1]));
    }
}
