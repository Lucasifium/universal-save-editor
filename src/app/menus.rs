//! The menus: one table of what is in them, and the menu row at the top of the window. On a Mac
//! the same table fills the menu bar at the top of the screen (see `menu_model`).

use super::palette::Cmd;
use super::*;
use crate::i18n::{tr_any, tx};

/// The "show in the file manager" command for the open file or (`backups`) its backups folder.
pub(super) fn reveal_text(backups: bool) -> Option<&'static str> {
    platform::reveal_label()?;
    Some(if cfg!(windows) {
        if backups { tr("Show backups in Explorer") } else { tr("Show file in Explorer") }
    } else if cfg!(target_os = "macos") {
        if backups { tr("Show backups in Finder") } else { tr("Show file in Finder") }
    } else if backups {
        tr("Open backups folder")
    } else {
        tr("Open containing folder")
    })
}

/// One entry of a menu.
pub(super) enum Item {
    /// A command, shown where it makes sense and greyed out where it can't run now.
    Cmd(Cmd),
    /// A line between groups.
    Line,
    /// A menu of its own inside this one.
    Sub(&'static str, &'static [Item]),
    Recent,
    OpenAs,
    /// Browser version: the files as they were before they were saved in place.
    Originals,
    QuickRestore,
    Themes,
    /// The zoom shortcuts.
    Zoom,
    /// The other files in the open archive.
    Archive,
}

/// The Backups menu, which the start page's card points to.
const BACKUPS: &str = tx("Backups");

/// Every menu, from left to right.
pub(super) const MENUS: &[(&str, &[Item])] = &[
    (
        tx("File"),
        &[
            Item::Cmd(Cmd::Open),
            Item::Cmd(Cmd::OpenInPlace),
            Item::Cmd(Cmd::FindSaves),
            Item::Recent,
            Item::OpenAs,
            Item::Line,
            Item::Cmd(Cmd::Save),
            Item::Cmd(Cmd::SaveAs),
            Item::Cmd(Cmd::Reload),
            Item::Cmd(Cmd::CloseSave),
            Item::Line,
            Item::Cmd(Cmd::RevertAll),
            Item::Line,
            Item::Cmd(Cmd::Export),
            Item::Cmd(Cmd::Import),
        ],
    ),
    (
        BACKUPS,
        &[
            Item::Cmd(Cmd::BackUpNow),
            Item::Cmd(Cmd::BackUpNewGame),
            Item::Cmd(Cmd::SaveManager),
            Item::Cmd(Cmd::BackupSpace),
            Item::Originals,
            Item::Line,
            Item::QuickRestore,
        ],
    ),
    (
        tx("Edit"),
        &[
            Item::Cmd(Cmd::Undo),
            Item::Cmd(Cmd::Redo),
            Item::Line,
            Item::Cmd(Cmd::Find),
            Item::Cmd(Cmd::SearchAll),
            Item::Line,
            Item::Cmd(Cmd::CopyChanges),
            Item::Line,
            Item::Cmd(Cmd::Preferences),
        ],
    ),
    (
        tx("View"),
        &[
            Item::Cmd(Cmd::ShowAdvanced),
            Item::Cmd(Cmd::ShowRawKeys),
            Item::Cmd(Cmd::ChangesPanel),
            Item::Cmd(Cmd::ShowNote),
            Item::Cmd(Cmd::ReviewBeforeSave),
            Item::Line,
            Item::Themes,
            Item::Cmd(Cmd::Colors),
            Item::Line,
            Item::Zoom,
            Item::Line,
            Item::Cmd(Cmd::DecodedAsHex),
        ],
    ),
    (
        tx("Tools"),
        &[
            Item::Cmd(Cmd::LocateData),
            Item::Cmd(Cmd::Decrypt),
            Item::Cmd(Cmd::ChangeSteam),
            Item::Cmd(Cmd::CheatPatches),
            Item::Cmd(Cmd::FindChecksum),
            Item::Cmd(Cmd::TemplatesFolder),
            Item::Sub(tx("Presets"), &[Item::Cmd(Cmd::PresetSave), Item::Cmd(Cmd::PresetApply), Item::Cmd(Cmd::PresetOpen)]),
            Item::Cmd(Cmd::Compare),
            Item::Archive,
            Item::Cmd(Cmd::CopySlot),
            Item::Cmd(Cmd::XboxSteam),
            Item::Line,
            Item::Cmd(Cmd::Reveal),
        ],
    ),
    (
        tx("Help"),
        &[
            Item::Cmd(Cmd::Shortcuts),
            Item::Cmd(Cmd::Controller),
            Item::Cmd(Cmd::SupportedGames),
            Item::Cmd(Cmd::Website),
            Item::Line,
            Item::Cmd(Cmd::Report),
            Item::Cmd(Cmd::ReportEditor),
            Item::Cmd(Cmd::RequestGame),
            Item::Cmd(Cmd::Questions),
            Item::Line,
            Item::Cmd(Cmd::CheckUpdate),
            Item::Line,
            Item::Cmd(Cmd::Licences),
            Item::Cmd(Cmd::About),
        ],
    ),
];

