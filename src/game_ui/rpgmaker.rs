//! RPG Maker games of every version: the characters, what the party carries, and the game's own
//! variables and switches, by name when the game's data files are at hand (`crate::rpgmaker`).

use super::screens2::{filter_box, story_guard};
use super::{columns, fmt_num, hero, note_edited, panel, quick_action, row_columns, tabs, GameCtx};
use crate::i18n::{tr, tr_any, trf};
use crate::rpgmaker::{self as rm, Db, Engine, Entry, Field, Kind, Layout};
use crate::widgets::{self, choice_editor_named, ListBox};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

const DB: &str = "rpgmaker_db";
/// A stack of ordinary items holds 99 in every version unless the game changes it.
const STACK: i64 = 99;
/// Rows of variables or switches laid out at once.
const SHOWN: usize = 400;

/// The names read from the open save's game, set by the window before it draws the screen.
pub fn set_db(ctx: &egui::Context, db: Option<Arc<Db>>) {
    let id = egui::Id::new(DB);
    ctx.data_mut(|d| match db {
        Some(db) => d.insert_temp(id, db),
        None => {
            d.remove_temp::<Arc<Db>>(id);
        }
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(l) = rm::locate(cx.root) else { return };
    let db: Option<Arc<Db>> = ui.data(|d| d.get_temp(egui::Id::new(DB)));
    let db = db.or_else(|| rm::in_save(cx.root).map(Arc::new));
    let db = db.as_deref();
    let accent = Color32::from_rgb(120, 140, 220);

    let party = l.actors.iter().filter(|a| a.in_party).count();
    let mut sub = vec![trf("{0} in the party", &[&party])];
    if let Some(s) = cx.int(&l.steps) {
        sub.push(trf("{0} steps", &[&fmt_num(s as f64)]));
    }
    if let Some(f) = l.frames.as_ref().and_then(|(p, fps)| Some(cx.num(p)? / fps)) {
        sub.push(trf("{0} hours played", &[&format!("{:.1}", f / 3600.0)]));
    }
    let names: Vec<String> = l.actors.iter().map(|a| actor_name(cx, &l, db, a.id)).collect();
    let leader = names.first().filter(|_| party > 0).cloned().unwrap_or_else(|| tr("The party").to_string());
    hero(ui, accent, &leader, &sub.join("  \u{00B7}  "), |ui| {
        cx.tile(ui, "Gold", &l.gold, accent);
        for (a, name) in l.actors.iter().zip(&names).filter(|(a, _)| a.in_party).take(4) {
            tied(cx, &l, db, a, |cx| cx.tile(ui, &trf("{0}: level", &[name]), &l.field(cx.root, &a.base, Field::Level), accent));
        }
    });

    if !l.actors.is_empty() {
        panel(ui, "Characters", |ui| characters(ui, cx, &l, db, &names));
    }
    if l.weapons.is_some() {
        carried(ui, cx, &l, db, "Items", Kind::Item, &l.items);
        for (title, kind, at) in [("Weapons", Kind::Weapon, &l.weapons), ("Armor", Kind::Armor, &l.armors)] {
            if let Some(at) = at {
                carried(ui, cx, &l, db, title, kind, at);
            }
        }
    } else {
        carried(ui, cx, &l, db, "Items and equipment", Kind::Item, &l.items);
    }
    panel(ui, "Party", |ui| the_party(ui, cx, &l, db));
    if let Some(at) = &l.variables {
        slots(ui, cx, &l, "Variables", at, db.map(|d| &d.variables), true);
    }
    if let Some(at) = &l.switches {
        slots(ui, cx, &l, "Switches", at, db.map(|d| &d.switches), false);
    }
    if let Some(at) = &l.self_switches {
        self_switches(ui, cx, db, at);
    }
}

/// A character's name: the save's, else the game's data, else their number.
fn actor_name(cx: &GameCtx, l: &Layout, db: Option<&Db>, id: i64) -> String {
    let own = l.actors.iter().find(|a| a.id == id).and_then(|a| cx.text(&l.field(cx.root, &a.base, Field::Name)));
    own.filter(|n| !n.trim().is_empty() && !n.starts_with('<'))
        .or_else(|| db?.actors.get(&id).map(|e| e.name.clone()).filter(|n| !n.is_empty()))
        .unwrap_or_else(|| trf("Actor {0}", &[&id]))
}

/// Draws editors for one character, then keeps what belongs together in step: experience with
/// the level, and the second copy XP keeps of a party member.
fn tied(cx: &mut GameCtx, l: &Layout, db: Option<&Db>, a: &rm::Actor, add: impl FnOnce(&mut GameCtx)) {
    let start = cx.edits.len();
    add(cx);
    let (level, exp) = (l.field(cx.root, &a.base, Field::Level), l.field(cx.root, &a.base, Field::Exp));
    let picked = cx.edits[start..].iter().rev().find(|(p, _)| *p == level).and_then(|(_, v)| v.as_i64());
    if let Some(e) = picked.and_then(|lv| rm::exp_for(l, cx.root, a, db, lv)) {
        if cx.can_edit(&exp) {
            cx.set(&exp, Value::from(e));
        }
    }
    let Some(copy) = &a.copy else { return };
    let twins: Vec<(String, Value)> = cx.edits[start..]
        .iter()
        .filter_map(|(p, v)| {
            let twin = format!("{copy}{}", p.strip_prefix(&a.base)?);
            cx.can_edit(&twin).then(|| (twin, v.clone()))
        })
        .collect();
    cx.edits.extend(twins);
}

fn characters(ui: &mut Ui, cx: &mut GameCtx, l: &Layout, db: Option<&Db>, names: &[String]) {
    let shown: Vec<String> = l.actors.iter().zip(names).map(|(a, n)| if a.in_party { n.clone() } else { trf("{0} (not in party)", &[n]) }).collect();
    let a = &l.actors[tabs(ui, "rm_actor", &shown)];
    let at = |cx: &GameCtx, f: Field| l.field(cx.root, &a.base, f);
    let class = cx.int(&at(cx, Field::Class)).filter(|c| *c > 0);
    tied(cx, l, db, a, |cx| {
        columns(ui, 320.0, 2, |ui, col| {
            if col == 0 {
                ui.label(RichText::new(tr("Level and experience")).strong());
                egui::Grid::new(("rm_lv", a.id)).num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                    cx.grid_row(ui, "Name", &at(cx, Field::Name), 160.0);
                    cx.grid_row(ui, "Nickname", &at(cx, Field::Nickname), 160.0);
                    if let Some(c) = class {
                        ui.label(tr("Class"));
                        ui.label(db.and_then(|d| d.classes.get(&c)).map(|e| e.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("#{c}"))); // i18n-ok: a name from the game
                        ui.end_row();
                    }
                    for (label, f) in [("Level", Field::Level), ("EXP", Field::Exp), ("HP", Field::Hp), (if l.engine == Engine::Xp { "SP" } else { "MP" }, Field::Mp), ("TP", Field::Tp)] {
                        cx.grid_row(ui, label, &at(cx, f), 100.0);
                    }
                });
                if l.engine == Engine::Lcf {
                    ui.weak(tr("A name left empty is the one in the game's data."));
                }
                let now = cx.int(&at(cx, Field::Level)).unwrap_or(1);
                ui.weak(if rm::exp_for(l, cx.root, a, db, now).is_some() {
                    tr("Changing the level sets the EXP it starts at. HP and MP above the maximum are cut back by the game.")
                } else {
                    tr("The game works the level out from EXP the next time EXP is gained, so raise both.")
                });
            } else {
                ui.label(RichText::new(tr("Stat bonuses")).strong());
                ui.weak(tr("Added on top of the class's stats (what seeds and level-ups give)."));
                egui::Grid::new(("rm_plus", a.id)).num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (label, p) in l.bonuses(cx.root, &a.base) {
                        cx.grid_row(ui, label, &p, 100.0);
                    }
                });
            }
        });
        ui.add_space(8.0);
        columns(ui, 320.0, 2, |ui, col| {
            if col == 0 {
                equipment(ui, cx, l, db, a);
            } else {
                skills(ui, cx, l, db, a, class);
            }
        });
    });
}

