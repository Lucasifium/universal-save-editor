//! Hyperdimension Neptunia Re;Birth1, Re;Birth2 and Re;Birth3, and Superdimension Neptune VS Sega
//! Hard Girls (`dataNNNN.sav`, each game's always of one size, beside a `dataNNNN.savslot` of 884
//! bytes that keeps the save's MD5). The saves are plain data: the credits at a fixed place and a
//! table of character records (name, experience, level, HP and SP, and the last two again without
//! what the equipment adds). The Re;Birth1 offsets are facts taken from a public save-tools
//! repository; the code here is written for this editor.

use super::bytes::{u16_at, u32_at};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::TreeDoc;
use std::path::{Path, PathBuf};

pub const KIND: &str = "Hyperdimension Neptunia Re;Birth1 save";

struct Layout {
    kind: &'static str,
    len: usize,
    chars: usize,
    stride: usize,
    count: usize,
    /// Where the credits are and the most of them.
    credits: Option<(usize, i64)>,
    /// Places in a record.
    experience: usize,
    level: usize,
    hp: usize,
    sp: usize,
    top_level: u16,
    top_hp: i64,
    /// Re;Birth1 has shown both copies of HP and SP as one value from the start.
    one_hp: bool,
    /// The SP without equipment is shown beside the HP without it (0x10 after the SP, as the HP).
    base_sp: bool,
}

const LAYOUTS: [Layout; 4] = [
    Layout { kind: KIND, len: 794_136, chars: 0xF38, stride: 0x508, count: 12, credits: Some((0xF92C, 99_999_999)), experience: 0x20, level: 0x26, hp: 0x38, sp: 0x40, top_level: 999, top_hp: 999_999, one_hp: true, base_sp: false },
    Layout { kind: "Hyperdimension Neptunia Re;Birth2 save", len: 831_696, chars: 0xF38, stride: 0x508, count: 32, credits: Some((0xF930, 99_999_999)), experience: 0x20, level: 0x26, hp: 0x38, sp: 0x40, top_level: 999, top_hp: 99_999, one_hp: false, base_sp: true },
    Layout { kind: "Hyperdimension Neptunia Re;Birth3 save", len: 1_012_776, chars: 0xF3C, stride: 0x51C, count: 32, credits: Some((0xF6B0, 99_999_999)), experience: 0x20, level: 0x26, hp: 0x38, sp: 0x40, top_level: 999, top_hp: 99_999, one_hp: false, base_sp: true },
    Layout { kind: "Superdimension Neptune VS Sega Hard Girls save", len: 878_576, chars: 0xFBE, stride: 0x5F8, count: 16, credits: None, experience: 0x22, level: 0x28, hp: 0x3E, sp: 0x46, top_level: 99, top_hp: 99_999, one_hp: false, base_sp: false },
];

fn name_at(d: &[u8], l: &Layout, i: usize) -> Option<String> {
    let at = l.chars + i * l.stride;
    let raw = d.get(at..at + 16)?;
    let end = raw.iter().position(|c| *c == 0)?;
    let letters = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b' ' | b'.' | b'-' | b'\'');
    if end < 2 || !raw[0].is_ascii_alphanumeric() || !raw[..end].iter().all(letters) || raw[end..].iter().any(|c| *c != 0) {
        return None;
    }
    let level = u16_at(d, at + l.level)?;
    (1..=l.top_level).contains(&level).then(|| String::from_utf8_lossy(&raw[..end]).into_owned())
}

fn layout(d: &[u8]) -> Option<&'static Layout> {
    let l = LAYOUTS.iter().find(|l| l.len == d.len())?;
    name_at(d, l, 0)?;
    let credits = match l.credits {
        Some((at, most)) => i64::from(u32_at(d, at)?) <= most,
        None => true,
    };
    ((!l.one_hp || d[..2] == [0, 0]) && credits).then_some(l)
}