/// The line in the View menu that names the zoom shortcuts.
pub(super) fn zoom_text() -> String {
    platform::keys(tr("Zoom: Ctrl + / Ctrl \u{2212} / Ctrl 0"))
}

/// How a message names the backup `v` about to be put back.
pub(super) fn backup_name(v: &crate::backups::Version) -> String {
    trf("the backup from {0}", &[&crate::backups::describe(v.when)])
}

/// The backups of the open file, as Quick restore lists them.
#[derive(Default)]
pub(super) struct Restorable {
    /// There is a backup to put back, or a file to take one of.
    pub(super) offered: bool,
    /// The original save, kept next to the file.
    pub(super) bak: Option<PathBuf>,
    pub(super) versions: Vec<crate::backups::Version>,
    pub(super) folder: Option<PathBuf>,
}

impl App {
    /// Whether the menus are in the system's own menu bar, so the window needs no row for them.
    pub(super) fn system_menu_bar(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.mac_menu.is_some();
        #[cfg(not(target_os = "macos"))]
        false
    }

    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::menu::bar(ui, |ui| {
            if crate::touch::on() {
                ui.spacing_mut().button_padding.x = 16.0;
            }
            self.menus(ui);
        });
    }

    /// The menus, in the menu bar or (on a phone) under the toolbar's menu button.
    pub(super) fn menus(&mut self, ui: &mut egui::Ui) {
        for (title, items) in MENUS {
            let menu = ui.menu_button(tr_any(title), |ui| self.menu_items(ui, items)).response;
            if *title == BACKUPS {
                self.point_at(ui, menu.rect, 3);
            }
        }
    }

    pub(super) fn menu_items(&mut self, ui: &mut egui::Ui, items: &[Item]) {
        // Two lines never follow each other when what is between them isn't offered.
        let mut after_line = true;
        for item in items {
            if let Item::Line = item {
                if !after_line {
                    ui.separator();
                }
                after_line = true;
                continue;
            }
            after_line &= !self.menu_item(ui, item);
        }
    }

    /// Draws one entry. Returns whether it is offered here.
    fn menu_item(&mut self, ui: &mut egui::Ui, item: &Item) -> bool {
        match item {
            Item::Cmd(c) => return self.command_item(ui, *c),
            Item::Line => {
                ui.separator();
            }
            Item::Sub(title, items) => {
                ui.menu_button(tr_any(title), |ui| self.menu_items(ui, items));
            }
            Item::Recent => self.recent_menu(ui),
            Item::OpenAs => {
                let mut way = None;
                ui.add_enabled_ui(self.doc.is_some(), |ui| {
                    ui.menu_button(tr("Open as"), |ui| way = self.open_as_items(ui)).response.on_hover_text(tr("Read this file another way, for when the editor guessed wrong"));
                });
                if let Some(w) = way {
                    ui.close_menu();
                    self.open_as(w);
                }
            }
            Item::Originals => {
                #[cfg(target_arch = "wasm32")]
                {
                    self.originals_item(ui);
                    return crate::web::can_save_in_place();
                }
                #[cfg(not(target_arch = "wasm32"))]
                return false;
            }
            Item::QuickRestore => self.quick_restore_menu(ui),
            Item::Themes => {
                ui.label(tr("Theme:"));
                if self.theme_choice(ui) {
                    self.settings.save();
                }
            }
            Item::Zoom => {
                ui.weak(zoom_text());
            }
            Item::Archive => return self.archive_menu(ui),
        }
        true
    }

    /// A command's entry: a tick box for a setting, a button for the rest.
    fn command_item(&mut self, ui: &mut egui::Ui, c: Cmd) -> bool {
        let ctx = ui.ctx().clone();
        let Some(enabled) = c.state(self, &ctx) else { return false };
        let hint = c.hint(self, &ctx);
        let (r, closes) = match c.ticked(self) {
            Some(mut on) => (ui.add_enabled_ui(enabled, |ui| widgets::checkbox(ui, &mut on, c.label())).inner, false),
            None => {
                let mut b = egui::Button::new(c.label());
                if let Some(k) = c.shortcut() {
                    b = b.shortcut_text(platform::keys(k));
                }
                (ui.add_enabled(enabled, b), true)
            }
        };
        let r = match hint {
            Some(h) => r.on_hover_text(h),
            None => r,
        };
        let r = match c.disabled_hint() {
            Some(h) => r.on_disabled_hover_text(h),
            None => r,
        };
        if r.clicked() {
            if closes {
                ui.close_menu();
            }
            self.run_cmd(c, &ctx);
        }
        true
    }

    fn recent_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tr("Open recent"), |ui| {
            let recent = self.settings.recent.clone();
            if recent.is_empty() {
                ui.weak(tr("Nothing yet"));
            }
            for p in recent {
                if ui.add_enabled(crate::vfs::exists(&p), egui::Button::new(recent_label(&p))).on_hover_text(p.display().to_string()).clicked() {
                    ui.close_menu();
                    self.request_open(p);
                }
            }
        });
    }

    /// What Quick restore lists for the open file.
    pub(super) fn restorable(&self) -> Restorable {
        let Some(path) = self.doc.as_ref().map(|d| &d.path) else { return Restorable::default() };
        let bak = Some(crate::backups::with_suffix(path, ".bak")).filter(|b| b.exists());
        let versions = crate::backups::list(path);
        let offered = bak.is_some() || !versions.is_empty() || (!WEB && path.is_file());
        Restorable { offered, bak, versions, folder: crate::backups::folder(path).filter(|d| d.is_dir()) }
    }

    fn quick_restore_menu(&mut self, ui: &mut egui::Ui) {
        let Restorable { offered, bak, versions, folder } = self.restorable();
        ui.add_enabled_ui(offered, |ui| {
            ui.menu_button(tr("Quick restore"), |ui| {
                ui.weak(tr("Automatic backups are taken each time this app saves over the file."));
                ui.weak(trf("Named backups are kept until you delete them. Only the {0} newest automatic ones are kept.", &[&crate::backups::keep()]));
                ui.separator();
                let mut pick = None;
                let mut compare = None;
                let mut unlock = None;
                // Inside a pop-up menu: shrink to the rows, the menu sets the width.
                ScrollArea::vertical().auto_shrink([true, true]).max_height(crate::widgets::list_height(ui, 360.0)).show_locked(ui, |ui| {
                    for (i, v) in versions.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let label = crate::backups::row_label(v, &human_size(v.size as usize));
                            if ui.button(label).on_hover_text(tr("Replaces the current save with this backup. The current save is backed up first, so you can undo it.")).clicked() {
                                pick = Some((v.path.clone(), backup_name(v)));
                            }
                            if crate::widgets::small_button(ui, tr("Compare")).on_hover_text(tr("Shows what differs between this backup and the open save")).clicked() {
                                compare = Some(v.path.clone());
                            }
                            if v.name.is_some() && crate::widgets::small_button(ui, tr("Make automatic")).on_hover_text(tr("Stops keeping this backup for good; it is cleared out in time like the automatic ones")).clicked() {
                                unlock = Some(i);
                            }
                        });
                    }
                });
                if let Some(p) = compare {
                    ui.close_menu();
                    self.compare_with(p);
                }
                if let Some(i) = unlock {
                    self.make_automatic(&versions[i]);
                }
                if let Some(bak) = bak {
                    ui.separator();
                    if ui.button(tr("Original save (.bak)")).on_hover_text(tr(super::dialogs::ORIGINAL_NOTE)).clicked() {
                        pick = Some((bak, tr("the original save").to_string()));
                    }
                }
                if let (Some(dir), Some(label)) = (folder, reveal_text(true)) {
                    ui.separator();
                    if ui.button(label).clicked() {
                        ui.close_menu();
                        platform::reveal(&dir);
                    }
                }
                if let Some((p, what)) = pick {
                    ui.close_menu();
                    self.ask_restore(p, what);
                }
            });
        });
    }

    /// Stops keeping a named backup for good.
    pub(super) fn make_automatic(&mut self, v: &crate::backups::Version) {
        if let Err(e) = crate::backups::unlock(v) {
            self.fail(trf("Couldn't change that backup: {0}", &[&e]));
        }
    }

    /// The file of the open archive that is shown now.
    pub(super) fn archive_current(&self) -> Option<String> {
        self.doc.as_ref().and_then(|d| {
            d.layers.iter().find_map(|l| match l {
                Layer::ZipEntry { name, .. } | Layer::Copeck { name, .. } | Layer::Bnd4 { name, .. } => Some(name.clone()),
                Layer::Packed(p) => p.entry().map(str::to_string),
                Layer::Ps2Card { file, .. } => Some(file.name.clone()),
                Layer::Console(crate::fmt::console_wrap::Wrap::BugFablesXbox { slot, .. }) => Some(format!("Slot {slot}")),
                _ => None,
            })
        })
    }

    /// The files in the open archive, when it holds more than one.
    pub(super) fn archive_files(&self) -> Option<Vec<String>> {
        self.doc.as_ref().map(|d| d.zip_entries.clone()).filter(|e| e.len() > 1)
    }

    pub(super) fn open_archive_file(&mut self, name: String) {
        self.reopen_with(|o| o.zip_entry = Some(name));
    }

    fn archive_menu(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(entries) = self.archive_files() else { return false };
        ui.menu_button(tr("Open another file in this archive"), |ui| {
            let current = self.archive_current();
            for e in entries {
                if ui.selectable_label(current.as_deref() == Some(&e), &e).clicked() {
                    ui.close_menu();
                    self.open_archive_file(e);
                }
            }
        });
        true
    }
}
