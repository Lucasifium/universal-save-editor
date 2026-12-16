//! Enter the Gungeon: the game's unlock flags (`m_flags`, a list of names) as ticks, shown
//! below the Gungeoneers table. A flag in the list is set; removing it makes the game treat it
//! as not yet reached. The names come from the game's own flag list; a flag the save holds that
//! this list doesn't know is shown by its raw name.

use super::simple::gungeon_flags::KNOWN;
use super::{accent_of, panel, GameCtx};
use crate::i18n::{tr, trf};
use crate::theme;
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const FLAGS: &str = "/m_flags";
const ACCENT: Color32 = Color32::from_rgb(230, 120, 40);

/// Group of a flag: `(prefixes, title)`; the first match wins and everything else is "Other flags".
fn group(flag: &str) -> usize {
    const BOSS: &[&str] = &["BOSSKILLED_", "CREST_BOSS_"];
    const SHOP: &[&str] = &["BLUEPRINTMETA_", "BLUEPRINTTRUCK_", "BLUEPRINTGOOP_", "BLUEPRINTBEETLE_"];
    const HELP: &[&str] = &[
        "ITEMSPECIFIC_", "FRIFLE_", "LOST_ADVENTURER_", "GUNSLING_KING_", "DAISUKE_", "MUNCHER_", "SHERPA_", "SHRINE_", "RESOURCEFUL_RAT_", "BLACKSMITH_",
        "SYNERGRACE_", "TONIC_", "BOWLER_", "WINCHESTER_", "LEDGEGOBLIN_", "SORCERESS_", "ROBARD_", "VAMPIRE_", "META_SHOP_", "SHOP_",
    ];
    const ACH: &[&str] = &["ACHIEVEMENT_"];
    let hit = |p: &[&str]| p.iter().any(|x| flag.starts_with(x));
    if hit(BOSS) {
        0
    } else if hit(SHOP) {
        1
    } else if hit(HELP) {
        2
    } else if hit(ACH) {
        3
    } else {
        4
    }
}

fn group_title(g: usize) -> &'static str {
    match g {
        0 => tr("Bosses defeated"),
        1 => tr("Shop unlocks"),
        2 => tr("Helper and quest progress"),
        3 => tr("Achievement marks"),
        _ => tr("Other flags"),
    }
}

