//! Might & Magic Heroes VII saves: a short header, the unpacked size and one zlib stream. Inside
//! are the names every other part points at, a few values for the load window, the list of all
//! objects, then their tagged values. The values stand in the order of the list but without the
//! objects that have none, so the objects of one class are matched up by their order.

use super::bytes::{i32_at, size_at, u32_at};
use super::fields::{unique, Builder, Checksum, Kind, OPEN};
use super::zlib::{unzlib_up_to, zlib};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Might & Magic Heroes VII save";
const MAGIC: &[u8] = &[0x48, 0xBA, 0x56, 0xEF, 4, 0, 0, 0, 1, 0, 0, 0];
/// Some copies of the game put a name and the size in front.
const FRONT: usize = 0x110;
const MAX: usize = 64 << 20;

struct Tag<'a> {
    name: &'a str,
    kind: &'a str,
    at: usize,
    size: usize,
}

struct Object<'a> {
    name: &'a str,
    class: &'a str,
}

struct World<'a> {
    d: &'a [u8],
    names: Vec<String>,
}

impl World<'_> {
    fn name(&self, at: usize) -> Option<&str> {
        self.names.get(size_at(self.d, at)?).map(String::as_str)
    }

    /// The tagged values from `at` up to "None", and the place behind it.
    fn tags(&self, mut at: usize) -> Option<(Vec<Tag<'_>>, usize)> {
        let mut out = vec![];
        loop {
            let name = self.name(at)?;
            if name == "None" {
                return Some((out, at + 8));
            }
            let kind = self.name(at + 8).filter(|k| k.ends_with("Property"))?;
            let mut size = size_at(self.d, at + 16)?;
            at += 24;
            match kind {
                "StructProperty" | "ByteProperty" => at += 8,
                "BoolProperty" => size = size.max(1),
                _ => {}
            }
            let end = at.checked_add(size).filter(|&e| e <= self.d.len())?;
            out.push(Tag { name, kind, at, size });
            at = end;
        }
    }

    /// The names at `at`, each eight bytes, behind their count: the place after them.
    fn skip_names(&self, at: usize) -> Option<usize> {
        size_at(self.d, at)?.checked_mul(8)?.checked_add(at + 4).filter(|&e| e <= self.d.len())
    }

    fn objects(&self, mut at: usize) -> Option<(Vec<Object<'_>>, usize)> {
        let count = size_at(self.d, at)?;
        at += 4;
        let mut out = vec![];
        for _ in 0..count {
            let name = self.name(at)?;
            at = self.skip_names(at + 8)?;
            let class = self.name(at)?;
            at = self.skip_names(at + 8)?;
            out.push(Object { name, class });
        }
        Some((out, at))
    }
}

fn names(d: &[u8]) -> Option<(Vec<String>, usize)> {
    let mut at = 4;
    let mut out = vec![];
    for _ in 0..size_at(d, 0)? {
        let n = i32_at(d, at)?;
        at += 4;
        let size = if n < 0 { (n.unsigned_abs() as usize).checked_mul(2)? } else { n as usize };
        let text = d.get(at..at.checked_add(size)?)?;
        at += size;
        out.push(if n < 0 {
            let wide: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&wide).trim_end_matches('\0').to_owned()
        } else {
            String::from_utf8_lossy(text).trim_end_matches('\0').to_owned()
        });
    }
    Some((out, at))
}

fn tag<'a, 'b>(tags: &'b [Tag<'a>], name: &str) -> Option<&'b Tag<'a>> {
    tags.iter().find(|t| t.name == name)
}

/// "A_CreatureGoldDragon" as "Gold Dragon". Two resources go by another name in the game.
fn plain(name: &str) -> String {
    match name {
        "A_Resource_DragonBloodCrystal" => return "Dragonblood crystals".into(),
        "A_Resource_Shadowsteel" => return "Shadesteel".into(),
        _ => {}
    }
    let name = name.trim_start_matches("A_").trim_start_matches("Creature").trim_start_matches("Resource_");
    let mut out = String::new();
    for c in name.split('_').next().unwrap_or(name).chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn start(d: &[u8]) -> Option<usize> {
    if d.starts_with(MAGIC) {
        return Some(0);
    }
    (d.starts_with(b"CDX\0") && size_at(d, 8) == d.len().checked_sub(FRONT) && d.get(FRONT..)?.starts_with(MAGIC)).then_some(FRONT)
}

pub fn looks(d: &[u8]) -> bool {
    start(d).is_some_and(|at| d.get(at + 16) == Some(&0x78) && size_at(d, at + 12).is_some_and(|n| (1000..MAX).contains(&n)))
}

fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let at = start(d)?;
    let size = size_at(d, at + 12).filter(|&n| n < MAX)?;
    unzlib_up_to(d.get(at + 16..)?, size).filter(|raw| raw.len() == size)
}

