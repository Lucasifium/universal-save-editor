//! Everwind player saves (`Player_Local.sav`): a zero byte, then an Unreal property list with
//! complete type names. Each component of the player (bag, equipment, level…) is another such
//! list, kept in a byte array. A `.sav.meta` file beside the save holds its CRC-32 as decimal
//! text; when the two differ the game goes back to its backup.
//! The meaning of the `.meta` file and the top item level are as published by EverwindSaveEditor
//! (matziq, MIT).

use super::bytes::i32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;
use std::path::{Path, PathBuf};

pub const KIND: &str = "Everwind save";
/// The level cap of the game, and of a weapon or piece of armour.
const TOP_LEVEL: i64 = 40;
const TOP_ITEM_LEVEL: i64 = 10;
const DEEPEST: usize = 40;

enum Node {
    List(Vec<(String, Node)>),
    Array(Vec<Node>),
    /// A value: its type and place.
    Value(String, usize),
    Tick(bool),
}

impl Node {
    fn get(&self, name: &str) -> Option<&Node> {
        match self {
            Node::List(l) => l.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }
    fn items(&self) -> &[Node] {
        match self {
            Node::Array(a) => a,
            _ => &[],
        }
    }
    fn at(&self, ty: &str) -> Option<usize> {
        match self {
            Node::Value(t, at) if t == ty => Some(*at),
            _ => None,
        }
    }
}

struct Type {
    name: String,
    of: Vec<Type>,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn i32(&mut self) -> Option<i32> {
        let v = i32_at(self.d, self.at)?;
        self.at += 4;
        Some(v)
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.i32()?).ok().filter(|n| *n <= self.d.len())
    }

