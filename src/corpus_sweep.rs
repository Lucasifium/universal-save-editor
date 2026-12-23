//! Checks over a folder of sample saves, one subfolder per game (ignored by default):
//!
//!     SAVE_EDITOR_CORPUS=/path/to/saves cargo test --release corpus_sweep -- --ignored --nocapture
//!
//! Every file is opened as the app opens it, then put through four checks. The problems are
//! written, grouped by kind, to `SAVE_EDITOR_CORPUS_OUT` (Markdown; standard output without it).
//!
//! 1. Detection: the screen the file opens on, every table-driven screen whose markers also
//!    match it, and screens that files of more than one folder open on. Made-up saves built from
//!    each table-driven screen's description are checked against the other screens too.
//! 2. Unknown data: copies with bytes appended, an unknown key or element added (JSON, XML, INI),
//!    or a version number raised by one. Each copy must open somewhere else (refused, or a
//!    generic view), or open on the same screen and keep the unknown part when saved.
//! 3. Minimal diff: one edit, saved, compared byte by byte with the original. Only the value
//!    (and a few checksum or length bytes) may change; an unchanged save must be identical.
//! 4. Edge values: each field is set to 0, -1, the integer type limits, 2^31, 2^53, the ends
//!    of its own range and one past them, empty, very long and unusual text (quotes, line
//!    breaks, emoji, CJK). Each value must be refused when it is set, or read back exactly
//!    from the saved file. (JSON numbers cannot hold NaN or infinity, so those can't be entered.)
//!
//! A file must also open as the same values every time (no map iterated in hash order).
//!
//! The files are only read; edits are made in memory. Settings: `SAVE_EDITOR_CORPUS_ONLY`
//! (comma-separated folder names), `SAVE_EDITOR_CORPUS_PER_DIR` (files per folder, 10),
//! `SAVE_EDITOR_CORPUS_MAX_MB` (larger files are skipped, 50), `SAVE_EDITOR_CORPUS_FIELDS`
//! (fields per file, 200), `SAVE_EDITOR_CORPUS_SECS` (time per file, 8),
//! `SAVE_EDITOR_CORPUS_THREADS` (4).

use crate::formats::{decode_with, describe, encode, verified, Content, Decoded, Options};
use crate::game_ui::simple;
use crate::sample_check::screen_of;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One problem: its kind, where, and how to see it again.
#[derive(Clone, Debug)]
struct Finding {
    class: &'static str,
    folder: String,
    file: String,
    detail: String,
}

/// What a file opened as (for the detection matrix).
struct Opened {
    folder: String,
    kind: String,
    screen: Option<String>,
}

const MARK: &str = "ZzUnknownField7";
const TRAILER: &[u8] = b"\x00ZzUnknownTrailer7\x00";

/// Files that are pictures, notes or downloads rather than saves.
const SKIP_EXT: &[&str] = &["txt", "md", "url", "log", "png", "bmp", "jpg", "jpeg", "gif", "tga", "webp", "ico", "nfo", "html", "htm", "pdf", "exe", "dll", "7z", "rar"];

fn env_num(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn panic_text(e: Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 60 {
        format!("{}… ({} chars)", s.chars().take(40).collect::<String>(), s.chars().count())
    } else {
        s
    }
}

/// Files of one folder (recursively), spread evenly over the sorted list when there are more than `cap`.
fn pick_files(dir: &Path, cap: usize, max_bytes: u64) -> (Vec<PathBuf>, usize) {
    let mut all = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                stack.push(p);
            } else if meta.len() > 0 && meta.len() <= max_bytes {
                let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if !SKIP_EXT.contains(&ext.as_str()) && name != "SOURCE.txt" {
                    all.push(p);
                }
            }
        }
    }
    all.sort();
    let total = all.len();
    if all.len() > cap && cap > 0 {
        let step = all.len() as f64 / cap as f64;
        all = (0..cap).map(|i| all[(i as f64 * step) as usize].clone()).collect();
    }
    (all, total)
}

/// The kind name and tree the screens are detected from.
fn kind_root(c: &Content) -> Option<(&str, &Value)> {
    match c {
        Content::Tree(t) => Some((t.kind_name.as_str(), &t.view)),
        Content::Json { value, .. } => Some(("JSON", value)),
        _ => None,
    }
}

pub(crate) fn root(c: &Content) -> Option<&Value> {
    kind_root(c).map(|(_, v)| v)
}

