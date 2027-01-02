//! Using the window with a game controller.
//!
//! The d-pad and the left stick move the keyboard focus from control to control, A presses the
//! focused one, B goes back. On a number box the d-pad's left and right step the number, while
//! the stick still moves on. Everything goes through the same paths as the keyboard: a press is
//! an Enter, a step is an arrow key, and a save always shows its list of changes first.

use super::*;
use crate::gamepad::{self, Area, Axis, Button, Event, Kind, Notes, What, AXES, BUTTONS};
use egui::{Key, LayerId, Modifiers, Order, Pos2, Rect};
use std::sync::mpsc::Receiver;

/// How long a direction is held before it repeats, and how fast it then does.
const FIRST_REPEAT: f64 = 0.4;
const REPEAT: f64 = 0.09;
/// Presses older than this were made while a system dialog had the window waiting.
const STALE: std::time::Duration = std::time::Duration::from_secs(1);
/// Steam's desktop layout sends a key along with a button: two this close are one press.
const SAME_PRESS: f64 = 0.1;
/// Points a second at full tilt.
const SCROLL_SPEED: f32 = 1100.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

struct Held {
    dir: Dir,
    stick: bool,
    next: f64,
    repeats: u32,
    /// The number box or slider this press began stepping.
    steps: Option<egui::Id>,
}

/// A direction to act on this frame.
#[derive(Clone, Copy)]
struct Move {
    dir: Dir,
    stick: bool,
    repeats: u32,
}

#[derive(Default)]
struct State {
    down: [bool; BUTTONS],
    axes: [f32; AXES],
}

/// A control the focus can go to.
#[derive(Clone, Copy, Debug)]
struct Ctl {
    id: egui::Id,
    rect: Rect,
    /// `rect` cut to what can be seen of it. Turned inside out when nothing can.
    seen: Rect,
}

impl Ctl {
    fn visible(&self) -> bool {
        self.seen.is_positive()
    }
}

