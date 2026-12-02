//! Tests only: counts the bytes the current thread has allocated, so a test can hold a reader
//! to a memory bound. Other threads (other tests) are not counted.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

#[global_allocator]
static ALLOC: Counting = Counting;

thread_local! {
    /// (counting, bytes held now, most held at once), since `peak` started.
    static COUNT: Cell<(bool, isize, isize)> = const { Cell::new((false, 0, 0)) };
}

fn add(n: isize) {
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