/// Every table-driven screen whose markers match.
fn matching_specs(c: &Content) -> Vec<&'static str> {
    let Some((kind, root)) = kind_root(c) else { return vec![] };
    simple::all().iter().filter(|s| s.matches(kind, root)).map(|s| s.name).collect()
}

/// The editable values, spread over the document, at most `n`.
pub(crate) fn fields(c: &Content, n: usize) -> Vec<String> {
    let mut out: Vec<String> = match c {
        Content::Tree(t) => t.editable.keys().filter(|p| t.view.pointer(p).is_some_and(|v| !v.is_object() && !v.is_array())).cloned().collect(),
        Content::Json { value, .. } => {
            let mut out = Vec::new();
            fn walk(v: &Value, p: String, out: &mut Vec<String>) {
                match v {
                    Value::Object(m) => m.iter().for_each(|(k, c)| walk(c, format!("{p}/{}", k.replace('~', "~0").replace('/', "~1")), out)),
                    Value::Array(a) => a.iter().enumerate().for_each(|(i, c)| walk(c, format!("{p}/{i}"), out)),
                    Value::Null => {}
                    _ => out.push(p),
                }
            }
            walk(value, String::new(), &mut out);
            out
        }
        _ => vec![],
    };
    out.sort();
    let step = (out.len() / n.max(1)).max(1);
    out.into_iter().step_by(step).take(n).collect()
}

/// Sets one value the way the app does. `Err` is the format refusing it.
fn set(c: &mut Content, p: &str, v: Value) -> Result<(), String> {
    match c {
        Content::Tree(t) => t.set(p, v).map(|_| {
            t.take_derived();
        }),
        Content::Json { value, .. } => match value.pointer_mut(p) {
            Some(t) => {
                *t = v;
                Ok(())
            }
            None => Err("no such value".into()),
        },
        _ => Err("not editable".into()),
    }
}

pub(crate) fn get<'a>(c: &'a Content, p: &str) -> Option<&'a Value> {
    root(c).and_then(|r| r.pointer(p))
}

/// A plausible other value (as the edit spread in `bughunt` makes), for the minimal-diff check.
pub(crate) fn plausible(c: &Content, p: &str) -> Option<Value> {
    let cur = get(c, p)?;
    if let Content::Tree(t) = c {
        if let Some(list) = t.choices(p) {
            return list.iter().find(|x| Some(x.as_str()) != cur.as_str()).map(|x| Value::from(x.clone()));
        }
    }
    Some(match cur {
        Value::Bool(b) => Value::Bool(!b),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(0), _) => Value::from(1),
            (Some(i), _) => Value::from(i - 1),
            (_, Some(f)) => crate::tree::num(f / 2.0),
            _ => return None,
        },
        Value::String(s) if s.is_empty() => Value::from("A"),
        Value::String(s) => {
            let mut c: Vec<char> = s.chars().collect();
            let last = c.len() - 1;
            c[last] = if c[last] == 'A' { 'B' } else { 'A' };
            Value::from(c.into_iter().collect::<String>())
        }
        _ => return None,
    })
}

/// The edge values to try on a field.
fn edge_values(c: &Content, p: &str) -> Vec<Value> {
    let Some(cur) = get(c, p) else { return vec![] };
    if let Content::Tree(t) = c {
        // A drop-down only offers its own entries.
        if t.choices(p).is_some() {
            return vec![];
        }
    }
    match cur {
        Value::Number(n) => {
            let mut v: Vec<Value> = if n.as_i64().is_some() || n.as_u64().is_some() {
                vec![
                    Value::from(0),
                    Value::from(-1),
                    Value::from(i32::MAX),
                    Value::from(i32::MIN),
                    Value::from(1i64 << 31),
                    Value::from(u32::MAX),
                    Value::from(1i64 << 53),
                    Value::from((1i64 << 53) + 1),
                    Value::from(i64::MAX),
                    Value::from(i64::MIN),
                ]
            } else {
                [0.0, -1.0, 0.1, 3.0e38, 3.5e38, 1e300, -1e300, 9007199254740993.0].into_iter().map(crate::tree::num).collect()
            };
            if let Content::Tree(t) = c {
                if let Some((lo, hi)) = t.range(p) {
                    v.push(lo.clone());
                    v.push(hi.clone());
                    if let (Some(lo), Some(hi)) = (lo.as_i64(), hi.as_i64()) {
                        v.push(Value::from(lo.saturating_sub(1)));
                        v.push(Value::from(hi.saturating_add(1)));
                    }
                }
            }
            v
        }
        Value::String(_) => [
            String::new(),
            "x".repeat(300),
            "Quote \" and ' and `".to_string(),
            "Line\nbreak".to_string(),
            "Back\\slash <tag> &amp;".to_string(),
            "Emoji \u{1F3AE}".to_string(),
            "\u{6F22}\u{5B57}\u{30C6}\u{30B9}\u{30C8}".to_string(),
        ]
        .into_iter()
        .map(Value::from)
        .collect(),
        _ => vec![],
    }
}

