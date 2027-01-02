//! The friendly "Values" view: every editable value in one aligned, searchable
//! table, grouped into collapsible sections.

use crate::i18n::{tr, trf};
use crate::json_view::pointer_escape;
use crate::names::{self, Names};
use crate::pointers::{PtrMap, ROOT};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, text::LayoutJob, Align, FontId, Layout, RichText, Sense, TextFormat, Ui};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;

/// A row's label and raw key, shared by every row with the same key (array indices and
/// field names repeat across thousands of rows).
struct Label {
    name: String,
    raw_key: String,
    /// `"{name}\n{raw_key}"` lower-cased, for search.
    lc: String,
    /// Where the lower-cased name ends in `lc`.
    name_lc_len: usize,
}

/// Between the names of a row's "where" text ("Party › Actor 1").
const CONTEXT_SEP: &str = " \u{203A} ";

/// The "where" text of every row, kept as a tree of the containers' names: written out in full
/// for each container it can take more room than the save itself. A container always comes
/// after the one it is in, and before any that are beside it.
struct Contexts {
    text: String,
    /// The container each one is in, and where its name ends in `text`. The first is the top.
    nodes: Vec<(u32, usize)>,
}

impl Default for Contexts {
    fn default() -> Self {
        Contexts { text: String::new(), nodes: vec![(0, 0)] }
    }
}

impl Contexts {
    fn add(&mut self, parent: u32, name: &str) -> u32 {
        self.text.push_str(name);
        self.nodes.push((parent, self.text.len()));
        (self.nodes.len() - 1) as u32
    }

    fn name(&self, i: usize) -> &str {
        &self.text[self.nodes[i - 1].1..self.nodes[i].1]
    }

    fn full(&self, i: u32) -> String {
        let mut names = Vec::new();
        let mut at = i as usize;
        while at != 0 {
            names.push(self.name(at));
            at = self.nodes[at].0 as usize;
        }
        names.reverse();
        names.join(CONTEXT_SEP)
    }

    /// For each container, does its text contain `needle` (lower-cased)?
    fn matching(&self, needle: &str) -> Vec<bool> {
        let mut out = vec![needle.is_empty()];
        // The lower-cased text of the container being looked at, and how long it was in each
        // container around it.
        let mut lc = String::new();
        let mut around = vec![(0u32, 0usize)];
        for i in 1..self.nodes.len() {
            let parent = self.nodes[i].0;
            while around.last().is_some_and(|a| a.0 != parent) {
                around.pop();
            }
            lc.truncate(around.last().map_or(0, |a| a.1));
            if parent != 0 {
                lc.push_str(CONTEXT_SEP);
            }
            lc.push_str(&self.name(i).to_lowercase());
            around.push((i as u32, lc.len()));
            out.push(lc.contains(needle));
        }
        out
    }
}

pub struct Row {
    /// Its place in `Model::by_ptr`, which gives its pointer (`Model::ptr`).
    node: u32,
    section: u32,
    pub editable: bool,
    label: Arc<Label>,
    /// Its place in `Model::contexts`.
    context: u32,
}

impl Row {
    pub fn section(&self) -> usize {
        self.section as usize
    }

    pub fn name(&self) -> &str {
        &self.label.name
    }

    pub fn raw_key(&self) -> &str {
        &self.label.raw_key
    }
}

pub struct Section {
    pub title: String,
    pub advanced: bool,
    lc: String,
}

#[derive(Default)]
pub struct Model {
    pub sections: Vec<Section>,
    pub rows: Vec<Row>,
    pub by_ptr: PtrMap,
    contexts: Contexts,
    /// Rows for the "Common edits" group (money, levels...), best first.
    pub common: Vec<usize>,
}

impl Model {
    /// The pointer of row `i`.
    pub fn ptr(&self, i: usize) -> String {
        self.by_ptr.ptr(self.rows[i].node)
    }

    /// Where row `i` is, by the names of the containers it is in ("Party › Actor 1").
    pub fn context(&self, i: usize) -> String {
        self.contexts.full(self.rows[i].context)
    }

    /// The value of row `i` in `root`.
    pub fn value<'a>(&self, root: &'a Value, i: usize) -> Option<&'a Value> {
        self.by_ptr.look_up(root, self.rows[i].node)
    }
}

#[derive(Clone, Copy)]
pub enum Disp {
    Header(usize, usize),
    Item(usize),
    /// A group shown above the sections, and how many values it lists.
    Group(Group, usize),
    /// A value listed again in a group above its own section.
    Extra(usize),
}

/// The groups above the sections: the values the player pinned, and the values most players
/// come to change, picked by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Pinned,
    Common,
}

impl Group {
    /// The number it is opened and closed by, beside the sections' own.
    pub const fn id(self) -> usize {
        match self {
            Group::Pinned => usize::MAX,
            Group::Common => usize::MAX - 1,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Group::Pinned => tr("Pinned"),
            Group::Common => tr("Common edits"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Group::Pinned => tr("Values you pinned. They stay at the top for every save of this game."),
            Group::Common => tr("Values whose names look like money, levels, experience, health, points or item counts. Each is also listed in its own section."),
        }
    }
}

fn is_scalar(v: &Value) -> bool {
    !matches!(v, Value::Object(_) | Value::Array(_))
}

struct Builder<'a> {
    names: &'a Names,
    editable: Option<&'a PtrMap>,
    model: Model,
    /// The pointer of the node being visited; children append to it and truncate back.
    ptr: String,
    /// The container being visited, in `Model::contexts`.
    context: u32,
    /// Labels by raw key, for rows whose label comes from the key alone.
    labels: HashMap<String, Arc<Label>>,
}

fn new_label(name: String, raw_key: &str) -> Arc<Label> {
    // Lower-casing the parts apart gives the same text as lower-casing them joined by a line break.
    let mut lc = name.to_lowercase();
    let name_lc_len = lc.len();
    lc.push('\n');
    lc.push_str(&raw_key.to_lowercase());
    Arc::new(Label { lc, name_lc_len, name, raw_key: raw_key.to_string() })
}

/// Where the node being visited is in the rows' pointers and in the editable ones.
#[derive(Clone, Copy)]
struct At {
    row: u32,
    editable: Option<u32>,
}

const TOP: At = At { row: ROOT, editable: Some(ROOT) };

