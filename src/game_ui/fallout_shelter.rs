//! Fallout Shelter: the boxes waiting to be opened, what is in storage by name, what each
//! dweller wears and the recipes known.

use super::catalog::{self, Catalog, Row};
use super::unlocks::{ticks, Thing, Ticks};
use super::{panel, GameCtx};
use crate::i18n::{tr, tx};
use crate::widgets::{choice_editor_named, ListBox as _};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

const STORE: &str = "/vault/inventory/items";
const BOXES: &str = "/vault/LunchBoxesByType";
const PEOPLE: &str = "/dwellers/dwellers";
/// The game's own limit isn't known. Every item and box takes room of its own in the save.
const MOST: i64 = 99_999;

struct Item {
    /// `Weapon`, `Outfit` or `Junk`, as the save writes it.
    kind: &'static str,
    id: &'static str,
    name: &'static str,
    /// `m`, `f` or nothing when anyone can wear it.
    sex: &'static str,
    /// Its number in the Survival Guide.
    code: &'static str,
    recipe: bool,
    free: bool,
}

fn items() -> &'static [Item] {
    static ALL: std::sync::OnceLock<Vec<Item>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        catalog::table(crate::packed_text!("game_ui/ids/fallout_shelter.tsv"))
            .into_iter()
            .map(|f| Item {
                kind: match f[0] {
                    "W" => "Weapon",
                    "O" => "Outfit",
                    _ => "Junk",
                },
                id: f[1],
                name: f[2],
                sex: f[3],
                code: f[4],
                recipe: f[5] == "r",
                free: f[6] == "+",
            })
            .collect()
    })
}

fn holds(e: &Value, kind: &str, id: &str) -> bool {
    e["type"] == kind && e["id"] == id
}

/// The stored items with exactly `n` of one: extra ones are taken from the end, new ones go last.
fn with_count(all: &[Value], kind: &str, id: &str, n: usize) -> Vec<Value> {
    let mut kept = 0;
    let mut out: Vec<Value> = all
        .iter()
        .filter(|e| {
            if !holds(e, kind, id) {
                return true;
            }
            kept += 1;
            kept <= n
        })
        .cloned()
        .collect();
    out.extend((kept..n).map(|_| json!({"id": id, "hasBeenAssigned": false, "hasRandonWeaponBeenAssigned": false, "type": kind})));
    out
}

/// The Survival Guide list a kind of item is ticked off in.
fn guide(kind: &str) -> &'static str {
    match kind {
        "Weapon" => "/survivalW/weapons",
        "Outfit" => "/survivalW/outfits",
        _ => "/survivalW/junk",
    }
}

/// The guide marks everything that ever entered the vault: `N` and its number when it is new.
fn note_in_guide(cx: &mut GameCtx, it: &Item) {
    let p = guide(it.kind);
    let Some(list) = cx.get(p).and_then(Value::as_array) else { return };
    if it.code.is_empty() || list.iter().any(|e| e.as_str().and_then(|s| s.get(1..)) == Some(it.code)) {
        return;
    }
    let mut next = list.clone();
    next.push(format!("N{}", it.code).into());
    cx.set(p, Value::Array(next));
}

fn storage(ui: &mut Ui, cx: &mut GameCtx) {
    let empty = vec![];
    let Some(all) = cx.get(STORE).and_then(Value::as_array).cloned() else { return };
    let was = cx.baseline.pointer(STORE).and_then(Value::as_array).unwrap_or(&empty);
    let count = |list: &[Value]| {
        let mut n = std::collections::HashMap::<(String, String), i64>::new();
        for e in list {
            *n.entry((e["type"].as_str().unwrap_or_default().into(), e["id"].as_str().unwrap_or_default().into())).or_default() += 1;
        }
        n
    };
    let (now, before) = (count(&all), count(was));
    let rows: Vec<Row> = items()
        .iter()
        .map(|i| {
            let key = (i.kind.to_string(), i.id.to_string());
            Row {
                name: i.name.into(),
                group: ["Weapon", "Outfit", "Junk"].iter().position(|k| *k == i.kind).unwrap_or(0),
                count: now.get(&key).copied().unwrap_or(0),
                was: before.get(&key).copied().unwrap_or(0),
                free: i.free,
                most: MOST,
            }
        })
        .collect();
    panel(ui, tr("Storage"), |ui| {
        let c = Catalog {
            id: "fos_store",
            groups: &[tx("Weapons"), tx("Outfits"), tx("Junk")],
            rows: &rows,
            note: tr("Build enough storage rooms for what you add. While storage is over its limit, new finds can't be collected."),
        };
        if let Some((i, n)) = catalog::show(ui, &c) {
            let it = &items()[i];
            let next = with_count(&all, it.kind, it.id, n.max(0) as usize);
            let next = catalog::settled(cx, STORE, next);
            cx.set(STORE, next);
            if n > rows[i].count {
                note_in_guide(cx, it);
            }
        }
    });
}

