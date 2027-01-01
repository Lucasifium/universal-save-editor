//! Kena: Bridge of Spirits `SaveSlot<n>.sav`: 13 (1 in the first release), the time, the name of the place, then the world
//! packed as one LZ4 block (its size unpacked and packed in front) and three lists of Unreal
//! properties, each with its size in front. The world is left as it is; what Kena has is in the
//! second list, which is not packed. There is no checksum.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::spans::u32_at;
use super::ue_tags::{tag, text, within, Tag};
use crate::tree::TreeDoc;

pub const KIND: &str = "Kena: Bridge of Spirits save";

const LISTED: &[u8] = b"\x0E\0\0\0RuntimeValues\0";
/// There are 100 Rot in the game.
const MOST_ROT: i64 = 100;
/// And this many meditation spots, each of which adds to the health.
const MOST_HEALTH: i64 = 12;
/// Where the game gives no limit of its own.
const NO_LIMIT: i64 = OPEN;

/// The abilities that are bought in the upgrade menu, by the names the save has for them. The
/// others come with the story.
const BOUGHT: &[(&str, &str)] = &[
    ("Ability.Kena.AirHeavyAttack", "Air heavy attack"),
    ("Ability.Kena.AirLightAttack", "Air light attack"),
    ("Ability.Kena.BindMultishot", "Bind multishot"),
    ("Ability.Kena.ImpactBomb", "Impact bomb"),
    ("Ability.Kena.InjectedBomb", "Rot-infused bomb"),
    ("Ability.Kena.InjectedBow", "Rot-infused bow"),
    ("Ability.Kena.InjectedMelee", "Rot-infused staff"),
    ("Ability.Kena.MultiBomb", "Second bomb"),
    ("Ability.Kena.MultishotBomb", "Multishot bomb"),
    ("Ability.Kena.Parry", "Parry"),
    ("Ability.Kena.QuiverSize", "Quiver size 1"),
    ("Ability.Kena.QuiverSize2", "Quiver size 2"),
    ("Ability.Kena.ShieldHealth", "Shield health 1"),
    ("Ability.Kena.ShieldHealth2", "Shield health 2"),
    ("Ability.Kena.SplatterBomb", "Splatter bomb"),
    ("Ability.Kena.SprintLight", "Sprint attack"),
    ("Ability.RotCloud.JumpAttack", "Rot cloud jump attack"),
    ("Ability.RotCloud.RotSlam", "Rot cloud slam"),
];

/// The name of the place and where the first list begins, after its size.
fn first(d: &[u8]) -> Option<usize> {
    // The first release leaves out eight bytes after the name of the place.
    let skip = match u32_at(d, 0)? {
        13 => 13,
        1 => 5,
        _ => return None,
    };
    let packed = text(d, 12)?.1 + skip;
    let at = packed.checked_add(4)?.checked_add(u32_at(d, packed)? as usize)?.checked_add(4)?;
    d.get(at..)?.starts_with(LISTED).then_some(at)
}

pub fn looks(d: &[u8]) -> bool {
    first(d).is_some()
}

/// Where the entries of a map are, and how many.
fn entries(d: &[u8], map: &Tag<'_>) -> Option<(usize, u32)> {
    // Nothing is marked as taken out of the map in front of it.
    (map.kind == "MapProperty" && u32_at(d, map.at)? == 0).then_some(())?;
    Some((map.at + 8, u32_at(d, map.at + 4)?))
}

/// The code of everything in the inventory, with where its count is and the most it can be.
fn inventory<'a>(d: &'a [u8], map: &Tag<'_>) -> Option<Vec<(&'a str, usize, i64)>> {
    let d = &d[..map.end];
    let (mut at, count) = entries(d, map)?;
    let mut out = vec![];
    for _ in 0..count {
        let code = tag(d, at).filter(|t| t.name == "TagName" && t.kind == "NameProperty")?;
        at = text(d, code.end)?.1;
        let (mut now, mut most) = (None, None);
        while let Some(t) = tag(d, at) {
            at = t.end;
            match t.name {
                "Count" => now = t.whole(),
                "MaxCount" => most = t.whole().and_then(|at| u32_at(d, at)),
                _ => {}
            }
        }
        at = text(d, at)?.1;
        if let (Some(now), Some(most)) = (now, most) {
            out.push((text(d, code.at)?.0, now, most.into()));
        }
    }
    Some(out)
}

