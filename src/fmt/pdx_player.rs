//! Finds the player's part of a newer Paradox save (Crusader Kings III, Europa Universalis V,
//! Victoria 3, Imperator: Rome) before the save is read into the tree. These files run to
//! hundreds of megabytes and say who the player is near their end, so one quick pass over
//! them picks the blocks that must be read in full. Text and binary saves are both walked
//! through [`Nav`].

use std::collections::{HashMap, HashSet};

/// A value in the save: a word or number, or what is between a block's braces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Val {
    pub start: usize,
    pub end: usize,
    pub block: bool,
}

/// A save that can be walked one level at a time.
pub trait Nav {
    /// The whole game state.
    fn root(&self) -> Val;
    /// Calls `f` with each key (empty for a plain list item) and value of a block, until it
    /// returns false.
    fn each(&self, v: Val, f: &mut dyn FnMut(&str, Val) -> bool);
    /// A value as text, quotes taken off.
    fn text(&self, v: Val) -> String;

    fn child(&self, v: Val, key: &str) -> Option<Val> {
        let mut out = None;
        if v.block {
            self.each(v, &mut |k, c| {
                if k == key {
                    out = Some(c);
                }
                out.is_none()
            });
        }
        out
    }

    fn at(&self, v: Val, path: &[&str]) -> Option<Val> {
        path.iter().try_fold(v, |v, k| self.child(v, k))
    }

    fn id(&self, v: Val) -> Option<u32> {
        (!v.block).then(|| self.text(v)).and_then(|t| t.parse().ok())
    }

    /// The first plain item of a block.
    fn first(&self, v: Val) -> Option<Val> {
        let mut out = None;
        if v.block {
            self.each(v, &mut |k, c| {
                if k.is_empty() {
                    out = Some(c);
                }
                out.is_none()
            });
        }
        out
    }

    fn list(&self, v: Val) -> Vec<Val> {
        let mut out = vec![];
        if v.block {
            self.each(v, &mut |k, c| {
                if k.is_empty() {
                    out.push(c);
                }
                true
            });
        }
        out
    }
}

/// Text saves.
pub struct TextNav<'a> {
    pub d: &'a [u8],
    /// Where the text starts (past a header).
    pub from: usize,
}

impl TextNav<'_> {
    /// The end of the word, quoted text or block that starts at `i`.
    fn skip(&self, mut i: usize, end: usize) -> usize {
        let d = self.d;
        match d[i] {
            b'"' => {
                i += 1;
                while i < end && d[i] != b'"' {
                    i += if d[i] == b'\\' { 2 } else { 1 };
                }
                (i + 1).min(end)
            }
            b'{' => {
                let mut depth = 0usize;
                while i < end {
                    match d[i] {
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                return i + 1;
                            }
                        }
                        b'"' => {
                            i = self.skip(i, end);
                            continue;
                        }
                        _ => {}
                    }
                    i += 1;
                }
                end
            }
            _ => {
                while i < end && !matches!(d[i], b' ' | b'\t' | b'\r' | b'\n' | b'{' | b'}' | b'=' | b'"') {
                    i += 1;
                }
                i
            }
        }
    }

    fn blank(&self, mut i: usize, end: usize) -> usize {
        while i < end && matches!(self.d[i], b' ' | b'\t' | b'\r' | b'\n') {
            i += 1;
        }
        i
    }

    fn val(&self, i: usize, e: usize) -> Val {
        if self.d[i] == b'{' {
            Val { start: i + 1, end: e.saturating_sub(1).max(i + 1), block: true }
        } else {
            Val { start: i, end: e, block: false }
        }
    }
}

impl Nav for TextNav<'_> {
    fn root(&self) -> Val {
        Val { start: self.from, end: self.d.len(), block: true }
    }

    fn each(&self, v: Val, f: &mut dyn FnMut(&str, Val) -> bool) {
        let mut i = v.start;
        loop {
            i = self.blank(i, v.end);
            if i >= v.end {
                return;
            }
            if matches!(self.d[i], b'}' | b'=') {
                i += 1;
                continue;
            }
            let e = self.skip(i, v.end);
            let eq = self.blank(e, v.end);
            let go = if self.d[i] != b'{' && eq < v.end && self.d[eq] == b'=' {
                let key = std::str::from_utf8(&self.d[i..e]).unwrap_or("?").trim_matches('"');
                let s = self.blank(eq + 1, v.end);
                if s >= v.end {
                    return;
                }
                let ve = if self.d[s] == b'}' { s } else { self.skip(s, v.end) };
                i = ve;
                f(key, self.val(s, ve))
            } else {
                let item = self.val(i, e);
                i = e;
                f("", item)
            };
            if !go {
                return;
            }
        }
    }

    fn text(&self, v: Val) -> String {
        String::from_utf8_lossy(&self.d[v.start..v.end]).trim_matches('"').to_string()
    }
}

