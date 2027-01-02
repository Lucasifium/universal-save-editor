//! The window colours the player can change: one colour for each corner of the windows, the
//! highlight of buttons and headings, and one title colour for every game.
//!
//! What is picked is kept as picked. What is drawn is made dark enough (light enough, in the
//! light theme) for text, and every other colour of the window is worked out from it.

use crate::theme::{contrast, luminance, Look};
use crate::i18n::tx;
use eframe::egui::{self, Color32, Stroke};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

/// The colours picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    /// Top left, top right, bottom left and bottom right of every window and card.
    pub corners: [Color32; 4],
    /// Main buttons, headings and the selected tab.
    pub highlight: Color32,
    /// The colour of titles while `one_title` is on.
    pub title: Color32,
    /// Every game's title has the same colour, instead of each game its own.
    pub one_title: bool,
}

/// A ready-made set of window colours.
pub struct Preset {
    /// What settings.json calls it.
    id: &'static str,
    /// The English name.
    pub name: &'static str,
    pub corners: [Color32; 4],
    pub highlight: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const PRESETS: [Preset; 8] = [
    Preset { id: "navy", name: tx("Navy and gold"), corners: [rgb(18, 27, 48); 4], highlight: crate::theme::GOLD },
    Preset { id: "slate", name: tx("Slate"), corners: [rgb(39, 43, 51); 4], highlight: rgb(154, 187, 212) },
    Preset { id: "warm-grey", name: tx("Warm grey"), corners: [rgb(46, 43, 40); 4], highlight: rgb(214, 184, 148) },
    Preset { id: "classic-blue", name: tx("Classic blue"), corners: [rgb(24, 40, 190), rgb(16, 26, 140), rgb(14, 22, 120), rgb(6, 8, 56)], highlight: rgb(222, 228, 245) },
    Preset { id: "ocean", name: tx("Ocean"), corners: [rgb(18, 82, 96), rgb(14, 58, 86), rgb(14, 54, 74), rgb(8, 28, 50)], highlight: rgb(134, 214, 206) },
    Preset { id: "forest", name: tx("Forest"), corners: [rgb(40, 76, 52), rgb(28, 58, 44), rgb(26, 52, 40), rgb(14, 30, 26)], highlight: rgb(190, 214, 140) },
    Preset { id: "burgundy", name: tx("Burgundy"), corners: [rgb(104, 32, 52), rgb(74, 24, 46), rgb(66, 20, 40), rgb(34, 12, 26)], highlight: rgb(238, 188, 160) },
    Preset { id: "plum", name: tx("Plum"), corners: [rgb(78, 48, 112), rgb(54, 36, 92), rgb(50, 32, 84), rgb(26, 18, 48)], highlight: rgb(222, 186, 232) },
];

/// The default. Its other colours were chosen by hand (`theme::base_visuals`).
const NAVY: usize = 0;

impl Default for Colors {
    fn default() -> Self {
        Self::of(&PRESETS[NAVY])
    }
}

impl Colors {
    fn of(p: &Preset) -> Self {
        Self { corners: p.corners, highlight: p.highlight, title: rgb(222, 185, 92), one_title: false }
    }

    /// The ready-made set these are, whatever the titles are set to.
    pub fn preset(&self) -> Option<usize> {
        PRESETS.iter().position(|p| p.corners == self.corners && p.highlight == self.highlight)
    }

    /// Switches to a ready-made set. The title colour stays.
    pub fn set_preset(&mut self, i: usize) {
        (self.corners, self.highlight) = (PRESETS[i].corners, PRESETS[i].highlight);
    }

    pub fn to_json(self) -> Value {
        let list = |c: Color32| json!([c.r(), c.g(), c.b()]);
        let mut v = json!({ "title": list(self.title), "one_title": self.one_title });
        match self.preset() {
            Some(i) => v["preset"] = PRESETS[i].id.into(),
            None => {
                v["corners"] = self.corners.map(list).to_vec().into();
                v["highlight"] = list(self.highlight);
            }
        }
        v
    }

