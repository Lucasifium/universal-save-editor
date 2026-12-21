//! For checking that the browser version reads and writes saves exactly as the desktop one does
//! (web/parity.sh). One file in, one line out: what it opens as, whether its game screen draws,
//! and a fingerprint of what saving writes, unchanged and after one edit.

use crate::formats::{self, Content, Options};
use eframe::egui;
use serde_json::Value;
use std::path::Path;

fn fingerprint(r: Result<Vec<u8>, String>) -> String {
    match r {
        Ok(b) => {
            let h = b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3));
            format!("{}:{h:016x}", b.len())
        }
        Err(e) => format!("error {e}"),
    }
}

fn first_number(v: &Value, ptr: String) -> Option<(String, i64)> {
    match v {
        Value::Object(m) => m.iter().find_map(|(k, c)| first_number(c, crate::tree::child(&ptr, k))),
        Value::Array(a) => a.iter().enumerate().find_map(|(i, c)| first_number(c, format!("{ptr}/{i}"))),
        Value::Number(n) => n.as_i64().filter(|n| (2..100_000).contains(n)).map(|n| (ptr, n)),
        _ => None,
    }
}

/// Draws the game screen at a desktop and a phone width, clicking into it.
fn draw(game: crate::game_ui::Game, view: &Value, tree: Option<&crate::tree::TreeDoc>) -> String {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::apply(&ctx, true);
    let mut shapes = 0;
    for (w, h) in [(1280.0f32, 900.0f32), (390.0, 800.0)] {
        for frame in 0..4 {
            let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
            if frame >= 1 {
                let pos = egui::pos2(w * (0.15 + 0.2 * frame as f32), h * 0.35);
                input.events.push(egui::Event::PointerMoved(pos));
                for pressed in [true, false] {
                    input.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
                }
            }
            shapes += ctx
                .run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            let mut cx = crate::game_ui::GameCtx { root: view, baseline: view, tree, edits: vec![], archive: None, open_entry: None };
                            crate::game_ui::show(game, ui, &mut cx);
                        });
                    });
                })
                .shapes
                .len();
        }
    }
    if shapes > 0 { "drawn".into() } else { "empty".into() }
}

pub fn report(path: &Path, raw: &[u8]) -> String {
    let opts = Options::for_path(path);
    let mut d = formats::decode_with(raw, &opts);
    let pinned = opts.pinned(&d.layers);
    let layers = d.layers.iter().map(|l| l.name()).collect::<Vec<_>>().join(",");
    let kind = d.content.kind();
    let (game, drawn) = match &d.content {
        Content::Tree(t) => {
            let game = crate::game_ui::detect(&t.kind_name, &t.view);
            (game, game.map(|g| draw(g, &t.view, Some(t))))
        }
        Content::Json { value, .. } => {
            let game = crate::game_ui::detect("JSON", value);
            (game, game.map(|g| draw(g, value, None)))
        }
        _ => (None, None),
    };
    let same = fingerprint(formats::encode(&d.layers, &d.content));
    let edit = match &mut d.content {
        Content::Json { value, .. } => first_number(value, String::new()).map(|(p, n)| {
            if let Some(v) = value.pointer_mut(&p) {
                *v = Value::from(n - 1);
            }
            p
        }),
        Content::Tree(t) => first_number(&t.view, String::new()).and_then(|(p, n)| matches!(t.set(&p, Value::from(n - 1)), Ok(Some(_))).then_some(p)),
        Content::Binary(b) if !b.is_empty() => {
            let at = b.len() / 2;
            b[at] ^= 1;
            Some(format!("byte {at}"))
        }
        _ => None,
    };
    let edit = match edit {
        Some(at) => {
            let out = formats::encode(&d.layers, &d.content);
            let back = out.as_ref().ok().map(|b| {
                let check = formats::decode_with(b, &pinned);
                formats::same_layers(&check.layers, &d.layers) && formats::verified(&check.content, &d.content)
            });
            format!("{at} {} reads-back={}", fingerprint(out), back.unwrap_or(false))
        }
        None => "none".into(),
    };
    let screen = game.map_or("none".to_string(), |g| format!("{g:?}"));
    format!("screen={screen} | layers={layers} | kind={kind} | draw={} | same={same} | edit={edit}", drawn.unwrap_or_default())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn parity(name: &str, raw: &[u8]) -> String {
    std::panic::set_hook(Box::new(|info| web_sys_log(&info.to_string())));
    let path = crate::web::keep(name, raw);
    let line = report(&path, raw);
    let _ = crate::vfs::remove_file(&path);
    line
}

#[cfg(target_arch = "wasm32")]
fn web_sys_log(s: &str) {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console, js_name = error)]
        fn error(s: &str);
    }
    error(s);
}
