//! Mutation fuzzing over real sample saves (ignored by default):
//!
//!     SAVE_EDITOR_SCAN=list.txt SAVE_EDITOR_FUZZ_SECS=60 cargo test --release mutation_fuzz -- --ignored --nocapture
//!
//! Each file in the list is changed in small, structured ways (flipped bits, bytes set to 0 or
//! 0xFF, 16 and 32-bit lengths and counts set to edge values, bytes cut out or added, chunks
//! repeated), for `SAVE_EDITOR_FUZZ_SECS` seconds per file (30 by default). In a packed or
//! encrypted save every other case changes the data inside and packs it again, checksums
//! included. Every changed copy must:
//! - open without a panic and within 10 seconds,
//! - re-save unchanged to the same bytes when the reader turned it into an editable document
//!   (only checked when the untouched file itself re-saves byte for byte),
//! - read back, after that re-save, as the same document,
//! - draw on its game screen without a panic, when it still opens on one,
//! - never hold more than 4 times the memory the untouched file needs (at least 1 GB allowed).
//! `SAVE_EDITOR_FUZZ_SEED` changes the random sequence; failures print the seed and case
//! number, and `SAVE_EDITOR_FUZZ_OUT=dir` keeps each failing copy for a regression test.

use crate::formats::{decode_with, encode, same_layers, verified, Content, Layer, Options};
use serde_json::Value;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// A changed copy of `raw`: one to four structured changes.
pub(crate) fn mutate(raw: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut c = raw.to_vec();
    for _ in 0..1 + rng.below(4) {
        if c.is_empty() {
            c.push(rng.next() as u8);
            continue;
        }
        let at = rng.below(c.len());
        match rng.below(11) {
            0 => c[at] ^= 1 << rng.below(8),
            1 => c[at] = 0,
            2 => c[at] = 0xFF,
            3 => c[at] = rng.next() as u8,
            // A 32-bit length, count or offset set to an edge value.
            4 | 5 => {
                let at = at & !3;
                if at + 4 <= c.len() {
                    let old = u32::from_le_bytes(c[at..at + 4].try_into().unwrap());
                    let v = match rng.below(8) {
                        0 => 0,
                        1 => u32::MAX,
                        2 => i32::MAX as u32,
                        3 => 0x8000_0000,
                        4 => raw.len() as u32,
                        5 => old.wrapping_add(1),
                        6 => old.wrapping_sub(1),
                        _ => old.wrapping_mul(16),
                    };
                    c[at..at + 4].copy_from_slice(&v.to_le_bytes());
                }
            }
            // The same for a 16-bit one, and for a big-endian 32-bit one.
            9 => {
                let at = at & !1;
                if at + 2 <= c.len() {
                    let old = u16::from_le_bytes([c[at], c[at + 1]]);
                    let v = [0, u16::MAX, i16::MAX as u16, 0x8000, old.wrapping_add(1), old.wrapping_sub(1), old.wrapping_mul(16)][rng.below(7)];
                    c[at..at + 2].copy_from_slice(&v.to_le_bytes());
                }
            }
            10 => {
                let at = at & !3;
                if at + 4 <= c.len() {
                    let old = u32::from_be_bytes(c[at..at + 4].try_into().unwrap());
                    let v = [0, u32::MAX, i32::MAX as u32, raw.len() as u32, old.wrapping_add(1), old.wrapping_sub(1), old.wrapping_mul(16)][rng.below(7)];
                    c[at..at + 4].copy_from_slice(&v.to_be_bytes());
                }
            }
            6 => {
                let n = (1 + rng.below(16)).min(c.len() - at);
                c.drain(at..at + n);
            }
            7 => {
                let n = 1 + rng.below(16);
                let b: Vec<u8> = (0..n).map(|_| rng.next() as u8).collect();
                c.splice(at..at, b);
            }
            _ => {
                let n = (1 + rng.below(64)).min(c.len() - at);
                let chunk = c[at..at + n].to_vec();
                c.splice(at..at, chunk);
            }
        }
    }
    c
}

/// A save to change: the file, and what is inside its packing or encryption.
pub(crate) struct Seed {
    raw: Vec<u8>,
    inside: Option<(Vec<Layer>, Vec<u8>)>,
    /// Do unchanged copies, made from the file and from what is inside, re-save byte for byte?
    exact: [bool; 2],
}

