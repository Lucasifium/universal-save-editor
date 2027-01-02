//! Every game screen has to edit a save and write it back. This goes through a list of real saves
//! the way a player would, with the window's own code (ignored by default):
//!
//!     SAVE_EDITOR_SCAN=list.txt SAVE_EDITOR_RESAVE_OUT=out.tsv cargo test --profile tests resave_sweep -- --ignored --nocapture
//!
//! For each save that opens on a game screen:
//! - every tab is drawn, noting each value it has a control for,
//! - all of those are changed at once, to another value, their highest and their lowest,
//! - one of each kind is changed on its own, then put back,
//! - every quick action (the "Max" buttons) and one of each other button is clicked,
//! - the changed save is written to a copy with Save as and opened again.
//! Each time the new file has to read back as edited, on the same screen, save again to the same
//! bytes, and keep its checksums right. What fails is cut down to the edits it needs.
//!
//! One `FILE` line per save and one `PROBLEM` line per failure go to `SAVE_EDITOR_RESAVE_OUT`.
//! `SAVE_EDITOR_FUZZ_SECS` is the time for each save (20).

use super::saving::{build_save, AfterSave};
use super::*;
use crate::corpus_sweep::{diff_runs, looks_packed};
use reader::sample_values::{plausible, same_value};
use crate::edit_fuzz::{shape, Marks};
use crate::formats::{encode, verified};
use crate::game_ui::{self, GameCtx};
use crate::sample_check::screen_name;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

type Edits = Vec<(String, Value)>;

/// Something on the screen that can be clicked.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Clickable {
    role: String,
    name: String,
    id: u64,
}

struct Sweep {
    app: App,
    ctx: egui::Context,
    screen: String,
    raw: Vec<u8>,
    marks: Option<Marks>,
    inner_marks: Option<Marks>,
    out: Vec<(&'static str, String)>,
    until: Instant,
    time: f64,
}

impl Sweep {
    /// A value a button sets that the save doesn't take: it would change on screen and never be written.
    fn only_shown(&mut self, button: &str, edits: &[(String, Value)]) {
        let Content::Tree(t) = &doc(&self.app).content else { return };
        let lost: Vec<&String> = edits.iter().map(|e| &e.0).filter(|p| !t.editable.contains_key(p)).collect();
        if let Some(first) = lost.first() {
            let what = format!("\"{button}\" sets {} values that are only shown: {first}", lost.len());
            self.problem("BUTTON", what);
        }
    }
}

fn doc(app: &App) -> &Doc {
    app.doc.as_ref().unwrap()
}

fn at<'a>(app: &'a App, p: &str) -> Option<&'a Value> {
    root(&doc(app).content).and_then(|r| r.pointer(p))
}

/// Another value of the same kind: a number kept as text stays a number.
fn other(app: &App, p: &str) -> Option<Value> {
    let cur = at(app, p)?;
    if let (Content::Tree(t), Value::Number(n)) = (&doc(app).content, cur) {
        if let (Some((lo, hi)), Some(n)) = (t.range(p), n.as_f64()) {
            // One step towards the inside of the range.
            let (l, h) = (lo.as_f64()?, hi.as_f64()?);
            let new = if n - 1.0 >= l { n - 1.0 } else { n + 1.0 };
            if new <= h && new.fract() == 0.0 && !cur.is_f64() {
                return Some(Value::from(new as i64));
            }
        }
    }
    if let Value::String(s) = cur {
        let choice = matches!(&doc(app).content, Content::Tree(t) if t.choices(p).is_some());
        if !choice {
            match s.as_str() {
                "True" => return Some("False".into()),
                "False" => return Some("True".into()),
                "true" => return Some("false".into()),
                "false" => return Some("true".into()),
                _ => {}
            }
            if s.trim().parse::<f64>().is_ok() {
                let i = s.rfind(|c: char| c.is_ascii_digit())?;
                let new = if &s[i..=i] == "1" { "2" } else { "1" };
                return Some(format!("{}{new}{}", &s[..i], &s[i + 1..]).into());
            }
        }
    }
    plausible(&doc(app).content, p)
}

