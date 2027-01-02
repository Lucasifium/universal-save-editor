//! Stress test over sample saves (ignored by default). Every file gets many damaged copies:
//! size and count fields overwritten with huge, zero and boundary values (in the file and,
//! for packed formats, inside the unpacked data), plus cut-off copies. Each copy is opened
//! and saved again under a memory limit and a time limit; a panic, a hang or memory far
//! beyond the input is reported.
//!
//!     SAVE_EDITOR_SCAN=list.txt STRESS_ITERS=2000 \
//!       cargo test --profile tests stress_sizes -- --ignored --nocapture --test-threads=1
//!
//! Settings (environment): STRESS_ITERS copies per file (default 300), STRESS_MEM_MB hard
//! limit above the input for one copy (default 2048; the process reports the copy and exits
//! with status 3), STRESS_SECS hard time limit per copy (default 20; exit status 4),
//! STRESS_START first copy number to run (to resume after an exit), STRESS_SLOW_SECS and
//! STRESS_RATIO what is reported as slow or as too much memory (defaults 2 s and 8 times the
//! input plus 64 MB), STRESS_ONLY=<text> keeps only the files whose path contains it,
//! STRESS_DUMP=<copy number> writes that copy to ./stress-case.bin.

use crate::formats::{decode_with, encode, Content, Options};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

struct Noise(u64);

impl Noise {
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

fn env_num(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Overwrites a 2, 4 or 8 byte field somewhere with a value that breaks size arithmetic.
fn size_field(bytes: &[u8], n: &mut Noise) -> (Vec<u8>, String) {
    let mut c = bytes.to_vec();
    if c.len() < 8 {
        return (c, "tiny".into());
    }
    let len = c.len() as u64;
    let width = [2usize, 4, 4, 4, 8, 8][n.below(6)];
    let pos = match n.below(3) {
        0 => n.below(c.len().min(128)),
        1 => n.below(c.len().min(4096)),
        _ => n.below(c.len()),
    };
    let pos = pos.min(c.len() - width);
    let vals: [u64; 16] = [0, 1, len, len * 2, len + 1, len.wrapping_sub(1), 0xFFFF, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 0xFFFF_FFFE, 1 << 24, 1 << 28, 1 << 32, 1 << 40, u64::MAX];
    let v = vals[n.below(vals.len())];
    let big = n.below(4) == 0;
    let field = if big { v.to_be_bytes()[8 - width..].to_vec() } else { v.to_le_bytes()[..width].to_vec() };
    c[pos..pos + width].copy_from_slice(&field);
    (c, format!("{width}-byte {} field at {pos} = {v:#x}", if big { "big-endian" } else { "little-endian" }))
}

enum Base {
    Raw(Vec<u8>),
    /// The unpacked data of a packed file, with the layers that pack it again.
    Inner(Vec<u8>, Vec<crate::formats::Layer>),
}

fn run_case(bytes: &[u8], opts: &Options) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| {
        let d = decode_with(bytes, opts);
        let _ = encode(&d.layers, &d.content);
    }))
    .map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
}

