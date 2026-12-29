//! Remnant II: `profile.sav` (every character) and `save_N.sav` (a character's worlds), as they
//! are after unpacking (see `uepack`). The objects are laid out as in Remnant: From the Ashes, but
//! a file has no eight bytes of checksum and size here while its offsets still count them. A world
//! is cut into containers, one for each map or rolled campaign, and each of their actors is an
//! archive again. Layout as in lib.remnant2.saves (AndrewSav, MIT).

use super::{add, apostrophe, get, items, nested_at, offset, part, short, spaced, text, u32_at, Archive, Object, Prop};
use crate::fmt::fields::{Builder, Checksum, Kind};
use crate::tree::{Rules, TreeDoc};
use serde_json::{Map, Value};
use std::sync::Arc;

pub const PROFILE: &str = "Remnant II characters";
pub const WORLD: &str = "Remnant II world";

const PROFILE_CLASS: &str = "/Game/_Core/Blueprints/Base/BP_RemnantSaveGameProfile";
const WORLD_CLASS: &str = "/Game/_Core/Blueprints/Base/BP_RemnantSaveGame";

/// The checksum and the size that were taken off.
const CUT: isize = -8;
/// The place, turn and size of an actor.
const TRANSFORM: usize = 80;

/// The class a save is made from, and where its offsets start.
fn class(d: &[u8]) -> Option<(String, usize)> {
    let (path, next) = text(d, 16)?;
    let (_, at) = text(d, next)?;
    (path == PROFILE_CLASS || path == WORLD_CLASS).then_some((path, at))
}

pub fn looks(d: &[u8]) -> bool {
    class(d).is_some()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (class, at) = class(d).ok_or("not a Remnant II save")?;
    let made = if class == PROFILE_CLASS { profile(d, at) } else { world(d, at) };
    made.ok_or_else(|| "this save could not be read".into())
}

fn whole<T>(d: &[u8], at: usize, then: impl FnOnce(&Archive, &[Object]) -> Option<T>) -> Option<T> {
    let a = Archive::new(d, at, CUT, Some("Save"))?;
    let objects = a.objects(at + 20, offset(d, at + 12, CUT)?)?;
    then(&a, &objects)
}

/// Where the data of a property holding packed objects starts, and where it ends.
fn blob(list: &[Prop], name: &str) -> Option<(usize, usize)> {
    get(list, name, "StructProperty").filter(|p| p.of == "PersistenceBlob").map(|p| (p.at + 4, p.end))
}

// ---- Characters ----

const MOST_TRAIT: i64 = 10;
/// What the traits of one character can take together.
const MOST_POINTS: i64 = 65;
const MOST_MUTATOR: i64 = 10;
const MOST_FRAGMENT: i64 = 31;
/// What a public save holds at most.
const MOST_CONSUMABLE: i64 = 213;
const MATERIALS: [(&str, &str, i64); 14] = [
    ("Material_Scraps", "Scrap", 383_500),
    ("Material_RelicDust", "Relic Dust", 2006),
    ("Material_LumeniteCrystal", "Lumenite Crystal", 999),
    ("Material_LumeniteCorrupted", "Corrupted Lumenite Crystal", 999),
    ("Material_CorruptedShard", "Corrupted Shard", 10),
    ("Material_Simulacrum", "Simulacrum", 999),
    ("Material_Iron", "Iron", 999),
    ("Material_ForgedIron", "Forged Iron", 999),
    ("Material_GalvanizedIron", "Galvanized Iron", 999),
    ("Material_HardenedIron", "Hardened Iron", 999),
    ("Material_AlienAlloy", "Alien Alloy", 999),
    ("Material_MythrilAlloy", "Mythril Alloy", 999),
    ("Material_AncientAlloy", "Ancient Alloy", 999),
    ("Material_BloodMoonEssence", "Blood Moon Essence", 999),
];
/// Names the ids write in another way.
const NAMES: [(&str, &str); 14] = [
    ("Consumable_BloodRoot", "Bloodroot"),
    ("Consumable_Spice", "Liquid Spice"),
    ("Consumable_AmmoBox", "Ammo Box"),
    ("Consumable_GulSerum", "Gul Serum"),
    ("Weapon_LeverAction_Rusty", "Rusty Lever Action"),
    ("Weapon_Repeater_Rusty", "Rusty Repeater"),
    ("Weapon_LMG", "XMG57 \"Bonesaw\""),
    ("Weapon_SMG", "Submachine Gun"),
    ("Weapon_HerosSword", "Hero's Sword"),
    ("Weapon_WorldsEdge", "World's Edge"),
    ("Weapon_AssassinsDagger", "Assassin's Dagger"),
    ("Weapon_CoachGun", "Coach Gun"),
    ("Weapon_TalRatha_Hammer", "Gas Giant"),
    ("Trait_Barkskin", "Barkskin"),
];

