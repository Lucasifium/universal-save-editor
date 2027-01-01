//! Gran Turismo (PlayStation 1, the 1997 game) saves: five 8 KiB blocks. Offsets and names
//! follow the MIT-licensed save editor in RyudoSynbios/game-tools-collection (see
//! THIRD_PARTY_NOTICES.md). A 32-bit checksum sits at 0x6da4 and covers 0x200..0x6da4.
//! The licence medals are 24 bytes in a row from 0x2d54, eight for each class. Japanese saves
//! keep the credits in hundreds of yen.

use super::fields::{Builder, Checksum, Kind};
use super::ps1::{is_save, title};
use crate::fmt::ps1::opts;
use crate::tree::TreeDoc;

pub const KIND: &str = "Gran Turismo save";

fn sum(d: &[u8]) -> u32 {
    let (mut c1, mut c2) = (0xaaaau32, 0x3770u32);
    for &b in &d[0x200..0x6da4] {
        let mut x = b as u32;
        c1 = c1.wrapping_add(x) ^ (x << 8);
        for _ in 0..8 {
            c2 <<= 1;
            if c2 & 0x10000 != 0 {
                c2 ^= 0x11021;
            }
            c2 |= (x >> 7) & 1;
            x <<= 1;
        }
    }
    (c1 << 16) | (c2 & 0xffff)
}

pub fn looks(d: &[u8]) -> bool {
    is_save(d, 5) && title(d).len() > 0 && u32::from_le_bytes(d[0x6da4..0x6da8].try_into().unwrap()) == sum(d)
}

const LICENSES: [(&str, [&str; 8]); 3] = [
    ("B", ["Starting and stopping 1", "Starting and stopping 2", "Basics of cornering 1", "Basics of cornering 2", "Basics of cornering 3", "Basics of multiple cornering 1", "Basics of multiple cornering 2", "B-Class License final test"]),
    ("A", ["Practical Cornering 1", "Practical Cornering 2", "Practical Cornering 3", "Handling Multiple Corners 1", "Handling Multiple Corners 2", "Handling Multiple Corners 3", "Advanced Techniques", "A-Class License final test"]),
    ("IA", ["High Speed Ring time trial", "SS Route 5 time trial", "Grand Valley time trial", "Deep Forest time trial", "Autumn Ring time trial", "Trial Mountain time trial", "SS Route 11 time trial", "IA-Class License final test"]),
];

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Gran Turismo save").into());
    }
    let mut b = Builder::new(d);
    b.info(&["Info", "Save title"], title(d));
    b.ranged(&["General", "Credits"], 0x204, Kind::U32, 0, 2_000_000_000);
    b.ranged(&["General", "Days"], 0x208, Kind::U32, 0, 99_999);
    let lic = opts(&[("-", 0), ("Bronze", 1), ("Silver", 2), ("Gold", 3)]);
    for (i, (class, tests)) in LICENSES.iter().enumerate() {
        for (j, t) in tests.iter().enumerate() {
            b.pick(&["Licenses", &format!("{class}-Class License"), t], 0x2d54 + 8 * i + j, Kind::U8, &lic);
        }
    }
    let place = opts(&[("-", 0), ("Gold", 1), ("Silver", 2), ("Bronze", 3), ("4th Place", 4), ("5th Place", 5), ("6th Place", 6)]);
    for (sec, list) in [
        ("GT League", &[("Sunday Cup", 0x426c), ("Clubman Cup", 0x426d), ("GT Cup", 0x426e), ("GT World Cup", 0x426f)][..]),
        (
            "Special Event",
            &[("Normal Cars", 0x4270), ("Tuned Cars", 0x4271), ("Lightweight Cars", 0x4272), ("FF Cars", 0x4273), ("FR Cars", 0x4274), ("4WD Cars", 0x4275), ("Megaspeed", 0x427b), ("US v Japan", 0x427c), ("UK v Japan", 0x427d), ("UK v US", 0x427e), ("Grand Valley", 0x427f), ("All-night I", 0x4280), ("All-night II", 0x4281)],
        ),
        ("Spot Race", &[("High Speed Ring", 0x4276), ("Grand Valley East", 0x4277), ("Autumn Ring-Mini", 0x4278), ("Trial Mountain", 0x4279), ("Deep Forest", 0x427a)]),
    ] {
        for (n, at) in list {
            b.pick(&["Races", sec, n], *at, Kind::U8, &place);
        }
    }
    garage(&mut b, d);
    Ok(b.finish(KIND, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first. The licence tests and race results show the medal or place you got. The garage lists your cars; their colour and dirtiness can be changed. Tuning parts are not edited yet.")))
}

static CARS: std::sync::LazyLock<&str> = std::sync::LazyLock::new(|| crate::packed_text!("fmt/data/gt1_cars.tsv"));

/// (name, colour names) of the car with this id in the game's own list.
fn car(id: u8) -> Option<(&'static str, Vec<&'static str>)> {
    CARS.lines().find_map(|l| {
        let mut f = l.split('\t');
        (f.next()?.parse::<u8>().ok()? == id).then(|| (f.next().unwrap_or(""), f.next().unwrap_or("").split('|').collect()))
    })
}

/// The garage: slot count at 0x21a, then 0x60 bytes per car (id, colour, dirtiness: 0 clean to 4096 filthy).
fn garage(b: &mut Builder, d: &[u8]) {
    let n = d.get(0x21a..0x21c).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]) as usize);
    if n == 0 || n > 100 || d.len() < 0x406 + 0x60 * (n - 1) + 2 {
        return;
    }
    for i in 0..n {
        let Some((name, colours)) = car(d[0x3ac + 0x60 * i]) else { continue };
        let slot = format!("{:02} {name}", i + 1);
        // value 0 is "-" unless the car's first colour has a name; the others are index << 4
        let mut o = vec![(colours.first().filter(|c| !c.is_empty()).unwrap_or(&"-").to_string(), 0u64)];
        o.extend(colours.iter().enumerate().skip(1).filter(|(_, c)| !c.is_empty()).map(|(k, c)| (c.to_string(), (k as u64) << 4)));
        // an unknown colour byte stays as it is (shown by the picker as a raw value)
        b.pick(&["Garage", &slot, "Colour"], 0x3ad + 0x60 * i, Kind::U8, &o);
        b.ranged(&["Garage", &slot, "Dirtiness (0 clean, 4096 filthy)"], 0x406 + 0x60 * i, Kind::U16, 0, 4096);
    }
}

