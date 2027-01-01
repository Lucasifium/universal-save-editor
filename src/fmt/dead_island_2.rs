//! Dead Island 2, `DeadIsland2SaveGame.sav`: a short head, the save in zstd pieces of 64 KB, and
//! at the end CityHash64 of the unpacked bytes. Unpacked it is a row of named parts (one is a
//! character, named after their GUID), and a part is a tree of objects: a name, a class and
//! Unreal properties. The inventory of a character is the class `DIInventoryPersistentData`
//! under the name `DIInventory`; money and materials are items of it with a count.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::{items, tag, tags, text, Tag};
use crate::tree::TreeDoc;
use std::io::Read;

pub const KIND: &str = "Dead Island 2 save";

/// The mark of the packed form and the name of the packer, after the build and two versions.
const MARK: &[u8] = b"\x01\xD9\x0E\x51\x05\0\0\0Zstd\0";
const HEAD: usize = 8 + MARK.len();
const END: &[u8] = b"\x42\xFC\x13\x5A";
const PIECE: usize = 1 << 16;
/// Finished games unpack to 3 MB.
const MOST: usize = 1 << 28;
const INVENTORY: &[u8] = b"\x0C\0\0\0DIInventory\0\0\0\0\0\x01\0\0\0\x06\0\0\0Items\0\x2D\0\0\0/Script/DeadIsland.DIInventoryPersistentData\0\0\0\0\0";
const PROGRESS: &[u8] = b"/Script/DeadIsland.PlayerProgressionState\0\0\0\0\0";
const ARCHETYPE: &[u8] = b"\x0D\0\0\0KeyArchetype\0";
const ACCOUNT: &[u8] = b"/Script/DeadIsland.CharacterProfileAccount\0\0\0\0\0";
const MONEY: &str = "DA_InventoryTypes_Special_CashItem";
const LEVELS: &[u8] = b"/Script/DeadIsland.PlayerLevelsPersistentState\0\0\0\0\0";
/// What a character of level 30 has, the last level without the expansions' ones.
const EXPERIENCE: i64 = 298_500;

pub fn looks(d: &[u8]) -> bool {
    d.get(8..HEAD) == Some(MARK)
}

/// The unpacked save, and where every packed piece is with its sizes before it.
fn unpack(d: &[u8]) -> Option<(Vec<u8>, Vec<std::ops::Range<usize>>)> {
    let (mut at, mut out, mut pieces) = (HEAD, vec![], vec![]);
    while d.get(at..at + 4)? != END {
        let (packed, size) = (u32_at(d, at)? as usize, u32_at(d, at + 4)? as usize);
        let from = at + 8;
        let end = from.checked_add(packed)?;
        let before = out.len();
        zstd::Decoder::new(d.get(from..end)?).ok()?.take(PIECE as u64 + 1).read_to_end(&mut out).ok()?;
        if out.len() - before != size || size == 0 || size > PIECE || out.len() > MOST {
            return None;
        }
        pieces.push(at..end);
        at = end;
    }
    let hash = u64::from_le_bytes(d.get(at + 4..)?.try_into().ok()?);
    (hash == super::mgsv::city64(&out)).then_some((out, pieces))
}

/// Packs the pieces that changed again; the others keep their bytes.
fn pack(outer: &[u8], new: &[u8]) -> Vec<u8> {
    let again = || {
        let (old, pieces) = unpack(outer)?;
        let mut out = outer[..HEAD].to_vec();
        let mut at = 0;
        for piece in pieces {
            let size = u32_at(outer, piece.start + 4)? as usize;
            let (was, is) = (&old[at..at + size], new.get(at..at + size)?);
            if was == is {
                out.extend_from_slice(&outer[piece]);
            } else {
                let z = zstd::bulk::compress(is, 3).ok()?;
                out.extend([(z.len() as u32).to_le_bytes(), (size as u32).to_le_bytes()].concat());
                out.extend(z);
            }
            at += size;
        }
        out.extend_from_slice(END);
        out.extend(super::mgsv::city64(new).to_le_bytes());
        (at == new.len()).then_some(out)
    };
    again().unwrap_or_default()
}

