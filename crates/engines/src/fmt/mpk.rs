//! Nintendo 64 Controller Pak images (`.mpk`: one 32 KiB pak, or four of them in 128 KiB; or an
//! emulator's combined `.srm`, whose first pak starts at 0x800; or a DexDrive's `.n64`, with 0x1040
//! bytes in front). A pak is 128 pages of 256
//! bytes: page 0 holds the ID block, pages 1-2 the page chain table, pages 3-4 the sixteen
//! notes (game code, publisher, first page). Saves of games that keep their data on the pak
//! are read from, and written back to, the pages of their notes.
//!
//! After the Controller Pak reader of RyudoSynbios/game-tools-collection (MIT; see THIRD_PARTY_NOTICES.md).

const PAGE: usize = 0x100;

/// Where the first pak starts in the file, if the file is one and its ID block's sum is right.
pub fn base(d: &[u8]) -> Option<usize> {
    let b = match d.len() {
        0x8000 | 0x2_0000 => 0,
        296_960 => 0x800,
        // A DexDrive puts a header of its own in front.
        // Some tools leave out the empty end of the pak.
        0x1640..=0x2_1040 if d.starts_with(b"123-456-STD") => 0x1040,
        _ => return None,
    };
    let o = b + 0x20;
    let s = (0..0x1c).step_by(2).map(|i| u32::from(u16::from_be_bytes([d[o + i], d[o + i + 1]]))).sum::<u32>() & 0xffff;
    let check = d[o + 0x1c..o + 0x20].try_into().map(u32::from_be_bytes).ok()?;
    // DexDrive cards count the second half from 0xFFFE.
    [0xfff2u32, 0xfffe].iter().any(|n| check == (s << 16) | (n.wrapping_sub(s) & 0xffff)).then_some(b)
}

/// One note: its game code and the pages it is spread over, in order.
pub struct Note {
    pub code: [u8; 4],
    pub pages: Vec<usize>,
}

pub fn notes(d: &[u8], b: usize) -> Vec<Note> {
    let mut out = vec![];
    for n in 0..16 {
        let o = b + 3 * PAGE + n * 0x20;
        let first = usize::from(u16::from_be_bytes([d[o + 6], d[o + 7]]));
        if first == 0 {
            continue;
        }
        let (mut pages, mut p, mut ok) = (vec![first], first, first >= 5 && first < 0x80);
        while ok {
            if b + (p + 1) * PAGE > d.len() {
                ok = false;
                break;
            }
            let next = usize::from(u16::from_be_bytes([d[b + PAGE + p * 2], d[b + PAGE + p * 2 + 1]]));
            if next == 1 {
                break;
            }
            if next < 5 || next >= 0x80 || pages.len() >= 0x80 || pages.contains(&next) {
                ok = false;
                break;
            }
            pages.push(next);
            p = next;
        }
        if ok {
            out.push(Note { code: [d[o], d[o + 1], d[o + 2], d[o + 3]], pages });
        }
    }
    out
}

/// The notes `pick` accepts (only the first one unless `all`), joined.
pub fn take(d: &[u8], pick: impl Fn(&[u8; 4]) -> bool, all: bool) -> Option<(Vec<[u8; 4]>, Vec<u8>)> {
    let b = base(d)?;
    let mut codes = vec![];
    let mut data = vec![];
    for n in notes(d, b).into_iter().filter(|n| pick(&n.code)) {
        for p in &n.pages {
            data.extend_from_slice(&d[b + p * PAGE..b + (p + 1) * PAGE]);
        }
        codes.push(n.code);
        if !all {
            break;
        }
    }
    (!codes.is_empty()).then_some((codes, data))
}

/// Writes `inner` (as `take` gave it) back over the pages of the same notes.
pub fn put(outer: &[u8], inner: &[u8], pick: fn(&[u8; 4]) -> bool, all: bool) -> Vec<u8> {
    let mut o = outer.to_vec();
    let Some(b) = base(outer) else { return o };
    let mut at = 0;
    for n in notes(outer, b).into_iter().filter(|n| pick(&n.code)) {
        for p in &n.pages {
            if at + PAGE <= inner.len() {
                o[b + p * PAGE..b + (p + 1) * PAGE].copy_from_slice(&inner[at..at + PAGE]);
            }
            at += PAGE;
        }
        if !all {
            break;
        }
    }
    o
}

/// Where the pages are of the first note with one of these game codes (without the region) and
/// this size.
fn first(d: &[u8], codes: &[&str], size: usize) -> Option<Vec<usize>> {
    let b = base(d)?;
    let ours = |n: &Note| codes.iter().any(|c| n.code.starts_with(c.as_bytes())) && n.pages.len() * PAGE == size;
    notes(d, b).into_iter().find(ours).map(|n| n.pages.into_iter().map(|p| b + p * PAGE).collect())
}

/// The first note of a game that is `size` bytes long.
pub fn note(d: &[u8], codes: &[&str], size: usize) -> Option<Vec<u8>> {
    Some(first(d, codes, size)?.iter().flat_map(|&at| &d[at..at + PAGE]).copied().collect())
}