/// The end of the value's range, when the save has one.
fn limit(app: &App, p: &str, high: bool) -> Option<Value> {
    let Content::Tree(t) = &doc(app).content else { return None };
    if let Some(list) = t.choices(p).filter(|l| !l.is_empty()) {
        return Some(Value::from(if high { list.last()?.clone() } else { list.first()?.clone() }));
    }
    let (lo, hi) = t.range(p)?;
    Some(if high { hi } else { lo })
}

fn short(edits: &[(String, Value)]) -> String {
    let mut s = edits.iter().take(4).map(|(p, v)| format!("{p} = {}", v.to_string().chars().take(50).collect::<String>())).collect::<Vec<_>>().join("; ");
    if edits.len() > 4 {
        let _ = write!(s, "; and {} more", edits.len() - 4);
    }
    s
}

impl Sweep {
    fn late(&self) -> bool {
        Instant::now() > self.until
    }

    fn problem(&mut self, class: &'static str, what: String) {
        self.out.push((class, what.replace(['\n', '\t'], " ").chars().take(600).collect()));
    }

    /// One frame of the game screen with `tab` open. Returns the edits it asked for, the values
    /// it has controls for, the buttons, and the quick actions.
    fn frame(&mut self, tab: Option<&str>, click: Option<u64>) -> (Edits, BTreeSet<String>, Vec<Clickable>, Vec<(String, bool)>) {
        self.time += 0.5;
        let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 4000.0))), time: Some(self.time), ..Default::default() };
        if let Some(id) = click {
            raw.events.push(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action: egui::accesskit::Action::Default, target: egui::accesskit::NodeId(id), data: None }));
        }
        let d = self.app.doc.as_ref().unwrap();
        let (r, b, game) = (root(&d.content).unwrap(), root(&d.baseline).unwrap(), d.game.unwrap());
        let newest = formats::copeck_newest(&d.layers);
        let mut cx = GameCtx {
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
        game_ui::set_data_version(&self.ctx, self.app.edit_gen);
        game_ui::rpgmaker::set_db(&self.ctx, d.names.db.clone());
        game_ui::set_active_section(&self.ctx, Some(tab.unwrap_or("")));
        let ctx = self.ctx.clone();
        let (out, editors) = crate::layout_check::editors_drawn(|| {
            ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| game_ui::show(game, ui, &mut cx));
                });
            })
        });
        let edits = std::mem::take(&mut cx.edits);
        let mut buttons = vec![];
        for (id, node) in out.platform_output.accesskit_update.iter().flat_map(|u| u.nodes.iter()) {
            let role = format!("{:?}", node.role());
            if matches!(role.as_str(), "Button" | "CheckBox" | "RadioButton" | "ComboBox") && !node.is_disabled() {
                buttons.push(Clickable { role, name: node.name().unwrap_or("").to_string(), id: id.0 });
            }
        }
        (edits, editors, buttons, game_ui::quick_actions_shown(&self.ctx))
    }

    /// Makes `edits` as the window does. Returns those the save refused, with the reason.
    fn edit(&mut self, edits: &[(String, Value)]) -> Vec<(String, String)> {
        let mut refused = vec![];
        self.app.trace = Some(vec![]);
        self.time += 10.0;
        let start = self.app.undo.len();
        for (p, v) in edits {
            if let Err(e) = self.app.try_edit(p.clone(), v.clone(), self.time) {
                refused.push((format!("{p} = {v}"), e));
            }
        }
        // The window takes back what the save has no room for.
        if self.app.undo.len() > start {
            refused.extend(self.app.keep_what_fits(start, None, edits.to_vec(), self.time));
        }
        self.app.trace = None;
        refused
    }

    /// Writes what is on screen as Save would, opens that, and checks it.
    fn saved(&self, edits: &[(String, Value)]) -> Result<Vec<u8>, String> {
        let d = doc(&self.app);
        let (bytes, again) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_save(&d.layers, &d.content, &d.opts))) {
            Err(_) => return Err("PANIC on save".into()),
            Ok(Err(e)) => {
                let short = if e.contains("didn't read back") {
                    let out = encode(&d.layers, &d.content).map(|b| formats::decode_with(&b, &d.opts.pinned(&d.layers)));
                    let what = match out {
                        Ok(a) if a.content.kind() != d.content.kind() => format!("opens as {}", a.content.kind()),
                        Ok(a) => reader::sample_values::first_difference(root(&d.content), root(&a.content), String::new()).unwrap_or_default(),
                        Err(e) => e,
                    };
                    format!("DOESN'T READ BACK ({what})")
                } else {
                    format!("REFUSED ON SAVE ({e})")
                };
                return Err(short);
            }
            Ok(Ok(r)) => r,
        };
        for (p, _) in edits {
            let (now, back) = (at(&self.app, p), root(&again.content).and_then(|r| r.pointer(p)));
            if let (Some(n), Some(b)) = (now, back) {
                if !same_value(n, b) && !verified(&again.content, &d.content) {
                    return Err(format!("EDIT NOT KEPT ({p}: {n} -> {b})"));
                }
            }
        }
        let screen = crate::sample_check::screen_of(&again);
        if d.opts.screen.is_none() && screen.as_deref() != Some(&self.screen) {
            return Err(format!("OPENS ON ANOTHER SCREEN ({screen:?})"));
        }
        match encode(&again.layers, &again.content) {
            Err(e) => return Err(format!("CAN'T BE SAVED AGAIN ({e})")),
            Ok(b) if b != bytes => return Err(format!("DRIFTS ON THE NEXT SAVE ({} -> {} bytes, {:?} runs and bytes differ)", bytes.len(), b.len(), diff_runs(&bytes, &b))),
            _ => {}
        }
        if let Some(e) = self.marks.as_ref().and_then(|m| m.broken(&bytes)) {
            return Err(e);
        }
        if let (Some(m), Ok(b)) = (&self.inner_marks, again.content.to_bytes()) {
            if let Some(e) = m.broken(&b) {
                return Err(format!("INSIDE: {e}"));
            }
        }
        Ok(bytes)
    }

    /// Whether these edits, on the save as opened, can't be saved.
    fn fails(&mut self, edits: &[(String, Value)]) -> Option<String> {
        self.app.revert_all();
        self.edit(edits);
        self.saved(edits).err()
    }

    /// The fewest edits that still fail.
    fn cut_down(&mut self, edits: &[(String, Value)], why: String) -> (Edits, String) {
        let (mut left, mut why) = (edits.to_vec(), why);
        let stop = Instant::now() + Duration::from_secs(25);
        let mut size = left.len().div_ceil(2);
        while left.len() > 1 && Instant::now() < stop {
            // One part alone, else everything but one part.
            let parts: Vec<Edits> = left.chunks(size).map(<[_]>::to_vec).collect();
            let mut found = None;
            for (i, part) in parts.iter().enumerate() {
                if let Some(w) = self.fails(part) {
                    found = Some((part.clone(), w));
                    break;
                }
                if parts.len() > 2 {
                    let rest: Edits = parts.iter().enumerate().filter(|(j, _)| *j != i).flat_map(|(_, p)| p.clone()).collect();
                    if let Some(w) = self.fails(&rest) {
                        found = Some((rest, w));
                        break;
                    }
                }
                if Instant::now() > stop {
                    break;
                }
            }
            match found {
                Some((f, w)) => {
                    left = f;
                    why = w;
                    size = size.min(left.len().div_ceil(2)).max(1);
                }
                None if size == 1 => break,
                None => size = size.div_ceil(2),
            }
        }
        (left, why)
    }

    /// Makes all the edits at once and saves; failing ones are named and left out of the next try.
    fn batch(&mut self, what: &str, mut edits: Edits) -> (Edits, bool) {
        let mut ok = true;
        for _ in 0..6 {
            if edits.is_empty() {
                break;
            }
            let Some(why) = self.fails(&edits) else { return (edits, ok) };
            ok = false;
            let (few, why) = self.cut_down(&edits, why);
            let class = if few.len() == 1 { "EDIT" } else { "EDITS TOGETHER" };
            self.problem(class, format!("{what}: {why} after {}", short(&few)));
            let bad: BTreeSet<String> = few.iter().map(|(p, _)| shape(p)).collect();
            edits.retain(|(p, _)| !bad.contains(&shape(p)));
            if self.late() {
                break;
            }
        }
        (vec![], ok)
    }
}

