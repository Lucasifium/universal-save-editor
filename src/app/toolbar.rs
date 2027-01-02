//! The toolbar, the file note bar, the file chips and the status bar.

use super::*;

impl App {
    pub(super) fn chip(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
        // A frame doesn't wrap on its own: start a new line when the chip won't fit.
        if ui.layout().main_wrap && Self::chip_width(ui, text) > ui.available_size_before_wrap().x {
            ui.end_row();
        }
        egui::Frame::none()
            .fill(color.gamma_multiply(0.18))
            .inner_margin(egui::Margin::symmetric(8.0, 2.0))
            .show(ui, |ui| ui.add(egui::Label::new(RichText::new(text).color(theme::fg(ui, color)).size(crate::theme::size::CAPTION)).extend()))
            .response
    }

    /// How wide `chip` comes out.
    pub(super) fn chip_width(ui: &egui::Ui, text: &str) -> f32 {
        ui.fonts(|f| f.layout_no_wrap(text.to_string(), crate::theme::font(crate::theme::size::CAPTION), Color32::WHITE).size().x) + 16.0
    }

    pub(super) fn note_hidden(&self) -> bool {
        self.settings.hidden_notes.contains(&Settings::note_key(&self.doc_note))
    }

    /// The note about the opened file, on one line with More to read it all. Dismissing it
    /// hides it for every file with the same note, until View \u{203A} Show the note about this file.
    pub(super) fn note_bar(&mut self, ui: &mut egui::Ui) {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let width = |ui: &egui::Ui, t: &str| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x);
        let pad = 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
        let dismiss_w = width(ui, tr("Dismiss")) + pad;
        let more_w = width(ui, tr("More")).max(width(ui, tr("Less"))) + pad;
        let note = crate::platform::keys(crate::i18n::tr_any(&self.doc_note));
        // The strip stays one line: a note that doesn't fit on it is cut short, with More.
        let fits = width(ui, &note) <= ui.available_width() - dismiss_w - 8.0;
        let (mut dismiss, mut toggle) = (false, false);
        // One line: the text sits level with the buttons. Opened over several lines, the
        // buttons stay at the top beside its first line.
        let one_line = fits || !self.note_open;
        let layout = egui::Layout::left_to_right(if one_line { egui::Align::Center } else { egui::Align::Min });
        let height = ui.spacing().interact_size.y.max(crate::touch::target());
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), layout, |ui| {
            let text_w = (ui.available_width() - dismiss_w - if fits { 0.0 } else { more_w } - 4.0).max(80.0);
            // On one line the text gets the whole height of the row to sit in the middle of.
            ui.allocate_ui(egui::vec2(text_w, if one_line { height } else { 0.0 }), |ui| {
                ui.set_width(text_w);
                if !one_line {
                    ui.add_space(3.0);
                }
                let text = RichText::new(&note).color(ui.visuals().weak_text_color());
                if fits || self.note_open {
                    ui.add(egui::Label::new(text).wrap());
                } else {
                    ui.add(egui::Label::new(text).truncate());
                }
            });
            if !fits && crate::widgets::small_button(ui, if self.note_open { tr("Less") } else { tr("More") }).clicked() {
                toggle = true;
            }
            if crate::widgets::small_button(ui, tr("Dismiss")).on_hover_text(tr("Hide this note for every file like this one. View \u{203A} Show the note about this file brings it back.")).clicked() {
                dismiss = true;
            }
        });
        if toggle {
            self.note_open = !self.note_open;
        }
        if dismiss {
            self.settings.hidden_notes.push(Settings::note_key(&self.doc_note));
            self.settings.save();
        }
    }

    /// "Save", or "Save (3)" with the number of unsaved changes.
    pub(super) fn save_label(&self) -> String {
        let n = self.change_count();
        if self.dirty && n > 0 {
            trf("Save ({0})", &[&n])
        } else {
            tr("Save").to_string()
        }
    }

    pub(super) fn save_button(&mut self, ui: &mut egui::Ui) {
        let label = self.save_label();
        let save_btn = if self.dirty {
            egui::Button::new(widgets::icon_text_colored(ui, icon::SAVE, &label, theme::on_accent())).fill(theme::accent())
        } else {
            egui::Button::new(widgets::icon_text(ui, icon::SAVE, &label))
        };
        // As wide as "Save (999)", so the buttons after it don't move as the count changes.
        let b = widgets::button_if(ui, self.dirty, save_btn.min_size(egui::vec2(count_width(ui, tr("Save")), 0.0)));
        if widgets::named(b, egui::WidgetType::Button, &label).on_hover_text(crate::platform::keys(tr("Save changes to the file (Ctrl+S)"))).clicked() {
            self.save_clicked();
        }
    }

    /// Opens the Save manager window for the open save.
    pub(super) fn open_save_manager(&mut self) {
        self.manager = self.doc.as_ref().map(|d| (d.path.clone(), String::new(), None));
    }

    /// "Changes (3)"; `short` leaves the word to the tooltip and shows the icon and the number.
    fn changes_toggle(&mut self, ui: &mut egui::Ui, short: bool) {
        // The selected colours: white on the light theme's pale selection could not be read.
        let on = self.changes_shown();
        let color = if on { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
        let n = self.change_count();
        let some = self.dirty && n > 0;
        let label = if some { trf("Changes ({0})", &[&n]) } else { tr("Changes").to_string() };
        let (shown, width) = match (short, some) {
            (false, _) => (label.clone(), count_width(ui, tr("Changes"))),
            (true, true) => (n.to_string(), button_width(ui, icon::HISTORY, "999")),
            (true, false) => (String::new(), button_width(ui, icon::HISTORY, "999")),
        };
        // A framed button like its neighbours, so it reads as something to press.
        let text = widgets::icon_text_colored(ui, icon::HISTORY, &shown, color);
        // A selected button is drawn square unless told otherwise: keep its neighbours' corners.
        let rounding = ui.visuals().widgets.inactive.rounding;
        let r = ui.add(egui::Button::new(text).selected(on).rounding(rounding).min_size(egui::vec2(width, 0.0)));
        if r.clicked() {
            self.set_changes_shown(!on);
        }
        // Its text starts with an icon glyph: the screen reader gets the words and the on/off state.
        let (on, enabled) = (self.changes_shown(), r.enabled());
        r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, on, &label));
        let hint = tr("List everything you've changed since the last save");
        r.on_hover_text(if short { format!("{}\n{hint}", tr("Changes")) } else { hint.to_string() });
    }

    fn undo_button(&mut self, ui: &mut egui::Ui, undo: bool, words: bool) {
        let (glyph, name, keys) = if undo { (icon::UNDO, tr("Undo"), tr("Ctrl+Z")) } else { (icon::REDO, tr("Redo"), tr("Ctrl+Y")) };
        let can = if undo { !self.undo.is_empty() } else { !self.redo.is_empty() };
        let b = widgets::button_if(ui, can, egui::Button::new(widgets::icon_text(ui, glyph, if words { name } else { "" })));
        let keys = crate::platform::keys(keys);
        if widgets::named(b, egui::WidgetType::Button, name).on_hover_text(if words { keys.to_string() } else { format!("{name} ({keys})") }).clicked() {
            self.undo_redo(undo);
        }
    }

    /// The toolbar: one line at every width. What doesn't fit gives way in steps (see
    /// [`Fold`]), and a long file name is cut in the middle.
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        if narrow(ui) {
            return self.phone_toolbar(ui);
        }
        if crate::touch::on() {
            // A button with only an icon is wide enough for a finger.
            ui.spacing_mut().button_padding.x = 18.0;
        }
        ui.add_space(4.0);
        let chips = self.chips(ui.ctx());
        let (format, mut warnings): (Vec<Chip>, Vec<Chip>) = chips.into_iter().partition(|c| c.does == ChipDoes::OpenAs);
        let gap = ui.spacing().item_spacing.x;
        let full = ui.available_width();
        let width = |ui: &egui::Ui, l: &[Chip]| l.iter().map(|c| Self::chip_width(ui, &c.text) + gap).sum::<f32>();
        let (format_w, mut warnings_w) = (width(ui, &format), width(ui, &warnings));
        let name = self.doc.as_ref().map(|d| file_name(&d.path));
        let name_w = name.as_ref().map_or(0.0, |n| name_width(ui, n).min(NAME_MIN) + gap);

        let first = if full < FOLD_W { Fold::Save } else { Fold::None };
        // Warnings that don't fit beside the name get a line of their own.
        let room = full - self.buttons_width(ui, first) - name_w - format_w;
        // Good news is not worth one: it goes in the tooltip of the file's name.
        let good = if warnings_w > room { take_good(&mut warnings) } else { String::new() };
        warnings_w = width(ui, &warnings);
        let own_line = warnings_w > room;
        let rest = name_w + format_w + if own_line { 0.0 } else { warnings_w };
        let fold = Fold::ALL.into_iter().filter(|f| *f >= first).find(|f| self.buttons_width(ui, *f) + rest <= full).unwrap_or(Fold::Words);
        let buttons = self.buttons_width(ui, fold);
        // The narrowest windows in the longest languages: the format is under File › Open as too.
        let format = if buttons + rest <= full { format } else { vec![] };
        let beside = width(ui, &format) + if own_line { 0.0 } else { warnings_w };

        ui.horizontal(|ui| {
            self.toolbar_buttons(ui, fold);
            if let Some(d) = &self.doc {
                let room = full - buttons - beside - gap;
                name_label(ui, &d.path, room, &good);
            }
            self.draw_chips(ui, &format);
            if !own_line {
                self.draw_chips(ui, &warnings);
            }
        });
        if own_line && !warnings.is_empty() {
            ui.horizontal_wrapped(|ui| self.draw_chips(ui, &warnings));
        }
        ui.add_space(2.0);
    }

    /// Whether the toolbar has a "Find saves" button (there are no folders to search on a phone
    /// or in the browser).
    const FINDS: bool = !cfg!(target_os = "android") && !WEB;

    fn toolbar_buttons(&mut self, ui: &mut egui::Ui, fold: Fold) {
        // These buttons start with an icon glyph: `named` keeps it out of what a screen reader says.
        let b = ui.button(widgets::icon_text(ui, icon::OPEN, if fold < Fold::Words { tr("Open") } else { "" }));
        if widgets::named(b, egui::WidgetType::Button, tr("Open")).on_hover_text(crate::platform::keys(tr("Open a save file (Ctrl+O)"))).clicked() {
            self.ask(Ask::Open, None, None);
        }
        let find_hint = tr("Pick a game from the list to see the saves it has on this computer");
        if Self::FINDS && fold < Fold::Find && ui.button(tr("Find saves")).on_hover_text(find_hint).clicked() {
            self.game_picker = Some(self.picker());
        }
        self.save_button(ui);
        // The list of what Save will write sits next to it.
        if self.doc.is_some() {
            self.changes_toggle(ui, fold == Fold::Words);
        }
        if fold == Fold::None {
            ui.separator();
        }
        self.undo_button(ui, true, fold < Fold::Undo);
        self.undo_button(ui, false, fold < Fold::Undo);
        let close_hint = crate::platform::keys(tr("Close this save and go back to the start page (Ctrl+W)"));
        let manager_hint = tr("All backups of this save in one window: restore, compare, delete, name. Restoring backs up the current save first.");
        if fold == Fold::None {
            if self.doc.is_some() {
                ui.separator();
                if ui.button(tr("Close save")).on_hover_text(close_hint).clicked() {
                    self.close_clicked();
                }
                if !WEB && ui.button(tr("Save manager")).on_hover_text(manager_hint).clicked() {
                    self.open_save_manager();
                }
                ui.separator();
            }
            return;
        }
        if !self.has_more_menu(fold) {
            return;
        }
        let m = ui
            .menu_button(widgets::icon_text(ui, icon::MORE, ""), |ui| {
                if Self::FINDS && fold >= Fold::Find && ui.button(tr("Find saves")).on_hover_text(find_hint).clicked() {
                    ui.close_menu();
                    self.game_picker = Some(self.picker());
                }
                if self.doc.is_some() {
                    if !WEB && ui.button(tr("Save manager")).on_hover_text(manager_hint).clicked() {
                        ui.close_menu();
                        self.open_save_manager();
                    }
                    if ui.add(egui::Button::new(tr("Close save")).shortcut_text(crate::platform::keys("Ctrl+W"))).on_hover_text(close_hint).clicked() {
                        ui.close_menu();
                        self.close_clicked();
                    }
                }
            })
            .response;
        widgets::named(m, egui::WidgetType::Button, tr("More buttons")).on_hover_text(tr("More buttons"));
    }

    fn has_more_menu(&self, fold: Fold) -> bool {
        fold > Fold::None && (self.doc.is_some() || (Self::FINDS && fold >= Fold::Find))
    }

    /// The room `toolbar_buttons` takes, with the gap after it.
    fn buttons_width(&self, ui: &egui::Ui, fold: Fold) -> f32 {
        let gap = ui.spacing().item_spacing.x;
        let open = self.doc.is_some();
        let words = |t: &'static str, shown: bool| if shown { t } else { "" };
        let mut all = vec![button_width(ui, icon::OPEN, words(tr("Open"), fold < Fold::Words)), count_width(ui, tr("Save"))];
        if Self::FINDS && fold < Fold::Find {
            all.push(button_width(ui, "", tr("Find saves")));
        }
        if open {
            all.push(if fold == Fold::Words { button_width(ui, icon::HISTORY, "999") } else { count_width(ui, tr("Changes")) });
        }
        all.push(button_width(ui, icon::UNDO, words(tr("Undo"), fold < Fold::Undo)));
        all.push(button_width(ui, icon::REDO, words(tr("Redo"), fold < Fold::Undo)));
        // The lines between groups (a separator is 6 wide).
        if fold == Fold::None {
            all.push(6.0);
            if open {
                all.extend([6.0, 6.0, button_width(ui, "", tr("Close save"))]);
                if !WEB {
                    all.push(button_width(ui, "", tr("Save manager")));
                }
            }
        }
        if self.has_more_menu(fold) {
            all.push(button_width(ui, icon::MORE, ""));
        }
        all.iter().map(|w| w + gap).sum()
    }

    /// The phone's toolbar: one line with the menus, the file name, Undo and Save.
    pub(super) fn phone_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        // Warnings about the file (game running, signed save, names not found) go on their own line.
        let mut warnings: Vec<Chip> = self.chips(ui.ctx()).into_iter().filter(|c| c.does != ChipDoes::OpenAs).collect();
        let good = take_good(&mut warnings);
        ui.horizontal(|ui| {
            // Finger-sized buttons.
            ui.spacing_mut().button_padding = egui::vec2(12.0, 7.0);
            let least = egui::Vec2::splat(if crate::touch::on() { 48.0 } else { 0.0 });
            let menu = egui::Button::new(RichText::new(icon::MENU).family(theme::icons_family()).size(20.0)).min_size(least);
            let m = egui::menu::menu_custom_button(ui, menu, |ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 8.0);
                self.menus(ui);
            })
            .response;
            self.point_at(ui, m.rect, 3);
            widgets::named(m, egui::WidgetType::Button, tr("Menu")).on_hover_text(tr("Menu"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.save_button(ui);
                // On the narrowest touch screens it would leave no room for the file's name; the
                // File menu has it too.
                let roomy = !crate::touch::on() || ui.ctx().screen_rect().width() >= 400.0;
                if self.doc.is_some() && roomy && widgets::symbol_button(ui, "\u{00D7}", tr("Close save"), &crate::platform::keys(tr("Close this save and go back to the start page (Ctrl+W)"))).clicked() {
                    self.close_clicked();
                }
                let b = widgets::button_if(ui, !self.undo.is_empty(), egui::Button::new(RichText::new(icon::UNDO).family(theme::icons_family()).size(17.0)).min_size(least));
                if widgets::named(b, egui::WidgetType::Button, tr("Undo")).on_hover_text(tr("Undo")).clicked() {
                    self.undo_redo(true);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| match &self.doc {
                    Some(d) => name_label(ui, &d.path, ui.available_width(), &good),
                    None => {
                        ui.add(egui::Label::new(RichText::new(platform::DISPLAY_NAME).family(theme::semibold_family()).size(crate::theme::size::BODY)).truncate());
                    }
                });
            });
        });
        if !warnings.is_empty() {
            ui.horizontal_wrapped(|ui| self.draw_chips(ui, &warnings));
        }
        ui.add_space(2.0);
    }

    fn draw_chips(&mut self, ui: &mut egui::Ui, chips: &[Chip]) {
        for c in chips {
            let r = Self::chip(ui, &c.text, c.color);
            if c.does == ChipDoes::Nothing {
                r.on_hover_text(&c.hover);
                continue;
            }
            let r = widgets::named(r.interact(egui::Sense::click()), egui::WidgetType::Button, &c.text).on_hover_text(&c.hover);
            if c.does == ChipDoes::OpenAs {
                if let Some(w) = self.open_as_popup(ui, &r) {
                    self.open_as(w);
                }
            } else if r.clicked() {
                self.locate_data_dir();
            }
        }
    }

    /// The chips after the file name: its format first, then any warnings.
    fn chips(&self, ctx: &egui::Context) -> Vec<Chip> {
        let Some(doc) = &self.doc else { return vec![] };
        let mut out = vec![];
        let mut add = |text: String, color: Color32, hover: String, does: ChipDoes| out.push(Chip { text, color, hover, does });
        let kind = friendly_kind(&doc.layers, &doc.content);
        let described = formats::describe(&doc.layers, &doc.content);
        // A game screen was found for a generic format (JSON, XML...): name the game on the chip.
        // Formats shared by several games name the one in this save (Half-Life: Source,
        // Black Mesa, Metro, the older LEGO games, Like a Dragon).
        let in_save = match &doc.content {
            Content::Tree(t) => ["/Save/Game", "/Game", "/base/m_title"].iter().find_map(|p| t.view.pointer(p).and_then(|v| v.as_str()).filter(|g| !g.is_empty()).map(str::to_string)),
            _ => None,
        };
        // No game screen: the catalog game whose save folder and file name this is.
        let by_path = || if doc.game.is_none() { crate::game_match::name_for(ctx, &doc.path).map(str::to_string) } else { None };
        let named = in_save.or_else(|| doc.game.and_then(|g| g.name()).map(str::to_string)).or_else(by_path).filter(|n| !kind.contains(n.as_str()) && n != "Source engine game");
        let chip_text = match &named {
            Some(n) => trf("{0} save", &[&n]),
            None => kind_label(&kind),
        };
        let hover = if named.is_some() { trf("Detected format: {0} ({1})", &[&kind, &described]) } else { trf("Detected format: {0}", &[&described]) };
        let (chip_text, color) = match open_as::chosen_label(doc.opts.read_as) {
            Some(l) => (l.to_string(), theme::WARN),
            None => (chip_text, theme::accent()),
        };
        add(chip_text, color, format!("{hover}\n{}", tr("Click to open it another way (Open as).")), ChipDoes::OpenAs);
        if doc.layers.iter().any(|l| matches!(l, Layer::RenpyZip { signed: true, .. } | Layer::RenpyPersistent { signed: true })) {
            if crate::renpy_sign::can_sign() {
                add(tr("Signed, will be re-signed").into(), theme::OK, tr("Ren'Py 8.1+ signs its saves. Your Ren'Py key was found on this PC, so edited saves are re-signed and load normally.").into(), ChipDoes::Nothing);
            } else {
                add(tr("Signed save").into(), theme::WARN, tr("Ren'Py 8.1+ signs its saves, but your Ren'Py key (%APPDATA%\\RenPy\\tokens) wasn't found. The old signature will be removed, and the game will ask once whether to load the save: choose Yes.").into(), ChipDoes::Nothing);
            }
        }
        if let Some(game) = &self.running {
            add(trf("{0} is running", &[game]), theme::WARN, tr("The game was running when this file was opened. Quit it before saving, or it may overwrite your changes.").into(), ChipDoes::Nothing);
        }
        if let Some(c) = crate::cloud::service_for(&doc.path) {
            let hover = trf("This save is in a folder that {0} syncs. Quit the game before saving, and if {0} asks which copy to keep afterwards, choose the local one.", &[&c]);
            add(trf("Cloud sync: {0}", &[&c]), theme::accent(), hover, ChipDoes::Nothing);
        }
        if names::rpgmaker_root(&doc.content).is_some() {
            match &doc.names.source {
                Some(dir) => add(tr("Names from game data").into(), theme::OK, dir.display().to_string(), ChipDoes::Nothing),
                None => add(tr("Game data not found. Click to locate it.").into(), theme::WARN, tr("Point to the game's data folder to see variable, switch and item names").into(), ChipDoes::Locate),
            }
        }
        out
    }

    pub(super) fn change_count(&self) -> usize {
        let Some(d) = &self.doc else { return 0 };
        if self.changes.gen == Some(self.edit_gen) {
            self.changes.count()
        } else {
            Changes::of(d, &self.touched).count()
        }
    }

    /// Brings `changes` up to date with the last edit.
    pub(super) fn refresh_changes(&mut self) {
        if self.changes.gen != Some(self.edit_gen) {
            self.changes = match &self.doc {
                Some(d) => Changes::of(d, &self.touched),
                None => Changes::default(),
            };
            self.changes.gen = Some(self.edit_gen);
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        if self.long_status(ui) {
            return;
        }
        // The change count goes on the right first, so the message is cut short before it
        // rather than running underneath it.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // On a phone the highlighted Save button says the same thing.
            if self.doc.is_some() && !narrow(ui) {
                let n = self.change_count();
                if self.dirty {
                    ui.label(RichText::new(if n == 1 { tr("1 unsaved change").to_string() } else { crate::i18n::trf("{0} unsaved changes", &[&n]) }).color(theme::fg(ui, theme::MODIFIED)));
                } else {
                    ui.weak(tr("No unsaved changes"));
                }
                ui.add_space(12.0);
            }
            // A narrower window has this only in the Help menu.
            if self.shows_report(ui) {
                // Small letters need more than the weak text colour to stand out.
                let text = theme::caption(tr(help::EDITOR_WRONG)).color(theme::dim(ui));
                if widgets::named(ui.add(widgets::small(text).frame(false)), egui::WidgetType::Link, tr(help::EDITOR_WRONG)).on_hover_text(tr(help::EDITOR_WRONG_HINT)).clicked() {
                    self.report_editor(ui.ctx());
                }
                ui.add_space(12.0);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let (color, glyph) = self.status_look(ui);
                if !glyph.is_empty() {
                    ui.label(widgets::icon(glyph).color(color).size(12.0));
                }
                if self.status_kind == StatusKind::Err && self.banner.as_deref() == Some(self.status.as_str()) {
                    // The whole message is in the banner at the top.
                    ui.label(RichText::new(tr("That didn't work. The message at the top says why.")).color(color));
                } else {
                    ui.add(egui::Label::new(RichText::new(&self.status).color(color)).truncate()).on_hover_text(&self.status);
                }
            });
        });
    }
}

