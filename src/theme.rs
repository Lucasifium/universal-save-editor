//! Look & feel: Windows system fonts (with egui fallbacks and the system's Japanese, Chinese and
//! Korean fonts when a save needs them), icon glyphs and colours.

use crate::own_colors;
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle};

/// The highlight of the navy and the high contrast colours.
pub const GOLD: Color32 = Color32::from_rgb(232, 195, 106);
/// Near-black text on light fills.
const INK: Color32 = Color32::from_rgb(11, 18, 32);

/// The highlight: headings, the selected tab and the main buttons (under `on_accent` text).
pub fn accent() -> Color32 {
    own_colors::highlight()
}

/// Text on a button filled with `accent`.
pub fn on_accent() -> Color32 {
    text_on(accent())
}

pub const MODIFIED: Color32 = Color32::from_rgb(255, 146, 72);
pub const OK: Color32 = Color32::from_rgb(90, 200, 120);
pub const WARN: Color32 = Color32::from_rgb(235, 190, 80);
pub const ERR: Color32 = Color32::from_rgb(240, 110, 110);
/// The save's own key, shown small beside a friendlier name (as text: through `fg`).
pub const RAW_KEY: Color32 = Color32::from_rgb(120, 150, 185);

/// The colours of game screens, by the name a screen's `color` gives. Even in lightness, and with
/// no brown or olive, which turn muddy on the navy of the dark theme.
pub const GAME_COLORS: [(&str, Color32); 12] = [
    ("rose", Color32::from_rgb(227, 122, 137)),
    ("coral", Color32::from_rgb(231, 134, 110)),
    ("copper", Color32::from_rgb(222, 149, 91)),
    ("brass", Color32::from_rgb(222, 185, 92)),
    ("leaf", Color32::from_rgb(132, 193, 110)),
    ("jade", Color32::from_rgb(91, 190, 145)),
    ("teal", Color32::from_rgb(83, 191, 182)),
    ("sky", Color32::from_rgb(93, 188, 219)),
    ("blue", Color32::from_rgb(105, 161, 232)),
    ("indigo", Color32::from_rgb(140, 145, 234)),
    ("violet", Color32::from_rgb(177, 136, 223)),
    ("orchid", Color32::from_rgb(215, 128, 187)),
];

/// The colour called `color`. A game that names none always gets the same one, picked by its
/// `name`. Where the player set one title colour for every game, it is that one.
pub fn game_color(color: &str, name: &str) -> Color32 {
    if let Some(c) = own_colors::title() {
        return c;
    }
    let picked = GAME_COLORS.iter().find(|(n, _)| *n == color).unwrap_or_else(|| {
        // FNV-1a: short, and the same on every system and in every version.
        let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        &GAME_COLORS[(hash % GAME_COLORS.len() as u64) as usize]
    });
    picked.1
}

/// The name of the game colour nearest in hue to `c` ("" for a grey, which has none).
pub fn nearest_game_color(c: Color32) -> &'static str {
    let Some(hue) = hue(c) else { return "" };
    let off = |g: Color32| {
        let d = (self::hue(g).unwrap_or(0.0) - hue).abs();
        d.min(360.0 - d)
    };
    GAME_COLORS.iter().min_by(|a, b| off(a.1).total_cmp(&off(b.1))).map_or("", |(n, _)| n)
}

/// The hue of `c` in degrees, in Oklab: there, unlike in HSV, equal steps look equally far apart.
fn hue(c: Color32) -> Option<f32> {
    let [r, g, b, _] = egui::Rgba::from(c).to_array();
    let l = (0.412_221_5 * r + 0.536_332_5 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();
    let (x, y) = (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_04 * l + 0.782_771_77 * m - 0.808_675_77 * s);
    (x.hypot(y) >= 0.03).then(|| y.atan2(x).to_degrees().rem_euclid(360.0))
}

/// The type scale: every font size in the program is one of these four steps.
/// Screen titles (the header card's game name, the start page), panel and dialog titles (and
/// big figures on tiles), body text (labels, buttons, values), and captions (tile captions,
/// paths, notes under a row). Only icon glyphs set sizes of their own.
pub mod size {
    pub const TITLE: f32 = 26.0;
    pub const PANEL: f32 = 17.0;
    pub const BODY: f32 = 15.0;
    pub const CAPTION: f32 = 12.5;
}

/// A screen title: the header card's name, the start page's name.
pub fn title(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).family(semibold_family()).size(size::TITLE)
}

/// The title of a panel, card or dialog section.
pub fn panel_title(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).family(semibold_family()).size(size::PANEL)
}

/// Caption-sized text: tile captions, paths, notes under a row.
pub fn caption(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).size(size::CAPTION)
}

/// A proportional font at one of the steps of [`size`] (for text painted directly).
pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

/// The bundled icon font (assets/fonts/Icons.ttf, a few glyphs of Material Symbols Sharp), the
/// same on every system. A new icon has to be added to that file first.
pub mod icon {
    pub const OPEN: &str = "\u{E2C8}";
    pub const SAVE: &str = "\u{E161}";
    pub const UNDO: &str = "\u{E166}";
    pub const REDO: &str = "\u{E15A}";
    pub const SEARCH: &str = "\u{E8B6}";
    pub const HISTORY: &str = "\u{E28E}";
    pub const DOWN: &str = "\u{E313}";
    pub const RIGHT: &str = "\u{E409}";
    pub const REVERT: &str = "\u{E166}";
    pub const WARNING: &str = "\u{E002}";
    pub const CHECK: &str = "\u{E5CA}";
    pub const DELETE: &str = "\u{E872}";
    pub const MENU: &str = "\u{E5D2}";
    pub const MORE: &str = "\u{E5D3}";
}