#[derive(Default)]
pub(super) struct Pad {
    events: Option<Receiver<Event>>,
    /// Pictures are also taken where no window ever gets the focus.
    unfocused: bool,
    pads: HashMap<u32, State>,
    down: [bool; BUTTONS],
    shapes: bool,
    in_use: bool,
    /// Where the mouse was when the controller took over, so a nudge doesn't count as using it.
    mouse: Option<Pos2>,
    pressed: Vec<Button>,
    held: Option<Held>,
    go: Option<Move>,
    /// A text box or a map has hold of the d-pad.
    typing: bool,
    /// Frames the box that is being opened for typing still has to show up.
    wait: u8,
    /// The control that gets the focus back next frame.
    back_to: Option<egui::Id>,
    /// The control that had the focus last in each window.
    last_in: HashMap<LayerId, egui::Id>,
    last_at: Option<(LayerId, Rect)>,
    /// The file and tab the focus was last in.
    place: (u64, usize),
    /// Frames left to scroll the focused control into view.
    follow: u8,
    wheel: egui::Vec2,
    /// The widgets leave notes from the frame after the first press on.
    noted: bool,
    /// The pointer stands where it was put to scroll.
    placed: bool,
    save_next: bool,
    view_step: isize,
    /// The Escape of this frame is for a menu, not for the dialog behind it.
    menu_escape: bool,
    /// What has the focus, for the legend.
    on: On,
    areas: Vec<Area>,
    /// When each button and each key that doubles it was last pressed.
    button_at: HashMap<u8, f64>,
    key_at: HashMap<Key, f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum On {
    /// Nothing that can be pressed.
    Nothing,
    #[default]
    Button,
    Number,
    Text,
    /// A text box with several lines.
    Lines,
    Slider,
    Map,
}

/// The key Steam's desktop layout sends for a button.
fn twin(b: Button) -> Option<Key> {
    Some(match b {
        Button::A => Key::Enter,
        Button::B => Key::Escape,
        Button::Up => Key::ArrowUp,
        Button::Down => Key::ArrowDown,
        Button::Left => Key::ArrowLeft,
        Button::Right => Key::ArrowRight,
        _ => return None,
    })
}

impl Pad {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Starts listening for controllers (a real launch; tests send their own presses).
    pub(super) fn listen(ctx: &egui::Context) -> Self {
        // Testing aid, for pictures of the window (see `self_shot`): "Down Down A" are pressed one
        // after the other instead of a real controller's buttons.
        if let (Some(_), Ok(presses)) = (std::env::var_os("SAVE_EDITOR_SHOT"), std::env::var("SAVE_EDITOR_SHOT_PAD")) {
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                use Button::*;
                std::thread::sleep(std::time::Duration::from_secs(2));
                for name in presses.split_whitespace() {
                    let Some(b) = [A, B, X, Y, L1, R1, Start, Up, Down, Left, Right].into_iter().find(|b| format!("{b:?}") == name) else { continue };
                    for on in [true, false] {
                        let _ = tx.send(Event { pad: 0, shapes: false, what: What::Button(b, on), at: std::time::Instant::now() });
                        ctx.request_repaint();
                        std::thread::sleep(std::time::Duration::from_millis(150));
                    }
                }
            });
            return Self { events: Some(rx), unfocused: true, ..Self::default() };
        }
        Self { events: Some(gamepad::listen(ctx)), ..Self::default() }
    }

    #[cfg(test)]
    pub(super) fn from(events: Receiver<Event>) -> Self {
        Self { events: Some(events), ..Self::default() }
    }

    pub(super) fn in_use(&self) -> bool {
        self.in_use
    }

    /// How much of the window's lower edge the legend takes.
    pub(super) fn legend_height(&self) -> f32 {
        if self.in_use { LEGEND_H } else { 0.0 }
    }

    /// Which way L1 or R1 asked to turn to another view, where a save has no sections.
    pub(super) fn take_view_step(&mut self) -> isize {
        std::mem::take(&mut self.view_step)
    }

    /// Whether the Escape of this frame was meant for a menu.
    pub(super) fn take_menu_escape(&mut self) -> bool {
        std::mem::take(&mut self.menu_escape)
    }

    /// Takes in what was pressed and released. A button counts as down while it is down on any
    /// controller: Steam shows a controller twice, as itself and as the one it makes up.
    fn read(&mut self, events: Vec<Event>, now: f64, focused: bool) {
        for e in events {
            let state = self.pads.entry(e.pad).or_default();
            match e.what {
                What::Button(b, on) => state.down[b as usize] = on,
                What::Axis(a, v) => state.axes[a as usize] = v,
                What::Gone => {
                    self.pads.remove(&e.pad);
                }
            }
            let was = self.down;
            for (i, d) in self.down.iter_mut().enumerate() {
                *d = self.pads.values().any(|p| p.down[i]);
            }
            if let What::Button(b, true) = e.what {
                self.shapes = e.shapes;
                let doubled = twin(b).and_then(|k| self.key_at.get(&k)).is_some_and(|t| now - t < SAME_PRESS);
                if focused && !was[b as usize] && e.at.elapsed() < STALE && !doubled {
                    self.pressed.push(b);
                    self.button_at.insert(b as u8, now);
                }
            }
        }
    }

    fn axis(&self, a: Axis) -> f32 {
        self.pads.values().map(|p| p.axes[a as usize]).fold(0.0, |m: f32, v| if v.abs() > m.abs() { v } else { m })
    }

    /// The direction held now, and whether it is the stick that holds it.
    fn direction(&self) -> Option<(Dir, bool)> {
        for (b, d) in [(Button::Up, Dir::Up), (Button::Down, Dir::Down), (Button::Left, Dir::Left), (Button::Right, Dir::Right)] {
            if self.down[b as usize] {
                return Some((d, false));
            }
        }
        let (x, y) = (self.axis(Axis::X), self.axis(Axis::Y));
        if x.abs().max(y.abs()) < 0.55 {
            return None;
        }
        Some((
            match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
                (true, true, _) => Dir::Right,
                (true, false, _) => Dir::Left,
                (false, _, true) => Dir::Down,
                (false, _, false) => Dir::Up,
            },
            true,
        ))
    }

    /// The smallest scroll area around the focus that can still go that way, or else the biggest.
    fn scrollable(&self, layer: LayerId, focus: Option<Pos2>, down: bool) -> Option<Area> {
        let room = |a: &&Area| a.layer == layer && a.rect.is_positive() && if down { a.after.y } else { a.before.y } > 0.5;
        let size = |a: &&Area| a.rect.area();
        let around = self.areas.iter().filter(room).filter(|a| focus.is_some_and(|p| a.rect.contains(p))).min_by(|a, b| size(a).total_cmp(&size(b)));
        around.or_else(|| self.areas.iter().filter(room).max_by(|a, b| size(a).total_cmp(&size(b)))).copied()
    }

    /// A place to put the pointer so that the wheel turns `area` and not a list inside it.
    fn spot(&self, area: &Area) -> Pos2 {
        let r = area.rect.shrink(6.0);
        let inside: Vec<Rect> = self.areas.iter().filter(|a| a.layer == area.layer && a.rect.area() < area.rect.area() - 1.0 && (a.before + a.after).max_elem() > 0.5).map(|a| a.rect.expand(2.0)).collect();
        for x in [0.0, 0.5, 1.0, 0.25, 0.75] {
            for y in [0.5, 0.0, 1.0, 0.25, 0.75, 0.12, 0.38, 0.62, 0.88] {
                let p = r.lerp_inside(egui::vec2(x, y));
                if !inside.iter().any(|i| i.contains(p)) {
                    return p;
                }
            }
        }
        r.center()
    }
}

