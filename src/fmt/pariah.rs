//! Pariah's two saves, both Unreal packages: `SP_GAME_PROFILE` keeps the progress and what the
//! player carries at the start of each chapter and at the last checkpoint, and `SP_LEVEL` is the
//! running level. A value at the game's default is not in `SP_LEVEL`, so it isn't shown either.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::unreal_package::{cidx, get, int, Pkg, Prop, MAGIC};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Pariah save";
const MOST_HEALTH: i64 = 150;
const MOST_CORES: i64 = OPEN;
const MOST_UPGRADE: i64 = 3;
/// The weapon's class, its name and the most rounds it takes when upgraded.
const WEAPONS: [(&str, &str, i64); 7] = [
    ("HealingTool", tx("Healing tool"), 4),
    ("VGAssaultRifle", "Bulldog", 160),
    ("FragRifle", tx("Frag rifle"), 24),
    ("PlayerPlasmaGun", tx("Plasma gun"), 150),
    ("GrenadeLauncher", "Grenade launcher", 12),
    ("SniperRifle", "Sniper rifle", 18),
    ("VGRocketLauncher", "Rocket launcher", 4),
];
const CORES: [&str; 2] = ["Player", tx("Weapon energy cores")];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(&MAGIC.to_le_bytes()) && d.get(4..8) == Some(&[0x77, 0, 0x27, 0x91])
}

fn show(b: &mut Builder, path: &[&str], p: Option<&Prop>, low: i64, most: i64) {
    if let Some(p) = int(p) {
        b.ranged(path, p.at, Kind::I32, low, most);
    }
}

fn weapon(class: &str) -> Option<(&'static str, i64)> {
    WEAPONS.iter().find(|w| w.0 == class).map(|w| (w.1, w.2))
}

/// The progress, and what the player carries on with.
fn profile(b: &mut Builder, pkg: &Pkg, at: usize) -> Option<()> {
    let own = pkg.props(at)?;
    let chapters = own.iter().filter(|p| p.name == "mLevelStartPlayerData").count();
    show(b, &["Progress", tx("Last unlocked chapter")], get(&own, "mUnlockedChapter"), 0, chapters as i64);
    let player = pkg.props(pkg.target(get(&own, "mResumePlayerData")?)?)?;
    show(b, &["Player", "Health"], get(&player, "Health"), 1, MOST_HEALTH);
    show(b, &CORES, get(&player, "WECCount"), 0, MOST_CORES);
    // The weapons are an array of structures, each a list of properties.
    let Some(array) = get(&player, "WeaponsP1").filter(|p| p.ty == 9) else { return Some(()) };
    let end = array.at + array.size;
    let (count, mut at) = cidx(pkg.d, array.at)?;
    for _ in 0..count {
        let (own, next) = pkg.list(at, end)?;
        at = next;
        let class = get(&own, "WeaponClassName").and_then(|p| pkg.string(p));
        if let Some((label, most)) = class.as_deref().and_then(|c| weapon(c.rsplit('.').next()?)) {
            show(b, &["Ammo", label], get(&own, "AmmoAmount"), 0, most);
            show(b, &["Upgrades", label], get(&own, "WecLevel"), 0, MOST_UPGRADE);
        }
    }
    Some(())
}

