//! Reusable editing widgets. Editors never mutate data directly: they return the
//! new value so the app can record it for undo/redo and change tracking.

use crate::gamepad;
use crate::i18n::{tr, trf};
use crate::theme;
use crate::touch::{self, target};
use eframe::egui::{self, Color32, Response, RichText, Sense, TextEdit, Ui, WidgetText};
use serde_json::{Number, Value};

/// Covers the screen under a dialog or while a file is busy: takes clicks so they don't reach
/// what's behind, without being a stop for Tab.
pub const BLOCK_CLICKS: Sense = Sense { click: true, drag: false, focusable: false };

/// Draws what `add` adds with nearly square corners. A tick box drawn with the theme's round
/// button corners is a circle, the same shape as a radio button, so the two could not be told
/// apart; tick boxes are drawn through this (or [`checkbox`]).
pub fn square<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let old = ui.visuals().widgets.clone();
    let w = &mut ui.visuals_mut().widgets;
    for v in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.rounding = egui::Rounding::ZERO;
    }
    let r = add(ui);
    ui.visuals_mut().widgets = old;
    r
}

/// A number box that is dragged or typed into, drawn dark like the other number boxes
/// (on its own it is filled like a button).
pub fn drag(ui: &mut Ui, w: egui::DragValue<'_>) -> Response {
    let r = boxed(ui, |ui| ui.add(w));
    gamepad::mark(r.id, gamepad::Kind::Number);
    r
}

/// [`drag`] at a fixed size.
pub fn drag_sized(ui: &mut Ui, size: impl Into<egui::Vec2>, w: egui::DragValue<'_>) -> Response {
    let r = boxed(ui, |ui| ui.add_sized(size, w));
    gamepad::mark(r.id, gamepad::Kind::Number);
    r
}

fn boxed<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let old = ui.visuals().widgets.clone();
    let fill = ui.visuals().extreme_bg_color;
    let w = &mut ui.visuals_mut().widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active] {
        v.weak_bg_fill = fill;
        v.bg_fill = fill;
    }
    let r = add(ui);
    ui.visuals_mut().widgets = old;
    r
}

/// Keyboard control for a map that is otherwise dragged and scrolled: while it has the focus the
/// arrow keys move the view (Shift: further) and + and - zoom. Returns how far to move, in screen
/// points, and what to multiply the zoom by. `name` is what a screen reader calls the map.
pub fn map_keys(ui: &mut Ui, resp: &Response, name: &str) -> (egui::Vec2, f32) {
    let (mut pan, mut zoom) = (egui::Vec2::ZERO, 1.0);
    let enabled = resp.enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, enabled, name));
    gamepad::mark(resp.id, gamepad::Kind::Map);
    if !resp.has_focus() {
        return (pan, zoom);
    }
    // The arrows would otherwise move the focus to the next control.
    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
    ui.input(|i| {
        let step = if i.modifiers.shift { 240.0 } else { 60.0 };
        for (key, dir) in [(egui::Key::ArrowLeft, egui::vec2(-1.0, 0.0)), (egui::Key::ArrowRight, egui::vec2(1.0, 0.0)), (egui::Key::ArrowUp, egui::vec2(0.0, -1.0)), (egui::Key::ArrowDown, egui::vec2(0.0, 1.0))] {
            pan += dir * step * i.num_presses(key) as f32;
        }
        zoom *= 1.25f32.powi((i.num_presses(egui::Key::Plus) + i.num_presses(egui::Key::Equals)) as i32 - i.num_presses(egui::Key::Minus) as i32);
    });
    (pan, zoom)
}

/// A one-line text box, as tall as a finger needs on a touch screen.
pub fn line_edit(text: &mut dyn egui::TextBuffer) -> TextEdit<'_> {
    let edit = TextEdit::singleline(text);
    if touch::on() { edit.min_size(egui::vec2(0.0, target())).vertical_align(egui::Align::Center) } else { edit }
}

/// A tick box with a label (see [`square`]).
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: impl Into<WidgetText>) -> Response {
    square(ui, |ui| ui.checkbox(on, text))
}

/// Gives a control the name a screen reader says for it. A control drawn with only an icon glyph
/// (a private-use character of the icon font, which reads as nothing) or a symbol such as × or +

/// needs one; so does a button whose text starts with an icon glyph.
pub fn named(resp: Response, typ: egui::WidgetType, name: &str) -> Response {
    let enabled = resp.enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(typ, enabled, name));
    resp
}

/// True on the first frame a window is drawn after being closed: where its first control takes
/// the keyboard, so Tab starts inside the window instead of behind it.
pub fn just_opened(ctx: &egui::Context, window: &str) -> bool {
    let id = egui::Id::new(("just_opened", window));
    let now = ctx.cumulative_pass_nr();
    let last = ctx.data_mut(|d| {
        let last = d.get_temp::<u64>(id);
        d.insert_temp(id, now);
        last
    });
    last.is_none_or(|l| l + 1 < now)
}

/// A drop-down that tells a screen reader what it is for (egui's names it nothing).
pub trait ComboNamed {
    fn show_named<R>(self, ui: &mut Ui, name: impl AsRef<str>, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<Option<R>>;
}

impl ComboNamed for egui::ComboBox {
    fn show_named<R>(self, ui: &mut Ui, name: impl AsRef<str>, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<Option<R>> {
        let r = self.icon(crate::widgets::down_arrow).show_ui(ui, add);
        named(r.response.clone(), egui::WidgetType::ComboBox, name.as_ref());
        r
    }
}

/// What a drop-down takes beside its text.
pub fn combo_extra(ui: &Ui) -> f32 {
    if touch::on() { 2.0 * ui.spacing().button_padding.x + ui.spacing().icon_width + ui.spacing().icon_spacing + 2.0 } else { 40.0 }
}

/// A drop-down doesn't go to the next line of a wrapped row by itself: does it where one that
/// shows `text` has no room left.
pub fn wrap_combo(ui: &mut Ui, text: &str) {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let need = ui.fonts(|f| f.layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x) + combo_extra(ui);
    if ui.available_size_before_wrap().x < need {
        ui.end_row();
    }
}

/// The drop-down arrow. egui turns it upwards when the list would open above the box, which made
/// the arrows in one column differ with their place on the screen.
pub fn down_arrow(ui: &Ui, rect: egui::Rect, visuals: &egui::style::WidgetVisuals, _open: bool, _side: egui::AboveOrBelow) {
    let r = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width() * 0.7, rect.height() * 0.45));
    ui.painter().add(egui::Shape::convex_polygon(vec![r.left_top(), r.right_top(), r.center_bottom()], visuals.fg_stroke.color, egui::Stroke::NONE));
}

/// A small frameless button that shows only an icon (or `fallback` text without the icon font):
/// `name` is what a screen reader says for it, and `tip` shows on hover.
pub fn icon_button(ui: &mut Ui, glyph: RichText, name: &str, tip: &str) -> Response {
    let btn = egui::Button::new(glyph).frame(false).min_size(egui::vec2(target(), target()));
    named(ui.add(btn), egui::WidgetType::Button, name).on_hover_text(tip)
}

/// Buttons come in two sizes. The normal one (`ui.button`, `interact_size` tall) is for an
/// action that stands on its own. This small one is for an action that belongs to a row or a
/// header beside it (Revert on a change, Close and Copy as text over the Changes list, Dismiss
/// on the note strip): body text, [`target`] tall, narrower padding.
pub fn small_button(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    ui.add(small(text))
}

/// The small button of [`small_button`], to add with `add_enabled` and the like.
pub fn small(text: impl Into<WidgetText>) -> egui::Button<'static> {
    egui::Button::new(text).small().min_size(egui::vec2(if touch::on() { target() } else { 0.0 }, target()))
}

/// A small button showing a symbol (× + −): at least [`target`] square, named for screen
/// readers (the symbol alone reads as "multiplication sign" and the like), with `tip` on hover.
pub fn symbol_button(ui: &mut Ui, symbol: &str, name: &str, tip: &str) -> Response {
    let btn = egui::Button::new(symbol).small().min_size(egui::vec2(target(), target()));
    named(ui.add(btn), egui::WidgetType::Button, name).on_hover_text(tip)
}

/// iOS-style on/off switch, with the name a screen reader says for it.
pub fn toggle_named(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    // For a finger there is room to tap around the switch, which keeps its usual size.
    let high = if touch::on() { 28.0 } else { (ui.spacing().interact_size.y - 2.0).max(target()) };
    let size = egui::vec2(2.0, 1.0) * high;
    let (rect, mut resp) = ui.allocate_exact_size(size.max(egui::Vec2::splat(target())), Sense::click());
    let rect = egui::Rect::from_center_size(rect.center(), size);
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let enabled = resp.enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, *on, name));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(resp.id, *on);
        let radius = 0.5 * rect.height();
        // Off: the button grey, with the edge and grey knob below so it shows in both themes.
        let off_fill = ui.visuals().widgets.inactive.bg_fill;
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        let on_fill = theme::fg(ui, theme::accent());
        let fill = Color32::from_rgb(mix(off_fill.r(), on_fill.r()), mix(off_fill.g(), on_fill.g()), mix(off_fill.b(), on_fill.b()));
        ui.painter().rect_filled(rect, radius, fill);
        // Off, the track gets an edge and a grey knob so the switch stands out from the panel.
        let edge = theme::edge_color(theme::Look::of(ui.visuals()));
        if t < 1.0 {
            ui.painter().rect_stroke(rect, radius, egui::Stroke::new(1.0_f32, edge.gamma_multiply(1.0 - t)));
        }
        // On, the knob takes the panel's colour: dark on gold, light on the light theme's dark gold.
        let on_knob = ui.visuals().panel_fill;
        let knob = Color32::from_rgb(mix(edge.r(), on_knob.r()), mix(edge.g(), on_knob.g()), mix(edge.b(), on_knob.b()));
        let cx = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        ui.painter().circle_filled(egui::pos2(cx, rect.center().y), radius - 3.0, knob);
    }
    resp
}

/// A toggle switch with a clickable label. Returns true when flipped.
pub fn labeled_toggle(ui: &mut Ui, on: &mut bool, text: &str, tip: &str) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let mut changed = toggle_named(ui, on, text).on_hover_text(tip).changed();
        let label = if touch::on() { ui.add(egui::Button::new(text).frame(false).wrap().min_size(egui::Vec2::splat(target()))) } else { ui.add(egui::Label::new(text).sense(Sense::click())) };
        if label.on_hover_text(tip).clicked() {
            *on = !*on;
            changed = true;
        }
        changed
    })
    .inner
}

/// An icon followed by text.
pub fn icon_text(ui: &Ui, icon: &str, text: &str) -> WidgetText {
    icon_text_colored(ui, icon, text, ui.visuals().text_color())
}

pub fn icon_text_colored(ui: &Ui, icon: &str, text: &str, color: Color32) -> WidgetText {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    // The two fonts have different line heights: centre each in the line, or the icon sits
    // at the bottom of it, below the words.
    let part = |font| egui::TextFormat { valign: egui::Align::Center, ..egui::TextFormat::simple(font, color) };
    job.append(icon, 0.0, part(egui::FontId::new(font.size - 1.0, theme::icons_family())));
    if !text.is_empty() {
        job.append(text, 6.0, part(font));
    }
    job.into()
}