/// `/Game/…/BP_CM_Hat_BirdsNest.BP_CM_Hat_BirdsNest_C` is "Birds nest".
fn hat(path: &str) -> Option<String> {
    let code = path.rsplit_once('.')?.1.strip_prefix("BP_CM_Hat_")?.strip_suffix("_C")?;
    let mut out = String::new();
    for c in code.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn hats(d: &[u8], map: &Tag<'_>) -> Option<Vec<(String, usize)>> {
    let d = &d[..map.end];
    let (mut at, count) = entries(d, map)?;
    let mut out = vec![];
    for _ in 0..count {
        let (path, end) = text(d, at)?;
        // The rest of the path is empty.
        let now = end + 4;
        u32_at(d, now)?;
        at = now + 4;
        out.extend(hat(path).map(|name| (name, now)));
    }
    Some(out)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let at = first(d).ok_or(problem!(OtherFile, "this isn't a Kena save"))?;
    let bad = "what Kena has was not found";
    let from = at.checked_add(u32_at(d, at - 4).ok_or(bad)? as usize).ok_or(bad)?;
    let end = from.checked_add(4).zip(u32_at(d, from)).and_then(|(at, size)| at.checked_add(size as usize)).filter(|end| *end <= d.len()).ok_or(bad)?;
    let list = Tag { name: "", kind: "", index: 0, at: from + 4, end };
    let map = within(d, &list, "Inventory").ok_or(bad)?;
    let mut b = Builder::new(d);
    let mut bought = vec![];
    for (code, at, most) in inventory(d, &map).ok_or(bad)? {
        match code {
            "Item.Pickup.Currency" => {
                b.ranged(&["Kena", "Crystals"], at, Kind::I32, 0, if most > 0 { most } else { NO_LIMIT });
            }
            "Item.Upgrade.MaxHealth" => {
                b.ranged(&["Kena", "Health upgrades"], at, Kind::I32, 0, MOST_HEALTH);
            }
            _ => bought.extend(BOUGHT.iter().find(|b| b.0 == code && most == 1).map(|b| (b.1, at))),
        }
    }
    if let Some(at) = within(d, &list, "RotCount").and_then(|t| t.whole()) {
        b.ranged(&["Kena", "Rot"], at, Kind::I32, 0, MOST_ROT);
    }
    bought.sort();
    for (name, at) in bought {
        b.tick(&["Abilities", name, "Learned"], at, Kind::I32, 0);
    }
    let mut owned = within(d, &list, "UnlockedCosmetics").and_then(|map| hats(d, &map)).unwrap_or_default();
    owned.sort();
    for (name, at) in owned {
        b.ranged(&["Hats", &name, "Count"], at, Kind::I32, 1, MOST_ROT);
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, kind: &str, head: &[u8], body: &[u8]) -> Vec<u8> {
        [s(name), s(kind), (body.len() as u64).to_le_bytes().to_vec(), head.to_vec(), vec![0], body.to_vec()].concat()
    }

    fn int(name: &str, v: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &v.to_le_bytes())
    }

    fn map(name: &str, key: &str, value: &str, list: &[Vec<u8>]) -> Vec<u8> {
        let count = (list.len() as u32).to_le_bytes().to_vec();
        prop(name, "MapProperty", &[s(key), s(value)].concat(), &[vec![0; 4], count, list.concat()].concat())
    }

    fn thing(code: &str, now: i32, most: i32) -> Vec<u8> {
        [prop("TagName", "NameProperty", &[], &s(code)), s("None"), int("Count", now), int("MaxCount", most), s("None")].concat()
    }

    fn list(props: &[Vec<u8>]) -> Vec<u8> {
        let body = [props.concat(), s("None"), vec![0; 4]].concat();
        [(body.len() as u32).to_le_bytes().to_vec(), body].concat()
    }

    fn save() -> Vec<u8> {
        let things = [thing("Item.Pickup.Currency", 6428, 99_999), thing("Ability.Kena.Parry", 0, 1), thing("Ability.Kena.Bow", 0, 1), thing("Item.Upgrade.MaxHealth", 8, 1000)];
        let one = [s("/Game/Mochi/Items/BP_CM_Hat_BirdsNest.BP_CM_Hat_BirdsNest_C"), vec![0; 4], 2u32.to_le_bytes().to_vec()].concat();
        [
            13u32.to_le_bytes().to_vec(),
            vec![1; 8],
            s("W3_Warrior"),
            vec![4, 0, 0, 0, 0, 0, 0, 0, 0],
            9000u32.to_le_bytes().to_vec(),
            40u32.to_le_bytes().to_vec(),
            vec![9; 40],
            list(&[map("RuntimeValues", "NameProperty", "IntProperty", &[])]),
            list(&[int("RotCount", 85), map("Inventory", "StructProperty", "StructProperty", &things), map("UnlockedCosmetics", "SoftObjectProperty", "IntProperty", &[one])]),
            list(&[]),
        ]
        .concat()
    }

    #[test]
    fn reads_and_edits() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({
            "Kena": {"Crystals": 6428, "Health upgrades": 8, "Rot": 85},
            "Abilities": {"Parry": {"Learned": false}},
            "Hats": {"Birds nest": {"Count": 2}},
        }));
        t.set("/Kena/Crystals", json!(99_999)).unwrap();
        t.set("/Abilities/Parry/Learned", json!(true)).unwrap();
        t.set("/Hats/Birds nest/Count", json!(7)).unwrap();
        assert!(t.set("/Kena/Rot", json!(101)).is_err());
        assert!(t.set("/Kena/Crystals", json!(100_000)).is_err());
        let new = t.to_bytes().unwrap();
        assert_eq!(new.iter().zip(&d).filter(|(a, b)| a != b).count(), 5);
        assert_eq!(parse(&new).unwrap().view["Kena"]["Crystals"], 99_999);
    }

    #[test]
    fn the_first_release_opens() {
        let d = save();
        // The place's name ends at byte 27; the first release has one byte where later ones have nine.
        let old = [&1u32.to_le_bytes()[..], &d[4..27], &[0], &d[36..]].concat();
        let t = parse(&old).unwrap();
        assert_eq!(t.view["Kena"]["Rot"], 85);
        assert_eq!(t.to_bytes().unwrap(), old);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let d = save();
        for end in 0..d.len() {
            let _ = parse(&d[..end]);
        }
        for at in 0..d.len() {
            let mut bad = d.clone();
            bad[at] = 0xFF;
            let _ = parse(&bad);
        }
    }
}