/// The parts of the save: their name and where they are.
fn parts(d: &[u8]) -> Option<Vec<(&str, std::ops::Range<usize>)>> {
    let mut at = 4;
    let mut out = vec![];
    for _ in 0..u32_at(d, 0)?.min(1000) {
        let (name, size_at) = text(d, at)?;
        let end = (size_at + 4).checked_add(u32_at(d, size_at)? as usize).filter(|e| *e <= d.len())?;
        out.push((name, size_at + 4..end));
        at = end;
    }
    (at == d.len()).then_some(out)
}

fn after(d: &[u8], what: &[u8]) -> Option<usize> {
    memchr::memmem::find(d, what).map(|p| p + what.len())
}

/// The name of the part with the character played last: their GUID as four numbers.
fn playing(d: &[u8]) -> Option<String> {
    let t = tags(d, after(d, ACCOUNT)?).find(|t| t.name == "ActiveCharacter" && t.end - t.at == 16)?;
    (0..4).map(|n| Some(format!("{:08X}", u32_at(d, t.at + n * 4)?))).collect()
}

/// The slayers known by name; the others are shown the way the save has them ("Rogue Male").
fn slayer(about: &str) -> &str {
    match about {
        "Rogue Female" => "Amy",
        "Warrior Female" => "Carla",
        _ => about,
    }
}

/// `DA_MeleeWeaponArchetype_EXP1_NamedAxe` is "Named Axe".
fn spoken(asset: &str) -> String {
    let name = asset.split_once("Archetype_").map_or(asset, |(_, n)| n);
    let name = name.strip_prefix("EXP1_").or_else(|| name.strip_prefix("EXP2_")).unwrap_or(name);
    let mut out = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if c == '_' {
            out.push(' ');
        } else {
            if c.is_uppercase() && before.is_lowercase() || c.is_ascii_digit() && before.is_alphabetic() {
                out.push(' ');
            }
            out.push(c);
        }
        before = c;
    }
    out
}

/// The group, name and largest count of an item that has a count worth changing.
fn item(asset: &str) -> Option<(&'static str, String, i64)> {
    let named = |n: &str| n.to_string();
    if let Some(n) = asset.strip_prefix("DA_ItemArchetype_Ingredients_") {
        return Some(("Materials", spoken(n), 99));
    }
    if let Some(n) = asset.strip_prefix("DA_ItemArchetype_ExoticMaterials_") {
        return Some(("Zombie parts", spoken(n), 99));
    }
    // What both a character of 52 hours and one with everything done carry at most.
    let (group, name, most) = match asset {
        "DA_AmmoArchetype_PistolAmmo" => ("Ammunition", "Pistol", 75),
        "DA_AmmoArchetype_ShotgunAmmo" => ("Ammunition", "Shotgun", 30),
        "DA_AmmoArchetype_CarbineAmmo" => ("Ammunition", "Rifle", 90),
        "DA_AmmoArchetype_NailgunNailsAmmo" => ("Ammunition", "Nail Gun", 60),
        "DA_AmmoArchetype_HeavyRoundsAmmo" => ("Ammunition", "Heavy Rounds", 30),
        "DA_AmmoArchetype_CrossbowBoltsAmmo" => ("Ammunition", "Crossbow Bolts", 15),
        "DA_AmmoArchetype_SawbladeDiskAmmo" => ("Ammunition", "Saw Blades", 24),
        "DA_InventoryTypes_Consumable_HealthPack" => ("Supplies", "Medkits", 9),
        "DA_InventoryTypes_KeyItems_Fuse" => ("Supplies", "Fuses", 3),
        _ => return None,
    };
    Some((group, named(name), most))
}

