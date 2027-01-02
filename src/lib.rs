//! Universal Save Editor: the app, shared by the desktop executable, the Android library and the
//! browser version (`web.rs`). `run_desktop` starts the window; the readers in
//! `fmt/` decide what each save is.

// First, as its `problem!` is used all over.
#[macro_use]
mod problem;
#[cfg(test)]
mod alloc_count;
#[cfg(test)]
mod bughunt;
#[cfg(test)]
mod corpus_sweep;
#[cfg(test)]
mod decode_fuzz;
#[cfg(test)]
mod edit_fuzz;
#[cfg(test)]
mod layout_check;
#[cfg(test)]
mod mutate_fuzz;
#[cfg(test)]
mod roundtrip_fuzz;
#[cfg(test)]
mod public_text;
#[cfg(test)]
mod sample_check;
#[cfg(test)]
mod stress;
#[cfg(test)]
mod synthetic;
#[cfg(test)]
mod site;
mod app;
mod apollo;
mod backups;
mod drives;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
mod cli;
mod file_browser;
mod fmt;
mod formats;
mod gamepad;
mod games;
mod genres;
mod game_ui;
mod tree;
mod hex_view;
mod icon;
mod json_text;
mod json_view;
mod localtime;
mod memory;
mod names;
mod namefile;
mod game_match;
mod game_search;
mod number_input;
mod oodle;
#[cfg(feature = "parity")]
mod parity;
mod pickle;
mod pins;
mod hexnames;
mod packed_text;
mod par;
mod platform;
mod play_time;
mod pointers;
mod openwith;
mod presets;
mod preview;
mod progress;
#[cfg(not(target_arch = "wasm32"))]
mod playerprefs;
mod renpy_sign;
mod rpgmaker;
mod risks;
mod cloud;
mod running;
mod save_cache;
mod series;
mod settings;
mod i18n;
mod steamid;
mod own_colors;
mod theme;
mod touch;
mod update;
mod values_view;
mod vfs;
mod xbox_steam;
mod xgp;
#[cfg(target_arch = "wasm32")]
mod web;
mod widgets;

pub use platform::APP_NAME;

#[cfg(feature = "parity")]
pub use parity::report as parity_report;

/// Command-line use (`UniversalSaveEditor info <save>`, `set`, `decode`, …; see `cli.rs`).
/// Returns the exit code, or `None` when the arguments mean "open the window".
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub fn run_cli(args: &[String]) -> Option<i32> {
    cli::run(args)
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
/// Desktop entry point. `initial`: a file passed on the command line (or dropped onto the program).
pub fn run_desktop(initial: Option<std::path::PathBuf>) -> eframe::Result {
    let icon = eframe::egui::IconData { rgba: icon::rgba(64), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(platform::DISPLAY_NAME)
            .with_app_id(APP_NAME)
            // The size it had last time (a picture taken at a set height uses the standard size).
            .with_inner_size(app::window_size::initial(&settings::Settings::load()))
            .with_min_inner_size(if std::env::var_os("SAVE_EDITOR_SHOT_WIDTH").is_some() { [320.0, 400.0] } else { [700.0, 400.0] })
            .with_drag_and_drop(true)
            .with_icon(icon),
        ..Default::default()
    };
    let result = eframe::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(app::App::new(cc, initial)))));
    if let Err(e) = &result {
        report_start_failure(e);
    }
    result
}

/// The window could not open (mostly a PC without OpenGL 2.0: a virtual machine, a remote
/// desktop session or a missing graphics driver). The release build has no console, so without
/// this the program would just vanish.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn report_start_failure(e: &eframe::Error) {
    eprintln!("{e}");
    if !matches!(e, eframe::Error::OpenGL(_) | eframe::Error::Glutin(_) | eframe::Error::NoGlutinConfigs(..)) {
        return;
    }
    i18n::set(settings::Settings::load().language.as_deref());
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(platform::DISPLAY_NAME)
        .set_description(i18n::tr(
            "The editor could not start because this computer has no working OpenGL 2.0 graphics. This happens in virtual machines, in remote desktop sessions and on PCs without a graphics driver. Install the driver from the maker of your graphics card, or use the browser version at universalsaveeditor.com/app instead.",
        ))
        .show();
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(android: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    if let Some(dir) = android.internal_data_path() {
        // A crash on a phone is otherwise invisible; keep the last one next to the settings.
        let log = dir.join("last_crash.txt");
        std::panic::set_hook(Box::new(move |info| {
            let _ = std::fs::write(&log, format!("{info}\n{}", std::backtrace::Backtrace::force_capture()));
        }));
        platform::set_android_data_dir(dir);
    }
    let _ = platform::android::APP.set(android.clone());
    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |b| {
            b.with_android_app(android);
        })),
        ..Default::default()
    };
    let initial = platform::android::intent_path();
    let _ = eframe::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(app::App::new(cc, initial)))));
}
