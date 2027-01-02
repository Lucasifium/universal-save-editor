//! Tests only: counts the bytes the current thread has allocated, so a test can hold a reader
//! to a memory bound. Other threads (other tests) are not counted.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering::Relaxed};

/// Process-wide figures for the stress test: bytes held now, the most held since the last
/// reset, and a limit (0 = none) past which the process reports the running case and exits.
static NOW: AtomicIsize = AtomicIsize::new(0);
static TOP: AtomicIsize = AtomicIsize::new(0);
static LIMIT: AtomicUsize = AtomicUsize::new(0);
/// Off until a stress test asks: the shared counters slow every thread's allocations.
static TRACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static CASE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Starts a new process-wide peak measurement from what is held now; returns that baseline.
pub fn global_reset(limit: usize) -> usize {
    TRACK.store(true, Relaxed);
    // Frees of what was allocated before counting began can leave the figure below zero.
    if NOW.load(Relaxed) < 0 {
        NOW.store(0, Relaxed);
    }
    let now = NOW.load(Relaxed);
    TOP.store(now, Relaxed);
    LIMIT.store(if limit == 0 { 0 } else { (now.max(0) as usize).saturating_add(limit) }, Relaxed);
    now.max(0) as usize
}

/// The most bytes held at once since `global_reset`, above the baseline it returned.
pub fn global_peak(baseline: usize) -> usize {
    (TOP.load(Relaxed) - baseline as isize).max(0) as usize
}

/// The bytes held now, above the baseline `global_reset` returned.
pub fn global_held(baseline: usize) -> usize {
    (NOW.load(Relaxed) - baseline as isize).max(0) as usize
}

fn global_add(n: isize) {
    if !TRACK.load(Relaxed) {
        return;
    }
    let now = NOW.fetch_add(n, Relaxed) + n;
    if n > 0 {
        TOP.fetch_max(now, Relaxed);
        let lim = LIMIT.load(Relaxed);
        if lim != 0 && now > 0 && now as usize > lim {
            LIMIT.store(0, Relaxed);
            let case = CASE.lock().map(|c| c.clone()).unwrap_or_default();
            eprintln!("MEMORY LIMIT hit ({} MB held) in case: {case}", now >> 20);
            std::process::exit(3);
        }
    }
}

struct Counting;

#[global_allocator]
static ALLOC: Counting = Counting;

thread_local! {
    /// (counting, bytes held now, most held at once), since `peak` started.
    static COUNT: Cell<(bool, isize, isize)> = const { Cell::new((false, 0, 0)) };
}

fn add(n: isize) {
    global_add(n);
    let _ = COUNT.try_with(|c| {
        let (on, now, top) = c.get();
        if on {
            c.set((on, now + n, top.max(now + n)));
        }
    });
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        add(l.size() as isize);
        System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        add(l.size() as isize);
        System.alloc_zeroed(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        add(-(l.size() as isize));
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        add(new as isize - l.size() as isize);
        System.realloc(p, l, new)
    }
}

/// Runs `f` and returns its result with the most bytes this thread held at once above what it
/// held when `f` started (what `f` frees of older data counts against it).
pub fn peak<T>(f: impl FnOnce() -> T) -> (T, usize) {
    COUNT.with(|c| c.set((true, 0, 0)));
    let r = f();
    let (_, _, top) = COUNT.with(|c| c.replace((false, 0, 0)));
    (r, top.max(0) as usize)
}
