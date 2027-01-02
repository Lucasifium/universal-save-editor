//! Where things are on Windows, macOS, Linux, Android and in the browser.

use std::path::PathBuf;

/// The time now, in nanoseconds since 1970. The browser has no clock the standard library can
/// read (asking it ends the program), so there it comes from the page.
pub fn unix_nanos() -> u128 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() * 1e6) as u128
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
    }
}

pub const APP_NAME: &str = "UniversalSaveEditor";
#[cfg(target_os = "android")]
static ANDROID_DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
pub fn set_android_data_dir(p: PathBuf) {
    let _ = ANDROID_DATA.set(p);
}

/// Where the app keeps its own settings.
#[cfg(target_os = "android")]
pub fn config_dir() -> Option<PathBuf> {
    ANDROID_DATA.get().cloned()
}

/// Name of the file that, placed next to the program, turns on portable mode.
pub const PORTABLE_MARKER: &str = "portable";
/// Folder beside the program that holds settings, templates and presets in portable mode.
pub const PORTABLE_DATA: &str = "data";

/// The folder to keep everything in when `marker` sits in `exe_dir`: `<exe_dir>/data`,
/// created if needed. `None` when the marker is missing or the folder can't be made (a
/// read-only drive), so the program then keeps using the normal settings folder.
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn portable_dir_in(exe_dir: &std::path::Path) -> Option<PathBuf> {
    if !exe_dir.join(PORTABLE_MARKER).is_file() {
        return None;
    }
    let data = exe_dir.join(PORTABLE_DATA);
    std::fs::create_dir_all(&data).ok()?;
    Some(data)
}

/// The portable data folder next to the running program, if portable mode is on.
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn portable_dir() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        portable_dir_in(exe.parent()?)
    })
    .clone()
}

#[cfg(any(target_os = "android", target_arch = "wasm32"))]
pub fn portable_dir() -> Option<PathBuf> {
    None
}

/// Where the app keeps its own settings.
#[cfg(not(target_os = "android"))]
pub fn config_dir() -> Option<PathBuf> {
    if let Some(d) = portable_dir() {
        return Some(d);
    }
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) {
        env("APPDATA").map(|d| windows_dir(&d))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library").join("Application Support").join(APP_NAME))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config"))).map(|d| d.join(APP_NAME))
    }?;
    Some(dir)
}

/// %APPDATA%\UniversalSaveEditor.
#[cfg(not(target_os = "android"))]
fn windows_dir(appdata: &std::path::Path) -> PathBuf {
    appdata.join(APP_NAME)
}

/// Steam's `userdata` folders on this machine (one subfolder per account that has played).
pub fn steam_userdata_dirs() -> Vec<PathBuf> {
    crate::drives::STEAM_ROOTS.get(steam_userdata_dirs_now)
}

fn steam_userdata_dirs_now() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut roots: Vec<PathBuf> = vec![];
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(out) = std::process::Command::new("reg")
            .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(p) = text.lines().find_map(|l| l.split("REG_SZ").nth(1)) {
                // Steam writes it with forward slashes ("f:/steam").
                roots.push(PathBuf::from(p.trim().replace('/', "\\")));
            }
        }
        // The machine-wide install path (Steam installed for every user, or the user key missing).
        for key in [r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", r"HKLM\SOFTWARE\Valve\Steam"] {
            if let Ok(out) = std::process::Command::new("reg").args(["query", key, "/v", "InstallPath"]).creation_flags(CREATE_NO_WINDOW).output() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(p) = text.lines().find_map(|l| l.split("REG_SZ").nth(1)) {
                    roots.push(PathBuf::from(p.trim().replace('/', "\\")));
                }
            }
        }
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(pf) = env(var) {
                roots.push(pf.join("Steam"));
            }
        }
        // Steam installed on another drive that the registry does not point to.
        roots.extend(crate::drives::steam_roots_on(&crate::drives::roots()));
    }
    if let Some(home) = env("HOME") {
        roots.push(home.join(".local/share/Steam"));
        roots.push(home.join(".steam/steam"));
        roots.push(home.join(".steam/root"));
        roots.push(home.join(".steam/debian-installation"));
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.steam/steam"));
        roots.push(home.join("Library/Application Support/Steam"));
        // Flatpak Steam and the Snap package.
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        roots.push(home.join("snap/steam/common/.local/share/Steam"));
    }
    let mut out: Vec<PathBuf> = vec![];
    for r in roots {
        let u = r.join("userdata");
        // ~/.steam/steam is usually a link to ~/.local/share/Steam: list it once.
        let u = std::fs::canonicalize(&u).unwrap_or(u);
        // Windows gives canonical paths a `\\?\` prefix that no other path has.
        let plain = u.to_string_lossy().strip_prefix(r"\\?\").map(PathBuf::from);
        let u = plain.unwrap_or(u);
        if u.is_dir() && !out.contains(&u) {
            out.push(u);
        }
    }
    out
}

#[cfg(all(test, not(any(target_os = "android", target_arch = "wasm32"))))]
mod portable_tests {
    use super::*;

    #[test]
    fn portable_mode_needs_the_marker_and_keeps_data_beside_the_program() {
        let base = std::env::temp_dir().join(format!("use-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        assert_eq!(portable_dir_in(&base), None, "no marker, no portable mode");
        assert!(!base.join(PORTABLE_DATA).exists(), "nothing is created without the marker");
        std::fs::write(base.join(PORTABLE_MARKER), "").unwrap();
        let d = portable_dir_in(&base).expect("portable");
        assert_eq!(d, base.join(PORTABLE_DATA));
        assert!(d.is_dir());
        // A folder called portable is not the marker.
        std::fs::remove_file(base.join(PORTABLE_MARKER)).unwrap();
        std::fs::create_dir(base.join(PORTABLE_MARKER)).unwrap();
        assert_eq!(portable_dir_in(&base), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}
