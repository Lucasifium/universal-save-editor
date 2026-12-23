//! Battery and memory card saves as cheat cartridges and card tools export them, each with a
//! header of its own in front of the game's data:
//!
//! * GameShark / SharkPort for the Game Boy Advance (`.sps`, `.xps`): four texts, the size, 28
//!   bytes naming the cartridge, the data and a sum over the last two.
//! * GameShark SP (`.gsv`): 0x430 bytes of header with the data's CRC-16 at 0x20.
//! * GameCube GameSaves (`.gcs`, 0x110 bytes in front) and Datel MaxDrive (`.sav`, 0x80 bytes),
//!   both with the card's directory entry next, as in a `.gci`.
//! * InterAct DexDrive for the Nintendo 64 (`.n64`): 0x1040 bytes before the Controller Pak.
//!
//! Layouts after the documentation of mGBA and Dolphin, checked on real files.

/// Which file it is; for the GBA one, whether its sum takes the bytes as signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    SharkPort { data: usize, signed: bool },
    GameSharkSp,
    GameSaves,
    MaxDrive,
    DexDrive,
}

const GSV_HEADER: usize = 0x430;
const GCS_HEADER: usize = 0x110;
const MAXDRIVE_HEADER: usize = 0x80;
const DEX_HEADER: usize = 0x1040;
/// A GameCube directory entry, and the size of a card block.
const ENTRY: usize = 0x40;
const GC_BLOCK: usize = 0x2000;
const CARTRIDGE: usize = 0x1C;

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::SharkPort { .. } => "Game Boy Advance save (GameShark, SharkPort)",
            Kind::GameSharkSp => "Game Boy Advance save (.gsv, GameShark SP)",
            Kind::GameSaves => "GameCube save (.gcs, GameSaves)",
            Kind::MaxDrive => "GameCube save (.sav, MaxDrive)",
            Kind::DexDrive => "Nintendo 64 Controller Pak (.n64, DexDrive)",
        }
    }

    fn header(self) -> usize {
        match self {
            Kind::SharkPort { data, .. } => data,
            Kind::GameSharkSp => GSV_HEADER,
            Kind::GameSaves => GCS_HEADER,
            Kind::MaxDrive => MAXDRIVE_HEADER,
            Kind::DexDrive => DEX_HEADER,
        }
    }
}

fn le32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn put32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn sharkport_sum(d: &[u8], signed: bool) -> u32 {
    d.iter().fold(0u32, |s, &b| {
        let v = if signed { b as i8 as u32 } else { u32::from(b) };
        s.wrapping_add(v << (s % 24))
    })
}

fn crc16(d: &[u8]) -> u32 {
    let c = d.iter().fold(0xFFFFu16, |c, &b| (0..8).fold(c ^ u16::from(b) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }));
    u32::from(c)
}

fn sharkport(d: &[u8]) -> Option<Kind> {
    // The version tells a GBA save from the PlayStation 2 ones, which start the same way.
    if !d.starts_with(b"\x0d\0\0\0SharkPortSave\0\0\x0f\0") {
        return None;
    }
    let mut at = 21usize;
    for _ in 0..3 {
        at = (at + 4).checked_add(le32(d, at)? as usize).filter(|&a| a < d.len())?;
    }
    let size = le32(d, at)? as usize;
    let body = d.get(at + 4..(at + 4).checked_add(size)?)?;
    let data = at + 4 + CARTRIDGE;
    if size <= CARTRIDGE || d.len() != at + 8 + size {
        return None;
    }
    let sum = le32(d, at + 4 + size)?;
    [true, false].into_iter().find(|&s| sharkport_sum(body, s) == sum).map(|signed| Kind::SharkPort { data, signed })
}

