//! Working the window with a game controller, with made-up presses.

use super::layout_tests::{cut_off_text, input, knight_save, window};
use super::pad::Pad;
use super::*;
use crate::gamepad::{Axis, Button, Event, What};
use std::sync::mpsc::{channel, Sender};

const W: f32 = 1280.0;
const H: f32 = 800.0;

struct Rig {
    app: App,
    ctx: egui::Context,
    tx: Sender<Event>,
    time: f64,
    events: Vec<egui::Event>,
    out: egui::FullOutput,
}

impl Rig {
    fn new(save: Option<&Path>, settings: Settings) -> Self {
        crate::i18n::set(Some("en"));
        let ctx = window();
        let (tx, rx) = channel();
        let mut app = App::with(&ctx, settings);
        app.pad = Pad::from(rx);
        if let Some(p) = save {
            app.load(p);
        }
        let mut rig = Rig { app, ctx, tx, time: 1.0, events: vec![], out: Default::default() };
        rig.frames(4);
        rig
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.time += 0.03;
            let mut raw = input(W, H);
            raw.time = Some(self.time);
            raw.events = std::mem::take(&mut self.events);
            eframe::App::raw_input_hook(&mut self.app, &self.ctx, &mut raw);
            self.out = self.ctx.run(raw, |ctx| self.app.frame(ctx));
        }
    }

    fn send(&mut self, pad: u32, what: What) {
        self.tx.send(Event { pad, shapes: false, what, at: std::time::Instant::now() }).unwrap();
    }

    fn press(&mut self, b: Button) {
        self.send(0, What::Button(b, true));
        self.frames(2);
        self.send(0, What::Button(b, false));
        self.frames(16);
    }

    /// The first press only shows where the focus is.
    fn wake(&mut self) {
        self.press(Button::Down);
        assert!(self.app.pad.in_use());
    }

    fn focus(&self) -> Option<egui::Id> {
        self.ctx.memory(|m| m.focused())
    }

    fn focus_rect(&self) -> egui::Rect {
        self.focus().and_then(|id| self.ctx.read_response(id)).expect("something has the focus").rect
    }

    fn texts(&self) -> String {
        let mut all = String::new();
        for cs in &self.out.shapes {
            let mut stack = vec![&cs.shape];
            while let Some(s) = stack.pop() {
                match s {
                    egui::Shape::Vec(v) => stack.extend(v),
                    egui::Shape::Text(t) => {
                        all.push_str(t.galley.text());
                        all.push('\n');
                    }
                    _ => {}
                }
            }
        }
        all
    }

    /// Where a text is drawn.
    fn place_of(&self, text: &str) -> Option<egui::Pos2> {
        self.out.shapes.iter().find_map(|cs| match &cs.shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.galley.rect.translate(t.pos.to_vec2()).center()),
            _ => None,
        })
    }

    fn at(&self, path: &str) -> Value {
        root(&self.app.doc.as_ref().unwrap().content).unwrap().pointer(path).unwrap().clone()
    }

    /// Moves with the stick to the control that shows `text`.
    fn go_to(&mut self, text: &str) {
        // Looked up once: a number box shows its number without the grouping while it has the focus.
        let to = self.place_of(text).unwrap_or_else(|| panic!("{text} isn't drawn: {}", self.texts()));
        for _ in 0..60 {
            let at = self.focus_rect();
            if at.contains(to) {
                return;
            }
            if at.y_range().contains(to.y) {
                self.stick((to.x - at.center().x).signum(), 0.0);
            } else {
                self.stick(0.0, (to.y - at.center().y).signum());
            }
        }
        panic!("{text} was never reached");
    }

    fn stick(&mut self, x: f32, y: f32) {
        self.send(0, What::Axis(Axis::X, x));
        self.send(0, What::Axis(Axis::Y, y));
        self.frames(2);
        self.send(0, What::Axis(Axis::X, 0.0));
        self.send(0, What::Axis(Axis::Y, 0.0));
        self.frames(12);
    }
}

#[test]
fn nothing_shows_until_a_button_is_pressed_and_the_mouse_hides_it_again() {
    let path = knight_save("pad-legend");
    let mut r = Rig::new(Some(&path), Settings::default());
    assert!(!r.app.pad.in_use() && !r.texts().contains("Search everything"));
    r.wake();
    assert!(r.texts().contains("Search everything"), "the legend shows");
    assert!(r.focus().is_some());
    r.events.push(egui::Event::PointerMoved(egui::pos2(300.0, 300.0)));
    r.frames(1);
    assert!(r.app.pad.in_use(), "the mouse resting somewhere is not using it");
    r.events.push(egui::Event::PointerMoved(egui::pos2(380.0, 300.0)));
    r.frames(2);
    assert!(!r.app.pad.in_use() && !r.texts().contains("Search everything"));
}