pub fn icons_family() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn semibold_family() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn load(path: &str) -> Option<FontData> {
    std::fs::read(path).ok().map(FontData::from_owned)
}

/// `load`, reading each file once and keeping it: a font used by two families, or installed
/// again after a change of language, is not held twice.
fn load_shared(path: &str) -> Option<FontData> {
    static READ: std::sync::Mutex<Vec<(String, &[u8])>> = std::sync::Mutex::new(Vec::new());
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, bytes)) = read.iter().find(|(p, _)| p == path) {
        return Some(FontData::from_static(bytes));
    }
    let bytes: &[u8] = std::fs::read(path).ok()?.leak();
    read.push((path.to_string(), bytes));
    Some(FontData::from_static(bytes))
}

/// A font's ascender, descender (negative) and line gap, as fractions of its em.
fn vertical_metrics(data: &FontData) -> Option<[f32; 3]> {
    use ab_glyph::Font as _;
    let font = ab_glyph::FontRef::try_from_slice_and_index(&data.font, data.index).ok()?;
    let em = font.units_per_em()?;
    Some([font.ascent_unscaled() / em, font.descent_unscaled() / em, font.line_gap_unscaled() / em])
}

/// The `y_offset_factor` that puts a fallback font's text on the main font's baseline.
///
/// egui places a fallback glyph at its own ascent, moved by half the difference of the two
/// line heights, so a font with other proportions (most Japanese and Chinese ones) sits above
/// or below the digits and Latin words in the same line.
fn baseline_tweak([ascent, descent, gap]: [f32; 3], [f_ascent, f_descent, f_gap]: [f32; 3]) -> f32 {
    let below = 0.5 * (f_ascent + f_descent - f_gap) - 0.5 * (ascent + descent - gap);
    // egui scales the factor by the fallback font's own height.
    -below / (f_ascent - f_descent)
}

/// Install fonts.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(definitions(false));
}

/// The language (index in `i18n::LANGS`, plus one) the CJK fonts were last installed for; 0 = not yet.
#[cfg(not(test))]
static CJK_ON: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// The tests each have their own language and window, on their own thread.
#[cfg(test)]
thread_local!(static CJK_ON: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

fn cjk_on() -> usize {
    #[cfg(not(test))]
    return CJK_ON.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    CJK_ON.get()
}

fn set_cjk_on(language: usize) {
    #[cfg(not(test))]
    CJK_ON.store(language, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    CJK_ON.set(language);
}

/// Whether `s` has Japanese, Chinese or Korean characters, which the main fonts don't have.
pub fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c as u32,
            0x1100..=0x11FF | 0x2E80..=0x2FDF | 0x3000..=0x30FF | 0x3100..=0x31FF | 0x3200..=0x9FFF
            | 0xA960..=0xA97F | 0xAC00..=0xD7FF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3134F)
    })
}

/// Adds the computer's Japanese, Chinese and Korean fonts as fallbacks, the first time text
/// that needs them shows up (they are large, so they aren't read at start-up). Returns false
/// when none was found (always, in the browser version).
pub fn enable_cjk(ctx: &egui::Context) -> bool {
    // The fonts are ordered by the interface language (a Traditional Chinese interface wants
    // Traditional glyph shapes first), so a language change installs them again.
    let want = crate::i18n::current_index() + 1;
    if cjk_on() == want {
        return true;
    }
    if cjk_fonts().is_empty() {
        return false;
    }
    set_cjk_on(want);
    ctx.set_fonts(definitions(true));
    true
}

/// `enable_cjk` when `text` needs it.
pub fn cjk_for(ctx: &egui::Context, text: &str) {
    if has_cjk(text) {
        enable_cjk(ctx);
    }
}

/// Whether this system has a font for Japanese and Chinese text (the browser version has none).
pub fn cjk_available() -> bool {
    !cjk_fonts().is_empty()
}

