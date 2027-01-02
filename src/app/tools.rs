//! Tools for games the editor has no screen for: bulk edit in the Values list, presets (a set
//! of changes saved and replayed on another save), names from the hex view shared across
//! saves of a game, the guided value search and refining by itself when the game saves.

#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use crate::widgets::ComboNamed as _;
use crate::widgets::ListBox;
use crate::i18n::{tr, tr_any, trf};
use super::*;
use crate::presets::{ByteChange, Preset, ValueChange};
use crate::values_view::BulkOp;

/// Bulk edit in the Values tab: the ticked rows and what to do to them.
pub(super) struct Bulk {
    pub ticked: HashSet<usize>,
    pub op: BulkOp,
    pub arg: String,
    /// The Values list the ticks belong to (`App::model_gen`); a new list clears them.
    pub model_gen: u64,
}

/// The "Save these changes as a preset" dialog.
pub(super) struct PresetSave {
    pub preset: Preset,
    pub replace: bool,
}

/// The "Apply a preset" dialog.
pub(super) struct PresetApply {
    pub list: Vec<(PathBuf, Preset)>,
    pub picked: Option<usize>,
    /// A preset opened from a file outside the presets folder.
    pub opened: Option<Preset>,
    /// The preset in `list` waiting for "Delete this preset?" to be answered.
    pub confirm_delete: Option<usize>,
}

/// The "Use these names for every save of this game" dialog.
pub(super) struct ShareNames {
    pub game: String,
    pub by_ext: bool,
    pub by_magic: bool,
    pub by_size: bool,
    pub replace: bool,
}

/// The names read from a file, shown before any of them is added.
pub(super) struct NamesPreview {
    /// The save they were fitted to.
    pub save: PathBuf,
    pub file: String,
    pub game: String,
    pub add: BTreeMap<usize, OffsetLabel>,
    /// Left out: past the end of the save, and not readable.
    pub outside: usize,
    pub bad: usize,
}

/// What the buttons under the hex view's named values asked for.
pub(super) enum NamesAction {
    Share,
    Export,
    Import,
}

/// Where the game's issue tracker takes requests for new games.
pub(super) const REQUEST_GAME: &str = "https://github.com/Lucasifium/universal-save-editor/issues/new?title=Support%20for%20";

/// The last name in the path of a value.
fn last_name(ptr: &str) -> String {
    ptr.rsplit('/').next().unwrap_or("").replace("~1", "/").replace("~0", "~")
}

impl App {
    // ------------------------------------------------------------ bulk edit

    pub(super) fn bulk_ticked(&mut self) -> Option<&HashSet<usize>> {
        if self.bulk.as_ref().is_some_and(|b| b.model_gen != self.model_gen) {
            let b = self.bulk.as_mut().unwrap();
            b.ticked.clear();
            b.model_gen = self.model_gen;
        }
        self.bulk.as_ref().map(|b| &b.ticked)
    }

    pub(super) fn bulk_toggle(&mut self, rows: Vec<usize>) {
        let Some(b) = &mut self.bulk else { return };
        for i in rows {
            if !b.ticked.remove(&i) {
                b.ticked.insert(i);
            }
        }
    }

