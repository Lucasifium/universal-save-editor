//! Picking colours: the row on the start page and the Colours window.

use super::*;
use crate::i18n::{tr_any, tx};
use crate::own_colors::{self, Colors, PRESETS};

/// What the sliders of the Colours window change: a corner (0 to 3), the highlight or the titles.
const HIGHLIGHT: usize = 4;
const TITLES: usize = 5;

/// The corners, in the order of `Colors::corners`.
const CORNERS: [(&str, egui::Align2); 4] = [
    (tx("Top left"), egui::Align2::LEFT_TOP),
    (tx("Top right"), egui::Align2::RIGHT_TOP),
    (tx("Bottom left"), egui::Align2::LEFT_BOTTOM),
    (tx("Bottom right"), egui::Align2::RIGHT_BOTTOM),
];

fn swatch_size() -> egui::Vec2 {
    if crate::touch::on() { egui::vec2(56.0, 48.0) } else { egui::vec2(44.0, 30.0) }
}

fn width_of_swatches(ui: &egui::Ui, n: usize) -> f32 {
    n as f32 * (swatch_size().x + ui.spacing().item_spacing.x) - ui.spacing().item_spacing.x
}

/// How many swatches go side by side: all of them, or half where they don't fit.
fn per_row(ui: &egui::Ui) -> usize {
    let n = PRESETS.len();
    if ui.available_width() >= width_of_swatches(ui, n) { n } else { n.div_ceil(2) }
}

/// A button showing a colour (`paint` draws it), with an edge when it is the one picked.
fn color_button(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id, name: &str, picked: bool, paint: impl FnOnce(&egui::Ui)) -> egui::Response {
    let r = ui.interact(rect, id, egui::Sense::click());
    let enabled = r.enabled();
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, enabled, picked, name));
    paint(ui);
    let visuals = *ui.style().interact(&r);
    let p = ui.painter();
    p.rect_stroke(rect.shrink(0.5), 0.0, visuals.bg_stroke);
    if picked {
        // Two lines, so that the mark shows on a swatch of any colour.
        p.rect_stroke(rect.shrink(1.0), 0.0, egui::Stroke::new(2.0_f32, ui.visuals().strong_text_color()));
        p.rect_stroke(rect.shrink(2.5), 0.0, egui::Stroke::new(1.0_f32, ui.visuals().extreme_bg_color));
    }
    r.on_hover_text(name)
}

impl App {
    /// The ready-made colours from `from` on, side by side. Returns whether one was picked.
    fn swatches(&mut self, ui: &mut egui::Ui, from: usize, n: usize) -> bool {
        let now = self.settings.colors.preset().filter(|_| self.settings.theme() != theme::Choice::Contrast);
        let mut pick = None;
        for (i, p) in PRESETS.iter().enumerate().skip(from).take(n) {
            let (id, rect) = ui.allocate_space(swatch_size());
            if color_button(ui, rect, id, tr_any(p.name), now == Some(i), |ui| own_colors::swatch(ui, rect, p)).clicked() {
                pick = Some(i);
            }
        }
        let Some(i) = pick else { return false };
        self.settings.colors.set_preset(i);
        if self.settings.theme() == theme::Choice::Contrast {
            // High contrast would go on hiding them.
            self.settings.high_contrast = false;
        }
        self.settings.apply_look(ui.ctx());
        true
    }

