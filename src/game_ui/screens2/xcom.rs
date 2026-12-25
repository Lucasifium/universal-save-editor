//! Screen for XCOM: Enemy Unknown / Within.

use super::*;

pub fn xcom(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(60, 120, 200);
    let hq = objects_with(cx.root, "m_iCash", 1).pop();
    let mut soldiers: Vec<(String, &'static str, &'static str)> = vec![];
    // A soldier can be stored twice: the record the game is using (the barracks, or the squad on the map) and the
    // dropship's list from when the last mission began, whose experience and rank lag behind. List each one once,
    // and never the dropship's copy of a soldier who has a record in use.
    let mut seen = std::collections::HashSet::new();
    let mut in_use = std::collections::HashSet::new();
    for (s, c) in [("m_kSoldier", "m_kChar"), ("kSoldier", "kChar")] {
        for p in objects_with(cx.root, s, 400) {
            let sp = format!("{p}/{s}");
            let who: Vec<String> = ["strFirstName", "strLastName", "strNickName", "iXP", "iRank"]
                .iter()
                .map(|f| cx.get(&format!("{sp}/{f}")).map(|v| v.to_string()).unwrap_or_default())
                .collect();
            // Without the nickname, which a soldier is given along the way.
            let name = who[..2].to_vec();
            if s == "kSoldier" && in_use.contains(&name) {
                continue;
            }
            if s == "m_kSoldier" && !name.iter().all(String::is_empty) {
                in_use.insert(name);
            }
            if who.iter().all(String::is_empty) || seen.insert(who) {
                soldiers.push((p, s, c));
            }
        }
    }
    let n = soldiers.len();
    hero(ui, accent, "XCOM", &if n == 1 { tr("1 soldier record").to_string() } else { trf("{0} soldier records", &[&n]) }, |ui| {
        if let Some(h) = &hq {
            cx.tile(ui, "Money (\u{00A7})", &format!("{h}/m_iCash"), accent);
        }
    });
    if !soldiers.is_empty() {
        panel(ui, "Soldiers", |ui| {
            let q = filter_box(ui, "xcom_sold", tr("name or class"));
            let stat = |base: &str, c: &str, i: usize| format!("{base}/{c}/aStats[{i}]");
            let area = egui::ScrollArea::both().show_list(ui, "xcom_s", 420.0, |ui| {
                egui::Grid::new("xcom_grid").num_columns(9).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    crate::widgets::header_row(ui, "xcom_s", ["Soldier", "Class", "Rank", "XP", "Kills", "HP", "Aim", "Mobility", "Willpower"].map(crate::i18n::tr_any));
                    // The living first, then the fallen.
                    let mut order: Vec<(bool, &(String, &str, &str))> =
                        soldiers.iter().map(|x| (cx.text(&format!("{}/m_strKIAReport", x.0)).is_some_and(|r| !r.is_empty()), x)).collect();
                    order.sort_by_key(|(kia, _)| *kia);
                    for (kia, (base, s, c)) in order {
                        let sp = format!("{base}/{s}");
                        let first = cx.text(&format!("{sp}/strFirstName")).unwrap_or_default();
                        let last = cx.text(&format!("{sp}/strLastName")).unwrap_or_default();
                        let nick = cx.text(&format!("{sp}/strNickName")).filter(|n| !n.is_empty()).map(|n| format!(" \u{201C}{n}\u{201D}")).unwrap_or_default();
                        let class = cx.text(&format!("{sp}/kClass/strName")).unwrap_or_default();
                        let name = format!("{first}{nick} {last}");
                        if !q.is_empty() && !name.to_lowercase().contains(&q) && !class.to_lowercase().contains(&q) {
                            continue;
                        }
                        ui.label(if kia { RichText::new(trf("{0} (KIA)", &[&name])).weak() } else { RichText::new(name) });
                        ui.label(class); // i18n-ok: a name or value from the save, or already translated
                        cx.compact(ui, &format!("{sp}/iRank"), 36.0);
                        cx.compact(ui, &format!("{sp}/iXP"), 64.0);
                        cx.compact(ui, &format!("{sp}/iNumKills"), 52.0);
                        for i in [0, 1, 3, 7] {
                            if cx.get(&stat(base, c, i)).is_some() {
                                cx.compact(ui, &stat(base, c, i), 56.0);
                            } else {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            crate::widgets::sticky_headers(ui, "xcom_s", area.inner_rect);
            ui.weak(tr("Rank 0 is Rookie, 1 is Squaddie\u{2026} 7 is Colonel. Stats are the soldier's own, before armour and items."));
        });
    }
    xcom_base(ui, cx);
    let store = objects_with(cx.root, "m_arrItems", 1).pop();
    if let Some(sp) = store {
        let base = format!("{sp}/m_arrItems");
        let rows: Vec<(String, String)> = match cx.get(&base) {
            Some(Value::Object(m)) => m.iter().filter(|(_, v)| v.as_i64().is_some_and(|n| n > 0)).map(|(k, _)| (k.clone(), join(&base, k))).collect(),
            _ => vec![],
        };
        panel(ui, "Storage", |ui| {
            value_rows(ui, cx, "xcom_store", &rows);
            ui.weak(tr("Items HQ holds, by the game's item number (only ones you have are listed). Elerium, alloys and Meld are among them; change one and check it in the game."));
        });
    }
}

/// Enemy Unknown's strategy side: the staff at HQ, the lab's current project and how much panic
/// each council country is in.
fn xcom_base(ui: &mut Ui, cx: &mut GameCtx) {
    let mut staff: Vec<(String, String)> = vec![];
    for (label, field) in [("Scientists", "m_iNumScientists"), ("Engineers", "m_iNumEngineers")] {
        staff.extend(objects_with(cx.root, field, 1).pop().map(|p| (label.to_string(), format!("{p}/{field}"))));
    }
    if !staff.is_empty() {
        panel(ui, "Staff", |ui| value_rows(ui, cx, "xcom_staff", &staff));
    }
    let mut countries: Vec<(String, String)> = objects_with(cx.root, "m_kTCountry", 200)
        .into_iter()
        .filter(|p| cx.get(&format!("{p}/m_kTCountry/bCouncilMember")) == Some(&Value::Bool(true)) && cx.int(&format!("{p}/m_iPanic")).is_some())
        .map(|p| (cx.text(&format!("{p}/m_kTCountry/strName")).unwrap_or_default(), format!("{p}/m_iPanic")))
        .collect();
    if countries.is_empty() {
        return;
    }
    crate::game_ui::sort_by_name(&mut countries);
    panel(ui, "Panic", |ui| {
        let worried = countries.iter().any(|(_, p)| cx.int(p).is_some_and(|n| n > 0));
        if ui.add_enabled(worried, egui::Button::new(tr("Calm every country"))).clicked() {
            for (_, p) in &countries {
                if cx.int(p).is_some_and(|n| n > 0) {
                    cx.set(p, Value::from(0));
                }
            }
        }
        value_rows(ui, cx, "xcom_panic", &countries);
        ui.weak(tr("0 is calm. A country that has left the council shows \u{2212}1 and stays out."));
    });
}
