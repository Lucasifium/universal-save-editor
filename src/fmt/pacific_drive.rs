//! Pacific Drive, `odsave1.sav`: `SAVC`, a table of 24-byte rows (tag, offset, size, size again,
//! how it is packed, unpacked size), then the chunks. The game is in the chunk `GAME`, one LZ4
//! block: two numbers and a value that carries its own type, as all values inside it do.
//! Objects lie in a list by GUID and point at each other: a container has slots, and a slot has
//! one object for each piece in its stack.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

pub const KIND: &str = "Pacific Drive save";

const ROW: usize = 24;
/// The chunks start here, after the table.
const TABLE: std::ops::Range<usize> = 0x10..0x190;
const LZ4: u32 = 6;
/// Far more than any save unpacks to.
const MOST: usize = 1 << 28;
/// Values in a save; real ones hold well under a million.
const MANY: usize = 10_000_000;
/// How deep values lie in each other at most; real saves stay below 20.
const DEEP: usize = 64;
/// A part breaks at this share of its full health, the same for every part.
const BREAKS_AT: f64 = 0.33;

type Guid = [u32; 4];

enum V<'a> {
    Num(usize, Kind),
    Text(&'a str),
    Object(Guid),
    List(Vec<V<'a>>),
    Map(Vec<(V<'a>, V<'a>)>),
    Struct(Vec<(&'a str, V<'a>)>),
    Other,
}

impl<'a> V<'a> {
    fn get(&self, name: &str) -> Option<&V<'a>> {
        match self {
            V::Struct(all) => all.iter().find(|(n, _)| *n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    fn text(&self) -> Option<&'a str> {
        match self {
            V::Text(t) => Some(t),
            _ => None,
        }
    }

    fn list(&self) -> &[V<'a>] {
        match self {
            V::List(all) => all,
            _ => &[],
        }
    }

    fn map(&self) -> &[(V<'a>, V<'a>)] {
        match self {
            V::Map(all) => all,
            _ => &[],
        }
    }

    /// The last name of an asset: `/Game/Items/IA_Tool_Food.IA_Tool_Food` is `IA_Tool_Food`.
    fn asset(&self) -> Option<&'a str> {
        self.text()?.rsplit('.').next()
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    left: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// A count of things that take a byte at least.
    fn count(&mut self) -> Option<usize> {
        let n = self.u32()? as usize;
        (n <= self.d.len() - self.at).then_some(n)
    }

    /// A text; empty where it is not plain, because no name that is looked for has other letters.
    fn text(&mut self) -> Option<&'a str> {
        let n = self.u32()? as i32;
        if n < 0 {
            self.take(n.unsigned_abs() as usize * 2)?;
            return Some("");
        }
        let bytes = self.take(n as usize)?;
        Some(std::str::from_utf8(bytes).unwrap_or("").trim_end_matches('\0'))
    }

    /// The pieces that make a text for the player: only its length matters here.
    fn spoken(&mut self, deep: usize) -> Option<()> {
        deep.checked_sub(1)?;
        self.u32()?;
        match self.byte()? as i8 {
            -1 => {
                if self.u32()? != 0 {
                    self.text()?;
                }
            }
            0 => {
                for _ in 0..3 {
                    self.text()?;
                }
            }
            kind @ 1..=3 => {
                self.spoken(deep - 1)?;
                for _ in 0..self.count()? {
                    if kind != 2 {
                        self.text()?;
                    }
                    self.argument(deep - 1)?;
                }
            }
            4 => {
                self.argument(deep - 1)?;
                if self.u32()? != 0 {
                    self.take(25)?;
                }
                self.text()?;
            }
            11 => {
                self.text()?;
                self.text()?;
            }
            _ => return None,
        }
        Some(())
    }

    fn argument(&mut self, deep: usize) -> Option<()> {
        match self.byte()? {
            0 | 1 | 3 => self.take(8).map(|_| ()),
            2 => self.take(4).map(|_| ()),
            4 => self.spoken(deep),
            _ => None,
        }
    }

    fn value(&mut self, deep: usize) -> Option<V<'a>> {
        let kind = self.byte()?;
        self.typed(kind, deep)
    }

    fn typed(&mut self, kind: u8, deep: usize) -> Option<V<'a>> {
        let deep = deep.checked_sub(1)?;
        self.left = self.left.checked_sub(1)?;
        let at = self.at;
        let mut num = |n: usize, kind: Kind| self.take(n).map(|_| V::Num(at, kind));
        Some(match kind {
            0x01 => num(4, Kind::U32)?,
            0x02 => num(4, Kind::I32)?,
            0x03 => num(4, Kind::F32)?,
            0x18 => num(8, Kind::I64)?,
            0x04 | 0x05 | 0x0E | 0x11 | 0x19 | 0x1A => V::Text(self.text()?),
            0x06 => {
                self.spoken(deep)?;
                V::Other
            }
            0x07 | 0x08 | 0x0A | 0x0C | 0x0D | 0x0F => {
                self.take(match kind {
                    0x07 | 0x08 => 12,
                    0x0A => 40,
                    0x0F => 8,
                    _ => 16,
                })?;
                V::Other
            }
            0x10 | 0x15 | 0x16 => {
                let mut all = vec![];
                for _ in 0..self.count()? {
                    all.push((self.text()?, self.value(deep)?));
                }
                V::Struct(all)
            }
            0x12 => match self.byte()? {
                0 => V::Other,
                1 => {
                    self.text()?;
                    V::Object([self.u32()?, self.u32()?, self.u32()?, self.u32()?])
                }
                2 | 3 => {
                    self.text()?;
                    V::Text(self.text()?)
                }
                _ => return None,
            },
            0x13 => {
                let kind = self.byte()?;
                let n = self.count()?;
                V::List((0..n).map(|_| self.typed(kind, deep)).collect::<Option<_>>()?)
            }
            0x14 => {
                let (key, value) = (self.byte()?, self.byte()?);
                let (n, m) = (self.count()?, self.count()?);
                let keys: Vec<_> = (0..n).map(|_| self.typed(key, deep)).collect::<Option<_>>()?;
                let values: Vec<_> = (0..m).map(|_| self.typed(value, deep)).collect::<Option<_>>()?;
                V::Map(keys.into_iter().zip(values).collect())
            }
            0x17 => {
                let n = self.count()?;
                self.take(n)?;
                V::Other
            }
            _ => return None,
        })
    }
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"SAVC\x01\0\0\0") && game(d).is_some()
}