fn pack(outer: &[u8], raw: &[u8]) -> Vec<u8> {
    let at = start(outer).unwrap_or(0);
    let mut out = outer[..at + 16].to_vec();
    out[at + 12..].copy_from_slice(&(raw.len() as u32).to_le_bytes());
    out.extend(zlib(raw, 6));
    if at > 0 {
        let size = (out.len() - at) as u32;
        out[8..12].copy_from_slice(&size.to_le_bytes());
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let raw = Some(d).filter(|d| looks(d)).and_then(unpack).ok_or(problem!(OtherFile, "Not a Heroes VII save"))?;
    let mut b = Builder::new(&raw);
    read(&raw, &mut b).ok_or(problem!(Layout, "This Heroes VII save is laid out in a way that isn't known yet"))?;
    b.inside(d, pack);
    Ok(b.finish(KIND, Checksum::None))
}

fn read(raw: &[u8], b: &mut Builder) -> Option<()> {
    let (names, at) = names(raw)?;
    let w = World { d: raw, names };
    let (head, at) = w.tags(at)?;
    let (objects, mut at) = w.objects(at)?;
    let mut values = vec![];
    // Four bytes stand in front of each object's values.
    while let Some((tags, end)) = w.tags(at + 4).filter(|_| values.len() < objects.len()) {
        values.push(tags);
        at = end;
    }
    let with = |name: &str| values.iter().filter(|v| tag(v, name).is_some()).collect::<Vec<_>>();
    // The values of object `id`, when every object of its class has some.
    let find = |id: usize, class: &str, mark: &str| {
        let all: Vec<usize> = objects.iter().enumerate().filter(|(_, o)| o.class == class).map(|(i, _)| i).collect();
        let own = with(mark);
        (own.len() == all.len()).then(|| own.get(all.binary_search(&id).ok()?).copied()).flatten()
    };
    let int = |tags: &[Tag], name: &str| tag(tags, name).filter(|t| t.size == 4).and_then(|t| i32_at(raw, t.at));
    let object = |id: i32| objects.get(usize::try_from(id).ok()?);

    let player = with("mPlayerType").into_iter().find(|v| tag(v, "mPlayerType").and_then(|t| w.name(t.at)) == Some("PLAYER_HUMAN"))?;
    // "PN_PLAYER_1" is kept as a name and one more than the number at its end.
    let number = i32_at(raw, tag(player, "mPlayerNumber")?.at + 4)?.checked_sub(1)?;
    if let Some(name) = tag(&head, "mMapName").filter(|t| t.kind == "StrProperty").and_then(|t| raw.get(t.at + 4..(t.at + t.size).checked_sub(1)?)) {
        b.info(&["Game", "Map"], String::from_utf8_lossy(name));
    }

    let set = find(size_at(raw, tag(player, "mResourceSet")?.at)?, "H7ResourceSet", "mResources")?;
    if let Some(gold) = tag(set, "mCurrencyResource").and_then(|t| w.tags(t.at)).and_then(|(t, _)| Some(tag(&t, "Quantity")?.at)) {
        b.ranged(&["Resources", "Gold"], gold, Kind::I32, 0, OPEN);
    }
    let stores = tag(set, "mResources")?;
    let mut at = stores.at + 4;
    for _ in 0..size_at(raw, stores.at)?.min(20) {
        let (tags, end) = w.tags(at)?;
        at = end;
        if let Some((kind, count)) = int(&tags, "Type").and_then(object).zip(tag(&tags, "Quantity")) {
            b.ranged(&["Resources", &plain(kind.name)], count.at, Kind::I32, 0, OPEN);
        }
    }

    let mut seen = vec![];
    for army in with("mHeroStruct") {
        let on = |tags: &[Tag], name: &str| tag(tags, name).is_some_and(|t| raw[t.at] != 0);
        let (hero, _) = w.tags(tag(army, "mHeroStruct")?.at)?;
        // Heroes waiting in the tavern are marked as dead.
        if !on(&hero, "IsHero") || int(&hero, "PlayerNumber") != Some(number) || on(army, "mIsDead") {
            continue;
        }
        let kind = tag(army, "mHeroArchetypeReference").and_then(|t| raw.get(t.at + 4..(t.at + t.size).checked_sub(1)?)).map(String::from_utf8_lossy).unwrap_or_default();
        let name = plain(kind.rsplit('.').next().unwrap_or(&kind));
        let name = unique(&mut seen, if name.is_empty() { "Hero" } else { &name });
        if let Some(level) = int(&hero, "Level") {
            b.info(&["Heroes", &name, "Level"], level);
        }
        for (label, field, least, most) in [
            ("Experience", "XP", 0, None),
            (tx("Skill points"), "SkillPoints", 0, None),
            ("Attack", "AttackBase", 0, None),
            ("Defense", "DefenseBase", 0, None),
            ("Magic", "Magic", 0, None),
            ("Spirit", "Spirit", 0, None),
            ("Mana", "CurrentMana", 0, None),
        ] {
            if let Some(t) = tag(&hero, field).filter(|t| t.size == 4) {
                b.limited(&["Heroes", &name, label], t.at, Kind::I32, least, most);
            }
        }
        let Some(stacks) = tag(army, "mBaseCreatureStacks") else { continue };
        for slot in 0..size_at(raw, stacks.at)?.min(7) {
            let Some(stack) = size_at(raw, stacks.at + 4 + 4 * slot).and_then(|id| find(id, "H7BaseCreatureStack", "mUseCustomPosition")) else { continue };
            if let Some((kind, size)) = int(stack, "mType").and_then(object).zip(tag(stack, "mSize")).filter(|(_, t)| u32_at(raw, t.at) != Some(0)) {
                b.ranged(&["Armies", &format!("{name} {}: {}", slot + 1, plain(kind.name))], size.at, Kind::I32, 1, OPEN);
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Writes values with their tags, adding names to the list as they come up.
    #[derive(Default)]
    struct Out {
        names: Vec<String>,
        d: Vec<u8>,
    }

    impl Out {
        fn n(&mut self, name: &str) -> [u8; 8] {
            if let Some(name) = name.strip_suffix("_1").filter(|n| n.starts_with("PN_")) {
                return ((2u64 << 32) + u64::from_le_bytes(self.n(name))).to_le_bytes();
            }
            let i = self.names.iter().position(|n| n == name).unwrap_or_else(|| {
                self.names.push(name.into());
                self.names.len() - 1
            });
            (i as u64).to_le_bytes()
        }
        fn name(&mut self, name: &str) {
            let n = self.n(name);
            self.d.extend(n);
        }
        fn tag(&mut self, name: &str, kind: &str, value: &[u8]) {
            self.name(name);
            self.name(kind);
            self.d.extend((if kind == "BoolProperty" { 0 } else { value.len() as u64 }).to_le_bytes());
            if matches!(kind, "StructProperty" | "ByteProperty") {
                self.name("Some");
            }
            self.d.extend(value);
        }
        fn int(&mut self, name: &str, value: i32) {
            self.tag(name, "IntProperty", &value.to_le_bytes());
        }
        /// What `f` writes, ended with "None".
        fn within(&mut self, f: impl Fn(&mut Out)) -> Vec<u8> {
            let old = std::mem::take(&mut self.d);
            f(self);
            self.name("None");
            std::mem::replace(&mut self.d, old)
        }
        fn text(name: &str) -> Vec<u8> {
            [&(name.len() as u32 + 1).to_le_bytes()[..], name.as_bytes(), &[0]].concat()
        }
        fn put(&mut self, f: impl Fn(&mut Out)) {
            let v = self.within(f);
            self.d.extend([0; 4]);
            self.d.extend(v);
        }
    }

    fn stock(o: &mut Out, kind: i32, n: i32) -> Vec<u8> {
        o.within(|o| {
            o.tag("Type", "ObjectProperty", &kind.to_le_bytes());
            o.int("Quantity", n);
        })
    }

    fn sample(front: bool) -> Vec<u8> {
        let mut o = Out::default();
        o.name("Pad");
        o.d.clear();
        o.tag("mMapName", "StrProperty", &Out::text("am_haven_map1"));
        o.name("None");
        let objects = [
            ("A_Resource_Wood", "H7Resource"),
            ("A_Resource_Gold", "H7Resource"),
            ("H7Player_0", "H7Player"),
            ("H7ResourceSet_1", "H7ResourceSet"),
            ("H7ResourceSet_0", "H7ResourceSet"),
            ("A_CreatureGoldDragon", "H7Creature"),
            ("H7BaseCreatureStack_4", "H7BaseCreatureStack"),
            ("H7AdventureArmy_2", "H7AdventureArmy"),
            ("H7AdventureArmy_3", "H7AdventureArmy"),
        ];
        o.d.extend((objects.len() as u32).to_le_bytes());
        for (name, class) in objects {
            o.name(name);
            o.d.extend(1u32.to_le_bytes());
            o.name("~");
            o.name(class);
            o.d.extend(0u32.to_le_bytes());
        }
        let (human, first) = (o.n("PLAYER_HUMAN"), o.n("PN_PLAYER_1"));
        o.put(|o| {
            o.tag("mPlayerType", "ByteProperty", &human);
            o.tag("mPlayerNumber", "ByteProperty", &first);
            o.tag("mResourceSet", "ObjectProperty", &4i32.to_le_bytes());
        });
        for n in [5, 21] {
            let (wood, gold) = (stock(&mut o, 0, n), stock(&mut o, 1, 500 * n));
            o.put(|o| {
                o.tag("mResources", "ArrayProperty", &[&1u32.to_le_bytes()[..], &wood].concat());
                o.tag("mCurrencyResource", "StructProperty", &gold);
            });
        }
        o.put(|o| {
            o.tag("mType", "ObjectProperty", &5i32.to_le_bytes());
            o.int("mSize", 36);
            o.tag("mUseCustomPosition", "BoolProperty", &[0]);
        });
        for (name, dead) in [("H7Heroes.Haven.A_Tomas", 0u8), ("H7Heroes.Haven.A_Edric", 1)] {
            let hero = o.within(|o| {
                for (n, v) in [("Level", 5), ("XP", 9485), ("Spirit", 6), ("Magic", 7), ("AttackBase", 8), ("DefenseBase", 9), ("CurrentMana", 91), ("SkillPoints", 2), ("PlayerNumber", 1)] {
                    o.int(n, v);
                }
                o.tag("IsHero", "BoolProperty", &[1]);
            });
            o.put(|o| {
                o.tag("mHeroStruct", "StructProperty", &hero);
                o.tag("mHeroArchetypeReference", "StrProperty", &Out::text(name));
                o.tag("mIsDead", "BoolProperty", &[dead]);
                o.tag("mBaseCreatureStacks", "ArrayProperty", &[2i32, 6, -1].iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>());
            });
        }
        let mut raw = (o.names.len() as u32).to_le_bytes().to_vec();
        o.names.iter().for_each(|n| raw.extend(Out::text(n)));
        raw.extend(&o.d);
        raw.extend([0; 600]);
        let mut head = vec![0; if front { FRONT } else { 0 }];
        if front {
            head[..4].copy_from_slice(b"CDX\0");
        }
        let at = head.len();
        head.extend(MAGIC);
        head.extend([0; 4]);
        head[at + 12..].copy_from_slice(&(raw.len() as u32).to_le_bytes());
        head.extend(zlib(&raw, 6));
        if front {
            let size = (head.len() - at) as u32;
            head[8..12].copy_from_slice(&size.to_le_bytes());
        }
        head
    }

    #[test]
    fn resources_heroes_and_armies_change() {
        for front in [false, true] {
            let raw = sample(front);
            let mut doc = reader::fmt::parse_binary(&raw).unwrap();
            assert_eq!(doc.kind_name, KIND);
            assert_eq!(doc.view["Resources"], json!({"Gold": 10500, "Wood": 21}));
            assert_eq!(doc.view["Heroes"].as_object().unwrap().len(), 1);
            assert_eq!(doc.view["Armies"], json!({"Tomas 1: Gold Dragon": 36}));
            assert_eq!(doc.to_bytes().unwrap(), raw);
            doc.set("/Resources/Gold", json!(200_000)).unwrap();
            doc.set("/Heroes/Tomas/Attack", json!(50)).unwrap();
            doc.set("/Armies/Tomas 1: Gold Dragon", json!(99)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert!(looks(&out));
            assert_eq!(reader::fmt::parse_binary(&out).unwrap().view, doc.view);
        }
    }

    #[test]
    fn other_files_are_refused() {
        let mut d = sample(true);
        d.pop();
        assert!(!looks(&d));
        let mut d = sample(false);
        d[8] = 2;
        assert!(!looks(&d));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("autosave.sav", &sample(true), 30);
    }
}