/// Do two values say the same thing? Floats stored as 32-bit numbers may round.
pub(crate) fn same_value(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        // Text formats may read a long number back as its text.
        (Value::Number(_), Value::String(t)) | (Value::String(t), Value::Number(_)) => {
            let n = if let Value::Number(n) = a { n } else if let Value::Number(n) = b { n } else { unreachable!() };
            t.trim().parse::<f64>().ok().zip(n.as_f64()).is_some_and(|(x, y)| x == y || (x - y).abs() <= x.abs().max(y.abs()) * 1e-6)
        }
        (Value::Number(x), Value::Number(y)) if x.as_i64().is_none() || y.as_i64().is_none() => {
            let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
            x == y || ((x - y).abs() <= x.abs().max(y.abs()) * 1e-6)
        }
        _ => false,
    }
}

/// Does the data look compressed or encrypted (it hardly compresses)?
pub(crate) fn looks_packed(raw: &[u8]) -> bool {
    use std::io::Write;
    let sample = &raw[..raw.len().min(1 << 20)];
    if sample.len() < 256 {
        return false;
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let _ = z.write_all(sample);
    z.finish().is_ok_and(|c| c.len() * 10 > sample.len() * 9)
}

/// Changed runs between two byte strings: (number of runs, bytes changed). Different lengths:
/// one run covering everything between the common start and the common end.
pub(crate) fn diff_runs(a: &[u8], b: &[u8]) -> (usize, usize) {
    if a.len() == b.len() {
        let mut runs = 0;
        let mut bytes = 0;
        let mut in_run = false;
        for (x, y) in a.iter().zip(b) {
            if x != y {
                bytes += 1;
                if !in_run {
                    runs += 1;
                }
                in_run = true;
            } else {
                in_run = false;
            }
        }
        return (runs, bytes);
    }
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
    (1, a.len().max(b.len()) - pre - suf)
}

/// How many bytes a value can fairly take in a file (text with a little room for quoting).
fn value_room(old: &Value, new: &Value) -> usize {
    let len = |v: &Value| match v {
        Value::String(s) => s.len() * 4,
        other => other.to_string().len().max(8),
    };
    len(old).max(len(new)) + 40
}

struct Ctx<'a> {
    folder: &'a str,
    file: &'a str,
    out: &'a mut Vec<Finding>,
    deadline: Instant,
}

impl Ctx<'_> {
    fn add(&mut self, class: &'static str, detail: String) {
        self.out.push(Finding { class, folder: self.folder.to_string(), file: self.file.to_string(), detail });
    }
    fn late(&self) -> bool {
        Instant::now() > self.deadline
    }
}

/// Saves `c` and opens the result again: the bytes and what they read as.
fn save_and_reopen(layers: &[crate::formats::Layer], c: &Content, opts: &Options) -> Result<(Vec<u8>, Decoded), String> {
    let out = encode(layers, c)?;
    let again = decode_with(&out, opts);
    Ok((out, again))
}