    /// The bar under the search box while bulk edit is on.
    pub(super) fn bulk_bar(&mut self, ui: &mut egui::Ui, now: f64) {
        let Some(b) = &mut self.bulk else { return };
        let shown: Vec<usize> =
            self.disp.iter().filter_map(|d| if let Disp::Item(i) = d { Some(*i) } else { None }).filter(|&i| self.model.rows[i].editable).collect();
        let mut apply = false;
        let mut close = false;
        theme::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("Bulk edit")).strong());
                ui.label(trf("{0} ticked", &[&b.ticked.len()]));
                if crate::widgets::small_button(ui, trf("Tick all shown ({0})", &[&shown.len()])).on_hover_text(tr("Ticks every editable value in the list below. Search first to pick a group, e.g. \u{201C}count\u{201D} or a section's name.")).clicked() {
                    b.ticked.extend(shown.iter().copied());
                }
                if !b.ticked.is_empty() && crate::widgets::small_button(ui, tr("Untick all")).clicked() {
                    b.ticked.clear();
                }
                ui.separator();
                egui::ComboBox::from_id_salt("bulk_op").selected_text(b.op.name()).width(100.0).show_named(ui, b.op.name(), |ui| {
                    for op in BulkOp::ALL {
                        ui.selectable_value(&mut b.op, op, op.name());
                    }
                });
                let hint = match b.op {
                    BulkOp::Set => "99",
                    BulkOp::Add => "100 or -100",
                    BulkOp::Multiply => "2",
                };
                let r = ui.add(crate::widgets::line_edit(&mut b.arg).hint_text(hint).desired_width(90.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ready = !b.ticked.is_empty() && !b.arg.trim().is_empty();
                if ui.add_enabled(ready, egui::Button::new(tr("Apply"))).on_hover_text(tr("Changes every ticked value; one Undo puts them all back")).clicked() || (enter && ready) {
                    apply = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::small_button(ui, tr("Done")).clicked() {
                        close = true;
                    }
                });
            });
        });
        if apply {
            self.apply_bulk(now);
        }
        if close {
            self.bulk = None;
        }
    }

    fn apply_bulk(&mut self, now: f64) {
        let Some(b) = &self.bulk else { return };
        let (op, arg) = (b.op, b.arg.clone());
        let mut rows: Vec<usize> = b.ticked.iter().copied().collect();
        rows.sort_unstable();
        let start = self.undo.len();
        let (mut changed, mut skipped, mut refused, mut made) = (0, 0, Vec::new(), vec![]);
        for i in rows {
            let Some(row) = self.model.rows.get(i) else { continue };
            let (ptr, name) = (self.model.ptr(i), row.name().to_string());
            let Some(cur) = self.doc.as_ref().and_then(|d| root(&d.content)).and_then(|r| r.pointer(&ptr)).cloned() else { continue };
            match values_view::bulk_value(&cur, op, &arg) {
                Ok(Some(v)) => match self.try_edit(ptr.clone(), v.clone(), now) {
                    Ok(true) => made.push((ptr, v)),
                    Ok(false) => {}
                    Err(e) => refused.push(format!("{name} ({e})")),
                },
                Ok(None) => skipped += 1,
                Err(e) => return self.fail(trf("Bulk edit: {0}.", &[&e])),
            }
            // Each value is its own edit, not merged with the one before.
            self.last_edit = None;
        }
        changed += made.len();
        let full = self.keep_what_fits(start, None, made, now);
        changed -= full.len();
        refused.extend(full.iter().map(|(p, e)| format!("{} ({e})", last_name(p))));
        self.group_undo_from(start);
        let mut msg = if changed == 1 { tr("Bulk edit changed 1 value.").to_string() } else { trf("Bulk edit changed {0} values.", &[&changed]) };
        if skipped > 0 {
            msg.push(' ');
            msg.push_str(&trf("{0} of another kind left alone (a number changes only numbers; true or false only switches; other text only text).", &[&skipped]));
        }
        if refused.is_empty() {
            self.ok(msg);
        } else {
            let n = refused.len();
            refused.truncate(3);
            let list = format!("{}{}", refused.join("; "), if n > 3 { "\u{2026}" } else { "" });
            self.fail(trf("{0} {1} not changed, the save can't hold that: {2}", &[&msg, &n, &list]));
        }
    }

    // ------------------------------------------------------------ change list as text, presets

    /// What kind of save is open, in words ("Diablo II character"), for presets and the
    /// shared change list.
    fn save_kind(&self) -> String {
        self.doc.as_ref().map(|d| friendly_kind(&d.layers, &d.content)).unwrap_or_default()
    }

    /// The unsaved changes as plain text, for pasting into a message or a forum post.
    pub(super) fn copy_changes(&mut self, ctx: &egui::Context) {
        let lines = self.review_lines();
        if lines.is_empty() {
            return self.info(tr("No changes to copy yet."));
        }
        let mut text = format!("{}\n", trf("Changes to a {0} save:", &[&self.save_kind()]));
        for l in &lines {
            text.push_str(&format!("- {}\n", l.plain()));
        }
        ctx.copy_text(text);
        self.ok(if lines.len() == 1 { tr("Copied 1 change as text.").to_string() } else { trf("Copied {0} changes as text.", &[&lines.len()]) });
    }

    /// The unsaved changes as a preset.
    fn preset_from_changes(&self) -> Preset {
        let mut p = Preset { name: String::new(), game: self.save_kind(), ..Default::default() };
        let Some(d) = &self.doc else { return p };
        match (&d.content, &d.baseline) {
            (Content::Binary(cur), Content::Binary(base)) => {
                for (s, e) in byte_ranges(cur, base) {
                    let name = self.hex.labels.get(&s).map(|l| l.name.clone()).unwrap_or(format!("Offset 0x{s:X}"));
                    p.bytes.push(ByteChange { offset: s, name, bytes: cur[s..e].to_vec() });
                }
            }
            (c, b) => {
                let (Some(cv), Some(bv)) = (root(c), root(b)) else { return p };
                for ptr in self.touched.iter() {
                    // The whole document (a Raw JSON edit) is no use on another save.
                    if ptr.is_empty() || cv.pointer(ptr) == bv.pointer(ptr) {
                        continue;
                    }
                    let Some(v) = cv.pointer(ptr).filter(|v| !v.is_object() && !v.is_array()) else { continue };
                    let name = match self.model.by_ptr.get(ptr.as_str()) {
                        Some(&i) => {
                            let (context, name) = (self.model.context(i), self.model.rows[i].name());
                            if context.is_empty() { name.to_string() } else { format!("{context} \u{203A} {name}") }
                        }
                        None => ptr.clone(),
                    };
                    p.values.push(ValueChange { path: ptr.clone(), name, value: v.clone(), at_least: false });
                }
            }
        }
        p
    }

    pub(super) fn start_preset_save(&mut self) {
        let preset = self.preset_from_changes();
        if preset.is_empty() {
            return self.info(tr("Make some changes first: a preset keeps the changes you made, to make them again on another save."));
        }
        self.preset_save = Some(PresetSave { preset, replace: false });
    }

    pub(super) fn preset_save_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut ps) = self.preset_save.take() else { return };
        let mut choice = None;
        modal(ctx, tr("Save changes as a preset"), |ui| {
            ui.label(if ps.preset.len() == 1 { trf("Keeps this {0} change to make again on another save or slot of this game:", &[&ps.preset.len()]) } else { trf("Keeps these {0} changes to make again on another save or slot of this game:", &[&ps.preset.len()]) });
            ScrollArea::vertical().show_list_fit(ui, "tools_list1", 180.0, |ui| {
                for l in ps.preset.lines() {
                    ui.weak(l);
                }
            });
            ui.add_space(6.0);
            let r = ui.add(crate::widgets::line_edit(&mut ps.preset.name).hint_text(tr("for example: max gold and potions")).desired_width(300.0));
            r.request_focus();
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                choice = Some(true);
            }
            if !WEB {
                crate::widgets::checkbox(ui, &mut ps.replace, tr("Replace a preset with the same name"));
            } else {
                ui.weak(tr("Your browser downloads the preset; open it again with Apply preset."));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let ok = !ps.preset.name.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new(RichText::new(tr("Save preset")).color(theme::on_accent())).fill(theme::accent())).clicked() {
                    choice = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) if !ps.preset.name.trim().is_empty() => {
                ps.preset.name = ps.preset.name.trim().to_string();
                #[cfg(not(target_arch = "wasm32"))]
                match crate::presets::keep(&ps.preset, ps.replace) {
                    Ok(_) => self.ok(trf("Saved the preset \u{201C}{0}\u{201D}. Use Tools \u{203A} Presets \u{203A} Apply a preset on another save.", &[&ps.preset.name])),
                    Err(e) => {
                        self.fail(trf("Couldn't save the preset: {0}.", &[&e]));
                        self.preset_save = Some(ps);
                    }
                }
                #[cfg(target_arch = "wasm32")]
                match crate::web::download(&crate::presets::file_name(&ps.preset.name), ps.preset.to_json().as_bytes()) {
                    Ok(()) => self.ok(tr("Your browser downloaded the preset.")),
                    Err(e) => self.fail(trf("Couldn't hand over the preset: {0}", &[&e])),
                }
            }
            Some(_) => {}
            None => self.preset_save = Some(ps),
        }
    }

    pub(super) fn start_preset_apply(&mut self) {
        let mut list = crate::presets::list();
        list.extend(crate::presets::built_in().into_iter().map(|p| (PathBuf::new(), p)));
        // The ones this save has values for come first.
        if let Some(r) = self.doc.as_ref().and_then(|d| root(&d.content)) {
            list.sort_by_key(|(_, p)| p.found_in(r) == 0);
        }
        let picked = (!list.is_empty()).then_some(0);
        self.preset_apply = Some(PresetApply { list, picked, opened: None, confirm_delete: None });
        if WEB {
            self.ask(Ask::PresetFile, None, None);
        }
    }

    /// Tools › Presets › Open a preset file: choose a file, then see what it holds in the
    /// Apply dialog.
    pub(super) fn start_preset_open(&mut self) {
        if self.preset_apply.is_none() {
            self.start_preset_apply();
            if WEB {
                return;
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let dir = crate::presets::dir().filter(|d| d.is_dir());
        #[cfg(target_arch = "wasm32")]
        let dir = None;
        self.ask(Ask::PresetFile, dir, None);
    }

    /// A preset file picked with "Open a preset file".
    pub(super) fn open_preset_file(&mut self, p: &Path) {
        let text = match crate::vfs::read_to_string(p) {
            Ok(t) => t,
            Err(e) => return self.fail(trf("Couldn't read {0}: {1}", &[&file_name(p), &e])),
        };
        match Preset::from_json(&text) {
            Ok(preset) => {
                let pa = self.preset_apply.get_or_insert_with(|| PresetApply { list: vec![], picked: None, opened: None, confirm_delete: None });
                pa.opened = Some(preset);
                pa.picked = None;
            }
            Err(e) => self.fail(trf("{0} isn't a preset: {1}.", &[&file_name(p), &e])),
        }
    }

    pub(super) fn preset_apply_dialog(&mut self, ctx: &egui::Context, now: f64) {
        let Some(mut pa) = self.preset_apply.take() else { return };
        if let Some(i) = pa.confirm_delete.filter(|&i| i < pa.list.len()) {
            self.preset_delete_dialog(ctx, &mut pa, i);
            self.preset_apply = Some(pa);
            return;
        }
        pa.confirm_delete = None;
        let kind = self.save_kind();
        let mut apply: Option<Preset> = None;
        let mut close = false;
        let mut open_file = false;
        let mut ask_delete: Option<usize> = None;
        modal(ctx, tr("Apply a preset"), |ui| {
            ui.set_max_width(fit(ctx, 540.0));
            if pa.list.is_empty() && pa.opened.is_none() {
                ui.label(tr("No presets yet."));
                ui.weak(tr("Make some changes, then use Save changes as a preset (in the Changes panel or Tools \u{203A} Presets). Presets shared by others open with Open a preset file."));
            }
            if !pa.list.is_empty() {
                ScrollArea::vertical().show_list_fit(ui, "preset_list", 200.0, |ui| {
                    for (i, (_, p)) in pa.list.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let text = if p.len() == 1 { trf("{0}  ({1} change)", &[&p.name, &p.len()]) } else { trf("{0}  ({1} changes)", &[&p.name, &p.len()]) };
                            let hover = if p.built_in {
                                tr("Ready-made preset that comes with the program. It only raises numbers the save already has.").to_string()
                            } else {
                                trf("Made on a {0} save", &[&p.game])
                            };
                            if ui.selectable_label(pa.picked == Some(i) && pa.opened.is_none(), text).on_hover_text(hover).clicked() {
                                pa.picked = Some(i);
                                pa.opened = None;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if p.built_in {
                                    ui.weak(tr("built in"));
                                } else if crate::widgets::small_button(ui, tr("Delete preset")).on_hover_text(tr("Delete this preset (saves are not changed)")).clicked() {
                                    ask_delete = Some(i);
                                }
                            });
                        });
                    }
                });
            }
            let mut nothing = false;
            let chosen = pa.opened.as_ref().or_else(|| pa.picked.and_then(|i| pa.list.get(i)).map(|(_, p)| p));
            if let Some(p) = chosen {
                ui.separator();
                ui.label(RichText::new(&p.name).strong());
                if let Some(r) = self.doc.as_ref().and_then(|d| root(&d.content)) {
                    if p.found_in(r) == 0 && !(p.values.is_empty() && p.bytes.is_empty()) {
                        nothing = true;
                        ui.colored_label(theme::fg(ui, theme::ERR), tr("Nothing in this save matches this preset, so applying it changes nothing."));
                    }
                }
                if !p.game.is_empty() && p.game != kind {
                    ui.colored_label(theme::fg(ui, theme::ERR), trf("Made on a {0} save; this one is a {1} save. Only the values found here are changed.", &[&p.game, &kind]));
                }
                ScrollArea::vertical().show_list_fit(ui, "preset_lines", 160.0, |ui| {
                    for l in p.lines() {
                        ui.weak(l);
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let ok = chosen.is_some() && !nothing && self.doc.is_some();
                if ui.add_enabled(ok, egui::Button::new(RichText::new(tr("Apply")).color(theme::on_accent())).fill(theme::accent())).clicked() {
                    apply = chosen.cloned();
                }
                if ui.button(tr("Open a preset file\u{2026}")).clicked() {
                    open_file = true;
                }
                #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
                if let Some(d) = crate::presets::dir().filter(|d| d.is_dir()) {
                    if ui.button(tr("Presets folder")).clicked() {
                        crate::platform::reveal(&d);
                    }
                }
                if ui.button(tr("Close")).clicked() {
                    close = true;
                }
            });
        });
        if ask_delete.is_some() {
            pa.confirm_delete = ask_delete;
        }
        if let Some(p) = apply {
            self.apply_preset(&p, now);
            return;
        }
        if close {
            return;
        }
        self.preset_apply = Some(pa);
        if open_file {
            #[cfg(not(target_arch = "wasm32"))]
            let dir = crate::presets::dir().filter(|d| d.is_dir());
            #[cfg(target_arch = "wasm32")]
            let dir = None;
            self.ask(Ask::PresetFile, dir, None);
        }
    }

    /// "Delete this preset?" over the preset list: Delete permanently / Cancel. Focus starts on
    /// Cancel; Cancel and Escape go back to the list with the file left alone.
    fn preset_delete_dialog(&mut self, ctx: &egui::Context, pa: &mut PresetApply, i: usize) {
        let mut choice = None;
        modal(ctx, tr("Delete this preset?"), |ui| {
            ui.set_max_width(fit(ctx, 460.0));
            ui.label(trf("The preset \u{201C}{0}\u{201D} will be deleted. This can't be undone.", &[&pa.list[i].1.name]));
            ui.weak(tr("Your saves are not changed."));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let delete = ui.button(tr("Delete permanently"));
                if delete.clicked() {
                    choice = Some(true);
                }
                let cancel = safe_choice(ui.button(tr("Cancel")));
                if cancel.clicked() {
                    choice = Some(false);
                }
                tab_ring(&delete, &cancel);
            });
        });
        match choice {
            Some(true) => {
                pa.confirm_delete = None;
                let (path, p) = pa.list.remove(i);
                match crate::vfs::remove_file(&path) {
                    Ok(()) => self.ok(trf("Deleted the preset \u{201C}{0}\u{201D}.", &[&p.name])),
                    Err(e) => {
                        self.fail(trf("Couldn't delete the preset: {0}", &[&e]));
                        pa.list.insert(i, (path, p));
                    }
                }
                pa.picked = None;
            }
            Some(false) => pa.confirm_delete = None,
            None => {}
        }
    }

    fn apply_preset(&mut self, p: &Preset, now: f64) {
        let start = self.undo.len();
        let (mut changed, mut missing, mut refused, mut made) = (0usize, 0usize, Vec::new(), vec![]);
        let binary = matches!(self.doc.as_ref().map(|d| &d.content), Some(Content::Binary(_)));
        if binary {
            let len = match self.doc.as_ref().map(|d| &d.content) {
                Some(Content::Binary(b)) => b.len(),
                _ => 0,
            };
            for c in &p.bytes {
                if c.offset + c.bytes.len() > len {
                    missing += 1;
                    continue;
                }
                self.apply_bytes(c.offset, c.bytes.clone());
                changed += 1;
            }
            missing += p.values.len();
        } else {
            let (todo, gone) = match self.doc.as_ref().and_then(|d| root(&d.content)) {
                Some(r) => crate::presets::resolve(&p.values, r),
                None => (vec![], p.values.len()),
            };
            missing += gone;
            for c in todo {
                match self.try_edit(c.path.clone(), c.value.clone(), now) {
                    Ok(true) => made.push((c.path.clone(), c.value.clone())),
                    Ok(false) => {}
                    Err(e) => refused.push(format!("{} ({e})", c.name)),
                }
                self.last_edit = None;
            }
            missing += p.bytes.len();
            changed += made.len();
            let full = self.keep_what_fits(start, None, made, now);
            changed -= full.len();
            refused.extend(full.iter().map(|(p, e)| format!("{} ({e})", last_name(p))));
            if refused.len() > 20 {
                refused.truncate(20);
                refused.push("\u{2026}".into());
            }
        }
        self.group_undo_from(start);
        let mut msg = if changed == 1 { trf("Applied \u{201C}{0}\u{201D}: 1 value changed.", &[&p.name]) } else { trf("Applied \u{201C}{0}\u{201D}: {1} values changed.", &[&p.name, &changed]) };
        if missing > 0 {
            msg.push(' ');
            msg.push_str(&trf("{0} not in this save, left out.", &[&missing]));
        }
        if changed > 0 {
            msg.push(' ');
            msg.push_str(tr("Review them in the Changes panel, then save."));
            self.show_changes = true;
        }
        if refused.is_empty() {
            self.ok(msg);
        } else {
            self.fail(trf("{0} Not changed: {1}.", &[&msg, &refused.join("; ")]));
        }
    }

    // ------------------------------------------------------------ names shared across saves

    /// Asks for the game's name before exporting. It starts as the listed game the save's
    /// folder belongs to, if any, and is never taken from the file or folder names themselves.
    pub(super) fn start_export_names(&mut self) {
        let game = self.doc.as_ref().and_then(|d| crate::game_match::by_path(&d.path)).map(|g| g.name.to_string()).unwrap_or_default();
        self.names_export = Some(game);
    }

    pub(super) fn export_names_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut game) = self.names_export.take() else { return };
        let mut choice = None;
        modal(ctx, tr("Export names"), |ui| {
            ui.set_max_width(fit(ctx, 440.0));
            ui.label(tr("The file holds the game\u{2019}s name and each name with its place, type and note. Nothing from your save goes into it."));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(tr("Game"));
                ui.add(TextEdit::singleline(&mut game).hint_text(tr("the game's name")).desired_width(260.0));
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let export = ui.add(egui::Button::new(RichText::new(tr("Export\u{2026}")).color(theme::on_accent())).fill(theme::accent()));
                if export.clicked() {
                    choice = Some(true);
                }
                let cancel = ui.button(tr("Cancel"));
                if cancel.clicked() {
                    choice = Some(false);
                }
                tab_ring(&export, &cancel);
            });
        });
        match choice {
            Some(true) => {
                let game = crate::namefile::clean(&game, crate::namefile::MAX_GAME);
                let stem = crate::presets::file_name(&game);
                let name = if game.is_empty() { "names.json".to_string() } else { format!("{} names.json", stem.trim_end_matches(".json")) }; // i18n-ok: file name
                self.names_game = game;
                self.ask(Ask::ExportNames, None, Some(name));
            }
            Some(false) => {}
            None => self.names_export = Some(game),
        }
    }

    pub(super) fn export_names(&mut self, dest: &Path) {
        // A names file in place of the save itself is a file the game can't load.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(doc) = &self.doc {
            let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            if real(dest) == real(&doc.path) {
                return self.fail(tr("That is the save that is open. Export the names under another name."));
            }
        }
        let text = crate::namefile::write(&self.names_game, &self.hex.labels);
        #[cfg(target_arch = "wasm32")]
        let r = crate::web::download(&file_name(dest), text.as_bytes());
        #[cfg(not(target_arch = "wasm32"))]
        let r = crate::backups::take(dest)
            .map_err(|e| trf("{0} is already there and couldn't be backed up first ({1}), so it wasn't replaced.", &[&file_name(dest), &e]))
            .and_then(|_| super::saving::write_in_place(dest, text.as_bytes()));
        let n = self.hex.labels.len();
        match r {
            Ok(()) => self.ok(if n == 1 { trf("Exported 1 name to {0}.", &[&file_name(dest)]) } else { trf("Exported {0} names to {1}.", &[&n, &file_name(dest)]) }),
            Err(e) => self.fail(trf("Couldn't export the names: {0}", &[&e])),
        }
    }

    /// Reads a names file and shows what it would add. Nothing changes until that is accepted.
    pub(super) fn import_names(&mut self, src: &Path) {
        let file = file_name(src);
        let Some((save, len)) = self.doc.as_ref().and_then(|d| match &d.content {
            Content::Binary(b) => Some((d.path.clone(), b.len())),
            _ => None,
        }) else {
            return;
        };
        if crate::vfs::len(src).is_some_and(|n| n > crate::namefile::MAX_BYTES) {
            return self.fail(trf("{0} has no names to import: {1}.", &[&file, &tr("the file is larger than 1 MB")]));
        }
        let text = match crate::vfs::read_to_string(src) {
            Ok(t) => t,
            Err(e) => return self.fail(trf("Couldn't read {0}: {1}", &[&file, &io_reason(&e)])),
        };
        let mut read = match crate::namefile::read(&text) {
            Ok(r) => r,
            Err(e) => return self.fail(trf("{0} has no names to import: {1}.", &[&file, &tr_any(e)])),
        };
        let outside = crate::namefile::keep_inside(&mut read.names, len);
        if read.names.is_empty() {
            return self.fail(trf("None of the names in {0} fit inside this file.", &[&file]));
        }
        self.names_preview = Some(NamesPreview { save, file, game: read.game, add: read.names, outside, bad: read.bad });
    }

    pub(super) fn import_names_dialog(&mut self, ctx: &egui::Context) {
        let Some(p) = self.names_preview.take() else { return };
        if !self.doc.as_ref().is_some_and(|d| d.path == p.save) {
            return;
        }
        let mut choice = None;
        modal(ctx, tr("Import names"), |ui| {
            ui.set_max_width(fit(ctx, 460.0));
            ui.label(trf("These names from {0} will be added. The save itself is not changed.", &[&p.file]));
            if !p.game.is_empty() {
                ui.label(trf("Made for: {0}", &[&p.game]));
            }
            ui.add_space(4.0);
            ScrollArea::vertical().auto_shrink([false, true]).show_list(ui, "names_preview", 240.0, |ui| {
                for (&at, l) in &p.add {
                    let mut line = format!("{}  \u{00B7}  0x{at:X}  \u{00B7}  {}", l.name, l.ty.name());
                    if let Some(old) = self.hex.labels.get(&at).filter(|old| old.name != l.name) {
                        line.push_str("  \u{00B7}  ");
                        line.push_str(&trf("replaces \u{201C}{0}\u{201D}", &[&old.name]));
                    }
                    ui.add(egui::Label::new(line).wrap());
                    if !l.note.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&l.note).weak().size(theme::size::CAPTION)).wrap());
                    }
                }
            });
            if p.outside > 0 {
                ui.weak(trf("Left out, past the end of this file: {0}", &[&p.outside]));
            }
            if p.bad > 0 {
                ui.weak(trf("Left out, couldn\u{2019}t be read: {0}", &[&p.bad]));
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let add = ui.add(egui::Button::new(RichText::new(tr("Add names")).color(theme::on_accent())).fill(theme::accent()));
                if add.clicked() {
                    choice = Some(true);
                }
                let cancel = safe_choice(ui.button(tr("Cancel")));
                if cancel.clicked() {
                    choice = Some(false);
                }
                tab_ring(&add, &cancel);
            });
        });
        match choice {
            Some(true) => {
                let added = p.add.len();
                self.hex.labels.extend(p.add);
                self.ok(if added == 1 { tr("Imported 1 name.").to_string() } else { trf("Imported {0} names.", &[&added]) });
                self.save_labels();
            }
            Some(false) => {}
            None => self.names_preview = Some(p),
        }
    }

    pub(super) fn start_share_names(&mut self) {
        let game = self.doc.as_ref().and_then(|d| d.path.parent()).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.share_names = Some(ShareNames { game, by_ext: true, by_magic: true, by_size: false, replace: false });
    }

    /// The first bytes of the file, when they look like a fixed header worth matching on.
    fn header_bytes(data: &[u8]) -> Option<Vec<u8>> {
        let h = data.get(..4)?;
        (h.iter().any(|&b| b != 0) && h.iter().any(|&b| b != 0xFF)).then(|| h.to_vec())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn share_names_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut sn) = self.share_names.take() else { return };
        let Some(d) = &self.doc else { return };
        let Content::Binary(data) = &d.content else { return };
        let ext = d.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let magic = Self::header_bytes(data);
        let size = data.len();
        let sum = d.opts.sum.or_else(|| d.layers.iter().find_map(|l| if let Layer::Sum(s) = l { Some(*s) } else { None }));
        let mut choice = None;
        modal(ctx, tr("Use these names for every save of this game"), |ui| {
            ui.set_max_width(fit(ctx, 440.0));
            ui.label(tr("Makes a template from your names, so every save of the game opens with these values listed by name, ready to change. Use View \u{203A} Show decoded data as hex to find more values later."));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(tr("Game"));
                ui.add(crate::widgets::line_edit(&mut sn.game).hint_text(tr("the game's name")).desired_width(260.0));
            });
            ui.add_space(4.0);
            ui.label(tr("Recognise its saves by:"));
            ui.add_enabled_ui(!ext.is_empty(), |ui| crate::widgets::checkbox(ui, &mut sn.by_ext, trf("the file extension (.{0})", &[&ext])));
            if let Some(m) = &magic {
                let hex: Vec<String> = m.iter().map(|b| format!("{b:02X}")).collect();
                crate::widgets::checkbox(ui, &mut sn.by_magic, trf("the first bytes ({0})", &[&hex.join(" ")]));
            }
            crate::widgets::checkbox(ui, &mut sn.by_size, trf("the exact size ({0})", &[&human_size(size)])).on_hover_text(tr("Only if every save of the game is the same size"));
            if let Some(s) = sum {
                ui.weak(trf("The checksum you set ({0}) is kept fixed too.", &[&s.describe()]));
            }
            crate::widgets::checkbox(ui, &mut sn.replace, tr("Replace a template with the same name"));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new(tr("Make template")).color(theme::on_accent())).fill(theme::accent())).clicked() {
                    choice = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => {
                let by = crate::fmt::template::MatchBy {
                    extension: (sn.by_ext && !ext.is_empty()).then(|| ext.clone()),
                    magic: if sn.by_magic { magic.map(|m| (0, m)) } else { None },
                    size: sn.by_size.then_some(size),
                };
                let types: Vec<(usize, String, &'static str)> = self.hex.labels.iter().map(|(o, l)| (*o, l.name.clone(), l.ty.name())).collect();
                let named: Vec<crate::fmt::template::Named> = types.iter().map(|(at, name, ty)| crate::fmt::template::Named { at: *at, name, ty }).collect();
                let made = crate::fmt::template::from_names(&sn.game, &named, self.hex.big_endian, &by, sum)
                    .and_then(|(text, skipped)| crate::fmt::template::keep(&sn.game, &text, sn.replace).map(|p| (p, skipped)));
                match made {
                    Ok((p, skipped)) => {
                        let mut msg = trf("Made the template {0}: saves of {1} now open with your names.", &[&file_name(&p), &sn.game.trim()]);
                        if !skipped.is_empty() {
                            msg.push(' ');
                            msg.push_str(&trf("Left out (text, i8, i64 and f64 can't go in a template): {0}.", &[&skipped.join(", ")]));
                        }
                        if !self.dirty {
                            self.reopen_with(|_| {});
                        }
                        self.ok(msg);
                    }
                    Err(e) => {
                        self.fail(trf("Couldn't make the template: {0}.", &[&e]));
                        self.share_names = Some(sn);
                    }
                }
            }
            Some(false) => {}
            None => self.share_names = Some(sn),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn share_names_dialog(&mut self, _ctx: &egui::Context) {
        self.share_names = None;
    }

    /// The buttons under the named values in the hex view.
    pub(super) fn names_buttons(ui: &mut egui::Ui, has_names: bool) -> Option<NamesAction> {
        let mut out = None;
        ui.horizontal_wrapped(|ui| {
            if !WEB
                && ui
                    .add_enabled(has_names, egui::Button::new(tr("Use for every save\u{2026}")))
                    .on_hover_text(tr("Make a template from these names, so every save of this game opens with them listed"))
                    .clicked()
            {
                out = Some(NamesAction::Share);
            }
            if ui.add_enabled(has_names, egui::Button::new(tr("Export names\u{2026}"))).on_hover_text(tr("Save these names to a file to share or keep")).clicked() {
                out = Some(NamesAction::Export);
            }
            if ui.button(tr("Import names\u{2026}")).on_hover_text(tr("Add names from a file someone shared (exported names or a template)")).clicked() {
                out = Some(NamesAction::Import);
            }
        });
        out
    }

    // ------------------------------------------------------------ guided value search

    /// The step-by-step card at the top of the hex view's tools.
    pub(super) fn guide_card(ui: &mut egui::Ui, h: &mut HexState, hide: &mut bool) {
        let step = h.guide_step();
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::theme::panel_title(tr("Find a value, step by step")));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::small_button(ui, tr("Hide")).on_hover_text(tr("Bring it back from Value search")).clicked() {
                        *hide = true;
                    }
                });
            });
            let left = h.found();
            let steps: [(&str, String); 4] = [
                (tr("Search"), tr("In the game, look at a number you want to change (gold, ammo, a stat) and save. Type it in Value search below and press Search.").into()),
                (
                    tr("Narrow it down"),
                    if h.all_locations {
                        tr("Every location is in play. Make the value go up or down in the game, save, then pick Increased or Decreased and press Refine.").into()
                    } else {
                        trf("{0} places hold that number. Change it in the game (spend or earn some), save, type the new number and press Refine. Repeat until a few are left. Have an older save with another number? Type that number and press Refine with another save.", &[&left])
                    },
                ),
                (
                    tr("Name it"),
                    trf("{0} left. Click one to select it, then type a name under Named values and press Add; the name is remembered for this file. To narrow them further, change the number in the game again and Refine.", &[&left]),
                ),
                (tr("Change it"), crate::platform::keys(tr("Type the new number next to its name and press Set, then save with Ctrl+S. Load the save in the game to check.")).into()),
            ];
            for (i, (title, text)) in steps.iter().enumerate() {
                let n = i + 1;
                let current = n == step;
                ui.horizontal_top(|ui| {
                    let badge = RichText::new(format!(" {n} ")).monospace();
                    let badge = if current { badge.color(theme::on_accent()).background_color(theme::accent()) } else { badge.weak() };
                    ui.label(badge);
                    ui.vertical(|ui| {
                        if current {
                            ui.label(RichText::new(*title).strong());
                            ui.label(text.as_str());
                        } else {
                            ui.weak(*title);
                        }
                    });
                });
            }
            if (step == 2 || step == 3) && !WEB {
                crate::widgets::checkbox(ui, &mut h.auto_refine, tr("Refine by itself each time the game saves"))
                    .on_hover_text(tr("Watches the file and refines with the test chosen in Value search as soon as the game writes it again"));
            }
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.weak(tr("No luck? Untick Aligned or try Big-endian. A game can also keep its number multiplied or hidden: start with Unknown starting value instead, or"));
                crate::touch::hyperlink_to(ui, tr("ask for this game"), REQUEST_GAME);
            });
        });
    }

    // ------------------------------------------------------------ refine when the game saves

    /// The file's modified time (ms) and size, for noticing when the game writes it again.
    #[cfg(not(target_arch = "wasm32"))]
    fn file_stamp(p: &Path) -> Option<(u128, u64)> {
        let m = std::fs::metadata(p).ok()?;
        let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        Some((t, m.len()))
    }

    /// With "Refine by itself" on, looks at the file about once a second and refines once the
    /// game has finished writing a new copy.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn poll_auto_refine(&mut self, ctx: &egui::Context, now: f64) {
        let scanning = self.hex.scanning();
        let Some(path) = self.doc.as_ref().filter(|d| matches!(d.content, Content::Binary(_))).map(|d| d.path.clone()) else { return };
        if !self.hex.auto_refine || !scanning {
            self.hex.watch = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        if now - self.hex.watch_checked < 1.0 {
            return;
        }
        self.hex.watch_checked = now;
        let Some(stamp) = Self::file_stamp(&path) else { return };
        let Some(seen) = self.hex.watch else {
            self.hex.watch = Some(stamp);
            return;
        };
        if stamp == seen {
            return;
        }
        // Wait until the game has finished writing: the time must be at least a second old.
        let age = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0).saturating_sub(stamp.0);
        if age < 1000 {
            return;
        }
        self.hex.watch = Some(stamp);
        if self.dirty {
            self.hex.auto_refine = false;
            return self.fail(tr("The game saved, but you have unsaved changes here, so refining stopped. Revert or save them, then refine."));
        }
        self.refine_from_disk();
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn poll_auto_refine(&mut self, _ctx: &egui::Context, _now: f64) {}
}
