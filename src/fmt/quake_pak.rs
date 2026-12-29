//! Quake II (2023) saves: a `.pak` archive (gzipped by the game) with the levels of the unit and
//! `game.ssv`, the player's own data, as JSON text. Only `game.ssv` is opened; every other entry is
//! kept as it is.

const ENTRY: &[u8] = b"game.ssv";
/// A directory entry: a name of 56 bytes, then where the file starts and how long it is.
const RECORD: usize = 64;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The directory's place and the record of `game.ssv` in it.
fn find(d: &[u8]) -> Option<(usize, usize, usize)> {
    if !d.starts_with(b"PACK") {
        return None;
    }
    let (dir, len) = (u32_at(d, 4)?, u32_at(d, 8)?);
    if len % RECORD != 0 || dir.checked_add(len)? > d.len() {
        return None;
    }
    let record = (dir..dir + len).step_by(RECORD).find(|&r| d[r..r + 56].split(|&b| b == 0).next() == Some(ENTRY))?;
    let (at, size) = (u32_at(d, record + 56)?, u32_at(d, record + 60)?);
    (at.checked_add(size)? <= d.len()).then_some((dir, len, record))
}

pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let (_, _, record) = find(d)?;
    let (at, size) = (u32_at(d, record + 56)?, u32_at(d, record + 60)?);
    let body = &d[at..at + size];
    // The first Quake II kept the player in a binary file of the same name.
    body.trim_ascii_start().starts_with(b"{").then(|| body.to_vec())
}

/// The archive with `game.ssv` replaced; whatever followed it moves along.
pub fn close(archive: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "This Quake II archive is damaged".to_string();
    let (dir, len, record) = find(archive).ok_or_else(bad)?;
    let (at, size) = (u32_at(archive, record + 56).ok_or_else(bad)?, u32_at(archive, record + 60).ok_or_else(bad)?);
    let mut out = [&archive[..at], data, &archive[at + size..]].concat();
    let moved = |old: usize| if old >= at + size { old - size + data.len() } else { old };
    let put = |out: &mut Vec<u8>, pos: usize, v: usize| -> Result<(), String> {
        let v = u32::try_from(v).map_err(|_| bad())?;
        out.get_mut(pos..pos + 4).ok_or_else(bad)?.copy_from_slice(&v.to_le_bytes());
        Ok(())
    };
    let new_dir = moved(dir);
    put(&mut out, 4, new_dir)?;
    for old in (dir..dir + len).step_by(RECORD) {
        let new = new_dir + (old - dir);
        let start = u32_at(archive, old + 56).ok_or_else(bad)?;
        put(&mut out, new + 56, if old == record { start } else { moved(start) })?;
        if old == record {
            put(&mut out, new + 60, data.len())?;
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An archive with a level, the player's file and another level behind it.
    pub(crate) fn sample(player: &[u8]) -> Vec<u8> {
        let files: [(&[u8], &[u8]); 3] = [(b"a.sav", b"one"), (ENTRY, player), (b"b.sav", b"three")];
        let mut out = b"PACK\0\0\0\0\0\0\0\0".to_vec();
        let mut dir = Vec::new();
        for (name, body) in files {
            let mut record = [0; RECORD];
            record[..name.len()].copy_from_slice(name);
            record[56..60].copy_from_slice(&(out.len() as u32).to_le_bytes());
            record[60..].copy_from_slice(&(body.len() as u32).to_le_bytes());
            dir.extend(record);
            out.extend(body);
        }
        let (at, len) = (out.len() as u32, dir.len() as u32);
        out[4..8].copy_from_slice(&at.to_le_bytes());
        out[8..12].copy_from_slice(&len.to_le_bytes());
        out.extend(dir);
        out
    }

    #[test]
    fn player_file_grows_and_shrinks() {
        let d = sample(b"{\"health\":50}");
        assert_eq!(open(&d).unwrap(), b"{\"health\":50}");
        assert_eq!(close(&d, b"{\"health\":50}").unwrap(), d);
        for player in [&b"{\"health\":100}"[..], b"{}"] {
            assert_eq!(close(&d, player).unwrap(), sample(player));
        }
        assert!(open(&sample(b"Oct 16 1998")).is_none());
        for n in 0..d.len() {
            let _ = open(&d[..n]);
        }
    }
}
