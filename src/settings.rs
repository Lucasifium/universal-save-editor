//! Small persisted preferences, stored in the app's config folder (on Windows,
//! %APPDATA%\UniversalSaveEditor\settings.json): theme, zoom, recent files and view toggles.

use serde_json::{json, Value};
use crate::own_colors::Colors;
use crate::theme::Choice;
use std::path::PathBuf;

pub const MAX_RECENT: usize = 12;
/// Games remembered as recently opened.
pub const MAX_RECENT_GAMES: usize = 6;

#[derive(Clone)]
pub struct Settings {
    pub recent: Vec<PathBuf>,
    pub dark: bool,
    /// Follow the system's dark or light theme (`dark` is kept for when the system says nothing).
    pub follow_system: bool,
    /// The high contrast theme, whatever `dark` and `follow_system` say.
    pub high_contrast: bool,
    /// The colours of windows, buttons and titles.
    pub colors: Colors,
    pub zoom: f32,
    pub show_raw_keys: bool,
    pub show_advanced: bool,
    /// Show the list of changes and ask before writing a save.
    pub confirm_save: bool,
    /// Where backups go, when the player chose a folder (otherwise the app's own folder).
    pub backup_dir: Option<PathBuf>,
    /// Folders chosen for backups before, still searched for the copies made there.
    pub earlier_backup_dirs: Vec<PathBuf>,
    /// Show the step-by-step "find a value" guide in the hex view.
    pub hex_guide: bool,
    /// Automatic backups kept per save.
    pub backup_keep: usize,
    /// A limit on the size of all backups together, in GB (0: no limit).
    pub backup_cap_gb: u64,
    /// Interface language code ("de"); `None` follows the system.
    pub language: Option<String>,
    /// Check GitHub for a newer release when the program starts (the player is asked once on the first launch).
    pub check_updates: bool,
    /// Windows: the editor is listed in Explorer's "Open with" for a few save file types.
    pub open_with: bool,
    /// The player has answered the one-time question about update checks (or already turned
    /// them on). Kept across versions so the question is never asked twice.
    /// The start page's first-run pointers were dismissed ("Got it").
    pub pointers_seen: bool,
    pub update_question_answered: bool,
    /// Also search removable and network drives for saves.
    pub search_removable: bool,
    /// The newest version the player dismissed, so it isn't offered again.
    pub dismissed_update: Option<String>,
    /// File notes (the line under the toolbar) the player dismissed, so they stay hidden.
    pub hidden_notes: Vec<String>,
    /// Games starred by the player (catalog names), shown first on the start page.
    pub favourites: Vec<String>,
    /// The games opened last (catalog names), newest first.
    pub recent_games: Vec<String>,
    /// The window's size when it was last resized (points), to open at again.
    pub window_size: Option<[f32; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { recent: vec![], dark: true, follow_system: false, high_contrast: false, colors: Colors::default(), zoom: 1.0, show_raw_keys: false, show_advanced: false, confirm_save: true, backup_dir: None, earlier_backup_dirs: vec![], hex_guide: true, backup_keep: crate::backups::KEEP, backup_cap_gb: 0, language: None, check_updates: false, open_with: false, update_question_answered: false, pointers_seen: false, search_removable: false, dismissed_update: None, hidden_notes: vec![], favourites: vec![], recent_games: vec![], window_size: None }
    }
}

