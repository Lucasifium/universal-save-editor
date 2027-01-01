//! AMID EVIL saves (`Latest.save` and `.AESAVE`, unpacked by `uepack`): every property is its name,
//! where its value ends (without the size in front of the file) and the value itself.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{text, u32_at};
use crate::tree::TreeDoc;

pub const KIND: &str = "AMID EVIL save";
const CLASS: &[u8] = b"/Game/Blueprints/GameMode/AE_SaveObject.AE_SaveObject_C\0";

/// The properties of the player, their names and the most the game holds, from the AMID EVIL wiki.
/// The soul meter is longer on the harder difficulties; 75 fills the shortest one.
const VALUES: [(&str, &str, i64); 6] = [
    ("PlayerHealth", "Health", 200),
    ("PlayerSoulPoints", "Souls", 75),
    ("PlayerBlueMana", "Blue mana", 250),
    ("PlayerGreenMana", "Green mana", 100),
    ("PlayerRedMana", "Orange mana", 50),
    ("PlayerPurpleMana", "Purple mana", 20),
];

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0) == Some(d.len().wrapping_sub(4)) && d.get(..256).is_some_and(|h| memchr::memmem::find(h, CLASS).is_some())
}

/// Where the values of the properties called `name` start.
fn values<'a>(d: &'a [u8], name: &str) -> impl Iterator<Item = usize> + 'a {
    let key = [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0"].concat();
    let starts: Vec<usize> = memchr::memmem::find_iter(d, &key).map(|at| at + key.len() + 8).collect();
    starts.into_iter()
}

/// Where the whole number called `name` is. The list of names in front of the player has the same
/// texts, but no end of the value behind them.
fn number(d: &[u8], name: &str) -> Option<usize> {
    values(d, name).find(|&at| u32_at(d, at - 8) == Some(at) && u32_at(d, at - 4) == Some(0) && at + 4 <= d.len())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "This is not an AMID EVIL save").into());
    }
    let mut b = Builder::new(d);
    let map = values(d, "LevelName").next().and_then(|at| text(d, at)).map_or_else(String::new, |(name, _)| name);
    b.info(&["Champion", "Map"], if map.is_empty() { "-".to_string() } else { map });
    for (name, label, most) in VALUES {
        if let Some(at) = number(d, name) {
            b.ranged(&["Champion", label], at, Kind::I32, 0, most);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        let mut d = vec![0; 50];
        let put = |d: &mut Vec<u8>, name: &str| {
            d.extend((name.len() as u32 + 1).to_le_bytes());
            d.extend(name.bytes());
            d.push(0);
        };
        put(&mut d, std::str::from_utf8(&CLASS[..CLASS.len() - 1]).unwrap());
        put(&mut d, "LevelName");
        d.extend([0; 8]);
        put(&mut d, "VoidBoss");
        for (name, ..) in VALUES {
            put(&mut d, name);
        }
        d.extend([0; 12]);
        for (name, ..) in VALUES {
            put(&mut d, name);
            let end = d.len() as u64 + 8;
            d.extend(end.to_le_bytes());
            d.extend(10u32.to_le_bytes());
        }
        d.extend([0; 40]);
        let n = d.len() as u32 - 4;
        d[..4].copy_from_slice(&n.to_le_bytes());
        d
    }

    #[test]
    fn health_and_mana_change() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Champion/Map").unwrap(), "VoidBoss");
        assert!(doc.set("/Champion/Purple mana", 21.into()).is_err());
        doc.set("/Champion/Health", 200.into()).unwrap();
        doc.set("/Champion/Purple mana", 20.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view.pointer("/Champion/Health").unwrap(), 200);
        assert_eq!(again.view.pointer("/Champion/Purple mana").unwrap(), 20);
        assert_eq!(again.view.pointer("/Champion/Souls").unwrap(), 10);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&[0; 300]));
        assert!(parse(&save()[..200]).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