/// The window the controller moves around in (the one on top), or the main one, and what can be
/// focused in it, in the order Tab goes through it. Called at the start of a frame.
fn controls(ctx: &egui::Context, notes: &Notes) -> (LayerId, Vec<Ctl>) {
    let order: Vec<LayerId> = ctx.memory(|m| m.layer_ids().filter(|l| matches!(l.order, Order::Middle | Order::Foreground) && m.areas().is_visible(l)).collect());
    let of = |layer: LayerId| -> Vec<Ctl> {
        ctx.viewport(|v| {
            v.prev_pass
                .widgets
                .get_layer(layer)
                .filter(|w| w.enabled && w.sense.click && w.sense.focusable && w.id != layer.id.with("move"))
                // A scroll bar: thin, and the list scrolls by itself.
                .filter(|w| w.rect.is_finite() && w.rect.width() > 13.0 && w.rect.height() > 9.0)
                .filter(|w| notes.kinds.get(&w.id) != Some(&Kind::Skip))
                .map(|w| Ctl { id: w.id, rect: w.rect, seen: w.interact_rect })
                .collect()
        })
    };
    for layer in order.into_iter().rev() {
        let c = of(layer);
        if !c.is_empty() {
            return (layer, c);
        }
    }
    if modal_shown(ctx) {
        // A dialog with nothing to press: what is behind it stays out of reach.
        return (LayerId::background(), vec![]);
    }
    (LayerId::background(), of(LayerId::background()))
}

/// Whether the focus can go from `f` to `c`: a control scrolled out of sight only from within the
/// part it is scrolled out of, in the direction it lies.
fn reachable(f: &Ctl, c: &Ctl, dir: Dir) -> bool {
    if c.visible() {
        return true;
    }
    let at = f.rect.center();
    match dir {
        Dir::Down => c.rect.top() >= c.seen.bottom() - 0.5 && at.y < c.seen.bottom() && c.seen.width() > 0.0,
        Dir::Up => c.rect.bottom() <= c.seen.top() + 0.5 && at.y > c.seen.top() && c.seen.width() > 0.0,
        Dir::Right => c.rect.left() >= c.seen.right() - 0.5 && at.x < c.seen.right() && c.seen.height() > 0.0,
        Dir::Left => c.rect.right() <= c.seen.left() + 0.5 && at.x > c.seen.left() && c.seen.height() > 0.0,
    }
}

/// The control next to `f` in a direction. Sideways stays on the same line, and at its end goes on
/// in the order of the Tab key, so that every control can be reached.
fn next(all: &[Ctl], f: &Ctl, dir: Dir) -> Option<Ctl> {
    let gap = |a: egui::Rangef, b: egui::Rangef| (b.min - a.max).max(a.min - b.max).max(0.0);
    let others = all.iter().filter(|c| c.id != f.id && !(f.rect.contains_rect(c.rect) && c.rect.contains_rect(f.rect)) && reachable(f, c, dir));
    let best = |it: &mut dyn Iterator<Item = (f32, &Ctl)>| it.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c)| *c);
    match dir {
        Dir::Up | Dir::Down => {
            let score = |c: &Ctl| {
                let ahead = if dir == Dir::Down { c.rect.top() - f.rect.bottom() } else { f.rect.top() - c.rect.bottom() };
                let middle = if dir == Dir::Down { c.rect.center().y - f.rect.center().y } else { f.rect.center().y - c.rect.center().y };
                let slack = 0.4 * c.rect.height().min(f.rect.height());
                (ahead > -slack && middle > 2.0).then(|| ahead.max(0.0) + 0.25 * gap(f.rect.x_range(), c.rect.x_range()) + 0.02 * (c.rect.left() - f.rect.left()).abs())
            };
            best(&mut others.filter_map(|c| Some((score(c)?, c))))
        }
        Dir::Left | Dir::Right => {
            let score = |c: &Ctl| {
                let ahead = if dir == Dir::Right { c.rect.left() - f.rect.right() } else { f.rect.left() - c.rect.right() };
                let shared = f.rect.y_range().intersection(c.rect.y_range()).span();
                (ahead > -4.0 && shared >= 0.5 * f.rect.height().min(c.rect.height())).then_some(ahead)
            };
            best(&mut others.filter_map(|c| Some((score(c)?, c)))).or_else(|| {
                let i = all.iter().position(|c| c.id == f.id)?;
                // Only to what can be seen: the rest comes into view going up or down.
                if dir == Dir::Right {
                    all[i + 1..].iter().find(|c| c.visible()).copied()
                } else {
                    all[..i].iter().rev().find(|c| c.visible()).copied()
                }
            })
        }
    }
}

fn nearest(all: &[Ctl], to: Pos2) -> Option<Ctl> {
    all.iter().filter(|c| c.visible()).min_by(|a, b| a.seen.distance_sq_to_pos(to).total_cmp(&b.seen.distance_sq_to_pos(to))).copied()
}

/// Presses a key for the rest of this frame.
fn press(ctx: &egui::Context, key: Key, modifiers: Modifiers) {
    ctx.input_mut(|i| i.events.push(egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }));
}