fn named(id: &str, prefix: &str) -> String {
    match NAMES.iter().find(|n| n.0 == id) {
        Some((_, name)) => name.to_string(),
        None => apostrophe(spaced(id.strip_prefix(prefix).unwrap_or(id))),
    }
}

/// The highest level of a weapon: 10 for those made from a boss, 20 for the others.
fn most_weapon(path: &str, id: &str, now: i64) -> i64 {
    let special = path.contains("/Special/") && !["Weapon_HuntressSpear", "Weapon_LabyrinthStaff"].contains(&id);
    if now <= 10 && (special || id == "Weapon_AssassinsDagger") { 10 } else { 20 }
}

/// The traits of a character can't cost more than the points earned.
#[derive(Debug)]
struct Points(Vec<(String, Vec<String>)>);

impl Points {
    fn spent(traits: &[String], view: &Value, but: Option<(&str, i64)>) -> i64 {
        traits.iter().map(|t| but.filter(|(p, _)| p == t).map_or_else(|| view.pointer(t).and_then(Value::as_i64).unwrap_or(0), |b| b.1)).sum()
    }
}

impl Rules for Points {
    /// Points are earned along with a trait that needs more of them.
    fn derived(&self, ptr: &str, view: &Value) -> Vec<(String, Value)> {
        let n = |p: &str| view.pointer(p).and_then(Value::as_i64).unwrap_or(0);
        self.0.iter().filter(|(_, t)| t.iter().any(|t| t == ptr)).map(|(p, t)| (p, Self::spent(t, view, None))).filter(|(p, spent)| *spent > n(p)).map(|(p, spent)| (p.clone(), spent.into())).collect()
    }

    fn check(&self, ptr: &str, v: &Value, view: &Value) -> Result<(), String> {
        let v = v.as_i64().unwrap_or(0);
        for (points, traits) in &self.0 {
            let spent = Self::spent(traits, view, None);
            if points == ptr && v < spent {
                return Err(format!("must be between {spent} and {}", spent.max(MOST_POINTS)));
            }
            let now = view.pointer(ptr).and_then(Value::as_i64).unwrap_or(0);
            if traits.iter().any(|t| t == ptr) && v > now && spent - now + v > MOST_POINTS {
                return Err(crate::i18n::trf("The traits of a character take {0} points at most. Lower another one first.", &[&MOST_POINTS]));
            }
        }
        Ok(())
    }
}

/// The class of a character in words, by a property of theirs.
fn archetype(d: &[u8], own: &[Prop], name: &str) -> Option<String> {
    let p = get(own, name, "SoftObjectProperty").or_else(|| get(own, name, "SoftClassPath")).or_else(|| get(own, name, "StructProperty"))?;
    let (path, _) = text(d, p.at)?;
    let id = short(&path).trim_start_matches("Archetype_").trim_end_matches("_UI");
    (!id.is_empty()).then(|| spaced(id))
}

