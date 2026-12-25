//! World War Z: class skills, weapons, outfits and rewards.

use crate::tree::esc;
use super::{grid_head, panel, quick_action, GameCtx};
use crate::i18n::{tr, trf, tx};
use crate::widgets::ListBox as _;
use eframe::egui::{self, Ui};
use serde_json::Value;
use crate::widgets::ScrollLock;

const CLASSES: &str = "/UserProgression/PVE/perksProgressionJson/data";
/// Where the weapons are: older versions of the game keep them with everything else, later ones
/// in a file of their own with levels in place of tiers.
static ARSENALS: [&str; 2] = ["/UserProgression/PVE/firearmsProgressionJson/firearms", "/UserFirearms/firearmsProgressionRevampJson/firearms"];
const TOP_WEAPON_LEVEL: i64 = 15;
/// Set in the older list once the game has carried its weapons over to the file of their own; the list stays
/// behind in the save as it was.
const MOVED: &str = "/UserProgression/PVE/firearmsProgressionJson/revampTransitionDone";

/// The classes in the order the save lists them.
static CLASS_NAMES: [&str; 8] =
    [tx("Gunslinger"), tx("Hellraiser"), tx("Medic"), tx("Fixer"), tx("Slasher"), tx("Exterminator"), tx("Vanguard"), tx("Dronemaster")];

/// Skills every class starts with; the game never marks them as bought.
const GIVEN: [usize; 5] = [0, 1, 10, 20, 30];

static WEAPONS: [(&str, &str); 24] = [
    ("arifle_ak", tx("AK rifle")),
    ("arifle_ar15", tx("AR-15 rifle")),
    ("arifle_ash12", tx("ASh-12 rifle")),
    ("arifle_fal", tx("FAL rifle")),
    ("arifle_famas", tx("FAMAS rifle")),
    ("arifle_m16", tx("M16 rifle")),
    ("arifle_mini14", tx("Mini-14 rifle")),
    ("arifle_scar", tx("SCAR rifle")),
    ("arifle_tavor", tx("Tavor rifle")),
    ("crossbow_01", tx("Crossbow")),
    ("glauncher_m79", tx("M79 grenade launcher")),
    ("pistol_glock", tx("Glock pistol")),
    ("pistol_m1911", tx("M1911 pistol")),
    ("pistol_revolver", tx("Revolver")),
    ("shotgun_benelli", tx("Benelli shotgun")),
    ("shotgun_benelli_sawedoff", tx("Sawed-off Benelli shotgun")),
    ("shotgun_dbarreled_sawedoff", tx("Sawed-off double-barreled shotgun")),
    ("shotgun_pump_action", tx("Pump-action shotgun")),
    ("shotgun_saiga", tx("Saiga shotgun")),
    ("smg_cpw", tx("CPW submachine gun")),
    ("smg_ump", tx("UMP submachine gun")),
    ("smg_uzi", tx("Uzi submachine gun")),
    ("smg_vector", tx("Vector submachine gun")),
    ("srifle_ar10_pve", tx("AR-10 sniper rifle")),
];

static CITIES: [(&str, &str); 5] =
    [("ny", tx("New York")), ("jer", tx("Jerusalem")), ("mos", tx("Moscow")), ("jpn", tx("Tokyo")), ("mar", tx("Marseille"))];

fn off(v: &Value, k: &str) -> bool {
    v.get(k) == Some(&Value::Bool(false))
}

/// What teaches a class everything: its pointer and value for each change.
fn untaught(classes: &Value) -> Vec<(String, Value)> {
    let mut out = vec![];
    for (i, c) in classes.as_array().into_iter().flatten().enumerate() {
        if c.get("level").and_then(Value::as_i64).is_some_and(|n| n < 30) {
            out.push((format!("{CLASSES}/{i}/level"), 30.into()));
        }
        for (n, s) in c.get("skillStates").and_then(Value::as_array).into_iter().flatten().enumerate() {
            for k in ["isAvailable", "isPurchased"] {
                if off(s, k) && !(k == "isPurchased" && GIVEN.contains(&n)) {
                    out.push((format!("{CLASSES}/{i}/skillStates/{n}/{k}"), true.into()));
                }
            }
        }
    }
    out
}

/// Whether a weapon's version is an upgrade bought with currency, and its tier from 0: "03_b" is
/// tier 2. The others ("gold", "bio") are skins from add-ons and events, and "01" is the weapon
/// as it comes.
fn upgrade(version: &str) -> Option<i64> {
    let (n, rest) = version.split_at_checked(2)?;
    let n: i64 = n.parse().ok()?;
    (n > 1 && matches!(rest, "" | "_a" | "_b")).then_some(n - 1)
}

