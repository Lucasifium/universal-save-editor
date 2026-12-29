//! Serious Sam 2 (`PlayerProfiles\<id>\Profile.dat`): blocks of 8 KB with a CRC-32 behind each,
//! and in them the engine's own description of data: every type with its members' names, then the
//! objects. The profile keeps what the player carried at the start of the first and of the current
//! chapter of the campaign.

use super::bytes::{i32_at, size_at, u32_at};
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::collections::HashMap;

pub const KIND: &str = "Serious Sam 2 profile";

/// A version, the size of a block and a switch; the header's own CRC-32 follows.
const HEAD: [u8; 12] = [4, 0, 0, 0, 0, 0x20, 0, 0, 1, 0, 0, 0];
const BLOCK: usize = 0x2000;
const START: &[u8] = b"CTSEMETA\xCD\xAB\x34\x12";
const GAME: &[u8] = b"$Version: Serious Sam 2;";

/// The most the public saves hold.
const MOST: i64 = 200;

/// The data without its checksums, when every one of them is right.
pub fn open(d: &[u8]) -> Option<Vec<u8>> {
    let body = d.strip_prefix(&HEAD)?;
    if u32_at(body, 0)? != super::crc32(&HEAD) {
        return None;
    }
    let mut out = Vec::with_capacity(d.len());
    for block in body[4..].chunks(BLOCK + 4) {
        let data = &block[..block.len().checked_sub(4)?];
        if u32_at(block, data.len())? != super::crc32(data) {
            return None;
        }
        out.extend_from_slice(data);
    }
    looks(&out).then_some(out)
}

