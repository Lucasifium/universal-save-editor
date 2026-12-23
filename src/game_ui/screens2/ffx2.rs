//! Screen for Final Fantasy X-2.

use super::*;

/// The AP rows of one ability list, with a button that fills them all.
pub(super) fn ap_rows(ui: &mut Ui, cx: &mut GameCtx, id: &str, all: &str) {
    // The most a row accepts is what the ability costs.
    let costs: Vec<(String, String, i64)> = keys(cx, all)
        .into_iter()
        .map(|k| {
            let p = join(all, &k);
            let cost = cx.tree.and_then(|t| t.range(&p)).and_then(|(_, hi)| hi.as_f64()).unwrap_or(0.0) as i64;
            (k, p, cost)
        })
        .collect();
    let left: Vec<&(String, String, i64)> = costs.iter().filter(|(_, p, cost)| cx.int(p).is_some_and(|v| v < *cost)).collect();
    if !left.is_empty() && crate::game_ui::quick_button(ui, tr("Learn all abilities"), "") {
        for (_, p, cost) in left {
            cx.set(p, Value::from(*cost));
        }
    }
    let rows: Vec<(String, String)> = costs.into_iter().map(|(k, p, _)| (k, p)).collect();
    value_rows(ui, cx, id, &rows);
    ui.weak(tr("AP earned toward each ability. It is learned once the number is full."));
}

pub fn ffx2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(220, 80, 140);
    hero(ui, accent, "Final Fantasy X-2", "Gullwings", |ui| {
        cx.tile(ui, "Gil", "/Gullwings/Gil", accent);
    });
    const COLS: [&str; 14] = ["Level", "Experience", "HP", "Max HP", "MP", "Max MP", "Strength", "Defense", "Magic", "Magic defense", "Agility", "Accuracy", "Evasion", "Luck"];
    // Saves of the American PlayStation 2 release keep no level.
    let cols: Vec<&str> = COLS.into_iter().filter(|k| cx.get(&format!("/Party/Yuna/{k}")).is_some()).collect();
    panel(ui, "Party", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ffx2_scroll").show_locked(ui, |ui| {
            egui::Grid::new("ffx2_party").num_columns(cols.len() + 1).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                for h in &cols {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for m in ["Yuna", "Rikku", "Paine"] {
                    let p = join("/Party", m);
                    ui.label(m); // i18n-ok: a name or value from the save, or already translated
                    for &k in &cols {
                        cx.compact(ui, &join(&p, k), if k == "Experience" { 80.0 } else { 52.0 });
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Stats are the base values before the dressphere and accessories."));
    });
    panel(ui, tr("Abilities"), |ui| {
        let members: Vec<String> = ["Yuna", "Rikku", "Paine"].map(String::from).to_vec();
        let base = join("/Abilities", &members[crate::game_ui::name_tabs(ui, "ffx2_ap_who", &members)]);
        let dresses = keys(cx, &base);
        if dresses.is_empty() {
            return;
        }
        let all = join(&base, &dresses[crate::game_ui::name_tabs(ui, "ffx2_ap_dress", &dresses)]);
        ap_rows(ui, cx, "ffx2_ap", &all);
    });
    for (group, title, id, hint) in [("/Items", tr("Items"), "ffx2_items", tr("e.g. potion")), ("/Accessories", tr("Accessories"), "ffx2_accessories", tr("e.g. ribbon"))] {
        let rows: Vec<(String, String)> = keys(cx, group).into_iter().map(|k| (k.clone(), join(group, &k))).collect();
        if rows.is_empty() {
            continue;
        }
        panel(ui, title, |ui| {
            let q = filter_box(ui, id, hint);
            let shown: Vec<(String, String)> = rows.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, id, 320.0, |ui| value_rows(ui, cx, id, &shown));
            ui.weak(tr("Only what you already have is listed, up to 99 of each."));
        });
    }
    let dresspheres: Vec<(String, String)> = keys(cx, "/Dresspheres").into_iter().map(|k| (k.clone(), join("/Dresspheres", &k))).collect();
    if !dresspheres.is_empty() {
        panel(ui, tr("Dresspheres"), |ui| {
            value_rows(ui, cx, "ffx2_dresspheres", &dresspheres);
            ui.weak(tr("How many of each dressphere you hold. At 0 you don't have it."));
        });
    }
    let grids = keys(cx, "/Garment grids");
    if !grids.is_empty() {
        panel(ui, tr("Garment grids"), |ui| {
            let q = filter_box(ui, "ffx2_grids", tr("e.g. First Steps"));
            ui.horizontal_wrapped(|ui| {
                for k in grids.iter().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)) {
                    cx.chip(ui, k, &join("/Garment grids", k), accent);
                }
            });
            ui.weak(tr("A garment grid that is switched on is yours. Leave on any that someone is wearing."));
        });
    }
}
