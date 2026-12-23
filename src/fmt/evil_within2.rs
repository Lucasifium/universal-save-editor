//! The Evil Within 2 `global.tsb`: a table of sections (number, offset, size, eight bytes each but
//! for the first field), then the sections, zeros up to a fixed size and, in the last four bytes,
//! the four words of the MD5 of everything before them, combined with XOR. The third section is
//! Sebastian: numbers without names, then the inventory, each item by name with how many there
//! are and, for ammo and syringes, how many fit.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use md5::{Digest, Md5};

pub const KIND: &str = "The Evil Within 2 save";
const SIZE: usize = 262_144;
const VERSION: u32 = 6;
const SECTIONS: usize = 4;
const PLAYER: u32 = 3;
const TABLE: usize = 8;
/// From the start of the player's section.
const ITEMS: usize = 353;
const ITEMS_MARK: &[u8] = b"\xc8\x95\x40\xa4";
const MOST_ITEMS: u32 = 2_000;
/// No limit of its own.
const NO_LIMIT: i32 = -1;
const MOST_GEL: i64 = 9_999_999;
const MOST_MATERIAL: i64 = 9_999;

/// The game's name, the group and label it is shown with.
const NAMES: &[(&[u8], &str, &str)] = &[
    (b"gaiden/player/upgrade_item", "Sebastian", tx("Green gel")),
    (b"gaiden/player/unlock_upgrade_item", "Sebastian", tx("Red gel")),
    (b"gaiden/player/gear", "Sebastian", tx("Weapon parts")),
    (b"gaiden/player/unlock_gear", "Sebastian", tx("High-grade weapon parts")),
    (b"craftitem/gunpowder", "Materials", tx("Gunpowder")),
    (b"craftitem/herb", "Materials", tx("Herbs")),
    (b"craftitem/fuse", "Materials", tx("Fuses")),
    (b"craftitem/pipe", "Materials", tx("Pipes")),
    (b"craftitem/nail_box", "Materials", tx("Nails")),
    (b"craftitem/smoke_powder", "Materials", tx("Smoke powder")),
    (b"craftitem/coolant", "Materials", tx("Coolant")),
    (b"ammo/pistol/standard", "Supplies", tx("Handgun ammo")),
    (b"ammo/shotgun/buckshot_spread", "Supplies", tx("Shotgun shells")),
    (b"ammo/rifle/standard", "Supplies", tx("Sniper rifle ammo")),
    (b"ammo/machinegun/standard", "Supplies", tx("Assault rifle ammo")),
    (b"ammo/magnum/standard", "Supplies", tx("Magnum ammo")),
    (b"ammo/trap_gun/harpoon", "Supplies", tx("Harpoon bolts")),
    (b"ammo/trap_gun/shock", "Supplies", tx("Shock bolts")),
    (b"ammo/trap_gun/smoke", "Supplies", tx("Smoke bolts")),
    (b"ammo/trap_gun/freeze", "Supplies", tx("Cryo bolts")),
    (b"ammo/trap_gun/explosion", "Supplies", tx("Explosive bolts")),
    (b"ammo/trap_gun/wire", "Supplies", tx("Wire bolts")),
    (b"inventory/health/firstaid/small", "Supplies", tx("Syringes")),
    (b"inventory/health/firstaid/medium", "Supplies", tx("Medical kits")),
    (b"zwei/throwable/bottle/bottle_00", "Supplies", tx("Bottles")),
];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn sum(d: &[u8]) -> [u8; 4] {
    let hash = Md5::digest(d);
    std::array::from_fn(|i| hash[i] ^ hash[i + 4] ^ hash[i + 8] ^ hash[i + 12])
}

fn fix(d: &mut Vec<u8>) {
    let end = d.len() - 4;
    let sum = sum(&d[..end]);
    d[end..].copy_from_slice(&sum);
}

/// A name with its length in front, and where it ends.
fn name(d: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let n = u32_at(d, at)? as usize;
    let end = at + 4 + n;
    let text = d.get(at + 4..end).filter(|t| (1..128).contains(&n) && t.iter().all(|b| b.is_ascii_graphic()))?;
    Some((text, end))
}

struct Item<'a> {
    name: &'a [u8],
    count: usize,
    most: i32,
}

