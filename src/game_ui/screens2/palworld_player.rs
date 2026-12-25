//! Screen for Palworld (player file).

use super::*;

pub fn palworld(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(70, 170, 210);
    hero(ui, accent, "Palworld", "Player", |ui| {
        cx.tile(ui, "Technology points", "/SaveData/TechnologyPoint", accent);
        cx.tile(ui, "Ancient technology points", "/SaveData/bossTechnologyPoint", accent);
        cx.tile(ui, "Lifmunk effigies", effigies(cx.root), accent);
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

/// Where the Lifmunk effigies held are counted: saves with several kinds of effigy keep a count
/// for each kind, older ones a single number.
fn effigies(root: &Value) -> &'static str {
    if root.pointer("/SaveData/RecordData/RelicPossessNumMap").is_some() {
        "/SaveData/RecordData/RelicPossessNumMap/EPalRelicType::CapturePower"
    } else {
        "/SaveData/RecordData/RelicPossessNum"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effigies_are_counted_by_kind_where_the_save_does() {
        assert!(effigies(&serde_json::json!({"SaveData": {"RecordData": {"RelicPossessNumMap": {}}}})).ends_with("CapturePower"));
        assert!(effigies(&serde_json::json!({"SaveData": {"RecordData": {}}})).ends_with("RelicPossessNum"));
    }
}