pub fn looks(d: &[u8]) -> bool {
    layout(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = layout(d).ok_or(problem!(OtherFile, "not a Hyperdimension Neptunia save"))?;
    let mut b = Builder::new(d);
    if let Some((at, most)) = l.credits {
        b.ranged(&["Party", "Credits"], at, Kind::U32, 0, most);
    }
    for i in 0..l.count {
        let Some(name) = name_at(d, l, i) else {
            // Re;Birth1 keeps fixed places; in the others the list ends at the first empty record.
            if l.one_hp { continue } else { break }
        };
        let at = l.chars + i * l.stride;
        let slot = format!("Slot {} - {}", i + 1, name);
        b.ranged(&["Characters", &slot, "Level"], at + l.level, Kind::U16, 1, l.top_level.into());
        b.ranged(&["Characters", &slot, "Experience"], at + l.experience, Kind::U32, 0, OPEN);
        b.ranged(&["Characters", &slot, "HP"], at + l.hp, Kind::U32, 1, l.top_hp);
        b.ranged(&["Characters", &slot, "SP"], at + l.sp, Kind::U32, 0, 99_999);
        if l.one_hp {
            b.mirror(&["Characters", &slot, "HP"], at + l.hp + 0x10);
            b.mirror(&["Characters", &slot, "SP"], at + l.sp + 0x10);
        } else {
            b.ranged(&["Characters", &slot, "HP without equipment"], at + l.hp + 0x10, Kind::U32, 1, l.top_hp);
            if l.base_sp {
                b.ranged(&["Characters", &slot, "SP without equipment"], at + l.sp + 0x10, Kind::U32, 0, 99_999);
            }
        }
    }
    Ok(b.finish(l.kind, Checksum::None).with_note(crate::i18n::tx("Close the game first. The MD5 kept in the .savslot file beside the save is written again for you.")))
}

/// After `dataNNNN.sav` is written: its MD5 in the `dataNNNN.savslot` beside it (0x18-0x27).
pub fn companions(path: &Path, bytes: &[u8]) -> Vec<(PathBuf, Vec<u8>)> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sav")) || !looks(bytes) {
        return vec![];
    }
    let slot = path.with_extension("savslot");
    let Ok(mut s) = std::fs::read(&slot) else { return vec![] };
    if s.len() != 884 || !s.starts_with(b"SAVE0001") {
        return vec![];
    }
    use md5::Digest;
    let sum = md5::Md5::digest(bytes);
    if s[0x18..0x28] == sum[..] {
        return vec![];
    }
    s[0x18..0x28].copy_from_slice(&sum);
    vec![(slot, s)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEN: usize = LAYOUTS[0].len;
    const CHARS: usize = LAYOUTS[0].chars;
    const STRIDE: usize = LAYOUTS[0].stride;
    const CREDITS: usize = 0xF92C;

    fn made() -> Vec<u8> {
        let mut d = vec![0u8; LEN];
        d[CREDITS..CREDITS + 4].copy_from_slice(&1234u32.to_le_bytes());
        for (i, n) in ["Player", "Compa"].iter().enumerate() {
            let at = CHARS + i * STRIDE;
            d[at..at + n.len()].copy_from_slice(n.as_bytes());
            d[at + 0x20..at + 0x24].copy_from_slice(&500u32.to_le_bytes());
            d[at + 0x26..at + 0x28].copy_from_slice(&7u16.to_le_bytes());
            for o in [0x38, 0x48] {
                d[at + o..at + o + 4].copy_from_slice(&900u32.to_le_bytes());
            }
            for o in [0x40, 0x50] {
                d[at + o..at + o + 4].copy_from_slice(&80u32.to_le_bytes());
            }
        }
        d
    }

    #[test]
    fn opens_and_edits_both_copies() {
        let d = made();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Characters/Slot 1 - Player/HP").unwrap(), 900);
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Characters/Slot 1 - Player/HP", serde_json::Value::from(1500)).unwrap();
        doc.set("/Party/Credits", serde_json::Value::from(99_999_999)).unwrap();
        assert!(doc.set("/Characters/Slot 1 - Player/Level", serde_json::Value::from(1000)).is_err());
        let out = doc.to_bytes().unwrap();
        for o in [0x38, 0x48] {
            assert_eq!(u32::from_le_bytes(out[CHARS + o..CHARS + o + 4].try_into().unwrap()), 1500);
        }
        assert_eq!(u32::from_le_bytes(out[CREDITS..CREDITS + 4].try_into().unwrap()), 99_999_999);
        assert_eq!(out.len(), d.len());
    }

    #[test]
    fn re_birth_2_holds_more_than_ten_million_credits() {
        let mut d = vec![0u8; LAYOUTS[1].len];
        let made = made();
        d[CHARS..CHARS + 2 * STRIDE].copy_from_slice(&made[CHARS..CHARS + 2 * STRIDE]);
        d[0xF930..0xF934].copy_from_slice(&24_000_000u32.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        doc.set("/Party/Credits", serde_json::Value::from(25_000_000)).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0xF930..0xF934], 25_000_000u32.to_le_bytes());
    }

    #[test]
    fn the_slot_file_follows_the_save() {
        use md5::Digest;
        let dir = std::env::temp_dir().join(format!("nep-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut slot = vec![0u8; 884];
        slot[..8].copy_from_slice(b"SAVE0001");
        std::fs::write(dir.join("data0001.savslot"), &slot).unwrap();
        let d = made();
        let out = companions(&dir.join("data0001.sav"), &d);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1[0x18..0x28], md5::Md5::digest(&d)[..]);
        assert!(companions(&dir.join("data0002.sav"), &d).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn other_files_are_not_taken() {
        assert!(!looks(&vec![0u8; LEN]));
        assert!(!looks(&made()[..1000]));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &made(), 30);
    }

    #[test]
    fn the_other_games_have_their_own_places() {
        for l in &LAYOUTS[1..] {
            let mut d = vec![0u8; l.len];
            for (i, n) in ["Player", "5pb.", "Mega Drive"].iter().enumerate() {
                let at = l.chars + i * l.stride;
                d[at..at + n.len()].copy_from_slice(n.as_bytes());
                d[at + l.level] = 12;
                d[at + l.experience..at + l.experience + 2].copy_from_slice(&700u16.to_le_bytes());
                d[at + l.hp..at + l.hp + 2].copy_from_slice(&900u16.to_le_bytes());
                d[at + l.hp + 0x10..at + l.hp + 0x12].copy_from_slice(&800u16.to_le_bytes());
            }
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.kind_name, l.kind);
            assert_eq!(doc.view["Characters"].as_object().unwrap().len(), 3, "{}", l.kind);
            assert_eq!(doc.view.pointer("/Characters/Slot 2 - 5pb./Experience").unwrap(), 700);
            doc.set("/Characters/Slot 3 - Mega Drive/HP", 1500.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            let at = l.chars + 2 * l.stride + l.hp;
            assert_eq!((u32_at(&out, at), u32_at(&out, at + 0x10)), (Some(1500), Some(800)));
            // Re;Birth2 and 3 show the SP without equipment as a value of its own.
            assert_eq!(doc.view.pointer("/Characters/Slot 3 - Mega Drive/SP without equipment").is_some(), l.base_sp, "{}", l.kind);
            if l.base_sp {
                doc.set("/Characters/Slot 3 - Mega Drive/SP without equipment", 640.into()).unwrap();
                let out = doc.to_bytes().unwrap();
                let sp = l.chars + 2 * l.stride + l.sp;
                assert_eq!((u32_at(&out, sp), u32_at(&out, sp + 0x10)), (Some(0), Some(640)));
            }
            assert!(doc.set("/Characters/Slot 1 - Player/Level", (l.top_level + 1).into()).is_err());
        }
    }
}
