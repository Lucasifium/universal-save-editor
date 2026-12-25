//! ARK: Survival Evolved: survivors, tamed creatures and storage in a world, or one character's
//! points and engrams. See `fmt::ark`.

use super::screens2::filter_box;
use super::{columns, fact, fmt_num, hero, panel, GameCtx};
use crate::fmt::ark::{engrams, MOST_POINTS};
use crate::i18n::{tr, tr_any, trf, tx};
use crate::json_view::pointer_escape;
use crate::widgets::ListBox;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(86, 176, 158);
/// Creatures or boxes drawn at once; the filter narrows a big world down.
const ROWS_MAX: usize = 200;

/// The button's hover text (also in `crafting::about`).
pub const ABOUT: &str = tx("Raises every stack of wood, thatch, metal, hide and other plain materials to the game's stack size, in your inventory and in storage. Single pieces, Element and boss tributes are left alone.");

/// "1", "2"… under `base`, in number order.
pub(super) fn rows(cx: &GameCtx, base: &str) -> Vec<String> {
    let n = cx.get(base).and_then(Value::as_object).map_or(0, |m| m.len());
    (1..=n).map(|i| format!("{base}/{i}")).collect()
}

/// The items of everybody and everything that "Max crafting materials" is for.
fn materials<'a>(cx: &'a GameCtx) -> impl Iterator<Item = (String, &'a Value)> + 'a {
    let holders = ["/Survivors", "/Storage"].into_iter().flat_map(|b| cx.get(b).and_then(Value::as_object).into_iter().flatten().map(move |(n, h)| (b, n, h)));
    let held = holders.flat_map(|(b, n, h)| h.get("Items").and_then(Value::as_object).into_iter().flatten().map(move |(k, i)| (b, n, k, i)));
    held.filter(|(.., i)| i.get("Material").is_some()).map(|(b, n, k, i)| (format!("{b}/{n}/Items/{k}/Amount"), i))
}

/// How many material stacks aren't full; `None` with no materials at all.
fn low_stacks(cx: &GameCtx) -> Option<usize> {
    let low = |i: &Value| usize::from(i.get("Amount").and_then(Value::as_i64) < i.get("Stack").and_then(Value::as_i64));
    materials(cx).filter(|(p, _)| cx.can_edit(p)).map(|(_, i)| low(i)).reduce(|a, b| a + b)
}

/// What one of them holds: name, path of the amount.
fn items(cx: &GameCtx, holder: &str) -> Vec<(String, String)> {
    let all = cx.get(&format!("{holder}/Items")).and_then(Value::as_object).into_iter().flatten();
    let mut list: Vec<(String, String)> = all.filter_map(|(k, i)| Some((tr_any(i.get("Item")?.as_str()?).to_string(), format!("{holder}/Items/{k}/Amount")))).collect();
    list.sort();
    list
}

/// The material stacks "Max crafting materials" raises.
pub fn material_stacks(cx: &GameCtx) -> Vec<super::crafting::Stack> {
    let one = |(p, i): (String, &Value)| {
        let stack = super::crafting::Stack { name: i.get("Item")?.as_str()?.to_string(), have: i.get("Amount")?.as_i64()?, cap: i.get("Stack")?.as_i64()?, paths: vec![p], create: vec![] };
        cx.can_edit(&stack.paths[0]).then_some(stack)
    };
    materials(cx).filter_map(one).collect()
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    if cx.get("/Character").is_some() {
        return character(ui, cx);
    }
    let survivors = rows(cx, "/Survivors");
    let (creatures, boxes) = (rows(cx, "/Creatures"), rows(cx, "/Storage"));
    let map = cx.text("/World/Map").unwrap_or_default();
    hero(ui, ACCENT, "ARK: Survival Evolved", &map, |ui| {
        for (label, n) in [(tx("Survivors"), survivors.len()), (tx("Tamed creatures"), creatures.len()), (tx("Storage"), boxes.len())] {
            fact(ui, label, &fmt_num(n as f64), ACCENT);
        }
    });
    super::crafting::button_later(super::Game::Ark, low_stacks(cx), ui, cx);
    panel(ui, "Survivors", |ui| {
        for p in &survivors {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(cx.text(&format!("{p}/Name")).unwrap_or_default()).strong());
                ui.weak(trf("Level {0}", &[&cx.int(&format!("{p}/Level")).unwrap_or(1)]));
            });
            points(ui, cx, &format!("{p}/Points"));
            ui.add_space(8.0);
        }
        ui.weak(tr("Levels put into each stat. Your level stays the same. LocalPlayer.arkprofile keeps its own copy, used when you respawn."));
    });
    panel(ui, "Inventory", |ui| {
        if cx.get("/New items").is_some() {
            super::add_to_slots(ui, cx, "ark_add");
            if survivors.len() > 1 {
                ui.weak(trf("New items go to {0}.", &[&cx.text("/Survivors/1/Name").unwrap_or_default()]));
            }
        }
        for p in &survivors {
            let held = items(cx, p);
            if held.is_empty() {
                continue;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(cx.text(&format!("{p}/Name")).unwrap_or_default()).strong());
            grid(ui, cx, p, held);
        }
    });
    if !creatures.is_empty() {
        panel(ui, "Creatures", |ui| {
            let title = |cx: &GameCtx, p: &str| {
                let species = cx.text(&format!("{p}/Species")).unwrap_or_default();
                let species = tr_any(&species).to_string();
                cx.text(&format!("{p}/Name")).map_or_else(|| species.clone(), |n| format!("{n} ({species})"))
            };
            list(ui, cx, "ark_creatures", &tr("creature name"), &creatures, |cx, p, _| title(cx, p), creature);
        });
    }
    if !boxes.is_empty() {
        panel(ui, "Storage", |ui| {
            let title = |cx: &GameCtx, p: &str, n: usize| {
                let kind = cx.text(&format!("{p}/Box")).unwrap_or_default();
                let kind = tr_any(&kind).to_string();
                cx.text(&format!("{p}/Name")).map_or_else(|| format!("{}. {kind}", n + 1), |n| format!("{n} ({kind})"))
            };
            list(ui, cx, "ark_boxes", &tr("box or item name"), &boxes, title, |ui, cx, p| {
                let held = items(cx, p);
                grid(ui, cx, p, held);
            });
        });
    }
}

