//! Way of the Samurai 4 (`S4-DATA_NN`). A plain file of one size with no checksum: money, the
//! player (its meters as named by the PlayStation 3 codes in apollo-patches, GPL-3.0), what is carried and stored, and one record per weapon with the name the game gives it.

use super::bytes::le16_or_0;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

const LEN: usize = 297_904;
const NAME: (usize, usize) = (0xDC, 32);
const WEAPON: usize = 0xA0;
/// (group, first record, places)
const WEAPONS: [(&str, usize, usize); 3] = [("Carried", 0xA4C2, 3), ("Bag", 0xA6AA, 10), ("Cabinet", 0xACEE, 200)];
/// Ore for the blacksmith, one place for each kind.
const ORE: [(&str, u16); 4] = [("Scrap Metal", 0x29), ("Ground Metal", 0x2A), ("Dojima Steel", 0x2B), ("Hihiirokane", 0x2C)];
/// The most a published code sets a meter to.
const MOST_METER: i64 = 9999;
const ORE_AT: usize = 0x5B90;
const MOST_ORE: i64 = 999;
const ITEMS: [(&str, usize, usize); 2] = [("Carried", 0x5B40, 10), ("Cabinet", 0x58C0, 80)];

#[rustfmt::skip]
const NAMES: [(u16, &str); 53] = [
    (0x02, "Rice Ball"), (0x03, "Rotten Rice Ball"), (0x04, "Dried Fish"), (0x05, "Chick Uiro"), (0x06, "Mushroom"),
    (0x07, "Poison Mushroom"), (0x08, "Asura Mushroom"), (0x09, "Secret Medicine"), (0x0A, "Technique Scroll"),
    (0x0B, "Secret Technique Scroll"), (0x0C, "Hidden Technique Scroll"), (0x10, "Whetstone"), (0x11, "Polishing Powder"),
    (0x12, "Sake"), (0x13, "Sword Oil"), (0x1A, "Daikon"), (0x1D, "Carrot"), (0x1E, "Demon Pepper"), (0x1F, "Egg"),
    (0x22, "Blank Scroll"), (0x23, "Large Pickled Plum"), (0x24, "Pickled Plum"), (0x25, "Plum Wine"), (0x26, "Chocolate"),
    (0x27, "Empty Bottle"), (0x28, "Wine"), (0x40, "Soda"), (0x50, "Whiting"), (0x52, "Mullet"), (0x53, "Mackerel"),
    (0x55, "Bonito"), (0x57, "Rockfish"), (0x58, "Scorpionfish"), (0x59, "Horse Mackerel"), (0x5A, "Trout"),
    (0x5B, "Sea Bream"), (0x5C, "Octopus"), (0x5D, "Crayfish"), (0x5E, "Red Starfish"), (0x5F, "Legendary Fish"),
    (0x63, "Rusty Can"), (0x64, "Boots"), (0x65, "Straw Doll"), (0x67, "Rice Ball (Plum)"), (0x68, "Rice Ball (Salmon)"),
    (0x69, "Rice Ball (Takana)"), (0x6D, "Fine Wine"), (0x6E, "Vintage Wine"), (0x74, "Coin"), (0xC4, "Earthworm"),
    (0xC7, "Shrimp"), (0xC9, "Lure"), (0xCB, "Rice Cake"),
];

