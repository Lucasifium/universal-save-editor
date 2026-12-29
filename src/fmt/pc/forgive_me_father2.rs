//! Forgive Me Father 2 `FMF2_Save.sav`: Unreal chunks of up to 128 KiB, and in them a length
//! (written twice) and an Unreal 4 property list. The player is in it twice: as they are and as
//! they came into the level.

use super::super::bytes::le32;
use super::super::fields::{Builder, Checksum, Kind};
use super::super::uprops::{get, int, int_at, props4, spaced, structs4, text_of, u32_at, Props};
use super::super::zlib::{unzlib_up_to, zlib};
use super::ODD;
use crate::i18n::tx;
use crate::tree::TreeDoc;

const KIND: &str = "Forgive Me Father 2 save";
/// The chunk's mark, 128 KiB as the most a chunk holds, and 3 for zlib.
const TAG: [u8; 17] = [0xC1, 0x83, 0x2A, 0x9E, 0x22, 0x22, 0x22, 0x22, 0, 0, 2, 0, 0, 0, 0, 0, 3];
const CHUNK: usize = 0x2_0000;
/// The mark, the sizes of all of it, and the sizes of the one piece in a chunk.
const HEAD: usize = 49;
const LIMIT: usize = 64 << 20;
const LIST: usize = 8;

const AMMO: [(&str, &str); 5] = [
    ("Lite", tx("Light ammo")),
    ("Shotgun", tx("Shotgun shells")),
    ("Heavy", tx("Heavy ammo")),
    ("Rocket", tx("Rockets")),
    ("Exotic", tx("Exotic ammo")),
];
/// What the Dark Tome holds: the array's name, the start of its ids, and the panel.
const TOME: [(&str, &str, &str); 2] = [("SaveMadnessDetails", "MadnessEffect", "Abilities"), ("SaveMadnessPerkDetails", "MadnessPerk", "Perks")];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut at = 0;
    while at < d.len() {
        let head = d.get(at..at + HEAD).filter(|h| h.starts_with(&TAG))?;
        let (packed, size) = (u32_at(head, 17)?, u32_at(head, 25)?);
        if head[17..33] != head[33..49] || size > CHUNK || out.len() > LIMIT {
            return None;
        }
        at += HEAD;
        out.extend(unzlib_up_to(d.get(at..at.checked_add(packed)?)?, size).filter(|p| p.len() == size)?);
        at += packed;
    }
    Some(out)
}

fn pack(_: &[u8], plain: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    for piece in plain.chunks(CHUNK) {
        let z = zlib(piece, 6);
        out.extend(TAG);
        for _ in 0..2 {
            out.extend((z.len() as u64).to_le_bytes());
            out.extend((piece.len() as u64).to_le_bytes());
        }
        out.extend(z);
    }
    out
}

