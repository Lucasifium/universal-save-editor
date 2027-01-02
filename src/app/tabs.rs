//! Several saves open at once, one per tab, and copying values between them.
//!
//! Only the open tab's state lives in `App`'s own fields; every other tab keeps the same
//! fields in a `Parked`, and switching tabs swaps the two. The rest of the app works on
//! "the open file" exactly as it did with one file.

use crate::widgets::ScrollLock;
use crate::i18n::tr;
use super::*;

macro_rules! parked {
    ($($f:ident: $t:ty),* $(,)?) => {
        /// The per-file state of a tab that isn't showing.
        #[derive(Default)]
        pub(super) struct Parked {
            $($f: $t,)*
        }

        impl App {
            fn swap_parked(&mut self, p: &mut Parked) {
                $(std::mem::swap(&mut self.$f, &mut p.$f);)*
            }
        }
    };
}

parked! {
    doc: Option<Doc>,
    dirty: bool,
    undo: Vec<Change>,
    redo: Vec<Change>,
    last_edit: Option<(String, f64)>,
    touched: Touched,
    tab: Tab,
    search: String,
    search_typed_at: f64,
    model: Model,
    collapsed: HashSet<usize>,
    disp: Vec<Disp>,
    scroll_to_row: Option<usize>,
    raw_text: String,
    raw_error: Option<String>,
    hex: HexState,
    running: Option<String>,
    compare: Option<Compare>,
    patches: Option<Patches>,
    rebind: Option<(Vec<u64>, usize, String)>,
    save_review: Option<SaveReview>,
    copy_slots: Option<CopySlots>,
    xbox_steam: Option<XboxSteam>,
    sum_hits: Option<Vec<crate::fmt::sumfind::Sum>>,
    password_prompt: Option<String>,
    doc_note: String,
    pending_close: bool,
    bulk: Option<Bulk>,
    preset_save: Option<PresetSave>,
    preset_apply: Option<PresetApply>,
    disk_changed: bool,
    disk_seen: Option<Stamp>,
    stale_save: Option<(PathBuf, AfterSave)>,
    stale_ok: bool,
    model_from_baseline: bool,
}

impl Default for Tab {
    fn default() -> Self {
        Tab::Values
    }
}

/// Values copied from a save, waiting to be pasted into another (or the same) one.
pub(super) struct Clip {
    /// What was copied ("Gold", "Inventory (42 values)").
    pub what: String,
    /// The save it came from.
    pub from: String,
    pub values: Vec<(String, Value)>,
}

/// Tabs and the clipboard, kept in `App`.
#[derive(Default)]
pub(super) struct Tabs {
    /// One entry per tab; the entry at `active` is an empty stand-in (its state is in `App`).
    list: Vec<Parked>,
    pub active: usize,
    pub clip: Option<Clip>,
}

impl Tabs {
    pub fn new() -> Self {
        Self { list: vec![Parked::default()], ..Default::default() }
    }
}

impl App {
    pub(super) fn tab_count(&self) -> usize {
        self.tabs.list.len()
    }