impl Builder<'_> {
    fn section(&mut self, title: String, advanced: bool) -> usize {
        self.model.sections.push(Section { lc: title.to_lowercase(), title, advanced });
        self.model.sections.len() - 1
    }

    /// Visit the entry `k` of the object at `at`, whose pointer is `self.ptr`.
    fn member(&mut self, v: &Value, k: &str, section: usize, is_section_root: bool, at: At) {
        let len = self.ptr.len();
        self.ptr.push('/');
        push_escaped(&mut self.ptr, k);
        let below = At {
            row: self.model.by_ptr.child_or_add(at.row, &self.ptr[len + 1..]),
            editable: at.editable.and_then(|n| self.editable?.child(n, k)),
        };
        self.collect(v, k, section, is_section_root, below);
        self.ptr.truncate(len);
    }

    /// Visit `v`, whose key is `key` and whose pointer is `self.ptr`, also given as `at`.
    fn collect(&mut self, v: &Value, key: &str, section: usize, is_section_root: bool, at: At) {
        let hide = self.names.hide_meta;
        if hide && (key == "@c" || key == "@") {
            return;
        }
        // RPG Maker wraps lists in a "_data" field; it adds nothing for the reader.
        let is_section_root = is_section_root || (hide && key == "_data");
        let len = self.ptr.len();
        let outer = self.context;
        match v {
            Value::Object(map) => {
                if hide && map.contains_key("@a") && map.keys().all(|k| k == "@a" || k == "@c" || k == "@") {
                    self.ptr.push_str("/@a");
                    let below = At { row: self.model.by_ptr.child_or_add(at.row, "@a"), editable: at.editable.and_then(|n| self.editable?.child(n, "@a")) };
                    self.collect(&map["@a"], key, section, is_section_root, below);
                    self.ptr.truncate(len);
                    return;
                }
                if !is_section_root {
                    let label = names::node_label(self.names, key, &self.ptr, v);
                    self.context = self.model.contexts.add(outer, &label);
                }
                for (k, c) in map {
                    self.member(c, k, section, false, at);
                }
                self.context = outer;
            }
            Value::Array(arr) => {
                if !is_section_root {
                    let label = names::node_label(self.names, key, &self.ptr, v);
                    self.context = self.model.contexts.add(outer, &label);
                }
                let mut index = String::new();
                for (i, c) in arr.iter().enumerate() {
                    index.clear();
                    let _ = write!(index, "{i}");
                    self.ptr.push('/');
                    self.ptr.push_str(&index);
                    let below = At { row: self.model.by_ptr.item_or_add(at.row, i), editable: at.editable.and_then(|n| self.editable?.item(n, i)) };
                    self.collect(c, &index, section, false, below);
                    self.ptr.truncate(len);
                }
                self.context = outer;
            }
            Value::Null => {}
            _ => {
                let label = match self.names.by_ptr.contains_key(self.ptr.as_str()) {
                    true => new_label(names::node_label(self.names, key, &self.ptr, v), key),
                    // Without a name for this exact pointer, a scalar's label depends on its key alone.
                    false => match self.labels.get(key) {
                        Some(l) => l.clone(),
                        None => {
                            let l = new_label(names::node_label(self.names, key, &self.ptr, v), key);
                            self.labels.insert(key.to_string(), l.clone());
                            l
                        }
                    },
                };
                let editable = self.editable.is_none_or(|e| at.editable.is_some_and(|n| e.value(n).is_some()));
                self.model.by_ptr.set(at.row, self.model.rows.len());
                self.model.rows.push(Row { node: at.row, section: section as u32, editable, label, context: self.context });
            }
        }
    }
}

/// Append `key` to a JSON pointer, escaped as `pointer_escape` does.
fn push_escaped(ptr: &mut String, key: &str) {
    if key.contains(['~', '/']) {
        ptr.push_str(&pointer_escape(key));
    } else {
        ptr.push_str(key);
    }
}

pub fn build(root: &Value, names: &Names, editable: Option<&PtrMap>) -> Model {
    let mut b = Builder { names, editable, model: Model::default(), ptr: String::new(), context: 0, labels: HashMap::new() };
    match root {
        Value::Object(map) => {
            if map.values().any(is_scalar) {
                let general = b.section("General".into(), false);
                for (k, v) in map.iter().filter(|(_, v)| is_scalar(v)) {
                    b.member(v, k, general, false, TOP);
                }
            }
            let mut keys: Vec<&String> = map.iter().filter(|(_, v)| !is_scalar(v)).map(|(k, _)| k).collect();
            keys.sort_by_key(|k| names.priority.iter().position(|p| p == *k).unwrap_or(usize::MAX));
            for k in keys {
                if names.hide_meta && (k == "@c" || k == "@") {
                    continue;
                }
                let ptr = format!("/{}", pointer_escape(k));
                let title = names::node_label(names, k, &ptr, &map[k]);
                let s = b.section(title, names.advanced.iter().any(|a| a == k));
                b.member(&map[k], k, s, true, TOP);
            }
        }
        other => {
            let s = b.section("Values".into(), false);
            b.collect(other, "", s, true, TOP);
        }
    }
    let mut model = b.model;
    model.common = common_rows(&model, root);
    model
}

/// The rows of the "Common edits" group: editable numbers outside the advanced sections whose
/// key names money, a level, experience, health, points or a count; best kind first.
fn common_rows(model: &Model, root: &Value) -> Vec<usize> {
    let mut hits: Vec<(u8, usize)> = model
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.editable && !model.sections[r.section()].advanced)
        .filter_map(|(i, r)| Some((crate::pins::common_rank(r.raw_key())?, i)))
        .filter(|&(_, i)| model.value(root, i).is_some_and(Value::is_number))
        .collect();
    hits.sort_unstable();
    // Item counts can run to thousands: a few of them, so the rest of the group shows too.
    let mut counts = 0;
    hits.retain(|&(rank, _)| {
        counts += usize::from(rank == crate::pins::COUNT_RANK);
        rank != crate::pins::COUNT_RANK || counts <= crate::pins::MAX_COMMON_COUNTS
    });
    hits.into_iter().take(crate::pins::MAX_COMMON).map(|(_, i)| i).collect()
}

