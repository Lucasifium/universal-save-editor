//! Jade Empire: Special Edition saves (`save.sac`).
//!
//! The file is a list of named blocks (`u32 count`, then for each `u32 name length, name,
//! u32 size, data`): one per area visited, then `save.sav` with the player. A block is a
//! variant of BioWare's GFF, "SAV V3.2": a table of structures (type, reference, field count),
//! one of fields (type, label, data), 16-byte labels, field data, field numbers and lists. A
//! structure with one field refers to it directly; one with more refers to a run of field
//! numbers.
//!
//! The game leaves out values that are still 0 (or, for the alignment, in the middle). They are
//! put in here so they can be set, and an unchanged save is written back as it was.
//!
//! Format, limits and names from JadeForge (MIT, Nils Feierabend).

use super::fields::{Builder, Checksum, Kind};
use super::jade_names::{ITEMS, STYLES};
use crate::tree::TreeDoc;

pub const KIND: &str = "Jade Empire save";

const DWORD: u32 = 4;
const INT: u32 = 5;
const STRUCT: u32 = 14;
const LIST: u32 = 15;

/// Values of the player's `Stats` the game may leave out: label, type, value when left out.
const LEFT_OUT: [(&str, u32, u32); 7] = [
    ("Gold", DWORD, 0),
    ("UnassignedPts", DWORD, 0),
    ("Charm", INT, 0),
    ("Intuition", INT, 0),
    ("Intimidate", INT, 0),
    ("Alignment", INT, 128),
    ("HealthBase", DWORD, 0),
];

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn size_at(d: &[u8], at: usize) -> Option<usize> {
    u32_at(d, at).map(|n| n as usize)
}

/// Where the block called `name` starts and how long it is.
fn block(d: &[u8], name: &str) -> Option<(usize, usize)> {
    let mut at = 4;
    for _ in 0..size_at(d, 0)?.min(1000) {
        let n = size_at(d, at)?;
        let called = d.get(at + 4..(at + 4).checked_add(n)?)?;
        at += 4 + n;
        let size = size_at(d, at)?;
        at += 4;
        d.get(at..at.checked_add(size)?)?;
        if called.strip_suffix(&[0]) == Some(name.as_bytes()) {
            return Some((at, size));
        }
        at += size;
    }
    None
}

/// Offsets and sizes in a block's header, as positions in it.
const STRUCTS: usize = 8;
const FIELDS: usize = 16;
const LABELS: usize = 24;
const DATA: usize = 32;
const INDICES: usize = 40;
const LISTS: usize = 48;

/// One block, and where it starts in the file.
#[derive(Clone, Copy)]
struct Gff<'a> {
    b: &'a [u8],
    start: usize,
}

/// A field: its type, and where its 32-bit value or reference is in the block.
type Field = (u32, usize);

impl<'a> Gff<'a> {
    fn player(d: &'a [u8]) -> Option<Self> {
        let (start, size) = block(d, "save.sav")?;
        let b = &d[start..start + size];
        let tables = [(STRUCTS, 12), (FIELDS, 12), (LABELS, 16), (DATA, 1), (INDICES, 1), (LISTS, 1)];
        let fits = |(which, each): (usize, usize)| {
            let end = size_at(b, which)?.checked_add(size_at(b, which + 4)?.checked_mul(each)?)?;
            (end <= b.len()).then_some(())
        };
        (b.starts_with(b"SAV V3.2") && tables.into_iter().all(|t| fits(t).is_some())).then_some(Self { b, start })
    }

    fn head(&self, which: usize) -> Option<usize> {
        size_at(self.b, which)
    }

    fn structure(&self, i: usize) -> Option<usize> {
        (i < self.head(STRUCTS + 4)?).then_some(self.head(STRUCTS)?.checked_add(12 * i)?)
    }