#[test]
fn directions_move_the_focus_the_way_they_point() {
    let path = knight_save("pad-moves");
    let mut r = Rig::new(Some(&path), Settings::default());
    r.wake();
    let start = r.focus_rect();
    r.stick(0.0, 1.0);
    let down = r.focus_rect();
    assert!(down.center().y > start.center().y, "{start:?} {down:?}");
    r.stick(0.0, -1.0);
    assert!(r.focus_rect().center().y < down.center().y);
    // Held, it goes on by itself; two controllers that report the same press count once.
    r.send(0, What::Button(Button::Down, true));
    r.send(1, What::Button(Button::Down, true));
    r.frames(2);
    let one = r.focus_rect();
    r.frames(6);
    assert_eq!(one, r.focus_rect(), "not before it was held a while");
    r.frames(30);
    assert!(r.focus_rect().center().y > one.center().y);
    r.send(0, What::Gone);
    r.send(1, What::Gone);
    r.frames(3);
    let at = r.focus_rect();
    r.frames(30);
    assert_eq!(at, r.focus_rect(), "an unplugged controller holds nothing");
}

/// Every control on view can be reached from every other.
#[test]
fn every_control_can_be_reached() {
    use super::palette::Cmd;
    let path = knight_save("pad-reach");
    let mut missing = vec![];
    for open in [false, true] {
        for cmd in [None, Some(Cmd::Preferences), Some(Cmd::SaveManager), Some(Cmd::BackupSpace), Some(Cmd::SupportedGames), Some(Cmd::Controller), Some(Cmd::About), Some(Cmd::ChangesPanel)] {
            let mut r = Rig::new(open.then_some(path.as_path()), Settings::default());
            r.wake();
            if let Some(c) = cmd {
                r.app.run_cmd(c, &r.ctx.clone());
            }
            r.frames(20);
            let (total, lost) = super::pad::unreachable(&r.ctx);
            assert!(total > 0, "open={open} {cmd:?}: nothing to focus");
            missing.extend(lost.into_iter().map(|l| format!("open={open} {cmd:?}: {l:?}")));
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn left_and_right_step_a_number_and_a_opens_typing() {
    let path = knight_save("pad-number");
    let mut r = Rig::new(Some(&path), Settings::default());
    r.wake();
    r.go_to("1,234");
    assert!(r.app.pad.on_number());
    r.press(Button::Right);
    assert_eq!(r.at("/playerData/geo"), 1235);
    r.press(Button::Left);
    assert_eq!(r.at("/playerData/geo"), 1234);
    r.send(0, What::Button(Button::Right, true));
    r.frames(60);
    r.send(0, What::Button(Button::Right, false));
    r.frames(2);
    let held = r.at("/playerData/geo").as_i64().unwrap();
    assert!(held > 1240, "holding repeats: {held}");
    // A, the new number, A.
    let before = r.focus();
    r.press(Button::A);
    r.events.push(egui::Event::Text("77".into()));
    r.frames(3);
    assert!(r.app.pad.in_use(), "typing is not putting the controller down");
    r.press(Button::A);
    assert_eq!(r.at("/playerData/geo"), 77);
    assert_eq!(r.focus(), before, "and the box keeps the focus");
    // B takes over what was typed too, and doesn't close the save.
    r.press(Button::A);
    r.events.push(egui::Event::Text("78".into()));
    r.frames(3);
    r.press(Button::B);
    assert_eq!(r.at("/playerData/geo"), 78);
    assert!(r.app.doc.is_some() && !r.app.pending_close);
}

#[test]
fn start_never_saves_without_the_list_of_changes() {
    for confirm_save in [true, false] {
        let path = knight_save(&format!("pad-save-{confirm_save}"));
        let was = std::fs::read(&path).unwrap();
        let mut r = Rig::new(Some(&path), Settings { confirm_save, ..Settings::default() });
        r.wake();
        r.press(Button::Start);
        assert!(r.app.save_review.is_none(), "nothing to save yet");
        r.go_to("1,234");
        r.press(Button::Right);
        r.press(Button::Start);
        assert!(r.app.save_review.is_some(), "the list comes up");
        assert_eq!(std::fs::read(&path).unwrap(), was);
        // Start again does nothing, and A is on Cancel.
        r.press(Button::Start);
        assert_eq!(std::fs::read(&path).unwrap(), was);
        r.press(Button::A);
        assert!(r.app.save_review.is_none() && r.app.dirty);
        assert_eq!(std::fs::read(&path).unwrap(), was);
        r.press(Button::Start);
        r.press(Button::B);
        assert!(r.app.save_review.is_none() && r.app.dirty && r.app.doc.is_some());
        // With unsaved changes B asks before it closes the save.
        r.press(Button::B);
        assert!(r.app.pending_close);
        r.press(Button::B);
        assert!(!r.app.pending_close && r.app.doc.is_some());
    }
}

#[test]
fn b_closes_the_menu_then_the_dialog_then_the_save() {
    let path = knight_save("pad-back");
    let mut r = Rig::new(Some(&path), Settings::default());
    r.wake();
    r.app.prefs_open = true;
    r.frames(10);
    // The language list is the first control of Preferences.
    for _ in 0..12 {
        if r.ctx.memory(|m| m.any_popup_open()) {
            break;
        }
        r.press(Button::A);
        if !r.ctx.memory(|m| m.any_popup_open()) {
            r.stick(0.0, 1.0);
        }
    }
    assert!(r.ctx.memory(|m| m.any_popup_open()), "A opens a drop-down");
    r.press(Button::B);
    assert!(!r.ctx.memory(|m| m.any_popup_open()) && r.app.prefs_open, "the list closes, not the window");
    r.press(Button::B);
    assert!(!r.app.prefs_open && r.app.doc.is_some());
    r.press(Button::B);
    assert!(r.app.doc.is_none());
}

#[test]
fn shoulder_buttons_change_tabs_and_x_and_y_search() {
    let path = knight_save("pad-tabs");
    let mut r = Rig::new(Some(&path), Settings::default());
    r.wake();
    let first = r.app.game_section.clone();
    r.press(Button::R1);
    assert!(r.app.game_section != first || r.app.tab != Tab::Game);
    r.press(Button::L1);
    assert!(r.app.tab == Tab::Game);
    r.press(Button::X);
    assert!(r.app.text_field_active, "X goes to the search box");
    r.press(Button::B);
    assert!(r.app.doc.is_some());
    r.press(Button::Y);
    assert!(r.app.palette.is_some());
    r.press(Button::B);
    assert!(r.app.palette.is_none() && r.app.doc.is_some());

    // A save without a dedicated editor goes round its views.
    let plain = path.with_file_name("plain.json");
    std::fs::write(&plain, br#"{"gold": 5, "name": "Player"}"#).unwrap();
    let mut r = Rig::new(Some(&plain), Settings::default());
    r.wake();
    for want in [Tab::Tree, Tab::Raw, Tab::Values] {
        r.press(Button::R1);
        assert!(r.app.tab == want);
    }
}

#[test]
fn what_is_out_of_view_scrolls_in() {
    let path = knight_save("pad-scroll");
    let many: serde_json::Map<String, Value> = (0..300).map(|i| (format!("value{i:03}"), json!(i))).collect();
    let long = path.with_file_name("long.json");
    std::fs::write(&long, serde_json::to_vec(&many).unwrap()).unwrap();
    let mut r = Rig::new(Some(&long), Settings::default());
    r.wake();
    for i in 0..60 {
        r.stick(0.0, 1.0);
        let id = r.focus().unwrap();
        let seen = r.ctx.read_response(id).unwrap();
        assert!(seen.interact_rect.height() >= seen.rect.height() - 1.0, "step {i}: {:?} of {:?}", seen.interact_rect, seen.rect);
    }
    assert!(r.texts().contains("058") || r.texts().contains("057"), "{}", r.texts());
    // The triggers scroll without moving the focus.
    let before = r.texts();
    r.send(0, What::Axis(Axis::R2, 1.0));
    r.frames(20);
    r.send(0, What::Axis(Axis::R2, 0.0));
    r.frames(3);
    assert_ne!(before, r.texts());
}

#[test]
fn files_are_picked_in_the_window_and_replacing_one_is_asked() {
    let path = knight_save("pad-files");
    let was = std::fs::read(&path).unwrap();
    let mut r = Rig::new(Some(&path), Settings::default());
    r.wake();
    r.app.save_as();
    r.frames(5);
    assert!(r.app.browser.is_some());
    let all = r.ctx.memory(|m| m.area_rect(egui::Id::new("Save a copy as"))).unwrap();
    assert!(all.right() <= W && all.bottom() <= H - r.app.pad.legend_height(), "{all:?}");
    // "Save here" under the name of a file that is there.
    r.go_to("Save here");
    r.press(Button::A);
    assert!(r.texts().contains("is already in this folder"), "{}", r.texts());
    assert_eq!(std::fs::read(&path).unwrap(), was);
    r.press(Button::B);
    assert!(r.app.browser.is_none());
}

#[test]
fn the_legend_fits_in_every_language() {
    let path = knight_save("pad-languages");
    let mut bad = vec![];
    for lang in crate::i18n::LANGS {
        let mut r = Rig::new(Some(&path), Settings::default());
        crate::i18n::set(Some(lang.code));
        r.app.dirty = true;
        r.wake();
        r.frames(5);
        if !r.texts().contains(tr("Scroll")) {
            bad.push(format!("{}: the last entry doesn't fit", lang.code));
        }
        r.app.help = Some(help::Window::Controller);
        r.frames(5);
        bad.extend(cut_off_text(&r.out).into_iter().map(|t| format!("{}: {t}", lang.code)));
    }
    crate::i18n::set(Some("en"));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_press_that_waited_behind_a_system_dialog_is_dropped() {
    let path = knight_save("pad-stale");
    let mut r = Rig::new(Some(&path), Settings::default());
    r.wake();
    let at = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(5)).unwrap();
    r.tx.send(Event { pad: 0, shapes: false, what: What::Button(Button::B, true), at }).unwrap();
    r.frames(5);
    assert!(r.app.doc.is_some());
}