    fn text(&mut self) -> Option<String> {
        let n = self.i32()?;
        let size = usize::try_from(i64::from(n).abs()).ok()?.checked_mul(if n < 0 { 2 } else { 1 })?;
        let b = self.d.get(self.at..self.at.checked_add(size)?)?;
        self.at += size;
        Some(match n {
            0 => String::new(),
            1.. => String::from_utf8_lossy(&b[..size - 1]).into_owned(),
            _ => String::from_utf16_lossy(&b[..size - 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        })
    }

    fn type_name(&mut self, depth: usize) -> Option<Type> {
        let name = self.text()?;
        let n = self.count().filter(|n| *n <= 4 && depth < 8)?;
        let of = (0..n).map(|_| self.type_name(depth + 1)).collect::<Option<_>>()?;
        Some(Type { name, of })
    }

    fn list(&mut self, depth: usize) -> Option<Node> {
        if depth > DEEPEST {
            return None;
        }
        let mut out = vec![];
        loop {
            let name = self.text()?;
            if name == "None" {
                return Some(Node::List(out));
            }
            let ty = self.type_name(0)?;
            let size = self.count()?;
            let flags = *self.d.get(self.at)?;
            self.at += 1;
            self.at += if flags & 1 != 0 { 4 } else { 0 };
            self.at += if flags & 2 != 0 { 16 } else { 0 };
            let end = self.at.checked_add(size).filter(|e| *e <= self.d.len())?;
            let node = match ty.name.as_str() {
                "BoolProperty" => Node::Tick(flags & 0x10 != 0),
                "StructProperty" if flags & 8 == 0 => self.list(depth + 1).filter(|_| self.at == end)?,
                "ArrayProperty" => self.array(&ty, end, depth)?,
                _ => Node::Value(ty.name, self.at),
            };
            self.at = end;
            out.push((name, node));
        }
    }

    fn array(&mut self, ty: &Type, end: usize, depth: usize) -> Option<Node> {
        let start = self.at;
        let n = self.count()?;
        let whole = Node::Value(ty.name.clone(), start);
        Some(match ty.of.first()?.name.as_str() {
            "StructProperty" => {
                let rows = (0..n).map(|_| self.list(depth + 1)).collect::<Option<Vec<_>>>();
                rows.filter(|_| self.at == end).map_or(whole, Node::Array)
            }
            // A component's own list: a zero byte, the list and four more.
            "ByteProperty" if self.d.get(self.at) == Some(&0) && n > 8 => {
                self.at += 1;
                self.list(depth + 1).filter(|_| self.at + 4 == end).unwrap_or(whole)
            }
            _ => whole,
        })
    }
}

fn text_at(d: &[u8], node: &Node) -> Option<String> {
    let Node::Value(_, at) = node else { return None };
    Reader { d, at: *at }.text()
}

/// `/Game/…/IDA_3120_0_Axe_Steel_Tool.IDA_3120_0_Axe_Steel_Tool` as "Axe Steel".
fn item_name(path: &str) -> String {
    let own = path.rsplit(['.', '/']).next().unwrap_or(path);
    let mut words: Vec<&str> = own.split('_').filter(|w| !w.is_empty()).collect();
    words.retain(|w| !w.bytes().all(|b| b.is_ascii_digit()) && !matches!(*w, "IDA" | "BDA" | "SIDA"));
    let class = |w: &str| matches!(w, "Tool" | "Weapon" | "Resource" | "Consumable" | "Specials" | "Special" | "Block" | "Wearable" | "Wearables");
    if words.len() > 1 && class(words[words.len() - 1]) {
        words.pop();
    }
    if words.is_empty() { own.to_string() } else { words.join(" ") }
}

fn contains(d: &[u8], text: &[u8]) -> bool {
    super::find_bytes(d, text).is_some()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && d[0] == 0 && d.ends_with(&[0; 4]) && d[5..].iter().take(64).any(|b| *b == 0) && contains(d, b"PlayerXPSaveData\0") && contains(d, b"/Script/Skyverse\0")
}

fn slots(b: &mut Builder, group: &str, component: &Node) {
    let d = b.d;
    let mut n = 0;
    for (i, slot) in component.get("Slots").map(Node::items).unwrap_or_default().iter().enumerate() {
        let Some(item) = slot.get("Items").and_then(|i| i.items().first()) else { continue };
        let Some(path) = item.get("BaseData").and_then(|p| text_at(d, p)).filter(|p| !p.is_empty()) else { continue };
        let Some(count) = slot.get("SlotsWithItems").and_then(|v| v.at("IntProperty")) else { continue };
        let key = format!("{}", i + 1);
        b.info(&[group, &key, "Item"], item_name(&path));
        let held = i32_at(d, count).unwrap_or(0).into();
        let most = slot.get("MaxStackCount").and_then(|v| v.at("IntProperty")).and_then(|at| i32_at(d, at)).unwrap_or(0).into();
        // Tools and clothes do not stack, though their slot says 200 as well.
        let piles = held > 1 || path.contains("/Resources") || path.contains("/Food");
        if piles && (1..=most).contains(&held) {
            b.ranged(&[group, &key, "Count"], count, Kind::I32, 1, most);
        } else {
            b.info(&[group, &key, "Count"], held);
        }
        let worn = matches!(item.get("bHasDurability"), Some(Node::Tick(true)));
        if let Some(at) = item.get("Level").and_then(|v| v.at("IntProperty")).filter(|_| worn) {
            let level = i32_at(d, at).unwrap_or(0).into();
            if (0..=TOP_ITEM_LEVEL).contains(&level) {
                b.ranged(&[group, &key, "Level"], at, Kind::I32, 0, TOP_ITEM_LEVEL);
            } else {
                b.info(&[group, &key, "Level"], level);
            }
        }
        n += 1;
    }
    b.info(&["Character", if group == "Bag" { "Slots in use" } else { "Pieces worn" }], n);
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "Not an Everwind player save").into());
    }
    let mut r = Reader { d, at: 1 };
    let list = r.list(0).filter(|_| r.at + 4 == d.len()).ok_or(problem!(CutOff, "This Everwind save is cut short or damaged"))?;
    let mut b = Builder::new(d);
    let component = |name: &str| {
        let all = list.get("Components")?.items();
        let own = all.iter().find(|c| c.get("ComponentName").and_then(|n| text_at(d, n)).as_deref() == Some(name))?;
        own.get("Data")?.get("Data")
    };
    let xp = component("PlayerXpComponent").ok_or(problem!(NoPlayer, "This Everwind save has no character level"))?;
    let level = xp.get("CurrentLevel").and_then(|v| v.at("IntProperty")).ok_or(problem!(NoPlayer, "This Everwind save has no character level"))?;
    let now = i64::from(i32_at(d, level).unwrap_or(0));
    if (1..=TOP_LEVEL).contains(&now) {
        b.ranged(&["Character", "Level"], level, Kind::I32, 1, TOP_LEVEL);
    } else {
        b.info(&["Character", "Level"], now);
    }
    if let Some(n) = xp.get("CurrentXp").and_then(|v| v.at("IntProperty")).and_then(|at| i32_at(d, at)) {
        b.info(&["Character", "Experience"], n);
    }
    for (group, name) in [("Bag", "Inventory"), ("Equipment", "Equipment")] {
        if let Some(c) = component(name) {
            slots(&mut b, group, c);
        }
    }
    Ok(b.finish(KIND, Checksum::None))
}