fn fix(d: &mut Vec<u8>) {
    if d.len() >= 0x6da8 {
        let c = sum(d);
        d[0x6da4..0x6da8].copy_from_slice(&c.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 5-block save with a one-car garage (car 109, colour index 4).
    fn save() -> Vec<u8> {
        let mut d = vec![0u8; 5 * 0x2000];
        d[..2].copy_from_slice(b"SC");
        d[4..6].copy_from_slice(b"GT");
        d[0x21a] = 1;
        d[0x3ac] = 109;
        d[0x3ad] = 0x40;
        fix(&mut d);
        d
    }

    #[test]
    fn garage_colour_and_dirtiness_edit_and_the_checksum_follows() {
        let d = save();
        let mut doc = parse(&d).unwrap();
        let slot = "/Garage/01 EG Civic '93 Si-R II";
        assert_eq!(doc.view.pointer(&format!("{slot}/Colour")).cloned(), Some("Captiva Blue Pearl".into()));
        doc.set(&format!("{slot}/Colour"), "Milano Red".into()).unwrap();
        doc.set(&format!("{slot}/Dirtiness (0 clean, 4096 filthy)"), 2048.into()).unwrap();
        assert!(doc.set(&format!("{slot}/Dirtiness (0 clean, 4096 filthy)"), 4097.into()).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out[0x3ad], 0x20);
        assert_eq!(u16::from_le_bytes([out[0x406], out[0x407]]), 2048);
        assert!(looks(&out));
    }

    #[test]
    fn a_car_id_the_list_does_not_know_is_left_out() {
        let mut d = save();
        d[0x3ac] = 250;
        fix(&mut d);
        let doc = parse(&d).unwrap();
        assert!(doc.view.pointer("/Garage").is_none());
    }

    #[test]
    fn the_licence_medals_lie_side_by_side() {
        let mut d = save();
        d[0x2d55] = 2;
        d[0x2d5c] = 1;
        d[0x2d6b] = 3;
        fix(&mut d);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view.pointer("/Licenses/B-Class License/Starting and stopping 2").unwrap(), "Silver");
        assert_eq!(doc.view.pointer("/Licenses/A-Class License/Practical Cornering 1").unwrap(), "Bronze");
        assert_eq!(doc.view.pointer("/Licenses/IA-Class License/IA-Class License final test").unwrap(), "Gold");
        doc.set("/Licenses/A-Class License/Practical Cornering 2", "Gold".into()).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[0x2d5d], 3);
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(), 30);
    }
}
