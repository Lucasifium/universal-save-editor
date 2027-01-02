//! Random runs of edits over real sample saves (run from the program, which knows the editors; ignored by default):
//!
//!     SAVE_EDITOR_SCAN=list.txt SAVE_EDITOR_FUZZ_SECS=60 cargo test --profile tests -p universal_save_editor edit_fuzz -- --ignored --nocapture
//!
//! `corpus_sweep` and `roundtrip_fuzz` change one value at a time and leave out edits that add or
//! remove entries. This makes runs of one to six edits, those included, saves, opens the result
//! and goes on editing it, up to four saves deep. After every save:
//! - what the editor accepted can be written, and reads back as it was edited,
//! - the written file saves again to the same bytes,
//! - a checksum or file length that held in the original file still holds,
//! - an edit that adds or removes something changed the file, and took little else with it,
//! - putting the values back in the reopened file gives the first bytes again.
//! A failing run is cut down to the edits it needs. `SAVE_EDITOR_FUZZ_SEED` changes the sequence,
//! `SAVE_EDITOR_FUZZ_SHAPES=1` prints one line for each kind of edit that adds or removes entries.

use crate::fmt::sumfind::{self, Sum};
use crate::formats::{decode_with, encode, same_layers, verified, Content, Layer, Options};
use crate::sample_values::{fields, first_difference, get, panic_text, plausible, root, same_value, Rng};
use serde_json::Value;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Saves made one after the other before starting again from the file.
const DEPTH: usize = 4;

type Edit = (String, Value);

/// The editable values, grouped by where they sit: numbers in the path count as the same, so a
/// value that every save has once is tried as often as one of a thousand inventory slots.
struct Groups(Vec<Vec<String>>);

impl Groups {
    fn new(c: &Content) -> Groups {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in fields(c, 200_000) {
            m.entry(shape(&p)).or_default().push(p);
        }
        // Lists keyed by name (items, flags) would be a group for each name: one more grouping by
        // depth and last part keeps them together.
        let mut by_last: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in m.values().flatten() {
            let head = p.split('/').nth(1).unwrap_or("");
            by_last.entry(format!("{head}|{}", p.matches('/').count())).or_default().push(p.clone());
        }
        Groups(m.into_values().chain(by_last.into_values()).collect())
    }

    fn pick(&self, rng: &mut Rng) -> &[String] {
        &self.0[rng.below(self.0.len())]
    }
}

