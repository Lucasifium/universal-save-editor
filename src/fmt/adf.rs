//! theHunter: Call of the Wild profile (`thp_player_profile_adf`): an Avalanche ADF file (the
//! type definitions travel with the data), here with a five-byte prefix. The profile is the
//! first instance; its struct's members give each value's offset, so the screen edits the
//! level, XP, skill and perk points and cash in place. Nothing is checksummed in this layout.
//!
//! Layout (offsets from the " FDA" magic): version, instance count/offset, type-definition
//! count/offset, string-hash count/offset, name count/offset, total size; each instance is
//! (name hash, type hash, offset, size, name index) and each struct member is (name index u64,
//! type hash, size, offset, default). Names are length-prefixed in one table.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "theHunter: Call of the Wild profile";

pub(super) fn u32at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}
pub(super) fn f32at(d: &[u8], at: usize) -> Option<f32> {
    u32at(d, at).map(f32::from_bits)
}

/// Where the ADF header starts (the magic is " FDA" in the file).
fn base(d: &[u8]) -> Option<usize> {
    [0usize, 5].into_iter().find(|&b| d.get(b..b + 4) == Some(b" FDA"))
}

/// One type of the file's own definitions.
#[derive(Debug)]
pub(super) enum Type {
    Struct { size: usize, members: Vec<Member> },
    /// An array of this type.
    Array(u32),
    Other,
}

#[derive(Debug)]
pub(super) struct Member {
    name: String,
    ty: u32,
    size: usize,
    at: usize,
}

/// The parts of an ADF file that say where its values are.
pub(super) struct Adf<'a> {
    d: &'a [u8],
    pub types: HashMap<u32, Type>,
    root: u32,
    /// Where the instance starts; the places of its arrays count from here.
    pub start: usize,
}

impl<'a> Adf<'a> {
    pub fn read(d: &'a [u8]) -> Option<Self> {
        let b = base(d)?;
        if u32at(d, b + 4)? != 4 {
            return None;
        }
        let head = |i: usize| u32at(d, b + 8 + 4 * i).map(|v| v as usize);
        let (instances, inst, defs, defs_at, names, names_at) = (head(0)?, head(1)?, head(2)?, head(3)?, head(6)?, head(7)?);
        if instances == 0 || defs == 0 || names > 4096 || defs > 4096 {
            return None;
        }
        let n0 = b + names_at;
        let mut p = n0 + names;
        let mut words = vec![];
        for &l in d.get(n0..p)? {
            words.push(String::from_utf8_lossy(d.get(p..p + l as usize)?).to_string());
            p += l as usize + 1;
        }
        // A definition is 40 bytes; a struct's members (32 bytes each) follow it.
        let mut types = HashMap::new();
        let mut p = b + defs_at;
        for _ in 0..defs {
            let (kind, size, hash, element, count) = (u32at(d, p)?, u32at(d, p + 4)? as usize, u32at(d, p + 12)?, u32at(d, p + 28)?, u32at(d, p + 36)?);
            p += 40;
            let ty = match kind {
                1 => {
                    let mut members = vec![];
                    for _ in 0..count {
                        let name = words.get(u32at(d, p)? as usize)?.clone();
                        members.push(Member { name, ty: u32at(d, p + 8)?, size: u32at(d, p + 12)? as usize, at: u32at(d, p + 16)? as usize & 0xFF_FFFF });
                        p += 32;
                    }
                    Type::Struct { size, members }
                }
                3 => Type::Array(element),
                _ => Type::Other,
            };
            types.insert(hash, ty);
        }
        let inst = b + inst;
        Some(Self { d, types, root: u32at(d, inst + 4)?, start: b + u32at(d, inst + 8)? as usize })
    }

    pub fn root_type(&self) -> u32 {
        self.root
    }

    fn members(&self, ty: u32) -> &[Member] {
        match self.types.get(&ty) {
            Some(Type::Struct { members, .. }) => members,
            _ => &[],
        }
    }

    /// Where a member is inside its struct, and its type.
    pub fn member(&self, ty: u32, name: &str) -> Option<(usize, u32)> {
        self.members(ty).iter().find(|m| m.name == name).map(|m| (m.at, m.ty))
    }

    /// The type an array holds.
    pub fn element(&self, ty: u32) -> Option<u32> {
        match self.types.get(&ty)? {
            Type::Array(of) => Some(*of),
            _ => None,
        }
    }

    /// The bytes of the array whose place and count are at `at`, `size` bytes to an element.
    pub fn span(&self, at: usize, size: usize) -> Option<(usize, usize)> {
        let (from, n) = (self.start + u32at(self.d, at)? as usize, u32at(self.d, at + 8)? as usize);
        let len = n.checked_mul(size)?;
        (from.checked_add(len)? <= self.d.len()).then_some((from, len))
    }

    /// Where each struct of an array starts.
    pub fn items(&self, at: usize, ty: u32) -> Option<impl Iterator<Item = usize>> {
        let Some(Type::Struct { size: size @ 1.., .. }) = self.types.get(&ty) else { return None };
        let (from, len) = self.span(at, *size)?;
        Some((from..from + len).step_by(*size))
    }
}

/// The first struct's members, and where its data starts in the file.
fn members(d: &[u8]) -> Option<(Vec<(String, usize, usize)>, usize)> {
    let f = Adf::read(d)?;
    let m: Vec<_> = f.members(f.root).iter().map(|m| (m.name.clone(), m.at, m.size)).collect();
    (!m.is_empty()).then_some((m, f.start))
}