impl App {
    /// A message too long for its room gets the whole bar and as many lines as it takes, up to five.
    /// False when it fits beside what is on the right, or is one that the banner shows in full.
    fn long_status(&self, ui: &mut egui::Ui) -> bool {
        if self.status_kind == StatusKind::Err && self.banner.as_deref() == Some(self.status.as_str()) {
            return false;
        }
        let font = egui::TextStyle::Body.resolve(ui.style());
        let width = |t: &str| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x);
        let right = if self.doc.is_none() || narrow(ui) { 0.0 } else { width(tr("No unsaved changes")) + 30.0 } + if self.shows_report(ui) { width(tr(help::EDITOR_WRONG)) + 12.0 } else { 0.0 };
        if width(&self.status) + right + 24.0 <= ui.available_width() {
            return false;
        }
        let (color, glyph) = self.status_look(ui);
        ui.horizontal_top(|ui| {
            if !glyph.is_empty() {
                ui.label(widgets::icon(glyph).color(color).size(12.0));
            }
            let mut job = egui::text::LayoutJob::simple(self.status.clone(), font, color, ui.available_width());
            job.wrap.max_rows = 5;
            ui.add(egui::Label::new(job).wrap()).on_hover_text(&self.status);
        });
        true
    }

    /// Whether the status bar has "Something wrong with this editor?".
    fn shows_report(&self, ui: &egui::Ui) -> bool {
        self.tab == Tab::Game && self.doc.as_ref().is_some_and(|d| d.game.is_some()) && ui.ctx().screen_rect().width() >= FOLD_W
    }

    /// The colour and the mark of the message in the status bar: done and failed differ by a mark
    /// as well as by colour.
    fn status_look(&self, ui: &egui::Ui) -> (Color32, &'static str) {
        match self.status_kind {
            StatusKind::Info => (ui.visuals().weak_text_color(), ""),
            StatusKind::Ok => (theme::fg(ui, theme::OK), icon::CHECK),
            StatusKind::Err => (theme::fg(ui, theme::ERR), icon::WARNING),
        }
    }
}