/// "Label: text" as one wrapping paragraph. Two labels in `horizontal_wrapped` put the
/// text's second line a row's height below its first, further apart than the rest.
pub fn label_text(ui: &mut Ui, label: &str, text: &str, weak: bool) -> Response {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let strong = ui.visuals().strong_text_color();
    let rest = if weak { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
    let mut job = egui::text::LayoutJob::default();
    job.append(label, 0.0, egui::TextFormat::simple(font.clone(), strong));
    job.append(text, 6.0, egui::TextFormat::simple(font, rest));
    job.wrap.max_width = ui.available_width();
    // Laid out here, not by the label: in a justified layout (the Find saves details) a label
    // spreads each line to the full width, letter by letter when a line holds one word.
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.add(egui::Label::new(galley))
}

pub fn icon(glyph: &str) -> RichText {
    RichText::new(glyph).family(theme::icons_family())
}

fn escape_breaks(s: &str) -> String {
    s.replace('\n', "\u{21A9}").replace('\r', "\u{00B6}")
}

fn unescape_breaks(s: &str) -> String {
    s.replace('\u{21A9}', "\n").replace('\u{00B6}', "\r")
}

/// Parse user input for a number in the interface language's way of writing numbers, keeping
/// integers as integers. `None` for anything that can't be read without guessing.
pub fn parse_number(text: &str, integer: bool) -> Option<Value> {
    crate::number_input::parse_in(text, integer, crate::number_input::locale())
}

pub fn display(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => (if *b { tr("On") } else { tr("Off") }).into(),
        Value::Null => tr("empty").into(),
        Value::Array(a) => format!("list of {}", a.len()),
        Value::Object(m) => format!("group of {}", m.len()),
    }
}

/// [`display`] for showing to the user: whole numbers with their digits grouped and decimals
/// in full with the language's mark, so that two values that differ never read the same. Searching compares against
/// [`display`], which stays as the file has it.
pub fn display_shown(v: &Value) -> String {
    match v {
        Value::Number(n) if n.is_f64() => crate::number_input::edit_text(n, crate::number_input::locale()),
        Value::Number(n) => number_shown(n),
        Value::Array(a) => trf("list of {0}", &[&a.len()]),
        Value::Object(m) => trf("group of {0}", &[&m.len()]),
        other => display(other),
    }
}

thread_local! {
    static PLAIN_AT: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) };
}

/// The values of the open save that are years or other plain numbers, by pointer (a `*` step
/// stands for any key): shown without digit groups wherever they come up.
pub fn set_plain(pointers: Vec<String>) {
    PLAIN_AT.with(|p| *p.borrow_mut() = pointers);
}

pub(crate) fn is_plain(ptr: &str) -> bool {
    PLAIN_AT.with(|p| p.borrow().iter().any(|a| crate::game_ui::simple::picks::fits(a, ptr, &Value::Null)))
}

/// [`display_shown`] for the value at `ptr`.
pub fn shown_at(ptr: &str, v: &Value) -> String {
    crate::number_input::plain(is_plain(ptr), || display_shown(v))
}

pub fn type_name(v: &Value) -> &'static str {
    match v {
        Value::String(_) => "text",
        Value::Number(n) if n.as_i64().is_some() || n.as_u64().is_some() => "whole number",
        Value::Number(_) => "decimal",
        Value::Bool(_) => "on/off",
        Value::Null => "empty",
        _ => "",
    }
}

/// Editor for a scalar value. Returns `Some(new)` when the user changed it.
/// A drop-down for fields with a fixed list of values (Pokémon, items, moves…),
/// with a filter box so long lists stay usable.
pub fn choice_editor(ui: &mut Ui, id_src: &str, current: &str, list: &[String], width: f32) -> Option<Value> {
    choice_editor_named(ui, id_src, current, list, width, "")
}

/// Whether the choices in `list` are shown translated: plain words such as "Easy" and "Hard" are,
/// while a game's own names stay as they are even where a few match a word of the editor.
pub fn choices_in_words(list: &[String]) -> bool {
    list.len() <= 100 && crate::i18n::mostly_known(list.iter().map(String::as_str))
}

/// How the choice `name` reads on screen. An empty place is the editor's own word for it, so it is
/// translated in any list.
pub fn choice_text(name: &str, in_words: bool) -> &str {
    if in_words || matches!(name, "(empty)" | "(none)" | "Empty" | "Empty slot" | "None" | "Nothing" | "All done") {
        crate::i18n::tr_any(name)
    } else {
        name
    }
}

/// `choice_editor` whose drop-down is named `name` for a screen reader (the field it sets).
pub fn choice_editor_named(ui: &mut Ui, id_src: &str, current: &str, list: &[String], width: f32, name: &str) -> Option<Value> {
    let mut out = None;
    let id = ui.make_persistent_id(("choice", id_src));
    let fid = id.with("filter");
    let in_words = choices_in_words(list);
    let shown = choice_text(current, in_words);
    let (mut text, mut width) = (WidgetText::from(shown), width.min(260.0));
    if touch::on() {
        // A long choice goes to a line of its own, and is cut short where even that is too narrow.
        if ui.layout().main_wrap() {
            wrap_combo(ui, &shown);
        }
        // (A table's cell doesn't know how wide it will be: there the width asked for is the most.)
        let room = ui.available_size_before_wrap().x;
        let most = if room >= 120.0 { room } else { width.max(120.0) };
        width = width.min(most);
        let mut job = egui::text::LayoutJob::simple_singleline(shown.to_string(), egui::TextStyle::Button.resolve(ui.style()), Color32::PLACEHOLDER);
        job.wrap = egui::text::TextWrapping::truncate_at_width(most - combo_extra(ui));
        text = ui.fonts(|f| f.layout_job(job)).into();
    }
    let combo = egui::ComboBox::from_id_salt(id).selected_text(text).width(width).height(CHOICE_POPUP_HEIGHT).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
        let before = ui.data(|d| d.get_temp::<String>(fid)).unwrap_or_default();
        let mut filter = before.clone();
        let r = ui.add(line_edit(&mut filter).hint_text(tr("Type to filter…")).desired_width(f32::INFINITY));
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let f = filter.trim().to_lowercase();
        let shown: Vec<&String> = list.iter().filter(|n| f.is_empty() || n.to_lowercase().contains(&f) || choice_text(n, in_words).to_lowercase().contains(&f)).collect();
        // The rows get a fixed-height box of their own (the filter box stays outside it), so the
        // list keeps one readable size however few rows match, and goes back to the top when the
        // filter changes instead of keeping an offset that no longer fits the shorter list.
        let row_h = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let box_h = (list.len() as f32 * row_h).min(CHOICE_LIST_HEIGHT);
        let mut area = egui::ScrollArea::vertical().id_salt(id.with("rows")).auto_shrink([false, false]).min_scrolled_height(box_h).max_height(box_h);
        if filter != before {
            area = area.vertical_scroll_offset(0.0);
        }
        let out_area = area.show_rows(ui, ui.spacing().interact_size.y, shown.len(), |ui, range| {
            for i in range {
                let name = shown[i];
                if ui.selectable_label(name == current, choice_text(name, in_words)).clicked() && name != current {
                    out = Some(Value::String(name.clone()));
                }
            }
        });
        gamepad::mark_area(ui, &out_area);
        if out.is_some() {
            filter.clear();
        }
        ui.data_mut(|d| d.insert_temp(fid, filter));
    });
    if !name.is_empty() {
        named(combo.response, egui::WidgetType::ComboBox, &if current.is_empty() || current == name { name.to_string() } else { format!("{name}: {current}") });
    }
    out
}

/// Height of a choice drop-down's list, and of the pop-up that holds it plus the filter box.
const CHOICE_LIST_HEIGHT: f32 = 300.0;
const CHOICE_POPUP_HEIGHT: f32 = 380.0;

thread_local! {
    static COMPACT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static NO_STEPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    static STEPPERS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static NO_MAX: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The window width from which a number box has its −/+ and its limit beside it.
const WIDE: f32 = 520.0;

/// Whether the window is too narrow for −/+ and limits beside number boxes.
pub fn narrow(ui: &Ui) -> bool {
    ui.ctx().screen_rect().width() < WIDE
}

/// The room to keep free beside a number box for its −/+, and on a touch screen for Max and for
/// the button that takes a change back.
pub fn beside_box(ui: &Ui) -> f32 {
    // A limit of up to five figures; the word is the wider line in most languages.
    beside_box_up_to(ui, "99999")
}

/// `beside_box` with the room for a Max button that names `limit`.
pub fn beside_box_up_to(ui: &Ui, limit: &str) -> f32 {
    // A phone has one of them (see `editor_body`), a touch screen with more room has them all.
    if !touch::on() {
        return 84.0;
    }
    let max = max_width(ui, limit) + 24.0;
    if narrow(ui) { max.max(84.0) } else { max + 132.0 }
}

/// Runs `f` with boxes that offer no Max of their own (the minutes of a play time).
pub fn without_max<R>(f: impl FnOnce() -> R) -> R {
    let before = NO_MAX.replace(true);
    let r = f();
    NO_MAX.set(before);
    r
}

thread_local! {
    static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tells the number boxes that a save or an open is under way (or the save review is up):
/// quick maths still being typed is then dropped instead of applied, so it can't change the
/// file while it is written or swap in a value from the file that was open before.
pub fn set_busy(busy: bool) {
    BUSY.with(|c| c.set(busy));
}

fn busy() -> bool {
    BUSY.with(|c| c.get())
}

/// Runs `f` with −/+ buttons kept even on a phone-width screen, for boxes that have the room
/// (a header tile, an attribute line).
pub fn with_steppers<R>(f: impl FnOnce() -> R) -> R {
    STEPPERS.with(|c| c.set(true));
    let r = f();
    STEPPERS.with(|c| c.set(false));
    r
}

/// Whether a whole number gets −/+ buttons: small ones do, big ones (experience, gold) are typed.
pub fn steps(n: &Value) -> bool {
    n.as_i64().is_some_and(|i| i.unsigned_abs() <= STEP_MAX)
}

const STEP_MAX: u64 = 5000;

/// Whether the limit of a number goes on a line of its own, under the box.
fn limit_goes_below(ui: &Ui) -> bool {
    narrow(ui) && !touch::on() && !COMPACT.get()
}

/// Whether the box of `v` has its limit under it, which makes its row taller.
pub fn limit_below(ui: &Ui, tree: Option<&crate::tree::TreeDoc>, ptr: &str, v: &Value, most: Option<i64>) -> bool {
    limit_goes_below(ui) && !NO_MAX.get() && v.is_number() && cap(tree, ptr, most).is_some_and(|hi| v.as_f64() <= hi.as_f64())
}

/// Runs `f` with number boxes drawn without their −/+ buttons, but with the most they take
/// (for a table column where only some values are small enough for them).
pub fn without_steps<R>(f: impl FnOnce() -> R) -> R {
    let before = NO_STEPS.replace(true);
    let r = f();
    NO_STEPS.set(before);
    r
}

/// Runs `f` with the −/+ buttons of its number boxes, or without any where `on` is false (a list
/// with one big number in it; see `GameCtx::step_together`).
pub fn steps_if<R>(on: bool, f: impl FnOnce() -> R) -> R {
    if on { f() } else { without_steps(f) }
}

/// Whether the most a field takes is small enough for −/+ buttons.
pub fn cap_steps(tree: Option<&crate::tree::TreeDoc>, ptr: &str, most: Option<i64>) -> bool {
    cap(tree, ptr, most).map_or(true, |hi| hi.as_f64() <= Some(STEP_MAX as f64))
}

/// Runs `f` with number boxes drawn without −/+ buttons or limits (for tight tables).
pub fn compact<R>(f: impl FnOnce() -> R) -> R {
    let before = COMPACT.replace(true);
    let r = f();
    COMPACT.set(before);
    r
}

/// What the editors may offer beyond typing: the format's accepted range, the opened
/// value (for Revert) and the name to copy. All optional.
#[derive(Default, Clone, Copy)]
pub struct EditOpts<'a> {
    pub tree: Option<&'a crate::tree::TreeDoc>,
    pub baseline: Option<&'a Value>,
    pub name: Option<&'a str>,
    /// What a screen reader says for the controls when there's no `name` to copy.
    pub spoken: Option<&'a str>,
    /// The kind of save ("Elden Ring character"), to pick risk notes.
    pub kind: Option<&'a str>,
    /// Offer "Show in Tree" in the right-click menu.
    pub show_in_tree: bool,
    /// Draw a one-click reset beside a changed value (screens whose rows have no revert of their own).
    pub reset_button: bool,
    /// The most the game allows here, where the save itself has no such limit.
    pub most: Option<i64>,
}

/// An editor's result: the new value if it changed, and whether "Show in Tree" was chosen.
#[derive(Default)]
pub struct EditOut {
    pub edit: Option<Value>,
    pub go_to_tree: bool,
}

/// A typed number pulled back into the range the format accepts, so a value can never go
/// outside it (the typing box keeps what was typed; the save gets the nearest allowed value).
/// The end of the range comes back as the same kind of number as `v`, so a float field
/// pulled to a whole-number limit stays a float.
pub fn clamp_to(range: Option<(Value, Value)>, v: Value) -> Value {
    let Some((lo, hi)) = range else { return v };
    let (Some(x), Some(l), Some(h)) = (v.as_f64(), lo.as_f64(), hi.as_f64()) else { return v };
    if x < l {
        same_kind(&v, lo)
    } else if x > h {
        same_kind(&v, hi)
    } else {
        v
    }
}

/// The range of the field at `ptr`: what the save takes, up to the most the game allows where
/// that is known. A number that is already past it, now or in the opened file, stays allowed.
fn range_of(opts: &EditOpts, ptr: &str, v: &Value) -> Option<(Value, Value)> {
    let own = opts.tree.and_then(|t| t.range(ptr));
    let Some(most) = opts.most else { return own };
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok());
    let held = [Some(v), opts.baseline.and_then(|b| b.pointer(ptr))].into_iter().flatten().filter(|v| number(v).is_some());
    let (mut lo, mut hi) = (Value::from(0), Value::from(most));
    for v in held {
        let x = number(v).unwrap_or_default();
        let v = if v.is_number() { v.clone() } else { Value::from(x) };
        if Some(x) < lo.as_f64() {
            lo = v.clone();
        }
        if Some(x) > hi.as_f64() {
            hi = v;
        }
    }
    Some(match own {
        Some((l, h)) => (l, if h.as_f64() < hi.as_f64() { h } else { hi }),
        None => (lo, hi),
    })
}

