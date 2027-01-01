//! Samson: A Tyndalston Story `SaveGame.sav`: an Unreal save whose stash is a packed list of owners
//! (Samson first) and whose world state is a packed run of named values. The load menu shows its
//! own copies of the money and the debt, kept beside them. The world state also has a table of
//! names and numbers that repeats how much money, skill points and painkillers Samson has.

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::uprops::{get, props, text, u32_at, Prop};
use crate::tree::TreeDoc;
use std::collections::HashSet;

pub const KIND: &str = "Samson: A Tyndalston Story save";
const CLASS: &[u8] = b"CJSaveGameV2\0";

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && super::find_bytes(&d[..d.len().min(16 << 10)], CLASS).is_some()
}

/// Samson's items: id and where its count is.
fn stash(d: &[u8], list: &Prop) -> Option<Vec<(String, usize)>> {
    // The array's count, then the number of owners.
    let (owner, mut at) = text(d, list.at + 8)?;
    if owner != "Player" || list.end.checked_sub(list.at + 4) != Some(u32_at(d, list.at)?) {
        return None;
    }
    let n = u32_at(d, at)?;
    at += 4;
    let mut out = vec![];
    for _ in 0..n {
        let (kind, next) = text(d, at)?;
        if kind != "InventoryItemConfigAsset" {
            return None;
        }
        let (id, count) = text(d, next)?;
        at = tags(d, count + 4)?;
        // Copies with values of their own (perks): a byte, their values, a number and tags.
        let copies = u32_at(d, at)?;
        at += 4;
        for _ in 0..copies {
            at = props(d, at + 1)?.1;
            at = tags(d, at + 4)?;
        }
        if at > list.end {
            return None;
        }
        out.push((id, count));
    }
    Some(out)
}

/// Skips a count and that many texts.
fn tags(d: &[u8], at: usize) -> Option<usize> {
    (0..u32_at(d, at)?).try_fold(at + 4, |at, _| Some(text(d, at)?.1))
}

/// Where the value after a name in the world state is: the run is a text, then four bytes, over
/// and over, so the name is looked for with its length and end.
fn world(d: &[u8], places: &Prop, name: &str, next: &str) -> Option<usize> {
    let key = |s: &str| [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat();
    let body = &d[places.at..places.end];
    let at = super::find_bytes(body, &key(name))? + name.len() + 5;
    let after = key(next);
    (body.get(at + 4..at + 4 + after.len())? == after).then_some(places.at + at)
}

/// The entry of the world state's table that ends at `end`: where it starts.
fn entry_before(d: &[u8], end: usize) -> Option<usize> {
    (2..=200usize).find_map(|n| {
        let at = end.checked_sub(8 + n)?;
        if u32_at(d, at)? != n {
            return None;
        }
        let (name, value) = text(d, at)?;
        (value + 4 == end && !name.contains(char::is_control)).then_some(at)
    })
}

/// The world state's table of what Samson has (a count, then that many names, each with a
/// number): where each number is. Found from its `Money` entry, and taken only when the count
/// in front agrees. Other tables there have a `Money` too (one stands alone by the ditch fund), but
/// this one names every kind of item in the game, so it has all the stash's `items` and the
/// skill points and painkillers even when Samson has none.
fn table(d: &[u8], places: &Prop, items: &[(String, usize)]) -> Option<Vec<(String, usize)>> {
    let key = b"\x06\0\0\0Money\0";
    let body = d.get(places.at..places.end)?;
    let mut found = memchr::memmem::find_iter(body, key).filter_map(|hit| {
        let mut at = places.at + hit;
        while let Some(before) = entry_before(d, at).filter(|a| *a >= places.at + 4) {
            at = before;
        }
        let n = u32_at(d, at.checked_sub(4)?)?;
        let mut out = vec![];
        for _ in 0..n {
            let (name, value) = text(d, at).filter(|x| x.1 + 4 <= places.end)?;
            out.push((name, value));
            at = value + 4;
        }
        let names: HashSet<&str> = out.iter().map(|e| e.0.as_str()).collect();
        let whole = ["SP", "Painkillers"].into_iter().chain(items.iter().map(|x| x.0.as_str())).all(|id| names.contains(id));
        (whole && out.iter().any(|e| e.1 == places.at + hit + key.len())).then_some(out)
    });
    // Two that fit would leave open which one it is.
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Samson save").into());
    }
    read(d).ok_or_else(|| problem!(Damaged, "Samson's items could not be read").into())
}

