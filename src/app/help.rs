//! Preferences, the Help menu and its windows (keyboard shortcuts, licences, About), and
//! "Report a problem", which opens a pre-filled GitHub issue form.

use crate::widgets::{ComboNamed as _, ListBox as _};
use crate::i18n::{tr, tr_any, trf, tx};
use super::{fit, friendly_kind, Ask, App, WEB};
use crate::{platform, theme, widgets};
use eframe::egui::{self, RichText};

pub const SITE: &str = "https://universalsaveeditor.com/";
pub(super) const DISCUSSIONS: &str = "https://github.com/Lucasifium/universal-save-editor/discussions";
pub const REPO: &str = "https://github.com/Lucasifium/universal-save-editor";

pub(super) const EDITOR_WRONG: &str = tx("Something wrong with this editor?");
pub(super) const EDITOR_WRONG_HINT: &str = tx("Opens a form on GitHub with the game's name and the program's version filled in. Nothing about your save or your computer is sent.");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Shortcuts,
    Controller,
    Licences,
    About,
}

const SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl+O", tx("Open a save file")),
    ("Ctrl+S", tx("Save (shows what changed first)")),
    ("Ctrl+W", tx("Close the open save and go back to the start page")),
    ("Ctrl+Z", tx("Undo")),
    ("Ctrl+Y / Ctrl+Shift+Z", tx("Redo")),
    ("Ctrl+F", tx("Find on the open tab")),
    ("Ctrl+K", tx("Search everything: commands, games, recent files and values")),
    ("Ctrl+T", tx("Open another save in a new tab")),
    ("Ctrl+Tab / Ctrl+Shift+Tab", tx("Next / previous tab")),
    ("Ctrl+PageDown / Ctrl+PageUp", tx("Next / previous section of a dedicated editor")),
    ("Ctrl+Plus / Ctrl+Minus", tx("Zoom in / out")),
    ("Ctrl+0", tx("Reset the zoom")),
    ("Enter", tx("Confirm a typed value")),
    ("Esc", tx("Close the dialog on top")),
];

/// What the buttons of a game controller do (see `pad.rs`).
const CONTROLLER: &[(&str, &str)] = &[
    (tx("D-pad or left stick"), tx("Move from control to control")),
    ("A", tx("Press the marked control, or start typing in a box")),
    (tx("D-pad left or right"), tx("Change the number in a box (hold it to go faster)")),
    ("B", tx("Close the menu or dialog on top, then the save")),
    ("X", tx("Find on the open tab")),
    ("Y", tx("Search everything: commands, games, recent files and values")),
    ("R1 / L1", tx("Next / previous section of a dedicated editor")),
    (tx("L2 / R2 or right stick"), tx("Scroll")),
    ("Start", tx("Save (shows what changed first)")),
];

fn os() -> &'static str {
    if WEB {
        "Browser"
    } else if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}

/// Percent-encodes a query value.
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The GitHub form for a problem report, with the version, system and (when a save is open)
/// the kind of save filled in. Nothing about the file itself (its name or folder) goes in it.
pub fn report_url(kind: Option<&str>) -> String {
    let mut u = format!("{REPO}/issues/new?template=save-problem.yml&version={}&platform={}", enc(env!("CARGO_PKG_VERSION")), enc(os()));
    if let Some(k) = kind {
        u.push_str(&format!("&detected={}", enc(k)));
    }
    u
}

/// The same form for something wrong in a game's own editor: only the game and the version are
/// filled in.
pub fn editor_report_url(game: &str) -> String {
    format!("{REPO}/issues/new?template=save-problem.yml&version={}&game={}", enc(env!("CARGO_PKG_VERSION")), enc(game))
}

pub fn request_url() -> String {
    format!("{REPO}/issues/new?template=request-a-game.yml")
}

pub(super) fn open_url(ctx: &egui::Context, url: &str) {
    ctx.open_url(egui::OpenUrl::new_tab(url));
}