/// Font files with Japanese, Chinese and Korean characters on this computer, one per script
/// where the system splits them. The script of the interface language comes first, so shared
/// Han characters take that language's glyph shapes; the rest keep a fixed order.
fn cjk_fonts() -> Vec<String> {
    if cfg!(target_arch = "wasm32") {
        return vec![];
    }
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let w = |name: &str| format!("{win}\\Fonts\\{name}");
    // (script, candidate files); the first file that exists in a group is used.
    let mut groups: Vec<(&str, Vec<String>)> = if cfg!(windows) {
        vec![
            ("ja", vec![w("YuGothM.ttc"), w("YuGothR.ttc"), w("meiryo.ttc"), w("msgothic.ttc")]),
            ("sc", vec![w("msyh.ttc"), w("msyh.ttf"), w("simsun.ttc")]),
            ("tc", vec![w("msjh.ttc"), w("msjh.ttf"), w("mingliu.ttc")]),
            ("ko", vec![w("malgun.ttf"), w("gulim.ttc")]),
        ]
    } else if cfg!(target_os = "macos") {
        vec![
            ("ja", vec!["/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc".into(), "/System/Library/Fonts/Hiragino Sans GB.ttc".into(), "/System/Library/Fonts/STHeiti Light.ttc".into(), "/System/Library/Fonts/Supplemental/Arial Unicode.ttf".into(), "/Library/Fonts/Arial Unicode.ttf".into()]),
            ("sc", vec!["/System/Library/Fonts/Hiragino Sans GB.ttc".into()]),
            // Hiragino Sans GB holds the Traditional characters in a regular weight; STHeiti Medium
            // made every line of a Traditional Chinese interface look bold.
            ("tc", vec!["/System/Library/Fonts/Hiragino Sans GB.ttc".into(), "/System/Library/Fonts/PingFang.ttc".into(), "/System/Library/Fonts/STHeiti Medium.ttc".into()]),
            ("ko", vec!["/System/Library/Fonts/AppleSDGothicNeo.ttc".into()]),
        ]
    } else if cfg!(target_os = "android") {
        vec![("ja", vec!["/system/fonts/NotoSansCJK-Regular.ttc".into(), "/system/fonts/NotoSansSC-Regular.otf".into(), "/system/fonts/DroidSansFallback.ttf".into()])]
    } else {
        let dirs = ["/usr/share/fonts/opentype/noto", "/usr/share/fonts/noto-cjk", "/usr/share/fonts/google-noto-cjk"];
        // Per-script Noto files, where the distribution splits them, give the right glyph shapes.
        let per = |s: &str| dirs.iter().map(|d| format!("{d}/NotoSansCJK{s}-Regular.otf")).collect::<Vec<_>>();
        vec![
            ("sc", per("sc")),
            ("tc", per("tc")),
            ("ko", per("kr")),
            (
                "ja",
                vec![
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".into(),
                    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc".into(),
                    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc".into(),
                    "/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc".into(),
                    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc".into(),
                    "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc".into(),
                    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf".into(),
                    "/usr/share/fonts/google-droid/DroidSansFallbackFull.ttf".into(),
                ],
            ),
        ]
    };
    let first = match crate::i18n::current().code {
        "zh-CN" => "sc",
        "zh-TW" => "tc",
        "ko" => "ko",
        _ => "ja",
    };
    // Stable: the language's own script first, the others as listed.
    groups.sort_by_key(|(script, _)| *script != first);
    let mut found: Vec<String> = groups.into_iter().filter_map(|(_, g)| g.into_iter().find(|p| std::path::Path::new(p).is_file())).collect();
    // One file can serve two scripts; it is loaded once.
    let mut seen = std::collections::HashSet::new();
    found.retain(|p| seen.insert(p.clone()));
    // The Linux per-script files and the all-in-one collection overlap: the first two suffice.
    if cfg!(all(unix, not(target_os = "macos"), not(target_os = "android"))) {
        return found.into_iter().take(2).collect();
    }
    found
}

fn definitions(cjk: bool) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let f = |name: &str| format!("{win}\\Fonts\\{name}");

    // The program's own typeface comes first; the system's fonts fill in what it lacks.
    fonts.font_data.insert("nunito".into(), FontData::from_static(include_bytes!("../assets/fonts/NunitoSans-Regular.ttf")));
    fonts.font_data.insert("nunito_bold".into(), FontData::from_static(include_bytes!("../assets/fonts/NunitoSans-Bold.ttf")));
    let mut prop_front = vec!["nunito".to_string()];
    if let Some(d) = load(&f("segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), d);
        prop_front.push("segoe".to_string());
    }
    for (i, name) in prop_front.iter().enumerate() {
        fonts.families.entry(FontFamily::Proportional).or_default().insert(i, name.clone());
    }
    if let Some(d) = load(&f("consola.ttf")) {
        fonts.font_data.insert("consolas".into(), d);
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "consolas".into());
    }
    // Symbol fallback (arrows, shapes) after the main fonts.
    if let Some(d) = load(&f("seguisym.ttf")) {
        fonts.font_data.insert("segoe_sym".into(), d);
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push("segoe_sym".into());
        }
    }

    // Japanese, Chinese and Korean after the text fonts, so Latin text keeps its look, but
    // before the symbol fonts: those carry heavy picture forms of the full-width "?", "!" and
    // brackets that Japanese and Chinese sentences are full of.
    if cjk {
        // The baseline to meet differs between the two families, so each gets its own copy
        // of the settings (the file itself is shared).
        let families = [(FontFamily::Proportional, ""), (FontFamily::Monospace, "_mono")].map(|(fam, suffix)| {
            let first = fonts.families.get(&fam).and_then(|l| l.first());
            let main = first.and_then(|n| fonts.font_data.get(n)).and_then(vertical_metrics);
            (fam, suffix, main)
        });
        for (i, path) in cjk_fonts().iter().enumerate() {
            let Some(d) = load_shared(path) else { continue };
            let own = vertical_metrics(&d);
            for (fam, suffix, main) in &families {
                let mut d = d.clone();
                if let (Some(main), Some(own)) = (*main, own) {
                    d.tweak.y_offset_factor = baseline_tweak(main, own);
                }
                let name = format!("cjk{i}{suffix}");
                fonts.font_data.insert(name.clone(), d);
                let list = fonts.families.entry(fam.clone()).or_default();
                let at = list.iter().position(|n| n == "NotoEmoji-Regular" || n == "emoji-icon-font" || n == "segoe_sym").unwrap_or(list.len());
                list.insert(at, name);
            }
        }
    }

    let mut semibold = vec!["nunito_bold".to_string()];
    if let Some(d) = load(&f("seguisb.ttf")) {
        fonts.font_data.insert("segoe_sb".into(), d);
        semibold.push("segoe_sb".to_string());
    }
    semibold.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(semibold_family(), semibold);

    fonts.font_data.insert("icons".into(), FontData::from_static(include_bytes!("../assets/fonts/Icons.ttf")));
    let mut icon_fam = vec!["icons".to_string()];
    icon_fam.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(icons_family(), icon_fam);

    fonts
}

/// The colours the window is drawn in. Made from a plain `dark` flag where only the dark and the
/// light ones matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Light,
    Dark,
    /// White on black with bright edges. egui knows it as a dark theme.
    Contrast,
}