fn read(d: &[u8]) -> Option<TreeDoc> {
    let start = super::find_bytes(&d[..d.len().min(16 << 10)], CLASS)? + CLASS.len() + 1;
    let top = props(d, start)?.0;
    let items = stash(d, get(&top, "InventorySubsystem")?)?;
    let menu = get(&top, "ManifestEntry").and_then(|p| props(d, p.at)).map(|x| x.0).unwrap_or_default();
    let four = |list: &[Prop], name: &str, ty: &str| get(list, name).filter(|p| p.ty == ty && p.end - p.at == 4).map(|p| p.at);
    let mut b = Builder::new(d);
    for (name, key) in [("Day", "GameDay"), ("Level", "Level")] {
        if let Some(n) = four(&menu, key, "IntProperty").and_then(|at| u32_at(d, at)) {
            b.info(&["Samson", name], n);
        }
    }
    let count = |id: &str| items.iter().find(|(x, _)| x == id).map(|(_, at)| *at);
    if let Some(at) = count("Money") {
        b.ranged(&["Samson", "Money"], at, Kind::I32, 0, OPEN);
        if let Some(copy) = four(&menu, "Cash", "FloatProperty") {
            b.mirror_as(&["Samson", "Money"], copy, Kind::F32Int);
        }
    }
    if let Some(at) = count("SP") {
        b.ranged(&["Samson", "Skill points"], at, Kind::I32, 0, OPEN);
    }
    if let Some(at) = count("Painkillers") {
        b.ranged(&["Samson", "Painkillers"], at, Kind::I32, 0, 7);
    }
    if let Some(who) = get(&top, "Character").and_then(|p| props(d, p.at)).map(|x| x.0) {
        for (name, key, most) in [("Health", "Health", "MaxHealth"), ("Adrenaline", "Adrenaline", "MaxAdrenaline")] {
            let max = four(&who, most, "FloatProperty").and_then(|at| super::fields::read(d, at, Kind::F32Int, false)?.as_i64()).filter(|m| (1..100_000).contains(m));
            if let (Some(at), Some(max)) = (four(&who, key, "FloatProperty"), max) {
                b.ranged(&["Samson", name], at, Kind::F32, 0, max);
            }
        }
    }
    if let Some(places) = get(&top, "Places") {
        let also = table(d, places, &items).unwrap_or_default();
        for (label, id) in [("Money", "Money"), ("Skill points", "SP"), ("Painkillers", "Painkillers")] {
            let now = count(id).and_then(|at| u32_at(d, at));
            if let Some(&(_, copy)) = also.iter().find(|e| e.0 == id && now.is_some() && u32_at(d, e.1) == now) {
                b.mirror(&["Samson", label], copy);
            }
        }
        // Paying the last of the debt is part of the story, so it can't be brought to nothing.
        let debt = world(d, places, "CurrentDebt", "Interest");
        let owed = debt.and_then(|at| super::fields::read(d, at, Kind::F32, false)?.as_f64());
        let first = world(d, places, "StartingDebt", "CurrentDebt").and_then(|at| super::fields::read(d, at, Kind::F32Int, false)?.as_i64());
        if let (Some(at), Some(owed), Some(first)) = (debt, owed, first) {
            if owed >= 1.0 && owed <= first as f64 {
                b.ranged(&["Samson", "Debt"], at, Kind::F32, 1, first);
                if let Some(copy) = four(&menu, "CurrentDebt", "FloatProperty") {
                    b.mirror(&["Samson", "Debt"], copy);
                }
            } else {
                b.info(&["Samson", "Debt"], owed.max(0.0) as i64);
            }
        }
    }
    for id in ["Instinct", "Tactics", "Aggression", "Cunning"] {
        if let Some(n) = count(id).and_then(|at| u32_at(d, at)) {
            b.info(&["Skill branches", id], n);
        }
    }
    for (id, name) in [("Combat Magazine", "Combat magazines"), ("Car Magazine", "Car magazines"), ("Sandwich Board Collectible", "Sandwich boards")] {
        if let Some(n) = count(id).and_then(|at| u32_at(d, at)) {
            b.info(&["Collectibles", name], n);
        }
    }
    (!b.is_empty()).then(|| b.finish(KIND, Checksum::None).with_note(crate::i18n::tr("Close the game first. The load menu keeps showing the old amounts until the game saves again.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::unreal_samples::cut_and_broken;
    use serde_json::Value;

    fn words(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as u32 + 1).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    }

    fn prop(name: &str, ty: &str, value: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        words(&mut out, name);
        words(&mut out, ty);
        out.extend([0; 4]);
        out.extend((value.len() as u32).to_le_bytes());
        out.push(0);
        out.extend(value);
        out
    }

    fn list(parts: &[Vec<u8>]) -> Vec<u8> {
        let mut out = parts.concat();
        words(&mut out, "None");
        out
    }

    fn float(name: &str, n: f32) -> Vec<u8> {
        prop(name, "FloatProperty", &n.to_le_bytes())
    }

    /// A count, then that many names, each with a number.
    fn counts(out: &mut Vec<u8>, rows: &[(&str, i32)]) {
        out.extend((rows.len() as u32).to_le_bytes());
        for (name, n) in rows {
            words(out, name);
            out.extend(n.to_le_bytes());
        }
    }

    fn synthetic() -> Vec<u8> {
        with_money(700, 0)
    }

    /// A save where Samson has `money` and the ditch fund's own table says `fund`.
    fn with_money(money: i32, fund: i32) -> Vec<u8> {
        let mut stash = 1u32.to_le_bytes().to_vec();
        words(&mut stash, "Player");
        stash.extend(3u32.to_le_bytes());
        for (id, n) in [("Money", money), ("SP", 2), ("Instinct", 4)] {
            words(&mut stash, "InventoryItemConfigAsset");
            words(&mut stash, id);
            stash.extend(n.to_le_bytes());
            stash.extend(1u32.to_le_bytes());
            words(&mut stash, "Item.Tag");
            // One copy with a value of its own.
            stash.extend(1u32.to_le_bytes());
            stash.push(0);
            stash.extend(list(&[float("Wear", 0.5)]));
            stash.extend([0; 8]);
        }
        let stash = [(stash.len() as u32).to_le_bytes().to_vec(), stash].concat();
        let mut world = vec![9; 12];
        // A table of the money alone comes first.
        words(&mut world, "PlayerDitchFund");
        world.extend(5u32.to_le_bytes());
        world.extend(b"None\0");
        words(&mut world, "PlayerDitchFund");
        world.extend([0; 16]);
        counts(&mut world, &[("Money", fund)]);
        world.extend([0; 8]);
        words(&mut world, "GamePresentation");
        world.extend(5u32.to_le_bytes());
        world.extend(b"None\0");
        words(&mut world, "HasAggression");
        world.extend(1u32.to_le_bytes());
        counts(&mut world, &[("Suspicious Papers", 0), ("SP", 2), ("Painkillers", 3), ("Cash", 0), ("Money", money), ("Instinct", 4)]);
        for (name, n) in [("StartingDebt", 1000f32), ("CurrentDebt", 400.5), ("Interest", 0.1)] {
            words(&mut world, name);
            world.extend(n.to_le_bytes());
        }
        let world = [(world.len() as u32).to_le_bytes().to_vec(), world].concat();
        let mut d = b"GVAS\x03\0\0\0".to_vec();
        d.extend([0; 30]);
        words(&mut d, "/Script/CJ.CJSaveGameV2");
        d.push(0);
        d.extend(list(&[
            prop("InventorySubsystem", "ArrayProperty", &stash),
            prop("Places", "ArrayProperty", &world),
            prop("Character", "StructProperty", &list(&[float("Health", 80.0), float("MaxHealth", 120.0)])),
            prop("ManifestEntry", "StructProperty", &list(&[prop("GameDay", "IntProperty", &7i32.to_le_bytes()), float("Cash", money as f32), float("CurrentDebt", 400.5)])),
        ]));
        d
    }

    #[test]
    fn money_and_debt_change_with_the_load_menus_copies() {
        let d = synthetic();
        let mut t = parse(&d).unwrap();
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Samson"]["Day"], 7);
        assert_eq!(t.view["Samson"]["Money"], 700);
        assert_eq!(t.view["Skill branches"]["Instinct"], 4);
        assert!(t.set("/Samson/Debt", Value::from(0)).is_err(), "the last of the debt is paid in the game");
        assert!(t.set("/Samson/Health", Value::from(121)).is_err());
        t.set("/Samson/Money", Value::from(5000)).unwrap();
        t.set("/Samson/Debt", Value::from(10)).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view["Samson"]["Money"], 5000);
        let top = props(&out, super::super::find_bytes(&out, CLASS).unwrap() + CLASS.len() + 1).unwrap().0;
        let menu = props(&out, get(&top, "ManifestEntry").unwrap().at).unwrap().0;
        for (name, want) in [("Cash", 5000f32), ("CurrentDebt", 10.0)] {
            let at = get(&menu, name).unwrap().at;
            assert_eq!(out[at..at + 4], want.to_le_bytes(), "{name}");
        }
    }

    #[test]
    fn the_world_states_table_follows() {
        let mut t = parse(&synthetic()).unwrap();
        t.set("/Samson/Money", Value::from(5000)).unwrap();
        t.set("/Samson/Skill points", Value::from(9)).unwrap();
        let out = t.to_bytes().unwrap();
        for (name, copy, want) in [("Money", 2, 5000), ("SP", 1, 9)] {
            assert_eq!(numbers(&out, name)[copy].1, want, "{name}");
        }
    }

    /// The number after `name` (with its length and end) at each place it stands.
    fn numbers(d: &[u8], name: &str) -> Vec<(usize, u32)> {
        let mut key = vec![];
        words(&mut key, name);
        memchr::memmem::find_iter(d, &key).map(|i| i + key.len()).map(|at| (at, u32_at(d, at).unwrap() as u32)).collect()
    }

    #[test]
    fn the_ditch_funds_money_is_left_alone() {
        // The same amount in both tables, nothing included, must not make them one.
        for (money, fund) in [(0, 0), (700, 700), (700, 0)] {
            let d = with_money(money, fund);
            let mut t = parse(&d).unwrap();
            t.set("/Samson/Money", Value::from(1234)).unwrap();
            t.set("/Samson/Skill points", Value::from(9)).unwrap();
            let out = t.to_bytes().unwrap();
            let after: Vec<u32> = numbers(&out, "Money").iter().map(|x| x.1).collect();
            assert_eq!(numbers(&d, "Money").len(), 3);
            // The stash comes first, then the fund's own table, then the table of what he has.
            assert_eq!(after, [1234, fund as u32, 1234]);
            assert!(numbers(&out, "SP").iter().all(|x| x.1 == 9));
            assert_eq!(numbers(&out, "Painkillers"), numbers(&d, "Painkillers"));
        }
    }

    #[test]
    fn a_table_that_differs_is_not_written() {
        let mut d = synthetic();
        let last = numbers(&d, "Money")[2].0;
        d[last..last + 4].copy_from_slice(&55u32.to_le_bytes());
        let mut t = parse(&d).unwrap();
        t.set("/Samson/Money", Value::from(1234)).unwrap();
        let after: Vec<u32> = numbers(&t.to_bytes().unwrap(), "Money").iter().map(|x| x.1).collect();
        assert_eq!(after, [1234, 0, 55]);
    }

    #[test]
    fn a_cut_or_broken_save_never_panics() {
        cut_and_broken(&synthetic(), |d| drop(parse(d)));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("synthetic", &synthetic(), 30);
    }
}
