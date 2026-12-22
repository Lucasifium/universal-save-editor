//! Enter the Gungeon: the game's unlock flags (`m_flags`, a list of names) as ticks, shown
//! below the Gungeoneers table. A flag in the list is set; removing it makes the game treat it
//! as not yet reached. The names come from the game's own flag list; a flag the save holds that
//! this list doesn't know is shown by its raw name. Below them, the hidden Gungeoneers (each one
//! hangs on flags too) and the guns and items of the Ammonomicon by name.

use super::simple::gungeon_flags::{HIDDEN, ITEMS, KNOWN, REWARDS};
use super::{accent_of, note_edited, panel, quick_button, row_columns, GameCtx};
use crate::i18n::{tr, trf};
use crate::theme;
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Value};

const FLAGS: &str = "/m_flags";
const FOUND: &str = "/m_encounteredTrackables";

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

/// What a flag unlocks by name, or the game's own name for it, spaced: `BOSSKILLED_GATLING_GULL`
/// as "Gatling gull".
fn nice(flag: &str) -> String {
    if let Some(r) = REWARDS.iter().find(|r| r.0 == flag) {
        return r.1.to_string();
    }
    let own = ["BOSSKILLED_", "BLUEPRINTMETA_", "BLUEPRINTTRUCK_", "BLUEPRINTGOOP_", "BLUEPRINTBEETLE_", "ITEMSPECIFIC_", "ACHIEVEMENT_"].iter().find_map(|p| flag.strip_prefix(p)).unwrap_or(flag);
    let s = own.replace('_', " ").to_lowercase();
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn chip(ui: &mut Ui, label: &str, on: bool) -> bool {
    let color = accent_of(ui, ACCENT);
    let fill = if on { color.gamma_multiply(0.85) } else { ui.visuals().widgets.inactive.bg_fill };
    let text_c = if on { theme::text_on(fill) } else { ui.visuals().weak_text_color() };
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
    let shop: Vec<&str> = KNOWN.iter().copied().filter(|f| group(f) == 1 && !new.iter().any(|h| h == f)).collect();
    if !shop.is_empty() && quick_button(ui, tr("Unlock every shop item"), tr("Buys every gun and item the Breach shops sell for Hegemony credits, without spending any.")) {
        new.extend(shop.iter().map(|f| f.to_string()));
    }
    let came = cx.baseline.pointer(FLAGS).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>());
    let before = came.clone().unwrap_or_default();
    // Whether any of `flags` was in the file and isn't now, or the other way round.
    let edited = |flags: &[&str]| flags.iter().any(|f| have.iter().any(|h| h == f) != before.iter().any(|b| b == f));
    hidden(ui, &mut new, &before, edited);
    ammonomicon(ui, cx);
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
            if edited(&flags) {
                note_edited(ui);
            }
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
    let held = |h: &Vec<String>| h.iter().cloned().collect::<std::collections::BTreeSet<_>>();
    if new != have {
        // Back to the same flags is back to the file's own order.
        if let Some(came) = came.filter(|c| held(c) == held(&new)) {
            new = came;
        }
        cx.set(FLAGS, Value::Array(new.into_iter().map(Value::String).collect()));
    }
}

/// The hidden Gungeoneers as ticks.
fn hidden(ui: &mut Ui, flags: &mut Vec<String>, before: &[String], edited: impl Fn(&[&str]) -> bool) {
    panel(ui, tr("Hidden Gungeoneers"), |ui| {
        if HIDDEN.iter().any(|h| edited(h.0)) {
            note_edited(ui);
        }
        row_columns(ui, 200.0, HIDDEN.len(), |ui, range, _| {
            for (needs, name) in &HIDDEN[range] {
                let mut on = needs.iter().all(|n| flags.iter().any(|f| f == n));
                if widgets::checkbox(ui, &mut on, *name).changed() { // i18n-ok: the game's own name
                    flags.retain(|f| !needs.contains(&f.as_str()));
                    let came = |n: &str| before.iter().any(|b| b == n);
                    // Unticked again, a Gungeoneer keeps the progress the file had towards it.
                    let whole = needs.iter().all(|n| came(n));
                    flags.extend(needs.iter().filter(|n| on || (!whole && came(n))).map(|n| n.to_string()));
                }
            }
        });
        ui.weak(tr("A ticked Gungeoneer can be picked in the Breach."));
    });
}