fn profile(d: &[u8], at: usize) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    let mut points = vec![];
    whole(d, at, |outer, objects| {
        let all: Vec<_> = objects.iter().filter_map(|o| Some((&o.props, blob(&o.props, "CharacterData")?.0))).collect();
        let mut used = Map::new();
        for (i, (own, base)) in all.iter().enumerate() {
            let kinds: Vec<String> = ["Archetype", "SecondaryArchetype"].iter().filter_map(|n| archetype(d, own, n)).collect();
            let who = format!("{} {}", i + 1, kinds.join(", ")).trim().to_string();
            // With one character the lists need no word on whose the things are.
            let mine = |name: &str| if all.len() == 1 { name.to_string() } else { format!("{}: {name}", i + 1) };
            nested_at(d, *base, 8, |a, objects| {
                let me = objects.first()?;
                if let Some((_, power)) = outer.int(own, "PowerLevel") {
                    b.info(&["Characters", &who, "Power level"], power);
                }
                if let Some((_, xp)) = part(me, "Progression").and_then(|p| a.int(p, "Experience")) {
                    b.info(&["Characters", &who, "Experience"], xp);
                }
                let mut spent = vec![];
                let bag = part(me, "Traits");
                for row in bag.and_then(|t| a.rows(get(t, "Traits", "ArrayProperty")?)).unwrap_or_default() {
                    let (Some((_, path)), Some((at, level))) = (a.class(&row, "TraitBP"), a.int(&row, "Level")) else { continue };
                    let id = short(path);
                    if let Some(kind) = id.strip_prefix("Archetype_") {
                        b.ranged(&["Archetype levels", &add(&mut used, &mine(&spaced(kind)))], at, Kind::I32, level.min(1), MOST_TRAIT);
                    } else if id.starts_with("Trait_") {
                        let key = add(&mut used, &mine(&named(id, "Trait_")));
                        b.ranged(&["Traits", &key], at, Kind::I32, 0, MOST_TRAIT);
                        spent.push(format!("/Traits/{}", crate::tree::esc(&key)));
                    }
                }
                if let Some((at, earned)) = bag.and_then(|t| a.int(t, "TraitPoints")) {
                    let path = ["Characters", who.as_str(), "Trait points"];
                    b.ranged(&path, at, Kind::I32, 0, MOST_POINTS);
                    for name in ["TraitRank", "LastSavedTraitPoints"] {
                        if let Some((copy, _)) = outer.int(own, name).filter(|c| c.1 == earned) {
                            b.mirror(&path, copy);
                        }
                    }
                    points.push((format!("/Characters/{}/Trait points", crate::tree::esc(&who)), spent));
                }
                for (path, values) in items(a, objects)? {
                    let id = short(path);
                    let mut put = |group: &str, name: &str, at: usize, lo: i64, hi: i64| b.ranged(&[group, &add(&mut used, &mine(name))], at, Kind::I32, lo, hi);
                    if let Some((at, now)) = a.int(values, "Quantity") {
                        if let Some((_, name, most)) = MATERIALS.iter().find(|m| m.0 == id) {
                            put("Materials", name, at, now.min(1), *most);
                        } else if id.starts_with("Consumable_") {
                            put("Consumables", &named(id, "Consumable_"), at, now.min(1), MOST_CONSUMABLE);
                        }
                    }
                    let Some((at, now)) = a.int(values, "Level").filter(|_| id != "Weapon_Fist") else { continue };
                    if id.starts_with("Weapon_") {
                        put("Weapons", &named(id, "Weapon_"), at, now.min(0), most_weapon(path, id, now));
                    } else if id.starts_with("MetaGem_") {
                        put("Mutators", &named(id, "MetaGem_"), at, now.min(1), MOST_MUTATOR);
                    } else if id.starts_with("RelicFragment_") {
                        put("Relic fragments", &named(id, "RelicFragment_"), at, now.min(1), MOST_FRAGMENT);
                    }
                }
                Some(())
            })?;
        }
        Some(())
    })?;
    let mut doc = b.finish(PROFILE, Checksum::None);
    doc.rule(Arc::new(Points(points)));
    Some(doc)
}

// ---- Worlds ----

const DIFFICULTIES: [&str; 4] = ["Survivor", "Veteran", "Nightmare", "Apocalypse"];
const WORLDS: [(&str, &str); 6] = [
    ("World_Fae", "Losomn"),
    ("World_Jungle", "Yaesha"),
    ("World_Nerud", "N'Erud"),
    ("World_Labyrinth", "The Labyrinth"),
    ("World_RootEarth", "Root Earth"),
    ("Campaign_Main", "Root Earth"),
];

/// An actor of a container: where its archive starts counting, where that is, and its class.
struct Actor {
    base: usize,
    head: usize,
    path: String,
    name: String,
}

