//! Lists of owned things kept as an array of ids (`["RB01", "RB04"]`): one tick per thing, by
//! name, A to Z. Ticking adds the id to the end of the array and unticking takes it out, as one
//! edit of the whole array, so Undo and Revert put the list back in one step.
//!
//! A plain JSON save can grow or shrink any array, another save only those its format says it
//! can; elsewhere the list is shown without ticks to change. Ids the spec does not name as free to change (story and quest items,
//! which can break the game when owned early or lost) are shown only while owned, and an id that
//! is also in one of the `keep` arrays (worn or equipped) can't be taken out.

use super::{natural_cmp, resolve, tr_text, List, Shape};
use crate::game_ui::{note_edited, quick_button, GameCtx};
use crate::i18n::tr;
use crate::widgets::ListBox;
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;
use std::collections::HashSet;

/// In `keep`: what the save held when it was opened can't be taken out.
pub(super) const OPENED: &str = "=opened";

/// An id as text; a game may number its things.
fn id_text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string()))
}

/// The ids an array holds, or `None` when it isn't an array of ids.
pub(super) fn ids_of(v: Option<&Value>) -> Option<Vec<String>> {
    v?.as_array()?.iter().map(id_text).collect()
}

/// The ids worn: an array of them, or an object of slots each holding one id or an array.
fn worn_ids(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Object(slots)) => slots.values().flat_map(|s| id_text(s).map_or_else(|| worn_ids(Some(s)), |id| vec![id])).collect(),
        v => ids_of(v).unwrap_or_default(),
    }
}

/// The array with `id` added at the end (`on`) or every copy of it taken out; other entries
/// keep their order.
pub(super) fn toggled(arr: &[Value], id: &str, on: bool) -> Vec<Value> {
    let is = |e: &Value| id_text(e).as_deref() == Some(id);
    let mut out: Vec<Value> = arr.iter().filter(|e| on || !is(e)).cloned().collect();
    if on && !arr.iter().any(is) {
        let number = id.parse::<i64>().ok().filter(|_| !arr.iter().any(Value::is_string));
        out.push(number.map_or_else(|| Value::from(id), Value::from));
    }
    out
}

/// One row: the id, the name it is shown with, owned now, and why it can't be changed (empty: it can),
/// in the language in use.
pub(super) struct Row {
    pub id: String,
    pub name: String,
    pub owned: bool,
    pub locked: &'static str,
    /// The switch that adds it, in a save that can take new entries but not lose any.
    pub add: Option<String>,
}

/// Where a save that can only add entries keeps the switches for `l` (see `fmt::gvas_add`).
fn adding(cx: &GameCtx, l: &List) -> Option<String> {
    let p = resolve(cx.root, &format!("/Add items/{}", l.title));
    cx.get(&p).is_some_and(Value::is_object).then_some(p)
}

