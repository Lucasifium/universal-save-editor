//! Cuphead: the weapons, supers and charms each player owns (ticks) and the ones equipped
//! (drop-downs limited to what is owned). Shown below the coins, deaths and level table of the
//! Cuphead screen. The ids are the game's own enum values; the names are its internal names.

use super::simple::cuphead_ids::{CHARMS, SUPERS, WEAPONS};
use super::{accent_of, panel, GameCtx};
use crate::i18n::{tr, trf};
use crate::theme;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(214, 168, 48);
/// What the game stores for an empty slot.
const NONE: i64 = 2_147_483_647;

/// Name of an id in a list, or the id itself for one this list doesn't know.
fn name_of(list: &[(i64, &str)], id: i64) -> String {
    list.iter().find(|(i, _)| *i == id).map_or_else(|| id.to_string(), |(_, n)| (*n).to_string())
}

fn owned(cx: &GameCtx, p: &str) -> Option<Vec<i64>> {
    let a = cx.get(p)?.as_array()?;
    let v: Vec<i64> = a.iter().filter_map(Value::as_i64).collect();
    (v.len() == a.len()).then_some(v)
}

fn chip(ui: &mut Ui, label: &str, on: bool) -> bool {
    let color = accent_of(ui, ACCENT);
    let fill = if on { color.gamma_multiply(0.85) } else { ui.visuals().widgets.inactive.bg_fill };
    let text_c = if on { theme::text_on(fill) } else { theme::dim(ui) };
    ui.add(egui::Button::new(RichText::new(label).color(text_c).size(theme::size::CAPTION)).fill(fill)).clicked()
}

/// Ticks for one owned list; clicking adds or removes the id. The list keeps its order, new ids go last.
/// `slots` are the loadout entries that may hold an item of this list: unticking an item that is
/// equipped empties the slot (`None`), except the primary weapon, which can't be empty, so that
/// item stays ticked while it is equipped.
fn owned_ticks(ui: &mut Ui, cx: &mut GameCtx, p: &str, all: &[(i64, &str)], slots: &[(String, bool)]) {
    let Some(mut have) = owned(cx, p) else { return };
    let before = have.clone();
    let mut clear: Vec<&String> = vec![];
    ui.horizontal_wrapped(|ui| {
        for (id, name) in all {
            let on = have.contains(id);
            if chip(ui, name, on) {
                if !on {
                    have.push(*id);
                    continue;
                }
                let holding: Vec<&(String, bool)> = slots.iter().filter(|(sp, _)| cx.get(sp).and_then(Value::as_i64) == Some(*id)).collect();
                if holding.iter().any(|(_, needed)| *needed) {
                    continue;
                }
                have.retain(|h| h != id);
                clear.extend(holding.iter().map(|(sp, _)| sp));
            }
        }
    });
    if have != before {
        cx.set(p, Value::Array(have.into_iter().map(Value::from).collect()));
        for sp in clear {
            cx.set(sp, Value::from(NONE));
        }
    }
}

