//! FTL: Faster Than Light: buttons for the unlocks of a profile and for the crew of a run.

use super::{quick_action, GameCtx};
use crate::i18n::tr;
use eframe::egui::Ui;
use serde_json::Value;

/// The pointers below `at` two levels down whose value passes `keep`.
fn below(cx: &GameCtx, at: &str, keep: impl Fn(&str, &Value) -> bool) -> Vec<String> {
    let esc = |k: &str| k.replace('~', "~0").replace('/', "~1");
    let Some(all) = cx.get(at).and_then(Value::as_object) else { return vec![] };
    all.iter().flat_map(|(a, m)| m.as_object().into_iter().flatten().filter(|(b, v)| keep(b, v)).map(move |(b, _)| format!("{at}/{}/{}", esc(a), esc(b)))).collect()
}

pub fn profile(ui: &mut Ui, cx: &mut GameCtx) {
    let locked = below(cx, "/Ships", |_, v| *v == Value::Bool(false));
    if quick_action(ui, tr("Unlock every ship"), tr("Unlocks every ship with all its layouts."), !locked.is_empty(), tr("There is nothing left to change.")) {
        for p in locked {
            cx.set(&p, true.into());
        }
    }
}

/// What two masteries take a human, and everyone else.
static FULL: [(&str, i64, i64); 6] = [("Piloting", 26, 30), ("Engines", 26, 30), ("Shields", 100, 110), ("Weapons", 116, 130), ("Repair skill", 32, 36), ("Combat", 14, 16)];

/// What the skill at `p` holds once fully trained, if it isn't yet.
fn left(cx: &GameCtx, p: &str) -> Option<i64> {
    let (who, skill) = p.rsplit_once('/')?;
    let full = FULL.iter().find(|f| f.0 == skill)?;
    let most = if who.ends_with("(human)") { full.1 } else { full.2 };
    (cx.int(p)? < most).then_some(most)
}

pub fn run(ui: &mut Ui, cx: &mut GameCtx) {
    let skills: Vec<(String, i64)> = below(cx, "/Crew", |k, _| FULL.iter().any(|f| f.0 == k)).into_iter().filter_map(|p| left(cx, &p).map(|n| (p, n))).collect();
    if quick_action(ui, tr("Train the whole crew"), tr("Gives every crew member both masteries of all six skills."), !skills.is_empty(), tr("There is nothing left to change.")) {
        for (p, n) in skills {
            cx.set(&p, n.into());
        }
    }
}
