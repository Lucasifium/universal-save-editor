//! Single Player Tarkov: the hideout, and buttons for the skills.

use super::{note_edited, panel, quick_action, GameCtx};
use crate::i18n::{tr, trf, tx};
use eframe::egui::{self, Ui};
use serde_json::Value;

const AREAS: &str = "/characters/pmc/Hideout/Areas";
/// Fifty levels of a hundred points and the elite level's own hundred.
const SKILL_MOST: f64 = 5100.0;

/// The stations by the number the profile gives them, and their highest level. The stash is left
/// out, as are the wall, the gym, the gun stands, the equipment stand and the cultist circle.
static STATIONS: [(i64, &str, i64); 20] = [
    (0, tx("Vents"), 3),
    (1, tx("Security"), 3),
    (2, tx("Lavatory"), 3),
    (4, tx("Generator"), 3),
    (5, tx("Heating"), 3),
    (6, tx("Water collector"), 3),
    (7, tx("Medstation"), 3),
    (8, tx("Nutrition unit"), 3),
    (9, tx("Rest space"), 3),
    (10, tx("Workbench"), 3),
    (11, tx("Intelligence center"), 3),
    (12, tx("Shooting range"), 1),
    (13, tx("Library"), 1),
    (14, tx("Scav case"), 1),
    (15, tx("Illumination"), 3),
    (16, tx("Hall of fame"), 3),
    (17, tx("Air filtering unit"), 1),
    (18, tx("Solar power"), 1),
    (19, tx("Booze generator"), 1),
    (20, tx("Bitcoin farm"), 3),
];

/// Where each station's level is, its name, its level and the highest there is.
fn stations(areas: &Value) -> Vec<(String, &'static str, i64, i64)> {
    let Some(areas) = areas.as_array() else { return vec![] };
    let kind = |a: &Value| a.get("type").and_then(Value::as_i64);
    // The shooting range got two more levels in the update that brought the hall of fame.
    let later = areas.iter().any(|a| kind(a) == Some(16));
    let one = |(i, a): (usize, &Value)| {
        let (id, name, most) = *STATIONS.iter().find(|s| Some(s.0) == kind(a))?;
        Some((format!("{AREAS}/{i}/level"), name, a.get("level")?.as_i64()?, if id == 12 && later { 3 } else { most }))
    };
    areas.iter().enumerate().filter_map(one).collect()
}

/// Skills below the elite level, by where their progress is.
fn unfinished(skills: &Value) -> Vec<String> {
    let low = |s: &Value| s.get("Progress").and_then(Value::as_f64).is_some_and(|p| p < SKILL_MOST);
    skills.as_array().into_iter().flatten().enumerate().filter(|(_, s)| low(s)).map(|(i, _)| format!("/characters/pmc/Skills/Common/{i}/Progress")).collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let skills = cx.get("/characters/pmc/Skills/Common").map(unfinished).unwrap_or_default();
    if quick_action(ui, tr("Max every skill"), tr("Brings every skill of your PMC to the elite level."), !skills.is_empty(), tr("There is nothing left to change.")) {
        for p in skills {
            cx.set(&p, 5100.into());
        }
    }
    let rows = cx.get(AREAS).map(stations).unwrap_or_default();
    if rows.is_empty() {
        return;
    }
    if quick_action(ui, tr("Build the whole hideout"), tr("Sets every station listed below to its highest level."), rows.iter().any(|r| r.2 < r.3), tr("There is nothing left to change.")) {
        for (p, _, _, most) in rows.iter().filter(|r| r.2 < r.3) {
            cx.set(p, (*most).into());
        }
    }
    panel(ui, tr("Hideout"), |ui| {
        super::row_columns(ui, 340.0, rows.len(), |ui, range, col| {
            egui::Grid::new(("spt_hideout", col)).num_columns(2).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
                for (p, name, now, most) in &rows[range] {
                    cx.label(ui, tr(name), p);
                    if cx.modified(p) {
                        note_edited(ui);
                    }
                    ui.horizontal(|ui| {
                        for n in 0..=*most {
                            let r = ui.selectable_label(n == *now, n.to_string());
                            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, n == *now, format!("{}, {}", tr(name), trf("Level {0}", &[&n]))));
                            if r.clicked() && n != *now {
                                cx.set(p, n.into());
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stations_know_their_highest_level() {
        let old = json!([{"type": 3, "level": 1}, {"type": 12, "level": 0}, {"type": 4, "level": 2}, {"type": 99, "level": 0}]);
        assert_eq!(stations(&old), [(format!("{AREAS}/1/level"), "Shooting range", 0, 1), (format!("{AREAS}/2/level"), "Generator", 2, 3)]);
        let new = json!([{"type": 12, "level": 0}, {"type": 16, "level": 0}]);
        assert_eq!(stations(&new)[0].3, 3);
    }

    #[test]
    fn only_skills_below_elite_are_raised() {
        assert_eq!(unfinished(&json!([{"Id": "Endurance", "Progress": 5100}, {"Id": "Strength", "Progress": 12.5}, {"Id": "Odd"}])), ["/characters/pmc/Skills/Common/1/Progress"]);
    }
}
