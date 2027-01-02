//! Worms 3D and Worms Forts: Under Siege saves (`SaveGame.xom`), in the container of the later
//! games: one object for everything that has to be unlocked, with its name, its group and whether
//! it is still locked. The `defsave.xom` that comes with Worms 3D has every lock closed. The
//! GameCube game keeps the same file behind the banner and icon of its `.gci`, under a CRC-32.

use super::bytes::{size_be_at, u32_be_at};
use super::fields::{Builder, Checksum};
use super::sums::crc32_msb;
use super::uprops::u32_at;
use super::worms_xom::{label, short, File};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

pub const WORMS_3D: &str = "Worms 3D save";
pub const FORTS: &str = "Worms Forts: Under Siege save";

const GROUPS_3D: [(usize, &str); 6] =
    [(2, "Weapons"), (5, "Maps"), (3, tx("Challenges")), (1, tx("Game styles")), (0, tx("Voices")), (4, tx("Wormapedia"))];
const LEVELS: usize = 100;
/// The games have about 120.
const MOST_LOCKS: usize = 1000;
const GROUPS_FORTS: [(usize, &str); 9] = [
    (2, "Weapons"),
    (LEVELS, tx("Missions")),
    (5, "Maps"),
    (6, tx("Hats")),
    (7, tx("Flags")),
    (8, tx("Gravestones")),
    (1, tx("Game styles")),
    (0, tx("Voices")),
    (4, tx("Fortapedia")),
];
const ERAS: [(&str, &str); 4] = [("E", "Egyptian"), ("G", "Greek"), ("M", "Medieval"), ("O", "Oriental")];

struct Lock {
    group: usize,
    name: String,
    /// Where the byte is that is 1 while the lock is closed.
    at: usize,
}

/// A name in a table of texts and the group after it, and where both end.
fn named(d: &[u8], o: &Range<usize>, from: usize, texts: &[&[u8]]) -> Option<(String, usize, usize)> {
    let (n, end) = short(d.get(..o.end)?, from)?;
    let text = *texts.get(n)?;
    let name = match std::str::from_utf8(text).ok()?.split('.').collect::<Vec<_>>()[..] {
        ["FE", "B", "Name", era, mission] => format!("{} {}", ERAS.iter().find(|e| e.0 == era)?.1, mission.replace("Mission", "")),
        _ => label(text)?,
    };
    let name = match name.trim_end_matches(" Title").trim_end_matches("Title").trim_end() {
        "Bridge K" => "Bridge Kit",
        "EQuake" => "Earthquake",
        "SSheep" => "Super Sheep",
        "Allaction" => "All Action",
        "LOTL" => "Lady of the Lake",
        "Uther PT" => "Uther Pendragon",
        name => name,
    };
    // Some are written in small letters: `chute1`, `egyptian1`.
    let mut letters = name.chars();
    let name: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
    Some((name, u32_at(d, end)?, end + 4))
}

fn locks(file: &File, d: &[u8]) -> Option<(bool, Vec<Lock>)> {
    // The later games' saves, which have a shop, are read elsewhere.
    if file.number("WXFE.Shop.Balance").is_some() {
        return None;
    }
    let mut out = vec![];
    let early = file.of(b"LockedContainer");
    for o in early {
        let (name, group, end) = named(d, o, o.start + 1, &file.texts)?;
        if end != o.end {
            return None;
        }
        out.push(Lock { group, name, at: o.start });
    }
    for o in file.of(b"Lock") {
        let (name, group, end) = named(d, o, o.start, &file.texts)?;
        if end + 2 != o.end {
            return None;
        }
        out.push(Lock { group, name, at: end + 1 });
    }
    for o in file.of(b"LevelLock") {
        let (name, _, end) = named(d, o, o.start + 8, &file.texts)?;
        if end + 2 != o.end {
            return None;
        }
        out.push(Lock { group: LEVELS, name, at: end + 1 });
    }
    ((1..=MOST_LOCKS).contains(&out.len()) && out.iter().all(|l| d[l.at] < 2)).then_some((!early.is_empty(), out))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"MOIK") && File::new(d).is_some_and(|f| locks(&f, d).is_some())
}