impl Look {
    pub const ALL: [Look; 3] = [Look::Light, Look::Dark, Look::Contrast];

    /// The look these visuals belong to.
    pub fn of(v: &egui::Visuals) -> Look {
        match v.dark_mode {
            false => Look::Light,
            true if v.panel_fill == Color32::BLACK => Look::Contrast,
            true => Look::Dark,
        }
    }

    pub fn is_dark(self) -> bool {
        self != Look::Light
    }

    /// The least contrast text has against what is behind it.
    fn text_contrast(self) -> f32 {
        if self == Look::Contrast {
            7.0
        } else {
            4.5
        }
    }
}

impl From<bool> for Look {
    fn from(dark: bool) -> Look {
        if dark {
            Look::Dark
        } else {
            Look::Light
        }
    }
}

/// The theme picked in Preferences or the View menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Dark,
    Light,
    Contrast,
    /// Whichever of dark and light the system uses.
    System,
}

pub fn apply(ctx: &egui::Context, look: impl Into<Look>) {
    let look = look.into();
    set_style(ctx, look);
    // Pin the theme: otherwise egui follows the system (or browser) theme and, where that
    // differs from this setting, draws its own default style instead of this one.
    ctx.set_theme(if look.is_dark() { egui::Theme::Dark } else { egui::Theme::Light });
}

/// The theme the player picked. `Choice::System` changes with the system while the program runs,
/// and uses `dark`, the last of dark and light chosen, where the system says nothing.
pub fn apply_choice(ctx: &egui::Context, choice: Choice, dark: bool) {
    match choice {
        Choice::Dark => return apply(ctx, Look::Dark),
        Choice::Light => return apply(ctx, Look::Light),
        Choice::Contrast => return apply(ctx, Look::Contrast),
        Choice::System => {}
    }
    set_style(ctx, Look::Dark);
    set_style(ctx, Look::Light);
    ctx.options_mut(|o| o.fallback_theme = if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.set_theme(egui::ThemePreference::System);
}

/// The gaps between controls.
pub const ITEM_SPACING: egui::Vec2 = egui::vec2(8.0, 6.0);
/// Buttons, drop-downs and text boxes all come out one height (the typeface's lines are tall, so
/// more padding than this made buttons and drop-downs taller than the boxes).
pub const BUTTON_PADDING: egui::Vec2 = egui::vec2(10.0, 3.0);

/// Sets this program's style for one look (the high contrast one takes the dark theme's place).
fn set_style(ctx: &egui::Context, look: Look) {
    let theme = if look.is_dark() { egui::Theme::Dark } else { egui::Theme::Light };
    let mut style = (*ctx.style_of(theme)).clone();
    style.text_styles = [
        (TextStyle::Small, FontId::new(size::CAPTION, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(size::BODY, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(size::BODY, FontFamily::Proportional)),
        // Window titles and `ui.heading`: the panel step.
        (TextStyle::Heading, FontId::new(size::PANEL, semibold_family())),
        (TextStyle::Monospace, FontId::new(14.0, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = ITEM_SPACING;
    style.spacing.button_padding = BUTTON_PADDING;
    style.spacing.interact_size.y = 28.0;

    style.visuals = visuals(look);
    ctx.set_style_of(theme, style);
}

/// The colours `look` is drawn in, with the player's own (see `own_colors`).
pub fn visuals(look: impl Into<Look>) -> egui::Visuals {
    own_colors::with(look.into(), |d| d.visuals.clone())
}

/// The navy colours of a look, from which the player's own start. Text keeps at least 4.5:1 (7:1 in the high contrast one) against every
/// background it is drawn on, and the edges of controls and the focus ring 3:1 (the tests below
/// check).
pub fn base_visuals(look: Look) -> egui::Visuals {
    let mut v = if look.is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
    // Square corners everywhere: windows, menus and controls.
    let rounding = Rounding::ZERO;
    v.window_rounding = rounding;
    v.menu_rounding = rounding;
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = rounding;
    }
    v.hyperlink_color = base_focus(look);
    // The edge of text boxes, check boxes, drop-downs and buttons: without it a text box is
    // hard to tell from the panel around it.
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, base_edge(look));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, base_focus(look));
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, base_focus(look));
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, base_focus(look));
    v.window_stroke = Stroke::new(1.0_f32, base_edge(look));
    match look {
    Look::Contrast => {
        v.panel_fill = Color32::BLACK;
        v.window_fill = Color32::BLACK;
        v.extreme_bg_color = Color32::BLACK;
        v.faint_bg_color = Color32::from_gray(22);
        v.selection.bg_fill = Color32::from_rgb(0, 60, 140);
        v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        for w in [&mut v.widgets.inactive, &mut v.widgets.open] {
            w.weak_bg_fill = Color32::from_gray(40);
            w.bg_fill = Color32::from_gray(40);
        }
        v.widgets.hovered.weak_bg_fill = Color32::from_gray(62);
        v.widgets.hovered.bg_fill = Color32::from_gray(62);
        v.widgets.active.weak_bg_fill = Color32::from_gray(82);
        v.widgets.active.bg_fill = Color32::from_gray(82);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.fg_stroke.color = Color32::WHITE;
        }
        v.widgets.noninteractive.bg_stroke.color = Color32::from_gray(150);
        v.widgets.noninteractive.weak_bg_fill = Color32::from_gray(74);
    }
    Look::Dark => {
        v.panel_fill = Color32::from_rgb(11, 18, 32);
        v.window_fill = Color32::from_rgb(18, 27, 48);
        v.extreme_bg_color = Color32::from_rgb(7, 12, 23);
        v.faint_bg_color = Color32::from_rgb(25, 36, 62);
        v.selection.bg_fill = Color32::from_rgb(38, 52, 94);
        v.selection.stroke = Stroke::new(1.0_f32, GOLD);
        for w in [&mut v.widgets.inactive, &mut v.widgets.open] {
            w.weak_bg_fill = Color32::from_rgb(32, 45, 80);
            w.bg_fill = Color32::from_rgb(32, 45, 80);
        }
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(42, 58, 100);
        v.widgets.hovered.bg_fill = Color32::from_rgb(42, 58, 100);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(52, 70, 118);
        v.widgets.active.bg_fill = Color32::from_rgb(52, 70, 118);
        v.widgets.noninteractive.bg_stroke.color = Color32::from_rgb(51, 66, 107);
        // Faint ("weak") text is half-way between the text colour and this one, as are disabled
        // controls: these two keep faint text readable.
        v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(214, 220, 236);
        // Button text, and the text in text boxes (also where it is selected, on the selection fill).
        v.widgets.inactive.fg_stroke.color = Color32::from_rgb(214, 220, 236);
        // Also what disabled controls fade towards: no lighter than a button, or a disabled
        // button would look lit.
        v.widgets.noninteractive.weak_bg_fill = Color32::from_rgb(46, 60, 94);
    }
    Look::Light => {
        v.panel_fill = Color32::from_rgb(230, 235, 244);
        v.window_fill = Color32::from_rgb(246, 248, 252);
        v.extreme_bg_color = Color32::WHITE;
        v.faint_bg_color = Color32::from_rgb(236, 240, 248);
        v.selection.bg_fill = Color32::from_rgb(200, 211, 240);
        v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(24, 34, 60));
        for w in [&mut v.widgets.inactive, &mut v.widgets.open] {
            w.weak_bg_fill = Color32::from_rgb(218, 225, 238);
            w.bg_fill = Color32::from_rgb(218, 225, 238);
        }
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(204, 214, 234);
        v.widgets.hovered.bg_fill = Color32::from_rgb(204, 214, 234);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(190, 202, 228);
        v.widgets.active.bg_fill = Color32::from_rgb(190, 202, 228);
        v.widgets.noninteractive.bg_stroke.color = Color32::from_rgb(178, 189, 214);
        v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(24, 34, 60);
        v.widgets.inactive.fg_stroke.color = Color32::from_rgb(24, 34, 60);
        v.widgets.hovered.fg_stroke.color = Color32::from_rgb(12, 20, 40);
        v.widgets.active.fg_stroke.color = Color32::from_rgb(12, 20, 40);
        v.widgets.noninteractive.weak_bg_fill = Color32::from_rgb(150, 160, 184);
    }
    }
    // The background text stands out from least.
    let worst = if look.is_dark() { v.faint_bg_color } else { v.panel_fill };
    // egui's own error and warning text (pure red and orange are too faint on these backgrounds).
    v.error_fg_color = readable_on(ERR, look, worst);
    v.warn_fg_color = readable_on(WARN, look, worst);
    v
}