/// The kinds of box, by the number the save gives them.
const BOX_KINDS: [(&str, i64); 3] = [(tx("Lunchboxes"), 0), (tx("Mr. Handy boxes"), 1), (tx("Pet carriers"), 2)];

/// Boxes in order of kind, with `n` of `kind`.
fn with_boxes(list: &[Value], kind: i64, n: usize) -> Vec<Value> {
    let mut out: Vec<i64> = list.iter().filter_map(Value::as_i64).filter(|k| *k != kind).collect();
    out.extend(std::iter::repeat_n(kind, n));
    out.sort_unstable();
    out.into_iter().map(Value::from).collect()
}

fn boxes(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(list) = cx.get(BOXES).and_then(Value::as_array).cloned() else { return };
    if cx.get("/vault/LunchBoxesCount").is_none() {
        return;
    }
    panel(ui, tr("Boxes to open"), |ui| {
        super::row_columns(ui, 300.0, BOX_KINDS.len(), |ui, range, col| {
            egui::Grid::new(("fos_boxes", col)).num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                for &(name, kind) in &BOX_KINDS[range] {
                    let was = list.iter().filter(|v| v.as_i64() == Some(kind)).count();
                    let mut now = was;
                    ui.label(tr(name));
                    let r = crate::number_input::drag_sized(ui, [90.0, ui.spacing().interact_size.y], crate::number_input::drag_value(&mut now).range(0..=MOST as usize).clamp_existing_to_range(false).speed(0.2));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, tr(name)));
                    if now != was {
                        let next = catalog::settled(cx, BOXES, with_boxes(&list, kind, now));
                        let n = next.as_array().map_or(0, Vec::len);
                        cx.set(BOXES, next);
                        cx.set("/vault/LunchBoxesCount", n.into());
                    }
                    ui.end_row();
                }
            });
        });
    });
}

static BARE_HANDS: &str = "Fist";

fn wearable(i: &Item, sex: &str) -> bool {
    (i.free || i.id == BARE_HANDS) && (i.sex.is_empty() || i.sex == sex)
}

/// Names of the weapons and the outfits, each for a man and for a woman.
fn choices() -> &'static [[Vec<String>; 2]; 2] {
    static ALL: std::sync::OnceLock<[[Vec<String>; 2]; 2]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        ["Weapon", "Outfit"].map(|kind| {
            ["m", "f"].map(|sex| {
                let mut names: Vec<String> = items().iter().filter(|i| i.kind == kind && wearable(i, sex)).map(|i| i.name.to_string()).collect();
                names.sort_unstable();
                names
            })
        })
    })
}

