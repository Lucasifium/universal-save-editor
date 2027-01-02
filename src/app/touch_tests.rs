//! Touch mode: sizes in the window and its dialogs, and what taps do.

use super::layout_tests::{cut_off_text, input, knight_save, panel_rect, run_frames, text_layout, window};
use super::palette::Cmd;
use super::*;
use egui::{Event, TouchPhase};

/// Touch mode for one test; the mouse sizes are back when it is dropped.
struct Touching;

impl Touching {
    fn start() -> Touching {
        crate::touch::set(true);
        Touching
    }
}

impl Drop for Touching {
    fn drop(&mut self) {
        crate::touch::set(false);
    }
}

const PHONES: [(f32, f32); 2] = [(420.0, 860.0), (360.0, 800.0)];

fn texts(out: &egui::FullOutput) -> Vec<String> {
    text_layout(out).into_iter().map(|(t, _)| t).collect()
}

/// One frame with `events`, `step` seconds after the one before.
fn frame(app: &mut App, ctx: &egui::Context, (w, h): (f32, f32), step: f64, events: Vec<Event>) -> egui::FullOutput {
    let mut raw = input(w, h);
    raw.time = Some(ctx.input(|i| i.time) + step);
    raw.events = events;
    eframe::App::raw_input_hook(app, ctx, &mut raw);
    ctx.run(raw, |ctx| {
        app.frame(ctx);
        app.fingers.end_frame(ctx);
    })
}

/// A finger put down and lifted at `at`, as the system reports it, and the frames after it.
fn tap(app: &mut App, ctx: &egui::Context, size: (f32, f32), at: egui::Pos2) -> egui::FullOutput {
    let touch = |phase| Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos: at, force: None };
    let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(app, ctx, size, 0.5, vec![touch(TouchPhase::Start), Event::PointerMoved(at), button(true)]);
    frame(app, ctx, size, 0.05, vec![touch(TouchPhase::End), button(false), Event::PointerGone]);
    let mut out = None;
    for _ in 0..40 {
        out = Some(frame(app, ctx, size, 0.02, vec![]));
    }
    out.unwrap()
}

fn middle_of(out: &egui::FullOutput, text: &str) -> egui::Pos2 {
    let all = text_layout(out);
    let (_, [l, t, r, b]) = all.iter().find(|(x, _)| x == text).unwrap_or_else(|| panic!("{text:?} is not among {:?}", all.iter().map(|(t, _)| t).collect::<Vec<_>>()));
    egui::pos2((l + r) as f32 / 2.0, (t + b) as f32 / 2.0)
}

/// Targets too small for a finger, and text cut off at the side. Under the Changes panel nothing is
/// left of the middle, and the line of tabs slides.
fn problems(ctx: &egui::Context, out: &egui::FullOutput) -> Vec<String> {
    let tabs: Vec<String> = crate::game_ui::sections(ctx).iter().map(|s| format!("{:?} spans", s.title.chars().take(50).collect::<String>())).collect();
    // A text box cuts off the hint in it.
    let boxes: Vec<String> = crate::layout_check::text_boxes(out).iter().map(|r| format!("clipped to {:.0}..{:.0}", r.left() - 1.0, r.right() + 1.0)).collect();
    let cut = cut_off_text(out).into_iter().filter(|p| !p.ends_with("clipped to 0..0") && !boxes.iter().any(|b| p.ends_with(b)) && !tabs.iter().any(|t| p.starts_with(t)));
    crate::layout_check::small_targets(ctx, out).into_iter().chain(cut).collect()
}

