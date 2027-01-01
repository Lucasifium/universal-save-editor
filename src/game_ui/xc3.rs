//! Xenoblade Chronicles 2 and 3: one list for each character (weapon points and class ranks),
//! and the lists of each NieR Replicant slot,
//! drawn below the screens in `simple/specs.rs`.

use super::screens2::value_rows;
use super::{name_tabs, panel, tabs, GameCtx};
use crate::i18n::tr;
use crate::json_view::pointer_escape;
use crate::widgets::ListBox;
use eframe::egui::{self, Ui};
use serde_json::Value;

pub fn class_ranks(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Set a class at 0 to 1 to unlock it. Ranks stop at 10 until the class is ascended in the game, then at 20. Classes nobody has yet come with their hero.");
    per_character(ui, cx, "/Class ranks", &tr("Class ranks"), &about);
}

pub fn weapon_points(ui: &mut Ui, cx: &mut GameCtx) {
    per_character(ui, cx, "/Weapon points", &tr("Weapon points"), &tr("The points left to spend on arts. Only the weapons a driver has used are listed."));
}

/// A panel with a tab for each character in the group at `path`, and that character's values.
fn per_character(ui: &mut Ui, cx: &mut GameCtx, path: &str, title: &str, about: &str) {
    let Some(Value::Object(m)) = cx.get(path) else { return };
    let groups: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{path}/{}", pointer_escape(k)))).collect();
    grouped(ui, cx, path, title, about, &groups);
}

/// A panel with a tab for each `(name, pointer)` group, and that group's values A to Z.
pub(super) fn grouped(ui: &mut Ui, cx: &mut GameCtx, id: &str, title: &str, about: &str, groups: &[(String, String)]) {
    if groups.is_empty() {
        return;
    }
    let names: Vec<String> = groups.iter().map(|g| g.0.clone()).collect();
    panel(ui, title, |ui| {
        let base = &groups[tabs(ui, id, &names).min(names.len() - 1)].1;
        group(ui, cx, id, base, about);
    });
}

/// From this many values on, a group gets a filter and scrolls in a box of its own.
const LONG_LIST: usize = 40;

/// The values of the group at `base`, A to Z, and a line about them.
fn group(ui: &mut Ui, cx: &mut GameCtx, id: &str, base: &str, about: &str) {
    let Some(Value::Object(m)) = cx.get(base) else { return };
    let mut rows: Vec<(String, String)> = m.keys().map(|k| (k.clone(), format!("{base}/{}", pointer_escape(k)))).collect();
    rows.sort();
    if rows.len() < LONG_LIST {
        value_rows(ui, cx, id, &rows);
    } else {
        let q = super::simple::filter(ui, id, rows.len());
        rows.retain(|(name, _)| name.to_lowercase().contains(&q));
        egui::ScrollArea::vertical().show_list(ui, (id, "list"), 420.0, |ui| value_rows(ui, cx, id, &rows));
    }
    if !about.is_empty() {
        ui.weak(about); // i18n-ok: translated by the callers
    }
}

/// Every value under `group` (and its characters) that is below `most` or its own limit, with that limit.
/// With `held`, only what is carried already.
fn below(cx: &GameCtx, group: &str, held: bool, most: i64) -> Vec<(String, i64)> {
    let mut out = vec![];
    let mut walk = vec![(group.to_string(), cx.get(group))];
    while let Some((path, v)) = walk.pop() {
        match v {
            Some(Value::Object(m)) => walk.extend(m.iter().map(|(k, v)| (format!("{path}/{}", pointer_escape(k)), Some(v)))),
            Some(Value::Number(n)) => {
                let most = cx.tree.and_then(|t| t.range(&path)).and_then(|r| r.1.as_i64()).map_or(most, |hi| hi.min(most));
                if n.as_i64().is_some_and(|n| n < most && (n > 0 || !held)) {
                    out.push((path, most));
                }
            }
            _ => {}
        }
    }
    out
}

