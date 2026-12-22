//! Bus Simulator 16 `.save`: the length of a header, the header, the size of the company data,
//! the company data (zlib), then zeros to the end. Header and data are both written by
//! UnitySerializer: "SerV10", a list of type names, a list of member names, then the objects as
//! member number, type mark and value. The money is in the header (for the load menu) and in the
//! data, always as eight bytes, so an edit goes over both.

use crate::tree::{int_in, Backend, TreeDoc};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};

pub const KIND: &str = "Bus Simulator 16 save";
const START: &[u8] = b"\x06SerV10\x01";
const MOST: u64 = 64 << 20;

#[derive(Clone, Debug)]
struct Company {
    raw: Vec<u8>,
    data: Vec<u8>,
    /// Where the packed data starts and ends, and the money in the file and in the data.
    packed: std::ops::Range<usize>,
    header_money: usize,
    data_money: usize,
}

fn written(v: &Value) -> Result<[u8; 8], String> {
    int_in(v, 0, i32::MAX as i128, "Money").map(|n| (n as i64).to_le_bytes())
}

impl Backend for Company {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let Some((_, v)) = changes.last() else { return Ok(self.raw.clone()) };
        let new = written(v)?;
        let (mut out, mut data) = (self.raw[..self.packed.start].to_vec(), self.data.clone());
        out[self.header_money..][..8].copy_from_slice(&new);
        data[self.data_money..][..8].copy_from_slice(&new);
        let mut z = ZlibEncoder::new(out, Compression::default());
        let mut out = z.write_all(&data).and_then(|_| z.finish()).map_err(|e| e.to_string())?;
        out.extend(&self.raw[self.packed.end..]);
        Ok(out)
    }

    fn check(&self, _leaf: usize, v: &Value) -> Result<(), String> {
        written(v).map(|_| ())
    }

    fn linked(&self, _leaf: usize) -> usize {
        1
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let b = self.d.get(self.at..self.at.checked_add(N)?)?.try_into().ok()?;
        self.at += N;
        Some(b)
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let (mut len, mut shift) = (0usize, 0);
        loop {
            let [b] = self.take()?;
            len |= ((b & 0x7F) as usize) << shift;
            shift += 7;
            if b < 0x80 {
                break;
            }
            (shift < 28).then_some(())?;
        }
        let t = self.d.get(self.at..self.at.checked_add(len)?)?;
        self.at += len;
        Some(t)
    }

    fn texts(&mut self) -> Option<Vec<&'a [u8]>> {
        let n = u32::from_le_bytes(self.take()?);
        (n < 10_000).then_some(())?;
        (0..n).map(|_| self.text()).collect()
    }
}

/// The plain members at the start of the object after `skip` bytes of object marks, with the
/// place of each eight-byte number (0 for the rest).
fn members<'a>(d: &'a [u8], skip: usize) -> Option<HashMap<&'a [u8], (usize, Value)>> {
    let mut r = Reader { d: d.get(START.len()..)?, at: 0 };
    d.starts_with(START).then_some(())?;
    r.texts()?;
    let names = r.texts()?;
    r.at += 4 + skip;
    let mut out = HashMap::new();
    loop {
        let name: &[u8] = match u16::from_le_bytes(r.take()?) {
            0xC35B => b"Name",
            n => names.get(n as usize)?,
        };
        let mark = u16::from_le_bytes(r.take()?);
        let at = START.len() + r.at;
        let v = match mark {
            0xF0B6 => i32::from_le_bytes(r.take()?).into(),
            0xF0BD => i64::from_le_bytes(r.take()?).into(),
            0xF0CB => f32::from_le_bytes(r.take()?).into(),
            0xF0CE => (r.take::<1>()? == *b"Y").into(),
            0xF0C9 => String::from_utf8_lossy(r.text()?).into_owned().into(),
            _ => return Some(out),
        };
        out.insert(name, (if mark == 0xF0BD { at } else { 0 }, v));
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.get(4..).is_some_and(|h| h.starts_with(START)) && d.get(17..38) == Some(b"CompanySaveGameHeader")
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let end = 4 + u32::from_le_bytes(d.get(..4)?.try_into().ok()?) as usize;
    let size = u32::from_le_bytes(d.get(end..end.checked_add(4)?)?.try_into().ok()?) as usize;
    let mut z = ZlibDecoder::new(&d[end + 4..]);
    let mut data = Vec::new();
    z.by_ref().take(MOST).read_to_end(&mut data).ok()?;
    (data.len() == size).then_some(())?;
    let packed = end + 4..end + 4 + z.total_in() as usize;

    let header = members(&d[4..end], 4)?;
    let company = members(&data, 10)?;
    let (header_money, shown) = header.get(&b"money"[..])?;
    let (data_money, money) = company.get(&b"money"[..])?;
    (shown == money && *header_money > 0 && *data_money > 0).then_some(())?;
    let of = |name: &[u8]| header.get(name).map(|v| v.1.clone());
    let view = json!({ "Company": {
        "Name": of(b"Name"),
        "Money": money,
        "Reputation level": of(b"reputationLevel"),
        "Buses": of(b"bussesOwned"),
        "Drivers": of(b"driversHired"),
        "Districts": of(b"districtsUnlocked"),
    } });
    let backend = Company { raw: d.to_vec(), packed, header_money: 4 + header_money, data_money: *data_money, data: data.clone() };
    Some(TreeDoc::new(view, HashMap::from([("/Company/Money".to_string(), 0)]), KIND, Box::new(backend)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(types: &[&str], names: &[&str], body: &[u8]) -> Vec<u8> {
        let mut out = START.to_vec();
        for list in [types, names] {
            out.extend((list.len() as u32).to_le_bytes());
            for t in list {
                out.push(t.len() as u8);
                out.extend(t.bytes());
            }
        }
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }

    fn file(money: i64) -> Vec<u8> {
        let mut head = b"\0\0O\x03\x5B\xC3\xC9\xF0\x06Player\0\0\xBD\xF0".to_vec();
        head.extend(money.to_le_bytes());
        head.extend(b"\x01\0\xB6\xF0\x07\0\0\0\0\0\x01\0");
        let header = part(&["CompanySaveGameHeader"], &["money", "reputationLevel"], &head);
        let mut body = b"\0\0O\x03\0\0\x01\0O\x36\x5B\xC3\xC9\xF0\x06Player\x01\0\xCE\xF0Y\x02\0\xBD\xF0".to_vec();
        body.extend(money.to_le_bytes());
        body.extend(b"\0\0\x01\0O\x01");
        let data = part(&["CompanySaveGame"], &["companyData", "realisticBankruptcy", "money"], &body);
        let mut out = (header.len() as u32).to_le_bytes().to_vec();
        out.extend(header);
        out.extend((data.len() as u32).to_le_bytes());
        let mut z = ZlibEncoder::new(out, Compression::default());
        z.write_all(&data).unwrap();
        let mut out = z.finish().unwrap();
        out.extend([0; 40]);
        out
    }

    #[test]
    fn money_changes_in_the_header_and_the_data() {
        let d = file(50_000);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!((&t.view["Company"]["Name"], &t.view["Company"]["Reputation level"]), (&json!("Player"), &json!(7)));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Company/Money", 7_000_000.into()).unwrap();
        assert!(t.set("/Company/Money", (-1).into()).is_err());
        assert_eq!(t.to_bytes().unwrap(), file(7_000_000));
        assert!(parse(&d[..d.len() / 2]).is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("file", &file(50_000), 30);
    }
}
