//! Project Zomboid survivors: needs, condition, body, skills and traits. See `fmt::zomboid`.

use super::{columns, hero, join, keys, name_tabs, panel, GameCtx};
use crate::fmt::zomboid::{clash, traits, xp_for, Trait, INFECTED, LASTING, MARKS, SKILLS, TIMES};
use crate::i18n::{tr, tr_any, trf, tx};
use eframe::egui::{Checkbox, Color32, RichText, Ui};
use serde_json::Value;

const ACCENT: Color32 = Color32::from_rgb(170, 60, 50);

/// Needs and conditions with what each is when the character is well. The first six are best when low.
const NEEDS: [(&str, f64, f64); 9] = [
    ("Hunger", 0.0, 1.0),
    ("Thirst", 0.0, 1.0),
    ("Fatigue", 0.0, 1.0),
    ("Stress", 0.0, 1.0),
    ("Boredom", 0.0, 100.0),
    ("Unhappiness", 0.0, 100.0),
    ("Endurance", 1.0, 1.0),
    ("Morale", 1.0, 1.0),
    ("Sanity", 1.0, 1.0),
];
const CONDITION: [(&str, f64); 9] = [
    ("Pain", 100.0),
    ("Panic", 100.0),
    ("Sickness", 1.0),
    ("Food sickness", 100.0),
    ("Poison", 100.0),
    ("Intoxication", 100.0),
    ("Wetness", 100.0),
    ("Zombie infection", 100.0),
    ("Zombie fever", 100.0),
];

fn set_all(cx: &mut GameCtx, list: Vec<(String, Value)>) {
    list.into_iter().for_each(|(p, v)| cx.set(&p, v));
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    let all = keys(cx, "/Characters");
    if all.is_empty() {
        return;
    }
    let who = if all.len() > 1 { &all[name_tabs(ui, "zomboid_who", &all)] } else { &all[0] };
    let base = join("/Characters", who);
    let job = cx.text(&join(&base, "Job")).unwrap_or_default();
    hero(ui, ACCENT, who, &super::words(&job), |ui| {
        for name in [tx("Hours survived"), tx("Zombie kills"), tx("Survivor kills")] {
            let (at, before) = (join(&base, name), cx.edits.len());
            let was = cx.num(&at);
            cx.tile(ui, name, &at, ACCENT);
            let now = cx.edits.get(before).filter(|(p, _)| *p == at).and_then(|(_, v)| v.as_f64());
            if let (true, Some(was), Some(now)) = (name == "Hours survived", was, now) {
                move_infection(cx, who, was, now);
            }
        }
    });
    let heal = healing(cx, who);
    // A crowded server's file comes without its wounds, which Heal fully has to close too.
    let whole = cx.get(&join("/Wounds", who)).is_some();
    if whole && super::quick_action(ui, tr("Heal fully"), tr("Heals every wound, cures the zombie infection and settles hunger, thirst, tiredness, pain and the other needs."), !heal.is_empty(), tr("Already done.")) {
        set_all(cx, heal);
    }
    let learn = to_top(cx, who);
    if super::quick_action(ui, tr("Every skill to level 10"), tr("Raises every skill to its highest level, with the experience that level needs."), !learn.is_empty(), tr("Already done.")) {
        set_all(cx, learn);
    }
    needs(ui, cx, who);
    body(ui, cx, who);
    skills(ui, cx, who);
    panel(ui, "Traits", |ui| trait_ticks(ui, cx, who));
}

/// The infection starts at a time on the same clock as the hours survived, so it moves along with them and stays as
/// far gone as it was. Counted from the file's two times, as a number is typed digit by digit: on the way from 87 to
/// 187 the hours are 1, which would leave the start at 0. A start changed by hand stays as it is.
fn move_infection(cx: &mut GameCtx, who: &str, was: f64, now: f64) {
    const MOST: f64 = 999_999.0; // cap: what the file's reader takes for both times
    let began = join(&join("/Infection", who), "Began at (hours, -1 for never)");
    let file = |p: &str| cx.baseline.pointer(p).and_then(Value::as_f64);
    let (Some(hours), Some(start), Some(t)) = (file(&join(&join("/Characters", who), "Hours survived")), file(&began), cx.num(&began)) else { return };
    let at = |h: f64| if h == hours { start } else { (start + h - hours).clamp(0.0, MOST) };
    // The start is a 32-bit float, so it comes back a little rounded.
    if start >= 0.0 && (0.0..=MOST).contains(&now) && (t - at(was)).abs() < 0.1 {
        cx.set(&began, at(now).into());
    }
}

