//! UFO: Aftermath and UFO: Aftershock saves (`.vfs`): a small file system in one file, with an
//! MD5 over it. Aftermath keeps a few text files in it, Aftershock one big text packed in pieces
//! of 50,000 bytes. The games put the files one behind the other, and so does this.

use crate::tree::{Backend, TreeDoc};
use base64::Engine;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use md5::Digest;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::ops::Range;
use std::sync::Arc;

pub const AFTERMATH: &str = "UFO: Aftermath save";
pub const AFTERSHOCK: &str = "UFO: Aftershock save";

/// Version 1.0, then the size of a block, how many there can be and how many files.
const MAGIC: &[u8] = &[0, 0, 0x80, 0x3F];
/// The most a packed piece holds. The number is in the head as well.
const PIECE: usize = 50_000;
const SUM: Range<usize> = 0x1C..0x2C;
/// How many blocks are in use. The table with two numbers for each block follows.
const USED: usize = 0x130;
const BLOCKS: usize = USED + 4;
/// A name of 64 bytes and six numbers.
const ENTRY: usize = 88;
/// The most a file may unpack to.
const MOST: usize = 1 << 28;

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    super::spans::u32_at(d, at).map(|n| n as usize)
}

#[derive(Clone, Debug)]
struct File {
    name: String,
    /// Where the file's entry is.
    entry: usize,
    data: Range<usize>,
}

#[derive(Clone, Debug)]
struct Disk {
    block: usize,
    /// How many blocks the table has room for.
    room: usize,
    /// Where the first block starts.
    start: usize,
    files: Vec<File>,
}

/// Reads the list of files. They have to follow each other without a gap up to the end.
fn disk(d: &[u8]) -> Option<Disk> {
    (d.starts_with(MAGIC) && u32_at(d, 0x18)? == PIECE).then_some(())?;
    let (block, room, entries) = (u32_at(d, 4)?, u32_at(d, 8)?, u32_at(d, 12)?);
    ((16..=1 << 20).contains(&block) && (1..=1 << 20).contains(&room) && (1..=1 << 12).contains(&entries)).then_some(())?;
    let list = BLOCKS + 8 * room;
    let start = list + ENTRY * entries;
    let (mut files, mut next) = (vec![], 0);
    for entry in (list..start).step_by(ENTRY) {
        let bytes = d.get(entry..entry + ENTRY)?;
        if bytes.iter().all(|b| *b == 0) {
            continue;
        }
        let name = std::str::from_utf8(bytes[..64].split(|b| *b == 0).next()?).ok()?;
        let (first, size) = (u32_at(d, entry + 76)?, u32_at(d, entry + 80)?);
        let blocks = size.div_ceil(block).max(1);
        (first == next + 1 && next + blocks <= room).then_some(())?;
        let at = start + next * block;
        d.get(at..at.checked_add(size)?)?;
        files.push(File { name: name.into(), entry, data: at..at + size });
        next += blocks;
    }
    (u32_at(d, USED)? == next && d.len() == start + next * block).then_some(Disk { block, room, start, files })
}

/// The file that holds the values, by the name it has in either game.
fn game(disk: &Disk) -> Option<&'static str> {
    let has = |name: &str| disk.files.iter().any(|f| f.name == name);
    match () {
        () if has("strat_game") => Some(AFTERSHOCK),
        () if has("crew.txt") && has("store.txt") => Some(AFTERMATH),
        () => None,
    }
}

pub fn looks(d: &[u8]) -> bool {
    disk(d).is_some_and(|disk| game(&disk).is_some())
}

/// A packed file is pieces with their size in front.
fn unpack(mut d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    while !d.is_empty() {
        let size = u32_at(d, 0)?;
        let piece = d.get(4..size.checked_add(4)?)?;
        let before = out.len();
        ZlibDecoder::new(piece).take(PIECE as u64 + 1).read_to_end(&mut out).ok()?;
        (out.len() - before <= PIECE).then_some(())?;
        d = &d[4 + size..];
        (out.len() <= MOST).then_some(())?;
    }
    Some(out)
}

fn pack(d: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    for piece in d.chunks(PIECE) {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(piece).map_err(|e| e.to_string())?;
        let small = z.finish().map_err(|e| e.to_string())?;
        out.extend((small.len() as u32).to_le_bytes());
        out.extend(small);
    }
    Ok(out)
}

