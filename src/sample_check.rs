//! Sample check: every game screen must open the saves of its game on that screen.
//!
//! `tests/screen-samples.tsv` lists every screen with its status: `sample` (a public save of
//! the game was opened on it and checked) or `none` (no public save could be found yet).
//! `every_screen_has_a_sample_status` fails when a screen is missing from the list, or the list
//! names a screen that no longer exists, so a new screen can't be added without saying whether
//! it was checked on a real save.
//!
//! The saves themselves are never kept in the repository. To check them on your machine, put
//! one `screen<TAB>path` line per save into a file and run
//!
//!     SAVE_EDITOR_SAMPLES=samples.tsv cargo test --release screens_open_their_samples -- --nocapture
//!
//! (without the variable the test does nothing). Each save is opened with the full decode chain
//! and has to land on its screen, hold editable values, and write back unchanged.
//! `scripts/check-samples.sh` wraps both steps.
//!
//! To find which screen each file in a list opens on (to build such a list):
//!
//!     SAVE_EDITOR_SCAN=files.txt cargo test --release which_screen -- --ignored --nocapture

use crate::formats::{decode_with, describe, encode, same_data, same_layers, Content, Decoded, Options};
use crate::game_ui::{detect, simple, Game};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

const STATUS: &str = include_str!("../tests/screen-samples.tsv");

/// The screen a decoded save opens on, by name: a `Game` variant, or a table-driven game's name.
pub(crate) fn screen_of(d: &Decoded) -> Option<String> {
    let game = match &d.content {
        Content::Tree(t) => detect(&t.kind_name, &t.view),
        Content::Json { value, .. } => detect("JSON", value),
        _ => None,
    }?;
    Some(screen_name(game))
}

pub(crate) fn screen_name(g: Game) -> String {
    match g {
        Game::Simple(i) => simple::game_name(i).to_string(),
        other => format!("{other:?}"),
    }
}

/// Every screen: the `Game` variants (read from the enum's source) and the table-driven games.
pub(crate) fn all_screens() -> BTreeSet<String> {
    let src = include_str!("game_ui/mod.rs");
    let src = src.replace("\r\n", "\n");
    let body = src.split("pub enum Game {").nth(1).expect("Game enum").split("\n}").next().unwrap();
    let mut out = BTreeSet::new();
    for l in body.lines().map(str::trim) {
        if l.starts_with("//") || l.is_empty() {
            continue;
        }
        let name = l.split("//").next().unwrap_or("").trim().trim_end_matches(',');
        if name.chars().all(|c| c.is_ascii_alphanumeric()) {
            out.insert(name.to_string());
        }
    }
    // The reading above skips what it doesn't understand: fail loudly if it lost the enum.
    assert!(out.len() > 100, "could not read the Game variants from src/game_ui/mod.rs");
    for s in simple::all() {
        out.insert(s.name.to_string());
    }
    out
}

fn statuses() -> BTreeMap<String, (String, String)> {
    let mut m = BTreeMap::new();
    for (n, l) in STATUS.lines().enumerate() {
        if l.starts_with('#') || l.trim().is_empty() {
            continue;
        }
        let mut f = l.split('\t');
        let (screen, status, note) = (f.next().unwrap_or(""), f.next().unwrap_or(""), f.next().unwrap_or(""));
        assert!(matches!(status, "sample" | "none"), "tests/screen-samples.tsv line {}: status must be `sample` or `none`", n + 1);
        assert!(m.insert(screen.to_string(), (status.to_string(), note.to_string())).is_none(), "tests/screen-samples.tsv: `{screen}` is listed twice");
    }
    m
}

#[test]
fn every_screen_has_a_sample_status() {
    let screens = all_screens();
    let listed = statuses();
    let missing: Vec<_> = screens.iter().filter(|s| !listed.contains_key(*s)).collect();
    let stale: Vec<_> = listed.keys().filter(|s| !screens.contains(*s)).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "tests/screen-samples.tsv is out of date.\nScreens with no line (open a public save of the game on the screen, then add `<screen>\\tsample\\t<where the save came from>`, or `<screen>\\tnone\\t<why>` if there is none): {missing:?}\nLines for screens that no longer exist: {stale:?}"
    );
}