fn grid(ui: &mut Ui, cx: &mut GameCtx, id: &str, held: Vec<(String, String)>) {
    let held: Vec<(String, String, f32)> = held.into_iter().map(|(n, p)| (n, p, 80.0)).collect();
    cx.value_grid(ui, ("ark_items", id), &held);
}

/// A filter and one fold for each of `all`, the first one open.
fn list(ui: &mut Ui, cx: &mut GameCtx, id: &str, hint: &str, all: &[String], title: impl Fn(&GameCtx, &str, usize) -> String, body: impl Fn(&mut Ui, &mut GameCtx, &str)) {
    let q = filter_box(ui, id, hint);
    let mut found: Vec<(&String, String)> = vec![];
    for (n, p) in all.iter().enumerate() {
        let t = title(cx, p, n);
        if q.is_empty() || t.to_lowercase().contains(&q) || items(cx, p).iter().any(|i| i.0.to_lowercase().contains(&q)) {
            found.push((p, t));
        }
    }
    if found.is_empty() {
        ui.weak(tr("Nothing matches the filter."));
        return;
    }
    if found.len() > ROWS_MAX {
        ui.weak(trf("Showing {0} of {1}; type in the filter to find the rest.", &[&ROWS_MAX, &found.len()]));
        found.truncate(ROWS_MAX);
    }
    egui::ScrollArea::vertical().show_list(ui, id, 560.0, |ui| {
        ui.set_width(ui.available_width());
        for (i, (p, t)) in found.iter().enumerate() {
            egui::CollapsingHeader::new(t).id_salt((id, p)).default_open(i == 0).show(ui, |ui| body(ui, cx, p));
        }
    });
}

fn points(ui: &mut Ui, cx: &mut GameCtx, base: &str) {
    let all: Vec<String> = cx.get(base).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default();
    columns(ui, 520.0, all.len(), |ui, i| {
        // cap: 254, each stat's levels are kept in one byte and the game breaks past 255.
        cx.capped_attribute(ui, &all[i], &format!("{base}/{}", pointer_escape(&all[i])), MOST_POINTS as f64, ACCENT);
    });
}

