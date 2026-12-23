//! The player of BioShock Remastered and BioShock 2 Remastered saves (`.bsb`). The levels in a
//! save are Unreal packages with packed data; the last one is the level the player is in. Its
//! objects are the usual lists of tagged properties, with 16-bit names that carry a number.
//!
//! A changed block may pack to another size, so the size in front of the package is written
//! again, and so is the table of blocks that BioShock 2 has.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};

use super::fields::{Builder, Checksum, Kind};
use super::unreal_package::{cidx, u32_at, MAGIC};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "BioShock Remastered save";
/// The header of a package, which stays unpacked.
const HEAD: usize = 64;
const FIRST: (u16, u16) = (142, 56);
const SECOND: (u16, u16) = (143, 59);
const BLOCK: usize = 32_768;
/// More than any of these saves holds, for files that lie about their sizes.
const LARGEST: usize = 64 << 20;

/// What the first game's inventory holds: class, name and the most of it the player can carry.
const ITEMS: [(&str, &str, i64); 22] = [
    ("MedHypo", tx("First Aid Kits"), 9),
    ("BioAmmoHypo", tx("EVE Hypos"), 9),
    ("Pistol_Bullet", tx("Pistol Rounds"), 48),
    ("Pistol_ArmorPiercing", tx("Armor-Piercing Pistol Rounds"), 24),
    ("Pistol_AntiPersonnel", tx("Antipersonnel Pistol Rounds"), 24),
    ("MachineGun_Bullet", tx("Auto Rounds"), 360),
    ("MachineGun_ArmorPiercingBullet", tx("Armor-Piercing Auto Rounds"), 180),
    ("MachineGun_FrozenBullet", tx("Antipersonnel Auto Rounds"), 180),
    ("Shotgun_00Buck", tx("00 Buck"), 48),
    ("Shotgun_IonicBuck", tx("Electric Buck"), 24),
    ("Shotgun_HighExplosiveBuck", tx("Exploding Buck"), 24),
    ("GrenadeLauncher_FragGrenade", tx("Frag Grenades"), 12),
    ("GrenadeLauncher_StickyGrenade", tx("Proximity Mines"), 6),
    ("GrenadeLauncher_RPG", tx("Heat-Seeking RPGs"), 6),
    ("ChemicalThrower_Kerosene", tx("Napalm"), 400),
    ("ChemicalThrower_LiquidNitrogen", tx("Liquid Nitrogen"), 200),
    ("ChemicalThrower_IonicGel", tx("Electric Gel"), 200),
    ("Crossbow_Bolt", tx("Steel-Tip Bolts"), 48),
    ("Crossbow_SuperHeatedBolt", tx("Incendiary Bolts"), 24),
    ("Crossbow_TrapBolt", tx("Trap Bolts"), 24),
    ("Film", tx("Film"), 100),
    ("AutoHack", tx("Automatic Hack Tools"), 0),
];

/// The parts the first game's inventions are made of.
const COMPONENTS: [(&str, &str); 12] = [
    ("AlcoholComponent", tx("Alcohol")),
    ("BatteryComponent", tx("Battery")),
    ("BrassTubeComponent", tx("Brass Tube")),
    ("ChlorophyllSolutionComponent", tx("Chlorophyll Solution")),
    ("DistilledWaterComponent", tx("Distilled Water")),
    ("EmptyHypoComponent", tx("Empty Hypo")),
    ("EnzymeSampleComponent", tx("Enzyme Sample")),
    ("GlueComponent", tx("Glue")),
    ("KeroseneComponent", tx("Kerosene")),
    ("RubberHoseComponent", tx("Rubber Hose")),
    ("ShellCasingComponent", tx("Shell Casing")),
    ("SteelScrewComponent", tx("Screw")),
];
const COMPONENT_MOST: i64 = 50;

