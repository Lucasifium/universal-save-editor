//! The Callisto Protocol saves (`Phx*.sav`): an Unreal Engine head, then a body of the game's own.
//! What the player carries is a list in it: each stack has its name, how many there are, the most
//! one stack holds, its price, a kind and the path of its picture.

use super::bytes::{i32_at, le32_or_0, size_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "The Callisto Protocol save";

const CLASS: &[u8] = b"/Script/Phoenix.PhxSaveGameManager\0";
const PATH: &[u8] = b"/Game/UI/VirtualItems/";
/// The numbers between a stack's name and its path: the count, the most, the price and the kind,
/// and the length of the path.
const NUMBERS: usize = 17;
const CREDITS: &str = "Credits";
/// The highest in public saves.
const MOST_CREDITS: i64 = 39_524;

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(&d[..d.len().min(8192)], CLASS).is_some()
}

/// The name that ends right before `end`.
fn name(d: &[u8], end: usize) -> Option<&str> {
    let size = (2..80).find(|n| end >= n + 4 && le32_or_0(d, end - n - 4) as usize == *n)?;
    std::str::from_utf8(d[end - size..end].strip_suffix(&[0])?).ok().filter(|n| !n.contains(char::is_control))
}

/// Every stack: where its count is, its name, the count and the most.
fn stacks(d: &[u8]) -> Vec<(usize, &str, i64, i64)> {
    let (mut out, mut from) = (vec![], 0);
    while let Some(path) = super::find_bytes(&d[from..], PATH).map(|i| from + i) {
        from = path + PATH.len();
        let Some(at) = path.checked_sub(NUMBERS).filter(|_| size_at(d, path - 4).is_some_and(|n| (PATH.len()..300).contains(&n))) else { continue };
        let (Some(name), Some(count), Some(most)) = (name(d, at), i32_at(d, at), i32_at(d, at + 4)) else { continue };
        if count >= 0 && most > 0 {
            out.push((at, name, count.into(), most.into()));
        }
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Callisto Protocol save".into());
    }
    let mut b = Builder::new(d);
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (at, name, count, most) in stacks(d) {
        if name == CREDITS {
            if !seen.contains_key(name) {
                seen.insert(name, 1);
                if count <= MOST_CREDITS {
                    b.ranged(&["Wallet", CREDITS], at, Kind::I32, 0, MOST_CREDITS);
                } else {
                    b.info(&["Wallet", CREDITS], count);
                }
            }
            continue;
        }
        // Weapons, health packs and logs come one to a stack.
        if most < 2 || count < 1 {
            continue;
        }
        let n = seen.entry(name).or_default();
        *n += 1;
        let label = if *n > 1 { format!("{name} ({n})") } else { name.to_string() };
        if count <= most {
            b.ranged(&["Stacks", &label], at, Kind::I32, 1, most);
        } else {
            b.info(&["Stacks", &label], count);
        }
    }
    if b.is_empty() {
        return Err("This Callisto Protocol save has nothing in the inventory".into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    fn stack(name: &str, count: i32, most: i32, path: &str) -> Vec<u8> {
        [string(name), count.to_le_bytes().to_vec(), most.to_le_bytes().to_vec(), 35i32.to_le_bytes().to_vec(), vec![1], string(&format!("/Game/UI/VirtualItems/{path}.{path}")), vec![0; 4]].concat()
    }

    fn sample() -> Vec<u8> {
        let head = [b"GVAS".to_vec(), vec![2; 60], string("/Script/Phoenix.PhxSaveGameManager"), vec![2, 0, 0, 0], string("Level.Escape")].concat();
        [head, stack("HealthPack", 1, 1, "VID_HealthPack"), stack("Credits", 2071, i32::MAX, "VID_Credits"), stack("Shotgun Ammo", 12, 12, "VID_AmmoShotgun"), stack("Shotgun Ammo", 9, 12, "VID_AmmoShotgun"), vec![0; 8]].concat()
    }

    #[test]
    fn credits_and_ammunition_open_and_save() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Wallet"]["Credits"], 2071);
        assert_eq!(doc.view["Stacks"]["Shotgun Ammo (2)"], 9);
        assert!(doc.view["Stacks"].get("HealthPack").is_none());
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Stacks/Shotgun Ammo (2)", 13.into()).is_err());
        doc.set("/Stacks/Shotgun Ammo (2)", 12.into()).unwrap();
        doc.set("/Wallet/Credits", 39_000.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