    /// The colours on the start page: the ready-made ones, dark or light, and the way to the
    /// player's own.
    pub(super) fn colors_row(&mut self, ui: &mut egui::Ui) {
        let centred = |ui: &mut egui::Ui, w: f32, h: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.allocate_ui_with_layout(egui::vec2(w.min(ui.available_width()), h), egui::Layout::left_to_right(egui::Align::Center), |ui| add(ui));
        };
        let mut changed = false;
        ui.label(tr("Pick the colours you like best:"));
        let row = per_row(ui);
        for from in (0..PRESETS.len()).step_by(row) {
            let w = width_of_swatches(ui, row);
            centred(ui, w, swatch_size().y, &mut |ui| changed |= self.swatches(ui, from, row));
        }
        let own = tr("Make your own\u{2026}");
        let choices = [(theme::Choice::Dark, tr("Dark")), (theme::Choice::Light, tr("Light"))];
        let font = egui::TextStyle::Button.resolve(ui.style());
        let w: f32 = choices.iter().map(|c| c.1).chain([own]).map(|t| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x) + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x).sum();
        centred(ui, w, ui.spacing().interact_size.y, &mut |ui| {
            let ctx = ui.ctx().clone();
            for (choice, name) in choices {
                let on = self.settings.theme() == choice;
                let r = ui.selectable_label(on, name);
                theme::mark_selected(ui, &r, on);
                if r.clicked() {
                    changed |= self.settings.set_theme(&ctx, choice);
                }
            }
            if ui.button(own).on_hover_text(tr("Set the colours of windows, buttons and titles yourself")).clicked() {
                self.colors_open = true;
            }
        });
        if changed {
            self.settings.save();
        }
    }

    /// View › Colours: the ready-made colours, and one's own for the corners of the windows, the
    /// highlight and the titles. Everything changes as it is picked.
    pub(super) fn colors_window(&mut self, ctx: &egui::Context) {
        if !self.colors_open {
            return;
        }
        let mut open = true;
        let mut changed = false;
        let opened = crate::widgets::just_opened(ctx, "colours");
        // At the side where there is room, so that the window behind shows what changes.
        let (align, off) = if ctx.screen_rect().width() > 900.0 { (egui::Align2::RIGHT_CENTER, [-16.0, 0.0]) } else { (egui::Align2::CENTER_CENTER, [0.0, 0.0]) };
        let shown = egui::Window::new(super::modal::fitted_title(ctx, tr("Colours")))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .max_width(fit(ctx, 410.0))
            .anchor(align, off)
            .show(ctx, |ui| {
                let room = (ui.ctx().screen_rect().height() - 110.0).max(200.0);
                egui::ScrollArea::vertical().auto_shrink([true, true]).max_height(room).min_scrolled_height(room).show(ui, |ui| {
                    let row = per_row(ui);
                    for from in (0..PRESETS.len()).step_by(row) {
                        ui.horizontal(|ui| changed |= self.swatches(ui, from, row));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Theme:"));
                        changed |= self.theme_choice(ui);
                    });
                    let contrast = self.settings.theme() == theme::Choice::Contrast;
                    if contrast {
                        ui.label(tr("High contrast has window colours of its own. Pick another theme to choose yours."));
                    }
                    let mut colors = self.settings.colors;
                    ui.add_enabled_ui(!contrast, |ui| self.own_colors(ui, &mut colors));
                    self.title_choice(ui, &mut colors);
                    ui.add_space(4.0);
                    let reset = Colors { title: colors.title, ..Colors::default() };
                    if ui.add_enabled(colors != reset, egui::Button::new(tr("Back to the default"))).clicked() {
                        colors = reset;
                    }
                    if colors != self.settings.colors {
                        self.settings.colors = colors;
                        self.settings.apply_look(ui.ctx());
                        changed = true;
                    }
                });
            });
        if let Some(s) = shown.as_ref().filter(|_| opened) {
            ctx.move_to_top(s.response.layer_id);
        }
        super::modal::close_corner(ctx, &shown, &mut open);
        // A slider changes the colours with every frame: written once it is let go.
        self.colors_unsaved |= changed;
        if self.colors_unsaved && !ctx.input(|i| i.pointer.any_down()) {
            self.colors_unsaved = false;
            self.settings.save();
        }
        if !open {
            self.colors_open = false;
        }
    }

    /// The part of the Colours window that sets single colours.
    fn own_colors(&mut self, ui: &mut egui::Ui, c: &mut Colors) {
        let dark = theme::Look::of(ui.visuals()).is_dark();
        ui.add_space(6.0);
        ui.label(theme::heading(ui, tr("Window colour")));
        // A small window with a button in each corner.
        let size = if crate::touch::on() { egui::vec2(56.0, 48.0) } else { egui::vec2(44.0, 32.0) };
        let (_, area) = ui.allocate_space(egui::vec2(ui.available_width(), 2.0 * size.y + 50.0));
        let drawn = own_colors::as_drawn(&c.corners, dark);
        ui.painter().add(own_colors::corner_mesh(area, &drawn));
        ui.painter().rect_stroke(area.shrink(0.5), 0.0, ui.visuals().window_stroke);
        let hint = ui.painter().layout(tr("Pick a corner, then move the sliders").to_string(), theme::font(theme::size::BODY), ui.visuals().text_color(), area.width() - 24.0);
        ui.painter().galley(area.center() - hint.size() / 2.0, hint, Color32::WHITE);
        for (i, (name, corner)) in CORNERS.iter().enumerate() {
            let rect = corner.align_size_within_rect(size, area);
            let id = ui.id().with(("corner", i));
            let r = color_button(ui, rect, id, tr_any(name), self.colors_at == i, |ui| {
                ui.painter().rect_filled(rect, 0.0, drawn[i]);
            });
            if r.clicked() {
                self.colors_at = i;
            }
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            for (i, name, hint) in [
                (HIGHLIGHT, tr("Highlight"), tr("Main buttons, headings and the selected tab")),
                (TITLES, tr("Titles"), tr("The name and the line at the top of a game's editor")),
            ] {
                let r = ui.selectable_label(self.colors_at == i, name).on_hover_text(hint);
                theme::mark_selected(ui, &r, self.colors_at == i);
                if r.clicked() {
                    self.colors_at = i;
                    // Its colour shows only while all games share it.
                    c.one_title |= i == TITLES;
                }
            }
            if ui.add_enabled(self.colors_at < 4, egui::Button::new(tr("Use in all corners"))).clicked() {
                c.corners = [c.corners[self.colors_at]; 4];
            }
        });
        let value = match self.colors_at {
            HIGHLIGHT => &mut c.highlight,
            TITLES => &mut c.title,
            i => &mut c.corners[i],
        };
        let [mut r, mut g, mut b, _] = value.to_array();
        ui.spacing_mut().slider_width = (ui.available_width() - 170.0).clamp(100.0, 240.0);
        egui::Grid::new("own_color").num_columns(2).show(ui, |ui| {
            for (name, v) in [(tr("Red"), &mut r), (tr("Green"), &mut g), (tr("Blue"), &mut b)] {
                ui.label(name);
                let slider = ui.add(egui::Slider::new(v, 0..=255));
                crate::widgets::named(slider, egui::WidgetType::Slider, name);
                ui.end_row();
            }
        });
        *value = Color32::from_rgb(r, g, b);
        ui.weak(tr("Windows stay dark enough for light text, or light enough for dark text, so everything can be read."));
    }

    /// Whether each game's title has its own colour. In high contrast too.
    fn title_choice(&mut self, ui: &mut egui::Ui, c: &mut Colors) {
        ui.add_space(6.0);
        ui.label(theme::heading(ui, tr("Title colour")));
        ui.radio_value(&mut c.one_title, false, tr("Each game has its own"));
        ui.radio_value(&mut c.one_title, true, tr("The same for every game"));
        if !c.one_title && self.colors_at == TITLES {
            self.colors_at = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 900.0));
        ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| app.frame(ctx))
    }

    fn start(settings: Settings) -> (App, egui::Context) {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        settings.apply_look(&ctx);
        let mut app = App::with(&ctx, settings);
        for _ in 0..4 {
            run(&mut app, &ctx, vec![]);
        }
        (app, ctx)
    }

    fn panel(ctx: &egui::Context) -> Color32 {
        ctx.style().visuals.panel_fill
    }

    #[test]
    fn colours_change_the_window_at_once_and_go_back() {
        let (mut app, ctx) = start(Settings::default());
        let navy = panel(&ctx);
        app.settings.colors.set_preset(4);
        app.settings.apply_look(&ctx);
        run(&mut app, &ctx, vec![]);
        assert_ne!(panel(&ctx), navy);
        // High contrast hides them, and they come back after it.
        let own = panel(&ctx);
        app.settings.set_theme(&ctx, theme::Choice::Contrast);
        assert_eq!(panel(&ctx), Color32::BLACK);
        app.settings.set_theme(&ctx, theme::Choice::Dark);
        assert_eq!(panel(&ctx), own);
        app.settings.colors = Colors::default();
        app.settings.apply_look(&ctx);
        assert_eq!(panel(&ctx), navy);
    }

    #[test]
    fn the_colours_window_opens_in_every_theme_and_closes_with_escape() {
        for (dark, high_contrast) in [(true, false), (false, false), (true, true)] {
            let (mut app, ctx) = start(Settings { dark, high_contrast, ..Settings::default() });
            app.colors_open = true;
            for at in 0..=TITLES {
                app.colors_at = at;
                for _ in 0..3 {
                    run(&mut app, &ctx, vec![]);
                }
            }
            let key = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
            run(&mut app, &ctx, vec![key]);
            assert!(!app.colors_open);
        }
    }

    #[test]
    fn one_title_colour_replaces_every_games_own() {
        let own = theme::game_color("leaf", "");
        let c = Color32::from_rgb(10, 200, 90);
        own_colors::set(Colors { title: c, one_title: true, ..Colors::default() }, false);
        assert_eq!((theme::game_color("leaf", ""), theme::game_color("", "Any game")), (c, c));
        own_colors::set(Colors::default(), false);
        assert_eq!(theme::game_color("leaf", ""), own);
    }
}