/// `(id, name)` of a table's entries, A to Z. Entries that share a name get their number too.
fn choices<'a>(table: impl IntoIterator<Item = (&'a i64, &'a Entry)>) -> Vec<(i64, String)> {
    let all: Vec<(i64, &str)> = table.into_iter().filter(|(_, e)| !e.name.is_empty()).map(|(i, e)| (*i, e.name.as_str())).collect();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, n) in &all {
        *seen.entry(n).or_default() += 1;
    }
    let mut out: Vec<(i64, String)> = all.iter().map(|(i, n)| (*i, if seen[n] > 1 { format!("{n} (#{i})") } else { n.to_string() })).collect();
    out.sort_by_key(|(_, n)| n.to_lowercase());
    out
}

/// A drop-down of names that gives back the id picked.
fn pick(ui: &mut Ui, id: &str, current: &str, list: &[(i64, String)], name: &str) -> Option<i64> {
    let names: Vec<String> = list.iter().map(|(_, n)| n.clone()).collect();
    let Some(Value::String(got)) = choice_editor_named(ui, id, current, &names, 240.0, name) else { return None };
    list.iter().find(|(_, n)| *n == got).map(|(i, _)| *i)
}

/// What the versions with fixed places call them. MV, MZ and VX Ace let the game set its own.
fn usual_part(engine: Engine, part: Option<i64>) -> &'static str {
    let first = match engine {
        Engine::Xp | Engine::Vx => 0,
        Engine::Lcf => 2,
        _ => return crate::i18n::tx("Armor"),
    };
    let body = engine != Engine::Lcf;
    match part.map(|p| p - first) {
        Some(0) => crate::i18n::tx("Shield"),
        Some(1) if body => crate::i18n::tx("Helmet"),
        Some(2) if !body => crate::i18n::tx("Helmet"),
        Some(1 | 2) => crate::i18n::tx("Body armor"),
        Some(3) => crate::i18n::tx("Accessory"),
        _ => crate::i18n::tx("Armor"),
    }
}