/// The Last Remnant: the button for the components carried, above the item lists.
pub fn last_remnant(ui: &mut Ui, cx: &mut GameCtx) {
    let rows: Vec<_> = ["/Materials", "/Monster parts"].iter().flat_map(|g| below(cx, g, true, crate::fmt::lastremnant::STACK)).collect();
    if !rows.is_empty() && super::quick_button(ui, tr("Max crafting materials"), tr("Sets every material and monster part you carry to 100, the most the game holds.")) {
        for (p, n) in rows {
            cx.set(&p, n.into());
        }
    }
}

/// Xenoblade Chronicles: Definitive Edition: arts and skills with a tab for each character, and
/// buttons for all of them.
pub fn xenoblade1(ui: &mut Ui, cx: &mut GameCtx) {
    for (group, held, most, label, tip) in [
        ("/Materials", true, crate::fmt::xc1::STACK, tr("Max crafting materials"), tr("Sets every material you carry to 99, the most the game holds.")),
        ("/Arts", false, 12, tr("Unlock all arts"), tr("Learns every art of the characters in your party and raises it to its top level. Monado arts you don't have yet stay with the story.")),
        ("/Skills", false, 5, tr("Unlock all skills"), tr("Learns every skill in the branches your characters have opened.")),
    ] {
        let rows = below(cx, group, held, most);
        if !rows.is_empty() && super::quick_button(ui, label, tip) {
            for (p, n) in rows {
                cx.set(&p, n.into());
            }
        }
    }
    per_character(ui, cx, "/Arts", tr("Arts"), tr("Arts at 0 aren't learned yet. The books a higher level needs count as read."));
    per_character(ui, cx, "/Skills", tr("Skills"), tr("How many skills of each branch are learned, up to 5. The fourth and fifth branches show once their quest is done."));
}

/// Kingdom Hearts Birth by Sleep: the commands, with a tab for each kind.
pub fn birth_by_sleep(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Pick a level for a command you don't have to add it to the command list, ready for a deck. A command that carries an ability can't be raised here, because reaching its top level in the game is what teaches the ability. If you have several of one command, the best one is shown.");
    per_character(ui, cx, "/Commands", tr("Commands"), about);
}

/// The games whose bag `trails` shows.
pub fn has_trails_bag(kind: &str) -> bool {
    use crate::fmt::{ao, falcom, falcom_cs, reverie, sky, trails, xanadu};
    trails::KINDS.contains(&kind) || sky::KINDS.contains(&kind) || [ao::KIND, reverie::KIND, xanadu::KIND, xanadu::VITA, falcom::KIND_CS1, falcom_cs::KIND_CS2, falcom_cs::KIND_CS3, falcom_cs::KIND_CS4].contains(&kind)
}

