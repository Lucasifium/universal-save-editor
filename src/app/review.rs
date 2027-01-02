//! The "Save changes?" dialog: the last look before a save is written. Each change has a tick
//! box; a change unticked there is put back before saving (Undo brings it back afterwards).

use super::*;

/// What putting a line back means.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Undo {
    /// A value, put back to the file's.
    Value(String),
    /// A run of bytes `start..end`.
    Bytes(usize, usize),
    /// Can't be dropped on its own (a text or Raw JSON edit): saved or cancelled as a whole.
    Whole,
}

/// One line of the dialog.
pub(super) struct Line {
    pub text: String,
    /// For a value: where it is, its old and its new value, drawn the way the Changes panel
    /// draws them (`text` holds the same as plain text).
    pub change: Option<(String, String, String)>,
    /// A risk note, shown under the first line it applies to.
    pub note: Option<&'static str>,
    /// The section the value is in, for grouping long lists.
    pub group: String,
    /// Values one button changed together are kept or dropped together.
    pub together: Option<u64>,
    pub undo: Undo,
    pub keep: bool,
}

impl Line {
    /// The line as the dialog shows it: a value's old value struck through, then \u{203A} and the
    /// new value in the "changed" colour, as in the Changes panel.
    fn shown(&self, ui: &egui::Ui, lead: &str) -> egui::WidgetText {
        let Some((at, old, new)) = &self.change else { return format!("{lead}{}", self.text).into() };
        let font = egui::TextStyle::Body.resolve(ui.style());
        let plain = egui::TextFormat { font_id: font, color: ui.visuals().text_color(), ..Default::default() };
        let mut job = egui::text::LayoutJob::default();
        job.append(&format!("{lead}{at}: "), 0.0, plain.clone());
        let weak = ui.visuals().weak_text_color();
        job.append(old, 0.0, egui::TextFormat { color: weak, strikethrough: egui::Stroke::new(1.0_f32, weak), ..plain.clone() });
        job.append(" \u{203A} ", 0.0, plain.clone());
        job.append(new, 0.0, egui::TextFormat { color: theme::fg(ui, theme::MODIFIED), ..plain });
        job.into()
    }

    /// The line as plain text for pasting: ">" between the parts of a name, "->" from old to new.
    pub(super) fn plain(&self) -> String {
        let mut s = self.text.replace('\u{203A}', ">");
        if let Some(n) = self.note {
            s.push_str(&format!("  (note: {n})"));
        }
        s
    }
}

/// Lists longer than this are grouped by section.
const GROUP_FROM: usize = 8;

/// A value's name where changes are listed. On a game's own screen the boxes carry translated
/// labels, so the list names the value the same way where it can.
pub(super) fn value_name(on_game: bool, name: &str) -> String {
    if on_game { crate::i18n::tr_any(name).to_string() } else { name.to_string() }
}

/// How the lists of changes name a value.
#[derive(Clone, Default)]
pub(super) struct ChangeName {
    pub name: String,
    pub context: String,
    /// The name is the label the game's own screen put beside the value.
    pub labelled: bool,
}

/// The play time at `p` before (`old`) and now (`new`), the way the game's own screen for `file`
/// shows it. None for any other value, and for a change too small to show in minutes.
fn change_times(file: &Path, p: &str, old: &Value, new: &Value) -> Option<(String, String)> {
    let times = (crate::game_ui::shown_time(file, p, old)?, crate::game_ui::shown_time(file, p, new)?);
    (times.0 != times.1).then_some(times)
}

/// The old and the new value at `p` as the lists of changes show them. A play time reads as on the
/// screen for `file` where `name` is the screen's label; a raw name goes with the raw number.
pub(super) fn change_values(file: &Path, name: Option<&ChangeName>, p: &str, old: &Value, new: &Value) -> (String, String) {
    let raw = |root: &Value| root.pointer(p).map(|v| widgets::shown_at(p, v)).unwrap_or_else(|| tr("(none)").into());
    let times = name.filter(|n| n.labelled).and_then(|_| change_times(file, p, old, new));
    times.unwrap_or_else(|| (raw(old), raw(new)))
}