fn equipment(ui: &mut Ui, cx: &mut GameCtx, l: &Layout, db: Option<&Db>, a: &rm::Actor) {
    let worn = l.slots(cx.root, &a.base, db);
    if worn.is_empty() {
        return;
    }
    ui.label(RichText::new(tr("Equipment")).strong());
    egui::Grid::new(("rm_gear", a.id)).num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
        for s in &worn {
            let label = match (s.kind, s.part.and_then(|p| db?.parts.get(&p))) {
                (_, Some(n)) => n.clone(),
                (Kind::Weapon, _) => tr("Weapon").to_string(),
                _ => tr(usual_part(l.engine, s.part)).to_string(), // i18n-ok: the names in `usual_part`
            };
            let id = cx.int(&s.ptr).unwrap_or(0);
            let fits: Option<Vec<(i64, String)>> =
                db.filter(|d| !d.table(s.kind).is_empty()).map(|d| choices(d.table(s.kind).iter().filter(|(_, e)| s.kind == Kind::Weapon || s.part.is_none_or(|p| e.kind == p))));
            ui.label(&label); // i18n-ok: the game's own name, or already translated
            match fits {
                Some(mut list) if cx.can_edit(&s.ptr) => {
                    list.insert(0, (0, tr("Empty").to_string()));
                    let current = list.iter().find(|(i, _)| *i == id).map(|(_, n)| n.clone()).or_else(|| db?.name(s.kind, id).map(str::to_string)).unwrap_or_else(|| format!("#{id}"));
                    if cx.modified(&s.ptr) {
                        note_edited(ui);
                    }
                    if let Some(v) = pick(ui, &s.ptr, &current, &list, &label).filter(|v| *v != id) {
                        cx.set(&s.ptr, Value::from(v));
                    }
                }
                _ => cx.editor_named(ui, &s.ptr, 80.0, &label),
            }
            ui.end_row();
        }
    });
    if db.is_none() {
        ui.weak(tr("The numbers are the pieces' places in the game's database. 0 means nothing is worn."));
    }
    ui.weak(tr("What you pick is worn at once. The piece it replaces isn't put back in the bag."));
}