/// What brings the weapon `w` at `at` to its best.
fn unfinished(w: &Value, at: &str) -> Vec<(String, Value)> {
    let mut out = vec![];
    let versions = || w.get("versionStates").and_then(Value::as_object).into_iter().flatten();
    for (k, _) in versions().filter(|(k, v)| upgrade(k).is_some() && off(v, "isPurchased")) {
        out.push((format!("{at}/versionStates/{}/isPurchased", esc(k)), true.into()));
    }
    let top = [("tier", versions().filter_map(|(k, _)| upgrade(k)).max()), ("level", Some(TOP_WEAPON_LEVEL))];
    for (k, most) in top {
        if let (Some(now), Some(most)) = (w.get(k).and_then(Value::as_i64), most) {
            if now < most {
                out.push((format!("{at}/{k}"), most.into()));
            }
        }
    }
    out
}

/// "JER_DEMOLISHER" as "Jerusalem demolisher".
fn person(id: &str) -> String {
    let (city, who) = id.split_once('_').unwrap_or(("", id));
    let who = super::words(&who.to_lowercase());
    match CITIES.iter().find(|c| c.0.eq_ignore_ascii_case(city)) {
        Some(c) => format!("{who} ({})", tr(c.1)),
        None => super::words(&id.to_lowercase()),
    }
}

/// One thing to unlock: its name, the pointer of its switch, and whether it is on.
type Unlock = (String, String, bool);

/// The kinds of unlocks this save lists.
fn unlocks(root: &Value) -> Vec<(&'static str, Vec<Unlock>)> {
    let base = "/UserProgression";
    let flat = |at: &str, flag: &str| -> Vec<Unlock> {
        let at = format!("{base}/{at}");
        let list = root.pointer(&at).and_then(Value::as_object).into_iter().flatten();
        list.filter(|(k, _)| *k != "Default_from_tpl")
            .filter_map(|(k, v)| Some((super::words(k), format!("{at}/{}/{flag}", esc(k)), v.get(flag)?.as_bool()?)))
            .collect()
    };
    let mut outfits = vec![];
    let at = format!("{base}/Outfits/outfitsProgressionJson/outfitsProgressionStates");
    for (i, m) in root.pointer(&at).and_then(Value::as_array).into_iter().flatten().enumerate() {
        for (who, set) in m.as_object().into_iter().flatten() {
            for (k, v) in set.as_object().into_iter().flatten() {
                // "Default" is always worn free of charge, and "Outfit_01" comes with an add-on.
                let (false, Some(on)) = (k == "Default" || k.starts_with("Outfit_"), v.get("isPurchased").and_then(Value::as_bool)) else { continue };
                outfits.push((format!("{}: {}", person(who), super::words(k).to_lowercase()), format!("{at}/{i}/{}/{}/isPurchased", esc(who), esc(k)), on));
            }
        }
    }
    let mut portraits = vec![];
    let at = format!("{base}/Portraits/portraitsProgressionJson");
    for (who, m) in root.pointer(&at).and_then(Value::as_object).into_iter().flatten() {
        for (k, v) in m.get("portraitsProgressionStates").and_then(Value::as_object).into_iter().flatten() {
            if let Some(on) = v.get("isUnlocked").and_then(Value::as_bool) {
                portraits.push((format!("{}: {}", person(who), super::words(k).to_lowercase()), format!("{at}/{}/portraitsProgressionStates/{}/isUnlocked", esc(who), esc(k)), on));
            }
        }
    }
    let mut all = vec![
        (tr("Outfits"), outfits),
        (tr("Charms"), flat("Accessories/accessoriesProgressionJson", "isPurchased")),
        (tr("Icon frames"), flat("IconFrames/iconFramesProgressionJson", "isUnlocked")),
        (tr("Portraits"), portraits),
        (tr("Rewards"), flat("Rewards/rewardsJson", "isUnlocked")),
    ];
    all.retain(|g| !g.1.is_empty());
    for g in &mut all {
        g.1.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
    }
    all
}

fn apply(cx: &mut GameCtx, changes: Vec<(String, Value)>) {
    for (p, v) in changes {
        cx.set(&p, v);
    }
}

