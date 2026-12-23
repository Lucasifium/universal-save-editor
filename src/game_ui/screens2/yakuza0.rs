//! Screen for Yakuza 0.

use super::*;

pub fn yakuza0(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(200, 40, 50);
    let sub = [cx.text("/Game/Saved").map(|t| trf("Saved {0}", &[&t])), cx.text("/Game/Playing as").map(|w| trf("playing as {0}", &[&w]))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  \u{00B7}  ");
    hero(ui, accent, "Yakuza 0", &sub, |ui| {
        cx.tile(ui, "Kiryu's money (\u{00A5})", "/Kiryu/Money", accent);
        cx.tile(ui, "Majima's money (\u{00A5})", "/Majima/Money", accent);
    });
    panel(ui, "Kiryu", |ui| {
        let rows = vec![
            ("CP".to_string(), "/Kiryu/CP".to_string()),
            ("Real estate takings (Kamurocho)".to_string(), "/Kiryu/Real estate takings (Kamurocho)".to_string()),
        ];
        value_rows(ui, cx, "y0_kiryu", &rows);
    });
    panel(ui, "Majima", |ui| {
        let rows = vec![
            ("CP".to_string(), "/Majima/CP".to_string()),
            ("Cabaret takings (Sotenbori)".to_string(), "/Majima/Cabaret takings (Sotenbori)".to_string()),
        ];
        value_rows(ui, cx, "y0_majima", &rows);
    });
    crate::game_ui::xc3::yakuza0(ui, cx);
    panel(ui, "Game", |ui| {
        value_rows(ui, cx, "y0_game", &[("Difficulty".to_string(), "/Game/Difficulty".to_string())]);
        ui.weak(tr("Takings are what the businesses have earned and you haven't collected yet. Money tops out at \u{00A5}9,999,999,999,999."));
    });
}
