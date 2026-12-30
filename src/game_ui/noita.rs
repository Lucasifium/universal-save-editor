//! Noita's `player.xml`: gold and health, the wands with their spells, the spells in the bag, and
//! what the flasks and pouches hold.

use super::{hero, note_edited, panel, quick_action, row_columns, row_grid, tabs, GameCtx};
use crate::fmt::noita_names::{Spell, KINDS, LIQUIDS, PASSIVE, POWDERS, SPELLS};
use crate::i18n::tr;
use crate::widgets::{self, ListBox};
use eframe::egui::{self, Color32, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(180, 60, 200);

const MONEY: &str = "/Entity/WalletComponent/@money";
const HP: &str = "/Entity/DamageModelComponent/@hp";
const MAX_HP: &str = "/Entity/DamageModelComponent/@max_hp";

/// What the game stores for a spell with unlimited uses.
const UNLIMITED: i64 = -1;

const STATS: [(&str, &str); 8] = [
    ("Mana max", "@mana_max"),
    ("Mana", "@mana"),
    ("Mana charge speed", "@mana_charge_speed"),
    ("Capacity (spell slots)", "gun_config/@deck_capacity"),
    ("Spells per cast", "gun_config/@actions_per_round"),
    ("Recharge time (frames)", "gun_config/@reload_time"),
    ("Cast delay (frames)", "gunaction_config/@fire_rate_wait"),
    ("Spread (degrees)", "gunaction_config/@spread_degrees"),
];

pub fn looks(v: &Value) -> bool {
    v.pointer(MONEY).is_some() && v.pointer(HP).is_some()
}

fn text<'a>(v: &'a Value, p: &str) -> &'a str {
    v.pointer(p).and_then(Value::as_str).unwrap_or_default()
}

fn tagged(v: &Value, tag: &str) -> bool {
    text(v, "/@tags").split(',').any(|t| t == tag)
}

/// The entities inside `base` that `keep` accepts, with their pointers.
fn entities(root: &Value, base: &str, keep: impl Fn(&Value) -> bool) -> Vec<String> {
    let list = format!("{base}/Entity");
    let all = root.pointer(&list).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    all.iter().enumerate().filter(|(_, e)| keep(e)).map(|(n, _)| format!("{list}/{n}")).collect()
}

/// One of the player's two inventories by its name.
fn inventory(root: &Value, name: &str) -> Option<String> {
    entities(root, "/Entity", |e| text(e, "/@name") == name).into_iter().next()
}

fn is_card(e: &Value) -> bool {
    e.pointer("/ItemActionComponent/@action_id").is_some() && e.pointer("/ItemComponent").is_some()
}

fn spell(id: &str) -> Option<&'static Spell> {
    SPELLS.iter().find(|s| s.id == id)
}

/// The elements at `at` with their pointers: a lone one is there as itself, several as a list.
fn one_or_many(root: &Value, at: String) -> Vec<(String, &Value)> {
    match root.pointer(&at) {
        Some(Value::Array(a)) => a.iter().enumerate().map(|(n, v)| (format!("{at}/{n}"), v)).collect(),
        Some(v @ Value::Object(_)) => vec![(at, v)],
        _ => vec![],
    }
}

/// Every value that makes card `p` the spell `to`: its action, its two pictures and a fresh card's uses.
fn swap(root: &Value, p: &str, to: &Spell) -> Vec<(String, Value)> {
    let mut out = vec![(format!("{p}/ItemActionComponent/@action_id"), Value::from(to.id)), (format!("{p}/ItemComponent/@uses_remaining"), Value::from(to.uses))];
    for (at, s) in one_or_many(root, format!("{p}/SpriteComponent")) {
        let has = |tag: &str| text(s, "/@_tags").split(',').any(|t| t == tag);
        let at = format!("{at}/@image_file");
        if has("item_identified") {
            out.push((at, Value::from(format!("data/ui_gfx/gun_actions/{}.png", to.icon))));
        } else if has("item_bg") {
            out.push((at, Value::from(format!("data/ui_gfx/inventory/item_bg_{}.png", KINDS[to.kind as usize]))));
        }
    }
    out
}

/// An on/off value the file writes as 0 or 1.
fn flag(ui: &mut Ui, cx: &mut GameCtx, p: &str, label: &str, spoken: &str) {
    let Some(was) = cx.int(p) else {
        ui.weak("\u{2013}");
        return;
    };
    let mut on = was != 0;
    if cx.modified(p) {
        note_edited(ui);
    }
    let r = ui.add_enabled(cx.can_edit(p), egui::Checkbox::new(&mut on, label));
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, was != 0, spoken));
    if on != (was != 0) {
        cx.set(p, Value::from(i64::from(on)));
    }
}