/// The whole list and the player's part of it.
fn lists(d: &[u8]) -> Option<(Props, Props)> {
    let (all, end) = props4(d, LIST)?;
    if end + 4 != d.len() || u32_at(d, 0)? + 4 != d.len() || u32_at(d, 4)? + 8 != d.len() {
        return None;
    }
    let player = props4(d, get(&all, "SavePlayer")?.at)?.0;
    get(&player, "LiteCapacity")?;
    Some((all, player))
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&TAG) && unpack(d).is_some_and(|plain| lists(&plain).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let plain = unpack(d).ok_or(ODD)?;
    let (all, player) = lists(&plain).ok_or(ODD)?;
    let mut b = Builder::new(&plain);
    b.inside(d, pack);
    let character = get(&player, "SaveCharacter").and_then(|p| props4(&plain, p.at)).map(|(l, _)| l).unwrap_or_default();
    if let Some(level) = text_of(&plain, &character, "SavedLevelName") {
        b.info(&["Save", "Level"], spaced(&level));
    }
    for (label, name) in [("Dark Tome tokens", "MadnessCurrency"), ("Weapon tokens", "WeaponCurrency")] {
        if let Some(n) = int(&plain, &player, name) {
            b.info(&["Player", label], n);
        }
    }
    if let Some(p) = get(&player, "Armor").filter(|p| p.ty == "FloatProperty" && p.end - p.at == 4) {
        b.info(&["Player", "Armor"], f64::from(f32::from_bits(le32(&plain, p.at))));
    }
    if let Some(p) = get(&player, "bIsFlashLightUnlocked").filter(|p| p.ty == "BoolProperty") {
        if let Some(flag) = flag_at(&plain, p.at) {
            b.tick(&["Player", "Flashlight"], flag, Kind::U8, 0);
        }
    }
    for (name, label) in AMMO {
        let now = int_at(&player, &format!("{name}Current"));
        if let (Some(at), Some(most)) = (now, int(&plain, &player, &format!("{name}Capacity"))) {
            // Some weapons come with more than there is room for.
            let most = i64::from(most).max(i64::from(le32(&plain, at) as i32));
            b.ranged(&["Ammunition", label], at, Kind::I32, 0, most);
        }
    }
    for (name, start, panel) in TOME {
        let Some((count, mut at)) = get(&all, name).and_then(|p| structs4(&plain, p)) else { continue };
        for _ in 0..count {
            let Some((entry, next)) = props4(&plain, at) else { break };
            at = next;
            let Some(id) = text_of(&plain, &entry, "MadnessEffect") else { continue };
            let Some(short) = id.strip_prefix(start) else { continue };
            if let Some(flag) = get(&entry, "bUnlocked").and_then(|p| flag_at(&plain, p.at)) {
                b.tick(&[panel, &spaced(short), "Unlocked"], flag, Kind::U8, 0);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

/// Yes or no stands in front of the mark that ends a property's head.
fn flag_at(d: &[u8], end: usize) -> Option<usize> {
    let at = end.checked_sub(2)?;
    (d[at] <= 1 && d[at + 1] == 0).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::unreal_samples::words;

    fn prop(name: &str, ty: &str, extra: &[u8], value: &[u8]) -> Vec<u8> {
        [&words(name), &words(ty), &(value.len() as u64).to_le_bytes()[..], extra, &[0], value].concat()
    }

    fn group(name: &str, of: &str, list: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", &[words(of), vec![0; 16]].concat(), &[list.concat(), words("None")].concat())
    }

    fn number(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn yes(name: &str, on: bool) -> Vec<u8> {
        prop(name, "BoolProperty", &[on.into()], &[])
    }

    fn plain() -> Vec<u8> {
        let player = group(
            "SavePlayer",
            "SavePlayerStruct",
            &[
                number("LiteCurrent", 7),
                number("ExoticCurrent", 195),
                number("LiteCapacity", 18),
                number("ExoticCapacity", 135),
                prop("Armor", "FloatProperty", &[], &100f32.to_le_bytes()),
                group("SaveCharacter", "SavingCharacterStruct", &[prop("SavedLevelName", "StrProperty", &[], &words("MetroStation1"))]),
                yes("bIsFlashLightUnlocked", false),
                number("WeaponCurrency", 16),
            ],
        );
        let perk = |id: &str, on| [prop("MadnessEffect", "ByteProperty", &words("EMadnessPerk"), &words(id)), yes("bOwned", false), yes("bUnlocked", on), words("None")].concat();
        let perks = [perk("MadnessPerkQuickDraw", false), perk("MadnessPerkKnockback", true)].concat();
        let of = [words("MadnessPerkDetails"), vec![0; 17]].concat();
        let array = [&2u32.to_le_bytes()[..], &words("SaveMadnessPerkDetails"), &words("StructProperty"), &(perks.len() as u64).to_le_bytes(), &of, &perks].concat();
        let noise: Vec<u8> = (0..150_000u32).map(|i| (i.wrapping_mul(0x9E37_79B1) >> 24) as u8).collect();
        let list = [player, prop("SaveMadnessPerkDetails", "ArrayProperty", &words("StructProperty"), &array), prop("SaveDecals", "ArrayProperty", &words("ByteProperty"), &noise), words("None"), vec![0; 4]].concat();
        [&(list.len() as u32 + 4).to_le_bytes()[..], &(list.len() as u32).to_le_bytes(), &list].concat()
    }

    #[test]
    fn ammo_and_the_tome() {
        let was = plain();
        let d = pack(&[], &was);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Save"]["Level"], "Metro Station1");
        t.set("/Ammunition/Light ammo", 18.into()).unwrap();
        assert!(t.set("/Ammunition/Light ammo", 19.into()).is_err());
        t.set("/Ammunition/Exotic ammo", 195.into()).unwrap();
        t.set("/Perks/Quick Draw/Unlocked", true.into()).unwrap();
        t.set("/Player/Flashlight", true.into()).unwrap();
        let out = unpack(&t.to_bytes().unwrap()).unwrap();
        assert_eq!((0..out.len()).filter(|&i| out[i] != was[i]).count(), 3);
        let view = parse(&t.to_bytes().unwrap()).unwrap().view;
        assert_eq!((&view["Perks"]["Quick Draw"]["Unlocked"], &view["Player"]["Flashlight"]), (&true.into(), &true.into()));
    }

    #[test]
    fn other_files_are_left_alone() {
        let d = pack(&[], &plain());
        assert!(!looks(&d[..d.len() - 1]));
        assert!(!looks(&pack(&[], &[8; 400])));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &pack(&[], &plain()), 30);
    }
}