fn skills(ui: &mut Ui, cx: &mut GameCtx, l: &Layout, db: Option<&Db>, a: &rm::Actor, class: Option<i64>) {
    let at = l.field(cx.root, &a.base, Field::Skills);
    let Some(known) = cx.get(&at).and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_i64).collect::<Vec<_>>()) else { return };
    // A list the save can't take as a whole is shown only.
    let open = cx.tree.is_none_or(|t| t.editable.contains_key(&at));
    let name = |id: i64| db.and_then(|d| d.skills.get(&id)).map_or_else(|| format!("#{id}"), |e| e.name.clone());
    let mut want: Option<Vec<i64>> = None;
    if cx.modified(&at) {
        note_edited(ui);
    }
    ui.label(RichText::new(trf("Skills learned: {0}", &[&known.len()])).strong());
    let mut rows: Vec<(String, i64)> = known.iter().map(|i| (name(*i), *i)).collect();
    rows.sort_by_key(|(n, _)| n.to_lowercase());
    if !rows.is_empty() {
        egui::ScrollArea::vertical().show_list(ui, ("rm_skills", a.id), 200.0, |ui| {
        egui::Grid::new(("rm_skill_rows", a.id)).num_columns(2).striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
            for (n, id) in &rows {
                ui.label(n); // i18n-ok: a name from the game
                if open && widgets::small_button(ui, "\u{00D7}").on_hover_text(tr("Forget this skill")).clicked() {
                    want = Some(known.iter().copied().filter(|k| k != id).collect());
                }
                ui.end_row();
            }
        });
        });
    }
    if !open {
        return;
    }
    let mut learn: Vec<i64> = vec![];
    if let Some(d) = db.filter(|d| !d.skills.is_empty()) {
        let list = choices(d.skills.iter().filter(|(i, _)| !known.contains(i)));
        learn.extend(pick(ui, &format!("{at}+"), tr("Learn a skill\u{2026}"), &list, tr("Learn a skill\u{2026}")));
        let level = cx.int(&l.field(cx.root, &a.base, Field::Level)).unwrap_or(1);
        let from = class.and_then(|c| d.classes.get(&c)).or_else(|| d.actors.get(&a.id));
        let due: Vec<i64> = from.into_iter().flat_map(|e| &e.learns).filter(|(lv, id)| *lv <= level && !known.contains(id) && d.skills.contains_key(id)).map(|(_, id)| *id).collect();
        let tip = tr("Every skill the character learns on the way up to this level in the normal game.");
        if ui.add_enabled(!due.is_empty(), egui::Button::new(tr("Learn the skills of this level"))).on_hover_text(tip).clicked() {
            learn.extend(due);
        }
    } else if let Some(id) = add_by_id(ui, &at, None).map(|(id, _)| id) {
        learn.push(id);
    }
    if !learn.is_empty() {
        let mut all = known.clone();
        all.extend(learn);
        // The games keep this list in order.
        all.sort_unstable();
        all.dedup();
        want = Some(all);
    }
    if let Some(v) = want {
        cx.set(&at, Value::from(v));
    }
}