/// `v` as the same kind of number as `template`: a whole number for a float field becomes a
/// float, and a float with no fraction for a whole-number field becomes whole. Anything else
/// (not numbers, a fraction for a whole-number field) comes back as it is.
pub fn same_kind(template: &Value, v: Value) -> Value {
    let (Value::Number(t), Value::Number(n)) = (template, &v) else { return v };
    let t_whole = t.is_i64() || t.is_u64();
    let n_whole = n.is_i64() || n.is_u64();
    if !t_whole && n_whole {
        return n.as_f64().and_then(Number::from_f64).map(Value::Number).unwrap_or(v);
    }
    if t_whole && !n_whole {
        if let Some(f) = n.as_f64().filter(|f| f.fract() == 0.0) {
            if f >= i64::MIN as f64 && f < i64::MAX as f64 {
                return Value::from(f as i64);
            }
            if f >= 0.0 && f < u64::MAX as f64 {
                return Value::from(f as u64);
            }
        }
    }
    v
}

/// `v` moved by `steps` whole units (the step of the -/+ buttons is 1; decimal fields use 1 too),
/// pulled into the field's range. `None` if the result can't be stored as a number.
fn step_number(v: &Value, steps: i64, range: Option<(Value, Value)>) -> Option<Value> {
    let nv = if let Some(i) = v.as_i64() {
        Value::from(i.saturating_add(steps))
    } else if let Some(u) = v.as_u64() {
        let x = i128::from(u) + i128::from(steps);
        Value::from(u64::try_from(x.max(0)).unwrap_or(u64::MAX))
    } else {
        serde_json::Number::from_f64(v.as_f64()? + steps as f64).map(Value::Number)?
    };
    Some(clamp_to(range, nv))
}

