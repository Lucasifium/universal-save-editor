//! Touch mode: on a screen worked with a finger everything that can be tapped is bigger, the most
//! a field takes is a button, and a tap on a name or a mark shows what pointing at it shows with
//! a mouse.

use eframe::egui::output::OutputEvent;
use eframe::egui::{self, Event, Pos2, RawInput, TouchId, TouchPhase, Ui};
use std::cell::Cell;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(cfg!(target_os = "android")) };
    static COVERED: Cell<f32> = const { Cell::new(0.0) };
}

/// Notes how much of the window's bottom the keyboard or the navigation buttons cover.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn set_covered(height: f32) {
    COVERED.set(height);
}

/// The title of a window, with its bar as tall as the cross beside it: egui goes by the letters,
/// and the line under the bar ran through them.
pub fn title(ctx: &egui::Context, text: egui::RichText) -> egui::WidgetText {
    if !on() {
        return text.into();
    }
    // egui asks the row of a text that is laid out already how high the bar is.
    let job = egui::WidgetText::from(text).into_layout_job(&ctx.style(), egui::TextStyle::Heading.into(), egui::Align::Center);
    let mut laid = (*ctx.fonts(|f| f.layout_job(job))).clone();
    if let Some(row) = laid.rows.first_mut() {
        let more = ctx.style().spacing.interact_size.y - row.rect.height();
        row.rect = row.rect.expand2(egui::vec2(0.0, (more / 2.0).max(0.0)));
    }
    std::sync::Arc::new(laid).into()
}

/// The bottom right corner of the part of the window that can be seen and tapped.
pub fn corner(ctx: &egui::Context) -> egui::Pos2 {
    ctx.screen_rect().right_bottom() - egui::vec2(0.0, COVERED.get())
}

/// Whether the last input was a touch (always so in the Android app).
pub fn on() -> bool {
    ON.with(Cell::get)
}

pub fn set(on: bool) {
    ON.with(|c| c.set(on));
}

/// The least height and width of anything to click (WCAG 2.5.8) or to tap.
pub fn target() -> f32 {
    if on() { 48.0 } else { 24.0 }
}

/// A touch screen too narrow for more than one button beside a number box.
pub fn phone(ui: &Ui) -> bool {
    on() && ui.ctx().screen_rect().width() < 520.0
}

/// Sizes the controls for a finger or for a mouse. Called at the start of every frame.
pub fn fit_spacing(ctx: &egui::Context) {
    let side = if on() { 48.0 } else { 28.0 };
    if ctx.style().spacing.interact_size.y == side {
        return;
    }
    ctx.style_mut(|s| {
        let s = &mut s.spacing;
        if on() {
            s.interact_size = egui::vec2(48.0, 48.0);
            // A button with a single Chinese or Japanese character is as wide as a finger too.
            s.button_padding = egui::vec2(17.5, 6.0);
            s.item_spacing = egui::vec2(8.0, 8.0);
            s.icon_width = 24.0;
            s.icon_width_inner = 14.0;
        } else {
            let usual = egui::style::Spacing::default();
            s.interact_size = egui::vec2(usual.interact_size.x, 28.0);
            s.button_padding = crate::theme::BUTTON_PADDING;
            s.item_spacing = crate::theme::ITEM_SPACING;
            s.icon_width = usual.icon_width;
            s.icon_width_inner = usual.icon_width_inner;
        }
    });
}

/// How far a finger may slide and still have tapped.
const SLIP: f32 = 8.0;
/// A mouse sends nothing by itself this soon after a touch; some systems copy the touch as one.
const MOUSE_AFTER: f64 = 1.0;
/// egui keeps hints away for a tenth of a second after a click.
const HINT_AFTER: f64 = 0.12;

/// The hint under a finger that was lifted: egui shows hints for a pointer that rests, and a
/// lifted finger is none, so it is made to rest where it was.
#[derive(Clone, Copy, PartialEq, Default)]
enum Hint {
    #[default]
    Off,
    /// Lifted here in this frame. Whether it pressed something is known at the end of it.
    Lifted(Pos2),
    /// Resting here since then; so many small moves still have to follow for egui to notice.
    Resting(Pos2, f64, u8),
    /// It pressed something: the finger is gone.
    Over,
}

/// Follows the fingers from frame to frame.
#[derive(Default)]
pub struct Fingers {
    down: Vec<TouchId>,
    from: Option<Pos2>,
    still: bool,
    /// The finger came down where a hint was showing: lifting it puts the hint away.
    again: bool,
    last: Option<f64>,
    hint: Hint,
    /// Stay in touch mode whatever moves the pointer.
    pub held: bool,
}

