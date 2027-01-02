//! Layout guards: draws windows off-screen at several sizes and fails when text is cut off at the
//! side of its box or a window doesn't fit the screen.

use super::*;

/// Text that sticks out sideways past the area it was clipped to (so it is cut off or spills
/// into a neighbour). Returns one line per offender.
pub(crate) fn cut_off_text(out: &egui::FullOutput) -> Vec<String> {
    let mut bad = vec![];
    for cs in &out.shapes {
        let mut stack = vec![&cs.shape];
        while let Some(sh) = stack.pop() {
            match sh {
                egui::epaint::Shape::Vec(v) => stack.extend(v.iter()),
                egui::epaint::Shape::Text(t) => {
                    let r = t.galley.rect.translate(t.pos.to_vec2());
                    // 1 px for rounding; text under the top/bottom edge is just scrolled.
                    if r.right() > cs.clip_rect.right() + 1.0 || r.left() < cs.clip_rect.left() - 1.0 {
                        let s: String = t.galley.text().chars().take(50).collect();
                        bad.push(format!("{s:?} spans {:.0}..{:.0} but is clipped to {:.0}..{:.0}", r.left(), r.right(), cs.clip_rect.left(), cs.clip_rect.right()));
                    }
                }
                _ => {}
            }
        }
    }
    bad
}

pub(super) fn input(w: f32, h: f32) -> egui::RawInput {
    egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() }
}

#[test]
fn find_my_games_saves_fits_every_size() {
    let long = "C:\\Users\\SomeOne\\AppData\\Local\\Packages\\Some.Very.Long.PublisherName.GameTitle_8wekyb3d8bbwe\\SystemAppData\\wgs\\0009000000AB1234_0000000000000000000000007B2E4C81\\Slot1";
    let found: Vec<Option<Vec<crate::games::Found>>> = crate::games::GAMES
        .iter()
        .map(|_| Some((0..6).map(|i| crate::games::Found { path: PathBuf::from(format!("{long}\\quicksave_{i}.sav")), modified: Some(std::time::SystemTime::now()), size: 1 << 20, label: None }).collect()))
        .collect();
    let found: SaveSearch = std::sync::Arc::new(std::sync::Mutex::new(found));
    // The longest names, the ones covering many games, and a couple of ordinary ones.
    let mut picks: Vec<usize> = (0..crate::games::GAMES.len()).collect();
    picks.sort_by_key(|&i| std::cmp::Reverse(crate::games::GAMES[i].name.len()));
    picks.truncate(6);
    picks.extend((0..crate::games::GAMES.len()).filter(|&i| crate::games::many_games(&crate::games::GAMES[i])).take(2));
    picks.push(0);
    let mut problems = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
    crate::i18n::set(Some(lang));
    for dark in [true, false] {
        for (w, h) in [(1280.0, 800.0), (1000.0, 700.0), (820.0, 600.0), (640.0, 480.0), (380.0, 760.0)] {
            for &pick in &picks {
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                crate::theme::apply(&ctx, dark);
                let mut gp = GamePicker::with(found.clone());
                gp.only_found = Some(true);
                gp.picked = Some(pick);
                for frame in 0..4 {
                    let out = ctx.run(input(w, h), |ctx| {
                        game_picker_window(ctx, &mut gp);
                    });
                    if frame == 3 {
                        let id = egui::Id::new(tr("Find my game's saves"));
                        let area = ctx.memory(|m| m.area_rect(id)).unwrap();
                        let who = format!("{} at {w}x{h} dark={dark} {lang}", crate::games::GAMES[pick].name);
                        if area.left() < -0.5 || area.top() < -0.5 || area.right() > w + 0.5 || area.bottom() > h + 0.5 {
                            problems.push(format!("{who}: window {area:?} leaves the screen"));
                        }
                        for t in cut_off_text(&out) {
                            problems.push(format!("{who}: {t}"));
                        }
                    }
                }
            }
        }
    }
    }
    crate::i18n::set(Some("en"));
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} layout problems:\n{}", problems.len(), problems.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

pub(super) fn window() -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, true);
    ctx
}

