//! Minecraft Bedrock Edition worlds exported as `.mcworld` (a zip of the world folder): the
//! world's LevelDB database (`db/`) holds the local player under the key `~local_player`, as
//! little-endian NBT. The database is loaded into memory (Mojang's tables compress blocks with
//! zlib, id 2, or raw deflate, id 4), the player is read or written there, and the database's
//! files replace the old `db/` set in a new archive, which is read back before it is used.
//!
//! In a world's own folder the player opens from the database's log (`db/<number>.log`), the
//! file the game's last writes are in. The database reads that log again whenever it opens, so
//! one more record at its end replaces the player and no other file has to change.

use rusty_leveldb::env::{Env, FileLock, Logger, RandomAccess};
use rusty_leveldb::{Compressor, CompressorList, LdbIterator, MemEnv, Options, Status, StatusCode, DB};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use super::sumfind::Algo;

/// The archive entry the player is shown under (it is not a file of the archive).
pub const PLAYER: &str = "db/~local_player";
const KEY: &[u8] = b"~local_player";
/// Biggest archive, and biggest database once unpacked, opened this way (the database is
/// copied into memory).
const MAX: usize = 512 << 20;

fn fail(e: std::io::Error) -> Status {
    Status::new(StatusCode::CompressionError, &e.to_string())
}

struct Zlib;
impl Compressor for Zlib {
    fn encode(&self, b: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        e.write_all(&b).map_err(fail)?;
        e.finish().map_err(fail)
    }
    fn decode(&self, b: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut o = vec![];
        flate2::read::ZlibDecoder::new(&b[..]).read_to_end(&mut o).map_err(fail)?;
        Ok(o)
    }
}

struct Deflate;
impl Compressor for Deflate {
    fn encode(&self, b: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        e.write_all(&b).map_err(fail)?;
        e.finish().map_err(fail)
    }
    fn decode(&self, b: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut o = vec![];
        flate2::read::DeflateDecoder::new(&b[..]).read_to_end(&mut o).map_err(fail)?;
        Ok(o)
    }
}

/// A world archive: it has `level.dat` and a database.
pub fn is_world(names: &[String]) -> bool {
    names.iter().any(|n| n == "level.dat") && names.iter().any(|n| n == "db/CURRENT")
}

/// The database of `archive`, opened in memory, and the memory it lives in.
fn open(archive: &[u8]) -> Result<(DB, Rc<Box<dyn Env>>), String> {
    if archive.len() > MAX {
        return Err("the world is too big to open".into());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).map_err(|e| e.to_string())?;
    let mut files = vec![];
    let mut total = 0usize;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        let Some(rest) = name.strip_prefix("db/") else { continue };
        if rest.is_empty() || rest.contains('/') || rest == "LOCK" || !f.is_file() {
            continue;
        }
        let room = MAX.saturating_sub(total);
        if f.size() as usize > room {
            return Err("the world's database is too big to open".into());
        }
        let mut b = vec![];
        (&mut f).take(room as u64 + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
        total += b.len();
        if total > MAX {
            return Err("the world's database is too big to open".into());
        }
        files.push((name, b));
    }
    open_files(files)
}

/// The player's record. `DB::get` misses a key whose newest write ends a table block, which is
/// where a player written last lands, so it is looked up with an iterator.
fn player_of(db: &mut DB) -> Option<Vec<u8>> {
    let mut it = db.new_iter().ok()?;
    it.seek(KEY);
    it.current().filter(|(k, _)| k[..] == *KEY).map(|(_, v)| v.to_vec())
}