/// Writes what `note` gave back into the pak.
pub fn put_note(outer: &[u8], codes: &[&str], size: usize, inner: &[u8]) -> Vec<u8> {
    let mut out = outer.to_vec();
    for (at, part) in first(outer, codes, size).unwrap_or_default().into_iter().zip(inner.chunks_exact(PAGE)) {
        out[at..at + PAGE].copy_from_slice(part);
    }
    out
}

/// A pak holding one note per entry of `notes` (code, data), for tests.
#[cfg(any(test, feature = "testing"))]
pub fn build(notes: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut d = vec![0u8; 0x8000];
    let s = (0..0x1c).step_by(2).map(|i| u32::from(u16::from_be_bytes([d[0x20 + i], d[0x21 + i]]))).sum::<u32>() & 0xffff;
    let id = (s << 16) | (0xfff2 - s);
    d[0x3c..0x40].copy_from_slice(&id.to_be_bytes());
    for p in 5..0x80 {
        d[PAGE + p * 2 + 1] = 3;
    }
    let mut page = 5;
    for (n, (code, data)) in notes.iter().enumerate() {
        let o = 3 * PAGE + n * 0x20;
        d[o..o + 4].copy_from_slice(code);
        d[o + 6..o + 8].copy_from_slice(&(page as u16).to_be_bytes());
        let count = data.len().div_ceil(PAGE);
        for i in 0..count {
            let p = page + i;
            let next: u16 = if i + 1 == count { 1 } else { (p + 1) as u16 };
            d[PAGE + p * 2..PAGE + p * 2 + 2].copy_from_slice(&next.to_be_bytes());
            let part = &data[i * PAGE..data.len().min((i + 1) * PAGE)];
            d[p * PAGE..p * PAGE + part.len()].copy_from_slice(part);
        }
        page += count;
    }
    d
}

/// The DexDrive keeps a copy of a cartridge's own EEPROM as a note with this code; the note's name
/// is then all that tells the games apart.
const EEPROM: &[u8] = &[0x3B, 0xAD, 0xD1, 0xE5];

/// One game on a pak: its notes start with `key` (the game code without the region, or the whole
/// entry of a cartridge copy or of one save of a game that makes a note for each).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub name: String,
    key: Vec<u8>,
}

fn entries(b: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    (0..16).map(move |n| b + 3 * PAGE + n * 0x20..b + 3 * PAGE + (n + 1) * 0x20)
}

/// The games with notes on the pak, when it needs taking apart: there are several, or the only one is
/// a cartridge copy.
pub fn games(d: &[u8]) -> Vec<Game> {
    let Some(b) = base(d) else { return vec![] };
    let mut out: Vec<Game> = vec![];
    let whole = notes(d, b);
    for e in entries(b).map(|r| &d[r]) {
        if e[..4] == [0; 4] || e[6] != 0 || !(5..0x80).contains(&e[7]) {
            continue;
        }
        let copy = e.starts_with(EEPROM);
        if copy && !whole.iter().any(|n| n.code == EEPROM && n.pages[0] == usize::from(e[7])) {
            continue;
        }
        let of_game = |c: &[u8; 4]| c[..3] == e[..3];
        let alone = !copy && whole.iter().filter(|n| of_game(&n.code)).count() > 1 && super::tables::one_save_a_note(&e[..3]);
        let key = if copy || alone { e.to_vec() } else { e[..3].to_vec() };
        if out.iter().any(|g| g.key == key) {
            continue;
        }
        let code: String = e[..3].iter().map(|&c| if c.is_ascii_alphanumeric() { c as char } else { '?' }).collect();
        let title = e[0x10..0x20].iter().take_while(|&&c| c != 0).map(|&c| letter(c)).collect::<String>().trim().to_string();
        let mut name = if copy { format!("{title} (EEPROM)") } else { format!("{title} ({code})") }.trim().to_string();
        if out.iter().any(|g| g.name == name) {
            name = format!("{name} {}", out.len() + 1);
        }
        out.push(Game { name, key });
    }
    if out.len() == 1 && !out[0].key.starts_with(EEPROM) {
        out.clear();
    }
    out
}

/// The letters of the Controller Pak's own menu.
fn letter(c: u8) -> char {
    match c {
        0x10..=0x19 => (b'0' + c - 0x10) as char,
        0x1A..=0x33 => (b'A' + c - 0x1A) as char,
        0x34..=0x41 => b"!\"#'*+,-./:=?@"[usize::from(c - 0x34)] as char,
        _ => ' ',
    }
}

fn is_copy(d: &[u8], b: usize, g: &Game) -> Option<Vec<usize>> {
    let at = entries(b).position(|r| d[r] == g.key[..])?;
    let first = usize::from(d[b + 3 * PAGE + at * 0x20 + 7]);
    notes(d, b).into_iter().find(|n| n.code == EEPROM && n.pages[0] == first).map(|n| n.pages)
}

