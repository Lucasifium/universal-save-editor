//! El Matador `save_<date>.save` in `TYPHOON/USERS/<name>/SAVES`: the whole file is packed with
//! LZW (codes of 9 to 12 bits, highest bit first). A width is one code early, and there is no code
//! for an empty table: it starts over by itself at 4,095 entries.
//!
//! Inside is a run of values, each after a byte for its kind: a 32-bit number, a float, a text
//! with its length, a double, and an opening and a closing bracket. A field is a number made from
//! its name, one for its type, and the value. The player is the object named `player`.

use super::bytes::{i32_at, size16_at};
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "El Matador save";
/// Unpacked saves are 5 to 12 megabytes.
const LARGEST: usize = 64 << 20;
const FULL: usize = 4095;
/// Slots read for weapons and for ammunition. The game has about twenty of each.
const MOST_SLOTS: usize = 100;

const AMMO_MOST: i32 = 918_570_345;
const AMMO: i32 = -2_049_358_750;
const AMMO_NAME: i32 = -1_625_240_544;
const LOADED: i32 = -1_934_269_176;
const WEAPON_NAME: i32 = -1_117_909_685;

const AMMO_NAMES: [(&str, &str); 11] = [
    ("STR_AMMO_AK47", "AK-47"),
    ("STR_AMMO_ANAKONDA", "Anaconda"),
    ("STR_AMMO_BERETTA", "Beretta"),
    ("STR_AMMO_DESERT", "Desert Eagle"),
    ("STR_AMMO_DRAGUNOV", "Dragunov"),
    ("STR_AMMO_FN_MINIMI", "FN Minimi"),
    ("STR_AMMO_FRANCHI", "Franchi"),
    ("STR_AMMO_INGRAM", "Ingram"),
    ("STR_AMMO_MP5K", "MP5K"),
    ("STR_AMMO_UZI", "Uzi"),
    ("STR_WEAPON_ROCKET", tx("Rocket launcher")),
];

fn unpack(d: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(most.min(d.len() * 12));
    // Every entry is a piece of what has been unpacked.
    let mut table: Vec<(usize, usize)> = Vec::with_capacity(FULL);
    let (mut acc, mut bits, mut width, mut before) = (0u32, 0, 9, None::<(usize, usize)>);
    for x in d {
        acc = acc << 8 | u32::from(*x);
        bits += 8;
        if bits < width {
            continue;
        }
        bits -= width;
        let code = (acc >> bits) as usize & ((1 << width) - 1);
        let start = out.len();
        if let Some((at, n)) = before {
            table.push((at, n + 1));
        }
        match code.checked_sub(256) {
            None => out.push(code as u8),
            Some(i) => {
                // The newest entry ends with the first byte of this piece.
                let (at, n) = *table.get(i)?;
                for k in at..at + n {
                    out.push(out[k]);
                }
            }
        }
        before = Some((start, out.len() - start));
        if 256 + table.len() >= FULL {
            table.clear();
            (width, before) = (9, None);
        } else if 257 + table.len() >= 1 << width && width < 12 {
            width += 1;
        }
        if out.len() >= most {
            break;
        }
    }
    Some(out)
}

fn pack(d: &[u8]) -> Vec<u8> {
    const NONE: u16 = u16::MAX;
    let mut out = Vec::with_capacity(d.len() / 4);
    // An entry's first longer entry, the next one of the same length, and its last byte.
    let (mut child, mut next, mut last) = ([NONE; 4096], [NONE; 4096], [0u8; 4096]);
    // `known` is how many entries the reader has, one code behind.
    let (mut made, mut known, mut started) = (256usize, 256usize, false);
    let (mut acc, mut bits, mut width) = (0u32, 0, 9);
    let mut bytes = d.iter().copied().peekable();
    while let Some(first) = bytes.next() {
        let mut code = u16::from(first);
        while let Some(b) = bytes.peek().copied() {
            let mut c = child[usize::from(code)];
            while c != NONE && last[usize::from(c)] != b {
                c = next[usize::from(c)];
            }
            if c == NONE {
                (next[made], last[made], child[made]) = (child[usize::from(code)], b, NONE);
                child[usize::from(code)] = made as u16;
                made += 1;
                break;
            }
            code = c;
            bytes.next();
        }
        acc = acc << width | u32::from(code);
        bits += width;
        while bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
        known += usize::from(started);
        started = true;
        if known >= FULL {
            child.fill(NONE);
            (made, known, started, width) = (256, 256, false, 9);
        } else if known + 1 >= 1 << width && width < 12 {
            width += 1;
        }
    }
    if bits > 0 {
        out.push((acc << (8 - bits)) as u8);
    }
    out
}