impl Seed {
    pub(crate) fn new(raw: Vec<u8>, opts: &Options) -> Seed {
        let resaves = |b: &[u8]| {
            catch_unwind(AssertUnwindSafe(|| {
                let d = decode_with(b, opts);
                matches!(encode(&d.layers, &d.content), Ok(out) if out == b)
            }))
            .unwrap_or(false)
        };
        let inside = catch_unwind(AssertUnwindSafe(|| {
            let d = decode_with(&raw, opts);
            let plain = d.content.to_bytes().ok().filter(|_| !d.layers.is_empty())?;
            Some((d.layers, plain))
        }))
        .ok()
        .flatten();
        let packed = inside.as_ref().and_then(|(l, p)| encode(l, &Content::Binary(p.clone())).ok());
        let exact = [resaves(&raw), packed.is_some_and(|b| resaves(&b))];
        Seed { raw, inside, exact }
    }

    /// Case `n`, and whether it should re-save byte for byte. Case 0 is the file itself.
    pub(crate) fn case(&self, n: u64, rng: &mut Rng) -> Result<(Vec<u8>, bool), String> {
        match &self.inside {
            _ if n == 0 => Ok((self.raw.clone(), self.exact[0])),
            Some((layers, plain)) if n % 2 == 1 => {
                let changed = Content::Binary(mutate(plain, rng));
                match catch_unwind(AssertUnwindSafe(|| encode(layers, &changed))) {
                    Ok(Ok(b)) => Ok((b, self.exact[1])),
                    // This data can't be packed, which the app says.
                    Ok(Err(_)) => Ok((self.raw.clone(), self.exact[0])),
                    Err(e) => Err(format!("PANIC packing changed data: {}", panic_text(&*e))),
                }
            }
            _ => Ok((mutate(&self.raw, rng), self.exact[0])),
        }
    }
}

/// How many cases still opened as values (reset for each file): a low share says that the reader
/// refuses most changed copies, by a checksum for example, and little of it was tried.
pub(crate) static OPENED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// Draws the game screen `content` opens on, if any, once at desktop width.
fn draw(content: &Content) {
    use eframe::egui;
    let (game, tree, view) = match content {
        Content::Tree(t) => (crate::game_ui::detect(&t.kind_name, &t.view), Some(&**t), t.view.clone()),
        Content::Json { value, .. } => (crate::game_ui::detect("JSON", value), None, value.clone()),
        _ => (None, None, Value::Null.into()),
    };
    let Some(game) = game else { return };
    thread_local! {
        static CTX: egui::Context = {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            crate::theme::apply(&ctx, true);
            ctx
        };
    }
    let ctx = CTX.with(|c| c.clone());
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut cx = crate::game_ui::GameCtx { root: &view, baseline: &view, tree, edits: vec![], archive: None, open_entry: None };
                crate::game_ui::show(game, ui, &mut cx);
            });
        });
    }
}

/// Every check on one changed copy; `None` when it passes.
fn check(bytes: &[u8], opts: &Options, exact: bool) -> Option<String> {
    let r = catch_unwind(AssertUnwindSafe(|| {
        let d = decode_with(bytes, opts);
        if !matches!(d.content, Content::Tree(_) | Content::Json { .. }) && d.layers.is_empty() {
            return None;
        }
        if matches!(d.content, Content::Tree(_) | Content::Json { .. }) {
            OPENED.fetch_add(1, Relaxed);
        }
        let out = match catch_unwind(AssertUnwindSafe(|| encode(&d.layers, &d.content))) {
            Ok(Ok(out)) => out,
            Ok(Err(_)) => return None,
            Err(e) => return Some(format!("PANIC re-saving unchanged: {}", panic_text(&*e))),
        };
        if exact && matches!(d.content, Content::Tree(_)) && out != bytes {
            let at = out.iter().zip(bytes).position(|(a, b)| a != b).unwrap_or(out.len().min(bytes.len()));
            return Some(format!("UNCHANGED RE-SAVE DIFFERS ({} kind, {} -> {} bytes, first difference at {at})", d.content.kind(), bytes.len(), out.len()));
        }
        let again = decode_with(&out, opts);
        if !same_layers(&again.layers, &d.layers) || !verified(&again.content, &d.content) {
            return Some(format!("RE-SAVE READS BACK DIFFERENT ({} -> {})", d.content.kind(), again.content.kind()));
        }
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| draw(&d.content))) {
            return Some(format!("PANIC drawing the game screen: {}", panic_text(&*e)));
        }
        None
    }));
    match r {
        Ok(found) => found,
        Err(e) => Some(format!("PANIC opening: {}", panic_text(&*e))),
    }
}

