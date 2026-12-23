//! Deadpool profiles (`<name>.profile` in SaveData): two packings with LZO1X, one inside the other,
//! each behind a SHA-1 of what it holds, and in the inner one the numbered settings of an Unreal
//! Engine 3 profile. One setting is the points to spend, another lists everything bought by name.

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use sha1::{Digest, Sha1};
use std::ops::Range;
use std::sync::Arc;

const KIND: &str = "Deadpool save";
const SUM: usize = 20;
/// The outer packing has both sizes behind the sum, the inner one only the size it unpacks to.
const OUTER: usize = SUM + 8;
const INNER: usize = SUM + 4;
const MOST: usize = 1 << 20;
const POINTS: u32 = 69;
const BOUGHT: u32 = 68;

/// A weapon, what buying it is called, and its upgrades: the column, the name without the step,
/// and the last step there is.
type Weapon = (&'static str, Option<&'static str>, &'static [(&'static str, &'static str, i64)]);

const DAMAGE: &str = "Damage";
const GAIN: &str = tx("DP gain");
const COMBO: &str = tx("Combo");
const EFFECT: &str = "Effect";
const RATE: &str = "Rate of fire";
const CLIP: &str = tx("Magazine size");
const CHARGE: &str = tx("Charge speed");

const WEAPONS: [Weapon; 7] = [
    (tx("Katanas"), None, &[(DAMAGE, "WuKatanasDamageIncrease", 2), (GAIN, "WuKatanasDpGainIncrease", 3), (COMBO, "WuKatanasComboIncrease", 2), (EFFECT, "WuKatanasEffectIncrease", 3)]),
    (tx("Sai"), Some("WeaponDpSai"), &[(DAMAGE, "WuSaiDamageIncrease", 2), (GAIN, "WuSaiDpGainIncrease", 1), (COMBO, "WuSaiComboIncrease", 2), (EFFECT, "WuSaiEffectIncrease", 5)]),
    (tx("Sledgehammers"), Some("WeaponDpSledgeHammer"), &[(DAMAGE, "WuHammerDamageIncrease", 5), (GAIN, "WuHammerDpGainIncrease", 2), (COMBO, "WuHammerComboIncrease", 2), (EFFECT, "WuHammerEffectIncrease", 1)]),
    ("Pistols", None, &[(DAMAGE, "WuPistolDamageIncrease", 2), (GAIN, "WuPistolDPGainIncrease", 1), (COMBO, "WuPistolComboIncrease", 1), (RATE, "WuPistolRateOfFireIncrease", 2), (CLIP, "WuPistolMaxClipSizeIncreased", 4)]),
    ("Shotguns", Some("WeaponDpShotgun"), &[(DAMAGE, "WuShotgunDamageIncrease", 4), (GAIN, "WuShotgunDPGainIncrease", 2), (COMBO, "WuShotgunComboIncrease", 1), (RATE, "WuShotgunRateOfFireIncrease", 2), (CLIP, "WuShotgunClipIncrease", 2)]),
    (
        "Submachine guns",
        Some("WeaponDpSubmachineGun"),
        &[(DAMAGE, "WuSubmachineGunDamageIncrease", 2), (GAIN, "WuSubmachineGunDPGainIncrease", 1), (COMBO, "WuSubmachineGunComboIncrease", 1), (RATE, "WuSubmachineGunRateOfFireIncrease", 3), (CLIP, "WuSubmachineGunClipIncrease", 4)],
    ),
    (
        tx("Pulse rifles"),
        Some("WeaponDpPulseRifle"),
        &[(DAMAGE, "WuPulseRifleDamageIncrease", 2), (GAIN, "WuPulseRifleDPGainIncrease", 2), (COMBO, "WuPulseRifleComboIncrease", 1), (CLIP, "WuPulseRifleMaxClipSizeIncreased", 2), (CHARGE, "WuPulseRifleChargeTimeDecrease", 2)],
    ),
];

const GADGETS: [(&str, &str); 4] = [("Flashbangs", "WeaponDpFlashBang"), ("Frag grenades", "WeaponDpFragGrenades"), (tx("Bear traps"), "WeaponDpBearTrap"), (tx("Land mines"), "WeaponDpMine")];

const ABILITIES: [(&str, &str); 20] = [
    (tx("More health"), "DpIncreaseHealth"),
    (tx("More ammo"), "DpIncreaseMaxAmmo"),
    (tx("Carry more items"), "DpIncreaseMaxHeldItems"),
    (tx("Evade several times"), "DpUnlockMultiEvade"),
    (tx("Combos restore health"), "DpUnlockHealingInCombos"),
    (tx("Health restored more often"), "DpIncreaseFrequencyOfPulse"),
    (tx("More health restored"), "DpIncreasePulsedHealthAmount"),
    (tx("Critical hits in combos"), "DpUnlockCriticalHitInCombos"),
    (tx("Critical hits more often"), "DpIncreaseFrequencyOfCriticalHits"),
    (tx("Stronger critical hits"), "DpIncreaseDamageOfCriticalHits"),
    (tx("Momentum from combos"), "DpUnlockMomentumInCombos"),
    (tx("Momentum bonus more often"), "DpIncreaseFrequencyOfMomentumBonus"),
    (tx("Bigger momentum bonus"), "DpIncreaseMomentumBonus"),
    (tx("Momentum lasts longer"), "DpDecreaseMomentumDrainSpeed"),
    (tx("Momentum when knocked out of a combo"), "DpGainMomentumWhenKnockedOutOfCombo"),
    (tx("Less damage when knocked out of a combo"), "DpAbsorbDamageWhenStruckOutOfCombo"),
    (tx("Hit back when knocked out of a combo"), "DpReturnDamageWhenStruckOutOfCombo"),
    (tx("Invincible during momentum attacks"), "DpUnlockHoldMomentumMoveInvincibility"),
    (tx("Stronger momentum attacks by button mashing"), "DpUnlockMashMomentumMoveDamageBoost"),
    (tx("Momentum back from ranged momentum attacks"), "DpUnlockRangedMomentumMoveMomentumRefill"),
];

const SPECIAL: [(&str, &str); 2] = [(tx("Flaming pistol shots"), "WuPistolFlamingShots"), (tx("Charged pulse rifle shots"), "WuPulseRifleChargeActivate")];

fn little(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

fn big(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn unpack(d: &[u8], size: usize) -> Option<Vec<u8>> {
    super::lzo1x::decompress(d, size).filter(|out| size <= MOST && out.len() == size)
}

/// The settings, out of both packings.
fn open(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() > MOST || little(d, SUM + 4)? != d.len().checked_sub(OUTER)? {
        return None;
    }
    let inner = unpack(&d[OUTER..], little(d, SUM).filter(|n| (INNER..=MOST).contains(n))?)?;
    if Sha1::digest(&inner)[..] != d[..SUM] || Sha1::digest(&inner[SUM..])[..] != inner[..SUM] {
        return None;
    }
    unpack(&inner[INNER..], big(&inner, SUM).map(|n| n as usize).filter(|n| *n <= MOST)?)
}

fn pack(d: &[u8]) -> Option<Vec<u8>> {
    // Never written unless it unpacks to the same bytes again.
    lzokay_native::compress(d).ok().filter(|packed| super::lzo1x::decompress(packed, d.len()).as_deref() == Some(d))
}

fn close(open: &[u8]) -> Option<Vec<u8>> {
    let body = [&(open.len() as u32).to_be_bytes()[..], &pack(open)?].concat();
    let inner = [&Sha1::digest(&body)[..], &body].concat();
    let packed = pack(&inner)?;
    Some([&Sha1::digest(&inner)[..], &(inner.len() as u32).to_le_bytes(), &(packed.len() as u32).to_le_bytes(), &packed].concat())
}

/// Where the value of every setting is: its number, its kind and its bytes.
fn settings(d: &[u8]) -> Option<Vec<(u32, u8, Range<usize>)>> {
    let mut at = 4;
    let mut out = vec![];
    for _ in 0..big(d, 0)? {
        let (id, kind) = (big(d, at + 1)?, *d.get(at + 5)?);
        let start = at + 6;
        let value = match kind {
            0 => start..start,
            1 | 5 | 7 => start..start + 4,
            2 | 3 => start..start + 8,
            4 => start + 4..(start + 4).checked_add(big(d, start)? as usize)?,
            _ => return None,
        };
        // Who may see the setting stands behind it.
        at = value.end.checked_add(1).filter(|end| *end <= d.len())?;
        out.push((id, kind, value));
    }
    (at == d.len()).then_some(out)
}

/// Where the points and the list of what was bought are.
fn places(d: &[u8]) -> Option<(usize, Range<usize>)> {
    let all = settings(d)?;
    let find = |id: u32, kind: u8| all.iter().find(|s| s.0 == id && s.1 == kind).map(|s| s.2.clone());
    Some((find(POINTS, 5)?.start, find(BOUGHT, 4)?))
}

fn bought(d: &[u8]) -> Option<Vec<&str>> {
    let list = std::str::from_utf8(&d[places(d)?.1]).ok()?;
    Some(list.split(',').filter(|s| !s.is_empty()).collect())
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some_and(|d| bought(&d).is_some())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The points and upgrades aren't in this Deadpool profile.";
    let open = open(d).ok_or(bad)?;
    let (points, _) = places(&open).ok_or(bad)?;
    let have = bought(&open).ok_or(bad)?;
    let has = |name: &str| have.contains(&name);

    let mut b = Builder::new(&open);
    b.big_endian = true;
    b.ranged(&["Player", tx("Deadpool points")], points, Kind::F32, 0, 9_999_999);
    for (weapon, owned, upgrades) in WEAPONS {
        if let Some(name) = owned {
            b.choose_at(&["Weapons", weapon, "Owned"], has(name), name.into());
        }
        for (column, name, last) in upgrades {
            let steps: Vec<i64> = (1..=*last).filter(|n| has(&format!("{name}{n}"))).collect();
            let n = steps.len() as i64;
            // Each step is bought after the one before it.
            if steps.last().is_none_or(|top| *top == n) {
                b.count(&["Weapons", weapon, column], n, 0, *last, format!("{name}#{last}"));
            }
        }
    }
    for (group, all) in [("Equipment", &GADGETS[..]), ("Abilities", &ABILITIES[..]), ("Abilities", &SPECIAL[..])] {
        for (label, name) in all {
            b.choose_at(&[group, label], has(name), (*name).into());
        }
    }
    b.inside(d, |_, open| close(open).unwrap_or_default());
    Ok(b.finish_with(KIND, Checksum::None, Some(buy)))
}

/// Takes what was unticked or lowered out of the list, and adds what is new at its end, as the
/// game does.
fn buy(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    let bad = || "The list of upgrades can't be written.".to_string();
    let mut list: Vec<String> = bought(d).ok_or_else(bad)?.into_iter().map(String::from).collect();
    let mut set = |name: String, on: bool| {
        if !on {
            list.retain(|have| *have != name);
        } else if !list.contains(&name) {
            list.push(name);
        }
    };
    for (tag, value) in changes {
        match tag.split_once('#') {
            None => set(tag.to_string(), value == "true"),
            Some((name, last)) => {
                let (last, now): (u32, u32) = (last.parse().map_err(|_| bad())?, value.parse().map_err(|_| bad())?);
                (1..=last).for_each(|n| set(format!("{name}{n}"), n <= now));
            }
        }
    }
    let list = list.join(",");
    let (_, at) = places(d).ok_or_else(bad)?;
    let size = at.start - 4..at.start;
    d.splice(at, list.bytes());
    d[size].copy_from_slice(&(list.len() as u32).to_be_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut d = 5u32.to_be_bytes().to_vec();
        let mut put = |id: u32, kind: u8, value: &[u8]| d.extend([&[1][..], &id.to_be_bytes(), &[kind], value, &[0]].concat());
        let list = b"WuKatanasDamageIncrease1,SomethingElse,WeaponDpSai,WuSaiEffectIncrease1,WuSaiEffectIncrease2,DpIncreaseHealth";
        put(1, 7, &[0, 0, 0, 1]);
        put(BOUGHT, 4, &[&(list.len() as u32).to_be_bytes()[..], list].concat());
        put(POINTS, 5, &15_793f32.to_be_bytes());
        put(70, 4, &[0; 4]);
        put(27, 1, &[0, 0, 2, 0x11]);
        close(&d).unwrap()
    }

    #[test]
    fn points_and_upgrades_can_be_changed() {
        let d = sample();
        let mut doc = crate::fmt::parse_binary(&d).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Player"]["Deadpool points"], 15793.0);
        let sai = &doc.view["Weapons"]["Sai"];
        assert_eq!((&sai["Owned"], &sai["Effect"], &sai["Damage"]), (&true.into(), &2.into(), &0.into()));
        for (path, v) in [("/Player/Deadpool points", 20_000.into()), ("/Weapons/Sai/Effect", 1.into()), ("/Weapons/Katanas/Damage", 2.into()), ("/Weapons/Shotguns/Owned", true.into()), ("/Abilities/More health", false.into())] {
            doc.set(path, v).unwrap();
        }
        let out = open(&doc.to_bytes().unwrap()).unwrap();
        let mut have = bought(&out).unwrap();
        // What the program doesn't know stays.
        assert_eq!(have[..4], ["WuKatanasDamageIncrease1", "SomethingElse", "WeaponDpSai", "WuSaiEffectIncrease1"]);
        have.sort_unstable();
        assert_eq!(have, ["SomethingElse", "WeaponDpSai", "WeaponDpShotgun", "WuKatanasDamageIncrease1", "WuKatanasDamageIncrease2", "WuSaiEffectIncrease1"]);
        assert_eq!(big(&out, places(&out).unwrap().0).map(f32::from_bits), Some(20_000.0));
        assert_eq!(settings(&out).unwrap().last().unwrap().2, out.len() - 5..out.len() - 1);
    }

    #[test]
    fn a_damaged_profile_is_refused() {
        let mut d = sample();
        assert!(!looks(&d[..d.len() - 1]) && !looks(&d[..30]) && !looks(&[]));
        d[0] ^= 1;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Player.profile", &sample(), 20);
    }
}
