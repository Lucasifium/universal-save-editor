//! A simple built-in file browser, for where the system's own file dialogs can't be used: on
//! Android, and with a game controller.

// The browser version never shows it.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use crate::widgets::ScrollLock;
use crate::i18n::{tr, trf};
use eframe::egui::{self, RichText, ScrollArea};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    OpenFile,
    Folder,
    SaveFile,
}

pub struct FileBrowser {
    mode: Mode,
    title: String,
    dir: PathBuf,
    name: String,
    /// (name, is folder, size)
    entries: Vec<(String, bool, u64)>,
    error: Option<String>,
    places: Vec<(String, PathBuf)>,
    /// A file of that name is there already: asked about before it is picked.
    replace: Option<PathBuf>,
    /// Android: whether file access was granted, re-checked now and then (the user grants it
    /// in the system settings and comes back).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    access: Option<(bool, f64)>,
}

/// What the browser was closed with.
pub enum Outcome {
    Picked(PathBuf),
    Cancelled,
}

fn places() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    if cfg!(target_os = "android") {
        let internal = PathBuf::from("/storage/emulated/0");
        out.push((tr("Phone storage").to_string(), internal.clone()));
        for (label, sub) in [
            (tr("Downloads"), "Download"),
            ("RetroArch saves", "RetroArch/saves"),
            (tr("Documents"), "Documents"),
        ] {
            let p = internal.join(sub);
            if p.is_dir() {
                out.push((label.to_string(), p));
            }
        }
        // SD cards and USB drives show up as /storage/XXXX-XXXX.
        if let Ok(rd) = std::fs::read_dir("/storage") {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n != "emulated" && n != "self" && e.path().is_dir() {
                    out.push((trf("SD card ({0})", &[&n]), e.path()));
                }
            }
        }
    } else if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from) {
        out.push((tr("Home folder").to_string(), home.clone()));
        for (label, sub) in [
            (tr("Downloads"), "Downloads"),
            (tr("Documents"), "Documents"),
            // Where games for Windows keep their saves on a Steam Deck.
            ("Steam (Proton)", ".local/share/Steam/steamapps/compatdata"),
            ("Steam (Proton)", ".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata"),
            ("AppData", "AppData"),
        ] {
            let p = home.join(sub);
            if p.is_dir() {
                out.push((label.to_string(), p));
            }
        }
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        for d in crate::drives::roots() {
            out.push((d.display().to_string(), d));
        }
    }
    out
}

impl FileBrowser {
    pub fn new(mode: Mode, title: impl Into<String>, start: Option<PathBuf>, name: Option<String>) -> Self {
        let places = places();
        let dir = start
            .filter(|d| d.is_dir())
            .or_else(|| places.first().map(|p| p.1.clone()))
            .unwrap_or_else(|| PathBuf::from("/"));
        let mut b = Self {
            mode,
            title: title.into(),
            dir,
            name: name.unwrap_or_default(),
            entries: vec![],
            error: None,
            places,
            replace: None,
            access: None,
        };
        b.refresh();
        b
    }

