//! Forgive Me Father saves (`<slot>_Player.sav`): one zlib-packed Unreal chunk with where the
//! player stands, the length of the property list and the list itself. The game keeps the most of
//! each kind of ammunition, health and armor next to what is left.

use super::fields::{read, Builder, Checksum, Kind};
use super::uprops::{get, int, int_at, props4, u32_at, Props};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::io::{Read, Write};

pub const KIND: &str = "Forgive Me Father save";
const HEAD: usize = 48;
const TAG: [u8; 16] = [0xC1, 0x83, 0x2A, 0x9E, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0];
const CHUNK: usize = 0x2_0000;
const LIST: usize = 52;
const MOST_POINTS: i64 = 99;

const AMMO: [(&str, &str); 6] = [
    ("Ammo_1_Lite", tx("Light ammo")),
    ("Ammo_2_Heavy", tx("Heavy ammo")),
    ("Ammo_3_Shotgun", tx("Shotgun shells")),
    ("Ammo_4_Rockets", tx("Rockets")),
    ("Ammo_5_Plasma", tx("Plasma")),
    ("Ammo_6_Harpoons", tx("Harpoons")),
];

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let (packed, size) = (u32_at(d, 16)?, u32_at(d, 24)?);
    if !d.starts_with(&TAG) || packed.checked_add(HEAD) != Some(d.len()) || size > CHUNK || u32_at(d, 32) != Some(packed) || u32_at(d, 40) != Some(size) {
        return None;
    }
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(&d[HEAD..]).take(size as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == size).then_some(out)
}

fn pack(file: &[u8], inner: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(file[..HEAD].to_vec(), flate2::Compression::default());
    let _ = z.write_all(inner);
    let mut out = z.finish().unwrap_or_default();
    let packed = (out.len() - HEAD) as u64;
    for (at, n) in [(16, packed), (24, inner.len() as u64), (32, packed), (40, inner.len() as u64)] {
        out[at..at + 8].copy_from_slice(&n.to_le_bytes());
    }
    out
}

fn player(d: &[u8]) -> Option<Props> {
    let (list, end) = props4(d, LIST)?;
    let size = u32_at(d, LIST - 4)?;
    (end + 4 == LIST + size && get(&list, "Selected_Character").is_some() && get(&list, "Ammo_1_Lite_Max").is_some()).then_some(list)
}

pub fn looks(d: &[u8]) -> bool {
    unpack(d).is_some_and(|inner| player(&inner).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = unpack(d).ok_or("This is not a Forgive Me Father save.")?;
    let list = player(&inner).ok_or("This Forgive Me Father file does not hold the player. Open the one that ends in _Player.sav.")?;
    let mut b = Builder::new(&inner);
    b.inside(d, pack);
    if let Some(level) = int(&inner, &list, "EXP_Current_Level") {
        b.info(&["Player", "Level"], level);
    }
    for (label, name) in [("Skill points", "EXP_Upgrade_Points"), ("Skill resets", "SkillRestartPoints")] {
        if let Some(at) = int_at(&list, name) {
            b.ranged(&["Player", label], at, Kind::I32, 0, MOST_POINTS);
        }
    }
    // The names of the armor end in a space.
    for (label, now, most, least) in [("Health", "PlayerHealth", "PlayerMaxHealth", 1), ("Armor", "ArmorAmount ", "MaxArmorAmount ", 0)] {
        let float = |name: &str| get(&list, name).filter(|p| p.ty == "FloatProperty" && p.end - p.at == 4).map(|p| p.at);
        if let (Some(at), Some(most)) = (float(now), float(most).and_then(|at| read(&inner, at, Kind::F32, false)).and_then(|v| v.as_f64())) {
            if (1.0..10_000.0).contains(&most) {
                b.ranged(&["Player", label], at, Kind::F32, least, most as i64);
            }
        }
    }
    for (name, label) in AMMO {
        if let (Some(at), Some(most)) = (int_at(&list, &format!("{name}_Current")), int(&inner, &list, &format!("{name}_Max"))) {
            b.ranged(&["Ammunition", label], at, Kind::I32, 0, most.into());
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, ty: &str, value: &[u8]) -> Vec<u8> {
        [words(name), words(ty), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 5], value.to_vec()].concat()
    }

    fn save() -> Vec<u8> {
        let number = |name: &str, n: i32| prop(name, "IntProperty", &n.to_le_bytes());
        let float = |name: &str, n: f32| prop(name, "FloatProperty", &n.to_le_bytes());
        let list = [
            number("Selected_Character", 1),
            number("Ammo_1_Lite_Current", 12),
            number("Ammo_1_Lite_Max", 200),
            float("PlayerHealth", 80.5),
            float("PlayerMaxHealth", 200.0),
            number("EXP_Upgrade_Points", 0),
            words("None"),
        ]
        .concat();
        let inner = [vec![7; LIST - 4], (list.len() as u32 + 4).to_le_bytes().to_vec(), list, vec![0; 20]].concat();
        let head = [&TAG[..], &[0; 32]].concat();
        pack(&head, &inner)
    }

    #[test]
    fn ammo_stops_at_what_the_save_allows() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Ammunition/Light ammo", 200.into()).unwrap();
        assert!(t.set("/Ammunition/Light ammo", 201.into()).is_err());
        t.set("/Player/Health", 200.into()).unwrap();
        t.set("/Player/Skill points", 10.into()).unwrap();
        let view = parse(&t.to_bytes().unwrap()).unwrap().view;
        assert_eq!((&view["Ammunition"]["Light ammo"], &view["Player"]["Skill points"]), (&200.into(), &10.into()));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