/// The same for the second game, before upgrades raise some of the limits.
const ITEMS_2: [(&str, &str, i64); 25] = [
    ("MedHypo", tx("First Aid Kits"), 5),
    ("BioAmmoHypo", tx("EVE Hypos"), 5),
    ("Drill_Ammo", tx("Drill Fuel"), 300),
    ("Rivet_Ammo", tx("Rivets"), 60),
    ("Rivet_MagnumAmmo", tx("Heavy Rivets"), 24),
    ("Rivet_TrapAmmo", tx("Trap Rivets"), 24),
    ("MachineGun_Bullet", tx(".50 Caliber Rounds"), 280),
    ("MachineGun_ArmorPiercingBullet", tx("Armor-Piercing .50 Caliber Rounds"), 160),
    ("MachineGun_AntiPersonnelBullet", tx("Antipersonnel .50 Caliber Rounds"), 160),
    ("Shotgun_00Buck", tx("00 Buck"), 24),
    ("Shotgun_SolidSlug", tx("Solid Slugs"), 12),
    ("Shotgun_PhosphorusBuck", tx("Phosphorus Buck"), 12),
    ("Speargun_Spear", tx("Spears"), 20),
    ("Speargun_TrapSpearAmmo", tx("Trap Spears"), 10),
    ("Speargun_RocketSpearAmmo", tx("Rocket Spears"), 10),
    ("GrenadeLauncher_FragGrenade", tx("Frag Grenades"), 12),
    ("GrenadeLauncher_StickyGrenade", tx("Proximity Mines"), 6),
    ("GrenadeLauncher_RPG", tx("Heat-Seeking Rockets"), 6),
    ("Hacking_Ammo", tx("Remote Hack Darts"), 9),
    ("Hacking_AutoHackAmmo", tx("Auto-Hack Darts"), 6),
    ("Hacking_TurretAmmo", tx("Mini-Turrets"), 4),
    ("LaserGun_LaserAmmo", tx("Laser Cells"), 400),
    ("LaserGun_HeatAmmo", tx("Thermal Cells"), 200),
    ("LaserGun_BurstAmmo", tx("Burst Cells"), 200),
    ("ResearchVideoCameraFilm", tx("Film"), 0),
];

/// One packed block: its size stands in front of it (and in BioShock 2 the unpacked size too).
struct Block {
    at: usize,
    len: usize,
    raw: usize,
}

/// The last package of a save.
struct Level {
    /// Where the package starts, and the bytes of the size in front of it.
    at: usize,
    size_len: usize,
    second: bool,
    blocks: Vec<Block>,
}

fn write_cidx(mut v: usize) -> Vec<u8> {
    let mut out = vec![(v & 0x3F) as u8];
    v >>= 6;
    if v > 0 {
        out[0] |= 0x40;
    }
    while v > 0 {
        out.push((v & 0x7F) as u8);
        v >>= 7;
        if v > 0 {
            *out.last_mut().unwrap() |= 0x80;
        }
    }
    out
}

fn usize_at(d: &[u8], at: usize) -> Option<usize> {
    u32_at(d, at).map(|v| v as usize)
}

/// The size of the packed data at `at`, when it starts like zlib and is inside the file.
fn packed(d: &[u8], size_at: usize, at: usize) -> Option<usize> {
    let len = usize_at(d, size_at)?;
    (d.get(at) == Some(&0x78) && len > 6 && at.checked_add(len)? <= d.len()).then_some(len)
}

