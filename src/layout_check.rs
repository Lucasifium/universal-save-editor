//! Layout checks for every game screen. Each screen is drawn off-screen from a made-up save the
//! way the window draws it (a scroll area as wide as the window; every panel at the full width it
//! has when its tab is open, all shown at once; each page of a screen with pages), at a desktop
//! width (1150 px) and a phone width (390 px). A check fails on:
//!
//! * text wider than the box it is drawn in (cut off, or spilling into its neighbour);
//! * anything drawn past the right edge of the window, so the screen has to be scrolled sideways
//!   to see it (a table inside its own sideways-scrolling area is fine);
//! * at the desktop width, a panel of three or more rows whose content uses under half of its
//!   width: such a panel should lay its rows out in columns.
//!
//! Made-up saves: the table-driven screens fill their own spec; a hand-written screen opens the
//! sample a reader's tests build where one exists, and otherwise a save made of the values the
//! screen asked for while it was drawn (repeated until it asks for nothing new).

use crate::formats::{decode_with, Content, Decoded, Options};
use crate::game_ui::{self, Game, GameCtx};
use crate::tree::TreeDoc;
use crate::widgets::ScrollLock;
use eframe::egui;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeSet;

/// A panel as it was drawn: the room inside it and what its content took.
#[derive(Clone, Debug)]
struct PanelSeen {
    title: String,
    inner: egui::Rect,
    content: egui::Rect,
}

thread_local! {
    /// Pointers the screen read, while a save is being made up for it.
    static READS: RefCell<Option<BTreeSet<String>>> = const { RefCell::new(None) };
    /// Values the screen drew a box, switch or drop-down for, while that is asked for.
    static EDITORS: RefCell<Option<BTreeSet<String>>> = const { RefCell::new(None) };
    /// The same, each as often as it was drawn.
    static DRAWN: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    /// Rows of tabs inside the screen, with how many each has, noted along with those.
    static TABS: RefCell<Vec<(String, usize)>> = const { RefCell::new(vec![]) };
    /// Panels drawn, while a frame is being checked.
    static PANELS: RefCell<Option<Vec<PanelSeen>>> = const { RefCell::new(None) };
    /// Every tab drawn at once, each laid out as when it is the open one (see `columns`).
    static STACKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Read by `game_ui::columns`: panels go one under the other, as tabs do, though all are shown.
pub(crate) fn stacking() -> bool {
    STACKING.with(|s| s.get())
}

/// Read by `game_ui::long_rows`: every row of a long table is drawn, also those out of view.
pub(crate) fn every_row() -> bool {
    stacking() || EDITORS.with(|e| e.borrow().is_some())
}

/// Called by `GameCtx::get`: notes the pointer while a save is being made up.
pub(crate) fn note_read(p: &str) {
    READS.with(|r| {
        if let Some(s) = r.borrow_mut().as_mut() {
            if s.len() < 5000 {
                s.insert(p.to_string());
            }
        }
    });
}

thread_local! {
    /// Panels that scroll sideways, or will from the next frame on: title, room and the width of what is in them.
    static SIDEWAYS: std::cell::RefCell<Vec<(String, f32, f32)>> = const { std::cell::RefCell::new(vec![]) };
}

thread_local! {
    /// The limits shown after or under number boxes, and the boxes.
    static LIMITS: std::cell::RefCell<(Vec<(egui::Rect, String)>, Vec<egui::Rect>)> = const { std::cell::RefCell::new((vec![], vec![])) };
}

pub(crate) fn note_limit(at: egui::Rect, text: &str) {
    LIMITS.with(|l| l.borrow_mut().0.push((at, text.to_string())));
}

pub(crate) fn note_box(at: egui::Rect) {
    LIMITS.with(|l| l.borrow_mut().1.push(at));
}

/// Called for each panel with more in it than its width holds.
pub(crate) fn note_sideways(title: &str, room: f32, content: f32) {
    if content > room + 1.0 {
        SIDEWAYS.with(|s| s.borrow_mut().push((title.to_string(), room, content)));
    }
}

/// Called by `GameCtx` for each value it draws a control for.
pub(crate) fn note_editor(p: &str) {
    EDITORS.with(|e| {
        if let Some(s) = e.borrow_mut().as_mut() {
            s.insert(p.to_string());
        }
    });
    DRAWN.with(|d| {
        if let Some(v) = d.borrow_mut().as_mut() {
            v.push(p.to_string());
        }
    });
}

/// Called by `game_ui::tabs` for each row of tabs it draws.
pub(crate) fn note_tabs(id: &str, n: usize) {
    if EDITORS.with(|e| e.borrow().is_some()) {
        TABS.with(|t| t.borrow_mut().push((id.to_string(), n)));
    }
}

/// The rows of tabs drawn since this was last asked, by id, with how many tabs each has.
pub(crate) fn tabs_drawn() -> Vec<(String, usize)> {
    TABS.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

/// The values `draw` shows a control for.
pub(crate) fn editors_drawn<T>(draw: impl FnOnce() -> T) -> (T, BTreeSet<String>) {
    EDITORS.with(|e| *e.borrow_mut() = Some(BTreeSet::new()));
    let r = draw();
    (r, EDITORS.with(|e| e.borrow_mut().take()).unwrap_or_default())
}

/// Called by `game_ui::panel` at the end of its card: notes the card's room and content.
pub(crate) fn note_panel(ui: &egui::Ui, title: &str) {
    if !ui.is_visible() {
        return;
    }
    PANELS.with(|p| {
        if let Some(v) = p.borrow_mut().as_mut() {
            v.push(PanelSeen { title: title.to_string(), inner: ui.max_rect(), content: ui.min_rect() });
        }
    });
}

const WIDE: f32 = 1150.0;
const PHONE: f32 = 390.0;
const SMALL_PHONE: f32 = 360.0;
const HEIGHT: f32 = 800.0;

/// Every hand-written screen (the table-driven ones are `Game::Simple`).
const HAND: &[Game] = &[
    Game::EldenRing, Game::DarkSouls3, Game::DarkSouls2, Game::DarkSouls1, Game::Sekiro, Game::Terraria, Game::TerrariaWorld, Game::Pokemon,
    Game::InfiniteFusion, Game::Essentials, Game::Bethesda, Game::Hades, Game::Stardew, Game::Minecraft, Game::MinecraftBedrock, Game::Balatro, Game::BalatroMeta, Game::HollowKnight, Game::SlayTheSpire, Game::Isaac,
    Game::RpgMaker, Game::Onimusha, Game::Paradox, Game::RimWorld, Game::Subnautica, Game::OxygenNotIncluded, Game::GreenHell, Game::ReSlot,
    Game::Hogwarts, Game::RenPy, Game::SugarCube, Game::Tyrano, Game::Naninovel, Game::MassEffect, Game::Xcom, Game::Xcom2, Game::Civ5, Game::Civ6, Game::Civ7, Game::Diablo2, Game::Diablo2Stash, Game::Pathfinder, Game::Ff7,
    Game::Ff7Remake, Game::HogwartsDb, Game::Ff9, Game::DyingLight2, Game::DyingLight, Game::Witcher3, Game::Cyberpunk, Game::Kenshi,
    Game::KenshiSquad, Game::Palworld, Game::PalworldWorld, Game::Enshrouded, Game::SevenDays, Game::Zomboid, Game::DysonSphere, Game::Ark, Game::Farming, Game::CoreKeeper, Game::Astroneer, Game::P3r, Game::P4g, Game::Ffx2, Game::P5r, Game::P5s, Game::Ffx, Game::Metro, Game::Yakuza0, Game::YakuzaDe,
    Game::Kiwami, Game::Ffxv, Game::DeathStranding2, Game::DeathStranding1, Game::Andromeda, Game::Inquisition, Game::Gow2018, Game::GowRagnarok, Game::Cairn,
    Game::Borderlands, Game::Borderlands3, Game::Wonderlands, Game::TruckSim, Game::Mgsv, Game::TotalWar, Game::GrimDawn,
    Game::TitanQuest, Game::Torchlight1, Game::Torchlight2, Game::Fallout12, Game::DeusEx, Game::Kotor, Game::Nwn, Game::Infinity, Game::DragonAge,
    Game::HalfLife, Game::HalfLife2, Game::Silksong, Game::Undertale, Game::Deltarune, Game::VampireSurvivors, Game::Brotato, Game::Inscryption, Game::Noita, Game::DeadCells, Game::DarkestDungeon,
    Game::DarkestDungeon2, Game::Octopath, Game::LastEpoch, Game::Dos2, Game::Bg3, Game::Wasteland3, Game::Valheim, Game::GoldenSun, Game::Torment,
    Game::Starbound, Game::Expedition33, Game::Phasmophobia, Game::LethalCompany, Game::Repo, Game::Fallout3Nv, Game::Nier,
    Game::WorldOfHorror, Game::Sims1, Game::Sims2, Game::Sims4, Game::Sims3, Game::DeadRising, Game::DeadRising2, Game::LegoBatman,
    Game::PlanetCrafter, Game::FfResonance, Game::Ff16, Game::Satisfactory,
];

/// A new variant must be added to `HAND` (this match has no catch-all, so it won't build otherwise).
#[allow(dead_code)]
fn listed(g: Game) -> bool {
    use Game::*;
    match g {
        EldenRing | DarkSouls3 | DarkSouls2 | DarkSouls1 | Sekiro | Terraria | TerrariaWorld | Pokemon | InfiniteFusion | Essentials | Bethesda | Hades | Stardew
        | Minecraft | MinecraftBedrock | Balatro | BalatroMeta | HollowKnight | SlayTheSpire | Isaac | RpgMaker | Onimusha | Paradox | RimWorld | Subnautica | OxygenNotIncluded | GreenHell
        | ReSlot | Hogwarts | RenPy | SugarCube | Tyrano | Naninovel | MassEffect | Xcom | Xcom2 | Civ5 | Civ6 | Civ7 | Diablo2 | Diablo2Stash | Pathfinder | Ff7 | Ff7Remake | HogwartsDb | Ff9 | DyingLight2
        | DyingLight | Witcher3 | Cyberpunk | Kenshi | KenshiSquad | Palworld | PalworldWorld | Enshrouded | SevenDays | Zomboid | DysonSphere | Ark | Farming | CoreKeeper | Astroneer | P3r | P4g | Ffx2 | P5r | P5s | Ffx | Metro | Yakuza0 | YakuzaDe | Kiwami
        | Ffxv | DeathStranding2 | DeathStranding1 | Andromeda | Inquisition | Gow2018 | GowRagnarok | Cairn | Borderlands | Borderlands3 | Wonderlands
        | TruckSim | Mgsv | TotalWar | GrimDawn | TitanQuest | Torchlight1 | Torchlight2 | Fallout12 | DeusEx | Kotor | Nwn | Infinity | DragonAge
        | HalfLife | HalfLife2 | Silksong | Undertale | Deltarune | VampireSurvivors | Brotato | Inscryption | Noita | DeadCells | DarkestDungeon | DarkestDungeon2 | Octopath | LastEpoch | Dos2 | Bg3
        | Wasteland3 | Valheim | GoldenSun | Torment | Starbound | Expedition33 | Phasmophobia | LethalCompany | Repo | Fallout3Nv | Nier
        | WorldOfHorror | Sims1 | Sims2 | Sims4 | Sims3 | DeadRising | DeadRising2 | LegoBatman | PlanetCrafter | FfResonance | Ff16 | Satisfactory => true,
        Simple(_) => false,
    }
}

/// Problems that are not problems, each with why: (screen, text in the problem, reason).
const ALLOW: &[(&str, &str, &str)] = &[
    // The made-up save has one value, between a row of buttons and a one-line note.
    ("Mgsv", "panel \"Player\"", "one row and a note"),
    // The sample has one coin stack: one row and a one-line note, which is all the panel holds.
    ("Dos2", "panel \"Gold\"", "one row and a note"),
    // The made-up save has one character: one table row and a one-line note.
    ("ReSlot", "panel \"Health\"", "one row and a note"),
    // Read-only lines about the last run that wrap at the panel's width when they are long.
    ("WorldOfHorror", "panel \"Last run\"", "short read-only lines"),
    // Column headings of tables that scroll sideways on a phone, cut by that table's own edge.
    ("HalfLife2", "\"SMG rounds, SMG grenades\"", "heading of a table that scrolls sideways"),
    ("NieR Replicant ver.1.22474487139...", "\"Level (NieR, shown minus one)\"", "heading of a table that scrolls sideways"),
    ("NieR Replicant ver.1.22474487139...", "\"Experience (NieR)\"", "heading of a table that scrolls sideways"),
    ("NieR Replicant ver.1.22474487139...", "\"Health (Kaine)\"", "heading of a table that scrolls sideways"),
    ("NieR Replicant ver.1.22474487139...", "\"Level (Kaine, shown minus one)\"", "heading of a table that scrolls sideways"),
    ("NieR Replicant ver.1.22474487139...", "\"Experience (Kaine)\"", "heading of a table that scrolls sideways"),
    ("Slay the Spire 2", "\"Preferred Ascension\"", "heading of a table that scrolls sideways"),
];

/// One screen with its made-up save.
struct Fixture {
    game: Game,
    name: String,
    /// Where the save came from, for the report: "spec", "sample", "made up" or "empty".
    source: &'static str,
    doc: Option<Decoded>,
    root: Value,
}

impl Fixture {
    fn parts(&self) -> (&Value, Option<&TreeDoc>) {
        match self.doc.as_ref().map(|d| &d.content) {
            Some(Content::Tree(t)) => (&t.view, Some(&**t)),
            Some(Content::Json { value, .. }) => (value, None),
            _ => (&self.root, None),
        }
    }
}

fn screen_name(g: Game) -> String {
    match g {
        Game::Simple(i) => game_ui::simple::all()[i as usize].name.to_string(),
        other => format!("{other:?}"),
    }
}

/// One drawn frame and where its content area was.
struct Drawn {
    out: egui::FullOutput,
    /// The clip rect of the screen's own scroll area: shapes clipped to anything else are inside
    /// a nested area (a table that scrolls sideways, a text box).
    clip: egui::Rect,
    /// The right edge of the width the screen is laid out to.
    right: f32,
    left: f32,
    /// How wide the page turned out.
    content: f32,
}

fn new_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::apply(&ctx, true);
    ctx
}

/// Draws one frame the way the window's game tab does: with `active`, that tab open; with
/// `None`, every tab shown at once, each laid out as it is when open.
fn draw(ctx: &egui::Context, f: &Fixture, w: f32, active: Option<&str>) -> Drawn {
    draw_high(ctx, f, w, HEIGHT, active)
}

fn draw_high(ctx: &egui::Context, f: &Fixture, w: f32, h: f32, active: Option<&str>) -> Drawn {
    STACKING.with(|s| s.set(active.is_none()));
    let (root, tree) = f.parts();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
    let (mut clip, mut right, mut left, mut content) = (egui::Rect::NOTHING, 0.0, 0.0, 0.0);
    let out = ctx.run(input, |ctx| {
        crate::touch::fit_spacing(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            // A frame laid out twice counts once.
            DRAWN.with(|d| d.borrow_mut().iter_mut().for_each(Vec::clear));
            let sb = ui.spacing().scroll.bar_width + ui.spacing().scroll.bar_inner_margin + ui.spacing().scroll.bar_outer_margin;
            let cw = (ui.available_width() - sb).max(100.0);
            game_ui::set_active_section(ui.ctx(), active);
            let area = egui::ScrollArea::both().auto_shrink([false, false]).max_width(cw + sb).show_locked(ui, |ui| {
                ui.set_max_width(cw);
                clip = ui.clip_rect();
                left = ui.max_rect().left();
                right = left + cw;
                let mut cx = GameCtx { root, baseline: root, tree, edits: vec![], archive: None, open_entry: None };
                game_ui::show(f.game, ui, &mut cx);
            });
            content = area.content_size.x;
        });
    });
    STACKING.with(|s| s.set(false));
    Drawn { out, clip, right, left, content }
}