/// A Hollow Knight save as plain JSON: a header card with tiles and several panels.
pub(super) fn knight_save(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("use-phone-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("user1.json");
    let pd = json!({"playerData": {"geo": 1234, "maxHealthBase": 5, "charmSlots": 3, "ore": 2, "simpleKeys": 1, "nailDamage": 5, "maxMP": 99, "MPReserveMax": 33, "health": 5, "maxHealth": 5, "hasDash": true, "playTime": 7200.0}});
    std::fs::write(&path, serde_json::to_vec_pretty(&pd).unwrap()).unwrap();
    path
}

pub(super) fn panel_rect(ctx: &egui::Context, id: &str) -> Option<egui::Rect> {
    egui::containers::panel::PanelState::load(ctx, egui::Id::new(id)).map(|p| p.rect)
}

pub(super) fn run_frames(app: &mut App, ctx: &egui::Context, w: f32, h: f32, n: usize) -> egui::FullOutput {
    let mut last = None;
    for _ in 0..n {
        let mut raw = input(w, h);
        // Time moves on, so scrolling animations finish.
        raw.time = Some(ctx.input(|i| i.time) + 0.5);
        eframe::App::raw_input_hook(app, ctx, &mut raw);
        last = Some(ctx.run(raw, |ctx| app.frame(ctx)));
    }
    last.unwrap()
}

/// The start page's game rows: the "Other saves" button sits at the right edge of an
/// equal-height row and nothing is cut off or runs under it, in every language and size.
#[test]
fn start_page_game_rows_stay_even_with_other_saves_button() {
    let long = "C:\\Users\\SomeOne\\AppData\\Local\\Packages\\Some.Very.Long.PublisherName.GameTitle_8wekyb3d8bbwe\\Slot1";
    let singles: Vec<usize> = (0..crate::games::GAMES.len()).filter(|&i| !crate::games::many_games(&crate::games::GAMES[i])).take(4).collect();
    let mut v: Vec<Option<Vec<crate::games::Found>>> = vec![Some(vec![]); crate::games::GAMES.len()];
    for (k, &i) in singles.iter().enumerate() {
        let n = if k % 2 == 0 { 5 } else { 1 };
        v[i] = Some((0..n).map(|j| crate::games::Found { path: PathBuf::from(format!("{long}\\quicksave_{j}.sav")), modified: Some(std::time::SystemTime::now()), size: 1 << 20, label: None }).collect());
    }
    let found: SaveSearch = std::sync::Arc::new(std::sync::Mutex::new(v));
    let mut problems = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
        crate::i18n::set(Some(lang));
        for (w, h) in [(1280.0, 800.0), (820.0, 600.0), (380.0, 760.0)] {
            let ctx = window();
            let mut app = App::with(&ctx, Settings::default());
            app.saves_found = Some(found.clone());
            let mut out = None;
            for _ in 0..4 {
                out = Some(ctx.run(input(w, h), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        app.your_games(ui);
                    });
                }));
            }
            let who = format!("{lang} at {w}x{h}");
            let out = out.unwrap();
            for t in cut_off_text(&out) {
                problems.push(format!("{who}: {t}"));
            }
            // No two pieces of text may overlap each other.
            let mut texts: Vec<(egui::Rect, String)> = vec![];
            for cs in &out.shapes {
                let mut stack = vec![&cs.shape];
                while let Some(sh) = stack.pop() {
                    match sh {
                        egui::epaint::Shape::Vec(v) => stack.extend(v.iter()),
                        egui::epaint::Shape::Text(t) if !t.galley.text().trim().is_empty() => {
                            texts.push((t.galley.rect.translate(t.pos.to_vec2()).intersect(cs.clip_rect), t.galley.text().chars().take(30).collect()));
                        }
                        _ => {}
                    }
                }
            }
            for (i, a) in texts.iter().enumerate() {
                for b in &texts[i + 1..] {
                    let o = a.0.intersect(b.0);
                    if o.width() > 2.0 && o.height() > 2.0 {
                        problems.push(format!("{who}: {:?} overlaps {:?}", a.1, b.1));
                    }
                }
            }
        }
    }
    crate::i18n::set(Some("en"));
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn phone_layout_has_one_toolbar_line_and_section_tabs_in_every_language() {
    let path = knight_save("chips");
    let mut problems = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
        crate::i18n::set(Some(lang));
        for (w, h) in [(360.0, 740.0), (412.0, 900.0), (600.0, 900.0)] {
            let ctx = window();
            let mut app = App::with(&ctx, Settings::default());
            app.load(&path);
            assert_eq!(app.doc.as_ref().and_then(|d| d.game), Some(crate::game_ui::Game::HollowKnight), "{}", app.status);
            // An edit, so Save shows its count and a section gets the edited mark.
            app.apply_edit("/playerData/geo".into(), json!(5000), 0.0);
            let out = run_frames(&mut app, &ctx, w, h, 5);
            let who = format!("{lang} at {w}x{h}");
            if panel_rect(&ctx, "menu").is_some() {
                problems.push(format!("{who}: the menu bar is shown on a phone"));
            }
            match panel_rect(&ctx, "toolbar") {
                Some(r) if r.height() > 60.0 => problems.push(format!("{who}: toolbar is {} px tall (more than one line)", r.height())),
                None => problems.push(format!("{who}: no toolbar")),
                _ => {}
            }
            let secs = crate::game_ui::sections(&ctx);
            let titles: Vec<&str> = secs.iter().map(|s| s.title.as_str()).collect();
            if secs.len() < 3 {
                problems.push(format!("{who}: only {} sections: {titles:?}", secs.len()));
            }
            // The tabs wrap onto more lines, so none runs past the edge.
            for t in cut_off_text(&out) {
                problems.push(format!("{who}: {t}"));
            }
        }
    }
    crate::i18n::set(Some("en"));
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