#[test]
#[ignore]
fn stress_sizes() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    let iters = env_num("STRESS_ITERS", 300) as usize;
    let mem = env_num("STRESS_MEM_MB", 2048) as usize * (1 << 20);
    let secs = env_num("STRESS_SECS", 20);
    let slow = env_num("STRESS_SLOW_SECS", 2) as f32;
    let ratio = env_num("STRESS_RATIO", 8) as usize;
    let start = env_num("STRESS_START", 0);
    let dump = std::env::var("STRESS_DUMP").ok().and_then(|v| v.parse::<u64>().ok());
    let only = std::env::var("STRESS_ONLY").ok();
    std::panic::set_hook(Box::new(|_| {}));
    // Hang watchdog: the deadline of the copy being run.
    static DEADLINE: AtomicU64 = AtomicU64::new(0);
    let t0 = Instant::now();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(200));
        let d = DEADLINE.load(Relaxed);
        if d != 0 && t0.elapsed().as_millis() as u64 > d {
            let case = crate::alloc_count::CASE.lock().map(|c| c.clone()).unwrap_or_default();
            println!("HANG over {secs}s in case: {case}");
            eprintln!("HANG over {secs}s in case: {case}");
            std::process::exit(4);
        }
    });
    let mut case_no: u64 = 0;
    let mut problems = 0;
    let mut worst: Vec<(f32, usize, String)> = vec![];
    for path in list.lines().map(|l| l.trim().trim_start_matches('\u{feff}')).filter(|l| !l.is_empty()) {
        if only.as_ref().is_some_and(|o| !path.contains(o.as_str())) {
            continue;
        }
        let Ok(raw) = std::fs::read(path) else { continue };
        if raw.len() > 60 << 20 {
            continue;
        }
        let opts = Options::for_path(std::path::Path::new(path));
        let mut bases = vec![Base::Raw(raw.clone())];
        if let Ok(d) = catch_unwind(AssertUnwindSafe(|| decode_with(&raw, &opts))) {
            if !d.layers.is_empty() {
                if let Ok(inner) = d.content.to_bytes() {
                    bases.push(Base::Inner(inner, d.layers));
                }
            }
        }
        let n_iters = if raw.len() > (8 << 20) { (iters / 10).max(5) } else { iters };
        let mut noise = Noise(path.bytes().fold(raw.len() as u64 ^ 0x9E37_79B9_7F4A_7C15, |h, b| h.rotate_left(5) ^ b as u64) | 1);
        let mut file_worst = (0f32, 0usize);
        for _ in 0..n_iters {
            let which = noise.below(bases.len());
            // The noise is used up here whether or not the copy is built, so numbering is stable.
            let plan = match &bases[which] {
                Base::Raw(b) => {
                    if noise.below(10) == 0 {
                        let cut = noise.below(b.len() + 1);
                        (None, format!("cut to {cut}"), cut)
                    } else {
                        let (m, w) = size_field(b, &mut noise);
                        (Some(m), w, 0)
                    }
                }
                Base::Inner(inner, _) => {
                    let (m, w) = size_field(inner, &mut noise);
                    (Some(m), format!("unpacked data: {w}"), 0)
                }
            };
            case_no += 1;
            if case_no < start {
                continue;
            }
            let (bytes, what) = match (&bases[which], plan) {
                (Base::Raw(b), (None, w, cut)) => (b[..cut].to_vec(), w),
                (Base::Raw(_), (Some(m), w, _)) => (m, w),
                (Base::Inner(_, layers), (Some(m), w, _)) => match encode(layers, &Content::Binary(m)) {
                    Ok(b) => (b, w),
                    Err(_) => continue,
                },
                _ => continue,
            };
            if dump == Some(case_no) {
                std::fs::write("stress-case.bin", &bytes).unwrap();
                println!("copy {case_no} written to stress-case.bin ({what}, {path})");
                return;
            }
            let label = format!("#{case_no} {path} ({} bytes): {what}", bytes.len());
            *crate::alloc_count::CASE.lock().unwrap() = label.clone();
            DEADLINE.store(t0.elapsed().as_millis() as u64 + secs * 1000, Relaxed);
            let base = crate::alloc_count::global_reset(mem);
            let t = Instant::now();
            let r = run_case(&bytes, &opts);
            let took = t.elapsed().as_secs_f32();
            let peak = crate::alloc_count::global_peak(base);
            DEADLINE.store(0, Relaxed);
            if let Err(e) = r {
                println!("PANIC {label}: {e}");
                problems += 1;
            }
            if took > slow {
                println!("SLOW {took:.1}s {label}");
                problems += 1;
            }
            if peak > ratio * bytes.len() + (64 << 20) {
                println!("MEMORY {} MB for {} bytes {label}", peak >> 20, bytes.len());
                problems += 1;
            }
            file_worst.0 = file_worst.0.max(took);
            file_worst.1 = file_worst.1.max(peak);
        }
        worst.push((file_worst.0, file_worst.1, path.to_string()));
        use std::io::Write;
        let _ = std::io::stdout().flush();
    }
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("\nworst copy per file (slowest first):");
    for (s, p, f) in worst.iter().take(15) {
        println!("  {s:.2}s  {} MB  {f}", p >> 20);
    }
    println!("\nCOPIES: {case_no}  PROBLEMS: {problems}");
}

/// Time and memory of what the window does with each file as it is (the list in
/// SAVE_EDITOR_SCAN), one line per file: opening it (decoding, the copy "modified" compares
/// with, the Values list), the first edit, and saving. `held` is what stays allocated while the
/// file is open.
#[test]
#[ignore]
fn measure_samples() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).unwrap();
    let min = env_num("MEASURE_MIN_KB", 256) as usize * 1024;
    let names = crate::names::Names::default();
    for path in list.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        let Ok(raw) = std::fs::read(path) else { continue };
        if raw.len() < min {
            continue;
        }
        let opts = Options::for_path(std::path::Path::new(path));
        let base = crate::alloc_count::global_reset(0);
        let since = |t: Instant| t.elapsed().as_secs_f32();
        let mb = |n: usize| n >> 20;
        let r = catch_unwind(AssertUnwindSafe(|| {
            let t = Instant::now();
            let mut d = decode_with(&raw, &opts);
            let decode_s = since(t);
            let decode_peak = crate::alloc_count::global_peak(base);
            let t = Instant::now();
            let baseline = d.content.clone();
            let model = match &d.content {
                Content::Json { value, .. } => crate::values_view::build(value, &names, None),
                Content::Tree(t) => crate::values_view::build(&t.view, &names, Some(&t.editable)),
                _ => Default::default(),
            };
            let list_s = since(t);
            let open_peak = crate::alloc_count::global_peak(base);
            let held = crate::alloc_count::global_held(base);
            let t = Instant::now();
            let mut edited = None;
            for i in (0..model.rows.len()).filter(|&i| model.rows[i].editable) {
                let ptr = model.ptr(i);
                let Content::Tree(doc) = &mut d.content else { break };
                let Some(new) = doc.view.pointer(&ptr).and_then(serde_json::Value::as_i64).map(|n| if n > 1 { n - 1 } else { n + 1 }) else { continue };
                if doc.set(&ptr, new.into()).is_ok() {
                    edited = Some(ptr);
                    break;
                }
            }
            let edit_s = since(t);
            let t = Instant::now();
            let out = encode(&d.layers, &d.content).map(|b| b.len()).unwrap_or(0);
            let save_s = since(t);
            let peak = crate::alloc_count::global_peak(base);
            println!(
                "size {:>6.1} MB  decode {decode_s:.2}s {} MB  list {list_s:.2}s ({} rows)  open peak {} MB  held {} MB  first edit {edit_s:.2}s  save {save_s:.2}s ({:.1} MB)  peak {} MB  {}  {path}",
                raw.len() as f64 / 1048576.0,
                mb(decode_peak),
                model.rows.len(),
                mb(open_peak),
                mb(held),
                out as f64 / 1048576.0,
                mb(peak),
                crate::formats::describe(&d.layers, &d.content),
            );
            drop((baseline, edited));
        }));
        if r.is_err() {
            println!("PANIC {path}");
        }
    }
}