/// A search: the lower-cased text, and which containers' names it is found in.
struct Search<'a> {
    needle: &'a str,
    contexts: Vec<bool>,
}

impl Search<'_> {
    /// Is it in the name, context, key or section title of row `i`?
    fn text_matches(&self, model: &Model, i: usize) -> bool {
        let (row, needle) = (&model.rows[i], self.needle);
        let section = &model.sections[row.section()];
        if needle.contains('\n') {
            // Matches may span the line breaks between the parts; keep the joined text's answer.
            let (name, key) = row.label.lc.split_at(row.label.name_lc_len);
            return format!("{name}\n{}{key}\n{}", model.context(i).to_lowercase(), section.lc).contains(needle);
        }
        row.label.lc.contains(needle) || self.contexts[row.context as usize] || section.lc.contains(needle)
    }
}

/// A section with at least this many rows is searched on several threads.
const PARALLEL_ROWS: usize = 40_000;

/// Does the text a value shows (see `widgets::display`) contain `needle` (lower-cased)? Text
/// that is plain ASCII is compared without making lower-case copies of it.
fn value_contains(v: &Value, needle: &str) -> bool {
    if let Value::String(s) = v {
        if s.is_ascii() && needle.is_ascii() {
            let (h, n) = (s.as_bytes(), needle.as_bytes());
            return n.is_empty() || (h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n)));
        }
    }
    widgets::display(v).to_lowercase().contains(needle)
}

/// A search for numbers: `=250`, `>100`, `<=5` or `10..20`, alone or after a name (`gold >100`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct NumberTest {
    lo: f64,
    hi: f64,
    /// Whether `lo` and `hi` themselves count.
    ends: (bool, bool),
}

impl NumberTest {
    /// The test at the end of a search, and the text in front of it.
    fn split(needle: &str) -> Option<(NumberTest, &str)> {
        let at = needle.find(['=', '<', '>']).or_else(|| needle.char_indices().rev().find(|(_, c)| c.is_whitespace()).map(|(i, c)| i + c.len_utf8())).unwrap_or(0);
        let (text, test) = (needle[..at].trim(), needle[at..].trim());
        let num = |s: &str| widgets::parse_number(s, false).and_then(|n| n.as_f64()).filter(|n| n.is_finite());
        let (inf, t) = (f64::INFINITY, test);
        let made = |lo, hi, ends| Some(NumberTest { lo, hi, ends });
        let test = if let Some(r) = t.strip_prefix(">=") {
            made(num(r)?, inf, (true, true))
        } else if let Some(r) = t.strip_prefix("<=") {
            made(-inf, num(r)?, (true, true))
        } else if let Some(r) = t.strip_prefix('>') {
            made(num(r)?, inf, (false, true))
        } else if let Some(r) = t.strip_prefix('<') {
            made(-inf, num(r)?, (true, false))
        } else if let Some(r) = t.strip_prefix('=') {
            made(num(r)?, num(r)?, (true, true))
        } else {
            let (a, b) = t.split_once("..")?;
            let (a, b) = (num(a)?, num(b)?);
            made(a.min(b), a.max(b), (true, true))
        };
        test.map(|t| (t, text))
    }

    /// Does a value pass? Numbers a game keeps as text count too.
    fn passes(&self, v: &Value) -> bool {
        let n = match v {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        };
        n.is_some_and(|n| (n > self.lo || (self.ends.0 && n == self.lo)) && (n < self.hi || (self.ends.1 && n == self.hi)))
    }
}

/// Rows to display after search / section collapse / advanced filtering.
pub fn filter(model: &Model, root: &Value, needle: &str, advanced: bool, collapsed: &HashSet<usize>) -> Vec<Disp> {
    filter_with(model, root, needle, advanced, collapsed, &[], false)
}

/// `filter`, with the pinned rows (`pinned`) and, when `common`, the "Common edits" group
/// above the sections. While searching only the sections are listed, so nothing shows twice.
pub fn filter_with(model: &Model, root: &Value, needle: &str, advanced: bool, collapsed: &HashSet<usize>, pinned: &[usize], common: bool) -> Vec<Disp> {
    let needle = needle.trim().to_lowercase();
    let mut out = Vec::new();
    if needle.is_empty() {
        let pinned: Vec<usize> = pinned.iter().copied().filter(|&i| i < model.rows.len() && (advanced || model.rows[i].editable)).collect();
        let group = |g: Group, rows: Vec<usize>, out: &mut Vec<Disp>| {
            if !rows.is_empty() {
                out.push(Disp::Group(g, rows.len()));
                if !collapsed.contains(&g.id()) {
                    out.extend(rows.into_iter().map(Disp::Extra));
                }
            }
        };
        if common {
            let rows = model.common.iter().copied().filter(|i| !pinned.contains(i)).collect();
            group(Group::Pinned, pinned, &mut out);
            group(Group::Common, rows, &mut out);
        } else {
            group(Group::Pinned, pinned, &mut out);
        }
    }
    let test = NumberTest::split(&needle);
    let text = test.map_or(needle.as_str(), |t| t.1);
    let whole = Search { needle: &needle, contexts: if needle.is_empty() { Vec::new() } else { model.contexts.matching(&needle) } };
    let search = Search { needle: text, contexts: if text.is_empty() { Vec::new() } else { model.contexts.matching(text) } };
    // (The browser has one thread and can't start another.)
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut start = 0;
    while start < model.rows.len() {
        let sec = model.rows[start].section();
        let end = model.rows[start..].iter().position(|r| r.section() != sec).map_or(model.rows.len(), |p| start + p);
        let section = &model.sections[sec];
        if advanced || !section.advanced {
            let wanted = |i: usize| {
                let r = &model.rows[i];
                (advanced || r.editable)
                    && match test {
                        Some((t, _)) => model.value(root, i).is_some_and(|v| t.passes(v)) && (text.is_empty() || search.text_matches(model, i)),
                        None => needle.is_empty(),
                    }
                    || !needle.is_empty() && (whole.text_matches(model, i) || model.value(root, i).is_some_and(|v| value_contains(v, &needle)))
            };
            let hits: Vec<usize> = if needle.is_empty() || end - start < PARALLEL_ROWS || threads == 1 {
                (start..end).filter(|&i| wanted(i)).collect()
            } else {
                // Searching the values of millions of rows: split the rows over the cores.
                let per = (end - start).div_ceil(threads);
                std::thread::scope(|sc| {
                    let handles: Vec<_> = (start..end).step_by(per).map(|a| sc.spawn(move || (a..(a + per).min(end)).filter(|&i| wanted(i)).collect::<Vec<usize>>())).collect();
                    handles.into_iter().flat_map(|h| h.join().expect("search worker panicked")).collect()
                })
            };
            if !hits.is_empty() {
                out.push(Disp::Header(sec, hits.len()));
                if !collapsed.contains(&sec) || !needle.is_empty() {
                    out.extend(hits.into_iter().map(Disp::Item));
                }
            }
        }
        start = end;
    }
    out
}