/// "<text> spans A..B but is clipped to C..D" for text that starts in the last 140 px (170 with the wider boxes of touch mode) of its
/// area: a column of a table that scrolls sideways, mostly out of view.
fn scrolled_out(t: &str) -> bool {
    let nums: Vec<f32> = t.rsplit("spans ").next().unwrap_or("").split(|c: char| !(c.is_ascii_digit() || c == '-')).filter_map(|x| x.parse().ok()).collect();
    nums.len() >= 4 && nums[0] > nums[3] - if crate::touch::on() { 170.0 } else { 140.0 }
}

fn same_rect(a: egui::Rect, b: egui::Rect) -> bool {
    (a.min - b.min).length() < 0.5 && (a.max - b.max).length() < 0.5
}

/// What is wrong with one drawn frame, one line per problem.
fn problems(d: &Drawn, panels: &[PanelSeen], wide: bool) -> Vec<String> {
    let mut bad: Vec<String> = crate::app::layout_tests::cut_off_text(&d.out)
        .into_iter()
        // egui's own debug-build warnings, painted over the window, are not the screen's text.
        .filter(|t| !t.starts_with("\"\u{1F525}") && !t.starts_with("\"egui ") && !scrolled_out(t))
        .map(|t| format!("cut off: {t}"))
        .collect();
    // Past the right edge, outside any nested area that scrolls or clips by itself.
    let mut past: Option<(f32, bool, String)> = None;
    for cs in &d.out.shapes {
        if !same_rect(cs.clip_rect, d.clip) {
            continue;
        }
        let mut stack = vec![&cs.shape];
        while let Some(sh) = stack.pop() {
            if let egui::epaint::Shape::Vec(v) = sh {
                stack.extend(v.iter());
                continue;
            }
            let r = sh.visual_bounding_rect();
            if !r.is_finite() || !r.is_positive() || r.right() <= d.right + 1.0 {
                continue;
            }
            // Named by its text where there is one; a box or a line by where it is.
            let (text, what) = match sh {
                egui::epaint::Shape::Text(t) => (true, format!("text {:?} at y {:.0}", t.galley.text().chars().take(40).collect::<String>(), r.top())),
                _ => (false, format!("a {:.0}x{:.0} shape at x {:.0}, y {:.0}", r.width(), r.height(), r.left(), r.top())),
            };
            let better = match &past {
                None => true,
                Some((x, was_text, _)) => (text && !was_text) || (text == *was_text && r.right() > *x),
            };
            if better {
                let inside = panels.iter().filter(|p| p.inner.expand(16.0).contains(r.center_top())).last().map(|p| format!(" in panel {:?}", p.title)).unwrap_or_default();
                past = Some((r.right(), text, format!("{what}{inside}")));
            }
        }
    }
    if let Some((x, _, what)) = past {
        bad.push(format!("past the right edge: {what} reaches {x:.0}, the window's content ends at {:.0}", d.right));
    }
    // Chinese, Japanese and Korean need far less room than English, so a panel that is full in
    // English can look half empty there; that says nothing about the layout.
    if wide && !crate::i18n::current().cjk {
        for p in panels {
            let rows = ((p.content.height() - 24.0) / 28.0).floor();
            let used = p.content.right() - p.inner.left();
            if rows >= 3.0 && p.inner.width() >= 400.0 && used < 0.5 * p.inner.width() {
                bad.push(format!("half empty: panel {:?} uses {used:.0} of {:.0} px over about {rows} rows", p.title, p.inner.width()));
            }
        }
    }
    bad
}