impl App {
    /// Before a frame: what the controllers did since the last one.
    pub(super) fn pad_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let p = &mut self.pad;
        let events: Vec<Event> = p.events.as_ref().map(|r| r.try_iter().collect()).unwrap_or_default();
        if p.events.is_none() || (events.is_empty() && !p.in_use) {
            return;
        }
        let now = raw.time.unwrap_or_else(|| ctx.input(|i| i.time));
        // What is pressed while another window is in front is meant for that one.
        let front = raw.focused || p.unfocused;
        raw.events.retain(|e| {
            let egui::Event::Key { key, pressed: true, .. } = e else { return true };
            p.key_at.insert(*key, now);
            let doubled = p.button_at.iter().any(|(b, t)| now - t < SAME_PRESS && [Button::A, Button::B, Button::Up, Button::Down, Button::Left, Button::Right].iter().any(|x| *x as u8 == *b && twin(*x) == Some(*key)));
            !doubled
        });
        p.read(events, now, front);

        // The mouse, a finger or the keyboard takes over again. Text being typed comes from the
        // on-screen keyboard, which the controller works.
        let moved = raw.events.iter().any(|e| match e {
            egui::Event::PointerButton { pressed: true, .. } | egui::Event::Touch { .. } | egui::Event::MouseWheel { .. } => true,
            egui::Event::PointerMoved(at) => {
                let from = *p.mouse.get_or_insert(*at);
                from.distance(*at) > 12.0
            }
            egui::Event::Key { pressed: true, .. } | egui::Event::Text(_) => !p.typing && !self.text_field_active && self.palette.is_none(),
            _ => false,
        });
        let stick = p.direction().is_some_and(|(_, s)| s) || p.axis(Axis::Scroll) != 0.0 || p.axis(Axis::L2) + p.axis(Axis::R2) > 0.3;
        let wakes = front && (!p.pressed.is_empty() || (stick && !p.in_use));
        if moved && p.pressed.is_empty() {
            p.in_use = false;
            p.typing = false;
            p.held = None;
            p.follow = 0;
            p.placed = false;
            ctx.request_repaint();
            return;
        }
        if !front {
            p.pressed.clear();
            p.held = None;
            return;
        }
        let woke = wakes && !p.in_use;
        if woke {
            // The first press only shows where the focus is.
            p.in_use = true;
            p.mouse = None;
            p.pressed.retain(|b| !matches!(b, Button::A | Button::Up | Button::Down | Button::Left | Button::Right));
            ctx.request_repaint();
        }
        if !p.in_use {
            return;
        }