    fn refresh(&mut self) {
        self.entries.clear();
        self.error = None;
        match std::fs::read_dir(&self.dir) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let md = e.metadata().ok();
                    let is_dir = md.as_ref().is_some_and(|m| m.is_dir());
                    if self.mode == Mode::Folder && !is_dir {
                        continue;
                    }
                    self.entries
                        .push((e.file_name().to_string_lossy().into_owned(), is_dir, md.map_or(0, |m| m.len())));
                }
                self.entries
                    .sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            }
            Err(e) => self.error = Some(trf("Can't open this folder: {0}", &[&e])),
        }
    }

    fn go(&mut self, dir: PathBuf) {
        self.replace = None;
        self.dir = dir;
        self.refresh();
    }

    /// `below` is what the legend of a game controller covers of the window's lower edge.
    pub fn show(&mut self, ctx: &egui::Context, below: f32) -> Option<Outcome> {
        let mut out = None;
        let mut screen = ctx.screen_rect().shrink(8.0);
        screen.max.y -= below;
        if !cfg!(target_os = "android") {
            // The size below is that of the inside: leave room for the title bar and the edges.
            screen.max -= egui::vec2(26.0, if crate::touch::on() { 92.0 } else { 76.0 });
        }
        // Android: stay clear of the gesture bar along the bottom edge.
        if cfg!(target_os = "android") {
            screen.max.y -= 56.0;
            // The on-screen keyboard covers the lower part of the window: keep the dialog, with its
            // file name box and buttons, in the part above it.
            if self.mode == Mode::SaveFile && ctx.wants_keyboard_input() {
                screen.max.y = screen.min.y + screen.height() * 0.5;
            }
        }
        let shown = egui::Window::new(crate::touch::title(ctx, RichText::new(self.title.clone()).heading()))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .fixed_rect(screen)
            .show(ctx, |ui| {
                ui.spacing_mut().interact_size.y = crate::touch::target().max(36.0);
                #[cfg(target_os = "android")]
                {
                    let now = ui.input(|i| i.time);
                    let stale = self.access.map_or(true, |(_, t)| now - t > 1.0);
                    if stale {
                        let ok = crate::platform::android::has_file_access();
                        if self.access.is_some_and(|(was, _)| !was && ok) {
                            self.refresh();
                        }
                        self.access = Some((ok, now));
                    }
                    if self.access.is_some_and(|(ok, _)| !ok) {
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
                        ui.group(|ui| {
                            ui.label(tr("Allow \u{201C}All files access\u{201D} so the editor can open and save game saves on your phone."));
                            if ui.button(tr("Allow access\u{2026}")).clicked() {
                                crate::platform::android::request_file_access();
                            }
                        });
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    let mut target = None;
                    // Only the most specific place is marked, so a tap on another one is clearly a move.
                    let here = self.places.iter().filter(|(_, p)| self.dir.starts_with(p)).map(|(_, p)| p.components().count()).max();
                    for (label, p) in &self.places {
                        let marked = self.dir.starts_with(p) && Some(p.components().count()) == here;
                        if ui.selectable_label(marked, label).clicked() {
                            target = Some(p.clone());
                        }
                    }
                    if let Some(p) = target {
                        self.go(p);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.dir.parent().is_some(), egui::Button::new(tr("Up"))).clicked() {
                        if let Some(p) = self.dir.parent().map(Path::to_path_buf) {
                            self.go(p);
                        }
                    }
                    // A long path keeps its last two folders, which are the ones that matter.
                    let path = self.dir.display().to_string();
                    let parts: Vec<_> = self.dir.components().collect();
                    let shown = if parts.len() > 3 {
                        format!("\u{2026}/{}", parts[parts.len() - 2..].iter().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
                    } else {
                        path.clone()
                    };
                    ui.add(egui::Label::new(RichText::new(shown).monospace()).truncate()).on_hover_text(path);
                });
                ui.separator();

                // Footer first so the list takes the remaining space.
                egui::TopBottomPanel::bottom("browser_footer").show_inside(ui, |ui| {
                    ui.add_space(4.0);
                    if self.mode == Mode::SaveFile {
                        ui.horizontal(|ui| {
                            ui.label(tr("File name:"));
                            ui.add(crate::widgets::line_edit(&mut self.name).desired_width(f32::INFINITY));
                        });
                    }
                    // Another name or folder is another question.
                    let asked = self.mode == Mode::SaveFile && self.replace.as_ref().is_some_and(|p| *p == self.dir.join(self.name.trim()));
                    if asked {
                        ui.label(RichText::new(trf("{0} is already in this folder.", &[&self.name.trim()])).color(crate::theme::fg(ui, crate::theme::WARN)));
                    }
                    ui.horizontal(|ui| {
                        let (label, ok) = match self.mode {
                            Mode::OpenFile => ("", false),
                            Mode::Folder => (tr("Use this folder"), true),
                            Mode::SaveFile if asked => (tr("Replace it"), true),
                            Mode::SaveFile => (tr("Save here"), !self.name.trim().is_empty()),
                        };
                        if !label.is_empty() && ui.add_enabled(ok, egui::Button::new(label)).clicked() {
                            let to = self.dir.join(self.name.trim());
                            if self.mode == Mode::Folder {
                                out = Some(Outcome::Picked(self.dir.clone()));
                            } else if to.exists() && self.replace.as_ref() != Some(&to) {
                                self.replace = Some(to);
                            } else {
                                out = Some(Outcome::Picked(to));
                            }
                        }
                        if ui.button(tr("Cancel")).clicked() {
                            out = Some(Outcome::Cancelled);
                        }
                    });
                });

                if let Some(e) = &self.error {
                    ui.colored_label(crate::theme::fg(ui, crate::theme::ERR), e);
                }
                let mut open_dir = None;
                ScrollArea::vertical().auto_shrink([false, false]).show_locked(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                        if self.entries.is_empty() && self.error.is_none() {
                            ui.weak(tr("(empty folder)"));
                        }
                        for (name, is_dir, size) in &self.entries {
                            let text = if *is_dir {
                                RichText::new(format!("{name}/")).strong()
                            } else {
                                RichText::new(match crate::app::large_save_note(*size) {
                                    Some(n) => format!("{name}    {}  \u{00B7}  {n}", crate::app::human_size(*size as usize)),
                                    None => format!("{name}    {}", crate::app::human_size(*size as usize)),
                                })
                            };
                            let r = ui.add(egui::SelectableLabel::new(self.name == *name, text));
                            if r.clicked() {
                                if *is_dir {
                                    open_dir = Some(self.dir.join(name));
                                } else if self.mode == Mode::SaveFile {
                                    self.name = name.clone();
                                } else {
                                    out = Some(Outcome::Picked(self.dir.join(name)));
                                }
                            }
                        }
                    });
                });
                if let Some(d) = open_dir {
                    self.go(d);
                }
            });
        if let Some(w) = shown {
            crate::app::mark_dialog(ctx, w.response.layer_id);
        }
        out
    }
}