/// A name in UTF-16 that ends with a zero; nothing when it isn't one.
fn text(d: &[u8], at: usize, max: usize) -> Option<String> {
    let units: Vec<u16> = (0..max).map(|i| le16_or_0(d, at + 2 * i)).take_while(|&u| u != 0).collect();
    if units.is_empty() || units.len() == max {
        return None;
    }
    String::from_utf16(&units).ok().filter(|s| !s.chars().any(char::is_control))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() == LEN
        && d[..4] == [1, 0, 0, 0]
        && text(d, NAME.0, NAME.1).is_some()
        // The health and vitality meters and their tops, as decimals.
        && [0x35A4, 0x35A8, 0x35AC, 0x35B0].iter().all(|&at| f32::from_bits(u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])).is_finite())
        && ITEMS.iter().all(|&(_, at, n)| (0..n).all(|i| le16_or_0(d, at + 8 * i) == 0xFFFF || le16_or_0(d, at + 8 * i) < 0x400))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Way of the Samurai 4 save").into());
    }
    let mut b = Builder::new(d);
    if let Some(name) = text(d, NAME.0, NAME.1) {
        b.info(&["Samurai", "Name"], name);
    }
    b.ranged(&["Samurai", "Money"], 8, Kind::U32, 0, 99_999);
    b.ranged(&["Samurai", "Money box"], 12, Kind::U32, 0, 999_999);
    b.ranged(&["Samurai", "Samurai points"], 0xB3C, Kind::U32, 0, 999_999);
    for (i, name) in ["Health", "Max health", "Vitality", "Max vitality", "Soul", "Max soul"].into_iter().enumerate() {
        b.ranged(&["Samurai", name], 0x35A4 + 4 * i, Kind::F32, 0, MOST_METER);
    }
    for (name, id) in ORE {
        // The kinds stand in the order they were found.
        if let Some(at) = (0..ORE.len()).map(|i| ORE_AT + 8 * i).find(|&at| le16_or_0(d, at) == id && le16_or_0(d, at + 2) > 0) {
            b.ranged(&["Ore", name], at + 2, Kind::U16, 1, MOST_ORE);
        }
    }
    for (group, first, places) in ITEMS {
        for i in 0..places {
            let at = first + 8 * i;
            let id = le16_or_0(d, at);
            if id == 0xFFFF || le16_or_0(d, at + 2) == 0 {
                continue;
            }
            let name = NAMES.iter().find(|n| n.0 == id).map_or_else(|| format!("Item {id}"), |n| n.1.to_string());
            b.ranged(&["Items", group, &format!("{}. {name}", i + 1)], at + 2, Kind::U16, 1, 99);
        }
    }
    for (group, first, places) in WEAPONS {
        for i in 0..places {
            let at = first + WEAPON * i;
            let Some(name) = text(d, at + 48, 32) else { continue };
            let row = format!("{}. {name}", i + 1);
            let mut put = |label: &str, off: usize, lo: i64, hi: i64| {
                b.ranged(&["Weapons", group, &row, label], at + off, Kind::U16, lo, hi);
            };
            put("Attack", 22, 0, 999);
            put("Durability", 146, 1, 9999);
            put("Top durability", 24, 1, 9999);
            put("Quality", 26, 0, 20);
            put("Top quality", 28, 0, 20);
            put("Kills", 156, 0, 9999);
        }
    }
    Ok(b.finish("Way of the Samurai 4 save", Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(d: &mut [u8], at: usize, s: &str) {
        for (i, u) in s.encode_utf16().enumerate() {
            d[at + 2 * i..at + 2 * i + 2].copy_from_slice(&u.to_le_bytes());
        }
    }

    #[test]
    fn money_items_and_weapons() {
        let mut d = vec![0u8; LEN];
        d[0] = 1;
        d[8..12].copy_from_slice(&500u32.to_le_bytes());
        write(&mut d, NAME.0, "Player");
        for (_, at, n) in ITEMS {
            d[at..at + 8 * n].fill(0xFF);
        }
        d[0x35AC..0x35B0].copy_from_slice(&776.9f32.to_le_bytes());
        d[0x5B90..0x5BB0].copy_from_slice(&[0x29, 0, 35, 0, 0, 0, 0, 0, 0x2B, 0, 10, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0]);
        d[0x5B40..0x5B44].copy_from_slice(&[2, 0, 5, 0]);
        write(&mut d, 0xACEE + WEAPON + 48, "Dragon Claw");
        d[0xACEE + WEAPON + 22] = 25;
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Items/Carried/1. Rice Ball").unwrap(), 5);
        assert_eq!(doc.view.pointer("/Weapons/Cabinet/2. Dragon Claw/Attack").unwrap(), 25);
        doc.set("/Weapons/Cabinet/2. Dragon Claw/Attack", 300.into()).unwrap();
        assert_eq!(doc.view["Ore"], serde_json::json!({"Scrap Metal": 35, "Dojima Steel": 10}));
        assert_eq!(doc.view["Samurai"]["Vitality"], 776.9);
        doc.set("/Ore/Dojima Steel", 999.into()).unwrap();
        doc.set("/Samurai/Money", 99_999.into()).unwrap();
        assert!(doc.set("/Samurai/Money", 100_000.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(le16_or_0(&out, 0xACEE + WEAPON + 22), 300);
        assert_eq!(out[8..12], 99_999u32.to_le_bytes());
        d[NAME.0] = 0;
        assert!(!looks(&d));
    }
}