fn level(d: &[u8]) -> Option<Level> {
    let magic = MAGIC.to_le_bytes();
    // The size runs to the end of the file, which nothing else that looks like a package does.
    let (at, size_len) = memchr::memmem::rfind_iter(d, &magic).find_map(|at| {
        (1..=5.min(at)).find(|n| cidx(d, at - n) == Some(((d.len() - at) as i32, at))).map(|n| (at, n))
    })?;
    let version = (u32_at(d, at + 4)? as u16, (u32_at(d, at + 4)? >> 16) as u16);
    let second = match version {
        FIRST => false,
        SECOND => true,
        _ => return None,
    };
    let mut blocks = Vec::new();
    if second {
        let n = usize_at(d, at + HEAD)?;
        if n == 0 || n > LARGEST / BLOCK {
            return None;
        }
        let mut next = HEAD + 4 + 4 * n;
        for i in 0..n {
            let from = usize_at(d, at + HEAD + 4 + 4 * i)?;
            if from != next {
                return None;
            }
            let start = at.checked_add(from)?;
            let len = packed(d, start, start + 8)?;
            let raw = usize_at(d, start + 4)?;
            blocks.push(Block { at: start + 8, len, raw });
            next = from + 8 + len;
        }
        if at + next != d.len() {
            return None;
        }
    } else {
        let mut p = at + HEAD;
        while p < d.len() {
            let len = packed(d, p, p + 4)?;
            blocks.push(Block { at: p + 4, len, raw: BLOCK });
            p += 4 + len;
        }
        blocks.last_mut()?.raw = 0;
    }
    (blocks.len() <= LARGEST / BLOCK && blocks.iter().all(|b| b.raw <= BLOCK)).then_some(Level { at, size_len, second, blocks })
}

/// The unpacked data of the level, without the package's header.
fn unpack(d: &[u8], l: &Level) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(l.blocks.len() * BLOCK);
    for (i, b) in l.blocks.iter().enumerate() {
        let before = out.len();
        let mut z = flate2::read::ZlibDecoder::new(&d[b.at..b.at + b.len]).take(BLOCK as u64 + 1);
        z.read_to_end(&mut out).ok()?;
        let raw = out.len() - before;
        // Only the last block may be short; changed data is cut the same way again.
        let last = i + 1 == l.blocks.len();
        if raw == 0 || raw > BLOCK || (raw != BLOCK && !last) || (l.second && raw != b.raw) {
            return None;
        }
    }
    Some(out)
}

/// Packs the changed blocks of `new` again; the others keep their bytes.
fn put(file: &[u8], new: &[u8]) -> Vec<u8> {
    let Some(l) = level(file) else { return file.to_vec() };
    let Some(old) = unpack(file, &l) else { return file.to_vec() };
    if old.len() != new.len() || old == new {
        return file.to_vec();
    }
    let mut blocks = Vec::new();
    let mut table = Vec::new();
    let mut at = HEAD + if l.second { 4 + 4 * l.blocks.len() } else { 0 };
    for (b, (old, new)) in l.blocks.iter().zip(old.chunks(BLOCK).zip(new.chunks(BLOCK))) {
        let mut data = file[b.at..b.at + b.len].to_vec();
        if old != new {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            let Some(done) = z.write_all(new).and_then(|()| z.finish()).ok() else { return file.to_vec() };
            data = done;
        }
        let before = blocks.len();
        blocks.extend((data.len() as u32).to_le_bytes());
        if l.second {
            blocks.extend((new.len() as u32).to_le_bytes());
            table.extend((at as u32).to_le_bytes());
        }
        blocks.extend(data);
        at += blocks.len() - before;
    }
    let mut out = file[..l.at - l.size_len].to_vec();
    out.extend(write_cidx(at));
    out.extend(&file[l.at..l.at + HEAD]);
    if l.second {
        out.extend((l.blocks.len() as u32).to_le_bytes());
        out.extend(table);
    }
    out.extend(blocks);
    out
}

struct Object {
    class: i32,
    at: usize,
    size: usize,
}

struct Tag {
    name: i32,
    kind: u8,
    /// Where the value is.
    at: usize,
    size: usize,
}

/// The tables of the package. Offsets in it count from the start of the header.
struct Package<'a> {
    d: &'a [u8],
    names: Vec<String>,
    imports: Vec<i32>,
    objects: Vec<Object>,
}