/// Opens one save as the app does and checks it. Returns the problems found.
pub(crate) fn check_open(screen: &str, path: &Path) -> Vec<String> {
    let mut bad = vec![];
    let Ok(raw) = std::fs::read(path) else { return vec!["cannot read the file".into()] };
    let opts = Options::for_path(path);
    let r = catch_unwind(AssertUnwindSafe(|| {
        let d = decode_with(&raw, &opts);
        let got = screen_of(&d);
        let rows = match &d.content {
            Content::Tree(t) => t.editable.len(),
            Content::Json { .. } => 1,
            _ => 0,
        };
        let back = encode(&d.layers, &d.content).ok().map(|out| {
            let again = decode_with(&out, &opts);
            (out == raw, same_layers(&again.layers, &d.layers) && same_data(&again.content, &d.content))
        });
        (got, rows, back, describe(&d.layers, &d.content))
    }));
    match r {
        Err(_) => bad.push("panicked while opening".into()),
        Ok((got, rows, back, kind)) => {
            if got.as_deref() != Some(screen) {
                bad.push(format!("opens on {:?} instead ({kind})", got));
            }
            if rows == 0 {
                bad.push("no editable values".into());
            }
            match back {
                None => bad.push("cannot be written back".into()),
                Some((_, false)) => bad.push("writes back different data".into()),
                // Not byte-identical is fine for archives that are rebuilt (zip) when it reads back the same.
                Some((false, true)) => println!("  note: re-encoded bytes differ but read back the same ({kind})"),
                Some((true, true)) => {}
            }
        }
    }
    bad
}

#[test]
fn screens_open_their_samples() {
    let Ok(list) = std::env::var("SAVE_EDITOR_SAMPLES") else { return };
    let listed = statuses();
    let text = std::fs::read_to_string(&list).expect("SAVE_EDITOR_SAMPLES file");
    let mut failures = vec![];
    let (mut ok, mut absent) = (0, 0);
    let mut seen = BTreeSet::new();
    for l in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let Some((screen, path)) = l.split_once('\t') else { continue };
        let path = Path::new(path.trim());
        if !path.exists() {
            absent += 1;
            continue;
        }
        let bad = check_open(screen, path);
        if bad.is_empty() {
            ok += 1;
            seen.insert(screen.to_string());
        } else {
            failures.push(format!("{screen}: {} ({})", bad.join("; "), path.display()));
        }
    }
    println!("{ok} saves open on their screen, {absent} listed saves not present here");
    for (s, (st, _)) in &listed {
        if st == "sample" && !seen.contains(s) && std::env::var_os("SAVE_EDITOR_STRICT").is_some() {
            failures.push(format!("{s}: marked `sample` but no listed save of it opened"));
        }
    }
    assert!(failures.is_empty(), "{} problems:\n{}", failures.len(), failures.join("\n"));
}

/// Research aid: the screen each file of SAVE_EDITOR_SCAN (one path per line) opens on, with
/// whether it writes back unchanged: `screen<TAB>path<TAB>result`.
#[test]
#[ignore]
fn which_screen() {
    std::panic::set_hook(Box::new(|_| {}));
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let p = Path::new(path);
        let Ok(meta) = std::fs::metadata(p) else { continue };
        if meta.len() > 200 << 20 {
            continue;
        }
        let Ok(raw) = std::fs::read(p) else { continue };
        let opts = Options::for_path(p);
        // Where a run that is killed (out of memory) stopped, for the wrapper script.
        if let Ok(f) = std::env::var("SAVE_EDITOR_CURRENT") {
            let _ = std::fs::write(f, path);
        }
        let r = catch_unwind(AssertUnwindSafe(|| {
            let d = decode_with(&raw, &opts);
            let screen = screen_of(&d);
            if std::env::var_os("SAVE_EDITOR_SCREEN_ONLY").is_some() {
                // With the other screens the save fits, when there are any.
                let fits = match &d.content {
                    Content::Tree(t) => crate::game_ui::fitting(&t.kind_name, &t.view, p),
                    Content::Json { value, .. } => crate::game_ui::fitting("JSON", value, p),
                    _ => vec![],
                };
                let also: Vec<String> = fits.into_iter().skip(1).map(screen_name).collect();
                return (screen, if also.is_empty() { "not written".to_string() } else { format!("also fits {}", also.join(", ")) });
            }
            let res = match encode(&d.layers, &d.content) {
                Err(_) => "noencode".to_string(),
                Ok(out) => {
                    let again = decode_with(&out, &opts);
                    if !(same_layers(&again.layers, &d.layers) && same_data(&again.content, &d.content)) {
                        "READBACK-DIFFERS".to_string()
                    } else if out == raw {
                        "identical".to_string()
                    } else {
                        "same-data".to_string()
                    }
                }
            };
            (screen, res)
        }));
        match r {
            Ok((Some(s), res)) => println!("SCREEN\t{s}\t{path}\t{res}"),
            Ok((None, _)) => {}
            Err(_) => println!("PANIC\t-\t{path}\t-"),
        }
    }
}

