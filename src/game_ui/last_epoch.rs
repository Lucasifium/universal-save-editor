//! Last Epoch offline character (`fmt::last_epoch`): character values, the passive tree, the
//! specialised skills' trees and the rolls and forging potential of the character's items.

use super::{fact, hero, panel, tabs, GameCtx};
use crate::fmt::last_epoch::{self as le, Alloc, Item};
use crate::i18n::{tr, tr_any, trf};
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ROLL_MAX: i64 = 255;

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let accent = Color32::from_rgb(120, 90, 200);
    let root = cx.root;
    let class = le::class(root).map_or("", |c| c.0);
    let mastery = le::mastery(root).unwrap_or("");
    let sub = if mastery.is_empty() { class.to_string() } else { format!("{class} \u{00B7} {mastery}") };
    hero(ui, accent, "Last Epoch", &sub, |ui| {
        cx.tile(ui, "Level", "/level", accent);
        cx.tile(ui, "Experience", "/currentExp", accent);
        cx.tile(ui, "Deaths", "/deaths", accent);
    });
    panel(ui, "Character", |ui| {
        cx.value_grid(
            ui,
            "le_character",
            &[
                ("Name", "/characterName", 200.0),
                ("Level", "/level", 80.0),
                ("Experience", "/currentExp", 120.0),
                ("Deaths", "/deaths", 80.0),
                ("Respecs", "/respecs", 80.0),
                ("Hardcore", "/hardcore", 80.0),
                ("Masochist", "/masochist", 80.0),
                ("Portal unlocked", "/portalUnlocked", 80.0),
                ("Reached town", "/reachedTown", 80.0),
            ],
        );
        ui.horizontal_wrapped(|ui| {
            if !class.is_empty() {
                fact(ui, "Class", class, accent);
            }
            if !mastery.is_empty() {
                fact(ui, "Mastery", mastery, accent);
            }
        });
    });
    if let Some(a) = le::passives(root) {
        panel(ui, "Passives", |ui| {
            let names: Vec<String> = sections(&a, class, root).into_iter().map(|(_, n)| n).collect();
            let level = cx.int("/level").unwrap_or(0);
            ui.label(trf("{0} points spent, {1} unspent.", &[&a.spent(), &cx.int(&format!("{}/unspentPoints", a.at)).unwrap_or(0)]));
            ui.weak(trf("The game gives one point a level from level 2 and up to 15 more for quests: at most {0} at this level.", &[&(level - 2 + 15).max(0)]));
            let secs = sections(&a, class, root);
            let pick = tabs(ui, "le_passive_part", &names);
            let section = secs.get(pick).map_or(0, |s| s.0);
            tree_editor(ui, cx, &a, Some(section), "le_passives");
        });
    }
    let skills = le::skills(root);
    if !skills.is_empty() {
        panel(ui, "Skills", |ui| {
            let names: Vec<String> = skills.iter().map(|(a, _)| a.tree.name.to_string()).collect();
            let (a, _) = &skills[tabs(ui, "le_skill", &names).min(skills.len() - 1)];
            ui.label(trf("{0} points spent, {1} unspent.", &[&a.spent(), &cx.int(&format!("{}/unspentPoints", a.at)).unwrap_or(0)]));
            ui.weak(tr("A specialised skill gets one point a skill level, up to level 20 without gear."));
            tree_editor(ui, cx, a, None, &format!("le_skill_{}", a.at));
        });
    }
    let items = le::items(root);
    if !items.is_empty() {
        panel(ui, "Items", |ui| items_panel(ui, cx, &items));
    }
}

/// The parts of the passive tree shown as tabs: the base class, the chosen mastery and any other
/// mastery that has points.
fn sections(a: &Alloc, class: &str, root: &Value) -> Vec<(u8, String)> {
    let masteries = le::class(root).map(|c| c.2).unwrap_or_default();
    (0..=3u8)
        .filter(|s| a.open.contains(s) || a.points.iter().any(|(id, _)| a.tree.node(*id).is_some_and(|n| n.section == *s)))
        .map(|s| (s, if s == 0 { class.to_string() } else { masteries.get(usize::from(s) - 1).map_or_else(String::new, |m| (*m).to_string()) }))
        .collect()
}

