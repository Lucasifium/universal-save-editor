//! The few things that differ between Windows, macOS, Linux and Android.

use std::path::{Path, PathBuf};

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
/// The name people see (window title, start screen); `APP_NAME` names folders and settings.
pub const DISPLAY_NAME: &str = "Universal Save Editor";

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

/// Text that names keyboard shortcuts, with the key this computer uses for them: Cmd on a Mac.
pub fn keys(text: &str) -> String {
    if cfg!(all(target_os = "macos", not(test))) {
        mac_keys(text)
    } else {
        text.to_string()
    }
}

/// Ctrl read as Cmd, except for switching tabs, which stays on Ctrl (Cmd+Tab is the system's).
fn mac_keys(text: &str) -> String {
    text.replace("Ctrl", "Cmd").replace("Cmd+Tab", "Ctrl+Tab").replace("Cmd+Shift+Tab", "Ctrl+Shift+Tab")
}

#[cfg(test)]
mod key_tests {
    #[test]
    fn mac_shortcuts_are_named_with_cmd() {
        assert_eq!(super::mac_keys("Save changes to the file (Ctrl+S)"), "Save changes to the file (Cmd+S)");
        assert_eq!(super::mac_keys("Ctrl+Tab / Ctrl+Shift+Tab"), "Ctrl+Tab / Ctrl+Shift+Tab");
        assert_eq!(super::mac_keys("Zoom: Ctrl + / Ctrl − / Ctrl 0"), "Zoom: Cmd + / Cmd − / Cmd 0");
    }
}

/// Name of the file that, placed next to the program, turns on portable mode.
pub const PORTABLE_MARKER: &str = "portable";
/// Folder beside the program that holds settings, templates and presets in portable mode.
pub const PORTABLE_DATA: &str = "data";

/// The folder to keep everything in when `marker` sits in `exe_dir`: `<exe_dir>/data`,
/// created if needed. `None` when the marker is missing or the folder can't be made (a
/// read-only drive), so the program then keeps using the normal settings folder.
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn portable_dir_in(exe_dir: &Path) -> Option<PathBuf> {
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
fn windows_dir(appdata: &Path) -> PathBuf {
    appdata.join(APP_NAME)
}

/// Label for the "show this file in the file manager" command, if there is one.
pub fn reveal_label() -> Option<&'static str> {
    if cfg!(windows) {
        Some("Show file in Explorer")
    } else if cfg!(target_os = "macos") {
        Some("Show file in Finder")
    } else if cfg!(target_os = "android") {
        None
    } else {
        Some("Open containing folder")
    }
}

pub fn reveal(path: &Path) {
    use std::process::Command;
    let _ = if cfg!(windows) {
        Command::new("explorer").arg("/select,").arg(path).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg("-R").arg(path).spawn()
    } else {
        Command::new("xdg-open").arg(path.parent().unwrap_or(Path::new("/"))).spawn()
    };
}

/// Android: the app can only read and write saves anywhere on the device once the user
/// grants "All files access".
#[cfg(target_os = "android")]
pub mod android {
    use jni::objects::{JObject, JValue};
    use jni::JavaVM;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::OnceLock;

    pub static APP: OnceLock<winit::platform::android::activity::AndroidApp> = OnceLock::new();