/// The toolbar is one line at every window width, with nothing past its edge, however long the
/// file's name is.
#[test]
fn the_toolbar_is_one_line_in_every_language_and_width() {
    let short = knight_save("bar");
    let long = short.with_file_name("a_hero_with_a_very_long_name_and_an_even_longer_title_2026-12-31_slot_0012.json");
    std::fs::copy(&short, &long).unwrap();
    let mut problems = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
        crate::i18n::set(Some(lang));
        for open in [None, Some(&short), Some(&long)] {
            let ctx = window();
            let mut app = App::with(&ctx, Settings::default());
            if let Some(p) = open {
                app.load(p);
                app.apply_edit("/playerData/geo".into(), json!(5000), 0.0);
            }
            for w in [640.0, 700.0, 820.0, 900.0, 1000.0, 1150.0, 1600.0] {
                let out = run_frames(&mut app, &ctx, w, 700.0, 3);
                let who = format!("{lang} at {w}, file {:?}", open.map(|p| file_name(p).len()));
                let bar = panel_rect(&ctx, "toolbar").unwrap();
                if bar.height() > 44.0 || bar.right() > w + 0.5 {
                    problems.push(format!("{who}: the toolbar is {bar:?}"));
                }
                for (t, [l, top, r, bottom]) in text_layout(&out) {
                    if (top as f32) >= bar.top() && (bottom as f32) <= bar.bottom() && (r as f32 > w || l < 0) {
                        problems.push(format!("{who}: {t:?} spans {l}..{r}"));
                    }
                }
                // Enough of the name is left to tell one save from another.
                if open == Some(&long) {
                    let name = text_layout(&out).into_iter().find(|(t, at)| t.contains('\u{2026}') && (at[3] as f32) <= bar.bottom() && t.ends_with("json")).map(|(t, _)| t);
                    if name.as_ref().is_some_and(|n| n.chars().count() < 12) {
                        problems.push(format!("{who}: the name is down to {name:?}"));
                    }
                }
            }
        }
    }
    crate::i18n::set(Some("en"));
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

/// Save manager and Close save stay within reach of the keyboard when they are folded away: Tab
/// gets to the "More buttons" menu, and Enter opens it.
#[test]
fn the_folded_toolbar_buttons_work_from_the_keyboard() {
    crate::i18n::set(Some("en"));
    let path = knight_save("barkeys");
    let ctx = window();
    let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
    app.load(&path);
    let (w, h) = (700.0, 600.0);
    run_frames(&mut app, &ctx, w, h, 4);
    let press = |app: &mut App, key: egui::Key| {
        let mut all = vec![];
        for pressed in [true, false] {
            let mut raw = input(w, h);
            raw.time = Some(ctx.input(|i| i.time) + 0.5);
            raw.events = vec![egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Default::default() }];
            let out = ctx.run(raw, |ctx| app.frame(ctx));
            all.extend(out.platform_output.events.into_iter().map(|e| e.widget_info().label.clone().unwrap_or_default()));
        }
        all
    };
    let mut passed = vec![];
    while passed.len() < 200 && !passed.iter().any(|l| l == "More buttons") {
        passed.extend(press(&mut app, egui::Key::Tab));
        passed.push(String::new());
    }
    assert!(passed.iter().any(|l| l == "More buttons"), "Tab never reached the menu, only {passed:?}");
    press(&mut app, egui::Key::Enter);
    let shown: Vec<String> = text_layout(&run_frames(&mut app, &ctx, w, h, 2)).into_iter().map(|(t, _)| t).collect();
    for want in ["Save manager", "Close save"] {
        assert!(shown.iter().any(|t| t == want), "{want} is not in the menu");
    }
}