pub struct ViewCtx<'a> {
    pub root: &'a Value,
    /// The structured document, for fields with a fixed list of choices.
    pub tree: Option<&'a crate::tree::TreeDoc>,
    pub baseline: &'a Value,
    pub show_raw_keys: bool,
    pub edits: Vec<(String, Value)>,
    pub toggle_section: Option<usize>,
    pub scroll_to: Option<usize>,
    /// Bulk edit: the rows ticked so far (`None` when bulk edit is off) and the rows whose
    /// tick was clicked this frame.
    pub ticked: Option<&'a HashSet<usize>>,
    pub toggle_tick: Vec<usize>,
    /// "Show in Tree" was chosen for this pointer.
    pub show_in_tree: Option<String>,
    /// A single copied value is waiting: offer "Paste here" on each value.
    pub can_paste_one: bool,
    /// Asked to copy: what it is and the (pointer, value) pairs.
    pub copy: Option<(String, Vec<(String, Value)>)>,
    /// Asked to paste the copied value into this pointer.
    pub paste_at: Option<String>,
    /// The rows pinned for this game (`None`: no pinning here) and the row whose pin was
    /// clicked this frame.
    pub pins: Option<&'a HashSet<usize>>,
    pub toggle_pin: Option<usize>,
}

/// What bulk edit does to each ticked value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkOp {
    Set,
    Add,
    Multiply,
}

impl BulkOp {
    pub const ALL: [BulkOp; 3] = [BulkOp::Set, BulkOp::Add, BulkOp::Multiply];

    pub fn name(self) -> &'static str {
        match self {
            BulkOp::Set => tr("Set to"),
            BulkOp::Add => tr("Add"),
            BulkOp::Multiply => tr("Multiply by"),
        }
    }
}

/// The new value bulk edit gives `cur`, or why it can't (`Ok(None)`: left as it is). Set
/// only changes values of the kind typed: a number sets numbers, true/false sets switches, and
/// other text sets text, so ticking a whole section never turns a name into "99".
pub fn bulk_value(cur: &Value, op: BulkOp, arg: &str) -> Result<Option<Value>, String> {
    let arg = arg.trim();
    let parsed = arg.replace(',', "").parse::<f64>();
    let num = || parsed.clone().map_err(|_| format!("\u{201C}{arg}\u{201D} is not a number"));
    let switch = match arg.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => Some(true),
        "false" | "no" | "off" => Some(false),
        _ => None,
    };
    if op == BulkOp::Set && !matches!(cur, Value::Number(_)) {
        return Ok(match cur {
            Value::Bool(_) => switch.map(Value::Bool),
            Value::String(_) if parsed.is_err() && switch.is_none() => Some(Value::String(arg.to_string())),
            _ => None,
        });
    }
    if op == BulkOp::Set && (switch.is_some() || parsed.is_err()) {
        return Ok(None);
    }
    match (cur, op) {
        (Value::Number(n), _) => {
            let x = num()?;
            let old = n.as_f64().unwrap_or(0.0);
            let new = match op {
                BulkOp::Set => x,
                BulkOp::Add => old + x,
                BulkOp::Multiply => old * x,
            };
            if !new.is_finite() {
                return Err("the result is too big".into());
            }
            let whole = n.is_i64() || n.is_u64();
            Ok(Some(if whole {
                let r = new.round();
                if r < 0.0 && n.is_u64() && !n.is_i64() {
                    Value::from(0u64)
                } else if r >= 0.0 && r <= u64::MAX as f64 {
                    Value::from(r as u64)
                } else if r >= i64::MIN as f64 {
                    Value::from(r as i64)
                } else {
                    return Err("the result is too big".into());
                }
            } else {
                serde_json::Number::from_f64(new).map(Value::Number).ok_or("the result is not a number")?
            }))
        }
        _ => Ok(None),
    }
}

/// The height of a row.
fn row_h() -> f32 {
    if crate::touch::on() { crate::touch::target() } else { 34.0 }
}

/// The list is at least this wide when each row has its pin button.
const PIN_BUTTON_FROM: f32 = 520.0;
/// The width of a value's box on a phone with a touch screen.
const PHONE_BOX: f32 = 96.0;

pub fn show(ui: &mut Ui, model: &Model, disp: &[Disp], collapsed: &HashSet<usize>, ctx: &mut ViewCtx) {
    let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(target) = ctx.scroll_to.take() {
        if let Some(pos) = disp.iter().position(|d| matches!(d, Disp::Item(i) if *i == target)) {
            let spacing = ui.spacing().item_spacing.y;
            area = area.vertical_scroll_offset(((pos as f32) - 3.0).max(0.0) * (row_h() + spacing));
        }
    }
    let out_area = area.show_rows(ui, row_h(), disp.len(), |ui, range| {
        let full_w = ui.available_width();
        // For a finger the box, Max and the revert button beside it come first.
        let name_w = match crate::touch::on() {
            true if full_w < PIN_BUTTON_FROM => full_w - 14.0 - PHONE_BOX - 8.0 - 2.0 * 8.0 - 76.0,
            true => (full_w - 460.0).clamp(110.0, 460.0),
            false => (full_w * 0.4).clamp(110.0, 460.0),
        };
        let name_w = if ctx.ticked.is_some() { (name_w - 28.0).max(80.0) } else { name_w };
        for idx in range {
            match disp[idx] {
                Disp::Header(sec, count) => {
                    let s = &model.sections[sec];
                    let mut right = format!("{count}");
                    if s.advanced {
                        right = format!("{}  \u{00B7}  {right}", tr("rarely needed"));
                    }
                    let resp = header_row(ui, full_w, &s.title, &right, !collapsed.contains(&sec));
                    if resp.clicked() {
                        ctx.toggle_section = Some(sec);
                    }
                    resp.context_menu(|ui| {
                        if ui.button(crate::i18n::trf("Copy all of {0} for another save", &[&s.title])).clicked() {
                            let values: Vec<(String, Value)> = model
                                .rows
                                .iter()
                                .enumerate()
                                .filter(|(_, r)| r.section() == sec && r.editable)
                                .filter_map(|(i, _)| Some((model.ptr(i), model.value(ctx.root, i)?.clone())))
                                .collect();
                            ctx.copy = Some((s.title.clone(), values));
                            ui.close_menu();
                        }
                    });
                }
                Disp::Group(g, count) => {
                    let resp = header_row(ui, full_w, g.title(), &format!("{count}"), !collapsed.contains(&g.id())).on_hover_text(g.hint());
                    if resp.clicked() {
                        ctx.toggle_section = Some(g.id());
                    }
                }
                Disp::Item(i) => value_row(ui, model, i, full_w, name_w, false, ctx),
                // The same value shown again at the top: its own ids, so the two copies' fields don't clash.
                Disp::Extra(i) => {
                    ui.push_id(("values_extra", idx), |ui| value_row(ui, model, i, full_w, name_w, true, ctx));
                }
            }
        }
    });
    crate::gamepad::mark_area(ui, &out_area);
}