/// The newer games, told apart by their top-level sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Title {
    Ck3,
    Eu5,
    Vic3,
    Imperator,
}

/// What [`find`] learned about a save.
#[derive(Debug, Default)]
pub struct Found {
    pub title: Option<Title>,
    /// Paths to read in full.
    pub focus: Vec<String>,
    /// Crusader Kings III: trait names by number.
    pub trait_names: Vec<String>,
    /// Crusader Kings III: the `traits` list of the player and each family member, by the
    /// path of the character.
    pub traits: Vec<(String, Val)>,
    /// Traits that come with stored experience in this save although the game's own don't
    /// (a mod may do that), so adding or taking one would shift the experience of others.
    pub tracked: HashSet<String>,
}

/// Most parts picked out for one country; real saves have a few hundred commanders at most.
const MOST: usize = 2000;

/// Most family members listed beside the ruler.
const FAMILY: usize = 60;

pub fn find(nav: &dyn Nav) -> Found {
    let mut top: HashMap<String, Val> = HashMap::new();
    nav.each(nav.root(), &mut |k, v| {
        if !k.is_empty() && !top.contains_key(k) {
            top.insert(k.to_string(), v);
        }
        true
    });
    let has = |k: &str| top.contains_key(k);
    if has("living") && (has("played_character") || has("currently_played_characters")) {
        return ck3(nav, &top);
    }
    let country = top.get("played_country").and_then(|p| nav.child(*p, "country")).and_then(|v| nav.id(v));
    let mut out = Found::default();
    if has("country_manager") {
        out.title = Some(Title::Vic3);
        let id = top.get("previous_played").and_then(|p| nav.first(*p)).and_then(|p| nav.child(p, "idtype")).and_then(|v| nav.id(v)).or(country);
        if let Some(id) = id {
            out.focus.push(format!("/country_manager/database/{id}"));
            // Research is kept apart, one entry per country under a number of its own.
            if let Some(all) = top.get("technology").and_then(|t| nav.child(*t, "database")).filter(|t| t.block) {
                nav.each(all, &mut |k, v| {
                    let mine = v.block && nav.child(v, "country").and_then(|c| nav.id(c)) == Some(id);
                    if mine {
                        out.focus.push(format!("/technology/database/{k}"));
                    }
                    !mine
                });
            }
        }
    } else if has("countries") && (has("metadata") || has("played_country")) {
        out.title = Some(Title::Eu5);
        let id = country.or_else(|| top.get("previous_played").and_then(|p| nav.first(*p)).and_then(|p| nav.child(p, "idtype")).and_then(|v| nav.id(v)));
        if let Some(id) = id {
            out.focus.push(format!("/countries/database/{id}"));
            out.focus.push(format!("/countries/tags/{id}"));
            let id = id.to_string();
            let government = top.get("countries").and_then(|c| nav.at(*c, &["database", &id, "government"]));
            for who in ["ruler", "heir", "consort"] {
                if let Some(c) = government.and_then(|g| nav.child(g, who)).and_then(|v| nav.id(v)) {
                    out.focus.push(format!("/character_db/database/{c}"));
                }
            }
            if let Some(estates) = government.and_then(|g| nav.child(g, "estates")).filter(|e| e.block) {
                nav.each(estates, &mut |_, v| {
                    out.focus.extend(nav.id(v).map(|e| format!("/estate_manager/database/{e}")));
                    out.focus.len() < MOST
                });
            }
        }
    } else if has("country") && has("played_country") {
        out.title = Some(Title::Imperator);
        if let Some(id) = country.map(|id| id.to_string()) {
            let monarch = top.get("country").and_then(|c| nav.at(*c, &["country_database", &id, "monarch"])).and_then(|v| nav.id(v));
            out.focus.push(format!("/country/country_database/{id}"));
            out.focus.extend(monarch.map(|m| format!("/character/character_database/{m}")));
        }
    }
    out
}

/// Hearts of Iron IV: the generals, field marshals and admirals `tag` has recruited. From
/// version 1.11 on they are kept apart from the country, with everyone else in the world.
pub fn hoi4_leaders(nav: &dyn Nav, tag: &str) -> Vec<String> {
    let mut out = vec![];
    if tag.is_empty() {
        return out;
    }
    nav.each(nav.root(), &mut |k, all| {
        if k != "character_manager" || !all.block {
            return true;
        }
        nav.each(all, &mut |group, list| {
            let mut seen: HashMap<String, usize> = HashMap::new();
            if !group.is_empty() && list.block {
                nav.each(list, &mut |key, v| {
                    // A repeated key reads "character (2)", "character (3)", … in the tree.
                    let n = seen.entry(key.to_string()).or_insert(0);
                    *n += 1;
                    let owner = if v.block && !key.is_empty() { nav.child(v, "country") } else { None };
                    if owner.is_some_and(|o| nav.text(o) == tag) && LEADERS.iter().any(|r| nav.child(v, r).is_some()) {
                        out.push(if *n == 1 { format!("/character_manager/{group}/{key}") } else { format!("/character_manager/{group}/{key} ({n})") });
                    }
                    out.len() < MOST
                });
            }
            true
        });
        false
    });
    out
}