impl<'a> Package<'a> {
    fn read(head: &[u8], d: &'a [u8]) -> Option<Self> {
        let n = |i: usize| usize_at(head, 12 + 4 * i);
        let (name_count, names_at, object_count, objects_at, import_count, imports_at) = (n(0)?, n(1)?, n(2)?, n(3)?, n(4)?, n(5)?);
        if [name_count, object_count, import_count].iter().any(|n| *n > d.len() / 8) {
            return None;
        }
        // A name is its length, that many 16-bit letters with a zero at the end, and flags.
        let mut names = Vec::with_capacity(name_count);
        let mut p = names_at.checked_sub(HEAD)?;
        for _ in 0..name_count {
            let (len, at) = cidx(d, p)?;
            let len = usize::try_from(len).ok().filter(|n| (1..=1024).contains(n))?;
            let letters: Vec<u16> = d.get(at..at + 2 * (len - 1))?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            names.push(String::from_utf16_lossy(&letters));
            p = at + 2 * len + 8;
        }
        // Package, class, outer object and name; every name but the outer object has a number.
        let mut imports = Vec::with_capacity(import_count);
        p = imports_at.checked_sub(HEAD)?;
        for _ in 0..import_count {
            p = cidx(d, cidx(d, p)?.1 + 4)?.1 + 8;
            let (name, at) = cidx(d, p)?;
            imports.push(name);
            p = at + 4;
        }
        // Class, super, outer object, a spare number, name, flags, size, offset, a spare number.
        let mut objects = Vec::with_capacity(object_count);
        p = objects_at.checked_sub(HEAD)?;
        for _ in 0..object_count {
            let (class, at) = cidx(d, p)?;
            p = cidx(d, cidx(d, at)?.1 + 8)?.1 + 12;
            let (size, at) = cidx(d, p)?;
            p = at;
            let mut from = HEAD as i32;
            if size > 0 {
                (from, p) = cidx(d, p)?;
            }
            p += 4;
            let at = usize::try_from(from).ok()?.checked_sub(HEAD)?;
            let size = usize::try_from(size).ok().filter(|n| at + n <= d.len())?;
            objects.push(Object { class, at, size });
        }
        Some(Package { d, names, imports, objects })
    }

    fn class(&self, reference: i32) -> Option<&str> {
        let name = *self.imports.get(usize::try_from(-i64::from(reference) - 1).ok()?)?;
        self.names.get(usize::try_from(name).ok()?).map(String::as_str)
    }

    fn name(&self, i: i32) -> &str {
        usize::try_from(i).ok().and_then(|i| self.names.get(i)).map_or("", String::as_str)
    }

    fn tag(&self, p: usize) -> Option<Tag> {
        let d = self.d;
        let (name, at) = cidx(d, p)?;
        let info = *d.get(at + 4)?;
        let mut at = at + 5;
        let kind = info & 15;
        if kind == 10 {
            at = cidx(d, at)?.1 + 4;
        }
        let byte = |at: usize| d.get(at).map(|b| usize::from(*b));
        let mut size = match info >> 4 & 7 {
            n @ 0..=4 => [1, 2, 4, 12, 16][usize::from(n)],
            5 => {
                at += 1;
                byte(at - 1)?
            }
            6 => {
                at += 2;
                byte(at - 2)? | byte(at - 1)? << 8
            }
            _ => {
                at += 4;
                usize_at(d, at - 4)?
            }
        };
        if kind == 3 {
            size = 0;
        } else if info & 0x80 != 0 {
            at += if byte(at)? & 0x80 != 0 { 2 } else { 1 };
        }
        (at.checked_add(size)? <= d.len()).then_some(Tag { name, kind, at, size })
    }

    /// The properties of a small object, which follow eight bytes.
    fn tags(&self, o: &Object) -> Option<Vec<Tag>> {
        let (mut p, end) = (o.at + 8, o.at + o.size);
        let mut out = Vec::new();
        while p < end {
            if self.name(cidx(self.d, p)?.0) == "None" {
                return Some(out);
            }
            let t = self.tag(p)?;
            p = t.at + t.size;
            out.push(t);
        }
        None
    }

