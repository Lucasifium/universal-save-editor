//! Dead Space (2008, PC) saves (`ds_slot_NN.deadspacesaved`, 421,064 bytes): the same "RGMH"
//! header and "MC02" container as Dead Space 2 (deadspace2.rs), with only the container's three
//! sums. The blocks inside are tagged the same way: the inventory and the safe (credits, then
//! 28-byte entries of item id, slot and quantity) and Isaac's health, air, stasis and nodes.
//!
//! Item ids and block tags from Dead-Space-PC-Save-Editor, read as facts (see
//! THIRD_PARTY_NOTICES.md).

use super::deadspace2::{chunks, find, mc02_sum, tag, u32le, MC02};
use super::fields::{Builder, Checksum, Kind, OPEN};
use crate::tree::{unique_key, TreeDoc};
use serde_json::{Map, Value};
use std::sync::OnceLock;

pub const KIND: &str = "Dead Space save";

const INVENTORY: [u8; 4] = [0xde, 0x70, 0xa2, 0xa3];
const SAFE: [u8; 4] = [0x71, 0x5f, 0x41, 0x96];
const ISAAC: [u8; 4] = [0x3a, 0xc1, 0x80, 0x7b];
const ENTRY: usize = 28;

/// The most of one kind of ammunition a slot has been seen to hold.
const AMMO: [(&str, i64); 7] =
    [("Plasma Energy", 25), ("Line Racks", 6), ("Pulse Rounds", 85), ("Flame Fuel", 150), ("Ripper Blades", 15), ("Contact Energy", 4), ("Force Energy", 15)];

