//! Like a Dragon: Infinite Wealth and Like a Dragon: Pirate Yakuza in Hawaii: the party with its
//! bonds, the money of both parties, the Sujimon, the ship and the minigame records. Both saves
//! name their values the same way.

use super::{fit_rows, grid_head, panel, quick_action, GameCtx};
use crate::i18n::{tr, trf, tx};
use crate::widgets::{ListBox as _, ScrollLock as _};
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;

const PARTY: [&str; 10] = ["Ichiban", "Kiryu", "Adachi", "Nanba", "Saeko", "Tomizawa", "Chitose", "Seonhee", "Joongi Han", "Zhao"];
const SUJIMON: &str = "/mg_sujimon_battle/m_vec_sujimon_param";
/// The highest level of a Sujimon and the experience it stands for.
const TOP: (i64, i64) = (50, 240_601);

pub fn is_wealth(root: &Value) -> bool {
    root.pointer("/base/m_title").and_then(Value::as_str) == Some("Like a Dragon: Infinite Wealth")
}

pub fn is_pirate(root: &Value) -> bool {
    root.pointer("/base/m_title").and_then(Value::as_str) == Some("Like a Dragon: Pirate Yakuza in Hawaii")
}

fn purse(i: usize) -> String {
    format!("/player/m_points/m_list/{i}/m_point/1")
}

/// The purses in use, each with a name. The first list only adds up the others.
fn purses(cx: &GameCtx) -> Vec<(&'static str, String)> {
    if is_pirate(cx.root) {
        return vec![(tr("Money (\u{00A5})"), purse(3))];
    }
    // Kiryu's party has a purse of its own once the two have split up.
    if cx.get("/player/m_party_order/1/m_main_order").and_then(Value::as_array).is_none_or(Vec::is_empty) && cx.int(&purse(2)) == Some(0) {
        return vec![(tr("Money (\u{00A5})"), purse(1))];
    }
    vec![(tr("Ichiban's money (\u{00A5})"), purse(1)), (tr("Kiryu's money (\u{00A5})"), purse(2))]
}