        match (p.direction(), &mut p.held) {
            (None, held) => *held = None,
            (Some((dir, stick)), Some(h)) if h.dir == dir && h.stick == stick => {
                if now >= h.next {
                    h.repeats += 1;
                    h.next = now + REPEAT;
                    p.go = Some(Move { dir, stick, repeats: h.repeats });
                }
            }
            (Some((dir, stick)), held) => {
                *held = Some(Held { dir, stick, next: now + FIRST_REPEAT, repeats: 0, steps: None });
                if !woke {
                    p.go = Some(Move { dir, stick, repeats: 0 });
                }
            }
        }
        if let Some(h) = &p.held {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((h.next - now).clamp(0.0, 1.0)));
        }

        // Scrolling: the wheel is turned at a place inside the list it is meant for.
        let (layer, focus) = p.last_at.map_or((LayerId::background(), None), |(l, r)| (l, Some(r.center())));
        let tilt = p.axis(Axis::Scroll) + p.axis(Axis::R2) - p.axis(Axis::L2);
        let mut turn = None;
        if tilt.abs() > 0.05 && self.saving.is_none() {
            p.follow = 0;
            if let Some(a) = p.scrollable(layer, focus, tilt > 0.0) {
                turn = Some((p.spot(&a), egui::vec2(0.0, -tilt.clamp(-1.0, 1.0) * SCROLL_SPEED * raw.predicted_dt.clamp(0.0, 0.05))));
            }
            ctx.request_repaint();
        } else if p.follow > 0 {
            p.follow -= 1;
            turn = p.bring_into_view(ctx);
            if turn.is_none() {
                p.follow = 0;
            }
            ctx.request_repaint();
        }
        if let Some((at, by)) = turn {
            raw.events.push(egui::Event::PointerMoved(at));
            p.wheel = by;
            p.placed = true;
        } else if std::mem::take(&mut p.placed) {
            raw.events.push(egui::Event::PointerGone);
        }
    }

    /// At the start of a frame: does what was pressed.
    pub(super) fn pad_step(&mut self, ctx: &egui::Context) {
        if !self.pad.in_use {
            if std::mem::take(&mut self.pad.noted) {
                self.pad.areas.clear();
                gamepad::take_notes(false);
            }
            // Nothing waits for the next time it is picked up.
            let p = &mut self.pad;
            p.pressed.clear();
            (p.go, p.back_to, p.held) = (None, None, None);
            (p.save_next, p.typing, p.wait, p.view_step) = (false, false, 0, 0);
            return;
        }
        let notes = gamepad::take_notes(true);
        if !std::mem::replace(&mut self.pad.noted, true) {
            // Nothing is known about the controls yet: what was pressed waits a frame.
            ctx.request_repaint();
            return;
        }
        self.pad.areas = notes.areas.clone();
        let wheel = std::mem::take(&mut self.pad.wheel);
        if wheel != egui::Vec2::ZERO {
            ctx.input_mut(|i| i.smooth_scroll_delta += wheel);
        }
        let pressed = std::mem::take(&mut self.pad.pressed);
        let go = self.pad.go.take();
        if self.saving.is_some() {
            return;
        }
        if self.palette.is_some() {
            self.pad.typing = false;
            self.pad_in_palette(ctx, &pressed, go);
            return;
        }

        let (layer, all) = controls(ctx, &notes);
        let main = layer == LayerId::background();
        let mut focused = ctx.memory(|m| m.focused());
        let text = self.text_field_active && focused.is_some();
        let kind = focused.and_then(|id| notes.kinds.get(&id).copied());

        // Another save or tab: the focus starts again at the top of it.
        let place = (self.loads, self.tabs.active);
        if self.pad.place != place {
            self.pad.place = place;
            self.pad.last_in.clear();
            self.pad.last_at = None;
            if main && !text {
                focused = None;
            }
        }
        if self.pad.typing && !text && kind != Some(Kind::Map) {
            self.pad.wait = self.pad.wait.saturating_sub(1);
            self.pad.typing = self.pad.wait > 0;
        }

        if std::mem::take(&mut self.pad.save_next) {
            self.pad_save();
            return;
        }

        // The focus is always somewhere, and in the window on top.
        let mut at = focused.and_then(|id| all.iter().find(|c| c.id == id)).copied();
        let asked = self.pad.back_to.take();
        if at.is_none() && self.pad.wait == 0 {
            let pick = asked
                .or_else(|| self.pad.last_in.get(&layer).copied())
                .and_then(|id| all.iter().find(|c| c.id == id).copied())
                .or_else(|| self.pad.last_at.filter(|(l, _)| *l == layer).and_then(|(_, r)| nearest(&all, r.center())))
                .or_else(|| self.pad_first(ctx, main, &all));
            if let Some(c) = pick {
                ctx.memory_mut(|m| m.request_focus(c.id));
                self.pad.follow = 12;
                at = Some(c);
            }
        }
        if let Some(c) = at {
            self.pad.last_in.insert(layer, c.id);
            self.pad.last_at = Some((layer, c.rect));
        } else {
            self.pad.last_at = self.pad.last_at.filter(|(l, _)| *l == layer).or(Some((layer, ctx.screen_rect())));
        }

        self.pad.on = match (at, at.and_then(|c| notes.kinds.get(&c.id))) {
            (None, _) => On::Nothing,
            (_, Some(Kind::Number)) => On::Number,
            (_, Some(Kind::Slider)) => On::Slider,
            (_, Some(Kind::Map)) => On::Map,
            (Some(c), _) if text => if c.rect.height() < 60.0 { On::Text } else { On::Lines },
            _ => On::Button,
        };

        for b in pressed {
            match b {
                Button::A if self.pad.typing => {
                    let Some(c) = at else { continue };
                    self.pad.typing = false;
                    self.pad.wait = 0;
                    // Enter ends a line in a box with several.
                    if text && self.pad.on != On::Lines {
                        press(ctx, Key::Enter, Modifiers::NONE);
                    }
                    self.pad.back_to = Some(c.id);
                }
                Button::A => {
                    let Some(c) = at else { continue };
                    let kind = notes.kinds.get(&c.id).copied();
                    if text || matches!(kind, Some(Kind::Number | Kind::Map)) {
                        self.pad.typing = true;
                        self.pad.wait = 3;
                        if text {
                            // What is typed takes the place of what was there.
                            press(ctx, Key::A, Modifiers::COMMAND);
                        }
                    } else {
                        press(ctx, Key::Enter, Modifiers::NONE);
                    }
                }
                Button::B if self.pad.typing => {
                    self.pad.typing = false;
                    self.pad.wait = 0;
                    if let Some(c) = at.filter(|_| text) {
                        // Leaving the box takes over what was typed.
                        ctx.memory_mut(|m| m.surrender_focus(c.id));
                        self.pad.back_to = Some(c.id);
                    }
                }
                Button::B => self.pad_back(ctx, layer),
                Button::X | Button::Y => self.pad_find(ctx, main, b == Button::X),
                Button::L1 | Button::R1 if main && !self.pad.typing => {
                    let step = if b == Button::R1 { 1 } else { -1 };
                    if self.doc.as_ref().is_some_and(|d| d.game.is_some()) {
                        press(ctx, if step > 0 { Key::PageDown } else { Key::PageUp }, Modifiers::COMMAND);
                    } else {
                        self.pad.view_step = step;
                    }
                    // The focus starts at the top of the other tab.
                    self.pad.place.0 = u64::MAX;
                }
                Button::Start if main && self.doc.is_some() => {
                    // A number still being typed is taken over first.
                    if let Some(c) = at.filter(|_| text) {
                        ctx.memory_mut(|m| m.surrender_focus(c.id));
                        self.pad.back_to = Some(c.id);
                    }
                    self.pad.typing = false;
                    self.pad.save_next = true;
                    ctx.request_repaint();
                }
                _ => {}
            }
        }

        let (Some(go), Some(f)) = (go, at) else { return };
        if self.pad.typing {
            press(ctx, arrow(go.dir), Modifiers::NONE);
            return;
        }
        let sideways = matches!(go.dir, Dir::Left | Dir::Right);
        if let (Some(Kind::Number | Kind::Slider), true, false) = (kind, sideways, go.stick) {
            let Some(held) = &mut self.pad.held else { return };
            if go.repeats == 0 {
                held.steps = Some(f.id);
            }
            // A direction held to get here doesn't start changing the number.
            if held.steps != Some(f.id) {
                return;
            }
            let key = match (kind, go.dir) {
                (Some(Kind::Slider), d) => arrow(d),
                (_, Dir::Left) => Key::ArrowDown,
                _ => Key::ArrowUp,
            };
            let times = match go.repeats {
                0..=15 => 1,
                16..=40 => 5,
                _ => 25,
            };
            for _ in 0..times {
                press(ctx, key, Modifiers::NONE);
            }
            return;
        }
        let to = if f.visible() || self.pad.follow > 0 { next(&all, &f, go.dir) } else { nearest(&all, f.rect.center()) };
        if let Some(c) = to {
            ctx.memory_mut(|m| m.request_focus(c.id));
            self.pad.follow = 12;
            self.pad.last_in.insert(layer, c.id);
            self.pad.last_at = Some((layer, c.rect));
        }
    }

    /// Search everything keeps the focus in its box and picks rows with the arrow keys.
    fn pad_in_palette(&mut self, ctx: &egui::Context, pressed: &[Button], go: Option<Move>) {
        if let Some(g) = go {
            press(ctx, arrow(g.dir), Modifiers::NONE);
        }
        for b in pressed {
            match b {
                Button::A => press(ctx, Key::Enter, Modifiers::NONE),
                Button::B | Button::Y => press(ctx, Key::Escape, Modifiers::NONE),
                _ => {}
            }
        }
    }

    /// Where the focus starts: the first control of what is open, not of the toolbar above it.
    fn pad_first(&self, ctx: &egui::Context, main: bool, all: &[Ctl]) -> Option<Ctl> {
        let seen = || all.iter().filter(|c| c.visible());
        if !main {
            return seen().next().copied();
        }
        let big = self.pad.areas.iter().filter(|a| a.layer == LayerId::background()).max_by(|a, b| a.rect.area().total_cmp(&b.rect.area())).map(|a| a.rect);
        let under = egui::containers::panel::PanelState::load(ctx, egui::Id::new("toolbar")).map_or(0.0, |p| p.rect.bottom());
        big.and_then(|r| seen().find(|c| r.contains(c.seen.center()))).or_else(|| seen().find(|c| c.rect.top() >= under)).or_else(|| seen().next()).copied()
    }

    /// B: closes the menu or list that is open, then the dialog on top, then the save (which
    /// asks first when it has changes).
    fn pad_back(&mut self, ctx: &egui::Context, top: LayerId) {
        // Menus and lists close on Escape by themselves.
        let menu = ctx.memory(|m| m.any_popup_open()) || (top.order == Order::Foreground && !is_dialog(ctx, top));
        if menu {
            press(ctx, Key::Escape, Modifiers::NONE);
            self.pad.menu_escape = true;
            ctx.request_repaint();
        } else if !self.close_top_dialog() {
            self.close_clicked();
        }
    }

    /// X goes to the search box on view, Y to Search everything.
    fn pad_find(&mut self, ctx: &egui::Context, main: bool, here: bool) {
        if let Some(gp) = &mut self.game_picker {
            gp.focus_search = true;
        } else if !main {
            return;
        } else if here && self.doc.as_ref().is_some_and(|d| root(&d.content).is_some()) {
            press(ctx, Key::F, Modifiers::COMMAND);
        } else {
            self.open_palette();
            return;
        }
        self.pad.typing = true;
        self.pad.wait = 4;
    }

    /// Start: always the list of changes first, also where it is turned off for the mouse.
    fn pad_save(&mut self) {
        if self.dirty {
            self.review_and_save(true);
        } else {
            self.info(tr("No unsaved changes"));
        }
    }
}

