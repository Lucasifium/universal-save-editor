//! Dying Light (2015), after the gzip layer. The skill trees are stored by name (u16
//! length + name) followed by their level, twice in the save summaries (32-bit) and once
//! in the player's data (16-bit, after a 16-bit marker). All copies are written together.
//! In the player's data the level is followed by an f64 and the tree's experience (u32).
//!
//! What the player carries, then the same again for the stash:
//!
//! ```text
//! lists   weapons, one that is always empty, everything else: u32 room, u32 count, items
//!         (the room counts slots: with stacks there can be more items than that)
//! item    u32 number, text name, text blueprint ("None"), 8 zeros, u32 seed, i32 count,
//!         f32 condition (-1: doesn't wear), 8 bytes, i32 ammo kind, u32 count + upgrade texts,
//!         u16, i32
//! then    u32 2, u32 count, (u32 ammo kind, u32 count) each
//!         u32 9, u32 count, u32 blueprint number each
//!         u32 33, u32 money, u32 0, u32 40
//! ```

use super::fields::{Builder, Checksum, Kind, OPEN};
use super::wasteland3_add::spaced;
use crate::tree::TreeDoc;

const TREES: [(&str, &str); 6] = [
    ("Runner", "Agility"),
    ("Fighter", "Power"),
    ("Status", "Survivor"),
    ("Reputation", "Reputation"),
    ("Legend", "Legend"),
    ("Driver", "Driver"),
];

fn find_all(d: &[u8], pat: &[u8]) -> Vec<usize> {
    d.windows(pat.len()).enumerate().filter(|(_, w)| *w == pat).map(|(i, _)| i + pat.len()).collect()
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 1024 && d.starts_with(&[0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0]) && crate::fmt::find_bytes(&d[..1024], b"\x06\x00Runner").is_some()
}

struct Item {
    name: String,
    /// Where the count is; the condition follows it.
    at: usize,
    count: i32,
    condition: f32,
    /// The kind of ammo it fires, or -1.
    ammo: i32,
}

/// One set of belongings: the player's, or the stash.
struct Bag {
    weapons: Vec<Item>,
    things: Vec<Item>,
    /// Kind, and where the count is.
    ammo: Vec<(u32, usize)>,
    money: usize,
}

struct Rd<'a> {
    d: &'a [u8],
    p: usize,
}

impl Rd<'_> {
    fn u32(&mut self) -> Option<u32> {
        let v = u32::from_le_bytes(self.d.get(self.p..self.p + 4)?.try_into().ok()?);
        self.p += 4;
        Some(v)
    }

    fn is(&mut self, v: u32) -> Option<()> {
        (self.u32()? == v).then_some(())
    }

    fn text(&mut self) -> Option<String> {
        let n = u16::from_le_bytes(self.d.get(self.p..self.p + 2)?.try_into().ok()?) as usize;
        let t = self.d.get(self.p + 2..self.p + 2 + n)?;
        self.p += 2 + n;
        ((1..=120).contains(&n) && t.iter().all(u8::is_ascii_graphic)).then(|| String::from_utf8_lossy(t).into_owned())
    }

    fn item(&mut self) -> Option<Item> {
        self.u32()?;
        let name = self.text()?;
        self.text()?;
        self.p += 12;
        let at = self.p;
        let (count, condition) = (self.u32()? as i32, f32::from_bits(self.u32()?));
        self.p += 8;
        let ammo = self.u32()? as i32;
        let upgrades = self.u32()?;
        for _ in 0..(upgrades <= 16).then_some(upgrades)? {
            self.text()?;
        }
        self.p += 6;
        (condition.is_finite() && self.p <= self.d.len()).then_some(Item { name, at, count, condition, ammo })
    }

    fn list(&mut self) -> Option<Vec<Item>> {
        let (room, n) = (self.u32()?, self.u32()?);
        if !(1..=2000).contains(&room) || n > 2000 {
            return None;
        }
        (0..n).map(|_| self.item()).collect()
    }

    fn bag(&mut self) -> Option<Bag> {
        let mut weapons = self.list()?;
        weapons.extend(self.list()?);
        let things = self.list()?;
        self.is(2)?;
        let n = self.u32()?;
        let mut ammo = vec![];
        for _ in 0..(n <= 500).then_some(n)? {
            ammo.push((self.u32()?, self.p));
            self.u32()?;
        }
        self.is(9)?;
        let n = self.u32()?;
        for _ in 0..(n <= 5000).then_some(n)? {
            self.u32()?;
        }
        self.is(33)?;
        let money = self.p;
        self.u32()?;
        self.is(0)?;
        self.is(40)?;
        Some(Bag { weapons, things, ammo, money })
    }
}