fn creature(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    let wild = cx.get(&format!("{p}/Wild levels")).and_then(Value::as_object).into_iter().flatten().filter_map(|(_, n)| n.as_i64());
    let level = cx.int(&format!("{p}/Other levels")).unwrap_or(1) + wild.sum::<i64>();
    fact(ui, "Level", &level.to_string(), ACCENT);
    let imprint = format!("{p}/Imprint");
    if cx.get(&imprint).is_some() {
        // cap: 100 percent is a full imprint.
        cx.capped_attribute(ui, "Imprint (%)", &imprint, 100.0, ACCENT);
    }
    for part in [tx("Wild levels"), tx("Tamed levels")] {
        ui.add_space(4.0);
        ui.label(RichText::new(tr_any(part)).strong());
        points(ui, cx, &format!("{p}/{part}"));
    }
    let held = items(cx, p);
    if !held.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Inventory")).strong());
        grid(ui, cx, p, held);
    }
}

fn character(ui: &mut Ui, cx: &mut GameCtx) {
    let name = cx.text("/Character/Name").filter(|n| !n.is_empty()).unwrap_or_else(|| "ARK: Survival Evolved".into());
    hero(ui, ACCENT, &name, "ARK: Survival Evolved", |ui| {
        fact(ui, "Level", &cx.int("/Character/Level").unwrap_or(1).to_string(), ACCENT);
        if let Some(xp) = cx.num("/Character/Experience") {
            fact(ui, "Experience", &fmt_num(xp), ACCENT);
        }
        cx.tile(ui, "Total engram points", "/Engram points", ACCENT);
    });
    panel(ui, "Survivors", |ui| {
        points(ui, cx, "/Points");
        ui.weak(tr("Levels put into each stat. Your level stays the same. The world file has its own copy for as long as you're alive there."));
    });
    let open: Vec<(usize, String)> = engrams()
        .iter()
        .enumerate()
        .map(|(n, e)| (n, format!("/Engrams/{}/{}", pointer_escape(e.group), pointer_escape(e.name))))
        .filter(|(_, p)| cx.get(p).is_some())
        .collect();
    let left: Vec<String> = open.iter().filter(|(_, p)| !cx.flag(p)).map(|(_, p)| p.clone()).collect();
    if super::quick_action(ui, tr("Learn every engram"), tr("Learns every engram that is bought with points, for all maps. Tek engrams still come from bosses."), !left.is_empty(), tr("Every engram is learned.")) {
        left.into_iter().for_each(|p| cx.set(&p, true.into()));
    }
    panel(ui, "Engrams", |ui| {
        ui.label(trf("{0} learned", &[&cx.int("/Engrams learned").unwrap_or(0)]));
        if open.is_empty() {
            ui.weak(tr("Every engram is learned."));
            return;
        }
        ui.weak(tr("Tick the ones to learn. The total above is every point earned; what learned engrams cost is not taken off it."));
        let q = filter_box(ui, "ark_engrams", &tr("engram name"));
        let mut group = "";
        let mut lists: Vec<(&str, Vec<&(usize, String)>)> = vec![];
        for o in open.iter().filter(|(n, _)| q.is_empty() || tr_any(engrams()[*n].name).to_lowercase().contains(&q)) {
            if engrams()[o.0].group != group {
                group = engrams()[o.0].group;
                lists.push((group, vec![]));
            }
            lists.last_mut().into_iter().for_each(|l| l.1.push(o));
        }
        lists.sort_by_key(|l| l.0 != "Base game");
        if lists.is_empty() {
            ui.weak(tr("Nothing matches the filter."));
        }
        egui::ScrollArea::vertical().show_list(ui, "ark_engrams", 560.0, |ui| {
            ui.set_width(ui.available_width());
            for (group, all) in &lists {
                egui::CollapsingHeader::new(format!("{} ({})", tr_any(group), all.len())).id_salt(("ark_engram", *group)).default_open(*group == "Base game" || !q.is_empty()).show(ui, |ui| {
                    columns(ui, 250.0, all.len(), |ui, i| {
                        let (n, p) = all[i];
                        let e = &engrams()[*n];
                        let mut on = cx.flag(p);
                        let r = ui.checkbox(&mut on, tr_any(e.name)).on_hover_text(trf("Level {0}, {1} points", &[&e.level, &e.points]));
                        if r.changed() {
                            cx.set(p, on.into());
                        }
                    });
                });
            }
        });
    });
}