/// Room inside windows and dialogs: egui's 6 px left their text and buttons touching the
/// window's edge. Phone-width screens keep 6 px, where every pixel of width counts.
pub fn fit_window_margin(ctx: &egui::Context) {
    let m = if ctx.screen_rect().width() < 640.0 { 6.0 } else { 12.0 };
    if ctx.style().spacing.window_margin.left != m {
        ctx.style_mut(|s| s.spacing.window_margin = egui::Margin::same(m));
    }
}

/// Faint text for places where the plain faint colour drops under 4.5:1: a tile's tinted fill,
/// a button's fill. A third of the way from faint towards the normal text colour.
pub fn dim(ui: &egui::Ui) -> Color32 {
    let (a, b) = (ui.visuals().weak_text_color(), ui.visuals().text_color());
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * 0.35).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Links and the keyboard focus ring.
pub fn focus_color(look: impl Into<Look>) -> Color32 {
    own_colors::with(look.into(), |d| d.focus)
}

/// The edge of a control (a text box, a switch that is off).
pub fn edge_color(look: impl Into<Look>) -> Color32 {
    own_colors::with(look.into(), |d| d.visuals.widgets.inactive.bg_stroke.color)
}

/// `focus_color` of the navy colours.
pub fn base_focus(look: Look) -> Color32 {
    match look {
        Look::Contrast => Color32::from_rgb(255, 214, 92),
        Look::Dark => GOLD,
        Look::Light => Color32::from_rgb(40, 60, 140),
    }
}

/// `edge_color` of the navy colours.
fn base_edge(look: Look) -> Color32 {
    match look {
        Look::Contrast => Color32::from_gray(210),
        Look::Dark => Color32::from_rgb(91, 111, 166),
        Look::Light => Color32::from_rgb(90, 106, 150),
    }
}

/// The text colour for a control filled with `fill`: white or `INK`, whichever reads
/// better, and black on the few mid-tones where neither reaches 4.5:1.
pub fn text_on(fill: Color32) -> Color32 {
    let best = if contrast(Color32::WHITE, fill) >= contrast(INK, fill) { Color32::WHITE } else { INK };
    if contrast(best, fill) >= 4.5 {
        best
    } else {
        Color32::BLACK
    }
}