impl App {
    /// The themes, in Preferences and the View menu. Returns whether the choice changed (the
    /// theme is applied at once).
    pub(super) fn theme_choice(&mut self, ui: &mut egui::Ui) -> bool {
        use theme::Choice;
        let now = self.settings.theme();
        let mut pick = now;
        for (choice, name, hint) in [
            (Choice::Dark, tr("Dark"), None),
            (Choice::Light, tr("Light"), None),
            (Choice::Contrast, tr("High contrast"), Some(tr("White text on black, with brighter edges around buttons and boxes."))),
            (Choice::System, tr("Same as the system"), Some(tr("Dark or light as your system is set, changing with it."))),
        ] {
            let mut r = ui.radio(now == choice, name);
            if let Some(h) = hint {
                r = r.on_hover_text(h);
            }
            if r.clicked() {
                pick = choice;
            }
        }
        let ctx = ui.ctx().clone();
        self.settings.set_theme(&ctx, pick)
    }

    /// The name of the game whose dedicated editor is open. Where the format belongs to one game,
    /// that is the format's name ("Elden Ring save").
    pub(super) fn editor_name(&self) -> Option<String> {
        let d = self.doc.as_ref()?;
        Some(match d.game?.name() {
            Some(n) => n.to_string(),
            None => {
                let kind = friendly_kind(&d.layers, &d.content);
                kind.strip_suffix(" save").unwrap_or(&kind).to_string()
            }
        })
    }

    /// Opens the report form for the editor on view.
    pub(super) fn report_editor(&self, ctx: &egui::Context) {
        if let Some(game) = self.editor_name() {
            open_url(ctx, &editor_report_url(&game));
        }
    }