    fn label(&self, i: usize) -> Option<&'a [u8]> {
        let at = self.head(LABELS)?.checked_add(i.checked_mul(16)?)?;
        let l = self.b.get(at..at.checked_add(16)?)?;
        Some(&l[..l.iter().position(|c| *c == 0).unwrap_or(16)])
    }

    /// The field called `name` of the structure `s`.
    fn field(&self, s: usize, name: &str) -> Option<Field> {
        let at = self.structure(s)?;
        let (first, n) = (size_at(self.b, at + 4)?, size_at(self.b, at + 8)?);
        // A structure of a real save has a few dozen fields.
        for k in 0..n.min(512) {
            let i = if n == 1 { first } else { size_at(self.b, self.head(INDICES)?.checked_add(first)?.checked_add(4 * k)?)? };
            let f = self.head(FIELDS)?.checked_add(i.checked_mul(12)?)?;
            if self.label(size_at(self.b, f + 4)?)? == name.as_bytes() {
                return Some((u32_at(self.b, f)?, f + 8));
            }
        }
        None
    }

    fn inside(&self, s: usize, name: &str) -> Option<usize> {
        let (kind, at) = self.field(s, name)?;
        (kind == STRUCT).then(|| size_at(self.b, at))?
    }

    fn list(&self, s: usize, name: &str) -> Vec<usize> {
        let read = || {
            let (kind, at) = self.field(s, name)?;
            let at = self.head(LISTS)?.checked_add(size_at(self.b, at)?)?;
            let n = size_at(self.b, at).filter(|n| kind == LIST && *n <= 4096)?;
            let all = self.b.get(at + 4..(at + 4).checked_add(n.checked_mul(4)?)?)?;
            Some(all.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize).collect())
        };
        read().unwrap_or_default()
    }

    /// A number kept in the field itself.
    fn number(&self, s: usize, name: &str) -> Option<u32> {
        self.field(s, name).filter(|f| f.0 <= INT).and_then(|f| u32_at(self.b, f.1))
    }

    fn text(&self, s: usize, name: &str) -> Option<String> {
        let (_, at) = self.field(s, name).filter(|f| f.0 == 10)?;
        let at = self.head(DATA)?.checked_add(size_at(self.b, at)?)?;
        let t = self.b.get(at + 4..(at + 4).checked_add(size_at(self.b, at)?)?)?;
        Some(String::from_utf8_lossy(t).into_owned())
    }
}

/// The file with the values the game left out of the player's `Stats` put in.
fn filled(d: &[u8]) -> Option<Vec<u8>> {
    let g = Gff::player(d)?;
    let stats = g.inside(g.inside(0, "PlayerCreature")?, "Stats")?;
    let missing: Vec<_> = LEFT_OUT.iter().filter(|(l, ..)| g.field(stats, l).is_none()).collect();
    let at = g.structure(stats)?;
    let (first, n) = (size_at(g.b, at + 4)?, size_at(g.b, at + 8)?);
    if missing.is_empty() || n < 2 {
        return Some(d.to_vec());
    }
    let (fields, labels) = (g.head(FIELDS + 4)?, g.head(LABELS + 4)?);
    let (mut new_fields, mut new_labels, mut numbers) = (vec![], vec![], vec![]);
    for (i, (name, kind, value)) in missing.iter().enumerate() {
        let label = match (0..labels).find(|l| g.label(*l) == Some(name.as_bytes())) {
            Some(l) => l,
            None => {
                let mut l = name.as_bytes().to_vec();
                l.resize(16, 0);
                new_labels.extend(l);
                labels + new_labels.len() / 16 - 1
            }
        };
        for v in [*kind, label as u32, *value] {
            new_fields.extend(v.to_le_bytes());
        }
        numbers.extend(((fields + i) as u32).to_le_bytes());
    }
    let end = first + 4 * n;
    let mut b = g.b.to_vec();
    let mut set = |at: usize, v: usize| b[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    set(at + 8, n + missing.len());
    // The runs of field numbers after this one move up.
    for s in 0..g.head(STRUCTS + 4)? {
        let at = g.structure(s)?;
        let (r, n) = (size_at(g.b, at + 4)?, size_at(g.b, at + 8)?);
        if n > 1 && r >= end {
            set(at + 4, r + numbers.len());
        }
    }
    set(FIELDS + 4, fields + missing.len());
    set(LABELS + 4, labels + new_labels.len() / 16);
    set(INDICES + 4, g.head(INDICES + 4)? + numbers.len());
    let mut moved = 0;
    for (which, more) in [(FIELDS, new_fields.len()), (LABELS, new_labels.len()), (DATA, 0), (INDICES, numbers.len()), (LISTS, 0)] {
        set(which, g.head(which)? + moved);
        moved += more;
    }
    // From the back, so the places before stay right.
    for (at, new) in [
        (g.head(INDICES)?.checked_add(end)?, numbers),
        (g.head(LABELS)?.checked_add(16 * labels)?, new_labels),
        (g.head(FIELDS)?.checked_add(12 * fields)?, new_fields),
    ] {
        if at > b.len() {
            return None;
        }
        b.splice(at..at, new);
    }
    let mut out = d[..g.start - 4].to_vec();
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(&b);
    out.extend(&d[g.start + g.b.len()..]);
    Some(out)
}

fn put_back(original: &[u8], edited: &[u8]) -> Vec<u8> {
    match filled(original) {
        Some(f) if f == edited => original.to_vec(),
        _ => edited.to_vec(),
    }
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0).is_some_and(|n| (1..1000).contains(&n)) && u32_at(d, 4).is_some_and(|n| (5..260).contains(&n)) && Gff::player(d).is_some()
}