/// Each panel of a game screen is a tab: only the open one is drawn, the others sit
/// out of sight, and Advanced (Values and Tree) comes last.
#[test]
fn a_game_screen_shows_one_section_tab_at_a_time() {
    crate::i18n::set(Some("en"));
    let path = knight_save("tabs");
    let ctx = window();
    let mut app = App::with(&ctx, Settings::default());
    app.load(&path);
    let (w, h) = (1100.0, 900.0);
    let shown = |out: &egui::FullOutput| -> String {
        let mut all = String::new();
        let mut stack: Vec<&egui::epaint::Shape> = out.shapes.iter().map(|c| &c.shape).collect();
        while let Some(sh) = stack.pop() {
            match sh {
                egui::epaint::Shape::Vec(v) => stack.extend(v.iter()),
                egui::epaint::Shape::Text(t) => {
                    all.push_str(t.galley.text());
                    all.push('\n');
                }
                _ => {}
            }
        }
        all
    };
    run_frames(&mut app, &ctx, w, h, 4);
    let secs = crate::game_ui::sections(&ctx);
    assert!(secs.len() >= 2, "{secs:?}");
    let (first, second) = (secs[0].title.clone(), secs[1].title.clone());
    let on_first = shown(&run_frames(&mut app, &ctx, w, h, 3));
    assert!(on_first.contains(&format!("{first}\n")), "the first tab is open at first");
    assert!(!on_first.contains(&format!("{second}\n")) || on_first.matches(&format!("{second}\n")).count() == 1, "the second tab's panel is out of sight (only its tab label shows)");
    app.game_section = second.clone();
    let on_second = shown(&run_frames(&mut app, &ctx, w, h, 3));
    assert_eq!(on_second.matches(&format!("{second}\n")).count(), 1, "its tab label; its panel has no title of the same name");
    assert_eq!(on_second.matches(&format!("{first}\n")).count(), 1, "the first panel is gone, its tab label stays");
    assert_eq!(crate::game_ui::sections(&ctx), secs, "every section is still drawn, so the tabs stay");
}

/// Hidden tabs are not laid out again while the data stays the same, but their edit marks
/// and quick actions still follow every change, whichever tab is open.
#[test]
fn hidden_tabs_keep_their_marks_without_being_laid_out_again() {
    crate::i18n::set(Some("en"));
    let path = knight_save("tabcache");
    let ctx = window();
    let mut app = App::with(&ctx, Settings::default());
    app.load(&path);
    let (w, h) = (1100.0, 900.0);
    run_frames(&mut app, &ctx, w, h, 4);
    let titles: Vec<String> = crate::game_ui::sections(&ctx).iter().map(|s| s.title.clone()).collect();
    assert!(titles.len() >= 2);
    let marks = |app: &mut App| -> Vec<Vec<bool>> {
        titles
            .iter()
            .map(|t| {
                app.game_section = t.clone();
                run_frames(app, &ctx, w, h, 3);
                crate::game_ui::sections(&ctx).iter().map(|s| s.edited).collect()
            })
            .collect()
    };
    let before = marks(&mut app);
    assert!(before.iter().all(|m| m.iter().all(|e| !e)), "nothing edited yet: {before:?}");
    // Nail damage is on the Nail & soul tab, which isn't the first one.
    app.apply_edit("/playerData/nailDamage".into(), json!(9), 0.0);
    let after = marks(&mut app);
    let nail = titles.iter().position(|t| t == "Nail & soul").expect("a Nail & soul tab");
    assert!(after[0][nail] && after[0].iter().filter(|&&e| e).count() == 1, "the edit is marked on its tab only: {after:?}");
    assert!(after.iter().all(|m| *m == after[0]), "the same marks whichever tab is open: {after:?}");
    app.undo_redo(true);
    let undone = marks(&mut app);
    assert_eq!(undone, before, "undo takes the mark away again");
}