/// Check 2: unknown trailing bytes, an unknown key, a newer version number.
fn unknown_data(raw: &[u8], d: &Decoded, opts: &Options, screen: &str, first: Option<&String>, cx: &mut Ctx) {
    let unchanged_identical = encode(&d.layers, &d.content).is_ok_and(|b| b == raw);
    let mut variants: Vec<(&'static str, Vec<u8>, Vec<u8>)> = Vec::new();
    // (Bytes after a compressed stream or a zip archive are not data the game wrote.)
    if d.layers.is_empty() {
        let mut tail = raw.to_vec();
        tail.extend_from_slice(TRAILER);
        variants.push(("bytes appended", tail, TRAILER.to_vec()));
    }
    let text = d.layers.is_empty().then(|| std::str::from_utf8(raw).ok()).flatten();
    if let (Some(text), Some((kind, _))) = (text, kind_root(&d.content)) {
        if let Some(m) = with_unknown_key(text, kind) {
            variants.push(("unknown key added", m.into_bytes(), MARK.as_bytes().to_vec()));
        }
        if let Some((m, new)) = with_newer_version(text) {
            variants.push(("version raised by one", m.into_bytes(), new.into_bytes()));
        }
    }
    for (what, bytes, must_keep) in variants {
        if cx.late() {
            return;
        }
        let m = decode_with(&bytes, opts);
        if screen_of(&m).as_deref() != Some(screen) {
            continue; // refused or opened as something else: nothing can be lost
        }
        let keeps = |b: &[u8]| b.windows(must_keep.len()).any(|w| w == must_keep.as_slice());
        match encode(&m.layers, &m.content) {
            Err(e) => cx.add("UNKNOWN DATA: opens on the screen but an unchanged save is refused", format!("{what}: {e}")),
            Ok(b) => {
                if b != bytes && unchanged_identical && !keeps(&b) {
                    cx.add("UNKNOWN DATA DROPPED on an unchanged save", format!("{what}: {} bytes in, {} out", bytes.len(), b.len()));
                    continue;
                }
            }
        }
        // And after an edit.
        let Some(p) = first else { continue };
        let mut c = m.content.clone();
        let Some(v) = plausible(&c, p) else { continue };
        if set(&mut c, p, v.clone()).is_err() {
            continue;
        }
        match save_and_reopen(&m.layers, &c, opts) {
            Err(e) => cx.add("UNKNOWN DATA: an edit is refused on save", format!("{what}; set {p} = {}: {e}", short(&v))),
            Ok((b, again)) => {
                if !verified(&again.content, &c) {
                    cx.add("UNKNOWN DATA: an edit doesn't read back", format!("{what}; set {p} = {}", short(&v)));
                } else if !keeps(&b) {
                    cx.add("UNKNOWN DATA DROPPED after an edit", format!("{what}; set {p} = {}", short(&v)));
                }
            }
        }
    }
}

/// The text with an unknown key or element added at the end of its top level (so the
/// positions of what is already there stay the same).
fn with_unknown_key(text: &str, kind: &str) -> Option<String> {
    match kind {
        "JSON" => {
            let end = text.trim_end();
            if !end.ends_with('}') || !text.trim_start().starts_with('{') {
                return None;
            }
            let body = &end[..end.len() - 1];
            let empty = body.trim_end().ends_with('{');
            let sep = if empty { "" } else { "," };
            Some(format!("{body}{sep}\"{MARK}\":7}}{}", &text[end.len()..]))
        }
        "XML" => {
            let at = text.rfind("</")?;
            Some(format!("{}<{MARK} a=\"7\"/>{}", &text[..at], &text[at..]))
        }
        "INI / config" => {
            let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let sep = if text.ends_with('\n') { "" } else { nl };
            Some(format!("{text}{sep}{MARK}=7{nl}"))
        }
        _ => None,
    }
}

/// The text with its first version number (`"…version…": N` or `version="N"`) raised by one,
/// and the new number as it is written.
fn with_newer_version(text: &str) -> Option<(String, String)> {
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("version") {
        let at = from + i + "version".len();
        from = at;
        // Skip the rest of the name, then `":`, `=`, `"` or spaces, then digits.
        let rest = &text[at..];
        let skip = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let rest2 = &rest[skip..];
        let sep = rest2.find(|c: char| !matches!(c, '"' | ':' | '=' | ' ' | '\'' | '>')).unwrap_or(rest2.len());
        if sep == 0 || sep > 4 {
            continue;
        }
        let num_start = at + skip + sep;
        let digits = text[num_start..].find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len() - num_start);
        if digits == 0 || digits > 9 {
            continue;
        }
        let n: u64 = text[num_start..num_start + digits].parse().ok()?;
        let new = (n + 1).to_string();
        let mut out = String::with_capacity(text.len() + 1);
        out.push_str(&text[..num_start]);
        out.push_str(&new);
        out.push_str(&text[num_start + digits..]);
        return Some((out, new));
    }
    None
}