/// "Add id [ ] count [ ] [Add]", for a save whose game data isn't at hand.
fn add_by_id(ui: &mut Ui, id: &str, count: Option<i64>) -> Option<(i64, i64)> {
    let sid = egui::Id::new(("rm_add", id));
    let (mut no, mut n) = ui.data(|d| d.get_temp::<(String, String)>(sid)).unwrap_or_else(|| (String::new(), "1".into()));
    let mut out = None;
    ui.horizontal(|ui| {
        ui.label(tr("Add id"));
        ui.add(egui::TextEdit::singleline(&mut no).desired_width(60.0));
        if count.is_some() {
            ui.label(tr("count"));
            ui.add(egui::TextEdit::singleline(&mut n).desired_width(40.0));
        }
        if ui.button(tr("Add")).clicked() {
            if let (Ok(i @ 1..=99_999), Ok(c)) = (no.trim().parse::<i64>(), n.trim().parse::<i64>()) {
                if c >= 1 && count.is_none_or(|m| c <= m) {
                    out = Some((i, c));
                    no.clear();
                }
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(sid, (no, n)));
    out
}

/// One list of carried things (id and count).
fn carried(ui: &mut Ui, cx: &mut GameCtx, l: &Layout, db: Option<&Db>, title: &str, kind: Kind, at: &str) {
    let Some(held) = cx.get(at).and_then(Value::as_object).cloned() else { return };
    let max = if l.engine == Engine::Lcf { STACK } else { 9999 };
    let open = cx.tree.is_none_or(|t| t.editable.contains_key(at));
    // Entries that aren't a plain number and count (a plugin's own) are left alone.
    // Neither is one that is used up: these games keep it with a count of 0.
    let used_up = |k: &str, v: &Value| v.as_i64() == Some(0) && cx.baseline.pointer(&crate::tree::child(at, k)).is_none_or(|b| b.as_i64() == Some(0));
    let ids: Vec<i64> = held.iter().filter(|(k, v)| v.is_i64() && !used_up(k, v)).filter_map(|(k, _)| k.parse().ok()).collect();
    let mut rows: Vec<(bool, String, i64)> = ids
        .iter()
        .map(|&i| match db.and_then(|d| d.name(kind, i)) {
            Some(n) => (false, n.to_string(), i),
            None => (true, format!("#{i}"), i),
        })
        .collect();
    rows.sort_by(|a, b| (a.0, a.1.to_lowercase(), a.2).cmp(&(b.0, b.1.to_lowercase(), b.2)));
    let mut want: Option<Map<String, Value>> = None;

    let low: Vec<i64> = ids.iter().copied().filter(|i| kind == Kind::Item && db.is_some_and(|d| d.ordinary(*i)) && held[&i.to_string()].as_i64().is_some_and(|n| n < STACK)).collect();
    if kind == Kind::Item && open && db.is_some_and(|d| !d.items.is_empty()) {
        let tip = tr("Raises the healing and other ordinary items the party already carries to 99 each. Key items are left alone.");
        if quick_action(ui, tr("Carried items to 99"), tip, !low.is_empty(), tr("Every ordinary item the party carries is at 99 already.")) {
            let mut all = held.clone();
            for i in &low {
                all.insert(i.to_string(), Value::from(STACK));
            }
            want = Some(all);
        }
    }

    panel(ui, &format!("{} ({})", tr_any(title), ids.len()), |ui| {
        if cx.modified(at) {
            note_edited(ui);
        }
        if open {
            let fresh = |id: i64, n: i64| {
                let mut more = held.clone();
                more.insert(id.to_string(), Value::from(n));
                more
            };
            match db.filter(|d| !d.table(kind).is_empty()) {
                Some(d) => {
                    let list = choices(d.table(kind).iter().filter(|(i, _)| !ids.contains(i)));
                    if let Some(id) = pick(ui, &format!("{at}+"), tr("Add\u{2026}"), &list, tr("Add\u{2026}")) {
                        want = Some(fresh(id, 1));
                    }
                }
                None => {
                    if let Some((id, n)) = add_by_id(ui, at, Some(max)) {
                        want = Some(fresh(id, n));
                    }
                }
            }
        }
        if rows.is_empty() {
            ui.weak(tr("Nothing carried."));
        } else {
            let q = if rows.len() >= super::simple::FILTER_FROM { filter_box(ui, at, tr("Type to filter…")) } else { String::new() };
            let shown: Vec<&(bool, String, i64)> = rows.iter().filter(|r| q.is_empty() || r.1.to_lowercase().contains(&q)).collect();
            egui::ScrollArea::vertical().show_list(ui, ("rm_bag", at), 420.0, |ui| {
                row_columns(ui, 300.0, shown.len(), |ui, range, col| {
                    egui::Grid::new(("rm_bag_rows", at, col)).num_columns(3).striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                        for (_, name, id) in &shown[range] {
                            let p = format!("{at}/{id}");
                            cx.label(ui, name, &p);
                            if cx.can_edit(&p) {
                                cx.editor_named(ui, &p, 70.0, name);
                            } else if let Some(n) = whole_count(ui, cx, &p, open, name) {
                                let mut all = held.clone();
                                all.insert(id.to_string(), Value::from(n.clamp(1, max)));
                                want = Some(all);
                            }
                            if open && widgets::small_button(ui, "\u{00D7}").on_hover_text(tr("Remove from the party")).clicked() {
                                let mut left = held.clone();
                                left.remove(&id.to_string());
                                want = Some(left);
                            }
                            ui.end_row();
                        }
                    });
                });
            });
        }
        if db.is_none() {
            ui.weak(tr("The number is the entry's id in the game's database (the order of the list in the editor, starting at 1). Most games cap a stack at 99."));
        }
    });
    if let Some(m) = want {
        cx.set(at, Value::Object(m));
    }
}

/// The count box of an entry that is saved as part of its whole list.
fn whole_count(ui: &mut Ui, cx: &GameCtx, p: &str, open: bool, name: &str) -> Option<i64> {
    let v = cx.get(p)?.clone();
    let opts = widgets::EditOpts { tree: None, baseline: Some(cx.baseline), name: Some(name), spoken: Some(name), kind: None, show_in_tree: false, reset_button: false, most: None };
    ui.horizontal(|ui| widgets::value_editor_ex(ui, p, &v, open, 70.0, &opts)).inner.edit?.as_i64()
}

fn the_party(ui: &mut Ui, cx: &mut GameCtx, l: &Layout, db: Option<&Db>) {
    columns(ui, 320.0, 2, |ui, col| {
        if col == 0 {
            ui.label(RichText::new(tr("Playthrough")).strong());
            egui::Grid::new("rm_counts").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                cx.grid_row(ui, "Steps", &l.steps, 110.0);
                if let Some((p, fps)) = &l.frames {
                    play_time(ui, cx, p, *fps);
                }
                for (label, p) in &l.counters {
                    cx.grid_row(ui, label, p, 110.0);
                }
            });
            return;
        }
        let Some(at) = &l.members else { return };
        let Some(ids) = cx.get(at).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).collect::<Vec<_>>()) else { return };
        let open = cx.tree.is_none_or(|t| t.editable.contains_key(at));
        if cx.modified(at) {
            note_edited(ui);
        }
        let mut want = None;
        ui.label(RichText::new(tr("Party members")).strong());
        egui::Grid::new("rm_members").num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for id in &ids {
                ui.label(actor_name(cx, l, db, *id)); // i18n-ok: a name from the save
                if open && ids.len() > 1 && widgets::small_button(ui, "\u{00D7}").on_hover_text(tr("Remove from the party")).clicked() {
                    want = Some(ids.iter().copied().filter(|i| i != id).collect::<Vec<_>>());
                }
                ui.end_row();
            }
        });
        // 2000, 2003 and VX have room for four.
        let room = !matches!(l.engine, Engine::Lcf | Engine::Vx) || ids.len() < 4;
        if open && room {
            let used = |a: &&rm::Actor| cx.get(&l.field(cx.root, &a.base, Field::Level)).is_some();
            let mut more: Vec<i64> = l.actors.iter().filter(used).map(|a| a.id).collect();
            if l.engine != Engine::Lcf {
                // These versions set a character up from the game's data when they first join.
                more.extend(db.into_iter().flat_map(|d| d.actors.keys()));
            }
            more.sort_unstable();
            more.dedup();
            let list: Vec<(i64, String)> = more.into_iter().filter(|i| !ids.contains(i)).map(|i| (i, format!("{} (#{i})", actor_name(cx, l, db, i)))).collect();
            if !list.is_empty() {
                if let Some(id) = pick(ui, "rm_join", tr("Add someone\u{2026}"), &list, tr("Add someone\u{2026}")) {
                    want = Some(ids.iter().copied().chain([id]).collect());
                }
            }
        }
        ui.weak(tr("The story decides who should be there. Someone added or removed at the wrong time can confuse a scene."));
        if let Some(v) = want {
            cx.set(at, Value::from(v));
        }
    });
}