#[test]
fn desktop_keeps_its_menu_bar_and_save_shows_the_count() {
    crate::i18n::set(Some("en"));
    let path = knight_save("desk");
    let ctx = window();
    let mut app = App::with(&ctx, Settings::default());
    app.load(&path);
    app.apply_edit("/playerData/geo".into(), json!(5000), 0.0);
    let out = run_frames(&mut app, &ctx, 1280.0, 800.0, 4);
    assert!(panel_rect(&ctx, "menu").is_some(), "the menu bar is missing on a wide window");
    assert!(panel_rect(&ctx, "toolbar").is_some_and(|r| r.height() < 56.0), "the toolbar wrapped on a wide window");
    assert_eq!(app.save_label(), "Save (1)");
    assert!(cut_off_text(&out).is_empty(), "{:?}", cut_off_text(&out));
}

#[test]
fn a_dismissed_file_note_stays_hidden_and_comes_back_from_the_view_menu() {
    let ctx = window();
    let mut app = App::with(&ctx, Settings::default());
    app.doc_note = "Level, experience and gold.".into();
    assert!(!app.note_hidden());
    app.settings.hidden_notes.push(Settings::note_key(&app.doc_note));
    assert!(app.note_hidden());
    // Another file with the same note: still hidden.
    app.doc_note = "Level, experience and gold.".into();
    assert!(app.note_hidden());
    app.doc_note = "Something else.".into();
    assert!(!app.note_hidden());
}

/// Every piece of text a frame painted, with where it sits, in reading order.
pub(super) fn text_layout(out: &egui::FullOutput) -> Vec<(String, [i32; 4])> {
    let mut v = vec![];
    for cs in &out.shapes {
        let mut stack = vec![&cs.shape];
        while let Some(sh) = stack.pop() {
            match sh {
                egui::epaint::Shape::Vec(x) => stack.extend(x.iter()),
                egui::epaint::Shape::Text(t) if !t.galley.text().trim().is_empty() => {
                    let r = t.galley.rect.translate(t.pos.to_vec2());
                    v.push((t.galley.text().to_string(), [r.left().round() as i32, r.top().round() as i32, r.right().round() as i32, r.bottom().round() as i32]));
                }
                _ => {}
            }
        }
    }
    v.sort();
    v
}