/// The spell cards at `cards`, one row each in the order of their slots.
fn spells(ui: &mut Ui, cx: &mut GameCtx, id: &str, cards: &[String], wand: bool) {
    // A card keeps the row of the slot it had when the save was opened.
    let mut cards: Vec<(i64, &String)> =
        cards.iter().map(|p| (cx.baseline.pointer(&format!("{p}/ItemComponent/@inventory_slot.x")).and_then(Value::as_i64).unwrap_or(0), p)).collect();
    cards.sort_by_key(|c| c.0);
    let names: Vec<String> = SPELLS.iter().filter(|s| s.kind != PASSIVE).map(|s| s.name.to_string()).collect();
    let out = egui::ScrollArea::both().show_list(ui, id, 420.0, |ui| {
        egui::Grid::new((id, "grid")).num_columns(if wand { 4 } else { 3 }).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            let mut heads = vec![tr("Slot"), tr("Spell"), tr("Uses left (-1: unlimited)")];
            if wand {
                heads.push(tr("Always cast"));
            }
            widgets::header_row(ui, id, heads);
            for (slot, p) in &cards {
                ui.label((slot + 1).to_string());
                let action = format!("{p}/ItemActionComponent/@action_id");
                let current = cx.text(&action).unwrap_or_default();
                let name = spell(&current).map_or(current.as_str(), |s| s.name).to_string();
                let picked = ui.horizontal(|ui| {
                    if cx.modified(&action) {
                        note_edited(ui);
                    }
                    if spell(&current).is_some_and(|s| s.kind == PASSIVE) {
                        ui.label(&name); // i18n-ok: the game's own name
                        return None;
                    }
                    widgets::choice_editor_named(ui, &format!("{id}{p}"), &name, &names, 240.0, tr("Spell"))
                });
                let to = picked.inner.and_then(|v| SPELLS.iter().find(|s| s.kind != PASSIVE && Some(s.name) == v.as_str()));
                if let Some(to) = to.filter(|s| s.id != current) {
                    for (at, v) in swap(cx.root, p, to) {
                        cx.set(&at, v);
                    }
                }
                ui.horizontal(|ui| cx.editor_named(ui, &format!("{p}/ItemComponent/@uses_remaining"), 60.0, &format!("{name}, {}", tr("Uses left"))));
                if wand {
                    flag(ui, cx, &format!("{p}/ItemComponent/@permanently_attached"), "", &format!("{name}, {}", tr("Always cast")));
                }
                ui.end_row();
            }
        });
    });
    widgets::sticky_headers(ui, id, out.inner_rect);
}

fn wands(ui: &mut Ui, cx: &mut GameCtx, quick: &str) {
    let list = entities(cx.root, quick, |e| tagged(e, "wand"));
    if list.is_empty() {
        return;
    }
    panel(ui, "Wands", |ui| {
        let names: Vec<String> = list.iter().enumerate().map(|(n, p)| format!("{}. {}", n + 1, cx.text(&format!("{p}/AbilityComponent/@ui_name")).unwrap_or_default())).collect();
        let w = &list[tabs(ui, "noita_wand", &names)];
        let rows: Vec<(&str, String)> = STATS.iter().map(|(l, k)| (*l, format!("{w}/AbilityComponent/{k}"))).filter(|r| cx.get(&r.1).is_some()).collect();
        grid(ui, cx, "noita_wand_stats", &rows);
        flag(ui, cx, &format!("{w}/AbilityComponent/gun_config/@shuffle_deck_when_empty"), tr("Shuffle"), tr("Shuffle"));
        ui.add_space(6.0);
        let cards = entities(cx.root, w, is_card);
        if cards.is_empty() {
            ui.weak(tr("This wand has no spells."));
        } else {
            spells(ui, cx, "noita_wand_spells", &cards, true);
        }
        ui.weak(tr("Keep the capacity at least as high as the last slot in use. A spell set to always cast goes off with every shot and uses up one of these slots: the game shows the capacity without them."));
    });
}

fn grid(ui: &mut Ui, cx: &mut GameCtx, id: &str, rows: &[(&str, String)]) {
    row_columns(ui, 300.0, rows.len(), |ui, range, col| {
        row_grid(ui, (id, col), [14.0, 4.0], 90.0).show(ui, |ui| {
            for (label, p) in &rows[range] {
                cx.grid_row(ui, label, p, 90.0);
            }
        });
    });
}