/// Draws a screen (every tab at once, then page by page) at one width; returns its problems and
/// how many panels were seen.
fn check_screen(ctx: &egui::Context, f: &Fixture, w: f32) -> (Vec<String>, usize) {
    ctx.memory_mut(|m| m.data = Default::default());
    let wide = w > 640.0;
    let mut bad = vec![];
    let mut seen = 0;
    let mut check = |d: &Drawn, label: &str, bad: &mut Vec<String>| {
        let panels = PANELS.with(|p| p.borrow_mut().take()).unwrap_or_default();
        seen += panels.len();
        for p in problems(d, &panels, wide).into_iter().chain(crate::touch::on().then(|| small_targets(ctx, &d.out)).into_iter().flatten()) {
            bad.push(format!("[{label}] {p}"));
        }
    };
    // Once as the window opens it (to learn the screen's pages), then every tab at once.
    draw(ctx, f, w, Some(""));
    let pages = game_ui::page_tabs(ctx);
    draw(ctx, f, w, None);
    if crate::touch::on() {
        // A panel found too wide is laid out again in a frame of its own.
        draw(ctx, f, w, None);
    }
    PANELS.with(|p| *p.borrow_mut() = Some(vec![]));
    let d = draw(ctx, f, w, None);
    check(&d, "first page", &mut bad);
    if let Some((id, names)) = pages {
        for (i, n) in names.iter().enumerate().skip(1) {
            game_ui::open_page(ctx, &id, i);
            draw(ctx, f, w, None);
            PANELS.with(|p| *p.borrow_mut() = Some(vec![]));
            let d = draw(ctx, f, w, None);
            check(&d, n, &mut bad);
        }
    }
    bad.sort();
    bad.dedup();
    (bad, seen)
}

/// Decodes a reader's test sample; `None` when it opens on no hand-written screen.
fn sample(bytes: Vec<u8>, file: &str) -> Option<(Game, Decoded)> {
    let d = decode_with(&bytes, &Options::for_path(std::path::Path::new(file)));
    let game = match &d.content {
        Content::Tree(t) => game_ui::detect(&t.kind_name, &t.view),
        Content::Json { value, .. } => game_ui::detect("JSON", value),
        _ => None,
    }?;
    (!matches!(game, Game::Simple(_))).then_some((game, d))
}

/// A Bedrock world's settings (`level.dat`).
fn bedrock_world() -> Vec<u8> {
    crate::fmt::nbt::tests::from_view(true, true, &json!({"LevelName": "My World", "StorageVersion": 10, "GameType": 0, "Difficulty": 2, "commandsEnabled": 0, "Time": 6000,
        "SpawnX": 0, "SpawnY": 64, "SpawnZ": 0, "randomtickspeed": 1, "spawnradius": 5, "lastOpenedWithVersion": [1, 21, 50, 7, 0],
        "dodaylightcycle": 1, "doweathercycle": 1, "keepinventory": 0, "mobgriefing": 1, "pvp": 1, "showcoordinates": 0, "falldamage": 1, "firedamage": 1,
        "domobspawning": 1, "dofiretick": 1, "tntexplodes": 1, "naturalregeneration": 1, "showdeathmessages": 1, "doimmediaterespawn": 0}))
}

/// A 26.1 or later world's rules file.
fn game_rules() -> Vec<u8> {
    let on = ["advance_time", "fall_damage", "keep_inventory", "mob_griefing", "raids", "spawn_mobs", "spawn_patrols", "spawn_phantoms", "spawn_wandering_traders", "tnt_explodes"];
    let mut data: serde_json::Map<String, Value> = on.iter().map(|k| (format!("minecraft:{k}"), 1.into())).collect();
    data.extend(["random_tick_speed", "respawn_radius", "fire_spread_radius_around_player", "max_entity_cramming"].map(|k| (format!("minecraft:{k}"), 24.into())));
    crate::fmt::nbt::tests::from_view(false, false, &json!({"DataVersion": 5141, "data": data}))
}

/// The samples the readers' own tests build: (bytes, a file name to open them under).
pub(crate) fn samples() -> Vec<(Vec<u8>, &'static str)> {
    use crate::fmt::*;
    vec![
        (d2s::tests::sample(), "hero.d2s"),
        (d2i::tests::sample(), "SharedStashSoftCoreV2.d2i"),
        (starbound::tests::sample(), "player.player"),
        (game_ui::farming::tests::samples()[0].1.into(), "vehicles.xml"),
        (grimdawn::tests::sample(), "player.gdc"),
        (torchlight1::tests::sample(), "1.SVT"),
        (torchlight2::tests::sample(), "hero.svt"),
        (dragonage::tests::sample(), "save.das"),
        (infinity::tests::sample(), "BALDUR.gam"),
        (xcom2::tests::sample(), "save_1"),
        (subnautica::tests::sample(), "scene-objects.bin"),
        (enshrouded::tests::sample(), "character1.ksd"),
        (sdtd::tests::sample(), "player.ttp"),
        (dyson_sphere::tests::sample(), "_lastexit_.dsv"),
        (zomboid::tests::sample(), "players.db"),
        (ark::tests::sample(), "TheIsland.ark"),
        (ark::tests::character_sample(), "LocalPlayer.arkprofile"),
        (crate::game_ui::core_keeper::tests::sample_file(), "0.json"),
        (astroneer::tests::sample(), "SAVE_1.savegame"),
        (forest::tests::whole(), "__RESUME__"),
        (valheim::tests::synthetic(37), "hero.fch"),
        (valheim::tests::synthetic_packed(), "hero.fch"),
        (luabins::tests::hades2_sample(), "Profile1.sav"),
        (half_life::tests::goldsrc(), "save.sav"),
        (half_life::tests::source(), "save.sav"),
        (sims1::tests::synthetic(), "User00000.iff"),
        (sims2::tests::sample(), "Neighborhood.package"),
        (sims3::tests::package(), "save.nhd"),
        (sims4::tests::package(), "Slot_00000001.save"),
        (fos::tests::synthetic(), "Save 1.fos"),
        (nier::tests::synthetic(), "GameData.dat"),
        (mgsv::tests::sample(), "PERSONAL_DATA"),
        (mea::tests::synthetic(), "Career.sav"),
        (dai::tests::synthetic(), "DAISAVE0001.DAS"),
        (ffxv::tests::synthetic(), "game.save"),
        (ff7r::tests::remake_slot(), "ff7remake000.sav"),
        (wasteland3::tests::synthetic_xml(), "save.xml"),
        (pokemon3::tests::synthetic(), "game.sav"),
        (pokemon12::tests::red_save(), "red.sav"),
        (pkm_lgpe::tests::sample(), "savedata.bin"),
        (pkm_bdsp::tests::sample(), "SaveData.bin"),
        (larian::tests::dos2_save(), "save.lsv"),
        (kenshi::tests::sample(), "quick.save"),
        (cyberpunk::tests::synthetic(), "sav.dat"),
        (civ5::tests::sample(), "AutoSave.Civ5Save"),
        (civ6::tests::sample(), "AutoSave.Civ6Save"),
        (civ7::tests::sample(), "AutoSave.Civ7Save"),
        (titanquest::tests::sample(), "Player.chr"),
        (borderlands3::tests::sample(), "1.sav"),
        (borderlands3::tests::bl3_profile(), "profile.sav"),
        (borderlands3::tests::wl_profile(), "profile.sav"),
        (borderlands3::tests::wl_character(), "1.sav"),
        (nwn::tests::save(), "savegame.sav"),
        (darkest::tests::estate(), "persist.estate.json"),
        (darkest::tests::roster(), "persist.roster.json"),
        (marshal::tests::essentials_sample(), "Game.rxdata"),
        (marshal::tests::xp_sample(), "Save1.rxdata"),
        (lcf::tests::sample(), "Save01.lsd"),
        (marshal::tests::infinite_fusion_sample(), "File A.rxdata"),
        (marshal::tests::classic_sample(), "Game.rxdata"),
        (me1::tests::sample(), "save.MassEffectSave"),
        (pdxbin::tests::eu4(), "save.eu4"),
        (ds2::tests::data(), "checkpoint.dat"),
        (crate::game_ui::stardew::tests::sample(), "Test_123456"),
        (nbt::tests::java_world(), "level.dat"),
        (game_rules(), "game_rules.dat"),
        (bedrock_world(), "level.dat"),
        (nbt::tests::bedrock_sample(), "player.nbt"),
    ]
}