/// Shrinking the window (to a phone size and back) must leave the same layout as a window
/// that was never shrunk: nothing remembered from the small size may linger.
#[test]
fn growing_the_window_back_restores_the_layout() {
    crate::i18n::set(Some("en"));
    let path = knight_save("regrow");
    let mut problems = vec![];
    for (big, small) in [((1280.0, 800.0), (380.0, 760.0)), ((1280.0, 800.0), (700.0, 600.0)), ((900.0, 700.0), (500.0, 700.0))] {
        let fresh_ctx = window();
        let mut fresh = App::with(&fresh_ctx, Settings::default());
        fresh.load(&path);
        let want = text_layout(&run_frames(&mut fresh, &fresh_ctx, big.0, big.1, 8));
        let ctx = window();
        let mut app = App::with(&ctx, Settings::default());
        app.load(&path);
        run_frames(&mut app, &ctx, big.0, big.1, 8);
        run_frames(&mut app, &ctx, small.0, small.1, 8);
        let got = text_layout(&run_frames(&mut app, &ctx, big.0, big.1, 8));
        if got != want {
            let missing: Vec<_> = want.iter().filter(|x| !got.contains(x)).take(6).collect();
            let extra: Vec<_> = got.iter().filter(|x| !want.contains(x)).take(6).collect();
            problems.push(format!("{big:?} -> {small:?} -> {big:?}: differs from a fresh window\n  expected {missing:?}\n  got {extra:?}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Ctrl+PageDown / Ctrl+PageUp step through a game screen's section tabs, then Advanced, and
/// round again.
#[test]
fn ctrl_page_keys_step_through_the_section_tabs() {
    crate::i18n::set(Some("en"));
    let path = knight_save("pagekeys");
    let ctx = window();
    let mut app = App::with(&ctx, Settings::default());
    app.load(&path);
    let (w, h) = (1100.0, 900.0);
    run_frames(&mut app, &ctx, w, h, 4);
    let titles: Vec<String> = crate::game_ui::sections(&ctx).iter().map(|s| s.title.clone()).collect();
    assert!(titles.len() >= 2);
    let press = |app: &mut App, key: egui::Key| {
        for pressed in [true, false] {
            let mut raw = input(w, h);
            raw.time = Some(ctx.input(|i| i.time) + 0.5);
            raw.events = vec![egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: egui::Modifiers::COMMAND }];
            let _ = ctx.run(raw, |ctx| app.frame(ctx));
        }
        run_frames(app, &ctx, w, h, 2);
    };
    press(&mut app, egui::Key::PageDown);
    assert_eq!((app.tab == Tab::Game, app.game_section.as_str()), (true, titles[1].as_str()));
    press(&mut app, egui::Key::PageUp);
    press(&mut app, egui::Key::PageUp);
    assert!(app.tab != Tab::Game, "before the first section comes Advanced");
    press(&mut app, egui::Key::PageDown);
    assert_eq!((app.tab == Tab::Game, app.game_section.as_str()), (true, titles[0].as_str()));
}

/// The galleys on the window whose text is `text`, with their places.
fn galleys(out: &egui::FullOutput, text: &str) -> Vec<(egui::Pos2, std::sync::Arc<egui::Galley>)> {
    fn walk(s: &egui::Shape, text: &str, out: &mut Vec<(egui::Pos2, std::sync::Arc<egui::Galley>)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, text, out)),
            egui::Shape::Text(t) if t.galley.text() == text => out.push((t.pos, t.galley.clone())),
            _ => {}
        }
    }
    let mut found = vec![];
    out.shapes.iter().for_each(|s| walk(&s.shape, text, &mut found));
    found
}

#[test]
fn a_message_is_shown_whole_in_a_small_window() {
    crate::i18n::set(Some("en"));
    let path = knight_save("long_message");
    for w in [380.0, 420.0, 590.0, 820.0, 920.0, 1150.0, 1300.0] {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, theme::Look::Dark);
        let mut app = App::with(&ctx, Settings::default());
        app.load(&path);
        run_frames(&mut app, &ctx, w, 900.0, 4);
        for text in ["Saved and verified (922 bytes).", "Saved and verified (922 bytes). If Steam Cloud asks which save to keep, choose the local one. Quit the game first, because it rewrites this file when it quits."] {
            app.ok(text);
            let out = run_frames(&mut app, &ctx, w, 900.0, 4);
            let found = galleys(&out, text);
            assert_eq!(found.len(), 1, "{text} at {w}");
            let (at, g) = &found[0];
            assert!(!g.elided && at.x + g.size().x <= w && at.y + g.size().y <= 900.0, "{text} at {w}: {at:?} {:?}, cut short: {}", g.size(), g.elided);
        }
    }
}

/// The badge that says names were found has no line of its own.
#[test]
fn good_news_about_the_file_takes_no_line_of_its_own() {
    crate::i18n::set(Some("en"));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rpgmv_game/www/save/file1.rpgsave");
    let mut beside = 0;
    for w in [420.0, 590.0, 820.0, 1150.0, 1500.0] {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, theme::Look::Dark);
        let mut app = App::with(&ctx, Settings::default());
        app.load(&path);
        let out = run_frames(&mut app, &ctx, w, 900.0, 4);
        for (at, _) in galleys(&out, "Names from game data") {
            beside += 1;
            let name = galleys(&out, "file1.rpgsave").iter().map(|n| n.0.y).fold(f32::INFINITY, f32::min);
            assert!((at.y - name).abs() < 12.0, "at {w} the badge is at {at:?}, the file's name at {name}");
        }
    }
    assert!(beside > 0, "a wide window shows the badge");
}

fn texts_of(s: &egui::Shape, out: &mut Vec<String>) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| texts_of(s, out)),
        egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
        _ => {}
    }
}