/// At most `each` of every kind of value, and `most` in all.
fn spread(paths: &[String], each: usize, most: usize) -> Vec<String> {
    let mut kinds: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for p in paths {
        kinds.entry(shape(p)).or_default().push(p);
    }
    let mut out: Vec<String> = vec![];
    for k in 0..each {
        for v in kinds.values() {
            // From both ends: the first of a list and the last.
            let i = if k % 2 == 0 { k / 2 } else { v.len().wrapping_sub(1 + k / 2) };
            if k < v.len() && i < v.len() && out.len() < most {
                out.push(v[i].clone());
            }
        }
    }
    out
}

fn sweep(path: &Path, scratch: &Path, secs: u64, lines: &mut String) {
    let Ok(raw) = std::fs::read(path) else { return };
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, true);
    ctx.enable_accesskit();
    let mut app = App::with(&ctx, Settings::default());
    let t0 = Instant::now();
    app.load(path);
    let opened = t0.elapsed().as_secs_f32();
    let Some(game) = app.doc.as_ref().and_then(|d| d.game) else {
        let kind = app.doc.as_ref().map_or("not opened".into(), |d| formats::describe(&d.layers, &d.content));
        let _ = writeln!(lines, "NOSCREEN\t{}\t{kind}", path.display());
        return;
    };
    let screen = screen_name(game);
    eprintln!("{screen}\t{}\t{opened:.1}s", path.display());
    let d = doc(&app);
    let base = encode(&d.layers, &d.content);
    let marks = base.as_ref().ok().map(|b| Marks::of(b, &[]));
    let inner = if d.layers.is_empty() { None } else { d.content.to_bytes().ok().map(|b| Marks::of(&b, &[])) };
    let mut s = Sweep { app, ctx, screen: screen.clone(), raw, marks, inner_marks: inner, out: vec![], until: Instant::now() + Duration::from_secs(secs), time: 0.0 };

    // Saved without a change.
    let unchanged = match (&base, s.saved(&[])) {
        (Err(e), _) => {
            s.problem("UNCHANGED", format!("can't be written: {e}"));
            "refused"
        }
        (_, Err(e)) => {
            s.problem("UNCHANGED", e);
            "fails"
        }
        (Ok(b), _) if *b == s.raw => "identical",
        _ => "same data",
    };

    // Every tab and page, what it has controls for, and its buttons.
    let (mut shown, mut quick) = (BTreeSet::new(), vec![]);
    for _ in 0..3 {
        let f = s.frame(None, None);
        shown.extend(f.1);
        quick = f.3;
    }
    // A view: the tab, and what is picked in the rows of tabs inside it.
    let mut views: Vec<(Option<String>, Vec<(String, usize)>)> = vec![];
    if let Some((id, names)) = game_ui::page_tabs(&s.ctx) {
        views.extend((0..names.len().min(40)).map(|i| (None, vec![(id.clone(), i)])));
    } else {
        views.extend(game_ui::sections(&s.ctx).into_iter().take(60).map(|t| (Some(t.title), vec![])));
    }
    if views.is_empty() {
        views.push((None, vec![]));
    }
    let mut buttons: Vec<(usize, Clickable)> = vec![];
    let mut per_name: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut i = 0;
    while i < views.len() {
        let (tab, picked) = views[i].clone();
        for (id, n) in &picked {
            game_ui::open_page(&s.ctx, id, *n);
        }
        crate::layout_check::tabs_drawn();
        let mut here = vec![];
        for k in 0..3 {
            let f = s.frame(tab.as_deref(), None);
            shown.extend(f.1);
            if k == 2 {
                for b in f.2 {
                    let n = per_name.entry((b.role.clone(), shape(&b.name))).or_default();
                    *n += 1;
                    if *n <= 2 {
                        here.push(b);
                    }
                }
                for q in f.3 {
                    if !quick.iter().any(|o: &(String, bool)| o.0 == q.0) {
                        quick.push(q);
                    }
                }
            }
        }
        let rows: BTreeMap<String, usize> = crate::layout_check::tabs_drawn().into_iter().collect();
        for (id, n) in rows {
            if picked.iter().any(|p| p.0 == id) {
                continue;
            }
            // The first tab is the one just drawn; the rest are views of their own.
            for t in 1..n.min(12) {
                if views.len() < 200 {
                    let mut more = picked.clone();
                    more.push((id.clone(), t));
                    views.push((tab.clone(), more));
                }
            }
            game_ui::open_page(&s.ctx, &id, 0);
        }
        // What a click opens (a row of a list) can have values of its own.
        for b in here.iter().take(12) {
            if Instant::now() > s.until {
                break;
            }
            s.frame(tab.as_deref(), Some(b.id));
            shown.extend(s.frame(tab.as_deref(), None).1);
        }
        buttons.extend(here.into_iter().map(|b| (i, b)));
        if Instant::now() > s.until {
            break;
        }
        i += 1;
    }
    let mut all = reader::sample_values::fields(&doc(&s.app).content, 200_000);
    if all.len() >= 200_000 {
        // The biggest saves have more, and what the screen shows is never left out.
        let known: BTreeSet<&String> = all.iter().collect();
        let content = &doc(&s.app).content;
        let editable = |p: &str| match content {
            Content::Tree(t) => t.editable.contains_key(p),
            _ => true,
        };
        let more: Vec<String> = shown.iter().filter(|p| !known.contains(p) && editable(p) && at(&s.app, p).is_some_and(|v| !v.is_object() && !v.is_array() && !v.is_null())).cloned().collect();
        all.extend(more);
    }
    let shapes: BTreeSet<String> = shown.iter().map(|p| shape(p)).collect();
    // Long lists only draw the rows in view: the rest of the list counts as shown.
    let (on, off): (Vec<String>, Vec<String>) = all.into_iter().partition(|p| shown.contains(p) || shapes.contains(&shape(p)));
    let reshapes = |app: &App, p: &str| matches!(&doc(app).content, Content::Tree(t) if t.reshapes(p));
    let tree = matches!(doc(&s.app).content, Content::Tree(_));

    // All at once.
    let mut kept: Edits = vec![];
    let mut tried = 0;
    for (what, list, which) in [("another value", &on, 0), ("the highest", &on, 1), ("the lowest", &on, 2)] {
        if s.late() && which > 0 {
            break;
        }
        s.app.revert_all();
        let list = spread(list, 60, 6000);
        let edits: Edits = list
            .iter()
            .filter(|p| !reshapes(&s.app, p))
            .filter_map(|p| {
                let v = match which {
                    0 => other(&s.app, p),
                    w => limit(&s.app, p, w == 1),
                }?;
                (at(&s.app, p) != Some(&v)).then(|| (p.clone(), v))
            })
            .collect();
        tried = tried.max(edits.len());
        let (left, _) = s.batch(what, edits);
        if kept.is_empty() {
            kept = left;
        }
    }

    // One of each kind alone, there and back.
    let packed = looks_packed(&s.raw);
    let (mut alone, mut wide) = (0, 0);
    let half = Instant::now() + s.until.saturating_duration_since(Instant::now()) / 2;
    for p in spread(&on, 2, 160) {
        if Instant::now() > half {
            break;
        }
        for which in 0..3 {
            s.app.revert_all();
            let Some(old) = at(&s.app, &p).cloned() else { break };
            let v = match which {
                0 => other(&s.app, &p),
                w => limit(&s.app, &p, w == 1),
            };
            let Some(v) = v.filter(|v| *v != old) else { continue };
            let one = vec![(p.clone(), v.clone())];
            let refused = s.edit(&one);
            if let Some((what, why)) = refused.first() {
                if which > 0 {
                    // A reason in words (worn, no room) is an answer; a range the screen offers and
                    // then refuses isn't.
                    s.problem(if why.contains("between") || crate::problem::range(why).is_some() { "LIMIT REFUSED" } else { "note: LIMIT REFUSED" }, format!("{what}: {why}"));
                }
                continue;
            }
            alone += 1;
            match s.saved(&one) {
                Err(why) => s.problem("EDIT", format!("alone: {why} after {}", short(&one))),
                Ok(b) => {
                    if which == 0 && base.as_ref().is_ok_and(|x| *x == b) && at(&s.app, &p) != Some(&old) {
                        s.problem("EDIT", format!("alone: THE FILE IS THE SAME after {}", short(&one)));
                    }
                    if let (false, false, Ok(base)) = (packed, reshapes(&s.app, &p), &base) {
                        let (runs, bytes) = diff_runs(base, &b);
                        if b.len() == base.len() && (runs > 12 || bytes > 200) && wide < 3 {
                            wide += 1;
                            s.problem("note: WIDE", format!("{bytes} bytes in {runs} places changed after {}", short(&one)));
                        }
                    }
                }
            }
            // Typed back.
            if at(&s.app, &p).is_some() && s.edit(&[(p.clone(), old.clone())]).is_empty() && at(&s.app, &p) == Some(&old) && base.is_ok() {
                let d = doc(&s.app);
                if root(&d.content) == root(&d.baseline) {
                    match encode(&d.layers, &d.content) {
                        Err(e) => s.problem("EDIT", format!("put back: refused ({e}) after {}", short(&one))),
                        Ok(b) if Ok(&b) != base.as_ref() && d.layers.is_empty() => s.problem("note: PUT BACK DIFFERS", format!("{:?} after {}", diff_runs(base.as_ref().unwrap(), &b), short(&one))),
                        _ => {}
                    }
                }
            }
        }
    }

    // The quick actions.
    let (mut pressed, mut did) = (0, 0);
    for (label, enabled) in quick.iter() {
        s.app.revert_all();
        s.frame(None, None);
        s.frame(None, None);
        if !enabled {
            continue;
        }
        pressed += 1;
        s.ctx.data_mut(|d| d.insert_temp(egui::Id::new("quick_actions_click"), label.clone()));
        // The strip forgets a click nothing took on the last frame, so it is put in as the strip does.
        let id = {
            let f = s.frame(None, None);
            f.2.iter().find(|b| b.name == crate::i18n::tr_any(label)).map(|b| b.id)
        };
        let Some(id) = id else { continue };
        let mut edits = s.frame(None, Some(id)).0;
        for _ in 0..2 {
            if edits.is_empty() {
                edits = s.frame(None, None).0;
            }
        }
        if edits.is_empty() {
            continue;
        }
        did += 1;
        s.only_shown(label, &edits);
        let refused = s.edit(&edits);
        if let Some((what, why)) = refused.first() {
            s.problem("BUTTON", format!("\"{label}\" asks for {} values the save refuses: {what}: {why}", refused.len()));
        }
        if let Err(why) = s.saved(&edits) {
            let (few, why) = s.cut_down(&edits, why);
            s.problem("BUTTON", format!("\"{label}\": {why} after {}", short(&few)));
        }
    }

    // The other buttons, each from the save as opened.
    let (mut clicks, mut clicked_edits) = (0, 0);
    for (view, b) in &buttons {
        if s.late() {
            break;
        }
        if quick.iter().any(|q| crate::i18n::tr_any(&q.0) == b.name) {
            continue;
        }
        let (tab, picked) = &views[*view];
        s.app.revert_all();
        for (id, n) in picked {
            game_ui::open_page(&s.ctx, id, *n);
        }
        s.frame(tab.as_deref(), None);
        let before: BTreeSet<u64> = s.frame(tab.as_deref(), None).2.iter().map(|b| b.id).collect();
        let mut edits = s.frame(tab.as_deref(), Some(b.id)).0;
        clicks += 1;
        if edits.is_empty() {
            let f = s.frame(tab.as_deref(), None);
            edits = f.0;
            // A list or a box opened: its last entry.
            if let Some(entry) = f.2.iter().filter(|b| !before.contains(&b.id)).last().filter(|_| edits.is_empty()) {
                let id = entry.id;
                edits = s.frame(tab.as_deref(), Some(id)).0;
                if edits.is_empty() {
                    edits = s.frame(tab.as_deref(), None).0;
                }
            }
        }
        if edits.is_empty() {
            continue;
        }
        clicked_edits += 1;
        s.only_shown(&b.name, &edits);
        let refused = s.edit(&edits);
        // (− and + at the end of a range, and a name the game doesn't take, are answered on screen.)
        if edits.len() > 1 {
            if let Some((what, why)) = refused.first() {
                s.problem("BUTTON", format!("\"{}\" asks for {} values the save refuses: {what}: {why}", b.name, refused.len()));
            }
        }
        if let Err(why) = s.saved(&edits) {
            s.problem("BUTTON", format!("\"{}\" ({}): {why} after {}", b.name, b.role, short(&edits)));
        }
    }

    // Values only the Advanced tab shows: the same, all at once. (Text formats list every value.)
    if !s.late() {
        s.app.revert_all();
        let list = spread(&off, 20, 1500);
        let edits: Edits = list.iter().filter(|p| !reshapes(&s.app, p)).filter_map(|p| other(&s.app, p).map(|v| (p.clone(), v))).collect();
        let (left, _) = s.batch("under Advanced", edits);
        if kept.is_empty() {
            kept = left;
        }
    }

    // Written to disk with Save as, and opened from there.
    let mut disk = "-";
    if !kept.is_empty() || tried == 0 {
        s.app.revert_all();
        s.edit(&kept);
        let dir = scratch.join(path.parent().and_then(|p| p.file_name()).unwrap_or_default());
        let _ = std::fs::create_dir_all(&dir);
        let to = dir.join(path.file_name().unwrap());
        let _ = std::fs::remove_file(&to);
        let want = root(&doc(&s.app).content).cloned();
        let content = doc(&s.app).content.clone();
        let opts = doc(&s.app).opts.clone();
        s.app.save_with(&to, AfterSave::Stay, false);
        if s.app.dirty || !to.is_file() {
            let e = s.app.status.clone();
            s.problem("DISK", format!("Save as failed: {e}"));
            disk = "fails";
        } else {
            let ctx = egui::Context::default();
            let mut back = App::with(&ctx, Settings::default());
            back.load(&to);
            let same_opts = back.doc.as_ref().is_some_and(|d| verified(&d.content, &content));
            if same_opts {
                disk = "ok";
            } else {
                // The entry of an archive that opens by itself can be another one.
                back.load_with(&to, opts);
                if back.doc.as_ref().is_some_and(|d| verified(&d.content, &content)) {
                    disk = "ok";
                } else {
                    disk = "fails";
                    let d = reader::sample_values::first_difference(want.as_ref(), back.doc.as_ref().and_then(|d| root(&d.content)), String::new());
                    s.problem("DISK", format!("opened again it differs: {}", d.unwrap_or_default()));
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    let bad = s.out.iter().filter(|(c, _)| !c.starts_with("note")).count();
    let _ = writeln!(
        lines,
        "FILE\t{screen}\t{}\t{}\tunchanged={unchanged}\tshown={}\tadvanced={}\tbatch={tried}\talone={alone}\tquick={did}/{pressed}/{}\tclicks={clicked_edits}/{clicks}/{}\tdisk={disk}\ttree={tree}\topen={opened:.1}\tsecs={:.0}\tproblems={bad}",
        path.display(),
        formats::describe(&doc(&s.app).layers, &doc(&s.app).content),
        on.len(),
        off.len(),
        quick.len(),
        buttons.len(),
        t0.elapsed().as_secs_f32()
    );
    let mut seen = BTreeSet::new();
    for (class, what) in &s.out {
        if seen.insert(shape(&format!("{class}{what}"))) {
            let _ = writeln!(lines, "PROBLEM\t{screen}\t{}\t{class}\t{what}", path.display());
        }
    }
}

#[test]
#[ignore]
fn resave_sweep() {
    crate::i18n::set(Some("en"));
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).expect("the list of files");
    let secs = std::env::var("SAVE_EDITOR_FUZZ_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    let out = std::env::var("SAVE_EDITOR_RESAVE_OUT").ok();
    let scratch = std::env::temp_dir().join(format!("use-resave-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    // Backups and settings of the saves made here stay out of the real ones.
    crate::backups::set_root(Some(scratch.join("backups")));
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut lines = String::new();
        let (p, sc) = (PathBuf::from(path), scratch.clone());
        // A save read deep inside itself needs the room the window's thread has.
        let r = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            crate::i18n::set(Some("en"));
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sweep(&p, &sc, secs, &mut lines)));
            if r.is_err() {
                let _ = writeln!(lines, "PROBLEM\t?\t{}\tPANIC\tthe program stopped", p.display());
            }
            lines
        });
        let lines = r.unwrap().join().unwrap_or_default();
        match &out {
            Some(o) => {
                use std::io::Write;
                let mut f = std::fs::OpenOptions::new().create(true).append(true).open(o).unwrap();
                f.write_all(lines.as_bytes()).unwrap();
            }
            None => print!("{lines}"),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