/// Play time in hours, over a counter of frames.
fn play_time(ui: &mut Ui, cx: &mut GameCtx, p: &str, fps: f64) {
    let Some(f) = cx.num(p) else { return };
    let hours = |f: f64| Value::from((f / fps / 36.0).round() / 100.0);
    cx.label(ui, "Play time (hours)", p);
    if cx.modified(p) {
        note_edited(ui);
    }
    let name = tr("Play time (hours)");
    let opts = widgets::EditOpts { tree: None, baseline: None, name: Some(name), spoken: Some(name), kind: None, show_in_tree: false, reset_button: false, most: None };
    let new = ui.horizontal(|ui| widgets::value_editor_ex(ui, p, &hours(f), cx.can_edit(p), 110.0, &opts)).inner.edit;
    if let Some(h) = new.and_then(|v| v.as_f64()).filter(|h| (0.0..=2000.0).contains(h)) {
        cx.set(p, Value::from((h * 3600.0 * fps).round() as i64));
    }
    ui.end_row();
}

/// The game's variables or switches: the player's window into the story's own counters.
fn slots(ui: &mut Ui, cx: &mut GameCtx, l: &Layout, title: &str, at: &str, names: Option<&BTreeMap<i64, String>>, numbers: bool) {
    let Some(all) = cx.get(at).and_then(Value::as_array) else { return };
    let first = l.first_id();
    let rows: Vec<(i64, String, String)> = (0..all.len())
        .filter(|i| first == 1 || *i > 0)
        .filter(|i| !matches!(all[*i], Value::Array(_) | Value::Object(_)))
        .map(|i| {
            let id = i as i64 + first;
            (id, names.and_then(|n| n.get(&id)).cloned().unwrap_or_default(), format!("{at}/{i}"))
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    panel(ui, &format!("{} ({})", tr_any(title), rows.len()), |ui| {
        story_guard(ui, |ui| {
            let q = filter_box(ui, at, tr("name, number or value"));
            let hit = |r: &&(i64, String, String)| q.is_empty() || r.1.to_lowercase().contains(&q) || r.0.to_string() == q || cx.text(&r.2).is_some_and(|v| v.to_lowercase() == q);
            let found: Vec<&(i64, String, String)> = rows.iter().filter(hit).collect();
            let shown = &found[..found.len().min(SHOWN)];
            egui::ScrollArea::vertical().show_list(ui, ("rm_slots", at), 460.0, |ui| {
                row_columns(ui, if numbers { 330.0 } else { 260.0 }, shown.len(), |ui, range, col| {
                    egui::Grid::new(("rm_slot_rows", at, col)).num_columns(3).striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                        for (id, name, p) in &shown[range] {
                            ui.weak(format!("{id}"));
                            slot(ui, cx, name, p, numbers);
                            ui.end_row();
                        }
                    });
                });
            });
            if found.len() > SHOWN {
                ui.weak(trf("Shows the first {0} of {1}. Use the filter to find others.", &[&SHOWN, &found.len()]));
            }
        });
    });
}