/// `BOSSKILLED_GATLING_GULL` as "Bosskilled gatling gull" (the game's own name, spaced).
fn nice(flag: &str) -> String {
    let s = flag.replace('_', " ").to_lowercase();
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn chip(ui: &mut Ui, label: &str, on: bool) -> bool {
    let color = accent_of(ui, ACCENT);
    let fill = if on { color.gamma_multiply(0.85) } else { ui.visuals().widgets.inactive.bg_fill };
    let text_c = if on { Color32::WHITE } else { ui.visuals().weak_text_color() };
    let btn = egui::Button::new(RichText::new(label).color(text_c).size(theme::size::CAPTION)).fill(fill).rounding(12.0);
    ui.add(btn).clicked()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Array(have)) = cx.get(FLAGS) else { return };
    let have: Vec<String> = have.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
    if have.len() != cx.get(FLAGS).and_then(Value::as_array).map_or(0, Vec::len) {
        return; // a list holding something other than names stays in the Tree
    }
    let mut all: Vec<&str> = KNOWN.to_vec();
    for f in &have {
        if !all.contains(&f.as_str()) {
            all.push(f);
        }
    }
    all.sort_unstable();
    let mut new = have.clone();
    for g in 0..5 {
        let flags: Vec<&str> = all.iter().copied().filter(|f| group(f) == g).collect();
        if flags.is_empty() {
            continue;
        }
        let sid = egui::Id::new(("etg_flag_filter", g));
        let mut q = ui.data(|d| d.get_temp::<String>(sid)).unwrap_or_default();
        let needle = q.to_lowercase();
        let shown: Vec<&str> = flags.iter().copied().filter(|f| needle.is_empty() || f.to_lowercase().contains(&needle) || nice(f).to_lowercase().contains(&needle)).collect();
        let on = flags.iter().filter(|f| new.iter().any(|h| h == **f)).count();
        panel(ui, &trf("{0} ({1} of {2})", &[&group_title(g), &on, &flags.len()]), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Filter:"));
                ui.add(egui::TextEdit::singleline(&mut q).hint_text(tr("e.g. blueprint, boss")).desired_width(180.0));
                if ui.button(trf("Tick all shown ({0})", &[&shown.len()])).clicked() {
                    for f in &shown {
                        if !new.iter().any(|h| h == f) {
                            new.push((*f).to_string());
                        }
                    }
                }
                if ui.button(tr("Untick all")).clicked() {
                    new.retain(|h| !shown.contains(&h.as_str()));
                }
            });
            if shown.is_empty() {
                ui.weak(tr("None match."));
            }
            egui::ScrollArea::vertical().show_list(ui, ("etg_flags", g), 260.0, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for f in &shown {
                        let is_on = new.iter().any(|h| h == f);
                        if chip(ui, &nice(f), is_on) {
                            if is_on {
                                new.retain(|h| h != f);
                            } else {
                                new.push((*f).to_string());
                            }
                        }
                    }
                });
            });
            ui.weak(tr("The game's own markers for bosses beaten, shop items unlocked and helpers met. A ticked flag is in the save. Unticking one makes the game treat it as not yet reached, and ticking one the game would only set itself later can skip a scene, so change them only when you know what a flag does."));
        });
        ui.data_mut(|d| d.insert_temp(sid, q));
    }
    if new != have {
        cx.set(FLAGS, Value::Array(new.into_iter().map(Value::String).collect()));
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
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 1400.0))), ..Default::default() };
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

    #[test]
    fn known_flags_are_sorted_into_groups() {
        assert_eq!(group("BOSSKILLED_DRAGUN"), 0);
        assert_eq!(group("BLUEPRINTBEETLE_LUTE"), 1);
        assert_eq!(group("FRIFLE_REWARD_PIG"), 2);
        assert_eq!(group("ACHIEVEMENT_BEASTMODE"), 3);
        assert_eq!(group("GUARDIAN_COMPLETED_TUTORIAL"), 4);
        assert_eq!(nice("BOSSKILLED_GATLING_GULL"), "Bosskilled gatling gull");
        assert!(KNOWN.windows(2).all(|w| w[0] < w[1]), "the known list stays sorted and without repeats");
    }

    #[test]
    fn an_untouched_list_makes_no_edit_and_fits_a_phone() {
        let root = json!({"m_flags": ["BOSSKILLED_DRAGUN", "SOME_NEW_FLAG", "BLUEPRINTMETA_RAILGUN"], "m_characterStats": {}});
        for w in [380.0, 1100.0] {
            let (edits, bad) = draw(&root, w);
            assert!(edits.is_empty());
            assert!(bad.is_empty(), "cut off at {w}: {bad:?}");
        }
    }

    #[test]
    fn a_list_of_something_else_is_left_alone() {
        let root = json!({"m_flags": [1, 2, 3]});
        assert!(draw(&root, 800.0).0.is_empty());
    }

    /// The public sample, when this machine has it: drawn untouched it must not change the save.
    #[test]
    fn the_public_sample_reads_back_unchanged() {
        let p = "/mnt/project-files/saves-public/enter-the-gungeon/Dodge Roll/Enter the Gungeon/SlotA.save";
        let Ok(raw) = std::fs::read(p) else { return };
        let d = crate::formats::decode(&raw);
        let crate::formats::Content::Json { value, .. } = &d.content else { panic!("the sample should read as JSON") };
        let (edits, bad) = draw(value, 900.0);
        assert!(edits.is_empty());
        assert!(bad.is_empty(), "{bad:?}");
    }
}