/// Where the row of the game's chunk is.
fn game(d: &[u8]) -> Option<usize> {
    TABLE.step_by(ROW).find(|&row| d.get(row..row + 4) == Some(b"GAME"))
}

/// The packed chunk, and its unpacked bytes.
fn unpack(d: &[u8]) -> Option<(std::ops::Range<usize>, Vec<u8>)> {
    let row = game(d)?;
    let [from, packed, again, kind, size] = [4, 8, 12, 16, 20].map(|n| u32_at(d, row + n));
    let from = from? as usize;
    let part = from..from.checked_add(packed? as usize)?;
    let size = size? as usize;
    if from < TABLE.end || packed != again || kind != Some(LZ4) || size > MOST {
        return None;
    }
    let out = lz4_flex::block::decompress(d.get(part.clone())?, size).ok()?;
    (out.len() == size).then_some((part, out))
}

fn pack(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    let (Some(row), Some((part, _))) = (game(outer), unpack(outer)) else { return vec![] };
    let packed = lz4_flex::block::compress(inner);
    let mut out = [&outer[..part.start], &packed, &outer[part.end..]].concat();
    let mut set = |at: usize, v: usize| out[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    for (n, v) in [(8, packed.len()), (12, packed.len()), (20, inner.len())] {
        set(row + n, v);
    }
    // The chunks after it move.
    for at in TABLE.step_by(ROW).map(|row| row + 4) {
        if let Some(from) = u32_at(outer, at).map(|v| v as usize).filter(|v| *v >= part.end) {
            set(at, from - part.len() + packed.len());
        }
    }
    out
}

/// `IA_Resource_Refined_Sheet_Steel` is "Refined Sheet Steel", `Car.Equip.Body.DoorsFL` "Doors FL".
fn spoken(id: &str) -> String {
    let id = id.strip_prefix("IA_").unwrap_or(id);
    let id = ["Resource_Raw_", "Resource_", "Tool_Target_Consumable_", "Tool_Target_", "Tool_Throw_", "Tool_", "Attach_Body_", "Attach_Util_", "Attach_", "Internal_", "Cosmetic_"]
        .iter()
        .find_map(|p| id.strip_prefix(p))
        .unwrap_or(id);
    let id = id.strip_prefix("Item_").unwrap_or(id);
    let id = id.rsplit('.').next().unwrap_or(id);
    let mut out = String::new();
    let mut before = ' ';
    for c in id.chars() {
        if c == '_' {
            out.push(' ');
        } else {
            if c.is_uppercase() && before.is_lowercase() {
                out.push(' ');
            }
            out.push(c);
        }
        before = c;
    }
    out
}

/// The containers a player fills, and what they are called.
const PLACES: [(&str, &str); 7] = [
    ("Inventory_Player", "Backpack"),
    ("Inventory_PlayerHand", "Hand"),
    ("Inventory_Trunk", "Trunk"),
    ("Inventory_Tubes_In", "Pneumatic tube"),
    ("Inventory_GarageTransfer", "Overflow"),
    ("Inventory_Garage_Fridge", "Fridge"),
    ("Inventory_Paint", "Paint shelf"),
];

/// The objects, and those that were shown: one that is linked twice is shown once.
struct World<'v, 'a>(HashMap<Guid, &'v V<'a>>, RefCell<HashSet<Guid>>);

impl<'v, 'a> World<'v, 'a> {
    fn data(&self, link: &V) -> Option<&'v V<'a>> {
        let V::Object(id) = link else { return None };
        self.0.get(id)?.get("_data")
    }

    fn once(&self, link: &V) -> Option<&'v V<'a>> {
        let V::Object(id) = link else { return None };
        self.1.borrow_mut().insert(*id).then(|| self.data(link))?
    }

    /// The slots of a container: what each is called and the objects in it.
    fn slots(&self, container: &V) -> Vec<(Option<&'a str>, Vec<&'v V<'a>>)> {
        let Some(slots) = self.data(container).and_then(|c| c.get("Slots")) else { return vec![] };
        let named = slots.map().iter().map(|(name, slot)| (name.text(), slot));
        let plain = slots.list().iter().map(|slot| (None, slot));
        named
            .chain(plain)
            .filter_map(|(name, slot)| {
                let items = self.once(slot)?.get("Items")?.list();
                Some((name, items.iter().filter_map(|i| self.once(i)).collect()))
            })
            .collect()
    }
}

/// A number among the properties of an item.
fn property(item: &V, part: &str, name: &str) -> Option<(usize, Kind)> {
    match item.get("Properties")?.get(part)?.get(name)? {
        V::Num(at, kind) => Some((*at, *kind)),
        _ => None,
    }
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let bad = "This Pacific Drive save could not be read";
    let (_, d) = unpack(file).ok_or(bad)?;
    let root = Reader { d: &d, at: 8, left: MANY }.value(DEEP).ok_or(bad)?;
    let Some(V::Struct(objects)) = root.get("managers").and_then(|m| m.get("_objects")) else { return Err(bad.into()) };
    let guid = |t: &str| -> Option<Guid> {
        let part = |n: usize| u32::from_str_radix(t.get(n * 8..n * 8 + 8)?, 16).ok();
        Some([part(0)?, part(1)?, part(2)?, part(3)?])
    };
    let world = World(objects.iter().filter_map(|(id, v)| Some((guid(id)?, v))).collect(), RefCell::default());
    // There is one manager of each kind.
    let manager = |class: &str| {
        let is = |v: &&V| v.get("_class").and_then(V::asset) == Some(class);
        objects.iter().map(|(_, v)| v).find(is).and_then(|v| v.get("_data"))
    };
    let stock = manager("BP_InventoryManager_C").ok_or(bad)?;
    let mut b = Builder::new(&d);
    for (what, n) in stock.get("CurrencyTable").map(V::map).unwrap_or_default() {
        if let (Some(name), V::Num(at, kind)) = (what.asset().and_then(|a| a.strip_prefix("CA_AnchorJuice_")), n) {
            b.field(&["Energy", name], *at, *kind);
        }
    }
    let now = manager("BP_ResourceManager_C").and_then(|m| m.get("CurrentValues")).map(V::map).unwrap_or_default();
    for (id, label) in [("PlayerHealth", "Health"), ("Fuel", "Fuel")] {
        if let Some((_, V::Num(at, kind))) = now.iter().find(|(k, _)| k.text() == Some(id)) {
            b.field(&["Condition", label], *at, *kind);
        }
    }
    let name = |item: &V| item.get("Archetype").and_then(V::asset).map(spoken);

    let mut row = 0;
    for (slot, items) in stock.get("Inventory_CarEquipped").map(|c| world.slots(c)).unwrap_or_default() {
        // The car's quirks hang on a hidden part.
        if slot.is_some_and(|s| s.ends_with("Soul")) {
            continue;
        }
        for item in items {
            let health = property(item, "IP_Health", "Health");
            let wear = property(item, "IP_Fatigue", "Fatigue");
            let (Some(slot), Some(name), true) = (slot, name(item), health.is_some() || wear.is_some()) else { continue };
            row += 1;
            let row = row.to_string();
            b.info(&["Car parts", &row, "Part"], format!("{name} ({})", spoken(slot)));
            let full = property(item, "IP_Health", "MaxBreak").and_then(|(at, _)| u32_at(&d, at)).map(|v| f64::from(f32::from_bits(v)) / BREAKS_AT);
            if let (Some((at, kind)), Some(full)) = (health, full) {
                b.ranged(&["Car parts", &row, "Health"], at, kind, 0, full.round() as i64);
            }
            if let Some((at, kind)) = wear {
                b.field(&["Car parts", &row, "Wear"], at, kind);
            }
        }
    }

    let own = PLACES.iter().filter_map(|(id, label)| Some((label.to_string(), stock.get(id)?)));
    let garage = stock.get("Inventories_Garage").map(V::map).unwrap_or_default();
    let shelves = garage.iter().filter_map(|(id, c)| Some((spoken(id.text()?), c)));
    let mut row = 0;
    for (place, container) in own.chain(shelves) {
        for (_, items) in world.slots(container) {
            let Some(name) = items.first().and_then(|i| name(i)) else { continue };
            row += 1;
            let row = row.to_string();
            b.info(&["Items", &row, "Item"], name);
            b.info(&["Items", &row, "Place"], place.clone());
            b.info(&["Items", &row, "Amount"], items.len());
            let uses: Vec<_> = items.iter().filter_map(|i| property(i, "IP_Durability", "Durability")).collect();
            if let Some(((at, kind), rest)) = uses.split_first() {
                b.ranged(&["Items", &row, "Durability"], *at, *kind, 0, i64::from(i32::MAX));
                // The pieces of a stack are worn alike in the game's list, so they change together.
                for (at, _) in rest {
                    b.mirror(&["Items", &row, "Durability"], *at);
                }
            }
        }
    }
    if b.is_empty() {
        return Err(bad.into());
    }
    b.inside(file, pack);
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat()
    }

    fn fields(all: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let all_of = all.iter().flat_map(|(n, v)| [text(n), v.clone()].concat());
        [&[0x10][..], &(all.len() as u32).to_le_bytes()].concat().into_iter().chain(all_of).collect()
    }

    fn typed(kind: u8, v: &[u8]) -> Vec<u8> {
        [&[kind], v].concat()
    }

    /// A link to the object with the GUID `00000001…`, with `n` in place of the 1.
    fn link(n: u32) -> Vec<u8> {
        let id = [n, 0, 0, 0].map(u32::to_le_bytes).concat();
        [vec![1], text("/Script/Thing"), id].concat()
    }

    fn asset(name: &str) -> Vec<u8> {
        [vec![0x12, 2], text("/Script/Kind"), text(&format!("/Game/{name}.{name}"))].concat()
    }

    fn list(kind: u8, all: &[Vec<u8>]) -> Vec<u8> {
        [&[0x13, kind][..], &(all.len() as u32).to_le_bytes(), &all.concat()].concat()
    }

    fn map(kinds: [u8; 2], all: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let n = (all.len() as u32).to_le_bytes();
        let keys: Vec<u8> = all.iter().flat_map(|(k, _)| k.clone()).collect();
        let values: Vec<u8> = all.iter().flat_map(|(_, v)| v.clone()).collect();
        [&[0x14][..], &kinds, &n, &n, &keys, &values].concat()
    }

    fn object(class: &str, data: Vec<u8>) -> Vec<u8> {
        fields(&[("_class", typed(4, &text(&format!("/Game/{class}.{class}")))), ("_data", data)])
    }

    fn sample() -> Vec<u8> {
        let number = |v: f32| typed(3, &v.to_le_bytes());
        let slot = |items: &[u32]| object("ItemSlot", fields(&[("Items", list(0x12, &items.iter().map(|n| link(*n)).collect::<Vec<_>>()))]));
        let currency = map([0x12, 0x18], &[(asset("CA_AnchorJuice_Stable")[1..].to_vec(), 1190i64.to_le_bytes().to_vec())]);
        let stock = fields(&[("CurrencyTable", currency), ("Inventory_CarEquipped", typed(0x12, &link(2))), ("Inventory_Player", typed(0x12, &link(3)))]);
        let door = fields(&[
            ("IP_Health", fields(&[("Health", number(12.5)), ("MaxBreak", number(9.9))])),
            ("IP_Fatigue", fields(&[("Fatigue", number(3.0))])),
        ]);
        let flare = || object("ItemInstance", fields(&[("Archetype", asset("IA_Tool_Throw_Flare")), ("Properties", fields(&[("IP_Durability", fields(&[("Durability", typed(2, &750i32.to_le_bytes()))]))]))]));
        let objects = [
            object("BP_InventoryManager_C", stock),
            object("ItemContainer", fields(&[("Slots", map([0x11, 0x12], &[(text("Car.Equip.Body.DoorsFL"), link(4))]))])),
            object("ItemContainer", fields(&[("Slots", list(0x12, &[link(5)]))])),
            slot(&[6]),
            slot(&[7, 8]),
            object("ItemInstance", fields(&[("Archetype", asset("IA_Attach_Body_Door_Junk")), ("Properties", door)])),
            flare(),
            flare(),
        ];
        let ids: Vec<String> = (1..=objects.len()).map(|n| format!("{n:08X}{}", "0".repeat(24))).collect();
        let all: Vec<(&str, Vec<u8>)> = ids.iter().map(String::as_str).zip(objects).collect();
        let inner = [vec![6, 0, 0, 0, 3, 0, 0, 0], fields(&[("managers", fields(&[("_objects", fields(&all))]))])].concat();
        let packed = lz4_flex::block::compress(&inner);
        let row = |tag: &[u8; 4], at: usize, size: usize, kind: u32, full: usize| [&tag[..], &(at as u32).to_le_bytes(), &(size as u32).to_le_bytes(), &(size as u32).to_le_bytes(), &kind.to_le_bytes(), &(full as u32).to_le_bytes()].concat();
        let mut out = [&b"SAVC\x01\0\0\0"[..], &[0; 8], &row(b"GAME", 0x190, packed.len(), LZ4, inner.len()), &row(b"CHKP", 0x190 + packed.len(), 0, 0, 0)].concat();
        out.resize(TABLE.end, 0);
        [out, packed].concat()
    }

    #[test]
    fn values_change_and_the_table_follows() {
        let d = sample();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view["Energy"]["Stable"], json!(1190));
        assert_eq!(t.view["Car parts"]["1"], json!({"Part": "Door Junk (Doors FL)", "Health": 12.5, "Wear": 3.0}));
        assert_eq!(t.view["Items"]["1"], json!({"Item": "Flare", "Place": "Backpack", "Amount": 2, "Durability": 750}));
        t.set("/Energy/Stable", json!(5000)).unwrap();
        t.set("/Car parts/1/Health", json!(30.0)).unwrap();
        t.set("/Items/1/Durability", json!(700)).unwrap();
        let out = t.to_bytes().unwrap();
        let (part, inner) = unpack(&out).unwrap();
        assert_eq!(part.end, out.len());
        assert_eq!(u32_at(&out, 0x10 + ROW + 4), Some(out.len() as u32), "the empty chunk stays at the end");
        assert_eq!(memchr::memmem::find_iter(&inner, &[&[2][..], &700i32.to_le_bytes()].concat()).count(), 2, "both flares");
        let again = parse(&out).unwrap();
        assert_eq!((&again.view["Energy"]["Stable"], &again.view["Car parts"]["1"]["Health"]), (&json!(5000), &json!(30.0)));
    }

    #[test]
    fn a_damaged_save_is_refused() {
        let d = sample();
        for n in (0..d.len()).step_by(7) {
            let _ = parse(&d[..n]);
        }
        let mut deep = d;
        deep[0x10 + 16] = 5;
        assert!(parse(&deep).is_err());
    }
}