/// Checks 3 and 4 on one field.
fn field_checks(baseline: Option<&[u8]>, d: &Decoded, opts: &Options, p: &str, inner: Option<&[u8]>, cx: &mut Ctx) {
    // 3: one plausible edit changes only its own bytes (compared with an unchanged save, whose
    // own differences are reported once on their own).
    if let (Some(v), Some(raw)) = (plausible(&d.content, p), baseline) {
        let mut c = d.content.clone();
        if set(&mut c, p, v.clone()).is_ok() {
            let old = get(&d.content, p).cloned().unwrap_or(Value::Null);
            // Filling an empty slot adds an entry, which moves what follows it.
            let derived = matches!(&c, Content::Tree(t) if t.reshaped()) || old.as_str().is_some_and(|o| o.starts_with('('));
            if let Ok((b, again)) = save_and_reopen(&d.layers, &c, opts) {
                if verified(&again.content, &c) && !derived {
                    // Compare the innermost data when there are layers (compression changes everything after it).
                    let (before, after) = if d.layers.is_empty() {
                        (Some(raw.to_vec()), Some(b))
                    } else {
                        (inner.map(<[u8]>::to_vec), c.to_bytes().ok())
                    };
                    if let (Some(before), Some(after)) = (before, after) {
                        let (runs, bytes) = diff_runs(&before, &after);
                        let room = value_room(&old, &v);
                        if runs > 8 || bytes > room + 64 {
                            cx.add("WIDE DIFF: one edit changes more than its value", format!("set {p} = {} (was {}): {bytes} bytes in {runs} places changed{}", short(&v), short(&old), if d.layers.is_empty() { "" } else { " (inside the outer layers)" }));
                        }
                    }
                }
            }
        }
    }
    // 4: edge values are refused, or read back exactly.
    let mut values = edge_values(&d.content, p);
    let mut seen = Vec::new();
    values.retain(|v| !seen.contains(v) && {
        seen.push(v.clone());
        true
    });
    for v in values {
        if cx.late() {
            return;
        }
        let mut c = d.content.clone();
        if set(&mut c, p, v.clone()).is_err() {
            continue; // refused with a message: fine
        }
        let Some(stored) = get(&c, p).cloned() else { continue };
        if !same_value(&stored, &v) {
            cx.add("EDGE VALUE CHANGED WHEN SET (silent clamp or wrap)", format!("set {p} = {}, the field now shows {}", short(&v), short(&stored)));
        }
        if matches!(&c, Content::Tree(t) if t.reshaped()) {
            continue;
        }
        match save_and_reopen(&d.layers, &c, opts) {
            Err(e) => cx.add("EDGE VALUE ACCEPTED, THEN REFUSED ON SAVE", format!("set {p} = {}: {e}", short(&v))),
            Ok((_, again)) => {
                let back = get(&again.content, p);
                if again.content.kind() != c.kind() {
                    cx.add("EDGE VALUE ACCEPTED, BUT THE SAVED FILE NO LONGER OPENS AS THIS SAVE", format!("set {p} = {}: the file reads back as {}", short(&stored), describe(&again.layers, &again.content)));
                } else if back.is_none() && matches!(&stored, Value::Number(n) if n.as_f64() == Some(0.0)) {
                    // A count of 0 takes the entry off the list it was shown in.
                    if !verified(&again.content, &c) {
                        cx.add("EDGE VALUE: the app would refuse to write the file", format!("set {p} = 0: the entry is gone and other data reads back differently"));
                    }
                } else if back.is_none_or(|b| !same_value(b, &stored)) {
                    cx.add("EDGE VALUE READS BACK DIFFERENTLY", format!("set {p} = {}, read back {}", short(&stored), back.map_or("nothing".into(), short)));
                } else if !verified(&again.content, &c) {
                    cx.add("EDGE VALUE: the app would refuse to write the file", format!("set {p} = {}: other data reads back differently: {}", short(&stored), crate::roundtrip_fuzz::first_difference(root(&c), root(&again.content), String::new()).unwrap_or_default()));
                }
            }
        }
    }
}

/// The named values of an opened save, as text (for comparing two opens).
fn view_text(c: &Content) -> Option<String> {
    match c {
        Content::Json { value, .. } => Some(value.to_string()),
        Content::Tree(t) => Some(t.view.to_string()),
        _ => None,
    }
}

