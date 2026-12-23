//! Screen for Death Stranding.

use super::*;

pub fn death_stranding1(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 150, 60);
    let sub = cx.int("/Save/Connected facilities").map(|n| trf("{0} facilities connected", &[&n])).unwrap_or_default();
    hero(ui, accent, "Death Stranding", &sub, |ui| {
        cx.tile(ui, "Likes received", "/Likes/Likes received", accent);
    });
    let names: Vec<String> = match cx.get("/Facilities") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if names.is_empty() {
        return;
    }
    panel(ui, "Facility material stocks", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("ds1_s").show_locked(ui, |ui| {
            egui::Grid::new("ds1_g").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Facility"));
                ui.strong(tr("Connection"));
                for m in crate::fmt::ds1::MATERIALS {
                    ui.strong(crate::i18n::tr_any(m));
                }
                ui.end_row();
                for n in &names {
                    let p = join("/Facilities", n);
                    ui.label(n); // i18n-ok: a name or value from the save, or already translated
                    cx.compact(ui, &join(&p, "Connection level"), 40.0);
                    for m in crate::fmt::ds1::MATERIALS {
                        cx.compact(ui, &join(&p, m), 72.0);
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Facilities you have found or connected, with the materials stored at each. Connection level runs 0\u{2013}5."));
    });
    ui.weak(tr("Needs the compression library that many games install (found automatically)."));
}