/// Moves the sum in the first list along with a purse that was changed.
fn keep_sum(cx: &mut GameCtx) {
    let mut all = cx.int(&purse(0)).unwrap_or(0);
    let mut changed = false;
    for (_, p) in purses(cx) {
        let new = cx.edits.iter().rev().find(|e| e.0 == p).and_then(|e| e.1.as_i64().or_else(|| e.1.as_f64().map(|f| f as i64)));
        if let (Some(new), Some(old)) = (new, cx.int(&p)) {
            all += new - old;
            changed |= new != old;
        }
    }
    if changed {
        cx.set(&purse(0), all.max(0).into());
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(210, 160, 40);
    let pirate = is_pirate(cx.root);
    let title = cx.text("/base/m_title").unwrap_or_default();
    super::hero(ui, accent, &title, "", |ui| {
        for (name, p) in purses(cx) {
            cx.tile(ui, name, &p, accent);
        }
        if pirate {
            cx.tile(ui, "HP", "/player/m_chara/0/hp/m_now", accent);
            cx.tile(ui, "Max HP", "/player/m_chara/0/hp/m_max", accent);
        }
    });
    keep_sum(cx);
    if pirate {
        ship(ui, cx);
    } else {
        party(ui, cx);
        sujimon(ui, cx);
    }
    records(ui, cx);
}

fn party(ui: &mut Ui, cx: &mut GameCtx) {
    const COLS: [(&str, &str, f32); 6] =
        [(tx("Level"), "exp/m_level", 56.0), (tx("Experience"), "exp/m_exp", 90.0), (tx("HP"), "hp/m_now", 56.0), (tx("Max HP"), "hp/m_max", 56.0), (tx("MP"), "heat/m_now", 56.0), (tx("Max MP"), "heat/m_max", 56.0)];
    let bonds: Vec<String> = (1..PARTY.len()).map(|i| format!("/player/m_chara/{i}/kizuna/m_now")).filter(|p| cx.int(p).is_some_and(|n| n < most_bond(cx, p))).collect();
    if quick_action(ui, tr("Max every bond"), tr("Fills Ichiban's bond with every party member as far as it goes now. The drink links and party talks stay to be seen."), !bonds.is_empty(), tr("There is nothing left to change.")) {
        for p in bonds {
            cx.set(&p, most_bond(cx, &p).into());
        }
    }
    panel(ui, "Party", |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("iw_party_s").show_wide(ui, |ui| {
            egui::Grid::new("iw_party").striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("");
                for (h, ..) in COLS {
                    grid_head(ui, tr(h));
                }
                grid_head(ui, tr("Bond"));
                grid_head(ui, tr("Job"));
                ui.end_row();
                for (i, name) in PARTY.iter().enumerate() {
                    let base = format!("/player/m_chara/{i}");
                    if cx.get(&base).is_none() {
                        continue;
                    }
                    ui.label(*name); // i18n-ok: a character's name
                    for (_, k, w) in COLS {
                        cx.compact(ui, &format!("{base}/{k}"), w);
                    }
                    let p = format!("{base}/kizuna/m_now");
                    if i == 0 {
                        ui.label("");
                    } else {
                        bond(ui, cx, &p, name);
                    }
                    // The jobs are listed from the character's own on; Ichiban's first is Freelancer.
                    cx.compact(ui, &format!("{base}/job_learn/m_list/{}/m_level", usize::from(i == 0)), 56.0);
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Job is the level of the job a character joined with, Hero for Ichiban."));
    });
}

fn most_bond(cx: &GameCtx, p: &str) -> i64 {
    cx.int(&p.replace("m_now", "m_max")).unwrap_or(0)
}

/// A bond in percent, as the game shows it: the save counts hundredths.
fn bond(ui: &mut Ui, cx: &mut GameCtx, p: &str, name: &str) {
    let (Some(now), most) = (cx.int(p), most_bond(cx, p)) else {
        ui.label("");
        return;
    };
    if cx.modified(p) {
        super::note_edited(ui);
    }
    let mut v = now as f64 / 100.0;
    let drag = egui::DragValue::new(&mut v).range(0.0..=(most as f64 / 100.0)).clamp_existing_to_range(false).speed(0.5).max_decimals(0);
    let r = ui.push_id(p, |ui| crate::widgets::drag_sized(ui, egui::vec2(56.0, ui.spacing().interact_size.y), drag)).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{name}, {}", tr("Bond"))));
    let new = (v * 100.0).round() as i64;
    if r.changed() && new != now {
        cx.set(p, new.into());
    }
}

/// The Sujimon caught so far: place in the list, name and level.
fn caught(cx: &GameCtx) -> Vec<(usize, String, i64)> {
    let all = cx.get(SUJIMON).and_then(Value::as_array);
    let one = |(i, s): (usize, &Value)| {
        let name = s.get("m_nick_name")?.as_str().filter(|n| !n.is_empty())?;
        (s.get("m_get_id")?.as_i64()? > 0).then_some(())?;
        Some((i, name.to_string(), s.get("m_level")?.as_i64()?))
    };
    let mut out: Vec<_> = all.into_iter().flatten().enumerate().filter_map(one).collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    out
}

fn sujimon(ui: &mut Ui, cx: &mut GameCtx) {
    let all = caught(cx);
    if all.is_empty() {
        return;
    }
    let mut raise = vec![];
    let low = all.iter().any(|s| s.2 < TOP.0);
    if quick_action(ui, tr("Raise every Sujimon to level 50"), tr("Sets the level of every Sujimon you have caught to 50, with the experience that goes with it."), low, tr("There is nothing left to change.")) {
        raise.extend(all.iter().filter(|s| s.2 < TOP.0).map(|s| s.0));
    }
    panel(ui, "Sujimon", |ui| {
        let q = super::simple::filter(ui, "iw_suji", all.len());
        let rows: Vec<_> = all.iter().filter(|s| q.is_empty() || s.1.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, "iw_suji_list", 360.0, |ui| {
            super::row_columns(ui, 300.0, rows.len(), |ui, range, col| {
                egui::Grid::new(("iw_suji_grid", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (i, name, level) in &rows[range] {
                        cx.label_as_is(ui, name, &format!("{SUJIMON}/{i}/m_level"));
                        ui.label(trf("Level {0}", &[level]));
                        if ui.add_enabled(*level < TOP.0, egui::Button::new(tr("Raise to 50"))).clicked() {
                            raise.push(*i);
                        }
                        ui.end_row();
                    }
                });
            });
        });
    });
    for i in raise {
        cx.set(&format!("{SUJIMON}/{i}/m_level"), TOP.0.into());
        cx.set(&format!("{SUJIMON}/{i}/m_exp"), TOP.1.into());
    }
}

fn ship(ui: &mut Ui, cx: &mut GameCtx) {
    let rows = [(tx("Hull"), "/pirates/m_ship_status/hp_"), (tx("Boosts left"), "/pirates/m_ship_status/recoverd_boost_stock_")];
    let rows: Vec<_> = rows.iter().filter(|(_, p)| cx.get(p).is_some()).map(|(n, p)| (tr(n).to_string(), p.to_string())).collect();
    if !rows.is_empty() {
        panel(ui, "Goromaru", |ui| fit_rows(ui, cx, "py_ship", &rows, 130.0, 90.0));
    }
}

/// Best scores of the minigames. One never played counts as nothing, or as the largest number.
fn records(ui: &mut Ui, cx: &mut GameCtx) {
    let mut rows: Vec<(String, String)> = vec![];
    let golf = [(tx("Golf, closest to the pin (easy)"), "nearpin_easy"), (tx("Golf, closest to the pin (normal)"), "nearpin_normal"), (tx("Golf, closest to the pin (hard)"), "nearpin_hard"), (tx("Golf, bingo"), "bingo")];
    rows.extend(golf.map(|(n, k)| (tr(n).to_string(), format!("/mg_golf/{k}_best_score_"))));
    rows.extend((0..3).map(|i| (trf("Can Quest, stage {0}", &[&(i + 1)]), format!("/mg_homeless/m_max_score/{i}"))));
    rows.extend((0..10).map(|i| (trf("Crazy Delivery, course {0}", &[&(i + 1)]), format!("/minigame_crazy_delivery/m_course_record_list/{i}/max_score"))));
    rows.extend((0..4).map(|i| (trf("Sicko Snap, course {0}", &[&(i + 1)]), format!("/minigame_snap_mode/m_high_score/{i}"))));
    rows.extend((0..5).map(|i| (trf("Mad Batting, course {0}", &[&(i + 1)]), format!("/mg_mad_batting/m_highest_score/{i}"))));
    rows.retain(|(_, p)| cx.int(p).is_some_and(|n| (0..i64::from(u32::MAX)).contains(&n)));
    if !rows.is_empty() {
        panel(ui, "Best scores", |ui| fit_rows(ui, cx, "iw_records", &rows, 220.0, 90.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ctx(root: &Value) -> GameCtx<'_> {
        GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None }
    }

    fn save(split: bool) -> Value {
        let list = |n: i64| json!({"m_point": [0, n]});
        let second = if split { json!([{"puid": 1}]) } else { json!([]) };
        json!({"base": {"m_title": "Like a Dragon: Infinite Wealth"}, "player": {
            "m_points": {"m_list": [list(500), list(500), list(if split { 40 } else { 0 })]},
            "m_party_order": [{"m_main_order": [{"puid": 4}]}, {"m_main_order": second}]}})
    }

    #[test]
    fn a_purse_moves_the_sum_with_it() {
        let one = save(false);
        let mut cx = ctx(&one);
        assert_eq!(purses(&cx).len(), 1);
        cx.set(&purse(1), 800.into());
        keep_sum(&mut cx);
        assert_eq!(cx.edits.last(), Some(&(purse(0), json!(800))));
        let two = save(true);
        let mut cx = ctx(&two);
        assert_eq!(purses(&cx).iter().map(|p| p.1.clone()).collect::<Vec<_>>(), [purse(1), purse(2)]);
        cx.set(&purse(2), 30.into());
        keep_sum(&mut cx);
        assert_eq!(cx.edits.last(), Some(&(purse(0), json!(490))));
        let mut cx = ctx(&two);
        keep_sum(&mut cx);
        assert!(cx.edits.is_empty());
    }

    #[test]
    fn only_caught_sujimon_are_listed() {
        let s = |id: i64, name: &str, level: i64| json!({"m_get_id": id, "m_nick_name": name, "m_level": level, "m_exp": 0});
        let root = json!({"mg_sujimon_battle": {"m_vec_sujimon_param": [s(0, "", 0), s(1, "B", 4), s(2, "A", 9), s(0, "C", 1)]}});
        assert_eq!(caught(&ctx(&root)), [(2, "A".into(), 9), (1, "B".into(), 4)]);
    }
}
