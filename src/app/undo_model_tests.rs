//! Undo and redo against a model: random runs of single edits, mass edits, undo, redo and
//! revert on real readers' documents. After every step the document must be exactly the state
//! the model expects, undoing everything must give back the file's bytes, and redoing
//! everything must give back the last edited state.
//!
//! The regular run uses the made-up saves of every table-driven screen (`synthetic.rs`); more
//! files can be given with `SAVE_EDITOR_SCAN=list.txt cargo test --release undo_redo_model_on_files -- --ignored --nocapture`.

use super::*;
use crate::formats::{decode_with, encode};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn now_root(app: &App) -> Value {
    app.doc.as_ref().and_then(|d| root(&d.content)).cloned().unwrap_or(Value::Null)
}

fn now_bytes(app: &App) -> Vec<u8> {
    let d = app.doc.as_ref().unwrap();
    encode(&d.layers, &d.content).unwrap_or_default()
}

/// Values a player can type over: the tree's editable values, or every plain JSON value.
fn editable(app: &App) -> Vec<String> {
    fn walk(v: &Value, p: String, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => m.iter().for_each(|(k, x)| walk(x, format!("{p}/{}", k.replace('~', "~0").replace('/', "~1")), out)),
            Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| walk(x, format!("{p}/{i}"), out)),
            _ => out.push(p),
        }
    }
    let mut out = vec![];
    match app.doc.as_ref().map(|d| &d.content) {
        Some(Content::Tree(t)) => out.extend(t.editable.keys().filter(|p| t.view.pointer(p).is_some_and(|v| !v.is_object() && !v.is_array())).cloned()),
        Some(Content::Json { value, .. }) => walk(value, String::new(), &mut out),
        _ => {}
    }
    out.sort();
    out
}

/// Another value a player could type, sometimes one the reader may refuse.
fn other(app: &App, ptr: &str, v: &Value, rng: &mut Rng) -> Value {
    if let Some(Content::Tree(t)) = app.doc.as_ref().map(|d| &d.content) {
        if let Some(list) = t.choices(ptr).filter(|l| !l.is_empty()) {
            return Value::from(list[rng.below(list.len())].clone());
        }
    }
    match v {
        Value::Bool(b) => Value::Bool(!b),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => Value::from(match rng.below(5) {
                0 => i.saturating_add(1),
                1 => i.saturating_sub(1),
                2 => 0,
                3 => i64::MAX,
                _ => -1,
            }),
            (_, Some(f)) => crate::tree::num(f + 0.5),
            _ => v.clone(),
        },
        Value::String(s) => Value::from(if rng.below(2) == 0 { format!("{s}x") } else { "A".into() }),
        _ => v.clone(),
    }
}