/// A section heading row that opens and closes.
fn header_row(ui: &mut Ui, full_w: f32, title: &str, right: &str, open: bool) -> egui::Response {
    let (row_rect, resp) = ui.allocate_exact_size(egui::vec2(full_w, row_h()), Sense::click());
    // A painted row: tell screen readers it's a heading that opens and closes (Enter or Space work as a click).
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, title));
    let painter = ui.painter();
    let fill = if resp.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().faint_bg_color };
    painter.rect_filled(row_rect.shrink2(egui::vec2(0.0, 2.0)), 6.0, fill);
    let c = ui.visuals().strong_text_color();
    let chevron = if open { theme::icon::DOWN } else { theme::icon::RIGHT };
    painter.text(row_rect.left_center() + egui::vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, chevron, FontId::new(14.0, theme::icons_family()), c);
    painter.text(row_rect.left_center() + egui::vec2(32.0, 0.0), egui::Align2::LEFT_CENTER, title, FontId::new(crate::theme::size::PANEL, theme::semibold_family()), c);
    painter.text(row_rect.right_center() - egui::vec2(12.0, 0.0), egui::Align2::RIGHT_CENTER, right, FontId::new(crate::theme::size::CAPTION, egui::FontFamily::Proportional), ui.visuals().weak_text_color());
    resp
}

/// The pin beside a value: drawn (the built-in fonts have no pin symbol), filled when pinned.
fn pin_button(ui: &mut Ui, pinned: bool, row_hovered: bool) -> egui::Response {
    let size = egui::vec2(crate::touch::target(), crate::touch::target());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (name, tip) = if pinned {
        (tr("Unpin"), tr("Unpin: stop showing this value at the top for this game's saves"))
    } else {
        (tr("Pin"), tr("Pin: show this value at the top of the list for every save of this game"))
    };
    let resp = widgets::named(resp, egui::WidgetType::Button, name).on_hover_text(tip);
    let color = if pinned {
        theme::fg(ui, theme::accent())
    } else if resp.hovered() || resp.has_focus() {
        ui.visuals().strong_text_color()
    } else if row_hovered {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.45)
    };
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let c = rect.center();
    let head = c + egui::vec2(0.0, -3.0);
    let stroke = egui::Stroke::new(1.5_f32, color);
    ui.painter().line_segment([head + egui::vec2(0.0, 4.0), c + egui::vec2(0.0, 8.0)], stroke);
    if pinned {
        ui.painter().circle_filled(head, 4.5, color);
    } else {
        ui.painter().circle_stroke(head, 4.0, stroke);
    }
    resp
}

