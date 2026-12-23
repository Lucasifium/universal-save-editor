//! Lost Eidolons saves: plain JSON whose CRC-32 is in the name of the file and in the list of
//! saves next to it. Neither can change while the file is open, so the text keeps the CRC it had:
//! blanks after the JSON, spaces or tabs, bring the sum back to the old one.

use super::crc32_raw;
use std::sync::Arc;

const START: &[u8] = br#"{"$id":"1","PlayerVersion":""#;
/// Blanks after the text. 32 choices are the least that can reach every CRC-32.
const BLANKS: usize = 48;
const SPACE_TO_TAB: u8 = b' ' ^ b'\t';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    file: Arc<Vec<u8>>,
    shown: Arc<Vec<u8>>,
}

pub fn open(d: &[u8]) -> Option<(Packed, Vec<u8>)> {
    if !d.starts_with(START) || !d.windows(10).take(1000).any(|w| w == b"\"DBUser\":{") {
        return None;
    }
    // One blank more than the game writes, so what is shown isn't taken for a save again.
    let shown = [b"{ ", &d[1..]].concat();
    Some((Packed { file: Arc::new(d.to_vec()), shown: Arc::new(shown.clone()) }, shown))
}

fn crc(d: &[u8]) -> u32 {
    !crc32_raw(!0, d)
}

/// The blanks after `text` that give both together the CRC-32 `want`.
fn blanks(text: &[u8], want: u32) -> Option<[u8; BLANKS]> {
    let mut out = [b' '; BLANKS];
    let mut miss = crc(&[text, &out].concat()) ^ want;
    // What one tab changes, reduced to rows that each have a leading bit of their own.
    let mut rows = [(0u32, 0u64); 32];
    for i in 0..BLANKS {
        let mut change = [0; BLANKS];
        change[i] = SPACE_TO_TAB;
        let (mut row, mut tabs) = (crc32_raw(0, &change), 1u64 << i);
        while row != 0 {
            let lead = row.ilog2() as usize;
            if rows[lead].0 == 0 {
                rows[lead] = (row, tabs);
                break;
            }
            row ^= rows[lead].0;
            tabs ^= rows[lead].1;
        }
    }
    let mut chosen = 0;
    while miss != 0 {
        let (row, tabs) = rows[miss.ilog2() as usize];
        if row == 0 {
            return None;
        }
        miss ^= row;
        chosen ^= tabs;
    }
    for (i, b) in out.iter_mut().enumerate() {
        if chosen >> i & 1 == 1 {
            *b = b'\t';
        }
    }
    Some(out)
}

pub fn close(p: &Packed, shown: &[u8]) -> Vec<u8> {
    if shown == p.shown.as_slice() {
        return (*p.file).clone();
    }
    let text = [b"{", shown.trim_ascii().strip_prefix(b"{").unwrap_or(shown).trim_ascii_start()].concat();
    let end = blanks(&text, crc(&p.file)).unwrap_or([b' '; BLANKS]);
    [&text[..], &end].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_save_keeps_its_crc() {
        let d = br#"{"$id":"1","PlayerVersion":"1.5","DBUser":{"UserInformation":{"_reputeExp":0}}}"#;
        let (p, shown) = open(d).unwrap();
        assert!(open(&shown).is_none());
        assert_eq!(close(&p, &shown), d);
        for exp in ["1", "250", "99999"] {
            let new = close(&p, String::from_utf8(shown.clone()).unwrap().replace(":0}", &format!(":{exp}}}")).as_bytes());
            assert_eq!(crc(&new), crc(d));
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&new).unwrap()["DBUser"]["UserInformation"]["_reputeExp"].to_string(), exp);
            let (p, shown) = open(&new).unwrap();
            assert_eq!(crc(&close(&p, String::from_utf8(shown).unwrap().replace("1.5", "1.6").as_bytes())), crc(d));
        }
    }
}