    /// The objects a property of `o` points at.
    fn points<'b>(&'b self, tags: &'b [Tag], name: &'b str) -> impl Iterator<Item = &'b Object> + 'b {
        let to = |t: &Tag| self.objects.get(usize::try_from(cidx(self.d, t.at)?.0).ok()?.checked_sub(1)?);
        tags.iter().filter(move |t| t.kind == 5 && self.name(t.name) == name).filter_map(to)
    }

    fn only(&self, class: &str) -> Option<&Object> {
        let mut all = self.objects.iter().filter(|o| o.size > 0 && self.class(o.class) == Some(class));
        all.next().filter(|_| all.next().is_none())
    }

    /// Where the four bytes of a number of the player are. The player starts with data of its
    /// own, so the property is looked up by its name and has to be there once.
    fn number(&self, o: &Object, name: &str, kind: u8) -> Option<usize> {
        let i = self.names.iter().position(|n| n == name)?;
        let mut want = write_cidx(i);
        want.extend([0, 0, 0, 0, 0x20 | kind]);
        let mut all = memchr::memmem::find_iter(&self.d[o.at..o.at + o.size], &want);
        let at = all.next().filter(|_| all.next().is_none())?;
        let at = o.at + at + want.len();
        (at + 4 <= o.at + o.size).then_some(at)
    }
}

pub fn looks(d: &[u8]) -> bool {
    // The second game starts with the save's name: a length and 16-bit letters.
    let named = d.len() > 0x200 && (2..64).contains(&d[0]) && d[1].is_ascii_alphanumeric() && d[2] == 0 && d[3].is_ascii_graphic();
    (named || super::rgmh::looks(d)) && level(d).is_some()
}