/// How Hearts of Iron IV files its commanders.
pub const LEADERS: [&str; 3] = ["field_marshal", "corps_commander", "navy_leader"];

fn ck3(nav: &dyn Nav, top: &HashMap<String, Val>) -> Found {
    let mut out = Found { title: Some(Title::Ck3), ..Found::default() };
    if let Some(l) = top.get("traits_lookup") {
        out.trait_names = nav.list(*l).into_iter().map(|v| nav.text(v)).collect();
        out.focus.push("/traits_lookup".into());
    }
    let player = top.get("currently_played_characters").and_then(|v| nav.first(*v)).and_then(|v| nav.id(v)).filter(|id| *id != u32::MAX).or_else(|| top.get("played_character").and_then(|p| nav.child(*p, "character")).and_then(|v| nav.id(v)));
    let (Some(player), Some(living)) = (player, top.get("living")) else { return out };
    let mut people: HashMap<u32, Val> = HashMap::new();
    nav.each(*living, &mut |k, v| {
        if let (true, Ok(id)) = (v.block, k.parse::<u32>()) {
            people.insert(id, v);
        }
        true
    });
    let Some(me) = people.get(&player) else { return out };
    let mut family = vec![player];
    if let Some(f) = nav.child(*me, "family_data") {
        nav.each(f, &mut |k, v| {
            if matches!(k, "primary_spouse" | "spouse" | "concubine" | "betrothed" | "child") {
                let ids = if v.block { nav.list(v) } else { vec![v] };
                for id in ids.into_iter().filter_map(|v| nav.id(v)) {
                    if people.contains_key(&id) && !family.contains(&id) && family.len() < FAMILY {
                        family.push(id);
                    }
                }
            }
            true
        });
    }
    for id in &family {
        let ptr = format!("/living/{id}");
        if let Some(t) = nav.child(people[id], "traits").filter(|t| t.block) {
            out.traits.push((ptr.clone(), t));
        }
        out.focus.push(ptr);
    }
    // The dynasty holds renown; a house says which dynasty it is part of.
    if let (Some(house), Some(all)) = (nav.child(*me, "dynasty_house").and_then(|v| nav.id(v)), top.get("dynasties")) {
        if let Some(h) = nav.at(*all, &["dynasty_house", &house.to_string()]) {
            out.focus.push(format!("/dynasties/dynasty_house/{house}"));
            if let Some(d) = nav.child(h, "dynasty").and_then(|v| nav.id(v)) {
                out.focus.push(format!("/dynasties/dynasties/{d}"));
            }
        }
    }
    if out.trait_names.is_empty() {
        return out;
    }
    // Experience is stored as a bare list in the order of the traits that have it.
    for v in people.values() {
        let (mut traits, mut xp) = (None, false);
        nav.each(*v, &mut |k, c| {
            match k {
                "traits" => traits = Some(c),
                "trait_xp_amounts" => xp = nav.first(c).is_some(),
                "family_data" => return false,
                _ => {}
            }
            true
        });
        if let (true, Some(t)) = (xp, traits) {
            let names: Vec<&String> = nav.list(t).into_iter().filter_map(|v| nav.id(v)).filter_map(|i| out.trait_names.get(i as usize)).collect();
            if names.iter().all(|n| super::ck3_traits::get(n).is_some()) {
                out.tracked.extend(names.into_iter().cloned());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_text() {
        let t = b"a=1\nb={ 1 \"x y\" { c=2 } }\nrgb=rgb { 1 2 }\n\"k\"=\"v}\"\nlast={ z=\"9\" }\n";
        let nav = TextNav { d: t, from: 0 };
        let mut seen = vec![];
        nav.each(nav.root(), &mut |k, v| {
            seen.push((k.to_string(), nav.text(v), v.block));
            true
        });
        assert_eq!(seen[0], ("a".into(), "1".into(), false));
        assert_eq!(seen[2], ("rgb".into(), "rgb".into(), false));
        assert_eq!(seen[4], ("k".into(), "v}".into(), false));
        let b = nav.child(nav.root(), "b").unwrap();
        assert_eq!(nav.list(b).len(), 3);
        assert_eq!(nav.text(nav.list(b)[1]), "x y");
        assert_eq!(nav.child(nav.list(b)[2], "c").and_then(|v| nav.id(v)), Some(2));
        assert_eq!(nav.at(nav.root(), &["last", "z"]).and_then(|v| nav.id(v)), Some(9));
        // Cut short anywhere, it still ends.
        for n in 0..t.len() {
            let nav = TextNav { d: &t[..n], from: 0 };
            find(&nav);
            nav.each(nav.root(), &mut |_, v| {
                if v.block {
                    nav.list(v);
                }
                true
            });
        }
    }
}