fn asset<'a>(d: &'a [u8], item: &[Tag<'a>]) -> Option<&'a str> {
    let (path, _) = text(d, item.iter().find(|t| t.name == "Archetype")?.at)?;
    path.rsplit('.').next()
}

/// The two lists of an inventory: what has a count, and what is one of its kind.
fn inventory<'a>(d: &'a [u8], at: usize) -> Option<[Vec<Vec<Tag<'a>>>; 2]> {
    let list = |name: &str| tags(d, at).find(|t| t.name == name && t.kind == "ArrayProperty").and_then(|t| items(d, &t)).unwrap_or_default();
    tag(d, at)?;
    Some([list("ArchetypeItems"), list("InstancedItems")])
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Dead Island 2 save could not be read";
    let (d, _) = unpack(file).ok_or(bad)?;
    let all = parts(&d).ok_or(bad)?;
    let mut b = Builder::new(&d);
    let highest = after(&d, LEVELS).and_then(|p| tags(&d, p).find(|t| t.name == "MaxLevel")?.whole()).and_then(|p| u32_at(&d, p)).unwrap_or(30);
    // The character played last comes first, and what they carry is shown at the top.
    let playing = playing(&d);
    let mut people: Vec<_> = all.into_iter().filter_map(|(name, part)| Some((name, after(&d[part.clone()], INVENTORY)? + part.start, part))).collect();
    people.sort_by_key(|(name, ..)| playing.as_deref() != Some(*name));
    for (n, (id, at, part)) in people.into_iter().enumerate() {
        let Some([counted, own]) = inventory(&d[..part.end], at) else { continue };
        let who = (n + 1).to_string();
        // "Rogue Female" and the like, in a summary of the account: a mark, a size and the text.
        let about = after(&d, id.as_bytes()).and_then(|p| Some(p + after(&d[p..], ARCHETYPE)? + 8)).and_then(|p| text(&d, p)).map(|(t, _)| t.to_string());
        if let Some(about) = about {
            b.info(&["Characters", &who, "Character"], slayer(&about));
        }
        let points = after(&d[part.clone()], PROGRESS).and_then(|p| tags(&d, p + part.start).find(|t| t.name == "XPValue")?.whole());
        if let Some(at) = points {
            b.ranged(&["Characters", &who, "Experience"], at, Kind::I32, 0, EXPERIENCE);
        }
        let other = format!("Character {who}");
        let group_of = |group: &'static str| if n == 0 { vec![group] } else { vec![other.as_str(), group] };
        for i in &counted {
            let Some((name, at)) = asset(&d, i).zip(i.iter().find(|t| t.name == "Count").and_then(Tag::whole)) else { continue };
            if name == MONEY {
                b.field(&["Characters", &who, "Money"], at, Kind::I32);
            } else if let Some((group, name, most)) = item(name) {
                let path = [group_of(group), vec![&name]].concat();
                b.ranged(&path, at, Kind::I32, 0, most);
            }
        }
        let mut row = 0;
        for i in &own {
            let Some(name) = asset(&d, i).filter(|n| !n.ends_with("Fists") && !n.ends_with("Hands")) else { continue };
            let how = i.iter().find(|t| t.name == "ProceduralGenerationContext").map(|t| tags(&d[..t.end], t.at).collect::<Vec<_>>()).unwrap_or_default();
            let Some(at) = how.iter().find(|t| t.name == "RequiredLevel").and_then(Tag::whole) else { continue };
            row += 1;
            let row = format!("{row:02}");
            let path = |what: &'static str| [group_of("Weapons"), vec![row.as_str(), what]].concat();
            b.info(&path("Name"), spoken(name));
            let rarity = how.iter().find(|t| t.name == "RequiredRarity").and_then(|t| text(&d, t.at)).and_then(|(t, _)| t.strip_prefix("EItemRarity::"));
            if let Some(rarity) = rarity {
                b.info(&path("Rarity"), rarity);
            }
            b.ranged(&path("Level"), at, Kind::I32, 1, i64::from(highest));
        }
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "No character with an inventory was found in this save").into());
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), b"\0"].concat()
    }

    fn prop(name: &str, kind: &str, about: &[u8], value: &[u8]) -> Vec<u8> {
        [s(name), s(kind), (value.len() as u32).to_le_bytes().to_vec(), vec![0; 4], about.to_vec(), vec![0], value.to_vec()].concat()
    }

    fn list(name: &str, items: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = items.iter().flat_map(|i| [i.clone(), s("None")].concat()).collect();
        let inner = prop(name, "StructProperty", &[s("Item"), vec![0; 16]].concat(), &body);
        prop(name, "ArrayProperty", &s("StructProperty"), &[(items.len() as u32).to_le_bytes().to_vec(), inner].concat())
    }

    fn whole(name: &str, v: i32) -> Vec<u8> {
        prop(name, "IntProperty", &[], &v.to_le_bytes())
    }

    fn own(asset: &str) -> Vec<u8> {
        prop("Archetype", "SoftObjectProperty", &[], &[s(&format!("/Game/DI2/{asset}.{asset}")), vec![0; 4]].concat())
    }

    fn sample() -> Vec<u8> {
        let counted: Vec<Vec<u8>> = [("DA_InventoryTypes_Special_CashItem", 849497), ("DA_ItemArchetype_Ingredients_MetalParts", 71), ("DA_ItemArchetype_ExoticMaterials_BlastGland", 53), ("DA_AmmoArchetype_PistolAmmo", 20), ("DA_RecipeArchetype_Medikit", 1)]
            .iter()
            .map(|(a, n)| [own(a), whole("Count", *n)].concat())
            .collect();
        let how = [prop("RequiredRarity", "EnumProperty", &s("EItemRarity"), &s("EItemRarity::Rare")), whole("RequiredLevel", 12), s("None")].concat();
        let axe = [own("DA_MeleeWeaponArchetype_EXP1_NamedAxe"), prop("ProceduralGenerationContext", "StructProperty", &[s("Context"), vec![0; 16]].concat(), &how)].concat();
        let person = [PROGRESS, &whole("XPValue", 1500), &s("None"), INVENTORY, &list("InstancedItems", &[axe]), &list("ArchetypeItems", &counted), &s("None")].concat();
        // Two pieces, only one of which an edit touches.
        let filler = vec![7; PIECE];
        let d = [2u32.to_le_bytes().to_vec(), s("Options"), (filler.len() as u32).to_le_bytes().to_vec(), filler, s("D532"), (person.len() as u32).to_le_bytes().to_vec(), person].concat();
        let mut out = [&[0x86, 2, 0x10, 0, 10, 0, 3, 0], MARK].concat();
        for piece in d.chunks(PIECE) {
            let z = zstd::bulk::compress(piece, 1).unwrap();
            out.extend([&(z.len() as u32).to_le_bytes()[..], &(piece.len() as u32).to_le_bytes(), &z].concat());
        }
        [&out[..], END, &super::super::mgsv::city64(&d).to_le_bytes()].concat()
    }

    #[test]
    fn a_character_is_edited() {
        let file = sample();
        let mut t = parse(&file).unwrap();
        assert_eq!(
            *t.view,
            json!({"Characters": {"1": {"Experience": 1500, "Money": 849497}}, "Materials": {"Metal Parts": 71}, "Zombie parts": {"Blast Gland": 53}, "Ammunition": {"Pistol": 20},
                "Weapons": {"01": {"Name": "Named Axe", "Rarity": "Rare", "Level": 12}}})
        );
        assert_eq!(t.to_bytes().unwrap(), file);
        assert!(t.set("/Materials/Metal Parts", json!(100)).is_err());
        t.set("/Characters/1/Money", json!(5_000_000)).unwrap();
        t.set("/Weapons/01/Level", json!(30)).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(*parse(&new).unwrap().view, *t.view);
        let first = HEAD + 8 + u32_at(&file, HEAD).unwrap() as usize;
        assert_eq!(new[..first], file[..first]);
    }

    #[test]
    fn a_damaged_save_is_refused() {
        let file = sample();
        for end in [0, 20, HEAD + 4, file.len() - 12, file.len() - 1] {
            assert!(parse(&file[..end]).is_err());
        }
        let mut wrong = file.clone();
        *wrong.last_mut().unwrap() ^= 1;
        assert!(parse(&wrong).is_err());
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