    /// `to_json` read back. Anything missing or damaged takes its default.
    pub fn from_json(v: &Value) -> Self {
        fn color(v: &Value) -> Option<Color32> {
            let c: Vec<u8> = v.as_array()?.iter().map(|n| n.as_u64().and_then(|n| u8::try_from(n).ok())).collect::<Option<_>>()?;
            let [r, g, b] = c[..] else { return None };
            Some(rgb(r, g, b))
        }
        let mut out = Self::default();
        if let Some(i) = PRESETS.iter().position(|p| v["preset"] == p.id) {
            out.set_preset(i);
        } else {
            for (i, c) in out.corners.iter_mut().enumerate() {
                *c = color(&v["corners"][i]).unwrap_or(*c);
            }
            out.highlight = color(&v["highlight"]).unwrap_or(out.highlight);
        }
        out.title = color(&v["title"]).unwrap_or(out.title);
        out.one_title = v["one_title"].as_bool().unwrap_or(false);
        out
    }
}

/// What a look is drawn in.
pub struct Drawn {
    pub visuals: egui::Visuals,
    /// The corners as drawn.
    pub corners: [Color32; 4],
    /// The background text stands out from least: the lightest one under light text, the darkest
    /// under dark text. Text that reads on it reads on all of them.
    pub worst: Color32,
    pub focus: Color32,
}

struct Active {
    colors: Colors,
    /// The high contrast theme is on: it keeps its own colours.
    contrast: bool,
    looks: [Drawn; 3],
}

fn active(colors: Colors, contrast: bool) -> Rc<Active> {
    Rc::new(Active { colors, contrast, looks: Look::ALL.map(|l| drawn(l, &colors)) })
}

// The window is drawn by one thread; the tests each have a window of their own.
thread_local!(static ACTIVE: RefCell<Rc<Active>> = RefCell::new(active(Colors::default(), false)));

fn now() -> Rc<Active> {
    ACTIVE.with(|a| a.borrow().clone())
}

/// Uses `colors` from now on (the style of the window is set by `theme::apply_choice`).
pub fn set(colors: Colors, contrast: bool) {
    let a = now();
    if (a.colors, a.contrast) != (colors, contrast) {
        ACTIVE.with(|s| *s.borrow_mut() = active(colors, contrast));
    }
}

/// Reads what `look` is drawn in.
pub fn with<R>(look: Look, f: impl FnOnce(&Drawn) -> R) -> R {
    f(&now().looks[look as usize])
}

/// The fill of main buttons, and the colour (through `theme::fg`) of headings.
pub fn highlight() -> Color32 {
    let a = now();
    if a.contrast {
        crate::theme::GOLD
    } else {
        a.colors.highlight
    }
}

/// The colour of every game's title, when there is one for all.
pub fn title() -> Option<Color32> {
    let c = now().colors;
    c.one_title.then_some(c.title)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The lightest a window gets in the dark theme (relative luminance), and the darkest in the
/// light one.
const DARK_MOST: f32 = 0.035;
const LIGHT_LEAST: f32 = 0.70;

/// A picked colour as a window in a dark or light theme can have it, with the same hue.
fn limit(c: Color32, dark: bool) -> Color32 {
    let [r, g, b, _] = egui::Rgba::from(c).to_array();
    let l = luminance(c);
    let [r, g, b] = if dark {
        let k = (DARK_MOST / l.max(f32::EPSILON)).min(1.0);
        [r * k, g * k, b * k]
    } else {
        // Brought up first: a dark colour only mixed with white would come out as grey.
        let k = r.max(g).max(b).max(0.001).powf(-0.7);
        let c = [r * k, g * k, b * k];
        let up = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let least = LIGHT_LEAST + (1.0 - LIGHT_LEAST) * l.sqrt();
        let white = ((least - up) / (1.0 - up).max(f32::EPSILON)).clamp(0.0, 1.0);
        c.map(|v| v + (1.0 - v) * white)
    };
    egui::Rgba::from_rgb(r, g, b).into()
}

/// The corners picked as they are drawn in a dark or light theme.
pub fn as_drawn(corners: &[Color32; 4], dark: bool) -> [Color32; 4] {
    if *corners == PRESETS[NAVY].corners {
        return [crate::theme::base_visuals(dark.into()).window_fill; 4];
    }
    corners.map(|c| limit(c, dark))
}

/// The colour `right` and `down` (0 to 1) of the way across a window.
fn at(corners: &[Color32; 4], right: f32, down: f32) -> Color32 {
    mix(mix(corners[0], corners[1], right), mix(corners[2], corners[3], right), down)
}

/// `c` moved towards `to` until `ok`.
fn until(c: Color32, to: Color32, ok: impl Fn(Color32) -> bool) -> Color32 {
    (0..=20).map(|i| mix(c, to, i as f32 / 20.0)).find(|&c| ok(c)).unwrap_or(to)
}

/// How much lighter (darker, in the light theme) a striped row is than the window under it.
const STRIPE: f32 = 0.05;

fn drawn(look: Look, colors: &Colors) -> Drawn {
    let mut v = crate::theme::base_visuals(look);
    let navy = colors.corners == PRESETS[NAVY].corners;
    let dark = look.is_dark();
    let to = if dark { Color32::WHITE } else { Color32::BLACK };
    let worst_of = |list: &[Color32]| {
        let far = |c: &Color32| if dark { -luminance(*c) } else { luminance(*c) };
        list.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(to)
    };
    if look == Look::Contrast || (navy && colors.highlight == PRESETS[NAVY].highlight) {
        let worst = worst_of(&[v.panel_fill, v.window_fill, v.faint_bg_color, v.extreme_bg_color]);
        return Drawn { corners: [v.window_fill; 4], worst, focus: crate::theme::base_focus(look), visuals: v };
    }
    let corners = as_drawn(&colors.corners, dark);
    if !navy {
        let window = at(&corners, 0.5, 0.5);
        let toned = |t: f32| mix(window, to, t);
        // Pure black belongs to the high contrast theme (see `Look::of`).
        v.panel_fill = mix(window, Color32::BLACK, if dark { 0.36 } else { 0.08 });
        if v.panel_fill == Color32::BLACK {
            v.panel_fill = Color32::from_gray(1);
        }
        v.window_fill = window;
        v.extreme_bg_color = mix(window, if dark { Color32::BLACK } else { Color32::WHITE }, if dark { 0.58 } else { 0.75 });
        v.faint_bg_color = toned(STRIPE);
        for (w, t) in [(&mut v.widgets.inactive, 0.11), (&mut v.widgets.open, 0.11), (&mut v.widgets.hovered, 0.17), (&mut v.widgets.active, 0.22)] {
            w.weak_bg_fill = toned(t);
            w.bg_fill = toned(t);
        }
        v.selection.bg_fill = mix(toned(0.08), colors.highlight, if dark { 0.16 } else { 0.2 });
        v.widgets.noninteractive.bg_stroke.color = toned(0.2);
    }
    // Everything a text can be on: the windows (somewhere between the corners they can be darker
    // than all four), their striped rows, panels and text boxes.
    let mut all = vec![v.panel_fill, v.extreme_bg_color, v.faint_bg_color];
    for i in 0..=8 {
        for j in 0..=8 {
            let c = at(&corners, i as f32 / 8.0, j as f32 / 8.0);
            all.extend([c, mix(c, to, STRIPE)]);
        }
    }
    let worst = worst_of(&all);
    if !navy {
        let fills = [worst, v.widgets.active.weak_bg_fill, v.selection.bg_fill];
        let text = until(mix(to, v.window_fill, 0.14), to, |c| fills.iter().all(|&bg| contrast(c, bg) >= 6.0));
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.fg_stroke.color = text;
        }
        // Faint text is half-way between the text colour and this one.
        v.widgets.noninteractive.weak_bg_fill = until(mix(v.window_fill, to, 0.17), to, |c| contrast(mix(text, c, 0.5), worst) >= 4.7);
        let edge = until(mix(v.window_fill, to, 0.35), to, |c| contrast(c, worst) >= 3.1);
        v.widgets.inactive.bg_stroke.color = edge;
        v.window_stroke.color = edge;
    }
    let focus = until(colors.highlight, to, |c| [worst, v.selection.bg_fill].iter().all(|&bg| contrast(c, bg) >= 4.6));
    v.selection.stroke.color = focus;
    v.hyperlink_color = focus;
    for w in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.bg_stroke.color = focus;
    }
    v.error_fg_color = crate::theme::readable_on(crate::theme::ERR, look, worst);
    v.warn_fg_color = crate::theme::readable_on(crate::theme::WARN, look, worst);
    Drawn { visuals: v, corners, worst, focus }
}