/// Keys a screen looks for before it reads anything else (so a made-up save reaches its panels).
fn seed(g: Game) -> Value {
    match g {
        Game::Ff7 => json!({"Slot 1": {"Location": "Midgar", "Party": {"Cloud": {}, "Barret": {}, "Tifa": {}}}}),
        Game::Ff9 => json!({"Slot 1": {"Gil": 900, "Party": {"Zidane": {}, "Vivi": {}, "Steiner": {}}}}),
        Game::DeathStranding1 => json!({"Facilities": {"Capital Knot City": {}, "Lake Knot City": {}, "Port Knot City": {}}}),
        Game::DyingLight2 => json!({"Bucket": {"Combat": {}, "Parkour": {}}}),
        Game::DyingLight => json!({"Skill trees": {"Agility": 5, "Power": 3, "Survivor": 2}}),
        Game::Metro => json!({"Inventory": {"Military-grade rounds (money)": 100, "Revolver rounds": 30, "Shotgun shells": 12, "Filters (crafting)": 4}}),
        Game::GreenHell => json!([{"PCM_HP": 80.0, "Day": 3}]),
        Game::PalworldWorld => json!({"worldSaveData": {"CharacterSaveParameterMap": {
            "a|b": {"RawData": {"SaveParameter": {"IsPlayer": true, "NickName": "Player", "Level": 12, "Exp": 9000, "UnusedStatusPoint": 2,
                "GotStatusPointList": [{"StatusName": "最大HP", "StatusPoint": 3}, {"StatusName": "攻撃力", "StatusPoint": 4}, {"StatusName": "作業速度", "StatusPoint": 1}]}}},
            "c|d": {"RawData": {"SaveParameter": {"CharacterID": "SheepBall", "Level": 7, "Exp": 800, "Rank": 2, "Rank_HP": 1, "Rank_Attack": 0, "Rank_Defence": 0, "Rank_CraftSpeed": 3,
                "Talent_HP": 45, "Talent_Shot": 70, "Talent_Defense": 12, "PassiveSkillList": ["Legend", "CraftSpeed_up2", "", ""]}}},
            "e|f": {"RawData": {"SaveParameter": {"CharacterID": "BOSS_Anubis", "NickName": "Sandy", "Level": 50, "Exp": 100, "Rank": 5,
                "Talent_HP": 100, "Talent_Shot": 100, "Talent_Defense": 100, "Rank_HP": 0, "Rank_Attack": 0, "Rank_Defence": 0, "Rank_CraftSpeed": 0, "PassiveSkillList": ["", "", "", ""]}}}
        }}}),
        Game::ReSlot => json!({"Info": {"_SaveCount": 3}, "Player": {"_CurrentMaxHP": 100, "_CurrentHP": 80}}),
        Game::Xcom => json!({"Headquarters": {"m_iCash": 500}}),
        Game::Gow2018 => json!({"Slot 1": {"Saved": "Today", "Resources": {"Dew": 3, "Ore": 5, "Leather": 3, "Ember": 2}, "Equipment owned": {"Armor": ["Chest", "Wrist"]}}}),
        Game::GoldenSun => json!({"File 1": {"Name": "Isaac"}}),
        Game::Torment => json!({"Party members": {"The Nameless One": {"Level": 3, "Fighter level": 3}, "Morte": {"Level": 2}}, "Party": {}}),
        Game::TotalWar => json!({"Factions": {"rome": {}, "carthage": {}, "egypt": {}}}),
        Game::RpgMaker => json!({"actors": {"_data": {"@a": [null, {"_name": "Hero", "_level": 5, "_hp": 100, "_mp": 20}]}}, "party": {"_actors": {"@a": [1]}, "_gold": 100}}),
        Game::Onimusha => json!({"Slots": {"Data": [{"_Data": {"_ResourceData": {"PlayTime": 100}}, "Subtitle": "Chapter 1\tCastle"}]}}),
        Game::RenPy => json!({"Variables": {"money": 10, "name": "Player", "love": 3, "met_captain": true, "bag": ["Rope", "Lamp"], "scores": [3, 5]}}),
        Game::SugarCube => json!({"id": "a-story", "state": {"index": 1, "delta": [
            {"title": "Start", "variables": {"gold": 120, "name": "Player", "hasKey": false, "bag": {"rope": 1}, "marks": [1, 2]}},
            {"title": [2, "Forest"], "variables": {"gold": [2, 95]}}
        ]}}),
        Game::Tyrano => json!({"data": [{"title": "Day 1", "save_date": "2025/1/1", "stat": {"f": {"money": 1250, "name": "Player", "hasKey": true, "bag": {"rope": 3}}}}, {"title": "", "stat": {"f": {"money": 40}}}]}),
        Game::Naninovel => json!({"objectJsonMap": {
            "keys": ["Naninovel.CustomVariableManager+GameState, Elringus.Naninovel.Runtime", "Game.InventoryService+State, Assembly-CSharp"],
            "values": [{"LocalVariables": [{"name": "coins", "value": {"type": 1, "stringValue": "", "numericValue": 50, "booleanValue": false}}, {"name": "met_captain", "value": {"type": 2, "stringValue": "", "numericValue": 0, "booleanValue": true}}]}, {"items": {"potion": 3}}]
        }, "playbackSpot": {"scriptPath": "Chapter1"}}),
        Game::HogwartsDb => json!({
            "MiscDataDynamic": [{"DataOwner": "ExperienceManager", "DataName": "ExperiencePoints", "DataValue": "100"}, {"DataOwner": "Player0", "DataName": "PerkPoints", "DataValue": "2"}],
            "InventoryDynamic": [{"CharacterID": "Player0", "HolderID": "ResourceInventory", "ItemID": "Knuts", "Count": 500}]
        }),
        Game::DarkestDungeon2 => json!({"m_ProfileValues": {"m_Values": {}}, "m_UnlockContainer": {}}),
        Game::LegoBatman => json!({"SaveObjects": {"TtSaveSingleSlotMetadata": {"TotalPlaytime": 1000000000i64, "StudsCollected": 100}, "DinnerCurrency_Studs": {"Saved_Total": 100}, "DinnerCurrency_WayneTechChips": {"Saved_Total": 4}}}),
        Game::Pathfinder => json!({
            "player": {"Money": 100, "Chapter": 2, "m_MainCharacter": "u1", "PartyCharacters": ["u1", "u2"]},
            "party": {"m_EntityData": [
                {"UniqueId": "u1", "Descriptor": {"CustomName": "Hero", "Stats": {
                    "Strength": {"m_BaseValue": 14}, "Dexterity": {"m_BaseValue": 12}, "Constitution": {"m_BaseValue": 13},
                    "Intelligence": {"m_BaseValue": 10}, "Wisdom": {"m_BaseValue": 8}, "Charisma": {"m_BaseValue": 16}, "HitPoints": {"m_BaseValue": 20}},
                    "Progression": {"Experience": 1000, "MythicExperience": 2, "Classes": [{"CharacterClass": "x", "Level": 3}]}}},
                {"UniqueId": "u2", "Descriptor": {"CustomName": "Friend", "Stats": {"Strength": {"m_BaseValue": 10}}}}
            ]}
        }),
        _ => json!({}),
    }
}

