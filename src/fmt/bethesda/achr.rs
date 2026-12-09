//! The item list of an actor reference's change form (Skyrim).
//!
//! Field order and the extra-data shapes are ported from ReSaver (FallrimTools,
//! Apache-2.0): `ChangeFormACHR`, `ChangeFormInitialData`, `ChangeFormExtraData`,
//! `ChangeFormExtraDataData` and `ChangeFormInventoryItem`. One difference: an item stack
//! holds a counted run of extra-data lists (one per distinct copy), which ReSaver reads as
//! nested entries of kinds 4, 8 and 12. Only what comes before and
//! inside the item list is read; an actor's later data (process state) stays untouched.

use super::R;

/// One item stack of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack {
    /// The item's reference id as stored (3 bytes).
    pub item: [u8; 3],
    pub count: i32,
    /// Where the count is in the change form's data.
    pub count_at: usize,
}

const FORM_FLAGS: u32 = 1 << 0;
const MOVE: u32 = 1 << 1;
const HAVOK_MOVE: u32 = 1 << 2;
const CELL_CHANGED: u32 = 1 << 3;
const SCALE: u32 = 1 << 4;
const INVENTORY: u32 = 1 << 5;
const BASE_OBJECT: u32 = 1 << 7;
const PROMOTED: u32 = 1 << 25;
const LEVELED_INVENTORY: u32 = 1 << 27;
/// Any of these means an extra-data list sits before the items: ownership, package data,
/// merchant container, dismembered limbs, leveled actor, promoted, activating children,
/// encounter zone, created only, game only.
const EXTRA: u32 = 1 << 6 | 1 << 9 | 1 << 11 | 1 << 17 | 1 << 18 | PROMOTED | 1 << 26 | 1 << 29 | 1 << 30 | 1 << 31;

/// The item stacks of an actor reference. `created`: the reference itself was made
/// during play (its id is of the "created" kind). `None` when the form holds no item list.
pub fn inventory(d: &[u8], flags: u32, created: bool) -> Result<Option<Vec<Stack>>, String> {
    if flags & (INVENTORY | LEVELED_INVENTORY) == 0 {
        return Ok(None);
    }
    let mut r = R { d, i: 0 };
    // Where the actor is.
    if created {
        r.bytes(3 + 24 + 1 + 3)?;
    } else if flags & (PROMOTED | CELL_CHANGED) != 0 {
        r.bytes(3 + 24 + 3 + 4)?;
    } else if flags & (HAVOK_MOVE | MOVE) != 0 {
        r.bytes(3 + 24)?;
    }
    if flags & HAVOK_MOVE != 0 {
        let n = r.vsval()? as usize;
        r.bytes(n)?;
    }
    r.bytes(8)?;
    if flags & FORM_FLAGS != 0 {
        r.bytes(6)?;
    }
    if flags & BASE_OBJECT != 0 {
        r.bytes(3)?;
    }
    if flags & SCALE != 0 {
        r.bytes(4)?;
    }
    if flags & EXTRA != 0 {
        extra_list(&mut r)?;
    }
    let n = r.vsval()? as usize;
    // A stack is at least 8 bytes.
    if n > (d.len() - r.i.min(d.len())) / 8 {
        return Err("the item list is longer than its data".into());
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let item: [u8; 3] = r.bytes(3)?.try_into().unwrap();
        let count_at = r.i;
        let count = r.u32()? as i32;
        // One extra-data list per distinct copy of the item (worn, enchanted, renamed...).
        let lists = r.vsval()?;
        if lists > 4096 {
            return Err("too many extra-data lists".into());
        }
        for _ in 0..lists {
            extra_list(&mut r)?;
        }
        out.push(Stack { item, count, count_at });
    }
    Ok(Some(out))
}

fn extra_list(r: &mut R) -> Result<(), String> {
    let n = r.vsval()?;
    if n > 1024 {
        return Err("too many extra-data entries".into());
    }
    for _ in 0..n {
        extra(r)?;
    }
    Ok(())
}