/// One value: its name, where it is, the field to edit it, and the revert and pin buttons.
/// `extra`: shown again in a group above the sections, so where it is starts with its section.
fn value_row(ui: &mut Ui, model: &Model, i: usize, full_w: f32, name_w: f32, extra: bool, ctx: &mut ViewCtx) {
    let row_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(full_w, row_h()));
    let r = &model.rows[i];
    let ptr = model.ptr(i);
    let section = &model.sections[r.section()].title;
    // ("General" holds the values at the top of the save: naming it adds nothing.)
    let where_ = model.context(i);
    let context = match (extra && section != "General", where_.is_empty()) {
        (true, true) => section.clone(),
        (true, false) => format!("{section} \u{203A} {where_}"),
        (false, _) => where_,
    };
    let Some(v) = ctx.root.pointer(&ptr) else {
        ui.allocate_exact_size(egui::vec2(full_w, row_h()), Sense::hover());
        return;
    };
    let modified = ctx.baseline.pointer(&ptr) != Some(v);
    let hovered = ui.rect_contains_pointer(row_rect);
    if hovered {
        ui.painter().rect_filled(row_rect, 0.0, ui.visuals().faint_bg_color);
    }
    if modified {
        let bar = egui::Rect::from_min_size(row_rect.min + egui::vec2(2.0, 6.0), egui::vec2(3.0, row_h() - 12.0));
        ui.painter().rect_filled(bar, 0.0, theme::fg(ui, theme::MODIFIED));
    }
    let pinned = ctx.pins.map(|p| p.contains(&i));
    ui.allocate_ui_with_layout(egui::vec2(full_w, row_h()), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(egui::vec2(full_w, row_h()));
        ui.add_space(14.0);
        if let Some(t) = ctx.ticked {
            let mut on = t.contains(&i);
            let tip = if r.editable { tr("Tick to include in Bulk edit") } else { tr("Read-only: bulk edit leaves it alone") };
            if crate::widgets::square(ui, |ui| ui.add_enabled(r.editable, egui::Checkbox::without_text(&mut on))).on_hover_text(tip).clicked() {
                ctx.toggle_tick.push(i);
            }
        }
        // Name column.
        ui.allocate_ui_with_layout(egui::vec2(name_w, row_h()), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(name_w);
            let font = egui::TextStyle::Body.resolve(ui.style());
            let mut job = LayoutJob::default();
            if !context.is_empty() {
                // The name is what tells rows apart, so where the column is too narrow for
                // both it is the "where" text in front that is cut short, from its start.
                let lines = if crate::touch::on() { 1.8 } else { 1.0 };
                let room = name_w * lines - text_width(ui, r.name(), &font) - 4.0;
                let shown = fit_context(&context, room, |t| text_width(ui, t, &font));
                job.append(&shown, 0.0, TextFormat::simple(font.clone(), ui.visuals().weak_text_color()));
            }
            let name_color = if modified { theme::fg(ui, theme::MODIFIED) } else { ui.visuals().strong_text_color() };
            job.append(r.name(), 0.0, TextFormat::simple(font.clone(), name_color));
            if ctx.show_raw_keys && names::raw_differs(r.raw_key(), r.name()) {
                let small = FontId::new(crate::theme::size::CAPTION, font.family.clone());
                job.append(r.raw_key(), 8.0, TextFormat::simple(small, theme::fg(ui, theme::RAW_KEY)));
            }
            let label = egui::Label::new(job.clone()).sense(Sense::click());
            let label = if crate::touch::on() {
                // Tall enough for a name on two lines.
                job.wrap = egui::text::TextWrapping { max_width: name_w, max_rows: 2, ..Default::default() };
                egui::Label::new(ui.fonts(|f| f.layout_job(job))).sense(Sense::click())
            } else {
                label.truncate()
            };
            let label = ui.add(label);
            label.context_menu(|ui| {
                if ui.button(tr("Copy for another save")).on_hover_text(tr("Then paste it into another open save (or another field)")).clicked() {
                    ctx.copy = Some((r.name().to_string(), vec![(ptr.clone(), v.clone())]));
                    ui.close_menu();
                }
                if ctx.can_paste_one && r.editable && ui.button(tr("Paste here")).clicked() {
                    ctx.paste_at = Some(ptr.clone());
                    ui.close_menu();
                }
                if let Some(p) = pinned {
                    if ui.button(if p { tr("Unpin") } else { tr("Pin to the top") }).clicked() {
                        ctx.toggle_pin = Some(i);
                        ui.close_menu();
                    }
                }
            });
            label.on_hover_ui(|ui| {
                ui.label(RichText::new(r.name()).strong());
                if !context.is_empty() {
                    ui.label(trf("in {0}", &[&context]));
                }
                ui.weak(trf("key: {0}   ({1})", &[&r.raw_key(), &widgets::type_name(v)]));
                ui.weak(trf("path: {0}", &[&ptr]));
                if let Some(note) = ctx.tree.and_then(|t| crate::risks::note_for(&t.kind_name, ctx.tree, None, &ptr, v)) {
                    ui.label(trf("Note: {0}", &[&crate::i18n::tr_any(note)]));
                }
            });
        });
        // Value column, leaving room for the revert and pin buttons.
        let w = match crate::touch::on() {
            true if full_w < PIN_BUTTON_FROM => PHONE_BOX,
            true => (ui.available_width() - 320.0).clamp(120.0, 420.0),
            false => (ui.available_width() - 120.0).clamp(120.0, 420.0),
        };
        let choices = if r.editable { ctx.tree.and_then(|t| t.choices(&ptr)) } else { None };
        let opts = widgets::EditOpts { tree: ctx.tree, baseline: Some(ctx.baseline), name: Some(r.name()), spoken: None, kind: ctx.tree.map(|t| t.kind_name.as_str()), show_in_tree: true, reset_button: false, most: None };
        let edit = match (choices, v) {
            (Some(list), Value::String(cur)) => widgets::choice_editor_named(ui, &ptr, cur, &list, w, r.name()),
            _ => {
                let o = widgets::value_editor_ex(ui, &ptr, v, r.editable, w, &opts);
                if o.go_to_tree {
                    ctx.show_in_tree = Some(ptr.clone());
                }
                o.edit
            }
        };
        if let Some(nv) = edit {
            ctx.edits.push((ptr.clone(), nv));
        }
        if modified {
            let old = ctx.baseline.pointer(&ptr).map(widgets::display).unwrap_or_default();
            let tip = trf("Revert to original: {0}", &[&old]);
            let btn = widgets::icon_button(ui, widgets::icon(theme::icon::REVERT).size(12.0), &tip, &tip);
            if btn.clicked() {
                if let Some(orig) = ctx.baseline.pointer(&ptr) {
                    ctx.edits.push((ptr.clone(), orig.clone()));
                }
            }
        }
        // On a phone-width list there is no room for it: the name's menu (a long press) pins.
        if let Some(p) = pinned.filter(|_| full_w >= PIN_BUTTON_FROM) {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if pin_button(ui, p, hovered).clicked() {
                    ctx.toggle_pin = Some(i);
                }
            });
        }
    });
}

/// How wide `text` is drawn in `font`.
fn text_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE).size().x)
}