/// One game of the pak: the cartridge's EEPROM, or the pak with the other games' entries taken out.
pub fn game(d: &[u8], g: &Game) -> Option<Vec<u8>> {
    let b = base(d)?;
    if let Some(pages) = is_copy(d, b, g) {
        return Some(pages.iter().flat_map(|p| &d[b + p * PAGE..b + (p + 1) * PAGE]).copied().collect());
    }
    let mut out = d.to_vec();
    for r in entries(b).filter(|r| !d[r.clone()].starts_with(&g.key)) {
        out[r].fill(0);
    }
    Some(out)
}

/// Puts what `game` gave back into the pak.
pub fn put_game(outer: &[u8], g: &Game, inner: &[u8]) -> Result<Vec<u8>, String> {
    let b = base(outer).ok_or(problem!(Reread, "the Controller Pak no longer reads"))?;
    if let Some(pages) = is_copy(outer, b, g) {
        if inner.len() != pages.len() * PAGE {
            return Err(problem!(SameSize, "the save on the Controller Pak has to keep its size").into());
        }
        let mut out = outer.to_vec();
        for (p, part) in pages.iter().zip(inner.chunks(PAGE)) {
            out[b + p * PAGE..b + (p + 1) * PAGE].copy_from_slice(part);
        }
        return Ok(out);
    }
    if inner.len() != outer.len() {
        return Err(problem!(SameSize, "the Controller Pak has to keep its size").into());
    }
    let mut out = inner.to_vec();
    for r in entries(b).filter(|r| !outer[r.clone()].starts_with(&g.key)) {
        out[r.clone()].copy_from_slice(&outer[r]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_notes() {
        let d = build(&[(*b"NAAE", vec![1u8; 0x200]), (*b"NBBE", vec![2u8; 0x100])]);
        assert_eq!(base(&d), Some(0));
        let (codes, data) = take(&d, |c| c == b"NBBE", false).unwrap();
        assert_eq!(codes, vec![*b"NBBE"]);
        assert_eq!(data, vec![2u8; 0x100]);
        let out = put(&d, &[9u8; 0x100], |c| c == b"NBBE", false);
        assert_eq!(&out[7 * PAGE..8 * PAGE], &[9u8; 0x100][..]);
        assert_eq!(&out[5 * PAGE..7 * PAGE], &d[5 * PAGE..7 * PAGE]);
        let mut bad = d.clone();
        bad[0x3c] ^= 1;
        assert_eq!(base(&bad), None);
    }

    #[test]
    fn a_cut_off_dexdrive_file() {
        let pak = build(&[(*b"NAAE", vec![1u8; 0x200]), (*b"NBBE", vec![2u8; 0x100]), (*b"NAAP", vec![3u8; 0x200])]);
        let mut d = b"123-456-STD".to_vec();
        d.resize(0x1040, 0);
        d.extend(&pak[..8 * PAGE]);
        assert_eq!(base(&d), Some(0x1040));
        // The third note is behind the end.
        assert_eq!(notes(&d, 0x1040).len(), 2);
        let one = note(&d, &["NAA", "NBB"], 0x200).unwrap();
        assert_eq!(one, vec![1u8; 0x200]);
        assert_eq!(put_note(&d, &["NAA"], 0x200, &one), d);
        assert_eq!(note(&d, &["NBB"], 0x100).unwrap(), vec![2u8; 0x100]);
        assert!(note(&d, &["NBB"], 0x200).is_none());
    }

    #[test]
    fn every_game_of_a_pak() {
        let copy = [EEPROM[0], EEPROM[1], EEPROM[2], EEPROM[3]];
        let mut d = build(&[(*b"NAAE", vec![1u8; 0x200]), (*b"NBBE", vec![2u8; 0x100]), (*b"NAAP", vec![3u8; 0x100]), (copy, vec![4u8; 0x200])]);
        for (n, name) in [[0x1A, 0x0F, 0x10], [0x1B, 0, 0x1A], [0x1A, 0, 0], [0x1C, 0, 0]].iter().enumerate() {
            d[3 * PAGE + n * 0x20 + 0x10..][..3].copy_from_slice(name);
        }
        let all = games(&d);
        assert_eq!(all.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["A 0 (NAA)", "B (NBB)", "C (EEPROM)"]);
        for g in &all {
            assert_eq!(put_game(&d, g, &game(&d, g).unwrap()).unwrap(), d);
        }
        let one = game(&d, &all[0]).unwrap();
        assert_eq!((notes(&one, 0).len(), games(&one).len()), (2, 0));
        assert_eq!(game(&d, &all[2]).unwrap(), vec![4u8; 0x200]);
        let out = put_game(&d, &all[2], &[9u8; 0x200]).unwrap();
        assert_eq!(game(&out, &all[2]).unwrap(), vec![9u8; 0x200]);
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 0x200);
        assert!(put_game(&d, &all[2], &[9u8; 0x100]).is_err());
    }
}