    fn with_env<T>(f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
        let app = APP.get()?;
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as *mut _) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
        let r = f(&mut env, &activity);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        r.ok()
    }

    fn sdk() -> i32 {
        with_env(|env, _| env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()).unwrap_or(0)
    }

    pub fn has_file_access() -> bool {
        if sdk() < 30 {
            // Older Android: the storage permission granted at install / in Settings.
            return with_env(|env, act| {
                let p = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
                Ok(env.call_method(act, "checkSelfPermission", "(Ljava/lang/String;)I", &[JValue::Object(&p)])?.i()? == 0)
            })
            .unwrap_or(false);
        }
        with_env(|env, _| env.call_static_method("android/os/Environment", "isExternalStorageManager", "()Z", &[])?.z()).unwrap_or(false)
    }

    /// Opens the system screen where the user allows file access.
    pub fn request_file_access() {
        let modern = sdk() >= 30;
        with_env(|env, act| {
            if !modern {
                let cls = env.find_class("java/lang/String")?;
                let p = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
                let arr = env.new_object_array(1, cls, &p)?;
                env.call_method(act, "requestPermissions", "([Ljava/lang/String;I)V", &[JValue::Object(&arr), JValue::Int(1)])?;
                return Ok(());
            }
            let pkg = env.call_method(act, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
            let prefix = env.new_string("package:")?;
            let uri_s = env.call_method(&prefix, "concat", "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&pkg)])?.l()?;
            let uri = env.call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&uri_s)])?.l()?;
            let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
            let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V", &[JValue::Object(&action), JValue::Object(&uri)])?;
            env.call_method(act, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&intent)])?;
            Ok(())
        });
    }

    /// The file the app was started with ("Open with", or `am start -d file:///…`), if it's
    /// a plain file path.
    pub fn intent_path() -> Option<std::path::PathBuf> {
        with_env(|env, act| {
            let intent = env.call_method(act, "getIntent", "()Landroid/content/Intent;", &[])?.l()?;
            let uri = env.call_method(&intent, "getData", "()Landroid/net/Uri;", &[])?.l()?;
            if uri.is_null() {
                return Ok(None);
            }
            let scheme = env.call_method(&uri, "getScheme", "()Ljava/lang/String;", &[])?.l()?;
            let path = env.call_method(&uri, "getPath", "()Ljava/lang/String;", &[])?.l()?;
            if scheme.is_null() || path.is_null() {
                return Ok(None);
            }
            let scheme: String = env.get_string(&scheme.into())?.into();
            let path: String = env.get_string(&path.into())?.into();
            Ok((scheme == "file").then(|| path.into()))
        })
        .flatten()
    }

    /// Bottom edge of the visible area (window pixels), as last reported by MainActivity (-1 before the first report).
    static CONTENT_BOTTOM: AtomicI32 = AtomicI32::new(-1);

    /// Height in pixels of what covers the bottom of the window (a tablet's taskbar, the
    /// navigation buttons): the window minus the content area Android reports.
    pub fn bottom_inset_px() -> f32 {
        let Some(app) = APP.get() else { return 0.0 };
        let Some(win) = app.native_window() else { return 0.0 };
        let (bottom, h) = (CONTENT_BOTTOM.load(Ordering::Relaxed), win.height());
        // Until MainActivity reports the visible area, use what Android sent with the window.
        let bottom = if bottom >= 0 { bottom } else { app.content_rect().bottom };
        if bottom > 0 && bottom < h {
            (h - bottom) as f32
        } else {
            0.0
        }
    }

    /// Shows or hides the on-screen keyboard (MainActivity.java's text-input view).
    pub fn set_keyboard(show: bool) {
        with_env(|env, act| env.call_method(act, "setKeyboard", "(Z)V", &[JValue::Bool(show.into())]).map(|_| ()));
    }

    /// What the on-screen keyboard typed, waiting for the next frame.
    pub enum Typed {
        Text(String),
        Key(eframe::egui::Key),
    }

    static TYPED: std::sync::Mutex<Vec<Typed>> = std::sync::Mutex::new(Vec::new());
    pub static CTX: OnceLock<eframe::egui::Context> = OnceLock::new();

    fn push(t: Typed) {
        if let Ok(mut q) = TYPED.lock() {
            q.push(t);
        }
        if let Some(c) = CTX.get() {
            c.request_repaint();
        }
    }

    /// Adds the keyboard's input to this frame's events.
    pub fn take_typed(raw: &mut eframe::egui::RawInput) {
        use eframe::egui::Event;
        let Ok(mut q) = TYPED.lock() else { return };
        for t in q.drain(..) {
            match t {
                Typed::Text(s) => raw.events.push(Event::Text(s)),
                Typed::Key(key) => {
                    for pressed in [true, false] {
                        raw.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
                    }
                }
            }
        }
    }

    #[no_mangle]
    extern "system" fn Java_com_universalsaveeditor_app_MainActivity_nativeText(mut env: jni::JNIEnv, _: jni::objects::JClass, text: jni::objects::JString) {
        if let Ok(s) = env.get_string(&text) {
            push(Typed::Text(s.into()));
        }
    }

    #[no_mangle]
    extern "system" fn Java_com_universalsaveeditor_app_MainActivity_nativeInset(_: jni::JNIEnv, _: jni::objects::JClass, bottom: jni::sys::jint) {
        if CONTENT_BOTTOM.swap(bottom, Ordering::Relaxed) != bottom {
            if let Some(c) = CTX.get() {
                c.request_repaint();
            }
        }
    }

    #[no_mangle]
    extern "system" fn Java_com_universalsaveeditor_app_MainActivity_nativeKey(_: jni::JNIEnv, _: jni::objects::JClass, code: jni::sys::jint) {
        use eframe::egui::Key;
        // android.view.KeyEvent key codes.
        let key = match code {
            67 => Key::Backspace,
            112 => Key::Delete,
            66 | 160 => Key::Enter,
            21 => Key::ArrowLeft,
            22 => Key::ArrowRight,
            19 => Key::ArrowUp,
            20 => Key::ArrowDown,
            61 => Key::Tab,
            _ => return,
        };
        push(Typed::Key(key));
    }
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