/// A row's "where" text with its separator ("Party › Actor 1 › "), shortened from the front
/// ("… › Actor 1 › ", then "… › ") until it is at most `room` wide.
fn fit_context(context: &str, room: f32, width: impl Fn(&str) -> f32) -> String {
    const SEP: &str = " \u{203A} ";
    let full = format!("{context}{SEP}");
    if width(&full) <= room {
        return full;
    }
    let parts: Vec<&str> = context.split(SEP).collect();
    for from in 1..parts.len() {
        let t = format!("\u{2026}{SEP}{}{SEP}", parts[from..].join(SEP));
        if width(&t) <= room {
            return t;
        }
    }
    format!("\u{2026}{SEP}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn narrow_name_column_keeps_the_end_of_the_path() {
        let w = |t: &str| t.chars().count() as f32;
        assert_eq!(fit_context("Members \u{203A} #0 Hero", 40.0, w), "Members \u{203A} #0 Hero \u{203A} ");
        assert_eq!(fit_context("Members \u{203A} #0 Hero", 14.0, w), "\u{2026} \u{203A} #0 Hero \u{203A} ");
        assert_eq!(fit_context("Members \u{203A} #0 Hero", 5.0, w), "\u{2026} \u{203A} ");
        assert_eq!(fit_context("Members", 3.0, w), "\u{2026} \u{203A} ");
    }

    use super::*;
    use serde_json::json;

    #[test]
    fn value_search_matches_the_displayed_text_ignoring_case() {
        for (v, needle, want) in [
            (json!("Iron Sword"), "sword", true),
            (json!("Iron Sword"), "axe", false),
            (json!("Caf\u{e9} Noir"), "caf\u{e9}", true),
            (json!(1500), "50", true),
        ] {
            assert_eq!(value_contains(&v, needle), widgets::display(&v).to_lowercase().contains(needle), "{v} / {needle}");
            assert_eq!(value_contains(&v, needle), want, "{v} / {needle}");
        }
    }

    #[test]
    fn number_searches() {
        let root = json!({"Player": {"gold": 1250, "gems": 25, "hp": 87.5, "score": "250"}, "Shop": {"gold": 25}});
        let model = build(&root, &Names::default(), None);
        let hits = |q: &str| {
            let rows = filter(&model, &root, q, true, &HashSet::new());
            rows.iter().filter_map(|d| if let Disp::Item(i) = d { model.value(&root, *i).cloned() } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(hits("=25"), [json!(25), json!(25)]);
        assert_eq!(hits(">100"), [json!(1250), json!("250")]);
        assert_eq!(hits("80..90"), [json!(87.5)]);
        assert_eq!(hits("gold <100"), [json!(25)]);
        assert_eq!(hits("gold 1000..2000"), [json!(1250)]);
        assert_eq!(hits("25").len(), 4, "plain digits still search in the text of a value");
        assert_eq!(hits("\u{3000}25\u{3000}\u{a0}7"), Vec::<Value>::new());
        assert_eq!(NumberTest::split("<b>"), None);
        assert_eq!(NumberTest::split("a..b"), None);
    }

    #[test]
    fn searching_in_parallel_gives_the_serial_answer() {
        let names = Names::default();
        let rows: Vec<Value> = (0..(PARALLEL_ROWS + 5_000)).map(|i| json!({"id": i, "tag": format!("Item {}", i % 97)})).collect();
        let root = json!({"List": rows});
        let model = build(&root, &names, None);
        let hits = filter(&model, &root, "item 42", true, &HashSet::new());
        let direct = (0..PARALLEL_ROWS + 5_000).filter(|i| i % 97 == 42).count();
        assert!(matches!(hits.first(), Some(Disp::Header(_, n)) if *n == direct), "{} rows expected", direct);
        let items: Vec<usize> = hits.iter().filter_map(|d| if let Disp::Item(i) = d { Some(*i) } else { None }).collect();
        assert!(items.windows(2).all(|w| w[0] < w[1]), "rows stay in order");
    }

    /// A large nested document with keys that repeat across many rows.
    fn big_doc() -> Value {
        let actors: Vec<Value> = (0..300)
            .map(|i| json!({"name": format!("Hero {i}"), "level": i % 50, "maxHp": 100 + i, "equips": [i, i + 1, null, {"slot/one": "Sword~1"}]}))
            .collect();
        let mut sw = serde_json::Map::new();
        for i in 0..200 {
            sw.insert(format!("switch_{i}"), json!(i % 3 == 0));
        }
        json!({"gold": 1234, "playTime": 5.5, "actors": actors, "switches": sw, "map": {"mapId": 7, "events": [[1, 2], [3, "ΣΑΣ"]]}})
    }

    #[test]
    fn a_search_finds_rows_by_the_places_they_are_in() {
        let model = build(&big_doc(), &Names::default(), None);
        for needle in ["hero 12", "equips", "0 \u{203a} eq", "#12 hero 12 \u{203a} equips \u{203a} #3", "events \u{203a} #1", " \u{203a} ", "none of them"] {
            let found = model.contexts.matching(needle);
            for (i, row) in model.rows.iter().enumerate() {
                assert_eq!(found[row.context as usize], model.context(i).to_lowercase().contains(needle), "{needle:?} in {:?}", model.context(i));
            }
        }
    }

    #[test]
    fn model_rows_and_search() {
        let doc = big_doc();
        let model = build(&doc, &Names::default(), None);
        assert_eq!(model.rows.len(), 2 + 300 * 6 + 200 + 5);
        assert_eq!(model.sections.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["General", "Actors", "Switches", "Map"]);
        let show = |i: usize| {
            let r = &model.rows[i];
            format!("{}|{}|{}|{}|{}|{}", model.ptr(i), r.section(), model.context(i), r.name(), r.raw_key(), r.editable)
        };
        assert_eq!(show(0), "/gold|0||Gold|gold|true");
        assert_eq!(show(1), "/playTime|0||Play Time|playTime|true");
        assert_eq!(show(2), "/actors/0/name|1|#0 Hero 0|Name|name|true");
        assert_eq!(show(5), "/actors/0/equips/0|1|#0 Hero 0 \u{203A} Equips|#0|0|true");
        assert_eq!(show(7), "/actors/0/equips/3/slot~1one|1|#0 Hero 0 \u{203A} Equips \u{203A} #3|Slot/one|slot/one|true");
        assert_eq!(show(2 + 299 * 6 + 2), "/actors/299/maxHp|1|#299 Hero 299|Max HP|maxHp|true");
        assert_eq!(show(2 + 1800), "/switches/switch_0|2||Switch 0|switch_0|true");
        assert_eq!(show(2 + 1800 + 200 + 4), "/map/events/1/1|3|Events \u{203A} #1|#1|1|true");
        for i in 0..model.rows.len() {
            let ptr = model.ptr(i);
            assert_eq!(model.by_ptr[&ptr], i);
            assert!(doc.pointer(&ptr).is_some_and(|v| model.value(&doc, i) == Some(v)), "{ptr}");
        }
        // Rows with the same key share one label.
        assert!(Arc::ptr_eq(&model.rows[2 + 3].label, &model.rows[2 + 6 + 3].label));

        let items = |needle: &str, advanced: bool| -> Vec<String> {
            filter(&model, &doc, needle, advanced, &HashSet::new())
                .into_iter()
                .map(|d| match d {
                    Disp::Header(s, n) => format!("[{} {n}]", model.sections[s].title),
                    Disp::Item(i) => model.ptr(i),
                    Disp::Group(g, n) => format!("<{g:?} {n}>"),
                    Disp::Extra(i) => format!("+{}", model.ptr(i)),
                })
                .collect()
        };
        // Name, context, raw key, section title and value all match.
        assert_eq!(items("hero 17 ", true)[..3], ["[Actors 66]", "/actors/17/name", "/actors/17/level"]);
        assert_eq!(items("MAX hp", true).len(), 301);
        assert_eq!(items("maxhp", true).len(), 301);
        assert_eq!(items("slot/", true).len(), 301);
        assert_eq!(items("sword~1", true).len(), 301);
        assert_eq!(items("switches", true).len(), 201);
        assert_eq!(items("\u{3c3}\u{3b1}\u{3c2}", true), ["[Map 1]", "/map/events/1/1"]);
        assert_eq!(items("events \u{203A} #0", true), ["[Map 2]", "/map/events/0/0", "/map/events/0/1"]);
        assert_eq!(items("1234", true), ["[General 1]", "/gold"]);
        assert!(items("no such text", true).is_empty());
        assert_eq!(items("", true).len(), model.rows.len() + 4);
        // Text spanning the parts matches only in the order name, context, key, section.
        assert!(items("name\nname", true).is_empty());
        assert_eq!(items("hp\n#4 hero 4\nmaxhp\nactors", true), ["[Actors 1]", "/actors/4/maxHp"]);
        assert_eq!(items("name\n#0 hero 0\nname", true), ["[Actors 1]", "/actors/0/name"]);
        assert_eq!(items("switch_5\nswitches", true), ["[Switches 1]", "/switches/switch_5"]);

        // Read-only rows are left out unless advanced rows are shown.
        let editable: PtrMap = [("/gold", 0)].into_iter().collect();
        let ro = build(&doc, &Names::default(), Some(&editable));
        assert_eq!(ro.rows.iter().filter(|r| r.editable).count(), 1);
        assert_eq!(filter(&ro, &doc, "", false, &HashSet::new()).len(), 2);
        assert_eq!(filter(&ro, &doc, "", true, &HashSet::new()).len(), model.rows.len() + 4);
    }

    #[test]
    fn pinned_and_common_values_come_first_and_only_without_a_search() {
        let doc = json!({"MiniMapZoom": 2, "bValidSaveGameData": true, "Gold": 500, "Player": {"Level": 12, "MaxHp": 300, "Name": "Hero"}, "Bag": [{"ItemId": 4, "Count": 3}], "Options": {"MusicVolume": 80}});
        let model = build(&doc, &Names::default(), None);
        let ptrs = |d: &[Disp]| -> Vec<String> {
            d.iter()
                .map(|d| match *d {
                    Disp::Header(s, n) => format!("[{} {n}]", model.sections[s].title),
                    Disp::Item(i) => model.ptr(i),
                    Disp::Group(g, n) => format!("<{g:?} {n}>"),
                    Disp::Extra(i) => format!("+{}", model.ptr(i)),
                })
                .collect()
        };
        // Money first, then levels, health and counts; settings and ids are left out.
        assert_eq!(model.common.iter().map(|&i| model.ptr(i)).collect::<Vec<_>>(), ["/Gold", "/Player/Level", "/Player/MaxHp", "/Bag/0/Count"]);
        let none = HashSet::new();
        let zoom = model.by_ptr["/MiniMapZoom"];
        let gold = model.by_ptr["/Gold"];
        let d = filter_with(&model, &doc, "", false, &none, &[zoom, gold], true);
        assert_eq!(ptrs(&d)[..7], ["<Pinned 2>", "+/MiniMapZoom", "+/Gold", "<Common 3>", "+/Player/Level", "+/Player/MaxHp", "+/Bag/0/Count"]);
        assert_eq!(ptrs(&d)[7], "[General 3]");
        // With a game screen there is no Common edits group, and a search lists only the sections.
        assert_eq!(ptrs(&filter_with(&model, &doc, "", false, &none, &[gold], false))[..3], ["<Pinned 1>", "+/Gold", "[General 3]"]);
        assert_eq!(ptrs(&filter_with(&model, &doc, "gold", false, &none, &[gold], true)), ["[General 1]", "/Gold"]);
        // A closed group keeps its heading.
        let closed: HashSet<usize> = [Group::Common.id()].into_iter().collect();
        assert_eq!(ptrs(&filter_with(&model, &doc, "", false, &closed, &[], true))[..2], ["<Common 4>", "[General 3]"]);
        assert_eq!(filter(&model, &doc, "", false, &none).len(), filter_with(&model, &doc, "", false, &none, &[], false).len());
    }

    #[test]
    fn bulk_values() {
        assert_eq!(bulk_value(&json!(10), BulkOp::Set, "99").unwrap(), Some(json!(99)));
        assert_eq!(bulk_value(&json!(10), BulkOp::Add, "5").unwrap(), Some(json!(15)));
        assert_eq!(bulk_value(&json!(10), BulkOp::Multiply, "1.5").unwrap(), Some(json!(15)));
        assert_eq!(bulk_value(&json!(10), BulkOp::Add, "-25").unwrap(), Some(json!(-15)));
        assert_eq!(bulk_value(&json!(1.5), BulkOp::Multiply, "2").unwrap(), Some(json!(3.0)));
        assert_eq!(bulk_value(&json!(10), BulkOp::Set, "1,000").unwrap(), Some(json!(1000)));
        assert_eq!(bulk_value(&json!(10), BulkOp::Set, "lots").unwrap(), None);
        assert!(bulk_value(&json!(10), BulkOp::Add, "lots").is_err());
        // Set changes only values of the kind typed.
        assert_eq!(bulk_value(&json!(true), BulkOp::Set, "off").unwrap(), Some(json!(false)));
        assert_eq!(bulk_value(&json!(true), BulkOp::Set, "0").unwrap(), None);
        assert_eq!(bulk_value(&json!(10), BulkOp::Set, "true").unwrap(), None);
        assert_eq!(bulk_value(&json!("a"), BulkOp::Set, "99").unwrap(), None);
        assert_eq!(bulk_value(&json!("a"), BulkOp::Set, "b").unwrap(), Some(json!("b")));
        assert_eq!(bulk_value(&json!(true), BulkOp::Add, "1").unwrap(), None);
        assert_eq!(bulk_value(&json!("a"), BulkOp::Multiply, "2").unwrap(), None);
    }
}
