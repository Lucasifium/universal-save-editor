//! How much memory this computer has free, so that a very big save is opened as a tree only
//! when the tree fits. The tree of a save costs many times the file's size.

/// Memory the machine can give out now, in bytes, or `None` where it can't be asked.
pub fn available() -> Option<u64> {
    imp::available()
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod imp {
    pub fn available() -> Option<u64> {
        let s = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb = s.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()?;
        Some(kb * 1024)
    }
}

#[cfg(windows)]
mod imp {
    #[repr(C)]
    struct MemoryStatus {
        length: u32,
        load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page: u64,
        avail_page: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(s: *mut MemoryStatus) -> i32;
    }
    pub fn available() -> Option<u64> {
        let mut s = MemoryStatus { length: std::mem::size_of::<MemoryStatus>() as u32, load: 0, total_phys: 0, avail_phys: 0, total_page: 0, avail_page: 0, total_virtual: 0, avail_virtual: 0, avail_extended: 0 };
        // Physical memory still free, and no more than the address space a 32-bit build has.
        (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then(|| s.avail_phys.min(s.avail_virtual))
    }
}

#[cfg(target_os = "macos")]
mod imp {
    extern "C" {
        fn sysctlbyname(name: *const std::ffi::c_char, old: *mut std::ffi::c_void, oldlen: *mut usize, new: *mut std::ffi::c_void, newlen: usize) -> i32;
    }
    /// macOS has no cheap "available" figure: half of the installed memory is assumed free.
    pub fn available() -> Option<u64> {
        let mut total = 0u64;
        let mut len = std::mem::size_of::<u64>();
        let ok = unsafe { sysctlbyname(c"hw.memsize".as_ptr(), (&mut total as *mut u64).cast(), &mut len, std::ptr::null_mut(), 0) } == 0;
        ok.then_some(total / 2)
    }
}

/// The browser gives a page at most 4 GB, and running out of it ends the program there and then.
/// Nothing tells how much is left, so what the program holds is counted as it is handed out.
#[cfg(target_arch = "wasm32")]
mod imp {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// Less than the 4 GB: a list that grows needs room for its old and its new copy, and freed
    /// memory comes back in pieces.
    const USABLE: u64 = 3 << 30;

    static HELD: AtomicUsize = AtomicUsize::new(0);

    struct Counted;

    #[global_allocator]
    static ALLOC: Counted = Counted;

    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            let p = System.alloc(l);
            if !p.is_null() {
                HELD.fetch_add(l.size(), Relaxed);
            }
            p
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            let p = System.alloc_zeroed(l);
            if !p.is_null() {
                HELD.fetch_add(l.size(), Relaxed);
            }
            p
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            System.dealloc(p, l);
            HELD.fetch_sub(l.size(), Relaxed);
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
            let q = System.realloc(p, l, size);
            if !q.is_null() {
                HELD.fetch_add(size, Relaxed);
                HELD.fetch_sub(l.size(), Relaxed);
            }
            q
        }
    }

    pub fn available() -> Option<u64> {
        Some(USABLE.saturating_sub(HELD.load(Relaxed) as u64))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android", windows, target_os = "macos", target_arch = "wasm32")))]
mod imp {
    pub fn available() -> Option<u64> {
        None
    }
}

/// What a tree may cost: most of the free memory, leaving room for the window and the rest.
/// Where the free memory can't be told, a fixed ceiling.
fn tree_budget() -> u64 {
    const FALLBACK: u64 = 5 << 30;
    match available() {
        Some(a) => a / 10 * 6,
        None => FALLBACK,
    }
}

/// What one value costs with its path, its row in the Values list, its place in the file, and
/// the second tree the first edit makes to show what changed: measured on real XML, SQLite and
/// Unreal saves (`stress::measure_samples`). What the budget leaves free holds the third tree
/// that checks a save after it is written.
pub const BYTES_PER_VALUE: u64 = 750;

/// However little memory is free, a tree of this many values is worth trying.
const ALWAYS: u64 = 1 << 18;

/// How many values a tree may hold: what the free memory lets it, or what `with_most_values`
/// says.
pub fn most_values() -> u64 {
    MOST.with(|c| c.get()).unwrap_or_else(|| (tree_budget() / BYTES_PER_VALUE).max(ALWAYS))
}

/// Does a text of `len` bytes that holds `values` values fit as a tree? When it doesn't, the
/// reader gives up on it and the window says why.
pub fn text_fits(len: usize, values: impl FnOnce() -> u64) -> bool {
    let most = most_values();
    // Every value takes at least a byte.
    if len as u64 <= most || values() <= most {
        return true;
    }
    crate::progress::note_too_big(len);
    false
}

thread_local! {
    static MOST: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with room for trees of `most` values, whatever memory is free.
pub fn with_most_values<T>(most: u64, f: impl FnOnce() -> T) -> T {
    /// Puts the earlier number back, also when `f` panics on a damaged file.
    struct Back(Option<u64>);
    impl Drop for Back {
        fn drop(&mut self) {
            MOST.with(|c| c.set(self.0));
        }
    }
    let _back = Back(MOST.with(|c| c.replace(Some(most))));
    f()
}