/// The start page, the toolbar, every tab kind and the dialogs, drawn for a finger on two phones:
/// everything to tap is big enough, and no text is cut off.
#[test]
fn the_window_and_its_dialogs_fit_a_finger_in_every_language() {
    // The dialogs list the backups there are, so no other test may be making some.
    let _backups = crate::backups::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _touch = Touching::start();
    let path = knight_save("fingers");
    let mut bad = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
        crate::i18n::set(Some(lang));
        // A tablet as well, in the shortest and one of the longest languages.
        let tablet = [(800.0, 1100.0)].into_iter().filter(|_| matches!(lang, "en" | "de"));
        for (w, h) in PHONES.into_iter().chain(tablet) {
            let cmds = [None, Some(Cmd::Preferences), Some(Cmd::SaveManager), Some(Cmd::BackupSpace), Some(Cmd::Shortcuts), Some(Cmd::SupportedGames), Some(Cmd::About), Some(Cmd::Compare), Some(Cmd::FindSaves), Some(Cmd::ChangesPanel)];
            for open in [false, true] {
                for cmd in cmds {
                    let ctx = window();
                    ctx.enable_accesskit();
                    let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
                    if open {
                        app.load(&path);
                        app.apply_edit("/playerData/geo".into(), json!(5000), 0.0);
                    }
                    run_frames(&mut app, &ctx, w, h, 4);
                    if let Some(c) = cmd {
                        app.run_cmd(c, &ctx);
                    }
                    let out = run_frames(&mut app, &ctx, w, h, 4);
                    for p in problems(&ctx, &out) {
                        bad.push(format!("{lang} at {w}, save open={open} {cmd:?}: {p}"));
                    }
                }
            }
            for tab in [Tab::Values, Tab::Tree] {
                let ctx = window();
                ctx.enable_accesskit();
                let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
                app.load(&path);
                app.tab = tab;
                app.apply_edit("/playerData/geo".into(), json!(5000), 0.0);
                let out = run_frames(&mut app, &ctx, w, h, 5);
                for p in problems(&ctx, &out) {
                    bad.push(format!("{lang} at {w}, tab {}: {p}", if app.tab == Tab::Tree { "Tree" } else { "Values" }));
                }
            }
            let ctx = window();
            ctx.enable_accesskit();
            let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
            app.load(&path);
            app.apply_edit("/playerData/geo".into(), json!(5000), 0.0);
            run_frames(&mut app, &ctx, w, h, 4);
            app.save_clicked();
            let out = run_frames(&mut app, &ctx, w, h, 5);
            assert!(app.save_review.is_some(), "the save dialog is open");
            for p in problems(&ctx, &out) {
                bad.push(format!("{lang} at {w}, save dialog: {p}"));
            }
        }
    }
    crate::i18n::set(Some("en"));
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.iter().take(400).cloned().collect::<Vec<_>>().join("\n"));
}

/// The list of backups has as many as a player may have, and is over the size limit.
#[test]
fn the_backup_space_window_fits_a_phone() {
    use crate::backups::space::{Kind, Survey, Use};
    use crate::backups::Version;
    // The space the backups may take is one setting for the whole program.
    let _backups = crate::backups::tests::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _touch = Touching::start();
    let version = |i: u64| Version { path: format!("{i}.sebak").into(), name: (i < 12).then(|| "before the boss".into()), when: 1_700_000_000 + i, size: 30 << 20 };
    let mut bad = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
        crate::i18n::set(Some(lang));
        for (w, h) in PHONES {
            let ctx = window();
            ctx.enable_accesskit();
            let mut app = App::with(&ctx, Settings { update_question_answered: true, backup_cap_gb: 1, ..Settings::default() });
            app.run_cmd(Cmd::BackupSpace, &ctx);
            let one = |name: &str, kind| Use { dir: "backups".into(), name: name.into(), beside: None, kind, versions: (0..160).map(version).collect(), bytes: 4800 << 20 };
            app.backup_tools.survey = Some(Survey { saves: vec![one("user1.json", Kind::File), one("My long profile name (2)", Kind::Folder)], bytes: 9600 << 20, files: 320 });
            let out = run_frames(&mut app, &ctx, w, h, 5);
            assert!(texts(&out).iter().any(|t| t.contains("148")), "{lang}: the backups are listed");
            bad.extend(problems(&ctx, &out).into_iter().map(|p| format!("{lang} at {w}: {p}")));
        }
    }
    crate::i18n::set(Some("en"));
    crate::backups::space::set_cap(0);
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}

