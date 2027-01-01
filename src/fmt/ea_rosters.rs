//! EA Sports saves of the early 2000s that are a "DB" table file: NFL Street, NFL Street 2 and the
//! rosters of NCAA Football 2003.
//!
//! The file starts with "DB", a format number (7 or 8), its byte order (1 is big-endian), its
//! length at 8 and the table count at 16. Format 8 follows that with a checksum of these 20
//! bytes. Then come the tables, each a four-letter name and where it starts, counted from the
//! end of the list. A table opens with its record length in bytes, record count and field count,
//! then its fields: type, first bit, four-letter name, width in bits. Names are reversed in
//! big-endian files. Little-endian files count a record's bits from the lowest of the first byte,
//! big-endian ones from the highest.
//!
//! Every checksum is a CRC-32 with the highest bit first, started from all ones: of each table's
//! records (format 7: of the whole table), kept right after them.

use super::fields::{unique, Builder, Checksum, Kind};
use super::sums::crc32_msb;
use crate::tree::TreeDoc;

pub const KIND_STREET: &str = "NFL Street save";
pub const KIND_STREET_2: &str = "NFL Street 2 save";
pub const KIND_NCAA: &str = "NCAA Football 2003 roster";

struct Field {
    name: [u8; 4],
    text: bool,
    bit: usize,
    width: usize,
}

struct Table {
    name: [u8; 4],
    /// What its checksum is made of; the checksum follows.
    summed: std::ops::Range<usize>,
    records: usize,
    length: usize,
    count: usize,
    fields: Vec<Field>,
}

struct Db {
    big: bool,
    tables: Vec<Table>,
}

impl Db {
    /// The table file at `at`, with every length checked.
    fn read(d: &[u8], at: usize) -> Option<Db> {
        let h = d.get(at..at + 20)?;
        let (format, big) = (h[3], h[4] == 1);
        if !h.starts_with(b"DB\0") || !matches!(format, 7 | 8) {
            return None;
        }
        let num = |o: usize, n: usize| -> Option<usize> {
            let b = d.get(o..o.checked_add(n)?)?;
            let join = |x: usize, b: &u8| x << 8 | usize::from(*b);
            Some(if big { b.iter().fold(0, join) } else { b.iter().rev().fold(0, join) })
        };
        let name = |o: usize| -> Option<[u8; 4]> {
            let mut n: [u8; 4] = d.get(o..o.checked_add(4)?)?.try_into().ok()?;
            if big {
                n.reverse();
            }
            Some(n)
        };
        // Format 7 leaves out two checksums: its list starts 4 bytes sooner and each table 16.
        let (list, head) = if format == 8 { (at + 24, 40) } else { (at + 20, 24) };
        let (len, count) = (num(at + 8, 4)?, num(at + 16, 4)?);
        let end = at.checked_add(len)?.checked_sub(if format == 8 { 4 } else { 8 })?;
        if count == 0 || count > 200 || end > d.len() {
            return None;
        }
        let first = list + 8 * count;
        let starts = (0..count).map(|i| first.checked_add(num(list + 8 * i + 4, 4)?)).collect::<Option<Vec<_>>>()?;
        let mut tables = vec![];
        for (i, &start) in starts.iter().enumerate() {
            // The next table opens with this one's checksum in format 8, and follows it in 7.
            let stop = starts.get(i + 1).map_or(Some(end), |n| n.checked_sub(if format == 8 { 0 } else { 4 }))?;
            let sizes = if format == 8 { start + 8 } else { start + 4 };
            let (length, used) = (num(sizes, 4)?, num(sizes + if format == 8 { 14 } else { 10 }, 2)?);
            let fields = num(sizes + if format == 8 { 20 } else { 16 }, 1)?;
            let from = start + head;
            let records = from + 16 * fields;
            if records.checked_add(length.checked_mul(used)?)? > stop || stop > end {
                return None;
            }
            let fields = (0..fields)
                .map(|k| {
                    let o = from + 16 * k;
                    let f = Field { text: num(o, 4)? == 0, bit: num(o + 4, 4)?, name: name(o + 8)?, width: num(o + 12, 4)? };
                    (f.bit.checked_add(f.width)? <= length * 8).then_some(f)
                })
                .collect::<Option<Vec<_>>>()?;
            tables.push(Table { name: name(list + 8 * i)?, summed: if format == 8 { from } else { start }..stop, records, length, count: used, fields });
        }
        Some(Db { big, tables })
    }