fn gear(ui: &mut Ui, cx: &mut GameCtx) {
    let n = cx.get(PEOPLE).and_then(Value::as_array).map_or(0, Vec::len);
    let names: Vec<String> = (0..n).map(|i| ["name", "lastName"].iter().filter_map(|k| cx.text(&format!("{PEOPLE}/{i}/{k}"))).collect::<Vec<_>>().join(" ")).collect();
    let dressed: Vec<usize> = (0..n).filter(|i| cx.get(&format!("{PEOPLE}/{i}/equipedWeapon/id")).is_some() && cx.get(&format!("{PEOPLE}/{i}/equipedOutfit/id")).is_some()).collect();
    if dressed.is_empty() {
        return;
    }
    let of = |kind: &str, sex: &str| &choices()[usize::from(kind == "Outfit")][usize::from(sex == "f")];
    panel(ui, tr("Dwellers' weapons and outfits"), |ui| {
        let q = super::simple::filter(ui, "fos_gear", dressed.len());
        let shown: Vec<usize> = dressed.into_iter().filter(|&i| q.is_empty() || names[i].to_lowercase().contains(&q)).collect();
        egui::ScrollArea::both().show_list(ui, "fos_gear_list", 420.0, |ui| {
            egui::Grid::new("fos_gear_grid").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                super::grid_head(ui, tr("Dweller"));
                super::grid_head(ui, tr("Weapon"));
                super::grid_head(ui, tr("Outfit"));
                ui.end_row();
                for i in shown {
                    ui.label(&names[i]); // i18n-ok: a person's name
                    // The game writes 1 for a woman and 2 for a man.
                    let sex = if cx.int(&format!("{PEOPLE}/{i}/gender")) == Some(1) { "f" } else { "m" };
                    for (kind, slot) in [("Weapon", "equipedWeapon"), ("Outfit", "equipedOutfit")] {
                        let p = format!("{PEOPLE}/{i}/{slot}/id");
                        let id = cx.text(&p).unwrap_or_default();
                        let now = items().iter().find(|k| k.kind == kind && k.id == id).map_or(id.as_str(), |k| k.name);
                        let choices = of(kind, sex);
                        if let Some(Value::String(pick)) = choice_editor_named(ui, &p, now, choices, 230.0, &names[i]) {
                            if let Some(k) = items().iter().find(|k| k.kind == kind && k.name == pick && wearable(k, sex)) {
                                cx.set(&p, k.id.into());
                                note_in_guide(cx, k);
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("The new piece takes the place of the old one, which doesn't go back to storage."));
    });
}

fn recipes(ui: &mut Ui, cx: &mut GameCtx) {
    static KNOWN: std::sync::OnceLock<Vec<Thing>> = std::sync::OnceLock::new();
    let things = KNOWN.get_or_init(|| items().iter().filter(|i| i.recipe).map(|i| (Value::from(i.id), i.name.to_string(), usize::from(i.kind == "Outfit"))).collect());
    let t = Ticks { title: tr("Recipes"), key: "survivalW/recipes", also: None, things, sets: &[tx("Weapons"), tx("Outfits")], fixed: "", note: tr("Crafting still needs the junk and the right workshop level.") };
    ticks(ui, cx, &t, &[true, true], Some((tr("Unlock all recipes"), tr("Adds every weapon and outfit recipe you don't have yet."))));
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    boxes(ui, cx);
    storage(ui, cx);
    gear(ui, cx);
    recipes(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_table_is_whole() {
        let mut seen = std::collections::HashSet::new();
        for i in items() {
            assert!(seen.insert((i.kind, i.id)), "{} twice", i.id);
            assert!(!i.name.is_empty() && ["", "m", "f"].contains(&i.sex), "{}", i.id);
        }
        let mut names = std::collections::HashSet::new();
        assert!(items().iter().filter(|i| i.free).all(|i| names.insert((i.kind, i.name))));
        assert_eq!(items().len(), 491);
    }

    #[test]
    fn storage_grows_at_the_end_and_shrinks_from_it() {
        let old = json!([
            {"id": "Camera", "hasBeenAssigned": true, "hasRandonWeaponBeenAssigned": false, "type": "Junk"},
            {"id": "Pistol", "hasBeenAssigned": false, "hasRandonWeaponBeenAssigned": false, "type": "Weapon"},
            {"id": "Camera", "hasBeenAssigned": false, "hasRandonWeaponBeenAssigned": false, "type": "Junk"}
        ]);
        let old = old.as_array().unwrap();
        let less = with_count(old, "Junk", "Camera", 1);
        assert_eq!(less, old[..2]);
        let more = with_count(old, "Junk", "Camera", 3);
        assert_eq!((more.len(), &more[..3], &more[3]), (4, &old[..], &old[2]));
        assert_eq!(more[3].to_string(), old[2].to_string());
    }

    #[test]
    fn boxes_stay_in_order_of_kind() {
        assert_eq!(with_boxes(&[json!(0), json!(2), json!(3)], 1, 2), [json!(0), json!(1), json!(1), json!(2), json!(3)]);
        assert_eq!(with_boxes(&[json!(0), json!(0), json!(2)], 0, 1), [json!(0), json!(2)]);
    }
}