/// The rows of an owned-ids list: every owned id, then the free ids not owned (when the save
/// can take them), named ones A to Z and ids without a name after them.
pub(super) fn rows(cx: &GameCtx, l: &List) -> Option<Vec<Row>> {
    let Shape::Ids { free, keep } = &l.shape else { return None };
    let path = resolve(cx.root, l.path);
    let owned = ids_of(cx.get(&path))?;
    let worn: HashSet<String> = keep.iter().flat_map(|k| worn_ids(cx.get(&resolve(cx.root, k)))).collect();
    let stays: HashSet<String> = if keep.contains(&OPENED) { ids_of(cx.baseline.pointer(&path)).unwrap_or_default().into_iter().collect() } else { HashSet::new() };
    let growable = cx.tree.is_none() || cx.can_edit(&path);
    let adding = adding(cx, l);
    // The saves that only take entries (Unreal) mix capitals in their ids.
    let same = |a: &str, b: &str| a == b || (adding.is_some() && a.eq_ignore_ascii_case(b));
    let name = |id: &str| l.names.iter().find(|(i, _)| same(i, id)).map(|(_, n)| n.to_string());
    let mut seen = HashSet::new();
    let mut out: Vec<Row> = owned
        .iter()
        .filter(|id| !id.is_empty() && seen.insert(id.as_str()))
        .map(|id| Row {
            id: id.clone(),
            name: name(id).unwrap_or_else(|| super::in_words(id)),
            owned: true,
            add: None,
            locked: if !growable && adding.is_some() {
                tr("This save can take new entries here, but not lose any.")
            } else if !growable {
                tr("This save can't add or remove entries here.")
            } else if !free.contains(&id.as_str()) {
                tr("A story or quest item: shown only, as adding or removing it can break the game.")
            } else if worn.contains(id) {
                tr("Worn or equipped: take it off in the game first.")
            } else if stays.contains(id) {
                tr("Already in the save: it stays.")
            } else {
                ""
            },
        })
        .collect();
    if growable {
        for id in free.iter().filter(|id| !seen.contains(**id)) {
            out.push(Row { id: id.to_string(), name: name(id).unwrap_or_else(|| super::in_words(id)), owned: false, locked: "", add: None });
        }
    } else if let Some(group) = &adding {
        for id in free.iter().filter(|id| !owned.iter().any(|o| same(o, id))) {
            let Some(name) = name(id) else { continue };
            let at = crate::tree::child(group, &name);
            if let Some(on) = cx.get(&at).and_then(Value::as_bool).filter(|_| cx.can_edit(&at)) {
                out.push(Row { id: id.to_string(), name, owned: on, locked: "", add: Some(at) });
            }
        }
    }
    let unnamed = |r: &Row| !l.names.iter().any(|(i, _)| same(i, &r.id));
    out.sort_by(|a, b| unnamed(a).cmp(&unnamed(b)).then_with(|| natural_cmp(&a.name, &b.name)));
    Some(out)
}

