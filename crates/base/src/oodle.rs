//! Oodle (RAD Game Tools / Epic) compression, used by Palworld and Hogwarts Legacy saves.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//!
//! Oodle has no open-source implementation we may ship, so nothing of it is built into this
//! program. Instead the editor uses the Oodle library that games already install on this
//! computer (`oo2core_*_win64.dll`, or `liboo2corelinux64.so*` on Linux), loaded while the
//! program runs, exactly as the game itself does. Set `SAVE_EDITOR_OODLE` to the library's
//! path if it isn't found automatically.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

type Decompress = unsafe extern "C" fn(
    *const u8, i64, *mut u8, i64, i32, i32, i32, *mut u8, i64, *const u8, *const u8, *mut u8, i64, i32,
) -> i64;
type Compress = unsafe extern "C" fn(i32, *const u8, i64, *mut u8, i32, *const u8, *const u8, *const u8, *mut u8, i64) -> i64;

struct Lib {
    #[cfg(not(target_arch = "wasm32"))]
    _lib: libloading::Library,
    decompress: Decompress,
    compress: Option<Compress>,
    path: PathBuf,
}

/// Kraken, the compressor Unreal games use.
const KRAKEN: i32 = 8;
/// "Normal" level (fast, good ratio).
const NORMAL: i32 = 4;

fn names(n: &str) -> bool {
    let n = n.to_lowercase();
    (n.starts_with("oo2core_") && n.ends_with("_win64.dll")) || n.starts_with("liboo2corelinux64.so") || (n.starts_with("liboo2coremac64") && n.ends_with(".dylib"))
}

/// The library file with the highest version number among `dir`'s games (two levels deep).
fn search() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SAVE_EDITOR_OODLE").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    // Where it was found last time (searching every game folder takes a few seconds).
    let memo = memo();
    if let Some(p) = memo.as_ref().and_then(|m| std::fs::read_to_string(m).ok()).map(|s| PathBuf::from(s.trim())).filter(|p| p.is_file()) {
        return Some(p);
    }
    let found = search_games();
    if let Some(f) = &found {
        remember(f);
    }
    found
}

/// The file that keeps where the library was found.
fn memo() -> Option<PathBuf> {
    crate::platform::config_dir().map(|d| d.join("oodle_library.txt"))
}

fn remember(library: &Path) {
    if let Some(m) = memo() {
        let _ = std::fs::create_dir_all(m.parent().unwrap_or(&m));
        let _ = std::fs::write(m, library.to_string_lossy().as_bytes());
    }
}

fn search_games() -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = vec![];
    let mut look = |dir: &Path, depth: usize| {
        fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    if depth > 0 {
                        walk(&p, depth - 1, out);
                    }
                } else if names(&e.file_name().to_string_lossy()) {
                    out.push(p);
                }
            }
        }
        walk(dir, depth, &mut found);
    };
    for lib in crate::drives::steam_libraries() {
        look(&lib.join("steamapps").join("common"), 3);
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = std::env::var_os(var) {
            look(&PathBuf::from(pf).join("Epic Games"), 3);
        }
    }
    // Newest version first: oo2core_9 decodes everything the older ones wrote.
    // "oo2core_9_win64.dll" → 9; "liboo2corelinux64.so.9" → 9.
    let version = |p: &PathBuf| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let tail = n.strip_prefix("oo2core_").or_else(|| n.rsplit_once(".so.").map(|(_, v)| v)).unwrap_or("");
        tail.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().unwrap_or(0)
    };
    found.sort_by_key(|p| std::cmp::Reverse(version(p)));
    found.into_iter().next()
}

/// The library in use; `Some(None)` once it was looked for and not found. A loaded library stays
/// loaded, so it is never given back.
static LIB: Mutex<Option<Option<&'static Lib>>> = Mutex::new(None);

fn lib() -> Option<&'static Lib> {
    *LIB.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| load().map(|l| &*Box::leak(Box::new(l))))
}

/// The name of the library's file, for a player who looks for it.
pub const FILE_NAME: &str = if cfg!(target_os = "linux") {
    "liboo2corelinux64.so.9"
} else if cfg!(target_os = "macos") {
    "liboo2coremac64.2.9.dylib"
} else {
    "oo2core_9_win64.dll"
};

/// Whether a library of the player's can be loaded on this kind of device.
pub const CAN_LOAD: bool = !cfg!(any(target_arch = "wasm32", target_os = "android"));