fn put(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (at, open) in changes {
        let at: usize = at.parse().map_err(|_| problem!(Lost, "This value has no place in the save"))?;
        *d.get_mut(at).ok_or(problem!(Lost, "This value has no place in the save"))? = u8::from(open != "true");
    }
    Ok(())
}

/// What stands before the save in a `.gci`: the head of the memory card, then the checksum of
/// everything after it, the length of the front part and the length of the save.
const CARD: usize = 0x40;

/// Where the save is in a GameCube file.
fn gamecube(d: &[u8]) -> Option<Range<usize>> {
    if !d.starts_with(b"GWM") {
        return None;
    }
    let at = CARD.checked_add(size_be_at(d, CARD + 4)?)?;
    let end = at.checked_add(size_be_at(d, CARD + 8)?)?;
    (at > CARD + 12 && end <= d.len()).then_some(at..end)
}

pub fn looks_gamecube(d: &[u8]) -> bool {
    gamecube(d).is_some_and(|r| File::read(&d[r.clone()], true).is_some_and(|f| locks(&f, &d[r.clone()]).is_some()) && u32_be_at(d, CARD) == Some(crc32_msb(0, &d[CARD + 4..r.end])))
}

pub fn parse_gamecube(d: &[u8]) -> Result<TreeDoc, String> {
    let r = gamecube(d).ok_or(problem!(OtherFile, "This is not a Worms save"))?;
    read(&d[r], Some(d))
}