/// A save made of what the screen reads: drawn, and every pointer it asked for filled in, until
/// it asks for nothing new.
fn made_up(ctx: &egui::Context, g: Game, seed: Value) -> Value {
    let mut root = seed;
    for _ in 0..6 {
        ctx.memory_mut(|m| m.data = Default::default());
        READS.with(|r| *r.borrow_mut() = Some(BTreeSet::new()));
        let f = Fixture { game: g, name: String::new(), source: "", doc: None, root: root.clone() };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            draw(ctx, &f, WIDE, Some(""));
            draw(ctx, &f, WIDE, None);
        }));
        // Deepest first, so a value read both as a group and as a number becomes the group.
        let mut reads: Vec<String> = READS.with(|r| r.borrow_mut().take()).unwrap_or_default().into_iter().collect();
        reads.sort_by_key(|p| std::cmp::Reverse(p.matches('/').count()));
        let mut grew = false;
        for (i, p) in reads.iter().enumerate() {
            if p.is_empty() || !p.starts_with('/') || root.pointer(p).is_some() {
                continue;
            }
            // A number this large is an id used as a key, not a place in a list.
            if p.split('/').any(|k| k.parse::<usize>().is_ok_and(|n| n >= 100_000)) {
                continue;
            }
            // Under a value that is already there as a plain value: leave it, or the screen loses it.
            let mut parent = p.as_str();
            let mut blocked = false;
            while let Some(cut) = parent.rfind('/') {
                parent = &parent[..cut];
                if let Some(v) = root.pointer(parent) {
                    blocked = !v.is_object() && !v.is_array();
                    break;
                }
            }
            if blocked {
                continue;
            }
            crate::synthetic::set(&mut root, p, crate::synthetic::value_for(p, i));
            grew = true;
        }
        if !grew {
            break;
        }
    }
    root
}

fn leaves(v: &Value) -> usize {
    match v {
        Value::Object(o) => o.values().map(leaves).sum(),
        Value::Array(a) => a.iter().map(leaves).sum(),
        _ => 1,
    }
}

fn fixtures(ctx: &egui::Context) -> Vec<Fixture> {
    let mut out = vec![];
    for (i, s) in game_ui::simple::all().iter().enumerate() {
        let g = Game::Simple(i as u16);
        // A spec with steps that pick by key or hash: what the screen reads is filled in on top.
        let plain = game_ui::simple::tests::synthetic(s);
        let root = match crate::synthetic::build(s) {
            Some(mut v) => {
                // A list or table whose path is also a marker was filled with a number: give it rows.
                let leaf = |v: &Value, p: &str| v.pointer(p).is_some_and(|x| !x.is_object() && !x.is_array());
                for l in s.lists {
                    if leaf(&v, l.path) {
                        if let Some(items) = plain.pointer(l.path) {
                            crate::synthetic::set(&mut v, l.path, items.clone());
                        }
                    }
                }
                for t in s.tables {
                    if leaf(&v, t.path) {
                        let rows: Vec<Value> = (0..3)
                            .map(|r| {
                                let mut row = json!({});
                                for n in t.name {
                                    crate::synthetic::set(&mut row, n, json!(format!("Member {}", r + 1)));
                                }
                                for (j, c) in t.cols.iter().enumerate() {
                                    crate::synthetic::set(&mut row, c.1, crate::synthetic::value_for(c.1, r * 10 + j));
                                }
                                row
                            })
                            .collect();
                        crate::synthetic::set(&mut v, t.path, Value::Array(rows));
                    }
                }
                v
            }
            None => made_up(ctx, g, plain),
        };
        out.push(Fixture { game: g, name: s.name.to_string(), source: "spec", doc: None, root });
    }
    let mut decoded: Vec<(Game, Decoded)> = samples().into_iter().filter_map(|(b, n)| sample(b, n)).collect();
    for &g in HAND {
        // Borderlands 3 and Wonderlands draw a character and a profile, so every sample of theirs
        // is checked (the first keeps the screen's name, the others are numbered); other screens
        // take their first.
        let mut n = 0usize;
        while let Some(k) = decoded.iter().position(|(dg, _)| *dg == g).filter(|_| n == 0 || matches!(g, Game::Borderlands3 | Game::Wonderlands)) {
            let (_, d) = decoded.remove(k);
            n += 1;
            let name = if n == 1 { screen_name(g) } else { format!("{} ({n})", screen_name(g)) };
            out.push(Fixture { game: g, name, source: "sample", doc: Some(d), root: Value::Null });
        }
        match n {
            1.. => {}
            0 => {
                let root = made_up(ctx, g, seed(g));
                let source = if leaves(&root) >= 3 { "made up" } else { "empty" };
                out.push(Fixture { game: g, name: screen_name(g), source, doc: None, root });
            }
        }
    }
    // Panels that show only for a save that holds what they edit.
    let farm_files = game_ui::farming::tests::samples();
    for (raw, file, name) in [
        (game_ui::dont_starve::tests::sample(), "survival_1", "Don't Starve (world)"),
        (crate::fmt::oni::tests::sample(), "Test Colony.sav", "Oxygen Not Included (made-up colony)"),
        (crate::fmt::kenshi::tests::world_sample(), "quick.save", "Kenshi (made-up faction)"),
        (farm_files[1].1.into(), farm_files[1].0, "Farming Simulator (land)"),
        (farm_files[2].1.into(), farm_files[2].0, "Farming Simulator (buildings)"),
    ] {
        let d = decode_with(&raw, &Options::for_path(std::path::Path::new(file)));
        if let Content::Tree(t) = &d.content {
            if let Some(game) = game_ui::detect(&t.kind_name, &t.view) {
                out.push(Fixture { game, name: name.into(), source: "sample", doc: Some(d), root: Value::Null });
            }
        }
    }
    out
}

fn allowed(name: &str, problem: &str) -> bool {
    // A panel is named by its title in the language checked.
    let translated = |needle: &str| needle.strip_prefix("panel \"").and_then(|t| t.strip_suffix('"')).map(|t| format!("panel \"{}\"", crate::i18n::tr_any(t)));
    ALLOW.iter().any(|(s, needle, _)| *s == name && (problem.contains(needle) || translated(needle).is_some_and(|n| problem.contains(&n))))
}

fn sweep(only: Option<&str>) {
    sweep_in(&std::env::var("LAYOUT_LANG").unwrap_or_else(|_| "en".to_string()), only, false);
}