    fn table(&self, name: &[u8; 4]) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == *name)
    }

    fn sum(&self, d: &[u8], t: &Table) -> [u8; 4] {
        let sum = crc32_msb(u32::MAX, &d[t.summed.clone()]);
        if self.big { sum.to_be_bytes() } else { sum.to_le_bytes() }
    }

    fn holds(&self, d: &[u8]) -> bool {
        self.tables.iter().all(|t| d.get(t.summed.end..t.summed.end + 4) == Some(&self.sum(d, t)))
    }
}

impl Table {
    fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name.as_bytes())
    }

    fn text(&self, d: &[u8], row: usize, name: &str) -> String {
        let Some(f) = self.field(name).filter(|f| f.text) else { return String::new() };
        let at = self.records + row * self.length + f.bit / 8;
        let b = &d[at..at + f.width / 8];
        b.split(|x| *x == 0).next().unwrap_or(b).iter().map(|c| char::from(*c)).collect::<String>().trim().to_string()
    }

    /// The four bytes a field is in, and how far up in them.
    fn place(&self, row: usize, f: &Field, big: bool) -> Option<(usize, u32)> {
        // Never past the record's end, so a table's last record stays inside it.
        let byte = (f.bit / 8).min(self.length.checked_sub(4)?);
        let up = f.bit - byte * 8;
        let shift = if big { 32usize.checked_sub(up + f.width)? } else { up };
        (!f.text && shift + f.width <= 32).then_some((self.records + row * self.length + byte, shift as u32))
    }

    fn number(&self, b: &mut Builder, path: &[&str], row: usize, (label, name, bias, lo, hi): Column) -> Option<()> {
        let f = self.field(name)?;
        let (at, shift) = self.place(row, f, b.big_endian)?;
        let path: Vec<&str> = path.iter().copied().chain([label]).collect();
        if f.width == 32 {
            b.ranged(&path, at, Kind::U32, lo, hi)?;
        } else {
            b.bits(&path, at, Kind::U32, shift, f.width as u32, bias, lo, hi)?;
        }
        Some(())
    }
}

/// Label, field, what is added to the stored number, lowest and highest.
type Column = (&'static str, &'static str, i64, i64, i64);

/// The second game keeps the first ten of these.
const STREET: [Column; 11] = [
    ("Passing", "PPSS", 0, 0, 100),
    ("Speed", "PSPD", 0, 0, 100),
    ("Agility", "PAGI", 0, 0, 100),
    ("Catching", "PCTH", 0, 0, 100),
    ("Blocking", "PBLK", 0, 0, 100),
    ("Break tackle", "PBTK", 0, 0, 100),
    ("Tackle", "PTAK", 0, 0, 100),
    ("Coverage", "PCOV", 0, 0, 100),
    ("Jersey number", "PJEN", 0, 0, 99),
    ("Weight (lb)", "PWGT", 160, 160, 415),
    ("Height (inches)", "PHGT", 0, 60, 90),
];

/// A roster's ratings go from 0 to 63.
const fn rating(label: &'static str, name: &'static str) -> Column {
    (label, name, 0, 0, 63)
}

const SPEED: Column = rating("Speed", "PSPD");
const ACCELERATION: Column = rating("Acceleration", "PACC");
const AGILITY: Column = rating("Agility", "PAGI");
const STRENGTH: Column = rating("Strength", "PSTR");
const CATCHING: Column = rating("Catching", "PCTH");
const CARRYING: Column = rating("Carrying", "PCAR");
const BREAK_TACKLE: Column = rating("Break tackle", "PBTK");
const TACKLE: Column = rating("Tackle", "PTAK");
const JUMPING: Column = rating("Jumping", "PJMP");
const RUN_BLOCK: Column = rating("Run block", "PRBK");
const PASS_BLOCK: Column = rating("Pass block", "PPBK");

/// Every player's, whatever the position.
const COMMON: [Column; 6] = [
    rating("Awareness", "PAWR"),
    rating("Stamina", "PSTA"),
    rating("Injury", "PINJ"),
    ("Jersey number", "PJEN", 0, 0, 99),
    ("Height (inches)", "PHGT", 0, 60, 90),
    ("Weight (lb)", "PWGT", 160, 160, 415),
];