/// Below this toolbar width Save manager and Close save are always in the "More buttons" menu.
pub(super) const FOLD_W: f32 = 900.0;
/// The file name keeps at least this much room before buttons give way to it.
const NAME_MIN: f32 = 160.0;

/// What has given way on a toolbar without room for everything; each step includes the ones before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fold {
    None,
    /// Save manager and Close save are in the "More buttons" menu.
    Save,
    /// Undo and Redo show only their icons.
    Undo,
    /// Find saves is in the menu too.
    Find,
    /// Open shows only its icon, and Changes its icon and number.
    Words,
}

impl Fold {
    const ALL: [Fold; 5] = [Fold::None, Fold::Save, Fold::Undo, Fold::Find, Fold::Words];
}

/// A chip after the file name.
struct Chip {
    text: String,
    color: Color32,
    hover: String,
    does: ChipDoes,
}

/// What a click on a chip does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChipDoes {
    Nothing,
    OpenAs,
    Locate,
}

/// Takes the chips that only confirm something out of `chips`, as lines for a tooltip.
fn take_good(chips: &mut Vec<Chip>) -> String {
    let (good, rest): (Vec<Chip>, Vec<Chip>) = std::mem::take(chips).into_iter().partition(|c| c.does == ChipDoes::Nothing && c.color == theme::OK);
    *chips = rest;
    good.iter().map(|c| format!("\n\n{}\n{}", c.text, c.hover)).collect()
}

