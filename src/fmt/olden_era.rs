//! Heroes of Might and Magic: Olden Era saves (`.saveskirmish` and the like, gzip): a .NET
//! `BinaryWriter` file with the map's hash, the game version, the map as JSON, two pictures and
//! then the state of the game as one long JSON text, with a few short JSON texts after it. The
//! state is what opens; everything around it is kept as it is.

use std::sync::Arc;

/// Everything before the state's length prefix, and after its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Around {
    pub before: Arc<Vec<u8>>,
    pub after: Arc<Vec<u8>>,
}

const STATE: &[u8] = b"{\"objects\":{";

/// A 7-bit encoded length at `at`, and where it ends.
fn length(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let (mut n, mut i) = (0usize, 0usize);
    loop {
        let b = *d.get(at + i)?;
        n |= usize::from(b & 0x7F) << (7 * i);
        i += 1;
        if b < 0x80 {
            return Some((n, at + i));
        }
        if i == 5 {
            return None;
        }
    }
}

/// The JSON texts from `at` on, each behind its length, run to the end of the file.
fn texts_to_the_end(d: &[u8], mut at: usize) -> bool {
    while at < d.len() {
        let Some((n, from)) = length(d, at) else { return false };
        let Some(body) = from.checked_add(n).and_then(|end| d.get(from..end)) else { return false };
        if !body.starts_with(b"{") || !body.ends_with(b"}") {
            return false;
        }
        at = from + n;
    }
    true
}

pub fn open(d: &[u8]) -> Option<(Around, Vec<u8>)> {
    // The map's hash as 32 hex digits, then a short version number.
    if d.first() != Some(&32) || !d.get(1..33)?.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut from = 33;
    loop {
        let at = from + super::find_bytes(&d[from..], STATE)?;
        for start in (at.saturating_sub(5)..at).rev() {
            let Some((n, body)) = length(d, start) else { continue };
            let Some(end) = body.checked_add(n).filter(|&e| body == at && n > STATE.len() && e <= d.len()) else { continue };
            if texts_to_the_end(d, end) && serde_json::from_slice::<serde::de::IgnoredAny>(&d[at..end]).is_ok() {
                let around = Around { before: Arc::new(d[..start].to_vec()), after: Arc::new(d[end..].to_vec()) };
                return Some((around, d[at..end].to_vec()));
            }
        }
        from = at + 1;
    }
}

pub fn pack(around: &Around, json: &[u8]) -> Vec<u8> {
    [&around.before[..], &super::lenjson::pack(json), &around.after].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic(gold: u32) -> Vec<u8> {
        let mut d = vec![32];
        d.extend(b"0123456789abcdef0123456789abcdef");
        d.extend(b"\x070.82.10\xdf\x01");
        d.extend(crate::fmt::lenjson::pack(br#"{"title":"a map"}"#));
        d.extend([2, 0, 4, 0, 0, 0, 0x89, b'P', b'N', b'G']);
        let state = format!(r#"{{"objects":{{}},"note":"{}","sides":{{"array":[{{"name":"Player","res":{{"gold":{{"name":"gold","value":{gold}}}}}}}]}},"daysInGameCount":1}}"#, "x".repeat(200));
        d.extend(crate::fmt::lenjson::pack(state.as_bytes()));
        d.extend(crate::fmt::lenjson::pack(br#"{"dialogs":[]}"#));
        d
    }

    #[test]
    fn the_state_opens_and_its_length_follows() {
        let d = synthetic(500);
        let (around, json) = open(&d).unwrap();
        assert_eq!(pack(&around, &json), d);
        let edited = String::from_utf8(json).unwrap().replace("500", "1234567");
        assert_eq!(pack(&around, edited.as_bytes()), synthetic(1_234_567));
    }

    #[test]
    fn other_files_are_left_alone() {
        let d = synthetic(500);
        assert!(open(&d[1..]).is_none());
        assert!(open(&d[..d.len() - 1]).is_none());
        assert!(open(b"").is_none());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(100), 30);
    }
}