impl App {
    /// The name and context of each changed value at `ptrs`, as the lists of changes show it: on
    /// a game's own screen, the label the screen put beside it.
    pub(super) fn change_names<'a>(&self, ptrs: impl Iterator<Item = &'a String>) -> HashMap<String, ChangeName> {
        let on_game = self.tab == Tab::Game;
        let file = self.doc.as_ref().filter(|_| on_game).map(|d| d.path.as_path());
        let found: Vec<(&String, usize, Option<String>, String)> = ptrs
            .filter_map(|p| {
                let &i = self.model.by_ptr.get(p.as_str())?;
                Some((p, i, file.and_then(|f| crate::game_ui::shown_label(f, p)), self.model.context(i)))
            })
            .collect();
        // A label that two changed values share wouldn't say which is which.
        let mut uses: HashMap<(&str, &str), usize> = HashMap::new();
        for (_, _, label, context) in &found {
            if let Some(l) = label {
                *uses.entry((l.as_str(), context.as_str())).or_default() += 1;
            }
        }
        found
            .iter()
            .map(|(p, i, label, context)| {
                let label = label.as_ref().filter(|l| uses.get(&(l.as_str(), context.as_str())) == Some(&1));
                let name = label.cloned().unwrap_or_else(|| value_name(on_game, self.model.rows[*i].name()));
                ((*p).clone(), ChangeName { name, context: context.clone(), labelled: label.is_some() })
            })
            .collect()
    }

    /// The cap the game is known to put on the value at `p`.
    fn known_cap(&self, p: &str) -> Option<f64> {
        let d = self.doc.as_ref()?;
        if let Some(most) = crate::game_ui::limits::at(p, root(&d.content)?) {
            return Some(most as f64);
        }
        let Content::Tree(t) = &d.content else { return None };
        let (lo, hi) = t.range(p).filter(|_| !t.no_known_limit(p))?;
        let top = hi.as_f64()?;
        // The range of the type that stores it is no limit of the game's.
        (!crate::number_input::is_type_range(&lo, &hi) && top < 1e8).then_some(top)
    }

    /// What saving now would change, in short, for the backup of the version it replaces.
    pub(super) fn change_summary(&self) -> Option<crate::backups::Summary> {
        let lines = self.review_lines();
        let mut s = crate::backups::Summary { count: lines.len(), ..Default::default() };
        if let ([Line { undo: Undo::Value(p), change: Some((at, ..)), .. }], Some(d)) = (lines.as_slice(), &self.doc) {
            let plain = |c: &Content| root(c).and_then(|r| r.pointer(p)).filter(|v| v.is_number() || v.is_boolean()).cloned();
            s.name = at.clone();
            s.plain = widgets::is_plain(p);
            let labelled = self.change_names(std::iter::once(p)).get(p).is_some_and(|n| n.labelled);
            let times = root(&d.baseline).zip(root(&d.content)).filter(|_| labelled).and_then(|(old, new)| change_times(&d.path, p, old, new));
            s.values = times.map(|(old, new)| (old.into(), new.into())).or_else(|| plain(&d.baseline).zip(plain(&d.content)));
        }
        (s.count > 0).then_some(s)
    }

    /// The unsaved changes, one line each, for the dialog.
    pub(super) fn review_lines(&self) -> Vec<Line> {
        let Some(d) = &self.doc else { return vec![] };
        let line = |text: String, undo: Undo| Line { text, change: None, note: None, group: String::new(), together: None, undo, keep: true };
        match (&d.content, &d.baseline) {
            (Content::Binary(a), Content::Binary(b)) => byte_ranges(a, b)
                .into_iter()
                .map(|(s, e)| {
                    let name = self.hex.labels.get(&s).map(|l| l.name.clone()).unwrap_or(format!("Offset 0x{s:X}"));
                    let text = if e - s == 1 { trf("{0}: 1 byte changed", &[&name]) } else { trf("{0}: {1} bytes changed", &[&name, &(e - s)]) };
                    // Bytes added or removed (a patch) can't be put back on their own.
                    let undo = if e <= a.len() && e <= b.len() && a.len() == b.len() { Undo::Bytes(s, e) } else { Undo::Whole };
                    line(text, undo)
                })
                .collect(),
            (Content::Text(a), Content::Text(b)) => {
                if a != b {
                    vec![line(tr("The text was edited").into(), Undo::Whole)]
                } else {
                    vec![]
                }
            }
            (c, b) => {
                let (Some(cv), Some(bv)) = (root(c), root(b)) else { return vec![] };
                let kind = match &d.content {
                    Content::Tree(t) => t.kind_name.as_str(),
                    _ => "JSON",
                };
                let mut noted = HashSet::new();
                let mut names = self.change_names(self.touched.iter().filter(|p| cv.pointer(p) != bv.pointer(p)));
                self.touched
                    .iter()
                    .filter(|p| cv.pointer(p) != bv.pointer(p))
                    .map(|p| {
                        if p.is_empty() {
                            return line(tr("Whole document (Raw JSON edit)").into(), Undo::Whole);
                        }
                        let (named_as, group) = match self.model.by_ptr.get(p.as_str()) {
                            Some(&i) => {
                                let r = &self.model.rows[i];
                                (names.remove(p.as_str()).unwrap_or_default(), self.model.sections[r.section()].title.clone())
                            }
                            None => (ChangeName { name: p.clone(), ..Default::default() }, String::new()),
                        };
                        let named = if kind == "Stellaris save" { crate::game_ui::stellaris::change_line(cv, bv, p) } else { None };
                        let (at, old, new) = named.unwrap_or_else(|| {
                            let (old, new) = change_values(&d.path, Some(&named_as), p, bv, cv);
                            let ChangeName { name, context, .. } = named_as;
                            (if context.is_empty() { name } else { format!("{context} \u{203A} {name}") }, old, new)
                        });
                        Line {
                            text: format!("{at}: {old} -> {new}"),
                            change: Some((at, old, new)),
                            // Each note once, on the first value it applies to.
                            note: crate::risks::note(kind, p).filter(|n| crate::risks::worth_saying(n, cv.pointer(p), self.known_cap(p)) && noted.insert(*n)),
                            group,
                            together: self.touched.group.get(p).copied(),
                            // A value the file didn't have can't be put back on its own.
                            undo: if bv.pointer(p).is_some() { Undo::Value(p.clone()) } else { Undo::Whole },
                            keep: true,
                        }
                    })
                    .collect()
            }
        }
    }

    /// Ticks or unticks line `i`, and every line changed together with it.
    fn tick_review_line(lines: &mut [Line], i: usize) {
        let keep = !lines[i].keep;
        let together = lines[i].together;
        for (j, l) in lines.iter_mut().enumerate() {
            if j == i || (together.is_some() && l.together == together) {
                l.keep = keep;
            }
        }
        // Putting a whole list back puts back the values in it too, and keeping one of those
        // values keeps the list it is in.
        let within = |l: &Line, of: &Line| match (&l.undo, &of.undo) {
            (Undo::Value(p), Undo::Value(q)) => p.len() > q.len() && p.starts_with(q.as_str()) && p.as_bytes()[q.len()] == b'/',
            _ => false,
        };
        let moved: Vec<usize> = (0..lines.len()).filter(|&j| j == i || (together.is_some() && lines[j].together == together)).collect();
        for j in 0..lines.len() {
            if moved.iter().any(|&m| if keep { within(&lines[m], &lines[j]) } else { within(&lines[j], &lines[m]) }) {
                lines[j].keep = keep;
            }
        }
    }

    /// Puts back the changes unticked in the dialog. Returns how many lines were dropped, or
    /// `None` (and says so) when a change that stays keeps one of them from going back.
    pub(super) fn drop_unticked(&mut self, lines: &[Line]) -> Option<usize> {
        let base = self.doc.as_ref().map(|d| &d.baseline);
        let mut values = vec![];
        let mut bytes = vec![];
        for l in lines.iter().filter(|l| !l.keep) {
            match (&l.undo, base) {
                (Undo::Value(p), Some(b)) => {
                    if let Some(v) = root(b).and_then(|r| r.pointer(p)) {
                        values.push((p.clone(), v.clone()));
                    }
                }
                (Undo::Bytes(s, e), Some(Content::Binary(b))) if *e <= b.len() => bytes.push((*s, b[*s..*e].to_vec())),
                _ => {}
            }
        }
        let n = values.len() + bytes.len();
        let start = self.undo.len();
        // Its own Undo step, not folded into the edit it puts back.
        self.last_edit = None;
        // One value may only fit once another is back: again, as long as that helps.
        loop {
            let before = values.len();
            self.apply_edits(values.clone(), f64::NEG_INFINITY);
            values.retain(|(p, v)| self.doc.as_ref().and_then(|d| root(&d.content)).and_then(|r| r.pointer(p)) != Some(v));
            if values.is_empty() || values.len() == before {
                break;
            }
        }
        for (o, b) in bytes {
            self.apply_bytes(o, b);
        }
        // One Undo brings back everything that was dropped.
        self.group_undo_from(start);
        if !values.is_empty() {
            self.fail(tr("Nothing was saved: an unticked change can't be put back while another one stays. Untick both, or use Undo."));
            return None;
        }
        Some(n)
    }

    /// "Save" in the dialog: puts back what was unticked, then saves the rest.
    fn save_reviewed(&mut self) {
        let Some(r) = self.save_review.take() else { return };
        let Some(dropped) = self.drop_unticked(&r.lines) else { return };
        if !self.dirty {
            return self.info(tr("Nothing left to save: the unticked changes were put back, and the file wasn't changed. Undo brings them back."));
        }
        if dropped > 0 {
            // Said first: the save's own message follows once it is written.
            self.info(if dropped == 1 { tr("1 unticked change was put back and not saved; Undo brings it back.").to_string() } else { trf("{0} unticked changes were put back and not saved; Undo brings them back.", &[&dropped]) });
        }
        self.save_to(&r.path);
    }

    pub(super) fn save_review_dialog(&mut self, ctx: &egui::Context) {
        let Some(r) = &mut self.save_review else { return };
        let mut choice = None;
        let mut dont_ask = !self.settings.confirm_save;
        let mut tick = None;
        let (mut all, mut none) = (false, false);
        // Lines without a tick box (a Raw JSON edit, bytes added or removed) are always saved.
        let kept = r.lines.iter().filter(|l| l.keep).count();
        modal(ctx, tr("Save changes?"), |ui| {
            ui.set_max_width(fit(ctx, 520.0));
            if let Some(game) = &r.running {
                theme::card(ui, |ui| {
                    ui.label(RichText::new(trf("{0} looks like it's running.", &[game])).color(theme::fg(ui, theme::WARN)).strong());
                    ui.label(tr("Games keep the save in memory and write it back when they autosave or quit, which would undo these changes. Quit the game completely (not just to the title screen), then save."));
                });
                ui.add_space(6.0);
            } else {
                ui.weak(tr("Close the game, or the emulator it runs in, before you save."));
            }
            ui.label(if r.lines.len() == 1 { trf("{0} change to {1}:", &[&r.lines.len(), &file_name(&r.path)]) } else { trf("{0} changes to {1}:", &[&r.lines.len(), &file_name(&r.path)]) });
            let droppable = r.lines.iter().any(|l| l.undo != Undo::Whole);
            if droppable {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(tr("Untick a change to leave it out of this save."));
                    // Both always there (greyed when they'd do nothing), so ticking a box never
                    // moves the rows under the pointer.
                    if r.lines.len() > 1 {
                        if ui.add_enabled_ui(kept < r.lines.len(), |ui| crate::widgets::small_button(ui, tr("Tick all"))).inner.clicked() {
                            all = true;
                        }
                        if ui.add_enabled_ui(kept > 0, |ui| crate::widgets::small_button(ui, tr("Untick all"))).inner.clicked() {
                            none = true;
                        }
                    }
                });
            }
            let grouped = r.lines.len() > GROUP_FROM && r.lines.iter().any(|l| l.group != r.lines[0].group);
            ScrollArea::vertical().show_list_fit(ui, "app_list1", 280.0, |ui| {
                // Lines of one section together, in the order the sections first come up.
                let mut order: Vec<usize> = (0..r.lines.len()).collect();
                if grouped {
                    let mut first: Vec<&str> = vec![];
                    for l in &r.lines {
                        if !first.contains(&l.group.as_str()) {
                            first.push(&l.group);
                        }
                    }
                    order.sort_by_key(|&i| first.iter().position(|g| *g == r.lines[i].group));
                }
                let mut last_group: Option<&str> = None;
                for &i in &order {
                    let l = &r.lines[i];
                    if grouped && last_group != Some(l.group.as_str()) {
                        ui.add_space(4.0);
                        ui.label(RichText::new(if l.group.is_empty() { tr("Other") } else { &l.group }).strong());
                        last_group = Some(&l.group);
                    }
                    if l.undo == Undo::Whole || !droppable {
                        ui.label(l.shown(ui, "\u{2022} "));
                    } else {
                        let mut on = l.keep;
                        let resp = widgets::checkbox(ui, &mut on, l.shown(ui, ""));
                        let resp = if l.together.is_some() { resp.on_hover_text(tr("Made by one button together with other values: kept or left out together.")) } else { resp };
                        if resp.clicked() {
                            tick = Some(i);
                        }
                    }
                    if let Some(note) = l.note {
                        ui.indent(("review_note", i), |ui| {
                            ui.label(RichText::new(trf("Note: {0}", &[&crate::i18n::tr_any(note)])).small().color(theme::fg(ui, theme::WARN)));
                        });
                    }
                }
                if r.lines.is_empty() {
                    ui.weak(tr("(nothing that the list can describe)"));
                }
            });
            ui.add_space(4.0);
            if let Some(c) = crate::cloud::service_for(&r.path) {
                ui.weak(trf("This save is in a folder that {0} syncs. If it asks which copy to keep, choose the local one.", &[&c]));
            }
            if droppable {
                // The line keeps its place while everything is ticked, so the dialog doesn't grow.
                let text = if kept == 0 { tr("Nothing is ticked, so saving puts every change back and writes nothing.") } else { tr("Unticked changes are put back before saving. Undo brings them back.") };
                ui.add_visible(kept < r.lines.len(), egui::Label::new(RichText::new(text).weak()));
            }
            #[cfg(target_arch = "wasm32")]
            let web_note = super::in_place::save_note(self.doc.as_ref().is_some_and(|d| d.handle.is_some() && d.path == r.path));
            #[cfg(not(target_arch = "wasm32"))]
            let web_note = tr("Your browser downloads the edited file. Keep a copy of the original before you replace it.");
            ui.weak(if WEB {
                web_note
            } else {
                tr("The save on disk now is backed up first. Backups \u{203A} Quick restore brings it back.")
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let label = if kept == 0 && !r.lines.is_empty() {
                    tr("Put them back")
                } else if r.running.is_some() {
                    tr("Save anyway")
                } else if kept < r.lines.len() {
                    tr("Save ticked")
                } else {
                    tr("Save")
                };
                let first = ui.add(egui::Button::new(RichText::new(label).color(theme::ON_ACCENT)).fill(theme::ACCENT));
                if first.clicked() {
                    choice = Some(0);
                }
                if r.running.is_some() && ui.button(tr("Check again")).clicked() {
                    choice = Some(1);
                }
                if safe_choice(ui.button(tr("Cancel"))).clicked() {
                    choice = Some(2);
                }
                let last = crate::widgets::checkbox(ui, &mut dont_ask, tr("Don't show this list again"));
                tab_ring(&first, &last);
            });
        });
        if let Some(i) = tick {
            Self::tick_review_line(&mut r.lines, i);
        }
        if all || none {
            // Lines without a tick box are always saved.
            for l in r.lines.iter_mut().filter(|l| l.undo != Undo::Whole) {
                l.keep = all;
            }
        }
        if dont_ask == self.settings.confirm_save {
            self.settings.confirm_save = !dont_ask;
            self.settings.save();
        }
        match choice {
            Some(0) => self.save_reviewed(),
            Some(1) => {
                let Some(r) = self.save_review.as_mut() else { return };
                r.running = crate::running::game_for(&r.path);
                self.running = r.running.clone();
                if r.running.is_none() && !self.settings.confirm_save {
                    let Some(r) = self.save_review.take() else { return };
                    if self.drop_unticked(&r.lines).is_some() && self.dirty {
                        self.save_to(&r.path);
                    }
                }
            }
            Some(_) => self.save_review = None,
            None => {}
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn l(together: Option<u64>) -> Line {
        Line { text: String::new(), change: None, note: None, group: String::new(), together, undo: Undo::Value(String::new()), keep: true }
    }

    #[test]
    fn values_changed_together_are_ticked_together() {
        let mut lines = vec![l(None), l(Some(1)), l(Some(1)), l(Some(2))];
        App::tick_review_line(&mut lines, 1);
        assert_eq!(lines.iter().map(|l| l.keep).collect::<Vec<_>>(), [true, false, false, true]);
        App::tick_review_line(&mut lines, 0);
        assert_eq!(lines.iter().map(|l| l.keep).collect::<Vec<_>>(), [false, false, false, true]);
        App::tick_review_line(&mut lines, 2);
        assert_eq!(lines.iter().map(|l| l.keep).collect::<Vec<_>>(), [false, true, true, true]);
    }

    #[test]
    fn a_list_and_the_values_in_it_are_ticked_together() {
        let at = |p: &str| Line { undo: Undo::Value(p.into()), ..l(None) };
        let keeps = |ls: &[Line]| ls.iter().map(|l| l.keep).collect::<Vec<_>>();
        let mut lines = vec![at("/bag/0/count"), at("/bag"), at("/bags/0"), at("/bag/1/count")];
        App::tick_review_line(&mut lines, 1);
        assert_eq!(keeps(&lines), [false, false, true, false]);
        App::tick_review_line(&mut lines, 3);
        assert_eq!(keeps(&lines), [false, true, true, true]);
        App::tick_review_line(&mut lines, 3);
        assert_eq!(keeps(&lines), [false, true, true, false]);
    }

    /// A save in a fresh folder, with backups beside it and English messages, for one test.
    pub(in crate::app) struct Fixture {
        pub dir: PathBuf,
        pub path: PathBuf,
        pub ctx: egui::Context,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl Fixture {
        pub fn new(tag: &str, bytes: &[u8]) -> Self {
            let b = crate::backups::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
            crate::backups::set_root(None);
            crate::i18n::set(Some("en"));
            let dir = std::env::temp_dir().join(format!("use-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("save.json");
            std::fs::write(&path, bytes).unwrap();
            let ctx = egui::Context::default();
            theme::install_fonts(&ctx);
            Fixture { dir, path, ctx, _lock: b }
        }

        pub fn app(&self) -> App {
            let mut app = App::with(&self.ctx, Settings::default());
            app.load(&self.path);
            assert!(app.doc.is_some(), "{}", app.status);
            app
        }

        pub fn on_disk(&self) -> Value {
            serde_json::from_slice(&std::fs::read(&self.path).unwrap()).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_change_is_named_as_the_screen_labels_it() {
        let f = Fixture::new("review-label", br#"{"money_now": 1234}"#);
        let mut app = f.app();
        app.apply_edit("/money_now".into(), json!(99999), 0.0);
        app.tab = Tab::Game;
        crate::game_ui::labels_for(&f.path);
        crate::game_ui::note_shown("/money_now", "Gil");
        app.save_clicked();
        let lines = &app.save_review.as_ref().expect("the dialog opens").lines;
        assert_eq!(lines[0].text, "Gil: 1,234 -> 99,999");
        assert!(lines[0].note.is_none(), "an ordinary amount gets no warning");
        crate::game_ui::labels_for(Path::new("another file"));
    }

    #[test]
    fn a_changed_play_time_reads_as_on_the_screen() {
        let f = Fixture::new("review-time", br#"{"played": 55037, "hours": 2, "minutes": 5}"#);
        let mut app = f.app();
        app.tab = Tab::Game;
        crate::game_ui::labels_for(&f.path);
        let count = crate::play_time::Time::Count(1.0);
        crate::game_ui::note_shown("/played", "Play time");
        crate::game_ui::note_time_shown("/played", &count);
        app.apply_edit("/played".into(), json!(58637), 0.0);
        assert_eq!(app.review_lines()[0].text, "Play time: 15 h 17 min -> 16 h 17 min");
        assert_eq!(app.change_summary().unwrap().text(), "Play time 15 h 17 min to 16 h 17 min");
        // Seconds alone don't show in minutes, so the number does.
        app.apply_edit("/played".into(), json!(55038), 10.0);
        assert_eq!(app.review_lines()[0].text, "Play time: 55,037 -> 55,038");
        app.apply_edit("/played".into(), json!(55037), 20.0);
        // The minutes kept apart read as the whole time.
        crate::game_ui::note_shown("/minutes", "Play time");
        crate::game_ui::note_time_shown("/hours", &crate::play_time::Time::Clock("/minutes".into()));
        app.apply_edit("/minutes".into(), json!(30), 30.0);
        assert_eq!(app.review_lines()[0].text, "Play time: 2 h 5 min -> 2 h 30 min");
        crate::game_ui::labels_for(Path::new("another file"));
    }

    fn val(app: &App, ptr: &str) -> Value {
        app.doc.as_ref().and_then(|d| root(&d.content)).and_then(|r| r.pointer(ptr)).cloned().unwrap_or(Value::Null)
    }

    #[test]
    fn an_unticked_change_is_put_back_and_not_saved_and_undo_brings_it_back() {
        let f = Fixture::new("review-untick", br#"{"gold": 100, "level": 3, "name": "Ann"}"#);
        let mut app = f.app();
        app.apply_edit("/gold".into(), json!(999), 0.0);
        app.apply_edit("/level".into(), json!(9), 10.0);
        app.save_clicked();
        let lines = &mut app.save_review.as_mut().expect("the dialog opens").lines;
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Gold: 100 -> 999", "Level: 3 -> 9"]);
        lines[1].keep = false;
        app.save_reviewed();
        assert!(app.saving.is_none() && app.save_review.is_none());
        assert_eq!(f.on_disk(), json!({"gold": 999, "level": 3, "name": "Ann"}), "{}", app.status);
        assert_eq!(val(&app, "/level"), json!(3));
        assert!(!app.dirty);
        // The original is kept as a backup.
        assert!(!crate::backups::list(&f.path).is_empty());
        app.undo_redo(true);
        assert_eq!(val(&app, "/level"), json!(9));
        assert!(app.dirty);
    }

    /// Undo puts back exactly what a step changed, even when the format would work other values
    /// out again from the restored one.
    #[test]
    fn undo_restores_linked_values_as_they_were() {
        let mut head = vec![0u8; 0x40];
        head[..4].copy_from_slice(b"DATA");
        head[0x20] = 0x40;
        let f = Fixture::new("undo-linked", &crate::fmt::p5r::pack(&head, &crate::fmt::p5r::tests::blank()));
        let mut app = f.app();
        let slot = "/Joker/Persona 01";
        let mut states = vec![val(&app, "")];
        for (k, v) in [("Persona", json!("Jack Frost")), ("Luck", json!(8)), ("Skill 1", json!("Agi")), ("Persona", json!("Pixie")), ("Level", json!(50))] {
            app.apply_edit(format!("{slot}/{k}"), v, 0.0);
            app.last_edit = None;
            states.push(val(&app, ""));
        }
        assert!(states.windows(2).all(|w| w[0] != w[1]), "{}", app.status);
        for want in states.iter().rev().skip(1) {
            app.undo_redo(true);
            assert_eq!(val(&app, ""), *want);
        }
        for want in &states[1..] {
            app.undo_redo(false);
            assert_eq!(val(&app, ""), *want);
        }
    }

    #[test]
    fn undo_puts_back_values_a_new_edit_could_not() {
        let mut head = vec![0u8; 0x40];
        head[..4].copy_from_slice(b"DATA");
        head[0x20] = 0x40;
        let f = Fixture::new("undo-refused", &crate::fmt::p5r::pack(&head, &crate::fmt::p5r::tests::blank()));
        let mut app = f.app();
        let edit = |app: &mut App, ptr: &str, v: Value| {
            app.apply_edit(ptr.into(), v, 0.0);
            app.last_edit = None;
        };
        let (one, two) = ("/Joker/Persona 01/Persona", "/Joker/Persona 02/Persona");
        edit(&mut app, one, json!("Jack Frost"));
        // One Persona, one slot; no level below 1 for a new one, though the empty slot had 0.
        edit(&mut app, two, json!("Jack Frost"));
        edit(&mut app, "/Joker/Persona 01/Level", json!(0));
        edit(&mut app, "/Joker/Persona 01/Luck", json!(0));
        assert_eq!((val(&app, two), val(&app, "/Joker/Persona 01/Level"), val(&app, "/Joker/Persona 01/Luck")), (json!("None"), json!(11), json!(7)));
        let states = [val(&app, "")];
        edit(&mut app, one, json!("Pixie"));
        edit(&mut app, two, json!("Jack Frost"));
        app.undo_redo(true);
        app.undo_redo(true);
        assert_eq!(val(&app, ""), states[0]);
    }

    /// Unticking what other changes rest on: put back in the order that works, and nothing is
    /// saved when one that stays is in the way.
    #[test]
    fn unticked_changes_go_back_or_nothing_is_saved() {
        let mut head = vec![0u8; 0x40];
        head[..4].copy_from_slice(b"DATA");
        head[0x20] = 0x40;
        let mut plain = crate::fmt::p5r::parse(&crate::fmt::p5r::tests::blank()).unwrap();
        plain.set("/Joker/Persona 01/Persona", json!("Pixie")).unwrap();
        let plain = plain.to_bytes().unwrap();
        let f = Fixture::new("review-order", &crate::fmt::p5r::pack(&head, &plain));
        let before = std::fs::read(&f.path).unwrap();
        let (one, two) = ("/Joker/Persona 01/Persona", "/Joker/Persona 02/Persona");
        for all in [true, false] {
            let mut app = f.app();
            for (p, v) in [(one, "Jack Frost"), (two, "Pixie")] {
                app.apply_edit(p.into(), json!(v), 0.0);
                app.last_edit = None;
            }
            app.save_clicked();
            for l in &mut app.save_review.as_mut().unwrap().lines {
                l.keep = !all && !matches!(&l.undo, Undo::Value(p) if p == one);
            }
            app.save_reviewed();
            assert_eq!(std::fs::read(&f.path).unwrap(), before);
            assert!(app.status.starts_with(if all { "Nothing left to save" } else { "Nothing was saved" }), "{}", app.status);
        }
    }

    #[test]
    fn with_nothing_ticked_nothing_is_written() {
        let f = Fixture::new("review-none", br#"{"gold": 100, "level": 3}"#);
        let before = std::fs::read(&f.path).unwrap();
        let mut app = f.app();
        app.apply_edits(vec![("/gold".into(), json!(5)), ("/level".into(), json!(50))], 0.0);
        app.save_clicked();
        let lines = &mut app.save_review.as_mut().unwrap().lines;
        // One button changed both: unticking one unticks the other.
        App::tick_review_line(lines, 0);
        assert!(lines.iter().all(|l| !l.keep));
        app.save_reviewed();
        assert_eq!(std::fs::read(&f.path).unwrap(), before);
        assert!(crate::backups::list(&f.path).is_empty());
        assert!(!app.dirty && app.status.starts_with("Nothing left to save"), "{}", app.status);
        assert_eq!((val(&app, "/gold"), val(&app, "/level")), (json!(100), json!(3)));
    }

    #[test]
    fn unticked_bytes_are_put_back_too() {
        let f = Fixture::new("review-bytes", &[0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19]);
        let mut app = App::with(&f.ctx, Settings::default());
        let bin = f.dir.join("save.bin");
        std::fs::rename(&f.path, &bin).unwrap();
        app.load(&bin);
        assert!(matches!(app.doc.as_ref().unwrap().content, Content::Binary(_)));
        app.apply_bytes(2, vec![0xAA]);
        app.apply_bytes(10, vec![0xBB, 0xCC]);
        app.save_clicked();
        let lines = &mut app.save_review.as_mut().unwrap().lines;
        assert_eq!(lines.len(), 2);
        lines[0].keep = false;
        app.save_reviewed();
        let mut want: Vec<u8> = (0..20).collect();
        want[10] = 0xBB;
        want[11] = 0xCC;
        assert_eq!(std::fs::read(&bin).unwrap(), want, "{}", app.status);
    }
}