pub fn shape(p: &str) -> String {
    let mut out = String::new();
    for c in p.chars() {
        if c.is_ascii_digit() {
            if !out.ends_with('#') {
                out.push('#');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A new value for `p`: something the app would let a player enter.
fn value(c: &Content, p: &str, group: &[String], rng: &mut Rng) -> Option<Value> {
    let cur = get(c, p)?;
    if let Content::Tree(t) = c {
        if let Some(list) = t.choices(p).filter(|l| !l.is_empty()) {
            return Some(Value::from(list[rng.below(list.len())].clone()));
        }
        if rng.below(3) == 0 {
            if let Some((lo, hi)) = t.range(p) {
                return Some(match (lo.as_i64(), hi.as_i64(), rng.below(3)) {
                    (Some(a), Some(b), 0) => Value::from((a as i128 + (rng.next() as i128 % (b as i128 - a as i128 + 1).max(1))) as i64),
                    (_, _, 1) => lo,
                    _ => hi,
                });
            }
        }
    }
    match (rng.below(4), cur) {
        // What another entry of the list holds.
        (0, _) => get(c, &group[rng.below(group.len())]).filter(|v| std::mem::discriminant(*v) == std::mem::discriminant(cur)).cloned(),
        (1, Value::Number(n)) if n.is_f64() => Some(crate::tree::num([0.0, 1.0, 0.5, 100.0][rng.below(4)])),
        (1, Value::Number(_)) => Some(Value::from([0, 1, 2, 99, 255, 256, 1000, 65536][rng.below(8)])),
        (1, Value::String(_)) => Some(Value::from(["", "A", "Player", "Zo\u{eb} \u{6F22}", "a longer name than before, with spaces"][rng.below(5)])),
        _ => plausible(c, p),
    }
}

/// Sets a value the app would offer to change, as the app does: a decimal number stays one.
fn set(c: &mut Content, p: &str, v: Value) -> Result<(), String> {
    let v = match (get(c, p), &v) {
        (Some(Value::Number(n)), Value::Number(m)) if n.is_f64() != m.is_f64() => match m.as_f64().filter(|_| n.is_f64()) {
            Some(f) => crate::tree::num(f),
            None => return Err("a whole number".into()),
        },
        _ => v,
    };
    match c {
        Content::Tree(t) if !t.editable.contains_key(p) => Err("read-only".into()),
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

fn reshaped(c: &Content) -> bool {
    matches!(c, Content::Tree(t) if t.reshaped())
}

fn count(c: &Content) -> usize {
    match c {
        Content::Tree(t) => t.editable.nodes().count(),
        _ => 0,
    }
}

/// Where a 32-bit number near the start of `d` is its length, less a header's worth.
fn lengths(d: &[u8]) -> Vec<(usize, bool, usize)> {
    let mut out = vec![];
    if d.len() < 4096 {
        return out;
    }
    for at in (0..64).step_by(4) {
        for be in [false, true] {
            let b: [u8; 4] = d[at..at + 4].try_into().unwrap();
            let v = if be { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) } as usize;
            if v <= d.len() && d.len() - v <= 64 {
                out.push((at, be, d.len() - v));
            }
        }
    }
    out
}

/// What held in a file before any edit: its checksums and length fields.
pub struct Marks {
    sums: Vec<Sum>,
    lengths: Vec<(usize, bool, usize)>,
    len: usize,
}

impl Marks {
    pub fn of(d: &[u8], others: &[Vec<u8>]) -> Marks {
        let mut sums = sumfind::auto(d);
        // Plain sums match by chance: only those that hold in several saves of the game count.
        let twins: Vec<Vec<u8>> = others.iter().filter(|o| o.len() == d.len() && o[..] != *d).cloned().collect();
        if twins.len() >= 2 && d.len() <= 256 << 10 {
            for s in sumfind::find(d, &twins) {
                if !sums.contains(&s) && s.algo.width() >= 4 {
                    sums.push(s);
                }
            }
        }
        Marks { sums, lengths: lengths(d), len: d.len() }
    }

    pub fn broken(&self, d: &[u8]) -> Option<String> {
        if d.len() == self.len {
            if let Some(s) = self.sums.iter().find(|s| !s.holds(d)) {
                return Some(format!("CHECKSUM NOT WRITTEN AGAIN ({})", s.describe()));
            }
        } else if !self.sums.is_empty() {
            let now = sumfind::auto(d);
            if let Some(s) = self.sums.iter().find(|s| s.algo.width() >= 4 && !s.holds(d) && !now.iter().any(|n| n.algo == s.algo)) {
                return Some(format!("CHECKSUM NOT WRITTEN AGAIN, NEW LENGTH ({})", s.describe()));
            }
        }
        if d.len() != self.len && d.len() > 64 {
            for &(at, be, less) in &self.lengths {
                let b: [u8; 4] = d[at..at + 4].try_into().unwrap();
                let v = if be { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) } as usize;
                // (A few bytes of padding are fine.)
                if (v + less).abs_diff(d.len()) > 15 {
                    return Some(format!("LENGTH FIELD NOT WRITTEN AGAIN (at {at}, says {v} + {less}, the file has {})", d.len()));
                }
            }
        }
        None
    }
}

/// Starts from `c`, makes `edits`, saves and opens. What went wrong, or the reopened document.
fn apply(c: &Content, layers: &[Layer], opts: &Options, edits: &[Edit]) -> Result<Option<(Content, Content, Vec<u8>, Vec<Layer>)>, String> {
    let mut c = c.clone();
    let mut done = 0;
    for (p, v) in edits {
        done += usize::from(set(&mut c, p, v.clone()).is_ok());
    }
    if done == 0 {
        return Ok(None);
    }
    let out = encode(layers, &c).map_err(|e| format!("ACCEPTED, THEN REFUSED ON SAVE ({e})"))?;
    let again = decode_with(&out, opts);
    if again.content.kind() != c.kind() || !same_layers(&again.layers, layers) {
        return Err(format!("EDITED SAVE OPENS AS SOMETHING ELSE ({} -> {})", c.kind(), again.content.kind()));
    }
    if !verified(&again.content, &c) {
        let edited = match (&c, &again.content) {
            (Content::Tree(a), Content::Tree(b)) if a.compared_by_values() => a
                .editable
                .keys()
                .filter(|p| a.view.pointer(p) != b.view.pointer(p))
                .min()
                .map(|p| format!("{p}: {} -> {}", a.view.pointer(p).cloned().unwrap_or_default(), b.view.pointer(p).cloned().unwrap_or_default())),
            _ => None,
        };
        let other = edited.or_else(|| first_difference(root(&c), root(&again.content), String::new())).unwrap_or_default();
        return Err(format!("READS BACK DIFFERENTLY ({})", other.chars().take(300).collect::<String>()));
    }
    match encode(&again.layers, &again.content) {
        Ok(b) if b != out => {
            let at = b.iter().zip(&out).position(|(x, y)| x != y).unwrap_or(b.len().min(out.len()));
            return Err(format!("DRIFTS ON THE NEXT SAVE ({} -> {} bytes, first difference at {at})", out.len(), b.len()));
        }
        Err(e) => return Err(format!("CAN'T BE SAVED AGAIN ({e})")),
        _ => {}
    }
    Ok(Some((c, again.content, out, again.layers)))
}

/// One edit saved and opened again.
fn run_one(c: &Content, layers: &[Layer], opts: &Options, p: &str, v: &Value) -> Option<(Content, Content, Vec<u8>, Vec<Layer>)> {
    apply(c, layers, opts, &[(p.to_string(), v.clone())]).ok().flatten()
}

/// The first places where two files differ, with what both hold there.
fn runs_of(a: &[u8], b: &[u8]) -> String {
    let hex = |d: &[u8]| d.iter().take(12).map(|x| format!("{x:02x}")).collect::<String>();
    if a.len() != b.len() {
        let at = a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        let text = |d: &[u8]| String::from_utf8_lossy(&d[at.saturating_sub(12)..d.len().min(at + 30)]).into_owned();
        return format!("{} -> {} bytes, from {at}: {:?} -> {:?}", a.len(), b.len(), text(a), text(b));
    }
    let (mut out, mut i, mut n) = (vec![], 0, 0);
    while i < a.len() {
        if a[i] != b[i] {
            let end = (i..a.len()).find(|&j| a[j..a.len().min(j + 4)] == b[j..b.len().min(j + 4)]).unwrap_or(a.len());
            n += 1;
            if out.len() < 4 {
                out.push(format!("{i}: {} -> {}", hex(&a[i..end]), hex(&b[i..end])));
            }
            i = end;
        }
        i += 1;
    }
    format!("{n} places, {}", out.join(", "))
}

/// The fewest of `edits` that still fail the same way.
fn shrink(edits: &[Edit], fails: impl Fn(&[Edit]) -> Option<String>, first: String) -> (Vec<Edit>, String) {
    let kind = |s: &str| s.split(" (").next().unwrap_or("").to_string();
    let (mut left, mut why) = (edits.to_vec(), first);
    let mut i = 0;
    while i < left.len() && left.len() > 1 {
        let mut fewer = left.clone();
        fewer.remove(i);
        match catch_unwind(AssertUnwindSafe(|| fails(&fewer))).ok().flatten() {
            Some(w) if kind(&w) == kind(&why) => (left, why) = (fewer, w),
            _ => i += 1,
        }
    }
    (left, why)
}

fn show(edits: &[Edit]) -> String {
    edits.iter().map(|(p, v)| format!("{p} = {}", v.to_string().chars().take(60).collect::<String>())).collect::<Vec<_>>().join("; ")
}

enum Said {
    Alive,
    Found(String),
    Done(u64, usize),
}

fn one_file(raw: &[u8], others: &[Vec<u8>], opts: &Options, secs: u64, most: u64, seed: u64, shapes: bool, tell: &dyn Fn(Said)) {
    let d = decode_with(raw, opts);
    let opts = &opts.pinned(&d.layers);
    if !matches!(d.content, Content::Tree(_) | Content::Json { .. }) {
        return tell(Said::Done(0, 0));
    }
    let Ok(base) = encode(&d.layers, &d.content) else { return tell(Said::Done(0, 0)) };
    let groups = Groups::new(&d.content);
    if groups.0.is_empty() {
        return tell(Said::Done(0, 0));
    }
    let outer = Marks::of(&base, others);
    let plain = |c: &Content| c.to_bytes().ok();
    let inner = (!d.layers.is_empty()).then(|| plain(&d.content)).flatten().map(|b| Marks::of(&b, &[]));
    let mut seen_shapes = std::collections::BTreeSet::new();
    let mut rng = Rng(seed ^ (raw.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (t0, mut runs) = (Instant::now(), 0u64);
    while runs == 0 || runs < most && t0.elapsed() < Duration::from_secs(secs) {
        runs += 1;
        let (mut cur, mut layers) = (d.content.clone(), d.layers.clone());
        let (mut history, mut plain_only) = (Vec::<(String, Value, Value)>::new(), true);
        for _ in 0..1 + rng.below(DEPTH) {
            tell(Said::Alive);
            if runs > 1 && t0.elapsed() > Duration::from_secs(secs) {
                break;
            }
            // Pick the edits on a scratch copy, so later ones see what earlier ones did.
            let (mut edits, mut scratch) = (vec![], cur.clone());
            for _ in 0..1 + rng.below(6) {
                let g = groups.pick(&mut rng);
                let p = g[rng.below(g.len())].clone();
                let Some(v) = value(&scratch, &p, g, &mut rng) else { continue };
                let old = get(&scratch, &p).cloned();
                match catch_unwind(AssertUnwindSafe(|| {
                    let mut s = scratch.clone();
                    let r = set(&mut s, &p, v.clone());
                    (s, r)
                })) {
                    Ok((s, Ok(()))) => {
                        scratch = s;
                        history.push((p.clone(), old.unwrap_or(Value::Null), v.clone()));
                        edits.push((p, v));
                    }
                    Ok(_) => {}
                    Err(e) => tell(Said::Found(format!("PANIC setting a value: {} ({p} = {v})", panic_text(&*e)))),
                }
            }
            if edits.is_empty() {
                continue;
            }
            let start = (cur.clone(), layers.clone());
            let before = encode(&start.1, &start.0).unwrap_or_default();
            let run = |edits: &[Edit]| -> Result<Option<(Content, Content, Vec<u8>, Vec<Layer>)>, String> {
                let r = apply(&start.0, &start.1, opts, edits)?;
                let Some((edited, again, out, _)) = &r else { return Ok(None) };
                if let Some(e) = outer.broken(out) {
                    return Err(e);
                }
                if let (Some(m), Some(b)) = (&inner, plain(again)) {
                    if let Some(e) = m.broken(&b) {
                        return Err(format!("INSIDE: {e}"));
                    }
                }
                if reshaped(edited) {
                    if *out == before {
                        return Err("ADDS OR REMOVES NOTHING (the file is the same)".into());
                    }
                    let (was, is) = (count(&start.0), count(again));
                    if is + 40 < was && is * 10 < was * 9 {
                        return Err(format!("MANY VALUES GONE ({was} -> {is})"));
                    }
                }
                Ok(r)
            };
            let r = catch_unwind(AssertUnwindSafe(|| run(&edits))).unwrap_or_else(|e| Err(format!("PANIC: {}", panic_text(&*e))));
            match r {
                Ok(None) => {}
                Ok(Some((edited, again, out, l))) => {
                    if reshaped(&edited) {
                        plain_only = false;
                        if shapes {
                            for (p, v) in &edits {
                                if matches!(&edited, Content::Tree(t) if t.reshapes(p)) && seen_shapes.insert(shape(p)) {
                                    let alone = run(std::slice::from_ref(&(p.clone(), v.clone())));
                                    let what = match alone {
                                        Ok(Some((_, a, o, _))) => format!("{} -> {} bytes, {} -> {} values", before.len(), o.len(), count(&start.0), count(&a)),
                                        Ok(None) => "refused alone".into(),
                                        Err(e) => e,
                                    };
                                    println!("   SHAPE {p}: {} -> {v}: {what}", get(&start.0, p).cloned().unwrap_or_default());
                                }
                            }
                        }
                    }
                    let _ = out;
                    (cur, layers) = (again, l);
                }
                Err(e) => {
                    let fails = |e: &[Edit]| match catch_unwind(AssertUnwindSafe(|| run(e))) {
                        Ok(r) => r.err(),
                        Err(p) => Some(format!("PANIC: {}", panic_text(&*p))),
                    };
                    let (few, why) = shrink(&edits, fails, e);
                    tell(Said::Found(format!("{why} after {}", show(&few))));
                    plain_only = false;
                    break;
                }
            }
        }
        // Everything put back in the reopened file, last edit first.
        if plain_only && !history.is_empty() {
            let mut all = true;
            for (p, v, _) in history.iter().rev() {
                all &= get(&cur, p).is_some() && set(&mut cur, p, v.clone()).is_ok() && get(&cur, p).is_some_and(|n| same_value(n, v));
            }
            if all && root(&cur) == root(&d.content) {
                // (Inside any packing, as opened again: the same data can be packed in more than one
                // way, and a checksum inside is written when it's packed.)
                let was = plain(&d.content).unwrap_or_default();
                match encode(&layers, &cur).and_then(|b| decode_with(&b, opts).content.to_bytes()) {
                    Ok(b) if b != was => {
                        // One edit that does it on its own says more than a run of them.
                        let alone = history.iter().rev().take(12).find_map(|(p, _, new)| {
                            let old = get(&d.content, p)?.clone();
                            let (_, mut c, ..) = run_one(&d.content, &d.layers, opts, p, new)?;
                            set(&mut c, p, old.clone()).ok()?;
                            let b = plain(&decode_with(&encode(&d.layers, &c).ok()?, opts).content).filter(|b| *b != was)?;
                            Some(format!("{p} = {new}, was {old}: {}", runs_of(&was, &b)))
                        });
                        let what = alone.unwrap_or_else(|| format!("{}: {}", history.iter().map(|h| h.0.as_str()).collect::<Vec<_>>().join(", ").chars().take(300).collect::<String>(), runs_of(&was, &b)));
                        tell(Said::Found(format!("PUT BACK, THE FILE STILL DIFFERS after {what}")));
                    }
                    Err(e) => tell(Said::Found(format!("PUT BACK, IT CAN'T BE SAVED ({e}) after {}", history.iter().map(|h| h.0.as_str()).collect::<Vec<_>>().join(", ").chars().take(400).collect::<String>()))),
                    _ => {}
                }
            }
        }
    }
    tell(Said::Done(runs, groups.0.len()));
}

/// The same checks for a format's own tests, on a made-up save: `runs` runs of edits, always the
/// same ones. A save put back as it was may still be packed differently, an edit may change nothing
/// (adding to a full list) or take many entries away, and values that don't go together are
/// refused with the reason when saving: none of those fails here.
#[track_caller]
pub fn edits_hold(name: &str, raw: &[u8], runs: u64) {
    let (found, done) = (std::cell::RefCell::new(vec![]), std::cell::Cell::new(0));
    one_file(raw, &[], &Options::for_path(Path::new(name)), 60, runs, 0x5EED_F00D, false, &|s| match s {
        Said::Found(f) if !["PUT BACK, THE FILE", "ADDS OR REMOVES", "MANY VALUES GONE", "ACCEPTED, THEN REFUSED"].iter().any(|k| f.starts_with(k)) => found.borrow_mut().push(f),
        Said::Done(_, groups) => done.set(groups),
        _ => {}
    });
    assert!(done.get() > 0, "{name}: nothing to edit, so nothing was checked");
    let found = found.into_inner();
    assert!(found.is_empty(), "{name}:\n{}", found.join("\n"));
}

/// The checks over the files on a list, as described at the top.
pub fn sweep() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).expect("the list of files");
    let num = |k: &str, d: u64| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let (secs, seed) = (num("SAVE_EDITOR_FUZZ_SECS", 30), num("SAVE_EDITOR_FUZZ_SEED", 0x5EED_F00D));
    let shapes = std::env::var_os("SAVE_EDITOR_FUZZ_SHAPES").is_some();
    let hook = std::panic::take_hook();
    if std::env::var_os("SAVE_EDITOR_FUZZ_TRACE").is_none() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    let mut problems = 0;
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let Ok(raw) = std::fs::read(path) else { continue };
        let path_opts = Options::for_path(Path::new(path));
        // Other saves of the same length beside it, for finding its checksum.
        let others: Vec<Vec<u8>> = Path::new(path)
            .parent()
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| raw.len() <= 256 << 10 && e.metadata().is_ok_and(|m| m.is_file() && m.len() == raw.len() as u64))
            .take(6)
            .filter_map(|e| std::fs::read(e.path()).ok())
            .collect();
        let (tx, rx) = mpsc::channel();
        let seed = seed ^ path.bytes().fold(0, |h: u64, b| h.wrapping_mul(31).wrapping_add(b as u64));
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || {
                let tell = |s: Said| {
                    let _ = tx.send(s);
                };
                if let Err(e) = catch_unwind(AssertUnwindSafe(|| one_file(&raw, &others, &path_opts, secs, u64::MAX, seed, shapes, &tell))) {
                    tell(Said::Found(format!("PANIC outside an edit: {}", panic_text(&*e))));
                    tell(Said::Done(0, 0));
                }
            })
            .expect("thread");
        let mut kinds = BTreeMap::<String, u64>::new();
        let say = |f: String, kinds: &mut BTreeMap<String, u64>| {
            // One line for each kind of failure at each kind of place.
            let place = f.split(" after ").nth(1).unwrap_or("").split(" = ").next().unwrap_or("").to_string();
            let place = if f.starts_with("PUT BACK") { String::new() } else { shape(&place) };
            let key = format!("{}|{place}", f.split(" (").next().unwrap_or(&f));
            if !kinds.contains_key(&key) && kinds.len() < 25 {
                println!("   {f}  [seed {seed}]  {path}");
            }
            *kinds.entry(key).or_default() += 1;
        };
        loop {
            match rx.recv_timeout(Duration::from_secs(120)) {
                Ok(Said::Alive) => {}
                Ok(Said::Found(f)) => say(f, &mut kinds),
                Ok(Said::Done(runs, groups)) => {
                    println!("{runs:>7} runs, {groups} groups, {} problem kinds  {path}", kinds.len());
                    break;
                }
                Err(_) => {
                    say("HANG: nothing for 120s".into(), &mut kinds);
                    println!("      ? runs, {} problem kinds  {path}", kinds.len());
                    break;
                }
            }
        }
        problems += kinds.len();
    }
    std::panic::set_hook(hook);
    println!("\nPROBLEM KINDS: {problems}");
}

/// Does a reader take a file that only has the right size? For the size of every file on the list
/// (`SAVE_EDITOR_SCAN`): zeros, 0xFF, noise and plain text of that length must not open as a game's save.
#[test]
#[ignore]
fn size_alone_is_not_enough() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    let sizes: std::collections::BTreeSet<usize> = list.lines().filter_map(|p| Some(std::fs::metadata(p.trim()).ok()?.len() as usize)).filter(|n| (16..8 << 20).contains(n)).collect();
    let mut claimed = std::collections::BTreeMap::new();
    for &n in &sizes {
        let mut rng = Rng(n as u64 | 1);
        let text: Vec<u8> = b"<notes>\nMeet at the gate at 9, bring 12 torches.\n".iter().copied().cycle().take(n).collect();
        let tries = [("zeros", vec![0; n]), ("0xFF", vec![0xFF; n]), ("noise", (0..n).map(|_| rng.next() as u8).collect()), ("text", text)];
        for (what, d) in tries {
            let got = decode_with(&d, &Options::default());
            if matches!(got.content, Content::Tree(_)) {
                claimed.entry((got.content.kind(), what)).or_insert(n);
            }
        }
    }
    println!("{} sizes", sizes.len());
    for ((kind, what), n) in claimed {
        println!("CLAIMED {kind} | {what} of {n} bytes");
    }
}

/// A new format comes with a sample its tests edit, save and read back (`edits_hold`). The older
/// ones without it are counted, and that number only goes down.
#[test]
fn new_formats_check_their_edits() {
    fn files(dir: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(std::fs::read_to_string(&p).unwrap());
            }
        }
    }
    let mut all = vec![];
    for dir in base::repo::readers() {
        files(&dir, &mut all);
    }
    let without = all.iter().filter(|s| s.contains("\npub fn parse(") && !s.contains("edits_hold")).count();
    assert!(without <= 259, "{without} formats have no test that edits a sample and saves it: call crate::edit_fuzz::edits_hold in the new one's tests");
}
