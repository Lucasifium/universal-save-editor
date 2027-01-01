//! Wolfenstein: The New Order and The Old Blood (`checkpointN.dat`, `mapstartN.dat`): what B.J.
//! carried when the level started and, after it in a checkpoint, what he carries now. Each thing
//! is its name (the length lowest byte first, the rest highest byte first), how many there are,
//! minus one and zero. The first four bytes are the MD5 of the rest, its four words XORed.

use super::bytes::{be32_or_0, le32_or_0, size_at};
use super::fields::{Builder, Checksum, Kind, unique, OPEN};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use md5::{Digest, Md5};

pub const NEW_ORDER: &str = "Wolfenstein: The New Order save";
pub const OLD_BLOOD: &str = "Wolfenstein: The Old Blood save";

/// The label of each kind of ammunition, by its name in the save.
const AMMO: [(&str, &str); 21] = [
    ("handgun", "Pistol rounds"),
    ("submachinegun", "SMG rounds"),
    ("assaultrifle1960", tx("Assault rifle 1960 rounds")),
    ("assaultrifle1946", tx("Assault rifle 1946 rounds")),
    ("shells", "Shotgun shells"),
    ("shotgun46", tx("Shotgun 46 shells")),
    ("shotgunshort", tx("Sawn-off shotgun shells")),
    ("shrapnel", tx("Shrapnel shells")),
    ("rocketlauncher", "Rockets"),
    ("ar60marksman", tx("Marksman rifle rounds")),
    ("ar60marksman/batteryshooting", tx("Marksman rifle charge")),
    ("boltactionrifle", tx("Bolt-action rifle rounds")),
    ("kampfpistol", tx("Kampfpistole grenades")),
    ("handgrenade", "Grenades"),
    ("handgrenadeemp", tx("EMP grenades")),
    ("knife", "Throwing knives"),
    ("knife_throw", "Throwing knives"),
    ("fullpipe", tx("Pipes")),
    ("light", tx("Light ammo")),
    ("heavy", tx("Heavy ammo")),
    ("mg46", tx("MG 46 rounds")),
];
const MOST: i64 = OPEN;
/// Things farther apart than this belong to another list.
const APART: usize = 0x400;

fn sum(d: &[u8]) -> [u8; 4] {
    let md5 = Md5::digest(&d[4..]);
    std::array::from_fn(|i| md5.iter().skip(3 - i).step_by(4).fold(0, |x, b| x ^ b))
}

pub fn looks(d: &[u8]) -> bool {
    kind(d).is_some() && d[..4] == sum(d)
}

/// The name of the level is near the start.
fn kind(d: &[u8]) -> Option<&'static str> {
    let head = d.get(8..0x60)?;
    let has = |name: &[u8]| memchr::memmem::find(head, name).is_some();
    if has(b"game/wolf/") {
        Some(NEW_ORDER)
    } else if has(b"game/dlc1/") {
        Some(OLD_BLOOD)
    } else {
        None
    }
}

/// Everything in a list: where it starts, its name and where the count is.
fn things(d: &[u8]) -> Vec<(usize, &str, usize)> {
    let mut found: Vec<_> = [&b"weapon/"[..], b"weaponupgrades/", b"ammo/", b"inventory/"]
        .into_iter()
        .flat_map(|start| memchr::memmem::find_iter(d, start).collect::<Vec<_>>())
        .filter_map(|name| {
            let at = name.checked_sub(4)?;
            let end = name.checked_add(size_at(d, at).filter(|n| *n <= 80)?)?;
            let name = std::str::from_utf8(d.get(name..end)?).ok()?;
            let listed = be32_or_0(d, end) <= 0x7FFF_FFFF && be32_or_0(d, end + 4) == u32::MAX && end + 12 <= d.len();
            listed.then_some((at, name, end))
        })
        .collect();
    found.sort_unstable();
    found
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let kind = kind(d).filter(|_| looks(d)).ok_or(problem!(OtherFile, "not a Wolfenstein save"))?;
    let things = things(d);
    let mut lists: Vec<&[(usize, &str, usize)]> = things.chunk_by(|a, b| b.0 - a.0 < APART).collect();
    lists.retain(|l| l.iter().any(|t| t.1.starts_with("weapon/")));
    // The last list is what he carries at this checkpoint.
    let now = lists.last().ok_or("B.J. carries nothing in this save.")?;
    let mut b = Builder::new(d);
    b.big_endian = true;
    let mut seen = Vec::new();
    for (_, name, at) in now.iter() {
        let Some(name) = name.strip_prefix("ammo/") else { continue };
        let Some((_, label)) = AMMO.iter().find(|a| a.0 == name) else { continue };
        b.ranged(&["Ammunition", &unique(&mut seen, label)], *at, Kind::U32, 0, MOST);
    }
    if let Some(at) = armor(d, now[0].0) {
        b.ranged(&["Player", "Armor"], at, Kind::F32, 0, 100);
    }
    if b.is_empty() {
        return Err("B.J. carries no ammunition in this save.".into());
    }
    Ok(b.finish(kind, Checksum::Custom(|d| {
        let sum = sum(d);
        d[..4].copy_from_slice(&sum);
    })))
}

/// After the things he carries: the health twice, the most armor, the armor and one, then the
/// name of the weapon in his hands.
fn armor(d: &[u8], from: usize) -> Option<usize> {
    let float = |at| f32::from_bits(be32_or_0(d, at));
    let mut found = memchr::memmem::find_iter(d.get(from..(from + 0x1000).min(d.len()))?, b"weapon/").filter_map(|at| {
        let at = (from + at).checked_sub(24)?;
        let fits = (1.0..=200.0).contains(&float(at)) && (100.0..=200.0).contains(&float(at + 4)) && float(at + 8) == 100.0;
        (fits && (0.0..=100.0).contains(&float(at + 12)) && be32_or_0(d, at + 16) == 1 && le32_or_0(d, at + 20) <= 80).then_some(at + 12)
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn thing(name: &str, count: u32) -> Vec<u8> {
        [&(name.len() as u32).to_le_bytes()[..], name.as_bytes(), &count.to_be_bytes(), &[0xFF; 4], &[0; 4]].concat()
    }

    pub fn sample(level: &str) -> Vec<u8> {
        let mut d = [&[0; 28][..], &[19, 0, 0, 0], level.as_bytes(), &[0; 60]].concat();
        d.extend([thing("weapon/knife", 1), thing("ammo/shotgun", 0), vec![0; 0x500]].concat());
        d.extend([thing("weapon/knife", 1), thing("ammo/shells", 40), thing("ammo/shotgun", 2), thing("ammo/rocketlauncher", 6)].concat());
        [170.0f32, 100.0, 100.0, 25.0].iter().for_each(|v| d.extend(v.to_be_bytes()));
        d.extend([0, 0, 0, 1, 12, 0, 0, 0]);
        d.extend(b"weapon/knife");
        let sum = sum(&d);
        d[..4].copy_from_slice(&sum);
        d
    }

    #[test]
    fn ammunition_and_armor_round_trip() {
        let d = sample("game/wolf/c16/c16p2");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, NEW_ORDER);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Ammunition"]["Rockets"], 6);
        doc.set("/Ammunition/Rockets", 20.into()).unwrap();
        doc.set("/Player/Armor", 100.0.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(parse(&out).unwrap().view, doc.view);
        assert_eq!(parse(&sample("game/dlc1/dlc1_c08")).unwrap().kind_name, OLD_BLOOD);
        assert!(!looks(&d[1..]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("checkpoint0.dat", &sample("game/wolf/c16/c16p2"), 30);
    }
}