fn arrow(d: Dir) -> Key {
    match d {
        Dir::Up => Key::ArrowUp,
        Dir::Down => Key::ArrowDown,
        Dir::Left => Key::ArrowLeft,
        Dir::Right => Key::ArrowRight,
    }
}

impl Pad {
    /// Where to turn the wheel, and how far, so that the focused control can be seen.
    fn bring_into_view(&self, ctx: &egui::Context) -> Option<(Pos2, egui::Vec2)> {
        let id = ctx.memory(|m| m.focused())?;
        let w = ctx.viewport(|v| v.this_pass.widgets.get(id).copied())?;
        let (r, s) = (w.rect, w.interact_rect);
        // Room past the control, so that the next row of a list is drawn too.
        let spare = 28.0;
        let over = [(s.top() - r.top()).max(0.0), (r.bottom() - s.bottom()).max(0.0), (s.left() - r.left()).max(0.0), (r.right() - s.right()).max(0.0)];
        let by = if over[0] > 1.0 && over[1] > 1.0 || over[2] > 1.0 && over[3] > 1.0 {
            return None;
        } else if over[0] > 1.0 {
            egui::vec2(0.0, over[0] + spare)
        } else if over[1] > 1.0 {
            egui::vec2(0.0, -over[1] - spare)
        } else if over[2] > 1.0 {
            egui::vec2(over[2] + spare, 0.0)
        } else if over[3] > 1.0 {
            egui::vec2(-over[3] - spare, 0.0)
        } else {
            return None;
        };
        // The area whose edge cuts it off.
        let edge = |a: &Area| {
            if by.y > 0.0 {
                a.rect.top() - s.top()
            } else if by.y < 0.0 {
                a.rect.bottom() - s.bottom()
            } else if by.x > 0.0 {
                a.rect.left() - s.left()
            } else {
                a.rect.right() - s.right()
            }
        };
        let room = |a: &Area| if by.y > 0.0 { a.before.y } else if by.y < 0.0 { a.after.y } else if by.x > 0.0 { a.before.x } else { a.after.x };
        let area = self.areas.iter().filter(|a| a.layer == w.layer_id && edge(a).abs() < 8.0 && room(a) > 0.5).min_by(|a, b| edge(a).abs().total_cmp(&edge(b).abs()));
        let at = match area {
            Some(a) => self.spot(a),
            // A list egui draws itself (a drop-down): just inside the edge.
            None => {
                let p = r.center();
                if by.y > 0.0 {
                    egui::pos2(p.x, s.top() + 10.0)
                } else if by.y < 0.0 {
                    egui::pos2(p.x, s.bottom() - 10.0)
                } else if by.x > 0.0 {
                    egui::pos2(s.left() + 10.0, p.y)
                } else {
                    egui::pos2(s.right() - 10.0, p.y)
                }
            }
        };
        Some((at, by))
    }
}

