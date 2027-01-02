//! Game controllers: reading them, and the notes the widgets leave for moving around with one
//! (see `app/pad.rs` for what the buttons do).
//!
//! The controllers are read on a thread of their own that wakes the window when something is
//! pressed, so a computer without one does no extra work. Linux is read straight from the
//! kernel's event devices, which also covers the controller Steam makes up on a Steam Deck.
//! Windows and macOS go through gilrs. The Android and browser versions don't have this.

#![cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]

use eframe::egui;
use std::cell::{Cell, RefCell};

/// The face buttons by what they do: on a Nintendo controller A is on the right and B at the
/// bottom, on every other one it is the other way round.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    A,
    B,
    X,
    Y,
    L1,
    R1,
    Start,
    Up,
    Down,
    Left,
    Right,
}

pub const BUTTONS: usize = 11;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    /// The left stick, -1 (left, up) to 1.
    X,
    Y,
    /// The right stick, up and down.
    Scroll,
    /// The triggers, 0 to 1.
    L2,
    R2,
}

pub const AXES: usize = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Button(Button, bool),
    Axis(Axis, f32),
    /// The controller was unplugged or ran out of power.
    Gone,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    /// Which controller.
    pub pad: u32,
    /// A PlayStation controller, whose face buttons have shapes instead of letters.
    pub shapes: bool,
    pub what: What,
    pub at: std::time::Instant,
}

const SONY: u16 = 0x054c;
const NINTENDO: u16 = 0x057e;

/// Starts reading controllers, waking `ctx` whenever one is used.
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn listen(ctx: &egui::Context) -> std::sync::mpsc::Receiver<Event> {
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    // Without the thread there is simply no controller.
    let _ = std::thread::Builder::new().name("gamepad".into()).spawn(move || {
        read::run(&mut |pad, shapes, what| {
            let sent = tx.send(Event { pad, shapes, what, at: std::time::Instant::now() }).is_ok();
            if sent {
                ctx.request_repaint();
            }
            sent
        });
    });
    rx
}

/// A stick's position with the slack around its middle taken out, in steps coarse enough that a
/// resting or trembling stick says nothing new.
fn settle(v: f32) -> f32 {
    if !v.is_finite() || v.abs() < 0.25 {
        return 0.0;
    }
    (v.clamp(-1.0, 1.0) * 20.0).round() / 20.0
}

#[cfg(target_os = "linux")]
mod read {
    use super::{settle, Axis, Button, What, NINTENDO, SONY};
    use evdev::{AbsoluteAxisCode as Abs, Device, EventSummary, KeyCode};
    use std::collections::{HashMap, HashSet};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::MetadataExt;
    use std::path::PathBuf;

    /// How often new controllers are looked for.
    const LOOK_EVERY_MS: i32 = 3000;

    struct Pad {
        id: u32,
        dev: Device,
        path: PathBuf,
        vendor: u16,
        /// Z and RZ are the triggers. On controllers of the older kind they are the right stick.
        z_triggers: bool,
        ranges: HashMap<u16, (i32, i32)>,
        last: HashMap<u16, f32>,
    }

    /// Xbox drivers call the left button "north" and the top one "west".
    fn button(key: KeyCode, vendor: u16) -> Option<Button> {
        Some(match key {
            KeyCode::BTN_SOUTH if vendor == NINTENDO => Button::B,
            KeyCode::BTN_EAST if vendor == NINTENDO => Button::A,
            KeyCode::BTN_SOUTH => Button::A,
            KeyCode::BTN_EAST => Button::B,
            KeyCode::BTN_NORTH if vendor == SONY => Button::Y,
            KeyCode::BTN_WEST if vendor == SONY => Button::X,
            KeyCode::BTN_NORTH => Button::X,
            KeyCode::BTN_WEST => Button::Y,
            KeyCode::BTN_TL => Button::L1,
            KeyCode::BTN_TR => Button::R1,
            KeyCode::BTN_START => Button::Start,
            KeyCode::BTN_DPAD_UP => Button::Up,
            KeyCode::BTN_DPAD_DOWN => Button::Down,
            KeyCode::BTN_DPAD_LEFT => Button::Left,
            KeyCode::BTN_DPAD_RIGHT => Button::Right,
            _ => return None,
        })
    }

