//! The panel shown in place of the bytes when a save can't be opened without a file the editor
//! didn't find: the compression library of an installed game, or a file the game keeps beside
//! the save.

use super::*;
use crate::formats::Needs;

impl App {
    pub(super) fn needs_panel(&mut self, ui: &mut egui::Ui) {
        let Some(needs) = self.doc.as_ref().and_then(|d| d.needs) else { return };
        let can_choose = matches!(needs, Needs::File(_)) || crate::oodle::CAN_LOAD;
        let (mut choose, mut anyway) = (false, false);
        ScrollArea::vertical().auto_shrink([false, false]).show_locked(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.08).max(16.0));
                let w = ui.available_width().min(680.0);
                ui.allocate_ui(egui::vec2(w, 0.0), |ui| {
                    theme::card(ui, |ui| {
                        let (title, why, way) = texts(needs);
                        ui.add(egui::Label::new(theme::panel_title(title)).wrap());
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(why).wrap());
                        if let Some(way) = way {
                            ui.add_space(6.0);
                            ui.add(egui::Label::new(way).wrap());
                        }
                        ui.add_space(6.0);
                        ui.weak(tr("The save hasn't been changed."));
                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            if can_choose {
                                let text = widgets::icon_text_colored(ui, self.has_icons, icon::OPEN, tr("Choose the file\u{2026}"), theme::ON_ACCENT);
                                choose = ui.add(egui::Button::new(text).fill(theme::ACCENT)).clicked();
                            }
                            anyway = ui
                                .button(tr("Open in the value editor anyway"))
                                .on_hover_text(tr("Shows the file's bytes as they are. What is packed inside can't be read there."))
                                .clicked();
                        });
                    });
                });
            });
        });
        if choose {
            // The library is somewhere among the installed games; a save's own file is beside it.
            let games = || crate::games::steam_libraries().into_iter().map(|l| l.join("steamapps").join("common")).find(|d| d.is_dir());
            self.ask(Ask::Needed, if matches!(needs, Needs::File(_)) { None } else { games() }, None);
        }
        if anyway {
            if let Some(d) = &mut self.doc {
                d.needs = None;
            }
        }
    }

    /// The file picked in the panel: reads the save again with it.
    pub(super) fn use_needed(&mut self, picked: &Path) {
        if self.dirty || self.saving.is_some() {
            return self.reopen_with(|_| {});
        }
        match self.doc.as_ref().and_then(|d| d.needs) {
            Some(Needs::Library) => match crate::oodle::choose(picked) {
                Ok(()) => {
                    self.reopen_with(|_| {});
                    if self.doc.as_ref().is_some_and(|d| matches!(d.content, Content::Binary(_))) {
                        // An older copy than the save needs: ask again.
                        crate::oodle::drop_choice();
                        self.reopen_with(|_| {});
                        self.fail(tr("That library can't unpack this save. Pick the copy from another game."));
                    } else {
                        crate::oodle::keep(picked);
                    }
                }
                Err(why) => self.fail(why),
            },
            Some(Needs::File(name)) => {
                self.reopen_with(|o| o.key_file = Some(picked.to_path_buf()));
                if let Some(d) = self.doc.as_mut().filter(|d| d.needs.is_some()) {
                    d.opts.key_file = None;
                    self.fail(trf("{0} doesn't open this save. Pick the {1} that was in the same folder as the save.", &[&file_name(picked), &name]));
                }
            }
            Some(Needs::Game(name)) => {
                crate::fmt::ff16::choose(picked);
                self.reopen_with(|_| {});
                if self.doc.as_ref().is_some_and(|d| d.needs.is_some()) {
                    self.fail(trf("{0} doesn't open this save. Pick {1} from the folder of the game that wrote it.", &[&file_name(picked), &name]));
                }
            }
            None => {}
        }
    }
}

/// The title, what is missing, and where the player finds it.
fn texts(needs: Needs) -> (String, String, Option<String>) {
    match needs {
        Needs::Library if crate::oodle::CAN_LOAD => (
            tr("This save needs a file from one of your games").into(),
            tr("The save is packed with a compression library that this program doesn't include, and no copy was found on this computer.").into(),
            Some(trf("Many games install it in their own folder or in one below it. The file is called {0}, and the number in the name can be different. Choose the copy from a game you have installed.", &[&crate::oodle::FILE_NAME])),
        ),
        Needs::Library => (tr("This save needs a file from one of your games").into(), crate::i18n::tr_any(crate::oodle::MISSING).into(), None),
        Needs::Game(name) => (
            tr("This save needs a file from one of your games").into(),
            tr("The save is packed with data that is part of the game, and the game wasn't found on this computer.").into(),
            crate::oodle::CAN_LOAD.then(|| trf("If the game is installed, choose {0} in its folder. The file is only read, never changed.", &[&name])),
        ),
        Needs::File(name) => (
            trf("This save needs {0}", &[&name]),
            trf("The game writes {0} together with this save and can't open one without the other. It isn't beside the save, or it belongs to another one.", &[&name]),
            Some(trf("You find {0} in the folder this save came from. Copy it from there as well, then choose it here.", &[&name])),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::review::tests::Fixture;

    fn palworld() -> Vec<u8> {
        // The size unpacked, the size packed, the packer's mark and data no one can unpack.
        [&64u32.to_le_bytes()[..], &16u32.to_le_bytes(), b"PlM1", &[0x8C; 16]].concat()
    }

    #[test]
    fn a_save_that_needs_a_library_asks_for_it_and_opens_as_bytes_anyway() {
        if crate::oodle::location().is_some() {
            return;
        }
        let f = Fixture::new("needs-library", &palworld());
        let mut app = f.app();
        assert_eq!(app.doc.as_ref().unwrap().needs, Some(Needs::Library));
        assert!(!app.doc_note.is_empty());
        // Another file is turned down, and the panel stays.
        app.use_needed(&f.path.clone());
        assert!(app.banner.is_some() && app.doc.as_ref().unwrap().needs.is_some());
        app.doc.as_mut().unwrap().needs = None;
        assert!(matches!(&app.doc.as_ref().unwrap().content, Content::Binary(b) if *b == palworld()));
    }

    #[test]
    fn every_panel_says_what_and_where() {
        for n in [Needs::Library, Needs::File("mainHeader.dat"), Needs::Game("ffxvi.exe")] {
            let (title, why, way) = texts(n);
            assert!(!title.is_empty() && !why.is_empty());
            assert!(way.is_some_and(|w| w.contains(match n {
                Needs::Library => crate::oodle::FILE_NAME,
                Needs::File(f) | Needs::Game(f) => f,
            })));
        }
    }
}
