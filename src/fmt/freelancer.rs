//! Freelancer single-player saves (`.fl`).
//!
//! The text is an INI file whose keys repeat. The game writes it behind `FLS1`, each byte mixed
//! with a key made from the word "Gene" and the byte's place, and also loads it as plain text.
//! Only the changed numbers are replaced, and the file is written back the way it came.
//!
//! Faction names from Freelancer-2D's data tables, read as facts (see THIRD_PARTY_NOTICES.md).

use crate::tree::{int_in, round_f32, Backend, Patches, TreeDoc};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub const KIND: &str = "Freelancer save";

/// The standing the game itself never goes past, either way.
const MOST: f64 = 0.91;

/// (heading, factions as id without `_grp` and name). The factions only the story uses are left out.
type Factions = &'static [(&'static str, &'static [(&'static str, &'static str)])];
#[rustfmt::skip]
const FACTIONS: Factions = &[
    (
        "Navies and police",
        &[("li_n", "Liberty Navy"), ("li_lsf", "Liberty Security Force"), ("li_p", "Liberty Police"), ("br_n", "Bretonia Armed Forces"), ("br_p", "Bretonia Police"), ("ku_n", "Kusari Naval Forces"), ("ku_p", "Kusari State Police"), ("rh_n", "Rheinland Military"), ("rh_p", "Rheinland Police")],
    ),
    (
        "Companies",
        &[("co_alg", "ALG Waste Disposal"), ("co_be", "Border World Exports"), ("br_m", "BMM"), ("co_nws", "Gateway Shipping"), ("co_hsp", "Cryer Pharmaceuticals"), ("co_ic", "Interspace Commerce"), ("co_khc", "Daumann Heavy Construction"), ("co_kt", "Kishiro Technologies"), ("rh_m", "Kruger Minerals"), ("co_me", "Deep Space Engineering"), ("co_ni", "Synth Foods"), ("co_os", "Orbital Spa and Cruise"), ("co_rs", "Republican Shipping"), ("co_shi", "Samura Industries"), ("co_ss", "Universal Shipping"), ("co_ti", "Planetform"), ("co_vr", "Ageira Technologies")],
    ),
    (
        "Outlaws",
        &[("fc_bd", "Blood Dragons"), ("fc_b", "Bundschuh"), ("fc_c", "Corsairs"), ("fc_fa", "Farmers Alliance"), ("fc_g", "Gaians"), ("fc_gc", "Golden Chrysanthemums"), ("fc_h", "Hogosha"), ("fc_j", "Junkers"), ("fc_lh", "Lane Hackers"), ("fc_lr", "Liberty Rogues"), ("fc_lwb", "LWB"), ("fc_m", "Mollys"), ("fc_ou", "Outcasts"), ("fc_rh", "Red Hessians"), ("fc_or", "The Order"), ("fc_u", "Unioners"), ("fc_x", "Xenos")],
    ),
    (
        "Guilds and independents",
        &[("gd_gm", "Gas Miners Guild"), ("gd_im", "Independent Miners Guild"), ("gd_z", "Zoners"), ("gd_bh", "Bounty Hunters Guild")],
    ),
];

/// (key in `[Player]`, name, most).
///
/// `num_kills`, `num_misn_successes` and `num_misn_failures` are left out: `num_kills` is the
/// server's count of players killed, and all three stay 0 in a single-player game, which counts
/// ships destroyed and missions by type in its `[mPlayer]` section.
const NUMBERS: [(&str, &str, i64); 2] = [
    ("money", "Credits", i32::MAX as i64),
    ("rank", "Level", 38),
];

fn mix(d: &mut [u8]) {
    for (i, c) in d.iter_mut().enumerate() {
        *c ^= b"Gene"[i % 4].wrapping_add(i as u8) | 0x80;
    }
}

/// The text inside, and whether it was behind `FLS1`.
fn plain(d: &[u8]) -> Option<(Vec<u8>, bool)> {
    let (text, mixed) = match d.strip_prefix(b"FLS1") {
        Some(rest) => {
            let mut text = rest.to_vec();
            mix(&mut text);
            (text, true)
        }
        None => (d.to_vec(), false),
    };
    let start = text.trim_ascii_start();
    let head = &start[..start.len().min(4096)];
    let has = |what: &[u8]| crate::fmt::find_bytes(head, what).is_some();
    (start.starts_with(b"[Player]") && has(b"_grp") && has(b"house")).then_some((text, mixed))
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && (d.starts_with(b"FLS1") || d.trim_ascii_start().starts_with(b"[Player]")) && plain(d).is_some()
}

#[derive(Clone, Debug)]
enum What {
    Whole(i64),
    Standing,
}

#[derive(Clone, Debug)]
struct Leaf {
    start: usize,
    end: usize,
    what: What,
}

#[derive(Clone, Debug)]
struct Back {
    text: Vec<u8>,
    mixed: bool,
    leaves: Vec<Leaf>,
}