/// Whether `layer` is one of the program's own windows, not a menu or a list.
fn is_dialog(ctx: &egui::Context, layer: LayerId) -> bool {
    ctx.data(|d| d.get_temp::<u64>(dialog_key(layer))).is_some_and(|n| n + 1 >= ctx.cumulative_pass_nr())
}

#[derive(Clone, Copy)]
enum Glyph {
    Face(Button),
    Dpad,
    Shoulder(&'static str),
    Start,
}

/// Height of the bar with what the buttons do.
const LEGEND_H: f32 = 34.0;

/// A Steam Deck, where the on-screen keyboard has to be called up by hand.
fn on_deck() -> bool {
    static DECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DECK.get_or_init(|| {
        cfg!(target_os = "linux")
            && (std::env::var_os("SteamDeck").is_some_and(|v| v == "1")
                || std::fs::read_to_string("/sys/devices/virtual/dmi/id/product_name").is_ok_and(|n| matches!(n.trim(), "Jupiter" | "Galileo")))
    })
}

impl App {
    /// What the buttons do now, along the bottom while a controller is in use.
    pub(super) fn pad_legend(&self, ctx: &egui::Context) {
        if !self.pad.in_use {
            return;
        }
        let items = self.legend_items();
        let panel = egui::TopBottomPanel::bottom("pad_legend").exact_height(LEGEND_H).show_separator_line(false).show(ctx, |_| {});
        let bar = panel.response.rect;
        // Over the shade of a dialog too: its buttons are in the legend as well.
        let p = ctx.layer_painter(LayerId::new(Order::Tooltip, egui::Id::new("pad_legend_paint")));
        let v = &ctx.style().visuals;
        p.rect_filled(bar, 0.0, v.extreme_bg_color);
        p.hline(bar.x_range(), bar.top(), v.widgets.noninteractive.bg_stroke);
        let mut x = bar.left() + 12.0;
        for (glyphs, label) in items {
            let text = p.layout_no_wrap(label.into(), egui::FontId::proportional(theme::size::BODY), v.text_color());
            let w: f32 = glyphs.iter().map(|g| glyph_width(*g) + 4.0).sum::<f32>() + 3.0 + text.size().x;
            // In a narrow window the last ones are left out.
            if x + w > bar.right() - 8.0 {
                break;
            }
            for g in &glyphs {
                let r = Rect::from_center_size(egui::pos2(x + glyph_width(*g) / 2.0, bar.center().y), egui::vec2(glyph_width(*g), 22.0));
                self.glyph(&p, v, r, *g);
                x += glyph_width(*g) + 4.0;
            }
            x += 3.0;
            let at = egui::pos2(x, bar.center().y - text.size().y / 2.0);
            x += text.size().x + 18.0;
            p.galley(at, text, v.text_color());
        }
    }

