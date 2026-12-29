//! Screen for Yakuza (Dragon Engine: Kiwami 2, Like a Dragon, …).

use super::*;

pub fn yakuza_de(ui: &mut Ui, cx: &mut GameCtx) {
    if crate::game_ui::infinite_wealth::is_wealth(cx.root) || crate::game_ui::infinite_wealth::is_pirate(cx.root) {
        crate::game_ui::infinite_wealth::show(ui, cx);
        ui.weak(tr("The save's checksum is updated when you save."));
        return;
    }
    let accent = Color32::from_rgb(210, 160, 40);
    let y6 = cx.get("/base/m_title").is_none() && cx.get("/mg_spearfishing").is_some();
    let title = cx.text("/base/m_title").unwrap_or_else(|| if y6 { "Yakuza 6: The Song of Life".into() } else { "Yakuza".into() });
    let sub = cx.text("/base/m_subtitle").unwrap_or_default();
    let party = cx.get("/party/m_chara").and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0);
    // Kiwami 3 keeps its points in lists (the first is Kiryu's) and its HP per character.
    let money = if cx.get("/player/point/m_point/1").is_some() { "/player/point/m_point/1" } else { "/player/m_points/m_list/0/m_point/1" };
    let chars = cx.get("/player/m_chara").and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0);
    hero(ui, accent, &title, &sub, |ui| {
        cx.tile(ui, "Money (\u{00A5})", money, accent);
        if cx.get("/player/hp/m_max").is_some() {
            cx.tile(ui, "Max HP", "/player/hp/m_max", accent);
            cx.tile(ui, "HP", "/player/hp/m_now", accent);
        } else if chars > 0 {
            cx.tile(ui, "Kiryu's max HP", "/player/m_chara/0/hp/m_max", accent);
            cx.tile(ui, "Kiryu's HP", "/player/m_chara/0/hp/m_now", accent);
        }
    });
    if party == 0 && chars > 0 {
        panel(ui, "Characters", |ui| {
            egui::Grid::new("yde_chara").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                for h in ["", "HP", "Max HP", "Heat", "Max heat"] {
                    ui.strong(crate::i18n::tr_any(h));
                }
                ui.end_row();
                for i in 0..chars {
                    let base = format!("/player/m_chara/{i}");
                    if cx.get(&format!("{base}/hp/m_max")).and_then(|v| v.as_i64()).unwrap_or(0) == 0 {
                        continue;
                    }
                    ui.label(if i == 0 { "Kiryu".to_string() } else { trf("Character {0}", &[&(i + 1)]) });
                    for k in ["hp/m_now", "hp/m_max", "heat/m_now", "heat/m_max"] {
                        cx.compact(ui, &format!("{base}/{k}"), 70.0);
                    }
                    ui.end_row();
                }
            });
            ui.weak(tr("Every character the save keeps stats for, in the save's order; the first is Kiryu."));
        });
    }
    // Kiwami 2 and Yakuza 6 keep Kiryu's five experience pools next to the money.
    if party == 0 && !title.starts_with("Judgment") && cx.get("/player/point/m_point/6").is_some() {
        panel(ui, "Experience", |ui| {
            let rows: Vec<(String, String)> = (2..=6).map(|i| (trf("Experience pool {0}", &[&(i - 1)]), format!("/player/point/m_point/{i}"))).collect();
            value_rows(ui, cx, "yde_exp", &rows);
            ui.weak(tr("The five kinds of experience you spend in the Growth menu, in the order the save keeps them."));
        });
    }
    let like_a_dragon = crate::game_ui::yakuza7::is(cx.root);
    if party > 0 {
        const COLS: [(&str, &str); 6] = [
            ("Level", "exp/m_level"),
            ("Experience", "exp/m_exp"),
            ("HP", "hp/m_now"),
            ("Max HP", "hp/m_max"),
            ("MP", "heat/m_now"),
            ("Max MP", "heat/m_max"),
        ];
        panel(ui, "Party", |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("yde_party_s").show_wide(ui, |ui| {
                egui::Grid::new("yde_party").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    for (h, _) in COLS {
                        ui.strong(crate::i18n::tr_any(h));
                    }
                    ui.end_row();
                    for i in 0..party {
                        let base = format!("/party/m_chara/{i}");
                        // Yakuza: Like a Dragon has five places nobody ever takes.
                        if like_a_dragon && cx.int(&format!("{base}/hp/m_max")).unwrap_or(0) == 0 {
                            continue;
                        }
                        ui.label(match crate::fmt::yakuza7_items::PARTY.get(i) {
                            Some(name) if like_a_dragon || i == 0 => name.to_string(),
                            _ => trf("Member {0}", &[&(i + 1)]),
                        });
                        for (h, k) in COLS {
                            cx.compact(ui, &format!("{base}/{k}"), if h == "Experience" { 120.0 } else { 56.0 });
                        }
                        ui.end_row();
                    }
                });
            });
            ui.weak(tr("Every party character the save knows about, in the save's order; the first is Ichiban."));
        });
    }
    if like_a_dragon {
        crate::game_ui::yakuza7::show(ui, cx);
    }
    ui.weak(tr("The save's checksum is updated when you save."));
}