/// A drop-down of what the player owns (plus "None" where the slot may be empty).
fn equip(ui: &mut Ui, cx: &mut GameCtx, caption: &str, p: &str, own: &[i64], all: &[(i64, &str)], may_be_empty: bool) {
    let Some(cur) = cx.get(p).and_then(Value::as_i64) else { return };
    let mut pick = cur;
    ui.label(caption); // i18n-ok: the caller passes a translated text
    let text = if cur == NONE { tr("None").to_string() } else { name_of(all, cur) };
    egui::ComboBox::from_id_salt(("cuphead_equip", p)).width(160.0).selected_text(text).icon(crate::widgets::down_arrow).show_ui(ui, |ui| {
        if may_be_empty {
            ui.selectable_value(&mut pick, NONE, tr("None"));
        }
        for id in own {
            if *id != NONE {
                ui.selectable_value(&mut pick, *id, name_of(all, *id));
            }
        }
    });
    ui.end_row();
    if pick != cur {
        cx.set(p, Value::from(pick));
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    for (player, n) in [("playerOne", 1), ("playerTwo", 2)] {
        let inv = format!("/inventories/{player}");
        if cx.get(&format!("{inv}/_weapons")).is_none() {
            continue;
        }
        let lo = format!("/loadouts/{player}");
        panel(ui, &trf("Weapons, supers and charms, player {0}", &[&n]), |ui| {
            ui.label(tr("Weapons owned"));
            owned_ticks(ui, cx, &format!("{inv}/_weapons"), WEAPONS, &[(format!("{lo}/primaryWeapon"), true), (format!("{lo}/secondaryWeapon"), false)]);
            ui.add_space(4.0);
            ui.label(tr("Supers owned"));
            owned_ticks(ui, cx, &format!("{inv}/_supers"), SUPERS, &[(format!("{lo}/super"), false)]);
            ui.add_space(4.0);
            ui.label(tr("Charms owned"));
            owned_ticks(ui, cx, &format!("{inv}/_charms"), CHARMS, &[(format!("{lo}/charm"), false)]);
            ui.add_space(4.0);
            ui.weak(tr("A ticked item is in the shop inventory. Buying an item in the game also takes its price in coins; ticking one here does not."));
        });
        if cx.get(&lo).is_some() {
            let w = owned(cx, &format!("{inv}/_weapons")).unwrap_or_default();
            let s = owned(cx, &format!("{inv}/_supers")).unwrap_or_default();
            let c = owned(cx, &format!("{inv}/_charms")).unwrap_or_default();
            panel(ui, &trf("Equipped, player {0}", &[&n]), |ui| {
                egui::Grid::new(("cuphead_equipped", n)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    equip(ui, cx, tr("Primary weapon"), &format!("{lo}/primaryWeapon"), &w, WEAPONS, false);
                    equip(ui, cx, tr("Secondary weapon"), &format!("{lo}/secondaryWeapon"), &w, WEAPONS, true);
                    equip(ui, cx, tr("Super"), &format!("{lo}/super"), &s, SUPERS, true);
                    equip(ui, cx, tr("Equipped charm"), &format!("{lo}/charm"), &c, CHARMS, true);
                });
                ui.weak(tr("Only items the player owns can be equipped, so the game never loads a loadout it doesn't have."));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn draw(root: &Value, width: f32) -> (Vec<(String, Value)>, Vec<String>) {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let (mut edits, mut bad) = (vec![], vec![]);
        for frame in 0..3 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 1600.0))), ..Default::default() };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
                    show(ui, &mut cx);
                    edits = cx.edits;
                });
            });
            if frame == 2 {
                bad = crate::app::layout_tests::cut_off_text(&out);
            }
        }
        (edits, bad)
    }

    fn sample() -> Value {
        json!({
            "inventories": {
                "playerOne": {"money": 5, "_weapons": [1456773641, 1456773649], "_supers": [1456815409], "_charms": [1460832742]},
                "playerTwo": {"money": 5, "_weapons": [1456773641], "_supers": [], "_charms": []}
            },
            "loadouts": {
                "playerOne": {"primaryWeapon": 1456773641, "secondaryWeapon": 1456773649, "super": 1456815409, "charm": 1460832742},
                "playerTwo": {"primaryWeapon": 1456773641, "secondaryWeapon": 2147483647, "super": 2147483647, "charm": 2147483647}
            }
        })
    }

    #[test]
    fn ids_are_the_games_own_and_listed_once() {
        for list in [WEAPONS, SUPERS, CHARMS] {
            let mut ids: Vec<i64> = list.iter().map(|(i, _)| *i).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), list.len());
            assert!(!ids.contains(&NONE));
        }
        assert_eq!(name_of(WEAPONS, 1456773641), "Peashot");
        assert_eq!(name_of(WEAPONS, 7), "7");
    }

    #[test]
    fn an_untouched_screen_makes_no_edit_and_fits_a_phone() {
        for w in [380.0, 1100.0] {
            let (edits, bad) = draw(&sample(), w);
            assert!(edits.is_empty());
            assert!(bad.is_empty(), "cut off at {w}: {bad:?}");
        }
    }

    #[test]
    fn a_player_with_nothing_gets_no_panel() {
        let root = json!({"inventories": {"playerOne": {"money": 0}}});
        assert!(draw(&root, 800.0).0.is_empty());
    }

    /// The public samples, when this machine has them: drawn untouched they must not change the save.
    #[test]
    fn the_public_samples_read_back_unchanged() {
        let Ok(dir) = std::fs::read_dir("/mnt/project-files/saves-public/cuphead") else { return };
        for e in dir.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "sav")) {
            let d = crate::formats::decode(&std::fs::read(e.path()).unwrap());
            let crate::formats::Content::Json { value, .. } = &d.content else { panic!("a sample should read as JSON") };
            let (edits, bad) = draw(value, 900.0);
            assert!(edits.is_empty());
            assert!(bad.is_empty(), "{bad:?}");
        }
    }
}