fn kind(d: &[u8]) -> Option<Kind> {
    if let Some(k) = sharkport(d) {
        return Some(k);
    }
    if d.starts_with(b"ADVSAVEG") && d.len() > GSV_HEADER && le32(d, 0x20) == Some(crc16(&d[GSV_HEADER..])) {
        return Some(Kind::GameSharkSp);
    }
    let card = |header: usize| d.len() > header + ENTRY && (d.len() - header - ENTRY) % GC_BLOCK == 0;
    if d.starts_with(b"GCSAVE") && card(GCS_HEADER) {
        return Some(Kind::GameSaves);
    }
    if d.starts_with(b"DATELGC_SAVE") && card(MAXDRIVE_HEADER) {
        return Some(Kind::MaxDrive);
    }
    (d.starts_with(b"123-456-STD") && d.len() == DEX_HEADER + 0x8000).then_some(Kind::DexDrive)
}

/// The save inside, as an emulator keeps it: the battery file, the `.gci`, or the `.mpk`.
pub fn open(d: &[u8]) -> Option<(Kind, Vec<u8>)> {
    let k = kind(d)?;
    let mut inner = d[k.header()..].to_vec();
    match k {
        Kind::SharkPort { .. } => inner.truncate(inner.len() - 4),
        Kind::GameSaves | Kind::MaxDrive => {
            if k == Kind::MaxDrive {
                // The entry's half words after the name are kept the other way round.
                for at in [6].into_iter().chain((0x2C..ENTRY).step_by(2)) {
                    inner.swap(at, at + 1);
                }
                inner[0x28..0x2C].reverse();
            }
            // GameSaves always writes one block here.
            let blocks = ((inner.len() - ENTRY) / GC_BLOCK) as u16;
            inner[0x38..0x3A].copy_from_slice(&blocks.to_be_bytes());
        }
        _ => {}
    }
    Some((k, inner))
}

/// Other sizes a Game Boy Advance save may really have, smallest first. The cartridge copies 64 KiB
/// whatever the game has: a smaller battery comes repeated or with blank space after it, and a
/// Pokémon game's 128 KiB are cut in half.
pub fn sizes(k: Kind, inner: &[u8]) -> Vec<Vec<u8>> {
    if !matches!(k, Kind::SharkPort { .. } | Kind::GameSharkSp) {
        return vec![];
    }
    let mut out: Vec<Vec<u8>> = [0x200, 0x2000, 0x8000]
        .into_iter()
        .filter(|&n| n < inner.len() && inner.len() % n == 0)
        .filter(|&n| repeats(inner, n) || n > 0x200 && matches!(inner[n], 0 | 0xFF) && inner[n..].iter().all(|b| *b == inner[n]))
        .map(|n| inner[..n].to_vec())
        .collect();
    if inner.len() == 0x10000 {
        out.push([inner, &[0xFF; 0x10000]].concat());
    }
    out
}

fn repeats(d: &[u8], n: usize) -> bool {
    d.chunks(n).all(|c| *c == d[..n])
}