/// The guns and items met so far. The save counts how often it has met each one by id, and one
/// it has no entry for is still a blank page in the Ammonomicon.
fn ammonomicon(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(found)) = cx.get(FOUND) else { return };
    let met = |id: &str| found.get(id).is_some_and(|e| e["encounterCount"].as_i64().unwrap_or(0) > 0);
    let have = ITEMS.iter().filter(|i| met(i.0)).count();
    let mut next = None;
    if have < ITEMS.len() && quick_button(ui, tr("Fill the Ammonomicon"), tr("Marks every gun and item as found, so its page can be read.")) {
        let mut all = found.clone();
        for i in ITEMS.iter().filter(|i| !met(i.0)) {
            meet(&mut all, i.0);
        }
        next = Some(all);
    }
    let was = cx.baseline.pointer(FOUND).and_then(Value::as_object);
    panel(ui, "Ammonomicon", |ui| {
        ui.label(trf("{0} of {1}", &[&have, &ITEMS.len()]));
        if cx.modified(FOUND) {
            note_edited(ui);
        }
        let q = super::simple::filter(ui, FOUND, ITEMS.len());
        egui::ScrollArea::vertical().show_list(ui, FOUND, 460.0, |ui| {
            for (kind, title) in [tr("Guns"), tr("Active items"), tr("Passive items")].into_iter().enumerate() {
                let shown: Vec<_> = ITEMS.iter().filter(|i| i.2 == kind && (q.is_empty() || i.1.to_lowercase().contains(&q))).collect();
                if shown.is_empty() {
                    continue;
                }
                ui.add_space(6.0);
                ui.strong(title); // i18n-ok: translated above
                row_columns(ui, 240.0, shown.len(), |ui, range, _| {
                    for (id, name, _) in shown[range].iter().copied() {
                        let mut on = met(id);
                        if widgets::checkbox(ui, &mut on, *name).changed() { // i18n-ok: the game's own name
                            let mut all = found.clone();
                            match was.and_then(|w| w.get(*id)) {
                                Some(e) if on && e["encounterCount"].as_i64().unwrap_or(0) > 0 => {
                                    all.insert(id.to_string(), e.clone());
                                }
                                _ if on => meet(&mut all, id),
                                _ if was.is_some_and(|w| !w.contains_key(*id)) => {
                                    all.shift_remove(*id);
                                }
                                _ => {
                                    if let Some(e) = all.get_mut(*id) {
                                        e["encounterCount"] = json!(0);
                                    }
                                }
                            }
                            next = Some(all);
                        }
                    }
                });
            }
        });
        ui.weak(tr("The guns and items you have come across. Ticking one here doesn't put it in shops or chests while it is still locked."));
    });
    if let Some(all) = next {
        cx.set(FOUND, Value::Object(all));
    }
}

/// Counts the thing `id` as met once.
fn meet(all: &mut serde_json::Map<String, Value>, id: &str) {
    match all.get_mut(id) {
        Some(e) if e.is_object() => e["encounterCount"] = json!(1),
        _ => {
            all.insert(id.to_string(), json!({"encounterCount": 1, "differentiator": 0, "hasBeenAmmonomiconAnnounced": true}));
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
        assert_eq!(nice("BOSSKILLED_GATLING_GULL"), "Gatling gull");
        assert_eq!(nice("BLUEPRINTBEETLE_SHOVEL"), "Knight's Gun");
        assert!(REWARDS.iter().all(|r| KNOWN.contains(&r.0)));
        assert!(HIDDEN.iter().flat_map(|h| h.0).all(|f| KNOWN.contains(f)));
        let mut ids: Vec<_> = ITEMS.iter().map(|i| i.0).collect();
        ids.sort_unstable();
        assert!(ids.windows(2).all(|w| w[0] != w[1]), "every gun and item is listed once");
        assert!(KNOWN.windows(2).all(|w| w[0] < w[1]), "the known list stays sorted and without repeats");
    }

    #[test]
    fn an_untouched_list_makes_no_edit_and_fits_a_phone() {
        let root = json!({"m_flags": ["BOSSKILLED_DRAGUN", "SOME_NEW_FLAG", "BLUEPRINTMETA_RAILGUN"], "m_characterStats": {}, "m_encounteredTrackables": {"a37b074945ee495cb9f126a612f06c54": {"encounterCount": 3, "differentiator": 0, "hasBeenAmmonomiconAnnounced": true}}});
        for w in [380.0, 1100.0] {
            let (edits, bad) = draw(&root, w);
            assert!(edits.is_empty());
            assert!(bad.is_empty(), "cut off at {w}: {bad:?}");
        }
    }

    #[test]
    fn meeting_something_adds_or_raises_its_entry() {
        let mut all = serde_json::Map::new();
        meet(&mut all, "a");
        assert_eq!(all["a"], json!({"encounterCount": 1, "differentiator": 0, "hasBeenAmmonomiconAnnounced": true}));
        all["a"] = json!({"encounterCount": 0, "differentiator": 2});
        meet(&mut all, "a");
        assert_eq!(all["a"], json!({"encounterCount": 1, "differentiator": 2}));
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
        let crate::formats::Content::Json { value, layout } = &d.content else { panic!("the sample should read as JSON") };
        let (edits, bad) = draw(value, 900.0);
        assert!(edits.is_empty());
        assert!(bad.is_empty(), "{bad:?}");
        // A gun found for the first time comes back from the written file, and nothing else moved.
        let mut new: Value = (**value).clone();
        let all = new.pointer_mut(FOUND).and_then(Value::as_object_mut).unwrap();
        all.remove(ITEMS[0].0);
        meet(all, ITEMS[0].0);
        let bytes = crate::formats::Content::Json { value: new.clone().into(), layout: layout.clone() }.to_bytes().unwrap();
        let crate::formats::Content::Json { value: back, .. } = crate::formats::decode(&bytes).content else { panic!() };
        assert_eq!(*back, new);
    }
}
