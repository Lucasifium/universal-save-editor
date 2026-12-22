//! Space Siege saves (`.ss1save`, `.ss1asave`, `.ss1arsave`): a tank archive whose `hero.ss1save`
//! lists what Seth carries as names with a count behind each.

use super::fields::{Builder, Checksum, Kind};
use super::tank::Tank;
use super::uprops::u32_at;
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Space Siege save";
const MAGIC: &[u8; 8] = b"SSg1Tank";
const HERO: &str = "hero.ss1save";

/// What the game calls each supply, and the most of it in a public save.
const SUPPLIES: [(&str, &str, i64); 11] = [
    ("parts", tx("Upgrade parts"), 99_999),
    ("health_pack", tx("Health packs"), 4),
    ("eng_grenade_physical", tx("Grenades"), 51),
    ("eng_grenade_plasma", tx("Plasma grenades"), 21),
    ("eng_mine_fire", tx("Fire mines"), 35),
    ("eng_mine_gravity_well", tx("Gravity mines"), 20),
    ("eng_stun_gadget", tx("Stun gadgets"), 31),
    ("robotics_drone_kamikazee", tx("Kamikaze drones"), 25),
    ("robotics_drone_melee", tx("Melee drones"), 25),
    ("robotics_drone_ranged", tx("Ranged drones"), 25),
    ("robotics_sentry_physical", tx("Sentries"), 25),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(MAGIC)
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    Tank::new(outer, MAGIC).and_then(|t| t.with(&[(HERO, inner.to_vec())])).unwrap_or_default()
}

/// The counted names that start at `at`, each with the place of its number.
fn list(d: &[u8], at: usize) -> Option<Vec<(&str, usize)>> {
    let count = u32_at(d, at).filter(|n| (2..=40).contains(n))?;
    let mut at = at + 4;
    let mut out = vec![];
    for _ in 0..count {
        let len = u32_at(d, at).filter(|n| (1..=40).contains(n))?;
        let name = d.get(at + 4..at + 4 + len)?;
        name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_').then_some(())?;
        at += 4 + len;
        u32_at(d, at)?;
        out.push((std::str::from_utf8(name).ok()?, at));
        at += 4;
    }
    Some(out)
}

fn supplies(d: &[u8]) -> Option<Vec<(&str, usize)>> {
    // The list is sorted by name, so it starts within its own length before the parts.
    let parts = memchr::memmem::find_iter(d, b"\x05\0\0\0parts");
    parts.flat_map(|p| p.saturating_sub(40 * 48)..p).filter_map(|at| list(d, at)).find(|l| ["parts", "health_pack"].iter().all(|n| l.iter().any(|x| x.0 == *n)))
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let hero = Tank::new(d, MAGIC).and_then(|t| t.get(HERO)).filter(|h| h.len() < 1 << 20).ok_or("This Space Siege save can't be unpacked.")?;
    let found = supplies(&hero).ok_or("The supplies in this Space Siege save can't be read.")?;
    let mut b = Builder::new(&hero);
    b.inside(d, pack);
    for (name, label, most) in SUPPLIES {
        if let Some(&(_, at)) = found.iter().find(|x| x.0 == name) {
            b.ranged(&["Supplies", label], at, Kind::U32, 0, most);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hero() -> Vec<u8> {
        let mut d = vec![0; 30];
        d.extend(3u32.to_le_bytes());
        for (name, n) in [("eng_mine_fire", 7u32), ("health_pack", 2), ("parts", 1234)] {
            d.extend((name.len() as u32).to_le_bytes());
            d.extend(name.bytes());
            d.extend(n.to_le_bytes());
        }
        d.extend([0; 30]);
        d
    }

    #[test]
    fn the_supplies_are_found_by_name() {
        let d = hero();
        let found = supplies(&d).unwrap();
        assert_eq!(found.iter().map(|&(n, at)| (n, u32_at(&d, at).unwrap())).collect::<Vec<_>>(), [("eng_mine_fire", 7), ("health_pack", 2), ("parts", 1234)]);
        assert!(supplies(&d[..60]).is_none());
        assert!(supplies(&[0; 200]).is_none());
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(b"DSigTank"));
        assert!(parse(b"SSg1Tank").is_err());
    }
}
