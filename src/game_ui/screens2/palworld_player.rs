//! Screen for Palworld (player file).

use super::*;

pub fn palworld(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 170, 210);
    hero(ui, accent, "Palworld", "Player", |ui| {
        cx.tile(ui, "Technology points", "/SaveData/TechnologyPoint", accent);
        cx.tile(ui, "Ancient technology points", "/SaveData/bossTechnologyPoint", accent);
        cx.tile(ui, "Lifmunk effigies", "/SaveData/RecordData/RelicPossessNum", accent);
    });
    let rows: Vec<(String, String)> = match cx.get("/SaveData/RecordData") {
        Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.is_number()).map(|(k, _)| (words(k), join("/SaveData/RecordData", k))).collect(),
        _ => vec![],
    };
    if !rows.is_empty() {
        panel(ui, "Records", |ui| {
            value_rows(ui, cx, "pal_rec", &rows);
            ui.weak(tr("Counters the game keeps for this player (captures, dungeons, effigies). Level and Pals are in Level.sav in the world folder."));
        });
    }
}