pub fn looks(d: &[u8]) -> bool {
    members(d).is_some_and(|(m, _)| m.iter().any(|(n, ..)| n == "Cash") && m.iter().any(|(n, ..)| n == "SkillPoints"))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (m, at) = members(d).ok_or(problem!(OtherFile, "not a theHunter profile"))?;
    if !m.iter().any(|(n, ..)| n == "Cash") {
        return Err(problem!(OtherFile, "not a theHunter profile").into());
    }
    let mut b = Builder::new(d);
    for (label, key) in [("Cash", "Cash"), ("Level", "Level"), ("XP", "Xp"), ("Skill points", "SkillPoints"), ("Perk points", "PerkPoints")] {
        if let Some((_, off, 4)) = m.iter().find(|(n, ..)| n == key) {
            b.field(&["Hunter", label], at + off, Kind::U32);
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first. The skill points already spent are stored per skill tree and are left as they are.")))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::Value;

    pub struct Field {
        pub name: &'static str,
        pub ty: u32,
        pub at: u32,
    }

    /// A version-4 ADF with these types (kind, hash, size, element type, members), the first of
    /// them being the instance's.
    pub fn file(types: &[(u32, u32, u32, u32, Vec<Field>)], data: &[u8]) -> Vec<u8> {
        let mut names = vec!["0"];
        let mut defs = vec![];
        for (kind, hash, size, of, members) in types {
            for v in [*kind, *size, 0, *hash, 0, 0, 0, *of, 0, members.len() as u32] {
                defs.extend(v.to_le_bytes());
            }
            for m in members {
                let n = names.iter().position(|n| *n == m.name).unwrap_or_else(|| {
                    names.push(m.name);
                    names.len() - 1
                });
                for v in [n as u32, 0, m.ty, 4, m.at, 0, 0, 0] {
                    defs.extend(v.to_le_bytes());
                }
            }
        }
        let inst = 0x40 + data.len() as u32;
        let words = inst + 24 + defs.len() as u32;
        let mut f = vec![1, 1, 0, 0, 0];
        f.extend(b" FDA");
        for v in [4, 1, inst, types.len() as u32, inst + 24, 0, 0, names.len() as u32, words, 0] {
            f.extend(v.to_le_bytes());
        }
        f.resize(5 + 0x40, 0);
        f.extend(data);
        for v in [0, types[0].1, 0x40, data.len() as u32, 0, 0] {
            f.extend(v.to_le_bytes());
        }
        f.extend(defs);
        f.extend(names.iter().map(|n| n.len() as u8));
        for n in names {
            f.extend(n.bytes().chain([0]));
        }
        f
    }

    /// A tiny version-4 ADF: one struct type (Cash, Level, SkillPoints, PerkPoints, Xp) and one instance.
    fn profile() -> Vec<u8> {
        let names = ["0", "Prof", "Cash", "Level", "SkillPoints", "PerkPoints", "Xp"];
        let mut table: Vec<u8> = names.iter().map(|n| n.len() as u8).collect();
        for n in names {
            table.extend_from_slice(n.as_bytes());
            table.push(0);
        }
        let hash = 0x1234_5678u32;
        let mut ty = vec![];
        for v in [1u32, 20, 4, hash] {
            ty.extend_from_slice(&v.to_le_bytes());
        }
        ty.extend_from_slice(&1u64.to_le_bytes());
        ty.extend_from_slice(&[0u8; 12]);
        ty.extend_from_slice(&5u32.to_le_bytes());
        for (i, off) in [(2u64, 0u32), (3, 4), (4, 8), (5, 12), (6, 16)] {
            ty.extend_from_slice(&i.to_le_bytes());
            ty.extend_from_slice(&0x075e_4e4fu32.to_le_bytes());
            ty.extend_from_slice(&4u32.to_le_bytes());
            ty.extend_from_slice(&off.to_le_bytes());
            ty.extend_from_slice(&[0u8; 12]);
        }
        let data_len = 20usize;
        let inst_off = 0x40 + data_len;
        let ty_off = inst_off + 24;
        let name_off = ty_off + ty.len();
        let mut f = vec![1, 1, 0, 0, 0];
        f.extend_from_slice(b" FDA");
        for v in [4u32, 1, inst_off as u32, 1, ty_off as u32, 0, 0, 1 + names.len() as u32 - 1, name_off as u32, 0] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.resize(5 + 0x40, 0);
        let mut data = vec![0u8; data_len];
        data[0..4].copy_from_slice(&1500u32.to_le_bytes());
        data[4..8].copy_from_slice(&60u32.to_le_bytes());
        f.extend_from_slice(&data);
        for v in [0u32, hash, 0x40, data_len as u32] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.extend_from_slice(&[0u8; 8]);
        f.extend_from_slice(&ty);
        f.extend_from_slice(&table);
        f
    }

    #[test]
    fn cash_and_level_edit_in_place() {
        let d = profile();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Hunter/Cash"), Some(&Value::from(1500)));
        assert_eq!(doc.view.pointer("/Hunter/Level"), Some(&Value::from(60)));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Hunter/Cash", Value::from(999_999)).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(u32::from_le_bytes(out[5 + 0x40..5 + 0x44].try_into().unwrap()), 999_999);
        assert_eq!(out.len(), d.len());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("profile", &profile(), 30);
    }
}