pub fn pack(d: &[u8]) -> Vec<u8> {
    let mut out = HEAD.to_vec();
    out.extend(super::crc32(&HEAD).to_le_bytes());
    for block in d.chunks(BLOCK) {
        out.extend_from_slice(block);
        out.extend(super::crc32(block).to_le_bytes());
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(START) && d.get(20..20 + GAME.len()) == Some(GAME)
}

enum Type<'a> {
    Text,
    /// This many bytes: a number, a choice, or the place of an object.
    Plain(usize),
    Same(u32),
    Array(u32, usize),
    List(u32),
    Struct(Option<u32>, Vec<(&'a str, u32)>),
}

/// Something read from an object, with its place in the file.
enum Item<'a> {
    Leaf(usize),
    List(Vec<Item<'a>>),
    Struct(Vec<(&'a str, Item<'a>)>),
}

impl<'a> Item<'a> {
    fn get(&self, name: &str) -> Option<&Item<'a>> {
        match self {
            Item::Struct(of) => of.iter().find(|(n, _)| *n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    fn at(&self) -> Option<usize> {
        match self {
            Item::Leaf(at) => Some(*at),
            _ => None,
        }
    }

    fn list(&self) -> &[Item<'a>] {
        match self {
            Item::List(of) => of,
            _ => &[],
        }
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    /// How many more values may be read: a broken count must not run on for minutes.
    left: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let part = self.d.get(self.at..end)?;
        self.at = end;
        Some(part)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4).and_then(|b| u32_at(b, 0))
    }

    /// A count of things that take a byte or more each.
    fn count(&mut self) -> Option<usize> {
        let n = self.take(4).and_then(|b| size_at(b, 0))?;
        (n <= self.d.len() - self.at).then_some(n)
    }

    fn tag(&mut self, tag: &[u8]) -> Option<()> {
        (self.take(tag.len())? == tag).then_some(())
    }

    fn text(&mut self) -> Option<&'a str> {
        let n = self.count()?;
        std::str::from_utf8(self.take(n)?).ok()
    }

    fn types(&mut self) -> Option<HashMap<u32, Type<'a>>> {
        let mut types = HashMap::new();
        self.tag(b"INTY")?;
        for _ in 0..self.count()? {
            self.tag(b"DTTY")?;
            let (id, name, _, form) = (self.u32()?, self.text()?, self.u32()?, self.u32()?);
            let kind = match form {
                0 => {
                    let size = size_at(self.take(8)?, 0)?;
                    if name == "CString" { Type::Text } else { Type::Plain(size) }
                }
                1 => Type::Plain(size_at(self.take(4)?, 0)?),
                2 | 12 => {
                    self.u32()?;
                    Type::Plain(4)
                }
                4 => {
                    let of = self.u32()?;
                    self.tag(b"ADIM")?;
                    let mut n = 1usize;
                    for _ in 0..self.count()? {
                        n = n.checked_mul(self.count()?)?;
                    }
                    Type::Array(of, n)
                }
                5 => {
                    let base = self.u32()?;
                    self.tag(b"STMB")?;
                    let members = (0..self.count()?).map(|_| Some((self.text()?, self.u32()?))).collect::<Option<_>>()?;
                    Type::Struct((base != u32::MAX).then_some(base), members)
                }
                7 => Type::List(self.u32()?),
                13 => Type::Same(self.u32()?),
                _ => return None,
            };
            types.insert(id, kind);
        }
        Some(types)
    }

    fn item(&mut self, types: &HashMap<u32, Type<'a>>, id: u32, depth: usize) -> Option<Item<'a>> {
        self.left = self.left.checked_sub(1)?;
        if depth > 16 {
            return None;
        }
        let at = self.at;
        Some(match types.get(&id)? {
            Type::Text => {
                let n = self.count()?;
                self.take(n)?;
                Item::Leaf(at)
            }
            Type::Plain(n) => {
                self.take(*n)?;
                Item::Leaf(at)
            }
            Type::Same(of) => self.item(types, *of, depth + 1)?,
            Type::Array(of, n) => Item::List((0..*n).map(|_| self.item(types, *of, depth + 1)).collect::<Option<_>>()?),
            Type::List(of) => {
                self.tag(b"SSAR")?;
                Item::List((0..self.count()?).map(|_| self.item(types, *of, depth + 1)).collect::<Option<_>>()?)
            }
            Type::Struct(base, members) => {
                let mut of = match base {
                    Some(base) => match self.item(types, *base, depth + 1)? {
                        Item::Struct(of) => of,
                        _ => return None,
                    },
                    None => vec![],
                };
                for (name, id) in members {
                    of.push((*name, self.item(types, *id, depth + 1)?));
                }
                Item::Struct(of)
            }
        })
    }

    fn objects(&mut self) -> Option<HashMap<i32, Item<'a>>> {
        self.take(START.len() + 4)?;
        self.text()?;
        self.tag(b"INFO")?;
        self.take(20)?;
        self.tag(b"RFIL")?;
        for _ in 0..self.count()? {
            self.take(8)?;
            self.text()?;
        }
        for tag in [b"IDNT", b"EXTY"] {
            self.tag(tag)?;
            for _ in 0..self.count()? {
                self.u32()?;
                self.text()?;
            }
        }
        let types = self.types()?;
        self.tag(b"EXOB")?;
        let n = self.count()?;
        self.take(n.checked_mul(16)?)?;
        self.tag(b"OBTY")?;
        let kinds: HashMap<u32, u32> = (0..self.count()?).map(|_| Some((self.u32()?, self.u32()?))).collect::<Option<_>>()?;
        self.tag(b"EDTY")?;
        (self.u32()? == 0).then_some(())?;
        self.tag(b"OBJS")?;
        let mut out = HashMap::new();
        for _ in 0..self.count()? {
            let id = self.u32()?;
            self.u32()?;
            out.insert(i32::try_from(id).ok()?, self.item(&types, *kinds.get(&id)?, 0)?);
        }
        self.tag(b"EDOB")?;
        Some(out)
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a Serious Sam 2 profile".into());
    }
    let objects = Reader { d, at: 0, left: 1 << 20 }.objects().ok_or("the profile's objects can't be read")?;
    let mut b = Builder::new(d);
    let most = i64::from(i32::MAX);
    for status in objects.values() {
        for (name, member) in [("First chapter", "sls_scsFirstChapter"), ("Current chapter", "sls_scsCurrentChapter")] {
            let Some(chapter) = status.get(member) else { continue };
            // A chapter that wasn't reached yet has no players.
            let players = chapter.get("scs_ahpsPlayerData").map_or(&[][..], Item::list);
            let players: Vec<&Item> = players.iter().filter_map(|p| objects.get(&i32_at(d, p.at()?)?)).collect();
            if players.is_empty() {
                continue;
            }
            let stats = chapter.get("scs_gsGameStats");
            for (label, member) in [("Score", "gs_slScore"), ("Kills", "gs_ctKills"), ("Secrets", "gs_ctSecrets")] {
                if let Some(at) = stats.and_then(|s| s.get(member)?.at()) {
                    b.ranged(&[name, label], at, Kind::I32, 0, most);
                }
            }
            for (n, player) in players.into_iter().enumerate() {
                let who = format!("Player {}", n + 1);
                for (label, member, most) in [("Health", "ps_slHealth", MOST), ("Armor", "ps_slArmor", MOST), ("Lives", "ps_ctLives", most)] {
                    if let Some(at) = player.get(member).and_then(Item::at) {
                        b.ranged(&[name, &who, label], at, Kind::I32, 0, most);
                    }
                }
                for (n, ammo) in player.get("ps_aslAmmoQuantity").map_or(&[][..], Item::list).iter().enumerate() {
                    if let Some(at) = ammo.at() {
                        b.ranged(&[name, &who, "Ammo", &format!("Ammo {}", n + 1)], at, Kind::I32, 0, most);
                    }
                }
            }
        }
    }
    if b.is_empty() {
        return Err("the profile has no campaign in progress".into());
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn n(v: i32) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }

    fn s(t: &str) -> Vec<u8> {
        [n(t.len() as i32), t.as_bytes().to_vec()].concat()
    }

    fn sample() -> Vec<u8> {
        let ty = |id: i32, name: &str, form: i32, rest: Vec<u8>| [b"DTTY".to_vec(), n(id), s(name), n(1), n(form), rest].concat();
        let members = |of: &[(&str, i32)]| [n(-1), b"STMB".to_vec(), n(of.len() as i32), of.iter().flat_map(|(m, t)| [s(m), n(*t)].concat()).collect()].concat();
        let types = [
            ty(1, "CString", 0, [n(4), n(4)].concat()),
            ty(2, "SLONG", 0, [n(4), n(4)].concat()),
            ty(3, "INDEX", 13, n(2)),
            ty(4, "SLONG[2]", 4, [n(2), b"ADIM".to_vec(), n(1), n(2)].concat()),
            ty(5, "SPlayerSave", 5, members(&[("ps_strPlayerName", 1), ("ps_aslAmmoQuantity", 4), ("ps_slHealth", 2), ("ps_slArmor", 2), ("ps_ctLives", 3)])),
            ty(6, "Handle<CPlayerSave>", 12, n(5)),
            ty(7, "CStaticStackArray<Handle>", 7, n(6)),
            ty(8, "SGameInfo", 5, members(&[("gs_ctKills", 3), ("gs_slScore", 2)])),
            ty(9, "CChapterSaveGame", 5, members(&[("scs_strWorld", 1), ("scs_gsGameStats", 8), ("scs_ahpsPlayerData", 7)])),
            ty(10, "CStoredLevelStatus", 5, members(&[("sls_scsFirstChapter", 9), ("sls_scsCurrentChapter", 9)])),
        ];
        let objects = [
            [n(0), n(0), s(""), n(0), n(0), b"SSAR".to_vec(), n(1), n(-1), s("Jungle.wld"), n(12), n(3400), b"SSAR".to_vec(), n(2), n(1), n(-1)].concat(),
            [n(1), n(0), s("Player"), n(30), n(5), n(90), n(10), n(4)].concat(),
        ];
        let d = [
            START.to_vec(), n(8), s("$Version: Serious Sam 2; 2.070.00"), b"INFO".to_vec(), vec![0; 20], b"RFIL".to_vec(), n(0), b"IDNT".to_vec(), n(1), n(0), s("Fire"), b"EXTY".to_vec(), n(0),
            b"INTY".to_vec(), n(10), types.concat(), b"EXOB".to_vec(), n(0), b"OBTY".to_vec(), n(2), n(0), n(10), n(1), n(5), b"EDTY".to_vec(), n(0), b"OBJS".to_vec(), n(2), objects.concat(),
            b"EDOB".to_vec(), n(0), b"METAEND ".to_vec(), vec![0; 9000],
        ];
        pack(&d.concat())
    }

    #[test]
    fn a_campaign_in_progress() {
        let d = sample();
        let plain = open(&d).unwrap();
        assert_eq!(pack(&plain), d);
        let mut doc = parse(&plain).unwrap();
        assert_eq!(doc.view, json!({"Current chapter": {"Score": 3400, "Kills": 12, "Player 1": {"Health": 90, "Armor": 10, "Lives": 4, "Ammo": {"Ammo 1": 30, "Ammo 2": 5}}}}));
        assert!(doc.set("/Current chapter/Player 1/Health", Value::from(201)).is_err());
        doc.set("/Current chapter/Player 1/Lives", Value::from(20)).unwrap();
        let out = pack(&doc.to_bytes().unwrap());
        assert_eq!(parse(&open(&out).unwrap()).unwrap().view, doc.view);
        crate::edit_fuzz::edits_hold("Profile.dat", &d, 20);
    }

    #[test]
    fn a_broken_block_or_a_cut_profile_is_refused() {
        let d = sample();
        for at in [0, 13, 40, d.len() - 2] {
            let mut x = d.clone();
            x[at] ^= 1;
            assert!(open(&x).is_none(), "{at}");
        }
        let plain = open(&d).unwrap();
        let end = memchr::memmem::find(&plain, b"EDOB").unwrap();
        for cut in 0..end + 3 {
            assert!(parse(&plain[..cut]).is_err(), "{cut}");
        }
    }
}