pub fn close(k: Kind, original: &[u8], inner: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = original.to_vec();
    let from = k.header();
    let entry = if matches!(k, Kind::GameSaves | Kind::MaxDrive) { ENTRY } else { 0 };
    let end = if matches!(k, Kind::SharkPort { .. }) { out.len() - 4 } else { out.len() };
    let room = end - from;
    let (inner, rest) = inner.split_at(inner.len().min(room));
    if inner.len() < entry || inner.is_empty() || room % inner.len() != 0 || rest.iter().any(|b| *b != 0xFF) {
        return Err("a save in this kind of file keeps its size".into());
    }
    if inner.len() < room && repeats(&original[from..end], inner.len()) {
        out[from..end].chunks_mut(inner.len()).for_each(|c| c.copy_from_slice(inner));
    } else {
        // The directory entry stays as the file had it.
        out[from + entry..from + inner.len()].copy_from_slice(&inner[entry..]);
    }
    match k {
        Kind::SharkPort { data, signed } => {
            let sum = sharkport_sum(&out[data - CARTRIDGE..end], signed);
            put32(&mut out, end, sum);
        }
        Kind::GameSharkSp => {
            let sum = crc16(&out[GSV_HEADER..]);
            put32(&mut out, 0x20, sum);
        }
        _ => {}
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A changed save opens again as what was written, and an unchanged one is the same file.
    fn both_ways(file: &[u8], label: &str) {
        let (k, mut inner) = open(file).unwrap();
        assert!(k.label().contains(label));
        assert_eq!(close(k, file, &inner).unwrap(), file);
        let last = inner.len() - 1;
        inner[last] ^= 0x5A;
        let out = close(k, file, &inner).unwrap();
        assert_eq!(open(&out).unwrap(), (k, inner.clone()));
        assert!(close(k, file, &inner[..last]).is_err());
    }

    #[test]
    fn gba_exports() {
        for signed in [true, false] {
            let mut f = b"\x0d\0\0\0SharkPortSave\0\0\x0f\0".to_vec();
            for text in ["GAME", "01/02/2003", ""] {
                f.extend((text.len() as u32).to_le_bytes());
                f.extend(text.as_bytes());
            }
            let body: Vec<u8> = (0..CARTRIDGE + 512).map(|i| (i * 7) as u8).collect();
            f.extend((body.len() as u32).to_le_bytes());
            f.extend(&body);
            f.extend(sharkport_sum(&body, signed).to_le_bytes());
            assert!(matches!(open(&f), Some((Kind::SharkPort { signed: s, .. }, _)) if s == signed));
            both_ways(&f, "SharkPort");
            // A PlayStation 2 save of the same tool is left to its own reader.
            f[19] = 0;
            assert!(open(&f).is_none());
        }
        let mut g = vec![0u8; GSV_HEADER + 512];
        g[..8].copy_from_slice(b"ADVSAVEG");
        let sum = crc16(&g[GSV_HEADER..]);
        put32(&mut g, 0x20, sum);
        both_ways(&g, "GameShark SP");
        g[GSV_HEADER] = 1;
        assert!(open(&g).is_none());
    }

    #[test]
    fn gba_saves_smaller_and_larger_than_the_export() {
        let small: Vec<u8> = (0..0x2000).map(|i| (i % 251) as u8).collect();
        let mut g = [vec![0u8; GSV_HEADER], small.repeat(8)].concat();
        g[..8].copy_from_slice(b"ADVSAVEG");
        for blank in [false, true] {
            if blank {
                g[GSV_HEADER + 0x2000..].fill(0xFF);
            }
            let sum = crc16(&g[GSV_HEADER..]);
            put32(&mut g, 0x20, sum);
            let (k, inner) = open(&g).unwrap();
            let sizes = sizes(k, &inner);
            assert_eq!(sizes[0], small);
            assert_eq!(sizes.last().unwrap().len(), 0x20000);
            for mut s in sizes {
                assert_eq!(close(k, &g, &s).unwrap(), g);
                s[5] = 99;
                let out = open(&close(k, &g, &s).unwrap()).unwrap().1;
                assert_eq!((out[5], out[0x2005] == 99), (99, !blank && s.len() == 0x2000));
            }
        }
    }

    #[test]
    fn gamecube_and_n64_exports() {
        let mut entry = [0u8; ENTRY];
        entry[..8].copy_from_slice(b"GMSE01\xFF\x02");
        entry[0x38] = 0;
        entry[0x39] = 1;
        let data = vec![3u8; 2 * GC_BLOCK];
        let mut gcs = vec![0u8; GCS_HEADER];
        gcs[..6].copy_from_slice(b"GCSAVE");
        gcs.extend(entry);
        gcs.extend(&data);
        both_ways(&gcs, ".gcs");
        assert_eq!(open(&gcs).unwrap().1[0x38..0x3A], [0, 2]);

        let mut max = vec![0u8; MAXDRIVE_HEADER];
        max[..12].copy_from_slice(b"DATELGC_SAVE");
        entry[6..8].copy_from_slice(&[2, 0xFF]);
        entry[0x3A..0x3E].copy_from_slice(&[1, 2, 3, 4]);
        max.extend(entry);
        max.extend(&data);
        both_ways(&max, "MaxDrive");
        let gci = open(&max).unwrap().1;
        assert_eq!((&gci[..8], &gci[0x3A..0x3E]), (&b"GMSE01\xFF\x02"[..], &[2, 1, 4, 3][..]));

        let mut dex = vec![0u8; DEX_HEADER + 0x8000];
        dex[..11].copy_from_slice(b"123-456-STD");
        both_ways(&dex, "DexDrive");
    }
}