/// Research aid: what every place of a data/games screen reads as in a real save. Each line of
/// SAVE_EDITOR_SCAN is `game name<TAB>save`.
#[test]
#[ignore]
fn screen_values() {
    use crate::game_ui::simple::{all, detect, resolve};
    use serde_json::Value;
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    for (name, path) in list.lines().filter_map(|l| l.split_once('\t')) {
        let d = decode_with(&std::fs::read(path).unwrap(), &Options::for_path(Path::new(path)));
        let (kind, root): (&str, &Value) = match &d.content {
            crate::formats::Content::Tree(t) => (&t.kind_name, &t.view),
            crate::formats::Content::Json { value, .. } => ("JSON", value),
            _ => {
                println!("== {name}: no tree");
                continue;
            }
        };
        let opens = detect(&kind, root).map(|i| all()[i as usize].name);
        println!("== {name}: {kind}, opens as {opens:?}");
        let Some(spec) = all().iter().find(|s| s.name == name) else { continue };
        let show = |label: &str, base: &Value, p: &str| {
            let v = base.pointer(&resolve(base, p));
            let text = v.map_or("MISSING".into(), |v| v.to_string().chars().take(60).collect::<String>());
            println!("  {label} = {text}{}", if v.is_none() { format!("  {p}") } else { String::new() });
        };
        for m in spec.markers {
            show("marker", root, m);
        }
        for (label, p) in spec.tiles.iter().chain(spec.sections.iter().flat_map(|s| s.rows)) {
            show(label, root, p);
        }
        for l in spec.lists {
            show(l.title, root, l.path);
        }
        for t in spec.tables {
            println!("  table {} {}", t.title, t.path);
            let Some(rows) = root.pointer(&resolve(root, t.path)) else {
                println!("  no list at {}", t.path);
                continue;
            };
            let first: Vec<&Value> = match rows {
                Value::Array(a) => a.iter().take(2).collect(),
                Value::Object(o) => o.values().take(2).collect(),
                _ => vec![],
            };
            for r in first {
                for p in t.name {
                    show("  name", r, p);
                }
                for (label, p) in t.cols {
                    show(&format!("  {label}"), r, p);
                }
            }
        }
    }
}

/// Research aid: prints every screen name, one per line.
#[test]
#[ignore]
fn list_screens() {
    for s in all_screens() {
        println!("SCREENNAME\t{s}");
    }
}

/// Research aid: writes what SAVE_EDITOR_OPEN would be saved as, unchanged, to SAVE_EDITOR_OUT.
#[test]
#[ignore]
fn reencode() {
    let path = std::path::PathBuf::from(std::env::var("SAVE_EDITOR_OPEN").expect("SAVE_EDITOR_OPEN"));
    let raw = std::fs::read(&path).unwrap();
    let d = decode_with(&raw, &Options::for_path(&path));
    std::fs::write(std::env::var("SAVE_EDITOR_OUT").expect("SAVE_EDITOR_OUT"), encode(&d.layers, &d.content).unwrap()).unwrap();
}