/// The whole of it can be read, not only its level found.
pub fn opens(d: &[u8]) -> bool {
    looks(d) && parse(d).is_ok()
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let l = level(d).ok_or("This is not a BioShock save.")?;
    let inner = unpack(d, &l).ok_or("The level in this save can't be unpacked.")?;
    let p = Package::read(&d[l.at..l.at + HEAD], &inner).ok_or("The level in this save can't be read.")?;
    let player = p.only("ShockPlayer").ok_or("The player isn't in this save.")?;
    let whole = |at: usize| u32_at(&inner, at).map_or(0, |v| i64::from(v as i32));
    let real = |at: usize| u32_at(&inner, at).map_or(0.0, f32::from_bits);
    let mut b = Builder::new(&inner);
    b.info(&["Save", "Game"], if l.second { "BioShock 2" } else { "BioShock" });
    if let Some(at) = p.number(player, "Credits", 2) {
        b.ranged(&["Player", "Money"], at, Kind::I32, 0, whole(at).max(if l.second { 600 } else { 500 }));
    }
    if let Some(at) = p.number(player, "ADAM", 2) {
        b.ranged(&["Player", "ADAM"], at, Kind::I32, 0, whole(at).max(9_999));
    }
    for (name, now, most) in [(tx("EVE"), "BioAmmo", "MaxBioAmmo"), (tx("Health"), "Health", "MaxHealth")] {
        let (Some(at), Some(most)) = (p.number(player, now, 4), p.number(player, most, 4)) else { continue };
        if real(at) >= 1.0 && real(at) <= real(most) && real(most) < 10_000.0 {
            b.ranged(&["Player", name], at, Kind::F32, 1, (real(most) as i64).max(real(at).ceil() as i64));
        }
    }
    let bags = p.only("InventoryManager").and_then(|o| p.tags(o)).unwrap_or_default();
    let slots: Vec<Tag> = ["ItemInventory", "ComponentInventory"].iter().filter_map(|n| p.points(&bags, n).next()).filter_map(|o| p.tags(o)).flatten().collect();
    let mut counts = HashMap::new();
    let mut seen = HashSet::new();
    let mut twice = HashSet::new();
    for stack in p.points(&slots, "ItemSlots").filter(|o| seen.insert(o.at)).filter_map(|o| p.tags(o)) {
        let class = stack.iter().find(|t| t.kind == 5 && p.name(t.name) == "ItemClass").and_then(|t| p.class(cidx(&inner, t.at)?.0));
        let count = stack.iter().find(|t| t.kind == 2 && t.size == 4 && p.name(t.name) == "StackSize");
        if let (Some(class), Some(count)) = (class, count) {
            if counts.insert(class, count.at).is_some() {
                twice.insert(class);
            }
        }
    }
    for class in twice {
        counts.remove(class);
    }
    let items: &[(&str, &str, i64)] = if l.second { &ITEMS_2 } else { &ITEMS };
    for &(class, name, most) in items {
        let Some(&at) = counts.get(class) else { continue };
        if most == 0 {
            b.info(&["Items", name], whole(at));
        } else {
            b.ranged(&["Items", name], at, Kind::I32, 1, whole(at).max(most));
        }
    }
    for (class, name) in COMPONENTS {
        if let Some(&at) = counts.get(class).filter(|_| !l.second) {
            b.ranged(&["Components", name], at, Kind::I32, 1, whole(at).max(COMPONENT_MOST));
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A package with a player, his inventory and two stacks in it.
    struct Made {
        names: Vec<&'static str>,
        d: Vec<u8>,
        objects: Vec<(i32, usize, usize)>,
    }

    impl Made {
        fn name(&mut self, n: &'static str) -> Vec<u8> {
            let i = self.names.iter().position(|x| *x == n).unwrap_or_else(|| {
                self.names.push(n);
                self.names.len() - 1
            });
            [write_cidx(i), vec![0; 4]].concat()
        }

        fn tag(&mut self, n: &'static str, info: &[u8], value: &[u8]) {
            let head = self.name(n);
            self.d.extend([&head[..], info, value].concat());
        }

        fn object(&mut self, class: i32, start: usize, tags: &[(&'static str, &[u8], &[u8])]) {
            let at = self.d.len();
            self.d.extend(vec![7; start]);
            for (n, info, value) in tags {
                self.tag(n, info, value);
            }
            let none = self.name("None");
            self.d.extend(none);
            self.objects.push((class, at, self.d.len() - at));
        }
    }

    fn negative(n: u8) -> Vec<u8> {
        vec![0x80 | n]
    }

    fn sample(second: bool) -> Vec<u8> {
        let mut m = Made { names: vec!["None"], d: Vec::new(), objects: Vec::new() };
        let classes = ["ShockPlayer", "InventoryManager", "Inventory", "InventoryItemStack", "MedHypo", if second { "Drill_Ammo" } else { "GlueComponent" }];
        // Some data that doesn't pack into one block.
        m.d.extend((0..40_000u32).flat_map(|i| (i.wrapping_mul(2_654_435_761) >> 20).to_le_bytes()));
        m.object(-1, 53, &[
            ("Credits", &[0x22], &121i32.to_le_bytes()),
            ("ADAM", &[0x22], &80i32.to_le_bytes()),
            ("BioAmmo", &[0x24], &23.5f32.to_le_bytes()),
            ("MaxBioAmmo", &[0x24], &47f32.to_le_bytes()),
        ]);
        m.object(-2, 8, &[("ItemInventory", &[0x05], &[3])]);
        m.object(-3, 8, &[("ItemSlots", &[0x05], &[4]), ("ItemSlots", &[0x85, 1], &[5])]);
        m.object(-4, 8, &[("ItemClass", &[0x05], &negative(5)), ("StackSize", &[0x22], &2i32.to_le_bytes())]);
        m.object(-4, 8, &[("ItemClass", &[0x05], &negative(6)), ("StackSize", &[0x22], &20i32.to_le_bytes())]);
        let mut objects = Vec::new();
        for (class, at, size) in m.objects.clone() {
            objects.extend(negative((-class) as u8));
            objects.extend([0; 9]);
            objects.extend(m.name("Object"));
            objects.extend([0; 8]);
            objects.extend(write_cidx(size));
            objects.extend(write_cidx(at + HEAD));
            objects.extend([0; 4]);
        }
        let mut imports = Vec::new();
        for c in classes {
            imports.extend([m.name("Core"), m.name("Class"), vec![0; 4], m.name(c)].concat());
        }
        let names: Vec<u8> = m.names.iter().flat_map(|n| [write_cidx(n.len() + 1), n.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect(), vec![0; 8]].concat()).collect();
        let at = [m.d.len() + HEAD, m.d.len() + HEAD + names.len(), m.d.len() + HEAD + names.len() + imports.len()];
        let raw = [m.d, names, imports, objects].concat();
        let (a, b) = if second { SECOND } else { FIRST };
        let mut head = [&MAGIC.to_le_bytes()[..], &a.to_le_bytes(), &b.to_le_bytes(), &[1, 0, 0x76, 0]].concat();
        for n in [m.names.len(), at[0], m.objects.len(), at[2], classes.len(), at[1]] {
            head.extend((n as u32).to_le_bytes());
        }
        head.resize(HEAD, 0);
        let mut packed: Vec<Vec<u8>> = Vec::new();
        for c in raw.chunks(BLOCK) {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
            z.write_all(c).unwrap();
            let z = z.finish().unwrap();
            let sizes = [(z.len() as u32).to_le_bytes(), (c.len() as u32).to_le_bytes()].concat();
            packed.push([&sizes[..if second { 8 } else { 4 }], &z].concat());
        }
        if second {
            head.extend((packed.len() as u32).to_le_bytes());
            let mut at = HEAD + 4 + 4 * packed.len();
            for p in &packed {
                head.extend((at as u32).to_le_bytes());
                at += p.len();
            }
        }
        head.extend(packed.concat());
        let mut out = if second { b"\x0aQ\0u\0i\0c\0k\0S\0a\0v\0e\0\0\0".to_vec() } else { b"RGMH".to_vec() };
        out.resize(0x2100, 0);
        // An earlier level, which is not the one to change.
        out.extend(MAGIC.to_le_bytes());
        out.extend([0; 90]);
        out.extend(write_cidx(head.len()));
        out.extend(head);
        out
    }

    #[test]
    fn the_player_and_the_stacks_change() {
        for second in [false, true] {
            let d = sample(second);
            assert!(opens(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Player/Money").unwrap(), 121);
            assert_eq!(doc.view.pointer("/Items/First Aid Kits").unwrap(), 2);
            assert!(doc.set("/Player/Money", 601.into()).is_err());
            assert!(doc.set("/Player/EVE", 48.into()).is_err());
            let other = if second { "/Items/Drill Fuel" } else { "/Components/Glue" };
            assert_eq!(doc.view.pointer(other).unwrap(), 20);
            for (path, v) in [("/Player/Money", 500), ("/Player/ADAM", 9_999), ("/Player/EVE", 47), ("/Items/First Aid Kits", 5), (other, 50)] {
                doc.set(path, v.into()).unwrap();
            }
            let new = doc.to_bytes().unwrap();
            let again = parse(&new).unwrap();
            assert_eq!(again.view, doc.view);
            // Only the changed numbers differ once unpacked.
            let (a, b) = (unpack(&d, &level(&d).unwrap()).unwrap(), unpack(&new, &level(&new).unwrap()).unwrap());
            assert_eq!(a.len(), b.len());
            assert!(a.iter().zip(&b).filter(|(a, b)| a != b).count() <= 12);
        }
    }

    #[test]
    fn broken_files_are_left_alone() {
        let d = sample(true);
        // Bytes after the level: the first release of BioShock 2 seals its saves there.
        assert!(!looks(&[&d[..], &[1; 379]].concat()));
        assert!(!looks(&d[..d.len() - 10]));
        let mut bad = d.clone();
        let at = bad.len() - 40;
        bad[at] ^= 0x55;
        assert!(!opens(&bad));
    }

    /// Runs of edits save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("QuickSave.bsb", &sample(true), 6);
        crate::edit_fuzz::edits_hold("2_10_2018_15_41_39.bsb", &sample(false), 6);
    }
}