/// The actors of the container at `base`. Those placed by the map itself have no class.
fn actors(d: &[u8], base: usize, end: usize) -> Option<Vec<Actor>> {
    let d = d.get(..end)?;
    let place = |at: usize| u32_at(d, at)?.checked_add(base).filter(|&p| p < end);
    let (mut p, mut made) = (place(base + 4)?, place(base + 8)?);
    let n = u32_at(d, p)?;
    p += 4;
    let mut found = std::collections::HashMap::new();
    for _ in 0..n {
        let (id, from) = (d.get(p..p + 8)?, u32_at(d, p + 8)?.checked_add(base)?);
        found.insert(id, from);
        p += 16;
    }
    let n = u32_at(d, made)?;
    made += 4;
    let mut out = vec![];
    for _ in 0..n {
        let id = d.get(made..made + 8)?;
        let (path, next) = text(d, made + 8 + TRANSFORM)?;
        let (name, next) = text(d, next)?;
        made = next;
        let Some(&from) = found.get(id) else { continue };
        let head = if u32_at(d, from)? == 0 { 4 } else { 4 + TRANSFORM };
        out.push(Actor { base: from, head, path, name });
    }
    Some(out)
}

/// What an actor stands for in an area, from its class: "Quest_Event_Ring_SoulLink_C" is the ring
/// "Soul Link".
enum Find {
    Place(String),
    Item(String),
}

fn find(class: &str) -> Option<Find> {
    let id = class.strip_suffix("_C").unwrap_or(class);
    let id = id.strip_prefix("Quest_").unwrap_or(id);
    let id = id.strip_suffix("_V2").unwrap_or(id);
    if let Some(rest) = id.strip_prefix("Event_") {
        let lower = rest.to_lowercase();
        return if lower.starts_with("traitbook") {
            Some(Find::Item("Trait book".into()))
        } else if lower.contains("simulacrum") {
            Some(Find::Item("Simulacrum".into()))
        } else if let Some(name) = ["Ring_", "Amulet_"].iter().find_map(|p| rest.strip_prefix(p)) {
            (name.parse::<u32>().is_err()).then(|| Find::Item(spaced(name)))
        } else {
            Some(Find::Place(spaced(&rest.replace("Bloodmoon", "Blood Moon"))))
        };
    }
    let rest = ["SideD_", "Miniboss_", "Boss_", "OverworldPOI_"].iter().find_map(|p| id.strip_prefix(p))?;
    Some(Find::Place(spaced(rest)))
}

fn world(d: &[u8], at: usize) -> Option<TreeDoc> {
    let mut b = Builder::new(d);
    whole(d, at, |a, objects| {
        let root = &objects.first()?.props;
        if let Some(t) = super::play_time(a, root) {
            b.info(&["Overview", "Play time"], t);
        }
        let last = a.int(root, "LastActiveRootSlot").map(|s| s.1);
        let scale = a.int(root, "DifficultyScalar");
        let mut boxes = vec![];
        for o in objects {
            let (Some(key), Some((base, end))) = (get(&o.props, "Key", "NameProperty").and_then(|p| a.name(p.at)), blob(&o.props, "Blob")) else { continue };
            boxes.push((key.0.to_string(), actors(d, base, end)?));
        }
        // The campaign and the adventure, each with the number of its container.
        let mut runs = vec![];
        for actor in boxes.iter().filter(|(k, _)| k.starts_with("/Game/Maps/Main.")).flat_map(|b| &b.1) {
            let (title, kind) = match actor.name.strip_prefix("Quest_").and_then(|n| n.strip_suffix("_C")) {
                Some("Campaign_Main") => ("Campaign", None),
                Some(n) if n.starts_with("AdventureMode_") => ("Adventure", world_of(&actor.path)),
                _ => continue,
            };
            nested_at(d, actor.base, actor.head, |a, objects| {
                let own = &objects.first()?.props;
                let (_, id) = a.int(own, "ID")?;
                if let Some((at, now)) = a.int(own, "Difficulty") {
                    let path = [title, "Difficulty"];
                    let options: Vec<(String, u64)> = DIFFICULTIES.iter().zip(1..).map(|(n, i)| (n.to_string(), i)).collect();
                    b.pick(&path, at, Kind::I32, &options);
                    // The one played last also stands at the top of the file.
                    if let Some((copy, _)) = scale.filter(|s| s.1 == now && last == a.int(own, "SlotID").map(|s| s.1)) {
                        b.mirror(&path, copy);
                    }
                }
                if let Some(world) = kind {
                    b.info(&[title, "World"], world);
                }
                runs.push((title, id));
                Some(())
            });
        }
        for (title, id) in runs {
            let start = format!("/Game/Quest_{id}_Container.");
            let Some((_, list)) = boxes.iter().find(|(k, _)| k.starts_with(&start)) else { continue };
            areas(d, list, &mut b, title);
        }
        Some(())
    })?;
    (!b.is_empty()).then(|| b.finish(WORLD, Checksum::None))
}