    /// Browser version: whether a file just picked as `p` may be saved back through its handle.
    /// Only when opening it shows that file: not when another tab already has `p` open (that
    /// tab is shown instead) or the file on screen is `p` with unsaved changes (saving those
    /// first must not write them into the newly picked file).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn handle_may_follow(&self, p: &Path) -> bool {
        let elsewhere = (0..self.tab_count()).any(|i| i != self.tabs.active && self.tab_path(i) == Some(p));
        let here_unsaved = self.dirty && self.doc.as_ref().is_some_and(|d| d.path == p);
        !elsewhere && !here_unsaved
    }

    /// Browser version: gives the document that just opened from `p` (after `loads_before`
    /// files had been read) the handle `id` to save back through. False, and nothing given,
    /// when what is on screen isn't a fresh read of `p`: it failed to open, it waits behind
    /// "save changes?", or another tab was shown instead.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn attach_handle(&mut self, p: &Path, id: u64, loads_before: u64) -> bool {
        if self.loads == loads_before || self.loading.is_some() || self.pending_open.is_some() || self.dirty {
            return false;
        }
        match self.doc.as_mut() {
            Some(d) if d.path == p && d.handle.is_none() => {
                d.handle = Some(super::HandleId(id));
                true
            }
            _ => false,
        }
    }

    /// Any tab, shown or not, with unsaved changes.
    pub(super) fn any_dirty(&self) -> bool {
        self.dirty || self.tabs.list.iter().enumerate().any(|(i, p)| i != self.tabs.active && p.dirty)
    }

    fn tab_path(&self, i: usize) -> Option<&Path> {
        if i == self.tabs.active {
            self.doc.as_ref().map(|d| d.path.as_path())
        } else {
            self.tabs.list[i].doc.as_ref().map(|d| d.path.as_path())
        }
    }

    fn tab_dirty(&self, i: usize) -> bool {
        if i == self.tabs.active {
            self.dirty
        } else {
            self.tabs.list[i].dirty
        }
    }

    pub(super) fn switch_tab(&mut self, i: usize) {
        // A file being saved stays on screen until the save is done.
        if i == self.tabs.active || i >= self.tabs.list.len() || self.saving.is_some() {
            return;
        }
        // "Restore this backup?" was about the file in front.
        self.quick_restore = None;
        let mut list = std::mem::take(&mut self.tabs.list);
        self.swap_parked(&mut list[self.tabs.active]);
        self.swap_parked(&mut list[i]);
        self.tabs.list = list;
        self.tabs.active = i;
        // Cached lists of rows were worked out for the other file.
        self.disp_key = None;
        self.model_gen += 1;
        self.collapsed_gen += 1;
        self.edit_gen += 1;
        self.last_edit = None;
        if self.tab == Tab::Raw {
            self.sync_raw();
        }
        if let Some(d) = &self.doc {
            let name = file_name(&d.path);
            self.info(crate::i18n::trf("Showing {0}.", &[&name]));
        }
    }

    /// Adds an empty tab after the open one and shows it.
    pub(super) fn new_tab(&mut self) {
        let at = self.tabs.active + 1;
        self.tabs.list.insert(at, Parked::default());
        self.switch_tab(at);
    }

    /// Opens `path` in a tab: the tab that already has it, the open tab if it's empty,
    /// otherwise a new one.
    pub(super) fn open_in_tab(&mut self, path: PathBuf) {
        if self.saving.is_some() {
            return;
        }
        if let Some(i) = (0..self.tab_count()).find(|&i| i != self.tabs.active && self.tab_path(i) == Some(path.as_path())) {
            self.switch_tab(i);
            return;
        }
        if self.doc.is_some() && self.doc.as_ref().is_some_and(|d| d.path != path) {
            self.new_tab();
        }
        if self.dirty {
            self.pending_open = Some(path);
        } else {
            self.load_async(&path);
        }
    }

    /// Closes tab `i`, asking first if it has unsaved changes.
    pub(super) fn close_tab(&mut self, i: usize) {
        if self.saving.is_some() {
            return;
        }
        self.switch_tab(i);
        if self.dirty {
            // Asks "save before closing?" and then closes it (`close_file`).
            self.pending_close = true;
        } else {
            self.close_file();
        }
    }

    pub(super) fn drop_tab(&mut self, i: usize) {
        self.quick_restore = None;
        if self.tab_count() == 1 {
            // The last tab: back to the welcome page.
            let mut blank = Parked::default();
            self.swap_parked(&mut blank);
            self.disp_key = None;
            self.model_gen += 1;
            self.edit_gen += 1;
            return;
        }
        if i == self.tabs.active {
            self.switch_tab(if i + 1 < self.tab_count() { i + 1 } else { i - 1 });
        }
        self.tabs.list.remove(i);
        if self.tabs.active > i {
            self.tabs.active -= 1;
        }
    }

    /// The row of tabs above the file. Only the welcome page goes without it.
    pub(super) fn tab_strip(&mut self, ctx: &egui::Context) {
        // A phone's toolbar has the name of the one open save, and its menu opens another.
        let phone = crate::touch::on() && ctx.screen_rect().width() < PHONE_W;
        if self.tab_count() == 1 && (phone || self.doc.is_none()) {
            return;
        }
        let mut pick = None;
        let mut close = None;
        egui::TopBottomPanel::top("file_tabs").show(ctx, |ui| {
            ScrollArea::horizontal().id_salt("file_tabs_scroll").show_locked(ui, |ui| {
                ui.horizontal(|ui| {
                    for i in 0..self.tab_count() {
                        let name = self.tab_path(i).map(file_name).unwrap_or_else(|| tr("New tab").into());
                        let close_name = crate::i18n::trf("Close tab: {0}", &[&name]);
                        let text = if self.tab_dirty(i) { format!("\u{2022} {name}") } else { name };
                        let full = self.tab_path(i).map(|p| p.display().to_string()).unwrap_or_default();
                        ui.group(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let r = ui.selectable_label(i == self.tabs.active, text);
                            crate::theme::mark_selected(ui, &r, i == self.tabs.active);
                            let r = if full.is_empty() { r } else { r.on_hover_text(full) };
                            if r.clicked() {
                                pick = Some(i);
                            }
                            if r.middle_clicked() {
                                close = Some(i);
                            }
                            if widgets::symbol_button(ui, "\u{00D7}", &close_name, &crate::platform::keys(tr("Close this tab (Ctrl+W)"))).clicked() {
                                close = Some(i);
                            }
                        });
                    }
                    let tip = &crate::platform::keys(tr("Open another save in a new tab (Ctrl+T)"));
                    if widgets::named(ui.add(egui::Button::new("+").min_size(egui::vec2(crate::touch::target(), 0.0))), egui::WidgetType::Button, tip).on_hover_text(tip).clicked() {
                        pick = Some(usize::MAX);
                    }
                });
            });
        });
        match (pick, close) {
            (_, Some(i)) => self.close_tab(i),
            (Some(usize::MAX), _) => self.ask(Ask::Open, None, None),
            (Some(i), _) => self.switch_tab(i),
            _ => {}
        }
    }

    /// Ctrl+T, Ctrl+W, Ctrl+Tab and Ctrl+Shift+Tab.
    pub(super) fn tab_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        // A file being opened belongs to the tab showing now: stay on it until it's there.
        if self.loading.is_some() || self.saving.is_some() {
            return;
        }
        // A dialog is asking about the file in front: it stays in front until it is answered.
        if modal_shown(ctx) || self.quick_restore.is_some() {
            return;
        }
        // Cmd+Tab belongs to the system on a Mac, where tabs are switched with Ctrl.
        let switch = if cfg!(target_os = "macos") { Modifiers::CTRL } else { Modifiers::COMMAND };
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::T)) {
            self.ask(Ask::Open, None, None);
        }
        if self.doc.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W)) {
            self.close_clicked();
        }
        let n = self.tab_count();
        if n > 1 {
            if ctx.input_mut(|i| i.consume_key(switch | Modifiers::SHIFT, Key::Tab)) {
                self.switch_tab((self.tabs.active + n - 1) % n);
            } else if ctx.input_mut(|i| i.consume_key(switch, Key::Tab)) {
                self.switch_tab((self.tabs.active + 1) % n);
            }
        }
    }

    /// Before quitting with unsaved changes in a tab that isn't showing: show it, so the
    /// "save before closing?" question is about the file on screen.
    pub(super) fn show_first_dirty(&mut self) {
        if !self.dirty {
            if let Some(i) = (0..self.tab_count()).find(|&i| self.tab_dirty(i)) {
                self.switch_tab(i);
            }
        }
    }

    // ------------------------------------------------------------ copy and paste

    pub(super) fn copy_values(&mut self, what: String, values: Vec<(String, Value)>) {
        let Some(d) = &self.doc else { return };
        if values.is_empty() {
            return;
        }
        let from = file_name(&d.path);
        let n = values.len();
        self.ok(if n == 1 {
            crate::i18n::trf("Copied {0}. Open another save (or tab) and paste it there.", &[&what])
        } else {
            crate::i18n::trf("Copied {0} ({1} values). Open another save (or tab) and use Paste.", &[&what, &n])
        });
        self.tabs.clip = Some(Clip { what, from, values });
    }

    /// Writes `values` into the open save as one undo step. Values this save doesn't have,
    /// or can't store, are skipped. Returns (pasted, skipped).
    pub(super) fn paste_values(&mut self, values: &[(String, Value)]) -> (usize, usize) {
        let start = self.undo.len();
        let (mut pasted, mut skipped) = (0, 0);
        let mut ptrs = vec![];
        for (ptr, v) in values {
            let editable = match &self.doc {
                Some(Doc { content: Content::Tree(t), .. }) => t.editable.contains_key(ptr),
                Some(d) => root(&d.content).is_some_and(|r| r.pointer(ptr).is_some()),
                None => false,
            };
            if !editable {
                skipped += 1;
                continue;
            }
            match self.set_value(ptr, v.clone()) {
                Ok(Some((before, _))) => {
                    let derived = match &mut self.doc {
                        Some(Doc { content: Content::Tree(t), .. }) => t.take_derived(),
                        _ => vec![],
                    };
                    let after = self.doc.as_ref().and_then(|d| root(&d.content)).and_then(|r| r.pointer(ptr)).cloned().unwrap_or(v.clone());
                    if before != after || !derived.is_empty() {
                        ptrs.extend(derived.iter().map(|(p, _, _)| p.clone()));
                        ptrs.push(ptr.clone());
                        self.undo.push(Change::Value { ptr: ptr.clone(), before, after, extra: derived });
                        pasted += 1;
                    }
                }
                _ => skipped += 1,
            }
        }
        if pasted > 0 {
            self.group_undo_from(start);
            self.redo.clear();
            self.last_edit = None;
            for p in &ptrs {
                self.after_change(p);
            }
        }
        (pasted, skipped)
    }

    /// Pastes the clipboard into the open save at the same places it was copied from.
    pub(super) fn paste_clip(&mut self) {
        let Some(clip) = self.tabs.clip.take() else { return };
        let (pasted, skipped) = self.paste_values(&clip.values);
        let what = &clip.what;
        match (pasted, skipped) {
            (0, 0) => self.info(crate::i18n::trf("{0}: this save already has the same values.", &[what])),
            (0, _) => self.fail(crate::i18n::trf("{0} isn't in this save in the same place, so nothing was pasted.", &[what])),
            (_, 0) => self.ok(crate::i18n::trf("Pasted {0} from {1}. Save to keep it, or Undo.", &[what, &clip.from])),
            _ => self.ok(crate::i18n::trf("Values of {1} pasted from {2}: {0}. Not in this save, so left out: {3}.", &[&pasted, what, &clip.from, &skipped])),
        }
        self.tabs.clip = Some(clip);
    }

    /// Pastes a single copied value into `ptr` (any field, not only the one it came from).
    pub(super) fn paste_one_at(&mut self, ptr: &str) {
        let Some(v) = self.tabs.clip.as_ref().and_then(|c| (c.values.len() == 1).then(|| c.values[0].1.clone())) else { return };
        match self.paste_values(&[(ptr.to_string(), v)]) {
            (1.., _) => self.ok(tr("Pasted. Save to keep it, or Undo.")),
            (0, 0) => self.info(tr("That field already has this value.")),
            _ => self.fail(tr("This field can't take the copied value.")),
        }
    }

    /// The bar above the values that offers to paste what was copied.
    pub(super) fn clip_bar(&mut self, ui: &mut egui::Ui) {
        let Some(c) = &self.tabs.clip else { return };
        let n = c.values.len();
        let text = if n == 1 {
            crate::i18n::trf("Copied: {0} from {1}", &[&c.what, &c.from])
        } else {
            crate::i18n::trf("Copied: {0} ({1} values) from {2}", &[&c.what, &n, &c.from])
        };
        let mut paste = false;
        let mut clear = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(text).color(theme::fg(ui, theme::accent())));
            if ui
                .button(tr("Paste into this save"))
                .on_hover_text(tr("Writes the copied values to the same places in this save. One Undo takes it back."))
                .clicked()
            {
                paste = true;
            }
            if n == 1 {
                ui.weak(if crate::touch::on() { tr("or hold a value's name \u{203A} Paste here") } else { tr("or right-click a value \u{203A} Paste here") });
            }
            let tip = tr("Forget the copied values");
            if widgets::symbol_button(ui, "\u{00D7}", tip, tip).clicked() {
                clear = true;
            }
        });
        if paste {
            self.paste_clip();
        }
        if clear {
            self.tabs.clip = None;
        }
    }
}
