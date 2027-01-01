//! The Plucky Squire `PlayerSlot<n>.sav` (an Unreal save): every saved state has a `Header` for
//! the slot list and the game's own state in `Data`, a byte array of zlib blocks. The light bulbs
//! and the moves stand in both, so what is changed in the active state's header is put into its
//! `Data` as well (`PlayerBulbs` as the float `PlayerCredits`, the moves under the same names).

use super::bytes::{i32_at, u64_at};
use super::zlib::{unzlib, zlib};

/// The kind of the save, as the Unreal reader names it.
pub const KIND: &str = "Unreal Engine save (GameSlotSave)";
const TAG: u64 = 0x9E2A_83C1;
const CHUNK: usize = 131_072;
/// Before each block: the tag, the block size, and the packed and unpacked sizes, twice.
const HEAD: usize = 48;

/// (name in the header, name in the game state, type in the header, type in the state).
const COPIES: [(&str, &str, &str, &str); 7] = [
    ("PlayerBulbs", "PlayerCredits", "IntProperty", "FloatProperty"),
    ("SwordAttackLevel", "SwordAttackLevel", "ByteProperty", "ByteProperty"),
    ("SwordThrowLevel", "SwordThrowLevel", "ByteProperty", "ByteProperty"),
    ("SpinAttackLevel", "SpinAttackLevel", "ByteProperty", "ByteProperty"),
    ("bCanThrowSword", "bCanThrowSword", "BoolProperty", "BoolProperty"),
    ("bCanSpinAttack", "bCanSpinAttack", "BoolProperty", "BoolProperty"),
    ("bCanJumpAttack", "bCanJumpAttack", "BoolProperty", "BoolProperty"),
];