fn needs(ui: &mut Ui, cx: &mut GameCtx, who: &str) {
    panel(ui, "Needs", |ui| {
        let base = join("/Needs", who);
        ui.weak(tr("Endurance, morale and sanity are best when full. Everything else is best at 0."));
        columns(ui, 330.0, NEEDS.len(), |ui, i| {
            // cap: 1 or 100, the top of the game's own range for each need.
            cx.capped_attribute(ui, NEEDS[i].0, &join(&base, NEEDS[i].0), NEEDS[i].2, ACCENT);
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Condition")).strong());
        let base = join("/Condition", who);
        // While the zombie infection runs, the game works its level out again from the hours survived: those since it
        // began over how long it lasts. So the two times are offered then, in place of a level that wouldn't hold.
        let times = join("/Infection", who);
        let began = join(&times, "Began at (hours, -1 for never)");
        let running = cx.num(&began).is_some_and(|t| t >= 0.0);
        let shown: Vec<&(&str, f64)> = CONDITION.iter().filter(|c| !(running && c.0 == "Zombie infection")).collect();
        columns(ui, 330.0, shown.len(), |ui, i| {
            // cap: 1 or 100, the top of the game's own range for each condition.
            cx.capped_attribute(ui, shown[i].0, &join(&base, shown[i].0), shown[i].1, ACCENT);
        });
        if running {
            ui.add_space(6.0);
            let level = cx.num(&join(&base, "Zombie infection")).unwrap_or_default();
            ui.label(trf("Zombie infection: {0}%", &[&format!("{level:.0}")]));
            cx.value_grid(ui, ("zomboid_infection", who), &[(tx("Began at (hours, -1 for never)"), began, 80.0), (tx("Lasts (hours, -1 for never)"), join(&times, "Lasts (hours, -1 for never)"), 80.0)]);
            ui.weak(tr("The game works the infection's level out from these two: the hours survived since it began, out of how long it lasts. A later start or a longer time slows it down, and Heal fully ends it. Changing the hours survived above moves the start along with them."));
        }
        ui.add_space(6.0);
        cx.value_grid(ui, ("zomboid_state", who), &[(tx("Dead"), join(&join("/Characters", who), "Dead"), 60.0), (tx("Body temperature"), join(&base, "Temperature"), 80.0), (tx("Weight (kg)"), join(&join("/Characters", who), "Weight (kg)"), 80.0)]);
        ui.weak(tr("To bring a dead character back, turn Dead off and use Heal fully."));
    });
}

fn skills(ui: &mut Ui, cx: &mut GameCtx, who: &str) {
    let base = join("/Skills", who);
    let names = keys(cx, &base);
    if names.is_empty() {
        return;
    }
    panel(ui, "Skills", |ui| {
        ui.weak(tr("Changing a level also sets the experience that level starts with."));
        let group_of = |n: &str| SKILLS.iter().find(|s| s.name == n).map_or("Other skills", |s| s.group);
        for group in [tx("Physical"), tx("Combat"), tx("Crafting"), tx("Survival"), tx("Other skills")] {
            let mut here: Vec<&String> = names.iter().filter(|n| group_of(n) == group).collect();
            if here.is_empty() {
                continue;
            }
            here.sort_by_key(|n| tr_any(n).to_lowercase());
            ui.add_space(6.0);
            ui.label(RichText::new(tr_any(group)).strong());
            columns(ui, 370.0, here.len(), |ui, i| {
                let level = join(&join(&base, here[i]), "Level");
                let before = cx.edits.len();
                // cap: 10 is the highest level of every skill.
                cx.capped_attribute(ui, here[i], &level, 10.0, ACCENT);
                if let Some(now) = cx.edits.get(before).filter(|(p, _)| *p == level).and_then(|(_, v)| v.as_u64()) {
                    set_xp(cx, &join(&base, here[i]), here[i], now as usize);
                }
            });
        }
    });
}

/// Puts the experience of the skill at `base` where `level` starts, unless it already fits.
fn set_xp(cx: &mut GameCtx, base: &str, name: &str, level: usize) {
    let p = join(base, "XP");
    let Some(now) = cx.num(&p) else { return };
    if now < xp_for(name, level) || (level < 10 && now >= xp_for(name, level + 1)) {
        cx.set(&p, xp_for(name, level).into());
    }
}

/// The skills of `who` below level 10 and what they need for it.
fn to_top(cx: &GameCtx, who: &str) -> Vec<(String, Value)> {
    let base = join("/Skills", who);
    let mut out = vec![];
    for name in keys(cx, &base).iter().filter(|n| SKILLS.iter().any(|s| s.name == **n)) {
        let p = join(&base, name);
        for (what, most) in [("Level", 10.0), ("XP", xp_for(name, 10))] {
            let at = join(&p, what);
            if cx.num(&at).is_some_and(|n| n < most) {
                out.push((at, if what == "Level" { 10.into() } else { most.into() }));
            }
        }
    }
    out
}

fn trait_ticks(ui: &mut Ui, cx: &mut GameCtx, who: &str) {
    let base = join("/Traits", who);
    let path = |t: &Trait| join(&base, t.name);
    let here: Vec<&Trait> = traits().iter().filter(|t| !t.locked && cx.get(&path(t)).is_some()).collect();
    if let Some(other) = cx.text(&join(&join("/Characters", who), "Other traits")).filter(|o| !o.is_empty()) {
        let other = other.split(", ").map(tr_any).collect::<Vec<_>>().join(", ");
        ui.label(trf("From the job, weight or mods: {0}", &[&other]));
    }
    if here.is_empty() {
        ui.weak(tr("This character's traits can't be changed: the save is from an older version of the game."));
        return;
    }
    for (title, good) in [(tx("Positive traits"), true), (tx("Negative traits"), false)] {
        let mut list: Vec<&&Trait> = here.iter().filter(|t| t.good == good).collect();
        list.sort_by_key(|t| tr_any(t.name).to_lowercase());
        ui.add_space(6.0);
        ui.label(RichText::new(tr_any(title)).strong());
        columns(ui, 220.0, list.len(), |ui, i| {
            let (t, p) = (list[i], path(list[i]));
            let mut on = cx.flag(&p);
            let others: Vec<&&Trait> = here.iter().filter(|o| clash(t, o)).collect();
            let r = ui.checkbox(&mut on, tr_any(t.name));
            let r = match others.is_empty() {
                true => r,
                false => r.on_hover_text(trf("Can't be combined with: {0}", &[&others.iter().map(|o| tr_any(o.name)).collect::<Vec<_>>().join(", ")])),
            };
            if r.changed() {
                // The game never allows such a pair, so the other one goes.
                for o in others.into_iter().filter(|_| on) {
                    if cx.flag(&path(o)) {
                        cx.set(&path(o), false.into());
                    }
                }
                cx.set(&p, on.into());
            }
        });
    }
    ui.add_space(4.0);
    ui.weak(tr("Points are not counted. Skill levels that come with a trait are not added, so raise those in Skills."));
}

/// What has to change for `who` to be well again.
fn healing(cx: &GameCtx, who: &str) -> Vec<(String, Value)> {
    let mut out = vec![];
    let mut want = |cx: &GameCtx, p: String, v: f64| {
        if cx.num(&p).is_some_and(|now| now != v) {
            out.push((p, v.into()));
        }
    };
    for (name, best, _) in NEEDS {
        want(cx, join(&join("/Needs", who), name), best);
    }
    for (name, _) in CONDITION {
        want(cx, join(&join("/Condition", who), name), 0.0);
    }
    let infection = join("/Infection", who);
    for name in keys(cx, &infection) {
        want(cx, join(&infection, &name), -1.0);
    }
    let parts = join("/Body health", who);
    for part in keys(cx, &parts) {
        want(cx, join(&parts, &part), 100.0);
    }
    let wounds = join("/Wounds", who);
    for part in keys(cx, &wounds) {
        out.extend(closing(cx, &join(&wounds, &part)));
    }
    out
}

/// What has to change for the wounds of the part at `base` to be gone.
fn closing(cx: &GameCtx, base: &str) -> Vec<(String, Value)> {
    let marks = MARKS.iter().map(|m| join(base, m)).filter(|p| cx.flag(p)).map(|p| (p, false.into()));
    let times = TIMES.iter().chain([&INFECTED]).map(|t| join(base, t)).filter(|p| cx.num(p).is_some_and(|n| n != 0.0)).map(|p| (p, 0.0.into()));
    marks.chain(times).collect()
}

fn body(ui: &mut Ui, cx: &mut GameCtx, who: &str) {
    let (health, wounds) = (join("/Body health", who), join("/Wounds", who));
    let parts = keys(cx, &health);
    if parts.is_empty() {
        return;
    }
    panel(ui, "Body", |ui| {
        columns(ui, 330.0, parts.len(), |ui, i| {
            // cap: 100 is an unhurt part.
            cx.capped_attribute(ui, &parts[i], &join(&health, &parts[i]), 100.0, ACCENT);
        });
        if cx.get(&wounds).is_none() {
            return;
        }
        // A part stays listed until the edit is saved, so a wound can be ticked again.
        let hurt: Vec<&String> = parts.iter().filter(|k| wounded(cx, &join(&wounds, k))).collect();
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Wounds")).strong());
        if hurt.is_empty() {
            ui.weak(tr("No wounds."));
            return;
        }
        ui.weak(tr("Untick a wound to heal it."));
        columns(ui, 330.0, hurt.len(), |ui, i| {
            ui.label(tr_any(hurt[i]));
            ui.horizontal_wrapped(|ui| wound_ticks(ui, cx, &join(&wounds, hurt[i])));
        });
    });
}

fn wounded(cx: &GameCtx, p: &str) -> bool {
    MARKS.iter().any(|m| cx.flag(&join(p, m)) || cx.modified(&join(p, m))) || LASTING.iter().any(|(_, t)| cx.num(&join(p, t)).is_some_and(|n| n > 0.0) || cx.modified(&join(p, t)))
}

fn wound_ticks(ui: &mut Ui, cx: &mut GameCtx, p: &str) {
    for m in MARKS {
        let at = join(p, m);
        let mut on = cx.flag(&at);
        if (on || cx.modified(&at)) && ui.add_enabled(cx.can_edit(&at), Checkbox::new(&mut on, tr_any(m))).changed() {
            cx.set(&at, on.into());
            if let Some(t) = time_of(m).filter(|_| !on).map(|t| join(p, t)) {
                cx.set(&t, 0.0.into());
            }
        }
    }
    for (name, time) in LASTING {
        let at = join(p, time);
        let mut on = cx.num(&at).is_some_and(|n| n > 0.0);
        if (on || cx.modified(&at)) && ui.add_enabled(on && cx.can_edit(&at), Checkbox::new(&mut on, tr_any(name))).changed() {
            cx.set(&at, 0.0.into());
        }
    }
}

/// How long the wound still lasts, which the game counts down on its own.
fn time_of(mark: &str) -> Option<&'static str> {
    Some(match mark {
        "Cut" => "Cut time",
        "Bitten" => "Bite time",
        "Scratched" => "Scratch time",
        "Bleeding" => "Bleeding time",
        "Deep wound" => "Deep wound time",
        "Stitched" => "Stitch time",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HOURS: &str = "/Characters/Olin/Hours survived";
    const BEGAN: &str = "/Infection/Olin/Began at (hours, -1 for never)";

    /// Types these numbers over the hours, one after the other, and gives the start after each.
    fn typed(file: &Value, root: &mut Value, hours: &[f64]) -> Vec<f64> {
        let one = |now: &f64| {
            let was = root.pointer(HOURS).and_then(Value::as_f64).unwrap();
            *root.pointer_mut(HOURS).unwrap() = json!(now);
            let mut cx = GameCtx { root, baseline: file, tree: None, edits: vec![], archive: None, open_entry: None };
            move_infection(&mut cx, "Olin", was, *now);
            for (p, v) in cx.edits {
                // The save holds it as a 32-bit float.
                *root.pointer_mut(&p).unwrap() = json!(v.as_f64().unwrap() as f32);
            }
            root.pointer(BEGAN).and_then(Value::as_f64).unwrap()
        };
        hours.iter().map(one).collect()
    }

    fn file(began: f64) -> Value {
        json!({"Characters": {"Olin": {"Hours survived": 87.0}}, "Infection": {"Olin": {"Began at (hours, -1 for never)": began}}})
    }

    #[test]
    fn the_infection_moves_along_with_typed_hours() {
        let file = file(61.95);
        let mut root = file.clone();
        let near = |got: Vec<f64>, want: &[f64]| assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01), "{got:?}");
        near(typed(&file, &mut root, &[1.0, 18.0, 187.0]), &[0.0, 0.0, 161.95]);
        near(typed(&file, &mut root, &[9.0, 90.0]), &[0.0, 64.95]);
        near(typed(&file, &mut root, &[0.0, 87.0, 88.0]), &[0.0, 61.95, 62.95]);
        // Hours the save can't hold change nothing.
        near(typed(&file, &mut root, &[1_000_000.0]), &[62.95]);
    }

    #[test]
    fn a_start_set_by_hand_stays() {
        let sick = file(61.95);
        let mut root = sick.clone();
        *root.pointer_mut(BEGAN).unwrap() = json!(-1);
        assert_eq!(typed(&sick, &mut root, &[1.0, 187.0]), [-1.0, -1.0], "healed");
        let well = file(-1.0);
        assert_eq!(typed(&well, &mut well.clone(), &[1.0, 187.0]), [-1.0, -1.0], "never infected");
    }
}