/// The open file's name, cut in the middle where it is wider than `room`: saves in one folder
/// often differ only at the end. The whole path is in the tooltip, and `more` under it.
fn name_label(ui: &mut egui::Ui, path: &Path, room: f32, more: &str) {
    let name = file_name(path);
    let shown = cut_middle(&name, room, |t| name_width(ui, t));
    let r = ui.add(egui::Label::new(name_text(&shown)).extend());
    widgets::named(r, egui::WidgetType::Label, &name).on_hover_text(format!("{}{more}", path.display()));
}

fn name_text(t: &str) -> RichText {
    RichText::new(t).family(theme::semibold_family()).size(crate::theme::size::BODY)
}

fn name_width(ui: &egui::Ui, t: &str) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(t.to_string(), egui::FontId::new(crate::theme::size::BODY, theme::semibold_family()), Color32::WHITE).size().x).ceil()
}

/// `text` with as much left out of its middle as it takes to be at most `room` wide.
fn cut_middle(text: &str, room: f32, width: impl Fn(&str) -> f32) -> String {
    if width(text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |keep: usize| -> String {
        let tail = keep / 2;
        chars[..keep - tail].iter().chain(&['\u{2026}']).chain(&chars[chars.len() - tail..]).collect()
    };
    // The most characters that fit.
    let (mut fits, mut over) = (0, chars.len());
    while over - fits > 1 {
        let mid = (fits + over) / 2;
        if width(&cut(mid)) <= room {
            fits = mid;
        } else {
            over = mid;
        }
    }
    cut(fits)
}

/// The width of a button showing `glyph` and `text` (either can be empty).
fn button_width(ui: &egui::Ui, glyph: &str, text: &str) -> f32 {
    let text = if glyph.is_empty() { text.into() } else { widgets::icon_text(ui, glyph, text) };
    let galley = text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    galley.size().x + 2.0 * ui.spacing().button_padding.x
}

/// The width of a toolbar button labelled `word` with a three-figure count, "Save (999)":
/// a button whose count changes keeps this width, so the buttons beside it stay put.
fn count_width(ui: &egui::Ui, word: &str) -> f32 {
    button_width(ui, icon::SAVE, &format!("{word} (999)"))
}

#[cfg(test)]
mod tests {
    use super::cut_middle;

    #[test]
    fn a_long_name_loses_its_middle() {
        let width = |t: &str| t.chars().count() as f32;
        assert_eq!(cut_middle("user1.dat", 9.0, width), "user1.dat");
        assert_eq!(cut_middle("a_long_name_slot_12.sav", 11.0, width), "a_lon\u{2026}2.sav");
        assert_eq!(cut_middle("\u{30BB}\u{30FC}\u{30D6}\u{30C7}\u{30FC}\u{30BF}", 4.0, width), "\u{30BB}\u{30FC}\u{2026}\u{30BF}");
        assert_eq!(cut_middle("name.sav", 0.0, width), "\u{2026}");
    }
}