fn copy_form(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The right-click menu of a value: copy, range shortcuts, revert, show in Tree.
fn value_menu(resp: &Response, ptr: &str, v: &Value, editable: bool, opts: &EditOpts, out: &mut EditOut) {
    resp.context_menu(|ui| {
        if ui.button(tr("Copy value")).clicked() {
            ui.ctx().copy_text(copy_form(v));
            ui.close_menu();
        }
        if let Some(n) = opts.name {
            if ui.button(tr("Copy name")).clicked() {
                ui.ctx().copy_text(n.to_string());
                ui.close_menu();
            }
        }
        if !ptr.is_empty() && ui.button(tr("Copy path")).clicked() {
            ui.ctx().copy_text(ptr.to_string());
            ui.close_menu();
        }
        if editable {
            if let Some((lo, hi)) = range_of(opts, ptr, v).map(|(lo, hi)| (same_kind(v, lo), same_kind(v, hi))) {
                ui.separator();
                if &hi != v && ui.button(trf("Set to maximum ({0})", &[&display(&hi)])).on_hover_text(tr("The largest value this field accepts")).clicked() {
                    out.edit = Some(hi);
                    ui.close_menu();
                }
                if &lo != v && ui.button(trf("Set to minimum ({0})", &[&display(&lo)])).on_hover_text(tr("The smallest value this field accepts")).clicked() {
                    out.edit = Some(lo);
                    ui.close_menu();
                }
            }
            if let Some(orig) = opts.baseline.and_then(|b| b.pointer(ptr)).filter(|o| *o != v) {
                ui.separator();
                if ui.button(trf("Revert to original ({0})", &[&display(orig)])).clicked() {
                    out.edit = Some(orig.clone());
                    ui.close_menu();
                }
            }
        }
        if opts.show_in_tree && !ptr.is_empty() {
            ui.separator();
            if ui.button(tr("Show in Tree")).clicked() {
                out.go_to_tree = true;
                ui.close_menu();
            }
        }
    });
}

/// The one-click reset beside a value that differs from the opened file: returns the original.
pub fn reset_button(ui: &mut Ui, ptr: &str, v: &Value, editable: bool, opts: &EditOpts) -> Option<Value> {
    if !editable || !opts.reset_button {
        return None;
    }
    let orig = opts.baseline.and_then(|b| b.pointer(ptr)).filter(|o| *o != v)?;
    let r = ui
        .add(egui::Button::new(RichText::new("\u{21A9}").color(crate::theme::fg(ui, crate::theme::MODIFIED))).frame(false).small().min_size(if touch::on() { egui::Vec2::splat(target()) } else { egui::Vec2::ZERO }))
        .on_hover_text(trf("Reset to the original value ({0})", &[&display(orig)]));
    r.clicked().then(|| orig.clone())
}

/// The range a number field accepts when it is a real limit, not only what its storage type
/// can hold. The ranges come from the format's own checks, which report a type's range and a
/// real cap the same way, so a range that is exactly an integer or float type's whole range
/// is taken for the type's.
pub fn real_cap(opts: &EditOpts, ptr: &str) -> Option<(Value, Value)> {
    opts.tree.filter(|t| !t.no_known_limit(ptr)).and_then(|t| t.range(ptr)).filter(|(lo, hi)| !crate::number_input::is_type_range(lo, hi))
}

/// The limit shown faintly after a field's box ("9,999"), with its value: none for a type's own
/// range, an on/off field kept as 0 or 1, or a limit so high that it only keeps the number
/// inside its field ("999,999,999"). Screens that lay out columns of fields measure it.
pub fn cap_shown(tree: Option<&crate::tree::TreeDoc>, ptr: &str, most: Option<i64>) -> Option<(Value, String)> {
    let hi = cap(tree, ptr, most)?;
    let text = match &hi {
        // A whole-number limit of a decimal field reads like any other ("/ 9,999,999").
        Value::Number(h) if h.as_f64().is_some_and(|f| f.fract() == 0.0 && f.abs() < 1e15) && !(h.is_i64() || h.is_u64()) => {
            number_shown(&serde_json::Number::from(h.as_f64().unwrap_or_default() as i64))
        }
        Value::Number(h) => number_shown(h),
        other => display(other),
    };
    Some((hi, text))
}

/// The limit [`cap_shown`] shows.
fn cap(tree: Option<&crate::tree::TreeDoc>, ptr: &str, most: Option<i64>) -> Option<Value> {
    let own = tree.filter(|t| !t.no_known_limit(ptr)).and_then(|t| t.range(ptr)).filter(|(lo, hi)| !crate::number_input::is_type_range(lo, hi));
    let (lo, hi) = match (own, most) {
        (Some((lo, hi)), Some(most)) if hi.as_f64() > Some(most as f64) => (lo, Value::from(most)),
        (Some(own), _) => own,
        (None, most) => (Value::from(0), Value::from(most?)),
    };
    // A hundred million and up only keeps a number inside its type; the game has no such limit.
    let game_limit = hi.as_f64().is_some_and(|h| h > 1.0 && h < 1e8 && h != f64::from(i16::MAX));
    (game_limit && (most.is_some() || !crate::number_input::is_bit_width(&lo, &hi))).then_some(hi)
}

/// How a number reads in a box that is not being typed in: whole numbers from 1,000 up with
/// their digits grouped by the interface language's separator, decimals rounded. Display only.
pub fn number_shown(n: &serde_json::Number) -> String {
    let plain = number_text(n);
    if n.is_i64() || n.is_u64() {
        crate::number_input::group_digits(&plain, crate::number_input::group_separator())
    } else {
        // Decimals with the language's own mark ("2,5" in German), as the box shows them while typing.
        // Long ones are rounded ("253,462.42", "57.14", "0.1469"); the box has them all when typed in.
        let loc = crate::number_input::locale();
        let Some(x) = n.as_f64().filter(|x| x.is_finite() && x.abs() < 1e15) else {
            return crate::number_input::edit_text(n, loc);
        };
        let rounded = if x.abs() >= 1.0 { format!("{x:.2}") } else { format!("{x:.4}") };
        let rounded = rounded.trim_end_matches('0').trim_end_matches('.');
        // A value too small for four decimals keeps them all: it must not read as 0.
        if x != 0.0 && matches!(rounded, "0" | "-0") {
            return crate::number_input::edit_text(n, loc);
        }
        let (whole, part) = rounded.split_once('.').unwrap_or((rounded, ""));
        let whole = crate::number_input::group_digits(whole, loc.group);
        if part.is_empty() { whole } else { format!("{whole}{}{part}", loc.decimal) }
    }
}

/// Whether [`number_shown`] leaves out decimals the number has.
fn rounds(n: &serde_json::Number) -> bool {
    let group = crate::number_input::locale().group;
    n.is_f64() && number_shown(n).replace(group, "") != display_shown(&Value::Number(n.clone())).replace(group, "")
}

/// Hover text for a value: the range the save file accepts (numbers) and a risk note.
pub fn hover_extra(opts: &EditOpts, ptr: &str, v: &Value) -> Option<String> {
    let mut lines: Vec<String> = vec![];
    if let Value::Number(n) = v {
        // A rounded decimal in full.
        if rounds(n) {
            lines.push(display_shown(v));
        }
        // Only a real limit: a storage type's range is noise ("-2147483648 to 2147483647").
        let own = real_cap(opts, ptr);
        if let Some(most) = opts.most.filter(|&m| !own.as_ref().is_some_and(|(_, hi)| hi.as_f64() < Some(m as f64))) {
            let most = display(&Value::from(most));
            lines.push(if touch::on() { trf("The most the game allows is {0}.", &[&most]) } else { trf("The most the game allows is {0}. Right-click for Max.", &[&most]) });
        } else if let Some((lo, hi)) = own {
            let (lo, hi) = (display(&lo), display(&hi));
            lines.push(if touch::on() {
                trf("The save file accepts {0} to {1} (the game may expect less).", &[&lo, &hi])
            } else {
                trf("The save file accepts {0} to {1} (the game may expect less). Right-click for Max.", &[&lo, &hi])
            });
        } else if opts.tree.is_some_and(|t| t.no_known_limit(ptr) || t.range(ptr).is_some_and(|(_, hi)| hi == i32::MAX)) {
            lines.push(tr("The game's own limit isn't known. Very high numbers may cause trouble in the game.").into());
        }
    }
    if let Some(orig) = opts.baseline.and_then(|b| b.pointer(ptr)).filter(|o| *o != v) {
        lines.push(trf("Original value: {0}", &[&display(orig)]));
    }
    if let Some(note) = opts.kind.and_then(|k| crate::risks::note_for(k, opts.tree, opts.most, ptr, v)) {
        lines.push(trf("Note: {0}", &[&crate::i18n::tr_any(note)]));
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// `value_editor` with the right-click menu and range hint (`id_src` is the value's pointer).
pub fn value_editor_ex(ui: &mut Ui, id_src: &str, v: &Value, editable: bool, width: f32, opts: &EditOpts) -> EditOut {
    crate::number_input::plain(is_plain(id_src), || value_editor_in(ui, id_src, v, editable, width, opts))
}

fn value_editor_in(ui: &mut Ui, id_src: &str, v: &Value, editable: bool, width: f32, opts: &EditOpts) -> EditOut {
    let mut out = EditOut::default();
    let (edit, resp) = editor_body(ui, id_src, v, editable, width, opts);
    out.edit = edit;
    if out.edit.is_none() {
        out.edit = reset_button(ui, id_src, v, editable, opts);
    }
    if let Some(r) = resp {
        value_menu(&r, id_src, v, editable, opts, &mut out);
    }
    out
}

/// A play time as hours and minutes, for a value that counts units of `per` seconds. What the
/// save keeps beyond the minute stays as it is.
pub fn time_editor(ui: &mut Ui, id_src: &str, v: &Value, per: f64, opts: &EditOpts) -> EditOut {
    let mut out = EditOut::default();
    let (hours, mins) = crate::play_time::split(v.as_f64().unwrap_or(0.0), per);
    let range = range_of(opts, id_src, v);
    let most = range.as_ref().and_then(|(_, hi)| hi.as_f64()).map_or(1e9, |hi| (hi * per).min(1e9));
    let parts = [(hours, 60, time_box(0), (most / 3600.0) as i64, "h"), (mins, 1, time_box(1), 59, "m")];
    let parts = if crate::play_time::hours_only(v, per) { &parts[..1] } else { &parts[..] };
    time_boxes(ui, |ui, i| {
        let Some(&(n, weight, width, most, id)) = parts.get(i) else { return false };
        let part = EditOpts { most: Some(most), name: opts.name, spoken: opts.spoken, ..Default::default() };
        let (edit, resp) = without_max(|| compact(|| editor_body(ui, &format!("{id_src}#{id}"), &Value::from(n), true, width, &part)));
        if let Some(new) = edit.and_then(|e| e.as_i64()) {
            out.edit = Some(clamp_to(range.clone(), crate::play_time::plus(v, per, (new - n) * weight)));
        }
        if let Some(r) = resp {
            value_menu(&r, id_src, v, true, opts, &mut out);
        }
        true
    });
    if out.edit.is_none() {
        out.edit = reset_button(ui, id_src, v, true, opts);
    }
    out
}

/// How wide the box of the hours (0) and of the minutes (1) is.
pub fn time_box(i: usize) -> f32 {
    let w = [44.0, 32.0][i];
    // With the margin inside its edge as wide as a finger needs.
    if touch::on() { f32::max(w, 40.0) } else { w }
}

/// The width `time_boxes` takes with boxes of `time_box`.
pub fn time_width(ui: &Ui) -> f32 {
    let font = ui.style().override_font_id.clone().unwrap_or_else(|| theme::font(theme::size::PANEL));
    let words: f32 = crate::play_time::words().into_iter().filter(|w| !w.is_empty()).map(|w| ui.fonts(|f| f.layout_no_wrap(w, font.clone(), Color32::WHITE).size().x) + 4.0).sum();
    // Each box has a margin inside its edge on both sides.
    words + time_box(0) + time_box(1) + 4.0 + 20.0
}

/// Draws the box of the hours (0) and of the minutes (1) with this language's words around them.
/// `add` says whether there is such a box.
pub fn time_boxes(ui: &mut Ui, mut add: impl FnMut(&mut Ui, usize) -> bool) {
    let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 4.0);
    let [before, between, after] = crate::play_time::words();
    let word = |ui: &mut Ui, w: &str| {
        if !w.is_empty() {
            ui.label(w);
        }
    };
    word(ui, &before);
    add(ui, 0);
    word(ui, &between);
    if add(ui, 1) {
        word(ui, &after);
    }
    ui.spacing_mut().item_spacing.x = gap;
}

/// A value's typing box, named after the value for screen readers (its name is a separate label).
fn name_box(resp: Response, opts: &EditOpts) -> Response {
    match opts.name.or(opts.spoken) {
        Some(n) if !n.is_empty() => named(resp, egui::WidgetType::TextEdit, n),
        _ => resp,
    }
}

/// An Unreal enum value without its type: "EDifficulty::Easy" is "Easy". Other text stays.
fn without_enum(text: &str) -> &str {
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    match text.split_once("::") {
        Some((kind, value)) if kind.starts_with('E') && word(kind) && word(value) => value,
        _ => text,
    }
}

/// The thing an Unreal asset path names: "/Game/Weapon/BP_Pistol.BP_Pistol_C" is "Pistol".
fn asset_name(text: &str) -> Option<String> {
    let (_, name) = text.strip_prefix("/Game/")?.rsplit_once('.')?;
    let name = name.strip_suffix("_C").unwrap_or(name);
    let name = name.strip_prefix("BP_").unwrap_or(name).replace('_', " ");
    (!name.trim().is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == ' ')).then_some(name)
}

/// The width of the lock before a value that can't be changed, with the space after it.
pub const LOCK_W: f32 = 14.0;

/// A value that can't be changed: a small lock and muted text. Pointing at it says why; on a
/// touch screen, so does a tap.
pub fn read_only(ui: &mut Ui, text: &str, why: &str) -> Response {
    // A long line goes on below instead of running out of the window; a narrow cell scrolls.
    let room = ui.available_width() - LOCK_W;
    let font = ui.style().override_font_id.clone().unwrap_or_else(|| egui::TextStyle::Body.resolve(ui.style()));
    let long = room >= 130.0 && ui.fonts(|f| f.layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x) > room;
    let color = theme::dim(ui);
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (lock, mark) = ui.allocate_exact_size(egui::vec2(LOCK_W - 4.0, 12.0), egui::Sense::hover());
            paint_lock(ui.painter(), lock, color);
            // Tapped, but not stopped at with the Tab key.
            let label = egui::Label::new(RichText::new(text).color(color)).sense(egui::Sense { focusable: false, ..egui::Sense::click() });
            ui.add(if long { label.wrap() } else { label }) | mark
        })
        .inner
        .on_hover_text(why);
    let popup = r.id.with("why");
    // In touch mode a tap shows what pointing shows.
    if r.clicked() && !touch::on() && ui.input(|i| i.has_touch_screen()) {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    egui::popup_below_widget(ui, popup, &r, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(220.0);
        ui.label(why);
    });
    r
}

/// A padlock drawn in lines, so it looks the same with every font.
fn paint_lock(painter: &egui::Painter, at: egui::Rect, color: Color32) {
    let c = at.center();
    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(c.x - 4.0, c.y - 0.5), egui::pos2(c.x + 4.0, c.y + 5.5)), 1.0, color);
    let bow: Vec<egui::Pos2> = std::iter::once(egui::pos2(c.x - 2.5, c.y))
        .chain((0..=8).map(|i| {
            let a = std::f32::consts::PI * (1.0 - i as f32 / 8.0);
            egui::pos2(c.x + 2.5 * a.cos(), c.y - 2.5 - 2.5 * a.sin())
        }))
        .chain(std::iter::once(egui::pos2(c.x + 2.5, c.y)))
        .collect();
    painter.add(egui::Shape::line(bow, egui::Stroke::new(1.3_f32, color)));
}

/// `ui.add_enabled` for a button Tab has to get past: egui drops the focus on a disabled control
/// that could take it, and Tab then starts over at the first menu.
pub fn button_if(ui: &mut egui::Ui, enabled: bool, button: egui::Button) -> egui::Response {
    // On the usual fill of a disabled button the faded text is too faint in the light theme.
    let off = ui.visuals().panel_fill;
    ui.add_enabled(enabled, if enabled { button } else { button.sense(egui::Sense::hover()).fill(off) })
}

/// The limit of a field, faintly after its box ("/ 99"). True when it was clicked, which sets the
/// value to it.
fn limit_text(ui: &mut Ui, text: &str) -> bool {
    let text_shown = RichText::new(format!("/ {text}")).color(theme::dim(ui));
    let r = ui.add(egui::Button::new(text_shown).frame(false).min_size(egui::vec2(target(), 0.0)));
    #[cfg(test)]
    if ui.is_rect_visible(r.rect) {
        crate::layout_check::note_limit(r.rect, text);
    }
    r.on_hover_text(trf("The most this field takes. Click to set it to {0}.", &[&text])).clicked()
}

fn max_lines(ui: &Ui, text: &str) -> (std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>) {
    let lay = |t: &str, size| ui.painter().layout_no_wrap(t.to_string(), theme::font(size), Color32::PLACEHOLDER);
    (lay(tr("Max"), theme::size::BODY), lay(text, theme::size::CAPTION))
}

