//! Empire: Total War and Napoleon: Total War campaign saves (`.empire_save`, `.save`): Creative
//! Assembly's first "ESF" layout, `ABCE`. (`totalwar` reads the later one.)
//!
//! The file is a tree of typed nodes. A record holds the number of its name, a version and where
//! it ends in the file; a block is an array of nodes, each with its own end; a value has a fixed
//! size, or is a text with its length in front. The names follow the tree. Every edit here keeps
//! its value's size, so it is made in place.
//!
//! Layout after the "EsfLib" of the PackFileManager (facts only).

use crate::tree::{int_in, Backend, Patches, TreeDoc};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const EMPIRE: &str = "Empire: Total War campaign";
pub const NAPOLEON: &str = "Napoleon: Total War campaign";
const HEADER: usize = 16;

fn u16_at(d: &[u8], p: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(p..p.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32_at(d: &[u8], p: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(p..p.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn i32_at(d: &[u8], p: usize) -> Option<i32> {
    u32_at(d, p).map(|n| n as u32 as i32)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Node<'a> {
    Record(&'a str, usize, usize),
    /// Its entries start after the count.
    Block(&'a str, usize, usize),
    /// A 32-bit number (signed or not) and where it is.
    Int(usize),
    Byte(usize),
    Float(usize),
    Text(usize),
    Other,
}

struct Esf<'a> {
    d: &'a [u8],
    names: Vec<&'a str>,
    end: usize,
}

impl<'a> Esf<'a> {
    fn open(d: &'a [u8]) -> Option<Self> {
        let end = u32_at(d, 12)?;
        let (count, mut p) = (u16_at(d, end)?, end + 2);
        let mut names = Vec::with_capacity(count);
        for _ in 0..count {
            let len = u16_at(d, p)?;
            names.push(std::str::from_utf8(d.get(p + 2..p + 2 + len)?).ok()?);
            p += 2 + len;
        }
        Some(Esf { d, names, end })
    }

    /// The node at `p` and where the next one starts.
    fn node(&self, p: usize, end: usize) -> Option<(Node<'a>, usize)> {
        let at = p + 1;
        let (node, next) = match *self.d.get(p)? {
            t @ (0x80 | 0x81) => {
                let name = self.names.get(u16_at(self.d, at)?)?;
                let (body, stop) = (p + 8, u32_at(self.d, p + 4)?);
                (if t == 0x80 { Node::Record(name, body, stop) } else { Node::Block(name, body, stop) }, stop)
            }
            0x41..=0x50 => (Node::Other, u32_at(self.d, at)?),
            0x0e => (Node::Text(at), at + 2 + 2 * u16_at(self.d, at)?),
            0x0f => (Node::Other, at + 2 + u16_at(self.d, at)?),
            0x06 => (Node::Byte(at), at + 1),
            0x01 | 0x02 => (Node::Other, at + 1),
            0x03 | 0x07 | 0x10 => (Node::Other, at + 2),
            0x04 | 0x08 => (Node::Int(at), at + 4),
            0x0a => (Node::Float(at), at + 4),
            0x05 | 0x09 | 0x0b | 0x0c => (Node::Other, at + 8),
            0x0d => (Node::Other, at + 12),
            _ => return None,
        };
        (next > p && next <= end).then_some((node, next))
    }

    /// The nodes between two places, up to one that can't be read.
    fn nodes(&self, mut p: usize, end: usize) -> impl Iterator<Item = Node<'a>> + '_ {
        std::iter::from_fn(move || {
            let (node, next) = (p < end).then(|| self.node(p, end))??;
            p = next;
            Some(node)
        })
    }

    fn entries(&self, body: usize, end: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        let (mut left, mut p) = (u32_at(self.d, body).unwrap_or(0), body + 4);
        std::iter::from_fn(move || {
            left = left.checked_sub(1)?;
            let stop = u32_at(self.d, p).filter(|&n| n > p && n <= end)?;
            let entry = (p + 4, stop);
            p = stop;
            Some(entry)
        })
    }

    /// Follows records by name.
    fn record(&self, mut at: (usize, usize), path: &[&str]) -> Option<(usize, usize)> {
        for name in path {
            at = self.nodes(at.0, at.1).find_map(|n| match n {
                Node::Record(x, a, b) | Node::Block(x, a, b) if x == *name => Some((a, b)),
                _ => None,
            })?;
        }
        Some(at)
    }

    fn text(&self, p: usize) -> String {
        let n = u16_at(self.d, p).unwrap_or(0);
        let units: Vec<u16> = self.d.get(p + 2..p + 2 + 2 * n).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    }

    fn texts(&self, (a, b): (usize, usize)) -> impl Iterator<Item = String> + '_ {
        self.nodes(a, b).filter_map(|n| if let Node::Text(p) = n { Some(self.text(p)) } else { None })
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    /// A whole number, at most this.
    Int(i32),
    Experience,
    Points,
}

#[derive(Clone, Debug)]
struct Campaign {
    raw: Vec<u8>,
    leaves: Vec<(usize, Kind)>,
}

fn bytes(v: &Value, kind: Kind) -> Result<Vec<u8>, String> {
    Ok(match kind {
        Kind::Int(most) => (int_in(v, 0, most as i128, "This number")? as i32).to_le_bytes().to_vec(),
        Kind::Experience => vec![int_in(v, 0, 9, "Experience")? as u8],
        Kind::Points => (v.as_f64().filter(|n| (0.0..=100_000.0).contains(n)).ok_or("Enter a number from 0 to 100000")? as f32).to_le_bytes().to_vec(),
    })
}

impl Backend for Campaign {
    fn write(&self, _view: &Value, changes: &[(usize, Value)]) -> Result<Vec<u8>, String> {
        let mut patches = Patches::default();
        for (leaf, v) in changes {
            let (at, kind) = self.leaves[*leaf];
            let new = bytes(v, kind)?;
            patches.add(at, at + new.len(), new);
        }
        patches.apply(&self.raw)
    }

    fn normalize(&self, leaf: usize, v: Value) -> Value {
        match self.leaves[leaf].1 {
            Kind::Points => crate::tree::round_f32(v),
            _ => v,
        }
    }

    fn check(&self, leaf: usize, v: &Value) -> Result<(), String> {
        bytes(v, self.leaves[leaf].1).map(|_| ())
    }

    fn clone_box(&self) -> Box<dyn Backend> {
        Box::new(self.clone())
    }
}

#[derive(Default)]
struct Found {
    leaves: Vec<(usize, Kind)>,
    editable: HashMap<String, usize>,
}

impl Found {
    fn add(&mut self, ptr: String, at: usize, kind: Kind) {
        self.editable.insert(ptr, self.leaves.len());
        self.leaves.push((at, kind));
    }
}

/// `Inf_Line_Spanish_Fusiliers` as "Spanish Fusiliers": the kind of unit in front of the name is
/// the game's own sorting, and so is the group a technology starts with ("admin5_").
fn words(id: &str) -> String {
    const KINDS: [&str; 17] = [
        "inf_line_", "inf_light_", "inf_militia_", "inf_skirm_", "inf_grenadier_", "inf_guard_", "inf_elite_", "inf_irregular_",
        "cav_light_", "cav_heavy_", "cav_lancer_", "cav_dragoon_", "cav_missile_", "art_foot_", "art_horse_", "art_fix_", "gen_",
    ];
    let low = id.to_ascii_lowercase();
    let group = low.find('_').filter(|&n| low[..n].trim_end_matches(|c: char| c.is_ascii_digit()).len() < n);
    let cut = KINDS.iter().find(|k| low.starts_with(**k)).map(|k| k.len()).or(group.map(|n| n + 1)).unwrap_or(0);
    let mut out = id.get(cut..).filter(|r| !r.is_empty()).unwrap_or(id).replace('_', " ");
    if let Some(c) = out.get_mut(..1) {
        c.make_ascii_uppercase();
    }
    out
}

/// Every unit of the armies and navies: its men, their full number and its experience.
fn units(esf: &Esf, faction: (usize, usize), found: &mut Found) -> Vec<Value> {
    let mut out = vec![];
    let Some(list) = esf.record(faction, &["ARMY_ARRAY"]) else { return out };
    for force in esf.entries(list.0, list.1) {
        for group in ["ARMY", "NAVY"] {
            let Some(rows) = esf.record(force, &[group, "UNITS_ARRAY"]) else { continue };
            for entry in esf.entries(rows.0, rows.1) {
                let Some(unit) = ["LAND_UNIT", "NAVAL_UNIT"].iter().find_map(|n| esf.record(entry, &[n, "UNIT"])) else { continue };
                let Some(id) = esf.record(unit, &["UNIT_RECORD_KEY"]).and_then(|r| esf.texts(r).next()) else { continue };
                let nodes: Vec<Node> = esf.nodes(unit.0, unit.1).take(14).collect();
                let (Some(&Node::Int(men)), Some(&Node::Int(full)), Some(&Node::Byte(rank))) = (nodes.get(5), nodes.get(6), nodes.get(13)) else { continue };
                let (Some(now), Some(most)) = (i32_at(esf.d, men), i32_at(esf.d, full)) else { continue };
                let at = format!("/Units/{}", out.len());
                found.add(format!("{at}/Men"), men, Kind::Int(most.max(now)));
                found.add(format!("{at}/Experience"), rank, Kind::Experience);
                out.push(json!({ "Unit": words(&id), "Men": now, "Full strength": most, "Experience": esf.d[rank] }));
            }
        }
    }
    out
}

/// The technologies that can be studied now, with the points already put in.
fn technologies(esf: &Esf, faction: (usize, usize), found: &mut Found) -> Vec<Value> {
    let mut out = vec![];
    let Some(list) = esf.record(faction, &["FACTION_TECHNOLOGY_MANAGER", "techs"]) else { return out };
    for (a, b) in esf.entries(list.0, list.1) {
        let nodes: Vec<Node> = esf.nodes(a, b).take(3).collect();
        let [Node::Text(id), Node::Int(state), Node::Float(points)] = nodes[..] else { continue };
        // 0 is known already and 4 still needs another one first.
        let Some(raw) = esf.d.get(points..points + 4).filter(|_| i32_at(esf.d, state) == Some(2)) else { continue };
        found.add(format!("/Technologies/{}/Points", out.len()), points, Kind::Points);
        out.push(json!({ "Technology": words(&esf.text(id)), "Points": crate::tree::f32_value(f32::from_le_bytes(raw.try_into().unwrap())) }));
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0) == Some(0xABCE) && d.get(16) == Some(&0x80)
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    let esf = Esf::open(d)?;
    let game = esf.record((HEADER, esf.end), &["CAMPAIGN_SAVE_GAME"])?;
    let build = esf.record(game, &["BUILD"]).and_then(|r| esf.texts(r).next()).unwrap_or_default();
    let header = esf.record(game, &["SAVE_GAME_HEADER"])?;
    let me = esf.texts(header).next()?;
    let list = esf.record(game, &["CAMPAIGN_ENV", "CAMPAIGN_MODEL", "WORLD", "FACTION_ARRAY"])?;
    let mut found = Found::default();
    let (mut factions, mut mine) = (vec![], None);
    for entry in esf.entries(list.0, list.1) {
        let Some(faction) = esf.record(entry, &["FACTION"]) else { continue };
        let names: Vec<String> = esf.texts(faction).take(2).collect();
        let money = esf.record(faction, &["FACTION_ECONOMICS"]).and_then(|(a, b)| esf.nodes(a, b).find_map(|n| if let Node::Int(p) = n { Some(p) } else { None }));
        let (Some(id), Some(at)) = (names.first(), money) else { continue };
        let treasury = i32_at(d, at)?;
        let name = names.get(1).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| words(id));
        found.add(format!("/Factions/{}/Treasury", factions.len()), at, Kind::Int(i32::MAX));
        if *id == me {
            found.editable.insert("/Player/Treasury".into(), found.leaves.len() - 1);
            mine = Some((faction, json!({ "Faction": name, "Treasury": treasury })));
        }
        factions.push(json!({ "Faction": name, "Treasury": treasury }));
    }
    let (faction, player) = mine?;
    let view = Map::from_iter([
        ("Player".to_string(), player),
        ("Units".to_string(), units(&esf, faction, &mut found).into()),
        ("Technologies".to_string(), technologies(&esf, faction, &mut found).into()),
        ("Factions".to_string(), factions.into()),
    ]);
    let kind = if build.starts_with("Napoleon") { NAPOLEON } else { EMPIRE };
    Some(TreeDoc::new(Value::Object(view), found.editable, kind, Box::new(Campaign { raw: d.to_vec(), leaves: found.leaves })))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 19] = [
        "CAMPAIGN_SAVE_GAME", "BUILD", "SAVE_GAME_HEADER", "CAMPAIGN_ENV", "CAMPAIGN_MODEL", "WORLD", "FACTION_ARRAY", "FACTION", "FACTION_ECONOMICS", "history",
        "FACTION_TECHNOLOGY_MANAGER", "techs", "ARMY_ARRAY", "ARMY", "UNITS_ARRAY", "LAND_UNIT", "UNIT", "UNIT_RECORD_KEY", "TRAITS",
    ];

    #[derive(Default)]
    struct Writer(Vec<u8>);

    impl Writer {
        fn number(&mut self, t: u8, n: u32) {
            self.0.push(t);
            self.0.extend(n.to_le_bytes());
        }
        fn text(&mut self, s: &str) {
            self.0.push(0x0e);
            self.0.extend((s.len() as u16).to_le_bytes());
            s.encode_utf16().for_each(|c| self.0.extend(c.to_le_bytes()));
        }
        fn end(&mut self, at: usize) {
            let end = self.0.len() as u32;
            self.0[at..at + 4].copy_from_slice(&end.to_le_bytes());
        }
        fn record(&mut self, name: &str, body: impl FnOnce(&mut Self)) {
            self.0.push(0x80);
            self.0.extend((NAMES.iter().position(|n| *n == name).unwrap() as u16).to_le_bytes());
            self.0.extend([1, 0, 0, 0, 0]);
            let at = self.0.len() - 4;
            body(self);
            self.end(at);
        }
        fn block(&mut self, name: &str, count: u32, entry: impl Fn(&mut Self, u32)) {
            let from = self.0.len();
            self.record(name, |w| {
                w.0.extend(count.to_le_bytes());
                for i in 0..count {
                    let at = w.0.len();
                    w.0.extend([0; 4]);
                    entry(w, i);
                    w.end(at);
                }
            });
            self.0[from] = 0x81;
        }
    }

    fn file(money: u32, men: u32, rank: u8, points: f32) -> Vec<u8> {
        let mut w = Writer(0xABCEu32.to_le_bytes().to_vec());
        w.0.extend([0; 12]);
        w.record("CAMPAIGN_SAVE_GAME", |w| {
            w.record("BUILD", |w| w.text("Napoleon: Total War 1.3.0"));
            w.record("SAVE_GAME_HEADER", |w| w.text("spain"));
            w.record("CAMPAIGN_ENV", |w| {
                w.record("CAMPAIGN_MODEL", |w| {
                    w.record("WORLD", |w| {
                        w.block("FACTION_ARRAY", 2, |w, i| {
                            let mine = i == 1;
                            w.record("FACTION", |w| {
                                w.record("FACTION_ECONOMICS", |w| {
                                    w.block("history", 0, |_, _| ());
                                    w.number(4, if mine { money } else { 70 });
                                    w.number(8, 0);
                                });
                                w.text(["france", "spain"][i as usize]);
                                w.text(["", "Spain"][i as usize]);
                                w.record("FACTION_TECHNOLOGY_MANAGER", |w| {
                                    w.block("techs", 2, |w, i| {
                                        w.text("admin_schools");
                                        w.number(4, 2 * i);
                                        w.number(10, if i == 1 && mine { points } else { 75.0 }.to_bits());
                                    });
                                });
                                w.block("ARMY_ARRAY", 1, |w, _| {
                                    w.record("ARMY", |w| {
                                        w.block("UNITS_ARRAY", 1, |w, _| {
                                            w.record("LAND_UNIT", |w| {
                                                w.record("UNIT", |w| {
                                                    w.record("UNIT_RECORD_KEY", |w| w.text("inf_line"));
                                                    (0..3).for_each(|_| w.record("TRAITS", |_| ()));
                                                    w.number(4, 99);
                                                    w.number(8, if mine { men } else { 80 });
                                                    w.number(8, 120);
                                                    (0..6).for_each(|_| w.number(8, 7));
                                                    w.0.extend([6, if mine { rank } else { 0 }]);
                                                });
                                            });
                                        });
                                    });
                                });
                            });
                        });
                    });
                });
            });
        });
        w.end(12);
        w.0.extend((NAMES.len() as u16).to_le_bytes());
        for n in NAMES {
            w.0.extend((n.len() as u16).to_le_bytes());
            w.0.extend(n.bytes());
        }
        w.0
    }

    #[test]
    fn edits_go_in_place() {
        let d = file(23_215, 54, 2, 40.5);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.kind_name, NAPOLEON);
        assert_eq!(t.to_bytes().unwrap(), d);
        assert_eq!(t.view["Units"].as_array().map(Vec::len), Some(1));
        assert_eq!(t.view["Factions"][0]["Faction"], "France");
        assert_eq!(t.view["Technologies"][0]["Points"], 40.5);
        t.set("/Player/Treasury", 1_000_000.into()).unwrap();
        assert_eq!(t.view["Factions"][1]["Treasury"], 1_000_000);
        t.set("/Units/0/Men", 120.into()).unwrap();
        assert!(t.set("/Units/0/Men", 121.into()).is_err());
        t.set("/Units/0/Experience", 9.into()).unwrap();
        t.set("/Technologies/0/Points", 300.0.into()).unwrap();
        assert!(t.to_bytes().unwrap() == file(1_000_000, 120, 9, 300.0));
        for cut in (0..d.len()).step_by(7) {
            let _ = parse(&d[..cut]);
        }
    }

    /// Runs of edits, those that add or remove something included, save and read back.
    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("file", &file(23_215, 54, 2, 40.5), 30);
    }
}