/// The player's belongings and the stash, in that order.
fn bags(d: &[u8]) -> Vec<Bag> {
    let mut found = vec![];
    let mut p = 0;
    while p + 40 < d.len() && found.len() < 2 {
        // Every list starts with its room, a small number.
        let mut r = Rd { d, p };
        match (d[p + 2] == 0 && d[p + 3] == 0).then(|| r.bag()).flatten() {
            Some(bag) => {
                p = r.p;
                found.push(bag);
            }
            None => p += 1,
        }
    }
    found
}

/// "ZZZZ3_Component_NutsBolts" is Nuts Bolts, "Melee_MacheteALegendary1" Machete A Legendary1.
fn item_name(id: &str) -> String {
    let mut s = id.trim_start_matches(['Z', 'z']);
    if let Some((patch, rest)) = s.split_once('_') {
        // What is left of the prefix of an update: "3_" or "2Patch_".
        if patch.is_empty() || patch.starts_with(|c: char| c.is_ascii_digit()) {
            s = rest;
        }
    }
    for kind in ["Craft_Upgrade_", "CarPart_Test_", "CarPart_", "Component_", "Craft_", "Melee_", "Firearm_", "Throwable_", "Potion_", "Special_", "Medkit_", "misc_"] {
        if let Some(rest) = s.strip_prefix(kind) {
            return match kind {
                "Craft_Upgrade_" => format!("Upgrade {}", spaced(rest)),
                _ => spaced(rest),
            };
        }
    }
    spaced(s)
}