/// The relative luminance of a colour, as WCAG defines it (0 to 1).
pub fn luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// The contrast ratio of two colours, as WCAG defines it (1 to 21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `c` drawn at `alpha` over `bg` (how a tinted chip or strip ends up looking).
fn over(c: Color32, alpha: f32, bg: Color32) -> Color32 {
    let m = |f: u8, b: u8| (f as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
    Color32::from_rgb(m(c.r(), bg.r()), m(c.g(), bg.g()), m(c.b(), bg.b()))
}

/// A version of a status colour (`OK`, `WARN`, `ERR`, `MODIFIED`, `accent()`…) that reads as text
/// (4.5:1, or 7:1 in high contrast) on every background of the theme: the colour itself where it
/// already does, otherwise moved toward white (dark themes) or black (light theme) until it does.
pub fn readable(c: Color32, look: impl Into<Look>) -> Color32 {
    let look = look.into();
    readable_on(c, look, own_colors::with(look, |d| d.worst))
}

/// `readable` against `worst`, the background text stands out from least, and against chips and
/// strips on it tinted with the colour itself.
pub fn readable_on(c: Color32, look: Look, worst: Color32) -> Color32 {
    let dark = look.is_dark();
    let bgs = [worst, over(c, 0.18, worst)];
    let mut out = if dark {
        c
    } else {
        let d = |v: u8| (v as f32 * 0.55) as u8;
        Color32::from_rgb(d(c.r()), d(c.g()), d(c.b()))
    };
    let target = if dark { 255.0 } else { 0.0 };
    for _ in 0..20 {
        if bgs.iter().all(|&bg| contrast(out, bg) >= look.text_contrast() + 0.1) {
            break;
        }
        let m = |v: u8| (v as f32 + (target - v as f32) * 0.1).round() as u8;
        out = Color32::from_rgb(m(out.r()), m(out.g()), m(out.b()));
    }
    out
}

/// Underlines the selected tab: its fill alone is too close to the panel behind it to tell
/// which tab is open.
pub fn mark_selected(ui: &egui::Ui, r: &egui::Response, selected: bool) {
    if selected {
        let y = r.rect.bottom() - 1.0;
        ui.painter().hline(r.rect.x_range(), y, egui::Stroke::new(2.0_f32, fg(ui, accent())));
    }
}

/// Text version of a status colour that stays readable on the current background.
pub fn fg(ui: &egui::Ui, c: Color32) -> Color32 {
    readable(c, Look::of(ui.visuals()))
}

/// Draws a ring around the control that has keyboard focus while the keyboard is being used to
/// move between controls (Tab; a click hides it again). egui's own focus look is a thin edge that
/// frameless buttons, switches and section rows don't have. Call it once a frame, last.
pub fn focus_ring(ctx: &egui::Context, pad: bool) {
    let key = egui::Id::new("keyboard_focus_ring");
    let tabbed = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: true, .. })));
    let clicked = ctx.input(|i| i.pointer.any_pressed());
    let mut on = ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    if tabbed {
        on = true;
    }
    if clicked {
        on = false;
    }
    ctx.data_mut(|d| d.insert_temp(key, on));
    if !on && !pad {
        return;
    }
    let Some(id) = ctx.memory(|m| m.focused()) else { return };
    let Some(r) = ctx.read_response(id) else { return };
    // Windows and scroll areas take part in Tab too, but have nothing to press: no ring around them.
    if !r.sense.click || id == r.layer_id.id.with("move") || !r.interact_rect.is_positive() {
        return;
    }
    let color = focus_color(Look::of(&ctx.style().visuals));
    let painter = ctx.layer_painter(r.layer_id);
    if pad {
        // Seen from further away: thicker, with a line of the background on both sides.
        let halo = ctx.style().visuals.extreme_bg_color;
        painter.rect_stroke(r.interact_rect.expand(3.0), Rounding::ZERO, Stroke::new(7.0_f32, halo));
        painter.rect_stroke(r.interact_rect.expand(3.0), Rounding::ZERO, Stroke::new(4.0_f32, color));
    } else {
        painter.rect_stroke(r.interact_rect.expand(2.0), Rounding::ZERO, Stroke::new(2.0_f32, color));
    }
}

/// A "window" container for grouping related controls: a panel with a double-line edge.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // The window colour, so striped rows (drawn in the faint colour) show inside a card.
    let fill = ui.visuals().window_fill;
    let out = egui::Frame::none().fill(fill).inner_margin(egui::Margin::same(16.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Not justified, even inside `ui.columns` (whose columns are): a justified label
        // spreads its wrapped lines across the width.
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner
    });
    double_edge(ui, out.response.rect, edge_color(Look::of(ui.visuals())));
    out.inner
}

/// The double-line edge of a card: a line in `color` around `rect` and a fainter one just inside it.
pub fn double_edge(ui: &egui::Ui, rect: egui::Rect, color: Color32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    p.rect_stroke(rect.shrink(0.5), Rounding::ZERO, Stroke::new(1.0_f32, color));
    p.rect_stroke(rect.shrink(3.5), Rounding::ZERO, Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color));
}

/// A card heading, in the accent colour.
pub fn heading(ui: &egui::Ui, text: &str) -> egui::RichText {
    egui::RichText::new(text).family(semibold_family()).size(size::BODY).extra_letter_spacing(0.6).color(fg(ui, accent()))
}

/// The small diamond drawn before a card heading, centred on `c` (in the card's margin).
pub fn diamond(ui: &egui::Ui, c: egui::Pos2) {
    let r = 2.5;
    let points = vec![egui::pos2(c.x, c.y - r), egui::pos2(c.x + r, c.y), egui::pos2(c.x, c.y + r), egui::pos2(c.x - r, c.y)];
    ui.painter().add(egui::Shape::convex_polygon(points, fg(ui, accent()), Stroke::NONE));
}

