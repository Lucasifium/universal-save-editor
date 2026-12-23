//! Round-trip agreement over real sample saves and changed copies of them (ignored by default):
//!
//!     SAVE_EDITOR_SCAN=list.txt SAVE_EDITOR_FUZZ_SECS=60 cargo test --release roundtrip_fuzz -- --ignored --nocapture
//!
//! `mutation_fuzz` asks whether a save survives one unchanged re-save. This asks whether the
//! reader and the writer agree with each other over several steps, for the file itself and for
//! changed copies (same mutations as `mutation_fuzz`) that still open as editable data:
//! - saving, opening and saving again gives the same bytes as the first save (no drift that
//!   grows or changes the file with every save),
//! - a few values, each set to a plausible other value, read back as set, leave every other
//!   value as it was, and the edited file saves again to the same bytes,
//! - setting the value back (the way undo does, derived values included) saves to the same
//!   bytes as the unchanged document.
//! `SAVE_EDITOR_FUZZ_SEED` and `SAVE_EDITOR_FUZZ_OUT=dir` work as in `mutation_fuzz`;
//! `SAVE_EDITOR_FUZZ_TRACE=1` shows where a panic happened.

use crate::corpus_sweep::{fields, get, plausible, same_value};
use crate::formats::{decode_with, encode, same_layers, verified, Content, Options};
use crate::mutate_fuzz::{panic_text, Rng, Seed, Worker, OPENED};
use serde_json::Value;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

/// How many values are edited per case.
const EDITS: usize = 4;

/// Sets one value as the app does: `Ok` with the values the format changed along with it.
fn set(c: &mut Content, p: &str, v: Value) -> Result<Vec<(String, Value, Value)>, String> {
    match c {
        Content::Tree(t) => t.set(p, v).map(|_| t.take_derived()),
        Content::Json { value, .. } => match value.pointer_mut(p) {
            Some(t) => {
                *t = v;
                Ok(vec![])
            }
            None => Err("no such value".into()),
        },
        _ => Err("not editable".into()),
    }
}

/// Puts a value and the values that changed with it back, as undo does.
fn undo(c: &mut Content, p: &str, before: Value, derived: &[(String, Value, Value)]) -> Result<(), String> {
    set(c, p, before)?;
    if let Content::Tree(t) = c {
        for (dp, b, _) in derived {
            t.set_plain(dp, b.clone());
        }
    }
    Ok(())
}

/// Every check on one copy; `None` when it passes.
fn check(bytes: &[u8], opts: &Options, _exact: bool) -> Option<String> {
    let r = catch_unwind(AssertUnwindSafe(|| {
        let d = decode_with(bytes, opts);
        if !matches!(d.content, Content::Tree(_) | Content::Json { .. }) {
            return None;
        }
        OPENED.fetch_add(1, Relaxed);
        let Ok(first) = encode(&d.layers, &d.content) else { return None };
        let again = decode_with(&first, opts);
        if !same_layers(&again.layers, &d.layers) || !verified(&again.content, &d.content) {
            // `mutation_fuzz` reports this one; the app refuses such a write.
            return None;
        }
        match encode(&again.layers, &again.content) {
            Ok(second) if second != first => return Some(differs("SAVING TWICE DRIFTS", &first, &second)),
            Err(e) => return Some(format!("SAVED FILE CAN'T BE SAVED AGAIN ({e})")),
            _ => {}
        }
        let all = fields(&d.content, 64);
        // Values picked from the copy's bytes, so each changed copy edits other values.
        let mut rng = Rng(bytes.iter().fold(0xA076_1D64_78BD_642F_u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01B3)) | 1);
        for _ in 0..EDITS.min(all.len()) {
            let p = &all[rng.below(all.len())];
            let (Some(old), Some(v)) = (get(&d.content, p).cloned(), plausible(&d.content, p)) else { continue };
            let mut c = d.content.clone();
            let Ok(derived) = set(&mut c, p, v) else { continue };
            // Adding an entry moves what follows it; those checks are `verified`'s.
            if matches!(&c, Content::Tree(t) if t.reshaped()) {
                continue;
            }
            let Some(stored) = get(&c, p).cloned() else { continue };
            let Ok(edited) = encode(&d.layers, &c) else { continue };
            let back = decode_with(&edited, opts);
            // Relaxed JSON becomes plain JSON once what made it relaxed is written cleanly.
            let same_kind = back.content.kind() == c.kind() || matches!(&back.content, Content::Json { .. }) && c.kind().starts_with("JSON");
            if !same_kind || !same_layers(&back.layers, &d.layers) {
                return Some(format!("EDITED SAVE OPENS AS SOMETHING ELSE ({p}: {} -> {})", c.kind(), back.content.kind()));
            }
            match get(&back.content, p) {
                Some(b) if same_value(b, &stored) => {}
                // A count of 0, or an emptied slot, takes the entry off the list it was shown in.
                None if matches!(&stored, Value::Number(n) if n.as_f64() == Some(0.0)) || stored.as_str().is_some_and(|s| s.starts_with('(')) => {}
                b => return Some(format!("EDIT READS BACK DIFFERENTLY ({p} = {stored}, read back {})", b.map_or("nothing".into(), Value::to_string))),
            }
            if !verified(&back.content, &c) {
                // The app refuses this write (the read-back check), so it is reported, not unsafe.
                let other = first_difference(crate::corpus_sweep::root(&c), crate::corpus_sweep::root(&back.content), String::new()).unwrap_or_default();
                return Some(format!("EDIT CHANGES OTHER VALUES ({p} = {stored}; first other: {other})"));
            }
            match encode(&back.layers, &back.content) {
                Ok(second) if second != edited => return Some(differs(&format!("EDITED SAVE DRIFTS ON THE NEXT SAVE ({p})"), &edited, &second)),
                Err(e) => return Some(format!("EDITED SAVE CAN'T BE SAVED AGAIN ({p}: {e})")),
                _ => {}
            }
            if undo(&mut c, p, old, &derived).is_err() {
                return Some(format!("EDIT CAN'T BE UNDONE ({p})"));
            }
            match encode(&d.layers, &c) {
                Ok(undone) if undone != first => return Some(differs(&format!("EDIT THEN UNDO LEAVES CHANGES ({p})"), &first, &undone)),
                Err(e) => return Some(format!("UNDONE EDIT CAN'T BE SAVED ({p}: {e})")),
                _ => {}
            }
        }
        None
    }));
    match r {
        Ok(found) => found,
        Err(e) => Some(format!("PANIC: {}", panic_text(&*e))),
    }
}

