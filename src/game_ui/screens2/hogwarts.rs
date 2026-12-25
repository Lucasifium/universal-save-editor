//! Screen for Hogwarts Legacy.

use super::*;

pub fn is_hogwarts(root: &Value) -> bool {
    root.pointer("/CharacterSaveGameInfo/CharacterHouse").is_some()
}

pub fn hogwarts(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = match cx.text("/CharacterSaveGameInfo/CharacterHouse").as_deref() {
        Some("Gryffindor") => Color32::from_rgb(170, 40, 40),
        Some("Slytherin") => Color32::from_rgb(40, 120, 70),
        Some("Ravenclaw") => Color32::from_rgb(50, 80, 170),
        Some("Hufflepuff") => Color32::from_rgb(210, 170, 40),
        _ => Color32::from_rgb(120, 90, 160),
    };
    let c = "/CharacterSaveGameInfo";
    let name = cx.text(&format!("{c}/CharacterName")).unwrap_or_else(|| tr("Student").into());
    let mut sub = vec![];
    if let Some(h) = cx.text(&format!("{c}/CharacterHouse")) {
        sub.push(h);
    }
    if let Some(m) = cx.text("/DirectoryEntry/CurrentMap") {
        sub.push(words(m.trim_start_matches("RegionName")));
    }
    hero(ui, accent, &name, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Level (load screen)", &format!("{c}/CharacterLevel"), accent);
        cx.tile(ui, "Difficulty", &format!("{c}/CharacterGameDifficulty"), accent);
    });
    if let Some(q) = cx.text("/DirectoryEntry/CurrentAction") {
        ui.label(RichText::new(trf("Current quest: {0}", &[&words(q.trim_end_matches("_QuestTitle"))])).weak());
    }
    panel(ui, "Character", |ui| {
        value_rows(ui, cx, "hl_c", &[
            ("Name".into(), format!("{c}/CharacterName")),
            ("House".into(), format!("{c}/CharacterHouse")),
            ("Voice".into(), format!("{c}/CharacterVoice")),
            ("Pronouns".into(), format!("{c}/CharacterPronoun")),
            ("Intro finished".into(), "/bCompletedIntro".into()),
        ]);
        ui.weak(tr("Name, house, voice, pronouns, level and difficulty here are what the load screen shows. The game keeps its own copies of them, and gold, experience, talent points and the inventory, in the compressed database inside this save, which can't be edited yet."));
    });
}