/// The database made of `files` (each named `db/…`), opened in memory.
fn open_files(files: Vec<(String, Vec<u8>)>) -> Result<(DB, Rc<Box<dyn Env>>), String> {
    let env: Rc<Box<dyn Env>> = Rc::new(Box::new(Clocked(MemEnv::new())));
    env.mkdir(Path::new("db")).map_err(|e| e.to_string())?;
    for (name, b) in files {
        let mut w = env.open_writable_file(Path::new(&name)).map_err(|e| e.to_string())?;
        w.write_all(&b).map_err(|e| e.to_string())?;
    }
    let mut list = CompressorList::new();
    list.set_with_id(0, rusty_leveldb::compressor::NoneCompressor);
    list.set_with_id(2, Zlib);
    list.set_with_id(4, Deflate);
    let mut opt = Options::default();
    opt.env = env.clone();
    opt.compressor_list = Rc::new(list);
    // New tables are written the way the game writes them.
    opt.compressor = 4;
    opt.create_if_missing = false;
    opt.reuse_logs = false;
    Ok((DB::open("db", opt).map_err(|e| e.to_string())?, env))
}

/// The database kept in memory, told the time in a way that also works in the browser.
struct Clocked(MemEnv);

impl Env for Clocked {
    fn open_sequential_file(&self, p: &Path) -> rusty_leveldb::Result<Box<dyn Read>> {
        self.0.open_sequential_file(p)
    }
    fn open_random_access_file(&self, p: &Path) -> rusty_leveldb::Result<Box<dyn RandomAccess>> {
        self.0.open_random_access_file(p)
    }
    fn open_writable_file(&self, p: &Path) -> rusty_leveldb::Result<Box<dyn Write>> {
        self.0.open_writable_file(p)
    }
    fn open_appendable_file(&self, p: &Path) -> rusty_leveldb::Result<Box<dyn Write>> {
        self.0.open_appendable_file(p)
    }
    fn exists(&self, p: &Path) -> rusty_leveldb::Result<bool> {
        self.0.exists(p)
    }
    fn children(&self, p: &Path) -> rusty_leveldb::Result<Vec<PathBuf>> {
        self.0.children(p)
    }
    fn size_of(&self, p: &Path) -> rusty_leveldb::Result<usize> {
        self.0.size_of(p)
    }
    fn delete(&self, p: &Path) -> rusty_leveldb::Result<()> {
        self.0.delete(p)
    }
    fn mkdir(&self, p: &Path) -> rusty_leveldb::Result<()> {
        self.0.mkdir(p)
    }
    fn rmdir(&self, p: &Path) -> rusty_leveldb::Result<()> {
        self.0.rmdir(p)
    }
    fn rename(&self, a: &Path, b: &Path) -> rusty_leveldb::Result<()> {
        self.0.rename(a, b)
    }
    fn lock(&self, p: &Path) -> rusty_leveldb::Result<FileLock> {
        self.0.lock(p)
    }
    fn unlock(&self, l: FileLock) -> rusty_leveldb::Result<()> {
        self.0.unlock(l)
    }
    fn new_logger(&self, p: &Path) -> rusty_leveldb::Result<Logger> {
        self.0.new_logger(p)
    }
    fn micros(&self) -> u64 {
        (crate::platform::unix_nanos() / 1000) as u64
    }
    fn sleep_for(&self, micros: u32) {
        self.0.sleep_for(micros)
    }
}

/// The local player's NBT in a world archive. (The database library can panic on a damaged
/// database: that reads as no player.)
pub fn read_player(archive: &[u8]) -> Option<Vec<u8>> {
    std::panic::catch_unwind(|| read_player_inner(archive)).ok().flatten()
}

fn read_player_inner(archive: &[u8]) -> Option<Vec<u8>> {
    let (mut db, _) = open(archive).ok()?;
    player_of(&mut db)
}

/// The world archive with the local player replaced by `player`: every entry outside `db/` is
/// copied as it was and the database's files after the write replace the old ones. The new
/// archive is read back and must hold `player`. (A panic in the database library is an error:
/// nothing is written.)
pub fn write_player(archive: &[u8], player: &[u8]) -> Result<Vec<u8>, String> {
    std::panic::catch_unwind(|| write_player_inner(archive, player)).unwrap_or_else(|_| Err("the world's database couldn't be read".into()))
}