/// A rectangle coloured from its four corners.
pub fn corner_mesh(rect: egui::Rect, corners: &[Color32; 4]) -> egui::Shape {
    // The steps keep the blend smooth: two triangles alone show a fold from corner to corner.
    const N: u32 = 8;
    let mut mesh = egui::Mesh::default();
    for j in 0..=N {
        for i in 0..=N {
            let (x, y) = (i as f32 / N as f32, j as f32 / N as f32);
            mesh.colored_vertex(rect.min + rect.size() * egui::vec2(x, y), at(corners, x, y));
        }
    }
    for j in 0..N {
        for i in 0..N {
            let a = j * (N + 1) + i;
            mesh.add_triangle(a, a + 1, a + N + 1);
            mesh.add_triangle(a + 1, a + N + 1, a + N + 2);
        }
    }
    mesh.into()
}

/// Gives every window, menu and card drawn this frame its corner colours. Call it once a frame,
/// last: it goes through what was painted, so nothing else has to know that windows aren't plain.
pub fn paint_corners(ctx: &egui::Context) {
    let look = Look::of(&ctx.style().visuals);
    let a = now();
    let d = &a.looks[look as usize];
    if d.corners.iter().all(|c| *c == d.corners[0]) {
        return;
    }
    let (window, faint) = (d.visuals.window_fill, d.visuals.faint_bg_color);
    let alpha = (STRIPE * 255.0).round() as u8;
    let stripe = if look.is_dark() { Color32::from_white_alpha(alpha) } else { Color32::from_black_alpha(alpha) };
    fn change(s: &mut egui::Shape, f: &impl Fn(&mut egui::Shape)) {
        match s {
            egui::Shape::Vec(v) => v.iter_mut().for_each(|s| change(s, f)),
            s => f(s),
        }
    }
    let recolor = |s: &mut egui::Shape| {
        let egui::Shape::Rect(r) = s else { return };
        if r.fill == faint {
            r.fill = stripe;
        } else if r.fill == window && r.blur_width == 0.0 && r.rect.is_finite() {
            let edge = egui::Shape::rect_stroke(r.rect, r.rounding, r.stroke);
            *s = egui::Shape::Vec(vec![corner_mesh(r.rect, &d.corners), edge]);
        }
    };
    let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
    if !layers.contains(&egui::LayerId::background()) {
        layers.push(egui::LayerId::background());
    }
    ctx.graphics_mut(|g| {
        for layer in layers {
            let Some(list) = g.get_mut(layer) else { continue };
            let n = list.all_entries().len();
            for i in 0..n {
                list.mutate_shape(egui::layers::ShapeIdx(i), |c| change(&mut c.shape, &recolor));
            }
        }
    });
}