    fn open(path: &PathBuf, id: u32) -> std::io::Result<Option<Pad>> {
        let dev = Device::open(path)?;
        let is_pad = dev.supported_keys().is_some_and(|k| k.contains(KeyCode::BTN_SOUTH)) && dev.supported_absolute_axes().is_some_and(|a| a.contains(Abs::ABS_X) || a.contains(Abs::ABS_HAT0X));
        if !is_pad {
            return Ok(None);
        }
        dev.set_nonblocking(true)?;
        let ranges: HashMap<u16, (i32, i32)> = dev.get_absinfo()?.map(|(a, i)| (a.0, (i.minimum(), i.maximum()))).collect();
        let has = |a: Abs| ranges.contains_key(&a.0);
        let z_triggers = has(Abs::ABS_RX) && has(Abs::ABS_RY) && !has(Abs::ABS_GAS) && !has(Abs::ABS_BRAKE);
        let vendor = dev.input_id().vendor();
        Ok(Some(Pad { id, dev, path: path.clone(), vendor, z_triggers, ranges, last: HashMap::new() }))
    }

    /// What one change of an axis means. A d-pad that is an axis gives two buttons.
    fn axis(p: &mut Pad, code: Abs, value: i32, out: &mut Vec<What>) {
        let (lo, hi) = p.ranges.get(&code.0).copied().filter(|(lo, hi)| hi > lo).unwrap_or((-1, 1));
        let part = (value - lo) as f32 / (hi - lo) as f32;
        let centred = settle(part * 2.0 - 1.0);
        let (what, v) = match code {
            Abs::ABS_HAT0X | Abs::ABS_HAT0Y => {
                // With a wider range it is the Steam Deck's left trackpad.
                if hi > 1 {
                    return;
                }
                let (less, more) = if code == Abs::ABS_HAT0X { (Button::Left, Button::Right) } else { (Button::Up, Button::Down) };
                out.push(What::Button(less, value < 0));
                out.push(What::Button(more, value > 0));
                return;
            }
            Abs::ABS_X => (Axis::X, centred),
            Abs::ABS_Y => (Axis::Y, centred),
            Abs::ABS_RY => (Axis::Scroll, centred),
            Abs::ABS_RZ if !p.z_triggers => (Axis::Scroll, centred),
            Abs::ABS_Z if !p.z_triggers => return,
            Abs::ABS_Z | Abs::ABS_BRAKE | Abs::ABS_HAT2Y => (Axis::L2, settle(part)),
            Abs::ABS_RZ | Abs::ABS_GAS | Abs::ABS_HAT2X => (Axis::R2, settle(part)),
            _ => return,
        };
        if p.last.insert(code.0, v) != Some(v) {
            out.push(What::Axis(what, v));
        }
    }