impl Fingers {
    /// Testing aid, with SAVE_EDITOR_SHOT: SAVE_EDITOR_TOUCH starts in touch mode and stays in it.
    pub fn start() -> Fingers {
        let held = std::env::var_os("SAVE_EDITOR_TOUCH").is_some();
        if held {
            set(true);
        }
        Fingers { held, ..Default::default() }
    }

    /// Looks at what came in, before anything on screen does.
    pub fn read(&mut self, ctx: &egui::Context, raw: &mut RawInput) {
        let now = raw.time.unwrap_or_else(|| ctx.input(|i| i.time));
        let (mut touched, mut lifted) = (false, None);
        for e in &raw.events {
            let Event::Touch { id, phase, pos, .. } = e else { continue };
            touched = true;
            match phase {
                TouchPhase::Start => {
                    self.down.retain(|d| d != id);
                    self.down.push(*id);
                    self.again = matches!(self.hint, Hint::Resting(at, ..) if at.distance(*pos) < 24.0);
                    (self.from, self.still, self.hint) = (Some(*pos), self.down.len() == 1, Hint::Off);
                }
                TouchPhase::Move => self.still &= self.from.is_some_and(|f| f.distance(*pos) <= SLIP),
                TouchPhase::End | TouchPhase::Cancel => {
                    self.down.retain(|d| d != id);
                    lifted = Some(*phase == TouchPhase::End && self.still && !self.again);
                }
            }
        }
        if touched {
            self.last = Some(now);
            // Only once the finger is up: what it came down on must not move away under it.
            if self.down.is_empty() {
                set(true);
            }
        } else if !self.held && raw.events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. })) && self.last.is_none_or(|l| now - l > MOUSE_AFTER) {
            set(cfg!(target_os = "android"));
            self.hint = Hint::Off;
        }
        if let (Some(true), Some(at)) = (lifted, self.from) {
            raw.events.retain(|e| !matches!(e, Event::PointerGone));
            self.hint = Hint::Lifted(at);
        }
        match &mut self.hint {
            Hint::Over if !touched => {
                raw.events.push(Event::PointerGone);
                self.hint = Hint::Off;
            }
            Hint::Resting(at, since, moves) if *moves > 0 && now >= *since + HINT_AFTER => {
                *moves -= 1;
                raw.events.push(Event::PointerMoved(*at + egui::vec2(f32::from(*moves % 2), 0.0)));
            }
            _ => {}
        }
    }

    /// Called at the end of a frame: a tap that pressed nothing shows the hint of what is there.
    pub fn end_frame(&mut self, ctx: &egui::Context) {
        if let Hint::Lifted(at) = self.hint {
            // Text that can be selected counts a tap as a click too, but does nothing with it.
            let acts = |e: &OutputEvent| matches!(e, OutputEvent::Clicked(w) if w.typ != egui::WidgetType::Label);
            let pressed = ctx.output(|o| o.events.iter().any(acts)) || ctx.memory(|m| m.any_popup_open());
            self.hint = if pressed { Hint::Over } else { Hint::Resting(at, ctx.input(|i| i.time), 5) };
        }
        let resting = matches!(self.hint, Hint::Resting(..));
        if matches!(self.hint, Hint::Over | Hint::Resting(_, _, 1..)) {
            ctx.request_repaint();
        }
        let delay = if resting { 0.05 } else { egui::style::Interaction::default().tooltip_delay };
        if ctx.style().interaction.tooltip_delay != delay {
            ctx.style_mut(|s| s.interaction.tooltip_delay = delay);
        }
    }
}

/// `Ui::link` with room for a finger.
pub fn link(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    link_if(ui, true, text)
}

/// [`link`], greyed out where `enabled` is false.
pub fn link_if(ui: &mut Ui, enabled: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    if !on() {
        return ui.add_enabled(enabled, egui::Link::new(text));
    }
    let text = text.into().color(ui.visuals().hyperlink_color);
    let pad = std::mem::replace(&mut ui.spacing_mut().button_padding.x, 0.0);
    let r = ui.add_enabled(enabled, egui::Button::new(text).frame(false).wrap().min_size(egui::vec2(48.0, 48.0)));
    ui.spacing_mut().button_padding.x = pad;
    r
}

/// `Ui::hyperlink_to` with room for a finger.
pub fn hyperlink_to(ui: &mut Ui, text: impl Into<egui::WidgetText>, url: impl ToString) -> egui::Response {
    if !on() {
        return ui.hyperlink_to(text, url);
    }
    let r = link(ui, text);
    if r.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
    r
}