/// The window around the game screens (start page, toolbar, dialogs) keeps its text readable in
/// every theme, with 7:1 in the high contrast one.
#[test]
fn the_window_and_its_dialogs_have_enough_contrast() {
    use super::palette::Cmd;
    crate::i18n::set(Some("en"));
    let path = knight_save("contrast");
    let (w, h) = (1200.0, 900.0);
    let mut bad = vec![];
    for (look, least) in [(theme::Look::Dark, 4.5), (theme::Look::Light, 4.5), (theme::Look::Contrast, 7.0)] {
        let cmds = [None, Some(Cmd::Preferences), Some(Cmd::Colors), Some(Cmd::SaveManager), Some(Cmd::BackupSpace), Some(Cmd::Shortcuts), Some(Cmd::Controller), Some(Cmd::SupportedGames), Some(Cmd::About), Some(Cmd::Licences), Some(Cmd::Compare), Some(Cmd::FindSaves), Some(Cmd::Report), Some(Cmd::RequestGame), Some(Cmd::Questions), Some(Cmd::ChangesPanel)];
        for open in [false, true] {
            for cmd in cmds {
                let ctx = egui::Context::default();
                theme::install_fonts(&ctx);
                theme::apply(&ctx, look);
                let mut app = App::with(&ctx, Settings { dark: look != theme::Look::Light, high_contrast: look == theme::Look::Contrast, ..Settings::default() });
                if open {
                    app.load(&path);
                }
                run_frames(&mut app, &ctx, w, h, 4);
                if let Some(c) = cmd {
                    app.run_cmd(c, &ctx);
                }
                let out = run_frames(&mut app, &ctx, w, h, 4);
                for p in crate::layout_check::faint_text(&out, &theme::visuals(look), least) {
                    bad.push(format!("{look:?} save open={open} {cmd:?}: {p}"));
                }
                if open && cmd.is_none() {
                    // The small line at the bottom is among the texts checked above.
                    let mut texts = vec![];
                    out.shapes.iter().for_each(|s| texts_of(&s.shape, &mut texts));
                    assert!(texts.iter().any(|t| t == super::help::EDITOR_WRONG), "{look:?}: {texts:?}");
                    // Nothing to save, undo or redo yet: dimmed, but still readable.
                    let (faint, seen) = crate::layout_check::faint_disabled(&out, &theme::visuals(look), 3.0);
                    bad.extend(faint.iter().map(|p| format!("{look:?} disabled: {p}")));
                    for name in ["Save", "Undo", "Redo"] {
                        assert!(seen.iter().any(|t| t.contains(name)), "{look:?}: {name} among {seen:?}");
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} pieces of text are hard to read:\n{}", bad.len(), bad.join("\n"));
}

/// Where a screen leaves more than a third of a wide window empty, the Changes list has its
/// place under the values; on a phone or under a long screen it opens at the side, when asked.
#[test]
fn short_screens_have_the_changes_list_under_the_values() {
    crate::i18n::set(Some("en"));
    let path = knight_save("dock");
    let ctx = window();
    let mut app = App::with(&ctx, Settings::default());
    app.load(&path);
    let texts = |out: &egui::FullOutput| text_layout(out).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
    let list = |out: &egui::FullOutput| texts(out).iter().any(|t| t == "Since you opened or last saved this file.");
    let (w, h) = (1150.0, 1600.0);
    let out = run_frames(&mut app, &ctx, w, h, 4);
    assert!(app.dock.is_some() && !list(&out), "nothing to list yet");
    app.apply_edit("/playerData/geo".into(), json!(5000), 0.0);
    let out = run_frames(&mut app, &ctx, w, h, 4);
    assert!(list(&out) && app.changes_shown(), "the change is listed under the values");
    assert!(panel_rect(&ctx, "changes").is_none(), "and not at the side too");
    assert!(cut_off_text(&out).is_empty(), "{:?}", cut_off_text(&out));
    // The place stays the same from frame to frame.
    let dock = app.dock;
    run_frames(&mut app, &ctx, w, h, 5);
    assert_eq!(app.dock, dock);
    // Closed, it stays closed until it is asked for.
    app.set_changes_shown(false);
    app.apply_edit("/playerData/geo".into(), json!(5001), 0.0);
    assert!(!list(&run_frames(&mut app, &ctx, w, h, 4)));
    for (w, h) in [(1150.0, 420.0), (420.0, 1600.0)] {
        app.set_changes_shown(false);
        app.dock_closed = false;
        let out = run_frames(&mut app, &ctx, w, h, 4);
        assert!(app.dock.is_none() && !list(&out), "{w} x {h}: no room under the values");
        app.set_changes_shown(true);
        assert!(list(&run_frames(&mut app, &ctx, w, h, 4)) && panel_rect(&ctx, "changes").is_some());
    }
}