/// All checks on one file.
fn check_file(folder: &str, path: &Path, raw: &[u8], max_fields: usize, secs: u64, out: &mut Vec<Finding>) -> Opened {
    let file = path.to_string_lossy().to_string();
    let opts = Options::for_path(path);
    let mut cx = Ctx { folder, file: &file, out, deadline: Instant::now() + Duration::from_secs(secs) };
    let t0 = Instant::now();
    let d = match catch_unwind(AssertUnwindSafe(|| decode_with(raw, &opts))) {
        Ok(d) => d,
        Err(e) => {
            cx.add("PANIC", format!("opening: {}", panic_text(e)));
            return Opened { folder: folder.into(), kind: "panic".into(), screen: None };
        }
    };
    // The same bytes must open as the same values every time (a map iterated in hash order
    // shuffles lists between runs, and between the desktop and browser builds).
    if let Ok(again) = catch_unwind(AssertUnwindSafe(|| decode_with(raw, &opts))) {
        if view_text(&again.content) != view_text(&d.content) {
            cx.add("OPENS DIFFERENTLY EACH TIME", format!("{}: the values come out in another order or with other values on a second open", describe(&d.layers, &d.content)));
        }
    }
    // As the app does: later reads come from the zip entry that opened.
    let opts = opts.pinned(&d.layers);
    let kind = describe(&d.layers, &d.content);
    let screen = screen_of(&d);
    if t0.elapsed() > Duration::from_secs(5) {
        cx.add("SLOW TO OPEN", format!("{:.1}s ({kind})", t0.elapsed().as_secs_f32()));
    }
    // 1: more than one table-driven screen claims it.
    let specs = matching_specs(&d.content);
    let is_spec = screen.as_deref().is_some_and(|s| specs.contains(&s));
    if specs.len() > 1 {
        cx.add("DETECTION: several table-driven screens match", format!("opens on {screen:?}; markers of {specs:?} all match ({kind})"));
    } else if !specs.is_empty() && !is_spec {
        cx.add("DETECTION: a game screen and a table-driven screen both match", format!("opens on {screen:?}; {specs:?} matches too ({kind})"));
    }
    let n = if screen.is_some() { max_fields } else { max_fields.min(20) };
    // In a compressed or encrypted file one edit changes everything after it: no minimal diff to expect.
    let packed = looks_packed(raw);
    let picks = fields(&d.content, n);
    // An unchanged save must give back the same bytes.
    let inner = d.content.to_bytes().ok();
    let baseline = encode(&d.layers, &d.content).ok();
    let r = catch_unwind(AssertUnwindSafe(|| {
        match encode(&d.layers, &d.content) {
            Err(e) if !picks.is_empty() => cx.add("UNCHANGED SAVE REFUSED", format!("{kind}: {e}")),
            Ok(b) if b != raw && !picks.is_empty() => {
                let (runs, bytes) = diff_runs(raw, &b);
                let same = verified(&decode_with(&b, &opts).content, &d.content);
                let class = if !same {
                    "UNCHANGED SAVE READS BACK DIFFERENTLY"
                } else if d.layers.is_empty() {
                    "UNCHANGED SAVE NOT BYTE-IDENTICAL"
                } else {
                    "UNCHANGED SAVE REPACKED (outer layers rebuilt, same data)"
                };
                cx.add(class, format!("{kind}: {} bytes in, {} out, {bytes} bytes differ in {runs} places", raw.len(), b.len()));
            }
            _ => {}
        }
        if let Some(s) = &screen {
            unknown_data(raw, &d, &opts, s, picks.first(), &mut cx);
        }
        for p in &picks {
            if cx.late() {
                cx.add("note: time budget reached", format!("{} of {} fields checked", picks.iter().position(|x| x == p).unwrap_or(0), picks.len()));
                break;
            }
            field_checks(if packed { None } else { baseline.as_deref() }, &d, &opts, p, inner.as_deref(), &mut cx);
        }
    }));
    if let Err(e) = r {
        cx.add("PANIC", format!("checking: {}", panic_text(e)));
    }
    Opened { folder: folder.into(), kind, screen }
}