/// A variable's or switch's name and its editor. One the game never wrote is empty in the save
/// and counts as 0 or off.
fn slot(ui: &mut Ui, cx: &mut GameCtx, name: &str, p: &str, numbers: bool) {
    let Some(v) = cx.get(p).cloned() else { return };
    let label = if name.is_empty() { tr("(no name)") } else { name };
    if name.is_empty() {
        ui.weak(label); // i18n-ok: translated above
    } else {
        cx.label(ui, label, p);
    }
    if !v.is_null() && !(v.is_boolean() && !numbers) {
        cx.editor_named(ui, p, 100.0, label);
        return;
    }
    if cx.modified(p) {
        note_edited(ui);
    }
    if numbers {
        let opts = widgets::EditOpts { tree: cx.tree, baseline: None, name: Some(label), spoken: Some(label), kind: None, show_in_tree: false, reset_button: false, most: None };
        let new = ui.horizontal(|ui| widgets::value_editor_ex(ui, p, &Value::from(0), cx.can_edit(p), 100.0, &opts)).inner.edit;
        if let Some(n) = new {
            cx.set(p, n);
        }
    } else {
        switch(ui, cx, p, label);
    }
}

fn switch(ui: &mut Ui, cx: &mut GameCtx, p: &str, label: &str) {
    let mut on = cx.flag(p);
    let open = cx.can_edit(p);
    if ui.add_enabled_ui(open, |ui| widgets::toggle_named(ui, &mut on, label).changed()).inner {
        cx.set(p, Value::Bool(on));
    }
}

