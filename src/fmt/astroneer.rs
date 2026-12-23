//! Astroneer saves (`*.savegame`, unpacked by `uepack`): research bytes, what the astroneer
//! carries, and every part-used stack and canister in the world.
//!
//! Inside the usual Unreal header the game writes its level itself: a table of names, then every
//! object with its class, its owner and its Unreal properties. A property's name and type are
//! numbers in the table. The astroneer you play is a second, smaller level at the end; saves from
//! before 2021 keep it with everything else. Research is inside a block of the game's own, found
//! by its properties. All edits keep the length. Layout from astroneer-viewer (GPL-3.0).

use super::fields::{read, Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use serde_json::Value;
use std::collections::HashMap;

pub const KIND: &str = "Astroneer save";
/// Parts in one resource, one tether and so on.
const ONE: u32 = 138_600;
/// Every schematic together costs well under this, and an old save's 32-bit float still holds
/// it exactly.
const MOST_BYTES: i64 = 9_999_999;
/// Stacks and canisters listed.
const MOST_LISTED: usize = 20_000;

/// Reads on and stops at the end of the data.
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn int(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn len(&mut self) -> Option<usize> {
        usize::try_from(self.int()?).ok()
    }

    /// A text with its length in front, negative for two bytes a letter.
    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.int()?;
        let bytes = if n < 0 { (n.unsigned_abs() as usize).checked_mul(2)? } else { n as usize };
        self.take(bytes)
    }
}

fn plain(b: &[u8]) -> &str {
    std::str::from_utf8(b.strip_suffix(&[0]).unwrap_or(b)).unwrap_or("")
}

/// One object of a level: its class, the object it belongs to, and where its properties are.
struct Object<'a> {
    class: &'a [u8],
    owner: i32,
    at: usize,
    end: usize,
}

struct Level<'a> {
    names: Vec<&'a [u8]>,
    /// The number of each name, counted from 1.
    ids: HashMap<&'a [u8], i32>,
    objects: Vec<Object<'a>>,
}

impl<'a> Level<'a> {
    fn read(r: &mut Reader<'a>) -> Option<Self> {
        r.int()?;
        let count = usize::try_from(i64::from_le_bytes(r.take(8)?.try_into().ok()?)).ok()?.saturating_sub(1);
        // A name takes at least its length.
        let mut names = Vec::with_capacity(count.min(r.d.len() / 4));
        for _ in 0..count {
            // The game's own stay far below this.
            names.push(Some(r.text()?).filter(|n| n.len() <= 512).unwrap_or_default());
        }
        let ids = names.iter().enumerate().map(|(i, n)| (n.strip_suffix(&[0]).unwrap_or(n), i as i32 + 1)).collect();
        let count = r.len()?;
        let mut objects = Vec::with_capacity(count.min(r.d.len() / 21));
        for _ in 0..count {
            let class = r.text()?;
            r.take(8)?;
            let flags = r.take(1)?[0];
            let owner = r.int()?;
            let size = r.len()?;
            let all = if flags & 4 > 0 { r.len()? } else { size };
            let at = r.at;
            r.take(size.max(all))?;
            objects.push(Object { class, owner, at, end: at + size });
        }
        let actors = r.len()?;
        for _ in 0..actors {
            r.int()?;
            for _ in 0..2 {
                let n = r.len()?;
                r.take(n.checked_mul(8)?)?;
            }
            r.take(40)?;
        }
        let roots = r.len()?;
        r.take(roots.checked_mul(4)?)?;
        r.int()?;
        Some(Level { names, ids, objects })
    }

    fn id(&self, name: &str) -> Option<i32> {
        self.ids.get(name.as_bytes()).copied()
    }

    fn name(&self, id: i32) -> &'a str {
        id.checked_sub(1).and_then(|i| usize::try_from(i).ok()).and_then(|i| self.names.get(i)).map_or("", |n| plain(n))
    }
}