/// The file window of the Android app, and a window title that stays clear of the line under it.
#[test]
fn the_file_window_fits_a_finger() {
    use crate::file_browser::{FileBrowser, Mode};
    let _touch = Touching::start();
    let dir = std::env::temp_dir().join(format!("use_touch_files_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Saves")).unwrap();
    std::fs::write(dir.join("slot1.sav"), b"abc").unwrap();
    let mut bad = vec![];
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
        crate::i18n::set(Some(lang));
        for (w, h) in PHONES {
            for mode in [Mode::OpenFile, Mode::Folder, Mode::SaveFile] {
                let ctx = window();
                ctx.enable_accesskit();
                crate::touch::fit_spacing(&ctx);
                let mut files = FileBrowser::new(mode, tr("Open a save file"), Some(dir.clone()), Some("slot1.sav".into()));
                let mut out = None;
                for i in 0..5 {
                    let mut raw = input(w, h);
                    raw.time = Some(i as f64 * 0.3);
                    out = Some(ctx.run(raw, |ctx| {
                        files.show(ctx, 0.0);
                    }));
                }
                bad.extend(problems(&ctx, &out.unwrap()).into_iter().map(|p| format!("{lang} at {w}: {p}")));
            }
            let ctx = window();
            crate::touch::fit_spacing(&ctx);
            let _ = ctx.run(input(w, h), |_| {});
            let egui::WidgetText::Galley(title) = super::modal::fitted_title(&ctx, tr("Preferences")) else { panic!("{lang}: a title laid out") };
            assert_eq!(title.rows[0].height(), 48.0, "{lang}: the title's bar is as tall as its cross");
        }
    }
    crate::i18n::set(Some("en"));
    let _ = std::fs::remove_dir_all(&dir);
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}

/// The tabs of a screen are one line on a phone with the find box behind a button, so the values
/// start in the top third.
#[test]
fn values_start_in_the_top_third_of_a_phone() {
    let _touch = Touching::start();
    let path = knight_save("third");
    for lang in crate::i18n::LANGS.iter().map(|l| l.code) {
        crate::i18n::set(Some(lang));
        for (w, h) in PHONES {
            let ctx = window();
            let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
            app.load(&path);
            let out = run_frames(&mut app, &ctx, w, h, 5);
            assert!(panel_rect(&ctx, "file_tabs").is_none(), "{lang}: the line of files is out for one file");
            let (_, [_, top, _, _]) = text_layout(&out).into_iter().find(|(t, _)| t == tr("Geo")).expect("the tile of the geo");
            assert!((top as f32) < h / 3.0, "{lang} at {w}x{h}: the first value starts at {top}: {:?}", text_layout(&out).into_iter().map(|(t, [_, y, _, _])| (y, t)).filter(|(y, _)| *y <= top).collect::<Vec<_>>());
        }
    }
    crate::i18n::set(Some("en"));
}

#[test]
fn a_tap_unfolds_the_find_box_and_switches_tabs() {
    crate::i18n::set(Some("en"));
    let _touch = Touching::start();
    let size = PHONES[0];
    let path = knight_save("unfold");
    let ctx = window();
    let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
    app.load(&path);
    let out = run_frames(&mut app, &ctx, size.0, size.1, 5);
    let hint = tr("Find\u{2026}");
    assert!(!texts(&out).iter().any(|t| t == hint), "the find box is folded at first");
    let out = tap(&mut app, &ctx, size, middle_of(&out, icon::SEARCH));
    assert!(app.game_find_open && texts(&out).iter().any(|t| t == hint), "a tap unfolds it");
    let out = tap(&mut app, &ctx, size, middle_of(&out, icon::SEARCH));
    assert!(!app.game_find_open && !texts(&out).iter().any(|t| t == hint), "and another folds it");
    let second = crate::game_ui::sections(&ctx)[1].title.clone();
    tap(&mut app, &ctx, size, middle_of(&out, &second));
    assert_eq!(app.game_section, second);
}