/// The width of the button with Max and the limit `text` on a touch screen.
pub fn max_width(ui: &Ui, text: &str) -> f32 {
    let (word, number) = max_lines(ui, text);
    (word.size().x.max(number.size().x) + 16.0).max(target())
}

/// The limit of a field as a button for a finger: "Max" over the number. True when it was tapped.
fn max_button(ui: &mut Ui, text: &str, enabled: bool, sense: egui::Sense) -> bool {
    let (word, number) = max_lines(ui, text);
    let r = ui.add_enabled(enabled, egui::Button::new("").sense(sense).min_size(egui::vec2(max_width(ui, text), target())));
    let r = named(r, egui::WidgetType::Button, &trf("Set to maximum ({0})", &[&text]));
    if ui.is_rect_visible(r.rect) {
        let color = if enabled { ui.style().interact(&r).text_color() } else { ui.visuals().weak_text_color() };
        let top = r.rect.center() - egui::vec2(0.0, (word.size().y + number.size().y) / 2.0);
        let below = top + egui::vec2(0.0, word.size().y);
        for (at, line) in [(top, word), (below, number)] {
            ui.painter().galley(at - egui::vec2(line.size().x / 2.0, 0.0), line, color);
        }
    }
    r.on_hover_text(tr("The largest value this field accepts")).clicked()
}

