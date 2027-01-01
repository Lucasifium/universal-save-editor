//! Inherit the Earth: Quest for the Orb, `ITE.SAV`: seven saves in one file. Each has a name and,
//! for every object, the scene it lies in or that it is carried. The order of the objects comes
//! from the ScummVM project's SAGA engine (GPL-3.0-or-later).

use super::bytes::u32_at;
use super::carried::{AWAY, CARRIED};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Inherit the Earth save";
const MAGIC: &[u8] = b"ITE.SAV";
const HEAD: usize = 10;
const SAVE: usize = 5500;
const SAVES: usize = 7;
const NAME: usize = 28;
const OBJECTS: usize = 4396;
const OBJECT: usize = 20;
/// The scene of an object that is carried.
const BAG: u32 = u32::MAX;

/// Every object with the scene it starts in, 0 when it comes from nowhere.
const ITEMS: [(&str, u32); 39] = [
    ("Magic hat", 49), ("Berries", 52), ("Card key", 259), ("", 0), ("Power cell", 0), ("Digital clock", 28), ("Oil lamp", 0),
    ("Magnetic key", 24), ("Plaster", 0), ("Trophy", 249), ("Coins", 0), ("Lens fragments", 19), ("Key to jail cell", 0),
    ("Remade lens", 0), ("Tycho's map", 0), ("Silver medallion", 0), ("Mud in fur", 0), ("Gold ring", 0), ("Screwdriver", 13),
    ("Apple token", 0), ("Letter from Elara", 0), ("Spoon", 0), ("Catnip", 0), ("Twigs", 31), ("Bowl", 0), ("Needle and thread", 0),
    ("Rock crystal", 25), ("Salve", 0), ("Electrical cable", 269), ("Flint", 12), ("Rat cloak", 5), ("Bucket", 52), ("Cup", 52),
    ("Fertilizer", 52), ("Feeder", 52), ("Jail cell bowl", 252), ("Loose stone block", 252), ("Rope", 12), ("Orb of Storms", 281),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC) && d.len() == HEAD + SAVES * SAVE
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not an Inherit the Earth save").into());
    }
    let mut b = Builder::new(d);
    for save in 0..SAVES {
        let start = HEAD + save * SAVE;
        let name = d[start..start + NAME].split(|c| *c == 0).next().unwrap_or(&[]);
        if name.is_empty() {
            continue;
        }
        let slot = format!("Save {}", save + 1);
        b.info(&["Names", &slot], String::from_utf8_lossy(name).into_owned());
        for (i, (item, home)) in ITEMS.iter().enumerate().filter(|i| !i.1.0.is_empty()) {
            let at = start + OBJECTS + OBJECT * i;
            let now = u32_at(d, at).unwrap_or(0);
            let away = if now == BAG { *home } else { now };
            b.pick(&["Inventory", item, &slot], at, Kind::U32, &[(AWAY.into(), away.into()), (CARRIED.into(), BAG.into())]);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut d = vec![0; HEAD + SAVES * SAVE];
        d[..7].copy_from_slice(MAGIC);
        for (save, name) in [(0, "Start"), (2, "Rat maze")] {
            let start = HEAD + save * SAVE;
            d[start..start + name.len()].copy_from_slice(name.as_bytes());
            for (i, item) in ITEMS.iter().enumerate() {
                let scene = if save == 2 && i < 3 { BAG } else { item.1 };
                crate::fmt::bytes::put32(&mut d, start + OBJECTS + OBJECT * i, scene);
            }
        }
        d
    }

    #[test]
    fn items_change() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Inventory"]["Berries"], serde_json::json!({"Save 1": AWAY, "Save 3": CARRIED}));
        doc.set("/Inventory/Berries/Save 3", AWAY.into()).unwrap();
        doc.set("/Inventory/Rope/Save 1", CARRIED.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32_at(&out, HEAD + 2 * SAVE + OBJECTS + OBJECT), Some(52));
        assert_eq!(parse(&out).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