/// Research aid: prints the first part of the tree a save opens as (SAVE_EDITOR_OPEN, optional
/// SAVE_EDITOR_CHARS, default 3000), to read what the values look like.
#[test]
#[ignore]
fn dump_view() {
    let path = std::path::PathBuf::from(std::env::var("SAVE_EDITOR_OPEN").expect("SAVE_EDITOR_OPEN"));
    let n: usize = std::env::var("SAVE_EDITOR_CHARS").ok().and_then(|s| s.parse().ok()).unwrap_or(3000);
    let raw = std::fs::read(&path).unwrap();
    let d = decode_with(&raw, &Options::for_path(&path));
    let text = match &d.content {
        Content::Tree(t) => t.view.to_string(),
        Content::Json { value, .. } => value.to_string(),
        _ => "(not a tree)".to_string(),
    };
    println!("DUMP {}", text.chars().take(n).collect::<String>());
}

/// Lists the files in a list that open without a game screen, with how each one was read:
/// layers and format, how it writes back, and the first and last bytes of anything left as
/// bytes. For finding containers the editor could unpack:
///
///     SAVE_EDITOR_SCAN=files.txt cargo test --release opens_without_a_screen -- --ignored --nocapture
#[test]
#[ignore]
fn opens_without_a_screen() {
    std::panic::set_hook(Box::new(|_| {}));
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let p = Path::new(path);
        let Ok(raw) = std::fs::read(p) else { continue };
        let opts = Options::for_path(p);
        let r = catch_unwind(AssertUnwindSafe(|| {
            let d = decode_with(&raw, &opts);
            if screen_of(&d).is_some() {
                return None;
            }
            let kind = describe(&d.layers, &d.content);
            let pinned = opts.pinned(&d.layers);
            let back = match encode(&d.layers, &d.content) {
                Err(e) => format!("no-encode ({e})"),
                Ok(out) if out == raw => "identical".to_string(),
                Ok(out) => {
                    let again = decode_with(&out, &pinned);
                    if same_layers(&again.layers, &d.layers) && same_data(&again.content, &d.content) { "same-data" } else { "READBACK-DIFFERS" }.to_string()
                }
            };
            // The same with a byte changed: does the file read back with the change?
            let changed = match &d.content {
                Content::Binary(b) if !d.layers.is_empty() && !b.is_empty() => {
                    let mut b = b.clone();
                    let mid = b.len() / 2;
                    b[mid] ^= 1;
                    let c = Content::Binary(b);
                    match encode(&d.layers, &c) {
                        Err(e) => format!(", edit refused ({e})"),
                        Ok(out) => {
                            let again = decode_with(&out, &pinned);
                            if same_layers(&again.layers, &d.layers) && same_data(&again.content, &c) { ", edit kept" } else { ", EDIT-LOST" }.to_string()
                        }
                    }
                }
                _ => String::new(),
            };
            let bytes = match &d.content {
                Content::Binary(b) => {
                    let mut n = [0usize; 256];
                    b.iter().for_each(|&x| n[x as usize] += 1);
                    let len = b.len().max(1) as f64;
                    let entropy: f64 = n.iter().filter(|&&c| c > 0).map(|&c| c as f64 / len).map(|f| -f * f.log2()).sum();
                    let hex = |s: &[u8]| s.iter().map(|b| format!("{b:02x}")).collect::<String>();
                    format!("{} bytes, {entropy:.2} bits, {} .. {}", b.len(), hex(&b[..b.len().min(48)]), hex(&b[b.len().saturating_sub(24)..]))
                }
                Content::Text(t) => format!("text {:?}", t.chars().take(80).collect::<String>()),
                Content::Tree(t) => format!("{} values", t.editable.len()),
                Content::Json { .. } => String::new(),
            };
            Some(format!("{kind}\t{back}{changed}\t{bytes}\t{}", d.hint.unwrap_or_default()))
        }));
        match r {
            Ok(Some(line)) => println!("OPEN\t{path}\t{}\t{line}", raw.len()),
            Ok(None) => {}
            Err(_) => println!("PANIC\t{path}"),
        }
    }
}