/// [`max_button`] for the box of a tight table, which has no room beside it: in the
/// bottom corner of the window, clear of the boxes around it, for as long as the box is being
/// typed in.
fn max_in_corner(ui: &Ui, id: egui::Id, resp: &Response, text: &str, enabled: bool) -> bool {
    let key = egui::Id::new("touch_max_of");
    let open = ui.data(|d| d.get_temp::<egui::Id>(key)) == Some(id);
    // Tapping the button takes the cursor out of the box; it stays until the finger is up.
    let held = open && ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    if !(resp.has_focus() || held) || !ui.is_rect_visible(resp.rect) {
        if open {
            ui.data_mut(|d| d.remove::<egui::Id>(key));
        }
        return false;
    }
    ui.data_mut(|d| d.insert_temp(key, id));
    // Tab goes from the box to the next one, not to a button that leaves with the cursor.
    let sense = egui::Sense { focusable: false, ..egui::Sense::click() };
    egui::Area::new(id.with("touch_max"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(touch::corner(ui.ctx()))
        .show(ui.ctx(), |ui| egui::Frame::popup(ui.style()).inner_margin(2.0).show(ui, |ui| max_button(ui, text, enabled, sense)).inner)
        .inner
}

fn editor_body(ui: &mut Ui, id_src: &str, v: &Value, editable: bool, width: f32, opts: &EditOpts) -> (Option<Value>, Option<Response>) {
    // With the margin inside its edge as wide as a finger needs.
    let width = if touch::on() { width.max(40.0) } else { width };
    if !editable {
        let why = opts.tree.map(|t| t.read_only_reason(id_src)).filter(|w| !w.is_empty()).unwrap_or_else(|| tr("Read-only: this value can't be edited safely").into());
        let (text, why) = match v {
            Value::Number(n) if n.is_f64() => {
                let (short, full) = (number_shown(n), display_shown(v));
                let why = if rounds(n) { format!("{full}\n{why}") } else { why };
                (short, why)
            }
            _ => {
                let text = display_shown(v);
                // What a reader wrote for a flag or a difficulty of the save, and Unreal's own names
                // for a choice.
                let text = match without_enum(&text) {
                    "No" => tr("No").to_string(),
                    word @ ("Yes" | "None" | "Easy" | "Normal" | "Hard" | "Immune" | "Completed") => crate::i18n::tr_any(word).to_string(),
                    path if asset_name(path).is_some() => asset_name(path).unwrap_or_default(),
                    plain => match plain.strip_prefix("File ").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
                        Some(n) => tr("File {0}").replace("{0}", n),
                        None => plain.to_string(),
                    },
                };
                (text, why)
            }
        };
        return (None, Some(read_only(ui, &text, &why)));
    }
    match v {
        Value::Bool(b) => {
            let mut on = *b;
            let mut r = toggle_named(ui, &mut on, opts.name.or(opts.spoken).unwrap_or_default());
            if let Some(t) = r.hovered().then(|| hover_extra(opts, id_src, v)).flatten() {
                r = r.on_hover_text(t);
            }
            let changed = r.changed();
            ui.label(if on { tr("On") } else { tr("Off") });
            (changed.then_some(Value::Bool(on)), Some(r))
        }
        Value::String(s) => {
            // Line breaks are shown as visible symbols so a one-line box can't
            // mangle multi-line text (e.g. dialogue); they're restored on edit.
            let mut text = escape_breaks(s);
            let id = ui.make_persistent_id(("str", id_src));
            let resp = ui.add_sized([width + 8.0, ui.spacing().interact_size.y], line_edit(&mut text).id(id).vertical_align(egui::Align::Center));
            let resp = name_box(resp, opts);
            let resp = if s.contains(['\n', '\r']) { resp.on_hover_text(tr("\u{21A9} marks a line break (\u{00B6} a carriage return)")) } else { resp };
            let resp = match resp.hovered().then(|| hover_extra(opts, id_src, v)).flatten() {
                Some(t) => resp.on_hover_text(t),
                None => resp,
            };
            (resp.changed().then(|| Value::String(unescape_breaks(&text))), Some(resp))
        }
        Value::Number(n) => {
            let integer = n.as_i64().is_some() || n.as_u64().is_some();
            let id = ui.make_persistent_id(("num", id_src));
            gamepad::mark(id, gamepad::Kind::Number);
            let focused = ui.memory(|m| m.has_focus(id));
            let range = range_of(opts, id_src, v);
            // The typing buffer only lives while the box has focus; otherwise it could
            // resurface stale text after the value changed via −/+, undo or revert.
            if !focused {
                ui.data_mut(|d| d.remove::<String>(id));
            }
            let mut buf = if focused {
                // In the language's style ("2,5" in German), so that it reads back as the same number.
                ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| crate::number_input::edit_text(n, crate::number_input::locale()))
            } else {
                number_shown(n)
            };
            // Up/Down step the value (Shift: 10 steps) through the same path as typing and −/+.
            let mut keyed = None;
            if focused {
                let steps = ui.input_mut(|i| {
                    let mut k = 0i64;
                    for (key, dir) in [(egui::Key::ArrowUp, 1), (egui::Key::ArrowDown, -1)] {
                        while i.consume_key(egui::Modifiers::SHIFT, key) {
                            k += 10 * dir;
                        }
                        while i.consume_key(egui::Modifiers::NONE, key) {
                            k += dir;
                        }
                    }
                    k
                });
                if steps != 0 {
                    let base = parse_number(&buf, integer).unwrap_or_else(|| v.clone());
                    if let Some(nv) = step_number(&base, steps, range.clone()) {
                        buf = match &nv {
                            Value::Number(x) => crate::number_input::edit_text(x, crate::number_input::locale()),
                            other => other.to_string(),
                        };
                        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
                        keyed = Some(nv);
                    }
                }
            }
            // Quick maths (+500, *2, max, 250k) is worked out when the typing is done.
            let maths = focused && crate::number_input::is_quick_maths(&buf);
            let valid = if maths { crate::number_input::quick_maths(&buf, v, integer, range.clone()).is_some() } else { !focused || parse_number(&buf, integer).is_some() };
            // Wide enough for what it holds: a fixed box cut "3270" down to "327".
            let text_w = ui.fonts(|f| f.layout_no_wrap(buf.clone(), egui::TextStyle::Body.resolve(ui.style()), Color32::WHITE).size().x);
            let w = width.min(160.0).max((text_w + 20.0).min(260.0));
            let mut edit = line_edit(&mut buf).id(id).desired_width(w).vertical_align(egui::Align::Center);
            if !valid {
                edit = edit.text_color(theme::fg(ui, theme::ERR));
            }
            // add_sized: a bare desired_width is cut down to what the cell has left (in a grid, a few pixels).
            let size = egui::vec2(w + 8.0, ui.spacing().interact_size.y);
            // The most the field takes, where that is a real limit. Not for on/off fields kept as 0
            // or 1, and a value already past it ("102 / 99") shows that the game's own is higher.
            let limit = (!NO_MAX.get()).then(|| cap_shown(opts.tree, id_src, opts.most)).flatten().filter(|(hi, _)| v.as_f64() <= hi.as_f64());
            let limit = limit.map(|(hi, text)| (same_kind(v, hi), text));
            let mut to_max = false;
            let tight = COMPACT.get();
            let resp = match &limit {
                // In a narrow window it goes on a line of its own, under the box.
                Some((_, text)) if limit_goes_below(ui) => {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let r = ui.add_sized(size, edit);
                        to_max = limit_text(ui, text);
                        r
                    })
                    .inner
                }
                _ => ui.add_sized(size, edit),
            };
            #[cfg(test)]
            if ui.is_rect_visible(resp.rect) {
                crate::layout_check::note_box(resp.rect);
            }
            let mut resp = name_box(resp, opts);
            let mut out = keyed.filter(|nv| nv != v);
            // Only text typed into a box that already had the focus counts: the grouped text
            // shown before ("1.234.567" in German) is never read as a number.
            if resp.changed() && focused {
                ui.data_mut(|d| d.insert_temp(id, buf.clone()));
                if crate::number_input::is_quick_maths(&buf) {
                    // Worked out when the box is left (below), against the value as it was.
                } else if let Some(nv) = parse_number(&buf, integer) {
                    let nv = clamp_to(range.clone(), nv);
                    if nv != *v {
                        out = Some(nv);
                    }
                }
            }
            // Enter or clicking away applies pending quick maths; Escape cancels it, and so does
            // a save or open under way.
            let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape)) || busy();
            if focused && resp.lost_focus() && !cancelled {
                if let Some(nv) = crate::number_input::quick_maths(&buf, v, integer, range.clone()).filter(|nv| nv != v) {
                    out = Some(nv);
                }
            }
            if !valid {
                let first = if integer { tr("Enter a whole number, e.g. 1500") } else { tr("Enter a number, e.g. 2.5") };
                resp = resp.on_hover_text(format!("{first}\n{}", tr("Quick maths works too: +500, *2, /2, 250k, 1.5m, max or min, worked out when you press Enter.")));
            } else if resp.hovered() {
                if let Some(hint) = hover_extra(opts, id_src, v) {
                    resp = resp.on_hover_text(hint);
                }
            }
            // On a phone-width screen the −/+ would be pushed off its edge: type the number instead.
            if integer && !tight && !NO_STEPS.get() && (!narrow(ui) || (STEPPERS.get() && !touch::on())) {
                // Big values (experience, gold) are typed, not stepped.
                if let Some(i) = n.as_i64().filter(|i| i.unsigned_abs() <= STEP_MAX) {
                    let step = ui.input(|inp| if inp.modifiers.ctrl || inp.modifiers.command { 100 } else if inp.modifiers.shift { 10 } else { 1 });
                    // As tall as the number box beside them: small buttons were hard to hit.
                    let side = ui.spacing().interact_size.y.max(target());
                    // No vertical padding: with it the buttons grew taller than the box, and in a
                    // centred row the second one ("+") sat lower than the first.
                    let pad = ui.spacing().button_padding.y;
                    ui.spacing_mut().button_padding.y = 0.0;
                    let tip = &crate::platform::keys(tr("Decrease by 1 (Shift: 10, Ctrl: 100)"));
                    let less = ui.add_sized([side, side], egui::Button::new(egui::RichText::new("\u{2212}").color(theme::fg(ui, theme::accent()))));
                    gamepad::mark(less.id, gamepad::Kind::Skip);
                    if named(less, egui::WidgetType::Button, tip).on_hover_text(tip).clicked() {
                        out = Some(clamp_to(range.clone(), Value::from(i.saturating_sub(step))));
                    }
                    let tip = &crate::platform::keys(tr("Increase by 1 (Shift: 10, Ctrl: 100)"));
                    let more = ui.add_sized([side, side], egui::Button::new(egui::RichText::new("+").color(theme::fg(ui, theme::accent()))));
                    gamepad::mark(more.id, gamepad::Kind::Skip);
                    if named(more, egui::WidgetType::Button, tip).on_hover_text(tip).clicked() {
                        out = Some(clamp_to(range.clone(), Value::from(i.saturating_add(step))));
                    }
                    ui.spacing_mut().button_padding.y = pad;
                }
            }
            if let Some((hi, text)) = &limit {
                to_max |= match (touch::on(), tight) {
                    (true, true) => max_in_corner(ui, id, &resp, text, hi != v),
                    // On a phone the button that takes a change back stands in its place.
                    (true, false) if narrow(ui) && opts.baseline.and_then(|b| b.pointer(id_src)).is_some_and(|o| o != v) => false,
                    (true, false) => max_button(ui, text, hi != v, egui::Sense::click()),
                    (false, false) if !narrow(ui) => limit_text(ui, text),
                    (false, _) => false,
                };
                if to_max && hi != v {
                    out = Some(hi.clone());
                }
            }
            (out, Some(resp))
        }
        Value::Null => {
            (None, Some(read_only(ui, tr("empty"), tr("Read-only: this value can't be edited safely"))))
        }
        _ => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_asset_path_is_shown_as_its_name() {
        assert_eq!(asset_name("/Game/Weapon/Pistol/BP_Pistol.BP_Pistol_C").as_deref(), Some("Pistol"));
        assert_eq!(asset_name("/Game/Maps/Dock_02.Dock_02").as_deref(), Some("Dock 02"));
        assert_eq!(asset_name("/Game/Maps/Dock"), None);
        assert_eq!(asset_name("Pistol"), None);
    }

    /// Draws one box on a phone and taps the middle of the button with the limit in it, if there is one.
    fn tap_max(ctx: &egui::Context, v: &mut Value, tight: bool, typing: bool) -> bool {
        ctx.enable_accesskit();
        let size = egui::vec2(390.0, 800.0);
        let opts = EditOpts { most: Some(9999), ..Default::default() };
        let mut frame = |events: Vec<egui::Event>, step: f64| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(ctx.input(|i| i.time) + step), events, ..Default::default() };
            let out = ctx.run(input, |ctx| {
                touch::fit_spacing(ctx);
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let mut draw = || value_editor_ex(ui, "/gold", v, true, 90.0, &opts);
                        if let Some(nv) = (if tight { compact(draw) } else { draw() }).edit {
                            *v = nv;
                        }
                    });
                });
            });
            let nodes = out.platform_output.accesskit_update.map(|t| t.nodes).unwrap_or_default();
            let at = |role, name: &str| nodes.iter().find(|(_, n)| n.role() == role && n.name().unwrap_or_default().contains(name)).and_then(|(_, n)| n.bounds()).map(|b| egui::pos2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0));
            (at(egui::accesskit::Role::TextInput, ""), at(egui::accesskit::Role::Button, "9,999"))
        };
        let press = |pos, pressed| vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }];
        let (edit, _) = frame(vec![], 0.1);
        if typing {
            let at = edit.expect("a box");
            frame(press(at, true), 0.1);
            frame(press(at, false), 0.05);
        }
        frame(vec![], 0.5);
        let (_, Some(max)) = frame(vec![], 0.1) else { return false };
        frame(press(max, true), 0.1);
        frame(press(max, false), 0.05);
        frame(vec![], 0.1);
        true
    }

    #[test]
    fn max_is_a_button_on_a_touch_screen() {
        crate::i18n::set(Some("en"));
        touch::set(true);
        for (tight, typing) in [(false, false), (false, true), (true, true)] {
            let mut v = Value::from(12);
            assert!(tap_max(&egui::Context::default(), &mut v, tight, typing), "no Max button, tight={tight}");
            assert_eq!(v, Value::from(9999), "tight={tight} typing={typing}");
        }
        // A tight table has no room for one beside every box: it comes with the cursor.
        assert!(!tap_max(&egui::Context::default(), &mut Value::from(12), true, false));
        touch::set(false);
    }

    #[test]
    fn hints_for_a_finger_do_not_speak_of_a_right_click() {
        let opts = EditOpts { most: Some(99), ..Default::default() };
        for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
            crate::i18n::set(Some(lang));
            let mouse = hover_extra(&opts, "/gold", &Value::from(1)).unwrap();
            touch::set(true);
            let finger = hover_extra(&opts, "/gold", &Value::from(1)).unwrap();
            touch::set(false);
            assert!(finger.contains("99") && mouse.starts_with(&finger) && finger.len() < mouse.len(), "{lang}: {finger:?} and {mouse:?}");
        }
        crate::i18n::set(Some("en"));
    }

    #[test]
    fn line_breaks_round_trip() {
        for s in ["one line", "two\nlines", "windows\r\nbreaks", "\n"] {
            let shown = escape_breaks(s);
            assert!(!shown.contains(['\n', '\r']), "one-line box must not see raw breaks");
            assert_eq!(unescape_breaks(&shown), s);
        }
    }

    #[test]
    fn long_decimals_are_rounded_for_reading_only() {
        crate::i18n::set(Some("en"));
        let shown = |x: f64| number_shown(serde_json::json!(x).as_number().unwrap());
        for (x, text) in [(253462.4219, "253,462.42"), (57.142857, "57.14"), (0.14691, "0.1469"), (-2.5, "-2.5"), (3.0, "3"), (0.0, "0"), (2.999999, "3")] {
            assert_eq!(shown(x), text, "{x}");
        }
        // Too small for four decimals: never shown as nothing.
        assert!(shown(0.00001).ends_with(|c: char| c != '0') && shown(-0.00001).starts_with('-'));
        let cut = |x: f64| rounds(serde_json::json!(x).as_number().unwrap());
        assert!(cut(12345.678) && cut(1234567.125) && !cut(12345.5) && !cut(20000.0));
        // Before and after an edit read differently however small the step.
        assert_ne!(display_shown(&Value::from(1.00001)), display_shown(&Value::from(1.00002)));
    }

    #[test]
    fn numbers_clamp_into_range() {
        let r = Some((Value::from(0), Value::from(99)));
        assert_eq!(clamp_to(r.clone(), Value::from(150)), Value::from(99));
        assert_eq!(clamp_to(r.clone(), Value::from(-3)), Value::from(0));
        assert_eq!(clamp_to(r.clone(), Value::from(42)), Value::from(42));
        assert_eq!(clamp_to(None, Value::from(1_000_000)), Value::from(1_000_000));
    }

    #[test]
    fn stepping_respects_range_and_type() {
        let r = Some((Value::from(0), Value::from(20)));
        assert_eq!(step_number(&Value::from(5), 1, r.clone()), Some(Value::from(6)));
        assert_eq!(step_number(&Value::from(5), -10, r.clone()), Some(Value::from(0)));
        assert_eq!(step_number(&Value::from(15), 10, r), Some(Value::from(20)));
        assert_eq!(step_number(&Value::from(u64::MAX), 1, None), Some(Value::from(u64::MAX)));
        assert_eq!(step_number(&Value::from(2.5), 1, None), Some(Value::from(3.5)));
    }

    fn key(k: egui::Key, shift: bool) -> egui::Event {
        egui::Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE } }
    }

    #[test]
    fn arrow_keys_step_a_focused_number_box() {
        let ctx = egui::Context::default();
        let mut v = Value::from(5);
        let frame = |ctx: &egui::Context, v: &mut Value, events: Vec<egui::Event>, focus: bool| {
            let input = egui::RawInput { events, ..Default::default() };
            let mut edit = None;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if focus {
                        let id = ui.make_persistent_id(("num", "/n"));
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                    edit = value_editor_ex(ui, "/n", v, true, 80.0, &EditOpts::default()).edit;
                });
            });
            if let Some(e) = edit {
                *v = e;
            }
        };
        frame(&ctx, &mut v, vec![], true);
        frame(&ctx, &mut v, vec![], false);
        frame(&ctx, &mut v, vec![key(egui::Key::ArrowUp, false)], false);
        assert_eq!(v, Value::from(6));
        frame(&ctx, &mut v, vec![key(egui::Key::ArrowUp, true)], false);
        assert_eq!(v, Value::from(16));
        frame(&ctx, &mut v, vec![key(egui::Key::ArrowDown, false)], false);
        assert_eq!(v, Value::from(15));
    }

    #[test]
    fn switch_flips_with_space_and_icon_buttons_are_big_enough() {
        let ctx = egui::Context::default();
        let mut on = false;
        let mut ids = (egui::Id::NULL, egui::Rect::NOTHING, egui::Rect::NOTHING);
        for (n, events) in [vec![], vec![], vec![key(egui::Key::Space, false)]].into_iter().enumerate() {
            let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = toggle_named(ui, &mut on, "Infinite health");
                    if n == 0 {
                        r.request_focus();
                    }
                    let b = symbol_button(ui, "\u{00D7}", "Close tab: a.sav", "Close");
                    let i = icon_button(ui, RichText::new("x"), "Forget", "Forget");
                    ids = (r.id, b.rect, i.rect);
                });
            });
        }
        assert!(on, "Space on the focused switch turns it on");
        assert!(ctx.memory(|m| m.has_focus(ids.0)));
        for r in [ids.1, ids.2] {
            assert!(r.width() >= target() && r.height() >= target(), "target {r:?} is under 24 by 24");
        }
    }

    #[test]
    fn arrows_and_plus_minus_move_a_focused_map() {
        let ctx = egui::Context::default();
        let mut got = (egui::Vec2::ZERO, 1.0);
        let presses = vec![key(egui::Key::ArrowRight, false), key(egui::Key::Plus, false)];
        for (n, events) in [vec![], vec![], presses].into_iter().enumerate() {
            let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (_, resp) = ui.allocate_exact_size(egui::vec2(200.0, 100.0), Sense::click_and_drag());
                    got = map_keys(ui, &resp, "Map");
                    if n == 0 {
                        resp.request_focus();
                    }
                });
            });
        }
        assert_eq!(got, (egui::vec2(60.0, 0.0), 1.25));
    }

    #[test]
    fn numbers_parse_strictly() {
        crate::i18n::set(Some("en"));
        // In the interface language's style (English in tests); every language has its own
        // table in number_input.
        assert_eq!(parse_number("2,500", true), Some(Value::from(2500)));
        assert_eq!(parse_number("2,50", true), None, "a group that isn't three digits");
        assert_eq!(parse_number("-7", true), Some(Value::from(-7)));
        assert_eq!(parse_number("1.5", true), None, "whole-number fields reject decimals");
        assert_eq!(parse_number("", true), None);
        assert_eq!(parse_number("abc", false), None);
        assert_eq!(parse_number("inf", false), None, "JSON can't store infinity");
        assert!(parse_number("2.25", false).is_some());
    }

    /// Runs one frame of a focused (or about to be focused) number box holding `v`.
    fn number_frame(ctx: &egui::Context, v: &mut Value, events: Vec<egui::Event>, focus: bool) {
        let mut edit = None;
        let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if focus {
                    let id = ui.make_persistent_id(("num", "/xp"));
                    ui.memory_mut(|m| m.request_focus(id));
                }
                edit = value_editor_ex(ui, "/xp", v, true, 120.0, &EditOpts::default()).edit;
            });
        });
        if let Some(e) = edit {
            *v = e;
        }
    }

    fn type_into(ctx: &egui::Context, v: &mut Value, text: &str) {
        number_frame(ctx, v, vec![], true);
        number_frame(ctx, v, vec![], false);
        let all = egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        number_frame(ctx, v, vec![all, egui::Event::Text(text.into())], false);
    }

    #[test]
    fn quick_maths_waits_for_enter_and_plain_negatives_are_taken_as_typed() {
        let ctx = egui::Context::default();
        let mut v = Value::from(3_520_485_254u64);
        type_into(&ctx, &mut v, "+1000");
        assert_eq!(v, Value::from(3_520_485_254u64), "worked out only when the typing is done");
        number_frame(&ctx, &mut v, vec![key(egui::Key::Enter, false)], false);
        assert_eq!(v, Value::from(3_520_486_254u64));
        let ctx = egui::Context::default();
        let mut w = Value::from(50);
        type_into(&ctx, &mut w, "-10");
        assert_eq!(w, Value::from(-10), "a leading minus is a negative number, not subtract");
    }

    #[test]
    fn escape_cancels_quick_maths_still_being_typed() {
        let ctx = egui::Context::default();
        let mut v = Value::from(1000);
        type_into(&ctx, &mut v, "*3");
        number_frame(&ctx, &mut v, vec![key(egui::Key::Escape, false)], false);
        assert_eq!(v, Value::from(1000), "Escape leaves the value as it was");
        // The box is left and the cancelled text is gone: nothing comes back on the next frame.
        number_frame(&ctx, &mut v, vec![], false);
        assert_eq!(v, Value::from(1000));
        // Enter still works out the same text.
        type_into(&ctx, &mut v, "*3");
        number_frame(&ctx, &mut v, vec![key(egui::Key::Enter, false)], false);
        assert_eq!(v, Value::from(3000));
    }

    #[test]
    fn quick_maths_is_dropped_while_a_save_or_open_runs() {
        let ctx = egui::Context::default();
        let mut v = Value::from(1000);
        type_into(&ctx, &mut v, "+5");
        set_busy(true);
        number_frame(&ctx, &mut v, vec![key(egui::Key::Enter, false)], false);
        set_busy(false);
        assert_eq!(v, Value::from(1000));
    }

    #[test]
    fn limits_keep_the_kind_of_number_the_field_holds() {
        let ints = Some((Value::from(0), Value::from(100)));
        let hi = clamp_to(ints.clone(), serde_json::json!(250.5));
        assert!(hi.is_f64() && hi.as_f64() == Some(100.0), "{hi:?}");
        let lo = clamp_to(ints, serde_json::json!(-1.0));
        assert!(lo.is_f64(), "{lo:?}");
        assert_eq!(clamp_to(Some((serde_json::json!(0.0), serde_json::json!(9.0))), Value::from(12)), Value::from(9));
        assert!(same_kind(&serde_json::json!(1.5), Value::from(7)).is_f64());
        assert_eq!(same_kind(&Value::from(1), serde_json::json!(7.0)), Value::from(7));
        assert!(same_kind(&Value::from(1), serde_json::json!(7.5)).is_f64(), "a fraction is never cut off silently");
        assert_eq!(step_number(&serde_json::json!(99.5), 1, Some((Value::from(0), Value::from(100)))), Some(serde_json::json!(100.0)));
    }
}