/// Made-up saves built from each table-driven screen's description: do they open on their own screen only?
fn synthetic_detection(out: &mut Vec<Finding>) -> usize {
    let mut n = 0;
    for s in simple::all() {
        let Some(v) = crate::synthetic::build(s) else { continue };
        let Some(bytes) = crate::synthetic::render(s, &v) else { continue };
        let Some(name) = crate::synthetic::file_name(s) else { continue };
        n += 1;
        let d = decode_with(&bytes, &Options::for_path(Path::new(name)));
        let got = screen_of(&d);
        let others: Vec<&str> = matching_specs(&d.content).into_iter().filter(|x| *x != s.name).collect();
        let f = |detail| Finding { class: "DETECTION: a made-up save of one screen matches another", folder: "(made-up saves)".into(), file: s.name.into(), detail };
        if got.as_deref().is_some_and(|g| g != s.name) {
            out.push(f(format!("opens on {got:?} instead of its own screen")));
        } else if !others.is_empty() {
            out.push(f(format!("markers of {others:?} match it too")));
        }
    }
    n
}

fn report(findings: &[Finding], opened: &[Opened], stats: &str) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(s, "# Sample save sweep\n\n{stats}\n");
    // Detection matrix: screens that files of more than one folder open on.
    let mut by_screen: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut by_folder: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();
    for o in opened {
        if let Some(sc) = &o.screen {
            *by_screen.entry(sc.as_str()).or_default().entry(o.folder.as_str()).or_default() += 1;
        }
        *by_folder.entry(o.folder.as_str()).or_default().entry(o.screen.clone().unwrap_or_else(|| format!("({})", o.kind.rsplit('\u{203A}').next().unwrap_or("").trim()))).or_default() += 1;
    }
    let mut classes: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for f in findings {
        classes.entry(f.class).or_default().push(f);
    }
    let _ = writeln!(s, "## Summary\n\n| kind | folders | times |\n|---|---|---|");
    for (c, fs) in &classes {
        let folders: BTreeSet<&str> = fs.iter().map(|f| f.folder.as_str()).collect();
        let _ = writeln!(s, "| {c} | {} | {} |", folders.len(), fs.len());
    }
    let shared: Vec<_> = by_screen.iter().filter(|(_, f)| f.len() > 1).collect();
    let _ = writeln!(s, "| DETECTION: one screen takes files of several folders (check by hand) | {} | |", shared.len());
    for (c, fs) in &classes {
        let _ = writeln!(s, "\n## {c}\n");
        let mut per: BTreeMap<&str, Vec<&&Finding>> = BTreeMap::new();
        for f in fs {
            per.entry(f.folder.as_str()).or_default().push(f);
        }
        for (folder, list) in per {
            let files: BTreeSet<&str> = list.iter().map(|f| f.file.as_str()).collect();
            let _ = writeln!(s, "- **{folder}**: {} times in {} files", list.len(), files.len());
            for f in list.iter().take(3) {
                let _ = writeln!(s, "  - `{}`: {}", f.file, f.detail.replace('\n', " "));
            }
        }
    }
    let _ = writeln!(s, "\n## DETECTION: screens that files of several folders open on\n");
    for (sc, folders) in shared {
        let _ = writeln!(s, "- **{sc}**: {}", folders.iter().map(|(f, n)| format!("{f} ({n})")).collect::<Vec<_>>().join(", "));
    }
    let _ = writeln!(s, "\n## What each folder opened as\n");
    for (folder, screens) in by_folder {
        let _ = writeln!(s, "- {folder}: {}", screens.iter().map(|(sc, n)| format!("{sc} ×{n}")).collect::<Vec<_>>().join(", "));
    }
    s
}