    pub fn run(send: &mut dyn FnMut(u32, bool, What) -> bool) {
        let mut pads: Vec<Pad> = vec![];
        // Devices already found to be something else, by inode: a name is used again after unplugging.
        let mut others: HashSet<u64> = HashSet::new();
        let mut next_id = 0;
        loop {
            let mut there = HashSet::new();
            for e in std::fs::read_dir("/dev/input").into_iter().flatten().flatten() {
                let path = e.path();
                if !e.file_name().to_string_lossy().starts_with("event") {
                    continue;
                }
                let Ok(ino) = e.metadata().map(|m| m.ino()) else { continue };
                there.insert(ino);
                if others.contains(&ino) || pads.iter().any(|p| p.path == path) {
                    continue;
                }
                match open(&path, next_id) {
                    Ok(Some(p)) => {
                        pads.push(p);
                        next_id += 1;
                    }
                    Ok(None) => {
                        others.insert(ino);
                    }
                    // Not readable, or not yet: a controller just plugged in gets its
                    // permissions a moment later.
                    Err(_) => {}
                }
            }
            others.retain(|i| there.contains(i));

            let started = std::time::Instant::now();
            loop {
                let left = LOOK_EVERY_MS - started.elapsed().as_millis().min(LOOK_EVERY_MS as u128) as i32;
                if left <= 0 {
                    break;
                }
                if pads.is_empty() {
                    std::thread::sleep(std::time::Duration::from_millis(left as u64));
                    break;
                }
                let mut fds: Vec<libc::pollfd> = pads.iter().map(|p| libc::pollfd { fd: p.dev.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
                // SAFETY: `fds` is a valid array of its own length for the whole call, and the
                // devices it names stay open in `pads`.
                let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, left) };
                if n <= 0 {
                    break;
                }
                let mut gone = vec![];
                for (i, p) in pads.iter_mut().enumerate() {
                    if fds[i].revents == 0 {
                        continue;
                    }
                    let events: Vec<EventSummary> = match p.dev.fetch_events() {
                        Ok(ev) => ev.map(|e| e.destructure()).collect(),
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => vec![],
                        Err(_) => {
                            gone.push(i);
                            continue;
                        }
                    };
                    let axes = p.z_triggers || [Abs::ABS_GAS, Abs::ABS_BRAKE, Abs::ABS_HAT2Y].iter().any(|a| p.ranges.contains_key(&a.0));
                    let mut out = vec![];
                    for e in events {
                        match e {
                            // 2 is the kernel repeating a held key.
                            EventSummary::Key(_, key, v @ (0 | 1)) => {
                                // Controllers whose triggers are also a stick axis report them there.
                                match key {
                                    KeyCode::BTN_TL2 if !axes => out.push(What::Axis(Axis::L2, v as f32)),
                                    KeyCode::BTN_TR2 if !axes => out.push(What::Axis(Axis::R2, v as f32)),
                                    _ => out.extend(button(key, p.vendor).map(|b| What::Button(b, v == 1))),
                                }
                            }
                            EventSummary::AbsoluteAxis(_, code, v) => axis(p, code, v, &mut out),
                            _ => {}
                        }
                    }
                    for w in out {
                        if !send(p.id, p.vendor == SONY, w) {
                            return;
                        }
                    }
                }
                for i in gone.into_iter().rev() {
                    let p = pads.remove(i);
                    if !send(p.id, false, What::Gone) {
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod read {
    use super::{settle, Axis, Button, What, NINTENDO, SONY};
    use gilrs::{Axis as GAxis, Button as GButton, EventType};

    fn button(b: GButton, vendor: u16) -> Option<Button> {
        let nintendo = vendor == NINTENDO;
        Some(match b {
            GButton::South => if nintendo { Button::B } else { Button::A },
            GButton::East => if nintendo { Button::A } else { Button::B },
            GButton::West => if nintendo { Button::Y } else { Button::X },
            GButton::North => if nintendo { Button::X } else { Button::Y },
            GButton::LeftTrigger => Button::L1,
            GButton::RightTrigger => Button::R1,
            GButton::Start => Button::Start,
            GButton::DPadUp => Button::Up,
            GButton::DPadDown => Button::Down,
            GButton::DPadLeft => Button::Left,
            GButton::DPadRight => Button::Right,
            _ => return None,
        })
    }

    /// Whether a controller is connected. On Windows gilrs asks for news a hundred times a second
    /// from the moment it starts, so it is only started once there is one.
    #[cfg(windows)]
    fn any_pad() -> bool {
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Device {
            handle: isize,
            kind: u32,
        }
        #[repr(C)]
        #[derive(Default)]
        struct Info {
            size: u32,
            kind: u32,
            vendor: u32,
            product: u32,
            version: u32,
            usage_page: u16,
            usage: u16,
            /// Keyboards have more to say.
            rest: [u32; 2],
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetRawInputDeviceList(list: *mut Device, count: *mut u32, size: u32) -> u32;
            fn GetRawInputDeviceInfoW(device: isize, command: u32, data: *mut Info, size: *mut u32) -> u32;
        }
        const DEVICE_INFO: u32 = 0x2000_000b;
        const HID: u32 = 2;
        let mut list = [Device { handle: 0, kind: 0 }; 128];
        let mut count = list.len() as u32;
        // SAFETY: `list` has room for `count` entries of the size given.
        let n = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size_of::<Device>() as u32) };
        if n == u32::MAX {
            // More devices than that, or no answer: let gilrs look for itself.
            return true;
        }
        list.iter().take(n as usize).filter(|d| d.kind == HID).any(|d| {
            let mut size = size_of::<Info>() as u32;
            let mut info = Info { size, ..Info::default() };
            // SAFETY: `info` is as long as `size` says, which is the length this call asks for.
            let ok = unsafe { GetRawInputDeviceInfoW(d.handle, DEVICE_INFO, &mut info, &mut size) };
            // Generic desktop: joystick or gamepad.
            ok != u32::MAX && ok > 0 && info.usage_page == 1 && matches!(info.usage, 4 | 5)
        })
    }

    pub fn run(send: &mut dyn FnMut(u32, bool, What) -> bool) {
        #[cfg(windows)]
        while !any_pad() {
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        let Ok(mut pads) = gilrs::GilrsBuilder::new().with_force_feedback(false).build() else { return };
        let mut last = std::collections::HashMap::new();
        loop {
            let Some(e) = pads.next_event_blocking(None) else {
                std::thread::sleep(std::time::Duration::from_secs(1));
                continue;
            };
            let vendor = pads.gamepad(e.id).vendor_id().unwrap_or(0);
            let id = usize::from(e.id) as u32;
            let what = match e.event {
                EventType::ButtonPressed(b, _) => button(b, vendor).map(|b| What::Button(b, true)),
                EventType::ButtonReleased(b, _) => button(b, vendor).map(|b| What::Button(b, false)),
                EventType::ButtonChanged(GButton::LeftTrigger2, v, _) => Some(What::Axis(Axis::L2, settle(v))),
                EventType::ButtonChanged(GButton::RightTrigger2, v, _) => Some(What::Axis(Axis::R2, settle(v))),
                EventType::AxisChanged(GAxis::LeftStickX, v, _) => Some(What::Axis(Axis::X, settle(v))),
                // Up is positive here.
                EventType::AxisChanged(GAxis::LeftStickY, v, _) => Some(What::Axis(Axis::Y, settle(-v))),
                EventType::AxisChanged(GAxis::RightStickY, v, _) => Some(What::Axis(Axis::Scroll, settle(-v))),
                EventType::Disconnected => Some(What::Gone),
                _ => None,
            };
            let Some(what) = what else { continue };
            if what == What::Gone {
                last.retain(|(pad, _), _| *pad != id);
            }
            if let What::Axis(a, v) = what {
                if last.insert((id, a as usize), v) == Some(v) {
                    continue;
                }
            }
            if !send(id, vendor == SONY, what) {
                return;
            }
        }
    }
}

/// Other systems (the BSDs) have no controller support.
#[cfg(not(any(target_os = "linux", windows, target_os = "macos", target_os = "android", target_arch = "wasm32")))]
mod read {
    pub fn run(_: &mut dyn FnMut(u32, bool, super::What) -> bool) {}
}

/// What the d-pad and A do on a control, where that isn't moving on and pressing it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Left and right step its number.
    Number,
    /// Left and right move it.
    Slider,
    /// A takes hold of it, and the d-pad then moves what it shows until B lets go.
    Map,
    /// Left out: another control does the same.
    Skip,
}

/// A scroll area as it was last drawn.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub layer: egui::LayerId,
    pub rect: egui::Rect,
    /// How far it can still scroll towards its start and its end.
    pub before: egui::Vec2,
    pub after: egui::Vec2,
}

#[derive(Default)]
pub struct Notes {
    pub kinds: std::collections::HashMap<egui::Id, Kind>,
    pub areas: Vec<Area>,
}

thread_local! {
    static WANTED: Cell<bool> = const { Cell::new(false) };
    static NOTES: RefCell<Notes> = RefCell::default();
}

/// Turns the notes on (a controller is in use) or off, and takes those of the last frame.
pub fn take_notes(wanted: bool) -> Notes {
    WANTED.set(wanted);
    NOTES.take()
}

/// Tells the controller what kind of control `id` is. Called each frame it is drawn.
pub fn mark(id: egui::Id, kind: Kind) {
    if WANTED.get() {
        NOTES.with_borrow_mut(|n| n.kinds.insert(id, kind));
    }
}

/// Tells the controller about a scroll area that was just drawn.
pub fn mark_area<R>(ui: &egui::Ui, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    if WANTED.get() {
        let (content, inner, offset) = (out.content_size, out.inner_rect, out.state.offset);
        let after = (content - inner.size() - offset).max(egui::Vec2::ZERO);
        NOTES.with_borrow_mut(|n| n.areas.push(Area { layer: ui.layer_id(), rect: inner, before: offset.max(egui::Vec2::ZERO), after }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_stick_reads_as_nothing() {
        for v in [0.0, 0.1, -0.2, f32::NAN] {
            assert_eq!(settle(v), 0.0);
        }
        assert_eq!((settle(1.3), settle(-1.0), settle(0.52)), (1.0, -1.0, 0.5));
    }
}