/// The Trails games: the bag with a tab for each kind of item.
pub fn trails(ui: &mut Ui, cx: &mut GameCtx) {
    let bag = [
        (tr("Supplies"), "/Items/Supplies"),
        (tr("Upgrade materials"), "/Items/Upgrade materials"),
        (tr("Ingredients"), "/Items/Ingredients"),
        (tr("Food and drinks"), "/Items/Food and drinks"),
        (tr("Weapons"), "/Items/Weapons"),
        (tr("Weapon parts"), "/Items/Weapon parts"),
        (tr("Clothing"), "/Items/Clothing"),
        (tr("Shoes"), "/Items/Shoes"),
        (tr("Accessories"), "/Items/Accessories"),
        (tr("Quartz"), "/Items/Quartz"),
        (tr("Elements"), "/Items/Elements"),
        (tr("Arts plug-ins"), "/Items/Arts plug-ins"),
        (tr("Arts drivers"), "/Items/Arts drivers"),
        (tr("Fish and bait"), "/Items/Fish and bait"),
        (tr("Books"), "/Items/Books"),
    ];
    let bag: Vec<_> = bag.into_iter().filter(|(_, p)| cx.get(p).is_some()).map(|(n, p)| (n.to_string(), p.to_string())).collect();
    // The limits of Trails in the Sky aren't known for certain, nor that of the U-Materials after the first Daybreak.
    let later = ["/Party/S-Tokens", "/Party/G-Tokens"].iter().any(|p| cx.get(p).is_some());
    let cold_steel = cx.tree.is_some_and(|t| t.kind_name.starts_with("Trails of Cold Steel"));
    let sky = cx.tree.is_some_and(|t| crate::fmt::sky::KINDS.contains(&t.kind_name.as_str()));
    let tip = if sky {
        Some(tr("Sets the ingredients you carry to 99, the most the game holds."))
    } else if cold_steel {
        Some(tr("Sets the U-Materials and ingredients you carry to the most the game holds. Zemurian Ore is left alone, because the story hands it out."))
    } else if cx.get("/Alignment").is_some() {
        Some(tr("Sets the U-Materials you carry to 250, and the Onyx Steel and ingredients to 99. That is the most the game holds."))
    } else if later {
        Some(tr("Sets the Onyx Steel and ingredients you carry to 99, a full stack."))
    } else {
        cx.get("/Bonding").is_some().then(|| tr("Sets the U-Materials, ores, cloths and ingredients you carry to 99, the most the game holds."))
    };
    if let Some(tip) = tip {
        let rows: Vec<_> = ["/Items/Upgrade materials", "/Items/Ingredients"].iter().flat_map(|g| below(cx, g, true, i64::MAX)).filter(|(p, n)| if cold_steel || sky { !p.contains("Zemurian Ore") } else { !later || *n == crate::fmt::trails::STACK }).collect();
        if !rows.is_empty() && super::quick_button(ui, tr("Max crafting materials"), tip) {
            for (p, n) in rows {
                cx.set(&p, n.into());
            }
        }
    }
    let about = tr("Set a number for an item you don't have to add it. What a character wears isn't counted here.");
    grouped(ui, cx, "trails_bag", tr("Items"), about, &bag);
}

/// Dragon Quest Builders 2: the bag with a tab for each kind of item, the pockets and the materials that never run out.
pub fn builders2(ui: &mut Ui, cx: &mut GameCtx) {
    let bag = [
        (tr("Materials"), "/Bag/Materials"),
        (tr("Building blocks"), "/Bag/Building blocks"),
        (tr("Food and medicine"), "/Bag/Food and medicine"),
        (tr("Seeds and plants"), "/Bag/Seeds and plants"),
        (tr("Gear"), "/Bag/Gear"),
        (tr("Furniture"), "/Bag/Furniture"),
        (tr("Other items"), "/Bag/Other items"),
    ];
    let bag: Vec<_> = bag.into_iter().filter(|(_, p)| cx.get(p).is_some()).map(|(n, p)| (n.to_string(), p.to_string())).collect();
    let rows = below(cx, "/Bag/Materials", true, crate::fmt::dqb2::STACK);
    if !rows.is_empty() && super::quick_button(ui, tr("Max crafting materials"), tr("Sets every material in your bag to 999, a full slot. Story items are left alone.")) {
        for (p, n) in rows {
            cx.set(&p, n.into());
        }
    }
    if matches!(cx.get("/Pockets"), Some(Value::Object(_))) {
        panel(ui, tr("Hotbar"), |ui| group(ui, cx, "dqb2_pockets", "/Pockets", ""));
    }
    let about = tr("Set a number for an item you don't have to add it to a free slot of the bag. A second slot of the same item, or the same item in another colour, has a number behind its name.");
    grouped(ui, cx, "dqb2_bag", tr("Bag"), about, &bag);
    if matches!(cx.get("/Never run out"), Some(Value::Object(_))) {
        panel(ui, tr("Materials that never run out"), |ui| {
            super::ff12::ticks(ui, cx, "/Never run out", tr("Make all of them endless"));
            ui.weak(tr("The game gives these for a completed island list. Materials you haven't found yet aren't listed."));
        });
    }
}