/// A counted array (variable-size count) of fixed-size entries.
fn skip_vs(r: &mut R, each: usize) -> Result<(), String> {
    let n = r.vsval()? as usize;
    r.bytes(n.checked_mul(each).ok_or("bad array size")?)?;
    Ok(())
}

fn skip_wstring(r: &mut R) -> Result<(), String> {
    r.wbytes().map(|_| ())
}

fn extra(r: &mut R) -> Result<(), String> {
    let ty = r.u8()?;
    let fixed = match ty {
        // null, worn, worn left, three empty markers, cannot wear
        0 | 22 | 23 | 29 | 32 | 53 | 61 => 0,
        24 => 3 + 12 + 4, // package start location
        25 => 3 + 3 + 4 + 3, // package
        26 => {
            // trespass package
            if r.bytes(3)? == [0, 0, 0] {
                return Err("incomplete trespass package".into());
            }
            0
        }
        27 => return skip_vs(r, 4), // run-once packages
        28 | 33 | 34 | 35 | 56 | 69 | 72 | 101 | 104 | 112 | 133 | 142 | 146 | 157 | 164 => 3, // one reference
        30 | 37 | 39 | 40 | 47 | 83 | 85 | 89 | 93 | 160 => 4, // one number
        31 | 44 | 73 | 77 | 84 | 150 | 156 => 1,
        36 | 79 => 2, // count; terminal state
        42 => 2 + 3 + 8, // lock
        43 => 24 + 1 + 3, // teleport
        46 => 5, // leveled item
        49 => 4 + 3 + 4 + 4 + 3 + 4 + 3 + 3, // magic caster
        50 => {
            // magic targets
            r.bytes(3)?;
            for _ in 0..r.vsval()? {
                r.bytes(3 + 1)?;
                r.vsval()?;
                skip_vs(r, 1)?;
            }
            0
        }
        52 => return skip_vs(r, 8), // player crime list
        62 => 3 + 4, // poison
        68 => return skip_vs(r, 4), // friend hits
        76 => {
            skip_wstring(r)?;
            5 + 12
        }
        88 => 3 + 4, // model swap
        91 => {
            skip_vs(r, 4)?; // faction changes
            3 + 1
        }
        92 => {
            // dismembered limbs
            r.bytes(2 + 4 + 4 + 1 + 3)?;
            for _ in 0..r.vsval()? {
                r.bytes(4)?;
                skip_vs(r, 3)?;
            }
            0
        }
        102 => 6,
        106 => 3 + 4, // ammo
        111 => return skip_vs(r, 3 + 4 + 4),
        113 => {
            r.bytes(3 + 1 + 4 + 3)?;
            skip_wstring(r)?;
            skip_wstring(r)?;
            4 + 4 + 1 + 9 + 1
        }
        120 => return skip_vs(r, 3 + 4 + 1), // guarded references
        135 => 12,
        136 => return skip_vs(r, 3 + 4), // quest aliases
        140 => return skip_vs(r, 3),     // promoted references
        149 => 3 + 4,                    // from alias
        152 => {
            // attached arrows
            for _ in 0..r.vsval()? {
                if r.bytes(3)? != [0, 0, 0] && r.u16()? != 0xFFFF {
                    r.bytes(4 + 32)?;
                }
            }
            4
        }
        153 => {
            // display name
            let refs_zero = r.bytes(6)? == [0; 6];
            if r.u32()? as i32 == -2 && refs_zero {
                skip_wstring(r)?;
            }
            0
        }
        155 => 3 + 2, // enchantment
        159 => 4 + 2, // unique id
        161 => 18 * 4 + 16,
        169 => 4 + 3 + 3 + 1,
        174 => {
            r.bytes(4 + 3)?;
            skip_wstring(r)?;
            skip_wstring(r)?;
            24 + 4 + 4
        }
        175 => {
            let n = r.u32()? as usize;
            n.checked_mul(7).ok_or("bad array size")?
        }
        176 => 8,
        // 45 (leveled creature) carries a whole base-actor record; not read here.
        _ => return Err(format!("extra data of a kind this reader doesn't know ({ty})")),
    };
    r.bytes(fixed)?;
    Ok(())
}
