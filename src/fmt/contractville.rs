//! ContractVille: `Level.sav` of the Easy Multi Save plugin, unpacked. The size of all that
//! follows, then every actor of the town with its own property list. The money, the players and
//! the company's fame are found by the names of their properties.

use super::fields::{unique, Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{tag, tags, Tag};
use crate::tree::TreeDoc;

pub const KIND: &str = "ContractVille save";
const MONEY: &[u8] = b"\x06\0\0\0money\0\x0c\0\0\0IntProperty\0";
const PROFILES: &[u8] = b"\x1b\0\0\0S_AllProfilesSavedVariable\0\x0e\0\0\0ArrayProperty\0";
const FAME: &[u8] = b"\x07\0\0\0FameXP\0\x0c\0\0\0IntProperty\0";

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    memchr::memmem::find(d, what)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 4096 && u32_at(d, 0) == Some(d.len() as u32 - 4) && find(d, MONEY).is_some() && find(d, PROFILES).is_some()
}

/// Names from the game's own structures end in a number and an id.
fn named<'a, 'b>(list: &'b [Tag<'a>], name: &str) -> Option<&'b Tag<'a>> {
    list.iter().find(|t| t.name.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('_')))
}

fn string(d: &[u8], at: usize) -> Option<String> {
    let n = u32_at(d, at)? as i32;
    let from = at + 4;
    if n >= 0 {
        return Some(String::from_utf8_lossy(d.get(from..from + n as usize)?).trim_end_matches('\0').to_string());
    }
    let raw = d.get(from..from.checked_add((n.unsigned_abs() as usize).saturating_mul(2))?)?;
    let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(String::from_utf16_lossy(&units).trim_end_matches('\0').to_string())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "not a ContractVille save".to_string();
    if !looks(d) {
        return Err(bad());
    }
    let mut b = Builder::new(d);
    let whole = |at: Option<usize>| at.and_then(|at| tag(d, at)).and_then(|t| t.whole());
    b.ranged(&["Company", "Money"], whole(find(d, MONEY)).ok_or_else(bad)?, Kind::I32, 0, i32::MAX.into());
    if let Some(at) = whole(find(d, FAME)) {
        b.ranged(&["Company", "Fame experience"], at, Kind::I32, 0, i32::MAX.into());
    }
    let list = find(d, PROFILES).and_then(|at| tag(d, at)).ok_or_else(bad)?;
    let mut seen = vec![];
    for who in super::ue_tags::items(d, &list).ok_or_else(bad)? {
        let name = named(&who, "PlayerName").and_then(|t| string(d, t.at)).unwrap_or_default();
        let name = unique(&mut seen, if name.is_empty() { "Player" } else { &name });
        if let Some(at) = named(&who, "PlayerXP").and_then(|t| t.whole()) {
            b.ranged(&["Players", &name, "Experience"], at, Kind::I32, 0, i32::MAX.into());
        }
        if let Some(t) = named(&who, "PlayerLevel").filter(|t| t.kind == "ByteProperty" && t.end - t.at == 1) {
            b.field(&["Players", &name, "Level"], t.at, Kind::U8);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, kind: &str, about: &[u8], v: &[u8]) -> Vec<u8> {
        [&s(name), &s(kind), &(v.len() as u64).to_le_bytes()[..], about, &[0], v].concat()
    }

    pub fn sample() -> Vec<u8> {
        let int = |n: &str, v: i32| prop(n, "IntProperty", &[], &v.to_le_bytes());
        let who = |name: &[u8], xp: i32, level: u8| {
            let name = prop("PlayerName_24_0CEF", "StrProperty", &[], name);
            [name, prop("PlayerLevel_62_0101", "ByteProperty", &s("None"), &[level]), int("PlayerXP_44_8A48", xp), s("None")].concat()
        };
        let first = [&(-3i32).to_le_bytes()[..], "Ян\0".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>().as_slice()].concat();
        let players = [who(&first, 900, 4), who(&s("Player"), 20, 1)].concat();
        let list = [&2u32.to_le_bytes(), &prop("S_AllProfilesSavedVariable", "StructProperty", &[s("S_ProfilesSavedVariable"), vec![3; 16]].concat(), &players)[..]].concat();
        let body = [
            vec![0; 4200],
            int("blockedMoney", 0),
            int("money", 50_000),
            prop("S_AllProfilesSavedVariable", "ArrayProperty", &s("StructProperty"), &list),
            s("None"),
            int("FameXP", 946),
            s("None"),
        ]
        .concat();
        [&(body.len() as u32).to_le_bytes()[..], &body].concat()
    }

    #[test]
    fn reads_the_company_and_its_players() {
        let t = parse(&sample()).unwrap();
        assert_eq!(t.view, serde_json::json!({
            "Company": {"Money": 50_000, "Fame experience": 946},
            "Players": {"Ян": {"Experience": 900, "Level": 4}, "Player": {"Experience": 20, "Level": 1}},
        }));
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = sample();
        for end in 0..d.len() {
            assert!(parse(&d[..end]).is_err());
        }
        for at in 4200..d.len() {
            let mut d = d.clone();
            d[at] = 0xFF;
            let _ = parse(&d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