fn write_player_inner(archive: &[u8], player: &[u8]) -> Result<Vec<u8>, String> {
    if read_player(archive).as_deref() == Some(player) {
        return Ok(archive.to_vec());
    }
    let (mut db, env) = open(archive)?;
    if player_of(&mut db).is_none() {
        return Err("the world has no local player".into());
    }
    db.put(KEY, player).map_err(|e| e.to_string())?;
    db.flush().map_err(|e| e.to_string())?;
    db.close().map_err(|e| e.to_string())?;
    let mut files = vec![];
    let mut children = env.children(Path::new("db")).map_err(|e| e.to_string())?;
    children.sort();
    for c in children {
        let name = c.to_string_lossy().replace('\\', "/");
        if name == "LOCK" || name.is_empty() {
            continue;
        }
        let p = Path::new("db").join(&c);
        let mut b = vec![];
        env.open_sequential_file(&p).map_err(|e| e.to_string())?.read_to_end(&mut b).map_err(|e| e.to_string())?;
        files.push((format!("db/{name}"), b));
    }
    use zip::write::SimpleFileOptions;
    let err = |e: zip::result::ZipError| e.to_string();
    let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut src = zip::ZipArchive::new(Cursor::new(archive)).map_err(err)?;
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut placed = false;
    for i in 0..src.len() {
        let f = src.by_index_raw(i).map_err(err)?;
        let entry = f.name().to_string();
        match entry.strip_prefix("db/") {
            // The old database files go; LOCK and the folder entry stay.
            Some(rest) if !rest.is_empty() && rest != "LOCK" && !rest.contains('/') => {
                drop(f);
                if !placed {
                    for (n, b) in &files {
                        out.start_file(n.as_str(), deflated).map_err(err)?;
                        out.write_all(b).map_err(|e| e.to_string())?;
                    }
                    placed = true;
                }
            }
            _ => out.raw_copy_file(f).map_err(err)?,
        }
    }
    let new = out.finish().map_err(err)?.into_inner();
    if read_player(&new).as_deref() != Some(player) {
        return Err("the edited world didn't read back as expected; nothing was written".into());
    }
    Ok(new)
}

/// A world folder's database log, with what it takes to add the player to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    data: Arc<Vec<u8>>,
    player: Arc<Vec<u8>>,
    /// The number the database gives its next write.
    next: u64,
}

/// LevelDB logs are blocks of this size, holding records with a header of `HEAD` bytes (masked
/// CRC-32C, length, kind). A record too long for its block goes on in the next one.
const BLOCK: usize = 32 << 10;
const HEAD: usize = 7;

fn number(name: &str, ext: &str) -> Option<u64> {
    name.strip_suffix(ext).filter(|n| n.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.parse().ok())
}

fn sum(kind: u8, part: &[u8]) -> u32 {
    let c = Algo::Crc32c.value(&[&[kind], part].concat()) as u32;
    c.rotate_right(15).wrapping_add(0xa282_ead8)
}

/// The records of a log; `None` when it doesn't end cleanly after one.
fn records(log: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut out = vec![];
    let mut part: Option<Vec<u8>> = None;
    for block in log.chunks(BLOCK) {
        let mut at = 0;
        while block.len() - at >= HEAD {
            let h = &block[at..at + HEAD];
            let (crc, len, kind) = (u32::from_le_bytes(h[..4].try_into().ok()?), usize::from(u16::from_le_bytes([h[4], h[5]])), h[6]);
            let body = block.get(at + HEAD..at + HEAD + len)?;
            if crc != sum(kind, body) {
                return None;
            }
            at += HEAD + len;
            match (kind, &mut part) {
                (1, None) => out.push(body.to_vec()),
                (2, None) => part = Some(body.to_vec()),
                (3, Some(p)) => p.extend_from_slice(body),
                (4, Some(p)) => {
                    p.extend_from_slice(body);
                    out.extend(part.take());
                }
                _ => return None,
            }
        }
        // The few bytes left at the end of a block are zeros.
        if block[at..].iter().any(|b| *b != 0) || (at < block.len() && block.len() < BLOCK) {
            return None;
        }
    }
    part.is_none().then_some(out)
}