/// A scroll area that keeps the mouse wheel to itself while the pointer is over it and it has
/// something to scroll: at its top or bottom the wheel does nothing, instead of moving the page
/// behind it (egui passes the rest of the wheel on to the surrounding area).
pub trait ScrollLock {
    /// For a table that may be wider than the window: a solid bar, only there when it overflows,
    /// shows that more columns follow.
    fn show_wide<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R>;
    fn show_locked<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R>;
    fn show_rows_locked<R>(self, ui: &mut Ui, row_height: f32, rows: usize, add: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R) -> egui::scroll_area::ScrollAreaOutput<R>;
}

fn lock_wheel(ui: &Ui, content: egui::Vec2, inner: egui::Rect) {
    let (ov_y, ov_x) = (content.y > inner.height() + 0.5, content.x > inner.width() + 0.5);
    if (ov_y || ov_x) && ui.rect_contains_pointer(inner) {
        ui.ctx().input_mut(|i| {
            if ov_y {
                i.smooth_scroll_delta[1] = 0.0;
            }
            if ov_x {
                i.smooth_scroll_delta[0] = 0.0;
            }
        });
    }
}

/// A solid scroll bar with its handle in the text colour: the button colour is too close to the track.
pub fn solid_bar() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle { foreground_color: true, ..egui::style::ScrollStyle::solid() }
}

impl ScrollLock for egui::ScrollArea {
    fn show_wide<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        let usual = std::mem::replace(&mut ui.style_mut().spacing.scroll, solid_bar());
        // egui keeps the bar on view at the lower edge of what is scrolled around it, also when the
        // table hasn't come up yet: there it lay across the panel above.
        let below = ui.cursor().top() > ui.clip_rect().bottom() - 24.0;
        let area = if below { self.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden) } else { self };
        let out = area.show_locked(ui, |ui| {
            ui.style_mut().spacing.scroll = usual;
            add(ui)
        });
        if below && out.content_size.x > out.inner_rect.width() {
            // The room the bar takes when it shows.
            ui.add_space(solid_bar().allocated_width());
        }
        ui.style_mut().spacing.scroll = usual;
        out
    }
    fn show_locked<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        let out = self.show(ui, add);
        gamepad::mark_area(ui, &out);
        lock_wheel(ui, out.content_size, out.inner_rect);
        out
    }
    fn show_rows_locked<R>(self, ui: &mut Ui, row_height: f32, rows: usize, add: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        let out = self.show_rows(ui, row_height, rows, add);
        gamepad::mark_area(ui, &out);
        lock_wheel(ui, out.content_size, out.inner_rect);
        out
    }
}

/// Column headings of a table that scrolls up and down: draws them as the grid's first row and,
/// once the table has scrolled them out of view, [`sticky_headers`] repeats them at the top.
pub fn header_row<S: AsRef<str>>(ui: &mut Ui, key: &str, heads: impl IntoIterator<Item = S>) {
    let mut seen: Vec<(egui::Rect, String)> = vec![];
    for h in heads {
        let h = h.as_ref();
        let r = ui.strong(h);
        seen.push((r.rect, h.to_string()));
    }
    ui.end_row();
    ui.data_mut(|d| d.insert_temp(egui::Id::new(("sticky_head", key)), seen));
}

/// A row of headings that wrap: each comes with the width it may take. Returns where they are, for
/// [`note_headers`].
pub fn header_cells<'a>(ui: &mut Ui, heads: impl IntoIterator<Item = (&'a str, f32)>) -> Vec<(egui::Rect, String)> {
    let heads: Vec<_> = heads
        .into_iter()
        .map(|(h, width)| {
            let text = egui::WidgetText::from(RichText::new(h).strong()).into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body);
            (h, text)
        })
        .collect();
    // Every heading takes the height of the tallest, so a short one beside a wrapped one stays level with it.
    let height = heads.iter().map(|(_, g)| g.size().y).fold(0.0, f32::max);
    let mut seen: Vec<(egui::Rect, String)> = vec![];
    for (h, text) in heads {
        let size = text.size();
        let r = ui.allocate_ui_with_layout(egui::vec2(size.x, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_height(height);
            ui.label(text).rect
        });
        seen.push((r.inner, h.to_string()));
    }
    ui.end_row();
    seen
}

/// Notes the headings of a table, or of all its blocks side by side, for [`sticky_headers`].
pub fn note_headers(ui: &Ui, key: &str, heads: Vec<(egui::Rect, String)>) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new(("sticky_head", key)), heads));
}

/// Paints the headings recorded by [`header_row`] over the top of the scroll area they belong to
/// (call it right after the area, with the area's `inner_rect`).
pub fn sticky_headers(ui: &mut Ui, key: &str, area: egui::Rect) {
    let Some(seen) = ui.data(|d| d.get_temp::<Vec<(egui::Rect, String)>>(egui::Id::new(("sticky_head", key)))) else { return };
    let Some(first) = seen.first() else { return };
    // Still in view: the real row is showing.
    if first.0.top() >= area.top() - 0.5 || first.0.top() > area.bottom() {
        return;
    }
    let tall = seen.iter().map(|(r, _)| r.height()).fold(first.0.height(), f32::max);
    // A scroll area lets its content show a little way past its edges, so the band covers that too.
    let edge = ui.visuals().clip_rect_margin;
    let band = egui::Rect::from_min_max(area.left_top() - egui::vec2(edge, edge), egui::pos2(area.right() + edge, area.top() + tall + 6.0));
    let painter = ui.painter_at(band);
    // Opaque under the stripe, which windows with a blend of colours show through.
    painter.add(crate::own_colors::corner_mesh(band, &[ui.visuals().window_fill; 4]));
    painter.rect_filled(band, 0.0, ui.visuals().faint_bg_color);
    painter.line_segment([band.left_bottom(), band.right_bottom()], egui::Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color));
    let color = ui.visuals().strong_text_color();
    for (r, text) in &seen {
        // Wrapped where the heading itself was.
        let text = painter.layout(text.clone(), egui::TextStyle::Body.resolve(ui.style()), color, if r.height() > 1.5 * ui.text_style_height(&egui::TextStyle::Body) { r.width() + 1.0 } else { f32::INFINITY });
        painter.galley(egui::pos2(r.left(), area.top() + 3.0), text, color);
    }
}

/// Height for a list that scrolls inside a screen: the given size on a small window, more of the
/// window on a tall one, so a short fixed box doesn't leave the rest of the screen empty.
pub fn list_height(ui: &Ui, base: f32) -> f32 {
    (ui.ctx().screen_rect().height() * 0.55).clamp(base.min(200.0), base.max(640.0))
}