/// `touch`: the way a phone draws the screens, at the widths of two phones.
fn sweep_in(lang: &str, only: Option<&str>, touch: bool) {
    let lang = lang.to_string();
    crate::i18n::set(Some(&lang));
    let start = std::time::Instant::now();
    let ctx = new_ctx();
    let mut all = fixtures(&ctx);
    if let Some(o) = only {
        all.retain(|f| f.name.contains(o));
    }
    let made = start.elapsed();
    // LAYOUT_DUMP=<screen> prints the made-up save of a screen, to see what it lacks.
    if let Ok(name) = std::env::var("LAYOUT_DUMP") {
        for f in all.iter().filter(|f| f.name == name) {
            println!("{}: {}", f.name, serde_json::to_string(f.parts().0).unwrap_or_default());
        }
    }
    let results: Vec<(usize, f32, Vec<String>, usize, f32)> = std::thread::scope(|sc| {
        let jobs: Vec<_> = (if touch { [PHONE, SMALL_PHONE] } else { [WIDE, PHONE] })
            .into_iter()
            .map(|w| {
                let all = &all;
                let lang = lang.clone();
                sc.spawn(move || {
                    crate::i18n::set(Some(&lang));
                    let ctx = new_ctx();
                    crate::touch::set(touch);
                    if touch {
                        ctx.enable_accesskit();
                    }
                    let mut res = vec![];
                    for (k, f) in all.iter().enumerate() {
                        let t = std::time::Instant::now();
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check_screen(&ctx, f, w)));
                        let (bad, seen) = r.unwrap_or_else(|_| (vec!["panicked while drawing".to_string()], 0));
                        res.push((k, w, bad, seen, t.elapsed().as_secs_f32()));
                    }
                    res
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    let mut report = vec![];
    let mut no_panels = BTreeSet::new();
    let mut slow: Vec<(f32, String)> = results.iter().map(|(k, w, _, _, t)| (*t, format!("{} at {w}", all[*k].name))).collect();
    slow.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("slowest: {:?}", slow.iter().take(12).map(|(t, n)| format!("{n} {t:.2}s")).collect::<Vec<_>>());
    for (k, w, bad, seen, _) in &results {
        let f = &all[*k];
        if *seen == 0 && *w == WIDE {
            no_panels.insert(format!("{} ({})", f.name, f.source));
        }
        for b in bad {
            if !allowed(&f.name, b) {
                report.push(format!("{} at {w}: {b}", f.name));
            }
        }
    }
    let count = |s: &str| all.iter().filter(|f| f.source == s).count();
    println!(
        "layout check: {} screens ({} from specs, {} from samples, {} made up, {} empty) in {:.1} s (saves made in {:.1} s)",
        all.len(),
        count("spec"),
        count("sample"),
        count("made up"),
        count("empty"),
        start.elapsed().as_secs_f64(),
        made.as_secs_f64()
    );
    println!("screens with no panel drawn: {}: {:?}", no_panels.len(), no_panels);
    println!("empty saves: {:?}", all.iter().filter(|f| f.source == "empty").map(|f| f.name.as_str()).collect::<Vec<_>>());
    report.sort();
    assert!(report.is_empty(), "{} layout problems:\n{}", report.len(), report.iter().take(if touch { 4000 } else { 300 }).cloned().collect::<Vec<_>>().join("\n"));
}

/// Controls the screen reader meets with no name: every button, box, switch, list row or menu
/// the accessibility tree holds as interactive but nameless (a text box may be named by its
/// value instead).
fn unnamed_controls(d: &Drawn) -> Vec<String> {
    let Some(tree) = &d.out.platform_output.accesskit_update else { return vec![] };
    let mut bad = vec![];
    for (_, node) in &tree.nodes {
        let role = format!("{:?}", node.role());
        let interactive = matches!(
            role.as_str(),
            "Button" | "CheckBox" | "RadioButton" | "Switch" | "ComboBox" | "Link" | "Tab" | "MenuItem" | "Slider" | "SpinButton" | "TextInput" | "ToggleButton"
        );
        if !interactive {
            continue;
        }
        let named = node.name().is_some_and(|n| !n.trim().is_empty()) || node.description().is_some();
        let valued = matches!(role.as_str(), "TextInput" | "SpinButton" | "Slider" | "ComboBox") && node.value().is_some();
        if !named && !valued {
            let at = node.bounds().map(|b| format!("{:.0},{:.0}", b.x0, b.y0)).unwrap_or_default();
            bad.push(format!("{role} with no name at {at}"));
        }
    }
    bad
}

static CLICKABLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Controls a mouse can press but Tab cannot reach: nodes that take a click yet no focus.
fn unreachable_controls(d: &Drawn) -> Vec<String> {
    let Some(tree) = &d.out.platform_output.accesskit_update else { return vec![] };
    let mut bad = vec![];
    for (_, node) in &tree.nodes {
        if node.default_action_verb().is_some() {
            CLICKABLE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if node.default_action_verb().is_some() && !node.supports_action(egui::accesskit::Action::Focus) && !node.is_hidden() && !matches!(node.role(), egui::accesskit::Role::Label) {
            let at = node.bounds().map(|b| format!("{:.0},{:.0}", b.x0, b.y0)).unwrap_or_default();
            bad.push(format!("{:?} {:?} at {at}", node.role(), node.name().unwrap_or_default()));
        }
    }
    bad
}

/// Every control a click presses can be reached with Tab, on every game screen.
#[test]
fn every_clickable_control_on_every_screen_takes_focus() {
    crate::i18n::set(Some("en"));
    let ctx = new_ctx();
    let mut all = fixtures(&ctx);
    if let Ok(o) = std::env::var("LAYOUT_ONLY") {
        all.retain(|f| f.name.contains(&o));
    }
    ctx.enable_accesskit();
    let mut report = vec![];
    for f in &all {
        ctx.memory_mut(|m| m.data = Default::default());
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            draw(&ctx, f, WIDE, Some(""));
            draw(&ctx, f, WIDE, None);
            unreachable_controls(&draw(&ctx, f, WIDE, None))
        }));
        let mut bad = r.unwrap_or_default();
        bad.sort();
        bad.dedup();
        for b in bad {
            report.push(format!("{}: {b}", f.name));
        }
    }
    assert!(CLICKABLE.load(std::sync::atomic::Ordering::Relaxed) > 100, "the accessibility tree held no clickable controls to check");
    assert!(report.is_empty(), "{} controls Tab cannot reach:\n{}", report.len(), report.iter().take(200).cloned().collect::<Vec<_>>().join("\n"));
}

/// Every game screen's controls have a name for a screen reader (checked at the desktop width,
/// every tab shown at once). `LAYOUT_ONLY=<part of a screen's name>` limits it.
#[test]
fn every_control_on_every_screen_has_a_name() {
    crate::i18n::set(Some("en"));
    let ctx = new_ctx();
    let mut all = fixtures(&ctx);
    if let Ok(o) = std::env::var("LAYOUT_ONLY") {
        all.retain(|f| f.name.contains(&o));
    }
    ctx.enable_accesskit();
    let mut report = vec![];
    for f in &all {
        ctx.memory_mut(|m| m.data = Default::default());
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            draw(&ctx, f, WIDE, Some(""));
            draw(&ctx, f, WIDE, None);
            unnamed_controls(&draw(&ctx, f, WIDE, None))
        }));
        let mut bad = r.unwrap_or_default();
        bad.sort();
        bad.dedup();
        for b in bad {
            report.push(format!("{}: {b}", f.name));
        }
    }
    println!("{} screens checked for nameless controls", all.len());
    assert!(report.is_empty(), "{} nameless controls:\n{}", report.len(), report.iter().take(200).cloned().collect::<Vec<_>>().join("\n"));
}

/// A value that is in the header card, or on one panel, isn't on another as well.
#[test]
fn no_table_driven_screen_shows_a_value_twice() {
    crate::i18n::set(Some("en"));
    let ctx = new_ctx();
    let mut report = vec![];
    for f in fixtures(&ctx).iter().filter(|f| f.source == "spec") {
        ctx.memory_mut(|m| m.data = Default::default());
        DRAWN.with(|d| *d.borrow_mut() = Some(vec![]));
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw(&ctx, f, WIDE, None)));
        let seen = DRAWN.with(|d| d.borrow_mut().take()).unwrap_or_default();
        assert!(drawn.is_ok(), "{} panicked", f.name);
        let mut once = BTreeSet::new();
        let twice: BTreeSet<&String> = seen.iter().filter(|p| !once.insert(*p)).collect();
        if !twice.is_empty() {
            report.push(format!("{}: {twice:?}", f.name));
        }
    }
    assert!(report.is_empty(), "{} screens show a value twice:\n{}", report.len(), report.join("\n"));
}

/// In a narrow window, where the limit of a number is under its box, the next row leaves room for it.
#[test]
fn no_box_covers_the_limit_above_it() {
    crate::i18n::set(Some("en"));
    let mut all = fixtures(&new_ctx());
    if let Ok(o) = std::env::var("LAYOUT_ONLY") {
        all.retain(|f| f.name.contains(&o));
    }
    let all = &all;
    let found: Vec<(usize, Vec<String>)> = std::thread::scope(|sc| {
        let jobs: Vec<_> = [360.0, 420.0, 500.0].into_iter().map(|w| sc.spawn(move || {
            crate::i18n::set(Some("en"));
            let ctx = new_ctx();
            let (mut seen, mut bad) = (0, vec![]);
            for f in all {
                ctx.memory_mut(|m| m.data = Default::default());
                for _ in 0..4 {
                    LIMITS.take();
                    draw_high(&ctx, f, w, 40_000.0, None);
                }
                let (limits, boxes) = LIMITS.take();
                seen += limits.len();
                for (at, text) in limits {
                    if let Some(b) = boxes.iter().find(|b| b.shrink(1.0).intersects(at)) {
                        bad.push(format!("{} at {w}: the limit {text} at {at:?} is under the box at {b:?}", f.name));
                    }
                }
            }
            (seen, bad)
        })).collect();
        jobs.into_iter().map(|j| j.join().expect("no screen panics")).collect()
    });
    let bad: Vec<&String> = found.iter().flat_map(|f| &f.1).collect();
    println!("{} limits seen", found.iter().map(|f| f.0).sum::<usize>());
    assert!(found.iter().all(|f| f.0 > 100), "too few limits drawn to check anything");
    assert!(bad.is_empty(), "{} limits are covered:\n{}", bad.len(), bad.iter().take(200).map(|b| b.as_str()).collect::<Vec<_>>().join("\n"));
}

/// In a window between a phone's and a desktop's width, no open tab scrolls sideways.
#[test]
fn no_tab_scrolls_sideways_in_a_small_window() {
    crate::i18n::set(Some("en"));
    let mut all = fixtures(&new_ctx());
    if let Ok(o) = std::env::var("LAYOUT_ONLY") {
        all.retain(|f| f.name.contains(&o));
    }
    let all = &all;
    let report: Vec<String> = std::thread::scope(|sc| {
        let jobs: Vec<_> = [520.0, 560.0, 600.0, 700.0].into_iter().map(|w| sc.spawn(move || {
            let ctx = new_ctx();
            all.iter().flat_map(|f| sideways_tabs(&ctx, f, w)).collect::<Vec<_>>()
        })).collect();
        jobs.into_iter().flat_map(|j| j.join().expect("no screen panics")).collect()
    });
    assert!(report.is_empty(), "{} tabs scroll sideways:\n{}", report.len(), report.join("\n"));
}

/// What scrolls sideways on the tabs of a screen in a window `w` wide.
fn sideways_tabs(ctx: &egui::Context, f: &Fixture, w: f32) -> Vec<String> {
    ctx.memory_mut(|m| m.data = Default::default());
    let mut report = vec![];
    // The panels of closed tabs are measured too. They take a few frames to settle.
    for frame in 0..8 {
        SIDEWAYS.take();
        let d = draw(ctx, f, w, Some(""));
        report = SIDEWAYS.take().into_iter().map(|(title, room, content)| format!("{} at {w}: panel {title:?} has {room:.0} px and takes {content:.0}", f.name)).collect();
        let room = d.right - d.left;
        if d.content > room + 0.5 {
            report.push(format!("{} at {w}: the page has {room:.0} px and takes {:.0}", f.name, d.content));
        }
        if report.is_empty() && frame > 1 {
            break;
        }
    }
    report.iter().for_each(|r| println!("{r}"));
    report
}