    /// The Help menu.
    pub(super) fn help_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tr("Help"), |ui| {
            if ui.button(tr("Keyboard shortcuts")).clicked() {
                ui.close_menu();
                self.help = Some(Window::Shortcuts);
            }
            if super::HAS_PAD && ui.button(tr("Game controller")).clicked() {
                ui.close_menu();
                self.help = Some(Window::Controller);
            }
            if WEB || cfg!(target_os = "android") {
                if ui.button(tr("Supported games (website)")).clicked() {
                    ui.close_menu();
                    open_url(ui.ctx(), SITE);
                }
            } else if ui.button(tr("Supported games\u{2026}")).on_hover_text(tr("Every game in the list, with what can be edited and where its saves are")).clicked() {
                ui.close_menu();
                let mut gp = self.picker();
                gp.only_found = Some(false);
                self.game_picker = Some(gp);
            }
            if ui.button(tr("Website")).on_hover_text(SITE).clicked() {
                ui.close_menu();
                open_url(ui.ctx(), SITE);
            }
            ui.separator();
            if ui.button(tr("Report a problem\u{2026}")).on_hover_text(tr("Opens a form on GitHub. The version and system are filled in; your save is not sent.")).clicked() {
                ui.close_menu();
                let kind = self.doc.as_ref().map(|d| friendly_kind(&d.layers, &d.content));
                open_url(ui.ctx(), &report_url(kind.as_deref()));
            }
            if self.doc.as_ref().is_some_and(|d| d.game.is_some()) && ui.button(tr(EDITOR_WRONG)).on_hover_text(tr(EDITOR_WRONG_HINT)).clicked() {
                ui.close_menu();
                self.report_editor(ui.ctx());
            }
            if ui.button(tr("Request a game\u{2026}")).on_hover_text(tr("Opens a form on GitHub")).clicked() {
                ui.close_menu();
                open_url(ui.ctx(), &request_url());
            }
            if ui.button(tr("Questions and ideas\u{2026}")).on_hover_text(tr("Opens the discussions on GitHub, to ask a question or suggest an idea")).clicked() {
                ui.close_menu();
                open_url(ui.ctx(), DISCUSSIONS);
            }
            if crate::update::AVAILABLE {
                ui.separator();
                if ui.add_enabled(self.update_rx.is_none(), egui::Button::new(tr("Check for a new version"))).on_hover_text(tr("Asks GitHub once for the newest release. Nothing else is sent.")).clicked() {
                    ui.close_menu();
                    self.start_update_check(true);
                }
            }
            ui.separator();
            if ui.button(tr("Licences and credits")).clicked() {
                ui.close_menu();
                self.help = Some(Window::Licences);
            }
            if ui.button(trf("About {0}", &[&platform::DISPLAY_NAME])).clicked() {
                ui.close_menu();
                self.help = Some(Window::About);
            }
        });
    }

    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        let Some(which) = self.help else { return };
        let mut open = true;
        let title = match which {
            Window::Shortcuts => tr("Keyboard shortcuts").to_string(),
            Window::Controller => tr("Game controller").to_string(),
            Window::Licences => tr("Licences and credits").to_string(),
            Window::About => trf("About {0}", &[&platform::DISPLAY_NAME]),
        };
        let shown = egui::Window::new(super::modal::fitted_title(ctx, &title))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .max_width(fit(ctx, 460.0))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| match which {
                // Two columns don't fit on a phone: what the keys do goes under them.
                Window::Shortcuts if ctx.screen_rect().width() < 520.0 => {
                    let room = (ctx.screen_rect().height() - 140.0).max(160.0);
                    egui::ScrollArea::vertical().show_list_fit(ui, "shortcuts", room, |ui| {
                        for (keys, what) in SHORTCUTS {
                            ui.label(RichText::new(crate::platform::keys(keys)).strong());
                            ui.label(tr_any(what));
                            ui.add_space(4.0);
                        }
                    });
                }
                Window::Shortcuts => {
                    egui::Grid::new("shortcuts").num_columns(2).spacing([24.0, 6.0]).striped(true).show(ui, |ui| {
                        for (keys, what) in SHORTCUTS {
                            ui.label(RichText::new(crate::platform::keys(keys)).strong());
                            ui.label(tr_any(what));
                            ui.end_row();
                        }
                    });
                    if !cfg!(target_os = "macos") {
                        ui.add_space(4.0);
                        ui.weak(tr("On a Mac, use Cmd instead of Ctrl."));
                    }
                }
                Window::Controller => {
                    egui::Grid::new("controller").num_columns(2).spacing([24.0, 6.0]).striped(true).show(ui, |ui| {
                        for (buttons, what) in CONTROLLER {
                            ui.label(RichText::new(tr_any(buttons)).strong());
                            ui.label(tr_any(what));
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(tr("On a PlayStation controller, A is Cross, B is Circle, X is Square and Y is Triangle."));
                    ui.add_space(4.0);
                    ui.label(tr("On a Steam Deck, add the program to Steam, start it in Gaming Mode and choose the Gamepad controller layout. Steam + X opens the on-screen keyboard."));
                }
                Window::Licences => {
                    ui.label(trf("{0} is free software under the GNU General Public License, version 3.", &[&platform::DISPLAY_NAME]));
                    ui.add_space(4.0);
                    ui.label(tr("It builds on save-format research, tables and code from many other projects, each listed with its author and licence in the third-party notices."));
                    ui.add_space(6.0);
                    crate::touch::hyperlink_to(ui, tr("GNU General Public License v3"), format!("{REPO}/blob/main/LICENSE"));
                    crate::touch::hyperlink_to(ui, tr("Third-party notices"), format!("{REPO}/blob/main/THIRD_PARTY_NOTICES.md"));
                    ui.add_space(6.0);
                    ui.weak(tr("The interface uses egui and eframe (MIT or Apache-2.0)."));
                }
                Window::About => {
                    ui.label(crate::theme::panel_title(platform::DISPLAY_NAME));
                    ui.label(trf("Version {0} \u{00B7} {1}", &[&env!("CARGO_PKG_VERSION"), &os()]));
                    ui.add_space(4.0);
                    ui.label(tr("Edit game saves safely. Everything stays on your device: nothing is uploaded, and every save is backed up before it is written."));
                    ui.add_space(6.0);
                    ui.label(tr("This program is free. If someone charged you for it, you paid for something that costs nothing. The official downloads are on the website and the GitHub page below."));
                    ui.add_space(6.0);
                    crate::touch::hyperlink_to(ui, tr("Website"), SITE);
                    crate::touch::hyperlink_to(ui, tr("Source code and releases"), REPO);
                    if let Some(d) = platform::portable_dir() {
                        ui.add_space(6.0);
                        ui.weak(trf("Portable mode: settings, templates and presets are kept in {0}", &[&d.display()]));
                    }
                    if WEB {
                        ui.add_space(6.0);
                        ui.weak(tr("In the browser, Japanese, Chinese and Korean names may show as boxes. The downloadable app uses your computer's fonts for them."));
                    }
                }
            });
        super::modal::close_corner(ctx, &shown, &mut open);
        if !open {
            self.help = None;
        }
    }

    /// Edit › Preferences: theme, zoom, review before saving, backups.
    pub(super) fn prefs_window(&mut self, ctx: &egui::Context) {
        if !self.prefs_open {
            return;
        }
        let mut open = true;
        let mut changed = false;
        let mut pick_dir = false;
        let mut open_space = false;
        let mut open_colors = false;
        let opened = crate::widgets::just_opened(ctx, "preferences");
        let shown = egui::Window::new(super::modal::fitted_title(ctx, tr("Preferences")))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .max_width(fit(ctx, 480.0))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                // The window takes the height of its settings. In a short program window they
                // scroll, so the title bar and close button stay on screen. A scroll area of
                // the window's own would stretch to the full height even when empty.
                let room = (ui.ctx().screen_rect().height() - 110.0 - 2.0 * self.pad.legend_height()).max(200.0);
                let out_area = egui::ScrollArea::vertical().auto_shrink([true, true]).max_height(room).min_scrolled_height(room).show(ui, |ui| {
                    ui.label(RichText::new(tr("Look")).strong());
                    ui.horizontal(|ui| {
                        ui.label(tr("Language:"));
                        let auto = tr("Same as the system");
                        let shown = match &self.settings.language {
                            None => auto.to_string(),
                            Some(c) => crate::i18n::LANGS.iter().find(|l| &l.code == c).map_or(c.clone(), |l| l.name.to_string()),
                        };
                        let combo = egui::ComboBox::from_id_salt("language").selected_text(shown).show_named(ui, tr("Language"), |ui| {
                            let mut pick: Option<Option<String>> = None;
                            if ui.selectable_label(self.settings.language.is_none(), auto).clicked() {
                                pick = Some(None);
                            }
                            let cjk = theme::cjk_available();
                            for l in crate::i18n::LANGS.iter().filter(|l| cjk || !l.cjk) {
                                if ui.selectable_label(self.settings.language.as_deref() == Some(l.code), l.name).clicked() {
                                    pick = Some(Some(l.code.to_string()));
                                }
                            }
                            if let Some(p) = pick {
                                self.settings.language = p;
                                crate::i18n::set(self.settings.language.as_deref());
                                self.need_cjk |= crate::i18n::current().cjk;
                                changed = true;
                            }
                        });
                        if opened {
                            combo.response.request_focus();
                        }
                    })
                    .response
                    .on_hover_text(tr("Menus, buttons and messages. Value names stay as the game has them."));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Theme:"));
                        changed |= self.theme_choice(ui);
                    });
                    if ui.button(tr("Colours\u{2026}")).clicked() {
                        open_colors = true;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Zoom:"));
                        let mut z = ui.ctx().zoom_factor();
                        let slider = ui.add(egui::Slider::new(&mut z, 0.5..=3.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)));
                        crate::gamepad::mark(slider.id, crate::gamepad::Kind::Slider);
                        if crate::widgets::named(slider, egui::WidgetType::Slider, tr("Zoom:").trim_end_matches([':', '：'])).changed() {
                            ui.ctx().set_zoom_factor(z);
                        }
                        if crate::widgets::small_button(ui, tr("Reset")).clicked() {
                            ui.ctx().set_zoom_factor(1.0);
                        }
                    });
                    changed |= crate::widgets::checkbox(ui, &mut self.settings.show_advanced, tr("Show rarely needed values")).changed();
                    changed |= crate::widgets::checkbox(ui, &mut self.settings.show_raw_keys, tr("Show raw key names")).changed();
                    changed |= crate::widgets::checkbox(ui, &mut self.settings.hex_guide, tr("Show the find-a-value guide in the hex view")).changed();
                    ui.separator();
                    ui.label(RichText::new(tr("Saving")).strong());
                    changed |= crate::widgets::checkbox(ui, &mut self.settings.confirm_save, tr("Review changes before saving"))
                        .on_hover_text(tr("Show the list of changes, and warn when the game is running, before writing the save"))
                        .changed();
                    if crate::update::AVAILABLE {
                        ui.separator();
                        ui.label(RichText::new(tr("Updates")).strong());
                        if crate::widgets::checkbox(ui, &mut self.settings.check_updates, tr("Tell me when a new version is out"))
                            .on_hover_text(tr("When the program starts, asks GitHub for the newest release. Nothing else is sent. Turn it off and the program stays fully offline."))
                            .changed()
                        {
                            // Choosing here answers the question on the start page too.
                            self.settings.update_question_answered = true;
                            changed = true;
                        }
                    }
                    if !WEB && !cfg!(target_os = "android") {
                        ui.separator();
                        ui.label(RichText::new(tr("Finding saves")).strong());
                        if crate::widgets::checkbox(ui, &mut self.settings.search_removable, tr("Also search removable and network drives"))
                            .on_hover_text(tr("Saves are always looked for on every fixed drive. USB sticks and network drives are skipped unless this is on, because they can be slow. Use Search again after changing it."))
                            .changed()
                        {
                            crate::drives::set_include_removable(self.settings.search_removable);
                            changed = true;
                        }
                    }
                    if cfg!(windows) && !WEB {
                        ui.separator();
                        ui.label(RichText::new(tr("Opening saves")).strong());
                        let r = crate::widgets::checkbox(ui, &mut self.settings.open_with, tr("List this program under \u{201C}Open with\u{201D} for some save file types"))
                            .on_hover_text(tr("Adds the program to Explorer's Open with list for file types that belong to one game family (.sl2, .rpgsave, .rmmzsave, .rxdata, .lsv, .ess, .fos, .d2s, .es3, .sii), for your account only. It never becomes the default program, and turning this off removes it again."));
                        if r.changed() {
                            let result = if self.settings.open_with { crate::openwith::register() } else { crate::openwith::unregister() };
                            match result {
                                Ok(()) => changed = true,
                                Err(e) => {
                                    self.settings.open_with = !self.settings.open_with;
                                    self.fail(trf("Couldn't change the Open with list: {0}", &[&e]));
                                }
                            }
                        }
                    }
                    if !WEB {
                        ui.separator();
                        ui.label(RichText::new(tr("Backups")).strong());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(tr("Automatic backups to keep per save:"));
                            let mut n = self.settings.backup_keep;
                            let keep = crate::widgets::drag(ui, egui::DragValue::new(&mut n).range(crate::backups::KEEP_MIN..=crate::backups::KEEP_MAX));
                            if crate::widgets::named(keep, egui::WidgetType::DragValue, tr("Automatic backups to keep per save:").trim_end_matches([':', '：'])).changed() {
                                self.settings.backup_keep = n;
                                crate::backups::set_keep(n);
                                changed = true;
                            }
                        });
                        ui.weak(tr("A backup is taken every time this app writes a save. Named backups are always kept."));
                        ui.add_space(4.0);
                        let folder = match &self.settings.backup_dir {
                            Some(d) => d.display().to_string(),
                            None => trf("Next to each save, in a \u{201C}{0}\u{201D} folder", &[&crate::backups::BESIDE]),
                        };
                        widgets::label_text(ui, tr("Backups go:"), &folder, true);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr("Choose a folder\u{2026}")).clicked() {
                                pick_dir = true;
                            }
                            if self.settings.backup_dir.is_some() && ui.button(tr("Back to the default")).clicked() {
                                self.settings.set_backup_dir(None);
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(tr("Limit all backups to"));
                            let shown = |gb: u64| if gb == 0 { tr("No limit").to_string() } else { trf("{0} GB", &[&gb]) };
                            widgets::wrap_combo(ui, &shown(self.settings.backup_cap_gb));
                            egui::ComboBox::from_id_salt("prefs_backup_cap").selected_text(shown(self.settings.backup_cap_gb)).show_named(ui, tr("Limit all backups to"), |ui| {
                                for gb in crate::backups::space::CAP_CHOICES_GB {
                                    if ui.selectable_label(self.settings.backup_cap_gb == gb, shown(gb)).clicked() {
                                        self.settings.backup_cap_gb = gb;
                                        crate::backups::space::set_cap(gb.saturating_mul(crate::backups::space::GB));
                                        changed = true;
                                    }
                                }
                            });
                        });
                        ui.weak(tr("When a new backup passes the limit, the oldest automatic backups of any save are deleted first."));
                        if ui.button(tr("Backup space\u{2026}")).on_hover_text(tr("How much room all backups take, and ways to free some")).clicked() {
                            open_space = true;
                        }
                    }
                });
                crate::gamepad::mark_area(ui, &out_area);
            });
        if changed {
            self.settings.save();
        }
        super::modal::close_corner(ctx, &shown, &mut open);
        if !open {
            self.prefs_open = false;
        }
        if pick_dir {
            self.ask(Ask::BackupDir, self.settings.backup_dir.clone(), None);
        }
        if open_colors {
            self.prefs_open = false;
            self.colors_open = true;
        }
        if open_space {
            self.open_backup_space();
        }
    }

}