/// The nodes of one tree (one part of it when `section` is given), each with its points.
fn tree_editor(ui: &mut Ui, cx: &mut GameCtx, a: &Alloc, section: Option<u8>, id: &str) {
    if let Some(why) = a.locked {
        ui.weak(tr_any(why));
    }
    let ids = format!("{}/nodeIDs", a.at);
    let pts = format!("{}/nodePoints", a.at);
    if cx.modified(&ids) || cx.modified(&pts) {
        super::note_edited(ui);
    }
    // Points as the save had them, to mark changed nodes.
    let before = |n: u8| -> u8 {
        let b = |p: &str| cx.baseline.pointer(p).and_then(Value::as_array).map(|v| v.iter().map(|x| x.as_u64().unwrap_or(0) as u8).collect::<Vec<u8>>()).unwrap_or_default();
        b(&ids).iter().zip(b(&pts)).find(|(i, _)| **i == n).map_or(0, |(_, p)| p)
    };
    let mut nodes: Vec<&le::Node> = a.tree.nodes.iter().filter(|n| n.max > 0 && section.is_none_or(|s| n.section == s)).collect();
    nodes.sort_by_key(|n| (n.need, n.name));
    let root = cx.root;
    let mut change = None;
    egui::ScrollArea::vertical().show_list(ui, (id, "nodes"), 360.0, |ui| {
        egui::Grid::new((id, "grid")).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            ui.label(RichText::new(tr("Node")).strong());
            ui.label(RichText::new(tr("Points")).strong());
            ui.label(RichText::new(tr("Needs")).strong());
            ui.end_row();
            for n in nodes {
                let cur = a.pts(n.id);
                let c = if cur != before(n.id) { crate::theme::fg(ui, crate::theme::MODIFIED) } else if cur > 0 { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
                ui.label(RichText::new(n.name).color(c)); // i18n-ok: a node name from the game
                match a.range(n.id) {
                    Some((lo, hi)) if lo < hi => {
                        let mut v = cur;
                        let r = ui.add(egui::DragValue::new(&mut v).range(lo..=hi).speed(0.1).suffix(format!(" / {}", n.max)));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, n.name));
                        if v != cur {
                            change = Some((n.id, v));
                        }
                    }
                    _ => {
                        ui.label(format!("{cur} / {}", n.max)); // i18n-ok: numbers
                    }
                }
                // Any one link is enough: they are shown with " / " between them.
                let links: Vec<String> = n.reqs.iter().filter_map(|(r, p)| a.tree.node(*r).filter(|o| o.max > 0).map(|o| format!("{} {}", o.name, (*p).max(1)))).collect();
                let mut needs: Vec<String> = if links.is_empty() { vec![] } else { vec![links.join(" / ")] };
                if n.need > 0 {
                    needs.push(trf("{0} points in this part", &[&n.need]));
                }
                ui.weak(needs.join(", ")); // i18n-ok: node names from the game, or already translated
                ui.end_row();
            }
        });
    });
    if let Some((node, v)) = change {
        for (p, x) in a.set(root, node, v) {
            cx.set(&p, x);
        }
    }
    ui.weak(tr("A node can be raised once one of the nodes it links to has its points (and its part of the tree has enough); it can't drop below what the nodes taken after it need. Changing trees hasn't been tried in the game yet."));
}

fn items_panel(ui: &mut Ui, cx: &mut GameCtx, items: &[Item]) {
    let groups: [(&str, fn(&Item) -> bool); 3] = [("Equipped", |i| le::equipped(i.container)), ("Inventory", |i| i.container == 1), ("Other", |i| i.container != 1 && !le::equipped(i.container))];
    let groups: Vec<(&str, Vec<&Item>)> = groups.iter().map(|(n, f)| (*n, items.iter().filter(|i| f(i)).collect::<Vec<_>>())).filter(|(_, v)| !v.is_empty()).collect();
    let labels: Vec<String> = groups.iter().map(|(n, v)| format!("{} ({})", tr_any(n), v.len())).collect();
    let (_, shown) = &groups[tabs(ui, "le_items", &labels).min(groups.len() - 1)];
    let low: Vec<(usize, usize)> = shown.iter().filter(|it| it.editable()).flat_map(|it| it.rolls().into_iter().map(move |k| (it.index, k))).filter(|(i, k)| cx.can_edit(&le::byte_ptr(*i, *k)) && cx.int(&le::byte_ptr(*i, *k)).is_some_and(|v| v < ROLL_MAX)).collect();
    if ui
        .add_enabled(!low.is_empty(), egui::Button::new(tr("Max all rolls")))
        .on_hover_text(tr("Sets every implicit, affix and unique roll of the items listed here to the top of its range (the tiers stay as they are)."))
        .clicked()
    {
        for (i, k) in &low {
            cx.set(&le::byte_ptr(*i, *k), Value::from(ROLL_MAX));
        }
    }
    egui::ScrollArea::vertical().show_list(ui, "le_item_list", 420.0, |ui| {
        for it in shown {
            let edited = it.rolls().iter().chain(&it.fp).any(|k| cx.modified(&le::byte_ptr(it.index, *k)));
            if edited {
                super::note_edited(ui);
            }
            let rarity = it.rarity_name();
            let head = if rarity.is_empty() { format!("{}: {}", tr_any(le::container_name(it.container)), it.name()) } else { format!("{}: {}  ({})", tr_any(le::container_name(it.container)), it.name(), tr_any(rarity)) };
            let head = if edited { RichText::new(head).color(crate::theme::fg(ui, crate::theme::MODIFIED)) } else { RichText::new(head) };
            egui::CollapsingHeader::new(head).id_salt(("le_item", it.index)).show(ui, |ui| item_body(ui, cx, it)); // i18n-ok: an item name from the game
        }
    });
    if shown.iter().any(|it| !it.editable()) {
        ui.weak(tr("Items saved by newer game versions are only shown: their layout hasn't been checked against a real save yet."));
    }
    ui.weak(tr("A roll goes from 0 to 255 across the range its affix has at its tier: 255 is the top. Forging potential goes up to 63. Changing items hasn't been tried in the game yet."));
}

