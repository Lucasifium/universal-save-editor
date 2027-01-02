//! How far the computer's clock is from UTC at a given moment, so times can be shown as the
//! player's own.

/// Seconds to add to `when` (seconds since 1970, UTC) to get local time, daylight saving as it
/// was then included. `None` when the system doesn't say.
pub fn offset(when: u64) -> Option<i64> {
    #[cfg(test)]
    let got = tests::OFFSET.get();
    #[cfg(not(test))]
    let got = system(when);
    let _ = when;
    got
}

#[cfg(unix)]
#[cfg_attr(test, allow(dead_code))]
fn system(when: u64) -> Option<i64> {
    let t = libc::time_t::try_from(when).ok()?;
    let mut tm = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: both pointers are valid for the call, and `localtime_r` fills `tm` when it
    // returns it.
    let tm = unsafe {
        if libc::localtime_r(&t, tm.as_mut_ptr()).is_null() {
            return None;
        }
        tm.assume_init()
    };
    Some(i64::from(tm.tm_gmtoff as i32))
}

#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
fn system(when: u64) -> Option<i64> {
    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn FileTimeToSystemTime(file: *const FileTime, system: *mut SystemTime) -> i32;
        fn SystemTimeToFileTime(system: *const SystemTime, file: *mut FileTime) -> i32;
        fn SystemTimeToTzSpecificLocalTime(zone: *const core::ffi::c_void, utc: *const SystemTime, local: *mut SystemTime) -> i32;
    }
    // A FILETIME counts 100 ns steps from 1601.
    const TO_1970: u64 = 11_644_473_600;
    let ticks = when.checked_add(TO_1970)?.checked_mul(10_000_000)?;
    let file = FileTime { low: ticks as u32, high: (ticks >> 32) as u32 };
    let (mut utc, mut local, mut back) = (SystemTime::default(), SystemTime::default(), FileTime::default());
    // SAFETY: every pointer is to a live value of the size the call expects; a null zone means
    // the computer's own.
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
            || SystemTimeToFileTime(&local, &mut back) == 0
        {
            return None;
        }
    }
    let there = (u64::from(back.high) << 32) | u64::from(back.low);
    Some((there / 10_000_000) as i64 - (ticks / 10_000_000) as i64)
}

#[cfg(target_arch = "wasm32")]
fn system(when: u64) -> Option<i64> {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(when as f64 * 1000.0));
    // Minutes behind UTC, so the sign is the other way round.
    let minutes = date.get_timezone_offset();
    minutes.is_finite().then(|| -(minutes * 60.0) as i64)
}

#[cfg(not(any(unix, windows, target_arch = "wasm32")))]
fn system(_: u64) -> Option<i64> {
    None
}

#[cfg(test)]
pub(crate) mod tests {
    thread_local! {
        /// What `offset` answers in tests: UTC unknown unless a test sets it.
        pub(crate) static OFFSET: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
    }

    #[test]
    #[cfg(any(unix, windows))]
    fn the_system_offset_is_within_a_day() {
        for when in [0, 1_700_000_000, 1_720_000_000] {
            let o = super::system(when).expect("the system knows its time zone");
            assert!(o.abs() <= 14 * 3600, "{o}");
        }
    }
}