/// Where two views first differ, with both values.
pub(crate) fn first_difference(a: Option<&Value>, b: Option<&Value>, at: String) -> Option<String> {
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))).find_map(|k| first_difference(x.get(k), y.get(k), format!("{at}/{k}")))
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) => (0..x.len().max(y.len())).find_map(|i| first_difference(x.get(i), y.get(i), format!("{at}/{i}"))),
        (x, y) if x == y => None,
        (x, y) => Some(format!("{at}: {} -> {}", x.map_or("nothing".into(), Value::to_string), y.map_or("nothing".into(), Value::to_string))),
    }
}

/// `what`, with the sizes and the first byte that differs.
fn differs(what: &str, a: &[u8], b: &[u8]) -> String {
    let at = a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
    format!("{what} ({} -> {} bytes, first difference at {at})", a.len(), b.len())
}

#[test]
#[ignore]
fn roundtrip_fuzz() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).expect("the list of files");
    let secs: u64 = std::env::var("SAVE_EDITOR_FUZZ_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let seed: u64 = std::env::var("SAVE_EDITOR_FUZZ_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x5EED_F00D);
    let keep = std::env::var_os("SAVE_EDITOR_FUZZ_OUT").map(PathBuf::from);
    let mut problems = 0;
    let mut worker = Worker::with(check);
    let hook = std::panic::take_hook();
    // SAVE_EDITOR_FUZZ_TRACE=1 keeps the panic messages (with RUST_BACKTRACE, where they come from).
    if std::env::var_os("SAVE_EDITOR_FUZZ_TRACE").is_none() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let Ok(raw) = std::fs::read(path) else { continue };
        let opts = Options::for_path(Path::new(path));
        let size = raw.len();
        let from = Seed::new(raw, &opts);
        OPENED.store(0, Relaxed);
        let mut rng = Rng(seed ^ size as u64 ^ 0x9E37_79B9_7F4A_7C15);
        let (t0, mut cases) = (Instant::now(), 0u64);
        let mut kinds = std::collections::BTreeMap::<String, u64>::new();
        // Case 1 is the file itself.
        while cases == 0 || t0.elapsed() < Duration::from_secs(secs) {
            // `mutation_fuzz` reports data that can't be packed again.
            let Ok((c, _)) = from.case(cases, &mut rng) else { continue };
            cases += 1;
            let (found, _) = worker.check(c.clone(), opts.clone(), false);
            if let Some(f) = found {
                let key = f.split(" (").next().unwrap_or(&f).chars().take(160).collect::<String>();
                if !kinds.contains_key(&key) {
                    println!("   {f}  [case {cases}, seed {seed}]  {path}");
                    if let Some(dir) = &keep {
                        let _ = std::fs::create_dir_all(dir);
                        let name = Path::new(path).file_name().unwrap_or_default().to_string_lossy();
                        let _ = std::fs::write(dir.join(format!("{name}.case{cases}")), &c);
                    }
                }
                *kinds.entry(key).or_default() += 1;
                if f.starts_with("HANG") {
                    break;
                }
            }
        }
        problems += kinds.len();
        println!("{cases:>7} cases, {} opened, {} problem kinds  {path}", OPENED.load(Relaxed), kinds.len());
    }
    std::panic::set_hook(hook);
    println!("\nPROBLEM KINDS: {problems}");
}