/// A number in one of the text files, and the least and most that may go there.
#[derive(Clone, Debug)]
struct Place {
    file: usize,
    at: Range<usize>,
    least: i64,
    most: i64,
}

#[derive(Clone, Debug)]
struct Altar {
    save: Arc<Vec<u8>>,
    disk: Disk,
    /// The files that were read, by their number, as text.
    texts: Arc<HashMap<usize, Vec<u8>>>,
    packed: bool,
    places: Vec<Place>,
}

impl Backend for Altar {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        if changes.is_empty() {
            return Ok((*self.save).clone());
        }
        let mut todo = vec![];
        for (i, v) in changes {
            todo.push((&self.places[*i], v.as_i64().ok_or("expected a whole number")?));
        }
        // From the back, so the places in front stay where they are.
        todo.sort_by_key(|(p, _)| std::cmp::Reverse(p.at.start));
        let disk = &self.disk;
        let mut head = self.save[..disk.start].to_vec();
        head[BLOCKS..BLOCKS + 8 * disk.room].fill(0);
        let (mut body, mut next) = (vec![], 0usize);
        let too_big = |_| "The save is too big";
        for (i, file) in disk.files.iter().enumerate() {
            let old = &self.save[file.data.clone()];
            let mut put = |at: usize, n: usize| u32::try_from(n).map_err(too_big).map(|n| head[at..at + 4].copy_from_slice(&n.to_le_bytes()));
            let mine: Vec<_> = todo.iter().filter(|(p, _)| p.file == i).collect();
            let new = if mine.is_empty() {
                old.to_vec()
            } else {
                let mut text = self.texts[&i].clone();
                for (p, n) in mine {
                    text.splice(p.at.clone(), n.to_string().into_bytes());
                }
                if self.packed {
                    put(file.entry + 84, text.len())?;
                    pack(&text)?
                } else {
                    text
                }
            };
            let blocks = new.len().div_ceil(disk.block).max(1);
            if next + blocks > disk.room {
                return Err("The save is too big".into());
            }
            put(file.entry + 76, next + 1)?;
            put(file.entry + 80, new.len())?;
            for b in next..next + blocks {
                put(BLOCKS + 8 * b, 1)?;
                put(BLOCKS + 8 * b + 4, if b + 1 == next + blocks { u32::MAX as usize } else { b + 2 })?;
            }
            next += blocks;
            body.extend(new);
            body.resize(next * disk.block, 0);
        }
        head[USED..USED + 4].copy_from_slice(&(next as u32).to_le_bytes());
        head.extend(body);
        let sum = md5::Md5::digest(&head[SUM.end..]);
        head[SUM].copy_from_slice(&sum);
        Ok(head)
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        let Place { least, most, .. } = self.places[leaf];
        match v.as_i64() {
            Some(n) if (least..=most).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number between {least} and {most}")),
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// The lines of a text without the space around them, and where each one starts.
fn lines(d: &[u8]) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    d.split(|b| *b == b'\n').filter_map(move |line| {
        let start = at;
        at += line.len() + 1;
        let line = std::str::from_utf8(line).ok()?.trim_end();
        let text = line.trim_start();
        Some((start + line.len() - text.len(), text))
    })
}

/// The number behind these words at the start of a line.
fn number(start: usize, line: &str, words: &str) -> Option<(i64, Range<usize>)> {
    let text = line.strip_prefix(words)?.strip_prefix(' ')?;
    let n: i64 = text.parse().ok()?;
    let at = start + line.len() - text.len();
    (n.to_string() == text).then_some((n, at..at + text.len()))
}

fn quoted<'a>(line: &'a str, words: &str) -> Option<&'a str> {
    line.strip_prefix(words)?.strip_prefix(" \"")?.strip_suffix('"')
}

#[derive(Default)]
struct Shown {
    view: Map<String, Value>,
    editable: HashMap<String, usize>,
    places: Vec<Place>,
}

impl Shown {
    /// The number of the row that comes next in a list.
    fn row(&self, list: &str) -> usize {
        self.view.get(list).and_then(Value::as_array).map_or(0, Vec::len)
    }

    fn list(&mut self, list: &str, row: Map<String, Value>) {
        if let Some(all) = self.view.entry(list).or_insert_with(|| json!([])).as_array_mut() {
            all.push(row.into());
        }
    }