/// Backgrounds of bytes in the hex view (selected, named by a label, part of a search hit), under white text.
pub const HEX_SELECTED: Color32 = Color32::from_rgb(56, 76, 150);
pub const HEX_LABELED: Color32 = Color32::from_rgb(30, 110, 60);
pub const HEX_FOUND: Color32 = Color32::from_rgb(120, 90, 20);

/// One of the `HEX_` colours for this window: darker in high contrast, where the white text on it
/// has to stand out more.
pub fn hex_fill(ui: &egui::Ui, c: Color32) -> Color32 {
    hex_fill_in(Look::of(ui.visuals()), c)
}

fn hex_fill_in(look: Look, c: Color32) -> Color32 {
    if look == Look::Contrast {
        over(c, 0.8, Color32::BLACK)
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_fallback_font_is_moved_onto_the_main_baseline() {
        let (main, tall) = ([1.0, -0.35, 0.0], [0.88, -0.12, 0.5]);
        // Where egui puts each baseline in a line set by the main font, in ems.
        let height = |[a, d, g]: [f32; 3]| a - d + g;
        let placed = tall[0] + 0.5 * (height(main) - height(tall)) + super::baseline_tweak(main, tall) * (tall[0] - tall[1]);
        assert!((placed - main[0]).abs() < 1e-5, "{placed} and {}", main[0]);
        assert_eq!(super::baseline_tweak(main, main), 0.0);
    }

    use super::*;

    const EDGE: f32 = 3.0;

    fn check(what: &str, fg: Color32, bgs: &[(&str, Color32)], min: f32, fails: &mut Vec<String>) {
        for (name, bg) in bgs {
            let r = contrast(fg, *bg);
            if r < min {
                fails.push(format!("{what} {fg:?} on {name} {bg:?}: {r:.2} < {min}"));
            }
        }
    }

    /// "Same as the system" follows the system's theme as it changes while the program runs:
    /// the window reports the theme with every frame's input (egui-winit passes on the
    /// system's change), and egui picks the matching style, so nothing is done per frame here.
    /// Where the system reports nothing, the dark or light last chosen stays.
    #[test]
    fn same_as_the_system_follows_a_change_of_the_system_theme() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        apply_choice(&ctx, Choice::System, true);
        let dark_with = |sys: Option<egui::Theme>| {
            let mut dark = None;
            let _ = ctx.run(egui::RawInput { system_theme: sys, ..Default::default() }, |ctx| dark = Some(ctx.style().visuals.dark_mode));
            dark.unwrap_or_default()
        };
        assert!(!dark_with(Some(egui::Theme::Light)));
        assert!(dark_with(Some(egui::Theme::Dark)));
        assert!(!dark_with(Some(egui::Theme::Light)), "and back again");
        assert!(dark_with(None), "the system says nothing: the last choice (dark)");
        apply_choice(&ctx, Choice::System, false);
        assert!(!dark_with(None), "the last choice (light)");
        // Both styles are this program's own, not egui's plain ones.
        assert_eq!(ctx.style_of(egui::Theme::Light).visuals, visuals(false));
        assert_eq!(ctx.style_of(egui::Theme::Dark).visuals, visuals(true));
        // Picking dark or light stops following the system.
        apply_choice(&ctx, Choice::Light, false);
        assert!(!dark_with(Some(egui::Theme::Dark)));
        // So does high contrast, and the plain dark colours come back after it.
        apply_choice(&ctx, Choice::Contrast, false);
        assert!(dark_with(Some(egui::Theme::Light)));
        assert_eq!(Look::of(&ctx.style().visuals), Look::Contrast);
        apply_choice(&ctx, Choice::System, false);
        assert!(dark_with(Some(egui::Theme::Dark)));
        assert_eq!(Look::of(&ctx.style().visuals), Look::Dark);
    }

    /// Every font size comes from the type scale (`size`): no size written as a number elsewhere,
    /// except icon glyphs and the item cells' fitted titles.
    #[test]
    fn font_sizes_come_from_the_type_scale() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut files = vec![];
        for dir in base::repo::sources() {
            walk(&dir, &mut files);
        }
        let literal = |l: &str| {
            [".size(", "FontId::proportional(", "FontId::new("].iter().any(|pat| {
                l.match_indices(pat).any(|(i, _)| l[i + pat.len()..].starts_with(|c: char| c.is_ascii_digit()))
            })
        };
        let mut bad = vec![];
        for f in files {
            if f.ends_with("theme.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            for (n, l) in text.lines().enumerate() {
                let icon = l.contains("icon(") || l.contains("icons_family") || l.contains("PHONE_MENU");
                if literal(l) && !icon && !l.contains("proportional(pt)") {
                    bad.push(format!("{}:{}: {}", f.display(), n + 1, l.trim()));
                }
            }
        }
        assert!(bad.is_empty(), "font sizes off the type scale (use theme::size, theme::title, panel_title or caption):\n{}", bad.join("\n"));
    }

    #[test]
    fn contrast_formula() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.001);
        assert!((contrast(Color32::from_gray(118), Color32::WHITE) - 4.54).abs() < 0.02);
    }

    /// Every text and control colour against the backgrounds it is drawn on, in every theme.
    #[test]
    fn every_theme_meets_contrast_minimums() {
        let mut fails = vec![];
        for look in Look::ALL {
            let t = format!("{look:?}");
            let text = look.text_contrast();
            let v = visuals(look);
            let surfaces = [("panel", v.panel_fill), ("window", v.window_fill), ("card", v.faint_bg_color), ("text box", v.extreme_bg_color)];
            for (what, c) in [("text", v.text_color()), ("faint text", v.weak_text_color()), ("strong text", v.strong_text_color()), ("link", v.hyperlink_color), ("error text", v.error_fg_color), ("warning text", v.warn_fg_color)] {
                check(&format!("{t} {what}"), c, &surfaces, text, &mut fails);
            }
            // Button text on the button, at rest, under the pointer and pressed or focused.
            for (what, w) in [("button", v.widgets.inactive), ("hovered button", v.widgets.hovered), ("active button", v.widgets.active), ("open menu", v.widgets.open)] {
                check(&format!("{t} {what} text"), w.fg_stroke.color, &[(what, w.weak_bg_fill)], text, &mut fails);
            }
            // Selected tabs and list rows, and text selected in a text box.
            check(&format!("{t} selected label"), v.selection.stroke.color, &[("selection", v.selection.bg_fill)], text, &mut fails);
            // A text box draws its text in the inactive widget colour (egui's TextEdit), selected or not.
            let typed = v.widgets.inactive.text_color();
            check(&format!("{t} typed text"), typed, &[("text box", v.extreme_bg_color)], text, &mut fails);
            check(&format!("{t} selected typed text"), typed, &[("selection", v.selection.bg_fill)], text, &mut fails);
            check(&format!("{t} selected label text"), v.text_color(), &[("selection", v.selection.bg_fill)], text, &mut fails);
            // Edges that identify a control, and the focus indicators.
            check(&format!("{t} control edge"), v.widgets.inactive.bg_stroke.color, &surfaces, EDGE, &mut fails);
            check(&format!("{t} hovered edge"), v.widgets.hovered.bg_stroke.color, &surfaces, EDGE, &mut fails);
            check(&format!("{t} focused edge"), v.widgets.active.bg_stroke.color, &surfaces, EDGE, &mut fails);
            check(&format!("{t} text box focus"), v.selection.stroke.color, &[("text box", v.extreme_bg_color), ("panel", v.panel_fill), ("window", v.window_fill)], EDGE, &mut fails);
            check(&format!("{t} focus ring"), focus_color(look), &surfaces, EDGE, &mut fails);
            check(&format!("{t} switch on"), readable(accent(), look), &surfaces[..3], EDGE, &mut fails);
            // Status colours as text, on plain backgrounds and on chips and strips tinted with them.
            for (what, c) in [("accent", accent()), ("MODIFIED", MODIFIED), ("OK", OK), ("WARN", WARN), ("ERR", ERR), ("raw key", RAW_KEY)] {
                let fg = readable(c, look);
                let mut bgs: Vec<(&str, Color32)> = surfaces.to_vec();
                for (name, bg) in [("chip on panel", v.panel_fill), ("chip on window", v.window_fill), ("chip on card", v.faint_bg_color)] {
                    bgs.push((name, over(c, 0.18, bg)));
                }
                check(&format!("{t} {what}"), fg, &bgs, text, &mut fails);
            }
            // Game colours, as the title of the header card and figures on cards.
            for (n, c) in GAME_COLORS {
                check(&format!("{t} {n} title"), readable(c, look), &surfaces, text, &mut fails);
            }
        }
        for (n, c) in GAME_COLORS {
            check("chip text", text_on(c), &[(n, c)], 4.5, &mut fails);
        }
        // Filled buttons look the same in every theme.
        check("main button text", on_accent(), &[("main button", accent())], 7.0, &mut fails);
        for look in Look::ALL {
            for (what, bg) in [("selected byte", HEX_SELECTED), ("labelled byte", HEX_LABELED), ("found byte", HEX_FOUND)] {
                check("white text", Color32::WHITE, &[(what, hex_fill_in(look, bg))], look.text_contrast(), &mut fails);
            }
        }
        assert!(fails.is_empty(), "contrast below the minimum:\n{}", fails.join("\n"));
    }

    #[test]
    fn game_colours_are_found_by_name_and_by_hue() {
        for (n, c) in GAME_COLORS {
            assert_eq!(nearest_game_color(c), n);
            assert_eq!(game_color(n, "Any game"), c);
        }
        // Olive, brown, red and a grey.
        assert_eq!(nearest_game_color(Color32::from_rgb(110, 120, 80)), "leaf");
        assert_eq!(nearest_game_color(Color32::from_rgb(150, 110, 60)), "copper");
        assert_eq!(nearest_game_color(Color32::from_rgb(170, 60, 50)), "coral");
        assert_eq!(nearest_game_color(Color32::from_rgb(120, 120, 120)), "");
        // A game without one keeps its colour from version to version.
        assert_eq!(game_color("", "Any game"), game_color("jade", ""));
    }

    /// Colours that already pass are left as they were.
    #[test]
    fn readable_keeps_colours_that_already_pass() {
        assert_eq!(readable(OK, true), OK);
        assert_eq!(readable(ERR, false), Color32::from_rgb(132, 60, 60));
    }

    /// Every icon is in the bundled font: a missing one would show as a box.
    #[test]
    fn every_icon_is_in_the_icon_font() {
        use ab_glyph::Font as _;
        let font = ab_glyph::FontRef::try_from_slice(include_bytes!("../assets/fonts/Icons.ttf")).unwrap();
        let all = [icon::OPEN, icon::SAVE, icon::UNDO, icon::REDO, icon::SEARCH, icon::HISTORY, icon::DOWN, icon::RIGHT, icon::REVERT, icon::WARNING, icon::CHECK, icon::DELETE, icon::MENU, icon::MORE];
        for c in all.iter().flat_map(|i| i.chars()) {
            assert_ne!(font.glyph_id(c).0, 0, "U+{:X}", c as u32);
        }
    }
}
