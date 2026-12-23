//! Screen for Dying Light 2.

use super::*;

pub fn dying_light2(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 120, 40);
    let difficulty = cx.text("/State/#5/Current").unwrap_or_default();
    hero(ui, accent, "Dying Light 2", &if difficulty.is_empty() { String::new() } else { trf("{0} difficulty", &[&difficulty]) }, |ui| {
        cx.tile(ui, "Money", "/Group/Main/Cash", accent);
        cx.tile(ui, "Health", "/HealthState/#1/Health", accent);
    });
    let buckets: Vec<String> = match cx.get("/Bucket") {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    if !buckets.is_empty() {
        panel(ui, "Progression", |ui| {
            egui::Grid::new("dl2_prog").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.label("");
                ui.strong(tr("Level"));
                ui.strong(tr("Points"));
                ui.end_row();
                for b in &buckets {
                    let p = join("/Bucket", b);
                    ui.label(words(b));
                    cx.cell(ui, &join(&p, "Level"), 70.0);
                    cx.cell(ui, &join(&p, "Points"), 100.0);
                    ui.end_row();
                }
            });
            ui.weak(tr("Traversal and Combat are the two skill trees; their points fill the bar to the next level. Inhibitors raise health and stamina."));
        });
    }
    for list in ["Weapons", "Crafting parts", "Items", "Stash weapons", "Stash"] {
        super::dying_light::dying_light_items(ui, cx, list);
    }
    let skills: Vec<(String, String)> = match cx.get("/SkillInstance") {
        Some(Value::Object(m)) => m.keys().map(|k| (words(k), format!("{}/SkillLevel", join("/SkillInstance", k)))).collect(),
        _ => vec![],
    };
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            let q = filter_box(ui, "dl2_sk", tr("e.g. dash"));
            let rows: Vec<(String, String)> = skills.into_iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, "dl2_sk_s", 320.0, |ui| value_rows(ui, cx, "dl2_skills", &rows));
            ui.weak(tr("1 means learned."));
        });
    }
}
