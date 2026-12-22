//! The Ascent `SaveProfiles.sav`: an Unreal save with ten character slots. What a character owns is
//! kept in each part's `SerializedData`, a property list of its own packed into a byte array.

use super::fields::{Builder, Checksum, Kind};
use super::uprops::{get, int, int_at, text, u32_at, Prop, Props};
use crate::tree::TreeDoc;

pub const KIND: &str = "The Ascent save";
const CLASS: &[u8] = b"/Script/TheAscent.TAPlayerSaveGame\0";
/// Each skill's tag and what it does; every one goes up to 20.
const SKILLS: [(&str, &str); 8] = [
    ("CriticalHitRate", "Critical hits"),
    ("WeaponSwap", "Weapon swap"),
    ("SpreadReduction", "Less spread"),
    ("Nimbleness", "Nimbleness"),
    ("Evasion", "Evasion"),
    ("MaxHealth", "Max health"),
    ("Energy", "Energy"),
    ("TacticalRecharge", "Tactical recharge"),
];

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(&d[..d.len().min(16 << 10)], CLASS).is_some()
}

/// The property list at `at` the way Unreal 4 writes it, up to its closing "None", and where it ends.
pub(super) fn props(d: &[u8], mut at: usize) -> Option<(Props, usize)> {
    let mut out = Props::new();
    loop {
        let (name, next) = text(d, at)?;
        if name == "None" {
            return Some((out, next));
        }
        if name.is_empty() {
            return None;
        }
        let (ty, next) = text(d, next)?;
        let size = u32_at(d, next)?;
        let mut from = match ty.as_str() {
            "StructProperty" => text(d, next + 8)?.1 + 16,
            "ArrayProperty" | "ByteProperty" | "EnumProperty" | "SetProperty" => text(d, next + 8)?.1,
            "MapProperty" => text(d, text(d, next + 8)?.1)?.1,
            "BoolProperty" => next + 9,
            _ => next + 8,
        };
        from += if *d.get(from)? == 0 { 1 } else { 17 };
        let end = from.checked_add(size).filter(|&e| e <= d.len())?;
        out.push(Prop { name, ty, at: from, end });
        at = end;
    }
}

/// Where the first element of an array of structs starts, and how many there are.
pub(super) fn structs(d: &[u8], p: &Prop) -> Option<(usize, usize)> {
    let n = u32_at(d, p.at).filter(|&n| p.ty == "ArrayProperty" && n <= p.end - p.at)?;
    let at = text(d, text(d, p.at + 4)?.1)?.1;
    let at = text(d, at + 8)?.1 + 17;
    (at <= p.end).then_some((n, at))
}