impl Backend for Back {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut p = Patches::default();
        for (id, v) in changes {
            let l = &self.leaves[*id];
            p.add(l.start, l.end, v.to_string().into_bytes());
        }
        let mut out = p.apply(&self.text)?;
        if self.mixed {
            mix(&mut out);
            out.splice(0..0, *b"FLS1");
        }
        Ok(out)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf].what {
            What::Whole(_) => v,
            What::Standing => round_f32(v),
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        match self.leaves[leaf].what {
            What::Whole(most) => int_in(v, 0, i128::from(most), "This value").map(|_| ()),
            What::Standing => match v.as_f64() {
                Some(f) if (-MOST..=MOST).contains(&f) => Ok(()),
                _ => Err(format!("This value must be between -{MOST} and {MOST}")),
            },
        }
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

/// Names are kept as UTF-16 in hex, high byte first.
fn hex_text(s: &str) -> Option<String> {
    if !s.is_ascii() || s.len() % 4 != 0 {
        return None;
    }
    let units: Vec<u16> = (0..s.len() / 4).map(|i| u16::from_str_radix(&s[i * 4..i * 4 + 4], 16).ok()).collect::<Option<_>>()?;
    let text = String::from_utf16(&units).ok()?;
    (!text.is_empty()).then_some(text)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let (text, mixed) = plain(d)?;
    let mut pilot = Map::new();
    let mut standings: HashMap<&str, (f64, usize)> = HashMap::new();
    let mut leaves: Vec<Leaf> = vec![];
    let mut editable: HashMap<String, usize> = HashMap::new();
    let mut at = 0;
    let mut inside = false;
    for line in text.split_inclusive(|c| *c == b'\n') {
        let start = at;
        at += line.len();
        let Ok(body) = std::str::from_utf8(line) else { continue };
        if body.starts_with('[') {
            if inside {
                break;
            }
            inside = body.trim_end() == "[Player]";
            continue;
        }
        let Some((key, value)) = body.split_once('=').filter(|_| inside) else { continue };
        // Where the first value of the line is.
        let first = value.split(',').next().unwrap_or(value);
        let from = start + key.len() + 1 + (first.len() - first.trim_start().len());
        let first = first.trim();
        let span = |what| Leaf { start: from, end: from + first.len(), what };
        let key = key.trim();
        if key == "name" {
            if let Some(name) = hex_text(first) {
                pilot.insert("Name".into(), name.into());
            }
        } else if let Some((_, name, most)) = NUMBERS.iter().find(|n| n.0 == key) {
            let Ok(n) = first.parse::<i64>() else { continue };
            if (0..=*most).contains(&n) {
                editable.insert(format!("/Pilot/{name}"), leaves.len());
                leaves.push(span(What::Whole(*most)));
            }
            pilot.insert((*name).into(), n.into());
        } else if key == "house" {
            let (Some(id), Ok(f)) = (value.split(',').nth(1).map(str::trim), first.parse::<f64>()) else { continue };
            let Some(id) = id.strip_suffix("_grp").filter(|_| f.is_finite()) else { continue };
            let Some(known) = FACTIONS.iter().flat_map(|g| g.1).find(|n| n.0 == id) else { continue };
            standings.insert(known.0, (f, leaves.len()));
            leaves.push(span(What::Standing));
        }
    }
    pilot.get("Credits")?;
    let mut groups = Map::new();
    for (group, list) in FACTIONS {
        let mut out = Map::new();
        for (id, name) in *list {
            let Some(&(f, leaf)) = standings.get(id) else { continue };
            editable.insert(format!("/Standing/{group}/{name}"), leaf);
            out.insert((*name).into(), round_f32(f.into()));
        }
        groups.insert((*group).into(), out.into());
    }
    let mut root = Map::new();
    root.insert("Pilot".into(), pilot.into());
    root.insert("Standing".into(), groups.into());
    Some(TreeDoc::new(Value::Object(root), editable, KIND, Box::new(Back { text, mixed, leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "[Player]\r\ndescription = 0041\r\nname = 0054007200650074\r\nrank = 3\r\nhouse = 0.9, li_n_grp\r\nhouse = -0.555359, fc_lwb_grp\r\nhouse = 0.1, fc_n_grp\r\nmoney = 350000\r\nnum_kills = 12\r\ncargo = 2596081674, 99, , , 0\r\n[mPlayer]\r\nmoney = 7\r\n";

    #[test]
    fn reads_and_edits_both_forms() {
        let mut mixed = TEXT.as_bytes().to_vec();
        mix(&mut mixed);
        mixed.splice(0..0, *b"FLS1");
        for d in [TEXT.as_bytes().to_vec(), mixed] {
            assert!(looks(&d));
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            assert_eq!(doc.view.pointer("/Pilot/Name"), Some(&Value::from("Tret")));
            assert_eq!(doc.view.pointer("/Pilot/Credits"), Some(&Value::from(350_000)));
            assert!(doc.view.pointer("/Pilot/Ships destroyed").is_none());
            assert_eq!(doc.view.pointer("/Standing/Outlaws/LWB"), Some(&Value::from(-0.555359)));
            assert!(doc.set("/Pilot/Level", Value::from(39)).is_err());
            assert!(doc.set("/Standing/Outlaws/LWB", Value::from(1)).is_err());
            doc.set("/Pilot/Credits", Value::from(5)).unwrap();
            doc.set("/Standing/Navies and police/Liberty Navy", Value::from(-0.5)).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.starts_with(b"FLS1"), d.starts_with(b"FLS1"));
            let want = TEXT.replace("money = 350000", "money = 5").replace("0.9, li_n", "-0.5, li_n");
            assert_eq!(plain(&out).unwrap().0, want.as_bytes());
            assert_eq!(*parse(&out).unwrap().view, *doc.view);
        }
    }

    #[test]
    fn other_text_is_left_alone() {
        assert!(!looks(b"[Player]\r\nname = Bob\r\nmoney = 5\r\nthis is a config for something else entirely, no factions\r\n"));
        assert!(!looks(b"FLS1"));
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("TEXT", TEXT.as_bytes(), 30);
    }
}