/// Final Fantasy IV: The After Years: gil, party and bag, each with the same tabs for the saves in the file.
pub fn after_years(ui: &mut Ui, cx: &mut GameCtx) {
    let names = |cx: &GameCtx, path: &str| match cx.get(path) {
        Some(Value::Object(m)) => m.keys().cloned().collect::<Vec<String>>(),
        _ => vec![],
    };
    let saves = names(cx, "/Saves");
    if saves.is_empty() {
        return;
    }
    let pick = |ui: &mut Ui| format!("/Saves/{}", pointer_escape(&saves[name_tabs(ui, "ff4ay_save", &saves).min(saves.len() - 1)]));
    panel(ui, tr("Gil"), |ui| {
        let base = pick(ui);
        value_rows(ui, cx, "ff4ay_gil", &[(tr("Gil").to_string(), format!("{base}/Gil"))]);
    });
    panel(ui, tr("Party"), |ui| {
        let base = pick(ui);
        let who = names(cx, &format!("{base}/Party"));
        if !who.is_empty() {
            ui.separator();
            let who = &who[name_tabs(ui, "ff4ay_who", &who).min(who.len() - 1)];
            group(ui, cx, "ff4ay_party", &format!("{base}/Party/{who}"), "");
        }
    });
    panel(ui, tr("Items"), |ui| {
        let base = pick(ui);
        let about = tr("Set a number for an item you don't have to add it. Items for the story and tails for trading show once you have them.");
        group(ui, cx, "ff4ay_items", &format!("{base}/Items"), about);
    });
}

/// Final Fantasy III (3D Remake): gil, party, job levels and bag, each with the same tabs for the saves in the file.
pub fn ff3_remake(ui: &mut Ui, cx: &mut GameCtx) {
    let names = |cx: &GameCtx, path: &str| match cx.get(path) {
        Some(Value::Object(m)) => m.keys().cloned().collect::<Vec<String>>(),
        _ => vec![],
    };
    let saves = names(cx, "/Saves");
    if saves.is_empty() {
        return;
    }
    let pick = |ui: &mut Ui| format!("/Saves/{}", pointer_escape(&saves[name_tabs(ui, "ff3_save", &saves).min(saves.len() - 1)]));
    panel(ui, tr("Gil"), |ui| {
        let base = pick(ui);
        value_rows(ui, cx, "ff3_gil", &[(tr("Gil").to_string(), format!("{base}/Gil"))]);
    });
    for (title, part, about) in [
        (tr("Party"), "Party", tr("Levels follow the experience after the next battle.")),
        (tr("Job levels"), "Jobs", ""),
    ] {
        panel(ui, title, |ui| {
            let base = pick(ui);
            let who = names(cx, &format!("{base}/{part}"));
            if !who.is_empty() {
                ui.separator();
                let who = pointer_escape(&who[name_tabs(ui, "ff3_who", &who).min(who.len() - 1)]);
                group(ui, cx, part, &format!("{base}/{part}/{who}"), about);
            }
        });
    }
    for (title, part) in [(tr("Items"), "Items"), (tr("Weapons"), "Weapons"), (tr("Armor"), "Armor"), (tr("Magic"), "Magic")] {
        panel(ui, title, |ui| {
            let base = pick(ui);
            group(ui, cx, part, &format!("{base}/{part}"), tr("Set a number for an item you don't have to add it."));
        });
    }
}