    fn edit(&mut self, path: String, file: usize, (n, at): (i64, Range<usize>), least: i64, most: i64) -> Value {
        // A second value with the same name stands in for the first.
        self.editable.remove(&path);
        if (least..=most).contains(&n) {
            self.editable.insert(path, self.places.len());
            self.places.push(Place { file, at, least, most });
        }
        n.into()
    }
}

/// `store.txt`: items the player knows about have AVAILABLE behind them.
fn aftermath_store(s: &mut Shown, file: usize, d: &[u8]) {
    let (mut amount, mut item) = (None, "");
    for (at, line) in lines(d) {
        match line {
            "STORED_ITEM" => (amount, item) = (None, ""),
            "AVAILABLE" => {
                if let Some(n) = amount.take().filter(|_| !item.is_empty()) {
                    let path = format!("/Storage/{}/Amount", s.row("Storage"));
                    let n = s.edit(path, file, n, 0, 999);
                    s.list("Storage", Map::from_iter([("Item".into(), item.into()), ("Amount".into(), n)]));
                }
            }
            _ => {
                amount = number(at, line, "AMMOUNT").or(amount);
                item = quoted(line, "TEMPLATE").unwrap_or(item);
            }
        }
    }
}

const STATS: [(&str, &str); 7] = [
    ("CHARACTER STRENGTH", "Strength"),
    ("AGILITY", "Agility"),
    ("DEXTERITY", "Dexterity"),
    ("WILLPOWER", "Willpower"),
    ("INTELLIGENCE", "Intelligence"),
    ("PERCEPTION", "Perception"),
    ("EXPERIENCE", "Experience"),
];

/// `crew.txt`: one block for each soldier.
fn aftermath_crew(s: &mut Shown, file: usize, d: &[u8]) {
    let mut row = Map::new();
    for (at, line) in lines(d) {
        match line {
            "SOLDIER" => row.clear(),
            "END_OF_SOLDIER" if row.contains_key("Name") => s.list("Soldiers", std::mem::take(&mut row)),
            _ => {
                if let Some(name) = quoted(line, "NAME").filter(|_| row.is_empty()) {
                    row.insert("Name".into(), name.into());
                }
                for (words, label) in STATS {
                    if let Some(n) = number(at, line, words).filter(|_| !row.is_empty() && !row.contains_key(label)) {
                        let most = if label == "Experience" { 1_000_000 } else { 6 };
                        let path = format!("/Soldiers/{}/{label}", s.row("Soldiers"));
                        let n = s.edit(path, file, n, 0, most);
                        row.insert(label.into(), n);
                    }
                }
            }
        }
    }
}

/// The text the player sees is kept as base64 of UTF-16.
fn wide(s: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(s).ok()?;
    String::from_utf16(&bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()).ok()
}