    fn legend_items(&self) -> Vec<(Vec<Glyph>, &'static str)> {
        use Glyph::*;
        let (a, b) = (Face(Button::A), Face(Button::B));
        if self.palette.is_some() {
            return vec![(vec![a], tr("Open")), (vec![b], tr("Close")), (vec![], keyboard_hint())];
        }
        let p = &self.pad;
        if p.typing {
            return match p.on {
                On::Map => vec![(vec![Dpad], tr("Move the map")), (vec![b], tr("Done"))],
                On::Lines => vec![(vec![b], tr("Done")), (vec![], keyboard_hint())],
                _ => vec![(vec![a], tr("Done")), (vec![], keyboard_hint())],
            };
        }
        let main = p.last_at.is_none_or(|(l, _)| l == LayerId::background());
        let mut out = vec![];
        match p.on {
            On::Nothing => {}
            On::Number => out.extend([(vec![Dpad], tr("Less or more")), (vec![a], tr("Type a value"))]),
            On::Slider => out.push((vec![Dpad], tr("Less or more"))),
            On::Text | On::Lines => out.push((vec![a], tr("Enter text"))),
            On::Map => out.push((vec![a], tr("Move the map"))),
            On::Button => out.push((vec![a], tr("Select"))),
        }
        if !main || self.doc.is_some() {
            out.push((vec![b], tr("Close")));
        }
        if main {
            if self.doc.as_ref().is_some_and(|d| root(&d.content).is_some()) {
                if self.dirty {
                    out.push((vec![Start], tr("Save")));
                }
                out.push((vec![Shoulder("L1"), Shoulder("R1")], tr("Switch tabs")));
                out.push((vec![Face(Button::X)], tr("Find")));
            } else if self.dirty {
                out.push((vec![Start], tr("Save")));
            }
            out.push((vec![Face(Button::Y)], tr("Search everything")));
        } else if self.game_picker.is_some() {
            out.push((vec![Face(Button::X)], tr("Find")));
        }
        out.push((vec![Shoulder("L2"), Shoulder("R2")], tr("Scroll")));
        out
    }

    fn glyph(&self, p: &egui::Painter, v: &egui::Visuals, r: Rect, g: Glyph) {
        let (fill, ink) = (v.text_color(), v.extreme_bg_color);
        let c = r.center();
        let line = egui::Stroke::new(2.0_f32, ink);
        let letters = |t: &str, size: f32| p.text(c, egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(size), ink);
        match g {
            Glyph::Face(b) => {
                p.circle_filled(c, 11.0, fill);
                match (self.pad.shapes, b) {
                    (true, Button::A) => {
                        p.line_segment([c + egui::vec2(-4.5, -4.5), c + egui::vec2(4.5, 4.5)], line);
                        p.line_segment([c + egui::vec2(-4.5, 4.5), c + egui::vec2(4.5, -4.5)], line);
                    }
                    (true, Button::B) => {
                        p.circle_stroke(c, 5.0, line);
                    }
                    (true, Button::X) => {
                        p.rect_stroke(Rect::from_center_size(c, egui::Vec2::splat(9.0)), 0.0, line);
                    }
                    (true, _) => {
                        p.add(egui::Shape::closed_line(vec![c + egui::vec2(0.0, -6.0), c + egui::vec2(5.5, 3.5), c + egui::vec2(-5.5, 3.5)], line));
                    }
                    (false, b) => {
                        letters(match b { Button::A => "A", Button::B => "B", Button::X => "X", _ => "Y" }, 14.0);
                    }
                }
            }
            Glyph::Dpad => {
                p.rect_filled(Rect::from_center_size(c, egui::vec2(22.0, 8.0)), 2.0, fill);
                p.rect_filled(Rect::from_center_size(c, egui::vec2(8.0, 22.0)), 2.0, fill);
            }
            Glyph::Shoulder(t) => {
                p.rect_filled(r.shrink2(egui::vec2(0.0, 1.0)), 5.0, fill);
                letters(t, 13.0);
            }
            Glyph::Start => {
                p.circle_filled(c, 11.0, fill);
                for y in [-4.0, 0.0, 4.0] {
                    p.line_segment([c + egui::vec2(-5.0, y), c + egui::vec2(5.0, y)], line);
                }
            }
        }
    }
}

fn glyph_width(g: Glyph) -> f32 {
    if matches!(g, Glyph::Shoulder(_)) { 28.0 } else { 22.0 }
}

/// How to get the keyboard on a Steam Deck. Elsewhere it opens by itself, or there is a real one.
fn keyboard_hint() -> &'static str {
    if on_deck() { tr("Steam + X brings up the keyboard") } else { "" }
}

#[cfg(test)]
impl Pad {
    pub(super) fn on_number(&self) -> bool {
        self.on == On::Number
    }
}

/// How many controls are on view, and those that no run of presses gets to from the first.
#[cfg(test)]
pub(super) fn unreachable(ctx: &egui::Context) -> (usize, Vec<Rect>) {
    let (_, all) = controls(ctx, &gamepad::take_notes(true));
    let seen: Vec<Ctl> = all.iter().filter(|c| c.visible()).copied().collect();
    let mut got: Vec<egui::Id> = seen.iter().take(1).map(|c| c.id).collect();
    let mut i = 0;
    while i < got.len() {
        let f = *all.iter().find(|c| c.id == got[i]).unwrap();
        for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
            if let Some(c) = next(&all, &f, d).filter(|c| !got.contains(&c.id)) {
                got.push(c.id);
            }
        }
        i += 1;
    }
    (seen.len(), seen.iter().filter(|c| !got.contains(&c.id)).map(|c| c.rect).collect())
}
