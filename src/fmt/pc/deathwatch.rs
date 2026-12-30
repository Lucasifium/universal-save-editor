//! Warhammer 40,000: Deathwatch's `dw_metagame.save` and The Admin's `PlayerSave.sav`: Unreal
//! property lists without the header a save usually starts with.

use super::super::bytes::u32_at;
use super::super::fields::{Builder, Checksum, Kind};
use super::super::find_bytes;
use super::super::ue_tags::text;
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const DEATHWATCH: &str = "Warhammer 40,000: Deathwatch campaign";
const ADMIN: &str = "The Admin save";
/// The places of a marine's experience and level among the numbers of the stat sheet.
const XP: u32 = 12;
const LEVEL: u32 = 15;

/// The whole numbers called `name`, with their place in a fixed row.
fn wholes<'a>(d: &'a [u8], name: &str) -> impl Iterator<Item = (usize, u32)> + 'a {
    let head = [&[name.len() as u8 + 1, 0, 0, 0], name.as_bytes(), b"\0\x0c\0\0\0IntProperty\0\x04\0\0\0"].concat();
    let mut from = 0;
    std::iter::from_fn(move || {
        let at = from + find_bytes(&d[from..], &head)? + head.len();
        from = at;
        Some((at + 4, u32_at(d, at)?))
    })
}

fn whole(d: &[u8], name: &str) -> Option<(usize, i64)> {
    let at = wholes(d, name).next()?.0;
    Some((at, i64::from(u32_at(d, at)? as i32)))
}

fn deathwatch(d: &[u8]) -> bool {
    d.starts_with(b"\x17\0\0\0/Script/DeathwatchGame\0\x09\0\0\0Metagame\0")
}

fn admin(d: &[u8]) -> bool {
    d.starts_with(b"\x0e\0\0\0BP_Savegame_C\0") && whole(d, "AdminEXP").is_some()
}

pub fn looks(d: &[u8]) -> bool {
    deathwatch(d) || admin(d)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let mut b = Builder::new(d);
    if admin(d) {
        let mut add = |name: &str, label: &str, most: i64| {
            let (at, now) = whole(d, name)?;
            b.ranged(&["Admin", label], at, Kind::I32, 0, most.max(now))
        };
        // The highest in public saves, as for the requisition below.
        add("SkillPoin", tx("Skill points"), 13).ok_or(ODD)?;
        add("AdminEXP", tx("Experience"), 35_535).ok_or(ODD)?;
        b.info(&["Admin", tx("Level")], whole(d, "AdminLevel").ok_or(ODD)?.1);
        return Ok(b.finish(ADMIN, Checksum::None));
    }
    let (at, now) = whole(d, "Requisition").ok_or(ODD)?;
    b.ranged(&["Kill team", tx("Requisition")], at, Kind::I32, 0, 10_000_020.max(now));
    if let Some((at, _)) = whole(d, "NumUnopenedPacks") {
        b.shown(&["Kill team", tx("Unopened packs")], at, Kind::I32);
    }
    let start = b"\x09\0\0\0UnitName\0\x0c\0\0\0StrProperty\0";
    let mut from = 0;
    let names: Vec<usize> = std::iter::from_fn(|| {
        from += find_bytes(&d[from..], start)? + start.len();
        Some(from + 8)
    })
    .collect();
    b.info(&["Kill team", tx("Marines")], names.len());
    for (i, &at) in names.iter().enumerate() {
        let part = &d[..names.get(i + 1).copied().unwrap_or(d.len())];
        let stat = |place| wholes(part.get(at..).unwrap_or_default(), "Stats").find(|(_, p)| *p == place).and_then(|(o, _)| u32_at(part, at + o));
        // Only marines that have fought have these two.
        if let (Some((name, _)), Some(xp), Some(level)) = (text(d, at), stat(XP), stat(LEVEL)) {
            let who = format!("{:02}. {name}", i + 1);
            b.info(&["Marines", &who, tx("Level")], level);
            b.info(&["Marines", &who, tx("Experience")], xp);
        }
    }
    Ok(b.finish(DEATHWATCH, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &str, kind: &str, place: u32, value: &[u8]) -> Vec<u8> {
        let word = |s: &str| [&(s.len() as u32 + 1).to_le_bytes(), s.as_bytes(), b"\0"].concat();
        [word(name), word(kind), (value.len() as u32).to_le_bytes().to_vec(), place.to_le_bytes().to_vec(), value.to_vec()].concat()
    }

    fn number(name: &str, place: u32, n: i32) -> Vec<u8> {
        tag(name, "IntProperty", place, &n.to_le_bytes())
    }

    fn campaign() -> Vec<u8> {
        let mut d = b"\x17\0\0\0/Script/DeathwatchGame\0\x09\0\0\0Metagame\0".to_vec();
        d.extend([number("Requisition", 0, 350), number("NumUnopenedPacks", 0, 2)].concat());
        d.extend(tag("UnitName", "StrProperty", 0, b"\x06\0\0\0Titus\0"));
        d.extend([number("Stats", 0, 240), number("Stats", XP, 1_200), number("Stats", LEVEL, 7)].concat());
        d
    }

    #[test]
    fn requisition_and_marines() {
        let d = campaign();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!((&doc.view["Marines"]["01. Titus"]["Level"], &doc.view["Marines"]["01. Titus"]["Experience"]), (&7.into(), &1_200.into()));
        doc.set("/Kill team/Requisition", 9_000.into()).unwrap();
        assert!(!doc.editable.contains_key("/Kill team/Unopened packs"));
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Kill team"]["Requisition"], 9_000);
    }

    #[test]
    fn admin_points() {
        let d = [b"\x0e\0\0\0BP_Savegame_C\0".to_vec(), number("SkillPoin", 0, 13), number("AdminLevel", 0, 14), number("AdminEXP", 0, 35_535)].concat();
        let mut doc = parse(&d).unwrap();
        doc.set("/Admin/Skill points", 9.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view["Admin"]["Skill points"], 9);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("dw_metagame.save", &campaign(), 30);
    }
}
