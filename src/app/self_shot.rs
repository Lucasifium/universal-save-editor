//! Testing aid: the window saving a picture of itself.

use super::*;

/// Testing aid: the tab the next picture is of.
#[cfg(not(target_os = "android"))]
pub(super) static SHOT_TAB: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Testing aid: how many tabs the open game screen has.
#[cfg(not(target_os = "android"))]
pub(super) static SHOT_TABS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

/// Testing aid: with SAVE_EDITOR_SHOT=<file.png> set, the window saves a picture of
/// itself a few seconds after starting and then closes (SAVE_EDITOR_SHOT_AFTER = seconds,
/// default 4). Works where screen capture doesn't (e.g. while the display is off).
/// With SAVE_EDITOR_SHOT_ALL set, it goes through every tab of the game screen first and
/// writes file.0.png, file.1.png and so on.
#[cfg(not(target_os = "android"))]
pub(super) fn self_shot(ctx: &egui::Context, loading: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ASKED: AtomicBool = AtomicBool::new(false);
    let Some(out) = std::env::var_os("SAVE_EDITOR_SHOT") else { return };
    let next = egui::Id::new("self_shot_next");
    let ctx_time = ctx.input(|i| i.time);
    for e in ctx.input(|i| i.raw.events.clone()) {
        if let egui::Event::Screenshot { image, .. } = e {
            let n = SHOT_TAB.load(Ordering::SeqCst);
            if std::env::var_os("SAVE_EDITOR_SHOT_ALL").is_none() {
                let _ = std::fs::write(&out, png(&image));
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                continue;
            }
            let _ = std::fs::write(Path::new(&out).with_extension(format!("{n}.png")), png(&image)); // i18n-ok: a file name
            if n + 1 < SHOT_TABS.load(Ordering::SeqCst) {
                SHOT_TAB.store(n + 1, Ordering::SeqCst);
                ctx.data_mut(|d| d.insert_temp(next, ctx_time + 1.5));
                ASKED.store(false, Ordering::SeqCst);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
    let after: f64 = std::env::var("SAVE_EDITOR_SHOT_AFTER").ok().and_then(|s| s.parse().ok()).unwrap_or(4.0);
    if loading {
        // A save still being opened is not ready for its picture.
        ctx.data_mut(|d| d.insert_temp(next, ctx_time + 1.0));
    }
    let after = ctx.data(|d| d.get_temp::<f64>(next)).unwrap_or(after);
    if ctx_time > after && !ASKED.swap(true, Ordering::SeqCst) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(200));
}

/// A plain RGBA PNG.
#[cfg(not(target_os = "android"))]
pub(super) fn png(img: &egui::ColorImage) -> Vec<u8> {
    use std::io::Write;
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(data);
        out.extend(kind);
        out.extend(data);
        out.extend(crc.sum().to_be_bytes());
    }
    let [w, h] = img.size;
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for row in img.pixels.chunks(w) {
        raw.push(0);
        for p in row {
            raw.extend(p.to_srgba_unmultiplied());
        }
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let _ = z.write_all(&raw);
    let idat = z.finish().unwrap_or_default();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}
