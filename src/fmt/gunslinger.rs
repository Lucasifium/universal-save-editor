//! Call of Juarez: Gunslinger saves (`autosave.sav` and `plussave.sav`, packed with gzip): a run of
//! bare fields. The spare ammunition by kind comes first, then what Silas carries, then his level
//! and experience in front of the list of skills.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::u32_at;
use crate::tree::TreeDoc;

pub const KIND: &str = "Call of Juarez: Gunslinger save";

/// The ammunition kinds in their order in the save, and the most the fullest belt holds.
const AMMO: [(&str, i64); 8] =
    [("Pistol", 150), ("Revolver", 0), ("Rifle", 72), ("SubMachine", 0), ("Shotgun", 60), ("Sniper", 0), ("LightMachine", 0), ("Rocket", 0)];
const DYNAMITE: &[u8] = b"\x12\0Throwable_Dynamite\x04\0None";
const MOST_DYNAMITE: i64 = 8;

/// Where a text with its length in two bytes in front ends, if it is `name`.
fn after(d: &[u8], at: usize, name: &str) -> Option<usize> {
    let from = at + 2;
    let len = u16::from_le_bytes(d.get(at..from)?.try_into().ok()?);
    (usize::from(len) == name.len() && d.get(from..from + name.len())? == name.as_bytes()).then_some(from + name.len())
}

/// Where the count of each kind of ammunition is.
fn ammo(d: &[u8]) -> Option<Vec<usize>> {
    // Nothing uses the money of the earlier games; the number of kinds is behind it.
    let mut at = memchr::memmem::find(d, b"\x04\0cash")? + 24;
    if u32_at(d, at)? != AMMO.len() {
        return None;
    }
    at += 4;
    let mut out = vec![];
    for (name, _) in AMMO {
        let end = after(d, at, name)?;
        out.push(end + 6);
        at = end + 18;
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    (4096..65536).contains(&d.len()) && ammo(d).is_some()
}

struct Level {
    level: u32,
    /// Where the experience is.
    at: usize,
    next: u32,
}

/// The skills are numbered from 0 with a one behind each number; the level is in front of them.
fn level(d: &[u8]) -> Option<Level> {
    memchr::memmem::find_iter(d, b"\xff\xff\xff\xff").find_map(|mark| {
        let at = mark.checked_sub(8)?;
        let skills = mark + 18;
        let count = u32_at(d, skills)?;
        let numbered = (0..4).all(|i: u8| d.get(skills + 4 + 8 * usize::from(i)..).is_some_and(|s| s.starts_with(&[i, 0, 1, 0])));
        let level = u32::from(u16::from_le_bytes(d.get(at.checked_sub(2)?..at)?.try_into().ok()?));
        let next = u32_at(d, mark + 4)? as u32;
        let right = numbered && (4..200).contains(&count) && (1..100).contains(&level) && u32_at(d, at)? < next as usize && next < 10_000_000;
        right.then_some(Level { level, at, next })
    })
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let ammo = ammo(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "This is not a Call of Juarez: Gunslinger save"))?;
    let level = level(d).ok_or(problem!(Damaged, "The level in this Call of Juarez: Gunslinger save can't be read"))?;
    let mut b = Builder::new(d);
    b.info(&["Silas", "Level"], level.level);
    b.info(&["Silas", "Next level at"], level.next);
    // The game itself raises the level when the next points come in.
    b.ranged(&["Silas", "Experience"], level.at, Kind::I32, 0, i64::from(level.next) - 1);
    for ((name, most), at) in AMMO.into_iter().zip(ammo).filter(|x| x.0 .1 > 0) {
        b.ranged(&["Ammo", name], at, Kind::I32, 0, most);
    }
    if let Some(at) = memchr::memmem::find(d, DYNAMITE).map(|at| at + DYNAMITE.len() + 4).filter(|at| at + 4 <= d.len()) {
        b.ranged(&["Ammo", "Dynamite"], at, Kind::I32, 0, MOST_DYNAMITE);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0xff; 4];
        d.resize(224, 0);
        d.extend(b"\x04\0cash");
        d.extend([0; 18]);
        d.extend(8u32.to_le_bytes());
        for (name, most) in AMMO {
            d.extend((name.len() as u16).to_le_bytes());
            d.extend(name.bytes());
            d.extend([0; 6]);
            d.extend((most as u32 / 2).to_le_bytes());
            d.extend([0; 8]);
        }
        d.extend(DYNAMITE);
        d.extend([0, 0, 0, 0, 5, 0, 0, 0]);
        d.extend(16u16.to_le_bytes());
        for v in [144_150u32, 1, u32::MAX, 163_150] {
            d.extend(v.to_le_bytes());
        }
        d.extend([16, 0, 0, 0, 0, 0, 3, 0, 0, 0]);
        d.extend(29u32.to_le_bytes());
        for i in 0..29 {
            d.extend([i, 0, 1, 0, 0, 0, 0, 0]);
        }
        d.resize(11_000, 0);
        d
    }

    #[test]
    fn experience_and_ammo_change() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Silas/Level").unwrap(), 16);
        assert!(doc.set("/Silas/Experience", 163_150.into()).is_err());
        doc.set("/Silas/Experience", 163_149.into()).unwrap();
        doc.set("/Ammo/Rifle", 72.into()).unwrap();
        doc.set("/Ammo/Dynamite", 8.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Silas/Experience").unwrap(), 163_149);
        assert_eq!(again.view.pointer("/Ammo/Rifle").unwrap(), 72);
        assert_eq!(again.view.pointer("/Ammo/Pistol").unwrap(), 75);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&[0; 11_000]));
        assert!(parse(&save()[..5000]).is_ok());
        assert!(parse(&save()[..400]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
