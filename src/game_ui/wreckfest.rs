//! Wreckfest's garage: a paint for each car, or one for all of them.

use super::{panel, GameCtx};
use crate::i18n::{tr, tx};
use eframe::egui::{self, ecolor::Hsva, Color32, Ui};
use serde_json::Value;

/// Hue in degrees, saturation and brightness from 0 to 1, as the game keeps them.
type Paint = [f64; 3];

static PAINTS: [(&str, Paint); 15] = [
    (tx("Red"), [0.0, 1.0, 0.9]),
    (tx("Orange"), [30.0, 1.0, 0.9]),
    (tx("Yellow"), [60.0, 1.0, 0.9]),
    (tx("Lime"), [90.0, 1.0, 0.9]),
    (tx("Green"), [120.0, 1.0, 0.9]),
    (tx("Teal"), [170.0, 1.0, 0.9]),
    (tx("Sky blue"), [200.0, 1.0, 0.9]),
    (tx("Blue"), [240.0, 1.0, 0.9]),
    (tx("Purple"), [270.0, 1.0, 0.9]),
    (tx("Magenta"), [300.0, 1.0, 0.9]),
    (tx("Pink"), [330.0, 0.55, 1.0]),
    (tx("Brown"), [25.0, 0.75, 0.45]),
    (tx("White"), [0.0, 0.0, 1.0]),
    (tx("Gray"), [0.0, 0.0, 0.5]),
    (tx("Black"), [0.0, 0.0, 0.0]),
];

static PAINTED: &str = "Painted";
static PARTS: [&str; 3] = ["Hue", "Saturation", "Brightness"];

fn esc(k: &str) -> String {
    k.replace('~', "~0").replace('/', "~1")
}

fn paint_of(car: &Value, slot: usize) -> Option<Paint> {
    let at = car.get(format!("Color {slot}"))?;
    Some([at.get(PARTS[0])?.as_f64()?, at.get(PARTS[1])?.as_f64()?, at.get(PARTS[2])?.as_f64()?])
}

fn same(a: Paint, b: Paint) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.002)
}

fn swatch(p: Paint) -> Color32 {
    Hsva::new((p[0] / 360.0) as f32, p[1] as f32, p[2] as f32, 1.0).into()
}

/// A drop-down of paints, each with a patch of its color; the one picked. `Some(None)` is the
/// factory paint.
fn pick(ui: &mut Ui, id: impl std::hash::Hash, shown: &str, now: Option<Paint>, factory: bool) -> Option<Option<Paint>> {
    let mut hit = None;
    let patch = |ui: &mut Ui, p: Option<Paint>| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        if let Some(p) = p {
            ui.painter().rect_filled(r, 0.0, swatch(p));
        }
        ui.painter().rect_stroke(r, 0.0, ui.visuals().widgets.noninteractive.bg_stroke);
    };
    ui.horizontal(|ui| {
        patch(ui, now);
        egui::ComboBox::from_id_salt(id).width(170.0).selected_text(shown).show_ui(ui, |ui| {
            if factory && ui.selectable_label(false, tr("Factory paint")).clicked() {
                hit = Some(None);
            }
            for (name, p) in &PAINTS {
                ui.horizontal(|ui| {
                    patch(ui, Some(*p));
                    if ui.selectable_label(now.is_some_and(|n| same(n, *p)), tr(name)).clicked() {
                        hit = Some(Some(*p));
                    }
                });
            }
        });
    });
    hit
}

fn repaint(cx: &mut GameCtx, car: &str, slot: usize, to: Option<Paint>) {
    let base = format!("/Cars/{}", esc(car));
    for (k, v) in PARTS.iter().zip(to.unwrap_or_default()) {
        cx.set(&format!("{base}/Color {slot}/{k}"), v.into());
    }
    if slot == 1 {
        cx.set(&format!("{base}/{PAINTED}"), to.is_some().into());
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(cars) = cx.get("/Cars").and_then(Value::as_object) else { return };
    // Name, painted by the player, its paints, and whether any of that was changed here.
    let rows: Vec<(String, bool, Vec<(usize, Paint)>, bool)> = cars
        .iter()
        .map(|(n, c)| {
            let was = cx.baseline.get("Cars").and_then(|b| b.get(n));
            (n.clone(), c.get(PAINTED).and_then(Value::as_bool).unwrap_or(false), (1..=4)
                    .filter_map(|s| Some((s, paint_of(c, s)?)))
                    // The last three belong to the pattern a paint job adds, and are left out without one.
                    .filter(|(s, p)| *s == 1 || [Some(*p), was.and_then(|w| paint_of(w, *s))].into_iter().flatten().any(|p| !same(p, [0.0; 3])))
                    .collect(), was != Some(c))
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    let mut change: Vec<(String, usize, Option<Paint>)> = vec![];
    panel(ui, tr("Paint"), |ui| {
        ui.horizontal(|ui| {
            ui.label(tr("Paint every car"));
            if let Some(to) = pick(ui, "wf_all", tr("Choose a color"), None, true) {
                change.extend(rows.iter().map(|r| (r.0.clone(), 1, to)));
            }
        });
        ui.add_space(6.0);
        super::row_columns(ui, 420.0, rows.len(), |ui, range, col| {
            egui::Grid::new(("wf_cars", col)).num_columns(2).spacing([14.0, 5.0]).striped(true).show(ui, |ui| {
                for (car, painted, paints, changed) in &rows[range] {
                    let mut name = egui::RichText::new(car);
                    if *changed {
                        super::note_edited(ui);
                        name = name.color(crate::theme::fg(ui, crate::theme::MODIFIED));
                    }
                    ui.label(name); // i18n-ok: a name from the save
                    ui.vertical(|ui| {
                        for (slot, p) in paints {
                            let set = *slot > 1 || *painted || !same(*p, [0.0; 3]);
                            let shown = if !set { tr("Factory paint") } else { PAINTS.iter().find(|n| same(n.1, *p)).map_or(tr("Own color"), |n| tr(n.0)) };
                            if let Some(to) = pick(ui, ("wf", car, slot), shown, set.then_some(*p), *slot == 1) {
                                change.push((car.clone(), *slot, to));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
    });
    for (car, slot, to) in change {
        repaint(cx, &car, slot, to);
    }
}