/// The whole campaign as lines of a name, a type and a value.
fn aftershock(s: &mut Shown, file: usize, d: &[u8]) {
    const RESOURCES: [(&str, &str); 3] = [("human INT", "Human"), ("cyborg INT", "Cyborg"), ("psionic INT", "Psionic")];
    // Items a soldier carries look like the ones in the store, so only names behind a count are taken.
    let (mut part, mut count, mut row) = ("", None, Map::new());
    for (at, line) in lines(d) {
        match line {
            "resourcePool Resources RECORD" => part = "resources",
            "store Store RECORD" => part = "store",
            "barracks Barracks RECORD" => part = "barracks",
            "END_OF_Resources" | "END_OF_Store" | "END_OF_Barracks" => part = "",
            _ => {}
        }
        match part {
            "resources" => {
                for (words, label) in RESOURCES {
                    if let Some(n) = number(at, line, words) {
                        let n = s.edit(format!("/Resources/{label}"), file, n, 0, 1_000_000_000);
                        if let Some(map) = s.view.entry("Resources").or_insert_with(|| json!({})).as_object_mut() {
                            map.insert(label.into(), n);
                        }
                    }
                }
            }
            "store" => {
                if line == "StoreItem RECORD" {
                    count = None;
                } else if let Some(n) = number(at, line, "count INT") {
                    count = Some(n);
                } else if let Some(item) = quoted(line, "itemTemplateStringId STR") {
                    if let Some(n) = count.take() {
                        let path = format!("/Storage/{}/Amount", s.row("Storage"));
                        let n = s.edit(path, file, n, 0, 2_000_000_000);
                        s.list("Storage", Map::from_iter([("Item".into(), item.into()), ("Amount".into(), n)]));
                    }
                }
            }
            "barracks" => match line {
                "StratUnit RECORD" => row.clear(),
                "END_OF_StratUnit" if row.contains_key("Name") => s.list("Soldiers", std::mem::take(&mut row)),
                _ => {
                    if let Some(name) = quoted(line, "name STR").filter(|_| row.is_empty()) {
                        row.insert("Name".into(), name.into());
                    } else if let Some(nick) = quoted(line, "nick STR").filter(|_| row.len() == 1) {
                        row.insert("Nickname".into(), wide(nick).unwrap_or_default().into());
                    } else if let Some((n, _)) = number(at, line, "currentLevel INT").filter(|_| !row.is_empty()) {
                        row.insert("Level".into(), n.into());
                    } else if let Some(n) = number(at, line, "experience INT").filter(|_| !row.is_empty() && !row.contains_key("Experience")) {
                        let path = format!("/Soldiers/{}/Experience", s.row("Soldiers"));
                        let n = s.edit(path, file, n, 0, 100_000_000);
                        row.insert("Experience".into(), n);
                    }
                }
            },
            _ => {}
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let disk = disk(d).ok_or("the list of files can't be read")?;
    let kind = game(&disk).ok_or("not one of these games")?;
    if md5::Md5::digest(&d[SUM.end..])[..] != d[SUM] {
        return Err("the checksum doesn't fit".into());
    }
    let packed = kind == AFTERSHOCK;
    let (mut s, mut texts) = (Shown::default(), HashMap::new());
    for (i, file) in disk.files.iter().enumerate() {
        let bytes = &d[file.data.clone()];
        let read: fn(&mut Shown, usize, &[u8]) = match file.name.as_str() {
            "strat_game" => aftershock,
            "store.txt" if !packed => aftermath_store,
            "crew.txt" if !packed => aftermath_crew,
            _ => continue,
        };
        let text = if packed { unpack(bytes).ok_or("the save can't be unpacked")? } else { bytes.to_vec() };
        read(&mut s, i, &text);
        texts.insert(i, text);
    }
    if s.places.is_empty() {
        return Err("nothing in this save can be changed".into());
    }
    let backend = Altar { save: Arc::new(d.to_vec()), disk, texts: Arc::new(texts), packed, places: s.places };
    Ok(TreeDoc::new(s.view.into(), s.editable, kind, Box::new(backend)).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Puts files into a save the way the games do.
    fn save(block: usize, files: &[(&str, &[u8])], packed: bool) -> Vec<u8> {
        let (room, entries) = (40, 4);
        let start = BLOCKS + 8 * room + ENTRY * entries;
        let mut d = vec![0; start];
        d[..4].copy_from_slice(MAGIC);
        let (mut next, mut body) = (0, vec![]);
        for (at, n) in [(4, block), (8, room), (12, entries), (0x14, 64), (0x18, PIECE), (0x2C, 0x100)] {
            d[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        for (i, (name, text)) in files.iter().enumerate() {
            let entry = BLOCKS + 8 * room + ENTRY * i;
            let data = if packed { pack(text).unwrap() } else { text.to_vec() };
            let blocks = data.len().div_ceil(block);
            d[entry..entry + name.len()].copy_from_slice(name.as_bytes());
            for (at, n) in [(68, 9), (76, next + 1), (80, data.len()), (84, if packed { text.len() } else { 0 })] {
                d[entry + at..entry + at + 4].copy_from_slice(&(n as u32).to_le_bytes());
            }
            for b in next..next + blocks {
                let to = if b + 1 == next + blocks { u32::MAX } else { b as u32 + 2 };
                d[BLOCKS + 8 * b..][..8].copy_from_slice(&[1u32.to_le_bytes(), to.to_le_bytes()].concat());
            }
            next += blocks;
            body.extend(data);
            body.resize(next * block, 0);
        }
        d[USED..USED + 4].copy_from_slice(&(next as u32).to_le_bytes());
        d.extend(body);
        let sum = md5::Md5::digest(&d[SUM.end..]);
        d[SUM].copy_from_slice(&sum);
        d
    }

    const STORE: &str = "#!TXT#SaveStoreFile#\r\nSTORE\r\n  STORED_ITEM\r\n    AMMOUNT 9\r\n    TEMPLATE \"P-COLT\"\r\n    AVAILABLE\r\n  END_OF_STORED_ITEM\r\n  STORED_ITEM\r\n    AMMOUNT 0\r\n    TEMPLATE \"RG-HIVE\"\r\n    UNAVAILABLE\r\n  END_OF_STORED_ITEM\r\nEND_OF_STORE";
    const CREW: &str = "CREW\r\n  SOLDIER\r\n    UNIT_ID 1\r\n    NAME \"Ann Lee\"\r\n    CHARACTER STRENGTH 3\r\n    AGILITY 2\r\n    EXPERIENCE 900\r\n  END_OF_SOLDIER\r\nEND_OF_CREW";
    const GAME: &str = "StratGame RECORD\r\n  geosphere Geosphere RECORD\r\n    resourcePool Resources RECORD\r\n      human INT 500\r\n      cyborg INT 0\r\n    END_OF_Resources\r\n  store Store RECORD\r\n    StoreItem RECORD\r\n      count INT 12\r\n      Item Item RECORD\r\n        itemTemplateStringId STR \"Medikit\"\r\n        itemTemplateStringId STR \"Part\"\r\n    END_OF_StoreItem\r\n  END_OF_Store\r\n  barracks Barracks RECORD\r\n    StratUnit RECORD\r\n      name STR \"Ann Lee\"\r\n      nick STR \"QQBCAA==\"\r\n      character Character RECORD\r\n\t  experience INT 77\r\n\t  currentLevel INT 2\r\n      END_OF_Character\r\n      name STR \"Backpack\"\r\n    END_OF_StratUnit\r\n  END_OF_Barracks\r\nEND_OF_StratGame";

    #[test]
    fn aftermath_files_grow_into_the_next_block() {
        // The store fills its blocks to the last byte.
        let d = save(STORE.len() / 2, &[("version.txt", b"1.9"), ("store.txt", STORE.as_bytes()), ("crew.txt", CREW.as_bytes())], false);
        assert_eq!(STORE.len() % 2, 0);
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, AFTERMATH);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view, json!({"Storage": [{"Item": "P-COLT", "Amount": 9}], "Soldiers": [{"Name": "Ann Lee", "Strength": 3, "Agility": 2, "Experience": 900}]}));
        assert!(doc.set("/Storage/0/Amount", 1000.into()).is_err());
        assert!(doc.set("/Soldiers/0/Strength", 7.into()).is_err());
        doc.set("/Storage/0/Amount", 999.into()).unwrap();
        doc.set("/Soldiers/0/Experience", 5.into()).unwrap();
        let store = STORE.replace("AMMOUNT 9\r", "AMMOUNT 999\r");
        let crew = CREW.replace("900", "5");
        let want = save(STORE.len() / 2, &[("version.txt", b"1.9"), ("store.txt", store.as_bytes()), ("crew.txt", crew.as_bytes())], false);
        assert_eq!(want.len(), d.len() + STORE.len() / 2);
        assert_eq!(doc.to_bytes().unwrap(), want);
    }

    #[test]
    fn aftershock_is_packed_again() {
        let long = format!("{GAME}{}", "\r\n  filler INT 1".repeat(5000));
        let d = save(64, &[("info", b"SAVE_INFO"), ("strat_game", long.as_bytes())], true);
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.kind_name, AFTERSHOCK);
        assert_eq!(doc.to_bytes().unwrap(), d);
        let want = json!({"Resources": {"Human": 500, "Cyborg": 0}, "Storage": [{"Item": "Medikit", "Amount": 12}], "Soldiers": [{"Name": "Ann Lee", "Nickname": "AB", "Experience": 77, "Level": 2}]});
        assert_eq!(doc.view, want);
        doc.set("/Resources/Human", 1_000_000.into()).unwrap();
        doc.set("/Storage/0/Amount", 40.into()).unwrap();
        doc.set("/Soldiers/0/Experience", 80.into()).unwrap();
        let long = long.replace("human INT 500", "human INT 1000000").replace("count INT 12", "count INT 40").replace("INT 77", "INT 80");
        assert_eq!(doc.to_bytes().unwrap(), save(64, &[("info", b"SAVE_INFO"), ("strat_game", long.as_bytes())], true));
    }

    #[test]
    fn a_damaged_save_is_not_opened() {
        let d = save(64, &[("store.txt", STORE.as_bytes()), ("crew.txt", CREW.as_bytes())], false);
        for end in 0..d.len() {
            assert!(!looks(&d[..end]));
        }
        let mut other = d.clone();
        *other.last_mut().unwrap() ^= 1;
        assert!(parse(&other).is_err());
    }
}