fn classes(ui: &mut Ui, cx: &mut GameCtx) {
    let Some(list) = cx.get(CLASSES) else { return };
    let (n, left) = (list.as_array().map_or(0, Vec::len), untaught(list));
    if n == 0 {
        return;
    }
    if quick_action(ui, tr("Max every class"), tr("Brings every class to level 30 with all of its skills."), !left.is_empty(), tr("There is nothing left to change.")) {
        apply(cx, left);
    }
    panel(ui, tr("Classes"), |ui| {
        egui::ScrollArea::horizontal().id_salt("wwz_classes").show_wide(ui, |ui| {
            egui::Grid::new("wwz_class_grid").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in [tr("Class"), tr("Level"), tr("Experience"), tr("Prestige")] {
                    grid_head(ui, h);
                }
                ui.end_row();
                for i in 0..n {
                    let p = format!("{CLASSES}/{i}");
                    ui.label(CLASS_NAMES.get(i).map_or_else(|| trf("Class {0}", &[&(i + 1)]), |n| tr(n).to_string())); // i18n-ok: translated here
                    cell(ui, cx, &format!("{p}/level"), 80.0);
                    cell(ui, cx, &format!("{p}/experience"), 100.0);
                    prestige(ui, cx, &format!("{p}/prestige"));
                    ui.end_row();
                }
            });
        });
    });
}

/// A value to edit, or an empty cell when the save has none.
fn cell(ui: &mut Ui, cx: &mut GameCtx, p: &str, width: f32) {
    if cx.get(p).is_some() {
        cx.cell(ui, p, width);
    } else {
        ui.label("");
    }
}

/// The save counts prestiges from -1, for none, to 9, for the tenth.
fn prestige(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    let Some(was) = cx.int(p) else {
        ui.label("");
        return;
    };
    if cx.modified(p) {
        super::note_edited(ui);
    }
    let mut n = was + 1;
    let size = [80.0, ui.spacing().interact_size.y];
    let r = ui.push_id(p, |ui| crate::widgets::drag_sized(ui, size, egui::DragValue::new(&mut n).range(0..=10).clamp_existing_to_range(false).speed(0.05))).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, tr("Prestige")));
    if n != was + 1 {
        cx.set(p, (n - 1).into());
    }
}

fn weapons(ui: &mut Ui, cx: &mut GameCtx) {
    let Some((base, list)) = ARSENALS.iter().find_map(|b| Some((*b, cx.get(b)?.as_object()?))) else { return };
    if base == ARSENALS[0] && cx.get(MOVED).and_then(Value::as_bool) == Some(true) {
        panel(ui, tr("Weapons"), |ui| {
            ui.weak(tr("The game has moved this save's weapons to user_firearms.dat beside it. Open that file to change them."));
        });
        return;
    }
    let mut rows: Vec<(String, String, bool, usize, usize)> = list
        .iter()
        .map(|(k, w)| {
            let name = WEAPONS.iter().find(|n| n.0 == k).map_or_else(|| super::words(k), |n| tr(n.1).to_string());
            let versions: Vec<bool> = w.get("versionStates").and_then(Value::as_object).into_iter().flatten().filter(|(k, _)| upgrade(k).is_some()).map(|(_, v)| !off(v, "isPurchased")).collect();
            (name, format!("{base}/{}", esc(k)), w.get("tier").is_some(), versions.iter().filter(|b| **b).count(), versions.len())
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    rows.sort_by(|a, b| super::simple::natural_cmp(&a.0, &b.0));
    let left: Vec<(String, Value)> = list.iter().flat_map(|(k, w)| unfinished(w, &format!("{base}/{}", esc(k)))).collect();
    if quick_action(ui, tr("Max every weapon"), tr("Brings every weapon to its highest level and buys all of its upgrades. Skins stay as they are."), !left.is_empty(), tr("There is nothing left to change.")) {
        apply(cx, left);
    }
    let tiers = rows.iter().any(|r| r.2);
    let bought = rows.iter().any(|r| r.4 > 0);
    panel(ui, tr("Weapons"), |ui| {
        egui::ScrollArea::both().show_list(ui, "wwz_weapons", 460.0, |ui| {
            egui::Grid::new("wwz_weapon_grid").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                grid_head(ui, tr("Weapon"));
                grid_head(ui, if tiers { tr("Tier (0 to 4)") } else { tr("Level") });
                grid_head(ui, tr("Experience"));
                if bought {
                    grid_head(ui, tr("Upgrades bought"));
                }
                ui.end_row();
                for (name, p, tier, have, all) in &rows {
                    ui.label(name); // i18n-ok: a weapon's name
                    let (level, xp) = if *tier { ("tier", "tierXp") } else { ("level", "levelXp") };
                    cell(ui, cx, &format!("{p}/{level}"), 70.0);
                    cell(ui, cx, &format!("{p}/{xp}"), 100.0);
                    if bought {
                        ui.label(format!("{have} / {all}")); // i18n-ok: two numbers
                    }
                    ui.end_row();
                }
            });
        });
    });
}