/// A list or table that scrolls inside a game screen, kept at one steady size.
///
/// A plain `ScrollArea` with a maximum height shrinks to whatever it holds, so typing in its
/// filter box, picking a row or loading another save made the box (and everything below it)
/// jump. This box fills the width it is given and keeps the tallest content it has shown, up to
/// [`list_height`], for as long as it stays on screen; it starts over once it is not drawn for a
/// frame (another section, file or save), so it never keeps a stale gap.
pub trait ListBox {
    fn show_list<R>(self, ui: &mut Ui, key: impl std::hash::Hash, base: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R>;
    /// Same, for a dialog or window that sizes itself to its contents: the box keeps its height
    /// but takes only the width its rows need, so it doesn't push the window wider.
    fn show_list_fit<R>(self, ui: &mut Ui, key: impl std::hash::Hash, base: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R>;
}

impl ListBox for egui::ScrollArea {
    fn show_list<R>(self, ui: &mut Ui, key: impl std::hash::Hash, base: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        list_box(self, ui, key, base, true, add)
    }
    fn show_list_fit<R>(self, ui: &mut Ui, key: impl std::hash::Hash, base: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        list_box(self, ui, key, base, false, add)
    }
}

/// Called while drawing the rows of a [`ListBox`] that has just laid them out in another way: the
/// box takes the height they need now instead of keeping the tallest so far.
pub fn list_afresh(ui: &Ui) {
    let frame = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(egui::Id::new("list_box_afresh"), frame));
}

fn list_box<R>(this: egui::ScrollArea, ui: &mut Ui, key: impl std::hash::Hash, base: f32, fill: bool, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
    {
        let self_ = this;
        let key = egui::Id::new(key);
        let mem = ui.make_persistent_id(("list_box", key));
        let frame = ui.ctx().cumulative_pass_nr();
        let cap = list_height(ui, base);
        // Rows wrap differently at another width, so a size kept from a different width is stale.
        let width = ui.available_width();
        let kept: Option<f32> = ui.data(|d| d.get_temp::<(f32, u64, f32)>(mem)).filter(|&(h, f, w)| h > 1.0 && frame.saturating_sub(f) <= 2 && (!fill || (w - width).abs() < 0.5)).map(|(h, _, _)| h);
        let area = self_.id_salt(key);
        let area = match kept {
            Some(h) => area.auto_shrink([!fill, false]).min_scrolled_height(h.min(cap)).max_height(h.min(cap)),
            None => area.auto_shrink([!fill, true]).min_scrolled_height(0.0).max_height(cap),
        };
        let out = area.show_locked(ui, add);
        let afresh = ui.data_mut(|d| d.remove_temp::<u64>(egui::Id::new("list_box_afresh"))) == Some(frame);
        let tallest = if afresh { out.content_size.y } else { kept.unwrap_or(0.0).max(out.content_size.y) };
        ui.data_mut(|d| d.insert_temp(mem, (tallest, frame, width)));
        if afresh || kept.is_none_or(|k| tallest > k + 0.5) {
            ui.ctx().request_repaint();
        }
        out
    }
}

#[cfg(test)]
mod sticky_header_tests {
    use super::*;

    /// Rows scrolled under the repeated headings stay hidden, including in the strip just outside
    /// the scroll area where it still draws its content.
    #[test]
    fn repeated_headings_cover_everything_above_them() {
        let ctx = egui::Context::default();
        let (mut area, mut content) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        let mut frame = |scroll: f32| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), ..Default::default() };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.label("Filter");
                    let out = egui::ScrollArea::both().max_height(100.0).vertical_scroll_offset(scroll).show(ui, |ui| {
                        content = ui.clip_rect();
                        egui::Grid::new("g").show(ui, |ui| {
                            header_row(ui, "t", ["Name", "Rank"]);
                            for i in 0..40 {
                                ui.label(format!("Row {i}"));
                                ui.label("1");
                                ui.end_row();
                            }
                        });
                    });
                    area = out.inner_rect;
                    sticky_headers(ui, "t", out.inner_rect);
                });
            })
        };
        frame(0.0);
        let out = frame(50.0);
        let covered = out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == ctx.style().visuals.faint_bg_color && r.rect.top() > 0.0 && s.clip_rect.contains_rect(r.rect) && r.rect.top() <= content.top() && r.rect.left() <= content.left() && r.rect.bottom() > area.top()));
        assert!(covered, "rows can show above the headings: content {content:?}, area {area:?}");
    }
}

#[cfg(test)]
mod choice_editor_tests {
    use super::*;

    /// Height of the tallest foreground pop-up after drawing a frame with the drop-down open and
    /// `filter` typed into it.
    fn popup_height(ctx: &egui::Context, list: &[String], filter: &str) -> f32 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 800.0))), ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let id = ui.make_persistent_id(("choice", "t"));
                ui.data_mut(|d| d.insert_temp(id.with("filter"), filter.to_string()));
                let button = ui.make_persistent_id(egui::Id::new(id));
                ui.memory_mut(|m| m.open_popup(button.with("popup")));
                let _ = choice_editor(ui, "t", "Item 1", list, 200.0);
            });
        });
        ctx.memory(|m| m.layer_ids().filter(|l| l.order == egui::Order::Foreground).filter_map(|l| m.area_rect(l.id)).map(|r| r.height()).fold(0.0, f32::max))
    }

    /// The pop-up of a long drop-down keeps one size while the filter narrows the list, instead of
    /// shrinking to a tiny clipped box.
    #[test]
    fn choice_popup_keeps_one_size_while_filtering() {
        let list: Vec<String> = (0..90).map(|i| if i == 5 { "Tranquilizer engineer".to_string() } else { format!("Item {i}") }).collect();
        let ctx = egui::Context::default();
        let mut sizes = Vec::new();
        for filter in ["", "", "", "engineer", "engineer", "engineer", "zzz", "zzz", "zzz", "", "", ""] {
            sizes.push(popup_height(&ctx, &list, filter));
        }
        let first = sizes[2];
        assert!(first > 200.0, "pop-up too short: {sizes:?}");
        for (i, h) in sizes.iter().enumerate().skip(2) {
            assert!((h - first).abs() < 1.0, "pop-up changed size at frame {i}: {sizes:?}");
        }
    }

    #[test]
    fn choice_list_fits_inside_its_popup() {
        assert!(CHOICE_LIST_HEIGHT + 60.0 <= CHOICE_POPUP_HEIGHT);
    }
}

#[cfg(test)]
mod list_box_tests {
    use super::*;

    /// Draws one frame holding a list box of `rows` rows (or nothing, when `None`) and returns
    /// the height the box took.
    fn frame(ctx: &egui::Context, rows: Option<usize>, w: f32, h: f32) -> f32 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
        let mut height = 0.0;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if let Some(n) = rows {
                    let top = ui.cursor().top();
                    egui::ScrollArea::vertical().show_list(ui, "t", 300.0, |ui| {
                        for i in 0..n {
                            ui.label(format!("row {i}"));
                        }
                    });
                    height = ui.cursor().top() - top;
                }
            });
        });
        height
    }

    /// Filtering or selecting must not make the box jump: it keeps its size while on screen, and
    /// starts over when another screen has been shown in between.
    #[test]
    fn list_box_keeps_its_size_while_content_changes() {
        for (w, h) in [(1100.0, 900.0), (380.0, 700.0)] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let mut full = 0.0;
            for _ in 0..4 {
                full = frame(&ctx, Some(40), w, h);
            }
            assert!(full >= 150.0, "box too short to be usable: {full} at {w}x{h}");
            for n in [3, 0, 12, 40, 1] {
                for _ in 0..3 {
                    assert_eq!(frame(&ctx, Some(n), w, h), full, "box resized with {n} rows at {w}x{h}");
                }
            }
            // Another screen is shown for a while, then a short list: no stale gap.
            for _ in 0..4 {
                frame(&ctx, None, w, h);
            }
            let mut short = 0.0;
            for _ in 0..4 {
                short = frame(&ctx, Some(3), w, h);
            }
            assert!(short < full, "box kept a stale size ({short} vs {full})");
        }
    }

    /// A list whose rows wrap when the window is narrow takes the same room after the window
    /// grows back as in a window that was never narrow.
    #[test]
    fn list_box_forgets_its_size_when_the_width_changes() {
        fn wrapped(ctx: &egui::Context, w: f32, h: f32) -> f32 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
            let mut height = 0.0;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let top = ui.cursor().top();
                    egui::ScrollArea::vertical().show_list(ui, "t", 300.0, |ui| {
                        for i in 0..4 {
                            ui.label(format!("row {i}: a rather long description that needs several lines on a narrow screen but fits one line on a wide one"));
                        }
                    });
                    height = ui.cursor().top() - top;
                });
            });
            height
        }
        let fresh = egui::Context::default();
        crate::theme::install_fonts(&fresh);
        let mut want = 0.0;
        for _ in 0..4 {
            want = wrapped(&fresh, 1100.0, 900.0);
        }
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        for (w, h) in [(1100.0, 900.0), (320.0, 900.0), (1100.0, 900.0)] {
            let mut got = 0.0;
            for _ in 0..4 {
                got = wrapped(&ctx, w, h);
            }
            if w > 1000.0 {
                assert_eq!(got, want, "box kept the room it needed at a narrower width");
            }
        }
    }

    /// Every list that scrolls inside a screen goes through `show_list`; a bare ScrollArea with a
    /// maximum height shrinks and grows with its rows.
    #[test]
    fn scroll_areas_with_a_max_height_use_the_shared_box() {
        fn walk(dir: &std::path::Path, bad: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, bad);
                } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_some_and(|n| n != "widgets.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    for (i, l) in text.lines().enumerate() {
                        if l.contains("ScrollArea::") && l.contains(".max_height(") && !l.contains("auto_shrink([false, false])") && !l.contains("auto_shrink([true, true])") {
                            bad.push(format!("{}:{}", p.display(), i + 1));
                        }
                    }
                }
            }
        }
        let mut bad = vec![];
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut bad);
        assert!(bad.is_empty(), "use ScrollArea::..show_list instead of max_height at: {bad:?}");
    }
}

/// How a number reads in its box: whole floats without the ".0" and long fractions (a 32-bit float
/// widened to 64 bits, 74.53125000000001) cut to six decimals. Only the display changes; the stored
/// value is untouched unless the player edits the box.
pub fn number_text(n: &serde_json::Number) -> String {
    if n.is_i64() || n.is_u64() {
        return n.to_string();
    }
    let Some(x) = n.as_f64() else { return n.to_string() };
    if !x.is_finite() || x != 0.0 && x.abs() < 1e-4 {
        return n.to_string();
    }
    if x.fract() == 0.0 && x.abs() < 1e18 {
        return format!("{x:.0}");
    }
    if x.abs() >= 1e15 {
        return n.to_string();
    }
    let t = format!("{x:.6}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod number_text_tests {
    use super::number_text;
    use serde_json::json;
    fn t(v: serde_json::Value) -> String {
        number_text(v.as_number().unwrap())
    }
    #[test]
    fn floats_read_plainly() {
        assert_eq!(t(json!(2445546.0)), "2445546");
        assert_eq!(t(json!(110.000000)), "110");
        assert_eq!(t(json!(74.53125)), "74.53125");
        assert_eq!(t(json!(138.02017541119)), "138.020175");
        assert_eq!(t(json!(0.10000000149011612)), "0.1");
        assert_eq!(t(json!(-95.303955)), "-95.303955");
        assert_eq!(t(json!(1423591.125)), "1423591.125");
        assert_eq!(t(json!(42)), "42");
        assert_eq!(t(json!(0.0)), "0");
    }
}