/// Switches that belong to one event of a map (an opened chest, a talk already had).
fn self_switches(ui: &mut Ui, cx: &mut GameCtx, db: Option<&Db>, at: &str) {
    let Some(all) = cx.get(at).and_then(Value::as_object) else { return };
    let mut rows: Vec<((i64, i64, String), String, String)> = all
        .iter()
        .filter(|(_, v)| v.is_boolean())
        .filter_map(|(k, _)| {
            let key = rm::self_switch(k)?;
            let map = db.and_then(|d| d.maps.get(&key.0)).map_or_else(|| trf("Map {0}", &[&key.0]), |e| e.name.clone());
            let label = trf("{0}, event {1}, switch {2}", &[&map, &key.1, &key.2]);
            Some((key, label, crate::tree::child(at, k)))
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    rows.sort();
    panel(ui, &format!("{} ({})", tr("Map events"), rows.len()), |ui| {
        story_guard(ui, |ui| {
            ui.weak(tr("What the events on each map remember, such as an opened chest or a talk already had. Turning one off usually lets it happen again."));
            let q = filter_box(ui, at, tr("map or event"));
            let found: Vec<_> = rows.iter().filter(|r| q.is_empty() || r.1.to_lowercase().contains(&q)).collect();
            let shown = &found[..found.len().min(SHOWN)];
            egui::ScrollArea::vertical().show_list(ui, ("rm_events", at), 460.0, |ui| {
                row_columns(ui, 330.0, shown.len(), |ui, range, col| {
                    egui::Grid::new(("rm_event_rows", col)).num_columns(2).striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                        for (_, label, p) in &shown[range] {
                            cx.label(ui, label, p);
                            if cx.modified(p) {
                                note_edited(ui);
                            }
                            switch(ui, cx, p, label);
                            ui.end_row();
                        }
                    });
                });
            });
            if found.len() > SHOWN {
                ui.weak(trf("Shows the first {0} of {1}. Use the filter to find others.", &[&SHOWN, &found.len()]));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn edits(root: &Value, add: impl FnOnce(&mut GameCtx, &Layout)) -> Vec<(String, Value)> {
        let l = rm::locate(root).unwrap();
        let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
        add(&mut cx, &l);
        cx.edits
    }

    /// XP keeps a party member twice and its level table in the save: a new level sets the
    /// experience too, in both copies.
    #[test]
    fn a_level_brings_its_experience_in_both_copies() {
        let actor = json!({"__class__": "Game_Actor", "@actor_id": 1, "@name": "A", "@level": 2, "@exp": 30, "@sp": 5, "@exp_list": [0, 0, 25, 60, 0]});
        let root = json!({"Part 1": 0, "Part 2": {"__class__": "Game_Party", "@gold": 1, "@actors": [actor]}, "Part 3": {"__class__": "Game_Actors", "@data": [null, actor]}});
        let got = edits(&root, |cx, l| tied(cx, l, None, &l.actors[0], |cx| cx.set("/Part 3/@data/1/@level", Value::from(3))));
        let want = [("/Part 3/@data/1/@level", 3), ("/Part 3/@data/1/@exp", 60), ("/Part 2/@actors/0/@level", 3), ("/Part 2/@actors/0/@exp", 60)];
        assert_eq!(got, want.map(|(p, n)| (p.to_string(), Value::from(n))));
    }

    #[test]
    fn entries_with_the_same_name_are_told_apart() {
        let e = |n: &str| Entry { name: n.into(), ..Entry::default() };
        let t: BTreeMap<i64, Entry> = [(1, e("Potion")), (2, e("Key")), (3, e("Key")), (4, e(""))].into();
        assert_eq!(choices(&t), [(2, "Key (#2)".to_string()), (3, "Key (#3)".into()), (1, "Potion".into())]);
    }
}