/// Uses the library the player picked from one of their games. Once it has opened a save, `keep`
/// makes it the one for later launches too; `drop_choice` goes back to having none.
pub fn choose(path: &Path) -> Result<(), &'static str> {
    if !path.file_name().is_some_and(|n| names(&n.to_string_lossy())) {
        return Err(crate::i18n::tr("That isn't the compression library. Its name has to start like the one shown."));
    }
    let Some(l) = open(path) else { return Err(crate::i18n::tr("That library can't be used on this computer. Pick the copy from another game.")) };
    *LIB.lock().unwrap_or_else(|e| e.into_inner()) = Some(Some(Box::leak(Box::new(l))));
    Ok(())
}

pub fn keep(path: &Path) {
    remember(path);
}

pub fn drop_choice() {
    *LIB.lock().unwrap_or_else(|e| e.into_inner()) = Some(None);
}

/// The browser version can't load a library from the user's games.
#[cfg(target_arch = "wasm32")]
fn load() -> Option<Lib> {
    None
}

#[cfg(target_arch = "wasm32")]
fn open(_: &Path) -> Option<Lib> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn load() -> Option<Lib> {
    open(&search()?)
}

#[cfg(not(target_arch = "wasm32"))]
fn open(path: &Path) -> Option<Lib> {
    // SAFETY: loading the game's own Oodle library and looking up its two documented
    // entry points; their signatures are the published Oodle 2.x ones.
    unsafe {
        let lib = libloading::Library::new(path).ok()?;
        let decompress = *lib.get::<Decompress>(b"OodleLZ_Decompress\0").ok()?;
        let compress = lib.get::<Compress>(b"OodleLZ_Compress\0").ok().map(|s| *s);
        Some(Lib { _lib: lib, decompress, compress, path: path.to_path_buf() })
    }
}

/// Where the Oodle library was found, if it was.
pub fn location() -> Option<&'static Path> {
    lib().map(|l| l.path.as_path())
}

/// Why Oodle data can't be opened here (shown to the player).
#[cfg(target_arch = "wasm32")]
pub const MISSING: &str = crate::i18n::tx("This save is packed with a compression library that the browser version can't use. The downloaded app can open it when a game that has the library is installed (for example Sekiro or a Telltale game).");

/// Why Oodle data can't be opened here (shown to the player).
#[cfg(not(target_arch = "wasm32"))]
pub const MISSING: &str = crate::i18n::tx("This save is packed with a compression library that this program doesn't include, and none was found on this computer. It is found automatically when a game that uses it is installed (for example Sekiro or Telltale games); or open the save on a computer that has one.");

/// The most a save may say it unpacks to. The size comes from the file, and a damaged one must
/// fail to open rather than ask for more memory than there is, which ends the program.
const MAX_RAW: usize = 1 << 31;

pub fn decompress(src: &[u8], raw_len: usize) -> Option<Vec<u8>> {
    if raw_len > MAX_RAW {
        return None;
    }
    let l = lib()?;
    let mut out = Vec::new();
    out.try_reserve_exact(raw_len).ok()?;
    out.resize(raw_len, 0);
    // SAFETY: buffers are valid for the lengths given; Oodle writes at most `raw_len` bytes.
    let n = unsafe {
        (l.decompress)(src.as_ptr(), src.len() as i64, out.as_mut_ptr(), raw_len as i64, 1, 0, 0, std::ptr::null_mut(), 0, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), 0, 3)
    };
    (n == raw_len as i64).then_some(out)
}

pub fn compress(src: &[u8]) -> Option<Vec<u8>> {
    let l = lib()?;
    let f = l.compress?;
    // Oodle's documented worst case: input + 274 bytes per 256 KiB block (rounded up generously).
    let cap = src.len() + 274 * (src.len() / 0x40000 + 2) + 64;
    let mut out = vec![0u8; cap];
    // SAFETY: as above; `cap` covers Oodle's maximum compressed size.
    let n = unsafe {
        f(KRAKEN, src.as_ptr(), src.len() as i64, out.as_mut_ptr(), NORMAL, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), 0)
    };
    if n <= 0 || n as usize > cap {
        return None;
    }
    out.truncate(n as usize);
    // Check it reads back before trusting it with a save.
    (decompress(&out, src.len()).as_deref() == Some(src)).then_some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn round_trip_with_local_library() {
        let Some(p) = super::location() else {
            println!("no Oodle library found");
            return;
        };
        println!("using {}", p.display());
        let data: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let c = super::compress(&data).expect("compress");
        assert!(c.len() < data.len());
        assert_eq!(super::decompress(&c, data.len()).unwrap(), data);
    }
}