fn put(_: &[u8], inner: &[u8]) -> Vec<u8> {
    pack(inner)
}

/// The level's name at the start of the unpacked save.
fn level(u: &[u8]) -> Option<&str> {
    let n = size16_at(u, 2).filter(|n| (1..64).contains(n))?;
    let name = u.get(4..4 + n)?;
    let ok = u.starts_with(&[8, 3]) && u.get(4 + n..6 + n)? == [3, 0] && name.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_');
    ok.then(|| std::str::from_utf8(name).ok())?
}

enum Token<'a> {
    Number(i32),
    Text(&'a str),
    Open,
    Close,
    Other,
}

fn token(u: &[u8], at: usize) -> Option<(Token<'_>, usize)> {
    Some(match u.get(at)? {
        1 => (Token::Number(i32_at(u, at + 1)?), at + 5),
        2 => (Token::Other, at + 5),
        3 => {
            let end = at + 3 + size16_at(u, at + 1)?;
            (Token::Text(std::str::from_utf8(u.get(at + 3..end)?).unwrap_or("")), end)
        }
        5 => (Token::Other, at + 9),
        8 => (Token::Open, at + 1),
        9 => (Token::Close, at + 1),
        _ => return None,
    })
}

#[derive(Default)]
struct Player<'a> {
    /// Name, where the count is, and the most that fits.
    ammo: Vec<(&'a str, usize, i32)>,
    weapons: Vec<(&'a str, i32)>,
}

fn player(u: &[u8]) -> Option<Player<'_>> {
    const SIGN: &[u8] = b"\x03\x06\0player\x08";
    let start = memchr::memmem::find_iter(u, SIGN).find(|at| {
        let near = &u[at + SIGN.len()..u.len().min(at + 60)];
        memchr::memmem::find(near, b"CMatadorPlayer").is_some()
    })?;
    let mut out = Player::default();
    let (mut at, mut depth) = (start + SIGN.len(), 1);
    let (mut most, mut count, mut loaded) = (None, None, None);
    while depth > 0 {
        let (t, end) = token(u, at)?;
        at = end;
        match t {
            Token::Open => depth += 1,
            Token::Close => depth -= 1,
            Token::Number(field) if [AMMO_MOST, AMMO, AMMO_NAME, LOADED, WEAPON_NAME].contains(&field) => {
                let (Token::Number(_), value) = token(u, at)? else { continue };
                let (v, end) = token(u, value)?;
                match (field, v) {
                    (AMMO_MOST, Token::Number(n)) => most = Some(n).filter(|_| out.ammo.len() < MOST_SLOTS),
                    (AMMO, Token::Number(_)) => count = Some(value + 1),
                    (AMMO_NAME, Token::Text(name)) => {
                        if let (Some(most), Some(count)) = (most.take(), count.take()) {
                            out.ammo.push((name, count, most));
                        }
                    }
                    (LOADED, Token::Number(n)) => loaded = Some(n).filter(|_| out.weapons.len() < MOST_SLOTS),
                    (WEAPON_NAME, Token::Text(name)) => out.weapons.extend(loaded.take().map(|n| (name, n))),
                    _ => continue,
                }
                at = end;
            }
            _ => {}
        }
    }
    Some(out)
}

/// `STR_WEAPON_DUAL_INGRAM` as `Dual Ingram`.
fn weapon(name: &str) -> Option<String> {
    let words = name.strip_prefix("STR_WEAPON_").filter(|n| n.is_ascii())?.split('_').map(|w| {
        let short = w.len() < 3 || w.bytes().any(|c| c.is_ascii_digit());
        if short { w.to_string() } else { w[..1].to_string() + &w[1..].to_ascii_lowercase() }
    });
    Some(words.collect::<Vec<_>>().join(" "))
}