/// The world and the astroneers kept after it.
fn levels(d: &[u8]) -> Option<Vec<Level<'_>>> {
    if !d.starts_with(b"GVAS") {
        return None;
    }
    let mut r = Reader { d, at: 22 };
    r.text()?;
    r.int()?;
    let parts = r.len()?;
    r.take(parts.checked_mul(20)?)?;
    if plain(r.text()?) != "AstroSave" {
        return None;
    }
    // No properties of its own.
    if plain(r.text()?) != "None" {
        return None;
    }
    r.take(8)?;
    let start = r.at;
    // Since 2021 the map's name comes first, later with a byte before and a number after it.
    let (mut r, world) = [(0, 0), (1, 0), (1, 1)].into_iter().find_map(|(map, more)| {
        let mut r = Reader { d, at: start };
        if map > 0 {
            r.take(more)?;
            plain(r.text()?).strip_prefix("/Game/")?;
            r.take(4 * more)?;
        }
        let world = Level::read(&mut r)?;
        Some((r, world))
    })?;
    let mut all = vec![world];
    let mut rest = || -> Option<()> {
        let players = r.len()?;
        r.take(players.checked_mul(16)?)?;
        for _ in 0..r.len()?.min(64) {
            all.push(Level::read(&mut r)?);
            r.take(8)?;
        }
        Some(())
    };
    rest();
    Some(all)
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && d.get(..4096.min(d.len())).is_some_and(|h| crate::fmt::find_bytes(h, b"AstroSave\0").is_some())
}

/// An object's properties: name, type, what the type says first, and the value's place.
struct Properties<'a, 'b> {
    level: &'b Level<'a>,
    r: Reader<'a>,
}

struct Property<'a> {
    name: &'a str,
    sort: &'a str,
    at: usize,
    size: usize,
}

impl<'a> Iterator for Properties<'a, '_> {
    type Item = Property<'a>;

    fn next(&mut self) -> Option<Property<'a>> {
        let (l, r) = (self.level, &mut self.r);
        let name = l.name(r.int()?);
        let sort = l.name(r.int()?);
        if name.is_empty() || !sort.ends_with("Property") {
            return None;
        }
        let size = r.len()?;
        r.int()?;
        r.take(match sort {
            "StructProperty" => 20,
            "BoolProperty" => 1,
            "ByteProperty" | "EnumProperty" | "ArrayProperty" | "SetProperty" => 4,
            "MapProperty" => 8,
            _ => 0,
        })?;
        if r.take(1)?[0] > 0 {
            r.take(16)?;
        }
        let at = r.at;
        r.take(size)?;
        Some(Property { name, sort, at, size })
    }
}

/// What an item is or holds: the last part of its class, without the game's own endings.
fn class_key(path: &str) -> &str {
    let last = path.rsplit('/').next().unwrap_or(path);
    let last = last.split('.').next().unwrap_or(last);
    last.strip_suffix("_IT").unwrap_or(last)
}

/// Where the game keeps ores, refined goods, alloys and gases.
fn is_material(path: &str) -> bool {
    ["Minables", "Intermediates", "Composites", "Gases"].iter().any(|f| path.contains(&format!("/Items/ItemTypes/{f}/"))) && !matches!(class_key(path), "Oxygen" | "LiquidCanister")
}

/// Names the game shows where they differ from its own files.
const NAMES: &[(&str, &str)] = &[
    ("Sediment", "Soil"),
    ("Fuel", "Hydrazine"),
    ("FuelStored", "Hydrazine"),
    ("NanoCarbonAlloy", "Nanocarbon Alloy"),
    ("AluminumAlloy", "Aluminum Alloy"),
    ("TitaniumAlloy", "Titanium Alloy"),
    ("GrapheneAlloy", "Graphene Alloy"),
    ("TungstenCarbide", "Tungsten Carbide"),
    ("ExplosivePowder", "Explosive Powder"),
    ("LiquidCanister", "Small Canister"),
    ("LiquidCanister_T2", "Medium Fluid & Soil Canister"),
    ("LiquidCanister_T3", "Large Fluid & Soil Canister"),
    ("MediumResourceCanister", "Medium Resource Canister"),
    ("LargeResourceCanister", "Large Resource Canister"),
    ("ExtraLargeResourceCanister", "Extra Large Resource Canister"),
    ("MediumGasCanister", "Medium Gas Canister"),
    ("LargeGasCanister", "Large Gas Canister"),
];

/// Packs that are used up one by one.
const PACKS: &[(&str, &str)] = &[
    ("TetherBundle", "Tethers"),
    ("ExtenderBundle", "Extenders"),
    ("Filter", "Oxygen Filters"),
    ("Power_Cells", "Power Cells"),
    ("ItemType_Glowstick_Bundle", "Glowsticks"),
];

fn listed(list: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    list.iter().find(|n| n.0 == key).map(|n| n.1)
}

/// The name of a material: the game's, or its class in words.
fn material_name(path: &str) -> String {
    let key = class_key(path);
    listed(NAMES, key).map_or_else(|| key.replace('_', " "), str::to_string)
}