/// The player, its controller and its weapons in the running level.
fn level(b: &mut Builder, pkg: &Pkg, player: usize) -> Option<()> {
    show(b, &["Player", "Health"], get(&pkg.props(player)?, "Health"), 1, MOST_HEALTH);
    for (i, e) in pkg.exports.iter().enumerate() {
        let class = pkg.class(e);
        let mine = |own: &[Prop]| get(own, "Owner").and_then(|p| pkg.target(p)) == Some(player);
        if class == "SinglePlayerController" {
            show(b, &CORES, get(&pkg.props(i)?, "WECCount"), 0, MOST_CORES);
        } else if let Some((label, most)) = class.strip_suffix("Ammo").and_then(weapon) {
            if let Some(own) = pkg.props(i).filter(|own| mine(own)) {
                show(b, &["Ammo", label], get(&own, "AmmoAmount"), 0, most);
            }
        } else if let Some((label, _)) = weapon(class) {
            if let Some(own) = pkg.props(i).filter(|own| mine(own)) {
                show(b, &["Upgrades", label], get(&own, "WecLevel"), 0, MOST_UPGRADE);
            }
        }
    }
    Some(())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let refused = "not a Pariah save";
    if !looks(d) {
        return Err(refused.into());
    }
    let pkg = Pkg::open(d).ok_or(refused)?;
    let find = |class: &str| pkg.exports.iter().position(|e| e.size > 0 && pkg.class(e) == class);
    let mut b = Builder::new(d);
    match (find("GameProfile"), find("SPPlayerPawn")) {
        (Some(at), _) => profile(&mut b, &pkg, at),
        (_, Some(at)) => level(&mut b, &pkg, at),
        _ => None,
    }
    .filter(|()| !b.is_empty())
    .ok_or(problem!(NoPlayer, "the player is missing from this save"))?;
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const NAMES: [&str; 15] = [
        "None", "GameProfile", "PariahSavedPlayerData", "mUnlockedChapter", "mResumePlayerData", "mLevelStartPlayerData", "Health", "WECCount",
        "WeaponsP1", "WeaponClassName", "AmmoAmount", "WecLevel", "SPPlayerPawn", "FragRifleAmmo", "Owner",
    ];

    /// A package with a class and data for each object.
    fn package(objects: &[(u8, Vec<u8>)]) -> Vec<u8> {
        let mut d = [&MAGIC.to_le_bytes()[..], &[0x77, 0, 0x27, 0x91], &[0; 56]].concat();
        for n in NAMES {
            d.extend((n.len() as u16).to_le_bytes());
            d.extend(n.bytes().chain([0; 5]));
        }
        let imports = d.len();
        for (class, _) in objects {
            d.extend([0, 0, 0, 0, *class, 0, 0]);
        }
        let mut spots = vec![];
        for (_, data) in objects {
            spots.push((d.len(), data.len()));
            d.extend(data);
        }
        let exports = d.len();
        for (i, ((class, _), (at, size))) in objects.iter().zip(spots).enumerate() {
            d.extend([*class, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x81 + i as u8]);
            for n in [size, at] {
                d.extend([0x40 | (n & 0x3f) as u8, 0x80 | (n >> 6 & 0x7f) as u8, (n >> 13) as u8]);
            }
        }
        for (i, v) in [NAMES.len(), 64, objects.len(), exports, objects.len(), imports].into_iter().enumerate() {
            d[12 + 4 * i..16 + 4 * i].copy_from_slice(&(v as u32).to_le_bytes());
        }
        d
    }

    fn int(name: u8, v: u8) -> Vec<u8> {
        vec![name, 0x22, v, 0, 0, 0]
    }

    pub fn sample() -> Vec<u8> {
        let name = b"VehicleWeapons.FragRifle\0";
        let mut weapon = [&[9, 0x5d, 26, 25][..], name].concat();
        weapon.extend([int(10, 12), int(11, 1), vec![0]].concat());
        let player = [int(6, 75), int(7, 3), vec![8, 0x59, weapon.len() as u8 + 1, 1], weapon, vec![0]].concat();
        let profile = [int(3, 2), vec![4, 5, 2], vec![5, 5, 2], vec![5, 0x85, 1, 2], vec![0]].concat();
        package(&[(1, profile), (2, player)])
    }

    #[test]
    fn the_profile_changes() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Upgrades/Frag rifle"), Some(&1.into()));
        assert!(doc.set("/Progress/Last unlocked chapter", 3.into()).is_err());
        doc.set("/Player/Health", 150.into()).unwrap();
        doc.set("/Player/Weapon energy cores", 9.into()).unwrap();
        doc.set("/Ammo/Frag rifle", 24.into()).unwrap();
        let new = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(new.view, doc.view);
    }

    #[test]
    fn the_running_level_changes() {
        let frame = vec![0; 14];
        let mut d = package(&[(12, [frame.clone(), int(6, 90), vec![0]].concat()), (13, [frame, int(10, 7), vec![14, 5, 1, 0]].concat())]);
        // Objects of a level start with a state frame.
        let exports = crate::fmt::bytes::le32(&d, 24) as usize;
        for i in 0..2 {
            d[exports + 17 * i + 2] = 1;
        }
        let mut doc = parse(&d).unwrap();
        doc.set("/Ammo/Frag rifle", 24.into()).unwrap();
        doc.set("/Player/Health", 100.into()).unwrap();
        assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