/// The tables of the screen: title, position codes and ratings that go with them.
const GROUPS: [(&str, std::ops::RangeInclusive<u32>, &[Column]); 8] = [
    ("Quarterbacks", 0..=0, &[rating("Throw power", "PTHP"), rating("Throw accuracy", "PTHA"), SPEED, ACCELERATION, AGILITY, STRENGTH, CARRYING, BREAK_TACKLE]),
    ("Running backs", 1..=2, &[SPEED, ACCELERATION, AGILITY, STRENGTH, CARRYING, BREAK_TACKLE, CATCHING, RUN_BLOCK]),
    ("Receivers", 3..=4, &[SPEED, ACCELERATION, AGILITY, CATCHING, JUMPING, BREAK_TACKLE, RUN_BLOCK]),
    ("Offensive line", 5..=9, &[STRENGTH, RUN_BLOCK, PASS_BLOCK, SPEED, AGILITY]),
    ("Defensive line", 10..=12, &[SPEED, ACCELERATION, AGILITY, STRENGTH, TACKLE]),
    ("Linebackers", 13..=15, &[SPEED, ACCELERATION, AGILITY, STRENGTH, TACKLE, CATCHING]),
    ("Defensive backs", 16..=18, &[SPEED, ACCELERATION, AGILITY, CATCHING, JUMPING, TACKLE]),
    ("Kickers and punters", 19..=20, &[rating("Kick power", "PKPR"), rating("Kick accuracy", "PKAC")]),
];

#[derive(Clone, Copy, PartialEq)]
enum Game {
    Street,
    Street2,
    Ncaa,
}

/// The game, where its table file starts and the tables.
fn open(d: &[u8]) -> Option<(Game, usize, Db)> {
    let (game, at) = match d.len() {
        20_480 => (Game::Street, 0),
        // The GameCube's file, with the memory card's own header.
        24_640 if d.starts_with(b"GNE") => (Game::Street, 0x880),
        193_536 => (Game::Street2, 0),
        196_672 if d.starts_with(b"GN7") => (Game::Street2, 0x880),
        429_088 if d.starts_with(&[0xEF, 0xBE, 0xAD, 0xDE]) => (Game::Ncaa, 4),
        _ => return None,
    };
    let db = Db::read(d, at)?;
    let known: &[&[u8; 4]] = match game {
        Game::Street => &[b"CRPY", b"CHIN", b"UINF"],
        Game::Street2 => &[b"CRPY", b"CHIN", b"UINF", b"STPY", b"SDAT"],
        Game::Ncaa => &[b"TRMP", b"DCHT", b"PLAY"],
    };
    (known.iter().all(|n| db.table(n).is_some()) && db.holds(d) && whole_sum(d, at).is_none_or(|(end, sum)| d[end..] == sum)).then_some((game, at, db))
}

pub fn looks(d: &[u8]) -> bool {
    open(d).is_some()
}

/// Format 7 ends with one more checksum, of everything before it.
fn whole_sum(d: &[u8], at: usize) -> Option<(usize, [u8; 4])> {
    let end = d.len().checked_sub(4).filter(|end| *end > at && d[at + 3] == 7)?;
    Some((end, crc32_msb(u32::MAX, &d[at..end]).to_le_bytes()))
}

