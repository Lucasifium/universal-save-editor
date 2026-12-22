//! One screen for the story engines whose saves are JSON: Twine games made with SugarCube,
//! TyranoScript / TyranoBuilder and Naninovel. Each keeps the game's own variables, which show
//! the way a Ren'Py game's do.

use super::screens2::{story_panels, StoryVars};
use super::*;
use crate::json_view::pointer_escape;

fn join(base: &str, key: &str) -> String {
    format!("{base}/{}", pointer_escape(key))
}

/// Whether an array is something SugarCube writes out in its own way (`["(revive:map)", …]`).
fn revived(a: &[Value]) -> Option<&str> {
    a.first()?.as_str()?.strip_prefix("(revive:")?.strip_suffix(')')
}

// ------------------------------------------------------------------ Twine (SugarCube)

pub fn is_sugarcube(root: &Value) -> bool {
    let Some(state) = root.get("state").filter(|s| s.get("index").is_some_and(Value::is_u64)) else { return false };
    let first = |k: &str| state.get(k).and_then(|l| l.get(0)).is_some_and(|m| m.get("variables").is_some_and(Value::is_object) && m.get("title").is_some());
    first("delta") || first("history")
}

/// A variable as the current moment has it, with the place of the save that last wrote it.
enum Node<'a> {
    Here(String, &'a Value),
    Map(Vec<(String, Node<'a>)>),
    List(Vec<Node<'a>>),
}

impl<'a> Node<'a> {
    /// The parts of a value written in one piece.
    fn open(self) -> Node<'a> {
        match self {
            Node::Here(p, Value::Object(m)) => Node::Map(m.iter().map(|(k, v)| (k.clone(), Node::Here(join(&p, k), v))).collect()),
            Node::Here(p, Value::Array(a)) if revived(a).is_none() => Node::List(a.iter().enumerate().map(|(i, v)| Node::Here(format!("{p}/{i}"), v)).collect()),
            other => other,
        }
    }

    /// Applies what a later moment changed. Only the first moment is written whole.
    fn change(&mut self, diff: &'a Value, ptr: &str) {
        let Value::Object(m) = diff else { return };
        let node = std::mem::replace(self, Node::List(vec![])).open();
        *self = node;
        for (k, d) in m {
            let p = join(ptr, k);
            let op = d.get(0).and_then(Value::as_u64);
            match self {
                Node::Map(all) => {
                    let at = all.iter().position(|(n, _)| n == k);
                    match (d, op, at) {
                        (Value::Number(_), _, Some(i)) => drop(all.remove(i)),
                        (Value::Array(a), Some(2), at) if a.len() == 2 => {
                            let new = Node::Here(format!("{p}/1"), &a[1]);
                            match at {
                                Some(i) => all[i].1 = new,
                                None => all.push((k.clone(), new)),
                            }
                        }
                        // A date: nothing to edit here.
                        (Value::Array(_), _, Some(i)) => drop(all.remove(i)),
                        (Value::Object(_), _, Some(i)) => all[i].1.change(d, &p),
                        _ => {}
                    }
                }
                Node::List(all) => {
                    let at = k.parse::<usize>().ok();
                    match (d, op, at) {
                        (Value::Array(a), Some(1), _) if a.len() == 3 => {
                            let (Some(from), Some(to)) = (a[1].as_u64(), a[2].as_u64()) else { continue };
                            let from = (from as usize).min(all.len());
                            all.drain(from..(to as usize).saturating_add(1).clamp(from, all.len()));
                        }
                        (Value::Array(a), Some(2), Some(i)) if a.len() == 2 && i <= all.len() => {
                            let new = Node::Here(format!("{p}/1"), &a[1]);
                            if i == all.len() {
                                all.push(new);
                            } else {
                                all[i] = new;
                            }
                        }
                        (Value::Object(_), _, Some(i)) if i < all.len() => all[i].change(d, &p),
                        _ => {}
                    }
                }
                Node::Here(..) => {}
            }
        }
    }

    fn collect(&self, label: String, out: &mut StoryVars, depth: usize) {
        match self {
            // A Map of JavaScript: a list of keys and values.
            Node::Here(p, Value::Array(a)) if revived(a) == Some("map") => {
                for (i, pair) in a.get(1).and_then(Value::as_array).into_iter().flatten().enumerate() {
                    if let (Some(k), Some(v)) = (pair.get(0).and_then(Value::as_str), pair.get(1)) {
                        out.collect(format!("{label}.{k}"), format!("{p}/1/{i}/1"), v, depth + 1);
                    }
                }
            }
            Node::Here(_, Value::Array(a)) if revived(a).is_some() => {}
            Node::Here(p, v) => out.collect(label, p.clone(), v, depth),
            Node::Map(all) if depth < 3 => all.iter().for_each(|(k, n)| n.collect(format!("{label}.{k}"), out, depth + 1)),
            Node::List(all) if depth < 3 => out.list(label, |out| all.iter().enumerate().for_each(|(i, n)| n.collect(format!("{}", i + 1), out, depth + 1))),
            _ => {}
        }
    }
}

/// The moment the player is at: its passage and the story's variables.
fn sugarcube_now(root: &Value) -> Option<(String, Vec<(String, Node<'_>)>)> {
    let state = root.get("state")?;
    let at = state.get("index")?.as_u64()? as usize;
    let mut passage = String::new();
    let vars = if let Some(moments) = state.get("delta").and_then(Value::as_array) {
        let mut vars = Node::Here("/state/delta/0/variables".into(), moments.first()?.get("variables")?);
        for (i, m) in moments.iter().enumerate().take(at.saturating_add(1)) {
            if let Some(t) = m.get("title").and_then(|t| t.as_str().or_else(|| t.get(1)?.as_str())) {
                passage = t.to_string();
            }
            match m.get("variables") {
                Some(d) if i > 0 => vars.change(d, &format!("/state/delta/{i}/variables")),
                _ => {}
            }
        }
        vars
    } else {
        let m = state.get("history")?.get(at)?;
        passage = m.get("title")?.as_str()?.to_string();
        Node::Here(format!("/state/history/{at}/variables"), m.get("variables")?)
    };
    match vars.open() {
        Node::Map(m) => Some((passage, m)),
        _ => None,
    }
}

pub fn sugarcube(ui: &mut Ui, cx: &mut GameCtx) {
    let mut all = StoryVars::default();
    let mut sub = vec![];
    if let Some((passage, vars)) = sugarcube_now(cx.root) {
        for (k, n) in &vars {
            n.collect(k.clone(), &mut all, 0);
        }
        if !passage.is_empty() {
            sub.push(trf("at the passage {0}", &[&passage]));
        }
    }
    story_panels(ui, cx, &all, tr("Story variables"), sub, None);
}

// ------------------------------------------------------------------ TyranoScript

pub fn is_tyrano(root: &Value) -> bool {
    let vars = |s: &Value| s.pointer("/stat/f").is_some_and(Value::is_object);
    vars(root) || root.get("data").and_then(Value::as_array).is_some_and(|a| a.iter().any(vars)) || is_tyrano_shared(root)
}

/// The variables every save of the game shares, with the lines read so far.
fn is_tyrano_shared(root: &Value) -> bool {
    root.get("record").and_then(Value::as_object).is_some_and(|m| m.keys().any(|k| k.starts_with("trail_")))
}

pub fn tyrano(ui: &mut Ui, cx: &mut GameCtx) {
    let mut all = StoryVars::default();
    if is_tyrano_shared(cx.root) {
        for (k, v) in cx.root.as_object().into_iter().flatten().filter(|(k, _)| *k != "record" && !k.starts_with('_')) {
            all.collect(k.clone(), join("", k), v, 0);
        }
        // Pictures seen are kept as "on", or as the list of their files.
        return story_panels(ui, cx, &all, tr("Unlocks and settings"), vec![], Some(vec![]));
    }
    let slots: Vec<usize> = cx.root.get("data").and_then(Value::as_array).map_or(vec![], |a| (0..a.len()).filter(|i| a[*i].pointer("/stat/f").is_some_and(Value::is_object)).collect());
    let base = if slots.is_empty() {
        String::new()
    } else {
        let names: Vec<String> = slots.iter().map(|i| trf("Slot {0}", &[&(i + 1)])).collect();
        let t = tabs(ui, "tyrano_slot", &names);
        format!("/data/{}", slots[t])
    };
    let sub: Vec<String> = ["title", "save_date"].iter().filter_map(|k| cx.text(&format!("{base}/{k}"))).map(|t| plain(&t)).filter(|t| !t.is_empty()).collect();
    if let Some(Value::Object(m)) = cx.get(&format!("{base}/stat/f")) {
        for (k, v) in m {
            all.collect(k.clone(), join(&format!("{base}/stat/f"), k), v, 0);
        }
    }
    story_panels(ui, cx, &all, tr("Story variables"), sub, None);
}

/// Text without the tags a game may put in it, cut to a line.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag && out.chars().count() < 60 => out.push(if c.is_control() { ' ' } else { c }),
            _ => {}
        }
    }
    out.trim().to_string()
}