/// Draws one owned-ids list in its own panel. Nothing is drawn when the save lacks the array.
pub(super) fn show(ui: &mut Ui, cx: &mut GameCtx, i: u16, li: usize, l: &List) {
    let Some(rows) = rows(cx, l).filter(|r| !r.is_empty()) else { return };
    let path = resolve(cx.root, l.path);
    let before: HashSet<String> = ids_of(cx.baseline.pointer(&path)).unwrap_or_default().into_iter().collect();
    let have = rows.iter().filter(|r| r.owned).count();
    let title = tr_text(l.title);
    let missing: Vec<&Row> = rows.iter().filter(|r| !r.owned && r.locked.is_empty()).collect();
    super::super::panel(ui, &format!("{title} ({have})"), |ui| {
        if !missing.is_empty() && quick_button(ui, crate::i18n::labelled(tr("Add all missing"), &title), tr("Adds the ones you don't have yet; story and quest items are left out.")) {
            let switches: Vec<&String> = missing.iter().filter_map(|r| r.add.as_ref()).collect();
            for at in &switches {
                cx.set(at, Value::Bool(true));
            }
            if let Some(Value::Array(a)) = cx.get(&path).filter(|_| switches.is_empty()).cloned() {
                let all = missing.iter().fold(a, |acc, r| toggled(&acc, &r.id, true));
                cx.set(&path, Value::Array(all));
            }
        }
        if cx.modified(&path) || rows.iter().any(|r| r.add.is_some() && r.owned) {
            note_edited(ui);
        }
        let q = super::filter(ui, &format!("{i}/{li}"), rows.len());
        let shown: Vec<&Row> = rows.iter().filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q) || r.id.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().show_list(ui, ("simple_owned", i, li), 320.0, |ui| {
            // In columns where the window is wide, as the other lists of this screen are.
            crate::game_ui::row_columns(ui, 300.0, shown.len(), |ui, range, _| {
                for r in &shown[range] {
                    let mut on = r.owned;
                    let text = if on != before.contains(&r.id) { RichText::new(&r.name).color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { RichText::new(&r.name) };
                    let resp = ui.add_enabled_ui(r.locked.is_empty(), |ui| crate::widgets::checkbox(ui, &mut on, text)).inner;
                    let resp = if r.locked.is_empty() { resp } else { resp.on_disabled_hover_text(r.locked) };
                    if resp.changed() {
                        if let Some(at) = &r.add {
                            cx.set(at, Value::Bool(on));
                        } else if let Some(Value::Array(a)) = cx.get(&path) {
                            let next = toggled(a, &r.id, on);
                            // Back to what the save held: the save's own order too, so it reads unchanged.
                            let held = |v: &[Value]| v.iter().filter_map(id_text).collect::<HashSet<String>>();
                            let next = match cx.baseline.pointer(&path) {
                                Some(Value::Array(base)) if held(base) == held(&next) && base.len() == next.len() => base.clone(),
                                _ => next,
                            };
                            cx.set(&path, Value::Array(next));
                        }
                    }
                }
            });
        });
        // A list that is only shown says why instead.
        let locked = rows.first().map_or("", |r| r.locked);
        let shown_only = !locked.is_empty() && rows.iter().all(|r| r.locked == locked);
        let stays = matches!(&l.shape, Shape::Ids { keep, .. } if keep.contains(&OPENED));
        let adds = rows.iter().any(|r| r.add.is_some());
        ui.weak(if shown_only {
            locked
        } else if stays {
            tr("A ticked entry counts as found. What was ticked when the save was opened stays.")
        } else if adds {
            tr("This save can take new entries here, but not lose any.")
        } else {
            tr("A ticked entry is owned. Ticking adds it as if just found; unticking takes it out of the save.")
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LIST: List = List {
        title: "Rosary beads",
        path: "/inv/own",
        shape: Shape::Ids { free: &["A1", "A2", "A3"], keep: &["/inv/wear"] },
        names: &[("A1", "Zeta bead"), ("A2", "Alpha bead"), ("A3", "Mid bead"), ("Q1", "Quest thing")],
        max: None,
    };

    fn cx(root: &Value) -> GameCtx<'_> {
        GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None }
    }

    #[test]
    fn ticking_adds_at_the_end_and_unticking_takes_every_copy_out() {
        let a = vec![json!("A1"), json!("Q1"), json!("A1")];
        assert_eq!(toggled(&a, "A2", true), vec![json!("A1"), json!("Q1"), json!("A1"), json!("A2")]);
        assert_eq!(toggled(&a, "A1", true), a, "already owned: unchanged");
        assert_eq!(toggled(&a, "A1", false), vec![json!("Q1")]);
        assert_eq!(toggled(&a, "Z9", false), a, "not owned: unchanged");
        assert_eq!(toggled(&[json!(97)], "3", true), vec![json!(97), json!(3)], "numbers stay numbers");
        assert_eq!(toggled(&[json!(97), json!(3)], "97", false), vec![json!(3)]);
    }

    #[test]
    fn a_save_that_only_grows_offers_its_switches() {
        let save = crate::fmt::gvas::tests::goat(&["Gear_Back_batwings"]);
        let t = crate::fmt::gvas::parse(&save).unwrap();
        let cx = GameCtx { root: &t.view, baseline: &t.view, tree: Some(&t), edits: vec![], archive: None, open_entry: None };
        let gear = List {
            title: "Gear",
            path: "/UnlockedGoatGear",
            shape: Shape::Ids { free: &["gear_back_batwings", "gear_back_bindle"], keep: &[] },
            names: &[("gear_back_batwings", "Back: bat wings"), ("gear_back_bindle", "Back: bindle")],
            max: None,
        };
        let r = rows(&cx, &gear).unwrap();
        assert_eq!(r.iter().map(|r| (r.owned, r.locked.is_empty(), r.add.as_deref())).collect::<Vec<_>>(), [(true, false, None), (false, true, Some("/Add items/Gear/Back: bindle"))]);
    }

    #[test]
    fn worn_ids_come_from_lists_and_slots() {
        assert_eq!(worn_ids(Some(&json!(["A1", "A2"]))), ["A1", "A2"]);
        assert_eq!(worn_ids(Some(&json!({"hat": "A1", "rings": ["A2", "A3"]}))), ["A1", "A2", "A3"]);
        assert!(worn_ids(None).is_empty());
    }

    #[test]
    fn rows_are_a_to_z_with_story_and_worn_items_locked() {
        let root = json!({"inv": {"own": ["A1", "Q1", "X7", "A3"], "wear": ["A3", ""]}});
        let rows = rows(&cx(&root), &LIST).unwrap();
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        // Named A to Z (owned or not), then the id without a name.
        assert_eq!(names, ["Alpha bead", "Mid bead", "Quest thing", "Zeta bead", "X7"]);
        let by = |n: &str| rows.iter().find(|r| r.name == n).unwrap();
        assert!(!by("Alpha bead").owned && by("Alpha bead").locked.is_empty());
        assert!(by("Zeta bead").owned && by("Zeta bead").locked.is_empty());
        assert!(!by("Mid bead").locked.is_empty(), "worn: can't be taken out");
        assert!(!by("Quest thing").locked.is_empty(), "not free: shown only");
        assert!(!by("X7").locked.is_empty());
    }

    #[test]
    fn what_was_there_can_stay() {
        let list = List { shape: Shape::Ids { free: &["A1", "A2"], keep: &[OPENED] }, ..LIST };
        let (before, now) = (json!({"inv": {"own": ["A1"]}}), json!({"inv": {"own": ["A1", "A2"]}}));
        let rows = rows(&GameCtx { baseline: &before, ..cx(&now) }, &list).unwrap();
        assert_eq!(rows.iter().map(|r| (r.id.as_str(), r.locked.is_empty())).collect::<Vec<_>>(), [("A2", true), ("A1", false)]);
    }

    #[test]
    fn a_save_that_is_not_an_array_of_ids_shows_nothing() {
        for v in [json!({"inv": {"own": [1.5, 2]}}), json!({"inv": {"own": {"A1": 1}}}), json!({"inv": {}})] {
            assert!(rows(&cx(&v), &LIST).is_none());
        }
    }

    /// Research: real Blasphemous saves from SAVE_EDITOR_BLASPHEMOUS (files separated by `|`)
    /// list their things by name, and a bead added and one taken out survive saving and
    /// reopening, with nothing else changed.
    #[test]
    #[ignore]
    fn blasphemous_saves_add_and_take_out_beads() {
        add_and_take_out("SAVE_EDITOR_BLASPHEMOUS", "Blasphemous", 0);
    }

    /// Research: Slay the Spire 2 progress.save files from SAVE_EDITOR_STS2, the same for cards.
    #[test]
    #[ignore]
    fn slay_the_spire_2_saves_add_and_take_out_cards() {
        add_and_take_out("SAVE_EDITOR_STS2", "Slay the Spire 2", 0);
    }

    fn add_and_take_out(var: &str, game: &str, li: usize) {
        use crate::formats::{decode_with, encode, Content, Options};
        let list = std::env::var(var).expect(var);
        let spec = super::super::all().iter().find(|s| s.name == game).unwrap();
        for path in list.split('|') {
            let raw = std::fs::read(path).unwrap();
            let opts = Options::for_path(std::path::Path::new(path));
            let mut d = decode_with(&raw, &opts);
            let Content::Json { value, .. } = &mut d.content else { panic!("{path}: opened as {}", d.content.kind()) };
            assert!(spec.matches("JSON", value), "{path}: not the {game} screen");
            let root = value.clone();
            for l in spec.lists {
                let rows = rows(&cx(&root), l).unwrap_or_else(|| panic!("{path}: {} missing", l.title));
                let owned: Vec<&Row> = rows.iter().filter(|r| r.owned).collect();
                let named = owned.iter().filter(|r| r.name != r.id).count();
                println!("{path}: {} owned {} named {} rows {}", l.title, owned.len(), named, rows.len());
            }
            let beads = &spec.lists[li];
            let rows = rows(&cx(&root), beads).unwrap();
            let add = rows.iter().find(|r| !r.owned && r.locked.is_empty()).expect("a bead to add");
            // A new game owns none to take out.
            let drop = rows.iter().find(|r| r.owned && r.locked.is_empty()).map_or(String::new(), |r| r.id.clone());
            let p = beads.path;
            let next = toggled(&toggled(root.pointer(p).unwrap().as_array().unwrap(), &add.id, true), &drop, false);
            *value.pointer_mut(p).unwrap() = Value::Array(next.clone());
            let out = encode(&d.layers, &d.content).expect("writes");
            let Content::Json { value: back, .. } = decode_with(&out, &opts).content else { panic!("{path}: reopened as something else") };
            assert_eq!(back.pointer(p), Some(&Value::Array(next)));
            let mut expect = root.clone();
            *expect.pointer_mut(p).unwrap() = back.pointer(p).unwrap().clone();
            assert_eq!(back, expect, "{path}: only the bead list changed");
            assert!(spec.matches("JSON", &back));
        }
    }
}