fn belongings(b: &mut Builder, bags: &[Bag]) {
    let ammo_name = |kind: u32| -> String {
        let gun = bags.iter().flat_map(|b| &b.weapons).find(|w| w.ammo >= 0 && w.ammo as u32 == kind);
        match (kind, gun.map(|g| item_name(&g.name))) {
            (_, Some(gun)) => format!("{} ammo ({kind})", gun.split(' ').next().unwrap_or("Gun")),
            _ => format!("Ammo {kind}"),
        }
    };
    for (bag, [weapons, things, ammo]) in bags.iter().zip([["Weapons", "Backpack", "Ammo"], ["Stash weapons", "Stash", "Stash ammo"]]) {
        for (title, items) in [(weapons, &bag.weapons), (things, &bag.things)] {
            let mut seen = std::collections::HashMap::<String, u32>::new();
            for i in items {
                let name = item_name(&i.name);
                let n = seen.entry(name.clone()).or_default();
                *n += 1;
                let name = if *n > 1 { format!("{name} ({n})") } else { name };
                // What wears out comes one at a time; the rest is counted.
                if i.condition >= 0.0 && (i.count == 1 || i.name.contains("Melee_")) {
                    b.ranged(&[title, &name, "Condition"], i.at + 4, Kind::F32, 0, OPEN);
                } else if i.ammo >= 0 {
                    b.ranged(&[title, &name, "Rounds loaded"], i.at, Kind::I32, 0, OPEN);
                } else if i.count >= 0 {
                    // One of a thing that wears out would be listed with its condition instead.
                    let least = if i.condition >= 0.0 { 2 } else { 0 };
                    b.ranged(&[title, &name, "Count"], i.at, Kind::I32, least, 999_999);
                }
            }
        }
        for &(kind, at) in &bag.ammo {
            b.ranged(&[ammo, &ammo_name(kind)], at, Kind::U32, 0, OPEN);
        }
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Dying Light save").into());
    }
    let mut b = Builder::new(d);
    let bags = bags(d);
    if let Some(b0) = bags.first() {
        b.ranged(&["Player", "Money"], b0.money, Kind::U32, 0, OPEN);
    }
    let mut any = false;
    for (key, label) in TREES {
        let mut pat = (key.len() as u16).to_le_bytes().to_vec();
        pat.extend(key.as_bytes());
        let hits = find_all(d, &pat);
        // Player data: a 16-bit marker (1), the level, an f64, the experience. Summaries: a
        // 32-bit level straight after the name, then more text, which is no sensible f64.
        let player = |e: usize| {
            d.get(e..e + 2) == Some(&[1, 0])
                && d.get(e + 4..e + 12).map(|b| f64::from_le_bytes(b.try_into().unwrap())).is_some_and(|t| t == 0.0 || (1.0..1e12).contains(&t))
                && d.len() >= e + 16
        };
        let (player, summary): (Vec<usize>, Vec<usize>) = hits.into_iter().partition(|&e| player(e));
        let summary = summary.into_iter().filter(|&e| d.get(e + 2..e + 4) == Some(&[0, 0]) && d.len() >= e + 6);
        let experience = player.first().map(|e| e + 12);
        let player = player.into_iter().map(|e| e + 2);
        // The summaries' 32-bit copies have zero top halves, so one 16-bit value covers all.
        let all: Vec<usize> = summary.chain(player).collect();
        let Some(&first) = all.first() else { continue };
        let most = match label {
            "Legend" => 250,
            "Reputation" => 99,
            _ => 25,
        };
        b.ranged(&["Skill trees", label], first, Kind::U16, 0, most);
        for &at in &all[1..] {
            b.mirror(&["Skill trees", label], at);
        }
        if let Some(at) = experience {
            b.ranged(&["Experience", label], at, Kind::U32, 0, OPEN);
        }
        any = true;
    }
    belongings(&mut b, &bags);
    if !any {
        return Err(problem!(Missing, "no skill trees found").into());
    }
    Ok(b.finish("Dying Light save (2015)", Checksum::None).with_note(
        crate::i18n::tx("Skill tree levels (every copy the save keeps is changed together). The game may work a level out again from the experience in that tree."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A summary (32-bit level) and the player's data (marker, then a 16-bit level).
    fn save(level: u8) -> Vec<u8> {
        let mut d = vec![0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0];
        let mut names = vec!["None"];
        names.extend(TREES.iter().map(|t| t.0));
        for n in names {
            d.extend([n.len() as u8, 0]);
            d.extend(n.as_bytes());
            d.extend([level, 0, 0, 0]);
        }
        d.extend([5, 0, 0, 0]);
        for (n, _) in TREES {
            d.extend([n.len() as u8, 0]);
            d.extend(n.as_bytes());
            d.extend([1, 0, level, 0]);
            d.extend(11138.4f64.to_le_bytes());
            d.extend([0x82, 0x0C, 0, 0]);
        }
        d.resize(1200, 0xFF);
        d
    }

    /// Level 1 looks like the marker and level 0 leaves nothing but zeros after it.
    #[test]
    fn low_levels_are_not_mistaken_for_the_marker() {
        for from in [0, 1, 2, 24] {
            for to in [0, 1, 2, 24] {
                let mut doc = parse(&save(from)).unwrap();
                for (_, label) in TREES {
                    doc.set(&format!("/Skill trees/{label}"), to.into()).unwrap();
                }
                let mut want = save(to);
                want[14..18].copy_from_slice(&[from, 0, 0, 0]);
                assert_eq!(doc.to_bytes().unwrap(), want, "{from} to {to}");
            }
        }
    }

    fn item(d: &mut Vec<u8>, name: &str, count: i32, condition: f32, ammo: i32, upgrades: &[&str]) {
        let text = |d: &mut Vec<u8>, t: &str| {
            d.extend((t.len() as u16).to_le_bytes());
            d.extend(t.as_bytes());
        };
        d.extend(453u32.to_le_bytes());
        text(d, name);
        text(d, "None");
        d.extend([0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4]);
        d.extend(count.to_le_bytes());
        d.extend(condition.to_le_bytes());
        d.extend([0; 8]);
        d.extend(ammo.to_le_bytes());
        d.extend((upgrades.len() as u32).to_le_bytes());
        upgrades.iter().for_each(|u| text(d, u));
        d.extend([0, 0, 0xFF, 0xFF, 0xFF, 0xFF]);
    }

    fn with_bags() -> Vec<u8> {
        let nums = |d: &mut Vec<u8>, n: &[u32]| n.iter().for_each(|n| d.extend(n.to_le_bytes()));
        let mut d = save(2);
        for money in [176_911, 0] {
            nums(&mut d, &[71, 2]);
            item(&mut d, "Melee_MacheteALegendary1", 1, 49.0, -1, &["Craft_Upgrade_DamL2"]);
            item(&mut d, "Firearm_PistolBGenSpecial", 15, -1.0, 43, &[]);
            // Stacks don't take a slot each: more items here than the list has room for.
            nums(&mut d, &[71, 0, 1, 2]);
            item(&mut d, "Craft_MetalScrap", 10, -1.0, -1, &[]);
            item(&mut d, "ZZZZ3_Component_NutsBolts", 3, -1.0, -1, &[]);
            nums(&mut d, &[2, 1, 43, 73, 9, 2, 377, 402, 33, money, 0, 40, 0]);
        }
        d
    }

    #[test]
    fn belongings_are_read_and_written() {
        let d = with_bags();
        let mut doc = parse(&d).unwrap();
        for (at, v, new) in [
            ("/Player/Money", 176_911.into(), 500_000.into()),
            ("/Weapons/Machete A Legendary1/Condition", serde_json::json!(49.0), serde_json::json!(120.0)),
            ("/Weapons/Pistol B Gen Special/Rounds loaded", 15.into(), 20.into()),
            ("/Backpack/Metal Scrap/Count", 10.into(), 400.into()),
            ("/Stash/Nuts Bolts/Count", 3.into(), 50.into()),
            ("/Ammo/Pistol ammo (43)", 73.into(), 200.into()),
            ("/Experience/Agility", serde_json::Value::from(3202), 9000.into()),
        ] {
            assert_eq!(doc.view.pointer(at), Some(&v), "{at}");
            doc.set(at, new).unwrap();
        }
        assert!(doc.view.pointer("/Weapons/Machete A Legendary1/Count").is_none());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view.pointer("/Stash/Nuts Bolts/Count"), Some(&50.into()));
        assert_eq!(parse(&out).unwrap().view.pointer("/Player/Money"), Some(&500_000.into()));
    }

    /// A stack of things that wear out stays one: a single one is listed with its condition.
    #[test]
    fn a_stack_of_what_wears_out_stays_one() {
        let mut d = with_bags();
        let count = crate::fmt::find_bytes(&d, &[10u32.to_le_bytes(), (-1f32).to_le_bytes()].concat()).unwrap();
        d[count + 4..count + 8].copy_from_slice(&1f32.to_le_bytes());
        let mut doc = parse(&d).unwrap();
        assert!(doc.set("/Backpack/Metal Scrap/Count", 1.into()).is_err());
        doc.set("/Backpack/Metal Scrap/Count", 2.into()).unwrap();
        assert!(doc.agrees_with(&parse(&doc.to_bytes().unwrap()).unwrap()));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("save", &save(2), 30);
        crate::edit_fuzz::edits_hold("belongings", &with_bags(), 30);
    }
}