fn items() -> &'static Vec<(u128, &'static str)> {
    static N: OnceLock<Vec<(u128, &'static str)>> = OnceLock::new();
    N.get_or_init(|| include_str!("data/ds1_items.txt").lines().filter_map(|l| l.split_once(':')).filter_map(|(id, name)| Some((u128::from_str_radix(id, 16).ok()?, name))).collect())
}

pub fn looks(d: &[u8]) -> bool {
    // The title ends after "Dead Space"; the sequel's goes on.
    let title: Vec<u8> = "Dead Space\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    d.len() > 0x2a00 && d.starts_with(b"RGMH") && d.get(0x28..0x28 + title.len()) == Some(&title[..]) && d.get(MC02..MC02 + 4) == Some(&b"20CM"[..]) && chunks(d).is_some()
}

fn fix_sums(d: &mut Vec<u8>) {
    let Some((c0, c1)) = chunks(d) else { return };
    let start = MC02 + 0x1c;
    let s0 = mc02_sum(&d[start..start + c0]);
    let s1 = mc02_sum(&d[start + c0..start + c0 + c1]);
    d[MC02 + 16..MC02 + 20].copy_from_slice(&s0.to_le_bytes());
    d[MC02 + 20..MC02 + 24].copy_from_slice(&s1.to_le_bytes());
    let s2 = mc02_sum(&d[MC02..MC02 + 0x18]);
    d[MC02 + 24..MC02 + 28].copy_from_slice(&s2.to_le_bytes());
}

/// The entries of the inventory or the safe, whose block starts at `at`.
fn list(b: &mut Builder, d: &[u8], at: usize, group: &str) {
    let count = u32le(d, at).unwrap_or(0).saturating_sub(4) as usize / ENTRY;
    let mut used: Map<String, Value> = Map::new();
    for n in 0..count.min(400) {
        let e = at + 16 + n * ENTRY;
        let (Some(id), Some(quantity)) = (d.get(e..e + 16), u32le(d, e + 20)) else { break };
        let id = u128::from_be_bytes(id.try_into().expect("16 bytes"));
        let name = items().iter().find(|i| i.0 == id).map(|i| i.1);
        let Some(name) = name else { continue };
        let key = unique_key(&used, name);
        used.insert(key.clone(), Value::Null);
        match AMMO.iter().find(|a| a.0 == name) {
            Some(&(_, most)) if (1..=most).contains(&i64::from(quantity)) => {
                b.ranged(&[group, &key], e + 20, Kind::U32, 1, most);
            }
            _ => b.info(&[group, &key], quantity),
        }
    }
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if !looks(d) {
        return None;
    }
    let mut b = Builder::new(d);
    let after = |t: [u8; 4]| find(&d[MC02..], &tag(t)).map(|p| MC02 + p + 24);
    let inventory = after(INVENTORY)?;
    b.ranged(&["Isaac", "Credits"], inventory + 12, Kind::U32, 0, OPEN)?;
    if let Some(m) = after(ISAAC) {
        b.ranged(&["Isaac", "Power nodes"], m + 24, Kind::U32, 0, OPEN);
        b.ranged(&["Isaac", "Health"], m + 12, Kind::F32, 1, 200);
        b.ranged(&["Isaac", "Air"], m + 16, Kind::F32, 0, 130);
        b.ranged(&["Isaac", "Stasis"], m + 20, Kind::F32, 0, 160);
    }
    list(&mut b, d, inventory, "Inventory");
    if let Some(safe) = after(SAFE) {
        list(&mut b, d, safe, "Safe");
    }
    Some(b.finish(KIND, Checksum::Custom(fix_sums)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made_up() -> Vec<u8> {
        let mut d = vec![0u8; 0x2a00];
        d[..4].copy_from_slice(b"RGMH");
        for (i, u) in "Dead Space".encode_utf16().enumerate() {
            d[0x28 + i * 2..0x2a + i * 2].copy_from_slice(&u.to_le_bytes());
        }
        let entry = |id: u128, n: u32| {
            let mut e = id.to_be_bytes().to_vec();
            e.extend([0; 4]);
            e.extend(n.to_le_bytes());
            e.extend([7; 4]);
            e
        };
        d.extend(tag(INVENTORY));
        d.extend((4 + 2 * ENTRY as u32).to_le_bytes());
        d.extend([0; 8]);
        d.extend(4500u32.to_le_bytes());
        d.extend(entry(0x368cc74b2213659d43454e544b4f5753, 12));
        d.extend(entry(0x4fbcc83656deea075752454445323034, 10));
        d.extend(tag(ISAAC));
        d.extend(20u32.to_le_bytes());
        d.extend([0; 8]);
        for f in [100f32, 70., 60.] {
            d.extend(f.to_le_bytes());
        }
        d.extend(3u32.to_le_bytes());
        d.extend([0; 40]);
        let total = (d.len() - MC02) as u32;
        d[MC02..MC02 + 4].copy_from_slice(b"20CM");
        d[MC02 + 4..MC02 + 8].copy_from_slice(&total.to_le_bytes());
        d[MC02 + 8..MC02 + 12].copy_from_slice(&0x40u32.to_le_bytes());
        d[MC02 + 12..MC02 + 16].copy_from_slice(&(total - 0x5c).to_le_bytes());
        fix_sums(&mut d);
        d
    }

    #[test]
    fn reads_edits_and_keeps_the_sums_right() {
        let d = made_up();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Isaac/Credits"), Some(&Value::from(4500)));
        assert_eq!(doc.view.pointer("/Isaac/Power nodes"), Some(&Value::from(3)));
        assert!(doc.set("/Inventory/Plasma Energy", Value::from(26)).is_err());
        assert!(!doc.editable.contains_key("/Inventory/Plasma Cutter"), "weapons are shown only");
        doc.set("/Inventory/Plasma Energy", Value::from(25)).unwrap();
        doc.set("/Isaac/Health", Value::from(200)).unwrap();
        let out = doc.to_bytes().unwrap();
        let mut again = out.clone();
        fix_sums(&mut again);
        assert_eq!(out, again);
        assert_eq!(*parse(&out).unwrap().view, *doc.view);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = made_up();
        for n in [0, 0x2a00, d.len() - 41] {
            assert!(parse(&d[..n]).is_none());
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made_up", &made_up(), 30);
    }
}