fn path() -> Option<PathBuf> {
    crate::platform::config_dir().map(|d| d.join("settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Self::default();
        let Some(v) = path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            return s;
        };
        if let Some(r) = v["recent"].as_array() {
            s.recent = r.iter().filter_map(|x| x.as_str()).map(PathBuf::from).collect();
        }
        s.dark = v["dark"].as_bool().unwrap_or(s.dark);
        s.follow_system = v["follow_system"].as_bool().unwrap_or(false);
        s.high_contrast = v["high_contrast"].as_bool().unwrap_or(false);
        s.colors = Colors::from_json(&v["colors"]);
        s.zoom = v["zoom"].as_f64().map(|z| z as f32).filter(|z| (0.5..=3.0).contains(z)).unwrap_or(1.0);
        s.show_raw_keys = v["show_raw_keys"].as_bool().unwrap_or(false);
        s.show_advanced = v["show_advanced"].as_bool().unwrap_or(false);
        s.confirm_save = v["confirm_save"].as_bool().unwrap_or(true);
        s.hex_guide = v["hex_guide"].as_bool().unwrap_or(true);
        s.backup_dir = v["backup_dir"].as_str().filter(|d| !d.is_empty()).map(PathBuf::from);
        if let Some(r) = v["earlier_backup_dirs"].as_array() {
            s.earlier_backup_dirs = r.iter().filter_map(|x| x.as_str()).filter(|d| !d.is_empty()).map(PathBuf::from).collect();
        }
        s.backup_keep = v["backup_keep"].as_u64().map(|n| (n as usize).clamp(crate::backups::KEEP_MIN, crate::backups::KEEP_MAX)).unwrap_or(crate::backups::KEEP);
        s.backup_cap_gb = v["backup_cap_gb"].as_u64().unwrap_or(0).min(100_000);
        s.language = v["language"].as_str().filter(|l| !l.is_empty()).map(str::to_string);
        s.open_with = v["open_with"].as_bool().unwrap_or(false);
        s.check_updates = v["check_updates"].as_bool().unwrap_or(false);
        // Settings from before the question existed: asked once, unless updates are already on.
        s.update_question_answered = v["update_question_answered"].as_bool().unwrap_or(s.check_updates);
        // Someone who has opened files before needs no pointers.
        s.pointers_seen = v["pointers_seen"].as_bool().unwrap_or(!s.recent.is_empty());
        s.search_removable = v["search_removable"].as_bool().unwrap_or(false);
        s.dismissed_update = v["dismissed_update"].as_str().filter(|l| !l.is_empty()).map(str::to_string);
        if let Some(r) = v["hidden_notes"].as_array() {
            s.hidden_notes = r.iter().filter_map(|x| x.as_str()).map(str::to_string).collect();
        }
        if let Some(r) = v["favourites"].as_array() {
            s.favourites = r.iter().filter_map(|x| x.as_str()).map(str::to_string).collect();
        }
        if let Some(r) = v["recent_games"].as_array() {
            s.recent_games = r.iter().filter_map(|x| x.as_str()).map(str::to_string).take(MAX_RECENT_GAMES).collect();
        }
        if let Some([w, h]) = v["window_size"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect::<Vec<_>>()).as_deref() {
            s.window_size = Some([*w as f32, *h as f32]);
        }
        s
    }

    /// The theme picked.
    pub fn theme(&self) -> Choice {
        match self {
            s if s.high_contrast => Choice::Contrast,
            s if s.follow_system => Choice::System,
            s if s.dark => Choice::Dark,
            _ => Choice::Light,
        }
    }

    /// Picks a theme and applies it. Returns whether that changed anything.
    pub fn set_theme(&mut self, ctx: &eframe::egui::Context, choice: Choice) -> bool {
        if choice == self.theme() {
            return false;
        }
        self.high_contrast = choice == Choice::Contrast;
        self.follow_system = choice == Choice::System;
        match choice {
            Choice::Dark => self.dark = true,
            Choice::Light => self.dark = false,
            // The last of dark and light picked is kept.
            Choice::Contrast | Choice::System => {}
        }
        self.apply_look(ctx);
        true
    }

    /// Draws the window in the theme and the colours picked.
    pub fn apply_look(&self, ctx: &eframe::egui::Context) {
        let choice = self.theme();
        crate::own_colors::set(self.colors, choice == Choice::Contrast);
        crate::theme::apply_choice(ctx, choice, self.dark);
    }

    /// The settings as written to settings.json.
    pub fn to_json(&self) -> Value {
        json!({
            "recent": self.recent.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "dark": self.dark,
            "follow_system": self.follow_system,
            "high_contrast": self.high_contrast,
            "colors": self.colors.to_json(),
            "zoom": self.zoom,
            "show_raw_keys": self.show_raw_keys,
            "show_advanced": self.show_advanced,
            "confirm_save": self.confirm_save,
            "hex_guide": self.hex_guide,
            "backup_dir": self.backup_dir.as_ref().map(|d| d.to_string_lossy().to_string()),
            "earlier_backup_dirs": self.earlier_backup_dirs.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "backup_keep": self.backup_keep,
            "backup_cap_gb": self.backup_cap_gb,
            "language": self.language,
            "check_updates": self.check_updates,
            "open_with": self.open_with,
            "update_question_answered": self.update_question_answered,
            "pointers_seen": self.pointers_seen,
            "search_removable": self.search_removable,
            "dismissed_update": self.dismissed_update,
            "hidden_notes": self.hidden_notes,
            "favourites": self.favourites,
            "recent_games": self.recent_games,
            "window_size": self.window_size,
        })
    }

    pub fn save(&self) {
        // Tests never write the player's own settings.
        if cfg!(test) {
            return;
        }
        let Some(p) = path() else { return };
        let v = self.to_json();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = write_atomic(&p, serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
    }

    /// The key a file note is remembered by when dismissed.
    pub fn note_key(note: &str) -> String {
        note.chars().take(160).collect()
    }

    /// Switches backups to `dir` (`None`: the default), remembering the folder used until now
    /// so the copies already in it stay listed.
    pub fn set_backup_dir(&mut self, dir: Option<PathBuf>) {
        if let Some(old) = self.backup_dir.take() {
            if !self.earlier_backup_dirs.contains(&old) {
                self.earlier_backup_dirs.push(old);
            }
        }
        self.backup_dir = dir;
        crate::backups::set_root(self.backup_dir.clone());
        crate::backups::set_earlier_roots(self.earlier_backup_dirs.clone());
        self.save();
    }

    /// Remembers a game (by its catalog name) as the one opened last.
    pub fn push_recent_game(&mut self, name: &str) {
        self.recent_games.retain(|g| g != name);
        self.recent_games.insert(0, name.to_string());
        self.recent_games.truncate(MAX_RECENT_GAMES);
        self.save();
    }

    pub fn is_favourite(&self, name: &str) -> bool {
        self.favourites.iter().any(|g| g == name)
    }

    pub fn toggle_favourite(&mut self, name: &str) {
        if self.is_favourite(name) {
            self.favourites.retain(|g| g != name);
        } else {
            self.favourites.push(name.to_string());
        }
        self.save();
    }

    pub fn push_recent(&mut self, p: &std::path::Path) {
        // Kept absolute: a file opened by a relative path (from a terminal) was listed a second
        // time once it was opened by its full path, and stopped opening from another folder.
        let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        self.recent.retain(|r| *r != p);
        self.recent.insert(0, p);
        self.recent.truncate(MAX_RECENT);
        self.save();
    }
}

/// Writes the settings file so that a crash part way leaves the old file whole: the new text
/// goes to a file beside it, is checked, and only then renamed over it.
fn write_atomic(p: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    crate::backups::write_verified(p, bytes, true)
}

/// Folders where games commonly keep saves, that exist on this machine.
pub fn save_locations() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    if cfg!(target_os = "android") {
        let phone = PathBuf::from("/storage/emulated/0");
        for (label, sub) in [("RetroArch saves", "RetroArch/saves"), ("RetroArch states", "RetroArch/states"), (crate::i18n::tr("Downloads"), "Download"), (crate::i18n::tr("Documents"), "Documents")] {
            let p = phone.join(sub);
            if p.is_dir() {
                out.push((label.to_string(), p));
            }
        }
        out.push((crate::i18n::tr("Phone storage").to_string(), phone));
        return out;
    }
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if let Some(appdata) = env("APPDATA") {
        // Ren'Py keeps one folder per game; list the most recently used ones.
        let renpy = appdata.join("RenPy");
        if let Ok(rd) = std::fs::read_dir(&renpy) {
            let mut games: Vec<(std::time::SystemTime, String, PathBuf)> = rd
                .flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| {
                    let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    let name = e.file_name().to_string_lossy().split('-').next().unwrap_or("").to_string();
                    (t, name, e.path())
                })
                .filter(|(_, n, _)| !n.is_empty() && n != "tokens" && n != "persistent")
                .collect();
            games.sort_by_key(|g| std::cmp::Reverse(g.0));
            for (_, name, path) in games.into_iter().take(6) {
                out.push((format!("Ren'Py: {name}"), path));
            }
        }
    }
    if let Some(home) = env("USERPROFILE") {
        for (label, p) in [
            ("Unity games (LocalLow)", home.join("AppData").join("LocalLow")),
            ("Saved Games", home.join("Saved Games")),
            ("Documents \u{203A} My Games", home.join("Documents").join("My Games")),
        ] {
            if p.is_dir() {
                out.push((label.to_string(), p));
            }
        }
    }
    if let Some(local) = env("LOCALAPPDATA") {
        out.push(("Local AppData (Unreal & others)".into(), local));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favourites_toggle_and_recent_games_keep_order() {
        let mut s = Settings::default();
        s.toggle_favourite("A");
        assert!(s.is_favourite("A"));
        s.toggle_favourite("A");
        assert!(!s.is_favourite("A"));
        for n in ["a", "b", "c", "d", "e", "f", "g", "b"] {
            s.push_recent_game(n);
        }
        assert_eq!(s.recent_games.len(), MAX_RECENT_GAMES);
        assert_eq!(s.recent_games[0], "b");
        assert_eq!(s.recent_games.iter().filter(|g| *g == "b").count(), 1);
    }

    #[test]
    fn settings_file_is_replaced_whole() {
        let d = std::env::temp_dir().join(format!("use-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.json");
        std::fs::write(&p, b"{\"dark\": true}").unwrap();
        write_atomic(&p, b"{\"dark\": false}").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"{\"dark\": false}");
        // Nothing is left beside it.
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
