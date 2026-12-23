//! The faction side of a Kenshi `quick.save`: how other factions see the player's, and research.

use super::{put_i32, put_str, records, splice, Rec, PLAYER_FACTION};
use crate::fmt::fields::{Builder, Kind, Post};
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

const RESEARCH: i32 = 21;
const FACTION: i32 = 37;
const MOVED: &str = "The save changed while saving.";

/// One subject of the research bench (`data/kenshi_research.tsv`).
pub struct Subject {
    sid: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    /// The tech level of the bench it needs.
    pub level: u8,
    /// How many times it is researched, each time for a better version.
    steps: u8,
    needs: Vec<&'static str>,
}

pub fn subjects() -> &'static [Subject] {
    static ALL: OnceLock<Vec<Subject>> = OnceLock::new();
    ALL.get_or_init(|| {
        let line = |l: &'static str| {
            let f: Vec<&str> = l.split('\t').collect();
            Some(Subject { sid: f[0], name: f.get(1)?, group: f.get(2)?, level: f.get(3)?.parse().ok()?, steps: f.get(4)?.parse().ok()?, needs: f.get(5)?.split_whitespace().collect() })
        };
        crate::packed_text!("fmt/data/kenshi_research.tsv").lines().filter_map(line).collect()
    })
}

fn subject(sid: &str) -> Option<&'static Subject> {
    subjects().iter().find(|s| s.sid == sid)
}

impl Subject {
    /// The ids the save lists once it is fully researched: its own, then `.2`, `.3`…
    fn ids(&self) -> impl Iterator<Item = String> + '_ {
        std::iter::once(self.sid.to_string()).chain((2..=self.steps).map(|n| format!("{}.{n}", self.sid)))
    }

    /// The subjects it builds on, all the way down.
    pub fn before(&self) -> Vec<&'static Subject> {
        let mut all: Vec<&Subject> = self.needs.iter().filter_map(|s| subject(s)).collect();
        let mut i = 0;
        while i < all.len() {
            for s in all[i].needs.iter().filter_map(|s| subject(s)) {
                if !all.iter().any(|a| a.sid == s.sid) {
                    all.push(s);
                }
            }
            i += 1;
        }
        all
    }
}

fn factions() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../data/kenshi_factions.tsv").lines().filter_map(|l| l.split_once('\t'))
}

/// The values named `<name>0`, `<name>1`… of a record's texts.
fn numbered<'a>(r: &'a Rec, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    r.strings.iter().filter_map(move |(k, v, _)| Some((k.strip_prefix(name).filter(|n| n.parse::<u32>().is_ok())?, v.as_str())))
}

pub(super) fn show(b: &mut Builder, d: &[u8]) -> Option<Post> {
    let (recs, _) = records(d)?;
    let own = recs.iter().find(|r| r.kind == FACTION && r.string("gamedata stringID") == Some(PLAYER_FACTION));
    if let Some(own) = own {
        b.info(&["Player", "Faction"], own.name.as_str());
    }
    let met: HashSet<&str> = own.iter().flat_map(|o| &o.known).map(String::as_str).collect();
    for (sid, name) in factions() {
        let Some(r) = recs.iter().find(|r| r.kind == FACTION && r.string("gamedata stringID") == Some(sid)) else { continue };
        let Some((n, _)) = numbered(r, "relationSID").find(|(_, to)| *to == PLAYER_FACTION) else { continue };
        if let Some(at) = r.float(&format!("relation{n}")) {
            b.ranged(&["Relations", if met.contains(sid) { "Met" } else { "Not met yet" }, name], at, Kind::F32, -100, 100);
        }
    }
    let r = only_research(&recs)?;
    let done: HashSet<&str> = numbered(r, "finished").map(|f| f.1).collect();
    for s in subjects() {
        let path = ["Research", s.group, s.name];
        if s.ids().all(|id| done.contains(id.as_str())) {
            b.info(&path, true);
        } else {
            b.choose(&path, s.sid.to_string());
        }
    }
    b.agree_by(agrees);
    Some(finish)
}

/// The research record, if its lists read the way the game writes them.
fn only_research(recs: &[Rec]) -> Option<&Rec> {
    let mut all = recs.iter().filter(|r| r.kind == RESEARCH);
    let r = all.next().filter(|r| r.float("num finished").is_some() && r.float("num currents").is_some())?;
    let readable = r.strings.iter().all(|s| !s.0.contains(char::REPLACEMENT_CHARACTER) && !s.1.contains(char::REPLACEMENT_CHARACTER));
    (readable && all.next().is_none()).then_some(r)
}