/// A stack of a material, a canister with one inside, or a pack.
struct Item {
    name: String,
    /// What a canister holds.
    holds: Option<String>,
    material: bool,
    /// Where its amount is, and that amount in parts.
    at: usize,
    amount: i32,
    most: i64,
}

fn items(d: &[u8], l: &Level) -> Vec<Item> {
    let class = |o: &Object| plain(o.class).ends_with(".ItemComponent");
    let one = |o: &Object| {
        let (mut amount, mut most, mut sort, mut inside) = (None, None, None, None);
        for p in (Properties { level: l, r: Reader { d: &d[..o.end], at: o.at } }) {
            // A class is a negative number, then its name's.
            let class = || (p.sort == "ObjectProperty" && p.size == 8).then(|| Some((i32_at(d, p.at)?, i32_at(d, p.at + 4)?))).flatten().filter(|c| c.0 < 0).map(|c| l.name(c.1));
            match (p.name, p.sort) {
                ("Amount", "IntProperty") => amount = Some((p.at, i32_at(d, p.at)?)),
                ("Capacity", "FloatProperty") => most = i32_at(d, p.at).map(|n| f32::from_bits(n as u32)),
                ("ItemType", _) => sort = class(),
                ("storedSubItemType", _) => inside = class(),
                _ => {}
            }
        }
        let ((at, amount), sort) = (amount?, sort?);
        let most = most.filter(|m| (1.0..=10_000.0).contains(m) && m.fract() == 0.0)? as i64;
        if amount < 0 || i64::from(amount) > most * i64::from(ONE) {
            return None;
        }
        let key = class_key(sort);
        if is_material(sort) {
            return Some(Item { name: material_name(sort), holds: None, material: true, at, amount, most });
        }
        if let Some(pack) = listed(PACKS, key) {
            return Some(Item { name: pack.to_string(), holds: None, material: false, at, amount, most });
        }
        let holds = inside.filter(|i| is_material(i))?;
        Some(Item { name: listed(NAMES, key)?.to_string(), holds: Some(material_name(holds)), material: true, at, amount, most })
    };
    l.objects.iter().filter(|o| class(o)).filter_map(one).collect()
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The player's research: where the unspent bytes are and how they're kept, and how many
/// schematics are unlocked.
fn research(d: &[u8], l: &Level) -> Option<(usize, Kind, i32)> {
    let (bytes, total, unlocked) = (l.id("CurrentPointBalance")?, l.id("Points")?, l.id("UnlockedItemTypes")?);
    let sorts: Vec<(i32, i32, Kind)> = [("DoubleProperty", 8, Kind::F64Int), ("FloatProperty", 4, Kind::F32Int)].iter().filter_map(|&(n, size, k)| Some((l.id(n)?, size, k))).collect();
    let list = l.id("ArrayProperty");
    let mut best: Option<(f64, (usize, Kind, i32))> = None;
    for o in l.objects.iter().filter(|o| plain(o.class).ends_with(".ResearchProgressionComponentContainer")) {
        let (mut earned, mut known) = (0.0, 0);
        for at in o.at..o.end.saturating_sub(17) {
            let name = i32_at(d, at)?;
            if name != bytes && name != total && name != unlocked {
                continue;
            }
            let (sort, size, index) = (i32_at(d, at + 4)?, i32_at(d, at + 8)?, i32_at(d, at + 12)?);
            if index != 0 {
                continue;
            }
            if name == unlocked && Some(sort) == list {
                known = i32_at(d, at + 21).filter(|n| (0..100_000).contains(n)).unwrap_or(0);
                continue;
            }
            let Some(&(_, _, kind)) = sorts.iter().find(|s| s.0 == sort && s.1 == size) else { continue };
            // No extra number, then the value.
            if d.get(at + 16) != Some(&0) || at + 17 + size as usize > o.end {
                continue;
            }
            let value = read(d, at + 17, kind, false).and_then(|v| v.as_f64()).unwrap_or(-1.0);
            if name == total {
                earned = value;
            } else if (0.0..1e9).contains(&value) && best.as_ref().is_none_or(|b| earned > b.0) {
                // Every place for an astroneer has its own; the one that earned most is in use.
                best = Some((earned, (at + 17, kind, known)));
            }
        }
    }
    best.map(|b| b.1)
}

/// How many missions the save has in one of its lists.
fn missions(d: &[u8], l: &Level, list: &str) -> Option<i32> {
    let o = l.objects.iter().find(|o| plain(o.class).ends_with(".AstroMissionsManager"))?;
    let p = Properties { level: l, r: Reader { d: &d[..o.end], at: o.at } }.find(|p| p.name == list && p.sort == "ArrayProperty")?;
    i32_at(d, p.at).filter(|n| *n >= 0)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = levels(d).ok_or("This Astroneer save has a layout this version doesn't know.")?;
    let world = all.first().ok_or("no world")?;
    let mut b = Builder::new(d);
    if let Some((at, kind, unlocked)) = research(d, world) {
        b.ranged(&["Research", "Bytes"], at, kind, 0, MOST_BYTES);
        b.info(&["Research", "Schematics unlocked"], unlocked);
    }
    for (list, label) in [("CompletedMissions", "Completed"), ("ActiveMissions", "Active")] {
        if let Some(n) = missions(d, world, list) {
            b.info(&["Missions", label], n);
        }
    }
    let mut show = |place: &str, n: usize, i: &Item| {
        let slot = n.to_string();
        b.info(&[place, &slot, "Item"], i.name.as_str());
        if let Some(h) = &i.holds {
            b.info(&[place, &slot, "Holds"], h.as_str());
        }
        b.ranged(&[place, &slot, "Amount"], i.at, Kind::PartsI32(ONE), 0, i.most);
        // A stack filled here leaves the list (see `agrees`).
        b.moves(&[place, &slot, "Amount"]);
        b.info(&[place, &slot, "Stack"], i.most);
        if i.material {
            b.info(&[place, &slot, "Material"], true);
        }
    };
    let carried = all[1..].iter().flat_map(|l| items(d, l));
    for (n, i) in carried.take(MOST_LISTED).enumerate() {
        show("Backpack", n + 1, &i);
    }
    let mut stored: HashMap<String, f64> = HashMap::new();
    let mut n = 0;
    for i in items(d, world) {
        // Full stacks need nothing, so they are only counted; the big canisters are always worth
        // seeing.
        let full = i64::from(i.amount) >= i.most * i64::from(ONE);
        if (!full || i.holds.is_some() && i.most > 1) && n < MOST_LISTED {
            n += 1;
            show("World", n, &i);
        } else if i.material {
            *stored.entry(i.holds.unwrap_or(i.name)).or_default() += f64::from(i.amount) / f64::from(ONE);
        }
    }
    let mut stored: Vec<_> = stored.into_iter().collect();
    stored.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, amount) in stored {
        b.info(&["Full stacks", &name], crate::tree::num((amount * 100.0).round() / 100.0));
    }
    b.agree_by(agrees);
    let doc = b.finish(KIND, Checksum::None);
    if doc.editable.is_empty() {
        return Err("nothing to show".into());
    }
    Ok(doc)
}