/// `log` with one more record.
fn with_record(log: &[u8], record: &[u8]) -> Vec<u8> {
    let mut out = log.to_vec();
    let mut rest = record;
    let mut first = true;
    loop {
        let mut room = BLOCK - out.len() % BLOCK;
        if room < HEAD {
            out.resize(out.len() + room, 0);
            room = BLOCK;
        }
        let (part, after) = rest.split_at(rest.len().min(room - HEAD));
        let kind = match (first, after.is_empty()) {
            (true, true) => 1,
            (true, false) => 2,
            (false, false) => 3,
            (false, true) => 4,
        };
        out.extend(sum(kind, part).to_le_bytes());
        out.extend((part.len() as u16).to_le_bytes());
        out.push(kind);
        out.extend_from_slice(part);
        (rest, first) = (after, false);
        if rest.is_empty() {
            return out;
        }
    }
}

fn varint(d: &mut &[u8]) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let (b, rest) = d.split_first()?;
        *d = rest;
        n |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}

/// The first log still in use and the last write number a database's manifest gives.
fn manifest(data: &[u8]) -> Option<(u64, u64)> {
    let (mut log, mut last) = (0, 0);
    for r in records(data)? {
        let mut d = &r[..];
        let text = |d: &mut &[u8]| -> Option<()> {
            let n = usize::try_from(varint(d)?).ok()?;
            *d = d.get(n..)?;
            Some(())
        };
        while !d.is_empty() {
            match varint(&mut d)? {
                1 => text(&mut d)?,
                2 => log = varint(&mut d)?,
                4 => last = varint(&mut d)?,
                3 | 9 => {
                    varint(&mut d)?;
                }
                5 => {
                    varint(&mut d)?;
                    text(&mut d)?;
                }
                6 => {
                    varint(&mut d)?;
                    varint(&mut d)?;
                }
                7 => {
                    (0..3).try_for_each(|_| varint(&mut d).map(|_| ()))?;
                    text(&mut d)?;
                    text(&mut d)?;
                }
                _ => return None,
            }
        }
    }
    Some((log, last))
}

/// Opens the log `data` of the database it is in (`path`), when it is the newest one and the
/// world has a local player.
pub fn open_log(data: &[u8], path: Option<&Path>) -> Option<(Log, Vec<u8>)> {
    let path = path?;
    let name = path.file_name()?.to_str()?;
    let this = number(name, ".log")?;
    let dir = path.parent()?;
    if data.len() > MAX || !dir.join("CURRENT").is_file() || !dir.parent()?.join("level.dat").is_file() {
        return None;
    }
    records(data)?;
    let mut files = vec![(format!("db/{name}"), data.to_vec())];
    let mut total = data.len();
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let Ok(n) = e.file_name().into_string() else { continue };
        // A database in use has only this log, or a newer one the game writes to.
        if number(&n, ".log").is_some_and(|other| other > this) {
            return None;
        }
        let part = n == "CURRENT" || n.starts_with("MANIFEST-") || [".ldb", ".sst", ".log"].iter().any(|x| number(&n, x).is_some());
        if n == name || !part {
            continue;
        }
        total = total.saturating_add(usize::try_from(e.metadata().ok()?.len()).ok()?);
        if total > MAX {
            return None;
        }
        files.push((format!("db/{n}"), std::fs::read(e.path()).ok()?));
    }
    let find = |n: &str| files.iter().find(|f| f.0 == n).map(|f| &f.1[..]);
    let current = std::str::from_utf8(find("db/CURRENT")?).ok()?.trim_end();
    let (first, last) = manifest(find(&format!("db/{current}"))?)?;
    if this < first {
        return None;
    }
    let mut next = last + 1;
    for (_, log) in files.iter().filter(|(n, _)| n.ends_with(".log")) {
        for r in records(log)? {
            let (seq, count) = (u64::from_le_bytes(r.get(..8)?.try_into().ok()?), u32::from_le_bytes(r.get(8..12)?.try_into().ok()?));
            next = next.max(seq.checked_add(u64::from(count))?);
        }
    }
    let player = std::panic::catch_unwind(move || player_of(&mut open_files(files).ok()?.0)).ok()??;
    Some((Log { data: Arc::new(data.to_vec()), player: Arc::new(player.clone()), next }, player))
}