/// A tap on the name of a value shows what pointing shows with a mouse; the next one elsewhere
/// puts it away. A tap on a button shows nothing but does what the button does.
#[test]
fn a_tap_on_a_name_shows_its_hint() {
    crate::i18n::set(Some("en"));
    let _touch = Touching::start();
    let size = PHONES[0];
    let path = knight_save("hints");
    let ctx = window();
    let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
    app.load(&path);
    app.tab = Tab::Values;
    let out = run_frames(&mut app, &ctx, size.0, size.1, 5);
    let names: Vec<String> = texts(&out);
    let name = names.iter().find(|t| t.ends_with("Geo")).unwrap_or_else(|| panic!("{names:?}")).clone();
    let path_line = "path: /playerData/geo";
    assert!(!names.iter().any(|t| t == path_line));
    let out = tap(&mut app, &ctx, size, middle_of(&out, &name));
    assert!(texts(&out).iter().any(|t| t == path_line), "the hint is not among {:?}", texts(&out));
    // It stays to be read.
    let out = (0..100).map(|_| frame(&mut app, &ctx, size, 0.1, vec![])).last().unwrap();
    assert!(texts(&out).iter().any(|t| t == path_line));
    let out = tap(&mut app, &ctx, size, egui::pos2(200.0, size.1 - 4.0));
    assert!(!texts(&out).iter().any(|t| t == path_line), "a tap elsewhere puts it away");
}

#[test]
fn a_touch_turns_touch_mode_on_and_the_mouse_turns_it_off() {
    crate::i18n::set(Some("en"));
    let _touch = Touching::start();
    crate::touch::set(false);
    let size = (1100.0, 800.0);
    let ctx = window();
    let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
    frame(&mut app, &ctx, size, 0.5, vec![]);
    assert_eq!(ctx.style().spacing.interact_size.y, 28.0);
    let at = egui::pos2(900.0, 700.0);
    let touch = |phase| Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos: at, force: None };
    frame(&mut app, &ctx, size, 0.5, vec![touch(TouchPhase::Start), Event::PointerMoved(at)]);
    assert!(!crate::touch::on(), "nothing moves away under the finger");
    frame(&mut app, &ctx, size, 0.1, vec![touch(TouchPhase::End), Event::PointerGone]);
    assert_eq!(ctx.style().spacing.interact_size.y, 48.0);
    frame(&mut app, &ctx, size, 0.1, vec![Event::PointerMoved(at)]);
    assert!(crate::touch::on(), "the copy of the touch some systems send is no mouse");
    frame(&mut app, &ctx, size, 2.0, vec![Event::PointerMoved(at)]);
    assert_eq!((crate::touch::on(), ctx.style().spacing.interact_size.y), (false, 28.0));
}

/// The cross of a window is small, its whole corner is not.
#[test]
fn a_tap_near_the_cross_closes_a_window() {
    crate::i18n::set(Some("en"));
    let _touch = Touching::start();
    let size = PHONES[0];
    let ctx = window();
    let mut app = App::with(&ctx, Settings { update_question_answered: true, ..Settings::default() });
    app.prefs_open = true;
    run_frames(&mut app, &ctx, size.0, size.1, 4);
    let rect = ctx.memory(|m| m.area_rect(egui::Id::new("Preferences"))).expect("the window");
    tap(&mut app, &ctx, size, rect.right_top() + egui::vec2(-43.0, 43.0));
    assert!(!app.prefs_open);
}
