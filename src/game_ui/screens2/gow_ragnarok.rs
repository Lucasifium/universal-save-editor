//! Screen for God of War Ragnarök.

use super::*;

pub fn gow_ragnarok(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 120, 190);
    let title = cx.text("/Save/Title").unwrap_or_default();
    let mode = cx.text("/Save/Mode").unwrap_or_default();
    hero(ui, accent, "God of War Ragnar\u{00F6}k", &format!("{title}  \u{00B7}  {mode}"), |ui| {
        cx.tile(ui, "Hacksilver", "/Currency/Hacksilver", accent);
        cx.tile(ui, "Health", "/Kratos/Health", accent);
        cx.tile(ui, "Rage", "/Kratos/Rage", accent);
    });
    for (group, id, note) in [
        ("Experience", "gowr_xp", ""),
        ("Currency", "gowr_cur", ""),
        ("Yggdrasil's Dew", "gowr_dew", tr("Each dew adds to one of Kratos's stats.")),
        ("Resources", "gowr_res", tr("Resources this save hasn't found yet aren't listed.")),
    ] {
        let p = join("", group);
        let rows: Vec<(String, String)> = keys(cx, &p).into_iter().map(|k| (k.clone(), join(&p, &k))).collect();
        if rows.is_empty() {
            continue;
        }
        panel(ui, group, |ui| {
            value_rows(ui, cx, id, &rows);
            if !note.is_empty() {
                ui.weak(note); // i18n-ok: a name or value from the save, or already translated
            }
        });
    }
    let cats = keys(cx, "/Equipment");
    if cats.is_empty() {
        if mode == "Valhalla" {
            ui.weak(tr("Equipment levels are edited in campaign saves."));
        }
        return;
    }
    panel(ui, "Equipment levels", |ui| {
        for c in &cats {
            let p = join("/Equipment", c);
            let rows: Vec<(String, String)> = keys(cx, &p).into_iter().map(|k| (k.clone(), join(&p, &k))).collect();
            egui::CollapsingHeader::new(format!("{c} ({})", rows.len())).id_salt(("gowr_eq", c)).show(ui, |ui| {
                value_rows(ui, cx, &format!("gowr_eq_{c}"), &rows);
            });
        }
        ui.weak(tr("Each piece keeps its place, its links and what it's equipped to; only its level changes. Levels another piece of yours already has aren't offered."));
    });
    gow_add_panel(
        ui,
        cx,
        "",
        "gowr_add",
        tr("Pieces you don't have yet, at the level you pick, for each type you already own a piece of (that piece's record is the model; it stays as it is). Added when you save, up to 32 at a time. Keep a copy of the save until you've loaded it in the game."),
    );
}