/// One random run on `path`; `None` when the file has nothing to edit, else what went wrong.
fn run_model(ctx: &egui::Context, path: &Path, seed: u64, steps: usize) -> Option<Result<usize, String>> {
    let original = std::fs::read(path).ok()?;
    let mut app = App::with(ctx, Settings::default(), false);
    app.load(path);
    let ptrs = editable(&app);
    if ptrs.is_empty() || !matches!(app.doc.as_ref().map(|d| &d.content), Some(Content::Json { .. } | Content::Tree(_))) {
        return None;
    }
    let exact = now_bytes(&app) == original;
    // The model: every state the undo stack can reach, and where we are in it.
    let mut states = vec![now_root(&app)];
    let mut at = 0;
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut clock = 0.0;
    let mut log = vec![];
    let mut made = 0;
    let fail = |log: &[String], what: String| Err(format!("{what}\n      after: {}", log.join(", ")));
    for _ in 0..steps {
        // Edits far apart in time, so the app never merges two into one undo step.
        clock += 10.0;
        let before = app.undo.len();
        match rng.below(10) {
            0..=3 => {
                let p = &ptrs[rng.below(ptrs.len())];
                let cur = now_root(&app).pointer(p).cloned().unwrap_or(Value::Null);
                let v = other(&app, p, &cur, &mut rng);
                log.push(format!("edit {p}"));
                app.apply_edit(p.clone(), v, clock);
            }
            4 => {
                let root = now_root(&app);
                let edits: Vec<(String, Value)> = (0..2 + rng.below(4))
                    .map(|_| {
                        let p = ptrs[rng.below(ptrs.len())].clone();
                        let v = other(&app, &p, &root.pointer(&p).cloned().unwrap_or(Value::Null), &mut rng);
                        (p, v)
                    })
                    .collect();
                log.push(format!("mass edit of {}", edits.len()));
                app.apply_edits(edits, clock);
            }
            5..=6 => {
                log.push("undo".into());
                app.undo_redo(true);
                if at > 0 {
                    at -= 1;
                }
            }
            7..=8 => {
                log.push("redo".into());
                app.undo_redo(false);
                if at + 1 < states.len() {
                    at += 1;
                }
            }
            _ => {
                log.push("revert".into());
                app.revert_all();
                states.truncate(1);
                at = 0;
            }
        }
        let after = app.undo.len();
        if let Some(l) = log.last_mut() {
            l.push_str(&format!(" [{before}->{after}/{}]", app.redo.len()));
        }
        if log.last().is_some_and(|l| l.starts_with("edit") || l.starts_with("mass")) {
            if after > before + 1 {
                return Some(fail(&log, format!("one action made {} undo steps", after - before)));
            }
            if after == before + 1 {
                states.truncate(at + 1);
                states.push(now_root(&app));
                at += 1;
                made += 1;
            } else if app.redo.is_empty() {
                // Changed and changed back (no step left): what could be redone is gone.
                states.truncate(at + 1);
            }
        }
        if app.undo.len() != at || app.redo.len() != states.len() - 1 - at {
            return Some(fail(&log, format!("undo/redo stacks {}/{}, the model expects {}/{}", app.undo.len(), app.redo.len(), at, states.len() - 1 - at)));
        }
        if now_root(&app) != states[at] {
            let diff = crate::bughunt::first_diff(&states[at], &now_root(&app), String::new()).unwrap_or_default();
            return Some(fail(&log, format!("the document is not the state the model expects: {diff}")));
        }
        if app.dirty != (states[at] != states[0]) {
            return Some(fail(&log, "shows unsaved changes with every change undone".into()));
        }
    }
    // Redo everything, then undo everything: the last state, then the file as it was.
    while !app.redo.is_empty() {
        app.undo_redo(false);
    }
    if now_root(&app) != *states.last().unwrap() {
        return Some(fail(&log, "redoing everything doesn't give the last edited state".into()));
    }
    let d = app.doc.as_ref().unwrap();
    if let Ok(out) = encode(&d.layers, &d.content) {
        let again = decode_with(&out, &d.opts);
        if !crate::formats::verified(&again.content, &d.content) {
            let diff = crate::bughunt::first_diff(&now_root(&app), crate::corpus_sweep::root(&again.content).unwrap_or(&Value::Null), String::new());
            return Some(fail(&log, format!("the edited document doesn't read back as itself once written: {}", diff.unwrap_or_default())));
        }
    }
    while !app.undo.is_empty() {
        app.undo_redo(true);
    }
    if now_root(&app) != states[0] {
        return Some(fail(&log, "undoing everything doesn't give the original back".into()));
    }
    if exact && now_bytes(&app) != original {
        return Some(fail(&log, "undoing everything doesn't write the original bytes".into()));
    }
    if app.dirty {
        return Some(fail(&log, "shows unsaved changes with every change undone".into()));
    }
    Some(Ok(made))
}

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("use-undo-model-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn undo_redo_follow_the_model_on_every_synthetic_save() {
    let _l = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::i18n::set(Some("en"));
    let dir = folder("synthetic");
    let ctx = egui::Context::default();
    let (mut checked, mut steps, mut bad) = (0, 0, vec![]);
    for (i, (name, file, bytes)) in crate::synthetic::all_saves().into_iter().enumerate() {
        let path = dir.join(file);
        std::fs::write(&path, &bytes).unwrap();
        for seed in 0..3u64 {
            match run_model(&ctx, &path, 0x9E37_79B9 ^ (i as u64) << 8 ^ seed, 40) {
                Some(Ok(made)) => {
                    checked += 1;
                    steps += made;
                }
                Some(Err(e)) => bad.push(format!("{name} (seed {seed}): {e}")),
                None => {}
            }
        }
        let _ = std::fs::remove_file(&path);
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(checked >= 150, "only {checked} runs had values to edit");
    assert!(steps >= checked * 5, "only {steps} undo steps were made in {checked} runs");
}

#[test]
#[ignore]
fn undo_redo_model_on_files() {
    let _l = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::i18n::set(Some("en"));
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    let ctx = egui::Context::default();
    let mut bad = 0;
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        for seed in 0..4u64 {
            match run_model(&ctx, Path::new(path), 0xC0FFEE ^ seed, 60) {
                Some(Ok(_)) => {}
                Some(Err(e)) => {
                    bad += 1;
                    println!("FAIL (seed {seed}) {path}: {e}");
                }
                None => {
                    println!("nothing to edit: {path}");
                    break;
                }
            }
        }
    }
    println!("failures: {bad}");
    assert_eq!(bad, 0);
}

/// An edit typed back to where it started drops its undo step; the next edit of that value
/// must start a step of its own, not change the step before it (made earlier, or before a mass
/// edit), or undo would skip a state.
#[test]
fn an_edit_typed_back_does_not_merge_into_the_step_before() {
    let _l = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::i18n::set(Some("en"));
    let dir = folder("typed-back");
    let path = dir.join("save.json");
    std::fs::write(&path, br#"{"gold": 1, "gems": 5}"#).unwrap();
    let ctx = egui::Context::default();
    let mut app = App::with(&ctx, Settings::default(), false);
    app.load(&path);
    let gold = |app: &App| now_root(app)["gold"].clone();
    app.apply_edit("/gold".into(), json!(2), 0.0);
    // Later: changed, then typed back within the merge time.
    app.apply_edit("/gold".into(), json!(3), 10.0);
    app.apply_edit("/gold".into(), json!(2), 10.5);
    assert_eq!(app.undo.len(), 1);
    app.apply_edit("/gold".into(), json!(4), 11.0);
    assert_eq!(app.undo.len(), 2, "a step of its own");
    app.undo_redo(true);
    assert_eq!(gold(&app), json!(2), "undo goes back to the earlier edit, not past it");
    // The same through a mass edit that changes a value and puts it back.
    app.apply_edits(vec![("/gold".into(), json!(7)), ("/gold".into(), json!(2)), ("/gold".into(), json!(9))], 20.0);
    app.undo_redo(true);
    assert_eq!(gold(&app), json!(2));
    app.undo_redo(true);
    assert_eq!(gold(&app), json!(1));
    let _ = std::fs::remove_dir_all(&dir);
}