#[test]
#[ignore]
fn corpus_sweep() {
    let Ok(dir) = std::env::var("SAVE_EDITOR_CORPUS") else {
        println!("SAVE_EDITOR_CORPUS is not set: nothing to check");
        return;
    };
    std::panic::set_hook(Box::new(|_| {}));
    let only: Vec<String> = std::env::var("SAVE_EDITOR_CORPUS_ONLY").map(|v| v.split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default();
    let per_dir = env_num("SAVE_EDITOR_CORPUS_PER_DIR", 10);
    let max_bytes = (env_num("SAVE_EDITOR_CORPUS_MAX_MB", 50) as u64) << 20;
    let max_fields = env_num("SAVE_EDITOR_CORPUS_FIELDS", 200);
    let secs = env_num("SAVE_EDITOR_CORPUS_SECS", 8) as u64;
    let threads = env_num("SAVE_EDITOR_CORPUS_THREADS", 4).max(1);
    let t0 = Instant::now();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&dir).expect("SAVE_EDITOR_CORPUS folder").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    folders.retain(|f| only.is_empty() || only.iter().any(|o| f.file_name().is_some_and(|n| n.to_string_lossy() == *o)));
    let mut work: Vec<(String, PathBuf)> = Vec::new();
    let mut found = 0;
    for f in &folders {
        let (files, total) = pick_files(f, per_dir, max_bytes);
        found += total;
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        work.extend(files.into_iter().map(|p| (name.clone(), p)));
    }
    let next = AtomicUsize::new(0);
    let findings = Mutex::new(Vec::new());
    let opened = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some((folder, path)) = work.get(i) else { break };
                let Ok(raw) = std::fs::read(path) else { continue };
                let started = Instant::now();
                let mut out = Vec::new();
                let o = check_file(folder, path, &raw, max_fields, secs, &mut out);
                eprintln!("[{i:>5}/{}] {:>5.1}s {}  {}", work.len(), started.elapsed().as_secs_f32(), o.screen.as_deref().unwrap_or(&o.kind), path.display());
                findings.lock().unwrap().extend(out);
                opened.lock().unwrap().push(o);
            });
        }
    });
    let mut findings = findings.into_inner().unwrap();
    let synth = synthetic_detection(&mut findings);
    let opened = opened.into_inner().unwrap();
    let stats = format!(
        "{} folders, {} files checked of {found} found (at most {per_dir} per folder, up to {} MB), {synth} made-up saves, {} fields per file at most, {secs}s per file, {:.0} minutes.",
        folders.len(),
        work.len(),
        max_bytes >> 20,
        max_fields,
        t0.elapsed().as_secs_f32() / 60.0
    );
    let text = report(&findings, &opened, &stats);
    match std::env::var("SAVE_EDITOR_CORPUS_OUT") {
        Ok(p) => std::fs::write(&p, &text).expect("SAVE_EDITOR_CORPUS_OUT"),
        Err(_) => println!("{text}"),
    }
    println!("{stats}\n{} findings", findings.iter().filter(|f| !f.class.starts_with("note")).count());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_runs_counts_changed_places() {
        assert_eq!(diff_runs(b"abcdef", b"abcdef"), (0, 0));
        assert_eq!(diff_runs(b"abcdef", b"aXcdYY"), (2, 3));
        assert_eq!(diff_runs(b"abcdef", b"abXXXcdef"), (1, 3));
    }

    #[test]
    fn unknown_key_goes_last() {
        assert_eq!(with_unknown_key("{\"a\":1}\n", "JSON").unwrap(), format!("{{\"a\":1,\"{MARK}\":7}}\n"));
        assert_eq!(with_unknown_key("{ }", "JSON").unwrap(), format!("{{ \"{MARK}\":7}}"));
        assert_eq!(with_unknown_key("<r><a/></r>", "XML").unwrap(), format!("<r><a/><{MARK} a=\"7\"/></r>"));
        assert_eq!(with_unknown_key("[a]\r\nb=1", "INI / config").unwrap(), format!("[a]\r\nb=1\r\n{MARK}=7\r\n"));
        assert!(with_unknown_key("[1,2]", "JSON").is_none());
    }

    #[test]
    fn newer_version_raises_the_first_number() {
        assert_eq!(with_newer_version("{\"saveVersion\": 41, \"x\": 1}").unwrap().0, "{\"saveVersion\": 42, \"x\": 1}");
        assert_eq!(with_newer_version("<s version=\"9\">").unwrap().0, "<s version=\"10\">");
        assert!(with_newer_version("{\"versionName\": \"a\"}").is_none());
    }

    #[test]
    fn packed_data_is_told_apart() {
        assert!(!looks_packed(&b"Gold=100\n".repeat(100)));
        let mut x = 0x2545F4914F6CDD1Du64;
        let noise: Vec<u8> = (0..4096).map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        }).collect();
        assert!(looks_packed(&noise));
    }

    #[test]
    fn floats_may_round_to_32_bits() {
        assert!(same_value(&Value::from("3e+38"), &crate::tree::num(3e38)));
        assert!(same_value(&crate::tree::num(0.1), &crate::tree::num(0.1f32 as f64)));
        assert!(!same_value(&Value::from(2147483648i64), &Value::from(-2147483648i64)));
    }
}