/// The edited save back in its GameCube file.
fn onto_card(file: &[u8], save: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    if let Some(r) = gamecube(file).filter(|r| r.len() == save.len()) {
        out[r.clone()].copy_from_slice(save);
        let sum = crc32_msb(0, &out[CARD + 4..r.end]);
        out[CARD..CARD + 4].copy_from_slice(&sum.to_be_bytes());
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    read(d, None)
}

fn read(d: &[u8], card: Option<&[u8]>) -> Result<TreeDoc, String> {
    let file = File::read(d, card.is_some()).ok_or(problem!(OtherFile, "This is not a Worms save"))?;
    let (early, locks) = locks(&file, d).ok_or(problem!(Nothing, "This Worms save has nothing to unlock"))?;
    let groups: &[(usize, &str)] = if early { &GROUPS_3D } else { &GROUPS_FORTS };
    let mut b = Builder::new(d);
    let mut seen = HashSet::new();
    let (mut open, mut all) = (0, 0);
    for (number, group) in groups {
        for lock in locks.iter().filter(|l| l.group == *number) {
            let mut name = lock.name.clone();
            for n in 2.. {
                if seen.insert((number, name.clone())) {
                    break;
                }
                name = format!("{} ({n})", lock.name);
            }
            let is_open = d[lock.at] == 0;
            all += 1;
            open += u32::from(is_open);
            b.choose_at(&[group, &name, "Unlocked"], is_open, lock.at.to_string());
        }
    }
    b.info(&["Progress", tx("Unlocked")], format!("{open} / {all}"));
    if let Some(card) = card {
        b.inside(card, onto_card);
    }
    Ok(b.finish_with(if early { WORMS_3D } else { FORTS }, Checksum::None, Some(put)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(classes: &[(&str, &[&[u8]])], texts: &[&str]) -> Vec<u8> {
        let mut d = b"MOIK\0\0\0\x02".to_vec();
        d.resize(64, 0);
        d[24] = classes.len() as u8;
        d[28] = classes.iter().map(|c| c.1.len() as u8).sum();
        for (name, objects) in classes {
            let mut row = b"TYPE".to_vec();
            row.resize(64, 0);
            row[8] = objects.len() as u8;
            row[32..32 + name.len()].copy_from_slice(name.as_bytes());
            d.extend(row);
        }
        d.extend([0; 32]);
        let table: Vec<u8> = texts.iter().flat_map(|t| [t.as_bytes(), b"\0"].concat()).collect();
        d.extend(b"STRS");
        d.extend((texts.len() as u32).to_le_bytes());
        d.extend((table.len() as u32).to_le_bytes());
        let mut at = 0u32;
        for t in texts {
            d.extend(at.to_le_bytes());
            at += t.len() as u32 + 1;
        }
        d.extend(table);
        for o in classes.iter().flat_map(|c| c.1) {
            d.extend(b"CTNR\0\0\0");
            d.extend(*o);
        }
        d
    }

    fn early() -> Vec<u8> {
        save(
            &[("LockedContainer", &[&[1, 1, 5, 0, 0, 0], &[0, 2, 2, 0, 0, 0], &[1, 3, 0, 0, 0, 0]])],
            &["", "Text.Level.FunFair", "FE.Tip.BridgeK", "SoundBank.FrenchLover"],
        )
    }

    #[test]
    fn worms_3d_unlocks_open_and_close() {
        let d = early();
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, WORMS_3D);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Progress"]["Unlocked"], "1 / 3");
        assert_eq!((&doc.view["Maps"]["Fun Fair"]["Unlocked"], &doc.view["Weapons"]["Bridge Kit"]["Unlocked"]), (&false.into(), &true.into()));
        doc.set("/Voices/French Lover/Unlocked", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(parse(&out).unwrap().view["Progress"]["Unlocked"], "2 / 3");
    }

    #[test]
    fn worms_3d_on_the_gamecube() {
        let mut save = early();
        let own = save.len();
        // The end of a longer save that was there before.
        save.extend(b"CTNR\0\0\0\x01\x01\x05\0\0\0");
        let mut d = b"GWME51\0\0Worms3DSave".to_vec();
        d.resize(CARD + 4, 0);
        d.extend(0x2Cu32.to_be_bytes());
        d.extend((save.len() as u32).to_be_bytes());
        d.resize(CARD + 0x2C, 1);
        d.extend(&save);
        d.resize(d.len() + 40, 0);
        let sum = crc32_msb(0, &d[CARD + 4..CARD + 0x2C + save.len()]);
        d[CARD..CARD + 4].copy_from_slice(&sum.to_be_bytes());
        let mut doc = reader::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, WORMS_3D);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Progress"]["Unlocked"], "1 / 3");
        doc.set("/Voices/French Lover/Unlocked", true.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert!(looks_gamecube(&out));
        assert_eq!(out[CARD + 0x2C + own..], d[CARD + 0x2C + own..]);
        assert_eq!(parse_gamecube(&out).unwrap().view["Progress"]["Unlocked"], "2 / 3");
    }

    #[test]
    fn forts_missions_have_names() {
        let lock: &[&[u8]] = &[&[1, 7, 0, 0, 0, 0, 1]];
        let levels: &[&[u8]] = &[&[3, 0, 0, 0, 0, 0, 0, 0, 2, 5, 0, 0, 0, 0, 0], &[3, 0, 0, 0, 0, 0, 0, 0, 3, 5, 0, 0, 0, 0, 1]];
        let d = save(&[("Lock", lock), ("LevelLock", levels)], &["", "FE.Flag.Greek1", "FE.B.Name.E.Mission1", "Text.Level.deathmatch2"]);
        let doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, FORTS);
        assert_eq!(doc.view["Missions"], serde_json::json!({"Egyptian 1": {"Unlocked": true}, "Deathmatch 2": {"Unlocked": false}}));
        assert_eq!(doc.view["Flags"]["Greek 1"]["Unlocked"], false);
    }

    #[test]
    fn broken_files_are_refused() {
        let d = early();
        for n in [0, 40, 100, d.len() - 3] {
            assert!(!looks(&d[..n]));
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SaveGame.xom", &early(), 20);
    }
}