/// Final Fantasy XIII: weapons and abilities with a tab for each party member, and accessories.
pub fn ff13(ui: &mut Ui, cx: &mut GameCtx) {
    let about = tr("Pick a level for one you don't have to add it. If you have several of the same kind, the best one is shown.");
    let names = |cx: &GameCtx, path: &str| match cx.get(path) {
        Some(Value::Object(m)) => m.keys().cloned().collect::<Vec<String>>(),
        _ => vec![],
    };
    let owners = names(cx, "/Weapons");
    if !owners.is_empty() {
        panel(ui, tr("Weapons"), |ui| {
            let who = &owners[name_tabs(ui, "ff13_weapons", &owners).min(owners.len() - 1)];
            group(ui, cx, "ff13_weapons", &format!("/Weapons/{who}"), about);
        });
    }
    if !names(cx, "/Accessories").is_empty() {
        panel(ui, tr("Accessories"), |ui| group(ui, cx, "ff13_accessories", "/Accessories", about));
    }
    let learners = names(cx, "/Abilities");
    if !learners.is_empty() {
        panel(ui, tr("Abilities"), |ui| {
            let who = &learners[name_tabs(ui, "ff13_abilities", &learners).min(learners.len() - 1)];
            super::ff12::ticks(ui, cx, &format!("/Abilities/{who}"), tr("Unlock all abilities"));
            ui.weak(tr("Abilities of roles this character doesn't have yet are left out."));
        });
    }
}

/// Yakuza 0: what each man owns, the pocket circuit parts, the weapon materials and the hostesses.
pub fn yakuza0(ui: &mut Ui, cx: &mut GameCtx) {
    const MEN: [&str; 2] = ["Kiryu", "Majima"];
    if cx.get("/Items").is_none() {
        return;
    }
    let men = MEN.map(String::from);
    panel(ui, tr("Items"), |ui| {
        let who = MEN[name_tabs(ui, "y0_items", &men).min(1)];
        let about = tr("How many are in the item box, which you can open at a phone booth. Set a number for something you don't have to add it.");
        group(ui, cx, "y0_items", &format!("/Items/{who}"), about);
    });
    for (key, title, all) in [
        ("Weapons", tr("Weapons"), tr("Unlock all weapons")),
        ("Gear", tr("Gear"), tr("Unlock all gear")),
        ("Fishing rods and darts", tr("Fishing rods and darts"), tr("Unlock all rods and darts")),
    ] {
        panel(ui, title, |ui| {
            let who = MEN[name_tabs(ui, &format!("y0_{key}"), &men).min(1)];
            super::ff12::ticks(ui, cx, &format!("/{key}/{who}"), all);
            if key != "Fishing rods and darts" {
                ui.weak(tr("What you add goes into the item box. The ones you already have can't be taken away here."));
            }
        });
    }
    panel(ui, tr("Pocket circuit"), |ui| super::ff12::ticks(ui, cx, "/Pocket circuit", tr("Unlock all parts")));
    if cx.get("/Crafting materials").is_some() {
        panel(ui, tr("Crafting materials"), |ui| {
            super::crafting::offer(super::Game::Yakuza0, ui, cx);
            group(ui, cx, "y0_materials", "/Crafting materials", tr("Majima's materials for the weapon workshop."));
        });
    }
    if cx.get("/Hostesses").is_some() {
        panel(ui, tr("Hostesses"), |ui| {
            let about = tr("Experience of the hostesses at Majima's cabaret club. The platinum hostesses reach level 40 at 1,800,000, the others level 30 at 800,000. Only the ones you have hired are listed.");
            group(ui, cx, "y0_hostesses", "/Hostesses", about);
        });
    }
}

/// NieR Replicant: a panel for each kind of thing carried, with a tab for each used slot.
pub fn replicant(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(Value::Object(m)) = cx.get("") else { return };
    let slots: Vec<String> = m.iter().filter(|(_, v)| v.get("Weapons").is_some()).map(|(k, _)| k.clone()).collect();
    for (key, title, about) in [
        ("Weapons", tr("Weapons"), tr("Pick a level for a weapon you don't have to add it. Weapons you own can't be taken away.")),
        ("Recovery items", tr("Recovery items"), ""),
        ("Seeds and crops", tr("Seeds and crops"), ""),
        ("Bait and fish", tr("Bait and fish"), ""),
    ] {
        let groups: Vec<(String, String)> = slots.iter().map(|s| (s.clone(), format!("/{s}/{key}"))).collect();
        grouped(ui, cx, &format!("replicant_{key}"), title, about, &groups);
    }
}