fn item_body(ui: &mut Ui, cx: &mut GameCtx, it: &Item) {
    let rolls = it.rolls();
    if rolls.is_empty() && it.fp.is_none() {
        ui.weak(tr("Nothing to change on this item."));
        return;
    }
    let edit = it.editable();
    if !edit {
        ui.weak(tr("This item was saved by a newer game version whose item layout hasn't been checked against a real save, so it is only shown."));
    }
    egui::Grid::new(("le_item_grid", it.index)).num_columns(2).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
        if let Some(k) = it.fp {
            // From version 4 on the top two bits hold the forging potential's kind.
            let keep = if it.version >= 4 { 0xC0 } else { 0 };
            ui.label(tr("Forging potential"));
            byte(ui, cx, &le::byte_ptr(it.index, k), le::FP_MAX, keep, edit, tr("Forging potential"));
            ui.end_row();
        }
        for (n, k) in it.implicits.iter().enumerate() {
            let name = trf("Implicit {0}", &[&(n + 1)]);
            ui.label(&name); // i18n-ok: translated above
            byte(ui, cx, &le::byte_ptr(it.index, *k), ROLL_MAX, 0, edit, &name);
            ui.end_row();
        }
        for (n, k) in it.unique_rolls.iter().enumerate() {
            let name = trf("Unique roll {0}", &[&(n + 1)]);
            ui.label(&name); // i18n-ok: translated above
            byte(ui, cx, &le::byte_ptr(it.index, *k), ROLL_MAX, 0, edit, &name);
            ui.end_row();
        }
        for a in &it.affixes {
            let name = format!("{} (T{})", le::affix_name(a.id).map_or_else(|| trf("Affix {0}", &[&a.id]), str::to_string), a.tier);
            ui.label(&name); // i18n-ok: an affix name from the game
            byte(ui, cx, &le::byte_ptr(it.index, a.roll), ROLL_MAX, 0, edit, &name);
            ui.end_row();
        }
    });
    if !edit {
        return;
    }
    let low: Vec<usize> = rolls.into_iter().filter(|k| cx.can_edit(&le::byte_ptr(it.index, *k)) && cx.int(&le::byte_ptr(it.index, *k)).is_some_and(|v| v < ROLL_MAX)).collect();
    if ui.add_enabled(!low.is_empty(), egui::Button::new(tr("Max rolls"))).clicked() {
        for k in low {
            cx.set(&le::byte_ptr(it.index, k), Value::from(ROLL_MAX));
        }
    }
}

/// An editor for one byte of an item, 0 to `max`, leaving the bits in `keep` as they are. A
/// value already outside that range, or on an item that isn't `edit`able, is only shown.
fn byte(ui: &mut Ui, cx: &mut GameCtx, p: &str, max: i64, keep: i64, edit: bool, name: &str) {
    let Some(raw) = cx.int(p) else { return };
    let mut v = raw & !keep;
    if !edit || !(0..=max).contains(&v) || !cx.can_edit(p) {
        ui.label(v.to_string()); // i18n-ok: a number
        return;
    }
    if cx.modified(p) {
        super::note_edited(ui);
    }
    let was = v;
    let r = ui.add(egui::DragValue::new(&mut v).range(0..=max).speed(0.5));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
    if v != was {
        cx.set(p, Value::from(v | (raw & keep)));
    }
}