fn walk(d: &[u8]) -> Option<Vec<Item<'_>>> {
    if d.len() != SIZE || u32_at(d, 0)? != VERSION || u32_at(d, 4)? as usize != SECTIONS || d[SIZE - 4..] != sum(&d[..SIZE - 4]) {
        return None;
    }
    // Number, offset, 0, size, 0.
    let row = (0..SECTIONS).map(|i| TABLE + 20 * i).find(|&at| u32_at(d, at) == Some(PLAYER))?;
    let (start, size) = (u32_at(d, row + 4)? as usize, u32_at(d, row + 12)? as usize);
    let s = d.get(..start.checked_add(size)?)?;
    if s.get(start + ITEMS..start + ITEMS + 4)? != ITEMS_MARK {
        return None;
    }
    let count = u32_at(s, start + ITEMS + 4)?;
    if count > MOST_ITEMS {
        return None;
    }
    let mut at = start + ITEMS + 8;
    let mut items = Vec::new();
    for _ in 0..count {
        let (text, end) = name(s, at)?;
        // How many, a number that is always -1, how many fit, a mark.
        items.push(Item { name: text, count: end, most: u32_at(s, end + 8)? as i32 });
        at = end + 13;
        if text.starts_with(b"weapon/") {
            // The ammo in it: loaded, two more numbers.
            at = name(s, at)?.1 + 10;
        }
    }
    (at <= s.len()).then_some(items)
}

pub fn looks(d: &[u8]) -> bool {
    walk(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let items = walk(d).ok_or("Not a The Evil Within 2 global.tsb, or it is damaged.")?;
    let mut b = Builder::new(d);
    for &(key, group, label) in NAMES {
        if let Some(item) = items.iter().find(|i| i.name == key) {
            let most = match (item.most, group) {
                (NO_LIMIT, "Sebastian") => MOST_GEL,
                (NO_LIMIT, _) => MOST_MATERIAL,
                (n, _) => i64::from(n),
            };
            b.ranged(&[group, label], item.count, Kind::U32, 0, most);
        }
    }
    Ok(b.finish(KIND, Checksum::Custom(fix)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn put(d: &mut Vec<u8>, numbers: &[u32]) {
        numbers.iter().for_each(|v| d.extend(v.to_le_bytes()));
    }

    fn put_name(d: &mut Vec<u8>, s: &str) {
        put(d, &[s.len() as u32]);
        d.extend(s.as_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut player = vec![1, 7, 0, 0, 0];
        player.extend(100f32.to_le_bytes());
        player.resize(ITEMS, 0);
        player.extend(ITEMS_MARK);
        let items = [("weapon/pistol", 1, u32::MAX), ("ammo/pistol/standard", 12, 20), ("gaiden/player/upgrade_item", 2_600, u32::MAX), ("craftitem/herb", 8, u32::MAX), ("diary_file/0000", 1, u32::MAX)];
        put(&mut player, &[items.len() as u32]);
        for (name, count, most) in items {
            put_name(&mut player, name);
            put(&mut player, &[count, u32::MAX, most]);
            player.push(1);
            if name.starts_with("weapon/") {
                put_name(&mut player, "ammo/pistol/standard");
                put(&mut player, &[6, 256]);
                player.extend([0; 2]);
            }
        }
        player.extend([5; 40]);
        let mut d = Vec::new();
        put(&mut d, &[VERSION, SECTIONS as u32]);
        let after = 88 + 16 + player.len() as u32;
        for (id, at, size) in [(1, 88, 8), (2, 96, 8), (PLAYER, 104, player.len() as u32), (4, after, 8)] {
            put(&mut d, &[id, at, 0, size, 0]);
        }
        d.extend([2; 16]);
        d.extend(player);
        d.extend([3; 8]);
        d.resize(SIZE, 0);
        fix(&mut d);
        d
    }

    #[test]
    fn counts_are_found_by_name_and_keep_their_limits() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Sebastian"], json!({"Green gel": 2_600}));
        assert_eq!(doc.view["Supplies"]["Handgun ammo"], 12);
        assert!(doc.set("/Supplies/Handgun ammo", json!(21)).is_err());
        doc.set("/Sebastian/Green gel", json!(50_000)).unwrap();
        doc.set("/Materials/Herbs", json!(90)).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = crate::fmt::parse_binary(&out).unwrap();
        assert_eq!((&again.view["Sebastian"]["Green gel"], &again.view["Materials"]["Herbs"]), (&json!(50_000), &json!(90)));
        let mut broken = d;
        broken[500] ^= 1;
        assert!(!looks(&broken));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("global.tsb", &sample(), 8);
    }
}