/// The picture of a set of colours on its button: the window's corners, with the highlight in a
/// small square.
pub fn swatch(ui: &egui::Ui, rect: egui::Rect, p: &Preset) {
    let dark = Look::of(ui.visuals()).is_dark();
    ui.painter().add(corner_mesh(rect, &as_drawn(&p.corners, dark)));
    let dot = egui::Rect::from_min_size(rect.max - egui::vec2(15.0, 15.0), egui::Vec2::splat(10.0));
    ui.painter().rect(dot, 0.0, p.highlight, Stroke::new(1.0_f32, ui.visuals().widgets.inactive.bg_stroke.color));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Colours from a fixed sequence, with the extremes among them.
    fn picks() -> Vec<Colors> {
        let mut out: Vec<Colors> = PRESETS.iter().map(Colors::of).collect();
        let (k, w, r, b) = (Color32::BLACK, Color32::WHITE, rgb(255, 0, 0), rgb(0, 0, 255));
        for (corners, highlight) in [([k; 4], k), ([w; 4], w), ([k, w, k, w], rgb(128, 128, 128)), ([r, b, b, r], b), ([rgb(255, 255, 0), b, rgb(0, 255, 0), k], r)] {
            out.push(Colors { corners, highlight, title: highlight, one_title: true });
        }
        let mut seed = 7_u32;
        let mut any = || {
            let mut byte = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            };
            rgb(byte(), byte(), byte())
        };
        for _ in 0..400 {
            out.push(Colors { corners: [any(), any(), any(), any()], highlight: any(), title: any(), one_title: true });
        }
        out
    }

    #[test]
    fn text_is_readable_whatever_colours_are_picked() {
        let mut fails = vec![];
        for c in picks() {
            set(c, false);
            for look in [Look::Dark, Look::Light] {
                let d = drawn(look, &c);
                let v = &d.visuals;
                let mut check = |what: &str, fg: Color32, bg: Color32, min: f32| {
                    let r = contrast(fg, bg);
                    if r < min {
                        fails.push(format!("{look:?} {what}: {fg:?} on {bg:?} is {r:.2}, {c:?}"));
                    }
                };
                let to = if look.is_dark() { Color32::WHITE } else { Color32::BLACK };
                let mut under = vec![v.panel_fill, v.window_fill, v.faint_bg_color, v.extreme_bg_color];
                for i in 0..=5 {
                    for j in 0..=5 {
                        let w = at(&d.corners, i as f32 / 5.0, j as f32 / 5.0);
                        under.push(w);
                        // The navy look has no blend, and so its own plain stripe instead.
                        if c.preset() != Some(NAVY) {
                            under.push(mix(w, to, STRIPE));
                        }
                    }
                }
                for bg in under {
                    check("text", v.text_color(), bg, 4.5);
                    check("faint text", v.weak_text_color(), bg, 4.5);
                    check("link", v.hyperlink_color, bg, 4.5);
                    check("error", v.error_fg_color, bg, 4.5);
                    check("heading", crate::theme::readable(c.highlight, look), bg, 4.5);
                    check("title", crate::theme::readable(c.title, look), bg, 4.5);
                    check("edited value", crate::theme::readable(crate::theme::MODIFIED, look), bg, 4.5);
                    check("edge", v.widgets.inactive.bg_stroke.color, bg, 3.0);
                }
                for w in [v.widgets.inactive, v.widgets.hovered, v.widgets.active, v.widgets.open] {
                    check("button", w.fg_stroke.color, w.weak_bg_fill, 4.5);
                }
                check("selected tab", v.selection.stroke.color, v.selection.bg_fill, 4.5);
                check("selected text", v.text_color(), v.selection.bg_fill, 4.5);
                check("disabled button", v.gray_out(v.widgets.inactive.fg_stroke.color), v.gray_out(v.widgets.inactive.weak_bg_fill), 3.0);
                check("main button", crate::theme::on_accent(), crate::theme::accent(), 4.5);
                assert_eq!(Look::of(v), look, "{c:?}");
                // Striped rows are found by their colour (`paint_corners`), so nothing else has it.
                for other in [v.panel_fill, v.window_fill, v.extreme_bg_color, v.widgets.inactive.bg_fill] {
                    assert_ne!(v.faint_bg_color, other, "{look:?} {c:?}");
                }
            }
        }
        set(Colors::default(), false);
        assert!(fails.is_empty(), "{} texts are hard to read:\n{}", fails.len(), fails[..fails.len().min(20)].join("\n"));
    }

    #[test]
    fn the_high_contrast_theme_keeps_its_own_colours() {
        for c in picks() {
            assert_eq!(drawn(Look::Contrast, &c).visuals, crate::theme::base_visuals(Look::Contrast));
        }
    }

    #[test]
    fn colours_are_read_back_as_they_were_written() {
        for c in picks() {
            assert_eq!(Colors::from_json(&c.to_json()), c);
        }
        for bad in [json!(null), json!(3), json!({"preset": "gone"}), json!({"corners": [[1, 2], "x", [300, 0, 0]], "highlight": [1, 2, 3, 4], "title": {}})] {
            assert_eq!(Colors::from_json(&bad), Colors::default());
        }
    }

    #[test]
    fn windows_and_cards_get_the_corner_colours() {
        fn meshes(s: &egui::Shape) -> usize {
            match s {
                egui::Shape::Vec(v) => v.iter().map(meshes).sum(),
                egui::Shape::Mesh(_) => 1,
                _ => 0,
            }
        }
        for (preset, want) in [(0, false), (3, true)] {
            let mut c = Colors::default();
            c.set_preset(preset);
            set(c, false);
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            crate::theme::apply(&ctx, Look::Dark);
            let out = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| crate::theme::card(ui, |ui| ui.label("Gold")));
                paint_corners(ctx);
            });
            assert_eq!(out.shapes.iter().map(|s| meshes(&s.shape)).sum::<usize>() > 0, want, "{}", PRESETS[preset].name);
        }
        set(Colors::default(), false);
    }
}