/// The start of a property: its name and its type.
fn tag(name: &str, ty: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for s in [name, ty] {
        out.extend((s.len() as u32 + 1).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    }
    out
}

/// Where the property's size is (right after its name and type), looking from `from` on.
fn find(d: &[u8], from: usize, name: &str, ty: &str) -> Option<usize> {
    let t = tag(name, ty);
    Some(from + crate::fmt::find_bytes(d.get(from..)?, &t)? + t.len())
}

/// The bytes of a property's value, `at` being where its size is.
fn value(at: usize, ty: &str) -> std::ops::Range<usize> {
    let (skip, len) = match ty {
        // Size, index, the enum's name ("None"), the GUID flag.
        "ByteProperty" => (18, 1),
        // Size, index, then the value itself and the GUID flag.
        "BoolProperty" => (8, 1),
        _ => (9, 4),
    };
    at + skip..at + skip + len
}

/// The active state: where its size is, and where the size of its `Data` is.
fn state(d: &[u8]) -> Option<(usize, usize)> {
    let state = find(d, 0, "ActiveState", "StructProperty")?;
    Some((state, find(d, state, "Data", "ArrayProperty")?))
}

/// `new` is the save `old` with values changed. Changed header values go into the state too.
pub fn follow(old: &[u8], mut new: Vec<u8>) -> Result<Vec<u8>, String> {
    let (Some((was_state, was_data)), Some((state_at, data_at))) = (state(old), state(&new)) else { return Ok(new) };
    let header = |d: &[u8], from: usize, to: usize, name: &str, ty: &str| {
        let at = find(&d[..to], from, name, ty)?;
        d.get(value(at, ty)).map(<[u8]>::to_vec)
    };
    let mut wanted = Vec::new();
    for (name, inner, ty, inner_ty) in COPIES {
        let now = header(&new, state_at, data_at, name, ty);
        let Some(now) = now.filter(|n| header(old, was_state, was_data, name, ty).as_ref() != Some(n)) else { continue };
        let now = match <[u8; 4]>::try_from(now.as_slice()) {
            Ok(n) => (i32::from_le_bytes(n) as f32).to_le_bytes().to_vec(),
            Err(_) => now,
        };
        wanted.push((inner, inner_ty, now));
    }
    if wanted.is_empty() {
        return Ok(new);
    }

    const BAD: &str = "the save's game state isn't packed in the expected way";
    // Size, index, "ByteProperty" and the GUID flag come before the count.
    let count_at = data_at + 26;
    let count = i32_at(&new, count_at).and_then(|n| usize::try_from(n).ok()).ok_or(BAD)?;
    let start = count_at + 4;
    let end = start.checked_add(count).filter(|&e| e <= new.len()).ok_or(BAD)?;
    // Unpacks block after block until every value to change has been met.
    let (mut blocks, mut plain, mut p) = (Vec::new(), Vec::new(), start);
    let places = loop {
        let places: Vec<_> = wanted.iter().map(|(n, ty, _)| find(&plain, 0, n, ty).map(|at| value(at, ty)).filter(|r| r.end <= plain.len())).collect();
        if places.iter().all(Option::is_some) {
            break places.into_iter().flatten().collect::<Vec<_>>();
        }
        if p >= end {
            return Err(problem!(Missing, "the save's game state lacks a value of its header").into());
        }
        let word = |i: usize| u64_at(&new, p + 8 * i).and_then(|v| usize::try_from(v).ok());
        let (Some(packed), Some(size)) = (word(2), word(3)) else { return Err(BAD.into()) };
        if u64_at(&new, p) != Some(TAG) || word(1) != Some(CHUNK) || word(4) != Some(packed) || word(5) != Some(size) || size > CHUNK {
            return Err(BAD.into());
        }
        let next = (p + HEAD).checked_add(packed).filter(|&n| n <= end).ok_or(BAD)?;
        blocks.push((p..next, plain.len()..plain.len() + size));
        plain.extend(unzlib(&new[p + HEAD..next], size).ok_or(BAD)?);
        p = next;
    };
    for ((_, _, v), r) in wanted.iter().zip(&places) {
        plain[r.clone()].copy_from_slice(v);
    }
    // Only the blocks that hold a changed value are packed again, from the last one back.
    let mut grown = 0i64;
    for (at, part) in blocks.into_iter().rev() {
        if !places.iter().any(|r| r.start < part.end && part.start < r.end) {
            continue;
        }
        let packed = zlib(&plain[part.clone()], 6);
        let mut block = Vec::with_capacity(HEAD + packed.len());
        for v in [TAG, CHUNK as u64, packed.len() as u64, part.len() as u64, packed.len() as u64, part.len() as u64] {
            block.extend(v.to_le_bytes());
        }
        block.extend(packed);
        grown += block.len() as i64 - at.len() as i64;
        new.splice(at, block);
    }
    for size_at in [state_at, data_at, count_at] {
        let v = i32_at(&new, size_at).and_then(|v| i32::try_from(i64::from(v) + grown).ok()).ok_or(BAD)?;
        new[size_at..size_at + 4].copy_from_slice(&v.to_le_bytes());
    }
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(name: &str, ty: &str, v: &[u8]) -> Vec<u8> {
        let mut out = tag(name, ty);
        let at = value(0, ty);
        out.resize(out.len() + at.start, 0);
        out.extend(v);
        out.push(0);
        out
    }

    fn save(bulbs: i32) -> Vec<u8> {
        let plain = property("PlayerCredits", "FloatProperty", &892f32.to_le_bytes());
        let packed = zlib(&plain, 6);
        let mut block = Vec::new();
        for v in [TAG, CHUNK as u64, packed.len() as u64, plain.len() as u64, packed.len() as u64, plain.len() as u64] {
            block.extend(v.to_le_bytes());
        }
        block.extend(packed);
        let mut out = tag("ActiveState", "StructProperty");
        let state_at = out.len();
        out.extend(1000i32.to_le_bytes());
        out.extend(property("PlayerBulbs", "IntProperty", &bulbs.to_le_bytes()));
        out.extend(tag("Data", "ArrayProperty"));
        out.extend((block.len() as i32 + 4).to_le_bytes());
        out.resize(out.len() + 22, 0);
        out.extend((block.len() as i32).to_le_bytes());
        out.extend(block);
        assert_eq!(i32_at(&out, state_at), Some(1000));
        out
    }

    #[test]
    fn changed_bulbs_reach_the_game_state() {
        let old = save(892);
        assert_eq!(follow(&old, old.clone()).unwrap(), old);
        let new = follow(&old, save(5)).unwrap();
        let (_, data_at) = state(&new).unwrap();
        let start = data_at + 30;
        assert_eq!(i32_at(&new, data_at + 26), Some((new.len() - start) as i32));
        let plain = unzlib(&new[start + HEAD..], u64_at(&new, start + 24).unwrap() as usize).unwrap();
        let at = find(&plain, 0, "PlayerCredits", "FloatProperty").unwrap();
        assert_eq!(plain[value(at, "FloatProperty")], 5f32.to_le_bytes());
    }
}