/// `<save>.sav.meta` holds the CRC-32 of the save.
pub fn companions(path: &Path, bytes: &[u8]) -> Vec<(PathBuf, Vec<u8>)> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sav")) || !looks(bytes) {
        return vec![];
    }
    let mut meta = path.as_os_str().to_owned();
    meta.push(".meta");
    let meta = PathBuf::from(meta);
    let sum = super::sums::crc32(bytes).to_string().into_bytes();
    match std::fs::read(&meta) {
        Ok(old) if old != sum && !old.is_empty() && old.iter().all(u8::is_ascii_digit) => vec![(meta, sum)],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        let mut out = (s.len() as u32 + 1).to_le_bytes().to_vec();
        out.extend(s.as_bytes());
        out.push(0);
        out
    }

    fn property(name: &str, ty: &[&str], flags: u8, body: &[u8]) -> Vec<u8> {
        let mut out = text(name);
        for (i, t) in ty.iter().enumerate() {
            out.extend(text(t));
            out.extend(u32::from(i + 1 < ty.len()).to_le_bytes());
        }
        out.extend((body.len() as u32).to_le_bytes());
        out.push(flags);
        out.extend(body);
        out
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        [parts.concat(), text("None")].concat()
    }

    fn number(name: &str, n: i32) -> Vec<u8> {
        property(name, &["IntProperty"], 0, &n.to_le_bytes())
    }

    fn array(name: &str, rows: &[Vec<u8>]) -> Vec<u8> {
        let body = [&(rows.len() as u32).to_le_bytes()[..], &rows.concat()].concat();
        property(name, &["ArrayProperty", "StructProperty", "Row"], 0, &body)
    }

    fn component(name: &str, class: &str, inner: &[Vec<u8>]) -> Vec<u8> {
        let inner = [&[0][..], &list(inner), &[0; 4]].concat();
        let bytes = [&(inner.len() as u32).to_le_bytes()[..], &inner].concat();
        let class = property("ClassName", &["StructProperty", "TopLevelAssetPath"], 8, &[text("/Script/Skyverse"), text(class)].concat());
        let data = list(&[class, property("Data", &["ArrayProperty", "ByteProperty"], 0, &bytes)]);
        list(&[property("Data", &["StructProperty", "ComponentData"], 0, &data), property("ComponentName", &["StrProperty"], 0, &text(name))])
    }

    fn slot(path: &str, count: i32, level: i32, wears: bool) -> Vec<u8> {
        let worn = property("bHasDurability", &["BoolProperty"], if wears { 0x10 } else { 0 }, &[]);
        let item = list(&[property("BaseData", &["ObjectProperty"], 0, &text(path)), number("Level", level), worn]);
        list(&[array("Items", &[item]), number("SlotsWithItems", count), number("MaxStackCount", 200)])
    }

    fn save() -> Vec<u8> {
        let bag = array("Slots", &[slot("/Game/Data/Items/Resources_1/IDA_2608_00_Copper_Resource.IDA_2608_00_Copper_Resource", 57, 0, false), slot("/Game/Data/Items/Tools_3000+/IDA_3120_0_Axe_Steel_Tool.IDA_3120_0_Axe_Steel_Tool", 1, 3, true)]);
        let parts = [component("Inventory", "InventorySaveData", &[bag]), component("PlayerXpComponent", "PlayerXPSaveData", &[number("CurrentXp", 900), number("CurrentLevel", 12)])];
        [&[0][..], &list(&[array("Components", &parts)]), &[0; 4]].concat()
    }

    #[test]
    fn a_character_and_the_bag_are_read_and_changed() {
        let d = save();
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Character"]["Level"], 12);
        assert_eq!(doc.view["Bag"]["1"]["Item"], "Copper");
        assert_eq!(doc.view["Bag"]["2"]["Item"], "Axe Steel");
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Character/Level", 41.into()).is_err());
        assert!(doc.set("/Bag/1/Count", 201.into()).is_err());
        assert!(!doc.editable.contains_key("/Bag/2/Count"));
        doc.set("/Character/Level", 40.into()).unwrap();
        doc.set("/Bag/1/Count", 200.into()).unwrap();
        doc.set("/Bag/2/Level", 10.into()).unwrap();
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        assert_eq!(again.view["Character"]["Level"], 40);
        assert_eq!(again.view["Bag"]["1"]["Count"], 200);
        assert_eq!(again.view["Bag"]["2"]["Level"], 10);
    }

    #[test]
    fn a_damaged_save_is_refused() {
        let d = save();
        for i in 0..d.len() {
            let _ = parse(&d[..i]);
            let mut e = d.clone();
            e[i] ^= 0xFF;
            let _ = parse(&e);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &save(), 30);
    }
}
