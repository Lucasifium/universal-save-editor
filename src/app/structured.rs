//! The main panel: the game screen with its section tabs, and the Values, Tree and Raw tabs.

use super::*;

/// The narrowest window whose short screens have the Changes list under the values.
const DOCK_W: f32 = 900.0;

/// The narrowest the find box of a game's screen gets before it takes a line of its own.
const FIND_SHORT: f32 = 110.0;

/// Which tabs of these `widths` show on a line `room` wide: all of them, or else those from the
/// start that fit together with the `open` one and the menu (`more` wide) that holds the others.
fn tabs_that_fit(widths: &[f32], open: Option<usize>, room: f32, more: f32) -> Vec<bool> {
    if widths.iter().sum::<f32>() <= room {
        return vec![true; widths.len()];
    }
    let mut left = room - more - open.map_or(0.0, |i| widths[i]);
    let mut full = false;
    let fits = |(i, w): (usize, &f32)| {
        if open == Some(i) {
            return true;
        }
        full |= *w > left;
        left -= w;
        !full
    };
    widths.iter().enumerate().map(fits).collect()
}

impl App {
    pub(super) fn structured_panel(&mut self, ui: &mut egui::Ui, now: f64) {
        let is_json = matches!(self.doc.as_ref().map(|d| &d.content), Some(Content::Json { .. }));
        let game = self.doc.as_ref().and_then(|d| d.game);
        if (self.tab == Tab::Raw && !is_json) || (self.tab == Tab::Game && game.is_none()) {
            self.tab = Tab::Values;
        }

        // View bar: tabs, search, options. On a phone the search box goes under the tabs when
        // they leave it too little room.
        let phone = narrow(ui);
        let bar = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
            if phone {
                ui.horizontal_wrapped(|ui| add(ui));
            } else {
                ui.horizontal(|ui| add(ui));
            }
        };
        let old = self.tab;
        self.screen_choice(ui);
        let game = self.doc.as_ref().and_then(|d| d.game).or(game);
        if let Some(g) = game {
            if phone && crate::touch::on() {
                self.phone_tabs(ui, g);
            } else {
                // Tabs that don't fit on the line are under "More tabs"; in a small window they all
                // wrap onto more lines.
                ui.horizontal_wrapped(|ui| {
                    self.section_tabs(ui, g, !phone);
                    if self.tab == Tab::Game {
                        self.game_find_box(ui);
                    }
                });
            }
        }
        let on_game_tab = self.tab == Tab::Game;
        let views_bar = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
            if on_game_tab {
                return;
            }
            bar(ui, add)
        };
        let mut options_fit = true;
        views_bar(ui, &mut |ui| {
            let r = ui.selectable_value(&mut self.tab, Tab::Values, tr("Values")).on_hover_text(tr("Every editable value in a simple list"));
            theme::mark_selected(ui, &r, old == Tab::Values);
            let r = ui.selectable_value(&mut self.tab, Tab::Tree, tr("Tree")).on_hover_text(tr("The full structure of the save, as nested groups"));
            theme::mark_selected(ui, &r, old == Tab::Tree);
            if is_json {
                let r = ui.selectable_value(&mut self.tab, Tab::Raw, tr("Raw JSON")).on_hover_text(tr("Edit the JSON text directly"));
                theme::mark_selected(ui, &r, old == Tab::Raw);
            }
            let step = self.pad.take_view_step();
            if step != 0 {
                let views = if is_json { &[Tab::Values, Tab::Tree, Tab::Raw][..] } else { &[Tab::Values, Tab::Tree] };
                let at = views.iter().position(|t| *t == self.tab).unwrap_or(0) as isize;
                self.tab = views[(at + step).rem_euclid(views.len() as isize) as usize];
            }
            if matches!(self.tab, Tab::Values | Tab::Tree) {
                self.advanced_tab = self.tab;
            }
            if old != self.tab {
                if old == Tab::Raw {
                    let target = self.tab;
                    self.tab = Tab::Raw;
                    if self.commit_raw() {
                        self.tab = target;
                    }
                }
                if self.tab == Tab::Raw {
                    if let Some(Doc { content: Content::Json { value, .. }, .. }) = &self.doc {
                        self.raw_text = serde_json::to_string_pretty(value).unwrap_or_default();
                    }
                    self.raw_error = None;
                }
            }
            ui.separator();
            if self.tab == Tab::Raw {
                if ui.button(tr("Apply")).clicked() && self.commit_raw() {
                    self.ok(tr("Raw JSON applied."));
                }
                if let Some(e) = &self.raw_error {
                    ui.colored_label(theme::fg(ui, theme::ERR), e);
                }
                return;
            }
            if matches!(self.tab, Tab::Values | Tab::Tree) {
                ui.label(RichText::new(icon::SEARCH).family(theme::icons_family()).weak());
                let id = egui::Id::new("search_box");
                if narrow(ui) && ui.available_size_before_wrap().x < 250.0 {
                    ui.end_row();
                }
                let w = if narrow(ui) { (ui.available_size_before_wrap().x - 150.0).max(80.0) } else { (ui.available_width() - 400.0).clamp(120.0, 320.0) };
                let hint = if self.tab == Tab::Tree { crate::platform::keys(tr("Filter the tree by name or value  (Ctrl+F)")) } else { crate::platform::keys(tr("Search names or values  (Ctrl+F)")) };
                let r = ui.add(crate::widgets::line_edit(&mut self.search).id(id).hint_text(&hint).desired_width(w));
                let r = widgets::named(r, egui::WidgetType::TextEdit, &hint);
                let r = if self.tab == Tab::Values { r.on_hover_text(tr("Part of a name or a value. For numbers: =250 finds exactly 250, >100 and <5 more or less, 10..20 a range. Put a name in front to look only there: gold >100")) } else { r };
                if r.changed() {
                    self.search_typed_at = ui.input(|i| i.time);
                }
                if self.focus_search {
                    r.request_focus();
                    self.focus_search = false;
                }
                // The text box gives up focus on Escape before we see it, so check both.
                if (r.has_focus() || r.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.search.clear();
                }
                if !self.search.is_empty() && crate::widgets::small_button(ui, tr("Clear")).clicked() {
                    self.search.clear();
                }
                let on = self.bulk.is_some();
                if ui.selectable_label(on, tr("Bulk edit")).on_hover_text(tr("Tick several values and set them all at once, or add to or multiply them")).clicked() {
                    self.bulk = if on { None } else { Some(Bulk { ticked: HashSet::new(), op: values_view::BulkOp::Set, arg: String::new(), model_gen: self.model_gen }) };
                }
            }
            options_fit = !narrow(ui) && ui.available_size_before_wrap().x >= self.view_options_width(ui);
            if options_fit && self.tab != Tab::Game {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.view_options(ui));
            }
        });
        if !options_fit && matches!(self.tab, Tab::Values | Tab::Tree) {
            ui.horizontal(|ui| self.view_options(ui));
        }
        if self.tab == Tab::Values {
            self.clip_bar(ui);
        }
        if self.tab == Tab::Values && self.bulk.is_some() {
            self.bulk_bar(ui, now);
        }
        ui.add_space(4.0);
        self.structured_body(ui, now);
    }

    /// The tabs of a game's screen on a phone: one line that slides sideways, and the find box
    /// behind a button at its end, so that the values start near the top.
    fn phone_tabs(&mut self, ui: &mut egui::Ui, game: crate::game_ui::Game) {
        let finding = self.game_find_open || self.focus_game_find || !self.game_find.is_empty();
        let on_game = self.tab == Tab::Game;
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if on_game {
                let glass = egui::Button::new(widgets::icon(icon::SEARCH).size(20.0)).selected(finding).min_size(egui::Vec2::splat(crate::touch::target()));
                let hint = tr("Find\u{2026}");
                if widgets::named(ui.add(glass), egui::WidgetType::Button, hint).on_hover_text(hint).clicked() {
                    self.game_find_open = !finding;
                    self.focus_game_find = !finding;
                    self.game_find.clear();
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ScrollArea::horizontal().id_salt("phone_tabs").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    ui.horizontal(|ui| self.section_tabs(ui, game, false));
                });
            });
        });
        if on_game && self.tab == Tab::Game && (self.game_find_open || self.focus_game_find || !self.game_find.is_empty()) {
            self.game_find_open = true;
            ui.horizontal_wrapped(|ui| self.game_find_box(ui));
        }
    }

    /// For a save that fits the screens of more than one game: which game it is.
    fn screen_choice(&mut self, ui: &mut egui::Ui) {
        let Some(d) = self.doc.as_ref().filter(|d| d.screens.len() > 1) else { return };
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.weak(tr("This save fits more than one game:")).on_hover_text(tr("These games keep their saves the same way. Pick the one you play."));
            for &g in &d.screens {
                let on = d.game == Some(g);
                let r = ui.selectable_label(on, g.name().unwrap_or_default());
                theme::mark_selected(ui, &r, on);
                if r.clicked() && !on {
                    pick = Some(g);
                }
            }
        });
        if let Some(g) = pick {
            self.pick_screen(g);
        }
    }

    /// Shows the save on another of the screens it fits. The save and its changes stay as they are.
    pub(super) fn pick_screen(&mut self, g: crate::game_ui::Game) {
        // Text typed into Raw JSON is taken over first; while it has a mistake the tab stays open.
        if !self.commit_raw() {
            return;
        }
        let Some(d) = &mut self.doc else { return };
        d.game = Some(g);
        d.opts.screen = Some(g.id());
        self.tab = Tab::Game;
        self.game_section.clear();
        if let Some(n) = g.name().filter(|n| crate::games::GAMES.iter().any(|g| g.name == *n)) {
            self.settings.push_recent_game(n);
        }
    }

    /// The tabs of a game's screen: one per section of the screen, then Advanced (the Values and
    /// Tree views) at the end. With `one_line`, those that don't fit beside each other and the
    /// find box go into a menu before Advanced; the open one always shows.
    pub(super) fn section_tabs(&mut self, ui: &mut egui::Ui, game: crate::game_ui::Game, one_line: bool) {
        let list = crate::game_ui::sections(ui.ctx());
        let on_game = self.tab == Tab::Game;
        // A tab whose count changed ("Loot (2)" to "Loot (1)") stays the open one.
        if !list.iter().any(|s| s.title == self.game_section) {
            if let Some(s) = list.iter().find(|s| crate::game_ui::same_tab(&s.title, &self.game_section)) {
                self.game_section = s.title.clone();
            }
        }
        let open = if list.iter().any(|s| s.title == self.game_section) { self.game_section.clone() } else { list.first().map(|s| s.title.clone()).unwrap_or_default() };
        // Some(Some(title)): that section; Some(None): Advanced.
        let mut pick: Option<Option<String>> = None;
        let tab = |ui: &mut egui::Ui, title: &str, selected: bool, edited: bool, tip: &str| -> bool {
            let mut r = ui.selectable_label(selected, title);
            if edited {
                ui.painter().circle_filled(r.rect.right_top() + egui::vec2(-3.0, 4.0), 3.0, theme::fg(ui, theme::MODIFIED));
                r = r.on_hover_text(tr("Has changes"));
            } else if !tip.is_empty() {
                r = r.on_hover_text(tip);
            }
            theme::mark_selected(ui, &r, selected);
            // On a phone the line of tabs slides: the open one is brought into view once.
            let shown = egui::Id::new("tab_in_view");
            if selected && crate::touch::on() && narrow(ui) {
                let before = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<String>(shown), title.to_string()));
                if !crate::game_ui::same_tab(title, &before) {
                    r.scroll_to_me(Some(egui::Align::Center));
                }
            }
            r.clicked()
        };
        struct Item {
            title: String,
            selected: bool,
            edited: bool,
            tip: &'static str,
            /// The page of a screen with pages of its own.
            page: Option<(String, usize)>,
            section: String,
        }
        let mut items: Vec<Item> = vec![];
        if let Some((id, names)) = crate::game_ui::page_tabs(ui.ctx()) {
            let cur = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::new(("game_sel", id.as_str())))).unwrap_or(0).min(names.len().saturating_sub(1));
            for (i, n) in names.iter().enumerate() {
                items.push(Item { title: crate::i18n::tr_any(n).to_string(), selected: on_game && i == cur, edited: false, tip: "", page: Some((id.clone(), i)), section: open.clone() });
            }
        } else if list.is_empty() {
            let tip = tr("This game's dedicated editor: its stats, inventory and more, laid out like the game");
            items.push(Item { title: crate::i18n::tr_any(game.tab_label()).to_string(), selected: on_game, edited: false, tip, page: None, section: String::new() });
        } else {
            // "Harmony of Dissonance: " on every tab says nothing and takes room from the others.
            let shared = crate::game_ui::shared_start(list.iter().map(|s| s.title.as_str()));
            for s in &list {
                let title = crate::game_ui::tab_name(&s.title, shared, crate::i18n::current().code).into_owned();
                items.push(Item { title, selected: on_game && s.title == open, edited: s.edited, tip: "", page: None, section: s.title.clone() });
            }
        }
        let shown = if one_line {
            let font = egui::TextStyle::Button.resolve(ui.style());
            let around = 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
            let width = |t: &str| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x) + around;
            let find = if on_game { FIND_SHORT + 2.0 * ui.spacing().item_spacing.x + 12.0 } else { 0.0 };
            let room = ui.available_width() - width(tr("Advanced")) - find;
            let widths: Vec<f32> = items.iter().map(|t| width(&t.title)).collect();
            tabs_that_fit(&widths, items.iter().position(|t| t.selected), room, width(&trf("More tabs ({0})", &[&items.len()])))
        } else {
            vec![true; items.len()]
        };
        let mut go = |ui: &egui::Ui, t: &Item| {
            if let Some((id, i)) = &t.page {
                crate::game_ui::open_page(ui.ctx(), id, *i);
            }
            pick = Some(Some(t.section.clone()));
        };
        for (t, _) in items.iter().zip(&shown).filter(|(_, shown)| **shown) {
            if tab(ui, &t.title, t.selected, t.edited, t.tip) {
                go(ui, t);
            }
        }
        let hidden: Vec<&Item> = items.iter().zip(&shown).filter(|(_, shown)| !**shown).map(|(t, _)| t).collect();
        if !hidden.is_empty() {
            let dot = |ui: &egui::Ui, r: &egui::Response| {
                ui.painter().circle_filled(r.rect.right_top() + egui::vec2(-3.0, 4.0), 3.0, theme::fg(ui, theme::MODIFIED));
            };
            let m = ui.menu_button(trf("More tabs ({0})", &[&hidden.len()]), |ui| {
                ScrollArea::vertical().show_list_fit(ui, "more_tabs", 480.0, |ui| {
                    for t in &hidden {
                        let mut r = ui.button(&t.title);
                        if t.edited {
                            dot(ui, &r);
                            r = r.on_hover_text(tr("Has changes"));
                        }
                        if r.clicked() {
                            go(ui, t);
                            ui.close_menu();
                        }
                    }
                });
            });
            if hidden.iter().any(|t| t.edited) {
                dot(ui, &m.response);
                m.response.on_hover_text(tr("Has changes"));
            }
        }
        if tab(ui, tr("Advanced"), !on_game, false, tr("Every value and the full structure of the save, for anything this screen doesn't show")) {
            pick = Some(None);
        }
        // Ctrl+PageDown / Ctrl+PageUp step through the tabs (Advanced last), like a browser's.
        let step = ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::PageDown) {
                1
            } else if i.consume_key(egui::Modifiers::COMMAND, egui::Key::PageUp) {
                -1
            } else {
                0
            }
        });
        if step != 0 && pick.is_none() {
            if let Some((id, names)) = crate::game_ui::page_tabs(ui.ctx()) {
                let cur = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::new(("game_sel", id.as_str())))).unwrap_or(0);
                let at = if on_game { cur.min(names.len().saturating_sub(1)) } else { names.len() };
                let to = (at as isize + step).rem_euclid(names.len() as isize + 1) as usize;
                if to == names.len() {
                    pick = Some(None);
                } else {
                    crate::game_ui::open_page(ui.ctx(), &id, to);
                    pick = Some(Some(open.clone()));
                }
            } else {
                let titles: Vec<String> = if list.is_empty() { vec![String::new()] } else { list.iter().map(|s| s.title.clone()).collect() };
                let at = if !on_game { titles.len() } else { titles.iter().position(|t| *t == open).unwrap_or(0) };
                let to = (at as isize + step).rem_euclid(titles.len() as isize + 1) as usize;
                pick = Some(titles.get(to).cloned());
            }
        }
        // Testing aid, with SAVE_EDITOR_SHOT: SAVE_EDITOR_SHOT_TAB=n opens the nth tab (counting from 0; one past the last is Advanced).
        #[cfg(not(target_os = "android"))]
        if pick.is_none() && (!list.is_empty() || crate::game_ui::page_tabs(ui.ctx()).is_some()) {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static OPENED: AtomicUsize = AtomicUsize::new(usize::MAX);
            let pages = crate::game_ui::page_tabs(ui.ctx());
            let all = std::env::var_os("SAVE_EDITOR_SHOT_ALL").map(|_| self_shot::SHOT_TAB.load(Ordering::SeqCst));
            self_shot::SHOT_TABS.store(pages.as_ref().map_or(list.len(), |(_, names)| names.len()), Ordering::SeqCst);
            if let Some(n) = all.or_else(|| std::env::var("SAVE_EDITOR_SHOT_TAB").ok().and_then(|s| s.parse::<usize>().ok())) {
                if OPENED.swap(n, Ordering::SeqCst) != n {
                    match pages {
                        Some((id, names)) if n < names.len() => crate::game_ui::open_page(ui.ctx(), &id, n),
                        _ => pick = Some(list.get(n).map(|s| s.title.clone())),
                    }
                }
            }
        }
        match pick {
            Some(Some(title)) => {
                if self.tab == Tab::Raw && !self.commit_raw() {
                    return;
                }
                self.game_section = title;
                self.tab = Tab::Game;
            }
            Some(None) if on_game => {
                self.tab = self.advanced_tab;
            }
            _ => {}
        }
    }

    /// The find box of a game screen: highlights and scrolls to labels on the visible tab.
    pub(super) fn game_find_box(&mut self, ui: &mut egui::Ui) {
        let id = egui::Id::new("game_find_box");
        let before = self.game_find.clone();
        // A phone has no Ctrl+F, and no room for the long hint.
        let hint = if narrow(ui) { tr("Find\u{2026}").to_string() } else { crate::platform::keys(tr("Find on this screen  (Ctrl+F)")) };
        // As wide as its hint (French and German cut it off at 200 px), within reason.
        let hint_w = ui.fonts(|f| f.layout_no_wrap(hint.to_string(), egui::TextStyle::Body.resolve(ui.style()), Color32::WHITE).size().x);
        let want = (hint_w + 12.0).clamp(200.0, 320.0);
        let pad = 2.0 * ui.spacing().item_spacing.x + 12.0;
        // With many tabs the box shrinks and takes the short hint; it only goes on a line of its
        // own when not even that fits.
        let left = ui.available_size_before_wrap().x;
        if left < FIND_SHORT + pad && left < ui.max_rect().width() - 1.0 {
            ui.end_row();
        }
        let room = ui.available_size_before_wrap().x;
        let hint = if room < want + pad { tr("Find\u{2026}").to_string() } else { hint };
        let w = want.min(room - pad);
        let r = ui.add(crate::widgets::line_edit(&mut self.game_find).id(id).hint_text(&hint).desired_width(w));
        let r = widgets::named(r, egui::WidgetType::TextEdit, &hint);
        if self.focus_game_find {
            r.request_focus();
            self.focus_game_find = false;
        }
        if before != self.game_find {
            self.game_find_idx = 0;
        }
        let total = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::new(crate::game_ui::FIND_COUNT))).unwrap_or(0);
        if !self.game_find.trim().is_empty() {
            if total == 0 {
                ui.weak(tr("no match on this tab"));
            } else {
                self.game_find_idx %= total;
                ui.weak(trf("{0} of {1}", &[&(self.game_find_idx + 1), &total]));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let back = ui.input(|i| i.modifiers.shift);
                if crate::widgets::small_button(ui, tr("Next")).clicked() || (enter && !back) {
                    self.game_find_idx = (self.game_find_idx + 1) % total;
                    if enter {
                        r.request_focus();
                    }
                }
                if crate::widgets::small_button(ui, tr("Prev")).clicked() || (enter && back) {
                    self.game_find_idx = (self.game_find_idx + total - 1) % total;
                    if enter {
                        r.request_focus();
                    }
                }
            }
            if crate::widgets::small_button(ui, tr("Clear")).clicked() || ((r.has_focus() || r.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                self.game_find.clear();
            }
        }
    }

    fn rarely_needed_label(&self) -> String {
        let hidden = self.model.sections.iter().filter(|s| s.advanced).count();
        if hidden > 0 && !self.settings.show_advanced { format!("{} ({hidden})", tr("Rarely needed")) } else { tr("Rarely needed").into() }
    }

    /// The room `view_options` takes on one line.
    fn view_options_width(&self, ui: &egui::Ui) -> f32 {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let mut labels = vec![tr("Raw keys").to_string()];
        if self.tab == Tab::Values {
            labels.push(self.rarely_needed_label());
        }
        // Beside each label its switch, and the gaps.
        labels.into_iter().map(|l| ui.painter().layout_no_wrap(l, font.clone(), Color32::WHITE).size().x + 72.0).sum()
    }

    /// The Raw keys / Advanced toggles.
    pub(super) fn view_options(&mut self, ui: &mut egui::Ui) {
        let mut changed = widgets::labeled_toggle(
            ui,
            &mut self.settings.show_raw_keys,
            tr("Raw keys"),
            tr("Show the game's own key name next to each friendly name"),
        );
        if self.tab != Tab::Values {
            if changed {
                self.settings.save();
            }
            return;
        }
        ui.add_space(8.0);
        let hidden = self.model.sections.iter().filter(|s| s.advanced).count();
        let tip = if hidden == 1 && !self.settings.show_advanced {
            tr("Also show engine internals and read-only values (1 section hidden now)").to_string()
        } else if hidden > 0 && !self.settings.show_advanced {
            trf("Also show engine internals and read-only values ({0} sections hidden now)", &[&hidden])
        } else {
            tr("Also show engine internals and read-only values").to_string()
        };
        let label = self.rarely_needed_label();
        changed |= widgets::labeled_toggle(ui, &mut self.settings.show_advanced, &label, &tip);
        if changed {
            self.settings.save();
        }
    }

    pub(super) fn structured_body(&mut self, ui: &mut egui::Ui, now: f64) {
        let mut edits: Vec<(String, Value)> = Vec::new();
        let (mut copy, mut paste_at) = (None, None);
        let mut pin_click: Option<(String, usize)> = None;
        match self.tab {
            Tab::Game => {
                let d = self.doc.as_ref().unwrap();
                let (Some(r), Some(b), Some(game)) = (root(&d.content), root(&d.baseline), d.game) else { return };
                let newest = formats::copeck_newest(&d.layers);
                let mut cx = crate::game_ui::GameCtx {
                    root: r,
                    baseline: b,
                    tree: match &d.content {
                        Content::Tree(t) => Some(&**t),
                        _ => None,
                    },
                    edits: vec![],
                    archive: d.layers.iter().find_map(|l| if let Layer::Copeck { name, .. } | Layer::Bnd4 { name, .. } = l { Some(name.as_str()) } else { None }).map(|n| (n, d.zip_entries.as_slice(), newest.as_deref())),
                    open_entry: None,
                };
                // Laid out to the window's width; a table or banner that is wider still (a phone)
                // scrolls sideways instead of being cut off.
                // Minus the vertical scrollbar, or the content is a little wider than the window.
                let sb = ui.spacing().scroll.bar_width + ui.spacing().scroll.bar_inner_margin + ui.spacing().scroll.bar_outer_margin;
                let w = (ui.available_width() - sb).max(100.0);
                crate::game_ui::begin_find(ui.ctx(), &self.game_find, self.game_find_idx);
                crate::game_ui::set_active_section(ui.ctx(), Some(&self.game_section));
                // Changes with every edit, undo, revert, load and save (and with the open tab of files).
                // The language too: hidden tabs' quick actions hold translated text.
                let lang = crate::i18n::current().code.bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
                crate::game_ui::set_data_version(ui.ctx(), self.edit_gen.wrapping_mul(1 << 16).wrapping_add(self.tabs.active as u64) ^ lang.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                crate::game_ui::rpgmaker::set_db(ui.ctx(), d.names.db.clone());
                crate::game_ui::labels_for(&d.path);
                crate::game_ui::set_header_facts(ui.ctx(), header::facts(d.stamp.as_ref().and_then(|s| s.modified()), r));
                crate::game_ui::header::set_game_by_folder(ui.ctx(), crate::game_match::name_for(ui.ctx(), &d.path));
                // On a short screen the Changes list has its place under the values.
                let room = ui.available_height();
                let under = self.dock.filter(|_| self.changes_shown());
                let area = ScrollArea::both().auto_shrink([false, false]).max_width(w + sb).max_height(under.map_or(room, |h| room - h));
                let drawn = area.show_locked(ui, |ui| {
                    ui.set_max_width(w);
                    crate::game_ui::show(game, ui, &mut cx);
                    ui.add_space(12.0);
                    ui.weak(tr("Everything else in this save is in the Advanced tab."));
                });
                edits = cx.edits;
                let window = ui.ctx().screen_rect();
                let left = room - drawn.content_size.y;
                let dock = (window.width() >= DOCK_W && left > window.height() / 3.0).then_some(left);
                let here = (window.size(), self.game_section.clone());
                let dock = dock.filter(|_| !self.show_changes || self.no_dock.as_ref() != Some(&here));
                let moved = self.dock != dock;
                if let Some(p) = ui.ctx().data_mut(|d| d.remove_temp::<String>(egui::Id::new(crate::game_ui::SHOW_IN_TREE))) {
                    self.search.clear();
                    self.tree_reveal = Some((p, ui.input(|i| i.time)));
                    self.tab = Tab::Tree;
                }
                // A story panel asked for a named backup before its first edit.
                let want = egui::Id::new(crate::game_ui::STORY_BACKUP_REQUEST);
                if ui.ctx().data_mut(|d| d.remove_temp::<bool>(want)).unwrap_or(false) && !WEB && d.path.is_file() {
                    self.backup_name = Some(String::new());
                }
                // What was just typed comes first; the file can be switched after saving it.
                if let Some(e) = cx.open_entry.filter(|_| edits.is_empty()) {
                    self.reopen_with(|o| o.zip_entry = Some(e));
                    return;
                }
                if moved {
                    self.no_dock = dock.is_none().then_some(here);
                    self.dock = dock;
                    ui.ctx().request_repaint();
                }
                if under.is_some() && self.dock.is_some() {
                    ui.add_space(6.0);
                    // As wide as the values above it, which leave room for a scroll bar.
                    ui.scope(|ui| {
                        ui.set_max_width(w);
                        theme::card(ui, |ui| self.changes_list(ui, true));
                    });
                }
            }
            Tab::Raw => {
                ScrollArea::both().auto_shrink([false, false]).show_locked(ui, |ui| {
                    ui.add(TextEdit::multiline(&mut self.raw_text).code_editor().desired_width(f32::INFINITY));
                });
            }
            Tab::Tree => {
                let d = self.doc.as_ref().unwrap();
                let (Some(r), Some(b)) = (root(&d.content), root(&d.baseline)) else { return };
                let editable = match &d.content {
                    Content::Tree(t) => Some(&t.editable),
                    _ => None,
                };
                let value_x = ui.min_rect().left() + (ui.available_width() * 0.42).clamp(140.0, 480.0);
                let needle = self.search.trim().to_string();
                if needle.is_empty() {
                    self.tree_visible = None;
                } else {
                    let key = (needle.clone(), self.model_gen, self.edit_gen);
                    if self.tree_visible.as_ref().map(|t| &t.1) != Some(&key) {
                        self.tree_visible = Some((json_view::filter_ptrs(r, &d.names, &needle), key));
                    }
                    if self.tree_visible.as_ref().is_some_and(|t| t.0.is_empty()) {
                        ui.add_space(40.0);
                        ui.vertical_centered(|ui| {
                            ui.label(trf("Nothing in the tree matches \u{201C}{0}\u{201D}.", &[&needle]));
                            ui.weak(tr("The filter looks at names, keys and current values."));
                        });
                        return;
                    }
                }
                let now_t = ui.input(|i| i.time);
                if self.tree_reveal.as_ref().is_some_and(|(_, t0)| now_t - t0 > 4.0) {
                    self.tree_reveal = None;
                }
                let reveal_scroll = self.tree_reveal.as_ref().is_some_and(|(_, t0)| now_t - t0 < 0.7);
                if self.tree_reveal.is_some() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                }
                let mut ctx = TreeCtx {
                    names: &d.names,
                    editable,
                    baseline: b,
                    show_raw_keys: self.settings.show_raw_keys,
                    value_x,
                    edits: vec![],
                    tree: match &d.content {
                        Content::Tree(t) => Some(&**t),
                        _ => None,
                    },
                    visible: self.tree_visible.as_ref().map(|t| &t.0),
                    reveal: self.tree_reveal.as_ref().map(|(p, _)| p.as_str()),
                    reveal_scroll,
                };
                ScrollArea::vertical().auto_shrink([false, false]).show_locked(ui, |ui| json_view::tree_ui(ui, r, &mut ctx));
                edits = ctx.edits;
            }
            Tab::Values => {
                let ticked = self.bulk_ticked().cloned();
                let d = self.doc.as_ref().unwrap();
                let (Some(r), Some(b)) = (root(&d.content), root(&d.baseline)) else { return };
                let value_gen = if self.search.trim().is_empty() { 0 } else { self.edit_gen };
                let key = (self.search.clone(), self.settings.show_advanced, self.collapsed_gen, self.model_gen, value_gen);
                // On very large saves, searching every value takes a moment: wait until
                // typing pauses instead of re-searching on every key press.
                let t = ui.input(|i| i.time);
                let now_t_values = t;
                let typing = self.model.rows.len() > 50_000 && t - self.search_typed_at < 0.3 && self.disp_key.is_some();
                if typing {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
                }
                let pin_key = crate::pins::game_key(&d.path, &d.content.kind());
                let pinned: Vec<usize> = self.pins.of(&pin_key).iter().filter_map(|p| self.model.by_ptr.get(p.as_str()).copied()).collect();
                if self.disp_key.as_ref() != Some(&key) && !typing {
                    self.disp = values_view::filter_with(&self.model, r, &self.search, self.settings.show_advanced, &self.collapsed, &pinned, d.game.is_none());
                    self.disp_key = Some(key);
                }
                let pinned: HashSet<usize> = pinned.into_iter().collect();
                if self.disp.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        if self.search.trim().is_empty() {
                            ui.weak(tr("No editable values here. Try turning on Rarely needed, or use the Tree view."));
                        } else {
                            ui.label(trf("Nothing matches \u{201C}{0}\u{201D}.", &[&self.search.trim()]));
                            ui.weak(tr("Try part of a name (\u{201C}gold\u{201D}) or a current value (\u{201C}1500\u{201D})."));
                            ui.weak(tr("Don't know the name? Tools \u{203A} Compare with another save lists what changed between an older save and this one."));
                            if !self.settings.show_advanced {
                                ui.weak(tr("Rarely needed values are hidden \u{2014} turn on Rarely needed to search them too."));
                            }
                        }
                    });
                    return;
                }
                let mut ctx = ViewCtx {
                    root: r,
                    tree: match &d.content {
                        Content::Tree(t) => Some(&**t),
                        _ => None,
                    },
                    baseline: b,
                    show_raw_keys: self.settings.show_raw_keys,
                    edits: vec![],
                    toggle_section: None,
                    scroll_to: self.scroll_to_row.take(),
                    ticked: ticked.as_ref(),
                    toggle_tick: vec![],
                    show_in_tree: None,
                    can_paste_one: self.tabs.clip.as_ref().is_some_and(|c| c.values.len() == 1),
                    copy: None,
                    paste_at: None,
                    pins: Some(&pinned),
                    toggle_pin: None,
                };
                values_view::show(ui, &self.model, &self.disp, &self.collapsed, &mut ctx);
                pin_click = ctx.toggle_pin.take().map(|i| (pin_key, i));
                copy = ctx.copy.take();
                paste_at = ctx.paste_at.take();
                if let Some(p) = ctx.show_in_tree.take() {
                    self.search.clear();
                    self.tree_reveal = Some((p, now_t_values));
                    self.tab = Tab::Tree;
                }
                if let Some(sec) = ctx.toggle_section {
                    if !self.collapsed.remove(&sec) {
                        self.collapsed.insert(sec);
                    }
                    self.collapsed_gen += 1;
                }
                edits = ctx.edits;
                let ticks = ctx.toggle_tick;
                self.bulk_toggle(ticks);
            }
        }
        self.apply_edits(edits, now);
        if let Some((key, i)) = pin_click {
            self.toggle_pin(&key, i);
        }
        if let Some((what, values)) = copy {
            self.copy_values(what, values);
        }
        if let Some(p) = paste_at {
            self.paste_one_at(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::tabs_that_fit;
    use crate::game_ui::{shared_start, tab_name};

    #[test]
    fn a_shortened_tab_starts_with_a_capital() {
        assert_eq!(tab_name("Slot 1: hero items", 8, "en"), "Hero items");
        assert_eq!(tab_name("1: items", 3, "tr"), "İtems");
        assert_eq!(tab_name("items", 0, "en"), "items");
    }

    #[test]
    fn tabs_leave_out_the_words_they_share() {
        let cut = |t: &[&str]| shared_start(t.iter().copied());
        assert_eq!(cut(&["Game: Slot 1", "Game: Inventory (3)"]), 6);
        assert_eq!(cut(&["Game: USA: Slot 1", "Game: USA: Slot 2"]), 11);
        assert_eq!(cut(&["Game: Slot 1", "Other: Slot 1"]), 0);
        assert_eq!(cut(&["Game: Slot 1"]), 0);
        assert_eq!(cut(&["Slots", "Items"]), 0);
        assert_eq!(cut(&[]), 0);
    }

    #[test]
    fn tabs_that_do_not_fit_leave_room_for_the_open_one_and_the_menu() {
        let w = [50.0; 6];
        assert_eq!(tabs_that_fit(&w, Some(0), 300.0, 40.0), [true; 6]);
        assert_eq!(tabs_that_fit(&w, Some(0), 299.0, 40.0), [true, true, true, true, true, false]);
        assert_eq!(tabs_that_fit(&w, Some(5), 250.0, 40.0), [true, true, true, false, false, true]);
        assert_eq!(tabs_that_fit(&w, None, 250.0, 40.0), [true, true, true, true, false, false]);
        // A narrow tab after one that did not fit stays behind it.
        assert_eq!(tabs_that_fit(&[50.0, 90.0, 10.0, 90.0], Some(0), 140.0, 40.0), [true, false, false, false]);
    }
}