/// Every game screen, at a desktop and a phone width. `LAYOUT_ONLY=<part of a screen's name>`
/// checks only those screens; `LAYOUT_LANG=de` (or any other language code) checks them in that
/// language, where longer words show what English fits.
///
///     cargo test --lib every_screen_lays_out_evenly -- --nocapture
#[test]
fn every_screen_lays_out_evenly() {
    sweep(std::env::var("LAYOUT_ONLY").ok().as_deref());
}

/// Every game screen in every language but English, where longer (or shorter) words show what
/// English happens to fit. A release build (what CI runs) takes about 20 s for all twelve; a debug
/// build about 3 min, so there it checks German, Russian and Japanese only (long words, Cyrillic,
/// CJK). For all of them in a debug build:
///
///     LAYOUT_ALL_LANGS=1 cargo test --lib every_screen_lays_out_in_every_language -- --nocapture
#[test]
fn every_screen_lays_out_in_every_language() {
    let all = !cfg!(debug_assertions) || std::env::var("LAYOUT_ALL_LANGS").is_ok();
    let mut failed = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code).filter(|c| *c != "en" && (all || matches!(*c, "de" | "ru" | "ja"))) {
        if std::panic::catch_unwind(|| sweep_in(lang, std::env::var("LAYOUT_ONLY").ok().as_deref(), false)).is_err() {
            failed.push(lang);
        }
    }
    {
        crate::i18n::set(Some("en"));
    }
    assert!(failed.is_empty(), "layout problems in: {failed:?}");
}

/// Where the text boxes of a frame are, without their frames.
pub(crate) fn text_boxes(out: &egui::FullOutput) -> Vec<egui::Rect> {
    let nodes = out.platform_output.accesskit_update.iter().flat_map(|t| &t.nodes);
    let of = |b: egui::accesskit::Rect| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
    nodes.filter(|(_, n)| n.role() == egui::accesskit::Role::TextInput).filter_map(|(_, n)| n.bounds().map(of)).collect()
}

/// What can be tapped in a frame drawn for a finger and is less than 48 px high or wide, or lies
/// over its neighbour. Names and other text only show a hint when tapped, so they don't count.
pub(crate) fn small_targets(ctx: &egui::Context, out: &egui::FullOutput) -> Vec<String> {
    use egui::accesskit::Role;
    let Some(tree) = &out.platform_output.accesskit_update else { return vec!["no accessibility tree".into()] };
    // The layer each one is in and the part of it that shows: what is scrolled out of sight or
    // lies under a window is no neighbour.
    let places: std::collections::HashMap<u64, (egui::LayerId, egui::Rect)> =
        ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, l)| l.iter().map(|w| (w.id.value(), (w.layer_id, w.interact_rect)))).collect());
    let mut seen: Vec<(egui::LayerId, egui::Rect, String)> = vec![];
    let mut bad = vec![];
    for (id, node) in &tree.nodes {
        let taps = node.default_action_verb().is_some() || matches!(node.role(), Role::TextInput | Role::SpinButton | Role::Slider | Role::ComboBox);
        // Scroll bars, and the areas that hold a window's clicks, have no role.
        if !taps || node.is_hidden() || matches!(node.role(), Role::Label | Role::ScrollBar | Role::Unknown) {
            continue;
        }
        let Some(b) = node.bounds() else { continue };
        let mut r = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
        if node.role() == Role::TextInput {
            // A text box reports itself without its frame.
            r = r.expand2(egui::vec2(4.0, 2.0));
        }
        let what = format!("{:?} {:?}", node.role(), node.name().unwrap_or_default());
        if r.width() < 47.5 || r.height() < 47.5 {
            bad.push(format!("small target: {what} is {:.0}x{:.0}", r.width(), r.height()));
        }
        if let Some((layer, shown)) = places.get(&id.0) {
            seen.push((*layer, *shown, what));
        }
    }
    for (i, (layer, a, what)) in seen.iter().enumerate() {
        for (_, b, other) in seen[i + 1..].iter().filter(|s| s.0 == *layer) {
            let over = a.intersect(*b);
            if over.width() > 1.0 && over.height() > 1.0 && a != b {
                bad.push(format!("overlap: {what} and {other} by {:.0}x{:.0}", over.width(), over.height()));
            }
        }
    }
    bad
}

/// In touch mode everything to tap on every game screen is at least 48 px high and wide, apart
/// from its neighbours, and nothing runs past the edge of a phone, in every language (in a debug
/// build English, German and Russian only; see above).
#[test]
fn every_screen_fits_a_finger_on_a_phone() {
    let all = !cfg!(debug_assertions) || std::env::var("LAYOUT_ALL_LANGS").is_ok();
    let mut failed = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code).filter(|c| all || matches!(*c, "en" | "de" | "ru")) {
        if std::panic::catch_unwind(|| sweep_in(lang, std::env::var("LAYOUT_ONLY").ok().as_deref(), true)).is_err() {
            failed.push(lang);
        }
    }
    crate::i18n::set(Some("en"));
    assert!(failed.is_empty(), "touch layout problems in: {failed:?}");
}

/// Every sample the readers' tests build must accept edits the way the app does: each edited value is
/// written, the file is read back, and the read-back document matches the edited one (no stale copy of a
/// changed value, no refused write). Needs no real saves; the same check runs over real saves in the bug hunt.
#[test]
fn every_synthetic_sample_accepts_its_edits() {
    let mut bad = Vec::new();
    for (bytes, file) in samples() {
        let opts = Options::for_path(std::path::Path::new(file));
        let mut report = Vec::new();
        crate::bughunt::edit_test_capped(&bytes, &opts, &mut report, Some(25));
        for l in report.iter().filter(|l| l.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && !allowed_edit_problem(l)) {
            bad.push(format!("{file}: {l}"));
        }
    }
    assert!(bad.is_empty(), "edits that were refused or read back differently:\n{}", bad.join("\n"));
}

/// Problems that are by design: a batch of random picks that the editor rightly refuses.
fn allowed_edit_problem(line: &str) -> bool {
    ["a Sim can't have the same trait twice", "that stack or quality doesn't fit the item picked for it"].iter().any(|p| line.contains(p))
}

/// Text that is hard to read against what is painted behind it (under 4.5:1, or 3:1 for large
/// text). The background is every filled box painted earlier that lies under the text's middle.
pub(crate) fn faint_text(out: &egui::FullOutput, v: &egui::Visuals, least: f32) -> Vec<String> {
    faint_in(out, v, least, false).0
}

/// `faint_text` for disabled buttons, and the texts of those that were seen.
pub(crate) fn faint_disabled(out: &egui::FullOutput, v: &egui::Visuals, least: f32) -> (Vec<String>, Vec<String>) {
    faint_in(out, v, least, true)
}

fn faint_in(out: &egui::FullOutput, v: &egui::Visuals, least: f32, off: bool) -> (Vec<String>, Vec<String>) {
    use egui::{epaint::Shape, Color32};
    fn over(top: Color32, under: Color32) -> Color32 {
        // Colours are premultiplied by their alpha.
        let k = 1.0 - top.a() as f32 / 255.0;
        let m = |t: u8, u: u8| (t as f32 + u as f32 * k).round().min(255.0) as u8;
        Color32::from_rgb(m(top.r(), under.r()), m(top.g(), under.g()), m(top.b(), under.b()))
    }
    fn flat<'a>(s: &'a Shape, out: &mut Vec<&'a Shape>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| flat(s, out)),
            other => out.push(other),
        }
    }
    // The fills of a disabled part of the window, whose text need not stand out.
    let disabled: Vec<Color32> = [v.panel_fill, v.window_fill, v.faint_bg_color, v.extreme_bg_color, v.widgets.inactive.bg_fill, v.selection.bg_fill].map(|c| v.gray_out(c)).to_vec();
    let panel = v.panel_fill;
    let mut boxes: Vec<(egui::Rect, Color32)> = vec![];
    let mut halos: Vec<egui::Pos2> = vec![];
    let (mut bad, mut seen) = (vec![], vec![]);
    for cs in &out.shapes {
        let mut shapes = vec![];
        flat(&cs.shape, &mut shapes);
        for sh in shapes {
            match sh {
                Shape::Rect(r) if r.fill.a() > 0 => boxes.push((r.rect.intersect(cs.clip_rect), r.fill)),
                Shape::Circle(c) if c.fill.a() > 0 => boxes.push((egui::Rect::from_center_size(c.center, egui::Vec2::splat(c.radius * 2.0)).intersect(cs.clip_rect), c.fill)),
                Shape::Text(t) => {
                    let text = t.galley.text();
                    // egui's debug warning for two widgets sharing one id: they also share the
                    // keyboard focus.
                    if text.contains(" use of ") && text.contains(" ID ") {
                        bad.push(format!("two controls share an id: {text:?}"));
                    }
                    if !text.chars().any(|c| c.is_alphanumeric()) || text.starts_with("egui ") {
                        continue;
                    }
                    let at = t.pos + t.galley.rect.center().to_vec2();
                    let Some(at) = cs.clip_rect.contains(at).then_some(at) else { continue };
                    let bg = boxes.iter().filter(|(r, _)| r.contains(at)).fold(panel, |u, (_, c)| over(*c, u));
                    for s in &t.galley.job.sections {
                        let mut fg = t.override_text_color.unwrap_or(s.format.color);
                        if fg == Color32::PLACEHOLDER {
                            fg = t.fallback_color;
                        }
                        // The dark copies drawn behind the figures on a bar.
                        if fg.r() == 0 && fg.g() == 0 && fg.b() == 0 && fg.a() < 255 {
                            halos.push(at);
                            continue;
                        }
                        if halos.iter().any(|h| h.distance(at) < 2.0) {
                            continue;
                        }
                        if off {
                            if bg != v.widgets.noninteractive.weak_bg_fill && !disabled.contains(&bg) {
                                continue;
                            }
                            seen.push(text.to_string());
                            // The faded colour: the one in the text's own section is from before that.
                            fg = t.fallback_color;
                        } else if disabled.contains(&bg) {
                            continue;
                        }
                        let under = s.format.background;
                        let bg = if under.a() > 0 { over(under, bg) } else { bg };
                        let shown = over(fg.gamma_multiply(t.opacity_factor), bg);
                        let large = s.format.font_id.size >= 24.0;
                        let ratio = crate::theme::contrast(shown, bg);
                        let part: String = t.galley.job.text[s.byte_range.clone()].chars().take(30).collect();
                        if part.trim().is_empty() || ratio >= if large { 3.0 } else { least } {
                            continue;
                        }
                        bad.push(format!("{ratio:.1} {shown:?} on {bg:?}: {part:?}"));
                    }
                }
                _ => {}
            }
        }
    }
    (bad, seen)
}