pub fn looks(d: &[u8]) -> bool {
    // An opening bracket and a text, as the first two codes.
    d.len() > 1024 && d.starts_with(&[0x04, 0x00]) && unpack(&d[..256], 128).is_some_and(|u| level(&u).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let u = if looks(d) { unpack(d, LARGEST) } else { None };
    let u = u.filter(|u| u.len() < LARGEST).ok_or(problem!(OtherFile, "This is not an El Matador save, or a part of it is damaged"))?;
    let player = player(&u).ok_or(problem!(NoPlayer, "The player is missing from this save"))?;
    let mut b = Builder::new(&u);
    b.info(&["Save", "Level"], level(&u).unwrap_or(""));
    for (name, at, most) in player.ammo {
        let Some((_, label)) = AMMO_NAMES.iter().find(|n| n.0 == name) else { continue };
        let now = i32_at(&u, at).unwrap_or(0);
        b.ranged(&["Ammo", label], at, Kind::I32, 0, i64::from(most.max(now)));
    }
    let mut seen = vec![];
    for (name, loaded) in player.weapons {
        if let Some(name) = weapon(name) {
            let name = super::fields::unique(&mut seen, &name);
            b.info(&["Weapons", &name], loaded);
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(d: &mut Vec<u8>, t: &str) {
        d.push(3);
        d.extend((t.len() as u16).to_le_bytes());
        d.extend(t.as_bytes());
    }

    fn number(d: &mut Vec<u8>, n: i32) {
        d.push(1);
        d.extend(n.to_le_bytes());
    }

    fn field(d: &mut Vec<u8>, name: i32, value: impl Fn(&mut Vec<u8>)) {
        number(d, name);
        number(d, 8265);
        value(d);
    }

    fn plain() -> Vec<u8> {
        let mut d = vec![8];
        text(&mut d, "ship04");
        text(&mut d, "");
        // Enough for the table to start over a few times.
        (0..30_000i32).for_each(|i| number(&mut d, i.wrapping_mul(7919) >> (i % 11)));
        text(&mut d, "player");
        d.push(8);
        text(&mut d, "CMatadorPlayer");
        for (name, most, now) in [("STR_AMMO_AK47", 120, 30), ("STR_AMMO_BERETTA", 45, 75), ("na", 0, 0)] {
            d.push(8);
            field(&mut d, AMMO_MOST, |d| number(d, most));
            field(&mut d, AMMO, |d| number(d, now));
            field(&mut d, AMMO_NAME, |d| text(d, name));
            d.push(9);
        }
        for (name, loaded) in [("STR_FIST", 0), ("STR_WEAPON_DUAL_INGRAM", 64), ("STR_WEAPON_MP5K", 30)] {
            d.push(8);
            field(&mut d, LOADED, |d| number(d, loaded));
            field(&mut d, WEAPON_NAME, |d| text(d, name));
            d.push(9);
        }
        d.extend([9, 9]);
        d
    }

    #[test]
    fn packing_comes_back() {
        for d in [plain(), vec![0; 100_000], b"abababababab".to_vec(), vec![], vec![7]] {
            assert_eq!(unpack(&pack(&d), usize::MAX / 64).unwrap(), d);
        }
        // The first code is one the table doesn't hold.
        assert!(unpack(&[0xFF; 8], 100).is_none());
    }

    #[test]
    fn ammo_changes() {
        let raw = pack(&plain());
        let mut doc = reader::fmt::parse_binary(&raw).unwrap();
        assert_eq!((doc.kind_name.as_str(), doc.to_bytes().unwrap()), (KIND, raw));
        assert_eq!(doc.view["Save"]["Level"], "ship04");
        assert_eq!(doc.view["Ammo"], json!({"AK-47": 30, "Beretta": 75}));
        assert_eq!(doc.view["Weapons"], json!({"Dual Ingram": 64, "MP5K": 30}));
        doc.set("/Ammo/AK-47", json!(120)).unwrap();
        assert!(doc.set("/Ammo/AK-47", json!(121)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn weapons_read_as_words() {
        assert_eq!(weapon("STR_WEAPON_FN_MINIMI").as_deref(), Some("FN Minimi"));
        assert_eq!(weapon("STR_WEAPON__X").as_deref(), Some(" X"));
        assert!(weapon("STR_WEAPON_\u{c9}toile").is_none() && weapon("STR_FIST").is_none());
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &pack(&plain()), 10);
    }
}