/// The property list packed into one of a character's parts.
fn packed(d: &[u8], player: &[Prop], part: &str) -> Option<Props> {
    let data = get(&props(d, get(player, part)?.at)?.0, "SerializedData")?.clone();
    let size = u32_at(d, data.at)?;
    if data.ty != "ArrayProperty" || size.checked_add(4) != Some(data.end - data.at) {
        return None;
    }
    let (list, end) = props(d, data.at + 4)?;
    (end <= data.end).then_some(list)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("not a save of The Ascent".into());
    }
    read(d).ok_or_else(|| "The Ascent's characters could not be read".into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let start = super::find_bytes(&d[..d.len().min(16 << 10)], CLASS)? + CLASS.len();
    let (n, mut at) = structs(d, get(&props(d, start)?.0, "SaveProfiles")?)?;
    let mut b = Builder::new(d);
    for i in 0..n {
        let (slot, next) = props(d, at)?;
        at = next;
        let player = props(d, get(&slot, "PlayerSaveData")?.at)?.0;
        // An unused slot has nothing packed into its parts.
        let Some(wallet) = packed(d, &player, "PlayerCommerceBundle") else { continue };
        let name = format!("Slot {}", i + 1);
        let path = |key: &'static str| ["Characters", name.as_str(), key];
        if let Some(level) = int(d, &player, "PlayerLevel") {
            b.info(&path("Level"), level);
        }
        if let Some(at) = int_at(&wallet, "Credits") {
            b.ranged(&path("Credits"), at, Kind::I32, 0, 99_999_999);
        }
        if let Some(growth) = packed(d, &player, "PlayerProgressionBundle") {
            if let Some(at) = int_at(&growth, "ProficiencyPoints") {
                // Enough to bring all eight skills to 20.
                b.ranged(&path("Skill points"), at, Kind::I32, 0, 160);
            }
            for (tag, at) in skills(d, &growth).unwrap_or_default() {
                if let Some((_, name)) = SKILLS.iter().find(|(id, _)| tag.strip_prefix("Proficiency.") == Some(id)) {
                    b.ranged(&path(name), at, Kind::I32, 0, 20);
                }
            }
        }
        if let Some((3, mut at)) = packed(d, &player, "PlayerStorageBundle").and_then(|p| structs(d, get(&p, "UpgradeCurrency")?)) {
            for name in ["Basic components", "Advanced components", "Superior components"] {
                let (pile, next) = props(d, at)?;
                at = next;
                if let Some(at) = int_at(&pile, "Amount") {
                    b.ranged(&path(name), at, Kind::I32, 0, 999);
                }
            }
        }
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

/// Each skill's tag and where its tier is.
fn skills(d: &[u8], growth: &[Prop]) -> Option<Vec<(String, usize)>> {
    let list = props(d, get(growth, "ProficiencyItems")?.at)?.0;
    let items = get(&list, "Items").filter(|p| p.ty == "MapProperty" && u32_at(d, p.at) == Some(0))?;
    let mut at = items.at + 8;
    let mut out = vec![];
    for _ in 0..u32_at(d, items.at + 4)? {
        let (key, next) = props(d, at)?;
        let (value, next) = props(d, next)?;
        at = next;
        if let Some(tier) = int_at(&value, "Tier") {
            out.push((text(d, get(&key, "TagName")?.at)?.0, tier));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn words(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    /// `of` is what the tag of a struct, an array or a map adds after the size.
    fn prop(name: &str, ty: &str, of: &[u8], value: &[u8]) -> Vec<u8> {
        [words(name), words(ty), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], of.to_vec(), vec![0], value.to_vec()].concat()
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        [parts.concat(), words("None")].concat()
    }

    fn number(name: &str, n: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &n.to_le_bytes())
    }

    fn strukt(name: &str, parts: &[Vec<u8>]) -> Vec<u8> {
        prop(name, "StructProperty", &[words("Some"), vec![0; 16]].concat(), &list(parts))
    }

    fn array(name: &str, rows: &[Vec<u8>]) -> Vec<u8> {
        let tag = prop(name, "StructProperty", &[words("Some"), vec![0; 16]].concat(), &[]);
        prop(name, "ArrayProperty", &words("StructProperty"), &[(rows.len() as u32).to_le_bytes().to_vec(), tag, rows.concat()].concat())
    }

    fn part(name: &str, parts: &[Vec<u8>]) -> Vec<u8> {
        let data = [list(parts), vec![0; 4]].concat();
        let data = [(data.len() as u32).to_le_bytes().to_vec(), data].concat();
        strukt(name, &[prop("bUsed", "BoolProperty", &[1], &[]), prop("SerializedData", "ArrayProperty", &words("ByteProperty"), &data)])
    }

    fn synthetic() -> Vec<u8> {
        let skill = |tag: &str, n: i32| [list(&[prop("TagName", "NameProperty", &[], &words(tag))]), list(&[number("Tier", n)])].concat();
        let skills = [0u32.to_le_bytes().to_vec(), 2u32.to_le_bytes().to_vec(), skill("Proficiency.Energy", 3), skill("Proficiency.Unknown", 4)].concat();
        let map = prop("Items", "MapProperty", &[words("StructProperty"), words("StructProperty")].concat(), &skills);
        let pile = |n: i32| list(&[number("Amount", n)]);
        let used = strukt("PlayerSaveData", &[
            number("PlayerLevel", 12),
            part("PlayerProgressionBundle", &[strukt("ProficiencyItems", &[map]), number("ProficiencyPoints", 2)]),
            part("PlayerStorageBundle", &[array("UpgradeCurrency", &[pile(5), pile(6), pile(7)])]),
            part("PlayerCommerceBundle", &[number("Credits", 4321)]),
        ]);
        let empty = strukt("PlayerSaveData", &[number("PlayerLevel", 1)]);
        let mut d = b"GVAS\x02\0\0\0".to_vec();
        d.extend([0; 40]);
        d.extend(words("/Script/TheAscent.TAPlayerSaveGame"));
        d.extend(list(&[array("SaveProfiles", &[list(&[empty]), list(&[used])])]));
        d
    }

    #[test]
    fn credits_skills_and_components_change_in_place() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert!(t.view["Characters"].get("Slot 1").is_none(), "an unused slot is left out");
        let hero = &t.view["Characters"]["Slot 2"];
        assert_eq!((&hero["Credits"], &hero["Energy"], &hero["Superior components"], &hero["Level"]), (&4321.into(), &3.into(), &7.into(), &12.into()));
        assert!(t.set("/Characters/Slot 2/Energy", Value::from(21)).is_err());
        t.set("/Characters/Slot 2/Credits", Value::from(90_000)).unwrap();
        t.set("/Characters/Slot 2/Energy", Value::from(20)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.iter().zip(&d).filter(|(a, b)| a != b).count(), 4);
        assert_eq!(parse(&out).unwrap().view["Characters"]["Slot 2"]["Credits"], 90_000);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        let d = synthetic();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
            let mut x = d.clone();
            x[n] ^= 0xFF;
            let _ = parse(&x);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
