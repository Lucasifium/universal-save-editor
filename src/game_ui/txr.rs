//! Tokyo Xtreme Racer (2025): the cars in the garage, their engines and tuning.

use super::{grid_head, panel, quick_action, GameCtx};
use crate::fmt::txr_names::{cars, level_number, level_text, CARS, ENGINES, PARTS};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::Value;

/// One car: its place in the save and its name.
struct Car {
    at: String,
    name: String,
}

fn garage(cx: &GameCtx) -> Vec<Car> {
    let ids = cx.get(CARS).and_then(Value::as_object).into_iter().flat_map(|m| m.keys());
    ids.map(|id| {
        let at = format!("{CARS}/{}", pointer_escape(id));
        let code = cx.text(&format!("{at}/CarNameId")).unwrap_or_default();
        Car { name: car_name(&code).to_string(), at }
    })
    .collect()
}

fn car_name(code: &str) -> &str {
    cars().find(|c| c[0] == code).map_or(code, |c| c[1])
}

/// Puts another car in this one's place. A car with its own engine gets the new car's own engine.
fn put_car(cx: &mut GameCtx, at: &str, code: &str) {
    cx.set(&format!("{at}/CarNameId"), code.into());
    if !cx.flag(&format!("{at}/IsReplacedEngine")) {
        cx.set(&format!("{at}/EngineNameId"), code.into());
    }
}

/// `None` is the car's own engine, which the save names after the car.
fn put_engine(cx: &mut GameCtx, at: &str, engine: Option<&str>) {
    let own = cx.text(&format!("{at}/CarNameId")).unwrap_or_default();
    cx.set(&format!("{at}/EngineNameId"), engine.unwrap_or(&own).into());
    cx.set(&format!("{at}/IsReplacedEngine"), engine.is_some().into());
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let garage = garage(cx);
    if garage.is_empty() {
        return;
    }
    panel(ui, &format!("{} ({})", tr("Garage"), garage.len()), |ui| cars_table(ui, cx, &garage));
    panel(ui, tr("Car tuning"), |ui| tuning_table(ui, cx, &garage));
}

fn cars_table(ui: &mut Ui, cx: &mut GameCtx, garage: &[Car]) {
    let sold: Vec<[&str; 4]> = cars().filter(|c| c[3] == "shop").collect();
    let names: Vec<String> = sold.iter().map(|c| c[1].to_string()).collect();
    egui::ScrollArea::both().show_list(ui, "txr_cars", 520.0, |ui| {
        egui::Grid::new("txr_cars_grid").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
            for head in [tr("Car"), tr("Engine"), tr("Distance driven (km)")] {
                grid_head(ui, head);
            }
            ui.end_row();
            for car in garage {
                let at = &car.at;
                if let Some(to) = choice_editor_named(ui, &format!("{at}/car"), &car.name, &names, 260.0, tr("Car")) {
                    if let Some(c) = sold.iter().find(|c| Some(c[1]) == to.as_str()) {
                        put_car(cx, at, c[0]);
                    }
                }
                let code = cx.text(&format!("{at}/CarNameId")).unwrap_or_default();
                let own = match cars().find(|c| c[0] == code) {
                    Some(c) if !c[2].is_empty() => format!("{} ({})", tr("Own engine"), c[2]),
                    _ => tr("Own engine").to_string(),
                };
                let engine = cx.text(&format!("{at}/EngineNameId")).unwrap_or_default();
                let now = match ENGINES.iter().find(|e| e.0 == engine) {
                    _ if !cx.flag(&format!("{at}/IsReplacedEngine")) => &own,
                    Some(e) => e.1,
                    None => &engine,
                };
                let engines: Vec<String> = std::iter::once(own.clone()).chain(ENGINES.iter().map(|e| e.1.to_string())).collect();
                if let Some(to) = choice_editor_named(ui, &format!("{at}/engine"), now, &engines, 200.0, tr("Engine")) {
                    put_engine(cx, at, ENGINES.iter().find(|e| Some(e.1) == to.as_str()).map(|e| e.0));
                }
                cx.editor_named(ui, &format!("{at}/Mileages"), 100.0, tr("Distance driven (km)"));
                ui.end_row();
            }
        });
    });
}

fn level_at(cx: &GameCtx, at: &str, part: &str) -> Option<(String, i64)> {
    let path = format!("{at}/TuneInfos/EVehicleTuneKind::{part}/EquipLevel");
    let now = level_number(&cx.text(&path)?)?;
    Some((path, now))
}

fn tuning_table(ui: &mut Ui, cx: &mut GameCtx, garage: &[Car]) {
    let low: Vec<(String, i64)> = garage
        .iter()
        .flat_map(|c| PARTS.iter().map(move |p| (c, p)))
        .filter_map(|(c, p)| level_at(cx, &c.at, p.0).filter(|(_, now)| *now < p.2).map(|(path, _)| (path, p.2)))
        .collect();
    let tip = tr("Raises every part of every car to the best level the shop sells.");
    if quick_action(ui, tr("Max tuning"), tip, !low.is_empty(), tr("Every car already has the best parts.")) {
        for (path, best) in low {
            cx.set(&path, level_text(best).into());
        }
    }
    egui::ScrollArea::both().show_list(ui, "txr_tuning", 520.0, |ui| {
        egui::Grid::new("txr_tuning_grid").num_columns(PARTS.len() + 1).spacing([12.0, 6.0]).show(ui, |ui| {
            grid_head(ui, tr("Car"));
            for (_, title, best) in PARTS {
                let head = format!("{} / {best}", tr(title));
                ui.add(egui::Label::new(egui::RichText::new(head).strong()).extend());
            }
            ui.end_row();
            for car in garage {
                ui.label(&car.name);
                for (part, title, best) in PARTS {
                    let Some((path, was)) = level_at(cx, &car.at, part) else {
                        ui.label("");
                        continue;
                    };
                    let mut now = was;
                    let most = (*best).max(was);
                    let size = [48.0, ui.spacing().interact_size.y];
                    let value = crate::number_input::drag_value(&mut now).range(0..=most).speed(0.05);
                    let r = ui.push_id(&path, |ui| crate::number_input::drag_sized(ui, size, value)).inner;
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{} · {}", car.name, tr(title))));
                    if now != was && !super::only_left(&r, was as f64, now as f64, most as f64, 0) {
                        cx.set(&path, level_text(now).into());
                    }
                }
                ui.end_row();
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_and_names_read() {
        assert_eq!(level_number("EVehicleTuneLevel::Normal"), Some(0));
        assert_eq!(level_number(&level_text(9)), Some(9));
        assert_eq!(level_number("Level3"), None);
        assert_eq!(car_name("ZC33S"), "SWIFT Sport (ZC33S) 22");
        assert_eq!(car_name("Nope"), "Nope");
        assert!(cars().count() > 170 && cars().all(|c| ["shop", "dlc", "none"].contains(&c[3])));
    }
}