/// The player models: row of the game's appearance table, name.
const LOOKS: [(u64, &str); 7] =
    [(0, "Wu the Lotus Blossom"), (5, "Furious Ming"), (7, "Tiger Shen"), (2, "Radiant Jen Zi"), (3, "Scholar Ling"), (6, "Lu the Prodigy"), (8, "Monk Zeng")];

const FOLLOWERS: [(&str, &str); 12] = [
    ("j00h_dstar", "Dawn Star"),
    ("j00h_ho", "Henpecked Hou"),
    ("j00h_sky", "Sky"),
    ("j00h_sfox", "Silk Fox"),
    ("j00h_zu", "Sagacious Zu"),
    ("j00h_wflower", "Wild Flower"),
    ("j00h_chaika", "Chai Ka"),
    ("j00h_yazhen", "Ya Zhen"),
    ("j00h_bwind", "Black Whirlwind"),
    ("j00h_kang", "Kang the Mad"),
    ("j00h_dhand", "Death's Hand"),
    ("j00h_abbot", "Abbot Song"),
];

pub fn parse(original: &[u8]) -> Option<TreeDoc> {
    if !looks(original) {
        return None;
    }
    let d = filled(original)?;
    let g = Gff::player(&d)?;
    let player = g.inside(0, "PlayerCreature")?;
    let stats = g.inside(player, "Stats")?;
    let mut b = Builder::new(&d);
    b.inside(original, put_back);
    if let Some(name) = g.text(player, "FirstName") {
        b.info(&["Character", "Name"], name);
    }
    let mut number = |path: &[&str], s: usize, name: &str, lo: i64, hi: i64| {
        if let Some((kind, at)) = g.field(s, name) {
            let kind = match kind {
                0..=3 | DWORD => Kind::U32,
                INT => Kind::I32,
                8 => Kind::F32Int,
                _ => return,
            };
            b.ranged(path, g.start + at, kind, lo, hi);
        }
    };
    number(&["Character", "Level"], player, "Level", 1, 32);
    number(&["Character", "Experience"], player, "CurrentXP", 0, 1_000_000);
    for (label, name, lo, hi) in [
        ("Silver", "Gold", 0, 99_999_999),
        ("Unspent attribute points", "UnassignedPts", 0, 97),
        ("Health", "Health", 1, 9999),
        ("Health (maximum)", "HealthBase", 1, 9999),
        ("Chi", "Chi", 0, 9999),
        ("Chi (maximum)", "ChiBase", 0, 9999),
        ("Body", "Body", 1, 255),
        ("Mind", "Mind", 1, 255),
        ("Spirit", "Spirit", 1, 255),
        ("Charm", "Charm", 0, 255),
        ("Intuition", "Intuition", 0, 255),
        ("Intimidation", "Intimidate", 0, 255),
        ("Alignment (0 Closed Fist, 255 Open Palm)", "Alignment", 0, 255),
    ] {
        number(&["Character", label], stats, name, lo, hi);
    }
    if let Some(focus) = g.inside(stats, "Focus") {
        number(&["Character", "Focus"], focus, "STAT_CUR", 0, 9999);
        number(&["Character", "Focus (maximum)"], focus, "STAT_MAX", 0, 9999);
    }
    if let Some(p) = g.inside(player, "Progress") {
        number(&["Character", "Enemies defeated"], p, "Kills", 0, i32::MAX.into());
    }
    if let Some((_, at)) = g.field(player, "PlayerOrigApp").filter(|f| f.0 == INT) {
        let looks: Vec<(String, u64)> = LOOKS.iter().map(|(v, n)| (n.to_string(), *v)).collect();
        b.pick(&["Character", "Appearance"], g.start + at, Kind::U32, &looks);
        // The two differ while the player is in another form.
        if let Some((_, now)) = g.field(stats, "Appearance").filter(|f| u32_at(g.b, f.1) == u32_at(g.b, at)) {
            b.mirror(&["Character", "Appearance"], g.start + now);
        }
    }
    if let Some(chapter) = g.inside(0, "Campaign").and_then(|c| g.number(c, "Chapter")) {
        b.info(&["Character", "Chapter"], chapter);
    }
    if let Some((_, at)) = g.inside(player, "Amulet").and_then(|a| g.field(a, "Type")).filter(|f| f.0 <= INT) {
        let sockets = [("3", 1), ("5", 2), ("7", 4)].map(|(n, v)| (n.to_string(), v));
        b.pick(&["Character", "Amulet sockets"], g.start + at, Kind::U32, &sockets);
    }
    let style = |id: u32| STYLES.iter().find(|s| s.0 == id).map_or_else(|| format!("Style {id}"), |s| s.1.to_string());
    for s in g.list(stats, "Styles") {
        let Some(id) = g.number(s, "StyleId") else { continue };
        let name = style(id);
        b.info(&["Styles", &name, "Level"], g.number(s, "StyleLevel").unwrap_or(1));
        if let Some((8, at)) = g.field(s, "TimeSpentInStyle") {
            b.ranged(&["Styles", &name, "Time used (seconds)"], g.start + at, Kind::F32Int, 0, 9_999_999);
        }
    }
    if let Some(h) = g.inside(player, "Henchmen") {
        for f in g.list(h, "HenchList") {
            // Only those who have joined have a state.
            let (Some(id), Some(_)) = (g.text(f, "BaseResref"), g.number(f, "State")) else { continue };
            let Some((_, name)) = FOLLOWERS.iter().find(|x| x.0 == id) else { continue };
            if let Some((0..=INT, at)) = g.field(f, "Level") {
                b.ranged(&["Followers", name, "Level"], g.start + at, Kind::U32, 1, 32);
            }
            if let Some((8, at)) = g.field(f, "CombatTime") {
                b.info(&["Followers", name, "Time fought (seconds)"], f32::from_bits(u32_at(g.b, at)?) as i64 / 1000);
            }
        }
    }
    let item = |id: u32| ITEMS.iter().find(|i| u32::from(i.0) == id).map_or_else(|| format!("Item {id}"), |i| i.1.to_string());
    for i in g.list(player, "ItemList") {
        let Some(id) = g.number(i, "ItemId") else { continue };
        let kind = match g.number(i, "Type") {
            Some(1) => "Gem",
            Some(4) => "Style or power",
            Some(5 | 7) => "Weapon",
            Some(6) => "Quest item",
            Some(8) => "Technique",
            _ => "Other",
        };
        b.info(&["Carried", &item(id), "Kind"], kind);
    }
    let amulet = g.inside(player, "Amulet").map(|a| g.list(a, "OpenGemsList")).unwrap_or_default();
    for (places, place) in [(g.list(player, "Gems"), "Bag"), (amulet, "Amulet")] {
        for (n, e) in places.into_iter().enumerate() {
            let gem = g.inside(e, "Gem").unwrap_or(e);
            if let Some(id) = g.number(gem, "ItemID").filter(|id| *id != 0) {
                b.info(&["Gems", &format!("{place} {}", n + 1), "Gem"], item(id));
            }
        }
    }
    Some(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// A block whose player has a few statistics, but no gold or alignment.
    fn sample() -> Vec<u8> {
        let labels = ["PlayerCreature", "Stats", "Level", "Body", "Mind"];
        // Root > PlayerCreature { Stats { Body 7, Mind 5 }, Level 3 }, with Stats' run of field
        // numbers before its owner's.
        let structs = [[u32::MAX, 0, 1], [0, 8, 2], [0, 0, 2]];
        let fields = [[STRUCT, 0, 1], [STRUCT, 1, 2], [0, 2, 3], [DWORD, 3, 7], [DWORD, 4, 5]];
        let numbers = [3u32, 4, 1, 2];
        let mut body = vec![];
        for w in structs.iter().chain(&fields).flatten() {
            body.extend(w.to_le_bytes());
        }
        for l in labels {
            let mut l = l.as_bytes().to_vec();
            l.resize(16, 0);
            body.extend(l);
        }
        for n in numbers {
            body.extend(n.to_le_bytes());
        }
        let mut b = b"SAV V3.2".to_vec();
        for w in [56u32, 3, 92, 5, 152, 5, 232, 0, 232, 16, 248, 0] {
            b.extend(w.to_le_bytes());
        }
        b.extend(body);
        let mut out = 1u32.to_le_bytes().to_vec();
        out.extend(9u32.to_le_bytes());
        out.extend(b"save.sav\0");
        out.extend((b.len() as u32).to_le_bytes());
        out.extend(b);
        out
    }

    #[test]
    fn values_left_out_can_be_set() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view.pointer("/Character/Silver"), Some(&Value::from(0)));
        doc.set("/Character/Silver", Value::from(5000)).unwrap();
        doc.set("/Character/Body", Value::from(20)).unwrap();
        let out = doc.to_bytes().unwrap();
        let again = parse(&out).unwrap();
        for (path, v) in [("Silver", 5000), ("Body", 20), ("Mind", 5), ("Level", 3), ("Alignment (0 Closed Fist, 255 Open Palm)", 128)] {
            assert_eq!(again.view.pointer(&format!("/Character/{path}")), Some(&Value::from(v)), "{path}");
        }
        assert_eq!(again.to_bytes().unwrap(), out);
    }

    #[test]
    fn damaged_files_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        for i in 0..d.len() {
            for x in [0xFF, 0x80, 1] {
                let mut bad = d.clone();
                bad[i] ^= x;
                let _ = parse(&bad).map(|doc| doc.to_bytes());
            }
        }
    }

    /// `JADE_SAVES=folder cargo test --lib jade_real_saves -- --ignored`
    #[test]
    #[ignore]
    fn jade_real_saves() {
        for (n, e) in std::fs::read_dir(std::env::var("JADE_SAVES").unwrap()).unwrap().enumerate() {
            let path = e.unwrap().path().join("save.sac");
            let d = std::fs::read(&path).unwrap();
            let mut doc = parse(&d).unwrap();
            assert!(doc.to_bytes().unwrap() == d);
            if n % 20 == 0 {
                println!("{}", doc.view);
            }
            for (p, v) in [("Silver", 77_777), ("Alignment (0 Closed Fist, 255 Open Palm)", 10), ("Charm", 9), ("Unspent attribute points", 12)] {
                doc.set(&format!("/Character/{p}"), Value::from(v)).unwrap();
            }
            let out = doc.to_bytes().unwrap();
            let again = parse(&out).unwrap();
            assert_eq!(again.view, doc.view);
            assert!(filled(&out).unwrap() == out);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(), 30);
    }
}