fn fix(d: &mut Vec<u8>) {
    // The lengths are never edited, so the tables are where they were.
    let at = if d.starts_with(b"DB\0") { 0 } else if d.starts_with(b"GN") { 0x880 } else { 4 };
    let Some(db) = Db::read(d, at) else { return };
    for t in &db.tables {
        let sum = db.sum(d, t);
        d[t.summed.end..t.summed.end + 4].copy_from_slice(&sum);
    }
    if let Some((end, sum)) = whole_sum(d, at) {
        d[end..].copy_from_slice(&sum);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let (game, _, db) = open(d).ok_or(problem!(OtherFile, "not one of these saves"))?;
    let mut b = Builder::new(d);
    b.big_endian = db.big;
    let table = |n: &[u8; 4]| db.table(n).ok_or(problem!(Missing, "a table is missing"));
    let who = |t: &Table, i: usize| [t.text(d, i, "PFNA"), t.text(d, i, "PLNA")].join(" ").trim().to_string();
    let mut seen = vec![];
    if game != Game::Ncaa {
        let user = table(b"UINF")?;
        if user.count > 0 {
            b.info(&["Info", "Profile"], user.text(d, 0, "PSun"));
        }
        let money = table(b"CHIN")?;
        if money.count > 0 {
            // The highest amount the game's own counter has been set to by cheat codes.
            money.number(&mut b, &["Team"], 0, ("Development points", "CIDP", 0, 0, 99_999_999)).ok_or(problem!(Missing, "no points"))?;
        }
        let second = game == Game::Street2;
        if second {
            let story = table(b"SDAT")?;
            if story.count > 0 {
                // The "Max DEV Points" of the published cheat codes.
                story.number(&mut b, &["Team"], 0, ("Story development points", "DEVP", 0, 0, 99_999_999)).ok_or(problem!(Missing, "no story points"))?;
            }
        }
        let teams: &[(&str, &[u8; 4])] = if second { &[("Players", b"CRPY"), ("Story players", b"STPY")] } else { &[("Players", b"CRPY")] };
        for (title, team) in teams {
            let players = table(team)?;
            seen.clear();
            for i in 0..players.count {
                let name = unique(&mut seen, &who(players, i));
                for c in &STREET[..if second { 10 } else { 11 }] {
                    players.number(&mut b, &[title, &name], i, *c).ok_or(problem!(Layout, "an unknown player layout"))?;
                }
            }
        }
        return Ok(b.finish(if second { KIND_STREET_2 } else { KIND_STREET }, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")));
    }
    let players = table(b"PLAY")?;
    let position = players.field("PPOS").and_then(|f| Some((players.place(0, f, db.big)?, f.width)))
        .filter(|((_, shift), width)| *shift < 32 && (1..32).contains(width))
        .ok_or(problem!(Missing, "no positions"))?;
    let code = |i: usize| {
        let ((at, shift), width) = position;
        super::bytes::le32(d, at + i * players.length) >> shift & ((1 << width) - 1)
    };
    b.info(&["Info", "Players"], players.count);
    let mut by: Vec<Vec<usize>> = vec![vec![]; GROUPS.len()];
    for i in 0..players.count {
        if let Some(g) = GROUPS.iter().position(|g| g.1.contains(&code(i))) {
            by[g].push(i);
        }
    }
    for ((title, _, columns), rows) in GROUPS.iter().zip(by) {
        seen.clear();
        for i in rows {
            let name = unique(&mut seen, &who(players, i));
            for c in columns.iter().chain(&COMMON) {
                players.number(&mut b, &[title, &name], i, *c).ok_or(problem!(Layout, "an unknown player layout"))?;
            }
        }
    }
    Ok(b.finish(KIND_NCAA, Checksum::Custom(fix)).with_note(crate::i18n::tx("Close the emulator first.")))
}

/// A made up table file: (name, record count, fields as (name, width; 0 bits wide is text)).
#[cfg(test)]
pub(crate) fn sample(game: &str) -> Vec<u8> {
    type T<'a> = (&'a str, usize, Vec<(&'a str, usize, bool)>);
    let players = |n, names: &[Column]| -> T {
        let mut f = vec![("PFNA", 80, true), ("PLNA", 104, true), ("PPOS", 5, false)];
        f.extend(names.iter().map(|c| (c.1, if matches!(c.1, "PWGT") { 8 } else if c.4 > 63 { 7 } else { 6 }, false)));
        (if game == "ncaa" { "PLAY" } else { "CRPY" }, n, f)
    };
    let (format, big, at, len, tables): (u8, bool, usize, usize, Vec<T>) = match game {
        "ncaa" => {
            let mut all: Vec<Column> = vec![];
            for c in GROUPS.iter().flat_map(|g| g.2).chain(&COMMON) {
                if !all.iter().any(|x| x.1 == c.1) {
                    all.push(*c);
                }
            }
            (7, false, 4, 429_088, vec![("TRMP", 1, vec![("TGID", 9, false)]), ("DCHT", 1, vec![("PGID", 14, false)]), players(21, &all)])
        }
        _ => {
            let t = vec![players(7, &STREET), ("UINF", 1, vec![("PSun", 96, true)]), ("CHIN", 1, vec![("CIDP", 32, false)])];
            if game == "street 2" {
                let story = [("STPY", 7, t[0].2.clone()), ("SDAT", 1, vec![("DEVP", 32, false)])];
                (8, true, 0x880, 196_672, t.into_iter().chain(story).collect())
            } else if game == "street" {
                (8, false, 0, 20_480, t)
            } else {
                (8, true, 0x880, 24_640, t)
            }
        }
    };
    let num = |v: usize, n: usize| -> Vec<u8> {
        let b = (v as u64).to_le_bytes()[..n].to_vec();
        if big { b.into_iter().rev().collect() } else { b }
    };
    let tag = |n: &str| -> Vec<u8> { if big { n.bytes().rev().collect() } else { n.bytes().collect() } };
    let (mut list, mut body) = (vec![], vec![]);
    let put_sum = |v: &mut Vec<u8>, from: usize| {
        let s = crc32_msb(u32::MAX, &v[from..]);
        v.extend(num(s as usize, 4));
    };
    for (i, (name, count, fields)) in tables.iter().enumerate() {
        // The checksum before a table is its first number in format 8.
        if format == 8 && i > 0 {
            let n = body.len() - 4;
            body.truncate(n);
        }
        list.extend(tag(name));
        list.extend(num(body.len(), 4));
        let start = body.len();
        let bits: usize = fields.iter().map(|f| f.1).sum();
        let length = bits.div_ceil(32) * 4;
        if format == 8 {
            body.extend(num(0, 4));
        }
        body.extend(num(6, 4));
        body.extend(num(length, 4));
        body.extend(num(bits, 4));
        if format == 8 {
            body.extend(num(0, 4));
        }
        for _ in 0..2 {
            body.extend(num(*count, 2));
        }
        body.extend(num(0xFFFF_0000, 4));
        body.extend(num(fields.len(), 1));
        body.resize(start + if format == 8 { 40 } else { 24 }, 0);
        let from = if format == 8 { body.len() } else { start };
        let mut bit = 0;
        for (n, w, text) in fields {
            body.extend(num(if *text { 0 } else { 3 }, 4));
            body.extend(num(bit, 4));
            body.extend(tag(n));
            body.extend(num(*w, 4));
            bit += w;
        }
        for r in 0..*count {
            let at = body.len();
            body.resize(at + length, 0);
            if fields[0].2 {
                body[at] = b'A' + r as u8;
            }
            // Position codes go up by one with each player.
            if game == "ncaa" && name == &"PLAY" {
                body[at + 23] = r as u8;
            }
        }
        put_sum(&mut body, from);
    }
    let mut out = vec![b'D', b'B', 0, format, u8::from(big), 0, 0, 0];
    out.extend(num(24 + list.len() + body.len(), 4));
    out.extend(num(0, 4));
    out.extend(num(tables.len(), 4));
    if format == 8 {
        put_sum(&mut out, 0);
    }
    out.extend(list);
    out.extend(body);
    let mut d = vec![0; at];
    d.extend(out);
    d.resize(len, 0);
    d[..4].copy_from_slice(match game {
        "ncaa" => &[0xEF, 0xBE, 0xAD, 0xDE],
        "street" => b"DB\0\x08",
        "street 2" => b"GN7E",
        _ => b"GNEE",
    });
    fix(&mut d);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_edits_every_kind() {
        for game in ["street", "cube", "street 2", "ncaa"] {
            let d = sample(game);
            let mut doc = parse(&d).unwrap_or_else(|e| panic!("{game}: {e}"));
            assert_eq!(doc.to_bytes().unwrap(), d, "{game}");
            let rows = if game == "ncaa" { "Quarterbacks" } else { "Players" };
            doc.set(&format!("/{rows}/A/Speed"), 41.into()).unwrap();
            doc.set(&format!("/{rows}/A/Weight (lb)"), 200.into()).unwrap();
            let new = doc.to_bytes().unwrap();
            let again = parse(&new).unwrap();
            assert_eq!((&again.view[rows]["A"]["Speed"], &again.view[rows]["A"]["Weight (lb)"], &again.view[rows]["A"]["Agility"]), (&41.into(), &200.into(), &0.into()), "{game}");
            // A changed byte without its checksum is refused.
            let mut bad = new.clone();
            let at = open(&new).unwrap().2.tables.last().unwrap().records;
            bad[at] ^= 1;
            assert!(!looks(&bad), "{game}");
            crate::edit_fuzz::edits_hold(game, &d, 40);
        }
    }

    #[test]
    fn a_broken_file_is_refused() {
        for game in ["street", "cube", "street 2", "ncaa"] {
            let d = sample(game);
            let at = d.windows(3).position(|w| w == b"DB\0").unwrap();
            for i in 0..200 {
                let mut bad = d.clone();
                bad[at + i] = 0xFF;
                Db::read(&bad, at);
            }
            assert!(!looks(&d[1..]));
        }
    }
}
