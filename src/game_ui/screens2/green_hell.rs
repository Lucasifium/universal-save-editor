//! Screen for Green Hell.

use super::*;

/// The message of a Green Hell save that holds `key` (the save is a run of messages).
fn gh_part(root: &Value, key: &str) -> Option<String> {
    root.as_array()?.iter().position(|m| m.get(key).is_some()).map(|i| format!("/{i}"))
}

pub fn is_green_hell(root: &Value) -> bool {
    gh_part(root, "PCM_HP").is_some()
}

pub fn green_hell(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 150, 70);
    let Some(body) = gh_part(cx.root, "PCM_HP") else { return };
    let world = gh_part(cx.root, "Day").unwrap_or_else(|| body.clone());
    let day = cx.int(&format!("{world}/Day")).unwrap_or(0);
    let month = cx.int(&format!("{world}/Month")).unwrap_or(0);
    let year = cx.int(&format!("{world}/Year")).unwrap_or(0);
    let hour = cx.int(&format!("{body}/Hour"));
    let played = cx.num(&format!("{body}/StatPlayTime")).unwrap_or(0.0);
    let mut sub = vec![];
    if year > 0 {
        sub.push(format!("{day}/{month}/{year}{}", hour.map(|h| format!(", {h}:00")).unwrap_or_default())); // i18n-ok
    }
    if played > 0.0 {
        sub.push(trf("{0} hours played", &[&format!("{:.1}", played / 3600.0)]));
    }
    hero(ui, accent, "Green Hell", &sub.join("  \u{00B7}  "), |ui| {
        if let Some(d) = cx.int(&format!("{world}/StatDaysSurvived")) {
            fact(ui, "Days survived", &d.to_string(), accent);
        }
        cx.tile(ui, "Sanity", &format!("{world}/Sanity"), accent);
    });
    panel(ui, "Condition", |ui| {
        let rows = [
            ("Health", "PCM_HP", Color32::from_rgb(200, 60, 60)),
            ("Energy", "PCM_Energy", Color32::from_rgb(220, 180, 50)),
            ("Hydration", "PCM_Hydration", Color32::from_rgb(60, 140, 220)),
            ("Carbohydrates", "PCM_NutritionCarbo", Color32::from_rgb(120, 190, 80)),
            ("Fat", "PCM_NutritionFat", Color32::from_rgb(230, 200, 90)),
            ("Proteins", "PCM_NutritionProteins", Color32::from_rgb(200, 110, 80)),
            ("Dirtiness", "PCM_Dirtiness", Color32::from_rgb(140, 110, 80)),
        ];
        for (name, key, color) in rows {
            // cap: the game keeps these 0 to 100 (note below the list)
            cx.capped_attribute(ui, name, &format!("{body}/{key}"), 100.0, color);
        }
        ui.weak(tr("Each runs 0\u{2013}100 on normal settings. Low nutrition shrinks the most health you can have."));
    });
    let skills: Vec<(String, String)> = match cx.get(&body) {
        Some(Value::Object(m)) => m
            .keys()
            .filter_map(|k| k.strip_prefix("Skill").and_then(|s| s.strip_suffix("Skill")).map(|s| (words(s), join(&body, k))))
            .collect(),
        _ => vec![],
    };
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            columns(ui, 300.0, skills.len(), |ui, i| {
                let (name, p) = &skills[i];
                // cap: skills run 0 to 100 (note below the list)
                cx.capped_attribute(ui, name, p, 100.0, accent);
            });
            ui.weak(tr("Skills run 0\u{2013}100."));
        });
    }
    panel(ui, "Statistics", |ui| {
        let mut rows = scalar_rows(cx, &world, |k, _| k.starts_with("Stat"));
        rows.extend(scalar_rows(cx, &body, |k, _| k.starts_with("Stat")));
        for r in &mut rows {
            r.0 = r.0.trim_start_matches("Stat ").to_string();
        }
        value_rows(ui, cx, "gh_stats", &rows);
    });
    ui.weak(tr("Items, constructions and quests are in the Values tab."));
}