fn rewards(ui: &mut Ui, cx: &mut GameCtx) {
    let all = unlocks(cx.root);
    if all.is_empty() {
        return;
    }
    let locked: Vec<(String, Value)> = all.iter().flat_map(|g| &g.1).filter(|u| !u.2).map(|u| (u.1.clone(), true.into())).collect();
    if quick_action(ui, tr("Unlock every outfit and reward"), tr("Unlocks everything in the Unlocks list."), !locked.is_empty(), tr("There is nothing left to change.")) {
        apply(cx, locked);
    }
    let mut change = None;
    panel(ui, tr("Unlocks"), |ui| {
        if all.iter().any(|g| g.1.iter().any(|u| cx.modified(&u.1))) {
            super::note_edited(ui);
        }
        let names: Vec<String> = all.iter().map(|g| g.0.to_string()).collect();
        let list = &all[super::name_tabs(ui, "wwz_unlocks", &names)].1;
        let q = super::simple::filter(ui, "wwz_unlocks_filter", list.len());
        let rows: Vec<&Unlock> = list.iter().filter(|u| q.is_empty() || u.0.to_lowercase().contains(&q)).collect();
        let shown: Vec<(String, bool, bool)> = rows.iter().map(|u| (u.0.clone(), u.2, cx.modified(&u.1))).collect();
        if let Some(n) = super::worldbox::ticks(ui, "wwz_ticks", &shown) {
            change = Some((rows[n].1.clone(), !rows[n].2));
        }
    });
    if let Some((p, on)) = change {
        cx.set(&p, on.into());
    }
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    classes(ui, cx);
    weapons(ui, cx);
    rewards(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn weapons_gain_their_upgrades_and_no_skins() {
        let w = json!({"tier": 1, "tierXp": 5, "versionStates": {"01": {"isPurchased": false}, "02_a": {"isPurchased": true}, "03_b": {"isPurchased": false}, "gold": {"isPurchased": false}}});
        assert_eq!(unfinished(&w, "/w"), [("/w/versionStates/03_b/isPurchased".to_string(), json!(true)), ("/w/tier".to_string(), json!(2))]);
        let launcher = json!({"tier": 0, "versionStates": {"01": {"isPurchased": false}, "exotic": {"isPurchased": true}}});
        assert!(unfinished(&launcher, "/w").is_empty());
        assert_eq!(unfinished(&json!({"level": 3, "levelXp": 0}), "/w"), [("/w/level".to_string(), json!(15))]);
    }

    #[test]
    fn skills_given_from_the_start_are_not_bought() {
        let one = json!({"isAvailable": true, "isPurchased": false});
        let c = json!([{"level": 30, "skillStates": [one, one, one]}, {"level": 4, "skillStates": []}]);
        assert_eq!(untaught(&c), [(format!("{CLASSES}/0/skillStates/2/isPurchased"), json!(true)), (format!("{CLASSES}/1/level"), json!(30))]);
    }

    #[test]
    fn unlocks_are_named_and_grouped() {
        let root = json!({"UserProgression": {
            "Outfits": {"outfitsProgressionJson": {"outfitsProgressionStates": [{"JER_SOLDIER": {"Default": {"isPurchased": false}, "AltSkinHat": {"isPurchased": false}, "Outfit_01": {"isPurchased": false}}}]}},
            "Rewards": {"rewardsJson": {"RewardHalloween": {"isUnlocked": true}}}
        }});
        let _lock = crate::i18n::LANG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::i18n::set(Some("en"));
        let u = unlocks(&root);
        assert_eq!(u.len(), 2);
        assert_eq!(u[0].1, [("Soldier (Jerusalem): alt skin hat".to_string(), "/UserProgression/Outfits/outfitsProgressionJson/outfitsProgressionStates/0/JER_SOLDIER/AltSkinHat/isPurchased".to_string(), false)]);
        assert_eq!(u[1].1[0].0, "Reward halloween");
    }
}
