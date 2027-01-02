//! The Outer Worlds saves (`SaveGame.dat`): named files, all inside one zlib stream that is
//! unpacked before this reader sees the save. `Player.dat` has the character and the inventory, `Factions.dat` the reputations. Counts are changed where
//! they stand, so no size or offset inside the save moves.

use super::bytes::size_at;
use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::spaced;
use crate::tree::TreeDoc;

pub const KIND: &str = "The Outer Worlds save";
const HEAD: &[u8] = b"\x05\0\0\0SGDF\0\x01\0\0\0";
/// The layout of the first release, and of Spacer's Choice Edition.
const LAYOUTS: [[u8; 2]; 2] = [[9, 0], [10, 0]];
/// How a component starts: its tag, version, instance, class and size.
const COMPONENT: &[u8] = b"\x05\0\0\0CSHF\0";
const COMPONENT_HEAD: usize = 25;

/// Factions the game shows a reputation for.
const FACTIONS: [(&str, &str); 8] = [
    ("Anarchists_C", "Iconoclasts"),
    ("Deserters_C", "Deserters"),
    ("EmeraldVale_C", "Edgewater"),
    ("Groundbreaker_C", "Groundbreaker"),
    ("MSI_C", "MSI"),
    ("Roseway_C", "Roseway"),
    ("Syndicate_C", "Sublight"),
    ("TheBoard_C", "The Board"),
];

fn u64_at(d: &[u8], at: usize) -> Option<usize> {
    u64::from_le_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?).try_into().ok()
}

/// A string with its length in front, and where it ends.
fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = (at + 4).checked_add(size_at(d, at)?)?;
    let s = d.get(at + 4..end)?.strip_suffix(b"\0")?;
    Some((std::str::from_utf8(s).ok()?, end))
}

/// The save once the zlib layer around it is off.
pub fn looks(d: &[u8]) -> bool {
    d.starts_with(HEAD) && LAYOUTS.iter().any(|v| d[HEAD.len()..].starts_with(v))
}

/// Where the file `name` stands in the save, if there is exactly one that starts with `tag`.
fn part(d: &[u8], name: &str, tag: &[u8; 4]) -> Option<std::ops::Range<usize>> {
    let key = [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), b"\0"].concat();
    let mut found = None;
    for at in memchr::memmem::find_iter(d, &key) {
        let start = at + key.len() + 4;
        if d.get(start..start + 8) == Some(&[b"\x05\0\0\0", &tag[..]].concat()[..]) {
            let end = start.checked_add(size_at(d, start - 4)?).filter(|&e| e <= d.len())?;
            if found.replace(start..end).is_some() {
                return None;
            }
        }
    }
    found
}

/// The class names a `Player.dat` refers to by number, and where they start.
fn classes(p: &[u8]) -> Option<(Vec<&str>, usize)> {
    let start = u64_at(p, 15)?;
    let (count, mut at) = (size_at(p, start)?, start + 4);
    let mut names = Vec::new();
    for _ in 0..count {
        let (name, next) = text(p, at)?;
        names.push(name);
        at = next;
    }
    // The next table follows at once.
    (at == u64_at(p, 23)?).then_some((names, start))
}

/// The body of the component of the class ending in `class`.
fn component(p: &[u8], names: &[&str], end: usize, class: &str) -> Option<std::ops::Range<usize>> {
    memchr::memmem::find_iter(&p[..end], COMPONENT).find_map(|at| {
        names.get(size_at(p, at + 17)?).filter(|n| n.ends_with(class))?;
        let body = at + COMPONENT_HEAD;
        let stop = body.checked_add(size_at(p, at + 21)?).filter(|&e| e <= end)?;
        Some(body..stop)
    })
}

/// The group and name an item is listed under. Quest items, weapons, armour and disguises are
/// left out: each is a thing of its own, not a count.
fn item_name(class: &str) -> Option<(&'static str, String)> {
    let (folder, id) = class.rsplit_once('/')?;
    let id = id.split('.').next()?;
    let id = id.strip_prefix("XFH_").unwrap_or(id);
    // The one shorthand that reads badly once spaced out.
    let id = &*id.replace("STACost", "StaminaCost");
    let known = match id {
        "Bit_Cartridge" => Some(("Character", "Bits")),
        "Light_Standard_Ammo" => Some(("Ammo and parts", "Light Ammo")),
        "Heavy_Standard_Ammo" => Some(("Ammo and parts", "Heavy Ammo")),
        "ECell_Standard_Ammo" => Some(("Ammo and parts", "Energy Cells")),
        "WeaponPart" => Some(("Ammo and parts", "Weapon Parts")),
        "ArmorPart" => Some(("Ammo and parts", "Armor Parts")),
        "ElectromagneticLockpick" => Some(("Ammo and parts", "Mag-Picks")),
        "Bypass_Kit" => Some(("Ammo and parts", "Bypass Shunts")),
        _ => None,
    };
    if let Some((group, name)) = known {
        return Some((group, name.to_string()));
    }
    let after = |n: usize| id.splitn(n + 1, '_').nth(n).map(spaced);
    if folder.contains("/Consumable/") && !folder.contains("/Disguise") {
        // Drug_SC_Adreno; a few have no maker: Food_RaptidonMeat.
        return Some(("Consumables", after(2).or_else(|| after(1))?));
    }
    if folder.contains("/Item/Mods/") {
        return Some(("Mods", after(1)?));
    }
    folder.ends_with("/Item/Junk").then(|| after(1)).flatten().map(|n| ("Junk", n))
}

