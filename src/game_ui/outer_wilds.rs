//! Outer Wilds: the ship log by place and the signals of the signalscope, each with a tick.

use super::tick_groups::{self, Group, Tick};
use super::{panel, quick_action, GameCtx};
use crate::fmt::outer_wilds_names::{LOG, SIGNALS};
use crate::i18n::tr;
use eframe::egui::Ui;
use serde_json::{json, Value};

const FACTS: &str = "/shipLogFactSaves";
/// The order of a fact that isn't known yet.
const UNKNOWN: i64 = -1;

fn order(cx: &GameCtx, fact: &str) -> i64 {
    cx.int(&format!("{FACTS}/{fact}/revealOrder")).unwrap_or(UNKNOWN)
}

/// The facts the save holds for a log entry: `CT_CHERT_X1`, `CT_CHERT_R1` and so on.
fn facts(cx: &GameCtx, entry: &str) -> Vec<String> {
    let of = |id: &str| {
        entry.split('|').any(|e| {
            id.strip_prefix(e).and_then(|r| r.strip_prefix("_X").or_else(|| r.strip_prefix("_R"))).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
    };
    cx.get(FACTS).and_then(Value::as_object).map(|all| all.keys().filter(|id| of(id)).cloned().collect()).unwrap_or_default()
}

/// Makes the facts known, or hides them again. A fact the file already held known gets its old place back.
fn reveal(cx: &mut GameCtx, ids: &[String], on: bool) {
    // Places the file held stay free, so that an entry hidden and shown again gets its own back.
    let held = [cx.root, cx.baseline].map(|v| v.pointer(FACTS).and_then(Value::as_object).into_iter().flatten().filter_map(|(_, f)| f.get("revealOrder")?.as_i64()).max());
    let mut last = held.into_iter().flatten().max().unwrap_or(UNKNOWN);
    for id in ids {
        if (order(cx, id) > UNKNOWN) == on {
            continue;
        }
        let at = format!("{FACTS}/{id}");
        let was = cx.baseline.pointer(&at).filter(|f| (f["revealOrder"].as_i64().unwrap_or(UNKNOWN) > UNKNOWN) == on).cloned();
        let to = was.unwrap_or_else(|| {
            last += i64::from(on);
            json!({"revealOrder": if on { last } else { UNKNOWN }, "read": on, "newlyRevealed": false})
        });
        for key in ["revealOrder", "read", "newlyRevealed"] {
            let p = format!("{at}/{key}");
            if cx.get(&p).is_some_and(|v| *v != to[key]) && !to[key].is_null() {
                cx.set(&p, to[key].clone());
            }
        }
    }
}

fn log(ui: &mut Ui, cx: &mut GameCtx) {
    let mut ids: Vec<Vec<Vec<String>>> = vec![];
    let mut groups = vec![];
    for (place, entries) in LOG {
        let held: Vec<(&str, Vec<String>)> = entries.iter().map(|(id, name)| (*name, facts(cx, id))).filter(|(_, f)| !f.is_empty()).collect();
        if held.is_empty() {
            continue;
        }
        let ticks = held
            .iter()
            .map(|(name, f)| {
                let known = f.iter().filter(|id| order(cx, id) > UNKNOWN).count();
                Tick {
                    name: if known > 0 && known < f.len() { format!("{name} ({known} / {})", f.len()) } else { name.to_string() },
                    on: known == f.len(),
                    changed: f.iter().any(|id| cx.modified(&format!("{FACTS}/{id}/revealOrder"))),
                    can_edit: cx.can_edit(&format!("{FACTS}/{}/revealOrder", f[0])),
                }
            })
            .collect();
        groups.push(Group { title: place.to_string(), ticks });
        ids.push(held.into_iter().map(|h| h.1).collect());
    }
    if groups.is_empty() {
        return;
    }
    panel(ui, tr("Ship log"), |ui| {
        let open = groups.iter().any(|g| g.ticks.iter().any(|t| !t.on));
        if quick_action(ui, tr("Fill the whole ship log"), tr("Marks every entry of the ship log as found and read."), open, tr("There is nothing left to change.")) {
            let all: Vec<String> = ids.iter().flatten().flatten().cloned().collect();
            reveal(cx, &all, true);
        }
        ui.weak(tr("A tick reveals everything an entry has to say. Two numbers after a name show how much of it is known."));
        if let Some((g, i)) = tick_groups::show(ui, "outer_wilds_log", &groups) {
            reveal(cx, &ids[g][i], !groups[g].ticks[i].on);
        }
    });
}

fn learn(cx: &mut GameCtx, signal: u32, frequency: usize, on: bool) {
    let p = format!("/knownSignals/{signal}");
    if cx.get(&p).is_some() && cx.flag(&p) != on {
        cx.set(&p, json!(on));
    }
    let f = format!("/knownFrequencies/{frequency}");
    if on && cx.get(&f).is_some() && !cx.flag(&f) {
        cx.set(&f, json!(true));
    }
    // A band only the ticks taken away again had brought goes with the last of them.
    if !on && cx.flag(&f) && cx.baseline.pointer(&f) == Some(&json!(false)) {
        let others = SIGNALS.iter().filter(|(_, n, _)| *n == frequency).flat_map(|(_, _, l)| l.iter());
        if !others.into_iter().any(|(id, _)| *id != signal && cx.flag(&format!("/knownSignals/{id}"))) {
            cx.set(&f, json!(false));
        }
    }
}

fn signals(ui: &mut Ui, cx: &mut GameCtx) {
    let held = |cx: &GameCtx, id: u32| cx.get(&format!("/knownSignals/{id}")).is_some();
    let mut at = vec![];
    let mut groups = vec![];
    for (band, frequency, list) in SIGNALS {
        let list: Vec<_> = list.iter().filter(|(id, _)| held(cx, *id)).collect();
        if list.is_empty() {
            continue;
        }
        let ticks = list
            .iter()
            .map(|(id, name)| {
                let p = format!("/knownSignals/{id}");
                Tick { name: name.to_string(), on: cx.flag(&p), changed: cx.modified(&p), can_edit: cx.can_edit(&p) }
            })
            .collect();
        groups.push(Group { title: band.to_string(), ticks });
        at.push(list.iter().map(|(id, _)| (*id, *frequency)).collect::<Vec<_>>());
    }
    if groups.is_empty() {
        return;
    }
    panel(ui, tr("Signals"), |ui| {
        let open = groups.iter().any(|g| g.ticks.iter().any(|t| !t.on));
        if quick_action(ui, tr("Learn every signal"), tr("The signalscope then knows every signal and frequency listed here."), open, tr("There is nothing left to change.")) {
            for &(id, frequency) in at.iter().flatten() {
                learn(cx, id, frequency, true);
            }
        }
        if let Some((g, i)) = tick_groups::show(ui, "outer_wilds_signals", &groups) {
            let (id, frequency) = at[g][i];
            learn(cx, id, frequency, !groups[g].ticks[i].on);
        }
    });
}

pub fn show(ui: &mut Ui, cx: &mut GameCtx) {
    log(ui, cx);
    signals(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Value {
        json!({
            "shipLogFactSaves": {
                "CT_CHERT_X1": {"id": "CT_CHERT_X1", "revealOrder": 4, "read": true, "newlyRevealed": false},
                "CT_CHERT_R1": {"id": "CT_CHERT_R1", "revealOrder": -1, "read": false, "newlyRevealed": false},
                "CT_CHERT_LOG_X1": {"id": "CT_CHERT_LOG_X1", "revealOrder": -1, "read": false, "newlyRevealed": false},
            },
            "knownSignals": {"10": false},
            "knownFrequencies": [false, false],
        })
    }

    fn edits(root: &Value, change: impl FnOnce(&mut GameCtx)) -> Value {
        let mut cx = GameCtx { root, baseline: root, tree: None, edits: vec![], archive: None, open_entry: None };
        change(&mut cx);
        let mut out = root.clone();
        for (p, v) in cx.edits {
            *out.pointer_mut(&p).unwrap() = v;
        }
        out
    }

    #[test]
    fn an_entry_reveals_only_its_own_facts() {
        let root = save();
        let out = edits(&root, |cx| {
            let ids = facts(cx, "CT_CHERT");
            assert_eq!(ids.len(), 2);
            reveal(cx, &ids, true);
        });
        let all = &out["shipLogFactSaves"];
        assert_eq!(all["CT_CHERT_X1"], root["shipLogFactSaves"]["CT_CHERT_X1"]);
        assert_eq!((&all["CT_CHERT_R1"]["revealOrder"], &all["CT_CHERT_R1"]["read"]), (&json!(5), &json!(true)));
        assert_eq!(all["CT_CHERT_LOG_X1"]["revealOrder"], -1);
    }

    #[test]
    fn a_signal_brings_its_frequency() {
        let root = save();
        let out = edits(&root, |cx| learn(cx, 10, 1, true));
        assert_eq!((&out["knownSignals"]["10"], &out["knownFrequencies"]), (&json!(true), &json!([false, true])));
        let mut cx = GameCtx { root: &out, baseline: &root, tree: None, edits: vec![], archive: None, open_entry: None };
        learn(&mut cx, 10, 1, false);
        assert!(cx.edits.contains(&("/knownFrequencies/1".to_string(), json!(false))));
    }

    #[test]
    fn names_are_listed_once() {
        let mut ids: Vec<&str> = LOG.iter().flat_map(|(_, l)| l.iter()).flat_map(|(id, _)| id.split('|')).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n);
        let mut signals: Vec<u32> = SIGNALS.iter().flat_map(|(_, _, l)| l.iter().map(|s| s.0)).collect();
        let n = signals.len();
        signals.sort_unstable();
        signals.dedup();
        assert_eq!(signals.len(), n);
    }
}