// ------------------------------------------------------------------ Naninovel

/// The services in the save: their names, and where their state is.
fn services(root: &Value) -> Vec<(&str, String, &Value)> {
    let list = |k: &str| root.pointer(&format!("/objectJsonMap/{k}")).and_then(Value::as_array);
    let (Some(names), Some(states)) = (list("keys"), list("values")) else { return vec![] };
    let names = names.iter().filter_map(|n| n.as_str().map(|n| n.split(',').next().unwrap_or(n)));
    names.zip(states).enumerate().map(|(i, (n, s))| (n, format!("/objectJsonMap/values/{i}"), s)).collect()
}

pub fn is_naninovel(root: &Value) -> bool {
    services(root).iter().any(|(n, _, s)| n.starts_with("Naninovel.") && s.is_object())
}

pub fn naninovel(ui: &mut Ui, cx: &mut GameCtx) {
    let mut all = StoryVars::default();
    let mut unlocks = vec![];
    let found = services(cx.root);
    // The game's own state has no slot: it is shared by every save.
    let shared = !found.iter().any(|(n, ..)| n.starts_with("Naninovel.") && n.ends_with("+GameState"));
    for (name, at, state) in &found {
        if !name.starts_with("Naninovel.") {
            // Something the game itself keeps: `Game.InventoryService+State` as `InventoryService`.
            let short = name.split('+').next().and_then(|n| n.rsplit('.').next()).unwrap_or(name);
            all.collect(short.to_string(), at.clone(), state, 0);
            continue;
        }
        for list in ["GlobalVariables", "LocalVariables"] {
            for (i, v) in state.get(list).and_then(Value::as_array).into_iter().flatten().enumerate() {
                let Some(label) = v.get("name").and_then(Value::as_str) else { continue };
                let at = format!("{at}/{list}/{i}/value");
                // Which of the three it is; versions before 1.19 keep text only.
                let part = v.pointer("/value/type").and_then(Value::as_u64).map(|t| ["/stringValue", "/numericValue", "/booleanValue"].get(t as usize).copied());
                let at = match part {
                    Some(Some(p)) => format!("{at}{p}"),
                    Some(None) => continue,
                    None => at,
                };
                if let Some(v) = cx.root.pointer(&at) {
                    all.collect(label.to_string(), at, v, 0);
                }
            }
        }
        if name.contains("UnlockableManager") {
            for map in state.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k, v.get("keys")?.as_array()?, v.get("values")?.as_array()?))) {
                for (i, (k, v)) in map.1.iter().zip(map.2).enumerate() {
                    if let (Some(k), Value::Bool(_)) = (k.as_str(), v) {
                        let at = format!("{}/values/{i}", join(at, map.0));
                        unlocks.push(at.clone());
                        all.collect(k.to_string(), at, v, 0);
                    }
                }
            }
        }
    }
    let sub: Vec<String> = cx.text("/playbackSpot/scriptPath").or_else(|| cx.text("/playbackSpot/scriptName")).filter(|s| !s.is_empty()).map(|s| trf("in the script {0}", &[&s])).into_iter().collect();
    let title = if shared { tr("Unlocks and settings") } else { tr("Story variables") };
    story_panels(ui, cx, &all, title, sub, shared.then_some(unlocks));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sorted(mut v: Vec<(String, String)>) -> Vec<(String, String)> {
        v.sort();
        v
    }

    /// The variables are those of the current moment, at the place that last wrote them.
    #[test]
    fn a_twine_save_shows_the_current_moment() {
        let root = json!({"id": "a-story", "state": {"index": 2, "delta": [
            {"title": "Start", "variables": {"gold": 120, "torch": true, "bag": {"rope": 1}, "list": [1, 2, 3], "met": ["(revive:map)", [["Bob", 4]]], "seen": ["(revive:set)", ["a"]]}},
            {"title": [2, "Forest"], "variables": {"gold": [2, 95], "bag": {"rope": [2, 5]}, "lamp": [2, {"oil": 7}]}},
            {"title": [2, "Cave"], "variables": {"torch": 0, "list": {"~0": [1, 2, 2], "0": [2, 9]}, "lamp": {"oil": [2, 6]}}},
            {"title": [2, "Lake"], "variables": {"gold": [2, 1]}}
        ]}});
        assert!(is_sugarcube(&root));
        let (passage, vars) = sugarcube_now(&root).unwrap();
        assert_eq!(passage, "Cave");
        let mut all = StoryVars::default();
        vars.iter().for_each(|(k, n)| n.collect(k.clone(), &mut all, 0));
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            sorted(all.numbers),
            [s("bag.rope", "/state/delta/1/variables/bag/rope/1"), s("gold", "/state/delta/1/variables/gold/1"), s("lamp.oil", "/state/delta/2/variables/lamp/oil/1"), s("met.Bob", "/state/delta/0/variables/met/1/0/1")]
        );
        assert!(all.flags.is_empty(), "the torch is gone");
        let rows = &all.lists[0];
        assert_eq!((rows.0.as_str(), sorted(rows.1.clone())), ("list", vec![s("1", "/state/delta/2/variables/list/0/1"), s("2", "/state/delta/0/variables/list/1")]));
        let old = json!({"state": {"index": 0, "history": [{"title": "Start", "variables": {"gold": 1}}]}});
        assert_eq!(sugarcube_now(&old).unwrap().1.len(), 1);
        for bad in [json!({"state": {"index": 0, "delta": []}}), json!({"state": {"index": 0}}), json!({"state": 5}), json!([])] {
            assert!(!is_sugarcube(&bad));
            assert!(sugarcube_now(&bad).is_none());
        }
    }

    #[test]
    fn the_other_engines_are_told_by_their_shape() {
        assert!(is_tyrano(&json!({"data": [{"title": ""}, {"stat": {"f": {"gold": 1}}}]})));
        assert!(is_tyrano(&json!({"record": {"trail_first_ks": 3}, "seen": true})));
        assert!(!is_tyrano(&json!({"data": [{"stat": {"f": 5}}], "record": {"best": 3}})));
        let nani = json!({"objectJsonMap": {"keys": ["Naninovel.CustomVariableManager+GameState, Elringus.Naninovel.Runtime"], "values": [{"LocalVariables": []}]}});
        assert!(is_naninovel(&nani) && !is_naninovel(&json!({"objectJsonMap": {"keys": ["Game.X, A"], "values": [{}]}})));
        assert_eq!(plain("<b>Day 1</b>\nnoon"), "Day 1 noon");
    }
}