/// The counted items of the bag: group, name and where the count stands.
fn bag(p: &[u8], names: &[&str], end: usize) -> Option<Vec<(&'static str, String, usize)>> {
    let body = component(p, names, end, ".PlayerInventoryComponent")?;
    let (count, mut at) = (size_at(p, body.start + 3)?, body.start + 7);
    let mut items: Vec<(&'static str, String, usize)> = Vec::new();
    let mut seen = std::collections::HashMap::new();
    for _ in 0..count {
        // Each item starts with where it ends, and closes with its count and a flag.
        let next = u64_at(p, at).filter(|&n| n >= at + 40 && n <= body.end)?;
        let class = names.get(size_at(p, at + 16)?)?;
        if let Some((group, name)) = item_name(class) {
            let n = seen.entry((group, name.clone())).or_insert(0u32);
            *n += 1;
            let label = if *n == 1 { name } else { format!("{name} ({n})") };
            items.push((group, label, next - 8));
        }
        at = next;
    }
    Some(items)
}

/// Where the unspent skill points stand, after the perks, flaws, attributes and skills.
fn skill_points(p: &[u8], info: std::ops::Range<usize>) -> Option<usize> {
    let d = &p[..info.end];
    let list = |at: usize, size: usize| (at + 4).checked_add(size_at(d, at)?.checked_mul(size)?).filter(|&e| e <= d.len());
    let perks = list(info.start + 11, 4)?;
    let flaws = list(perks + 19, 4)?;
    let attributes = list(flaws + 1, 2)?;
    // Two short lists, then what gear and effects add to the 18 skills, then the skills.
    let looks = list(attributes + 1, 1)?;
    let start = (looks..looks + 64).find(|&a| d.get(a) == Some(&18) && d.get(a + 1..a + 73).is_some_and(|z| z.iter().all(|&b| b == 0)))?;
    let skills = start + 73;
    (d.get(skills) == Some(&18) && size_at(d, skills + 73)? == 1 && d.get(skills + 77) == Some(&0)).then_some(skills + 78)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = || "This The Outer Worlds save is laid out in a way this editor does not know.".to_string();
    let player = part(d, "Player.dat", b"PSHF").ok_or_else(bad)?;
    let (p, base) = (&d[player.clone()], player.start);
    let (names, end) = classes(p).ok_or_else(bad)?;
    let info = component(p, &names, end, ".PlayerInfoComponent").ok_or_else(bad)?;
    let mut items = bag(p, &names, end).ok_or_else(bad)?;

    let mut b = Builder::new(d);
    b.info(&["Character", "Level"], size_at(p, info.start + 3).ok_or_else(bad)? as u64);
    if let Some(at) = skill_points(p, info) {
        b.ranged(&["Character", "Skill points"], base + at, Kind::I32, 0, OPEN);
    }
    items.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    for (group, name, at) in &items {
        let most = if *name == "Bits" { 999_999 } else { 99_999 };
        b.ranged(&[group, name], base + at, Kind::I32, 1, most);
    }
    if let Some(f) = part(d, "Factions.dat", b"FMHF") {
        let count = size_at(d, f.start + 16).ok_or_else(bad)?;
        let mut at = f.start + 20;
        for _ in 0..count {
            let (id, body) = text(&d[..f.end], at).ok_or_else(bad)?;
            at = body + 25;
            // Only factions the character has met have a standing to show.
            let met = size_at(&d[..f.end], body + 9).ok_or_else(bad)? != 0;
            if let Some((_, name)) = FACTIONS.iter().find(|x| x.0 == id && met) {
                b.ranged(&["Reputation", name, "Liked"], body + 1, Kind::I32, 0, 200);
                b.ranged(&["Reputation", name, "Disliked"], body + 5, Kind::I32, 0, 200);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn list(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn put_component(p: &mut Vec<u8>, class: u32, body: &[u8]) {
        p.extend(COMPONENT);
        p.extend(list(&[1, 1, class, body.len() as u32]));
        p.extend(body);
    }

    fn file(name: &str, body: &[u8]) -> Vec<u8> {
        [string(name), (body.len() as u32).to_le_bytes().to_vec(), body.to_vec()].concat()
    }

    fn sample() -> Vec<u8> {
        let mut p = b"\x05\0\0\0PSHF\0\x01\0\0\0\x09\0".to_vec();
        p.extend([0; 16]);
        // Level, perks, experience, flaws, attributes, two short lists, skills, points.
        let mut info = vec![1, 2, 6];
        info.extend(list(&[12, 0, 2, 9, 9]));
        info.extend([1, 255, 255, 255, 255, 1, 0, 0, 0, 0, 0x11]);
        info.extend(list(&[500, 0, 1, 9]));
        info.push(2);
        info.extend(list(&[2]));
        info.extend([0, 2, 1, 5, 2]);
        info.extend(list(&[3]));
        info.extend([1, 2, 3, 2, 0, 0, 0, 1, 4]);
        info.extend([9, 0, 0, 0, 0]);
        info.push(18);
        info.extend([0; 72]);
        info.push(18);
        info.extend(list(&[20; 18]));
        info.extend(list(&[1]));
        info.push(0);
        info.extend(list(&[10, 0]));
        put_component(&mut p, 0, &info);
        let mut inv = vec![1, 2, 5];
        inv.extend(list(&[3]));
        let start = p.len() + COMPONENT_HEAD;
        for (class, count) in [(2u32, 1234u32), (3, 40), (4, 1)] {
            let next = (start + inv.len() + 71) as u64;
            inv.extend(next.to_le_bytes());
            inv.extend(list(&[1, 1, class]));
            inv.extend([0; 43]);
            inv.extend(list(&[count, 1]));
        }
        put_component(&mut p, 1, &inv);
        let names = [
            "/Script/Indiana.PlayerInfoComponent",
            "/Script/Indiana.PlayerInventoryComponent",
            "/Game/Blueprints/Item/Currency/Bit_Cartridge.Bit_Cartridge_C",
            "/Game/Blueprints/Item/Consumable/Drug/Drug_SC_PepPills.Drug_SC_PepPills_C",
            "/Game/Blueprints/Item/QuestItem/SmugglerID.SmugglerID_C",
        ];
        let table = p.len() as u64;
        p.extend(list(&[names.len() as u32]));
        names.iter().for_each(|n| p.extend(string(n)));
        let after = p.len() as u64;
        p[15..23].copy_from_slice(&table.to_le_bytes());
        p[23..31].copy_from_slice(&after.to_le_bytes());
        p.extend(list(&[0]));
        let mut f = b"\x05\0\0\0FMHF\0\x01\0\0\0\x09\0\x01".to_vec();
        f.extend(list(&[2]));
        for (name, met) in [("MSI_C", 1), ("TheBoard_C", 0)] {
            f.extend(string(name));
            f.push(3);
            f.extend(list(&[75, 5, met, 1, 0, 0]));
        }
        [HEAD.to_vec(), LAYOUTS[0].to_vec(), file("Player.dat", &p), file("Factions.dat", &f)].concat()
    }

    #[test]
    fn counts_and_standing_are_changed_in_place() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Character/Level").unwrap(), 12);
        assert_eq!(doc.view.pointer("/Character/Skill points").unwrap(), 10);
        assert_eq!(doc.view.pointer("/Consumables/Pep Pills").unwrap(), 40);
        assert!(doc.view.pointer("/Reputation/The Board").is_none());
        doc.set("/Character/Bits", 50_000.into()).unwrap();
        doc.set("/Character/Skill points", 100.into()).unwrap();
        doc.set("/Reputation/MSI/Liked", 200.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view, doc.view);
        assert_eq!(again.view.pointer("/Character/Bits").unwrap(), 50_000);
    }

    #[test]
    fn item_names() {
        let name = |c: &str| item_name(c).map(|(g, n)| format!("{g}: {n}"));
        assert_eq!(name("/Game/Blueprints/Item/Consumable/Food/Food_RaptidonMeat.Food_RaptidonMeat_C").unwrap(), "Consumables: Raptidon Meat");
        assert_eq!(name("/Game/Blueprints/Item/Mods/Ranged/RangedMod_Sight_Range.RangedMod_Sight_Range_C").unwrap(), "Mods: Sight Range");
        assert!(name("/Game/Blueprints/Item/Consumable/Disguise/HumanDisguise/DIS_Board_T1.DIS_Board_T1_C").is_none());
        assert!(name("/Game/Blueprints/Item/QuestItem/SmugglerID.SmugglerID_C").is_none());
    }

    #[test]
    fn damaged_saves_never_crash() {
        let inner = sample();
        for cut in 0..inner.len() {
            let _ = parse(&inner[..cut]);
            let mut d = inner.clone();
            d[cut] ^= 0xFF;
            let _ = parse(&d);
        }
    }

    /// Checks real saves: `OUTER_WORLDS_SAVES` is a list of files, one per line.
    #[test]
    #[ignore]
    fn real_saves() {
        let Ok(list) = std::env::var("OUTER_WORLDS_SAVES") else { return };
        for path in list.lines() {
            let mut d = Vec::new();
            std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(&std::fs::read(path).unwrap()[..]), &mut d).unwrap();
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            println!("{}", doc.view);
            assert_eq!(doc.to_bytes().unwrap(), d, "{path}");
            doc.set("/Character/Bits", 4321.into()).unwrap();
            assert_eq!(parse(&doc.to_bytes().unwrap()).unwrap().view, doc.view);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }

    #[test]
    fn both_layouts_are_known() {
        for v in LAYOUTS {
            assert!(looks(&[HEAD, &v[..]].concat()));
        }
        assert!(!looks(&[HEAD, &[11, 0][..]].concat()));
    }
}
