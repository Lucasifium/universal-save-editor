//! Alien Shooter: Vengeance and Alien Shooter 2 keep each mission's soldier in a plain text
//! file (`10.cfg`). A small file beside it (`10_hashcmpgn.cfg`) lists the files it covers, one
//! path per line, and ends with a CRC-32 of all of them in that order. It is worked out again
//! when the soldier is saved. This CRC starts at zero and isn't inverted at the end.

use std::path::{Path, PathBuf};

fn crc(sum: u32, data: &[u8]) -> u32 {
    data.iter().fold(sum, |sum, b| (0..8).fold(sum ^ u32::from(*b), |c, _| (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())))
}

/// The last part of a Windows path.
fn file_name(path: &[u8]) -> &[u8] {
    path.rsplit(|b| matches!(b, b'\\' | b'/')).next().unwrap_or(path)
}

/// `list` with its CRC worked out over the files it names. `None` when it doesn't name `own`,
/// a file can't be read, or the CRC is right already.
fn sealed(list: &[u8], own: &str, bytes: &[u8], read: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let end = list.trim_ascii_end().len();
    let at = list[..end].iter().rposition(|b| *b == b'\n')? + 1;
    list[at..end].iter().all(u8::is_ascii_digit).then_some(())?;
    let (mut sum, mut found) = (0, false);
    for line in list[..at].split(|b| *b == b'\n').map(<[u8]>::trim_ascii).filter(|l| !l.is_empty()) {
        let name = std::str::from_utf8(file_name(line)).ok()?;
        if name.eq_ignore_ascii_case(own) {
            found = true;
            sum = crc(sum, bytes);
        } else {
            sum = crc(sum, &read(name)?);
        }
    }
    let new = [&list[..at], sum.to_string().as_bytes(), &list[end..]].concat();
    (found && new != list).then_some(new)
}

/// After a mission's soldier is written: the check files beside it that cover it.
pub fn companions(path: &Path, bytes: &[u8]) -> Vec<(PathBuf, Vec<u8>)> {
    let Some(own) = path.file_name().and_then(|n| n.to_str()) else { return vec![] };
    let Some(stem) = own.to_ascii_lowercase().strip_suffix(".cfg").map(str::to_string) else { return vec![] };
    let number = stem.split('_').next().unwrap_or_default();
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return vec![];
    }
    // Windows does not tell capital letters apart, so a name can be spelled another way in the list.
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let names: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    let beside = |name: &str| names.iter().find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)));
    let read = |name: &str| std::fs::read(beside(name)?).ok();
    ["hashcmpgn", "hashsurv"]
        .iter()
        .filter_map(|kind| {
            let list = beside(&format!("{number}_{kind}.cfg"))?;
            Some((list.clone(), sealed(&std::fs::read(list).ok()?, own, bytes, read)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_covers_every_listed_file_in_order() {
        assert_eq!(crc(0, b"123456789"), 0x2DFD_2D88);
        let quest = |name: &str| (name == "10_quest.cfg").then(|| b"Quest=1_1_0\r\n".to_vec());
        let list = b"Saves\\Profile0\\10.cfg\r\nSaves\\Profile0\\10_quest.cfg\r\n1\r\n";
        let new = sealed(list, "10.cfg", b"Money=5\r\n", quest).unwrap();
        let sum = crc(0, b"Money=5\r\nQuest=1_1_0\r\n");
        assert_eq!(new, format!("Saves\\Profile0\\10.cfg\r\nSaves\\Profile0\\10_quest.cfg\r\n{sum}\r\n").as_bytes());
        assert_eq!(sealed(&new, "10.cfg", b"Money=5\r\n", quest), None, "right already");
        assert_eq!(sealed(list, "11.cfg", b"Money=5\r\n", quest), None, "covers another mission");
        assert_eq!(sealed(list, "10.cfg", b"Money=5\r\n", |_| None), None, "a listed file is missing");
    }
}