/// Text on every game screen stands out from what is behind it, in every theme.
#[test]
fn text_on_every_screen_has_enough_contrast() {
    crate::i18n::set(Some("en"));
    let ctx = new_ctx();
    let mut all = fixtures(&ctx);
    if let Ok(o) = std::env::var("LAYOUT_ONLY") {
        all.retain(|f| f.name.contains(&o));
    }
    let mut report = vec![];
    for look in crate::theme::Look::ALL {
        crate::theme::apply(&ctx, look);
        for f in &all {
            ctx.memory_mut(|m| m.data = Default::default());
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                draw(&ctx, f, WIDE, Some(""));
                draw(&ctx, f, WIDE, None);
                faint_text(&draw(&ctx, f, WIDE, None).out, &crate::theme::visuals(look), 4.5)
            }));
            let mut bad = r.unwrap_or_default();
            bad.sort();
            bad.dedup();
            for b in bad {
                report.push(format!("{look:?} {}: {b}", f.name));
            }
        }
    }
    assert!(report.is_empty(), "{} pieces of text are hard to read:\n{}", report.len(), report.iter().take(3000).cloned().collect::<Vec<_>>().join("\n"));
}

/// The text of a drawn screen, one line for each row of it, with the controls in brackets.
fn text_of(d: &Drawn) -> String {
    let mut words: Vec<(f32, f32, String)> = vec![];
    for cs in &d.out.shapes {
        let mut stack = vec![&cs.shape];
        while let Some(sh) = stack.pop() {
            match sh {
                egui::epaint::Shape::Vec(v) => stack.extend(v.iter()),
                egui::epaint::Shape::Text(t) if cs.clip_rect.intersects(sh.visual_bounding_rect()) && !t.galley.text().trim().is_empty() => {
                    words.push((t.pos.y + t.galley.size().y.min(20.0) / 2.0, t.pos.x, t.galley.text().replace('\n', " / ")));
                }
                _ => {}
            }
        }
    }
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rows: Vec<(f32, Vec<(f32, String)>)> = vec![];
    for (y, x, t) in words {
        match rows.last_mut() {
            Some((at, row)) if y - *at < 8.0 => row.push((x, t)),
            _ => rows.push((y, vec![(x, t)])),
        }
    }
    rows.iter_mut().fold(String::new(), |mut out, (_, row)| {
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.push_str(&row.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" | "));
        out.push('\n');
        out
    })
}

/// The same checks on real saves, whose names and numbers are longer than the made-up ones:
/// `SAVE_EDITOR_SCAN` is a list of files. `LAYOUT_LANG` picks the language, and with
/// `LAYOUT_TEXT=<folder>` the text of every screen is written there, a file for each save.
#[test]
#[ignore]
fn real_saves_lay_out_evenly() {
    let lang = std::env::var("LAYOUT_LANG").unwrap_or_else(|_| "en".into());
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).expect("the list of files");
    let text = std::env::var_os("LAYOUT_TEXT").map(std::path::PathBuf::from);
    let height = std::env::var("LAYOUT_HEIGHT").ok().and_then(|h| h.parse().ok()).unwrap_or(3000.0);
    for (n, path) in list.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate() {
        let (path, lang, text) = (path.to_string(), lang.clone(), text.clone());
        // A save read deep inside itself needs the room the window's thread has.
        let done = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            crate::i18n::set(Some(&lang));
            let Ok(raw) = std::fs::read(&path) else { return };
            let d = decode_with(&raw, &Options::for_path(std::path::Path::new(&path)));
            let game = match &d.content {
                Content::Tree(t) => game_ui::detect(&t.kind_name, &t.view),
                Content::Json { value, .. } => game_ui::detect("JSON", value),
                _ => None,
            };
            let Some(game) = game else { return println!("NOSCREEN\t{path}") };
            let f = Fixture { game, name: screen_name(game), source: "sample", doc: Some(d), root: Value::Null };
            let ctx = new_ctx();
            for w in [WIDE, PHONE] {
                for b in check_screen(&ctx, &f, w).0 {
                    if !allowed(&f.name, &b) {
                        println!("LAYOUT\t{}\t{path}\t{w}\t{b}", f.name);
                    }
                }
            }
            if let Some(dir) = text {
                let ctx = new_ctx();
                for _ in 0..2 {
                    draw_high(&ctx, &f, WIDE, height, None);
                }
                let editable = f.doc.as_ref().map_or(0, |d| if let Content::Tree(t) = &d.content { t.editable.len() } else { 1 });
                let out = format!("# {}\n# {path}\n# {editable} values can be changed\n{}", f.name, text_of(&draw_high(&ctx, &f, WIDE, height, None)));
                std::fs::write(dir.join(format!("{n:04}.txt")), out).unwrap();
            }
            println!("OK\t{}\t{path}", f.name);
        });
        if done.unwrap().join().is_err() {
            println!("PANIC\t{n}");
        }
    }
}

/// How long a frame takes on real saves, in a window of ordinary size once the screen has
/// settled: a line for each screen with a tab that takes longer than `FRAME_MS` (30 by default),
/// or ten times that to be drawn first or to be read. `SAVE_EDITOR_SCAN` is a list of files.
#[test]
#[ignore]
fn real_saves_draw_quickly() {
    let list = std::fs::read_to_string(std::env::var("SAVE_EDITOR_SCAN").expect("SAVE_EDITOR_SCAN")).expect("the list of files");
    let slow: f32 = std::env::var("FRAME_MS").ok().and_then(|m| m.parse().ok()).unwrap_or(30.0);
    for path in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let path = path.to_string();
        let done = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            let Ok(raw) = std::fs::read(&path) else { return };
            let t = std::time::Instant::now();
            let d = decode_with(&raw, &Options::for_path(std::path::Path::new(&path)));
            let read = t.elapsed().as_secs_f32() * 1000.0;
            let game = match &d.content {
                Content::Tree(t) => game_ui::detect(&t.kind_name, &t.view),
                Content::Json { value, .. } => game_ui::detect("JSON", value),
                _ => None,
            };
            let Some(game) = game else { return };
            let f = Fixture { game, name: screen_name(game), source: "sample", doc: Some(d), root: Value::Null };
            let ctx = new_ctx();
            // The tabs out of sight are left alone while the save stays as it is, as in the window.
            game_ui::set_data_version(&ctx, 1);
            let draw = |tab: &str| draw_high(&ctx, &f, WIDE, 900.0, Some(tab));
            let t = std::time::Instant::now();
            draw("");
            let opened = t.elapsed().as_secs_f32() * 1000.0;
            let mut worst = (0.0, String::new());
            for tab in game_ui::sections(&ctx) {
                (0..3).for_each(|_| drop(draw(&tab.title)));
                let t = std::time::Instant::now();
                draw(&tab.title);
                let took = t.elapsed().as_secs_f32() * 1000.0;
                if took > worst.0 {
                    worst = (took, tab.title);
                }
            }
            if worst.0 > slow || opened.max(read) > slow * 10.0 {
                println!("FRAME\t{:.0} ms\t{opened:.0} ms\t{read:.0} ms\t{}: {}\t{path}", worst.0, f.name, worst.1);
            }
        });
        let _ = done.unwrap().join();
    }
}