#[cfg(test)]
mod tests {
    #[test]
    fn report_link_has_no_file_details() {
        let u = super::report_url(Some("Diablo II character"));
        assert!(u.starts_with("https://github.com/Lucasifium/universal-save-editor/issues/new?template=save-problem.yml"));
        assert!(u.contains("&detected=Diablo%20II%20character"));
        // GitHub treats a `format` query parameter as the response format and answers 406.
        assert!(!u.contains("format="));
        assert!(u.contains(&format!("version={}", env!("CARGO_PKG_VERSION"))));
    }

    #[test]
    fn the_editor_report_names_only_the_game_and_the_version() {
        let u = super::editor_report_url("Baldur's Gate 3");
        let query = u.split_once('?').unwrap().1;
        assert_eq!(query, format!("template=save-problem.yml&version={}&game=Baldur%27s%20Gate%203", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn issue_templates_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/ISSUE_TEMPLATE");
        for f in ["save-problem.yml", "request-a-game.yml"] {
            let t = std::fs::read_to_string(root.join(f)).unwrap_or_default();
            assert!(t.contains("name:"), "{f}");
        }
        // The fields the app fills in must exist in the form.
        let t = std::fs::read_to_string(root.join("save-problem.yml")).unwrap();
        for id in ["id: version", "id: platform", "id: detected", "id: game"] {
            assert!(t.contains(id), "{id}");
        }
    }
}