fn world_of(path: &str) -> Option<&'static str> {
    WORLDS.iter().find(|(id, _)| path.starts_with(&format!("/Game/{id}/"))).map(|(_, name)| *name)
}

/// What the areas hold that were rolled.
fn areas(d: &[u8], list: &[Actor], b: &mut Builder, title: &str) {
    struct Area {
        id: i64,
        quest: i64,
        label: String,
        world: Option<&'static str>,
        places: Vec<String>,
        items: Vec<String>,
    }
    let mut out: Vec<Area> = vec![];
    let mut rest = vec![];
    let mut worlds = std::collections::HashMap::new();
    for actor in list {
        nested_at(d, actor.base, actor.head, |a, objects| {
            let own = &objects.first()?.props;
            let id = a.int(own, "ID").map(|i| i.1);
            if actor.name == "ZoneActor" {
                let label = get(own, "Label", "TextProperty").and_then(|p| label(d, p))?;
                let quest = a.int(own, "QuestID").map_or(0, |q| q.1);
                out.push(Area { id: id?, quest, label, world: None, places: vec![], items: vec![] });
            } else {
                if let (Some(id), Some(world)) = (id, world_of(&actor.path)) {
                    worlds.insert(id, world);
                }
                rest.push((a.int(own, "ZoneID")?.1, world_of(&actor.path), find(&actor.name)));
            }
            Some(())
        });
    }
    for (zone, world, found) in rest {
        let Some(area) = out.iter_mut().find(|a| a.id == zone) else { continue };
        area.world = area.world.or(world);
        let (list, name) = match found {
            Some(Find::Place(n)) => (&mut area.places, n),
            Some(Find::Item(n)) => (&mut area.items, n),
            None => continue,
        };
        if !list.contains(&name) && name != area.label {
            list.push(name);
        }
    }
    out.sort_by_key(|a| (a.quest, a.id));
    let (places, items) = (format!("{title} places"), format!("{title} items"));
    let mut used = Map::new();
    for area in out {
        let world = area.world.or_else(|| worlds.get(&area.quest).copied()).unwrap_or_default();
        for (group, names) in [(&places, &area.places), (&items, &area.items)] {
            for name in names {
                // Trait books turn up in many areas, so their rows are numbered.
                let key = add(&mut used, name);
                b.info(&[group, &key, "Area"], area.label.as_str());
                b.info(&[group, &key, "World"], world);
            }
        }
    }
}