/// The same amounts everywhere. A stack that was filled is counted instead of listed when the
/// save is read again.
fn agrees(now: &Value, back: &Value) -> bool {
    let open = |v: &Value| -> Vec<(u32, Value)> {
        let worth = |i: &&Value| i["Amount"].as_f64() < i["Stack"].as_f64() || i.get("Holds").is_some() && i["Stack"] != 1;
        let mut all: Vec<(u32, Value)> = v["World"].as_object().into_iter().flatten().filter(|(_, i)| worth(i)).map(|(k, i)| (k.parse().unwrap_or(0), i.clone())).collect();
        all.sort_by_key(|i| i.0);
        all
    };
    let (a, b) = (open(now), open(back));
    // In a full list, others move up where one was filled.
    let same = a.len() == b.len() || a.len() < b.len() && now["World"].as_object().is_some_and(|w| w.len() >= MOST_LISTED);
    ["Research", "Missions", "Backpack"].iter().all(|k| now[k] == back[k]) && same && a.iter().zip(&b).all(|(a, b)| a.1 == b.1)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    fn text(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as i32 + 1).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    }

    #[derive(Default)]
    struct Made {
        names: Vec<String>,
        objects: Vec<(String, Vec<u8>)>,
    }

    impl Made {
        fn id(&mut self, name: &str) -> [u8; 4] {
            let at = self.names.iter().position(|n| n == name).unwrap_or_else(|| {
                self.names.push(name.into());
                self.names.len() - 1
            });
            (at as i32 + 1).to_le_bytes()
        }

        fn tag(&mut self, out: &mut Vec<u8>, name: &str, sort: &str, inner: Option<&str>, value: &[u8]) {
            for n in [name, sort] {
                out.extend(self.id(n));
            }
            out.extend((value.len() as i32).to_le_bytes());
            out.extend([0; 4]);
            if let Some(i) = inner {
                out.extend(self.id(i));
            }
            out.push(0);
            out.extend(value);
        }

        fn item(&mut self, class: &str, holds: Option<&str>, most: f32, amount: f64) {
            let mut o = vec![];
            self.tag(&mut o, "Capacity", "FloatProperty", None, &most.to_le_bytes());
            for (name, class) in [("ItemType", Some(class)), ("storedSubItemType", holds)] {
                let value = match class {
                    Some(c) => {
                        let path = format!("/Game/Items/ItemTypes/{c}.{}_C", c.rsplit('/').next().unwrap());
                        [(-7i32).to_le_bytes(), self.id(&path)].concat()
                    }
                    None => (-1i32).to_le_bytes().to_vec(),
                };
                self.tag(&mut o, name, "ObjectProperty", None, &value);
            }
            self.tag(&mut o, "Amount", "IntProperty", None, &((amount * f64::from(ONE)) as i32).to_le_bytes());
            o.extend([0; 4]);
            self.objects.push(("/Script/Astro.ItemComponent".into(), o));
        }

        fn research(&mut self, bytes: f64, earned: f64) {
            let mut o = vec![9; 13];
            self.tag(&mut o, "Points", "DoubleProperty", None, &earned.to_le_bytes());
            self.tag(&mut o, "UnlockedItemTypes", "ArrayProperty", Some("ObjectProperty"), &30i32.to_le_bytes());
            self.tag(&mut o, "CurrentPointBalance", "DoubleProperty", None, &bytes.to_le_bytes());
            o.extend([5; 40]);
            self.objects.push(("/Script/Astro.ResearchProgressionComponentContainer".into(), o));
        }

        fn write(&self, d: &mut Vec<u8>) {
            d.extend(52u32.to_le_bytes());
            d.extend((self.names.len() as i64 + 1).to_le_bytes());
            self.names.iter().for_each(|n| text(d, n));
            d.extend((self.objects.len() as u32).to_le_bytes());
            for (class, o) in &self.objects {
                text(d, class);
                d.extend([0; 8]);
                d.push(4);
                d.extend((-1i32).to_le_bytes());
                d.extend((o.len() as u32).to_le_bytes());
                d.extend((o.len() as u32 + 3).to_le_bytes());
                d.extend(o);
                d.extend([1, 2, 3]);
            }
            // One actor with a child, one root.
            d.extend(1u32.to_le_bytes());
            d.extend([0u8; 4]);
            d.extend(1u32.to_le_bytes());
            d.extend([0u8; 8 + 4 + 40]);
            d.extend(1u32.to_le_bytes());
            d.extend([0u8; 4 + 4]);
        }
    }

    /// A made-up unpacked save with a world and an astroneer.
    pub fn sample() -> Vec<u8> {
        let mut d = b"GVAS".to_vec();
        d.extend([2, 0, 0, 0, 10, 2, 0, 0, 4, 0, 27, 0, 2, 0, 0, 0, 0, 0]);
        text(&mut d, "++UE4+Release-4.27");
        d.extend([3, 0, 0, 0, 0, 0, 0, 0]);
        text(&mut d, "AstroSave");
        text(&mut d, "None");
        d.extend([0; 4]);
        d.extend(52u32.to_le_bytes());
        d.push(0);
        text(&mut d, "/Game/Maps/Staging_T2_PackedPlanets_Switch");
        d.extend([0; 4]);
        let mut world = Made::default();
        world.research(4353.5, 9000.0);
        world.research(0.0, 0.0);
        world.item("Minables/Compound", None, 1.0, 1.0);
        world.item("Minables/Compound", None, 1.0, 0.25);
        world.item("Intermediates/Copper", None, 1.0, 1.0);
        world.item("Components/LargeResourceCanister_IT", Some("Minables/Organic"), 400.0, 36.5);
        world.item("Components/LargeResourceCanister_IT", None, 400.0, 0.0);
        world.item("Components/TetherBundle", None, 11.0, 4.0);
        world.item("Minables/Oxygen", None, 2.0, 1.0);
        world.write(&mut d);
        d.extend(1u32.to_le_bytes());
        d.extend([1; 16]);
        d.extend(1u32.to_le_bytes());
        let mut me = Made::default();
        me.item("Minables/Resin", None, 1.0, 0.7);
        me.item("Minables/LiquidCanister", Some("Minables/Sediment"), 1.0, 1.0);
        me.item("Components/Filter", None, 4.0, 2.0);
        me.item("Components/RTG_T1_IT", None, 1.0, 1.0);
        me.write(&mut d);
        d.extend([1; 8]);
        d
    }

    #[test]
    fn reads_and_edits() {
        let d = sample();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = &doc.view;
        assert_eq!(v["Research"], json!({"Bytes": 4353, "Schematics unlocked": 30}));
        assert_eq!(v["Backpack"]["1"], json!({"Item": "Resin", "Amount": 0.7, "Stack": 1, "Material": true}));
        assert_eq!(v["Backpack"]["2"], json!({"Item": "Small Canister", "Holds": "Soil", "Amount": 1.0, "Stack": 1, "Material": true}));
        assert_eq!(v["Backpack"]["3"], json!({"Item": "Oxygen Filters", "Amount": 2.0, "Stack": 4}));
        assert!(v["Backpack"].get("4").is_none());
        assert_eq!(v["World"].as_object().unwrap().len(), 3);
        assert_eq!(v["Full stacks"], json!({"Compound": 1.0, "Copper": 1.0}));
        for (p, n) in [("/Research/Bytes", json!(500000)), ("/World/2/Amount", json!(400)), ("/Backpack/1/Amount", json!(1))] {
            doc.set(p, n).unwrap();
        }
        for (p, n) in [("/Research/Bytes", json!(10_000_000)), ("/World/2/Amount", json!(400.5)), ("/Backpack/1/Amount", json!(-1)), ("/Backpack/3/Amount", json!(4.5))] {
            assert!(doc.set(p, n).is_err(), "{p}");
        }
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let back = parse(&out).unwrap().view;
        assert_eq!(back["Research"]["Bytes"], 500000);
        assert_eq!(back["World"]["2"]["Amount"], 400.0);
        assert_eq!(back["Backpack"]["1"]["Amount"], 1.0);
    }

    #[test]
    fn filled_stacks_leave_the_list_and_still_save() {
        let mut doc = parse(&sample()).unwrap();
        for (k, i) in doc.view["World"].as_object().unwrap().clone() {
            doc.set(&format!("/World/{k}/Amount"), i["Stack"].clone()).unwrap();
        }
        let back = parse(&doc.to_bytes().unwrap()).unwrap();
        assert!(back.view["World"].as_object().unwrap().len() < doc.view["World"].as_object().unwrap().len());
        let tree = |t: TreeDoc| crate::formats::Content::Tree(Box::new(t));
        assert!(crate::formats::verified(&tree(back), &tree(doc)));
        // Another amount than the one asked for isn't taken for it.
        let mut doc = parse(&sample()).unwrap();
        doc.set("/World/2/Amount", json!(300)).unwrap();
        assert!(!crate::formats::verified(&tree(parse(&sample()).unwrap()), &tree(doc)));
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for n in 60..d.len() {
            for byte in [0, 0x7F, 0xFF] {
                let mut b = d.clone();
                b[n] = byte;
                let _ = parse(&b).map(|t| t.to_bytes());
            }
            let _ = parse(&d[..n]);
        }
    }

    /// Any real save: `ASTRO_SAVE=<file> ASTRO_OUT=<file> cargo test astroneer::tests::real -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a save of your own"]
    fn real() {
        let file = std::fs::read(std::env::var("ASTRO_SAVE").expect("ASTRO_SAVE")).unwrap();
        let d = crate::fmt::uepack::astro_open(&file).unwrap();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        let v = doc.view.clone();
        println!("{} {} {}", v["Research"], v["Missions"], v["Full stacks"]);
        for place in ["Backpack", "World"] {
            let all = v[place].as_object().cloned().unwrap_or_default();
            println!("{place} {} {:?}", all.len(), all.values().take(12).map(|i| format!("{} {} {}/{}", i["Item"], i["Holds"], i["Amount"], i["Stack"])).collect::<Vec<_>>());
            for (k, i) in all {
                doc.set(&format!("/{place}/{k}/Amount"), i["Stack"].clone()).unwrap();
            }
        }
        doc.set("/Research/Bytes", json!(123456)).unwrap();
        assert!(doc.agrees_with(&parse(&doc.to_bytes().unwrap()).unwrap()));
        std::fs::write(std::env::var("ASTRO_OUT").expect("ASTRO_OUT"), doc.to_bytes().unwrap()).unwrap();
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