/// One case's checks: what went wrong, if anything.
pub(crate) type Check = fn(&[u8], &Options, bool) -> Option<String>;

/// Runs `check` on a worker thread that lives across cases (the screen's fonts load once), so a
/// reader that never returns is reported instead of hanging the run; a hung worker is left behind
/// and a new one started.
pub(crate) struct Worker {
    run: Check,
    jobs: mpsc::Sender<(Vec<u8>, Options, bool)>,
    done: mpsc::Receiver<(Option<String>, usize)>,
}

impl Worker {
    pub(crate) fn new() -> Worker {
        Worker::with(check)
    }

    /// A worker that runs `run` on each case instead of `check`.
    pub(crate) fn with(run: Check) -> Worker {
        let (jobs, rx) = mpsc::channel::<(Vec<u8>, Options, bool)>();
        let (tx, done) = mpsc::channel();
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || {
                for (bytes, opts, exact) in rx {
                    if tx.send(crate::alloc_count::peak(|| run(&bytes, &opts, exact))).is_err() {
                        break;
                    }
                }
            })
            .expect("thread");
        Worker { run, jobs, done }
    }

    /// What went wrong, if anything, and the most memory the case held at once.
    pub(crate) fn check(&mut self, bytes: Vec<u8>, opts: Options, exact: bool) -> (Option<String>, usize) {
        let t0 = Instant::now();
        if self.jobs.send((bytes, opts, exact)).is_err() {
            *self = Worker::with(self.run);
            return (Some("WORKER LOST".into()), 0);
        }
        match self.done.recv_timeout(Duration::from_secs(10)) {
            Ok((found, peak)) => (found.or_else(|| (t0.elapsed() > Duration::from_secs(5)).then(|| format!("SLOW: {:.1}s", t0.elapsed().as_secs_f32()))), peak),
            Err(_) => {
                *self = Worker::with(self.run);
                (Some("HANG: still running after 10s".into()), 0)
            }
        }
    }
}

#[test]
#[ignore]
fn mutation_fuzz() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).expect("the list of files");
    let secs: u64 = std::env::var("SAVE_EDITOR_FUZZ_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let seed: u64 = std::env::var("SAVE_EDITOR_FUZZ_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x5EED_F00D);
    let keep = std::env::var_os("SAVE_EDITOR_FUZZ_OUT").map(PathBuf::from);
    let mut problems = 0;
    let mut worker = Worker::new();
    // Panics in the readers are caught and reported; their default messages would flood the run.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let Ok(raw) = std::fs::read(path) else { continue };
        let opts = Options::for_path(Path::new(path));
        let size = raw.len();
        // Byte-for-byte re-saves are only expected of readers that keep the untouched file exact.
        let from = Seed::new(raw, &opts);
        OPENED.store(0, Relaxed);
        let mut rng = Rng(seed ^ size as u64 ^ 0x9E37_79B9_7F4A_7C15);
        let (t0, mut cases, mut kinds, mut base_peak) = (Instant::now(), 0u64, std::collections::BTreeMap::<String, u64>::new(), 0usize);
        // Case 1 is the file itself (a kept failing copy, given again, shows whether it is fixed).
        while cases == 0 || t0.elapsed() < Duration::from_secs(secs) {
            let (c, exact, broke) = match from.case(cases, &mut rng) {
                Ok((c, exact)) => (c, exact, None),
                Err(e) => (from.raw.clone(), false, Some(e)),
            };
            cases += 1;
            let (found, peak) = if broke.is_some() { (broke, 0) } else { worker.check(c.clone(), opts.clone(), exact) };
            // A damaged size field must not make a reader ask for far more memory than the file
            // itself needs (a big save legitimately takes a lot).
            if cases == 1 {
                base_peak = peak;
            }
            let found = found.or_else(|| (peak > (1 << 30).max(base_peak.saturating_mul(4))).then(|| format!("HUGE MEMORY ({} MB, the file itself {} MB)", peak >> 20, base_peak >> 20)));
            if let Some(f) = found {
                // One line per kind of failure (the text before any detail in brackets).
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
        println!("{cases:>7} cases, {} opened, {} problem kinds, exact={:?}  {path}", OPENED.load(Relaxed), kinds.len(), from.exact);
    }
    std::panic::set_hook(hook);
    println!("\nPROBLEM KINDS: {problems}");
}