/// The words of a text property: flags, a kind, and for a translated one its two keys first.
fn label(d: &[u8], p: &Prop) -> Option<String> {
    let words = match d.get(p.at + 4)? {
        0 => text(d, text(d, text(d, p.at + 5)?.1)?.1)?.0,
        0xFF if u32_at(d, p.at + 5)? != 0 => text(d, p.at + 9)?.0,
        _ => return None,
    };
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{le, s, Made};
    use super::*;

    fn file(class: &str, made: Made, classes: &[&str]) -> Vec<u8> {
        let mut d = [&[7; 16][..], &s(class), &s("")].concat();
        d.extend(made.close(d.len() + 8, classes));
        d
    }

    fn packed(m: &mut Made, name: &str, inner: &[u8]) -> Vec<u8> {
        m.prop(name, "StructProperty", "PersistenceBlob", &[&le(inner.len())[..], inner].concat())
    }

    fn person(m: &mut Made, vigor: usize) -> Vec<Vec<u8>> {
        let mut i = Made::default();
        let classes = [
            "Me",
            "T/Trait_Vigor.Trait_Vigor_C",
            "T/Archetype_Medic.Archetype_Medic_C",
            "M/Material_Scraps.Material_Scraps_C",
            "W/Special/Weapon_Nightfall.Weapon_Nightfall_C",
            "W/Weapon_SMG.Weapon_SMG_C",
            "G/MetaGem_Harmonizer.MetaGem_Harmonizer_C",
            "T/Trait_Barkskin.Trait_Barkskin_C",
        ];
        let traits = [(1, vigor), (2, 7), (7, 9)].map(|(class, level)| vec![i.object("TraitBP", class), i.int("Level", level)]).to_vec();
        let traits = vec![i.rows("Traits", traits), i.int("TraitPoints", vigor + 9)];
        let items = (0..4).map(|n| vec![i.object("ItemBP", n + 3), i.object("InstanceData", n + 10)]).collect();
        let items = vec![i.rows("Items", items)];
        let xp = vec![i.int("Experience", 5000)];
        i.add(0, vec![], vec![("Traits", traits), ("Progression", xp), ("Inventory", items), ("GlobalVariables", vec![])]);
        for (id, name, n) in [(10, "Quantity", 700), (11, "Level", 4), (12, "Level", 15), (13, "Level", 2)] {
            let v = i.int(name, n);
            i.add(id, vec![v], vec![]);
        }
        let inner = [vec![0; 8], i.close(8, &classes)].concat();
        let kind = s("/Game/A/Archetype_Medic_UI.Archetype_Medic_UI_C");
        vec![m.int("PowerLevel", 12), m.int("TraitRank", vigor + 9), m.prop("Archetype", "SoftObjectProperty", "", &kind), packed(m, "CharacterData", &inner)]
    }

    fn profile_save(all: &[usize]) -> Vec<u8> {
        let mut m = Made::default();
        m.add(0, vec![], vec![]);
        for (n, vigor) in all.iter().enumerate() {
            let own = person(&mut m, *vigor);
            m.add(n + 1, own, vec![]);
        }
        file(PROFILE_CLASS, m, &["", "One", "Two"])
    }

    #[test]
    fn a_profile_keeps_trait_points_enough() {
        let d = profile_save(&[3]);
        let mut doc = parse(&d).unwrap();
        assert!(looks(&d));
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(at(&doc, "/Characters/1 Medic/Trait points"), 12);
        assert_eq!(at(&doc, "/Characters/1 Medic/Power level"), 12);
        assert_eq!(at(&doc, "/Archetype levels/Medic"), 7);
        assert_eq!(at(&doc, "/Materials/Scrap"), 700);
        assert_eq!(at(&doc, "/Mutators/Harmonizer"), 2);
        assert!(doc.set("/Weapons/Nightfall", 11.into()).is_err());
        assert!(doc.set("/Characters/1 Medic/Trait points", 11.into()).is_err());
        doc.set("/Weapons/Submachine Gun", 20.into()).unwrap();
        doc.set("/Traits/Vigor", 10.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(at(&again, "/Characters/1 Medic/Trait points"), 19);
        assert_eq!(at(&again, "/Weapons/Submachine Gun"), 20);
        let two = parse(&profile_save(&[1, 2])).unwrap();
        assert_eq!(at(&two, "/Traits/2: Vigor"), 2);
    }

    #[test]
    fn traits_together_stay_within_the_games_limit() {
        let traits: Vec<String> = (0..8).map(|n| format!("/t/{n}")).collect();
        let rule = Points(vec![("/p".into(), traits)]);
        let view = serde_json::json!({ "p": 61, "t": [10, 10, 10, 10, 10, 10, 1, 0] });
        assert!(rule.check("/t/6", &5.into(), &view).is_ok());
        assert!(rule.check("/t/6", &6.into(), &view).is_err());
        assert!(rule.check("/p", &60.into(), &view).is_err());
        assert!(rule.check("/p", &65.into(), &view).is_ok());
    }

    /// A container with actors, each a class, a name and its own values.
    fn container(list: Vec<(&str, &str, Made)>) -> Vec<u8> {
        let mut out = vec![0; 12];
        let (mut found, mut made) = (le(list.len()).to_vec(), le(list.len()).to_vec());
        for (n, (path, name, own)) in list.into_iter().enumerate() {
            let id = [le(n + 1), le(9)].concat();
            let own = [vec![0; 4], own.close(4, &["Actor"])].concat();
            found.extend([&id[..], &le(out.len()), &le(own.len())].concat());
            made.extend([&id[..], &[1; TRANSFORM], &s(path), &s(name)].concat());
            out.extend(own);
        }
        let at = out.len();
        out[4..8].copy_from_slice(&le(at));
        out[8..12].copy_from_slice(&le(at + found.len()));
        [out, found, made].concat()
    }

    fn actor(values: &[(&str, usize)], label: Option<&str>) -> Made {
        let mut m = Made::default();
        let mut props: Vec<_> = values.iter().map(|(name, n)| m.int(name, *n)).collect();
        if let Some(label) = label {
            let words = [&[0; 5][..], &s(""), &s("key"), &s(label)].concat();
            props.push(m.prop("Label", "TextProperty", "", &words));
        }
        m.add(0, props, vec![]);
        m
    }

    fn world_save() -> Vec<u8> {
        let main = container(vec![
            ("/Game/Campaign_Main/Quest_Campaign_Main.Quest_Campaign_Main_C", "Quest_Campaign_Main_C", actor(&[("ID", 4), ("SlotID", 0), ("Difficulty", 2)], None)),
            ("/Game/World_Jungle/Quest_AdventureMode_Jungle.Quest_AdventureMode_Jungle_C", "Quest_AdventureMode_Jungle_C", actor(&[("ID", 6), ("SlotID", 1), ("Difficulty", 1)], None)),
        ]);
        let run = container(vec![
            ("/Script/Zone", "ZoneActor", actor(&[("ID", 20), ("QuestID", 11)], Some("Shattered Gallery"))),
            ("/Game/World_Fae/Quest_Boss_Magister.Quest_Boss_Magister_C", "Quest_Boss_Magister_C", actor(&[("ID", 21), ("ZoneID", 20)], None)),
            ("/Game/World_Fae/Quest_Event_Ring_SoulLink.Quest_Event_Ring_SoulLink_C", "Quest_Event_Ring_SoulLink_C", actor(&[("ID", 22), ("ZoneID", 20)], None)),
        ]);
        let mut m = Made::default();
        let root = vec![m.prop("TimePlayed", "FloatProperty", "", &3723f32.to_le_bytes()), m.int("LastActiveRootSlot", 0), m.int("DifficultyScalar", 2)];
        m.add(0, root, vec![]);
        for (n, (key, inner)) in [("/Game/Maps/Main.Main:PersistentLevel", main), ("/Game/Quest_4_Container.Quest_Container:PersistentLevel", run)].iter().enumerate() {
            let key = m.name(key);
            let own = vec![m.prop("Key", "NameProperty", "", &key), packed(&mut m, "Blob", inner)];
            m.add(n + 1, own, vec![]);
        }
        file(WORLD_CLASS, m, &["", "Main", "Quest"])
    }

    #[test]
    fn a_world_shows_what_was_rolled() {
        let d = world_save();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let at = |doc: &TreeDoc, p: &str| doc.view.pointer(p).cloned().unwrap_or_default();
        assert_eq!(at(&doc, "/Overview/Play time"), "1:02");
        assert_eq!(at(&doc, "/Campaign/Difficulty"), "Veteran");
        assert_eq!(at(&doc, "/Adventure/World"), "Yaesha");
        assert_eq!(at(&doc, "/Campaign places/Magister"), serde_json::json!({ "Area": "Shattered Gallery", "World": "Losomn" }));
        assert_eq!(at(&doc, "/Campaign items/Soul Link/Area"), "Shattered Gallery");
        doc.set("/Campaign/Difficulty", "Apocalypse".into()).unwrap();
        doc.set("/Adventure/Difficulty", "Nightmare".into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        assert_eq!(at(&again, "/Campaign/Difficulty"), "Apocalypse");
        assert_eq!(at(&again, "/Adventure/Difficulty"), "Nightmare");
        // The campaign was played last, so its difficulty stands at the top as well.
        let changed: Vec<_> = (0..d.len()).filter(|&i| d[i] != out[i]).map(|i| out[i]).collect();
        assert_eq!(changed, [4, 4, 3]);
    }

    #[test]
    fn damaged_saves_never_crash() {
        for d in [profile_save(&[3]), world_save()] {
            for n in (0..d.len()).step_by(3) {
                let _ = parse(&d[..n]);
                let mut bad = d.clone();
                bad[n] ^= 0x5A;
                let _ = parse(&bad);
            }
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("profile_save", &profile_save(&[3, 5]), 30);
        crate::edit_fuzz::edits_hold("world_save", &world_save(), 30);
    }
}