/// The log with `player` written at its end; as it was when the player didn't change.
pub fn write_log(log: &Log, player: &[u8]) -> Vec<u8> {
    if player == &log.player[..] {
        return log.data.to_vec();
    }
    // One write: its number, how many keys, then kind (1 puts), key and value.
    let mut r = log.next.to_le_bytes().to_vec();
    r.extend(1u32.to_le_bytes());
    r.push(1);
    for part in [KEY, player] {
        let mut n = part.len();
        while n >= 0x80 {
            r.push(n as u8 | 0x80);
            n >>= 7;
        }
        r.push(n as u8);
        r.extend_from_slice(part);
    }
    with_record(&log.data, &r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files of `world(player)` in a folder, with the path of its newest log.
    fn folder(name: &str, archive: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bedrock_{name}_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("db")).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let Some(p) = f.enclosed_name().filter(|_| f.is_file()) else { continue };
            std::fs::create_dir_all(dir.join(&p).parent().unwrap()).unwrap();
            let mut b = vec![];
            f.read_to_end(&mut b).unwrap();
            std::fs::write(dir.join(p), b).unwrap();
        }
        dir
    }

    fn newest_log(dir: &Path) -> PathBuf {
        find_log(dir).expect("a log")
    }

    fn find_log(dir: &Path) -> Option<PathBuf> {
        let logs = std::fs::read_dir(dir.join("db")).unwrap().flatten().filter_map(|e| Some((number(e.file_name().to_str()?, ".log")?, e.path())));
        Some(logs.max()?.1)
    }

    #[test]
    fn records_cross_blocks() {
        let mut log = vec![];
        let all: Vec<Vec<u8>> = [0usize, 5, BLOCK - 40, 3, 100_000, BLOCK - HEAD, 1].iter().map(|n| vec![*n as u8; *n]).collect();
        for r in &all {
            log = with_record(&log, r);
        }
        assert_eq!(records(&log).unwrap(), all);
        assert!(records(&log[..log.len() - 1]).is_none());
        log[HEAD * 2 + 1] ^= 1;
        assert!(records(&log).is_none());
    }

    #[test]
    fn the_player_is_written_at_the_end_of_the_log() {
        let dir = folder("log", &world(b"old player"));
        let path = newest_log(&dir);
        let raw = std::fs::read(&path).unwrap();
        let (log, player) = open_log(&raw, Some(&path)).unwrap();
        assert_eq!(player, b"old player");
        assert_eq!(write_log(&log, &player), raw);
        // Twice, the second time on top of the first and longer than a block.
        let mut raw = raw;
        for new in [b"new player".to_vec(), vec![9; 70_000]] {
            let (log, _) = open_log(&raw, Some(&path)).unwrap();
            raw = write_log(&log, &new);
            std::fs::write(&path, &raw).unwrap();
            let (_, player) = open_log(&raw, Some(&path)).unwrap();
            assert_eq!(player, new);
        }
        // A log cut short, an older one, or one that isn't in a world.
        assert!(open_log(&raw[..raw.len() - 3], Some(&path)).is_none());
        assert!(open_log(&raw, Some(Path::new("C:/Users/user/000003.log"))).is_none());
        std::fs::write(path.with_file_name("999999.log"), b"").unwrap();
        assert!(open_log(&raw, Some(&path)).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Research aid: the worlds of SAVE_EDITOR_MCWORLD as folders. The player is changed in the
    /// log and every other key must stay as it was.
    #[test]
    #[ignore]
    fn real_folders() {
        for (i, p) in std::env::var("SAVE_EDITOR_MCWORLD").unwrap().split('|').filter(|s| !s.is_empty()).enumerate() {
            let archive = std::fs::read(p).unwrap();
            let dir = folder(&format!("real{i}"), &archive);
            let Some(path) = find_log(&dir) else {
                println!("{p}: no log");
                std::fs::remove_dir_all(dir).unwrap();
                continue;
            };
            let raw = std::fs::read(&path).unwrap();
            let Some((log, player)) = open_log(&raw, Some(&path)) else {
                println!("{p}: not opened ({} bytes of log)", raw.len());
                std::fs::remove_dir_all(dir).unwrap();
                continue;
            };
            assert_eq!(read_player(&archive).as_deref(), Some(&player[..]));
            let mut new = player.clone();
            new.extend(b"changed");
            let out = write_log(&log, &new);
            assert!(out.starts_with(&raw));
            assert_eq!(open_log(&out, Some(&path)).unwrap().1, new);
            std::fs::write(&path, &out).unwrap();
            // The folder as an archive again, to list every key.
            use zip::write::SimpleFileOptions;
            let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for e in std::fs::read_dir(dir.join("db")).unwrap().flatten().filter(|e| e.path().is_file()) {
                z.start_file(format!("db/{}", e.file_name().to_string_lossy()), SimpleFileOptions::default()).unwrap();
                z.write_all(&std::fs::read(e.path()).unwrap()).unwrap();
            }
            let again = z.finish().unwrap().into_inner();
            let (a, b) = (all(&archive), all(&again));
            assert_eq!(a.len(), b.len());
            let differ: Vec<_> = a.iter().zip(&b).filter(|(x, y)| x != y).map(|(x, _)| x.0.clone()).collect();
            assert_eq!(differ, [KEY.to_vec()]);
            println!("{p}: {} keys, next write {}", a.len(), log.next);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// A world archive made here: level.dat, a database holding the player and one other key,
    /// and a file outside `db/`.
    fn world(player: &[u8]) -> Vec<u8> {
        let env: Rc<Box<dyn Env>> = Rc::new(Box::new(MemEnv::new()));
        let mut opt = Options::default();
        opt.env = env.clone();
        let mut db = DB::open("db", opt).unwrap();
        db.put(KEY, player).unwrap();
        db.put(b"chunk", &[7; 300]).unwrap();
        db.flush().unwrap();
        db.close().unwrap();
        use zip::write::SimpleFileOptions;
        let o = SimpleFileOptions::default();
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file("level.dat", o).unwrap();
        z.write_all(b"level").unwrap();
        z.start_file("world_icon.jpeg", o).unwrap();
        z.write_all(b"icon").unwrap();
        for c in env.children(Path::new("db")).unwrap() {
            let mut b = vec![];
            env.open_sequential_file(&Path::new("db").join(&c)).unwrap().read_to_end(&mut b).unwrap();
            z.start_file(format!("db/{}", c.to_string_lossy()), o).unwrap();
            z.write_all(&b).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn entry(archive: &[u8], name: &str) -> Option<Vec<u8>> {
        let mut z = zip::ZipArchive::new(Cursor::new(archive)).ok()?;
        let mut out = vec![];
        z.by_name(name).ok()?.read_to_end(&mut out).ok()?;
        Some(out)
    }

    #[test]
    fn the_player_is_read_and_written_in_the_database() {
        let a = world(b"old player");
        let names: Vec<String> = zip::ZipArchive::new(Cursor::new(&a)).unwrap().file_names().map(str::to_string).collect();
        assert!(is_world(&names));
        assert_eq!(read_player(&a).as_deref(), Some(&b"old player"[..]));
        // Unchanged: the same archive.
        assert_eq!(write_player(&a, b"old player").unwrap(), a);
        let b = write_player(&a, b"new player, longer").unwrap();
        assert_eq!(read_player(&b).as_deref(), Some(&b"new player, longer"[..]));
        // Files outside the database are kept, and the other keys too.
        assert_eq!(entry(&b, "level.dat").as_deref(), Some(&b"level"[..]));
        assert_eq!(entry(&b, "world_icon.jpeg").as_deref(), Some(&b"icon"[..]));
        let (mut db, _) = open(&b).unwrap();
        assert_eq!(db.get(b"chunk").as_deref(), Some(&[7u8; 300][..]));
        // Written twice, it still reads.
        let c = write_player(&b, b"third").unwrap();
        assert_eq!(read_player(&c).as_deref(), Some(&b"third"[..]));
    }

    #[test]
    fn a_world_without_a_player_or_a_damaged_one_is_refused() {
        assert!(read_player(b"not a zip").is_none());
        assert!(write_player(b"not a zip", b"x").is_err());
        let a = world(b"p");
        let mut cut = a.clone();
        cut.truncate(a.len() / 2);
        assert!(read_player(&cut).is_none());
        assert!(write_player(&cut, b"x").is_err());
    }

    /// Every key and value of a world's database.
    fn all(archive: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
        let (mut db, _) = open(archive).unwrap();
        let mut it = db.new_iter().unwrap();
        let mut out = vec![];
        while it.advance() {
            if let Some((k, v)) = it.current() {
                out.push((k.to_vec(), v.to_vec()));
            }
        }
        out
    }

    /// Research aid: SAVE_EDITOR_MCWORLD = `.mcworld` files separated by `|`. The player is
    /// written back changed; every other key must keep its value.
    #[test]
    #[ignore]
    fn real_files() {
        for path in std::env::var("SAVE_EDITOR_MCWORLD").unwrap().split('|').filter(|s| !s.is_empty()) {
            let a = std::fs::read(path).unwrap();
            let Some(p) = read_player(&a) else { println!("{path}: no player"); continue };
            assert_eq!(write_player(&a, &p).unwrap(), a);
            let mut q = p.clone();
            q.extend_from_slice(&[0; 3]);
            let b = write_player(&a, &q).unwrap();
            let (x, y) = (all(&a), all(&b));
            assert_eq!(x.len(), y.len(), "{path}");
            for ((k1, v1), (k2, v2)) in x.iter().zip(&y) {
                assert_eq!(k1, k2);
                if k1 != KEY {
                    assert!(v1 == v2, "{path}: {:?} changed", String::from_utf8_lossy(k1));
                }
            }
            if let Ok(dir) = std::env::var("SAVE_EDITOR_MCWORLD_OUT") {
                std::fs::write(format!("{dir}/{}.nbt", Path::new(path).file_stem().unwrap().to_string_lossy()), &p).unwrap();
            }
            // The same through the whole program: an item added in the first empty slot.
            let d = crate::formats::decode_with(&a, &crate::formats::Options::for_path(Path::new(path)));
            let crate::formats::Content::Tree(mut t) = d.content.clone() else { panic!("{path}: not a tree") };
            let slot = t.view["Item slots"]["Inventory"].as_array().unwrap().iter().position(|s| s["Item"] == "").unwrap();
            t.set(&format!("/Item slots/Inventory/{slot}/Item"), "minecraft:diamond_sword".into()).unwrap();
            t.set(&format!("/Item slots/Inventory/{slot}/Enchantments"), "sharpness 5".into()).unwrap();
            let edited = crate::formats::Content::Tree(t);
            let c = crate::formats::encode(&d.layers, &edited).unwrap();
            let back = crate::formats::decode_with(&c, &crate::formats::Options::for_path(Path::new(path)));
            assert!(crate::formats::verified(&back.content, &edited), "{path}");
            assert!(all(&a).iter().zip(&all(&c)).all(|((k1, v1), (k2, v2))| k1 == k2 && (k1 == KEY || v1 == v2)), "{path}");
            println!("{path}: {} keys, player {} bytes, archive {} -> {} bytes", x.len(), p.len(), a.len(), b.len());
        }
    }
}
