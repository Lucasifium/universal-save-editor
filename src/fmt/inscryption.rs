//! The decks in an Inscryption save. The file is what Unity's Odin serializer writes: every
//! object has an `$id`, a `$type` is spelled out (`"13|Name"`) the first time and only numbered
//! after that, and an object met again is written as `$iref:<id>`. So a change to a deck can move
//! where a type or an object has to be spelled out; `tidy` puts that right for the whole file.

use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const MOD: &str = "DiskCardGame.CardModificationInfo, Assembly-CSharp";
const MOD_LIST: &str = "System.Collections.Generic.List`1[[DiskCardGame.CardModificationInfo, Assembly-CSharp]], mscorlib";

/// The items of a list as Odin writes it.
pub fn items(list: Option<&Value>) -> &[Value] {
    list.and_then(|l| l.get("$rcontent")).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Whether `v` is a list as Odin writes it, and not a stand-in such as `$iref:5`.
pub fn is_list(v: &Value) -> bool {
    v.get("$rcontent").is_some_and(Value::is_array)
}

/// `list` holding `items` instead.
pub fn with_items(list: &Value, items: Vec<Value>) -> Value {
    let mut out = list.clone();
    out["$rlength"] = Value::from(items.len());
    out["$rcontent"] = Value::Array(items);
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    /// The list of what was done to this card, where the save has one.
    mods: Option<Value>,
    /// Where that list stands among the others.
    at: usize,
    /// Changes in that list that the file writes out in an earlier place.
    shared: Vec<Value>,
}

impl Card {
    pub fn new(id: &str) -> Card {
        Card { id: id.into(), mods: Some(json!({"$id": null, "$type": MOD_LIST, "$rlength": 0, "$rcontent": []})), at: usize::MAX, shared: vec![] }
    }
}

/// The key of a card's changes: its id, numbered from the second copy on.
fn key(cards: &[Card], i: usize) -> String {
    let before = cards[..i].iter().filter(|c| c.id == cards[i].id).count();
    if before == 0 {
        cards[i].id.clone()
    } else {
        format!("{}#{before}", cards[i].id)
    }
}

/// The cards of a deck object, or nothing when it isn't one.
pub fn deck(v: &Value) -> Option<Vec<Card>> {
    let ids = v.get("cardIds")?.get("$rcontent")?.as_array()?;
    let mods = v.get("cardIdModInfos")?.get("$rcontent")?.as_array()?;
    let mut cards = vec![];
    for id in ids {
        cards.push(Card { id: id.as_str()?.into(), mods: None, at: usize::MAX, shared: vec![] });
    }
    for i in 0..cards.len() {
        let k = key(&cards, i);
        if let Some(at) = mods.iter().position(|m| m["$k"] == k.as_str()) {
            cards[i].mods = Some(mods[at].get("$v")?.clone());
            cards[i].at = at;
        }
    }
    Some(cards)
}

/// The cards of the deck at `at`, with what they share with other places in the file filled in.
pub fn deck_in(root: &Value, at: &str) -> Option<Vec<Card>> {
    let mut cards = deck(root.pointer(at)?)?;
    let refs = |c: &Card| -> Vec<u64> { items(c.mods.as_ref()).iter().filter_map(reference).collect() };
    if cards.iter().any(|c| !refs(c).is_empty()) {
        let mut all = HashMap::new();
        objects(root, &mut all);
        for c in &mut cards {
            c.shared = refs(c).iter().filter_map(|id| all.get(id).map(|o| (*o).clone())).collect();
        }
    }
    Some(cards)
}

/// The id in an `$iref:<id>`.
fn reference(v: &Value) -> Option<u64> {
    v.as_str()?.strip_prefix("$iref:")?.parse().ok()
}

/// The deck object `v` with these cards in it. Changes left over from a card it no longer has go.
pub fn with_deck(v: &Value, cards: &[Card]) -> Value {
    let mut out = v.clone();
    out["cardIds"] = with_items(&v["cardIds"], cards.iter().map(|c| Value::from(c.id.as_str())).collect());
    let mut order: Vec<usize> = (0..cards.len()).collect();
    order.sort_by_key(|&i| cards[i].at);
    let mods = order.into_iter().filter_map(|i| Some(json!({"$k": key(cards, i), "$v": cards[i].mods.as_ref()?}))).collect();
    out["cardIdModInfos"] = with_items(&v["cardIdModInfos"], mods);
    out
}

/// Every type the file spells out, by its number.
fn types(v: &Value, out: &mut HashMap<u64, String>) {
    match v {
        Value::Object(m) => {
            if let Some((n, name)) = m.get("$type").and_then(Value::as_str).and_then(|t| t.split_once('|')) {
                if let Ok(n) = n.parse() {
                    out.insert(n, name.to_string());
                }
            }
            m.values().for_each(|x| types(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| types(x, out)),
        _ => {}
    }
}

/// Every object by its id.
fn objects<'a>(v: &'a Value, out: &mut HashMap<u64, &'a Value>) {
    match v {
        Value::Object(m) => {
            if let Some(id) = m.get("$id").and_then(Value::as_u64) {
                out.insert(id, v);
            }
            m.values().for_each(|x| objects(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| objects(x, out)),
        _ => {}
    }
}

/// An empty change to a card, shaped like the ones the save already has. A save without any gets
/// the shape the game writes.
pub fn blank_mod(root: &Value) -> Value {
    fn find(v: &Value) -> Option<&Value> {
        match v {
            Value::Object(m) if m.contains_key("attackAdjustment") && m.get("abilities").is_some_and(is_list) => Some(v),
            Value::Object(m) => m.values().find_map(find),
            Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    let mut names = HashMap::new();
    types(root, &mut names);
    find(root).and_then(|m| emptied(m, &names)).unwrap_or_else(standard_mod)
}

fn emptied(like: &Value, names: &HashMap<u64, String>) -> Option<Value> {
    let mut out = like.as_object()?.clone();
    for (k, v) in out.iter_mut() {
        *v = match v {
            _ if k == "$id" => Value::Null,
            _ if k == "$type" => Value::from(MOD),
            Value::Bool(_) => Value::Bool(false),
            Value::Number(_) => Value::from(0),
            Value::Object(m) if m.contains_key("$rcontent") => {
                let name = match m.get("$type")? {
                    Value::String(t) => t.split_once('|')?.1,
                    n => names.get(&n.as_u64()?)?,
                };
                json!({"$id": null, "$type": name, "$rlength": 0, "$rcontent": []})
            }
            _ => Value::Null,
        };
    }
    Some(Value::Object(out))
}

fn standard_mod() -> Value {
    let list = |of: &str| {
        let of = if of == "System.String" { "System.String, mscorlib".to_string() } else { format!("DiskCardGame.{of}, Assembly-CSharp") };
        json!({"$id": null, "$type": format!("System.Collections.Generic.List`1[[{of}]], mscorlib"), "$rlength": 0, "$rcontent": []})
    };
    json!({
        "$id": null, "$type": MOD, "singletonId": null, "nameReplacement": null, "attackAdjustment": 0, "healthAdjustment": 0,
        "abilities": list("Ability"), "negateAbilities": list("Ability"), "bloodCostAdjustment": 0, "bonesCostAdjustment": 0,
        "energyCostAdjustment": 0, "nullifyGemsCost": false, "addGemCost": list("GemType"), "gemify": false,
        "specialAbilities": list("SpecialTriggeredAbility"), "statIcon": 0, "fromCardMerge": false, "fromDuplicateMerge": false,
        "fromTotem": false, "fromLatch": false, "fromOverclock": false, "sideDeckMod": false, "nonCopyable": false,
        "transformerBeastCardId": null, "deathCardInfo": null, "bountyHunterInfo": null, "buildACardPortraitInfo": null,
        "decalIds": list("System.String"),
    })
}

/// Which of a change's own marks say that something else made it, so it isn't one to add to.
fn plain(m: &Value) -> bool {
    m.get("abilities").is_some_and(is_list) && m["singletonId"].is_null() && m["nameReplacement"].is_null() && ["fromCardMerge", "fromDuplicateMerge", "fromTotem", "fromLatch", "sideDeckMod"].iter().all(|k| m[*k] != true)
}

impl Card {
    /// The changes made to the card.
    fn mods(&self) -> impl Iterator<Item = &Value> {
        self.own().chain(&self.shared)
    }

    /// The changes written out in the card's own list, which are the ones that can be altered.
    fn own(&self) -> impl Iterator<Item = &Value> {
        items(self.mods.as_ref()).iter().filter(|m| m.is_object())
    }

    /// What was added to `attackAdjustment` or `healthAdjustment`, all changes together.
    pub fn total(&self, what: &str) -> i64 {
        self.mods().filter_map(|m| m[what].as_i64()).sum()
    }

    /// The numbers of the sigils that were added.
    pub fn sigils(&self) -> Vec<usize> {
        self.mods().flat_map(|m| items(m.get("abilities"))).filter_map(|a| a.as_u64().map(|a| a as usize)).collect()
    }

    /// Whether the added sigil `n` can be taken away here.
    pub fn owns_sigil(&self, n: usize) -> bool {
        self.own().any(|m| items(m.get("abilities")).iter().any(|a| a.as_u64() == Some(n as u64)))
    }

    /// Runs `change` on the card's own change, made from `blank` when it has none yet.
    fn edit(&mut self, blank: &Value, change: impl FnOnce(&mut Value)) {
        let Some(list) = self.mods.as_ref().filter(|l| is_list(l)) else { return };
        let mut all = items(Some(list)).to_vec();
        let at = all.iter().position(plain).unwrap_or_else(|| {
            all.push(blank.clone());
            all.len() - 1
        });
        change(&mut all[at]);
        self.mods = Some(with_items(list, all));
    }

    pub fn can_change(&self) -> bool {
        self.mods.as_ref().is_some_and(is_list)
    }

    pub fn set_total(&mut self, what: &str, to: i64, blank: &Value) {
        let by = to - self.total(what);
        self.edit(blank, |m| m[what] = Value::from(m[what].as_i64().unwrap_or(0) + by));
    }

    pub fn add_sigil(&mut self, n: usize, blank: &Value) {
        self.edit(blank, |m| {
            let mut held = items(m.get("abilities")).to_vec();
            held.push(Value::from(n));
            m["abilities"] = with_items(&m["abilities"], held);
        });
    }

    /// Takes away the added sigil `n`, whichever change brought it.
    pub fn remove_sigil(&mut self, n: usize) {
        let Some(list) = self.mods.as_ref().filter(|l| is_list(l)) else { return };
        let mut all = items(Some(list)).to_vec();
        for m in all.iter_mut().filter(|m| m.is_object()) {
            let mut held = items(m.get("abilities")).to_vec();
            if let Some(i) = held.iter().position(|a| a.as_u64() == Some(n as u64)) {
                held.remove(i);
                m["abilities"] = with_items(&m["abilities"], held);
                break;
            }
        }
        self.mods = Some(with_items(list, all));
    }
}

struct Tidy<'a> {
    names: HashMap<u64, String>,
    numbers: HashMap<String, u64>,
    objects: HashMap<u64, &'a Value>,
    next: u64,
    typed: HashSet<u64>,
    written: HashSet<u64>,
}

impl Tidy<'_> {
    fn fix(&mut self, v: &mut Value) {
        if let Some(id) = reference(v) {
            // The place this pointed to is gone: the object itself goes here.
            match self.objects.get(&id) {
                Some(o) if !self.written.contains(&id) => *v = (*o).clone(),
                _ => return,
            }
        }
        match v {
            Value::Object(m) => {
                if let Some(id) = m.get("$id").and_then(Value::as_u64) {
                    if !self.written.insert(id) {
                        *v = Value::from(format!("$iref:{id}"));
                        return;
                    }
                } else if m.contains_key("$id") {
                    m.insert("$id".into(), Value::from(self.next));
                    self.next += 1;
                }
                if let Some(t) = m.get_mut("$type") {
                    self.fix_type(t);
                }
                m.values_mut().for_each(|x| self.fix(x));
            }
            Value::Array(a) => a.iter_mut().for_each(|x| self.fix(x)),
            _ => {}
        }
    }

    fn fix_type(&mut self, t: &mut Value) {
        let n = match &*t {
            Value::String(s) => match s.split_once('|').and_then(|(n, _)| n.parse().ok()) {
                Some(n) => n,
                None => {
                    let new = self.names.keys().max().map_or(0, |m| m + 1);
                    let n = *self.numbers.entry(s.clone()).or_insert(new);
                    self.names.insert(n, s.clone());
                    n
                }
            },
            n => match n.as_u64() {
                Some(n) => n,
                None => return,
            },
        };
        let Some(name) = self.names.get(&n) else { return };
        *t = if self.typed.insert(n) { Value::from(format!("{n}|{name}")) } else { Value::from(n) };
    }
}

/// `root` with `at` replaced, as the pointers to set and their values: that one, and whatever
/// else in the file has to be spelled out or numbered differently because of it.
pub fn change(root: &Value, at: &str, to: Value) -> Vec<(String, Value)> {
    let mut new = root.clone();
    let Some(place) = new.pointer_mut(at) else { return vec![] };
    *place = to;
    let mut t = Tidy { names: HashMap::new(), numbers: HashMap::new(), objects: HashMap::new(), next: 0, typed: HashSet::new(), written: HashSet::new() };
    types(root, &mut t.names);
    t.numbers = t.names.iter().map(|(n, s)| (s.clone(), *n)).collect();
    objects(root, &mut t.objects);
    t.next = t.objects.keys().max().map_or(0, |m| m + 1);
    t.fix(&mut new);
    let mut out = vec![];
    if let (Some(a), Some(b)) = (root.pointer(at), new.pointer(at)) {
        if a != b {
            out.push((at.to_string(), b.clone()));
        }
    }
    differences(root, &new, "", at, &mut out);
    out
}

/// The changed values outside `skip`.
fn differences(a: &Value, b: &Value, p: &str, skip: &str, out: &mut Vec<(String, Value)>) {
    if a == b || p == skip {
        return;
    }
    let same_keys = |x: &Map<String, Value>, y: &Map<String, Value>| x.len() == y.len() && x.keys().zip(y.keys()).all(|(k, l)| k == l);
    match (a, b) {
        (Value::Object(x), Value::Object(y)) if same_keys(x, y) => {
            for (k, v) in x {
                differences(v, &y[k], &format!("{p}/{}", crate::tree::esc(k)), skip, out);
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                differences(v, w, &format!("{p}/{i}"), skip, out);
            }
        }
        _ => out.push((p.to_string(), b.clone())),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn a_mod(id: u64, ty: Value, list: Value, attack: i64) -> Value {
        json!({"$id": id, "$type": ty, "singletonId": null, "nameReplacement": null, "attackAdjustment": attack, "healthAdjustment": 0,
            "abilities": {"$id": id + 1, "$type": list, "$rlength": 1, "$rcontent": [15]}, "gemify": false, "fromCardMerge": false, "deathCardInfo": null})
    }

    /// A save as small as it can be: two Wolves (the first one changed) and a Stoat, with that
    /// change named again further on.
    pub fn save() -> Value {
        let deck = json!({"$id": 1, "$type": "1|Deck", "cardIds": {"$id": 2, "$type": "2|Strings", "$rlength": 3, "$rcontent": ["Wolf", "Stoat", "Wolf"]}, "boonIds": null,
            "cardIdModInfos": {"$id": 3, "$type": "3|Dictionary", "comparer": {"$id": 4, "$type": "4|Comparer"}, "$rlength": 3, "$rcontent": [
                {"$k": "Wolf", "$v": {"$id": 5, "$type": format!("5|{MOD_LIST}"), "$rlength": 1, "$rcontent": [a_mod(6, json!(format!("6|{MOD}")), json!("7|Abilities"), 2)]}},
                {"$k": "Wolf#1", "$v": {"$id": 8, "$type": 5, "$rlength": 0, "$rcontent": []}},
                {"$k": "Stoat", "$v": {"$id": 9, "$type": 5, "$rlength": 0, "$rcontent": []}}]}});
        json!({"$id": 0, "$type": "0|SaveFile", "currentRun": {"$id": 20, "$type": "8|Run", "playerDeck": deck, "currency": 5,
                "consumables": {"$id": 21, "$type": 2, "$rlength": 1, "$rcontent": ["Pliers"]}, "playerLives": 2, "maxPlayerLives": 2, "skullTeeth": 1},
            "deathCardMods": {"$id": 10, "$type": 5, "$rlength": 2, "$rcontent": ["$iref:6", a_mod(11, json!(6), json!(7), 1)]},
            "gbcData": {"currency": 3, "packsOpened": 1}})
    }

    fn apply(root: &Value, edits: Vec<(String, Value)>) -> Value {
        let mut out = root.clone();
        for (p, v) in edits {
            *out.pointer_mut(&p).unwrap() = v;
        }
        out
    }

    /// Every type is spelled out the first time and numbered after, every id is used once, and
    /// every `$iref` comes after its object: what the game's reader needs.
    pub fn sound(root: &Value) {
        fn walk(v: &Value, types: &mut HashSet<u64>, ids: &mut HashSet<u64>) {
            match v {
                Value::Object(m) => {
                    if let Some(id) = m.get("$id") {
                        assert!(ids.insert(id.as_u64().unwrap()), "id {id} twice");
                    }
                    match m.get("$type") {
                        Some(Value::String(s)) => assert!(types.insert(s.split_once('|').unwrap().0.parse().unwrap()), "{s} spelled out twice"),
                        Some(n) => assert!(types.contains(&n.as_u64().unwrap()), "type {n} not spelled out yet"),
                        None => {}
                    }
                    if let Some(n) = m.get("$rlength") {
                        assert_eq!(n.as_u64().unwrap() as usize, m["$rcontent"].as_array().unwrap().len());
                    }
                    m.values().for_each(|x| walk(x, types, ids));
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, types, ids)),
                Value::String(s) if s.starts_with("$iref:") => assert!(ids.contains(&s[6..].parse().unwrap()), "{s} before its object"),
                _ => {}
            }
        }
        walk(root, &mut HashSet::new(), &mut HashSet::new());
    }

    const DECK: &str = "/currentRun/playerDeck";

    #[test]
    fn cards_come_and_go() {
        let root = save();
        sound(&root);
        let v = root.pointer(DECK).unwrap();
        let mut cards = deck(v).unwrap();
        assert_eq!(cards.iter().map(|c| c.total("attackAdjustment")).collect::<Vec<_>>(), [2, 0, 0]);
        assert_eq!(with_deck(v, &cards), *v, "nothing changed");
        assert!(change(&root, DECK, v.clone()).is_empty());

        // The first Wolf holds the spelled-out types and the change named again later.
        cards.remove(0);
        let edits = change(&root, DECK, with_deck(v, &cards));
        let out = apply(&root, edits);
        sound(&out);
        assert_eq!(out.pointer("/deathCardMods/$rcontent/0/attackAdjustment"), Some(&json!(2)), "the shared change lives on");
        assert_eq!(out.pointer(&format!("{DECK}/cardIds/$rcontent")), Some(&json!(["Stoat", "Wolf"])));
        assert_eq!(deck(out.pointer(DECK).unwrap()).unwrap().len(), 2);

        let blank = blank_mod(&root);
        cards.push(Card::new("Mantis"));
        cards[2].set_total("healthAdjustment", 3, &blank);
        cards[2].add_sigil(23, &blank);
        cards[0].id = "Wolf".into();
        let out = apply(&root, change(&root, DECK, with_deck(v, &cards)));
        sound(&out);
        let mut again = deck(out.pointer(DECK).unwrap()).unwrap();
        assert_eq!((again[2].id.as_str(), again[2].total("healthAdjustment"), again[2].sigils()), ("Mantis", 3, vec![23]));
        assert_eq!(items(again[2].mods.as_ref()).len(), 1, "both in one change");
        again[2].remove_sigil(23);
        assert!(again[2].sigils().is_empty());
    }

    #[test]
    fn odd_lists_are_left_alone() {
        let mut root = save();
        let mods = format!("{DECK}/cardIdModInfos/$rcontent");
        *root.pointer_mut(&format!("{mods}/1/$v")).unwrap() = json!("$iref:10");
        *root.pointer_mut(&format!("{mods}/2/$v")).unwrap() = Value::Null;
        let blank = blank_mod(&root);
        let v = root.pointer(DECK).unwrap();
        let mut cards = deck(v).unwrap();
        for c in &mut cards[1..] {
            assert!(!c.can_change());
            c.add_sigil(4, &blank);
            c.remove_sigil(4);
            c.set_total("attackAdjustment", 5, &blank);
        }
        assert_eq!(with_deck(v, &cards), *v);

        // A change whose sigils aren't a list gets a change of its own beside it.
        *root.pointer_mut(&format!("{mods}/0/$v/$rcontent/0/abilities")).unwrap() = json!(5);
        let mut cards = deck(root.pointer(DECK).unwrap()).unwrap();
        cards[0].add_sigil(4, &blank);
        assert_eq!((items(cards[0].mods.as_ref()).len(), cards[0].sigils()), (2, vec![4]));
    }

    #[test]
    fn a_save_without_changes_can_take_one() {
        let root = json!({"$id": 0, "$type": "0|SaveFile", "deck": {"$id": 1, "$type": "1|Deck",
            "cardIds": {"$id": 2, "$type": "2|System.Collections.Generic.List`1[[System.String, mscorlib]], mscorlib", "$rlength": 0, "$rcontent": []},
            "cardIdModInfos": {"$id": 3, "$type": "3|Dictionary", "$rlength": 0, "$rcontent": []}}});
        let blank = blank_mod(&root);
        let mut card = Card::new("Wolf");
        card.add_sigil(4, &blank);
        card.set_total("attackAdjustment", 2, &blank);
        let out = apply(&root, change(&root, "/deck", with_deck(&root["deck"], &[card])));
        sound(&out);
        let made = &out["deck"]["cardIdModInfos"]["$rcontent"][0]["$v"]["$rcontent"][0];
        assert_eq!((&made["decalIds"]["$type"], &made["abilities"]["$rcontent"]), (&json!(2), &json!([4])));
        assert_eq!(blank_mod(&out), blank);
    }

    #[test]
    fn shared_changes_are_counted() {
        let mut root = save();
        let list = "/deathCardMods/$rcontent";
        let shared = root.pointer(&format!("{list}/1")).unwrap().clone();
        // The Stoat has the change that is written out earlier, on the Wolf.
        *root.pointer_mut(&format!("{DECK}/cardIdModInfos/$rcontent/2/$v/$rcontent")).unwrap() = json!(["$iref:6"]);
        assert!(shared.is_object());
        let cards = deck_in(&root, DECK).unwrap();
        assert_eq!(cards[1].total("attackAdjustment"), 2);
        assert!(cards[1].sigils().iter().all(|&n| !cards[1].owns_sigil(n)));
        assert_eq!(with_deck(root.pointer(DECK).unwrap(), &cards), *root.pointer(DECK).unwrap());
    }

    /// Research aid: every deck in the .gwsave files of SAVE_EDITOR_INSCRYPTION takes a card more,
    /// a card less and a change, and the file stays sound.
    #[test]
    #[ignore]
    fn real_saves() {
        use crate::formats::{decode_with, Content, Options};
        for e in std::fs::read_dir(std::env::var("SAVE_EDITOR_INSCRYPTION").unwrap()).unwrap().flatten() {
            let raw = std::fs::read(e.path()).unwrap();
            let d = decode_with(&raw, &Options::for_path(&e.path()));
            let Content::Json { value: root, layout } = &d.content else { panic!() };
            sound(root);
            let blank = blank_mod(root);
            for p in ["/currentRun/playerDeck", "/ascensionData/currentRun/playerDeck", "/part3Data/deck", "/gbcData/deck", "/grimoraData/deck"] {
                let Some(v) = root.pointer(p).filter(|v| v.is_object()) else { continue };
                let cards = deck(v).unwrap_or_else(|| panic!("{p}"));
                if cards.iter().filter(|c| c.can_change()).count() == items(v.get("cardIdModInfos")).len() {
                    assert_eq!(with_deck(v, &cards), *v);
                }
                for i in 0..cards.len() {
                    let mut c = cards.clone();
                    c.remove(i);
                    c.push(Card::new("Mantis"));
                    let last = c.len() - 1;
                    c[last].set_total("attackAdjustment", 4, &blank);
                    c[0].add_sigil(4, &blank);
                    let out = apply(root, change(root, p, with_deck(v, &c)));
                    sound(&out);
                    let bytes = Content::Json { value: out.clone().into(), layout: layout.clone() }.to_bytes().unwrap();
                    let Content::Json { value: back, .. } = decode_with(&bytes, &Options::for_path(&e.path())).content else { panic!() };
                    assert_eq!(back, out);
                }
                println!("{}: {p}, {} cards", e.path().display(), cards.len());
            }
        }
    }
}