/// `(pointer, holds a liquid)` of every material in the flasks and pouches of the quick slots.
fn contents(root: &Value, quick: &str) -> Vec<(String, bool)> {
    let mut out = vec![];
    for p in entities(root, quick, |e| e.pointer("/MaterialInventoryComponent").is_some() && !tagged(e, "wand")) {
        let flask = root.pointer(&p).is_some_and(|e| tagged(e, "potion"));
        let at = format!("{p}/MaterialInventoryComponent/count_per_material_type/Material");
        out.extend(one_or_many(root, at).into_iter().map(|(p, _)| (p, flask)));
    }
    out
}

fn flasks(ui: &mut Ui, cx: &mut GameCtx, quick: &str) {
    let list = contents(cx.root, quick);
    if list.is_empty() {
        return;
    }
    let before = cx.edits.len();
    panel(ui, "Flasks and pouches", |ui| {
        super::row_columns(ui, 500.0, list.len(), |ui, range, col| {
            egui::Grid::new(("noita_flasks", col)).num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                widgets::header_row(ui, "noita_flasks", [tr("Container"), tr("Material"), tr("Amount")]);
                for (p, flask) in &list[range] {
                    ui.label(if *flask { tr("Flask") } else { tr("Powder pouch") });
                    let table = if *flask { LIQUIDS } else { POWDERS };
                    let at = format!("{p}/@material");
                    let current = cx.text(&at).unwrap_or_default();
                    let name = table.iter().find(|m| m.0 == current).map_or(current.as_str(), |m| m.1).to_string();
                    let names: Vec<String> = table.iter().map(|m| m.1.to_string()).collect();
                    let picked = ui.horizontal(|ui| {
                        if cx.modified(&at) {
                            note_edited(ui);
                        }
                        widgets::choice_editor_named(ui, p, &name, &names, 220.0, tr("Material"))
                    });
                    if let Some(m) = picked.inner.and_then(|v| table.iter().find(|m| Some(m.1) == v.as_str())) {
                        cx.set(&at, Value::from(m.0));
                    }
                    ui.horizontal(|ui| cx.editor_named(ui, &format!("{p}/@count"), 70.0, &format!("{name}, {}", tr("Amount"))));
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("A full flask or pouch holds 1000."));
    });
    keep_tally(cx, before);
}

/// A container also keeps how much it holds in all: it moves with the amounts changed from
/// `from` on in the edits.
fn keep_tally(cx: &mut GameCtx, from: usize) {
    let mut tallies: Vec<(String, i64)> = vec![];
    for (ptr, v) in &cx.edits[from..] {
        let Some((entity, _)) = ptr.split_once("/MaterialInventoryComponent/").filter(|_| ptr.ends_with("/@count")) else { continue };
        let at = format!("{entity}/MaterialSuckerComponent/@mAmountUsed");
        let (Some(had), Some(was), Some(now)) = (cx.int(&at), cx.int(ptr), v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))) else { continue };
        match tallies.iter_mut().find(|t| t.0 == at) {
            Some(t) => t.1 = t.1.saturating_add(now.saturating_sub(was)),
            None => tallies.push((at, had.saturating_add(now.saturating_sub(was)))),
        }
    }
    for (at, total) in tallies {
        let text = cx.get(&at).is_some_and(Value::is_string);
        cx.set(&at, if text { Value::from(total.to_string()) } else { Value::from(total) });
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let quick = inventory(cx.root, "inventory_quick");
    let bag = inventory(cx.root, "inventory_full");
    hero(ui, ACCENT, "Noita", "player.xml from the save00 folder. Close the game first.", |ui| {
        cx.tile(ui, "Gold", MONEY, ACCENT);
        cx.tile(ui, "Health (stored)", HP, ACCENT);
        cx.tile(ui, "Max health (stored)", MAX_HP, ACCENT);
    });
    let hurt = cx.num(HP).zip(cx.num(MAX_HP)).is_some_and(|(h, m)| h < m);
    if quick_action(ui, tr("Heal fully"), tr("Sets health to the maximum."), hurt && cx.can_edit(HP), tr("Health is already full.")) {
        if let Some(v) = cx.get(MAX_HP).cloned() {
            cx.set(HP, v);
        }
    }
    let mut limited = vec![];
    for holder in quick.iter().flat_map(|q| entities(cx.root, q, |e| tagged(e, "wand"))).chain(bag.clone()) {
        limited.extend(entities(cx.root, &holder, is_card).into_iter().map(|p| format!("{p}/ItemComponent/@uses_remaining")).filter(|p| cx.int(p).is_some_and(|v| v != UNLIMITED)));
    }
    let tip = tr("Every spell in your wands and your bag can be cast without running out.");
    if quick_action(ui, tr("Unlimited uses for every spell"), tip, !limited.is_empty(), tr("Every spell already has unlimited uses.")) {
        for p in &limited {
            cx.set(p, Value::from(UNLIMITED));
        }
    }
    panel(ui, "Health and gold", |ui| {
        let rows: Vec<(&str, String)> = [
            ("Gold", MONEY),
            ("Gold spent", "/Entity/WalletComponent/@money_spent"),
            ("Gold shown by the HUD", "/Entity/InventoryGuiComponent/@wallet_money_target"),
            ("Health", HP),
            ("Max health", MAX_HP),
            ("Max health cap", "/Entity/DamageModelComponent/@max_hp_cap"),
        ]
        .into_iter()
        .filter(|r| cx.get(r.1).is_some())
        .map(|(l, p)| (l, p.to_string()))
        .collect();
        grid(ui, cx, "noita_player", &rows);
        ui.weak(tr("The game shows health as 25 times the number stored here."));
    });
    if let Some(q) = &quick {
        wands(ui, cx, q);
    }
    let cards = bag.map(|b| entities(cx.root, &b, is_card)).unwrap_or_default();
    if !cards.is_empty() {
        panel(ui, "Spells in the bag", |ui| spells(ui, cx, "noita_bag", &cards, false));
    }
    if let Some(q) = &quick {
        flasks(ui, cx, q);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_swapped_card_takes_the_new_spells_pictures_and_uses() {
        let card = json!({"@tags": "card_action", "ItemActionComponent": {"@action_id": "DAMAGE"}, "ItemComponent": {"@uses_remaining": -1}, "SpriteComponent": [
            {"@_tags": "enabled_in_world,item_unidentified", "@image_file": "data/ui_gfx/gun_actions/unidentified.png"},
            {"@_tags": "item_identified,enabled_in_world", "@image_file": "data/ui_gfx/gun_actions/damage.png"},
            {"@_tags": "enabled_in_world,item_bg", "@image_file": "data/ui_gfx/inventory/item_bg_modifier.png"},
        ]});
        assert!(is_card(&card));
        let got = swap(&json!({"c": card}), "/c", spell("BOMB").unwrap());
        let want = [
            ("/c/ItemActionComponent/@action_id", json!("BOMB")),
            ("/c/ItemComponent/@uses_remaining", json!(3)),
            ("/c/SpriteComponent/1/@image_file", json!("data/ui_gfx/gun_actions/bomb.png")),
            ("/c/SpriteComponent/2/@image_file", json!("data/ui_gfx/inventory/item_bg_projectile.png")),
        ];
        assert_eq!(got, want.map(|(p, v)| (p.to_string(), v)));
    }

    #[test]
    fn names_are_listed_once() {
        for names in [SPELLS.iter().map(|s| (s.id, s.name)).collect::<Vec<_>>(), LIQUIDS.to_vec(), POWDERS.to_vec()] {
            for (k, n) in names.iter().enumerate() {
                assert!(!names[..k].iter().any(|m| m.0 == n.0 || m.1 == n.1), "{}", n.1);
            }
        }
        assert!(SPELLS.iter().all(|s| (s.kind as usize) < KINDS.len()));
    }

    #[test]
    fn a_containers_tally_follows_its_amount() {
        let root = json!({"Entity": {"MaterialInventoryComponent": {"count_per_material_type": {"Material": {"@count": 780}}}, "MaterialSuckerComponent": {"@mAmountUsed": 780}}});
        let mut cx = GameCtx { root: &root, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        cx.set("/Entity/MaterialInventoryComponent/count_per_material_type/Material/@count", json!(100));
        keep_tally(&mut cx, 0);
        assert_eq!(cx.edits[1], ("/Entity/MaterialSuckerComponent/@mAmountUsed".to_string(), json!(100)));
    }

    #[test]
    fn one_material_or_several_are_both_found() {
        let e = |m: Value| json!({"@tags": "potion", "MaterialInventoryComponent": {"count_per_material_type": {"Material": m}}});
        let one = json!({"@material": "water", "@count": 5});
        let root = json!({"q": {"Entity": [e(one.clone()), e(json!([one, one]))]}});
        assert_eq!(contents(&root, "/q").len(), 3);
    }
}