/// Adds the ticked subjects, with every step and everything they build on.
fn finish(out: &mut Vec<u8>, chosen: &[(Arc<str>, String)]) -> Result<(), String> {
    let (recs, _) = records(out).ok_or(MOVED)?;
    let r = only_research(&recs).ok_or(MOVED)?;
    let mut done: Vec<String> = vec![];
    let mut texts: Vec<(&str, &str)> = vec![];
    let list = |k: &str, name: &str| k.strip_prefix(name).is_some_and(|n| n.parse::<u32>().is_ok());
    let mut finished: Vec<(u32, &str)> = numbered(r, "finished").filter_map(|(n, v)| Some((n.parse().ok()?, v))).collect();
    finished.sort_unstable();
    done.extend(finished.iter().map(|f| f.1.to_string()));
    // Text values and file names are two lists; only the first is rewritten.
    let end = texts_end(out, r).ok_or(MOVED)?;
    for (k, v, at) in &r.strings {
        if *at < end && !list(k, "finished") && !list(k, "current") {
            texts.push((k, v));
        }
    }
    for (tag, _) in chosen.iter().filter(|c| c.1 == "true") {
        let s = subject(tag).ok_or(MOVED)?;
        for id in s.before().into_iter().chain([s]).flat_map(Subject::ids) {
            if !done.contains(&id) {
                done.push(id);
            }
        }
    }
    // What was being researched stays on the bench unless it is done now.
    let mut bench: Vec<(u32, &str, f32)> = vec![];
    for (n, id) in numbered(r, "current") {
        let left = r.float(&format!("current prog{n}")).and_then(|at| Some(f32::from_le_bytes(out.get(at..at + 4)?.try_into().ok()?)));
        bench.push((n.parse().map_err(|_| MOVED)?, id, left.ok_or(MOVED)?));
    }
    bench.sort_unstable_by_key(|b| b.0);
    bench.retain(|b| !done.iter().any(|d| d == b.1));

    let mut floats: Vec<(String, f32)> = bench.iter().enumerate().map(|(i, b)| (format!("current prog{i}"), b.2)).collect();
    for (k, at) in &r.floats {
        let v = out.get(*at..at + 4).and_then(|b| b.try_into().ok()).map(f32::from_le_bytes).ok_or(MOVED)?;
        match k.as_str() {
            "num finished" => floats.push((k.clone(), done.len() as f32)),
            "num currents" => floats.push((k.clone(), bench.len() as f32)),
            k if list(k, "current prog") => {}
            k => floats.push((k.to_string(), v)),
        }
    }
    let mut new = vec![];
    put_i32(&mut new, floats.len());
    for (k, v) in &floats {
        put_str(&mut new, k);
        new.extend(v.to_le_bytes());
    }
    let floats_end = r.floats.last().map_or(r.floats_at + 4, |f| f.1 + 4);
    let mut strings = vec![];
    put_i32(&mut strings, texts.len() + done.len() + bench.len());
    texts.iter().for_each(|(k, v)| {
        put_str(&mut strings, k);
        put_str(&mut strings, v);
    });
    done.iter().enumerate().for_each(|(i, id)| {
        put_str(&mut strings, &format!("finished{i}"));
        put_str(&mut strings, id);
    });
    bench.iter().enumerate().for_each(|(i, b)| {
        put_str(&mut strings, &format!("current{i}"));
        put_str(&mut strings, b.1);
    });
    splice(out, vec![(r.floats_at, floats_end, new), (r.strings_at, end, strings)]);
    Ok(())
}

/// Where a record's text values end and its file names begin.
fn texts_end(d: &[u8], r: &Rec) -> Option<usize> {
    let n = super::i32_at(d, r.strings_at)? as usize;
    match n {
        0 => Some(r.strings_at + 4),
        n => r.strings.get(n - 1).map(|(_, _, at)| super::i32_at(d, *at).map(|len| at + 4 + len as usize))?,
    }
}

/// Research read back may hold more than was ticked: what a subject builds on comes with it.
fn agrees(now: &serde_json::Value, back: &serde_json::Value) -> bool {
    let (Some(a), Some(b)) = (now["Research"].as_object(), back["Research"].as_object()) else { return now == back };
    let held = a.iter().all(|(g, list)| list.as_object().is_some_and(|l| l.iter().all(|(k, v)| b.get(g).is_some_and(|b| b[k] == true || b[k] == *v))));
    held && a.len() == b.len() && ["Player", "Relations"].iter().all(|k| now[k] == back[k])
}
